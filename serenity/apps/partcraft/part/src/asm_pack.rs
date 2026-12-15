//! asm-pack3d.js — the arrangement of an assembly's parts in a box (`asm.pack`; no file version change): the box, gap,
//! turn modes, per-part counts, the fill part and the placed copies. Only the data reader here; the packing solver stays open.

use crate::jv;
use serde_json::Value;
use std::collections::HashSet;

pub const TURN_MODES: [&str; 3] = ["none", "up", "all"];

fn fin(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    jv::as_num(v).filter(|x| x.is_finite() && *x >= lo && *x <= hi)
}

/// `PACK_DEFAULTS()`.
pub fn pack_defaults() -> Value {
    jv::obj(vec![
        ("box", jv::nums(&[200.0, 200.0, 200.0])),
        ("gap", jv::num(2.0)),
        ("turn", "all".into()),
        ("counts", jv::obj(vec![])),
        ("fill", "".into()),
        ("placed", Value::Array(Vec::new())),
    ])
}

/// `readPack(raw, partIds)`: the arrangement from an untrusted file, cleaned (defaults when nothing is given).
pub fn read_pack(raw: Option<&Value>, part_ids: Option<&HashSet<String>>) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    let mut o = pack_defaults();
    if let Some(b) = raw.get("box").and_then(Value::as_array)
        && b.len() == 3
        && b.iter().all(|v| fin(Some(v), 1.0, 5000.0).is_some())
    {
        jv::set(&mut o, "box", Value::Array(b.clone()));
    }
    if let Some(g) = fin(raw.get("gap"), 0.0, 500.0) {
        jv::set(&mut o, "gap", jv::num(g));
    }
    if let Some(tr) = raw.get("turn").and_then(Value::as_str).filter(|t| TURN_MODES.contains(t)) {
        jv::set(&mut o, "turn", tr.into());
    }
    let pid_ok = |id: &str| id.strip_prefix('p').is_some_and(|n| (1..=9).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()));
    let allowed = |id: &str| part_ids.is_none_or(|ids| ids.contains(id));
    if let Some(counts) = raw.get("counts").and_then(Value::as_object) {
        let mut out = jv::Obj::new();
        for (k, v) in counts.iter().take(2000) {
            if pid_ok(k)
                && allowed(k)
                && let Some(n) = v.as_f64().filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n <= 10000.0)
            {
                out.insert(k.clone(), jv::num(n));
            }
        }
        jv::set(&mut o, "counts", Value::Object(out));
    }
    if let Some(f) = raw.get("fill").and_then(Value::as_str).filter(|f| pid_ok(f) && allowed(f)) {
        jv::set(&mut o, "fill", f.into());
    }
    let mut placed: Vec<Value> = Vec::new();
    for e in jv::arr(raw.get("placed")).iter().take(20000) {
        if !e.is_object() {
            continue;
        }
        let id = jv::s(e, "id");
        if !pid_ok(id) || !allowed(id) {
            continue;
        }
        let copy = jv::as_num(e.get("copy")).filter(|x| x.fract() == 0.0 && *x >= 1.0);
        let rot = jv::as_num(e.get("rot")).filter(|x| x.fract() == 0.0 && *x >= 0.0 && *x <= 23.0);
        let pos = e.get("pos").and_then(Value::as_array).filter(|a| a.len() == 3 && a.iter().all(|x| fin(Some(x), -1e5, 1e5).is_some()));
        let (Some(copy), Some(rot), Some(pos)) = (copy, rot, pos) else { continue };
        placed.push(jv::obj(vec![("id", id.into()), ("copy", jv::num(copy)), ("rot", jv::num(rot)), ("pos", Value::Array(pos.clone()))]));
    }
    jv::set(&mut o, "placed", Value::Array(placed));
    Some(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pack_settings_read_like_the_js() {
        assert_eq!(pack_defaults(), json!({"box":[200.0,200.0,200.0],"gap":2.0,"turn":"all","counts":{},"fill":"","placed":[]}));
        let mut ids: HashSet<String> = HashSet::new();
        ids.insert("p1".into());
        let raw = json!({
            "box":[180,180,120],"gap":1.5,"turn":"up","counts":{"p1":3,"p2":4,"p9":1,"p1x":2},"fill":"p1",
            "placed":[
                {"id":"p1","copy":2,"rot":5,"pos":[1,2,3]},
                {"id":"p1","copy":0,"rot":5,"pos":[1,2,3]},
                {"id":"p1","copy":1,"rot":24,"pos":[1,2,3]},
                {"id":"p1","copy":1,"rot":1,"pos":[1,2]},
                {"id":"p2","copy":1,"rot":1,"pos":[1,2,3]}
            ]
        });
        let got = read_pack(Some(&raw), Some(&ids)).unwrap_or(Value::Null);
        assert_eq!(jv::arr(got.get("box")).len(), 3);
        assert_eq!(jv::n(&got, "gap"), 1.5);
        assert_eq!(jv::s(&got, "turn"), "up");
        assert_eq!(got.get("counts"), Some(&json!({"p1":3.0})));
        assert_eq!(jv::s(&got, "fill"), "p1");
        assert_eq!(jv::arr(got.get("placed")).len(), 1);
        assert_eq!(jv::arr(got.get("placed")).get(0).and_then(|p| p.get("copy")).and_then(Value::as_f64), Some(2.0));
        // invalid boxes and turns fall back to the defaults; a non-object is none
        let got = read_pack(Some(&json!({"box":[1,1],"turn":"sideways"})), None).unwrap_or(Value::Null);
        assert_eq!(jv::arr(got.get("box")), &[jv::num(200.0), jv::num(200.0), jv::num(200.0)]);
        assert_eq!(jv::s(&got, "turn"), "all");
        assert!(read_pack(Some(&json!("x")), None).is_none());
    }
}
