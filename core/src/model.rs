//! Shapes every feature shares: ids, dates, accounts and categories.

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::money::{Currency, Money};

pub type Id = String;

pub fn new_id() -> Id {
    uuid::Uuid::new_v4().to_string()
}

pub fn parse_date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s.get(..10).unwrap_or(s), "%Y-%m-%d").unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    Chequing,
    Savings,
    CreditCard,
    Cash,
    Loan,
    Mortgage,
    LineOfCredit,
    Investment,
    Tfsa,
    Rrsp,
    Fhsa,
    OtherAsset,
    OtherLiability,
}

impl AccountKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Chequing => "chequing",
            Self::Savings => "savings",
            Self::CreditCard => "credit_card",
            Self::Cash => "cash",
            Self::Loan => "loan",
            Self::Mortgage => "mortgage",
            Self::LineOfCredit => "line_of_credit",
            Self::Investment => "investment",
            Self::Tfsa => "tfsa",
            Self::Rrsp => "rrsp",
            Self::Fhsa => "fhsa",
            Self::OtherAsset => "other_asset",
            Self::OtherLiability => "other_liability",
        }
    }

    pub fn parse(s: &str) -> AccountKind {
        serde_json::from_value(serde_json::Value::String(s.to_string())).unwrap_or(AccountKind::OtherAsset)
    }

    pub fn is_liability(&self) -> bool {
        matches!(self, Self::CreditCard | Self::Loan | Self::Mortgage | Self::LineOfCredit | Self::OtherLiability)
    }

    pub fn is_cash(&self) -> bool {
        matches!(self, Self::Chequing | Self::Savings | Self::Cash)
    }

    pub fn is_investment(&self) -> bool {
        matches!(self, Self::Investment | Self::Tfsa | Self::Rrsp | Self::Fhsa)
    }

    pub fn is_registered(&self) -> bool {
        matches!(self, Self::Tfsa | Self::Rrsp | Self::Fhsa)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: Id,
    pub name: String,
    pub institution: Option<String>,
    pub kind: AccountKind,
    pub currency: Currency,
    pub opening: Money,
    pub opening_date: NaiveDate,
}
