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

        // Every rule below pairs lines of the same size (equal, or one in and one out): compare only those. Comparing
        // every line with every other within 5 days was ~1M pairs on a three-year vault (8 s after each import).
        let names: Vec<String> = txns.iter().map(|t| lt_money::merchants::clean_name(&t.cp)).collect();
        let mut by_size: std::collections::HashMap<(&str, i64), Vec<usize>> = std::collections::HashMap::new();
        for (i, t) in txns.iter().enumerate() {
            by_size.entry((t.currency.as_str(), t.amount.abs())).or_default().push(i);
        }
        // A shop where the same amount comes more than once a day, on several days, is a habit (two bus fares,
        // two coffees), not a double charge: those aren't raised.
        let mut repeat_days: std::collections::HashMap<(&str, &str, i64), std::collections::HashSet<NaiveDate>> = std::collections::HashMap::new();
        for idx in by_size.values() {
            for (k, &i) in idx.iter().enumerate() {
                for &j in &idx[k + 1..] {
                    let (a, b) = (&txns[i], &txns[j]);
                    if b.date != a.date {
                        break;
                    }
                    if a.account == b.account && a.amount == b.amount && a.amount < 0 && names[i] == names[j] {
                        repeat_days.entry((a.account.as_str(), names[i].as_str(), a.amount)).or_default().insert(a.date);
                    }
                }
            }
        }
        let mut groups: Vec<&Vec<usize>> = by_size.values().collect();
        groups.sort_by_key(|g| g[0]);
        for idx in groups {
          for (k, &i) in idx.iter().enumerate() {
            let a = &txns[i];
            for &j in &idx[k + 1..] {
                let b = &txns[j];
                if (b.date - a.date).num_days() > 5 {
                    break;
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
                    && names[i] == names[j]
                    && repeat_days.get(&(a.account.as_str(), names[i].as_str(), a.amount)).map_or(0, |d| d.len()) < 3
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
        let sure: std::collections::HashSet<(String, String)> = sure.into_iter().collect();
        kept.retain(|s| !(s.left_kind == "transfer" && sure.contains(&(s.left_id.clone(), s.right_id.clone()))));
        link_refunds(v)?;
        kept.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        Ok(kept)
    }

/// Money back from a shop you paid is linked to that purchase, so it comes off spending instead of counting as
/// income: a purchase of the same amount there in the 180 days before, or else the latest bigger one in the 60
/// days before (part of an order returned). Pay, transfers, card payments and income are never refunds; neither
/// is anything you already sorted as income or a transfer. Nothing found: left as it is.
pub fn link_refunds(v: &mut Vault) -> Result<usize> {
    let words = |s: &str| format!(" {} ", s.to_uppercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "));
    const NOT: [&str; 9] = [" TRANSFER ", " PAYROLL ", " PAYMENT ", " PAY ", " DEPOSIT ", " INTEREST ", " SALARY ", " E TRANSFER ", " ETRANSFER "];
    let back: Vec<(String, String, NaiveDate, i64, String)> = {
        let mut st = v.conn().prepare(
            "SELECT t.id, t.counterparty, t.posted_on, t.amount_minor, t.currency FROM txn t
             WHERE t.status!='void' AND t.refund_of IS NULL AND t.transfer_group IS NULL AND t.amount_minor>0 AND t.counterparty IS NOT NULL
               AND (t.category_id IS NULL OR t.category_id NOT IN (SELECT id FROM category WHERE kind IN ('transfer','income')))",
        )?;
        let r = st.query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, NaiveDate::parse_from_str(&r.get::<_, String>(2)?, "%Y-%m-%d").unwrap_or_default(), r.get(3)?, r.get(4)?))
        })?.collect::<std::result::Result<Vec<_>, _>>()?;
        r
    };
    let back: Vec<_> = back.into_iter().filter(|b| { let w = words(&b.1); !NOT.iter().any(|n| w.contains(n)) }).collect();
    if back.is_empty() {
        return Ok(0);
    }
    // Purchases by shop: (day, amount out, id), oldest first.
    let mut paid: std::collections::HashMap<(String, String), Vec<(NaiveDate, i64, String)>> = std::collections::HashMap::new();
    {
        let mut st = v.conn().prepare(
            "SELECT id, counterparty, posted_on, amount_minor, currency FROM txn
             WHERE status!='void' AND transfer_group IS NULL AND refund_of IS NULL AND amount_minor<0 AND counterparty IS NOT NULL ORDER BY posted_on",
        )?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, String>(4)?)))?;
        for row in rows {
            let (id, who, on, minor, cur) = row?;
            let name = lt_money::merchants::clean_name(&who);
            if name.is_empty() {
                continue;
            }
            let on = NaiveDate::parse_from_str(&on, "%Y-%m-%d").unwrap_or_default();
            paid.entry((name, cur)).or_default().push((on, -minor, id));
        }
    }
    let mut used: std::collections::HashSet<String> = {
        let mut st = v.conn().prepare("SELECT refund_of FROM txn WHERE refund_of IS NOT NULL")?;
        let r = st.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>()?;
        r
    };
    let mut links = vec![];
    for (id, who, on, minor, cur) in back {
        let name = lt_money::merchants::clean_name(&who);
        let Some(buys) = paid.get(&(name, cur)) else { continue };
        let before = |days: i64| -> Vec<&(NaiveDate, i64, String)> {
            buys.iter().rev().filter(|(d, _, pid)| *d <= on && (on - *d).num_days() <= days && !used.contains(pid)).collect()
        };
        let pick = before(180).into_iter().find(|(_, m, _)| *m == minor).or_else(|| before(60).into_iter().find(|(_, m, _)| *m > minor)).map(|(_, _, pid)| pid.clone());
        if let Some(pid) = pick {
            used.insert(pid.clone());
            links.push((id, pid));
        }
    }
    let n = links.len();
    for (refund_txn, original_txn) in links {
        v.execute(lt_money::MoneyCmd::LinkRefund { refund_txn, original_txn }.into_command())?;
    }
    Ok(n)
}
