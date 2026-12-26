//! Component attributes (comp-attrs.js at modelcraft-v0.16.0): the stored table of a definition (`def.attrs = {list,
//! rules, units?}`) and the checked values of a placement's copy (`def.dyn.values`). The evaluator that reads the
//! tables and the functions that build copies from them are in `cc_m3d_tools::comp_attrs` (with the tools' length
//! parser); this module holds what the kernel's file form and undo snapshots need:
//!
//! - [`Attrs`], [`Attr`], [`AttrRule`]: an attribute (a length, a number or a choice of words; an optional axis
//!   whose length is the component's size along red, green or blue; optional `min`/`max` formulas and a label) and
//!   a rule for one part placement (`part`: placement id, `prop`: pos/size/copies/spacing/hidden/material, `axis`
//!   where a property needs one, `text`: the formula).
//! - [`clean_attrs`]: `cleanAttrs(raw)` — a checked table from untrusted JSON, or None when it holds nothing.
//! - [`clean_values`]: `cleanValues(raw)` — a placement's own values (name → typed text), or None.
//! - [`attrs_to_value`], [`values_to_value`]: what `defToJSON` writes (`attrs`, `dyn.values`).
//!
//! Spec gap: choices are scanned at most [`MAX_CHOICE_SCAN`] (the JS reads the whole incoming array; a hostile file
//! with a million empty entries before 50 words would be read whole there), and a rule's `part` is read as a safe
//! integer as the JS does (`Number.isSafeInteger`).

use serde_json::{Map, Value};

use crate::js;
use crate::omap::OMap;
use crate::variables::{name_key, name_problem};

/// The three axes, red x / green y / blue z.
pub const AXES: [&str; 3] = ["x", "y", "z"];
/// The kinds an attribute may have.
pub const KINDS: [&str; 3] = ["length", "number", "choice"];
/// The properties a rule may set.
pub const PROPS: [&str; 6] = ["pos", "size", "copies", "spacing", "hidden", "material"];
/// The properties that need an axis.
pub const NEEDS_AXIS: [&str; 4] = ["pos", "size", "copies", "spacing"];
pub const MAX_ATTRS: usize = 100;
pub const MAX_RULES: usize = 500;
pub const MAX_COPIES: usize = 500;
/// The text of a value or formula is cut to this many UTF-16 units (the JS `MAX_TEXT`).
pub const MAX_TEXT: usize = 500;
const MAX_CHOICE_SCAN: usize = 10_000;
const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attr {
    pub name: String,
    /// one of [`KINDS`]
    pub kind: String,
    pub text: String,
    /// the words of a choice (present for a choice, even when empty)
    pub choices: Option<Vec<String>>,
    pub label: Option<String>,
    pub min: Option<String>,
    pub max: Option<String>,
    /// x / y / z when this attributes the component's size along an axis
    pub axis: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AttrRule {
    pub part: f64,
    pub prop: String,
    pub axis: Option<String>,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Attrs {
    pub list: Vec<Attr>,
    pub rules: Vec<AttrRule>,
    /// the unit a bare number meant in the table when it was first set
    pub units: Option<String>,
}

/// Does a property need an axis?
pub fn needs_axis(prop: &str) -> bool {
    NEEDS_AXIS.contains(&prop)
}

/// Is this one of the axes?
pub fn is_axis(a: &str) -> bool {
    AXES.contains(&a)
}

/// `clean(s, n)` of comp-attrs.js: a run of control characters becomes one space, then trim, then cut to `n`
/// UTF-16 units.
pub fn clean(s: &str, n: usize) -> String {
    let mut out = String::new();
    let mut run = false;
    for c in s.chars() {
        if (c as u32) < 0x20 || c == '\u{7f}' {
            if !run {
                out.push(' ');
                run = true;
            }
        } else {
            run = false;
            out.push(c);
        }
    }
    let t = js::trim(&out);
    js::slice16(t, n)
}

/// `String(v ?? '')` for a JSON value.
pub fn js_string(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => (if *b { "true" } else { "false" }).to_string(),
        Some(Value::Number(n)) => js::num_str(n.as_f64().unwrap_or(0.0)),
        Some(Value::Array(a)) => {
            let mut out = String::new();
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                match x {
                    Value::Null => {}
                    other => out.push_str(&js_string(Some(other))),
                }
            }
            out
        }
        Some(Value::Object(_)) => "[object Object]".to_string(),
    }
}

/// `.replace(/^=\s*/, '')`: a leading "=" (and the white space after it) is ignored.
pub fn strip_eq(s: &str) -> &str {
    match s.strip_prefix('=') {
        Some(rest) => rest.trim_start_matches(js::is_ws),
        None => s,
    }
}

/// `clean(s, 64)` then [`name_key`] (what `word` of comp-attrs.js is).
pub fn word(s: &str) -> String {
    name_key(&clean(s, 64))
}

fn safe_integer(v: Option<&Value>) -> Option<f64> {
    let x = v?.as_f64()?;
    (x.is_finite() && x.trunc() == x && x.abs() <= MAX_SAFE_INTEGER).then_some(x)
}

/// `cleanAttrs(raw)`: a checked attribute table (a file is untrusted), or None when it holds nothing.
pub fn clean_attrs(raw: Option<&Value>) -> Option<Attrs> {
    let raw = raw?;
    if !raw.is_object() && !raw.is_array() {
        return None;
    }
    let mut list: Vec<Attr> = Vec::new();
    let mut rules: Vec<AttrRule> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut axes: std::collections::HashSet<String> = std::collections::HashSet::new();
    let in_list = raw.get("list").and_then(Value::as_array);
    for a in in_list.map(|v| v.as_slice()).unwrap_or(&[]).iter().take(MAX_ATTRS) {
        let Some(name_str) = a.get("name").and_then(Value::as_str) else { continue };
        let name = clean(name_str, 64);
        let key = name_key(&name);
        if name_problem(&name, &|_| false).is_some() || seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        let kind = a.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k)).unwrap_or("length").to_string();
        let text = strip_eq(&clean(&js_string(a.get("text")), MAX_TEXT)).to_string();
        let mut out = Attr { name, kind: kind.clone(), text, choices: None, label: None, min: None, max: None, axis: None };
        if kind == "choice" {
            let mut cs: Vec<String> = Vec::new();
            if let Some(arr) = a.get("choices").and_then(Value::as_array) {
                for c in arr.iter().take(MAX_CHOICE_SCAN) {
                    let w = clean(&js_string(Some(c)), 64);
                    if !w.is_empty() {
                        cs.push(w);
                        if cs.len() >= 50 {
                            break;
                        }
                    }
                }
            }
            out.choices = Some(cs);
        }
        let label = clean(&js_string(a.get("label")), 80);
        if !label.is_empty() {
            out.label = Some(label);
        }
        if kind != "choice" {
            for k in ["min", "max"] {
                let v = strip_eq(&clean(&js_string(a.get(k)), MAX_TEXT)).to_string();
                if !v.is_empty() {
                    if k == "min" {
                        out.min = Some(v);
                    } else {
                        out.max = Some(v);
                    }
                }
            }
        }
        if kind == "length"
            && let Some(ax) = a.get("axis").and_then(Value::as_str).filter(|x| is_axis(x))
            && !axes.contains(ax)
        {
            out.axis = Some(ax.to_string());
            axes.insert(ax.to_string());
        }
        list.push(out);
    }
    let in_rules = raw.get("rules").and_then(Value::as_array);
    for r in in_rules.map(|v| v.as_slice()).unwrap_or(&[]).iter().take(MAX_RULES) {
        let Some(part) = safe_integer(r.get("part")) else { continue };
        if !(part > 0.0) {
            continue;
        }
        let Some(prop) = r.get("prop").and_then(Value::as_str).filter(|p| PROPS.contains(p)) else { continue };
        let Some(text) = r.get("text").and_then(Value::as_str) else { continue };
        let axis = if needs_axis(prop) {
            match r.get("axis").and_then(Value::as_str).filter(|x| is_axis(x)) {
                Some(ax) => Some(ax.to_string()),
                None => continue,
            }
        } else {
            None
        };
        let text = strip_eq(&clean(text, MAX_TEXT)).to_string();
        if text.is_empty() {
            continue;
        }
        rules.push(AttrRule { part, prop: prop.to_string(), axis, text });
    }
    let units = raw
        .get("units")
        .and_then(Value::as_str)
        .filter(|u| (1..=8).contains(&u.len()) && u.bytes().all(|b| b.is_ascii_lowercase() || b == b'-'))
        .map(str::to_string);
    if list.is_empty() && rules.is_empty() {
        return None;
    }
    Some(Attrs { list, rules, units })
}

/// `cleanValues(raw)`: a placement's own values (name → typed text), or None.
pub fn clean_values(raw: Option<&Value>) -> Option<OMap<String, String>> {
    let Some(Value::Object(map)) = raw else { return None };
    let mut out: OMap<String, String> = OMap::new();
    let mut n = 0usize;
    for (k, v) in map.iter().take(MAX_ATTRS) {
        let Some(s) = v.as_str() else { continue };
        if name_problem(k, &|_| false).is_some() {
            continue;
        }
        out.set(k.clone(), clean(s, MAX_TEXT));
        n += 1;
    }
    if n == 0 { None } else { Some(out) }
}

/// `cleanValues` over values already held as text (the same check a snapshot's JSON text goes through).
pub fn clean_values_map(src: &OMap<String, String>) -> Option<OMap<String, String>> {
    let mut out: OMap<String, String> = OMap::new();
    let mut n = 0usize;
    for (k, v) in src.iter().take(MAX_ATTRS) {
        if name_problem(k, &|_| false).is_some() {
            continue;
        }
        out.set(k.clone(), clean(v, MAX_TEXT));
        n += 1;
    }
    if n == 0 { None } else { Some(out) }
}

fn strv(s: &str) -> Value {
    Value::String(s.to_string())
}

/// One attribute as `defToJSON` writes it (the JS object's key order: name, kind, text, choices?, label?, min?,
/// max?, axis?).
pub fn attr_to_value(a: &Attr) -> Value {
    let mut m = Map::new();
    m.insert("name".into(), strv(&a.name));
    m.insert("kind".into(), strv(&a.kind));
    m.insert("text".into(), strv(&a.text));
    if let Some(cs) = &a.choices {
        m.insert("choices".into(), Value::Array(cs.iter().map(|c| strv(c)).collect()));
    }
    if let Some(l) = &a.label {
        m.insert("label".into(), strv(l));
    }
    if let Some(x) = &a.min {
        m.insert("min".into(), strv(x));
    }
    if let Some(x) = &a.max {
        m.insert("max".into(), strv(x));
    }
    if let Some(x) = &a.axis {
        m.insert("axis".into(), strv(x));
    }
    Value::Object(m)
}

/// One rule as `defToJSON` writes it (part, prop, axis?, text).
pub fn rule_to_value(r: &AttrRule) -> Value {
    let mut m = Map::new();
    m.insert("part".into(), serde_json::Number::from_f64(r.part).map_or(Value::Null, Value::Number));
    m.insert("prop".into(), strv(&r.prop));
    if let Some(a) = &r.axis {
        m.insert("axis".into(), strv(a));
    }
    m.insert("text".into(), strv(&r.text));
    Value::Object(m)
}

/// `attrs` as `defToJSON` writes it: `{list, rules, ...(units? {units})}`.
pub fn attrs_to_value(a: &Attrs) -> Value {
    let mut m = Map::new();
    m.insert("list".into(), Value::Array(a.list.iter().map(attr_to_value).collect()));
    m.insert("rules".into(), Value::Array(a.rules.iter().map(rule_to_value).collect()));
    if let Some(u) = &a.units {
        m.insert("units".into(), strv(u));
    }
    Value::Object(m)
}

/// A placement's values as `defToJSON` writes `dyn.values` (insertion order).
pub fn values_to_value(v: &OMap<String, String>) -> Value {
    let mut m = Map::new();
    for (k, x) in v.iter() {
        m.insert(k.clone(), strv(x));
    }
    Value::Object(m)
}

/// Do two value maps hold the same JSON text (same keys in the same order, same text)?
pub fn values_eq(a: &OMap<String, String>, b: &OMap<String, String>) -> bool {
    a.len() == b.len() && a.iter().zip(b.iter()).all(|((k, x), (k2, y))| k == k2 && x == y)
}
