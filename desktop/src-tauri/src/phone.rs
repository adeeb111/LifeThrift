//! The phone link: a folder the person picks (synced by Google Drive, OneDrive,
//! iCloud or Dropbox, or copied by cable). The PC writes one locked summary
//! there; the phone drops locked receipt photos back. Nothing listens on the
//! network and no server sees the contents.
//!
//!   LifeThrift.ltphone          summary, written by the PC
//!   receipt-….ltreceipt         photos sealed on the phone, read and removed by the PC
use chrono::{Datelike, Local, NaiveDate};
use lt_core::{Currency, Money, Vault};
use lt_crypto::phone::{self, Kind, PhoneKey};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const SUMMARY: &str = "LifeThrift.ltphone";
const RECEIPT_EXT: &str = "ltreceipt";
const MAX_PHOTO: u64 = 20 * 1024 * 1024;
/// How often the summary is refreshed while the app is open (sooner after a change).
const EVERY: Duration = Duration::from_secs(5 * 60);

static LAST: Mutex<Option<(Instant, String)>> = Mutex::new(None);

pub fn folder(v: &Vault) -> Option<PathBuf> {
    v.meta_get("phone_folder").ok().flatten().filter(|d| !d.is_empty()).map(PathBuf::from)
}

pub fn key(v: &Vault) -> Option<PhoneKey> {
    v.meta_get("phone_key").ok().flatten().and_then(|k| PhoneKey::from_hex(&k).ok())
}

fn money(m: Money) -> String {
    let neg = m.minor < 0;
    let a = m.minor.unsigned_abs();
    let whole = (a / 100).to_string();
    let mut grouped = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    let sym = match m.currency.code() {
        "CAD" | "USD" => "$".to_string(),
        c => format!("{c} "),
    };
    format!("{}{sym}{grouped}.{:02}", if neg { "−" } else { "" }, a % 100)
}

/// The small, read-only summary the phone shows. Same shape as mobile/src/snapshot.ts.
pub fn build(v: &Vault, t: NaiveDate) -> Result<Value, String> {
    let s = |e: lt_core::CoreError| e.to_string();
    let cur = crate::api::base_currency(v);
    let p = lt_insights::pace(v, t, cur).map_err(s)?;
    let b = lt_insights::briefing(v, t, cur, &crate::api::rates(v)).map_err(s)?;
    let buf = lt_insights::health::buffer_days(v, t, cur).ok();
    let first = t.with_day(1).unwrap_or(t);

    // Needs you: worst first, as on the PC's Overview.
    let mut needs: Vec<Value> = vec![];
    for d in b.due_soon.iter().filter(|d| d.days_left <= 3) {
        let when = match d.days_left {
            n if n < 0 => "late".to_string(),
            0 => "today".into(),
            1 => "tomorrow".into(),
            n => format!("in {n} days"),
        };
        needs.push(json!({ "icon": "calendar", "text": d.title, "detail": when, "warn": true }));
    }
    if let Ok(found) = lt_insights::found::money_found(v, first, t, cur) {
        let found = serde_json::to_value(&found).unwrap_or_default();
        for i in found["items"].as_array().into_iter().flatten().filter(|i| i["fixed"] != true && i["kind"] != "new_repeating").take(3) {
            let (ic, why) = match i["kind"].as_str().unwrap_or("") {
                "duplicate" => ("copy", "charged twice"),
                "fee" => ("landmark", "fees"),
                "after_cancel" => ("x", "after you cancelled"),
                _ => ("arrow-up-right", "price went up"),
            };
            let amt: Option<Money> = serde_json::from_value(i["amount"].clone()).ok();
            needs.push(json!({ "icon": ic, "text": i["title"], "detail": format!("{why} · {}", amt.map(money).unwrap_or_default()) }));
        }
    }
    if b.review_queue > 0 {
        needs.push(json!({ "icon": "receipt", "text": format!("{} to review", b.review_queue) }));
    }
    for a in b.alerts.iter().take(3) {
        needs.push(json!({ "icon": "bell", "text": a.title, "detail": a.detail }));
    }

    // Why: the same reasons as the PC, with the shop lines pre-worded.
    let w = lt_insights::why::why(v, t, cur).map_err(s)?;
    let m0 = |minor: i64| money(Money::from_minor(minor, cur)).trim_end_matches(".00").to_string();
    let reasons: Vec<Value> = w
        .reasons
        .iter()
        .map(|r| {
            let shops: Vec<Value> = r
                .shops
                .iter()
                .take(8)
                .map(|sh| {
                    let visits = if sh.base_count > 0 && sh.this_count > 0 {
                        format!("{} → {} visits", sh.base_count, sh.this_count)
                    } else if sh.this_count > 0 {
                        format!("{} visit{}", sh.this_count, if sh.this_count > 1 { "s" } else { "" })
                    } else {
                        "none now".into()
                    };
                    let each = match (sh.base_avg, sh.this_avg) {
                        (Some(a), Some(b)) if a.minor != b.minor => format!(" · {} → {} each", m0(a.minor), m0(b.minor)),
                        _ => String::new(),
                    };
                    json!({ "name": sh.name, "delta": sh.delta, "visits": visits + &each })
                })
                .collect();
            json!({ "key": r.key, "delta": r.delta, "shops": shops })
        })
        .collect();

    // Spending this month: categories, each with its top shops.
    let cats = lt_money::spending_by_category(v, first, t, cur).map_err(s)?;
    let shops = lt_money::spending::merchants(v, first, t, cur, 200).unwrap_or_default();
    let categories: Vec<Value> = cats
        .iter()
        .filter(|c| c.spent.minor > 0)
        .take(12)
        .map(|c| {
            let mut mine: Vec<_> = shops.iter().filter(|m| m.category.as_deref() == Some(c.name.as_str()) || (m.category.is_none() && c.name == "Uncategorized")).collect();
            mine.sort_by_key(|m| -m.total.minor);
            json!({ "name": c.name, "spent": c.spent, "shops": mine.iter().take(6).map(|m| json!({ "name": m.name, "spent": m.total })).collect::<Vec<_>>() })
        })
        .collect();
    let total: i64 = cats.iter().map(|c| c.spent.minor).sum();

    // Last few bank lines, names cleaned the same way as the PC's lists.
    let al = lt_money::spending::aliases(v).unwrap_or_default();
    let mut st = v
        .conn()
        .prepare(
            "SELECT t.posted_on,t.amount_minor,t.currency,COALESCE(pp.name,t.counterparty,t.memo,''),c.name
             FROM txn t LEFT JOIN category c ON c.id=t.category_id LEFT JOIN txn_party pp ON pp.txn_id=t.id
             WHERE t.status!='void' AND t.transfer_group IS NULL AND t.posted_on<=?1
             ORDER BY t.posted_on DESC, t.created_at DESC LIMIT 15",
        )
        .map_err(|e| e.to_string())?;
    let recent: Vec<Value> = st
        .query_map([t.to_string()], |r| {
            let c: String = r.get(2)?;
            let raw: String = r.get(3)?;
            Ok(json!({
                "date": r.get::<_, String>(0)?,
                "name": lt_money::spending::display_name(&al, &raw),
                "amount": Money::from_minor(r.get(1)?, Currency::new(&c).unwrap_or(cur)),
                "category": r.get::<_, Option<String>>(4)?,
            }))
        })
        .map_err(|e| e.to_string())?
        .filter_map(|r| r.ok())
        .collect();

    let received: Vec<String> = v.meta_get("phone_received").ok().flatten().and_then(|x| serde_json::from_str(&x).ok()).unwrap_or_default();
    Ok(json!({
        "version": 1,
        "made_at": Local::now().format("%Y-%m-%dT%H:%M:%S").to_string(),
        "today": {
            "status": p.status, "left_at_end": p.projected_net, "safe_per_day": p.safe_per_day, "bills_left": p.bills_left,
            "buffer_days": buf.map(|b| b.days).unwrap_or(0), "saving_pct": p.savings_rate_pct, "spent": p.spent_so_far,
            "plan": p.projected_income, "day": p.day, "days_in_month": p.days_in_month, "low_data": p.low_data,
        },
        "needs": needs,
        "why": { "this_label": w.this_label, "base_label": w.base_label, "this_total": w.this_total, "base_total": w.base_total, "reasons": reasons },
        "spending": { "label": format!("{} so far", t.format("%B")), "total": Money::from_minor(total, cur), "categories": categories },
        "recent": recent,
        "received": received,
    }))
}

/// Write the summary if it changed (or `force`). Returns true when a file was written.
pub fn write(v: &Vault, force: bool) -> Result<bool, String> {
    let (Some(dir), Some(k)) = (folder(v), key(v)) else { return Ok(false) };
    if !dir.is_dir() {
        return Err("the phone folder isn't there any more".into());
    }
    let mut snap = build(v, Local::now().date_naive())?;
    // Compare without the time stamp so an unchanged summary isn't re-uploaded every few minutes.
    let made = snap["made_at"].take();
    let hash = lt_parsers::sha256_hex(snap.to_string().as_bytes());
    let target = dir.join(SUMMARY);
    {
        let last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if !force && target.exists() {
            if let Some((at, h)) = last.as_ref() {
                if *h == hash || at.elapsed() < EVERY {
                    return Ok(false);
                }
            }
        }
    }
    snap["made_at"] = made;
    let sealed = phone::seal(&k, Kind::Summary, snap.to_string().as_bytes()).map_err(|e| e.to_string())?;
    // Write then rename, so a sync app never uploads half a file.
    let tmp = dir.join(format!(".{SUMMARY}.tmp"));
    std::fs::write(&tmp, &sealed).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), hash));
    let _ = v.meta_set("phone_written", &Local::now().format("%Y-%m-%dT%H:%M:%S").to_string());
    Ok(true)
}

/// Next write happens on the next check, not in 5 minutes.
pub fn changed() {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn image_ext(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if b.starts_with(b"\x89PNG") {
        Some("png")
    } else if b.len() > 12 && &b[4..8] == b"ftyp" {
        Some("heic")
    } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

fn list<T: serde::de::DeserializeOwned + Default>(v: &Vault, k: &str) -> T {
    v.meta_get(k).ok().flatten().and_then(|x| serde_json::from_str(&x).ok()).unwrap_or_default()
}

/// One pass, every 30 s while unlocked: open photos sealed on the phone, then
/// refresh the summary. Each photo is read like any dropped receipt and lands
/// in review (nothing is accepted without a click); the vault keeps its own
/// encrypted copy, the shared folder's copy is removed. The session lock is
/// not held while the reader runs. Returns how many receipts came in.
pub fn cycle(state: &crate::AppState) -> usize {
    let lock = || state.session.lock().unwrap_or_else(|e| e.into_inner());
    let (dir, k, bad, cur, data_dir) = {
        let g = lock();
        let Some(s) = g.as_ref() else { return 0 };
        let (Some(dir), Some(k)) = (folder(&s.vault), key(&s.vault)) else { return 0 };
        (dir, k, list::<Vec<String>>(&s.vault, "phone_bad"), crate::api::base_currency(&s.vault), s.data_dir.clone())
    };
    let mut got = 0;
    let mut newly_bad = vec![];
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten().take(200) {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some(RECEIPT_EXT) {
            continue;
        }
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let Ok(meta) = e.metadata() else { continue };
        // Still syncing down, too big, or already known to be unreadable.
        let fresh = meta.modified().ok().and_then(|m| m.elapsed().ok()).map(|d| d.as_secs() < 5).unwrap_or(true);
        if fresh || meta.len() > MAX_PHOTO || bad.contains(&name) {
            continue;
        }
        let opened = std::fs::read(&p).ok().and_then(|b| phone::open(&k, Kind::Receipt, &b).ok());
        let Some((img, ext)) = opened.and_then(|i| image_ext(&i).map(|x| (i, x))) else {
            newly_bad.push(name);
            continue;
        };
        // The reader works on files: a short-lived copy in the hand-off folder, removed right after.
        let inbox = data_dir.join("inbox");
        let tmp = inbox.join(format!("pasted-phone-{}.{ext}", &lt_core::new_id()[..8]));
        if std::fs::create_dir_all(&inbox).and_then(|_| std::fs::write(&tmp, &*img)).is_err() {
            continue;
        }
        let parsed = crate::worker::run("receipt", &tmp, &json!({ "currency": cur.code() }));
        let _ = std::fs::remove_file(&tmp);
        let draft = parsed.map(|p| p["draft"].clone()).unwrap_or(Value::Null);
        let mut g = lock();
        let Some(s) = g.as_mut() else { return got };
        if save(&mut s.vault, &img, &name, &draft, cur).is_ok() {
            let _ = std::fs::remove_file(&p);
            let mut received: Vec<String> = list(&s.vault, "phone_received");
            received.push(name);
            if received.len() > 30 {
                received.drain(..received.len() - 30);
            }
            let _ = s.vault.meta_set("phone_received", &serde_json::to_string(&received).unwrap_or_default());
            changed();
            got += 1;
        }
    }
    let mut g = lock();
    let Some(s) = g.as_mut() else { return got };
    if !newly_bad.is_empty() {
        let mut b: Vec<String> = list(&s.vault, "phone_bad");
        b.extend(newly_bad);
        if b.len() > 200 {
            b.drain(..b.len() - 200);
        }
        let _ = s.vault.meta_set("phone_bad", &serde_json::to_string(&b).unwrap_or_default());
    }
    let _ = write(&s.vault, false);
    got
}

/// Keep the photo in the vault and put what the reader found into review.
fn save(v: &mut Vault, img: &[u8], name: &str, draft: &Value, cur: Currency) -> Result<(), String> {
    let doc = lt_core::new_id();
    let sha = lt_parsers::sha256_hex(img);
    let out = v
        .execute(lt_capture::CaptureCmd::StoreDocument { id: doc.clone(), kind: "receipt".into(), file_name: Some(name.into()), mime: None, bytes: img.to_vec(), sha256: sha }.into_command())
        .map_err(|e| e.to_string())?;
    if out.skipped_duplicates == 1 {
        return Ok(()); // same photo sent twice
    }
    let mut r: lt_capture::Receipt = match serde_json::from_value(draft["receipt"].clone()) {
        Ok(r) => r,
        // Couldn't read it all: keep what was found; the person finishes it in review.
        Err(_) => lt_capture::Receipt {
            id: String::new(),
            document_id: None,
            merchant: draft["merchant"].as_str().unwrap_or("Receipt from phone").to_string(),
            purchased_on: draft["date"].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()).unwrap_or_else(|| Local::now().date_naive()),
            currency: cur,
            subtotal: None,
            tax: serde_json::from_value(draft["tax"].clone()).ok(),
            total: serde_json::from_value(draft["total"].clone()).unwrap_or(Money::from_minor(0, cur)),
            lines: serde_json::from_value(draft["lines"].clone()).unwrap_or_default(),
        },
    };
    r.id = lt_core::new_id();
    r.document_id = Some(doc);
    for l in r.lines.iter_mut() {
        l.product = Some(lt_household::item_name(v, &l.raw_text));
    }
    v.execute(lt_capture::CaptureCmd::SaveReceipt { receipt: r }.into_command()).map_err(|e| e.to_string())?;
    let _ = lt_capture::reconcile::find_matches(v);
    Ok(())
}

/// Turn the link off: forget the key and take the summary out of the shared folder.
pub fn off(v: &Vault) {
    if let Some(dir) = folder(v) {
        let _ = std::fs::remove_file(dir.join(SUMMARY));
    }
    for k in ["phone_folder", "phone_key", "phone_written", "phone_bad"] {
        let _ = v.meta_set(k, "");
    }
    changed();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_words() {
        assert_eq!(money(Money::from_minor(123456, Currency::CAD)), "$1,234.56");
        assert_eq!(money(Money::from_minor(-5, Currency::CAD)), "−$0.05");
        assert_eq!(money(Money::from_minor(100000000, Currency::CAD)), "$1,000,000.00");
    }

    use lt_core::{Account, AccountKind, CoreCmd};
    use lt_money::{MoneyCmd, NewTxn};

    // Made-up shops and amounts only.
    fn vault_with_spending() -> Vault {
        let mut v = Vault::open_in_memory("dev-a", crate::session::features()).unwrap();
        let cad = |m| Money::from_minor(m, Currency::CAD);
        let today = Local::now().date_naive();
        v.execute(CoreCmd::CreateAccount { account: Account { id: "chq".into(), name: "Chequing".into(), institution: None, kind: AccountKind::Chequing, currency: Currency::CAD, opening: cad(100000), opening_date: today - chrono::Duration::days(90) } }.into_command()).unwrap();
        for (i, (who, minor)) in [("SAMPLE CAFE", -575), ("FRESH MARKET", -6412), ("PAYROLL", 290000)].iter().enumerate() {
            let t = NewTxn { posted_on: today, amount: cad(*minor), counterparty: Some(who.to_string()), memo: None, source_ref: Some(format!("t{i}")) };
            v.execute(MoneyCmd::AddTransaction { id: format!("t{i}"), account_id: "chq".into(), txn: t, source_kind: "csv".into() }.into_command()).unwrap();
        }
        v
    }

    #[test]
    fn summary_written_locked_and_opens() {
        let v = vault_with_spending();
        let dir = std::env::temp_dir().join(format!("lt-phone-{}", lt_core::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let k = PhoneKey::derive("correct horse", [3; 16], 100_000);
        v.meta_set("phone_folder", &dir.to_string_lossy()).unwrap();
        v.meta_set("phone_key", &k.to_hex()).unwrap();
        assert!(write(&v, true).unwrap());
        let sealed = std::fs::read(dir.join(SUMMARY)).unwrap();
        assert!(!String::from_utf8_lossy(&sealed).contains("FRESH"), "summary must not be readable");
        let snap: Value = serde_json::from_slice(&phone::open(&k, Kind::Summary, &sealed).unwrap()).unwrap();
        assert_eq!(snap["version"], 1);
        assert!(snap["today"]["safe_per_day"]["minor"].is_i64());
        assert_eq!(snap["recent"].as_array().unwrap().len(), 3);
        assert!(snap["spending"]["total"]["minor"].as_i64().unwrap() >= 6987);
        // Unchanged: not rewritten. Off: file gone.
        assert!(!write(&v, false).unwrap());
        off(&v);
        assert!(!dir.join(SUMMARY).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unread_photo_still_lands_in_review() {
        let mut v = vault_with_spending();
        save(&mut v, &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3], "receipt-1.ltreceipt", &Value::Null, Currency::CAD).unwrap();
        let (n, merchant): (i64, String) = v.conn().query_row("SELECT COUNT(*), MAX(merchant) FROM receipt WHERE review!='accepted'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!((n, merchant.as_str()), (1, "Receipt from phone"));
        // Same photo again: kept once.
        save(&mut v, &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3], "receipt-1.ltreceipt", &Value::Null, Currency::CAD).unwrap();
        let n: i64 = v.conn().query_row("SELECT COUNT(*) FROM receipt", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }

    #[test]
    fn photo_types() {
        assert_eq!(image_ext(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(image_ext(b"hello world!!"), None);
    }
}
