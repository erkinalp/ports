//! gis-table.js — the attribute table of a GIS layer: coerce, compare, sort, filter, field edits, the field calculator
//! (through the query language, nothing evaluated as code), and CSV.

#![allow(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::collapsible_if,
    clippy::redundant_closure,
    clippy::redundant_closure_for_method_calls,
    clippy::map_unwrap_or,
    clippy::only_used_in_recursion,
    clippy::needless_pass_by_ref_mut,
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::many_single_char_names,
    clippy::nonminimal_bool,
    clippy::manual_range_contains,
    clippy::unnecessary_map_or,
    clippy::option_if_let_else,
    clippy::needless_range_loop,
    clippy::comparison_chain,
    clippy::manual_find,
    clippy::manual_contains,
    clippy::let_and_return,
    clippy::needless_return,
    clippy::match_like_matches_macro,
    clippy::bool_comparison,
    clippy::len_zero
)]

use crate::gis_analysis::{Query, parse_query};
use crate::js::{arr, numf};
use serde_json::{Map, Value, json};

pub const TYPES: [&str; 4] = ["text", "number", "date", "bool"];
pub const MAX_FIELDS: usize = 500;
pub const MAX_NAME: usize = 64;
pub const MAX_TEXT: usize = 10000;

fn is_null(v: &Value) -> bool {
    matches!(v, Value::Null) || v.as_str() == Some("")
}
fn plain(p: Option<&Value>) -> Map<String, Value> {
    p.and_then(Value::as_object).cloned().unwrap_or_default()
}
fn valid_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let (Ok(y), Ok(mo), Ok(d)) = (s[0..4].parse::<i64>(), s[5..7].parse::<i64>(), s[8..10].parse::<i64>()) else { return false };
    if mo < 1 || mo > 12 || d < 1 {
        return false;
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let dim = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    d <= *dim.get((mo - 1) as usize).unwrap_or(&0)
}

/// `coerce(raw, type)` → { ok, value }.
pub fn coerce(raw: &Value, ty: &str) -> Value {
    if is_null(raw) {
        return json!({ "ok": true, "value": null });
    }
    match ty {
        "number" => {
            let x = match raw {
                Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
                Value::String(s) if !s.trim().is_empty() => crate::js::str_to_number(s.trim().replace(',', "").as_str()),
                _ => f64::NAN,
            };
            if x.is_finite() { json!({ "ok": true, "value": crate::js::jnum(x) }) } else { json!({ "ok": false }) }
        }
        "bool" => {
            let v = match raw {
                Value::Bool(b) => Some(*b),
                Value::Number(n) => match n.as_f64() {
                    Some(1.0) => Some(true),
                    Some(0.0) => Some(false),
                    _ => None,
                },
                Value::String(s) => match s.trim().to_lowercase().as_str() {
                    "true" | "yes" | "y" | "1" | "t" => Some(true),
                    "false" | "no" | "n" | "0" | "f" => Some(false),
                    _ => None,
                },
                _ => None,
            };
            match v {
                Some(b) => json!({ "ok": true, "value": b }),
                None => json!({ "ok": false }),
            }
        }
        "date" => {
            let s = crate::js::to_js_string(raw);
            let cut: String = s.trim().chars().take(10).collect();
            if valid_date(&cut) { json!({ "ok": true, "value": cut }) } else { json!({ "ok": false }) }
        }
        _ => {
            let s = match raw {
                Value::Number(n) => {
                    let x = n.as_f64().unwrap_or(0.0);
                    let t = format!("{:.10}", x);
                    t.trim_end_matches('0').trim_end_matches('.').to_string()
                }
                v => crate::js::to_js_string(v),
            };
            let clean: String = s
                .chars()
                .map(|c| {
                    let u = c as u32;
                    if u <= 8 || u == 11 || u == 12 || (14..=31).contains(&u) || u == 127 { ' ' } else { c }
                })
                .collect();
            json!({ "ok": true, "value": clean.chars().take(MAX_TEXT).collect::<String>() })
        }
    }
}

pub fn compare_values(a: &Value, b: &Value, ty: &str) -> i32 {
    let (na, nb) = (is_null(a), is_null(b));
    if na || nb {
        return if na && nb {
            0
        } else if na {
            1
        } else {
            -1
        };
    }
    if ty == "number" || (a.is_number() && b.is_number()) {
        let (x, y) = (numf(Some(a)), numf(Some(b)));
        return if x < y {
            -1
        } else if x > y {
            1
        } else {
            0
        };
    }
    if matches!(a, Value::Bool(_)) || matches!(b, Value::Bool(_)) {
        return (if crate::js::truthy(Some(a)) { 1 } else { 0 }) - (if crate::js::truthy(Some(b)) { 1 } else { 0 });
    }
    let (s, t) = (crate::js::to_js_string(a), crate::js::to_js_string(b));
    let (sl, tl) = (s.to_lowercase(), t.to_lowercase());
    if sl < tl {
        -1
    } else if sl > tl {
        1
    } else if s < t {
        -1
    } else if s > t {
        1
    } else {
        0
    }
}

/// `sortIndices(layer, field, dir, indices)` — stable, nulls stay last in both directions.
pub fn sort_indices(layer: &Value, field: &str, dir: &str, indices: Option<&[usize]>) -> Vec<usize> {
    let feats = arr(layer.get("features"));
    let mut idx: Vec<usize> = indices.map_or_else(|| (0..feats.len()).collect(), |x| x.to_vec());
    let Some(f) = arr(layer.get("fields")).iter().find(|f| f.get("name").and_then(Value::as_str) == Some(field)) else { return idx };
    let ty = f.get("type").and_then(Value::as_str).unwrap_or("text");
    let sign = if dir == "desc" { -1 } else { 1 };
    let mut keyed: Vec<(usize, usize)> = idx.iter().enumerate().map(|(k, i)| (*i, k)).collect();
    keyed.sort_by(|a, b| {
        let x = feats.get(a.0).and_then(|f| f.get("p")).and_then(|p| p.get(field)).cloned().unwrap_or(Value::Null);
        let y = feats.get(b.0).and_then(|f| f.get("p")).and_then(|p| p.get(field)).cloned().unwrap_or(Value::Null);
        let (nx, ny) = (is_null(&x), is_null(&y));
        if nx || ny {
            return if nx && ny {
                a.1.cmp(&b.1)
            } else if nx {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Less
            };
        }
        let c = sign * compare_values(&x, &y, ty);
        if c != 0 { c.cmp(&0) } else { a.1.cmp(&b.1) }
    });
    idx = keyed.into_iter().map(|(i, _)| i).collect();
    idx
}

/// `filterIndices(layer, text)` → { indices, mode, error? }.
pub fn filter_indices(layer: &Value, text: &str) -> Value {
    let q0: String = text.trim().chars().take(2000).collect();
    let feats = arr(layer.get("features"));
    let all: Vec<usize> = (0..feats.len()).collect();
    if q0.is_empty() {
        return json!({ "indices": all, "mode": "all" });
    }
    let q: Query = parse_query(&q0, layer.get("fields").unwrap_or(&Value::Null));
    if q.error().is_none() {
        let out: Vec<usize> = feats.iter().enumerate().filter(|(_, f)| q.test(f)).map(|(i, _)| i).collect();
        return json!({ "indices": out, "mode": "expression" });
    }
    let words: Vec<String> = q0.to_lowercase().split_whitespace().map(str::to_string).collect();
    let fields = arr(layer.get("fields"));
    let out: Vec<usize> = feats
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            let hay: String = fields
                .iter()
                .map(|fl| {
                    let n = fl.get("name").and_then(Value::as_str).unwrap_or("");
                    let v = f.get("p").and_then(|p| p.get(n)).cloned().unwrap_or(Value::Null);
                    if is_null(&v) { String::new() } else { crate::js::to_js_string(&v) }
                })
                .collect::<Vec<_>>()
                .join("\u{1}")
                .to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .map(|(i, _)| i)
        .collect();
    json!({ "indices": out, "mode": "value", "error": q.error() })
}

pub fn field_problem(fields: &Value, name: &str, except: Option<&str>) -> Option<&'static str> {
    let n = name.trim();
    if n.is_empty() {
        return Some("empty");
    }
    if n.chars().count() > MAX_NAME {
        return Some("long");
    }
    if n.chars().any(|c| (c as u32) <= 0x1f || c as u32 == 0x7f || c == '"' || c == '[' || c == ']') {
        return Some("chars");
    }
    if arr(Some(fields)).iter().any(|f| {
        let fname = f.get("name").and_then(Value::as_str).unwrap_or("");
        fname.to_lowercase() == n.to_lowercase() && Some(fname) != except
    }) {
        return Some("dup");
    }
    None
}
pub fn set_cell(features: &[Value], i: usize, field: &str, value: Value) -> Vec<Value> {
    let mut out = features.to_vec();
    let Some(f) = features.get(i) else { return out };
    let mut p = plain(f.get("p"));
    p.insert(field.to_string(), value);
    if let Some(slot) = out.get_mut(i) {
        *slot = json!({ "g": f.get("g").cloned().unwrap_or(Value::Null), "p": Value::Object(p) });
    }
    out
}
pub fn add_field(layer: &Value, name: &str, ty: &str) -> Value {
    let n = name.trim();
    if let Some(bad) = field_problem(layer.get("fields").unwrap_or(&Value::Null), n, None) {
        return json!({ "error": bad });
    }
    if !TYPES.contains(&ty) {
        return json!({ "error": "type" });
    }
    let fields = arr(layer.get("fields"));
    if fields.len() >= MAX_FIELDS {
        return json!({ "error": "many" });
    }
    let mut fout: Vec<Value> = fields.to_vec();
    fout.push(json!({ "name": n, "type": ty }));
    let features: Vec<Value> = arr(layer.get("features"))
        .iter()
        .map(|f| {
            let mut p = plain(f.get("p"));
            p.insert(n.to_string(), Value::Null);
            json!({ "g": f.get("g").cloned().unwrap_or(Value::Null), "p": Value::Object(p) })
        })
        .collect();
    json!({ "fields": fout, "features": features, "name": n })
}
pub fn rename_field(layer: &Value, from: &str, to: &str) -> Value {
    let n = to.trim();
    let fields = arr(layer.get("fields"));
    if !fields.iter().any(|f| f.get("name").and_then(Value::as_str) == Some(from)) {
        return json!({ "error": "nofield" });
    }
    if let Some(bad) = field_problem(layer.get("fields").unwrap_or(&Value::Null), n, Some(from)) {
        return json!({ "error": bad });
    }
    let fout: Vec<Value> = fields
        .iter()
        .map(|f| json!({ "name": if f.get("name").and_then(Value::as_str) == Some(from) { n } else { f.get("name").and_then(Value::as_str).unwrap_or("") }, "type": f.get("type").cloned().unwrap_or(Value::Null) }))
        .collect();
    let features: Vec<Value> = arr(layer.get("features"))
        .iter()
        .map(|f| {
            let Some(p) = f.get("p") else { return f.clone() };
            let mut np = Map::new();
            for (k, v) in plain(Some(p)) {
                np.insert(if k == from { n.to_string() } else { k }, v);
            }
            json!({ "g": f.get("g").cloned().unwrap_or(Value::Null), "p": Value::Object(np) })
        })
        .collect();
    json!({ "fields": fout, "features": features, "name": n })
}
pub fn remove_field(layer: &Value, name: &str) -> Value {
    let fields = arr(layer.get("fields"));
    if !fields.iter().any(|f| f.get("name").and_then(Value::as_str) == Some(name)) {
        return json!({ "error": "nofield" });
    }
    let fout: Vec<Value> = fields
        .iter()
        .filter(|f| f.get("name").and_then(Value::as_str) != Some(name))
        .map(|f| json!({ "name": f.get("name"), "type": f.get("type") }))
        .collect();
    let features: Vec<Value> = arr(layer.get("features"))
        .iter()
        .map(|f| {
            if f.get("p").and_then(|p| p.get(name)).is_none() {
                return f.clone();
            }
            let mut p = plain(f.get("p"));
            p.shift_remove(name);
            json!({ "g": f.get("g").cloned().unwrap_or(Value::Null), "p": Value::Object(p) })
        })
        .collect();
    json!({ "fields": fout, "features": features })
}
/// `calculate(layer, target, expression, indices)` → { features, changed, nulls } | { error }.
pub fn calculate(layer: &Value, target: &str, expression: &str, indices: Option<&[usize]>) -> Value {
    let fields = arr(layer.get("fields"));
    let Some(fld) = fields.iter().find(|f| f.get("name").and_then(Value::as_str) == Some(target)) else {
        return json!({ "error": { "code": "nofield" } });
    };
    let ty = fld.get("type").and_then(Value::as_str).unwrap_or("text");
    let text: String = expression.chars().take(4000).collect();
    let q = parse_query(&text, layer.get("fields").unwrap_or(&Value::Null));
    if let Some(e) = q.error() {
        return json!({ "error": e });
    }
    let mut changed = 0u64;
    let mut nulls = 0u64;
    let feats = arr(layer.get("features"));
    let features: Vec<Value> = feats
        .iter()
        .enumerate()
        .map(|(i, f)| {
            if indices.is_some_and(|ix| !ix.contains(&i)) {
                return f.clone();
            }
            let v0 = q.value(f);
            let c = coerce(&v0, ty);
            let v = if c.get("ok") == Some(&Value::Bool(true)) {
                c.get("value").cloned().unwrap_or(Value::Null)
            } else {
                nulls += 1;
                Value::Null
            };
            let old = f.get("p").and_then(|p| p.get(target)).cloned().unwrap_or(Value::Null);
            if v == old || (is_null(&v) && is_null(&old)) {
                return f.clone();
            }
            changed += 1;
            let mut p = plain(f.get("p"));
            p.insert(target.to_string(), v);
            json!({ "g": f.get("g").cloned().unwrap_or(Value::Null), "p": Value::Object(p) })
        })
        .collect();
    json!({ "features": features, "changed": changed, "nulls": nulls })
}
fn cell(v: &Value, ty: &str) -> String {
    if is_null(v) {
        return String::new();
    }
    let mut s = match v {
        Value::Bool(b) => b.to_string(),
        Value::Number(_) => crate::js::to_js_string(v),
        Value::String(x) => x.clone(),
        v => crate::js::to_js_string(v),
    };
    if ty != "number" && v.is_string() && s.chars().next().is_some_and(|c| "=+-@\t\r".contains(c)) {
        s = format!("'{s}");
    }
    if s.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}
pub fn to_csv(layer: &Value, indices: Option<&[usize]>) -> String {
    let fields = arr(layer.get("fields"));
    let head: Vec<String> = fields.iter().map(|f| cell(f.get("name").unwrap_or(&Value::Null), "text")).collect();
    let feats = arr(layer.get("features"));
    let idx: Vec<usize> = indices.map_or_else(|| (0..feats.len()).collect(), |x| x.to_vec());
    let mut lines = vec![head.join(",")];
    for i in idx {
        let f = feats.get(i).cloned().unwrap_or(Value::Null);
        let row: Vec<String> = fields
            .iter()
            .map(|fl| {
                let n = fl.get("name").and_then(Value::as_str).unwrap_or("");
                cell(f.get("p").and_then(|p| p.get(n)).unwrap_or(&Value::Null), fl.get("type").and_then(Value::as_str).unwrap_or("text"))
            })
            .collect();
        lines.push(row.join(","));
    }
    format!("{}\r\n", lines.join("\r\n"))
}

#[allow(dead_code)]
fn _unused(v: Option<&Value>) -> bool {
    v.is_some()
}
