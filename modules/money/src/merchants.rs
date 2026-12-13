//! How Canadian merchants show up on bank and card statements, and how to turn
//! that into one clean name and a category.
//!
//! Statement lines are short and messy: store numbers, city names, and often a
//! payment processor's prefix in front of the real shop ("SQ *", "TST*", "PAYPAL *").
//! This table is best-effort and grows over time; the person's own renames
//! (merchant_alias) always win.

/// Prefixes stamped by payment processors. The real merchant follows the prefix.
pub const PROCESSOR_PREFIXES: &[&str] = &[
    "SQ *", "SQ*", "GOSQ.COM*", "TST*", "TST *", "PAYPAL *", "PAYPAL*", "PP*", "PY *", "SP *", "SP*", "SP+", "FS *", "IZ *", "ZTL*", "CKO*", "WPY*", "IC*",
];

pub struct Brand {
    /// Uppercase fragments that identify the merchant anywhere in the line.
    pub patterns: &'static [&'static str],
    pub name: &'static str,
    /// Must match a starter category name, or None to leave it for the person.
    pub category: Option<&'static str>,
    pub grocery: bool,
}

const fn b(patterns: &'static [&'static str], name: &'static str, category: Option<&'static str>, grocery: bool) -> Brand {
    Brand { patterns, name, category, grocery }
}

/// Order matters: more specific patterns first (Costco Gas before Costco).
/// Covers Canada, the US, the UK and Europe. Shared chains (Costco, Walmart,
/// Aldi, Lidl) appear once.
pub const BRANDS: &[Brand] = &[
    // Fuel at grocery/warehouse stores is fuel, not groceries.
    b(&["COSTCO GAS", "COSTCO GASOLINE"], "Costco Gas", Some("Transport"), false),
    b(&["COSTCO PHARMACY"], "Costco Pharmacy", Some("Health"), false),
    b(&["COSTCO", "COSTCO WHOLESALE", "COSTCO.CA"], "Costco", Some("Groceries"), true),
    b(&["WAL-MART", "WALMART", "WM SUPERCENTER"], "Walmart", Some("Groceries"), true),
    // Loblaw banners
    b(&["NO FRILLS", "NOFRILLS"], "No Frills", Some("Groceries"), true),
    b(&["REAL CDN SUPERSTORE", "REAL CANADIAN SUPERSTORE", "RCSS", "ATLANTIC SUPERSTORE", "SUPERSTORE"], "Real Canadian Superstore", Some("Groceries"), true),
    b(&["YOUR INDEPENDENT GROCER", "YOUR INDEPENDENT", "YIG ", "INDEPENDENT CITY MARKET", "VALU-MART", "VALUMART"], "Your Independent Grocer", Some("Groceries"), true),
    b(&["ZEHRS"], "Zehrs", Some("Groceries"), true),
    b(&["FORTINOS"], "Fortinos", Some("Groceries"), true),
    b(&["PROVIGO"], "Provigo", Some("Groceries"), true),
    b(&["MAXI "], "Maxi", Some("Groceries"), true),
    b(&["T&T", "T & T SUPERMARKET"], "T&T Supermarket", Some("Groceries"), true),
    b(&["LOBLAWS", "LOBLAW"], "Loblaws", Some("Groceries"), true),
    b(&["SHOPPERS DRUG", "SHOPPERS DRUG MART", "SDM ", "PHARMAPRIX"], "Shoppers Drug Mart", Some("Health"), false),
    // Sobeys (Empire) banners
    b(&["FRESHCO"], "FreshCo", Some("Groceries"), true),
    b(&["FARM BOY"], "Farm Boy", Some("Groceries"), true),
    b(&["LONGO"], "Longo's", Some("Groceries"), true),
    b(&["SAFEWAY"], "Safeway", Some("Groceries"), true),
    b(&["FOODLAND"], "Foodland", Some("Groceries"), true),
    b(&["THRIFTY FOODS"], "Thrifty Foods", Some("Groceries"), true),
    b(&["SOBEYS"], "Sobeys", Some("Groceries"), true),
    b(&["IGA "], "IGA", Some("Groceries"), true),
    // Metro banners
    b(&["FOOD BASICS"], "Food Basics", Some("Groceries"), true),
    b(&["SUPER C"], "Super C", Some("Groceries"), true),
    b(&["ADONIS"], "Adonis", Some("Groceries"), true),
    b(&["JEAN COUTU"], "Jean Coutu", Some("Health"), false),
    b(&["METRO "], "Metro", Some("Groceries"), true),
    // Other grocery / discount
    b(&["GIANT TIGER"], "Giant Tiger", Some("Groceries"), true),
    b(&["SAVE ON FOODS", "SAVE-ON-FOODS"], "Save-On-Foods", Some("Groceries"), true),
    b(&["HIGHLAND FARMS"], "Highland Farms", Some("Groceries"), true),
    b(&["H MART"], "H Mart", Some("Groceries"), true),
    b(&["DOLLARAMA"], "Dollarama", Some("Shopping"), false),
    // ---------------- United States
    b(&["SAMS CLUB", "SAM'S CLUB", "SAMSCLUB"], "Sam's Club", Some("Groceries"), true),
    b(&["TARGET "], "Target", Some("Shopping"), false),
    b(&["WHOLEFDS", "WHOLE FOODS", "WFM "], "Whole Foods", Some("Groceries"), true),
    b(&["TRADER JOE"], "Trader Joe's", Some("Groceries"), true),
    b(&["KROGER"], "Kroger", Some("Groceries"), true),
    b(&["ALBERTSONS"], "Albertsons", Some("Groceries"), true),
    b(&["PUBLIX"], "Publix", Some("Groceries"), true),
    b(&["H-E-B", "HEB "], "H-E-B", Some("Groceries"), true),
    b(&["WEGMANS"], "Wegmans", Some("Groceries"), true),
    b(&["MEIJER"], "Meijer", Some("Groceries"), true),
    b(&["FOOD LION"], "Food Lion", Some("Groceries"), true),
    b(&["STOP & SHOP", "STOP&SHOP"], "Stop & Shop", Some("Groceries"), true),
    b(&["GIANT EAGLE"], "Giant Eagle", Some("Groceries"), true),
    b(&["SPROUTS"], "Sprouts", Some("Groceries"), true),
    b(&["HARRIS TEETER"], "Harris Teeter", Some("Groceries"), true),
    b(&["RALPHS"], "Ralphs", Some("Groceries"), true),
    b(&["FRED MEYER"], "Fred Meyer", Some("Groceries"), true),
    b(&["WINCO"], "WinCo", Some("Groceries"), true),
    b(&["DOLLAR GENERAL", "DOLLAR-GENERAL"], "Dollar General", Some("Shopping"), false),
    b(&["DOLLAR TREE", "DOLLARTREE"], "Dollar Tree", Some("Shopping"), false),
    b(&["CVS"], "CVS", Some("Health"), false),
    b(&["WALGREENS"], "Walgreens", Some("Health"), false),
    b(&["LOWES", "LOWE'S"], "Lowe's", Some("Shopping"), false),
    b(&["CHIPOTLE"], "Chipotle", Some("Eating out"), false),
    b(&["DUNKIN"], "Dunkin'", Some("Eating out"), false),
    b(&["CHICK-FIL-A", "CHICKFILA"], "Chick-fil-A", Some("Eating out"), false),
    b(&["GRUBHUB"], "Grubhub", Some("Eating out"), false),
    b(&["CHEVRON"], "Chevron", Some("Transport"), false),
    b(&["EXXON", "EXXONMOBIL", "MOBIL "], "ExxonMobil", Some("Transport"), false),
    b(&["SPEEDWAY"], "Speedway", Some("Transport"), false),
    b(&["7-ELEVEN", "7 ELEVEN", "7-ELEVN"], "7-Eleven", None, false),
    b(&["WAWA"], "Wawa", None, false),
    b(&["VERIZON", "VZWRLSS"], "Verizon", Some("Internet & phone"), false),
    b(&["AT&T", "ATT*"], "AT&T", Some("Internet & phone"), false),
    b(&["T-MOBILE", "TMOBILE"], "T-Mobile", Some("Internet & phone"), false),
    b(&["COMCAST", "XFINITY"], "Xfinity", Some("Internet & phone"), false),
    b(&["SPECTRUM"], "Spectrum", Some("Internet & phone"), false),
    b(&["HULU"], "Hulu", Some("Subscriptions"), false),
    b(&["VENMO"], "Venmo", None, false),
    b(&["CASH APP", "SQ *CASH APP"], "Cash App", None, false),
    b(&["ZELLE"], "Zelle", None, false),
    // ---------------- United Kingdom
    b(&["TESCO PFS", "TESCO PETROL"], "Tesco Petrol", Some("Transport"), false),
    b(&["TESCO"], "Tesco", Some("Groceries"), true),
    b(&["SAINSBURYS PETROL", "SAINSBURY'S PETROL"], "Sainsbury's Petrol", Some("Transport"), false),
    b(&["SAINSBURYS", "SAINSBURY'S", "SAINSBURY", "JS ONLINE"], "Sainsbury's", Some("Groceries"), true),
    b(&["ASDA"], "Asda", Some("Groceries"), true),
    b(&["WM MORRISON", "MORRISONS", "MORRISON"], "Morrisons", Some("Groceries"), true),
    b(&["WAITROSE"], "Waitrose", Some("Groceries"), true),
    b(&["M&S SIMPLY FOOD", "M & S", "M&S ", "MARKS & SPENCER", "MARKS&SPENCER", "MARKS AND SPENCER"], "M&S", Some("Groceries"), true),
    b(&["CO-OP GROUP", "CO-OP FOOD", "COOP FOOD", "CO OP FOOD"], "Co-op", Some("Groceries"), true),
    b(&["ICELAND"], "Iceland", Some("Groceries"), true),
    b(&["OCADO"], "Ocado", Some("Groceries"), true),
    b(&["BOOTS"], "Boots", Some("Health"), false),
    b(&["SUPERDRUG"], "Superdrug", Some("Health"), false),
    b(&["GREGGS"], "Greggs", Some("Eating out"), false),
    b(&["PRET A MANGER", "PRET "], "Pret", Some("Eating out"), false),
    b(&["COSTA COFFEE", "COSTA "], "Costa", Some("Eating out"), false),
    b(&["DELIVEROO"], "Deliveroo", Some("Eating out"), false),
    b(&["JUST EAT", "JUSTEAT"], "Just Eat", Some("Eating out"), false),
    b(&["TFL TRAVEL", "TFL.GOV", "TRANSPORT FOR LONDON"], "TfL", Some("Transport"), false),
    b(&["TRAINLINE"], "Trainline", Some("Travel"), false),
    b(&["BRITISH GAS"], "British Gas", Some("Utilities"), false),
    b(&["OCTOPUS ENERGY"], "Octopus Energy", Some("Utilities"), false),
    b(&["COUNCIL TAX"], "Council Tax", Some("Utilities"), false),
    b(&["BRITISH TELECOM", "BT GROUP", "BT BROADBAND"], "BT", Some("Internet & phone"), false),
    b(&["EE LIMITED", "EE MOBILE"], "EE", Some("Internet & phone"), false),
    b(&["VODAFONE"], "Vodafone", Some("Internet & phone"), false),
    b(&["VIRGIN MEDIA"], "Virgin Media", Some("Internet & phone"), false),
    b(&["SKY DIGITAL", "SKY UK", "SKY SUBSCRIPTION"], "Sky", Some("Subscriptions"), false),
    b(&["ARGOS"], "Argos", Some("Shopping"), false),
    b(&["PRIMARK"], "Primark", Some("Shopping"), false),
    // ---------------- Europe
    b(&["ALDI"], "Aldi", Some("Groceries"), true),
    b(&["LIDL"], "Lidl", Some("Groceries"), true),
    b(&["CARREFOUR"], "Carrefour", Some("Groceries"), true),
    b(&["AUCHAN"], "Auchan", Some("Groceries"), true),
    b(&["E.LECLERC", "LECLERC"], "E.Leclerc", Some("Groceries"), true),
    b(&["INTERMARCHE"], "Intermarché", Some("Groceries"), true),
    b(&["MONOPRIX"], "Monoprix", Some("Groceries"), true),
    b(&["FRANPRIX"], "Franprix", Some("Groceries"), true),
    b(&["REWE"], "REWE", Some("Groceries"), true),
    b(&["EDEKA"], "EDEKA", Some("Groceries"), true),
    b(&["KAUFLAND"], "Kaufland", Some("Groceries"), true),
    b(&["NETTO"], "Netto", Some("Groceries"), true),
    b(&["PENNY"], "Penny", Some("Groceries"), true),
    b(&["DM-DROGERIE", "DM DROGERIE", "DM FIL"], "dm", Some("Health"), false),
    b(&["ROSSMANN"], "Rossmann", Some("Health"), false),
    b(&["ALBERT HEIJN", "AH TO GO"], "Albert Heijn", Some("Groceries"), true),
    b(&["JUMBO"], "Jumbo", Some("Groceries"), true),
    b(&["DELHAIZE"], "Delhaize", Some("Groceries"), true),
    b(&["COLRUYT"], "Colruyt", Some("Groceries"), true),
    b(&["MERCADONA"], "Mercadona", Some("Groceries"), true),
    b(&["ESSELUNGA"], "Esselunga", Some("Groceries"), true),
    b(&["CONAD"], "Conad", Some("Groceries"), true),
    b(&["BILLA"], "Billa", Some("Groceries"), true),
    b(&["SPAR "], "Spar", Some("Groceries"), true),
    b(&["BIEDRONKA"], "Biedronka", Some("Groceries"), true),
    b(&["ZABKA", "ŻABKA"], "Żabka", Some("Groceries"), true),
    b(&["DINO POLSKA", "DINO "], "Dino", Some("Groceries"), true),
    b(&["ROSSMAN "], "Rossmann", Some("Health"), false),
    b(&["DEUTSCHE BAHN", "DB VERTRIEB"], "Deutsche Bahn", Some("Travel"), false),
    b(&["SNCF"], "SNCF", Some("Travel"), false),
    b(&["RYANAIR"], "Ryanair", Some("Travel"), false),
    b(&["EASYJET"], "easyJet", Some("Travel"), false),
    b(&["BOLT.EU", "BOLT "], "Bolt", Some("Transport"), false),
    b(&["FREENOW", "FREE NOW"], "FREENOW", Some("Transport"), false),
    b(&["GLOVO"], "Glovo", Some("Eating out"), false),
    b(&["WOLT"], "Wolt", Some("Eating out"), false),
    b(&["ZALANDO"], "Zalando", Some("Shopping"), false),
    b(&["ALLEGRO"], "Allegro", Some("Shopping"), false),
    b(&["H&M", "H & M"], "H&M", Some("Shopping"), false),
    b(&["DECATHLON"], "Decathlon", Some("Shopping"), false),
    // ---------------- India
    b(&["DMART", "D MART", "D-MART", "AVENUE SUPERMARTS"], "DMart", Some("Groceries"), true),
    b(&["RELIANCE FRESH", "RELIANCE SMART", "SMART BAZAAR", "RELIANCE RETAIL", "JIOMART"], "Reliance Retail", Some("Groceries"), true),
    b(&["BIGBASKET", "BIG BASKET", "BBNOW", "BB DAILY"], "BigBasket", Some("Groceries"), true),
    b(&["BLINKIT", "GROFERS"], "Blinkit", Some("Groceries"), true),
    b(&["ZEPTO", "KIRANAKART"], "Zepto", Some("Groceries"), true),
    b(&["INSTAMART"], "Swiggy Instamart", Some("Groceries"), true),
    b(&["SPENCERS", "SPENCER'S"], "Spencer's", Some("Groceries"), true),
    b(&["MORE RETAIL", "MORE SUPERMARKET", "MORE HYPERMARKET"], "More", Some("Groceries"), true),
    b(&["STAR BAZAAR", "STAR MARKET"], "Star Bazaar", Some("Groceries"), true),
    b(&["NATURES BASKET", "NATURE'S BASKET"], "Nature's Basket", Some("Groceries"), true),
    b(&["RATNADEEP"], "Ratnadeep", Some("Groceries"), true),
    b(&["LULU HYPERMARKET", "LULU "], "Lulu", Some("Groceries"), true),
    b(&["VISHAL MEGA MART", "VISHAL MEGAMART"], "Vishal Mega Mart", Some("Shopping"), false),
    b(&["SWIGGY"], "Swiggy", Some("Eating out"), false),
    b(&["ZOMATO"], "Zomato", Some("Eating out"), false),
    b(&["OLA CABS", "OLACABS", "ANI TECHNOLOGIES"], "Ola", Some("Transport"), false),
    b(&["RAPIDO"], "Rapido", Some("Transport"), false),
    b(&["IRCTC"], "IRCTC", Some("Travel"), false),
    b(&["FLIPKART"], "Flipkart", Some("Shopping"), false),
    b(&["MYNTRA"], "Myntra", Some("Shopping"), false),
    b(&["NYKAA"], "Nykaa", Some("Shopping"), false),
    b(&["MEESHO"], "Meesho", Some("Shopping"), false),
    b(&["RELIANCE JIO", "JIO "], "Jio", Some("Internet & phone"), false),
    b(&["BHARTI AIRTEL", "AIRTEL"], "Airtel", Some("Internet & phone"), false),
    b(&["VODAFONE IDEA", "VI "], "Vi", Some("Internet & phone"), false),
    b(&["BSNL"], "BSNL", Some("Internet & phone"), false),
    b(&["TATA POWER", "BESCOM", "MSEDCL", "ADANI ELECTRICITY", "TORRENT POWER", "BSES"], "Electricity", Some("Utilities"), false),
    b(&["INDIAN OIL", "IOCL"], "Indian Oil", Some("Transport"), false),
    b(&["BHARAT PETROLEUM", "BPCL"], "Bharat Petroleum", Some("Transport"), false),
    b(&["HINDUSTAN PETROLEUM", "HPCL"], "HP Petrol", Some("Transport"), false),
    b(&["PAYTM"], "Paytm", None, false),
    b(&["PHONEPE"], "PhonePe", None, false),
    // ---------------- Bangladesh
    b(&["SHWAPNO", "ACI LOGISTICS"], "Shwapno", Some("Groceries"), true),
    b(&["AGORA"], "Agora", Some("Groceries"), true),
    b(&["MEENA BAZAR", "MEENA BAZAAR"], "Meena Bazar", Some("Groceries"), true),
    b(&["UNIMART"], "Unimart", Some("Groceries"), true),
    b(&["PRINCE BAZAR", "PRINCE BAZAAR"], "Prince Bazar", Some("Groceries"), true),
    b(&["DAILY SHOPPING"], "Daily Shopping", Some("Groceries"), true),
    b(&["LAVENDER SUPER"], "Lavender", Some("Groceries"), true),
    b(&["KHULSHI MART"], "Khulshi Mart", Some("Groceries"), true),
    b(&["PQS"], "PQS", Some("Groceries"), true),
    b(&["CHALDAL"], "Chaldal", Some("Groceries"), true),
    b(&["FOODPANDA", "FOOD PANDA"], "foodpanda", Some("Eating out"), false),
    b(&["PATHAO"], "Pathao", Some("Transport"), false),
    b(&["DARAZ"], "Daraz", Some("Shopping"), false),
    b(&["AARONG"], "Aarong", Some("Shopping"), false),
    b(&["BKASH"], "bKash", None, false),
    b(&["NAGAD"], "Nagad", None, false),
    b(&["GRAMEENPHONE", "GP "], "Grameenphone", Some("Internet & phone"), false),
    b(&["ROBI AXIATA", "ROBI "], "Robi", Some("Internet & phone"), false),
    b(&["BANGLALINK"], "Banglalink", Some("Internet & phone"), false),
    b(&["DESCO", "DPDC", "BPDB", "NESCO", "WZPDCL"], "Electricity", Some("Utilities"), false),
    b(&["TITAS GAS"], "Titas Gas", Some("Utilities"), false),
    b(&["DHAKA WASA", "WASA"], "WASA", Some("Utilities"), false),
    // ---------------- Money sent abroad, AI tools, travel, loans and insurance
    b(&["TAPTAP SEND", "TAPTAPSEND"], "Taptap Send", Some("Sending money home"), false),
    b(&["REMITLY"], "Remitly", Some("Sending money home"), false),
    b(&["WESTERN UNION"], "Western Union", Some("Sending money home"), false),
    b(&["MONEYGRAM"], "MoneyGram", Some("Sending money home"), false),
    b(&["WORLDREMIT"], "WorldRemit", Some("Sending money home"), false),
    b(&["WISE INC", "TRANSFERWISE", "WISE.COM"], "Wise", Some("Sending money home"), false),
    b(&["ANTHROPIC", "CLAUDE.AI"], "Claude (Anthropic)", Some("Subscriptions"), false),
    b(&["OPENAI", "CHATGPT"], "ChatGPT (OpenAI)", Some("Subscriptions"), false),
    b(&["FLIXBUS"], "FlixBus", Some("Travel"), false),
    b(&["GREYHOUND"], "Greyhound", Some("Travel"), false),
    b(&["MEGABUS"], "Megabus", Some("Travel"), false),
    b(&["AIR CANADA"], "Air Canada", Some("Travel"), false),
    b(&["WESTJET"], "WestJet", Some("Travel"), false),
    b(&["PORTER AIR"], "Porter", Some("Travel"), false),
    b(&["TOYOTA FINANCE", "TOYOTA CREDIT"], "Toyota Financial", Some("Loan payments"), false),
    b(&["HONDA FINANCE", "HONDA CANADA FIN"], "Honda Financial", Some("Loan payments"), false),
    b(&["PERSONAL INSURANCE", "INTACT INS", "DESJARDINS INS", "BELAIRDIRECT", "SONNET INS", "TD INSURANCE", "CHUBB"], "Insurance", Some("Insurance"), false),
    b(&["ADIDAS"], "Adidas", Some("Shopping"), false),
    b(&["NIKE"], "Nike", Some("Shopping"), false),
    // Delivery apps: the app is the merchant
    b(&["INSTACART"], "Instacart", Some("Groceries"), true),
    b(&["UBER EATS", "UBER* EATS", "UBER *EATS", "UBEREATS"], "Uber Eats", Some("Eating out"), false),
    b(&["DOORDASH", "DD *"], "DoorDash", Some("Eating out"), false),
    b(&["SKIPTHEDISHES", "SKIP THE DISHES"], "SkipTheDishes", Some("Eating out"), false),
    b(&["UBER TRIP", "UBER* TRIP", "UBER *TRIP", "UBER CANADA"], "Uber", Some("Transport"), false),
    b(&["LYFT"], "Lyft", Some("Transport"), false),
    // Coffee and quick food
    b(&["TIM HORTONS", "TIMHORTONS", "TIM HORTON"], "Tim Hortons", Some("Eating out"), false),
    b(&["STARBUCKS"], "Starbucks", Some("Eating out"), false),
    b(&["MCDONALD", "MCDONALDS"], "McDonald's", Some("Eating out"), false),
    b(&["A&W", "A & W"], "A&W", Some("Eating out"), false),
    b(&["SUBWAY"], "Subway", Some("Eating out"), false),
    b(&["PIZZA PIZZA"], "Pizza Pizza", Some("Eating out"), false),
    // Fuel
    b(&["PETRO-CANADA", "PETRO CANADA", "PETROCAN", "PETRO-CAN"], "Petro-Canada", Some("Transport"), false),
    b(&["ESSO"], "Esso", Some("Transport"), false),
    b(&["SHELL "], "Shell", Some("Transport"), false),
    b(&["ULTRAMAR"], "Ultramar", Some("Transport"), false),
    b(&["PIONEER"], "Pioneer", Some("Transport"), false),
    b(&["HUSKY"], "Husky", Some("Transport"), false),
    b(&["IRVING"], "Irving", Some("Transport"), false),
    // Transit
    b(&["PRESTO"], "PRESTO", Some("Transport"), false),
    b(&["OC TRANSPO"], "OC Transpo", Some("Transport"), false),
    b(&["VIA RAIL"], "VIA Rail", Some("Travel"), false),
    // Online shopping and digital
    b(&["AMAZON PRIME", "PRIME VIDEO", "AMZN DIGITAL", "AMAZON DIGITAL"], "Amazon Prime", Some("Subscriptions"), false),
    b(&["AMZN MKTP", "AMAZON.CA", "AMAZON MKTPL", "AMAZON MARKETPLACE", "AMZN.CA", "AMAZON"], "Amazon", Some("Shopping"), false),
    b(&["APPLE.COM/BILL", "APPLE.COM BILL", "ITUNES"], "Apple", Some("Subscriptions"), false),
    b(&["GOOGLE *YOUTUBE", "YOUTUBE"], "YouTube", Some("Subscriptions"), false),
    b(&["GOOGLE *", "GOOGLE*", "GOOGLE PLAY"], "Google", Some("Subscriptions"), false),
    b(&["NETFLIX"], "Netflix", Some("Subscriptions"), false),
    b(&["SPOTIFY"], "Spotify", Some("Subscriptions"), false),
    b(&["DISNEY PLUS", "DISNEYPLUS", "DISNEY+"], "Disney+", Some("Subscriptions"), false),
    b(&["CRAVE"], "Crave", Some("Subscriptions"), false),
    b(&["MICROSOFT", "MSFT", "XBOX"], "Microsoft", Some("Subscriptions"), false),
    // Phone, internet, utilities
    b(&["ROGERS"], "Rogers", Some("Internet & phone"), false),
    b(&["BELL CANADA", "BELL MOBILITY", "BELL MOBIL"], "Bell", Some("Internet & phone"), false),
    b(&["TELUS"], "Telus", Some("Internet & phone"), false),
    b(&["FIDO"], "Fido", Some("Internet & phone"), false),
    b(&["KOODO"], "Koodo", Some("Internet & phone"), false),
    b(&["VIRGIN PLUS", "VIRGIN MOBILE"], "Virgin Plus", Some("Internet & phone"), false),
    b(&["FREEDOM MOBILE"], "Freedom Mobile", Some("Internet & phone"), false),
    b(&["VIDEOTRON"], "Videotron", Some("Internet & phone"), false),
    b(&["HYDRO OTTAWA", "HYDRO ONE", "TORONTO HYDRO", "HYDRO-QUEBEC", "HYDRO QUEBEC"], "Hydro", Some("Utilities"), false),
    b(&["ENBRIDGE"], "Enbridge Gas", Some("Utilities"), false),
    // Big-box and other retail
    b(&["CANADIAN TIRE", "CDN TIRE"], "Canadian Tire", Some("Shopping"), false),
    b(&["HOME DEPOT"], "Home Depot", Some("Shopping"), false),
    b(&["BEST BUY"], "Best Buy", Some("Shopping"), false),
    b(&["IKEA"], "IKEA", Some("Shopping"), false),
    b(&["WINNERS"], "Winners", Some("Shopping"), false),
    b(&["HOMESENSE"], "HomeSense", Some("Shopping"), false),
    b(&["SPORT CHEK"], "Sport Chek", Some("Shopping"), false),
    b(&["LCBO"], "LCBO", None, false),
    b(&["BEER STORE"], "The Beer Store", None, false),
    b(&["SAQ "], "SAQ", None, false),
];

/// Remove a processor prefix: "SQ *BLUE BOTTLE" -> "BLUE BOTTLE".
/// Indian UPI lines ("UPI/DR/412345678901/SWIGGY/YESB/...") keep the payee part.
pub fn strip_processor(raw: &str) -> String {
    let up = raw.trim().to_uppercase();
    if up.starts_with("UPI/") || up.starts_with("UPI-") {
        let parts: Vec<&str> = up.split(['/', '-']).map(str::trim).filter(|p| !p.is_empty()).collect();
        if let Some(p) = parts.iter().skip(1).find(|p| !["DR", "CR", "P2M", "P2A", "UPI"].contains(p) && !p.chars().all(|c| c.is_ascii_digit()) && p.len() > 2) {
            return p.to_string();
        }
    }
    for p in PROCESSOR_PREFIXES {
        if let Some(rest) = up.strip_prefix(p) {
            return rest.trim().to_string();
        }
    }
    up
}

fn squash(s: &str) -> String {
    let t: String = s.to_uppercase().chars().map(|c| if c == '*' || c == '#' || c == '/' || c == '.' { ' ' } else { c }).collect();
    format!(" {} ", t.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Known brand for a statement line, if any. Patterns match on word starts, so
/// "IGA" doesn't hit "VIGA" and "METRO" doesn't hit "METROPOLITAN".
pub fn brand(raw: &str) -> Option<&'static Brand> {
    // The patterns, squashed once (squashing ~1,100 of them on every line was most of the cost of a big vault):
    // (brand, text to find). Patterns ending in a space ("IGA ") must be a whole word; others may run on ("PETROCAN...").
    static PATS: std::sync::OnceLock<Vec<(usize, String)>> = std::sync::OnceLock::new();
    let pats = PATS.get_or_init(|| {
        BRANDS.iter().enumerate().flat_map(|(i, b)| b.patterns.iter().map(move |p| {
            let pat = squash(p);
            let pat = pat.trim_end();
            (i, if p.ends_with(' ') { format!("{pat} ") } else { pat.to_string() })
        })).collect()
    });
    let line = squash(raw);
    pats.iter().find(|(_, p)| line.contains(p.as_str())).map(|(i, _)| &BRANDS[*i])
}

/// Words that are noise on statement lines.
const NOISE: &[&str] = &[
    "POS", "PURCHASE", "INTERAC", "IDP", "DEBIT", "VISA", "MC", "PMT", "PAYMENT", "PREAUTHORIZED", "PRE-AUTHORIZED", "PAP", "RECURRING", "ONLINE", "WWW", "INC", "LTD", "CORP", "CO", "CANADA", "CDN", "CA",
    "ON", "QC", "BC", "AB", "MB", "SK", "NS", "NB", "NL", "PE", "OTTAWA", "TORONTO", "NEPEAN", "KANATA", "ORLEANS", "GATINEAU", "MONTREAL", "VANCOUVER", "CALGARY", "EDMONTON", "MISSISSAUGA", "BRAMPTON",
    "USA", "US", "NY", "CA", "TX", "FL", "WA", "GB", "UK", "LONDON", "GBR", "DEU", "FRA", "NLD", "POL", "ESP", "ITA", "EUR", "CARD", "CONTACTLESS", "KARTENZAHLUNG", "PAIEMENT", "CB", "ZAKUP",
    "APOS", "OPOS", "ONCA", "QCCA", "BCCA", "ABCA", "MBCA", "SKCA", "NSCA", "NBCA", "CAUS", "NYUS", "TXUS", "CAUS", "INC", "UPI", "IMPS", "NEFT", "RTGS", "PVT", "PRIVATE", "LIMITED", "LLP", "DHAKA", "CHATTOGRAM", "CHITTAGONG", "MUMBAI", "DELHI", "BENGALURU", "BANGALORE", "HYDERABAD", "CHENNAI", "KOLKATA", "PUNE", "IN", "IND", "BD", "BGD",
];

/// One clean display name for a statement line.
pub fn clean_name(raw: &str) -> String {
    // The same statement text comes back thousands of times in a few years of records: remember the answer.
    thread_local!(static SEEN: std::cell::RefCell<std::collections::HashMap<String, String>> = Default::default());
    if let Some(n) = SEEN.with(|m| m.borrow().get(raw).cloned()) {
        return n;
    }
    let n = clean_name_uncached(raw);
    SEEN.with(|m| {
        let mut m = m.borrow_mut();
        if m.len() > 20_000 {
            m.clear();
        }
        m.insert(raw.to_string(), n.clone());
    });
    n
}

fn clean_name_uncached(raw: &str) -> String {
    if let Some(b) = brand(raw) {
        return b.name.to_string();
    }
    // Card payments come in many wordings ("PAYMENT THANK YOU", "PAYMENT - VISA"); stripping
    // the bank words leaves "Thank You" or a card name. Call them what they are.
    let up = raw.to_uppercase();
    if up.contains("PAYMENT") && !up.contains("E-TRANSFER") {
        let rest: Vec<&str> = up
            .split(|c: char| !c.is_ascii_alphabetic())
            .filter(|w| !w.is_empty() && !["PAYMENT", "PYMT", "THANK", "YOU", "MERCI", "VISA", "MASTERCARD", "MC", "AMEX", "CARD", "CREDIT", "RECEIVED", "PAIEMENT"].contains(w))
            .collect();
        if rest.is_empty() {
            return "Card payment".into();
        }
    }
    let s = strip_processor(raw);
    let words: Vec<String> = s
        .split(|c: char| c.is_whitespace() || c == '*' || c == '#' || c == '/')
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '&' && c != '\''))
        .filter(|w| !w.is_empty() && !w.chars().any(|c| c.is_ascii_digit()) && !NOISE.contains(w))
        .take(3)
        .map(|w| {
            let lower = w.to_lowercase();
            let mut c = lower.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect();
    if words.is_empty() { "Unknown".into() } else { words.join(" ").trim_end_matches(".com").trim_end_matches(".ca").to_string() }
}

pub fn is_grocery(raw: &str) -> bool {
    brand(raw).is_some_and(|b| b.grocery)
}

pub fn suggested_category(raw: &str) -> Option<&'static str> {
    brand(raw).and_then(|b| b.category)
}
