//! Quote connector. Ported from an earlier desktop app's markets code: same three services,
//! same field mapping, same free-plan pacing, same "only ask when it can have changed" rule.
//!
//! Rules (blueprint §11): your own key, read-only, an allowlist of hosts, no vault access.
//! This crate returns plain data; the app records it through a Command.

pub mod markets;

use chrono::{DateTime, Duration, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

#[derive(Debug, thiserror::Error)]
pub enum QuoteError {
    #[error("the price service refused the key")]
    BadKey,
    #[error("the price service says too many requests; it will try again later")]
    RateLimited,
    #[error("no price for {0} (typo, delisted, or not covered by this service)")]
    NoQuote(String),
    #[error("this service doesn't cover {0}")]
    NotCovered(String),
    #[error("couldn't reach the price service: {0}")]
    Network(String),
    #[error("host not allowed: {0}")]
    NotAllowed(String),
    #[error("{0} is turned off in Online services")]
    Off(&'static str),
}

/// Every place LifeThrift can talk to, each with its own switch (IDEA-014).
/// `get` is the only way out of the app; it checks the switch before anything is sent.
pub mod online {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Service {
        /// Stock and fund prices, with your own key.
        Prices,
        /// Bank of Canada exchange rates.
        ExchangeRates,
    }

    impl Service {
        pub const ALL: [Service; 2] = [Service::Prices, Service::ExchangeRates];
        pub fn key(self) -> &'static str {
            match self {
                Service::Prices => "prices",
                Service::ExchangeRates => "exchange_rates",
            }
        }
        pub fn label(self) -> &'static str {
            match self {
                Service::Prices => "Prices",
                Service::ExchangeRates => "Exchange rates",
            }
        }
        /// Where it goes and what it sends, in plain words.
        pub fn sends(self) -> &'static str {
            match self {
                Service::Prices => "The symbols you watch and your price-service key. Nothing about your money.",
                Service::ExchangeRates => "A request for today's rate. No key, nothing about you.",
            }
        }
        pub fn hosts(self) -> &'static [&'static str] {
            match self {
                Service::Prices => &["financialmodelingprep.com", "finnhub.io", "api.twelvedata.com"],
                Service::ExchangeRates => &["www.bankofcanada.ca"],
            }
        }
        pub fn from_key(k: &str) -> Option<Service> {
            Service::ALL.into_iter().find(|s| s.key() == k)
        }
        fn flag(self) -> &'static AtomicBool {
            match self {
                Service::Prices => &PRICES,
                Service::ExchangeRates => &FX,
            }
        }
    }

    // Both need a step from you first (a key, or the "Update rates" button).
    static PRICES: AtomicBool = AtomicBool::new(true);
    static FX: AtomicBool = AtomicBool::new(true);
    /// Requests that actually left the app (for the "nothing goes out" check).
    static SENT: AtomicUsize = AtomicUsize::new(0);

    pub fn set(s: Service, on: bool) {
        s.flag().store(on, Ordering::SeqCst);
    }
    pub fn is_on(s: Service) -> bool {
        s.flag().load(Ordering::SeqCst)
    }
    pub fn for_host(host: &str) -> Option<Service> {
        Service::ALL.into_iter().find(|s| s.hosts().contains(&host))
    }
    pub fn sent() -> usize {
        SENT.load(Ordering::SeqCst)
    }
    pub(crate) fn count() {
        SENT.fetch_add(1, Ordering::SeqCst);
    }
}

pub type Result<T> = std::result::Result<T, QuoteError>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Fmp,
    Finnhub,
    Twelve,
}

impl Provider {
    pub const ALL: [Provider; 3] = [Provider::Fmp, Provider::Finnhub, Provider::Twelve];

    pub fn label(&self) -> &'static str {
        match self {
            Provider::Fmp => "Financial Modeling Prep",
            Provider::Finnhub => "Finnhub",
            Provider::Twelve => "Twelve Data",
        }
    }

    pub fn signup(&self) -> &'static str {
        match self {
            Provider::Fmp => "https://site.financialmodelingprep.com/register",
            Provider::Finnhub => "https://finnhub.io/register",
            Provider::Twelve => "https://twelvedata.com/register",
        }
    }

    /// Short line for the key settings card (same wording as the desktop app).
    pub fn free_plan(&self) -> &'static str {
        match self {
            Provider::Fmp => "250 calls a day · shares, ETFs, TSX",
            Provider::Finnhub => "60 calls a minute · US shares",
            Provider::Twelve => "800 calls a day · US shares, crypto",
        }
    }

    /// Free-plan caps with a little headroom (kept from the desktop app).
    fn day_cap(&self) -> u32 {
        match self {
            Provider::Fmp => 230,
            Provider::Twelve => 780,
            Provider::Finnhub => u32::MAX,
        }
    }

    fn minute_cap(&self) -> usize {
        match self {
            Provider::Twelve => 8,
            Provider::Finnhub => 60,
            Provider::Fmp => usize::MAX,
        }
    }

    /// FMP covers suffixed symbols (VFV.TO); the others only plain US tickers (+ crypto on Twelve).
    pub fn covers(&self, sym: &str) -> bool {
        let plain = sym.len() <= 7
            && sym.split('.').next().is_some_and(|b| (1..=5).contains(&b.len()) && b.chars().all(|c| c.is_ascii_uppercase()))
            && (!sym.contains('.') || sym.ends_with(".A") || sym.ends_with(".B"));
        match self {
            Provider::Fmp => true,
            Provider::Finnhub => plain,
            Provider::Twelve => plain || markets::is_crypto(sym),
        }
    }
}

const ALLOWED_HOSTS: &[&str] = &["financialmodelingprep.com", "finnhub.io", "api.twelvedata.com", "www.bankofcanada.ca"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Quote {
    pub symbol: String,
    pub name: Option<String>,
    pub price: f64,
    pub change_pct: Option<f64>,
    pub day_low: Option<f64>,
    pub day_high: Option<f64>,
    pub year_low: Option<f64>,
    pub year_high: Option<f64>,
    pub currency: Option<String>,
    /// When the price was traded (from the service), not when we asked.
    pub at: DateTime<Utc>,
    pub source: Provider,
}

fn epoch(ts: Option<f64>) -> DateTime<Utc> {
    ts.filter(|t| *t > 946_684_800.0 && *t < 4_102_444_800.0)
        .and_then(|t| Utc.timestamp_opt(t as i64, 0).single())
        .unwrap_or_else(Utc::now)
}

fn num(v: &serde_json::Value, k: &str) -> Option<f64> {
    match &v[k] {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.parse().ok(),
        _ => None,
    }
    .filter(|x: &f64| x.is_finite())
}

fn sane_price(p: Option<f64>) -> Option<f64> {
    p.filter(|p| *p > 0.0 && *p < 1e7)
}

fn sane_pct(p: Option<f64>) -> Option<f64> {
    p.filter(|p| p.abs() < 1000.0)
}

pub fn parse_fmp(body: &str, sym: &str) -> Option<Quote> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let q = if v.is_array() { v.get(0)?.clone() } else { v };
    if q["symbol"].as_str()? != sym {
        return None;
    }
    Some(Quote {
        symbol: sym.into(),
        name: q["name"].as_str().map(str::to_string),
        price: sane_price(num(&q, "price"))?,
        change_pct: sane_pct(num(&q, "changePercentage")),
        day_low: num(&q, "dayLow"),
        day_high: num(&q, "dayHigh"),
        year_low: num(&q, "yearLow"),
        year_high: num(&q, "yearHigh"),
        currency: None,
        at: epoch(num(&q, "timestamp")),
        source: Provider::Fmp,
    })
}

pub fn parse_finnhub(body: &str, sym: &str) -> Option<Quote> {
    let q: serde_json::Value = serde_json::from_str(body).ok()?;
    // Finnhub answers 0 for a symbol it doesn't know.
    Some(Quote {
        symbol: sym.into(),
        name: None,
        price: sane_price(num(&q, "c"))?,
        change_pct: sane_pct(num(&q, "dp")),
        day_low: num(&q, "l"),
        day_high: num(&q, "h"),
        year_low: None,
        year_high: None,
        currency: Some("USD".into()),
        at: epoch(num(&q, "t")),
        source: Provider::Finnhub,
    })
}

pub fn parse_twelve(body: &str, sym: &str) -> Option<Quote> {
    let q: serde_json::Value = serde_json::from_str(body).ok()?;
    if q["status"] == "error" {
        return None;
    }
    Some(Quote {
        symbol: sym.into(),
        name: q["name"].as_str().or(q["instrument_name"].as_str()).map(str::to_string),
        price: sane_price(num(&q, "close"))?,
        change_pct: sane_pct(num(&q, "percent_change")),
        day_low: num(&q, "low"),
        day_high: num(&q, "high"),
        year_low: num(&q["fifty_two_week"], "low"),
        year_high: num(&q["fifty_two_week"], "high"),
        currency: q["currency"].as_str().map(str::to_string),
        at: epoch(num(&q, "timestamp")),
        source: Provider::Twelve,
    })
}

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn url(p: Provider, sym: &str, key: &str) -> String {
    match p {
        Provider::Fmp => format!("https://financialmodelingprep.com/stable/quote?symbol={}&apikey={}", enc(sym), enc(key)),
        Provider::Finnhub => format!("https://finnhub.io/api/v1/quote?symbol={}&token={}", enc(sym), enc(key)),
        Provider::Twelve => {
            let ts = match sym { "BTCUSD" => "BTC/USD", "ETHUSD" => "ETH/USD", s => s };
            format!("https://api.twelvedata.com/quote?symbol={}&apikey={}", enc(ts), enc(key))
        }
    }
}

/// Small, bounded GET to an allowlisted host. 64 KB cap, 15 s timeout.
pub fn get(u: &str) -> Result<String> {
    let host = u.strip_prefix("https://").and_then(|r| r.split('/').next()).unwrap_or("");
    if !ALLOWED_HOSTS.contains(&host) {
        return Err(QuoteError::NotAllowed(host.into()));
    }
    match online::for_host(host) {
        Some(svc) if online::is_on(svc) => {}
        Some(svc) => return Err(QuoteError::Off(svc.label())),
        None => return Err(QuoteError::NotAllowed(host.into())),
    }
    online::count();
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).redirects(0).build();
    match agent.get(u).set("User-Agent", "LifeThrift").call() {
        Ok(r) => {
            use std::io::Read;
            let mut buf = Vec::new();
            r.into_reader().take(64 * 1024).read_to_end(&mut buf).map_err(|e| QuoteError::Network(e.to_string()))?;
            Ok(String::from_utf8_lossy(&buf).into_owned())
        }
        Err(ureq::Error::Status(401 | 403, _)) => Err(QuoteError::BadKey),
        Err(ureq::Error::Status(429, _)) => Err(QuoteError::RateLimited),
        Err(ureq::Error::Status(code, _)) => Err(QuoteError::Network(format!("HTTP {code}"))),
        // Never echo the URL: it contains the key.
        Err(ureq::Error::Transport(t)) => Err(QuoteError::Network(t.kind().to_string())),
    }
}

/// One price from one service.
pub fn ask(p: Provider, key: &str, sym: &str) -> Result<Quote> {
    if !markets::valid_symbol(sym) {
        return Err(QuoteError::NoQuote(sym.into()));
    }
    if !p.covers(sym) {
        return Err(QuoteError::NotCovered(sym.into()));
    }
    let body = get(&url(p, sym, key))?;
    let lower = body.to_lowercase();
    if lower.contains("invalid api key") || lower.contains("\"error\":\"invalid") {
        return Err(QuoteError::BadKey);
    }
    match p {
        Provider::Fmp => parse_fmp(&body, sym),
        Provider::Finnhub => parse_finnhub(&body, sym),
        Provider::Twelve => parse_twelve(&body, sym),
    }
    .ok_or_else(|| QuoteError::NoQuote(sym.into()))
}

/// Bank of Canada daily rate: 1 unit of `ccy` in CAD. Free, no key.
pub fn boc_rate(ccy: &str) -> Result<(chrono::NaiveDate, f64)> {
    if ccy.len() != 3 || !ccy.chars().all(|c| c.is_ascii_uppercase()) {
        return Err(QuoteError::NoQuote(ccy.into()));
    }
    let series = format!("FX{ccy}CAD");
    let body = get(&format!("https://www.bankofcanada.ca/valet/observations/{series}/json?recent=1"))?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|_| QuoteError::NoQuote(series.clone()))?;
    let o = &v["observations"][0];
    let d = o["d"].as_str().and_then(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
    let r = o[&series]["v"].as_str().and_then(|s| s.parse::<f64>().ok());
    match (d, r) {
        (Some(d), Some(r)) if r > 0.0 => Ok((d, r)),
        _ => Err(QuoteError::NoQuote(series)),
    }
}

/// How often to refresh. Default: market close + while the app is open (the default).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pace {
    /// Minutes between refreshes while a symbol's market is open. 15 = free-plan pace.
    pub every_min: i64,
    /// Refresh while the app is closed (background). Off by default.
    pub background: bool,
}

impl Default for Pace {
    fn default() -> Self {
        Pace { every_min: 15, background: false }
    }
}

/// Keeps every service inside its free plan and skips symbols whose price can't have changed.
#[derive(Default)]
pub struct Pacer {
    fetched_at: HashMap<String, DateTime<Utc>>,
    per_minute: HashMap<Provider, VecDeque<DateTime<Utc>>>,
    per_day: HashMap<Provider, (chrono::NaiveDate, u32)>,
    no_quote: HashMap<String, (chrono::NaiveDate, u32)>,
}

impl Pacer {
    /// Worth asking now? Market open and the interval passed, or closed and no look in 12 h
    /// (one look for the closing price, then rest until it opens).
    pub fn due(&self, sym: &str, pace: &Pace, now: DateTime<Utc>) -> bool {
        let last = self.fetched_at.get(sym).copied().unwrap_or(DateTime::<Utc>::MIN_UTC);
        if now - last < Duration::minutes(pace.every_min) {
            return false;
        }
        if self.dead(sym, now) {
            return false;
        }
        markets::open_now(sym, now) || now - last >= Duration::hours(12)
    }

    pub fn room(&mut self, p: Provider, pace: &Pace, now: DateTime<Utc>) -> bool {
        let today = now.date_naive();
        if pace.every_min >= 15 {
            let d = self.per_day.entry(p).or_insert((today, 0));
            if d.0 != today {
                *d = (today, 0);
            }
            if d.1 >= p.day_cap() {
                return false;
            }
        }
        let q = self.per_minute.entry(p).or_default();
        while q.front().is_some_and(|t| now - *t >= Duration::seconds(60)) {
            q.pop_front();
        }
        q.len() < p.minute_cap()
    }

    pub fn spent(&mut self, p: Provider, sym: &str, now: DateTime<Utc>) {
        self.per_minute.entry(p).or_default().push_back(now);
        let d = self.per_day.entry(p).or_insert((now.date_naive(), 0));
        d.1 += 1;
        self.fetched_at.insert(sym.into(), now);
    }

    /// After two empty answers in a day, stop asking for that symbol until tomorrow.
    pub fn missed(&mut self, sym: &str, now: DateTime<Utc>) {
        let e = self.no_quote.entry(sym.into()).or_insert((now.date_naive(), 0));
        if e.0 != now.date_naive() {
            *e = (now.date_naive(), 0);
        }
        e.1 += 1;
    }

    pub fn dead(&self, sym: &str, now: DateTime<Utc>) -> bool {
        self.no_quote.get(sym).is_some_and(|(d, n)| *d == now.date_naive() && *n >= 2)
    }

    pub fn calls_today(&self, p: Provider, now: DateTime<Utc>) -> u32 {
        self.per_day.get(&p).filter(|d| d.0 == now.date_naive()).map(|d| d.1).unwrap_or(0)
    }
}

/// Refresh a list. Picks the first configured service that covers each symbol and has room.
pub fn refresh(symbols: &[String], keys: &[(Provider, String)], pace: &Pace, pacer: &mut Pacer, now: DateTime<Utc>) -> (Vec<Quote>, Vec<(String, String)>) {
    if !online::is_on(online::Service::Prices) {
        return (vec![], vec![]);
    }
    let mut got = vec![];
    let mut problems = vec![];
    let mut dead_providers: Vec<Provider> = vec![];
    for sym in symbols {
        if !pacer.due(sym, pace, now) {
            continue;
        }
        let Some((p, key)) = keys.iter().find(|(p, _)| !dead_providers.contains(p) && p.covers(sym) && pacer.room(*p, pace, now)) else {
            continue;
        };
        pacer.spent(*p, sym, now);
        match ask(*p, key, sym) {
            Ok(q) => got.push(q),
            Err(QuoteError::NoQuote(s)) => {
                pacer.missed(&s, now);
                problems.push((sym.clone(), "no price (check the symbol)".into()));
            }
            Err(e @ (QuoteError::BadKey | QuoteError::RateLimited)) => {
                dead_providers.push(*p);
                problems.push((sym.clone(), e.to_string()));
            }
            Err(e) => problems.push((sym.clone(), e.to_string())),
        }
    }
    (got, problems)
}
