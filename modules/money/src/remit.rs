//! Money sent home (Bangladesh, India, anywhere): how much went each year,
//! through which service, and what each transfer really cost once you
//! compare what arrived with a reference exchange rate.

use chrono::{Datelike, NaiveDate};
use lt_core::{Currency, FxRate, Id, Money, Result, Vault};
use rusqlite::params;
use serde::Serialize;
use std::collections::BTreeMap;

pub const CATEGORY: &str = "Sending money home";

#[derive(Debug, Serialize)]
pub struct Transfer {
    pub txn_id: Id,
    pub on: NaiveDate,
    pub service: String,
    pub sent: Money,
    pub received: Option<Money>,
    pub fee: Option<Money>,
    pub recipient: Option<String>,
    /// Their currency per one of yours, all-in (what arrived ÷ what left).
    pub rate: Option<f64>,
    /// Reference rate that day, when one is known.
    pub ref_rate: Option<f64>,
    /// What the transfer cost you compared with the reference rate (fee + rate margin).
    pub cost: Option<Money>,
}

#[derive(Debug, Serialize)]
pub struct Service {
    pub name: String,
    pub count: usize,
    pub sent: Money,
    pub avg_rate: Option<f64>,
    pub cost: Option<Money>,
    /// Cost as a share of what you sent, basis points.
    pub cost_bp: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct Remittance {
    pub year: i32,
    pub currency: Currency,
    pub total: Money,
    pub count: usize,
    pub by_month: Vec<(u32, i64)>,
    pub by_service: Vec<Service>,
    pub transfers: Vec<Transfer>,
    pub years: Vec<(i32, i64)>,
    pub cost_known: Option<Money>,
    /// Transfers still missing "what arrived".
    pub missing_detail: usize,
}

/// `rates` may hold CAD→BDT / CAD→INR (or the reverse); missing is fine.
pub fn remittance(v: &Vault, year: i32, base: Currency, rates: &[FxRate]) -> Result<Remittance> {
    let al = crate::spending::aliases(v)?;
    let mut st = v.conn().prepare(
        "SELECT x.id,x.posted_on,x.amount_minor,COALESCE(x.counterparty,x.memo,''),d.received_minor,d.received_currency,d.fee_minor,d.recipient
         FROM txn_line x JOIN category c ON c.id=x.category_id LEFT JOIN remit_detail d ON d.txn_id=x.id
         WHERE c.name=?1 AND x.status!='void' AND x.currency=?2 ORDER BY x.posted_on DESC",
    )?;
    type Row = (String, String, i64, String, Option<i64>, Option<String>, Option<i64>, Option<String>);
    let rows: Vec<Row> = st
        .query_map(params![CATEGORY, base.code()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let mut years: BTreeMap<i32, i64> = BTreeMap::new();
    let mut transfers = vec![];
    for (id, d, minor, who, rec, rec_cur, fee, recipient) in rows {
        let on = NaiveDate::parse_from_str(&d, "%Y-%m-%d").unwrap_or_default();
        let sent = -minor;
        *years.entry(on.year()).or_default() += sent;
        if on.year() != year {
            continue;
        }
        let received = match (rec, rec_cur.as_deref().and_then(|c| Currency::new(c).ok())) {
            (Some(m), Some(c)) => Some(Money::from_minor(m, c)),
            _ => None,
        };
        let rate = received.map(|r| (r.minor as f64 / 10f64.powi(r.currency.exponent() as i32)) / (sent as f64 / 100.0));
        let ref_rate = received.and_then(|r| reference(rates, base, r.currency, on));
        let cost = match (received, ref_rate) {
            (Some(r), Some(rr)) if rr > 0.0 => {
                let worth_in_base = (r.minor as f64 / 10f64.powi(r.currency.exponent() as i32)) / rr;
                Some(Money::from_minor(sent - (worth_in_base * 100.0).round() as i64, base))
            }
            _ => None,
        };
        transfers.push(Transfer {
            txn_id: id,
            on,
            service: crate::spending::display_name(&al, &who),
            sent: Money::from_minor(sent, base),
            received,
            fee: fee.filter(|f| *f > 0).map(|f| Money::from_minor(f, base)),
            recipient,
            rate,
            ref_rate,
            cost,
        });
    }
    let total: i64 = transfers.iter().map(|t| t.sent.minor).sum();
    let mut months: BTreeMap<u32, i64> = BTreeMap::new();
    let mut svc: BTreeMap<String, (usize, i64, Vec<f64>, i64, bool, i64)> = BTreeMap::new();
    for t in &transfers {
        *months.entry(t.on.month()).or_default() += t.sent.minor;
        let e = svc.entry(t.service.clone()).or_default();
        e.0 += 1;
        e.1 += t.sent.minor;
        if let Some(r) = t.rate {
            e.2.push(r);
        }
        if let Some(c) = t.cost {
            e.3 += c.minor;
            e.4 = true;
            e.5 += t.sent.minor;
        }
    }
    let mut by_service: Vec<Service> = svc
        .into_iter()
        .map(|(name, (count, sent, rates, cost, has_cost, cost_base))| Service {
            name,
            count,
            sent: Money::from_minor(sent, base),
            avg_rate: if rates.is_empty() { None } else { Some(rates.iter().sum::<f64>() / rates.len() as f64) },
            cost: has_cost.then(|| Money::from_minor(cost, base)),
            cost_bp: (has_cost && cost_base > 0).then(|| cost * 10_000 / cost_base),
        })
        .collect();
    by_service.sort_by(|a, b| b.sent.minor.cmp(&a.sent.minor));
    let known: Vec<i64> = transfers.iter().filter_map(|t| t.cost.map(|c| c.minor)).collect();
    Ok(Remittance {
        year,
        currency: base,
        total: Money::from_minor(total, base),
        count: transfers.len(),
        by_month: (1..=12).map(|m| (m, months.get(&m).copied().unwrap_or(0))).collect(),
        missing_detail: transfers.iter().filter(|t| t.received.is_none()).count(),
        by_service,
        transfers,
        years: years.into_iter().collect(),
        cost_known: if known.is_empty() { None } else { Some(Money::from_minor(known.iter().sum(), base)) },
    })
}

/// Their currency per one unit of `base` on or before `on`.
fn reference(rates: &[FxRate], base: Currency, to: Currency, on: NaiveDate) -> Option<f64> {
    let direct = rates.iter().filter(|r| r.from == base && r.to == to && r.as_of <= on).max_by_key(|r| r.as_of).map(|r| r.rate.to_string().parse::<f64>().ok()).flatten();
    direct.or_else(|| {
        rates
            .iter()
            .filter(|r| r.from == to && r.to == base && r.as_of <= on)
            .max_by_key(|r| r.as_of)
            .and_then(|r| r.rate.to_string().parse::<f64>().ok())
            .filter(|x| *x > 0.0)
            .map(|x| 1.0 / x)
    })
}
