//! "How to get more back": offline checks over your own numbers, each with a
//! dollar estimate from running the return twice (with and without the change).

use crate::calc::estimate;
use crate::room::PlanRoom;
use crate::year::TaxYear;
use chrono::NaiveDate;
use lt_core::{Currency, Money};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Tip {
    pub id: String,
    pub icon: String,
    pub title: String,
    pub detail: String,
    /// Estimated extra refund (or tax avoided), when we can put a number on it.
    pub value: Option<Money>,
    pub urgent: bool,
}

fn cad(m: i64) -> Money {
    Money::from_minor(m, Currency::CAD)
}

fn dollars(m: i64) -> String {
    let d = m / 100;
    let s = d.abs().to_string();
    let mut out = String::new();
    for (n, ch) in s.chars().enumerate() {
        if n > 0 && (s.len() - n) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{}${out}", if d < 0 { "-" } else { "" })
}

pub fn tips(ty: &TaxYear, rooms: &[PlanRoom], unrealized_losses: i64, today: NaiveDate) -> Vec<Tip> {
    let mut out = vec![];
    let base = estimate(&ty.input).total_tax;
    let saves = |f: &dyn Fn(&mut crate::calc::ReturnInput)| {
        let mut i = ty.input.clone();
        f(&mut i);
        base - estimate(&i).total_tax
    };
    let room = |p: &str| rooms.iter().find(|r| r.plan == p);

    for r in rooms.iter().filter(|r| r.over_by.minor > 0) {
        out.push(Tip {
            id: format!("{}_over", r.plan),
            icon: "alert".into(),
            title: format!("{} over by {}", r.plan.to_uppercase(), dollars(r.over_by.minor)),
            detail: format!("Costs about {} a month until you withdraw it or new room arrives.", dollars(r.penalty_per_month.minor)),
            value: Some(r.penalty_per_month),
            urgent: true,
        });
    }
    // Room tips only for the return the money would actually count on.
    let this_year = ty.year == chrono::Datelike::year(&today);
    if let Some(r) = room("rrsp").filter(|r| r.set_up && r.available.minor > 0 && r.deadline_for == Some(ty.year)) {
        let deadline = r.deadline.unwrap_or(ty.rrsp_deadline);
        if today <= deadline {
            let all = r.available.minor;
            let per_k = saves(&|i| i.rrsp += 1_000 * 100);
            let full = saves(&|i| i.rrsp += all);
            out.push(Tip {
                id: "rrsp_room".into(),
                icon: "piggy".into(),
                title: format!("RRSP: {} back if you use your room", dollars(full)),
                detail: format!("{} of room. Each $1,000 → about {} back. Counts for {} if in by {}.", dollars(all), dollars(per_k), r.deadline_for.unwrap_or(ty.year), deadline.format("%b %-d")),
                value: Some(cad(full)),
                urgent: (deadline - today).num_days() <= 45,
            });
        }
    }
    if let Some(r) = room("fhsa").filter(|r| this_year && r.set_up && r.available.minor > 0) {
        let amt = r.available.minor;
        let v = saves(&|i| i.fhsa += amt);
        out.push(Tip {
            id: "fhsa_room".into(),
            icon: "home".into(),
            title: format!("FHSA: about {} back", dollars(v)),
            detail: format!("{} of room left this calendar year (Dec 31). Unused room carries over, up to $8,000.", dollars(amt)),
            value: Some(cad(v)),
            urgent: false,
        });
    }
    let i = &ty.input;
    if i.donations > 0 && i.donations < 200 * 100 {
        out.push(Tip {
            id: "donations_pool".into(),
            icon: "gift".into(),
            title: "Pool donations past $200".into(),
            detail: "Above $200 the credit more than doubles. Claim the household's on one return, or save them up: receipts can be claimed up to 5 years later.".into(),
            value: None,
            urgent: false,
        });
    }
    let floor = (ty.estimate.net_income * 3 / 100).min(crate::calc::medical_floor(ty.year));
    if i.medical > 0 && i.medical < floor {
        out.push(Tip {
            id: "medical_floor".into(),
            icon: "health".into(),
            title: format!("Medical: {} short of the threshold", dollars(floor - i.medical)),
            detail: "The lower-income spouse usually gets more from the family's medical bills. You can also pick any 12 months ending this year.".into(),
            value: None,
            urgent: false,
        });
    }
    if let Some(t) = room("tfsa").filter(|r| this_year && r.set_up && r.available.minor > 0) {
        let taxable_income = i.interest + i.eligible_dividends;
        if taxable_income > 0 {
            let v = base - estimate(&crate::calc::ReturnInput { interest: 0, eligible_dividends: 0, ..i.clone() }).total_tax;
            out.push(Tip {
                id: "tfsa_shelter".into(),
                icon: "shield".into(),
                title: format!("{} of tax on savings you could shelter", dollars(v)),
                detail: format!("You earned {} in interest and dividends outside your TFSA, with {} of TFSA room free.", dollars(taxable_income), dollars(t.available.minor)),
                value: Some(cad(v)),
                urgent: false,
            });
        }
    }
    if i.capital_gains > 0 && unrealized_losses > 0 {
        let offset = i.capital_gains.min(unrealized_losses);
        let v = saves(&|x| x.capital_gains -= offset);
        out.push(Tip {
            id: "loss_harvest".into(),
            icon: "trendDown".into(),
            title: format!("Selling losers could save about {}", dollars(v)),
            detail: "You have gains this year and paper losses. If you, your spouse or a company you control buys the same thing within 30 days before or after the sale, in any account, the loss is denied.".into(),
            value: Some(cad(v)),
            urgent: false,
        });
    }
    if ty.capital.denied.minor > 0 {
        out.push(Tip {
            id: "denied".into(),
            icon: "info".into(),
            title: format!("{} of losses denied (bought back within 30 days)", dollars(ty.capital.denied.minor)),
            detail: "It isn't lost if you bought back in a taxable account: it's added to the cost of those shares.".into(),
            value: None,
            urgent: false,
        });
    }
    if i.childcare > 0 {
        out.push(Tip {
            id: "childcare".into(),
            icon: "users".into(),
            title: "Childcare goes on the lower-income spouse's return".into(),
            detail: "That's the rule, with a few exceptions (school, illness).".into(),
            value: None,
            urgent: false,
        });
    }
    if ty.t1135 {
        out.push(Tip {
            id: "t1135".into(),
            icon: "alert".into(),
            title: "Form T1135 needed".into(),
            detail: format!("Foreign shares in taxable accounts cost {} (over $100,000). The late-filing penalty is steep.", dollars(ty.foreign_cost.minor)),
            value: None,
            urgent: true,
        });
    }
    out.push(Tip {
        id: "benefits".into(),
        icon: "calendar".into(),
        title: format!("File by {} even if you owe nothing", ty.filing_deadline.format("%b %-d")),
        detail: "The GST/HST credit, Ontario Trillium Benefit and Canada Workers Benefit are paid from your return.".into(),
        value: None,
        urgent: false,
    });
    out.sort_by(|a, b| b.urgent.cmp(&a.urgent).then(b.value.map(|m| m.minor).unwrap_or(0).cmp(&a.value.map(|m| m.minor).unwrap_or(0))));
    out
}
