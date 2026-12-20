//! ids/values.js (cc-ids): IDS facet parameters (simpleValue or xs:restriction) and how an IFC value is compared with
//! one — numeric tolerance 1e-6, exact bounds, patterns on text only, length in code points, boolean/logical forms,
//! notation paramText and valueText.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::needless_range_loop)]

use crate::ids_xsd_regex;
use serde_json::{Value, json};

pub const EPS: f64 = 1e-6;

fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                let f = n.as_f64().unwrap_or(0.0);
                if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { format!("{f}") }
            }
        }
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        Value::Array(a) => a.iter().map(|x| if x.is_null() { String::new() } else { js_str(x) }).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".to_string(),
    }
}
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}
fn js_num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() { 0.0 } else { t.parse::<f64>().unwrap_or(f64::NAN) }
        }
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::Null => 0.0,
        _ => f64::NAN,
    }
}
fn round9(v: f64) -> f64 {
    let x = v * 1e9;
    let r = if x >= 0.0 { (x + 0.5).floor() } else { (x - 0.5).ceil() };
    r / 1e9
}

/// `parseDouble(s)`: xs:double lexical form, or None.
pub fn parse_double(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if t == "NaN" {
        return Some(f64::NAN);
    }
    if t == "INF" || t == "+INF" {
        return Some(f64::INFINITY);
    }
    if t == "-INF" {
        return Some(f64::NEG_INFINITY);
    }
    // /^([-+]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][-+]?[0-9]+)?)$/
    let b = t.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let d0 = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i - d0;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
    }
    let digits_total = i - d0;
    if digits_total == 0 || (int_digits == 0 && !(b.get(d0) == Some(&b'.'))) {
        return None;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let e0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == e0 {
            return None;
        }
    }
    if i != b.len() {
        return None;
    }
    // allow "42." style
    let normalized = if t.ends_with('.') { format!("{t}0") } else { t.to_string() };
    let x = normalized.parse::<f64>().ok()?;
    if x.is_nan() { None } else { Some(x) }
}
/// `parseInteger(s)`: xs:integer lexical form, or None.
pub fn parse_integer(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    let b = t.as_bytes();
    let mut i = 0;
    if b[i] == b'+' || b[i] == b'-' {
        i += 1;
    }
    if i >= b.len() || !b[i..].iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    t.parse::<f64>().ok()
}
/// `nearlyEqual(x, v)` with the IDS tolerance (and last-bit slack).
pub fn nearly_equal(x: f64, v: f64) -> bool {
    if !v.is_finite() || !x.is_finite() {
        return x == v;
    }
    let d = v.abs() * EPS + EPS;
    let lo = v - d;
    let hi = v + d;
    let slack = lo.abs().max(hi.abs()) * 4.0 * f64::EPSILON;
    x >= lo - slack && x <= hi + slack
}
fn value_kind<'a>(val: &'a Value) -> &'a str {
    val.get("kind").and_then(Value::as_str).unwrap_or("")
}
fn is_text(val: &Value) -> bool {
    matches!(value_kind(val), "string" | "enum")
}
fn is_num(val: &Value) -> bool {
    matches!(value_kind(val), "real" | "integer")
}
fn val_number(val: &Value) -> f64 {
    val.get("v").and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn equals_text(text: &str, val: &Value) -> bool {
    if !val.is_object() {
        return false;
    }
    match value_kind(val) {
        "string" | "enum" => val.get("v").and_then(Value::as_str) == Some(text),
        "real" => match parse_double(text) {
            Some(x) => nearly_equal(val_number(val), x),
            None => false,
        },
        "integer" => match parse_integer(text) {
            Some(x) => val_number(val) == x,
            None => false,
        },
        "boolean" => {
            if text == "true" || text == "1" {
                val.get("v").and_then(Value::as_bool) == Some(true)
            } else if text == "false" || text == "0" {
                val.get("v").and_then(Value::as_bool) == Some(false)
            } else {
                false
            }
        }
        "logical" => {
            let v = val.get("v");
            if v.and_then(Value::as_str) == Some("unknown") {
                return false;
            }
            if text == "true" || text == "1" {
                v.and_then(Value::as_bool) == Some(true)
            } else if text == "false" || text == "0" {
                v.and_then(Value::as_bool) == Some(false)
            } else {
                false
            }
        }
        _ => false,
    }
}
/// `restrictionHasBounds(p)`.
pub fn restriction_has_bounds(p: Option<&Value>) -> bool {
    let Some(p) = p.filter(|v| truthy(Some(v))) else { return false };
    if p.get("simple").is_some() {
        return false;
    }
    ["minInclusive", "maxInclusive", "minExclusive", "maxExclusive"].iter().any(|k| p.get(*k).is_some())
}
fn has_length(p: &Value) -> bool {
    ["length", "minLength", "maxLength"].iter().any(|k| p.get(*k).is_some())
}
/// `matchValue(param, val)`: does the IFC value meet the IDS parameter? A missing parameter is met by anything.
pub fn match_value(p: Option<&Value>, val: &Value) -> bool {
    let Some(p) = p.filter(|v| truthy(Some(v))) else { return true };
    if let Some(simple) = p.get("simple") {
        return equals_text(&js_str(simple), val);
    }
    if truthy(p.get("error")) {
        return false;
    }
    if let Some(enumv) = p.get("enumeration").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        if !enumv.iter().any(|e| equals_text(&js_str(e), val)) {
            return false;
        }
    }
    if let Some(pats) = p.get("patterns").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        if !is_text(val) {
            return false;
        }
        let text = js_str(val.get("v").unwrap_or(&Value::Null));
        let hit = pats.iter().any(|x| {
            if truthy(x.get("error")) {
                return false;
            }
            let src = x.get("source").and_then(Value::as_str).unwrap_or("");
            match ids_xsd_regex::compile(src) {
                Ok(rx) => rx.test(&text),
                Err(_) => false,
            }
        });
        if !hit {
            return false;
        }
    }
    if restriction_has_bounds(Some(p)) {
        if !is_num(val) {
            return false;
        }
        let x = val_number(val);
        let b = |k: &str| p.get(k).map(|v| parse_double(&js_str(v)).unwrap_or(f64::NAN)).unwrap_or(f64::NAN);
        if p.get("minInclusive").is_some() && !(x >= b("minInclusive")) {
            return false;
        }
        if p.get("maxInclusive").is_some() && !(x <= b("maxInclusive")) {
            return false;
        }
        if p.get("minExclusive").is_some() && !(x > b("minExclusive")) {
            return false;
        }
        if p.get("maxExclusive").is_some() && !(x < b("maxExclusive")) {
            return false;
        }
    }
    if has_length(p) {
        if !is_text(val) {
            return false;
        }
        let s = js_str(val.get("v").unwrap_or(&Value::Null));
        let n = s.chars().count() as f64;
        if let Some(lv) = p.get("length") {
            if !lv.as_f64().is_some_and(|len| len == n) {
                return false;
            }
        }
        if let Some(lv) = p.get("minLength") {
            if n < js_num(lv) {
                return false;
            }
        }
        if let Some(hv) = p.get("maxLength") {
            if n > js_num(hv) {
                return false;
            }
        }
    }
    true
}
/// `matchName(param, text)`.
pub fn match_name(p: Option<&Value>, text: Option<&str>) -> bool {
    if !p.is_some_and(|v| truthy(Some(v))) {
        return true;
    }
    match text {
        Some(t) => match_value(p, &json!({ "kind": "string", "v": t })),
        None => false,
    }
}
fn cell(p: &Value, k: &str) -> String {
    p.get(k).map(js_str).unwrap_or_default()
}
/// `paramText(param)`: the parameter in notation.
pub fn param_text(p: Option<&Value>) -> String {
    let Some(p) = p.filter(|v| truthy(Some(v))) else { return String::new() };
    if let Some(s) = p.get("simple") {
        return js_str(s);
    }
    let mut parts: Vec<String> = Vec::new();
    if let Some(en) = p.get("enumeration").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        parts.push(en.iter().map(js_str).collect::<Vec<_>>().join(" | "));
    }
    if let Some(pats) = p.get("patterns").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        parts.push(
            pats.iter().map(|x| format!("/{}/", x.get("source").and_then(Value::as_str).unwrap_or(""))).collect::<Vec<_>>().join(" | "),
        );
    }
    let mut bounds: Vec<String> = Vec::new();
    if p.get("minExclusive").is_some() {
        bounds.push(format!("> {}", cell(p, "minExclusive")));
    }
    if p.get("minInclusive").is_some() {
        bounds.push(format!("≥ {}", cell(p, "minInclusive")));
    }
    if p.get("maxExclusive").is_some() {
        bounds.push(format!("< {}", cell(p, "maxExclusive")));
    }
    if p.get("maxInclusive").is_some() {
        bounds.push(format!("≤ {}", cell(p, "maxInclusive")));
    }
    if !bounds.is_empty() {
        parts.push(bounds.join(", "));
    }
    if p.get("length").is_some() {
        parts.push(format!("|x| = {}", cell(p, "length")));
    }
    if p.get("minLength").is_some() || p.get("maxLength").is_some() {
        let mut lp: Vec<String> = Vec::new();
        if p.get("minLength").is_some() {
            lp.push(format!("{} ≤", cell(p, "minLength")));
        }
        lp.push("|x|".to_string());
        if p.get("maxLength").is_some() {
            lp.push(format!("≤ {}", cell(p, "maxLength")));
        }
        parts.push(lp.join(" "));
    }
    parts.join("; ")
}
/// `valueText(val)`: the value as written.
pub fn value_text(val: &Value) -> String {
    if !val.is_object() {
        return String::new();
    }
    match value_kind(val) {
        "string" | "enum" => js_str(val.get("v").unwrap_or(&Value::Null)),
        "real" | "integer" => {
            let v = val_number(val);
            let r = round9(v);
            if r.fract() == 0.0 && r.abs() < 1e15 { format!("{}", r as i64) } else { format!("{r}") }
        }
        "boolean" => {
            if val.get("v").and_then(Value::as_bool).unwrap_or(false) {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        "logical" => match val.get("v") {
            Some(Value::String(s)) if s == "unknown" => "unknown".to_string(),
            Some(Value::Bool(true)) => "true".to_string(),
            _ => "false".to_string(),
        },
        "list" => {
            let items = val.get("v").and_then(Value::as_array).cloned().unwrap_or_default();
            format!("({})", items.iter().map(value_text).collect::<Vec<_>>().join(", "))
        }
        "ref" => format!("#{}", js_str(val.get("v").unwrap_or(&Value::Null))),
        _ => match val.get("v") {
            None | Some(Value::Null) => String::new(),
            Some(x) => js_str(x),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ids_values_oracle() {
        // oracle: node on app/ids/values.js
        assert_eq!(EPS, 1e-6);
        assert_eq!(parse_double("42"), Some(42.0));
        assert_eq!(parse_double("42."), Some(42.0));
        assert_eq!(parse_double("1.2345e3"), Some(1234.5));
        assert_eq!(parse_double("42,3"), None);
        assert!(parse_double("NaN").is_some_and(f64::is_nan));
        assert_eq!(parse_double("INF"), Some(f64::INFINITY));
        assert_eq!(parse_double("-INF"), Some(f64::NEG_INFINITY));
        assert_eq!(parse_double(" 3 "), Some(3.0));
        assert_eq!(parse_integer("42"), Some(42.0));
        assert_eq!(parse_integer("42.0"), None);
        assert_eq!(parse_integer("+7"), Some(7.0));
        assert_eq!(parse_integer("x"), None);
        assert!(nearly_equal(1.000001, 1.0));
        assert!(nearly_equal(0.999998, 1.0));
        assert!(!nearly_equal(0.999997, 1.0));
        assert!(!nearly_equal(f64::NAN, f64::NAN));
        let simple = json!({ "simple": "2HR" });
        assert!(match_value(Some(&simple), &json!({ "kind": "string", "v": "2HR" })));
        assert!(!match_value(Some(&simple), &json!({ "kind": "string", "v": "2hr" })));
        assert!(match_value(Some(&json!({ "simple": "0.25" })), &json!({ "kind": "real", "v": 0.25 })));
        assert!(match_value(Some(&json!({ "simple": "0.2500001" })), &json!({ "kind": "real", "v": 0.25 })));
        assert!(!match_value(Some(&json!({ "simple": "0.250002" })), &json!({ "kind": "real", "v": 0.25 })));
        assert!(match_value(Some(&json!({ "simple": "42" })), &json!({ "kind": "integer", "v": 42 })));
        assert!(!match_value(Some(&json!({ "simple": "42.0" })), &json!({ "kind": "integer", "v": 42 })));
        assert!(match_value(Some(&json!({ "simple": "1" })), &json!({ "kind": "boolean", "v": true })));
        assert!(match_value(Some(&json!({ "simple": "true" })), &json!({ "kind": "logical", "v": true })));
        assert!(!match_value(Some(&json!({ "simple": "true" })), &json!({ "kind": "logical", "v": "unknown" })));
        assert!(!match_value(Some(&simple), &json!({ "kind": "list", "v": [] })));
        assert!(match_value(Some(&json!({ "enumeration": ["A", "B"] })), &json!({ "kind": "string", "v": "B" })));
        assert!(!match_value(Some(&json!({ "enumeration": ["A", "B"] })), &json!({ "kind": "string", "v": "C" })));
        assert!(match_value(Some(&json!({ "patterns": [{ "source": "[A-Z]{2}\\d" }] })), &json!({ "kind": "string", "v": "AB1" })));
        assert!(!match_value(Some(&json!({ "patterns": [{ "source": "x" }] })), &json!({ "kind": "real", "v": 1 })));
        assert!(!match_value(Some(&json!({ "minInclusive": "0", "maxExclusive": "10" })), &json!({ "kind": "real", "v": 10 })));
        assert!(match_value(Some(&json!({ "minInclusive": "0", "maxExclusive": "10" })), &json!({ "kind": "real", "v": 9.999999 })));
        assert!(!match_value(Some(&json!({ "minExclusive": "0" })), &json!({ "kind": "integer", "v": 0 })));
        assert!(match_value(Some(&json!({ "minLength": "2", "maxLength": "3" })), &json!({ "kind": "string", "v": "ab" })));
        assert!(!match_value(Some(&json!({ "length": "2" })), &json!({ "kind": "string", "v": "abc" })));
        assert!(!match_value(Some(&json!({ "error": "bad" })), &json!({ "kind": "string", "v": "x" })));
        assert!(match_value(None, &json!({ "kind": "string", "v": "" })));
        assert!(match_name(Some(&simple), Some("2HR")));
        assert!(!match_name(Some(&simple), None));
        assert!(match_name(None, Some("x")));
        assert_eq!(param_text(Some(&simple)), "2HR");
        assert_eq!(
            param_text(Some(
                &json!({ "enumeration": ["A", "B"], "patterns": [{ "source": "WT[0-9]{2}" }], "minInclusive": "1", "maxExclusive": "5", "length": "2" })
            )),
            "A | B; /WT[0-9]{2}/; ≥ 1, < 5; |x| = 2"
        );
        assert_eq!(param_text(Some(&json!({ "minLength": "2" }))), "2 ≤ |x|");
        assert_eq!(param_text(Some(&json!({ "maxLength": "4" }))), "|x| ≤ 4");
        assert_eq!(param_text(Some(&json!({ "minLength": "2", "maxLength": "4" }))), "2 ≤ |x| ≤ 4");
        assert_eq!(param_text(None), "");
        assert_eq!(value_text(&json!({ "kind": "string", "v": "2HR" })), "2HR");
        assert_eq!(value_text(&json!({ "kind": "real", "v": 0.123456789123 })), "0.123456789");
        assert_eq!(value_text(&json!({ "kind": "integer", "v": 3 })), "3");
        assert_eq!(value_text(&json!({ "kind": "boolean", "v": false })), "false");
        assert_eq!(value_text(&json!({ "kind": "logical", "v": "unknown" })), "unknown");
        assert_eq!(value_text(&json!({ "kind": "logical", "v": true })), "true");
        assert_eq!(value_text(&json!({ "kind": "list", "v": [{ "kind": "string", "v": "a" }, { "kind": "integer", "v": 2 }] })), "(a, 2)");
        assert_eq!(value_text(&json!({ "kind": "ref", "v": 42 })), "#42");
        assert_eq!(value_text(&json!({ "kind": "string", "v": "" })), "");
        assert_eq!(value_text(&Value::Null), "");
        assert!(restriction_has_bounds(Some(&json!({ "minInclusive": "1" }))));
        assert!(!restriction_has_bounds(Some(&json!({ "simple": "1" }))));
        assert!(!restriction_has_bounds(None));
    }
}
