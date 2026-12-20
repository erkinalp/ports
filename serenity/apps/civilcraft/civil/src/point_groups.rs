//! point-groups.js (0.12 CV.8): named point groups — the pure model: `parseRanges` / `rangesText`, `cleanRules` /
//! `cleanGroup` / `cleanGroups` (the untrusted file), `hasRules`, `matcher`, `members` / `memberNames` / `groupCount`,
//! and the design-point source (`isDesign` / `sourceOf` from design-points.js). The project editing functions
//! (`addGroup`, `updateGroup`, `deleteGroup`, `bulkEdit`, the reports, `visibleTable`) follow.

use crate::i18n;
use crate::js::{is_integer, jnum, strip_controls, string_or_empty, to_js_string, truthy};
use serde_json::{Map, Value, json};

/// The most point groups a project keeps.
pub const MAX_GROUPS: usize = 500;

fn text_of(v: Option<&Value>, n: usize) -> String {
    strip_controls(&string_or_empty(v), " ").trim().chars().take(n).collect()
}

/// JS `num(v)`: null / undefined / '' → null (NaN stays null); a number is kept when finite; else the trimmed text
/// without commas as a number when finite.
fn num_of(v: Option<&Value>) -> Value {
    let Some(v) = v else { return Value::Null };
    match v {
        Value::Null => Value::Null,
        Value::String(s) if s.is_empty() => Value::Null,
        Value::Number(n) => match n.as_f64() {
            Some(x) if x.is_finite() => jnum(x),
            _ => Value::Null,
        },
        other => {
            let s = to_js_string(other).trim().replace(',', "");
            let x = crate::js::str_to_number(&s);
            if x.is_finite() { jnum(x) } else { Value::Null }
        }
    }
}

/// `parseRanges(text)`: "1-100, 205" → `[(1, 100), (205, 205)]`; a bad token is the error text; over 5000 ranges is
/// the error "…".
pub fn parse_ranges(text: &str) -> Result<Vec<(f64, f64)>, String> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for tok in text.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|t| !t.is_empty()) {
        let ok_part = |s: &str| !s.is_empty() && s.len() <= 15 && s.bytes().all(|b| b.is_ascii_digit());
        let (a, b) = match tok.split_once('-') {
            Some((a, b)) => (a, Some(b)),
            None => (tok, None),
        };
        if !ok_part(a) || b.is_some_and(|x| !ok_part(x)) {
            return Err(tok.to_string());
        }
        let lo: f64 = a.parse().map_err(|_| tok.to_string())?;
        let hi = match b {
            None => lo,
            Some(x) => x.parse().map_err(|_| tok.to_string())?,
        };
        if hi < lo {
            return Err(tok.to_string());
        }
        out.push((lo, hi));
        if out.len() > 5000 {
            return Err("…".to_string());
        }
    }
    Ok(out)
}

/// `rangesText(r)`: "1-100, 205" (a one-number range as itself).
pub fn ranges_text(r: &[(f64, f64)]) -> String {
    r.iter()
        .map(|(a, b)| {
            let sa = crate::js::num_to_string(*a);
            if a == b {
                sa
            } else {
                format!("{sa}-{}", crate::js::num_to_string(*b))
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// `cleanRules(o)`: the untrusted group rules — code (400 chars), raw (400), numbers (2000, kept only when every token
/// parses), source any / survey / design, zMin / zMax (numbers or null).
pub fn clean_rules(o: Option<&Value>) -> Value {
    let empty = Map::new();
    let r = o.filter(|v| v.is_object()).and_then(Value::as_object).unwrap_or(&empty);
    let numbers = text_of(r.get("numbers"), 2000);
    let numbers_ok = if parse_ranges(&numbers).is_ok() { numbers } else { String::new() };
    let source = match r.get("source").and_then(Value::as_str) {
        Some(s) if s == "survey" || s == "design" => s,
        _ => "any",
    };
    json!({
        "code": text_of(r.get("code"), 400),
        "raw": text_of(r.get("raw"), 400),
        "numbers": numbers_ok,
        "source": source,
        "zMin": num_of(r.get("zMin")),
        "zMax": num_of(r.get("zMax"))
    })
}

fn lines_of(v: Option<&Value>, max: usize) -> Vec<Value> {
    let Some(a) = v.and_then(Value::as_array) else { return Vec::new() };
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<Value> = Vec::new();
    for x in a.iter().take(max * 2) {
        let s0 = string_or_empty(Some(x));
        let s: String = strip_controls(&s0, "").trim().chars().take(40).collect();
        if !s.is_empty() && !seen.contains(&s) {
            seen.push(s.clone());
            out.push(Value::String(s));
            if out.len() >= max {
                break;
            }
        }
    }
    out
}

fn is_group_id(s: &str) -> bool {
    s.strip_prefix("pg").is_some_and(|r| !r.is_empty() && r.len() <= 16 && r.bytes().all(|b| b.is_ascii_digit()))
}

/// `cleanGroup(o)`: the untrusted group — a `pg<digits>` id or null, the trimmed 120-char name or `Point group`, show
/// unless false, the cleaned rules, the include / exclude number names (40 chars, deduped, up to 20000); null for a
/// non-object.
pub fn clean_group(o: Option<&Value>) -> Option<Value> {
    let o = o.filter(|v| crate::js::is_object(Some(v)))?;
    let id_s = crate::js::string_of(o.get("id"));
    let id = if is_group_id(&id_s) { Value::String(id_s) } else { Value::Null };
    let name = {
        let n = text_of(o.get("name"), 120);
        if n.is_empty() { i18n::t("pg.name.default", &[]) } else { n }
    };
    let show = !matches!(o.get("show"), Some(Value::Bool(false)));
    Some(json!({
        "id": id,
        "name": name,
        "show": show,
        "rules": clean_rules(o.get("rules")),
        "include": lines_of(o.get("include"), 20000),
        "exclude": lines_of(o.get("exclude"), 20000)
    }))
}

/// `cleanGroups(list)`: the project's groups — up to MAX_GROUPS, each with an id and no duplicate id; a non-array [].
pub fn clean_groups(list: Option<&Value>) -> Vec<Value> {
    let Some(arr) = list.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    for x in arr.iter().take(MAX_GROUPS) {
        if let Some(g) = clean_group(Some(x))
            && let Some(id) = g.get("id").filter(|v| truthy(Some(v))).cloned()
            && !out.iter().any(|q| q.get("id") == Some(&id))
        {
            out.push(g);
        }
    }
    out
}

fn fin_v(v: Option<&Value>) -> bool {
    v.and_then(Value::as_f64).is_some_and(f64::is_finite)
}

/// `hasRules(g)`: any code, raw, numbers, a source other than any, or a finite zMin / zMax.
pub fn has_rules(g: &Value) -> bool {
    let r = g.get("rules");
    let f = |k: &str| r.and_then(|x| x.get(k));
    truthy(f("code"))
        || truthy(f("raw"))
        || truthy(f("numbers"))
        || (truthy(f("source")) && f("source") != Some(&json!("any")))
        || fin_v(f("zMin"))
        || fin_v(f("zMax"))
}

/// `isDesign(p)` (design-points.js): the point's side record is `{ src: 'design' }`.
pub fn is_design(p: &Value) -> bool {
    p.get("blk").and_then(|b| b.get("src")).and_then(Value::as_str) == Some("design")
}

/// `sourceOf(p)` (design-points.js): `design` or `survey`.
pub fn point_source(p: &Value) -> &'static str {
    if is_design(p) { "design" } else { "survey" }
}

/// `wild(p)`: the pattern with the regex specials escaped, `*` → `.*` and `?` → `.`, anchored, case-blind.
fn wild(p: &str) -> Option<fancy_regex::Regex> {
    let mut e = String::new();
    for c in p.chars() {
        if ".+^${}()|[]\\/#-".contains(c) {
            e.push('\\');
        }
        e.push(c);
    }
    let e = e.replace('*', ".*").replace('?', ".");
    crate::js::js_regex(&format!("^{e}$"), true)
}

fn split_ws_delim(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|t| !t.is_empty()).map(str::to_string).collect()
}

fn code_of(d: &str) -> String {
    let s = d.trim();
    match s.find(char::is_whitespace) {
        Some(i) => s[..i].to_string(),
        None => s.to_string(),
    }
}

fn number_str(p: &Value) -> String {
    match p.get("n") {
        Some(v) => to_js_string(v),
        None => "undefined".to_string(),
    }
}

fn whole_number(s: &str) -> bool {
    !s.is_empty() && s.len() <= 15 && s.bytes().all(|b| b.is_ascii_digit())
}

/// `matcher(g)`: the predicate `(point) → boolean` for a group — exclude wins, then include, then all set rules
/// (description code / raw wildcards, the source, the number ranges, the elevation bounds); a group with no rule set
/// and no include matches nothing.
pub fn matcher(g: &Value) -> impl Fn(&Value) -> bool {
    let empty = Map::new();
    let r = g.get("rules").and_then(Value::as_object).unwrap_or(&empty);
    let strings = |k: &str| -> Vec<String> {
        crate::js::arr(g.get(k)).iter().filter_map(|v| v.as_str().map(str::to_string)).collect()
    };
    let inc = strings("include");
    let exc = strings("exclude");
    let set = has_rules(g);
    let code_s = match r.get("code") {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    let code_rx: Vec<fancy_regex::Regex> = split_ws_delim(&code_s).iter().filter_map(|p| wild(p)).collect();
    let raw_s = match r.get("raw") {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    let raw_rx: Vec<fancy_regex::Regex> = raw_s.split(';').map(str::trim).filter(|x| !x.is_empty()).filter_map(wild).collect();
    let nums_s = match r.get("numbers") {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    let ranges: Vec<(f64, f64)> = if nums_s.is_empty() { Vec::new() } else { parse_ranges(&nums_s).unwrap_or_default() };
    let source_v = r.get("source").filter(|v| truthy(Some(v))).cloned();
    let z_min = r.get("zMin").and_then(Value::as_f64).filter(|z| z.is_finite());
    let z_max = r.get("zMax").and_then(Value::as_f64).filter(|z| z.is_finite());
    let desc_ok = move |d: &str| -> bool {
        let c = code_of(d);
        let code_ok = code_rx.is_empty() || code_rx.iter().any(|rx| crate::js::test(Some(rx), &c));
        if !code_ok {
            return false;
        }
        let raw_t = d.trim();
        raw_rx.is_empty() || raw_rx.iter().any(|rx| crate::js::test(Some(rx), raw_t))
    };
    move |p: &Value| -> bool {
        let n_s = number_str(p);
        if exc.iter().any(|x| x == &n_s) {
            return false;
        }
        if inc.iter().any(|x| x == &n_s) {
            return true;
        }
        if !set {
            return false;
        }
        let d = string_or_empty(p.get("d"));
        if !desc_ok(&d) {
            return false;
        }
        if let Some(sv) = &source_v
            && sv != &json!("any")
            && &Value::String(point_source(p).to_string()) != sv
        {
            return false;
        }
        if !ranges.is_empty() {
            if !whole_number(&n_s) {
                return false;
            }
            let v: f64 = n_s.parse().unwrap_or(f64::NAN);
            if !ranges.iter().any(|(a, b)| v >= *a && v <= *b) {
                return false;
            }
        }
        if z_min.is_some() || z_max.is_some() {
            let Some(z) = p.get("z").and_then(Value::as_f64).filter(|z| z.is_finite()) else { return false };
            if let Some(lo) = z_min
                && z < lo
            {
                return false;
            }
            if let Some(hi) = z_max
                && z > hi
            {
                return false;
            }
        }
        true
    }
}

/// `byNumber(a, b)` (points.js): numeric when both point numbers are numbers, else the numeric locale order.
pub fn by_number(a: &Value, b: &Value) -> f64 {
    let na = match a.get("n") { Some(v) => crate::js::str_to_number(&to_js_string(v)), None => f64::NAN };
    let nb = match b.get("n") { Some(v) => crate::js::str_to_number(&to_js_string(v)), None => f64::NAN };
    if na.is_finite() && nb.is_finite() {
        return na - nb;
    }
    crate::js::locale_compare_num(&number_str(a), &number_str(b))
}

/// `members(table, g)`: the points the group matches, in point-number order.
pub fn members(points: &[Value], g: &Value) -> Vec<Value> {
    let m = matcher(g);
    let mut out: Vec<Value> = points.iter().filter(|p| m(p)).cloned().collect();
    out.sort_by(|a, b| crate::js::ord(by_number(a, b)));
    out
}

/// `memberNames(table, g)`: the matched points' number strings, in the same order.
pub fn member_names(points: &[Value], g: &Value) -> Vec<String> {
    members(points, g).iter().map(number_str).collect()
}

/// `groupCount(table, g)`: how many points the group matches.
pub fn group_count(points: &[Value], g: &Value) -> usize {
    let m = matcher(g);
    points.iter().filter(|p| m(p)).count()
}

#[allow(dead_code)]
fn _keep_is_integer(x: f64) -> bool {
    is_integer(x)
}
