//! Retirement goal in today's dollars (inflation taken out), month by month:
//! save until retirement, then spend down with CPP and OAS from 65.
//! Three return cases so the answer is a range, not a promise.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RetireInput {
    pub age: u32,
    pub retire_age: u32,
    pub life_age: u32,
    /// Everything put aside for the future (savings, TFSA/RRSP/FHSA, investments).
    pub saved_now: i64,
    pub monthly_saving: i64,
    /// Monthly spending in retirement, in today's dollars.
    pub spend: i64,
    pub cpp: i64,
    pub oas: i64,
    pub inflation: f64,
    pub returns: [f64; 3],
}

#[derive(Debug, Serialize)]
pub struct Point {
    pub age: u32,
    pub low: i64,
    pub mid: i64,
    pub high: i64,
}

#[derive(Debug, Serialize)]
pub struct RetirePlan {
    pub years_to_go: u32,
    /// What you need on the day you retire (middle case), today's dollars.
    pub need: i64,
    /// What you'll likely have then.
    pub have: [i64; 3],
    pub on_track_pct: i64,
    /// Monthly saving that would close the gap (middle case).
    pub monthly_needed: i64,
    /// Age the money runs out, if before `life_age`.
    pub runs_out: [Option<u32>; 3],
    /// Yearly balances for the chart.
    pub path: Vec<Point>,
    /// Retirement spending covered by CPP+OAS, percent.
    pub pensions_cover_pct: i64,
}

fn real_monthly(ret: f64, infl: f64) -> f64 {
    ((1.0 + ret) / (1.0 + infl)).powf(1.0 / 12.0) - 1.0
}

/// Balance by year of age under one return.
fn run(i: &RetireInput, ret: f64) -> (Vec<i64>, Option<u32>) {
    let r = real_monthly(ret, i.inflation);
    let mut bal = i.saved_now as f64;
    let mut out = vec![bal as i64];
    let mut runs_out = None;
    for age in i.age..i.life_age {
        for _ in 0..12 {
            bal *= 1.0 + r;
            if age < i.retire_age {
                bal += i.monthly_saving as f64;
            } else {
                let pensions = if age >= 65 { (i.cpp + i.oas) as f64 } else { 0.0 };
                bal -= (i.spend as f64 - pensions).max(0.0);
            }
        }
        if bal < 0.0 && runs_out.is_none() {
            runs_out = Some(age + 1);
        }
        out.push(bal.max(0.0) as i64);
    }
    (out, runs_out)
}

pub fn plan(i: &RetireInput) -> RetirePlan {
    let n_years = i.retire_age.saturating_sub(i.age);
    let rm = real_monthly(i.returns[1], i.inflation);
    // Need at retirement = today's value of every month's shortfall until `life_age`.
    let mut need = 0.0;
    let mut disc = 1.0;
    for age in i.retire_age..i.life_age {
        for _ in 0..12 {
            disc /= 1.0 + rm;
            let pensions = if age >= 65 { (i.cpp + i.oas) as f64 } else { 0.0 };
            need += (i.spend as f64 - pensions).max(0.0) * disc;
        }
    }
    let runs: Vec<(Vec<i64>, Option<u32>)> = i.returns.iter().map(|r| run(i, *r)).collect();
    let at = |k: usize| runs[k].0.get(n_years as usize).copied().unwrap_or(0);
    let have = [at(0), at(1), at(2)];
    let n = (n_years * 12) as f64;
    let grow = (1.0 + rm).powf(n);
    let fv_now = i.saved_now as f64 * grow;
    let annuity = if rm.abs() < 1e-9 { n } else { (grow - 1.0) / rm };
    let monthly_needed = if annuity > 0.0 { ((need - fv_now) / annuity).max(0.0) } else { 0.0 };
    let path = (0..runs[1].0.len())
        .map(|k| Point { age: i.age + k as u32, low: runs[0].0[k], mid: runs[1].0[k], high: runs[2].0[k] })
        .collect();
    RetirePlan {
        years_to_go: n_years,
        need: need as i64,
        have,
        on_track_pct: if need > 0.0 { ((have[1] as f64 / need) * 100.0).round() as i64 } else { 100 },
        monthly_needed: monthly_needed as i64,
        runs_out: [runs[0].1, runs[1].1, runs[2].1],
        path,
        pensions_cover_pct: if i.spend > 0 { ((i.cpp + i.oas) * 100 / i.spend).min(100) } else { 0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn more_saving_means_more_on_track() {
        let base = RetireInput { age: 35, retire_age: 65, life_age: 95, saved_now: 50_000_00, monthly_saving: 500_00, spend: 4_000_00, cpp: 900_00, oas: 700_00, inflation: 0.02, returns: [0.02, 0.05, 0.07] };
        let a = plan(&base);
        let b = plan(&RetireInput { monthly_saving: 1_500_00, ..base.clone() });
        assert!(b.on_track_pct > a.on_track_pct);
        assert!(a.have[0] <= a.have[1] && a.have[1] <= a.have[2]);
        assert_eq!(a.path.first().unwrap().age, 35);
    }

    fn base() -> RetireInput {
        RetireInput { age: 35, retire_age: 65, life_age: 95, saved_now: 50_000_00, monthly_saving: 800_00, spend: 4_000_00, cpp: 900_00, oas: 700_00, inflation: 0.02, returns: [0.02, 0.05, 0.07] }
    }

    #[test]
    fn chance_is_repeatable_and_moves_the_right_way() {
        let a = chance(&base(), &[], 0.12, 1000);
        assert_eq!(a.success_pct, chance(&base(), &[], 0.12, 1000).success_pct, "same inputs, same answer");
        let more = chance(&RetireInput { monthly_saving: 1_500_00, ..base() }, &[], 0.12, 1000);
        assert!(more.success_pct > a.success_pct);
        let cost = Event { kind: "home".into(), label: "Home".into(), at_age: 40, one_time: 100_000_00, monthly: 0, years: 0 };
        let less = chance(&base(), &[cost], 0.12, 1000);
        assert!(less.success_pct < a.success_pct);
        assert!((0..=100).contains(&a.success_pct));
    }

    #[test]
    fn fan_is_ordered_and_starts_at_today() {
        let c = chance(&base(), &[], 0.12, 500);
        assert_eq!(c.fan.first().unwrap().age, 35);
        assert_eq!(c.fan.first().unwrap().p50, 50_000_00);
        assert!(c.fan.iter().all(|b| b.p10 <= b.p50 && b.p50 <= b.p90));
    }

    #[test]
    fn no_volatility_matches_the_simple_plan() {
        // With zero swings every trial is the middle path, so it either always works or never does.
        let c = chance(&base(), &[], 0.0, 50);
        assert!(c.success_pct == 0 || c.success_pct == 100);
        assert_eq!(c.success_pct == 100, plan(&base()).on_track_pct >= 100);
    }
}

/// A life event that changes the plan: one-time cost (or windfall, negative),
/// and/or a monthly change to saving for some years.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    /// home, baby, car, trip, sabbatical, wedding, inheritance, custom
    pub kind: String,
    pub label: String,
    pub at_age: u32,
    /// Taken from savings at that age (today's dollars, cents). Negative = money in.
    #[serde(default)]
    pub one_time: i64,
    /// Added to (or, negative, taken from) monthly saving from that age.
    #[serde(default)]
    pub monthly: i64,
    /// How long the monthly change lasts. 0 = until retirement.
    #[serde(default)]
    pub years: u32,
}

#[derive(Debug, Serialize)]
pub struct Band {
    pub age: u32,
    pub p10: i64,
    pub p50: i64,
    pub p90: i64,
}

#[derive(Debug, Serialize)]
pub struct Chance {
    /// Share of simulated lifetimes where the money lasts to `life_age`.
    pub success_pct: i64,
    pub trials: usize,
    pub fan: Vec<Band>,
    /// Median age the money runs out in the failing trials.
    pub fail_age: Option<u32>,
}

/// Small, seeded random source so the same inputs always give the same answer.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Standard normal (Box-Muller).
    fn normal(&mut self) -> f64 {
        let (u1, u2) = (self.next().max(1e-12), self.next());
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

fn year_flows(i: &RetireInput, events: &[Event], age: u32) -> (f64, f64) {
    let mut one = 0.0;
    let mut monthly = 0.0;
    for e in events {
        if e.at_age == age {
            one += e.one_time as f64;
        }
        let end = if e.years == 0 { i.retire_age } else { e.at_age + e.years };
        if age >= e.at_age && age < end {
            monthly += e.monthly as f64;
        }
    }
    (one, monthly)
}

/// Plain path (middle return) with events, for drawing a scenario line.
pub fn path_with(i: &RetireInput, events: &[Event]) -> Vec<i64> {
    let r = real_monthly(i.returns[1], i.inflation);
    let mut bal = i.saved_now as f64;
    let mut out = vec![bal as i64];
    for age in i.age..i.life_age {
        let (one, extra) = year_flows(i, events, age);
        bal -= one;
        for _ in 0..12 {
            bal *= 1.0 + r;
            if age < i.retire_age {
                bal += i.monthly_saving as f64 + extra;
            } else {
                let pensions = if age >= 65 { (i.cpp + i.oas) as f64 } else { 0.0 };
                bal -= (i.spend as f64 - pensions).max(0.0) - extra;
            }
        }
        out.push(bal.max(0.0) as i64);
    }
    out
}

/// Monte Carlo: each year's return drawn log-normally around the middle return
/// with the given volatility (yearly). 1,000 lifetimes; fan = 10th/50th/90th percentiles.
pub fn chance(i: &RetireInput, events: &[Event], volatility: f64, trials: usize) -> Chance {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ (i.saved_now as u64).wrapping_mul(31) ^ i.monthly_saving as u64);
    let years = (i.life_age - i.age) as usize;
    let mut by_year: Vec<Vec<i64>> = vec![Vec::with_capacity(trials); years + 1];
    let (mut ok, mut fails) = (0usize, vec![]);
    let mean = i.returns[1];
    for _ in 0..trials {
        let mut bal = i.saved_now as f64;
        by_year[0].push(bal as i64);
        let mut failed_at = None;
        for (k, age) in (i.age..i.life_age).enumerate() {
            // Log-normal: the middle (median) year matches your middle return,
            // so the fan's centre lines up with the simple plan.
            let yr = ((1.0 + mean).ln() + volatility * rng.normal()).exp() - 1.0;
            let rm = ((1.0 + yr) / (1.0 + i.inflation)).powf(1.0 / 12.0) - 1.0;
            let (one, extra) = year_flows(i, events, age);
            bal -= one;
            for _ in 0..12 {
                bal *= 1.0 + rm;
                if age < i.retire_age {
                    bal += i.monthly_saving as f64 + extra;
                } else {
                    let pensions = if age >= 65 { (i.cpp + i.oas) as f64 } else { 0.0 };
                    bal -= (i.spend as f64 - pensions).max(0.0) - extra;
                }
            }
            if bal < 0.0 && failed_at.is_none() {
                failed_at = Some(age + 1);
            }
            by_year[k + 1].push(bal.max(0.0) as i64);
        }
        match failed_at {
            None => ok += 1,
            Some(a) => fails.push(a),
        }
    }
    let pick = |v: &mut Vec<i64>, p: f64| -> i64 {
        v.sort_unstable();
        v[((v.len() - 1) as f64 * p) as usize]
    };
    let fan = by_year
        .iter_mut()
        .enumerate()
        .map(|(k, v)| Band { age: i.age + k as u32, p10: pick(v, 0.10), p50: pick(v, 0.50), p90: pick(v, 0.90) })
        .collect();
    fails.sort_unstable();
    Chance { success_pct: (ok * 100 / trials.max(1)) as i64, trials, fan, fail_age: fails.get(fails.len() / 2).copied() }
}
