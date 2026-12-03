//! Embedded-text extraction from PDF statements and e-receipts.
//! Prefer the PDF's own text over OCR when it has some. Active content is refused.

use crate::receipt::TextLine;
use crate::{ParseError, Result};

pub const MAX_PAGES: usize = 50;

pub fn has_active_content(bytes: &[u8]) -> bool {
    let needles: [&[u8]; 5] = [b"/JavaScript", b"/JS", b"/Launch", b"/EmbeddedFile", b"/RichMedia"];
    needles.iter().any(|n| bytes.windows(n.len()).any(|w| w == *n))
}

pub fn text_lines(bytes: &[u8]) -> Result<Vec<TextLine>> {
    if has_active_content(bytes) {
        return Err(ParseError::Unsupported("PDF has scripts or embedded files; refused for safety".into()));
    }
    let doc = lopdf::Document::load_mem(bytes).map_err(|e| ParseError::Format(format!("pdf: {e}")))?;
    if doc.is_encrypted() {
        return Err(ParseError::Unsupported("password-protected PDF; save an unlocked copy first".into()));
    }
    let pages: Vec<u32> = doc.get_pages().keys().copied().collect();
    if pages.len() > MAX_PAGES {
        return Err(ParseError::TooLarge(format!("more than {MAX_PAGES} pages")));
    }
    // pdf-extract honours each font's ToUnicode map (bank statements use custom
    // font encodings that plain extraction turns into garbage). Runs in the worker process.
    let text = pdf_extract::extract_text_from_mem(bytes)
        .or_else(|_| doc.extract_text(&pages))
        .map_err(|e| ParseError::Format(format!("pdf text: {e}")))?;
    let lines: Vec<TextLine> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| TextLine { text: l.to_string(), bbox: None })
        .collect();
    if lines.len() < 3 {
        return Err(ParseError::Unsupported("PDF has no text layer (scanned); it will go through OCR".into()));
    }
    Ok(lines)
}
