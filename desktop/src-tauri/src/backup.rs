//! Encrypted backup file (.ltbackup): a small header with the wrapped keys,
//! then a SQLCipher copy of the vault. Restorable on a clean PC with the
//! recovery secret (or passphrase), fully offline.

use lt_crypto::VaultKey;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::Path;

use crate::keys::KeyFile;

const MAGIC: &[u8; 8] = b"LTBACK01";

#[derive(Serialize, Deserialize)]
struct Header {
    created_at: String,
    app_version: String,
    keys: KeyFile,
}

pub fn export(vault: &lt_core::Vault, keys: &KeyFile, vk: &VaultKey, dest: &Path) -> Result<(), String> {
    let tmp_db = dest.with_extension("tmpdb");
    let _ = std::fs::remove_file(&tmp_db);
    vault.export_encrypted_copy(&tmp_db, &vk.0).map_err(|e| e.to_string())?;
    let db = std::fs::read(&tmp_db).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&tmp_db);
    let header = serde_json::to_vec(&Header { created_at: chrono::Utc::now().to_rfc3339(), app_version: lt_core::APP_VERSION.into(), keys: keys.clone() }).map_err(|e| e.to_string())?;
    let tmp = dest.with_extension("partial");
    let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    f.write_all(MAGIC).and_then(|_| f.write_all(&(header.len() as u32).to_be_bytes())).and_then(|_| f.write_all(&header)).and_then(|_| f.write_all(&db)).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

#[allow(dead_code)]
pub struct Restored {
    pub keys: KeyFile,
    pub db: Vec<u8>,
    pub vk: VaultKey,
}

/// Unwrap with the recovery secret (or passphrase). Wrong secret fails safely; nothing is written.
pub fn read(src: &Path, secret: &str) -> Result<Restored, String> {
    let mut f = std::fs::File::open(src).map_err(|e| e.to_string())?;
    let mut magic = [0u8; 8];
    f.read_exact(&mut magic).map_err(|_| "not a LifeThrift backup".to_string())?;
    if &magic != MAGIC {
        return Err("not a LifeThrift backup".into());
    }
    let mut len = [0u8; 4];
    f.read_exact(&mut len).map_err(|e| e.to_string())?;
    let len = u32::from_be_bytes(len) as usize;
    if len > 1024 * 1024 {
        return Err("backup header too large".into());
    }
    let mut header = vec![0u8; len];
    f.read_exact(&mut header).map_err(|e| e.to_string())?;
    let h: Header = serde_json::from_slice(&header).map_err(|_| "backup header damaged".to_string())?;
    // A picked file that isn't a backup can be any size: read no more than a vault can be.
    const MAX_DB: u64 = 4 * 1024 * 1024 * 1024;
    let mut db = vec![];
    (&mut f).take(MAX_DB + 1).read_to_end(&mut db).map_err(|e| e.to_string())?;
    if db.len() as u64 > MAX_DB {
        return Err("this file is too large to be a LifeThrift backup".into());
    }
    let rec = lt_crypto::normalize_recovery(secret);
    let vk = lt_crypto::unwrap(&h.keys.recovery, rec.as_bytes())
        .or_else(|_| lt_crypto::unwrap(&h.keys.passphrase, secret.as_bytes()))
        .map_err(|_| "wrong recovery secret or passphrase".to_string())?;
    Ok(Restored { keys: h.keys, db, vk })
}
