//! Spending analysis built from bank and card data: who you pay, how often,
//! subscriptions, month-by-month and day-of-week patterns. Read-only.
//! "Spending" everywhere = money out, minus refunds, never counting transfers.

use chrono::{Datelike, Duration, NaiveDate};
use lt_core::{parse_date, Currency, Money, Result, Vault};
use rusqlite::params;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

use crate::calc::{month_end, normalize_payee, recurring_charges};

const SPEND_FILTER: &str = "t.status!='void' AND t.transfer_group IS NULL AND a.kind NOT IN ('investment','tfsa','rrsp','fhsa') AND (t.category_id IS NULL OR t.category_id NOT IN (SELECT id FROM category WHERE kind='transfer'))";

fn month_start(d: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d)
}

fn months_back(d: NaiveDate, n: u32) -> NaiveDate {
    month_start(d).checked_sub_months(chrono::Months::new(n)).unwrap_or(d)
}

/// Raw spend rows: (date, payee, signed spend in minor units (refunds negative), category name,
/// first row of its bank line). A split line gives one row per part; only its first counts as a visit.
fn spend_rows(v: &Vault, from: NaiveDate, to: NaiveDate, cur: Currency) -> Result<Vec<(NaiveDate, String, i64, Option<String>, bool)>> {
    let mut st = v.conn().prepare(&format!(
        "SELECT t.posted_on, COALESCE(pp.name, t.counterparty, t.memo, 'Unknown'), -t.amount_minor, c.name, t.part <= 1
         FROM txn_line t JOIN account a ON a.id=t.account_id LEFT JOIN category c ON c.id=t.category_id LEFT JOIN txn_party pp ON pp.txn_id=t.id
         WHERE {SPEND_FILTER} AND t.currency=?3 AND t.posted_on BETWEEN ?1 AND ?2
           AND (t.amount_minor<0 OR t.refund_of IS NOT NULL)"
    ))?;
    let rows = st.query_map(params![from.to_string(), to.to_string(), cur.code()], |r| {
        Ok((parse_date(&r.get::<_, String>(0)?), r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, bool>(4)?))
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Display name for a statement line (built-in table; see `display_name` for your aliases).
pub fn merchant_name(raw: &str) -> String {
    crate::merchants::clean_name(raw)
}

/// Your alias first, then the built-in table.
pub fn display_name(aliases: &[(String, String)], raw: &str) -> String {
    let up = raw.to_uppercase();
    aliases
        .iter()
        .filter(|(p, _)| up.contains(p.as_str()))
        .max_by_key(|(p, _)| p.len())
        .map(|(_, n)| n.clone())
        .unwrap_or_else(|| merchant_name(raw))
}

pub fn aliases(v: &Vault) -> Result<Vec<(String, String)>> {
    let mut st = v.conn().prepare("SELECT pattern, name FROM merchant_alias")?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

#[derive(Debug, Serialize)]
pub struct MonthTotal {
    pub month: String,
    pub income: Money,
    pub spend: Money,
    pub net: Money,
}

/// Income and spending for each of the last `months` months (oldest first), current month included.
pub fn monthly_totals(v: &Vault, months: u32, today: NaiveDate, cur: Currency) -> Result<Vec<MonthTotal>> {
    let mut out = vec![];
    for i in (0..months).rev() {
        let s = months_back(today, i);
        let f = crate::calc::cash_flow(v, s, month_end(s), cur)?;
        out.push(MonthTotal { month: format!("{:04}-{:02}", s.year(), s.month()), income: f.income, spend: f.expenses, net: f.net });
    }
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct Merchant {
    pub name: String,
    pub total: Money,
    pub count: usize,
    pub average: Money,
    pub last_date: NaiveDate,
    pub category: Option<String>,
    /// Share of all spending in the period, in basis points (1234 = 12.34%).
    pub share_bp: i64,
    /// Spend per month for the last 6 months (oldest first), for a mini chart.
    pub months: Vec<i64>,
    pub subscription: bool,
    /// Text to match on statement lines if you rename this merchant.
    pub pattern: String,
}

/// A short, stable piece of the statement text: "SQ *BLUE BOTTLE #12 OTTAWA" -> "BLUE BOTTLE".
pub fn match_pattern(raw: &str) -> String {
    crate::merchants::strip_processor(raw)
        .split(|c: char| c.is_whitespace() || c == '#' || c == '*')
        .filter(|w| !w.is_empty() && !w.chars().any(|c| c.is_ascii_digit()))
        .take(2)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Who gets your money, biggest first.
pub fn merchants(v: &Vault, from: NaiveDate, to: NaiveDate, cur: Currency, limit: usize) -> Result<Vec<Merchant>> {
    let rows = spend_rows(v, from, to, cur)?;
    let total: i64 = rows.iter().map(|r| r.2).sum::<i64>().max(1);
    let al = aliases(v)?;
    let subs: Vec<String> = recurring_charges(v, 400, to)?.into_iter().map(|r| display_name(&al, &r.counterparty)).collect();
    let six = months_back(to, 5);
    let hist = spend_rows(v, six, month_end(month_start(to)), cur)?;
    // Each shop's last six months, by name: every row's name worked out once (it was once per shop per row).
    let mut by_month: HashMap<String, Vec<i64>> = HashMap::new();
    for (d, p, amt, _, _) in &hist {
        let idx = (d.year() * 12 + d.month() as i32) - (six.year() * 12 + six.month() as i32);
        if (0..6).contains(&idx) {
            by_month.entry(display_name(&al, p)).or_insert_with(|| vec![0i64; 6])[idx as usize] += amt;
        }
    }
    let mut g: HashMap<String, (i64, usize, NaiveDate, HashMap<String, usize>)> = HashMap::new();
    let mut sample: HashMap<String, String> = HashMap::new();
    for (d, p, amt, cat, first) in &rows {
        let name = display_name(&al, p);
        sample.entry(name.clone()).or_insert_with(|| match_pattern(p));
        let e = g.entry(name).or_insert((0, 0, *d, HashMap::new()));
        e.0 += amt;
        // Payments only: money back from the shop (a linked refund) lowers the total but isn't a payment.
        e.1 += usize::from(*first && *amt > 0);
        e.2 = e.2.max(*d);
        if let Some(c) = cat {
            *e.3.entry(c.clone()).or_default() += 1;
        }
    }
    let mut out: Vec<Merchant> = g
        .into_iter()
        .filter(|(_, e)| e.0 > 0)
        .map(|(name, (sum, count, last, cats))| {
            let months = by_month.get(&name).cloned().unwrap_or_else(|| vec![0i64; 6]);
            Merchant {
                pattern: sample.get(&name).cloned().unwrap_or_default(),
                subscription: subs.contains(&name),
                category: cats.into_iter().max_by_key(|c| c.1).map(|c| c.0),
                name,
                total: Money::from_minor(sum, cur),
                count,
                average: Money::from_minor(sum / count.max(1) as i64, cur),
                last_date: last,
                share_bp: sum * 10_000 / total,
                months,
            }
        })
        .collect();
    out.sort_by(|a, b| b.total.minor.cmp(&a.total.minor));
    out.truncate(limit);
    Ok(out)
}

#[derive(Debug, Serialize)]
pub struct Subscription {
    pub name: String,
    pub amount: Money,
    pub cadence_days: i64,
    pub monthly: Money,
    pub yearly: Money,
    pub next_expected: NaiveDate,
    /// Latest charge vs the one before, minor units. Positive = price went up.
    pub change_minor: i64,
    pub since_months: i64,
}

#[derive(Debug, Serialize)]
pub struct Subscriptions {
    pub items: Vec<Subscription>,
    pub monthly_total: Money,
    pub yearly_total: Money,
    pub went_up: usize,
}

/// Every repeating charge, normalized to a monthly and yearly cost.
pub fn subscriptions(v: &Vault, today: NaiveDate, cur: Currency) -> Result<Subscriptions> {
    let al = aliases(v)?;
    let mut items: Vec<Subscription> = recurring_charges(v, 400, today)?
        .into_iter()
        .filter(|r| r.latest.currency == cur)
        .map(|r| {
            let per_month = r.typical.minor * 3044 / (r.cadence_days.max(1) * 100); // 30.44 days a month
            Subscription {
                name: display_name(&al, &r.counterparty),
                amount: r.latest,
                cadence_days: r.cadence_days,
                monthly: Money::from_minor(per_month, cur),
                yearly: Money::from_minor(per_month * 12, cur),
                next_expected: r.next_expected,
                change_minor: r.change_minor,
                since_months: (r.occurrences as i64 * r.cadence_days) / 30,
            }
        })
        .collect();
    items.sort_by(|a, b| b.monthly.minor.cmp(&a.monthly.minor));
    let m: i64 = items.iter().map(|s| s.monthly.minor).sum();
    Ok(Subscriptions {
        went_up: items.iter().filter(|s| s.change_minor > 0).count(),
        monthly_total: Money::from_minor(m, cur),
        yearly_total: Money::from_minor(m * 12, cur),
        items,
    })
}

/// Average spend per weekday (Mon..Sun) over the period.
pub fn weekday_spend(v: &Vault, from: NaiveDate, to: NaiveDate, cur: Currency) -> Result<[i64; 7]> {
    let mut sums = [0i64; 7];
    for (d, _, amt, _, _) in spend_rows(v, from, to, cur)? {
        sums[d.weekday().num_days_from_monday() as usize] += amt;
    }
    let weeks = ((to - from).num_days() / 7).max(1);
    Ok(sums.map(|s| s / weeks))
}

/// Spend per day in a range (for the month burn chart). Days with nothing are 0.
pub fn daily_spend(v: &Vault, from: NaiveDate, to: NaiveDate, cur: Currency) -> Result<Vec<(NaiveDate, i64)>> {
    let mut by: BTreeMap<NaiveDate, i64> = BTreeMap::new();
    let mut d = from;
    while d <= to {
        by.insert(d, 0);
        d += Duration::days(1);
    }
    for (day, _, amt, _, _) in spend_rows(v, from, to, cur)? {
        *by.entry(day).or_default() += amt;
    }
    Ok(by.into_iter().collect())
}

#[derive(Debug, Serialize, Clone)]
pub struct RecurringIncome {
    pub payee: String,
    pub typical: Money,
    pub cadence_days: i64,
    pub next_expected: NaiveDate,
    pub occurrences: usize,
}

/// Paycheques and other steady money in: 2+ similar deposits from one payer at a steady gap.
pub fn recurring_income(v: &Vault, today: NaiveDate, cur: Currency) -> Result<Vec<RecurringIncome>> {
    let mut st = v.conn().prepare(&format!(
        "SELECT COALESCE(t.counterparty, t.memo, ''), t.posted_on, t.amount_minor FROM txn t JOIN account a ON a.id=t.account_id
         WHERE {SPEND_FILTER} AND t.amount_minor>0 AND t.refund_of IS NULL AND t.currency=?2 AND t.posted_on>=?1 ORDER BY t.posted_on"
    ))?;
    let rows: Vec<(String, String, i64)> = st
        .query_map(params![(today - Duration::days(120)).to_string(), cur.code()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let mut g: HashMap<String, Vec<(NaiveDate, i64)>> = HashMap::new();
    for (p, d, a) in rows {
        g.entry(normalize_payee(&p)).or_default().push((parse_date(&d), a));
    }
    let mut out = vec![];
    for (payee, list) in g {
        if list.len() < 2 {
            continue;
        }
        let gaps: Vec<i64> = list.windows(2).map(|w| (w[1].0 - w[0].0).num_days()).collect();
        let mut s = gaps.clone();
        s.sort();
        let gap = s[s.len() / 2];
        if !(6..=35).contains(&gap) {
            continue;
        }
        let mut amts: Vec<i64> = list.iter().map(|x| x.1).collect();
        amts.sort();
        let typical = amts[amts.len() / 2];
        // Steady amounts only (within 25% of typical): one-off deposits aren't income you can plan on.
        if amts.iter().filter(|a| (**a - typical).abs() * 4 <= typical).count() * 2 < amts.len() {
            continue;
        }
        let last = list.last().map(|x| x.0).unwrap_or(today);
        out.push(RecurringIncome { payee: merchant_name(&payee), typical: Money::from_minor(typical, cur), cadence_days: gap, next_expected: crate::calc::repeat_on(last, gap, 1), occurrences: list.len() });
    }
    out.sort_by(|a, b| b.typical.minor.cmp(&a.typical.minor));
    Ok(out)
}


#[derive(Debug, Serialize)]
pub struct PersonSpend {
    /// me, partner, shared, or "unset"
    pub owner: String,
    pub total: Money,
    pub top: Vec<(String, i64)>,
}

/// Spending split by whose account it came from (yours / theirs / shared).
pub fn by_owner(v: &Vault, from: NaiveDate, to: NaiveDate, cur: Currency) -> Result<Vec<PersonSpend>> {
    let mut st = v.conn().prepare(&format!(
        "SELECT COALESCE(a.owner,'unset'), COALESCE(c.name,'Uncategorized'), SUM(-t.amount_minor)
         FROM txn_line t JOIN account a ON a.id=t.account_id LEFT JOIN category c ON c.id=t.category_id
         WHERE {SPEND_FILTER} AND t.currency=?3 AND t.posted_on BETWEEN ?1 AND ?2 AND t.amount_minor<0
         GROUP BY 1,2 ORDER BY 3 DESC"
    ))?;
    let rows: Vec<(String, String, i64)> = st.query_map(params![from.to_string(), to.to_string(), cur.code()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
    let mut out: Vec<PersonSpend> = vec![];
    for (owner, cat, amt) in rows {
        match out.iter_mut().find(|p| p.owner == owner) {
            Some(p) => {
                p.total = Money::from_minor(p.total.minor + amt, cur);
                if p.top.len() < 4 {
                    p.top.push((cat, amt));
                }
            }
            None => out.push(PersonSpend { owner, total: Money::from_minor(amt, cur), top: vec![(cat, amt)] }),
        }
    }
    out.sort_by(|a, b| b.total.minor.cmp(&a.total.minor));
    Ok(out)
}
