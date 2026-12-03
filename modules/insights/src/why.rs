//! "Why did I spend more?" — the change between two periods split into plain
//! reasons that add up exactly: one-time buys, new places, bills, going more
//! often, paying more each time, and places you stopped going to. Each reason
//! lists the shops behind it and the bank lines, so every number can be checked.

use std::collections::{BTreeMap, HashSet};

use chrono::{Datelike, Duration, NaiveDate};
use lt_core::{Currency, Id, Money, Result, Vault};
use rusqlite::params;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Why {
    pub this_label: String,
    pub base_label: String,
    pub this_from: NaiveDate,
    pub this_to: NaiveDate,
    pub base_from: NaiveDate,
    pub base_to: NaiveDate,
    pub this_total: Money,
    pub base_total: Money,
    /// Biggest first. Their deltas add up to this_total - base_total exactly.
    pub reasons: Vec<Reason>,
}

#[derive(Debug, Serialize)]
pub struct Reason {
    /// one_time, new_places, bills, more_often, paid_more, stopped
    pub key: &'static str,
    pub delta: Money,
    pub shops: Vec<Shop>,
}

#[derive(Debug, Serialize)]
pub struct Shop {
    pub name: String,
    pub delta: Money,
    pub this_count: u32,
    pub base_count: u32,
    pub this_avg: Option<Money>,
    pub base_avg: Option<Money>,
    /// This period's bank lines (to open the source).
    pub txn_ids: Vec<Id>,
}

#[derive(Default)]
struct Side {
    total: i64,
    count: u32,
    ids: Vec<Id>,
    biggest: i64,
}

fn month_start(d: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d)
}

fn last_day(d: NaiveDate) -> NaiveDate {
    let next = if d.month() == 12 { NaiveDate::from_ymd_opt(d.year() + 1, 1, 1) } else { NaiveDate::from_ymd_opt(d.year(), d.month() + 1, 1) };
    next.map(|n| n - Duration::days(1)).unwrap_or(d)
}

/// Which two periods to compare. From the 10th on: this month so far against the same
/// days of last month. Before that there's too little to say, so last month against the one before.
pub fn periods(today: NaiveDate) -> ((NaiveDate, NaiveDate), (NaiveDate, NaiveDate)) {
    if today.day() >= 10 {
        let this = (month_start(today), today);
        let prev = month_start(this.0 - Duration::days(1));
        let end = prev.with_day(today.day().min(last_day(prev).day())).unwrap_or(last_day(prev));
        (this, (prev, end))
    } else {
        let last = month_start(month_start(today) - Duration::days(1));
        let before = month_start(last - Duration::days(1));
        ((last, last_day(last)), (before, last_day(before)))
    }
}

fn spend(v: &Vault, from: NaiveDate, to: NaiveDate, cur: Currency) -> Result<BTreeMap<String, Side>> {
    // Same rule as Spending: money out (refunds count back), no transfers, no investment accounts.
    let mut st = v.conn().prepare(
        "SELECT t.id, COALESCE(pp.name, t.counterparty, t.memo, 'Unknown'), -t.amount_minor
         FROM txn t JOIN account a ON a.id=t.account_id LEFT JOIN txn_party pp ON pp.txn_id=t.id
         WHERE t.status!='void' AND t.transfer_group IS NULL AND a.kind NOT IN ('investment','tfsa','rrsp','fhsa')
           AND (t.category_id IS NULL OR t.category_id NOT IN (SELECT id FROM category WHERE kind IN ('transfer','income')))
           AND t.currency=?3 AND t.posted_on BETWEEN ?1 AND ?2 AND (t.amount_minor<0 OR t.refund_of IS NOT NULL)",
    )?;
    let mut out: BTreeMap<String, Side> = BTreeMap::new();
    let rows = st.query_map(params![from.to_string(), to.to_string(), cur.code()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?;
    for r in rows {
        let (id, who, amt) = r?;
        let name = lt_money::merchants::clean_name(&who.trim().to_lowercase());
        let s = out.entry(name).or_default();
        s.total += amt;
        if amt > 0 {
            s.count += 1;
            s.biggest = s.biggest.max(amt);
        }
        s.ids.push(id);
    }
    Ok(out)
}

pub fn why(v: &Vault, today: NaiveDate, cur: Currency) -> Result<Why> {
    let ((tf, tt), (bf, bt)) = periods(today);
    let this = spend(v, tf, tt, cur)?;
    let base = spend(v, bf, bt, cur)?;
    // Shops that repeat every month (subscriptions, phone, rent…) are "bills".
    let bills: HashSet<String> = lt_money::recurring_all(v, 400, today).unwrap_or_default().into_iter().map(|r| r.counterparty).collect();
    // "One-time" = a new shop with a single purchase that's large next to everything else this period.
    let mut sizes: Vec<i64> = this.values().filter(|s| s.count > 0).map(|s| s.total / s.count as i64).collect();
    sizes.sort();
    let typical = sizes.get(sizes.len() / 2).copied().unwrap_or(0);
    let big = (typical * 3).max(100_00);

    let money = |m: i64| Money::from_minor(m, cur);
    let avg = |s: &Side| (s.count > 0).then(|| money(s.total / s.count as i64));
    let mut parts: BTreeMap<&'static str, Vec<Shop>> = BTreeMap::new();
    let mut push = |key: &'static str, name: &str, delta: i64, t: Option<&Side>, b: Option<&Side>| {
        if delta == 0 {
            return;
        }
        parts.entry(key).or_default().push(Shop {
            name: name.to_string(),
            delta: money(delta),
            this_count: t.map(|s| s.count).unwrap_or(0),
            base_count: b.map(|s| s.count).unwrap_or(0),
            this_avg: t.and_then(avg),
            base_avg: b.and_then(avg),
            txn_ids: t.map(|s| s.ids.clone()).unwrap_or_default(),
        });
    };
    let names: HashSet<&String> = this.keys().chain(base.keys()).collect();
    for name in names {
        let (t, b) = (this.get(name), base.get(name));
        match (t, b) {
            (Some(t), None) if t.count == 1 && t.total >= big => push("one_time", name, t.total, Some(t), None),
            (Some(t), None) => push("new_places", name, t.total, Some(t), None),
            (None, Some(b)) => push("stopped", name, -b.total, None, Some(b)),
            (Some(t), Some(b)) if bills.contains(name) => push("bills", name, t.total - b.total, Some(t), Some(b)),
            (Some(t), Some(b)) => {
                // Split the change: going more (or less) often at the old price, then the price difference.
                let b_avg = if b.count > 0 { b.total / b.count as i64 } else { 0 };
                let more = (t.count as i64 - b.count as i64) * b_avg;
                push("more_often", name, more, Some(t), Some(b));
                push("paid_more", name, (t.total - b.total) - more, Some(t), Some(b));
            }
            (None, None) => {}
        }
    }
    let mut reasons: Vec<Reason> = parts
        .into_iter()
        .map(|(key, mut shops)| {
            shops.sort_by_key(|s| -s.delta.minor.abs());
            Reason { key, delta: money(shops.iter().map(|s| s.delta.minor).sum()), shops }
        })
        .filter(|r| r.delta.minor != 0)
        .collect();
    reasons.sort_by_key(|r| -r.delta.minor.abs());
    let total = |m: &BTreeMap<String, Side>| m.values().map(|s| s.total).sum::<i64>();
    let label = |f: NaiveDate, t: NaiveDate| if f.day() == 1 && t == last_day(f) { f.format("%B").to_string() } else { format!("{} {}–{}", f.format("%b"), f.day(), t.day()) };
    Ok(Why {
        this_label: label(tf, tt),
        base_label: label(bf, bt),
        this_from: tf,
        this_to: tt,
        base_from: bf,
        base_to: bt,
        this_total: money(total(&this)),
        base_total: money(total(&base)),
        reasons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    #[test]
    fn periods_pick_a_fair_comparison() {
        // Early in the month: last two full months.
        assert_eq!(periods(d("2026-12-02")), ((d("2026-11-01"), d("2026-11-30")), (d("2026-10-01"), d("2026-10-31"))));
        // Later: this month so far against the same days last month (Mar 30 → Feb 28).
        assert_eq!(periods(d("2026-03-30")), ((d("2026-03-01"), d("2026-03-30")), (d("2026-02-01"), d("2026-02-28"))));
    }
}
