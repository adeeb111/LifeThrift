//! OFX / QFX statement import (both the SGML v1 and XML v2 flavours).
//! FITID is the bank's own transaction id, so re-importing never duplicates.

use chrono::NaiveDate;
use lt_money::NewTxn;
use lt_core::{Currency, Money};
use serde::Serialize;

use crate::{ParseError, Result};

#[derive(Debug, Serialize)]
pub struct Statement {
    pub currency: Currency,
    pub account_hint: Option<String>,
    pub ledger_balance: Option<Money>,
    pub rows: Vec<NewTxn>,
    pub skipped: Vec<(usize, String)>,
}

/// Value of <TAG>value (SGML: no closing tag; XML: </TAG>).
/// `upper` is `block` already upper-cased (same byte offsets), so no block is upper-cased twice.
fn tag(block: &str, upper: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let start = upper.find(&open)? + open.len();
    let rest = &block[start..];
    let end = rest.find('<').unwrap_or(rest.len());
    let v = rest[..end].trim();
    (!v.is_empty()).then(|| v.to_string())
}

fn ofx_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.get(0..8)?, "%Y%m%d").ok().filter(|d| (1900..=2200).contains(&chrono::Datelike::year(d)))
}

pub fn parse(bytes: &[u8]) -> Result<Statement> {
    if bytes.len() > 20 * 1024 * 1024 {
        return Err(ParseError::TooLarge("OFX over 20 MB".into()));
    }
    let text = String::from_utf8_lossy(bytes);
    let upper = text.to_ascii_uppercase();
    if !upper.contains("<OFX>") {
        return Err(ParseError::Format("not an OFX/QFX file".into()));
    }
    let currency = tag(&text, &upper, "CURDEF")
        .and_then(|c| Currency::new(&c).ok())
        .unwrap_or(Currency::CAD);
    let account_hint = tag(&text, &upper, "ACCTID").map(|a| {
        // Last 4 characters, not bytes: an id can hold multi-byte characters.
        let n = a.chars().count();
        if n > 4 { format!("…{}", a.chars().skip(n - 4).collect::<String>()) } else { a }
    });
    let ledger_balance = upper
        .find("<LEDGERBAL>")
        .and_then(|i| tag(&text[i..], &upper[i..], "BALAMT"))
        .and_then(|b| Money::parse(&b, currency).ok());

    let mut rows = vec![];
    let mut skipped = vec![];
    let mut pos = 0;
    let mut n = 0;
    // The next closing tag is remembered, not searched for again from every block: SGML files
    // have none, and searching the whole rest of the file per transaction is quadratic.
    let mut close: Option<usize> = upper.find("</STMTTRN>");
    while let Some(i) = upper[pos..].find("<STMTTRN>") {
        let s = pos + i;
        if close.is_some_and(|c| c < s) {
            close = upper[s..].find("</STMTTRN>").map(|x| s + x);
        }
        // A block ends at its closing tag or the next opening tag, whichever comes first.
        let next_open = upper[s + 9..].find("<STMTTRN>").map(|x| s + 9 + x).unwrap_or(upper.len());
        let e = close.map_or(next_open, |c| c.min(next_open));
        let (block, ublock) = (&text[s..e], &upper[s..e]);
        pos = e.max(s + 9);
        n += 1;
        let date = tag(block, ublock, "DTPOSTED").and_then(|d| ofx_date(&d));
        let amt = tag(block, ublock, "TRNAMT").and_then(|a| Money::parse(&a, currency).ok());
        match (date, amt) {
            (Some(d), Some(a)) if a.minor != 0 => rows.push(NewTxn {
                posted_on: d,
                amount: a,
                counterparty: tag(block, ublock, "NAME").or_else(|| tag(block, ublock, "PAYEE")),
                memo: tag(block, ublock, "MEMO"),
                source_ref: tag(block, ublock, "FITID").map(|f| format!("fitid:{f}")),
                decided: None,
            }),
            _ => skipped.push((n, "missing date or amount".into())),
        }
        if n > 200_000 {
            return Err(ParseError::TooLarge("too many transactions".into()));
        }
    }
    Ok(Statement { currency, account_hint, ledger_balance, rows, skipped })
}
