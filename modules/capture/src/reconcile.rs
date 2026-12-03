//! Finds records that describe the same money. It only suggests; the user confirms.
//! A receipt, a card charge and the bank payment to the card must count once.

use chrono::NaiveDate;
use rusqlite::params;
use serde::Serialize;

use lt_core::{new_id, Result, Vault};

#[derive(Debug, Serialize)]
pub struct Suggestion {
    pub id: String,
    pub left_kind: String,
    pub left_id: String,
    pub right_kind: String,
    pub right_id: String,
    pub reason: String,
    pub score: f64,
}

struct T {
    id: String,
    account: String,
    kind: String,
    date: NaiveDate,
    amount: i64,
    currency: String,
    cp: String,
    source: String,
}

fn similarity(a: &str, b: &str) -> f64 {
    let ta: Vec<String> = tokens(a);
    let tb: Vec<String> = tokens(b);
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let hit = ta.iter().filter(|t| tb.iter().any(|u| u.starts_with(t.as_str()) || t.starts_with(u.as_str()))).count();
    hit as f64 / ta.len().max(tb.len()) as f64
}

fn tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2 && !w.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_string)
        .collect()
}

fn open_txns(v: &Vault) -> Result<Vec<T>> {
        let mut st = v.conn().prepare(
            "SELECT t.id,t.account_id,a.kind,t.posted_on,t.amount_minor,t.currency,COALESCE(t.counterparty,''),t.source_kind
             FROM txn t JOIN account a ON a.id=t.account_id
             WHERE t.status!='void' AND t.transfer_group IS NULL ORDER BY t.posted_on",
        )?;
        let rows = st.query_map([], |r| {
            Ok(T {
                id: r.get(0)?,
                account: r.get(1)?,
                kind: r.get(2)?,
                date: NaiveDate::parse_from_str(&r.get::<_, String>(3)?, "%Y-%m-%d").unwrap_or_default(),
                amount: r.get(4)?,
                currency: r.get(5)?,
                cp: r.get(6)?,
                source: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

/// Recompute open suggestions (device-local cache). Rejected pairs are never re-suggested.
pub fn find_matches(v: &mut Vault) -> Result<Vec<Suggestion>> {
        let txns = open_txns(v)?;
        let mut found: Vec<Suggestion> = vec![];
        let mut push = |lk: &str, lid: &str, rk: &str, rid: &str, reason: String, score: f64| {
            found.push(Suggestion {
                id: new_id(),
                left_kind: lk.into(),
                left_id: lid.into(),
                right_kind: rk.into(),
                right_id: rid.into(),
                reason,
                score,
            })
        };

        // 1. Receipt -> the card or bank line that paid it.
        let mut st = v.conn().prepare(
            "SELECT id,merchant,purchased_on,total_minor,currency FROM receipt WHERE matched_txn IS NULL AND review!='rejected'",
        )?;
        let receipts: Vec<(String, String, String, i64, String)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect::<std::result::Result<_, _>>()?;
        drop(st);
        for (rid, merchant, day, total, cur) in receipts {
            let d = NaiveDate::parse_from_str(&day, "%Y-%m-%d").unwrap_or_default();
            for t in txns.iter().filter(|t| t.amount == -total && t.currency == cur) {
                let lag = (t.date - d).num_days();
                if !(-1..=5).contains(&lag) {
                    continue;
                }
                let sim = similarity(&merchant, &t.cp);
                let score = 0.5 + 0.3 * sim + 0.2 * (1.0 - lag.abs() as f64 / 6.0);
                push("receipt", &rid, "txn", &t.id, format!("same amount, {} day(s) apart", lag.abs()), score);
            }
        }

        for (i, a) in txns.iter().enumerate() {
            for b in txns.iter().skip(i + 1) {
                if (b.date - a.date).num_days() > 5 {
                    break;
                }
                if a.currency != b.currency {
                    continue;
                }
                // 2. Money out of one account and the same amount into another: a transfer
                //    (including paying off a credit card).
                if a.account != b.account && a.amount == -b.amount {
                    let card = a.kind == "credit_card" || b.kind == "credit_card";
                    let (out, inn) = if a.amount < 0 { (a, b) } else { (b, a) };
                    let reason = if card { "card payment, not spending" } else { "moved between your accounts" };
                    push("transfer", &out.id, "txn", &inn.id, reason.into(), if card { 0.9 } else { 0.8 });
                }
                // 3b. Same charge several times on the same day from the same file:
                //     could be real (three bus tickets) or a double charge. You decide.
                if a.account == b.account && a.amount == b.amount && a.amount < 0 && a.source == b.source && a.date == b.date
                    && lt_money::merchants::clean_name(&a.cp) == lt_money::merchants::clean_name(&b.cp)
                {
                    push("txn", &a.id, "txn", &b.id, "charged again the same day for the same amount".into(), 0.55);
                }
                // 3. Same line imported twice (CSV and OFX, or two overlapping statements).
                if a.account == b.account && a.amount == b.amount && a.source != b.source {
                    let sim = similarity(&a.cp, &b.cp);
                    if sim >= 0.5 || a.date == b.date {
                        push("txn", &a.id, "txn", &b.id, "looks imported twice".into(), 0.6 + 0.3 * sim);
                    }
                }
            }
        }

        let kept = v.with_local_tx(|tx| {
        tx.execute("DELETE FROM match_suggestion WHERE state='open'", [])?;
        let mut kept = vec![];
        for s in found {
            let n = tx.execute(
                "INSERT OR IGNORE INTO match_suggestion(id,left_kind,left_id,right_kind,right_id,reason,score) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![s.id, s.left_kind, s.left_id, s.right_kind, s.right_id, s.reason, s.score],
            )?;
            if n == 1 {
                kept.push(s);
            }
        }
        Ok(kept)
        })?;
        let mut kept = kept;
        // A transfer with only one possible partner, both sides within 3 days, is linked
        // straight away: a year of "$200 to savings" shouldn't need twelve clicks, and until
        // linked it counts as spending on one side and income on the other.
        let mut uses: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for s in &kept {
            *uses.entry(s.left_id.as_str()).or_default() += 1;
            *uses.entry(s.right_id.as_str()).or_default() += 1;
        }
        let date_of: std::collections::HashMap<&str, chrono::NaiveDate> = txns.iter().map(|t| (t.id.as_str(), t.date)).collect();
        let sure: Vec<(String, String)> = kept
            .iter()
            .filter(|s| s.left_kind == "transfer" && uses[s.left_id.as_str()] == 1 && uses[s.right_id.as_str()] == 1)
            .filter(|s| match (date_of.get(s.left_id.as_str()), date_of.get(s.right_id.as_str())) {
                (Some(a), Some(b)) => (*a - *b).num_days().abs() <= 3,
                _ => false,
            })
            .map(|s| (s.left_id.clone(), s.right_id.clone()))
            .collect();
        for (l, r) in &sure {
            v.execute(crate::CaptureCmd::ResolveMatch { left_kind: "transfer".into(), left_id: l.clone(), right_kind: "txn".into(), right_id: r.clone(), accept: true }.into_command())?;
        }
        kept.retain(|s| !(s.left_kind == "transfer" && sure.iter().any(|(l, r)| *l == s.left_id && *r == s.right_id)));
        kept.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        Ok(kept)
    }
