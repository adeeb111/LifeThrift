//! LifeThrift core. Knows nothing about any feature.
//!
//! - Amounts are integer minor units with an explicit currency. No floats in the ledger.
//! - Features (modules/*) plug in through `Feature` and own their tables and commands.
//! - Every write goes through `Vault::execute(Command)` and leaves an audit event.
//! - Every feature can be switched off.

pub mod core_feature;
pub mod error;
pub mod feature;
pub mod model;
pub mod money;
pub mod vault;

pub use core_feature::CoreCmd;
pub use error::{CoreError, Result};
pub use feature::{Command, ConflictRow, Feature, Outcome};
pub use model::{new_id, parse_date, Account, AccountKind, Id};
pub use money::{find_rate, Currency, FxRate, Money, Rounding};
pub use vault::{event_device, event_time, replaying, AuditEvent, FeatureInfo, Vault};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Shared test helper: build a fresh in-memory vault with the given features.
pub fn test_vault(features: Vec<std::sync::Arc<dyn Feature>>) -> Vault {
    Vault::open_in_memory("test-device", features).expect("vault")
}
