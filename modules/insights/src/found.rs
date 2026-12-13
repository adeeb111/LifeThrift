//! "Money found" for a month: things worth acting on that the person would
//! likely miss — duplicate charges, bills that went up, fees, new repeating charges.
//! And the source trail behind any single transaction.

use chrono::NaiveDate;
use lt_core::{Currency, Id, Money, Result, Vault};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FoundKind {
    /// Same charge twice. `fixed` once you've marked it a duplicate.
    Duplicate,
    PriceUp,
    Fee,
    NewRepeating,
    /// Charged again after you marked it cancelled.
    AfterCancel,
}

#[derive(Debug, Serialize)]
pub struct FoundItem {
    pub kind: FoundKind,
    pub title: String,
    /// What it costs you this month (positive).
    pub amount: Money,
    /// For price rises: the extra cost over a year.
    pub yearly: Option<Money>,
    pub fixed: bool,
    /// For a repeated charge: how many times it came (2 = charged twice).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub times: Option<u32>,
    pub txn_ids: Vec<Id>,
}

#[derive(Debug, Serialize)]
pub struct Found {
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Duplicates + fees + price rises. New repeating charges are listed, not counted.
    pub total: Money,
    pub fixed: Money,
    pub items: Vec<FoundItem>,
}

const FEE_WORDS: [&str; 9] = ["SERVICE CHARGE", "MONTHLY FEE", "OVERDRAFT", "NSF", "INTEREST CHARGE", "FOREIGN TRANSACTION", "ANNUAL FEE", "LATE FEE", "ATM FEE"];

pub fn money_found(v: &Vault, from: NaiveDate, to: NaiveDate, cur: Currency) -> Result<Found> {
    let (f, t) = (from.to_string(), to.to_string());
    let mut items = vec![];
    let al = lt_money::spending::aliases(v)?;

    // 1. The same charge more than once (flagged by the matcher).
    if v.enabled("capture")? {
        let mut st = v.conn().prepare(
            "SELECT m.state, x.id, x.amount_minor, COALESCE(x.counterparty,x.memo,''), x.posted_on FROM match_suggestion m
             JOIN txn x ON x.id=m.right_id
             WHERE m.left_kind='txn' AND m.right_kind='txn' AND m.state IN ('open','accepted')
               AND x.currency=?3 AND x.posted_on BETWEEN ?1 AND ?2 AND x.amount_minor<0",
        )?;
        let rows: Vec<(String, String, i64, String, String)> =
            st.query_map(params![f, t, cur.code()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<std::result::Result<_, _>>()?;
        // One item per charge, however many times it came: the same shop, day and amount three times is one
        // charge with two extra (was two "charged twice" rows).
        let mut seen = std::collections::HashSet::new();
        let mut groups: Vec<((String, i64, String), String, Vec<Id>, bool)> = vec![];
        for (state, id, minor, who, on) in rows {
            if !seen.insert(id.clone()) {
                continue;
            }
            let key = (on, minor, lt_money::merchants::clean_name(&who));
            match groups.iter_mut().find(|g| g.0 == key) {
                Some(g) => {
                    g.2.push(id);
                    g.3 &= state == "accepted";
                }
                None => groups.push((key, who, vec![id], state == "accepted")),
            }
        }
        for ((_, minor, _), who, ids, fixed) in groups {
            items.push(FoundItem {
                kind: FoundKind::Duplicate,
                title: lt_money::spending::display_name(&al, &who),
                amount: Money::from_minor(-minor * ids.len() as i64, cur),
                yearly: None,
                fixed,
                times: Some(ids.len() as u32 + 1),
                txn_ids: ids,
            });
        }
    }

    // 2. Repeating charges that went up, charged this month.
    for r in lt_money::recurring_charges(v, 400, to)? {
        if r.latest.currency != cur {
            continue;
        }
        // The charge this period: money out of the latest amount, same cleaned name.
        let last_day: Option<String> = {
            let mut st = v.conn().prepare(
                "SELECT id, COALESCE(counterparty,'') FROM txn WHERE amount_minor=?1 AND status!='void' AND posted_on BETWEEN ?2 AND ?3 ORDER BY posted_on DESC",
            )?;
            let found = st
                .query_map(params![-r.latest.minor.abs(), f, t], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?
                .filter_map(|x| x.ok())
                .find(|(_, who)| lt_money::merchants::clean_name(&who.to_lowercase()) == r.counterparty)
                .map(|(id, _)| id);
            found
        };
        let Some(id) = last_day else { continue };
        // Charges a year, rounded: a monthly bill with 31-day gaps is still 12 a year.
        let per_year = (365.25 / r.cadence_days.max(1) as f64).round() as i64;
        if r.change_minor > 0 {
            items.push(FoundItem {
                kind: FoundKind::PriceUp,
                title: lt_money::spending::display_name(&al, &r.counterparty),
                amount: Money::from_minor(r.change_minor, cur),
                yearly: Some(Money::from_minor(r.change_minor * per_year.max(1), cur)),
                fixed: false,
                times: None,
                txn_ids: vec![id.clone()],
            });
        }
        if r.occurrences == 3 && r.cadence_days >= 25 {
            items.push(FoundItem {
                kind: FoundKind::NewRepeating,
                title: lt_money::spending::display_name(&al, &r.counterparty),
                amount: Money::from_minor(r.latest.minor.abs(), cur),
                yearly: Some(Money::from_minor(r.latest.minor.abs() * per_year.max(1), cur)),
                fixed: false,
                times: None,
                txn_ids: vec![id],
            });
        }
    }

    // 2b. Anything you cancelled that still charged you.
    let cancelled: Vec<(String, String)> = {
        let mut st = v.conn().prepare("SELECT merchant,since FROM recurring_state WHERE state='cancelled'")?;
        let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.filter_map(|x| x.ok()).collect();
        r
    };
    if !cancelled.is_empty() {
        let mut st = v.conn().prepare(
            "SELECT id,posted_on,amount_minor,COALESCE(counterparty,memo,'') FROM txn WHERE status!='void' AND currency=?3 AND amount_minor<0 AND posted_on BETWEEN ?1 AND ?2",
        )?;
        let rows: Vec<(String, String, i64, String)> = st.query_map(params![f, t, cur.code()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
        for (id, d, minor, who) in rows {
            let clean = lt_money::merchants::clean_name(&who.to_lowercase()).to_lowercase();
            if let Some((_, since)) = cancelled.iter().find(|(m, since)| *m == clean && d.as_str() > since.as_str()) {
                items.push(FoundItem {
                    kind: FoundKind::AfterCancel,
                    title: format!("{} (cancelled {})", lt_money::spending::display_name(&al, &who), since),
                    amount: Money::from_minor(-minor, cur),
                    yearly: None,
                    fixed: false,
                    times: None,
                    txn_ids: vec![id],
                });
            }
        }
    }

    // 3. Bank fees and interest, grouped.
    let mut st = v.conn().prepare(
        "SELECT x.id, x.amount_minor, UPPER(COALESCE(x.memo,'')||' '||COALESCE(x.counterparty,'')), COALESCE(c.name,'') FROM txn x
         LEFT JOIN category c ON c.id=x.category_id
         WHERE x.status!='void' AND x.currency=?3 AND x.amount_minor<0 AND x.transfer_group IS NULL AND x.posted_on BETWEEN ?1 AND ?2",
    )?;
    let rows: Vec<(String, i64, String, String)> = st.query_map(params![f, t, cur.code()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
    let is_fee = |text: &str| FEE_WORDS.iter().any(|w| if *w == "NSF" { text.split(|c: char| !c.is_ascii_alphanumeric()).any(|x| x == "NSF") } else { text.contains(w) });
    let fees: Vec<&(String, i64, String, String)> = rows.iter().filter(|(_, _, text, cat)| cat == "Fees" || is_fee(text)).collect();
    if !fees.is_empty() {
        items.push(FoundItem {
            kind: FoundKind::Fee,
            title: if fees.len() == 1 { "Bank fee".into() } else { format!("{} bank fees", fees.len()) },
            amount: Money::from_minor(-fees.iter().map(|x| x.1).sum::<i64>(), cur),
            yearly: None,
            fixed: false,
            times: None,
            txn_ids: fees.iter().map(|x| x.0.clone()).collect(),
        });
    }

    let counted = |i: &&FoundItem| !matches!(i.kind, FoundKind::NewRepeating);
    let total = items.iter().filter(counted).map(|i| i.amount.minor).sum();
    let fixed = items.iter().filter(counted).filter(|i| i.fixed).map(|i| i.amount.minor).sum();
    items.sort_by(|a, b| b.amount.minor.cmp(&a.amount.minor));
    Ok(Found { from, to, total: Money::from_minor(total, cur), fixed: Money::from_minor(fixed, cur), items })
}

#[derive(Debug, Serialize)]
pub struct SourceFile {
    pub batch_id: Id,
    pub kind: String,
    pub file_name: Option<String>,
    pub document_id: Option<Id>,
    pub period: Option<(String, String)>,
    pub opening: Option<Money>,
    pub closing: Option<Money>,
    pub adds_up: Option<bool>,
    pub imported_at: String,
    /// 1-based position of the row in that file.
    pub row: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct SourceReceipt {
    pub id: Id,
    pub merchant: Option<String>,
    pub total: Money,
    pub document_id: Option<Id>,
}

/// Everything behind one transaction: the original text, the file it came from,
/// any receipt matched to it, and what the app did to it.
#[derive(Debug, Serialize)]
pub struct Source {
    pub id: Id,
    pub posted_on: String,
    pub amount: Money,
    pub raw_payee: Option<String>,
    pub raw_memo: Option<String>,
    pub shown_as: String,
    pub category: Option<String>,
    pub status: String,
    pub how_added: String,
    pub file: Option<SourceFile>,
    pub receipt: Option<SourceReceipt>,
    pub is_transfer: bool,
    pub is_refund: bool,
}

pub fn source_of(v: &Vault, txn_id: &str) -> Result<Option<Source>> {
    let al = lt_money::spending::aliases(v)?;
    let row = v
        .conn()
        .query_row(
            "SELECT x.posted_on,x.amount_minor,x.currency,x.counterparty,x.memo,c.name,x.status,x.source_kind,x.transfer_group IS NOT NULL,x.refund_of IS NOT NULL
             FROM txn x LEFT JOIN category c ON c.id=x.category_id WHERE x.id=?1",
            [txn_id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, bool>(8)?,
                    r.get::<_, bool>(9)?,
                ))
            },
        )
        .optional()?;
    let Some((date, minor, cur, payee, memo, category, status, kind, is_transfer, is_refund)) = row else { return Ok(None) };
    let cur = Currency::new(&cur)?;
    let file = v
        .conn()
        .query_row(
            "SELECT id,source_kind,file_name,document_id,period_start,period_end,opening_minor,closing_minor,adds_up,imported_at FROM import_batch
             WHERE ?1 LIKE id || '-%' ORDER BY length(id) DESC LIMIT 1",
            [txn_id],
            |r| {
                let id: String = r.get(0)?;
                let row = txn_id.strip_prefix(&format!("{id}-")).and_then(|n| n.parse::<usize>().ok()).map(|n| n + 1);
                let ps: Option<String> = r.get(4)?;
                let pe: Option<String> = r.get(5)?;
                Ok(SourceFile {
                    batch_id: id,
                    kind: r.get(1)?,
                    file_name: r.get(2)?,
                    document_id: r.get(3)?,
                    period: ps.zip(pe),
                    opening: r.get::<_, Option<i64>>(6)?.map(|m| Money::from_minor(m, cur)),
                    closing: r.get::<_, Option<i64>>(7)?.map(|m| Money::from_minor(m, cur)),
                    adds_up: r.get(8)?,
                    imported_at: r.get(9)?,
                    row,
                })
            },
        )
        .optional()?;
    let receipt = if v.enabled("capture")? {
        v.conn()
            .query_row("SELECT id,merchant,total_minor,currency,document_id FROM receipt WHERE matched_txn=?1 LIMIT 1", [txn_id], |r| {
                let c: String = r.get(3)?;
                Ok(SourceReceipt { id: r.get(0)?, merchant: r.get(1)?, total: Money::from_minor(r.get(2)?, Currency::new(&c).unwrap_or(cur)), document_id: r.get(4)? })
            })
            .optional()?
    } else {
        None
    };
    let how_added = match kind.as_str() {
        "manual" => "Added by hand",
        "pdf" => "PDF statement",
        "screenshot" => "Screenshot",
        "ofx" => "Bank download (OFX)",
        "csv" => "Bank export (CSV)",
        _ => "Imported",
    }
    .to_string();
    Ok(Some(Source {
        id: txn_id.into(),
        posted_on: date,
        amount: Money::from_minor(minor, cur),
        shown_as: lt_money::spending::display_name(&al, payee.as_deref().or(memo.as_deref()).unwrap_or("")),
        raw_payee: payee,
        raw_memo: memo,
        category,
        status,
        how_added,
        file,
        receipt,
        is_transfer,
        is_refund,
    }))
}
