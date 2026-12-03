//! Published CRA limits. Checked against canada.ca on 2026-12-02.
//! A year that isn't listed hasn't been announced: callers must say so,
//! never guess.

use chrono::{Datelike, Duration, NaiveDate, Weekday};

/// TFSA dollar limit (whole dollars). 2027's $7,500 was announced Nov 2026.
pub fn tfsa_limit(year: i32) -> Option<i64> {
    Some(match year {
        2009..=2012 => 5_000,
        2013 | 2014 => 5_500,
        2015 => 10_000,
        2016..=2018 => 5_500,
        2019..=2022 => 6_000,
        2023 => 6_500,
        2024..=2026 => 7_000,
        2027 => 7_500,
        _ => return None,
    })
}

/// RRSP dollar limit (whole dollars). Set a year ahead from the prior year's
/// money-purchase limit, so 2028 is already known.
pub fn rrsp_limit(year: i32) -> Option<i64> {
    Some(match year {
        2018 => 26_230,
        2019 => 26_500,
        2020 => 27_230,
        2021 => 27_830,
        2022 => 29_210,
        2023 => 30_780,
        2024 => 31_560,
        2025 => 32_490,
        2026 => 33_810,
        2027 => 35_390,
        2028 => 36_390,
        _ => return None,
    })
}

/// FHSA: fixed in the Income Tax Act, not indexed. First year was 2023.
pub const FHSA_ANNUAL: i64 = 8_000;
pub const FHSA_LIFETIME: i64 = 40_000;
pub const FHSA_CARRY_MAX: i64 = 8_000;
pub const FHSA_FIRST_YEAR: i32 = 2023;

/// RRSP over-contributions up to this much aren't penalised (but aren't deductible).
pub const RRSP_BUFFER: i64 = 2_000;

/// Each plan charges 1% a month on the highest excess in that month.
pub const PENALTY_PER_MONTH_BP: i64 = 100;

/// Contributions until this day count for `tax_year`: the 60th day after
/// the year ends, moved to Monday if it lands on a weekend.
pub fn rrsp_deadline(tax_year: i32) -> NaiveDate {
    let mut d = NaiveDate::from_ymd_opt(tax_year + 1, 1, 1).expect("valid") + Duration::days(59);
    while matches!(d.weekday(), Weekday::Sat | Weekday::Sun) {
        d += Duration::days(1);
    }
    d
}

/// The day after the deadline: RRSP flows from here on count against the
/// next deduction limit on the notice.
pub fn rrsp_cutoff_after(tax_year: i32) -> NaiveDate {
    rrsp_deadline(tax_year) + Duration::days(1)
}

/// Personal return due date (April 30, or the next business day).
pub fn filing_deadline(tax_year: i32) -> NaiveDate {
    let mut d = NaiveDate::from_ymd_opt(tax_year + 1, 4, 30).expect("valid");
    while matches!(d.weekday(), Weekday::Sat | Weekday::Sun) {
        d += Duration::days(1);
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tfsa_total_since_2009_matches_cra() {
        let total: i64 = (2009..=2026).filter_map(tfsa_limit).sum();
        assert_eq!(total, 109_000);
        assert_eq!(total + tfsa_limit(2027).unwrap(), 116_500);
        assert_eq!(tfsa_limit(2028), None);
    }
    #[test]
    fn rrsp_deadlines() {
        assert_eq!(rrsp_deadline(2025), NaiveDate::from_ymd_opt(2026, 3, 2).unwrap());
        assert_eq!(rrsp_deadline(2026), NaiveDate::from_ymd_opt(2027, 3, 1).unwrap());
        assert_eq!(rrsp_deadline(2027), NaiveDate::from_ymd_opt(2028, 2, 29).unwrap());
    }
}
