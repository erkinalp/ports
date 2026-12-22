//! deform-body.js — 0.14 MW.288: the Deform feature's data and maths. The map is applied by the mesh kernel
//! (`deform-mesh.js`).

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::readers as rd;
use crate::vec as v;
use serde_json::Value;
use std::collections::HashMap;

pub const DEFORM_KINDS: [&str; 5] = ["twist", "taper", "bend", "bulge", "stretch"];
pub const DEFORM_BASE: (&str, &str) = ("deform", "Deform");
pub const DEFORM_MAX_TRIS: usize = 400000;

fn fin(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}
fn nf(f: &Value, k: &str) -> f64 {
    jv::as_num(f.get(k)).unwrap_or(f64::NAN)
}

/// `DEFORM_DEFAULTS.deform()`.
pub fn deform_default_pairs() -> Vec<(&'static str, Value)> {
    vec![
        ("kind", "twist".into()),
        ("dir", jv::obj(vec![("kind", "world".into()), ("axis", "z".into())])),
        ("lo", jv::num(0.0)),
        ("hi", jv::num(50.0)),
        ("amount", jv::num(90.0)),
        ("symmetric", false.into()),
        ("turn", jv::num(0.0)),
        ("fineness", jv::num(0.0)),
    ]
}
pub fn deform_defaults() -> Value {
    let mut o = jv::obj(vec![]);
    for (k, val) in deform_default_pairs() {
        jv::set(&mut o, k, val);
    }
    o
}

/// `DEFORM_AMOUNT[kind]` → `(unit, min, max)`.
pub fn deform_amount(kind: &str) -> Option<(&'static str, f64, f64)> {
    Some(match kind {
        "twist" => ("deg", -3600.0, 3600.0),
        "bend" => ("deg", -350.0, 350.0),
        "taper" => ("factor", 0.01, 100.0),
        "bulge" => ("factor", 0.05, 100.0),
        "stretch" => ("factor", 0.55, 100.0),
        _ => return None,
    })
}

/// `deformProblem(f)`: a language key, or None.
pub fn deform_problem(f: &Value) -> Option<String> {
    let kind = jv::s(f, "kind");
    if !DEFORM_KINDS.contains(&kind) {
        return Some("deform.err.kind".into());
    }
    if !fin(f.get("lo"), -1e5, 1e5) || !fin(f.get("hi"), -1e5, 1e5) {
        return Some("deform.err.limits".into());
    }
    if !(nf(f, "hi") > nf(f, "lo")) {
        return Some("deform.err.limits_order".into());
    }
    let (unit, mn, mx) = deform_amount(kind)?;
    if !fin(f.get("amount"), mn, mx) {
        return Some(if unit == "deg" { "deform.err.angle".into() } else { format!("deform.err.factor_{kind}") });
    }
    if let Some(turn) = f.get("turn").filter(|x| !x.is_null()) {
        if !fin(Some(turn), -3600.0, 3600.0) {
            return Some("deform.err.turn".into());
        }
    }
    if let Some(fineness) = f.get("fineness").filter(|x| !x.is_null()) {
        let x = jv::as_num(Some(fineness)).unwrap_or(f64::NAN);
        if x != 0.0 && !fin(Some(fineness), 1e-3, 1e5) {
            return Some("deform.err.fineness".into());
        }
    }
    None
}

/// `readDeform(f, g, c)`.
pub fn read_deform(f: &Value, g: &mut Value, c: &rd::Ctx) -> Result<(), String> {
    let gname = js::string_of(g.get("name"));
    let dir = rd::read_dir(f.get("dir"), c, true)?;
    jv::set(g, "dir", dir);
    let nv = |k: &str, d: f64| match f.get(k) {
        None | Some(Value::Null) => jv::num(d),
        Some(x) => x.clone(),
    };
    for (k, val) in [
        ("kind", f.get("kind").cloned().unwrap_or(Value::Null)),
        ("lo", f.get("lo").cloned().unwrap_or(Value::Null)),
        ("hi", f.get("hi").cloned().unwrap_or(Value::Null)),
        ("amount", f.get("amount").cloned().unwrap_or(Value::Null)),
        ("symmetric", (f.get("symmetric") == Some(&Value::Bool(true))).into()),
        ("turn", nv("turn", 0.0)),
        ("fineness", nv("fineness", 0.0)),
    ] {
        jv::set(g, k, val);
    }
    if deform_problem(g).is_some() {
        return Err(t("deform.file.bad.values", &[("name", F::S(gname))]));
    }
    Ok(())
}

/// `usesDeform(part)`.
pub fn uses_deform(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| jv::s(f, "type") == "deform")
}

/// `deformDeps(f)`: feature ids a deform depends on (its axis when a reference or a sketch line).
pub fn deform_deps(f: &Value) -> Vec<String> {
    if jv::s(f, "type") != "deform" {
        return Vec::new();
    }
    let Some(dir) = f.get("dir").filter(|d| jv::truthy(Some(d))) else { return Vec::new() };
    if matches!(jv::s(dir, "kind"), "ref" | "axis") {
        if let Some(s) = dir.get("feature").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            return vec![s.to_string()];
        }
    }
    Vec::new()
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = js::hypot3(a[0], a[1], a[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}

/// `deformFrame(axis, turn)`: `{ w, a, b }`.
pub fn deform_frame(axis: [f64; 3], turn: f64) -> Value {
    let w = unit(axis);
    let pick = if w[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let a0 = unit(v::cross(w, pick));
    let b0 = v::cross(w, a0);
    let th = turn * std::f64::consts::PI / 180.0;
    let c = js::cos(th);
    let s = js::sin(th);
    let a = [a0[0] * c + b0[0] * s, a0[1] * c + b0[1] * s, a0[2] * c + b0[2] * s];
    jv::obj(vec![("w", jv::nums(&w)), ("a", jv::nums(&a)), ("b", jv::nums(&v::cross(w, a)))])
}

/// `deformMap(o)`: the map as a value of the local coordinates `(s, a, b)`.
pub struct DeformMap {
    kind: &'static str,
    lo: f64,
    hi: f64,
    amount: f64,
    symmetric: bool,
}

impl DeformMap {
    /// `deformMap({ kind, lo, hi, amount, symmetric })` (Err is the JS developer error).
    pub fn new(o: &Value) -> Result<DeformMap, String> {
        let w = nf(o, "hi") - nf(o, "lo");
        if !(w > 0.0) {
            return Err("deform: hi must be above lo".into());
        }
        let kind = match jv::s(o, "kind") {
            "twist" => "twist",
            "taper" => "taper",
            "bulge" => "bulge",
            "stretch" => "stretch",
            "bend" => "bend",
            _ => return Err("deform: unknown kind".into()),
        };
        Ok(DeformMap {
            kind,
            lo: nf(o, "lo"),
            hi: nf(o, "hi"),
            amount: nf(o, "amount"),
            symmetric: o.get("symmetric") == Some(&Value::Bool(true)),
        })
    }
    /// The mapped `[s', a', b']`.
    pub fn apply(&self, s: f64, a: f64, b: f64) -> [f64; 3] {
        let lo = self.lo;
        let hi = self.hi;
        let w = hi - lo;
        let amount = self.amount;
        let symmetric = self.symmetric;
        let clamp01 = |x: f64| {
            if x < 0.0 {
                0.0
            } else if x > 1.0 {
                1.0
            } else {
                x
            }
        };
        match self.kind {
            "twist" => {
                let th = amount * std::f64::consts::PI / 180.0;
                let u = clamp01((s - lo) / w);
                let g = if symmetric { th * (u - 0.5) } else { th * u };
                let c = js::cos(g);
                let n = js::sin(g);
                [s, a * c - b * n, a * n + b * c]
            }
            "taper" => {
                let u = clamp01((s - lo) / w);
                let f = 1.0 + (amount - 1.0) * if symmetric { (2.0 * u - 1.0).abs() } else { u };
                [s, a * f, b * f]
            }
            "bulge" => {
                let u = clamp01((s - lo) / w);
                let q = js::sin(std::f64::consts::PI * u);
                let f = 1.0 + (amount - 1.0) * q * q;
                [s, a * f, b * f]
            }
            "stretch" => {
                let e = amount;
                let shift = if symmetric { -w * (e - 1.0) / 2.0 } else { 0.0 };
                let tau = 2.0 * std::f64::consts::PI;
                if s <= lo {
                    return [s + shift, a, b];
                }
                if s >= hi {
                    return [s + w * (e - 1.0) + shift, a, b];
                }
                let u = (s - lo) / w;
                let c = 1.0 / js::sqrt(1.0 + (e - 1.0) * (1.0 - js::cos(tau * u)));
                [lo + w * (e * u - (e - 1.0) * js::sin(tau * u) / tau) + shift, a * c, b * c]
            }
            _ => {
                // bend
                let th = amount * std::f64::consts::PI / 180.0;
                if th.abs() < 1e-12 {
                    return [s, a, b];
                }
                let arc = |from: f64, wb: f64, ang: f64, s: f64, a: f64| -> [f64; 2] {
                    let r = wb / ang;
                    let c = js::cos(ang);
                    let n = js::sin(ang);
                    let u = js::min(js::max(s - from, 0.0), wb);
                    let ph = u / r;
                    let rr = r - a;
                    let mut ns = from + rr * js::sin(ph);
                    let mut na = r - rr * js::cos(ph);
                    if s < from {
                        ns += s - from;
                    } else if s > from + wb {
                        ns += (s - from - wb) * c;
                        na += (s - from - wb) * n;
                    }
                    [ns, na]
                };
                if !symmetric {
                    let [ns, na] = arc(lo, w, th, s, a);
                    return [ns, na, b];
                }
                let mid = lo + w / 2.0;
                if s >= mid {
                    let [ns, na] = arc(mid, w / 2.0, th / 2.0, s, a);
                    return [ns, na, b];
                }
                let [ns, na] = arc(mid, w / 2.0, th / 2.0, 2.0 * mid - s, a);
                [2.0 * mid - ns, na, b]
            }
        }
    }
}

/// `deformPoints(flat, o)`: flat points `[x, y, z, …]` mapped to a new flat `Float64Array`.
pub fn deform_points(flat: &[f64], o: &Value) -> Vec<f64> {
    let n = flat.len() / 3;
    let mut out = vec![0.0f64; flat.len()];
    let axis = o.get("axis").map(|a| {
        let x = jv::arr(Some(a));
        [
            x.first().and_then(Value::as_f64).unwrap_or(0.0),
            x.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            x.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ]
    });
    let Some(axis) = axis else { return out };
    let turn = match o.get("turn") {
        None | Some(Value::Null) => 0.0,
        Some(x) => jv::as_num(Some(x)).unwrap_or(0.0),
    };
    let fr = deform_frame(axis, turn);
    let arr3 = |k: &str| -> [f64; 3] {
        let a = jv::arr(fr.get(k));
        [
            a.first().and_then(Value::as_f64).unwrap_or(0.0),
            a.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            a.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ]
    };
    let w = arr3("w");
    let fa = arr3("a");
    let fb = arr3("b");
    let org = match o.get("origin").and_then(Value::as_array) {
        Some(a) => [
            a.first().and_then(Value::as_f64).unwrap_or(0.0),
            a.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            a.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ],
        None => [0.0, 0.0, 0.0],
    };
    let Ok(map) = DeformMap::new(o) else { return out };
    for i in 0..n {
        let p = [flat[i * 3] - org[0], flat[i * 3 + 1] - org[1], flat[i * 3 + 2] - org[2]];
        let [s, a, b] = map.apply(v::dot(p, w), v::dot(p, fa), v::dot(p, fb));
        for k in 0..3 {
            out[i * 3 + k] = org[k] + w[k] * s + fa[k] * a + fb[k] * b;
        }
    }
    out
}

/// `bendReach(flat, o)`: `{ R, reach }` for a bend.
pub fn bend_reach(flat: &[f64], o: &Value) -> Value {
    let axis = o.get("axis").map(|a| {
        let x = jv::arr(Some(a));
        [
            x.first().and_then(Value::as_f64).unwrap_or(0.0),
            x.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            x.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ]
    });
    let axis = axis.unwrap_or([0.0, 0.0, 1.0]);
    let turn = match o.get("turn") {
        None | Some(Value::Null) => 0.0,
        Some(x) => jv::as_num(Some(x)).unwrap_or(0.0),
    };
    let fr = deform_frame(axis, turn);
    let fa = jv::arr(fr.get("a"));
    let fa = [
        fa.first().and_then(Value::as_f64).unwrap_or(0.0),
        fa.get(1).and_then(Value::as_f64).unwrap_or(0.0),
        fa.get(2).and_then(Value::as_f64).unwrap_or(0.0),
    ];
    let org = match o.get("origin").and_then(Value::as_array) {
        Some(a) => [
            a.first().and_then(Value::as_f64).unwrap_or(0.0),
            a.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            a.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ],
        None => [0.0, 0.0, 0.0],
    };
    let th = nf(o, "amount") * std::f64::consts::PI / 180.0;
    let w = if o.get("symmetric") == Some(&Value::Bool(true)) { (nf(o, "hi") - nf(o, "lo")) / 2.0 } else { nf(o, "hi") - nf(o, "lo") };
    let r = w / if o.get("symmetric") == Some(&Value::Bool(true)) { th / 2.0 } else { th };
    let mut reach = f64::NEG_INFINITY;
    let mut i = 0;
    while i + 2 < flat.len() {
        let p = v::sub([flat[i], flat[i + 1], flat[i + 2]], org);
        let a = v::dot(p, fa);
        reach = js::max(reach, if r > 0.0 { a } else { -a });
        i += 3;
    }
    jv::obj(vec![("R", jv::num(r.abs())), ("reach", jv::num(reach))])
}

/// The JS developer error thrown by `refine` when the result would pass `maxTris` (message + triangle count).
pub struct RefineErr {
    pub message: String,
    pub tris: f64,
}

/// `refine(mesh, maxEdge, { axis, origin, lo, hi, maxTris })`: split the edges along the axis.
pub fn refine(mesh: &Value, max_edge: f64, o: &Value) -> Result<Value, RefineErr> {
    let axis = o.get("axis").map(|a| {
        let x = jv::arr(Some(a));
        [
            x.first().and_then(Value::as_f64).unwrap_or(0.0),
            x.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            x.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ]
    });
    let axis = axis.unwrap_or([0.0, 0.0, 1.0]);
    let w = unit(axis);
    let origin = match o.get("origin").and_then(Value::as_array) {
        Some(a) => [
            a.first().and_then(Value::as_f64).unwrap_or(0.0),
            a.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            a.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ],
        None => [0.0, 0.0, 0.0],
    };
    let lo = nf(o, "lo");
    let hi = nf(o, "hi");
    let max_tris = match o.get("maxTris") {
        None | Some(Value::Null) => DEFORM_MAX_TRIS as f64,
        Some(x) => jv::as_num(Some(x)).unwrap_or(DEFORM_MAX_TRIS as f64),
    };
    let mut p: Vec<f64> = jv::arr(mesh.get("positions")).iter().map(|x| jv::as_num(Some(x)).unwrap_or(0.0)).collect();
    let mut s: Vec<f64> = Vec::new();
    let mut i = 0;
    while i + 2 < p.len() {
        s.push((p[i] - origin[0]) * w[0] + (p[i + 1] - origin[1]) * w[1] + (p[i + 2] - origin[2]) * w[2]);
        i += 3;
    }
    let mut idx: Vec<usize> = jv::arr(mesh.get("indices")).iter().filter_map(|x| jv::as_num(Some(x))).map(|x| x as usize).collect();
    let mut parent: Vec<usize> = (0..idx.len() / 3).collect();
    let eps = 1e-7 * ((hi - lo).abs() + 1.0);
    let key = |u: usize, vv: usize| -> u64 {
        let (a, b) = if u < vv { (u, vv) } else { (vv, u) };
        // 64-bit arithmetic: `usize` is 32 bits on the web build
        (a as u64).wrapping_mul(4_294_967_296).wrapping_add(b as u64)
    };
    let mut passes = 0;
    while passes < 40 {
        let mut mid: HashMap<u64, usize> = HashMap::new();
        let mut seen: std::collections::HashSet<u64> = std::collections::HashSet::new();
        for k in 0..idx.len() {
            let u = idx[k];
            let vv = idx[if k % 3 == 2 { k - 2 } else { k + 1 }];
            let kk = key(u, vv);
            if !seen.insert(kk) {
                continue;
            }
            let s0 = js::min(s[u], s[vv]);
            let s1 = js::max(s[u], s[vv]);
            let mut at: Option<f64> = None;
            if s0 < lo - eps && s1 > lo + eps {
                at = Some(lo);
            } else if s0 < hi - eps && s1 > hi + eps {
                at = Some(hi);
            } else if js::min(s1, hi) - js::max(s0, lo) > max_edge * (1.0 + 1e-9) {
                at = Some((s0 + s1) / 2.0);
            }
            let Some(at) = at else { continue };
            let q = (at - s[u]) / (s[vv] - s[u]);
            let a = u.min(vv);
            let b = u.max(vv);
            let qq = if a == u { q } else { 1.0 - q };
            let m = s.len();
            for c in 0..3 {
                let pa = *p.get(a * 3 + c).unwrap_or(&0.0);
                let pb = *p.get(b * 3 + c).unwrap_or(&0.0);
                p.push(pa + (pb - pa) * qq);
            }
            s.push(at);
            mid.insert(kk, m);
        }
        if mid.is_empty() {
            break;
        }
        let mut j: Vec<usize> = Vec::new();
        let mut par: Vec<usize> = Vec::new();
        let mut t = 0;
        while t + 2 < idx.len() {
            let tri = [idx[t], idx[t + 1], idx[t + 2]];
            let m: Vec<Option<usize>> = (0..3).map(|e| mid.get(&key(tri[e], tri[(e + 1) % 3])).copied()).collect();
            let sp = [m[0].is_some(), m[1].is_some(), m[2].is_some()];
            let cnt = sp.iter().filter(|x| **x).count();
            let pv = parent[t / 3];
            let mut push = |a: usize, b: usize, c: usize, j: &mut Vec<usize>, par: &mut Vec<usize>| {
                j.extend_from_slice(&[a, b, c]);
                par.push(pv);
            };
            match cnt {
                0 => push(tri[0], tri[1], tri[2], &mut j, &mut par),
                1 => {
                    let k = sp.iter().position(|x| *x).unwrap_or(0);
                    let x = tri[k];
                    let y = tri[(k + 1) % 3];
                    let z = tri[(k + 2) % 3];
                    let mk = m[k].unwrap_or(0);
                    push(x, mk, z, &mut j, &mut par);
                    push(mk, y, z, &mut j, &mut par);
                }
                2 => {
                    let k = sp.iter().position(|x| !*x).unwrap_or(0);
                    let a = tri[(k + 1) % 3];
                    let b = tri[(k + 2) % 3];
                    let c = tri[k];
                    let m0 = m[(k + 1) % 3].unwrap_or(0);
                    let m1 = m[(k + 2) % 3].unwrap_or(0);
                    push(m0, b, m1, &mut j, &mut par);
                    push(a, m0, c, &mut j, &mut par);
                    push(m0, m1, c, &mut j, &mut par);
                }
                _ => {
                    let m0 = m[0].unwrap_or(0);
                    let m1 = m[1].unwrap_or(0);
                    let m2 = m[2].unwrap_or(0);
                    push(tri[0], m0, m2, &mut j, &mut par);
                    push(m0, tri[1], m1, &mut j, &mut par);
                    push(m2, m1, tri[2], &mut j, &mut par);
                    push(m0, m1, m2, &mut j, &mut par);
                }
            }
            t += 3;
        }
        idx = j;
        parent = par;
        if js::f(idx.len() / 3) > max_tris {
            return Err(RefineErr { message: "deform: too many triangles".into(), tris: js::f(idx.len() / 3) });
        }
        passes += 1;
    }
    Ok(jv::obj(vec![
        ("positions", Value::Array(p.into_iter().map(jv::num).collect())),
        ("indices", Value::Array(idx.into_iter().map(|x| jv::num(x as f64)).collect())),
        ("parent", Value::Array(parent.into_iter().map(|x| jv::num(x as f64)).collect())),
        ("passes", jv::num(js::f(passes))),
    ]))
}

/// `autoFineness(f, span)`: how fine to refine when the feature says 0.
pub fn auto_fineness(f: &Value, span: f64) -> f64 {
    let kind = jv::s(f, "kind");
    let turns = if kind == "twist" || kind == "bend" { nf(f, "amount").abs() / 3.0 } else { 0.0 };
    span / js::min(2000.0, js::max(40.0, turns.ceil()))
}

/// `faceAxisDir(pk, mesh)`: the axis of a flat picked face, as a fixed direction reference.
pub fn face_axis_dir(pk: &Value, mesh: Option<&Value>) -> Value {
    let p = pk.get("point").and_then(Value::as_array);
    let mut o = [
        p.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
        p.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
        p.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
    ];
    if let Some(mesh) = mesh
        && mesh.get("indices").is_some()
        && pk.get("tris").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
    {
        let p0: Vec<f64> = jv::arr(mesh.get("positions")).iter().map(|x| jv::as_num(Some(x)).unwrap_or(0.0)).collect();
        let ind: Vec<usize> = jv::arr(mesh.get("indices")).iter().filter_map(|x| jv::as_num(Some(x))).map(|x| x as usize).collect();
        let mut a_sum = 0.0f64;
        let mut c = [0.0f64; 3];
        for ti in jv::arr(pk.get("tris")) {
            let Some(ti) = jv::as_num(Some(ti)) else { continue };
            let ti = ti as usize;
            let Some(&i0) = ind.get(ti * 3) else { continue };
            let a = i0 * 3;
            let b = ind.get(ti * 3 + 1).copied().unwrap_or(0) * 3;
            let d = ind.get(ti * 3 + 2).copied().unwrap_or(0) * 3;
            let g = |i: usize| *p0.get(i).unwrap_or(&0.0);
            let u = [g(b) - g(a), g(b + 1) - g(a + 1), g(b + 2) - g(a + 2)];
            let w = [g(d) - g(a), g(d + 1) - g(a + 1), g(d + 2) - g(a + 2)];
            let cr = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
            let ar = js::hypot3(cr[0], cr[1], cr[2]) / 2.0;
            for k in 0..3 {
                c[k] += ar * (g(a + k) + g(b + k) + g(d + k)) / 3.0;
            }
            a_sum += ar;
        }
        if a_sum > 1e-12 {
            o = [c[0] / a_sum, c[1] / a_sum, c[2] / a_sum];
        }
    }
    let normal = pk.get("normal").and_then(Value::as_array);
    let n = [
        normal.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
        normal.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
        normal.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
    ];
    let l = js::hypot3(n[0], n[1], n[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    jv::obj(vec![
        ("kind", "fixed".into()),
        ("o", jv::nums(&[js::fixed_num(o[0], 6), js::fixed_num(o[1], 6), js::fixed_num(o[2], 6)])),
        ("d", jv::nums(&[n[0] / l, n[1] / l, n[2] / l])),
    ])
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
    fn dd(extra: Value) -> Value {
        let mut o = deform_defaults();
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

    #[test]
    fn deform_math_matches_the_js_under_node() {
        // the hashes of `node tests/asm_part_kerfbend_deform_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let kinds: Vec<Value> = DEFORM_KINDS.iter().map(|k| Value::from(*k)).collect();
        let amounts = jv::obj(vec![
            ("twist", json!({"unit": "deg", "min": -3600, "max": 3600})),
            ("bend", json!({"unit": "deg", "min": -350, "max": 350})),
            ("taper", json!({"unit": "factor", "min": 0.01, "max": 100})),
            ("bulge", json!({"unit": "factor", "min": 0.05, "max": 100})),
            ("stretch", json!({"unit": "factor", "min": 0.55, "max": 100})),
        ]);
        check(
            &mut bad,
            "dconsts",
            &json!({
                "KINDS": kinds, "BASE": {"deform": DEFORM_BASE.1}, "DEFAULTS": deform_defaults(), "MAX_TRIS": DEFORM_MAX_TRIS,
                "AMOUNT": amounts, "LABEL": feature_label("deform")
            }),
            "e54f8687004a8d90",
        );
        let probs: Vec<Value> = [
            dd(json!({})),
            dd(json!({"kind": "x"})),
            dd(json!({"lo": -1e6})),
            dd(json!({"hi": 1e6})),
            dd(json!({"lo": 10, "hi": 10})),
            dd(json!({"lo": 20, "hi": 10})),
            dd(json!({"amount": 4000})),
            dd(json!({"kind": "bend", "amount": 400})),
            dd(json!({"kind": "taper", "amount": 0.001})),
            dd(json!({"kind": "bulge", "amount": 101})),
            dd(json!({"kind": "stretch", "amount": 0.5})),
            dd(json!({"turn": 4000})),
            dd(json!({"fineness": 1e-4})),
            dd(json!({"fineness": 100001.0})),
            dd(json!({"fineness": 0})),
            {
                let mut x = dd(json!({}));
                jv::del(&mut x, "fineness");
                jv::del(&mut x, "turn");
                x
            },
            dd(json!({"kind": "stretch", "amount": 100})),
            dd(json!({"kind": "taper", "amount": 100})),
            dd(json!({"kind": "bend", "amount": -350})),
            dd(json!({"kind": "twist", "amount": 3600, "turn": -3600})),
        ]
        .into_iter()
        .map(|f| deform_problem(&f).map(Value::from).unwrap_or(Value::Null))
        .collect();
        check(&mut bad, "dproblems", &Value::Array(probs), "8d0cd4dcade7244d");
        let frames: Vec<Value> = [
            ([0.0, 0.0, 1.0], 0.0),
            ([1.0, 0.0, 0.0], 0.0),
            ([0.0, 1.0, 0.0], 0.0),
            ([0.4, 0.7, -0.2], 30.0),
            ([1.0, 1.0, 1.0], -45.0),
            ([0.0, 0.0, 0.0], 0.0),
            ([0.0, 0.0, -1.0], 90.0),
            ([3.0, 0.0, 0.0], 180.0),
        ]
        .into_iter()
        .map(|(a, t)| deform_frame(a, t))
        .collect();
        check(&mut bad, "frames", &Value::Array(frames), "bc31aa04f800e992");
        let map_case = |o: &Value| -> Value {
            match DeformMap::new(o) {
                Ok(m) => {
                    let lo = nf(o, "lo");
                    let hi = nf(o, "hi");
                    let mut arr: Vec<Value> = Vec::new();
                    for s in [lo - 5.0, lo, lo + (hi - lo) * 0.25, lo + (hi - lo) * 0.5, lo + (hi - lo) * 0.9, hi, hi + 3.0] {
                        for a in [-2.0, 0.0, 3.5] {
                            for b in [0.0, 1.25] {
                                let r = m.apply(s, a, b);
                                arr.push(json!([r9(r[0]), r9(r[1]), r9(r[2])]));
                            }
                        }
                    }
                    Value::Array(arr)
                }
                Err(e) => json!({"error": e}),
            }
        };
        let maps: Vec<Value> = [
            ("twist", json!({"kind": "twist", "lo": 0, "hi": 10, "amount": 90, "symmetric": false})),
            ("twist_sym", json!({"kind": "twist", "lo": -2, "hi": 8, "amount": -180, "symmetric": true})),
            ("taper", json!({"kind": "taper", "lo": 0, "hi": 20, "amount": 0.5, "symmetric": false})),
            ("taper_sym", json!({"kind": "taper", "lo": 0, "hi": 20, "amount": 2, "symmetric": true})),
            ("bulge", json!({"kind": "bulge", "lo": 5, "hi": 15, "amount": 1.8, "symmetric": false})),
            ("stretch", json!({"kind": "stretch", "lo": 0, "hi": 12, "amount": 1.5, "symmetric": false})),
            ("stretch_sym", json!({"kind": "stretch", "lo": -4, "hi": 6, "amount": 0.7, "symmetric": true})),
            ("bend", json!({"kind": "bend", "lo": 0, "hi": 10, "amount": 60, "symmetric": false})),
            ("bend_sym", json!({"kind": "bend", "lo": 2, "hi": 14, "amount": -90, "symmetric": true})),
            ("bend_zero", json!({"kind": "bend", "lo": 0, "hi": 10, "amount": 0, "symmetric": false})),
        ]
        .into_iter()
        .map(|(k, o)| json!([k, map_case(&o)]))
        .collect();
        check(&mut bad, "maps", &Value::Array(maps), "fd4309077fd6198f");
        let merr: Vec<Value> =
            [json!({"kind": "twist", "lo": 5, "hi": 5, "amount": 90}), json!({"kind": "nope", "lo": 0, "hi": 5, "amount": 1})]
                .into_iter()
                .map(|o| match DeformMap::new(&o) {
                    Ok(m) => {
                        let r = m.apply(0.0, 0.0, 0.0);
                        json!([r[0], r[1], r[2]])
                    }
                    Err(e) => json!({"error": e}),
                })
                .collect();
        check(&mut bad, "mapErrors", &Value::Array(merr), "aeae2f7f70d0eeb2");
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn deform_points_refine_and_reader_match_the_js_under_node() {
        let mut bad: Vec<String> = Vec::new();
        let flat = [1.0, 2.0, 3.0, -4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 0.0, 0.0, 0.0, 10.0, -2.0, 3.0];
        let pts_o: Vec<Value> = [
            json!({"kind": "twist", "axis": [0, 0, 1], "origin": [1, 1, 1], "lo": 0, "hi": 8, "amount": 120, "symmetric": false, "turn": 0}),
            json!({"kind": "taper", "axis": [1, 0, 0], "lo": -5, "hi": 5, "amount": 0.5, "symmetric": true}),
            json!({"kind": "bulge", "axis": [0, 2, 0], "origin": [0, 0, 0], "lo": 0, "hi": 6, "amount": 2, "symmetric": false}),
            json!({"kind": "stretch", "axis": [0, 0, 1], "origin": [0, 0, 0], "lo": -1, "hi": 5, "amount": 1.5, "symmetric": true}),
            json!({"kind": "bend", "axis": [1, 0, 0], "origin": [0, 0, 0], "lo": 0, "hi": 9, "amount": 45, "symmetric": false, "turn": 20}),
            json!({"kind": "bend", "axis": [0, 0, 1], "origin": [0, 0, 0], "lo": -2, "hi": 6, "amount": -30, "symmetric": true, "turn": -15}),
        ]
        .into_iter()
        .map(|o| Value::Array(deform_points(&flat, &o).into_iter().map(|x| jv::num(r9(x))).collect()))
        .collect();
        check(&mut bad, "points", &Value::Array(pts_o), "325e53b3faf1d0ec");
        let reach: Vec<Value> = [
            json!({"axis": [1, 0, 0], "origin": [0, 0, 0], "lo": 0, "hi": 9, "amount": 45, "symmetric": false, "turn": 20}),
            json!({"axis": [0, 0, 1], "origin": [0, 0, 0], "lo": -2, "hi": 6, "amount": -30, "symmetric": true, "turn": -15}),
            json!({"axis": [0, 0, 1], "origin": [1, 1, 1], "lo": 0, "hi": 8, "amount": 90, "symmetric": false, "turn": 0}),
        ]
        .into_iter()
        .map(|o| {
            let r = bend_reach(&flat, &o);
            json!({"R": r9(jv::n(&r, "R")), "reach": r9(jv::n(&r, "reach"))})
        })
        .collect();
        check(&mut bad, "reach", &Value::Array(reach), "4ab335b7cc8715dc");
        let box_mesh = json!({
            "positions": [0, 0, 0, 4, 0, 0, 0, 4, 0, 4, 4, 0, 0, 0, 3, 4, 0, 3, 0, 4, 3, 4, 4, 3],
            "indices": [0, 1, 2, 1, 3, 2, 4, 5, 6, 5, 7, 6, 0, 1, 4, 1, 5, 4]
        });
        let ref_case = |max_edge: f64, o: Value| -> Value {
            match refine(&box_mesh, max_edge, &o) {
                Ok(r) => {
                    let pos: Vec<Value> =
                        jv::arr(r.get("positions")).iter().map(|x| jv::num(r9(jv::as_num(Some(x)).unwrap_or(0.0)))).collect();
                    json!({"positions": pos, "indices": r.get("indices").cloned().unwrap_or(Value::Null), "parent": r.get("parent").cloned().unwrap_or(Value::Null), "passes": r.get("passes").cloned().unwrap_or(Value::Null)})
                }
                Err(e) => json!({"error": e.message, "tooMany": true, "tris": e.tris}),
            }
        };
        let refs = json!([
            ref_case(2.0, json!({"axis": [0, 0, 1], "origin": [0, 0, 0], "lo": 1, "hi": 2.5, "maxTris": 1000})),
            ref_case(1.0, json!({"axis": [1, 0, 0], "origin": [0, 0, 0], "lo": 0.5, "hi": 3.5, "maxTris": 1000})),
            ref_case(10.0, json!({"axis": [0, 0, 1], "origin": [0, 0, 0], "lo": 0, "hi": 3, "maxTris": 1000})),
        ]);
        check(&mut bad, "refine", &refs, "b12a8294523aa15d");
        let too_many = ref_case(0.5, json!({"axis": [0, 0, 1], "origin": [0, 0, 0], "lo": 0, "hi": 3, "maxTris": 4}));
        check(&mut bad, "refineTooMany", &too_many, "4f6841ddc76d8d16");
        let fine: Vec<Value> = [
            (dd(json!({})), 100.0),
            (dd(json!({"kind": "twist", "amount": 360})), 100.0),
            (dd(json!({"kind": "bend", "amount": -180})), 50.0),
            (dd(json!({"kind": "taper"})), 10.0),
            (dd(json!({"kind": "twist", "amount": 6000})), 10.0),
            (dd(json!({"kind": "bulge"})), 0.5),
        ]
        .into_iter()
        .map(|(f, sp)| jv::num(r9(auto_fineness(&f, sp))))
        .collect();
        check(&mut bad, "fineness", &Value::Array(fine), "2f753fea8d781662");
        let fm = json!({"positions": [0, 0, 0, 10, 0, 0, 0, 10, 0, 10, 10, 4], "indices": [0, 1, 2, 1, 3, 2]});
        let fa: Vec<Value> = [
            face_axis_dir(&json!({"normal": [0, 0, 1], "point": [1, 2, 3], "tris": [0, 1]}), Some(&fm)),
            face_axis_dir(&json!({"normal": [0, 3, 4], "point": [1, 2, 3], "tris": []}), Some(&fm)),
            face_axis_dir(
                &json!({"normal": [0, 0, 2], "point": [0, 0, 0], "tris": [0]}),
                Some(&json!({"positions": fm["positions"], "indices": fm["indices"]})),
            ),
            face_axis_dir(&json!({"normal": [1, 0, 0], "point": [5, 5, 5], "tris": [1, 0]}), None),
            face_axis_dir(&json!({"normal": [0, 0, 0], "point": [0.123456789, -0.987654321, 2.0000005], "tris": []}), None),
        ]
        .into_iter()
        .collect();
        check(&mut bad, "faceAxis", &Value::Array(fa), "61867a11af5d8a0d");
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn deform_reader_matches_the_js_under_node() {
        let mut bad: Vec<String> = Vec::new();
        let base = json!({"id": "f2", "type": "deform", "name": "Deform1", "kind": "twist", "dir": {"kind": "world", "axis": "z"}, "lo": 0, "hi": 50, "amount": 90, "symmetric": false, "turn": 0, "fineness": 0});
        let cases: Vec<Value> = vec![
            base.clone(),
            merged(
                &base,
                vec![
                    ("kind", "bend".into()),
                    ("dir", json!({"kind": "line", "sketch": "f1", "entity": "l1"})),
                    ("lo", jv::num(-5.0)),
                    ("hi", jv::num(20.0)),
                    ("amount", jv::num(-120.0)),
                    ("symmetric", true.into()),
                    ("turn", jv::num(30.0)),
                    ("fineness", jv::num(2.5)),
                ],
            ),
            merged(&base, vec![("turn", Value::Null), ("fineness", Value::Null)]),
            merged(&base, vec![("turn", jv::num(45.0))]),
            merged(&base, vec![("dir", json!({"kind": "x"}))]),
            merged(&base, vec![("dir", Value::Null)]),
            merged(&base, vec![("kind", "x".into())]),
            merged(&base, vec![("lo", jv::num(60.0)), ("hi", jv::num(50.0))]),
            merged(&base, vec![("lo", Value::Null)]),
            merged(&base, vec![("amount", jv::num(4000.0))]),
            merged(&base, vec![("turn", jv::num(4000.0))]),
            merged(&base, vec![("fineness", jv::num(1e-4))]),
            merged(&base, vec![("symmetric", jv::num(1.0))]),
            merged(&base, vec![("kind", "taper".into()), ("amount", jv::num(0.001))]),
            merged(&base, vec![("kind", "bulge".into()), ("amount", jv::num(101.0))]),
            merged(&base, vec![("kind", "stretch".into()), ("amount", jv::num(0.5))]),
            merged(&base, vec![("kind", "taper".into()), ("amount", jv::num(2.0)), ("lo", jv::num(0.0)), ("hi", jv::num(10.0))]),
        ];
        let dr: Vec<Value> = cases.into_iter().map(read_feat).collect();
        check(&mut bad, "dread", &Value::Array(dr), "68a3b872652959ee");
        let deps: Vec<Value> = [
            json!({"type": "deform", "dir": {"kind": "line", "sketch": "f1", "entity": "l1"}}),
            json!({"type": "deform", "dir": {"kind": "axis", "feature": "f3"}}),
            json!({"type": "deform", "dir": {"kind": "ref", "feature": "f4"}}),
            json!({"type": "deform", "dir": {"kind": "world", "axis": "z"}}),
            json!({"type": "deform", "dir": null}),
            json!({"type": "helix", "dir": {"kind": "axis", "feature": "f3"}}),
        ]
        .into_iter()
        .map(|f| Value::Array(deform_deps(&f).into_iter().map(Value::from).collect()))
        .collect();
        check(&mut bad, "ddeps", &Value::Array(deps), "81d0352978f3145a");
        let raw = json!({"format": "partcraft", "version": 2, "name": "P", "features": [sk(), merged(&base, vec![("dir", json!({"kind": "line", "sketch": "f1", "entity": "l1"}))])]});
        let p = read_part(&raw).unwrap_or(Value::Null);
        check(&mut bad, "dpartDeps", &json!(depends_on(features(&p).get(1).unwrap_or(&Value::Null))), "6cc63ce74ebe036c");
        check(
            &mut bad,
            "duses",
            &json!([
                uses_deform(&json!({"features": [base]})),
                uses_deform(&json!({"features": [{"id": "f2", "type": "kerfbend"}]})),
                uses_deform(&json!({"features": []}))
            ]),
            "c204bce9b47f96e5",
        );
        assert!(bad.is_empty(), "{bad:?}");
    }
}
