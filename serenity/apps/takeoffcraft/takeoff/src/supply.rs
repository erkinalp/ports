//! `supply.js` — supplier stock and lead-time files (TakeoffCraft 0.8 EG.51). DOM-free: a supplier's stock list (CSV:
//! item, SKU, in stock, lead time, price, unit, supplier) is read, matched to what the takeoff needs (the estimate
//! rows with waste), and each need is checked: enough in stock? how long to wait? The result is plain data and a list
//! of problems in the shared shape. Nothing leaves the computer and nothing asks a supplier.
//!
//! `read_supply_rows` / `read_supply_csv` (`parse_stock`, `parse_lead`); the part kept in the project file
//! (`empty_supply`, `read_supply`, `write_supply`, `add_source`); `needs_of`, `check`, `problems_of`,
//! `library_prices`.

use crate::jv::{self, n, s};
use crate::prices::key_of;
use serde_json::{Map, Value};

pub const LIMIT_ROWS: usize = 2000;
pub const LIMIT_SOURCES: usize = 5;
pub const LIMIT_TEXT: usize = 200;
const READ_MAX: usize = 20000;

fn clean(inp: &str, max: usize) -> String {
    crate::prices::clean(inp, max)
}

/// `String(v ?? '')`: a missing or null value is empty, not "undefined".
fn s_or_empty(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => jv::to_string(Some(x)),
    }
}

/// `msg(key, fills)`: the English words when the catalog has none (the 0.14 overlay carries them).
fn msg(key: &str, n_opt: Option<f64>) -> String {
    if let Some(x) = n_opt {
        if crate::i18n::has(key) {
            return crate::i18n::tf(key, &[("n", crate::i18n::F::N(x))]);
        }
    } else if crate::i18n::has(key) {
        return crate::i18n::t(key);
    }
    // the English source of the keys (supply.js MESSAGES), with {name} filled
    let text = match key {
        "supply.err.empty" => "The file is empty.",
        "supply.err.noheader" => "The file has no header row.",
        "supply.err.noname" => "No Item, Name, Description or SKU column was found in the header row.",
        "supply.err.nostock" => "No stock or lead-time column was found in the header row.",
        "supply.err.norows" => "No row had an item and a stock or lead time.",
        "supply.warn.limit" => "Only the first 20,000 rows were read.",
        "supply.file.default" => "Supplier file",
        "supply.warn.skipped" => {
            let one = n_opt == Some(1.0);
            if one {
                "{n} row had no name or no stock and lead time and was left out."
            } else {
                "{n} rows had no name or no stock and lead time and were left out."
            }
        }
        _ => key,
    };
    match n_opt {
        Some(x) => text.replace("{n}", &jv::num_str(x)),
        None => text.to_string(),
    }
}

/// `"1,200"` → 1200 · `"Out of stock"` / `"OOS"` → 0 · `"In stock"` → inStock · `""` → unknown.
pub fn parse_stock(text: &str) -> (Option<f64>, Option<bool>) {
    let s0 = clean(text, 60).to_lowercase();
    if s0.is_empty() {
        return (None, None);
    }
    if matches!(s0.as_str(), "out of stock" | "oos" | "none" | "sold out" | "nil") {
        return (Some(0.0), Some(false));
    }
    if matches!(s0.as_str(), "in stock" | "yes" | "available" | "y") {
        return (None, Some(true));
    }
    let b = s0.as_bytes();
    let mut i = 0usize;
    if let Some(c) = s0.chars().next()
        && matches!(c, '<' | '>' | '~' | '≥' | '≤')
    {
        i += c.len_utf8();
    }
    while b.get(i) == Some(&b' ') {
        i += 1;
    }
    let start = i;
    let mut num = String::new();
    while let Some(&c) = b.get(i) {
        if c.is_ascii_digit() {
            num.push(c as char);
            i += 1;
        } else if c == b',' && !num.is_empty() {
            i += 1;
        } else {
            break;
        }
    }
    if num.is_empty() || i == start && num.is_empty() {
        return (None, None);
    }
    if b.get(i) == Some(&b'.') {
        let mut j = i + 1;
        let mut digits = String::new();
        while let Some(&c) = b.get(j) {
            if c.is_ascii_digit() {
                digits.push(c as char);
                j += 1;
            } else {
                break;
            }
        }
        if digits.is_empty() {
            return (None, None);
        }
        num.push('.');
        num.push_str(&digits);
        i = j;
    }
    while b.get(i) == Some(&b' ') {
        i += 1;
    }
    if b.get(i) == Some(&b'+') {
        i += 1;
    }
    while b.get(i) == Some(&b' ') {
        i += 1;
    }
    let rest = s0.get(i..).unwrap_or("");
    if !rest.chars().all(|c| c.is_ascii_lowercase() || matches!(c, '.' | '/' | '²' | '³')) {
        return (None, None);
    }
    match num.parse::<f64>() {
        Ok(x) if x.is_finite() && x >= 0.0 && x <= 1e12 => (Some(x), Some(x > 0.0)),
        _ => (None, None),
    }
}

/// `"5 days"` · `"2 wks"` · `"2-3 weeks"` (the longer) · `"3 months"` · `"same day"` / `"stock"` → 0 ·
/// `"backorder"` → None + backorder. `bare` = the unit of a plain number.
pub fn parse_lead(text: &str, bare: &str) -> (Option<f64>, bool) {
    let s0 = clean(text, 60).to_lowercase();
    if s0.is_empty() {
        return (None, false);
    }
    let back_words = ["back order", "backorder", "tbd", "call", "unknown", "n/a", "discontinued"];
    // `/back\s*order|tbd|call|unknown|n\/a|discontinued/`
    let mut back = false;
    let compact: String = s0.chars().filter(|c| !c.is_whitespace()).collect();
    if back_words.iter().any(|w| s0.contains(w)) || compact.contains("backorder") {
        back = true;
    }
    if back {
        return (None, true);
    }
    if matches!(s0.as_str(), "same day" | "immediate" | "immediately" | "stock" | "in stock" | "now" | "next day") {
        return (Some(if s0.contains("next") { 1.0 } else { 0.0 }), false);
    }
    // `(\d+(?:\.\d+)?)(?:\s*[-–to]+\s*(\d+(?:\.\d+)?))?\s*(day|d\b|business day|week|wk|w\b|month|mo\b)?`
    let chars: Vec<char> = s0.chars().collect();
    let mut i = 0usize;
    let mut first: Option<f64> = None;
    while i < chars.len() {
        if chars.get(i).is_some_and(|c| c.is_ascii_digit()) {
            let (num, end) = num_at(&chars, i);
            first = Some(num);
            i = end;
            break;
        }
        i += 1;
    }
    let Some(n1) = first else { return (None, false) };
    // the optional range: \s*[-–to]+\s*number
    let mut n = n1;
    let mut j = i;
    let mut p = j;
    while chars.get(p) == Some(&' ') {
        p += 1;
    }
    let mut r = p;
    let mut saw = false;
    while let Some(c) = chars.get(r) {
        if matches!(c, '-' | '–' | 't' | 'o') {
            saw = true;
            r += 1;
        } else {
            break;
        }
    }
    if saw {
        while chars.get(r) == Some(&' ') {
            r += 1;
        }
        if chars.get(r).is_some_and(|c| c.is_ascii_digit()) {
            let (n2, end2) = num_at(&chars, r);
            n = n1.max(n2);
            j = end2;
        }
    }
    let mut q = j;
    while chars.get(q) == Some(&' ') {
        q += 1;
    }
    let rest: String = chars.get(q..).map(|x| x.iter().collect()).unwrap_or_default();
    let unit = if rest.starts_with("business day") {
        "business day"
    } else if rest.starts_with("day") {
        "day"
    } else if rest.starts_with('d') && word_boundary(&rest, 1) {
        "d"
    } else if rest.starts_with("week") {
        "week"
    } else if rest.starts_with("wk") {
        "wk"
    } else if rest.starts_with('w') && word_boundary(&rest, 1) {
        "w"
    } else if rest.starts_with("month") {
        "month"
    } else if rest.starts_with("mo") && word_boundary(&rest, 2) {
        "mo"
    } else {
        bare
    };
    let u = unit.strip_suffix('s').unwrap_or(unit);
    let days = if u.starts_with("week") || u.starts_with("wk") || u.starts_with('w') {
        n * 7.0
    } else if u.starts_with("month") || u.starts_with("mo") {
        n * 30.0
    } else if u.starts_with("business") {
        (n * 7.0 / 5.0).ceil()
    } else {
        n
    };
    if days >= 0.0 && days <= 3650.0 { (Some(cc_m3d::js::round(days * 10.0) / 10.0), false) } else { (None, false) }
}

fn num_at(chars: &[char], start: usize) -> (f64, usize) {
    let mut i = start;
    let mut num = String::new();
    while chars.get(i).is_some_and(|c| c.is_ascii_digit()) {
        if let Some(c) = chars.get(i) {
            num.push(*c);
        }
        i += 1;
    }
    if chars.get(i) == Some(&'.') && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()) {
        num.push('.');
        i += 1;
        while chars.get(i).is_some_and(|c| c.is_ascii_digit()) {
            if let Some(c) = chars.get(i) {
                num.push(*c);
            }
            i += 1;
        }
    }
    (num.parse::<f64>().unwrap_or(f64::NAN), i)
}

fn word_boundary(s: &str, at: usize) -> bool {
    match s.chars().nth(at) {
        None => true,
        Some(c) => !(c.is_ascii_alphanumeric() || c == '_'),
    }
}

/// `(\d[\d,]*(?:\.\d+)?)` anywhere → the number, × 10000 rounded (the model's rate units).
fn money(text: &str) -> Option<f64> {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars.get(i).is_some_and(|c| c.is_ascii_digit()) {
            let (num, _) = num_at(&chars, i);
            // num_at does not take commas: parse with commas here
            let mut j = i;
            let mut num_s = String::new();
            while let Some(c) = chars.get(j) {
                if c.is_ascii_digit() {
                    num_s.push(*c);
                    j += 1;
                } else if *c == ',' {
                    j += 1;
                } else {
                    break;
                }
            }
            if chars.get(j) == Some(&'.') && chars.get(j + 1).is_some_and(|c| c.is_ascii_digit()) {
                num_s.push('.');
                j += 1;
                while chars.get(j).is_some_and(|c| c.is_ascii_digit()) {
                    if let Some(c) = chars.get(j) {
                        num_s.push(*c);
                    }
                    j += 1;
                }
            }
            let _ = num;
            let x = num_s.parse::<f64>().ok()?;
            return if x.is_finite() && x >= 0.0 && x < 1e9 { Some(cc_m3d::js::round(x * 10000.0)) } else { None };
        }
        i += 1;
    }
    None
}

fn is_sku(h: &str) -> bool {
    let h = h.trim();
    if h == "sku" || h == "code" || h == "part" {
        return true;
    }
    for pre in ["part", "item", "product", "catalog"] {
        if let Some(r) = h.strip_prefix(pre) {
            let r = r.trim_start();
            let ok = match (pre, r) {
                (_, "") => pre == "part",
                ("item", "code") | ("product", "code") => true,
                (_, "#") => true,
                (_, "no") | (_, "no.") | (_, "number") => true,
                _ => false,
            };
            if ok {
                return true;
            }
        }
    }
    false
}
fn is_name(h: &str) -> bool {
    matches!(h, "item" | "name" | "description" | "product" | "material" | "item name" | "product name")
}
fn is_lead(h: &str) -> bool {
    let c: String = h.chars().filter(|c| *c != ' ').collect();
    c.contains("lead")
        || c.contains("deliverytime")
        || c.contains("deliverydays")
        || c.contains("shipin")
        || c.contains("shipwithin")
        || c.contains("shipsin")
        || c.contains("shipswithin")
}
fn is_stock(h: &str) -> bool {
    let c: String = h.chars().filter(|c| *c != ' ').collect();
    ["instock", "onhand", "available", "inventory", "stock", "qty", "quantity"].iter().any(|w| c.contains(w))
}
fn is_unit(h: &str) -> bool {
    matches!(h, "unit" | "uom" | "u/m" | "unit of measure" | "per")
}
fn is_price(h: &str) -> bool {
    h.contains("price") || h.contains("cost")
}
fn is_supplier(h: &str) -> bool {
    ["supplier", "vendor", "source", "branch", "yard", "warehouse"].iter().any(|w| h.contains(w))
}
fn is_eta(h: &str) -> bool {
    let c: String = h.chars().filter(|c| *c != ' ').collect();
    h.contains("eta") || c.contains("restock") || c.contains("backinstock") || h.contains("due") || h.contains("expected")
}

/// `readSupplyCsv(text)` → the result of `read_supply_rows` on the parsed CSV.
pub fn read_supply_csv(text: &str) -> Value {
    let rows = crate::library::parse_csv(text);
    read_supply_rows(&rows)
}

/// The same reading over rows of cells already split (a CSV's, or an Excel sheet's).
pub fn read_supply_rows(all0: &[Vec<String>]) -> Value {
    let all: Vec<Vec<String>> = all0.iter().map(|r| r.iter().map(|c| c.clone()).collect()).collect();
    if all.is_empty() {
        return err("supply.err.empty");
    }
    let hi = all.iter().position(|r| r.iter().filter(|c| !c.trim().is_empty()).count() >= 2);
    let Some(hi) = hi else { return err("supply.err.noheader") };
    let head: Vec<String> = all.get(hi).map(|r| r.iter().map(|h| clean(h, 80).to_lowercase()).collect()).unwrap_or_default();
    // the column map: one key per header cell, first field that matches wins
    let fields: [(&str, fn(&str) -> bool); 8] = [
        ("sku", is_sku),
        ("name", is_name),
        ("lead", is_lead),
        ("stock", is_stock),
        ("unit", is_unit),
        ("price", is_price),
        ("supplier", is_supplier),
        ("eta", is_eta),
    ];
    let mut col: Map<String, Value> = Map::new();
    for (i, h) in head.iter().enumerate() {
        for (k, f) in fields {
            if !col.contains_key(k) && f(h) {
                col.insert(k.to_string(), n(i as f64));
                break;
            }
        }
    }
    let col_i = |k: &str| col.get(k).and_then(Value::as_f64);
    if col_i("name").is_none() && col_i("sku").is_none() {
        return err("supply.err.noname");
    }
    if col_i("stock").is_none() && col_i("lead").is_none() {
        return err("supply.err.nostock");
    }
    let lead_head = col_i("lead").and_then(|i| head.get(i as usize)).cloned().unwrap_or_default();
    let lead_bare = if lead_head.contains("week") || lead_head.contains("wk") {
        "week"
    } else if lead_head.contains("month") {
        "month"
    } else {
        "day"
    };
    let mut rows: Vec<Value> = Vec::new();
    let mut warnings: Vec<Value> = Vec::new();
    let mut skipped = 0usize;
    for r in all.iter().skip(hi + 1) {
        if !r.iter().any(|c| !c.is_empty()) {
            continue;
        }
        let g = |k: &str| -> String { col_i(k).and_then(|i| r.get(i as usize)).cloned().unwrap_or_default() };
        let name = clean(&g("name"), LIMIT_TEXT);
        let sku = clean(&g("sku"), 60);
        if name.is_empty() && sku.is_empty() {
            skipped += 1;
            continue;
        }
        let (stock, in_stock) = parse_stock(&g("stock"));
        let (lead, backorder) = parse_lead(&g("lead"), lead_bare);
        if stock.is_none() && in_stock.is_none() && lead.is_none() && !backorder {
            skipped += 1;
            continue;
        }
        if rows.len() >= READ_MAX {
            warnings.push(Value::String(msg("supply.warn.limit", None)));
            break;
        }
        let mut m = Map::new();
        m.insert("name".into(), s(if name.is_empty() { sku.clone() } else { name }));
        m.insert("sku".into(), s(sku));
        m.insert("unit".into(), s(clean(&g("unit"), 12)));
        m.insert("stock".into(), stock.map_or(Value::Null, n));
        m.insert("inStock".into(), in_stock.map_or(Value::Null, Value::Bool));
        m.insert("lead".into(), lead.map_or(Value::Null, n));
        m.insert("backorder".into(), Value::Bool(backorder));
        m.insert("price".into(), if col_i("price").is_none() { Value::Null } else { money(&g("price")).map_or(Value::Null, n) });
        m.insert("supplier".into(), s(clean(&g("supplier"), 80)));
        m.insert("eta".into(), s(clean(&g("eta"), 40)));
        rows.push(Value::Object(m));
    }
    if skipped > 0 {
        let text = if crate::i18n::has("supply.warn.skipped") {
            crate::i18n::tf("supply.warn.skipped", &[("n", crate::i18n::F::N(skipped as f64))])
        } else {
            msg("supply.warn.skipped", Some(skipped as f64))
        };
        warnings.push(Value::String(text));
    }
    if rows.is_empty() {
        return err("supply.err.norows");
    }
    let mut out = Map::new();
    out.insert("ok".into(), Value::Bool(true));
    out.insert("rows".into(), Value::Array(rows));
    out.insert("warnings".into(), Value::Array(warnings));
    Value::Object(out)
}

fn err(key: &str) -> Value {
    let mut m = Map::new();
    m.insert("ok".into(), Value::Bool(false));
    m.insert("error".into(), s(msg(key, None)));
    Value::Object(m)
}

/// The part kept in the project file.
pub fn empty_supply() -> Value {
    let mut m = Map::new();
    m.insert("v".into(), n(1.0));
    m.insert("leadDays".into(), n(14.0));
    m.insert("sources".into(), Value::Array(Vec::new()));
    m.insert("ignore".into(), Value::Array(Vec::new()));
    Value::Object(m)
}

fn clean_row(r: &Value) -> Value {
    let get = |k: &str| clean(&s_or_empty(r.get(k)), LIMIT_TEXT);
    let stock = jv::finite(r.get("stock")).filter(|x| *x >= 0.0 && *x <= 1e12);
    let lead = jv::finite(r.get("lead")).filter(|x| *x >= 0.0 && *x <= 3650.0);
    let in_stock = r.get("inStock").and_then(Value::as_bool);
    let price = jv::int(r.get("price")).filter(|x| *x >= 0.0 && *x < 1e13);
    let mut m = Map::new();
    m.insert("name".into(), s(get("name")));
    m.insert("sku".into(), s(clean(&s_or_empty(r.get("sku")), 60)));
    m.insert("unit".into(), s(clean(&s_or_empty(r.get("unit")), 12)));
    m.insert("stock".into(), stock.map_or(Value::Null, n));
    m.insert("inStock".into(), in_stock.map_or(Value::Null, Value::Bool));
    m.insert("lead".into(), lead.map_or(Value::Null, n));
    m.insert("backorder".into(), Value::Bool(r.get("backorder") == Some(&Value::Bool(true))));
    m.insert("price".into(), price.map_or(Value::Null, n));
    m.insert("supplier".into(), s(clean(&s_or_empty(r.get("supplier")), 80)));
    m.insert("eta".into(), s(clean(&s_or_empty(r.get("eta")), 40)));
    Value::Object(m)
}

/// `readSupply(json)` — None when it is not a supply record with anything in it.
pub fn read_supply(json: &Value) -> Option<Value> {
    let j = json.as_object()?;
    if j.get("v").and_then(Value::as_f64) != Some(1.0) {
        return None;
    }
    let mut out = empty_supply();
    if let Some(ld) = jv::finite(j.get("leadDays")).filter(|x| *x >= 0.0 && *x <= 3650.0) {
        if let Some(o) = out.as_object_mut() {
            o.insert("leadDays".into(), n(ld));
        }
    }
    let mut sources: Vec<Value> = Vec::new();
    let mut count = 0usize;
    if let Some(Value::Array(list)) = j.get("sources") {
        for src in list.iter().take(LIMIT_SOURCES) {
            let Some(so) = src.as_object() else { continue };
            let mut rows: Vec<Value> = Vec::new();
            if let Some(Value::Array(rs)) = so.get("rows") {
                let room = LIMIT_ROWS.saturating_sub(count);
                for r in rs.iter().filter(|r| r.as_object().is_some()).take(room) {
                    let cr = clean_row(r);
                    let name = cr.get("name").and_then(Value::as_str).unwrap_or("");
                    if name.is_empty() {
                        continue;
                    }
                    rows.push(cr);
                }
            }
            count = count.saturating_add(rows.len());
            if rows.is_empty() {
                continue;
            }
            let name = clean(&s_or_empty(so.get("name")), 120);
            let mut sm = Map::new();
            sm.insert("name".into(), s(if name.is_empty() { msg("supply.file.default", None) } else { name }));
            sm.insert("at".into(), s(so.get("at").and_then(Value::as_str).map_or(String::new(), |a| cc_m3d::js::slice16(a, 24))));
            sm.insert("rows".into(), Value::Array(rows));
            sources.push(Value::Object(sm));
        }
    }
    let mut ignore: Vec<Value> = Vec::new();
    if let Some(Value::Array(list)) = j.get("ignore") {
        for x in list {
            if let Some(t) = x.as_str()
                && t.len() <= 80
            {
                ignore.push(s(t));
            }
            if ignore.len() >= 500 {
                break;
            }
        }
    }
    if let Some(o) = out.as_object_mut() {
        o.insert("sources".into(), Value::Array(sources));
        o.insert("ignore".into(), Value::Array(ignore));
    }
    if out.get("sources").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
        || out.get("ignore").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
    {
        Some(out)
    } else {
        None
    }
}

/// `writeSupply(s)` = a deep copy.
pub fn write_supply(supply: &Value) -> Value {
    supply.clone()
}

/// What `addSource` did.
#[derive(Debug, Clone)]
pub struct AddResult {
    pub supply: Value,
    pub kept: usize,
    pub dropped: usize,
    pub matched: usize,
}

fn words(k: &str) -> Vec<&str> {
    k.split(' ').filter(|w| !w.is_empty()).collect()
}

fn need_score(r: &Value, need_keys: &[String], need_words: &[Vec<String>]) -> i64 {
    let rk = key_of(&jv::to_string(r.get("name")));
    let sku = jv::str(r.get("sku")).unwrap_or("").to_string();
    let sku_key = key_of(&sku);
    if need_keys.iter().any(|k| *k == rk) || need_words.iter().any(|w| !sku_key.is_empty() && w.iter().any(|x| *x == sku_key)) {
        return 2;
    }
    let rw: Vec<&str> = words(&rk);
    if need_words.iter().filter(|w| !w.is_empty()).any(|w| {
        let ws: Vec<&str> = w.iter().map(String::as_str).collect();
        ws.iter().all(|x| rw.contains(x)) || rw.iter().all(|x| ws.contains(x))
    }) {
        return 1;
    }
    0
}

/// `needsOf(est)`: what the estimate needs, in each row's unit, with waste.
pub fn needs_of(est: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    if let Some(Value::Array(rows)) = est.get("rows") {
        for r in rows {
            let error = r.get("error").is_some_and(|e| jv::truthy(Some(e)));
            let qty_w = jv::num(r.get("qtyW")).unwrap_or(f64::NAN);
            if error || !(qty_w > 0.0) || jv::str(r.get("type")) == Some("fixed") {
                continue;
            }
            let item_id = jv::to_string(r.get("itemId"));
            let id = if let Some(c) = jv::str(r.get("compId")).filter(|x| !x.is_empty()) {
                format!("{item_id}:{c}")
            } else if let Some(c) = jv::str(r.get("cond")).filter(|x| !x.is_empty()) {
                format!("{item_id}#{c}")
            } else {
                item_id.clone()
            };
            let mut m = Map::new();
            m.insert("id".into(), s(id));
            m.insert("itemId".into(), s(item_id));
            m.insert("name".into(), s(jv::to_string(r.get("name"))));
            m.insert("unit".into(), s(jv::str(r.get("unit")).unwrap_or("")));
            m.insert("need".into(), n(qty_w));
            out.push(Value::Object(m));
        }
    }
    out
}

/// A file's rows join the project's list (the same name from the same file replaces); the rows that match something
/// in the needs come first when there are too many. `est` = the estimate (or `None`).
pub fn add_source(supply: Option<&Value>, src: &Value, est: Option<&Value>) -> AddResult {
    let mut out = supply.and_then(read_supply).unwrap_or_else(empty_supply);
    let needs = est.map(needs_of).unwrap_or_default();
    let need_keys: Vec<String> = needs.iter().map(|n| key_of(&jv::to_string(n.get("name")))).collect();
    let need_words: Vec<Vec<String>> = need_keys.iter().map(|k| words(k).iter().map(|x| x.to_string()).collect()).collect();
    let rows_in = src.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut scored: Vec<(usize, i64, Value)> =
        rows_in.iter().enumerate().map(|(i, r)| (i, need_score(r, &need_keys, &need_words), r.clone())).collect();
    scored.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let matched = scored.iter().filter(|(_, sc, _)| *sc > 0).count();
    let kept_rows: Vec<Value> = scored.iter().take(LIMIT_ROWS).map(|(_, _, r)| clean_row(r)).collect();
    let dropped = rows_in.len().saturating_sub(kept_rows.len());
    let kept_n = kept_rows.len();
    let name = clean(&s_or_empty(src.get("name")), 120);
    if let Some(o) = out.as_object_mut() {
        if let Some(Value::Array(sources)) = o.get_mut("sources") {
            sources.retain(|s| jv::str(s.get("name")) != Some(name.as_str()));
            let mut sm = Map::new();
            sm.insert("name".into(), s(name.clone()));
            sm.insert("at".into(), s(jv::str(src.get("at")).unwrap_or("")));
            sm.insert("rows".into(), Value::Array(kept_rows));
            sources.push(Value::Object(sm));
            while sources.len() > LIMIT_SOURCES {
                sources.remove(0);
            }
            let mut count = 0usize;
            for src2 in sources.iter_mut() {
                if let Some(rs) = src2.get_mut("rows").and_then(Value::as_array_mut) {
                    let room = LIMIT_ROWS.saturating_sub(count);
                    rs.truncate(room);
                    count = count.saturating_add(rs.len());
                }
            }
        }
    }
    AddResult { supply: out, kept: kept_n, dropped, matched }
}
