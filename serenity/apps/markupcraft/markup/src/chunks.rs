//! `history/chunks.js` — a JSON document cut into chunks (MarkupCraft 0.10 PERF.21 / PERF.24). Host-free: no DOM, no app code.
//!
//! The document is cut into chunks, each one string: a top-level key is one chunk, and a top-level array of objects with
//! an `id` is one chunk per element plus one for the order. An edit then changes a few chunks; a history step and an
//! autosave write hold only those.
//!
//!   key             chunk
//!   `k:<name>`      the whole value of top-level key <name>
//!   `o:<name>`      the ids of array <name>, in order (a JSON array of strings)
//!   `e:<name>:<id>` one element of array <name> (when its elements have unique ids)
//!   `#keys`         the order of the top-level keys (JSON array)
//!
//! `spec`: { arrays: { name: 'id' }, autoArrays: 'id' } — the view/revive hooks are the caller's.
//! `join(split(x))` deep-equals the JSON of `x`: the same values, the same key order.
//!
//!   each_chunk(state, spec, f) · split(state, spec) → [(key, string)]
//!   serialize_keys(state, spec, keys) → [(key, Option<string>)] (null = not in the state now)
//!   join(chunks, spec) · chunk_bytes(s)
//! Open: `apply` (the in-place merge of changed chunks) and `ChunkHistory` (`history/history.js`).

use crate::js::{len16, num_to_string};
use crate::json::stringify;
use serde_json::Value;

pub const KEYS: &str = "#keys";

fn name_ok(name: &str) -> bool {
    let n = name.chars().count();
    (1..=60).contains(&n) && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '-'))
}

fn id_of(e: &Value, prop: &str) -> Option<String> {
    let o = e.as_object()?;
    match o.get(prop) {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(Value::Number(n)) if n.as_f64().is_some_and(f64::is_finite) => Some(num_to_string(n.as_f64().unwrap_or(0.0))),
        _ => None,
    }
}

fn ids_of(arr: &[Value], prop: &str) -> Option<Vec<String>> {
    let mut ids: Vec<String> = Vec::new();
    for e in arr {
        let id = id_of(e, prop)?;
        if ids.iter().any(|x| *x == id) {
            return None;
        }
        ids.push(id);
    }
    Some(ids)
}

fn id_prop(spec: &Value, name: &str) -> Option<String> {
    spec.get("arrays")
        .and_then(|a| a.get(name))
        .and_then(Value::as_str)
        .or_else(|| spec.get("autoArrays").and_then(Value::as_str))
        .map(str::to_string)
}

fn is_by_id_array(spec: &Value, name: &str, v: &Value) -> bool {
    v.is_array() && name_ok(name) && id_prop(spec, name).is_some()
}

/// Calls `f(key, string)` for every chunk of `state` (no list is built: a big state is cut in one pass).
pub fn each_chunk(state: &Value, spec: &Value, f: &mut dyn FnMut(&str, &str)) {
    let Some(src) = state.as_object() else {
        f(KEYS, &stringify(&Value::Array(Vec::new())));
        return;
    };
    let names: Vec<Value> = src.keys().map(|k| Value::from(k.clone())).collect();
    f(KEYS, &stringify(&Value::Array(names)));
    for (name, v) in src {
        let prop = if is_by_id_array(spec, name, v) { id_prop(spec, name) } else { None };
        let ids = prop.and_then(|p| v.as_array().and_then(|a| ids_of(a, &p)));
        match ids {
            Some(ids) => {
                let ov = Value::Array(ids.iter().map(|id| Value::from(id.clone())).collect());
                f(&format!("o:{name}"), &stringify(&ov));
                if let Some(arr) = v.as_array() {
                    for (i, id) in ids.iter().enumerate() {
                        if let Some(e) = arr.get(i) {
                            f(&format!("e:{name}:{id}"), &stringify(e));
                        }
                    }
                }
            }
            None => f(&format!("k:{name}"), &stringify(v)),
        }
    }
}

/// Every chunk of `state` as [key, string] pairs.
pub fn split(state: &Value, spec: &Value) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    each_chunk(state, spec, &mut |k, s| out.push((k.to_string(), s.to_string())));
    out
}

fn set_out(out: &mut Vec<(String, Option<String>)>, key: &str, val: Option<String>) {
    match out.iter().position(|(k, _)| k == key) {
        Some(i) => out[i].1 = val,
        None => out.push((key.to_string(), val)),
    }
}

/// The chunks named in `keys` only, as key → string (None = that chunk is not in the state now).
pub fn serialize_keys(state: &Value, spec: &Value, keys: &[String]) -> Vec<(String, Option<String>)> {
    let src = state.as_object();
    let mut wanted: Vec<(String, Option<Vec<String>>)> = Vec::new(); // None = whole (o:/k:)
    for key in keys {
        let kind = key.get(..2).unwrap_or(key);
        let rest = key.get(2..).unwrap_or("");
        if kind == "o:" || kind == "k:" {
            if let Some(slot) = wanted.iter_mut().find(|(n, _)| n == rest) {
                slot.1 = None;
            } else {
                wanted.push((rest.to_string(), None));
            }
        } else if kind == "e:" {
            let Some(c) = rest.find(':') else { continue };
            let name = &rest[..c];
            let id = &rest[c + 1..];
            match wanted.iter_mut().find(|(n, _)| n == name) {
                Some((_, w @ None)) => {
                    let _ = w;
                }
                Some((_, Some(list))) => list.push(id.to_string()),
                None => wanted.push((name.to_string(), Some(vec![id.to_string()]))),
            }
        }
    }
    let is_whole = |name: &str| wanted.iter().any(|(n, w)| n == name && w.is_none());
    let index = |name: &str| -> Option<(Vec<String>, Vec<Value>)> {
        let arr = src?.get(name)?.as_array()?;
        if !is_by_id_array(spec, name, &Value::Array(arr.clone())) {
            return None;
        }
        let prop = id_prop(spec, name)?;
        let ids = ids_of(arr, &prop)?;
        Some((ids, arr.clone()))
    };
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    for key in keys {
        if key == KEYS {
            let names: Vec<Value> = src.map_or(Vec::new(), |o| o.keys().map(|k| Value::from(k.clone())).collect());
            set_out(&mut out, key, Some(stringify(&Value::Array(names))));
            continue;
        }
        let kind = key.get(..2).unwrap_or("");
        let rest = key.get(2..).unwrap_or("");
        match kind {
            "k:" => {
                let v = src.and_then(|o| o.get(rest));
                let Some(v) = v else {
                    set_out(&mut out, key, None);
                    continue;
                };
                if is_by_id_array(spec, rest, v) && index(rest).is_some() {
                    set_out(&mut out, key, None);
                } else {
                    set_out(&mut out, key, Some(stringify(v)));
                }
            }
            "o:" => {
                if src.is_some_and(|o| o.contains_key(rest)) {
                    match index(rest) {
                        Some((ids, _)) => {
                            set_out(&mut out, key, Some(stringify(&Value::Array(ids.iter().map(|i| Value::from(i.clone())).collect()))))
                        }
                        None => set_out(&mut out, key, None),
                    }
                } else {
                    set_out(&mut out, key, None);
                }
            }
            "e:" => {
                let Some(c) = rest.find(':') else { continue };
                let name = &rest[..c];
                let id = &rest[c + 1..];
                if src.is_none_or(|o| !o.contains_key(name)) {
                    set_out(&mut out, key, None);
                    continue;
                }
                match index(name) {
                    Some((ids, elems)) => match ids.iter().position(|x| x == id) {
                        Some(i) => set_out(&mut out, key, Some(stringify(&elems[i]))),
                        None => set_out(&mut out, key, None),
                    },
                    None => set_out(&mut out, key, None),
                }
            }
            _ => {}
        }
    }
    let _ = is_whole;
    out
}

/// Chunks (key → string, None = absent) back into a state.
pub fn join(chunks: &[(String, Option<String>)], spec: &Value) -> Value {
    let _ = spec;
    let get = |k: &str| -> Option<&str> { chunks.iter().find(|(key, _)| key == k).and_then(|(_, v)| v.as_deref()) };
    let keys: Vec<String> = get(KEYS)
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
        .unwrap_or_default();
    let mut out = serde_json::Map::new();
    for name in &keys {
        if let Some(k) = get(&format!("k:{name}")) {
            out.insert(name.clone(), serde_json::from_str::<Value>(k).unwrap_or(Value::Null));
            continue;
        }
        let Some(o) = get(&format!("o:{name}")) else { continue };
        let ids: Vec<String> = serde_json::from_str::<Value>(o)
            .ok()
            .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
            .unwrap_or_default();
        let vals: Vec<Value> = ids
            .iter()
            .map(|id| get(&format!("e:{name}:{id}")).and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or(Value::Null))
            .collect();
        out.insert(name.clone(), Value::Array(vals));
    }
    Value::Object(out)
}

/// Bytes a chunk takes: a string as UTF-16 (× 2).
pub fn chunk_bytes(s: Option<&str>) -> f64 {
    match s {
        None => 0.0,
        Some(s) => (len16(s) * 2) as f64,
    }
}
