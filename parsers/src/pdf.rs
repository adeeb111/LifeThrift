//! Embedded-text extraction from PDF statements and e-receipts.
//! Prefer the PDF's own text over OCR when it has some. Active content is refused.

use crate::receipt::TextLine;
use crate::{ParseError, Result};

pub const MAX_PAGES: usize = 50;

pub fn has_active_content(bytes: &[u8]) -> bool {
    let needles: [&[u8]; 5] = [b"/JavaScript", b"/JS", b"/Launch", b"/EmbeddedFile", b"/RichMedia"];
    needles.iter().any(|n| bytes.windows(n.len()).any(|w| w == *n))
}

/// Deepest `[`/`<<` nesting accepted. lopdf's parser recurses per level, so a file with
/// 100k levels overflows the stack and kills the reader; real PDFs stay in single digits.
pub const MAX_NESTING: usize = 256;
/// Most bytes the non-image streams may inflate to, all together. lopdf and pdf-extract inflate
/// with no limit of their own, so a 1 MB file could otherwise ask for gigabytes.
pub const MAX_INFLATED: u64 = 64 * 1024 * 1024;

/// One linear pass over the raw file, before any parser sees it: refuses nesting past
/// [`MAX_NESTING`] and Flate streams that would inflate past [`MAX_INFLATED`].
/// Approximate by design (it doesn't resolve objects), erring on refusing hostile shapes.
pub fn precheck(bytes: &[u8]) -> Result<()> {
    let ws = |b: u8| matches!(b, b' ' | b'\t' | b'\r' | b'\n' | b'\x0c' | 0);
    let (mut i, mut depth, mut inflated) = (0usize, 0usize, 0u64);
    let mut obj_start = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                while i < bytes.len() && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
            }
            b'(' => {
                // String literal: balanced parentheses, backslash escapes.
                let mut level = 0usize;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' => i += 1,
                        b'(' => level += 1,
                        b')' => {
                            level -= 1;
                            if level == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
            }
            b'[' => depth += 1,
            b']' => depth = depth.saturating_sub(1),
            b'<' if bytes.get(i + 1) == Some(&b'<') => {
                depth += 1;
                i += 1;
            }
            b'<' => {
                // Hex string.
                while i < bytes.len() && bytes[i] != b'>' {
                    i += 1;
                }
            }
            b'>' if bytes.get(i + 1) == Some(&b'>') => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            b'o' if bytes[i..].starts_with(b"obj") && i > 0 && ws(bytes[i - 1]) => obj_start = i,
            b's' if bytes[i..].starts_with(b"stream") && i > 0 && (ws(bytes[i - 1]) || bytes[i - 1] == b'>') => {
                let mut body = i + 6;
                if bytes.get(body) == Some(&b'\r') {
                    body += 1;
                }
                if bytes.get(body) == Some(&b'\n') {
                    body += 1;
                }
                let end = find(&bytes[body..], b"endstream").map_or(bytes.len(), |e| body + e);
                let dict = &bytes[obj_start.max(i.saturating_sub(4096))..i];
                if find(dict, b"/FlateDecode").is_some() && find(dict, b"/Image").is_none() {
                    inflated += inflated_size(&bytes[body..end], MAX_INFLATED - inflated + 1);
                    if inflated > MAX_INFLATED {
                        return Err(ParseError::TooLarge("PDF streams unpack to more than 64 MB; refused for safety".into()));
                    }
                }
                i = end + 9;
                continue;
            }
            _ => {}
        }
        if depth > MAX_NESTING {
            return Err(ParseError::Unsupported("PDF is nested too deeply; refused for safety".into()));
        }
        i += 1;
    }
    Ok(())
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Bytes a zlib stream inflates to, counting at most `limit`, in constant memory.
fn inflated_size(data: &[u8], limit: u64) -> u64 {
    use std::io::Read;
    // Counted by hand, not io::copy: a bomb with a broken tail must still count what it produced.
    let mut z = flate2::read::ZlibDecoder::new(data).take(limit);
    let mut buf = vec![0u8; 64 * 1024];
    let mut n = 0u64;
    while let Ok(k @ 1..) = z.read(&mut buf) {
        n += k as u64;
    }
    n
}

pub fn text_lines(bytes: &[u8]) -> Result<Vec<TextLine>> {
    if has_active_content(bytes) {
        return Err(ParseError::Unsupported("PDF has scripts or embedded files; refused for safety".into()));
    }
    precheck(bytes)?;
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
