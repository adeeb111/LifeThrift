//! Money desk: transactions, transfers, refunds, budgets, cash flow, recurring bills, debt.

pub mod calc;
pub mod coverage;
pub mod remit;
pub mod merchants;
pub mod spending;

use chrono::NaiveDate;
use lt_core::core_feature::{account_currency, insert_conflict};
use lt_core::{Command, ConflictRow, CoreError, Feature, Id, Money, Outcome, Result};
use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use sha2_lite::fingerprint_hex;

pub use calc::*;

pub const KEY: &str = "money";

/// Positive = money into the account, negative = money out.
/// Facts about an imported file, kept so every number can be traced back to it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct StatementInfo {
    pub document_id: Option<Id>,
    pub file_name: Option<String>,
    pub period: Option<(NaiveDate, NaiveDate)>,
    pub opening: Option<Money>,
    pub closing: Option<Money>,
    pub adds_up: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewTxn {
    pub posted_on: NaiveDate,
    pub amount: Money,
    pub counterparty: Option<String>,
    pub memo: Option<String>,
    pub source_ref: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum MoneyCmd {
    AddTransaction { id: Id, account_id: Id, txn: NewTxn, source_kind: String },
    /// Rows get deterministic ids (`batch_id-n`) so a replay lands identically everywhere.
    ImportTransactions {
        account_id: Id,
        rows: Vec<NewTxn>,
        source_kind: String,
        batch_id: Id,
        /// What the file said about itself. Older events don't have it.
        #[serde(default)]
        statement: Option<StatementInfo>,
    },
    CategorizeTransaction { id: Id, category_id: Option<Id> },
    /// Fails if the stored amount isn't `expected`: two devices can't silently overwrite.
    EditTransactionAmount { id: Id, expected: Money, new: Money },
    VoidTransaction { id: Id },
    LinkTransfer { from_txn: Id, to_txn: Id },
    LinkRefund { refund_txn: Id, original_txn: Id },
    SetBudget { id: Id, category_id: Id, month: String, target: Money, rollover: bool },
    /// Your name (and category) for every statement line containing `pattern`.
    /// Also re-categorizes past transactions from that merchant that have no category.
    SetMerchantAlias { id: Id, pattern: String, name: String, category_id: Option<Id> },
    RemoveMerchantAlias { pattern: String },
    /// Pause or cancel a repeating charge (or set it back to active).
    SetRecurringState { merchant: String, state: String, since: NaiveDate },
    /// What arrived for a transfer home: amount in their currency, the fee charged.
    SetRemitDetail { txn_id: Id, received: Money, #[serde(default)] fee: Option<Money>, #[serde(default)] recipient: Option<String> },
    /// "That E-TRANSFER line went to Jane" (from the e-Transfer email).
    SetParty { txn_id: Id, name: String, source: String },
}

impl MoneyCmd {
    pub fn into_command(self) -> Command {
        Command::new(KEY, &self).expect("serializable")
    }
}

mod sha2_lite {
    /// Duplicate-detection key. Not security-sensitive; any stable hash works.
    pub fn fingerprint_hex(s: &str) -> String {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut h2: u64 = 0x84222325cbf29ce4;
        for b in s.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
            h2 = h2.rotate_left(5) ^ (b as u64).wrapping_mul(0x9E3779B97F4A7C15);
        }
        format!("{h:016x}{h2:016x}")
    }
}

/// Stable key for spotting the same line imported twice.
pub fn fingerprint(account_id: &str, t: &NewTxn) -> String {
    let cp = t.counterparty.as_deref().unwrap_or("").to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    fingerprint_hex(&format!("{account_id}|{}|{}|{}|{}", t.posted_on, t.amount.minor, t.amount.currency, cp))
}

pub struct MoneyFeature;

fn bad<T>(m: &str) -> Result<T> {
    Err(CoreError::Invalid(m.into()))
}

fn check_txn(t: &NewTxn) -> Result<()> {
    if t.amount.minor == 0 {
        return bad("zero-amount transaction");
    }
    Ok(())
}

fn insert_txn(tx: &Transaction, id: &str, account_id: &str, t: &NewTxn, source_kind: &str) -> Result<bool> {
    let fp = fingerprint(account_id, t);
    // Same fingerprint and either no source refs or the same ref: it's a duplicate.
    let dup = tx
        .query_row(
            "SELECT 1 FROM txn WHERE fingerprint=?1 AND (source_ref IS NULL OR ?2 IS NULL OR source_ref=?2)",
            params![fp, t.source_ref],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);
    if dup {
        return Ok(false);
    }
    // The same month from two kinds of file (OFX "fitid:…", then a CSV or PDF "row:…"):
    // refs never match across kinds, so count instead. A line is already in if another kind
    // of file brought more lines with this fingerprint than this kind has so far.
    if let Some(r) = &t.source_ref {
        let scheme = |x: &str| x.split(':').next().unwrap_or("").to_string();
        let mine = scheme(r);
        let mut st = tx.prepare("SELECT source_ref FROM txn WHERE fingerprint=?1 AND source_ref IS NOT NULL")?;
        let refs: Vec<String> = st.query_map(params![fp], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        let same = refs.iter().filter(|x| scheme(x) == mine).count();
        let other = refs.len() - same;
        if other > same {
            return Ok(false);
        }
    }
    tx.execute(
        "INSERT INTO txn(id,account_id,posted_on,amount_minor,currency,counterparty,memo,source_kind,source_ref,fingerprint,created_at,category_id)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12) ON CONFLICT(id) DO NOTHING",
        params![id, account_id, t.posted_on.to_string(), t.amount.minor, t.amount.currency.code(), t.counterparty, t.memo, source_kind, t.source_ref, fp, chrono::Utc::now().to_rfc3339(), auto_category(tx, t)?],
    )?;
    Ok(true)
}

/// Category for a new line: your alias first, then the built-in merchant table. Money out only.
fn auto_category(tx: &Transaction, t: &NewTxn) -> Result<Option<String>> {
    let by_name = |name: &str| -> Result<Option<String>> { Ok(tx.query_row("SELECT id FROM category WHERE name=?1", params![name], |r| r.get(0)).optional()?) };
    // The bank's own transaction type says a lot (Scotiabank, RBC, TD, CIBC wording).
    let kind = format!("{} {}", t.memo.as_deref().unwrap_or(""), t.counterparty.as_deref().unwrap_or("")).to_uppercase();
    if let Some(name) = bank_type_category(&kind, t.amount.minor > 0) {
        return by_name(name);
    }
    let Some(raw) = t.counterparty.as_deref().or(t.memo.as_deref()) else { return Ok(None) };
    if t.amount.minor > 0 {
        return Ok(None);
    }
    let up = raw.to_uppercase();
    let mine: Option<Option<String>> = tx
        .query_row(
            "SELECT category_id FROM merchant_alias WHERE ?1 LIKE '%' || pattern || '%' ORDER BY LENGTH(pattern) DESC LIMIT 1",
            params![up],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(c) = mine {
        return Ok(c);
    }
    match merchants::suggested_category(raw) {
        Some(name) => by_name(name),
        None => Ok(None),
    }
}

/// Category from the bank's wording for the line type. Transfers between your own
/// accounts and card payments are never spending or income.
pub fn bank_type_category(kind: &str, money_in: bool) -> Option<&'static str> {
    let has = |w: &str| kind.contains(w);
    // Short codes must be whole words: "TRANSFER" contains the letters N-S-F.
    let word = |w: &str| kind.split(|c: char| !c.is_ascii_alphanumeric()).any(|x| x == w);
    if has("PAYROLL") || has("PAY DEPOSIT") || has("SALARY") {
        return money_in.then_some("Salary");
    }
    if (has("TRANSFER TO") || has("PAYMENT TO") || has("MB-TRANSFER") || has("PAYMENT")) && (has("CREDIT CARD") || has("MASTERCARD") || has("VISA") || has("AMEX")) {
        return Some("Card payment");
    }
    if has("PAYMENT THANK YOU") || has("PAYMENT RECEIVED") {
        return Some("Card payment");
    }
    if has("IO TRANSFER") || has("TRANSFER TO INV") || has("INV 0") || has("TFSA") || has("RRSP") || has("WEALTHSIMPLE") || has("QUESTRADE") {
        return Some("Investing");
    }
    if has("SERVICE CHARGE") || has("MONTHLY FEE") || has("OVERDRAFT") || word("NSF") || has("INTEREST CHARGE") {
        return (!money_in).then_some("Fees");
    }
    if has("TERM LOAN") || has("LOAN PAYMENT") || has("MORTGAGE") {
        return (!money_in).then_some("Loan payments");
    }
    if has("INSURANCE") {
        return (!money_in).then_some("Insurance");
    }
    if has("TELEPHONE BILL") {
        return (!money_in).then_some("Internet & phone");
    }
    None
}

fn amount_of(tx: &Transaction, id: &str) -> Result<i64> {
    tx.query_row("SELECT amount_minor FROM txn WHERE id=?1", params![id], |r| r.get(0))
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("transaction {id}")))
}

impl Feature for MoneyFeature {
    fn key(&self) -> &'static str {
        KEY
    }
    fn label(&self) -> &'static str {
        "Money"
    }
    fn icon(&self) -> &'static str {
        "wallet"
    }
    fn migrations(&self) -> &'static [(u32, &'static str)] {
        &[(1, include_str!("../schema/001.sql")), (2, include_str!("../schema/002.sql")), (3, include_str!("../schema/003.sql")), (4, include_str!("../schema/004.sql")), (5, include_str!("../schema/005.sql"))]
    }

    fn validate(&self, cmd: &Command) -> Result<()> {
        match cmd.parse::<MoneyCmd>()? {
            MoneyCmd::AddTransaction { txn, .. } => check_txn(&txn),
            MoneyCmd::ImportTransactions { rows, .. } => {
                if rows.len() > 200_000 {
                    return bad("too many rows in one import");
                }
                rows.iter().try_for_each(check_txn)
            }
            MoneyCmd::EditTransactionAmount { expected, new, .. } if expected.currency != new.currency => bad("can't change currency by editing amount"),
            MoneyCmd::LinkTransfer { from_txn, to_txn } if from_txn == to_txn => bad("a transfer needs two transactions"),
            MoneyCmd::SetBudget { month, target, .. } => {
                if NaiveDate::parse_from_str(&format!("{month}-01"), "%Y-%m-%d").is_err() {
                    return bad("month must be YYYY-MM");
                }
                if target.is_negative() {
                    return bad("budget can't be negative");
                }
                Ok(())
            }
            MoneyCmd::SetMerchantAlias { pattern, name, .. } if pattern.trim().len() < 3 || name.trim().is_empty() => bad("pattern needs 3+ letters and a name"),
            MoneyCmd::SetRecurringState { state, merchant, .. } if !["active", "paused", "cancelled"].contains(&state.as_str()) || merchant.trim().is_empty() => {
                Err(CoreError::Invalid("state must be active, paused or cancelled".into()))
            }
            MoneyCmd::SetParty { name, .. } if name.trim().is_empty() || name.len() > 120 => Err(CoreError::Invalid("name must be 1-120 characters".into())),
            MoneyCmd::SetRemitDetail { received, fee, .. } if received.minor <= 0 || fee.is_some_and(|f| f.minor < 0) => Err(CoreError::Invalid("received amount must be above zero".into())),
            _ => Ok(()),
        }
    }

    fn apply(&self, tx: &Transaction, cmd: &Command) -> Result<Outcome> {
        let mut out = Outcome::default();
        match cmd.parse::<MoneyCmd>()? {
            MoneyCmd::AddTransaction { id, account_id, txn, source_kind } => {
                if account_currency(tx, &account_id)? != txn.amount.currency.code() {
                    return bad("transaction currency differs from the account");
                }
                if insert_txn(tx, &id, &account_id, &txn, &source_kind)? { out.inserted = 1 } else { out.skipped_duplicates = 1 }
            }
            MoneyCmd::SetRecurringState { merchant, state, since } => {
                tx.execute(
                    "INSERT INTO recurring_state(merchant,state,since) VALUES(?1,?2,?3) ON CONFLICT(merchant) DO UPDATE SET state=excluded.state,since=excluded.since",
                    params![merchant.trim().to_lowercase(), state, since.to_string()],
                )?;
            }
            MoneyCmd::SetParty { txn_id, name, source } => {
                tx.execute(
                    "INSERT INTO txn_party(txn_id,name,source) VALUES(?1,?2,?3) ON CONFLICT(txn_id) DO UPDATE SET name=excluded.name,source=excluded.source",
                    params![txn_id, name.trim(), source],
                )?;
            }
            MoneyCmd::SetRemitDetail { txn_id, received, fee, recipient } => {
                tx.execute(
                    "INSERT INTO remit_detail(txn_id,received_minor,received_currency,fee_minor,recipient) VALUES(?1,?2,?3,?4,?5)
                     ON CONFLICT(txn_id) DO UPDATE SET received_minor=excluded.received_minor,received_currency=excluded.received_currency,fee_minor=excluded.fee_minor,recipient=excluded.recipient",
                    params![txn_id, received.minor, received.currency.code(), fee.map(|f| f.minor).unwrap_or(0), recipient],
                )?;
            }
            MoneyCmd::ImportTransactions { account_id, rows, source_kind, batch_id, statement } => {
                let cur = account_currency(tx, &account_id)?;
                for (i, r) in rows.iter().enumerate() {
                    if r.amount.currency.code() != cur {
                        return bad(&format!("row {} currency differs from the account", i + 1));
                    }
                    if insert_txn(tx, &format!("{batch_id}-{i}"), &account_id, r, &source_kind)? {
                        out.inserted += 1;
                    } else {
                        out.skipped_duplicates += 1;
                    }
                }
                let st = statement.unwrap_or_default();
                let (first, last) = (rows.iter().map(|r| r.posted_on).min(), rows.iter().map(|r| r.posted_on).max());
                tx.execute(
                    "INSERT OR IGNORE INTO import_batch(id,account_id,source_kind,document_id,file_name,period_start,period_end,opening_minor,closing_minor,adds_up,first_day,last_day,row_count,inserted,imported_at)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
                    params![
                        batch_id, account_id, source_kind, st.document_id, st.file_name,
                        st.period.map(|p| p.0.to_string()), st.period.map(|p| p.1.to_string()),
                        st.opening.map(|m| m.minor), st.closing.map(|m| m.minor), st.adds_up,
                        first.map(|d| d.to_string()), last.map(|d| d.to_string()),
                        rows.len() as i64, out.inserted as i64, chrono::Utc::now().to_rfc3339()
                    ],
                )?;
            }
            MoneyCmd::CategorizeTransaction { id, category_id } => {
                if tx.execute("UPDATE txn SET category_id=?2 WHERE id=?1", params![id, category_id])? == 0 {
                    return Err(CoreError::NotFound(format!("transaction {id}")));
                }
            }
            MoneyCmd::EditTransactionAmount { id, expected, new } => {
                if amount_of(tx, &id)? != expected.minor {
                    return Err(CoreError::Conflict("amount".into()));
                }
                // Money out stays money out: a typo shouldn't turn a bill into income.
                if new.minor == 0 || new.minor.signum() != expected.minor.signum() {
                    return bad("the new amount must be the same kind (money in or money out) and not zero");
                }
                tx.execute("UPDATE txn SET amount_minor=?2 WHERE id=?1", params![id, new.minor])?;
            }
            MoneyCmd::VoidTransaction { id } => {
                if tx.execute("UPDATE txn SET status='void' WHERE id=?1 AND status!='void'", params![id])? == 0 {
                    amount_of(tx, &id)?; // NotFound if it doesn't exist
                    return bad("already removed");
                }
            }
            MoneyCmd::LinkTransfer { from_txn, to_txn } => {
                if amount_of(tx, &from_txn)?.signum() == amount_of(tx, &to_txn)?.signum() {
                    return bad("a transfer is money out of one account and into another");
                }
                tx.execute("UPDATE txn SET transfer_group=?1 WHERE id IN (?2,?3)", params![lt_core::new_id(), from_txn, to_txn])?;
            }
            MoneyCmd::LinkRefund { refund_txn, original_txn } => {
                amount_of(tx, &original_txn)?;
                if amount_of(tx, &refund_txn)? <= 0 {
                    return bad("a refund brings money back in");
                }
                tx.execute(
                    "UPDATE txn SET refund_of=?2, category_id=(SELECT category_id FROM txn WHERE id=?2) WHERE id=?1",
                    params![refund_txn, original_txn],
                )?;
            }
            MoneyCmd::SetMerchantAlias { id, pattern, name, category_id } => {
                let pat = pattern.trim().to_uppercase();
                tx.execute(
                    "INSERT INTO merchant_alias(id,pattern,name,category_id) VALUES(?1,?2,?3,?4)
                     ON CONFLICT(pattern) DO UPDATE SET name=excluded.name, category_id=excluded.category_id",
                    params![id, pat, name.trim(), category_id],
                )?;
                if let Some(c) = category_id {
                    out.inserted = tx.execute(
                        "UPDATE txn SET category_id=?2 WHERE category_id IS NULL AND transfer_group IS NULL AND UPPER(COALESCE(counterparty,'')) LIKE '%' || ?1 || '%'",
                        params![pat, c],
                    )?;
                }
            }
            MoneyCmd::RemoveMerchantAlias { pattern } => {
                tx.execute("DELETE FROM merchant_alias WHERE pattern=?1", params![pattern.trim().to_uppercase()])?;
            }
            MoneyCmd::SetBudget { id, category_id, month, target, rollover } => {
                tx.execute(
                    "INSERT INTO budget(id,category_id,month,target_minor,currency,rollover) VALUES(?1,?2,?3,?4,?5,?6)
                     ON CONFLICT(category_id,month) DO UPDATE SET target_minor=excluded.target_minor, rollover=excluded.rollover",
                    params![id, category_id, month, target.minor, target.currency.code(), rollover],
                )?;
            }
        }
        Ok(out)
    }

    fn record_conflict(&self, tx: &Transaction, cmd: &Command, field: &str, device: &str) -> Result<()> {
        if let MoneyCmd::EditTransactionAmount { id, new, .. } = cmd.parse::<MoneyCmd>()? {
            let local = amount_of(tx, &id)?;
            insert_conflict(tx, KEY, "txn", &id, field, &local.to_string(), &new.minor.to_string(), device)?;
        }
        Ok(())
    }

    fn resolve_conflict(&self, tx: &Transaction, row: &ConflictRow, keep_local: bool) -> Result<()> {
        if !keep_local && row.entity == "txn" && row.field == "amount" {
            let v: i64 = row.remote_json.parse().map_err(|_| CoreError::Invalid("bad conflict value".into()))?;
            tx.execute("UPDATE txn SET amount_minor=?2 WHERE id=?1", params![row.entity_id, v])?;
        }
        Ok(())
    }
}
