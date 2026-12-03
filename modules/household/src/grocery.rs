//! Groceries by item, from receipts: what you buy, what it costs, where, and how
//! prices move. Read-only. Uses receipts that add up (accepted or awaiting a look).

use chrono::{Datelike, NaiveDate};
use lt_core::{parse_date, Currency, Money, Result, Vault};
use rusqlite::params;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// Rough shelf for an item from its name. Simple keyword rules; unknown = "Other".
pub fn shelf(product: &str) -> &'static str {
    let p = product.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| p.split(|c: char| !c.is_alphanumeric()).any(|t| t == *w || (w.len() > 4 && t.starts_with(w))));
    if has(&["milk", "cheese", "yogurt", "yoghurt", "butter", "cream", "egg", "eggs", "paneer", "ghee", "dahi", "milch", "kase", "käse", "joghurt", "lait", "fromage", "beurre", "oeufs", "melk", "kaas", "leche", "queso", "mleko", "ser", "jaja", "maslo", "doodh", "dudh", "dahi", "doi", "anda", "dim", "makhan", "curd", "lassi"]) {
        "Dairy & eggs"
    } else if has(&["chicken", "beef", "pork", "lamb", "goat", "mutton", "fish", "salmon", "shrimp", "tuna", "turkey", "sausage", "bacon", "ham", "meat", "mince", "hahnchen", "hähnchen", "rind", "wurst", "poulet", "boeuf", "porc", "poisson", "pollo", "carne", "kurczak", "mieso", "kip", "murgi", "mangsho", "gosht", "mach", "machh", "ilish", "hilsa", "rui", "pangas", "katla", "chingri", "keema"]) {
        "Meat & fish"
    } else if has(&["banana", "bananas", "apple", "apples", "orange", "grape", "berries", "strawberr", "mango", "lemon", "lime", "avocado", "tomato", "tomatoes", "potato", "potatoes", "onion", "onions", "garlic", "ginger", "carrot", "lettuce", "spinach", "cucumber", "pepper", "broccoli", "cilantro", "fruit", "veg", "vegetable", "salad", "mushroom", "eggplant", "okra", "aloo", "alu", "pyaz", "piyaj", "peyaj", "tamatar", "sabzi", "sobji", "begun", "dhania", "pudina", "mirchi", "morich", "lau", "potol", "korola", "shak", "palak", "gajar", "kela", "kola", "aam", "lebu", "nimbu", "roshun", "rosun", "ada", "adrak", "lasun", "methi"]) {
        "Produce"
    } else if has(&["bread", "bagel", "bun", "buns", "roti", "naan", "tortilla", "croissant", "muffin", "cake", "pita", "brot", "brotchen", "pain", "baguette", "brood", "pan", "chleb", "bulka"]) {
        "Bakery"
    } else if has(&["rice", "flour", "atta", "pasta", "noodle", "noodles", "oil", "sugar", "salt", "lentil", "lentils", "dal", "beans", "spice", "masala", "sauce", "cereal", "oats", "tea", "coffee", "honey", "jam", "canned", "chawal", "chal", "chaal", "basmati", "maida", "besan", "sooji", "suji", "poha", "chira", "muri", "moida", "tel", "chini", "namak", "lobon", "haldi", "holud", "jeera", "jira", "dhaniya", "garam", "mosla", "achar", "pickle", "ghee", "mustard", "shorisha", "soyabean", "soybean", "rajma", "chana", "moong", "masoor", "toor", "urad"]) {
        "Pantry"
    } else if has(&["chips", "cookie", "cookies", "chocolate", "candy", "snack", "crackers", "nuts", "popcorn", "biscuit", "biscuits", "namkeen", "bhujia", "chanachur", "cake", "toast", "rusk"]) {
        "Snacks"
    } else if has(&["water", "juice", "soda", "cola", "pop", "drink", "sparkling", "beer", "wine", "wasser", "saft", "bier", "wein", "eau", "jus", "biere", "vin", "agua", "zumo", "woda", "sok", "piwo"]) {
        "Drinks"
    } else if has(&["frozen", "ice", "pizza", "fries"]) {
        "Frozen"
    } else if has(&["paper", "towel", "tissue", "detergent", "soap", "shampoo", "toothpaste", "diaper", "diapers", "bags", "foil", "cleaner", "dish"]) {
        "Household"
    } else {
        "Other"
    }
}

fn title(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Serialize)]
pub struct ItemSpend {
    pub product: String,
    pub name: String,
    pub shelf: &'static str,
    pub total: Money,
    pub times: usize,
    /// Average price per unit (per kg, per L or per item).
    pub unit_price: Money,
    pub unit: String,
    pub first_price: Money,
    pub last_price: Money,
    /// Last vs first price, basis points (+1250 = +12.5%).
    pub change_bp: i64,
    pub cheapest_store: Option<String>,
    /// Up to 12 unit prices over time (oldest first) for a mini chart.
    pub prices: Vec<i64>,
}

#[derive(Debug, Serialize)]
pub struct StoreSpend {
    pub store: String,
    pub total: Money,
    pub visits: usize,
    pub average_basket: Money,
}

#[derive(Debug, Serialize)]
pub struct GroceryDashboard {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub total: Money,
    pub receipts: usize,
    pub average_basket: Money,
    pub items: Vec<ItemSpend>,
    pub shelves: Vec<(String, Money)>,
    pub stores: Vec<StoreSpend>,
    /// Grocery spend per month, last 6 months (oldest first).
    pub months: Vec<(String, Money)>,
    pub price_up: Vec<(String, i64)>,
    pub price_down: Vec<(String, i64)>,
}

struct Line {
    day: NaiveDate,
    store: String,
    receipt: String,
    product: String,
    qty: f64,
    unit: String,
    paid: i64,
}

fn lines(v: &Vault, from: NaiveDate, to: NaiveDate, cur: Currency) -> Result<Vec<Line>> {
    let mut st = v.conn().prepare(
        "SELECT r.purchased_on, r.merchant, r.id, COALESCE(l.product, LOWER(l.raw_text)), l.quantity, COALESCE(l.unit,'item'), l.amount_minor - l.discount_minor
         FROM receipt_line l JOIN receipt r ON r.id=l.receipt_id
         WHERE r.review IN ('accepted','needs_review') AND r.currency=?3 AND r.purchased_on BETWEEN ?1 AND ?2",
    )?;
    let rows = st.query_map(params![from.to_string(), to.to_string(), cur.code()], |r| {
        Ok(Line {
            day: parse_date(&r.get::<_, String>(0)?),
            store: r.get(1)?,
            receipt: r.get(2)?,
            product: r.get::<_, String>(3)?.trim().to_string(),
            qty: r.get::<_, String>(4)?.parse::<f64>().unwrap_or(1.0).max(0.001),
            unit: r.get(5)?,
            paid: r.get(6)?,
        })
    })?;
    // Only grocery stores: known grocers, plus stores the merchant table doesn't know
    // (local and ethnic grocers). Known non-grocery stores (Best Buy, Shoppers) stay out.
    Ok(rows
        .collect::<std::result::Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|l| !l.product.is_empty() && l.paid > 0)
        .filter(|l| lt_money::merchants::brand(&l.store).map_or(true, |b| b.grocery))
        .collect())
}

pub fn grocery_dashboard(v: &Vault, from: NaiveDate, to: NaiveDate, cur: Currency) -> Result<GroceryDashboard> {
    v.require(crate::KEY)?;
    let ls = lines(v, from, to, cur)?;
    let total: i64 = ls.iter().map(|l| l.paid).sum();

    // Per item, in date order.
    let mut by_item: BTreeMap<String, Vec<&Line>> = BTreeMap::new();
    for l in &ls {
        by_item.entry(l.product.clone()).or_default().push(l);
    }
    let mut items: Vec<ItemSpend> = by_item
        .into_iter()
        .map(|(p, mut v)| {
            v.sort_by_key(|l| l.day);
            let unit_of = |l: &Line| (l.paid as f64 / l.qty).round() as i64;
            let sum: i64 = v.iter().map(|l| l.paid).sum();
            let qty: f64 = v.iter().map(|l| l.qty).sum();
            let first = unit_of(v[0]);
            let last = unit_of(v[v.len() - 1]);
            let mut per_store: HashMap<&str, (i64, usize)> = HashMap::new();
            for l in &v {
                let e = per_store.entry(l.store.as_str()).or_default();
                e.0 += unit_of(l);
                e.1 += 1;
            }
            let cheapest = (per_store.len() > 1).then(|| per_store.iter().min_by_key(|(_, (s, n))| s / *n as i64).map(|(k, _)| k.to_string())).flatten();
            let prices: Vec<i64> = v.iter().rev().take(12).rev().map(|l| unit_of(l)).collect();
            ItemSpend {
                name: title(&p),
                shelf: shelf(&p),
                total: Money::from_minor(sum, cur),
                times: v.len(),
                unit_price: Money::from_minor((sum as f64 / qty).round() as i64, cur),
                unit: v[0].unit.clone(),
                first_price: Money::from_minor(first, cur),
                last_price: Money::from_minor(last, cur),
                change_bp: if first > 0 { (last - first) * 10_000 / first } else { 0 },
                cheapest_store: cheapest,
                prices,
                product: p,
            }
        })
        .collect();
    items.sort_by(|a, b| b.total.minor.cmp(&a.total.minor));

    let mut shelves: HashMap<&'static str, i64> = HashMap::new();
    for i in &items {
        *shelves.entry(i.shelf).or_default() += i.total.minor;
    }
    let mut shelves: Vec<(String, Money)> = shelves.into_iter().map(|(k, v)| (k.to_string(), Money::from_minor(v, cur))).collect();
    shelves.sort_by(|a, b| b.1.minor.cmp(&a.1.minor));

    let mut stores: HashMap<String, (i64, std::collections::HashSet<String>)> = HashMap::new();
    for l in &ls {
        let e = stores.entry(l.store.clone()).or_default();
        e.0 += l.paid;
        e.1.insert(l.receipt.clone());
    }
    let mut stores: Vec<StoreSpend> = stores
        .into_iter()
        .map(|(s, (t, r))| StoreSpend { store: s, total: Money::from_minor(t, cur), visits: r.len(), average_basket: Money::from_minor(t / r.len().max(1) as i64, cur) })
        .collect();
    stores.sort_by(|a, b| b.total.minor.cmp(&a.total.minor));

    let six = NaiveDate::from_ymd_opt(to.year(), to.month(), 1).unwrap_or(to).checked_sub_months(chrono::Months::new(5)).unwrap_or(to);
    let mut months: BTreeMap<String, i64> = BTreeMap::new();
    for i in 0..6 {
        let m = six.checked_add_months(chrono::Months::new(i)).unwrap_or(six);
        months.insert(format!("{:04}-{:02}", m.year(), m.month()), 0);
    }
    for l in lines(v, six, to, cur)? {
        if let Some(e) = months.get_mut(&format!("{:04}-{:02}", l.day.year(), l.day.month())) {
            *e += l.paid;
        }
    }

    let receipts: std::collections::HashSet<&str> = ls.iter().map(|l| l.receipt.as_str()).collect();
    let mut moves: Vec<(String, i64)> = items.iter().filter(|i| i.times >= 2 && i.change_bp != 0).map(|i| (i.name.clone(), i.change_bp)).collect();
    moves.sort_by(|a, b| b.1.cmp(&a.1));
    let price_up = moves.iter().filter(|m| m.1 > 0).take(5).cloned().collect();
    let price_down = moves.iter().rev().filter(|m| m.1 < 0).take(5).cloned().collect();

    Ok(GroceryDashboard {
        from,
        to,
        total: Money::from_minor(total, cur),
        receipts: receipts.len(),
        average_basket: Money::from_minor(total / receipts.len().max(1) as i64, cur),
        items,
        shelves,
        stores,
        months: months.into_iter().map(|(k, v)| (k, Money::from_minor(v, cur))).collect(),
        price_up,
        price_down,
    })
}
