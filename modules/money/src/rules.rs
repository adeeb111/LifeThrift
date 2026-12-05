//! Rules you can see and order (IDEA-007). Checked top to bottom; the first one
//! that matches wins. New lines get them on import; past lines only when you run
//! one, after a preview, and every run can be undone.

use chrono::NaiveDate;
use lt_core::{Id, Result, Vault};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rule {
    pub id: Id,
    /// 1 = checked first.
    #[serde(default)]
    pub position: i64,
    /// "payee" or "memo"
    pub field: String,
    /// "contains", "is" or "starts"
    pub op: String,
    pub value: String,
    /// Size of the amount (either direction), minor units.
    #[serde(default)]
    pub min_minor: Option<i64>,
    #[serde(default)]
    pub max_minor: Option<i64>,
    #[serde(default)]
    pub account_id: Option<Id>,
    #[serde(default)]
    pub set_category: Option<Id>,
    /// Name to show instead of the bank's text.
    #[serde(default)]
    pub set_payee: Option<String>,
    #[serde(default = "yes")]
    pub enabled: bool,
}

fn yes() -> bool {
    true
}

/// A line id a rule run touches.
pub struct HitId {
    pub txn_id: Id,
}

impl Rule {
    /// Just an id; used to carry what a recorded run sets.
    pub fn blank(id: &str) -> Rule {
        Rule { id: id.into(), position: 0, field: "payee".into(), op: "contains".into(), value: String::new(), min_minor: None, max_minor: None, account_id: None, set_category: None, set_payee: None, enabled: true }
    }

    pub fn check(&self) -> std::result::Result<(), String> {
        if !matches!(self.field.as_str(), "payee" | "memo") {
            return Err("match on payee or memo".into());
        }
        if !matches!(self.op.as_str(), "contains" | "is" | "starts") {
            return Err("contains, is, or starts with".into());
        }
        if self.value.trim().chars().count() < 2 {
            return Err("type at least 2 letters to match".into());
        }
        if self.set_category.is_none() && self.set_payee.as_deref().map(str::trim).unwrap_or("").is_empty() {
            return Err("a rule needs something to set: a category or a name".into());
        }
        if let (Some(a), Some(b)) = (self.min_minor, self.max_minor) {
            if a > b {
                return Err("the smallest amount is bigger than the largest".into());
            }
        }
        Ok(())
    }

    pub fn matches(&self, payee: Option<&str>, memo: Option<&str>, amount_minor: i64, account_id: &str) -> bool {
        if !self.enabled {
            return false;
        }
        if self.account_id.as_deref().is_some_and(|a| a != account_id) {
            return false;
        }
        let size = amount_minor.abs();
        if self.min_minor.is_some_and(|m| size < m) || self.max_minor.is_some_and(|m| size > m) {
            return false;
        }
        let text = if self.field == "memo" { memo } else { payee }.unwrap_or("").trim().to_uppercase();
        let want = self.value.trim().to_uppercase();
        match self.op.as_str() {
            "is" => text == want,
            "starts" => text.starts_with(&want),
            _ => text.contains(&want),
        }
    }
}

const COLS: &str = "id,position,field,op,value,min_minor,max_minor,account_id,set_category,set_payee,enabled";

fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Rule> {
    Ok(Rule {
        id: r.get(0)?,
        position: r.get(1)?,
        field: r.get(2)?,
        op: r.get(3)?,
        value: r.get(4)?,
        min_minor: r.get(5)?,
        max_minor: r.get(6)?,
        account_id: r.get(7)?,
        set_category: r.get(8)?,
        set_payee: r.get(9)?,
        enabled: r.get::<_, i64>(10)? != 0,
    })
}

pub fn all_in(c: &Connection) -> Result<Vec<Rule>> {
    let mut st = c.prepare(&format!("SELECT {COLS} FROM txn_rule ORDER BY position, id"))?;
    let rows = st.query_map([], from_row)?.collect::<std::result::Result<_, _>>()?;
    Ok(rows)
}

pub fn all(v: &Vault) -> Result<Vec<Rule>> {
    all_in(v.conn())
}

pub fn get_in(c: &Connection, id: &str) -> Result<Option<Rule>> {
    use rusqlite::OptionalExtension;
    Ok(c.query_row(&format!("SELECT {COLS} FROM txn_rule WHERE id=?1"), params![id], from_row).optional()?)
}

/// A line a rule would touch, with what it has now.
#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub txn_id: Id,
    pub date: NaiveDate,
    pub payee: Option<String>,
    pub amount_minor: i64,
    pub currency: String,
    pub category: Option<String>,
}

/// Past lines `rule` would change (split lines, transfers and removed lines are left alone).
/// `only_unset`: just the ones with no category yet.
pub fn hits_in(c: &Connection, rule: &Rule, only_unset: bool) -> Result<Vec<Hit>> {
    let mut st = c.prepare(
        "SELECT t.id,t.posted_on,t.counterparty,t.memo,t.amount_minor,t.currency,t.account_id,c.name,t.category_id
         FROM txn t LEFT JOIN category c ON c.id=t.category_id
         WHERE t.status!='void' AND t.transfer_group IS NULL AND t.id NOT IN (SELECT txn_id FROM txn_split)
         ORDER BY t.posted_on DESC",
    )?;
    let mut out = vec![];
    let mut rows = st.query([])?;
    while let Some(r) = rows.next()? {
        let (payee, memo): (Option<String>, Option<String>) = (r.get(2)?, r.get(3)?);
        let amount: i64 = r.get(4)?;
        let acct: String = r.get(6)?;
        let cat_id: Option<String> = r.get(8)?;
        if only_unset && cat_id.is_some() {
            continue;
        }
        if !rule.matches(payee.as_deref(), memo.as_deref(), amount, &acct) {
            continue;
        }
        // Already what the rule would set: nothing to change.
        if rule.set_payee.is_none() && rule.set_category.is_some() && cat_id == rule.set_category {
            continue;
        }
        let day: String = r.get(1)?;
        out.push(Hit {
            txn_id: r.get(0)?,
            date: NaiveDate::parse_from_str(&day, "%Y-%m-%d").unwrap_or_default(),
            payee,
            amount_minor: amount,
            currency: r.get(5)?,
            category: r.get(7)?,
        });
    }
    Ok(out)
}

/// What running `rule` now would change. Read-only.
pub fn preview(v: &Vault, rule: &Rule, only_unset: bool) -> Result<Vec<Hit>> {
    hits_in(v.conn(), rule, only_unset)
}

/// First enabled rule that matches a new line.
pub fn first_match<'a>(rules: &'a [Rule], payee: Option<&str>, memo: Option<&str>, amount_minor: i64, account_id: &str) -> Option<&'a Rule> {
    rules.iter().find(|r| r.matches(payee, memo, amount_minor, account_id))
}

/// Past runs, newest first, for the undo list.
pub fn runs(v: &Vault) -> Result<Vec<serde_json::Value>> {
    let mut st = v.conn().prepare("SELECT id,rule_id,at,changed,undone FROM txn_rule_run ORDER BY at DESC LIMIT 20")?;
    let rows = st
        .query_map([], |r| {
            Ok(serde_json::json!({ "id": r.get::<_, String>(0)?, "rule_id": r.get::<_, String>(1)?, "at": r.get::<_, String>(2)?, "changed": r.get::<_, i64>(3)?, "undone": r.get::<_, i64>(4)? != 0 }))
        })?
        .collect::<std::result::Result<_, _>>()?;
    Ok(rows)
}
