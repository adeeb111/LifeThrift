//! Parser worker. The app runs this as a separate process with a timeout:
//!   lt-parse <op> <file> [json-args]
//! It reads one file, prints one JSON result, and exits. It never opens the vault
//! and never touches the network.

use chrono::Local;
use lt_core::Currency;
use lt_parsers::*;
use serde_json::{json, Value};
use std::collections::HashMap;

/// What the app sees when a reader panics: never the panic text (it holds source paths).
const PANIC_REPLY: &str = r#"{"ok":false,"error":"couldn't read this file"}"#;

fn main() {
    // Quiet panics. Release builds abort on panic, so there the hook itself sends the reply
    // and exits before the abort; debug builds unwind into catch_unwind below.
    std::panic::set_hook(Box::new(|_| {
        if cfg!(panic = "abort") {
            use std::io::Write;
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "{PANIC_REPLY}");
            let _ = out.flush();
            std::process::exit(2);
        }
    }));
    let args: Vec<String> = std::env::args().collect();
    let v = match std::panic::catch_unwind(|| run(&args).map_err(|e| e.to_string())) {
        Ok(Ok(v)) => json!({ "ok": true, "result": v }),
        Ok(Err(e)) => json!({ "ok": false, "error": e }),
        Err(_) => {
            println!("{PANIC_REPLY}");
            std::process::exit(2);
        }
    };
    println!("{v}");
}

fn run(args: &[String]) -> std::result::Result<Value, Box<dyn std::error::Error>> {
    let op = args.get(1).ok_or("usage: lt-parse <op> <file> [args]")?;
    let path = args.get(2).ok_or("missing file")?;
    let extra: Value = args.get(3).map(|s| serde_json::from_str(s)).transpose()?.unwrap_or(json!({}));
    let meta = std::fs::metadata(path)?;
    if meta.len() as usize > MAX_FILE_BYTES {
        return Err("file over 50 MB".into());
    }
    let bytes = std::fs::read(path)?;
    let kind = sniff(&bytes)?;
    let cur = Currency::new(extra["currency"].as_str().unwrap_or("CAD"))?;
    let today = Local::now().date_naive();
    let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();

    Ok(match op.as_str() {
        "sniff" => json!({ "kind": kind, "sha256": sha256_hex(&bytes), "bytes": bytes.len() }),
        "bank_detect" => {
            let preset = extra["preset"].as_str().and_then(bank_csv::preset);
            serde_json::to_value(match preset {
                Some(p) => p,
                None => bank_csv::detect(&bytes)?,
            })?
        }
        "bank_parse" => {
            let mut mapping: bank_csv::Mapping = serde_json::from_value(extra["mapping"].clone())?;
            let mut out = bank_csv::parse(&bytes, &mapping, cur, &name)?;
            // Card exports differ: some show purchases as positive. On a card most lines are
            // purchases, so if most came out as money in, the file uses that style: flip it.
            if extra["charges_positive"].as_bool().unwrap_or(false) {
                if let bank_csv::AmountStyle::Signed { col } = mapping.amount {
                    let ins = out.rows.iter().filter(|r| r.amount.minor > 0).count();
                    if ins * 2 > out.rows.len() {
                        mapping.amount = bank_csv::AmountStyle::SignedInverted { col };
                        out = bank_csv::parse(&bytes, &mapping, cur, &name)?;
                    }
                }
            }
            serde_json::to_value(out)?
        }
        "ofx" => serde_json::to_value(ofx::parse(&bytes)?)?,
        // PDF bank statement (text layer) or a screenshot of a banking app.
        "statement" => {
            let charges_positive = extra["charges_positive"].as_bool().unwrap_or(false);
            let parsed = match kind {
                FileKind::Pdf => statement::parse_pdf_statement(&pdf::text_lines(&bytes)?, cur),
                FileKind::Png | FileKind::Jpeg | FileKind::Heic | FileKind::Webp | FileKind::Tiff => {
                    statement::parse_app_screenshot(&ocr::default_engine().recognize(&bytes)?, cur, charges_positive, today)
                }
                _ => return Err("not a PDF statement or screenshot".into()),
            };
            serde_json::to_value(parsed)?
        }
        "amazon" => serde_json::to_value(amazon::parse(&bytes, cur)?)?,
        // Saved emails / mailbox export: e-Transfers, card payments, trades, dividends, tax filings, receipts.
        "email" => {
            if kind != FileKind::Email {
                return Err("not an email or mailbox file".into());
            }
            serde_json::to_value(notice::read(&bytes, cur))?
        }
        // Scrambled layout of a statement we couldn't read, for the user to share.
        "sample" => {
            let lines = match kind {
                FileKind::Pdf => pdf::text_lines(&bytes)?,
                FileKind::Png | FileKind::Jpeg | FileKind::Heic | FileKind::Webp | FileKind::Tiff => ocr::default_engine().recognize(&bytes)?,
                _ => String::from_utf8_lossy(&bytes).lines().map(|t| receipt::TextLine { text: t.to_string(), bbox: None }).collect(),
            };
            let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7);
            json!({ "text": sample::anonymise(&lines, seed) })
        }
        "receipt" => {
            let lines = match kind {
                FileKind::Pdf => match pdf::text_lines(&bytes) {
                    Ok(l) => l,
                    Err(_) => return Err("scanned PDF: export the page as an image and import that".into()),
                },
                FileKind::Png | FileKind::Jpeg | FileKind::Heic | FileKind::Webp | FileKind::Tiff => ocr::default_engine().recognize(&bytes)?,
                _ => return Err("not a receipt image or PDF".into()),
            };
            let draft = receipt::parse(&lines, cur, today);
            json!({ "draft": draft, "lines": lines })
        }
        "broker" => {
            let account = extra["account_id"].as_str().ok_or("account_id needed")?.to_string();
            let mut seen: HashMap<String, (String, String)> = HashMap::new();
            let mut resolve = |sym: &str, c: Currency| {
                seen.entry(sym.to_string()).or_insert_with(|| (lt_core::new_id(), c.to_string())).0.clone()
            };
            let preview = broker::parse(&bytes, &account, &mut resolve)?;
            json!({ "preview": preview, "securities": seen })
        }
        other => return Err(format!("unknown op '{other}'").into()),
    })
}
