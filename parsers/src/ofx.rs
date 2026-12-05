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
fn tag(block: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let upper = block.to_ascii_uppercase();
    let start = upper.find(&open)? + open.len();
    let rest = &block[start..];
    let end = rest.find('<').unwrap_or(rest.len());
    let v = rest[..end].trim();
    (!v.is_empty()).then(|| v.to_string())
}

fn ofx_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.get(0..8)?, "%Y%m%d").ok()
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
    let currency = tag(&text, "CURDEF")
        .and_then(|c| Currency::new(&c).ok())
        .unwrap_or(Currency::CAD);
    let account_hint = tag(&text, "ACCTID").map(|a| {
        let n = a.len();
        if n > 4 { format!("…{}", &a[n - 4..]) } else { a }
    });
    let ledger_balance = upper
        .find("<LEDGERBAL>")
        .and_then(|i| tag(&text[i..], "BALAMT"))
        .and_then(|b| Money::parse(&b, currency).ok());

    let mut rows = vec![];
    let mut skipped = vec![];
    let mut pos = 0;
    let mut n = 0;
    while let Some(i) = upper[pos..].find("<STMTTRN>") {
        let s = pos + i;
        let e = upper[s..].find("</STMTTRN>").map(|x| s + x).unwrap_or_else(|| {
            upper[s + 9..].find("<STMTTRN>").map(|x| s + 9 + x).unwrap_or(upper.len())
        });
        let block = &text[s..e];
        pos = e.max(s + 9);
        n += 1;
        let date = tag(block, "DTPOSTED").and_then(|d| ofx_date(&d));
        let amt = tag(block, "TRNAMT").and_then(|a| Money::parse(&a, currency).ok());
        match (date, amt) {
            (Some(d), Some(a)) if a.minor != 0 => rows.push(NewTxn {
                posted_on: d,
                amount: a,
                counterparty: tag(block, "NAME").or_else(|| tag(block, "PAYEE")),
                memo: tag(block, "MEMO"),
                source_ref: tag(block, "FITID").map(|f| format!("fitid:{f}")),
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
