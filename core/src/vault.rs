//! The vault is one SQLCipher database on the user's device. Features plug in;
//! every write goes through `Vault::execute` and leaves an audit event.

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use zeroize::Zeroizing;

use crate::core_feature::CoreFeature;
use crate::error::{CoreError, Result};
use crate::feature::{Command, ConflictRow, Feature, Outcome};
use crate::model::{new_id, Id};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    pub event_id: Id,
    pub device_id: String,
    pub lamport: i64,
    pub at: String,
    pub command: Command,
}

#[derive(Debug, Clone, Serialize)]
pub struct FeatureInfo {
    pub key: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub enabled: bool,
    pub preview: bool,
}

pub struct Vault {
    conn: Connection,
    device_id: String,
    features: Vec<Arc<dyn Feature>>,
}

impl Vault {
    /// Open or create. `key` is 32 random bytes unwrapped by lt-crypto; never stored here.
    /// `features` are registered in order; each one's dependencies must come before it.
    pub fn open(path: &Path, key: &[u8; 32], device_id: &str, features: Vec<Arc<dyn Feature>>) -> Result<Self> {
        let conn = Connection::open(path)?;
        let hex_key = Zeroizing::new(hex::encode(key));
        conn.execute_batch(&format!("PRAGMA key = \"x'{}'\";", hex_key.as_str()))?;
        if conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0)).is_err() {
            return Err(CoreError::Locked);
        }
        conn.execute_batch(
            "PRAGMA cipher_memory_security = ON; PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL; PRAGMA secure_delete = ON;",
        )?;
        Self::finish(conn, device_id, features)
    }

    /// In-memory, unencrypted. Tests and the demo vault only.
    pub fn open_in_memory(device_id: &str, features: Vec<Arc<dyn Feature>>) -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        Self::finish(conn, device_id, features)
    }

    fn finish(conn: Connection, device_id: &str, features: Vec<Arc<dyn Feature>>) -> Result<Self> {
        let mut all: Vec<Arc<dyn Feature>> = vec![Arc::new(CoreFeature)];
        for f in features {
            for dep in f.depends_on() {
                if !all.iter().any(|x| x.key() == *dep) {
                    return Err(CoreError::Invalid(format!("feature '{}' needs '{}' registered first", f.key(), dep)));
                }
            }
            if all.iter().any(|x| x.key() == f.key()) {
                return Err(CoreError::Invalid(format!("feature '{}' registered twice", f.key())));
            }
            all.push(f);
        }
        let mut v = Vault { conn, device_id: device_id.to_string(), features: all };
        v.migrate()?;
        // From here on the connection refuses writes. Only the methods below lift
        // that for the length of one write, so `conn()` really is read-only (LT-006).
        v.set_writable(false)?;
        Ok(v)
    }

    fn set_writable(&self, on: bool) -> Result<()> {
        self.conn.pragma_update(None, "query_only", if on { "OFF" } else { "ON" })?;
        Ok(())
    }

    /// Run one write with the guard lifted, and always put it back.
    fn writing<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.set_writable(true)?;
        let out = f(self);
        self.set_writable(false)?;
        out
    }

    fn migrate(&mut self) -> Result<()> {
        let has_meta: bool = self
            .conn
            .query_row("SELECT 1 FROM sqlite_master WHERE type='table' AND name='meta'", [], |_| Ok(true))
            .optional()?
            .unwrap_or(false);
        let tx = self.conn.transaction()?;
        for f in &self.features {
            let key = format!("schema:{}", f.key());
            let current: u32 = if has_meta || f.key() != "core" {
                tx.query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| r.get::<_, String>(0))
                    .optional()
                    .unwrap_or(None)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0)
            } else {
                0
            };
            let latest = f.migrations().iter().map(|m| m.0).max().unwrap_or(0);
            if current > latest {
                return Err(CoreError::Invalid(format!("'{}' data is newer than this app; update LifeThrift", f.key())));
            }
            for (ver, sql) in f.migrations().iter().filter(|(v, _)| *v > current) {
                tx.execute_batch(sql)?;
                tx.execute(
                    "INSERT INTO meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
                    params![key, ver.to_string()],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    /// Read-only access for feature queries: the connection itself refuses writes
    /// (`PRAGMA query_only`). Writes go through `execute`.
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn features(&self) -> Result<Vec<FeatureInfo>> {
        self.features
            .iter()
            .map(|f| {
                Ok(FeatureInfo { key: f.key(), label: f.label(), icon: f.icon(), enabled: self.enabled(f.key())?, preview: f.preview() })
            })
            .collect()
    }

    fn feature(&self, key: &str) -> Result<Arc<dyn Feature>> {
        self.features
            .iter()
            .find(|f| f.key() == key)
            .cloned()
            .ok_or_else(|| CoreError::NotFound(format!("feature '{key}' not installed")))
    }

    pub fn enabled(&self, key: &str) -> Result<bool> {
        if key == "core" {
            return Ok(true);
        }
        let default = self.features.iter().find(|f| f.key() == key).map(|f| f.on_by_default()).unwrap_or(false);
        Ok(self
            .conn
            .query_row("SELECT enabled FROM module_switch WHERE module=?1", params![key], |r| r.get::<_, bool>(0))
            .optional()?
            .unwrap_or(default))
    }

    pub fn require(&self, key: &str) -> Result<()> {
        if self.enabled(key)? { Ok(()) } else { Err(CoreError::ModuleOff(key.to_string())) }
    }

    fn next_lamport(&self) -> Result<i64> {
        Ok(self.conn.query_row("SELECT COALESCE(MAX(lamport),0)+1 FROM audit_event", [], |r| r.get(0))?)
    }

    /// The only write path into the vault.
    pub fn execute(&mut self, cmd: Command) -> Result<Outcome> {
        self.writing(|v| v.execute_inner(cmd))
    }

    fn execute_inner(&mut self, cmd: Command) -> Result<Outcome> {
        let f = self.feature(&cmd.module)?;
        self.require(f.key())?;
        f.validate(&cmd)?;
        let event = AuditEvent {
            event_id: new_id(),
            device_id: self.device_id.clone(),
            lamport: self.next_lamport()?,
            at: Utc::now().to_rfc3339(),
            command: cmd,
        };
        let tx = self.conn.transaction()?;
        let out = apply_any(&tx, &self.features, &f, &event.command)?;
        record(&tx, &f, &event)?;
        tx.commit()?;
        Ok(out)
    }

    /// Apply an event from another device. Idempotent by event_id. A replayed edit
    /// that disagrees with local state becomes a conflict, never a silent overwrite.
    pub fn apply_remote(&mut self, event: AuditEvent) -> Result<Outcome> {
        self.writing(|v| v.apply_remote_inner(event))
    }

    fn apply_remote_inner(&mut self, event: AuditEvent) -> Result<Outcome> {
        let seen = self
            .conn
            .query_row("SELECT 1 FROM audit_event WHERE event_id=?1", params![event.event_id], |_| Ok(true))
            .optional()?
            .unwrap_or(false);
        if seen {
            return Ok(Outcome { message: Some("already applied".into()), ..Default::default() });
        }
        let f = self.feature(&event.command.module)?;
        f.validate(&event.command)?;
        let tx = self.conn.transaction()?;
        let out = match apply_any(&tx, &self.features, &f, &event.command) {
            Ok(o) => o,
            Err(CoreError::Conflict(field)) => {
                f.record_conflict(&tx, &event.command, &field, &event.device_id)?;
                Outcome { message: Some(format!("conflict on {field}")), ..Default::default() }
            }
            Err(e) => return Err(e),
        };
        record(&tx, &f, &event)?;
        tx.commit()?;
        Ok(out)
    }

    pub fn events_since(&self, seq: i64) -> Result<Vec<(i64, AuditEvent)>> {
        let mut st = self.conn.prepare(
            "SELECT seq,event_id,device_id,lamport,at,payload_json FROM audit_event WHERE seq>?1 ORDER BY seq",
        )?;
        let rows = st.query_map(params![seq], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, String>(4)?, r.get::<_, String>(5)?))
        })?;
        let mut out = vec![];
        for row in rows {
            let (seq, event_id, device_id, lamport, at, payload) = row?;
            out.push((seq, AuditEvent { event_id, device_id, lamport, at, command: serde_json::from_str(&payload)? }));
        }
        Ok(out)
    }

    pub fn conflicts(&self) -> Result<Vec<ConflictRow>> {
        let mut st = self.conn.prepare(
            "SELECT id,module,entity,entity_id,field,local_json,remote_json,remote_device FROM conflict WHERE resolved=0 ORDER BY created_at",
        )?;
        let rows = st.query_map([], |r| {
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
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn meta_get(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM meta WHERE key=?1", params![key], |r| r.get(0)).optional()?)
    }

    /// Device-local settings and sync bookkeeping (not audited, not synced).
    pub fn meta_set(&self, key: &str, value: &str) -> Result<()> {
        if key.starts_with("schema:") {
            return Err(CoreError::Invalid("reserved key".into()));
        }
        self.set_writable(true)?;
        let r = self.conn.execute(
            "INSERT INTO meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![key, value],
        );
        self.set_writable(false)?;
        r?;
        Ok(())
    }

    /// Derived, device-local caches (match suggestions, alerts) are written by features
    /// through this. They are recomputable and never synced.
    pub fn with_local_tx<T>(&mut self, f: impl FnOnce(&rusqlite::Transaction) -> Result<T>) -> Result<T> {
        self.writing(|v| {
            let tx = v.conn.transaction()?;
            let out = f(&tx)?;
            tx.commit()?;
            Ok(out)
        })
    }

    /// Encrypted copy for backup (SQLCipher re-keys into a new file).
    pub fn export_encrypted_copy(&self, dest: &Path, key: &[u8; 32]) -> Result<()> {
        let hex_key = Zeroizing::new(hex::encode(key));
        let dest_s = dest.to_string_lossy().replace('\'', "''");
        self.set_writable(true)?;
        let r = self.conn.execute_batch(&format!(
            "ATTACH DATABASE '{dest_s}' AS backup KEY \"x'{}'\"; SELECT sqlcipher_export('backup'); DETACH DATABASE backup;",
            hex_key.as_str()
        ));
        self.set_writable(false)?;
        r?;
        Ok(())
    }
}

/// Core's own commands may need to reach a feature (resolving its conflict).
fn apply_any(tx: &rusqlite::Transaction, all: &[Arc<dyn Feature>], f: &Arc<dyn Feature>, cmd: &Command) -> Result<Outcome> {
    if f.key() == "core" {
        if let Some(out) = crate::core_feature::apply_with_registry(tx, all, cmd)? {
            return Ok(out);
        }
    }
    f.apply(tx, cmd)
}

fn record(tx: &rusqlite::Transaction, f: &Arc<dyn Feature>, e: &AuditEvent) -> Result<()> {
    let stored = Command { module: e.command.module.clone(), body: f.audit_body(&e.command) };
    tx.execute(
        "INSERT INTO audit_event(event_id,device_id,lamport,at,command,payload_json) VALUES(?1,?2,?3,?4,?5,?6)",
        params![e.event_id, e.device_id, e.lamport, e.at, e.command.name(), serde_json::to_string(&stored)?],
    )?;
    Ok(())
}
