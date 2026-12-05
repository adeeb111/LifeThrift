//! A plain one-or-more-page PDF of an invoice, quote or credit note. Written by hand:
//! Helvetica, black on white, no fonts embedded, no outside libraries.

use serde_json::Value;

const W: f64 = 612.0; // US Letter, points
const H: f64 = 792.0;
const LEFT: f64 = 56.0;
const RIGHT: f64 = W - 56.0;

/// WinAnsi code for characters outside Latin-1 that it does have (€, curly quotes, dashes, •…).
fn winansi(c: char) -> Option<u8> {
    Some(match c {
        '€' => 0x80, '‚' => 0x82, 'ƒ' => 0x83, '„' => 0x84, '…' => 0x85, '†' => 0x86, '‡' => 0x87, 'ˆ' => 0x88, '‰' => 0x89,
        'Š' => 0x8A, '‹' => 0x8B, 'Œ' => 0x8C, 'Ž' => 0x8E, '‘' => 0x91, '’' => 0x92, '“' => 0x93, '”' => 0x94, '•' => 0x95,
        '–' => 0x96, '—' => 0x97, '˜' => 0x98, '™' => 0x99, 'š' => 0x9A, '›' => 0x9B, 'œ' => 0x9C, 'ž' => 0x9E, 'Ÿ' => 0x9F,
        _ => return None,
    })
}

/// Text for a PDF string. Every char returned is below 256 and is written as one WinAnsi byte;
/// anything WinAnsi lacks prints as '?'.
fn esc(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '(' => "\\(".to_string(),
            ')' => "\\)".to_string(),
            '\\' => "\\\\".to_string(),
            c if (c as u32) < 32 => " ".to_string(),
            c if (0x80..0xA0).contains(&(c as u32)) => "?".to_string(),
            c if (c as u32) < 256 => c.to_string(),
            c => winansi(c).map(|b| char::from(b).to_string()).unwrap_or_else(|| "?".to_string()),
        })
        .collect()
}

/// Rough Helvetica width (good enough to right-align numbers).
fn width(s: &str, size: f64) -> f64 {
    s.chars().map(|c| if c.is_ascii_digit() || c == '.' || c == ',' { 0.556 } else if c == ' ' { 0.278 } else { 0.55 }).sum::<f64>() * size
}

struct Page {
    ops: String,
    y: f64,
}

impl Page {
    fn text(&mut self, x: f64, y: f64, size: f64, bold: bool, s: &str) {
        let f = if bold { "F2" } else { "F1" };
        self.ops.push_str(&format!("BT /{f} {size} Tf {x:.1} {y:.1} Td ({}) Tj ET\n", esc(s)));
    }
    fn right(&mut self, x: f64, y: f64, size: f64, bold: bool, s: &str) {
        self.text(x - width(s, size), y, size, bold, s);
    }
    fn rule(&mut self, y: f64) {
        self.ops.push_str(&format!("0.6 G 0.5 w {LEFT:.1} {y:.1} m {RIGHT:.1} {y:.1} l S 0 G\n"));
    }
}

fn money(minor: i64, cur: &str) -> String {
    let exp = lt_core::Currency::new(cur).map(|c| c.exponent()).unwrap_or(2);
    let neg = minor < 0;
    let m = minor.unsigned_abs();
    let div = 10u64.pow(exp);
    let whole = (m / div).to_string();
    let mut grouped = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let frac = if exp > 0 { format!(".{:0width$}", m % div, width = exp as usize) } else { String::new() };
    format!("{}{grouped}{frac} {cur}", if neg { "-" } else { "" })
}

fn wrap(s: &str, max: usize) -> Vec<String> {
    let mut out = vec![];
    for para in s.lines() {
        let mut line = String::new();
        // A word longer than the column is broken into pieces.
        let words: Vec<String> = para
            .split_whitespace()
            .flat_map(|w| w.chars().collect::<Vec<_>>().chunks(max.max(1)).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>())
            .collect();
        for word in &words {
            if !line.is_empty() && line.len() + 1 + word.len() > max {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word.as_str());
        }
        out.push(line);
    }
    out
}

/// PDF bytes for a paper from [`crate::paper`].
pub fn render(d: &Value) -> Vec<u8> {
    let cur = d["currency"].as_str().unwrap_or("CAD").to_string();
    let title = match (d["kind"].as_str(), d["status"].as_str()) {
        (_, Some("draft")) | (_, Some("template")) => "DRAFT",
        (Some("quote"), _) => "QUOTE",
        (Some("credit"), _) => "CREDIT NOTE",
        _ => "INVOICE",
    };
    let mut pages: Vec<Page> = vec![Page { ops: String::new(), y: H - 64.0 }];
    let p = pages.last_mut().unwrap();
    p.text(LEFT, p.y, 20.0, true, title);
    if let Some(n) = d["number"].as_str() {
        p.right(RIGHT, p.y, 12.0, true, n);
    }
    p.y -= 30.0;
    // From / to
    let block = |v: &Value| -> Vec<String> {
        let mut l = vec![v["name"].as_str().unwrap_or("").to_string()];
        if let Some(a) = v["address"].as_str() {
            l.extend(a.lines().map(str::to_string));
        }
        if let Some(e) = v["email"].as_str() {
            l.push(e.to_string());
        }
        if let Some(t) = v["tax_id"].as_str().filter(|t| !t.is_empty()) {
            l.push(format!("GST/HST Reg. No. {t}"));
        }
        l
    };
    let (from, to) = (block(&d["from"]), block(&d["to"]));
    p.text(LEFT, p.y, 9.0, true, "FROM");
    p.text(W / 2.0, p.y, 9.0, true, "BILL TO");
    p.y -= 14.0;
    for i in 0..from.len().max(to.len()) {
        if let Some(s) = from.get(i) {
            p.text(LEFT, p.y, 10.0, i == 0, s);
        }
        if let Some(s) = to.get(i) {
            p.text(W / 2.0, p.y, 10.0, i == 0, s);
        }
        p.y -= 13.0;
    }
    p.y -= 8.0;
    if d["kind"] == "credit" {
        if let Some(n) = d["from_number"].as_str() {
            p.text(LEFT, p.y, 10.0, false, &format!("Credits invoice {n}"));
            p.y -= 13.0;
        }
    }
    let dates = [("Issued", d["issued_on"].as_str()), ("Due", d["due_on"].as_str())];
    for (k, v) in dates {
        if let Some(v) = v {
            p.text(LEFT, p.y, 10.0, false, &format!("{k}: {v}"));
            p.y -= 13.0;
        }
    }
    p.y -= 10.0;
    let header = |p: &mut Page| {
        p.text(LEFT, p.y, 9.0, true, "DESCRIPTION");
        p.right(340.0, p.y, 9.0, true, "QTY");
        p.right(420.0, p.y, 9.0, true, "PRICE");
        p.right(470.0, p.y, 9.0, true, "TAX");
        p.right(RIGHT, p.y, 9.0, true, "AMOUNT");
        p.y -= 6.0;
        p.rule(p.y);
        p.y -= 14.0;
    };
    header(pages.last_mut().unwrap());
    for l in d["lines"].as_array().into_iter().flatten() {
        let desc = wrap(l["description"].as_str().unwrap_or(""), 46);
        if pages.last().unwrap().y - 13.0 * (desc.len() as f64) < 120.0 {
            pages.push(Page { ops: String::new(), y: H - 64.0 });
            header(pages.last_mut().unwrap());
        }
        let p = pages.last_mut().unwrap();
        let bp = l["tax_bp"].as_i64().unwrap_or(0);
        p.right(340.0, p.y, 10.0, false, l["qty"].as_str().unwrap_or(""));
        p.right(420.0, p.y, 10.0, false, &money(l["unit_minor"].as_i64().unwrap_or(0), &cur).replace(&format!(" {cur}"), ""));
        p.right(470.0, p.y, 10.0, false, &if bp % 100 == 0 { format!("{}%", bp / 100) } else { format!("{:.2}%", bp as f64 / 100.0) });
        p.right(RIGHT, p.y, 10.0, false, &money(l["net"].as_i64().unwrap_or(0), &cur).replace(&format!(" {cur}"), ""));
        for s in desc {
            p.text(LEFT, p.y, 10.0, false, &s);
            p.y -= 13.0;
        }
    }
    // Totals and notes need room; start a new page rather than run off the bottom.
    let notes = d["notes"].as_str().map(|n| wrap(n, 90)).unwrap_or_default();
    if pages.last().unwrap().y - 140.0 < 56.0 {
        pages.push(Page { ops: String::new(), y: H - 64.0 });
    }
    let p = pages.last_mut().unwrap();
    p.rule(p.y + 6.0);
    p.y -= 8.0;
    p.text(380.0, p.y, 10.0, false, "Subtotal");
    p.right(RIGHT, p.y, 10.0, false, &money(d["subtotal"].as_i64().unwrap_or(0), &cur));
    p.y -= 14.0;
    // Tax shown per rate, named the way a Canadian invoice names it.
    let mut by_rate: std::collections::BTreeMap<i64, i64> = Default::default();
    for l in d["lines"].as_array().into_iter().flatten() {
        let bp = l["tax_bp"].as_i64().unwrap_or(0);
        if bp > 0 {
            *by_rate.entry(bp).or_default() += l["tax"].as_i64().unwrap_or(0);
        }
    }
    for (bp, t) in by_rate {
        let pct = if bp % 100 == 0 { format!("{}%", bp / 100) } else { format!("{:.3}%", bp as f64 / 100.0).trim_end_matches('0').to_string() };
        let name = match bp {
            1300 | 1400 | 1500 => "HST",
            500 => "GST",
            _ => "Tax",
        };
        p.text(380.0, p.y, 10.0, false, &format!("{name} {pct}"));
        p.right(RIGHT, p.y, 10.0, false, &money(t, &cur));
        p.y -= 14.0;
    }
    p.text(380.0, p.y, 10.0, true, "Total");
    p.right(RIGHT, p.y, 10.0, true, &money(d["total"].as_i64().unwrap_or(0), &cur));
    p.y -= 14.0;
    let paid: i64 = d["payments"].as_array().into_iter().flatten().map(|x| x["amount"].as_i64().unwrap_or(0)).sum();
    let credited = d["credited"].as_i64().unwrap_or(0);
    if credited > 0 {
        p.text(380.0, p.y, 10.0, false, "Credited");
        p.right(RIGHT, p.y, 10.0, false, &money(-credited, &cur));
        p.y -= 14.0;
    }
    if paid > 0 {
        p.text(380.0, p.y, 10.0, false, "Paid");
        p.right(RIGHT, p.y, 10.0, false, &money(-paid, &cur));
        p.y -= 14.0;
    }
    if paid > 0 || credited > 0 {
        p.text(380.0, p.y, 10.0, true, "Balance due");
        p.right(RIGHT, p.y, 10.0, true, &money(d["total"].as_i64().unwrap_or(0) - paid - credited, &cur));
        p.y -= 14.0;
    }
    if !notes.iter().all(|n| n.trim().is_empty()) {
        pages.last_mut().unwrap().y -= 12.0;
        for s in notes {
            // Long notes carry on to a new page.
            if pages.last().unwrap().y < 56.0 {
                pages.push(Page { ops: String::new(), y: H - 64.0 });
            }
            let p = pages.last_mut().unwrap();
            p.text(LEFT, p.y, 9.0, false, &s);
            p.y -= 12.0;
        }
    }

    // Assemble: catalog, pages, fonts, one content stream per page.
    let mut objs: Vec<String> = vec![];
    let n = pages.len();
    // 1 catalog, 2 pages, 3 F1, 4 F2, then per page: page obj, content obj
    objs.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 5 + i * 2)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")));
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into());
    objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".into());
    for (i, pg) in pages.iter().enumerate() {
        let mut ops = pg.ops.clone();
        if n > 1 {
            ops.push_str(&format!("BT /F1 8 Tf {:.1} 40 Td ({} / {n}) Tj ET\n", RIGHT - 24.0, i + 1));
        }
        objs.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {} 0 R >>", 6 + i * 2));
        // Every char here is below 256 (see `esc`) and is written as one byte.
        objs.push(format!("<< /Length {} >>\nstream\n{ops}\nendstream", ops.chars().count()));
    }
    // Write with Latin-1 bytes (WinAnsi), keeping offsets exact.
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = vec![];
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(o.chars().map(|c| if (c as u32) < 256 { c as u32 as u8 } else { b'?' }));
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).bytes());
    for off in offsets {
        out.extend(format!("{off:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).bytes());
    out
}
