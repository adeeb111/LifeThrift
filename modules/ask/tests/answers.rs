//! Ask's answers from a vault of made-up records.

use std::sync::Arc;

use chrono::NaiveDate;
use lt_ask::{answer, Question};
use lt_core::{Account, AccountKind, CoreCmd, Currency, Feature, Money, Vault};
use lt_money::{MoneyCmd, NewTxn};

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn cad(minor: i64) -> Money {
    Money::from_minor(minor, Currency::CAD)
}

fn vault() -> Vault {
    let f: Vec<Arc<dyn Feature>> = vec![Arc::new(lt_money::MoneyFeature), Arc::new(lt_capture::CaptureFeature), Arc::new(lt_household::HouseholdFeature), Arc::new(lt_ask::AskFeature)];
    let mut v = Vault::open_in_memory("dev-a", f).unwrap();
    v.execute(CoreCmd::CreateAccount { account: Account { id: "chq".into(), name: "Chequing".into(), institution: None, kind: AccountKind::Chequing, currency: Currency::CAD, opening: cad(0), opening_date: d("2026-01-01") } }.into_command()).unwrap();
    v.execute(CoreCmd::CreateCategory { id: "cat_cafe".into(), name: "Cafes".into(), parent_id: None, kind: "expense".into() }.into_command()).unwrap();
    for (id, day, minor, who) in [("t1", "2026-11-03", -450, "BEAN THERE CAFE"), ("t2", "2026-11-10", -1275, "BEAN THERE CAFE"), ("t3", "2026-11-12", -8000, "SAMPLE POWER CO")] {
        let txn = NewTxn { posted_on: d(day), amount: cad(minor), counterparty: Some(who.into()), memo: None, source_ref: Some(id.into()), decided: None };
        v.execute(MoneyCmd::AddTransaction { id: id.into(), account_id: "chq".into(), txn, source_kind: "manual".into() }.into_command()).unwrap();
    }
    for id in ["t1", "t2"] {
        v.execute(MoneyCmd::CategorizeTransaction { id: id.into(), category_id: Some("cat_cafe".into()) }.into_command()).unwrap();
    }
    v
}

fn ask(v: &Vault, q: Question) -> Option<lt_ask::Said> {
    answer(v, d("2026-11-30"), Currency::CAD, &[], &q).unwrap()
}

#[test]
fn spending_on_a_category_is_the_exact_sum() {
    let v = vault();
    let q = Question { kind: "spend".into(), from: Some(d("2026-11-01")), to: Some(d("2026-12-01")), when: Some("last month".into()), about: Some("cafe".into()), ..Default::default() };
    let s = ask(&v, q).unwrap();
    assert_eq!(s.answer, "$17.25 on Cafes last month.");
    assert!(s.why.len() <= 3);
}

#[test]
fn an_unknown_name_is_said_not_guessed() {
    let v = vault();
    let q = Question { kind: "spend".into(), about: Some("yachts".into()), ..Default::default() };
    let s = ask(&v, q).unwrap();
    assert!(s.answer.starts_with("No category or shop called"), "{}", s.answer);
}

#[test]
fn afford_counts_only_what_is_free() {
    let v = vault();
    // The account holds -$97.25 (opened at $0, three payments out).
    let q = Question { kind: "afford".into(), amount_minor: Some(5000), amount_currency: Some("$".into()), ..Default::default() };
    let s = ask(&v, q).unwrap();
    assert_eq!(s.answer, "Not from free money: $147.25 short.");
    // No amount: nothing to check against, so no answer.
    assert!(ask(&v, Question { kind: "afford".into(), ..Default::default() }).is_none());
}

#[test]
fn other_kinds_answer_or_step_aside() {
    let v = vault();
    assert_eq!(ask(&v, Question { kind: "goal".into(), ..Default::default() }).unwrap().answer, "No goals yet.");
    assert_eq!(ask(&v, Question { kind: "refund".into(), ..Default::default() }).unwrap().answer, "No refunds in the last 90 days.");
    assert!(ask(&v, Question { kind: "weather".into(), ..Default::default() }).is_none());
}

fn add(v: &mut Vault, id: &str, day: &str, minor: i64, who: &str) {
    let txn = NewTxn { posted_on: d(day), amount: cad(minor), counterparty: Some(who.into()), memo: None, source_ref: Some(id.into()), decided: None };
    v.execute(MoneyCmd::AddTransaction { id: id.into(), account_id: "chq".into(), txn, source_kind: "manual".into() }.into_command()).unwrap();
}

/// The same vault, and what a test adds to it.
fn vault_with(rows: &[(&str, &str, i64, &str)]) -> Vault {
    let mut v = vault();
    for (id, day, minor, who) in rows {
        add(&mut v, id, day, *minor, who);
    }
    v
}

#[test]
fn a_kind_of_shop_counts_its_shops() {
    let v = vault_with(&[("c1", "2026-11-15", -300, "TIM HORTONS #4410"), ("c2", "2026-11-16", -6500, "SHELL C12345")]);
    let q = Question { kind: "spend".into(), from: Some(d("2026-11-01")), to: Some(d("2026-12-01")), when: Some("last month".into()), about: Some("coffee".into()), ..Default::default() };
    // BEAN THERE CAFE (two payments) and Tim Hortons; not Shell.
    assert_eq!(ask(&v, q.clone()).unwrap().answer, "$20.25 on coffee last month.");
    assert_eq!(ask(&v, Question { about: Some("gas".into()), ..q }).unwrap().answer, "$65.00 on gas last month.");
}

#[test]
fn an_empty_category_gives_way_to_a_shop_of_that_name() {
    let mut v = vault_with(&[("r1", "2026-11-01", -185000, "RENT PAYMENT SAMPLE PROPERTY MGMT")]);
    v.execute(CoreCmd::CreateCategory { id: "cat_rent".into(), name: "Rent".into(), parent_id: None, kind: "expense".into() }.into_command()).unwrap();
    let q = Question { kind: "spend".into(), from: Some(d("2026-11-01")), to: Some(d("2026-12-01")), when: Some("last month".into()), about: Some("rent".into()), ..Default::default() };
    let s = ask(&v, q).unwrap();
    assert!(s.answer.starts_with("$1,850.00 at "), "{}", s.answer);
    assert_eq!(s.check.as_deref(), Some("None of it is sorted into Rent."));
}

#[test]
fn money_back_from_a_shop_counts_as_a_refund_even_unlinked() {
    let v = vault_with(&[("a1", "2026-11-09", -4599, "AMAZON.CA"), ("a2", "2026-11-18", 4599, "AMAZON.CA"), ("p1", "2026-11-20", 312500, "PAYROLL DEPOSIT EXAMPLE CORP")]);
    let s = ask(&v, Question { kind: "refund".into(), ..Default::default() }).unwrap();
    assert_eq!(s.answer, "$45.99 back in 1 refund in the last 90 days.");
    assert_eq!(s.check.as_deref(), Some("1 isn't linked to a purchase: money in from a shop you paid."));
    let s = ask(&v, Question { kind: "refund".into(), about: Some("amazon".into()), ..Default::default() }).unwrap();
    assert!(s.answer.starts_with("$45.99 back"), "{}", s.answer);
}

#[test]
fn afford_with_nothing_recorded_says_so() {
    let f: Vec<Arc<dyn Feature>> = vec![Arc::new(lt_money::MoneyFeature), Arc::new(lt_capture::CaptureFeature), Arc::new(lt_household::HouseholdFeature), Arc::new(lt_ask::AskFeature)];
    let v = Vault::open_in_memory("dev-b", f).unwrap();
    let s = ask(&v, Question { kind: "afford".into(), amount_minor: Some(40000), amount_currency: Some("$".into()), ..Default::default() }).unwrap();
    assert_eq!(s.answer, "No account balances yet.");
}

#[test]
fn afford_in_another_currency_converts_at_the_saved_rate() {
    let v = vault_with(&[("pay", "2026-11-20", 500000, "PAYROLL DEPOSIT EXAMPLE CORP")]);
    let rate: lt_core::FxRate = serde_json::from_str(r#"{"from":"INR","to":"CAD","rate":"0.0163","as_of":"2026-11-01","source":"made up"}"#).unwrap();
    let q = Question { kind: "afford".into(), amount_minor: Some(500000), amount_currency: Some("INR".into()), ..Default::default() };
    let s = answer(&v, d("2026-11-30"), Currency::CAD, &[rate], &q).unwrap().unwrap();
    assert!(s.answer.starts_with("Yes. $81.50 leaves "), "{}", s.answer);
    assert_eq!(s.why[0], "₹5,000.00 is $81.50 at the Nov 1 rate");
    // No rate saved: said, not guessed.
    let s = ask(&v, q).unwrap();
    assert_eq!(s.answer, "No INR to CAD rate saved yet.");
}

#[test]
fn due_this_month_runs_to_the_month_end() {
    let v = vault();
    let q = Question { kind: "due".into(), from: Some(d("2026-11-01")), to: Some(d("2026-11-13")), when: Some("this month".into()), ..Default::default() };
    let s = answer(&v, d("2026-11-12"), Currency::CAD, &[], &q).unwrap().unwrap();
    assert_eq!(s.answer, "Nothing due by Nov 30.");
}
#[test]
fn afford_counts_repeat_charges_still_to_come_as_overview_does() {
    let v = vault_with(&[
        ("pay", "2026-11-01", 900000, "PAYROLL DEPOSIT EXAMPLE CORP"),
        ("r1", "2026-08-21", -185000, "RENT PAYMENT SAMPLE PROPERTY MGMT"),
        ("r2", "2026-09-20", -185000, "RENT PAYMENT SAMPLE PROPERTY MGMT"),
        ("r3", "2026-10-20", -185000, "RENT PAYMENT SAMPLE PROPERTY MGMT"),
    ]);
    let q = Question { kind: "afford".into(), amount_minor: Some(10000), amount_currency: Some("$".into()), ..Default::default() };
    // Rent comes every 30 days: next on Nov 19, not paid yet on the 20th, so it is still to come this month.
    let s = answer(&v, d("2026-11-20"), Currency::CAD, &[], &q).unwrap().unwrap();
    assert_eq!(s.why[2], "$1,850.00 in bills and repeat charges by Nov 30");
}