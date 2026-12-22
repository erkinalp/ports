//! make-rules.js — 0.14 MW.361: the limits and the named rule sets of Check for machining and Check for molding.
//! The whole module: `DIRS`, `DIR_KEYS`, `MAX_SETS`, `DEFAULT_SETS`, `cleanLimits`, `cleanSets`, `allSets`, `setByName`.

use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::HashSet;

pub const DIR_KEYS: [&str; 6] = ["+x", "-x", "+y", "-y", "+z", "-z"];
pub const MAX_SETS: usize = 40;

fn dir_vec(k: &str) -> Value {
    let v: [f64; 3] = match k {
        "+x" => [1.0, 0.0, 0.0],
        "-x" => [-1.0, 0.0, 0.0],
        "+y" => [0.0, 1.0, 0.0],
        "-y" => [0.0, -1.0, 0.0],
        "+z" => [0.0, 0.0, 1.0],
        _ => [0.0, 0.0, -1.0],
    };
    jv::nums(&v)
}

/// `DIRS`: the six directions by name.
pub fn dirs_json() -> Value {
    let mut o = jv::Obj::new();
    for k in DIR_KEYS {
        o.insert(k.into(), dir_vec(k));
    }
    Value::Object(o)
}

fn dir_keys_json() -> Value {
    Value::Array(DIR_KEYS.iter().map(|k| (*k).into()).collect())
}

/// `DEFAULT_SETS`: Machining, general and Molding, general.
pub fn default_sets() -> Value {
    Value::Array(vec![
        jv::obj(vec![
            ("name", "Machining, general".into()),
            ("kind", "machining".into()),
            (
                "limits",
                jv::obj(vec![
                    ("cutter", jv::num(6.0)),
                    ("reach", jv::num(25.0)),
                    ("wall", jv::num(1.0)),
                    ("depthRatio", jv::num(4.0)),
                    ("dirs", dir_keys_json()),
                ]),
            ),
        ]),
        jv::obj(vec![
            ("name", "Molding, general".into()),
            ("kind", "molding".into()),
            (
                "limits",
                jv::obj(vec![
                    ("pull", "+z".into()),
                    ("draft", jv::num(1.0)),
                    ("wallMin", jv::num(1.0)),
                    ("wallMax", jv::num(4.0)),
                    ("radius", jv::num(0.5)),
                ]),
            ),
        ]),
    ])
}

fn coerce_num(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => js::str_num(s),
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Array(a)) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                match &a[0] {
                    Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
                    Value::String(s) => js::str_num(s),
                    Value::Bool(b) => {
                        if *b {
                            1.0
                        } else {
                            0.0
                        }
                    }
                    _ => f64::NAN,
                }
            } else {
                f64::NAN
            }
        }
        Some(_) => f64::NAN,
    }
}

fn num_k(v: Option<&Value>, k: &str, d: f64) -> f64 {
    let n = coerce_num(v);
    let (lo, hi) = match k {
        "cutter" => (0.01, 1000.0),
        "reach" => (0.01, 10000.0),
        "wall" => (0.0, 1000.0),
        "depthRatio" => (0.1, 1000.0),
        "draft" => (0.0, 45.0),
        "wallMin" => (0.0, 1000.0),
        "wallMax" => (0.0, 10000.0),
        "radius" => (0.0, 1000.0),
        _ => (f64::NEG_INFINITY, f64::INFINITY),
    };
    if n.is_finite() { js::min(hi, js::max(lo, n)) } else { d }
}

fn dir_list(v: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    if let Some(a) = v.and_then(Value::as_array) {
        for k in a {
            let Some(s) = k.as_str().filter(|s| DIR_KEYS.contains(s)) else { continue };
            if !out.iter().any(|x| x.as_str() == Some(s)) {
                out.push(k.clone());
            }
        }
    }
    out
}

fn dir_keys_vec() -> Vec<Value> {
    DIR_KEYS.iter().map(|k| (*k).into()).collect()
}

/// `cleanLimits(kind, l)`: limits of either kind, every field clamped, missing ones from the plain defaults.
pub fn clean_limits(kind: &str, l: Option<&Value>) -> Value {
    let l = l.unwrap_or(&Value::Null);
    if kind == "molding" {
        let wall_min = num_k(l.get("wallMin"), "wallMin", 1.0);
        let pull = match l.get("pull") {
            Some(v) if v.as_str().is_some_and(|k| DIR_KEYS.contains(&k)) => v.clone(),
            _ => "+z".into(),
        };
        jv::obj(vec![
            ("pull", pull),
            ("draft", jv::num(num_k(l.get("draft"), "draft", 1.0))),
            ("wallMin", jv::num(wall_min)),
            ("wallMax", jv::num(js::max(wall_min, num_k(l.get("wallMax"), "wallMax", 4.0)))),
            ("radius", jv::num(num_k(l.get("radius"), "radius", 0.5))),
        ])
    } else {
        let dirs: Value = if l.get("dirs").and_then(Value::as_str) == Some("fewest") {
            "fewest".into()
        } else {
            let d = dir_list(l.get("dirs"));
            if !d.is_empty() { Value::Array(d) } else { Value::Array(dir_keys_vec()) }
        };
        jv::obj(vec![
            ("cutter", jv::num(num_k(l.get("cutter"), "cutter", 6.0))),
            ("reach", jv::num(num_k(l.get("reach"), "reach", 25.0))),
            ("wall", jv::num(num_k(l.get("wall"), "wall", 1.0))),
            ("depthRatio", jv::num(num_k(l.get("depthRatio"), "depthRatio", 4.0))),
            ("dirs", dirs),
        ])
    }
}

/// `cleanSets(list)`: named rule sets kept with the part — names unique per kind, at most `MAX_SETS`.
pub fn clean_sets(list: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let Some(arr) = list.and_then(Value::as_array) else { return out };
    for s in arr {
        if !s.is_object() {
            continue;
        }
        let kind = match s.get("kind").and_then(Value::as_str) {
            Some("molding") => "molding",
            Some("machining") => "machining",
            _ => continue,
        };
        let name_raw = match s.get("name") {
            None | Some(Value::Null) => String::new(),
            Some(v) => js::str_of(Some(v)),
        };
        let clean: String = name_raw.chars().map(|c| if c <= '\u{1f}' { ' ' } else { c }).collect();
        let name = js::slice16(&js::trim(&clean), 80);
        if name.is_empty() || out.len() >= MAX_SETS {
            continue;
        }
        let key = format!("{kind}\n{name}");
        if seen.contains(&key) {
            continue;
        }
        seen.insert(key);
        out.push(jv::obj(vec![("name", name.into()), ("kind", kind.into()), ("limits", clean_limits(kind, s.get("limits")))]));
    }
    out
}

/// `allSets(part)`: the two starting sets, then the part's own (a part's set of the same name replaces a starting one).
pub fn all_sets(part: &Value) -> Vec<Value> {
    let mine = clean_sets(part.get("makeRules"));
    let defaults = default_sets();
    let mut out: Vec<Value> = Vec::new();
    for d in jv::arr(Some(&defaults)) {
        let kind = d.get("kind").and_then(Value::as_str).unwrap_or("");
        let name = d.get("name").and_then(Value::as_str).unwrap_or("");
        let replaced =
            mine.iter().any(|m| m.get("kind").and_then(Value::as_str) == Some(kind) && m.get("name").and_then(Value::as_str) == Some(name));
        if replaced {
            continue;
        }
        let mut o = d.clone();
        jv::set(&mut o, "limits", clean_limits(kind, d.get("limits")));
        out.push(o);
    }
    out.extend(mine);
    out
}

/// `setByName(part, kind, name)`: one set of `allSets`, or null.
pub fn set_by_name(part: &Value, kind: &str, name: &str) -> Value {
    all_sets(part)
        .into_iter()
        .find(|s| s.get("kind").and_then(Value::as_str) == Some(kind) && s.get("name").and_then(Value::as_str) == Some(name))
        .unwrap_or(Value::Null)
}
