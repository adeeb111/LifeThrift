//! Money desk calculations (read-only). The UI never does its own arithmetic; it calls these.

use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::params;
use rust_decimal::Decimal;
use serde::Serialize;
use std::collections::HashMap;

use lt_core::{AccountKind, Currency, Id, Money, Result, Rounding, Vault};

#[derive(Debug, Serialize)]
pub struct AccountBalance {
    pub id: Id,
    pub name: String,
    pub kind: AccountKind,
    pub balance: Money,
    /// Latest transaction date: shows how fresh this number is.
    pub last_activity: Option<NaiveDate>,
    /// me, partner, shared, or not set.
    pub owner: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CashFlow {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub income: Money,
    pub expenses: Money,
    pub net: Money,
    /// Transfers are shown for transparency but are never income or spending.
    pub transfers_moved: Money,
    pub uncategorized_count: i64,
}

#[derive(Debug, Serialize)]
pub struct CategorySpend {
    pub category_id: Option<Id>,
    pub name: String,
    pub spent: Money,
}

#[derive(Debug, Serialize)]
pub struct BudgetLine {
    pub category_id: Id,
    pub name: String,
    pub target: Money,
    pub carried_in: Money,
    pub spent: Money,
    pub left: Money,
    /// 0..100+ for the little bar in the UI.
    pub used_pct: i64,
}

#[derive(Debug, Serialize)]
pub struct Recurring {
    pub counterparty: String,
    pub typical: Money,
    pub latest: Money,
    pub cadence_days: i64,
    pub next_expected: NaiveDate,
    pub occurrences: usize,
    /// Latest vs previous charge, in minor units. Positive = price went up.
    pub change_minor: i64,
    /// active, paused or cancelled (set by you).
    pub state: String,
}

fn parse_date(s: String) -> NaiveDate {
    NaiveDate::parse_from_str(&s, "%Y-%m-%d").unwrap_or_default()
}

fn kind_from(s: &str) -> AccountKind {
    AccountKind::parse(s)
}

// ---- queries (read-only) ----
    pub fn account_balances(v: &Vault, as_of: NaiveDate) -> Result<Vec<AccountBalance>> {
        let mut st = v.conn().prepare(
            "SELECT a.id,a.name,a.kind,a.currency,a.opening_minor,
                    -- The opening balance is the balance at the start of its date: lines before it are history, already in it.
                    COALESCE((SELECT SUM(amount_minor) FROM txn t WHERE t.account_id=a.id AND t.status!='void' AND t.posted_on>=a.opening_date AND t.posted_on<=?1),0),
                    (SELECT MAX(posted_on) FROM txn t WHERE t.account_id=a.id AND t.status!='void'), a.owner
             FROM account a WHERE a.archived=0 ORDER BY a.name",
        )?;
        let rows = st.query_map(params![as_of.to_string()], |r| {
            let cur: String = r.get(3)?;
            let opening: i64 = r.get(4)?;
            let delta: i64 = r.get(5)?;
            let kind: String = r.get(2)?;
            Ok(AccountBalance {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: kind_from(&kind),
                balance: Money::from_minor(opening + delta, Currency::new(&cur).unwrap_or(Currency::CAD)),
                last_activity: r.get::<_, Option<String>>(6)?.map(parse_date),
                owner: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn cash_flow(v: &Vault, from: NaiveDate, to: NaiveDate, currency: Currency) -> Result<CashFlow> {
        let q = |sql: &str| -> Result<i64> {
            Ok(v.conn().query_row(sql, params![from.to_string(), to.to_string(), currency.code()], |r| r.get(0))?)
        };
        let base = "FROM txn_line t JOIN account a ON a.id=t.account_id
                    WHERE t.status!='void' AND t.posted_on BETWEEN ?1 AND ?2 AND t.currency=?3
                    AND a.kind NOT IN ('investment','tfsa','rrsp','fhsa')
                    AND (t.category_id IS NULL OR t.category_id NOT IN (SELECT id FROM category WHERE kind='transfer'))";
        let income = q(&format!("SELECT COALESCE(SUM(amount_minor),0) {base} AND amount_minor>0 AND transfer_group IS NULL AND refund_of IS NULL"))?;
        let out = q(&format!("SELECT COALESCE(SUM(-amount_minor),0) {base} AND amount_minor<0 AND transfer_group IS NULL"))?;
        let refunds = q(&format!("SELECT COALESCE(SUM(amount_minor),0) {base} AND amount_minor>0 AND transfer_group IS NULL AND refund_of IS NOT NULL"))?;
        let moved = q(&format!("SELECT COALESCE(SUM(amount_minor),0) {base} AND amount_minor>0 AND transfer_group IS NOT NULL"))?;
        let uncategorized = q(&format!("SELECT COUNT(DISTINCT t.id) {base} AND transfer_group IS NULL AND category_id IS NULL"))?;
        let expenses = out - refunds;
        Ok(CashFlow {
            from,
            to,
            income: Money::from_minor(income, currency),
            expenses: Money::from_minor(expenses, currency),
            net: Money::from_minor(income - expenses, currency),
            transfers_moved: Money::from_minor(moved, currency),
            uncategorized_count: uncategorized,
        })
    }

    pub fn spending_by_category(v: &Vault, from: NaiveDate, to: NaiveDate, currency: Currency) -> Result<Vec<CategorySpend>> {
        let mut st = v.conn().prepare(
            "SELECT t.category_id, COALESCE(c.name,'Uncategorized'), SUM(-t.amount_minor)
             FROM txn_line t LEFT JOIN category c ON c.id=t.category_id
             WHERE t.status!='void' AND t.transfer_group IS NULL AND t.currency=?3 AND (c.kind IS NULL OR c.kind!='transfer')
               AND t.posted_on BETWEEN ?1 AND ?2 AND (t.amount_minor<0 OR t.refund_of IS NOT NULL)
             GROUP BY t.category_id ORDER BY 3 DESC",
        )?;
        let rows = st.query_map(params![from.to_string(), to.to_string(), currency.code()], |r| {
            Ok(CategorySpend { category_id: r.get(0)?, name: r.get(1)?, spent: Money::from_minor(r.get(2)?, currency) })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn budget_status(v: &Vault, month: &str) -> Result<Vec<BudgetLine>> {
        let start = NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d")
            .map_err(|_| lt_core::CoreError::Invalid("month must be YYYY-MM".into()))?;
        let end = month_end(start);
        let prev = start - Duration::days(1);
        let prev_month = format!("{:04}-{:02}", prev.year(), prev.month());
        use rusqlite::OptionalExtension;
        let mut st = v.conn().prepare(
            "SELECT b.category_id,c.name,b.target_minor,b.currency,b.rollover,
               (SELECT target_minor FROM budget p WHERE p.category_id=b.category_id AND p.month=?4)
             FROM budget b JOIN category c ON c.id=b.category_id WHERE b.month=?1 ORDER BY c.name",
        )?;
        let rows: Vec<(Id, String, i64, String, bool, Option<i64>)> = st
            .query_map(params![month, start.to_string(), end.to_string(), prev_month], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
            })?
            .collect::<std::result::Result<_, _>>()?;
        // Spending in the budget's own currency only (a USD purchase isn't CAD money).
        let spent_in = |cat: &str, cur: &str, f: NaiveDate, t: NaiveDate| -> Result<i64> {
            Ok(v.conn().query_row(
                "SELECT COALESCE(SUM(-amount_minor),0) FROM txn_line WHERE category_id=?1 AND status!='void'
                 AND transfer_group IS NULL AND currency=?4 AND posted_on BETWEEN ?2 AND ?3",
                params![cat, f.to_string(), t.to_string(), cur],
                |r| r.get(0),
            )?)
        };
        // An envelope carries its whole leftover (or overspend) forward, month after month:
        // what came in, plus this month's target, less this month's spending.
        let budget_of = |cat: &str, m: NaiveDate| -> Result<Option<(i64, bool)>> {
            Ok(v.conn()
                .query_row(
                    "SELECT target_minor, rollover FROM budget WHERE category_id=?1 AND month=?2",
                    params![cat, format!("{:04}-{:02}", m.year(), m.month())],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?)
        };
        let carried_into = |cat: &str, cur: &str, first: NaiveDate| -> Result<i64> {
            // Walk back while months roll over (at most two years), then add up going forward.
            let mut chain = vec![];
            let mut m = first;
            for _ in 0..24 {
                let Some((_, roll)) = budget_of(cat, m)? else { break };
                if !roll {
                    break;
                }
                let Some(p) = m.checked_sub_months(chrono::Months::new(1)) else { break };
                match budget_of(cat, p)? {
                    Some((t, _)) => chain.push((p, t)),
                    None => break,
                }
                m = p;
            }
            let mut carry = 0;
            // The oldest month in the chain had nothing carried in (the walk stopped there).
            for (p, t) in chain.iter().rev() {
                carry = t + carry - spent_in(cat, cur, *p, month_end(*p))?;
            }
            Ok(carry)
        };
        let mut out = vec![];
        for (cat, name, target, cur, rollover, _prev_target) in rows {
            let currency = Currency::new(&cur)?;
            let spent = spent_in(&cat, &cur, start, end)?;
            let carried = if rollover { carried_into(&cat, &cur, start)? } else { 0 };
            let avail = target + carried;
            out.push(BudgetLine {
                category_id: cat,
                name,
                target: Money::from_minor(target, currency),
                carried_in: Money::from_minor(carried, currency),
                spent: Money::from_minor(spent, currency),
                left: Money::from_minor(avail - spent, currency),
                used_pct: if avail > 0 { spent * 100 / avail } else if spent > 0 { 100 } else { 0 },
            });
        }
        Ok(out)
    }


    /// Active repeating charges only: what the forecast, alerts and pace count on.
    pub fn recurring_charges(v: &Vault, lookback_days: i64, today: NaiveDate) -> Result<Vec<Recurring>> {
        Ok(recurring_all(v, lookback_days, today)?.into_iter().filter(|r| r.state == "active").collect())
    }

    /// Spots subscriptions and bills: 3+ similar outflows (2 a year apart) to the same payee at a
    /// steady interval, including ones you paused or cancelled.
    pub fn recurring_all(v: &Vault, lookback_days: i64, today: NaiveDate) -> Result<Vec<Recurring>> {
        let states: HashMap<String, String> = {
            let mut st = v.conn().prepare("SELECT merchant,state FROM recurring_state")?;
            let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.filter_map(|x| x.ok()).collect();
            r
        };
        let from = today - Duration::days(lookback_days);
        // A yearly plan shows twice only in two years of records: those are read further back (one still charged in
        // the stretch asked); everything else from the stretch asked only, so a bill that stopped long ago stays gone.
        let from_yearly = today - Duration::days(lookback_days.max(800));
        let mut st = v.conn().prepare(
            "SELECT LOWER(TRIM(counterparty)), posted_on, amount_minor, currency FROM txn
             WHERE status!='void' AND amount_minor<0 AND transfer_group IS NULL AND counterparty IS NOT NULL
               AND (category_id IS NULL OR category_id NOT IN (SELECT id FROM category WHERE kind='transfer'))
               AND posted_on>=?1 ORDER BY 1, 2",
        )?;
        let rows: Vec<(String, String, i64, String)> = st
            .query_map(params![from_yearly.to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let mut groups: HashMap<String, Vec<(NaiveDate, i64, String)>> = HashMap::new();
        for (cp, d, a, c) in rows {
            groups.entry(crate::merchants::clean_name(&cp)).or_default().push((parse_date(d), -a, c));
        }
        let mut out = vec![];
        for (payee, mut all) in groups {
            // Rows came sorted by raw text; "GYM 1111" and "GYM 2222" interleave by date.
            all.sort_by_key(|x| x.0);
            let recent: Vec<_> = all.iter().filter(|x| x.0 >= from).cloned().collect();
            let found = steady_repeat(&recent).map(|s| (s, recent)).or_else(|| {
                let yearly = steady_repeat(&all).filter(|(median, _)| (350..=380).contains(median));
                yearly.filter(|_| all.last().is_some_and(|l| l.0 >= from)).map(|s| (s, all.clone()))
            });
            let Some(((median, typical), list)) = found else { continue };
            let n = list.len();
            let cur = Currency::new(&list[n - 1].2)?;
            out.push(Recurring {
                counterparty: payee.clone(),
                typical: Money::from_minor(typical, cur),
                latest: Money::from_minor(list[n - 1].1, cur),
                cadence_days: median,
                next_expected: crate::calc::repeat_on(list[n - 1].0, median, 1),
                occurrences: n,
                change_minor: list[n - 1].1 - list[n - 2].1,
                state: states.get(&payee.to_lowercase()).cloned().unwrap_or_else(|| "active".into()),
            });
        }
        out.sort_by(|a, b| a.next_expected.cmp(&b.next_expected));
        Ok(out)
    }

    /// Charges to one payee, oldest first, that repeat: a steady gap (its median) and about the same amount each time
    /// (the usual one). None when they don't.
    fn steady_repeat(list: &[(NaiveDate, i64, String)]) -> Option<(i64, i64)> {
        if list.len() < 2 {
            return None;
        }
        let gaps: Vec<i64> = list.windows(2).map(|w| (w[1].0 - w[0].0).num_days()).collect();
        // Two charges are enough only a year apart: a yearly plan has just two in two years of records, and
        // would otherwise never be found (so no heads-up before it renews).
        if list.len() == 2 && !(350..=380).contains(&gaps[0]) {
            return None;
        }
        let mut sorted = gaps.clone();
        sorted.sort();
        let median = sorted[sorted.len() / 2];
        if !(6..=400).contains(&median) {
            return None;
        }
        let steady = gaps.iter().filter(|g| (**g - median).abs() <= (median / 5).max(3)).count();
        if steady * 10 < gaps.len() * 7 {
            return None;
        }
        let mut amts: Vec<i64> = list.iter().map(|x| x.1).collect();
        amts.sort();
        let typical = amts[amts.len() / 2];
        // A bill costs about the same each time; a grocery store doesn't. Most charges
        // must be within 15% (or $2) of the usual amount to count as repeating.
        let near = amts.iter().filter(|a| (**a - typical).abs() <= (typical.abs() * 15 / 100).max(200)).count();
        if near * 10 < amts.len() * 7 {
            return None;
        }
        Some((median, typical))
    }


/// The `k`th time a repeat that comes every `cadence_days` falls after `from` (k = 0 is `from` itself). A monthly
/// one moves by calendar months, so rent on the 1st stays on the 1st (30 days on would put December's on the 31st);
/// quarterly, half-yearly and yearly ones the same. Anything else moves by its days. Counted from `from` each time,
/// so a charge on the 31st comes back to the 31st after a short month.
pub fn repeat_on(from: NaiveDate, cadence_days: i64, k: u32) -> NaiveDate {
    let months = match cadence_days {
        27..=33 => 1,
        85..=95 => 3,
        175..=190 => 6,
        350..=380 => 12,
        _ => 0,
    };
    let by_days = || from + Duration::days(cadence_days.max(1) * k as i64);
    if months == 0 {
        return by_days();
    }
    from.checked_add_months(chrono::Months::new(months * k)).unwrap_or_else(by_days)
}

/// Every date a repeat falls on from `first` through `end`, in order (`first` included when it isn't after `end`).
pub fn repeats_through(first: NaiveDate, cadence_days: i64, end: NaiveDate) -> impl Iterator<Item = NaiveDate> {
    (0u32..).map(move |k| repeat_on(first, cadence_days, k)).take_while(move |d| *d <= end)
}

pub fn month_end(start: NaiveDate) -> NaiveDate {
    start
        .checked_add_months(chrono::Months::new(1))
        .map(|d| d - Duration::days(1))
        .unwrap_or(start)
}

/// "NETFLIX.COM 866-579" and "Netflix.com 555" become "netflix.com".
pub fn normalize_payee(s: &str) -> String {
    s.split_whitespace()
        .filter(|w| !w.chars().any(|c| c.is_ascii_digit()) && *w != "#")
        .take(3)
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

#[derive(Debug, Serialize)]
pub struct Amortization {
    pub payments: u32,
    pub total_interest: Money,
    pub paid_off_after_months: u32,
    pub schedule: Vec<(u32, Money, Money, Money)>, // (n, interest, principal, balance)
}

/// Loan payoff with optional extra payment. `annual_rate` like 0.0549.
pub fn amortize(principal: Money, annual_rate: Decimal, per_year: u32, payment: Money, extra: Money) -> Result<Amortization> {
    amortize_compounded(principal, annual_rate, per_year, per_year, payment, extra)
}

/// Same, with the rate compounded `compound_per_year` times a year. Canadian fixed-rate
/// mortgages compound twice a year (Interest Act s.6): pass 2. Cards and lines of credit: pass `per_year`.
pub fn amortize_compounded(principal: Money, annual_rate: Decimal, per_year: u32, compound_per_year: u32, payment: Money, extra: Money) -> Result<Amortization> {
    if !(1..=365).contains(&per_year) || !(1..=365).contains(&compound_per_year) {
        return Err(lt_core::CoreError::Invalid("payments per year must be 1 to 365".into()));
    }
    let cur = principal.currency;
    let r = if compound_per_year == per_year {
        annual_rate / Decimal::from(per_year)
    } else {
        // Same yearly growth, paid per period: (1 + a/m)^(m/n) - 1.
        use rust_decimal::prelude::{FromPrimitive, ToPrimitive};
        let a = annual_rate.to_f64().unwrap_or(0.0);
        let m = compound_per_year as f64;
        let per = (1.0 + a / m).powf(m / per_year as f64) - 1.0;
        Decimal::from_f64(per).unwrap_or_default().round_dp(12)
    };
    let mut bal = principal.minor;
    let mut total_int = 0i64;
    let mut sched = vec![];
    let mut n = 0u32;
    while bal > 0 && n < per_year * 60 {
        n += 1;
        let int = Money::from_minor(bal, cur).mul(r, Rounding::HalfUp)?.minor;
        let pay = (payment.minor + extra.minor).min(bal + int);
        if pay <= int {
            return Err(lt_core::CoreError::Invalid("payment doesn't cover interest; the loan never ends".into()));
        }
        let princ = pay - int;
        bal -= princ;
        total_int += int;
        sched.push((n, Money::from_minor(int, cur), Money::from_minor(princ, cur), Money::from_minor(bal, cur)));
    }
    if bal > 0 {
        return Err(lt_core::CoreError::Invalid("at this payment the loan isn't paid off within 60 years".into()));
    }
    Ok(Amortization {
        payments: n,
        total_interest: Money::from_minor(total_int, cur),
        paid_off_after_months: (n * 12).div_ceil(per_year),
        schedule: sched,
    })
}

/// Split a shared bill by weights; the sum always equals the bill.
pub fn split_shared(bill: Money, participants: &[(String, u32)]) -> Result<Vec<(String, Money)>> {
    let weights: Vec<u32> = participants.iter().map(|p| p.1).collect();
    Ok(participants.iter().map(|p| p.0.clone()).zip(bill.allocate(&weights)?).collect())
}

/// Next due date; month-end clamps (Jan 31 -> Feb 28/29).
pub fn next_due(due: &str, recurrence: &str) -> Option<NaiveDate> {
    use chrono::{Datelike, Duration, Months};
    let d = NaiveDate::parse_from_str(due, "%Y-%m-%d").ok()?;
    match recurrence {
        "weekly" => Some(d + Duration::days(7)),
        "biweekly" => Some(d + Duration::days(14)),
        "monthly" => d.checked_add_months(Months::new(1)),
        "quarterly" => d.checked_add_months(Months::new(3)),
        "yearly" => d.checked_add_months(Months::new(12)).or_else(|| NaiveDate::from_ymd_opt(d.year() + 1, 2, 28)),
        _ => None,
    }
}
