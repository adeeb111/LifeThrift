//! Market hours and holidays, ported from an earlier desktop app.

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Utc, Weekday};
use chrono_tz::Tz;

pub struct Exchange {
    pub name: &'static str,
    pub tz: Tz,
    pub open: (u32, u32),
    pub close: (u32, u32),
    pub lunch: Option<((u32, u32), (u32, u32))>,
    /// Friday-Saturday weekend (Dhaka, Riyadh).
    pub fri_sat: bool,
}

use chrono_tz::{America, Asia, Europe};

pub const EXCHANGES: &[Exchange] = &[
    Exchange { name: "Toronto", tz: America::Toronto, open: (9, 30), close: (16, 0), lunch: None, fri_sat: false },
    Exchange { name: "New York", tz: America::New_York, open: (9, 30), close: (16, 0), lunch: None, fri_sat: false },
    Exchange { name: "London", tz: Europe::London, open: (8, 0), close: (16, 30), lunch: None, fri_sat: false },
    Exchange { name: "Frankfurt", tz: Europe::Berlin, open: (9, 0), close: (17, 30), lunch: None, fri_sat: false },
    Exchange { name: "Paris", tz: Europe::Paris, open: (9, 0), close: (17, 30), lunch: None, fri_sat: false },
    Exchange { name: "Tokyo", tz: Asia::Tokyo, open: (9, 0), close: (15, 30), lunch: Some(((11, 30), (12, 30))), fri_sat: false },
    Exchange { name: "Hong Kong", tz: Asia::Hong_Kong, open: (9, 30), close: (16, 0), lunch: Some(((12, 0), (13, 0))), fri_sat: false },
    Exchange { name: "Mumbai", tz: Asia::Kolkata, open: (9, 15), close: (15, 30), lunch: None, fri_sat: false },
    Exchange { name: "Dhaka", tz: Asia::Dhaka, open: (10, 0), close: (14, 30), lunch: None, fri_sat: true },
];

/// Exchange from the symbol's suffix (.TO Toronto, .L London...); no suffix = New York.
pub fn venue(symbol: &str) -> &'static str {
    let u = symbol.to_uppercase();
    for (suf, v) in [(".TO", "Toronto"), (".V", "Toronto"), (".NE", "Toronto"), (".CN", "Toronto"), (".L", "London"), (".T", "Tokyo"), (".HK", "Hong Kong"), (".NS", "Mumbai"), (".BO", "Mumbai"), (".DE", "Frankfurt"), (".F", "Frankfurt"), (".PA", "Paris")] {
        if u.ends_with(suf) {
            return v;
        }
    }
    "New York"
}

pub fn is_crypto(symbol: &str) -> bool {
    matches!(symbol, "BTCUSD" | "ETHUSD")
}

pub fn valid_symbol(s: &str) -> bool {
    !s.is_empty() && s.len() <= 20 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '^' | '.' | '=' | '-'))
}

fn nth_weekday(y: i32, m: u32, wd: Weekday, n: u32) -> NaiveDate {
    let mut d = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or_default();
    while d.weekday() != wd {
        d += Duration::days(1);
    }
    d + Duration::days(7 * (n as i64 - 1))
}

fn last_weekday(y: i32, m: u32, wd: Weekday) -> NaiveDate {
    let next = if m == 12 { NaiveDate::from_ymd_opt(y + 1, 1, 1) } else { NaiveDate::from_ymd_opt(y, m + 1, 1) };
    let mut d = next.unwrap_or_default() - Duration::days(1);
    while d.weekday() != wd {
        d -= Duration::days(1);
    }
    d
}

pub fn easter(y: i32) -> NaiveDate {
    let (a, b, c) = (y % 19, y / 100, y % 100);
    let (d, e, f) = (b / 4, b % 4, (b + 8) / 25);
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let (i, k) = (c / 4, c % 4);
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = (h + l - 7 * m + 114) / 31;
    let day = (h + l - 7 * m + 114) % 31 + 1;
    NaiveDate::from_ymd_opt(y, month as u32, day as u32).unwrap_or_default()
}

fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap_or_default()
}

fn us_observed(h: NaiveDate) -> NaiveDate {
    match h.weekday() {
        Weekday::Sat => h - Duration::days(1),
        Weekday::Sun => h + Duration::days(1),
        _ => h,
    }
}

fn ca_observed(h: NaiveDate) -> NaiveDate {
    match h.weekday() {
        Weekday::Sat => h + Duration::days(2),
        Weekday::Sun => h + Duration::days(1),
        _ => h,
    }
}

/// Holiday name for New York ("us") or Toronto ("ca"), or None on a trading day.
pub fn holiday(d: NaiveDate, market: &str) -> Option<&'static str> {
    let y = d.year();
    if matches!(d.weekday(), Weekday::Sat | Weekday::Sun) {
        return Some("Weekend");
    }
    if d == easter(y) - Duration::days(2) {
        return Some("Good Friday");
    }
    if market == "us" {
        // New Year's on a Saturday is not moved back to Friday.
        if d == us_observed(ymd(y, 1, 1)) && d.month() == 1 { return Some("New Year's Day"); }
        if d == nth_weekday(y, 1, Weekday::Mon, 3) { return Some("Martin Luther King Jr. Day"); }
        if d == nth_weekday(y, 2, Weekday::Mon, 3) { return Some("Presidents' Day"); }
        if d == last_weekday(y, 5, Weekday::Mon) { return Some("Memorial Day"); }
        if y >= 2022 && d == us_observed(ymd(y, 6, 19)) { return Some("Juneteenth"); }
        if d == us_observed(ymd(y, 7, 4)) { return Some("Independence Day"); }
        if d == nth_weekday(y, 9, Weekday::Mon, 1) { return Some("Labor Day"); }
        if d == nth_weekday(y, 11, Weekday::Thu, 4) { return Some("Thanksgiving"); }
        if d == us_observed(ymd(y, 12, 25)) { return Some("Christmas"); }
        return None;
    }
    if d == ca_observed(ymd(y, 1, 1)) { return Some("New Year's Day"); }
    if d == nth_weekday(y, 2, Weekday::Mon, 3) { return Some("Family Day"); }
    let may25 = ymd(y, 5, 25);
    let back = match may25.weekday().num_days_from_monday() { 0 => 7, n => n };
    if d == may25 - Duration::days(back as i64) { return Some("Victoria Day"); }
    if d == ca_observed(ymd(y, 7, 1)) { return Some("Canada Day"); }
    if d == nth_weekday(y, 8, Weekday::Mon, 1) { return Some("Civic Holiday"); }
    if d == nth_weekday(y, 9, Weekday::Mon, 1) { return Some("Labour Day"); }
    if d == nth_weekday(y, 10, Weekday::Mon, 2) { return Some("Thanksgiving"); }
    let (mut xmas, mut boxing) = (ymd(y, 12, 25), ymd(y, 12, 26));
    match xmas.weekday() {
        Weekday::Sat => { xmas += Duration::days(2); boxing += Duration::days(2); }
        Weekday::Sun => { xmas += Duration::days(1); boxing += Duration::days(1); }
        _ if boxing.weekday() == Weekday::Sat => boxing += Duration::days(2),
        _ => {}
    }
    if d == xmas { return Some("Christmas"); }
    if d == boxing { return Some("Boxing Day"); }
    None
}

/// Close time: 13:00 on half days, else the exchange's normal close.
fn close_on(d: NaiveDate, x: &Exchange) -> NaiveTime {
    let half = NaiveTime::from_hms_opt(13, 0, 0).unwrap_or_default();
    let normal = NaiveTime::from_hms_opt(x.close.0, x.close.1, 0).unwrap_or_default();
    match x.name {
        "New York" => {
            let y = d.year();
            if d == nth_weekday(y, 11, Weekday::Thu, 4) + Duration::days(1) || (d.month() == 12 && d.day() == 24) || (d.month() == 7 && d.day() == 3 && us_observed(ymd(y, 7, 4)).day() == 4) {
                half
            } else {
                normal
            }
        }
        "Toronto" if d.month() == 12 && d.day() == 24 => half,
        _ => normal,
    }
}

/// Open right now? Weekends, NY/Toronto holidays, half days and lunch breaks are respected.
/// Other exchanges' holidays aren't known; their quotes just won't change those days.
pub fn open_now(symbol: &str, now: DateTime<Utc>) -> bool {
    if is_crypto(symbol) {
        return true;
    }
    let Some(x) = EXCHANGES.iter().find(|e| e.name == venue(symbol)) else { return false };
    let local = x.tz.from_utc_datetime(&now.naive_utc());
    let d = local.date_naive();
    let wd = d.weekday();
    let weekend = if x.fri_sat { matches!(wd, Weekday::Fri | Weekday::Sat) } else { matches!(wd, Weekday::Sat | Weekday::Sun) };
    if weekend {
        return false;
    }
    if x.name == "New York" && holiday(d, "us").is_some() || x.name == "Toronto" && holiday(d, "ca").is_some() {
        return false;
    }
    let t = local.time();
    let open = NaiveTime::from_hms_opt(x.open.0, x.open.1, 0).unwrap_or_default();
    if t < open || t >= close_on(d, x) {
        return false;
    }
    if let Some((a, b)) = x.lunch {
        let (a, b) = (NaiveTime::from_hms_opt(a.0, a.1, 0).unwrap_or_default(), NaiveTime::from_hms_opt(b.0, b.1, 0).unwrap_or_default());
        if t >= a && t < b {
            return false;
        }
    }
    true
}
