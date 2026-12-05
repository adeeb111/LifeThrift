//! One tax year at a glance: a return estimate pre-filled from what LifeThrift
//! already knows, the slips you should expect, sales and gains, and deadlines.
//! Anything typed from a real slip overrides what we guessed.

use crate::calc::{estimate, ReturnInput, ReturnResult};
use crate::limits::{filing_deadline, rrsp_cutoff_after, rrsp_deadline};
use crate::setting;
use chrono::NaiveDate;
use lt_core::{Currency, Money, Result, Vault};
use rusqlite::params;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Filled {
    pub field: String,
    pub amount: Money,
    pub from: String,
}

#[derive(Debug, Serialize)]
pub struct Slip {
    pub slip: String,
    pub issuer: String,
    pub why: String,
    pub received: bool,
}

#[derive(Debug, Serialize)]
pub struct Capital {
    pub sales: usize,
    pub gains: Money,
    pub losses: Money,
    pub denied: Money,
}

#[derive(Debug, Serialize)]
pub struct TaxYear {
    pub year: i32,
    pub filing_deadline: NaiveDate,
    pub rrsp_deadline: NaiveDate,
    pub input: ReturnInput,
    /// Which inputs came from your records rather than a slip you typed.
    pub filled: Vec<Filled>,
    pub estimate: ReturnResult,
    pub capital: Capital,
    pub sales: Vec<lt_invest::Disposition>,
    /// Cost of foreign shares in taxable accounts at year end.
    pub foreign_cost: Money,
    pub t1135: bool,
    pub slips: Vec<Slip>,
    pub notes: Vec<String>,
}

fn cad(m: i64) -> Money {
    Money::from_minor(m, Currency::CAD)
}

fn cat_total(v: &Vault, name: &str, from: &str, to: &str) -> i64 {
    v.conn()
        .query_row(
            // Registered accounts (TFSA, RRSP, FHSA) are tax-sheltered: their interest isn't on the return.
            "SELECT COALESCE(SUM(x.amount_minor),0) FROM txn_line x JOIN category c ON c.id=x.category_id JOIN account a ON a.id=x.account_id
             WHERE c.name=?1 AND x.status!='void' AND x.currency='CAD' AND x.posted_on BETWEEN ?2 AND ?3
               AND a.kind NOT IN ('tfsa','rrsp','fhsa')",
            params![name, from, to],
            |r| r.get(0),
        )
        .unwrap_or(0)
}

fn flows_total(v: &Vault, plan: &str, from: NaiveDate, to: NaiveDate) -> i64 {
    v.conn()
        .query_row(
            "SELECT COALESCE(SUM(amount_minor),0) FROM tax_flow WHERE plan=?1 AND kind IN ('contribution','transfer_in') AND flow_on BETWEEN ?2 AND ?3",
            params![plan, from.to_string(), to.to_string()],
            |r| r.get(0),
        )
        .unwrap_or(0)
}

/// The inputs the person typed for this year (from slips), as JSON.
pub fn typed(v: &Vault, year: i32) -> serde_json::Value {
    setting(v, &format!("return:{year}")).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(serde_json::json!({}))
}

pub fn tax_year(v: &Vault, year: i32) -> Result<TaxYear> {
    let (start, end) = (NaiveDate::from_ymd_opt(year, 1, 1).expect("valid"), NaiveDate::from_ymd_opt(year, 12, 31).expect("valid"));
    let (f, t) = (start.to_string(), end.to_string());
    let mut notes = vec![];
    let mut filled = vec![];
    let mut put = |field: &str, minor: i64, from: &str| -> i64 {
        if minor != 0 {
            filled.push(Filled { field: field.into(), amount: cad(minor), from: from.into() });
        }
        minor
    };

    let mut i = ReturnInput { year, province: setting(v, "province").unwrap_or_else(|| "ON".into()), ..Default::default() };
    i.donations = put("donations", -cat_total(v, "Donations", &f, &t), "Donations category");
    i.medical = put("medical", -cat_total(v, "Health", &f, &t), "Health category (check each one qualifies)");
    i.childcare = put("childcare", -cat_total(v, "Childcare", &f, &t), "Childcare category");
    i.interest = put("interest", cat_total(v, "Interest", &f, &t), "Interest category");
    i.rrsp = put("rrsp", flows_total(v, "rrsp", rrsp_cutoff_after(year - 1), rrsp_deadline(year)), "RRSP contributions you confirmed");
    i.fhsa = put("fhsa", flows_total(v, "fhsa", start, end), "FHSA contributions you confirmed");
    i.first_home = v
        .conn()
        .query_row("SELECT COUNT(*)>0 FROM tax_flow WHERE plan='fhsa' AND kind='qualifying_withdrawal' AND flow_on BETWEEN ?1 AND ?2", params![f, t], |r| r.get(0))
        .unwrap_or(false);

    // Investments: taxable sales and dividends.
    let (mut sales, mut capital) = (vec![], Capital { sales: 0, gains: cad(0), losses: cad(0), denied: cad(0) });
    let mut foreign_cost = 0;
    if v.enabled("invest")? {
        sales = lt_invest::dispositions(v, start, end)?;
        let (g, l, d): (i64, i64, i64) = sales.iter().fold((0, 0, 0), |(g, l, d), s| {
            (g + s.gain_cad.minor.max(0), l + s.gain_cad.minor.min(0), d + s.denied_loss_cad.minor)
        });
        capital = Capital { sales: sales.len(), gains: cad(g), losses: cad(l), denied: cad(d) };
        i.capital_gains = put("capital_gains", g + l, "Sales in taxable accounts");
        let mut st = v.conn().prepare(
            "SELECT t.quantity,t.price_minor,t.currency,COALESCE(t.fx_rate,'1') FROM trade t JOIN account a ON a.id=t.account_id
             WHERE t.action='dividend' AND a.kind NOT IN ('tfsa','rrsp','fhsa') AND t.traded_on BETWEEN ?1 AND ?2",
        )?;
        let rows: Vec<(String, i64, String, String)> = st.query_map(params![f, t], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
        let (mut cad_div, mut foreign_div) = (0i64, 0i64);
        for (q, px, cur, fx) in rows {
            let q: f64 = q.parse().unwrap_or(0.0);
            let fx: f64 = fx.parse().unwrap_or(1.0);
            let amt = (q * px as f64 * if cur == "CAD" { 1.0 } else { fx }).round() as i64;
            if cur == "CAD" { cad_div += amt } else { foreign_div += amt }
        }
        i.eligible_dividends = put("eligible_dividends", cad_div, "Canadian dividends in taxable accounts (assumed eligible)");
        i.other_income += put("other_income", foreign_div, "Foreign dividends (foreign tax credit not included)");
        if foreign_div > 0 {
            notes.push("Foreign dividends are counted as income; the foreign tax credit for tax withheld abroad isn't in this estimate yet.".into());
        }
        for a in lt_invest::adjusted_cost_base(v, end)? {
            let cur: String = v.conn().query_row("SELECT currency FROM security WHERE id=?1", [&a.security_id], |r| r.get(0)).unwrap_or_else(|_| "CAD".into());
            if cur != "CAD" {
                foreign_cost += a.acb_cad.minor;
            }
        }
    }

    // Anything typed from a real slip wins.
    let typed = typed(v, year);
    if let Ok(mut merged) = serde_json::to_value(&i) {
        if let (Some(m), Some(tv)) = (merged.as_object_mut(), typed.as_object()) {
            for (k, val) in tv {
                if !val.is_null() {
                    m.insert(k.clone(), val.clone());
                }
            }
        }
        if let Ok(x) = serde_json::from_value::<ReturnInput>(merged) {
            i = x;
        }
    }
    let typed_keys: Vec<String> = typed.as_object().map(|o| o.keys().cloned().collect()).unwrap_or_default();
    filled.retain(|x| !typed_keys.contains(&x.field));
    if i.employment == 0 {
        notes.push("Add your T4 (boxes 14, 16, 18, 22) for a real refund estimate. Bank deposits show take-home pay, not gross.".into());
    }
    if !i.province.eq_ignore_ascii_case("ON") {
        notes.push("Only Ontario is calculated so far; provincial tax is left out.".into());
    }
    let est = estimate(&i);

    // Slips you should get.
    let mut slips = vec![];
    let received = |slip: &str, issuer: &str| -> bool {
        v.conn().query_row("SELECT received FROM tax_slip WHERE year=?1 AND slip=?2 AND issuer=?3", params![year, slip, issuer], |r| r.get(0)).unwrap_or(false)
    };
    let mut st = v.conn().prepare(
        "SELECT DISTINCT COALESCE(NULLIF(x.counterparty,''),x.memo,'Employer') FROM txn_line x JOIN category c ON c.id=x.category_id
         WHERE c.name='Salary' AND x.status!='void' AND x.posted_on BETWEEN ?1 AND ?2 LIMIT 5",
    )?;
    let payers: Vec<String> = st.query_map(params![f, t], |r| r.get(0))?.filter_map(|x| x.ok()).collect();
    for p in payers {
        let name = lt_money::spending::display_name(&lt_money::spending::aliases(v)?, &p);
        slips.push(Slip { received: received("T4", &name), slip: "T4".into(), issuer: name, why: "Salary deposits".into() });
    }
    let mut st = v.conn().prepare(
        "SELECT a.name, SUM(x.amount_minor) FROM txn_line x JOIN account a ON a.id=x.account_id JOIN category c ON c.id=x.category_id
         WHERE c.name='Interest' AND a.kind NOT IN ('tfsa','rrsp','fhsa') AND x.posted_on BETWEEN ?1 AND ?2 GROUP BY a.name HAVING SUM(x.amount_minor)>=5000",
    )?;
    let banks: Vec<String> = st.query_map(params![f, t], |r| r.get(0))?.filter_map(|x| x.ok()).collect();
    for b in banks {
        slips.push(Slip { received: received("T5", &b), slip: "T5".into(), issuer: b, why: "$50+ interest".into() });
    }
    if capital.sales > 0 {
        slips.push(Slip { received: received("T5008", "Broker"), slip: "T5008".into(), issuer: "Broker".into(), why: format!("{} sales", capital.sales) });
    }
    if i.eligible_dividends > 0 {
        slips.push(Slip { received: received("T5/T3", "Broker"), slip: "T5/T3".into(), issuer: "Broker".into(), why: "Dividends in taxable accounts".into() });
    }
    if i.rrsp > 0 {
        slips.push(Slip { received: received("RRSP receipts", "RRSP"), slip: "RRSP receipts".into(), issuer: "RRSP".into(), why: "Contributions Mar–Mar".into() });
    }
    if i.fhsa > 0 {
        slips.push(Slip { received: received("T4FHSA", "FHSA"), slip: "T4FHSA".into(), issuer: "FHSA".into(), why: "Contributions this year".into() });
    }
    for (amt, name, why) in [(i.donations, "Donation receipts", "Donations"), (i.medical, "Medical receipts", "Health spending"), (i.childcare, "Childcare receipts", "Childcare")] {
        if amt > 0 {
            slips.push(Slip { received: received(name, "—"), slip: name.into(), issuer: "—".into(), why: why.into() });
        }
    }

    Ok(TaxYear {
        year,
        filing_deadline: filing_deadline(year),
        rrsp_deadline: rrsp_deadline(year),
        filled,
        estimate: est,
        input: i,
        capital,
        sales,
        foreign_cost: cad(foreign_cost),
        t1135: foreign_cost > 100_000 * 100,
        slips,
        notes,
    })
}
