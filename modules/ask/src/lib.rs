//! Ask: money questions about your own records.
//!
//! MindBot (github.com/adeeb111/MindBot, `Host.money`) reads the question: its kind, an amount, a stretch of
//! time and what it is about. This module works the answer out from the vault, in whole cents, with the same
//! functions the pages use, and says `None` when it can't answer. It never estimates: a figure here is a sum
//! of what is recorded.
//!
//! Ask stores nothing of its own in the vault's tables. What MindBot keeps (names, notes, what you taught it)
//! is one device-local meta value (`MIND_KEY`), inside the encrypted vault and never synced.

use chrono::{Datelike, Duration, NaiveDate};
use lt_core::{find_rate, Command, CoreError, Currency, Feature, FxRate, Money, Outcome, Result, Rounding, Vault};
use rusqlite::{params, Transaction};
use serde::{Deserialize, Serialize};

pub const KEY: &str = "ask";
/// The meta key that holds what MindBot keeps, as one JSON object.
pub const MIND_KEY: &str = "ask_mind";
/// The most MindBot may keep (bytes of JSON). Its memory is small; past this something is wrong.
pub const MIND_MAX: usize = 2 * 1024 * 1024;

pub struct AskFeature;

impl Feature for AskFeature {
    fn key(&self) -> &'static str {
        KEY
    }
    fn label(&self) -> &'static str {
        "Ask"
    }
    fn icon(&self) -> &'static str {
        "message"
    }
    fn depends_on(&self) -> &'static [&'static str] {
        &["money"]
    }
    fn migrations(&self) -> &'static [(u32, &'static str)] {
        &[]
    }
    fn validate(&self, _cmd: &Command) -> Result<()> {
        Err(CoreError::Invalid("Ask has no commands".into()))
    }
    fn apply(&self, _tx: &Transaction, _cmd: &Command) -> Result<Outcome> {
        Err(CoreError::Invalid("Ask has no commands".into()))
    }
}

/// A question as MindBot read it (its `MoneyQuestion`, dates as YYYY-MM-DD on this device's clock).
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Question {
    pub kind: String,
    #[serde(default)]
    pub said: String,
    /// In hundredths, as said.
    pub amount_minor: Option<i64>,
    /// A currency code, "$" (dollars of no stated country), or none.
    pub amount_currency: Option<String>,
    pub from: Option<NaiveDate>,
    /// Exclusive, as MindBot gives it.
    pub to: Option<NaiveDate>,
    /// How the time was said ("last month").
    pub when: Option<String>,
    /// What it is about, in the person's words ("coffee", "groceries").
    pub about: Option<String>,
}

/// The answer: short, number first, then at most three reasons, then one thing to check.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Said {
    pub answer: String,
    pub why: Vec<String>,
    pub check: Option<String>,
}

fn said(answer: String, why: Vec<String>, check: Option<String>) -> Option<Said> {
    Some(Said { answer, why: why.into_iter().take(3).collect(), check })
}

/// Answer one question from the vault. `None`: not a question this module can answer.
pub fn answer(v: &Vault, today: NaiveDate, cur: Currency, rates: &[FxRate], q: &Question) -> Result<Option<Said>> {
    let q = &Question { about: q.about.as_deref().and_then(topic), ..q.clone() };
    match q.kind.as_str() {
        "spend" => spend(v, today, cur, q),
        "afford" => afford(v, today, cur, rates, q),
        "due" => due(v, today, cur, q),
        "refund" => refund(v, today, cur, q),
        "goal" => goal(v, today, cur, q),
        "sent-home" => sent_home(v, today, cur, rates, q),
        _ => Ok(None),
    }
}

// ---------------------------------------------------------------- words and figures

/// What a question is about, without the words around it: "coffee in the" is coffee (the time was read off the end,
/// its little words left behind), and "how much did I spend" or "spending" is about nothing in particular: all of it.
fn topic(about: &str) -> Option<String> {
    const EDGE: &[&str] = &["in", "on", "at", "for", "from", "to", "the", "my", "our", "a", "an", "of", "during", "over", "and", "this", "last", "past"];
    const ALL: &[&str] = &[
        "how", "much", "many", "what", "did", "do", "does", "have", "has", "was", "were", "i", "we", "you", "me", "spend", "spent", "spending",
        "pay", "paid", "money", "total", "all", "everything", "altogether", "overall", "out", "go", "went", "cost", "costs", "in", "on", "the",
        "my", "our", "of", "is", "it", "so", "far",
    ];
    let words: Vec<&str> = about.split_whitespace().collect();
    let low = |w: &str| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let (mut a, mut b) = (0, words.len());
    while a < b && EDGE.contains(&low(words[a]).as_str()) {
        a += 1;
    }
    while b > a && EDGE.contains(&low(words[b - 1]).as_str()) {
        b -= 1;
    }
    let kept = &words[a..b];
    if kept.is_empty() || kept.iter().all(|w| ALL.contains(&low(w).as_str())) {
        return None;
    }
    Some(kept.join(" "))
}

/// "$1,234.56", "-$12.30", "৳1,500.00"; a code where there is no sign.
pub fn fmt(m: Money) -> String {
    let code = m.currency.code();
    let sym = match code {
        "CAD" | "USD" | "AUD" | "NZD" => "$".to_string(),
        "GBP" => "£".into(),
        "EUR" => "€".into(),
        "INR" => "₹".into(),
        "BDT" => "৳".into(),
        _ => format!("{code} "),
    };
    let e = m.currency.exponent();
    let unit = 10i64.pow(e);
    let abs = m.minor.unsigned_abs() as i64;
    let digits = (abs / unit).to_string();
    let mut whole = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            whole.push(',');
        }
        whole.push(c);
    }
    let frac = if e > 0 { format!(".{:0w$}", abs % unit, w = e as usize) } else { String::new() };
    format!("{}{sym}{whole}{frac}", if m.minor < 0 { "-" } else { "" })
}

fn day(d: NaiveDate) -> String {
    d.format("%b %-d").to_string()
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn norm(s: &str) -> String {
    let t: String = s.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    let words: Vec<String> = t.split_whitespace().filter(|w| !matches!(*w, "the" | "my" | "our")).map(one).collect();
    words.join(" ")
}

/// One of a word: "groceries" grocery, "shops" shop, "glass" stays.
fn one(w: &str) -> String {
    if let Some(s) = w.strip_suffix("ies").filter(|s| s.len() >= 3) {
        return format!("{s}y");
    }
    match w.strip_suffix('s') {
        Some(s) if s.len() >= 3 && !s.ends_with('s') => s.to_string(),
        _ => w.to_string(),
    }
}

/// A name fits what was asked about: one holds the other ("coffee" in "Coffee shops", "grocery" in "Groceries").
fn fits(name: &str, about: &str) -> bool {
    let (n, a) = (norm(name), norm(about));
    !a.is_empty() && !n.is_empty() && (n == a || (a.len() >= 3 && n.contains(&a)) || (n.len() >= 4 && a.contains(&n)))
}

/// Kinds of shop people ask about by what they buy there, with the shops of each kind (whole words of the shop's
/// name). A kind only answers when no category or shop has the name: a "Coffee" category wins.
const KINDS: &[(&[&str], &str, &[&str])] = &[
    (&["coffee", "cafe", "cafes", "coffee shop", "coffee shops"], "coffee",
        &["tim hortons", "starbucks", "second cup", "balzac s", "bridgehead", "coffee culture", "mccafe", "blenz", "timothy s", "dunkin", "costa", "pret", "coffee", "cafe", "café", "espresso"]),
    (&["gas", "fuel", "petrol", "gas station", "gas stations"], "gas",
        &["shell", "esso", "petro canada", "ultramar", "pioneer", "husky", "irving", "chevron", "mobil", "circle k", "gas bar", "fuel", "costco gas", "canadian tire gas"]),
    (&["takeout", "take out", "food delivery", "delivery", "eating in"], "takeout",
        &["uber eats", "doordash", "skipthedishes", "skip the dishes", "foodpanda", "grubhub", "fantuan"]),
];

fn words_of(s: &str) -> String {
    let t: String = s.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    format!(" {} ", t.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// The kind of shop asked about, and a test for a shop's name.
fn kind_of(about: &str) -> Option<(&'static str, impl Fn(&str) -> bool)> {
    let a = words_of(about);
    let (_, kind, shops) = KINDS.iter().find(|(said, _, _)| said.iter().any(|s| words_of(s) == a))?;
    Some((*kind, move |name: &str| {
        let n = words_of(name);
        shops.iter().any(|s| n.contains(&words_of(s)))
    }))
}

/// The stretch asked about as inclusive dates, or the default.
fn period(q: &Question, today: NaiveDate, default_from: NaiveDate, default_label: &str) -> (NaiveDate, NaiveDate, String) {
    match (q.from, q.to) {
        (Some(f), Some(t)) if t > f => (f, t - Duration::days(1), q.when.clone().unwrap_or_else(|| format!("{} to {}", day(f), day(t - Duration::days(1))))),
        (Some(f), None) => (f, today, q.when.clone().unwrap_or_else(|| format!("since {}", day(f)))),
        _ => (default_from, today, default_label.to_string()),
    }
}

/// The same number of days just before.
fn before(from: NaiveDate, to: NaiveDate) -> (NaiveDate, NaiveDate) {
    let len = (to - from).num_days();
    let end = from - Duration::days(1);
    (end - Duration::days(len), end)
}

fn change(now: i64, then: i64, cur: Currency) -> Option<String> {
    if then == 0 || now == then {
        return None;
    }
    let d = now - then;
    Some(format!("{} {} on the time before", if d > 0 { "up" } else { "down" }, fmt(Money::from_minor(d.abs(), cur))))
}

/// "month", "2 weeks", "year", "45 days".
fn every(days: i64) -> String {
    match days {
        6..=8 => "week".into(),
        13..=15 => "2 weeks".into(),
        27..=33 => "month".into(),
        85..=95 => "3 months".into(),
        350..=380 => "year".into(),
        d => format!("{d} days"),
    }
}

fn month_start(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap_or(d)
}

// ---------------------------------------------------------------- the kinds

fn spend(v: &Vault, today: NaiveDate, cur: Currency, q: &Question) -> Result<Option<Said>> {
    let (from, to, label) = period(q, today, month_start(today), "this month");
    let (pf, pt) = before(from, to);
    let Some(about) = q.about.as_deref().filter(|a| !a.trim().is_empty()) else {
        let cf = lt_money::cash_flow(v, from, to, cur)?;
        let prev = lt_money::cash_flow(v, pf, pt, cur)?;
        let mut why: Vec<String> = lt_money::spending_by_category(v, from, to, cur)?
            .into_iter()
            .filter(|c| c.spent.minor > 0)
            .take(2)
            .map(|c| format!("{}: {}", c.name, fmt(c.spent)))
            .collect();
        why.extend(change(cf.expenses.minor, prev.expenses.minor, cur));
        let check = (cf.uncategorized_count > 0).then(|| format!("{} not sorted yet.", plural(cf.uncategorized_count as usize, "payment is", "payments are")));
        return Ok(said(format!("{} spent {label}.", fmt(cf.expenses)), why, check));
    };

    // A category first (every expense category, so one with nothing spent still answers $0)...
    let names: Vec<String> = {
        let mut st = v.conn().prepare("SELECT name FROM category WHERE kind='expense'")?;
        let r = st.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<Vec<_>, _>>()?;
        r.into_iter().filter(|n| fits(n, about)).collect()
    };
    // The shop list for the stretch asked and the one before, each read once (it is the slow part of an answer).
    type Shops = Vec<lt_money::spending::Merchant>;
    let now_all: Shops = lt_money::spending::merchants(v, from, to, cur, 500)?;
    let prev_cell: std::cell::OnceCell<Shops> = std::cell::OnceCell::new();
    let prev_all = || -> Result<&Shops> {
        if let Some(p) = prev_cell.get() {
            return Ok(p);
        }
        let p = lt_money::spending::merchants(v, pf, pt, cur, 500)?;
        Ok(prev_cell.get_or_init(|| p))
    };
    let shops_now = || -> Vec<&lt_money::spending::Merchant> { now_all.iter().filter(|m| fits(&m.name, about)).collect() };
    let sum = |f, t| -> Result<i64> { Ok(lt_money::spending_by_category(v, f, t, cur)?.iter().filter(|c| names.contains(&c.name)).map(|c| c.spent.minor).sum()) };
    // A category with nothing in it gives way to a shop of the same name ("rent": nothing sorted into Rent /
    // mortgage, but four payments to the landlord).
    let empty_category = !names.is_empty() && sum(from, to)? == 0 && !shops_now().is_empty();
    if !names.is_empty() && !empty_category {
        let (now, then) = (sum(from, to)?, sum(pf, pt)?);
        let mut why: Vec<String> = now_all
            .iter()
            .filter(|m| m.category.as_ref().is_some_and(|c| names.contains(c)))
            .take(2)
            .map(|m| format!("{}: {} ({})", m.name, fmt(m.total), plural(m.count, "time", "times")))
            .collect();
        why.extend(change(now, then, cur));
        return Ok(said(format!("{} on {} {label}.", fmt(Money::from_minor(now, cur)), names.join(" and ")), why, None));
    }

    // ...then a shop.
    let now = shops_now();
    if !now.is_empty() {
        let total: i64 = now.iter().map(|m| m.total.minor).sum();
        let count: usize = now.iter().map(|m| m.count).sum();
        let then: i64 = prev_all()?.iter().filter(|m| fits(&m.name, about)).map(|m| m.total.minor).sum();
        let mut why = vec![plural(count, "payment", "payments")];
        why.extend(change(total, then, cur));
        let check = empty_category.then(|| format!("None of it is sorted into {}.", names.join(" or ")));
        return Ok(said(format!("{} at {} {label}.", fmt(Money::from_minor(total, cur)), now[0].name), why, check));
    }
    // ...then a kind of shop ("coffee", "gas", "takeout"): the shops LifeThrift knows of that kind.
    if let Some((kind, of_kind)) = kind_of(about) {
        let now: Vec<_> = now_all.iter().filter(|m| of_kind(&m.name)).collect();
        let total: i64 = now.iter().map(|m| m.total.minor).sum();
        let then: i64 = prev_all()?.iter().filter(|m| of_kind(&m.name)).map(|m| m.total.minor).sum();
        let mut why: Vec<String> = now.iter().take(2).map(|m| format!("{}: {} ({})", m.name, fmt(m.total), plural(m.count, "time", "times"))).collect();
        why.extend(change(total, then, cur));
        return Ok(said(format!("{} on {kind} {label}.", fmt(Money::from_minor(total, cur))), why, None));
    }
    // A shop whose money all came back nets to nothing, so it isn't on the list: say so, not "no such shop".
    {
        let al = lt_money::spending::aliases(v)?;
        let mut st = v.conn().prepare(
            "SELECT counterparty, amount_minor, refund_of IS NOT NULL FROM txn WHERE status!='void' AND transfer_group IS NULL
               AND counterparty IS NOT NULL AND currency=?3 AND posted_on BETWEEN ?1 AND ?2 AND (amount_minor<0 OR refund_of IS NOT NULL)",
        )?;
        let rows = st.query_map(params![from.to_string(), to.to_string(), cur.code()], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, bool>(2)?)))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut name = None;
        let (mut paid, mut back) = (0i64, 0i64);
        for (who, m, refund) in rows {
            let n = lt_money::spending::display_name(&al, &who);
            if fits(&n, about) {
                if m < 0 { paid -= m } else if refund { back += m }
                name.get_or_insert(n);
            }
        }
        if let Some(n) = name.filter(|_| paid > 0) {
            let why = vec![format!("{} paid, {} back", fmt(Money::from_minor(paid, cur)), fmt(Money::from_minor(back, cur)))];
            return Ok(said(format!("{} at {n} {label}.", fmt(Money::from_minor((paid - back).max(0), cur))), why, None));
        }
    }
    let year_ago = today - Duration::days(365);
    if lt_money::spending::merchants(v, year_ago, today, cur, 500)?.iter().any(|m| fits(&m.name, about)) {
        return Ok(said(format!("Nothing at {about} {label}."), vec![], None));
    }
    Ok(said(format!("No category or shop called \"{about}\"."), vec![], Some("Ask by a category name, like the ones on Spending.".into())))
}

/// Anything recorded at all: with no transactions every sum is $0, which is no answer.
fn has_records(v: &Vault) -> Result<bool> {
    Ok(v.conn().query_row("SELECT EXISTS (SELECT 1 FROM txn WHERE status!='void')", [], |r| r.get::<_, bool>(0))?)
}

fn afford(v: &Vault, today: NaiveDate, cur: Currency, rates: &[FxRate], q: &Question) -> Result<Option<Said>> {
    let Some(asked) = q.amount_minor.filter(|m| *m > 0) else { return Ok(None) };
    if !has_records(v)? {
        return Ok(said("No account balances yet.".into(), vec![], Some("Add a statement in Add files first.".into())));
    }
    // Another currency ("₹5000"): converted at the newest stored rate, and the rate is said.
    let mut rate_line = None;
    let want = match q.amount_currency.as_deref().filter(|c| *c != "$" && *c != cur.code()) {
        None => asked,
        Some(code) => {
            let Ok(from) = Currency::new(code) else { return Ok(said(format!("I can't read the currency {code}."), vec![], None)) };
            let Some(rate) = find_rate(rates, from, cur, today) else {
                return Ok(said(format!("No {code} to {} rate saved yet.", cur.code()), vec![], Some("Add one in My numbers, then ask again.".into())));
            };
            let m = Money::from_minor(asked, from).convert(&rate, Rounding::HalfUp)?;
            rate_line = Some(format!("{} is {} at the {} rate", fmt(Money::from_minor(asked, from)), fmt(m), rate.as_of.format("%b %-d")));
            m.minor
        }
    };
    let a = lt_money::goals::available(v, today, cur)?;
    let end = lt_money::month_end(month_start(today));
    let left = a.free.minor - want;
    let answer = if left >= 0 {
        format!("Yes. {} leaves {} free to {}.", fmt(Money::from_minor(want, cur)), fmt(Money::from_minor(left, cur)), day(end))
    } else {
        format!("Not from free money: {} short.", fmt(Money::from_minor(-left, cur)))
    };
    let mut why = vec![
        format!("{} in your accounts", fmt(a.have)),
        format!("{} still to spend in budgets", fmt(a.budgets_left)),
        format!("{} in bills and repeat charges by {}", fmt(a.bills_due), day(end)),
    ];
    if let Some(r) = rate_line {
        why.insert(0, r);
    }
    let check = (a.set_aside.minor > 0).then(|| format!("{} set aside for goals isn't counted.", fmt(a.set_aside)));
    Ok(said(answer, why, check))
}

fn due(v: &Vault, today: NaiveDate, cur: Currency, q: &Question) -> Result<Option<Said>> {
    // "this month / week / year" ends at tomorrow in what MindBot sends (right for spending, MindBot MB-L04); for
    // what is due, the rest of that stretch counts.
    let ahead = match q.when.as_deref().map(str::to_lowercase).as_deref() {
        Some("this month") => Some(lt_money::month_end(month_start(today))),
        Some("this week") => Some(today + Duration::days(6 - today.weekday().num_days_from_monday() as i64)),
        Some("this year") => NaiveDate::from_ymd_opt(today.year(), 12, 31),
        _ => None,
    };
    let end = ahead.or_else(|| q.to.map(|t| t - Duration::days(1)).filter(|e| *e > today)).unwrap_or(today + Duration::days(30));
    // Bills you track (Household), late ones included.
    let bills: Vec<(String, NaiveDate, Option<i64>, Option<String>)> = v
        .conn()
        .prepare("SELECT title, due_on, amount_minor, currency FROM obligation WHERE done=0 AND due_on<=?1 ORDER BY due_on")
        .and_then(|mut st| {
            st.query_map(params![end.to_string()], |r| {
                let d: String = r.get(1)?;
                Ok((r.get(0)?, NaiveDate::parse_from_str(&d, "%Y-%m-%d").unwrap_or(today), r.get(2)?, r.get(3)?))
            })?
            .collect()
        })
        .unwrap_or_default();
    let total: i64 = bills.iter().filter(|b| b.3.as_deref() == Some(cur.code())).filter_map(|b| b.2).sum();
    let late = bills.iter().filter(|b| b.1 < today).count();
    // Repeat charges found in your history, expected in the same days.
    let repeat: Vec<_> = lt_money::recurring_charges(v, 400, today)?.into_iter().filter(|r| r.next_expected >= today && r.next_expected <= end && r.typical.currency == cur).collect();
    let repeat_sum: i64 = repeat.iter().map(|r| r.typical.minor.abs()).sum();

    // One asked about by name ("when is rent due"): its next date, however far off. A name that fits nothing
    // gets the whole list below.
    if let Some(about) = q.about.as_deref() {
        let bill = v
            .conn()
            .prepare("SELECT title, due_on, amount_minor, currency FROM obligation WHERE done=0 ORDER BY due_on")
            .and_then(|mut st| st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<String>>(3)?)))?.collect::<std::result::Result<Vec<_>, _>>())
            .unwrap_or_default()
            .into_iter()
            .find(|b| fits(&b.0, about));
        if let Some((title, on, m, c)) = bill {
            let on = NaiveDate::parse_from_str(&on, "%Y-%m-%d").unwrap_or(today);
            let amount = match (m, c.as_deref().and_then(|c| Currency::new(c).ok())) {
                (Some(m), Some(c)) => format!("{} ", fmt(Money::from_minor(m, c))),
                _ => String::new(),
            };
            let check = (on < today).then(|| "Past due.".to_string());
            return Ok(said(format!("{title}: {amount}due {}.", day(on)), vec![], check));
        }
        let charge = lt_money::recurring_charges(v, 400, today)?
            .into_iter()
            .filter(|r| r.typical.currency == cur)
            .find(|r| fits(&lt_money::spending::merchant_name(&r.counterparty), about) || fits(&r.counterparty, about));
        if let Some(r) = charge {
            let name = lt_money::spending::merchant_name(&r.counterparty);
            let next = lt_money::repeats_through(r.next_expected, r.cadence_days, today + Duration::days(800)).find(|d| *d >= today).unwrap_or(r.next_expected);
            let why = vec![format!("{}, every {}", plural(r.occurrences, "payment", "payments"), every(r.cadence_days))];
            return Ok(said(format!("{name}: about {} on {}.", fmt(Money::from_minor(r.typical.minor.abs(), cur)), day(next)), why, None));
        }
    }

    if bills.is_empty() && repeat.is_empty() {
        return Ok(said(format!("Nothing due by {}.", day(end)), vec![], None));
    }
    let mut why: Vec<String> = bills
        .iter()
        .take(2)
        .map(|(t, d, m, c)| match (m, c.as_deref().and_then(|c| Currency::new(c).ok())) {
            (Some(m), Some(c)) => format!("{t}: {}, {}", fmt(Money::from_minor(*m, c)), day(*d)),
            _ => format!("{t}, {}", day(*d)),
        })
        .collect();
    if !repeat.is_empty() {
        why.push(format!("{} expected: about {}", plural(repeat.len(), "repeat charge", "repeat charges"), fmt(Money::from_minor(repeat_sum, cur))));
    }
    let answer = if bills.is_empty() {
        format!("No tracked bills due by {}.", day(end))
    } else {
        format!("{} due by {}: {}.", plural(bills.len(), "bill", "bills"), day(end), fmt(Money::from_minor(total, cur)))
    };
    let check = (late > 0).then(|| format!("{} past due.", plural(late, "is", "are")));
    Ok(said(answer, why, check))
}

fn refund(v: &Vault, today: NaiveDate, cur: Currency, q: &Question) -> Result<Option<Said>> {
    let (from, to, label) = period(q, today, today - Duration::days(89), "in the last 90 days");
    let about = q.about.as_deref().map(norm).filter(|a| !a.is_empty());
    let mut st = v.conn().prepare(
        "SELECT COALESCE(counterparty,''), posted_on, amount_minor FROM txn_line
         WHERE status!='void' AND refund_of IS NOT NULL AND amount_minor>0 AND currency=?3 AND posted_on BETWEEN ?1 AND ?2
         ORDER BY posted_on DESC",
    )?;
    let rows: Vec<(String, String, i64)> = st
        .query_map(params![from.to_string(), to.to_string(), cur.code()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    // Money back that was never linked to its purchase: money in from a shop you paid in the 180 days before it.
    // Transfers, pay and e-transfers from people are not refunds.
    let unlinked: Vec<(String, String, i64)> = {
        let mut st = v.conn().prepare(
            "SELECT COALESCE(t.counterparty,''), t.posted_on, t.amount_minor FROM txn t
             WHERE t.status!='void' AND t.refund_of IS NULL AND t.transfer_group IS NULL AND t.amount_minor>0 AND t.currency=?3
               AND t.posted_on BETWEEN ?1 AND ?2 AND t.counterparty IS NOT NULL
               AND (t.category_id IS NULL OR t.category_id NOT IN (SELECT id FROM category WHERE kind IN ('transfer','income')))
             ORDER BY t.posted_on DESC",
        )?;
        let r = st.query_map(params![from.to_string(), to.to_string(), cur.code()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<Vec<_>, _>>()?;
        r
    };
    let paid_before = |who: &str, on: &str| -> Result<bool> {
        let name = lt_money::merchants::clean_name(who);
        if name.is_empty() || words_of(who).contains(" transfer ") || words_of(who).contains(" payroll ") || words_of(who).contains(" payment ") {
            return Ok(false);
        }
        let on = NaiveDate::parse_from_str(on, "%Y-%m-%d").unwrap_or(today);
        let mut st = v.conn().prepare("SELECT DISTINCT counterparty FROM txn WHERE status!='void' AND amount_minor<0 AND counterparty IS NOT NULL AND posted_on BETWEEN ?1 AND ?2")?;
        let payees = st.query_map(params![(on - Duration::days(180)).to_string(), on.to_string()], |r| r.get::<_, String>(0))?.collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(payees.iter().any(|p| lt_money::merchants::clean_name(p) == name))
    };
    // (who, on, amount, linked to its purchase)
    let mut rows: Vec<(String, String, i64, bool)> = rows.into_iter().map(|(a, b, c)| (a, b, c, true)).collect();
    for (who, on, m) in unlinked {
        if paid_before(&who, &on)? {
            rows.push((who, on, m, false));
        }
    }
    rows.sort_by(|a, b| b.1.cmp(&a.1));
    let rows: Vec<_> = rows.into_iter().filter(|r| about.as_ref().map_or(true, |a| norm(&r.0).contains(a.as_str()))).collect();
    let guessed = rows.iter().filter(|r| !r.3).count();
    let from_who = q.about.as_deref().map(|a| format!(" from {a}")).unwrap_or_default();
    if rows.is_empty() {
        return Ok(said(format!("No refunds{from_who} {label}."), vec![], None));
    }
    let total: i64 = rows.iter().map(|r| r.2).sum();
    let mut why: Vec<String> = rows
        .iter()
        .take(2)
        .map(|(who, on, m, _)| {
            let on = NaiveDate::parse_from_str(on, "%Y-%m-%d").map(day).unwrap_or_else(|_| on.clone());
            format!("{}: {}, {on}", lt_money::merchants::clean_name(who), fmt(Money::from_minor(*m, cur)))
        })
        .collect();
    if rows.len() > 2 {
        why.push(format!("and {} more", rows.len() - 2));
    }
    let check = (guessed > 0).then(|| format!("{guessed} {} linked to a purchase: money in from a shop you paid.", if guessed == 1 { "isn't" } else { "aren't" }));
    Ok(said(format!("{} back in {}{from_who} {label}.", fmt(Money::from_minor(total, cur)), plural(rows.len(), "refund", "refunds")), why, check))
}

fn goal(v: &Vault, today: NaiveDate, cur: Currency, q: &Question) -> Result<Option<Said>> {
    let goals = lt_money::goals::all(v, today)?;
    if goals.is_empty() {
        return Ok(said("No goals yet.".into(), vec![], None));
    }
    if let Some(g) = q.about.as_deref().and_then(|a| goals.iter().find(|g| fits(&g.name, a))) {
        let mut why = vec![];
        if let (Some(by), Some(pm)) = (g.by, g.per_month) {
            why.push(format!("{} a month to reach it by {}", fmt(pm), by.format("%b %Y")));
        }
        return Ok(said(format!("{} of {} for {} ({}%).", fmt(g.saved), fmt(g.target), g.name, g.percent), why, None));
    }
    let mine: Vec<_> = goals.iter().filter(|g| g.target.currency == cur).collect();
    let (saved, target): (i64, i64) = mine.iter().fold((0, 0), |(s, t), g| (s + g.saved.minor, t + g.target.minor));
    let why = goals.iter().take(3).map(|g| format!("{}: {}%", g.name, g.percent)).collect();
    Ok(said(
        format!("{}: {} of {} saved.", plural(goals.len(), "goal", "goals"), fmt(Money::from_minor(saved, cur)), fmt(Money::from_minor(target, cur))),
        why,
        None,
    ))
}

fn sent_home(v: &Vault, today: NaiveDate, cur: Currency, rates: &[FxRate], q: &Question) -> Result<Option<Said>> {
    let year = q.from.map(|f| f.year()).unwrap_or(today.year());
    let r = lt_money::remit::remittance(v, year, cur, rates)?;
    // One month asked ("in March", "last month"): that month only.
    if let (Some(f), Some(t)) = (q.from, q.to) {
        let last = t - Duration::days(1);
        if f.day() == 1 && last.year() == f.year() && last.month() == f.month() && (t - f).num_days() > 1 {
            let m = r.by_month.iter().find(|(m, _)| *m == f.month()).map(|(_, x)| *x).unwrap_or(0);
            return Ok(said(format!("{} sent home in {}.", fmt(Money::from_minor(m, cur)), f.format("%B %Y")), vec![], None));
        }
    }
    let mut why: Vec<String> = r.by_service.iter().take(2).map(|s| format!("{}: {} ({})", s.name, fmt(s.sent), plural(s.count, "transfer", "transfers"))).collect();
    if let Some(c) = r.cost_known {
        why.push(format!("{} in known fees and rate costs", fmt(c)));
    }
    let check = (r.missing_detail > 0).then(|| format!("{} no received amount yet.", plural(r.missing_detail, "transfer has", "transfers have")));
    Ok(said(format!("{} sent home in {year} ({}).", fmt(r.total), plural(r.count, "transfer", "transfers")), why, check))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_is_written_exactly() {
        let cad = |m| Money::from_minor(m, Currency::CAD);
        assert_eq!(fmt(cad(123456)), "$1,234.56");
        assert_eq!(fmt(cad(-1230)), "-$12.30");
        assert_eq!(fmt(cad(5)), "$0.05");
        assert_eq!(fmt(cad(100_000_000)), "$1,000,000.00");
        assert_eq!(fmt(Money::from_minor(1500, Currency::new("JPY").unwrap())), "JPY 1,500");
    }

    #[test]
    fn names_fit_what_was_asked() {
        assert!(fits("Groceries", "grocery"));
        assert!(fits("Grocery", "groceries"));
        assert!(fits("Bills & utilities", "utility"));
        assert!(fits("Coffee shops", "coffee"));
        assert!(fits("Eating out", "the eating out"));
        assert!(!fits("Rent", "car"));
        assert!(!fits("Gas", ""));
    }

    #[test]
    fn the_words_around_a_topic_go() {
        assert_eq!(topic("coffee in the").as_deref(), Some("coffee"));
        assert_eq!(topic("uber eats in the").as_deref(), Some("uber eats"));
        assert_eq!(topic("the eating out").as_deref(), Some("eating out"));
        assert_eq!(topic("how much did I spend"), None);
        assert_eq!(topic("spending"), None);
        assert_eq!(topic("in the"), None);
        assert_eq!(topic("Tim Hortons").as_deref(), Some("Tim Hortons"));
        assert_eq!(topic("money transfers").as_deref(), Some("money transfers"));
    }

    #[test]
    fn a_monthly_charge_keeps_its_day() {
        let d = |y, m, dd| NaiveDate::from_ymd_opt(y, m, dd).unwrap();
        assert_eq!(lt_money::repeat_on(d(2026, 12, 1), 30, 1), d(2027, 1, 1));
        assert_eq!(lt_money::repeat_on(d(2026, 12, 5), 30, 1), d(2027, 1, 5));
        let jan31: Vec<_> = lt_money::repeats_through(d(2027, 1, 31), 31, d(2027, 4, 30)).collect();
        assert_eq!(jan31, vec![d(2027, 1, 31), d(2027, 2, 28), d(2027, 3, 31), d(2027, 4, 30)]);
        assert_eq!(lt_money::repeat_on(d(2026, 3, 18), 365, 1), d(2027, 3, 18));
        assert_eq!(lt_money::repeat_on(d(2026, 12, 4), 14, 2), d(2027, 1, 1));
    }
}
