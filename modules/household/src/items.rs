//! Receipt item names. Grocery receipts print short, upper-case names with store
//! brands, sizes and item numbers mixed in ("KS ORG CHKN THGH 2KG", "PC HOMO MILK 4L").
//! This turns them into one plain item name so the same thing groups together
//! across stores and weeks. Best-effort; your own renames (item_alias) always win.

/// Store and private-label brands seen at the front of receipt lines.
pub const STORE_BRANDS: &[(&[&str], &str)] = &[
    (&["KS", "KIRKLAND", "KIRK", "KSIG"], "Kirkland Signature"),
    (&["PC", "PRES", "PRESIDENTS", "PRESIDENT'S"], "President's Choice"),
    (&["NN", "NONAME", "NO-NAME"], "No Name"),
    (&["GV", "GREAT VALUE", "GRTVAL"], "Great Value"),
    (&["CMPL", "COMPL", "COMPLIMENTS"], "Compliments"),
    (&["SEL", "SELECTION"], "Selection"),
    (&["IRR", "IRRESISTIBLES"], "Irresistibles"),
    (&["FM", "FARMERS MARKET", "FMRS MKT"], "Farmer's Market"),
    (&["LIFE BRAND", "LB"], "Life Brand"),
    // US
    (&["GG", "GOOD&GATHER", "GOOD & GATHER"], "Good & Gather"),
    (&["SIMPLE TRUTH"], "Simple Truth"),
    (&["KRO", "KROGER"], "Kroger"),
    (&["TJ", "TRADER JOE'S", "TRADER JOES"], "Trader Joe's"),
    (&["WFM"], "365 Whole Foods"),
    // UK
    (&["TESCO", "TSC"], "Tesco"),
    (&["SNSBRY", "SAINSBURYS", "JS"], "Sainsbury's"),
    (&["ASDA"], "Asda"),
    (&["M&S"], "M&S"),
    (&["ESSENTIAL WAITROSE"], "Waitrose Essential"),
    // Europe (Aldi / Lidl house brands)
    (&["MILBONA"], "Milbona"),
    (&["MILSANI"], "Milsani"),
    (&["CARREFOUR", "CRF"], "Carrefour"),
    // India: store labels and the big national brands printed first on receipts
    (&["DMART", "D MART", "PREMIA"], "DMart"),
    (&["GOOD LIFE", "GOODLIFE"], "Good Life"),
    (&["FRESHO"], "Fresho"),
    (&["BB ROYAL", "BBROYAL"], "BB Royal"),
    (&["BB POPULAR"], "BB Popular"),
    (&["AMUL"], "Amul"),
    (&["AASHIRVAAD", "ASHIRVAAD"], "Aashirvaad"),
    (&["TATA"], "Tata"),
    (&["FORTUNE"], "Fortune"),
    (&["MDH"], "MDH"),
    (&["EVEREST"], "Everest"),
    (&["BRITANNIA"], "Britannia"),
    (&["PARLE"], "Parle"),
    (&["HALDIRAM", "HALDIRAMS"], "Haldiram's"),
    (&["MOTHER DAIRY"], "Mother Dairy"),
    (&["NANDINI"], "Nandini"),
    // Bangladesh
    (&["SHWAPNO"], "Shwapno"),
    (&["PRAN"], "PRAN"),
    (&["RADHUNI"], "Radhuni"),
    (&["TEER"], "Teer"),
    (&["ACI PURE", "ACI"], "ACI"),
    (&["AARONG", "AARONG DAIRY"], "Aarong Dairy"),
    (&["MILK VITA", "MILKVITA"], "Milk Vita"),
    (&["RUPCHANDA"], "Rupchanda"),
    (&["IGLOO"], "Igloo"),
    (&["BASHUNDHARA"], "Bashundhara"),
    (&["DANISH"], "Danish"),
];

/// Common receipt abbreviations -> words.
pub const ABBREVIATIONS: &[(&str, &str)] = &[
    ("ORG", "organic"), ("ORGNC", "organic"), ("BNLS", "boneless"), ("SKLS", "skinless"), ("BNLSSKLS", "boneless skinless"),
    ("CHKN", "chicken"), ("CHK", "chicken"), ("CKN", "chicken"), ("BRST", "breast"), ("BRSTS", "breast"), ("THGH", "thighs"), ("THGHS", "thighs"),
    ("GRND", "ground"), ("GRD", "ground"), ("BF", "beef"), ("BEEF", "beef"), ("PRK", "pork"), ("SAUS", "sausage"), ("SLMN", "salmon"), ("FLT", "fillet"), ("FILL", "fillet"),
    ("HOMO", "milk"), ("MLK", "milk"), ("2%MLK", "milk"), ("SKM", "skim milk"), ("BTR", "butter"), ("BUTR", "butter"), ("CHS", "cheese"), ("CHDR", "cheddar"), ("MOZZ", "mozzarella"),
    ("YGT", "yogurt"), ("YOG", "yogurt"), ("YOGRT", "yogurt"), ("GRK", "greek"), ("CRM", "cream"), ("LG", "large"), ("XLG", "extra large"), ("EGGS", "eggs"), ("EGG", "eggs"),
    ("BRD", "bread"), ("WHT", "white"), ("WW", "whole wheat"), ("WHL", "whole"), ("GRN", "green"), ("RED", "red"), ("YLW", "yellow"),
    ("BAN", "bananas"), ("BNNA", "bananas"), ("BANANA", "bananas"), ("TOM", "tomatoes"), ("TOMS", "tomatoes"), ("POT", "potatoes"), ("POTS", "potatoes"), ("ONN", "onions"), ("ONION", "onions"),
    ("APPL", "apples"), ("APPLE", "apples"), ("AVO", "avocado"), ("CUC", "cucumber"), ("CUKE", "cucumber"), ("LETT", "lettuce"), ("SPIN", "spinach"), ("BROC", "broccoli"), ("CARR", "carrots"), ("CRT", "carrots"),
    ("STRWB", "strawberries"), ("STRAWB", "strawberries"), ("BLUEB", "blueberries"), ("GRP", "grapes"), ("ORNG", "oranges"), ("LMN", "lemons"), ("GNGR", "ginger"), ("GRLC", "garlic"), ("CILNTR", "cilantro"),
    ("BSMTI", "basmati"), ("BASMT", "basmati"), ("RCE", "rice"), ("FLR", "flour"), ("OIL", "oil"), ("OLV", "olive"), ("EVOO", "extra virgin olive oil"), ("SUG", "sugar"), ("SLT", "salt"),
    ("PNT", "peanut"), ("PB", "peanut butter"), ("CRL", "cereal"), ("OAT", "oats"), ("COF", "coffee"), ("COFF", "coffee"), ("TEA", "tea"), ("JCE", "juice"), ("JC", "juice"), ("OJ", "orange juice"),
    ("WTR", "water"), ("SPRKL", "sparkling"), ("SPKL", "sparkling"), ("CHPS", "chips"), ("CKIE", "cookies"), ("CHOC", "chocolate"), ("FRZ", "frozen"), ("FRZN", "frozen"),
    ("PPR", "paper"), ("TWL", "towel"), ("TWLS", "towels"), ("TP", "toilet paper"), ("BATH TISS", "toilet paper"), ("DTRG", "detergent"), ("LNDRY", "laundry"), ("DISH", "dish"),
];

fn is_size(w: &str) -> bool {
    // 2L, 4L, 1KG, 500G, 12CT, X12, 1.36KG, 6PK, 750ML, 12X355ML, 2%
    let w = w.trim_matches(|c: char| c == '(' || c == ')');
    let has_digit = w.chars().any(|c| c.is_ascii_digit());
    let tail = w.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == 'X' || c == 'x');
    has_digit && (tail.is_empty() || ["L", "ML", "KG", "G", "LB", "LBS", "OZ", "CT", "PK", "EA", "%", "PCS", "ROLL", "ROLLS"].iter().any(|u| tail.eq_ignore_ascii_case(u)) || w.starts_with('X') || w.starts_with('x'))
}

/// "KS ORG CHKN THGH 2KG" -> ("organic chicken thighs", Some("Kirkland Signature")).
pub fn parse_item(raw: &str) -> (String, Option<&'static str>) {
    let up = raw.to_uppercase().replace(['*', '#', '/', ','], " ");
    let mut words: Vec<&str> = up.split_whitespace().collect();
    // Leading item numbers (Costco and others print the SKU first).
    while words.first().is_some_and(|w| w.chars().all(|c| c.is_ascii_digit()) && w.len() >= 3) {
        words.remove(0);
    }
    let mut brand = None;
    for (keys, name) in STORE_BRANDS {
        for k in *keys {
            let kw: Vec<&str> = k.split_whitespace().collect();
            if words.len() > kw.len() && words[..kw.len()] == kw[..] {
                brand = Some(*name);
                words.drain(..kw.len());
                break;
            }
        }
        if brand.is_some() {
            break;
        }
    }
    let mut out: Vec<String> = vec![];
    for w in words {
        if is_size(w) || w.len() < 2 || w.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let word = ABBREVIATIONS.iter().find(|(a, _)| *a == w).map(|(_, full)| full.to_string()).unwrap_or_else(|| w.to_lowercase());
        for part in word.split_whitespace() {
            if out.last().map(String::as_str) != Some(part) {
                out.push(part.to_string());
            }
        }
        if out.len() >= 4 {
            break;
        }
    }
    (out.join(" "), brand)
}
