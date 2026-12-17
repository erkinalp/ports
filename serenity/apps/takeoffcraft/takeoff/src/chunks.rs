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
//!   join(chunks, spec) · apply(state, spec, set, del, all) (in place) · chunk_bytes(s)
//! Open: `ChunkHistory` (`history/history.js`), the journal and the id modules. The `revive` hook is the caller's.

use crate::jv::stringify;
use crate::jv::{len16, num_str as num_to_string};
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
/// `spec.view`/`spec.revive` of `chunks.js`: the caller's hooks. `view` decides what of the state is cut (a state that
/// keeps display settings or caches); `revive(key, value, state)` is a value after a chunk is parsed back into the
/// state (a cache the chunk does not hold). Without hooks the state is cut as it is and values come back as they were.
#[derive(Default)]
pub struct Hooks<'a> {
    pub view: Option<&'a dyn Fn(&Value) -> Value>,
    pub revive: Option<&'a dyn Fn(&str, Value, &Value) -> Value>,
}

pub fn each_chunk(state: &Value, spec: &Value, f: &mut dyn FnMut(&str, &str)) {
    each_chunk_with(state, spec, &Hooks::default(), f);
}

/// `eachChunk` with the caller's `view` hook: the chunks of what `view` cuts of the state.
pub fn each_chunk_with(state: &Value, spec: &Value, hooks: &Hooks, f: &mut dyn FnMut(&str, &str)) {
    let viewed = hooks.view.map(|v| v(state));
    let src_value = viewed.as_ref().unwrap_or(state);
    let Some(src) = src_value.as_object() else {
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
    split_with(state, spec, &Hooks::default())
}

/// `split` with the caller's `view` hook.
pub fn split_with(state: &Value, spec: &Value, hooks: &Hooks) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    each_chunk_with(state, spec, hooks, &mut |k, s| out.push((k.to_string(), s.to_string())));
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
    serialize_keys_with(state, spec, keys, &Hooks::default())
}

/// `serializeKeys` with the caller's `view` hook.
pub fn serialize_keys_with(state: &Value, spec: &Value, keys: &[String], hooks: &Hooks) -> Vec<(String, Option<String>)> {
    let viewed = hooks.view.map(|v| v(state));
    let src = viewed.as_ref().unwrap_or(state).as_object();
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

fn all_get<'a>(all: &'a [(String, Option<String>)], k: &str) -> Option<&'a str> {
    all.iter().find(|(n, _)| n == k).and_then(|(_, v)| v.as_deref())
}

#[derive(Default, Clone)]
struct Edit {
    set: Vec<(String, String)>,
    del: Vec<String>,
    order: bool,
}

/// Put changed chunks into `state` in place (top-level values are replaced; elements of an array that did not change
/// keep their values). `set` = key → string, `del` = keys removed, `all` = every chunk after the change (the order chunk
/// is read from it). The key order of the state follows `#keys`.
pub fn apply(state: &mut Value, spec: &Value, set: &[(String, String)], del: &[String], all: &[(String, Option<String>)]) {
    apply_with(state, spec, set, del, all, &Hooks::default());
}

/// `apply` with the caller's `revive` hook: a value put back into the state passes through `revive(key, value, state)`
/// (a `k:` chunk, and every element of an array, the ones the state already held too).
pub fn apply_with(
    state: &mut Value,
    spec: &Value,
    set: &[(String, String)],
    del: &[String],
    all: &[(String, Option<String>)],
    hooks: &Hooks,
) {
    let mut touched: Vec<String> = Vec::new();
    let mut edits: Vec<(String, Edit)> = Vec::new();
    fn touch(touched: &mut Vec<String>, name: &str) {
        if !touched.iter().any(|x| x == name) {
            touched.push(name.to_string());
        }
    }
    fn arr<'a>(edits: &'a mut Vec<(String, Edit)>, name: &str) -> &'a mut Edit {
        match edits.iter().position(|(n, _)| n == name) {
            Some(i) => &mut edits[i].1,
            None => {
                edits.push((name.to_string(), Edit::default()));
                &mut edits.last_mut().expect("just pushed").1
            }
        }
    }
    for (key, str) in set {
        let kind = key.get(..2).unwrap_or("");
        let rest = key.get(2..).unwrap_or("");
        match kind {
            "k:" => {
                let v = serde_json::from_str::<Value>(str).unwrap_or(Value::Null);
                let v = match hooks.revive {
                    Some(f) => f(&format!("k:{rest}"), v, state),
                    None => v,
                };
                if let Some(o) = state.as_object_mut() {
                    o.insert(rest.to_string(), v);
                }
                touch(&mut touched, rest);
            }
            "o:" => arr(&mut edits, rest).order = true,
            "e:" => {
                if let Some(c) = rest.find(':') {
                    let (name, id) = (&rest[..c], &rest[c + 1..]);
                    arr(&mut edits, name).set.push((id.to_string(), str.clone()));
                }
            }
            _ => {}
        }
    }
    for key in del {
        let kind = key.get(..2).unwrap_or("");
        let rest = key.get(2..).unwrap_or("");
        match kind {
            "k:" => {
                if !all.iter().any(|(n, _)| *n == format!("o:{rest}")) {
                    if let Some(o) = state.as_object_mut()
                        && o.remove(rest).is_some()
                    {
                        touch(&mut touched, rest);
                    }
                }
            }
            "o:" => arr(&mut edits, rest).order = true,
            "e:" => {
                if let Some(c) = rest.find(':') {
                    let (name, id) = (&rest[..c], &rest[c + 1..]);
                    arr(&mut edits, name).del.push(id.to_string());
                }
            }
            _ => {}
        }
    }
    let names: Vec<String> = edits.iter().map(|(n, _)| n.clone()).collect();
    for name in &names {
        let Some((_, m)) = edits.iter().find(|(n, _)| n == name) else { continue };
        if all_get(all, &format!("o:{name}")).is_none() {
            if all_get(all, &format!("k:{name}")).is_none() && state.get(name).is_some() {
                if let Some(o) = state.as_object_mut() {
                    o.remove(name);
                }
                touch(&mut touched, name);
            }
            continue;
        }
        let set_has_k = set.iter().any(|(k, _)| *k == format!("k:{name}"));
        let cur: Vec<Value> = if !set_has_k && state.get(name).is_some_and(Value::is_array) {
            state.get(name).and_then(Value::as_array).cloned().unwrap_or_default()
        } else {
            Vec::new()
        };
        let prop = id_prop(spec, name);
        let mut by_id: Vec<(String, Value)> = Vec::new();
        if let Some(prop) = &prop {
            for e in &cur {
                if let Some(id) = id_of(e, prop) {
                    match by_id.iter_mut().find(|(i, _)| *i == id) {
                        Some(slot) => slot.1 = e.clone(),
                        None => by_id.push((id, e.clone())),
                    }
                }
            }
        }
        for id in &m.del {
            by_id.retain(|(i, _)| i != id);
        }
        for (id, str) in &m.set {
            let v = serde_json::from_str::<Value>(str).unwrap_or(Value::Null);
            match by_id.iter_mut().find(|(i, _)| i == id) {
                Some(slot) => slot.1 = v,
                None => by_id.push((id.clone(), v)),
            }
        }
        let ids: Vec<String> = all_get(all, &format!("o:{name}"))
            .and_then(|s| serde_json::from_str::<Value>(s).ok())
            .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
            .unwrap_or_default();
        let vals: Vec<Value> = ids
            .iter()
            .map(|id| {
                let v = match by_id.iter().find(|(i, _)| i == id) {
                    Some((_, v)) => v.clone(),
                    None => {
                        all_get(all, &format!("e:{name}:{id}")).and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or(Value::Null)
                    }
                };
                match hooks.revive {
                    Some(f) => f(&format!("e:{name}:{id}"), v, state),
                    None => v,
                }
            })
            .collect();
        if let Some(o) = state.as_object_mut() {
            o.insert(name.clone(), Value::Array(vals));
        }
        touch(&mut touched, name);
    }
    if let Some(order_s) = all_get(all, KEYS)
        && (set.iter().any(|(k, _)| k == KEYS) || !touched.is_empty())
    {
        let want: Vec<String> = serde_json::from_str::<Value>(order_s)
            .ok()
            .and_then(|v| v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
            .unwrap_or_default();
        if let Some(obj) = state.as_object() {
            let have: Vec<String> = obj.keys().cloned().collect();
            let in_order: Vec<String> = have.iter().filter(|k| want.iter().any(|w| w == *k)).cloned().collect();
            let wanted: Vec<String> = want.iter().filter(|k| have.iter().any(|h| h == *k)).cloned().collect();
            let rest: Vec<String> = have.iter().filter(|k| !want.iter().any(|w| w == *k)).cloned().collect();
            if wanted != in_order || in_order.len() != wanted.len() {
                let mut rebuilt = serde_json::Map::new();
                for k in &wanted {
                    if let Some(v) = obj.get(k) {
                        rebuilt.insert(k.clone(), v.clone());
                    }
                }
                for k in &rest {
                    if let Some(v) = obj.get(k) {
                        rebuilt.insert(k.clone(), v.clone());
                    }
                }
                *state = Value::Object(rebuilt);
            }
        }
    }
}
