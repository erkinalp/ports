//! cam-offset.js — the 2D curve core of PartCraft's CAM (DOM-free): exact lines and circular arcs (no faceting) so
//! toolpaths are written as G1 lines and G2/G3 arcs. This is the prim core slice PAR-005 needs for the lead helpers
//! (`cam-lead.js`), the tab helpers (`cam-tabs.js`) and the later machine-model queries: the prim record
//!
//!   prim  {k:'L', s, e}                       line s → e (points [x, y])
//!         {k:'A', s, e, c, r, a0, sw}         arc about c, radius r, from angle a0 through signed sweep sw
//!                                             (sw > 0 counter-clockwise); s/e are its end points
//!   loop  [prim…] each prim's e is the next one's s, closed
//!
//! with [`line`], [`arc`], [`circle`], [`length_of`], [`point_at`], [`tangent_at`], [`reverse_prim`],
//! [`reverse_loop`], [`loop_length`], [`sub_prim`], [`arc_param`], [`dist_to_prim`], [`closest_on_prim`] and
//! [`split_at_lengths`]. The offsetting half of cam-offset.js (`offsetRegion`, `splitAll`, `chain`, `mergeLoop`,
//! `orientRegion`, `winding`, `intersect`, `startNearest`, `limitArcs`, `samplePrim`, `boxOf`, `boxOfLoops`) remains
//! for a later slice. Prims are JSON values, as the rest of the CAM modules keep them.

use crate::js;
use crate::jv;
use serde_json::Value;

/// `TAU`: a full turn in radians.
pub const TAU: f64 = std::f64::consts::TAU;
/// `EPS`: parameter tolerance.
pub const EPS: f64 = 1e-9;
/// `TOL`: mm, distance tolerance for trimming.
pub const TOL: f64 = 1e-6;
/// `JOIN`: mm, end points closer than this are the same point when chaining.
pub const JOIN: f64 = 1e-5;

fn pt(v: Option<&Value>) -> [f64; 2] {
    let a = jv::arr(v);
    let g = |i: usize| a.get(i).and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
    [g(0), g(1)]
}
fn pt2_of(v: &Value) -> [f64; 2] {
    pt(Some(v))
}
fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    js::hypot2(a[0] - b[0], a[1] - b[1])
}
fn unit(a: [f64; 2]) -> [f64; 2] {
    let l = js::hypot2(a[0], a[1]);
    let l = if l != 0.0 && !l.is_nan() { l } else { 1.0 };
    [a[0] / l, a[1] / l]
}
fn polar(c: [f64; 2], r: f64, a: f64) -> [f64; 2] {
    [c[0] + r * js::cos(a), c[1] + r * js::sin(a)]
}
/// `mod(a, m) = ((a % m) + m) % m`.
fn md(a: f64, m: f64) -> f64 {
    ((a % m) + m) % m
}
fn kind(p: &Value) -> &str {
    p.get("k").and_then(Value::as_str).unwrap_or("")
}
fn num(p: &Value, k: &str) -> f64 {
    jv::n(p, k)
}

/// `line(s, e)`: a straight prim.
pub fn line(s: [f64; 2], e: [f64; 2]) -> Value {
    jv::obj(vec![("k", "L".into()), ("s", jv::pt2(s)), ("e", jv::pt2(e))])
}

/// `arc(c, r, a0, sw, s, e)`: an arc about c; missing end points lie on the arc.
pub fn arc(c: [f64; 2], r: f64, a0: f64, sw: f64, s: Option<[f64; 2]>, e: Option<[f64; 2]>) -> Value {
    let s = s.unwrap_or_else(|| polar(c, r, a0));
    let e = e.unwrap_or_else(|| polar(c, r, a0 + sw));
    jv::obj(vec![
        ("k", "A".into()),
        ("c", jv::pt2(c)),
        ("r", jv::num(r)),
        ("a0", jv::num(a0)),
        ("sw", jv::num(sw)),
        ("s", jv::pt2(s)),
        ("e", jv::pt2(e)),
    ])
}

/// `circle(c, r, ccw, a0)`: a full circle as one prim, starting at angle a0.
pub fn circle(c: [f64; 2], r: f64, ccw: bool, a0: f64) -> Value {
    let s = polar(c, r, a0);
    arc(c, r, a0, if ccw { TAU } else { -TAU }, Some(s), Some(s))
}

/// `lengthOf(p)`: a line's length, or an arc's `|sw| · r`.
pub fn length_of(p: &Value) -> f64 {
    if kind(p) == "L" {
        dist(pt2_of(p.get("s").unwrap_or(&Value::Null)), pt2_of(p.get("e").unwrap_or(&Value::Null)))
    } else {
        num(p, "sw").abs() * num(p, "r")
    }
}

/// `pointAt(p, t)`: the point at share t of a prim (t clamped to its ends).
pub fn point_at(p: &Value, t: f64) -> [f64; 2] {
    if t <= 0.0 {
        return pt2_of(p.get("s").unwrap_or(&Value::Null));
    }
    if t >= 1.0 {
        return pt2_of(p.get("e").unwrap_or(&Value::Null));
    }
    let s = pt2_of(p.get("s").unwrap_or(&Value::Null));
    let e = pt2_of(p.get("e").unwrap_or(&Value::Null));
    if kind(p) == "L" {
        [s[0] + (e[0] - s[0]) * t, s[1] + (e[1] - s[1]) * t]
    } else {
        let c = pt2_of(p.get("c").unwrap_or(&Value::Null));
        polar(c, num(p, "r"), num(p, "a0") + num(p, "sw") * t)
    }
}

/// `tangentAt(p, t)`: the unit direction of travel at t.
pub fn tangent_at(p: &Value, t: f64) -> [f64; 2] {
    if kind(p) == "L" {
        let s = pt2_of(p.get("s").unwrap_or(&Value::Null));
        let e = pt2_of(p.get("e").unwrap_or(&Value::Null));
        return unit(sub(e, s));
    }
    let a = num(p, "a0") + num(p, "sw") * t;
    let g = js::sign(num(p, "sw"));
    [-js::sin(a) * g, js::cos(a) * g]
}

/// `reversePrim(p)`: the same curve travelled the other way.
pub fn reverse_prim(p: &Value) -> Value {
    if kind(p) == "L" {
        return line(pt2_of(p.get("e").unwrap_or(&Value::Null)), pt2_of(p.get("s").unwrap_or(&Value::Null)));
    }
    let c = pt2_of(p.get("c").unwrap_or(&Value::Null));
    let r = num(p, "r");
    let a0 = num(p, "a0");
    let sw = num(p, "sw");
    arc(c, r, a0 + sw, -sw, Some(pt2_of(p.get("e").unwrap_or(&Value::Null))), Some(pt2_of(p.get("s").unwrap_or(&Value::Null))))
}

/// `reverseLoop(l)`: the loop reversed and every prim reversed.
pub fn reverse_loop(l: &[Value]) -> Vec<Value> {
    l.iter().rev().map(reverse_prim).collect()
}

/// `loopLength(l)`: the sum of the prims' lengths.
pub fn loop_length(l: &[Value]) -> f64 {
    l.iter().map(length_of).sum()
}

/// `subPrim(p, t0, t1, s, e)`: the part of p between parameters t0 < t1; end points may be given to keep shared
/// points identical.
pub fn sub_prim(p: &Value, t0: f64, t1: f64, s: Option<[f64; 2]>, e: Option<[f64; 2]>) -> Value {
    let s = s.unwrap_or_else(|| point_at(p, t0));
    let e = e.unwrap_or_else(|| point_at(p, t1));
    if kind(p) == "L" {
        return line(s, e);
    }
    let c = pt2_of(p.get("c").unwrap_or(&Value::Null));
    let a0 = num(p, "a0");
    let sw = num(p, "sw");
    arc(c, num(p, "r"), a0 + sw * t0, sw * (t1 - t0), Some(s), Some(e))
}

/// `arcParam(p, a, eps)`: is angle a on the arc? → parameter t in [0, 1] or −1.
pub fn arc_param(p: &Value, a: f64, eps: f64) -> f64 {
    let a0 = num(p, "a0");
    let sw = num(p, "sw");
    let span = sw.abs();
    if span >= TAU - eps {
        return md((a - a0) * js::sign(sw), TAU) / TAU;
    }
    let mut u = if sw > 0.0 { md(a - a0, TAU) } else { md(a0 - a, TAU) };
    if u > span + eps {
        if u > TAU - eps {
            u = 0.0;
        } else {
            return -1.0;
        }
    }
    js::min(1.0, u / span)
}

/// `distToPrim(q, p)`: closest distance from point q to a prim.
pub fn dist_to_prim(q: [f64; 2], p: &Value) -> f64 {
    if kind(p) == "L" {
        let s = pt2_of(p.get("s").unwrap_or(&Value::Null));
        let e = pt2_of(p.get("e").unwrap_or(&Value::Null));
        let d = sub(e, s);
        let l2 = dot(d, d);
        let t = if l2 > 0.0 { js::max(0.0, js::min(1.0, dot(sub(q, s), d) / l2)) } else { 0.0 };
        return dist(q, [s[0] + d[0] * t, s[1] + d[1] * t]);
    }
    let c = pt2_of(p.get("c").unwrap_or(&Value::Null));
    let v = sub(q, c);
    let rho = js::hypot2(v[0], v[1]);
    if rho < 1e-300 || arc_param(p, js::atan2(v[1], v[0]), 1e-12) >= 0.0 {
        return (rho - num(p, "r")).abs();
    }
    js::min(dist(q, pt2_of(p.get("s").unwrap_or(&Value::Null))), dist(q, pt2_of(p.get("e").unwrap_or(&Value::Null))))
}

/// `closestOnPrim(q, p)`: the closest point of a prim to q → `{t, p, d}`.
pub fn closest_on_prim(q: [f64; 2], p: &Value) -> Value {
    if kind(p) == "L" {
        let s = pt2_of(p.get("s").unwrap_or(&Value::Null));
        let e = pt2_of(p.get("e").unwrap_or(&Value::Null));
        let d = sub(e, s);
        let l2 = dot(d, d);
        let t = if l2 > 0.0 { js::max(0.0, js::min(1.0, dot(sub(q, s), d) / l2)) } else { 0.0 };
        let x = point_at(p, t);
        return jv::obj(vec![("t", jv::num(t)), ("p", jv::pt2(x)), ("d", jv::num(dist(q, x)))]);
    }
    let c = pt2_of(p.get("c").unwrap_or(&Value::Null));
    let v = sub(q, c);
    let t = arc_param(p, js::atan2(v[1], v[0]), 1e-12);
    if t >= 0.0 {
        let x = point_at(p, t);
        return jv::obj(vec![("t", jv::num(t)), ("p", jv::pt2(x)), ("d", jv::num(dist(q, x)))]);
    }
    let s = pt2_of(p.get("s").unwrap_or(&Value::Null));
    let e = pt2_of(p.get("e").unwrap_or(&Value::Null));
    let ds = dist(q, s);
    let de = dist(q, e);
    if ds <= de {
        jv::obj(vec![("t", jv::num(0.0)), ("p", jv::pt2(s)), ("d", jv::num(ds))])
    } else {
        jv::obj(vec![("t", jv::num(1.0)), ("p", jv::pt2(e)), ("d", jv::num(de))])
    }
}

/// `splitAtLengths(loop, cuts)`: split a loop at arc lengths (sorted, 0..total) → the prim lists between them.
pub fn split_at_lengths(loop_: &[Value], cuts: &[f64]) -> Vec<Vec<Value>> {
    let mut out: Vec<Vec<Value>> = vec![Vec::new()];
    let mut acc = 0.0;
    let mut ci = 0usize;
    for p0 in loop_ {
        let mut p = p0.clone();
        let mut l = length_of(&p);
        let mut base = acc;
        while ci < cuts.len() && cuts[ci] < base + l - JOIN {
            if cuts[ci] <= base + JOIN {
                if !out.last().is_some_and(Vec::is_empty) {
                    out.push(Vec::new());
                }
                ci += 1;
                continue;
            }
            let t = (cuts[ci] - base) / l;
            let x = point_at(&p, t);
            let pstart = pt2_of(p.get("s").unwrap_or(&Value::Null));
            let pend = pt2_of(p.get("e").unwrap_or(&Value::Null));
            out.last_mut().unwrap().push(sub_prim(&p, 0.0, t, Some(pstart), Some(x)));
            out.push(Vec::new());
            p = sub_prim(&p, t, 1.0, Some(x), Some(pend));
            base = cuts[ci];
            l = length_of(&p);
            ci += 1;
        }
        out.last_mut().unwrap().push(p);
        acc += length_of(p0);
    }
    out
}
