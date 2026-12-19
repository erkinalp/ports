//! `arcs/arcs.js` (`cc-arcs`, 0.9 FX.137) — the eleven ways to draw an arc. DOM-free, no host imports, 2D, plain
//! {x, y} points. One geometry for every drawing app: a host only asks the person for each input in `METHODS[id].steps`
//! and calls `solve`, so no app keeps a second copy of the maths.
//!
//! Every arc runs COUNTER-CLOCKWISE from its start to its end (the drafting convention): { cx, cy, r, a0, a1 }, angles
//! in radians normalised to [0, 2π). A positive angle, length or radius is the short way round CCW; a negative angle or
//! chord length is the clockwise arc (stored as the CCW arc between the same two ends); a negative radius is the major arc.
//!
//! Inputs by step kind: point {x,y}; angle = included angle in radians (signed); length = chord length (signed);
//! direction = tangent direction at the start, radians; radius = signed.
//!
//!   methods() / method_ids() / roles_json() · circle3 · arc_through · solve(id, v, from) → { arc } | { error }
//!   pointer_value(id, v, cur, from) · drag(id, v, cur, from) → { arc } | null
//!   sweep · start_point · end_point · mid_point · three_points · end_tangent

use crate::js::hypot;
use serde_json::{Map, Value, json};

pub const TAU: f64 = std::f64::consts::TAU;
const EPS: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arc {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub a0: f64,
    pub a1: f64,
}

#[derive(Debug, Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
}

fn pt(v: Option<&Value>) -> Option<Pt> {
    let v = v?;
    Some(Pt { x: v.get("x")?.as_f64()?, y: v.get("y")?.as_f64()? })
}

fn num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn norm(a: f64) -> f64 {
    let mut t = a % TAU;
    if t < 0.0 {
        t += TAU;
    }
    if t > TAU - 1e-12 { 0.0 } else { t }
}

fn ang(a: Pt, b: Pt) -> f64 {
    (b.y - a.y).atan2(b.x - a.x)
}

fn dist(a: Pt, b: Pt) -> f64 {
    hypot(b.x - a.x, b.y - a.y)
}

pub const METHOD_IDS: [&str; 11] = ["3P", "SCE", "SCA", "SCL", "SEA", "SED", "SER", "CSE", "CSA", "CSL", "CON"];
const METHOD_NAMES: [&str; 11] = [
    "3-Point",
    "Start, Center, End",
    "Start, Center, Angle",
    "Start, Center, Length",
    "Start, End, Angle",
    "Start, End, Direction",
    "Start, End, Radius",
    "Center, Start, End",
    "Center, Start, Angle",
    "Center, Start, Length",
    "Continue",
];

fn steps_of(id: &str) -> &'static [&'static str] {
    match id {
        "3P" | "SCE" | "CSE" => &["point", "point", "point"],
        "SCA" | "CSA" | "SEA" => &["point", "point", "angle"],
        "SCL" | "CSL" => &["point", "point", "length"],
        "SED" => &["point", "point", "direction"],
        "SER" => &["point", "point", "radius"],
        "CON" => &["point"],
        _ => &[],
    }
}

/// `METHODS`: id → { steps, name } in menu order.
pub fn methods() -> Value {
    let mut m = Map::new();
    for (i, id) in METHOD_IDS.iter().enumerate() {
        m.insert(
            (*id).to_string(),
            json!({ "name": METHOD_NAMES.get(i).copied().unwrap_or(""), "steps": steps_of(id).iter().map(|s| Value::from(*s)).collect::<Vec<_>>() }),
        );
    }
    Value::Object(m)
}

pub fn method_ids() -> Vec<String> {
    METHOD_IDS.iter().map(|s| (*s).to_string()).collect()
}

/// `ROLES[id]`: the prompt each step needs.
pub fn roles_of(id: &str) -> &'static [&'static str] {
    match id {
        "3P" => &["start", "second", "end"],
        "SCE" => &["start", "center", "end"],
        "SCA" => &["start", "center", "angle"],
        "SCL" => &["start", "center", "length"],
        "SEA" => &["start", "end", "angle"],
        "SED" => &["start", "end", "direction"],
        "SER" => &["start", "end", "radius"],
        "CSE" => &["center", "start", "end"],
        "CSA" => &["center", "start", "angle"],
        "CSL" => &["center", "start", "length"],
        "CON" => &["end"],
        _ => &[],
    }
}

pub fn roles_json() -> Value {
    let mut m = Map::new();
    for id in METHOD_IDS {
        m.insert(id.to_string(), Value::Array(roles_of(id).iter().map(|s| Value::from(*s)).collect()));
    }
    Value::Object(m)
}

fn make(c: Pt, r: f64, a0: f64, a1: f64) -> Arc {
    Arc { cx: c.x, cy: c.y, r, a0: norm(a0), a1: norm(a1) }
}

fn arc_json(a: &Arc) -> Value {
    json!({ "cx": a.cx, "cy": a.cy, "r": a.r, "a0": a.a0, "a1": a.a1 })
}

fn ok(a: Arc) -> Value {
    json!({ "arc": arc_json(&a) })
}

fn err(code: &str) -> Value {
    json!({ "error": code })
}

fn circle3_pt(a: Pt, b: Pt, c: Pt) -> Option<(Pt, f64)> {
    let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
    if d.abs() < 1e-12 {
        return None;
    }
    let a2 = a.x * a.x + a.y * a.y;
    let b2 = b.x * b.x + b.y * b.y;
    let c2 = c.x * c.x + c.y * c.y;
    let cx = (a2 * (b.y - c.y) + b2 * (c.y - a.y) + c2 * (a.y - b.y)) / d;
    let cy = (a2 * (c.x - b.x) + b2 * (a.x - c.x) + c2 * (b.x - a.x)) / d;
    Some((Pt { x: cx, y: cy }, hypot(a.x - cx, a.y - cy)))
}

/// `circle3(a, b, c)`: centre and radius of the circle through three points, or null when they are in a line.
pub fn circle3(a: &Value, b: &Value, c: &Value) -> Value {
    let (Some(a), Some(b), Some(c)) = (pt(Some(a)), pt(Some(b)), pt(Some(c))) else {
        return Value::Null;
    };
    match circle3_pt(a, b, c) {
        Some((k, r)) => json!({ "cx": k.x, "cy": k.y, "r": r }),
        None => Value::Null,
    }
}

fn arc_through_pt(s: Pt, m: Pt, e: Pt) -> Option<Arc> {
    let (c, r) = circle3_pt(s, m, e)?;
    let ccw = (m.x - s.x) * (e.y - s.y) - (m.y - s.y) * (e.x - s.x) > 0.0;
    Some(if ccw { make(c, r, ang(c, s), ang(c, e)) } else { make(c, r, ang(c, e), ang(c, s)) })
}

/// `arcThrough(s, m, e)`: start, a point on the arc, end.
pub fn arc_through(s: &Value, m: &Value, e: &Value) -> Value {
    let (Some(s), Some(m), Some(e)) = (pt(Some(s)), pt(Some(m)), pt(Some(e))) else {
        return Value::Null;
    };
    match arc_through_pt(s, m, e) {
        Some(a) => arc_json(&a),
        None => Value::Null,
    }
}

/// The CCW arc from s to e with included angle theta in (0, 2π).
fn ccw_arc(s: Pt, e: Pt, theta: f64) -> Arc {
    let d = dist(s, e);
    let r = d / (2.0 * (theta / 2.0).sin());
    let h = r * (theta / 2.0).cos();
    let m = Pt { x: (s.x + e.x) / 2.0, y: (s.y + e.y) / 2.0 };
    let c = Pt { x: m.x - ((e.y - s.y) / d) * h, y: m.y + ((e.x - s.x) / d) * h };
    make(c, r.abs(), ang(c, s), ang(c, e))
}

/// Start, end, signed included angle (positive CCW from start to end).
fn from_sea(s: Pt, e: Pt, theta: f64) -> Value {
    if dist(s, e) < EPS {
        return err("same");
    }
    let t = theta.abs();
    if t < EPS || t >= TAU - EPS {
        return err("angle");
    }
    ok(if theta > 0.0 { ccw_arc(s, e, t) } else { ccw_arc(e, s, t) })
}

/// Start, centre, signed included angle.
fn from_sca(s: Pt, c: Pt, theta: f64) -> Value {
    let r = dist(c, s);
    if r < EPS {
        return err("same");
    }
    if theta.abs() < EPS {
        return err("angle");
    }
    let a = ang(c, s);
    let t = theta.clamp(-TAU, TAU);
    ok(if theta > 0.0 { make(c, r, a, a + t) } else { make(c, r, a + t, a) })
}

fn ok_arc_through(s: Option<&Value>, m: Option<&Value>, e: Option<&Value>) -> Option<Arc> {
    arc_through_pt(pt(s)?, pt(m)?, pt(e)?)
}

/// `solve(id, v, from)`: v holds the inputs in the order of ROLES[id]; Continue also takes `from` = { x, y, dir } (the
/// end and end-tangent of the last line or arc). → { arc } or { error: 'same' | 'line' | 'chord' | 'angle' |
/// 'direction' | 'radius' | 'method' }.
pub fn solve(id: &str, v: &Value, from: Option<&Value>) -> Value {
    let v: Vec<Value> = v.as_array().cloned().unwrap_or_default();
    match id {
        "3P" => match ok_arc_through(v.first(), v.get(1), v.get(2)) {
            Some(a) => ok(a),
            None => err("line"),
        },
        "SCE" | "CSE" => {
            let (s, c) = if id == "SCE" { (pt(v.first()), pt(v.get(1))) } else { (pt(v.get(1)), pt(v.first())) };
            let e = pt(v.get(2));
            let (Some(s), Some(c), Some(e)) = (s, c, e) else {
                return err("same");
            };
            let r = dist(c, s);
            if r < EPS || dist(c, e) < EPS {
                return err("same");
            }
            ok(make(c, r, ang(c, s), ang(c, e)))
        }
        "SCA" => match (pt(v.first()), pt(v.get(1))) {
            (Some(s), Some(c)) => from_sca(s, c, num(v.get(2))),
            _ => err("same"),
        },
        "CSA" => match (pt(v.get(1)), pt(v.first())) {
            (Some(s), Some(c)) => from_sca(s, c, num(v.get(2))),
            _ => err("same"),
        },
        "SCL" | "CSL" => {
            let (s, c) = if id == "SCL" { (pt(v.first()), pt(v.get(1))) } else { (pt(v.get(1)), pt(v.first())) };
            let (Some(s), Some(c)) = (s, c) else {
                return err("same");
            };
            let r = dist(c, s);
            let len = num(v.get(2));
            if r < EPS {
                return err("same");
            }
            if len.abs() < EPS || len.abs() > 2.0 * r + EPS {
                return err("chord");
            }
            let t = 2.0 * (1.0f64).min(len.abs() / (2.0 * r)).asin();
            from_sca(s, c, if len > 0.0 { t } else { -t })
        }
        "SEA" => match (pt(v.first()), pt(v.get(1))) {
            (Some(s), Some(e)) => from_sea(s, e, num(v.get(2))),
            _ => err("same"),
        },
        "SER" => {
            let (Some(s), Some(e)) = (pt(v.first()), pt(v.get(1))) else {
                return err("same");
            };
            let rad = num(v.get(2));
            let d = dist(s, e);
            if d < EPS {
                return err("same");
            }
            if rad.abs() < EPS || d > 2.0 * rad.abs() + EPS {
                return err("radius");
            }
            let t = 2.0 * (1.0f64).min(d / (2.0 * rad.abs())).asin();
            from_sea(s, e, if rad > 0.0 { t } else { TAU - t })
        }
        "SED" | "CON" => {
            let (s, e, dir) = if id == "CON" {
                let s = from.and_then(|f| pt(Some(f)));
                let e = pt(v.first());
                let dir = from.and_then(|f| f.get("dir")).and_then(Value::as_f64);
                (s, e, dir)
            } else {
                (pt(v.first()), pt(v.get(1)), v.get(2).and_then(Value::as_f64))
            };
            let (Some(s), Some(e), Some(dir)) = (s, e, dir) else {
                return err("direction");
            };
            if !dir.is_finite() {
                return err("direction");
            }
            if dist(s, e) < EPS {
                return err("same");
            }
            let mut b = ang(s, e) - dir; // chord angle off the tangent: the included angle is twice it
            b = ((b + std::f64::consts::PI) % TAU + TAU) % TAU - std::f64::consts::PI;
            if b.abs() < EPS || (b.abs() - std::f64::consts::PI).abs() < EPS {
                return err("direction"); // the end lies on the tangent: a line
            }
            from_sea(s, e, 2.0 * b)
        }
        _ => err("method"),
    }
}

/// What the pointer at `cur` means for the input still to be given (`v` holds the inputs so far): the point itself; the
/// angle swept from the start's ray round the centre (SCA) or the angle of the arc through start, pointer and end (SEA);
/// the distance from the start for a length or a radius; the direction from the start for a direction.
pub fn pointer_value(id: &str, v: &Value, cur: &Value, from: Option<&Value>) -> Value {
    let v: Vec<Value> = v.as_array().cloned().unwrap_or_default();
    let roles = roles_of(id);
    let idx = if id == "CON" { 0usize } else { v.len() };
    let role = roles.get(idx).copied().unwrap_or("");
    let start =
        if id == "CON" { from.and_then(|f| pt(Some(f))) } else { roles.iter().position(|r| *r == "start").and_then(|i| pt(v.get(i))) };
    let ctr = roles.iter().position(|r| *r == "center").and_then(|i| pt(v.get(i)));
    match role {
        "angle" => {
            if let (Some(start), Some(ctr)) = (start, ctr) {
                let curp = match pt(Some(cur)) {
                    Some(p) => p,
                    None => return Value::from(0.0),
                };
                let (ux, uy) = (start.x - ctr.x, start.y - ctr.y);
                let (wx, wy) = (curp.x - ctr.x, curp.y - ctr.y);
                return Value::from((ux * wy - uy * wx).atan2(ux * wx + uy * wy));
            }
            let start = match start {
                Some(s) => s,
                None => return Value::from(0.0),
            };
            let curp = match pt(Some(cur)) {
                Some(p) => p,
                None => return Value::from(0.0),
            };
            let end_at = roles.iter().position(|r| *r == "end").and_then(|i| pt(v.get(i)));
            let Some(end) = end_at else {
                return Value::from(0.0);
            };
            let Some(a) = arc_through_pt(start, curp, end) else {
                return Value::from(0.0);
            };
            let s0 = start_point_pt(&a);
            let sw = sweep_arc(&a);
            return Value::from(if hypot(s0.x - start.x, s0.y - start.y) < 1e-6 * (1.0 + a.r) { sw } else { -sw });
        }
        "length" | "radius" => match (start, pt(Some(cur))) {
            (Some(s), Some(c)) => Value::from(dist(s, c)),
            _ => Value::from(f64::NAN),
        },
        "direction" => match (start, pt(Some(cur))) {
            (Some(s), Some(c)) => Value::from(ang(s, c)),
            _ => Value::from(f64::NAN),
        },
        _ => cur.clone(),
    }
}

/// The arc while the last input is still being chosen with the pointer at `cur`. → { arc } or null.
pub fn drag(id: &str, v: &Value, cur: &Value, from: Option<&Value>) -> Value {
    let v: Vec<Value> = v.as_array().cloned().unwrap_or_default();
    let roles = roles_of(id);
    if id != "CON" && v.len() + 1 != roles.len() {
        return Value::Null;
    }
    let mut list: Vec<Value> = if id == "CON" { Vec::new() } else { v.clone() };
    list.push(pointer_value(id, &Value::Array(v), cur, from));
    let r = solve(id, &Value::Array(list), from);
    if r.get("arc").is_some() { r } else { Value::Null }
}

fn arc_of(a: &Value) -> Option<Arc> {
    Some(Arc {
        cx: a.get("cx")?.as_f64()?,
        cy: a.get("cy")?.as_f64()?,
        r: a.get("r")?.as_f64()?,
        a0: a.get("a0")?.as_f64()?,
        a1: a.get("a1")?.as_f64()?,
    })
}

fn sweep_arc(a: &Arc) -> f64 {
    let s = norm(a.a1 - a.a0);
    if s == 0.0 { TAU } else { s }
}

fn start_point_pt(a: &Arc) -> Pt {
    Pt { x: a.cx + a.a0.cos() * a.r, y: a.cy + a.a0.sin() * a.r }
}

/// `sweep(a)`: the sweep of an arc, radians (0, 2π].
pub fn sweep(a: &Value) -> f64 {
    match arc_of(a) {
        Some(a) => sweep_arc(&a),
        None => f64::NAN,
    }
}

pub fn start_point(a: &Value) -> Value {
    match arc_of(a) {
        Some(a) => {
            let p = start_point_pt(&a);
            json!({ "x": p.x, "y": p.y })
        }
        None => Value::Null,
    }
}

fn end_point_pt(a: &Arc) -> Pt {
    Pt { x: a.cx + a.a1.cos() * a.r, y: a.cy + a.a1.sin() * a.r }
}

pub fn end_point(a: &Value) -> Value {
    match arc_of(a) {
        Some(a) => {
            let p = end_point_pt(&a);
            json!({ "x": p.x, "y": p.y })
        }
        None => Value::Null,
    }
}

pub fn mid_point(a: &Value) -> Value {
    match arc_of(a) {
        Some(a) => {
            let t = a.a0 + sweep_arc(&a) / 2.0;
            json!({ "x": a.cx + t.cos() * a.r, "y": a.cy + t.sin() * a.r })
        }
        None => Value::Null,
    }
}

/// Start, middle and end: for a host that stores an arc as three points.
pub fn three_points(a: &Value) -> Value {
    json!([start_point(a), mid_point(a), end_point(a)])
}

/// The end point and the direction of travel there, for Continue.
pub fn end_tangent(a: &Value) -> Value {
    match arc_of(a) {
        Some(a) => {
            let p = end_point_pt(&a);
            json!({ "x": p.x, "y": p.y, "dir": a.a1 + std::f64::consts::PI / 2.0 })
        }
        None => Value::Null,
    }
}
