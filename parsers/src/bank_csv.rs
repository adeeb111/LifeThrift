//! Bank CSV import. Canadian banks all export differently, so we detect columns
//! from the header (or the data shape) and let the user correct the mapping.
//! Presets are best guesses until checked against a real export from each bank.

use chrono::NaiveDate;
use lt_money::NewTxn;
use lt_core::{Currency, Money};
use serde::{Deserialize, Serialize};

use crate::{ParseError, Result};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum AmountStyle {
    /// One column, negative = money out.
    Signed { col: usize },
    /// One column, positive = money out (credit-card style).
    SignedInverted { col: usize },
    /// Separate debit (out) and credit (in) columns.
    DebitCredit { debit: usize, credit: usize },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Mapping {
    pub has_header: bool,
    pub date_col: usize,
    /// chrono format, e.g. "%Y-%m-%d", "%m/%d/%Y".
    pub date_format: String,
    pub amount: AmountStyle,
    pub description_cols: Vec<usize>,
    pub reference_col: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    pub mapping: Mapping,
    pub detected_as: String,
    pub rows: Vec<NewTxn>,
    /// Row number (1-based) and why it was skipped. Nothing is silently dropped.
    pub skipped: Vec<(usize, String)>,
}

pub const DATE_FORMATS: &[&str] = &["%Y-%m-%d", "%m/%d/%Y", "%d/%m/%Y", "%Y%m%d", "%Y/%m/%d", "%d-%b-%Y", "%b %d, %Y", "%m/%d/%y", "%d/%m/%y"];

/// Named presets. Each is a guess until verified with a real file (see docs/bank-formats.md).
pub fn preset(name: &str) -> Option<Mapping> {
    let m = |date_col, fmt: &str, amount, desc: Vec<usize>, has_header| Mapping {
        has_header,
        date_col,
        date_format: fmt.into(),
        amount,
        description_cols: desc,
        reference_col: None,
    };
    Some(match name {
        "td" => m(0, "%m/%d/%Y", AmountStyle::DebitCredit { debit: 2, credit: 3 }, vec![1], false),
        "cibc" => m(0, "%Y-%m-%d", AmountStyle::DebitCredit { debit: 2, credit: 3 }, vec![1], false),
        "rbc" => m(2, "%m/%d/%Y", AmountStyle::Signed { col: 6 }, vec![4, 5], true),
        "tangerine" => m(0, "%m/%d/%Y", AmountStyle::Signed { col: 4 }, vec![2, 3], true),
        "bmo" => m(2, "%Y%m%d", AmountStyle::Signed { col: 3 }, vec![4], true),
        _ => return None,
    })
}

fn read_all(bytes: &[u8]) -> Result<Vec<Vec<String>>> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let mut rdr = csv::ReaderBuilder::new().has_headers(false).flexible(true).from_reader(text.as_bytes());
    let mut out = vec![];
    for r in rdr.records() {
        let r = r.map_err(|e| ParseError::Format(format!("csv: {e}")))?;
        let row: Vec<String> = r.iter().map(|s| s.trim().to_string()).collect();
        if row.iter().all(|c| c.is_empty()) {
            continue;
        }
        out.push(row);
        // 200,000 transactions plus a header row.
        if out.len() > 200_001 {
            return Err(ParseError::TooLarge("more than 200,000 rows".into()));
        }
    }
    Ok(out)
}

/// A date in `fmt`, only if its year is plausible: chrono's %Y also takes "26",
/// which would put "01/15/26" in the year 26 instead of trying %y.
pub fn parse_date(s: &str, fmt: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), fmt).ok().filter(|d| (1900..=2200).contains(&chrono::Datelike::year(d)))
}

fn is_date(s: &str) -> Option<&'static str> {
    DATE_FORMATS.iter().copied().find(|f| parse_date(s, f).is_some())
}

fn is_amount(s: &str) -> bool {
    let t: String = s.chars().filter(|c| !matches!(c, '$' | ',' | ' ' | '(' | ')')).collect();
    !t.is_empty() && t.trim_start_matches('-').parse::<f64>().is_ok()
}

/// Guess the mapping from the header names, or from the data shape when there's no header.
pub fn detect(bytes: &[u8]) -> Result<Mapping> {
    let rows = read_all(bytes)?;
    let first = rows.first().ok_or_else(|| ParseError::Format("empty file".into()))?;
    let lower: Vec<String> = first.iter().map(|s| s.to_lowercase()).collect();
    let has_header = !first.iter().any(|c| is_date(c).is_some());
    let sample: Vec<&Vec<String>> = rows.iter().skip(has_header as usize).take(30).collect();
    let ncols = sample.iter().map(|r| r.len()).max().unwrap_or(0);

    let find = |keys: &[&str]| lower.iter().position(|h| keys.iter().any(|k| h.contains(k)));

    let date_col = if has_header {
        find(&["date posted", "transaction date", "posted", "date"])
    } else {
        (0..ncols).find(|c| sample.iter().all(|r| r.get(*c).is_some_and(|v| is_date(v).is_some())))
    }
    .ok_or_else(|| ParseError::Format("no date column found".into()))?;

    let date_format = sample
        .iter()
        .filter_map(|r| r.get(date_col))
        .find_map(|v| is_date(v))
        .unwrap_or("%Y-%m-%d")
        .to_string();
    // Day/month ambiguity: if any row only parses as %d/%m, prefer it.
    let date_format = if date_format == "%m/%d/%Y"
        && sample.iter().filter_map(|r| r.get(date_col)).any(|v| parse_date(v, "%m/%d/%Y").is_none())
    {
        "%d/%m/%Y".into()
    } else {
        date_format
    };

    let amount = if has_header {
        match (find(&["debit", "withdrawal", "money out"]), find(&["credit", "deposit", "money in"])) {
            (Some(d), Some(c)) => AmountStyle::DebitCredit { debit: d, credit: c },
            _ => AmountStyle::Signed {
                col: find(&["cad$", "amount", "transaction amount"]).ok_or_else(|| ParseError::Format("no amount column found".into()))?,
            },
        }
    } else {
        let numeric: Vec<usize> = (0..ncols)
            .filter(|c| *c != date_col)
            .filter(|c| sample.iter().any(|r| r.get(*c).is_some_and(|v| is_amount(v))))
            .filter(|c| sample.iter().all(|r| r.get(*c).map_or(true, |v| v.is_empty() || is_amount(v))))
            .collect();
        // Two sparse numeric columns side by side = debit/credit (TD, CIBC style).
        let sparse = |c: usize| sample.iter().filter(|r| r.get(c).map_or(true, |v| v.is_empty())).count() > 0;
        match numeric.as_slice() {
            [d, c, ..] if sparse(*d) && sparse(*c) => AmountStyle::DebitCredit { debit: *d, credit: *c },
            [a, ..] => AmountStyle::Signed { col: *a },
            [] => return Err(ParseError::Format("no amount column found".into())),
        }
    };

    let used: Vec<usize> = match &amount {
        AmountStyle::Signed { col } | AmountStyle::SignedInverted { col } => vec![date_col, *col],
        AmountStyle::DebitCredit { debit, credit } => vec![date_col, *debit, *credit],
    };
    let description_cols: Vec<usize> = if has_header {
        let d: Vec<usize> = lower
            .iter()
            .enumerate()
            .filter(|(_, h)| ["desc", "name", "memo", "payee", "transaction", "merchant"].iter().any(|k| h.contains(k)) && !h.contains("date") && !h.contains("amount") && !h.contains("type"))
            .map(|(i, _)| i)
            .filter(|i| !used.contains(i))
            .collect();
        d
    } else {
        (0..ncols).filter(|c| !used.contains(c) && sample.iter().any(|r| r.get(*c).is_some_and(|v| !v.is_empty() && !is_amount(v)))).take(1).collect()
    };

    Ok(Mapping { has_header, date_col, date_format, amount, description_cols, reference_col: None })
}

fn money(s: &str, cur: Currency) -> Result<Option<Money>> {
    if s.trim().is_empty() {
        return Ok(None);
    }
    Money::parse(s, cur).map(Some).map_err(|e| ParseError::Format(e.to_string()))
}

/// Apply a mapping. Bad rows are listed, never dropped silently.
pub fn parse(bytes: &[u8], mapping: &Mapping, currency: Currency, source_name: &str) -> Result<Preview> {
    let rows = read_all(bytes)?;
    let mut out = vec![];
    let mut skipped = vec![];
    for (i, r) in rows.iter().enumerate().skip(mapping.has_header as usize) {
        let n = i + 1;
        let get = |c: usize| r.get(c).map(String::as_str).unwrap_or("");
        let date = match parse_date(get(mapping.date_col), &mapping.date_format) {
            Some(d) => d,
            None => {
                skipped.push((n, format!("date '{}' not {}", get(mapping.date_col), mapping.date_format)));
                continue;
            }
        };
        let amt = match &mapping.amount {
            AmountStyle::Signed { col } => money(get(*col), currency),
            AmountStyle::SignedInverted { col } => money(get(*col), currency).map(|m| m.map(|m| m.neg())),
            AmountStyle::DebitCredit { debit, credit } => match (money(get(*debit), currency), money(get(*credit), currency)) {
                (Ok(Some(d)), Ok(None)) => Ok(Some(d.abs().neg())),
                (Ok(None), Ok(Some(c))) => Ok(Some(c.abs())),
                (Ok(Some(d)), Ok(Some(c))) => c.abs().checked_sub(d.abs()).map(Some).map_err(|e| ParseError::Format(e.to_string())),
                (Ok(None), Ok(None)) => Ok(None),
                (Err(e), _) | (_, Err(e)) => Err(e),
            },
        };
        let amount = match amt {
            Ok(Some(a)) if a.minor != 0 => a,
            Ok(_) => {
                skipped.push((n, "no amount".into()));
                continue;
            }
            Err(e) => {
                skipped.push((n, e.to_string()));
                continue;
            }
        };
        let desc = mapping
            .description_cols
            .iter()
            .map(|c| get(*c))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        out.push(NewTxn {
            posted_on: date,
            amount,
            counterparty: (!desc.is_empty()).then(|| desc.clone()),
            memo: None,
            source_ref: match mapping.reference_col {
                Some(c) if !get(c).is_empty() => Some(get(c).to_string()),
                _ => None,
            },
            decided: None,
        });
    }
    // No bank reference: key each row by what it is, not where it sits in the file, so the
    // same export saved twice (or a newer one with extra rows on top) doesn't add rows again.
    // Two identical charges on one day stay two: they're numbered #0, #1.
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for r in out.iter_mut().filter(|r| r.source_ref.is_none()) {
        let key = crate::content_key(r.posted_on, r.amount.minor, r.counterparty.as_deref().unwrap_or(""));
        let n = seen.entry(key.clone()).or_default();
        r.source_ref = Some(format!("{key}#{n}"));
        *n += 1;
    }
    Ok(Preview { mapping: mapping.clone(), detected_as: source_name.into(), rows: out, skipped })
}

#[cfg(test)]
mod date_tests {
    use super::*;

    // Made-up shops and amounts only.
    #[test]
    fn two_digit_years_are_this_century() {
        let csv = b"01/15/26,SAMPLE CAFE,-5.75\n01/16/26,FRESH MARKET,-64.12\n";
        let m = detect(csv).unwrap();
        let p = parse(csv, &m, Currency::CAD, "t.csv").unwrap();
        assert_eq!(p.rows[0].posted_on.to_string(), "2026-01-15");
        assert_eq!(p.rows.len(), 2);
    }
}
