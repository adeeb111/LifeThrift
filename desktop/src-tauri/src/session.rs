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
    ]
}

fn open(dir: &Path, vk: &VaultKey, k: &KeyFile) -> Result<Vault, String> {
    Vault::open(&dir.join(keys::DB), &vk.0, &k.device_id, features()).map_err(|e| match e {
        lt_core::CoreError::Locked => "couldn't open the vault with that key".to_string(),
        other => other.to_string(),
    })
}

/// First run: make the vault, wrap its key twice, return the recovery secret (shown once).
pub fn create(dir: &Path, passphrase: &str, device_name: &str) -> Result<(Session, String), String> {
    if passphrase.chars().count() < 10 {
        return Err("use at least 10 characters".into());
    }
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
    Ok((Session { vault, vk, keys: k, device, data_dir: dir.to_path_buf() }, recovery.to_string()))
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
    add_tax_categories(&mut vault).map_err(|e| e.to_string())?;
    Ok(Session { vault, vk, keys: k, device, data_dir: dir.to_path_buf() })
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
        return Err("use at least 10 characters".into());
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
