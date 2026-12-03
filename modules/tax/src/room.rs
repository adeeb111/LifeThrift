//! TFSA, RRSP and FHSA contribution room, month by month, with the 1%-a-month
//! over-contribution tax estimated the way CRA describes it (on the highest
//! excess in each month). Starting room comes from the person's notice of
//! assessment or CRA account; we never invent it.

use crate::limits::*;
use crate::setting;
use chrono::{Datelike, NaiveDate};
use lt_core::{Currency, Id, Money, Result, Vault};
use rusqlite::params;
use serde::Serialize;

#[derive(Debug, Serialize, Clone)]
pub struct YearRow {
    pub year: i32,
    pub added: Money,
    pub contributed: Money,
    pub withdrawn: Money,
    pub end_room: Money,
    pub penalty: Money,
}

#[derive(Debug, Serialize)]
pub struct PlanRoom {
    pub plan: String,
    pub set_up: bool,
    pub start_year: Option<i32>,
    pub source: Option<String>,
    /// Room left today. Negative means over.
    pub available: Money,
    /// Amount currently attracting the 1%-a-month tax (after RRSP's $2,000 buffer).
    pub over_by: Money,
    pub penalty_per_month: Money,
    pub penalty_so_far: Money,
    pub this_year_in: Money,
    pub this_year_out: Money,
    /// Room that arrives next Jan 1, when it's known.
    pub next_jan: Option<Money>,
    /// RRSP: last day contributions count for `deadline_for`.
    pub deadline: Option<NaiveDate>,
    pub deadline_for: Option<i32>,
    /// FHSA lifetime contributions so far (cap $40,000).
    pub lifetime_used: Option<Money>,
    pub years: Vec<YearRow>,
    pub notes: Vec<String>,
}

fn cad(minor: i64) -> Money {
    Money::from_minor(minor, Currency::CAD)
}

struct F {
    on: NaiveDate,
    minor: i64,
    kind: String,
}

fn flows(v: &Vault, plan: &str) -> Result<Vec<F>> {
    let mut st = v.conn().prepare("SELECT flow_on,amount_minor,kind FROM tax_flow WHERE plan=?1 ORDER BY flow_on, rowid")?;
    let out = st
        .query_map([plan], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))?
        .filter_map(|x| x.ok())
        .filter_map(|(d, m, k)| Some(F { on: NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok()?, minor: m, kind: k }))
        .collect();
    Ok(out)
}

fn start(v: &Vault, plan: &str, max_year: i32) -> Option<(i32, i64, i64, String)> {
    v.conn()
        .query_row(
            "SELECT year,room_minor,unused_minor,source FROM tax_room WHERE plan=?1 AND year<=?2 ORDER BY year DESC LIMIT 1",
            params![plan, max_year],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok()
}

fn empty(plan: &str, notes: Vec<String>) -> PlanRoom {
    PlanRoom {
        plan: plan.into(),
        set_up: false,
        start_year: None,
        source: None,
        available: cad(0),
        over_by: cad(0),
        penalty_per_month: cad(0),
        penalty_so_far: cad(0),
        this_year_in: cad(0),
        this_year_out: cad(0),
        next_jan: None,
        deadline: None,
        deadline_for: None,
        lifetime_used: None,
        years: vec![],
        notes,
    }
}

fn is_in(k: &str) -> bool {
    k == "contribution" || k == "transfer_in"
}

fn ym(d: NaiveDate) -> (i32, u32) {
    (d.year(), d.month())
}

pub fn all(v: &Vault, today: NaiveDate) -> Result<Vec<PlanRoom>> {
    Ok(vec![tfsa(v, today)?, rrsp(v, today)?, fhsa(v, today)?])
}

/// Room = Jan 1 room + each new year's limit + last year's withdrawals − contributions.
/// A withdrawal first cancels any excess; only the rest comes back next Jan 1.
pub fn tfsa(v: &Vault, today: NaiveDate) -> Result<PlanRoom> {
    let mut notes = vec![];
    let (y0, mut room, source) = match start(v, "tfsa", today.year()) {
        Some((y, r, _, s)) => (y, r, s),
        None => match setting(v, "tfsa_eligible_since").and_then(|s| s.parse::<i32>().ok()) {
            Some(since) => {
                // Everyone 18+ and resident gets every year's limit from then on.
                notes.push("Estimated from the year you became eligible, assuming nothing went in before you started tracking. Check CRA My Account.".into());
                let total: i64 = (since.max(2009)..=today.year()).filter_map(tfsa_limit).sum();
                (today.year(), total * 100, "estimate".to_string())
            }
            None => return Ok(empty("tfsa", vec!["Add your room from CRA My Account (it shows room on Jan 1).".into()])),
        },
    };
    let fl: Vec<F> = flows(v, "tfsa")?.into_iter().filter(|f| f.on.year() >= y0).collect();
    let (mut penalty, mut years, mut wd_prev, mut month_rate) = (0i64, vec![], 0i64, 0i64);
    for y in y0..=today.year() {
        let added = if y == y0 {
            room
        } else {
            let lim = match tfsa_limit(y) {
                Some(l) => l * 100,
                None => {
                    notes.push(format!("The {y} TFSA limit isn't announced yet."));
                    0
                }
            };
            room += lim + wd_prev;
            lim + wd_prev
        };
        let (mut cin, mut cout, mut wd, mut ypen) = (0, 0, 0, 0);
        let last_m = if y == today.year() { today.month() } else { 12 };
        for m in 1..=last_m {
            let mut worst = (-room).max(0);
            for f in fl.iter().filter(|f| ym(f.on) == (y, m)) {
                if is_in(&f.kind) {
                    room -= f.minor;
                    cin += f.minor;
                    worst = worst.max(-room);
                } else {
                    let fix = f.minor.min((-room).max(0));
                    room += fix;
                    wd += f.minor - fix;
                    cout += f.minor;
                }
            }
            let p = worst.max(0) * PENALTY_PER_MONTH_BP / 10_000;
            ypen += p;
            month_rate = (-room).max(0) * PENALTY_PER_MONTH_BP / 10_000;
        }
        penalty += ypen;
        wd_prev = wd;
        years.push(YearRow { year: y, added: cad(added), contributed: cad(cin), withdrawn: cad(cout), end_room: cad(room), penalty: cad(ypen) });
    }
    let this = years.last().cloned();
    Ok(PlanRoom {
        plan: "tfsa".into(),
        set_up: true,
        start_year: Some(y0),
        source: Some(source),
        available: cad(room),
        over_by: cad((-room).max(0)),
        penalty_per_month: cad(month_rate),
        penalty_so_far: cad(penalty),
        this_year_in: this.as_ref().map(|r| r.contributed).unwrap_or(cad(0)),
        this_year_out: this.as_ref().map(|r| r.withdrawn).unwrap_or(cad(0)),
        next_jan: tfsa_limit(today.year() + 1).map(|l| cad(l * 100 + wd_prev)),
        deadline: None,
        deadline_for: None,
        lifetime_used: None,
        years,
        notes,
    })
}

/// New RRSP room for `year` from last year's earned income, if the person gave it.
fn rrsp_new_room(v: &Vault, year: i32) -> Option<i64> {
    let income: i64 = setting(v, &format!("rrsp_income:{}", year - 1))?.parse().ok()?;
    let pa: i64 = setting(v, &format!("rrsp_pa:{}", year - 1)).and_then(|p| p.parse().ok()).unwrap_or(0);
    let lim = rrsp_limit(year)? * 100;
    Some(((income * 18 / 100).min(lim) - pa).max(0))
}

/// Deduction limit from the notice − unused contributions on it − contributions
/// after the notice's cut-off (the day after the 60-day deadline). Over by more
/// than $2,000 = 1% a month.
pub fn rrsp(v: &Vault, today: NaiveDate) -> Result<PlanRoom> {
    let deadline_for = if today <= rrsp_deadline(today.year() - 1) { today.year() - 1 } else { today.year() };
    let Some((y0, lim, unused, source)) = start(v, "rrsp", today.year()) else {
        let mut p = empty("rrsp", vec!["Add your RRSP deduction limit and unused contributions from your latest Notice of Assessment.".into()]);
        p.deadline = Some(rrsp_deadline(deadline_for));
        p.deadline_for = Some(deadline_for);
        return Ok(p);
    };
    let mut notes = vec![];
    let cutoff = rrsp_cutoff_after(y0 - 1);
    let fl: Vec<F> = flows(v, "rrsp")?.into_iter().filter(|f| f.on >= cutoff).collect();
    let mut room = lim - unused;
    let (mut penalty, mut years, mut month_rate) = (0i64, vec![], 0i64);
    let buffer = RRSP_BUFFER * 100;
    for y in y0..=today.year() {
        let added = if y == y0 {
            room
        } else {
            match rrsp_new_room(v, y) {
                Some(n) => {
                    room += n;
                    n
                }
                None => {
                    notes.push(format!("Add your {} earned income to estimate {y} room, or enter the limit from your notice.", y - 1));
                    0
                }
            }
        };
        let (mut cin, mut cout, mut ypen) = (0, 0, 0);
        let last_m = if y == today.year() { today.month() } else { 12 };
        for m in 1..=last_m {
            let mut worst = (-room - buffer).max(0);
            for f in fl.iter().filter(|f| ym(f.on) == (y, m)) {
                if is_in(&f.kind) {
                    room -= f.minor;
                    cin += f.minor;
                    worst = worst.max(-room - buffer);
                } else {
                    cout += f.minor;
                }
            }
            ypen += worst.max(0) * PENALTY_PER_MONTH_BP / 10_000;
            month_rate = (-room - buffer).max(0) * PENALTY_PER_MONTH_BP / 10_000;
        }
        penalty += ypen;
        years.push(YearRow { year: y, added: cad(added), contributed: cad(cin), withdrawn: cad(cout), end_room: cad(room), penalty: cad(ypen) });
    }
    if room < 0 && -room <= buffer {
        notes.push("You're inside the $2,000 buffer: no penalty, but the extra isn't deductible yet.".into());
    }
    let this = years.last().cloned();
    Ok(PlanRoom {
        plan: "rrsp".into(),
        set_up: true,
        start_year: Some(y0),
        source: Some(source),
        available: cad(room),
        over_by: cad((-room - buffer).max(0)),
        penalty_per_month: cad(month_rate),
        penalty_so_far: cad(penalty),
        this_year_in: this.as_ref().map(|r| r.contributed).unwrap_or(cad(0)),
        this_year_out: this.as_ref().map(|r| r.withdrawn).unwrap_or(cad(0)),
        next_jan: rrsp_new_room(v, today.year() + 1).map(cad),
        deadline: Some(rrsp_deadline(deadline_for)),
        deadline_for: Some(deadline_for),
        lifetime_used: None,
        years,
        notes,
    })
}

/// $8,000 a year from the year the first FHSA opened, plus up to $8,000 unused
/// from last year, never past $40,000 in total. Transfers in from an RRSP use
/// the same room.
pub fn fhsa(v: &Vault, today: NaiveDate) -> Result<PlanRoom> {
    let fl = flows(v, "fhsa")?;
    let opened = setting(v, "fhsa_opened").and_then(|s| s.parse::<i32>().ok()).or_else(|| fl.first().map(|f| f.on.year()));
    let entered = start(v, "fhsa", today.year());
    let (y0, mut room_y, source) = match (entered, opened) {
        (Some((y, r, _, s)), _) => (y, r, s),
        (None, Some(o)) => (o.max(FHSA_FIRST_YEAR), FHSA_ANNUAL * 100, "estimate".to_string()),
        (None, None) => return Ok(empty("fhsa", vec!["Set the year you opened your first FHSA, or add your participation room from your notice.".into()])),
    };
    let mut notes = vec![];
    let life_cap = FHSA_LIFETIME * 100;
    let mut lifetime: i64 = fl.iter().filter(|f| f.on.year() < y0 && is_in(&f.kind)).map(|f| f.minor).sum();
    let (mut penalty, mut years, mut unused, mut month_rate) = (0i64, vec![], 0i64, 0i64);
    for y in y0..=today.year() {
        if y > y0 {
            room_y = FHSA_ANNUAL * 100 + unused.min(FHSA_CARRY_MAX * 100);
        }
        room_y = room_y.min(life_cap - lifetime);
        let added = room_y;
        let (mut cin, mut cout, mut ypen) = (0, 0, 0);
        let last_m = if y == today.year() { today.month() } else { 12 };
        for m in 1..=last_m {
            let mut worst = (cin - room_y).max(0);
            for f in fl.iter().filter(|f| ym(f.on) == (y, m)) {
                if is_in(&f.kind) {
                    cin += f.minor;
                    worst = worst.max(cin - room_y);
                } else {
                    cout += f.minor;
                    if f.kind == "qualifying_withdrawal" {
                        notes.push("Home purchase withdrawal recorded: the FHSA must close by the end of the following year.".into());
                    }
                }
            }
            ypen += worst.max(0) * PENALTY_PER_MONTH_BP / 10_000;
            month_rate = (cin - room_y).max(0) * PENALTY_PER_MONTH_BP / 10_000;
        }
        penalty += ypen;
        lifetime += cin;
        unused = room_y - cin;
        years.push(YearRow { year: y, added: cad(added), contributed: cad(cin), withdrawn: cad(cout), end_room: cad(unused), penalty: cad(ypen) });
    }
    if lifetime >= life_cap {
        notes.push("Lifetime $40,000 reached.".into());
    }
    let this = years.last().cloned();
    Ok(PlanRoom {
        plan: "fhsa".into(),
        set_up: true,
        start_year: Some(y0),
        source: Some(source),
        available: cad(unused),
        over_by: cad((-unused).max(0)),
        penalty_per_month: cad(month_rate),
        penalty_so_far: cad(penalty),
        this_year_in: this.as_ref().map(|r| r.contributed).unwrap_or(cad(0)),
        this_year_out: this.as_ref().map(|r| r.withdrawn).unwrap_or(cad(0)),
        next_jan: Some(cad((FHSA_ANNUAL * 100 + unused.min(FHSA_CARRY_MAX * 100)).min(life_cap - lifetime).max(0))),
        deadline: None,
        deadline_for: None,
        lifetime_used: Some(cad(lifetime)),
        years,
        notes,
    })
}

#[derive(Debug, Serialize)]
pub struct Suggestion {
    pub txn_id: Id,
    pub plan: String,
    pub kind: String,
    pub on: String,
    pub amount: Money,
    pub text: String,
    pub account: String,
}

/// Bank lines that look like money going into or out of a TFSA/RRSP/FHSA and
/// haven't been counted or dismissed. Nothing counts until the person confirms
/// (interest and dividends inside the account aren't contributions).
pub fn suggestions(v: &Vault) -> Result<Vec<Suggestion>> {
    let mut st = v.conn().prepare(
        "SELECT x.id,a.kind,x.posted_on,x.amount_minor,COALESCE(x.memo,'')||' '||COALESCE(x.counterparty,''),a.name,
                x.transfer_group, COALESCE(c.kind,'')
         FROM txn x JOIN account a ON a.id=x.account_id LEFT JOIN category c ON c.id=x.category_id
         WHERE x.status!='void' AND x.currency='CAD'
           AND x.id NOT IN (SELECT txn_id FROM tax_flow WHERE txn_id IS NOT NULL)
           AND x.id NOT IN (SELECT txn_id FROM tax_flow_ignored)
           AND (a.kind IN ('tfsa','rrsp','fhsa') OR UPPER(COALESCE(x.memo,'')||' '||COALESCE(x.counterparty,'')) GLOB '*[TRF][FRH][SS][AP]*')
         ORDER BY x.posted_on DESC LIMIT 200",
    )?;
    let rows: Vec<(String, String, String, i64, String, String, Option<String>, String)> =
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))?.collect::<std::result::Result<_, _>>()?;
    let mut out = vec![];
    for (id, kind, on, minor, text, account, group, cat_kind) in rows {
        let up = text.to_uppercase();
        if cat_kind == "income" || ["INTEREST", "DIVIDEND", " DIV ", "DISTRIBUTION"].iter().any(|w| up.contains(w)) {
            continue;
        }
        let registered = ["tfsa", "rrsp", "fhsa"].contains(&kind.as_str());
        let plan = if registered {
            kind.clone()
        } else if let Some(p) = ["TFSA", "RRSP", "FHSA"].iter().find(|p| up.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| w == **p)) {
            // The other side of a linked transfer into a registered account is counted there.
            if let Some(g) = &group {
                let other_registered: bool = v
                    .conn()
                    .query_row(
                        "SELECT COUNT(*)>0 FROM txn t JOIN account a ON a.id=t.account_id WHERE t.transfer_group=?1 AND t.id!=?2 AND a.kind IN ('tfsa','rrsp','fhsa')",
                        params![g, id],
                        |r| r.get(0),
                    )
                    .unwrap_or(false);
                if other_registered {
                    continue;
                }
            }
            p.to_lowercase()
        } else {
            continue;
        };
        // Inside the plan, money in is a contribution; from the bank side, money out is.
        let into_plan = if registered { minor > 0 } else { minor < 0 };
        out.push(Suggestion {
            txn_id: id,
            plan,
            kind: if into_plan { "contribution".into() } else { "withdrawal".into() },
            on,
            amount: cad(minor.abs()),
            text: text.trim().to_string(),
            account,
        });
    }
    Ok(out)
}
