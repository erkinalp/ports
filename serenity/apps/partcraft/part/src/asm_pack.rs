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

/// The packing solver's post-processing (`summarize`, `violations`, `movePlaced` of `asm-pack3d.js`) over the placed
/// records: `{ box, gap, wall?, cell, placed: [{ id, copy, rot, lo, hi, size, volume, turn? }] }`.
/// The voxel packer itself (`Packer::place`, the turnings, the points and cells) is still open.
pub fn summarize(pk: &Value, not_fitted: &[Value]) -> Value {
    let mut placed: Vec<Value> = Vec::new();
    let mut height = 0.0f64;
    let mut vol = 0.0f64;
    for r in jv::arr(pk.get("placed")) {
        let lo = jv::arr(r.get("lo"));
        let size = jv::arr(r.get("size"));
        let pos: Vec<Value> = lo.to_vec();
        let sz: Vec<Value> = size.to_vec();
        let mut o = jv::obj(vec![
            ("id", r.get("id").cloned().unwrap_or(Value::Null)),
            ("copy", r.get("copy").cloned().unwrap_or(Value::Null)),
            ("rot", r.get("rot").cloned().unwrap_or(Value::Null)),
            ("pos", Value::Array(pos)),
            ("size", Value::Array(sz)),
        ]);
        if let Some(t) = r.get("turn") {
            jv::set(&mut o, "turn", t.clone());
        }
        if let (Some(h), Some(sz)) = (lo.get(2).and_then(Value::as_f64), size.get(2).and_then(Value::as_f64)) {
            height = height.max(h + sz);
        }
        vol += jv::n(r, "volume");
        placed.push(o);
    }
    let b = jv::arr(pk.get("box"));
    let box_vol = b.first().and_then(Value::as_f64).unwrap_or(0.0)
        * b.get(1).and_then(Value::as_f64).unwrap_or(0.0)
        * b.get(2).and_then(Value::as_f64).unwrap_or(0.0);
    jv::obj(vec![
        ("placed", Value::Array(placed)),
        ("notFitted", Value::Array(not_fitted.to_vec())),
        ("height", jv::num(height)),
        ("volume", jv::num(vol)),
        ("filled", jv::num(if box_vol > 0.0 { vol / box_vol } else { 0.0 })),
        ("box", Value::Array(b.to_vec())),
        ("gap", jv::num(jv::n(pk, "gap"))),
        ("cell", jv::num(jv::n(pk, "cell"))),
        ("packer", pk.clone()),
    ])
}

/// `violations(pk)`: the placements outside the box (the wall gap) or nearer than the gap to another (box gap test).
pub fn violations(pk: &Value) -> Vec<usize> {
    const EPS: f64 = 1e-7;
    let g = jv::n(pk, "gap");
    let wall = pk.get("wall").and_then(Value::as_f64).unwrap_or(g);
    let b = jv::arr(pk.get("box"));
    let placed = jv::arr(pk.get("placed"));
    let mut bad: Vec<usize> = Vec::new();
    for (i, r) in placed.iter().enumerate() {
        let lo = jv::arr(r.get("lo"));
        let hi = jv::arr(r.get("hi"));
        for k in 0..3 {
            let l = lo.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            let h = hi.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            let bk = b.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            if l < wall - EPS || h > bk - wall + EPS {
                bad.push(i);
                break;
            }
        }
    }
    for i in 0..placed.len() {
        for j in i + 1..placed.len() {
            let (a, c) = (&placed[i], &placed[j]);
            let (al, ah, cl, ch) = (jv::arr(a.get("lo")), jv::arr(a.get("hi")), jv::arr(c.get("lo")), jv::arr(c.get("hi")));
            let sep = (0..3).any(|k| {
                let v = |x: &[Value], idx: usize| x.get(idx).and_then(Value::as_f64).unwrap_or(0.0);
                v(ah, k) <= v(cl, k) - g + EPS || v(ch, k) <= v(al, k) - g + EPS
            });
            if !sep {
                bad.push(i);
                bad.push(j);
            }
        }
    }
    bad.sort_unstable();
    bad.dedup();
    bad
}

/// `movePlaced(pk, i, { lo, rot })`: by hand, optionally to another turning (a rotation index, or −1 for the next);
/// the gap is not forced. The turning's new size is not recomputed here (the turn meshes are the packer's).
pub fn move_placed(pk: &mut Value, i: usize, lo: Option<[f64; 3]>, rot: Option<i64>) -> Option<Value> {
    let placed = pk.get_mut("placed").and_then(Value::as_array_mut)?;
    let r = placed.get_mut(i)?;
    if let Some(rot) = rot {
        let cur = jv::as_num(r.get("rot")).unwrap_or(0.0) as i64;
        let nr = if rot < 0 { (cur + 1) % 24.max(1) } else { rot };
        jv::set(r, "rot", jv::num(nr as f64));
    }
    if let Some(lo) = lo {
        let size: Vec<f64> = jv::arr(r.get("size")).iter().filter_map(Value::as_f64).collect();
        jv::set(r, "lo", jv::nums(&lo));
        if size.len() == 3 {
            jv::set(r, "hi", jv::nums(&[lo[0] + size[0], lo[1] + size[1], lo[2] + size[2]]));
        }
    }
    Some(r.clone())
}

#[test]
fn pack_summary_violations_and_move_follow_the_js() {
    let mut pk = serde_json::json!({"box":[100,100,100],"gap":2,"wall":2,"cell":10,"placed":[
        {"id":"p1","copy":1,"rot":0,"lo":[2,2,2],"hi":[12,12,12],"size":[10,10,10],"volume":1000.0,"turn":{"pos":1}},
        {"id":"p1","copy":2,"rot":0,"lo":[12,2,2],"hi":[22,12,12],"size":[10,10,10],"volume":1000.0},
        {"id":"p1","copy":3,"rot":0,"lo":[90,2,2],"hi":[100,12,12],"size":[10,10,10],"volume":1000.0}
    ]});
    let out = summarize(&pk, &[serde_json::json!({"id":"p2","copy":1,"reason":"full"})]);
    assert_eq!(jv::arr(out.get("placed")).len(), 3);
    assert_eq!(jv::n(&out, "volume"), 3000.0);
    assert!((jv::n(&out, "filled") - 0.003).abs() < 1e-12);
    assert_eq!(jv::n(&out, "height"), 12.0);
    assert_eq!(
        out.get("placed").and_then(|p| p.get(0)).and_then(|p| p.get("turn")).and_then(|t| t.get("pos")).and_then(Value::as_f64),
        Some(1.0)
    );
    // the second is nearer than the gap to the first; the third is inside the wall
    assert_eq!(violations(&pk), vec![0, 1, 2]);
    let moved = move_placed(&mut pk, 1, Some([30.0, 30.0, 30.0]), Some(5)).unwrap_or(Value::Null);
    assert_eq!(jv::n(&moved, "rot"), 5.0);
    assert_eq!(jv::arr(moved.get("hi")).get(0).and_then(Value::as_f64), Some(40.0));
    assert_eq!(violations(&pk), vec![2]);
}
