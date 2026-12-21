//! cc-usd geometry reading (app/usd/geom.js): transform ops, values at a time, meshes with their primvars, the built-in
//! shapes, visibility and purpose, and the stage's units and up axis turned into metres, Z up. Prim and stage data
//! are JSON objects with the composed stage's fields (`props` keyed by name, each CProp carrying `value`,
//! `timeSamples`, `meta` and `typeName`).

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::js::{cos, hypot, sin};
use crate::usd_sdf::path;
use serde_json::{Map, Value, json};

pub const IDENTITY: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

pub fn arr16_to_value(a: &[f64; 16]) -> Value {
    json!(a.to_vec())
}

/// `mul(a, b)`: a·b in column-vector terms (apply b first).
pub fn mul(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    let mut o = [0.0f64; 16];
    for c in 0..4 {
        for r in 0..4 {
            o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
        }
    }
    o
}

/// `invert(m)` (singular or non-finite determinant → identity).
pub fn invert(m: &[f64; 16]) -> [f64; 16] {
    let a = m;
    let mut inv = [0.0f64; 16];
    inv[0] = a[5] * a[10] * a[15] - a[5] * a[11] * a[14] - a[9] * a[6] * a[15] + a[9] * a[7] * a[14] + a[13] * a[6] * a[11]
        - a[13] * a[7] * a[10];
    inv[4] = -a[4] * a[10] * a[15] + a[4] * a[11] * a[14] + a[8] * a[6] * a[15] - a[8] * a[7] * a[14] - a[12] * a[6] * a[11]
        + a[12] * a[7] * a[10];
    inv[8] =
        a[4] * a[9] * a[15] - a[4] * a[11] * a[13] - a[8] * a[5] * a[15] + a[8] * a[7] * a[13] + a[12] * a[5] * a[11] - a[12] * a[7] * a[9];
    inv[12] = -a[4] * a[9] * a[14] + a[4] * a[10] * a[13] + a[8] * a[5] * a[14] - a[8] * a[6] * a[13] - a[12] * a[5] * a[10]
        + a[12] * a[6] * a[9];
    inv[1] = -a[1] * a[10] * a[15] + a[1] * a[11] * a[14] + a[9] * a[2] * a[15] - a[9] * a[3] * a[14] - a[13] * a[2] * a[11]
        + a[13] * a[3] * a[10];
    inv[5] = a[0] * a[10] * a[15] - a[0] * a[11] * a[14] - a[8] * a[2] * a[15] + a[8] * a[3] * a[14] + a[12] * a[2] * a[11]
        - a[12] * a[3] * a[10];
    inv[9] = -a[0] * a[9] * a[15] + a[0] * a[11] * a[13] + a[8] * a[1] * a[15] - a[8] * a[3] * a[13] - a[12] * a[1] * a[11]
        + a[12] * a[3] * a[9];
    inv[13] =
        a[0] * a[9] * a[14] - a[0] * a[10] * a[13] - a[8] * a[1] * a[14] + a[8] * a[2] * a[13] + a[12] * a[1] * a[10] - a[12] * a[2] * a[9];
    inv[2] =
        a[1] * a[6] * a[15] - a[1] * a[7] * a[14] - a[5] * a[2] * a[15] + a[5] * a[3] * a[14] + a[13] * a[2] * a[7] - a[13] * a[3] * a[6];
    inv[6] =
        -a[0] * a[6] * a[15] + a[0] * a[7] * a[14] + a[4] * a[2] * a[15] - a[4] * a[3] * a[14] - a[12] * a[2] * a[7] + a[12] * a[3] * a[6];
    inv[10] =
        a[0] * a[5] * a[15] - a[0] * a[7] * a[13] - a[4] * a[1] * a[15] + a[4] * a[3] * a[13] + a[12] * a[1] * a[7] - a[12] * a[3] * a[5];
    inv[14] =
        -a[0] * a[5] * a[14] + a[0] * a[6] * a[13] + a[4] * a[1] * a[14] - a[4] * a[2] * a[13] - a[12] * a[1] * a[6] + a[12] * a[2] * a[5];
    inv[3] =
        -a[1] * a[6] * a[11] + a[1] * a[7] * a[10] + a[5] * a[2] * a[11] - a[5] * a[3] * a[10] - a[9] * a[2] * a[7] + a[9] * a[3] * a[6];
    inv[7] =
        a[0] * a[6] * a[11] - a[0] * a[7] * a[10] - a[4] * a[2] * a[11] + a[4] * a[3] * a[10] + a[8] * a[2] * a[7] - a[8] * a[3] * a[6];
    inv[11] =
        -a[0] * a[5] * a[11] + a[0] * a[7] * a[9] + a[4] * a[1] * a[11] - a[4] * a[3] * a[9] - a[8] * a[1] * a[7] + a[8] * a[3] * a[5];
    inv[15] = a[0] * a[5] * a[10] - a[0] * a[6] * a[9] - a[4] * a[1] * a[10] + a[4] * a[2] * a[9] + a[8] * a[1] * a[6] - a[8] * a[2] * a[5];
    let det = a[0] * inv[0] + a[1] * inv[4] + a[2] * inv[8] + a[3] * inv[12];
    if det == 0.0 || !det.is_finite() {
        return IDENTITY;
    }
    for x in inv.iter_mut() {
        *x /= det;
    }
    inv
}

/// `transformPoint(m, p)`.
pub fn transform_point(m: &[f64; 16], p: [f64; 3]) -> [f64; 3] {
    let (x, y, z) = (p[0], p[1], p[2]);
    let w0 = m[3] * x + m[7] * y + m[11] * z + m[15];
    let w = if w0 == 0.0 || w0.is_nan() { 1.0 } else { w0 };
    [
        (m[0] * x + m[4] * y + m[8] * z + m[12]) / w,
        (m[1] * x + m[5] * y + m[9] * z + m[13]) / w,
        (m[2] * x + m[6] * y + m[10] * z + m[14]) / w,
    ]
}

fn translate(t: [f64; 3]) -> [f64; 16] {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, t[0], t[1], t[2], 1.0]
}

fn scale_m(s: [f64; 3]) -> [f64; 16] {
    [s[0], 0.0, 0.0, 0.0, 0.0, s[1], 0.0, 0.0, 0.0, 0.0, s[2], 0.0, 0.0, 0.0, 0.0, 1.0]
}

fn rot(axis: char, deg: f64) -> [f64; 16] {
    let a = (deg * std::f64::consts::PI) / 180.0;
    let c = cos(a);
    let s = sin(a);
    match axis {
        'X' => [1.0, 0.0, 0.0, 0.0, 0.0, c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0],
        'Y' => [c, 0.0, -s, 0.0, 0.0, 1.0, 0.0, 0.0, s, 0.0, c, 0.0, 0.0, 0.0, 0.0, 1.0],
        _ => [c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
    }
}

/// `quatMatrix(q)`: [w, x, y, z] → rotation matrix (normalised).
pub fn quat_matrix(q: [f64; 4]) -> [f64; 16] {
    let (mut w, mut x, mut y, mut z) = (q[0], q[1], q[2], q[3]);
    let h = hypot(hypot(hypot(w, x), y), z);
    let n = if h == 0.0 || h.is_nan() { 1.0 } else { h };
    w /= n;
    x /= n;
    y /= n;
    z /= n;
    [
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y + w * z),
        2.0 * (x * z - w * y),
        0.0,
        2.0 * (x * y - w * z),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z + w * x),
        0.0,
        2.0 * (x * z + w * y),
        2.0 * (y * z - w * x),
        1.0 - 2.0 * (x * x + y * y),
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ]
}

#[allow(dead_code)]
fn fnum(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64)
}

fn fvec(v: Option<&Value>) -> Vec<f64> {
    v.and_then(Value::as_array).into_iter().flatten().filter_map(|x| x.as_f64()).collect()
}

fn fvec3(v: Option<&Value>, d: [f64; 3]) -> [f64; 3] {
    let a = fvec(v);
    [a.first().copied().unwrap_or(d[0]), a.get(1).copied().unwrap_or(d[1]), a.get(2).copied().unwrap_or(d[2])]
}

fn fvec4(v: Option<&Value>) -> [f64; 4] {
    let a = fvec(v);
    [
        a.first().copied().unwrap_or(0.0),
        a.get(1).copied().unwrap_or(0.0),
        a.get(2).copied().unwrap_or(0.0),
        a.get(3).copied().unwrap_or(0.0),
    ]
}

fn fvec16(v: Option<&Value>) -> [f64; 16] {
    let a = fvec(v);
    let mut o = [0.0f64; 16];
    for i in 0..16 {
        o[i] = a.get(i).copied().unwrap_or(0.0);
    }
    o
}

fn props_of<'a>(prim: &'a Value) -> Option<&'a Map<String, Value>> {
    prim.get("props").and_then(Value::as_object)
}

fn prop_of<'a>(prim: &'a Value, name: &str) -> Option<&'a Value> {
    props_of(prim)?.get(name)
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}

/// `valueAt(prop, time)`: an attribute's value at `time` (none → the default, else the first sample).
pub fn value_at(prop: Option<&Value>, time: Option<f64>) -> Option<Value> {
    let prop = prop?;
    if prop.is_null() {
        return None;
    }
    let ts = prop.get("timeSamples").and_then(Value::as_array).filter(|a| !a.is_empty());
    let default = prop.get("value").filter(|v| !v.is_null()).cloned();
    let Some(ts) = ts else { return default };
    let sample =
        |i: usize| -> Option<Value> { ts.get(i).and_then(Value::as_array).and_then(|e| e.get(1)).filter(|v| !v.is_null()).cloned() };
    let stime =
        |i: usize| -> f64 { ts.get(i).and_then(Value::as_array).and_then(|e| e.first()).and_then(Value::as_f64).unwrap_or(f64::NAN) };
    let Some(time) = time else {
        return default.or_else(|| sample(0));
    };
    if ts.len() == 1 {
        return if time <= stime(0) { sample(0) } else { sample(0) };
    }
    if time <= stime(0) {
        return sample(0);
    }
    if time >= stime(ts.len() - 1) {
        return sample(ts.len() - 1);
    }
    let mut i = 1usize;
    while i < ts.len() && stime(i) < time {
        i += 1;
    }
    if i >= ts.len() {
        return sample(ts.len() - 1);
    }
    let t0 = stime(i - 1);
    let t1 = stime(i);
    let a = sample(i - 1);
    let b = sample(i);
    let (a, b) = match (a, b) {
        (Some(a), Some(b)) => (a, b),
        (a, _) => return a,
    };
    let ta = a.get("t").and_then(Value::as_str).unwrap_or("");
    let tb = b.get("t").and_then(Value::as_str).unwrap_or("");
    if ta != tb || ta.starts_with("quat") || ta.contains("token") || ta == "bool" {
        return Some(a);
    }
    let av = a.get("v");
    let bv = b.get("v");
    if av.is_some_and(|x| x.is_string()) {
        return Some(a);
    }
    let u = (time - t0) / (t1 - t0);
    if let (Some(x), Some(y)) = (av.and_then(Value::as_f64), bv.and_then(Value::as_f64)) {
        return Some(json!({ "t": ta, "v": x + (y - x) * u }));
    }
    if let (Some(Value::Array(xa)), Some(Value::Array(ya))) = (av, bv) {
        if xa.len() == ya.len() {
            let out: Vec<Value> = xa
                .iter()
                .zip(ya.iter())
                .map(|(x, y)| json!(x.as_f64().unwrap_or(0.0) + (y.as_f64().unwrap_or(0.0) - x.as_f64().unwrap_or(0.0)) * u))
                .collect();
            return Some(json!({ "t": ta, "v": out }));
        }
    }
    Some(a)
}

fn num_at(prim: &Value, name: &str, time: Option<f64>, dflt: f64) -> f64 {
    match value_at(prop_of(prim, name), time).as_ref().and_then(|v| v.get("v")).and_then(Value::as_f64) {
        Some(x) => x,
        None => dflt,
    }
}

fn token_of(prim: &Value, name: &str, dflt: &str) -> String {
    match value_at(prop_of(prim, name), None).as_ref().and_then(|v| v.get("v")).and_then(Value::as_str) {
        Some(s) => s.to_string(),
        None => dflt.to_string(),
    }
}

#[allow(dead_code)]
fn string_of_prop(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) if truthy(v) => Some(s.clone()),
        _ => None,
    }
}

/// `localMatrix(prim, time)` → `{ m, reset }`.
pub fn local_matrix(prim: &Value, time: Option<f64>) -> Value {
    let order = value_at(prop_of(prim, "xformOpOrder"), time);
    let Some(order) = order else { return json!({ "m": IDENTITY.to_vec(), "reset": false }) };
    let mut m = IDENTITY;
    let mut reset = false;
    for raw in order.get("v").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        if raw == "!resetXformStack!" {
            reset = true;
            m = IDENTITY;
            continue;
        }
        let inverse = raw.starts_with("!invert!");
        let name = if inverse { &raw[8..] } else { raw };
        let Some(v) = value_at(prop_of(prim, name), time) else { continue };
        let kind = name.split(':').nth(1).unwrap_or("");
        let x = v.get("v");
        let op: Option<[f64; 16]> = if kind == "translate" {
            Some(translate(fvec3(x, [0.0; 3])))
        } else if kind == "scale" {
            Some(scale_m(fvec3(x, [0.0; 3])))
        } else if kind == "transform" {
            Some(fvec16(x))
        } else if kind == "orient" {
            Some(quat_matrix(fvec4(x)))
        } else if kind == "rotateX" || kind == "rotateY" || kind == "rotateZ" {
            Some(rot(kind.chars().last().unwrap_or('X'), x.and_then(Value::as_f64).unwrap_or(0.0)))
        } else if matches!(kind, "rotateXYZ" | "rotateXZY" | "rotateYXZ" | "rotateYZX" | "rotateZXY" | "rotateZYX") {
            let axes: Vec<char> = kind[6..].chars().collect();
            let xa = fvec3(x, [0.0; 3]);
            let ang = |c: char| -> f64 {
                match c {
                    'X' => xa[0],
                    'Y' => xa[1],
                    _ => xa[2],
                }
            };
            let o0 = rot(axes.first().copied().unwrap_or('X'), ang(axes.first().copied().unwrap_or('X')));
            let o1 = rot(axes.get(1).copied().unwrap_or('Y'), ang(axes.get(1).copied().unwrap_or('Y')));
            let o2 = rot(axes.get(2).copied().unwrap_or('Z'), ang(axes.get(2).copied().unwrap_or('Z')));
            Some(mul(&o2, &mul(&o1, &o0)))
        } else {
            None
        };
        if let Some(op) = op {
            m = mul(&m, &if inverse { invert(&op) } else { op });
        }
    }
    json!({ "m": m.to_vec(), "reset": reset })
}

fn find_prim<'a>(prim: &'a Value, p: &str) -> Option<&'a Value> {
    if prim.get("path").and_then(Value::as_str) == Some(p) {
        return Some(prim);
    }
    for c in prim.get("children").and_then(Value::as_array).into_iter().flatten() {
        if let Some(f) = find_prim(c, p) {
            return Some(f);
        }
    }
    None
}

/// A prim of a composed stage by path.
pub fn prim_at<'a>(stage: &'a Value, p: &str) -> Option<&'a Value> {
    stage.get("root").and_then(|r| find_prim(r, p))
}

/// `worldMatrix(prim, time)`: the composed world matrix of the prim at `path`.
pub fn world_matrix(stage: &Value, path_str: &str, time: Option<f64>) -> [f64; 16] {
    let mut chain: Vec<[f64; 16]> = Vec::new();
    let mut p = path_str.to_string();
    while p != "/" {
        let Some(prim) = prim_at(stage, &p) else { break };
        let lm = local_matrix(prim, time);
        let m = fvec16(lm.get("m"));
        chain.push(m);
        if lm.get("reset").and_then(Value::as_bool) == Some(true) {
            break;
        }
        p = path::parent(&p);
    }
    let mut w = IDENTITY;
    for i in (0..chain.len()).rev() {
        w = mul(&w, &chain[i]);
    }
    w
}

/// `stageFrame(stage)`: stage space → metres, Z up.
pub fn stage_frame(stage: &Value) -> [f64; 16] {
    let meta = stage.get("meta");
    let mpu = meta.and_then(|m| m.get("metersPerUnit")).and_then(Value::as_f64);
    let s = mpu.filter(|v| *v > 0.0).unwrap_or(0.01);
    let m = scale_m([s, s, s]);
    if meta.and_then(|m| m.get("upAxis")).and_then(Value::as_str) == Some("Y") { mul(&rot('X', 90.0), &m) } else { m }
}

fn ancestor_paths(path_str: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut p = path_str.to_string();
    while p != "/" {
        if p.is_empty() {
            break;
        }
        out.push(p.clone());
        let next = path::parent(&p);
        if next == p {
            break;
        }
        p = next;
    }
    out
}

/// `visibleOf(prim, time)`: visibility inherits 'invisible'.
pub fn visible_of(stage: &Value, path_str: &str, _time: Option<f64>) -> bool {
    for p in ancestor_paths(path_str) {
        let Some(prim) = prim_at(stage, &p) else { continue };
        if token_of(prim, "visibility", "inherited") == "invisible" {
            return false;
        }
    }
    true
}

/// `purposeOf(prim)`.
pub fn purpose_of(stage: &Value, path_str: &str) -> String {
    for p in ancestor_paths(path_str) {
        let Some(prim) = prim_at(stage, &p) else { continue };
        let v = token_of(prim, "purpose", "default");
        if v != "default" {
            return v;
        }
    }
    "default".to_string()
}

fn meta_v<'a>(prop: &'a Value, name: &str) -> Option<&'a Value> {
    prop.get("meta")?.get(name)?.get("v")
}

fn primvar(prim: &Value, name: &str, time: Option<f64>) -> Option<Value> {
    let p = prop_of(prim, name)?;
    let v = value_at(Some(p), time)?;
    let vv = v.get("v");
    if !truthy(vv) {
        return None;
    }
    let vt = v.get("t").and_then(Value::as_str).unwrap_or("");
    let base = vt.replacen("[]", "", 1);
    let n: f64 = if base.chars().last().is_some_and(|c| c.is_ascii_digit()) && !base.starts_with("matrix") {
        base.chars().last().and_then(|c| c.to_digit(10)).unwrap_or(1) as f64
    } else {
        1.0
    };
    let ix = value_at(prop_of(prim, &format!("{name}:indices")), time);
    let es: f64 = match meta_v(p, "elementSize") {
        Some(Value::Number(num)) => {
            let x = num.as_f64().unwrap_or(1.0);
            if x != 0.0 && !x.is_nan() { x } else { 1.0 }
        }
        Some(Value::Bool(true)) => 1.0,
        Some(Value::String(s)) if !s.is_empty() => 1.0,
        _ => 1.0,
    };
    let interp = match meta_v(p, "interpolation") {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        _ => {
            if name == "normals" {
                "vertex".to_string()
            } else {
                "constant".to_string()
            }
        }
    };
    let ptype = p.get("typeName").cloned().unwrap_or(Value::Null);
    let indices = match ix {
        Some(x) => x.get("v").cloned().unwrap_or(Value::Null),
        None => Value::Null,
    };
    Some(json!({
        "values": vv.cloned().unwrap_or(Value::Null),
        "n": n,
        "interp": interp,
        "indices": indices,
        "type": ptype,
        "elementSize": es
    }))
}

fn to_i32_vec(v: Option<&Value>) -> Vec<i32> {
    v.and_then(Value::as_array).into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0) as i32).collect()
}

#[allow(dead_code)]
fn to_i64_vec(v: Option<&Value>) -> Vec<i64> {
    v.and_then(Value::as_array).into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0) as i64).collect()
}

/// `meshOf(prim, time)`: a Mesh's points/counts/indices, primvars, creases and flags, or a shape mesh, or null.
pub fn mesh_of(prim: &Value, time: Option<f64>) -> Option<Value> {
    let type_name = prim.get("typeName").and_then(Value::as_str).unwrap_or("");
    if type_name != "Mesh" {
        let mut m = shape_mesh(prim, time)?;
        let mut add: Vec<(String, Value)> = Vec::new();
        if let Some(props) = props_of(prim) {
            for name in props.keys() {
                if !name.starts_with("primvars:") || name.ends_with(":indices") {
                    continue;
                }
                if let Some(pv) = primvar(prim, name, time) {
                    if pv.get("interp").and_then(Value::as_str) == Some("constant") {
                        add.push((name[9..].to_string(), pv));
                    }
                }
            }
        }
        if let Some(pvmap) = m.get_mut("primvars").and_then(Value::as_object_mut) {
            for (k, pv) in add {
                pvmap.insert(k, pv);
            }
        }
        return Some(m);
    }
    let pts = value_at(prop_of(prim, "points"), time)?;
    let counts = value_at(prop_of(prim, "faceVertexCounts"), time)?;
    let idx = value_at(prop_of(prim, "faceVertexIndices"), time)?;
    let points = fvec(pts.get("v"));
    let n_pts = points.len() as f64 / 3.0;
    let ci = to_i32_vec(counts.get("v"));
    let ii = to_i32_vec(idx.get("v"));
    let mut total: i64 = 0;
    for c in &ci {
        if *c < 0 {
            return None;
        }
        total += i64::from(*c);
    }
    if total != ii.len() as i64 {
        return None;
    }
    for k in &ii {
        let kf = f64::from(*k);
        if kf < 0.0 || kf >= n_pts {
            return None;
        }
    }
    let mut primvars = Map::new();
    if let Some(props) = props_of(prim) {
        for name in props.keys() {
            if name.starts_with("primvars:") && !name.ends_with(":indices") {
                if let Some(pv) = primvar(prim, name, time) {
                    primvars.insert(name[9..].to_string(), pv);
                }
            }
        }
    }
    if let Some(nrm) = primvar(prim, "normals", time) {
        if !primvars.contains_key("normals") {
            primvars.insert("normals".to_string(), nrm);
        }
    }
    let holes = match value_at(prop_of(prim, "holeIndices"), time) {
        Some(h) => to_i32_vec(h.get("v")).into_iter().map(|x| json!(x)).collect(),
        None => Vec::new(),
    };
    let ci2 = value_at(prop_of(prim, "creaseIndices"), time);
    let cl = value_at(prop_of(prim, "creaseLengths"), time);
    let cs = value_at(prop_of(prim, "creaseSharpnesses"), time);
    let creases = match (ci2, cl) {
        (Some(a), Some(b)) => Some(json!({
            "indices": to_i32_vec(a.get("v")),
            "lengths": to_i32_vec(b.get("v")),
            "sharpness": cs.map(|s| to_i32_vec(s.get("v"))).unwrap_or_default()
        })),
        _ => None,
    };
    let left_handed = token_of(prim, "orientation", "rightHanded") == "leftHanded";
    let subdivision = token_of(prim, "subdivisionScheme", "catmullClark");
    let double_sided =
        value_at(prop_of(prim, "doubleSided"), time).as_ref().and_then(|v| v.get("v")).and_then(Value::as_bool) == Some(true);
    let mut out = Map::new();
    out.insert("points".to_string(), json!(points));
    out.insert("counts".to_string(), json!(ci));
    out.insert("indices".to_string(), json!(ii));
    out.insert("holes".to_string(), Value::Array(holes));
    out.insert("leftHanded".to_string(), json!(left_handed));
    out.insert("subdivision".to_string(), json!(subdivision));
    out.insert("creases".to_string(), creases.unwrap_or(Value::Null));
    out.insert("doubleSided".to_string(), json!(double_sided));
    out.insert("primvars".to_string(), Value::Object(primvars));
    Some(Value::Object(out))
}

const SEG: usize = 24;

fn shape_out(p: &[f64], c: &[i64], i: &[i64]) -> Value {
    let mut o = Map::new();
    o.insert("points".to_string(), json!(p));
    o.insert("counts".to_string(), json!(c));
    o.insert("indices".to_string(), json!(i));
    o.insert("holes".to_string(), json!([]));
    o.insert("leftHanded".to_string(), json!(false));
    o.insert("subdivision".to_string(), json!("none"));
    o.insert("creases".to_string(), Value::Null);
    o.insert("doubleSided".to_string(), json!(false));
    o.insert("primvars".to_string(), json!({}));
    o.insert("shape".to_string(), json!(true));
    Value::Object(o)
}

struct Builder {
    p: Vec<f64>,
    c: Vec<i64>,
    i: Vec<i64>,
}

impl Builder {
    fn new() -> Self {
        Builder { p: Vec::new(), c: Vec::new(), i: Vec::new() }
    }
    fn v(&mut self, x: f64, y: f64, z: f64) -> i64 {
        self.p.push(x);
        self.p.push(y);
        self.p.push(z);
        (self.p.len() / 3) as i64 - 1
    }
    fn quad(&mut self, a: i64, b: i64, c: i64, d: i64) {
        self.c.push(4);
        self.i.extend([a, b, c, d]);
    }
    fn tri(&mut self, a: i64, b: i64, c: i64) {
        self.c.push(3);
        self.i.extend([a, b, c]);
    }
}

fn axis_turn(mut mesh: Value, axis: &str) -> Value {
    if axis == "Z" {
        return mesh;
    }
    if let Some(arr) = mesh.get_mut("points").and_then(Value::as_array_mut) {
        let mut k = 0usize;
        while k + 2 < arr.len() {
            let x = arr[k].as_f64().unwrap_or(0.0);
            let y = arr[k + 1].as_f64().unwrap_or(0.0);
            let z = arr[k + 2].as_f64().unwrap_or(0.0);
            if axis == "X" {
                arr[k] = json!(z);
                arr[k + 1] = json!(x);
                arr[k + 2] = json!(y);
            } else {
                arr[k] = json!(y);
                arr[k + 1] = json!(z);
                arr[k + 2] = json!(x);
            }
            k += 3;
        }
    }
    mesh
}

/// `shapeMesh(prim, time)`: the built-in shapes as meshes (Cube, Sphere, Cylinder, Cone, Capsule, Plane).
pub fn shape_mesh(prim: &Value, time: Option<f64>) -> Option<Value> {
    let t = prim.get("typeName").and_then(Value::as_str).unwrap_or("");
    let mut b = Builder::new();
    if t == "Cube" {
        let s = num_at(prim, "size", time, 2.0) / 2.0;
        for (x, y, z) in [
            (-1.0, -1.0, -1.0),
            (1.0, -1.0, -1.0),
            (1.0, 1.0, -1.0),
            (-1.0, 1.0, -1.0),
            (-1.0, -1.0, 1.0),
            (1.0, -1.0, 1.0),
            (1.0, 1.0, 1.0),
            (-1.0, 1.0, 1.0),
        ] {
            b.v(x * s, y * s, z * s);
        }
        b.quad(0, 3, 2, 1);
        b.quad(4, 5, 6, 7);
        b.quad(0, 1, 5, 4);
        b.quad(1, 2, 6, 5);
        b.quad(2, 3, 7, 6);
        b.quad(3, 0, 4, 7);
        return Some(shape_out(&b.p, &b.c, &b.i));
    }
    if t == "Sphere" {
        let r = num_at(prim, "radius", time, 1.0);
        let rings = SEG / 2;
        let top = b.v(0.0, 0.0, r);
        let bot = b.v(0.0, 0.0, -r);
        let mut ring: Vec<Vec<i64>> = Vec::new();
        for i in 1..rings {
            let ph = (std::f64::consts::PI * i as f64) / rings as f64;
            let mut row = Vec::new();
            for j in 0..SEG {
                let th = (2.0 * std::f64::consts::PI * j as f64) / SEG as f64;
                row.push(b.v(r * sin(ph) * cos(th), r * sin(ph) * sin(th), r * cos(ph)));
            }
            ring.push(row);
        }
        for j in 0..SEG {
            let k = (j + 1) % SEG;
            b.tri(top, ring[0][j], ring[0][k]);
            for i in 0..ring.len() - 1 {
                b.quad(ring[i][j], ring[i + 1][j], ring[i + 1][k], ring[i][k]);
            }
            b.tri(bot, ring[ring.len() - 1][k], ring[ring.len() - 1][j]);
        }
        return Some(axis_turn(shape_out(&b.p, &b.c, &b.i), "Z"));
    }
    if t == "Cylinder" || t == "Cone" || t == "Capsule" {
        let dh = if t == "Capsule" { 1.0 } else { 2.0 };
        let dr = if t == "Capsule" { 0.5 } else { 1.0 };
        let h = num_at(prim, "height", time, dh);
        let r = num_at(prim, "radius", time, dr);
        let axis = token_of(prim, "axis", "Z");
        let z0 = -h / 2.0;
        let z1 = h / 2.0;
        let ring_at = |b: &mut Builder, z: f64, rr: f64| -> Vec<i64> {
            let mut row = Vec::new();
            for j in 0..SEG {
                let th = (2.0 * std::f64::consts::PI * j as f64) / SEG as f64;
                row.push(b.v(rr * cos(th), rr * sin(th), z));
            }
            row
        };
        if t == "Cone" {
            let base = ring_at(&mut b, z0, r);
            let apex = b.v(0.0, 0.0, z1);
            let c0 = b.v(0.0, 0.0, z0);
            for j in 0..SEG {
                let k = (j + 1) % SEG;
                b.tri(base[j], base[k], apex);
                b.tri(c0, base[k], base[j]);
            }
        } else if t == "Cylinder" {
            let base = ring_at(&mut b, z0, r);
            let a = ring_at(&mut b, z1, r);
            let c0 = b.v(0.0, 0.0, z0);
            let c1 = b.v(0.0, 0.0, z1);
            for j in 0..SEG {
                let k = (j + 1) % SEG;
                b.quad(base[j], base[k], a[k], a[j]);
                b.tri(c0, base[k], base[j]);
                b.tri(c1, a[j], a[k]);
            }
        } else {
            let mut rings: Vec<Vec<i64>> = Vec::new();
            let half = SEG / 4;
            for i in (0..=half).rev() {
                let ph = (std::f64::consts::PI / 2.0) * (i as f64 / half as f64);
                rings.push(ring_at(&mut b, z0 - r * sin(ph), r * cos(ph)));
            }
            for i in 0..=half {
                let ph = (std::f64::consts::PI / 2.0) * (i as f64 / half as f64);
                rings.push(ring_at(&mut b, z1 + r * sin(ph), r * cos(ph)));
            }
            for i in 0..rings.len() - 1 {
                for j in 0..SEG {
                    let k = (j + 1) % SEG;
                    b.quad(rings[i][j], rings[i][k], rings[i + 1][k], rings[i + 1][j]);
                }
            }
        }
        return Some(axis_turn(shape_out(&b.p, &b.c, &b.i), &axis));
    }
    if t == "Plane" {
        let w = num_at(prim, "width", time, 2.0) / 2.0;
        let l = num_at(prim, "length", time, 2.0) / 2.0;
        b.v(-w, -l, 0.0);
        b.v(w, -l, 0.0);
        b.v(w, l, 0.0);
        b.v(-w, l, 0.0);
        b.quad(0, 1, 2, 3);
        let axis = token_of(prim, "axis", "Z");
        return Some(axis_turn(shape_out(&b.p, &b.c, &b.i), &axis));
    }
    None
}

#[cfg(test)]
mod tests {

    /// Whole-valued numbers written as integers on both sides (the oracle JSON has `4`, serde_json writes `4.0`).
    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }
    fn nj<T: serde::Serialize>(v: &T) -> Value {
        norm(&serde_json::to_value(v).unwrap_or(Value::Null))
    }
    macro_rules! eqj {
         ($a:expr, $b:expr $(, $m:expr)?) => { std::assert_eq!(nj(&$a), nj(&$b) $(, $m)?) };
    }
    use super::*;
    use serde_json::json;

    fn near(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }

    fn prop(name: &str, type_name: &str, value: Value, ts: Option<Value>, meta: Value) -> Value {
        json!({ "name": name, "typeName": type_name, "value": value, "timeSamples": ts.unwrap_or(Value::Null), "meta": meta })
    }

    fn near_vec(a: &[f64], b: &[f64], t: f64) {
        eqj!(a.len(), b.len());
        for (x, y) in a.iter().zip(b) {
            near(*x, *y, t);
        }
    }

    #[test]
    fn geom_matrices_values_oracle() {
        let a = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 2.0, 3.0, 1.0];
        let b = [2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        eqj!(mul(&a, &b).to_vec(), vec![2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 1.0, 2.0, 3.0, 1.0]);
        let inv = invert(&[2.0, 0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 0.0, 5.0, 0.0, 1.0, 2.0, 3.0, 1.0]);
        near_vec(&inv, &[0.5, 0.0, 0.0, 0.0, 0.0, 0.25, 0.0, 0.0, 0.0, 0.0, 0.2, 0.0, -0.5, -0.5, -0.6, 1.0], 1e-12);
        eqj!(invert(&[1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0]), IDENTITY);
        near_vec(
            &transform_point(&[2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 0.0, 2.0, 0.0, 10.0, 20.0, 30.0, 1.0], [1.0, 2.0, 3.0]),
            &[12.0, 24.0, 36.0],
            0.0,
        );
        eqj!(quat_matrix([1.0, 0.0, 0.0, 0.0]), IDENTITY);
        let q = quat_matrix([0.7071067811865476, 0.0, 0.7071067811865476, 0.0]);
        near_vec(
            &q,
            &[
                2.220446049250313e-16,
                0.0,
                -0.9999999999999998,
                0.0,
                0.0,
                1.0,
                0.0,
                0.0,
                0.9999999999999998,
                0.0,
                2.220446049250313e-16,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
            ],
            1e-15,
        );
        // values at a time
        let held = prop("a", "double", json!({"t": "double", "v": 5}), None, json!({}));
        eqj!(value_at(Some(&held), Some(1.0)), Some(json!({"t": "double", "v": 5})));
        let tsd = prop(
            "a",
            "double",
            json!({"t": "double", "v": 2}),
            Some(json!([[0, {"t": "double", "v": 2}], [2, {"t": "double", "v": 6}]])),
            json!({}),
        );
        eqj!(value_at(Some(&tsd), Some(1.0)), Some(json!({"t": "double", "v": 4})));
        let tsv = prop(
            "a",
            "double",
            json!({"t": "double", "v": null}),
            Some(json!([[1, {"t": "double", "v": 3}], [2, {"t": "double", "v": 5}]])),
            json!({}),
        );
        eqj!(value_at(Some(&tsv), Some(0.0)), Some(json!({"t": "double", "v": 3})));
        eqj!(value_at(Some(&tsv), Some(5.0)), Some(json!({"t": "double", "v": 5})));
        eqj!(value_at(Some(&tsv), None), Some(json!({"t": "double", "v": null})));
        let tst = prop(
            "a",
            "token",
            json!({"t": "token", "v": null}),
            Some(json!([[1, {"t": "token", "v": "x"}], [2, {"t": "token", "v": "y"}]])),
            json!({}),
        );
        eqj!(value_at(Some(&tst), Some(1.5)), Some(json!({"t": "token", "v": "x"})));
        let tsv3 = prop(
            "a",
            "float3",
            json!({"t": "float3", "v": null}),
            Some(json!([[0, {"t": "float3", "v": [0, 0, 0]}], [2, {"t": "float3", "v": [4, 8, 12]}]])),
            json!({}),
        );
        eqj!(value_at(Some(&tsv3), Some(1.0)), Some(json!({"t": "float3", "v": [2, 4, 6]})));
        eqj!(value_at(Some(&tsv3), None), Some(json!({"t": "float3", "v": null})));
    }

    #[test]
    fn geom_stage_mesh_shapes_oracle() {
        let world_props = json!({});
        let cube = json!({
            "path": "/World/Cube", "name": "Cube", "typeName": "Cube", "meta": {},
            "props": {
                "size": prop("size", "double", json!({"t":"double","v":4}), None, json!({})),
                "xformOpOrder": prop("xformOpOrder", "token[]", json!({"t":"token[]","v":["xformOp:translate","xformOp:scale","xformOp:rotateZ"]}), None, json!({})),
                "xformOp:translate": prop("xformOp:translate", "double3", json!({"t":"double3","v":[10,20,30]}), None, json!({})),
                "xformOp:scale": prop("xformOp:scale", "double3", json!({"t":"double3","v":[2,3,4]}), None, json!({})),
                "xformOp:rotateZ": prop("xformOp:rotateZ", "double", json!({"t":"double","v":90}), None, json!({})),
                "visibility": prop("visibility", "token", json!({"t":"token","v":"inherited"}), None, json!({})),
                "purpose": prop("purpose", "token", json!({"t":"token","v":"render"}), None, json!({})),
                "primvars:displayColor": prop("primvars:displayColor", "color3f[]", json!({"t":"color3f[]","v":[[1,0,0]]}), None, json!({"interpolation":{"t":"token","v":"constant"}}))
            },
            "children": []
        });
        let world =
            json!({ "path": "/World", "name": "World", "typeName": "Xform", "props": world_props, "meta": {}, "children": [cube.clone()] });
        let stage = json!({ "meta": { "metersPerUnit": 1, "upAxis": "Y" }, "root": json!({ "path": "/", "name": "", "typeName": "", "props": {}, "meta": {}, "children": [world] }) });
        let local = local_matrix(&cube, Some(0.0));
        let lm: Vec<f64> = fvec(local.get("m"));
        near_vec(
            &lm,
            &[1.2246467991473532e-16, 3.0, 0.0, 0.0, -2.0, 1.8369701987210297e-16, 0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 10.0, 20.0, 30.0, 1.0],
            1e-12,
        );
        eqj!(local["reset"], json!(false));
        near_vec(&world_matrix(&stage, "/World/Cube", Some(0.0)), &lm, 1e-12);
        let fy = stage_frame(&stage);
        near_vec(
            &fy,
            &[1.0, 0.0, 0.0, 0.0, 0.0, 6.123233995736766e-17, 1.0, 0.0, 0.0, -1.0, 6.123233995736766e-17, 0.0, 0.0, 0.0, 0.0, 1.0],
            1e-12,
        );
        let stage_z = json!({ "meta": { "metersPerUnit": 0.01, "upAxis": "Z" }, "root": json!({ "path": "/", "children": [] }) });
        near_vec(&stage_frame(&stage_z), &[0.01, 0.0, 0.0, 0.0, 0.0, 0.01, 0.0, 0.0, 0.0, 0.0, 0.01, 0.0, 0.0, 0.0, 0.0, 1.0], 1e-15);
        assert!(visible_of(&stage, "/World/Cube", Some(0.0)));
        eqj!(purpose_of(&stage, "/World/Cube"), "render");
        // cube shape mesh
        let cm = shape_mesh(&cube, Some(0.0)).unwrap_or(Value::Null);
        eqj!(cm["points"].as_array().map_or(0, Vec::len), 24);
        eqj!(cm["points"][0], json!(-2.0));
        eqj!(cm["counts"], json!([4, 4, 4, 4, 4, 4]));
        eqj!(cm["indices"], json!([0, 3, 2, 1, 4, 5, 6, 7, 0, 1, 5, 4, 1, 2, 6, 5, 2, 3, 7, 6, 3, 0, 4, 7]));
        eqj!(cm["shape"], json!(true));
        eqj!(cm["subdivision"], json!("none"));
        eqj!(cm["creases"], Value::Null);
        // meshOf on a shape adds constant primvars
        let cm2 = mesh_of(&cube, Some(0.0)).unwrap_or(Value::Null);
        eqj!(cm2["primvars"]["displayColor"]["values"], json!([[1, 0, 0]]));
        eqj!(cm2["primvars"]["displayColor"]["interp"], json!("constant"));
        eqj!(cm2["primvars"]["displayColor"]["type"], json!("color3f[]"));
        // custom mesh
        let mesh = json!({
            "path": "/M", "name": "M", "typeName": "Mesh", "meta": {},
            "props": {
                "points": prop("points", "point3f[]", json!({"t":"point3f[]","v":[0,0,0, 1,0,0, 1,1,0, 0,1,0]}), None, json!({})),
                "faceVertexCounts": prop("faceVertexCounts", "int[]", json!({"t":"int[]","v":[4]}), None, json!({})),
                "faceVertexIndices": prop("faceVertexIndices", "int[]", json!({"t":"int[]","v":[0,1,2,3]}), None, json!({})),
                "normals": prop("normals", "normal3f[]", json!({"t":"normal3f[]","v":[0,0,1, 0,0,1, 0,0,1, 0,0,1]}), None, json!({})),
                "primvars:st": prop("primvars:st", "texCoord2f[]", json!({"t":"texCoord2f[]","v":[[0,0],[1,0],[1,1],[0,1]]}), None, json!({"interpolation":{"t":"token","v":"vertex"}})),
                "holeIndices": prop("holeIndices", "int[]", json!({"t":"int[]","v":[2]}), None, json!({})),
                "creaseIndices": prop("creaseIndices", "int[]", json!({"t":"int[]","v":[0,1]}), None, json!({})),
                "creaseLengths": prop("creaseLengths", "int[]", json!({"t":"int[]","v":[2]}), None, json!({})),
                "creaseSharpnesses": prop("creaseSharpnesses", "float[]", json!({"t":"float[]","v":[3]}), None, json!({})),
                "orientation": prop("orientation", "token", json!({"t":"token","v":"leftHanded"}), None, json!({})),
                "subdivisionScheme": prop("subdivisionScheme", "token", json!({"t":"token","v":"loop"}), None, json!({})),
                "doubleSided": prop("doubleSided", "bool", json!({"t":"bool","v":true}), None, json!({}))
            }
        });
        let mm = mesh_of(&mesh, Some(0.0)).unwrap_or(Value::Null);
        eqj!(mm["points"], json!([0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 1, 0]));
        eqj!(mm["counts"], json!([4]));
        eqj!(mm["indices"], json!([0, 1, 2, 3]));
        eqj!(mm["holes"], json!([2]));
        eqj!(mm["leftHanded"], json!(true));
        eqj!(mm["subdivision"], json!("loop"));
        eqj!(mm["creases"], json!({"indices":[0,1],"lengths":[2],"sharpness":[3]}));
        eqj!(mm["doubleSided"], json!(true));
        eqj!(mm["primvars"]["st"]["interp"], json!("vertex"));
        eqj!(mm["primvars"]["st"]["n"], json!(1));
        eqj!(mm["primvars"]["st"]["indices"], Value::Null);
        eqj!(mm["primvars"]["normals"]["interp"], json!("vertex"));
        // bad meshes
        let mut bad = mesh.clone();
        bad["props"]["faceVertexCounts"]["value"]["v"] = json!([3]);
        assert!(mesh_of(&bad, Some(0.0)).is_none());
        let mut bad2 = mesh.clone();
        bad2["props"]["faceVertexIndices"]["value"]["v"] = json!([0, 1, 2, 9]);
        assert!(mesh_of(&bad2, Some(0.0)).is_none());
        // shapes summary
        let mk = |t: &str, props: Value| json!({ "path": "/S", "name": "S", "typeName": t, "props": props, "meta": {}, "children": [] });
        let sum = |m: &Value| -> (usize, f64, usize, usize, f64) {
            let pts = fvec(m.get("points"));
            let s: f64 = pts.iter().sum();
            (pts.len(), s, m["counts"].as_array().map_or(0, Vec::len), m["indices"].as_array().map_or(0, Vec::len), s)
        };
        let cube_s = shape_mesh(&mk("Cube", json!({})), Some(0.0)).unwrap_or(Value::Null);
        eqj!(sum(&cube_s).0, 24);
        eqj!(cube_s["points"][0], json!(-1.0));
        let sph = shape_mesh(&mk("Sphere", json!({})), Some(0.0)).unwrap_or(Value::Null);
        eqj!(sum(&sph).0, 798);
        eqj!(sph["points"][0], json!(0.0));
        eqj!(sph["points"][2], json!(1.0));
        eqj!(sum(&sph).2, 288);
        eqj!(sum(&sph).3, 1104);
        let cyl = shape_mesh(&mk("Cylinder", json!({})), Some(0.0)).unwrap_or(Value::Null);
        eqj!(sum(&cyl).0, 150);
        eqj!(sum(&cyl).3, 240);
        let cone = shape_mesh(&mk("Cone", json!({})), Some(0.0)).unwrap_or(Value::Null);
        eqj!(sum(&cone).0, 78);
        let caps = shape_mesh(&mk("Capsule", json!({})), Some(0.0)).unwrap_or(Value::Null);
        eqj!(sum(&caps).0, 1008);
        let plane = shape_mesh(&mk("Plane", json!({})), Some(0.0)).unwrap_or(Value::Null);
        eqj!(sum(&plane).0, 12);
        assert!(shape_mesh(&mk("Unknown", json!({})), Some(0.0)).is_none());
        let cyl_x = shape_mesh(
            &mk(
                "Cylinder",
                json!({
                    "height": prop("height","double",json!({"t":"double","v":4}),None,json!({})),
                    "radius": prop("radius","double",json!({"t":"double","v":2}),None,json!({})),
                    "axis": prop("axis","token",json!({"t":"token","v":"X"}),None,json!({}))
                }),
            ),
            Some(0.0),
        )
        .unwrap_or(Value::Null);
        eqj!(cyl_x["points"][0], json!(-2.0));
        near(cyl_x["points"][1].as_f64().unwrap_or(0.0), 2.0, 1e-12);
        near(cyl_x["points"][5].as_f64().unwrap_or(0.0), 0.5176380902050415, 1e-12);
        let sph2 = shape_mesh(
            &mk(
                "Sphere",
                json!({
                    "radius": prop("radius","double",json!({"t":"double","v":2}),None,json!({}))
                }),
            ),
            Some(0.0),
        )
        .unwrap_or(Value::Null);
        eqj!(sph2["points"][0], json!(0.0));
        eqj!(sph2["points"][2], json!(2.0));
        near(sph2["points"][6].as_f64().unwrap_or(0.0), 0.5176380902050415, 1e-12);
    }
}
