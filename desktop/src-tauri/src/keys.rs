//! Key file next to the vault. Holds only wrapped (encrypted) keys:
//! the vault key wrapped by your passphrase and by your recovery secret, and this
//! device's private key sealed under the vault key. Nothing here opens the vault alone.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use lt_crypto::{DeviceIdentity, VaultKey, WrappedKey};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyFile {
    pub format: String,
    pub vault_id: String,
    pub device_name: String,
    pub device_id: String,
    pub passphrase: WrappedKey,
    pub recovery: WrappedKey,
    /// Device identity (signing + agreement keys), sealed with the vault key.
    pub device_sealed_b64: String,
}

pub const FILE: &str = "keys.json";
pub const DB: &str = "vault.ltdb";

pub fn path(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

pub fn load(dir: &Path) -> Result<Option<KeyFile>, String> {
    let p = path(dir);
    if !p.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map(Some).map_err(|e| format!("key file damaged: {e}"))
}

pub fn save(dir: &Path, k: &KeyFile) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join("keys.json.tmp");
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        f.write_all(&serde_json::to_vec_pretty(k).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        // On disk before it replaces the old file: a power cut can't leave an empty keys.json.
        f.sync_all().map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path(dir)).map_err(|e| e.to_string())
}

pub fn seal_device(vk: &VaultKey, id: &DeviceIdentity) -> Result<String, String> {
    Ok(B64.encode(lt_crypto::seal_blob(vk, "device-identity", &id.to_bytes()).map_err(|e| e.to_string())?))
}

pub fn open_device(vk: &VaultKey, sealed_b64: &str) -> Result<DeviceIdentity, String> {
    let sealed = B64.decode(sealed_b64).map_err(|e| e.to_string())?;
    let bytes = lt_crypto::open_blob(vk, "device-identity", &sealed).map_err(|e| e.to_string())?;
    DeviceIdentity::from_bytes(&bytes).map_err(|e| e.to_string())
}

/// The head of the vault's history, also kept in the OS credential store (see session::check_os_copy): hashes and
/// a count only, signed with the vault key; nothing about what is in the vault.
pub mod history {
    const SERVICE: &str = "LifeThrift history";

    pub fn store(vault_id: &str, body: &str) {
        if let Ok(e) = keyring::Entry::new(SERVICE, vault_id) {
            if e.get_password().ok().as_deref() != Some(body) {
                let _ = e.set_password(body);
            }
        }
    }

    pub fn load(vault_id: &str) -> Option<String> {
        keyring::Entry::new(SERVICE, vault_id).ok()?.get_password().ok()
    }
}

/// Optional "Remember on this PC": the vault key in the OS credential store
/// (Windows Credential Manager / macOS Keychain). Off by default.
pub mod remember {
    use super::*;
    const SERVICE: &str = "LifeThrift";

    fn entry(vault_id: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, vault_id).map_err(|e| e.to_string())
    }

    pub fn store(vault_id: &str, vk: &VaultKey) -> Result<(), String> {
        // Every copy of the key in text is wiped once used.
        let hex = zeroize::Zeroizing::new(hex_encode(&vk.0));
        entry(vault_id)?.set_password(&hex).map_err(|e| e.to_string())
    }

    pub fn load(vault_id: &str) -> Option<VaultKey> {
        let s = zeroize::Zeroizing::new(entry(vault_id).ok()?.get_password().ok()?);
        let b = zeroize::Zeroizing::new(hex_decode(&s)?);
        Some(VaultKey(b.as_slice().try_into().ok()?))
    }

    pub fn forget(vault_id: &str) {
        if let Ok(e) = entry(vault_id) {
            let _ = e.delete_credential();
        }
    }

    fn hex_encode(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    fn hex_decode(s: &str) -> Option<Vec<u8>> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
    }
}
