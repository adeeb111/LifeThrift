//! Invoices, quotes and credit notes (IDEA-002), written from scratch.
//!
//! - A *profile* is who issues the paper: your own work (`own`) or a customer's
//!   business you bill for (`customer`). Clients, numbers and records stay per profile.
//! - Drafts change freely. Finalizing takes the next number (no gaps, no repeats)
//!   and freezes the paper; corrections are credit notes.
//! - Money is integer minor units. Each line: net = qty x unit price, rounded half
//!   away from zero to the cent; tax = net x rate, rounded the same way. Totals add
//!   the rounded lines, so the paper always adds up on screen.

pub mod pdf;

use chrono::NaiveDate;
use lt_core::{Command, CoreError, Feature, Id, Money, Outcome, Result};
use rusqlite::{params, OptionalExtension, Transaction};
use rust_decimal::prelude::*;
use serde::{Deserialize, Serialize};

pub const KEY: &str = "invoice";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub id: Id,
    pub name: String,
    /// "own" or "customer"
    pub kind: String,
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub tax_id: Option<String>,
    pub currency: String,
    /// Put before numbers, e.g. "AK-".
    #[serde(default)]
    pub prefix: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Client {
    pub id: Id,
    pub profile_id: Id,
    pub name: String,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LineInput {
    pub description: String,
    /// Decimal text: "1", "1.5", "0.25"
    pub qty: String,
    pub unit_minor: i64,
    /// Tax rate in basis points: 13% HST = 1300.
    #[serde(default)]
    pub tax_bp: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftInput {
    pub id: Id,
    pub profile_id: Id,
    pub client_id: Id,
    /// "quote" or "invoice" (credit notes come from `CreditNote`).
    pub kind: String,
    #[serde(default)]
    pub issued_on: Option<NaiveDate>,
    #[serde(default)]
    pub due_on: Option<NaiveDate>,
    #[serde(default)]
    pub notes: Option<String>,
    pub lines: Vec<LineInput>,
    /// Makes this a template: a new draft is made every `recurrence` from `next_on`.
    #[serde(default)]
    pub recurrence: Option<String>,
    #[serde(default)]
    pub next_on: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum InvoiceCmd {
    SaveProfile { profile: Profile },
    SaveClient { client: Client },
    SaveDraft { draft: DraftInput },
    DeleteDraft { id: Id },
    /// Take the next number and freeze it. `number` is the one this device worked out
    /// (`next_number`), carried in the event so every device gives the paper the same number.
    Finalize { id: Id, on: NaiveDate, #[serde(default)] number: Option<String> },
    /// A quote the client accepted becomes a draft invoice with the same lines.
    ConvertQuote { quote_id: Id, new_id: Id },
    /// Draft credit note against a final invoice. No lines = credit the whole invoice.
    CreditNote { invoice_id: Id, new_id: Id, #[serde(default)] lines: Option<Vec<LineInput>> },
    RecordPayment { id: Id, doc_id: Id, paid_on: NaiveDate, amount: Money, #[serde(default)] txn_id: Option<Id> },
    RemovePayment { id: Id },
    /// Make the drafts that templates have due on or before `today`.
    MakeRecurringDrafts { today: NaiveDate },
}

impl InvoiceCmd {
    pub fn into_command(self) -> Command {
        Command::new(KEY, &self).expect("serializable")
    }
}

fn bad<T>(m: &str) -> Result<T> {
    Err(CoreError::Invalid(m.into()))
}

const RECURRENCES: &[&str] = &["weekly", "monthly", "quarterly", "yearly"];

/// Half away from zero, to whole minor units.
fn round(d: Decimal) -> i64 {
    d.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero).to_i64().unwrap_or(i64::MAX)
}

/// (net, tax) for one line, in minor units.
pub fn line_amounts(l: &LineInput) -> std::result::Result<(i64, i64), String> {
    let qty = Decimal::from_str(l.qty.trim()).map_err(|_| format!("quantity “{}” isn't a number", l.qty))?;
    if qty.is_zero() {
        return Err("a line needs a quantity".into());
    }
    if qty.scale() > 4 {
        return Err("quantity: up to 4 decimals".into());
    }
    if !(0..=10_000).contains(&l.tax_bp) {
        return Err("tax rate must be between 0% and 100%".into());
    }
    let net = round(qty * Decimal::from(l.unit_minor));
    let tax = round(Decimal::from(net) * Decimal::from(l.tax_bp) / Decimal::from(10_000));
    Ok((net, tax))
}

fn add_months(d: NaiveDate, n: u32) -> Option<NaiveDate> {
    d.checked_add_months(chrono::Months::new(n))
}

pub fn next_date(d: NaiveDate, rec: &str) -> Option<NaiveDate> {
    match rec {
        "weekly" => Some(d + chrono::Duration::days(7)),
        "monthly" => add_months(d, 1),
        "quarterly" => add_months(d, 3),
        "yearly" => add_months(d, 12),
        _ => None,
    }
}

fn now() -> String {
    lt_core::event_time()
}

/// Writes lines and totals for a draft (replacing what was there).
fn write_lines(tx: &Transaction, doc_id: &str, lines: &[LineInput]) -> Result<(i64, i64)> {
    tx.execute("DELETE FROM inv_line WHERE doc_id=?1", params![doc_id])?;
    let (mut sub, mut tax) = (0i64, 0i64);
    for (i, l) in lines.iter().enumerate() {
        let (n, t) = line_amounts(l).map_err(CoreError::Invalid)?;
        sub += n;
        tax += t;
        tx.execute(
            "INSERT INTO inv_line(doc_id,seq,description,qty,unit_minor,tax_bp,net_minor,tax_minor) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![doc_id, i as i64 + 1, l.description.trim(), l.qty.trim(), l.unit_minor, l.tax_bp, n, t],
        )?;
    }
    tx.execute("UPDATE inv_doc SET subtotal_minor=?2, tax_minor=?3, total_minor=?4 WHERE id=?1", params![doc_id, sub, tax, sub + tax])?;
    Ok((sub, tax))
}

fn lines_of(tx: &Transaction, doc_id: &str) -> Result<Vec<LineInput>> {
    let mut st = tx.prepare("SELECT description,qty,unit_minor,tax_bp FROM inv_line WHERE doc_id=?1 ORDER BY seq")?;
    let rows = st
        .query_map(params![doc_id], |r| Ok(LineInput { description: r.get(0)?, qty: r.get(1)?, unit_minor: r.get(2)?, tax_bp: r.get(3)? }))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(rows)
}

struct DocRow {
    profile_id: String,
    client_id: String,
    kind: String,
    status: String,
    currency: String,
    total: i64,
    from_doc: Option<String>,
}

fn doc(tx: &Transaction, id: &str) -> Result<DocRow> {
    tx.query_row("SELECT profile_id,client_id,kind,status,currency,total_minor,from_doc FROM inv_doc WHERE id=?1", params![id], |r| {
        Ok(DocRow { profile_id: r.get(0)?, client_id: r.get(1)?, kind: r.get(2)?, status: r.get(3)?, currency: r.get(4)?, total: r.get(5)?, from_doc: r.get(6)? })
    })
    .optional()?
    .ok_or_else(|| CoreError::NotFound(format!("invoice {id}")))
}

/// Paid plus credited so far against a final invoice.
fn settled(tx: &Transaction, invoice_id: &str) -> Result<(i64, i64)> {
    let paid: i64 = tx.query_row("SELECT COALESCE(SUM(amount_minor),0) FROM inv_payment WHERE doc_id=?1", params![invoice_id], |r| r.get(0))?;
    let credited: i64 = tx.query_row(
        "SELECT COALESCE(SUM(total_minor),0) FROM inv_doc WHERE kind='credit' AND status='final' AND from_doc=?1",
        params![invoice_id],
        |r| r.get(0),
    )?;
    Ok((paid, credited))
}

/// The number the next final paper of this kind gets, and its counter.
fn next_in(c: &rusqlite::Connection, profile_id: &str, kind: &str) -> Result<(String, i64)> {
    let next: i64 = c
        .query_row("SELECT next FROM inv_counter WHERE profile_id=?1 AND kind=?2", params![profile_id, kind], |x| x.get(0))
        .optional()?
        .unwrap_or(1);
    let prefix: String = c.query_row("SELECT prefix FROM inv_profile WHERE id=?1", params![profile_id], |x| x.get(0))?;
    Ok((format!("{prefix}{}{next:04}", prefix_for(kind)), next))
}

/// What `Finalize` will number this draft, worked out before the command is sent.
pub fn next_number(v: &lt_core::Vault, doc_id: &str) -> Result<String> {
    let (p, k): (String, String) = v
        .conn()
        .query_row("SELECT profile_id, kind FROM inv_doc WHERE id=?1", params![doc_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("invoice {doc_id}")))?;
    Ok(next_in(v.conn(), &p, &k)?.0)
}

fn prefix_for(kind: &str) -> &'static str {
    match kind {
        "quote" => "Q-",
        "credit" => "CN-",
        _ => "INV-",
    }
}

pub struct InvoiceFeature;

impl Feature for InvoiceFeature {
    fn key(&self) -> &'static str {
        KEY
    }
    fn label(&self) -> &'static str {
        "Invoices"
    }
    fn icon(&self) -> &'static str {
        "file"
    }
    fn on_by_default(&self) -> bool {
        false
    }
    fn migrations(&self) -> &'static [(u32, &'static str)] {
        &[(1, include_str!("../schema/001.sql"))]
    }

    fn validate(&self, cmd: &Command) -> Result<()> {
        match cmd.parse::<InvoiceCmd>()? {
            InvoiceCmd::SaveProfile { profile: p } => {
                if p.name.trim().is_empty() {
                    return bad("name the business");
                }
                if !matches!(p.kind.as_str(), "own" | "customer") {
                    return bad("profile is your own work or a customer's");
                }
                lt_core::Currency::new(&p.currency).map_err(|_| CoreError::Invalid("unknown currency".into()))?;
                Ok(())
            }
            InvoiceCmd::SaveClient { client } if client.name.trim().is_empty() => bad("name the client"),
            InvoiceCmd::SaveDraft { draft: d } => {
                if !matches!(d.kind.as_str(), "quote" | "invoice") {
                    return bad("a draft is a quote or an invoice");
                }
                if d.lines.is_empty() {
                    return bad("add at least one line");
                }
                if d.lines.iter().any(|l| l.description.trim().is_empty()) {
                    return bad("every line needs a description");
                }
                for l in &d.lines {
                    line_amounts(l).map_err(CoreError::Invalid)?;
                }
                if let Some(r) = &d.recurrence {
                    if !RECURRENCES.contains(&r.as_str()) {
                        return bad("repeat weekly, monthly, quarterly or yearly");
                    }
                    if d.kind != "invoice" || d.next_on.is_none() {
                        return bad("a repeating invoice needs its first date");
                    }
                }
                if let (Some(i), Some(due)) = (d.issued_on, d.due_on) {
                    if due < i {
                        return bad("due date is before the issue date");
                    }
                }
                Ok(())
            }
            InvoiceCmd::RecordPayment { amount, .. } if amount.minor <= 0 => bad("a payment is more than zero"),
            _ => Ok(()),
        }
    }

    fn apply(&self, tx: &Transaction, cmd: &Command) -> Result<Outcome> {
        let mut out = Outcome::default();
        match cmd.parse::<InvoiceCmd>()? {
            InvoiceCmd::SaveProfile { profile: p } => {
                let used: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM inv_doc WHERE profile_id=?1 AND status='final')", params![p.id], |r| r.get(0))?;
                let old_cur: Option<String> = tx.query_row("SELECT currency FROM inv_profile WHERE id=?1", params![p.id], |r| r.get(0)).optional()?;
                if used && old_cur.is_some_and(|c| c != p.currency) {
                    return bad("this business has final invoices; its currency can't change");
                }
                tx.execute(
                    "INSERT INTO inv_profile(id,name,kind,address,tax_id,currency,prefix,created_at) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
                     ON CONFLICT(id) DO UPDATE SET name=excluded.name,kind=excluded.kind,address=excluded.address,tax_id=excluded.tax_id,currency=excluded.currency,prefix=excluded.prefix",
                    params![p.id, p.name.trim(), p.kind, p.address, p.tax_id, p.currency, p.prefix.trim(), now()],
                )?;
            }
            InvoiceCmd::SaveClient { client: c } => {
                let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM inv_profile WHERE id=?1)", params![c.profile_id], |r| r.get(0))?;
                if !exists {
                    return Err(CoreError::NotFound("business profile".into()));
                }
                let moved: Option<String> = tx.query_row("SELECT profile_id FROM inv_client WHERE id=?1", params![c.id], |r| r.get(0)).optional()?;
                if moved.is_some_and(|p| p != c.profile_id) {
                    return bad("a client stays with the business it was added to");
                }
                tx.execute(
                    "INSERT INTO inv_client(id,profile_id,name,email,address) VALUES(?1,?2,?3,?4,?5)
                     ON CONFLICT(id) DO UPDATE SET name=excluded.name,email=excluded.email,address=excluded.address",
                    params![c.id, c.profile_id, c.name.trim(), c.email, c.address],
                )?;
            }
            InvoiceCmd::SaveDraft { draft: d } => {
                // The client must belong to this business: own and customer records never mix.
                let client_profile: Option<String> = tx.query_row("SELECT profile_id FROM inv_client WHERE id=?1", params![d.client_id], |r| r.get(0)).optional()?;
                match client_profile {
                    None => return Err(CoreError::NotFound("client".into())),
                    Some(p) if p != d.profile_id => return bad("that client belongs to another business"),
                    _ => {}
                }
                let currency: String = tx
                    .query_row("SELECT currency FROM inv_profile WHERE id=?1", params![d.profile_id], |r| r.get(0))
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound("business profile".into()))?;
                let status = if d.recurrence.is_some() { "template" } else { "draft" };
                if let Some(old) = tx.query_row("SELECT status, kind FROM inv_doc WHERE id=?1", params![d.id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).optional()? {
                    if old.0 == "final" {
                        return bad("a final paper can't change; make a credit note");
                    }
                    if old.1 == "credit" {
                        return bad("edit a credit note from its invoice");
                    }
                }
                tx.execute(
                    "INSERT INTO inv_doc(id,profile_id,client_id,kind,status,issued_on,due_on,currency,notes,recurrence,next_on,created_at)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
                     ON CONFLICT(id) DO UPDATE SET profile_id=excluded.profile_id,client_id=excluded.client_id,kind=excluded.kind,status=excluded.status,currency=excluded.currency,
                       issued_on=excluded.issued_on,due_on=excluded.due_on,notes=excluded.notes,recurrence=excluded.recurrence,next_on=excluded.next_on",
                    params![d.id, d.profile_id, d.client_id, d.kind, status, d.issued_on.map(|x| x.to_string()), d.due_on.map(|x| x.to_string()), currency,
                        d.notes, d.recurrence, d.next_on.map(|x| x.to_string()), now()],
                )?;
                write_lines(tx, &d.id, &d.lines)?;
            }
            InvoiceCmd::DeleteDraft { id } => {
                let r = doc(tx, &id)?;
                if r.status == "final" {
                    return bad("a final paper can't be deleted; make a credit note");
                }
                tx.execute("DELETE FROM inv_line WHERE doc_id=?1", params![id])?;
                tx.execute("DELETE FROM inv_doc WHERE id=?1", params![id])?;
            }
            InvoiceCmd::Finalize { id, on, number: given } => {
                let replay = lt_core::replaying();
                let r = doc(tx, &id)?;
                if r.status != "draft" {
                    return bad(if r.status == "final" { "already final" } else { "a repeating template makes drafts; finalize those" });
                }
                let n: i64 = lines_of(tx, &id)?.len() as i64;
                if n == 0 {
                    return bad("add at least one line");
                }
                if !replay && r.kind != "credit" && r.total <= 0 {
                    return bad("the total must be more than zero");
                }
                if !replay && r.kind == "credit" {
                    let inv = r.from_doc.clone().ok_or_else(|| CoreError::Invalid("credit note without an invoice".into()))?;
                    let total: i64 = tx.query_row("SELECT total_minor FROM inv_doc WHERE id=?1", params![inv], |x| x.get(0))?;
                    let (_, credited) = settled(tx, &inv)?;
                    if credited + r.total > total {
                        return bad("credits can't add up to more than the invoice");
                    }
                }
                let (expected, next) = next_in(tx, &r.profile_id, &r.kind)?;
                let number = match given {
                    None => expected,
                    Some(n) if !replay && n != expected => return bad("another paper took that number; try again"),
                    Some(n) => n,
                };
                let taken: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM inv_doc WHERE profile_id=?1 AND kind=?2 AND number=?3)",
                    params![r.profile_id, r.kind, number],
                    |x| x.get(0),
                )?;
                if taken {
                    // Two devices finalized different papers offline with the same number. Never give
                    // one number to two papers: this one stays a draft here, and you're told.
                    out.message = Some(format!("conflict: {number} is already used on this device; make this paper final again to give it a new number"));
                    return Ok(out);
                }
                // The counter only moves forward, past whatever number was used.
                let used: i64 = number.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect::<String>().parse().unwrap_or(next);
                tx.execute(
                    "INSERT INTO inv_counter(profile_id,kind,next) VALUES(?1,?2,?3) ON CONFLICT(profile_id,kind) DO UPDATE SET next=MAX(next, excluded.next)",
                    params![r.profile_id, r.kind, used.max(next - 1) + 1],
                )?;
                tx.execute(
                    "UPDATE inv_doc SET status='final', number=?2, issued_on=COALESCE(issued_on, ?3) WHERE id=?1",
                    params![id, number, on.to_string()],
                )?;
                out.message = Some(number);
            }
            InvoiceCmd::ConvertQuote { quote_id, new_id } => {
                let q = doc(tx, &quote_id)?;
                if q.kind != "quote" {
                    return bad("only a quote converts to an invoice");
                }
                let done: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM inv_doc WHERE from_doc=?1 AND kind='invoice')", params![quote_id], |r| r.get(0))?;
                if done {
                    return bad("this quote is already an invoice");
                }
                let notes: Option<String> = tx.query_row("SELECT notes FROM inv_doc WHERE id=?1", params![quote_id], |r| r.get(0))?;
                tx.execute(
                    "INSERT INTO inv_doc(id,profile_id,client_id,kind,status,currency,notes,from_doc,created_at) VALUES(?1,?2,?3,'invoice','draft',?4,?5,?6,?7)",
                    params![new_id, q.profile_id, q.client_id, q.currency, notes, quote_id, now()],
                )?;
                let lines = lines_of(tx, &quote_id)?;
                write_lines(tx, &new_id, &lines)?;
            }
            InvoiceCmd::CreditNote { invoice_id, new_id, lines } => {
                let inv = doc(tx, &invoice_id)?;
                if inv.kind != "invoice" || inv.status != "final" {
                    return bad("credit notes are for final invoices");
                }
                let lines = match lines {
                    Some(l) if !l.is_empty() => l,
                    _ => lines_of(tx, &invoice_id)?,
                };
                tx.execute(
                    "INSERT INTO inv_doc(id,profile_id,client_id,kind,status,currency,from_doc,created_at) VALUES(?1,?2,?3,'credit','draft',?4,?5,?6)",
                    params![new_id, inv.profile_id, inv.client_id, inv.currency, invoice_id, now()],
                )?;
                let (sub, tax) = write_lines(tx, &new_id, &lines)?;
                let (_, credited) = settled(tx, &invoice_id)?;
                if sub + tax <= 0 || credited + sub + tax > inv.total {
                    return bad("a credit note is more than zero and no more than what's left of the invoice");
                }
            }
            InvoiceCmd::RecordPayment { id, doc_id, paid_on, amount, txn_id } => {
                let r = doc(tx, &doc_id)?;
                let replay = lt_core::replaying();
                if !replay && (r.kind != "invoice" || r.status != "final") {
                    return bad("payments go on final invoices");
                }
                if amount.currency.code() != r.currency {
                    return bad("payment currency differs from the invoice");
                }
                let (paid, credited) = settled(tx, &doc_id)?;
                if !replay && paid + credited + amount.minor > r.total {
                    return bad(&format!("that's more than the {} still owed", Money::from_minor(r.total - paid - credited, amount.currency)));
                }
                if let Some(t) = txn_id.as_ref().filter(|_| !replay) {
                    // The bank line must be money in, same currency, and not already used.
                    let line: Option<(i64, String)> = tx.query_row("SELECT amount_minor, currency FROM txn WHERE id=?1 AND status!='void'", params![t], |x| Ok((x.get(0)?, x.get(1)?))).optional()?;
                    match line {
                        None => return Err(CoreError::NotFound("bank line".into())),
                        Some((a, c)) if a <= 0 || c != r.currency => return bad("pick a deposit in the invoice's currency"),
                        Some((a, _)) if a < amount.minor => return bad("the payment is more than that deposit"),
                        _ => {}
                    }
                }
                tx.execute(
                    "INSERT INTO inv_payment(id,doc_id,paid_on,amount_minor,txn_id,created_at) VALUES(?1,?2,?3,?4,?5,?6)",
                    params![id, doc_id, paid_on.to_string(), amount.minor, txn_id, now()],
                )
                .map_err(|e| match e {
                    rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::ConstraintViolation => CoreError::Invalid("that bank line already pays another invoice".into()),
                    e => e.into(),
                })?;
                out.inserted = 1;
            }
            InvoiceCmd::RemovePayment { id } => {
                if tx.execute("DELETE FROM inv_payment WHERE id=?1", params![id])? == 0 {
                    return Err(CoreError::NotFound(format!("payment {id}")));
                }
            }
            InvoiceCmd::MakeRecurringDrafts { today } => {
                let due: Vec<(String, String, String)> = {
                    let mut st = tx.prepare("SELECT id, next_on, recurrence FROM inv_doc WHERE status='template' AND next_on IS NOT NULL AND next_on<=?1")?;
                    let rows = st.query_map(params![today.to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
                    rows
                };
                for (tid, next_on, rec) in due {
                    let mut day = NaiveDate::parse_from_str(&next_on, "%Y-%m-%d").map_err(|_| CoreError::Invalid("bad date".into()))?;
                    let t = doc(tx, &tid)?;
                    let lines = lines_of(tx, &tid)?;
                    let notes: Option<String> = tx.query_row("SELECT notes FROM inv_doc WHERE id=?1", params![tid], |r| r.get(0))?;
                    // Catch up, one draft per missed date, each with its own id (replays land the same).
                    // Dates more than a year back are skipped, not filled with drafts.
                    let oldest = today - chrono::Duration::days(366);
                    while day < oldest {
                        day = next_date(day, &rec).ok_or_else(|| CoreError::Invalid("bad repeat".into()))?;
                    }
                    while day <= today {
                        let new_id = format!("{tid}-{day}");
                        let made = tx.execute(
                            "INSERT OR IGNORE INTO inv_doc(id,profile_id,client_id,kind,status,issued_on,currency,notes,from_doc,created_at)
                             VALUES(?1,?2,?3,'invoice','draft',?4,?5,?6,?7,?8)",
                            params![new_id, t.profile_id, t.client_id, day.to_string(), t.currency, notes, tid, now()],
                        )?;
                        if made == 1 {
                            write_lines(tx, &new_id, &lines)?;
                            out.inserted += 1;
                        }
                        day = next_date(day, &rec).ok_or_else(|| CoreError::Invalid("bad repeat".into()))?;
                    }
                    tx.execute("UPDATE inv_doc SET next_on=?2 WHERE id=?1", params![tid, day.to_string()])?;
                }
            }
        }
        Ok(out)
    }
}

// ---------------------------------------------------------------- read side

#[derive(Debug, Clone, Serialize)]
pub struct DocSummary {
    pub id: Id,
    pub profile_id: Id,
    pub client: String,
    pub kind: String,
    pub status: String,
    pub number: Option<String>,
    pub issued_on: Option<String>,
    pub due_on: Option<String>,
    pub total: Money,
    pub paid: Money,
    pub credited: Money,
    /// What's still owed (final invoices only).
    pub owed: Money,
    /// draft, template, open, part_paid, paid, overdue, credited, quote, credit
    pub state: String,
    pub recurrence: Option<String>,
    pub next_on: Option<String>,
}

pub fn docs(v: &lt_core::Vault, profile_id: Option<&str>, today: NaiveDate) -> Result<Vec<DocSummary>> {
    let mut st = v.conn().prepare(
        "SELECT d.id,d.profile_id,c.name,d.kind,d.status,d.number,d.issued_on,d.due_on,d.total_minor,d.currency,d.recurrence,d.next_on,
                (SELECT COALESCE(SUM(amount_minor),0) FROM inv_payment p WHERE p.doc_id=d.id),
                (SELECT COALESCE(SUM(total_minor),0) FROM inv_doc x WHERE x.kind='credit' AND x.status='final' AND x.from_doc=d.id)
         FROM inv_doc d JOIN inv_client c ON c.id=d.client_id
         WHERE (?1 IS NULL OR d.profile_id=?1)
         ORDER BY CASE d.status WHEN 'draft' THEN 0 WHEN 'template' THEN 1 ELSE 2 END, COALESCE(d.issued_on, d.created_at) DESC",
    )?;
    let rows = st.query_map(params![profile_id], |r| {
        let cur = lt_core::Currency::new(&r.get::<_, String>(9)?).unwrap_or(lt_core::Currency::CAD);
        let (total, paid, credited): (i64, i64, i64) = (r.get(8)?, r.get(12)?, r.get(13)?);
        let (kind, status): (String, String) = (r.get(3)?, r.get(4)?);
        let due: Option<String> = r.get(7)?;
        let owed = if kind == "invoice" && status == "final" { (total - paid - credited).max(0) } else { 0 };
        let state = match (kind.as_str(), status.as_str()) {
            (_, "draft") => "draft",
            (_, "template") => "template",
            ("quote", _) => "quote",
            ("credit", _) => "credit",
            _ if owed == 0 && credited >= total => "credited",
            _ if owed == 0 => "paid",
            _ if due.as_deref().is_some_and(|d| d < today.to_string().as_str()) => "overdue",
            _ if paid + credited > 0 => "part_paid",
            _ => "open",
        };
        Ok(DocSummary {
            id: r.get(0)?,
            profile_id: r.get(1)?,
            client: r.get(2)?,
            kind,
            status,
            number: r.get(5)?,
            issued_on: r.get(6)?,
            due_on: due,
            total: Money::from_minor(total, cur),
            paid: Money::from_minor(paid, cur),
            credited: Money::from_minor(credited, cur),
            owed: Money::from_minor(owed, cur),
            state: state.into(),
            recurrence: r.get(10)?,
            next_on: r.get(11)?,
        })
    })?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Everything needed to show or print one paper.
pub fn paper(v: &lt_core::Vault, id: &str) -> Result<serde_json::Value> {
    use serde_json::json;
    let c = v.conn();
    let d = c
        .query_row(
            "SELECT d.kind,d.status,d.number,d.issued_on,d.due_on,d.currency,d.notes,d.subtotal_minor,d.tax_minor,d.total_minor,
                    p.name,p.address,p.tax_id,cl.name,cl.email,cl.address,d.profile_id,d.client_id,d.from_doc,d.recurrence,d.next_on
             FROM inv_doc d JOIN inv_profile p ON p.id=d.profile_id JOIN inv_client cl ON cl.id=d.client_id WHERE d.id=?1",
            params![id],
            |r| {
                Ok(json!({
                    "id": id, "kind": r.get::<_, String>(0)?, "status": r.get::<_, String>(1)?, "number": r.get::<_, Option<String>>(2)?,
                    "issued_on": r.get::<_, Option<String>>(3)?, "due_on": r.get::<_, Option<String>>(4)?, "currency": r.get::<_, String>(5)?,
                    "notes": r.get::<_, Option<String>>(6)?, "subtotal": r.get::<_, i64>(7)?, "tax": r.get::<_, i64>(8)?, "total": r.get::<_, i64>(9)?,
                    "from": { "name": r.get::<_, String>(10)?, "address": r.get::<_, Option<String>>(11)?, "tax_id": r.get::<_, Option<String>>(12)? },
                    "to": { "name": r.get::<_, String>(13)?, "email": r.get::<_, Option<String>>(14)?, "address": r.get::<_, Option<String>>(15)? },
                    "profile_id": r.get::<_, String>(16)?, "client_id": r.get::<_, String>(17)?, "from_doc": r.get::<_, Option<String>>(18)?,
                    "recurrence": r.get::<_, Option<String>>(19)?, "next_on": r.get::<_, Option<String>>(20)?,
                }))
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound(format!("invoice {id}")))?;
    let mut st = c.prepare("SELECT description,qty,unit_minor,tax_bp,net_minor,tax_minor FROM inv_line WHERE doc_id=?1 ORDER BY seq")?;
    let lines: Vec<serde_json::Value> = st
        .query_map(params![id], |r| {
            Ok(json!({ "description": r.get::<_, String>(0)?, "qty": r.get::<_, String>(1)?, "unit_minor": r.get::<_, i64>(2)?, "tax_bp": r.get::<_, i64>(3)?, "net": r.get::<_, i64>(4)?, "tax": r.get::<_, i64>(5)? }))
        })?
        .collect::<std::result::Result<_, _>>()?;
    let mut st = c.prepare("SELECT id,paid_on,amount_minor,txn_id FROM inv_payment WHERE doc_id=?1 ORDER BY paid_on")?;
    let payments: Vec<serde_json::Value> = st
        .query_map(params![id], |r| Ok(json!({ "id": r.get::<_, String>(0)?, "paid_on": r.get::<_, String>(1)?, "amount": r.get::<_, i64>(2)?, "txn_id": r.get::<_, Option<String>>(3)? })))?
        .collect::<std::result::Result<_, _>>()?;
    let credited: i64 = c.query_row(
        "SELECT COALESCE(SUM(total_minor),0) FROM inv_doc WHERE kind='credit' AND status='final' AND from_doc=?1",
        params![id],
        |r| r.get(0),
    )?;
    let mut d = d;
    if let Some(f) = d["from_doc"].as_str() {
        d["from_number"] = json!(c.query_row("SELECT number FROM inv_doc WHERE id=?1", params![f], |r| r.get::<_, Option<String>>(0)).optional()?.flatten());
    }
    d["lines"] = json!(lines);
    d["payments"] = json!(payments);
    d["credited"] = json!(credited);
    Ok(d)
}

/// Deposits that could pay `doc_id`: money in, same currency, not used, same amount as
/// what's owed (or less, for a part payment), on or after the issue date.
pub fn payment_candidates(v: &lt_core::Vault, doc_id: &str) -> Result<Vec<serde_json::Value>> {
    use serde_json::json;
    let (cur, issued, total): (String, Option<String>, i64) =
        v.conn().query_row("SELECT currency, issued_on, total_minor FROM inv_doc WHERE id=?1", params![doc_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    let mut st = v.conn().prepare(
        "SELECT t.id,t.posted_on,t.amount_minor,COALESCE(t.counterparty,t.memo,'') FROM txn t
         WHERE t.status!='void' AND t.amount_minor>0 AND t.amount_minor<=?3 AND t.currency=?1 AND t.posted_on>=COALESCE(?2,'0000')
           AND t.id NOT IN (SELECT txn_id FROM inv_payment WHERE txn_id IS NOT NULL)
         ORDER BY (t.amount_minor=?3) DESC, t.posted_on LIMIT 20",
    )?;
    let rows = st
        .query_map(params![cur, issued, total], |r| Ok(json!({ "id": r.get::<_, String>(0)?, "date": r.get::<_, String>(1)?, "amount": r.get::<_, i64>(2)?, "payee": r.get::<_, String>(3)? })))?
        .collect::<std::result::Result<_, _>>()?;
    Ok(rows)
}

/// One row per final paper, for a spreadsheet or your accountant.
pub fn export_csv(v: &lt_core::Vault, profile_id: &str, path: &std::path::Path) -> Result<usize> {
    let today = chrono::Local::now().date_naive();
    let list = docs(v, Some(profile_id), today)?;
    let mut w = csv::Writer::from_path(path).map_err(|e| CoreError::Invalid(e.to_string()))?;
    let safe = |x: &str| if x.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{x}") } else { x.to_string() };
    w.write_record(["number", "kind", "client", "issued", "due", "currency", "total", "paid", "credited", "owed", "state"]).map_err(|e| CoreError::Invalid(e.to_string()))?;
    let mut n = 0;
    for d in list.iter().filter(|d| d.status == "final") {
        let sign = if d.kind == "credit" { -1 } else { 1 };
        w.write_record([
            safe(d.number.as_deref().unwrap_or("")),
            d.kind.clone(),
            safe(&d.client),
            d.issued_on.clone().unwrap_or_default(),
            d.due_on.clone().unwrap_or_default(),
            d.total.currency.code().to_string(),
            Money::from_minor(sign * d.total.minor, d.total.currency).to_decimal().to_string(),
            d.paid.to_decimal().to_string(),
            d.credited.to_decimal().to_string(),
            d.owed.to_decimal().to_string(),
            d.state.clone(),
        ])
        .map_err(|e| CoreError::Invalid(e.to_string()))?;
        n += 1;
    }
    w.flush().map_err(|e| CoreError::Invalid(e.to_string()))?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(qty: &str, unit: i64, bp: i64) -> LineInput {
        LineInput { description: "x".into(), qty: qty.into(), unit_minor: unit, tax_bp: bp }
    }

    /// Rounding fixtures: each line rounds half away from zero, net first, then tax.
    #[test]
    fn line_rounding_fixtures() {
        let cases = [
            // qty, unit (cents), tax bp, net, tax
            ("1", 10_000, 1300, 10_000, 1_300),   // $100 + 13% HST
            ("1.5", 1_999, 1300, 2_999, 390),     // 29.985 -> 29.99; 3.8987 -> 3.90
            ("3", 333, 1300, 999, 130),           // 1.2987 -> 1.30
            ("0.25", 2, 0, 1, 0),                 // half a cent rounds up
            ("2", 25, 500, 50, 3),                // 2.5 cents GST -> 3
            ("-1", 1_000, 1300, -1_000, -130),    // a discount line rounds away from zero too
            ("7.5", 8_500, 1300, 63_750, 8_288),  // 82.875 -> 82.88
        ];
        for (q, u, bp, net, tax) in cases {
            assert_eq!(line_amounts(&l(q, u, bp)).unwrap(), (net, tax), "{q} x {u} @ {bp}");
        }
        assert!(line_amounts(&l("abc", 1, 0)).is_err());
        assert!(line_amounts(&l("0", 1, 0)).is_err());
        assert!(line_amounts(&l("1", 1, 20_000)).is_err());
    }
}
