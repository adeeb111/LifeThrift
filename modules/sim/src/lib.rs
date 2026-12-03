//! Life simulator. Every input is an explicit assumption; outputs are ranges, not predictions.

pub mod retire;
pub mod store;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Assumptions {
    /// Yearly, e.g. 0.025 = 2.5%.
    pub inflation: f64,
    /// Low / mid / high yearly returns after fees.
    pub returns: [f64; 3],
}

impl Default for Assumptions {
    fn default() -> Self {
        Assumptions { inflation: 0.02, returns: [0.02, 0.05, 0.07] }
    }
}

#[derive(Debug, Serialize)]
pub struct Range {
    pub low: i64,
    pub mid: i64,
    pub high: i64,
}

/// How many months savings last if income stops. Expenses grow with inflation.
pub fn job_loss_runway(savings_minor: i64, monthly_expenses_minor: i64, monthly_other_income_minor: i64, a: &Assumptions) -> u32 {
    let mut cash = savings_minor as f64;
    let mut spend = monthly_expenses_minor as f64;
    let infl = (1.0 + a.inflation).powf(1.0 / 12.0);
    for m in 0..600u32 {
        cash -= spend - monthly_other_income_minor as f64;
        if cash < 0.0 {
            return m;
        }
        spend *= infl;
    }
    600
}

/// Future value of regular contributions over `years`, in today's dollars, for each return case.
pub fn grow(start_minor: i64, monthly_contribution_minor: i64, years: u32, a: &Assumptions) -> Range {
    let run = |r: f64| -> i64 {
        let mr = (1.0 + r).powf(1.0 / 12.0) - 1.0;
        let mut v = start_minor as f64;
        for _ in 0..years * 12 {
            v = v * (1.0 + mr) + monthly_contribution_minor as f64;
        }
        (v / (1.0 + a.inflation).powi(years as i32)).round() as i64
    };
    Range { low: run(a.returns[0]), mid: run(a.returns[1]), high: run(a.returns[2]) }
}

/// Can a purchase be afforded while keeping an emergency buffer? Returns months to save if not.
pub fn affordability(price_minor: i64, cash_minor: i64, buffer_months: u32, monthly_expenses_minor: i64, monthly_surplus_minor: i64) -> Option<u32> {
    let keep = buffer_months as i64 * monthly_expenses_minor;
    let free = cash_minor - keep;
    if free >= price_minor {
        return Some(0);
    }
    if monthly_surplus_minor <= 0 {
        return None;
    }
    Some(((price_minor - free) as f64 / monthly_surplus_minor as f64).ceil() as u32)
}

/// Rent after `years` of yearly increases at `pct` (Ontario guideline or your lease).
pub fn rent_after(rent_minor: i64, pct: f64, years: u32) -> i64 {
    (rent_minor as f64 * (1.0 + pct).powi(years as i32)).round() as i64
}

/// Portfolio after a market drop of `drop` (0.3 = -30%) and months to recover at mid return.
pub fn market_stress(value_minor: i64, drop: f64, a: &Assumptions) -> (i64, u32) {
    let after = (value_minor as f64 * (1.0 - drop)).round() as i64;
    let mr = (1.0 + a.returns[1]).powf(1.0 / 12.0) - 1.0;
    let mut v = after as f64;
    let mut m = 0;
    while v < value_minor as f64 && m < 600 {
        v *= 1.0 + mr;
        m += 1;
    }
    (after, m)
}
