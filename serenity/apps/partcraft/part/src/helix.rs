//! helix.js — the Helix reference curve and the Coil feature (springs), 0.13 MW.2; closed and ground ends 0.14 MW.195.
//! Here: the model, the centre-line maths, the closed-end path and the file reader. `earClip` / `coilMesh` (the mesh
//! kernel builder) are the next slice.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::readers::{self as rd, Ctx};
use crate::vec as v;
use serde_json::Value;

/// The types' names for people (`HELIX_BASE`; labels come through `part::feature_label`).
pub const HELIX_TYPES: [&str; 2] = ["helix", "coil"];
pub const HELIX_BASE: [(&str, &str); 2] = [("helix", "Helix"), ("coil", "Coil")];
pub const HELIX_ICONS: [(&str, &str); 2] = [("helix", "tornado"), ("coil", "hurricane")];
pub const HELIX_HANDS: [&str; 2] = ["right", "left"];
pub const HELIX_BY: [&str; 2] = ["turns", "height"];
pub const COIL_ENDS: [&str; 3] = ["open", "closed", "ground"];
pub const END_GAP: f64 = 0.02;
pub const GROUND_DEPTH: f64 = 0.75;
pub const END_DEFAULTS: (f64, f64) = (1.0, 0.5);
const OPS: [&str; 4] = ["add", "cut", "intersect", "new"];

fn num(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    jv::finite(v).is_some_and(|x| x >= lo && x <= hi)
}

fn arr3(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v.and_then(Value::as_array)?;
    if a.len() != 3 {
        return None;
    }
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
}

/// The helix fields (both types).
pub fn helix_fields() -> Vec<(&'static str, Value)> {
    vec![
        ("axis", jv::obj(vec![("kind", "world".into()), ("axis", "z".into())])),
        ("start", Value::Null),
        ("radius", jv::num(10.0)),
        ("pitch", jv::num(4.0)),
        ("by", "turns".into()),
        ("turns", jv::num(6.0)),
        ("height", jv::num(24.0)),
        ("angle", jv::num(0.0)),
        ("hand", "right".into()),
        ("taper", jv::num(0.0)),
    ]
}

/// `HELIX_DEFAULTS[type]()` as ordered pairs (for `part::defaults`).
#[inline(never)]
pub fn helix_default_pairs(ty: &str) -> Vec<(&'static str, Value)> {
    let mut kv: Vec<(&'static str, Value)> = Vec::new();
    if ty == "coil" {
        kv.push(("helix", Value::Null));
    }
    kv.extend(helix_fields());
    if ty == "coil" {
        kv.extend([("profile", "circle".into()), ("wire", jv::num(2.0)), ("sketch", Value::Null), ("op", "add".into())]);
    }
    kv
}

/// `HELIX_DEFAULTS.helix()` / `.coil()`.
pub fn helix_defaults(ty: &str) -> Value {
    let mut o = jv::obj(vec![]);
    for (k, val) in helix_default_pairs(ty) {
        jv::set(&mut o, k, val);
    }
    o
}

/// `coilEnds(f)`: `{ start, end, closed, blend }`, or None (both open, or a sketch outline).
pub fn coil_ends(f: &Value) -> Option<Value> {
    if jv::s(f, "profile") == "sketch" {
        return None;
    }
    let pick = |k: &str| -> String {
        match f.get(k) {
            Some(x) if jv::truthy(Some(x)) => js::string_of(Some(x)),
            _ => "open".to_string(),
        }
    };
    let start = pick("startEnd");
    let end = pick("endEnd");
    if start == "open" && end == "open" {
        return None;
    }
    let closed = f.get("closedTurns").filter(|x| !x.is_null()).cloned().unwrap_or_else(|| jv::num(END_DEFAULTS.0));
    let blend = f.get("blendTurns").filter(|x| !x.is_null()).cloned().unwrap_or_else(|| jv::num(END_DEFAULTS.1));
    Some(jv::obj(vec![("start", start.into()), ("end", end.into()), ("closed", closed), ("blend", blend)]))
}

/// A coil's path with closed ends: the dims with the total turns, centre-line rise and `rise_at`.
#[derive(Clone)]
pub struct CoilPath {
    pub dims: Value,
    pub ends: Value,
    pub turns: f64,
    pub height: f64,
    pub active: f64,
    pitch: f64,
    c: f64,
    b: f64,
    g: f64,
    at0: bool,
    at1: bool,
    zone: f64,
    z0: f64,
    z1: f64,
}

fn say(v: f64) -> String {
    let s = js::to_fixed(v, 3);
    match s.parse::<f64>() {
        Ok(x) => js::num_str(x),
        Err(_) => s,
    }
}

impl CoilPath {
    fn lead(&self, n: f64) -> f64 {
        if n <= self.c {
            return self.g * n;
        }
        if n >= self.c + self.b {
            return self.zone + self.pitch * (n - self.c - self.b);
        }
        let x = (n - self.c) / self.b;
        self.g * n + (self.pitch - self.g) * self.b * x * x * x * (1.0 - x / 2.0)
    }
    /// `riseAt(n)`: the rise after n turns.
    pub fn rise_at(&self, n: f64) -> f64 {
        if self.at1 && n > self.turns - self.z1 {
            self.height - self.lead(self.turns - n)
        } else if self.at0 {
            self.lead(n)
        } else {
            self.pitch * n
        }
    }
    /// The JS `{ ...d, turns, height, ends, active }` (without the `riseAt` function).
    pub fn json(&self) -> Value {
        let mut o = self.dims.clone();
        jv::set(&mut o, "turns", jv::num(self.turns));
        jv::set(&mut o, "height", jv::num(self.height));
        jv::set(&mut o, "ends", self.ends.clone());
        jv::set(&mut o, "active", jv::num(self.active));
        o
    }
}

/// `coilPath(d, ends, wire)`: the same dims with `turns`, `height`, `ends` and `active`; Err is the JS
/// `{ error, args }` when the numbers cannot make such ends.
pub fn coil_path(d: &Value, ends: &Value, wire: f64) -> Result<CoilPath, Value> {
    let p = jv::as_num(d.get("pitch")).unwrap_or(f64::NAN);
    let g = wire + END_GAP;
    let c = jv::as_num(ends.get("closed")).unwrap_or(f64::NAN);
    let b = jv::as_num(ends.get("blend")).unwrap_or(f64::NAN);
    let at0 = ends.get("start").and_then(Value::as_str) != Some("open");
    let at1 = ends.get("end").and_then(Value::as_str) != Some("open");
    let k = f64::from(u8::from(at0) + u8::from(at1));
    if !(p >= g) {
        return Err(jv::obj(vec![
            ("error", "coil.err.end_pitch".into()),
            ("args", jv::obj(vec![("pitch", say(p).into()), ("wire", say(wire).into()), ("least", say(g).into())])),
        ]));
    }
    let zone = c * g + b * (g + p) / 2.0;
    let by_height = d.get("by").and_then(Value::as_str) == Some("height");
    let dh = jv::as_num(d.get("height")).unwrap_or(f64::NAN);
    let dt = jv::as_num(d.get("turns")).unwrap_or(f64::NAN);
    let n_turns = if by_height { k * (c + b) + (dh - k * zone) / p } else { dt };
    if !(n_turns - k * c >= 1.0 - 1e-9) {
        return Err(jv::obj(vec![
            ("error", "coil.err.end_turns".into()),
            ("args", jv::obj(vec![("total", say(n_turns).into()), ("closed", say(k * c).into())])),
        ]));
    }
    if !(n_turns - k * c >= k * b - 1e-9) {
        return Err(jv::obj(vec![
            ("error", "coil.err.end_blend".into()),
            ("args", jv::obj(vec![("total", say(n_turns).into()), ("need", say(k * (c + b)).into())])),
        ]));
    }
    let z0 = if at0 { c + b } else { 0.0 };
    let z1 = if at1 { c + b } else { 0.0 };
    let height = (if at0 { zone } else { 0.0 }) + (if at1 { zone } else { 0.0 }) + p * (n_turns - z0 - z1);
    Ok(CoilPath {
        dims: d.clone(),
        ends: ends.clone(),
        turns: n_turns,
        height,
        active: n_turns - k * c,
        pitch: p,
        c,
        b,
        g,
        at0,
        at1,
        zone,
        z0,
        z1,
    })
}

/// `coilLengths(d, wire)`: the panel's numbers for closed ends (mm).
pub fn coil_lengths(d: &Value, wire: f64) -> Value {
    let gnd = |k: &str| i32::from(d.get("ends").and_then(|e| e.get(k)).and_then(Value::as_str) == Some("ground"));
    let cuts = f64::from(gnd("start") + gnd("end")) * GROUND_DEPTH * wire;
    let active = d.get("active").cloned().unwrap_or(Value::Null);
    let turns = jv::as_num(d.get("turns")).unwrap_or(f64::NAN);
    let height = jv::as_num(d.get("height")).unwrap_or(f64::NAN);
    let solid = if jv::truthy(d.get("taper")) { Value::Null } else { jv::num((turns + 1.0) * wire - cuts) };
    jv::obj(vec![
        ("active", active),
        ("total", jv::as_num(d.get("turns")).map(jv::num).unwrap_or(Value::Null)),
        ("free", jv::num(height + wire - cuts)),
        ("solid", solid),
    ])
}

/// `helixDims(h)`: `{ radius, pitch, turns, height, by, taper, angle, hand, sign }`.
pub fn helix_dims(h: &Value) -> Value {
    let by_height = h.get("by").and_then(Value::as_str) == Some("height");
    let raw_turns = jv::as_num(h.get("turns")).unwrap_or(f64::NAN);
    let raw_height = jv::as_num(h.get("height")).unwrap_or(f64::NAN);
    let pitch = jv::as_num(h.get("pitch")).unwrap_or(f64::NAN);
    let turns = if by_height { raw_height / pitch } else { raw_turns };
    let height = if by_height { raw_height } else { raw_turns * pitch };
    let hand = if h.get("hand").and_then(Value::as_str) == Some("left") { "left" } else { "right" };
    let truthy_num = |k: &str| -> f64 {
        match h.get(k) {
            Some(v) if jv::truthy(Some(v)) => jv::as_num(Some(v)).unwrap_or(0.0),
            _ => 0.0,
        }
    };
    jv::obj(vec![
        ("radius", h.get("radius").cloned().unwrap_or(Value::Null)),
        ("pitch", h.get("pitch").cloned().unwrap_or(Value::Null)),
        ("turns", jv::num(turns)),
        ("height", jv::num(height)),
        ("by", if by_height { "height" } else { "turns" }.into()),
        ("taper", jv::num(truthy_num("taper"))),
        ("angle", jv::num(truthy_num("angle"))),
        ("hand", hand.into()),
        ("sign", jv::num(if hand == "left" { -1.0 } else { 1.0 })),
    ])
}

/// `helixProblem(h)`: a message key (helix.err.*) when the numbers cannot make a helix, else None.
pub fn helix_problem(h: &Value) -> Option<&'static str> {
    let d = helix_dims(h);
    let f = |k: &str| jv::as_num(d.get(k)).unwrap_or(f64::NAN);
    if ![f("radius"), f("pitch"), f("turns"), f("height")].iter().all(|x| x.is_finite() && *x > 0.0) {
        return Some("helix.err.positive");
    }
    if !(f("taper").abs() < 89.0) {
        return Some("helix.err.taper");
    }
    let r_end = f("radius") + f("height") * js::tan(f("taper") * std::f64::consts::PI / 180.0);
    if !(r_end > 1e-9 * f("radius")) {
        return Some("helix.err.taper_closes");
    }
    None
}

/// `helixFrame(o, d, angleDeg)`: the frame of a helix (`o`, `x`, `y`, `z`).
pub fn helix_frame(o: [f64; 3], d: [f64; 3], angle_deg: f64) -> Value {
    let z = v::norm(d);
    let mut x = if z[1].abs() > 0.9 { v::norm(v::sub([1.0, 0.0, 0.0], v::mul(z, z[0]))) } else { v::norm(v::cross([0.0, 1.0, 0.0], z)) };
    let mut y = v::cross(z, x);
    let a = angle_deg * std::f64::consts::PI / 180.0;
    let c = js::cos(a);
    let s = js::sin(a);
    x = v::add(v::mul(x, c), v::mul(y, s));
    y = v::cross(z, x);
    jv::obj(vec![("o", jv::nums(&o)), ("x", jv::nums(&x)), ("y", jv::nums(&y)), ("z", jv::nums(&z))])
}

struct Frame {
    o: [f64; 3],
    x: [f64; 3],
    y: [f64; 3],
    z: [f64; 3],
}
fn frame_of(fr: &Value) -> Option<Frame> {
    Some(Frame { o: arr3(fr.get("o"))?, x: arr3(fr.get("x"))?, y: arr3(fr.get("y"))?, z: arr3(fr.get("z"))? })
}

/// `helixPoint(d, fr, u)`: the centre line at a rise u.
pub fn helix_point(d: &Value, fr: &Value, u: f64) -> Option<[f64; 3]> {
    let fr = frame_of(fr)?;
    let sign = jv::as_num(d.get("sign")).unwrap_or(1.0);
    let pitch = jv::as_num(d.get("pitch"))?;
    let radius = jv::as_num(d.get("radius"))?;
    let taper = jv::as_num(d.get("taper")).unwrap_or(0.0);
    let th = sign * 2.0 * std::f64::consts::PI * u / pitch;
    let r = radius + u * js::tan(taper * std::f64::consts::PI / 180.0);
    let radial = v::add(v::mul(fr.x, js::cos(th)), v::mul(fr.y, js::sin(th)));
    Some(v::add(v::add(fr.o, v::mul(radial, r)), v::mul(fr.z, u)))
}

/// `helixPolyline(d, fr, perTurn)`: the centre line as a polyline.
pub fn helix_polyline(d: &Value, fr: &Value, per_turn: f64) -> Vec<[f64; 3]> {
    let turns = jv::as_num(d.get("turns")).unwrap_or(0.0);
    let height = jv::as_num(d.get("height")).unwrap_or(0.0);
    let n = js::max(8.0, (turns * per_turn).ceil());
    let n = if n.is_finite() && n > 0.0 { n as usize } else { 8 };
    (0..=n).filter_map(|k| helix_point(d, fr, height * k as f64 / n as f64)).collect()
}

/// `helixLength(d)`: the length of the centre line (closed form for a straight helix, summed when it tapers).
pub fn helix_length(d: &Value) -> f64 {
    let turns = jv::as_num(d.get("turns")).unwrap_or(f64::NAN);
    let pitch = jv::as_num(d.get("pitch")).unwrap_or(f64::NAN);
    let radius = jv::as_num(d.get("radius")).unwrap_or(f64::NAN);
    let taper = jv::as_num(d.get("taper")).unwrap_or(0.0);
    if !jv::truthy(d.get("taper")) {
        return turns * js::hypot2(2.0 * std::f64::consts::PI * radius, pitch);
    }
    let n = js::max(64.0, (turns * 256.0).ceil());
    let n = if n.is_finite() && n > 0.0 { n as usize } else { 64 };
    let fr = helix_frame([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0.0);
    let height = jv::as_num(d.get("height")).unwrap_or(0.0);
    let mut len = 0.0f64;
    let mut prev = helix_point(d, &fr, 0.0).unwrap_or([0.0, 0.0, 0.0]);
    for k in 1..=n {
        let p = helix_point(d, &fr, height * k as f64 / n as f64).unwrap_or([0.0, 0.0, 0.0]);
        len += v::len(v::sub(p, prev));
        prev = p;
    }
    len
}

/// `helixLength` for a coil with closed ends (`d` has `riseAt`): the rise is not even, so sum a fine polyline.
pub fn helix_length_rise(d: &Value, path: &CoilPath) -> f64 {
    let turns = jv::as_num(d.get("turns")).unwrap_or(f64::NAN);
    let radius = jv::as_num(d.get("radius")).unwrap_or(f64::NAN);
    let taper = jv::as_num(d.get("taper")).unwrap_or(0.0);
    let n = js::max(64.0, (turns * 256.0).ceil());
    let n = if n.is_finite() && n > 0.0 { n as usize } else { 64 };
    let tan = js::tan(taper * std::f64::consts::PI / 180.0);
    let step = 2.0 * std::f64::consts::PI * turns / n as f64;
    let mut len = 0.0f64;
    let mut u0 = 0.0f64;
    for k in 1..=n {
        let u1 = path.rise_at(turns * k as f64 / n as f64);
        let r0 = radius + u0 * tan;
        let r1 = radius + u1 * tan;
        len += (r0 * r0 + r1 * r1 - 2.0 * r0 * r1 * js::cos(step) + (u1 - u0) * (u1 - u0)).sqrt();
        u0 = u1;
    }
    len
}

/// `circleLoop(rho, r, m)`: a circle of radius r centred (rho, 0) in the (radius, axial) plane.
pub fn circle_loop(rho: f64, r: f64, m: usize) -> Vec<[f64; 2]> {
    (0..m)
        .map(|i| {
            let a = 2.0 * std::f64::consts::PI * i as f64 / m as f64;
            [rho + r * js::cos(a), r * js::sin(a)]
        })
        .collect()
}

/// `coilVolume(loop, d)`: the exact volume of the coil's swept outline (Pappus).
pub fn coil_volume(loop_: &[[f64; 2]], d: &Value) -> f64 {
    let turns = jv::as_num(d.get("turns")).unwrap_or(f64::NAN);
    let n = loop_.len();
    let mut a = 0.0f64;
    let mut cx = 0.0f64;
    for i in 0..n {
        let p = loop_[i];
        let q = loop_[(i + 1) % n];
        let w = p[0] * q[1] - q[0] * p[1];
        a += w;
        cx += (p[0] + q[0]) * w;
    }
    a /= 2.0;
    if a == 0.0 {
        return 0.0;
    }
    a.abs() * 2.0 * std::f64::consts::PI * (cx / (6.0 * a)).abs() * turns
}

/// `readHelix(f, g, c, R)`: a helix or a coil from untrusted file data.
#[inline(never)]
pub fn read_helix(f: &Value, g: &mut Value, c: &Ctx) -> Result<(), String> {
    let ty = jv::s(f, "type");
    if !matches!(ty, "helix" | "coil") {
        return Ok(());
    }
    let gname = js::string_of(g.get("name"));
    let need = |ok: bool, key: &str| if ok { Ok(()) } else { Err(t(key, &[("name", F::S(gname.clone()))])) };
    need(num(f.get("radius"), 1e-6, 1e6), "helix.file.bad.radius")?;
    need(num(f.get("pitch"), 1e-6, 1e6), "helix.file.bad.pitch")?;
    need(matches!(f.get("by").and_then(Value::as_str), Some("turns") | Some("height")), "helix.file.bad.by")?;
    need(num(f.get("turns"), 1e-3, 1000.0), "helix.file.bad.turns")?;
    need(num(f.get("height"), 1e-6, 1e7), "helix.file.bad.height")?;
    need(f.get("angle").is_none() || num(f.get("angle"), -3600.0, 3600.0), "helix.file.bad.angle")?;
    need(matches!(f.get("hand").and_then(Value::as_str), Some("right") | Some("left")), "helix.file.bad.hand")?;
    need(f.get("taper").is_none() || num(f.get("taper"), -89.0, 89.0), "helix.file.bad.taper")?;
    let is_coil = ty == "coil";
    if is_coil {
        let hx = f.get("helix");
        let hx_ok = match hx {
            None | Some(Value::Null) => true,
            Some(Value::String(s)) => c.types.get(s).map(String::as_str) == Some("helix"),
            _ => false,
        };
        need(hx_ok, "helix.file.bad.helix")?;
        need(matches!(f.get("profile").and_then(Value::as_str), Some("circle") | Some("sketch")), "helix.file.bad.profile")?;
        need(num(f.get("wire"), 1e-6, 1e5), "helix.file.bad.wire")?;
        need(f.get("op").and_then(Value::as_str).is_some_and(|s| OPS.contains(&s)), "model.file.bad.the_operation")?;
        let sk_ok = jv::s(f, "profile") != "sketch"
            || f.get("sketch").and_then(Value::as_str).is_some_and(|s| c.types.get(s).map(String::as_str) == Some("sketch"));
        need(sk_ok, "model.file.bad.its_profile_sketch")?;
        let ends_ok = [f.get("startEnd"), f.get("endEnd")].iter().all(|x| match x {
            None => true,
            Some(v) => v.as_str().is_some_and(|s| COIL_ENDS.contains(&s)),
        });
        need(ends_ok, "helix.file.bad.ends")?;
        need(f.get("closedTurns").is_none() || num(f.get("closedTurns"), 0.5, 3.0), "helix.file.bad.closed_turns")?;
        need(f.get("blendTurns").is_none() || num(f.get("blendTurns"), 0.25, 2.0), "helix.file.bad.blend_turns")?;
        jv::set(g, "helix", f.get("helix").filter(|x| !x.is_null()).cloned().unwrap_or(Value::Null));
    }
    let axis = match f.get("axis") {
        None | Some(Value::Null) => Value::Null,
        Some(_) => match rd::read_dir(f.get("axis"), c, true) {
            Ok(x) => x,
            Err(e) => {
                return Err(t("helix.file.in.axis", &[("name", F::S(gname.clone())), ("problem", F::S(js::drop_final_dot(&e)))]));
            }
        },
    };
    let start = match f.get("start") {
        None | Some(Value::Null) => Value::Null,
        Some(_) => match rd::point_ref(f.get("start"), c) {
            Ok(x) => x,
            Err(e) => {
                return Err(t("helix.file.in.start", &[("name", F::S(gname.clone())), ("problem", F::S(js::drop_final_dot(&e)))]));
            }
        },
    };
    let nv = |k: &str, dflt: f64| match f.get(k) {
        None | Some(Value::Null) => jv::num(dflt),
        Some(x) => x.clone(),
    };
    for (k, val) in [
        ("axis", axis),
        ("start", start),
        ("radius", f.get("radius").cloned().unwrap_or(Value::Null)),
        ("pitch", f.get("pitch").cloned().unwrap_or(Value::Null)),
        ("by", f.get("by").cloned().unwrap_or(Value::Null)),
        ("turns", f.get("turns").cloned().unwrap_or(Value::Null)),
        ("height", f.get("height").cloned().unwrap_or(Value::Null)),
        ("angle", nv("angle", 0.0)),
        ("hand", f.get("hand").cloned().unwrap_or(Value::Null)),
        ("taper", nv("taper", 0.0)),
    ] {
        jv::set(g, k, val);
    }
    if is_coil {
        let sketch = if jv::s(f, "profile") == "sketch" { f.get("sketch").cloned().unwrap_or(Value::Null) } else { Value::Null };
        for (k, val) in [
            ("profile", f.get("profile").cloned().unwrap_or(Value::Null)),
            ("wire", f.get("wire").cloned().unwrap_or(Value::Null)),
            ("sketch", sketch),
            ("op", f.get("op").cloned().unwrap_or(Value::Null)),
        ] {
            jv::set(g, k, val);
        }
        if let Some(map) = f.as_object() {
            for (k, val) in map {
                if matches!(k.as_str(), "startEnd" | "endEnd" | "closedTurns" | "blendTurns") {
                    jv::set(g, k, val.clone());
                }
            }
        }
    }
    Ok(())
}

/// `helixDeps(f, nameFeatures)`: feature ids a helix or a coil depends on.
#[inline(never)]
pub fn helix_deps(f: &Value) -> Vec<String> {
    if !matches!(jv::s(f, "type"), "helix" | "coil") {
        return Vec::new();
    }
    let mut d: Vec<String> = Vec::new();
    let mut add = |x: &str| {
        if !x.is_empty() && !d.iter().any(|y| y == x) {
            d.push(x.to_string());
        }
    };
    if let Some(h) = f.get("helix").filter(|x| jv::truthy(Some(x))) {
        add(&js::string_of(Some(h)));
    }
    rd::ref_deps_each(f.get("axis"), &mut add);
    rd::ref_deps_each(f.get("start"), &mut add);
    d
}

/// `usesHelix(part)`.
#[inline(never)]
pub fn uses_helix(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| matches!(jv::s(f, "type"), "helix" | "coil"))
}

/// `usesCoilEnds(part)`: a coil with closed or ground ends.
#[inline(never)]
pub fn uses_coil_ends(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| {
        jv::s(f, "type") == "coil"
            && [f.get("startEnd"), f.get("endEnd")].iter().any(|x| matches!(x.and_then(Value::as_str), Some("closed") | Some("ground")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::part::{add_feature, feature_label, features, new_part, read_part};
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
    fn merged(base: &Value, pairs: Vec<(&str, Value)>) -> Value {
        let mut o = base.clone();
        for (k, v) in pairs {
            jv::set(&mut o, k, v);
        }
        o
    }
    fn dims_of(o: Value) -> Value {
        let mut d = json!({"radius": 10, "pitch": 4, "by": "turns", "turns": 6, "height": 24, "angle": 0, "hand": "right", "taper": 0});
        if let Some(m) = o.as_object() {
            for (k, v) in m {
                jv::set(&mut d, k, v.clone());
            }
        }
        helix_dims(&d)
    }
    fn ends_of(pairs: Vec<(&str, Value)>) -> Value {
        merged(&json!({"start": "open", "end": "open", "closed": 1.0, "blend": 0.5}), pairs)
    }
    fn sk() -> Value {
        json!({"id": "f1", "type": "sketch", "name": "Sketch1", "plane": {"kind": "base", "name": "front"}, "sketch": crate::sketch::new_sketch()})
    }
    fn read_with(feats: Vec<Value>) -> Value {
        let mut all = vec![sk()];
        all.extend(feats);
        let raw = json!({"format": "partcraft", "version": 2, "name": "P", "features": all});
        match read_part(&raw) {
            Ok(p) => Value::Array(features(&p).iter().skip(1).cloned().collect()),
            Err(e) => json!({"error": e}),
        }
    }
    fn read_feat(feat: Value) -> Value {
        match read_with(vec![feat]) {
            Value::Array(mut a) => a.pop().unwrap_or(Value::Null),
            other => other,
        }
    }

    #[test]
    fn helix_consts_ends_path_match_the_js_under_node() {
        // the hashes of `node tests/asm_part_helix_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let base = jv::obj(HELIX_BASE.iter().map(|(k, v)| (*k, Value::from(*v))).collect());
        let icons = jv::obj(HELIX_ICONS.iter().map(|(k, v)| (*k, Value::from(*v))).collect());
        check(
            &mut bad,
            "consts",
            &json!({
                "TYPES": HELIX_TYPES, "HANDS": HELIX_HANDS, "BY": HELIX_BY, "BASE": base, "ICONS": icons,
                "LABELS": [feature_label("helix"), feature_label("coil")],
                "DEFAULTS": [helix_defaults("helix"), helix_defaults("coil")],
                "COIL_ENDS": COIL_ENDS, "END_GAP": END_GAP, "GROUND_DEPTH": GROUND_DEPTH,
                "END_DEFAULTS": {"closedTurns": END_DEFAULTS.0, "blendTurns": END_DEFAULTS.1}
            }),
            "9c82e6cf61660e0b",
        );
        let ce: Vec<Value> = [
            json!({"profile": "sketch", "startEnd": "closed"}),
            json!({}),
            json!({"startEnd": "closed"}),
            json!({"endEnd": "ground"}),
            json!({"startEnd": "open", "endEnd": "closed"}),
            json!({"startEnd": "open", "endEnd": "closed", "closedTurns": null, "blendTurns": 2}),
            json!({"startEnd": "closed", "endEnd": "ground", "closedTurns": 2, "blendTurns": 1}),
            json!({"startEnd": "", "endEnd": "closed"}),
            json!({"startEnd": "closed", "endEnd": "closed", "closedTurns": 1.5, "blendTurns": 0.25}),
        ]
        .into_iter()
        .map(|f| coil_ends(&f).unwrap_or(Value::Null))
        .collect();
        check(&mut bad, "coilEnds", &Value::Array(ce), "aea283e1a2de5986");
        let path_case = |d: Value, ends: Value, wire: f64| -> Value {
            match coil_path(&d, &ends, wire) {
                Ok(p) => {
                    let t = p.turns;
                    let rise: Vec<Value> =
                        [0.0, 0.1, 0.25, 0.5, 1.0, 1.5, js::max(0.0, t - 0.5), t].into_iter().map(|n| jv::num(r9(p.rise_at(n)))).collect();
                    json!({"d": p.json(), "rise": rise})
                }
                Err(e) => e,
            }
        };
        let cp = json!([
            path_case(dims_of(json!({})), ends_of(vec![("start", "closed".into())]), 2.0),
            path_case(
                dims_of(json!({"by": "height", "height": 30})),
                ends_of(vec![("start", "closed".into()), ("end", "closed".into())]),
                1.0
            ),
            path_case(
                dims_of(json!({"hand": "left"})),
                ends_of(vec![("end", "ground".into()), ("closed", jv::num(1.5)), ("blend", jv::num(1.0))]),
                2.0
            ),
            path_case(dims_of(json!({"pitch": 1})), ends_of(vec![("start", "closed".into())]), 2.0),
            path_case(
                dims_of(json!({"turns": 1})),
                ends_of(vec![("start", "closed".into()), ("closed", jv::num(1.0)), ("blend", jv::num(0.5))]),
                2.0
            ),
            path_case(
                dims_of(json!({"turns": 2})),
                ends_of(vec![("start", "closed".into()), ("closed", jv::num(0.5)), ("blend", jv::num(2.0))]),
                2.0
            ),
            path_case(
                dims_of(json!({"by": "height", "height": 2})),
                ends_of(vec![("start", "closed".into()), ("end", "closed".into()), ("closed", jv::num(1.0)), ("blend", jv::num(0.5))]),
                2.0
            ),
            path_case(dims_of(json!({"turns": 6})), ends_of(vec![]), 2.0),
            path_case(dims_of(json!({"turns": 8})), ends_of(vec![("start", "ground".into())]), 2.0),
            path_case(dims_of(json!({"turns": 5.5})), ends_of(vec![("end", "closed".into())]), 2.0),
        ]);
        check(&mut bad, "coilPath", &cp, "b8837c0d90673b4d");
        let p1 = coil_path(&dims_of(json!({})), &ends_of(vec![("start", "closed".into())]), 2.0).ok();
        let p2 = coil_path(
            &dims_of(json!({"hand": "left"})),
            &ends_of(vec![("end", "ground".into()), ("closed", jv::num(1.5)), ("blend", jv::num(1.0))]),
            2.0,
        )
        .ok();
        if let (Some(p1), Some(p2)) = (p1, p2) {
            let j1 = p1.json();
            let j2 = p2.json();
            let j1t = merged(&j1, vec![("taper", jv::num(5.0))]);
            let j2e = merged(
                &j2,
                vec![(
                    "ends",
                    ends_of(vec![("start", "ground".into()), ("end", "ground".into()), ("closed", jv::num(1.0)), ("blend", jv::num(0.5))]),
                )],
            );
            let cl = json!([coil_lengths(&j1, 2.0), coil_lengths(&j1t, 2.0), coil_lengths(&j2, 2.0), coil_lengths(&j2e, 1.5)]);
            check(&mut bad, "coilLengths", &cl, "e8327189c8ff4bd2");
            let p3 = coil_path(&dims_of(json!({"taper": 5})), &ends_of(vec![("end", "closed".into())]), 2.0).ok();
            let p4 = coil_path(
                &dims_of(json!({"turns": 3})),
                &ends_of(vec![("start", "ground".into()), ("end", "ground".into()), ("closed", jv::num(1.0)), ("blend", jv::num(0.5))]),
                1.5,
            )
            .ok();
            let rl: Vec<Value> = [Some(p1.clone()), Some(p2.clone()), p3, p4]
                .into_iter()
                .map(|p| match p {
                    Some(p) => {
                        let pj = p.json();
                        jv::num(r9(helix_length_rise(&pj, &p)))
                    }
                    None => Value::Null,
                })
                .collect();
            check(&mut bad, "riseLengths", &Value::Array(rl), "9e88b92252713199");
        }
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn helix_math_matches_the_js_under_node() {
        let mut bad: Vec<String> = Vec::new();
        check(
            &mut bad,
            "dims",
            &Value::Array(
                [
                    json!({"radius": 10, "pitch": 4, "by": "turns", "turns": 6, "height": 24, "angle": 0, "hand": "right", "taper": 0}),
                    json!({"radius": 12, "pitch": 5, "by": "height", "turns": 2, "height": 20, "angle": 30, "hand": "left", "taper": 5}),
                    json!({"radius": 8, "pitch": 2, "by": "turns", "turns": 10, "angle": -45, "hand": "left", "taper": -3}),
                    json!({"radius": 10, "pitch": 4, "by": "height", "height": 12, "turns": 99, "hand": "up"}),
                ]
                .into_iter()
                .map(|h| helix_dims(&h))
                .collect(),
            ),
            "d93414e1f601c55e",
        );
        let prob: Vec<Value> = [
            json!({"radius": 10, "pitch": 4, "by": "turns", "turns": 6, "height": 24}),
            json!({"radius": 10, "pitch": 4, "by": "height", "turns": 6, "height": 24, "taper": 80}),
            json!({"radius": 10, "pitch": 4, "by": "turns", "turns": 6, "height": 24, "taper": -60}),
            json!({"radius": 0, "pitch": 4, "by": "turns", "turns": 6, "height": 24}),
            json!({"radius": 10, "pitch": 0, "by": "turns", "turns": 6, "height": 24}),
            json!({"radius": 10, "pitch": 4, "by": "turns", "turns": -1, "height": 24}),
            json!({"radius": 10, "pitch": 4, "by": "turns", "turns": 6, "taper": 89}),
            json!({"radius": 10, "pitch": 4, "by": "turns", "turns": 6, "taper": 90}),
            json!({"radius": 10, "pitch": 4, "by": "height", "turns": 6, "height": 0}),
            json!({"radius": 10, "pitch": 4, "by": "turns", "turns": 6, "height": 24, "taper": 88}),
        ]
        .into_iter()
        .map(|h| helix_problem(&h).map(Value::from).unwrap_or(Value::Null))
        .collect();
        check(&mut bad, "problem", &Value::Array(prob), "d49b62951c9b915d");
        let frame_cases: [([f64; 3], [f64; 3], f64); 6] = [
            ([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0.0),
            ([1.0, 2.0, 3.0], [1.0, 0.0, 0.0], 30.0),
            ([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.0),
            ([0.0, 0.0, 0.0], [0.3, 0.4, 0.5], -45.0),
            ([0.0, 0.0, 0.0], [0.0, 0.0, -1.0], 90.0),
            ([-2.0, 5.0, 1.0], [0.1, -0.2, 0.3], 15.0),
        ];
        let frames: Vec<Value> = frame_cases.iter().map(|(o, d, a)| helix_frame(*o, *d, *a)).collect();
        check(&mut bad, "frame", &Value::Array(frames.clone()), "5dd264946f68294d");
        let points_spec: [(Value, usize, Vec<f64>); 4] = [
            (dims_of(json!({})), 0, vec![0.0, 0.5, 1.0, 3.0, 24.0]),
            (dims_of(json!({"taper": 5, "hand": "left"})), 1, vec![0.0, 2.0, 10.0, 20.0]),
            (dims_of(json!({"taper": -3})), 3, vec![0.0, 3.0, 9.0, 18.0]),
            (dims_of(json!({"by": "height", "height": 12})), 4, vec![0.0, 4.0, 8.0, 12.0]),
        ];
        let mut pts: Vec<Value> = Vec::new();
        for (d, fi, us) in &points_spec {
            let fr = &frames[*fi];
            for u in us {
                pts.push(helix_point(d, fr, *u).map(|p| jv::nums(&p)).unwrap_or(Value::Null));
            }
        }
        check(&mut bad, "points", &Value::Array(pts), "11b337eafa073d35");
        let pl: Vec<Value> = [
            (dims_of(json!({})), helix_frame([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0.0), 8.0),
            (dims_of(json!({"turns": 2})), helix_frame([1.0, 1.0, 1.0], [0.0, 1.0, 0.0], 20.0), 48.0),
            (dims_of(json!({"turns": 0.25})), helix_frame([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 0.0), 4.0),
        ]
        .into_iter()
        .map(|(d, fr, per)| {
            Value::Array(
                helix_polyline(&d, &fr, per).into_iter().map(|p| Value::Array(p.iter().map(|x| jv::num(r9(*x))).collect())).collect(),
            )
        })
        .collect();
        check(&mut bad, "polyline", &Value::Array(pl), "8aa79057a7c24f20");
        let lens: Vec<Value> = [
            dims_of(json!({})),
            dims_of(json!({"hand": "left"})),
            dims_of(json!({"taper": 5})),
            dims_of(json!({"taper": -3})),
            dims_of(json!({"by": "height", "height": 12, "taper": 2})),
        ]
        .into_iter()
        .map(|d| jv::num(r9(helix_length(&d))))
        .collect();
        check(&mut bad, "lengths", &Value::Array(lens), "8c8d2251406c1db6");
        let circ: Vec<Value> = [(10.0, 2.0, 6usize), (10.0, 1.0, 8), (0.0, 1.0, 3), (5.0, 2.5, 12)]
            .into_iter()
            .map(|(rho, r, m)| Value::Array(circle_loop(rho, r, m).into_iter().map(|[x, y]| json!([r9(x), r9(y)])).collect()))
            .collect();
        check(&mut bad, "circle", &Value::Array(circ.clone()), "41e58f1624ff3e24");
        let vol_loops: [(Vec<[f64; 2]>, Value); 5] = [
            (circle_loop(10.0, 1.0, 16), dims_of(json!({}))),
            (circle_loop(10.0, 1.0, 16), dims_of(json!({"turns": 12}))),
            (vec![[8.0, 0.0], [12.0, 0.0], [12.0, 2.0], [8.0, 2.0]], dims_of(json!({"turns": 6}))),
            (vec![[10.0, -1.0], [10.0, 1.0], [12.0, 1.0], [12.0, -1.0]], dims_of(json!({"turns": 4, "taper": 5}))),
            (vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]], dims_of(json!({}))),
        ];
        let vols: Vec<Value> = vol_loops.iter().map(|(l, d)| jv::num(r9(coil_volume(l, d)))).collect();
        check(&mut bad, "volume", &Value::Array(vols), "0545a4a121e01393");
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn helix_readers_match_the_js_under_node() {
        let mut bad: Vec<String> = Vec::new();
        let hbase = json!({"id": "f2", "type": "helix", "name": "Helix1", "radius": 10, "pitch": 4, "by": "turns", "turns": 6, "height": 24, "hand": "right"});
        let cbase = json!({"id": "f2", "type": "coil", "name": "Coil1", "radius": 10, "pitch": 4, "by": "turns", "turns": 6, "height": 24, "hand": "right", "profile": "circle", "wire": 2, "op": "add"});
        let hcases: Vec<Value> = vec![
            hbase.clone(),
            merged(
                &hbase,
                vec![
                    ("angle", jv::num(30.0)),
                    ("hand", "left".into()),
                    ("taper", jv::num(5.0)),
                    ("axis", json!({"kind": "world", "axis": "x"})),
                    ("start", json!({"kind": "fixed", "p": [1, 2, 3]})),
                ],
            ),
            merged(&hbase, vec![("axis", Value::Null), ("start", Value::Null)]),
            merged(
                &hbase,
                vec![
                    ("axis", json!({"kind": "line", "sketch": "f1", "entity": "l1"})),
                    ("start", json!({"kind": "sketch", "sketch": "f1", "entity": "e1"})),
                ],
            ),
            merged(&hbase, vec![("start", json!({"kind": "ref", "feature": "f1"}))]),
            merged(&hbase, vec![("radius", jv::num(0.0))]),
            merged(&hbase, vec![("radius", jv::num(1e6 + 1.0))]),
            {
                let mut h = hbase.clone();
                jv::del(&mut h, "pitch");
                h
            },
            merged(&hbase, vec![("by", "x".into())]),
            merged(&hbase, vec![("turns", jv::num(0.0001))]),
            merged(&hbase, vec![("height", jv::num(1e8))]),
            merged(&hbase, vec![("angle", jv::num(4000.0))]),
            merged(&hbase, vec![("angle", Value::Null)]),
            merged(&hbase, vec![("hand", "up".into())]),
            merged(&hbase, vec![("taper", jv::num(90.0))]),
            merged(&hbase, vec![("taper", Value::Null)]),
            merged(&hbase, vec![("axis", json!({"kind": "x"}))]),
            merged(&hbase, vec![("axis", json!({"kind": "ref", "feature": "f1"}))]),
            merged(&hbase, vec![("start", json!({"kind": "x"}))]),
        ]
        .into_iter()
        .map(read_feat)
        .collect();
        check(&mut bad, "readHelix", &Value::Array(hcases), "9304f1572da69592");
        let ccases: Vec<Value> = vec![
            cbase.clone(),
            merged(&cbase, vec![("profile", "sketch".into()), ("sketch", "f1".into()), ("wire", jv::num(1.5)), ("op", "cut".into())]),
            merged(&cbase, vec![("sketch", "f9".into())]),
            merged(&cbase, vec![("profile", "sketch".into())]),
            merged(
                &cbase,
                vec![
                    ("startEnd", "closed".into()),
                    ("endEnd", "ground".into()),
                    ("closedTurns", jv::num(1.5)),
                    ("blendTurns", jv::num(1.0)),
                    ("op", "new".into()),
                ],
            ),
            merged(&cbase, vec![("endEnd", "closed".into()), ("startEnd", "closed".into())]),
            merged(
                &cbase,
                vec![
                    ("startEnd", "closed".into()),
                    ("endEnd", "closed".into()),
                    ("closedTurns", jv::num(1.5)),
                    ("blendTurns", jv::num(0.25)),
                    ("helix", "f2".into()),
                ],
            ),
            merged(&cbase, vec![("helix", "f9".into())]),
            merged(&cbase, vec![("helix", jv::num(5.0))]),
            merged(&cbase, vec![("profile", "star".into())]),
            merged(&cbase, vec![("wire", jv::num(0.0))]),
            merged(&cbase, vec![("op", "join".into())]),
            {
                let mut c = cbase.clone();
                jv::del(&mut c, "op");
                c
            },
            merged(&cbase, vec![("startEnd", "bad".into())]),
            merged(&cbase, vec![("endEnd", Value::Null)]),
            merged(&cbase, vec![("closedTurns", jv::num(4.0))]),
            merged(&cbase, vec![("blendTurns", jv::num(0.1))]),
            merged(&cbase, vec![("closedTurns", Value::Null)]),
            merged(&cbase, vec![("blendTurns", Value::Null)]),
        ]
        .into_iter()
        .map(read_feat)
        .collect();
        check(&mut bad, "readCoil", &Value::Array(ccases), "3e9d147204068299");
        let coil_ref = merged(&cbase, vec![("id", "f3".into()), ("name", "Coil2".into()), ("helix", "f2".into())]);
        let coil_bad = merged(&cbase, vec![("id", "f3".into()), ("name", "Coil2".into()), ("helix", "f2".into())]);
        check(
            &mut bad,
            "readWith",
            &json!([read_with(vec![hbase.clone(), coil_ref]), read_with(vec![cbase.clone(), coil_bad])]),
            "4aa6de53a1a6d25a",
        );
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[test]
    fn helix_deps_uses_and_defaults_match_the_js_under_node() {
        let mut bad: Vec<String> = Vec::new();
        let dep_cases = vec![
            json!({"type": "helix", "axis": {"kind": "world", "axis": "z"}, "start": null}),
            json!({"type": "helix", "axis": {"kind": "line", "sketch": "f1", "entity": "l1"}, "start": {"kind": "sketch", "sketch": "f1", "entity": "e1"}}),
            json!({"type": "helix", "axis": {"kind": "axis", "feature": "f2"}, "start": {"kind": "fixed", "p": [0, 0, 0]}}),
            json!({"type": "helix", "axis": null, "start": {"kind": "ref", "feature": "f2"}}),
            json!({"type": "coil", "helix": "f2", "axis": {"kind": "world", "axis": "z"}, "start": null}),
            json!({"type": "coil", "helix": null, "axis": {"kind": "line", "sketch": "f3", "entity": "l1"}, "start": {"kind": "face", "feature": "f4", "name": "f4.face:top"}}),
            json!({"type": "coil", "helix": "f2", "axis": null, "start": null}),
            json!({"type": "dome", "axis": {"kind": "line", "sketch": "f1", "entity": "l1"}}),
            json!({"type": "helix", "axis": {"kind": "line", "sketch": "f1"}, "start": {"kind": "sketch", "sketch": "f1"}}),
        ];
        let deps: Vec<Value> = dep_cases.iter().map(|f| Value::Array(helix_deps(f).into_iter().map(Value::from).collect())).collect();
        check(&mut bad, "deps", &Value::Array(deps), "5c883dbd60b59d74");
        let uses: Vec<Value> = [
            json!({"features": [{"type": "helix"}]}),
            json!({"features": [{"type": "coil"}]}),
            json!({"features": [{"type": "dome"}, {"type": "extrude"}]}),
            json!({"features": []}),
            json!({"features": [{"type": "coil", "startEnd": "closed"}]}),
            json!({"features": [{"type": "coil", "endEnd": "ground", "profile": "circle"}]}),
            json!({"features": [{"type": "coil", "startEnd": "open", "endEnd": "open"}]}),
            json!({"features": [{"type": "helix", "startEnd": "closed"}]}),
            json!({"features": [{"type": "coil", "startEnd": "closed", "profile": "sketch"}]}),
        ]
        .into_iter()
        .map(|p| json!([uses_helix(&p), uses_coil_ends(&p)]))
        .collect();
        check(&mut bad, "uses", &Value::Array(uses), "324237962a490207");
        let pd: Vec<Value> = ["helix", "coil"]
            .into_iter()
            .map(|ty| {
                let mut p = new_part("P");
                let f = add_feature(&mut p, ty, &json!({})).unwrap_or(Value::Null);
                let fields: Vec<Value> = f
                    .as_object()
                    .map(|o| o.keys().filter(|k| k.as_str() != "id" && k.as_str() != "name").map(|k| Value::from(k.as_str())).collect())
                    .unwrap_or_default();
                json!({"type": f.get("type").cloned().unwrap_or(Value::Null), "fields": fields})
            })
            .collect();
        check(&mut bad, "partDefaults", &Value::Array(pd), "50bc76065e1f0adf");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
