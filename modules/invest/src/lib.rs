//! Investments and stock watchers. Tracking only: nothing here can place a trade.

pub mod calc;
pub mod watch;

use chrono::NaiveDate;
use lt_core::core_feature::account_currency;
use lt_core::{Command, CoreError, Currency, Feature, Id, Money, Outcome, Result};
use rusqlite::{params, Transaction};
use serde::{Deserialize, Serialize};

pub use calc::*;
pub use watch::*;

pub const KEY: &str = "invest";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradeAction {
    Buy,
    Sell,
    Dividend,
    Reinvest,
    Split,
    ReturnOfCapital,
    Fee,
}

impl TradeAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
            Self::Dividend => "dividend",
            Self::Reinvest => "reinvest",
            Self::Split => "split",
            Self::ReturnOfCapital => "return_of_capital",
            Self::Fee => "fee",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trade {
    pub id: Id,
    pub account_id: Id,
    pub security_id: Id,
    pub traded_on: NaiveDate,
    pub action: TradeAction,
    /// Decimal string. For a split, the ratio ("4" = 4-for-1).
    pub quantity: String,
    pub price: Money,
    pub fees: Money,
    /// Rate to CAD on the trade date, decimal string (needed for Canadian ACB).
    pub fx_rate: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum InvestCmd {
    AddSecurity { id: Id, symbol: String, exchange: String, name: Option<String>, currency: Currency },
    RecordTrade { trade: Trade },
    /// `change_bp`: day change in basis points, if the service gave one.
    RecordQuote { security_id: Id, quoted_at: String, price: Money, source: String, change_bp: Option<i64> },
    UpdateSecurityInfo { security_id: Id, name: Option<String>, year_low: Option<Money>, year_high: Option<Money> },
    AddWatch { id: Id, security_id: Id, note: Option<String> },
    SetWatchNote { id: Id, note: Option<String> },
    MoveWatch { id: Id, position: i64 },
    RemoveWatch { id: Id },
    RecordSecurityEvent { id: Id, security_id: Id, kind: String, on_date: NaiveDate, detail: Option<String>, source: String },
    /// Replace the whole target mix: (symbol, basis points). Must add to 100%.
    SetTargets { targets: Vec<(String, i64)> },
}

impl InvestCmd {
    pub fn into_command(self) -> Command {
        Command::new(KEY, &self).expect("serializable")
    }
}

pub struct InvestFeature;

fn bad<T>(m: &str) -> Result<T> {
    Err(CoreError::Invalid(m.into()))
}

fn valid_symbol(s: &str) -> bool {
    !s.is_empty() && s.len() <= 20 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '^' | '.' | '=' | '-'))
}

impl Feature for InvestFeature {
    fn key(&self) -> &'static str {
        KEY
    }
    fn label(&self) -> &'static str {
        "Investments"
    }
    fn icon(&self) -> &'static str {
        "trending-up"
    }
    fn migrations(&self) -> &'static [(u32, &'static str)] {
        &[(1, include_str!("../schema/001.sql")), (2, include_str!("../schema/002.sql"))]
    }

    fn validate(&self, cmd: &Command) -> Result<()> {
        match cmd.parse::<InvestCmd>()? {
            InvestCmd::AddSecurity { symbol, .. } if !valid_symbol(&symbol) => bad("symbol looks wrong"),
            InvestCmd::RecordTrade { trade } => {
                let q: rust_decimal::Decimal = trade.quantity.parse().map_err(|_| CoreError::Invalid("quantity must be a number".into()))?;
                if q <= rust_decimal::Decimal::ZERO {
                    return bad("quantity must be above zero");
                }
                if let Some(r) = &trade.fx_rate {
                    r.parse::<rust_decimal::Decimal>().map_err(|_| CoreError::Invalid("FX rate must be a number".into()))?;
                }
                if trade.fees.currency != trade.price.currency {
                    return bad("fees and price must be in the same currency");
                }
                Ok(())
            }
            InvestCmd::RecordQuote { price, .. } if price.minor <= 0 => bad("price must be above zero"),
            InvestCmd::SetTargets { targets } => {
                if targets.iter().any(|(_, bp)| !(0..=10_000).contains(bp)) || (!targets.is_empty() && targets.iter().map(|t| t.1).sum::<i64>() != 10_000) {
                    return bad("targets must add up to 100%");
                }
                Ok(())
            }
            InvestCmd::RecordSecurityEvent { kind, .. } if !["earnings", "dividend", "split"].contains(&kind.as_str()) => bad("unknown event kind"),
            _ => Ok(()),
        }
    }

    fn apply(&self, tx: &Transaction, cmd: &Command) -> Result<Outcome> {
        let mut out = Outcome::default();
        match cmd.parse::<InvestCmd>()? {
            InvestCmd::AddSecurity { id, symbol, exchange, name, currency } => {
                out.inserted = tx.execute(
                    "INSERT INTO security(id,symbol,exchange,name,currency) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(symbol,exchange) DO NOTHING",
                    params![id, symbol.to_uppercase(), exchange.to_uppercase(), name, currency.code()],
                )?;
            }
            InvestCmd::RecordTrade { trade: t } => {
                account_currency(tx, &t.account_id)?;
                out.inserted = tx.execute(
                    "INSERT INTO trade(id,account_id,security_id,traded_on,action,quantity,price_minor,fees_minor,currency,fx_rate)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10) ON CONFLICT(id) DO NOTHING",
                    params![t.id, t.account_id, t.security_id, t.traded_on.to_string(), t.action.as_str(), t.quantity, t.price.minor, t.fees.minor, t.price.currency.code(), t.fx_rate],
                )?;
            }
            InvestCmd::RecordQuote { security_id, quoted_at, price, source, change_bp } => {
                tx.execute(
                    "INSERT OR REPLACE INTO quote(security_id,quoted_at,price_minor,currency,source,change_bp) VALUES(?1,?2,?3,?4,?5,?6)",
                    params![security_id, quoted_at, price.minor, price.currency.code(), source, change_bp],
                )?;
            }
            InvestCmd::UpdateSecurityInfo { security_id, name, year_low, year_high } => {
                tx.execute(
                    "UPDATE security SET name=COALESCE(?2,name), year_low_minor=COALESCE(?3,year_low_minor), year_high_minor=COALESCE(?4,year_high_minor), info_at=?5 WHERE id=?1",
                    params![security_id, name, year_low.map(|m| m.minor), year_high.map(|m| m.minor), chrono::Utc::now().to_rfc3339()],
                )?;
            }
            InvestCmd::AddWatch { id, security_id, note } => {
                out.inserted = tx.execute(
                    "INSERT INTO watch_item(id,security_id,note,position,added_at) VALUES(?1,?2,?3,(SELECT COALESCE(MAX(position),0)+1 FROM watch_item),?4)
                     ON CONFLICT(security_id) DO NOTHING",
                    params![id, security_id, note, chrono::Utc::now().to_rfc3339()],
                )?;
                if out.inserted == 0 {
                    out.message = Some("already watching".into());
                }
            }
            InvestCmd::SetWatchNote { id, note } => {
                tx.execute("UPDATE watch_item SET note=?2 WHERE id=?1", params![id, note])?;
            }
            InvestCmd::MoveWatch { id, position } => {
                tx.execute("UPDATE watch_item SET position=?2 WHERE id=?1", params![id, position])?;
            }
            InvestCmd::SetTargets { targets } => {
                tx.execute("DELETE FROM alloc_target", [])?;
                for (sym, bp) in targets {
                    tx.execute("INSERT OR REPLACE INTO alloc_target(symbol,pct_bp) VALUES(?1,?2)", params![sym, bp])?;
                }
            }
            InvestCmd::RemoveWatch { id } => {
                tx.execute("DELETE FROM watch_item WHERE id=?1", params![id])?;
            }
            InvestCmd::RecordSecurityEvent { id, security_id, kind, on_date, detail, source } => {
                tx.execute(
                    "INSERT INTO security_event(id,security_id,kind,on_date,detail,source) VALUES(?1,?2,?3,?4,?5,?6)
                     ON CONFLICT(security_id,kind,on_date) DO UPDATE SET detail=excluded.detail, source=excluded.source",
                    params![id, security_id, kind, on_date.to_string(), detail, source],
                )?;
            }
        }
        Ok(out)
    }
}
