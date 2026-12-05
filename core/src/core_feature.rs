//! Core's own small feature: module switches, accounts, categories, conflicts.

use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::error::{CoreError, Result};
use crate::feature::{Command, ConflictRow, Feature, Outcome};
use crate::model::{Account, Id};

pub const KEY: &str = "core";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum CoreCmd {
    SetModule { module: String, enabled: bool },
    CreateAccount { account: Account },
    RenameAccount { id: Id, name: String },
    ArchiveAccount { id: Id },
    CreateCategory { id: Id, name: String, parent_id: Option<Id>, kind: String },
    ResolveConflict { id: Id, keep_local: bool },
    /// Whose account it is: "me", "partner" or "shared" (None = not set).
    SetAccountOwner { id: Id, owner: Option<String> },
    /// The two names shown instead of "me" and "partner".
    SetHouseholdNames { me: String, partner: String },
    /// What the person said they use LifeThrift for (asked once; goes to every device).
    SetUsage { usage: Vec<String> },
}

impl CoreCmd {
    pub fn into_command(self) -> Command {
        Command::new(KEY, &self).expect("serializable")
    }
}

pub struct CoreFeature;

impl Feature for CoreFeature {
    fn key(&self) -> &'static str {
        KEY
    }
    fn label(&self) -> &'static str {
        "Core"
    }
    fn icon(&self) -> &'static str {
        "shield"
    }
    fn migrations(&self) -> &'static [(u32, &'static str)] {
        &[(1, include_str!("../schema/core_001.sql")), (2, include_str!("../schema/core_002.sql"))]
    }

    fn validate(&self, cmd: &Command) -> Result<()> {
        match cmd.parse::<CoreCmd>()? {
            CoreCmd::CreateAccount { account: a } => {
                if a.name.trim().is_empty() {
                    return Err(CoreError::Invalid("account needs a name".into()));
                }
                if a.opening.currency != a.currency {
                    return Err(CoreError::Invalid("opening balance currency must match the account".into()));
                }
            }
            CoreCmd::RenameAccount { name, .. } if name.trim().is_empty() => return Err(CoreError::Invalid("name can't be empty".into())),
            CoreCmd::SetAccountOwner { owner: Some(o), .. } if !["me", "partner", "shared"].contains(&o.as_str()) => return Err(CoreError::Invalid("owner must be me, partner or shared".into())),
            CoreCmd::SetHouseholdNames { me, partner } if me.len() > 40 || partner.len() > 40 => return Err(CoreError::Invalid("names are too long".into())),
            CoreCmd::CreateCategory { kind, name, .. } => {
                if !["income", "expense", "transfer"].contains(&kind.as_str()) || name.trim().is_empty() {
                    return Err(CoreError::Invalid("category needs a name and kind".into()));
                }
            }
            CoreCmd::SetModule { module, enabled: false } if module == KEY => return Err(CoreError::Invalid("core can't be switched off".into())),
            _ => {}
        }
        Ok(())
    }

    fn apply(&self, tx: &Transaction, cmd: &Command) -> Result<Outcome> {
        let now = chrono::Utc::now().to_rfc3339();
        match cmd.parse::<CoreCmd>()? {
            CoreCmd::SetModule { module, enabled } => {
                tx.execute(
                    "INSERT INTO module_switch(module,enabled) VALUES(?1,?2) ON CONFLICT(module) DO UPDATE SET enabled=excluded.enabled",
                    params![module, enabled],
                )?;
            }
            CoreCmd::CreateAccount { account: a } => {
                tx.execute(
                    "INSERT INTO account(id,name,institution,kind,currency,opening_minor,opening_date,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                    params![a.id, a.name, a.institution, a.kind.as_str(), a.currency.code(), a.opening.minor, a.opening_date.to_string(), now],
                )?;
                return Ok(Outcome { inserted: 1, ..Default::default() });
            }
            CoreCmd::RenameAccount { id, name } => {
                tx.execute("UPDATE account SET name=?2 WHERE id=?1", params![id, name])?;
            }
            CoreCmd::SetAccountOwner { id, owner } => {
                tx.execute("UPDATE account SET owner=?2 WHERE id=?1", params![id, owner])?;
            }
            CoreCmd::SetUsage { usage } => {
                let v = serde_json::to_string(&usage)?;
                tx.execute("INSERT INTO meta(key,value) VALUES('usage',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![v])?;
            }
            CoreCmd::SetHouseholdNames { me, partner } => {
                for (k, v) in [("name_me", me), ("name_partner", partner)] {
                    tx.execute("INSERT INTO meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![k, v.trim()])?;
                }
            }
            CoreCmd::ArchiveAccount { id } => {
                if tx.execute("UPDATE account SET archived=1 WHERE id=?1", params![id])? == 0 {
                    return Err(CoreError::NotFound(format!("account {id}")));
                }
            }
            CoreCmd::CreateCategory { id, name, parent_id, kind } => {
                tx.execute(
                    "INSERT INTO category(id,name,parent_id,kind) VALUES(?1,?2,?3,?4) ON CONFLICT(id) DO NOTHING",
                    params![id, name, parent_id, kind],
                )?;
            }
            CoreCmd::ResolveConflict { .. } => unreachable!("handled with the registry"),
        }
        Ok(Outcome::default())
    }
}

/// Commands that need the other features (conflict resolution is done by its owner).
pub(crate) fn apply_with_registry(tx: &Transaction, all: &[Arc<dyn Feature>], cmd: &Command) -> Result<Option<Outcome>> {
    if let CoreCmd::ResolveConflict { id, keep_local } = cmd.parse::<CoreCmd>()? {
        let row: ConflictRow = tx
            .query_row(
                "SELECT id,module,entity,entity_id,field,local_json,remote_json,remote_device FROM conflict WHERE id=?1 AND resolved=0",
                params![id],
                |r| {
                    Ok(ConflictRow {
                        id: r.get(0)?,
                        module: r.get(1)?,
                        entity: r.get(2)?,
                        entity_id: r.get(3)?,
                        field: r.get(4)?,
                        local_json: r.get(5)?,
                        remote_json: r.get(6)?,
                        remote_device: r.get(7)?,
                    })
                },
            )
            .optional()?
            .ok_or_else(|| CoreError::NotFound(format!("conflict {id}")))?;
        let owner = all
            .iter()
            .find(|f| f.key() == row.module)
            .ok_or_else(|| CoreError::NotFound(format!("feature '{}'", row.module)))?;
        owner.resolve_conflict(tx, &row, keep_local)?;
        tx.execute("UPDATE conflict SET resolved=1 WHERE id=?1", params![id])?;
        return Ok(Some(Outcome::default()));
    }
    Ok(None)
}

/// Helper for features raising a conflict.
pub fn insert_conflict(tx: &Transaction, module: &str, entity: &str, entity_id: &str, field: &str, local: &str, remote: &str, device: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO conflict(id,module,entity,entity_id,field,local_json,remote_json,remote_device,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![crate::model::new_id(), module, entity, entity_id, field, local, remote, device, chrono::Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

/// Accounts are core data that every feature reads.
pub fn account_currency(conn: &rusqlite::Connection, id: &str) -> Result<String> {
    conn.query_row("SELECT currency FROM account WHERE id=?1", params![id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("account {id}")))
}
