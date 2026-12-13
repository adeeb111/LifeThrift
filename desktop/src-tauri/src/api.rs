//! The one IPC entry point. Each method is small: parse args, call a module, return JSON.
//! Errors come back as short plain sentences for the UI.

use chrono::{Datelike, Local, NaiveDate, Utc};
use lt_core::{Command, Currency, FxRate, Money, Vault};
use rust_decimal::prelude::*;
use serde_json::{json, Value};
use std::path::PathBuf;
use tauri::State;

use crate::session::{self, Session, Unlock};
use crate::{backup, keys, worker, AppState};

type R = Result<Value, String>;

fn s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn arg<'a>(a: &'a Value, k: &str) -> Result<&'a Value, String> {
    a.get(k).filter(|v| !v.is_null()).ok_or_else(|| format!("missing '{k}'"))
}

fn text<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    arg(a, k)?.as_str().ok_or_else(|| format!("'{k}' must be text"))
}

fn date(a: &Value, k: &str, default: NaiveDate) -> NaiveDate {
    a.get(k).and_then(|v| v.as_str()).and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).unwrap_or(default)
}

fn currency(a: &Value) -> Currency {
    a.get("currency").and_then(|c| c.as_str()).and_then(|c| Currency::new(c).ok()).unwrap_or(Currency::CAD)
}

pub(crate) fn base_currency(v: &Vault) -> Currency {
    v.meta_get("base_currency").ok().flatten().and_then(|c| Currency::new(&c).ok()).unwrap_or(Currency::CAD)
}

/// Device sync is off until it's rebuilt: today it would share the vault's own key with other
/// devices, a removed device could still write, and two key changes in one pull could lose events.
const SYNC_DISABLED: bool = true;

const IMPORTABLE: [&str; 17] = ["csv", "ofx", "qfx", "txt", "pdf", "png", "jpg", "jpeg", "heic", "webp", "tif", "tiff", "ltbackup", "qbo", "eml", "mbox", "msg"];

/// What a dropped or pasted file probably is, from its first bytes only (no parsing
/// here; the worker does that). "ask" = could be a statement or a receipt.
pub fn classify(path: &std::path::Path) -> Value {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "ltbackup" {
        return json!({ "kind": "backup" });
    }
    if !IMPORTABLE.contains(&ext.as_str()) {
        return json!({ "kind": "unknown", "why": format!(".{ext} files can't be imported") });
    }
    let mut head = vec![0u8; 64 * 1024];
    let n = std::fs::File::open(path).and_then(|mut f| std::io::Read::read(&mut f, &mut head)).unwrap_or(0);
    head.truncate(n);
    match lt_parsers::sniff(&head) {
        Ok(lt_parsers::FileKind::Csv) => {
            let first = String::from_utf8_lossy(&head).lines().next().unwrap_or("").to_lowercase();
            if first.contains("order id") && first.contains("order date") {
                return json!({ "kind": "amazon" });
            }
            let broker = ["symbol", "ticker", "quantity", "shares", "security"].iter().filter(|w| first.contains(*w)).count() >= 2;
            json!({ "kind": if broker { "broker" } else { "bank" } })
        }
        Ok(lt_parsers::FileKind::Ofx) => json!({ "kind": "bank" }),
        // Old Word/Excel files share Outlook's container format: only .msg counts.
        Ok(lt_parsers::FileKind::Email) if head.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) && ext != "msg" => json!({ "kind": "unknown", "why": "only Outlook .msg files of this kind can be imported" }),
        Ok(lt_parsers::FileKind::Email) => json!({ "kind": "email" }),
        Ok(_) => {
            // PDFs and pictures: a bank statement/app screenshot or a receipt.
            let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            let guess = if ["statement", "estatement", "stmt", "transactions", "activity"].iter().any(|w| name.contains(w)) {
                "bank"
            } else if ["receipt", "invoice", "bill", "memo"].iter().any(|w| name.contains(w)) {
                "receipt"
            } else {
                ""
            };
            json!({ "kind": "ask", "guess": guess })
        }
        Err(e) => json!({ "kind": "unknown", "why": e.to_string() }),
    }
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn to_json<T: serde::Serialize>(v: T) -> R {
    serde_json::to_value(v).map_err(s)
}

fn dir(state: &State<AppState>) -> Result<PathBuf, String> {
    state.data_dir.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or_else(|| "app folder not ready".into())
}

/// FX rates the user has fetched (Bank of Canada) or typed; kept in the vault.
pub(crate) fn rates(v: &Vault) -> Vec<FxRate> {
    v.meta_get("fx_rates").ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn quote_keys(v: &Vault) -> Vec<(lt_quotes::Provider, String)> {
    let mut out = vec![];
    for p in lt_quotes::Provider::ALL {
        if let Ok(Some(k)) = v.meta_get(&format!("quote_key:{}", serde_json::to_value(p).ok().and_then(|x| x.as_str().map(str::to_string)).unwrap_or_default())) {
            if !k.trim().is_empty() {
                out.push((p, k));
            }
        }
    }
    out
}

/// Store fetched quotes through commands (audited, synced) and 52-week info when given.
/// Delete pasted pictures older than `secs` from the hand-off folder.
pub fn clean_inbox(dir: &std::path::Path, secs: u64) {
    let Ok(list) = std::fs::read_dir(dir) else { return };
    for e in list.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|m| m.elapsed().ok()).is_some_and(|age| age.as_secs() > secs);
        if name.starts_with("pasted-") && old {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

pub fn record_quotes(s: &mut Session, syms: &[(String, String)], quotes: &[lt_quotes::Quote]) -> usize {
    let mut n = 0;
    for q in quotes {
      for (sid, _) in syms.iter().filter(|(_, sym)| *sym == q.symbol) {
        let cur: String = s.vault.conn().query_row("SELECT currency FROM security WHERE id=?1", [sid], |r| r.get(0)).unwrap_or_else(|_| "USD".into());
        let Ok(c) = Currency::new(&cur) else { continue };
        let Some(price) = Decimal::from_f64(q.price).and_then(|d| Money::from_decimal(d, c, lt_core::Rounding::HalfEven).ok()) else { continue };
        let cmd = lt_invest::InvestCmd::RecordQuote {
            security_id: sid.clone(),
            quoted_at: q.at.to_rfc3339(),
            price,
            source: format!("{:?}", q.source).to_lowercase(),
            change_bp: q.change_pct.map(|p| (p * 100.0).round() as i64),
        };
        if s.vault.execute(cmd.into_command()).is_ok() {
            n += 1;
        }
        let money = |x: Option<f64>| x.and_then(Decimal::from_f64).and_then(|d| Money::from_decimal(d, c, lt_core::Rounding::HalfEven).ok());
        if q.year_low.is_some() || q.name.is_some() {
            let _ = s.vault.execute(
                lt_invest::InvestCmd::UpdateSecurityInfo { security_id: sid.clone(), name: q.name.clone(), year_low: money(q.year_low), year_high: money(q.year_high) }.into_command(),
            );
        }
      }
    }
    n
}

#[tauri::command(async)]
pub fn api(state: State<'_, AppState>, method: String, args: Value) -> R {
    // Methods that work while locked.
    match method.as_str() {
        "status" => {
            let d = dir(&state)?;
            let k = keys::load(&d)?;
            let unlocked = state.session.lock().unwrap_or_else(|e| e.into_inner()).is_some();
            return Ok(json!({
                "has_vault": k.is_some(),
                "unlocked": unlocked,
                "remembered": k.as_ref().is_some_and(|k| keys::remember::load(&k.vault_id).is_some()),
                "version": lt_core::APP_VERSION,
            }));
        }
        "create" => {
            let (sess, recovery) = session::create(&dir(&state)?, text(&args, "passphrase")?, args["device_name"].as_str().unwrap_or("My PC"))?;
            *state.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(sess);
            return Ok(json!({ "recovery": recovery }));
        }
        "unlock" => {
            let d = dir(&state)?;
            let how = if let Some(p) = args["passphrase"].as_str() {
                Unlock::Passphrase(p)
            } else if let Some(r) = args["recovery"].as_str() {
                Unlock::Recovery(r)
            } else {
                Unlock::Remembered
            };
            let sess = session::unlock(&d, how)?;
            // Pasted screenshots left from last time (a crash, a closed window): never kept past a session.
            clean_inbox(&d.join("inbox"), 0);
            *state.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(sess);
            return Ok(json!(true));
        }
        "restore" => {
            let d = dir(&state)?;
            if keys::load(&d)?.is_some() && args["replace"] != true {
                return Err("a vault already exists here; confirm replace first".into());
            }
            let r = backup::read(&PathBuf::from(text(&args, "path")?), text(&args, "secret")?)?;
            let secret = text(&args, "secret")?;
            let open = |dir: &std::path::Path| session::unlock(dir, Unlock::Recovery(secret)).or_else(|_| session::unlock(dir, Unlock::Passphrase(secret)));
            // Prove the backup opens before touching anything: restore it into a side folder first.
            let trial = d.join("restore-check");
            let _ = std::fs::remove_dir_all(&trial);
            std::fs::create_dir_all(&trial).map_err(s)?;
            std::fs::write(trial.join(keys::DB), &r.db).map_err(s)?;
            keys::save(&trial, &r.keys)?;
            if let Err(e) = open(&trial) {
                let _ = std::fs::remove_dir_all(&trial);
                return Err(format!("this backup doesn't open ({e}); your vault was not changed"));
            }
            *state.session.lock().unwrap_or_else(|e| e.into_inner()) = None;
            // Keep the old vault with its own keys, so it can still be opened later.
            let stamp = Utc::now().format("%Y%m%d%H%M%S");
            let db = d.join(keys::DB);
            if db.exists() {
                let _ = std::fs::rename(&db, d.join(format!("vault-before-restore-{stamp}.ltdb")));
            }
            if d.join(keys::FILE).exists() {
                let _ = std::fs::rename(d.join(keys::FILE), d.join(format!("keys-before-restore-{stamp}.json")));
            }
            // The saved history copy belongs to the old vault: set it aside with it.
            let _ = std::fs::rename(d.join("audit-head.json"), d.join(format!("audit-head-before-restore-{stamp}.json")));
            for ext in ["-wal", "-shm"] {
                let _ = std::fs::remove_file(d.join(format!("{}{ext}", keys::DB)));
            }
            std::fs::rename(trial.join(keys::DB), &db).or_else(|_| std::fs::write(&db, &r.db)).map_err(s)?;
            keys::save(&d, &r.keys)?;
            let _ = std::fs::remove_dir_all(&trial);
            let mut sess = open(&d)?;
            session::fresh_anchor(&mut sess);
            *state.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(sess);
            return Ok(json!(true));
        }
        "lock" => {
            let mut g = state.session.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(s) = g.as_ref() {
                session::save_anchor(s);
                clean_inbox(&s.data_dir.join("inbox"), 0);
            }
            *g = None;
            return Ok(json!(true));
        }
        _ => {}
    }

    // The phone key's stretching takes a moment: do it before taking the session lock.
    let phone_key = match (method.as_str(), args["passphrase"].as_str()) {
        ("phone_set", Some(p)) => {
            if p.chars().count() < 12 {
                return Err("use at least 12 characters: this file sits in your cloud".into());
            }
            Some(lt_crypto::phone::PhoneKey::new(p))
        }
        _ => None,
    };

    let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
    let sess = guard.as_mut().ok_or("locked")?;
    // Tamper-evident history (IDEA-011).
    match method.as_str() {
        "sync_refused" => {
            return Ok(sess.vault.meta_get("sync_refused").map_err(s)?.and_then(|x| serde_json::from_str::<Value>(&x).ok()).unwrap_or(json!([])));
        }
        "audit" => {
            // The full check ran on unlock; here just the count and its result.
            let (count, _) = sess.vault.audit_tip().map_err(s)?;
            return Ok(json!({ "count": count, "ok": sess.audit_warning.is_none(), "warning": sess.audit_warning }));
        }
        // Online services (IDEA-014): every place the app can reach, each with a switch.
        "online_get" => {
            use lt_quotes::online::{self, Service};
            return Ok(json!({
                "services": Service::ALL.iter().map(|x| json!({ "key": x.key(), "label": x.label(), "sends": x.sends(), "hosts": x.hosts(), "on": online::is_on(*x) })).collect::<Vec<_>>(),
                "sent_this_session": online::sent(),
                "phone_folder": "No network: a file in a folder you pick. Your cloud app syncs it.",
            }));
        }
        "online_set" => {
            let key = args["key"].as_str().ok_or("key")?;
            let on = args["on"].as_bool().ok_or("on")?;
            let svc = lt_quotes::online::Service::from_key(key).ok_or("unknown service")?;
            lt_quotes::online::set(svc, on);
            let mut saved: serde_json::Map<String, Value> = sess.vault.meta_get("online_services").ok().flatten().and_then(|x| serde_json::from_str(&x).ok()).unwrap_or_default();
            saved.insert(key.into(), json!(on));
            sess.vault.meta_set("online_services", &Value::Object(saved).to_string()).map_err(s)?;
            return Ok(json!(true));
        }
        // The person has seen the warning: start a new saved head from here.
        "audit_accept" => {
            session::accept_audit(sess);
            return Ok(json!(true));
        }
        _ => {}
    }
    let v = &mut sess.vault;
    let t = today();

    match method.as_str() {
        // ---------- generic
        "execute" => {
            let cmd: Command = serde_json::from_value(arg(&args, "command")?.clone()).map_err(s)?;
            to_json(v.execute(cmd).map_err(s)?)
        }
        "features" => to_json(v.features().map_err(s)?),
        // Which pages have something to show. The sidebar hides the rest behind "Show all".
        "nav_state" => {
            let on = |m: &str| v.enabled(m).unwrap_or(true);
            let has = |sql: &str| v.conn().query_row(sql, [], |r| r.get::<_, i64>(0)).map(|n| n > 0).unwrap_or(false);
            let txns = on("money") && has("SELECT EXISTS(SELECT 1 FROM txn)");
            Ok(json!({
                "spending": txns,
                "money": txns || (on("money") && has("SELECT EXISTS(SELECT 1 FROM account)")),
                "groceries": on("capture") && (has("SELECT EXISTS(SELECT 1 FROM receipt)")),
                "home": has(&format!("SELECT EXISTS(SELECT 1 FROM txn t JOIN category c ON c.id = t.category_id WHERE c.name = '{}')", lt_money::remit::CATEGORY)),
                "invest": on("invest") && (has("SELECT EXISTS(SELECT 1 FROM trade)") || has("SELECT EXISTS(SELECT 1 FROM watch_item)")),
                "household": on("household") && (has("SELECT EXISTS(SELECT 1 FROM asset)") || has("SELECT EXISTS(SELECT 1 FROM obligation)")),
                "radar": on("radar") && (has("SELECT EXISTS(SELECT 1 FROM alert)")),
                "tax": on("tax") && (txns || has("SELECT EXISTS(SELECT 1 FROM tax_room)") || has("SELECT EXISTS(SELECT 1 FROM tax_setting)")),
            }))
        }
        "remember" => {
            if args["on"] == true {
                keys::remember::store(&sess.keys.vault_id, &sess.vk)?;
            } else {
                keys::remember::forget(&sess.keys.vault_id);
            }
            Ok(json!(true))
        }
        "change_passphrase" => {
            session::change_passphrase(sess, text(&args, "current")?, text(&args, "new")?)?;
            Ok(json!(true))
        }
        "settings_get" => Ok(json!({
            "currency": v.meta_get("base_currency").map_err(s)?.unwrap_or_else(|| "CAD".into()),
            "quote_pace": v.meta_get("quote_pace").map_err(s)?.and_then(|p| serde_json::from_str::<Value>(&p).ok()),
            "quote_keys": lt_quotes::Provider::ALL.iter().map(|p| json!({
                "id": p, "label": p.label(), "free_plan": p.free_plan(), "signup": p.signup(),
                "set": quote_keys(v).iter().any(|(q, _)| q == p),
            })).collect::<Vec<_>>(),
            "device": sess.keys.device_name,
            "watch_folder": v.meta_get("watch_folder").map_err(s)?,
            "watch_downloads": v.meta_get("watch_downloads").map_err(s)?.as_deref() == Some("1"),
        })),
        "settings_set" => {
            if let Some(w) = args.get("watch_folder") {
                match w.as_str().filter(|w| !w.is_empty()) {
                    Some(dir) => {
                        if !std::path::Path::new(dir).is_dir() {
                            return Err("that folder doesn't exist".into());
                        }
                        v.meta_set("watch_folder", dir).map_err(s)?;
                        // Only files that arrive from now on.
                        v.meta_set("watch_since", &Utc::now().timestamp().to_string()).map_err(s)?;
                        v.meta_set("watch_seen", "[]").map_err(s)?;
                    }
                    None => v.meta_set("watch_folder", "").map_err(s)?,
                }
            }
            if let Some(on) = args.get("watch_downloads").and_then(|x| x.as_bool()) {
                v.meta_set("watch_downloads", if on { "1" } else { "0" }).map_err(s)?;
                if on {
                    // Only emails saved from now on.
                    v.meta_set("dl_since", &Utc::now().timestamp().to_string()).map_err(s)?;
                    v.meta_set("dl_seen", "[]").map_err(s)?;
                }
            }
            for k in ["base_currency", "quote_pace"] {
                if let Some(x) = args.get(k) {
                    v.meta_set(k, &if x.is_string() { x.as_str().unwrap_or_default().to_string() } else { x.to_string() }).map_err(s)?;
                }
            }
            if let (Some(p), Some(key)) = (args["provider"].as_str(), args["key"].as_str()) {
                if !["fmp", "finnhub", "twelve"].contains(&p) {
                    return Err("unknown price service".into());
                }
                if key.trim().is_empty() {
                    if args["remove"] != true {
                        return Err("paste a key first".into());
                    }
                }
                v.meta_set(&format!("quote_key:{p}"), key.trim()).map_err(s)?;
            }
            Ok(json!(true))
        }

        // ---------- overview
        "briefing" => {
            let cur = currency(&args);
            lt_radar::run(v, Utc::now(), today(), chrono::Timelike::hour(&Local::now())).map_err(s)?;
            to_json(lt_insights::briefing(v, t, cur, &rates(v)).map_err(s)?)
        }
        "net_worth" => to_json(lt_insights::net_worth(v, date(&args, "as_of", t), currency(&args), &rates(v)).map_err(s)?),
        "forecast" => to_json(lt_insights::cash_forecast(v, t, args["days"].as_i64().unwrap_or(60).clamp(1, 366), currency(&args)).map_err(s)?),
        // Scheduled entries (IDEA-009): the bill happened. Record it in an account and move to the next date.
        // The line's id comes from the bill and its date, so pressing twice can't record it twice.
        "bill_enter" => {
            let id = text(&args, "id")?;
            let (title, due): (String, String) = v
                .conn()
                .query_row("SELECT title, due_on FROM obligation WHERE id=?1 AND done=0", [id], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|_| "that reminder is gone or done".to_string())?;
            let amount: Money = serde_json::from_value(arg(&args, "amount")?.clone()).map_err(s)?;
            if amount.minor <= 0 {
                return Err("enter what you paid".into());
            }
            let txn = lt_money::NewTxn { posted_on: date(&args, "on", t), amount: Money::from_minor(-amount.minor, amount.currency), counterparty: Some(title), memo: None, source_ref: Some(format!("schedule:{id}:{due}")), decided: None };
            let out = v
                .execute(lt_money::MoneyCmd::AddTransaction { id: format!("sched-{id}-{due}"), account_id: text(&args, "account_id")?.into(), txn, source_kind: "schedule".into() }.into_command())
                .map_err(s)?;
            v.execute(lt_household::HouseholdCmd::CompleteObligation { id: id.into(), due: None }.into_command()).map_err(s)?;
            // Already there (the bank file brought the same line): nothing new recorded, bill still moves on.
            Ok(json!({ "entered": out.inserted == 1 }))
        }
        "fx_refresh" => {
            if !lt_quotes::online::is_on(lt_quotes::online::Service::ExchangeRates) {
                return Err("Exchange rates are turned off in Vault → Online services".into());
            }
            drop(guard);
            let mut got = vec![];
            for c in ["USD", "EUR", "GBP", "BDT", "INR", "JPY", "CNY", "MXN"] {
                if let Ok((d, r)) = lt_quotes::boc_rate(c) {
                    got.push(FxRate { from: Currency::new(c).map_err(s)?, to: Currency::CAD, rate: Decimal::from_f64(r).unwrap_or_default(), as_of: d, source: "Bank of Canada".into() });
                }
            }
            let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
            let sess = guard.as_mut().ok_or("locked")?;
            let mut all = rates(&sess.vault);
            for r in &got {
                all.retain(|x| !(x.from == r.from && x.to == r.to && x.as_of == r.as_of));
                all.push(r.clone());
            }
            all.sort_by_key(|r| r.as_of);
            let keep = all.len().saturating_sub(400);
            sess.vault.meta_set("fx_rates", &serde_json::to_string(&all[keep..]).map_err(s)?).map_err(s)?;
            Ok(json!({ "updated": got.len() }))
        }

        // ---------- money
        // A module that's switched off shows nothing anywhere, not just on its own page.
        "accounts" => {
            if !v.enabled(lt_money::KEY).map_err(s)? {
                return Ok(json!([]));
            }
            let mut list = serde_json::to_value(lt_money::account_balances(v, t).map_err(s)?).map_err(s)?;
            // Reconciled and locked through this day (IDEA-008).
            if let Some(arr) = list.as_array_mut() {
                for a in arr {
                    let id = a["id"].as_str().unwrap_or("").to_string();
                    a["locked_through"] = json!(v.conn().query_row("SELECT through FROM period_lock WHERE account_id=?1", [id], |r| r.get::<_, String>(0)).ok());
                }
            }
            Ok(list)
        }
        // Rules (IDEA-007): yours in order, the merchant names it learned, and recent runs to undo.
        "txn_rules" => {
            let learned: Vec<Value> = {
                let mut st = v.conn().prepare("SELECT m.pattern, m.name, c.name FROM merchant_alias m LEFT JOIN category c ON c.id=m.category_id ORDER BY m.name").map_err(s)?;
                let rows = st.query_map([], |r| Ok(json!({ "pattern": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "category": r.get::<_, Option<String>>(2)? }))).map_err(s)?.filter_map(|r| r.ok()).collect();
                rows
            };
            Ok(json!({ "rules": lt_money::rules::all(v).map_err(s)?, "learned": learned, "runs": lt_money::rules::runs(v).map_err(s)? }))
        }
        "rule_preview" => {
            let rule: lt_money::rules::Rule = serde_json::from_value(arg(&args, "rule")?.clone()).map_err(s)?;
            rule.check()?;
            let hits = lt_money::rules::preview(v, &rule, args["only_unset"] == true).map_err(s)?;
            Ok(json!({ "count": hits.len(), "sample": hits.into_iter().take(12).collect::<Vec<_>>() }))
        }
        // ---------- notes and tasks (IDEA-003, 012, 013)
        "desk_notes" => to_json(lt_desk::notes(v, args["q"].as_str().unwrap_or("")).map_err(s)?),
        "desk_versions" => to_json(lt_desk::versions(v, text(&args, "id")?).map_err(s)?),
        "desk_tasks" => to_json(lt_desk::tasks(v).map_err(s)?),
        "desk_export" => {
            let (dir, n) = lt_desk::export(v, std::path::Path::new(text(&args, "dir")?)).map_err(s)?;
            Ok(json!({ "dir": dir.display().to_string(), "files": n }))
        }
        // ---------- invoices (IDEA-002)
        "inv_books" => {
            let c = v.conn();
            let mut st = c.prepare("SELECT id,name,kind,address,tax_id,currency,prefix,terms_days,numbered_on FROM inv_profile ORDER BY kind DESC, name").map_err(s)?;
            let me = v.device_id().to_string();
            let books: Vec<Value> = st
                .query_map([], |r| Ok(json!({ "id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?, "address": r.get::<_, Option<String>>(3)?, "tax_id": r.get::<_, Option<String>>(4)?, "currency": r.get::<_, String>(5)?, "prefix": r.get::<_, String>(6)?,
                    "terms_days": r.get::<_, i64>(7)?, "numbered_here": r.get::<_, Option<String>>(8)?.map_or(true, |d| d == me) })))
                .map_err(s)?
                .filter_map(|r| r.ok())
                .collect();
            let mut st = c.prepare("SELECT id,profile_id,name,email,address FROM inv_client WHERE archived=0 ORDER BY name").map_err(s)?;
            let clients: Vec<Value> = st
                .query_map([], |r| Ok(json!({ "id": r.get::<_, String>(0)?, "profile_id": r.get::<_, String>(1)?, "name": r.get::<_, String>(2)?, "email": r.get::<_, Option<String>>(3)?, "address": r.get::<_, Option<String>>(4)? })))
                .map_err(s)?
                .filter_map(|r| r.ok())
                .collect();
            Ok(json!({ "books": books, "clients": clients }))
        }
        "inv_docs" => {
            // Repeating invoices due by today become drafts first (only when one is due, so nothing is logged otherwise).
            let due: bool = v.conn().query_row("SELECT EXISTS(SELECT 1 FROM inv_doc WHERE status='template' AND next_on<=?1)", [t.to_string()], |r| r.get(0)).unwrap_or(false);
            if due {
                v.execute(lt_invoice::InvoiceCmd::MakeRecurringDrafts { today: t }.into_command()).map_err(s)?;
            }
            to_json(lt_invoice::docs(v, args["profile_id"].as_str(), t).map_err(s)?)
        }
        // Works out the number first so the event carries it (same number on every device).
        "inv_finalize" => {
            let id = text(&args, "id")?;
            let number = lt_invoice::next_number(v, id).map_err(s)?;
            to_json(v.execute(lt_invoice::InvoiceCmd::Finalize { id: id.into(), on: date(&args, "on", t), number: Some(number) }.into_command()).map_err(s)?)
        }
        "inv_paper" => lt_invoice::paper(v, text(&args, "id")?).map_err(s),
"inv_tax" => {
            let from = date(&args, "from", t - chrono::Duration::days(90));
            lt_invoice::tax_collected(v, text(&args, "profile_id")?, from, date(&args, "to", t)).map_err(s)
        }
        "inv_candidates" => to_json(lt_invoice::payment_candidates(v, text(&args, "id")?).map_err(s)?),
        "inv_pdf" => {
            let bytes = lt_invoice::pdf::render(&lt_invoice::paper(v, text(&args, "id")?).map_err(s)?);
            std::fs::write(text(&args, "path")?, bytes).map_err(s)?;
            Ok(json!(true))
        }
        "inv_csv" => Ok(json!(lt_invoice::export_csv(v, text(&args, "profile_id")?, std::path::Path::new(text(&args, "path")?)).map_err(s)?)),
        "goals" => to_json(lt_money::goals::all(v, t).map_err(s)?),
        "available" => to_json(lt_money::goals::available(v, t, currency(&args)).map_err(s)?),
        // ---------- Ask (MindBot reads the question; the answer is worked out here, in whole cents)
        "ask_money" => {
            let q: lt_ask::Question = serde_json::from_value(arg(&args, "q")?.clone()).map_err(s)?;
            to_json(lt_ask::answer(v, t, base_currency(v), &rates(v), &q).map_err(s)?)
        }
        // What MindBot keeps: one device-local value inside the encrypted vault, never synced.
        "ask_mind_get" => Ok(v.meta_get(lt_ask::MIND_KEY).map_err(s)?.and_then(|x| serde_json::from_str::<Value>(&x).ok()).unwrap_or_else(|| json!({}))),
        "ask_mind_set" => {
            let m = arg(&args, "mind")?;
            if !m.as_object().is_some_and(|o| o.values().all(Value::is_string)) {
                return Err("Ask's memory must be text by name".into());
            }
            let text = m.to_string();
            if text.len() > lt_ask::MIND_MAX {
                return Err("Ask's memory is too big to keep".into());
            }
            v.meta_set(lt_ask::MIND_KEY, &text).map_err(s)?;
            Ok(json!(true))
        }
        // What the person said they use LifeThrift for (IDEA-001). Asked once; changeable in Vault → Modules.
        "usage_get" => Ok(json!({ "usage": v.meta_get("usage").map_err(s)?.and_then(|x| serde_json::from_str::<Value>(&x).ok()) })),
        "usage_set" => {
            let picked: Vec<String> = serde_json::from_value(arg(&args, "usage")?.clone()).map_err(s)?;
            v.execute(lt_core::CoreCmd::SetUsage { usage: picked }.into_command()).map_err(s)?;
            Ok(json!(true))
        }
        "categories" => {
            let mut st = v.conn().prepare("SELECT id,name,kind FROM category ORDER BY kind, name").map_err(s)?;
            let rows: Vec<Value> = st.query_map([], |r| Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?}))).map_err(s)?.filter_map(|r| r.ok()).collect();
            Ok(json!(rows))
        }
        "transactions" => {
            let from = date(&args, "from", t - chrono::Duration::days(60));
            let to = date(&args, "to", t);
            let q = format!("%{}%", args["q"].as_str().unwrap_or("").to_lowercase());
            let acct = args["account_id"].as_str().unwrap_or("");
            let mut st = v
                .conn()
                .prepare(
                    "SELECT t.id,t.account_id,a.name,t.posted_on,t.amount_minor,t.currency,t.counterparty,t.memo,t.category_id,c.name,t.status,t.transfer_group IS NOT NULL,t.refund_of IS NOT NULL,pp.name,
                       (SELECT json_group_array(json_object('category_id',s.category_id,'category',sc.name,'amount',s.amount_minor,'memo',s.memo))
                          FROM (SELECT * FROM txn_split WHERE txn_id=t.id ORDER BY seq) s LEFT JOIN category sc ON sc.id=s.category_id),
                       COALESCE(t.posted_on <= (SELECT through FROM period_lock WHERE account_id=t.account_id), 0)
                     FROM txn t JOIN account a ON a.id=t.account_id LEFT JOIN category c ON c.id=t.category_id LEFT JOIN txn_party pp ON pp.txn_id=t.id
                     WHERE t.posted_on BETWEEN ?1 AND ?2 AND (?3='' OR t.account_id=?3) AND LOWER(COALESCE(t.counterparty,'')||' '||COALESCE(t.memo,'')||' '||COALESCE(pp.name,'')) LIKE ?4
                     ORDER BY t.posted_on DESC, t.created_at DESC LIMIT 2000",
                )
                .map_err(s)?;
            let al = lt_money::spending::aliases(v).unwrap_or_default();
            let rows: Vec<Value> = st
                .query_map(rusqlite::params![from.to_string(), to.to_string(), acct, q], |r| {
                    let cur: String = r.get(5)?;
                    Ok(json!({
                        "id": r.get::<_, String>(0)?, "account_id": r.get::<_, String>(1)?, "account": r.get::<_, String>(2)?,
                        "date": r.get::<_, String>(3)?, "amount": Money::from_minor(r.get(4)?, Currency::new(&cur).unwrap_or(Currency::CAD)),
                        "payee": r.get::<_, Option<String>>(6)?, "memo": r.get::<_, Option<String>>(7)?,
                        "category_id": r.get::<_, Option<String>>(8)?, "category": r.get::<_, Option<String>>(9)?,
                        "status": r.get::<_, String>(10)?, "transfer": r.get::<_, bool>(11)?, "refund": r.get::<_, bool>(12)?,
                        "who": r.get::<_, Option<String>>(13)?,
                        // Split parts (IDEA-006); amounts in minor units of the line's currency.
                        "parts": serde_json::from_str::<Value>(&r.get::<_, String>(14)?).unwrap_or(json!([])),
                        "locked": r.get::<_, bool>(15)?,
                    }))
                })
                .map_err(s)?
                .filter_map(|r| r.ok())
                .collect::<Vec<Value>>()
                .into_iter()
                .map(|mut r: Value| {
                    // Lets the UI offer "do this for every <merchant>" (Actual-style rule).
                    let raw = r["payee"].as_str().or(r["memo"].as_str()).unwrap_or("").to_string();
                    r["pattern"] = json!(lt_money::spending::match_pattern(&raw));
                    r["merchant"] = json!(lt_money::spending::display_name(&al, &raw));
                    r
                })
                .collect();
            Ok(json!(rows))
        }
        "cash_flow" => {
            let start = date(&args, "from", NaiveDate::from_ymd_opt(chrono::Datelike::year(&t), chrono::Datelike::month(&t), 1).unwrap_or(t));
            let end = date(&args, "to", lt_money::month_end(start));
            to_json(json!({
                "flow": lt_money::cash_flow(v, start, end, currency(&args)).map_err(s)?,
                "by_category": lt_money::spending_by_category(v, start, end, currency(&args)).map_err(s)?,
            }))
        }
        "budgets" => to_json(lt_money::budget_status(v, args["month"].as_str().unwrap_or(&t.format("%Y-%m").to_string())).map_err(s)?),
        "recurring" => to_json(lt_money::recurring_all(v, 400, t).map_err(s)?),
        "amortize" => {
            let cur = currency(&args);
            let m = |k: &str| Money::parse(args[k].as_str().unwrap_or("0"), cur).map_err(s);
            let mut rate = Decimal::from_str(args["annual_rate"].as_str().unwrap_or("0").trim().trim_end_matches('%')).map_err(|_| "rate must be a number like 5.49".to_string())?;
            // "5.49" and "0.0549" both mean 5.49%.
            if rate >= Decimal::ONE {
                rate /= Decimal::from(100);
            }
            let per_year = args["per_year"].as_u64().unwrap_or(12) as u32;
            // Canadian mortgages compound twice a year; everything else each payment.
            let compound = if args["compounding"] == "semi_annual" { 2 } else { per_year };
            to_json(lt_money::amortize_compounded(m("principal")?, rate, per_year, compound, m("payment")?, m("extra")?).map_err(s)?)
        }

        // ---------- import
        "import_preview" => {
            let path = PathBuf::from(text(&args, "path")?);
            let kind = worker::run("sniff", &path, &json!({}))?;
            let k = kind["kind"].as_str().unwrap_or("");
            let account_cur = match args["account_id"].as_str() {
                Some(a) => lt_core::core_feature::account_currency(v.conn(), a).map_err(s)?,
                None => "CAD".into(),
            };
            let is_card = match args["account_id"].as_str() {
                Some(a) => v.conn().query_row("SELECT kind FROM account WHERE id=?1", [a], |r| r.get::<_, String>(0)).map(|k| k == "credit_card" || k == "line_of_credit").unwrap_or(false),
                None => false,
            };
            let extra = json!({ "currency": account_cur, "preset": args["preset"], "mapping": args["mapping"], "charges_positive": is_card && args["mapping"].is_null() });
            match k {
                "pdf" => Ok(json!({ "kind": "pdf", "preview": worker::run("statement", &path, &extra)? })),
                "png" | "jpeg" | "heic" | "webp" | "tiff" => Ok(json!({ "kind": "screenshot", "preview": worker::run("statement", &path, &extra)? })),
                "ofx" => Ok(json!({ "kind": "ofx", "preview": worker::run("ofx", &path, &extra)? })),
                "csv" => {
                    let mapping = if args["mapping"].is_null() { worker::run("bank_detect", &path, &extra)? } else { args["mapping"].clone() };
                    let mut e = extra.clone();
                    e["mapping"] = mapping;
                    Ok(json!({ "kind": "csv", "preview": worker::run("bank_parse", &path, &e)? }))
                }
                other => Err(format!("can't read a {other} file as a statement")),
            }
        }
        "import_commit" => {
            let rows: Vec<lt_money::NewTxn> = serde_json::from_value(arg(&args, "rows")?.clone()).map_err(s)?;
            // Keep the original file in the vault so any number can be traced to it.
            let mut info = lt_money::StatementInfo::default();
            if let Some(p) = args["path"].as_str() {
                let path = PathBuf::from(p);
                info.file_name = path.file_name().map(|n| n.to_string_lossy().to_string());
                if v.enabled(lt_capture::KEY).map_err(s)? {
                    let small = std::fs::metadata(&path).is_ok_and(|m| m.len() as usize <= lt_capture::MAX_DOCUMENT_BYTES);
                    if let Ok(bytes) = if small { std::fs::read(&path) } else { Err(std::io::Error::other("too large")) } {
                        if bytes.len() <= lt_capture::MAX_DOCUMENT_BYTES {
                            let doc_id = lt_core::new_id();
                            let sha = lt_parsers::sha256_hex(&bytes);
                            let out = v
                                .execute(lt_capture::CaptureCmd::StoreDocument { id: doc_id.clone(), kind: "statement".into(), file_name: info.file_name.clone(), mime: None, bytes, sha256: sha }.into_command())
                                .map_err(s)?;
                            info.document_id = Some(if out.skipped_duplicates == 1 { out.message.unwrap_or(doc_id) } else { doc_id });
                        }
                    }
                }
            }
            let pv = &args["preview"];
            info.period = serde_json::from_value(pv["period"].clone()).ok();
            info.opening = serde_json::from_value(pv["opening"].clone()).ok();
            info.closing = serde_json::from_value(pv["closing"].clone()).ok();
            info.adds_up = pv["adds_up"].as_bool();
            let cmd = lt_money::MoneyCmd::ImportTransactions {
                account_id: text(&args, "account_id")?.into(),
                rows,
                source_kind: args["source_kind"].as_str().unwrap_or("csv").into(),
                batch_id: lt_core::new_id(),
                statement: Some(info),
                skipped_locked: 0,
            };
            let out = v.execute(cmd.into_command()).map_err(s)?;
            let found = lt_capture::reconcile::find_matches(v).map_err(s)?;
            Ok(json!({ "outcome": out, "suggestions": found.len() }))
        }
        "broker_import" => {
            let path = PathBuf::from(text(&args, "path")?);
            let account = text(&args, "account_id")?.to_string();
            let res = worker::run("broker", &path, &json!({ "account_id": account }))?;
            // Create securities first (existing ones are kept), then trades.
            let mut ids: std::collections::HashMap<String, String> = std::collections::HashMap::new();
            if let Some(secs) = res["securities"].as_object() {
                for (sym, pair) in secs {
                    let cur = Currency::new(pair[1].as_str().unwrap_or("CAD")).unwrap_or(Currency::CAD);
                    let venue = lt_quotes::markets::venue(sym);
                    let ex = if venue == "Toronto" { "TSX" } else if venue == "New York" { "US" } else { venue };
                    let proposed = pair[0].as_str().unwrap_or_default().to_string();
                    v.execute(lt_invest::InvestCmd::AddSecurity { id: proposed.clone(), symbol: sym.clone(), exchange: ex.into(), name: None, currency: cur }.into_command()).map_err(s)?;
                    let real: String = v.conn().query_row("SELECT id FROM security WHERE symbol=?1 AND exchange=?2", [sym.to_uppercase(), ex.to_uppercase()], |r| r.get(0)).map_err(s)?;
                    ids.insert(proposed, real);
                }
            }
            let mut n = 0;
            for row in res["preview"]["rows"].as_array().cloned().unwrap_or_default() {
                let mut trade: lt_invest::Trade = serde_json::from_value(row["trade"].clone()).map_err(s)?;
                if let Some(real) = ids.get(&trade.security_id) {
                    trade.security_id = real.clone();
                }
                n += v.execute(lt_invest::InvestCmd::RecordTrade { trade }.into_command()).map_err(s)?.inserted;
            }
            Ok(json!({ "trades": n, "skipped": res["preview"]["skipped"] }))
        }

        // ---------- capture
        "receipt_import" => {
            let path = PathBuf::from(text(&args, "path")?);
            if std::fs::metadata(&path).map_err(s)?.len() as usize > lt_capture::MAX_DOCUMENT_BYTES {
                return Err("file over 50 MB".into());
            }
            let bytes = std::fs::read(&path).map_err(s)?;
            let parsed = worker::run("receipt", &path, &json!({ "currency": currency(&args).code() }))?;
            let sha = lt_parsers::sha256_hex(&bytes);
            let doc_id = lt_core::new_id();
            let out = v
                .execute(
                    lt_capture::CaptureCmd::StoreDocument {
                        id: doc_id.clone(),
                        kind: "receipt".into(),
                        file_name: path.file_name().map(|n| n.to_string_lossy().to_string()),
                        mime: None,
                        bytes,
                        sha256: sha,
                    }
                    .into_command(),
                )
                .map_err(s)?;
            let document_id = if out.skipped_duplicates == 1 { out.message.clone().unwrap_or(doc_id) } else { doc_id };
            let existing: Option<String> = v.conn().query_row("SELECT id FROM receipt WHERE document_id=?1", [&document_id], |q| q.get(0)).ok();
            Ok(json!({ "document_id": document_id, "duplicate": out.skipped_duplicates == 1, "existing_receipt": existing, "draft": parsed["draft"], "lines": parsed["lines"] }))
        }
        "receipt_save" => {
            let mut r: lt_capture::Receipt = serde_json::from_value(arg(&args, "receipt")?.clone()).map_err(s)?;
            if r.id.is_empty() {
                // The same file read again updates its receipt instead of adding a second one.
                let existing: Option<String> = r.document_id.as_ref().and_then(|d| v.conn().query_row("SELECT id FROM receipt WHERE document_id=?1", [d], |q| q.get(0)).ok());
                r.id = existing.unwrap_or_else(lt_core::new_id);
            }
            for l in r.lines.iter_mut() {
                // Always re-derive: your item renames apply to new receipts too.
                l.product = Some(lt_household::item_name(v, &l.raw_text));
            }
            let id = r.id.clone();
            let out = v.execute(lt_capture::CaptureCmd::SaveReceipt { receipt: r }.into_command()).map_err(s)?;
            if args["accept"] == true && out.message.is_none() {
                v.execute(lt_capture::CaptureCmd::AcceptReceipt { id: id.clone() }.into_command()).map_err(s)?;
            }
            lt_capture::reconcile::find_matches(v).map_err(s)?;
            Ok(json!({ "id": id, "outcome": out }))
        }
        "classify_file" => Ok(classify(&PathBuf::from(text(&args, "path")?))),
        "stage_paste" => {
            // A pasted screenshot has no file; save it in the app's inbox folder first.
            use base64::Engine;
            let bytes = base64::engine::general_purpose::STANDARD.decode(text(&args, "b64")?).map_err(|_| "couldn't read the pasted image")?;
            if bytes.len() > 25 * 1024 * 1024 {
                return Err("pasted image is over 25 MB".into());
            }
            let ext = match lt_parsers::sniff(&bytes) {
                Ok(lt_parsers::FileKind::Png) => "png",
                Ok(lt_parsers::FileKind::Jpeg) => "jpg",
                Ok(lt_parsers::FileKind::Webp) => "webp",
                _ => return Err("only pasted pictures can be imported".into()),
            };
            let dir = sess.data_dir.join("inbox");
            std::fs::create_dir_all(&dir).map_err(s)?;
            // Pasted pictures are only a hand-off to the reader (the vault keeps its own encrypted
            // copy): clear out any older than 10 minutes so bank screenshots don't pile up unencrypted.
            clean_inbox(&dir, 600);
            let path = dir.join(format!("pasted-{}-{}.{ext}", Local::now().format("%Y%m%d-%H%M%S%3f"), &lt_core::new_id()[..6]));
            std::fs::write(&path, bytes).map_err(s)?;
            Ok(json!({ "path": path.to_string_lossy() }))
        }
        // ---------- money sent home
        "remittance" => {
            let base = base_currency(v);
            let year = args["year"].as_i64().map(|y| y as i32).unwrap_or(chrono::Datelike::year(&t));
            let mut rs = rates(v);
            // The mid-market rates you typed (Bank of Canada doesn't publish taka).
            for it in lt_sim::store::list(v, t).map_err(s)? {
                let to = match it.key.as_str() { "ref_bdt" => "BDT", "ref_inr" => "INR", _ => continue };
                if let (Some(val), Ok(c)) = (it.value, Currency::new(to)) {
                    if let Ok(rate) = rust_decimal::Decimal::try_from(val) {
                        let as_of = it.checked_on.as_deref().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).unwrap_or(t);
                        // Dated the day you checked it: it only stands in for transfers within a week of that.
                        rs.push(FxRate { from: base, to: c, rate, as_of, source: "you".into() });
                    }
                }
            }
            to_json(lt_money::remit::remittance(v, year, base, &rs).map_err(s)?)
        }
        "buffer" => to_json(lt_insights::health::buffer_days(v, t, base_currency(v)).map_err(s)?),
        "by_person" => {
            let from = date(&args, "from", t.with_day(1).unwrap_or(t));
            let mut list = serde_json::to_value(lt_money::spending::by_owner(v, from, t, base_currency(v)).map_err(s)?).map_err(s)?;
            let names = json!({ "me": v.meta_get("name_me").ok().flatten().unwrap_or_else(|| "Me".into()), "partner": v.meta_get("name_partner").ok().flatten().unwrap_or_else(|| "Partner".into()) });
            if let Some(a) = list.as_array_mut() {
                for p in a.iter_mut() {
                    let o = p["owner"].as_str().unwrap_or("").to_string();
                    p["name"] = match o.as_str() { "me" => names["me"].clone(), "partner" => names["partner"].clone(), "shared" => json!("Shared"), _ => json!("Not set") };
                }
            }
            Ok(json!({ "people": list, "names": names }))
        }
        "household_names" => Ok(json!({ "me": v.meta_get("name_me").ok().flatten(), "partner": v.meta_get("name_partner").ok().flatten() })),
        "amazon_import" => {
            let path = PathBuf::from(text(&args, "path")?);
            let base = base_currency(v);
            drop(guard);
            let orders = worker::run("amazon", &path, &json!({ "currency": base.code() }))?;
            let orders: Vec<Value> = serde_json::from_value(orders).map_err(s)?;
            let mut g = state.session.lock().map_err(|_| "busy")?;
            let sess = g.as_mut().ok_or("locked")?;
            let v = &mut sess.vault;
            let (mut added, mut had) = (0, 0);
            for o in &orders {
                let id = format!("amz-{}", o["order_id"].as_str().unwrap_or(""));
                let exists: bool = v.conn().query_row("SELECT COUNT(*)>0 FROM receipt WHERE id=?1", [&id], |r| r.get(0)).unwrap_or(false);
                if exists { had += 1; continue; }
                let total: Money = serde_json::from_value(o["total"].clone()).map_err(s)?;
                let lines: Vec<lt_capture::ReceiptLine> = o["items"].as_array().cloned().unwrap_or_default().into_iter().filter_map(|it| {
                    let amount: Money = serde_json::from_value(it["total"].clone()).ok()?;
                    let name = it["name"].as_str().unwrap_or("Item").to_string();
                    Some(lt_capture::ReceiptLine { product: Some(lt_household::item_name(v, &name)), raw_text: name, quantity: it["quantity"].as_str().unwrap_or("1").into(), unit: None, unit_price: None, amount, discount: Money::zero(amount.currency), bbox: None })
                }).collect();
                let r = lt_capture::Receipt {
                    id, document_id: None, merchant: "Amazon".into(),
                    purchased_on: NaiveDate::parse_from_str(o["date"].as_str().unwrap_or(""), "%Y-%m-%d").map_err(s)?,
                    currency: total.currency, subtotal: None, tax: None, total, lines,
                };
                if v.execute(lt_capture::CaptureCmd::SaveReceipt { receipt: r }.into_command()).is_ok() { added += 1; }
            }
            lt_capture::reconcile::find_matches(v).map_err(s)?;
            Ok(json!({ "orders": orders.len(), "added": added, "already": had }))
        }
        // Saved emails / a mailbox export: name e-Transfers, link card payments,
        // record trades and dividends, tick off tax filing, keep receipts.
        "email_import" => {
            let path = PathBuf::from(text(&args, "path")?);
            let base = base_currency(v);
            drop(guard);
            let items = worker::run("email", &path, &json!({ "currency": base.code() }))?;
            let items: Vec<Value> = serde_json::from_value(items).map_err(s)?;
            // An email file can say anything (a web page can drop one into Downloads): the first call only says what
            // it found; nothing is saved until the person presses Add (save: true), as with pasted text.
            if args["save"].as_bool() != Some(true) {
                let what: Vec<Value> = items.iter().map(|i| crate::email::describe(&i["notice"])).filter(|d| !d.is_null()).collect();
                return Ok(json!({ "found": what }));
            }
            let mut g = state.session.lock().map_err(|_| "busy")?;
            let sess = g.as_mut().ok_or("locked")?;
            let v = &mut sess.vault;
            Ok(crate::email::apply(v, &items, base))
        }
        // Email text pasted in (Ctrl+V) from Gmail, Yahoo, Outlook.com…
        "email_text" => {
            let txt = text(&args, "text")?;
            if txt.len() > 2 * 1024 * 1024 {
                return Err("pasted text is over 2 MB".into());
            }
            let base = base_currency(v);
            let items = lt_parsers::notice::from_text(txt, base, t);
            let items: Vec<Value> = serde_json::from_value(serde_json::to_value(items).map_err(s)?).map_err(s)?;
            // First call only says what it found; nothing is saved until the person presses Add.
            if args["save"].as_bool() != Some(true) {
                let what: Vec<Value> = items.iter().map(|i| crate::email::describe(&i["notice"])).filter(|d| !d.is_null()).collect();
                return Ok(json!({ "found": what }));
            }
            Ok(crate::email::apply(v, &items, base))
        }
        // ---------- tax (Canada)
        "tax_room" => to_json(lt_tax::room::all(v, t).map_err(s)?),
        "tax_suggestions" => to_json(lt_tax::room::suggestions(v).map_err(s)?),
        "tax_year" => {
            let year = args["year"].as_i64().map(|y| y as i32).unwrap_or_else(|| if chrono::Datelike::month(&t) <= 4 { chrono::Datelike::year(&t) - 1 } else { chrono::Datelike::year(&t) });
            if !(2009..=2100).contains(&year) {
                return Err("tax year out of range".into());
            }
            let ty = lt_tax::year::tax_year(v, year).map_err(s)?;
            let rooms = lt_tax::room::all(v, t).map_err(s)?;
            // Paper losses in taxable accounts, for the loss-harvesting check.
            let mut losses = 0i64;
            if v.enabled(lt_invest::KEY).map_err(s)? {
                let taxable: std::collections::HashSet<String> = lt_money::account_balances(v, t).map_err(s)?.into_iter().filter(|b| !b.kind.is_registered()).map(|b| b.id).collect();
                for h in lt_invest::holdings(v, t).map_err(s)? {
                    if taxable.contains(&h.account_id) && h.currency.code() == "CAD" {
                        losses += -h.gain.map(|g| g.minor).unwrap_or(0).min(0);
                    }
                }
            }
            let tips = lt_tax::tips::tips(&ty, &rooms, losses, t);
            let brackets: Vec<(Option<i64>, i64)> = lt_tax::calc::combined_brackets(year, &ty.input.province).into_iter().map(|(hi, bp)| (if hi == i64::MAX { None } else { Some(hi) }, bp)).collect();
            // "Filed" from a tax software confirmation email: "2026-04-19|ABC123".
            let filed: Option<String> = v.conn().query_row("SELECT value FROM tax_setting WHERE key=?1", [format!("filed:{year}")], |r| r.get(0)).ok();
            let filed = filed.map(|f| { let mut p = f.splitn(2, '|'); json!({ "on": p.next().unwrap_or(""), "confirmation": p.next().unwrap_or("") }) });
            Ok(json!({ "year": ty, "rooms": rooms, "tips": tips, "brackets": brackets, "filed": filed }))
        }
        "tax_estimate" => {
            let i: lt_tax::calc::ReturnInput = serde_json::from_value(arg(&args, "input")?.clone()).map_err(s)?;
            to_json(lt_tax::calc::estimate(&i))
        }
        // ---------- one place for everything the person types
        "inputs" => {
            let y = chrono::Datelike::year(&t);
            let tax_year = if chrono::Datelike::month(&t) <= 4 { y - 1 } else { y };
            let mut rooms = serde_json::Map::new();
            if v.enabled(lt_tax::KEY).map_err(s)? {
                let mut st = v.conn().prepare("SELECT plan,year,room_minor,unused_minor,source FROM tax_room ORDER BY year DESC").map_err(s)?;
                let rows: Vec<(String, i64, i64, i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).map_err(s)?.filter_map(|r| r.ok()).collect();
                for (plan, year, room, unused, source) in rows {
                    rooms.entry(plan).or_insert(json!({ "year": year, "room": room, "unused": unused, "source": source }));
                }
            }
            let setting = |k: &str| -> Option<String> { v.conn().query_row("SELECT value FROM tax_setting WHERE key=?1", [k], |r| r.get(0)).ok() };
            Ok(json!({
                "tax_year": tax_year,
                "return": lt_tax::year::typed(v, tax_year),
                "filled": lt_tax::year::tax_year(v, tax_year).map(|ty| ty.filled).unwrap_or_default(),
                "rooms": rooms,
                "settings": {
                    "province": setting("province"),
                    "tfsa_eligible_since": setting("tfsa_eligible_since"),
                    "fhsa_opened": setting("fhsa_opened"),
                    "rrsp_income": setting(&format!("rrsp_income:{}", y - 1)),
                    "rrsp_pa": setting(&format!("rrsp_pa:{}", y - 1)),
                },
                "income_year": y - 1,
                "names": { "me": v.meta_get("name_me").map_err(s)?, "partner": v.meta_get("name_partner").map_err(s)? },
                "accounts": lt_money::account_balances(v, t).map_err(s)?.into_iter().map(|a| json!({ "id": a.id, "name": a.name, "owner": a.owner })).collect::<Vec<_>>(),
                "assumptions": lt_sim::store::list(v, t).map_err(s)?,
            }))
        }
        "inputs_save" => {
            // Everything changed on the My numbers page, saved together. Each
            // still goes through its module's command (validated, audited, synced).
            let today = t;
            let mut n = 0;
            if let Some(a) = args["assumptions"].as_object() {
                for (key, val) in a {
                    let value = val.as_str().map(|x| x.to_string()).unwrap_or_else(|| val.to_string());
                    v.execute(lt_sim::store::PlanCmd::SetAssumption { key: key.clone(), value, checked_on: Some(today) }.into_command()).map_err(|e| format!("{key}: {e}"))?;
                    n += 1;
                }
            }
            if let Some(st) = args["settings"].as_object() {
                let y = chrono::Datelike::year(&t);
                for (key, val) in st {
                    let k = match key.as_str() {
                        "rrsp_income" => format!("rrsp_income:{}", y - 1),
                        "rrsp_pa" => format!("rrsp_pa:{}", y - 1),
                        other => other.to_string(),
                    };
                    let value = val.as_str().map(|x| x.to_string()).unwrap_or_else(|| val.to_string());
                    v.execute(lt_tax::TaxCmd::SetSetting { key: k, value }.into_command()).map_err(|e| format!("{key}: {e}"))?;
                    n += 1;
                }
            }
            if let Some(rs) = args["rooms"].as_object() {
                for (plan, r) in rs {
                    let year = r["year"].as_i64().ok_or("room year needed")? as i32;
                    let room = Money::from_minor(r["room"].as_i64().ok_or("room amount needed")?, Currency::CAD);
                    let unused = r["unused"].as_i64().map(|u| Money::from_minor(u, Currency::CAD));
                    let source = if plan == "tfsa" { "cra" } else { "noa" }.to_string();
                    v.execute(lt_tax::TaxCmd::SetRoom { plan: plan.clone(), year, room, unused, source }.into_command()).map_err(|e| format!("{plan}: {e}"))?;
                    n += 1;
                }
            }
            if let (Some(year), Some(ret)) = (args["tax_year"].as_i64(), args["return"].as_object()) {
                let mut merged = lt_tax::year::typed(v, year as i32);
                if let Some(m) = merged.as_object_mut() {
                    for (k, val) in ret {
                        if val.is_null() { m.remove(k); } else { m.insert(k.clone(), val.clone()); }
                    }
                }
                v.execute(lt_tax::TaxCmd::SetSetting { key: format!("return:{year}"), value: merged.to_string() }.into_command()).map_err(s)?;
                n += 1;
            }
            if let Some(nm) = args["names"].as_object() {
                let me = nm.get("me").and_then(|x| x.as_str()).map(str::to_string).or(v.meta_get("name_me").map_err(s)?).unwrap_or_default();
                let partner = nm.get("partner").and_then(|x| x.as_str()).map(str::to_string).or(v.meta_get("name_partner").map_err(s)?).unwrap_or_default();
                v.execute(lt_core::CoreCmd::SetHouseholdNames { me, partner }.into_command()).map_err(s)?;
                n += 1;
            }
            if let Some(ow) = args["owners"].as_object() {
                for (id, o) in ow {
                    let owner = o.as_str().filter(|x| !x.is_empty()).map(str::to_string);
                    v.execute(lt_core::CoreCmd::SetAccountOwner { id: id.clone(), owner }.into_command()).map_err(s)?;
                    n += 1;
                }
            }
            Ok(json!({ "saved": n }))
        }
        "tax_save_return" => {
            // The numbers typed from slips for one year, kept as JSON (synced).
            let year = args["year"].as_i64().ok_or("year needed")?;
            let input = arg(&args, "input")?;
            v.execute(lt_tax::TaxCmd::SetSetting { key: format!("return:{year}"), value: input.to_string() }.into_command()).map_err(s)?;
            Ok(json!(true))
        }
        "tax_limits" => {
            let y = chrono::Datelike::year(&t);
            Ok(json!({
                "tfsa": [lt_tax::limits::tfsa_limit(y), lt_tax::limits::tfsa_limit(y + 1)],
                "rrsp": [lt_tax::limits::rrsp_limit(y), lt_tax::limits::rrsp_limit(y + 1)],
                "fhsa": [lt_tax::limits::FHSA_ANNUAL, lt_tax::limits::FHSA_LIFETIME],
                "year": y,
            }))
        }
        // ---------- plan
        "assumptions" => to_json(lt_sim::store::list(v, t).map_err(s)?),
        "retirement" => {
            let items = lt_sim::store::list(v, t).map_err(s)?;
            let a = lt_sim::store::assumptions(&items);
            let g = |k: &str| lt_sim::store::get(&items, k);
            let base = base_currency(v);
            // Assumed tax on RRSP withdrawals in retirement (an input you can change), default 20%.
            let sp = lt_insights::health::starting_point(v, t, base, &rates(v), g("rrsp_tax_pct").unwrap_or(20.0)).map_err(s)?;
            let Some(birth) = g("birth_year") else {
                return Ok(json!({ "needs": "birth_year", "start": sp }));
            };
            let age = (chrono::Datelike::year(&t) - birth as i32).clamp(16, 100) as u32;
            let cents = |k: &str| g(k).map(|x| (x * 100.0).round() as i64);
            let input = lt_sim::retire::RetireInput {
                age,
                // The Plan sliders preview other values without saving them.
                retire_age: (args["retire_age"].as_u64().map(|a| a as f64).or_else(|| g("retire_age")).unwrap_or(65.0) as u32).max(age),
                life_age: (g("life_age").unwrap_or(95.0) as u32).clamp(age + 1, 110),
                saved_now: args["saved"].as_i64().unwrap_or(sp.saved.minor),
                monthly_saving: args["monthly"].as_i64().unwrap_or(sp.monthly_saving.minor.max(0)),
                spend: args["spend"].as_i64().or_else(|| cents("retire_spend")).unwrap_or(sp.monthly_spend.minor),
                cpp: cents("cpp_monthly").unwrap_or(0),
                oas: cents("oas_monthly").unwrap_or(0),
                inflation: a.inflation,
                returns: a.returns,
            };
            let missing: Vec<&str> = ["cpp_monthly", "oas_monthly"].into_iter().filter(|k| g(k).is_none()).collect();
            let vol = g("volatility").unwrap_or(0.12);
            let events: Vec<lt_sim::retire::Event> = if args["events"].is_null() { vec![] } else { serde_json::from_value(args["events"].clone()).map_err(|_| "one of the life events has a number that isn't whole")? };
            let chance = lt_sim::retire::chance(&input, &[], vol, 1000);
            let with = if events.is_empty() { Value::Null } else {
                json!({ "chance": lt_sim::retire::chance(&input, &events, vol, 1000), "path": lt_sim::retire::path_with(&input, &events) })
            };
            Ok(json!({ "plan": lt_sim::retire::plan(&input), "chance": chance, "with": with, "input": input, "start": sp, "missing": missing, "currency": base,
                "scenarios": lt_sim::store::scenarios(v).map_err(s)? }))
        }
        "health" => {
            let stale = lt_sim::store::list(v, t).map_err(s)?.iter().filter(|i| i.stale && (!i.is_default || i.value.is_none()) && i.unit.starts_with('%')).count() as i64;
            to_json(lt_insights::health::health(v, t, base_currency(v), &rates(v), stale).map_err(s)?)
        }
        "nw_change" => {
            let first = t.with_day(1).unwrap_or(t);
            to_json(lt_insights::health::net_worth_change(v, first, t, base_currency(v), &rates(v)).map_err(s)?)
        }
        "recurring_untracked" => {
            // Repeating charges that aren't on the bills list yet ("find schedules").
            let tracked: Vec<String> = if v.enabled(lt_household::KEY).map_err(s)? {
                let mut st = v.conn().prepare("SELECT LOWER(title) FROM obligation WHERE done=0").map_err(s)?;
                let r = st.query_map([], |r| r.get::<_, String>(0)).map_err(s)?.filter_map(|r| r.ok()).collect();
                r
            } else {
                vec![]
            };
            let al = lt_money::spending::aliases(v).map_err(s)?;
            let list: Vec<Value> = lt_money::recurring_charges(v, 400, t)
                .map_err(s)?
                .into_iter()
                .map(|r| {
                    let name = lt_money::spending::display_name(&al, &r.counterparty);
                    json!({ "name": name, "recurring": r })
                })
                .filter(|x| !tracked.contains(&x["name"].as_str().unwrap_or("").to_lowercase()))
                .collect();
            Ok(json!(list))
        }
        "write_text" => {
            // Only to a path the person just picked in the save dialog.
            let path = PathBuf::from(text(&args, "path")?);
            let body = text(&args, "text")?;
            if body.len() > 5 * 1024 * 1024 || path.extension().map(|e| e != "txt").unwrap_or(true) {
                return Err("only .txt files".into());
            }
            std::fs::write(&path, body).map_err(s)?;
            Ok(json!(true))
        }
        "sample" => {
            let path = PathBuf::from(text(&args, "path")?);
            drop(guard);
            worker::run("sample", &path, &json!({})).map(|r| r["text"].clone())
        }
        "coverage" => to_json(lt_money::coverage::coverage(v, today(), args["months"].as_u64().unwrap_or(12).clamp(1, 36) as u32).map_err(s)?),
        // "Why did I spend more?": the change split into reasons that add up.
        // ---------- phone link (a shared folder; see phone.rs)
        "phone_get" => {
            let f = crate::phone::folder(v);
            Ok(json!({
                "folder": f.as_ref().map(|d| d.to_string_lossy().to_string()),
                "on": f.is_some() && crate::phone::key(v).is_some(),
                "written": v.meta_get("phone_written").ok().flatten().filter(|x| !x.is_empty()),
                "received": v.meta_get("phone_received_total").ok().flatten().and_then(|x| x.parse::<i64>().ok()).unwrap_or(0),
                "unreadable": crate::phone::unreadable(v),
                "folder_ok": f.as_ref().is_some_and(|d| d.is_dir()),
                "error": crate::phone::last_error(),
                "app_url": "https://adeeb111.github.io/LifeThrift/",
                "file": crate::phone::SUMMARY,
            }))
        }
        "phone_set" => {
            if let Some(f) = args["folder"].as_str() {
                let d = PathBuf::from(f);
                if !d.is_dir() {
                    return Err("pick a folder that exists".into());
                }
                if let Some(old) = crate::phone::folder(v).filter(|o| *o != d) {
                    crate::phone::clear_folder(&old);
                }
                v.meta_set("phone_folder", &d.to_string_lossy()).map_err(s)?;
            }
            if let Some(k) = phone_key {
                // Photos the phone sealed before it learns the new passphrase still open with the old key.
                crate::phone::retire_key(v);
                v.meta_set("phone_key", &k.to_hex()).map_err(s)?;
                let _ = v.meta_set("phone_bad", "");
            }
            if crate::phone::folder(v).is_none() || crate::phone::key(v).is_none() {
                return Ok(json!({ "written": false }));
            }
            Ok(json!({ "written": crate::phone::write(v, true)? }))
        }
        "phone_set_aside" => Ok(json!({ "moved": crate::phone::set_aside_unreadable(v) })),
        "phone_update" => Ok(json!({ "written": crate::phone::write(v, true)? })),
        "phone_off" => {
            crate::phone::off(v);
            Ok(json!(true))
        }
        "why" => to_json(lt_insights::why::why(v, t, base_currency(v)).map_err(s)?),
        "money_found" => {
            let cur = base_currency(v);
            let (from, to) = match args["month"].as_str().and_then(|m| NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d").ok()) {
                Some(f) => (f, lt_money::month_end(f)),
                None => {
                    let t = today();
                    (t.with_day(1).unwrap_or(t), t)
                }
            };
            to_json(lt_insights::found::money_found(v, from, to, cur).map_err(s)?)
        }
        "source" => to_json(lt_insights::found::source_of(v, text(&args, "id")?).map_err(s)?.ok_or("transaction not found")?),
        "receipts" => to_json(lt_capture::receipts(v, args["limit"].as_i64().unwrap_or(200)).map_err(s)?),
        "document" => {
            let d = lt_capture::document_bytes(v, text(&args, "id")?).map_err(s)?.ok_or("not found")?;
            use base64::Engine;
            Ok(json!({ "file_name": d.2, "data_b64": base64::engine::general_purpose::STANDARD.encode(&d.4) }))
        }
        "matches" => {
            let found = lt_capture::reconcile::find_matches(v).map_err(s)?;
            // Show both sides so the person can actually decide.
            let side = |v: &Vault, kind: &str, id: &str| -> Value {
                let q = if kind == "receipt" {
                    "SELECT 'Receipt', merchant, purchased_on, -total_minor, currency FROM receipt WHERE id=?1"
                } else {
                    "SELECT a.name, COALESCE(t.counterparty,t.memo,''), t.posted_on, t.amount_minor, t.currency FROM txn t JOIN account a ON a.id=t.account_id WHERE t.id=?1"
                };
                v.conn()
                    .query_row(q, [id], |r| {
                        let cur: String = r.get(4)?;
                        Ok(json!({ "where": r.get::<_, String>(0)?, "what": r.get::<_, String>(1)?, "date": r.get::<_, String>(2)?,
                                   "amount": Money::from_minor(r.get(3)?, Currency::new(&cur).unwrap_or(Currency::CAD)) }))
                    })
                    .unwrap_or(Value::Null)
            };
            let rows: Vec<Value> = found
                .iter()
                .map(|m| {
                    let lk = if m.left_kind == "transfer" { "txn" } else { m.left_kind.as_str() };
                    json!({ "m": m, "left": side(v, lk, &m.left_id), "right": side(v, &m.right_kind, &m.right_id) })
                })
                .collect();
            Ok(json!(rows))
        }
        "receipt_get" => {
            let id = text(&args, "id")?;
            let r: Value = v
                .conn()
                .query_row("SELECT id,document_id,merchant,purchased_on,currency,subtotal_minor,tax_minor,total_minor FROM receipt WHERE id=?1", [id], |r| {
                    let cur: String = r.get(4)?;
                    let m = |x: Option<i64>| x.map(|x| json!({"minor": x, "currency": cur}));
                    Ok(json!({ "id": r.get::<_, String>(0)?, "document_id": r.get::<_, Option<String>>(1)?, "merchant": r.get::<_, String>(2)?, "date": r.get::<_, String>(3)?,
                               "currency": cur, "subtotal": m(r.get(5)?), "tax": m(r.get(6)?), "total": m(r.get(7)?) }))
                })
                .map_err(s)?;
            let mut st = v.conn().prepare("SELECT raw_text,product,quantity,unit,unit_price_minor,amount_minor,discount_minor FROM receipt_line WHERE receipt_id=?1 ORDER BY rowid").map_err(s)?;
            let cur = r["currency"].as_str().unwrap_or("CAD").to_string();
            let lines: Vec<Value> = st
                .query_map([id], |l| {
                    Ok(json!({ "raw_text": l.get::<_, String>(0)?, "product": l.get::<_, Option<String>>(1)?, "quantity": l.get::<_, String>(2)?, "unit": l.get::<_, Option<String>>(3)?,
                               "unit_price": l.get::<_, Option<i64>>(4)?.map(|x| json!({"minor": x, "currency": cur})),
                               "amount": {"minor": l.get::<_, i64>(5)?, "currency": cur}, "discount": {"minor": l.get::<_, i64>(6)?, "currency": cur}, "bbox": null }))
                })
                .map_err(s)?
                .filter_map(|x| x.ok())
                .collect();
            Ok(json!({ "receipt": r, "lines": lines }))
        }
        "pace" => to_json(lt_insights::pace(v, t, currency(&args)).map_err(s)?),
        "spending_dashboard" => {
            let cur = currency(&args);
            let months = args["months"].as_u64().unwrap_or(3).clamp(1, 24) as u32;
            let from = NaiveDate::from_ymd_opt(chrono::Datelike::year(&t), chrono::Datelike::month(&t), 1)
                .unwrap_or(t)
                .checked_sub_months(chrono::Months::new(months - 1))
                .unwrap_or(t);
            Ok(json!({
                "from": from, "to": t,
                "months": lt_money::spending::monthly_totals(v, 12, t, cur).map_err(s)?,
                "merchants": lt_money::spending::merchants(v, from, t, cur, 25).map_err(s)?,
                "subscriptions": lt_money::spending::subscriptions(v, t, cur).map_err(s)?,
                "weekday": lt_money::spending::weekday_spend(v, from, t, cur).map_err(s)?,
                "categories": lt_money::spending_by_category(v, from, t, cur).map_err(s)?,
                "income": lt_money::spending::recurring_income(v, t, cur).map_err(s)?,
            }))
        }
        "grocery_dashboard" => {
            let cur = currency(&args);
            let months = args["months"].as_u64().unwrap_or(3).clamp(1, 24) as u32;
            let from = NaiveDate::from_ymd_opt(chrono::Datelike::year(&t), chrono::Datelike::month(&t), 1)
                .unwrap_or(t)
                .checked_sub_months(chrono::Months::new(months - 1))
                .unwrap_or(t);
            to_json(lt_household::grocery::grocery_dashboard(v, from, t, cur).map_err(s)?)
        }

        // ---------- invest + watchers
        "holdings" => to_json(lt_invest::holdings(v, t).map_err(s)?),
        "rebalance" => {
            let base = base_currency(v);
            let rs = rates(v);
            let mut values: Vec<(String, i64)> = vec![];
            let mut missing_fx: Vec<String> = vec![];
            for h in lt_invest::holdings(v, t).map_err(s)? {
                let Some(mv) = h.market_value else { continue };
                let x = if mv.currency == base {
                    mv.minor
                } else {
                    match lt_core::find_rate(&rs, mv.currency, base, t) {
                        Some(r) => mv.convert(&r, lt_core::Rounding::HalfEven).map_err(s)?.minor,
                        None => {
                            if !missing_fx.contains(&h.symbol) { missing_fx.push(h.symbol.clone()); }
                            continue;
                        }
                    }
                };
                match values.iter_mut().find(|x| x.0 == h.symbol) {
                    Some(e) => e.1 += x,
                    None => values.push((h.symbol.clone(), x)),
                }
            }
            let mut st = v.conn().prepare("SELECT symbol,pct_bp FROM alloc_target ORDER BY pct_bp DESC").map_err(s)?;
            let mut targets: Vec<(String, i64)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(s)?.filter_map(|r| r.ok()).collect();
            let has_targets = !targets.is_empty();
            if !has_targets {
                // No targets yet: keep today's mix.
                let total: i64 = values.iter().map(|v| v.1).sum::<i64>().max(1);
                targets = values.iter().map(|(sym, x)| (sym.clone(), x * 10_000 / total)).collect();
                let diff = 10_000 - targets.iter().map(|t| t.1).sum::<i64>();
                if let Some(f) = targets.first_mut() { f.1 += diff; }
            }
            let cash = Money::parse(args["cash"].as_str().unwrap_or("0"), base).map_err(s)?.minor.max(0);
            Ok(json!({ "currency": base, "has_targets": has_targets, "buys": lt_invest::rebalance_with_cash(&values, &targets, cash), "missing_fx": missing_fx }))
        }
        "acb" => to_json(lt_invest::adjusted_cost_base(v, t).map_err(s)?),
        "exposure" => to_json(lt_invest::exposure(v, t).map_err(s)?),
        "dividends" => to_json(lt_invest::dividends(v, date(&args, "from", t - chrono::Duration::days(365)), t).map_err(s)?),
        "watchlist" => to_json(lt_invest::watchlist(v, Utc::now()).map_err(s)?),
        "watch_add" => {
            let sym = text(&args, "symbol")?.trim().to_uppercase();
            if !lt_quotes::markets::valid_symbol(&sym) {
                return Err("that symbol doesn't look right (examples: AAPL, VFV.TO, BTCUSD)".into());
            }
            let venue = lt_quotes::markets::venue(&sym);
            let (ex, cur) = match venue {
                "Toronto" => ("TSX", Currency::CAD),
                "London" => ("LSE", Currency::new("GBP").map_err(s)?),
                "Tokyo" => ("TSE", Currency::new("JPY").map_err(s)?),
                "Frankfurt" | "Paris" => ("EU", Currency::new("EUR").map_err(s)?),
                _ => ("US", Currency::USD),
            };
            let new = lt_core::new_id();
            v.execute(lt_invest::InvestCmd::AddSecurity { id: new.clone(), symbol: sym.clone(), exchange: ex.into(), name: None, currency: cur }.into_command()).map_err(s)?;
            let sid: String = v.conn().query_row("SELECT id FROM security WHERE symbol=?1 AND exchange=?2", [sym.as_str(), ex], |r| r.get(0)).map_err(s)?;
            to_json(v.execute(lt_invest::InvestCmd::AddWatch { id: lt_core::new_id(), security_id: sid, note: args["note"].as_str().map(str::to_string) }.into_command()).map_err(s)?)
        }
        "quotes_refresh" => {
            let keys = quote_keys(v);
            if keys.is_empty() {
                return Err("add a price service key in Settings first".into());
            }
            let syms = lt_invest::symbols_to_price(v).map_err(s)?;
            let names: Vec<String> = syms.iter().map(|x| x.1.clone()).collect();
            // Manual refresh still respects free-plan limits, but not the "market closed" pause.
            let pace = lt_quotes::Pace { every_min: 1, background: false };
            drop(guard);
            let (quotes, problems) = {
                let mut pacer = state.pacer.lock().unwrap_or_else(|e| e.into_inner());
                lt_quotes::refresh(&names, &keys, &pace, &mut pacer, Utc::now())
            };
            let mut guard = state.session.lock().unwrap_or_else(|e| e.into_inner());
            let sess = guard.as_mut().ok_or("locked")?;
            let n = record_quotes(sess, &syms, &quotes);
            lt_radar::run(&mut sess.vault, Utc::now(), today(), chrono::Timelike::hour(&Local::now())).map_err(s)?;
            Ok(json!({ "updated": n, "problems": problems }))
        }
        "market_status" => {
            let now = Utc::now();
            Ok(json!({
                "toronto": lt_quotes::markets::open_now("X.TO", now),
                "new_york": lt_quotes::markets::open_now("X", now),
                "holiday_ca": lt_quotes::markets::holiday(t, "ca"),
                "holiday_us": lt_quotes::markets::holiday(t, "us"),
            }))
        }

        // ---------- household
        "deadlines" => {
            let days = args["days"].as_i64().unwrap_or(60);
            let mut list = lt_household::upcoming_deadlines(v, t, days).map_err(s)?;
            // Tax dates live in the same list so they show up everywhere bills do.
            if v.enabled(lt_tax::KEY).map_err(s)? {
                let ty = if t <= lt_tax::limits::rrsp_deadline(chrono::Datelike::year(&t) - 1) { chrono::Datelike::year(&t) - 1 } else { chrono::Datelike::year(&t) };
                for (id, title, due) in [
                    ("tax-rrsp", format!("RRSP deadline for {ty}"), lt_tax::limits::rrsp_deadline(ty)),
                    ("tax-file", format!("File {} taxes", chrono::Datelike::year(&t) - 1), lt_tax::limits::filing_deadline(chrono::Datelike::year(&t) - 1)),
                    ("tax-fhsa", "FHSA counts for this year until".to_string(), NaiveDate::from_ymd_opt(chrono::Datelike::year(&t), 12, 31).unwrap_or(t)),
                ] {
                    let left = (due - t).num_days();
                    if (0..=days).contains(&left) {
                        list.push(lt_household::Deadline { id: id.into(), title, kind: "tax".into(), due_on: due, days_left: left, amount: None });
                    }
                }
                list.sort_by_key(|d| d.due_on);
            }
            // Yearly subscriptions: a heads-up before they renew.
            let al = lt_money::spending::aliases(v).map_err(s)?;
            for r in lt_money::recurring_charges(v, 800, t).map_err(s)? {
                let left = (r.next_expected - t).num_days();
                if r.cadence_days >= 300 && (0..=days.min(30)).contains(&left) {
                    list.push(lt_household::Deadline { id: format!("renew-{}", r.counterparty), title: format!("{} renews", lt_money::spending::display_name(&al, &r.counterparty)), kind: "renewal".into(), due_on: r.next_expected, days_left: left, amount: Some(r.latest) });
                }
            }
            list.sort_by_key(|d| d.due_on);
            to_json(list)
        }
        "price_history" => to_json(lt_household::price_history(v, text(&args, "product")?).map_err(s)?),
        "inflation" => to_json(lt_household::personal_inflation(v, text(&args, "base")?, text(&args, "compare")?).map_err(s)?),
        "ownership_cost" => to_json(lt_household::ownership_cost(v, text(&args, "asset_id")?, t).map_err(s)?),
        "assets" => {
            let mut st = v.conn().prepare("SELECT id,name,kind,currency FROM asset ORDER BY name").map_err(s)?;
            let rows: Vec<Value> = st.query_map([], |r| Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?, "currency": r.get::<_, String>(3)?}))).map_err(s)?.filter_map(|r| r.ok()).collect();
            Ok(json!(rows))
        }
        "products" => {
            let mut st = v
                .conn()
                .prepare("SELECT l.product, COUNT(*) FROM receipt_line l JOIN receipt r ON r.id=l.receipt_id WHERE r.review='accepted' AND l.product IS NOT NULL GROUP BY l.product ORDER BY 2 DESC LIMIT 300")
                .map_err(s)?;
            let rows: Vec<Value> = st.query_map([], |r| Ok(json!({"product": r.get::<_, String>(0)?, "times": r.get::<_, i64>(1)?}))).map_err(s)?.filter_map(|r| r.ok()).collect();
            Ok(json!(rows))
        }

        // ---------- radar
        "alerts" => to_json(lt_radar::alerts(v, args["unseen"] == true).map_err(s)?),
        "alerts_seen" => {
            let ids: Vec<String> = serde_json::from_value(arg(&args, "ids")?.clone()).map_err(s)?;
            lt_radar::mark_seen(v, &ids).map_err(s)?;
            Ok(json!(true))
        }
        "rules" => {
            let mut st = v.conn().prepare("SELECT id,name,spec_json,enabled,last_fired FROM rule ORDER BY name").map_err(s)?;
            let rows: Vec<Value> = st
                .query_map([], |r| {
                    Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "spec": serde_json::from_str::<Value>(&r.get::<_, String>(2)?).unwrap_or(Value::Null), "enabled": r.get::<_, bool>(3)?, "last_fired": r.get::<_, Option<String>>(4)?}))
                })
                .map_err(s)?
                .filter_map(|r| r.ok())
                .collect();
            Ok(json!(rows))
        }

        // ---------- simulator (pure math, no vault writes)
        "simulate" => {
            // The person's own assumptions unless the screen sent what-if values.
            let a: lt_sim::Assumptions = match serde_json::from_value(args["assumptions"].clone()) {
                Ok(a) => a,
                Err(_) => lt_sim::store::assumptions(&lt_sim::store::list(v, t).map_err(s)?),
            };
            let n = |k: &str| args[k].as_i64().unwrap_or(0);
            match text(&args, "kind")? {
                "runway" => Ok(json!({ "months": lt_sim::job_loss_runway(n("savings"), n("expenses"), n("other_income"), &a) })),
                "grow" => to_json(lt_sim::grow(n("start"), n("monthly"), n("years").clamp(1, 60) as u32, &a)),
                "afford" => Ok(json!({ "months": lt_sim::affordability(n("price"), n("cash"), n("buffer_months").clamp(0, 24) as u32, n("expenses"), n("surplus")) })),
                "rent" => Ok(json!({ "rent": lt_sim::rent_after(n("rent"), args["pct"].as_f64().unwrap_or(0.025), n("years").clamp(1, 30) as u32) })),
                "stress" => {
                    let (after, months) = lt_sim::market_stress(n("value"), args["drop"].as_f64().unwrap_or(0.3).clamp(0.0, 0.95), &a);
                    Ok(json!({ "after": after, "months_to_recover": months }))
                }
                _ => Err("unknown simulation".into()),
            }
        }

        // ---------- vault
        "backup" => {
            let dest = PathBuf::from(text(&args, "path")?);
            backup::export(v, &sess.keys, &sess.vk, &dest)?;
            v.meta_set("last_backup", &Utc::now().to_rfc3339()).map_err(s)?;
            Ok(json!(true))
        }
        "conflicts" => to_json(v.conflicts().map_err(s)?),
        "export_csv" => {
            let from = date(&args, "from", t - chrono::Duration::days(365));
            let to = date(&args, "to", t);
            let dest = PathBuf::from(text(&args, "path")?);
            let mut w = csv::Writer::from_path(&dest).map_err(s)?;
            w.write_record(["date", "account", "payee", "memo", "category", "amount", "currency", "status", "transfer"]).map_err(s)?;
            let mut st = v
                .conn()
                .prepare(
                    "SELECT t.posted_on,a.name,COALESCE(t.counterparty,''),COALESCE(t.memo,''),COALESCE(c.name,''),t.amount_minor,t.currency,t.status,t.transfer_group IS NOT NULL
                     FROM txn_line t JOIN account a ON a.id=t.account_id LEFT JOIN category c ON c.id=t.category_id WHERE t.posted_on BETWEEN ?1 AND ?2 AND (?3 OR t.status!='void') ORDER BY t.posted_on, t.id, t.part",
                )
                .map_err(s)?;
            // Removed lines are left out unless asked for, so summing the amount column gives the real total.
            let mut rows = st.query(rusqlite::params![from.to_string(), to.to_string(), args["include_void"] == true]).map_err(s)?;
            while let Some(r) = rows.next().map_err(s)? {
                let cur: String = r.get(6).map_err(s)?;
                let amt = Money::from_minor(r.get(5).map_err(s)?, Currency::new(&cur).unwrap_or(Currency::CAD));
                // Guard against spreadsheet formula injection in payee/memo text.
                let safe = |x: String| if x.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{x}") } else { x };
                w.write_record([
                    r.get::<_, String>(0).map_err(s)?,
                    safe(r.get(1).map_err(s)?),
                    safe(r.get(2).map_err(s)?),
                    safe(r.get(3).map_err(s)?),
                    safe(r.get(4).map_err(s)?),
                    amt.to_decimal().to_string(),
                    cur,
                    r.get::<_, String>(7).map_err(s)?,
                    r.get::<_, bool>(8).map_err(s)?.to_string(),
                ])
                .map_err(s)?;
            }
            w.flush().map_err(s)?;
            Ok(json!(true))
        }

        // ---------- sync (preview)
        "sync_now" => {
            // Off until the key-sharing and device-removal design is fixed (see sync/src/lib.rs notes).
            if SYNC_DISABLED {
                return Err("Sync between devices is switched off in this version while it's being rebuilt. Your data stays on this computer.".into());
            }
            if !v.enabled("sync").unwrap_or(false) && args["force"] != true {
                return Err("sync is a preview; switch it on in Vault first".into());
            }
            let folder = PathBuf::from(text(&args, "folder")?);
            let me_pub = sess.device_public();
            let membership = lt_sync::load_membership(&sess.vault).map_err(s)?;
            let mut sy = lt_sync::Sync {
                vault: &mut sess.vault,
                me: &sess.device,
                me_pub,
                vault_id: sess.keys.vault_id.clone(),
                epoch_key: sess.vk.clone(),
                old_keys: Default::default(),
            };
            if membership.devices.is_empty() {
                sy.init(&folder).map_err(s)?;
            }
            let (applied, conflicts, rejected) = sy.pull(&folder).map_err(s)?;
            let pushed = sy.push(&folder).map_err(s)?;
            Ok(json!({ "pushed": pushed, "applied": applied, "conflicts": conflicts, "rejected": rejected }))
        }

        other => Err(format!("unknown request '{other}'")),
    }
}
