//! contour-smooth.js — smooth the traced contour lines of a surface without letting them cross (0.9.1, /suggest #1500):
//! each piece between two triangle-edge corners becomes a cubic Bézier with Catmull–Rom tangents, its handles kept
//! inside the piece's triangle and within `band × interval` of the contour's elevation.

use crate::geo::{P2, P3};
use crate::js::hypot;
use crate::tin::{Contour, Surface};

/// The smoothing levels: `none` is no smoothing, `light`/`strong` their handle length and band.
#[derive(Clone, Copy, Debug)]
pub struct Level {
    pub handle: f64,
    pub band: f64,
}
pub const LEVELS_LIGHT: Level = Level { handle: 1.0 / 6.0, band: 0.10 };
pub const LEVELS_STRONG: Level = Level { handle: 1.0 / 3.0, band: 0.25 };

const SHRINK: [f64; 6] = [1.0, 0.5, 0.25, 0.125, 0.0625, 0.0];
const INSIDE: f64 = 1e-9;
const TURN: f64 = std::f64::consts::PI / 22.0;
const MAX_SEG: f64 = 8.0;

/// `LEVELS[level]` → None for none / unknown.
pub fn level_of(level: &str) -> Option<Level> {
    match level {
        "light" => Some(LEVELS_LIGHT),
        "strong" => Some(LEVELS_STRONG),
        _ => None,
    }
}

fn tri_verts(s: &Surface, t: usize) -> [usize; 3] {
    [s.tris.g(3 * t), s.tris.g(3 * t + 1), s.tris.g(3 * t + 2)].map(|v| usize::try_from(v).unwrap_or(usize::MAX))
}

fn on_constrained(s: &Surface, p: P3) -> bool {
    for e in &s.constrained_edges {
        let (Some(&a), Some(&b)) = (e.first(), e.get(1)) else { continue };
        let (a, b) = (usize::try_from(a).unwrap_or(usize::MAX), usize::try_from(b).unwrap_or(usize::MAX));
        let (ax, ay) = (s.x.g(a) + s.ox, s.y.g(a) + s.oy);
        let (bx, by) = (s.x.g(b) + s.ox, s.y.g(b) + s.oy);
        let dx = bx - ax;
        let dy = by - ay;
        let l = dx * dx + dy * dy;
        let u = if l > 0.0 { (((p.x - ax) * dx + (p.y - ay) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
        if hypot(p.x - ax - dx * u, p.y - ay - dy * u) <= 1e-9 {
            return true;
        }
    }
    false
}

/// The triangle of a contour piece: the triangle that holds the piece's middle (the corners sit on its edges).
fn triangle_of_piece(s: &Surface, p0: P2, p1: P2) -> Option<usize> {
    let mx = (p0.x + p1.x) / 2.0 - s.ox;
    let my = (p0.y + p1.y) / 2.0 - s.oy;
    s.locate(mx, my, 1e-9).map(|l| l.t)
}

/// A test for one triangle: (x, y) inside it, and the plane there within `dz` of `level` (project coordinates).
fn bary_tester(s: &Surface, tri: usize, level: f64, dz: f64) -> impl Fn(f64, f64) -> bool + '_ {
    let [a, b, c] = tri_verts(s, tri);
    let (xa, ya, za) = (s.x.g(a) + s.ox, s.y.g(a) + s.oy, s.z.g(a));
    let (xb, yb, zb) = (s.x.g(b) + s.ox, s.y.g(b) + s.oy, s.z.g(b));
    let (xc, yc, zc) = (s.x.g(c) + s.ox, s.y.g(c) + s.oy, s.z.g(c));
    let d = (yb - yc) * (xa - xc) + (xc - xb) * (ya - yc);
    move |x: f64, y: f64| {
        if d == 0.0 {
            return false;
        }
        let w1 = ((yb - yc) * (x - xc) + (xc - xb) * (y - yc)) / d;
        let w2 = ((yc - ya) * (x - xc) + (xa - xc) * (y - yc)) / d;
        let w3 = 1.0 - w1 - w2;
        if !(w1 >= INSIDE && w2 >= INSIDE && w3 >= INSIDE) {
            return false;
        }
        (w1 * za + w2 * zb + w3 * zc - level).abs() <= dz
    }
}

fn handle(p: P2, dx: f64, dy: f64, len: f64, ok: impl Fn(f64, f64) -> bool) -> Option<P2> {
    for s in SHRINK {
        if s == 0.0 {
            return None;
        }
        let x = p.x + dx * len * s;
        let y = p.y + dy * len * s;
        if ok(x, y) {
            return Some(P2 { x, y });
        }
    }
    None
}

fn angle(ax: f64, ay: f64, bx: f64, by: f64, fx: f64, fy: f64) -> f64 {
    let (mut ax, mut ay) = (ax, ay);
    let (mut bx, mut by) = (bx, by);
    if ax == 0.0 && ay == 0.0 {
        ax = fx;
        ay = fy;
    }
    if bx == 0.0 && by == 0.0 {
        bx = fx;
        by = fy;
    }
    let la = hypot(ax, ay);
    let lb = hypot(bx, by);
    if !(la > 0.0) || !(lb > 0.0) {
        return 0.0;
    }
    (ax * by - ay * bx).atan2(ax * bx + ay * by).abs()
}

fn smooth_line(s: &Surface, c: &Contour, interval: f64, lv: Level) -> Contour {
    let mut v: Vec<P3> = c.pts.iter().map(|p| P3 { x: p.x - s.ox, y: p.y - s.oy, z: 0.0 }).collect();
    let same = |a: P3, b: P3| hypot(a.x - b.x, a.y - b.y) < 1e-9;
    let loop_line = c.closed && v.len() > 3 && matches!((v.first(), v.last()), (Some(a), Some(b)) if same(*a, *b));
    if loop_line {
        v.pop();
    }
    let n = v.len();
    if n < 3 {
        return c.clone();
    }
    let at = |i: isize| -> P3 {
        let ni = n.cast_signed();
        let idx = if loop_line { i.rem_euclid(ni).cast_unsigned() } else { i.clamp(0, ni - 1).cast_unsigned() };
        v.get(idx).copied().unwrap_or(P3 { x: 0.0, y: 0.0, z: 0.0 })
    };
    let hard: Vec<bool> = v.iter().map(|p| on_constrained(s, P3 { x: p.x + s.ox, y: p.y + s.oy, z: 0.0 })).collect();
    let mut tan: Vec<Option<(f64, f64)>> = vec![None; n];
    for i in 0..n {
        if !loop_line && (i == 0 || i == n - 1) {
            continue;
        }
        if hard.get(i).copied().unwrap_or(false) {
            continue;
        }
        let p = at(i.cast_signed());
        let a = at(i.cast_signed() - 1);
        let b = at(i.cast_signed() + 1);
        let (ux, uy) = (p.x - a.x, p.y - a.y);
        let (vx, vy) = (b.x - p.x, b.y - p.y);
        let du = hypot(ux, uy);
        let dv = hypot(vx, vy);
        if !(du > 0.0) || !(dv > 0.0) {
            continue;
        }
        let tx = (ux / du) * dv + (vx / dv) * du;
        let ty = (uy / du) * dv + (vy / dv) * du;
        let tl = hypot(tx, ty);
        if tl > 1e-12 * (du + dv)
            && let Some(slot) = tan.get_mut(i)
        {
            *slot = Some((tx / tl, ty / tl));
        }
    }
    let mut out: Vec<P2> = Vec::new();
    if let Some(p0) = v.first() {
        out.push(P2 { x: p0.x + s.ox, y: p0.y + s.oy });
    }
    let pieces = if loop_line { n } else { n.saturating_sub(1) };
    for i in 0..pieces {
        let p0 = at(i.cast_signed());
        let p1 = at((i + 1).cast_signed());
        let tri = triangle_of_piece(s, P2 { x: p0.x + s.ox, y: p0.y + s.oy }, P2 { x: p1.x + s.ox, y: p1.y + s.oy });
        let len = hypot(p1.x - p0.x, p1.y - p0.y);
        let mut c1: Option<P2> = None;
        let mut c2: Option<P2> = None;
        if let Some(tri) = tri.filter(|_| len > 0.0) {
            let ok = bary_tester(s, tri, c.z, lv.band * interval);
            if let Some((tx, ty)) = tan.get(i).copied().flatten() {
                c1 = handle(P2 { x: p0.x, y: p0.y }, tx, ty, lv.handle * len, |x, y| ok(x + s.ox, y + s.oy));
            }
            if let Some((tx, ty)) = tan.get((i + 1) % n).copied().flatten() {
                c2 = handle(P2 { x: p1.x, y: p1.y }, -tx, -ty, lv.handle * len, |x, y| ok(x + s.ox, y + s.oy));
            }
        }
        if c1.is_none() && c2.is_none() {
            out.push(P2 { x: p1.x + s.ox, y: p1.y + s.oy });
            continue;
        }
        let a = c1.unwrap_or(P2 { x: p0.x, y: p0.y });
        let b = c2.unwrap_or(P2 { x: p1.x, y: p1.y });
        let turn = angle(a.x - p0.x, a.y - p0.y, b.x - a.x, b.y - a.y, p1.x - p0.x, p1.y - p0.y)
            + angle(b.x - a.x, b.y - a.y, p1.x - b.x, p1.y - b.y, p1.x - p0.x, p1.y - p0.y);
        let seg = (turn / TURN).ceil().clamp(1.0, MAX_SEG);
        let segs = crate::js::usize_of(seg).unwrap_or(1).max(1);
        for k in 1..segs {
            let t = k as f64 / segs as f64;
            let m = 1.0 - t;
            let w0 = m * m * m;
            let w1 = 3.0 * m * m * t;
            let w2 = 3.0 * m * t * t;
            let w3 = t * t * t;
            out.push(P2 { x: w0 * p0.x + w1 * a.x + w2 * b.x + w3 * p1.x + s.ox, y: w0 * p0.y + w1 * a.y + w2 * b.y + w3 * p1.y + s.oy });
        }
        out.push(P2 { x: p1.x + s.ox, y: p1.y + s.oy });
    }
    Contour { z: c.z, pts: out, closed: c.closed }
}

/// `smoothContours(surface, interval, { level, base, maxLevels })`: the surface's own contours, smoothed.
pub fn smooth_contours(s: &Surface, interval: f64, level: &str, base: f64, max_levels: f64) -> Option<Vec<Contour>> {
    let Some(lv) = level_of(level) else { return s.contours(interval, base, max_levels) };
    let lines = s.contours(interval, base, max_levels)?;
    Some(lines.iter().map(|c| smooth_line(s, c, interval, lv)).collect())
}

#[allow(dead_code)]
fn _unused(p: P2) -> f64 {
    hypot(p.x, p.y)
}
