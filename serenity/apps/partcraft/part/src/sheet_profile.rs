//! sheet-profile.js — an edge flange whose flat leg takes its outline and holes from a sketch (DOM-free): the port of
//! `flangeOutline(sk, segments, edgeLen)`.
//!
//! The sketch's coordinates are read as the leg's own: X along the picked edge from its start (the left end seen from
//! inside the bend), Y outward from the end of the bend. The plane the sketch was drawn on plays no part.
//! `flangeOutline` → `{ loops (the outline first, then the holes; sketch coordinates), x0, x1 (the side on Y = 0: the
//! bend runs over it), height (the largest Y), curves }`; it refuses (Err, in words) an open outline, none, two
//! outlines, one that crosses itself, one below Y = 0 or with no side on it, two sides on it, a side past the edge's
//! ends, a hole that touches the outline or the bend line. `outlineRectangle` (the UI's starting sketch) is not ported.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::sketch;
use crate::spline::P2;
use serde_json::Value;

fn no(key: &str, args: &[(&str, F)]) -> String {
    t(&format!("sheet.prof.err.{key}"), args)
}

fn n4(v: f64) -> f64 {
    js::fixed_num(v, 4)
}

fn cross(a: P2, b: P2, c: P2) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn seg_dist(p: P2, a: P2, b: P2) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l2 = dx * dx + dy * dy;
    let k = if l2 > 0.0 { js::max(0.0, js::min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2)) } else { 0.0 };
    js::hypot2(p[0] - a[0] - dx * k, p[1] - a[1] - dy * k)
}

/// Do the segments `a–b` and `c–d` cross (each strictly splits the other) or come within `tol` of each other?
fn meet(a: P2, b: P2, c: P2, d: P2, tol: f64) -> bool {
    let s = |p: P2, q: P2, r: P2| {
        let l = js::hypot2(q[0] - p[0], q[1] - p[1]);
        let x = cross(p, q, r) / if l == 0.0 { 1.0 } else { l };
        if x > tol {
            1
        } else if x < -tol {
            -1
        } else {
            0
        }
    };
    if s(a, b, c) * s(a, b, d) < 0 && s(c, d, a) * s(c, d, b) < 0 {
        return true;
    }
    seg_dist(a, c, d) <= tol || seg_dist(b, c, d) <= tol || seg_dist(c, a, b) <= tol || seg_dist(d, a, b) <= tol
}

fn edges_of(lp: &[P2]) -> Vec<(P2, P2, usize)> {
    let n = lp.len();
    (0..n).map(|i| (lp[i], lp[(i + 1) % n], i)).collect()
}

/// `flangeOutline(sk, segments, edgeLen)`: the outline of a flange's leg from a sketch: its loops (outline first,
/// then holes), the side on `Y = 0` the bend runs over (`x0`, `x1`), the largest `Y` and the profile's curves.
pub fn flange_outline(sk: &Value, segments: f64, edge_len: f64) -> Result<Value, String> {
    let pr = sketch::profile(sk, segments).map_err(|e| no("open", &[("why", F::S(e.error))]))?;
    if pr.loops.is_empty() {
        return Err(no("none", &[]));
    }
    let mut tol_in = 1.0f64.max(edge_len);
    for lp in &pr.loops {
        for p in lp {
            tol_in = tol_in.max(js::hypot2(p[0], p[1]));
        }
    }
    let tol = 1e-6 * tol_in;
    let mut order: Vec<usize> = (0..pr.loops.len()).collect();
    order.sort_by(|&a, &b| {
        let aa = sketch::loop_area(&pr.loops[a]).abs();
        let bb = sketch::loop_area(&pr.loops[b]).abs();
        bb.partial_cmp(&aa).unwrap_or(core::cmp::Ordering::Equal)
    });
    let loops: Vec<&Vec<P2>> = order.iter().map(|&i| &pr.loops[i]).collect();
    let outer = loops[0];
    let holes = &loops[1..];
    // a loop that crosses itself (neighbouring sides share their corner, so they are left out)
    let oe = edges_of(outer);
    let m = outer.len();
    for i in 0..m {
        for j in (i + 2)..m {
            if i == 0 && j == m - 1 {
                continue;
            }
            if meet(oe[i].0, oe[i].1, oe[j].0, oe[j].1, tol) {
                return Err(no("crosses", &[]));
            }
        }
    }
    if sketch::loop_area(outer).abs() <= tol * tol {
        return Err(no("none", &[]));
    }
    for h in 0..holes.len() {
        let hole = holes[h];
        let touches =
            hole.iter().any(|p| p[1] <= tol) || edges_of(hole).iter().any(|(a, b, _)| oe.iter().any(|(c, d, _)| meet(*a, *b, *c, *d, tol)));
        if touches {
            return Err(no("hole", &[]));
        }
        if !sketch::inside_loops(&[outer.clone()], hole[0]) {
            return Err(no("two", &[]));
        }
        // a hole inside a hole, or two holes that overlap
        for g in 0..h {
            if sketch::inside_loops(&[holes[g].clone()], hole[0])
                || sketch::inside_loops(&[hole.clone()], holes[g][0])
                || edges_of(hole).iter().any(|(a, b, _)| edges_of(holes[g]).iter().any(|(c, d, _)| meet(*a, *b, *c, *d, tol)))
            {
                return Err(no("holes_meet", &[]));
            }
        }
    }
    if outer.iter().any(|p| p[1] < -tol) {
        return Err(no("below", &[]));
    }
    let on = |p: P2| p[1].abs() <= tol;
    let flat: Vec<&(P2, P2, usize)> = oe.iter().filter(|(a, b, _)| on(*a) && on(*b)).collect();
    if flat.is_empty() {
        return Err(no("no_side", &[]));
    }
    let x0 = flat.iter().flat_map(|(a, b, _)| [a[0], b[0]]).fold(f64::INFINITY, js::min);
    let x1 = flat.iter().flat_map(|(a, b, _)| [a[0], b[0]]).fold(f64::NEG_INFINITY, js::max);
    // one side: the pieces on Y = 0 cover x0 … x1 without a gap, and nothing else comes down to the line
    let covered: f64 = flat.iter().map(|(a, b, _)| (b[0] - a[0]).abs()).sum();
    if covered < x1 - x0 - 4.0 * tol || outer.iter().any(|p| on(*p) && (p[0] < x0 - tol || p[0] > x1 + tol)) {
        return Err(no("sides", &[]));
    }
    if !(x1 - x0 > 1e-4) {
        return Err(no("no_side", &[]));
    }
    if x0 < -tol || x1 > edge_len + tol {
        return Err(no("past_edge", &[("from", F::N(n4(x0))), ("to", F::N(n4(x1))), ("len", F::N(n4(edge_len)))]));
    }
    let height = outer.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, js::max);
    let curves: Vec<Value> = pr.curves.iter().map(|(id, _)| jv::obj(vec![("id", id.clone().into())])).collect();
    Ok(jv::obj(vec![
        ("loops", Value::Array(loops.iter().map(|lp| Value::Array(lp.iter().map(|q| jv::pt2(*q)).collect())).collect())),
        ("curves", Value::Array(curves)),
        ("x0", jv::num(js::max(0.0, x0))),
        ("x1", jv::num(js::min(edge_len, x1))),
        ("height", jv::num(height)),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rect_sk() -> Value {
        json!({"entities": [
            {"id":"p1","type":"point","x":0,"y":0},{"id":"p2","type":"point","x":40,"y":0},
            {"id":"p3","type":"point","x":40,"y":20},{"id":"p4","type":"point","x":0,"y":20},
            {"id":"l1","type":"line","p1":"p1","p2":"p2"},{"id":"l2","type":"line","p1":"p2","p2":"p3"},
            {"id":"l3","type":"line","p1":"p3","p2":"p4"},{"id":"l4","type":"line","p1":"p4","p2":"p1"},
            {"id":"c","type":"line","p1":"p1","p2":"p2","construction":true}
        ]})
    }

    #[test]
    fn flange_outline_reads_the_side_on_the_bend_line() {
        let o = flange_outline(&rect_sk(), 0.1, 50.0).expect("outline");
        assert_eq!(jv::n(&o, "x0"), 0.0);
        assert_eq!(jv::n(&o, "x1"), 40.0);
        assert_eq!(jv::n(&o, "height"), 20.0);
        assert_eq!(jv::arr(o.get("loops")).len(), 1);
    }

    #[test]
    fn flange_outline_refuses_an_open_outline() {
        let sk = json!({"entities": [
            {"id":"p1","type":"point","x":0,"y":0},{"id":"p2","type":"point","x":40,"y":0},{"id":"p3","type":"point","x":0,"y":20},
            {"id":"l1","type":"line","p1":"p1","p2":"p2"},{"id":"l2","type":"line","p1":"p2","p2":"p3"}
        ]});
        assert!(flange_outline(&sk, 0.1, 50.0).is_err());
        let none = json!({"entities": []});
        assert!(flange_outline(&none, 0.1, 50.0).is_err());
    }
}
