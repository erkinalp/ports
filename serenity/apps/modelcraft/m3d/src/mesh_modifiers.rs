//! mesh/modifiers.js (0.7 MD.3) — the geometry helpers of the modifier stack that do not need the mesh workspace:
//! noise3 (the hash lattice noise of Displace), latticeDisplace (a lattice cage's trivariate/bilinear/linear blend) and
//! curveFrames (frames along a curve by arc length for the Curve modifier). Ported from
//! `modelcraft-v0.14.0/app/mesh/modifiers.js`; the mesh-based applyMod/evaluate, decimateTris, nearestOnTris and the
//! BoxTree are open.

use std::collections::HashMap;

fn to_int32(v: f64) -> i32 {
    let m = v.trunc() % 4294967296.0;
    let m = if m < 0.0 { m + 4294967296.0 } else { m };
    (m as i64 as u32) as i32
}

fn hash3(x: i32, y: i32, z: i32, seed: i32) -> f64 {
    let mut h = to_int32(x as f64 * 374761393.0 + y as f64 * 668265263.0 + z as f64 * 1274126177.0 + seed as f64 * 1442695041.0);
    h = ((h ^ (h as u32 >> 13) as i32).wrapping_mul(1274126177)) as i32;
    let u = (h ^ ((h as u32 >> 16) as i32)) as u32;
    u as f64 / 4294967295.0
}

/// `noise3(x, y, z, seed)`: smooth value noise in −1…1 (the tricubic-free 3D hash lattice interpolation of modifiers.js).
pub fn noise3(x: f64, y: f64, z: f64, seed: i32) -> f64 {
    let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
    let (xf, yf, zf) = (x - xi, y - yi, z - zi);
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let (u, v, w) = (s(xf), s(yf), s(zf));
    let l = |a: f64, b: f64, t: f64| a + (b - a) * t;
    let c = |dx: i32, dy: i32, dz: i32| hash3(xi as i32 + dx, yi as i32 + dy, zi as i32 + dz, seed);
    let x00 = l(c(0, 0, 0), c(1, 0, 0), u);
    let x10 = l(c(0, 1, 0), c(1, 1, 0), u);
    let x01 = l(c(0, 0, 1), c(1, 0, 1), u);
    let x11 = l(c(0, 1, 1), c(1, 1, 1), u);
    2.0 * l(l(x00, x10, v), l(x01, x11, v), w) - 1.0
}

pub struct Lattice<'a> {
    pub res: [usize; 3],
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub disp: &'a HashMap<(i32, i32, i32), [f64; 3]>,
}

/// `latticeDisplace(p, cage)`: the displacement at p, blended over the cage (bilinear faces, linear edges, corner terms).
pub fn lattice_displace(p: [f64; 3], cage: &Lattice) -> [f64; 3] {
    let (nx, ny, nz) = (cage.res[0] as i32, cage.res[1] as i32, cage.res[2] as i32);
    let span = |a: f64, b: f64, x: f64| {
        let d = b - a;
        (x - a) / (if d == 0.0 { 1.0 } else { d })
    };
    let (u, v, w) = (span(cage.min[0], cage.max[0], p[0]), span(cage.min[1], cage.max[1], p[1]), span(cage.min[2], cage.max[2], p[2]));
    let d = |i: i32, j: i32, k: i32| -> [f64; 3] { cage.disp.get(&(i, j, k)).copied().unwrap_or([0.0; 3]) };
    let face = |fixed: i32, val: i32, s: f64, t: f64| -> [f64; 3] {
        let (na, nb) = if fixed == 0 {
            (ny, nz)
        } else if fixed == 1 {
            (nx, nz)
        } else {
            (nx, ny)
        };
        let a = (s * (na - 1) as f64).clamp(0.0, (na - 1) as f64);
        let b = (t * (nb - 1) as f64).clamp(0.0, (nb - 1) as f64);
        let a0 = (na - 2).min(a.floor() as i32);
        let b0 = (nb - 2).min(b.floor() as i32);
        let fa = a - a0.max(0) as f64;
        let fb = b - b0.max(0) as f64;
        let (aa0, bb0) = (a0.max(0), b0.max(0));
        let at = |x: i32, y: i32| -> [f64; 3] {
            if fixed == 0 {
                d(val, x, y)
            } else if fixed == 1 {
                d(x, val, y)
            } else {
                d(x, y, val)
            }
        };
        let cs = [
            (aa0, bb0, (1.0 - fa) * (1.0 - fb)),
            (aa0 + 1, bb0, fa * (1.0 - fb)),
            (aa0, bb0 + 1, (1.0 - fa) * fb),
            (aa0 + 1, bb0 + 1, fa * fb),
        ];
        let mut r = [0.0; 3];
        for (x, y, k) in cs {
            let q = at(x.min(na - 1), y.min(nb - 1));
            for c in 0..3 {
                r[c] += q[c] * k;
            }
        }
        r
    };
    let edge = |axis: i32, a: i32, b: i32, t: f64| -> [f64; 3] {
        let n = if axis == 0 {
            nx
        } else if axis == 1 {
            ny
        } else {
            nz
        };
        let x = (t * (n - 1) as f64).clamp(0.0, (n - 1) as f64);
        let x0 = (n - 2).min(x.floor() as i32);
        let f = x - x0.max(0) as f64;
        let xx0 = x0.max(0);
        let at = |i: i32| -> [f64; 3] {
            if axis == 0 {
                d(i, a, b)
            } else if axis == 1 {
                d(a, i, b)
            } else {
                d(a, b, i)
            }
        };
        let d0 = at(xx0);
        let d1 = at((xx0 + 1).min(n - 1));
        [d0[0] + (d1[0] - d0[0]) * f, d0[1] + (d1[1] - d0[1]) * f, d0[2] + (d1[2] - d0[2]) * f]
    };
    let l = [nx - 1, ny - 1, nz - 1];
    let mut r = [0.0; 3];
    let mut acc = |d: [f64; 3], k: f64| {
        r[0] += d[0] * k;
        r[1] += d[1] * k;
        r[2] += d[2] * k;
    };
    acc(face(0, 0, v, w), 1.0 - u);
    acc(face(0, l[0], v, w), u);
    acc(face(1, 0, u, w), 1.0 - v);
    acc(face(1, l[1], u, w), v);
    acc(face(2, 0, u, v), 1.0 - w);
    acc(face(2, l[2], u, v), w);
    for (a, aa) in [(0, 1.0 - v), (l[1], v)] {
        for (b, bb) in [(0, 1.0 - w), (l[2], w)] {
            acc(edge(0, a, b, u), -aa * bb);
        }
    }
    for (a, aa) in [(0, 1.0 - u), (l[0], u)] {
        for (b, bb) in [(0, 1.0 - w), (l[2], w)] {
            acc(edge(1, a, b, v), -aa * bb);
        }
    }
    for (a, aa) in [(0, 1.0 - u), (l[0], u)] {
        for (b, bb) in [(0, 1.0 - v), (l[1], v)] {
            acc(edge(2, a, b, w), -aa * bb);
        }
    }
    for (i, ii) in [(0, 1.0 - u), (l[0], u)] {
        for (j, jj) in [(0, 1.0 - v), (l[1], v)] {
            for (k, kk) in [(0, 1.0 - w), (l[2], w)] {
                acc(d(i, j, k), ii * jj * kk);
            }
        }
    }
    r
}

pub struct FrameAt {
    pub p: [f64; 3],
    pub t: [f64; 3],
    pub n: [f64; 3],
    pub b: [f64; 3],
}

pub struct CurveFrames {
    pub length: f64,
    l: Vec<f64>,
    pts: Vec<[f64; 3]>,
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul3(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn len3(a: [f64; 3]) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn norm3(a: [f64; 3]) -> [f64; 3] {
    let l = len3(a);
    if l > 0.0 { mul3(a, 1.0 / l) } else { a }
}
fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `curveFrames(pts)`: a polyline's frames by arc length.
pub fn curve_frames(pts: &[[f64; 3]]) -> CurveFrames {
    let mut l = vec![0.0; pts.len()];
    for i in 1..pts.len() {
        l[i] = l[i - 1] + len3(sub3(pts[i], pts[i - 1]));
    }
    let total = *l.last().unwrap_or(&0.0);
    CurveFrames { length: total, l, pts: pts.to_vec() }
}

impl CurveFrames {
    /// The frame at arc length s (clamped to the polyline).
    pub fn at(&self, s: f64) -> FrameAt {
        let x = s.clamp(0.0, self.length);
        let mut i = 1usize;
        while i < self.l.len().saturating_sub(1) && self.l[i] < x {
            i += 1;
        }
        if i >= self.pts.len() {
            i = self.pts.len().saturating_sub(1);
        }
        let seg = self.l[i] - self.l[i - 1];
        let seg = if seg == 0.0 { 1.0 } else { seg };
        let f = (x - self.l[i - 1]) / seg;
        let p = add3(self.pts[i - 1], mul3(sub3(self.pts[i], self.pts[i - 1]), f));
        let t = norm3(sub3(self.pts[i], self.pts[i - 1]));
        let up = if t[2].abs() < 0.99 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
        let b = norm3(cross3(t, up));
        let n = cross3(b, t);
        FrameAt { p, t, n, b }
    }
}

/// Ericson 5.1.5: the nearest point of triangle (a, b, c) to p.
fn closest_on_tri(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let ab = sub3(b, a);
    let ac = sub3(c, a);
    let ap = sub3(p, a);
    let d1 = dot3(ab, ap);
    let d2 = dot3(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub3(p, b);
    let d3 = dot3(ab, bp);
    let d4 = dot3(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return add3(a, mul3(ab, d1 / (d1 - d3)));
    }
    let cp = sub3(p, c);
    let d5 = dot3(ab, cp);
    let d6 = dot3(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return add3(a, mul3(ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return add3(b, mul3(sub3(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let den = 1.0 / (va + vb + vc);
    add3(a, add3(mul3(ab, vb * den), mul3(ac, vc * den)))
}
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub struct NearHit {
    pub q: [f64; 3],
    pub d: f64,
    pub t: usize,
}
pub struct NearestOnTris {
    pos: Vec<f64>,
    tri: Vec<i32>,
    tree: crate::bvh::BoxTree,
    size: f64,
}

impl NearestOnTris {
    /// `nearestOnTris(target)`: the BoxTree over the triangles and the search closure.
    pub fn new(pos: &[f64], tri: &[i32]) -> NearestOnTris {
        let n = tri.len() / 3;
        let mut boxes = vec![0.0; n * 6];
        for t in 0..n {
            for k in 0..3 {
                let xs = [pos[tri[t * 3] as usize * 3 + k], pos[tri[t * 3 + 1] as usize * 3 + k], pos[tri[t * 3 + 2] as usize * 3 + k]];
                boxes[t * 6 + k] = xs[0].min(xs[1]).min(xs[2]);
                boxes[t * 6 + 3 + k] = xs[0].max(xs[1]).max(xs[2]);
            }
        }
        let tree = crate::bvh::BoxTree::new(&boxes);
        let size = match (tree.min, tree.max) {
            (Some(a), Some(b)) => {
                let l = len3(sub3(b, a));
                if l == 0.0 { 1.0 } else { l }
            }
            _ => 1.0,
        };
        NearestOnTris { pos: pos.to_vec(), tri: tri.to_vec(), tree, size }
    }
    /// `near(p)`: {q, d, t} of the closest triangle, or None when no triangle is near.
    pub fn nearest(&self, p: [f64; 3]) -> Option<NearHit> {
        let mut r = self.size / 64.0;
        let mut best: Option<NearHit> = None;
        for _ in 0..30 {
            if best.is_some() {
                break;
            }
            let mut b: Option<NearHit> = None;
            self.tree.box_query([p[0] - r, p[1] - r, p[2] - r], [p[0] + r, p[1] + r, p[2] + r], |t| {
                let t = t as usize;
                let v = |i: i32| -> [f64; 3] {
                    let i = i as usize * 3;
                    [self.pos[i], self.pos[i + 1], self.pos[i + 2]]
                };
                let q = closest_on_tri(p, v(self.tri[t * 3]), v(self.tri[t * 3 + 1]), v(self.tri[t * 3 + 2]));
                let d = len3(sub3(q, p));
                if b.as_ref().is_none_or(|x| d < x.d) {
                    b = Some(NearHit { q, d, t });
                }
                false
            });
            if let Some(h) = b {
                if h.d <= r {
                    best = Some(h);
                }
            }
            r *= 2.0;
        }
        best
    }
}
