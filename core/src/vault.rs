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
        // The SQL holds the key too: wipe it as well, not only the hex.
        let sql = Zeroizing::new(format!("PRAGMA key = \"x'{}'\";", hex_key.as_str()));
        conn.execute_batch(&sql)?;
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
        v.hash_old_events()?;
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

    /// Events written before the chain existed get their hashes once, in order.
    /// (The append-only triggers allow a hash to be filled in once, never changed.)
    fn hash_old_events(&mut self) -> Result<()> {
        let missing: i64 = self.conn.query_row("SELECT COUNT(*) FROM audit_event WHERE hash IS NULL", [], |r| r.get(0))?;
        if missing == 0 {
            return Ok(());
        }
        // Only a vault from before the chain (no hashes at all) gets hashed here. Some hashes
        // missing among others means someone cleared them: leave that for check_audit to report.
        let any: i64 = self.conn.query_row("SELECT COUNT(*) FROM audit_event WHERE hash IS NOT NULL", [], |r| r.get(0))?;
        if any > 0 {
            return Ok(());
        }
        let tx = self.conn.transaction()?;
        let rows: Vec<AuditRow> = {
            let mut st = tx.prepare("SELECT seq,event_id,device_id,lamport,at,command,payload_json FROM audit_event ORDER BY seq")?;
            let r = st.query_map([], AuditRow::from_row)?.collect::<std::result::Result<Vec<_>, _>>()?;
            r
        };
        let mut prev = String::new();
        for r in rows {
            let h = r.hash(&prev);
            tx.execute("UPDATE audit_event SET hash=?1 WHERE seq=?2", params![h, r.seq])?;
            prev = h;
        }
        tx.commit()?;
        Ok(())
    }

    /// Walk the whole chain. `broken_at` is the first event whose stored hash doesn't
    /// match what it should be (edited, removed before it, or moved).
    pub fn check_audit(&self) -> Result<AuditCheck> {
        let mut st = self.conn.prepare("SELECT seq,event_id,device_id,lamport,at,command,payload_json,hash FROM audit_event ORDER BY seq")?;
        let mut rows = st.query([])?;
        let (mut prev, mut count, mut broken_at) = (String::new(), 0i64, None);
        while let Some(row) = rows.next()? {
            let r = AuditRow::from_row(row)?;
            let stored: Option<String> = row.get(7)?;
            let h = r.hash(&prev);
            count += 1;
            if broken_at.is_none() && stored.as_deref() != Some(h.as_str()) {
                broken_at = Some(r.seq);
            }
            prev = stored.unwrap_or(h);
        }
        Ok(AuditCheck { count, head: prev, broken_at })
    }

    /// Count and last stored hash, without re-walking the chain (the full walk runs on unlock).
    pub fn audit_tip(&self) -> Result<(i64, String)> {
        let count: i64 = self.conn.query_row("SELECT COUNT(*) FROM audit_event", [], |r| r.get(0))?;
        let head: Option<String> = self.conn.query_row("SELECT hash FROM audit_event ORDER BY seq DESC LIMIT 1", [], |r| r.get(0)).optional()?.flatten();
        Ok((count, head.unwrap_or_default()))
    }

    /// The chain's hash after its first `count` events, for comparing with a head saved
    /// outside the vault (which is what catches events cut off the end).
    pub fn audit_head_at(&self, count: i64) -> Result<Option<String>> {
        if count == 0 {
            return Ok(Some(String::new()));
        }
        Ok(self
            .conn
            .query_row("SELECT hash FROM audit_event ORDER BY seq LIMIT 1 OFFSET ?1", params![count - 1], |r| r.get(0))
            .optional()?
            .flatten())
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
        let mut event = AuditEvent {
            event_id: new_id(),
            device_id: self.device_id.clone(),
            lamport: self.next_lamport()?,
            at: Utc::now().to_rfc3339(),
            command: cmd,
        };
        let tx = self.conn.transaction()?;
        let _ctx = EventCtx::enter(false, &event.at, &event.device_id);
        event.command = f.prepare(&tx, event.command)?;
        f.validate(&event.command)?;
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
        let _ctx = EventCtx::enter(true, &event.at, &event.device_id);
        // A conflict undoes whatever the command had already changed, then is recorded.
        tx.execute_batch("SAVEPOINT replay")?;
        let res = apply_any(&tx, &self.features, &f, &event.command);
        tx.execute_batch(if matches!(res, Err(CoreError::Conflict(_))) { "ROLLBACK TO replay; RELEASE replay" } else { "RELEASE replay" })?;
        let out = match res {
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
        let sql = Zeroizing::new(format!(
            "ATTACH DATABASE '{dest_s}' AS backup KEY \"x'{}'\"; SELECT sqlcipher_export('backup'); DETACH DATABASE backup;",
            hex_key.as_str()
        ));
        let r = self.conn.execute_batch(&sql);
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

#[derive(Debug, Clone, Serialize)]
pub struct AuditCheck {
    pub count: i64,
    pub head: String,
    pub broken_at: Option<i64>,
}

struct AuditRow {
    seq: i64,
    event_id: String,
    device_id: String,
    lamport: i64,
    at: String,
    command: String,
    payload: String,
}

impl AuditRow {
    fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Self> {
        Ok(AuditRow { seq: r.get(0)?, event_id: r.get(1)?, device_id: r.get(2)?, lamport: r.get(3)?, at: r.get(4)?, command: r.get(5)?, payload: r.get(6)? })
    }

    /// SHA-256 over the previous hash and every field, with lengths so fields can't run together.
    fn hash(&self, prev: &str) -> String {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        for part in [prev, &self.seq.to_string(), &self.event_id, &self.device_id, &self.lamport.to_string(), &self.at, &self.command, &self.payload] {
            h.update((part.len() as u64).to_be_bytes());
            h.update(part.as_bytes());
        }
        hex::encode(h.finalize())
    }
}

thread_local! {
    static CTX: std::cell::RefCell<Option<(bool, String, String)>> = const { std::cell::RefCell::new(None) };
}

/// While a command is being applied: whether it came from another device, and its time.
struct EventCtx;
impl EventCtx {
    fn enter(replay: bool, at: &str, device: &str) -> EventCtx {
        CTX.with(|c| *c.borrow_mut() = Some((replay, at.to_string(), device.to_string())));
        EventCtx
    }
}
impl Drop for EventCtx {
    fn drop(&mut self) {
        CTX.with(|c| *c.borrow_mut() = None);
    }
}

/// True while applying an event that another device already accepted (sync replay).
/// Checks that depend on this device's own state (a locked period, a balance, the
/// next free number) must not refuse such an event, or devices drift apart.
pub fn replaying() -> bool {
    CTX.with(|c| c.borrow().as_ref().is_some_and(|x| x.0))
}

/// The time of the event being applied: the same on every device, unlike the clock.
pub fn event_time() -> String {
    CTX.with(|c| c.borrow().as_ref().map(|x| x.1.clone())).unwrap_or_else(|| Utc::now().to_rfc3339())
}

/// The device that made the event being applied (this one, or the sender on replay).
pub fn event_device() -> String {
    CTX.with(|c| c.borrow().as_ref().map(|x| x.2.clone())).unwrap_or_default()
}

fn record(tx: &rusqlite::Transaction, f: &Arc<dyn Feature>, e: &AuditEvent) -> Result<()> {
    let stored = Command { module: e.command.module.clone(), body: f.audit_body(&e.command) };
    let payload = serde_json::to_string(&stored)?;
    tx.execute(
        "INSERT INTO audit_event(event_id,device_id,lamport,at,command,payload_json) VALUES(?1,?2,?3,?4,?5,?6)",
        params![e.event_id, e.device_id, e.lamport, e.at, e.command.name(), payload],
    )?;
    // The hash covers the row's own seq, so it is set right after the insert, in the same transaction.
    let seq = tx.last_insert_rowid();
    let prev: String = tx
        .query_row("SELECT hash FROM audit_event WHERE seq<?1 ORDER BY seq DESC LIMIT 1", params![seq], |r| r.get::<_, Option<String>>(0))
        .optional()?
        .flatten()
        .unwrap_or_default();
    let row = AuditRow { seq, event_id: e.event_id.clone(), device_id: e.device_id.clone(), lamport: e.lamport, at: e.at.clone(), command: e.command.name().to_string(), payload };
    tx.execute("UPDATE audit_event SET hash=?1 WHERE seq=?2 AND hash IS NULL", params![row.hash(&prev), seq])?;
    Ok(())
}

#[cfg(test)]
mod audit_chain {
    use super::*;
    use crate::core_feature::CoreCmd;

    fn vault_with_events(n: usize) -> Vault {
        let mut v = Vault::open_in_memory("dev-a", vec![]).unwrap();
        for i in 0..n {
            v.execute(CoreCmd::CreateCategory { id: format!("c{i}"), name: format!("Cat {i}"), parent_id: None, kind: "expense".into() }.into_command()).unwrap();
        }
        v
    }

    /// Change the file behind the app's back, the way an outside tool would.
    fn tamper(v: &Vault, sql: &str) {
        v.set_writable(true).unwrap();
        v.conn.execute_batch("DROP TRIGGER audit_no_update; DROP TRIGGER audit_no_delete; DROP TRIGGER audit_hash_once;").unwrap();
        v.conn.execute_batch(sql).unwrap();
        v.set_writable(false).unwrap();
    }

    #[test]
    fn untouched_chain_checks_out() {
        let v = vault_with_events(5);
        let c = v.check_audit().unwrap();
        assert_eq!(c.broken_at, None);
        assert!(c.count >= 5);
        assert_eq!(v.audit_head_at(c.count).unwrap().unwrap(), c.head);
    }

    #[test]
    fn edited_removed_and_moved_events_are_found() {
        let v = vault_with_events(5);
        let seqs: Vec<i64> = v.conn.prepare("SELECT seq FROM audit_event ORDER BY seq").unwrap().query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        let third = seqs[2];
        tamper(&v, &format!("UPDATE audit_event SET payload_json=replace(payload_json,'Cat 2','Cat X') WHERE seq={third}"));
        assert_eq!(v.check_audit().unwrap().broken_at, Some(third));

        let v = vault_with_events(5);
        tamper(&v, &format!("DELETE FROM audit_event WHERE seq={third}"));
        assert_eq!(v.check_audit().unwrap().broken_at, Some(seqs[3]));

        let v = vault_with_events(5);
        tamper(&v, &format!("UPDATE audit_event SET seq=999 WHERE seq={}", seqs[1]));
        assert!(v.check_audit().unwrap().broken_at.is_some());
    }

    #[test]
    fn a_cut_off_end_shows_against_a_saved_head() {
        let v = vault_with_events(5);
        let before = v.check_audit().unwrap();
        tamper(&v, "DELETE FROM audit_event WHERE seq=(SELECT MAX(seq) FROM audit_event)");
        let after = v.check_audit().unwrap();
        assert_eq!(after.broken_at, None, "the remaining chain is internally fine");
        assert_ne!(v.audit_head_at(before.count).unwrap(), Some(before.head), "but the saved head no longer matches");
    }

    #[test]
    fn cleared_hashes_are_reported_not_refilled() {
        let mut v = vault_with_events(4);
        tamper(&v, "UPDATE audit_event SET hash=NULL WHERE seq=2");
        v.hash_old_events().unwrap(); // what open() runs: must not fail or paper over it
        assert_eq!(v.check_audit().unwrap().broken_at, Some(2));
    }

    #[test]
    fn hashes_cannot_be_rewritten() {
        let v = vault_with_events(2);
        v.set_writable(true).unwrap();
        assert!(v.conn.execute("UPDATE audit_event SET hash='x'", []).is_err());
        assert!(v.conn.execute("UPDATE audit_event SET payload_json='{}'", []).is_err());
        v.set_writable(false).unwrap();
    }
}
