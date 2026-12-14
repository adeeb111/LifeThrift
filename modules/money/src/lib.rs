//! Money desk: transactions, transfers, refunds, budgets, cash flow, recurring bills, debt.

pub mod calc;
pub mod coverage;
pub mod remit;
pub mod merchants;
pub mod spending;
pub mod rules;
pub mod goals;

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
    /// Filled in by the device that imports (its rules), so every device files the line the same way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided: Option<Decided>,
}

/// Category and payee name a new line gets, worked out once on the importing device.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Decided {
    pub category_id: Option<Id>,
    pub party: Option<String>,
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
        /// Rows dated in a locked period, taken out before recording (so no device adds them).
        #[serde(default, skip_serializing_if = "is_zero")]
        skipped_locked: usize,
    },
    /// One category for the whole line (also undoes a split).
    CategorizeTransaction { id: Id, category_id: Option<Id> },
    /// Split one line across categories. Parts must add up to the line exactly.
    /// No parts = back to one line.
    SplitTransaction { id: Id, parts: Vec<SplitPart> },
    /// Statement balance on `through` matches what LifeThrift has: close that period.
    /// Lines on or before it can't be added, removed or changed in amount until unlocked.
    ReconcileAndLock { account_id: Id, through: NaiveDate, balance: Money },
    UnlockPeriod { account_id: Id },
    /// Rules (IDEA-007). Save adds or changes one; a new one goes last unless `position` says otherwise.
    SaveRule { rule: rules::Rule },
    DeleteRule { id: Id },
    /// Move a rule to place `to` (1 = checked first).
    MoveRule { id: Id, to: i64 },
    /// Run a rule on past lines (after you've seen the preview). Undo with `UndoRuleRun`.
    /// `lines` and `set` are filled in by the device that runs it: every device then
    /// changes exactly those lines, the same way.
    ApplyRule {
        id: Id,
        run_id: Id,
        #[serde(default)]
        only_unset: bool,
        #[serde(default)]
        lines: Option<Vec<Id>>,
        #[serde(default)]
        set: Option<Decided>,
    },
    UndoRuleRun { run_id: Id },
    /// Savings goal measured by these accounts' real balances (IDEA-010).
    SaveGoal { id: Id, name: String, target: Money, #[serde(default)] by: Option<NaiveDate>, account_ids: Vec<Id> },
    DeleteGoal { id: Id },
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
    /// `ref_rate`: their currency per one of yours, mid-market, on the day (for the true cost).
    /// `fee_separate`: the fee came out as its own bank line, not inside the amount sent.
    SetRemitDetail {
        txn_id: Id,
        received: Money,
        #[serde(default)]
        fee: Option<Money>,
        #[serde(default)]
        recipient: Option<String>,
        #[serde(default)]
        ref_rate: Option<String>,
        #[serde(default)]
        fee_separate: bool,
    },
    /// "That E-TRANSFER line went to Jane" (from the e-Transfer email).
    SetParty { txn_id: Id, name: String, source: String },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SplitPart {
    pub category_id: Option<Id>,
    pub amount: Money,
    #[serde(default)]
    pub memo: Option<String>,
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

fn is_zero(n: &usize) -> bool {
    *n == 0
}

fn bad<T>(m: &str) -> Result<T> {
    Err(CoreError::Invalid(m.into()))
}

fn check_txn(t: &NewTxn) -> Result<()> {
    if t.amount.minor == 0 {
        return bad("zero-amount transaction");
    }
    Ok(())
}

#[derive(PartialEq)]
enum Insert {
    Added,
    Duplicate,
    Locked,
}

/// The last day of the closed period for this account, if any.
fn locked_through(tx: &Transaction, account_id: &str) -> Result<Option<NaiveDate>> {
    Ok(tx
        .query_row("SELECT through FROM period_lock WHERE account_id=?1", params![account_id], |r| r.get::<_, String>(0))
        .optional()?
        .and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok()))
}

/// Refuses a change to a line inside a closed period.
/// Only on the device where the change is made: an event another device already
/// accepted is applied as is, so both end up the same (see `lt_core::replaying`).
pub fn check_open(tx: &Transaction, txn_id: &str) -> Result<()> {
    if lt_core::replaying() {
        return Ok(());
    }
    let (acct, day): (String, String) = tx
        .query_row("SELECT account_id, posted_on FROM txn WHERE id=?1", params![txn_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("transaction {txn_id}")))?;
    match locked_through(tx, &acct)? {
        Some(l) if day.as_str() <= l.to_string().as_str() => bad(&format!("this line is in a period you reconciled and locked (through {l}); unlock it first")),
        _ => Ok(()),
    }
}

fn insert_txn(tx: &Transaction, id: &str, account_id: &str, t: &NewTxn, source_kind: &str) -> Result<Insert> {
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
        return Ok(Insert::Duplicate);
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
            return Ok(Insert::Duplicate);
        }
    }
    if !lt_core::replaying() && locked_through(tx, account_id)?.is_some_and(|l| t.posted_on <= l) {
        return Ok(Insert::Locked);
    }
    // Older events carry no decision: work it out here, as they always were.
    let d = match &t.decided {
        Some(d) => d.clone(),
        None => decide(tx, &rules::all_in(tx)?, account_id, t)?,
    };
    tx.execute(
        "INSERT INTO txn(id,account_id,posted_on,amount_minor,currency,counterparty,memo,source_kind,source_ref,fingerprint,created_at,category_id)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12) ON CONFLICT(id) DO NOTHING",
        params![id, account_id, t.posted_on.to_string(), t.amount.minor, t.amount.currency.code(), t.counterparty, t.memo, source_kind, t.source_ref, fp, lt_core::event_time(), d.category_id],
    )?;
    if let Some(name) = d.party {
        tx.execute("INSERT OR IGNORE INTO txn_party(txn_id,name,source) VALUES(?1,?2,'rule')", params![id, name])?;
    }
    Ok(Insert::Added)
}

/// Category and payee for a new line from this device's rules (first match wins), then
/// merchant names, then the built-in table. Used when the import is prepared.
pub fn decide(tx: &Transaction, list: &[rules::Rule], account_id: &str, t: &NewTxn) -> Result<Decided> {
    let hit = rules::first_match(list, t.counterparty.as_deref(), t.memo.as_deref(), t.amount.minor, account_id);
    let category_id = match hit.and_then(|r| r.set_category.clone()) {
        Some(c) => Some(c),
        None => auto_category_builtin(tx, t)?,
    };
    Ok(Decided { category_id, party: hit.and_then(|r| r.set_payee.clone()) })
}

/// Category for a new line: your rules first (in order), then your merchant names,
/// then the built-in merchant table.
/// Your merchant names, then the built-in merchant table. Money out only.
fn auto_category_builtin(tx: &Transaction, t: &NewTxn) -> Result<Option<String>> {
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
    // Money moved between your own accounts ("TRANSFER TO SAVINGS", "TFR FROM CHQ"): not spending, not a bill. An
    // e-Transfer or a money-transfer service goes to someone else, and stays as it is.
    let moved = has("TRANSFER") || word("TFR") || word("XFER");
    let own = has("SAVINGS") || word("SAV") || word("CHQ") || has("CHEQUING") || has("CHECKING") || has("OWN ACCOUNT") || has("BETWEEN ACCOUNTS")
        || has("INTERNET TRANSFER") || has("ONLINE TRANSFER") || has("ONLINE BANKING TRANSFER");
    if moved && own && !has("E-TRANSFER") && !has("ETRANSFER") && !has("INTERAC") {
        return Some("Transfer");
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

/// Puts rule `id` at place `pos` and closes the gaps (1, 2, 3, ...).
fn place_rule(tx: &Transaction, id: &str, pos: i64) -> Result<()> {
    renumber_rules(tx, Some((id, pos)))
}

fn renumber_rules(tx: &Transaction, put: Option<(&str, i64)>) -> Result<()> {
    let mut ids: Vec<String> = {
        let mut st = tx.prepare("SELECT id FROM txn_rule ORDER BY position, id")?;
        let rows = st.query_map([], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        rows
    };
    if let Some((id, pos)) = put {
        ids.retain(|x| x != id);
        let at = ((pos - 1).max(0) as usize).min(ids.len());
        ids.insert(at, id.to_string());
    }
    for (i, id) in ids.iter().enumerate() {
        tx.execute("UPDATE txn_rule SET position=?2 WHERE id=?1", params![id, i as i64 + 1])?;
    }
    Ok(())
}

pub fn is_split(tx: &Transaction, id: &str) -> Result<bool> {
    Ok(tx.query_row("SELECT EXISTS(SELECT 1 FROM txn_split WHERE txn_id=?1)", params![id], |r| r.get(0))?)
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
        &[(1, include_str!("../schema/001.sql")), (2, include_str!("../schema/002.sql")), (3, include_str!("../schema/003.sql")), (4, include_str!("../schema/004.sql")), (5, include_str!("../schema/005.sql")), (6, include_str!("../schema/006.sql")), (7, include_str!("../schema/007.sql")), (8, include_str!("../schema/008.sql")), (9, include_str!("../schema/009.sql")), (10, include_str!("../schema/010.sql"))]
    }

    /// Decide here, record the decision: categories from this device's rules, rows in a
    /// locked period left out, the lines a rule run touches, a new rule's place.
    fn prepare(&self, tx: &Transaction, cmd: Command) -> Result<Command> {
        let c = match cmd.parse::<MoneyCmd>()? {
            MoneyCmd::AddTransaction { id, account_id, mut txn, source_kind } => {
                if txn.decided.is_none() {
                    txn.decided = Some(decide(tx, &rules::all_in(tx)?, &account_id, &txn)?);
                }
                MoneyCmd::AddTransaction { id, account_id, txn, source_kind }
            }
            MoneyCmd::ImportTransactions { account_id, rows, source_kind, batch_id, statement, skipped_locked } => {
                let list = rules::all_in(tx)?;
                let lock = locked_through(tx, &account_id)?;
                let mut kept = Vec::with_capacity(rows.len());
                let mut skipped = skipped_locked;
                for mut r in rows {
                    if lock.is_some_and(|l| r.posted_on <= l) {
                        // Only lines not already here count as "left out".
                        let known: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM txn WHERE fingerprint=?1)", params![fingerprint(&account_id, &r)], |x| x.get(0))?;
                        if !known {
                            skipped += 1;
                        }
                        continue;
                    }
                    if r.decided.is_none() {
                        r.decided = Some(decide(tx, &list, &account_id, &r)?);
                    }
                    kept.push(r);
                }
                MoneyCmd::ImportTransactions { account_id, rows: kept, source_kind, batch_id, statement, skipped_locked: skipped }
            }
            MoneyCmd::ApplyRule { id, run_id, only_unset, lines: None, .. } => {
                let rule = rules::get_in(tx, &id)?.ok_or_else(|| CoreError::NotFound(format!("rule {id}")))?;
                let lines = rules::hits_in(tx, &rule, only_unset)?.into_iter().map(|h| h.txn_id).collect();
                MoneyCmd::ApplyRule { id, run_id, only_unset, lines: Some(lines), set: Some(Decided { category_id: rule.set_category, party: rule.set_payee }) }
            }
            MoneyCmd::SaveRule { mut rule } => {
                let count: i64 = tx.query_row("SELECT COUNT(*) FROM txn_rule WHERE id!=?1", params![rule.id], |r| r.get(0))?;
                let existing: Option<i64> = tx.query_row("SELECT position FROM txn_rule WHERE id=?1", params![rule.id], |r| r.get(0)).optional()?;
                if rule.position < 1 {
                    rule.position = existing.unwrap_or(count + 1);
                }
                MoneyCmd::SaveRule { rule }
            }
            other => other,
        };
        Ok(c.into_command())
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
                match insert_txn(tx, &id, &account_id, &txn, &source_kind)? {
                    Insert::Added => out.inserted = 1,
                    Insert::Duplicate => out.skipped_duplicates = 1,
                    Insert::Locked => return bad("that date is in a period you reconciled and locked; unlock it first"),
                }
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
            MoneyCmd::SetRemitDetail { txn_id, received, fee, recipient, ref_rate, fee_separate } => {
                let ref_rate = ref_rate.map(|r| r.trim().to_string()).filter(|r| !r.is_empty());
                if ref_rate.as_deref().is_some_and(|r| r.parse::<f64>().map(|x| x <= 0.0).unwrap_or(true)) {
                    return bad("the day's rate must be a number above zero");
                }
                tx.execute(
                    "INSERT INTO remit_detail(txn_id,received_minor,received_currency,fee_minor,recipient,ref_rate,fee_separate) VALUES(?1,?2,?3,?4,?5,?6,?7)
                     ON CONFLICT(txn_id) DO UPDATE SET received_minor=excluded.received_minor,received_currency=excluded.received_currency,fee_minor=excluded.fee_minor,
                       recipient=excluded.recipient,ref_rate=excluded.ref_rate,fee_separate=excluded.fee_separate",
                    params![txn_id, received.minor, received.currency.code(), fee.map(|f| f.minor).unwrap_or(0), recipient, ref_rate, fee_separate],
                )?;
            }
            MoneyCmd::ImportTransactions { account_id, rows, source_kind, batch_id, statement, skipped_locked } => {
                let cur = account_currency(tx, &account_id)?;
                let mut locked = skipped_locked;
                for (i, r) in rows.iter().enumerate() {
                    if r.amount.currency.code() != cur {
                        return bad(&format!("row {} currency differs from the account", i + 1));
                    }
                    match insert_txn(tx, &format!("{batch_id}-{i}"), &account_id, r, &source_kind)? {
                        Insert::Added => out.inserted += 1,
                        Insert::Duplicate => out.skipped_duplicates += 1,
                        Insert::Locked => locked += 1,
                    }
                }
                if locked > 0 {
                    out.message = Some(format!("{locked} new line(s) fall in a period you reconciled and locked, so they were left out"));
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
                        rows.len() as i64, out.inserted as i64, lt_core::event_time()
                    ],
                )?;
            }
            MoneyCmd::CategorizeTransaction { id, category_id } => {
                if tx.execute("UPDATE txn SET category_id=?2 WHERE id=?1", params![id, category_id])? == 0 {
                    return Err(CoreError::NotFound(format!("transaction {id}")));
                }
                tx.execute("DELETE FROM txn_split WHERE txn_id=?1", params![id])?;
            }
            MoneyCmd::ReconcileAndLock { account_id, through, balance } => {
                let (cur, opening, opening_date): (String, i64, String) = tx
                    .query_row("SELECT currency, opening_minor, opening_date FROM account WHERE id=?1", params![account_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound(format!("account {account_id}")))?;
                if balance.currency.code() != cur {
                    return bad("the statement balance must be in the account's currency");
                }
                if through.to_string() < opening_date {
                    return bad("that date is before the account's opening balance");
                }
                let replay = lt_core::replaying();
                if !replay && locked_through(tx, &account_id)?.is_some_and(|l| through < l) {
                    return bad("a later date is already locked");
                }
                let sum: i64 = tx.query_row(
                    "SELECT COALESCE(SUM(amount_minor),0) FROM txn WHERE account_id=?1 AND status!='void' AND posted_on>=?3 AND posted_on<=?2",
                    params![account_id, through.to_string(), opening_date],
                    |r| r.get(0),
                )?;
                let have = opening + sum;
                // On replay the other device already matched its statement; lines this one
                // has extra will show up as a difference the next time you reconcile.
                if !replay && have != balance.minor {
                    let c = balance.currency;
                    return bad(&format!(
                        "LifeThrift has {} on {through}, the statement says {}: off by {}",
                        Money::from_minor(have, c), balance, Money::from_minor(balance.minor - have, c)
                    ));
                }
                tx.execute(
                    "INSERT INTO period_lock(account_id,through,balance_minor,currency,locked_at) VALUES(?1,?2,?3,?4,?5)
                     ON CONFLICT(account_id) DO UPDATE SET through=MAX(through, excluded.through),
                       balance_minor=CASE WHEN excluded.through >= through THEN excluded.balance_minor ELSE balance_minor END, locked_at=excluded.locked_at",
                    params![account_id, through.to_string(), balance.minor, cur, lt_core::event_time()],
                )?;
            }
            MoneyCmd::UnlockPeriod { account_id } => {
                if tx.execute("DELETE FROM period_lock WHERE account_id=?1", params![account_id])? == 0 {
                    return bad("nothing is locked for this account");
                }
            }
            MoneyCmd::SaveRule { rule } => {
                rule.check().map_err(CoreError::Invalid)?;
                let count: i64 = tx.query_row("SELECT COUNT(*) FROM txn_rule WHERE id!=?1", params![rule.id], |r| r.get(0))?;
                let existing: Option<i64> = tx.query_row("SELECT position FROM txn_rule WHERE id=?1", params![rule.id], |r| r.get(0)).optional()?;
                let pos = if rule.position >= 1 { rule.position.min(count + 1) } else { existing.unwrap_or(count + 1) };
                // From another device: keep its place number and sort ties by id, so every device
                // ends with the same order whatever order the rules arrived in.
                let replay = lt_core::replaying();
                tx.execute(
                    "INSERT INTO txn_rule(id,position,field,op,value,min_minor,max_minor,account_id,set_category,set_payee,enabled) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
                     ON CONFLICT(id) DO UPDATE SET field=excluded.field,op=excluded.op,value=excluded.value,min_minor=excluded.min_minor,max_minor=excluded.max_minor,
                       account_id=excluded.account_id,set_category=excluded.set_category,set_payee=excluded.set_payee,enabled=excluded.enabled",
                    params![rule.id, pos, rule.field, rule.op, rule.value.trim(), rule.min_minor, rule.max_minor, rule.account_id, rule.set_category,
                        rule.set_payee.as_deref().map(str::trim).filter(|x| !x.is_empty()), rule.enabled],
                )?;
                if replay {
                    tx.execute("UPDATE txn_rule SET position=?2 WHERE id=?1", params![rule.id, rule.position.max(1)])?;
                    renumber_rules(tx, None)?;
                } else {
                    place_rule(tx, &rule.id, pos)?;
                }
            }
            MoneyCmd::DeleteRule { id } => {
                if tx.execute("DELETE FROM txn_rule WHERE id=?1", params![id])? == 0 {
                    return Err(CoreError::NotFound(format!("rule {id}")));
                }
                renumber_rules(tx, None)?;
            }
            MoneyCmd::MoveRule { id, to } => {
                if rules::get_in(tx, &id)?.is_none() {
                    return Err(CoreError::NotFound(format!("rule {id}")));
                }
                place_rule(tx, &id, to.max(1))?;
            }
            MoneyCmd::ApplyRule { id, run_id, only_unset, lines, set } => {
                // The device that ran it chose the lines and what to set; others follow that exactly.
                let (ids, set) = match (lines, set) {
                    (Some(l), Some(s)) => (l, s),
                    _ => {
                        let rule = rules::get_in(tx, &id)?.ok_or_else(|| CoreError::NotFound(format!("rule {id}")))?;
                        let ids = rules::hits_in(tx, &rule, only_unset)?.into_iter().map(|h| h.txn_id).collect();
                        (ids, Decided { category_id: rule.set_category, party: rule.set_payee })
                    }
                };
                let rule = rules::Rule { set_category: set.category_id.clone(), set_payee: set.party.clone(), ..rules::Rule::blank(&id) };
                let hits: Vec<String> = ids
                    .into_iter()
                    .filter(|t| tx.query_row("SELECT EXISTS(SELECT 1 FROM txn WHERE id=?1)", params![t], |r| r.get::<_, bool>(0)).unwrap_or(false))
                    .collect();
                tx.execute("INSERT INTO txn_rule_run(id,rule_id,at,changed) VALUES(?1,?2,?3,?4)", params![run_id, id, lt_core::event_time(), hits.len() as i64])?;
                for txn_id in &hits {
                    let h = rules::HitId { txn_id: txn_id.clone() };
                    let old_cat: Option<String> = tx.query_row("SELECT category_id FROM txn WHERE id=?1", params![h.txn_id], |r| r.get(0))?;
                    let old_party: Option<(String, String)> = tx.query_row("SELECT name, source FROM txn_party WHERE txn_id=?1", params![h.txn_id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
                    tx.execute(
                        "INSERT INTO txn_rule_change(run_id,txn_id,old_category,old_party,old_party_source,new_category,new_party) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                        params![run_id, h.txn_id, old_cat, old_party.as_ref().map(|p| &p.0), old_party.as_ref().map(|p| &p.1),
                            rule.set_category.clone().or(old_cat.clone()), rule.set_payee.clone().or(old_party.as_ref().map(|p| p.0.clone()))],
                    )?;
                    if let Some(c) = &rule.set_category {
                        tx.execute("UPDATE txn SET category_id=?2 WHERE id=?1", params![h.txn_id, c])?;
                    }
                    if let Some(n) = &rule.set_payee {
                        tx.execute(
                            "INSERT INTO txn_party(txn_id,name,source) VALUES(?1,?2,'rule') ON CONFLICT(txn_id) DO UPDATE SET name=excluded.name, source='rule'",
                            params![h.txn_id, n],
                        )?;
                    }
                }
                out.inserted = hits.len();
            }
            MoneyCmd::UndoRuleRun { run_id } => {
                let undone: bool = tx
                    .query_row("SELECT undone FROM txn_rule_run WHERE id=?1", params![run_id], |r| r.get::<_, i64>(0))
                    .optional()?
                    .map(|u| u != 0)
                    .ok_or_else(|| CoreError::NotFound(format!("rule run {run_id}")))?;
                if undone {
                    return bad("already undone");
                }
                type Change = (String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>);
                let changes: Vec<Change> = {
                    let mut st = tx.prepare("SELECT txn_id,old_category,old_party,old_party_source,new_category,new_party FROM txn_rule_change WHERE run_id=?1")?;
                    let rows = st.query_map(params![run_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<std::result::Result<_, _>>()?;
                    rows
                };
                let mut put_back = 0;
                for (txn, cat, party, source, new_cat, new_party) in &changes {
                    // A line someone changed since the run (by hand, another rule, an email) is left alone.
                    let now_cat: Option<String> = tx.query_row("SELECT category_id FROM txn WHERE id=?1", params![txn], |r| r.get(0)).optional()?.flatten();
                    let now_party: Option<String> = tx.query_row("SELECT name FROM txn_party WHERE txn_id=?1", params![txn], |r| r.get(0)).optional()?;
                    if now_cat != *new_cat || now_party != *new_party {
                        continue;
                    }
                    tx.execute("UPDATE txn SET category_id=?2 WHERE id=?1", params![txn, cat])?;
                    match party {
                        Some(p) => tx.execute(
                            "INSERT INTO txn_party(txn_id,name,source) VALUES(?1,?2,?3) ON CONFLICT(txn_id) DO UPDATE SET name=excluded.name, source=excluded.source",
                            params![txn, p, source.as_deref().unwrap_or("rule")],
                        )?,
                        None => tx.execute("DELETE FROM txn_party WHERE txn_id=?1", params![txn])?,
                    };
                    put_back += 1;
                }
                tx.execute("UPDATE txn_rule_run SET undone=1 WHERE id=?1", params![run_id])?;
                out.inserted = put_back;
                if put_back < changes.len() {
                    out.message = Some(format!("{} line(s) changed since the run were left as they are", changes.len() - put_back));
                }
            }
            MoneyCmd::SaveGoal { id, name, target, by, account_ids } => {
                if name.trim().is_empty() {
                    return bad("name the goal");
                }
                if target.minor <= 0 {
                    return bad("the target must be more than zero");
                }
                if account_ids.is_empty() {
                    return bad("pick the account(s) the money sits in");
                }
                for a in &account_ids {
                    if account_currency(tx, a)? != target.currency.code() {
                        return bad("the accounts must be in the goal's currency");
                    }
                    // Progress is the account's cash balance; investment accounts would show cash only.
                    let kind: String = tx.query_row("SELECT kind FROM account WHERE id=?1", params![a], |r| r.get(0))?;
                    if !lt_core::replaying() && !matches!(kind.as_str(), "chequing" | "savings" | "cash") {
                        return bad("goals use chequing, savings or cash accounts");
                    }
                    let other: Option<String> = tx
                        .query_row("SELECT g.name FROM goal_account ga JOIN goal g ON g.id=ga.goal_id WHERE ga.account_id=?1 AND ga.goal_id!=?2", params![a, id], |r| r.get(0))
                        .optional()?;
                    if let Some(g) = other {
                        if !lt_core::replaying() {
                            return bad(&format!("that account already counts toward “{g}”"));
                        }
                    }
                }
                tx.execute(
                    "INSERT INTO goal(id,name,target_minor,currency,by_date,created_at) VALUES(?1,?2,?3,?4,?5,?6)
                     ON CONFLICT(id) DO UPDATE SET name=excluded.name,target_minor=excluded.target_minor,currency=excluded.currency,by_date=excluded.by_date",
                    params![id, name.trim(), target.minor, target.currency.code(), by.map(|d| d.to_string()), lt_core::event_time()],
                )?;
                tx.execute("DELETE FROM goal_account WHERE goal_id=?1", params![id])?;
                for a in &account_ids {
                    // Two devices gave one account to two goals: the goal with the smaller id
                    // keeps it, everywhere, whatever order the changes arrive in.
                    let holder: Option<String> = tx.query_row("SELECT goal_id FROM goal_account WHERE account_id=?1", params![a], |r| r.get(0)).optional()?;
                    match holder {
                        Some(h) if h.as_str() < id.as_str() => continue,
                        Some(h) => {
                            tx.execute("DELETE FROM goal_account WHERE goal_id=?1 AND account_id=?2", params![h, a])?;
                        }
                        None => {}
                    }
                    tx.execute("INSERT INTO goal_account(goal_id,account_id) VALUES(?1,?2)", params![id, a])?;
                }
            }
            MoneyCmd::DeleteGoal { id } => {
                tx.execute("DELETE FROM goal_account WHERE goal_id=?1", params![id])?;
                if tx.execute("DELETE FROM goal WHERE id=?1", params![id])? == 0 {
                    return Err(CoreError::NotFound(format!("goal {id}")));
                }
            }
            MoneyCmd::SplitTransaction { id, parts } => {
                let (amount, currency, transfer): (i64, String, Option<String>) = tx
                    .query_row("SELECT amount_minor, currency, transfer_group FROM txn WHERE id=?1", params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .map_err(|_| CoreError::NotFound(format!("transaction {id}")))?;
                let replay = lt_core::replaying();
                if !parts.is_empty() {
                    if transfer.is_some() {
                        // A transfer always wins over a split, on every device.
                        if replay {
                            return Ok(out);
                        }
                        return bad("a transfer between your accounts can't be split");
                    }
                    if parts.len() < 2 {
                        return bad("a split needs at least two parts");
                    }
                    if parts.iter().any(|p| p.amount.currency.code() != currency) {
                        return bad("parts must be in the line's currency");
                    }
                    if parts.iter().any(|p| p.amount.minor == 0 || p.amount.minor.signum() != amount.signum()) {
                        return bad("each part must be money the same way as the line, and not zero");
                    }
                    let sum: i64 = parts.iter().map(|p| p.amount.minor).sum();
                    if sum != amount && replay {
                        // The amount changed on this device meanwhile: ask which one is right.
                        return Err(CoreError::Conflict("split".into()));
                    }
                    if sum != amount {
                        return bad(&format!("parts add up to {} but the line is {}", Money::from_minor(sum, parts[0].amount.currency), Money::from_minor(amount, parts[0].amount.currency)));
                    }
                    tx.execute("DELETE FROM txn_split WHERE txn_id=?1", params![id])?;
                    for (i, p) in parts.iter().enumerate() {
                        tx.execute(
                            "INSERT INTO txn_split(txn_id,seq,category_id,amount_minor,memo) VALUES(?1,?2,?3,?4,?5)",
                            params![id, i as i64 + 1, p.category_id, p.amount.minor, p.memo.as_deref().map(str::trim).filter(|m| !m.is_empty())],
                        )?;
                    }
                    tx.execute("UPDATE txn SET category_id=NULL WHERE id=?1", params![id])?;
                } else {
                    tx.execute("DELETE FROM txn_split WHERE txn_id=?1", params![id])?;
                }
            }
            MoneyCmd::EditTransactionAmount { id, expected, new } => {
                if amount_of(tx, &id)? != expected.minor {
                    return Err(CoreError::Conflict("amount".into()));
                }
                if is_split(tx, &id)? {
                    if lt_core::replaying() {
                        return Err(CoreError::Conflict("amount".into()));
                    }
                    return bad("this line is split: undo the split first, then change the amount");
                }
                check_open(tx, &id)?;
                // Money out stays money out: a typo shouldn't turn a bill into income.
                if new.minor == 0 || new.minor.signum() != expected.minor.signum() {
                    return bad("the new amount must be the same kind (money in or money out) and not zero");
                }
                tx.execute("UPDATE txn SET amount_minor=?2 WHERE id=?1", params![id, new.minor])?;
            }
            MoneyCmd::VoidTransaction { id } => {
                check_open(tx, &id)?;
                if tx.execute("UPDATE txn SET status='void' WHERE id=?1 AND status!='void'", params![id])? == 0 {
                    amount_of(tx, &id)?; // NotFound if it doesn't exist
                    return bad("already removed");
                }
            }
            MoneyCmd::LinkTransfer { from_txn, to_txn } => {
                if is_split(tx, &from_txn)? || is_split(tx, &to_txn)? {
                    if !lt_core::replaying() {
                        return bad("a split line can't be a transfer: undo the split first");
                    }
                    // A transfer always wins over a split, on every device.
                    tx.execute("DELETE FROM txn_split WHERE txn_id IN (?1,?2)", params![from_txn, to_txn])?;
                }
                if amount_of(tx, &from_txn)?.signum() == amount_of(tx, &to_txn)?.signum() {
                    return bad("a transfer is money out of one account and into another");
                }
                // Same group id on every device.
                tx.execute("UPDATE txn SET transfer_group=?1 WHERE id IN (?2,?3)", params![format!("tg-{from_txn}-{to_txn}"), from_txn, to_txn])?;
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
                        "UPDATE txn SET category_id=?2 WHERE category_id IS NULL AND transfer_group IS NULL AND id NOT IN (SELECT txn_id FROM txn_split) AND UPPER(COALESCE(counterparty,'')) LIKE '%' || ?1 || '%'",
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
        match cmd.parse::<MoneyCmd>()? {
            MoneyCmd::EditTransactionAmount { id, new, .. } => {
                let local = amount_of(tx, &id)?;
                insert_conflict(tx, KEY, "txn", &id, field, &local.to_string(), &new.minor.to_string(), device)?;
            }
            MoneyCmd::SplitTransaction { id, parts } => {
                let local = amount_of(tx, &id)?;
                insert_conflict(tx, KEY, "txn", &id, "split", &local.to_string(), &serde_json::to_string(&parts)?, device)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn resolve_conflict(&self, tx: &Transaction, row: &ConflictRow, keep_local: bool) -> Result<()> {
        if !keep_local && row.entity == "txn" && row.field == "amount" {
            let v: i64 = row.remote_json.parse().map_err(|_| CoreError::Invalid("bad conflict value".into()))?;
            check_open(tx, &row.entity_id)?;
            // Parts can't add up to a new amount: the split goes, re-split if you want.
            tx.execute("DELETE FROM txn_split WHERE txn_id=?1", params![row.entity_id])?;
            tx.execute("UPDATE txn SET amount_minor=?2 WHERE id=?1", params![row.entity_id, v])?;
        }
        if !keep_local && row.entity == "txn" && row.field == "split" {
            // Use the other device's split: its parts set the amount too.
            let parts: Vec<SplitPart> = serde_json::from_str(&row.remote_json)?;
            check_open(tx, &row.entity_id)?;
            let sum: i64 = parts.iter().map(|p| p.amount.minor).sum();
            tx.execute("UPDATE txn SET amount_minor=?2, category_id=NULL WHERE id=?1", params![row.entity_id, sum])?;
            tx.execute("DELETE FROM txn_split WHERE txn_id=?1", params![row.entity_id])?;
            for (i, p) in parts.iter().enumerate() {
                tx.execute(
                    "INSERT INTO txn_split(txn_id,seq,category_id,amount_minor,memo) VALUES(?1,?2,?3,?4,?5)",
                    params![row.entity_id, i as i64 + 1, p.category_id, p.amount.minor, p.memo],
                )?;
            }
        }
        Ok(())
    }
}
