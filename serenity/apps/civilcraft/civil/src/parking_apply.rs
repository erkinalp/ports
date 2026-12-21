//! parking-apply.js (0.10 SU.1815): putting a parking lot into a CivilCraft project — the record cleaners (`cleanOpts`,
//! `cleanParking`). `computeLot` / `buildLot` / `removeLot` need the landscape writers (grading, hardscape, planting,
//! street access) and the project's id counter, and follow with them.

use crate::js::{is_integer, jnum, strip_controls, string_or_empty};
use serde_json::{Map, Value, json};

/// The most lots a project keeps.
pub const MAX_LOTS: usize = 50;

const FLOAT_KEYS: [&str; 6] = ["stallW", "stallL", "aisleW", "islandW", "treeMinW", "drainSpacing"];

/// JS's `str(v, n)`: `String(v ?? '')`, control characters blanked to spaces, cut to `n` (not trimmed).
fn str_of(v: Option<&Value>, n: usize) -> String {
    strip_controls(&string_or_empty(v), " ").chars().take(n).collect()
}

/// JS's `XY(q)`: `{ x, y }` when both are finite numbers within ±1e9, else null.
fn xy(q: Option<&Value>) -> Option<Value> {
    let q = q?;
    let x = q.get("x").and_then(Value::as_f64)?;
    let y = q.get("y").and_then(Value::as_f64)?;
    if x.is_finite() && y.is_finite() && x.abs() < 1e9 && y.abs() < 1e9 {
        Some(json!({ "x": jnum(x), "y": jnum(y) }))
    } else {
        None
    }
}

fn is_l_id(s: &str) -> bool {
    s.strip_prefix('l').is_some_and(|r| !r.is_empty() && r.len() <= 16 && r.bytes().all(|b| b.is_ascii_digit()))
}

fn is_pk_id(s: &str) -> bool {
    s.strip_prefix("pk").is_some_and(|r| !r.is_empty() && r.len() <= 16 && r.bytes().all(|b| b.is_ascii_digit()))
}

fn ids_of(v: Option<&Value>) -> Vec<Value> {
    match v.and_then(Value::as_array) {
        Some(a) => a
            .iter()
            .filter_map(|x| {
                let s = crate::js::to_js_string(x);
                is_l_id(&s).then_some(Value::String(s))
            })
            .take(5000)
            .collect(),
        None => Vec::new(),
    }
}

/// `cleanOpts(o, units)`: the lot's options made safe — the angle and region from their lists (else 90 / us), the
/// positive sizes <= 1000, the orientation wrapped to 0..180, integer maxRun 0..100 and accessible 0..1000, the
/// entrance and drains filtered through XY (up to 200 drains), setback, fallPct, the boolean switches, the 80-char
/// species names; unknown keys dropped (`units` is accepted and unused, as in the JS).
pub fn clean_opts(o: Option<&Value>, _units: &str) -> Value {
    let empty = Map::new();
    let o = o.filter(|v| v.is_object()).and_then(Value::as_object).unwrap_or(&empty);
    let mut out = Map::new();
    if let Some(a) = o.get("angle").and_then(Value::as_f64)
        && crate::parking::ANGLES.iter().any(|&x| (x as f64) == a)
    {
        out.insert("angle".into(), jnum(a));
    }
    if let Some(t) = o.get("traffic").and_then(Value::as_str)
        && (t == "one" || t == "two")
    {
        out.insert("traffic".into(), json!(t));
    }
    for k in FLOAT_KEYS {
        if let Some(v) = o.get(k).and_then(Value::as_f64).filter(|v| v.is_finite() && *v > 0.0 && *v <= 1000.0) {
            out.insert(k.into(), jnum(v));
        }
    }
    if let Some(v) = o.get("orientation").and_then(Value::as_f64).filter(|v| v.is_finite()) {
        out.insert("orientation".into(), jnum(((v % 180.0) + 180.0) % 180.0));
    }
    let region = match o.get("region").and_then(Value::as_str) {
        Some(r) if crate::parking::region_ids().iter().any(|x| x == r) => r,
        _ => "us",
    };
    out.insert("region".into(), json!(region));
    if let Some(v) = o.get("maxRun").and_then(Value::as_f64)
        && is_integer(v)
        && (0.0..=100.0).contains(&v)
    {
        out.insert("maxRun".into(), jnum(v));
    }
    if let Some(Value::Bool(b)) = o.get("endIslands") {
        out.insert("endIslands".into(), Value::Bool(*b));
    }
    if let Some(en) = xy(o.get("entrance")) {
        out.insert("entrance".into(), en);
    }
    if let Some(v) = o.get("accessible").and_then(Value::as_f64)
        && is_integer(v)
        && (0.0..=1000.0).contains(&v)
    {
        out.insert("accessible".into(), jnum(v));
    }
    if let Some(v) = o.get("setback").and_then(Value::as_f64).filter(|v| v.is_finite() && *v >= 0.0 && *v < 1000.0) {
        out.insert("setback".into(), jnum(v));
    }
    if let Some(v) = o.get("fallPct").and_then(Value::as_f64).filter(|v| v.is_finite() && *v > 0.0 && *v <= 20.0) {
        out.insert("fallPct".into(), jnum(v));
    }
    if let Some(Value::Array(arr)) = o.get("drains") {
        let drains: Vec<Value> = arr.iter().take(200).filter_map(|d| xy(Some(d))).collect();
        out.insert("drains".into(), Value::Array(drains));
    }
    for k in ["grade", "paving", "planting"] {
        if let Some(Value::Bool(b)) = o.get(k) {
            out.insert(k.into(), Value::Bool(*b));
        }
    }
    for k in ["treeSpecies", "shrubSpecies"] {
        if o.get(k).and_then(Value::as_str).is_some_and(|s| !s.is_empty()) {
            out.insert(k.into(), Value::String(str_of(o.get(k), 80)));
        }
    }
    Value::Object(out)
}

/// `cleanParking(list, units)`: the untrusted parking records — up to 50, each with a `pk<digits>` id (1..16 digits) and
/// a boundary of at least three valid points (5000 kept); the name defaults to the id; the options through `clean_opts`;
/// `made` keeps the `l<digits>` grading / paving ids (else null) and the `l<digits>` bed / plant ids. A non-array → [].
pub fn clean_parking(list: Option<&Value>, units: &str) -> Vec<Value> {
    let Some(arr) = list.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    for r in arr.iter().take(MAX_LOTS) {
        if !r.is_object() {
            continue;
        }
        let id_s = match r.get("id") {
            Some(v) => crate::js::to_js_string(v),
            None => "undefined".into(),
        };
        if !is_pk_id(&id_s) {
            continue;
        }
        let boundary: Vec<Value> = r
            .get("boundary")
            .and_then(Value::as_array)
            .map(|a| a.iter().take(5000).filter_map(|p| xy(Some(p))).collect())
            .unwrap_or_default();
        if boundary.len() < 3 {
            continue;
        }
        let m = r.get("made").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
        let grade_id = match m.get("grading") {
            Some(v) => crate::js::to_js_string(v),
            None => "undefined".into(),
        };
        let pave_id = match m.get("paving") {
            Some(v) => crate::js::to_js_string(v),
            None => "undefined".into(),
        };
        let name = {
            let n = str_of(r.get("name"), 120);
            if n.is_empty() { id_s.clone() } else { n }
        };
        out.push(json!({
            "id": id_s,
            "name": name,
            "boundary": boundary,
            "opts": clean_opts(r.get("opts"), units),
            "made": {
                "grading": if is_l_id(&grade_id) { Value::String(grade_id) } else { Value::Null },
                "paving": if is_l_id(&pave_id) { Value::String(pave_id) } else { Value::Null },
                "beds": ids_of(m.get("beds")),
                "plants": ids_of(m.get("plants"))
            }
        }));
    }
    out
}
