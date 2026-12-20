//! topo-refs.js — stable references to faces, edges and vertices of a rebuild (0.13 MW.13; DOM-free).
//! Ported so far: `MAX_REFS`, `KINDS`, `cleanRef(kind, raw)`, `kindOfRef(ref)` and `featuresOf(name)` (through
//! `re::name_features`). The tables of a rebuild (`tables`, `refOf`, `find`, `nearest`, `describe`, `resolveList`) are
//! still open.

use crate::jv;
use serde_json::Value;

pub const MAX_REFS: usize = 20;
pub const KINDS: [&str; 3] = ["face", "edge", "vertex"];

fn name_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 400
        && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b':' | b'@' | b'~' | b'#' | b'|' | b'?' | b'-'))
}

fn pt3(p: Option<&Value>) -> Option<[f64; 3]> {
    let a = p.and_then(Value::as_array)?;
    if a.len() != 3 {
        return None;
    }
    let mut out = [0.0; 3];
    for (i, x) in a.iter().enumerate() {
        let n = x.as_f64().filter(|n| n.is_finite() && n.abs() <= 1e7)?;
        out[i] = n;
    }
    Some(out)
}

fn r6(v: f64) -> f64 {
    let x = crate::js::round(v * 1e6) / 1e6;
    if x == 0.0 { 0.0 } else { x }
}

/// `featuresOf(name)`: the feature ids a name depends on.
pub fn features_of(name: &str) -> Vec<String> {
    crate::re::name_features(name)
}

/// `cleanRef(kind, raw)`: a reference an add-on or a file gave → the clean one, or null.
pub fn clean_ref(kind: &str, raw: Option<&Value>) -> Value {
    if !KINDS.contains(&kind) {
        return Value::Null;
    }
    let Some(raw) = raw.filter(|r| r.is_object()) else { return Value::Null };
    let Some(name) = raw.get("name").and_then(Value::as_str).filter(|s| name_ok(s)) else { return Value::Null };
    let Some(at) = pt3(raw.get("at")) else { return Value::Null };
    if let Some(k) = raw.get("kind") {
        if k.as_str() != Some(kind) {
            return Value::Null;
        }
    }
    let at_v = jv::nums(&at.map(r6));
    if kind == "face" {
        return jv::obj(vec![("name", name.into()), ("at", at_v)]);
    }
    if kind == "vertex" {
        return jv::obj(vec![("kind", kind.into()), ("name", name.into()), ("at", at_v)]);
    }
    let faces_ok = raw.get("faces").and_then(Value::as_array).filter(|a| a.len() == 2 && a.iter().all(|n| n.as_str().is_some_and(name_ok)));
    let Some(faces) = faces_ok else { return Value::Null };
    let mut faces: Vec<String> = faces.iter().filter_map(|n| n.as_str().map(str::to_string)).collect();
    faces.sort();
    if faces.join("|") != name {
        return Value::Null;
    }
    jv::obj(vec![
        ("kind", kind.into()),
        ("name", name.into()),
        ("faces", Value::Array(faces.into_iter().map(Into::into).collect())),
        ("at", at_v),
    ])
}

/// `kindOfRef(ref)`: a face has no `kind`.
pub fn kind_of_ref(r: &Value) -> &'static str {
    if r.get("kind").and_then(Value::as_str) == Some("edge") {
        "edge"
    } else if r.get("kind").and_then(Value::as_str) == Some("vertex") {
        "vertex"
    } else {
        "face"
    }
}
