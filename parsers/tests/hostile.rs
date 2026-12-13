//! Hostile-input regression tests for the file readers. Each test is a minimal
//! reproduction of a crash, hang or silently wrong result found by fuzzing
//! `lt-parse` with bad, huge and malicious files. All data is made up.
//!
//! A reader must never panic (the worker then prints no JSON and the app only
//! says "returned nothing usable"), never wrap an amount around i64, and never
//! take quadratic time on input that fits under the 50 MB file limit.

use chrono::NaiveDate;
use lt_core::Currency;
use lt_parsers::receipt::TextLine;
use lt_parsers::{amazon, bank_csv, broker, notice, ofx, receipt, statement};
use std::panic::catch_unwind;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::Instant;

/// Counts this thread's live heap bytes, so a test can see a reader's peak memory.
struct Counting;
thread_local! {
    static LIVE: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}
fn note(delta: isize) {
    let _ = LIVE.try_with(|l| {
        let n = (l.get() as isize + delta).max(0) as usize;
        l.set(n);
        let _ = PEAK.try_with(|p| if n > p.get() { p.set(n) });
    });
}
// SAFETY: forwards to the system allocator unchanged; only counts sizes.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() { note(l.size() as isize) }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        note(-(l.size() as isize));
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, new) };
        if !q.is_null() { note(new as isize - l.size() as isize) }
        q
    }
}
#[global_allocator]
static ALLOC: Counting = Counting;

/// Peak extra heap (bytes) this thread used while running `f`.
fn peak_heap(f: impl FnOnce()) -> usize {
    let base = LIVE.with(Cell::get);
    PEAK.with(|p| p.set(base));
    f();
    PEAK.with(Cell::get) - base
}
const MB: usize = 1024 * 1024;

fn lines(s: &str) -> Vec<TextLine> {
    s.lines().map(|t| TextLine { text: t.to_string(), bbox: None }).collect()
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 2).unwrap()
}

/// Time of `big` over time of `small` (best of two runs each). For 4x the input a linear
/// reader gives ~4, a quadratic one ~16.
fn growth(small: impl Fn(), big: impl Fn()) -> f64 {
    let best = |f: &dyn Fn()| (0..2).map(|_| { let t = Instant::now(); f(); t.elapsed() }).min().unwrap();
    best(&big).as_secs_f64() / best(&small).as_secs_f64().max(1e-6)
}

fn signed_mapping() -> bank_csv::Mapping {
    bank_csv::Mapping {
        has_header: true,
        date_col: 0,
        date_format: "%Y-%m-%d".into(),
        amount: bank_csv::AmountStyle::Signed { col: 2 },
        description_cols: vec![1],
        reference_col: None,
    }
}

// ---------------------------------------------------------------------------
// Amount parsing (core/src/money.rs, reached from every reader)
// ---------------------------------------------------------------------------

/// A 29-digit amount parses as a Decimal, then `* 100` overflows rust_decimal and panics
/// ("Multiplication overflowed") in Money::from_decimal. The row should be skipped instead.
#[test]
fn csv_amount_beyond_decimal_range_is_skipped_not_a_panic() {
    let csv = b"Date,Description,Amount\n2026-01-02,SAMPLE,79228162514264337593543950335\n2026-01-03,SHOP,-1.00\n";
    let r = catch_unwind(|| bank_csv::parse(csv, &signed_mapping(), Currency::CAD, "t.csv"));
    let p = r.expect("Money::parse panicked on a huge amount").unwrap();
    assert_eq!(p.rows.len(), 1);
    assert_eq!(p.skipped.len(), 1);
}

/// "-92233720368547758.08" is exactly i64::MIN cents. A card file (charges positive) is
/// re-read with SignedInverted, and Money::neg() negates i64::MIN: a panic in debug,
/// and in release the charge silently stays a huge negative instead of being refused.
#[test]
fn csv_i64_min_amount_is_refused_when_flipped() {
    let csv = b"Date,Description,Amount\n2026-01-02,MIN,-92233720368547758.08\n2026-01-03,A,1.00\n2026-01-04,B,2.00\n";
    let mut m = signed_mapping();
    m.amount = bank_csv::AmountStyle::SignedInverted { col: 2 };
    let r = catch_unwind(|| bank_csv::parse(csv, &m, Currency::CAD, "t.csv"));
    let p = r.expect("negating i64::MIN panicked").unwrap();
    assert!(p.rows.iter().all(|r| r.amount.minor != i64::MIN && r.amount.minor > -1_000_000_000_00), "{:?}", p.rows);
}

/// Debit/credit columns call Money::abs() on the debit: i64::MIN.abs() overflows.
#[test]
fn csv_i64_min_debit_is_refused() {
    let csv = b"Date,Description,Debit,Credit\n2026-01-02,MIN,-92233720368547758.08,\n";
    let mut m = signed_mapping();
    m.amount = bank_csv::AmountStyle::DebitCredit { debit: 2, credit: 3 };
    let r = catch_unwind(|| bank_csv::parse(csv, &m, Currency::CAD, "t.csv"));
    let p = r.expect("abs of i64::MIN panicked").unwrap();
    assert!(p.rows.is_empty(), "an amount at i64::MIN must not be imported: {:?}", p.rows);
}

// ---------------------------------------------------------------------------
// OFX
// ---------------------------------------------------------------------------

/// The account hint slices the last 4 *bytes* of ACCTID; a multi-byte character there
/// panics ("byte index is not a char boundary").
#[test]
fn ofx_account_id_with_multibyte_tail_does_not_panic() {
    let ofx = "OFXHEADER:100\n<OFX><ACCTID>a\u{20ac}\u{20ac}\n<STMTTRN><DTPOSTED>20260102<TRNAMT>-1.00<FITID>1</STMTTRN></OFX>";
    let r = catch_unwind(|| ofx::parse(ofx.as_bytes()).map(|s| s.rows.len()));
    assert_eq!(r.expect("ACCTID slicing panicked").unwrap(), 1);
}

/// <STMTTRN> blocks without </STMTTRN>: every block searched the whole rest of the file for a
/// closing tag, and tag() upper-cased the block once per field. Quadratic: a few MB kept the
/// worker busy past its time limit (8 MB did not finish in 20 s). 4x the blocks and 4x the
/// tail must cost about 4x the time, not 16x.
#[test]
fn ofx_unclosed_transactions_are_linear() {
    let file = |blocks: usize, tail: usize| {
        let mut s = String::from("OFXHEADER:100\n<OFX><BANKTRANLIST>");
        for _ in 0..blocks {
            s.push_str("<STMTTRN><DTPOSTED>20260102<TRNAMT>-1.00");
        }
        s + &" ".repeat(tail)
    };
    let (small, big) = (file(500, 512 * 1024), file(2_000, 2 * 1024 * 1024));
    assert_eq!(ofx::parse(big.as_bytes()).unwrap().rows.len(), 2_000);
    let r = growth(|| drop(ofx::parse(small.as_bytes())), || drop(ofx::parse(big.as_bytes())));
    assert!(r < 8.0, "4x input took {r:.1}x the time");
}

// ---------------------------------------------------------------------------
// Amazon / broker CSV
// ---------------------------------------------------------------------------

/// Order totals are summed with a plain `+`: three large rows overflow i64 (panic in debug,
/// a wrapped negative total in release, which then silently drops the order).
#[test]
fn amazon_order_total_does_not_overflow() {
    let mut csv = String::from("Website,Order ID,Order Date,Currency,Unit Price,Total Owed,Quantity,Order Status,Product Name\n");
    for i in 0..3 {
        csv.push_str(&format!("Amazon.ca,701-1,2026-11-02,CAD,1,92233720368547758.07,1,Closed,Thing {i}\n"));
    }
    let r = catch_unwind(|| amazon::parse(csv.as_bytes(), Currency::CAD));
    let orders = r.expect("order total overflowed").unwrap();
    assert!(orders.iter().all(|o| o.total.minor > 0), "a wrapped total: {orders:?}");
}

/// Quantity is copied verbatim: "1e309", "NaN" and "abc" become trades.
#[test]
fn broker_quantity_must_be_a_number() {
    let csv = "Date,Action,Symbol,Quantity,Price,Amount,Commission,Currency\n\
               2026-11-02,Buy,XMPL,1e309,5.00,1,0,CAD\n\
               2026-11-02,Buy,XMPL,NaN,5.00,1,0,CAD\n\
               2026-11-02,Buy,XMPL,abc,5.00,1,0,CAD\n";
    let mut ids = 0;
    let mut resolve = |_: &str, _: Currency| {
        ids += 1;
        format!("sec-{ids}")
    };
    let p = broker::parse(csv.as_bytes(), "acct", &mut resolve).unwrap();
    let bad: Vec<&str> = p.rows.iter().map(|r| r.trade.quantity.as_str()).collect();
    assert!(p.rows.is_empty(), "non-numeric quantities imported: {bad:?}");
}

/// Broker CSV has no row cap (bank CSV and OFX stop at 200,000). An 11 MB file of 300k trades
/// drives the worker past 1 GB and its time limit while it builds the JSON reply.
#[test]
fn broker_csv_over_200k_rows_is_refused() {
    let mut csv = String::from("Date,Action,Symbol,Quantity,Price,Amount,Commission,Currency\n");
    for _ in 0..200_005 {
        csv.push_str("2026-11-02,Buy,XMPL,1,1.00,1,0,CAD\n");
    }
    let mut resolve = |_: &str, _: Currency| "sec-1".to_string();
    let r = broker::parse(csv.as_bytes(), "acct", &mut resolve);
    assert!(r.is_err(), "{} rows accepted", r.map(|p| p.rows.len()).unwrap_or(0));
}

// ---------------------------------------------------------------------------
// Emails, receipts and statements
// ---------------------------------------------------------------------------

/// A broker fill priced at $92233720368547758.99: `whole * 100` is checked, the `+ cents` is not.
#[test]
fn fill_price_near_i64_max_does_not_overflow() {
    let body = "Your order has been filled\nAccount: TFSA\nType: Limit Buy\nSymbol: XMPL\nShares: 1\nAverage price: $92233720368547758.99\nTotal cost: $1.00\n";
    let r = catch_unwind(|| notice::classify("Your order has been filled", "", today(), body, Currency::CAD));
    let n = r.expect("share price overflowed");
    assert!(!matches!(n, notice::Notice::Trade { average_price, .. } if average_price.minor < 0));
}

/// Two tax lines near i64::MAX: tax_sum is added with a plain `+`.
#[test]
fn receipt_tax_sum_does_not_overflow() {
    let text = "Example Shop\nWidget $1.00\nHST $92,233,720,368,547,758.00\nHST $92,233,720,368,547,758.00\nTotal $1.00";
    let r = catch_unwind(|| receipt::parse(&lines(text), Currency::CAD, today()));
    let d = r.expect("tax sum overflowed");
    assert!(d.tax.map_or(true, |t| t.minor >= 0), "wrapped tax: {:?}", d.tax);
}

/// The same overflow reached from a saved email (the `email` op).
#[test]
fn email_receipt_with_huge_tax_does_not_panic() {
    let eml = "From: Shop <a@example.com>\nSubject: Your receipt\nDate: Tue, 03 Nov 2026 10:00:00 +0000\n\nWidget $1.00\nHST $92,233,720,368,547,758.00\nHST $92,233,720,368,547,758.00\nTotal $1.00\n";
    let r = catch_unwind(|| notice::read(eml.as_bytes(), Currency::CAD).len());
    assert_eq!(r.expect("email reader panicked"), 1);
}

/// Many item lines and a total below their sum: the "parts of a set" loop recomputed the
/// whole net on every step, O(n^2) (an email body can hold millions of lines within 50 MB).
/// 4x the lines must cost about 4x the time, not 16x.
#[test]
fn receipt_with_many_items_is_not_quadratic() {
    let receipt = |n: usize| {
        let mut text = String::from("Example Shop\n");
        for _ in 0..n {
            text.push_str("Widget $1.00\n");
        }
        lines(&(text + "Total $0.50\n"))
    };
    let (small, big) = (receipt(500), receipt(2_000));
    let r = growth(|| drop(receipt::parse(&small, Currency::CAD, today())), || drop(receipt::parse(&big, Currency::CAD, today())));
    assert!(r < 8.0, "4x the lines took {r:.1}x the time");
}

/// Each small receipt email costs ~0.4 ms in release (~1.8 ms in debug), nearly all inside
/// receipt::parse, and an mbox has no message cap, so a 6 MB mbox of 50k receipts passed the
/// fuzz runner's 20 s limit. That per-message cost is left as it is (the worker's time limit
/// contains it); what must hold is that it stays linear: 4x the messages, ~4x the time.
#[test]
fn mbox_of_small_receipts_is_read_in_linear_time() {
    let mbox = |n: usize| {
        let mut m = String::new();
        for i in 0..n {
            m.push_str(&format!("From x{i}@example.com Mon Nov 02 10:00:00 2026\nFrom: Shop <a@example.com>\nSubject: receipt {i}\n\nWidget $10.00\nTotal $10.00\n\n"));
        }
        m
    };
    let (small, big) = (mbox(250), mbox(1_000));
    assert_eq!(notice::read(big.as_bytes(), Currency::CAD).len(), 1_000);
    let r = growth(|| drop(notice::read(small.as_bytes(), Currency::CAD)), || drop(notice::read(big.as_bytes(), Currency::CAD)));
    assert!(r < 8.0, "4x the messages took {r:.1}x the time");
}

/// A PDF statement line with an 18-digit amount: to_minor() does `w * 100` unchecked.
#[test]
fn statement_amount_near_i64_max_does_not_overflow() {
    let text = "Statement period Jan 1, 2026 to Jan 31, 2026\nJan 2 SAMPLE PURCHASE 999,999,999,999,999,999.99 1.00\nJan 3 SHOP 1.00 2.00\nOpening balance $1.00\n";
    let r = catch_unwind(|| statement::parse_pdf_statement(&lines(text), Currency::CAD));
    let p = r.expect("statement amount overflowed");
    assert!(p.rows.iter().all(|r| r.amount.minor.abs() < 1_000_000_000_000_00), "{:?}", p.rows);
}

// ---------------------------------------------------------------------------
// PDF
// ---------------------------------------------------------------------------

/// A tiny PDF (catalog + empty page tree) with `extra` spliced into the catalog dictionary.
fn pdf_with_catalog_extra(extra: &[u8]) -> Vec<u8> {
    let objs: [Vec<u8>; 2] = [[b"<< /Type /Catalog /Pages 2 0 R /X ".as_slice(), extra, b" >>"].concat(), b"<< /Type /Pages /Kids [] /Count 0 >>".to_vec()];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offs = vec![];
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend(o);
        out.extend(b"\nendobj\n");
    }
    let x = out.len();
    out.extend(format!("xref\n0 3\n0000000000 65535 f \n{:010} 00000 n \n{:010} 00000 n \ntrailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", offs[0], offs[1]).as_bytes());
    out
}

/// A stack overflow aborts the whole process, so the hostile parse runs in a child copy of this
/// test binary; the parent only checks that the child exited normally.
fn survives_in_child(test_name: &str, run: impl FnOnce()) {
    if std::env::var_os("LT_HOSTILE_CHILD").is_some() {
        run();
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([test_name, "--exact", "--nocapture", "--test-threads=1"])
        .env("LT_HOSTILE_CHILD", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "reader crashed the process (exit {:?}): {}", out.status.code(), String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or(""));
}

/// 100k nested arrays in one object: lopdf's recursive parser overflows the stack
/// (exit 0xC00000FD, no JSON). pdf::text_lines should refuse the file instead.
#[test]
fn pdf_deeply_nested_array_does_not_overflow_the_stack() {
    survives_in_child("pdf_deeply_nested_array_does_not_overflow_the_stack", || {
        let deep = [b"[".repeat(100_000), b"]".repeat(100_000)].concat();
        let _ = lt_parsers::pdf::text_lines(&pdf_with_catalog_extra(&deep));
    });
}

/// Same with nested dictionaries.
#[test]
fn pdf_deeply_nested_dictionary_does_not_overflow_the_stack() {
    survives_in_child("pdf_deeply_nested_dictionary_does_not_overflow_the_stack", || {
        let deep = [b"<< /A ".repeat(50_000), b">> ".repeat(50_000)].concat();
        let _ = lt_parsers::pdf::text_lines(&pdf_with_catalog_extra(&deep));
    });
}

/// One page whose content stream is 128 MB of zeros, deflated to ~800 KB. Nothing caps the
/// inflated size: lopdf and pdf-extract each inflate (and pdf-extract re-scans) it. The fuzz copy
/// (900 MB inflated) took the worker to 2.7 GB. A ~1 MB file should not cost more than ~100 MB.
#[test]
fn pdf_flate_bomb_is_refused_before_inflating() {
    let z = zlib_zeros(128 * MB as u64);
    let stream = [format!("<< /Length {} /Filter /FlateDecode >>\nstream\n", z.len()).into_bytes(), z, b"\nendstream".to_vec()].concat();
    let objs: [Vec<u8>; 4] = [
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 4 0 R >>".to_vec(),
        stream,
    ];
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offs = vec![];
    for (i, o) in objs.iter().enumerate() {
        offs.push(pdf.len());
        pdf.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend(o);
        pdf.extend(b"\nendobj\n");
    }
    let x = pdf.len();
    pdf.extend(format!("xref\n0 5\n0000000000 65535 f \n{}trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", offs.iter().map(|o| format!("{o:010} 00000 n \n")).collect::<String>()).as_bytes());
    assert!(pdf.len() < 2 * MB);
    let peak = peak_heap(|| {
        let _ = lt_parsers::pdf::text_lines(&pdf);
    });
    assert!(peak < 100 * MB, "a {} KB PDF used {} MB of heap", pdf.len() / 1024, peak / MB);
}

/// "Share layout" (the `sample` op) splits each line on single spaces into a Vec<String>:
/// a 4 MB run of spaces becomes 4 million Strings (~100 MB). The fuzz copy (21 MB of spaces)
/// took the worker to 1.2 GB, and a 50 MB one would pass the 1.5 GB job cap.
#[test]
fn sample_of_a_long_run_of_spaces_stays_small() {
    let l = vec![TextLine { text: format!("Total{}1.00", " ".repeat(4 * MB)), bbox: None }];
    let peak = peak_heap(|| {
        let _ = lt_parsers::sample::anonymise(&l, 7);
    });
    assert!(peak < 40 * MB, "4 MB line used {} MB of heap", peak / MB);
}

// ---------------------------------------------------------------------------
// Dates
// ---------------------------------------------------------------------------

/// A garbage Date header ("99 Foo 99999999 99:99:99 +9999") comes back from mail-parser as a
/// timestamp in the year 10000, and the email is dated +10000-02-07 with no plausibility check.
#[test]
fn email_with_garbage_date_header_is_not_dated_in_the_far_future() {
    let eml = "From: a@example.com\nSubject: receipt\nDate: Mon, 99 Foo 99999999 99:99:99 +9999\n\nWidget $1.00\nTotal $1.00\n";
    let items = notice::read(eml.as_bytes(), Currency::CAD);
    let date = match &items[0].notice {
        notice::Notice::Receipt { date, .. } => *date,
        other => panic!("{other:?}"),
    };
    assert!((1900..=2200).contains(&chrono::Datelike::year(&date)), "dated {date}");
}

// ---------------------------------------------------------------------------
// Images (Windows OCR)
// ---------------------------------------------------------------------------

/// zlib stream of `raw` zero bytes, built by hand (no compression crate needed): fixed-Huffman
/// deflate, a literal 0 then length-258/distance-1 copies. ~13 bits per 258 bytes.
fn zlib_zeros(raw: u64) -> Vec<u8> {
    struct Bits { out: Vec<u8>, acc: u64, n: u32 }
    impl Bits {
        fn put(&mut self, v: u64, n: u32) { self.acc |= v << self.n; self.n += n; while self.n >= 8 { self.out.push(self.acc as u8); self.acc >>= 8; self.n -= 8; } }
        fn code(&mut self, c: u32, n: u32) { let r = (0..n).fold(0u64, |a, i| a | ((((c >> i) & 1) as u64) << (n - 1 - i))); self.put(r, n); }
    }
    let mut b = Bits { out: vec![0x78, 0x01], acc: 0, n: 0 };
    b.put(1, 1); // BFINAL
    b.put(1, 2); // fixed Huffman
    b.code(0x30, 8); // literal 0
    let mut left = raw - 1;
    while left >= 258 { b.code(0xC5, 8); b.code(0, 5); left -= 258; } // length 258 (code 285), distance 1
    for _ in 0..left { b.code(0x30, 8); }
    b.code(0, 7); // end of block
    if b.n > 0 { b.put(0, 8 - b.n); }
    let mut z = b.out;
    z.extend((((raw % 65521) << 16) as u32 | 1).to_be_bytes()); // Adler-32 of zeros
    z
}

/// A `side` x `side` grey PNG of zeros: 900 MB of pixels at 30000, under 6 MB on disk.
#[cfg(windows)]
fn png_bomb(side: u32) -> Vec<u8> {
    let z = zlib_zeros(side as u64 * (side as u64 + 1)); // every row: filter byte 0 + `side` zero pixels
    let crc = |t: &[u8]| {
        let mut c = 0xFFFF_FFFFu32;
        for &x in t { c ^= x as u32; for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; } }
        !c
    };
    let chunk = |ty: &[u8], d: &[u8]| { let mut v = (d.len() as u32).to_be_bytes().to_vec(); let td = [ty, d].concat(); v.extend(&td); v.extend(crc(&td).to_be_bytes()); v };
    let mut ihdr = side.to_be_bytes().to_vec();
    ihdr.extend(side.to_be_bytes());
    ihdr.extend([8, 0, 0, 0, 0]);
    [b"\x89PNG\r\n\x1a\n".to_vec(), chunk(b"IHDR", &ihdr), chunk(b"IDAT", &z), chunk(b"IEND", b"")].concat()
}

/// The OCR adapter asks Windows to decode the whole image before scaling it down: a 900-megapixel
/// PNG of a few MB makes the worker use over 1 GB and ~20 s. Images past a sane pixel count
/// (a phone photo is ~12-50 MP) should be refused from the header, before decoding.
#[cfg(windows)]
#[test]
fn ocr_refuses_a_decompression_bomb_image() {
    let png = png_bomb(30_000);
    assert!(png.len() < 8 * 1024 * 1024);
    assert!(lt_parsers::sniff(&png).is_ok());
    let t = Instant::now();
    let r = lt_parsers::ocr::default_engine().recognize(&png);
    assert!(r.is_err(), "a 900-megapixel image was decoded ({:?}) instead of refused", t.elapsed());
}

/// OFX DTPOSTED and Amazon order dates have no plausible-year check (bank CSV keeps 1900-2200):
/// "99991231" imports a transaction dated 9999-12-31.
#[test]
fn ofx_and_amazon_refuse_year_9999() {
    let ofx = "OFXHEADER:100\n<OFX><STMTTRN><DTPOSTED>99991231<TRNAMT>-1.00<FITID>1</STMTTRN></OFX>";
    let st = ofx::parse(ofx.as_bytes()).unwrap();
    assert!(st.rows.is_empty(), "OFX row dated {}", st.rows[0].posted_on);
    let csv = "Order ID,Order Date,Total Owed\n7-1,9999-12-31,1.00\n";
    let o = amazon::parse(csv.as_bytes(), Currency::CAD).unwrap();
    assert!(o.is_empty(), "Amazon order dated {}", o[0].date);
}

/// Amazon stops at 200,000 rows with `break`: the rest of the file is dropped without a word,
/// unlike bank CSV (an error) and the "nothing is silently dropped" rule.
#[test]
fn amazon_over_200k_rows_is_not_silently_truncated() {
    let mut csv = String::from("Order ID,Order Date,Total Owed\n");
    for i in 0..200_010 {
        csv.push_str(&format!("7-{i},2026-11-02,1.00\n"));
    }
    match amazon::parse(csv.as_bytes(), Currency::CAD) {
        Err(_) => {}
        Ok(o) => assert_eq!(o.len(), 200_010, "orders silently dropped"),
    }
}
