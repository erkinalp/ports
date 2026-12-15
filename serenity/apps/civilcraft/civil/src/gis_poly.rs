//! gis-poly.js — 2D polygon sets for the GIS analysis tools (0.9 SU.1080). No DOM, no imports. Own code: an edge-split
//! and edge-classification boolean (the textbook method), the buffers, the line clip and the small area / point helpers.
//!
//! A "multi" is an array of polygons; a polygon is [outer ring, hole ring, …]; a ring is a closed list of [x, y]
//! (first = last). Inputs may wind either way (rings are re-wound); the members of one multi must not overlap each other
//! (a valid multipolygon). Outputs: outer rings counter-clockwise, holes clockwise. Z is not kept (plan-view).

use crate::gis_state::Pos;
use crate::js::{G, JsMath, hypot, round, usize_of};
use crate::tin::Bounds;

pub type Ring = Vec<Pos>;
pub type Polygon = Vec<Ring>;
pub type Multi = Vec<Polygon>;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Pt {
    x: f64,
    y: f64,
}
fn pt(p: &Pos) -> Pt {
    Pt { x: p.g(0), y: p.g(1) }
}
fn pos(p: Pt) -> Pos {
    vec![p.x, p.y]
}
fn cross(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    ax * by - ay * bx
}

/// `ringArea(r)` (counter-clockwise +).
pub fn ring_area(r: &[Pos]) -> f64 {
    let n = r.len().saturating_sub(1);
    let mut s = 0.0;
    for i in 0..n {
        let (Some(p), Some(q)) = (r.get(i), r.get(i + 1)) else { continue };
        let (p, q) = (pt(p), pt(q));
        s += p.x * q.y - q.x * p.y;
    }
    s / 2.0
}
/// `area(multi)`: outers counted positive, holes negative.
pub fn area(m: &Multi) -> f64 {
    let mut s = 0.0;
    for poly in m {
        for (i, r) in poly.iter().enumerate() {
            let a = ring_area(r).abs();
            s += if i > 0 { -a } else { a };
        }
    }
    s
}
/// `ringLen(r)`.
pub fn ring_len(r: &[Pos]) -> f64 {
    let mut s = 0.0;
    for i in 0..r.len().saturating_sub(1) {
        let (Some(a), Some(b)) = (r.get(i), r.get(i + 1)) else { continue };
        let (a, b) = (pt(a), pt(b));
        s += hypot(b.x - a.x, b.y - a.y);
    }
    s
}
/// `perimeter(multi)`.
pub fn perimeter(m: &Multi) -> f64 {
    let mut s = 0.0;
    for poly in m {
        for r in poly {
            s += ring_len(r);
        }
    }
    s
}
/// `bbox(multi)`.
pub fn bbox(m: &Multi) -> Bounds {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for poly in m {
        for r in poly {
            for p in r {
                let p = pt(p);
                x0 = x0.min(p.x);
                y0 = y0.min(p.y);
                x1 = x1.max(p.x);
                y1 = y1.max(p.y);
            }
        }
    }
    Bounds { min_x: x0, min_y: y0, max_x: x1, max_y: y1 }
}

fn ring_contains(r: &[Pos], x: f64, y: f64) -> bool {
    let len = r.len();
    if len < 2 {
        return false;
    }
    let mut c = false;
    let mut i = 0usize;
    let mut j = len - 2;
    while i < len - 1 {
        let (Some(a), Some(b)) = (r.get(i), r.get(j)) else { break };
        let (a, b) = (pt(a), pt(b));
        if (a.y > y) != (b.y > y) && x < ((b.x - a.x) * (y - a.y)) / (b.y - a.y) + a.x {
            c = !c;
        }
        j = i;
        i += 1;
    }
    c
}
/// `pointIn(multi, x, y)`: ray-cast over every ring (even-odd: holes work).
pub fn point_in(m: &Multi, x: f64, y: f64) -> bool {
    let mut c = false;
    for poly in m {
        for r in poly {
            if ring_contains(r, x, y) {
                c = !c;
            }
        }
    }
    c
}
/// `ptSegDist(p, a, b)`.
pub fn pt_seg_dist(p: &Pos, a: &Pos, b: &Pos) -> f64 {
    let (p, a, b) = (pt(p), pt(a), pt(b));
    pt_seg_dist_pt(p, a, b)
}
fn pt_seg_dist_pt(p: Pt, a: Pt, b: Pt) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let l2 = dx * dx + dy * dy;
    let mut t = if l2 != 0.0 { ((p.x - a.x) * dx + (p.y - a.y) * dy) / l2 } else { 0.0 };
    t = t.clamp(0.0, 1.0);
    hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy))
}
/// `onBoundary(multi, x, y, tol)`.
pub fn on_boundary(m: &Multi, x: f64, y: f64, tol: f64) -> bool {
    let p = Pt { x, y };
    for poly in m {
        for r in poly {
            for i in 0..r.len().saturating_sub(1) {
                let (Some(a), Some(b)) = (r.get(i), r.get(i + 1)) else { continue };
                if pt_seg_dist_pt(p, pt(a), pt(b)) <= tol {
                    return true;
                }
            }
        }
    }
    false
}
/// `segsCross(p, p2, q, q2)`.
pub fn segs_cross(p: &Pos, p2: &Pos, q: &Pos, q2: &Pos) -> bool {
    let (p, p2, q, q2) = (pt(p), pt(p2), pt(q), pt(q2));
    let d1 = cross(p2.x - p.x, p2.y - p.y, q.x - p.x, q.y - p.y);
    let d2 = cross(p2.x - p.x, p2.y - p.y, q2.x - p.x, q2.y - p.y);
    let d3 = cross(q2.x - q.x, q2.y - q.y, p.x - q.x, p.y - q.y);
    let d4 = cross(q2.x - q.x, q2.y - q.y, p2.x - q.x, p2.y - q.y);
    ((d1 > 0.0) != (d2 > 0.0)) && ((d3 > 0.0) != (d4 > 0.0)) && d1 != 0.0 && d2 != 0.0 && d3 != 0.0 && d4 != 0.0
}
/// `segDist(p, p2, q, q2)`.
pub fn seg_dist(p: &Pos, p2: &Pos, q: &Pos, q2: &Pos) -> f64 {
    if segs_cross(p, p2, q, q2) {
        return 0.0;
    }
    let (p1, p2, q1, q2) = (pt(p), pt(p2), pt(q), pt(q2));
    pt_seg_dist_pt(p1, q1, q2).min(pt_seg_dist_pt(p2, q1, q2)).min(pt_seg_dist_pt(q1, p1, p2)).min(pt_seg_dist_pt(q2, p1, p2))
}

// ---------------------------------------------------------------------------------------------------------------- shapes

/// `circle(cx, cy, r, quarter)`.
pub fn circle(cx: f64, cy: f64, r: f64, quarter: usize) -> Ring {
    let n = 4 * quarter.max(1);
    let mut out: Ring = Vec::with_capacity(n + 1);
    for i in 0..n {
        let a = 2.0 * std::f64::consts::PI * i as f64 / n as f64;
        out.push(vec![cx + r * a.jcos(), cy + r * a.jsin()]);
    }
    if let Some(first) = out.first().cloned() {
        out.push(first);
    }
    out
}
/// `capsule(p, q, r, quarter)`.
pub fn capsule(p: &Pos, q: &Pos, r: f64, quarter: usize) -> Ring {
    let (p, q) = (pt(p), pt(q));
    let th = (q.y - p.y).jatan2(q.x - p.x);
    let k = 2 * quarter.max(1);
    let mut out: Ring = Vec::with_capacity(2 * k + 3);
    for i in 0..=k {
        let a = th - std::f64::consts::FRAC_PI_2 + (std::f64::consts::PI * i as f64) / k as f64;
        out.push(vec![q.x + r * a.jcos(), q.y + r * a.jsin()]);
    }
    for i in 0..=k {
        let a = th + std::f64::consts::FRAC_PI_2 + (std::f64::consts::PI * i as f64) / k as f64;
        out.push(vec![p.x + r * a.jcos(), p.y + r * a.jsin()]);
    }
    if let Some(first) = out.first().cloned() {
        out.push(first);
    }
    out
}

// ------------------------------------------------------------------------------------------------------------- booleans

#[derive(Clone, Copy, Debug)]
struct Vert {
    x: f64,
    y: f64,
    id: u32,
}
impl PartialEq for Vert {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id
    }
}
#[derive(Clone, Copy, Debug)]
struct Ts {
    t: f64,
    v: Vert,
}
#[derive(Clone, Debug)]
struct Edge {
    a: Pt,
    b: Pt,
    side: usize,
    ts: Vec<Ts>,
    len: f64,
}
#[derive(Clone, Copy, Debug)]
struct Sub {
    u: Vert,
    v: Vert,
    side: usize,
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn i64_of_round(x: f64) -> i64 {
    if !x.is_finite() || x.abs() >= 9.0e15 { 0 } else { round(x) as i64 }
}

struct Cells {
    map: std::collections::HashMap<(i64, i64), Vert>,
}
impl Cells {
    fn new() -> Self {
        Cells { map: std::collections::HashMap::new() }
    }
    fn vert(&mut self, x: f64, y: f64, eps: f64) -> Vert {
        let cx = i64_of_round(x / eps);
        let cy = i64_of_round(y / eps);
        for i in -1..=1 {
            for j in -1..=1 {
                if let Some(v) = self.map.get(&(cx + i, cy + j))
                    && (v.x - x).abs() <= eps
                    && (v.y - y).abs() <= eps
                {
                    return *v;
                }
            }
        }
        let id = u32::try_from(self.map.len().saturating_add(1)).unwrap_or(u32::MAX);
        let v = Vert { x, y, id };
        self.map.insert((cx, cy), v);
        v
    }
}

fn raw_edges(m: &Multi, ox: f64, oy: f64, side: usize) -> Vec<Edge> {
    let mut edges: Vec<Edge> = Vec::new();
    for poly in m {
        for (ri, ring) in poly.iter().enumerate() {
            let mut pts: Vec<Pt> = Vec::new();
            for i in 0..ring.len().saturating_sub(1) {
                let Some(q) = ring.get(i) else { continue };
                let q = pt(q);
                let p = Pt { x: q.x - ox, y: q.y - oy };
                if pts.last().is_none_or(|l| l.x != p.x || l.y != p.y) {
                    pts.push(p);
                }
            }
            if pts.len() > 1 {
                let (Some(f), Some(l)) = (pts.first().copied(), pts.last().copied()) else { continue };
                if f.x == l.x && f.y == l.y {
                    pts.pop();
                }
            }
            if pts.len() < 3 {
                continue;
            }
            let n = pts.len();
            let mut a = 0.0;
            for i in 0..n {
                let p = pts.get(i).copied().unwrap_or_default();
                let q = pts.get((i + 1) % n).copied().unwrap_or_default();
                a += p.x * q.y - q.x * p.y;
            }
            if a == 0.0 {
                continue;
            }
            let want_ccw = ri == 0;
            if (a > 0.0) != want_ccw {
                pts.reverse();
            }
            let n = pts.len();
            for i in 0..n {
                let p = pts.get(i).copied().unwrap_or_default();
                let q = pts.get((i + 1) % n).copied().unwrap_or_default();
                edges.push(Edge { a: p, b: q, side, ts: Vec::new(), len: 0.0 });
            }
        }
    }
    edges
}

/// The horizontal-strip point locator over a set of edges.
struct Locator {
    n: usize,
    h: f64,
    min_y: f64,
    strips: Vec<Vec<usize>>,
    edges: Vec<(Pt, Pt)>,
}
impl Locator {
    fn new(edges: Vec<(Pt, Pt)>) -> Option<Locator> {
        if edges.is_empty() {
            return None;
        }
        let min_y = edges.iter().map(|e| e.0.y.min(e.1.y)).fold(f64::INFINITY, f64::min);
        let max_y = edges.iter().map(|e| e.0.y.max(e.1.y)).fold(f64::NEG_INFINITY, f64::max);
        let n = usize_of((edges.len() as f64).sqrt().ceil()).unwrap_or(1).max(1);
        let hv = (max_y - min_y) / n as f64;
        let h = if hv != 0.0 && !hv.is_nan() { hv } else { 1.0 };
        let mut strips: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (idx, e) in edges.iter().enumerate() {
            let lo = usize_of(((e.0.y.min(e.1.y) - min_y) / h).floor().clamp(0.0, (n - 1) as f64)).unwrap_or(0).min(n - 1);
            let hi = usize_of(((e.0.y.max(e.1.y) - min_y) / h).floor().clamp(0.0, (n - 1) as f64)).unwrap_or(0).min(n - 1);
            for s in lo..=hi {
                if let Some(list) = strips.get_mut(s) {
                    list.push(idx);
                }
            }
        }
        Some(Locator { n, h, min_y, strips, edges })
    }
    fn inside(&self, x: f64, y: f64) -> bool {
        let sf = ((y - self.min_y) / self.h).floor().clamp(0.0, (self.n - 1) as f64);
        let s = usize_of(sf).unwrap_or(0).min(self.n.saturating_sub(1));
        let mut c = false;
        if let Some(list) = self.strips.get(s) {
            for &idx in list {
                if let Some(e) = self.edges.get(idx)
                    && (e.0.y > y) != (e.1.y > y)
                    && x < ((e.1.x - e.0.x) * (y - e.0.y)) / (e.1.y - e.0.y) + e.0.x
                {
                    c = !c;
                }
            }
        }
        c
    }
}

fn meet(a: &Edge, b: &Edge, eps: f64, cells: &mut Cells) -> (Vec<Ts>, Vec<Ts>) {
    let mut push_a: Vec<Ts> = Vec::new();
    let mut push_b: Vec<Ts> = Vec::new();
    if a.a.x.max(a.b.x) + eps < b.a.x.min(b.b.x) || b.a.x.max(b.b.x) + eps < a.a.x.min(a.b.x) {
        return (push_a, push_b);
    }
    if a.a.y.max(a.b.y) + eps < b.a.y.min(b.b.y) || b.a.y.max(b.b.y) + eps < a.a.y.min(a.b.y) {
        return (push_a, push_b);
    }
    let rx = a.b.x - a.a.x;
    let ry = a.b.y - a.a.y;
    let sx = b.b.x - b.a.x;
    let sy = b.b.y - b.a.y;
    let den = cross(rx, ry, sx, sy);
    let qpx = b.a.x - a.a.x;
    let qpy = b.a.y - a.a.y;
    if den.abs() <= 1e-12 * a.len * b.len {
        if cross(qpx, qpy, rx, ry).abs() / a.len > eps {
            return (push_a, push_b);
        }
        for (e, f, push) in [(a, b, &mut push_a), (b, a, &mut push_b)] {
            for pt in [f.a, f.b] {
                let t = ((pt.x - e.a.x) * (e.b.x - e.a.x) + (pt.y - e.a.y) * (e.b.y - e.a.y)) / (e.len * e.len);
                if t > 0.0 && t < 1.0 && pt_seg_dist_pt(pt, e.a, e.b) <= eps {
                    let v = cells.vert(pt.x, pt.y, eps);
                    push.push(Ts { t, v });
                }
            }
        }
        return (push_a, push_b);
    }
    let t = cross(qpx, qpy, sx, sy) / den;
    let u = cross(qpx, qpy, rx, ry) / den;
    let ta = eps / a.len;
    let tb = eps / b.len;
    if t < -ta || t > 1.0 + ta || u < -tb || u > 1.0 + tb {
        return (push_a, push_b);
    }
    let x = a.a.x + t * rx;
    let y = a.a.y + t * ry;
    let v = cells.vert(x, y, eps);
    if t > 0.0 && t < 1.0 {
        push_a.push(Ts { t, v });
    }
    if u > 0.0 && u < 1.0 {
        push_b.push(Ts { t: u, v });
    }
    (push_a, push_b)
}

#[derive(Clone)]
struct Kept {
    u: Vert,
    v: Vert,
}

fn stitch(kept: &[Kept], ox: f64, oy: f64, eps: f64) -> Multi {
    let mut out: std::collections::HashMap<u32, Vec<usize>> = std::collections::HashMap::new();
    for (i, e) in kept.iter().enumerate() {
        out.entry(e.u.id).or_default().push(i);
    }
    let mut used = vec![false; kept.len()];
    let mut rings: Vec<Ring> = Vec::new();
    for e0 in 0..kept.len() {
        if used.get(e0).copied().unwrap_or(true) {
            continue;
        }
        let first = kept.get(e0).map(|e| e.u).unwrap_or(Vert { x: 0.0, y: 0.0, id: 0 });
        let mut pts: Vec<Vert> = vec![first];
        let mut e = e0;
        let mut guard = kept.len() + 2;
        while guard > 0 {
            guard -= 1;
            if let Some(u) = used.get_mut(e) {
                *u = true;
            }
            let ev = kept.get(e).map(|x| x.v).unwrap_or(first);
            pts.push(ev);
            if ev == first {
                break;
            }
            let cand: Vec<usize> =
                out.get(&ev.id).map(|v| v.iter().copied().filter(|&x| !used.get(x).copied().unwrap_or(true)).collect()).unwrap_or_default();
            if cand.is_empty() {
                break;
            }
            if cand.len() == 1 {
                e = cand.first().copied().unwrap_or(e);
            } else {
                let (eu, evv) = kept.get(e).map(|x| (x.u, x.v)).unwrap_or((first, first));
                let ix = evv.x - eu.x;
                let iy = evv.y - eu.y;
                let mut best: Option<usize> = None;
                let mut ba = f64::NEG_INFINITY;
                for &c in &cand {
                    let (cu, cv) = kept.get(c).map(|x| (x.u, x.v)).unwrap_or((first, first));
                    let dx = cv.x - cu.x;
                    let dy = cv.y - cu.y;
                    let a = cross(ix, iy, dx, dy).jatan2(ix * dx + iy * dy);
                    if a > ba {
                        ba = a;
                        best = Some(c);
                    }
                }
                e = best.unwrap_or(e);
            }
        }
        if pts.len() >= 4 && pts.last() == pts.first() {
            let r: Ring = pts.iter().map(|v| vec![v.x + ox, v.y + oy]).collect();
            rings.push(r);
        }
    }
    let mut outers: Vec<(Ring, f64)> = Vec::new();
    let mut holes: Vec<(Ring, f64)> = Vec::new();
    for r in rings {
        let a = ring_area(&r);
        if a.abs() <= eps * eps * 4.0 {
            continue;
        }
        if a > 0.0 {
            outers.push((r, a));
        } else {
            holes.push((r, a));
        }
    }
    struct PolyOut {
        ring: Ring,
        a: f64,
        holes: Vec<Ring>,
    }
    let mut polys: Vec<PolyOut> = outers.into_iter().map(|(ring, a)| PolyOut { ring, a, holes: Vec::new() }).collect();
    for (h_r, h_a) in holes {
        let (Some(p), Some(q)) = (h_r.first(), h_r.get(1)) else { continue };
        let (p, q) = (pt(p), pt(q));
        let (mx, my) = ((p.x + q.x) / 2.0, (p.y + q.y) / 2.0);
        let mut best: Option<usize> = None;
        for (idx, po) in polys.iter().enumerate() {
            if ring_contains(&po.ring, mx, my) && (best.is_none_or(|b| po.a < polys.get(b).map(|x| x.a).unwrap_or(f64::INFINITY))) {
                best = Some(idx);
            }
        }
        if let Some(b) = best {
            if let Some(po) = polys.get_mut(b) {
                po.holes.push(h_r);
            }
        } else {
            let rev = h_r.into_iter().rev().collect();
            polys.push(PolyOut { ring: rev, a: -h_a, holes: Vec::new() });
        }
    }
    polys
        .into_iter()
        .map(|p| {
            let mut poly: Polygon = Vec::with_capacity(1 + p.holes.len());
            poly.push(p.ring);
            poly.extend(p.holes);
            poly
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Op {
    Union,
    Intersect,
    Difference,
}

fn boolean(a: &Multi, b: &Multi, op: Op) -> Multi {
    if a.is_empty() && b.is_empty() {
        return Vec::new();
    }
    let mut bb: Vec<Bounds> = Vec::new();
    for m in [a, b] {
        let x = bbox(m);
        if x.min_x.is_finite() {
            bb.push(x);
        }
    }
    let min_x = bb.iter().map(|x| x.min_x).fold(f64::INFINITY, f64::min);
    let max_x = bb.iter().map(|x| x.max_x).fold(f64::NEG_INFINITY, f64::max);
    let min_y = bb.iter().map(|x| x.min_y).fold(f64::INFINITY, f64::min);
    let max_y = bb.iter().map(|x| x.max_y).fold(f64::NEG_INFINITY, f64::max);
    let ox = (min_x + max_x) / 2.0;
    let oy = (min_y + max_y) / 2.0;
    let size = (max_x - min_x).max(max_y - min_y).max(1e-9);
    let eps = size * 1e-9;
    let ea = raw_edges(a, ox, oy, 0);
    let eb = raw_edges(b, ox, oy, 1);
    if op == Op::Intersect && (ea.is_empty() || eb.is_empty()) {
        return Vec::new();
    }
    if op == Op::Difference && ea.is_empty() {
        return Vec::new();
    }
    let na = ea.len();
    let mut cells = Cells::new();
    let mut all: Vec<Edge> = Vec::with_capacity(ea.len() + eb.len());
    all.extend(ea);
    all.extend(eb);
    for i in 0..all.len() {
        let (a0, b0) = {
            let e = match all.get(i) {
                Some(e) => e,
                None => continue,
            };
            (e.a, e.b)
        };
        let v0 = cells.vert(a0.x, a0.y, eps);
        let v1 = cells.vert(b0.x, b0.y, eps);
        if let Some(e) = all.get_mut(i) {
            e.ts.push(Ts { t: 0.0, v: v0 });
            e.ts.push(Ts { t: 1.0, v: v1 });
            e.len = hypot(e.b.x - e.a.x, e.b.y - e.a.y);
        }
    }
    if na > 0 && all.len() > na {
        let eb_len = (all.len() - na) as f64;
        let mut tot = 0.0;
        for i in na..all.len() {
            if let Some(e) = all.get(i) {
                tot += e.len;
            }
        }
        let cs = ((tot / eb_len) * 2.0).max(size / 2048.0).max(eps * 4.0);
        let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
        for bi in na..all.len() {
            let Some(e) = all.get(bi) else { continue };
            let x0 = i64_of_round(e.a.x.min(e.b.x) / cs);
            let x1 = i64_of_round(e.a.x.max(e.b.x) / cs);
            let y0 = i64_of_round(e.a.y.min(e.b.y) / cs);
            let y1 = i64_of_round(e.a.y.max(e.b.y) / cs);
            for i in x0..=x1 {
                for j in y0..=y1 {
                    grid.entry((i, j)).or_default().push(bi);
                }
            }
        }
        for ai in 0..na {
            let Some(aedge) = all.get(ai) else { continue };
            let x0 = i64_of_round(aedge.a.x.min(aedge.b.x) / cs);
            let x1 = i64_of_round(aedge.a.x.max(aedge.b.x) / cs);
            let y0 = i64_of_round(aedge.a.y.min(aedge.b.y) / cs);
            let y1 = i64_of_round(aedge.a.y.max(aedge.b.y) / cs);
            let mut seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
            for i in x0..=x1 {
                for j in y0..=y1 {
                    let Some(list) = grid.get(&(i, j)) else { continue };
                    for &bi in list {
                        if !seen.insert(bi) {
                            continue;
                        }
                        let (Some(aa), Some(bb)) = (all.get(ai).cloned(), all.get(bi).cloned()) else { continue };
                        let (pa, pb) = meet(&aa, &bb, eps, &mut cells);
                        if let Some(e) = all.get_mut(ai) {
                            e.ts.extend(pa);
                        }
                        if let Some(e) = all.get_mut(bi) {
                            e.ts.extend(pb);
                        }
                    }
                }
            }
        }
    }
    let mut subs: Vec<Sub> = Vec::new();
    for e in &mut all {
        e.ts.sort_by(|p, q| p.t.partial_cmp(&q.t).unwrap_or(std::cmp::Ordering::Equal));
        let mut prev: Option<Ts> = None;
        for s in &e.ts {
            if let Some(p) = prev
                && p.v != s.v
            {
                subs.push(Sub { u: p.v, v: s.v, side: e.side });
            }
            if prev.is_none_or(|p| p.v != s.v) {
                prev = Some(*s);
            }
        }
    }
    let und = |u: Vert, v: Vert| -> (u32, u32) { if u.id < v.id { (u.id, v.id) } else { (v.id, u.id) } };
    let mut dir_of: [std::collections::HashMap<(u32, u32), i32>; 2] = [std::collections::HashMap::new(), std::collections::HashMap::new()];
    for s in &subs {
        if let Some(d) = dir_of.get_mut(s.side) {
            d.insert(und(s.u, s.v), if s.u.id < s.v.id { 1 } else { -1 });
        }
    }
    let mut loc_edges: [Vec<(Pt, Pt)>; 2] = [Vec::new(), Vec::new()];
    for e in &all {
        if let Some(l) = loc_edges.get_mut(e.side) {
            l.push((e.a, e.b));
        }
    }
    let locate: [Option<Locator>; 2] = [Locator::new(loc_edges[0].clone()), Locator::new(loc_edges[1].clone())];
    let mut kept: Vec<Kept> = Vec::new();
    for s in &subs {
        let other = 1 - s.side;
        let k = und(s.u, s.v);
        let mine = if s.u.id < s.v.id { 1 } else { -1 };
        let od = dir_of.get(other).and_then(|d| d.get(&k)).copied();
        let keep;
        if let Some(od) = od {
            let same = od == mine;
            if s.side == 1 {
                keep = false;
            } else {
                keep = match op {
                    Op::Union | Op::Intersect => same,
                    Op::Difference => !same,
                };
            }
            if keep {
                kept.push(Kept { u: s.u, v: s.v });
            }
            continue;
        }
        let inside = locate.get(other).and_then(|l| l.as_ref()).is_some_and(|l| l.inside((s.u.x + s.v.x) / 2.0, (s.u.y + s.v.y) / 2.0));
        if s.side == 0 {
            keep = match op {
                Op::Union => !inside,
                Op::Intersect => inside,
                Op::Difference => !inside,
            };
        } else {
            keep = match op {
                Op::Union => !inside,
                Op::Intersect => inside,
                Op::Difference => inside,
            };
        }
        if !keep {
            continue;
        }
        if s.side == 1 && op == Op::Difference {
            kept.push(Kept { u: s.v, v: s.u });
        } else {
            kept.push(Kept { u: s.u, v: s.v });
        }
    }
    stitch(&kept, ox, oy, eps)
}

fn copy_poly(poly: &Polygon) -> Polygon {
    poly.iter().map(|r| r.iter().map(|p| vec![p.g(0), p.g(1)]).collect()).collect()
}
fn copy_multi(m: &Multi) -> Multi {
    m.iter().map(copy_poly).collect()
}

/// `union(a, b)`.
pub fn union(a: &Multi, b: &Multi) -> Multi {
    if a.is_empty() {
        return copy_multi(b);
    }
    if b.is_empty() {
        return copy_multi(a);
    }
    boolean(a, b, Op::Union)
}
/// `intersect(a, b)`.
pub fn intersect(a: &Multi, b: &Multi) -> Multi {
    boolean(a, b, Op::Intersect)
}
/// `difference(a, b)`.
pub fn difference(a: &Multi, b: &Multi) -> Multi {
    if b.is_empty() {
        return copy_multi(a);
    }
    boolean(a, b, Op::Difference)
}
/// `unionAll(list)`: balanced pairwise union.
pub fn union_all(list: &[Multi]) -> Multi {
    let mut l: Vec<Multi> = list.iter().filter(|m| !m.is_empty()).cloned().collect();
    if l.is_empty() {
        return Vec::new();
    }
    while l.len() > 1 {
        let mut nx: Vec<Multi> = Vec::new();
        let mut i = 0usize;
        while i < l.len() {
            match (l.get(i), l.get(i + 1)) {
                (Some(a), Some(b)) => nx.push(union(a, b)),
                (Some(a), None) => nx.push(a.clone()),
                _ => {}
            }
            i += 2;
        }
        l = nx;
    }
    l.into_iter().next().unwrap_or_default()
}

// ------------------------------------------------------------------------------------------------------------------ lines

/// The result of [`clip_line`]: the pieces inside and outside the polygon set.
#[derive(Clone, Debug, Default)]
pub struct Clipped {
    pub inside: Vec<Vec<Pos>>,
    pub outside: Vec<Vec<Pos>>,
}

/// `clipLine(parts, multi)`: cut line parts at a polygon set's edges; each piece goes to inside or outside by its midpoint.
pub fn clip_line(parts: &[Vec<Pos>], multi: &Multi) -> Clipped {
    let mut inside: Vec<Vec<Pos>> = Vec::new();
    let mut outside: Vec<Vec<Pos>> = Vec::new();
    let mut edges: Vec<(Pt, Pt)> = Vec::new();
    for poly in multi {
        for r in poly {
            for i in 0..r.len().saturating_sub(1) {
                let (Some(a), Some(b)) = (r.get(i), r.get(i + 1)) else { continue };
                edges.push((pt(a), pt(b)));
            }
        }
    }
    for part in parts {
        for i in 0..part.len().saturating_sub(1) {
            let (Some(pp), Some(qq)) = (part.get(i), part.get(i + 1)) else { continue };
            let (p, q) = (pt(pp), pt(qq));
            let dx = q.x - p.x;
            let dy = q.y - p.y;
            let l = hypot(dx, dy);
            if l == 0.0 {
                continue;
            }
            let mut ts: Vec<f64> = vec![0.0, 1.0];
            for &(a, b) in &edges {
                let sx = b.x - a.x;
                let sy = b.y - a.y;
                let den = cross(dx, dy, sx, sy);
                if den.abs() < 1e-14 * l * hypot(sx, sy) {
                    continue;
                }
                let qpx = a.x - p.x;
                let qpy = a.y - p.y;
                let t = cross(qpx, qpy, sx, sy) / den;
                let u = cross(qpx, qpy, dx, dy) / den;
                if t > 0.0 && t < 1.0 && (0.0..=1.0).contains(&u) {
                    ts.push(t);
                }
            }
            ts.sort_by(|m, n| m.partial_cmp(n).unwrap_or(std::cmp::Ordering::Equal));
            for k in 0..ts.len().saturating_sub(1) {
                let (t0, t1) = (ts.get(k).copied().unwrap_or(0.0), ts.get(k + 1).copied().unwrap_or(0.0));
                if t1 - t0 < 1e-12 {
                    continue;
                }
                let a = Pt { x: p.x + dx * t0, y: p.y + dy * t0 };
                let b = Pt { x: p.x + dx * t1, y: p.y + dy * t1 };
                let mid = (t0 + t1) / 2.0;
                let ins = point_in(multi, p.x + dx * mid, p.y + dy * mid);
                let dst: &mut Vec<Vec<Pos>> = if ins { &mut inside } else { &mut outside };
                let joins = dst.last().and_then(|l| l.last()).is_some_and(|q| q.g(0) == a.x && q.g(1) == a.y);
                if joins {
                    if let Some(last) = dst.last_mut() {
                        last.push(pos(b));
                    }
                } else {
                    dst.push(vec![pos(a), pos(b)]);
                }
            }
        }
    }
    Clipped { inside, outside }
}

// ------------------------------------------------------------------------------------------------------------------ buffers

/// `bufferLine(parts, d, quarter)`: parts of a line buffered by d > 0 (round ends and joins).
pub fn buffer_line(parts: &[Vec<Pos>], d: f64, quarter: usize) -> Multi {
    let mut caps: Vec<Multi> = Vec::new();
    for part in parts {
        for i in 0..part.len().saturating_sub(1) {
            let (Some(pp), Some(qq)) = (part.get(i), part.get(i + 1)) else { continue };
            let (p, q) = (pt(pp), pt(qq));
            if p.x != q.x || p.y != q.y {
                caps.push(vec![vec![capsule(pp, qq, d, quarter)]]);
            }
        }
    }
    if caps.is_empty()
        && let Some(part) = parts.first()
        && let Some(p) = part.first()
    {
        let p = pt(p);
        caps.push(vec![vec![circle(p.x, p.y, d, quarter)]]);
    }
    union_all(&caps)
}
/// `bufferPoint(c, d, quarter)`.
pub fn buffer_point(c: &Pos, d: f64, quarter: usize) -> Multi {
    let p = pt(c);
    vec![vec![circle(p.x, p.y, d, quarter)]]
}
/// `bufferMulti(multi, d, quarter)`: a polygon set grown (d > 0) or shrunk (d < 0) by |d|.
pub fn buffer_multi(multi: &Multi, d: f64, quarter: usize) -> Multi {
    if d == 0.0 {
        return copy_multi(multi);
    }
    let mut caps: Vec<Multi> = Vec::new();
    for poly in multi {
        for r in poly {
            for i in 0..r.len().saturating_sub(1) {
                let (Some(a), Some(b)) = (r.get(i), r.get(i + 1)) else { continue };
                caps.push(vec![vec![capsule(a, b, d.abs(), quarter)]]);
            }
        }
    }
    let band = union_all(&caps);
    if d > 0.0 { union(multi, &band) } else { difference(multi, &band) }
}
