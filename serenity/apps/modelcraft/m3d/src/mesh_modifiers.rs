//! mesh/modifiers.js (0.7 MD.3) — the geometry helpers of the modifier stack that do not need the mesh workspace:
//! noise3 (the hash lattice noise of Displace), latticeDisplace (a lattice cage's trivariate/bilinear/linear blend) and
//! curveFrames (frames along a curve by arc length for the Curve modifier). Ported from
//! `modelcraft-v0.14.0/app/mesh/modifiers.js`; the mesh-based applyMod/evaluate, decimateTris, nearestOnTris and the
//! BoxTree are open.

use std::collections::{HashMap, HashSet};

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

pub struct Decimated {
    pub pos: Vec<f64>,
    pub tri: Vec<i32>,
    pub keep: Vec<i32>,
    pub vsrc: Vec<i32>,
}
#[derive(Clone, Default)]
pub struct DecimateOpts {
    pub lock: Option<Vec<u8>>,
    pub manifold: bool,
}

fn find(parent: &mut [usize], mut v: usize) -> usize {
    while parent[v] != v {
        parent[v] = parent[parent[v]];
        v = parent[v];
    }
    v
}

/// `decimateTris(pos, tri, target, {lock, manifold})`: quadric edge collapse of a triangle list (Garland–Heckbert),
/// open borders held by square planes, locked vertices never moved, optional link-condition guard; returns the
/// compacted positions/triangles plus keep (input triangle) and vsrc (input vertex of each output vertex).
pub fn decimate_tris(pos: &[f64], tri: &[i32], target: usize, opts: &DecimateOpts) -> Decimated {
    let nv = pos.len() / 3;
    let nt = tri.len() / 3;
    let mut q = vec![0.0_f64; nv * 10];
    let mut alive = vec![true; nt];
    let mut parent: Vec<usize> = (0..nv).collect();
    let mut p = pos.to_vec();
    let add_q = |q: &mut [f64], v: usize, a: f64, b: f64, c: f64, d: f64| {
        let o = v * 10;
        q[o] += a * a;
        q[o + 1] += a * b;
        q[o + 2] += a * c;
        q[o + 3] += a * d;
        q[o + 4] += b * b;
        q[o + 5] += b * c;
        q[o + 6] += b * d;
        q[o + 7] += c * c;
        q[o + 8] += c * d;
        q[o + 9] += d * d;
    };
    let mut vt: Vec<Vec<usize>> = vec![Vec::new(); nv];
    let vp = |p: &[f64], v: i32| -> [f64; 3] { [p[v as usize * 3], p[v as usize * 3 + 1], p[v as usize * 3 + 2]] };
    for t in 0..nt {
        let (a, b, c) = (tri[t * 3], tri[t * 3 + 1], tri[t * 3 + 2]);
        let aa = vp(&p, a);
        let n = norm3(cross3(sub3(vp(&p, b), aa), sub3(vp(&p, c), aa)));
        let d = -dot3(n, aa);
        for &v in &[a, b, c] {
            add_q(&mut q, v as usize, n[0], n[1], n[2], d);
            vt[v as usize].push(t);
        }
    }
    // open borders: a plane square to the face through the edge keeps them in place
    let mut ek: Vec<(i32, i32, usize)> = Vec::new();
    let mut eki: HashMap<(i32, i32), usize> = HashMap::new();
    for t in 0..nt {
        for k in 0..3 {
            let a = tri[t * 3 + k];
            let b = tri[t * 3 + (k + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&i) = eki.get(&key) {
                ek[i].2 += 1;
            } else {
                eki.insert(key, ek.len());
                ek.push((key.0, key.1, 1));
            }
        }
    }
    for t in 0..nt {
        for k in 0..3 {
            let a = tri[t * 3 + k];
            let b = tri[t * 3 + (k + 1) % 3];
            let key = if a < b { (a, b) } else { (b, a) };
            if eki.get(&key).map(|&i| ek[i].2).unwrap_or(0) != 1 {
                continue;
            }
            let aa = vp(&p, a);
            let bb = vp(&p, b);
            let c = tri[t * 3 + (k + 2) % 3];
            let fnrm = norm3(cross3(sub3(bb, aa), sub3(vp(&p, c), aa)));
            let n = norm3(cross3(sub3(bb, aa), fnrm));
            let d = -dot3(n, aa);
            for &v in &[a, b] {
                for _ in 0..4 {
                    add_q(&mut q, v as usize, n[0] * 10.0, n[1] * 10.0, n[2] * 10.0, d * 10.0);
                }
            }
        }
    }
    let cost = |q: &[f64], p: &[f64], lock: Option<&[u8]>, a: usize, b: usize| -> (f64, [f64; 3]) {
        let mut o = [0.0_f64; 10];
        for i in 0..10 {
            o[i] = q[a * 10 + i] + q[b * 10 + i];
        }
        let s = match lock {
            Some(l) if l[a] != 0 => a,
            Some(l) if l[b] != 0 => b,
            _ => usize::MAX,
        };
        let (x, y, z) = if s != usize::MAX {
            (p[s * 3], p[s * 3 + 1], p[s * 3 + 2])
        } else {
            ((p[a * 3] + p[b * 3]) / 2.0, (p[a * 3 + 1] + p[b * 3 + 1]) / 2.0, (p[a * 3 + 2] + p[b * 3 + 2]) / 2.0)
        };
        let e = o[0] * x * x
            + 2.0 * o[1] * x * y
            + 2.0 * o[2] * x * z
            + 2.0 * o[3] * x
            + o[4] * y * y
            + 2.0 * o[5] * y * z
            + 2.0 * o[6] * y
            + o[7] * z * z
            + 2.0 * o[8] * z
            + o[9];
        (e.max(0.0), [x, y, z])
    };
    let mut heap: Vec<(f64, usize, usize)> = Vec::new();
    let push = |heap: &mut Vec<(f64, usize, usize)>, e: f64, a: usize, b: usize| {
        heap.push((e, a, b));
        let mut i = heap.len() - 1;
        while i > 0 {
            let j = (i - 1) >> 1;
            if heap[j].0 <= heap[i].0 {
                break;
            }
            heap.swap(i, j);
            i = j;
        }
    };
    let pop = |heap: &mut Vec<(f64, usize, usize)>| -> (f64, usize, usize) {
        let top = heap[0];
        let last = heap.pop().unwrap_or(top);
        if !heap.is_empty() {
            heap[0] = last;
            let mut i = 0;
            loop {
                let l = 2 * i + 1;
                let r = l + 1;
                let mut m = i;
                if l < heap.len() && heap[l].0 < heap[m].0 {
                    m = l;
                }
                if r < heap.len() && heap[r].0 < heap[m].0 {
                    m = r;
                }
                if m == i {
                    break;
                }
                heap.swap(i, m);
                i = m;
            }
        }
        top
    };
    let lock = opts.lock.as_deref();
    for &(a, b, _) in &ek {
        if let Some(l) = lock
            && l[a as usize] != 0
            && l[b as usize] != 0
        {
            continue;
        }
        let (e, _) = cost(&q, &p, lock, a as usize, b as usize);
        push(&mut heap, e, a as usize, b as usize);
    }
    let mut live = nt;
    let adjacent = |parent: &mut [usize], tri: &[i32], alive: &[bool], vt: &[Vec<usize>], a: usize, b: usize| -> bool {
        vt[a].iter().any(|&t| {
            if !alive[t] {
                return false;
            }
            let mut ha = false;
            let mut hb = false;
            for k in 0..3 {
                let x = find(parent, tri[t * 3 + k] as usize);
                if x == a {
                    ha = true;
                }
                if x == b {
                    hb = true;
                }
            }
            ha && hb
        })
    };
    let link_ok = |parent: &mut [usize], tri: &[i32], alive: &[bool], vt: &[Vec<usize>], a: usize, b: usize, live: usize| -> bool {
        let around = |parent: &mut [usize], v: usize| -> (HashSet<usize>, HashSet<usize>) {
            let mut ts: HashSet<usize> = HashSet::new();
            let mut ns: HashSet<usize> = HashSet::new();
            for &t in &vt[v] {
                if !alive[t] || ts.contains(&t) {
                    continue;
                }
                ts.insert(t);
                for k in 0..3 {
                    let x = find(parent, tri[t * 3 + k] as usize);
                    if x != v {
                        ns.insert(x);
                    }
                }
            }
            (ts, ns)
        };
        let (ta, na) = around(parent, a);
        let (tb, nb) = around(parent, b);
        let mut shared = 0usize;
        let mut common = 0usize;
        for t in &ta {
            if tb.contains(t) {
                shared += 1;
            }
        }
        for x in &na {
            if *x != b && nb.contains(x) {
                common += 1;
            }
        }
        common <= shared && live > 4
    };
    while live > target && !heap.is_empty() {
        let (e0, a0, b0) = pop(&mut heap);
        let mut a = find(&mut parent, a0);
        let mut b = find(&mut parent, b0);
        if a == b || !adjacent(&mut parent, tri, &alive, &vt, a, b) {
            continue;
        }
        if let Some(l) = lock {
            if l[a] != 0 && l[b] != 0 {
                continue;
            }
            if l[b] != 0 {
                std::mem::swap(&mut a, &mut b);
            }
        }
        let (e, pt) = cost(&q, &p, lock, a, b);
        if e > e0 * (1.0 + 1e-9) + 1e-18 {
            push(&mut heap, e, a, b);
            continue;
        }
        if opts.manifold && !link_ok(&mut parent, tri, &alive, &vt, a, b, live) {
            continue;
        }
        let mut flips = false;
        for v in [a, b] {
            for &t in &vt[v] {
                if !alive[t] {
                    continue;
                }
                let vs: Vec<usize> = (0..3).map(|k| find(&mut parent, tri[t * 3 + k] as usize)).collect();
                if vs.contains(&a) && vs.contains(&b) {
                    continue;
                }
                let qv: Vec<[f64; 3]> =
                    vs.iter().map(|&x| if x == a || x == b { pt } else { [p[x * 3], p[x * 3 + 1], p[x * 3 + 2]] }).collect();
                let before: Vec<[f64; 3]> = vs.iter().map(|&x| [p[x * 3], p[x * 3 + 1], p[x * 3 + 2]]).collect();
                if dot3(cross3(sub3(qv[1], qv[0]), sub3(qv[2], qv[0])), cross3(sub3(before[1], before[0]), sub3(before[2], before[0])))
                    <= 0.0
                {
                    flips = true;
                    break;
                }
            }
            if flips {
                break;
            }
        }
        if flips {
            continue;
        }
        parent[b] = a;
        p[a * 3] = pt[0];
        p[a * 3 + 1] = pt[1];
        p[a * 3 + 2] = pt[2];
        for i in 0..10 {
            q[a * 10 + i] += q[b * 10 + i];
        }
        for t in vt[b].clone() {
            vt[a].push(t);
        }
        for t in vt[a].clone() {
            if !alive[t] {
                continue;
            }
            let vs: Vec<usize> = (0..3).map(|k| find(&mut parent, tri[t * 3 + k] as usize)).collect();
            if vs[0] == vs[1] || vs[1] == vs[2] || vs[0] == vs[2] {
                alive[t] = false;
                live -= 1;
            }
        }
        let mut nb: Vec<usize> = Vec::new();
        for &t in &vt[a] {
            if !alive[t] {
                continue;
            }
            for k in 0..3 {
                let x = find(&mut parent, tri[t * 3 + k] as usize);
                if x != a && !nb.contains(&x) {
                    nb.push(x);
                }
            }
        }
        for x in nb {
            let (e, _) = cost(&q, &p, lock, a, x);
            push(&mut heap, e, a, x);
        }
    }
    let mut map: Vec<i32> = vec![-1; nv];
    let mut out_p: Vec<f64> = Vec::new();
    let mut out_t: Vec<i32> = Vec::new();
    let mut keep: Vec<i32> = Vec::new();
    let mut vsrc: Vec<i32> = Vec::new();
    for t in 0..nt {
        if !alive[t] {
            continue;
        }
        keep.push(t as i32);
        for k in 0..3 {
            let v = find(&mut parent, tri[t * 3 + k] as usize);
            if map[v] < 0 {
                map[v] = (out_p.len() / 3) as i32;
                out_p.push(p[v * 3]);
                out_p.push(p[v * 3 + 1]);
                out_p.push(p[v * 3 + 2]);
                vsrc.push(v as i32);
            }
            out_t.push(map[v]);
        }
    }
    Decimated { pos: out_p, tri: out_t, keep, vsrc }
}
