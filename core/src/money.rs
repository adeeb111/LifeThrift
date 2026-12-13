//! Money is an integer count of minor units (cents) plus an explicit currency.
//! Binary floating point never touches a ledger amount.

use rust_decimal::prelude::*;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

use crate::error::{CoreError, Result};

/// ISO 4217 code. Exponent = number of minor-unit digits.
/// Written as its code ("CAD"); older vault data wrote three numbers, which still reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Currency([u8; 3]);

impl Serialize for Currency {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(self.code())
    }
}

impl<'de> Deserialize<'de> for Currency {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct V;
        impl<'de> serde::de::Visitor<'de> for V {
            type Value = Currency;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a three-letter currency code")
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> std::result::Result<Currency, E> {
                Currency::new(v).map_err(E::custom)
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut a: A) -> std::result::Result<Currency, A::Error> {
                let mut b = [0u8; 3];
                for x in b.iter_mut() {
                    *x = a.next_element()?.ok_or_else(|| serde::de::Error::custom("short currency"))?;
                }
                Currency::new(std::str::from_utf8(&b).map_err(serde::de::Error::custom)?).map_err(serde::de::Error::custom)
            }
        }
        d.deserialize_any(V)
    }
}

impl Currency {
    pub const CAD: Currency = Currency(*b"CAD");
    pub const USD: Currency = Currency(*b"USD");
    pub const BDT: Currency = Currency(*b"BDT");

    pub fn new(code: &str) -> Result<Self> {
        let up = code.trim().to_ascii_uppercase();
        let b = up.as_bytes();
        if b.len() != 3 || !b.iter().all(|c| c.is_ascii_uppercase()) {
            return Err(CoreError::Invalid(format!("bad currency code '{code}'")));
        }
        Ok(Currency([b[0], b[1], b[2]]))
    }

    pub fn code(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or("XXX")
    }

    /// Minor-unit digits. Defaults to 2; the known exceptions are listed.
    pub fn exponent(&self) -> u32 {
        match self.code() {
            "JPY" | "KRW" | "VND" | "CLP" | "ISK" | "XOF" | "XAF" => 0,
            "BHD" | "KWD" | "OMR" | "JOD" | "TND" | "IQD" | "LYD" => 3,
            _ => 2,
        }
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// How to round when a value lands between minor units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Rounding {
    /// Banker's rounding (half to even). Default for conversions.
    #[default]
    HalfEven,
    /// Half away from zero (common on receipts and tax).
    HalfUp,
}

impl Rounding {
    fn strategy(self) -> RoundingStrategy {
        match self {
            Rounding::HalfEven => RoundingStrategy::MidpointNearestEven,
            Rounding::HalfUp => RoundingStrategy::MidpointAwayFromZero,
        }
    }
}

/// Largest single amount accepted from text or a decimal, in currency units (one trillion).
pub const MAX_UNITS: i64 = 1_000_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Money {
    pub minor: i64,
    pub currency: Currency,
}

impl Money {
    pub fn from_minor(minor: i64, currency: Currency) -> Self {
        Money { minor, currency }
    }

    pub fn zero(currency: Currency) -> Self {
        Money { minor: 0, currency }
    }

    /// Parse "1,234.56", "-12.30", "(12.30)", "$12.30". Rejects more decimals than the currency allows.
    pub fn parse(text: &str, currency: Currency) -> Result<Self> {
        let mut s = text.trim().to_string();
        let mut neg = false;
        if s.starts_with('(') && s.ends_with(')') {
            neg = true;
            s = s[1..s.len() - 1].to_string();
        }
        s.retain(|c| !matches!(c, ',' | '$' | ' ' | '\u{a0}' | '₹' | '৳' | '£' | '€' | '¥'));
        for sym in ["RS.", "RS", "TK.", "TK", "INR", "BDT", "GBP", "EUR", "USD", "CAD"] {
            // Compared on the original string: upper-casing can change byte lengths ("ſ" -> "S").
            if s.get(..sym.len()).is_some_and(|p| p.eq_ignore_ascii_case(sym)) {
                // "USD 12.00" read as CAD would be a wrong amount, not a parse.
                if sym.len() == 3 && sym != currency.code() {
                    return Err(CoreError::Invalid(format!("'{text}' is in {sym}, not {}", currency.code())));
                }
                s = s[sym.len()..].to_string();
            }
        }
        for code in [currency.code()] {
            s = s.replace(code, "");
        }
        if let Some(rest) = s.strip_prefix('-') {
            neg = !neg;
            s = rest.to_string();
        }
        if s.ends_with('-') {
            neg = !neg;
            s.pop();
        }
        if s.is_empty() {
            return Err(CoreError::Invalid(format!("empty amount '{text}'")));
        }
        let d = Decimal::from_str(&s).map_err(|_| CoreError::Invalid(format!("bad amount '{text}'")))?;
        if d.scale() > currency.exponent() {
            return Err(CoreError::Invalid(format!(
                "'{text}' has more decimals than {currency} allows"
            )));
        }
        let d = if neg { -d } else { d };
        Self::from_decimal(d, currency, Rounding::HalfEven)
    }

    pub fn from_decimal(d: Decimal, currency: Currency, rounding: Rounding) -> Result<Self> {
        let exp = currency.exponent();
        // No single amount is anywhere near a trillion: anything past it is a misread or a hostile
        // file. The ceiling also keeps `* 10^exp` from overflowing Decimal (a panic) and keeps
        // every amount far from i64::MIN, so neg() and abs() can't overflow.
        if d.abs() > Decimal::from(MAX_UNITS) {
            return Err(CoreError::Invalid("amount out of range".into()));
        }
        let scaled = d
            .round_dp_with_strategy(exp, rounding.strategy())
            .checked_mul(Decimal::from(10i64.pow(exp)))
            .ok_or_else(|| CoreError::Invalid("amount out of range".into()))?;
        let minor = scaled
            .to_i64()
            .ok_or_else(|| CoreError::Invalid("amount out of range".into()))?;
        Ok(Money { minor, currency })
    }

    pub fn to_decimal(&self) -> Decimal {
        Decimal::new(self.minor, self.currency.exponent())
    }

    fn same(&self, other: &Money) -> Result<()> {
        if self.currency != other.currency {
            return Err(CoreError::CurrencyMismatch(self.currency, other.currency));
        }
        Ok(())
    }

    pub fn checked_add(&self, other: Money) -> Result<Money> {
        self.same(&other)?;
        self.minor
            .checked_add(other.minor)
            .map(|m| Money::from_minor(m, self.currency))
            .ok_or(CoreError::Overflow)
    }

    pub fn checked_sub(&self, other: Money) -> Result<Money> {
        self.same(&other)?;
        self.minor
            .checked_sub(other.minor)
            .map(|m| Money::from_minor(m, self.currency))
            .ok_or(CoreError::Overflow)
    }

    /// Saturates at i64::MAX for i64::MIN (unreachable from parse/from_decimal, which cap amounts).
    pub fn neg(&self) -> Money {
        Money::from_minor(self.minor.checked_neg().unwrap_or(i64::MAX), self.currency)
    }

    /// Saturates at i64::MAX for i64::MIN (unreachable from parse/from_decimal, which cap amounts).
    pub fn abs(&self) -> Money {
        Money::from_minor(self.minor.checked_abs().unwrap_or(i64::MAX), self.currency)
    }

    pub fn is_negative(&self) -> bool {
        self.minor < 0
    }

    /// Multiply by a decimal factor (quantity, percentage) with explicit rounding.
    pub fn mul(&self, factor: Decimal, rounding: Rounding) -> Result<Money> {
        Money::from_decimal(self.to_decimal().checked_mul(factor).ok_or(CoreError::Overflow)?, self.currency, rounding)
    }

    /// Split into weighted shares; remainder cents go to the largest shares first,
    /// so the parts always sum exactly to the original.
    pub fn allocate(&self, weights: &[u32]) -> Result<Vec<Money>> {
        let total: u64 = weights.iter().map(|w| *w as u64).sum();
        if total == 0 {
            return Err(CoreError::Invalid("weights sum to zero".into()));
        }
        let sign = if self.minor < 0 { -1i64 } else { 1 };
        let amount = self.minor.unsigned_abs() as u128;
        let mut parts: Vec<i64> = weights
            .iter()
            .map(|w| (amount * *w as u128 / total as u128) as i64)
            .collect();
        let mut remainder = amount as i64 - parts.iter().sum::<i64>();
        let mut order: Vec<usize> = (0..weights.len()).collect();
        order.sort_by(|a, b| weights[*b].cmp(&weights[*a]).then(a.cmp(b)));
        let mut i = 0;
        while remainder > 0 {
            let idx = order[i % order.len()];
            if weights[idx] > 0 {
                parts[idx] += 1;
                remainder -= 1;
            }
            i += 1;
        }
        Ok(parts
            .into_iter()
            .map(|p| Money::from_minor(p * sign, self.currency))
            .collect())
    }

    /// Convert with an explicit rate dated by the caller.
    pub fn convert(&self, rate: &FxRate, rounding: Rounding) -> Result<Money> {
        if rate.from != self.currency {
            return Err(CoreError::CurrencyMismatch(self.currency, rate.from));
        }
        Money::from_decimal(self.to_decimal().checked_mul(rate.rate).ok_or(CoreError::Overflow)?, rate.to, rounding)
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.to_decimal(), self.currency)
    }
}

/// A conversion rate is always tied to a date and a source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FxRate {
    pub from: Currency,
    pub to: Currency,
    pub rate: Decimal,
    pub as_of: chrono::NaiveDate,
    pub source: String,
}

/// The newest usable rate from `from` to `to` on or before `on`: a stored rate, its
/// inverse, or a cross through CAD (Bank of Canada rates are all X→CAD), so a
/// non-CAD main currency still converts.
pub fn find_rate(rates: &[FxRate], from: Currency, to: Currency, on: chrono::NaiveDate) -> Option<FxRate> {
    let one = |a: Currency, b: Currency| -> Option<(Decimal, chrono::NaiveDate)> {
        if a == b {
            return Some((Decimal::ONE, on));
        }
        let direct = rates.iter().filter(|r| r.from == a && r.to == b && r.as_of <= on).max_by_key(|r| r.as_of).map(|r| (r.rate, r.as_of));
        let inverse = rates
            .iter()
            .filter(|r| r.from == b && r.to == a && r.as_of <= on && !r.rate.is_zero())
            .max_by_key(|r| r.as_of)
            .map(|r| (Decimal::ONE / r.rate, r.as_of));
        match (direct, inverse) {
            (Some(d), Some(i)) => Some(if i.1 > d.1 { i } else { d }),
            (d, i) => d.or(i),
        }
    };
    let (rate, as_of) = one(from, to).or_else(|| {
        let (a, da) = one(from, Currency::CAD)?;
        let (b, db) = one(Currency::CAD, to)?;
        Some((a * b, da.min(db)))
    })?;
    Some(FxRate { from, to, rate, as_of, source: "derived".into() })
}

/// Sum a list in one currency; empty list returns zero in `currency`.
pub fn sum(items: impl IntoIterator<Item = Money>, currency: Currency) -> Result<Money> {
    items
        .into_iter()
        .try_fold(Money::zero(currency), |acc, m| acc.checked_add(m))
}

#[cfg(test)]
mod currency_serde {
    use super::*;
    #[test]
    fn written_as_code_and_old_form_still_reads() {
        let m = Money::from_minor(5, Currency::CAD);
        assert_eq!(serde_json::to_string(&m).unwrap(), r#"{"minor":5,"currency":"CAD"}"#);
        let old: Money = serde_json::from_str(r#"{"minor":5,"currency":[67,65,68]}"#).unwrap();
        assert_eq!(old, m);
        assert!(serde_json::from_str::<Currency>(r#""ca""#).is_err());
    }
    #[test]
    fn parse_odd_prefixes() {
        assert!(Money::parse("rſ12", Currency::CAD).is_err()); // no panic
        assert!(Money::parse("USD 12.00", Currency::CAD).is_err());
        assert_eq!(Money::parse("CAD 12.00", Currency::CAD).unwrap().minor, 1200);
        assert_eq!(Money::parse("usd12", Currency::USD).unwrap().minor, 1200);
    }
}
