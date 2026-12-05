//! Household queries: grocery prices, personal inflation, ownership cost, deadlines (read-only).

use chrono::{Duration, NaiveDate};
use rusqlite::params;
use rust_decimal::prelude::*;
use rust_decimal::Decimal;
use serde::Serialize;
use std::collections::HashMap;

use lt_core::{CoreError, Currency, Money, Result, Vault};

#[derive(Debug, Serialize)]
pub struct PricePoint {
    pub date: NaiveDate,
    pub merchant: String,
    /// Price per one unit of `unit` (per kg, per L, per item), in minor units.
    pub unit_price_minor: i64,
    pub unit: String,
}

#[derive(Debug, Serialize)]
pub struct PersonalInflation {
    pub base_month: String,
    pub compare_month: String,
    /// e.g. "4.2" means the same basket costs 4.2% more.
    pub change_pct: Option<String>,
    pub products_compared: usize,
    pub products_missing: Vec<String>,
    pub note: &'static str,
}

#[derive(Debug, Serialize)]
pub struct OwnershipCost {
    pub asset_id: String,
    pub currency: Currency,
    pub spending: Money,
    pub depreciation: Money,
    pub total: Money,
    pub per_month: Money,
    pub months: i64,
}

#[derive(Debug, Serialize)]
pub struct Deadline {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub due_on: NaiveDate,
    pub days_left: i64,
    pub amount: Option<Money>,
}

/// Lowercase, drop sizes and codes: "PC MILK 2% 4L" -> "pc milk".
/// One plain name for a receipt line, used to group the same item across receipts.
/// "KS ORG CHKN THGH 2KG" -> "organic chicken thighs".
pub fn normalize_product(raw: &str) -> String {
    crate::items::parse_item(raw).0
}

// ---- queries (read-only) ----
    pub fn price_history(v: &Vault, product: &str) -> Result<Vec<PricePoint>> {
        v.require(crate::KEY)?;
        let mut st = v.conn().prepare(
            "SELECT r.purchased_on,r.merchant,l.amount_minor,l.discount_minor,l.quantity,COALESCE(l.unit,'item')
             FROM receipt_line l JOIN receipt r ON r.id=l.receipt_id
             WHERE l.product=?1 AND r.review='accepted' ORDER BY r.purchased_on",
        )?;
        let rows = st.query_map(params![product], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?))
        })?;
        let mut out = vec![];
        for row in rows {
            let (d, m, amt, disc, q, unit) = row?;
            let qty = Decimal::from_str(&q).unwrap_or(Decimal::ONE);
            if qty <= Decimal::ZERO {
                continue;
            }
            let per = (Decimal::from(amt - disc) / qty).round().to_i64().unwrap_or(0);
            out.push(PricePoint {
                date: NaiveDate::parse_from_str(&d, "%Y-%m-%d").unwrap_or_default(),
                merchant: m,
                unit_price_minor: per,
                unit,
            });
        }
        Ok(out)
    }

    /// Fixed basket (Laspeyres): products bought in both months, weighted by base-month quantity.
    /// Coverage is reported; this is not CPI.
    pub fn personal_inflation(v: &Vault, base_month: &str, compare_month: &str) -> Result<PersonalInflation> {
        v.require(crate::KEY)?;
        let month = |m: &str| -> Result<HashMap<String, (Decimal, Decimal)>> {
            let mut st = v.conn().prepare(
                "SELECT l.product, l.quantity, l.amount_minor - l.discount_minor
                 FROM receipt_line l JOIN receipt r ON r.id=l.receipt_id
                 WHERE l.product IS NOT NULL AND r.review='accepted' AND substr(r.purchased_on,1,7)=?1",
            )?;
            let mut agg: HashMap<String, (Decimal, Decimal)> = HashMap::new();
            let rows = st.query_map(params![m], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?;
            for row in rows {
                let (p, q, a) = row?;
                let q = Decimal::from_str(&q).unwrap_or(Decimal::ONE);
                let e = agg.entry(p).or_default();
                e.0 += q;
                e.1 += Decimal::from(a);
            }
            Ok(agg)
        };
        let base = month(base_month)?;
        let cmp = month(compare_month)?;
        let (mut cost_base, mut cost_now) = (Decimal::ZERO, Decimal::ZERO);
        let mut compared = 0;
        let mut missing = vec![];
        for (p, (q0, a0)) in &base {
            match cmp.get(p) {
                Some((q1, a1)) if !q0.is_zero() && !q1.is_zero() => {
                    let p0 = a0 / q0;
                    let p1 = a1 / q1;
                    cost_base += p0 * q0;
                    cost_now += p1 * q0;
                    compared += 1;
                }
                _ => missing.push(p.clone()),
            }
        }
        missing.sort();
        let change = if cost_base > Decimal::ZERO {
            Some(((cost_now / cost_base - Decimal::ONE) * Decimal::from(100)).round_dp(1).to_string())
        } else {
            None
        };
        Ok(PersonalInflation {
            base_month: base_month.into(),
            compare_month: compare_month.into(),
            change_pct: change,
            products_compared: compared,
            products_missing: missing,
            note: "your basket only; not official CPI",
        })
    }

    /// Spending in the asset's linked categories plus value lost since the first valuation.
    pub fn ownership_cost(v: &Vault, asset_id: &str, today: NaiveDate) -> Result<OwnershipCost> {
        v.require(crate::KEY)?;
        let (cur, details): (String, String) = v
            .conn()
            .query_row("SELECT currency,details_json FROM asset WHERE id=?1", params![asset_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|_| CoreError::NotFound(format!("asset {asset_id}")))?;
        let currency = Currency::new(&cur)?;
        let d: serde_json::Value = serde_json::from_str(&details)?;
        let cats: Vec<String> = d["category_ids"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let since = d["since"].as_str().and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()).unwrap_or(today - Duration::days(365));
        let mut spend = 0i64;
        for c in &cats {
            spend += v.conn().query_row(
                "SELECT COALESCE(SUM(-amount_minor),0) FROM txn_line WHERE category_id=?1 AND status!='void' AND transfer_group IS NULL AND posted_on>=?2 AND currency=?3",
                params![c, since.to_string(), cur],
                |r| r.get::<_, i64>(0),
            )?;
        }
        let vals: Vec<i64> = {
            let mut st = v.conn().prepare("SELECT value_minor FROM valuation WHERE asset_id=?1 ORDER BY valued_on")?;
            let v = st.query_map(params![asset_id], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
            v
        };
        let dep = match (vals.first(), vals.last()) {
            (Some(a), Some(b)) if vals.len() > 1 => (a - b).max(0),
            _ => 0,
        };
        let months = ((today - since).num_days() / 30).max(1);
        let total = spend + dep;
        Ok(OwnershipCost {
            asset_id: asset_id.into(),
            currency,
            spending: Money::from_minor(spend, currency),
            depreciation: Money::from_minor(dep, currency),
            total: Money::from_minor(total, currency),
            per_month: Money::from_minor(total / months, currency),
            months,
        })
    }

    pub fn upcoming_deadlines(v: &Vault, today: NaiveDate, within_days: i64) -> Result<Vec<Deadline>> {
        let mut st = v.conn().prepare(
            "SELECT id,title,kind,due_on,amount_minor,currency FROM obligation WHERE done=0 AND due_on<=?1 ORDER BY due_on",
        )?;
        let rows = st.query_map(params![(today + Duration::days(within_days)).to_string()], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?, r.get::<_, Option<i64>>(4)?, r.get::<_, Option<String>>(5)?))
        })?;
        let mut out = vec![];
        for row in rows {
            let (id, title, kind, due, amt, cur) = row?;
            let due = NaiveDate::parse_from_str(&due, "%Y-%m-%d").unwrap_or(today);
            let amount = match (amt, cur) {
                (Some(a), Some(c)) => Some(Money::from_minor(a, Currency::new(&c)?)),
                _ => None,
            };
            out.push(Deadline { id, title, kind, due_on: due, days_left: (due - today).num_days(), amount });
        }
        Ok(out)
    }
