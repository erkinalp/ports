//! kerfbend.js — 0.14 MW.184: the Kerf bend feature's data and its numbers. The solids are built by the mesh kernel
//! (`kerfbend-mesh.js`); `bent_triangles` is the view-only bent picture.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::readers as rd;
use serde_json::Value;

pub const KERF_KINDS: [&str; 2] = ["saw", "slots"];
pub const KERF_SIZE_BY: [&str; 2] = ["radius", "length"];
pub const MAX_CUTS: usize = 500;
pub const MAX_SLOTS: usize = 3000;
/// A land (the wood between two saw cuts) under this many mm is warned about.
pub const THIN_LAND: f64 = 1.0;
pub const KERFBEND_BASE: (&str, &str) = ("kerfbend", "KerfBend");

fn fin(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}
fn short(v: f64) -> f64 {
    js::prec_num(v, 6)
}
fn num(v: &Value, k: &str) -> f64 {
    jv::as_num(v.get(k)).unwrap_or(f64::NAN)
}

/// `KERFBEND_DEFAULTS.kerfbend()`.
pub fn kerfbend_default_pairs() -> Vec<(&'static str, Value)> {
    vec![
        ("faces", Value::Array(vec![])),
        ("edge", Value::Null),
        ("across", false.into()),
        ("flip", false.into()),
        ("kind", "saw".into()),
        ("start", Value::Null),
        ("bendAngle", jv::num(90.0)),
        ("sizeBy", "radius".into()),
        ("radius", jv::num(80.0)),
        ("length", jv::num(100.0)),
        ("kerf", jv::num(3.0)),
        ("skin", jv::num(1.5)),
        ("slotLength", jv::num(40.0)),
        ("gap", jv::num(5.0)),
        ("rowSpacing", jv::num(5.0)),
        ("slotKerf", jv::num(0.2)),
    ]
}
pub fn kerfbend_defaults() -> Value {
    let mut o = jv::obj(vec![]);
    for (k, val) in kerfbend_default_pairs() {
        jv::set(&mut o, k, val);
    }
    o
}

/// `kerfbendProblem(f)`: `[message key, values]` as the JS array, or None.
pub fn kerfbend_problem(f: &Value) -> Option<Value> {
    let kind = jv::s(f, "kind");
    let arr = |k: &str| Value::Array(vec![Value::from(k)]);
    if !KERF_KINDS.contains(&kind) {
        return Some(arr("kerfbend.err.kind"));
    }
    let start = f.get("start");
    if !(start.is_none_or(Value::is_null) || fin(start, 0.0, 1e5)) {
        return Some(arr("kerfbend.err.start"));
    }
    if !fin(f.get("bendAngle"), 1e-6, 360.0) {
        return Some(arr("kerfbend.err.angle"));
    }
    if kind == "saw" {
        if !KERF_SIZE_BY.contains(&jv::s(f, "sizeBy")) {
            return Some(arr("kerfbend.err.kind"));
        }
        if !fin(f.get("kerf"), 1e-6, 1e4) {
            return Some(arr("kerfbend.err.kerf"));
        }
        if !fin(f.get("skin"), 1e-6, 1e4) {
            return Some(arr("kerfbend.err.skin_positive"));
        }
        let ok = if jv::s(f, "sizeBy") == "radius" { fin(f.get("radius"), 1e-6, 1e6) } else { fin(f.get("length"), 1e-6, 1e5) };
        if !ok {
            return Some(arr("kerfbend.err.positive"));
        }
    } else {
        if !fin(f.get("slotKerf"), 1e-6, 1e4) {
            return Some(arr("kerfbend.err.kerf"));
        }
        if !["length", "slotLength", "gap", "rowSpacing"].iter().all(|k| fin(f.get(*k), 1e-6, 1e5)) {
            return Some(arr("kerfbend.err.positive"));
        }
        let sk = num(f, "slotKerf");
        if !(num(f, "rowSpacing") > sk) {
            return Some(Value::Array(vec![Value::from("kerfbend.err.rows_touch"), jv::obj(vec![("kerf", jv::num(short(sk)))])]));
        }
        if !(num(f, "length") >= sk) {
            return Some(Value::Array(vec![Value::from("kerfbend.err.zone_narrow"), jv::obj(vec![("kerf", jv::num(short(sk)))])]));
        }
    }
    None
}

/// `sawNumbers(f, thickness)` → `{ error: [key, values] }` or the numbers.
pub fn saw_numbers(f: &Value, thickness: f64) -> Value {
    let err = |e: Value| jv::obj(vec![("error", e)]);
    if let Some(prob) = kerfbend_problem(f) {
        return err(prob);
    }
    let skin = num(f, "skin");
    if !(skin < thickness) {
        return err(Value::Array(vec![
            Value::from("kerfbend.err.skin_thick"),
            jv::obj(vec![("skin", jv::num(short(skin))), ("t", jv::num(short(thickness)))]),
        ]));
    }
    let depth = thickness - skin;
    let kerf = num(f, "kerf");
    let per = 2.0 * js::atan(kerf / (2.0 * depth));
    let a = num(f, "bendAngle") * std::f64::consts::PI / 180.0;
    let cuts = js::max(1.0, (a / per - 1e-9).ceil());
    if cuts > js::f(MAX_CUTS) {
        return err(Value::Array(vec![
            Value::from("kerfbend.err.too_many_cuts"),
            jv::obj(vec![("n", jv::num(cuts)), ("max", jv::num(js::f(MAX_CUTS)))]),
        ]));
    }
    let neutral = depth + skin / 2.0;
    let length = if jv::s(f, "sizeBy") == "radius" { (num(f, "radius") + neutral) * a } else { num(f, "length") };
    let radius = if jv::s(f, "sizeBy") == "radius" { num(f, "radius") } else { length / a - neutral };
    let spacing = length / cuts;
    let min_radius = cuts * kerf / a - neutral;
    if !(radius > 0.0) {
        return err(Value::Array(vec![
            Value::from("kerfbend.err.length_short"),
            jv::obj(vec![("len", jv::num(short(length))), ("min", jv::num(short(neutral * a)))]),
        ]));
    }
    if !(spacing > kerf * (1.0 + 1e-9)) {
        return err(Value::Array(vec![
            Value::from("kerfbend.err.radius_small"),
            jv::obj(vec![("radius", jv::num(short(radius))), ("min", jv::num(short(js::max(0.0, min_radius))))]),
        ]));
    }
    let land = spacing - kerf;
    jv::obj(vec![
        ("depth", jv::num(depth)),
        ("perCut", jv::num(per * 180.0 / std::f64::consts::PI)),
        ("cuts", jv::num(cuts)),
        ("length", jv::num(length)),
        ("radius", jv::num(radius)),
        ("spacing", jv::num(spacing)),
        ("land", jv::num(land)),
        ("minRadius", jv::num(min_radius)),
        ("thin", (land < THIN_LAND).into()),
    ])
}

/// `sawCenters(n)`: where the saw cuts' centres are along the zone.
pub fn saw_centers(n: &Value) -> Vec<f64> {
    let cuts = num(n, "cuts");
    let spacing = num(n, "spacing");
    let count = if cuts.is_finite() && cuts > 0.0 { cuts as usize } else { 0 };
    (0..count).map(|i| (i as f64 + 0.5) * spacing).collect()
}

/// `slotLayout(f, vmin, vmax)`: `{ rows, slots, tooMany }`.
pub fn slot_layout(f: &Value, vmin: f64, vmax: f64) -> Value {
    let length = num(f, "length");
    let slot_kerf = num(f, "slotKerf");
    let row_spacing = num(f, "rowSpacing");
    let slot_length = num(f, "slotLength");
    let gap = num(f, "gap");
    let n_rows = ((length - slot_kerf) / row_spacing + 1e-9).floor() + 1.0;
    let first = (length - (n_rows - 1.0) * row_spacing) / 2.0;
    let pitch = slot_length + gap;
    let mid = (vmin + vmax) / 2.0;
    let lo = vmin + gap;
    let hi = vmax - gap;
    let mut rows: Vec<Value> = Vec::new();
    let mut slots: Vec<Value> = Vec::new();
    if n_rows * ((vmax - vmin) / pitch + 2.0) > 4.0 * js::f(MAX_SLOTS) {
        return jv::obj(vec![("rows", Value::Array(vec![])), ("slots", Value::Array(vec![])), ("tooMany", true.into())]);
    }
    let nr = if n_rows.is_finite() && n_rows > 0.0 { n_rows as i64 } else { 0 };
    for j in 0..nr {
        let s = first + j as f64 * row_spacing;
        rows.push(jv::num(s));
        let c0 = mid + if j % 2 != 0 { pitch / 2.0 } else { 0.0 };
        let i0 = ((vmin - c0) / pitch).floor() as i64 - 1;
        let i1 = ((vmax - c0) / pitch).ceil() as i64 + 1;
        for i in i0..=i1 {
            let c = c0 + i as f64 * pitch;
            let v0 = js::max(lo, c - slot_length / 2.0);
            let v1 = js::min(hi, c + slot_length / 2.0);
            if v1 - v0 >= js::max(slot_kerf, 1e-6) {
                slots.push(Value::Array(vec![jv::num(j as f64), jv::num(s), jv::num(v0), jv::num(v1)]));
            }
        }
    }
    let too_many = slots.len() > MAX_SLOTS;
    jv::obj(vec![("rows", Value::Array(rows)), ("slots", Value::Array(slots)), ("tooMany", too_many.into())])
}

/// `wrapPoint(s, h, { length, angle, radius })` → `[s', h']` (the bent picture).
pub fn wrap_point(s: f64, h: f64, length: f64, angle: f64, radius: f64) -> [f64; 2] {
    if s <= 0.0 {
        return [s, h];
    }
    let phi = js::min(s, length) / length * angle;
    let r = radius - h;
    let past = js::max(0.0, s - length);
    [r * js::sin(phi) + past * js::cos(angle), radius - r * js::cos(phi) + past * js::sin(angle)]
}

/// `bentTriangles(mesh, B, steps)`: the triangles as one flat list of corners, split along the zone and wrapped.
pub fn bent_triangles(mesh: &Value, b: &Value, steps: usize) -> Vec<f64> {
    let arr3 = |k: &str| -> [f64; 3] {
        let a = jv::arr(b.get(k));
        [
            a.first().and_then(Value::as_f64).unwrap_or(0.0),
            a.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            a.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ]
    };
    let o = arr3("o");
    let u = arr3("u");
    let n = arr3("n");
    let vv = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]];
    let length = jv::n(b, "length");
    let angle = jv::n(b, "angle");
    let radius = jv::n(b, "radius");
    let p: Vec<f64> = jv::arr(mesh.get("positions")).iter().map(|x| jv::as_num(Some(x)).unwrap_or(0.0)).collect();
    let idx: Vec<usize> = jv::arr(mesh.get("indices")).iter().filter_map(|x| jv::as_num(Some(x))).map(|x| x as usize).collect();
    let mut out: Vec<f64> = Vec::new();
    let local = |i: usize| -> [f64; 3] {
        let x = p.get(i * 3).copied().unwrap_or(0.0) - o[0];
        let y = p.get(i * 3 + 1).copied().unwrap_or(0.0) - o[1];
        let z = p.get(i * 3 + 2).copied().unwrap_or(0.0) - o[2];
        [x * u[0] + y * u[1] + z * u[2], x * n[0] + y * n[1] + z * n[2], x * vv[0] + y * vv[1] + z * vv[2]]
    };
    let mut emit = |q: [f64; 3]| {
        let [s, h] = wrap_point(q[0], q[1], length, angle, radius);
        out.push(o[0] + s * u[0] + h * n[0] + q[2] * vv[0]);
        out.push(o[1] + s * u[1] + h * n[1] + q[2] * vv[1]);
        out.push(o[2] + s * u[2] + h * n[2] + q[2] * vv[2]);
    };
    let cuts: Vec<f64> = (0..=steps).map(|k| length * k as f64 / steps as f64).collect();
    let clip = |poly: &[[f64; 3]], at: f64, sign: f64| -> Vec<[f64; 3]> {
        let mut res: Vec<[f64; 3]> = Vec::new();
        let n = poly.len();
        for i in 0..n {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            let da = sign * (a[0] - at);
            let db = sign * (b[0] - at);
            if da >= 0.0 {
                res.push(a);
            }
            if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
                let k = da / (da - db);
                res.push([a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]);
            }
        }
        res
    };
    let mut fan = |poly: &[[f64; 3]]| {
        let n = poly.len();
        if n < 3 {
            return;
        }
        for i in 1..n - 1 {
            emit(poly[0]);
            emit(poly[i]);
            emit(poly[i + 1]);
        }
    };
    let mut ti = 0;
    while ti + 2 < idx.len() {
        let mut rest = vec![local(idx[ti]), local(idx[ti + 1]), local(idx[ti + 2])];
        let lo = js::min_of([rest[0][0], rest[1][0], rest[2][0]]);
        let hi = js::max_of([rest[0][0], rest[1][0], rest[2][0]]);
        for &c in &cuts {
            if c <= lo {
                continue;
            }
            if c >= hi {
                break;
            }
            let below = clip(&rest, c, -1.0);
            if below.len() >= 3 {
                fan(&below);
            }
            rest = clip(&rest, c, 1.0);
        }
        if rest.len() >= 3 {
            fan(&rest);
        }
        ti += 3;
    }
    out
}

/// `readKerfbend(f, g, c, R)`: one Kerf bend from untrusted file data.
pub fn read_kerfbend(f: &Value, g: &mut Value, c: &rd::Ctx) -> Result<(), String> {
    let gname = js::string_of(g.get("name"));
    let bad = |key: &str| t(key, &[("name", F::S(gname.clone()))]);
    let faces = f.get("faces").and_then(Value::as_array);
    if !faces.is_some_and(|a| a.len() == 1) {
        return Err(bad("kerfbend.file.bad"));
    }
    let mut fout: Vec<Value> = Vec::new();
    for r in jv::arr(f.get("faces")) {
        fout.push(rd::face_ref(Some(r), c)?);
    }
    jv::set(g, "faces", Value::Array(fout));
    let edge = match f.get("edge") {
        None | Some(Value::Null) => Value::Null,
        Some(e) => rd::edge_ref(Some(e), c)?,
    };
    jv::set(g, "edge", edge);
    jv::set(g, "across", (f.get("across") == Some(&Value::Bool(true))).into());
    jv::set(g, "flip", (f.get("flip") == Some(&Value::Bool(true))).into());
    let d = kerfbend_defaults();
    for k in ["kind", "start", "bendAngle", "sizeBy", "radius", "length", "kerf", "skin", "slotLength", "gap", "rowSpacing", "slotKerf"] {
        let val = f.get(k).cloned().unwrap_or_else(|| d.get(k).cloned().unwrap_or(Value::Null));
        jv::set(g, k, val);
    }
    let fin_g = |k: &str| fin(g.get(k), 0.0, 1e6);
    let ok = KERF_SIZE_BY.contains(&jv::s(g, "sizeBy"))
        && ["radius", "length", "kerf", "skin", "slotLength", "gap", "rowSpacing", "slotKerf"].iter().all(|k| fin_g(k));
    if !ok {
        return Err(bad("kerfbend.file.bad"));
    }
    if kerfbend_problem(g).is_some() {
        return Err(bad("kerfbend.file.bad"));
    }
    Ok(())
}

/// `usesKerfbend(part)`.
pub fn uses_kerfbend(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| jv::s(f, "type") == "kerfbend")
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
    fn kd(extra: Value) -> Value {
        let mut o = kerfbend_defaults();
        if let Some(m) = extra.as_object() {
            for (k, val) in m {
                jv::set(&mut o, k, val.clone());
            }
        }
        o
    }
    fn sk() -> Value {
        json!({"id": "f1", "type": "sketch", "name": "Sketch1", "plane": {"kind": "base", "name": "front"}, "sketch": crate::sketch::new_sketch()})
    }
    fn read_feat(feat: Value) -> Value {
        let raw = json!({"format": "partcraft", "version": 2, "name": "P", "features": [sk(), feat]});
        match read_part(&raw) {
            Ok(p) => features(&p).get(1).cloned().unwrap_or(Value::Null),
            Err(e) => json!({"error": e}),
        }
    }

    #[test]
    fn kerfbend_matches_the_js_under_node() {
        // the hashes of `node tests/asm_part_kerfbend_deform_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        check(
            &mut bad,
            "kconsts",
            &json!({
                "KINDS": KERF_KINDS, "SIZE_BY": KERF_SIZE_BY, "MAX_CUTS": MAX_CUTS, "MAX_SLOTS": MAX_SLOTS,
                "THIN_LAND": THIN_LAND, "BASE": {"kerfbend": KERFBEND_BASE.1},
                "DEFAULTS": kerfbend_defaults(), "LABEL": feature_label("kerfbend")
            }),
            "87792bb0ca79a792",
        );
        let probs: Vec<Value> = [
            kd(json!({})),
            kd(json!({"kind": "x"})),
            kd(json!({"start": 5})),
            kd(json!({"start": null})),
            kd(json!({"start": -1})),
            kd(json!({"bendAngle": 0})),
            kd(json!({"bendAngle": 361})),
            kd(json!({"sizeBy": "x"})),
            kd(json!({"kerf": 0})),
            kd(json!({"skin": 0})),
            kd(json!({"radius": 0})),
            kd(json!({"sizeBy": "length", "length": 0})),
            kd(json!({"kind": "slots", "slotKerf": 0})),
            kd(json!({"kind": "slots", "length": 0})),
            kd(json!({"kind": "slots", "rowSpacing": 0.1, "slotKerf": 0.2})),
            kd(json!({"kind": "slots", "length": 0.1, "slotKerf": 0.2})),
            kd(json!({"kind": "slots", "slotLength": 0})),
            kd(json!({"kind": "slots"})),
        ]
        .into_iter()
        .map(|f| kerfbend_problem(&f).unwrap_or(Value::Null))
        .collect();
        check(&mut bad, "kproblems", &Value::Array(probs), "c9013e06fa807529");
        let saw_cases: Vec<(Value, f64)> = vec![
            (kd(json!({})), 3.0),
            (kd(json!({"bendAngle": 45, "kerf": 1.5, "skin": 1})), 3.0),
            (kd(json!({"bendAngle": 180, "radius": 20, "kerf": 2, "skin": 0.5})), 4.0),
            (kd(json!({"sizeBy": "length", "length": 60, "bendAngle": 90})), 5.0),
            (kd(json!({"skin": 3})), 3.0),
            (kd(json!({"skin": 4})), 3.0),
            (kd(json!({"kerf": 0.01, "bendAngle": 360})), 10.0),
            (kd(json!({"bendAngle": 1, "radius": 1000, "kerf": 3, "skin": 1})), 10.0),
            (kd(json!({"sizeBy": "length", "length": 0.5, "bendAngle": 120})), 10.0),
            (kd(json!({"kind": "x"})), 3.0),
            (kd(json!({"radius": 0})), 3.0),
            (kd(json!({"sizeBy": "length", "length": 200, "bendAngle": 90, "kerf": 5, "skin": 1})), 4.0),
        ];
        let saws: Vec<Value> = saw_cases.iter().map(|(f, t)| saw_numbers(f, *t)).collect();
        check(&mut bad, "saw", &Value::Array(saws.clone()), "2959ea8fb451f2cb");
        let sc = json!([saw_centers(&saws[0]), saw_centers(&saws[2])]);
        check(&mut bad, "sawCenters", &sc, "709843cb18aec223");
        let sl = json!([
            slot_layout(&kd(json!({"kind": "slots"})), 0.0, 50.0),
            slot_layout(
                &kd(json!({"kind": "slots", "length": 120, "slotLength": 30, "gap": 6, "rowSpacing": 8, "slotKerf": 2})),
                0.0,
                80.0
            ),
            slot_layout(
                &kd(json!({"kind": "slots", "length": 60, "slotLength": 40, "gap": 5, "rowSpacing": 5, "slotKerf": 0.2})),
                -10.0,
                40.0
            ),
            slot_layout(
                &kd(json!({"kind": "slots", "length": 100000, "slotLength": 10, "gap": 1, "rowSpacing": 1, "slotKerf": 1})),
                0.0,
                200000.0
            ),
            slot_layout(&kd(json!({"kind": "slots", "length": 25, "slotLength": 15, "gap": 3, "rowSpacing": 4, "slotKerf": 1})), 0.0, 25.0),
        ]);
        check(&mut bad, "slotLayout", &sl, "3e3bc8d880b1eb29");
        let pi = std::f64::consts::PI;
        let wraps: Vec<Value> = [
            wrap_point(-5.0, 1.0, 20.0, pi / 2.0, 10.0),
            wrap_point(0.0, 2.0, 20.0, pi / 2.0, 10.0),
            wrap_point(10.0, -1.0, 20.0, pi / 2.0, 10.0),
            wrap_point(20.0, 0.0, 20.0, 1.0, 30.0),
            wrap_point(25.0, 3.0, 20.0, 1.0, 30.0),
            wrap_point(7.5, -2.5, 15.0, -0.7, 8.0),
        ]
        .into_iter()
        .map(|p| json!([r9(p[0]), r9(p[1])]))
        .collect();
        check(&mut bad, "wrap", &Value::Array(wraps), "90e4d5eef3b4e854");
        let mesh_b = json!({"positions": [0, 0, 0, 10, 0, 0, 0, 2, 0, 10, 2, 0], "indices": [0, 1, 2, 1, 3, 2]});
        let bb = json!({"o": [1, 0, 0], "u": [1, 0, 0], "n": [0, 1, 0], "length": 6, "angle": 0.8, "radius": 9});
        let bt = |m: &Value, b: &Value, st: usize| -> Value {
            Value::Array(bent_triangles(m, b, st).into_iter().map(|x| jv::num(r9(x))).collect())
        };
        let bent_mesh = json!({"positions": [2, -1, 3, 2, 3, 3, 5, -2, 1], "indices": [0, 2, 1]});
        let bent_bb = json!({"o": [0, 0, 0], "u": [1, 0, 0], "n": [0, 0, 1], "length": 4, "angle": 1.2, "radius": 5});
        let bent = json!([bt(&mesh_b, &bb, 6), bt(&mesh_b, &bb, 72), bt(&bent_mesh, &bent_bb, 5)]);
        check(&mut bad, "bent", &bent, "a0633fe362097cb3");
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn kerfbend_reader_matches_the_js_under_node() {
        let mut bad: Vec<String> = Vec::new();
        let f = "f1.face:top";
        let kbase = json!({"id": "f2", "type": "kerfbend", "name": "KerfBend1", "faces": [{"name": f}]});
        let merged = |base: &Value, pairs: Vec<(&str, Value)>| -> Value {
            let mut o = base.clone();
            for (k, v) in pairs {
                jv::set(&mut o, k, v);
            }
            o
        };
        let cases: Vec<Value> = vec![
            kbase.clone(),
            merged(
                &kbase,
                vec![
                    ("edge", json!({"faces": [f, "f1.face:right"]})),
                    ("across", true.into()),
                    ("flip", true.into()),
                    ("kind", "saw".into()),
                    ("start", jv::num(12.0)),
                    ("bendAngle", jv::num(45.0)),
                    ("sizeBy", "length".into()),
                    ("length", jv::num(60.0)),
                    ("kerf", jv::num(2.0)),
                    ("skin", jv::num(1.0)),
                    ("radius", jv::num(50.0)),
                    ("slotLength", jv::num(20.0)),
                    ("gap", jv::num(3.0)),
                    ("rowSpacing", jv::num(4.0)),
                    ("slotKerf", jv::num(0.5)),
                ],
            ),
            merged(&kbase, vec![("kind", "slots".into()), ("start", Value::Null), ("across", false.into()), ("flip", jv::num(1.0))]),
            merged(
                &kbase,
                vec![("faces", json!([{"name": f, "at": [1, 2, 3]}])), ("edge", json!({"faces": [f, "f1.face:right"], "at": [4, 5, 6]}))],
            ),
            merged(&kbase, vec![("faces", json!([]))]),
            merged(&kbase, vec![("faces", json!([{"name": f}, {"name": f}]))]),
            merged(&kbase, vec![("faces", json!([{"name": "x"}]))]),
            merged(&kbase, vec![("faces", json!([null]))]),
            merged(&kbase, vec![("faces", "x".into())]),
            merged(&kbase, vec![("edge", json!({"faces": [f]}))]),
            merged(&kbase, vec![("edge", json!({"faces": [f, "f9.face:top"]}))]),
            merged(&kbase, vec![("edge", json!({"faces": [f, "f1.face:right"], "at": [1, 2]}))]),
            merged(&kbase, vec![("edge", Value::Null)]),
            merged(&kbase, vec![("kind", "bad".into())]),
            merged(&kbase, vec![("bendAngle", jv::num(0.0))]),
            merged(&kbase, vec![("start", jv::num(-1.0))]),
            merged(&kbase, vec![("sizeBy", "bad".into())]),
            merged(&kbase, vec![("kerf", jv::num(0.0))]),
            merged(&kbase, vec![("sizeBy", "length".into()), ("length", jv::num(0.0))]),
            merged(&kbase, vec![("kind", "slots".into()), ("rowSpacing", jv::num(0.1)), ("slotKerf", jv::num(0.2))]),
            merged(&kbase, vec![("kind", "slots".into()), ("length", jv::num(0.0))]),
            merged(&kbase, vec![("radius", Value::Null)]),
            merged(&kbase, vec![("bendAngle", Value::Null)]),
            merged(&kbase, vec![("start", Value::Null), ("kind", "slots".into())]),
            merged(&kbase, vec![("kind", Value::Null)]),
        ];
        let kr: Vec<Value> = cases.into_iter().map(read_feat).collect();
        check(&mut bad, "kread", &Value::Array(kr), "e1b693865e298684");
        let part_of = |feat: Value| -> Value {
            let raw = json!({"format": "partcraft", "version": 2, "name": "P", "features": [sk(), feat]});
            read_part(&raw).unwrap_or(Value::Null)
        };
        let p1 = part_of(kbase.clone());
        let p2 = part_of(merged(&kbase, vec![("edge", json!({"faces": [f, "f1.face:right"]}))]));
        let kdeps = json!([
            depends_on(features(&p1).get(1).unwrap_or(&Value::Null)),
            depends_on(features(&p2).get(1).unwrap_or(&Value::Null)),
            uses_kerfbend(&json!({"features": [kbase]})),
            uses_kerfbend(&json!({"features": []})),
        ]);
        check(&mut bad, "kdeps", &kdeps, "0ec671cb93c77b22");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
