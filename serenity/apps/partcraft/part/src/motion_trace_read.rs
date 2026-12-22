//! motion-trace-read.js — the kept paths of an assembly file (`asm.traces`, 0.14 MW.262; DOM-free): `readTraces(raw, take)`
//! → `{ traces, maxRef }`. A trace whose part or joint is gone is kept; `maxRef` is the highest part or joint number a
//! trace names, so a new part never takes a deleted part's id.

use crate::js;
use crate::jv;
use serde_json::Value;

pub const MAX_TRACES: usize = 50;
pub const MAX_TRACE_POINTS: usize = 5000;

fn fin(v: Option<&Value>) -> Option<f64> {
    jv::finite(v).filter(|x| x.abs() < 1e9)
}

fn vec_n(a: Option<&Value>, n: usize) -> bool {
    a.and_then(Value::as_array).is_some_and(|x| x.len() == n && x.iter().all(|q| fin(Some(q)).is_some()))
}

fn is_ref(v: Option<&Value>, letter: char) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| crate::re::prefixed_id(s, letter))
}

fn key_letters(s: &str, max: usize) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= max && b.iter().all(|c| c.is_ascii_alphabetic())
}

fn law_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 16 && b.iter().all(|c| c.is_ascii_lowercase() || *c == b'-')
}

/// `readTraces(raw, take)` → `(traces, maxRef)`.
pub fn read_traces(
    raw: Option<&Value>,
    take: &mut dyn FnMut(Option<&Value>, char) -> Result<String, String>,
) -> Result<(Vec<Value>, f64), String> {
    let mut traces: Vec<Value> = Vec::new();
    let mut max_ref = 0.0f64;
    let mut seen = |v: Option<&Value>| -> String {
        let id = js::string_of(v);
        let n = js::str_num(id.get(1..).unwrap_or(""));
        max_ref = js::max(max_ref, n);
        id
    };
    let arr = match raw {
        Some(Value::Array(a)) => a,
        _ => return Ok((traces, max_ref)),
    };
    for r in arr.iter().take(MAX_TRACES) {
        let p = r.get("point");
        let s = r.get("study");
        let (Some(p), Some(s)) = (p.filter(|x| jv::truthy(Some(x))), s.filter(|x| jv::truthy(Some(x)))) else { continue };
        if !jv::truthy(Some(r)) || !is_ref(r.get("id"), 't') || !is_ref(p.get("inst"), 'i') || !is_ref(s.get("joint"), 'j') {
            continue;
        }
        let pts = r.get("pts");
        let Some(pts_arr) = pts.and_then(Value::as_array) else { continue };
        if pts_arr.is_empty() || pts_arr.len() > MAX_TRACE_POINTS || !pts_arr.iter().all(|q| vec_n(Some(q), 3)) {
            continue;
        }
        let Some(t_arr) = r.get("t").and_then(Value::as_array) else { continue };
        if t_arr.len() != pts_arr.len() || !t_arr.iter().all(|x| fin(Some(x)).is_some()) {
            continue;
        }
        if ![s.get("from"), s.get("to"), s.get("duration"), s.get("steps")].iter().all(|x| fin(*x).is_some()) {
            continue;
        }
        let rel = if is_ref(r.get("relativeTo"), 'i') { Value::String(seen(r.get("relativeTo"))) } else { Value::Null };
        let id = take(r.get("id"), 't')?;
        let name = match r.get("name").and_then(Value::as_str).filter(|x| !js::trim(x).is_empty()) {
            Some(n) => js::slice16(n, 80),
            None => js::string_of(r.get("id")),
        };
        let mut point = jv::obj(vec![
            ("inst", seen(p.get("inst")).into()),
            ("at", if vec_n(p.get("at"), 3) { Value::Array(jv::arr(p.get("at")).to_vec()) } else { Value::Null }),
        ]);
        if let Some(face) = p.get("face").and_then(Value::as_str)
            && vec_n(p.get("off"), 3)
        {
            jv::set(&mut point, "face", js::slice16(face, 300).into());
            jv::set(&mut point, "off", Value::Array(jv::arr(p.get("off")).to_vec()));
        }
        let mut study = jv::obj(vec![
            ("joint", seen(s.get("joint")).into()),
            (
                "key",
                match s.get("key").and_then(Value::as_str).filter(|k| key_letters(k, 12)) {
                    Some(k) => k.into(),
                    None => Value::Null,
                },
            ),
            ("from", s.get("from").cloned().unwrap_or(Value::Null)),
            ("to", s.get("to").cloned().unwrap_or(Value::Null)),
            ("duration", s.get("duration").cloned().unwrap_or(Value::Null)),
            ("steps", s.get("steps").cloned().unwrap_or(Value::Null)),
            (
                "law",
                match s.get("law").and_then(Value::as_str).filter(|l| law_ok(l)) {
                    Some(l) => l.into(),
                    None => "linear".into(),
                },
            ),
        ]);
        if matches!(s.get("stop"), Some(Value::Bool(true))) {
            jv::set(&mut study, "stop", true.into());
            let vol = fin(s.get("stopVolume")).unwrap_or(0.01);
            jv::set(&mut study, "stopVolume", jv::num(vol));
            let pairs: Vec<Value> = jv::arr(s.get("stopIgnore"))
                .iter()
                .filter(|q| q.as_array().is_some_and(|a| a.len() == 2 && a.iter().all(|x| is_ref(Some(x), 'i'))))
                .take(200)
                .map(|q| {
                    let a = jv::arr(Some(q));
                    Value::Array(vec![a[0].clone(), a[1].clone()])
                })
                .collect();
            jv::set(&mut study, "stopIgnore", Value::Array(pairs));
        }
        let mut tr = jv::obj(vec![("id", id.into()), ("name", name.into()), ("point", point), ("study", study), ("relativeTo", rel)]);
        if vec_n(r.get("frame"), 16) {
            jv::set(&mut tr, "frame", Value::Array(jv::arr(r.get("frame")).to_vec()));
        }
        let pts_out: Vec<Value> = pts_arr
            .iter()
            .map(|q| {
                let a = jv::arr(Some(q));
                Value::Array(vec![
                    a.first().cloned().unwrap_or(Value::Null),
                    a.get(1).cloned().unwrap_or(Value::Null),
                    a.get(2).cloned().unwrap_or(Value::Null),
                ])
            })
            .collect();
        jv::set(&mut tr, "pts", Value::Array(pts_out));
        jv::set(&mut tr, "t", Value::Array(t_arr.clone()));
        if matches!(r.get("hidden"), Some(Value::Bool(true))) {
            jv::set(&mut tr, "hidden", true.into());
        }
        if matches!(r.get("stale"), Some(Value::Bool(true))) {
            jv::set(&mut tr, "stale", true.into());
        }
        traces.push(tr);
    }
    Ok((traces, max_ref))
}
