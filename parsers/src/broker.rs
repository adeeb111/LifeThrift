//! Broker activity CSV import (Wealthsimple, Questrade and others).
//! Like bank CSV, columns are detected from the header and the user can fix them.

use chrono::NaiveDate;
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
    // Same trade imported again (the same file, or a newer export that overlaps) gets the same id,
    // so it's skipped instead of doubling holdings. Identical rows in one file are told apart by count.
    let mut repeats: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (i, rec) in rdr.records().enumerate() {
        if i >= 200_000 {
            return Err(ParseError::TooLarge("more than 200,000 rows".into()));
        }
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
                    skipped.push((n, "no price or amount (dividends need an Amount column)".into()));
                    continue;
                }
            },
            (Err(_), _) => {
                skipped.push((n, "no price".into()));
                continue;
            }
        };
        let qty = if price.minor != 0 && get(c_price).is_empty() { "1".to_string() } else { qty };
        // A plain decimal ("10", "0.25"), never "1e309", "NaN" or text. Zero only where the share
        // count doesn't matter (some exports print 0 shares on a dividend or fee).
        let zero_ok = matches!(act, TradeAction::Dividend | TradeAction::Fee | TradeAction::ReturnOfCapital);
        match rust_decimal::Decimal::from_str_exact(&qty) {
            Ok(q) if q > rust_decimal::Decimal::ZERO || (zero_ok && q.is_zero()) => {}
            _ => {
                skipped.push((n, format!("quantity '{}' is not a number", qty.chars().take(40).collect::<String>())));
                continue;
            }
        }
        let fees = Money::parse(&get(c_fee), cur).map(|m| m.abs()).unwrap_or(Money::zero(cur));
        let security_id = resolve(&sym, cur);
        let fp = format!("{account_id}|{date}|{sym}|{}|{qty}|{}|{}|{}", act.as_str(), price.minor, price.currency.code(), fees.minor);
        let k = repeats.entry(fp.clone()).or_insert(0);
        *k += 1;
        let id = format!("brk-{}", &crate::sha256_hex(format!("{fp}#{k}").as_bytes())[..32]);
        rows.push(TradeRow {
            symbol: sym,
            trade: Trade {
                id,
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
    let s = s.trim();
    // "2026-11-02 09:30:00" / "2026-11-02T09:30": drop the time. Other forms are read whole
    // ("02-Nov-2026", "Nov 02, 2026" would lose their year if cut at 10 characters).
    let iso_time = s.len() > 10 && s.as_bytes().get(4) == Some(&b'-') && s.is_char_boundary(10);
    let s = if iso_time { &s[..10] } else { s };
    crate::bank_csv::DATE_FORMATS.iter().find_map(|f| crate::bank_csv::parse_date(s, f))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Made-up symbols and amounts only.
    const CSV: &[u8] = b"Date,Action,Symbol,Quantity,Price,Currency\n02-Nov-2026,Buy,SAMPLE,10,12.50,CAD\n\"Nov 03, 2026\",Buy,SAMPLE,10,12.50,CAD\n2026-11-04 09:30:00,Buy,SAMPLE,10,12.50,CAD\n2026-11-04 09:30:00,Buy,SAMPLE,10,12.50,CAD\n";

    #[test]
    fn dates_keep_their_year_and_reimports_get_the_same_ids() {
        let mut r = |s: &str, _c: Currency| format!("sec-{s}");
        let a = parse(CSV, "acct", &mut r).unwrap();
        let days: Vec<String> = a.rows.iter().map(|t| t.trade.traded_on.to_string()).collect();
        assert_eq!(days, ["2026-11-02", "2026-11-03", "2026-11-04", "2026-11-04"]);
        let b = parse(CSV, "acct", &mut r).unwrap();
        let ids = |p: &BrokerPreview| p.rows.iter().map(|t| t.trade.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&a), ids(&b), "same file, same ids: a re-import is skipped");
        assert_ne!(a.rows[2].trade.id, a.rows[3].trade.id, "two real identical trades stay two");
    }
}
