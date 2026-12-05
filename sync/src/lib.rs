//! Accountless sync — PREVIEW until the crypto gets an outside review.
//! SWITCHED OFF in the app (desktop api.rs SYNC_DISABLED) until these are fixed:
//! 1. Two rekeys in one pull overwrite the epoch-1 key in old_keys; events lost and marked seen.
//! 2. A revoked device can still seal events with its old epoch key and they're applied.
//! 3. Events that fail to apply are marked seen and never retried (e.g. two "Groceries" categories).
//! 4. The desktop passes the vault's own database key as the epoch key, and old_keys isn't persisted.
//!
//! The vault never syncs as a database file. Each device publishes its own signed,
//! encrypted audit events into a shared place (a cloud folder, a USB stick, a
//! package file, or a LAN hand-off). Other devices verify, decrypt and replay them.
//!
//! The transport is untrusted by design: it only ever sees ciphertext and
//! signatures, so the same code works for OneDrive, a USB stick or Wi-Fi.
//!
//! Folder layout (all names opaque):
//!   <root>/<vault_id>/members/<id>.json     signed membership changes + key grants
//!   <root>/<vault_id>/events/<device>/<id>.lre  chunks of sealed events
//!   <root>/<vault_id>/blobs/<id>.lrb         sealed attachments

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};
use lt_core::{AuditEvent, Command, Vault};
use lt_crypto::{DeviceIdentity, DevicePublic, Envelope, KeyGrant, VaultKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error("{0}")]
    Core(#[from] lt_core::CoreError),
    #[error("{0}")]
    Crypto(#[from] lt_crypto::CryptoError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("sync is not set up on this vault")]
    NotSetUp,
    #[error("{0}")]
    Rejected(String),
}

pub type Result<T> = std::result::Result<T, SyncError>;

/// Envelope format version (not the database schema; each feature versions its own).
pub const SCHEMA: u32 = 1;
const CHUNK: usize = 500;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Can approve and remove devices.
    Owner,
    /// Reads and writes data.
    Member,
    /// Reads only; its events are ignored.
    Viewer,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MemberChange {
    Add { device: DevicePublic, role: Role },
    Revoke { device_id: String },
    /// New key epoch after a removal; one grant per remaining device.
    Rekey { epoch: u32, grants: Vec<KeyGrant> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemberEvent {
    pub id: String,
    pub vault_id: String,
    pub at: String,
    pub by: String,
    pub change: MemberChange,
    pub sig_b64: String,
}

impl MemberEvent {
    fn bytes(&self) -> Vec<u8> {
        format!("lifethrift/member/v1|{}|{}|{}|{}|{}", self.id, self.vault_id, self.at, self.by, serde_json::to_string(&self.change).unwrap_or_default()).into_bytes()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Membership {
    pub devices: BTreeMap<String, (DevicePublic, Role, bool)>,
    pub epoch: u32,
    pub applied: HashSet<String>,
}

impl Membership {
    fn is_active(&self, id: &str) -> bool {
        self.devices.get(id).is_some_and(|d| !d.2)
    }

    fn role(&self, id: &str) -> Option<Role> {
        self.devices.get(id).filter(|d| !d.2).map(|d| d.1)
    }

    /// Replay membership events in time order. The first Add must be self-signed (genesis).
    pub fn apply(&mut self, ev: &MemberEvent) -> Result<()> {
        if self.applied.contains(&ev.id) {
            return Ok(());
        }
        let signer = if self.devices.is_empty() {
            match &ev.change {
                MemberChange::Add { device, role: Role::Owner } if device.device_id == ev.by => device.clone(),
                _ => return Err(SyncError::Rejected("first member must be a self-signed owner".into())),
            }
        } else {
            if self.role(&ev.by) != Some(Role::Owner) {
                return Err(SyncError::Rejected(format!("{} can't change devices", ev.by)));
            }
            self.devices[&ev.by].0.clone()
        };
        lt_crypto::verify(&signer, &ev.bytes(), &ev.sig_b64)?;
        match &ev.change {
            MemberChange::Add { device, role } => {
                self.devices.insert(device.device_id.clone(), (device.clone(), *role, false));
            }
            MemberChange::Revoke { device_id } => {
                if let Some(d) = self.devices.get_mut(device_id) {
                    d.2 = true;
                }
            }
            MemberChange::Rekey { epoch, .. } => self.epoch = self.epoch.max(*epoch),
        }
        self.applied.insert(ev.id.clone());
        Ok(())
    }
}

/// Everything a device needs to sync. The device's private key is passed in by
/// the app from the OS keystore; it is never written to the sync folder.
pub struct Sync<'a> {
    pub vault: &'a mut Vault,
    pub me: &'a DeviceIdentity,
    pub me_pub: DevicePublic,
    pub vault_id: String,
    /// Key for the current epoch.
    pub epoch_key: VaultKey,
    /// Older epoch keys, to read history written before a rekey.
    pub old_keys: BTreeMap<u32, VaultKey>,
}

/// Documents travel as separate sealed blobs; their command carries only the id.
fn document_id(cmd: &Command) -> Option<String> {
    (cmd.module == "capture" && cmd.body.get("cmd").and_then(|c| c.as_str()) == Some("store_document"))
        .then(|| cmd.body.get("id").and_then(|i| i.as_str()).map(str::to_string))
        .flatten()
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load_membership(vault: &Vault) -> Result<Membership> {
    Ok(match vault.meta_get("sync_membership")? {
        Some(s) => serde_json::from_str(&s)?,
        None => Membership::default(),
    })
}

fn save_membership(vault: &Vault, m: &Membership) -> Result<()> {
    vault.meta_set("sync_membership", &serde_json::to_string(m)?)?;
    Ok(())
}

pub fn sign_member_event(me: &DeviceIdentity, me_pub: &DevicePublic, vault_id: &str, change: MemberChange) -> MemberEvent {
    let mut ev = MemberEvent {
        id: lt_crypto::opaque_id(),
        vault_id: vault_id.into(),
        at: Utc::now().to_rfc3339(),
        by: me_pub.device_id.clone(),
        change,
        sig_b64: String::new(),
    };
    ev.sig_b64 = me.sign(&ev.bytes());
    ev
}

/// Pairing invitation, shown as a QR code. Expires in 10 minutes and works once.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invitation {
    pub vault_id: String,
    pub inviter: DevicePublic,
    pub nonce_b64: String,
    pub expires_at: String,
}

impl<'a> Sync<'a> {
    fn dir(&self, root: &Path) -> PathBuf {
        root.join(&self.vault_id)
    }

    /// First device: create the membership with itself as owner.
    pub fn init(&mut self, root: &Path) -> Result<()> {
        let mut m = load_membership(self.vault)?;
        if !m.devices.is_empty() {
            return Ok(());
        }
        let ev = sign_member_event(self.me, &self.me_pub, &self.vault_id, MemberChange::Add { device: self.me_pub.clone(), role: Role::Owner });
        m.apply(&ev)?;
        atomic_write(&self.dir(root).join("members").join(format!("{}.json", ev.id)), &serde_json::to_vec(&ev)?)?;
        save_membership(self.vault, &m)?;
        self.vault.meta_set("sync_vault_id", &self.vault_id)?;
        Ok(())
    }

    pub fn invite(&self) -> Invitation {
        use base64::Engine as _;
        let mut nonce = [0u8; 16];
        rand_fill(&mut nonce);
        Invitation {
            vault_id: self.vault_id.clone(),
            inviter: self.me_pub.clone(),
            nonce_b64: base64::engine::general_purpose::STANDARD.encode(nonce),
            expires_at: (Utc::now() + Duration::minutes(10)).to_rfc3339(),
        }
    }

    /// After both screens show the same pairing code and the user taps Approve.
    pub fn approve(&mut self, root: &Path, inv: &Invitation, joiner: &DevicePublic, role: Role) -> Result<()> {
        let exp = DateTime::parse_from_rfc3339(&inv.expires_at).map_err(|_| lt_crypto::CryptoError::InvitationInvalid)?;
        if Utc::now() > exp.with_timezone(&Utc) {
            return Err(lt_crypto::CryptoError::InvitationInvalid.into());
        }
        let used_key = format!("sync_invite_used:{}", inv.nonce_b64);
        if self.vault.meta_get(&used_key)?.is_some() {
            return Err(lt_crypto::CryptoError::InvitationInvalid.into());
        }
        let mut m = load_membership(self.vault)?;
        if m.role(&self.me_pub.device_id) != Some(Role::Owner) {
            return Err(SyncError::Rejected("only an owner device can approve".into()));
        }
        let add = sign_member_event(self.me, &self.me_pub, &self.vault_id, MemberChange::Add { device: joiner.clone(), role });
        m.apply(&add)?;
        let grant = lt_crypto::grant_key(&self.epoch_key, self.me, &self.me_pub, joiner)?;
        let rekey = sign_member_event(self.me, &self.me_pub, &self.vault_id, MemberChange::Rekey { epoch: m.epoch, grants: vec![grant] });
        m.apply(&rekey)?;
        for ev in [&add, &rekey] {
            atomic_write(&self.dir(root).join("members").join(format!("{}.json", ev.id)), &serde_json::to_vec(ev)?)?;
        }
        save_membership(self.vault, &m)?;
        self.vault.meta_set(&used_key, "1")?;
        Ok(())
    }

    /// Remove a device. Its old copies can't be erased, but it can't read anything new.
    pub fn revoke(&mut self, root: &Path, device_id: &str) -> Result<VaultKey> {
        let mut m = load_membership(self.vault)?;
        if device_id == self.me_pub.device_id {
            return Err(SyncError::Rejected("can't remove this device from itself".into()));
        }
        let rv = sign_member_event(self.me, &self.me_pub, &self.vault_id, MemberChange::Revoke { device_id: device_id.into() });
        m.apply(&rv)?;
        let new_key = VaultKey::generate();
        let next = m.epoch + 1;
        let grants = m
            .devices
            .values()
            .filter(|d| !d.2 && d.0.device_id != self.me_pub.device_id)
            .map(|d| lt_crypto::grant_key(&new_key, self.me, &self.me_pub, &d.0))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let rk = sign_member_event(self.me, &self.me_pub, &self.vault_id, MemberChange::Rekey { epoch: next, grants });
        m.apply(&rk)?;
        for ev in [&rv, &rk] {
            atomic_write(&self.dir(root).join("members").join(format!("{}.json", ev.id)), &serde_json::to_vec(ev)?)?;
        }
        save_membership(self.vault, &m)?;
        let old = std::mem::replace(&mut self.epoch_key, new_key.clone());
        self.old_keys.insert(next - 1, old);
        Ok(new_key)
    }

    /// Read membership changes from the folder; pick up any key grant meant for us.
    pub fn pull_members(&mut self, root: &Path) -> Result<Vec<(u32, VaultKey)>> {
        let dir = self.dir(root).join("members");
        let mut evs: Vec<MemberEvent> = vec![];
        if dir.exists() {
            for e in fs::read_dir(&dir)? {
                let p = e?.path();
                if p.extension().is_some_and(|x| x == "json") {
                    if let Ok(ev) = serde_json::from_slice::<MemberEvent>(&fs::read(&p)?) {
                        if ev.vault_id == self.vault_id {
                            evs.push(ev);
                        }
                    }
                }
            }
        }
        evs.sort_by(|a, b| a.at.cmp(&b.at).then(a.id.cmp(&b.id)));
        let mut m = load_membership(self.vault)?;
        let mut new_keys = vec![];
        for ev in &evs {
            if m.apply(ev).is_err() {
                continue; // unauthorized change: ignored, never applied
            }
            if let MemberChange::Rekey { epoch, grants } = &ev.change {
                if let Some(g) = grants.iter().find(|g| g.to_device == self.me_pub.device_id) {
                    let approver = &m.devices[&ev.by].0;
                    let k = lt_crypto::accept_grant(g, self.me, approver)?;
                    new_keys.push((*epoch, k));
                }
            }
        }
        save_membership(self.vault, &m)?;
        Ok(new_keys)
    }

    /// Publish this device's new events (and their attachments) to the folder.
    pub fn push(&mut self, root: &Path) -> Result<usize> {
        let m = load_membership(self.vault)?;
        if !m.is_active(&self.me_pub.device_id) {
            return Err(SyncError::NotSetUp);
        }
        let cursor: i64 = self.vault.meta_get("sync_pushed_seq")?.and_then(|s| s.parse().ok()).unwrap_or(0);
        let mine: Vec<(i64, AuditEvent)> = self
            .vault
            .events_since(cursor)?
            .into_iter()
            .filter(|(_, e)| e.device_id == self.vault.device_id())
            .collect();
        let last_seq = self.vault.events_since(cursor)?.last().map(|(s, _)| *s).unwrap_or(cursor);
        let mut count = 0;
        for chunk in mine.chunks(CHUNK) {
            let mut sealed = vec![];
            for (_, ev) in chunk {
                if let Some(id) = document_id(&ev.command) {
                    self.push_blob(root, &id)?;
                }
                let pt = serde_json::to_vec(ev)?;
                sealed.push(lt_crypto::seal(&self.epoch_key, self.me, &self.vault_id, &self.me_pub.device_id, &ev.event_id, SCHEMA, m.epoch, ev.lamport, &pt)?);
            }
            let name = format!("{}.lre", lt_crypto::opaque_id());
            atomic_write(&self.dir(root).join("events").join(&self.me_pub.device_id).join(name), &serde_json::to_vec(&sealed)?)?;
            count += chunk.len();
        }
        self.vault.meta_set("sync_pushed_seq", &last_seq.to_string())?;
        self.vault.meta_set("last_sync", &Utc::now().to_rfc3339())?;
        Ok(count)
    }

    /// Opaque, stable across key epochs. Document ids are random and only appear inside sealed events.
    fn blob_name(&self, doc_id: &str) -> String {
        let mut h = Sha256::new();
        h.update(b"lifethrift/blob-name/v1");
        h.update(self.vault_id.as_bytes());
        h.update(doc_id.as_bytes());
        hex::encode(&h.finalize()[..16])
    }

    fn push_blob(&self, root: &Path, doc_id: &str) -> Result<()> {
        if let Some((sha, kind, name, mime, bytes)) = lt_capture::document_bytes(self.vault, doc_id)? {
            let meta = serde_json::json!({ "id": doc_id, "sha256": sha, "kind": kind, "file_name": name, "mime": mime });
            let mut payload = serde_json::to_vec(&meta)?;
            payload.push(0);
            payload.extend_from_slice(&bytes);
            let epoch = load_membership(self.vault)?.epoch;
            let mut sealed = epoch.to_be_bytes().to_vec();
            sealed.extend(lt_crypto::seal_blob(&self.epoch_key, doc_id, &payload)?);
            atomic_write(&self.dir(root).join("blobs").join(format!("{}.lrb", self.blob_name(doc_id))), &sealed)?;
        }
        Ok(())
    }

    fn key_for(&self, epoch: u32, current: u32) -> Option<&VaultKey> {
        if epoch == current { Some(&self.epoch_key) } else { self.old_keys.get(&epoch) }
    }

    /// Read other devices' events, verify, decrypt, and replay them in a fixed order.
    /// Returns (applied, conflicts, rejected).
    pub fn pull(&mut self, root: &Path) -> Result<(usize, usize, usize)> {
        for (epoch, k) in self.pull_members(root)? {
            let cur = load_membership(self.vault)?.epoch;
            if epoch >= cur {
                let old = std::mem::replace(&mut self.epoch_key, k);
                self.old_keys.insert(epoch.saturating_sub(1), old);
            } else {
                self.old_keys.insert(epoch, k);
            }
        }
        let m = load_membership(self.vault)?;
        let seen: HashSet<String> = self
            .vault
            .meta_get("sync_seen_files")?
            .map(|s| serde_json::from_str(&s).unwrap_or_default())
            .unwrap_or_default();
        let mut new_seen = seen.clone();
        let mut incoming: Vec<AuditEvent> = vec![];
        let mut rejected = 0;
        let events_dir = self.dir(root).join("events");
        if events_dir.exists() {
            for dev in fs::read_dir(&events_dir)? {
                let dev = dev?.path();
                let dev_id = dev.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if dev_id == self.me_pub.device_id || !dev.is_dir() {
                    continue;
                }
                for f in fs::read_dir(&dev)? {
                    let p = f?.path();
                    let key = format!("{dev_id}/{}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
                    if seen.contains(&key) || p.extension().map_or(true, |x| x != "lre") {
                        continue;
                    }
                    let envs: Vec<Envelope> = match serde_json::from_slice(&fs::read(&p)?) {
                        Ok(e) => e,
                        Err(_) => {
                            rejected += 1;
                            continue;
                        }
                    };
                    let mut chunk_ok = true;
                    for env in envs {
                        // Viewers and removed devices can't write.
                        let Some((sender, role, revoked)) = m.devices.get(&env.device_id) else {
                            rejected += 1;
                            continue;
                        };
                        if *role == Role::Viewer || (*revoked && env.epoch >= m.epoch) {
                            rejected += 1;
                            continue;
                        }
                        let Some(k) = self.key_for(env.epoch, m.epoch) else {
                            chunk_ok = false; // key grant not here yet; retry later
                            continue;
                        };
                        match lt_crypto::open(k, &env, sender, &self.vault_id) {
                            Ok(pt) => match serde_json::from_slice::<AuditEvent>(&pt) {
                                // The signed header and the sealed event must name the same device.
                                Ok(ev) if ev.device_id == env.device_id && ev.event_id == env.event_id => incoming.push(ev),
                                _ => rejected += 1,
                            },
                            Err(_) => rejected += 1,
                        }
                    }
                    if chunk_ok {
                        new_seen.insert(key);
                    }
                }
            }
        }
        // Deterministic order on every device.
        incoming.sort_by(|a, b| a.lamport.cmp(&b.lamport).then(a.device_id.cmp(&b.device_id)).then(a.event_id.cmp(&b.event_id)));
        let (mut applied, mut conflicts) = (0, 0);
        // Changes this device couldn't apply are kept in a list you can see (Vault → Safety),
        // never dropped without a word.
        let mut refused: Vec<serde_json::Value> = self.vault.meta_get("sync_refused")?.and_then(|x| serde_json::from_str(&x).ok()).unwrap_or_default();
        for ev in incoming {
            let doc = document_id(&ev.command);
            let what = ev.command.name().to_string();
            let (eid, dev, at) = (ev.event_id.clone(), ev.device_id.clone(), ev.at.clone());
            match self.vault.apply_remote(ev) {
                Ok(o) => {
                    if o.message.as_deref().is_some_and(|s| s.starts_with("conflict")) {
                        conflicts += 1;
                    }
                    applied += 1;
                }
                Err(e) => {
                    rejected += 1;
                    refused.push(serde_json::json!({ "event_id": eid, "device": dev, "at": at, "what": what, "why": e.to_string() }));
                }
            }
            if let Some(id) = doc {
                let _ = self.pull_blob(root, &id);
            }
        }
        let keep = refused.len().saturating_sub(200);
        self.vault.meta_set("sync_refused", &serde_json::to_string(&refused[keep..])?)?;
        self.vault.meta_set("sync_seen_files", &serde_json::to_string(&new_seen)?)?;
        self.vault.meta_set("last_sync", &Utc::now().to_rfc3339())?;
        Ok((applied, conflicts, rejected))
    }

    fn pull_blob(&mut self, root: &Path, doc_id: &str) -> Result<()> {
        let p = self.dir(root).join("blobs").join(format!("{}.lrb", self.blob_name(doc_id)));
        let file = fs::read(p)?;
        if file.len() < 4 {
            return Err(SyncError::Rejected("bad blob".into()));
        }
        let epoch = u32::from_be_bytes([file[0], file[1], file[2], file[3]]);
        let cur = load_membership(self.vault)?.epoch;
        let key = self.key_for(epoch, cur).ok_or(SyncError::Rejected("no key for blob yet".into()))?;
        let payload = lt_crypto::open_blob(key, doc_id, &file[4..])?;
        let split = payload.iter().position(|b| *b == 0).ok_or(SyncError::Rejected("bad blob".into()))?;
        let meta: serde_json::Value = serde_json::from_slice(&payload[..split])?;
        lt_capture::attach_synced_document(
            self.vault,
            doc_id,
            meta["sha256"].as_str().unwrap_or(""),
            meta["kind"].as_str().unwrap_or("other"),
            meta["file_name"].as_str(),
            meta["mime"].as_str(),
            &payload[split + 1..],
        )?;
        Ok(())
    }
}

fn rand_fill(buf: &mut [u8]) {
    let k = VaultKey::generate();
    let n = buf.len().min(32);
    buf[..n].copy_from_slice(&k.0[..n]);
}

/// Portable package: the whole sync folder for this vault as one file, for USB,
/// share sheet or any file-transfer app. Import unpacks it into a folder and runs `pull`.
pub fn export_package(root: &Path, vault_id: &str) -> Result<Vec<u8>> {
    let base = root.join(vault_id);
    let mut files: BTreeMap<String, String> = BTreeMap::new();
    for sub in ["members", "events", "blobs"] {
        walk(&base.join(sub), &base, &mut files)?;
    }
    Ok(serde_json::to_vec(&serde_json::json!({ "format": "lifethrift-package/1", "vault_id": vault_id, "files": files }))?)
}

fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<String, String>) -> Result<()> {
    use base64::Engine as _;
    if !dir.exists() {
        return Ok(());
    }
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.is_dir() {
            walk(&p, base, out)?;
        } else if !p.extension().is_some_and(|x| x == "tmp") {
            let rel = p.strip_prefix(base).map_err(|_| SyncError::Rejected("path".into()))?.to_string_lossy().replace('\\', "/");
            out.insert(rel, base64::engine::general_purpose::STANDARD.encode(fs::read(&p)?));
        }
    }
    Ok(())
}

/// Unpack safely: only known sub-folders, no "..", no absolute paths.
pub fn import_package(bytes: &[u8], root: &Path) -> Result<String> {
    use base64::Engine as _;
    if bytes.len() > 2 * 1024 * 1024 * 1024 {
        return Err(SyncError::Rejected("package too large".into()));
    }
    let v: serde_json::Value = serde_json::from_slice(bytes)?;
    if v["format"] != "lifethrift-package/1" {
        return Err(SyncError::Rejected("not a LifeThrift package".into()));
    }
    let vault_id = v["vault_id"].as_str().ok_or(SyncError::Rejected("no vault id".into()))?.to_string();
    if !vault_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(SyncError::Rejected("bad vault id".into()));
    }
    let files = v["files"].as_object().ok_or(SyncError::Rejected("no files".into()))?;
    for (rel, data) in files {
        let parts: Vec<&str> = rel.split('/').collect();
        let ok_top = matches!(parts.first(), Some(&"members") | Some(&"events") | Some(&"blobs"));
        let ok_parts = parts.iter().all(|p| !p.is_empty() && *p != ".." && *p != "." && !p.contains(':') && !p.contains('\\'));
        if !ok_top || !ok_parts || parts.len() > 3 {
            return Err(SyncError::Rejected(format!("unsafe path in package: {rel}")));
        }
        let dest = root.join(&vault_id).join(rel);
        if dest.exists() {
            continue; // immutable objects: never overwrite
        }
        let bytes = base64::engine::general_purpose::STANDARD.decode(data.as_str().unwrap_or("")).map_err(|_| SyncError::Rejected("bad file data".into()))?;
        atomic_write(&dest, &bytes)?;
    }
    Ok(vault_id)
}
