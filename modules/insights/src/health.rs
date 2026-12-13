//! Data health (is LifeThrift's picture complete and current?), what changed
//! net worth this month, and the numbers the retirement plan starts from.

use std::collections::HashMap;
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
        count(v, "SELECT COUNT(DISTINCT id) FROM txn_line WHERE category_id IS NULL AND transfer_group IS NULL AND status!='void' AND posted_on>=?1", &[&d90]), "money");
    if v.enabled("capture")? {
        add("duplicates", "copy", "Matches to confirm".into(), count(v, "SELECT COUNT(*) FROM match_suggestion WHERE state='open'", &[]), "capture");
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
    // A rate is only updated when you ask; a months-old one quietly skews every total.
    let used: Vec<String> = {
        let mut st = v.conn().prepare("SELECT DISTINCT currency FROM account WHERE archived=0 AND currency!=?1")?;
        let r = st.query_map(params![base.code()], |r| r.get(0))?.filter_map(|x| x.ok()).collect();
        r
    };
    let week = today - Duration::days(7);
    let stale = used
        .iter()
        .filter_map(|c| Currency::new(c).ok())
        .filter(|c| lt_core::find_rate(rates, *c, base, today).is_some_and(|r| r.as_of < week))
        .count();
    add("fx_old", "globe", "Exchange rates over a week old".into(), stale as i64, "vault");
    if v.enabled("tax")? {
        let registered = count(v, "SELECT COUNT(DISTINCT kind) FROM account WHERE archived=0 AND kind IN ('tfsa','rrsp','fhsa')", &[]);
        let set = count(v, "SELECT COUNT(DISTINCT plan) FROM tax_room", &[]);
        add("room", "piggy", "TFSA/RRSP/FHSA room not set".into(), (registered - set).max(0), "inputs");
    }
    // Nothing recorded yet: the planning rates have nothing to skew, so they don't ask for you before your first statement.
    let has_records = count(v, "SELECT COUNT(*) FROM txn WHERE status!='void'", &[]) > 0;
    add("assumptions", "sliders", "Rates to re-check".into(), if has_records { stale_assumptions } else { 0 }, "inputs");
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
    // Income and spending in every currency, turned into yours, so USD spending isn't put
    // down to "markets".
    let curs: Vec<String> = {
        let mut st = v.conn().prepare("SELECT DISTINCT currency FROM txn WHERE posted_on BETWEEN ?1 AND ?2")?;
        let r = st.query_map(params![month_start.to_string(), today.to_string()], |r| r.get(0))?.filter_map(|x| x.ok()).collect();
        r
    };
    let (mut income, mut spending) = (0i64, 0i64);
    for c in curs {
        let Ok(c) = Currency::new(&c) else { continue };
        let cf = lt_money::cash_flow(v, month_start, today, c)?;
        let conv = |m: Money| -> Result<Option<i64>> {
            if c == base {
                return Ok(Some(m.minor));
            }
            Ok(match lt_core::find_rate(rates, c, base, today) {
                Some(r) => Some(m.convert(&r, lt_core::Rounding::HalfEven)?.minor),
                None => None,
            })
        };
        income += conv(cf.income)?.unwrap_or(0);
        spending += conv(cf.expenses)?.unwrap_or(0);
    }
    let other = b.net.minor - a.net.minor - income + spending;
    Ok(Change { from: month_start, to: today, start: a.net, end: b.net, income: Money::from_minor(income, base), spending: Money::from_minor(spending, base), markets_other: Money::from_minor(other, base) })
}

#[derive(Debug, Serialize)]
pub struct Starting {
    /// Savings, registered and investment accounts, as spendable money: RRSP after the
    /// assumed tax on withdrawal; FHSA and goal accounts left out (they're for other things).
    pub saved: Money,
    /// What's owed (cards, loans, mortgage, line of credit), shown beside it.
    pub debts: Money,
    /// The tax rate assumed on RRSP withdrawals, percent.
    pub rrsp_tax_pct: f64,
    pub monthly_income: Money,
    pub monthly_spend: Money,
    pub monthly_saving: Money,
    pub months_seen: i64,
}

/// Where the retirement plan starts: money set aside, and the last 12 months'
/// average income and spending.
pub fn starting_point(v: &Vault, today: NaiveDate, base: Currency, rates: &[FxRate], rrsp_tax_pct: f64) -> Result<Starting> {
    let to_base = |m: Money| -> Result<Option<i64>> {
        if m.currency == base {
            return Ok(Some(m.minor));
        }
        Ok(match lt_core::find_rate(rates, m.currency, base, today) {
            Some(r) => Some(m.convert(&r, lt_core::Rounding::HalfEven)?.minor),
            None => None,
        })
    };
    let goal_accts: Vec<String> = {
        let mut st = v.conn().prepare("SELECT account_id FROM goal_account")?;
        let r = st.query_map([], |r| r.get(0))?.filter_map(|x| x.ok()).collect();
        r
    };
    let keep = (1.0 - rrsp_tax_pct.clamp(0.0, 60.0) / 100.0).max(0.0);
    let after_tax = |kind: AccountKind, minor: i64| -> i64 { if matches!(kind, AccountKind::Rrsp) { (minor as f64 * keep).round() as i64 } else { minor } };
    let balances = lt_money::account_balances(v, today)?;
    let kind_of: HashMap<String, AccountKind> = balances.iter().map(|b| (b.id.clone(), b.kind)).collect();
    let (mut saved, mut debts) = (0i64, 0i64);
    for b in &balances {
        if matches!(b.kind, AccountKind::CreditCard | AccountKind::Loan | AccountKind::Mortgage | AccountKind::LineOfCredit | AccountKind::OtherLiability) {
            if let Some(x) = to_base(b.balance)? {
                debts += (-x).max(0);
            }
            continue;
        }
        if goal_accts.contains(&b.id) || matches!(b.kind, AccountKind::Fhsa) {
            continue;
        }
        if matches!(b.kind, AccountKind::Savings) || (b.kind.is_investment() && !v.enabled("invest")?) {
            if let Some(x) = to_base(b.balance)? {
                saved += after_tax(b.kind, x);
            }
        }
    }
    if v.enabled("invest")? {
        for h in lt_invest::holdings(v, today)? {
            let kind = kind_of.get(&h.account_id).copied().unwrap_or(AccountKind::Investment);
            if goal_accts.contains(&h.account_id) || matches!(kind, AccountKind::Fhsa) {
                continue;
            }
            if let Some(mv) = h.market_value {
                if let Some(x) = to_base(mv)? {
                    saved += after_tax(kind, x);
                }
            }
        }
    }
    let first = today.with_day(1).unwrap_or(today);
    let from = first - Duration::days(365);
    let last = first - Duration::days(1);
    let cf = lt_money::cash_flow(v, from, last, base)?;
    // Months the pay-receiving accounts actually cover: 12 months of card history next to
    // 3 months of chequing mustn't spread three paycheques over twelve months.
    let months: i64 = v
        .conn()
        .query_row(
            "SELECT COUNT(DISTINCT substr(posted_on,1,7)) FROM txn WHERE posted_on BETWEEN ?1 AND ?2 AND status!='void'
               AND account_id IN (SELECT DISTINCT account_id FROM txn WHERE amount_minor>0 AND transfer_group IS NULL AND status!='void' AND posted_on BETWEEN ?1 AND ?2)",
            params![from.to_string(), last.to_string()],
            |r| r.get(0),
        )
        .unwrap_or(0)
        .max(1);
    let m = |x: i64| Money::from_minor(x / months, base);
    Ok(Starting {
        saved: Money::from_minor(saved, base),
        debts: Money::from_minor(debts, base),
        rrsp_tax_pct,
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
