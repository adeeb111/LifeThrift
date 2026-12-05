//! Federal + Ontario personal return estimate. Plain integer cents, every step
//! listed so the person can follow it against their own return. Other
//! provinces come later; until then the result says it's federal-only.
//!
//! Only tax years with published numbers are worked out (2025 and 2026);
//! any other year is refused (`year_supported: false`, no figures).
//!
//! Sources (checked 2026-12-05):
//! - CRA, "Indexation adjustment for personal income tax and benefit amounts"
//!   (canada.ca): 2025 and 2026 federal brackets, BPA min/max, Canada employment
//!   amount, medical expense 3% ceiling.
//! - Finance Canada: lowest rate 15% -> 14% from July 1, 2025, so 14.5% for 2025
//!   (brackets and non-refundable credits) and 14% from 2026.
//! - Ontario Ministry of Finance, Taxation Transparency Report 2025 (budget.ontario.ca):
//!   2025 BPA 12,747, tax reduction 294, LIFT 875 / 32,500 at 5%, medical 2,885.
//! - Ontario 2025 brackets 52,886 / 105,775 / 150,000 / 220,000 and surtax 5,710 / 7,307:
//!   CRA Form ON428 (2025), as tabulated by KPMG and Raymond Chabot Grant Thornton.
//! - 2026 figures: CRA indexation table above; Ontario 2026 budget tables.
//! Not tax advice. Left out: foreign tax credit, spouse/age/tuition/disability/pension
//! amounts and carry-forwards.

use serde::{Deserialize, Serialize};

/// What the person types from their slips (all in cents, CAD).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReturnInput {
    pub year: i32,
    pub province: String,
    /// T4 box 14
    pub employment: i64,
    /// T4 box 22 (plus any instalments)
    pub tax_paid: i64,
    /// T4 box 16 / 16A / 18
    pub cpp: i64,
    pub cpp2: i64,
    pub ei: i64,
    /// T4 box 44
    pub union_dues: i64,
    pub interest: i64,
    /// Actual (not grossed-up) amounts from T5/T3.
    pub eligible_dividends: i64,
    pub other_dividends: i64,
    /// Net realized capital gain for the year (losses negative).
    pub capital_gains: i64,
    pub other_income: i64,
    pub rrsp: i64,
    pub fhsa: i64,
    pub childcare: i64,
    pub donations: i64,
    pub medical: i64,
    pub first_home: bool,
    /// Spouse's net income (LIFT phases out on family income too).
    pub spouse_net_income: i64,
    /// Children 18 or under (Ontario tax reduction, $544 each in 2025).
    pub children: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub label: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReturnResult {
    pub year: i32,
    /// The year whose tables were used (same as `year` when supported, else 0).
    pub tables_year: i32,
    /// False: LifeThrift has no published numbers for this year, so nothing was worked out.
    pub year_supported: bool,
    pub province_supported: bool,
    pub total_income: i64,
    pub net_income: i64,
    pub taxable_income: i64,
    pub federal_tax: i64,
    pub provincial_tax: i64,
    pub health_premium: i64,
    pub total_tax: i64,
    pub paid: i64,
    /// Positive = refund, negative = you owe.
    pub refund: i64,
    /// Combined rate on the next dollar of ordinary income, basis points.
    pub marginal_bp: i64,
    pub average_bp: i64,
    pub lines: Vec<Line>,
}

struct Fed {
    /// Rate for non-refundable credits (the lowest bracket rate), basis points.
    credit_bp: i64,
    brackets: [(i64, i64); 5],
    bpa_max: i64,
    bpa_min: i64,
    employment_amount: i64,
    medical_floor: i64,
    home_buyers: i64,
}
struct On {
    brackets: [(i64, i64); 5],
    bpa: i64,
    medical_floor: i64,
    surtax: [(i64, i64); 2],
    reduction_basic: i64,
    reduction_child: i64,
    lift_max: i64,
    lift_threshold: i64,
}

const D: i64 = 100; // dollars -> cents

/// Tax years with published numbers. Anything else is refused.
pub const SUPPORTED_YEARS: [i32; 2] = [2025, 2026];
pub const TABLES_YEAR: i32 = 2026;

/// Federal medical expense threshold cap for the year, in cents.
pub fn medical_floor(year: i32) -> i64 {
    fed(year).medical_floor
}

pub fn year_supported(year: i32) -> bool {
    SUPPORTED_YEARS.contains(&year)
}

fn fed(year: i32) -> Fed {
    match year {
        2025 => Fed {
            credit_bp: 1450,
            brackets: [(57_375 * D, 1450), (114_750 * D, 2050), (177_882 * D, 2600), (253_414 * D, 2900), (i64::MAX, 3300)],
            bpa_max: 16_129 * D,
            bpa_min: 14_538 * D,
            employment_amount: 1_471 * D,
            medical_floor: 2_834 * D,
            home_buyers: 10_000 * D,
        },
        _ => Fed {
            credit_bp: 1400,
            brackets: [(58_523 * D, 1400), (117_045 * D, 2050), (181_440 * D, 2600), (258_482 * D, 2900), (i64::MAX, 3300)],
            bpa_max: 16_452 * D,
            bpa_min: 14_829 * D,
            employment_amount: 1_501 * D,
            medical_floor: 2_890 * D,
            home_buyers: 10_000 * D,
        },
    }
}
fn on(year: i32) -> On {
    match year {
        2025 => On {
            brackets: [(52_886 * D, 505), (105_775 * D, 915), (150_000 * D, 1116), (220_000 * D, 1216), (i64::MAX, 1316)],
            bpa: 12_747 * D,
            medical_floor: 2_885 * D,
            surtax: [(5_710 * D, 2000), (7_307 * D, 3600)],
            reduction_basic: 294 * D,
            reduction_child: 544 * D,
            lift_max: 875 * D,
            lift_threshold: 32_500 * D,
        },
        _ => On {
            brackets: [(53_891 * D, 505), (107_785 * D, 915), (150_000 * D, 1116), (220_000 * D, 1216), (i64::MAX, 1316)],
            bpa: 12_989 * D,
            medical_floor: 2_940 * D,
            surtax: [(5_818 * D, 2000), (7_446 * D, 3600)],
            reduction_basic: 300 * D,
            reduction_child: 554 * D,
            lift_max: 875 * D,
            lift_threshold: 32_500 * D,
        },
    }
}

fn pct(x: i64, bp: i64) -> i64 {
    ((x as i128 * bp as i128 + 5_000) / 10_000) as i64
}

fn bracket_tax(income: i64, b: &[(i64, i64)]) -> i64 {
    let (mut tax, mut lo) = (0, 0);
    for &(hi, bp) in b {
        if income <= lo {
            break;
        }
        tax += pct(income.min(hi) - lo, bp);
        lo = hi;
    }
    tax
}

/// Ontario Health Premium (not indexed).
fn health_premium(t: i64) -> i64 {
    let d = |x: i64| x * D;
    if t <= d(20_000) {
        0
    } else if t <= d(36_000) {
        pct(t - d(20_000), 600).min(d(300))
    } else if t <= d(48_000) {
        (d(300) + pct(t - d(36_000), 600)).min(d(450))
    } else if t <= d(72_000) {
        (d(450) + pct(t - d(48_000), 2500)).min(d(600))
    } else if t <= d(200_000) {
        (d(600) + pct(t - d(72_000), 2500)).min(d(750))
    } else {
        (d(750) + pct(t - d(200_000), 2500)).min(d(900))
    }
}

/// Federal + provincial rate per slice of income, for the "buckets" picture.
/// (Surtax and credits left out: this shows how brackets work, not the total.)
pub fn combined_brackets(year: i32, province: &str) -> Vec<(i64, i64)> {
    let f = fed(year);
    let o = on(year);
    let ontario = province.is_empty() || province.eq_ignore_ascii_case("ON");
    let mut cuts: Vec<i64> = f.brackets.iter().map(|b| b.0).collect();
    if ontario {
        cuts.extend(o.brackets.iter().map(|b| b.0));
    }
    cuts.sort();
    cuts.dedup();
    let rate = |b: &[(i64, i64)], x: i64| b.iter().find(|(hi, _)| x <= *hi).map(|r| r.1).unwrap_or(0);
    cuts.into_iter()
        .map(|hi| {
            let probe = if hi == i64::MAX { 10_000_000 * D } else { hi };
            (hi, rate(&f.brackets, probe) + if ontario { rate(&o.brackets, probe) } else { 0 })
        })
        .collect()
}

pub fn estimate(i: &ReturnInput) -> ReturnResult {
    let mut r = run(i);
    // Marginal rate: what $100 more of ordinary income costs.
    let mut more = i.clone();
    more.other_income += 100 * D;
    let r2 = run(&more);
    // Extra tax in cents on 10,000 extra cents is already basis points.
    r.marginal_bp = r2.total_tax - r.total_tax;
    r
}

fn run(i: &ReturnInput) -> ReturnResult {
    if !year_supported(i.year) {
        return ReturnResult {
            year: i.year, tables_year: 0, year_supported: false, province_supported: false,
            total_income: 0, net_income: 0, taxable_income: 0, federal_tax: 0, provincial_tax: 0, health_premium: 0,
            total_tax: 0, paid: i.tax_paid, refund: 0, marginal_bp: 0, average_bp: 0, lines: vec![],
        };
    }
    let mut lines = vec![];
    let mut line = |l: &str, a: i64| {
        if a != 0 {
            lines.push(Line { label: l.into(), amount: a });
        }
    };
    let f = fed(i.year);
    let o = on(i.year);
    let ontario = i.province.is_empty() || i.province.eq_ignore_ascii_case("ON");

    // Income
    let el_gross = i.eligible_dividends + pct(i.eligible_dividends, 3800);
    let ot_gross = i.other_dividends + pct(i.other_dividends, 1500);
    let taxable_gain = i.capital_gains.max(0) / 2;
    let total_income = i.employment + i.interest + el_gross + ot_gross + taxable_gain + i.other_income;
    line("Employment income", i.employment);
    line("Interest", i.interest);
    line("Dividends (grossed up)", el_gross + ot_gross);
    line("Taxable capital gains (50%)", taxable_gain);
    line("Other income", i.other_income);

    // Deductions
    // 1 of the 5.95 points is the enhanced part: a deduction, not a credit.
    let cpp_enhanced = i.cpp * 100 / 595;
    let deductions = i.rrsp + i.fhsa + i.union_dues + i.childcare + cpp_enhanced + i.cpp2;
    line("RRSP deduction", -i.rrsp);
    line("FHSA deduction", -i.fhsa);
    line("Union dues", -i.union_dues);
    line("Child care", -i.childcare);
    line("Enhanced CPP / CPP2", -(cpp_enhanced + i.cpp2));
    let net = (total_income - deductions).max(0);
    let taxable = net;

    // Federal
    // Basic personal amount shrinks from the 29% bracket to the 33% bracket.
    let (lo, hi) = (f.brackets[2].0, f.brackets[3].0);
    let bpa = if net <= lo {
        f.bpa_max
    } else if net >= hi {
        f.bpa_min
    } else {
        f.bpa_max - (f.bpa_max - f.bpa_min) * (net - lo) / (hi - lo)
    };
    let cpp_base = i.cpp - cpp_enhanced;
    let medical = (i.medical - pct(net, 300).min(f.medical_floor)).max(0);
    let emp = f.employment_amount.min(i.employment);
    let hb = if i.first_home { f.home_buyers } else { 0 };
    let nr = pct(bpa + cpp_base + i.ei + emp + medical + hb, f.credit_bp);
    let don_low = i.donations.min(200 * D);
    let don_high = i.donations - don_low;
    let top_part = don_high.min((taxable - hi).max(0));
    let don_credit = pct(don_low, f.credit_bp) + pct(top_part, 3300) + pct(don_high - top_part, 2900);
    let fed_dtc = pct(el_gross, 1502) + pct(ot_gross, 903);
    // Top-Up Tax Credit (2025-2030): credit amounts above the first bracket's top still get 15%.
    let topup = if (2025..=2030).contains(&i.year) {
        let base = bpa + cpp_base + i.ei + emp + medical + hb;
        pct((base - f.brackets[0].0).max(0), 1500 - f.credit_bp)
    } else {
        0
    };
    line("Top-up tax credit", -topup);
    let fed_tax = (bracket_tax(taxable, &f.brackets) - nr - topup - don_credit - fed_dtc).max(0);

    // Ontario
    let (mut prov, mut hp) = (0, 0);
    if ontario {
        let medical_on = (i.medical - pct(net, 300).min(o.medical_floor)).max(0);
        let nr_on = pct(o.bpa + cpp_base + i.ei + medical_on, 505);
        let don_on = pct(don_low, 505) + pct(don_high, 1116);
        let basic = (bracket_tax(taxable, &o.brackets) - nr_on - don_on).max(0);
        let surtax = pct((basic - o.surtax[0].0).max(0), o.surtax[0].1) + pct((basic - o.surtax[1].0).max(0), o.surtax[1].1);
        // 2.9863% on non-eligible: in millionths for the extra digits.
        let dtc_on = pct(el_gross, 1000) + ((ot_gross as i128 * 29_863 + 500_000) / 1_000_000) as i64;
        let mut t = (basic + surtax - dtc_on).max(0);
        let reduction = (2 * (o.reduction_basic + o.reduction_child * i.children as i64) - t).max(0).min(t);
        t -= reduction;
        // LIFT shrinks by 5% of whichever is larger: your net income over $32,500, or family net income over $65,000.
        let over = (net - o.lift_threshold).max(net + i.spouse_net_income - 2 * o.lift_threshold).max(0);
        let lift = (pct(i.employment, 505).min(o.lift_max) - pct(over, 500)).max(0).min(t);
        t -= lift;
        prov = t;
        hp = health_premium(taxable);
    }
    let total = fed_tax + prov + hp;
    ReturnResult {
        year: i.year,
        tables_year: i.year,
        year_supported: true,
        province_supported: ontario,
        total_income,
        net_income: net,
        taxable_income: taxable,
        federal_tax: fed_tax,
        provincial_tax: prov,
        health_premium: hp,
        total_tax: total,
        paid: i.tax_paid,
        refund: i.tax_paid - total,
        marginal_bp: 0,
        average_bp: if total_income > 0 { total * 10_000 / total_income } else { 0 },
        lines,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sixty_k_salary_ontario() {
        // $60,000 salary, max-ish CPP/EI for that income, nothing else.
        let i = ReturnInput { year: 2026, province: "ON".into(), employment: 60_000 * D, cpp: 3_362_25, ei: 978_00, ..Default::default() };
        let r = estimate(&i);
        // Federal bracket tax: 58,523*14% + 1,477*20.5% ≈ 8,496; credits lower it.
        assert!(r.federal_tax > 4_500 * D && r.federal_tax < 6_500 * D, "{}", r.federal_tax);
        assert!(r.provincial_tax > 1_500 * D && r.provincial_tax < 3_500 * D);
        assert_eq!(r.health_premium, 600 * D);
        // Marginal around 29.65% (20.5 + 9.15) for this income.
        assert!((2900..=3100).contains(&r.marginal_bp), "{}", r.marginal_bp);
    }
    // ---- 2025, checked against published figures (see sources at the top) ----

    #[test]
    fn federal_2025_bracket_tax_matches_published_table() {
        let b = fed(2025).brackets;
        // PwC / MoneySense: tax at the top of each bracket.
        assert_eq!(bracket_tax(57_375 * D, &b), 8_319_38);
        assert_eq!((bracket_tax(114_750 * D, &b) + 50) / D, 20_081);
        assert_eq!((bracket_tax(177_882 * D, &b) + 50) / D, 36_496);
    }

    #[test]
    fn ontario_2025_bracket_and_surtax_start() {
        let o = on(2025);
        // RCGT: $2,671 on the first $52,886.
        assert_eq!((bracket_tax(52_886 * D, &o.brackets) + 50) / D, 2_671);
        // Sun Life / TaxTips: with only the basic personal amount, surtax starts at $93,132.
        let basic = |inc: i64| bracket_tax(inc * D, &o.brackets) - pct(o.bpa, 505);
        assert!((basic(93_132) - o.surtax[0].0).abs() <= D, "{}", basic(93_132));
    }

    #[test]
    fn combined_2025_marginal_rates_match_published_table() {
        // RCGT Ontario 2025 marginal rates on ordinary income: 29.65% from $57,376 to $93,137,
        // 31.48% from $93,138 to $105,775 (surtax).
        let at = |inc: i64| estimate(&ReturnInput { year: 2025, province: "ON".into(), other_income: inc * D, ..Default::default() }).marginal_bp;
        assert!((2964..=2966).contains(&at(80_000)), "{}", at(80_000));
        assert!((3147..=3149).contains(&at(100_000)), "{}", at(100_000));
    }

    #[test]
    fn unsupported_years_are_refused() {
        for y in [2024, 2027] {
            let r = estimate(&ReturnInput { year: y, province: "ON".into(), employment: 60_000 * D, ..Default::default() });
            assert!(!r.year_supported);
            assert_eq!((r.total_tax, r.tables_year), (0, 0));
        }
        assert!(estimate(&ReturnInput { year: 2025, employment: 60_000 * D, ..Default::default() }).year_supported);
    }

    #[test]
    fn rrsp_lowers_tax_by_marginal_rate() {
        let base = ReturnInput { year: 2026, province: "ON".into(), employment: 90_000 * D, ..Default::default() };
        let mut with = base.clone();
        with.rrsp = 1_000 * D;
        let saved = estimate(&base).total_tax - estimate(&with).total_tax;
        assert!((290 * D..=320 * D).contains(&saved), "{saved}");
    }
}

#[cfg(test)]
mod review_fixes {
    use super::*;

    #[test]
    fn lift_phases_out_on_family_income_and_children_raise_the_reduction() {
        let me = ReturnInput { year: 2026, province: "ON".into(), employment: 30_000 * D, ..Default::default() };
        let alone = estimate(&me);
        let with_spouse = estimate(&ReturnInput { spouse_net_income: 60_000 * D, ..me.clone() });
        // Family $90k is $25k over $65k: 5% = $1,250, more than the $875 LIFT.
        assert!(with_spouse.provincial_tax > alone.provincial_tax);
        let kids = estimate(&ReturnInput { year: 2026, province: "ON".into(), employment: 22_000 * D, children: 2, ..Default::default() });
        let none = estimate(&ReturnInput { year: 2026, province: "ON".into(), employment: 22_000 * D, ..Default::default() });
        assert!(kids.provincial_tax <= none.provincial_tax);
    }

    #[test]
    fn top_up_credit_only_when_credits_pass_the_first_bracket() {
        let ordinary = estimate(&ReturnInput { year: 2026, province: "ON".into(), employment: 60_000 * D, ..Default::default() });
        assert!(!ordinary.lines.iter().any(|l| l.label == "Top-up tax credit"));
        let big_medical = estimate(&ReturnInput { year: 2026, province: "ON".into(), employment: 60_000 * D, medical: 50_000 * D, ..Default::default() });
        let t = big_medical.lines.iter().find(|l| l.label == "Top-up tax credit").unwrap().amount;
        // Credit base ≈ 16,452 + 1,501 + (50,000 − 1,800) ≈ 66,153, over 58,523 by ≈ 7,630; 1% ≈ $76.
        assert!((-90 * D..=-60 * D).contains(&t), "{t}");
    }
}
