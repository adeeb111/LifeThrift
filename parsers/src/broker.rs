//! Broker activity CSV import (Wealthsimple, Questrade and others).
//! Like bank CSV, columns are detected from the header and the user can fix them.

use chrono::NaiveDate;
use lt_core::new_id;
use lt_invest::{Trade, TradeAction};
use lt_core::{Currency, Money};
use serde::Serialize;

use crate::{ParseError, Result};

#[derive(Debug, Serialize)]
pub struct TradeRow {
    pub symbol: String,
    pub trade: Trade,
}

#[derive(Debug, Serialize)]
pub struct BrokerPreview {
    pub rows: Vec<TradeRow>,
    pub skipped: Vec<(usize, String)>,
}

fn action(s: &str) -> Option<TradeAction> {
    let s = s.to_lowercase();
    Some(if s.contains("reinvest") || s == "drip" {
        TradeAction::Reinvest
    } else if s.contains("buy") || s == "bought" {
        TradeAction::Buy
    } else if s.contains("sell") || s == "sold" {
        TradeAction::Sell
    } else if s.contains("div") {
        TradeAction::Dividend
    } else if s.contains("split") {
        TradeAction::Split
    } else if s.contains("return of capital") || s == "roc" {
        TradeAction::ReturnOfCapital
    } else if s.contains("fee") || s.contains("commission") {
        TradeAction::Fee
    } else {
        return None;
    })
}

/// `account_id` and a symbol->security_id resolver come from the caller, which creates
/// securities as needed.
pub fn parse(bytes: &[u8], account_id: &str, resolve: &mut dyn FnMut(&str, Currency) -> String) -> Result<BrokerPreview> {
    let text = String::from_utf8_lossy(bytes);
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(text.trim_start_matches('\u{feff}').as_bytes());
    let headers: Vec<String> = rdr.headers().map_err(|e| ParseError::Format(e.to_string()))?.iter().map(|h| h.to_lowercase()).collect();
    let col = |keys: &[&str]| headers.iter().position(|h| keys.iter().any(|k| h.contains(k)));
    let c_date = col(&["trade date", "transaction date", "settlement date", "date"]).ok_or_else(|| ParseError::Format("no date column".into()))?;
    let c_act = col(&["action", "activity type", "transaction type", "type"]).ok_or_else(|| ParseError::Format("no action column".into()))?;
    let c_sym = col(&["symbol", "ticker"]).ok_or_else(|| ParseError::Format("no symbol column".into()))?;
    let c_qty = col(&["quantity", "qty", "shares", "units"]);
    let c_price = col(&["price"]);
    let c_amt = col(&["net amount", "amount", "total"]);
    let c_fee = col(&["commission", "fee"]);
    let c_cur = col(&["currency"]);

    let mut rows = vec![];
    let mut skipped = vec![];
    for (i, rec) in rdr.records().enumerate() {
        let n = i + 2;
        let rec = match rec {
            Ok(r) => r,
            Err(e) => {
                skipped.push((n, e.to_string()));
                continue;
            }
        };
        let get = |c: Option<usize>| c.and_then(|c| rec.get(c)).unwrap_or("").trim().to_string();
        let cur = Currency::new(&get(c_cur)).unwrap_or(Currency::CAD);
        let date = bank_date(&get(Some(c_date)));
        let act = action(&get(Some(c_act)));
        let sym = get(Some(c_sym)).to_uppercase();
        let (Some(date), Some(act)) = (date, act) else {
            skipped.push((n, "unknown date or activity".into()));
            continue;
        };
        if sym.is_empty() {
            skipped.push((n, "no symbol".into()));
            continue;
        }
        let qty = get(c_qty).replace(',', "");
        let qty = if qty.is_empty() { "1".to_string() } else { qty.trim_start_matches('-').to_string() };
        let price = match (Money::parse(&get(c_price), cur), act) {
            (Ok(p), _) => p.abs(),
            // Dividends often only have an amount: store it as qty 1 @ amount.
            (Err(_), TradeAction::Dividend | TradeAction::Fee | TradeAction::ReturnOfCapital) => match Money::parse(&get(c_amt), cur) {
                Ok(a) => a.abs(),
                Err(_) => {
                    skipped.push((n, "no price or amount".into()));
                    continue;
                }
            },
            (Err(_), _) => {
                skipped.push((n, "no price".into()));
                continue;
            }
        };
        let qty = if price.minor != 0 && get(c_price).is_empty() { "1".to_string() } else { qty };
        let fees = Money::parse(&get(c_fee), cur).map(|m| m.abs()).unwrap_or(Money::zero(cur));
        let security_id = resolve(&sym, cur);
        rows.push(TradeRow {
            symbol: sym,
            trade: Trade {
                id: new_id(),
                account_id: account_id.into(),
                security_id,
                traded_on: date,
                action: act,
                quantity: qty,
                price,
                fees,
                fx_rate: None,
            },
        });
    }
    Ok(BrokerPreview { rows, skipped })
}

fn bank_date(s: &str) -> Option<NaiveDate> {
    let s = s.get(0..10.min(s.len())).unwrap_or(s);
    crate::bank_csv::DATE_FORMATS.iter().find_map(|f| NaiveDate::parse_from_str(s, f).ok())
}
