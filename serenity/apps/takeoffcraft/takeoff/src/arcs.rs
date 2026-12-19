//! `arcs/arcs.js` (lib/arcs, TakeoffCraft 0.9 FX.137) — the eleven ways to draw an arc, the solver every drawing app
//! shares. DOM-free, 2D, plain points. Every arc runs counter-clockwise from its start to its end
//! `{ cx, cy, r, a0, a1 }` (angles normalised to [0, 2π)). A positive angle, length or radius is the short way round
//! CCW; a negative angle or chord length is the clockwise arc (stored as the CCW arc between the same ends); a negative
//! radius is the major arc.

use crate::geom::P;
use crate::jsmath::{atan2, cos, sin};
use cc_m3d::js::hypot2;
use core::f64::consts::PI;

const TAU: f64 = PI * 2.0;
const EPS: f64 = 1e-9;

/// A point or a scalar input of the solver.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum In {
    P(P),
    N(f64),
}

impl In {
    pub fn point(self) -> Option<P> {
        if let In::P(p) = self { Some(p) } else { None }
    }
    pub fn number(self) -> f64 {
        if let In::N(x) = self { x } else { f64::NAN }
    }
}

/// An arc as the solver returns it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arc {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub a0: f64,
    pub a1: f64,
}

/// The end and end-tangent of the last line or arc, for Continue.
#[derive(Debug, Clone, Copy)]
pub struct From {
    pub p: P,
    pub dir: f64,
}

const METHOD_IDS: [&str; 11] = ["3P", "SCE", "SCA", "SCL", "SEA", "SED", "SER", "CSE", "CSA", "CSL", "CON"];

/// `METHOD_IDS`.
pub fn method_ids() -> &'static [&'static str] {
    &METHOD_IDS
}

/// `ROLES[id]`: the prompt each step needs.
pub fn roles(id: &str) -> Option<&'static [&'static str]> {
    Some(match id {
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
        _ => return None,
    })
}

fn norm(a: f64) -> f64 {
    let mut x = a % TAU;
    if x < 0.0 {
        x += TAU;
    }
    if x > TAU - 1e-12 { 0.0 } else { x }
}

fn ang(a: P, b: P) -> f64 {
    atan2(b.y - a.y, b.x - a.x)
}

fn dist(a: P, b: P) -> f64 {
    hypot2(b.x - a.x, b.y - a.y)
}

fn make(cx: f64, cy: f64, r: f64, a0: f64, a1: f64) -> Arc {
    Arc { cx, cy, r, a0: norm(a0), a1: norm(a1) }
}

fn pv(v: &[In], i: usize) -> P {
    v.get(i).copied().and_then(In::point).unwrap_or(P::new(f64::NAN, f64::NAN))
}
fn nv(v: &[In], i: usize) -> f64 {
    v.get(i).copied().map_or(f64::NAN, In::number)
}

/// Centre and radius of the circle through three points, or None when they are in a line.
pub fn circle3(a: P, b: P, c: P) -> Option<(f64, f64, f64)> {
    let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
    if d.abs() < 1e-12 {
        return None;
    }
    let a2 = a.x * a.x + a.y * a.y;
    let b2 = b.x * b.x + b.y * b.y;
    let c2 = c.x * c.x + c.y * c.y;
    let cx = (a2 * (b.y - c.y) + b2 * (c.y - a.y) + c2 * (a.y - b.y)) / d;
    let cy = (a2 * (c.x - b.x) + b2 * (a.x - c.x) + c2 * (b.x - a.x)) / d;
    Some((cx, cy, hypot2(a.x - cx, a.y - cy)))
}

/// Start, a point on the arc, end.
pub fn arc_through(s: P, m: P, e: P) -> Option<Arc> {
    let (cx, cy, r) = circle3(s, m, e)?;
    let c = P::new(cx, cy);
    let ccw = (m.x - s.x) * (e.y - s.y) - (m.y - s.y) * (e.x - s.x) > 0.0;
    if ccw { Some(make(cx, cy, r, ang(c, s), ang(c, e))) } else { Some(make(cx, cy, r, ang(c, e), ang(c, s))) }
}

/// The CCW arc from s to e with included angle theta in (0, 2π).
fn ccw_arc(s: P, e: P, theta: f64) -> Arc {
    let d = dist(s, e);
    let r = d / (2.0 * sin(theta / 2.0));
    let h = r * cos(theta / 2.0);
    let mx = (s.x + e.x) / 2.0;
    let my = (s.y + e.y) / 2.0;
    let cx = mx - ((e.y - s.y) / d) * h;
    let cy = my + ((e.x - s.x) / d) * h;
    let c = P::new(cx, cy);
    make(cx, cy, r.abs(), ang(c, s), ang(c, e))
}

fn from_sea(s: P, e: P, theta: f64) -> Result<Arc, &'static str> {
    if dist(s, e) < EPS {
        return Err("same");
    }
    let t = theta.abs();
    if t < EPS || t >= TAU - EPS {
        return Err("angle");
    }
    Ok(if theta > 0.0 { ccw_arc(s, e, t) } else { ccw_arc(e, s, t) })
}

fn from_sca(s: P, c: P, theta: f64) -> Result<Arc, &'static str> {
    let r = dist(c, s);
    if r < EPS {
        return Err("same");
    }
    if theta.abs() < EPS {
        return Err("angle");
    }
    let a = ang(c, s);
    let t = if theta.is_nan() { f64::NAN } else { theta.max(-TAU).min(TAU) };
    Ok(if theta > 0.0 { make(c.x, c.y, r, a, a + t) } else { make(c.x, c.y, r, a + t, a) })
}

/// Solve a method. `v` holds the inputs in the order of `roles(id)`; Continue also takes `from` = the end and
/// end-tangent of the last line or arc. → the arc or the error word.
pub fn solve(id: &str, v: &[In], from: Option<From>) -> Result<Arc, &'static str> {
    match id {
        "3P" => arc_through(pv(v, 0), pv(v, 1), pv(v, 2)).ok_or("line"),
        "SCE" | "CSE" => {
            let (s, c) = if id == "SCE" { (pv(v, 0), pv(v, 1)) } else { (pv(v, 1), pv(v, 0)) };
            let e = pv(v, 2);
            let r = dist(c, s);
            if r < EPS || dist(c, e) < EPS {
                return Err("same");
            }
            Ok(make(c.x, c.y, r, ang(c, s), ang(c, e)))
        }
        "SCA" => from_sca(pv(v, 0), pv(v, 1), nv(v, 2)),
        "CSA" => from_sca(pv(v, 1), pv(v, 0), nv(v, 2)),
        "SCL" | "CSL" => {
            let (s, c) = if id == "SCL" { (pv(v, 0), pv(v, 1)) } else { (pv(v, 1), pv(v, 0)) };
            let r = dist(c, s);
            let len = nv(v, 2);
            if r < EPS {
                return Err("same");
            }
            if len.abs() < EPS || len.abs() > 2.0 * r + EPS {
                return Err("chord");
            }
            let t = 2.0 * libm::asin((len.abs() / (2.0 * r)).min(1.0));
            from_sca(s, c, if len > 0.0 { t } else { -t })
        }
        "SEA" => from_sea(pv(v, 0), pv(v, 1), nv(v, 2)),
        "SER" => {
            let s = pv(v, 0);
            let e = pv(v, 1);
            let rad = nv(v, 2);
            let d = dist(s, e);
            if d < EPS {
                return Err("same");
            }
            if rad.abs() < EPS || d > 2.0 * rad.abs() + EPS {
                return Err("radius");
            }
            let t = 2.0 * libm::asin((d / (2.0 * rad.abs())).min(1.0));
            from_sea(s, e, if rad > 0.0 { t } else { TAU - t })
        }
        "SED" | "CON" => {
            let (s, e, dir) = if id == "CON" {
                let Some(f) = from else { return Err("direction") };
                (f.p, pv(v, 0), f.dir)
            } else {
                (pv(v, 0), pv(v, 1), nv(v, 2))
            };
            if s.x.is_nan() || !dir.is_finite() {
                return Err("direction");
            }
            if dist(s, e) < EPS {
                return Err("same");
            }
            let mut b = ang(s, e) - dir;
            b = ((b + PI) % TAU + TAU) % TAU - PI;
            if b.abs() < EPS || ((b.abs() - PI).abs() < EPS) {
                return Err("direction");
            }
            from_sea(s, e, 2.0 * b)
        }
        _ => Err("method"),
    }
}

/// What the pointer at `cur` means for the input still to be given (`v` holds the inputs so far): the point itself; the
/// angle swept from the start's ray round the centre (Start, Center, Angle) or the angle of the arc through start,
/// pointer and end (Start, End, Angle); the distance from the start for a length or radius; the direction from the
/// start for a direction.
pub fn pointer_value(id: &str, v: &[In], cur: P, from: Option<From>) -> In {
    let Some(ro) = roles(id) else { return In::P(cur) };
    let idx = if id == "CON" { 0 } else { v.len() };
    let Some(role) = ro.get(idx).copied() else { return In::P(cur) };
    let start = if id == "CON" {
        from.map_or(P::new(f64::NAN, f64::NAN), |f| f.p)
    } else {
        pv(v, ro.iter().position(|r| *r == "start").unwrap_or(0))
    };
    let ctr = ro.iter().position(|r| *r == "center").map(|i| pv(v, i));
    match role {
        "angle" => {
            if let Some(c) = ctr {
                let ux = start.x - c.x;
                let uy = start.y - c.y;
                let wx = cur.x - c.x;
                let wy = cur.y - c.y;
                In::N(atan2(ux * wy - uy * wx, ux * wx + uy * wy))
            } else {
                let e = pv(v, ro.iter().position(|r| *r == "end").unwrap_or(0));
                let Some(a) = arc_through(start, cur, e) else { return In::N(0.0) };
                let s0 = start_point(&a);
                if hypot2(s0.x - start.x, s0.y - start.y) < 1e-6 * (1.0 + a.r) { In::N(sweep(&a)) } else { In::N(-sweep(&a)) }
            }
        }
        "length" | "radius" => In::N(dist(start, cur)),
        "direction" => In::N(ang(start, cur)),
        _ => In::P(cur),
    }
}

/// The arc while the last input is still being chosen with the pointer at `cur` (solver frame); None otherwise.
pub fn drag(id: &str, v: &[In], cur: P, from: Option<From>) -> Option<Arc> {
    let ro = roles(id)?;
    if id != "CON" && v.len() != ro.len().saturating_sub(1) {
        return None;
    }
    let pv_ = pointer_value(id, v, cur, from);
    let mut vv: Vec<In> = if id == "CON" { Vec::new() } else { v.to_vec() };
    vv.push(pv_);
    solve(id, &vv, from).ok()
}

/// Sweep of an arc, radians (0, 2π].
pub fn sweep(a: &Arc) -> f64 {
    let s = norm(a.a1 - a.a0);
    if s == 0.0 { TAU } else { s }
}

/// `startPoint(a)`.
pub fn start_point(a: &Arc) -> P {
    P::new(a.cx + cos(a.a0) * a.r, a.cy + sin(a.a0) * a.r)
}
/// `endPoint(a)`.
pub fn end_point(a: &Arc) -> P {
    P::new(a.cx + cos(a.a1) * a.r, a.cy + sin(a.a1) * a.r)
}
/// `midPoint(a)`.
pub fn mid_point(a: &Arc) -> P {
    let t = a.a0 + sweep(a) / 2.0;
    P::new(a.cx + cos(t) * a.r, a.cy + sin(t) * a.r)
}
/// Start, middle and end.
pub fn three_points(a: &Arc) -> [P; 3] {
    [start_point(a), mid_point(a), end_point(a)]
}
/// The end point and the direction of travel there, for Continue.
pub fn end_tangent(a: &Arc) -> From {
    From { p: end_point(a), dir: a.a1 + PI / 2.0 }
}
