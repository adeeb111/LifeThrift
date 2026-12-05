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
    /// Spending category for a bill (rent, phone...).
    #[serde(default)]
    pub category_id: Option<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum HouseholdCmd {
    /// `details_json` may hold {"category_ids": [...], "since": "YYYY-MM-DD", "serial": "..."}.
    AddAsset { id: Id, name: String, kind: String, currency: Currency, details_json: String },
    AddValuation { id: Id, asset_id: Id, valued_on: NaiveDate, value: Money, source: String },
    AddObligation { obligation: Obligation },
    /// `due` is the date being marked (filled in when recorded): if another device already
    /// moved this reminder on, it isn't moved twice.
    CompleteObligation { id: Id, #[serde(default)] due: Option<NaiveDate> },
    /// Scheduled entries (IDEA-009): this one won't happen; move to the next date.
    SkipObligation { id: Id, #[serde(default)] due: Option<NaiveDate> },
    /// Later this time only. The next one goes back to its usual day.
    PostponeObligation { id: Id, to: NaiveDate },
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

/// Next due date; month ends clamp (Jan 31 -> Feb 28/29). Chaining this drifts
/// (Feb 28 -> Mar 28): use `next_due_on` with the original day where it repeats.
pub fn next_due(due: NaiveDate, recurrence: &str) -> Option<NaiveDate> {
    next_due_on(due, recurrence, chrono::Datelike::day(&due))
}

/// Next due date, kept on `anchor_day` of the month where the month has it.
pub fn next_due_on(due: NaiveDate, recurrence: &str, anchor_day: u32) -> Option<NaiveDate> {
    use chrono::Datelike;
    let months = match recurrence {
        "monthly" => 1,
        "quarterly" => 3,
        "yearly" => 12,
        _ => return next_due_days(due, recurrence),
    };
    let first = due.with_day(1)?.checked_add_months(chrono::Months::new(months))?;
    let last = first.checked_add_months(chrono::Months::new(1))?.pred_opt()?.day();
    first.with_day(anchor_day.clamp(1, 31).min(last))
}

fn next_due_days(due: NaiveDate, recurrence: &str) -> Option<NaiveDate> {
    match recurrence {
        "weekly" => Some(due + chrono::Duration::days(7)),
        "biweekly" => Some(due + chrono::Duration::days(14)),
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
        &[(1, include_str!("../schema/001.sql")), (2, include_str!("../schema/002.sql")), (3, include_str!("../schema/003.sql")), (4, include_str!("../schema/004.sql"))]
    }

    fn prepare(&self, tx: &Transaction, cmd: Command) -> Result<Command> {
        let due_of = |id: &str| -> Result<Option<NaiveDate>> {
            Ok(tx.query_row("SELECT due_on FROM obligation WHERE id=?1", params![id], |r| r.get::<_, String>(0)).optional()?.map(|d| lt_core::parse_date(&d)))
        };
        Ok(match cmd.parse::<HouseholdCmd>()? {
            HouseholdCmd::CompleteObligation { id, due: None } => {
                let due = due_of(&id)?;
                HouseholdCmd::CompleteObligation { id, due }.into_command()
            }
            HouseholdCmd::SkipObligation { id, due: None } => {
                let due = due_of(&id)?;
                HouseholdCmd::SkipObligation { id, due }.into_command()
            }
            _ => cmd,
        })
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
                    "INSERT INTO obligation(id,title,kind,due_on,recurrence,amount_minor,currency,linked_asset,document_id,source_clause,anchor_day,category_id)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12) ON CONFLICT(id) DO NOTHING",
                    params![o.id, o.title, o.kind, o.due_on.to_string(), o.recurrence, o.amount.map(|m| m.minor), o.amount.map(|m| m.currency.code().to_string()), o.linked_asset, o.document_id, o.source_clause, chrono::Datelike::day(&o.due_on), o.category_id],
                )?;
            }
            HouseholdCmd::PostponeObligation { id, to } => {
                let due: String = tx
                    .query_row("SELECT due_on FROM obligation WHERE id=?1 AND done=0", params![id], |r| r.get(0))
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound(format!("obligation {id}")))?;
                if to.to_string() <= due {
                    return Err(CoreError::Invalid("pick a later date".into()));
                }
                // Keep the usual day so the following one isn't shifted too.
                tx.execute(
                    "UPDATE obligation SET anchor_day=COALESCE(anchor_day, CAST(strftime('%d', due_on) AS INTEGER)), orig_due=COALESCE(orig_due, due_on), due_on=?2 WHERE id=?1",
                    params![id, to.to_string()],
                )?;
            }
            HouseholdCmd::CompleteObligation { id, due: marked } | HouseholdCmd::SkipObligation { id, due: marked } => {
                let (due, rec, anchor, orig): (String, Option<String>, Option<u32>, Option<String>) = tx
                    .query_row("SELECT due_on,recurrence,anchor_day,orig_due FROM obligation WHERE id=?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound(format!("obligation {id}")))?;
                let due = lt_core::parse_date(&due);
                if marked.is_some_and(|m| m != due) {
                    return Ok(Outcome { message: Some("already moved on".into()), ..Default::default() });
                }
                // After a postpone, count from the usual date, but never land on or before the
                // postponed one (that occurrence is the one just handled).
                let base = orig.map(|o| lt_core::parse_date(&o)).unwrap_or(due);
                let anchor = anchor.unwrap_or_else(|| chrono::Datelike::day(&base));
                let mut next = rec.as_deref().and_then(|r| next_due_on(base, r, anchor));
                while let (Some(n), Some(r)) = (next, rec.as_deref()) {
                    if n > due {
                        break;
                    }
                    next = next_due_on(n, r, anchor);
                }
                match next {
                    Some(n) => tx.execute("UPDATE obligation SET due_on=?2, orig_due=NULL WHERE id=?1", params![id, n.to_string()])?,
                    None => tx.execute("UPDATE obligation SET done=1, orig_due=NULL WHERE id=?1", params![id])?,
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

#[cfg(test)]
mod due_tests {
    use super::*;
    #[test]
    fn month_end_bills_stay_at_month_end() {
        let d = |s: &str| NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
        let mut x = d("2027-01-31");
        let mut seen = vec![];
        for _ in 0..3 {
            x = next_due_on(x, "monthly", 31).unwrap();
            seen.push(x.to_string());
        }
        assert_eq!(seen, ["2027-02-28", "2027-03-31", "2027-04-30"]);
        assert_eq!(next_due(d("2026-12-05"), "weekly"), Some(d("2026-12-12")));
        assert_eq!(next_due_on(d("2028-02-29"), "yearly", 29), Some(d("2029-02-28")));
    }
}

