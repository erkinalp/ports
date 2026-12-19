//! `pickpath.js` — pick a PDF's own linework and measure the whole connected path (TakeoffCraft 0.8 SU.880). Works on
//! a [`SnapIndex`] (the page's vector segments in PDF user units):
//! `candidates_at` (the paths near the pointer, nearest first), `chain_from` (the seed and everything joined to it end
//! to end within the gap), `loops_around` (closed paths with the point inside, smallest first), `trim_last`,
//! `path_points`, `path_length`, `path_area` and `step_gap`.
//!
//! A [`Path`]'s segments run in order; `rev` says the segment is walked from its second end to its first; `gap` is the
//! hole bridged between it and the one before (0 = they touch). At a junction the way that bends least is followed; a
//! segment is never used twice.

use crate::geom::{P, point_in_polygon};
use crate::snap::SnapIndex;
use cc_m3d::js::hypot2;
use std::collections::HashSet;

pub const MAX_PATH_SEGS: usize = 20000;
pub const GAP_MIN: f64 = 0.05;
pub const GAP_MAX: f64 = 60.0;
pub const GAP_DEFAULT: f64 = 1.5;

/// One segment of a path, in walk order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathSeg {
    pub s: usize,
    pub rev: bool,
    pub gap: f64,
}

/// A hole bridged between two segments.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathGap {
    pub x: f64,
    pub y: f64,
    pub d: f64,
}

/// A path as the functions return it.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    pub seed: usize,
    pub segs: Vec<PathSeg>,
    pub closed: bool,
    pub gaps: Vec<PathGap>,
    pub close_gap: f64,
    pub gap: f64,
}

fn ends(idx: &SnapIndex, s: usize, rev: bool) -> (f64, f64, f64, f64) {
    let (x1, y1, x2, y2) = idx.seg_at(s);
    if rev { (x2, y2, x1, y1) } else { (x1, y1, x2, y2) }
}

fn angle_of(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    crate::jsmath::atan2(by - ay, bx - ax)
}

fn turn(a: f64, b: f64) -> f64 {
    let mut d = (a - b).abs() % (2.0 * core::f64::consts::PI);
    if d > core::f64::consts::PI {
        d = 2.0 * core::f64::consts::PI - d;
    }
    d
}

/// The next segment from (x, y) heading `dir`: the unused one with an end within `gap`, bending least.
fn next_from(idx: &SnapIndex, used: &HashSet<usize>, x: f64, y: f64, dir: f64, gap: f64) -> Option<(usize, bool, f64, f64)> {
    let mut best: Option<(usize, bool, f64, f64)> = None;
    for s in idx.near(x, y, gap) {
        if used.contains(&s) {
            continue;
        }
        for rev in [false, true] {
            let (ax, ay, bx, by) = ends(idx, s, rev);
            let d = hypot2(ax - x, ay - y);
            if d > gap {
                continue;
            }
            let t = turn(dir, angle_of(ax, ay, bx, by));
            // a clean junction beats a gap; among equals the smaller bend wins
            let score = t + if d > 1e-9 { 0.01 } else { 0.0 };
            if best.is_none_or(|b| score < b.3) {
                best = Some((s, rev, d, score));
            }
        }
    }
    best
}

fn extend(idx: &SnapIndex, used: &mut HashSet<usize>, tail: PathSeg, gap: f64, out: &mut Vec<PathSeg>, limit: usize) {
    let mut tail = tail;
    loop {
        if out.len() >= limit {
            return;
        }
        let (ax, ay, bx, by) = ends(idx, tail.s, tail.rev);
        let nx = next_from(idx, used, bx, by, angle_of(ax, ay, bx, by), gap);
        let Some((s, rev, d, _)) = nx else { return };
        used.insert(s);
        let e = PathSeg { s, rev, gap: if d > 1e-9 { d } else { 0.0 } };
        out.push(e);
        tail = e;
    }
}

/// The path through `seed`, grown both ways until it ends, closes or meets a segment already used.
pub fn chain_from(idx: &SnapIndex, seed: usize, gap: f64) -> Path {
    let gap = gap.max(GAP_MIN).min(GAP_MAX);
    let mut used: HashSet<usize> = HashSet::new();
    used.insert(seed);
    let mut fwd: Vec<PathSeg> = Vec::new();
    extend(idx, &mut used, PathSeg { s: seed, rev: false, gap: 0.0 }, gap, &mut fwd, MAX_PATH_SEGS);
    let mut back: Vec<PathSeg> = Vec::new();
    extend(idx, &mut used, PathSeg { s: seed, rev: true, gap: 0.0 }, gap, &mut back, MAX_PATH_SEGS.saturating_sub(fwd.len()));
    let mut segs: Vec<PathSeg> = Vec::new();
    for e in back.iter().rev() {
        segs.push(PathSeg { s: e.s, rev: !e.rev, gap: 0.0 });
    }
    segs.push(PathSeg { s: seed, rev: false, gap: 0.0 });
    segs.extend(fwd.iter().copied());
    // gaps belong to the join they sit in: recompute from the geometry, which is the same either way
    for i in 1..segs.len() {
        let (_, _, px, py) = ends(idx, segs[i.saturating_sub(1)].s, segs[i.saturating_sub(1)].rev);
        let (qx, qy, _, _) = ends(idx, segs[i].s, segs[i].rev);
        let d = hypot2(qx - px, qy - py);
        segs[i].gap = if d > 1e-9 { d } else { 0.0 };
    }
    finish(Path { seed, segs, closed: false, gaps: Vec::new(), close_gap: 0.0, gap }, idx, gap)
}

fn finish(mut path: Path, idx: &SnapIndex, gap: f64) -> Path {
    path.gaps = Vec::new();
    for i in 1..path.segs.len() {
        if path.segs[i].gap > 0.0 {
            let (_, _, px, py) = ends(idx, path.segs[i.saturating_sub(1)].s, path.segs[i.saturating_sub(1)].rev);
            let (qx, qy, _, _) = ends(idx, path.segs[i].s, path.segs[i].rev);
            path.gaps.push(PathGap { x: (px + qx) / 2.0, y: (py + qy) / 2.0, d: path.segs[i].gap });
        }
    }
    path.closed = false;
    if path.segs.len() >= 3 {
        let first = path.segs.first().copied();
        let last = path.segs.last().copied();
        if let (Some(f), Some(l)) = (first, last) {
            let (hx, hy, _, _) = ends(idx, f.s, f.rev);
            let (_, _, tx, ty) = ends(idx, l.s, l.rev);
            let d = hypot2(hx - tx, hy - ty);
            if d <= gap {
                path.closed = true;
                path.close_gap = if d > 1e-9 { d } else { 0.0 };
                if path.close_gap > 0.0 {
                    path.gaps.push(PathGap { x: (hx + tx) / 2.0, y: (hy + ty) / 2.0, d: path.close_gap });
                }
            }
        }
    }
    path.gap = gap;
    path
}

/// The path without its last segment (Backspace / undo per segment). None when nothing is left.
pub fn trim_last(path: &Path, idx: &SnapIndex) -> Option<Path> {
    if path.segs.len() <= 1 {
        return None;
    }
    let mut segs = path.segs.clone();
    segs.pop();
    Some(finish(Path { seed: path.seed, segs, closed: false, gaps: Vec::new(), close_gap: 0.0, gap: path.gap }, idx, path.gap))
}

/// The vertices of a path in order (a closed path does not repeat its first point).
pub fn path_points(path: &Path, idx: &SnapIndex) -> Vec<P> {
    let mut pts: Vec<P> = Vec::new();
    let add = |pts: &mut Vec<P>, x: f64, y: f64| {
        if let Some(q) = pts.last() {
            if hypot2(q.x - x, q.y - y) <= 1e-9 {
                return;
            }
        }
        pts.push(P::new(x, y));
    };
    for e in &path.segs {
        let (ax, ay, bx, by) = ends(idx, e.s, e.rev);
        add(&mut pts, ax, ay);
        add(&mut pts, bx, by);
    }
    if path.closed && pts.len() > 1 {
        let first = pts.first().copied();
        let last = pts.last().copied();
        if let (Some(a), Some(b)) = (first, last)
            && hypot2(a.x - b.x, a.y - b.y) <= path.gap
        {
            pts.pop();
        }
    }
    pts
}

/// Length of the path in user units, bridged gaps included (the straight hop across each).
pub fn path_length(path: &Path, idx: &SnapIndex) -> f64 {
    let pts = path_points(path, idx);
    let mut l = 0.0;
    for i in 1..pts.len() {
        let (a, b) = (pts[i.saturating_sub(1)], pts[i]);
        l += hypot2(b.x - a.x, b.y - a.y);
    }
    if path.closed && pts.len() > 2 {
        let (a, b) = (pts[0], pts[pts.len().saturating_sub(1)]);
        l += hypot2(a.x - b.x, a.y - b.y);
    }
    l
}

/// Area of the closed path's outline in user units squared (shoelace), 0 when it is open.
pub fn path_area(path: &Path, idx: &SnapIndex) -> f64 {
    if !path.closed {
        return 0.0;
    }
    let pts = path_points(path, idx);
    let mut a = 0.0;
    for i in 0..pts.len() {
        let p = pts[i];
        let q = pts[(i + 1) % pts.len()];
        a += p.x * q.y - q.x * p.y;
    }
    a.abs() / 2.0
}

fn dist_to_seg(p: P, idx: &SnapIndex, s: usize) -> f64 {
    let (ax, ay, bx, by) = idx.seg_at(s);
    let dx = bx - ax;
    let dy = by - ay;
    let l = dx * dx + dy * dy;
    let t = if l != 0.0 { (((p.x - ax) * dx + (p.y - ay) * dy) / l).max(0.0).min(1.0) } else { 0.0 };
    hypot2(ax + dx * t - p.x, ay + dy * t - p.y)
}

/// The paths of the lines within `pick_tol` of p, nearest first; two segments of one path give one candidate.
pub fn candidates_at(idx: &SnapIndex, p: P, pick_tol: f64, gap: f64, limit: usize) -> Vec<Path> {
    let mut near: Vec<(usize, f64)> =
        idx.near(p.x, p.y, pick_tol).into_iter().map(|s| (s, dist_to_seg(p, idx, s))).filter(|(_, d)| *d <= pick_tol).collect();
    near.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(core::cmp::Ordering::Equal));
    let mut out: Vec<Path> = Vec::new();
    let mut taken: HashSet<usize> = HashSet::new();
    for (s, _) in near {
        if taken.contains(&s) {
            continue;
        }
        let path = chain_from(idx, s, gap);
        for e in &path.segs {
            taken.insert(e.s);
        }
        out.push(path);
        if out.len() >= limit {
            break;
        }
    }
    out
}

/// True when p is inside the polygon (even-odd).
pub fn inside(pts: &[P], p: P) -> bool {
    point_in_polygon(&p, pts)
}

/// Closed paths that have p inside, smallest first. Looks along four rays from p and follows the segment each meets
/// first; a hit whose chain closes around p is a loop. Reads every segment once per click (never while hovering).
pub fn loops_around(idx: &SnapIndex, p: P, gap: f64, limit: usize) -> Vec<Path> {
    let mut hits: Vec<usize> = Vec::new();
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let mut along: Vec<(usize, f64)> = Vec::new();
        for s in 0..idx.len() {
            let (ax, ay, bx, by) = idx.seg_at(s);
            let (ex, ey) = (bx - ax, by - ay);
            let den = dx * ey - dy * ex;
            if den.abs() < 1e-12 {
                continue;
            }
            let t = ((ax - p.x) * ey - (ay - p.y) * ex) / den;
            let u = ((ax - p.x) * dy - (ay - p.y) * dx) / den;
            if t > 1e-9 && u >= -1e-9 && u <= 1.0 + 1e-9 {
                along.push((s, t));
            }
        }
        along.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(core::cmp::Ordering::Equal));
        for (s, _) in along.into_iter().take(12) {
            hits.push(s);
        }
    }
    let mut out: Vec<Path> = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    for s in hits {
        if seen.contains(&s) {
            continue;
        }
        let path = chain_from(idx, s, gap);
        for e in &path.segs {
            seen.insert(e.s);
        }
        if path.closed {
            let pts = path_points(&path, idx);
            if inside(&pts, p) {
                out.push(path);
            }
        }
    }
    out.sort_by(|a, b| path_area(a, idx).partial_cmp(&path_area(b, idx)).unwrap_or(core::cmp::Ordering::Equal));
    out.truncate(limit);
    out
}

/// Next gap when [ or ] is pressed (a third smaller / larger, kept in range).
pub fn step_gap(gap: f64, dir: f64) -> f64 {
    (if dir > 0.0 { gap * 1.5 } else { gap / 1.5 }).max(GAP_MIN).min(GAP_MAX)
}
