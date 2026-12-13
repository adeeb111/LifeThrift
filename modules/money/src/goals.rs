//! Savings goals from real balances (IDEA-010).

use chrono::{Datelike, NaiveDate};
use lt_core::{Currency, Id, Money, Result, Vault};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct GoalStatus {
    pub id: Id,
    pub name: String,
    pub target: Money,
    /// Sum of today's balances of the goal's accounts.
    pub saved: Money,
    pub by: Option<NaiveDate>,
    pub account_ids: Vec<Id>,
    /// 0..=100
    pub percent: i64,
    /// Whole months from today to `by` (at least 1 while it's in the future).
    pub months_left: Option<i64>,
    /// What to add each month to get there on time.
    pub per_month: Option<Money>,
}

pub fn months_between(from: NaiveDate, to: NaiveDate) -> i64 {
    let m = (to.year() - from.year()) as i64 * 12 + to.month() as i64 - from.month() as i64;
    if to.day() < from.day() { m - 1 } else { m }
}

pub fn all(v: &Vault, today: NaiveDate) -> Result<Vec<GoalStatus>> {
    let balances = crate::calc::account_balances(v, today)?;
    let mut st = v.conn().prepare("SELECT id,name,target_minor,currency,by_date FROM goal ORDER BY COALESCE(by_date,'9999'), name")?;
    let rows: Vec<(String, String, i64, String, Option<String>)> =
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<std::result::Result<_, _>>()?;
    let mut out = vec![];
    for (id, name, target, cur, by) in rows {
        let c = Currency::new(&cur).unwrap_or(Currency::CAD);
        let accts: Vec<String> = {
            let mut st = v.conn().prepare("SELECT account_id FROM goal_account WHERE goal_id=?1 ORDER BY account_id")?;
            let r = st.query_map([&id], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
            r
        };
        let saved: i64 = balances.iter().filter(|b| accts.contains(&b.id) && b.balance.currency == c).map(|b| b.balance.minor).sum();
        let by = by.and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok());
        let left = (target - saved).max(0);
        let months_left = by.map(|b| months_between(today, b).max(if b > today { 1 } else { 0 }));
        let per_month = months_left.filter(|m| *m > 0).map(|m| Money::from_minor((left + m - 1) / m, c));
        out.push(GoalStatus {
            id,
            name,
            target: Money::from_minor(target, c),
            saved: Money::from_minor(saved, c),
            by,
            account_ids: accts,
            percent: if target > 0 { (saved.max(0) * 100 / target).min(100) } else { 0 },
            months_left,
            per_month,
        });
    }
    Ok(out)
}

/// "Budget only the money you have" (IDEA-001): what's in your everyday accounts
/// (card balances owed count against it, goal accounts are set aside), less what
/// this month's budgets still expect and bills due before month end (tracked bills and repeating charges).
#[derive(Debug, Clone, Serialize)]
pub struct Available {
    pub have: Money,
    pub set_aside: Money,
    pub budgets_left: Money,
    pub bills_due: Money,
    /// have - budgets_left - bills_due. Negative: you've planned more than you have.
    pub free: Money,
}

pub fn available(v: &Vault, today: NaiveDate, c: Currency) -> Result<Available> {
    use lt_core::AccountKind::*;
    let goal_accts: Vec<String> = {
        let mut st = v.conn().prepare("SELECT account_id FROM goal_account")?;
        let r = st.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        r
    };
    let mut have = 0;
    let mut aside = 0;
    for b in crate::calc::account_balances(v, today)? {
        if b.balance.currency != c || !matches!(b.kind, Chequing | Savings | Cash | CreditCard) {
            continue;
        }
        if goal_accts.contains(&b.id) {
            aside += b.balance.minor;
        } else {
            have += b.balance.minor;
        }
    }
    let month = today.format("%Y-%m").to_string();
    let budgets_left: i64 = crate::calc::budget_status(v, &month)?.iter().filter(|l| l.left.currency == c).map(|l| l.left.minor.max(0)).sum();
    let end = crate::calc::month_end(today.with_day(1).unwrap_or(today));
    // Bills you track (Household), if that module is in use.
    let bills_due: i64 = v
        .conn()
        .query_row(
            // Unpaid bills due by month end, late ones included. A bill whose category has its own
            // budget this month is already in "budgets still to spend".
            "SELECT COALESCE(SUM(o.amount_minor),0) FROM obligation o WHERE o.done=0 AND o.kind='bill' AND o.currency=?1 AND o.due_on<=?3
               AND NOT EXISTS (SELECT 1 FROM budget b WHERE b.category_id=o.category_id AND b.month=?2)",
            rusqlite::params![c.code(), month, end.to_string()],
            |r| r.get(0),
        )
        .unwrap_or(0);
    // Repeating charges found in your history (rent, phone, subscriptions) still to come this month, as Overview's
    // "Bills left" counts them (insights::pace), so the two never disagree. One that matches a tracked bill (same
    // amount within 5 days) is that bill, already counted above.
    let tracked: Vec<(NaiveDate, i64)> = {
        let mut st = v.conn().prepare("SELECT due_on, amount_minor FROM obligation WHERE done=0 AND currency=?1 AND amount_minor IS NOT NULL AND due_on<=?2")?;
        let r = st
            .query_map(rusqlite::params![c.code(), end.to_string()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
            .filter_map(|x| x.ok())
            .map(|(d, a)| (NaiveDate::parse_from_str(&d, "%Y-%m-%d").unwrap_or(today), a))
            .collect();
        r
    };
    let mut repeats = 0i64;
    for r in crate::calc::recurring_charges(v, 400, today)?.into_iter().filter(|r| r.typical.currency == c) {
        let mut d = r.next_expected;
        while d <= end {
            if !tracked.iter().any(|(td, ta)| *ta == r.typical.minor && (*td - d.max(today)).num_days().abs() <= 5) {
                repeats += r.typical.minor;
            }
            d += chrono::Duration::days(r.cadence_days.max(1));
        }
    }
    let bills_due = bills_due + repeats;
    Ok(Available {
        have: Money::from_minor(have, c),
        set_aside: Money::from_minor(aside, c),
        budgets_left: Money::from_minor(budgets_left, c),
        bills_due: Money::from_minor(bills_due, c),
        free: Money::from_minor(have - budgets_left - bills_due, c),
    })
}
