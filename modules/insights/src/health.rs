//! Data health (is LifeThrift's picture complete and current?), what changed
//! net worth this month, and the numbers the retirement plan starts from.

use crate::{net_worth, NetWorth};
use chrono::{Datelike, Duration, NaiveDate};
use lt_core::{AccountKind, Currency, FxRate, Money, Result, Vault};
use rusqlite::params;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Check {
    pub id: &'static str,
    pub icon: &'static str,
    pub label: String,
    pub count: i64,
    pub ok: bool,
    /// Page that fixes it.
    pub go: &'static str,
}

fn count(v: &Vault, sql: &str, p: &[&dyn rusqlite::ToSql]) -> i64 {
    v.conn().query_row(sql, p, |r| r.get(0)).unwrap_or(0)
}

pub fn health(v: &Vault, today: NaiveDate, base: Currency, rates: &[FxRate], stale_assumptions: i64) -> Result<Vec<Check>> {
    let d90 = (today - Duration::days(90)).to_string();
    let d35 = (today - Duration::days(35)).to_string();
    let mut out = vec![];
    let mut add = |id, icon, label: String, count: i64, go| out.push(Check { id, icon, ok: count == 0, label, count, go });

    add("uncategorized", "tag", "Uncategorized (90 days)".into(),
        count(v, "SELECT COUNT(*) FROM txn WHERE category_id IS NULL AND transfer_group IS NULL AND status!='void' AND posted_on>=?1", &[&d90]), "money");
    if v.enabled("capture")? {
        add("duplicates", "copy", "Possible duplicates".into(), count(v, "SELECT COUNT(*) FROM match_suggestion WHERE state='open'", &[]), "capture");
        add("receipts", "receipt", "Receipts to check".into(), count(v, "SELECT COUNT(*) FROM receipt WHERE review IN ('needs_review','mismatch')", &[]), "capture");
    }
    let cov = lt_money::coverage::coverage(v, today, 12)?;
    add("statements", "file", "Months with no statement".into(), cov.iter().map(|a| a.missing_months as i64).sum(), "capture");
    add("gaps", "alert", "Balances that don't line up".into(), cov.iter().map(|a| (a.breaks.len() + a.not_adding_up) as i64).sum(), "capture");
    add("quiet", "clock", "Accounts not updated in 5 weeks".into(),
        count(v, "SELECT COUNT(*) FROM account a WHERE a.archived=0 AND a.kind NOT IN ('cash','other_asset','other_liability','loan','mortgage')
                  AND COALESCE((SELECT MAX(posted_on) FROM txn WHERE account_id=a.id),'0')<?1", &[&d35]), "capture");
    if v.enabled("invest")? {
        let h = lt_invest::holdings(v, today)?;
        add("prices", "trendUp", "Holdings with old prices".into(), h.iter().filter(|x| x.stale).count() as i64, "invest");
        add("fx_trades", "globe", "Foreign trades missing a rate".into(), lt_invest::adjusted_cost_base(v, today)?.iter().filter(|a| a.incomplete).count() as i64, "invest");
    }
    add("fx", "globe", "Currencies with no exchange rate".into(), net_worth(v, today, base, rates)?.missing_fx.len() as i64, "vault");
    if v.enabled("tax")? {
        let registered = count(v, "SELECT COUNT(DISTINCT kind) FROM account WHERE archived=0 AND kind IN ('tfsa','rrsp','fhsa')", &[]);
        let set = count(v, "SELECT COUNT(DISTINCT plan) FROM tax_room", &[]);
        add("room", "piggy", "TFSA/RRSP/FHSA room not set".into(), (registered - set).max(0), "inputs");
    }
    add("assumptions", "sliders", "Rates to re-check".into(), stale_assumptions, "inputs");
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct Change {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub start: Money,
    pub end: Money,
    pub income: Money,
    pub spending: Money,
    /// Everything else: market moves, valuations, currency, loan interest.
    pub markets_other: Money,
}

/// Net worth at the start and end of the month, split into what you earned,
/// what you spent, and everything else.
pub fn net_worth_change(v: &Vault, month_start: NaiveDate, today: NaiveDate, base: Currency, rates: &[FxRate]) -> Result<Change> {
    let before = month_start - Duration::days(1);
    let a: NetWorth = net_worth(v, before, base, rates)?;
    let b: NetWorth = net_worth(v, today, base, rates)?;
    let cf = lt_money::cash_flow(v, month_start, today, base)?;
    let other = b.net.minor - a.net.minor - cf.income.minor + cf.expenses.minor;
    Ok(Change { from: month_start, to: today, start: a.net, end: b.net, income: cf.income, spending: cf.expenses, markets_other: Money::from_minor(other, base) })
}

#[derive(Debug, Serialize)]
pub struct Starting {
    /// Savings, registered and investment accounts.
    pub saved: Money,
    pub monthly_income: Money,
    pub monthly_spend: Money,
    pub monthly_saving: Money,
    pub months_seen: i64,
}

/// Where the retirement plan starts: money set aside, and the last 12 months'
/// average income and spending.
pub fn starting_point(v: &Vault, today: NaiveDate, base: Currency, rates: &[FxRate]) -> Result<Starting> {
    let mut saved = 0i64;
    for b in lt_money::account_balances(v, today)? {
        if matches!(b.kind, AccountKind::Savings) || (b.kind.is_investment() && !v.enabled("invest")?) {
            if b.balance.currency == base {
                saved += b.balance.minor;
            } else if let Some(r) = rates.iter().filter(|r| r.from == b.balance.currency && r.to == base).max_by_key(|r| r.as_of) {
                saved += b.balance.convert(r, lt_core::Rounding::HalfEven)?.minor;
            }
        }
    }
    if v.enabled("invest")? {
        for h in lt_invest::holdings(v, today)? {
            if let Some(mv) = h.market_value {
                if mv.currency == base {
                    saved += mv.minor;
                } else if let Some(r) = rates.iter().filter(|r| r.from == mv.currency && r.to == base).max_by_key(|r| r.as_of) {
                    saved += mv.convert(r, lt_core::Rounding::HalfEven)?.minor;
                }
            }
        }
    }
    let first = today.with_day(1).unwrap_or(today);
    let from = first - Duration::days(365);
    let cf = lt_money::cash_flow(v, from, first - Duration::days(1), base)?;
    let months: i64 = v
        .conn()
        .query_row("SELECT COUNT(DISTINCT substr(posted_on,1,7)) FROM txn WHERE posted_on BETWEEN ?1 AND ?2", params![from.to_string(), (first - Duration::days(1)).to_string()], |r| r.get(0))
        .unwrap_or(0)
        .max(1);
    let m = |x: i64| Money::from_minor(x / months, base);
    Ok(Starting {
        saved: Money::from_minor(saved, base),
        monthly_income: m(cf.income.minor),
        monthly_spend: m(cf.expenses.minor),
        monthly_saving: m(cf.income.minor - cf.expenses.minor),
        months_seen: months,
    })
}


#[derive(Debug, Serialize)]
pub struct Buffer {
    /// Days your cash would cover at your usual everyday spending.
    pub days: i64,
    pub cash: Money,
    pub per_day: Money,
    /// Same measure at the end of each of the last 6 months, oldest first.
    pub trend: Vec<(String, i64)>,
}

/// "Buffer days": cash in chequing, savings and wallet (minus card balances)
/// divided by what you spend on a usual day. 30+ means this month's bills are
/// paid with last month's money.
pub fn buffer_days(v: &Vault, today: NaiveDate, base: Currency) -> Result<Buffer> {
    let at = |day: NaiveDate| -> Result<(i64, i64)> {
        let mut cash = 0i64;
        for b in lt_money::account_balances(v, day)? {
            if b.balance.currency != base {
                continue;
            }
            if b.kind.is_cash() {
                cash += b.balance.minor;
            } else if matches!(b.kind, AccountKind::CreditCard) {
                cash += b.balance.minor.min(0);
            }
        }
        let cf = lt_money::cash_flow(v, day - Duration::days(90), day, base)?;
        Ok((cash, (cf.expenses.minor / 90).max(1)))
    };
    let (cash, per_day) = at(today)?;
    let mut trend = vec![];
    let mut m = today.with_day(1).unwrap_or(today);
    for _ in 0..6 {
        let end = m - Duration::days(1);
        let (c, p) = at(end)?;
        trend.push((end.format("%Y-%m").to_string(), (c / p).max(0)));
        m = end.with_day(1).unwrap_or(end);
    }
    trend.reverse();
    Ok(Buffer { days: (cash / per_day).max(0), cash: Money::from_minor(cash, base), per_day: Money::from_minor(per_day, base), trend })
}
