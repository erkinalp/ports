//! assembly.js `readMotionSpec` — the Motion study's settings from a file (0.8 EG.7; DOM-free): a clean copy or null.

use crate::js;
use crate::jv;
use serde_json::Value;

fn key_letters(s: &str, max: usize) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= max && b.iter().all(|c| c.is_ascii_alphabetic())
}

fn law_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 16 && b.iter().all(|c| c.is_ascii_lowercase())
}

fn num_in(raw: &Value, key: &str, lo: f64, hi: f64) -> Option<f64> {
    raw.get(key).and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= lo && *x <= hi)
}

/// `readMotionSpec(raw, instIds, jointIds)`.
pub fn read_motion_spec(raw: Option<&Value>, inst_ids: &[String], joint_ids: &[String]) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    let joint = raw.get("joint").and_then(Value::as_str)?;
    if !joint_ids.iter().any(|j| j == joint) {
        return None;
    }
    let n = |key: &str, lo: f64, hi: f64, d: f64| num_in(raw, key, lo, hi).unwrap_or(d);
    let key = match raw.get("key").and_then(Value::as_str).filter(|k| key_letters(k, 12)) {
        Some(k) => Value::String(k.to_string()),
        None => Value::Null,
    };
    let tracks: Vec<Value> = jv::arr(raw.get("tracks"))
        .iter()
        .take(12)
        .filter(|q| q.get("inst").and_then(Value::as_str).is_some_and(|i| inst_ids.iter().any(|x| x == i)))
        .map(|q| {
            let at = match q.get("at") {
                Some(Value::Array(a)) if a.len() == 3 && a.iter().all(|v| v.as_f64().is_some_and(|x| x.is_finite() && x.abs() < 1e7)) => {
                    Value::Array(a.clone())
                }
                _ => Value::Null,
            };
            let name = match q.get("name").and_then(Value::as_str) {
                Some(s) => js::slice16(s, 80),
                None => String::new(),
            };
            jv::obj(vec![("inst", q.get("inst").cloned().unwrap_or(Value::Null)), ("at", at), ("name", name.into())])
        })
        .collect();
    let limit = raw.get("limit").and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0).map_or(Value::Null, jv::num);
    let mut out = jv::obj(vec![
        ("joint", joint.into()),
        ("key", key),
        ("from", jv::num(n("from", -1e6, 1e6, 0.0))),
        ("to", jv::num(n("to", -1e6, 1e6, 90.0))),
        ("duration", jv::num(n("duration", 1e-3, 3600.0, 2.0))),
        ("steps", jv::num(js::round(n("steps", 1.0, 400.0, 24.0)))),
        (
            "law",
            match raw.get("law").and_then(Value::as_str).filter(|l| law_ok(l)) {
                Some(l) => l.into(),
                None => "linear".into(),
            },
        ),
        ("clearance", (!matches!(raw.get("clearance"), Some(Value::Bool(false)))).into()),
        ("limit", limit),
        ("tracks", Value::Array(tracks)),
    ]);
    if matches!(raw.get("stop"), Some(Value::Bool(true))) {
        if matches!(raw.get("stopSets"), Some(Value::Bool(true))) {
            jv::set(&mut out, "stopSets", true.into());
        }
        let pairs: Vec<Value> = jv::arr(raw.get("stopIgnore"))
            .iter()
            .filter(|p| {
                p.as_array().is_some_and(|a| a.len() == 2 && a.iter().all(|q| q.as_str().is_some_and(|s| inst_ids.iter().any(|x| x == s))))
            })
            .take(200)
            .map(|p| {
                let a = jv::arr(Some(p));
                Value::Array(vec![a[0].clone(), a[1].clone()])
            })
            .collect();
        jv::set(&mut out, "stopIgnore", Value::Array(pairs));
    }
    Some(out)
}
