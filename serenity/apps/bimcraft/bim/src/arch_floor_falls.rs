//! floor-falls.js — a floor finish that falls to floor drains and channel drains (0.14 MW.152; the JavaScript 0.14.0
//! `app/floor-falls.js`). Pure: no DOM, no model, plan millimetres.
//!
//! The finish's thickness at a point is least + fall × (the straight distance in plan to the NEAREST drain). It is not
//! the way round an opening or a re-entrant corner, and this is a drawing aid, not a drainage calculation.
//!
//!   clean_falls(f, outline, openings) → falls | None
//!   on_floor(p, outline, openings) · drain_on_floor(drain, outline, openings)
//!   nearest(drains, p) → { i, d, foot } · height_at(falls, p) → mm
//!   falls_mesh(outline, openings, falls) → { top: {points, tris}, closed: {points, tris},
//!                                           stats: {atDrain, thickest, highestAt, volume, area}, ridges, arrows }
//!   parse_fall(text) → rise over run | None · ratio_text(fall) → "1:80" · percent_text(fall) → "1.25 %"
//!
//! The plan mesh is our own: the outline and openings (their corners) are ear-clipped with a bridge to each opening,
//! every other point (along the edges and the channels, the drains, a grid inside) splits the triangle or edge it
//! lands on, and inner edges are flipped until Delaunay. Ridges are found on that mesh: where the nearest drain
//! differs along an edge, the point where the two distances are equal is found by halving, and the points of each
//! triangle are joined.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_arguments
)]

use std::collections::{HashMap, HashSet};

use crate::js::{max, min, num_str, round};

pub const FALLS_PSET: &str = "CadCraft_FloorFalls";
pub const FALLS_DEFAULTS: ([f64; 4], [&str; 4]) = ([1.0 / 80.0, 20.0, 100.0, 150.0], ["fall", "least", "limit", "grid"]);
pub const FALLS_IMPERIAL: [f64; 4] = [1.0 / 48.0, 0.75 * 25.4, 4.0 * 25.4, 6.0 * 25.4];
pub const FALL_RANGE: [f64; 2] = [1.0 / 200.0, 1.0 / 10.0];
pub const LEAST_RANGE: [f64; 2] = [5.0, 200.0];
pub const MAX_DRAINS: usize = 12;
const ON: f64 = 1.0;
const SAME: f64 = 1.0;
const MAX_INNER: f64 = 5000.0;

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn cross(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn seg_point(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l2 = dx * dx + dy * dy;
    let t = if l2 != 0.0 {
        max(0.0, min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2))
    } else {
        0.0
    };
    [a[0] + dx * t, a[1] + dy * t]
}

fn edges_of(ring: &[[f64; 2]]) -> Vec<([f64; 2], [f64; 2])> {
    let n = ring.len();
    (0..n)
        .filter_map(|i| {
            let a = ring.get(i)?;
            let b = ring.get((i + 1) % n)?;
            Some((*a, *b))
        })
        .collect()
}

fn to_ring(p: [f64; 2], ring: &[[f64; 2]]) -> f64 {
    let mut m = f64::INFINITY;
    for (a, b) in edges_of(ring) {
        m = min(m, dist(p, seg_point(p, a, b)));
    }
    m
}

fn in_ring(p: [f64; 2], ring: &[[f64; 2]]) -> bool {
    let mut c = false;
    let n = ring.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (Some(a), Some(b)) = (ring.get(i), ring.get(j)) else {
            j = i;
            continue;
        };
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

/// On the floor: inside the outline or on its edge, and not inside an opening (its edge counts as floor).
pub fn on_floor(p: [f64; 2], outline: &[[f64; 2]], openings: &[Vec<[f64; 2]>]) -> bool {
    if !in_ring(p, outline) && to_ring(p, outline) > ON {
        return false;
    }
    !openings.iter().any(|h| in_ring(p, h) && to_ring(p, h) > ON)
}

/// A drain: a point or a channel (a segment).
#[derive(Debug, Clone, PartialEq)]
pub struct Drain {
    /// true for a point drain, false for a channel.
    pub point: bool,
    pub at: [f64; 2],
    pub a: [f64; 2],
    pub b: [f64; 2],
}

impl Drain {
    pub fn point(at: [f64; 2]) -> Self {
        Drain { point: true, at, a: [0.0, 0.0], b: [0.0, 0.0] }
    }
    pub fn channel(a: [f64; 2], b: [f64; 2]) -> Self {
        Drain { point: false, at: [0.0, 0.0], a, b }
    }
    fn foot(&self, p: [f64; 2]) -> [f64; 2] {
        if self.point { self.at } else { seg_point(p, self.a, self.b) }
    }
}

/// `drainOnFloor(d, outline, openings)`.
pub fn drain_on_floor(d: &Drain, outline: &[[f64; 2]], openings: &[Vec<[f64; 2]>]) -> bool {
    if d.point {
        return on_floor(d.at, outline, openings);
    }
    let l = dist(d.a, d.b);
    let n = max(2.0, (l / 25.0).ceil());
    let n = if n.is_finite() && n >= 1.0 { n as usize } else { 2 };
    for k in 0..=n {
        let p = [
            d.a[0] + (d.b[0] - d.a[0]) * k as f64 / n as f64,
            d.a[1] + (d.b[1] - d.a[1]) * k as f64 / n as f64,
        ];
        if !on_floor(p, outline, openings) {
            return false;
        }
    }
    true
}

/// A drain as given in untrusted settings.
#[derive(Debug, Clone, Default)]
pub struct DrainInput {
    pub kind: Option<String>,
    pub at: Option<[f64; 2]>,
    pub a: Option<[f64; 2]>,
    pub b: Option<[f64; 2]>,
}

fn fin_pt(p: Option<[f64; 2]>) -> Option<[f64; 2]> {
    match p {
        Some(q) if q[0].is_finite() && q[1].is_finite() => Some([q[0], q[1]]),
        _ => None,
    }
}

fn clean_drain(d: &DrainInput) -> Option<Drain> {
    if d.kind.as_deref() == Some("point") {
        return fin_pt(d.at).map(Drain::point);
    }
    if d.kind.as_deref() == Some("channel") {
        let (a, b) = (fin_pt(d.a)?, fin_pt(d.b)?);
        if dist(a, b) >= 50.0 {
            return Some(Drain::channel(a, b));
        }
    }
    None
}

/// The falls settings as given (missing fields take the defaults).
#[derive(Debug, Clone, Default)]
pub struct FallsInput {
    pub fall: Option<f64>,
    pub least: Option<f64>,
    pub limit: Option<f64>,
    pub grid: Option<f64>,
    pub drains: Option<Vec<DrainInput>>,
}

/// Cleaned falls settings: the thickness at a drain (`least`) and the fall slope, limit, grid step and drains.
#[derive(Debug, Clone, PartialEq)]
pub struct Falls {
    pub fall: f64,
    pub least: f64,
    pub limit: f64,
    pub grid: f64,
    pub drains: Vec<Drain>,
}

/// The settings, every drain checked against the floor; `None` when anything is out of range or off the floor.
pub fn clean_falls(f: &FallsInput, outline: Option<&[[f64; 2]]>, openings: &[Vec<[f64; 2]>]) -> Option<Falls> {
    let raw_drains = f.drains.as_ref()?;
    if raw_drains.is_empty() || raw_drains.len() > MAX_DRAINS {
        return None;
    }
    let fall = f.fall.unwrap_or(FALLS_DEFAULTS.0[0]);
    let least = f.least.unwrap_or(FALLS_DEFAULTS.0[1]);
    let limit = f.limit.unwrap_or(FALLS_DEFAULTS.0[2]);
    let grid = f.grid.unwrap_or(FALLS_DEFAULTS.0[3]);
    let within = |v: f64, r: [f64; 2]| v.is_finite() && v >= r[0] - 1e-12 && v <= r[1] + 1e-12;
    if !within(fall, FALL_RANGE) || !within(least, LEAST_RANGE) || !within(limit, [1.0, 2000.0]) || !within(grid, [25.0, 1000.0]) {
        return None;
    }
    let mut drains = Vec::with_capacity(raw_drains.len());
    for d in raw_drains {
        let cd = clean_drain(d)?;
        if let Some(ol) = outline {
            if !drain_on_floor(&cd, ol, openings) {
                return None;
            }
        }
        drains.push(cd);
    }
    Some(Falls { fall, least, limit, grid, drains })
}

/// The nearest drain to a point: its index, distance and foot point.
#[derive(Debug, Clone, PartialEq)]
pub struct Nearest {
    pub i: usize,
    pub d: f64,
    pub foot: [f64; 2],
}

/// `nearest(drains, p)`.
pub fn nearest(drains: &[Drain], p: [f64; 2]) -> Nearest {
    let mut best: Option<Nearest> = None;
    for (i, d) in drains.iter().enumerate() {
        let foot = d.foot(p);
        let r = dist(p, foot);
        if best.as_ref().is_none_or(|b| r < b.d) {
            best = Some(Nearest { i, d: r, foot });
        }
    }
    best.unwrap_or(Nearest { i: 0, d: f64::INFINITY, foot: p })
}

fn nearest_dist(drains: &[Drain], p: [f64; 2]) -> f64 {
    nearest(drains, p).d
}

/// `heightAt(falls, p)`: the finish thickness at a point in millimetres.
pub fn height_at(falls: &Falls, p: [f64; 2]) -> f64 {
    falls.least + falls.fall * nearest(&falls.drains, p).d
}

fn area2(r: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = r.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (r.get(i), r.get((i + 1) % n)) else { continue };
        s += a[0] * b[1] - a[1] * b[0];
    }
    s / 2.0
}

fn turned(r: &[[f64; 2]], ccw: bool) -> Vec<[f64; 2]> {
    let mut v = r.to_vec();
    if (area2(r) > 0.0) != ccw {
        v.reverse();
    }
    v
}

/// Corners on the straight line of their neighbours are left out of the first triangles (put back as edge points).
fn corners(r: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    let n = r.len();
    for i in 0..n {
        let (Some(q), Some(next)) = (r.get(i), r.get((i + 1) % n)) else { continue };
        if dist(*q, *next) > SAME {
            out.push(*q);
        }
    }
    let mut i = 0usize;
    while out.len() > 3 && i < out.len() {
        let n = out.len();
        let (Some(a), Some(b), Some(c)) = (out.get((i + n - 1) % n), out.get(i), out.get((i + 1) % n)) else {
            i += 1;
            continue;
        };
        if dist(*b, seg_point(*b, *a, *c)) < 0.01 {
            out.remove(i);
            i = 0;
        } else {
            i += 1;
        }
    }
    out
}

fn seg_cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let o1 = cross(a, b, c);
    let o2 = cross(a, b, d);
    let o3 = cross(c, d, a);
    let o4 = cross(c, d, b);
    if ((o1 > 1e-7 && o2 < -1e-7) || (o1 < -1e-7 && o2 > 1e-7))
        && ((o3 > 1e-7 && o4 < -1e-7) || (o3 < -1e-7 && o4 > 1e-7))
    {
        return true;
    }
    let on = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| dist(r, seg_point(r, p, q)) < 0.01 && dist(r, p) > 0.01 && dist(r, q) > 0.01;
    on(a, b, c) || on(a, b, d) || on(c, d, a) || on(c, d, b)
}

/// Does the line from ring corner `k` towards `to` leave it into the floor (anticlockwise ring: floor on the left)?
fn leaves_inward(p: &[[f64; 2]], ring: &[usize], k: usize, to: [f64; 2]) -> bool {
    let n = ring.len();
    if n == 0 {
        return false;
    }
    let (Some(&pi), Some(&hi), Some(&ni)) = (ring.get((k + n - 1) % n), ring.get(k), ring.get((k + 1) % n)) else {
        return false;
    };
    let (Some(prev), Some(here), Some(next)) = (p.get(pi).copied(), p.get(hi).copied(), p.get(ni).copied()) else {
        return false;
    };
    let l1 = cross(prev, here, to) > 1e-7;
    let l2 = cross(here, next, to) > 1e-7;
    if cross(prev, here, next) >= -1e-7 { l1 && l2 } else { l1 || l2 }
}

type Ring = Vec<usize>;

/// One ring of point numbers: each opening joined to the outline by the shortest clear line, taken there and back.
fn bridge(p: &mut Vec<[f64; 2]>, outer: &[usize], holes: &[Ring]) -> Ring {
    let mut ring: Ring = outer.to_vec();
    let mut rest: Vec<Ring> = holes.to_vec();
    rest.sort_by(|a, b| {
        let ma = a.iter().filter_map(|i| p.get(*i).map(|q| q[0])).fold(f64::NEG_INFINITY, f64::max);
        let mb = b.iter().filter_map(|i| p.get(*i).map(|q| q[0])).fold(f64::NEG_INFINITY, f64::max);
        mb.partial_cmp(&ma).unwrap_or(std::cmp::Ordering::Equal)
    });
    while !rest.is_empty() {
        let hole = rest.remove(0);
        if hole.is_empty() || ring.is_empty() {
            continue;
        }
        let mut walls: Vec<([f64; 2], [f64; 2])> = Vec::new();
        for r in [&ring, &hole] {
            for (i, j) in edges_of_idx(r) {
                if let (Some(a), Some(b)) = (p.get(i).copied(), p.get(j).copied()) {
                    walls.push((a, b));
                }
            }
        }
        for r in &rest {
            for (i, j) in edges_of_idx(r) {
                if let (Some(a), Some(b)) = (p.get(i).copied(), p.get(j).copied()) {
                    walls.push((a, b));
                }
            }
        }
        let mut tries: Vec<(f64, usize, usize)> = Vec::new();
        for h in 0..hole.len() {
            for o in 0..ring.len() {
                if let (Some(&hi), Some(&oi)) = (hole.get(h), ring.get(o)) {
                    if let (Some(a), Some(b)) = (p.get(hi).copied(), p.get(oi).copied()) {
                        tries.push((dist(a, b), h, o));
                    }
                }
            }
        }
        tries.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let clear = |t: &(f64, usize, usize)| -> bool {
            let (_, h, o) = *t;
            let (Some(&hi), Some(&oi)) = (hole.get(h), ring.get(o)) else { return false };
            let (Some(a), Some(b)) = (p.get(hi).copied(), p.get(oi).copied()) else { return false };
            if walls.iter().any(|(c, d)| seg_cross(a, b, *c, *d)) {
                return false;
            }
            leaves_inward(p, &ring, o, a)
        };
        let picked = tries.iter().find(|t| clear(t)).or_else(|| tries.first()).copied();
        let Some((_, h, o)) = picked else { continue };
        let (Some(&hi), Some(&oi)) = (hole.get(h), ring.get(o)) else { continue };
        let mut rot: Vec<usize> = hole.get(h..).unwrap_or(&[]).to_vec();
        rot.extend_from_slice(hole.get(..h).unwrap_or(&[]));
        rot.push(hi);
        let mut next: Ring = ring.get(..=o).unwrap_or(&[]).to_vec();
        next.extend(rot);
        next.push(oi);
        next.extend_from_slice(ring.get(o + 1..).unwrap_or(&[]));
        ring = next;
    }
    ring
}

fn edges_of_idx(r: &[usize]) -> Vec<(usize, usize)> {
    let n = r.len();
    (0..n)
        .filter_map(|i| Some((*r.get(i)?, *r.get((i + 1) % n)?)))
        .collect()
}

fn ear_clip(p: &[[f64; 2]], ring: &[usize]) -> Vec<[usize; 3]> {
    let mut r: Ring = ring.to_vec();
    let mut out: Vec<[usize; 3]> = Vec::new();
    let in_tri = |q: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]| -> bool {
        cross(a, b, q) >= -1e-7 && cross(b, c, q) >= -1e-7 && cross(c, a, q) >= -1e-7
    };
    let mut guard = r.len() * r.len() + 10;
    while r.len() > 3 && guard > 0 {
        guard -= 1;
        let mut cut: isize = -1;
        let n = r.len();
        for k in 0..n {
            let (Some(&i), Some(&j), Some(&l)) = (r.get((k + n - 1) % n), r.get(k), r.get((k + 1) % n)) else {
                continue;
            };
            if i == l {
                continue;
            }
            let (Some(&pi), Some(&pj), Some(&pl)) = (p.get(i), p.get(j), p.get(l)) else { continue };
            if cross(pi, pj, pl) <= 1e-7 {
                continue;
            }
            let blocks = r.iter().any(|&q| {
                if q == i || q == j || q == l {
                    return false;
                }
                p.get(q).is_some_and(|&pq| in_tri(pq, pi, pj, pl))
            });
            if blocks {
                continue;
            }
            if !leaves_inward(p, &r, (k + n - 1) % n, pl) || !leaves_inward(p, &r, (k + 1) % n, pi) {
                continue;
            }
            let crosses = r.iter().enumerate().any(|(m, &a)| {
                let b = r.get((m + 1) % n).copied().unwrap_or(a);
                if a == i || a == l || b == i || b == l {
                    return false;
                }
                match (p.get(a), p.get(b)) {
                    (Some(&pa), Some(&pb)) => seg_cross(pi, pl, pa, pb),
                    _ => false,
                }
            });
            if crosses {
                continue;
            }
            cut = k as isize;
            break;
        }
        if cut < 0 {
            // a flat or doubled-back corner
            let n = r.len();
            cut = r
                .iter()
                .enumerate()
                .find_map(|(k, &j)| {
                    let a = *r.get((k + n - 1) % n)?;
                    let c = *r.get((k + 1) % n)?;
                    let (pa, pj, pc) = (p.get(a)?, p.get(j)?, p.get(c)?);
                    if cross(*pa, *pj, *pc).abs() <= 1e-7 { Some(k as isize) } else { None }
                })
                .unwrap_or(-1);
        }
        if cut < 0 {
            break;
        }
        let cut = cut as usize;
        let n = r.len();
        let (Some(&i), Some(&j), Some(&l)) = (r.get((cut + n - 1) % n), r.get(cut), r.get((cut + 1) % n)) else {
            break;
        };
        if let (Some(&pi), Some(&pj), Some(&pl)) = (p.get(i), p.get(j), p.get(l)) {
            if cross(pi, pj, pl) > 1e-7 {
                out.push([i, j, l]);
            }
        }
        r.remove(cut);
    }
    if r.len() == 3 {
        if let (Some(&a), Some(&b), Some(&c)) = (r.first(), r.get(1), r.get(2)) {
            if let (Some(&pa), Some(&pb), Some(&pc)) = (p.get(a), p.get(b), p.get(c)) {
                if cross(pa, pb, pc) > 1e-7 {
                    out.push([a, b, c]);
                }
            }
        }
    }
    out
}

fn tkey(a: usize, b: usize) -> i64 {
    a as i64 * 10_000_000 + b as i64
}

struct TriMesh {
    tris: Vec<[usize; 3]>,
    edge: HashMap<i64, usize>,
}

impl TriMesh {
    fn new() -> Self {
        TriMesh { tris: Vec::new(), edge: HashMap::new() }
    }
    fn set(&mut self, t: usize, v: [usize; 3]) {
        if t >= self.tris.len() {
            self.tris.resize(t + 1, [0, 0, 0]);
        }
        self.tris[t] = v;
        for k in 0..3 {
            self.edge.insert(tkey(v[k], v[(k + 1) % 3]), t);
        }
    }
    fn unset(&mut self, t: usize) {
        if let Some(&v) = self.tris.get(t) {
            for k in 0..3 {
                self.edge.remove(&tkey(v[k], v[(k + 1) % 3]));
            }
        }
    }
    fn third(&self, t: usize, a: usize, b: usize) -> Option<usize> {
        self.tris.get(t)?.iter().find(|v| **v != a && **v != b).copied()
    }
    fn in_circle(&self, p: &[[f64; 2]], a: usize, b: usize, c: usize, d: usize) -> bool {
        let (Some(&pa), Some(&pb), Some(&pc), Some(&pd)) = (p.get(a), p.get(b), p.get(c), p.get(d)) else {
            return false;
        };
        let ax = pa[0] - pd[0];
        let ay = pa[1] - pd[1];
        let bx = pb[0] - pd[0];
        let by = pb[1] - pd[1];
        let cx = pc[0] - pd[0];
        let cy = pc[1] - pd[1];
        let aa = ax * ax + ay * ay;
        let bb = bx * bx + by * by;
        let cc = cx * cx + cy * cy;
        let det = ax * (by * cc - bb * cy) - ay * (bx * cc - bb * cx) + aa * (bx * cy - by * cx);
        det > 1e-9 * (aa + bb + cc) * (aa + bb + cc)
    }
    fn legalize(&mut self, p: &[[f64; 2]], stack: &mut Vec<(usize, usize)>) {
        let mut guard = 200000;
        while !stack.is_empty() && guard > 0 {
            guard -= 1;
            let Some((a, b)) = stack.pop() else { break };
            let t = self.edge.get(&tkey(a, b)).copied();
            let u = self.edge.get(&tkey(b, a)).copied();
            let (Some(t), Some(u)) = (t, u) else { continue };
            let (Some(c), Some(d)) = (self.third(t, a, b), self.third(u, a, b)) else { continue };
            if !self.in_circle(p, a, b, c, d) {
                continue;
            }
            let (Some(&p_a), Some(&p_d), Some(&p_b), Some(&p_c)) = (p.get(a), p.get(d), p.get(b), p.get(c)) else {
                continue;
            };
            if cross(p_a, p_d, p_c) <= 1e-6 || cross(p_b, p_c, p_d) <= 1e-6 {
                continue;
            }
            self.unset(t);
            self.unset(u);
            self.set(t, [a, d, c]);
            self.set(u, [b, c, d]);
            stack.push((a, d));
            stack.push((d, b));
            stack.push((b, c));
            stack.push((c, a));
        }
    }
    fn insert(&mut self, p: &mut Vec<[f64; 2]>, pt: [f64; 2]) {
        let mut best: isize = -1;
        let mut best_in = f64::NEG_INFINITY;
        for t in 0..self.tris.len() {
            let Some(v) = self.tris.get(t).copied() else { continue };
            let mut m = f64::INFINITY;
            for (i, j) in [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])] {
                let (Some(&pi), Some(&pj)) = (p.get(i), p.get(j)) else { continue };
                let d = dist(pi, pj);
                let d = if d != 0.0 { d } else { 1.0 };
                m = min(m, cross(pi, pj, pt) / d);
                if m < best_in {
                    break;
                }
            }
            if m > best_in {
                best_in = m;
                best = t as isize;
                if m > 0.02 {
                    break;
                }
            }
        }
        if best < 0 || best_in < -ON - 0.5 {
            return;
        }
        let best = best as usize;
        let Some(v) = self.tris.get(best).copied() else { return };
        if v.iter().any(|&i| p.get(i).is_some_and(|&q| dist(q, pt) < SAME)) {
            return;
        }
        p.push(pt);
        let n = p.len() - 1;
        let mut on: isize = -1;
        for k in 0..3 {
            let (a, b) = (v[k], v[(k + 1) % 3]);
            if let (Some(&pa), Some(&pb)) = (p.get(a), p.get(b)) {
                if dist(pt, seg_point(pt, pa, pb)) < 0.05 {
                    on = k as isize;
                }
            }
        }
        if on < 0 {
            let [a, b, c] = v;
            self.unset(best);
            self.set(best, [a, b, n]);
            let t = self.tris.len();
            self.set(t, [b, c, n]);
            let t = self.tris.len();
            self.set(t, [c, a, n]);
            self.legalize(p, &mut vec![(a, b), (b, c), (c, a)]);
            return;
        }
        let on = on as usize;
        let a = v[on];
        let b = v[(on + 1) % 3];
        let c = v[(on + 2) % 3];
        let u = self.edge.get(&tkey(b, a)).copied();
        self.unset(best);
        let d = u.and_then(|ui| self.third(ui, a, b));
        if let Some(ui) = u {
            self.unset(ui);
        }
        self.set(best, [a, n, c]);
        let t = self.tris.len();
        self.set(t, [n, b, c]);
        if let Some(ui) = u {
            if let Some(d) = d {
                self.set(ui, [b, n, d]);
                let t = self.tris.len();
                self.set(t, [n, a, d]);
                self.legalize(p, &mut vec![(c, a), (b, c), (a, d), (d, b)]);
            }
        } else {
            self.legalize(p, &mut vec![(c, a), (b, c)]);
        }
    }
    /// The directed edges with no triangle on the other side: the floor's rim and its openings'.
    fn rim(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for v in &self.tris {
            for (a, b) in [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])] {
                if !self.edge.contains_key(&tkey(b, a)) {
                    out.push((a, b));
                }
            }
        }
        out
    }
}

struct PlanMesh {
    p: Vec<[f64; 2]>,
    m: TriMesh,
    drains: Vec<Drain>,
    out: Vec<[f64; 2]>,
    holes: Vec<Vec<[f64; 2]>>,
    ox: f64,
    oy: f64,
    grid: f64,
}

fn plan_mesh(outline: &[[f64; 2]], openings: &[Vec<[f64; 2]>], falls: &Falls) -> PlanMesh {
    let mut ox = f64::INFINITY;
    let mut oy = f64::INFINITY;
    for q in outline {
        ox = min(ox, q[0]);
        oy = min(oy, q[1]);
    }
    let loc = |q: [f64; 2]| [q[0] - ox, q[1] - oy];
    let out = turned(&outline.iter().map(|q| loc(*q)).collect::<Vec<_>>(), true);
    let holes_ring: Vec<Vec<[f64; 2]>> = openings.iter().map(|h| turned(&h.iter().map(|q| loc(*q)).collect::<Vec<_>>(), false)).collect();
    let area = area2(&out) + holes_ring.iter().map(|h| area2(h)).sum::<f64>();
    let grid = max(falls.grid, (max(area, 0.0) / MAX_INNER).sqrt());
    let mut p: Vec<[f64; 2]> = Vec::new();
    let add = |p: &mut Vec<[f64; 2]>, r: Vec<[f64; 2]>| -> Ring {
        r.iter()
            .map(|q| {
                p.push(*q);
                p.len() - 1
            })
            .collect()
    };
    let mut outer_idx = add(&mut p, corners(&out));
    let hole_idx: Vec<Ring> = holes_ring.iter().map(|h| add(&mut p, corners(h))).collect();
    let bridged = bridge(&mut p, &outer_idx, &hole_idx);
    let first = ear_clip(&p, &bridged);
    outer_idx.clear();
    let mut m = TriMesh::new();
    for v in &first {
        let t = m.tris.len();
        m.set(t, *v);
    }
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for v in &first {
        stack.push((v[0], v[1]));
        stack.push((v[1], v[2]));
        stack.push((v[2], v[0]));
    }
    m.legalize(&p, &mut stack);
    let along = |p: &mut Vec<[f64; 2]>, m: &mut TriMesh, a: [f64; 2], b: [f64; 2], step: f64| {
        let n = max(1.0, (dist(a, b) / step).ceil());
        let n = if n.is_finite() && n >= 1.0 { n as usize } else { 1 };
        for k in 0..=n {
            m.insert(p, [a[0] + (b[0] - a[0]) * k as f64 / n as f64, a[1] + (b[1] - a[1]) * k as f64 / n as f64]);
        }
    };
    let drains: Vec<Drain> = falls
        .drains
        .iter()
        .map(|d| if d.point { Drain::point(loc(d.at)) } else { Drain::channel(loc(d.a), loc(d.b)) })
        .collect();
    for d in &drains {
        if d.point {
            m.insert(&mut p, d.at);
        } else {
            along(&mut p, &mut m, d.a, d.b, grid / 2.0);
        }
    }
    for ring in std::iter::once(&out).chain(holes_ring.iter()) {
        for (a, b) in edges_of(ring) {
            along(&mut p, &mut m, a, b, grid);
        }
    }
    let hole0: Vec<Vec<[f64; 2]>> = holes_ring.iter().map(|h| turned(h, true)).collect();
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for q in &out {
        x1 = max(x1, q[0]);
        y1 = max(y1, q[1]);
    }
    let mut j = 1usize;
    while (j as f64) * grid < y1 {
        let mut i = 1usize;
        while (i as f64) * grid < x1 {
            let pt = [i as f64 * grid, j as f64 * grid];
            if in_ring(pt, &out) && !hole0.iter().any(|h| in_ring(pt, h)) {
                let near_edge = std::iter::once(&out)
                    .chain(hole0.iter())
                    .any(|r| to_ring(pt, r) < grid * 0.3);
                if !near_edge && nearest(&drains, pt).d >= grid * 0.3 {
                    m.insert(&mut p, pt);
                }
            }
            i += 1;
        }
        j += 1;
    }
    PlanMesh { p, m, drains, out, holes: hole0, ox, oy, grid }
}

fn ridges_of(p: &[[f64; 2]], tris: &[[usize; 3]], drains: &[Drain]) -> Vec<[[f64; 2]; 2]> {
    let at: Vec<usize> = p.iter().map(|q| nearest(drains, *q).i).collect();
    let d_to = |i: usize, pt: [f64; 2]| -> f64 {
        drains.get(i).map_or(f64::INFINITY, |d| dist(pt, d.foot(pt)))
    };
    let mut cache: HashMap<(usize, usize), [f64; 2]> = HashMap::new();
    let mut crossing = |a: usize, b: usize| -> [f64; 2] {
        let (i, j) = if a < b { (a, b) } else { (b, a) };
        if let Some(v) = cache.get(&(i, j)) {
            return *v;
        }
        let mut lo = p.get(i).copied().unwrap_or([0.0, 0.0]);
        let mut hi = p.get(j).copied().unwrap_or([0.0, 0.0]);
        let ai = at.get(i).copied().unwrap_or(0);
        let aj = at.get(j).copied().unwrap_or(0);
        for _ in 0..40 {
            let m = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
            if d_to(ai, m) - d_to(aj, m) <= 0.0 {
                lo = m;
            } else {
                hi = m;
            }
        }
        cache.insert((i, j), lo);
        lo
    };
    let mut segs: Vec<[[f64; 2]; 2]> = Vec::new();
    for v in tris {
        let edges = [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])];
        let q: Vec<[f64; 2]> = edges
            .iter()
            .filter(|(a, b)| at.get(*a) != at.get(*b))
            .map(|(a, b)| crossing(*a, *b))
            .collect();
        if q.len() == 2 {
            if let (Some(&a), Some(&b)) = (q.first(), q.get(1)) {
                segs.push([a, b]);
            }
        } else if q.len() == 3 {
            if let (Some(&a), Some(&b), Some(&c)) = (q.first(), q.get(1), q.get(2)) {
                let ctr = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
                for e in &q {
                    segs.push([*e, ctr]);
                }
            }
        }
    }
    join_straight(segs.into_iter().filter(|s| dist(s[0], s[1]) > 0.01).collect())
}

fn join_key(p: [f64; 2]) -> (i64, i64) {
    (round(p[0] * 20.0) as i64, round(p[1] * 20.0) as i64)
}

/// Pieces that run on in the same straight line become one.
fn join_straight(segs: Vec<[[f64; 2]; 2]>) -> Vec<[[f64; 2]; 2]> {
    let mut ends: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, s) in segs.iter().enumerate() {
        for pt in s {
            ends.entry(join_key(*pt)).or_default().push(i);
        }
    }
    let mut used: HashSet<usize> = HashSet::new();
    let mut out: Vec<[[f64; 2]; 2]> = Vec::new();
    let walk = |from: [f64; 2], tip: [f64; 2], used: &mut HashSet<usize>| -> [f64; 2] {
        let mut tip = tip;
        loop {
            let here = ends.get(&join_key(tip)).cloned().unwrap_or_default();
            let next = if here.len() == 2 {
                here.iter().find(|i| !used.contains(i)).copied()
            } else {
                None
            };
            let Some(next) = next else { return tip };
            let Some(s) = segs.get(next) else { return tip };
            let far = if join_key(s[0]) == join_key(tip) { s[1] } else { s[0] };
            if dist(tip, seg_point(tip, from, far)) > 0.6 {
                return tip;
            }
            used.insert(next);
            tip = far;
        }
    };
    for (i, s) in segs.iter().enumerate() {
        if used.contains(&i) {
            continue;
        }
        used.insert(i);
        let b = walk(s[0], s[1], &mut used);
        let a = walk(b, s[0], &mut used);
        out.push([a, b]);
    }
    out
}

/// An arrow down the fall for one drain.
#[derive(Debug, Clone, PartialEq)]
pub struct Arrow {
    pub at: [f64; 2],
    pub dir: [f64; 2],
    pub fall: f64,
    pub reach: f64,
    pub drain: usize,
}

/// Arrows down the fall: for each drain, one in each quarter round a point drain (each side of a channel) that has
/// floor.
fn arrows_of(points: &[[f64; 2]], drains: &[Drain], fall: f64) -> Vec<Arrow> {
    let near: Vec<Nearest> = points.iter().map(|p| nearest(drains, *p)).collect();
    let mut out = Vec::new();
    for (i, d) in drains.iter().enumerate() {
        let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
        let mut all: Vec<usize> = Vec::new();
        let mid = if d.point { d.at } else { [(d.a[0] + d.b[0]) / 2.0, (d.a[1] + d.b[1]) / 2.0] };
        for (k, p) in points.iter().enumerate() {
            let Some(nk) = near.get(k) else { continue };
            if nk.i != i {
                continue;
            }
            all.push(k);
            let dx = p[0] - mid[0];
            let dy = p[1] - mid[1];
            let g: String;
            if d.point {
                if dx.abs() < 1.0 || dy.abs() < 1.0 {
                    continue;
                }
                g = format!("{}{}", if dx > 0.0 { "e" } else { "w" }, if dy > 0.0 { "n" } else { "s" });
            } else {
                let s = cross(d.a, d.b, *p) / dist(d.a, d.b);
                if s.abs() < 1.0 {
                    continue;
                }
                g = if s > 0.0 { "l".to_string() } else { "r".to_string() };
            }
            if let Some(entry) = groups.iter_mut().find(|(k, _)| *k == g) {
                entry.1.push(k);
            } else {
                groups.push((g, vec![k]));
            }
        }
        if groups.is_empty() {
            groups.push(("all".to_string(), all));
        }
        for (_, ks) in groups {
            let far = ks
                .iter()
                .filter_map(|k| near.get(*k).map(|n| n.d))
                .fold(0.0f64, f64::max);
            if far < 250.0 {
                continue;
            }
            let mut cand: Vec<usize> = ks
                .iter()
                .copied()
                .filter(|j| near.get(*j).is_some_and(|n| n.d >= far - 1.0))
                .collect();
            cand.sort_by(|a, b| {
                let da = points.get(*a).map_or(f64::INFINITY, |p| dist(*p, mid));
                let db = points.get(*b).map_or(f64::INFINITY, |p| dist(*p, mid));
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            });
            let Some(&k) = cand.first() else { continue };
            let (Some(&p), Some(nk)) = (points.get(k), near.get(k)) else { continue };
            let f = nk.foot;
            if nk.d == 0.0 {
                continue;
            }
            out.push(Arrow {
                at: [f[0] + (p[0] - f[0]) * 0.6, f[1] + (p[1] - f[1]) * 0.6],
                dir: [(f[0] - p[0]) / nk.d, (f[1] - p[1]) / nk.d],
                fall,
                reach: nk.d,
                drain: i,
            });
        }
    }
    out
}

/// The point of the floor farthest from every drain, refined from the best mesh points by small steps.
fn farthest(candidates: &[[f64; 2]], drains: &[Drain], out: &[[f64; 2]], holes: &[Vec<[f64; 2]>], step: f64) -> (f64, [f64; 2]) {
    let d = |p: [f64; 2]| nearest_dist(drains, p);
    let mut best: Vec<(f64, [f64; 2])> = candidates.iter().map(|p| (d(*p), *p)).collect();
    best.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    best.truncate(12);
    let Some(&top0) = best.first() else { return (0.0, [0.0, 0.0]) };
    let mut top = top0;
    for start in best {
        let (mut v, mut p) = start;
        let mut s = step;
        let mut n = 0;
        while s > 0.005 && n < 400 {
            n += 1;
            let mut moved = false;
            for a in 0..16 {
                let q = [
                    p[0] + (a as f64 * std::f64::consts::PI / 8.0).cos() * s,
                    p[1] + (a as f64 * std::f64::consts::PI / 8.0).sin() * s,
                ];
                if d(q) <= v + 1e-9
                    || (!in_ring(q, out) && to_ring(q, out) > 0.001)
                    || holes.iter().any(|h| in_ring(q, h) && to_ring(q, h) > 0.001)
                {
                    continue;
                }
                v = d(q);
                p = q;
                moved = true;
                break;
            }
            if !moved {
                s /= 2.0;
            }
        }
        if v > top.0 {
            top = (v, p);
        }
    }
    top
}

/// A triangle mesh in plan or in 3D (the top surface and the closed solid).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub points: Vec<[f64; 3]>,
    pub tris: Vec<[usize; 3]>,
}

/// The finish's measured figures.
#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    pub at_drain: f64,
    pub thickest: f64,
    pub highest_at: [f64; 2],
    pub volume: f64,
    pub area: f64,
}

/// The finished falls result: the top surface, the closed solid, the stats, the ridges and the arrows (plan mm).
#[derive(Debug, Clone, PartialEq)]
pub struct FallsMesh {
    pub top: Mesh,
    pub closed: Mesh,
    pub stats: Stats,
    pub ridges: Vec<[[f64; 2]; 2]>,
    pub arrows: Vec<Arrow>,
}

/// `fallsMesh(outline, openings, falls)`: the plan mesh, the top and closed surfaces, stats, ridges and arrows.
pub fn falls_mesh(outline: &[[f64; 2]], openings: &[Vec<[f64; 2]>], falls: &Falls) -> FallsMesh {
    let pm = plan_mesh(outline, openings, falls);
    let p = &pm.p;
    let back = |q: [f64; 2]| [q[0] + pm.ox, q[1] + pm.oy];
    let z: Vec<f64> = p.iter().map(|q| falls.least + falls.fall * nearest(&pm.drains, *q).d).collect();
    let tris: Vec<[usize; 3]> = pm.m.tris.clone();
    let mut volume = 0.0;
    let mut area = 0.0;
    for v in &tris {
        let (Some(&a), Some(&b), Some(&c)) = (v.first(), v.get(1), v.get(2)) else { continue };
        let (Some(&pa), Some(&pb), Some(&pc)) = (p.get(a), p.get(b), p.get(c)) else { continue };
        let s = cross(pa, pb, pc) / 2.0;
        area += s;
        let za = z.get(a).copied().unwrap_or(0.0);
        let zb = z.get(b).copied().unwrap_or(0.0);
        let zc = z.get(c).copied().unwrap_or(0.0);
        volume += s * (za + zb + zc) / 3.0;
    }
    let top_pts: Vec<[f64; 3]> = p
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let b = back(*q);
            [b[0], b[1], z.get(i).copied().unwrap_or(0.0)]
        })
        .collect();
    let n = top_pts.len();
    let mut closed_pts: Vec<[f64; 3]> = top_pts.clone();
    closed_pts.extend(top_pts.iter().map(|q| [q[0], q[1], 0.0]));
    let mut closed: Vec<[usize; 3]> = Vec::new();
    for v in &tris {
        closed.push(*v);
        closed.push([n + v[0], n + v[2], n + v[1]]);
    }
    for (a, b) in pm.m.rim() {
        closed.push([n + a, n + b, b]);
        closed.push([n + a, b, a]);
    }
    let ridges = if pm.drains.len() > 1 { ridges_of(p, &tris, &pm.drains) } else { Vec::new() };
    let mut used_idx: Vec<usize> = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    for v in &tris {
        for &i in v {
            if seen.insert(i) {
                used_idx.push(i);
            }
        }
    }
    let used: Vec<[f64; 2]> = used_idx.iter().filter_map(|i| p.get(*i).copied()).collect();
    let mut cand: Vec<[f64; 2]> = used.clone();
    for s in &ridges {
        cand.extend_from_slice(s);
    }
    let high = farthest(&cand, &pm.drains, &pm.out, &pm.holes, pm.grid);
    let back2 = high.1;
    let highest_at = [back2[0] + pm.ox, back2[1] + pm.oy];
    let ridges_out: Vec<[[f64; 2]; 2]> = ridges.iter().map(|s| [back(s[0]), back(s[1])]).collect();
    let arrows_out: Vec<Arrow> = arrows_of(&used, &pm.drains, falls.fall)
        .into_iter()
        .map(|mut a| {
            a.at = back(a.at);
            a
        })
        .collect();
    FallsMesh {
        top: Mesh { points: top_pts, tris },
        closed: Mesh { points: closed_pts, tris: closed },
        stats: Stats {
            at_drain: falls.least,
            thickest: falls.least + falls.fall * high.0,
            highest_at,
            volume,
            area,
        },
        ridges: ridges_out,
        arrows: arrows_out,
    }
}

fn strip_ws(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace())
}

/// The digits+(.digits+)? grammar of the two patterns.
fn plain_number(s: &str) -> Option<f64> {
    if s.is_empty() {
        return None;
    }
    let mut parts = s.split('.');
    let left = parts.next()?;
    if left.is_empty() || !left.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if let Some(right) = parts.next() {
        if right.is_empty() || !right.chars().all(|c| c.is_ascii_digit()) || parts.next().is_some() {
            return None;
        }
    }
    s.parse::<f64>().ok()
}

/// `parseFall(text)`: "1:80", "1 : 80", "1 in 48", "1.25 %", "1,25%" → rise over run; `None` otherwise.
pub fn parse_fall(text: &str) -> Option<f64> {
    let s = strip_ws(&text.trim().replace(',', ".")).to_string();
    if let Some(rest) = s.strip_prefix('1') {
        let rest = strip_ws(rest);
        let after = if let Some(r) = rest.strip_prefix(':') {
            Some(r)
        } else if rest.len() >= 2 && rest.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("in")) {
            rest.get(2..)
        } else {
            None
        };
        if let Some(r) = after {
            if let Some(n) = plain_number(strip_ws(r)) {
                return if n > 0.0 { Some(1.0 / n) } else { None };
            }
            return None;
        }
    }
    if let Some(pct) = s.strip_suffix('%') {
        if let Some(n) = plain_number(strip_ws(pct)) {
            return if n > 0.0 { Some(n / 100.0) } else { None };
        }
    }
    None
}

fn tidy(v: f64, dp: i32) -> String {
    let p = 10f64.powi(dp);
    num_str(round(v * p) / p)
}

/// `ratioText(fall)`: "1:80".
pub fn ratio_text(fall: f64) -> String {
    format!("1:{}", tidy(1.0 / fall, 1))
}

/// `percentText(fall)`: "1.25 %".
pub fn percent_text(fall: f64) -> String {
    format!("{} %", tidy(fall * 100.0, 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<[f64; 2]> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }
    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }
    fn rel(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
    }

    fn falls(drains: Vec<DrainInput>) -> FallsInput {
        FallsInput {
            fall: Some(1.0 / 80.0),
            least: Some(20.0),
            limit: Some(100.0),
            grid: Some(400.0),
            drains: Some(drains),
        }
    }

    #[test]
    fn falls_clean_nearest_and_parse() {
        // Node oracle values from app/floor-falls.js (2026-12-20).
        let outline = rect(0.0, 0.0, 2000.0, 1500.0);
        assert!(on_floor([1000.0, 750.0], &outline, &[]));
        assert!(!on_floor([-5.0, 750.0], &outline, &[]));
        assert!(!on_floor([1000.0, 750.0], &outline, &[rect(900.0, 650.0, 1100.0, 850.0)]));
        assert!(drain_on_floor(&Drain::point([1000.0, 750.0]), &outline, &[]));
        assert!(drain_on_floor(&Drain::channel([500.0, 500.0], [1500.0, 500.0]), &outline, &[]));

        let f = clean_falls(&falls(vec![DrainInput { kind: Some("point".into()), at: Some([1000.0, 750.0]), ..Default::default() }]), Some(&outline), &[]).unwrap();
        assert_eq!((f.fall, f.least, f.limit, f.grid), (0.0125, 20.0, 100.0, 400.0));
        assert_eq!(f.drains, vec![Drain::point([1000.0, 750.0])]);
        assert!(clean_falls(&falls(vec![DrainInput { kind: Some("point".into()), at: Some([3000.0, 750.0]), ..Default::default() }]), Some(&outline), &[]).is_none());
        let mut bad = falls(vec![DrainInput { kind: Some("point".into()), at: Some([1000.0, 750.0]), ..Default::default() }]);
        bad.fall = Some(0.2);
        assert!(clean_falls(&bad, Some(&outline), &[]).is_none());
        let many: Vec<DrainInput> = (0..13).map(|i| DrainInput { kind: Some("point".into()), at: Some([100.0 + i as f64 * 50.0, 750.0]), ..Default::default() }).collect();
        assert!(clean_falls(&falls(many), Some(&outline), &[]).is_none());

        let nr = nearest(&f.drains, [300.0, 200.0]);
        assert_eq!((nr.i, nr.foot), (0, [1000.0, 750.0]));
        assert!(approx(nr.d, 890.2246907382427));
        assert!(approx(height_at(&f, [300.0, 200.0]), 31.127808634228032));

        assert_eq!(parse_fall("1:80"), Some(0.0125));
        assert_eq!(parse_fall("1 : 80"), Some(0.0125));
        assert_eq!(parse_fall("1 in 48"), Some(0.020833333333333332));
        assert_eq!(parse_fall("1.25 %"), Some(0.0125));
        assert_eq!(parse_fall("1,25%"), Some(0.0125));
        assert_eq!(parse_fall("2:0"), None);
        assert_eq!(parse_fall("abc"), None);
        assert_eq!(parse_fall("0%"), None);
        assert_eq!(parse_fall(""), None);
        assert_eq!(ratio_text(1.0 / 80.0), "1:80");
        assert_eq!(percent_text(1.0 / 80.0), "1.25 %");
        assert_eq!(ratio_text(1.0 / 48.0), "1:48");
        assert_eq!(percent_text(0.0125), "1.25 %");
        assert_eq!(FALLS_DEFAULTS.0, [1.0 / 80.0, 20.0, 100.0, 150.0]);
        assert_eq!(FALLS_IMPERIAL[1], 19.049999999999997);
    }

    #[test]
    fn falls_mesh_one_two_channel_drains_and_opening() {
        // Node oracle values from app/floor-falls.js (2026-12-20).
        let outline = rect(0.0, 0.0, 2000.0, 1500.0);
        let f1 = clean_falls(&falls(vec![DrainInput { kind: Some("point".into()), at: Some([1000.0, 750.0]), ..Default::default() }]), Some(&outline), &[]).unwrap();
        let m = falls_mesh(&outline, &[], &f1);
        assert_eq!(m.stats.at_drain, 20.0);
        assert!(approx(m.stats.thickest, 35.625004039685685));
        assert!(approx(m.stats.highest_at[0], -0.0003501779937641232) && approx(m.stats.highest_at[1], 1500.0000717207506));
        assert!(rel(m.stats.volume, 85998780.49952358));
        assert_eq!(m.stats.area, 3000000.0);
        assert!(m.ridges.is_empty());
        assert_eq!(m.arrows.len(), 4);
        assert_eq!((m.arrows[0].at, m.arrows[0].dir, m.arrows[0].reach, m.arrows[0].drain), ([400.0, 1200.0], [0.8, -0.6], 1250.0, 0));
        assert_eq!(m.top.points.len(), 31);
        assert_eq!(m.top.tris.len(), 42);
        assert_eq!(m.closed.points.len(), 62);
        assert_eq!(m.closed.tris.len(), 120);
        assert_eq!(m.top.points[0], [0.0, 0.0, 35.625]);
        assert_eq!(m.top.points[1], [2000.0, 0.0, 35.625]);

        let f2 = clean_falls(
            &falls(vec![
                DrainInput { kind: Some("point".into()), at: Some([500.0, 750.0]), ..Default::default() },
                DrainInput { kind: Some("point".into()), at: Some([1500.0, 750.0]), ..Default::default() },
            ]),
            Some(&outline),
            &[],
        )
        .unwrap();
        let m2 = falls_mesh(&outline, &[], &f2);
        assert!(approx(m2.stats.thickest, 31.26734773582497));
        assert_eq!(m2.stats.highest_at, [2000.0, 0.0]);
        assert!(rel(m2.stats.volume, 78587036.52454859));
        assert_eq!(m2.ridges, vec![[[1000.0, 0.0], [1000.0, 1500.0]]]);
        assert_eq!(m2.arrows.len(), 8);
        assert!(approx(m2.arrows[0].at[0], 680.0) && approx(m2.arrows[0].at[1], 1200.0));
        assert!(approx(m2.arrows[0].dir[0], -0.37139067635410367) && approx(m2.arrows[0].dir[1], -0.9284766908852592));
        assert!(approx(m2.arrows[0].reach, 807.7747210701757));
        assert_eq!(m2.top.points.len(), 30);

        let f3 = clean_falls(&falls(vec![DrainInput { kind: Some("channel".into()), a: Some([300.0, 750.0]), b: Some([1700.0, 750.0]), ..Default::default() }]), Some(&outline), &[]).unwrap();
        let m3 = falls_mesh(&outline, &[], &f3);
        assert!(approx(m3.stats.thickest, 30.097184013377195));
        assert_eq!(m3.stats.highest_at, [2000.0, 1500.0]);
        assert!(rel(m3.stats.volume, 74883332.08607055));
        assert!(m3.ridges.is_empty());
        assert_eq!(m3.arrows.len(), 2);
        assert_eq!(m3.top.points.len(), 34);

        let opening = rect(800.0, 600.0, 1200.0, 900.0);
        let m4 = falls_mesh(&outline, &[opening], &f1);
        assert!(approx(m4.stats.thickest, 35.625004039685685));
        assert!(rel(m4.stats.volume, 83330778.42484358));
        assert_eq!(m4.stats.area, 2880000.0);
        assert_eq!(m4.top.points.len(), 32);
        assert_eq!(m4.top.tris.len(), 42);
    }
}
