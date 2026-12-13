//! Amazon order history (the CSV from "Request your data" → Your Orders,
//! e.g. Retail.OrderHistory.1.csv, on amazon.ca / .com / .co.uk / .in).
//! Rows are items; we group them into orders with their items so a single
//! card charge can be split into what was actually bought.

use crate::ParseError;
use chrono::NaiveDate;
use lt_core::{Currency, Money};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize, Clone)]
pub struct AmazonItem {
    pub name: String,
    pub quantity: String,
    /// What this row cost you in total (tax and discounts included, as Amazon reports it).
    pub total: Money,
}

#[derive(Debug, Serialize, Clone)]
pub struct AmazonOrder {
    pub order_id: String,
    pub date: NaiveDate,
    pub total: Money,
    pub items: Vec<AmazonItem>,
    pub cancelled: bool,
}

fn col(headers: &csv::StringRecord, names: &[&str]) -> Option<usize> {
    headers.iter().position(|h| {
        let h = h.trim().trim_matches('\u{feff}').to_lowercase();
        names.iter().any(|n| h == *n)
    })
}

fn date(s: &str) -> Option<NaiveDate> {
    let t = s.trim();
    NaiveDate::parse_from_str(t.get(..10)?, "%Y-%m-%d")
        .or_else(|_| NaiveDate::parse_from_str(t, "%m/%d/%Y"))
        .or_else(|_| NaiveDate::parse_from_str(t, "%d/%m/%Y"))
        .ok()
        .filter(|d| (1900..=2200).contains(&chrono::Datelike::year(d)))
}

pub fn parse(bytes: &[u8], fallback: Currency) -> Result<Vec<AmazonOrder>, ParseError> {
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(bytes);
    let headers = rdr.headers().map_err(|e| ParseError::Format(e.to_string()))?.clone();
    let id = col(&headers, &["order id"]).ok_or_else(|| ParseError::Format("no Order ID column: is this Amazon's order history file?".into()))?;
    let when = col(&headers, &["order date"]).ok_or_else(|| ParseError::Format("no Order Date column".into()))?;
    let name = col(&headers, &["product name", "title"]);
    let qty = col(&headers, &["quantity", "original quantity"]);
    let owed = col(&headers, &["total owed", "item total"]).ok_or_else(|| ParseError::Format("no Total Owed column".into()))?;
    let cur = col(&headers, &["currency"]);
    let status = col(&headers, &["order status"]);
    let mut orders: BTreeMap<String, AmazonOrder> = BTreeMap::new();
    for (n, rec) in rdr.records().enumerate() {
        if n >= 200_000 {
            return Err(ParseError::TooLarge("more than 200,000 rows".into()));
        }
        let Ok(rec) = rec else { continue };
        let get = |i: Option<usize>| i.and_then(|i| rec.get(i)).unwrap_or("").trim().to_string();
        let oid = get(Some(id));
        let Some(d) = date(&get(Some(when))) else { continue };
        let c = Currency::new(&get(cur)).unwrap_or(fallback);
        let amount = match Money::parse(&get(Some(owed)).replace(['"', '\''], ""), c) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let cancelled = get(status).to_lowercase().contains("cancel");
        let o = orders.entry(oid.clone()).or_insert(AmazonOrder { order_id: oid, date: d, total: Money::zero(c), items: vec![], cancelled });
        o.cancelled &= cancelled;
        // Rows in one order sharing a currency is Amazon's; a mixed or overflowing order is refused.
        o.total = o.total.checked_add(amount).map_err(|e| ParseError::Format(format!("order {}: {e}", o.order_id)))?;
        o.items.push(AmazonItem { name: get(name).chars().take(200).collect(), quantity: { let q = get(qty); if q.is_empty() { "1".into() } else { q } }, total: amount });
    }
    let mut out: Vec<AmazonOrder> = orders.into_values().filter(|o| !o.cancelled && o.total.minor > 0).collect();
    out.sort_by(|a, b| b.date.cmp(&a.date));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn groups_rows_into_orders() {
        let csv = "Website,Order ID,Order Date,Currency,Unit Price,Total Owed,Quantity,Order Status,Product Name\n\
Amazon.ca,701-1,2026-11-02T10:00:00Z,CAD,10.00,11.30,1,Closed,USB cable\n\
Amazon.ca,701-1,2026-11-02T10:00:00Z,CAD,20.00,22.60,1,Closed,Phone case\n\
Amazon.ca,701-2,2026-11-05T10:00:00Z,CAD,5.00,5.65,1,Cancelled,Thing\n";
        let o = parse(csv.as_bytes(), Currency::CAD).unwrap();
        assert_eq!(o.len(), 1);
        assert_eq!(o[0].total.minor, 3390);
        assert_eq!(o[0].items.len(), 2);
    }
}
