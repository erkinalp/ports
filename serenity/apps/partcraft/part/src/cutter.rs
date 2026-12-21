//! cutter.js — 0.13 MW.56: the Cutter from outline feature's data. The solid is built in `cutter-mesh.js`.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::readers as rd;
use serde_json::Value;

pub const CUTTER_SIDES: [&str; 3] = ["outside", "inside", "centre"];
pub const CUTTER_BASE: (&str, &str) = ("cutter", "Cutter");
pub const CUTTER_ICONS: (&str, &str) = ("cutter", "scissors");

/// `CUTTER_DEFAULTS.cutter()`.
pub fn cutter_default_pairs() -> Vec<(&'static str, Value)> {
    vec![
        ("sketch", Value::Null),
        ("height", jv::num(15.0)),
        ("wall", jv::num(1.2)),
        ("edge", jv::num(0.4)),
        ("edgeHeight", jv::num(2.0)),
        ("rim", jv::num(4.0)),
        ("rimThick", jv::num(1.5)),
        ("side", "outside".into()),
        ("bridges", jv::obj(vec![("count", jv::num(1.0)), ("width", jv::num(3.0)), ("at", Value::Array(vec![]))])),
    ]
}
pub fn cutter_defaults() -> Value {
    let mut o = jv::obj(vec![]);
    for (k, val) in cutter_default_pairs() {
        jv::set(&mut o, k, val);
    }
    o
}

/// `fieldKey(k)`: edgeHeight → `cutter.field.edge_height`.
pub fn field_key(k: &str) -> String {
    let mut out = String::from("cutter.field.");
    for ch in k.chars() {
        if ch.is_ascii_uppercase() {
            out.push('_');
            out.push(ch.to_ascii_lowercase());
        } else {
            out.push(ch);
        }
    }
    out
}

fn num_range(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}
fn pos(v: Option<&Value>) -> bool {
    jv::finite(v).is_some_and(|x| x > 0.0)
}
fn nv(f: &Value, k: &str) -> f64 {
    jv::as_num(f.get(k)).unwrap_or(f64::NAN)
}
fn blank(v: Option<&Value>) -> bool {
    matches!(v, None | Some(Value::Null))
}

/// `inPoly(pt, poly)`: the even-odd test.
pub fn in_poly(pt: [f64; 2], poly: &[[f64; 2]]) -> bool {
    let mut c = false;
    let n = poly.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[i];
        let b = poly[j];
        if ((a[1] > pt[1]) != (b[1] > pt[1])) && pt[0] < (b[0] - a[0]) * (pt[1] - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

fn area_of(p: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = p.len();
    for i in 0..n {
        let a = p[i];
        let b = p[(i + 1) % n];
        s += a[0] * b[1] - b[0] * a[1];
    }
    s / 2.0
}

fn poly2(v: &Value) -> Vec<[f64; 2]> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let q = p.as_array()?;
                    if q.len() != 2 {
                        return None;
                    }
                    Some([q[0].as_f64()?, q[1].as_f64()?])
                })
                .collect()
        })
        .unwrap_or_default()
}

fn loops2(v: &Value) -> Vec<Vec<[f64; 2]>> {
    jv::arr(Some(v)).iter().map(poly2).collect()
}

/// `nestOf(loops)`: `{ depth, parent }`.
pub fn nest_of(loops: &[Vec<[f64; 2]>]) -> Value {
    let mut depth: Vec<Value> = Vec::new();
    let mut parent: Vec<Value> = Vec::new();
    for (i, l) in loops.iter().enumerate() {
        let holders: Vec<usize> =
            (0..loops.len()).filter(|j| *j != i && !loops[*j].is_empty() && l.first().is_some_and(|p| in_poly(*p, &loops[*j]))).collect();
        depth.push(jv::num(js::f(holders.len())));
        if holders.is_empty() {
            parent.push(jv::num(-1.0));
        } else {
            let mut best = holders[0];
            for &b in &holders[1..] {
                if area_of(&loops[best]).abs() < area_of(&loops[b]).abs() {
                    // keep best
                } else {
                    best = b;
                }
            }
            parent.push(jv::num(js::f(best)));
        }
    }
    jv::obj(vec![("depth", Value::Array(depth)), ("parent", Value::Array(parent))])
}

/// `nearestOn(loops, q)`: `{ li, s, d }` or null.
pub fn nearest_on(loops: &[Vec<[f64; 2]>], q: [f64; 2]) -> Value {
    let mut best: Option<(usize, f64, f64)> = None;
    for (li, l) in loops.iter().enumerate() {
        let mut acc = 0.0;
        let n = l.len();
        for i in 0..n {
            let a = l[i];
            let b = l[(i + 1) % n];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let l2 = dx * dx + dy * dy;
            let len = js::sqrt(l2);
            let u = if l2 > 0.0 { js::max(0.0, js::min(1.0, ((q[0] - a[0]) * dx + (q[1] - a[1]) * dy) / l2)) } else { 0.0 };
            let d = js::hypot2(q[0] - (a[0] + dx * u), q[1] - (a[1] + dy * u));
            if best.is_none_or(|(_, _, bd)| d < bd) {
                best = Some((li, acc + u * len, d));
            }
            acc += len;
        }
    }
    match best {
        Some((li, s, d)) => jv::obj(vec![("li", jv::num(js::f(li))), ("s", jv::num(s)), ("d", jv::num(d))]),
        None => Value::Null,
    }
}

/// `cleanCutter(f)`: fill in what a feature record lacks (no clamping).
pub fn clean_cutter(f: &mut Value) {
    let b = f.get("bridges").filter(|b| jv::truthy(Some(b)) && b.is_object()).cloned().unwrap_or_else(|| jv::obj(vec![]));
    let count = match b.get("count") {
        Some(v) if jv::int(Some(v)).is_some() => v.clone(),
        _ => jv::num(1.0),
    };
    let width = match b.get("width") {
        Some(v) if jv::finite(Some(v)).is_some() => v.clone(),
        _ => jv::num(3.0),
    };
    let at = match b.get("at").and_then(Value::as_array) {
        Some(a) => Value::Array(
            a.iter()
                .filter(|p| p.as_array().is_some_and(|q| q.len() == 2 && q.iter().all(|x| jv::finite(Some(x)).is_some())))
                .map(|p| json2(p))
                .collect(),
        ),
        None => Value::Array(vec![]),
    };
    jv::set(f, "bridges", jv::obj(vec![("count", count), ("width", width), ("at", at)]));
}
fn json2(p: &Value) -> Value {
    let q = p.as_array().map(|a| a.to_vec()).unwrap_or_default();
    Value::Array(q.into_iter().take(2).collect())
}

/// `cutterProblem(f)`: `[message key, values]` or None.
pub fn cutter_problem(f: &Value) -> Option<Value> {
    let arr = |k: &str| Value::Array(vec![Value::from(k)]);
    if !CUTTER_SIDES.contains(&jv::s(f, "side")) {
        return Some(arr("cutter.err.side"));
    }
    let eh = f.get("edgeHeight");
    let eh_ok = eh.and_then(Value::as_f64).is_some_and(|x| x.is_finite() && x >= 0.0);
    if !(pos(f.get("height")) && pos(f.get("wall")) && pos(f.get("edge")) && pos(f.get("rim")) && pos(f.get("rimThick")) && eh_ok) {
        return Some(arr("cutter.err.positive"));
    }
    let b = match f.get("bridges").filter(|b| jv::truthy(Some(b)) && jv::is_obj_like(Some(b))) {
        Some(b) => b,
        None => return Some(arr("cutter.err.bridges")),
    };
    let count = b.get("count").and_then(|c| jv::int(Some(c)));
    let b_ok = count.is_some_and(|c| (0.0..=12.0).contains(&c)) && pos(b.get("width")) && b.get("at").is_some_and(Value::is_array);
    if !b_ok {
        return Some(arr("cutter.err.bridges"));
    }
    let wall = nv(f, "wall");
    let edge = nv(f, "edge");
    if edge > wall {
        return Some(Value::Array(vec![Value::from("cutter.err.edge"), jv::obj(vec![("wall", jv::num(js::prec_num(wall, 6)))])]));
    }
    let height = nv(f, "height");
    if nv(f, "edgeHeight") > height {
        return Some(Value::Array(vec![Value::from("cutter.err.edge_height"), jv::obj(vec![("max", jv::num(js::prec_num(height, 6)))])]));
    }
    None
}

/// `cutterFacts(f, r)`: `{ ring, wall, volume }` (closed-form volume of a round cutter).
pub fn cutter_facts(f: &Value, r: f64) -> Value {
    let band = |a: f64, b: f64| std::f64::consts::PI * (b * b - a * a).abs();
    let side = jv::s(f, "side");
    let ends = |w: f64| -> (f64, f64) {
        if side == "outside" {
            (r, r + w)
        } else if side == "inside" {
            (r - w, r)
        } else {
            (r - w / 2.0, r + w / 2.0)
        }
    };
    let rim = nv(f, "rim");
    let rim_thick = nv(f, "rimThick");
    let (r0, r1) = ends(rim);
    let ring = band(r0, r1) * rim_thick;
    let wall = nv(f, "wall");
    let edge = nv(f, "edge");
    let height = nv(f, "height");
    let edge_height = nv(f, "edgeHeight");
    let (w0, w1) = ends(wall);
    let full = band(w0, w1) * (height - edge_height);
    let (a0, a1) = (band(w0, w1), {
        let (e0, e1) = ends(edge);
        band(e0, e1)
    });
    let (m0, m1) = ends((wall + edge) / 2.0);
    let am = band(m0, m1);
    let taper = edge_height * (a0 + 4.0 * am + a1) / 6.0;
    jv::obj(vec![("ring", jv::num(ring)), ("wall", jv::num(full + taper)), ("volume", jv::num(ring + full + taper))])
}

/// `readCutter(f, g, c)`: one cutter from untrusted file data.
pub fn read_cutter(f: &Value, g: &mut Value, c: &rd::Ctx) -> Result<(), String> {
    let gname = js::string_of(g.get("name"));
    let need = |ok: bool, key: &str| if ok { Ok(()) } else { Err(t(key, &[("name", F::S(gname.clone()))])) };
    for k in ["height", "wall", "edge", "rim", "rimThick"] {
        need(num_range(f.get(k), 1e-6, 1e5), "cutter.file.bad.size")?;
    }
    need(num_range(f.get("edgeHeight"), 0.0, 1e5), "cutter.file.bad.size")?;
    need(CUTTER_SIDES.contains(&jv::s(f, "side")), "cutter.file.bad.side")?;
    let b = f.get("bridges").filter(|b| jv::truthy(Some(b)) && b.is_object());
    let b_ok = b.is_some_and(|b| {
        b.get("count").and_then(|c| jv::int(Some(c))).is_some_and(|c| (0.0..=12.0).contains(&c)) && num_range(b.get("width"), 1e-6, 1e5)
    });
    need(b_ok, "cutter.file.bad.bridges")?;
    let b = b.unwrap_or(&Value::Null);
    let at = b.get("at").and_then(Value::as_array);
    let at_ok = at.is_some_and(|a| {
        a.len() <= 200 && a.iter().all(|p| p.as_array().is_some_and(|q| q.len() == 2 && q.iter().all(|v| num_range(Some(v), -1e9, 1e9))))
    });
    need(at_ok, "cutter.file.bad.bridges")?;
    let _ = c;
    for (k, val) in [
        ("height", f.get("height").cloned().unwrap_or(Value::Null)),
        ("wall", f.get("wall").cloned().unwrap_or(Value::Null)),
        ("edge", f.get("edge").cloned().unwrap_or(Value::Null)),
        ("edgeHeight", f.get("edgeHeight").cloned().unwrap_or(Value::Null)),
        ("rim", f.get("rim").cloned().unwrap_or(Value::Null)),
        ("rimThick", f.get("rimThick").cloned().unwrap_or(Value::Null)),
        ("side", f.get("side").cloned().unwrap_or(Value::Null)),
    ] {
        jv::set(g, k, val);
    }
    let at_copy: Vec<Value> =
        jv::arr(b.get("at")).iter().map(|p| Value::Array(jv::arr(Some(p)).iter().take(2).cloned().collect())).collect();
    jv::set(
        g,
        "bridges",
        jv::obj(vec![
            ("count", b.get("count").cloned().unwrap_or(Value::Null)),
            ("width", b.get("width").cloned().unwrap_or(Value::Null)),
            ("at", Value::Array(at_copy)),
        ]),
    );
    need(cutter_problem(g).is_none(), "cutter.file.bad.size")?;
    Ok(())
}

/// `usesCutter(part)`.
pub fn uses_cutter(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| jv::s(f, "type") == "cutter")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::part::{depends_on, feature_label, features, read_part};
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }
    fn check(bad: &mut Vec<String>, name: &str, v: &Value, want: &str) {
        let got = fnv(&jv::stringify(v));
        if got != want {
            bad.push(format!("{name}: {got} != {want}"));
        }
    }
    fn r9(x: f64) -> f64 {
        js::round(x * 1e9) / 1e9
    }
    fn cd(extra: Value) -> Value {
        let mut o = cutter_defaults();
        if let Some(m) = extra.as_object() {
            for (k, val) in m {
                jv::set(&mut o, k, val.clone());
            }
        }
        o
    }
    fn merged(base: &Value, pairs: Vec<(&str, Value)>) -> Value {
        let mut o = base.clone();
        for (k, v) in pairs {
            jv::set(&mut o, k, v);
        }
        o
    }
    fn sk() -> Value {
        json!({"id": "f1", "type": "sketch", "name": "Sketch1", "plane": {"kind": "base", "name": "front"}, "sketch": crate::sketch::new_sketch()})
    }
    fn read_part_of(feat: Value) -> Value {
        let raw = json!({"format": "partcraft", "version": 2, "name": "P", "features": [sk(), feat]});
        match read_part(&raw) {
            Ok(p) => p,
            Err(e) => json!({"error": e}),
        }
    }
    fn read_feat(feat: Value) -> Value {
        let r = read_part_of(feat);
        if r.get("error").is_some() { r } else { features(&r).get(1).cloned().unwrap_or(Value::Null) }
    }

    #[test]
    fn cutter_matches_the_js_under_node() {
        // the hashes of `node tests/asm_part_cutter_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let fks: Vec<Value> =
            ["height", "edgeHeight", "rimThick", "wall", "edge", "rim"].iter().map(|k| Value::from(field_key(k))).collect();
        check(
            &mut bad,
            "consts",
            &json!({
                "SIDES": CUTTER_SIDES, "BASE": {"cutter": CUTTER_BASE.1}, "ICONS": {"cutter": CUTTER_ICONS.1},
                "DEFAULTS": cutter_defaults(), "LABEL": feature_label("cutter"), "FIELD_KEYS": fks
            }),
            "a366a47b1639443c",
        );
        let sq = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let sq2 = [[2.0, 2.0], [4.0, 2.0], [4.0, 4.0], [2.0, 4.0]];
        let sq3 = [[5.0, 5.0], [7.0, 5.0], [7.0, 7.0], [5.0, 7.0]];
        let lshape = [[0.0, 0.0], [5.0, 0.0], [5.0, 5.0], [0.0, 5.0]];
        let inp = json!([
            in_poly([5.0, 5.0], &sq),
            in_poly([20.0, 5.0], &sq),
            in_poly([-1.0, 5.0], &sq),
            in_poly([0.0, 5.0], &sq),
            in_poly([10.0, 10.0], &sq),
            in_poly([3.0, 3.0], &sq2),
            in_poly([5.0, 5.0], &lshape),
            in_poly([1.0, 1.0], &lshape),
            in_poly([2.0, 2.0], &sq2)
        ]);
        check(&mut bad, "inPoly", &inp, "9912750bca0e6853");
        let loops = |v: &Value| loops2(v);
        let nest = Value::Array(vec![
            nest_of(&loops(&json!([sq, sq2, sq3]))),
            nest_of(&loops(&json!([sq2, sq, sq3]))),
            nest_of(&loops(&json!([sq]))),
            nest_of(&loops(&json!([sq, sq3]))),
            nest_of(&loops(&json!([sq, sq2]))),
            nest_of(&loops(&json!([[0, 0], [2, 0], [2, 2], [0, 2], [1, 1], [2, 0]]))),
        ]);
        check(&mut bad, "nest", &nest, "c98dbb35a59b486d");
        let nr = |r: Value| -> Value {
            if r.is_null() {
                Value::Null
            } else {
                json!({"li": r.get("li").cloned().unwrap_or(Value::Null), "s": r9(jv::n(&r, "s")), "d": r9(jv::n(&r, "d"))})
            }
        };
        let near = Value::Array(vec![
            nr(nearest_on(&[sq.to_vec()], [0.0, 5.0])),
            nr(nearest_on(&[sq.to_vec()], [11.0, 12.0])),
            nr(nearest_on(&[sq.to_vec(), sq2.to_vec()], [3.0, 3.0])),
            nr(nearest_on(&[sq.to_vec(), sq2.to_vec()], [4.5, 3.0])),
            nr(nearest_on(&[sq.to_vec(), sq2.to_vec()], [-5.0, 20.0])),
            nr(nearest_on(&[lshape.to_vec()], [2.5, 2.5])),
            nr(nearest_on(&[], [0.0, 0.0])),
            nr(nearest_on(&[vec![[0.0, 0.0], [0.0, 0.0]]], [3.0, 4.0])),
        ]);
        check(&mut bad, "nearest", &near, "835e0eaadcd14278");
        let clean_cases: Vec<Value> = [
            json!({}),
            json!({"bridges": null}),
            json!({"bridges": {"count": 2, "width": 4, "at": [[1, 2], [3, 4]]}}),
            json!({"bridges": {"count": 1.5, "width": -2, "at": [[1, 2], ["a", 1], [1, 2, 3], [5, 6]]}}),
            json!({"bridges": []}),
            json!({"bridges": {"count": 0, "width": 3, "at": []}}),
            json!({"bridges": {"count": 99, "width": null, "at": null}}),
        ]
        .into_iter()
        .map(|f| {
            let mut x = f;
            clean_cutter(&mut x);
            json!({"bridges": x.get("bridges").cloned().unwrap_or(Value::Null)})
        })
        .collect();
        check(&mut bad, "clean", &Value::Array(clean_cases), "ffbe190bfc2f2eed");
        let probs: Vec<Value> = [
            cd(json!({})),
            cd(json!({"side": "x"})),
            cd(json!({"height": 0})),
            cd(json!({"wall": 0})),
            cd(json!({"edge": 0})),
            cd(json!({"rim": 0})),
            cd(json!({"rimThick": 0})),
            cd(json!({"edgeHeight": -1})),
            cd(json!({"edgeHeight": null})),
            cd(json!({"bridges": null})),
            cd(json!({"bridges": {"count": 1.5, "width": 3, "at": []}})),
            cd(json!({"bridges": {"count": 13, "width": 3, "at": []}})),
            cd(json!({"bridges": {"count": 1, "width": 0, "at": []}})),
            cd(json!({"bridges": {"count": 1, "width": 3, "at": null}})),
            cd(json!({"edge": 2, "wall": 1})),
            cd(json!({"edge": 1.2345678, "wall": 1.2345678})),
            cd(json!({"edgeHeight": 20, "height": 15})),
            cd(json!({"side": "inside", "edgeHeight": 15})),
            cd(json!({"side": "centre", "edge": 1.2})),
            cd(json!({"bridges": {"count": 0, "width": 0.5, "at": []}})),
            cd(json!({"bridges": {"count": 12, "width": 0.5, "at": [[1, 2]]}})),
        ]
        .into_iter()
        .map(|f| cutter_problem(&f).unwrap_or(Value::Null))
        .collect();
        check(&mut bad, "problems", &Value::Array(probs), "4f4a2c0ca9f3ee86");
        let fact_cases: Vec<(Value, f64)> = vec![
            (cd(json!({})), 10.0),
            (cd(json!({"side": "inside"})), 10.0),
            (cd(json!({"side": "centre"})), 10.0),
            (cd(json!({"edgeHeight": 0})), 5.0),
            (cd(json!({"height": 15, "wall": 2, "edge": 0.5, "edgeHeight": 3, "rim": 5, "rimThick": 1, "side": "inside"})), 20.5),
            (cd(json!({"height": 8, "wall": 1.5, "edge": 1.5, "edgeHeight": 8, "rim": 2, "rimThick": 0.8, "side": "centre"})), 3.0),
            (cd(json!({"height": 10, "wall": 0.4, "edge": 0.1, "edgeHeight": 1, "rim": 1, "rimThick": 0.2, "side": "outside"})), 0.5),
        ];
        let facts: Vec<Value> = fact_cases
            .iter()
            .map(|(f, r)| {
                let x = cutter_facts(f, *r);
                json!({"ring": r9(jv::n(&x, "ring")), "wall": r9(jv::n(&x, "wall")), "volume": r9(jv::n(&x, "volume"))})
            })
            .collect();
        check(&mut bad, "facts", &Value::Array(facts), "62cda4a3fbb6d2e2");
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn cutter_reader_matches_the_js_under_node() {
        let mut bad: Vec<String> = Vec::new();
        let cbase = json!({"id": "f2", "type": "cutter", "name": "Cutter1", "sketch": "f1", "height": 15, "wall": 1.2, "edge": 0.4, "edgeHeight": 2, "rim": 4, "rimThick": 1.5, "side": "outside", "bridges": {"count": 1, "width": 3, "at": []}});
        let no_sketch = {
            let mut c = cbase.clone();
            jv::del(&mut c, "sketch");
            c
        };
        let cases: Vec<Value> = vec![
            cbase.clone(),
            merged(&cbase, vec![("side", "inside".into()), ("bridges", json!({"count": 2, "width": 4, "at": [[1, 2], [3, 4]]}))]),
            merged(
                &cbase,
                vec![
                    ("side", "centre".into()),
                    ("height", jv::num(20.0)),
                    ("wall", jv::num(2.0)),
                    ("edge", jv::num(0.5)),
                    ("edgeHeight", jv::num(3.0)),
                    ("rim", jv::num(5.0)),
                    ("rimThick", jv::num(1.0)),
                ],
            ),
            merged(&cbase, vec![("bridges", json!({"count": 0, "width": 0.5, "at": []}))]),
            merged(&cbase, vec![("sketch", "f9".into())]),
            merged(&cbase, vec![("sketch", Value::Null)]),
            no_sketch,
            merged(&cbase, vec![("height", jv::num(0.0))]),
            merged(&cbase, vec![("height", jv::num(100001.0))]),
            merged(&cbase, vec![("wall", jv::num(0.0000001))]),
            merged(&cbase, vec![("edge", jv::num(0.0))]),
            merged(&cbase, vec![("rim", jv::num(0.0))]),
            merged(&cbase, vec![("rimThick", jv::num(0.0))]),
            merged(&cbase, vec![("edgeHeight", jv::num(-1.0))]),
            merged(&cbase, vec![("edgeHeight", jv::num(100001.0))]),
            merged(&cbase, vec![("edgeHeight", Value::Null)]),
            merged(&cbase, vec![("side", "bad".into())]),
            merged(&cbase, vec![("side", Value::Null)]),
            merged(&cbase, vec![("bridges", Value::Null)]),
            {
                let mut c = cbase.clone();
                jv::del(&mut c, "bridges");
                c
            },
            merged(&cbase, vec![("bridges", json!({"count": 1.5, "width": 3, "at": []}))]),
            merged(&cbase, vec![("bridges", json!({"count": 13, "width": 3, "at": []}))]),
            merged(&cbase, vec![("bridges", json!({"count": 1, "width": 0, "at": []}))]),
            merged(&cbase, vec![("bridges", json!({"count": 1, "width": 3, "at": null}))]),
            merged(&cbase, vec![("bridges", json!({"count": 1, "width": 3, "at": [[1, 2, 3]]}))]),
            merged(&cbase, vec![("bridges", json!({"count": 1, "width": 3, "at": [[1000000001.0, 0]]}))]),
            merged(&cbase, vec![("bridges", json!({"count": 1, "width": 3, "at": [["1", 0]]}))]),
            merged(&cbase, vec![("bridges", json!({"count": 1, "width": 3, "at": vec![[0, 0]; 201]}))]),
            merged(&cbase, vec![("edge", jv::num(2.0)), ("wall", jv::num(1.0))]),
            merged(&cbase, vec![("edgeHeight", jv::num(20.0)), ("height", jv::num(15.0))]),
        ];
        let rr: Vec<Value> = cases.into_iter().map(read_feat).collect();
        check(&mut bad, "read", &Value::Array(rr), "15567ae3a533b7d0");
        check(
            &mut bad,
            "uses",
            &json!([uses_cutter(&json!({"features": [cbase]})), uses_cutter(&json!({"features": []}))]),
            "c5ebd42cb61edce8",
        );
        let p = read_part_of(cbase);
        check(&mut bad, "deps", &json!(depends_on(features(&p).get(1).unwrap_or(&Value::Null))), "6cc63ce74ebe036c");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
