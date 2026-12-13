//! Emails that describe money events: Interac e-Transfers, card payments,
//! broker fills and dividends, tax filing confirmations, and plain receipts.
//! Reads saved emails (.eml) or a whole mailbox export (.mbox, e.g. Google
//! Takeout). Offline: nothing here signs in anywhere.

use std::sync::OnceLock;

use chrono::{DateTime, NaiveDate};
use lt_core::{Currency, Money};
use regex::Regex;
use serde::Serialize;

use crate::receipt::{self, Draft, TextLine};

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Notice {
    /// sent / received / returned
    ETransfer { date: NaiveDate, amount: Money, direction: String, counterparty: String, reference: Option<String> },
    /// A payment arrived on a credit card or line of credit.
    CardPayment { date: NaiveDate, amount: Money },
    Trade { date: NaiveDate, account: String, side: String, symbol: String, shares: String, average_price: Money, total: Money },
    Dividend { date: NaiveDate, account: String, symbol: String, amount: Money },
    TaxFiled { date: NaiveDate, tax_year: i32, confirmation: Option<String> },
    Receipt { date: NaiveDate, draft: Draft },
    /// Not a money email (newsletters, sign-in codes, …).
    Skip { subject: String },
}

#[derive(Debug, Serialize)]
pub struct Item {
    pub subject: String,
    pub from: String,
    pub notice: Notice,
}

fn re(cell: &'static OnceLock<Regex>, p: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(p).unwrap())
}

fn money(s: &str, cur: Currency) -> Option<Money> {
    Money::parse(&s.replace([' ', '$'], ""), cur).ok()
}

/// A share price, which brokers print to 4 decimals ("$12.3456"): to the nearest cent.
fn price(s: &str, cur: Currency) -> Option<Money> {
    let s = s.replace([' ', '$', ','], "");
    let (whole, frac) = s.split_once('.').unwrap_or((&s, ""));
    if whole.is_empty() || !whole.chars().all(|c| c.is_ascii_digit()) || !frac.chars().all(|c| c.is_ascii_digit()) || frac.len() > 8 {
        return None;
    }
    let frac = format!("{frac:0<8}");
    let cents = whole.parse::<i64>().ok()?.checked_mul(100)?.checked_add(frac[..2].parse::<i64>().ok()? + i64::from(frac[2..].parse::<u64>().ok()? >= 500_000))?;
    // Same ceiling as Money::parse (a trillion).
    (cents <= lt_core::money::MAX_UNITS * 100).then(|| Money::from_minor(cents, cur))
}

/// Years outside 1900-2200 are a misread, not a date.
fn plausible(d: &NaiveDate) -> bool {
    (1900..=2200).contains(&chrono::Datelike::year(d))
}

/// "Nov 20, 2026", "November 20, 2026", "December 1, 2026"
fn long_date(s: &str) -> Option<NaiveDate> {
    let s = s.replace(',', "");
    ["%b %d %Y", "%B %d %Y"].iter().find_map(|f| NaiveDate::parse_from_str(s.trim(), f).ok()).filter(plausible)
}

/// First "Nov 3, 2026" / "November 3 2026" anywhere in the text.
fn first_date(text: &str) -> Option<NaiveDate> {
    static D: OnceLock<Regex> = OnceLock::new();
    re(&D, r"(?i)\b((?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.? \d{1,2},? \d{4})").captures_iter(text).find_map(|c| long_date(&c[1].replace('.', "")))
}

fn field<'a>(body: &'a str, label: &str) -> Option<&'a str> {
    body.lines().find_map(|l| l.trim().strip_prefix(label)).map(str::trim)
}

/// Work out what one email is about.
pub fn classify(subject: &str, from: &str, sent: NaiveDate, body: &str, cur: Currency) -> Notice {
    static SENT: OnceLock<Regex> = OnceLock::new();
    static ACCEPTED: OnceLock<Regex> = OnceLock::new();
    static RETURNED: OnceLock<Regex> = OnceLock::new();
    static RECEIVED: OnceLock<Regex> = OnceLock::new();
    static AMOUNT: OnceLock<Regex> = OnceLock::new();
    static BODY_SENT: OnceLock<Regex> = OnceLock::new();
    static BODY_GOT: OnceLock<Regex> = OnceLock::new();
    static AUTODEP: OnceLock<Regex> = OnceLock::new();
    static CARD: OnceLock<Regex> = OnceLock::new();
    static TAX: OnceLock<Regex> = OnceLock::new();
    static CONF: OnceLock<Regex> = OnceLock::new();
    let amount_re = re(&AMOUNT, r"\$\s?([\d,]+\.\d{2})");
    // Pasted text has no subject line: look at the start of the body as well.
    let head: String = body.lines().take(40).collect::<Vec<_>>().join("\n");
    let lower = format!("{}\n{}", subject, head).to_lowercase();

    // Interac e-Transfer
    let etransfer = ["e-transfer", "etransfer", "e-virement", "virement interac"].iter().any(|w| lower.contains(w));
    if etransfer {
        let date = field(body, "Date:").and_then(long_date).or_else(|| first_date(body)).unwrap_or(sent);
        let reference = field(body, "Reference Number:").map(str::to_string);
        let found = if let Some(c) = re(&SENT, r"(?i)your \$([\d,]+\.\d{2}) transfer to (.+?) has been (?:successfully )?deposited").captures(subject) {
            Some(("sent", c[2].to_string(), c[1].to_string()))
        } else if let Some(c) = re(&ACCEPTED, r"(?i):\s*(.+?) has accepted your (?:transfer|money transfer) of \$([\d,]+\.\d{2})").captures(subject) {
            Some(("sent", c[1].to_string(), c[2].to_string()))
        } else if let Some(c) = re(&RETURNED, r"(?i)(?:returned\.?\s*)?([^.:]+?) declined your (?:recent )?transfer of \$([\d,]+\.\d{2})").captures(subject) {
            Some(("returned", c[1].to_string(), c[2].to_string()))
        } else if let Some(c) = re(&RECEIVED, r"(?i):\s*(.+?) (?:sent you money|has sent you)").captures(subject) {
            amount_re.captures(body).map(|a| ("received", c[1].to_string(), a[1].to_string()))
        } else if let Some(c) = re(&BODY_SENT, r"(?i)the \$([\d,]+\.\d{2})(?: \(\w{3}\))? you sent to (.+?) has been (?:successfully )?deposited").captures(body) {
            Some(("sent", c[2].to_string(), c[1].to_string()))
        } else if let Some(c) = re(&AUTODEP, r"(?i)you(?:'ve| have) received \$([\d,]+\.\d{2})(?: \(\w{3}\))? from (.+?)(?: and | has |\.|$)").captures(&format!("{subject}\n{body}")) {
            Some(("received", c[2].to_string(), c[1].to_string()))
        } else if let Some(c) = re(&BODY_GOT, r"(?im)^\s*(?:hi [^,]+,\s*)?([A-Z][\w .'-]{1,60}?)(?:\s+has)? sent you \$([\d,]+\.\d{2})").captures(body) {
            Some(("received", c[1].to_string(), c[2].to_string()))
        } else {
            None
        };
        if let Some((direction, who, amt)) = found {
            if let Some(amount) = money(&amt, cur) {
                return Notice::ETransfer { date, amount, direction: direction.into(), counterparty: who.trim().to_string(), reference };
            }
        }
        {
            // Money requests, reminders, "request sent": nothing moved yet.
            return Notice::Skip { subject: subject.to_string() };
        }
    }

    // Credit card / line of credit payment received
    if let Some(c) = re(&CARD, r"(?i)a payment of \$([\d,]+\.\d{2}) to your \S+ account was received on (\w+ \d{1,2},? \d{4})").captures(body) {
        if let Some(amount) = money(&c[1], cur) {
            return Notice::CardPayment { date: long_date(&c[2]).unwrap_or(sent), amount };
        }
    }

    // Broker fill: "Account: TFSA / Type: Limit Sell / Symbol / Shares / Average price / Total value" (a buy
    // says "Total cost"). One we can't read is skipped: it is never a shop receipt.
    if lower.contains("order has been filled") {
        let side = field(body, "Type:").map(|t| if t.to_lowercase().contains("sell") { "sell" } else { "buy" });
        let date = field(body, "Time:").and_then(|t| long_date(&t.split_whitespace().take(3).collect::<Vec<_>>().join(" "))).unwrap_or(sent);
        if let (Some(side), Some(symbol), Some(shares), Some(px), Some(total)) = (
            side,
            field(body, "Symbol:"),
            field(body, "Shares:").map(|x| x.replace(',', "")),
            field(body, "Average price:").and_then(|p| price(p, cur)),
            field(body, "Total value:").or_else(|| field(body, "Total cost:")).and_then(|p| money(p, cur)),
        ) {
            let account = field(body, "Account:").unwrap_or("").to_string();
            return Notice::Trade { date, account, side: side.into(), symbol: symbol.into(), shares, average_price: px, total };
        }
        return Notice::Skip { subject: subject.to_string() };
    }

    if lower.contains("earned a dividend") || lower.contains("dividend received") {
        if let (Some(symbol), Some(amount)) = (field(body, "Symbol:"), field(body, "Amount:").and_then(|p| money(p, cur))) {
            return Notice::Dividend { date: sent, account: field(body, "Account:").unwrap_or("").into(), symbol: symbol.into(), amount };
        }
        if let Some((symbol, amount, account)) = dividend_table(body, cur) {
            return Notice::Dividend { date: sent, account, symbol, amount };
        }
        return Notice::Skip { subject: subject.to_string() };
    }

    // "…'s 2025 tax return has been successfully submitted to the Canada Revenue Agency"
    if let Some(c) = re(&TAX, r"(?i)(\d{4}) (?:income )?tax return has been (?:successfully )?(?:submitted|filed)").captures(body) {
        let confirmation = re(&CONF, r"(?i)confirmation number is (\w+)").captures(body).map(|c| c[1].to_string());
        return Notice::TaxFiled { date: sent, tax_year: c[1].parse().unwrap_or(0), confirmation };
    }

    // Anything with an amount and a total-ish word: try it as a receipt.
    let b = body.to_lowercase();
    if amount_re.is_match(body) && ["total", "amount", "receipt", "charged", "paid"].iter().any(|w| b.contains(w)) && !lower.contains("statement") {
        let lines: Vec<TextLine> = body.lines().map(|t| TextLine { text: t.to_string(), bbox: None }).collect();
        let mut draft = receipt::parse(&lines, cur, chrono::Local::now().date_naive());
        if draft.date.is_none() {
            draft.date = Some(sent);
        }
        // The sender's display name ("Example AI", "City Recreation") beats guessing from the body.
        // No display name ("do-not-reply@shell.com"): a known chain in the sender's domain.
        let name = Some(display_name(from)).filter(|n| !n.is_empty()).unwrap_or_else(|| {
            let domain = from.rsplit('@').next().unwrap_or("").trim_end_matches('>').replace(['.', '-'], " ");
            lt_money::merchants::brand(&domain).map(|b| b.name.to_string()).unwrap_or_default()
        });
        if !name.is_empty() {
            draft.merchant = Some(name);
        }
        draft.complete();
        if draft.total.is_some() {
            return Notice::Receipt { date: draft.date.unwrap_or(sent), draft };
        }
    }
    Notice::Skip { subject: subject.to_string() }
}

/// A reinvested dividend's email is a table flattened to text, each label after its value:
/// "XYZ Amount" / "$1.23 CAD Account" / "TFSA".
fn dividend_table(body: &str, cur: Currency) -> Option<(String, Money, String)> {
    static AMT: OnceLock<Regex> = OnceLock::new();
    let lines: Vec<&str> = body.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let i = lines.iter().position(|l| {
        l.strip_suffix(" Amount").is_some_and(|s| !s.is_empty() && s.len() <= 12 && s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '.'))
    })?;
    let symbol = lines[i].trim_end_matches(" Amount").to_string();
    let next = lines.get(i + 1)?;
    let c = re(&AMT, r"^\$\s?([\d,]+\.\d{2})").captures(next)?;
    let amount = money(&c[1], cur)?;
    let account = if next.ends_with("Account") { lines.get(i + 2).map(|a| a.to_string()).unwrap_or_default() } else { String::new() };
    Some((symbol, amount, account))
}

/// `"Example AI" <receipts@example.com>` -> `Example AI`
fn display_name(from: &str) -> String {
    let name = from.split('<').next().unwrap_or("").trim().trim_matches('"').trim();
    if name.contains('@') || name.to_lowercase().contains("no-reply") || name.to_lowercase().contains("donotreply") { String::new() } else { name.to_string() }
}

/// Outlook .msg files are Compound File (OLE) containers.
const CFB_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

/// Text copied out of any mail app (Gmail, Yahoo, Outlook.com…) and pasted in.
/// "View raw message" text keeps its headers and is read as a real email.
pub fn from_text(text: &str, cur: Currency, today: NaiveDate) -> Vec<Item> {
    let head: Vec<&str> = text.lines().take(30).collect();
    let first = head.iter().map(|l| l.trim()).find(|l| !l.is_empty()).unwrap_or("");
    let starts_with_header = ["From:", "Return-Path:", "Received:", "Delivered-To:", "MIME-Version:", "Date:", "Subject:", "To:", "Message-ID:"].iter().any(|h| first.starts_with(h));
    let raw_headers = starts_with_header && head.iter().any(|l| l.starts_with("Subject:")) && head.iter().filter(|l| ["From:", "Date:", "Received:", "MIME-Version:", "Return-Path:", "To:"].iter().any(|h| l.starts_with(h))).count() >= 2;
    if raw_headers {
        return read(text.as_bytes(), cur);
    }
    let subject = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(200).collect::<String>();
    let sent = first_date(text).unwrap_or(today);
    vec![Item { notice: classify(&subject, "", sent, text, cur), subject, from: String::new() }]
}

/// One .eml file, an .mbox holding many, or an Outlook .msg.
pub fn read(bytes: &[u8], cur: Currency) -> Vec<Item> {
    if bytes.starts_with(&CFB_MAGIC) {
        return msg::read(bytes).map(|m| vec![Item { notice: classify(&m.subject, &m.from, m.sent.unwrap_or_else(|| chrono::Local::now().date_naive()), &m.body, cur), subject: m.subject, from: m.from }]).unwrap_or_default();
    }
    let chunks: Vec<&[u8]> = if bytes.starts_with(b"From ") { mbox_split(bytes) } else { vec![bytes] };
    chunks.into_iter().filter_map(|c| one(c, cur)).collect()
}

/// mbox: a message starts at a "From <sender> <date…year>" envelope line that
/// follows a blank line. Body lines like "From the team at…" are not separators.
/// Works on bytes, so mail in any character set splits in the right places.
fn mbox_split(bytes: &[u8]) -> Vec<&[u8]> {
    static ENV: OnceLock<regex::bytes::Regex> = OnceLock::new();
    let env = ENV.get_or_init(|| regex::bytes::Regex::new(r"^From \S+ [^\r\n]*\d{4}\r?$").unwrap());
    let mut starts = vec![0usize];
    let mut i = 0;
    while let Some(off) = bytes[i..].windows(6).position(|w| w == b"\nFrom ") {
        let at = i + off + 1;
        let line_end = bytes[at..].iter().position(|b| *b == b'\n').map(|e| at + e).unwrap_or(bytes.len());
        let blank_before = bytes[..at - 1].ends_with(b"\n") || bytes[..at - 1].ends_with(b"\n\r");
        if blank_before && env.is_match(&bytes[at..line_end]) {
            starts.push(at);
        }
        i = at;
    }
    starts.push(bytes.len());
    starts.windows(2).map(|w| &bytes[w[0]..w[1]]).collect()
}

fn one(raw: &[u8], cur: Currency) -> Option<Item> {
    // Skip an mbox "From " separator line.
    let raw = if raw.starts_with(b"From ") { &raw[raw.iter().position(|b| *b == b'\n')? + 1..] } else { raw };
    let msg = mail_parser::MessageParser::default().parse(raw)?;
    let subject = msg.subject().unwrap_or("").to_string();
    let from = msg
        .from()
        .and_then(|a| a.first())
        .map(|a| match (a.name(), a.address()) {
            (Some(n), Some(e)) => format!("{n} <{e}>"),
            (None, Some(e)) => e.to_string(),
            (Some(n), None) => n.to_string(),
            _ => String::new(),
        })
        .unwrap_or_default();
    // Prefer the plain-text part; mail-parser turns HTML-only mail into text.
    let body = msg.body_text(0).map(|b| b.to_string()).unwrap_or_default();
    let sent = msg
        .date()
        .and_then(|d| DateTime::from_timestamp(d.to_timestamp(), 0))
        .map(|d| d.date_naive())
        // A garbage Date header can land in the year 10000: use the body's date instead.
        .filter(plausible)
        .or_else(|| first_date(&String::from_utf8_lossy(raw)).filter(plausible))
        .unwrap_or_else(|| chrono::Local::now().date_naive());
    Some(Item { notice: classify(&subject, &from, sent, &body, cur), subject, from })
}

/// Just enough of the Outlook .msg format: subject, sender, sent time, plain body.
mod msg {
    use chrono::NaiveDate;
    use std::io::{Cursor, Read};

    pub struct Msg {
        pub subject: String,
        pub from: String,
        pub sent: Option<NaiveDate>,
        pub body: String,
    }

    fn stream(c: &mut cfb::CompoundFile<Cursor<&[u8]>>, name: &str) -> Option<Vec<u8>> {
        let mut s = c.open_stream(name).ok()?;
        let mut b = vec![];
        s.by_ref().take(8 * 1024 * 1024).read_to_end(&mut b).ok()?;
        Some(b)
    }

    /// Property as text: Unicode (…001F) or 8-bit (…001E) stream.
    fn text(c: &mut cfb::CompoundFile<Cursor<&[u8]>>, id: &str) -> Option<String> {
        if let Some(b) = stream(c, &format!("/__substg1.0_{id}001F")) {
            let u: Vec<u16> = b.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
            return Some(String::from_utf16_lossy(&u).trim_end_matches('\0').to_string());
        }
        stream(c, &format!("/__substg1.0_{id}001E")).map(|b| String::from_utf8_lossy(&b).trim_end_matches('\0').to_string())
    }

    pub fn read(bytes: &[u8]) -> Option<Msg> {
        let mut c = cfb::CompoundFile::open(Cursor::new(bytes)).ok()?;
        let subject = text(&mut c, "0037").unwrap_or_default();
        let name = text(&mut c, "0C1A").unwrap_or_default();
        let addr = text(&mut c, "5D01").or_else(|| text(&mut c, "0C1F")).unwrap_or_default();
        let from = if addr.contains('@') { format!("{name} <{addr}>") } else { name };
        let body = text(&mut c, "1000").unwrap_or_default();
        // Sent time: PR_CLIENT_SUBMIT_TIME (0x0039, FILETIME) in the top-level property stream,
        // which has a 32-byte header and then 16-byte entries.
        let sent = stream(&mut c, "/__properties_version1.0").and_then(|p| {
            p.get(32..)?.chunks_exact(16).find(|e| u16::from_le_bytes([e[0], e[1]]) == 0x0040 && u16::from_le_bytes([e[2], e[3]]) == 0x0039).and_then(|e| {
                let ft = u64::from_le_bytes(e[8..16].try_into().ok()?);
                let secs = (ft / 10_000_000).checked_sub(11_644_473_600)? as i64;
                chrono::DateTime::from_timestamp(secs, 0).map(|d| d.date_naive()).filter(super::plausible)
            })
        });
        Some(Msg { subject, from, sent, body })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Every name, number and amount below is made up.
    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }
    const CAD: fn() -> Currency = || Currency::CAD;

    #[test]
    fn interac_sent_accepted_returned_and_received() {
        let n = classify("Interac e-Transfer: Your $24.00 transfer to JANE SAMPLE has been successfully deposited.", "Bank <catch@payments.interac.ca>", d(2026, 11, 21), "Date: Nov 20, 2026\nReference Number: X1y2Z3", CAD());
        let Notice::ETransfer { date, amount, direction, counterparty, reference } = n else { panic!("{n:?}") };
        assert_eq!((date, amount.minor, direction.as_str(), counterparty.as_str(), reference.as_deref()), (d(2026, 11, 20), 24_00, "sent", "JANE SAMPLE", Some("X1y2Z3")));

        let n = classify("Interac e-Transfer: Sam has accepted your transfer of $70.00", "", d(2026, 5, 1), "", CAD());
        assert!(matches!(n, Notice::ETransfer { ref direction, ref counterparty, .. } if direction == "sent" && counterparty == "Sam"));

        let n = classify("Interac e-Transfer: Your funds have been returned. Sam declined your recent transfer of $200.00", "", d(2026, 5, 1), "", CAD());
        assert!(matches!(n, Notice::ETransfer { ref direction, amount, .. } if direction == "returned" && amount.minor == 200_00));

        let n = classify("INTERAC e-Transfer: JOHN EXAMPLE sent you money.", "", d(2026, 5, 2), "You've received $45.10 from JOHN EXAMPLE", CAD());
        assert!(matches!(n, Notice::ETransfer { ref direction, amount, .. } if direction == "received" && amount.minor == 45_10));
    }

    #[test]
    fn card_payment_keeps_no_account_number() {
        let n = classify("Payment received for your credit card or line of credit", "", d(2026, 12, 2), "Hi SAMPLE, A payment of $250.00 to your 4500*****000**** account was received on December 1, 2026.", CAD());
        let Notice::CardPayment { date, amount } = n else { panic!("{n:?}") };
        assert_eq!((date, amount.minor), (d(2026, 12, 1), 250_00));
        assert!(!serde_json::to_string(&Notice::CardPayment { date, amount }).unwrap().contains("4500"));
    }

    #[test]
    fn broker_fill_and_dividend() {
        let body = "Your order has been filled\nAccount: TFSA\nType: Limit Sell\nSymbol: XMPL\nShares: 100\nAverage price: $0.50\nTotal value: $50.00\nTime: November 2, 2026 14:13 EST";
        let Notice::Trade { date, account, side, symbol, shares, total, .. } = classify("Your order has been filled", "", d(2026, 11, 3), body, CAD()) else { panic!() };
        assert_eq!((date, account.as_str(), side.as_str(), symbol.as_str(), shares.as_str(), total.minor), (d(2026, 11, 2), "TFSA", "sell", "XMPL", "100", 50_00));

        let n = classify("You earned a dividend", "", d(2026, 11, 6), "You earned a dividend\nAccount: FHSA\nAmount: $0.06\nSymbol: CASH", CAD());
        assert!(matches!(n, Notice::Dividend { ref account, amount, .. } if account == "FHSA" && amount.minor == 6));
    }

    #[test]
    fn a_fractional_buy_says_total_cost() {
        let body = "Your order has been filled\nAccount: RRSP\nType: Fractional Buy\nSymbol: XMPL\nShares: 0.250\nAverage price: $12.0000\nTotal cost: $3.00\nTime: October 5, 2026 10:30 EST";
        let n = classify("Your order has been filled", "Broker <notify@example.com>", d(2026, 10, 5), body, CAD());
        let Notice::Trade { side, shares, total, .. } = n else { panic!("{n:?}") };
        assert_eq!((side.as_str(), shares.as_str(), total.minor), ("buy", "0.250", 3_00));
        // A fill email we can't read is skipped, never taken for a shop receipt.
        let n = classify("Your order has been filled", "Broker <notify@example.com>", d(2026, 10, 5), "Your order has been filled\nTotal cost: $3.00", CAD());
        assert!(matches!(n, Notice::Skip { .. }), "{n:?}");
    }

    #[test]
    fn a_reinvested_dividend_prints_labels_after_values() {
        let body = "We'll automatically\nreinvest this dividend back into more\nshares.\n\nYou earned a dividend\n\nXMPL Amount\n$1.23 CAD Account\nTFSA\n\nPut idle cash to work with up to\n5.6%";
        let n = classify("You earned a dividend", "Broker <notify@example.com>", d(2026, 9, 9), body, CAD());
        let Notice::Dividend { date, account, symbol, amount } = n else { panic!("{n:?}") };
        assert_eq!((date, account.as_str(), symbol.as_str(), amount.minor), (d(2026, 9, 9), "TFSA", "XMPL", 1_23));
        let n = classify("You earned a dividend", "", d(2026, 9, 9), "You earned a dividend. Earn up to $5.60 more!", CAD());
        assert!(matches!(n, Notice::Skip { .. }), "{n:?}");
    }

    #[test]
    fn an_order_with_savings_keeps_the_price_and_the_discount() {
        let body = "Order summary\n\nHi Sam,\n\nThank you for choosing Example Host. Here's a summary of your order.\n\nPayment source\n\n **** 0000\n\nSubtotal\n\n$20.00\n\nYour final savings\n\n-$2.50\n\n Total\n\n$20.00 $17.50\n";
        let n = classify("Example Host order summary #0000", "Example Host <receipts@example.com>", d(2026, 8, 1), body, CAD());
        let Notice::Receipt { draft, .. } = n else { panic!("{n:?}") };
        assert_eq!(draft.total.map(|t| t.minor), Some(17_50));
        let net: i64 = draft.lines.iter().map(|l| l.amount.minor - l.discount.minor).sum();
        assert_eq!(net, 17_50, "{:?}", draft.lines);
    }

    #[test]
    fn tax_filing_confirmation() {
        let n = classify("CRA submission confirmation", "", d(2026, 4, 19), "This email is to confirm that Sample's 2025 tax return has been successfully submitted to the Canada Revenue Agency (CRA). The confirmation number is ABC123XYZ.", CAD());
        assert!(matches!(n, Notice::TaxFiled { tax_year: 2025, ref confirmation, .. } if confirmation.as_deref() == Some("ABC123XYZ")));
    }

    #[test]
    fn plain_receipt_uses_the_sender_name_and_newsletters_are_skipped() {
        let body = "Your Receipt Number is: 1000.001\nOrder Summary:\nYour total charge is $70.00\n$70.00 was charged to the account of: Sample Person";
        let Notice::Receipt { draft, .. } = classify("Online Receipt", "City Recreation <city@example.com>", d(2026, 3, 13), body, CAD()) else { panic!() };
        assert_eq!(draft.merchant.as_deref(), Some("City Recreation"));
        assert_eq!(draft.total.unwrap().minor, 70_00);
        assert!(draft.sums_match, "date from the email, store from the sender: complete");
        assert!(matches!(classify("Big ideas this week", "News <n@example.com>", d(2026, 1, 1), "Read our newsletter", CAD()), Notice::Skip { .. }));
    }

    #[test]
    fn pasted_text_without_a_subject() {
        let t = "INTERAC e-Transfer\nHi Sample,\n\nYour transfer to JANE EXAMPLE was successfully deposited.\n\nThe $31.00 (CAD) you sent to JANE EXAMPLE has been successfully deposited.\n\nDate: Nov 3, 2026\n";
        let items = from_text(t, Currency::CAD, d(2026, 11, 4));
        assert!(matches!(&items[0].notice, Notice::ETransfer { direction, counterparty, amount, date, .. } if direction == "sent" && counterparty == "JANE EXAMPLE" && amount.minor == 31_00 && *date == d(2026, 11, 3)));
        let got = from_text("INTERAC e-Transfer\nJOHN EXAMPLE sent you $12.50 (CAD).\n", Currency::CAD, d(2026, 11, 4));
        assert!(matches!(&got[0].notice, Notice::ETransfer { direction, amount, .. } if direction == "received" && amount.minor == 12_50));
    }

    #[test]
    fn pasted_raw_message_keeps_its_headers() {
        let raw = "From: Example Shop <shop@example.com>\nSubject: Your receipt\nDate: Tue, 03 Nov 2026 10:00:00 +0000\nContent-Type: text/plain\n\nWidget $10.00\nHST $1.30\nTotal $11.30\n";
        let items = from_text(raw, Currency::CAD, d(2026, 11, 4));
        let Notice::Receipt { draft, date } = &items[0].notice else { panic!("{:?}", items[0].notice) };
        assert_eq!((draft.merchant.as_deref(), *date, draft.sums_match), (Some("Example Shop"), d(2026, 11, 3), true));
    }

    #[test]
    fn outlook_msg_file() {
        use std::io::Write;
        let utf16 = |t: &str| t.encode_utf16().flat_map(|u| u.to_le_bytes()).collect::<Vec<u8>>();
        let mut c = cfb::CompoundFile::create(std::io::Cursor::new(Vec::new())).unwrap();
        for (name, data) in [
            ("/__substg1.0_0037001F", utf16("Interac e-Transfer: Your $15.00 transfer to JANE EXAMPLE has been successfully deposited.")),
            ("/__substg1.0_0C1A001F", utf16("Example Bank")),
            ("/__substg1.0_5D01001F", utf16("notify@example.com")),
            ("/__substg1.0_1000001F", utf16("Date: Nov 5, 2026\r\nReference Number: ABC")),
        ] {
            c.create_stream(name).unwrap().write_all(&data).unwrap();
        }
        // Sent time 2026-11-05 12:00 UTC as a FILETIME property (0x0039, type 0x0040).
        let secs = chrono::NaiveDate::from_ymd_opt(2026, 11, 5).unwrap().and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp() as u64;
        let mut props = vec![0u8; 32];
        props.extend(0x0040u16.to_le_bytes());
        props.extend(0x0039u16.to_le_bytes());
        props.extend([0u8; 4]);
        props.extend(((secs + 11_644_473_600) * 10_000_000).to_le_bytes());
        c.create_stream("/__properties_version1.0").unwrap().write_all(&props).unwrap();
        let bytes = c.into_inner().into_inner();
        assert!(bytes.starts_with(&CFB_MAGIC));
        let items = read(&bytes, Currency::CAD);
        assert_eq!(items[0].from, "Example Bank <notify@example.com>");
        assert!(matches!(&items[0].notice, Notice::ETransfer { amount, counterparty, .. } if amount.minor == 15_00 && counterparty == "JANE EXAMPLE"));
        let m = msg::read(&bytes).unwrap();
        assert_eq!(m.sent, Some(d(2026, 11, 5)));
    }

    #[test]
    fn junk_that_looks_like_outlook_is_refused_quietly() {
        let mut fake = CFB_MAGIC.to_vec();
        fake.extend([0u8; 100]);
        assert!(read(&fake, Currency::CAD).is_empty());
    }

    #[test]
    fn store_from_the_sender_domain_when_there_is_no_name() {
        let Notice::Receipt { draft, .. } = classify("Your receipt", "do-not-reply@shell.com", d(2026, 11, 2), "Approved Amount: $40.00 / 40,00 $\nTOTAL SALE $40.00", CAD()) else { panic!() };
        assert_eq!(draft.merchant.as_deref(), Some("Shell"));
    }

    #[test]
    fn debit_receipts_paypal_and_autodeposit() {
        let n = classify("Your receipt", "Example Cafe <c@example.com>", d(2026, 11, 2), "Latte $5.00\nHST $0.65\nTotal $5.65\nPaid with INTERAC Debit", CAD());
        assert!(matches!(n, Notice::Receipt { .. }), "a debit receipt is a receipt: {n:?}");
        let n = classify("You received money", "Pay Service <p@example.com>", d(2026, 11, 2), "Jane Doe sent you $50.00 USD", CAD());
        assert!(!matches!(n, Notice::ETransfer { .. }), "not Interac");
        let n = classify("INTERAC e-Transfer: You've received $45.10 from JOHN EXAMPLE and it has been automatically deposited.", "", d(2026, 11, 2), "", CAD());
        assert!(matches!(&n, Notice::ETransfer { direction, counterparty, amount, .. } if direction == "received" && counterparty == "JOHN EXAMPLE" && amount.minor == 45_10), "{n:?}");
        let n = classify("INTERAC e-Transfer", "", d(2026, 11, 2), "JOHN EXAMPLE has sent you $45.10 (CAD) and the money has been automatically deposited.", CAD());
        assert!(matches!(&n, Notice::ETransfer { counterparty, .. } if counterparty == "JOHN EXAMPLE"), "{n:?}");
    }

    #[test]
    fn a_product_named_after_a_chain_does_not_replace_the_sender() {
        let body = "| Example Echo Speaker (Netflix edition) |\n| Item #: 1111 | H $50.00 |\n| Total | | $50.00 |";
        let Notice::Receipt { draft, .. } = classify("Your receipt", "Acme Electronics <a@example.com>", d(2026, 11, 2), body, CAD()) else { panic!() };
        assert_eq!(draft.merchant.as_deref(), Some("Acme Electronics"));
    }

    #[test]
    fn interac_requests_are_not_receipts() {
        let n = classify("INTERAC e-Transfer: JANE EXAMPLE has requested money", "", d(2026, 5, 1), "JANE EXAMPLE has requested $40.00\nAmount: $40.00", CAD());
        assert!(matches!(n, Notice::Skip { .. }));
    }

    #[test]
    fn forwarded_transfer_keeps_its_own_date() {
        let t = "---------- Forwarded message ---------\nFrom: Bank <catch@payments.interac.ca>\nDate: Tue, Nov 3, 2026 at 10:00 AM\nSubject: Interac e-Transfer: your transfer was deposited\nTo: me@example.com\n\nThe $31.00 (CAD) you sent to JANE EXAMPLE has been successfully deposited.";
        let items = from_text(t, Currency::CAD, d(2026, 12, 2));
        assert!(matches!(&items[0].notice, Notice::ETransfer { date, .. } if *date == d(2026, 11, 3)));
    }

    #[test]
    fn sender_name_wins_over_a_sentence_and_greetings_are_not_stores() {
        let body = "Here is your receipt for order 123\nWidget $15.00\nHST $1.95\nTotal $16.95";
        let Notice::Receipt { draft, .. } = classify("Your receipt", "Example Store <s@example.com>", d(2026, 3, 1), body, CAD()) else { panic!() };
        assert_eq!(draft.receipt.as_ref().unwrap().merchant, "Example Store", "the saved receipt, not just the draft");
        let Notice::Receipt { draft, .. } = classify("Receipt", "", d(2026, 3, 1), "Hi Sample,\nWidget $15.00\nHST $1.95\nTotal $16.95", CAD()) else { panic!() };
        assert_ne!(draft.merchant.as_deref(), Some("Hi Sample,"));
    }

    #[test]
    fn mbox_with_latin1_bytes_and_from_lines_in_the_body() {
        let mut m = b"From a@example.com Mon Nov 02 10:00:00 2026\nFrom: Shop <s@example.com>\nSubject: Receipt\nDate: Mon, 02 Nov 2026 10:00:00 +0000\nContent-Type: text/plain; charset=iso-8859-1\n\n".to_vec();
        for _ in 0..60 {
            m.extend(b"Caf\xe9 ");
        }
        m.extend(b"\nFrom the team at Shop:\nWidget $10.00\nTotal $10.00\n\nFrom b@example.com Mon Nov 02 11:00:00 2026\nFrom: News <n@example.com>\nSubject: Hi\nDate: Mon, 02 Nov 2026 11:00:00 +0000\n\nHello\n");
        let items = read(&m, Currency::CAD);
        assert_eq!(items.len(), 2, "body line 'From the team' is not a new message");
        assert!(matches!(items[0].notice, Notice::Receipt { .. }), "{:?}", items[0].notice);
    }

    #[test]
    fn reads_an_mbox_with_two_messages() {
        let mbox = "From x@example.com Mon Nov 02 10:00:00 2026\nFrom: Example Bank <catch@payments.interac.ca>\nSubject: Interac e-Transfer: Your $10.00 transfer to A B has been successfully deposited.\nDate: Mon, 02 Nov 2026 10:00:00 +0000\nContent-Type: text/plain\n\nDate: Nov 2, 2026\n\nFrom y@example.com Mon Nov 02 11:00:00 2026\nFrom: News <n@example.com>\nSubject: Hello\nDate: Mon, 02 Nov 2026 11:00:00 +0000\nContent-Type: text/plain\n\nNothing to see.\n";
        let items = read(mbox.as_bytes(), Currency::CAD);
        assert_eq!(items.len(), 2);
        assert!(matches!(items[0].notice, Notice::ETransfer { .. }));
        assert!(matches!(items[1].notice, Notice::Skip { .. }));
    }
}
