//! An unlocked vault and everything that needs the vault key. Lock = drop it all.

use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lt_core::{Account, AccountKind, CoreCmd, Currency, Feature, Money, Vault};
use lt_crypto::{DeviceIdentity, DevicePublic, VaultKey};
use tauri::{AppHandle, Emitter, Manager};

use crate::keys::{self, KeyFile};
use crate::AppState;

pub struct Session {
    pub vault: Vault,
    pub vk: VaultKey,
    pub keys: KeyFile,
    pub device: DeviceIdentity,
    pub data_dir: PathBuf,
    /// Set on unlock when the audit trail doesn't match its chain or the saved head.
    pub audit_warning: Option<String>,
}

impl Session {
    pub fn device_public(&self) -> DevicePublic {
        self.device.public(&self.keys.device_name)
    }
}

/// Every feature the desktop ships, in dependency order. A new feature = one line here.
pub fn features() -> Vec<Arc<dyn Feature>> {
    vec![
        Arc::new(lt_money::MoneyFeature),
        Arc::new(lt_capture::CaptureFeature),
        Arc::new(lt_invest::InvestFeature),
        Arc::new(lt_household::HouseholdFeature),
        Arc::new(lt_radar::RadarFeature),
        Arc::new(lt_tax::TaxFeature),
        Arc::new(lt_sim::store::PlanFeature),
        Arc::new(lt_invoice::InvoiceFeature),
        Arc::new(lt_desk::DeskFeature),
        Arc::new(lt_ask::AskFeature),
    ]
}

fn open(dir: &Path, vk: &VaultKey, k: &KeyFile) -> Result<Vault, String> {
    Vault::open(&dir.join(keys::DB), &vk.0, &k.device_id, features()).map_err(|e| match e {
        lt_core::CoreError::Locked => "couldn't open the vault with that key".to_string(),
        other => other.to_string(),
    })
}

/// One create at a time. `api` is async, so a second click during the few seconds a create takes used to run a second
/// create beside the first: it got past "no vault yet", failed to open the first one's database, and its undo deleted
/// the first one's keys.json, leaving a vault nothing could open (test day, issue 7).
static CREATING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// First run: make the vault, wrap its key twice, return the recovery secret (shown once).
pub fn create(dir: &Path, passphrase: &str, device_name: &str) -> Result<(Session, String), String> {
    if passphrase.chars().count() < 10 {
        return Err("Use at least 10 characters.".into());
    }
    let _one = match CREATING.try_lock() {
        Ok(g) => g,
        Err(std::sync::TryLockError::WouldBlock) => return Err("Already making the vault.".into()),
        Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
    };
    if keys::load(dir)?.is_some() || dir.join(keys::DB).exists() {
        return Err("a vault already exists on this PC".into());
    }
    let vk = VaultKey::generate();
    let device = DeviceIdentity::generate();
    let pubk = device.public(device_name);
    let recovery = lt_crypto::new_recovery_secret();
    let k = KeyFile {
        format: "lifethrift-keys/1".into(),
        vault_id: lt_crypto::opaque_id(),
        device_name: device_name.into(),
        device_id: pubk.device_id.clone(),
        passphrase: lt_crypto::wrap(&vk, passphrase.as_bytes(), "passphrase").map_err(|e| e.to_string())?,
        recovery: lt_crypto::wrap(&vk, recovery.as_bytes(), "recovery").map_err(|e| e.to_string())?,
        device_sealed_b64: keys::seal_device(&vk, &device)?,
    };
    // If anything fails half way, leave nothing behind: a database without its keys
    // would block making a new vault and could never be opened.
    let undo = |e: String| {
        let _ = std::fs::remove_file(dir.join(keys::FILE));
        for ext in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(dir.join(format!("{}{ext}", keys::DB)));
        }
        e
    };
    let mut vault = open(dir, &vk, &k).map_err(undo)?;
    if let Err(e) = keys::save(dir, &k).and_then(|_| seed(&mut vault).map_err(|e| e.to_string())) {
        drop(vault);
        return Err(undo(e));
    }
    // Never report a vault made unless its keys are on disk and are this vault's.
    match keys::load(dir) {
        Ok(Some(saved)) if saved.vault_id == k.vault_id => {}
        _ => {
            drop(vault);
            return Err(undo("The vault's key file couldn't be saved. Nothing was kept; try again.".into()));
        }
    }
    let s = Session { vault, vk, keys: k, device, data_dir: dir.to_path_buf(), audit_warning: None };
    // A new vault starts a new saved copy (an old one left in this folder would raise a false alarm).
    save_anchor(&s);
    apply_online(&s.vault);
    Ok((s, recovery.to_string()))
}

/// Categories the tax summary reads, added to vaults made before they existed.
fn add_tax_categories(v: &mut Vault) -> lt_core::Result<()> {
    for (kind, name) in [("income", "Interest"), ("expense", "Donations"), ("expense", "Childcare")] {
        let id = format!("cat-{}", name.to_lowercase());
        let has: bool = v.conn().query_row("SELECT COUNT(*)>0 FROM category WHERE id=?1 OR name=?2", rusqlite::params![id, name], |r| r.get(0))?;
        if !has {
            v.execute(CoreCmd::CreateCategory { id, name: name.into(), parent_id: None, kind: kind.into() }.into_command())?;
        }
    }
    Ok(())
}

/// Starter categories, a cash account, starter alert rules.
fn seed(v: &mut Vault) -> lt_core::Result<()> {
    let cats = [
        ("income", &["Salary", "Interest", "Other income"][..]),
        ("expense", &["Groceries", "Rent / mortgage", "Utilities", "Internet & phone", "Transport", "Car", "Insurance", "Eating out", "Shopping", "Health", "Donations", "Childcare", "Subscriptions", "Travel", "Gifts & family", "Sending money home", "Loan payments", "Fees", "Other"][..]),
        ("transfer", &["Transfer", "Card payment", "Investing"][..]),
    ];
    for (kind, names) in cats {
        for n in names {
            v.execute(CoreCmd::CreateCategory { id: format!("cat-{}", n.to_lowercase().replace([' ', '/', '&'], "")), name: n.to_string(), parent_id: None, kind: kind.into() }.into_command())?;
        }
    }
    let today = chrono::Local::now().date_naive();
    v.execute(
        CoreCmd::CreateAccount {
            account: Account { id: lt_core::new_id(), name: "Cash".into(), institution: None, kind: AccountKind::Cash, currency: Currency::CAD, opening: Money::zero(Currency::CAD), opening_date: today },
        }
        .into_command(),
    )?;
    lt_radar::install_starter_rules(v)
}

pub enum Unlock<'a> {
    Passphrase(&'a str),
    Recovery(&'a str),
    Remembered,
}

pub fn unlock(dir: &Path, how: Unlock) -> Result<Session, String> {
    let k = keys::load(dir)?.ok_or("no vault on this PC yet")?;
    let vk = match how {
        Unlock::Passphrase(p) => lt_crypto::unwrap(&k.passphrase, p.as_bytes()).map_err(|_| "wrong passphrase".to_string())?,
        Unlock::Recovery(r) => lt_crypto::unwrap(&k.recovery, lt_crypto::normalize_recovery(r).as_bytes()).map_err(|_| "wrong recovery secret".to_string())?,
        Unlock::Remembered => keys::remember::load(&k.vault_id).ok_or("not remembered on this PC")?,
    };
    let device = keys::open_device(&vk, &k.device_sealed_b64)?;
    let mut vault = open(dir, &vk, &k)?;
    apply_online(&vault);
    let audit_warning = check_anchor(dir, &vault, &vk).or_else(|| check_os_copy(&vault, &vk, keys::history::load(&k.vault_id).as_deref()));
    add_tax_categories(&mut vault).map_err(|e| e.to_string())?;
    let s = Session { vault, vk, keys: k, device, data_dir: dir.to_path_buf(), audit_warning };
    save_anchor(&s);
    Ok(s)
}

/// This PC's Online services switches (IDEA-014). Missing = on (each still needs a step from you).
pub fn apply_online(vault: &Vault) {
    let saved: serde_json::Value = vault.meta_get("online_services").ok().flatten().and_then(|x| serde_json::from_str(&x).ok()).unwrap_or_default();
    for svc in lt_quotes::online::Service::ALL {
        lt_quotes::online::set(svc, saved[svc.key()].as_bool().unwrap_or(true));
    }
}

// --- Audit head anchor (IDEA-011) ---
// The chain inside the vault shows edits; a copy of its head kept outside the
// vault shows a cut-off end (events removed from the tail). The copy is signed with
// a key from the vault key, so it can't be swapped without the key. Hashes only: the
// file says nothing about what's in the vault.

fn anchor_path(dir: &Path) -> PathBuf {
    dir.join("audit-head.json")
}

fn anchor_mac(vk: &VaultKey, count: i64, head: &str) -> String {
    lt_crypto::vault_mac(vk, "audit-head", format!("{count}|{head}").as_bytes())
}

/// What's wrong with the audit trail, if anything, compared with the saved head.
/// A break you already looked at ("I've checked it") isn't raised again.
pub fn check_anchor(dir: &Path, vault: &Vault, vk: &VaultKey) -> Option<String> {
    let check = match vault.check_audit() {
        Ok(c) => c,
        Err(e) => return Some(format!("couldn't check the history: {e}")),
    };
    let accepted: i64 = vault.meta_get("audit_accepted_through").ok().flatten().and_then(|x| x.parse().ok()).unwrap_or(0);
    if let Some(at) = check.broken_at.filter(|at| *at > accepted) {
        return Some(format!("history entry {at} was changed or removed"));
    }
    let raw = std::fs::read(anchor_path(dir)).ok();
    let Some(raw) = raw else {
        // Never saved yet (first unlock after this update): nothing to compare. Saved before: someone removed it.
        return vault.meta_get("audit_anchor").ok().flatten().map(|_| "the copy of your history kept on this PC is missing".to_string());
    };
    let saved: serde_json::Value = serde_json::from_slice(&raw).unwrap_or_default();
    let (Some(count), Some(head), Some(mac)) = (saved["count"].as_i64(), saved["head"].as_str(), saved["mac"].as_str()) else {
        return Some("the copy of your history kept on this PC is damaged".into());
    };
    if mac != anchor_mac(vk, count, head) {
        return Some("the copy of your history kept on this PC was replaced".into());
    }
    if check.count < count {
        return Some(format!("history is shorter than last time ({} of {count} entries)", check.count));
    }
    match vault.audit_head_at(count) {
        Ok(Some(h)) if h == head => None,
        Ok(_) => Some("history doesn't match the copy saved on this PC".into()),
        Err(e) => Some(format!("couldn't check the history: {e}")),
    }
}

/// The same head is also kept in Windows' own credential store, outside the vault folder. Copying back an older
/// vault folder (File History, OneDrive versions, a copied backup of the folder) brings back an older vault *and*
/// its older audit-head.json, which agree; this copy doesn't go back with them, so the roll-back shows.
/// No copy there (first unlock after this update, another Windows account): nothing to compare.
pub fn check_os_copy(vault: &Vault, vk: &VaultKey, saved: Option<&str>) -> Option<String> {
    let saved: serde_json::Value = serde_json::from_str(saved?).unwrap_or_default();
    let (Some(count), Some(head), Some(mac)) = (saved["count"].as_i64(), saved["head"].as_str(), saved["mac"].as_str()) else {
        return Some("the copy of your history kept by Windows is damaged".into());
    };
    if mac != anchor_mac(vk, count, head) {
        return Some("the copy of your history kept by Windows was replaced".into());
    }
    // The last stored link is enough: check_anchor has just walked the whole chain.
    let now = match vault.audit_tip() {
        Ok((count, _)) => count,
        Err(e) => return Some(format!("couldn't check the history: {e}")),
    };
    if now < count {
        return Some(format!("this is an older copy of your vault ({now} of {count} history entries)"));
    }
    match vault.audit_head_at(count) {
        Ok(Some(h)) if h == head => None,
        Ok(_) => Some("this isn't the vault last opened here: its history doesn't match".into()),
        Err(e) => Some(format!("couldn't check the history: {e}")),
    }
}

/// Saves the current head, unless a warning is still open (saving would hide it).
pub fn save_anchor(s: &Session) {
    if s.audit_warning.is_some() {
        return;
    }
    // Cheap: the last stored link. The full walk of the chain runs on unlock.
    let Ok((count, head)) = s.vault.audit_tip() else { return };
    let path = anchor_path(&s.data_dir);
    let body = json!({ "count": count, "head": head, "mac": anchor_mac(&s.vk, count, &head) }).to_string();
    // Windows' copy first: after a roll-back the folder's own copy already matches (it came back with the vault),
    // and "I've checked it" must still move Windows' copy to here.
    keys::history::store(&s.keys.vault_id, &body);
    if std::fs::read_to_string(&path).ok().as_deref() == Some(body.as_str()) {
        return;
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, body).is_ok() && std::fs::rename(&tmp, &path).is_ok() {
        let _ = s.vault.meta_set("audit_anchor", "1");
    }
}

/// "I've checked it": breaks up to now stop warning, and the saved copy starts again from here.
pub fn accept_audit(s: &mut Session) {
    if let Ok(c) = s.vault.check_audit() {
        if let Some(at) = c.broken_at {
            let last: i64 = s.vault.conn().query_row("SELECT COALESCE(MAX(seq),0) FROM audit_event", [], |r| r.get(0)).unwrap_or(at);
            let _ = s.vault.meta_set("audit_accepted_through", &last.to_string());
        }
    }
    s.audit_warning = None;
    save_anchor(s);
}

/// After a restore the old copy belongs to the old vault: start a new one, keeping any
/// warning about the restored history itself.
pub fn fresh_anchor(s: &mut Session) {
    let broken = s.vault.check_audit().ok().and_then(|c| c.broken_at);
    s.audit_warning = broken.map(|at| format!("history entry {at} was changed or removed"));
    save_anchor(s);
}

/// New passphrase (needs the vault open). The recovery secret stays the same.
/// `current` is the passphrase now in use, or the recovery secret (for someone who forgot it):
/// an unlocked or remembered PC alone isn't enough to take over the vault.
pub fn change_passphrase(s: &mut Session, current: &str, new: &str) -> Result<(), String> {
    let ok = lt_crypto::unwrap(&s.keys.passphrase, current.as_bytes()).is_ok()
        || lt_crypto::unwrap(&s.keys.recovery, lt_crypto::normalize_recovery(current).as_bytes()).is_ok();
    if !ok {
        return Err("that isn't your current passphrase or recovery secret".into());
    }
    if new.chars().count() < 10 {
        return Err("Use at least 10 characters.".into());
    }
    s.keys.passphrase = lt_crypto::wrap(&s.vk, new.as_bytes(), "passphrase").map_err(|e| e.to_string())?;
    keys::save(&s.data_dir, &s.keys)
}

/// Looks in the folder the person picked (say Downloads) every 30 s for new
/// statements, exports and receipts, and tells the UI. Nothing is imported
/// without a click. Device-local: the folder isn't synced.
pub fn start_folder_watch(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(30));
        watch_downloads_for_email(&app);
        let state = app.state::<AppState>();
        if let Some(s) = state.session.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            save_anchor(s);
        }
        let from_phone = crate::phone::cycle(&state);
        if from_phone > 0 {
            let _ = app.emit("phone", from_phone);
        }
        let (dir, since, mut seen) = {
            let guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
            let Some(s) = guard.as_ref() else { continue };
            let Some(dir) = s.vault.meta_get("watch_folder").ok().flatten().filter(|d| !d.is_empty()) else { continue };
            let since: i64 = s.vault.meta_get("watch_since").ok().flatten().and_then(|x| x.parse().ok()).unwrap_or(0);
            let seen: Vec<String> = s.vault.meta_get("watch_seen").ok().flatten().and_then(|x| serde_json::from_str(&x).ok()).unwrap_or_default();
            (dir, since, seen)
        };
        let same_as_downloads = {
            use tauri::Manager;
            app.path().download_dir().ok().and_then(|d| std::fs::canonicalize(d).ok()) == std::fs::canonicalize(&dir).ok()
        };
        let emails_on = {
            let guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
            guard.as_ref().is_some_and(|s| s.vault.meta_get("watch_downloads").ok().flatten().as_deref() == Some("1"))
        };
        let Ok(list) = std::fs::read_dir(&dir) else { continue };
        let mut new = vec![];
        for e in list.flatten() {
            let p = e.path();
            let Ok(meta) = e.metadata() else { continue };
            let modified = meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
            let name = format!("{}|{}|{}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), modified, meta.len());
            // Skip half-downloaded files and anything older than when watching started.
            if !meta.is_file() || modified < since || p.extension().is_some_and(|x| x == "crdownload" || x == "part") || p.file_name().is_some_and(|f| f.to_string_lossy().starts_with('.')) || seen.contains(&name) {
                continue;
            }
            if std::time::SystemTime::now().duration_since(meta.modified().unwrap_or(std::time::UNIX_EPOCH)).map(|d| d.as_secs() < 5).unwrap_or(true) {
                continue;
            }
            let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
            if emails_on && same_as_downloads && (ext == "eml" || ext == "msg") {
                seen.push(name);
                continue; // the email switch handles these
            }
            let c = crate::api::classify(&p);
            seen.push(name);
            if c["kind"] != "unknown" && c["kind"] != "backup" {
                new.push(json!({ "path": p.to_string_lossy(), "kind": c["kind"], "guess": c["guess"] }));
            }
        }
        if seen.len() > 1000 {
            seen.drain(..seen.len() - 1000);
        }
        {
            let guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(s) = guard.as_ref() {
                let _ = s.vault.meta_set("watch_seen", &serde_json::to_string(&seen).unwrap_or_default());
            }
        }
        if !new.is_empty() {
            let _ = app.emit("inbox", &new);
        }
    });
}

/// Emails saved from a mail app ("Download message" in Gmail, "Download" in
/// Outlook.com, a classic-Outlook drag to the desktop's Downloads) are imported
/// on their own. Only .eml/.msg, only ones saved after it was switched on.
/// Off by default: meta watch_downloads must be "1".
fn watch_downloads_for_email(app: &AppHandle) {
    use tauri::Manager;
    let Ok(dir) = app.path().download_dir() else { return };
    let state = app.state::<AppState>();
    let (since, mut seen) = {
        let guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
        let Some(s) = guard.as_ref() else { return };
        // Off unless the person switched it on (Vault page).
        if s.vault.meta_get("watch_downloads").ok().flatten().as_deref() != Some("1") {
            return;
        }
        let since = match s.vault.meta_get("dl_since").ok().flatten().and_then(|x| x.parse::<i64>().ok()) {
            Some(x) => x,
            None => {
                // First run: start from now, never sweep up old downloads.
                let now = chrono::Utc::now().timestamp();
                let _ = s.vault.meta_set("dl_since", &now.to_string());
                now
            }
        };
        let seen: Vec<String> = s.vault.meta_get("dl_seen").ok().flatten().and_then(|x| serde_json::from_str(&x).ok()).unwrap_or_default();
        (since, seen)
    };
    let Ok(list) = std::fs::read_dir(&dir) else { return };
    let mut new = vec![];
    for e in list.flatten() {
        let p = e.path();
        let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ext != "eml" && ext != "msg" {
            continue;
        }
        let Ok(meta) = e.metadata() else { continue };
        let modified = meta.modified().ok().and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
        let name = format!("{}|{}|{}", p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), modified, meta.len());
        if !meta.is_file() || modified < since || seen.contains(&name) || chrono::Utc::now().timestamp() - modified < 3 {
            continue;
        }
        seen.push(name);
        new.push(p.to_string_lossy().to_string());
    }
    if new.is_empty() {
        return;
    }
    if seen.len() > 1000 {
        seen.drain(..seen.len() - 1000);
    }
    {
        let guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = guard.as_ref() {
            let _ = s.vault.meta_set("dl_seen", &serde_json::to_string(&seen).unwrap_or_default());
        }
    }
    let _ = app.emit("inbox_email", &new);
}

/// Keeps watched and held symbols priced while the app is open. Exchange-aware:
/// asks only when a market is open (or once after it closes), inside free-plan limits.
pub fn start_quote_loop(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
        let state = app.state::<AppState>();
        let plan = {
            let guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
            let Some(s) = guard.as_ref() else { continue };
            if !s.vault.enabled(lt_invest::KEY).unwrap_or(false) {
                continue;
            }
            let keys = crate::api::quote_keys(&s.vault);
            if keys.is_empty() {
                continue;
            }
            let syms = lt_invest::symbols_to_price(&s.vault).unwrap_or_default();
            let pace: lt_quotes::Pace = s.vault.meta_get("quote_pace").ok().flatten().and_then(|p| serde_json::from_str(&p).ok()).unwrap_or_default();
            (keys, syms, pace)
        };
        let (keys, syms, pace) = plan;
        let names: Vec<String> = syms.iter().map(|s| s.1.clone()).collect();
        // Network calls happen without holding the vault lock.
        let (quotes, _problems) = {
            let mut pacer = state.pacer.lock().unwrap_or_else(|e| e.into_inner());
            lt_quotes::refresh(&names, &keys, &pace, &mut pacer, chrono::Utc::now())
        };
        if quotes.is_empty() {
            continue;
        }
        let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(s) = guard.as_mut() {
            let n = crate::api::record_quotes(s, &syms, &quotes);
            let local_hour = chrono::Timelike::hour(&chrono::Local::now());
            let alerts = lt_radar::run(&mut s.vault, chrono::Utc::now(), chrono::Local::now().date_naive(), local_hour).unwrap_or_default();
            let _ = app.emit("quotes", n);
            if !alerts.is_empty() {
                let _ = app.emit("alerts", &alerts);
            }
        }
    });
}

#[cfg(test)]
mod anchor_tests {
    use super::*;

    #[test]
    fn saved_head_catches_a_cut_off_history() {
        let dir = std::env::temp_dir().join(format!("lt-anchor-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let vk = VaultKey::generate();
        let mut v = Vault::open_in_memory("dev-a", vec![]).unwrap();
        for i in 0..3 {
            v.execute(CoreCmd::CreateCategory { id: format!("c{i}"), name: format!("Cat {i}"), parent_id: None, kind: "expense".into() }.into_command()).unwrap();
        }
        assert_eq!(check_anchor(&dir, &v, &vk), None, "no saved head yet");
        let c = v.check_audit().unwrap();
        let put = |count: i64, head: &str| std::fs::write(anchor_path(&dir), json!({ "count": count, "head": head, "mac": anchor_mac(&vk, count, head) }).to_string()).unwrap();
        put(c.count, &c.head);
        assert_eq!(check_anchor(&dir, &v, &vk), None, "matches");
        v.execute(CoreCmd::CreateCategory { id: "c9".into(), name: "Later".into(), parent_id: None, kind: "expense".into() }.into_command()).unwrap();
        assert_eq!(check_anchor(&dir, &v, &vk), None, "newer events on top are fine");
        put(c.count + 50, &c.head);
        assert!(check_anchor(&dir, &v, &vk).unwrap().contains("shorter"));
        put(c.count, "0000");
        assert!(check_anchor(&dir, &v, &vk).unwrap().contains("doesn't match"));
        // Written without the vault key: caught.
        std::fs::write(anchor_path(&dir), json!({ "count": 1, "head": "x", "mac": "00" }).to_string()).unwrap();
        assert!(check_anchor(&dir, &v, &vk).unwrap().contains("replaced"));
        std::fs::write(anchor_path(&dir), "{}").unwrap();
        assert!(check_anchor(&dir, &v, &vk).unwrap().contains("damaged"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn windows_copy_catches_a_rolled_back_vault_folder() {
        let vk = VaultKey::generate();
        let mut v = Vault::open_in_memory("dev-a", vec![]).unwrap();
        for i in 0..3 {
            v.execute(CoreCmd::CreateCategory { id: format!("c{i}"), name: format!("Cat {i}"), parent_id: None, kind: "expense".into() }.into_command()).unwrap();
        }
        let c = v.check_audit().unwrap();
        let copy = |count: i64, head: &str| json!({ "count": count, "head": head, "mac": anchor_mac(&vk, count, head) }).to_string();
        assert_eq!(check_os_copy(&v, &vk, None), None, "no copy yet");
        assert_eq!(check_os_copy(&v, &vk, Some(&copy(c.count, &c.head))), None, "the same vault");
        // The vault folder went back to before 40 more changes: its own audit-head.json agrees, Windows' copy doesn't.
        assert!(check_os_copy(&v, &vk, Some(&copy(c.count + 40, "later"))).unwrap().contains("older copy"));
        assert!(check_os_copy(&v, &vk, Some(&copy(c.count, "0000"))).unwrap().contains("isn't the vault"));
        assert!(check_os_copy(&v, &vk, Some(r#"{"count":1,"head":"x","mac":"00"}"#)).unwrap().contains("replaced"));
        assert!(check_os_copy(&v, &vk, Some("{}")).unwrap().contains("damaged"));
    }
}
