//! Insights: answers that need more than one feature — net worth, cash forecast,
//! and the daily briefing behind the Overview screen. Read-only; owns no tables.
//! Each part checks whether its source feature is switched on and skips it if not.

pub mod found;
pub mod health;
pub mod why;

use chrono::{Datelike, Duration, NaiveDate};
use lt_core::{parse_date, AccountKind, Currency, FxRate, Money, Result, Rounding, Vault};
use rusqlite::params;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Serialize)]
pub struct NetWorth {
    pub as_of: NaiveDate,
    pub currency: Currency,
    pub assets: Money,
    pub liabilities: Money,
    pub net: Money,
    /// Currencies skipped because no FX rate was given for them.
    pub missing_fx: Vec<String>,
}

/// Assets minus liabilities at a date, in one currency, using only the rates given.
pub fn net_worth(v: &Vault, as_of: NaiveDate, currency: Currency, rates: &[FxRate]) -> Result<NetWorth> {
    let (mut assets, mut liabilities) = (0i64, 0i64);
    let mut missing = vec![];
    let to_base = |m: Money, missing: &mut Vec<String>| -> Result<Option<i64>> {
        if m.currency == currency {
            return Ok(Some(m.minor));
        }
        match lt_core::find_rate(rates, m.currency, currency, as_of) {
            Some(r) => Ok(Some(m.convert(&r, Rounding::HalfEven)?.minor)),
            None => {
                missing.push(m.currency.to_string());
                Ok(None)
            }
        }
    };
    if v.enabled(lt_money::KEY)? {
        for b in lt_money::account_balances(v, as_of)? {
            if b.kind.is_investment() && v.enabled(lt_invest::KEY)? {
                continue; // counted from holdings below
            }
            if let Some(x) = to_base(b.balance, &mut missing)? {
                if b.kind.is_liability() { liabilities -= x } else { assets += x }
            }
        }
    }
    if v.enabled(lt_household::KEY)? {
        let mut st = v.conn().prepare(
            "SELECT a.currency, v.value_minor, a.kind FROM asset a JOIN valuation v ON v.asset_id=a.id
             WHERE v.valued_on=(SELECT MAX(valued_on) FROM valuation WHERE asset_id=a.id AND valued_on<=?1)",
        )?;
        let vals: Vec<(String, i64, String)> = st
            .query_map(params![as_of.to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<std::result::Result<_, _>>()?;
        for (cur, val, kind) in vals {
            if let Some(x) = to_base(Money::from_minor(val, Currency::new(&cur)?), &mut missing)? {
                if kind == "liability" { liabilities += x } else { assets += x }
            }
        }
    }
    for h in lt_invest::holdings(v, as_of)? {
        if let Some(x) = h.market_value.map(|mv| to_base(mv, &mut missing)).transpose()?.flatten() {
            assets += x;
        }
    }
    missing.sort();
    missing.dedup();
    Ok(NetWorth {
        as_of,
        currency,
        assets: Money::from_minor(assets, currency),
        liabilities: Money::from_minor(liabilities, currency),
        net: Money::from_minor(assets - liabilities, currency),
        missing_fx: missing,
    })
}

/// Cash day by day: today's cash, minus known obligations and detected recurring bills,
/// plus pay that repeats, less what's owed on cards (about three weeks out, when a
/// statement is usually due). A recurring bill that matches an obligation (same amount,
/// within 5 days) counts once. Anything expected already but not seen yet lands on today.
pub fn cash_forecast(v: &Vault, today: NaiveDate, days: i64, currency: Currency) -> Result<Vec<(NaiveDate, Money)>> {
    if !v.enabled(lt_money::KEY)? {
        return Ok(vec![]);
    }
    let mut cash: i64 = lt_money::account_balances(v, today)?
        .into_iter()
        .filter(|b| b.kind.is_cash() && b.balance.currency == currency)
        .map(|b| b.balance.minor)
        .sum();
    let end = today + Duration::days(days);
    let mut events: HashMap<NaiveDate, i64> = HashMap::new();
    let mut known: Vec<(NaiveDate, i64)> = vec![];
    if v.enabled(lt_household::KEY)? {
        let mut st = v.conn().prepare(
            "SELECT due_on, recurrence, amount_minor, anchor_day FROM obligation WHERE done=0 AND amount_minor IS NOT NULL AND currency=?1",
        )?;
        let obs: Vec<(String, Option<String>, i64, Option<u32>)> = st
            .query_map(params![currency.code()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<std::result::Result<_, _>>()?;
        for (due, rec, amt, anchor) in obs {
            let mut d = parse_date(&due);
            let anchor = anchor.unwrap_or_else(|| d.day());
            while d <= end {
                let on = d.max(today);
                *events.entry(on).or_default() -= amt;
                known.push((on, amt));
                match rec.as_deref().and_then(|r| lt_household::next_due_on(d, r, anchor)) {
                    Some(n) => d = n,
                    None => break,
                }
            }
        }
    }
    for r in lt_money::recurring_charges(v, 400, today)? {
        if r.latest.currency != currency {
            continue;
        }
        let mut d = r.next_expected;
        while d <= end {
            let on = d.max(today);
            let dup = known.iter().any(|(kd, ka)| *ka == r.typical.minor && (*kd - on).num_days().abs() <= 5);
            if !dup {
                *events.entry(on).or_default() -= r.typical.minor;
            }
            d += Duration::days(r.cadence_days.max(1));
        }
    }
    for inc in lt_money::spending::recurring_income(v, today, currency)? {
        let mut d = inc.next_expected;
        while d <= end {
            *events.entry(d.max(today)).or_default() += inc.typical.minor;
            d += Duration::days(inc.cadence_days.max(1));
        }
    }
    let owed_on_cards: i64 = lt_money::account_balances(v, today)?
        .into_iter()
        .filter(|b| matches!(b.kind, AccountKind::CreditCard) && b.balance.currency == currency && b.balance.minor < 0)
        .map(|b| b.balance.minor)
        .sum();
    let card_day = (today + Duration::days(21)).min(end);
    *events.entry(card_day).or_default() += owed_on_cards;
    let mut out = vec![];
    let mut d = today;
    while d <= end {
        cash += events.get(&d).copied().unwrap_or(0);
        out.push((d, Money::from_minor(cash, currency)));
        d += Duration::days(1);
    }
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct AlertLine {
    pub id: String,
    pub title: String,
    pub detail: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Briefing {
    pub today: NaiveDate,
    pub net_worth: NetWorth,
    pub month: Option<lt_money::CashFlow>,
    pub accounts: Vec<lt_money::AccountBalance>,
    pub due_soon: Vec<lt_household::Deadline>,
    pub recurring: Vec<lt_money::Recurring>,
    pub watch: Vec<lt_invest::WatchRow>,
    pub alerts: Vec<AlertLine>,
    pub review_queue: i64,
    pub conflicts: i64,
    pub lowest_cash_30d: Option<(NaiveDate, Money)>,
    /// No activity in 35+ days: that account's number may be out of date.
    pub stale_accounts: Vec<String>,
    pub last_sync: Option<String>,
}

/// Everything the Overview screen needs, in one call. Run Radar first so alerts are fresh.
pub fn briefing(v: &Vault, today: NaiveDate, currency: Currency, rates: &[FxRate]) -> Result<Briefing> {
    let start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
    let money_on = v.enabled(lt_money::KEY)?;
    let accounts = if money_on { lt_money::account_balances(v, today)? } else { vec![] };
    let stale = accounts
        .iter()
        .filter(|a| !matches!(a.kind, AccountKind::OtherAsset | AccountKind::OtherLiability))
        .filter(|a| a.last_activity.map_or(true, |d| (today - d).num_days() > 35))
        .map(|a| a.name.clone())
        .collect();
    let review: i64 = if v.enabled(lt_capture::KEY)? {
        v.conn().query_row(
            "SELECT (SELECT COUNT(*) FROM receipt WHERE review IN ('needs_review','mismatch'))
                  + (SELECT COUNT(*) FROM match_suggestion WHERE state='open')",
            [],
            |r| r.get(0),
        )?
    } else {
        0
    };
    let conflicts: i64 = v.conn().query_row("SELECT COUNT(*) FROM conflict WHERE resolved=0", [], |r| r.get(0))?;
    let alerts = {
        let has = v.conn().query_row("SELECT 1 FROM sqlite_master WHERE name='alert'", [], |_| Ok(true)).unwrap_or(false);
        if has && v.enabled("radar")? {
            let mut st = v.conn().prepare("SELECT id,title,detail FROM alert WHERE seen=0 ORDER BY created_at DESC LIMIT 20")?;
            let r = st.query_map([], |r| Ok(AlertLine { id: r.get(0)?, title: r.get(1)?, detail: r.get(2)? }))?.collect::<std::result::Result<_, _>>()?;
            r
        } else {
            vec![]
        }
    };
    Ok(Briefing {
        today,
        net_worth: net_worth(v, today, currency, rates)?,
        month: if money_on { Some(lt_money::cash_flow(v, start, lt_money::month_end(start), currency)?) } else { None },
        accounts,
        due_soon: if v.enabled(lt_household::KEY)? { lt_household::upcoming_deadlines(v, today, 30)? } else { vec![] },
        recurring: if money_on {
            lt_money::recurring_charges(v, 400, today)?.into_iter().filter(|r| r.next_expected <= today + Duration::days(30)).collect()
        } else {
            vec![]
        },
        watch: lt_invest::watchlist(v, chrono::Utc::now())?,
        alerts,
        review_queue: review,
        conflicts,
        lowest_cash_30d: cash_forecast(v, today, 30, currency)?.into_iter().min_by_key(|(_, m)| m.minor),
        stale_accounts: stale,
        last_sync: v.meta_get("last_sync")?,
    })
}

// ---------------------------------------------------------------- how am I doing

#[derive(Debug, Serialize)]
pub struct PacePoint {
    pub day: u32,
    /// Spent so far this month (cumulative), up to today.
    pub spent: Option<i64>,
    /// Projected cumulative spend from today to month end.
    pub projected: Option<i64>,
    /// Cumulative income: received plus expected.
    pub income: i64,
}

#[derive(Debug, Serialize)]
pub struct Pace {
    pub month: String,
    pub day: u32,
    pub days_in_month: u32,
    pub income_so_far: Money,
    pub spent_so_far: Money,
    pub income_expected: Money,
    pub bills_left: Money,
    /// Everyday spending per day (bills and subscriptions taken out).
    pub daily_rate: Money,
    pub projected_income: Money,
    pub projected_spend: Money,
    pub projected_net: Money,
    pub break_even: bool,
    /// "on_track" (saving 10%+), "tight" (just breaking even), "over" (spending more than comes in)
    pub status: &'static str,
    /// What you can spend per day for the rest of the month and still break even.
    pub safe_per_day: Money,
    /// Share of income kept, in whole percent (can be negative).
    pub savings_rate_pct: i64,
    /// This month's projected spend vs your 3-month average, in whole percent (100 = same).
    pub vs_usual_pct: Option<i64>,
    pub usual_spend: Option<Money>,
    /// Months your cash would last at your usual spending.
    pub runway_months: Option<f64>,
    /// Which day of the month you'd hit zero at this pace (if you would).
    pub runs_out_day: Option<u32>,
    pub points: Vec<PacePoint>,
    /// Too little history: projections are rough.
    pub low_data: bool,
}

/// The month at a glance: are you on course to break even, and how much is safe to spend.
pub fn pace(v: &Vault, today: NaiveDate, currency: Currency) -> Result<Pace> {
    use lt_money::spending::{daily_spend, merchant_name, recurring_income};
    let start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
    let end = lt_money::month_end(start);
    let days_in_month = end.day();
    let day = today.day();
    let days_left = (days_in_month - day) as i64;

    let flow = lt_money::cash_flow(v, start, today, currency)?;
    let (income_so_far, spent_so_far) = (flow.income.minor, flow.expenses.minor);

    // Known bills still to come this month: obligations + detected repeating charges.
    let mut bills_left = 0i64;
    let mut known: Vec<(NaiveDate, i64)> = vec![];
    if v.enabled(lt_household::KEY)? {
        for d in lt_household::upcoming_deadlines(v, today, days_left)? {
            if let Some(a) = d.amount.filter(|a| a.currency == currency) {
                // Still unpaid: due later this month, or already late (it's still coming out).
                if d.due_on <= end {
                    bills_left += a.minor;
                    known.push((d.due_on.max(today), a.minor));
                }
            }
        }
    }
    let recurring = lt_money::recurring_charges(v, 400, today)?;
    let sub_names: Vec<String> = recurring.iter().map(|r| merchant_name(&r.counterparty)).collect();
    for r in recurring.iter().filter(|r| r.latest.currency == currency) {
        let mut d = r.next_expected;
        while d <= end {
            // A charge that was expected already but hasn't shown up yet still counts.
            if !known.iter().any(|(kd, ka)| *ka == r.typical.minor && (*kd - d.max(today)).num_days().abs() <= 5) {
                bills_left += r.typical.minor;
            }
            d += Duration::days(r.cadence_days.max(1));
        }
    }

    // Income still expected this month.
    let mut income_expected = 0i64;
    for inc in recurring_income(v, today, currency)? {
        let mut d = inc.next_expected;
        while d <= end {
            if d > today {
                income_expected += inc.typical.minor;
            }
            d += Duration::days(inc.cadence_days.max(1));
        }
    }

    // Everyday spending rate: this month's spend minus repeating bills, per day so far.
    let days = daily_spend(v, start, today, currency)?;
    let recurring_in = |f: NaiveDate, t: NaiveDate| -> Result<i64> {
        let mut st = v.conn().prepare(
            "SELECT COALESCE(counterparty,''), -amount_minor FROM txn WHERE status!='void' AND transfer_group IS NULL AND amount_minor<0 AND currency=?3 AND posted_on BETWEEN ?1 AND ?2",
        )?;
        let rows: Vec<(String, i64)> = st.query_map(params![f.to_string(), t.to_string(), currency.code()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(rows.into_iter().filter(|(p, _)| sub_names.contains(&merchant_name(p))).map(|x| x.1).sum())
    };
    let recurring_spent = recurring_in(start, today)?;
    let everyday_so_far = (spent_so_far - recurring_spent).max(0);

    // Usual month: average of the last 3 full months.
    let mut usual: Vec<i64> = vec![];
    for i in 1..=3 {
        let s = start.checked_sub_months(chrono::Months::new(i)).unwrap_or(start);
        let f = lt_money::cash_flow(v, s, lt_money::month_end(s), currency)?;
        if f.expenses.minor > 0 {
            // Everyday part only: bills are already counted above.
            usual.push((f.expenses.minor - recurring_in(s, lt_money::month_end(s))?).max(0));
        }
    }
    let usual_avg = (!usual.is_empty()).then(|| usual.iter().sum::<i64>() / usual.len() as i64);
    // Early in the month one big shop skews the rate; lean on history until day 7.
    let this_rate = everyday_so_far / day.max(1) as i64;
    let daily_rate = match usual_avg {
        Some(u) if day < 7 => {
            let hist_rate = u / 30;
            (this_rate * day as i64 + hist_rate * (7 - day as i64)) / 7
        }
        _ => this_rate,
    };

    let projected_spend = spent_so_far + bills_left + daily_rate * days_left;
    let projected_income = income_so_far + income_expected;
    let projected_net = projected_income - projected_spend;
    let safe_per_day = if days_left > 0 { ((projected_income - spent_so_far - bills_left) / days_left).max(0) } else { 0 };
    let savings_rate_pct = if projected_income > 0 { projected_net * 100 / projected_income } else { 0 };
    let status = if projected_net < 0 {
        "over"
    } else if projected_income > 0 && projected_net * 10 >= projected_income {
        "on_track"
    } else {
        "tight"
    };

    let cash: i64 = lt_money::account_balances(v, today)?
        .into_iter()
        .filter(|b| b.kind.is_cash() && b.balance.currency == currency)
        .map(|b| b.balance.minor)
        .sum();
    let monthly_need = usual_avg.unwrap_or(projected_spend).max(1);
    let runway_months = (cash > 0).then(|| (cash as f64 / monthly_need as f64 * 10.0).round() / 10.0);

    // Chart: actual cumulative spend to today, then the projection to month end.
    let mut points = vec![];
    let mut cum = 0i64;
    let spend_by_day: HashMap<u32, i64> = days.iter().map(|(d, a)| (d.day(), *a)).collect();
    let mut income_cum = 0i64;
    let mut income_by_day: HashMap<u32, i64> = HashMap::new();
    {
        let mut st = v.conn().prepare(
            "SELECT t.posted_on, SUM(t.amount_minor) FROM txn t JOIN account a ON a.id=t.account_id
             WHERE t.status!='void' AND t.transfer_group IS NULL AND t.refund_of IS NULL AND t.amount_minor>0 AND t.currency=?3
               AND a.kind NOT IN ('investment','tfsa','rrsp','fhsa') AND t.posted_on BETWEEN ?1 AND ?2 GROUP BY t.posted_on",
        )?;
        for r in st.query_map(params![start.to_string(), today.to_string(), currency.code()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
            let (d, a) = r?;
            *income_by_day.entry(parse_date(&d).day()).or_default() += a;
        }
        for inc in recurring_income(v, today, currency)? {
            let mut d = inc.next_expected;
            while d <= end {
                if d > today {
                    *income_by_day.entry(d.day()).or_default() += inc.typical.minor;
                }
                d += Duration::days(inc.cadence_days.max(1));
            }
        }
    }
    let per_day_after = if days_left > 0 { (bills_left + daily_rate * days_left) / days_left } else { 0 };
    let mut runs_out_day = None;
    for dnum in 1..=days_in_month {
        income_cum += income_by_day.get(&dnum).copied().unwrap_or(0);
        if dnum <= day {
            cum += spend_by_day.get(&dnum).copied().unwrap_or(0);
            points.push(PacePoint { day: dnum, spent: Some(cum), projected: if dnum == day { Some(cum) } else { None }, income: income_cum });
        } else {
            cum += per_day_after;
            if runs_out_day.is_none() && cash - (cum - spent_so_far) + (income_cum - income_so_far) < 0 {
                runs_out_day = Some(dnum);
            }
            points.push(PacePoint { day: dnum, spent: None, projected: Some(cum), income: income_cum });
        }
    }

    let months_of_data: i64 = v.conn().query_row(
        "SELECT COUNT(DISTINCT substr(posted_on,1,7)) FROM txn WHERE status!='void'",
        [],
        |r| r.get(0),
    )?;

    let m = |x: i64| Money::from_minor(x, currency);
    Ok(Pace {
        month: format!("{:04}-{:02}", start.year(), start.month()),
        day,
        days_in_month,
        income_so_far: m(income_so_far),
        spent_so_far: m(spent_so_far),
        income_expected: m(income_expected),
        bills_left: m(bills_left),
        daily_rate: m(daily_rate),
        projected_income: m(projected_income),
        projected_spend: m(projected_spend),
        projected_net: m(projected_net),
        break_even: projected_net >= 0,
        status,
        safe_per_day: m(safe_per_day),
        savings_rate_pct,
        vs_usual_pct: usual_avg.filter(|u| *u > 0).map(|u| projected_spend * 100 / u),
        usual_spend: usual_avg.map(m),
        runway_months,
        runs_out_day,
        points,
        low_data: months_of_data < 2,
    })
}
