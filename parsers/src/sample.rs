//! Anonymised copy of a statement we can't read yet, so a user can share the
//! *layout* (not their data) to get their bank supported. Words that aren't
//! everyday statement vocabulary become same-length placeholders; every digit
//! is swapped through a random substitution, so amounts keep their shape but
//! not their value. The user reviews the text before sharing it anywhere.

use crate::receipt::TextLine;

const KEEP: &[&str] = &[
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "sept", "oct", "nov", "dec", "january", "february", "march", "april", "june", "july",
    "august", "september", "october", "november", "december", "opening", "closing", "balance", "balances", "previous", "new", "total", "totals", "date",
    "dates", "description", "transaction", "transactions", "posted", "posting", "amount", "amounts", "withdrawal", "withdrawals", "withdrawn", "deposit",
    "deposits", "deposited", "debit", "debits", "credit", "credits", "payment", "payments", "purchase", "purchases", "pos", "point", "of", "sale", "fee",
    "fees", "service", "charge", "charges", "interest", "transfer", "transfers", "to", "from", "on", "at", "the", "and", "for", "in", "your", "account",
    "statement", "period", "page", "continued", "next", "summary", "cad", "usd", "inr", "bdt", "rs", "tk", "cr", "dr", "minimum", "due", "limit",
    "available", "cheque", "cheques", "atm", "e-transfer", "interac", "online", "bill", "pay", "payroll", "dep", "cash", "card", "visa", "mastercard",
    "upi", "imps", "neft", "rtgs", "ref", "no", "number", "branch", "particulars", "narration", "value", "chq", "txn", "brought", "forward", "carried",
];

/// A fixed-but-random digit swap for this file.
fn digit_map(seed: u64) -> [char; 10] {
    let mut d: Vec<char> = "0123456789".chars().collect();
    let mut x = seed | 1;
    for i in (1..10).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        d.swap(i, (x % (i as u64 + 1)) as usize);
    }
    [d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7], d[8], d[9]]
}

fn mask_word(w: &str, map: &[char; 10]) -> String {
    let lower = w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    w.chars()
        .map(|c| {
            if let Some(d) = c.to_digit(10) {
                map[d as usize]
            } else if c.is_alphabetic() && !KEEP.contains(&lower.as_str()) {
                if c.is_uppercase() { 'X' } else { 'x' }
            } else {
                c
            }
        })
        .collect()
}

pub fn anonymise(lines: &[TextLine], seed: u64) -> String {
    let map = digit_map(seed);
    let mut out = String::from("# LifeThrift anonymised statement layout. Names and numbers are scrambled.\n# Read it through before sharing.\n");
    for l in lines {
        // Straight into the output: a long run of spaces would otherwise become millions of Strings.
        for (i, w) in l.text.split(' ').enumerate() {
            if i > 0 {
                out.push(' ');
            }
            if !w.is_empty() {
                out.push_str(&mask_word(w, &map));
            }
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hides_names_and_numbers_keeps_shape() {
        let l = vec![TextLine { text: "Sep 23 Point of sale purchase 122.27 764.49".into(), bbox: None }, TextLine { text: "Example Shop Toronto".into(), bbox: None }];
        let s = anonymise(&l, 42);
        assert!(s.contains("Sep") && s.contains("Point of sale purchase"));
        assert!(!s.contains("Example") && !s.contains("Toronto"));
        assert!(!s.contains("122.27"));
        assert!(s.lines().nth(2).unwrap().matches('.').count() == 2);
    }
}
