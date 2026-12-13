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
