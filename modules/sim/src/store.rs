//! Shared assumptions, stored and synced like everything else.

use chrono::NaiveDate;
use lt_core::{Command, CoreError, Feature, Outcome, Result, Vault};
use rusqlite::{params, Transaction};
use serde::{Deserialize, Serialize};

pub const KEY: &str = "plan";

/// key, label, unit, default (None = must be entered), where to check it, days before it's "old".
pub const CATALOG: &[(&str, &str, &str, Option<&str>, &str, i64)] = &[
    ("inflation", "Inflation", "%/yr", Some("2.0"), "Bank of Canada target is 2%; latest CPI at statcan.gc.ca", 365),
    ("return_low", "Return, bad case", "%/yr", Some("2.0"), "After fees", 730),
    ("return_mid", "Return, middle", "%/yr", Some("5.0"), "After fees; a balanced portfolio", 730),
    ("return_high", "Return, good case", "%/yr", Some("7.0"), "After fees", 730),
    ("mortgage_rate", "Mortgage rate", "%/yr", None, "Your mortgage statement or renewal letter", 180),
    ("savings_rate", "Savings account rate", "%/yr", None, "Your bank's high-interest savings rate", 180),
    ("loc_rate", "Line of credit rate", "%/yr", None, "Your line of credit statement", 180),
    ("salary_growth", "Raises", "%/yr", Some("2.5"), "Your own guess", 730),
    ("birth_year", "Birth year", "", None, "", 100_000),
    ("retire_age", "Retire at", "age", Some("65"), "", 100_000),
    ("life_age", "Plan until", "age", Some("95"), "Planning long is safer", 100_000),
    ("retire_spend", "Spending in retirement", "$/mo today", None, "Leave empty to use what you spend now", 100_000),
    ("cpp_monthly", "CPP at 65", "$/mo", None, "My Service Canada Account → CPP statement", 365),
    ("oas_monthly", "OAS at 65", "$/mo", None, "canada.ca → OAS payment amounts", 180),
    ("rrsp_tax_pct", "Tax on RRSP withdrawals", "%", Some("20.0"), "Your guess of your tax rate in retirement; RRSP money is taxed when taken out", 100_000),
    ("withdraw_rate", "Safe withdrawal", "%/yr", Some("4.0"), "A common rule of thumb", 100_000),
    ("volatility", "Market ups and downs", "%/yr", Some("12.0"), "How much yearly returns swing; ~12% for a balanced mix", 100_000),
    ("ref_bdt", "Taka per dollar (mid-market)", "BDT", None, "xe.com or Google 'CAD to BDT' on the day", 30),
    ("ref_inr", "Rupees per dollar (mid-market)", "INR", None, "xe.com or Google 'CAD to INR' on the day", 30),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum PlanCmd {
    SetAssumption { key: String, value: String, checked_on: Option<NaiveDate> },
    SaveScenario { id: lt_core::Id, name: String, events: Vec<crate::retire::Event> },
    DeleteScenario { id: lt_core::Id },
}

impl PlanCmd {
    pub fn into_command(self) -> Command {
        Command::new(KEY, &self).expect("serializable")
    }
}

pub struct PlanFeature;

impl Feature for PlanFeature {
    fn key(&self) -> &'static str {
        KEY
    }
    fn label(&self) -> &'static str {
        "Plan"
    }
    fn icon(&self) -> &'static str {
        "calculator"
    }
    fn migrations(&self) -> &'static [(u32, &'static str)] {
        &[(1, include_str!("../schema/001.sql")), (2, include_str!("../schema/002.sql"))]
    }
    fn validate(&self, cmd: &Command) -> Result<()> {
        let (key, value) = match cmd.parse::<PlanCmd>()? {
            PlanCmd::SetAssumption { key, value, .. } => (key, value),
            PlanCmd::SaveScenario { name, events, .. } => {
                if name.trim().is_empty() || events.len() > 40 || events.iter().any(|e| e.label.len() > 60 || e.at_age > 110) {
                    return Err(CoreError::Invalid("scenario needs a name and up to 40 events".into()));
                }
                return Ok(());
            }
            PlanCmd::DeleteScenario { .. } => return Ok(()),
        };
        if !CATALOG.iter().any(|c| c.0 == key) {
            return Err(CoreError::Invalid("unknown assumption".into()));
        }
        if !value.is_empty() && value.trim().parse::<f64>().map(|x| !x.is_finite() || !(-100.0..=1_000_000.0).contains(&x)).unwrap_or(true) {
            return Err(CoreError::Invalid("needs a number".into()));
        }
        Ok(())
    }
    fn apply(&self, tx: &Transaction, cmd: &Command) -> Result<Outcome> {
        let (key, value, checked_on) = match cmd.parse::<PlanCmd>()? {
            PlanCmd::SetAssumption { key, value, checked_on } => (key, value, checked_on),
            PlanCmd::SaveScenario { id, name, events } => {
                tx.execute(
                    "INSERT INTO scenario(id,name,events_json,updated_at) VALUES(?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET name=excluded.name,events_json=excluded.events_json,updated_at=excluded.updated_at",
                    params![id, name.trim(), serde_json::to_string(&events)?, chrono::Utc::now().to_rfc3339()],
                )?;
                return Ok(Outcome::default());
            }
            PlanCmd::DeleteScenario { id } => {
                tx.execute("DELETE FROM scenario WHERE id=?1", params![id])?;
                return Ok(Outcome::default());
            }
        };
        if value.is_empty() {
            tx.execute("DELETE FROM assumption WHERE key=?1", params![key])?;
        } else {
            tx.execute(
                "INSERT INTO assumption(key,value,checked_on) VALUES(?1,?2,?3) ON CONFLICT(key) DO UPDATE SET value=excluded.value,checked_on=excluded.checked_on",
                params![key, value.trim(), checked_on.map(|d| d.to_string())],
            )?;
        }
        Ok(Outcome::default())
    }
}

#[derive(Debug, Serialize, Clone)]
pub struct Item {
    pub key: String,
    pub label: String,
    pub unit: String,
    pub value: Option<f64>,
    pub is_default: bool,
    pub checked_on: Option<String>,
    /// Never checked, or checked longer ago than this kind of number lasts.
    pub stale: bool,
    pub hint: String,
}

pub fn list(v: &Vault, today: NaiveDate) -> Result<Vec<Item>> {
    let mut out = vec![];
    for (key, label, unit, default, hint, days) in CATALOG {
        let row: Option<(String, Option<String>)> = if v.enabled(KEY)? {
            v.conn().query_row("SELECT value,checked_on FROM assumption WHERE key=?1", [key], |r| Ok((r.get(0)?, r.get(1)?))).ok()
        } else {
            None
        };
        let (value, is_default, checked) = match &row {
            Some((v, c)) => (v.parse::<f64>().ok(), false, c.clone()),
            None => (default.and_then(|d| d.parse().ok()), true, None),
        };
        let stale = *days < 100_000
            && match checked.as_deref().and_then(|c| NaiveDate::parse_from_str(c, "%Y-%m-%d").ok()) {
                Some(d) => (today - d).num_days() > *days,
                None => true,
            };
        out.push(Item { key: key.to_string(), label: label.to_string(), unit: unit.to_string(), value, is_default, checked_on: checked, stale, hint: hint.to_string() });
    }
    Ok(out)
}

/// A value as a fraction for percents (5.0 -> 0.05), as-is otherwise.
pub fn get(items: &[Item], key: &str) -> Option<f64> {
    let i = items.iter().find(|i| i.key == key)?;
    let x = i.value?;
    Some(if i.unit.starts_with('%') { x / 100.0 } else { x })
}

/// The simulator's assumptions from what the person entered.
pub fn assumptions(items: &[Item]) -> crate::Assumptions {
    let d = crate::Assumptions::default();
    crate::Assumptions {
        inflation: get(items, "inflation").unwrap_or(d.inflation),
        returns: [get(items, "return_low").unwrap_or(d.returns[0]), get(items, "return_mid").unwrap_or(d.returns[1]), get(items, "return_high").unwrap_or(d.returns[2])],
    }
}


#[derive(Debug, Serialize)]
pub struct Scenario {
    pub id: String,
    pub name: String,
    pub events: Vec<crate::retire::Event>,
}

pub fn scenarios(v: &Vault) -> Result<Vec<Scenario>> {
    if !v.enabled(KEY)? {
        return Ok(vec![]);
    }
    let mut st = v.conn().prepare("SELECT id,name,events_json FROM scenario ORDER BY updated_at DESC")?;
    let rows = st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?
        .filter_map(|x| x.ok())
        .map(|(id, name, j)| Scenario { id, name, events: serde_json::from_str(&j).unwrap_or_default() })
        .collect();
    Ok(rows)
}
