//! emboss.js — 0.13 ORS4.26: the Emboss feature's data and its surface mapping. `emboss { sketch: id, faces: [FaceRef],
//! mode: 'raised' | 'cut' | 'flush', depth (mm), method: 'project' | 'wrap', angle (°), shift (mm), centre, mirrored,
//! way: 'tube' | 'ring', chain }`. Built by the mesh kernel (emboss-mesh.js, open).

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::re;
use crate::readers::{self as rd, Ctx};
use serde_json::Value;
use std::collections::HashMap;

pub const EMBOSS_MODES: [&str; 3] = ["raised", "cut", "flush"];
pub const EMBOSS_METHODS: [&str; 2] = ["project", "wrap"];
pub const EMBOSS_WAYS: [&str; 2] = ["tube", "ring"];
pub const HEX_COLOUR: &str = "^#[0-9a-f]{6}$";

/// `HEX_COLOUR.test(s)` (/i): `#rrggbb`.
pub fn hex_colour(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(u8::is_ascii_hexdigit)
}

fn fin(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}

/// `embossProblem(f)`: the one thing wrong with the numbers, as a language key, or None.
pub fn emboss_problem(f: &Value) -> Option<&'static str> {
    if !f.get("mode").and_then(Value::as_str).is_some_and(|s| EMBOSS_MODES.contains(&s)) {
        return Some("emboss.err.mode");
    }
    if !f.get("method").and_then(Value::as_str).is_some_and(|s| EMBOSS_METHODS.contains(&s)) {
        return Some("emboss.err.method");
    }
    if let Some(fc) = f.get("fillColor")
        && !fc.as_str().is_some_and(hex_colour)
    {
        return Some("emboss.err.fill_color");
    }
    if let Some(w) = f.get("way")
        && !w.as_str().is_some_and(|s| EMBOSS_WAYS.contains(&s))
    {
        return Some("emboss.err.way");
    }
    if let Some(m) = f.get("mirrored")
        && !m.is_boolean()
    {
        return Some("emboss.err.flag");
    }
    if let Some(c) = f.get("chain")
        && !c.is_boolean()
    {
        return Some("emboss.err.flag");
    }
    if !fin(f.get("depth"), 1e-4, 1e3) {
        return Some("emboss.err.depth");
    }
    let angle = match f.get("angle") {
        None | Some(Value::Null) => Some(0.0),
        Some(v) => jv::as_num(Some(v)),
    };
    if !angle.is_some_and(|a| a.is_finite() && (-3600.0..=3600.0).contains(&a)) {
        return Some("emboss.err.angle");
    }
    let shift = match f.get("shift") {
        None | Some(Value::Null) => Some(0.0),
        Some(v) => jv::as_num(Some(v)),
    };
    if !shift.is_some_and(|s| s.is_finite() && (-1e5..=1e5).contains(&s)) {
        return Some("emboss.err.shift");
    }
    None
}

/// `readEmboss(f, g, c)`.
pub fn read_emboss(f: &Value, g: &mut Value, c: &Ctx) -> Result<(), String> {
    let gname = js::string_of(g.get("name"));
    let need = |ok: bool, key: &str| if ok { Ok(()) } else { Err(t(key, &[("name", F::S(gname.clone()))])) };
    need(jv::as_arr(f.get("faces")).is_some_and(|a| a.len() <= 500), "model.file.bad.its_face_list")?;
    let mut faces = Vec::new();
    for r in jv::arr(f.get("faces")) {
        let ok =
            jv::truthy(Some(r)) && rd::good_name(r.get("name")) && re::name_features(jv::s(r, "name")).iter().all(|x| c.ids.contains(x));
        need(ok, "model.file.bad.a_face_reference")?;
        need(r.get("at").is_none() || rd::vec3_abs(r.get("at")), "model.file.bad.a_face_position")?;
        let mut o = jv::obj(vec![("name", r.get("name").cloned().unwrap_or(Value::Null))]);
        if jv::truthy(r.get("at")) {
            jv::set(&mut o, "at", Value::Array(jv::arr(r.get("at")).to_vec()));
        }
        faces.push(o);
    }
    jv::set(g, "faces", Value::Array(faces));
    if let Some(v) = f.get("mode") {
        jv::set(g, "mode", v.clone());
    }
    if let Some(fc) = f.get("fillColor") {
        let v = match fc.as_str() {
            Some(s) => Value::String(s.to_lowercase()),
            None => fc.clone(),
        };
        jv::set(g, "fillColor", v);
    }
    if let Some(v) = f.get("depth") {
        jv::set(g, "depth", v.clone());
    }
    if let Some(v) = f.get("method") {
        jv::set(g, "method", v.clone());
    }
    jv::set(g, "angle", f.get("angle").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| jv::num(0.0)));
    jv::set(g, "shift", f.get("shift").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| jv::num(0.0)));
    jv::set(g, "centre", (!matches!(f.get("centre"), Some(Value::Bool(false)))).into());
    jv::set(g, "mirrored", matches!(f.get("mirrored"), Some(Value::Bool(true))).into());
    jv::set(g, "way", f.get("way").filter(|v| !v.is_null()).cloned().unwrap_or_else(|| Value::String("tube".into())));
    jv::set(g, "chain", matches!(f.get("chain"), Some(Value::Bool(true))).into());
    need(emboss_problem(g).is_none(), "emboss.file.bad.size")?;
    Ok(())
}

/// `inlaysOf(part, regen)`: the inlay pieces of a rebuild, one per Flush face that built.
pub fn inlays_of(part: &Value, results: &HashMap<String, Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for f in jv::arr(part.get("features")) {
        if jv::s(f, "type") != "emboss" || jv::s(f, "mode") != "flush" || jv::truthy(f.get("suppressed")) {
            continue;
        }
        let fid = js::str_of(f.get("id"));
        let Some(r) = results.get(&fid) else { continue };
        if jv::s(r, "status") != "ok" {
            continue;
        }
        let color = match f.get("fillColor").and_then(Value::as_str) {
            Some(c) if hex_colour(c) => c.to_lowercase(),
            _ => "#d93025".to_string(),
        };
        let fname = match f.get("name") {
            Some(v) if jv::truthy(Some(v)) => js::string_of(Some(v)),
            _ => "Emboss".to_string(),
        };
        for (i, q) in jv::arr(r.get("info").and_then(|x| x.get("inlays"))).iter().enumerate() {
            out.push(jv::obj(vec![
                ("id", format!("{fid}:{i}").into()),
                ("name", format!("{fname} inlay").into()),
                ("color", color.as_str().into()),
                ("positions", q.get("positions").cloned().unwrap_or(Value::Null)),
                ("indices", q.get("indices").cloned().unwrap_or(Value::Null)),
                ("volume", q.get("volume").cloned().unwrap_or(Value::Null)),
            ]));
        }
    }
    out
}

/// `usesEmboss(part)`.
pub fn uses_emboss(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| jv::s(f, "type") == "emboss")
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// `unit(a)`: normalised with the JS `|| 1` fallback for a zero vector.
pub fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = js::hypot3(a[0], a[1], a[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}

/// `refAxes(d)`: the reference direction round an axis d (unit) and the direction 90° on from it.
pub fn ref_axes(d: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let w = if d[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let x0 = unit(sub(w, mul(d, dot(w, d))));
    (x0, cross(d, x0))
}

fn arr3(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v.and_then(Value::as_array)?;
    if a.len() != 3 {
        return None;
    }
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
}

/// A round face's wrap mapping (`wrapMap`): (u, v) pattern mm from the placement point, t along the normal.
pub struct WrapMap {
    pub cone: bool,
    pub o: [f64; 3],
    pub d: [f64; 3],
    pub x0: [f64; 3],
    pub y0: [f64; 3],
    pub r: f64,
    pub k: f64,
    pub sn: f64,
    pub cs: f64,
    pub sigma: f64,
    pub theta0: f64,
    pub s0: f64,
    pub flip: bool,
}

impl WrapMap {
    pub fn radial(&self, th: f64) -> [f64; 3] {
        add(mul(self.x0, js::cos(th)), mul(self.y0, js::sin(th)))
    }
    fn dev(&self, u0: f64, v0: f64) -> (f64, f64) {
        let u = if self.flip { -u0 } else { u0 };
        let y = self.s0 + if self.flip { -v0 } else { v0 };
        (js::hypot(&[u, y]), js::atan2(u, y))
    }
    /// `angleOf` for a cylinder (u) or a cone (u, v).
    pub fn angle_of(&self, u: f64, v: f64) -> f64 {
        if !self.cone {
            self.theta0 + self.sigma * if self.flip { -u } else { u } / self.r
        } else {
            let (_, phi) = self.dev(u, v);
            self.theta0 + self.sigma * phi / self.sn
        }
    }
    fn out(&self, th: f64) -> [f64; 3] {
        add(mul(self.radial(th), self.cs), mul(self.d, -self.sn))
    }
    /// `at(u, v, t)`.
    pub fn at(&self, u: f64, v: f64, tt: f64) -> [f64; 3] {
        if !self.cone {
            let th = self.angle_of(u, v);
            let rad = self.radial(th);
            add(add(self.o, mul(self.d, self.s0 + if self.flip { -v } else { v })), mul(rad, self.r + self.sigma * tt))
        } else {
            let (rho, _) = self.dev(u, v);
            let th = self.angle_of(u, v);
            let p = add(self.o, add(mul(self.d, rho * self.cs), mul(self.radial(th), rho * self.sn)));
            add(p, mul(self.out(th), self.sigma * tt))
        }
    }
    /// `normal(u, v)`.
    pub fn normal(&self, u: f64, v: f64) -> [f64; 3] {
        if !self.cone { mul(self.radial(self.angle_of(u, v)), self.sigma) } else { mul(self.out(self.angle_of(u, v)), self.sigma) }
    }
}

/// `wrapMap(face, sigma, theta0, s0, flip)`.
pub fn wrap_map(face: &Value, sigma: f64, theta0: f64, s0: f64, flip: bool) -> Option<WrapMap> {
    let axis = face.get("axis")?;
    let o = arr3(axis.get("o"))?;
    let d = unit(arr3(axis.get("d"))?);
    let (x0, y0) = ref_axes(d);
    let cone = face.get("type").and_then(Value::as_str) == Some("cone");
    let r = face.get("r").and_then(Value::as_f64).unwrap_or(0.0);
    let k = face.get("k").and_then(Value::as_f64).unwrap_or(0.0);
    let sq = (1.0 + k * k).sqrt();
    let sn = k / sq;
    let cs = 1.0 / sq;
    Some(WrapMap { cone, o, d, x0, y0, r, k, sn, cs, sigma, theta0, s0, flip })
}

/// `upFlip(d)`: the axis direction that points down in the world (+Y), the axis judged by Z then X.
pub fn up_flip(d: [f64; 3]) -> bool {
    for k in [1usize, 2, 0] {
        if d[k].abs() > 1e-9 {
            return d[k] < 0.0;
        }
    }
    false
}

/// `placeOf(face, p)`: where a picked point sits on a round face.
pub fn place_of(face: &Value, p: [f64; 3]) -> Option<Value> {
    let axis = face.get("axis")?;
    let o = arr3(axis.get("o"))?;
    let d = unit(arr3(axis.get("d"))?);
    let (x0, y0) = ref_axes(d);
    let v = sub(p, o);
    let h = dot(v, d);
    let rad = sub(v, mul(d, h));
    let angle = js::atan2(dot(rad, y0), dot(rad, x0)) * 180.0 / std::f64::consts::PI;
    let cone = face.get("type").and_then(Value::as_str) == Some("cone");
    let s = if cone {
        let k = face.get("k").and_then(Value::as_f64).unwrap_or(0.0);
        h * (1.0 + k * k).sqrt()
    } else {
        h
    };
    Some(jv::obj(vec![("angle", jv::num(angle)), ("s", jv::num(s))]))
}

/// `angleGap(angles)`: the largest empty stretch of angle in a set of angles (radians).
pub fn angle_gap(angles: &[f64]) -> Value {
    let tau = 2.0 * std::f64::consts::PI;
    let mut a: Vec<f64> = angles.iter().map(|x| ((x % tau) + tau) % tau).collect();
    a.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
    if a.len() < 2 {
        let start = match a.first() {
            Some(v) if *v != 0.0 && !v.is_nan() => *v,
            _ => 0.0,
        };
        return jv::obj(vec![("gap", jv::num(tau)), ("start", jv::num(start)), ("median", jv::num(tau))]);
    }
    let mut gap = -1.0f64;
    let mut start = 0.0f64;
    let mut steps: Vec<f64> = Vec::new();
    for i in 0..a.len() {
        let a_i = a.get(i).copied().unwrap_or(0.0);
        let nx = if i + 1 < a.len() { a.get(i + 1).copied().unwrap_or(0.0) } else { a.first().copied().unwrap_or(0.0) + tau };
        let g = nx - a_i;
        if g > 1e-9 {
            steps.push(g);
        }
        if g > gap {
            gap = g;
            start = nx % tau;
        }
    }
    steps.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
    let mid = steps.get(steps.len() / 2).copied();
    let median = match mid {
        Some(v) if v != 0.0 && !v.is_nan() => v,
        _ => gap,
    };
    jv::obj(vec![("gap", jv::num(gap)), ("start", jv::num(start)), ("median", jv::num(median))])
}
