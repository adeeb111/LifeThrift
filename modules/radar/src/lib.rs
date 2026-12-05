//! Radar: one declarative rule engine for bills, budgets, deadlines, stock watchers and cash.
//! Rules are data, never code. They only create alerts; they can't move money.

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use lt_core::{Command, CoreError, Currency, Feature, Id, Money, Outcome, Result, Vault};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

pub const KEY: &str = "radar";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum RuleSpec {
    /// A recurring bill went up by more than `pct` vs the previous charge.
    BillIncrease { pct: u32 },
    /// Spending in a category this month vs last month.
    CategorySpend { category_id: String, pct: u32 },
    /// Any obligation (renewal, warranty, bill) due within `days`.
    DueSoon { days: i64 },
    /// Projected cash dips under a floor within `days`.
    CashFloor { floor_minor: i64, currency: String, days: i64 },
    /// Watcher: price at/above or at/below a level (minor units).
    PriceCross { security_id: String, above: Option<i64>, below: Option<i64> },
    /// Watcher: moved more than `pct` today. No security = every watched symbol.
    DayMove { security_id: Option<String>, pct: u32 },
    /// Watcher: within `pct` of its 52-week high or low.
    Near52Week { pct: u32 },
    /// Watcher: earnings, dividend or split within `days`.
    EventSoon { days: i64 },
    /// A price is older than `days`.
    StaleQuotes { days: i64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    #[serde(flatten)]
    pub spec: RuleSpec,
    /// Don't fire the same rule again within this many days.
    #[serde(default = "default_cooldown")]
    pub cooldown_days: i64,
    /// Local hours with no notifications (start, end), e.g. (22, 7).
    #[serde(default)]
    pub quiet_hours: Option<(u32, u32)>,
}

fn default_cooldown() -> i64 {
    1
}

impl Rule {
    pub fn parse(json: &str) -> Result<Rule> {
        let r: Rule = serde_json::from_str(json).map_err(|e| CoreError::Invalid(format!("rule: {e}")))?;
        let days_ok = |d: i64| (0..=366).contains(&d);
        let ok = match &r.spec {
            RuleSpec::BillIncrease { pct } | RuleSpec::CategorySpend { pct, .. } | RuleSpec::DayMove { pct, .. } | RuleSpec::Near52Week { pct } => *pct <= 1000,
            RuleSpec::DueSoon { days } | RuleSpec::CashFloor { days, .. } | RuleSpec::StaleQuotes { days } | RuleSpec::EventSoon { days } => days_ok(*days),
            RuleSpec::PriceCross { above, below, .. } => above.is_some() || below.is_some(),
        };
        if !ok || !(0..=365).contains(&r.cooldown_days) {
            return Err(CoreError::Invalid("rule values out of range".into()));
        }
        Ok(r)
    }
}

/// Created on a fresh vault; every one can be switched off.
pub fn starter_rules() -> Vec<(&'static str, &'static str)> {
    vec![
        ("Bill went up", r#"{"source":"bill_increase","pct":5,"cooldown_days":7}"#),
        ("Due in 14 days", r#"{"source":"due_soon","days":14,"cooldown_days":1}"#),
        ("Big move on a watched stock", r#"{"source":"day_move","pct":5,"cooldown_days":1}"#),
        ("Earnings or dividend this week", r#"{"source":"event_soon","days":7,"cooldown_days":1}"#),
        ("Old prices", r#"{"source":"stale_quotes","days":3,"cooldown_days":3}"#),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum RadarCmd {
    SaveRule { id: Id, name: String, spec_json: String },
    SetRuleEnabled { id: Id, enabled: bool },
    DeleteRule { id: Id },
}

impl RadarCmd {
    pub fn into_command(self) -> Command {
        Command::new(KEY, &self).expect("serializable")
    }
}

pub struct RadarFeature;

impl Feature for RadarFeature {
    fn key(&self) -> &'static str {
        KEY
    }
    fn label(&self) -> &'static str {
        "Radar"
    }
    fn icon(&self) -> &'static str {
        "radar"
    }
    fn migrations(&self) -> &'static [(u32, &'static str)] {
        &[(1, include_str!("../schema/001.sql"))]
    }
    fn validate(&self, cmd: &Command) -> Result<()> {
        if let RadarCmd::SaveRule { spec_json, name, .. } = cmd.parse::<RadarCmd>()? {
            if name.trim().is_empty() {
                return Err(CoreError::Invalid("rule needs a name".into()));
            }
            Rule::parse(&spec_json)?;
        }
        Ok(())
    }
    fn apply(&self, tx: &Transaction, cmd: &Command) -> Result<Outcome> {
        match cmd.parse::<RadarCmd>()? {
            RadarCmd::SaveRule { id, name, spec_json } => {
                tx.execute(
                    "INSERT INTO rule(id,name,spec_json) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET name=excluded.name, spec_json=excluded.spec_json",
                    params![id, name, spec_json],
                )?;
            }
            RadarCmd::SetRuleEnabled { id, enabled } => {
                tx.execute("UPDATE rule SET enabled=?2 WHERE id=?1", params![id, enabled])?;
            }
            RadarCmd::DeleteRule { id } => {
                tx.execute("DELETE FROM alert WHERE rule_id=?1", params![id])?;
                tx.execute("DELETE FROM rule WHERE id=?1", params![id])?;
            }
        }
        Ok(Outcome::default())
    }
}

#[derive(Debug, Serialize, Clone)]
pub struct Alert {
    pub id: String,
    pub rule: String,
    pub title: String,
    pub detail: Option<String>,
    pub created_at: String,
    pub seen: bool,
    /// False during the rule's quiet hours: shown in the app, but no OS notification.
    pub notify: bool,
}

type Hit = (String, String, Option<String>);

fn pct_text(bp: i64) -> String {
    format!("{}{}.{:02}%", if bp < 0 { "-" } else { "+" }, bp.abs() / 100, bp.abs() % 100)
}

fn eval(v: &Vault, spec: &RuleSpec, today: NaiveDate, now: DateTime<Utc>) -> Result<Vec<Hit>> {
    let mut out: Vec<Hit> = vec![];
    match spec {
        RuleSpec::BillIncrease { pct } if v.enabled(lt_money::KEY)? => {
            for r in lt_money::recurring_charges(v, 400, today)? {
                let prev = r.latest.minor - r.change_minor;
                if prev > 0 && r.change_minor * 100 > prev * *pct as i64 {
                    out.push((
                        format!("{}:{}", r.counterparty, r.latest.minor),
                        format!("{} up {}", r.counterparty, Money::from_minor(r.change_minor, r.latest.currency)),
                        Some(format!("now {}", r.latest)),
                    ));
                }
            }
        }
        RuleSpec::CategorySpend { category_id, pct } if v.enabled(lt_money::KEY)? => {
            let start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);
            let prev_end = start - Duration::days(1);
            let prev_start = NaiveDate::from_ymd_opt(prev_end.year(), prev_end.month(), 1).unwrap_or(prev_end);
            let sum = |f: NaiveDate, t: NaiveDate| -> Result<i64> {
                Ok(v.conn().query_row(
                    "SELECT COALESCE(SUM(-amount_minor),0) FROM txn_line WHERE category_id=?1 AND status!='void' AND transfer_group IS NULL AND posted_on BETWEEN ?2 AND ?3",
                    params![category_id, f.to_string(), t.to_string()],
                    |r| r.get(0),
                )?)
            };
            let (now_s, before) = (sum(start, today)?, sum(prev_start, prev_end)?);
            if before > 0 && (now_s - before) * 100 > before * *pct as i64 {
                let name: String = v.conn().query_row("SELECT name FROM category WHERE id=?1", params![category_id], |r| r.get(0)).unwrap_or_default();
                out.push((start.to_string(), format!("{name} spending up vs last month"), None));
            }
        }
        RuleSpec::DueSoon { days } if v.enabled(lt_household::KEY)? => {
            for d in lt_household::upcoming_deadlines(v, today, *days)? {
                let when = match d.days_left {
                    x if x < 0 => format!("overdue {} days", -x),
                    0 => "today".into(),
                    1 => "tomorrow".into(),
                    x => format!("in {x} days"),
                };
                out.push((format!("{}:{}", d.id, d.due_on), format!("{} {when}", d.title), d.amount.map(|a| a.to_string())));
            }
        }
        RuleSpec::CashFloor { floor_minor, currency, days } => {
            let cur = Currency::new(currency)?;
            if let Some((d, m)) = lt_insights::cash_forecast(v, today, *days, cur)?.into_iter().find(|(_, m)| m.minor < *floor_minor) {
                out.push((d.to_string(), format!("Cash may dip under your floor on {d}"), Some(format!("projected {m}"))));
            }
        }
        RuleSpec::PriceCross { security_id, above, below } if v.enabled(lt_invest::KEY)? => {
            let q: Option<(i64, String)> = v
                .conn()
                .query_row(
                    "SELECT q.price_minor, s.symbol FROM quote q JOIN security s ON s.id=q.security_id WHERE q.security_id=?1 ORDER BY q.quoted_at DESC LIMIT 1",
                    params![security_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((p, sym)) = q {
                if let Some(a) = above.filter(|a| p >= *a) {
                    out.push((format!("above:{a}"), format!("{sym} reached your level"), None));
                }
                if let Some(b) = below.filter(|b| p <= *b) {
                    out.push((format!("below:{b}"), format!("{sym} fell to your level"), None));
                }
            }
        }
        RuleSpec::DayMove { security_id, pct } if v.enabled(lt_invest::KEY)? => {
            let ids: Vec<String> = match security_id {
                Some(s) => vec![s.clone()],
                None => lt_invest::watchlist(v, now)?.into_iter().map(|w| w.security_id).collect(),
            };
            for sid in ids {
                if let Some((sym, bp, _)) = lt_invest::latest_move(v, &sid)? {
                    if bp.abs() >= *pct as i64 * 100 {
                        out.push((format!("{sym}:{today}"), format!("{sym} {} today", pct_text(bp)), None));
                    }
                }
            }
        }
        RuleSpec::Near52Week { pct } if v.enabled(lt_invest::KEY)? => {
            for w in lt_invest::watchlist(v, now)? {
                if let (Some(p), Some(lo), Some(hi)) = (w.price, w.year_low, w.year_high) {
                    let near = |x: i64| (p.minor - x).abs() * 100 <= x.max(1) * *pct as i64;
                    if near(hi.minor) {
                        out.push((format!("{}:hi:{today}", w.symbol), format!("{} near its 52-week high", w.symbol), None));
                    } else if near(lo.minor) {
                        out.push((format!("{}:lo:{today}", w.symbol), format!("{} near its 52-week low", w.symbol), None));
                    }
                }
            }
        }
        RuleSpec::EventSoon { days } if v.enabled(lt_invest::KEY)? => {
            let mut st = v.conn().prepare(
                "SELECT s.symbol, e.kind, e.on_date FROM security_event e JOIN security s ON s.id=e.security_id
                 WHERE e.on_date BETWEEN ?1 AND ?2
                   AND (e.security_id IN (SELECT security_id FROM watch_item) OR e.security_id IN (SELECT security_id FROM trade))",
            )?;
            let rows: Vec<(String, String, String)> = st
                .query_map(params![today.to_string(), (today + Duration::days(*days)).to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .collect::<std::result::Result<_, _>>()?;
            for (sym, kind, d) in rows {
                out.push((format!("{sym}:{kind}:{d}"), format!("{sym} {kind} on {d}"), None));
            }
        }
        RuleSpec::StaleQuotes { days } if v.enabled(lt_invest::KEY)? => {
            let n: i64 = v.conn().query_row(
                "SELECT COUNT(*) FROM (SELECT security_id, MAX(quoted_at) q FROM quote GROUP BY security_id) WHERE substr(q,1,10) < ?1",
                params![(today - Duration::days(*days)).to_string()],
                |r| r.get(0),
            )?;
            if n > 0 {
                out.push((today.to_string(), format!("{n} price(s) out of date"), None));
            }
        }
        _ => {} // source feature switched off: rule stays quiet
    }
    Ok(out)
}

/// Run every enabled rule. Alerts are a device-local cache (recomputable, never synced).
/// Returns only new alerts. A broken rule never stops the others.
/// `today` is the person's local date (a UTC date is a day off every evening in Ottawa).
pub fn run(v: &mut Vault, now: DateTime<Utc>, today: chrono::NaiveDate, local_hour: u32) -> Result<Vec<Alert>> {
    if !v.enabled(KEY)? {
        return Ok(vec![]);
    }
    let rules: Vec<(String, String, String, Option<String>)> = {
        let mut st = v.conn().prepare("SELECT id,name,spec_json,last_fired FROM rule WHERE enabled=1")?;
        let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
        r
    };
    let mut fresh = vec![];
    for (rid, name, spec, last) in rules {
        let Ok(rule) = Rule::parse(&spec) else { continue };
        if let Some(l) = last.map(|s| lt_core::parse_date(&s)) {
            if (today - l).num_days() < rule.cooldown_days {
                continue;
            }
        }
        let hits = eval(v, &rule.spec, today, now).unwrap_or_default();
        let quiet = rule.quiet_hours.is_some_and(|(a, b)| if a <= b { local_hour >= a && local_hour < b } else { local_hour >= a || local_hour < b });
        let created = now.to_rfc3339();
        let new: Vec<Alert> = v.with_local_tx(|tx| {
            let mut added = vec![];
            for (key, title, detail) in hits {
                let id = lt_core::new_id();
                let n = tx.execute(
                    "INSERT OR IGNORE INTO alert(id,rule_id,dedupe_key,title,detail,created_at) VALUES(?1,?2,?3,?4,?5,?6)",
                    params![id, rid, format!("{rid}:{key}"), title, detail, created],
                )?;
                if n == 1 {
                    added.push(Alert { id, rule: name.clone(), title, detail, created_at: created.clone(), seen: false, notify: !quiet });
                }
            }
            tx.execute(
                "UPDATE rule SET last_run=?2, last_fired=CASE WHEN ?3 THEN ?2 ELSE last_fired END WHERE id=?1",
                params![rid, today.to_string(), !added.is_empty()],
            )?;
            Ok(added)
        })?;
        fresh.extend(new);
    }
    Ok(fresh)
}

pub fn alerts(v: &Vault, unseen_only: bool) -> Result<Vec<Alert>> {
    let mut st = v.conn().prepare(
        "SELECT a.id, COALESCE(r.name,''), a.title, a.detail, a.created_at, a.seen FROM alert a LEFT JOIN rule r ON r.id=a.rule_id
         WHERE (?1=0 OR a.seen=0) ORDER BY a.created_at DESC LIMIT 200",
    )?;
    let rows = st.query_map(params![unseen_only as i64], |r| {
        Ok(Alert { id: r.get(0)?, rule: r.get(1)?, title: r.get(2)?, detail: r.get(3)?, created_at: r.get(4)?, seen: r.get(5)?, notify: false })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

pub fn mark_seen(v: &mut Vault, ids: &[String]) -> Result<()> {
    v.with_local_tx(|tx| {
        for id in ids {
            tx.execute("UPDATE alert SET seen=1 WHERE id=?1", params![id])?;
        }
        Ok(())
    })
}

/// Fresh vault: add the starter rules once.
pub fn install_starter_rules(v: &mut Vault) -> Result<()> {
    if v.meta_get("radar_starters")?.is_some() {
        return Ok(());
    }
    for (name, spec) in starter_rules() {
        v.execute(RadarCmd::SaveRule { id: lt_core::new_id(), name: name.into(), spec_json: spec.into() }.into_command())?;
    }
    v.meta_set("radar_starters", "1")
}
