//! Stock watchers: what the Watchlist screen shows, from stored quotes only.
//! Fetching prices is the quotes connector's job (connectors/quotes); this never goes online.

use chrono::{DateTime, Duration, Utc};
use lt_core::{Currency, Id, Money, Result, Vault};
use rusqlite::params;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct WatchRow {
    pub id: Id,
    pub security_id: Id,
    pub symbol: String,
    pub name: Option<String>,
    pub note: Option<String>,
    pub price: Option<Money>,
    pub quoted_at: Option<String>,
    /// Day change in basis points (125 = +1.25%).
    pub change_bp: Option<i64>,
    /// Up to 30 recent prices for the sparkline (oldest first), minor units.
    pub spark: Vec<i64>,
    pub year_low: Option<Money>,
    pub year_high: Option<Money>,
    /// Where today's price sits in the 52-week range, 0..=100, for the little bar.
    pub range_pct: Option<i64>,
    pub next_event: Option<(String, String)>,
    /// Older than 3 days, or never priced.
    pub stale: bool,
    /// You also own it.
    pub held: bool,
}

pub fn watchlist(v: &Vault, now: DateTime<Utc>) -> Result<Vec<WatchRow>> {
    if !v.enabled(crate::KEY)? {
        return Ok(vec![]);
    }
    let mut st = v.conn().prepare(
        "SELECT w.id, s.id, s.symbol, s.name, w.note, s.currency, s.year_low_minor, s.year_high_minor,
                EXISTS(SELECT 1 FROM trade t WHERE t.security_id=s.id)
         FROM watch_item w JOIN security s ON s.id=w.security_id ORDER BY w.position, s.symbol",
    )?;
    let base: Vec<(Id, Id, String, Option<String>, Option<String>, String, Option<i64>, Option<i64>, bool)> = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let today = now.date_naive().to_string();
    let mut out = vec![];
    for (id, sid, symbol, name, note, cur, ylo, yhi, held) in base {
        let currency = Currency::new(&cur).unwrap_or(Currency::USD);
        let mut q = v.conn().prepare("SELECT price_minor, quoted_at, change_bp FROM quote WHERE security_id=?1 ORDER BY quoted_at DESC LIMIT 30")?;
        let recent: Vec<(i64, String, Option<i64>)> = q.query_map(params![sid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
        let latest = recent.first().cloned();
        let spark: Vec<i64> = recent.iter().rev().map(|r| r.0).collect();
        let stale = latest.as_ref().map_or(true, |(_, at, _)| {
            DateTime::parse_from_rfc3339(at).map(|d| now - d.with_timezone(&Utc) > Duration::days(3)).unwrap_or(true)
        });
        let price = latest.as_ref().map(|l| l.0);
        // Range from stored 52-week numbers, else from what we've seen.
        let (lo, hi) = match (ylo, yhi) {
            (Some(a), Some(b)) => (Some(a), Some(b)),
            _ if spark.len() >= 2 => (spark.iter().min().copied(), spark.iter().max().copied()),
            _ => (None, None),
        };
        let range_pct = match (price, lo, hi) {
            (Some(p), Some(l), Some(h)) if h > l => Some(((p - l) * 100 / (h - l)).clamp(0, 100)),
            _ => None,
        };
        let next_event: Option<(String, String)> = v
            .conn()
            .query_row(
                "SELECT kind, on_date FROM security_event WHERE security_id=?1 AND on_date>=?2 ORDER BY on_date LIMIT 1",
                params![sid, today],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        out.push(WatchRow {
            id,
            security_id: sid,
            symbol,
            name,
            note,
            price: price.map(|p| Money::from_minor(p, currency)),
            quoted_at: latest.as_ref().map(|l| l.1.clone()),
            change_bp: latest.and_then(|l| l.2),
            spark,
            year_low: lo.map(|m| Money::from_minor(m, currency)),
            year_high: hi.map(|m| Money::from_minor(m, currency)),
            range_pct,
            next_event,
            stale,
            held,
        });
    }
    Ok(out)
}

/// Every symbol the app should keep priced: watched + held.
pub fn symbols_to_price(v: &Vault) -> Result<Vec<(Id, String)>> {
    let mut st = v.conn().prepare(
        "SELECT DISTINCT s.id, s.symbol FROM security s
         WHERE s.id IN (SELECT security_id FROM watch_item) OR s.id IN (SELECT security_id FROM trade)
         ORDER BY s.symbol",
    )?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<std::result::Result<_, _>>()?)
}

/// Latest move in basis points for one security (for Radar's "moved more than X%" rule).
pub fn latest_move(v: &Vault, security_id: &str) -> Result<Option<(String, i64, i64)>> {
    Ok(v.conn()
        .query_row(
            "SELECT s.symbol, q.change_bp, q.price_minor FROM quote q JOIN security s ON s.id=q.security_id
             WHERE q.security_id=?1 AND q.change_bp IS NOT NULL ORDER BY q.quoted_at DESC LIMIT 1",
            params![security_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok())
}
