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
    NewTxn { posted_on: d(day), amount: cad(minor), counterparty: Some(who.into()), memo: None, source_ref: Some(r.into()) }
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
    let a = v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: rows.clone(), source_kind: "csv".into(), batch_id: "b1".into(), statement: None }.into_command()).unwrap();
    let b = v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows, source_kind: "csv".into(), batch_id: "b2".into(), statement: None }.into_command()).unwrap();
    assert_eq!((a.inserted, b.inserted, b.skipped_duplicates), (2, 0, 2));
}

#[test]
fn receipt_card_and_card_payment_are_one_expense() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    account(&mut v, "visa", AccountKind::CreditCard);
    // Card charge for groceries, then paying the card from chequing.
    v.execute(MoneyCmd::ImportTransactions { account_id: "visa".into(), rows: vec![txn("2026-11-03", -5843, "COSTCO #123", "v1"), txn("2026-11-20", 5843, "PAYMENT THANK YOU", "v2")], source_kind: "csv".into(), batch_id: "bv".into(), statement: None }.into_command()).unwrap();
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: vec![txn("2026-11-20", -5843, "VISA PAYMENT", "c1")], source_kind: "csv".into(), batch_id: "bc".into(), statement: None }.into_command()).unwrap();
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
fn the_same_csv_saved_twice_or_with_new_rows_on_top_adds_only_new_rows() {
    let mut v = vault();
    account(&mut v, "chq", AccountKind::Chequing);
    let m = lt_parsers::bank_csv::detect(b"Date,Description,Amount\n2026-11-03,COSTCO,-58.43\n").unwrap();
    let import = |v: &mut Vault, csv: &str, name: &str, batch: &str| {
        let p = lt_parsers::bank_csv::parse(csv.as_bytes(), &m, Currency::CAD, name).unwrap();
        v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: p.rows, source_kind: "csv".into(), batch_id: batch.into(), statement: None }.into_command()).unwrap().inserted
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
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: rows.clone(), source_kind: "csv".into(), batch_id: "b1".into(), statement: None }.into_command()).unwrap();
    let id: String = v.conn().query_row("SELECT id FROM txn", [], |r| r.get(0)).unwrap();
    v.execute(MoneyCmd::VoidTransaction { id }.into_command()).unwrap();
    let b = v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows, source_kind: "csv".into(), batch_id: "b2".into(), statement: None }.into_command()).unwrap();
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
    v.execute(MoneyCmd::ImportTransactions { account_id: "tfsa".into(), rows: vec![txn("2026-06-30", 1_200_00, "INTEREST", "i1")], source_kind: "csv".into(), batch_id: "b".into(), statement: None }.into_command()).unwrap();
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
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: vec![txn("2026-06-30", 10_00, "INTEREST", "i2")], source_kind: "csv".into(), batch_id: "b2".into(), statement: None }.into_command()).unwrap();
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
    v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows, source_kind: "csv".into(), batch_id: "b".into(), statement: None }.into_command()).unwrap();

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
