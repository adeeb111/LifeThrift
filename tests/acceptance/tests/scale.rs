//! Scale check: a made-up three-year vault (no real people, shops or numbers), then the
//! functions each page calls, timed, and their figures checked against what the generator
//! knows it put in.
//!
//! cargo test --release -p lt-acceptance --test scale -- --ignored --nocapture

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use lt_core::{Account, AccountKind, CoreCmd, Currency, Feature, FxRate, Money, Vault};
use lt_money::{MoneyCmd, NewTxn};
use rust_decimal::Decimal;
use std::str::FromStr;

// ---------------------------------------------------------------- setup

fn features() -> Vec<Arc<dyn Feature>> {
    vec![
        Arc::new(lt_money::MoneyFeature),
        Arc::new(lt_capture::CaptureFeature),
        Arc::new(lt_invest::InvestFeature),
        Arc::new(lt_household::HouseholdFeature),
        Arc::new(lt_radar::RadarFeature),
        Arc::new(lt_tax::TaxFeature),
        Arc::new(lt_sim::store::PlanFeature),
        Arc::new(lt_invoice::InvoiceFeature),
        Arc::new(lt_desk::DeskFeature),
        Arc::new(lt_ask::AskFeature),
    ]
}

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn cad(minor: i64) -> Money {
    Money::from_minor(minor, Currency::CAD)
}

fn cat_id(name: &str) -> String {
    format!("cat-{}", name.to_lowercase().replace([' ', '/', '&'], ""))
}

/// The desktop's starter categories (session.rs `seed`), same ids.
fn seed(v: &mut Vault) {
    let cats = [
        ("income", &["Salary", "Interest", "Other income"][..]),
        ("expense", &["Groceries", "Rent / mortgage", "Utilities", "Internet & phone", "Transport", "Car", "Insurance", "Eating out", "Shopping", "Health", "Donations", "Childcare", "Subscriptions", "Travel", "Gifts & family", "Sending money home", "Loan payments", "Fees", "Other"][..]),
        ("transfer", &["Transfer", "Card payment", "Investing"][..]),
    ];
    for (kind, names) in cats {
        for n in names {
            v.execute(CoreCmd::CreateCategory { id: cat_id(n), name: n.to_string(), parent_id: None, kind: kind.into() }.into_command()).unwrap();
        }
    }
    lt_radar::install_starter_rules(v).unwrap();
}

// ---------------------------------------------------------------- repeatable randomness

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    fn chance(&mut self, p: f64) -> bool {
        self.f() < p
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % ((hi - lo + 1) as u64)) as i64
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[(self.next() % xs.len() as u64) as usize]
    }
    /// Poisson count for a daily rate (Knuth; rates here are small).
    fn poisson(&mut self, rate: f64) -> u32 {
        let l = (-rate).exp();
        let (mut k, mut p) = (0, 1.0);
        loop {
            p *= self.f();
            if p <= l {
                return k;
            }
            k += 1;
        }
    }
}

// ---------------------------------------------------------------- made-up shops

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Grocery,
    Coffee,
    Takeout,
    Restaurant,
    Gas,
    Parking,
    Shopping,
    Health,
    Other,
}

struct Shop {
    base: &'static str,
    /// Category the person gave it with a shop name (alias). None: never sorted.
    cat: Option<&'static str>,
    /// Alias added only after three years were imported (tests the "sort past lines" path).
    late_alias: bool,
    kind: Kind,
    rate: f64,
    lo: i64,
    hi: i64,
    menu: &'static [i64],
    card: f64,
    refund: f64,
}

const fn s(base: &'static str, cat: Option<&'static str>, kind: Kind, rate: f64, lo: i64, hi: i64) -> Shop {
    Shop { base, cat, late_alias: false, kind, rate, lo, hi, menu: &[], card: 0.7, refund: 0.0 }
}

const COFFEE_MENU: &[i64] = &[325, 475, 525, 565, 610];

fn shops() -> Vec<Shop> {
    use Kind::*;
    let mut v = vec![
        s("SAMPLE GROCER", Some("Groceries"), Grocery, 0.35, 2500, 16000),
        s("EXAMPLE FRESH MARKET", Some("Groceries"), Grocery, 0.2, 1500, 9000),
        s("DEMO BULK FOODS", Some("Groceries"), Grocery, 0.06, 8000, 30000),
        s("TEST CORNER STORE", Some("Groceries"), Grocery, 0.3, 300, 2500),
        s("SAMPLE BAKERY", Some("Groceries"), Grocery, 0.12, 400, 1800),
        Shop { menu: COFFEE_MENU, ..s("EXAMPLE COFFEE", Some("Eating out"), Coffee, 0.6, 0, 0) },
        Shop { menu: COFFEE_MENU, ..s("SAMPLE CAFE", Some("Eating out"), Coffee, 0.3, 0, 0) },
        Shop { menu: COFFEE_MENU, ..s("DEMO ESPRESSO BAR", Some("Eating out"), Coffee, 0.2, 0, 0) },
        Shop { menu: COFFEE_MENU, ..s("TEST BEAN CAFE", Some("Eating out"), Coffee, 0.15, 0, 0) },
        s("SAMPLE NOODLE HOUSE", Some("Eating out"), Takeout, 0.08, 1500, 4500),
        s("EXAMPLE PIZZERIA", Some("Eating out"), Takeout, 0.08, 1500, 4500),
        s("DEMO SHAWARMA", Some("Eating out"), Takeout, 0.08, 1200, 3500),
        s("TEST SUSHI SPOT", Some("Eating out"), Takeout, 0.08, 2000, 6000),
        s("SAMPLE BURRITO BAR", Some("Eating out"), Takeout, 0.08, 1200, 3000),
        s("EXAMPLE CURRY KITCHEN", Some("Eating out"), Takeout, 0.08, 1800, 5000),
        s("SAMPLE BISTRO", Some("Eating out"), Restaurant, 0.05, 3000, 12000),
        s("EXAMPLE TAVERN", Some("Eating out"), Restaurant, 0.05, 3000, 12000),
        s("DEMO STEAKHOUSE", Some("Eating out"), Restaurant, 0.03, 6000, 20000),
        s("TEST DINER", Some("Eating out"), Restaurant, 0.05, 2000, 6000),
        s("SAMPLE TAPAS", Some("Eating out"), Restaurant, 0.03, 4000, 14000),
        s("EXAMPLE BRASSERIE", Some("Eating out"), Restaurant, 0.03, 4000, 15000),
        s("SAMPLE GAS BAR", Some("Car"), Gas, 0.08, 3500, 8000),
        s("DEMO FUEL STOP", Some("Car"), Gas, 0.06, 3500, 8000),
        s("EXAMPLE GAS N GO", Some("Car"), Gas, 0.04, 3500, 8000),
        Shop { menu: &[400, 600, 1200], ..s("EXAMPLE PARKING LOT", Some("Transport"), Parking, 0.1, 0, 0) },
        Shop { refund: 0.05, ..s("SAMPLE HARDWARE", Some("Shopping"), Shopping, 0.05, 1000, 25000) },
        Shop { refund: 0.05, ..s("EXAMPLE BOOKSHOP", Some("Shopping"), Shopping, 0.05, 1000, 9000) },
        Shop { refund: 0.05, ..s("DEMO HOME GOODS", Some("Shopping"), Shopping, 0.05, 1500, 20000) },
        Shop { refund: 0.08, ..s("TEST ELECTRONICS", Some("Shopping"), Shopping, 0.02, 3000, 120000) },
        Shop { refund: 0.08, ..s("SAMPLE CLOTHIER", Some("Shopping"), Shopping, 0.04, 2000, 15000) },
        Shop { refund: 0.08, ..s("EXAMPLE SHOE SHOP", Some("Shopping"), Shopping, 0.02, 4000, 18000) },
        Shop { refund: 0.03, ..s("DEMO TOY STORE", Some("Shopping"), Shopping, 0.03, 1000, 8000) },
        Shop { refund: 0.06, card: 0.95, ..s("SAMPLE MARKETPLACE", Some("Shopping"), Shopping, 0.4, 800, 9000) },
        Shop { refund: 0.03, late_alias: true, ..s("EXAMPLE GARDEN CENTRE", Some("Shopping"), Shopping, 0.03, 1500, 12000) },
        Shop { refund: 0.03, late_alias: true, ..s("TEST CRAFT SUPPLY", Some("Shopping"), Shopping, 0.04, 800, 6000) },
        s("SAMPLE PHARMACY", Some("Health"), Health, 0.1, 800, 6000),
        s("EXAMPLE DENTAL", Some("Health"), Health, 0.01, 8000, 30000),
        s("DEMO OPTICAL", Some("Health"), Health, 0.005, 10000, 40000),
        s("TEST PHYSIO", Some("Health"), Health, 0.02, 6000, 12000),
        s("SAMPLE FLOWER SHOP", Some("Gifts & family"), Other, 0.02, 2500, 9000),
        s("EXAMPLE AIRLINE", Some("Travel"), Other, 0.005, 20000, 90000),
        s("DEMO HOTEL", Some("Travel"), Other, 0.005, 15000, 60000),
    ];
    // Never sorted: no shop name, no category.
    for (b, menu) in [
        ("SAMPLE KIOSK", &[][..]), ("EXAMPLE VENDING", &[250, 300][..]), ("DEMO POPUP SHOP", &[][..]), ("TEST MARKET STALL", &[][..]),
        ("SAMPLE FOOD TRUCK", &[][..]), ("EXAMPLE ARCADE", &[][..]), ("DEMO CAR WASH", &[1500, 2000][..]), ("TEST LAUNDROMAT", &[650][..]),
        ("SAMPLE BARBER", &[3500][..]), ("EXAMPLE CINEMA", &[1499, 2998][..]),
    ] {
        v.push(Shop { menu, ..s(b, None, Kind::Other, 0.06, 500, 6000) });
    }
    v
}

const CITIES: &[&str] = &["OTTAWA ON", "KANATA ON", "NEPEAN ON", "ORLEANS ON", "BARRHAVEN ON"];

fn title(s: &str) -> String {
    s.split(' ').map(|w| { let l = w.to_lowercase(); let mut c = l.chars(); c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() }).collect::<Vec<_>>().join(" ")
}

/// Messy statement text for one visit.
fn messy(r: &mut Rng, base: &str, stores: &[u32]) -> String {
    let n = *r.pick(stores);
    match r.range(0, 5) {
        0 | 1 => format!("{base} #{n:04} {}", r.pick(CITIES)),
        2 => format!("{base} {n:04}"),
        3 => format!("SQ *{base}"),
        4 => title(base),
        _ => format!("{base}  {}", r.pick(CITIES)),
    }
}

// ---------------------------------------------------------------- ground truth

#[derive(Clone, Copy, PartialEq, Debug)]
enum G {
    Spend,
    Refund,
    Income,
    Transfer,
}

#[derive(Clone, Debug)]
struct Row {
    acct: usize,
    on: NaiveDate,
    minor: i64,
    cp: String,
    g: G,
    /// The category the person gave it (shop name or bank wording); None = unsorted.
    cat: Option<&'static str>,
    shop: Option<usize>,
    sref: String,
}

const ACCTS: &[(&str, AccountKind, &str, i64)] = &[
    ("chq", AccountKind::Chequing, "CAD", 300_000),
    ("sav", AccountKind::Savings, "CAD", 1_000_000),
    ("card", AccountKind::CreditCard, "CAD", 0),
    ("loc", AccountKind::LineOfCredit, "CAD", -500_000),
    ("usd", AccountKind::CreditCard, "USD", 0),
];
const CHQ: usize = 0;
const SAV: usize = 1;
const CARD: usize = 2;
const LOC: usize = 3;
const USD: usize = 4;

struct Sub {
    raw: &'static str,
    key: &'static str,
    cat: &'static str,
    acct: usize,
    day: u32,
    price: i64,
    new_price: i64,
    change_month: i32,
    yearly: bool,
}

fn subs() -> Vec<Sub> {
    let m = |raw, key, cat, acct, day, price, new_price, change_month| Sub { raw, key, cat, acct, day, price, new_price, change_month, yearly: false };
    vec![
        m("STREAMFLIX EXAMPLE.COM", "streamflix", "Subscriptions", CARD, 15, 1299, 1649, 20),
        m("SAMPLE MUSIC SVC", "sample music", "Subscriptions", CARD, 9, 1099, 1199, 14),
        m("DEMO CLOUD STORAGE", "demo cloud", "Subscriptions", CARD, 3, 399, 399, 0),
        m("EXAMPLE GYM CLUB", "example gym", "Health", CHQ, 1, 4999, 5499, 24),
        m("SAMPLE MOBILE WIRELESS", "sample mobile", "Internet & phone", CHQ, 18, 6500, 6500, 0),
        m("SAMPLE NET PROVIDER", "sample net", "Internet & phone", CHQ, 12, 8500, 9000, 30),
        m("SAMPLE HOME INSURANCE", "sample home", "Insurance", CHQ, 25, 3210, 3210, 0),
        Sub { yearly: true, ..m("DEMO NEWS DIGITAL", "demo news", "Subscriptions", CARD, 3, 9900, 9900, 0) },
    ]
}

struct World {
    rows: Vec<Row>,
    /// (account, month) -> rows imported in that file (incl. 3 days of overlap for the card).
    files: BTreeMap<(String, usize), Vec<usize>>,
    double_charges: Vec<usize>,
    overlap_rows: usize,
    shops: Vec<Shop>,
}

fn ym(d: NaiveDate) -> String {
    format!("{:04}-{:02}", d.year(), d.month())
}

fn generate(start: NaiveDate, end: NaiveDate) -> World {
    let mut r = Rng(0x5EED_1234_ABCD_9876);
    let shops = shops();
    for sh in &shops {
        for probe in [sh.base.to_string(), format!("{} #0042 OTTAWA ON", sh.base), title(sh.base)] {
            assert!(lt_money::merchants::brand(&probe).is_none(), "made-up name {probe} hits a real brand pattern; pick another");
        }
    }
    let stores: Vec<Vec<u32>> = shops.iter().map(|_| (0..r.range(1, 3)).map(|_| r.range(10, 9999) as u32).collect()).collect();
    let subs = subs();
    let mut rows: Vec<Row> = vec![];
    let mut seq = 0usize;
    let mut add = |rows: &mut Vec<Row>, acct: usize, on: NaiveDate, minor: i64, cp: String, g: G, cat: Option<&'static str>, shop: Option<usize>| -> usize {
        seq += 1;
        rows.push(Row { acct, on, minor, cp, g, cat, shop, sref: format!("row:{}:{seq}", ACCTS[acct].0) });
        rows.len() - 1
    };
    const MULT: f64 = 2.7; // a two-adult household, busy cards
    let mut double_charges = vec![];
    let mut refunds_due: Vec<(NaiveDate, usize)> = vec![]; // (day, row it refunds)
    let mut pay = 245_000i64;
    let mut day = start;
    let first_payday = d("2024-01-05");
    let mut sav_bal = ACCTS[SAV].3;
    let mut loc_bal = ACCTS[LOC].3;
    let mut month_idx = 0i32;
    while day <= end {
        let first_of_month = day.day() == 1;
        if first_of_month && day != start {
            month_idx += 1;
        }
        // Pay every second Friday, a raise each January.
        if (day - first_payday).num_days() >= 0 && (day - first_payday).num_days() % 14 == 0 {
            if day.month() == 1 && day.day() <= 14 && day.year() > 2024 {
                pay = pay * 103 / 100;
            }
            add(&mut rows, CHQ, day, pay, "PAYROLL DEPOSIT EXAMPLE CORP".into(), G::Income, Some("Salary"), None);
            // Payday: 400.00 to savings.
            add(&mut rows, CHQ, day, -40_000, "TRANSFER TO SAVINGS 1234".into(), G::Transfer, None, None);
            add(&mut rows, SAV, day, 40_000, "TRANSFER FROM CHEQUING 5678".into(), G::Transfer, None, None);
            sav_bal += 40_000;
        }
        if first_of_month {
            let rent = if month_idx < 18 { 185_000 } else { 199_500 };
            add(&mut rows, CHQ, day, -rent, "RENT SAMPLE PROPERTY MGMT".into(), G::Spend, Some("Rent / mortgage"), None);
        }
        // Bank fee, savings interest, line of credit interest at month end.
        if (day + Duration::days(1)).day() == 1 {
            add(&mut rows, CHQ, day, -495, "MONTHLY FEE".into(), G::Spend, Some("Fees"), None);
            let int = sav_bal * 2 / 1000;
            add(&mut rows, SAV, day, int, "INTEREST PAID".into(), G::Income, None, None);
            sav_bal += int;
            let li = (-loc_bal) * 8 / 1000;
            if li > 0 {
                add(&mut rows, LOC, day, -li, "INTEREST CHARGE".into(), G::Spend, Some("Fees"), None);
                loc_bal -= li;
            }
        }
        // Line of credit: 250.00 paid down on the 5th; an advance every 4th month.
        if day.day() == 5 {
            add(&mut rows, CHQ, day, -25_000, "LOC PAYMENT SAMPLE BANK".into(), G::Transfer, None, None);
            add(&mut rows, LOC, day + Duration::days(1), 25_000, "PAYMENT RECEIVED".into(), G::Transfer, Some("Card payment"), None);
            loc_bal += 25_000;
            if month_idx % 4 == 3 {
                add(&mut rows, LOC, day + Duration::days(2), -150_000, "ADVANCE TO CHEQUING".into(), G::Transfer, None, None);
                add(&mut rows, CHQ, day + Duration::days(2), 150_000, "LOC ADVANCE".into(), G::Transfer, None, None);
                loc_bal -= 150_000;
            }
        }
        // Savings back to chequing twice a year.
        if day.day() == 10 && (day.month() == 6 || day.month() == 12) {
            add(&mut rows, SAV, day, -200_000, "TRANSFER TO CHEQUING 1234".into(), G::Transfer, None, None);
            add(&mut rows, CHQ, day, 200_000, "TRANSFER FROM SAVINGS 5678".into(), G::Transfer, None, None);
            sav_bal -= 200_000;
        }
        // Card: pay last month's statement on the 22nd; the card shows it the next day.
        if day.day() == 22 {
            let prev_start = (day.with_day(1).unwrap() - Duration::days(1)).with_day(1).unwrap();
            let prev_end = day.with_day(1).unwrap() - Duration::days(1);
            let owed: i64 = -rows.iter().filter(|x| x.acct == CARD && x.on >= prev_start && x.on <= prev_end).map(|x| x.minor).sum::<i64>();
            if owed > 0 {
                add(&mut rows, CHQ, day, -owed, "PAYMENT - SAMPLE BANK VISA".into(), G::Transfer, Some("Card payment"), None);
                add(&mut rows, CARD, day + Duration::days(1), owed, "PAYMENT THANK YOU".into(), G::Transfer, Some("Card payment"), None);
            }
        }
        // Subscriptions and bills.
        for sb in &subs {
            let due = if sb.yearly { day.month() == 3 && day.day() == sb.day } else { day.day() == sb.day };
            if due {
                let price = if sb.change_month > 0 && month_idx >= sb.change_month { sb.new_price } else { sb.price };
                add(&mut rows, sb.acct, day, -price, sb.raw.into(), G::Spend, Some(sb.cat), None);
            }
        }
        // A few US-dollar web orders.
        if r.chance(0.03) {
            add(&mut rows, USD, day, -r.range(1500, 9000), "EXAMPLE US WEBSTORE".into(), G::Spend, None, None);
        }
        // Commutes: two fares on most weekdays.
        if !matches!(day.weekday(), Weekday::Sat | Weekday::Sun) && r.chance(0.7) {
            for _ in 0..2 {
                add(&mut rows, CARD, day, -370, "SAMPLE TRANSIT FARE".into(), G::Spend, None, None);
            }
        }
        // Shops.
        for (i, sh) in shops.iter().enumerate() {
            for _ in 0..r.poisson(sh.rate * MULT) {
                let minor = if sh.menu.is_empty() { r.range(sh.lo, sh.hi) } else { *r.pick(sh.menu) };
                let acct = if r.chance(sh.card) { CARD } else { CHQ };
                let cp = messy(&mut r, sh.base, &stores[i]);
                let at = add(&mut rows, acct, day, -minor, cp, G::Spend, sh.cat, Some(i));
                if r.chance(sh.refund) {
                    refunds_due.push((day + Duration::days(r.range(3, 20)), at));
                }
                // A real double charge now and then (same file, same day, same amount).
                if acct == CARD && matches!(sh.kind, Kind::Grocery | Kind::Restaurant | Kind::Shopping) && r.chance(0.004) {
                    let again = rows[at].clone();
                    let k = add(&mut rows, again.acct, again.on, again.minor, again.cp, G::Spend, again.cat, again.shop);
                    double_charges.push(k);
                }
            }
        }
        // Refunds that come back today.
        let today_refunds: Vec<usize> = refunds_due.iter().filter(|x| x.0 == day).map(|x| x.1).collect();
        refunds_due.retain(|x| x.0 != day);
        for at in today_refunds {
            let o = rows[at].clone();
            add(&mut rows, o.acct, day, -o.minor, o.cp, G::Refund, o.cat, o.shop);
        }
        day += Duration::days(1);
    }
    assert!(rows.iter().all(|x| x.on <= end), "nothing after the last day");
    // Statement files: one per account per month; card files repeat the last 3 days of the month before.
    let months: Vec<NaiveDate> = {
        let mut m = vec![];
        let mut x = start;
        while x <= end {
            m.push(x);
            x = x.checked_add_months(chrono::Months::new(1)).unwrap();
        }
        m
    };
    let mut files: BTreeMap<(String, usize), Vec<usize>> = BTreeMap::new();
    let mut overlap_rows = 0;
    for (mi, m) in months.iter().enumerate() {
        let (f, t) = (*m, lt_money::month_end(*m));
        for (a, _) in ACCTS.iter().enumerate() {
            let mut list: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].acct == a && rows[i].on >= f && rows[i].on <= t).collect();
            if a == CARD && mi > 0 {
                let over: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].acct == a && rows[i].on < f && rows[i].on >= f - Duration::days(3)).collect();
                overlap_rows += over.len();
                list.splice(0..0, over);
            }
            if !list.is_empty() {
                files.insert((ACCTS[a].0.to_string(), mi), list);
            }
        }
    }
    World { rows, files, double_charges, overlap_rows, shops }
}

// ---------------------------------------------------------------- timing

struct Timer(Vec<(String, f64, f64)>);
impl Timer {
    /// First call and best of three more, in ms.
    fn time<T>(&mut self, name: &str, mut f: impl FnMut() -> T) -> T {
        let t = Instant::now();
        let out = f();
        let first = t.elapsed().as_secs_f64() * 1000.0;
        let mut best = first;
        for _ in 0..if first > 2000.0 { 0 } else { 2 } {
            let t = Instant::now();
            let _ = f();
            best = best.min(t.elapsed().as_secs_f64() * 1000.0);
        }
        println!("{:<44} {:>9.1} {:>9.1}{}", name, first, best, if best > 300.0 { "  SLOW" } else { "" });
        self.0.push((name.to_string(), first, best));
        out
    }
}

// ---------------------------------------------------------------- the test

#[test]
#[ignore = "slow: made-up 3-year vault"]
fn three_year_vault_is_fast_and_adds_up() {
    let start = d("2024-01-01");
    let end = d("2026-12-10");
    let today = end;
    let w = generate(start, end);
    let rows = &w.rows;
    println!("generated {} rows ({} double charges, {} card overlap rows)", rows.len(), w.double_charges.len(), w.overlap_rows);

    {
        let names: Vec<&str> = rows.iter().take(2000).map(|r| r.cp.as_str()).collect();
        let t0 = Instant::now();
        let n: usize = names.iter().map(|x| lt_money::merchants::clean_name(x).len()).sum();
        println!("clean_name: {:.1} us per call ({n})", t0.elapsed().as_secs_f64() * 1e6 / names.len() as f64);
    }
    let path = std::env::temp_dir().join(format!("lt-scale-{}.db", std::process::id()));
    let cleanup = |p: &std::path::Path| {
        for ext in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{ext}", p.display()));
        }
    };
    cleanup(&path);
    let mut v = Vault::open(&path, &[7u8; 32], "dev-scale", features()).unwrap();
    seed(&mut v);
    for (id, kind, cur, opening) in ACCTS {
        let c = Currency::new(cur).unwrap();
        v.execute(CoreCmd::CreateAccount { account: Account { id: (*id).into(), name: (*id).into(), institution: None, kind: *kind, currency: c, opening: Money::from_minor(*opening, c), opening_date: start } }.into_command()).unwrap();
    }
    // Shop names the person gave (all but the "late" ones, which come after import).
    let alias = |v: &mut Vault, sh: &Shop| {
        v.execute(MoneyCmd::SetMerchantAlias { id: format!("al-{}", sh.base), pattern: sh.base.into(), name: title(sh.base), category_id: sh.cat.map(cat_id) }.into_command()).unwrap()
    };
    for sh in w.shops.iter().filter(|s| s.cat.is_some() && !s.late_alias) {
        alias(&mut v, sh);
    }
    for (i, sb) in subs().iter().enumerate() {
        if sb.cat != "Insurance" {
            v.execute(MoneyCmd::SetMerchantAlias { id: format!("sub-{i}"), pattern: sb.raw.into(), name: title(sb.raw), category_id: Some(cat_id(sb.cat)) }.into_command()).unwrap();
        }
    }
    v.execute(MoneyCmd::SetMerchantAlias { id: "rent".into(), pattern: "SAMPLE PROPERTY".into(), name: "Landlord".into(), category_id: Some(cat_id("Rent / mortgage")) }.into_command()).unwrap();

    // Import month by month, matching after each month as the app does.
    let mut t = Timer(vec![]);
    println!("{:<44} {:>9} {:>9}", "function", "first ms", "best ms");
    let to_new = |r: &Row| NewTxn { posted_on: r.on, amount: Money::from_minor(r.minor, Currency::new(ACCTS[r.acct].2).unwrap()), counterparty: Some(r.cp.clone()), memo: None, source_ref: Some(r.sref.clone()), decided: None };
    let (mut inserted, mut skipped) = (0usize, 0usize);
    let t_import = Instant::now();
    let mut slowest_import = 0f64;
    let mut match_ms = vec![];
    let months: BTreeMap<usize, Vec<(String, Vec<usize>)>> = w.files.iter().fold(BTreeMap::new(), |mut m, ((a, mi), l)| {
        m.entry(*mi).or_default().push((a.clone(), l.clone()));
        m
    });
    for (mi, files) in &months {
        for (a, list) in files {
            let t0 = Instant::now();
            let out = v.execute(MoneyCmd::ImportTransactions { account_id: a.clone(), rows: list.iter().map(|&i| to_new(&rows[i])).collect(), source_kind: "csv".into(), batch_id: format!("b-{a}-{mi}"), statement: None, skipped_locked: 0 }.into_command()).unwrap();
            slowest_import = slowest_import.max(t0.elapsed().as_secs_f64() * 1000.0);
            inserted += out.inserted;
            skipped += out.skipped_duplicates;
        }
        let t0 = Instant::now();
        lt_capture::reconcile::find_matches(&mut v).unwrap();
        match_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    let import_ms = t_import.elapsed().as_secs_f64() * 1000.0;
    // One month of chequing again, as an OFX file: every line is already in.
    let june = w.files.iter().find(|((a, mi), _)| a == "chq" && *mi == 17).unwrap().1.clone();
    let ofx: Vec<NewTxn> = june.iter().map(|&i| NewTxn { source_ref: Some(format!("fitid:{i}")), ..to_new(&rows[i]) }).collect();
    let o = v.execute(MoneyCmd::ImportTransactions { account_id: "chq".into(), rows: ofx, source_kind: "ofx".into(), batch_id: "ofx-june".into(), statement: None, skipped_locked: 0 }.into_command()).unwrap();
    // Late shop names sort past lines.
    for sh in w.shops.iter().filter(|s| s.late_alias) {
        alias(&mut v, sh);
    }
    lt_capture::reconcile::find_matches(&mut v).unwrap();
    v.execute(MoneyCmd::SaveGoal { id: "g1".into(), name: "Trip".into(), target: cad(2_000_000), by: Some(d("2027-12-01")), account_ids: vec!["sav".into()] }.into_command()).unwrap();
    let rate = FxRate { from: Currency::new("USD").unwrap(), to: Currency::CAD, rate: Decimal::from_str("1.36").unwrap(), as_of: d("2026-12-01"), source: "made up".into() };
    let rates = vec![rate];
    let q = |kind: &str, about: Option<&str>| lt_ask::Question { kind: kind.into(), from: Some(d("2026-11-01")), to: Some(d("2026-12-01")), when: Some("last month".into()), about: about.map(Into::into), ..Default::default() };
    // ------------------------------------------------ timings: what each page calls
    let cur = Currency::CAD;
    let first = today.with_day(1).unwrap();
    let from3 = first.checked_sub_months(chrono::Months::new(2)).unwrap();
    t.time("radar::run (briefing)", || lt_radar::run(&mut v, chrono::Utc::now(), today, 10).unwrap().len());
    t.time("insights::briefing", || lt_insights::briefing(&v, today, cur, &rates).unwrap().accounts.len());
    t.time("insights::net_worth", || lt_insights::net_worth(&v, today, cur, &rates).unwrap().net.minor);
    t.time("insights::cash_forecast 60d", || lt_insights::cash_forecast(&v, today, 60, cur).unwrap().len());
    t.time("money::account_balances", || lt_money::account_balances(&v, today).unwrap().len());
    t.time("insights::pace", || lt_insights::pace(&v, today, cur).is_ok());
    t.time("insights::why", || lt_insights::why::why(&v, today, cur).is_ok());
    t.time("health::health", || lt_insights::health::health(&v, today, cur, &rates, 0).unwrap().len());
    t.time("health::net_worth_change", || lt_insights::health::net_worth_change(&v, first, today, cur, &rates).is_ok());
    t.time("health::buffer_days", || lt_insights::health::buffer_days(&v, today, cur).is_ok());
    t.time("cash_flow page (flow+by_category)", || (lt_money::cash_flow(&v, first, today, cur).unwrap().net.minor, lt_money::spending_by_category(&v, first, today, cur).unwrap().len()));
    t.time("spending: monthly_totals 12", || lt_money::spending::monthly_totals(&v, 12, today, cur).unwrap().len());
    t.time("spending: merchants 3 mo", || lt_money::spending::merchants(&v, from3, today, cur, 25).unwrap().len());
    t.time("spending: subscriptions", || lt_money::spending::subscriptions(&v, today, cur).unwrap().items.len());
    t.time("spending: weekday_spend", || lt_money::spending::weekday_spend(&v, from3, today, cur).unwrap()[0]);
    t.time("spending: recurring_income", || lt_money::spending::recurring_income(&v, today, cur).unwrap().len());
    t.time("spending dashboard (all six)", || {
        (lt_money::spending::monthly_totals(&v, 12, today, cur).unwrap().len(), lt_money::spending::merchants(&v, from3, today, cur, 25).unwrap().len(), lt_money::spending::subscriptions(&v, today, cur).unwrap().items.len(),
         lt_money::spending::weekday_spend(&v, from3, today, cur).unwrap()[0], lt_money::spending_by_category(&v, from3, today, cur).unwrap().len(), lt_money::spending::recurring_income(&v, today, cur).unwrap().len())
    });
    t.time("money::recurring_all 400", || lt_money::recurring_all(&v, 400, today).unwrap().len());
    t.time("money::recurring_charges 800 (deadlines)", || lt_money::recurring_charges(&v, 800, today).unwrap().len());
    t.time("money::budget_status", || lt_money::budget_status(&v, "2026-12").unwrap().len());
    t.time("goals::all", || lt_money::goals::all(&v, today).unwrap().len());
    t.time("goals::available", || lt_money::goals::available(&v, today, cur).unwrap().free.minor);
    t.time("found::money_found (month)", || lt_insights::found::money_found(&v, first, today, cur).unwrap().items.len());
    t.time("coverage 12", || lt_money::coverage::coverage(&v, today, 12).unwrap().len());
    t.time("radar::alerts", || lt_radar::alerts(&v, false).unwrap().len());
    t.time("reconcile::find_matches (matches page)", || lt_capture::reconcile::find_matches(&mut v).unwrap().len());
    for (label, qq) in [
        ("ask: spent last month", q("spend", None)),
        ("ask: groceries last month", q("spend", Some("groceries"))),
        ("ask: coffee last month", q("spend", Some("coffee"))),
        ("ask: unknown shop", q("spend", Some("yachts"))),
        ("ask: refunds 90d", lt_ask::Question { kind: "refund".into(), ..Default::default() }),
        ("ask: refunds 3 years", lt_ask::Question { kind: "refund".into(), from: Some(start), ..Default::default() }),
        ("ask: afford $500", lt_ask::Question { kind: "afford".into(), amount_minor: Some(50_000), amount_currency: Some("$".into()), ..Default::default() }),
        ("ask: due this month", lt_ask::Question { kind: "due".into(), when: Some("this month".into()), ..Default::default() }),
        ("ask: goal", lt_ask::Question { kind: "goal".into(), ..Default::default() }),
    ] {
        t.time(label, || lt_ask::answer(&v, today, cur, &rates, &qq).unwrap().map(|s| s.answer));
    }
    let phase = std::cell::Cell::new(Instant::now());
    let tick = |what: &str| { println!("  [{what}: {:.1} s]", phase.get().elapsed().as_secs_f64()); phase.set(Instant::now()); };

    let mut bad: Vec<String> = vec![];
    macro_rules! note {
        ($ok:expr, $msg:expr) => {
            if !$ok {
                bad.push($msg);
            }
        };
    }
    let n_txn: i64 = v.conn().query_row("SELECT COUNT(*) FROM txn", [], |r| r.get(0)).unwrap();
    println!("vault: {n_txn} txns; import {inserted} in, {skipped} skipped in {:.0} ms (slowest file {:.0} ms); find_matches per month: first {:.0} ms, last {:.0} ms", import_ms, slowest_import, match_ms[0], match_ms.last().unwrap());
    note!(skipped == w.overlap_rows, format!("import: overlap lines skipped {skipped}, expected {}", w.overlap_rows));
    note!(inserted == rows.len(), format!("import: inserted {inserted}, expected {}", rows.len()));
    note!(o.inserted == 0, format!("OFX copy of a month already in: inserted {} of {}, expected 0", o.inserted, june.len()));

    // ------------------------------------------------ what landed, per line
    struct Got {
        cat: Option<String>,
        tg: bool,
        refund_of: bool,
    }
    let got: HashMap<String, Got> = {
        let mut st = v.conn().prepare("SELECT t.source_ref, c.name, t.transfer_group IS NOT NULL, t.refund_of IS NOT NULL FROM txn t LEFT JOIN category c ON c.id=t.category_id WHERE t.source_kind='csv'").unwrap();
        let r = st.query_map([], |r| Ok((r.get::<_, String>(0)?, Got { cat: r.get(1)?, tg: r.get(2)?, refund_of: r.get(3)? }))).unwrap().map(|x| x.unwrap()).collect();
        r
    };
    let mut wrong_transfer = vec![];
    let mut missed_transfer = vec![];
    let mut cat_wrong: HashMap<String, usize> = HashMap::new();
    for r in rows {
        let g = &got[&r.sref];
        if r.g == G::Transfer && !g.tg && !matches!(r.cat, Some("Card payment")) {
            missed_transfer.push(r);
        }
        if r.g != G::Transfer && g.tg {
            wrong_transfer.push(r);
        }
        if r.g == G::Spend && r.acct != USD && r.cat != g.cat.as_deref() && !g.tg {
            *cat_wrong.entry(format!("{} -> {:?} (want {:?})", r.cp.split(" #").next().unwrap_or(""), g.cat, r.cat)).or_default() += 1;
        }
    }
    let unlinked_transfers = rows.iter().filter(|r| r.g == G::Transfer && !got[&r.sref].tg).count();
    let refunds_linked = rows.iter().filter(|r| r.g == G::Refund && got[&r.sref].refund_of).count();
    let n_refunds = rows.iter().filter(|r| r.g == G::Refund).count();
    println!("transfers: {} lines, {} not linked; refunds: {} lines, {} linked to their purchase", rows.iter().filter(|r| r.g == G::Transfer).count(), unlinked_transfers, n_refunds, refunds_linked);
    note!(wrong_transfer.is_empty(), format!("{} non-transfer lines linked as transfers, e.g. {:?}", wrong_transfer.len(), wrong_transfer.iter().take(3).map(|r| (&r.cp, r.on, r.minor, r.g)).collect::<Vec<_>>()));
    note!(missed_transfer.is_empty(), format!("{} transfer lines not linked and not in a transfer category, e.g. {:?}", missed_transfer.len(), missed_transfer.iter().take(4).map(|r| (&r.cp, r.on, r.minor)).collect::<Vec<_>>()));
    let mut cw: Vec<_> = cat_wrong.into_iter().collect();
    cw.sort_by(|a, b| b.1.cmp(&a.1));
    note!(cw.is_empty(), format!("category differs from the shop name's category: {:?}", cw.iter().take(6).collect::<Vec<_>>()));

    tick("per-line checks");
    // ------------------------------------------------ month by month
    let cad_acct = |a: usize| ACCTS[a].2 == "CAD";
    let mut m = start;
    let mut month_bad = 0;
    let mut identity_off = vec![];
    while m <= end {
        let me = lt_money::month_end(m).min(end);
        let inm = |r: &&Row| r.on >= m && r.on <= me && cad_acct(r.acct);
        let income: i64 = rows.iter().filter(inm).filter(|r| r.g == G::Income).map(|r| r.minor).sum();
        let spent: i64 = rows.iter().filter(inm).filter(|r| r.g == G::Spend).map(|r| -r.minor).sum();
        let back: i64 = rows.iter().filter(inm).filter(|r| r.g == G::Refund).map(|r| r.minor).sum();
        let all: i64 = rows.iter().filter(inm).map(|r| r.minor).sum();
        let f = lt_money::cash_flow(&v, m, me, Currency::CAD).unwrap();
        if f.income.minor != income || f.expenses.minor != spent - back {
            month_bad += 1;
            if month_bad <= 3 {
                bad.push(format!("cash_flow {}: income {} (want {income}), expenses {} (want {} = {spent} spent - {back} refunded)", ym(m), f.income.minor, f.expenses.minor, spent - back));
            }
        }
        // Change in balances (all CAD money accounts) = income - expenses.
        if all != f.net.minor {
            identity_off.push(format!("{}: balances moved {all}, cash_flow net {}", ym(m), f.net.minor));
        }
        // Categories (spending_by_category counts money out; refunds only if linked).
        let by = lt_money::spending_by_category(&v, m, me, Currency::CAD).unwrap();
        let mut want: HashMap<&str, i64> = HashMap::new();
        for r in rows.iter().filter(inm).filter(|r| r.g == G::Spend || r.g == G::Refund) {
            *want.entry(r.cat.unwrap_or("Uncategorized")).or_default() -= r.minor;
        }
        for (name, w_) in &want {
            let g = by.iter().find(|c| c.name == *name).map(|c| c.spent.minor).unwrap_or(0);
            if g != *w_ && m == d("2026-11-01") {
                bad.push(format!("spending_by_category 2026-11 {name}: {g}, want {w_} (net of refunds)"));
            }
        }
        m = m.checked_add_months(chrono::Months::new(1)).unwrap();
    }
    if month_bad > 3 {
        bad.push(format!("cash_flow differs in {month_bad} of 36 months"));
    }
    note!(identity_off.is_empty(), format!("cash-flow identity off in {} months: {:?}", identity_off.len(), identity_off.iter().take(4).collect::<Vec<_>>()));
    // Whole range: identity must close once both legs of every transfer are inside it.
    {
        let all: i64 = rows.iter().filter(|r| cad_acct(r.acct)).map(|r| r.minor).sum();
        let f = lt_money::cash_flow(&v, start, end, Currency::CAD).unwrap();
        note!(all == f.net.minor, format!("cash-flow identity, whole 3 years: balances moved {all}, cash_flow net {} (diff {})", f.net.minor, f.net.minor - all));
        let unc = rows.iter().filter(|r| cad_acct(r.acct) && r.g != G::Transfer && got[&r.sref].cat.is_none()).count() as i64;
        let unc_want = rows.iter().filter(|r| cad_acct(r.acct) && r.g == G::Spend && r.cat.is_none()).count() as i64;
        note!(f.uncategorized_count == unc_want, format!("uncategorized_count 3 yrs: {} (lines with no category: {unc}; unsorted purchases only: {unc_want})", f.uncategorized_count));
    }

    tick("month-by-month cash_flow/by_category x36");
    // ------------------------------------------------ net worth
    let bal = |a: usize| ACCTS[a].3 + rows.iter().filter(|r| r.acct == a).map(|r| r.minor).sum::<i64>();
    let usd_cad = (bal(USD) as f64 * 1.36).round() as i64;
    let nw_want = bal(CHQ) + bal(SAV) + bal(CARD) + bal(LOC) + usd_cad;
    let nw = lt_insights::net_worth(&v, today, Currency::CAD, &rates).unwrap();
    note!((nw.net.minor - nw_want).abs() <= 1, format!("net_worth: {} want {nw_want}", nw.net.minor));
    for (a, (id, ..)) in ACCTS.iter().enumerate() {
        let b = lt_money::account_balances(&v, today).unwrap().into_iter().find(|x| x.id == *id).unwrap();
        note!(b.balance.minor == bal(a), format!("balance {id}: {} want {}", b.balance.minor, bal(a)));
    }

    tick("net worth");
    // ------------------------------------------------ repeating charges
    let rec = lt_money::recurring_charges(&v, 400, today).unwrap();
    for sb in subs() {
        let hit = rec.iter().find(|x| x.counterparty.to_lowercase().contains(sb.key));
        match (hit, sb.yearly) {
            (None, false) => bad.push(format!("recurring: {} not found", sb.raw)),
            (Some(x), false) => note!(x.latest.minor == sb.new_price, format!("recurring {}: latest {} want {}", sb.raw, x.latest.minor, sb.new_price)),
            _ => {}
        }
    }
    let ren = lt_money::recurring_charges(&v, 800, d("2027-02-10")).unwrap();
    note!(ren.iter().any(|x| x.counterparty.to_lowercase().contains("demo news")), format!("yearly DEMO NEWS DIGITAL (Mar 3 2024/25/26) not found by recurring_charges(800, 2027-02-10): the renewal heads-up can't fire"));
    note!(rec.iter().any(|x| x.counterparty.to_lowercase().contains("rent")), "recurring: rent not found".into());
    let known = ["streamflix", "sample music", "demo cloud", "example gym", "sample mobile", "sample net", "sample home", "rent", "fee"];
    let extra: Vec<_> = rec.iter().filter(|x| !known.iter().any(|k| x.counterparty.to_lowercase().contains(k))).map(|x| format!("{} {}d {}", x.counterparty, x.cadence_days, x.typical.minor)).collect();
    note!(extra.is_empty(), format!("recurring: {} found that aren't bills: {:?}", extra.len(), extra));
    let inc = lt_money::spending::recurring_income(&v, today, Currency::CAD).unwrap();
    note!(inc.iter().any(|x| x.cadence_days == 14), format!("recurring_income: payroll every 14 days not found: {:?}", inc.iter().map(|x| (&x.payee, x.cadence_days)).collect::<Vec<_>>()));

    // Price change shows in money found that month.
    let pf = lt_insights::found::money_found(&v, d("2025-09-01"), d("2025-09-30"), Currency::CAD).unwrap();
    note!(pf.items.iter().any(|i| matches!(i.kind, lt_insights::found::FoundKind::PriceUp) && i.title.to_lowercase().contains("streamflix")), "money_found 2025-09: Streamflix price rise (12.99 -> 16.49) not shown".into());

    tick("recurring checks");
    // ------------------------------------------------ duplicates
    let mut dup_found = 0;
    let mut dup_flagged = 0;
    let mut dup_flagged_amt = 0;
    let mut m = start;
    let dc_ids: HashSet<&str> = w.double_charges.iter().map(|&i| rows[i].sref.as_str()).collect();
    while m <= end {
        let me = lt_money::month_end(m);
        let f = lt_insights::found::money_found(&v, m, me, Currency::CAD).unwrap();
        for it in f.items.iter().filter(|i| matches!(i.kind, lt_insights::found::FoundKind::Duplicate)) {
            dup_flagged += 1;
            dup_flagged_amt += it.amount.minor;
            let refs: Vec<String> = it.txn_ids.iter().map(|id| v.conn().query_row("SELECT source_ref FROM txn WHERE id=?1", [id], |r| r.get(0)).unwrap()).collect();
            if refs.iter().any(|r| dc_ids.contains(r.as_str())) {
                dup_found += 1;
            }
        }
        m = m.checked_add_months(chrono::Months::new(1)).unwrap();
    }
    let real_amt: i64 = w.double_charges.iter().map(|&i| -rows[i].minor).sum();
    println!("duplicates: {} injected ({real_amt}), money_found flagged {dup_flagged} items ({dup_flagged_amt}), {dup_found} of them real", w.double_charges.len());
    note!(dup_found == w.double_charges.len(), format!("money_found: {dup_found} of {} real double charges found", w.double_charges.len()));
    note!(dup_flagged <= w.double_charges.len() * 2, format!("money_found: {dup_flagged} duplicate items ({dup_flagged_amt} minor) for {} real double charges ({real_amt}): bus fares and same-price coffees counted as money found", w.double_charges.len()));

    tick("money_found x36");
    // ------------------------------------------------ Ask
    let q = |kind: &str, about: Option<&str>| lt_ask::Question { kind: kind.into(), from: Some(d("2026-11-01")), to: Some(d("2026-12-01")), when: Some("last month".into()), about: about.map(Into::into), ..Default::default() };
    let nov = |r: &&Row| r.on >= d("2026-11-01") && r.on <= d("2026-11-30") && cad_acct(r.acct);
    let gro: i64 = rows.iter().filter(nov).filter(|r| r.cat == Some("Groceries") && r.g != G::Transfer).map(|r| -r.minor).sum();
    let s = lt_ask::answer(&v, today, Currency::CAD, &rates, &q("spend", Some("groceries"))).unwrap().unwrap();
    note!(s.answer == format!("{} on Groceries last month.", lt_ask::fmt(cad(gro))), format!("ask groceries: {:?}, want {}", s.answer, lt_ask::fmt(cad(gro))));
    let net: i64 = rows.iter().filter(nov).filter(|r| matches!(r.g, G::Spend | G::Refund)).map(|r| -r.minor).sum();
    let s = lt_ask::answer(&v, today, Currency::CAD, &rates, &q("spend", None)).unwrap().unwrap();
    note!(s.answer.starts_with(&lt_ask::fmt(cad(net))), format!("ask 'how much did I spend last month': {:?}, want {}", s.answer, lt_ask::fmt(cad(net))));
    let coffee_names: Vec<usize> = w.shops.iter().enumerate().filter(|(_, s)| s.kind == Kind::Coffee).map(|(i, _)| i).collect();
    let cof: i64 = rows.iter().filter(nov).filter(|r| r.shop.is_some_and(|i| coffee_names.contains(&i))).map(|r| -r.minor).sum();
    let s = lt_ask::answer(&v, today, Currency::CAD, &rates, &q("spend", Some("coffee"))).unwrap().unwrap();
    note!(s.answer.starts_with(&lt_ask::fmt(cad(cof))), format!("ask coffee: {:?}, want {} (all four coffee shops)", s.answer, lt_ask::fmt(cad(cof))));
    let r90: i64 = rows.iter().filter(|r| r.g == G::Refund && r.on > today - Duration::days(90) && cad_acct(r.acct)).map(|r| r.minor).sum();
    let s = lt_ask::answer(&v, today, Currency::CAD, &rates, &lt_ask::Question { kind: "refund".into(), ..Default::default() }).unwrap().unwrap();
    note!(s.answer.starts_with(&lt_ask::fmt(cad(r90))), format!("ask refunds 90 days: {:?}, want {}", s.answer, lt_ask::fmt(cad(r90))));
    // Shops grouped once: an unsorted shop seen with several city suffixes.
    let ms = lt_money::spending::merchants(&v, start, end, Currency::CAD, 500).unwrap();
    let kiosk: Vec<_> = ms.iter().filter(|x| x.name.to_lowercase().starts_with("sample kiosk")).map(|x| x.name.clone()).collect();
    tick("ask + merchants checks");
    note!(kiosk.len() == 1, format!("merchants: one unsorted shop (SAMPLE KIOSK) listed as {} shops: {:?}", kiosk.len(), kiosk));


    println!("\n{} mismatch(es):", bad.len());
    for b in &bad {
        println!(" - {b}");
    }
    drop(v);
    cleanup(&path);
    assert!(bad.is_empty(), "{} mismatch(es); see above", bad.len());
}
