//! sweeps.js — MW.374: the maths of a profile swept along a path (profiles.js is the profile; the JavaScript 0.14.0
//! `app/sweeps.js`). No DOM, no IFC. Plan millimetres, z up.
//!
//! A face segment is one stretch of wall face with the side the trim stands on being its LEFT: `{ a, b, t, wall, from,
//! dir, z0, top }` where `from` is where `a` lies along the wall's own line and `dir` is +1 or −1 (the segment runs
//! with or against the wall), so a gap measured along the wall maps onto it. A path is a run: `{ pts: [[x, y, z]…],
//! closed }`.
//!
//!   wall_face(wall, side) → [segment…]              side 'L' | 'R' of the wall's own a→b; a curved wall: per 10° of arc
//!   chain_segments(segs) → [{ pts, closed, segs }]  stretches that meet become one run, mitred where their lines cross
//!   loop_run(poly, z) → { pts, closed: true }       a room's inside outline (anticlockwise) as a run
//!   gaps_for(walls, openings, z0, z1, face_of, …) → [[P, Q]…]   where doors and windows reach into [z0, z1]
//!   cut_run(run, gaps, minPiece, reach) → [{ pts, closed }]   the run without its gaps (a closed run opens at the first)
//!   sweep_mesh(profile, pieces, up, out, flip) → { points, tris, length, volume, boxes } closed, outward triangles
//!   run_length(pieces) → mm · plan_outlines(profile, pieces, opts) → plan outlines of the swept width

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_arguments
)]

use std::collections::HashSet;

use crate::arch_profiles::{Profile, flatten_loop, loop_area, triangulate};
use crate::js::hypot3;

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn len(a: [f64; 2]) -> f64 {
    a[0].hypot(a[1])
}
fn unit(a: [f64; 2]) -> [f64; 2] {
    let l = len(a);
    if l > 1e-12 { [a[0] / l, a[1] / l] } else { [1.0, 0.0] }
}
fn left(d: [f64; 2]) -> [f64; 2] {
    [-d[1], d[0]]
}

/// A wall for the sweeps (centre line, thickness, bulge, base offset and height).
#[derive(Debug, Clone, Default)]
pub struct SweepWall {
    pub guid: String,
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub t: f64,
    pub bulge: f64,
    pub base_offset: f64,
    pub height: f64,
}

/// One stretch of wall face with the trim's side on its left.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub t: f64,
    /// The wall's guid (`None` for the chords of a curved wall, so no door gaps are cut there).
    pub wall: Option<String>,
    pub from: f64,
    pub dir: f64,
    pub z0: f64,
    pub top: f64,
}

/// A run: a 3D polyline, open or closed, and (for chained wall faces) the segments it came from.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run {
    pub pts: Vec<[f64; 3]>,
    pub closed: bool,
    pub segs: Vec<usize>,
}

/// An opening on a host wall: its kind, wall, offset along the wall, width, sill and height.
#[derive(Debug, Clone, Default)]
pub struct Opening {
    pub kind: String,
    pub wall_guid: String,
    pub offset: f64,
    pub width: f64,
    pub sill: f64,
    pub height: f64,
}

/// The wall's face line on one side, with where it lies along the wall.
pub fn wall_face(wall: &SweepWall, side: &str) -> Vec<Segment> {
    let sg = if side == "R" { -1.0 } else { 1.0 };
    let mk = |a: [f64; 2], b: [f64; 2], from: f64, dir0: f64, with_wall: bool| -> Segment {
        let d = unit(sub(b, a));
        let n = left(d);
        let o = [n[0] * wall.t / 2.0 * sg, n[1] * wall.t / 2.0 * sg];
        let p = [a[0] + o[0], a[1] + o[1]];
        let q = [b[0] + o[0], b[1] + o[1]];
        let z0 = wall.base_offset;
        let top = wall.base_offset + wall.height;
        let wall_id = if with_wall { Some(wall.guid.clone()) } else { None };
        if sg > 0.0 {
            Segment { a: p, b: q, t: wall.t, wall: wall_id, from, dir: 1.0, z0, top }
        } else {
            Segment { a: q, b: p, t: wall.t, wall: wall_id, from: from + dir0, dir: -1.0, z0, top }
        }
    };
    if wall.bulge == 0.0 {
        return vec![mk(wall.a, wall.b, 0.0, len(sub(wall.b, wall.a)), true)];
    }
    // a curved wall: chords every 10° of its arc
    let theta = 4.0 * wall.bulge.atan();
    let c = len(sub(wall.b, wall.a));
    let r = c / (2.0 * (theta.abs() / 2.0).sin());
    let d = unit(sub(wall.b, wall.a));
    let n = left(d);
    let h = r * (theta / 2.0).cos();
    let sgb = if wall.bulge > 0.0 { 1.0 } else { -1.0 };
    let o = [
        (wall.a[0] + wall.b[0]) / 2.0 + n[0] * h * sgb,
        (wall.a[1] + wall.b[1]) / 2.0 + n[1] * h * sgb,
    ];
    let k = (theta.abs() * 180.0 / std::f64::consts::PI / 10.0).ceil().max(2.0);
    let k = if k.is_finite() && k >= 2.0 { k as usize } else { 2 };
    let a0 = (wall.a[1] - o[1]).atan2(wall.a[0] - o[0]);
    let mut pts: Vec<[f64; 2]> = Vec::new();
    for i in 0..=k {
        let ang = a0 + theta * (i as f64 / k as f64);
        pts.push([o[0] + r * ang.cos(), o[1] + r * ang.sin()]);
    }
    let mut out = Vec::new();
    for i in 0..k {
        if let (Some(&p0), Some(&p1)) = (pts.get(i), pts.get(i + 1)) {
            out.push(mk(p0, p1, 0.0, 0.0, false));
        }
    }
    if sg > 0.0 {
        out
    } else {
        out.reverse();
        out
    }
}

/// The crossing of two lines `p + d·s` and `q + e·t`, or `None` when parallel.
fn line_cross(p: [f64; 2], d: [f64; 2], q: [f64; 2], e: [f64; 2]) -> Option<[f64; 2]> {
    let k = cross(d, e);
    if k.abs() < 1e-9 {
        return None;
    }
    let s = cross(sub(q, p), e) / k;
    Some([p[0] + d[0] * s, p[1] + d[1] * s])
}

/// Stretches whose end meets another's start (within a wall's thickness) become one run, mitred where the two face
/// lines cross.
pub fn chain_segments(segs: &[Segment], tol_mul: f64) -> Vec<Run> {
    let n = segs.len();
    let mut used = vec![false; n];
    let mut next = vec![-1i64; n];
    let mut prev = vec![-1i64; n];
    let near = |i: usize, j: usize| -> bool {
        let (Some(si), Some(sj)) = (segs.get(i), segs.get(j)) else { return false };
        len(sub(si.b, sj.a)) <= si.t.max(sj.t) * tol_mul + 1.0
    };
    for i in 0..n {
        let mut best: i64 = -1;
        let mut bd = f64::INFINITY;
        for j in 0..n {
            if j == i || prev.get(j).copied().unwrap_or(0) >= 0 || !near(i, j) {
                continue;
            }
            let (Some(si), Some(sj)) = (segs.get(i), segs.get(j)) else { continue };
            let d = len(sub(si.b, sj.a));
            if d < bd {
                bd = d;
                best = j as i64;
            }
        }
        if best >= 0 {
            if let Some(slot) = next.get_mut(i) {
                *slot = best;
            }
            if let Some(slot) = prev.get_mut(best as usize) {
                *slot = i as i64;
            }
        }
    }
    let join_pt = |i: usize, j: usize| -> [f64; 2] {
        let a = segs.get(i);
        let b = segs.get(j);
        let (Some(a), Some(b)) = (a, b) else { return [0.0, 0.0] };
        let da = unit(sub(a.b, a.a));
        let db = unit(sub(b.b, b.a));
        let x = line_cross(a.a, da, b.a, db);
        let reach = a.t.max(b.t) * 6.0;
        if let Some(x) = x {
            if len(sub(x, a.b)) <= reach && len(sub(x, b.a)) <= reach {
                return x;
            }
        }
        [(a.b[0] + b.a[0]) / 2.0, (a.b[1] + b.a[1]) / 2.0]
    };
    let mut runs = Vec::new();
    let walk = |start: usize, used: &mut Vec<bool>, runs: &mut Vec<Run>| {
        let mut idx: Vec<usize> = Vec::new();
        let mut i: i64 = start as i64;
        while i >= 0 && !used.get(i as usize).copied().unwrap_or(true) {
            used[i as usize] = true;
            idx.push(i as usize);
            i = next.get(i as usize).copied().unwrap_or(-1);
        }
        let closed = i == start as i64 && idx.len() > 1;
        let mut pts: Vec<Option<[f64; 2]>> = Vec::new();
        for (k, &s) in idx.iter().enumerate() {
            let Some(a) = segs.get(s) else { continue };
            if k == 0 {
                if closed {
                    if let Some(&last) = idx.last() {
                        pts.push(Some(join_pt(last, s)));
                    }
                } else {
                    pts.push(Some(a.a));
                }
            }
            if k + 1 < idx.len() {
                if let Some(&nx) = idx.get(k + 1) {
                    pts.push(Some(join_pt(s, nx)));
                }
            } else if closed {
                pts.push(None);
            } else {
                pts.push(Some(a.b));
            }
        }
        let z = idx.first().and_then(|i| segs.get(*i)).map_or(0.0, |s| s.z0);
        let clean: Vec<[f64; 3]> = pts.into_iter().flatten().map(|p| [p[0], p[1], z]).collect();
        runs.push(Run { pts: clean, closed, segs: idx });
    };
    for i in 0..n {
        if !used[i] && prev[i] < 0 {
            walk(i, &mut used, &mut runs);
        }
    }
    for i in 0..n {
        if !used[i] {
            walk(i, &mut used, &mut runs);
        }
    }
    runs
}

/// The inside outline of a room as a closed run, anticlockwise so the room is on the left.
pub fn loop_run(poly: &[[f64; 2]], z: f64) -> Run {
    let mut p: Vec<[f64; 2]> = poly.iter().map(|q| [q[0], q[1]]).collect();
    if loop_area(&p) < 0.0 {
        p.reverse();
    }
    Run { pts: p.iter().map(|q| [q[0], q[1], z]).collect(), closed: true, segs: Vec::new() }
}

/// Where the openings of the host walls reach into the height band [z0, z1] of the trim: the two plan points of the
/// opening's width on the face the trim stands on.
pub fn gaps_for(
    walls: &[SweepWall],
    openings: &[Opening],
    z0: f64,
    z1: f64,
    face_of: &dyn Fn(&str) -> Option<String>,
    kinds: &[&str],
    hosts: Option<&HashSet<String>>,
) -> Vec<[[f64; 2]; 2]> {
    let mut out = Vec::new();
    for o in openings {
        if !kinds.contains(&o.kind.as_str()) {
            continue;
        }
        if let Some(h) = hosts {
            if !h.contains(&o.wall_guid) {
                continue;
            }
        }
        let Some(w) = walls.iter().find(|x| x.guid == o.wall_guid) else { continue };
        if w.bulge != 0.0 {
            continue;
        }
        if !(o.sill < z1 && o.sill + o.height > z0) {
            continue;
        }
        let Some(side) = face_of(&o.wall_guid).filter(|s| !s.is_empty()) else { continue };
        let e = unit(sub(w.b, w.a));
        let n = left(e);
        let sg = if side == "R" { -1.0 } else { 1.0 };
        let at = |s: f64| {
            [
                w.a[0] + e[0] * s + n[0] * sg * w.t / 2.0,
                w.a[1] + e[1] * s + n[1] * sg * w.t / 2.0,
            ]
        };
        out.push([at(o.offset), at(o.offset + o.width)]);
    }
    out
}

// ---- runs by arclength
fn seg_lens(pts: &[[f64; 3]], closed: bool) -> Vec<f64> {
    let mut l = Vec::new();
    let n = if closed { pts.len() } else { pts.len().saturating_sub(1) };
    if pts.is_empty() {
        return l;
    }
    for i in 0..n {
        let (Some(a), Some(b)) = (pts.get(i), pts.get((i + 1) % pts.len())) else { continue };
        l.push(hypot3(b[0] - a[0], b[1] - a[1], b[2] - a[2]));
    }
    l
}

/// `runLength(pieces)`: the length along the paths in mm.
pub fn run_length(pieces: &[Run]) -> f64 {
    pieces.iter().map(|p| seg_lens(&p.pts, p.closed).into_iter().sum::<f64>()).sum()
}

/// Arclength (from the first point) of the point on the run nearest to `q`, and how far `q` is from it.
fn project(run: &Run, q: [f64; 2]) -> (f64, f64) {
    let n = if run.closed { run.pts.len() } else { run.pts.len().saturating_sub(1) };
    let mut acc = 0.0;
    let mut best = (0.0, f64::INFINITY);
    if run.pts.is_empty() {
        return best;
    }
    for i in 0..n {
        let (Some(a), Some(b)) = (run.pts.get(i), run.pts.get((i + 1) % run.pts.len())) else { continue };
        let ab = [b[0] - a[0], b[1] - a[1]];
        let l2 = dot(ab, ab);
        let l = hypot3(ab[0], ab[1], b[2] - a[2]);
        let t = if l2 > 0.0 { (dot(sub(q, [a[0], a[1]]), ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let d = len(sub(q, [a[0] + ab[0] * t, a[1] + ab[1] * t]));
        if d < best.1 {
            best = (acc + l * t, d);
        }
        acc += l;
    }
    best
}

fn point_at(run: &Run, s: f64) -> ([f64; 3], usize) {
    let l = seg_lens(&run.pts, run.closed);
    let mut acc = 0.0;
    if run.pts.is_empty() {
        return ([0.0, 0.0, 0.0], 0);
    }
    for (i, &li) in l.iter().enumerate() {
        if s <= acc + li + 1e-9 || i == l.len().saturating_sub(1) {
            let (Some(a), Some(b)) = (run.pts.get(i), run.pts.get((i + 1) % run.pts.len())) else {
                return ([0.0, 0.0, 0.0], 0);
            };
            let t = if li > 0.0 { ((s - acc) / li).clamp(0.0, 1.0) } else { 0.0 };
            return (
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t],
                i,
            );
        }
        acc += li;
    }
    (run.pts.first().copied().unwrap_or([0.0, 0.0, 0.0]), 0)
}

/// The run between arclengths `s0 < s1` as an open polyline.
fn slice(run: &Run, s0: f64, s1: f64) -> Vec<[f64; 3]> {
    let l = seg_lens(&run.pts, run.closed);
    let mut out: Vec<[f64; 3]> = vec![point_at(run, s0).0];
    let mut acc = 0.0;
    for (i, &li) in l.iter().enumerate() {
        acc += li;
        if acc > s0 + 1e-6 && acc < s1 - 1e-6 {
            if let Some(&p) = run.pts.get((i + 1) % run.pts.len()) {
                out.push(p);
            }
        }
    }
    out.push(point_at(run, s1).0);
    let mut clean: Vec<[f64; 3]> = Vec::new();
    for (i, p) in out.iter().enumerate() {
        if i == 0 || (p[0] - out[i - 1][0]).hypot(p[1] - out[i - 1][1]) > 1e-6 {
            clean.push(*p);
        }
    }
    clean
}

/// The run with its gaps taken out. `gaps`: plan point pairs; a gap not within `reach` of the run is not on it.
pub fn cut_run(run: &Run, gaps: &[[[f64; 2]; 2]], min_piece: f64, reach: f64) -> Vec<Run> {
    let total: f64 = seg_lens(&run.pts, run.closed).into_iter().sum();
    let mut iv: Vec<[f64; 2]> = Vec::new();
    for gap in gaps {
        let (a, b) = (project(run, gap[0]), project(run, gap[1]));
        if a.1 > reach || b.1 > reach {
            continue;
        }
        let mut s0 = a.0.min(b.0);
        let mut s1 = a.0.max(b.0);
        if run.closed && s1 - s0 > total / 2.0 {
            let t0 = s1;
            s1 = s0 + total;
            s0 = t0;
        }
        if s1 - s0 > 1.0 {
            iv.push([s0, s1]);
        }
    }
    if iv.is_empty() {
        return vec![run.clone()];
    }
    iv.sort_by(|x, y| x[0].partial_cmp(&y[0]).unwrap_or(std::cmp::Ordering::Equal));
    let mut list: Vec<[f64; 2]> = Vec::new();
    for x in iv {
        if let Some(l) = list.last_mut() {
            if x[0] <= l[1] + 1e-6 {
                l[1] = l[1].max(x[1]);
                continue;
            }
        }
        list.push(x);
    }
    let mut r = run.clone();
    if run.closed {
        let g = list.first().map_or(0.0, |x| x[1]) % total;
        let l = seg_lens(&run.pts, true);
        let first = point_at(run, g).0;
        let mut after: Vec<[f64; 3]> = Vec::new();
        let mut before: Vec<[f64; 3]> = Vec::new();
        let mut acc = 0.0;
        for (i, &li) in l.iter().enumerate() {
            acc += li;
            if let Some(&v) = run.pts.get((i + 1) % run.pts.len()) {
                if acc > g + 1e-6 {
                    after.push(v);
                } else {
                    before.push(v);
                }
            }
        }
        let mut all: Vec<[f64; 3]> = vec![first];
        all.extend(after);
        all.extend(before);
        let mut clean: Vec<[f64; 3]> = Vec::new();
        for (i, p) in all.iter().enumerate() {
            if i == 0 || (p[0] - all[i - 1][0]).hypot(p[1] - all[i - 1][1]) > 1e-6 {
                clean.push(*p);
            }
        }
        clean.push(first);
        r = Run { pts: clean, closed: false, segs: run.segs.clone() };
        let sh = list.first().map_or(0.0, |x| x[1]);
        let mut shifted: Vec<[f64; 2]> = list
            .iter()
            .map(|[s0, s1]| {
                let mut a = s0 - sh;
                let mut b = s1 - sh;
                if a < -1e-9 {
                    a += total;
                    b += total;
                }
                [a, b.min(total)]
            })
            .collect();
        shifted.sort_by(|x, y| x[0].partial_cmp(&y[0]).unwrap_or(std::cmp::Ordering::Equal));
        list = shifted;
    }
    let l2: f64 = seg_lens(&r.pts, false).into_iter().sum();
    let mut pieces: Vec<Run> = Vec::new();
    let mut cur = 0.0;
    for &[s0, s1] in &list {
        if s0 - cur >= min_piece {
            pieces.push(Run { pts: slice(&r, cur, s0), closed: false, segs: Vec::new() });
        }
        cur = cur.max(s1);
    }
    if l2 - cur >= min_piece {
        pieces.push(Run { pts: slice(&r, cur, l2), closed: false, segs: Vec::new() });
    }
    pieces
}

// ---- the solid
/// Out directions (unit, plan) at each vertex of a piece, and the scale that keeps the profile's depth true across a
/// mitre.
fn frames(piece: &Run) -> Vec<[f64; 2]> {
    let pts = &piece.pts;
    let n = pts.len();
    let closed = piece.closed;
    if n == 0 {
        return Vec::new();
    }
    let seg_n = |i: usize| -> [f64; 2] {
        let Some(a) = pts.get(i) else { return [1.0, 0.0] };
        let Some(b) = pts.get((i + 1) % n) else { return [1.0, 0.0] };
        left(unit([b[0] - a[0], b[1] - a[1]]))
    };
    let m = if closed { n } else { n.saturating_sub(1) };
    let mut nor: Vec<[f64; 2]> = Vec::new();
    for i in 0..m {
        nor.push(seg_n(i));
    }
    pts.iter()
        .enumerate()
        .map(|(i, _)| {
            if m == 0 || nor.is_empty() {
                return [0.0, 0.0];
            }
            let n1 = if i == 0 && !closed { nor[0] } else { nor[(i + m - 1) % m] };
            let n2 = if i == n - 1 && !closed { nor[m - 1] } else { nor[i % m] };
            let k = 1.0 + dot(n1, n2);
            let f = if k < 0.12 { 1.0 / 0.12 } else { 1.0 / k };
            [(n1[0] + n2[0]) * f, (n1[1] + n2[1]) * f]
        })
        .collect()
}

/// The swept solid: its points and outward triangles, path length (mm) and volume (mm³), and how many pieces.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SweepMesh {
    pub points: Vec<[f64; 3]>,
    pub tris: Vec<[usize; 3]>,
    pub length: f64,
    pub volume: f64,
    pub boxes: usize,
}

/// `sweepMesh(profile, pieces, { up, out, flip })`.
pub fn sweep_mesh(profile: &Profile, pieces: &[Run], up: f64, out: f64, flip: bool) -> SweepMesh {
    let sg = if flip { -1.0 } else { 1.0 };
    let ins = profile.insert;
    let mut uv: Vec<Vec<[f64; 2]>> = Vec::new();
    for (i, l) in profile.loops.iter().enumerate() {
        let mut r: Vec<[f64; 2]> = flatten_loop(l, 10.0)
            .into_iter()
            .map(|q| [sg * (q[0] - ins[0]) + out, q[1] - ins[1] + up])
            .collect();
        let a = loop_area(&r);
        if (i == 0 && a < 0.0) || (i > 0 && a > 0.0) {
            r.reverse();
        }
        uv.push(r);
    }
    let flat: Vec<[f64; 2]> = uv.iter().flat_map(|r| r.iter().copied()).collect();
    let cap = triangulate(&uv);
    let map: Vec<isize> = cap
        .points
        .iter()
        .map(|q| {
            flat.iter()
                .position(|f| (f[0] - q[0]).abs() < 1e-9 && (f[1] - q[1]).abs() < 1e-9)
                .map_or(-1, |i| i as isize)
        })
        .collect();
    let per = flat.len();
    let mut points: Vec<[f64; 3]> = Vec::new();
    let mut tris: Vec<[usize; 3]> = Vec::new();
    let mut length = 0.0;
    for piece in pieces {
        if piece.pts.len() < 2 {
            continue;
        }
        let f = frames(piece);
        let n = piece.pts.len();
        let last = if piece.closed { n } else { n.saturating_sub(1) };
        let base = points.len();
        for (i, p) in piece.pts.iter().enumerate() {
            let fi = f.get(i).copied().unwrap_or([0.0, 0.0]);
            for q in &flat {
                points.push([p[0] + fi[0] * q[0], p[1] + fi[1] * q[0], p[2] + q[1]]);
            }
        }
        length += seg_lens(&piece.pts, piece.closed).into_iter().sum::<f64>();
        for i in 0..last {
            let j = (i + 1) % n;
            let mut off = 0usize;
            for r in &uv {
                for k in 0..r.len() {
                    let k2 = (k + 1) % r.len();
                    let a = base + i * per + off + k;
                    let b = base + i * per + off + k2;
                    let c = base + j * per + off + k2;
                    let d = base + j * per + off + k;
                    tris.push([a, b, c]);
                    tris.push([a, c, d]);
                }
                off += r.len();
            }
        }
        if !piece.closed {
            for t in &cap.tris {
                let (Some(&t0), Some(&t1), Some(&t2)) = (t.first(), t.get(1), t.get(2)) else { continue };
                let (Some(&m0), Some(&m1), Some(&m2)) = (map.get(t0), map.get(t1), map.get(t2)) else { continue };
                if m0 < 0 || m1 < 0 || m2 < 0 {
                    continue;
                }
                let (m0, m1, m2) = (m0 as usize, m1 as usize, m2 as usize);
                tris.push([base + m0, base + m2, base + m1]);
                let tail = base + (n - 1) * per;
                tris.push([tail + m0, tail + m1, tail + m2]);
            }
        }
    }
    // a closed mesh wound outward has a positive signed volume; turn it over if the whole thing came out the other way
    let mut vol = 0.0;
    for t in &tris {
        let (Some(a), Some(b), Some(c)) = (points.get(t[0]), points.get(t[1]), points.get(t[2])) else { continue };
        vol += (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
    }
    if vol < 0.0 {
        for t in &mut tris {
            t.swap(1, 2);
        }
        vol = -vol;
    }
    SweepMesh { points, tris, length, volume: vol, boxes: pieces.len() }
}

/// A swept width's plan outline: a closed piece gives its outer and inner loops, an open piece its closed polygon.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanOutline {
    pub closed: bool,
    pub poly: Option<Vec<[f64; 2]>>,
    pub outer: Option<Vec<[f64; 2]>>,
    pub inner: Option<Vec<[f64; 2]>>,
}

/// `planOutlines(profile, pieces, { up, out, flip })`: one outline per piece.
pub fn plan_outlines(profile: &Profile, pieces: &[Run], out: f64, flip: bool) -> Vec<PlanOutline> {
    let rings: Vec<Vec<[f64; 2]>> = profile.loops.iter().map(|l| flatten_loop(l, 10.0)).collect();
    let ins = profile.insert;
    let sg = if flip { -1.0 } else { 1.0 };
    let mut u0 = f64::INFINITY;
    let mut u1 = f64::NEG_INFINITY;
    for q in rings.iter().flatten() {
        let u = sg * (q[0] - ins[0]) + out;
        u0 = u0.min(u);
        u1 = u1.max(u);
    }
    pieces
        .iter()
        .filter(|p| p.pts.len() > 1)
        .map(|piece| {
            let f = frames(piece);
            let edge = |u: f64| -> Vec<[f64; 2]> {
                piece
                    .pts
                    .iter()
                    .enumerate()
                    .map(|(i, p)| {
                        let fi = f.get(i).copied().unwrap_or([0.0, 0.0]);
                        [p[0] + fi[0] * u, p[1] + fi[1] * u]
                    })
                    .collect()
            };
            if piece.closed {
                PlanOutline { closed: true, poly: None, outer: Some(edge(u1)), inner: Some(edge(u0)) }
            } else {
                let mut poly = edge(u0);
                let mut hi = edge(u1);
                hi.reverse();
                poly.extend(hi);
                PlanOutline { closed: false, poly: Some(poly), outer: None, inner: None }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arch_profiles::starting_profiles;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }
    fn w(guid: &str, a: [f64; 2], b: [f64; 2], t: f64) -> SweepWall {
        SweepWall { guid: guid.into(), a, b, t, bulge: 0.0, base_offset: 0.0, height: 3000.0 }
    }

    #[test]
    fn sweeps_wall_faces_chain_gaps_and_cuts() {
        // Node oracle values from app/sweeps.js (2026-12-20).
        let wall = w("w1", [0.0, 0.0], [1000.0, 0.0], 200.0);
        let l = wall_face(&wall, "L");
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].a, l[0].b, l[0].wall.as_deref(), l[0].from, l[0].dir, l[0].z0, l[0].top), ([0.0, 100.0], [1000.0, 100.0], Some("w1"), 0.0, 1.0, 0.0, 3000.0));
        let r = wall_face(&wall, "R");
        assert_eq!((r[0].a, r[0].b, r[0].from, r[0].dir), ([1000.0, -100.0], [0.0, -100.0], 1000.0, -1.0));
        let curved = SweepWall { guid: "cw".into(), a: [0.0, 0.0], b: [1000.0, 0.0], t: 200.0, bulge: 0.2, base_offset: 100.0, height: 2000.0 };
        let cw = wall_face(&curved, "L");
        assert_eq!(cw.len(), 5);
        assert_eq!((cw[0].z0, cw[0].top), (100.0, 2100.0));
        assert!(cw[0].wall.is_none());
        assert!(approx(cw[0].a[0], 31.060827794626796) && approx(cw[0].a[1], 95.05380043276831));
        assert!(approx(cw[0].b[0], 225.9953911137926) && approx(cw[0].b[1], 31.354833375054923));
        assert!(approx(cw[1].a[0], 210.66065559797397) && approx(cw[1].a[1], 35.056741747592724));
        assert!(approx(cw[2].a[0], 397.4609313716799) && approx(cw[2].b[0], 602.5390686283203));

        let walls = vec![
            w("s", [0.0, 0.0], [2000.0, 0.0], 200.0),
            w("e", [2000.0, 0.0], [2000.0, 1000.0], 200.0),
            w("n", [2000.0, 1000.0], [0.0, 1000.0], 200.0),
            w("w", [0.0, 1000.0], [0.0, 0.0], 200.0),
        ];
        let segs: Vec<Segment> = walls.iter().flat_map(|x| wall_face(x, "L")).collect();
        let runs = chain_segments(&segs, 1.05);
        assert_eq!(runs.len(), 1);
        assert!(runs[0].closed);
        assert_eq!(runs[0].segs, vec![0, 1, 2, 3]);
        assert_eq!(
            runs[0].pts,
            vec![[100.0, 100.0, 0.0], [1900.0, 100.0, 0.0], [1900.0, 900.0, 0.0], [100.0, 900.0, 0.0]]
        );
        // an open chain of two segments and a square chain.
        let segs_a = vec![
            Segment { a: [0.0, 0.0], b: [1000.0, 0.0], t: 200.0, wall: Some("a".into()), from: 0.0, dir: 1.0, z0: 0.0, top: 100.0 },
            Segment { a: [1000.0, 0.0], b: [1000.0, 500.0], t: 200.0, wall: Some("b".into()), from: 0.0, dir: 1.0, z0: 0.0, top: 100.0 },
        ];
        let co = chain_segments(&segs_a, 1.05);
        assert_eq!(co.len(), 1);
        assert!(!co[0].closed);
        assert_eq!(co[0].pts, vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0]]);
        let sq_segs = vec![
            Segment { a: [0.0, 0.0], b: [1000.0, 0.0], t: 200.0, wall: Some("a".into()), from: 0.0, dir: 1.0, z0: 0.0, top: 100.0 },
            Segment { a: [1000.0, 0.0], b: [1000.0, 1000.0], t: 200.0, wall: Some("b".into()), from: 0.0, dir: 1.0, z0: 0.0, top: 100.0 },
            Segment { a: [1000.0, 1000.0], b: [0.0, 1000.0], t: 200.0, wall: Some("c".into()), from: 0.0, dir: 1.0, z0: 0.0, top: 100.0 },
            Segment { a: [0.0, 1000.0], b: [0.0, 0.0], t: 200.0, wall: Some("d".into()), from: 0.0, dir: 1.0, z0: 0.0, top: 100.0 },
        ];
        let csq = chain_segments(&sq_segs, 1.05);
        assert!(csq[0].closed);
        assert_eq!(csq[0].pts, vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0], [0.0, 1000.0, 0.0]]);

        let lr = loop_run(&[[0.0, 0.0], [0.0, 1000.0], [2000.0, 1000.0], [2000.0, 0.0]], 50.0);
        assert!(lr.closed);
        assert_eq!(lr.pts, vec![[2000.0, 0.0, 50.0], [2000.0, 1000.0, 50.0], [0.0, 1000.0, 50.0], [0.0, 0.0, 50.0]]);

        let openings = vec![
            Opening { kind: "door".into(), wall_guid: "s".into(), offset: 200.0, width: 900.0, sill: 0.0, height: 2100.0 },
            Opening { kind: "window".into(), wall_guid: "n".into(), offset: 500.0, width: 1000.0, sill: 1000.0, height: 1200.0 },
            Opening { kind: "door".into(), wall_guid: "e".into(), offset: 100.0, width: 800.0, sill: 0.0, height: 2100.0 },
        ];
        let face_of = |g: &str| if g == "w" { None } else { Some("L".to_string()) };
        let gaps = gaps_for(&walls, &openings, 0.0, 150.0, &face_of, &["door", "window"], None);
        assert_eq!(gaps, vec![[[200.0, 100.0], [1100.0, 100.0]], [[1900.0, 100.0], [1900.0, 900.0]]]);

        let open = Run { pts: vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [2000.0, 0.0, 0.0]], closed: false, segs: Vec::new() };
        assert_eq!(run_length(std::slice::from_ref(&open)), 2000.0);
        // gaps at 100 mm off the line are beyond the default reach of 40: nothing cut.
        assert_eq!(cut_run(&open, &[[[200.0, -100.0], [1100.0, -100.0]]], 20.0, 40.0).len(), 1);
        let c1 = cut_run(&open, &[[[200.0, 0.0], [1100.0, 0.0]]], 20.0, 40.0);
        assert_eq!(c1.len(), 2);
        assert_eq!(c1[0].pts, vec![[0.0, 0.0, 0.0], [200.0, 0.0, 0.0]]);
        assert_eq!(c1[1].pts, vec![[1100.0, 0.0, 0.0], [2000.0, 0.0, 0.0]]);
        let cm = cut_run(&open, &[[[200.0, 0.0], [400.0, 0.0]], [[1500.0, 0.0], [1800.0, 0.0]], [[1990.0, 0.0], [2100.0, 0.0]]], 20.0, 40.0);
        assert_eq!(cm.len(), 3);
        assert_eq!(cm[1].pts, vec![[400.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1500.0, 0.0, 0.0]]);
        assert_eq!(cm[2].pts, vec![[1800.0, 0.0, 0.0], [2000.0, 0.0, 0.0]]);
        let lp = Run { pts: vec![[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [2000.0, 1000.0, 0.0], [0.0, 1000.0, 0.0]], closed: true, segs: Vec::new() };
        let cc = cut_run(&lp, &[[[200.0, 0.0], [1100.0, 0.0]]], 20.0, 40.0);
        assert_eq!(cc.len(), 1);
        assert!(!cc[0].closed);
        assert_eq!(
            cc[0].pts,
            vec![[1100.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [2000.0, 1000.0, 0.0], [0.0, 1000.0, 0.0], [0.0, 0.0, 0.0], [200.0, 0.0, 0.0]]
        );
        let cc2 = cut_run(&lp, &[[[200.0, 0.0], [400.0, 0.0]], [[1000.0, 0.0], [1200.0, 0.0]]], 20.0, 40.0);
        assert_eq!(cc2.len(), 2);
        assert_eq!(cc2[0].pts, vec![[400.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        assert_eq!(cc2[1].pts.first().copied(), Some([1200.0, 0.0, 0.0]));
        assert_eq!(cc2[1].pts.last().copied(), Some([200.0, 0.0, 0.0]));
    }

    #[test]
    fn sweeps_mesh_and_plan_outlines() {
        // Node oracle values from app/sweeps.js (2026-12-20).
        let prof = &starting_profiles()[0];
        let piece = Run { pts: vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]], closed: false, segs: Vec::new() };
        let m = sweep_mesh(prof, std::slice::from_ref(&piece), 0.0, 0.0, false);
        assert_eq!((m.points.len(), m.tris.len(), m.boxes), (8, 12, 1));
        assert_eq!(m.length, 1000.0);
        assert_eq!(m.volume, 1500000.0);
        assert_eq!(m.points[0], [0.0, 0.0, 0.0]);
        assert_eq!(m.points[3], [0.0, 0.0, 100.0]);

        let closed = Run { pts: vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0], [0.0, 500.0, 0.0]], closed: true, segs: Vec::new() };
        let m2 = sweep_mesh(prof, std::slice::from_ref(&closed), 10.0, 5.0, true);
        assert_eq!((m2.points.len(), m2.tris.len(), m2.boxes), (16, 32, 1));
        assert_eq!(m2.length, 3000.0);
        assert!((m2.volume - 4530000.000000004).abs() < 1e-6);

        let po = plan_outlines(prof, std::slice::from_ref(&piece), 0.0, false);
        assert_eq!(po.len(), 1);
        assert!(!po[0].closed);
        assert_eq!(po[0].poly, Some(vec![[0.0, 0.0], [1000.0, 0.0], [1000.0, 15.0], [0.0, 15.0]]));
        let tri = Run { pts: vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0]], closed: true, segs: Vec::new() };
        let poc = plan_outlines(prof, std::slice::from_ref(&tri), 0.0, false);
        assert!(poc[0].closed);
        let outer = poc[0].outer.clone().unwrap_or_default();
        let inner = poc[0].inner.clone().unwrap_or_default();
        assert!((outer[0][0] - 55.90169943749475).abs() < 1e-6 && (outer[0][1] - 13.196601125010519).abs() < 1e-6);
        assert_eq!(outer[1], [985.0, 15.0]);
        assert_eq!(inner, vec![[0.0, 0.0], [1000.0, 0.0], [1000.0, 500.0]]);
    }
}
