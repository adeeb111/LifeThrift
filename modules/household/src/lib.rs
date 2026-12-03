//! Household: things you own (car, home, appliances), what they're worth, and every
//! dated obligation tied to them (bills, renewals, warranties, return windows).

pub mod calc;
pub mod grocery;
pub mod items;

use chrono::NaiveDate;
use lt_core::{Command, CoreError, Currency, Feature, Id, Money, Outcome, Result};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

pub use calc::*;

pub const KEY: &str = "household";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Obligation {
    pub id: Id,
    pub title: String,
    /// bill, renewal, warranty, return_window, tax, other
    pub kind: String,
    pub due_on: NaiveDate,
    /// weekly, biweekly, monthly, quarterly, yearly, or None for one-off.
    pub recurrence: Option<String>,
    pub amount: Option<Money>,
    pub linked_asset: Option<Id>,
    pub document_id: Option<Id>,
    /// The words in the contract this came from, so you can check it.
    pub source_clause: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum HouseholdCmd {
    /// `details_json` may hold {"category_ids": [...], "since": "YYYY-MM-DD", "serial": "..."}.
    AddAsset { id: Id, name: String, kind: String, currency: Currency, details_json: String },
    AddValuation { id: Id, asset_id: Id, valued_on: NaiveDate, value: Money, source: String },
    AddObligation { obligation: Obligation },
    CompleteObligation { id: Id },
    RemoveObligation { id: Id },
    /// Rename an item everywhere (past receipts too) and remember it for new receipts.
    RenameItem { from: String, to: String },
}

impl HouseholdCmd {
    pub fn into_command(self) -> Command {
        Command::new(KEY, &self).expect("serializable")
    }
}

const RECURRENCES: &[&str] = &["weekly", "biweekly", "monthly", "quarterly", "yearly"];

/// Next due date; month ends clamp (Jan 31 -> Feb 28/29).
pub fn next_due(due: NaiveDate, recurrence: &str) -> Option<NaiveDate> {
    use chrono::{Duration, Months};
    match recurrence {
        "weekly" => Some(due + Duration::days(7)),
        "biweekly" => Some(due + Duration::days(14)),
        "monthly" => due.checked_add_months(Months::new(1)),
        "quarterly" => due.checked_add_months(Months::new(3)),
        "yearly" => due.checked_add_months(Months::new(12)),
        _ => None,
    }
}

pub struct HouseholdFeature;

fn bad<T>(m: &str) -> Result<T> {
    Err(CoreError::Invalid(m.into()))
}

impl Feature for HouseholdFeature {
    fn key(&self) -> &'static str {
        KEY
    }
    fn label(&self) -> &'static str {
        "Household"
    }
    fn icon(&self) -> &'static str {
        "home"
    }
    fn depends_on(&self) -> &'static [&'static str] {
        &["capture"]
    }
    fn migrations(&self) -> &'static [(u32, &'static str)] {
        &[(1, include_str!("../schema/001.sql")), (2, include_str!("../schema/002.sql"))]
    }

    fn validate(&self, cmd: &Command) -> Result<()> {
        match cmd.parse::<HouseholdCmd>()? {
            HouseholdCmd::AddAsset { name, details_json, .. } => {
                if name.trim().is_empty() {
                    return bad("needs a name");
                }
                serde_json::from_str::<serde_json::Value>(&details_json)?;
                Ok(())
            }
            HouseholdCmd::AddObligation { obligation: o } => {
                if o.title.trim().is_empty() {
                    return bad("needs a title");
                }
                if o.recurrence.as_deref().is_some_and(|r| !RECURRENCES.contains(&r)) {
                    return bad("repeat must be weekly, biweekly, monthly, quarterly or yearly");
                }
                Ok(())
            }
            HouseholdCmd::RenameItem { to, .. } if to.trim().is_empty() => bad("name can't be empty"),
            _ => Ok(()),
        }
    }

    fn apply(&self, tx: &Transaction, cmd: &Command) -> Result<Outcome> {
        match cmd.parse::<HouseholdCmd>()? {
            HouseholdCmd::AddAsset { id, name, kind, currency, details_json } => {
                tx.execute(
                    "INSERT INTO asset(id,name,kind,currency,details_json) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO NOTHING",
                    params![id, name, kind, currency.code(), details_json],
                )?;
            }
            HouseholdCmd::AddValuation { id, asset_id, valued_on, value, source } => {
                tx.execute(
                    "INSERT INTO valuation(id,asset_id,valued_on,value_minor,source) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO NOTHING",
                    params![id, asset_id, valued_on.to_string(), value.minor, source],
                )?;
            }
            HouseholdCmd::AddObligation { obligation: o } => {
                tx.execute(
                    "INSERT INTO obligation(id,title,kind,due_on,recurrence,amount_minor,currency,linked_asset,document_id,source_clause)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10) ON CONFLICT(id) DO NOTHING",
                    params![o.id, o.title, o.kind, o.due_on.to_string(), o.recurrence, o.amount.map(|m| m.minor), o.amount.map(|m| m.currency.code().to_string()), o.linked_asset, o.document_id, o.source_clause],
                )?;
            }
            HouseholdCmd::CompleteObligation { id } => {
                let (due, rec): (String, Option<String>) = tx
                    .query_row("SELECT due_on,recurrence FROM obligation WHERE id=?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound(format!("obligation {id}")))?;
                match rec.as_deref().and_then(|r| next_due(lt_core::parse_date(&due), r)) {
                    Some(n) => tx.execute("UPDATE obligation SET due_on=?2 WHERE id=?1", params![id, n.to_string()])?,
                    None => tx.execute("UPDATE obligation SET done=1 WHERE id=?1", params![id])?,
                };
            }
            HouseholdCmd::RenameItem { from, to } => {
                let (from, to) = (from.trim().to_lowercase(), to.trim().to_lowercase());
                tx.execute(
                    "INSERT INTO item_alias(from_name,to_name) VALUES(?1,?2) ON CONFLICT(from_name) DO UPDATE SET to_name=excluded.to_name",
                    params![from, to],
                )?;
                // Earlier renames that pointed at `from` now point at `to`.
                tx.execute("UPDATE item_alias SET to_name=?2 WHERE to_name=?1", params![from, to])?;
                tx.execute("UPDATE receipt_line SET product=?2 WHERE product=?1", params![from, to])?;
            }
            HouseholdCmd::RemoveObligation { id } => {
                tx.execute("UPDATE obligation SET done=1 WHERE id=?1", params![id])?;
            }
        }
        Ok(Outcome::default())
    }
}

/// Item name for a new receipt line: your rename if you made one, else the cleaned name.
pub fn item_name(v: &lt_core::Vault, raw: &str) -> String {
    let base = normalize_product(raw);
    v.conn()
        .query_row("SELECT to_name FROM item_alias WHERE from_name=?1", params![base], |r| r.get::<_, String>(0))
        .unwrap_or(base)
}
