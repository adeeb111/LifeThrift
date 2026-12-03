use crate::money::Currency;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("invalid: {0}")]
    Invalid(String),
    #[error("currency mismatch: {0} vs {1}")]
    CurrencyMismatch(Currency, Currency),
    #[error("arithmetic overflow")]
    Overflow,
    #[error("not found: {0}")]
    NotFound(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("module '{0}' is switched off")]
    ModuleOff(String),
    #[error("vault locked or wrong key")]
    Locked,
    #[error("database: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, CoreError>;
