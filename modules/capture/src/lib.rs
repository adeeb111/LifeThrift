//! Capture: documents, extractions, receipts, and matching them to transactions.

pub mod reconcile;

use chrono::NaiveDate;
use lt_core::{Command, CoreError, Currency, Feature, Id, Money, Outcome, Result};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const KEY: &str = "capture";
pub const MAX_DOCUMENT_BYTES: usize = 50 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptLine {
    pub raw_text: String,
    pub product: Option<String>,
    pub quantity: String,
    pub unit: Option<String>,
    pub unit_price: Option<Money>,
    pub amount: Money,
    pub discount: Money,
    /// [x, y, w, h] on the source page, when OCR provided it.
    pub bbox: Option<[f32; 4]>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Receipt {
    pub id: Id,
    pub document_id: Option<Id>,
    pub merchant: String,
    pub purchased_on: NaiveDate,
    pub currency: Currency,
    pub subtotal: Option<Money>,
    pub tax: Option<Money>,
    pub total: Money,
    pub lines: Vec<ReceiptLine>,
}

impl Receipt {
    /// Lines minus discounts plus tax must equal the total, or the receipt stays in review.
    pub fn sums_match(&self) -> bool {
        // i128: a receipt read from a hostile file can hold amounts whose sum overflows i64.
        let lines: i128 = self.lines.iter().map(|l| l.amount.minor as i128 - l.discount.minor as i128).sum();
        let tax = self.tax.map(|t| t.minor as i128).unwrap_or(0);
        let gross: i128 = self.lines.iter().map(|l| l.amount.minor as i128).sum();
        let total = self.total.minor as i128;
        let exact = match self.subtotal {
            Some(sub) => sub.minor as i128 == lines && sub.minor as i128 + tax == total,
            None => lines + tax == total,
        };
        // Lines already shown after the discount ("$10.00", "You save $2.00"): they add up on their own.
        exact || (!self.lines.is_empty() && gross + tax == total && self.subtotal.map_or(true, |s| s.minor as i128 == gross))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum CaptureCmd {
    /// `bytes` never enters the audit log; sync moves the blob separately.
    StoreDocument {
        id: Id,
        kind: String,
        file_name: Option<String>,
        mime: Option<String>,
        #[serde(default, with = "b64")]
        bytes: Vec<u8>,
        sha256: String,
    },
    SaveExtraction { id: Id, document_id: Id, parser: String, parser_version: String, fields_json: String, confidence: f64 },
    SaveReceipt { receipt: Receipt },
    AcceptReceipt { id: Id },
    RejectReceipt { id: Id },
    /// Carries the pair (not a local suggestion id) so it replays on other devices.
    ResolveMatch { left_kind: String, left_id: Id, right_kind: String, right_id: Id, accept: bool },
}

mod b64 {
    use serde::{Deserialize, Deserializer, Serializer};
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        let mut o = String::with_capacity(v.len() * 4 / 3 + 4);
        for c in v.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= c.len() { o.push(T[(n >> (18 - 6 * i) & 63) as usize] as char) } else { o.push('=') }
            }
        }
        s.serialize_str(&o)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        let mut out = Vec::with_capacity(s.len() * 3 / 4);
        let (mut buf, mut bits) = (0u32, 0);
        for ch in s.bytes().filter(|b| *b != b'=') {
            let v = T.iter().position(|t| *t == ch).ok_or_else(|| serde::de::Error::custom("bad base64"))? as u32;
            buf = buf << 6 | v;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((buf >> bits & 0xFF) as u8);
            }
        }
        Ok(out)
    }
}

impl CaptureCmd {
    pub fn into_command(self) -> Command {
        Command::new(KEY, &self).expect("serializable")
    }
}

pub struct CaptureFeature;

fn bad<T>(m: &str) -> Result<T> {
    Err(CoreError::Invalid(m.into()))
}

impl Feature for CaptureFeature {
    fn key(&self) -> &'static str {
        KEY
    }
    fn label(&self) -> &'static str {
        "Capture"
    }
    fn icon(&self) -> &'static str {
        "scan"
    }
    fn depends_on(&self) -> &'static [&'static str] {
        &["money"]
    }
    fn migrations(&self) -> &'static [(u32, &'static str)] {
        &[(1, include_str!("../schema/001.sql"))]
    }

    fn audit_body(&self, cmd: &Command) -> serde_json::Value {
        let mut b = cmd.body.clone();
        if b.get("cmd").and_then(|c| c.as_str()) == Some("store_document") {
            b["bytes"] = serde_json::Value::String(String::new());
        }
        b
    }

    fn validate(&self, cmd: &Command) -> Result<()> {
        match cmd.parse::<CaptureCmd>()? {
            CaptureCmd::StoreDocument { bytes, sha256, .. } => {
                if bytes.len() > MAX_DOCUMENT_BYTES {
                    return bad("document over 50 MB");
                }
                // Replays arrive without bytes; the blob is attached by sync after a hash check.
                if !bytes.is_empty() && hex::encode(Sha256::digest(&bytes)) != sha256 {
                    return bad("document hash mismatch");
                }
                Ok(())
            }
            CaptureCmd::SaveExtraction { confidence, .. } if !(0.0..=1.0).contains(&confidence) => bad("confidence must be 0..1"),
            CaptureCmd::SaveReceipt { receipt } => {
                if receipt.merchant.trim().is_empty() {
                    return bad("receipt needs a store name");
                }
                if receipt.lines.len() > 1000 {
                    return bad("receipt has too many lines");
                }
                if receipt.lines.iter().any(|l| l.amount.currency != receipt.currency) || receipt.total.currency != receipt.currency {
                    return bad("receipt currency mismatch");
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn apply(&self, tx: &Transaction, cmd: &Command) -> Result<Outcome> {
        let mut out = Outcome::default();
        let now = lt_core::event_time();
        match cmd.parse::<CaptureCmd>()? {
            CaptureCmd::StoreDocument { id, kind, file_name, mime, bytes, sha256 } => {
                let existing: Option<String> = tx.query_row("SELECT id FROM document WHERE sha256=?1", params![sha256], |r| r.get(0)).optional()?;
                if let Some(e) = existing {
                    out.skipped_duplicates = 1;
                    out.message = Some(e);
                } else if bytes.is_empty() {
                    out.message = Some("awaiting attachment".into());
                } else {
                    tx.execute(
                        "INSERT INTO document(id,sha256,kind,file_name,mime,bytes,blob,imported_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
                        params![id, sha256, kind, file_name, mime, bytes.len() as i64, bytes, now],
                    )?;
                    out.inserted = 1;
                }
            }
            CaptureCmd::SaveExtraction { id, document_id, parser, parser_version, fields_json, confidence } => {
                tx.execute(
                    "INSERT INTO extraction(id,document_id,parser,parser_version,fields_json,confidence,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7)
                     ON CONFLICT(id) DO NOTHING",
                    params![id, document_id, parser, parser_version, fields_json, confidence, now],
                )?;
            }
            CaptureCmd::SaveReceipt { receipt: r } => {
                let review = if r.sums_match() { "needs_review" } else { "mismatch" };
                tx.execute(
                    "INSERT INTO receipt(id,document_id,merchant,purchased_on,currency,subtotal_minor,tax_minor,total_minor,review)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
                     ON CONFLICT(id) DO UPDATE SET merchant=excluded.merchant,purchased_on=excluded.purchased_on,subtotal_minor=excluded.subtotal_minor,
                       tax_minor=excluded.tax_minor,total_minor=excluded.total_minor,currency=excluded.currency,
                       document_id=COALESCE(excluded.document_id,receipt.document_id),
                       -- An accepted receipt saved again with the same total and still adding up stays accepted.
                       review=CASE WHEN receipt.review='accepted' AND excluded.review='needs_review' AND receipt.total_minor=excluded.total_minor
                                   THEN 'accepted' ELSE excluded.review END",
                    params![r.id, r.document_id, r.merchant, r.purchased_on.to_string(), r.currency.code(), r.subtotal.map(|m| m.minor), r.tax.map(|m| m.minor), r.total.minor, review],
                )?;
                tx.execute("DELETE FROM receipt_line WHERE receipt_id=?1", params![r.id])?;
                for (i, l) in r.lines.iter().enumerate() {
                    tx.execute(
                        "INSERT INTO receipt_line(id,receipt_id,raw_text,product,quantity,unit,unit_price_minor,amount_minor,discount_minor,bbox)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                        params![format!("{}-{i}", r.id), r.id, l.raw_text, l.product, l.quantity, l.unit, l.unit_price.map(|m| m.minor), l.amount.minor, l.discount.minor, l.bbox.map(|b| serde_json::to_string(&b).unwrap_or_default())],
                    )?;
                }
                out.inserted = 1;
                if review == "mismatch" {
                    out.message = Some("items don't add up to the total; kept for review".into());
                }
            }
            CaptureCmd::AcceptReceipt { id } => {
                let review: String = tx
                    .query_row("SELECT review FROM receipt WHERE id=?1", params![id], |r| r.get(0))
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound(format!("receipt {id}")))?;
                if review == "mismatch" {
                    return bad("fix the receipt lines before accepting");
                }
                tx.execute("UPDATE receipt SET review='accepted' WHERE id=?1", params![id])?;
            }
            CaptureCmd::RejectReceipt { id } => {
                tx.execute("UPDATE receipt SET review='rejected' WHERE id=?1", params![id])?;
            }
            CaptureCmd::ResolveMatch { left_kind, left_id, right_kind, right_id, accept } => {
                tx.execute(
                    "INSERT INTO match_suggestion(id,left_kind,left_id,right_kind,right_id,reason,score,state) VALUES(?1,?2,?3,?4,?5,'you decided',1.0,?6)
                     ON CONFLICT(left_kind,left_id,right_kind,right_id) DO UPDATE SET state=excluded.state",
                    params![lt_core::new_id(), left_kind, left_id, right_kind, right_id, if accept { "accepted" } else { "rejected" }],
                )?;
                if accept {
                    match (left_kind.as_str(), right_kind.as_str()) {
                        ("receipt", "txn") => {
                            tx.execute("UPDATE receipt SET matched_txn=?2 WHERE id=?1", params![left_id, right_id])?;
                        }
                        // Same line imported twice: keep the first, void the second.
                        ("txn", "txn") => {
                            lt_money::check_open(tx, &right_id)?;
                            tx.execute("UPDATE txn SET status='void' WHERE id=?1", params![right_id])?;
                        }
                        ("transfer", "txn") => {
                            if !lt_core::replaying() && (lt_money::is_split(tx, &left_id)? || lt_money::is_split(tx, &right_id)?) {
                                return bad("a split line can't be a transfer: undo the split first");
                            }
                            tx.execute("DELETE FROM txn_split WHERE txn_id IN (?1,?2)", params![left_id, right_id])?;
                            // Same group id on every device.
                            tx.execute("UPDATE txn SET transfer_group=?1 WHERE id IN (?2,?3)", params![format!("tg-{left_id}-{right_id}"), left_id, right_id])?;
                        }
                        _ => return bad("unknown match kind"),
                    }
                    tx.execute(
                        "UPDATE match_suggestion SET state='rejected' WHERE state='open' AND (left_id IN (?1,?2) OR right_id IN (?1,?2))",
                        params![left_id, right_id],
                    )?;
                }
            }
        }
        Ok(out)
    }
}

/// Attach a document that arrived by sync (its StoreDocument replayed without bytes).
pub fn attach_synced_document(v: &mut lt_core::Vault, id: &str, sha256: &str, kind: &str, file_name: Option<&str>, mime: Option<&str>, bytes: &[u8]) -> Result<()> {
    if hex::encode(Sha256::digest(bytes)) != sha256 {
        return bad("attachment hash mismatch");
    }
    v.with_local_tx(|tx| {
        tx.execute(
            "INSERT OR IGNORE INTO document(id,sha256,kind,file_name,mime,bytes,blob,imported_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![id, sha256, kind, file_name, mime, bytes.len() as i64, bytes, chrono::Utc::now().to_rfc3339()],
        )?;
        Ok(())
    })
}

pub type DocumentRow = (String, String, Option<String>, Option<String>, Vec<u8>);

pub fn document_bytes(v: &lt_core::Vault, id: &str) -> Result<Option<DocumentRow>> {
    Ok(v.conn()
        .query_row("SELECT sha256,kind,file_name,mime,blob FROM document WHERE id=?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .optional()?)
}

#[derive(Debug, Serialize)]
pub struct ReceiptSummary {
    pub id: Id,
    pub merchant: String,
    pub purchased_on: String,
    pub total: Money,
    pub review: String,
    pub matched: bool,
    pub has_image: bool,
}

pub fn receipts(v: &lt_core::Vault, limit: i64) -> Result<Vec<ReceiptSummary>> {
    let mut st = v.conn().prepare(
        "SELECT id,merchant,purchased_on,total_minor,currency,review,matched_txn IS NOT NULL,document_id IS NOT NULL FROM receipt ORDER BY purchased_on DESC LIMIT ?1",
    )?;
    let rows = st.query_map(params![limit], |r| {
        let cur: String = r.get(4)?;
        Ok(ReceiptSummary {
            id: r.get(0)?,
            merchant: r.get(1)?,
            purchased_on: r.get(2)?,
            total: Money::from_minor(r.get(3)?, Currency::new(&cur).unwrap_or(Currency::CAD)),
            review: r.get(5)?,
            matched: r.get(6)?,
            has_image: r.get(7)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}
