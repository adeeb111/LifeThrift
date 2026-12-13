//! Bank statements as PDF (text layer) and banking-app screenshots (OCR lines).
//!
//! PDF statements (Scotiabank-style "Date | Transactions | withdrawn | deposited | Balance"):
//! each row starts with "Mon D", ends with the amount and the running balance, and
//! the payee is on the next line. The sign comes from how the balance moved, so we
//! never have to guess which column a number came from. Opening + rows must equal
//! closing; the preview shows whether it does.
//!
//! App screenshots (CIBC-style lists): a date header ("NOV 22, 2026"), then rows of
//! payee text and an amount, often with a masked card number underneath. Card and
//! account numbers are never kept, only the last 4 digits as a hint.

use chrono::{Datelike, NaiveDate};
use lt_core::{Currency, Money};
use lt_money::NewTxn;
use regex::Regex;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::OnceLock;

use crate::receipt::TextLine;

#[derive(Debug, Serialize)]
pub struct StatementParse {
    pub rows: Vec<NewTxn>,
    pub skipped: Vec<(usize, String)>,
    pub opening: Option<Money>,
    pub closing: Option<Money>,
    /// Opening + all rows == closing. None when the statement doesn't print both.
    pub adds_up: Option<bool>,
    pub period: Option<(NaiveDate, NaiveDate)>,
    /// Last 4 digits of the card or account, when visible. Never the full number.
    pub last4: Option<String>,
    /// Groups of identical charges (same day, amount and payee): row indexes.
    pub repeats: Vec<Vec<usize>>,
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

fn month_num(s: &str) -> Option<u32> {
    let l = s.to_lowercase();
    MONTHS.iter().position(|m| l.starts_with(m)).map(|i| i as u32 + 1)
}

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("regex"))
}

static ROW: OnceLock<Regex> = OnceLock::new();
static MONEY_END: OnceLock<Regex> = OnceLock::new();
static PERIOD: OnceLock<Regex> = OnceLock::new();
static BAL: OnceLock<Regex> = OnceLock::new();
static HEADER: OnceLock<Regex> = OnceLock::new();
static AMOUNT_ONLY: OnceLock<Regex> = OnceLock::new();
static MASKED: OnceLock<Regex> = OnceLock::new();

fn money_at_end() -> &'static Regex {
    re(&MONEY_END, r"(-?\$?\d{1,3}(?:,\d{3})*\.\d{2})\s*(?:CR|DR)?\s*$")
}

fn to_minor(s: &str) -> Option<i64> {
    let t: String = s.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
    let neg = t.starts_with('-');
    let t = t.trim_start_matches('-');
    let (w, f) = t.split_once('.')?;
    let v = w.parse::<i64>().ok()?.checked_mul(100)?.checked_add(f.get(..2)?.parse::<i64>().ok()?)?;
    // Same ceiling as Money::parse: a trillion. Keeps every later sum and difference far from overflow.
    if v > lt_core::money::MAX_UNITS * 100 {
        return None;
    }
    Some(if neg { -v } else { v })
}

/// Pull up to two trailing amounts off a line: "Point of sale purchase 122.27 764.49".
fn trailing_amounts(s: &str) -> (String, Vec<i64>) {
    let mut rest = s.trim_end().to_string();
    let mut nums = vec![];
    while nums.len() < 2 {
        let Some(m) = money_at_end().find(&rest) else { break };
        // Must be its own word, not the tail of an id like "C21777.00".
        if m.start() > 0 && !rest[..m.start()].ends_with(' ') {
            break;
        }
        let Some(v) = to_minor(m.as_str()) else { break };
        nums.insert(0, v);
        rest.truncate(m.start());
        rest = rest.trim_end().to_string();
    }
    (rest, nums)
}

/// Words that mean money came in when the statement doesn't make the sign obvious.
fn looks_like_deposit(text: &str) -> bool {
    let t = text.to_lowercase();
    ["deposit", "payroll", "payroll dep", " rtn", "refund", "credit memo", "interest paid", "misc. payment", "transfer from", "e-transfer rtn", "reversal"].iter().any(|k| t.contains(k))
}

fn is_noise_line(t: &str) -> bool {
    let l = t.to_lowercase();
    l.is_empty()
        || l.starts_with("continued")
        || l.starts_with("page ")
        || l.contains("here's what happened")
        || l.starts_with("amounts")
        || l.starts_with("date transactions")
        || l.starts_with("withdrawn")
        || l.contains("account summary")
        || (l.chars().filter(|c| c.is_ascii_digit()).count() > 10 && !l.contains(' '))
        || l.starts_with('*') && l.ends_with('*')
        || l.starts_with("sbsav")
        // Statement summary lines, never a payee ("Closing balance $3,874.25", "Total deposits").
        || ["opening balance", "closing balance", "balance forward", "previous balance", "new balance", "total ", "totals", "statement period", "ending balance", "beginning balance"]
            .iter()
            .any(|w| l.starts_with(w))
}

/// Text-layer PDF statement -> transactions.
pub fn parse_pdf_statement(lines: &[TextLine], currency: Currency) -> StatementParse {
    let all = lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n");
    // "September 18 to October 17, 2026" or "Sep 18, 2026 - Oct 17, 2026"
    let period = re(&PERIOD, r"(?i)([A-Z][a-z]+)\.? (\d{1,2}),? ?(\d{4})? (?:to|-|–) ([A-Z][a-z]+)\.? (\d{1,2}),? (\d{4})")
        .captures(&all)
        .and_then(|c| {
            let ey: i32 = c[6].parse().ok()?;
            let sm = month_num(&c[1])?;
            let em = month_num(&c[4])?;
            let sy = c.get(3).and_then(|y| y.as_str().parse().ok()).unwrap_or(if sm > em { ey - 1 } else { ey });
            Some((NaiveDate::from_ymd_opt(sy, sm, c[2].parse().ok()?)?, NaiveDate::from_ymd_opt(ey, em, c[5].parse().ok()?)?))
        });
    let bal = |word: &str| {
        re(&BAL, r"(?i)(opening|closing) balance(?: on [A-Za-z]+ \d{1,2}, \d{4})?\s+\$?(-?[\d,]+\.\d{2})")
            .captures_iter(&all)
            .find(|c| c[1].eq_ignore_ascii_case(word))
            .and_then(|c| to_minor(&c[2]))
    };
    let (opening, closing) = (bal("opening"), bal("closing"));

    let row_re = re(&ROW, r"^(?i)(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.? (\d{1,2})\b\s*(.*)$");
    let year_for = |m: u32| -> i32 {
        match period {
            Some((s, e)) if s.year() != e.year() => if m >= s.month() { s.year() } else { e.year() },
            Some((_, e)) => e.year(),
            None => chrono::Local::now().year(),
        }
    };

    struct Raw { date: NaiveDate, kind: String, payee: Vec<String>, amount: i64, balance: Option<i64>, line: usize }
    let mut raws: Vec<Raw> = vec![];
    let mut skipped = vec![];
    let mut prev_balance = opening;
    for (i, l) in lines.iter().enumerate() {
        let t = l.text.trim();
        if let Some(c) = row_re.captures(t) {
            let rest = c[3].to_string();
            let (text, nums) = trailing_amounts(&rest);
            let lower = text.to_lowercase();
            if lower.contains("opening balance") {
                if let Some(b) = nums.last() {
                    prev_balance = Some(*b);
                }
                continue;
            }
            if lower.contains("closing balance") {
                continue;
            }
            let (Some(m), Ok(d)) = (month_num(&c[1]), c[2].parse::<u32>()) else { continue };
            let Some(date) = NaiveDate::from_ymd_opt(year_for(m), m, d) else {
                skipped.push((i + 1, "bad date".into()));
                continue;
            };
            let (amount, balance) = match nums.as_slice() {
                [a, b] => {
                    let signed = match prev_balance {
                        Some(p) if (b - p).abs() == a.abs() => b - p,
                        _ => if looks_like_deposit(&text) { a.abs() } else { -a.abs() },
                    };
                    prev_balance = Some(*b);
                    (signed, Some(*b))
                }
                [a] => (if looks_like_deposit(&text) { a.abs() } else { -a.abs() }, None),
                _ => {
                    skipped.push((i + 1, format!("no amount: {}", text.chars().take(40).collect::<String>())));
                    continue;
                }
            };
            raws.push(Raw { date, kind: text.trim().to_string(), payee: vec![], amount, balance, line: i + 1 });
        } else if let Some(last) = raws.last_mut() {
            // Second line of a row: the payee ("Apos Example Grocer #0001 Toronto ONCA").
            if !is_noise_line(t) && last.payee.len() < 2 && last.line + 3 > i {
                last.payee.push(t.to_string());
            }
        }
    }

    let rows: Vec<NewTxn> = number_repeats(raws.iter().map(|r| {
        let payee = tidy_payee(&r.payee.join(" "));
        let (cp, memo) = if payee.is_empty() { (r.kind.clone(), None) } else { (payee, Some(r.kind.clone())) };
        (r.date, Money::from_minor(r.amount, currency), cp, memo, "pdf")
    }));
    let adds_up = match (opening, closing) {
        (Some(o), Some(c)) => Some(o as i128 + rows.iter().map(|r| r.amount.minor as i128).sum::<i128>() == c as i128),
        _ => None,
    };
    let _ = raws.iter().map(|r| r.balance).count();
    let repeats = repeats(&rows);
    StatementParse { rows, skipped, opening: opening.map(|v| Money::from_minor(v, currency)), closing: closing.map(|v| Money::from_minor(v, currency)), adds_up, period, last4: None, repeats }
}

/// Drop table rules ("----", "|") and mask long reference/account numbers so
/// nothing longer than the last 4 digits is ever stored.
pub fn tidy_payee(p: &str) -> String {
    let words: Vec<String> = p
        .split_whitespace()
        .filter(|w| !w.chars().all(|c| matches!(c, '-' | '|' | '_' | '=')))
        .map(|w| {
            let digits = w.chars().filter(|c| c.is_ascii_digit()).count();
            if digits >= 8 {
                let tail: String = w.chars().filter(|c| c.is_ascii_digit()).collect::<Vec<_>>().iter().rev().take(4).rev().collect();
                format!("…{tail}")
            } else {
                w.to_string()
            }
        })
        .collect();
    words.join(" ")
}

/// Give identical rows (same day, amount, payee) stable refs: "...#0", "#1", "#2".
/// Re-importing the same file then lands on the same refs (no double counting),
/// while three real identical charges stay three.
fn number_repeats(items: impl Iterator<Item = (NaiveDate, Money, String, Option<String>, &'static str)>) -> Vec<NewTxn> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    items
        .map(|(date, amount, cp, memo, src)| {
            // Same key as a CSV export of the same line, so a PDF and a CSV of one month don't double up.
            let _ = src;
            let key = crate::content_key(date, amount.minor, &cp);
            let n = seen.entry(key.clone()).or_default();
            let r = format!("{key}#{n}");
            *n += 1;
            NewTxn { posted_on: date, amount, counterparty: Some(cp), memo, source_ref: Some(r), decided: None }
        })
        .collect()
}

fn repeats(rows: &[NewTxn]) -> Vec<Vec<usize>> {
    let mut g: HashMap<(NaiveDate, i64, String), Vec<usize>> = HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        if r.amount.minor < 0 {
            g.entry((r.posted_on, r.amount.minor, lt_money::merchants::clean_name(r.counterparty.as_deref().unwrap_or("")))).or_default().push(i);
        }
    }
    let mut out: Vec<Vec<usize>> = g.into_values().filter(|v| v.len() > 1).collect();
    out.sort();
    out
}

/// Banking-app screenshot (OCR lines, top to bottom) -> transactions.
/// `charges_positive`: credit-card apps list purchases as positive amounts.
pub fn parse_app_screenshot(lines: &[TextLine], currency: Currency, charges_positive: bool, today: NaiveDate) -> StatementParse {
    let header = re(&HEADER, r"^(?i)(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.? (\d{1,2}),? (\d{4})$");
    let amount_only = re(&AMOUNT_ONLY, r"^(-|−)?\s*\$?\s*(\d{1,3}(?:,\d{3})*\.\d{2})\s*(CR)?$");
    let masked = re(&MASKED, r"[*xX•]{2,}[\s*xX•]*(\d{4})\b");
    let mut date: Option<NaiveDate> = None;
    let mut desc: Vec<String> = vec![];
    let mut out: Vec<(NaiveDate, Money, String, Option<String>, &'static str)> = vec![];
    let mut skipped = vec![];
    let mut last4 = None;
    let ui_words = ["transaction glossary", "search transactions", "pending", "posted", "transactions", "mastercard", "visa", "chequing", "savings", "available", "balance"];
    for (i, l) in lines.iter().enumerate() {
        let t = l.text.trim().replace('−', "-");
        if t.is_empty() {
            continue;
        }
        if let Some(c) = header.captures(&t) {
            date = month_num(&c[1]).and_then(|m| NaiveDate::from_ymd_opt(c[3].parse().ok()?, m, c[2].parse().ok()?));
            desc.clear();
            continue;
        }
        if let Some(c) = masked.captures(&t) {
            last4 = Some(c[1].to_string()); // last 4 only; the rest is thrown away
            continue;
        }
        // Long digit runs (full card numbers in the app header), clock times, battery: skip.
        let digits = t.chars().filter(|c| c.is_ascii_digit()).count();
        if digits >= 12 || (t.len() <= 5 && t.contains(':')) || ui_words.iter().any(|w| t.to_lowercase() == *w) {
            continue;
        }
        let (text, amount) = match amount_only.captures(&t) {
            Some(c) => (String::new(), Some((c.get(1).is_some() || c.get(3).is_some(), to_minor(&c[2])))),
            None => {
                let (rest, nums) = trailing_amounts(&t);
                match nums.last() {
                    Some(v) if t.contains('$') || nums.len() == 1 => (rest, Some((*v < 0, Some(v.abs())))),
                    _ => (t.clone(), None),
                }
            }
        };
        if !text.is_empty() && text.chars().any(|c| c.is_alphabetic()) {
            desc.push(text.trim().to_string());
        }
        if let Some((minus, Some(v))) = amount {
            let Some(d) = date else {
                skipped.push((i + 1, "amount before any date".into()));
                desc.clear();
                continue;
            };
            if desc.is_empty() {
                skipped.push((i + 1, "amount with no description".into()));
                continue;
            }
            let payee = desc.join(" ");
            let is_payment = payee.to_lowercase().contains("payment") || payee.to_lowercase().contains("thank you");
            // Card app: purchases positive (money out), payments/credits shown with "-" or "CR".
            let signed = if charges_positive {
                if minus || is_payment { v } else { -v }
            } else if minus { -v } else { v };
            if d > today {
                skipped.push((i + 1, "date in the future".into()));
            } else {
                out.push((d, Money::from_minor(signed, currency), payee, None, "shot"));
            }
            desc.clear();
        }
    }
    let rows = number_repeats(out.into_iter());
    let repeats = repeats(&rows);
    StatementParse { rows, skipped, opening: None, closing: None, adds_up: None, period: None, last4, repeats }
}

// Synthetic data only. Never put a real statement or screenshot in here.
#[cfg(test)]
mod tests {
    use super::*;
    fn l(v: &[&str]) -> Vec<TextLine> { v.iter().map(|t| TextLine { text: t.to_string(), bbox: None }).collect() }

    #[test]
    fn bank_pdf_rows_add_up_and_flag_repeats() {
        let lines = l(&[
            "Opening Balance on March 1, 2026 $1,000.00", "Closing Balance on March 31, 2026 $2,880.00",
            "March 1 to March 31, 2026", "Here's what happened in your account", "Amounts Amounts",
            "Mar 1 Opening Balance 1,000.00",
            "Mar 2 Point of sale purchase 20.00 980.00", "Opos Example Shop Toronto ONCA",
            "Mar 2 Point of sale purchase 20.00 960.00", "Opos Example Shop Toronto ONCA",
            "----", "continued on next page",
            "Mar 15 Payroll dep. 2,000.00 2,960.00", "Example Employer Inc.",
            "Mar 20 IO Transfer to 80.00 2,880.00", "Inv 000000123456789",
        ]);
        let r = parse_pdf_statement(&lines, Currency::CAD);
        assert_eq!(r.rows.len(), 4);
        assert_eq!(r.adds_up, Some(true));
        assert_eq!(r.repeats, vec![vec![0, 1]]);
        assert_eq!(r.rows[3].counterparty.as_deref(), Some("Inv …6789"));
    }

    #[test]
    fn app_screenshot_keeps_last4_and_flags_triple_charge() {
        let lines = l(&[
            "Card 4500 **** **** 0000", "NOV 22, 2026",
            "BUS CO Dallas, TX", "$12.34", "BUS CO Dallas, TX", "$12.34", "BUS CO Dallas, TX", "$12.34",
            "RIDE APP TORONTO, ON", "$5.67", "NOV 21, 2026", "PAYMENT THANK YOU", "-$100.00",
        ]);
        let r = parse_app_screenshot(&lines, Currency::CAD, true, NaiveDate::from_ymd_opt(2026, 12, 2).unwrap());
        assert_eq!(r.last4.as_deref(), Some("0000"));
        assert_eq!(r.rows.len(), 5);
        assert_eq!(r.repeats, vec![vec![0, 1, 2]]);
        assert!(r.rows[4].amount.minor > 0, "payment lowers what you owe");
        let refs: std::collections::HashSet<_> = r.rows.iter().map(|t| t.source_ref.clone()).collect();
        assert_eq!(refs.len(), 5, "three identical charges stay three rows");
    }
}
