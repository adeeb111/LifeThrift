//! Canadian tax helpers: TFSA/RRSP/FHSA contribution room with over-contribution
//! warnings, and a tax-year checklist (slips, gains, deductions, deadlines).
//! Canada only for now; other countries get their own module later.
//! Not tax advice: every screen says where the starting numbers come from.

pub mod limits;
pub mod room;
pub mod calc;
pub mod tips;
pub mod year;

use chrono::NaiveDate;
use lt_core::{Command, CoreError, Feature, Id, Money, Outcome, Result};
use rusqlite::{params, Transaction};
use serde::{Deserialize, Serialize};

pub const KEY: &str = "tax";
pub const PLANS: [&str; 3] = ["tfsa", "rrsp", "fhsa"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Flow {
    pub id: Id,
    pub plan: String,
    pub on: NaiveDate,
    /// Always positive; `kind` says which way it went.
    pub amount: Money,
    /// contribution, withdrawal, transfer_in (e.g. RRSP to FHSA), qualifying_withdrawal (FHSA home purchase)
    pub kind: String,
    pub txn_id: Option<Id>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum TaxCmd {
    /// Room on Jan 1 of `year` as CRA shows it (TFSA), the deduction limit for
    /// `year` from the notice (RRSP, with its unused contributions), or FHSA
    /// participation room for `year`.
    SetRoom { plan: String, year: i32, room: Money, #[serde(default)] unused: Option<Money>, source: String },
    AddFlow { flow: Flow },
    RemoveFlow { id: Id },
    /// "That bank line isn't a contribution."
    IgnoreTxn { txn_id: Id },
    /// fhsa_opened, tfsa_eligible_since, rrsp_income:{year}, rrsp_pa:{year},
    /// province, return:{year} (JSON of the return inputs the person typed from slips)
    SetSetting { key: String, value: String },
    MarkSlip { year: i32, slip: String, issuer: String, received: bool, #[serde(default)] amount: Option<Money> },
}

impl TaxCmd {
    pub fn into_command(self) -> Command {
        Command::new(KEY, &self).expect("serializable")
    }
}

fn bad<T>(m: &str) -> Result<T> {
    Err(CoreError::Invalid(m.into()))
}

const SETTING_KEYS: [&str; 8] = ["fhsa_opened", "tfsa_eligible_since", "rrsp_income:", "rrsp_pa:", "province", "slips:", "return:", "filed:"];
const FLOW_KINDS: [&str; 4] = ["contribution", "withdrawal", "transfer_in", "qualifying_withdrawal"];

pub struct TaxFeature;

impl Feature for TaxFeature {
    fn key(&self) -> &'static str {
        KEY
    }
    fn label(&self) -> &'static str {
        "Tax"
    }
    fn icon(&self) -> &'static str {
        "receipt"
    }
    fn depends_on(&self) -> &'static [&'static str] {
        &["money"]
    }
    fn migrations(&self) -> &'static [(u32, &'static str)] {
        &[(1, include_str!("../schema/001.sql"))]
    }

    fn validate(&self, cmd: &Command) -> Result<()> {
        match cmd.parse::<TaxCmd>()? {
            TaxCmd::SetRoom { plan, year, room, unused, source } => {
                if !PLANS.contains(&plan.as_str()) {
                    return bad("plan must be tfsa, rrsp or fhsa");
                }
                if !(2009..=2100).contains(&year) {
                    return bad("year out of range");
                }
                if room.currency.code() != "CAD" || unused.is_some_and(|u| u.currency.code() != "CAD" || u.minor < 0) {
                    return bad("room is in Canadian dollars");
                }
                if !["noa", "cra", "estimate"].contains(&source.as_str()) {
                    return bad("source must be noa, cra or estimate");
                }
                Ok(())
            }
            TaxCmd::AddFlow { flow } => {
                if !PLANS.contains(&flow.plan.as_str()) || !FLOW_KINDS.contains(&flow.kind.as_str()) {
                    return bad("unknown plan or kind");
                }
                if flow.amount.minor <= 0 || flow.amount.currency.code() != "CAD" {
                    return bad("amount must be a positive CAD amount");
                }
                Ok(())
            }
            TaxCmd::SetSetting { key, value } => {
                if !SETTING_KEYS.iter().any(|k| if k.ends_with(':') { key.starts_with(k) } else { key == *k }) {
                    return bad("unknown setting");
                }
                if value.len() > 8_000 {
                    return bad("value too long");
                }
                Ok(())
            }
            TaxCmd::MarkSlip { slip, issuer, .. } if slip.trim().is_empty() || issuer.len() > 120 => bad("slip needs a name"),
            _ => Ok(()),
        }
    }

    fn apply(&self, tx: &Transaction, cmd: &Command) -> Result<Outcome> {
        let now = chrono::Utc::now().to_rfc3339();
        match cmd.parse::<TaxCmd>()? {
            TaxCmd::SetRoom { plan, year, room, unused, source } => {
                tx.execute(
                    "INSERT INTO tax_room(plan,year,room_minor,unused_minor,source,entered_at) VALUES(?1,?2,?3,?4,?5,?6)
                     ON CONFLICT(plan,year) DO UPDATE SET room_minor=excluded.room_minor,unused_minor=excluded.unused_minor,source=excluded.source,entered_at=excluded.entered_at",
                    params![plan, year, room.minor, unused.map(|u| u.minor).unwrap_or(0), source, now],
                )?;
            }
            TaxCmd::AddFlow { flow: f } => {
                tx.execute(
                    "INSERT INTO tax_flow(id,plan,flow_on,amount_minor,kind,txn_id,note) VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT DO NOTHING",
                    params![f.id, f.plan, f.on.to_string(), f.amount.minor, f.kind, f.txn_id, f.note],
                )?;
            }
            TaxCmd::RemoveFlow { id } => {
                tx.execute("DELETE FROM tax_flow WHERE id=?1", params![id])?;
            }
            TaxCmd::IgnoreTxn { txn_id } => {
                tx.execute("INSERT OR IGNORE INTO tax_flow_ignored(txn_id) VALUES(?1)", params![txn_id])?;
            }
            TaxCmd::SetSetting { key, value } => {
                tx.execute("INSERT INTO tax_setting(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, value])?;
            }
            TaxCmd::MarkSlip { year, slip, issuer, received, amount } => {
                tx.execute(
                    "INSERT INTO tax_slip(year,slip,issuer,received,amount_minor) VALUES(?1,?2,?3,?4,?5)
                     ON CONFLICT(year,slip,issuer) DO UPDATE SET received=excluded.received,amount_minor=COALESCE(excluded.amount_minor,tax_slip.amount_minor)",
                    params![year, slip, issuer, received, amount.map(|a| a.minor)],
                )?;
            }
        }
        Ok(Outcome::default())
    }
}

pub(crate) fn setting(v: &lt_core::Vault, key: &str) -> Option<String> {
    v.conn().query_row("SELECT value FROM tax_setting WHERE key=?1", [key], |r| r.get(0)).ok()
}
