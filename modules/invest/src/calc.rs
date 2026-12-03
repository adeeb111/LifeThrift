//! Holdings, Canadian adjusted cost base, returns, exposure (read-only).
//! Tracking only. Nothing here can place a trade.

use chrono::{DateTime, NaiveDate, Utc};
use rusqlite::params;
use rust_decimal::prelude::*;
use rust_decimal::Decimal;
use serde::Serialize;
use std::collections::BTreeMap;

use lt_core::{Currency, Money, Result, Rounding, Vault};

#[derive(Debug, Serialize, Clone)]
pub struct Holding {
    pub account_id: String,
    pub security_id: String,
    pub symbol: String,
    pub quantity: String,
    pub currency: Currency,
    /// Total book cost in the security's currency (broker-style).
    pub book_cost: Money,
    pub price: Option<Money>,
    pub quoted_at: Option<String>,
    pub market_value: Option<Money>,
    pub gain: Option<Money>,
    /// Quote older than 3 days, or missing.
    pub stale: bool,
}

#[derive(Debug, Serialize)]
pub struct AcbLine {
    pub security_id: String,
    pub symbol: String,
    pub quantity: String,
    /// Canadian adjusted cost base in CAD across taxable accounts.
    pub acb_cad: Money,
    pub realized_gain_cad: Money,
    /// True when a foreign trade had no FX rate, or other data is missing.
    pub incomplete: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct Disposition {
    pub date: NaiveDate,
    pub security_id: String,
    pub symbol: String,
    pub quantity: String,
    pub proceeds_cad: Money,
    pub acb_cad: Money,
    /// After any superficial-loss denial.
    pub gain_cad: Money,
    /// Loss not allowed because you bought back within 30 days.
    pub denied_loss_cad: Money,
}

#[derive(Debug, Serialize)]
pub struct Exposure {
    pub by_currency: Vec<(String, i64)>,
    pub by_symbol: Vec<(String, i64)>,
    /// Largest single position as a percent of the portfolio.
    pub top_concentration_pct: i64,
}

struct Tr {
    date: NaiveDate,
    account: String,
    account_kind: String,
    sec: String,
    symbol: String,
    action: String,
    qty: Decimal,
    price: i64,
    fees: i64,
    cur: String,
    fx: Option<Decimal>,
}

/// A stored quantity/rate that won't parse is a corrupt record: fail loudly
/// instead of quietly treating it as zero.
fn dec(s: &str) -> rusqlite::Result<Decimal> {
    Decimal::from_str(s.trim()).map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))
}

// ---- queries (read-only) ----
fn trades_until(v: &Vault, as_of: NaiveDate) -> Result<Vec<Tr>> {
        let mut st = v.conn().prepare(
            "SELECT t.account_id,a.kind,t.security_id,s.symbol,t.action,t.quantity,t.price_minor,t.fees_minor,t.currency,t.fx_rate,t.traded_on
             FROM trade t JOIN security s ON s.id=t.security_id JOIN account a ON a.id=t.account_id
             WHERE t.traded_on<=?1 ORDER BY t.traded_on, t.rowid",
        )?;
        let rows = st.query_map(params![as_of.to_string()], |r| {
            Ok(Tr {
                date: NaiveDate::parse_from_str(&r.get::<_, String>(10)?, "%Y-%m-%d").unwrap_or_default(),
                account: r.get(0)?,
                account_kind: r.get(1)?,
                sec: r.get(2)?,
                symbol: r.get(3)?,
                action: r.get(4)?,
                qty: dec(&r.get::<_, String>(5)?)?,
                price: r.get(6)?,
                fees: r.get(7)?,
                cur: r.get(8)?,
                fx: r.get::<_, Option<String>>(9)?.map(|s| dec(&s)).transpose()?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn holdings(v: &Vault, as_of: NaiveDate) -> Result<Vec<Holding>> {
        if !v.enabled(crate::KEY)? {
            return Ok(vec![]);
        }
        let mut pos: BTreeMap<(String, String), (String, String, Decimal, Decimal)> = BTreeMap::new();
        for t in trades_until(v, as_of)? {
            let e = pos.entry((t.account.clone(), t.sec.clone())).or_insert((t.symbol.clone(), t.cur.clone(), Decimal::ZERO, Decimal::ZERO));
            let px = Decimal::new(t.price, Currency::new(&t.cur).map(|c| c.exponent()).unwrap_or(2));
            let fee = Decimal::new(t.fees, Currency::new(&t.cur).map(|c| c.exponent()).unwrap_or(2));
            match t.action.as_str() {
                "buy" | "reinvest" => {
                    e.2 += t.qty;
                    e.3 += t.qty * px + fee;
                }
                "sell" => {
                    if e.2 > Decimal::ZERO {
                        let share = (t.qty / e.2).min(Decimal::ONE);
                        e.3 -= e.3 * share;
                    }
                    e.2 -= t.qty;
                }
                "split" => e.2 *= t.qty,
                "return_of_capital" => e.3 -= t.qty * px,
                _ => {}
            }
        }
        let now: DateTime<Utc> = Utc::now();
        let mut out = vec![];
        for ((acct, sec), (symbol, cur, qty, cost)) in pos {
            if qty.is_zero() {
                continue;
            }
            let currency = Currency::new(&cur)?;
            let q: Option<(i64, String)> = v
                .conn()
                .query_row(
                    "SELECT price_minor,quoted_at FROM quote WHERE security_id=?1 AND substr(quoted_at,1,10)<=?2 ORDER BY quoted_at DESC LIMIT 1",
                    params![sec, as_of.to_string()],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .ok();
            let book = Money::from_decimal(cost, currency, Rounding::HalfEven)?;
            let (price, quoted_at, mv, gain, stale) = match q {
                Some((p, at)) => {
                    let price = Money::from_minor(p, currency);
                    let mv = price.mul(qty, Rounding::HalfEven)?;
                    let age = DateTime::parse_from_rfc3339(&at)
                        .map(|d| (now - d.with_timezone(&Utc)).num_days())
                        .unwrap_or(999);
                    (Some(price), Some(at), Some(mv), Some(mv.checked_sub(book)?), age > 3)
                }
                None => (None, None, None, None, true),
            };
            out.push(Holding {
                account_id: acct,
                security_id: sec,
                symbol,
                quantity: qty.normalize().to_string(),
                currency,
                book_cost: book,
                price,
                quoted_at,
                market_value: mv,
                gain,
                stale,
            });
        }
        Ok(out)
    }

    /// ACB across all taxable (non-registered) accounts, per CRA averaging,
    /// with the superficial-loss rule applied (LT-007).
    pub fn adjusted_cost_base(v: &Vault, as_of: NaiveDate) -> Result<Vec<AcbLine>> {
        Ok(acb_and_sales(v, as_of)?.0)
    }

    /// Every taxable sale with its proceeds, cost and gain in CAD.
    pub fn dispositions(v: &Vault, from: NaiveDate, to: NaiveDate) -> Result<Vec<Disposition>> {
        Ok(acb_and_sales(v, to)?.1.into_iter().filter(|d| d.date >= from).collect())
    }

    /// One pass over every trade. Superficial loss (ITA s.54): a loss is denied,
    /// in proportion, when the same security was bought in any of your accounts
    /// (TFSA/RRSP too) from 30 days before to 30 days after the sale and you
    /// still hold some 30 days after. The denied part is added to the cost of
    /// the shares bought back in a taxable account; if they were bought back
    /// in a registered account it's gone for good.
    fn acb_and_sales(v: &Vault, as_of: NaiveDate) -> Result<(Vec<AcbLine>, Vec<Disposition>)> {
        let registered = ["tfsa", "rrsp", "fhsa"];
        let all = trades_until(v, as_of + chrono::Duration::days(30))?;
        let held_at = |sec: &str, day: NaiveDate| -> Decimal {
            let mut q = Decimal::ZERO;
            // A split is one event for the security, even when each account records it.
            let mut split_days = std::collections::HashSet::new();
            for t in all.iter().filter(|t| t.sec == sec && t.date <= day) {
                match t.action.as_str() {
                    "buy" | "reinvest" => q += t.qty,
                    "sell" => q -= t.qty,
                    "split" if split_days.insert(t.date) => q *= t.qty,
                    _ => {}
                }
            }
            q
        };
        let mut book: BTreeMap<String, (String, Decimal, Decimal, Decimal, bool, Vec<String>)> = BTreeMap::new();
        let mut sales = vec![];
        let mut pool_splits = std::collections::HashSet::new();
        for (idx, t) in all.iter().enumerate() {
            if t.date > as_of || registered.contains(&t.account_kind.as_str()) {
                continue;
            }
            let e = book.entry(t.sec.clone()).or_insert((t.symbol.clone(), Decimal::ZERO, Decimal::ZERO, Decimal::ZERO, false, vec![]));
            let fx = if t.cur == "CAD" {
                Decimal::ONE
            } else {
                match t.fx {
                    Some(r) => r,
                    None => {
                        e.4 = true;
                        e.5.push(format!("{} trade missing CAD rate", t.action));
                        continue;
                    }
                }
            };
            let px = Decimal::new(t.price, 2) * fx; // CAD-side math; exponent 2 holds for CAD/USD
            let fee = Decimal::new(t.fees, 2) * fx;
            match t.action.as_str() {
                "buy" | "reinvest" => {
                    e.1 += t.qty;
                    e.2 += t.qty * px + fee;
                }
                "sell" => {
                    if e.1 > Decimal::ZERO {
                        let per = e.2 / e.1;
                        let cost = per * t.qty;
                        let proceeds = t.qty * px - fee;
                        let mut gain = proceeds - cost;
                        let mut denied = Decimal::ZERO;
                        if gain < Decimal::ZERO {
                            let (w0, w1) = (t.date - chrono::Duration::days(30), t.date + chrono::Duration::days(30));
                            let mut bought = Decimal::ZERO;
                            let mut bought_taxable = Decimal::ZERO;
                            for (j, b) in all.iter().enumerate() {
                                if j != idx && b.sec == t.sec && (b.action == "buy" || b.action == "reinvest") && b.date >= w0 && b.date <= w1 {
                                    bought += b.qty;
                                    if !registered.contains(&b.account_kind.as_str()) {
                                        bought_taxable += b.qty;
                                    }
                                }
                            }
                            let still = held_at(&t.sec, w1).max(Decimal::ZERO);
                            let n = t.qty.min(bought).min(still);
                            if n > Decimal::ZERO {
                                denied = -gain * n / t.qty;
                                gain += denied;
                                // Goes onto the cost of the shares bought back in taxable accounts.
                                if bought > Decimal::ZERO {
                                    e.2 += denied * bought_taxable / bought;
                                }
                                if bought_taxable < bought {
                                    e.5.push(format!("{}: part of a loss was lost for good (bought back in a registered account)", t.date));
                                }
                            }
                        }
                        e.3 += gain;
                        e.2 -= cost;
                        e.1 -= t.qty;
                        let m = |d: Decimal| Money::from_decimal(d, Currency::CAD, Rounding::HalfEven);
                        sales.push(Disposition {
                            date: t.date,
                            security_id: t.sec.clone(),
                            symbol: t.symbol.clone(),
                            quantity: t.qty.normalize().to_string(),
                            proceeds_cad: m(proceeds)?,
                            acb_cad: m(cost)?,
                            gain_cad: m(gain)?,
                            denied_loss_cad: m(denied)?,
                        });
                    } else {
                        e.4 = true;
                        e.5.push("sell with no recorded buys".into());
                    }
                }
                // Once per security and day for the pooled cost base, however many accounts record it.
                "split" if pool_splits.insert((t.sec.clone(), t.date)) => e.1 *= t.qty,
                "split" => {}
                "return_of_capital" => {
                    e.2 -= t.qty * px;
                    if e.2 < Decimal::ZERO {
                        e.3 -= e.2; // negative ACB becomes a gain
                        e.2 = Decimal::ZERO;
                    }
                }
                _ => {}
            }
        }
        let mut out = vec![];
        for (sec, (symbol, qty, acb, gain, inc, mut notes)) in book {
            notes.push("estimate: check against your broker's T5008".into());
            out.push(AcbLine {
                security_id: sec,
                symbol,
                quantity: qty.normalize().to_string(),
                acb_cad: Money::from_decimal(acb, Currency::CAD, Rounding::HalfEven)?,
                realized_gain_cad: Money::from_decimal(gain, Currency::CAD, Rounding::HalfEven)?,
                incomplete: inc,
                notes,
            });
        }
        Ok((out, sales))
    }

    pub fn dividends(v: &Vault, from: NaiveDate, to: NaiveDate) -> Result<Vec<(String, String, Money)>> {
        let mut st = v.conn().prepare(
            "SELECT t.traded_on,s.symbol,t.quantity,t.price_minor,t.currency FROM trade t JOIN security s ON s.id=t.security_id
             WHERE t.action='dividend' AND t.traded_on BETWEEN ?1 AND ?2 ORDER BY t.traded_on",
        )?;
        let rows: Vec<(String, String, String, i64, String)> = st
            .query_map(params![from.to_string(), to.to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect::<std::result::Result<_, _>>()?;
        rows.into_iter()
            .map(|(d, s, q, p, c)| {
                let amt = Money::from_minor(p, Currency::new(&c)?).mul(dec(&q)?, Rounding::HalfEven)?;
                Ok((d, s, amt))
            })
            .collect()
    }

    pub fn exposure(v: &Vault, as_of: NaiveDate) -> Result<Exposure> {
        let hs = holdings(v, as_of)?;
        let mut by_cur: BTreeMap<String, i64> = BTreeMap::new();
        let mut by_sym: BTreeMap<String, i64> = BTreeMap::new();
        for h in &hs {
            if let Some(mv) = h.market_value {
                *by_cur.entry(h.currency.to_string()).or_default() += mv.minor;
                *by_sym.entry(h.symbol.clone()).or_default() += mv.minor;
            }
        }
        let total: i64 = by_sym.values().sum();
        let top = by_sym.values().max().copied().unwrap_or(0);
        let mut sym: Vec<_> = by_sym.into_iter().collect();
        sym.sort_by(|a, b| b.1.cmp(&a.1));
        Ok(Exposure {
            by_currency: by_cur.into_iter().collect(),
            by_symbol: sym,
            // Mixed currencies are summed raw here; the UI labels this as approximate.
            top_concentration_pct: if total > 0 { top * 100 / total } else { 0 },
        })
    }

/// Money-weighted return (XIRR). Flows: negative = money you put in, positive = taken out / ending value.
pub fn xirr(flows: &[(NaiveDate, f64)]) -> Option<f64> {
    if flows.len() < 2 || !flows.iter().any(|f| f.1 > 0.0) || !flows.iter().any(|f| f.1 < 0.0) {
        return None;
    }
    let d0 = flows[0].0;
    let f = |r: f64| -> f64 {
        flows.iter().map(|(d, v)| v / (1.0 + r).powf((*d - d0).num_days() as f64 / 365.0)).sum()
    };
    // Bisection: slow but never diverges.
    let (mut lo, mut hi) = (-0.9999, 10.0);
    if f(lo).signum() == f(hi).signum() {
        return None;
    }
    for _ in 0..200 {
        let mid = (lo + hi) / 2.0;
        if f(lo).signum() == f(mid).signum() { lo = mid } else { hi = mid }
    }
    Some((lo + hi) / 2.0)
}

/// Time-weighted return from sub-periods: (value at start, external flow at start, value at end).
pub fn twr(periods: &[(f64, f64, f64)]) -> Option<f64> {
    let mut g = 1.0;
    for (start, flow, end) in periods {
        let base = start + flow;
        if base <= 0.0 {
            return None;
        }
        g *= end / base;
    }
    Some(g - 1.0)
}


#[derive(Debug, Serialize)]
pub struct Buy {
    pub symbol: String,
    pub now_pct: f64,
    pub target_pct: f64,
    /// Cash to put into it, in the portfolio's base currency (minor units).
    pub buy: i64,
    pub after_pct: f64,
}

/// Split new money so the mix moves toward the targets without selling
/// anything: fill the most underweight first, in proportion to how far
/// below target each one is.
pub fn rebalance_with_cash(values: &[(String, i64)], targets: &[(String, i64)], cash: i64) -> Vec<Buy> {
    let total: i64 = values.iter().map(|v| v.1).sum::<i64>() + cash;
    let val = |s: &str| values.iter().find(|v| v.0 == s).map(|v| v.1).unwrap_or(0);
    let want: Vec<(String, i64, i64)> = targets.iter().map(|(s, bp)| (s.clone(), *bp, (total as i128 * *bp as i128 / 10_000) as i64)).collect();
    let short: Vec<i64> = want.iter().map(|(s, _, w)| (w - val(s)).max(0)).collect();
    let need: i64 = short.iter().sum();
    let mut buys: Vec<i64> = if need == 0 {
        want.iter().map(|(_, bp, _)| (cash as i128 * *bp as i128 / 10_000) as i64).collect()
    } else if need <= cash {
        let rest = cash - need;
        want.iter().zip(&short).map(|((_, bp, _), s)| s + (rest as i128 * *bp as i128 / 10_000) as i64).collect()
    } else {
        short.iter().map(|s| (cash as i128 * *s as i128 / need as i128) as i64).collect()
    };
    // Put rounding cents on the biggest buy so it adds up exactly.
    let diff = cash - buys.iter().sum::<i64>();
    if let Some(m) = buys.iter_mut().max_by_key(|b| **b) {
        *m += diff;
    }
    let before: i64 = values.iter().map(|v| v.1).sum::<i64>().max(1);
    want.iter()
        .zip(buys)
        .map(|((s, bp, _), b)| Buy {
            symbol: s.clone(),
            now_pct: val(s) as f64 * 100.0 / before as f64,
            target_pct: *bp as f64 / 100.0,
            buy: b,
            after_pct: (val(s) + b) as f64 * 100.0 / total.max(1) as f64,
        })
        .collect()
}

#[cfg(test)]
mod rebalance_tests {
    use super::*;
    fn v(a: &[(&str, i64)]) -> Vec<(String, i64)> {
        a.iter().map(|(s, n)| (s.to_string(), *n)).collect()
    }

    #[test]
    fn new_cash_goes_to_the_underweight_one_and_adds_up() {
        // 60/40 now, want 50/50, adding $2,000: all of it should go to B.
        let b = rebalance_with_cash(&v(&[("A", 6_000_00), ("B", 4_000_00)]), &v(&[("A", 5000), ("B", 5000)]), 2_000_00);
        assert_eq!(b.iter().map(|x| x.buy).sum::<i64>(), 2_000_00);
        assert_eq!(b.iter().find(|x| x.symbol == "A").unwrap().buy, 0);
        assert!((b.iter().find(|x| x.symbol == "B").unwrap().after_pct - 50.0).abs() < 0.01);
    }

    #[test]
    fn not_enough_cash_is_split_by_shortfall_and_never_negative() {
        let b = rebalance_with_cash(&v(&[("A", 10_000_00), ("B", 0), ("C", 0)]), &v(&[("A", 4000), ("B", 3000), ("C", 3000)]), 1_000_01);
        assert_eq!(b.iter().map(|x| x.buy).sum::<i64>(), 1_000_01, "odd cent lands somewhere");
        assert!(b.iter().all(|x| x.buy >= 0));
        assert_eq!(b.iter().find(|x| x.symbol == "A").unwrap().buy, 0);
    }

    #[test]
    fn already_on_target_splits_by_target() {
        let b = rebalance_with_cash(&v(&[("A", 500_00), ("B", 500_00)]), &v(&[("A", 5000), ("B", 5000)]), 100_00);
        assert_eq!(b[0].buy, 50_00);
        assert_eq!(b[1].buy, 50_00);
    }
}
