//! Blueprint §16 release gates. Synthetic data only.

use std::sync::Arc;

use chrono::NaiveDate;
use lt_capture::{CaptureCmd, Receipt, ReceiptLine};
use lt_core::{Account, AccountKind, Command, CoreCmd, Currency, Feature, Money, Rounding, Vault};
use lt_money::{MoneyCmd, NewTxn};
use rust_decimal::Decimal;
use std::str::FromStr;

fn features() -> Vec<Arc<dyn Feature>> {
    vec![
        Arc::new(lt_money::MoneyFeature),
        Arc::new(lt_capture::CaptureFeature),
        Arc::new(lt_invest::InvestFeature),
        Arc::new(lt_household::HouseholdFeature),
        Arc::new(lt_radar::RadarFeature),
        Arc::new(lt_tax::TaxFeature),
        Arc::new(lt_sim::store::PlanFeature),
        Arc::new(lt_invoice::InvoiceFeature),
        Arc::new(lt_desk::DeskFeature),
    ]
}

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn cad(minor: i64) -> Money {
    Money::from_minor(minor, Currency::CAD)
}

fn vault() -> Vault {
    Vault::open_in_memory("dev-a", features()).unwrap()
}

fn account(v: &mut Vault, id: &str, kind: AccountKind) {
    v.execute(CoreCmd::CreateAccount { account: Account { id: id.into(), name: id.into(), institution: None, kind, currency: Currency::CAD, opening: cad(0), opening_date: d("2026-01-01") } }.into_command()).unwrap();
}

fn txn(day: &str, minor: i64, who: &str, r: &str) -> NewTxn {
    NewTxn { posted_on: d(day), amount: cad(minor), counterparty: Some(who.into()), memo: None, source_ref: Some(r.into()), decided: None }
}

// ---------------------------------------------------------------- money math

#[test]
fn money_parsing_and_rounding_is_exact() {
    assert_eq!(Money::parse("1,234.56", Currency::CAD).unwrap().minor, 123456);
    assert_eq!(Money::parse("(12.30)", Currency::CAD).unwrap().minor, -1230);
    assert_eq!(Money::parse("12.30-", Currency::CAD).unwrap().minor, -1230);
    assert!(Money::parse("1.234", Currency::CAD).is_err(), "more decimals than CAD allows");
    assert_eq!(Money::parse("1500", Currency::new("JPY").unwrap()).unwrap().minor, 1500);
    // Banker's rounding on conversions: 0.125 -> 0.12, 0.135 -> 0.14
    assert_eq!(Money::from_decimal(Decimal::from_str("0.125").unwrap(), Currency::CAD, Rounding::HalfEven).unwrap().minor, 12);
    assert_eq!(Money::from_decimal(Decimal::from_str("0.135").unwrap(), Currency::CAD, Rounding::HalfEven).unwrap().minor, 14);
    assert!(cad(1).checked_add(Money::from_minor(1, Currency::USD)).is_err(), "never mix currencies");
}

#[test]
fn shared_bill_split_always_sums() {
    for total in [1, 100, 1001, 99_999] {
        let parts = cad(total).allocate(&[1, 1, 1]).unwrap();
        assert_eq!(parts.iter().map(|p| p.minor).sum::<i64>(), total);
    }
    let neg = cad(-1000).allocate(&[2, 1]).unwrap();
    assert_eq!(neg.iter().map(|p| p.minor).sum::<i64>(), -1000);
}

#[test]
fn leap_day_and_month_end_recurrence() {
    assert_eq!(lt_household::next_due(d("2028-01-31"), "monthly"), Some(d("2028-02-29")));
    assert_eq!(lt_household::next_due(d("2028-02-29"), "yearly"), Some(d("2029-02-28")));
}

#[test]
fn amortization_matches_hand_check() {
    // 10,000 at 12%/yr, 12 payments of 888.49 pays off in 12 months.
    let a = lt_money::amortize(cad(1_000_000), Decimal::from_str("0.12").unwrap(), 12, cad(88_849), cad(0)).unwrap();
    assert_eq!(a.payments, 12);
    assert!((a.total_interest.minor - 66_190).abs() <= 12, "interest {}", a.total_interest.minor);
    assert!(lt_money::amortize(cad(1_000_000), Decimal::from_str("0.12").unwrap(), 12, cad(5_000), cad(0)).is_err(), "payment below interest never ends");
}

// ---------------------------------------------------------------- duplicates and reconciliation

#[test]
fn reimport_is_counted_once() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    let rows = vec![txn("2026-11-03", -5843, "COSTCO WHOLESALE", "r1"), txn("2026-11-04", 580000, "PAYROLL", "r2")];
    let a = v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: rows.clone(), source_kind: "csv".into(), batch_id: "b1".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let b = v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows, source_kind: "csv".into(), batch_id: "b2".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    assert_eq!((a.inserted, b.inserted, b.skipped_duplicates), (2, 0, 2));
}

#[test]
fn receipt_card_and_card_payment_are_one_expense() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    account(&mut v, "visa", AccountKind::CreditCard);
    // Card charge for groceries, then paying the card from chequing.
    v.execute(MoneyCmd::ImportTransactions { account_id: "visa".into(), rows: vec![txn("2026-11-03", -5843, "COSTCO #123", "v1"), txn("2026-11-20", 5843, "PAYMENT THANK YOU", "v2")], source_kind: "csv".into(), batch_id: "bv".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: vec![txn("2026-11-20", -5843, "VISA PAYMENT", "c1")], source_kind: "csv".into(), batch_id: "bc".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let r = Receipt {
        id: "rc".into(), document_id: None, merchant: "Costco".into(), purchased_on: d("2026-11-03"), currency: Currency::CAD,
        subtotal: None, tax: None, total: cad(5843),
        lines: vec![ReceiptLine { raw_text: "MILK".into(), product: Some("milk".into()), quantity: "1".into(), unit: None, unit_price: None, amount: cad(5843), discount: cad(0), bbox: None }],
    };
    v.execute(CaptureCmd::SaveReceipt { receipt: r }.into_command()).unwrap();
    let s = lt_capture::reconcile::find_matches(&mut v).unwrap();
    // The card payment has exactly one partner, so it is linked as a transfer straight away.
    assert!(!s.iter().any(|x| x.left_kind == "transfer"), "an obvious card payment is linked, not asked about");
    let linked: i64 = v.conn().query_row("SELECT COUNT(*) FROM txn WHERE transfer_group IS NOT NULL", [], |r| r.get(0)).unwrap();
    assert_eq!(linked, 2);
    let rec = s.iter().find(|x| x.left_kind == "receipt").expect("receipt matched to charge");
    for m in [rec] {
        v.execute(CaptureCmd::ResolveMatch { left_kind: m.left_kind.clone(), left_id: m.left_id.clone(), right_kind: m.right_kind.clone(), right_id: m.right_id.clone(), accept: true }.into_command()).unwrap();
    }
    let flow = lt_money::cash_flow(&v, d("2026-11-01"), d("2026-11-30"), Currency::CAD).unwrap();
    assert_eq!(flow.expenses.minor, 5843, "one expense, not three");
    assert_eq!(flow.income.minor, 0, "the card payment is not income");
}

#[test]
fn money_back_from_a_shop_comes_off_spending() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    let rows = vec![
        txn("2026-11-03", -12000, "SAMPLE OUTDOOR STORE #12", "a"),
        txn("2026-11-15", 12000, "SAMPLE OUTDOOR STORE #12", "b"),
        txn("2026-11-05", -9000, "EXAMPLE SHOES", "c"),
        txn("2026-11-20", 3000, "EXAMPLE SHOES", "d"),
        txn("2026-11-25", 580000, "PAYROLL SAMPLE EMPLOYER", "e"),
        // Money in from a shop never paid: left as it is.
        txn("2026-11-26", 2500, "SAMPLE MARKETPLACE SELLER", "f"),
    ];
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows, source_kind: "csv".into(), batch_id: "b1".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    lt_capture::reconcile::find_matches(&mut v).unwrap();
    let linked: i64 = v.conn().query_row("SELECT COUNT(*) FROM txn WHERE refund_of IS NOT NULL", [], |r| r.get(0)).unwrap();
    assert_eq!(linked, 2, "the full and the part refund, not pay or an unknown seller");
    let flow = lt_money::cash_flow(&v, d("2026-11-01"), d("2026-11-30"), Currency::CAD).unwrap();
    assert_eq!(flow.expenses.minor, 6000, "120 back in full, 30 of 90 back");
    assert_eq!(flow.income.minor, 582500, "refunds aren't income");
    // Run again: nothing linked twice.
    lt_capture::reconcile::find_matches(&mut v).unwrap();
    assert_eq!(lt_money::cash_flow(&v, d("2026-11-01"), d("2026-11-30"), Currency::CAD).unwrap().expenses.minor, 6000);
}

#[test]
fn a_yearly_plan_is_found_from_two_charges() {
    let mut v = vault();
    account(&mut v, "visa", AccountKind::CreditCard);
    let rows = vec![
        txn("2025-01-10", -11999, "SAMPLE CLOUD STORAGE YEARLY", "y1"),
        txn("2026-01-10", -11999, "SAMPLE CLOUD STORAGE YEARLY", "y2"),
        // Two visits months apart aren't a plan.
        txn("2026-03-02", -4500, "EXAMPLE BARBER", "b1"),
        txn("2026-07-19", -4500, "EXAMPLE BARBER", "b2"),
    ];
    v.execute(MoneyCmd::ImportTransactions { account_id: "visa".into(), rows, source_kind: "csv".into(), batch_id: "b1".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let r = lt_money::recurring_charges(&v, 800, d("2026-12-15")).unwrap();
    assert_eq!(r.len(), 1, "{:?}", r.iter().map(|x| &x.counterparty).collect::<Vec<_>>());
    assert_eq!(r[0].next_expected, d("2027-01-10"));
}

#[test]
fn a_yearly_plan_is_found_with_the_usual_lookback_and_monthly_ones_keep_their_day() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    let mut rows = vec![
        // every March: the last two are 635 and 270 days back, so a 400-day look holds only one of them
        txn("2024-03-18", -8999, "SAMPLE ANTIVIRUS YEARLY PLAN", "a1"),
        txn("2025-03-18", -8999, "SAMPLE ANTIVIRUS YEARLY PLAN", "a2"),
        txn("2026-03-18", -8999, "SAMPLE ANTIVIRUS YEARLY PLAN", "a3"),
    ];
    // a gym paid monthly until mid 2025, then stopped: not a bill now
    for (i, m) in ["2025-01-05", "2025-02-05", "2025-03-05", "2025-04-05", "2025-05-05"].iter().enumerate() {
        rows.push(txn(m, -4000, "EXAMPLE GYM", &format!("g{i}")));
    }
    // rent on the 1st: next is Jan 1, not 30 days after Dec 1
    for (i, m) in ["2026-09-01", "2026-10-01", "2026-11-01", "2026-12-01"].iter().enumerate() {
        rows.push(txn(m, -185000, "RENT PAYMENT SAMPLE PROPERTY", &format!("r{i}")));
    }
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows, source_kind: "csv".into(), batch_id: "b1".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let today = d("2026-12-13");
    let r = lt_money::recurring_charges(&v, 400, today).unwrap();
    let names: Vec<_> = r.iter().map(|x| (x.counterparty.as_str(), x.next_expected)).collect();
    assert!(names.iter().any(|(n, d0)| n.to_lowercase().contains("antivirus") && *d0 == d("2027-03-18")), "{names:?}");
    assert!(!names.iter().any(|(n, _)| n.to_lowercase().contains("gym")), "{names:?}");
    assert!(names.iter().any(|(n, d0)| n.to_lowercase().contains("rent") && *d0 == d("2027-01-01")), "{names:?}");
    // so the rest of December holds no rent
    let a = lt_money::goals::available(&v, today, lt_core::Currency::CAD).unwrap();
    assert_eq!(a.bills_due.minor, 0);
}

#[test]
fn a_habit_isnt_a_double_charge() {
    let mut v = vault();
    account(&mut v, "visa", AccountKind::CreditCard);
    let mut rows = vec![];
    // Two bus fares a day, four days: a habit.
    for (i, day) in ["2026-11-02", "2026-11-03", "2026-11-04", "2026-11-05"].iter().enumerate() {
        rows.push(txn(day, -335, "SAMPLE TRANSIT FARE", &format!("row:{i}a")));
        rows.push(txn(day, -335, "SAMPLE TRANSIT FARE", &format!("row:{i}b")));
    }
    // The same dinner twice, once: worth asking about.
    rows.push(txn("2026-11-07", -4599, "EXAMPLE BISTRO", "row:x1"));
    rows.push(txn("2026-11-07", -4599, "EXAMPLE BISTRO", "row:x2"));
    v.execute(MoneyCmd::ImportTransactions { account_id: "visa".into(), rows, source_kind: "csv".into(), batch_id: "b1".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let s = lt_capture::reconcile::find_matches(&mut v).unwrap();
    let again: Vec<_> = s.iter().filter(|x| x.reason.contains("charged again")).collect();
    assert_eq!(again.len(), 1, "only the dinner: {:?}", again.iter().map(|x| &x.reason).collect::<Vec<_>>());
}

#[test]
fn receipt_that_doesnt_add_up_is_never_accepted() {
    let mut v = vault();
    let r = Receipt {
        id: "bad".into(), document_id: None, merchant: "Store".into(), purchased_on: d("2026-11-03"), currency: Currency::CAD,
        subtotal: None, tax: Some(cad(100)), total: cad(9999),
        lines: vec![ReceiptLine { raw_text: "X".into(), product: None, quantity: "1".into(), unit: None, unit_price: None, amount: cad(1000), discount: cad(0), bbox: None }],
    };
    let out = v.execute(CaptureCmd::SaveReceipt { receipt: r }.into_command()).unwrap();
    assert!(out.message.is_some());
    assert!(v.execute(CaptureCmd::AcceptReceipt { id: "bad".into() }.into_command()).is_err());
}

#[test]
fn ocr_text_never_invents_a_total() {
    let lines: Vec<lt_parsers::receipt::TextLine> = ["COSTCO WHOLESALE", "2026-11-03", "MILK 2L 5.99", "EGGS 4.29"]
        .iter().map(|t| lt_parsers::receipt::TextLine { text: t.to_string(), bbox: None }).collect();
    let draft = lt_parsers::receipt::parse(&lines, Currency::CAD, d("2026-12-01"));
    assert!(draft.total.is_none());
    assert!(draft.receipt.is_none(), "no total, no receipt; goes to review");
}

// ---------------------------------------------------------------- sync

#[test]
fn concurrent_amount_edits_become_a_conflict_and_replays_are_idempotent() {
    let mut a = vault();
    account(&mut a, "chq", AccountKind::Chequing);
    a.execute(MoneyCmd::AddTransaction { id: "t1".into(), account_id: "chq".into(), txn: txn("2026-11-03", -5843, "Costco", "x"), source_kind: "manual".into() }.into_command()).unwrap();
    let mut b = Vault::open_in_memory("dev-b", features()).unwrap();
    for (_, e) in a.events_since(0).unwrap() {
        b.apply_remote(e.clone()).unwrap();
        assert_eq!(b.apply_remote(e).unwrap().message.as_deref(), Some("already applied"));
    }
    // Both devices edit the same amount from the same starting value.
    a.execute(MoneyCmd::EditTransactionAmount { id: "t1".into(), expected: cad(-5843), new: cad(-5900) }.into_command()).unwrap();
    b.execute(MoneyCmd::EditTransactionAmount { id: "t1".into(), expected: cad(-5843), new: cad(-6000) }.into_command()).unwrap();
    let from_b: Vec<_> = b.events_since(0).unwrap().into_iter().map(|x| x.1).filter(|e| e.device_id == "dev-b").collect();
    for e in from_b {
        a.apply_remote(e).unwrap();
    }
    assert_eq!(a.conflicts().unwrap().len(), 1, "never silently overwritten");
}

#[test]
fn tampered_or_foreign_envelopes_are_rejected() {
    let vk = lt_crypto::VaultKey::generate();
    let me = lt_crypto::DeviceIdentity::generate();
    let pubk = me.public("pc");
    let env = lt_crypto::seal(&vk, &me, "vault1", &pubk.device_id, "e1", 1, 0, 1, b"hello").unwrap();
    assert_eq!(&*lt_crypto::open(&vk, &env, &pubk, "vault1").unwrap(), b"hello");
    let mut bad = env.clone();
    bad.lamport = 99;
    assert!(lt_crypto::open(&vk, &bad, &pubk, "vault1").is_err(), "header changed");
    assert!(lt_crypto::open(&vk, &env, &pubk, "vault2").is_err(), "other vault");
    let stranger = lt_crypto::DeviceIdentity::generate().public("x");
    assert!(lt_crypto::open(&vk, &env, &stranger, "vault1").is_err(), "unknown device");
}

#[test]
fn key_grant_reaches_only_its_device() {
    let vk = lt_crypto::VaultKey::generate();
    let owner = lt_crypto::DeviceIdentity::generate();
    let phone = lt_crypto::DeviceIdentity::generate();
    let other = lt_crypto::DeviceIdentity::generate();
    let (op, pp) = (owner.public("pc"), phone.public("phone"));
    let g = lt_crypto::grant_key(&vk, &owner, &op, &pp).unwrap();
    assert_eq!(lt_crypto::accept_grant(&g, &phone, &op).unwrap().0, vk.0);
    assert!(lt_crypto::accept_grant(&g, &other, &op).is_err());
    assert_eq!(lt_crypto::pairing_code(&op, &pp, b"n"), lt_crypto::pairing_code(&pp, &op, b"n"), "both screens show the same code");
}

#[test]
fn unsafe_sync_package_paths_are_refused() {
    let pkg = serde_json::json!({ "format": "lifethrift-package/1", "vault_id": "v1", "files": { "../../evil.txt": "AAAA" } });
    let dir = std::env::temp_dir().join(format!("lt-pkg-{}", std::process::id()));
    assert!(lt_sync::import_package(pkg.to_string().as_bytes(), &dir).is_err());
}

// ---------------------------------------------------------------- recovery

#[test]
fn recovery_secret_restores_and_wrong_key_fails_safely() {
    let vk = lt_crypto::VaultKey::generate();
    let secret = lt_crypto::new_recovery_secret();
    let w = lt_crypto::wrap(&vk, secret.as_bytes(), "recovery").unwrap();
    // Typed loosely: lowercase, spaces instead of dashes, O for 0.
    let typed = secret.to_lowercase().replace('-', " ").replace('0', "o");
    let back = lt_crypto::unwrap(&w, lt_crypto::normalize_recovery(&typed).as_bytes()).unwrap();
    assert_eq!(back.0, vk.0);
    assert!(lt_crypto::unwrap(&w, b"not-it").is_err());
}

// ---------------------------------------------------------------- parser abuse

#[test]
fn hostile_files_are_refused() {
    assert!(lt_parsers::sniff(b"PK\x03\x04zip").is_err(), "archives");
    assert!(lt_parsers::sniff(&vec![0u8; 51 * 1024 * 1024]).is_err(), "over 50 MB");
    assert!(lt_parsers::pdf::has_active_content(b"%PDF-1.7 /OpenAction << /JS (app.alert(1)) >>"));
    assert!(lt_parsers::ofx::parse(b"not ofx").is_err());
}

#[test]
fn bank_csv_bad_rows_are_listed_not_dropped() {
    let csv = b"Date,Description,Amount\n2026-11-03,COSTCO,-58.43\nnot-a-date,X,1.00\n2026-11-04,PAY,5800.00\n";
    let m = lt_parsers::bank_csv::detect(csv).unwrap();
    let p = lt_parsers::bank_csv::parse(csv, &m, Currency::CAD, "t.csv").unwrap();
    assert_eq!(p.rows.len(), 2);
    assert_eq!(p.skipped.len(), 1);
}

// ---------------------------------------------------------------- modules and migration

#[test]
fn switched_off_module_refuses_writes_and_keeps_data() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    v.execute(CoreCmd::SetModule { module: "money".into(), enabled: false }.into_command()).unwrap();
    let r = v.execute(MoneyCmd::AddTransaction { id: "t".into(), account_id: "chq".into(), txn: txn("2026-11-03", -100, "x", "y"), source_kind: "manual".into() }.into_command());
    assert!(r.is_err());
    assert!(v.execute(CoreCmd::SetModule { module: "core".into(), enabled: false }.into_command()).is_err(), "core stays on");
}

#[test]
fn audit_log_is_append_only() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    assert!(v.conn().execute("DELETE FROM audit_event", []).is_err());
    assert!(v.conn().execute("UPDATE audit_event SET command='x'", []).is_err());
    // LT-006: the read connection refuses any write, not just audit rows.
    assert!(v.conn().execute("DELETE FROM account", []).is_err());
}

#[test]
fn unknown_module_command_is_rejected() {
    let mut v = vault();
    assert!(v.execute(Command { module: "nope".into(), body: serde_json::json!({"cmd": "x"}) }).is_err());
}

// ---------------------------------------------------------------- watchers / markets

#[test]
fn market_holidays_match_tmx_and_nyse_rules() {
    use lt_quotes::markets::holiday;
    assert_eq!(holiday(d("2026-04-03"), "ca"), Some("Good Friday"));
    assert_eq!(holiday(d("2026-05-18"), "ca"), Some("Victoria Day"));
    assert_eq!(holiday(d("2026-08-03"), "ca"), Some("Civic Holiday"));
    assert_eq!(holiday(d("2026-06-19"), "us"), Some("Juneteenth"));
    assert_eq!(holiday(d("2026-11-26"), "us"), Some("Thanksgiving"));
    assert_eq!(holiday(d("2026-12-28"), "ca"), Some("Boxing Day"), "Boxing Day on Saturday moves to Monday");
    assert_eq!(holiday(d("2026-12-02"), "ca"), None);
}

#[test]
fn quote_errors_never_echo_the_key() {
    let e = lt_quotes::QuoteError::Network("timed out".into()).to_string();
    assert!(!e.contains("apikey"));
    assert!(lt_quotes::get("https://evil.example.com/?apikey=SECRET").is_err(), "host allowlist");
}

#[test]
fn fmp_quote_parses_like_the_desktop_app() {
    let body = r#"[{"symbol":"VFV.TO","name":"Vanguard S&P 500","price":152.31,"changePercentage":-0.42,"dayLow":151.9,"dayHigh":153.0,"yearLow":120.1,"yearHigh":160.2,"timestamp":1764700000}]"#;
    let q = lt_quotes::parse_fmp(body, "VFV.TO").unwrap();
    assert_eq!(q.price, 152.31);
    assert_eq!(q.change_pct, Some(-0.42));
    assert!(lt_quotes::parse_fmp(body, "AAPL").is_none(), "wrong symbol answer ignored");
}

// ---------------------------------------------------------------- merchant and item names

#[test]
fn canadian_statement_lines_get_one_clean_name() {
    use lt_money::merchants::{clean_name, is_grocery};
    for (raw, want) in [
        ("COSTCO WHOLESALE W100 SAMPLETOWN ON", "Costco"),
        ("COSTCO GAS W100", "Costco Gas"),
        ("NOFRILLS SAM'S #1234", "No Frills"),
        ("REAL CDN SUPERSTORE #1234", "Real Canadian Superstore"),
        ("AMZN Mktp CA*XXXXXXXXX", "Amazon"),
        ("UBER* EATS PENDING", "Uber Eats"),
        ("SQ *BLUE BOTTLE COFFEE", "Blue Bottle Coffee"),
        ("TST* THE KEG #45", "The Keg"),
        ("NETFLIX.COM 866-579-7172", "Netflix"),
    ] {
        assert_eq!(clean_name(raw), want, "{raw}");
    }
    assert!(is_grocery("FRESHCO #1234"));
    assert!(!is_grocery("COSTCO GAS W100"), "fuel is not groceries");
    assert!(!is_grocery("SHOPPERS DRUG MART #1234"));
}

#[test]
fn receipt_item_names_group_across_brands_and_sizes() {
    use lt_household::items::parse_item;
    assert_eq!(parse_item("1234567 KS ORG CHKN THGH 2KG").0, "organic chicken thighs");
    assert_eq!(parse_item("PC HOMO MILK 4L").0, "milk");
    assert_eq!(parse_item("NN LG EGGS 12CT").0, "large eggs");
    assert_eq!(parse_item("CMPL GRK YGT 750G").1, Some("Compliments"));
}

#[test]
fn india_bangladesh_uk_eu_us_lines_and_receipts() {
    use lt_money::merchants::{clean_name, suggested_category};
    for (raw, want) in [
        ("UPI/DR/412345678901/SWIGGY/YESB/swiggy@ybl", "Swiggy"),
        ("POS 4512XXXX DMART AVENUE SUPERMARTS MUMBAI", "DMart"),
        ("SHWAPNO ACI LOGISTICS DHAKA", "Shwapno"),
        ("SAINSBURYS S/MKTS", "Sainsbury's"),
        ("WM MORRISON STORE", "Morrisons"),
        ("WHOLEFDS MKT 10450", "Whole Foods"),
        ("BIEDRONKA 1234 WARSZAWA", "Biedronka"),
    ] {
        assert_eq!(clean_name(raw), want, "{raw}");
    }
    assert_eq!(suggested_category("UPI/DR/412345678901/SWIGGY/YESB"), Some("Eating out"));
    // Bangladesh receipt: VAT line, Tk symbol, day-first date.
    let lines: Vec<lt_parsers::receipt::TextLine> = ["SHWAPNO", "Date: 02-12-2026", "MINIKET CHAL 5KG 410.00", "RADHUNI HOLUD 200G 95.00", "MURGI BROILER 1.2KG 288.00", "VAT 5% 39.65", "Net Payable Tk 832.65"]
        .iter().map(|t| lt_parsers::receipt::TextLine { text: t.to_string(), bbox: None }).collect();
    let r = lt_parsers::receipt::parse(&lines, Currency::new("BDT").unwrap(), d("2026-12-10"));
    assert!(r.sums_match);
    assert_eq!(r.date, Some(d("2026-12-02")));
    assert_eq!(Money::parse("₹1,23,456.50", Currency::new("INR").unwrap()).unwrap().minor, 12345650);
}

// ---------------------------------------------------------------- superficial loss (synthetic)

fn trade(v: &mut Vault, id: &str, acct: &str, day: &str, action: lt_invest::TradeAction, qty: &str, px: i64) {
    let t = lt_invest::Trade { id: id.into(), account_id: acct.into(), security_id: "xyz".into(), traded_on: d(day), action, quantity: qty.into(), price: cad(px), fees: cad(0), fx_rate: None };
    v.execute(lt_invest::InvestCmd::RecordTrade { trade: t }.into_command()).unwrap();
}

fn loss_setup(buyback_in: Option<&str>) -> Vault {
    use lt_invest::TradeAction::*;
    let mut v = vault();
    account(&mut v, "brk", AccountKind::Investment);
    account(&mut v, "tfsa", AccountKind::Tfsa);
    v.execute(lt_invest::InvestCmd::AddSecurity { id: "xyz".into(), symbol: "XYZ".into(), exchange: "TSX".into(), name: None, currency: Currency::CAD }.into_command()).unwrap();
    trade(&mut v, "t1", "brk", "2026-01-10", Buy, "100", 50_00);
    trade(&mut v, "t2", "brk", "2026-03-01", Sell, "100", 40_00); // $1,000 loss
    if let Some(a) = buyback_in {
        trade(&mut v, "t3", a, "2026-03-15", Buy, "100", 41_00); // within 30 days
    }
    v
}

#[test]
fn superficial_loss_is_denied_and_added_to_the_new_shares() {
    let v = loss_setup(Some("brk"));
    let s = lt_invest::dispositions(&v, d("2026-01-01"), d("2026-12-31")).unwrap();
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].denied_loss_cad.minor, 1_000_00);
    assert_eq!(s[0].gain_cad.minor, 0);
    let acb = lt_invest::adjusted_cost_base(&v, d("2026-12-31")).unwrap();
    assert_eq!(acb[0].acb_cad.minor, 4_100_00 + 1_000_00, "denied loss goes onto the cost of the shares bought back");
}

#[test]
fn loss_with_no_buyback_counts_in_full() {
    let v = loss_setup(None);
    let s = lt_invest::dispositions(&v, d("2026-01-01"), d("2026-12-31")).unwrap();
    assert_eq!(s[0].gain_cad.minor, -1_000_00);
    assert_eq!(s[0].denied_loss_cad.minor, 0);
}

#[test]
fn buyback_in_a_tfsa_still_denies_the_loss_and_it_is_gone() {
    let v = loss_setup(Some("tfsa"));
    let s = lt_invest::dispositions(&v, d("2026-01-01"), d("2026-12-31")).unwrap();
    assert_eq!(s[0].denied_loss_cad.minor, 1_000_00, "CRA counts registered accounts too");
    let acb = lt_invest::adjusted_cost_base(&v, d("2026-12-31")).unwrap();
    let x = acb.iter().find(|a| a.symbol == "XYZ").unwrap();
    assert_eq!(x.acb_cad.minor, 0, "nothing taxable left to add it to");
    assert!(x.notes.iter().any(|n| n.contains("lost for good")));
}

// ---------------------------------------------------------------- TFSA room (synthetic)

fn tfsa_flow(v: &mut Vault, id: &str, day: &str, minor: i64, kind: &str) {
    let flow = lt_tax::Flow { id: id.into(), plan: "tfsa".into(), on: d(day), amount: cad(minor), kind: kind.into(), txn_id: None, note: None };
    v.execute(lt_tax::TaxCmd::AddFlow { flow }.into_command()).unwrap();
}

fn tfsa_room(v: &mut Vault, year: i32, minor: i64) {
    v.execute(lt_tax::TaxCmd::SetRoom { plan: "tfsa".into(), year, room: cad(minor), unused: None, source: "cra".into() }.into_command()).unwrap();
}

#[test]
fn tfsa_over_contribution_costs_one_percent_a_month_until_fixed() {
    let mut v = vault();
    tfsa_room(&mut v, 2026, 7_000_00);
    tfsa_flow(&mut v, "f1", "2026-03-05", 10_000_00, "contribution"); // $3,000 over
    tfsa_flow(&mut v, "f2", "2026-06-10", 3_000_00, "withdrawal"); // fixes it
    let r = lt_tax::room::tfsa(&v, d("2026-12-02")).unwrap();
    assert_eq!(r.available.minor, 0);
    assert_eq!(r.over_by.minor, 0);
    // Over in March, April, May and June (the highest excess in a month counts): 4 × $30.
    assert_eq!(r.penalty_so_far.minor, 120_00);
    // A withdrawal that only fixed an excess doesn't come back next year.
    assert_eq!(r.next_jan.unwrap().minor, 7_500_00);
}

#[test]
fn tfsa_withdrawal_comes_back_the_next_january() {
    let mut v = vault();
    tfsa_room(&mut v, 2025, 7_000_00);
    tfsa_flow(&mut v, "f1", "2025-02-01", 7_000_00, "contribution");
    tfsa_flow(&mut v, "f2", "2025-08-15", 2_000_00, "withdrawal");
    let r = lt_tax::room::tfsa(&v, d("2026-12-02")).unwrap();
    assert_eq!(r.available.minor, 9_000_00, "2026 limit $7,000 + $2,000 withdrawn in 2025");
    assert_eq!(r.penalty_so_far.minor, 0);
    // Re-contributing in the same year is the classic trap: watch it get flagged.
    tfsa_flow(&mut v, "f3", "2026-11-01", 11_000_00, "contribution");
    let r = lt_tax::room::tfsa(&v, d("2026-12-02")).unwrap();
    assert_eq!(r.over_by.minor, 2_000_00);
    assert_eq!(r.penalty_per_month.minor, 20_00);
}

// ---------------------------------------------------------------- bug-hunt fixes (synthetic)

#[test]
fn transfers_are_not_bank_fees() {
    assert_eq!(lt_money::bank_type_category("INTERAC E-TRANSFER SENT JANE", false), None.or(lt_money::bank_type_category("INTERAC E-TRANSFER SENT JANE", false)).filter(|c| *c != "Fees"));
    assert_ne!(lt_money::bank_type_category("TRANSFER TO SAVINGS", false), Some("Fees"));
    assert_eq!(lt_money::bank_type_category("NSF CHARGE", false), Some("Fees"));
}

#[test]
fn money_moved_between_your_own_accounts_is_a_transfer() {
    for line in ["TRANSFER TO SAVINGS", "TRANSFER FROM SAVINGS 1234", "TFR TO CHQ", "INTERNET TRANSFER 000123", "ONLINE TRANSFER TO SAV"] {
        assert_eq!(lt_money::bank_type_category(line, false), Some("Transfer"), "{line}");
    }
    for line in ["INTERAC E-TRANSFER SENT A SAMPLE", "E-TRANSFER SENT A. SAMPLE", "REMITLY TRANSFER", "WISE TRANSFER"] {
        assert_ne!(lt_money::bank_type_category(line, false), Some("Transfer"), "{line}");
    }
}

#[test]
fn the_same_csv_saved_twice_or_with_new_rows_on_top_adds_only_new_rows() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    let m = lt_parsers::bank_csv::detect(b"Date,Description,Amount\n2026-11-03,COSTCO,-58.43\n").unwrap();
    let import = |v: &mut Vault, csv: &str, name: &str, batch: &str| {
        let p = lt_parsers::bank_csv::parse(csv.as_bytes(), &m, Currency::CAD, name).unwrap();
        v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: p.rows, source_kind: "csv".into(), batch_id: batch.into(), statement: None, skipped_locked: 0 }.into_command()).unwrap().inserted
    };
    let first = "Date,Description,Amount\n2026-11-04,COFFEE,-4.00\n2026-11-04,COFFEE,-4.00\n2026-11-03,COSTCO,-58.43\n";
    assert_eq!(import(&mut v, first, "activity.csv", "b1"), 3, "two coffees the same day stay two");
    assert_eq!(import(&mut v, first, "activity (1).csv", "b2"), 0, "same file, new name");
    let newer = "Date,Description,Amount\n2026-11-05,BAKERY,-6.00\n2026-11-04,COFFEE,-4.00\n2026-11-04,COFFEE,-4.00\n2026-11-03,COSTCO,-58.43\n";
    assert_eq!(import(&mut v, newer, "activity.csv", "b3"), 1, "only the new row");
}

#[test]
fn a_voided_line_stays_gone_on_reimport() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    let rows = vec![txn("2026-11-03", -5843, "COSTCO", "r1")];
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: rows.clone(), source_kind: "csv".into(), batch_id: "b1".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let id: String = v.conn().query_row("SELECT id FROM txn", [], |r| r.get(0)).unwrap();
    v.execute(MoneyCmd::VoidTransaction { id }.into_command()).unwrap();
    let b = v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows, source_kind: "csv".into(), batch_id: "b2".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    assert_eq!(b.inserted, 0);
}

#[test]
fn loan_calculator_refuses_zero_payments_a_year() {
    assert!(lt_money::amortize(cad(100_000_00), Decimal::from_str("0.05").unwrap(), 0, cad(1_000_00), cad(0)).is_err());
}

#[test]
fn a_split_recorded_in_two_accounts_counts_once() {
    use lt_invest::TradeAction::*;
    let mut v = vault();
    account(&mut v, "a1", AccountKind::Investment);
    account(&mut v, "a2", AccountKind::Investment);
    v.execute(lt_invest::InvestCmd::AddSecurity { id: "xyz".into(), symbol: "XYZ".into(), exchange: "TSX".into(), name: None, currency: Currency::CAD }.into_command()).unwrap();
    for (id, acct) in [("b1", "a1"), ("b2", "a2")] {
        trade(&mut v, id, acct, "2026-01-10", Buy, "10", 100_00);
    }
    for (id, acct) in [("s1", "a1"), ("s2", "a2")] {
        trade(&mut v, id, acct, "2026-02-01", Split, "2", 0);
    }
    trade(&mut v, "x", "a1", "2026-03-01", Sell, "20", 40_00);
    let s = lt_invest::dispositions(&v, d("2026-01-01"), d("2026-12-31")).unwrap();
    assert_eq!(s[0].acb_cad.minor, 1_000_00, "20 of 40 shares, cost $2,000 total");
    assert_eq!(s[0].gain_cad.minor, -200_00);
}

#[test]
fn tfsa_interest_is_not_on_the_return() {
    let mut v = vault();
    account(&mut v, "tfsa", AccountKind::Tfsa);
    v.execute(MoneyCmd::ImportTransactions { account_id: "tfsa".into(), rows: vec![txn("2026-06-30", 1_200_00, "INTEREST", "i1")], source_kind: "csv".into(), batch_id: "b".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let id: String = v.conn().query_row("SELECT id FROM txn", [], |r| r.get(0)).unwrap();
    let cat: String = match v.conn().query_row("SELECT id FROM category WHERE name='Interest'", [], |r| r.get(0)) {
        Ok(c) => c,
        Err(_) => {
            v.execute(CoreCmd::CreateCategory { id: "cat-int".into(), name: "Interest".into(), parent_id: None, kind: "income".into() }.into_command()).unwrap();
            "cat-int".into()
        }
    };
    v.execute(MoneyCmd::CategorizeTransaction { id, category_id: Some(cat) }.into_command()).unwrap();
    // A chequing account's interest still counts, so the test isn't passing by accident.
    account(&mut v, "chq", AccountKind::Chequing);
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: vec![txn("2026-06-30", 10_00, "INTEREST", "i2")], source_kind: "csv".into(), batch_id: "b2".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let id2: String = v.conn().query_row("SELECT id FROM txn WHERE account_id='chq'", [], |r| r.get(0)).unwrap();
    let cat2: String = v.conn().query_row("SELECT id FROM category WHERE name='Interest'", [], |r| r.get(0)).unwrap();
    v.execute(MoneyCmd::CategorizeTransaction { id: id2, category_id: Some(cat2) }.into_command()).unwrap();
    let ty = lt_tax::year::tax_year(&v, 2026).unwrap();
    assert_eq!(ty.input.interest, 10_00, "only the chequing interest");
}

// ---------------------------------------------------------------- why did I spend more (synthetic)

#[test]
fn why_splits_the_change_into_reasons_that_add_up() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    let mut rows = vec![];
    let mut n = 0;
    let mut add = |day: &str, minor: i64, who: &str| {
        n += 1;
        rows.push(txn(day, minor, who, &format!("w{n}")));
    };
    for m in ["08", "09", "10"] {
        add(&format!("2026-{m}-05"), -15_99, "STREAMFLIX.COM"); // a bill (repeats monthly)
    }
    // October (the "before" month)
    add("2026-10-03", -40_00, "SAMPLE CAFE");
    add("2026-10-12", -100_00, "FRESH MARKET");
    add("2026-10-20", -30_00, "OLD GYM");
    // November: bill up, cafe twice and dearer, groceries pricier, a one-off, a new place, gym stopped
    add("2026-11-05", -17_99, "STREAMFLIX.COM");
    add("2026-11-03", -45_00, "SAMPLE CAFE");
    add("2026-11-18", -45_00, "SAMPLE CAFE");
    add("2026-11-12", -130_00, "FRESH MARKET");
    add("2026-11-22", -480_00, "AUTO REPAIR SHOP");
    add("2026-11-25", -25_00, "NEW BAKERY");
    add("2026-11-26", -12_00, "NEW BAKERY");
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows, source_kind: "csv".into(), batch_id: "b".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();

    let w = lt_insights::why::why(&v, d("2026-12-02"), Currency::CAD).unwrap();
    assert_eq!((w.this_label.as_str(), w.base_label.as_str()), ("November", "October"));
    let change = w.this_total.minor - w.base_total.minor;
    assert_eq!(w.reasons.iter().map(|r| r.delta.minor).sum::<i64>(), change, "reasons add up exactly");
    let get = |k: &str| w.reasons.iter().find(|r| r.key == k).map(|r| r.delta.minor).unwrap_or(0);
    assert_eq!(get("one_time"), 480_00);
    assert_eq!(get("new_places"), 37_00);
    assert_eq!(get("bills"), 2_00);
    assert_eq!(get("stopped"), -30_00);
    assert_eq!(get("more_often"), 40_00, "one extra cafe visit at October's price");
    assert_eq!(get("paid_more"), 10_00 + 30_00, "cafe $5 more each time ×2, groceries $30 more");
    assert_eq!(w.reasons[0].key, "one_time", "biggest first");
}

// ---------------------------------------------------------------- split lines (IDEA-006)

fn category(v: &mut Vault, id: &str) {
    v.execute(CoreCmd::CreateCategory { id: id.into(), name: id.into(), parent_id: None, kind: "expense".into() }.into_command()).unwrap();
}

fn part(cat: &str, minor: i64) -> lt_money::SplitPart {
    lt_money::SplitPart { category_id: Some(cat.into()), amount: cad(minor), memo: None }
}

#[test]
fn split_parts_add_up_survive_reimport_and_count_in_reports() {
    let mut v = vault();
    account(&mut v, "visa", AccountKind::CreditCard);
    category(&mut v, "Groceries");
    category(&mut v, "Household");
    let rows = vec![txn("2026-11-03", -10_000, "COSTCO WHOLESALE", "s1")];
    v.execute(MoneyCmd::ImportTransactions { account_id: "visa".into(), rows: rows.clone(), source_kind: "csv".into(), batch_id: "b1".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let id = "b1-0".to_string();

    // Parts must add up exactly, in the line's direction.
    let split = |v: &mut Vault, parts: Vec<lt_money::SplitPart>| v.execute(MoneyCmd::SplitTransaction { id: id.clone(), parts }.into_command());
    assert!(split(&mut v, vec![part("Groceries", -6_000), part("Household", -3_999)]).is_err(), "one cent short");
    assert!(split(&mut v, vec![part("Groceries", -12_000), part("Household", 2_000)]).is_err(), "a part going the other way");
    assert!(split(&mut v, vec![part("Groceries", -10_000)]).is_err(), "one part isn't a split");
    split(&mut v, vec![part("Groceries", -6_500), part("Household", -3_500)]).unwrap();

    // Same file again: no duplicate, parts kept.
    let again = v.execute(MoneyCmd::ImportTransactions { account_id: "visa".into(), rows, source_kind: "csv".into(), batch_id: "b2".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    assert_eq!(again.inserted, 0);

    let by_cat = lt_money::spending_by_category(&v, d("2026-11-01"), d("2026-11-30"), Currency::CAD).unwrap();
    let got = |c: &str| by_cat.iter().find(|x| x.category_id.as_deref() == Some(c)).map(|x| x.spent.minor);
    assert_eq!((got("Groceries"), got("Household")), (Some(6_500), Some(3_500)));
    assert!(by_cat.iter().all(|x| x.category_id.is_some()), "nothing left uncategorized");
    let cf = lt_money::cash_flow(&v, d("2026-11-01"), d("2026-11-30"), Currency::CAD).unwrap();
    assert_eq!((cf.expenses.minor, cf.uncategorized_count), (10_000, 0), "the line counts once in totals");

    // Amount edits wait until the split is undone; one category undoes it.
    assert!(v.execute(MoneyCmd::EditTransactionAmount { id: id.clone(), expected: cad(-10_000), new: cad(-9_000) }.into_command()).is_err());
    v.execute(MoneyCmd::CategorizeTransaction { id: id.clone(), category_id: Some("Groceries".into()) }.into_command()).unwrap();
    let by_cat = lt_money::spending_by_category(&v, d("2026-11-01"), d("2026-11-30"), Currency::CAD).unwrap();
    assert_eq!(by_cat.len(), 1);
    assert_eq!(by_cat[0].spent.minor, 10_000);
}

// ---------------------------------------------------------------- reconcile and lock (IDEA-008)

#[test]
fn reconciled_period_is_locked_until_unlocked() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    let rows = vec![txn("2026-10-05", 300_000, "PAYROLL", "l1"), txn("2026-10-20", -12_345, "HYDRO OTTAWA", "l2"), txn("2026-11-02", -4_000, "SHOPPERS", "l3")];
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows, source_kind: "csv".into(), batch_id: "b".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let lock = |v: &mut Vault, minor: i64| v.execute(MoneyCmd::ReconcileAndLock { account_id: "chq".into(), through: d("2026-10-31"), balance: cad(minor) }.into_command());

    let off = lock(&mut v, 287_600).unwrap_err().to_string();
    assert!(off.contains("off by"), "{off}");
    lock(&mut v, 287_655).unwrap();

    // Inside the closed period: no new lines, no removals, no amount changes.
    assert!(v.execute(MoneyCmd::VoidTransaction { id: "b-1".into() }.into_command()).is_err());
    assert!(v.execute(MoneyCmd::EditTransactionAmount { id: "b-1".into(), expected: cad(-12_345), new: cad(-12_000) }.into_command()).is_err());
    assert!(v.execute(MoneyCmd::AddTransaction { id: "m1".into(), account_id: "chq".into(), txn: txn("2026-10-15", -500, "CASH", "m1"), source_kind: "manual".into() }.into_command()).is_err());
    let late = v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: vec![txn("2026-10-25", -999, "LATE LINE", "l9")], source_kind: "csv".into(), batch_id: "b9".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    assert_eq!(late.inserted, 0);
    assert!(late.message.unwrap().contains("locked"));
    // After it: business as usual.
    v.execute(MoneyCmd::VoidTransaction { id: "b-2".into() }.into_command()).unwrap();

    // Unlocking is its own step, and then edits work again.
    v.execute(MoneyCmd::UnlockPeriod { account_id: "chq".into() }.into_command()).unwrap();
    v.execute(MoneyCmd::VoidTransaction { id: "b-1".into() }.into_command()).unwrap();
}

// ---------------------------------------------------------------- online services (IDEA-014)

#[test]
fn nothing_goes_out_when_every_service_is_off() {
    use lt_quotes::online::{self, Service};
    for s in Service::ALL {
        online::set(s, false);
    }
    let before = online::sent();
    for s in Service::ALL {
        for host in s.hosts() {
            let e = lt_quotes::get(&format!("https://{host}/anything")).unwrap_err();
            assert!(matches!(e, lt_quotes::QuoteError::Off(_)), "{host}: {e}");
        }
    }
    assert!(lt_quotes::boc_rate("USD").is_err());
    let keys = vec![(lt_quotes::Provider::Fmp, "KEY".to_string())];
    let mut pacer = lt_quotes::Pacer::default();
    let (got, problems) = lt_quotes::refresh(&["VFV.TO".into(), "AAPL".into()], &keys, &lt_quotes::Pace::default(), &mut pacer, chrono::Utc::now());
    assert!(got.is_empty() && problems.is_empty());
    assert_eq!(online::sent(), before, "no request left the app");
    // Every host the app may reach belongs to a switch.
    for s in Service::ALL {
        online::set(s, true);
    }
}

// ---------------------------------------------------------------- scheduled entries (IDEA-009)

#[test]
fn bill_postpone_keeps_its_usual_day_and_skip_moves_on() {
    use lt_household::{HouseholdCmd, Obligation};
    let mut v = vault();
    let ob = Obligation { id: "rent".into(), title: "Rent".into(), kind: "bill".into(), due_on: d("2026-12-01"), recurrence: Some("monthly".into()), amount: Some(cad(180_000)), linked_asset: None, document_id: None, source_clause: None, category_id: None };
    v.execute(HouseholdCmd::AddObligation { obligation: ob }.into_command()).unwrap();
    let due = |v: &Vault| v.conn().query_row("SELECT due_on FROM obligation WHERE id='rent'", [], |r| r.get::<_, String>(0)).unwrap();

    assert!(v.execute(HouseholdCmd::PostponeObligation { id: "rent".into(), to: d("2026-11-30") }.into_command()).is_err(), "only later");
    v.execute(HouseholdCmd::PostponeObligation { id: "rent".into(), to: d("2026-12-04") }.into_command()).unwrap();
    assert_eq!(due(&v), "2026-12-04");
    v.execute(HouseholdCmd::CompleteObligation { id: "rent".into(), due: None }.into_command()).unwrap();
    assert_eq!(due(&v), "2027-01-01", "back on the 1st after a one-time delay");
    v.execute(HouseholdCmd::SkipObligation { id: "rent".into(), due: None }.into_command()).unwrap();
    assert_eq!(due(&v), "2027-02-01");
}

// ---------------------------------------------------------------- visible rules (IDEA-007)

fn rule(id: &str, value: &str, cat: &str) -> lt_money::rules::Rule {
    lt_money::rules::Rule { id: id.into(), position: 0, field: "payee".into(), op: "contains".into(), value: value.into(), min_minor: None, max_minor: None, account_id: None, set_category: Some(cat.into()), set_payee: None, enabled: true }
}

#[test]
fn rules_run_in_order_preview_first_and_undo() {
    let mut v = vault();
    account(&mut v, "visa", AccountKind::CreditCard);
    category(&mut v, "Coffee");
    category(&mut v, "Household");
    let rows = vec![txn("2026-11-03", -550, "TIM HORTONS #12", "a"), txn("2026-11-04", -8_200, "WALMART SUPERCENTER", "b"), txn("2026-11-05", -1_299, "WALMART.CA", "c")];
    v.execute(MoneyCmd::ImportTransactions { account_id: "visa".into(), rows, source_kind: "csv".into(), batch_id: "b".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let cat_of = |v: &Vault, id: &str| v.conn().query_row("SELECT category_id FROM txn WHERE id=?1", [id], |r| r.get::<_, Option<String>>(0)).unwrap();

    // Two rules: the narrower one sits on top, so it wins.
    let mut small = rule("r-small", "WALMART", "Coffee");
    small.max_minor = Some(2_000);
    v.execute(MoneyCmd::SaveRule { rule: rule("r-wal", "WALMART", "Household") }.into_command()).unwrap();
    v.execute(MoneyCmd::SaveRule { rule: small }.into_command()).unwrap();
    v.execute(MoneyCmd::MoveRule { id: "r-small".into(), to: 1 }.into_command()).unwrap();
    let order: Vec<String> = lt_money::rules::all(&v).unwrap().into_iter().map(|r| format!("{}:{}", r.position, r.id)).collect();
    assert_eq!(order, ["1:r-small", "2:r-wal"]);
    assert!(v.execute(MoneyCmd::SaveRule { rule: lt_money::rules::Rule { set_category: None, ..rule("r-x", "AB", "Coffee") } }.into_command()).is_err(), "nothing to set");

    // Preview changes nothing; applying changes exactly what was previewed.
    let r = lt_money::rules::all(&v).unwrap().into_iter().find(|r| r.id == "r-wal").unwrap();
    let preview = lt_money::rules::preview(&v, &r, false).unwrap();
    assert_eq!(preview.len(), 2);
    let before = (cat_of(&v, "b-1"), cat_of(&v, "b-2"));
    let out = v.execute(MoneyCmd::ApplyRule { id: "r-wal".into(), run_id: "run1".into(), only_unset: false, lines: None, set: None }.into_command()).unwrap();
    assert_eq!(out.inserted, 2);
    assert_eq!(cat_of(&v, "b-1").as_deref(), Some("Household"));
    v.execute(MoneyCmd::UndoRuleRun { run_id: "run1".into() }.into_command()).unwrap();
    assert_eq!((cat_of(&v, "b-1"), cat_of(&v, "b-2")), before, "undo puts it all back");
    assert!(v.execute(MoneyCmd::UndoRuleRun { run_id: "run1".into() }.into_command()).is_err());

    // New lines: first matching rule, in order.
    let more = vec![txn("2026-11-20", -999, "WALMART.CA", "d"), txn("2026-11-21", -5_000, "WALMART SUPERCENTER", "e")];
    v.execute(MoneyCmd::ImportTransactions { account_id: "visa".into(), rows: more, source_kind: "csv".into(), batch_id: "n".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    assert_eq!(cat_of(&v, "n-0").as_deref(), Some("Coffee"));
    assert_eq!(cat_of(&v, "n-1").as_deref(), Some("Household"));
}

// ---------------------------------------------------------------- goals and "money you have" (IDEA-010, IDEA-001)

#[test]
fn goals_use_real_balances_and_are_set_aside_from_spending_money() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    account(&mut v, "hisa", AccountKind::Savings);
    account(&mut v, "visa", AccountKind::CreditCard);
    category(&mut v, "Groceries");
    let imp = |v: &mut Vault, acct: &str, rows: Vec<NewTxn>, b: &str| { v.execute(MoneyCmd::ImportTransactions { account_id: acct.into(), rows, source_kind: "csv".into(), batch_id: b.into(), statement: None, skipped_locked: 0 }.into_command()).unwrap(); };
    imp(&mut v, "chq", vec![txn("2026-12-01", 300_000, "PAYROLL", "p")], "c");
    imp(&mut v, "hisa", vec![txn("2026-12-01", 250_000, "TRANSFER IN", "h")], "s");
    imp(&mut v, "visa", vec![txn("2026-12-02", -40_000, "AIR CANADA", "v")], "v");

    v.execute(MoneyCmd::SaveGoal { id: "trip".into(), name: "Summer trip".into(), target: cad(1_000_000), by: Some(d("2027-06-01")), account_ids: vec!["hisa".into()] }.into_command()).unwrap();
    assert!(v.execute(MoneyCmd::SaveGoal { id: "car".into(), name: "Car".into(), target: cad(500_000), by: None, account_ids: vec!["hisa".into()] }.into_command()).is_err(), "an account counts toward one goal");

    let today = d("2026-12-05");
    let g = &lt_money::goals::all(&v, today).unwrap()[0];
    assert_eq!((g.saved.minor, g.percent, g.months_left), (250_000, 25, Some(5)));
    assert_eq!(g.per_month.unwrap().minor, 150_000, "7,500 left over 5 months");

    v.execute(MoneyCmd::SetBudget { id: "bg".into(), category_id: "Groceries".into(), month: "2026-12".into(), target: cad(60_000), rollover: false }.into_command()).unwrap();
    let a = lt_money::goals::available(&v, today, Currency::CAD).unwrap();
    // 3,000 in chequing less 400 owed on the card; savings is the trip's.
    assert_eq!((a.have.minor, a.set_aside.minor, a.budgets_left.minor), (260_000, 250_000, 60_000));
    assert_eq!(a.free.minor, 200_000);
}

// ---------------------------------------------------------------- invoices (IDEA-002)

mod invoices {
    use super::*;
    use lt_invoice::{Client, DraftInput, InvoiceCmd, LineInput, Profile};

    fn run(v: &mut Vault, c: InvoiceCmd) -> lt_core::Result<lt_core::Outcome> {
        v.execute(c.into_command())
    }
    fn setup() -> Vault {
        let mut v = vault();
        v.execute(CoreCmd::SetModule { module: "invoice".into(), enabled: true }.into_command()).unwrap();
        for (id, kind) in [("me", "own"), ("cust", "customer")] {
            run(&mut v, InvoiceCmd::SaveProfile { profile: Profile { id: id.into(), name: format!("{id} biz"), kind: kind.into(), address: None, tax_id: Some("123456789RT0001".into()), currency: "CAD".into(), prefix: String::new(), terms_days: 30 } }).unwrap();
        }
        run(&mut v, InvoiceCmd::SaveClient { client: Client { id: "acme".into(), profile_id: "me".into(), name: "Acme Ltd".into(), email: None, address: None } }).unwrap();
        run(&mut v, InvoiceCmd::SaveClient { client: Client { id: "zed".into(), profile_id: "cust".into(), name: "Zed Co".into(), email: None, address: None } }).unwrap();
        v
    }
    fn line(desc: &str, qty: &str, unit: i64) -> LineInput {
        LineInput { description: desc.into(), qty: qty.into(), unit_minor: unit, tax_bp: 1300 }
    }
    fn draft(id: &str, profile: &str, client: &str, kind: &str, lines: Vec<LineInput>) -> DraftInput {
        DraftInput { id: id.into(), profile_id: profile.into(), client_id: client.into(), kind: kind.into(), issued_on: None, due_on: Some(d("2026-12-31")), notes: None, lines, recurrence: None, next_on: None }
    }

    #[test]
    fn own_and_customer_books_stay_apart_and_numbers_have_no_gaps() {
        let mut v = setup();
        assert!(run(&mut v, InvoiceCmd::SaveDraft { draft: draft("x", "me", "zed", "invoice", vec![line("Work", "1", 10_000)]) }).is_err(), "client from the other book");
        for i in 0..3 {
            run(&mut v, InvoiceCmd::SaveDraft { draft: draft(&format!("a{i}"), "me", "acme", "invoice", vec![line("Work", "1", 10_000)]) }).unwrap();
        }
        run(&mut v, InvoiceCmd::SaveDraft { draft: draft("z0", "cust", "zed", "invoice", vec![line("Work", "1", 10_000)]) }).unwrap();
        // A draft that's deleted never takes a number.
        run(&mut v, InvoiceCmd::DeleteDraft { id: "a1".into() }).unwrap();
        let n0 = run(&mut v, InvoiceCmd::Finalize { id: "a0".into(), on: d("2026-12-01"), number: None }).unwrap().message.unwrap();
        let n2 = run(&mut v, InvoiceCmd::Finalize { id: "a2".into(), on: d("2026-12-02"), number: None }).unwrap().message.unwrap();
        let z0 = run(&mut v, InvoiceCmd::Finalize { id: "z0".into(), on: d("2026-12-02"), number: None }).unwrap().message.unwrap();
        assert_eq!((n0.as_str(), n2.as_str(), z0.as_str()), ("INV-0001", "INV-0002", "INV-0001"), "each book counts on its own");
        assert!(run(&mut v, InvoiceCmd::Finalize { id: "a0".into(), on: d("2026-12-03"), number: None }).is_err());
        let me = lt_invoice::docs(&v, Some("me"), d("2026-12-05")).unwrap();
        assert!(me.iter().all(|x| x.profile_id == "me") && me.len() == 2);
    }

    #[test]
    fn final_invoices_are_fixed_and_fixed_with_credit_notes() {
        let mut v = setup();
        run(&mut v, InvoiceCmd::SaveDraft { draft: draft("i", "me", "acme", "invoice", vec![line("Design", "10", 8_500), line("Hosting", "1", 2_000)]) }).unwrap();
        run(&mut v, InvoiceCmd::Finalize { id: "i".into(), on: d("2026-12-01"), number: None }).unwrap();
        // 85,000 + 2,000 = 87,000 net; 13% = 11,310 tax; 98,310 total.
        let p = lt_invoice::paper(&v, "i").unwrap();
        assert_eq!((p["subtotal"].as_i64(), p["tax"].as_i64(), p["total"].as_i64()), (Some(87_000), Some(11_310), Some(98_310)));
        assert!(run(&mut v, InvoiceCmd::SaveDraft { draft: draft("i", "me", "acme", "invoice", vec![line("Design", "1", 1)]) }).is_err(), "final can't change");
        assert!(run(&mut v, InvoiceCmd::DeleteDraft { id: "i".into() }).is_err(), "final can't be deleted");

        // Partial payment, then a credit for the hosting, then the rest.
        run(&mut v, InvoiceCmd::RecordPayment { id: "p1".into(), doc_id: "i".into(), paid_on: d("2026-12-05"), amount: cad(50_000), txn_id: None }).unwrap();
        let st = |v: &Vault| lt_invoice::docs(v, Some("me"), d("2026-12-06")).unwrap().into_iter().find(|x| x.id == "i").unwrap();
        assert_eq!((st(&v).state.as_str(), st(&v).owed.minor), ("part_paid", 48_310));
        run(&mut v, InvoiceCmd::CreditNote { invoice_id: "i".into(), new_id: "cn".into(), lines: Some(vec![line("Hosting not used", "1", 2_000)]) }).unwrap();
        assert_eq!(run(&mut v, InvoiceCmd::Finalize { id: "cn".into(), on: d("2026-12-06"), number: None }).unwrap().message.as_deref(), Some("CN-0001"));
        assert_eq!(st(&v).owed.minor, 48_310 - 2_260);
        assert!(run(&mut v, InvoiceCmd::RecordPayment { id: "p2".into(), doc_id: "i".into(), paid_on: d("2026-12-07"), amount: cad(46_051), txn_id: None }).is_err(), "not more than owed");

        // Link the last payment to a real deposit; that deposit can't pay twice.
        account(&mut v, "chq", AccountKind::Chequing);
        v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: vec![txn("2026-12-08", 46_050, "E-TRANSFER ACME", "dep")], source_kind: "csv".into(), batch_id: "bk".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
        assert_eq!(lt_invoice::payment_candidates(&v, "i").unwrap()[0]["id"], "bk-0");
        run(&mut v, InvoiceCmd::RecordPayment { id: "p2".into(), doc_id: "i".into(), paid_on: d("2026-12-08"), amount: cad(46_050), txn_id: Some("bk-0".into()) }).unwrap();
        assert_eq!(st(&v).state, "paid");
        assert!(lt_invoice::payment_candidates(&v, "i").unwrap().is_empty());
    }

    #[test]
    fn quotes_convert_once_and_templates_make_drafts() {
        let mut v = setup();
        run(&mut v, InvoiceCmd::SaveDraft { draft: draft("q", "me", "acme", "quote", vec![line("Site", "1", 150_000)]) }).unwrap();
        assert_eq!(run(&mut v, InvoiceCmd::Finalize { id: "q".into(), on: d("2026-11-01"), number: None }).unwrap().message.as_deref(), Some("Q-0001"));
        run(&mut v, InvoiceCmd::ConvertQuote { quote_id: "q".into(), new_id: "qi".into() }).unwrap();
        assert!(run(&mut v, InvoiceCmd::ConvertQuote { quote_id: "q".into(), new_id: "qi2".into() }).is_err());
        assert_eq!(lt_invoice::paper(&v, "qi").unwrap()["total"].as_i64(), Some(169_500));

        let mut t = draft("t", "me", "acme", "invoice", vec![line("Retainer", "1", 100_000)]);
        t.recurrence = Some("monthly".into());
        t.next_on = Some(d("2026-10-15"));
        run(&mut v, InvoiceCmd::SaveDraft { draft: t }).unwrap();
        assert!(run(&mut v, InvoiceCmd::Finalize { id: "t".into(), on: d("2026-10-15"), number: None }).is_err(), "templates aren't sent");
        let made = run(&mut v, InvoiceCmd::MakeRecurringDrafts { today: d("2026-12-05") }).unwrap();
        assert_eq!(made.inserted, 2, "Oct 15 and Nov 15; Dec 15 is not due yet");
        assert_eq!(run(&mut v, InvoiceCmd::MakeRecurringDrafts { today: d("2026-12-05") }).unwrap().inserted, 0, "running again makes nothing new");

        // Paper and spreadsheet come out readable.
        run(&mut v, InvoiceCmd::Finalize { id: "qi".into(), on: d("2026-12-01"), number: None }).unwrap();
        let pdf = lt_invoice::pdf::render(&lt_invoice::paper(&v, "qi").unwrap());
        assert!(pdf.starts_with(b"%PDF-1.4") && pdf.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("(INV-0001)") && text.contains("(Acme Ltd)"));
        let xref: usize = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert_eq!(&pdf[xref..xref + 4], b"xref", "xref offset points at the table");
        let dir = std::env::temp_dir().join(format!("lt-inv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let n = lt_invoice::export_csv(&v, "me", &dir.join("x.csv")).unwrap();
        assert_eq!(n, 2, "the final quote and the final invoice");
        std::fs::remove_dir_all(&dir).ok();
    }
}

// ---------------------------------------------------------------- notes and tasks (IDEA-003, 012, 013)

mod desk {
    use super::*;
    use chrono::{TimeZone, Utc};
    use lt_desk::DeskCmd;

    fn dv() -> Vault {
        let mut v = vault();
        v.execute(CoreCmd::SetModule { module: "desk".into(), enabled: true }.into_command()).unwrap();
        v
    }

    fn at(min: i64) -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 5, 9, 0, 0).unwrap() + chrono::Duration::minutes(min)
    }

    #[test]
    fn note_history_folds_quick_saves_and_restores() {
        let mut v = dv();
        let save = |v: &mut Vault, body: &str, m: i64| v.execute(DeskCmd::SaveNote { id: "n".into(), title: "Plan".into(), body: body.into(), folder: String::new(), at: at(m) }.into_command()).unwrap();
        save(&mut v, "a", 0);
        save(&mut v, "ab", 1); // typing: folds into version 1
        save(&mut v, "abc", 30); // later: version 2
        save(&mut v, "abc", 40); // no change: nothing new
        let vs = lt_desk::versions(&v, "n").unwrap();
        assert_eq!(vs.len(), 2);
        assert_eq!((vs[1]["body"].as_str(), vs[0]["body"].as_str()), (Some("ab"), Some("abc")));
        v.execute(DeskCmd::RestoreVersion { note_id: "n".into(), version: 1, at: at(50), title: None, body: None }.into_command()).unwrap();
        assert_eq!(lt_desk::notes(&v, "").unwrap()[0].body, "ab");
        assert_eq!(lt_desk::versions(&v, "n").unwrap().len(), 3, "the replaced text stays in history");
        // Delete hides; restore brings it back.
        v.execute(DeskCmd::DeleteNote { id: "n".into(), at: None }.into_command()).unwrap();
        assert!(lt_desk::notes(&v, "").unwrap().is_empty());
        v.execute(DeskCmd::RestoreNote { id: "n".into(), at: None }.into_command()).unwrap();
        assert_eq!(lt_desk::notes(&v, "pla").unwrap().len(), 1, "search finds it");
    }

    #[test]
    fn one_task_table_feeds_list_board_and_calendar() {
        let mut v = dv();
        for (i, t) in ["Pay rent", "Call bank", "Renew passport"].iter().enumerate() {
            v.execute(DeskCmd::SaveTask { id: format!("t{i}"), title: t.to_string(), notes: None, due_on: Some(d("2026-12-10")), note_id: None, at: at(i as i64) }.into_command()).unwrap();
        }
        assert!(v.execute(DeskCmd::SaveTask { id: "x".into(), title: " ".into(), notes: None, due_on: None, note_id: None, at: at(9) }.into_command()).is_err());
        // Board: move "Renew passport" to the top of Doing, then to Done.
        v.execute(DeskCmd::MoveTask { id: "t2".into(), status: "doing".into(), position: 0, at: at(10) }.into_command()).unwrap();
        v.execute(DeskCmd::MoveTask { id: "t0".into(), status: "todo".into(), position: 5, at: at(11) }.into_command()).unwrap();
        let ts = lt_desk::tasks(&v).unwrap();
        let col = |s: &str| ts.iter().filter(|t| t.status == s).map(|t| (t.title.clone(), t.position)).collect::<Vec<_>>();
        assert_eq!(col("doing"), [("Renew passport".to_string(), 0)]);
        assert_eq!(col("todo"), [("Call bank".to_string(), 0), ("Pay rent".to_string(), 1)], "no gaps after moves");
        v.execute(DeskCmd::MoveTask { id: "t2".into(), status: "done".into(), position: 0, at: at(12) }.into_command()).unwrap();
        assert!(lt_desk::tasks(&v).unwrap().iter().find(|t| t.id == "t2").unwrap().done_at.is_some());
        // Delete and undo.
        v.execute(DeskCmd::DeleteTask { id: "t1".into(), at: None }.into_command()).unwrap();
        assert_eq!(lt_desk::tasks(&v).unwrap().len(), 2);
        v.execute(DeskCmd::RestoreTask { id: "t1".into(), at: None }.into_command()).unwrap();
        assert_eq!(lt_desk::tasks(&v).unwrap().len(), 3);
        // Export: Markdown plus a CSV.
        v.execute(DeskCmd::SaveNote { id: "n".into(), title: "A/B notes".into(), body: "x".into(), folder: String::new(), at: at(0) }.into_command()).unwrap();
        let dir = std::env::temp_dir().join(format!("lt-desk-{}", std::process::id()));
        let (out, n) = lt_desk::export(&v, &dir).unwrap();
        assert_eq!(n, 2);
        assert!(out.join("A_B notes.md").exists() && out.join("tasks.csv").exists());
        let (again, _) = lt_desk::export(&v, &dir).unwrap();
        assert_ne!(out, again, "a second export never writes over the first");
        std::fs::remove_dir_all(&dir).ok();
    }
}

// ---------------------------------------------------------------- review fixes (independent review, 2026-12-05)

/// Send every event `from` made (its own device) to `to`.
fn send(from: &Vault, to: &mut Vault, device: &str) {
    for (_, e) in from.events_since(0).unwrap() {
        if e.device_id == device {
            to.apply_remote(e).unwrap();
        }
    }
}

#[test]
fn a_lock_on_one_device_and_a_new_line_on_another_end_up_the_same_on_both() {
    let mut a = vault();
    account(&mut a, "chq", AccountKind::Chequing);
    a.execute(MoneyCmd::AddTransaction { id: "pay".into(), account_id: "chq".into(), txn: txn("2026-01-05", 100_000, "PAYROLL", "p"), source_kind: "manual".into() }.into_command()).unwrap();
    let mut b = Vault::open_in_memory("dev-b", features()).unwrap();
    send(&a, &mut b, "dev-a");
    // Offline: A adds a Jan 10 line, B reconciles January from its statement.
    a.execute(MoneyCmd::AddTransaction { id: "late".into(), account_id: "chq".into(), txn: txn("2026-01-10", -2_000, "SHOP", "l"), source_kind: "manual".into() }.into_command()).unwrap();
    b.execute(MoneyCmd::ReconcileAndLock { account_id: "chq".into(), through: d("2026-01-31"), balance: cad(100_000) }.into_command()).unwrap();
    send(&a, &mut b, "dev-a");
    send(&b, &mut a, "dev-b");
    for v in [&a, &b] {
        let n: i64 = v.conn().query_row("SELECT COUNT(*) FROM txn WHERE id='late'", [], |r| r.get(0)).unwrap();
        let l: String = v.conn().query_row("SELECT through FROM period_lock WHERE account_id='chq'", [], |r| r.get(0)).unwrap();
        assert_eq!((n, l.as_str()), (1, "2026-01-31"), "same on both devices");
    }
    // Here, the lock still holds for new changes.
    assert!(a.execute(MoneyCmd::VoidTransaction { id: "late".into() }.into_command()).is_err());
}

#[test]
fn invoice_numbers_travel_with_the_event_and_a_clash_is_never_silent() {
    use lt_invoice::{Client, DraftInput, InvoiceCmd, LineInput, Profile};
    let mut a = vault();
    a.execute(CoreCmd::SetModule { module: "invoice".into(), enabled: true }.into_command()).unwrap();
    a.execute(InvoiceCmd::SaveProfile { profile: Profile { id: "me".into(), name: "Me".into(), kind: "own".into(), address: None, tax_id: Some("123456789RT0001".into()), currency: "CAD".into(), prefix: String::new(), terms_days: 30 } }.into_command()).unwrap();
    a.execute(InvoiceCmd::SaveClient { client: Client { id: "c".into(), profile_id: "me".into(), name: "C".into(), email: None, address: None } }.into_command()).unwrap();
    let dr = |id: &str| DraftInput { id: id.into(), profile_id: "me".into(), client_id: "c".into(), kind: "invoice".into(), issued_on: None, due_on: None, notes: None, lines: vec![LineInput { description: "x".into(), qty: "1".into(), unit_minor: 1_000, tax_bp: 0 }], recurrence: None, next_on: None };
    a.execute(InvoiceCmd::SaveDraft { draft: dr("x") }.into_command()).unwrap();
    a.execute(InvoiceCmd::SaveDraft { draft: dr("y") }.into_command()).unwrap();
    let mut b = Vault::open_in_memory("dev-b", features()).unwrap();
    send(&a, &mut b, "dev-a");
    // Only the device that numbers this business's papers can make them final.
    let fin = |v: &mut Vault, id: &str| { let n = lt_invoice::next_number(v, id).unwrap(); v.execute(InvoiceCmd::Finalize { id: id.into(), on: d("2026-12-05"), number: Some(n) }.into_command()) };
    let err = fin(&mut b, "y").unwrap_err().to_string();
    assert!(err.contains("other device"), "{err}");
    fin(&mut a, "x").unwrap();
    send(&a, &mut b, "dev-a");
    // Numbering moves to B; B's next paper continues the same series.
    b.execute(InvoiceCmd::TakeNumbering { profile_id: "me".into() }.into_command()).unwrap();
    fin(&mut b, "y").unwrap();
    send(&b, &mut a, "dev-b");
    for v in [&a, &b] {
        let n = |id: &str| v.conn().query_row("SELECT number FROM inv_doc WHERE id=?1", [id], |r| r.get::<_, Option<String>>(0)).unwrap();
        assert_eq!((n("x").as_deref(), n("y").as_deref()), (Some("INV-0001"), Some("INV-0002")), "same numbers on both devices");
    }
}

#[test]
fn postponing_keeps_the_next_date_and_undo_leaves_later_edits_alone() {
    use lt_household::{HouseholdCmd, Obligation};
    let mut v = vault();
    let due = |v: &Vault, id: &str| v.conn().query_row("SELECT due_on FROM obligation WHERE id=?1", [id], |r| r.get::<_, String>(0)).unwrap();
    for (id, day, rec) in [("m", "2026-01-31", "monthly"), ("w", "2026-01-05", "weekly")] {
        v.execute(HouseholdCmd::AddObligation { obligation: Obligation { id: id.into(), title: id.into(), kind: "bill".into(), due_on: d(day), recurrence: Some(rec.into()), amount: None, linked_asset: None, document_id: None, source_clause: None, category_id: None } }.into_command()).unwrap();
    }
    v.execute(HouseholdCmd::PostponeObligation { id: "m".into(), to: d("2026-02-02") }.into_command()).unwrap();
    v.execute(HouseholdCmd::CompleteObligation { id: "m".into(), due: None }.into_command()).unwrap();
    assert_eq!(due(&v, "m"), "2026-02-28", "February's bill isn't lost");
    v.execute(HouseholdCmd::PostponeObligation { id: "w".into(), to: d("2026-01-07") }.into_command()).unwrap();
    v.execute(HouseholdCmd::SkipObligation { id: "w".into(), due: None }.into_command()).unwrap();
    assert_eq!(due(&v, "w"), "2026-01-12", "back to Mondays");

    // Undo of a rule run skips a line changed by hand afterwards.
    account(&mut v, "visa", AccountKind::CreditCard);
    category(&mut v, "Pets");
    category(&mut v, "Gifts");
    v.execute(MoneyCmd::ImportTransactions { account_id: "visa".into(), rows: vec![txn("2026-11-01", -1_000, "PETSMART 1", "a"), txn("2026-11-02", -2_000, "PETSMART 2", "b")], source_kind: "csv".into(), batch_id: "r".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    v.execute(MoneyCmd::SaveRule { rule: rule("pr", "PETSMART", "Pets") }.into_command()).unwrap();
    v.execute(MoneyCmd::ApplyRule { id: "pr".into(), run_id: "run".into(), only_unset: false, lines: None, set: None }.into_command()).unwrap();
    v.execute(MoneyCmd::CategorizeTransaction { id: "r-1".into(), category_id: Some("Gifts".into()) }.into_command()).unwrap();
    let out = v.execute(MoneyCmd::UndoRuleRun { run_id: "run".into() }.into_command()).unwrap();
    assert_eq!(out.inserted, 1);
    let cat = |id: &str| v.conn().query_row("SELECT category_id FROM txn WHERE id=?1", [id], |r| r.get::<_, Option<String>>(0)).unwrap();
    assert_eq!(cat("r-1").as_deref(), Some("Gifts"), "your later choice stays");
    assert_ne!(cat("r-0").as_deref(), Some("Pets"));
}

#[test]
fn split_lines_reach_the_other_reports() {
    let mut v = vault();
    account(&mut v, "visa", AccountKind::CreditCard);
    category(&mut v, "Household");
    v.execute(MoneyCmd::ImportTransactions { account_id: "visa".into(), rows: vec![txn("2026-11-03", -10_000, "SHOPPERS DRUG MART", "s")], source_kind: "csv".into(), batch_id: "b".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let med: String = v.conn().query_row("SELECT id FROM category WHERE name='Medical'", [], |r| r.get(0)).unwrap_or_else(|_| { category(&mut v, "Medical"); "Medical".into() });
    v.execute(MoneyCmd::SplitTransaction { id: "b-0".into(), parts: vec![part(&med, -8_000), part("Household", -2_000)] }.into_command()).unwrap();
    // Health check: a split line with every part sorted isn't "uncategorized".
    let unc: i64 = v.conn().query_row("SELECT COUNT(DISTINCT id) FROM txn_line WHERE category_id IS NULL AND status!='void'", [], |r| r.get(0)).unwrap();
    assert_eq!(unc, 0);
    // One shop visit, not two.
    let m = lt_money::spending::merchants(&v, d("2026-11-01"), d("2026-11-30"), Currency::CAD, 10).unwrap();
    assert_eq!(m.len(), 1);
    assert_eq!(serde_json::to_value(&m[0]).unwrap()["count"], 1);
}

// ---------------------------------------------------------------- second review round (2026-12-05)

#[test]
fn decisions_made_on_one_device_land_the_same_on_the_other() {
    let mut a = vault();
    account(&mut a, "chq", AccountKind::Chequing);
    category(&mut a, "Pets");
    let mut b = Vault::open_in_memory("dev-b", features()).unwrap();
    send(&a, &mut b, "dev-a");
    // B has a rule A doesn't: A's import must still be filed A's way on B.
    b.execute(MoneyCmd::SaveRule { rule: rule("rb", "PETSMART", "Pets") }.into_command()).unwrap();
    a.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: vec![txn("2026-11-01", -1_000, "PETSMART", "p")], source_kind: "csv".into(), batch_id: "i".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    send(&a, &mut b, "dev-a");
    let cat = |v: &Vault| v.conn().query_row("SELECT category_id FROM txn WHERE id='i-0'", [], |r| r.get::<_, Option<String>>(0)).unwrap();
    assert_eq!(cat(&a), cat(&b));
    // Rows A left out of a locked period are left out on B too.
    a.execute(MoneyCmd::ReconcileAndLock { account_id: "chq".into(), through: d("2026-11-30"), balance: cad(-1_000) }.into_command()).unwrap();
    let out = a.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: vec![txn("2026-11-15", -500, "OLD", "o")], source_kind: "csv".into(), batch_id: "j".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    assert!(out.message.unwrap().contains("locked"));
    send(&a, &mut b, "dev-a");
    let n: i64 = b.conn().query_row("SELECT COUNT(*) FROM txn WHERE counterparty='OLD'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

#[test]
fn a_bill_marked_on_two_devices_moves_on_once() {
    use lt_household::{HouseholdCmd, Obligation};
    let mut a = vault();
    a.execute(HouseholdCmd::AddObligation { obligation: Obligation { id: "r".into(), title: "Rent".into(), kind: "bill".into(), due_on: d("2026-12-01"), recurrence: Some("monthly".into()), amount: None, linked_asset: None, document_id: None, source_clause: None, category_id: None } }.into_command()).unwrap();
    let mut b = Vault::open_in_memory("dev-b", features()).unwrap();
    send(&a, &mut b, "dev-a");
    a.execute(HouseholdCmd::CompleteObligation { id: "r".into(), due: None }.into_command()).unwrap();
    b.execute(HouseholdCmd::CompleteObligation { id: "r".into(), due: None }.into_command()).unwrap();
    send(&a, &mut b, "dev-a");
    send(&b, &mut a, "dev-b");
    for v in [&a, &b] {
        let due: String = v.conn().query_row("SELECT due_on FROM obligation WHERE id='r'", [], |r| r.get(0)).unwrap();
        assert_eq!(due, "2027-01-01", "not February");
    }
}

#[test]
fn newest_note_wins_everywhere_and_a_late_save_never_undeletes() {
    use chrono::{TimeZone, Utc};
    use lt_desk::DeskCmd;
    let at = |m: i64| Utc.with_ymd_and_hms(2026, 12, 5, 9, 0, 0).unwrap() + chrono::Duration::minutes(m);
    let mut a = vault();
    a.execute(CoreCmd::SetModule { module: "desk".into(), enabled: true }.into_command()).unwrap();
    a.execute(DeskCmd::SaveNote { id: "n".into(), title: "T".into(), body: "v1".into(), folder: String::new(), at: at(0) }.into_command()).unwrap();
    let mut b = Vault::open_in_memory("dev-b", features()).unwrap();
    send(&a, &mut b, "dev-a");
    a.execute(DeskCmd::SaveNote { id: "n".into(), title: "T".into(), body: "from A at 10".into(), folder: String::new(), at: at(10) }.into_command()).unwrap();
    b.execute(DeskCmd::SaveNote { id: "n".into(), title: "T".into(), body: "from B at 20".into(), folder: String::new(), at: at(20) }.into_command()).unwrap();
    send(&a, &mut b, "dev-a");
    send(&b, &mut a, "dev-b");
    for v in [&a, &b] {
        assert_eq!(lt_desk::notes(v, "").unwrap()[0].body, "from B at 20");
    }
    // Deleted at 30 on A; B's save from 25 arrives later and must not bring it back.
    a.execute(DeskCmd::DeleteNote { id: "n".into(), at: Some(at(30)) }.into_command()).unwrap();
    b.execute(DeskCmd::SaveNote { id: "n".into(), title: "T".into(), body: "late".into(), folder: String::new(), at: at(25) }.into_command()).unwrap();
    send(&b, &mut a, "dev-b");
    assert!(lt_desk::notes(&a, "").unwrap().is_empty());
}

#[test]
fn hst_needs_a_registration_number_and_credits_after_payment_show_a_refund() {
    use lt_invoice::{Client, DraftInput, InvoiceCmd, LineInput, Profile};
    let mut v = vault();
    v.execute(CoreCmd::SetModule { module: "invoice".into(), enabled: true }.into_command()).unwrap();
    let prof = |tax: Option<&str>| Profile { id: "me".into(), name: "Me".into(), kind: "own".into(), address: None, tax_id: tax.map(Into::into), currency: "CAD".into(), prefix: String::new(), terms_days: 15 };
    v.execute(InvoiceCmd::SaveProfile { profile: prof(None) }.into_command()).unwrap();
    v.execute(InvoiceCmd::SaveClient { client: Client { id: "c".into(), profile_id: "me".into(), name: "C".into(), email: None, address: None } }.into_command()).unwrap();
    let dr = DraftInput { id: "i".into(), profile_id: "me".into(), client_id: "c".into(), kind: "invoice".into(), issued_on: Some(d("2026-12-01")), due_on: None, notes: None, lines: vec![LineInput { description: "Work".into(), qty: "1".into(), unit_minor: 100_000, tax_bp: 1300 }], recurrence: None, next_on: None };
    v.execute(InvoiceCmd::SaveDraft { draft: dr }.into_command()).unwrap();
    let fin = |v: &mut Vault| v.execute(InvoiceCmd::Finalize { id: "i".into(), on: d("2026-12-01"), number: None }.into_command());
    assert!(fin(&mut v).unwrap_err().to_string().contains("registration"));
    v.execute(InvoiceCmd::SaveProfile { profile: prof(Some("123456789RT0001")) }.into_command()).unwrap();
    fin(&mut v).unwrap();
    let p = lt_invoice::paper(&v, "i").unwrap();
    assert_eq!(p["due_on"], "2026-12-16", "issue date + 15-day terms");

    // Paid by a real deposit: the HST share is filed apart from income.
    account(&mut v, "chq", AccountKind::Chequing);
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: vec![txn("2026-12-10", 113_000, "E-TRANSFER C", "dep")], source_kind: "csv".into(), batch_id: "k".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    v.execute(InvoiceCmd::RecordPayment { id: "p".into(), doc_id: "i".into(), paid_on: d("2026-12-10"), amount: cad(113_000), txn_id: Some("k-0".into()) }.into_command()).unwrap();
    let cf = lt_money::cash_flow(&v, d("2026-12-01"), d("2026-12-31"), Currency::CAD).unwrap();
    assert_eq!(cf.income.minor, 100_000, "the $130 HST isn't income");
    let tax = lt_invoice::tax_collected(&v, "me", d("2026-10-01"), d("2026-12-31")).unwrap();
    assert_eq!(tax["tax"], 13_000);

    // A credit note after full payment: you owe the client.
    v.execute(InvoiceCmd::CreditNote { invoice_id: "i".into(), new_id: "cn".into(), lines: Some(vec![LineInput { description: "Discount".into(), qty: "1".into(), unit_minor: 50_000, tax_bp: 1300 }]) }.into_command()).unwrap();
    v.execute(InvoiceCmd::Finalize { id: "cn".into(), on: d("2026-12-11"), number: None }.into_command()).unwrap();
    let st = lt_invoice::docs(&v, Some("me"), d("2026-12-12")).unwrap().into_iter().find(|x| x.id == "i").unwrap();
    assert_eq!((st.state.as_str(), st.owed.minor), ("refund_due", -56_500));
    v.execute(InvoiceCmd::RecordRefund { id: "rf".into(), doc_id: "i".into(), paid_on: d("2026-12-12"), amount: cad(56_500), txn_id: None }.into_command()).unwrap();
    let st = lt_invoice::docs(&v, Some("me"), d("2026-12-12")).unwrap().into_iter().find(|x| x.id == "i").unwrap();
    assert_eq!((st.state.as_str(), st.owed.minor), ("paid", 0), "settled once the refund is made");
}

#[test]
fn canadian_mortgage_compounds_twice_a_year() {
    // $500,000 at 5.49% over 25 years: the bank's payment is $3,049.05 and pays it off in 300 months.
    let a = lt_money::amortize_compounded(cad(50_000_000), Decimal::from_str("0.0549").unwrap(), 12, 2, cad(304_905), cad(0)).unwrap();
    assert_eq!(a.payments, 300);
    assert!((a.total_interest.minor - 41_471_400).abs() < 100_000, "{}", a.total_interest.minor);
}

#[test]
fn opening_balance_ignores_older_history_and_budgets_roll_over_fully() {
    let mut v = vault();
    v.execute(CoreCmd::CreateAccount { account: Account { id: "chq".into(), name: "chq".into(), institution: None, kind: AccountKind::Chequing, currency: Currency::CAD, opening: cad(300_000), opening_date: d("2026-12-01") } }.into_command()).unwrap();
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: vec![txn("2026-10-01", 1_500_000, "PAY", "a"), txn("2026-10-20", -1_420_000, "RENT", "b"), txn("2026-12-02", -10_000, "SHOP", "c")], source_kind: "csv".into(), batch_id: "o".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    let b = lt_money::account_balances(&v, d("2026-12-05")).unwrap();
    assert_eq!(b[0].balance.minor, 290_000, "3,000 at the start of Dec 1, less the $100 after it");

    // Groceries $500 a month with rollover: Oct spent 300, Nov 500 → Dec gets 200 carried in.
    category(&mut v, "Food");
    for m in ["2026-10", "2026-11", "2026-12"] {
        v.execute(MoneyCmd::SetBudget { id: format!("b{m}"), category_id: "Food".into(), month: m.into(), target: cad(50_000), rollover: true }.into_command()).unwrap();
    }
    let mut add = |day: &str, minor: i64, r: &str| {
        v.execute(MoneyCmd::AddTransaction { id: r.into(), account_id: "chq".into(), txn: txn(day, minor, "GROCER", r), source_kind: "manual".into() }.into_command()).unwrap();
        v.execute(MoneyCmd::CategorizeTransaction { id: r.into(), category_id: Some("Food".into()) }.into_command()).unwrap();
    };
    add("2026-10-10", -30_000, "g1");
    add("2026-11-10", -50_000, "g2");
    let dec = lt_money::budget_status(&v, "2026-12").unwrap();
    assert_eq!(dec[0].carried_in.minor, 20_000);
}
