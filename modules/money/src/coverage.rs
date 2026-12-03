//! Which months each account has statements for, whether one statement's closing
//! balance matches the next one's opening (nothing missing in between), and when
//! the next statement should be ready. This is the "have I uploaded everything?" view.

use chrono::{Datelike, Duration, NaiveDate};
use lt_core::{Id, Result, Vault};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Debug, Serialize, Clone, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Cover {
    /// Before this account's first record.
    None,
    Full,
    Partial,
    Missing,
}

#[derive(Debug, Serialize)]
pub struct MonthCell {
    pub month: String,
    pub cover: Cover,
    /// Share of days covered, 0-100.
    pub pct: u8,
}

#[derive(Debug, Serialize)]
pub struct ChainBreak {
    pub between: (NaiveDate, NaiveDate),
    /// Closing of the earlier statement minus opening of the later one.
    pub diff_minor: i64,
    pub gap_days: i64,
}

#[derive(Debug, Serialize)]
pub struct AccountCoverage {
    pub account_id: Id,
    pub name: String,
    pub kind: String,
    pub months: Vec<MonthCell>,
    pub breaks: Vec<ChainBreak>,
    pub statements: usize,
    pub not_adding_up: usize,
    pub covered_to: Option<NaiveDate>,
    /// Best guess at when the next statement can be downloaded.
    pub next_ready: Option<NaiveDate>,
    pub missing_months: usize,
}

struct Batch {
    start: NaiveDate,
    end: NaiveDate,
    opening: Option<i64>,
    closing: Option<i64>,
    adds_up: Option<bool>,
    has_period: bool,
}

fn d(s: Option<String>) -> Option<NaiveDate> {
    s.and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok())
}

fn month_start(d: NaiveDate) -> NaiveDate {
    d.with_day(1).expect("day 1")
}

fn next_month(d: NaiveDate) -> NaiveDate {
    if d.month() == 12 { NaiveDate::from_ymd_opt(d.year() + 1, 1, 1) } else { NaiveDate::from_ymd_opt(d.year(), d.month() + 1, 1) }.expect("valid")
}

/// Same day next month (clamped), for statement cycles like "18th to 17th".
fn plus_month(d: NaiveDate) -> NaiveDate {
    let n = next_month(month_start(d));
    let last = next_month(n).pred_opt().expect("valid").day();
    n.with_day(d.day().min(last)).expect("valid")
}

/// The last `months` months up to and including `today`'s month, per active account.
pub fn coverage(v: &Vault, today: NaiveDate, months: u32) -> Result<Vec<AccountCoverage>> {
    let mut acc = v.conn().prepare("SELECT id,name,kind FROM account WHERE archived=0 ORDER BY name")?;
    let accounts: Vec<(String, String, String)> = acc.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
    let mut first = month_start(today);
    for _ in 1..months {
        first = month_start(first - Duration::days(1));
    }
    let mut out = vec![];
    for (id, name, kind) in accounts {
        let mut st = v.conn().prepare(
            "SELECT period_start,period_end,first_day,last_day,opening_minor,closing_minor,adds_up FROM import_batch
             WHERE account_id=?1 AND (row_count>0 OR period_start IS NOT NULL) ORDER BY COALESCE(period_start,first_day)",
        )?;
        let batches: Vec<Batch> = st
            .query_map([&id], |r| {
                Ok((d(r.get(0)?), d(r.get(1)?), d(r.get(2)?), d(r.get(3)?), r.get::<_, Option<i64>>(4)?, r.get::<_, Option<i64>>(5)?, r.get::<_, Option<bool>>(6)?))
            })?
            .filter_map(|x| x.ok())
            .filter_map(|(ps, pe, fd, ld, o, c, a)| {
                let has_period = ps.is_some() && pe.is_some();
                Some(Batch { start: ps.or(fd)?, end: pe.or(ld)?, opening: o, closing: c, adds_up: a, has_period })
            })
            .collect();
        // Days with any record: statement periods, export date ranges, and single
        // transactions added by hand or from older imports.
        let mut days: BTreeSet<NaiveDate> = BTreeSet::new();
        for b in &batches {
            let mut x = b.start.max(first - Duration::days(1));
            while x <= b.end.min(today) {
                days.insert(x);
                x += Duration::days(1);
            }
        }
        let mut tx = v.conn().prepare("SELECT DISTINCT posted_on FROM txn WHERE account_id=?1 AND status!='void' AND posted_on>=?2")?;
        let txn_days: BTreeSet<NaiveDate> = tx.query_map([&id, &first.to_string()], |r| r.get::<_, String>(0))?.filter_map(|x| x.ok()).filter_map(|s| d(Some(s))).collect();
        let first_seen: Option<NaiveDate> = v
            .conn()
            .query_row("SELECT MIN(posted_on) FROM txn WHERE account_id=?1 AND status!='void'", [&id], |r| r.get::<_, Option<String>>(0))
            .ok()
            .flatten()
            .and_then(|s| d(Some(s)))
            .into_iter()
            .chain(batches.iter().map(|b| b.start))
            .min();

        let mut cells = vec![];
        let mut m = first;
        while m <= today {
            let end = (next_month(m) - Duration::days(1)).min(today);
            let total = (end - m).num_days() + 1;
            let covered = days.range(m..=end).count() as i64;
            let any_txn = txn_days.range(m..=end).next().is_some();
            let pct = (covered * 100 / total.max(1)) as u8;
            let cover = match first_seen {
                Some(f) if end < month_start(f) => Cover::None,
                None => Cover::None,
                _ if covered == total => Cover::Full,
                _ if covered > 0 || any_txn => Cover::Partial,
                _ => Cover::Missing,
            };
            cells.push(MonthCell { month: m.format("%Y-%m").to_string(), cover, pct: if covered == 0 && any_txn { 1 } else { pct } });
            m = next_month(m);
        }

        let mut breaks = vec![];
        // The same statement imported twice (or one that overlaps another) isn't a break: keep one per period.
        let mut stmts: Vec<&Batch> = vec![];
        for b in batches.iter().filter(|b| b.has_period) {
            match stmts.last() {
                Some(prev) if b.start <= prev.end => {
                    if b.end > prev.end {
                        *stmts.last_mut().unwrap() = b;
                    }
                }
                _ => stmts.push(b),
            }
        }
        for w in stmts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let gap = (b.start - a.end).num_days() - 1;
            let diff = match (a.closing, b.opening) {
                (Some(c), Some(o)) => c - o,
                _ => 0,
            };
            if gap > 0 || diff != 0 {
                breaks.push(ChainBreak { between: (a.end, b.start), diff_minor: diff, gap_days: gap.max(0) });
            }
        }
        let covered_to = batches.iter().map(|b| b.end).max();
        let next_ready = stmts.last().map(|b| plus_month(b.end) + Duration::days(1));
        out.push(AccountCoverage {
            account_id: id,
            name,
            kind,
            missing_months: cells.iter().filter(|c| c.cover == Cover::Missing).count(),
            months: cells,
            breaks,
            statements: stmts.len(),
            not_adding_up: batches.iter().filter(|b| b.adds_up == Some(false)).count(),
            covered_to,
            next_ready,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn statement_cycle_rolls_forward() {
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        assert_eq!(plus_month(d("2026-10-17")), d("2026-11-17"));
        assert_eq!(plus_month(d("2026-01-31")), d("2026-02-28"));
    }
}
