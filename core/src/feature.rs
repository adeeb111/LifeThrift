//! The plug-in contract. Every feature (Money, Capture, Investments...) is its own
//! crate that implements `Feature` and owns its tables, commands and calculations.
//! Core knows nothing about any feature: it only runs migrations, routes commands,
//! writes the audit log and honours the on/off switch.

use rusqlite::Transaction;
use serde::{Deserialize, Serialize};

use crate::error::Result;

/// A command addressed to one feature. `body` is that feature's own typed command,
/// serialized with a `"cmd"` tag. This is also what sync replays on other devices.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Command {
    pub module: String,
    pub body: serde_json::Value,
}

impl Command {
    pub fn new<T: Serialize>(module: &str, body: &T) -> Result<Self> {
        Ok(Command { module: module.to_string(), body: serde_json::to_value(body)? })
    }

    pub fn name(&self) -> String {
        format!("{}.{}", self.module, self.body.get("cmd").and_then(|c| c.as_str()).unwrap_or("?"))
    }

    pub fn parse<T: for<'de> Deserialize<'de>>(&self) -> Result<T> {
        Ok(serde_json::from_value(self.body.clone())?)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Outcome {
    pub inserted: usize,
    pub skipped_duplicates: usize,
    pub message: Option<String>,
}

/// An unresolved disagreement between two devices, owned by the feature that raised it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictRow {
    pub id: String,
    pub module: String,
    pub entity: String,
    pub entity_id: String,
    pub field: String,
    pub local_json: String,
    pub remote_json: String,
    pub remote_device: String,
}

pub trait Feature: Send + Sync {
    /// Stable key: "money", "capture"... Used in the switch table and in commands.
    fn key(&self) -> &'static str;

    /// Short label and an icon name for the UI.
    fn label(&self) -> &'static str;
    fn icon(&self) -> &'static str;

    /// Features whose tables this one references. Migrations run after them.
    fn depends_on(&self) -> &'static [&'static str] {
        &[]
    }

    fn on_by_default(&self) -> bool {
        true
    }

    /// Shown with a "preview" badge (e.g. sync until the crypto is reviewed).
    fn preview(&self) -> bool {
        false
    }

    /// Ordered (version, sql). Version numbers are per feature.
    fn migrations(&self) -> &'static [(u32, &'static str)];

    /// Check a command without touching the database.
    fn validate(&self, cmd: &Command) -> Result<()>;

    /// On the device where a command is made only (never on replay): fill in what this
    /// device decides (a category from its rules, the next invoice number, which lines a
    /// rule touches...). The filled-in command is what gets recorded and synced, so every
    /// other device applies exactly the same thing.
    fn prepare(&self, _tx: &Transaction, cmd: Command) -> Result<Command> {
        Ok(cmd)
    }

    /// Apply inside the vault's transaction. Return `CoreError::Conflict(field)` when
    /// a replayed edit doesn't match local state; `record_conflict` is then called.
    fn apply(&self, tx: &Transaction, cmd: &Command) -> Result<Outcome>;

    /// Turn a refused remote edit into a conflict row for the user to resolve.
    fn record_conflict(&self, _tx: &Transaction, _cmd: &Command, _field: &str, _device: &str) -> Result<()> {
        Ok(())
    }

    /// Apply the user's choice for a conflict this feature raised.
    fn resolve_conflict(&self, _tx: &Transaction, _row: &ConflictRow, _keep_local: bool) -> Result<()> {
        Ok(())
    }

    /// Commands that carry big blobs (documents) can strip them before the audit log;
    /// sync moves the blob separately.
    fn audit_body(&self, cmd: &Command) -> serde_json::Value {
        cmd.body.clone()
    }
}
