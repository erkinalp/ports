//! cam-lead.js — 0.15 MW.742: the lead-in and lead-out of a Contour, one kind for each end, and the check that keeps a
//! lead on the air side (DOM-free, no words). The whole module:
//!
//!   kind 'arc'      a quarter circle that ends (in) or starts (out) along the direction of travel; size = its radius
//!        'square'   a straight line square to the direction of travel; size = its length
//!        'tangent'  a straight line along the direction of travel; size = its length
//!        'none'     no lead: the tool goes down on the path itself
//!
//! Old jobs name no kind: their arcs are still made by cam-paths.js leadArcs, unchanged. [`lead_prim`] makes one end's
//! lead at the first size on one of the permitted sides that `clear` passes; [`lead_clear`] is that check (the wall
//! distance on the permitted side and the part under the tool over the prim); [`height_under`] is the highest part
//! under a tool of radius R at a point.

use crate::cam_offset as o;
use crate::js;
use crate::jv;
use serde_json::Value;

/// The lead kinds; `arc` is a quarter circle, `square` a straight line square to travel, `tangent` a straight line along
/// it, `none` no lead.
pub const LEAD_KINDS: [&str; 4] = ["arc", "none", "square", "tangent"];
/// mm, a line lead with no length typed.
pub const LEAD_LENGTH: f64 = 5.0;

/// `newLead(p)`: true when an operation asks for anything but the two arcs it always had.
pub fn new_lead(p: &Value) -> bool {
    jv::truthy(p.get("leadIn")) || jv::truthy(p.get("leadOut")) || p.get("startAt").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
}

/// `build(end, kind, P, t, side, size)`: one lead prim at point P where the path travels in direction t; side +1 =
/// left of travel, −1 = right; end 'in' | 'out'.
fn build(end: &str, kind: &str, p: [f64; 2], t: [f64; 2], side: f64, size: f64) -> Value {
    let n = [-t[1] * side, t[0] * side];
    if kind == "square" {
        let q = [p[0] + n[0] * size, p[1] + n[1] * size];
        return if end == "in" { o::line(q, p) } else { o::line(p, q) };
    }
    if kind == "tangent" {
        let k = if end == "in" { -size } else { size };
        let q = [p[0] + t[0] * k, p[1] + t[1] * k];
        return if end == "in" { o::line(q, p) } else { o::line(p, q) };
    }
    let c = [p[0] + n[0] * size, p[1] + n[1] * size];
    let a = js::atan2(p[1] - c[1], p[0] - c[0]);
    let sw = (side * std::f64::consts::PI) / 2.0;
    if end == "in" { o::arc(c, size, a - sw, sw, None, Some(p)) } else { o::arc(c, size, a, sw, Some(p), None) }
}

/// `leadPrim(end, kind, P, t, size, sides, clear)`: the lead for one end — the first of the sizes size, size/2, size/4,
/// size/8 on one of `sides` that `clear(prim)` passes. → `{prim, size, short}`; None when there is none to make (kind
/// 'none', size 0); `{prim: null, size: 0, short: true}` when nothing clears.
pub fn lead_prim(
    end: &str,
    kind: &str,
    p: [f64; 2],
    t: [f64; 2],
    size: f64,
    sides: &[f64],
    clear: &dyn Fn(&Value) -> bool,
) -> Option<Value> {
    if kind == "none" || !(size > 0.01) {
        return None;
    }
    let mut k = 0;
    let mut s = size;
    while k < 4 && s > 0.01 {
        let tried: &[f64] = if kind == "tangent" { &sides[..sides.len().min(1)] } else { sides };
        for &side in tried {
            let prim = build(end, kind, p, t, side, s);
            if clear(&prim) {
                return Some(jv::obj(vec![("prim", prim), ("size", jv::num(s)), ("short", Value::Bool(k > 0))]));
            }
        }
        s /= 2.0;
        k += 1;
    }
    Some(jv::obj(vec![("prim", Value::Null), ("size", jv::num(0.0)), ("short", Value::Bool(true))]))
}

/// The options of [`lead_clear`] (`{wall, min, height, R, floor, tol}` in the JS; `tol` defaults to 0.002 mm).
pub struct LeadClear<'a> {
    /// distance from q to the outline on the permitted side (negative on the other side)
    pub wall: &'a dyn Fn([f64; 2]) -> f64,
    /// the wall distance that must hold along the whole prim
    pub min: f64,
    /// top of the part at (x, y) (−∞ where there is none)
    pub height: &'a dyn Fn(f64, f64) -> f64,
    /// tool radius (the JS's `R`)
    pub r: f64,
    /// the part under the tool must not stand above this
    pub floor: f64,
    /// chord tolerance of the wall check
    pub tol: f64,
}

impl<'a> LeadClear<'a> {
    /// The JS default `tol = 0.002`.
    pub fn new(wall: &'a dyn Fn([f64; 2]) -> f64, min: f64, height: &'a dyn Fn(f64, f64) -> f64, r: f64, floor: f64) -> Self {
        LeadClear { wall, min, height, r, floor, tol: 0.002 }
    }
}

/// `leadClear(prim, {wall, min, height, R, floor, tol})`: does a lead clear the part? Distance changes no faster than
/// the point moves, so halving the pieces that are not surely clear checks every point to within `tol`.
pub fn lead_clear(prim: &Value, opts: &LeadClear) -> bool {
    let l = o::length_of(prim);
    let at = |u: f64| o::point_at(prim, u);
    let mut stack = vec![(0.0_f64, 1.0_f64, (opts.wall)(at(0.0)), (opts.wall)(at(1.0)))];
    while let Some((a, b, fa, fb)) = stack.pop() {
        if fa < opts.min - opts.tol || fb < opts.min - opts.tol {
            return false;
        }
        let len = (b - a) * l;
        if js::min(fa, fb) - len / 2.0 >= opts.min - opts.tol || len <= opts.tol {
            continue;
        }
        let m = (a + b) / 2.0;
        let fm = (opts.wall)(at(m));
        stack.push((a, m, fa, fm));
        stack.push((m, b, fm, fb));
    }
    // the part under the tool: the middle, half way out and the rim (a hair inside it), at points no more than R/2 apart
    let n = js::max(1.0, (l / js::max(0.1, js::min(1.0, opts.r / 2.0))).ceil());
    let r1 = js::max(0.0, opts.r - 0.05);
    let ni = n as i64;
    for i in 0..=ni {
        let q = at(i as f64 / n);
        if (opts.height)(q[0], q[1]) > opts.floor {
            return false;
        }
        for j in 0..16 {
            let an = (j as f64 * std::f64::consts::PI) / 8.0;
            let c = js::cos(an);
            let s = js::sin(an);
            if (opts.height)(q[0] + r1 * c, q[1] + r1 * s) > opts.floor
                || (opts.height)(q[0] + (r1 / 2.0) * c, q[1] + (r1 / 2.0) * s) > opts.floor
            {
                return false;
            }
        }
    }
    true
}

/// `heightUnder(height, q, R)`: the highest part under a tool of radius R standing at q (the same points `leadClear`
/// looks at).
pub fn height_under(height: &dyn Fn(f64, f64) -> f64, q: [f64; 2], r: f64) -> f64 {
    let r1 = js::max(0.0, r - 0.05);
    let mut m = height(q[0], q[1]);
    for j in 0..16 {
        let an = (j as f64 * std::f64::consts::PI) / 8.0;
        let c = js::cos(an);
        let s = js::sin(an);
        m = js::max(m, js::max(height(q[0] + r1 * c, q[1] + r1 * s), height(q[0] + (r1 / 2.0) * c, q[1] + (r1 / 2.0) * s)));
    }
    m
}
