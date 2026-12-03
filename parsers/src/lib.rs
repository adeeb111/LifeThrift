//! LifeThrift importers. These run inside the `lt-parse` worker process so a
//! malicious or broken file can crash or hang only the worker, never the vault.

pub mod bank_csv;
pub mod broker;
pub mod ocr;
pub mod ofx;
pub mod pdf;
pub mod receipt;
pub mod amazon;
pub mod sample;
pub mod statement;
pub mod notice;

use serde::Serialize;

#[derive(Debug, thiserror::Error, Serialize)]
pub enum ParseError {
    #[error("{0}")]
    Format(String),
    #[error("file too large: {0}")]
    TooLarge(String),
    #[error("not supported: {0}")]
    Unsupported(String),
    #[error("OCR: {0}")]
    Ocr(String),
}

pub type Result<T> = std::result::Result<T, ParseError>;

pub const MAX_FILE_BYTES: usize = 50 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Pdf,
    Png,
    Jpeg,
    Heic,
    Webp,
    Tiff,
    Ofx,
    Csv,
    /// A saved email (.eml) or a mailbox export (.mbox).
    Email,
}

/// Decide by content, not by file name. Anything else is refused.
pub fn sniff(bytes: &[u8]) -> Result<FileKind> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err(ParseError::TooLarge("over 50 MB".into()));
    }
    let head = &bytes[..bytes.len().min(512)];
    let kind = if head.starts_with(b"%PDF-") {
        FileKind::Pdf
    } else if head.starts_with(b"\x89PNG\r\n\x1a\n") {
        FileKind::Png
    } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
        FileKind::Jpeg
    } else if head.len() > 12 && &head[4..8] == b"ftyp" && [&b"heic"[..], b"heix", b"mif1", b"heim"].contains(&&head[8..12]) {
        FileKind::Heic
    } else if head.starts_with(b"RIFF") && head.len() > 12 && &head[8..12] == b"WEBP" {
        FileKind::Webp
    } else if head.starts_with(b"II*\0") || head.starts_with(b"MM\0*") {
        FileKind::Tiff
    } else if String::from_utf8_lossy(head).to_ascii_uppercase().contains("OFXHEADER") || String::from_utf8_lossy(head).to_ascii_uppercase().contains("<OFX>") {
        FileKind::Ofx
    } else if head.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        // Compound File: an Outlook .msg (old Office documents share this, and are refused when read).
        FileKind::Email
    } else if looks_like_email(head) {
        FileKind::Email
    } else if std::str::from_utf8(head).is_ok() && head.contains(&b',') {
        FileKind::Csv
    } else if head.starts_with(b"PK\x03\x04") {
        return Err(ParseError::Unsupported("archives aren't imported; unzip first".into()));
    } else {
        return Err(ParseError::Unsupported("unknown file type".into()));
    };
    Ok(kind)
}

fn looks_like_email(head: &[u8]) -> bool {
    let t = String::from_utf8_lossy(head);
    if t.starts_with("From ") {
        return true; // mbox
    }
    let headers = ["Received:", "Return-Path:", "Delivered-To:", "MIME-Version:", "Subject:", "From:", "Date:", "Message-ID:", "X-"];
    t.lines().take(12).filter(|l| headers.iter().any(|h| l.starts_with(h))).count() >= 2
}

/// What a bank line is, independent of the file it came from: "row:2026-11-02:-1299:NETFLIX COM".
pub(crate) fn content_key(date: chrono::NaiveDate, minor: i64, desc: &str) -> String {
    let d: String = desc.to_uppercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { ' ' }).collect();
    format!("row:{date}:{minor}:{}", d.split_whitespace().collect::<Vec<_>>().join(" "))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(Sha256::digest(bytes))
}

pub(crate) fn title_case(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub use lt_household::normalize_product;
