//! Apply what the email reader found (see lt_parsers::notice) to the vault.
use chrono::NaiveDate;
use lt_core::{Currency, Money, Vault};
use serde_json::{json, Value};

/// One short line for a found email, for the "Add?" prompt. Null for skipped ones.
pub fn describe(x: &Value) -> Value {
    let fmt = |m: i64| format!("{}${}.{:02}", if m < 0 { "−" } else { "" }, (m / 100).abs(), (m % 100).abs());
    let amt = |k: &str| x[k]["minor"].as_i64().map(fmt).unwrap_or_default();
    match x["kind"].as_str().unwrap_or("") {
        "e_transfer" => json!(format!("e-Transfer {} {} {}", amt("amount"), if x["direction"] == "sent" { "to" } else { "from" }, x["counterparty"].as_str().unwrap_or(""))),
        "card_payment" => json!(format!("Card payment {}", amt("amount"))),
        "trade" => json!(format!("{} {} {}", x["side"].as_str().unwrap_or(""), x["shares"].as_str().unwrap_or(""), x["symbol"].as_str().unwrap_or(""))),
        "dividend" => json!(format!("Dividend {} {}", x["symbol"].as_str().unwrap_or(""), amt("amount"))),
        "tax_filed" => json!(format!("{} tax return filed", x["tax_year"])),
        "receipt" => json!(format!("Receipt {} {}", x["draft"]["merchant"].as_str().unwrap_or(""), x["draft"]["total"]["minor"].as_i64().map(fmt).unwrap_or_default())),
        _ => Value::Null,
    }
}

pub fn apply(v: &mut Vault, items: &[Value], base: Currency) -> Value {
    let mut n = std::collections::BTreeMap::<&str, i64>::new();
    let mut needs: Vec<String> = vec![];
    let m = |x: &Value| serde_json::from_value::<Money>(x.clone()).ok();
    let day = |x: &Value| NaiveDate::parse_from_str(x.as_str().unwrap_or(""), "%Y-%m-%d").ok();
    // One bank line: the amount (signed), within 4 days, not yet named / linked.
    let find = |v: &Vault, minor: i64, on: NaiveDate, kinds: &[&str], extra: &str| -> Option<String> {
        let kinds = kinds.iter().map(|k| format!("'{k}'")).collect::<Vec<_>>().join(",");
        v.conn().query_row(
            &format!("SELECT t.id FROM txn t JOIN account a ON a.id=t.account_id
              WHERE t.amount_minor=?1 AND t.status!='void' AND a.kind IN ({kinds}) {extra}
                AND ABS(julianday(t.posted_on)-julianday(?2))<=4
              ORDER BY ABS(julianday(t.posted_on)-julianday(?2)) LIMIT 1"),
            rusqlite::params![minor, on.to_string()], |r| r.get(0)).ok()
    };
    for it in items {
        let x = &it["notice"];
        match x["kind"].as_str().unwrap_or("") {
            "e_transfer" => {
                let (Some(a), Some(on)) = (m(&x["amount"]), day(&x["date"])) else { continue };
                let signed = if x["direction"] == "sent" { -a.minor } else { a.minor };
                let who = x["counterparty"].as_str().unwrap_or("").trim();
                // One key per email, so importing it again never names a second bank line.
                let key = match x["reference"].as_str().filter(|r| !r.is_empty()) {
                    Some(r) => format!("interac:{r}"),
                    None => format!("interac:{on}|{signed}|{}", who.to_lowercase()),
                };
                let had: bool = v.conn().query_row("SELECT COUNT(*)>0 FROM txn_party WHERE source=?1", [&key], |r| r.get(0)).unwrap_or(false);
                if had { *n.entry("already").or_default() += 1; continue; }
                match find(v, signed, on, &["chequing", "savings"], "AND NOT EXISTS (SELECT 1 FROM txn_party p WHERE p.txn_id=t.id)") {
                    Some(id) if !who.is_empty() => {
                        if v.execute(lt_money::MoneyCmd::SetParty { txn_id: id, name: who.to_string(), source: key }.into_command()).is_ok() { *n.entry("named").or_default() += 1; }
                    }
                    _ => *n.entry("unmatched").or_default() += 1,
                }
            }
            "card_payment" => {
                let (Some(a), Some(on)) = (m(&x["amount"]), day(&x["date"])) else { continue };
                let free = "AND t.transfer_group IS NULL";
                match (find(v, -a.minor, on, &["chequing", "savings"], free), find(v, a.minor, on, &["credit_card", "line_of_credit"], free)) {
                    (Some(from), Some(to)) => {
                        if v.execute(lt_money::MoneyCmd::LinkTransfer { from_txn: from, to_txn: to }.into_command()).is_ok() { *n.entry("linked").or_default() += 1; }
                    }
                    _ => *n.entry("unmatched").or_default() += 1,
                }
            }
            k @ ("trade" | "dividend") => {
                let Some(on) = day(&x["date"]) else { continue };
                let plan = x["account"].as_str().unwrap_or("").to_lowercase();
                let kind = if ["tfsa", "rrsp", "fhsa"].contains(&plan.as_str()) { plan.clone() } else { "investment".into() };
                let acct: Option<String> = v.conn().query_row("SELECT id FROM account WHERE kind=?1 ORDER BY (LOWER(COALESCE(institution,'')||name) LIKE '%wealthsimple%') DESC, created_at LIMIT 1", [&kind], |r| r.get(0)).ok();
                let Some(acct) = acct else {
                    let msg = format!("Add a {} account to bring in trades", kind.to_uppercase());
                    if !needs.contains(&msg) { needs.push(msg); }
                    continue;
                };
                let symbol = x["symbol"].as_str().unwrap_or("").to_uppercase();
                let sec: Option<String> = v.conn().query_row("SELECT id FROM security WHERE UPPER(symbol)=?1 LIMIT 1", [&symbol], |r| r.get(0)).ok();
                let sec = match sec {
                    Some(id) => id,
                    None => {
                        let id = lt_core::new_id();
                        if v.execute(lt_invest::InvestCmd::AddSecurity { id: id.clone(), symbol: symbol.clone(), exchange: String::new(), name: None, currency: base }.into_command()).is_err() { continue; }
                        id
                    }
                };
                let (action, qty, price) = if k == "trade" {
                    let side = if x["side"] == "sell" { lt_invest::TradeAction::Sell } else { lt_invest::TradeAction::Buy };
                    (side, x["shares"].as_str().unwrap_or("0").to_string(), m(&x["average_price"]))
                } else {
                    (lt_invest::TradeAction::Dividend, "1".to_string(), m(&x["amount"]))
                };
                let Some(price) = price else { continue };
                let id = format!("em-{k}-{on}-{symbol}-{}-{qty}-{}", plan, price.minor);
                // Same fill already there (this email, or the broker's own export): skip.
                let action_s = match action { lt_invest::TradeAction::Sell => "sell", lt_invest::TradeAction::Buy => "buy", _ => "dividend" };
                let had: bool = v.conn().query_row(
                    "SELECT COUNT(*)>0 FROM trade WHERE id=?1 OR (account_id=?2 AND security_id=?3 AND traded_on=?4 AND action=?5 AND CAST(quantity AS REAL)=CAST(?6 AS REAL) AND price_minor=?7)",
                    rusqlite::params![id, acct, sec, on.to_string(), action_s, qty, price.minor], |r| r.get(0)).unwrap_or(false);
                if had { *n.entry("already").or_default() += 1; continue; }
                let trade = lt_invest::Trade { id, account_id: acct, security_id: sec, traded_on: on, action, quantity: qty, price, fees: Money::zero(price.currency), fx_rate: None };
                if v.execute(lt_invest::InvestCmd::RecordTrade { trade }.into_command()).is_ok() { *n.entry(if k == "trade" { "trades" } else { "dividends" }).or_default() += 1; }
            }
            "tax_filed" => {
                let year = x["tax_year"].as_i64().unwrap_or(0);
                let val = format!("{}|{}", x["date"].as_str().unwrap_or(""), x["confirmation"].as_str().unwrap_or(""));
                if year > 2000 && v.execute(lt_tax::TaxCmd::SetSetting { key: format!("filed:{year}"), value: val }.into_command()).is_ok() { *n.entry("tax_years").or_default() += 1; }
            }
            "receipt" => {
                let Ok(r) = serde_json::from_value::<lt_capture::Receipt>(x["draft"]["receipt"].clone()) else { *n.entry("review").or_default() += 1; continue };
                let dup: bool = v.conn().query_row("SELECT COUNT(*)>0 FROM receipt WHERE merchant=?1 AND purchased_on=?2 AND total_minor=?3", rusqlite::params![r.merchant, r.purchased_on.to_string(), r.total.minor], |q| q.get(0)).unwrap_or(false);
                if dup { *n.entry("already").or_default() += 1; continue; }
                if v.execute(lt_capture::CaptureCmd::SaveReceipt { receipt: r }.into_command()).is_ok() { *n.entry("receipts").or_default() += 1; }
            }
            _ => *n.entry("skipped").or_default() += 1,
        }
    }
    let _ = lt_capture::reconcile::find_matches(v);
    json!({ "emails": items.len(), "counts": n, "needs": needs })
}

#[cfg(test)]
mod tests {
    use super::*;
    use lt_core::{Account, AccountKind, CoreCmd};
    use lt_money::{MoneyCmd, NewTxn};

    // Made-up people, accounts, symbols and amounts only.
    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }
    fn cad(m: i64) -> Money {
        Money::from_minor(m, Currency::CAD)
    }
    fn account(v: &mut Vault, id: &str, kind: AccountKind) {
        v.execute(CoreCmd::CreateAccount { account: Account { id: id.into(), name: id.into(), institution: None, kind, currency: Currency::CAD, opening: cad(0), opening_date: d("2026-01-01") } }.into_command()).unwrap();
    }
    fn txn(v: &mut Vault, id: &str, acct: &str, day: &str, minor: i64, who: &str) {
        let t = NewTxn { posted_on: d(day), amount: cad(minor), counterparty: Some(who.into()), memo: None, source_ref: Some(id.into()), decided: None };
        v.execute(MoneyCmd::AddTransaction { id: id.into(), account_id: acct.into(), txn: t, source_kind: "csv".into() }.into_command()).unwrap();
    }
    fn mail(from: &str, subject: &str, date: &str, body: &str) -> String {
        format!("From x@example.com {date}\nFrom: {from}\nSubject: {subject}\nDate: {date}\nContent-Type: text/plain\n\n{body}\n\n")
    }

    #[test]
    fn emails_name_link_record_and_dont_double_up() {
        let mut v = Vault::open_in_memory("dev-a", crate::session::features()).unwrap();
        account(&mut v, "chq", AccountKind::Chequing);
        account(&mut v, "card", AccountKind::CreditCard);
        account(&mut v, "ws", AccountKind::Tfsa);
        txn(&mut v, "t1", "chq", "2026-11-20", -24_00, "E-TRANSFER SENT");
        txn(&mut v, "t2", "chq", "2026-12-01", -250_00, "PAYMENT TO CARD");
        txn(&mut v, "t3", "card", "2026-12-02", 250_00, "PAYMENT RECEIVED");
        let mbox = [
            mail("Bank <catch@payments.interac.ca>", "Interac e-Transfer: Your $24.00 transfer to JANE SAMPLE has been successfully deposited.", "Fri, 20 Nov 2026 16:00:00 +0000", "Date: Nov 20, 2026"),
            mail("Bank Alerts <alerts@example.com>", "Payment received for your credit card or line of credit", "Wed, 02 Dec 2026 08:00:00 +0000", "A payment of $250.00 to your 4500*****000**** account was received on December 1, 2026."),
            mail("Broker <n@example.com>", "Your order has been filled", "Fri, 20 Nov 2026 19:00:00 +0000", "Account: TFSA\nType: Limit Buy\nSymbol: XMPL\nShares: 10\nAverage price: $5.00\nTotal value: $50.00\nTime: November 20, 2026 14:13 EST"),
            mail("Tax App <s@example.com>", "CRA submission confirmation", "Sun, 19 Apr 2026 17:00:00 +0000", "Sample's 2025 tax return has been successfully submitted to the Canada Revenue Agency (CRA). The confirmation number is ABC123."),
        ]
        .concat();
        let items: Vec<Value> = serde_json::from_value(serde_json::to_value(lt_parsers::notice::read(mbox.as_bytes(), Currency::CAD)).unwrap()).unwrap();
        assert_eq!(items.len(), 4);

        let r = apply(&mut v, &items, Currency::CAD);
        let c = &r["counts"];
        assert_eq!((c["named"].as_i64(), c["linked"].as_i64(), c["trades"].as_i64(), c["tax_years"].as_i64()), (Some(1), Some(1), Some(1), Some(1)), "{r}");
        let who: String = v.conn().query_row("SELECT name FROM txn_party WHERE txn_id='t1'", [], |r| r.get(0)).unwrap();
        assert_eq!(who, "JANE SAMPLE");
        let linked: bool = v.conn().query_row("SELECT transfer_group IS NOT NULL FROM txn WHERE id='t3'", [], |r| r.get(0)).unwrap();
        assert!(linked, "card payment is a transfer, not spending or income");
        let filed: String = v.conn().query_row("SELECT value FROM tax_setting WHERE key='filed:2025'", [], |r| r.get(0)).unwrap();
        assert!(filed.starts_with("2026-04-19|ABC123"));

        // Importing the same mailbox again changes nothing.
        let r2 = apply(&mut v, &items, Currency::CAD);
        assert_eq!(r2["counts"]["trades"].as_i64(), None, "{r2}");
        let trades: i64 = v.conn().query_row("SELECT COUNT(*) FROM trade", [], |r| r.get(0)).unwrap();
        assert_eq!(trades, 1);
    }

    #[test]
    fn reimport_with_two_same_amount_lines_names_only_one() {
        let mut v = Vault::open_in_memory("dev-a", crate::session::features()).unwrap();
        account(&mut v, "chq", AccountKind::Chequing);
        txn(&mut v, "a", "chq", "2026-11-20", -24_00, "E-TRANSFER");
        txn(&mut v, "b", "chq", "2026-11-21", -24_00, "E-TRANSFER");
        let mbox = mail("Bank <catch@payments.interac.ca>", "Interac e-Transfer: Your $24.00 transfer to JANE SAMPLE has been successfully deposited.", "Fri, 20 Nov 2026 16:00:00 +0000", "Date: Nov 20, 2026\nReference Number: REF1");
        let items: Vec<Value> = serde_json::from_value(serde_json::to_value(lt_parsers::notice::read(mbox.as_bytes(), Currency::CAD)).unwrap()).unwrap();
        apply(&mut v, &items, Currency::CAD);
        apply(&mut v, &items, Currency::CAD);
        let named: i64 = v.conn().query_row("SELECT COUNT(*) FROM txn_party", [], |r| r.get(0)).unwrap();
        assert_eq!(named, 1);
    }

    #[test]
    fn email_receipt_is_saved_once_under_the_sender_name() {
        let mut v = Vault::open_in_memory("dev-a", crate::session::features()).unwrap();
        let mbox = mail("Example Store <s@example.com>", "Your receipt", "Tue, 03 Nov 2026 10:00:00 +0000", "Here is your receipt for order 123\nWidget $15.00\nHST $1.95\nTotal $16.95");
        let items: Vec<Value> = serde_json::from_value(serde_json::to_value(lt_parsers::notice::read(mbox.as_bytes(), Currency::CAD)).unwrap()).unwrap();
        assert_eq!(apply(&mut v, &items, Currency::CAD)["counts"]["receipts"].as_i64(), Some(1));
        assert_eq!(apply(&mut v, &items, Currency::CAD)["counts"]["receipts"].as_i64(), None);
        let m: String = v.conn().query_row("SELECT merchant FROM receipt", [], |r| r.get(0)).unwrap();
        assert_eq!(m, "Example Store");
    }

    #[test]
    fn trades_without_a_matching_account_ask_for_one() {
        let mut v = Vault::open_in_memory("dev-a", crate::session::features()).unwrap();
        let mbox = mail("Broker <n@example.com>", "Your order has been filled", "Fri, 20 Nov 2026 19:00:00 +0000", "Account: FHSA\nType: Market Buy\nSymbol: XMPL\nShares: 1\nAverage price: $5.00\nTotal value: $5.00\nTime: November 20, 2026 14:13 EST");
        let items: Vec<Value> = serde_json::from_value(serde_json::to_value(lt_parsers::notice::read(mbox.as_bytes(), Currency::CAD)).unwrap()).unwrap();
        let r = apply(&mut v, &items, Currency::CAD);
        assert_eq!(r["needs"][0], "Add a FHSA account to bring in trades");
    }
}
