//! Turns OCR lines (or a PDF's embedded text) into a draft receipt.
//! Never invents a field: if it can't read the total, the total is missing and
//! the receipt goes to review.

use chrono::{Datelike, NaiveDate};
use lt_capture::{Receipt, ReceiptLine};
use lt_core::new_id;
use lt_core::{Currency, Money};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextLine {
    pub text: String,
    /// [x, y, w, h] in page pixels, if the OCR engine gave one.
    pub bbox: Option<[f32; 4]>,
}

#[derive(Debug, Serialize)]
pub struct Draft {
    pub receipt: Option<Receipt>,
    pub merchant: Option<String>,
    pub date: Option<NaiveDate>,
    pub total: Option<Money>,
    pub subtotal: Option<Money>,
    pub tax: Option<Money>,
    pub lines: Vec<ReceiptLine>,
    pub sums_match: bool,
    /// 0..1, how sure we are overall. Shown as a small bar, not a number.
    pub confidence: f64,
    /// Plain words for the review screen: what's missing or doesn't add up.
    pub problems: Vec<String>,
}

impl Draft {
    /// After filling in a missing store or date from elsewhere (an email's sender
    /// and sent date), build the receipt and re-check it.
    pub fn complete(&mut self) {
        if let Some(r) = self.receipt.as_mut() {
            if let Some(m) = &self.merchant {
                r.merchant = m.clone();
            }
            if let Some(d) = self.date {
                r.purchased_on = d;
            }
        }
        if self.receipt.is_none() {
            if let (Some(m), Some(d), Some(t)) = (&self.merchant, self.date, self.total) {
                let cur = t.currency;
                self.receipt = Some(Receipt { id: new_id(), document_id: None, merchant: m.clone(), purchased_on: d, currency: cur, subtotal: self.subtotal, tax: self.tax, total: t, lines: self.lines.clone() });
            }
        }
        self.sums_match = self.receipt.as_ref().is_some_and(|r| r.sums_match());
        self.problems.retain(|p| !(p == "date not found" && self.date.is_some()) && !(p == "store name not found" && self.merchant.is_some()) && !(p == "items don't add up to the total" && self.sums_match));
        self.confidence = [self.merchant.is_some() as u8 as f64 * 0.15, self.date.is_some() as u8 as f64 * 0.15, self.total.is_some() as u8 as f64 * 0.2, (!self.lines.is_empty()) as u8 as f64 * 0.1, self.sums_match as u8 as f64 * 0.4].iter().sum();
    }
}

static PRICE: OnceLock<Regex> = OnceLock::new();
static QTY: OnceLock<Regex> = OnceLock::new();
static DATE: OnceLock<Regex> = OnceLock::new();

fn price_re() -> &'static Regex {
    // A price at the end of a line: 12.99, -3.00, 3.00-, $4.50, 1,299.00, optional tax flag letters after.
    // Indian grouping (1,23,456.00) and symbols ₹ Rs Tk ৳ £ € included.
    PRICE.get_or_init(|| Regex::new(r"(?i)(-?(?:\$\s?|₹|৳|£|€|rs\.?\s?|tk\.?\s?)?-?\d{1,3}(?:,\d{2,3})*\.\d{2}-?)\s*(?:[A-Z]{1,2}|\*)?\s*$").unwrap())
}

fn qty_re() -> &'static Regex {
    // "2 @ 3.99", "2 X 3.99", "1.234 kg @ $4.39/kg"
    QTY.get_or_init(|| Regex::new(r"(?i)(\d+(?:\.\d+)?)\s*(kg|lb|g|l|ea)?\s*[@x]\s*\$?(\d+\.\d{2})(?:\s*/\s*(kg|lb|g|l|ea))?").unwrap())
}

fn date_re() -> &'static Regex {
    DATE.get_or_init(|| {
        Regex::new(r"(\d{4}[-/.]\d{2}[-/.]\d{2}|\d{1,2}[-/.]\d{1,2}[-/.]\d{2,4}|\d{1,2}[-\s](?i:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*[-\s]\d{2,4}|(?i:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.?\s+\d{1,2},?\s+\d{4})").unwrap()
    })
}

const TOTAL_WORDS: &[&str] = &["total", "amount due", "balance due", "montant total", "net amount", "grand total", "net payable", "bill amount", "amount payable", "total payable", "net total", "amount paid", "approved amount", "final cost", "amount:", "summe", "gesamt", "suma", "razem"];
const SUBTOTAL_WORDS: &[&str] = &["subtotal", "sub total", "sub-total", "sous-total", "taxable", "gross amount", "total before"];
/// Registration and tax-ID lines (India GSTIN/HSN/FSSAI, Bangladesh BIN/Mushak): never items, never tax.
const ID_WORDS: &[&str] = &["gstin", "hsn", "fssai", "cin:", "bin no", "bin:", "mushak", "vat reg", "tin:", "pan:"];
const TAX_WORDS: &[&str] = &["hst", "gst", "pst", "qst", "tps", "tvq", "tax", "vat", "cgst", "sgst", "igst", "utgst", "cess", "mwst", "tva", "iva", "ptu"];
const DISCOUNT_WORDS: &[&str] = &["instant savings", "tpd", "discount", "coupon", "savings", "promo", "rabais", "disc", "offer", "rabatt", "remise"];
const SKIP_WORDS: &[&str] = &["visa", "mastercard", "debit", "change", "cash", "tend", "approved", "auth", "card #", "points", "member", "items sold", "thank", "you saved", "round off", "rounding", "initial charge", "page 1 of", "payment method", "bkash", "nagad", "upi", "paytm", "gstin", "bin no", "mushak", "hsn"];

fn has(text: &str, words: &[&str]) -> bool {
    let t = text.to_lowercase();
    words.iter().any(|w| t.contains(w))
}

fn price_re_all(text: &str) -> usize {
    static ANY: OnceLock<Regex> = OnceLock::new();
    ANY.get_or_init(|| Regex::new(r"\$\s?-?\d[\d,]*\.\d{2}").unwrap()).find_iter(text).count()
}

fn last_price(text: &str, cur: Currency) -> Option<Money> {
    let c = price_re().captures(text)?;
    let p = c[1].replace(' ', "").replace("$-", "-$");
    Money::parse(&p, cur).ok()
}

fn parse_date(s: &str, day_first: bool) -> Option<NaiveDate> {
    let cleaned = s.replace(['/', '.'], "-").replace(',', "");
    let us = ["%Y-%m-%d", "%m-%d-%Y", "%d-%m-%Y", "%m-%d-%y", "%d-%m-%y", "%y-%m-%d", "%b %d %Y", "%B %d %Y", "%d-%b-%Y", "%d-%b-%y", "%d %b %Y"];
    let eu = ["%Y-%m-%d", "%d-%m-%Y", "%d-%m-%y", "%m-%d-%Y", "%d-%b-%Y", "%d-%b-%y", "%d %b %Y", "%d %B %Y", "%b %d %Y"];
    for f in if day_first { &eu[..] } else { &us[..] } {
        if let Ok(d) = NaiveDate::parse_from_str(&cleaned, f) {
            // "%Y" happily reads "26" as the year 26; try the next format instead.
            if d.year() < 1990 || d.year() > 2200 {
                continue;
            }
            return Some(d);
        }
    }
    None
}

/// Bengali and Devanagari digits -> 0-9 (some Bangladeshi and Indian receipts print them).
fn ascii_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '০'..='৯' => char::from_digit(c as u32 - '০' as u32, 10).unwrap_or(c),
            '०'..='९' => char::from_digit(c as u32 - '०' as u32, 10).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// Email receipts arrive as table cells ("| Total | | $67.80 |") or as one very
/// long line (fuel receipts). Turn both into ordinary receipt lines.
fn prepare(lines: &[TextLine]) -> Vec<TextLine> {
    static CUT: OnceLock<Regex> = OnceLock::new();
    let cut = CUT.get_or_init(|| Regex::new(r"\$\s?\d[\d,]*\.\d{2}\b").unwrap());
    let mut out = vec![];
    for l in lines {
        let t = ascii_digits(&l.text).replace('|', " ");
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        let t = t.trim_matches(|c: char| c == '*' || c.is_whitespace()).to_string();
        // A rule line ("--------") alone is noise; a "1.00-" or "-0.75" is a discount, keep it.
        if t.is_empty() || t.chars().all(|c| c == '-' || c == '=' || c == ' ') {
            continue;
        }
        if t.len() <= 150 {
            out.push(TextLine { text: t, bbox: l.bbox });
            continue;
        }
        let mut start = 0;
        for m in cut.find_iter(&t) {
            out.push(TextLine { text: t[start..m.end()].trim().to_string(), bbox: None });
            start = m.end();
        }
        if start < t.len() {
            out.push(TextLine { text: t[start..].trim().to_string(), bbox: None });
        }
    }
    out
}

/// A line that is only a price ("$10.00"), or a price with codes ("Item #: 11112222 H $20.00").
fn label_of(t: &str) -> String {
    let rest = price_re().replace(t, "");
    let rest = rest.trim().trim_start_matches(|c: char| c == '-' || c == '*' || c.is_whitespace());
    let rest = rest.strip_prefix("Item #:").unwrap_or(rest);
    rest.split_whitespace()
        .filter(|w| !(w.chars().all(|c| c.is_ascii_digit() || c == '#') || (w.len() == 1 && w.chars().all(|c| c.is_ascii_uppercase())) || matches!(*w, "CA" | "US" | "C")))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn parse(lines: &[TextLine], currency: Currency, today: NaiveDate) -> Draft {
    let lines: Vec<TextLine> = prepare(lines);
    let lines = &lines[..];
    // US and Canadian receipts print month first; most others print the day first.
    let day_first = !matches!(currency.code(), "USD" | "CAD");
    let mut problems = vec![];
    // A known chain anywhere near the top wins ("SURVEY.WALMART.CA" above the store block).
    if lines.iter().any(|l| has(&l.text, &["patient pays"])) {
        let any = lines.iter().take(12).find_map(|l| lt_money::merchants::brand(&l.text)).map(|b| b.name.to_string());
        return pharmacy(lines, currency, today, day_first, any);
    }
    // Only header lines (before the first price) can name the store: "ROGERS GOLDEN SYRUP 5.49" is a product.
    let first_price = lines.iter().position(|l| price_re().is_match(&l.text) || price_re_all(&l.text) > 0).unwrap_or(lines.len());
    let welcome = |t: &str| has(t, &["welcome", "thank you for shopping at", "thanks for shopping at"]);
    let known = lines
        .iter()
        .take(first_price.min(3))
        .chain(lines.iter().take(12).filter(|l| welcome(&l.text)))
        .find_map(|l| lt_money::merchants::brand(&l.text))
        .map(|b| b.name.to_string());
    let merchant = known.or_else(|| lines
        .iter()
        .take(6)
        .map(|l| l.text.trim())
        .filter(|t| !has(t, &["page ", "order number", "order summary", "invoice", "transaction approved", "digital receipt", "here is your", "here's your"]) || has(t, &["receipt from", "thank you for choosing"]))
        .filter(|t| { let l = t.to_lowercase(); !["hi ", "hi,", "hello", "dear ", "thanks", "thank you,", "thank you for your"].iter().any(|g| l.starts_with(g)) })
        .filter(|t| !has(t, &["transaction #", "approved amount"]))
        .find(|t| t.len() >= 3 && t.chars().filter(|c| c.is_alphabetic()).count() >= 3 && !date_re().is_match(t) && price_re().captures(t).is_none() && price_re_all(t) == 0)
        .map(|t| {
            // "Receipt from Example AI Receipt #1000-0001" -> "Example AI"
            let lower = t.to_lowercase();
            let t = match lower.find("receipt from ") { Some(i) if t.is_char_boundary(i + 13) => &t[i + 13..], _ => t };
            // "Thank you for choosing Example Host. Here's…" -> "Example Host"
            let t = if lower.starts_with("thank you for choosing ") { t[23..].split(['.', '!', ',']).next().unwrap_or(t) } else { t };
            t.split(" Receipt #").next().unwrap_or(t).trim()
        })
        // Known chains get their usual name ("DMART AVENUE SUPERMARTS LTD" -> "DMart").
        // Keep a name already written in mixed case ("Example AI"); tidy SHOUTED ones.
        .map(|t| lt_money::merchants::brand(t).map(|b| b.name.to_string()).unwrap_or_else(|| if t.chars().any(|c| c.is_lowercase()) { t.to_string() } else { crate::title_case(t) })));

    let date = lines
        .iter()
        .filter_map(|l| date_re().find(&l.text).and_then(|m| parse_date(m.as_str(), day_first)))
        .find(|d| *d <= today && *d > today - chrono::Duration::days(3650));

    let mut total = None;
    let mut subtotal = None;
    let mut tax_sum: Option<i64> = None;
    let mut items: Vec<ReceiptLine> = vec![];
    let mut pending_qty: Option<(String, Option<String>, Money)> = None;
    let mut in_footer = false;

    let mut skip_next = false;
    let mut prev_text = String::new();
    let mut prev_idx = usize::MAX;
    for (idx, l) in lines.iter().enumerate() {
        let t = l.text.trim();
        if skip_next {
            skip_next = false;
            continue;
        }
        if t.is_empty() {
            continue;
        }
        if has(t, ID_WORDS) {
            continue;
        }
        let mut price = last_price(t, currency);
        // "Total" on one line, "$12.00 $10.00" on the next.
        let is_label = has(t, TOTAL_WORDS) || has(t, SUBTOTAL_WORDS) || has(t, TAX_WORDS) || has(t, DISCOUNT_WORDS) || has(t, SKIP_WORDS);
        if price.is_none() && is_label && t.split_whitespace().count() <= 3 {
            if let Some(n) = lines.get(idx + 1) {
                if label_of(&n.text).chars().filter(|c| c.is_alphabetic()).count() == 0 {
                    if let Some(p) = last_price(&n.text, currency) {
                        skip_next = true;
                        if has(t, SKIP_WORDS) && !has(t, TOTAL_WORDS) {
                            continue;
                        }
                        price = Some(p);
                    }
                }
            }
        }
        // "Total Care Shaver" is a product name, not a total: totals carry an amount.
        if price.is_none() {
            // "1.234 kg @ $4.39/kg" on its own line: the amount comes on the next line.
            if let Some(c) = qty_re().captures(t) {
                if let Ok(up) = Money::parse(&c[3], currency) {
                    pending_qty = Some((c[1].to_string(), c.get(2).or(c.get(4)).map(|m| m.as_str().to_lowercase()), up));
                }
                if prev_idx.checked_add(1) == Some(idx) {
                    prev_idx = idx; // "BANANAS" / "1.234 kg @ $1.74/kg" / "2.15"
                }
            } else if is_label && has(t, TOTAL_WORDS) && t.split_whitespace().count() <= 3 && !items.is_empty() && !has(t, &["qty", "item", "description", "price", "rate", "unit", "amount"]) {
                in_footer = true;
            } else if !has(t, SKIP_WORDS) && !in_footer && !date_re().is_match(t) {
                prev_text = t.to_string();
                prev_idx = idx;
            }
            continue;
        }
        if has(t, SUBTOTAL_WORDS) {
            subtotal = price.or(subtotal);
            in_footer = true;
            continue;
        }
        if has(t, TOTAL_WORDS) && !has(t, SUBTOTAL_WORDS) {
            // Keep the largest "total" line; some receipts repeat it or print "total savings".
            if let Some(p) = price {
                if !has(t, &["saving"]) && total.map_or(true, |x: Money| p.minor > x.minor) {
                    total = Some(p);
                }
            }
            in_footer = true;
            continue;
        }
        if has(t, TAX_WORDS) && has(t, &["includ"]) {
            // "FUEL INCLUDES HST $5.18": already inside the price.
            in_footer = true;
            continue;
        }
        if has(t, TAX_WORDS) && !has(t, &["tax incl", "taxable"]) {
            if let Some(p) = price {
                tax_sum = Some(tax_sum.unwrap_or(0).saturating_add(p.minor));
            }
            in_footer = true;
            continue;
        }
        let columns = price_re_all(t) >= 2;
        if in_footer || (has(t, SKIP_WORDS) && !columns) {
            continue;
        }
        if let Some(c) = qty_re().captures(t) {
            if let Ok(up) = Money::parse(&c[3], currency) {
                pending_qty = Some((c[1].to_string(), c.get(2).or(c.get(4)).map(|m| m.as_str().to_lowercase()), up));
            }
            if price.is_none() {
                continue;
            }
        }
        let Some(p) = price else { continue };
        if has(t, DISCOUNT_WORDS) || p.is_negative() {
            if let Some(last) = items.last_mut() {
                // "$5 off delivery: -5.00" under a line that already shows "$ -5.00": don't take it twice.
                let shown = format!("{:.2}", p.abs().minor as f64 / 100.0);
                if last.raw_text.contains(&format!("-{shown}")) || last.raw_text.contains(&format!("- {shown}")) {
                    continue;
                }
                last.discount = last.discount.checked_add(p.abs()).unwrap_or(last.discount);
            }
            continue;
        }
        let name = price_re().replace(t, "").trim().trim_matches(|c: char| c == '*' || c == '$').trim().to_string();
        // A bare price (or "Item #: 123 H $22.98") belongs to the name on the line above.
        let above = prev_idx.checked_add(1) == Some(idx) && !prev_text.is_empty();
        let bare = label_of(&qty_re().replace(t, "")).chars().filter(|c| c.is_alphabetic()).count() == 0;
        // "$5 off delivery …: -5.00 1 $ 20.00 H $ -5.00 $ 15.00" under "Doorstep Delivery".
        let note_row = t.starts_with('$') && columns;
        // "…patio set,outdr grey" / "stained 1 $ 40.00": only when the line above starts with an article number.
        let code_above = prev_text.split_whitespace().next().is_some_and(|w| w.len() >= 6 && w.chars().all(|c| c.is_ascii_digit() || c == '.'));
        let wrapped = code_above && name.chars().next().is_some_and(|c| c.is_lowercase());
        let name = if above && (bare || note_row) {
            std::mem::take(&mut prev_text)
        } else if above && wrapped {
            format!("{} {}", std::mem::take(&mut prev_text), name)
        } else {
            name
        };
        prev_text.clear();
        // Quantity column ("… stained 1 $ 40.00 $ 40.00"): drop the count, only on column rows.
        let name = if columns {
            match name.rsplit_once(' ') {
                Some((head, last)) if last.chars().all(|c| c.is_ascii_digit()) && !head.is_empty() => head.to_string(),
                _ => name,
            }
        } else {
            name
        };
        // "Club Sandwich CA$12.00": drop the currency letters left in front of the price.
        let name = name.strip_suffix(" CA").or_else(|| name.strip_suffix(" US")).or_else(|| name.strip_suffix(" C")).unwrap_or(&name).to_string();
        let name = name.split_whitespace().filter(|w| !(w.len() >= 6 && w.chars().all(|c| c.is_ascii_digit() || c == '.'))).collect::<Vec<_>>().join(" ");
        let (quantity, unit, unit_price) = match pending_qty.take() {
            Some((q, u, up)) => (q, u, Some(up)),
            None => ("1".to_string(), None, None),
        };
        items.push(ReceiptLine {
            raw_text: t.to_string(),
            product: (!name.is_empty()).then(|| crate::normalize_product(&name)),
            quantity,
            unit,
            unit_price,
            amount: p,
            discount: Money::zero(currency),
            bbox: l.bbox,
        });
    }

    let tax = tax_sum.map(|t| Money::from_minor(t, currency));
    // "Patio set $40.00" followed by its parts ($30.00 + $10.00), parts counted in the set price.
    // Only when the printed subtotal (or total − tax) shows the lines add up to too much,
    // and dropping the parts makes it exact. "Milk 6 / Bread 2 / Eggs 4" is left alone.
    let target = subtotal.map(|x| x.minor as i128).or_else(|| total.map(|t| t.minor as i128 - tax.map(|x| x.minor as i128).unwrap_or(0)));
    if let Some(target) = target {
        // One pass, keeping a running net (i128: no overflow) instead of re-adding every line per
        // step; a set's parts are looked for in the next few lines only.
        const MAX_PARTS: usize = 50;
        let line_net = |l: &ReceiptLine| l.amount.minor as i128 - l.discount.minor as i128;
        let mut net: i128 = items.iter().map(line_net).sum();
        let mut kept: Vec<ReceiptLine> = Vec::with_capacity(items.len());
        let mut i = 0;
        while i < items.len() {
            kept.push(items[i].clone());
            if net > target {
                let whole = items[i].amount.minor as i128;
                let (mut sum, mut parts_net, mut j) = (0i128, 0i128, i + 1);
                while j < items.len() && j - i <= MAX_PARTS && sum < whole {
                    sum += items[j].amount.minor as i128;
                    parts_net += line_net(&items[j]);
                    j += 1;
                }
                if j > i + 2 && sum == whole && whole > 0 && net - sum >= target {
                    net -= parts_net;
                    i = j;
                    continue;
                }
            }
            i += 1;
        }
        if net == target {
            items = kept;
        }
    }
    // Fuel and card-terminal receipts often have no item lines: keep the purchase as one line.
    if items.is_empty() {
        if let Some(t) = total {
            // The line is what was paid before tax. A subtotal above that is the price before savings
            // ("Subtotal $20.00 / savings -$2.00 / Total $18.00"): keep both, the gap as the discount.
            let paid = t.minor.saturating_sub(tax.map(|x| x.minor).unwrap_or(0));
            // The receipt's own subtotal is then the price before savings, not the sum after discounts that
            // the add-up check means by it: the discount carries the gap instead.
            let (amount, discount) = match subtotal {
                Some(s) if s.minor > paid => {
                    subtotal = None;
                    (s, Money::from_minor(s.minor.saturating_sub(paid), currency))
                }
                _ => (Money::from_minor(paid, currency), Money::zero(currency)),
            };
            let what = if lines.iter().any(|l| has(&l.text, &["litre", "pump", "fuel", "gas "])) { "fuel" } else { "purchase" };
            items.push(ReceiptLine { raw_text: what.into(), product: Some(what.into()), quantity: "1".into(), unit: None, unit_price: None, amount, discount, bbox: None });
            problems.push("no item detail, saved as one line".into());
        }
    }
    if merchant.is_none() {
        problems.push("store name not found".into());
    }
    if date.is_none() {
        problems.push("date not found".into());
    }
    if total.is_none() {
        problems.push("total not found".into());
    }
    if items.is_empty() {
        problems.push("no items read".into());
    }

    let receipt = match (&merchant, date, total) {
        (Some(m), Some(d), Some(t)) => Some(Receipt {
            id: new_id(),
            document_id: None,
            merchant: m.clone(),
            purchased_on: d,
            currency,
            subtotal,
            tax,
            total: t,
            lines: items.clone(),
        }),
        _ => None,
    };
    let sums_match = receipt.as_ref().is_some_and(|r| r.sums_match());
    if receipt.is_some() && !sums_match {
        problems.push("items don't add up to the total".into());
    }
    let mut confidence = 0.0;
    confidence += if merchant.is_some() { 0.15 } else { 0.0 };
    confidence += if date.is_some() { 0.15 } else { 0.0 };
    confidence += if total.is_some() { 0.2 } else { 0.0 };
    confidence += if !items.is_empty() { 0.1 } else { 0.0 };
    confidence += if sums_match { 0.4 } else { 0.0 };

    Draft { receipt, merchant, date, total, subtotal, tax, lines: items, sums_match, confidence, problems }
}

/// Pharmacy receipts print one block per prescription ("Rx: …", the drug,
/// Cost / Fee / Total, "Patient Pays: 8.87"), often several on one strip.
/// Each block becomes one line at what the patient paid; the strip total is their sum.
fn pharmacy(lines: &[TextLine], currency: Currency, today: NaiveDate, day_first: bool, known: Option<String>) -> Draft {
    static DRUG: OnceLock<Regex> = OnceLock::new();
    static PAYS: OnceLock<Regex> = OnceLock::new();
    let drug_re = DRUG.get_or_init(|| Regex::new(r"(?i)^\s*\d+\s*(?:tab|cap|ml|g|pk|ea|inh|amp|vial|sup|pch)s?\b\.?\s+(.+)$").unwrap());
    let pays_re = PAYS.get_or_init(|| Regex::new(r"(?i)patient\s+pays\s*:?\s*\$?\s*(\d{1,3}(?:,\d{3})*\.\d{2})").unwrap());
    let date = lines
        .iter()
        .filter_map(|l| date_re().find(&l.text).and_then(|m| parse_date(m.as_str(), day_first)))
        .find(|d| *d <= today && *d > today - chrono::Duration::days(3650));
    let merchant = known.or_else(|| lines.iter().take(6).map(|l| l.text.trim()).find(|t| t.chars().filter(|c| c.is_alphabetic()).count() >= 3).map(crate::title_case));
    let mut items: Vec<ReceiptLine> = vec![];
    let mut drug: Option<(String, String)> = None;
    for l in lines {
        let t = l.text.trim();
        if let Some(c) = drug_re.captures(t) {
            drug = Some((t.to_string(), c[1].trim().to_string()));
        }
        if let Some(c) = pays_re.captures(t) {
            let Ok(amount) = Money::parse(&c[1], currency) else { continue };
            let (raw, name) = drug.take().unwrap_or_else(|| (t.to_string(), "Prescription".to_string()));
            items.push(ReceiptLine { raw_text: raw, product: Some(crate::normalize_product(&name)), quantity: "1".into(), unit: None, unit_price: None, amount, discount: Money::zero(currency), bbox: l.bbox });
        }
    }
    let mut problems = vec![];
    if merchant.is_none() {
        problems.push("store name not found".into());
    }
    if date.is_none() {
        problems.push("date not found".into());
    }
    if items.is_empty() {
        problems.push("no prescriptions read".into());
    }
    let total = (!items.is_empty()).then(|| Money::from_minor(items.iter().fold(0i64, |a, i| a.saturating_add(i.amount.minor)), currency));
    let receipt = match (&merchant, date, total) {
        (Some(m), Some(d), Some(t)) => Some(Receipt { id: new_id(), document_id: None, merchant: m.clone(), purchased_on: d, currency, subtotal: None, tax: None, total: t, lines: items.clone() }),
        _ => None,
    };
    // The total is built from the lines, so it adds up by construction; confidence
    // rests on finding the store, the date and every block.
    let sums_match = receipt.is_some();
    let confidence = if merchant.is_some() { 0.2 } else { 0.0 } + if date.is_some() { 0.3 } else { 0.0 } + if items.is_empty() { 0.0 } else { 0.5 };
    Draft { receipt, merchant, date, total, subtotal: None, tax: None, lines: items, sums_match, confidence, problems }
}

#[cfg(test)]
mod more_tests {
    use super::*;
    fn tl(s: &str) -> Vec<TextLine> {
        s.lines().filter(|l| !l.trim().is_empty()).map(|t| TextLine { text: t.into(), bbox: None }).collect()
    }
    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()
    }

    // Made-up data only.
    #[test]
    fn pharmacy_strip_becomes_one_line_per_prescription() {
        let d = parse(&tl("COSTCO PHARMACY\nRx: 1000001\nTue 06-Oct-2026\n30 TAB Testdrug 10mg\nCost: 3.00\nFee: 4.49\nTotal: 7.49\nPatient Pays: 7.49\nCOSTCO PHARMACY\nRx: 1000002\n90 CAP Otherdrug SR 1mg\nCost: 20.00\nFee: 4.49\nTotal: 24.49\nPatient Pays: 24.49\n"), Currency::CAD, today());
        assert_eq!(d.merchant.as_deref(), Some("Costco Pharmacy"));
        assert_eq!(d.date, NaiveDate::from_ymd_opt(2026, 10, 6));
        assert_eq!(d.lines.len(), 2);
        assert_eq!(d.lines[1].product.as_deref(), Some("otherdrug sr 1mg"));
        assert_eq!(d.total.unwrap().minor, 31_98, "sum of what the patient paid, not cost or fee");
        assert!(d.receipt.is_some());
    }

    #[test]
    fn two_digit_year_and_store_in_a_web_address() {
        let d = parse(&tl("SURVEY.WALMART.CA\nSTORE 1234\nTEA BOX 012345678901 $4.00 J\nMUG 012345678902 $6.00 J\nSUBTOTAL $10.00\nHST 13.0000 % $1.30\nTOTAL $11.30\nDEBIT TEND $11.30\n03/14/26 10:00:00\n"), Currency::CAD, today());
        assert_eq!(d.merchant.as_deref(), Some("Walmart"));
        assert_eq!(d.date, NaiveDate::from_ymd_opt(2026, 3, 14), "26 is 2026, not the year 26");
        assert!(d.sums_match);
    }

    #[test]
    fn ca_dollar_prices_keep_clean_names() {
        let d = parse(&tl("Sample Diner\n05-Nov-2026 7:01:00P\n1 *Club Sandwich CA$12.00\nSubtotal CA$12.00\nHST 13% CA$1.56\nTotal CA$13.56\n"), Currency::CAD, today());
        assert_eq!(d.lines[0].product.as_deref(), Some("club sandwich"));
        assert!(d.sums_match);
    }
}

#[cfg(test)]
mod email_tests {
    use super::*;
    fn tl(s: &str) -> Vec<TextLine> {
        s.lines().map(|t| TextLine { text: t.into(), bbox: None }).collect()
    }
    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()
    }

    // All made-up stores, items and amounts.
    #[test]
    fn email_table_with_names_above_prices() {
        let d = parse(&tl("| Date | 2026-10-01 03:00 PM |\n| Acme Electronics Sampletown |\n| Example 12oz Travel Kettle - Grey |\n| Item #: 11112222 | H $20.00 |\n| Sample Total Care Shaver Kit (XY100) |\n| Item #: 33334444 | H $40.00 |\n| Subtotal | | $60.00 |\n| HST | 13.00% of $60.00 | $7.80 |\n| Total | | $67.80 |\n| ************0000 P VISA | $67.80 |"), Currency::CAD, today());
        assert_eq!(d.lines.len(), 2, "'Total Care' in a product name is not the total");
        assert_eq!(d.lines[0].product.as_deref(), Some("example travel kettle grey"));
        assert!(d.sums_match);
    }

    #[test]
    fn one_long_fuel_line_becomes_one_fuel_purchase() {
        let d = parse(&tl("| WELCOME Samplegas 1 TEST ROAD OTTAWA ON REGULAR PUMP No. 03 LITRES 30.000 PRICE/L $1.500 TOTAL FUEL $45.00 -------- TOTAL SALE $45.00 Generic Mobi $45.00 FUEL INCLUDES HST - Fuel $5.18 Generic Mobile XXXXXXXXXXXX0000 Cloud 11/02/2026 10:00:00 I agree to pay the above Total Amount according to Card Issuer Agreement. |"), Currency::CAD, today());
        assert_eq!(d.total.unwrap().minor, 45_00);
        assert_eq!(d.tax, None, "tax already inside the fuel price isn't added again");
        assert_eq!(d.lines[0].product.as_deref(), Some("fuel"));
        assert_eq!(d.lines[0].amount.minor, 45_00);
    }

    #[test]
    fn labels_with_amounts_on_the_next_line() {
        let d = parse(&tl("Receipt from Example AI Receipt #1000-0001\nAmount paid\nCA$5.00\nDate paid\nNovember 3, 2026 at 7:00:00 PM PST\nPayment method\n- - Apple Pay"), Currency::CAD, today());
        assert_eq!(d.merchant.as_deref(), Some("Example AI"));
        assert_eq!(d.total.unwrap().minor, 5_00);
        assert!(d.sums_match);
    }

    #[test]
    fn furniture_sets_count_once_and_shown_discounts_aren_t_doubled() {
        let d = parse(&tl("Example Furniture Ltd\nOrder Date: 01/09/2026\n111.111.11 SAMPLE shelf white 1 $ 50.00 H $ 50.00\n222.222.22 SAMPLE patio set,outdr grey\nstained 1 $ 40.00 $ 40.00\n333.333.33 SAMPLE chair 2 $ 15.00 H $ 30.00\n444.444.44 SAMPLE table 1 $ 10.00 H $ 10.00\n555.555.55 Doorstep Delivery\n$5 off delivery for members*: -5.00 1 $ 20.00 H $ -5.00 $ 15.00\nSubtotal $ 105.00\nHST (13 %) $ 13.65\nTotal $ 118.65"), Currency::CAD, NaiveDate::from_ymd_opt(2026, 12, 2).unwrap());
        assert_eq!(d.lines.len(), 3, "set + its two parts = one line");
        assert!(d.lines[1].product.as_deref().unwrap().starts_with("sample patio set"), "wrapped name joined");
        assert_eq!(d.lines[2].product.as_deref(), Some("doorstep delivery"));
        assert!(d.sums_match);
    }
}

#[cfg(test)]
mod regression_tests {
    use super::*;
    fn tl(s: &str) -> Vec<TextLine> {
        s.lines().map(|t| TextLine { text: t.into(), bbox: None }).collect()
    }
    fn go(s: &str, cur: Currency) -> Draft {
        parse(&tl(s), cur, NaiveDate::from_ymd_opt(2026, 12, 2).unwrap())
    }

    // Made-up receipts. Each one is a case a fix today must not break.
    #[test]
    fn a_price_equal_to_the_next_ones_is_not_a_set() {
        for (r, n) in [
            ("Fresh Market\n10/01/2026\nMILK 2L 6.00\nBREAD 2.00\nEGGS 4.00\nTOTAL 12.00", 3),
            ("Corner Drug\n10/01/2026\nSHAMPOO 7.99\nSOAP 3.49\nTOOTHPASTE 4.50\nSUBTOTAL 15.98\nTAX 1.28\nTOTAL 17.26", 3),
            ("Pizza Place\n10/01/2026\nLARGE PIZZA 20.00\nWINGS 10.00\nFRIES 5.00\nPOP 5.00\nTOTAL 40.00", 4),
        ] {
            let d = go(r, Currency::CAD);
            assert_eq!(d.lines.len(), n, "{r}");
            assert!(d.sums_match, "{r}");
        }
        let d = go("Sample Stores\n01/10/2026\nRice ₹450.00\nDal ₹120.00\nOil ₹180.00\nSugar ₹150.00\nTotal ₹900.00", Currency::new("INR").unwrap());
        assert_eq!(d.lines.len(), 4);
    }

    #[test]
    fn trailing_minus_coupons_stay_discounts() {
        let d = go("Fresh Market\n10/01/2026\nCEREAL 5.00\nMFR CPN 1.00-\nJUICE 3.00\nPRICE ADJ 0.50-\nTOTAL 6.50", Currency::CAD);
        assert_eq!(d.lines.len(), 2);
        assert!(d.sums_match);
    }

    #[test]
    fn header_lines_never_name_items() {
        let d = go("FRESHMART FOODS\n10/01/2026\nOJ 3.99\nTOTAL 3.99", Currency::CAD);
        assert_eq!(d.lines[0].product.as_deref(), Some("orange juice"), "its own name, not the store");
        let d = go("Example Electronics\nOrder 55\n10/30/2026\nTV 499.99\nTOTAL 499.99", Currency::USD);
        assert_eq!(d.lines[0].product.as_deref(), Some("tv"));
        let d = go("Sample Cafe\nTable 5 Guests 2\nespresso 3.00\nTOTAL 3.00", Currency::CAD);
        assert_eq!(d.lines[0].product.as_deref(), Some("espresso"));
    }

    #[test]
    fn column_headers_weights_and_model_numbers() {
        let d = go("Sample Grill\n10/01/2026\nQTY ITEM TOTAL\n1 BURGER 12.00\n1 FRIES 4.00\nSUBTOTAL 16.00\nTOTAL 16.00", Currency::CAD);
        assert_eq!(d.lines.len(), 2, "a column header doesn't end the items");
        let d = go("Fresh Market\n10/01/2026\nBANANAS\n1.234 kg @ $1.74/kg\n2.15\nTOTAL 2.15", Currency::CAD);
        assert_eq!(d.lines[0].product.as_deref(), Some("bananas"));
        let d = go("Fresh Market\n10/01/2026\nBANANAS\n1.234 kg @ $1.74/kg 2.15\nTOTAL 2.15", Currency::CAD);
        assert_eq!(d.lines[0].product.as_deref(), Some("bananas"));
        let d = go("Example Furniture Ltd\nOrder Date: 01/09/2026\n111.111.11 Sample TV 55 1 $ 799.00 $ 799.00\nTotal $ 799.00", Currency::CAD);
        assert!(d.lines[0].product.as_deref().unwrap().starts_with("sample tv"), "{:?}", d.lines[0].product);
        assert!(d.lines[0].raw_text.contains("55"));
    }

    #[test]
    fn a_branded_product_is_not_the_store() {
        let d = go("Village Grocer\n10/01/2026\nROGERS GOLDEN SYRUP 5.49\nTOTAL 5.49", Currency::CAD);
        assert_eq!(d.merchant.as_deref(), Some("Village Grocer"));
    }
}
