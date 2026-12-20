//! mesh/modifiers.js (0.7 MD.3) — the modifier stack: noise3 (the hash lattice noise of Displace), latticeDisplace (a
//! lattice cage's trivariate/bilinear/linear blend), curveFrames (frames along a curve by arc length for the Curve
//! modifier), nearestOnTris (Shrinkwrap), decimateTris (Decimate), the stack configuration (MODS/cleanMods/newMod/refsOf),
//! combine, subdividedFaces, trianglesOf/fromTris, applyMod (all 17 modifiers) and evaluate. The pure helpers of
//! mesh/mod-eval.js (INLINE_FACES, VIEW_FACES, makeLattice, cleanLattice) are here too; the page-side ModEval cache
//! and resolveRef wait for the mesh definition/placement model. Ported from `modelcraft-v0.14.0/app/mesh/modifiers.js`
//! and `modelcraft-v0.14.0/app/mesh/mod-eval.js`.

use crate::jsmath::JsMath;
use crate::mesh_ws::Mesh;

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

// ---- modifier stack configuration (MODS, cleanMods, newMod, refsOf) and combine ----

pub const MOD_TYPES: [&str; 17] = [
    "scale",
    "mirror",
    "array",
    "subsurf",
    "bevel",
    "solidify",
    "boolean",
    "displace",
    "weld",
    "decimate",
    "smooth",
    "lattice",
    "curve",
    "deform",
    "shrinkwrap",
    "relief",
    "pattern",
];

fn vnum(p: &serde_json::Value, key: &str, lo: f64, hi: f64, d: f64) -> f64 {
    match p.get(key).and_then(|x| x.as_f64()) {
        Some(v) if v.is_finite() => v.clamp(lo, hi),
        _ => d,
    }
}
fn vint(p: &serde_json::Value, key: &str, lo: f64, hi: f64, d: f64) -> f64 {
    vnum(p, key, lo, hi, d).round()
}
fn vbool(p: &serde_json::Value, key: &str, d: bool) -> bool {
    p.get(key).and_then(|x| x.as_bool()).unwrap_or(d)
}
fn vone(p: &serde_json::Value, key: &str, list: &[&str], d: &str) -> String {
    match p.get(key).and_then(|x| x.as_str()) {
        Some(v) if list.contains(&v) => v.to_string(),
        _ => d.to_string(),
    }
}
fn vvec3(p: &serde_json::Value, key: &str, d: [f64; 3]) -> [f64; 3] {
    if let Some(a) = p.get(key).and_then(|x| x.as_array())
        && a.len() == 3
        && a.iter().all(|x| x.as_f64().is_some_and(|v| v.is_finite() && v.abs() < 1e6))
    {
        return [a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0)];
    }
    d
}
fn vfacs(p: &serde_json::Value, d: [f64; 3]) -> [f64; 3] {
    if let Some(a) = p.get("factors").and_then(|x| x.as_array())
        && a.len() == 3
        && a.iter().all(|x| x.as_f64().is_some_and(|v| v.is_finite() && (1e-4..=1e4).contains(&v)))
    {
        return [a[0].as_f64().unwrap_or(1.0), a[1].as_f64().unwrap_or(1.0), a[2].as_f64().unwrap_or(1.0)];
    }
    d
}
fn vref(p: &serde_json::Value, key: &str) -> String {
    let Some(s) = p.get(key).and_then(|x| x.as_str()) else { return String::new() };
    if valid_ref(s) { s.to_string() } else { String::new() }
}
fn valid_ref(s: &str) -> bool {
    let (head, tail) = match s.split_once('/') {
        Some((h, t)) => (h, Some(t)),
        None => (s, None),
    };
    let ok_head =
        head == "root" || (head.starts_with('d') && head.len() >= 2 && head.len() <= 17 && head[1..].chars().all(|c| c.is_ascii_digit()));
    if !ok_head {
        return false;
    }
    match tail {
        None => true,
        Some(t) => {
            let Some((k, n)) = t.split_once(':') else { return false };
            matches!(k, "arc" | "circle" | "polygon" | "curve") && !n.is_empty() && n.len() <= 16 && n.chars().all(|c| c.is_ascii_digit())
        }
    }
}
fn vis_paint_image(p: &serde_json::Value) -> String {
    match p.get("image").and_then(|x| x.as_str()) {
        Some(s) if (1..=24).contains(&s.len()) && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) => s.to_string(),
        _ => String::new(),
    }
}

/// `MODS[type].clean(params)`: the cleaned parameter object (defaults for unknown/invalid values).
pub fn clean_params(ty: &str, p: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    match ty {
        "scale" => json!({"factors": vfacs(p, [1.0, 1.0, 1.0])}),
        "mirror" => {
            json!({"x": vbool(p,"x",true), "y": vbool(p,"y",false), "z": vbool(p,"z",false), "merge": vbool(p,"merge",true), "dist": vnum(p,"dist",0.0,10.0,0.001)})
        }
        "array" => {
            json!({"count": vint(p,"count",1.0,1000.0,3.0), "mode": vone(p,"mode",&["linear","radial","curve"],"linear"), "rel": vvec3(p,"rel",[1.0,0.0,0.0]), "abs": vvec3(p,"abs",[0.0,0.0,0.0]), "axis": vone(p,"axis",&["x","y","z"],"z"), "angle": vnum(p,"angle",-3600.0,3600.0,360.0), "merge": vbool(p,"merge",false), "dist": vnum(p,"dist",0.0,10.0,0.001), "curve": vref(p,"curve")})
        }
        "subsurf" => {
            json!({"levels": vint(p,"levels",0.0,6.0,1.0), "renderLevels": vint(p,"renderLevels",0.0,6.0,2.0), "adaptive": vbool(p,"adaptive",true), "limit": vbool(p,"limit",true), "flat": vbool(p,"flat",false)})
        }
        "bevel" => {
            json!({"width": vnum(p,"width",0.0,1e4,0.02), "segments": vint(p,"segments",1.0,32.0,2.0), "profile": vnum(p,"profile",0.0,1.0,0.5), "angle": vnum(p,"angle",0.0,180.0,30.0)})
        }
        "solidify" => {
            json!({"thickness": vnum(p,"thickness",-1e4,1e4,0.05), "offset": vnum(p,"offset",-1.0,1.0,-1.0), "rim": vbool(p,"rim",true)})
        }
        "boolean" => json!({"op": vone(p,"op",&["union","difference","intersect"],"difference"), "target": vref(p,"target")}),
        "displace" => {
            json!({"strength": vnum(p,"strength",-1e4,1e4,0.05), "scale": vnum(p,"scale",1e-6,1e6,1.0), "seed": vint(p,"seed",0.0,1e6,1.0), "dir": vone(p,"dir",&["normal","x","y","z"],"normal")})
        }
        "weld" => json!({"dist": vnum(p,"dist",0.0,10.0,0.001)}),
        "decimate" => json!({"ratio": vnum(p,"ratio",0.001,1.0,0.5)}),
        "smooth" => json!({"factor": vnum(p,"factor",-2.0,2.0,0.5), "repeat": vint(p,"repeat",1.0,200.0,1.0)}),
        "lattice" => json!({"cage": vref(p,"cage")}),
        "curve" => json!({"curve": vref(p,"curve"), "axis": vone(p,"axis",&["x","y","z"],"x")}),
        "deform" => {
            let kind = vone(p, "kind", &["twist", "bend", "taper", "stretch"], "twist");
            let mut lo = vnum(p, "lo", 0.0, 1.0, 0.0);
            let mut hi = vnum(p, "hi", 0.0, 1.0, 1.0);
            if hi < lo {
                std::mem::swap(&mut lo, &mut hi);
            }
            let factor = if kind == "stretch" { vnum(p, "factor", -0.95, 100.0, 0.0) } else { vnum(p, "factor", 0.0, 100.0, 1.0) };
            json!({"kind": kind, "axis": vone(p,"axis",&["x","y","z"],"z"), "angle": vnum(p,"angle",-3600.0,3600.0,90.0), "factor": factor, "lo": lo, "hi": hi, "lockA": vbool(p,"lockA",false), "lockB": vbool(p,"lockB",false)})
        }
        "shrinkwrap" => json!({"target": vref(p,"target"), "offset": vnum(p,"offset",-1e4,1e4,0.0)}),
        "relief" => {
            json!({"pattern": vone(p,"pattern",&["grooves","knurl","honeycomb","bumps","cells","bricks","picture"],"knurl"), "size": vnum(p,"size",1e-6,1e4,0.005), "depth": vnum(p,"depth",-1e3,1e3,0.0005), "sharp": vnum(p,"sharp",0.0,1.0,0.0), "angle": vnum(p,"angle",-3600.0,3600.0,0.0), "lay": vone(p,"lay",&["box","uv","ball"],"box"), "seed": vint(p,"seed",0.0,1e6,1.0), "image": vis_paint_image(p)})
        }
        "pattern" => {
            json!({"kind": vone(p,"kind",&["wireframe","perforated","honeycomb","balls"],"wireframe"), "thickness": vnum(p,"thickness",1e-9,1e4,0.01), "section": vone(p,"section",&["round","square"],"round"), "detail": vint(p,"detail",6.0,12.0,8.0), "join": vbool(p,"join",true), "outline": vbool(p,"outline",false), "coplanar": vnum(p,"coplanar",0.0,90.0,10.0), "wall": vnum(p,"wall",1e-9,1e4,0.01), "hole": vnum(p,"hole",1e-9,1e4,0.02), "dual": vbool(p,"dual",false), "ball": vnum(p,"ball",1e-9,1e4,0.03), "struts": vbool(p,"struts",false), "allow": vbool(p,"allow",false)})
        }
        _ => serde_json::Value::Null,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModSpec {
    pub ty: String,
    pub on: bool,
    pub view: bool,
    pub render: bool,
    pub name: String,
    pub params: serde_json::Value,
}
/// `cleanMods(list)`: a stack from anything; bad entries left out, at most 32.
pub fn clean_mods(list: &serde_json::Value) -> Vec<ModSpec> {
    let mut out = Vec::new();
    let Some(arr) = list.as_array() else { return out };
    for m in arr.iter().take(32) {
        let Some(ty) = m.get("type").and_then(|x| x.as_str()) else { continue };
        if !MOD_TYPES.contains(&ty) {
            continue;
        }
        let name = match m.get("name").and_then(|x| x.as_str()) {
            Some(s) => s.chars().map(|c| if (c as u32) < 0x20 { ' ' } else { c }).take(60).collect::<String>(),
            None => String::new(),
        };
        let params = m.get("params").cloned().unwrap_or(serde_json::json!({}));
        out.push(ModSpec {
            ty: ty.to_string(),
            on: m.get("on").and_then(|x| x.as_bool()) != Some(false),
            view: m.get("view").and_then(|x| x.as_bool()) != Some(false),
            render: m.get("render").and_then(|x| x.as_bool()) != Some(false),
            name,
            params: clean_params(ty, &params),
        });
    }
    out
}
/// `newMod(type)`.
pub fn new_mod(ty: &str) -> Option<serde_json::Value> {
    if !MOD_TYPES.contains(&ty) {
        return None;
    }
    let defaults = clean_params(ty, &serde_json::json!({}));
    Some(serde_json::json!({"type": ty, "on": true, "view": true, "render": true, "name": "", "params": defaults}))
}
#[derive(Clone, Debug, PartialEq)]
pub struct ModRef {
    pub index: usize,
    pub kind: &'static str,
    pub reference: String,
}
/// `refsOf(mods)`: the references the enabled modifiers need resolved.
pub fn refs_of(mods: &[ModSpec]) -> Vec<ModRef> {
    let mut out = Vec::new();
    for (i, m) in mods.iter().enumerate() {
        if !m.on {
            continue;
        }
        let p = &m.params;
        let s = |k: &str| p.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        if m.ty == "boolean" && !s("target").is_empty() {
            out.push(ModRef { index: i, kind: "object", reference: s("target") });
        }
        if m.ty == "shrinkwrap" && !s("target").is_empty() {
            out.push(ModRef { index: i, kind: "object", reference: s("target") });
        }
        if m.ty == "lattice" && !s("cage").is_empty() {
            out.push(ModRef { index: i, kind: "lattice", reference: s("cage") });
        }
        if m.ty == "relief" && s("pattern") == "picture" && !s("image").is_empty() {
            out.push(ModRef { index: i, kind: "picture", reference: s("image") });
        }
        if ((m.ty == "curve") || (m.ty == "array" && s("mode") == "curve")) && !s("curve").is_empty() {
            out.push(ModRef { index: i, kind: "curve", reference: s("curve") });
        }
    }
    out
}

pub struct CombinePart<'a> {
    pub mesh: &'a crate::mesh_ws::Mesh,
    pub map: Option<&'a dyn Fn([f64; 3]) -> [f64; 3]>,
    pub flip: bool,
}

/// `combine(parts)`: one mesh from copies of meshes with optional point maps and flips (a mirrored copy reverses its
/// faces and shifts its edge flags); paints, flags and the layers every part has go along.
pub fn combine(parts: &[CombinePart]) -> Result<crate::mesh_ws::Mesh, &'static str> {
    use crate::mesh_ws::{ArrayAttr, MeshArrays};
    let arrs: Vec<MeshArrays> = parts.iter().map(|p| p.mesh.to_arrays()).collect();
    let mut nv = 0usize;
    let mut nf = 0usize;
    let mut nc = 0usize;
    for a in &arrs {
        nv += a.nv;
        nf += a.nf;
        nc += a.fi.len();
    }
    let mut p = vec![0.0; nv * 3];
    let mut fc = vec![0i32; nf];
    let mut fi = vec![0i32; nc];
    let mut fm = vec![0i32; nf];
    let mut ff = vec![0u8; nf];
    let mut vf = vec![0u8; nv];
    let mut hf = vec![0u8; nc];
    let mut paints: Vec<String> = Vec::new();
    let mut pidx: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let names: Vec<ArrayAttr> = arrs[0]
        .attrs
        .iter()
        .filter(|l| {
            arrs.iter().all(|a| a.attrs.iter().any(|m| m.name == l.name && m.domain == l.domain && m.size == l.size && m.ty == l.ty))
        })
        .cloned()
        .collect();
    let mut attrs: Vec<ArrayAttr> = names
        .iter()
        .map(|l| {
            let n = match l.domain {
                crate::mesh_ws::Domain::Vertex => nv,
                crate::mesh_ws::Domain::Face => nf,
                _ => nc,
            };
            ArrayAttr { name: l.name.clone(), domain: l.domain, size: l.size, ty: l.ty, data: vec![0.0; n * l.size] }
        })
        .collect();
    let mut vo = 0usize;
    let mut fo = 0usize;
    let mut co = 0usize;
    for (i, a) in arrs.iter().enumerate() {
        let pt = &parts[i];
        for v in 0..a.nv {
            let q = [a.p[v * 3], a.p[v * 3 + 1], a.p[v * 3 + 2]];
            let q = match pt.map {
                Some(f) => f(q),
                None => q,
            };
            p[(vo + v) * 3] = q[0];
            p[(vo + v) * 3 + 1] = q[1];
            p[(vo + v) * 3 + 2] = q[2];
            vf[vo + v] = a.vf.get(v).copied().unwrap_or(0);
        }
        let pm: Vec<i32> = a
            .paints
            .iter()
            .map(|x| {
                if x.is_empty() {
                    -1
                } else {
                    match pidx.get(x) {
                        Some(&j) => j as i32,
                        None => {
                            let j = paints.len();
                            pidx.insert(x.clone(), j);
                            paints.push(x.clone());
                            j as i32
                        }
                    }
                }
            })
            .collect();
        let mut c = 0usize;
        for f in 0..a.nf {
            let n = a.fc[f] as usize;
            fc[fo + f] = n as i32;
            fm[fo + f] = if a.fm[f] >= 0 { pm.get(a.fm[f] as usize).copied().unwrap_or(-1) } else { -1 };
            ff[fo + f] = a.ff.get(f).copied().unwrap_or(0);
            for q in 0..n {
                let src = if pt.flip { c + ((n - q) % n) } else { c + q };
                fi[co + c + q] = vo as i32 + a.fi[src];
                hf[co + c + q] = if pt.flip { a.hf[c + ((n + n - q - 1) % n)] } else { a.hf[src] };
                for (li, l) in names.iter().enumerate() {
                    if l.domain == crate::mesh_ws::Domain::Corner || l.domain == crate::mesh_ws::Domain::Edge {
                        let sl = a.attrs.iter().find(|m| m.name == l.name).unwrap();
                        for j in 0..l.size {
                            attrs[li].data[(co + c + q) * l.size + j] = sl.data[src * l.size + j];
                        }
                    }
                }
            }
            c += n;
        }
        for (li, l) in names.iter().enumerate() {
            let sl = a.attrs.iter().find(|m| m.name == l.name).unwrap();
            if l.domain == crate::mesh_ws::Domain::Vertex {
                attrs[li].data[vo * l.size..vo * l.size + sl.data.len()].copy_from_slice(&sl.data);
            } else if l.domain == crate::mesh_ws::Domain::Face {
                attrs[li].data[fo * l.size..fo * l.size + sl.data.len()].copy_from_slice(&sl.data);
            }
        }
        vo += a.nv;
        fo += a.nf;
        co += c;
    }
    crate::mesh_ws::Mesh::from_arrays(&MeshArrays { nv, nf, p, fc, fi, fm, ff, vf, hf, paints, attrs })
}

// ---- one modifier and the stack (modifiers.js applyMod / evaluate) ----

/// A resolved reference for a modifier stack (`resolveRef`'s result in mod-eval.js): what `applyMod` receives in `ref`.
#[derive(Clone, Debug)]
pub enum RefData {
    /// An object reference (`{ tris: { pos, tri } }`): triangle positions and indices in the mesh's own space.
    Object { pos: Vec<f64>, tri: Vec<i32> },
    /// A curve reference (`{ pts }`): the polyline's points.
    Curve { pts: Vec<[f64; 3]> },
    /// A lattice reference (`{ cage: { res, min, max, disp } }`): the cage's displacements by grid index.
    Lattice { res: [usize; 3], min: [f64; 3], max: [f64; 3], disp: HashMap<(i32, i32, i32), [f64; 3]> },
    /// A relief picture reference (`{ image }`): grey bytes, top row first.
    Picture(crate::mesh_relief::Picture),
    /// A relief picture still being decoded (`{ loading: true }`).
    Loading,
}

/// A borrowed mesh-boolean provider (the JS `manifold` module); its trait-object lifetime `'b` is kept apart from the
/// borrow `'a` so one provider can be handed to each modifier of a stack in turn.
pub type ManifoldRef<'a, 'b> = &'a mut (dyn crate::gridbin::BoolOps + 'b);

/// What one modifier produces: the new mesh, its notes and the per-modifier info object.
pub struct ApplyOut {
    pub mesh: Mesh,
    pub notes: Vec<String>,
    pub info: serde_json::Value,
}

/// What a stack produces: the final mesh, every modifier's notes, and `info[i]` per applied modifier (null where a
/// modifier was skipped, the JS sparse array's holes).
pub struct EvalOut {
    pub mesh: Mesh,
    pub notes: Vec<String>,
    pub info: Vec<serde_json::Value>,
}

fn param_num(p: &serde_json::Value, k: &str, d: f64) -> f64 {
    p.get(k).and_then(|x| x.as_f64()).filter(|x| x.is_finite()).unwrap_or(d)
}
fn param_bool(p: &serde_json::Value, k: &str, d: bool) -> bool {
    p.get(k).and_then(|x| x.as_bool()).unwrap_or(d)
}
fn param_str<'a>(p: &'a serde_json::Value, k: &str, d: &'a str) -> &'a str {
    p.get(k).and_then(|x| x.as_str()).unwrap_or(d)
}
fn param_vec3(p: &serde_json::Value, k: &str, d: [f64; 3]) -> [f64; 3] {
    if let Some(a) = p.get(k).and_then(|x| x.as_array())
        && a.len() == 3
    {
        let g = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(d[i]);
        return [g(0), g(1), g(2)];
    }
    d
}
fn axis_index(s: &str, d: usize) -> usize {
    match s {
        "x" => 0,
        "y" => 1,
        "z" => 2,
        _ => d,
    }
}

/// `subdividedFaces(mesh, levels)`: faces after `levels` of Catmull-Clark — every corner becomes a quad, ×4 per level.
pub fn subdivided_faces(mesh: &Mesh, levels: i32) -> f64 {
    if levels == 0 {
        return mesh.face_count() as f64;
    }
    let mut corners = 0usize;
    for f in 0..mesh.nf as i32 {
        if !mesh.face_dead(f) {
            corners += mesh.face_size(f);
        }
    }
    corners as f64 * 4.0_f64.powi(levels - 1)
}

/// `trianglesOf(m)`: every live face triangulated (hidden ones too) with the mesh's full vertex table.
pub fn triangles_of(m: &crate::mesh_ws::Mesh) -> (Vec<f64>, Vec<i32>) {
    let t = m.triangulate(true);
    let mut pos = vec![0.0; m.nv * 3];
    for v in 0..m.nv {
        let q = m.pos(v as i32);
        pos[v * 3] = q[0];
        pos[v * 3 + 1] = q[1];
        pos[v * 3 + 2] = q[2];
    }
    let mut tri = Vec::with_capacity(t.n * 3);
    for i in 0..t.n.saturating_mul(3) {
        let h = t.tri.get(i).copied().unwrap_or(0);
        tri.push(m.half_edge_vertex(h));
    }
    (pos, tri)
}

/// `fromTris(pos, tri, deg)`: a mesh from triangles (positions, indices), welded within 1e-9 and sharp where faces bend
/// more than `deg` degrees.
pub fn from_tris(pos: &[f64], tri: &[i32], deg: f64) -> Result<Mesh, &'static str> {
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let mut i = 0usize;
    while i + 2 < pos.len() {
        pts.push([pos[i], pos[i + 1], pos[i + 2]]);
        i += 3;
    }
    let mut faces: Vec<Vec<i32>> = Vec::new();
    let mut j = 0usize;
    while j + 2 < tri.len() {
        faces.push(vec![tri[j], tri[j + 1], tri[j + 2]]);
        j += 3;
    }
    let mut m = Mesh::from_lists(&pts, &faces)?;
    crate::mesh_ops::merge_by_distance(&mut m, 1e-9, None);
    let lim = (deg * core::f64::consts::PI / 180.0).jcos();
    for h in 0..m.nh as i32 {
        let t = m.half_edge_twin(h);
        if m.he_dead(h) || t < h {
            continue;
        }
        let a = m.face_normal(m.half_edge_face(h));
        let b = m.face_normal(m.half_edge_face(t));
        if dot3(a, b) < lim {
            m.set_edge_flag(h, crate::mesh_ws::FL_SHARP, true);
            m.set_edge_flag(t, crate::mesh_ws::FL_SHARP, true);
        }
    }
    Ok(m)
}

/// A triangle soup from positions and indices (the resolved target of Boolean/Shrinkwrap).
fn tri_soup(pos: &[f64], tri: &[i32]) -> Vec<[[f64; 3]; 3]> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 2 < tri.len() {
        let mut t = [[0.0; 3]; 3];
        for k in 0..3 {
            let v = tri.get(i + k).copied().unwrap_or(0).max(0) as usize * 3;
            t[k] = [pos.get(v).copied().unwrap_or(0.0), pos.get(v + 1).copied().unwrap_or(0.0), pos.get(v + 2).copied().unwrap_or(0.0)];
        }
        out.push(t);
        i += 3;
    }
    out
}

fn clone_from_parts(parts: &[CombinePart]) -> Result<Mesh, &'static str> {
    combine(parts)
}

/// `applyMod(mesh, mod, {render, ref, manifold, budget})`: one modifier applied to a fresh copy (the mesh itself is
/// never changed until Apply). Notes and the info object come back in [`ApplyOut`].
pub fn apply_mod<'a, 'b>(
    mesh: &Mesh,
    m: &ModSpec,
    render: bool,
    reference: Option<&RefData>,
    mut manifold: Option<ManifoldRef<'a, 'b>>,
    budget: f64,
) -> Result<ApplyOut, &'static str> {
    let p = &m.params;
    let mut notes: Vec<String> = Vec::new();
    let mut info = serde_json::json!({});
    let out: Mesh = match m.ty.as_str() {
        "scale" => {
            let f = param_vec3(p, "factors", [1.0, 1.0, 1.0]);
            let map = |q: [f64; 3]| [q[0] * f[0], q[1] * f[1], q[2] * f[2]];
            let parts = [CombinePart { mesh, map: Some(&map), flip: false }];
            clone_from_parts(&parts)?
        }
        "mirror" => {
            let dist = param_num(p, "dist", 0.001);
            let merge = param_bool(p, "merge", true);
            let mut cur = mesh.clone_mesh();
            for (ax, k) in [("x", 0usize), ("y", 1), ("z", 2)] {
                if !param_bool(p, ax, ax == "x") {
                    continue;
                }
                let part = cur.clone_mesh();
                let map = move |q: [f64; 3]| {
                    let mut r = q;
                    r[k] = -r[k];
                    r
                };
                let parts = [CombinePart { mesh: &cur, map: None, flip: false }, CombinePart { mesh: &part, map: Some(&map), flip: true }];
                cur = clone_from_parts(&parts)?;
                if merge {
                    let on_plane: Vec<i32> = (0..cur.nv as i32).filter(|&v| !cur.vert_dead(v) && cur.pos(v)[k].abs() <= dist).collect();
                    if !on_plane.is_empty() {
                        crate::mesh_ops::merge_by_distance(&mut cur, (dist * 2.0).max(1e-12), Some(&on_plane));
                    }
                }
            }
            cur
        }
        "array" => {
            let n = param_num(p, "count", 3.0).round().max(1.0) as usize;
            let b = mesh.bounds().unwrap_or(crate::mesh_ws::Bounds { min: [0.0; 3], max: [0.0; 3] });
            let size = [b.max[0] - b.min[0], b.max[1] - b.min[1], b.max[2] - b.min[2]];
            let mode = param_str(p, "mode", "linear");
            let rel = param_vec3(p, "rel", [1.0, 0.0, 0.0]);
            let abs = param_vec3(p, "abs", [0.0, 0.0, 0.0]);
            let mut maps: Vec<Box<dyn Fn([f64; 3]) -> [f64; 3]>> = Vec::new();
            let curve_pts: Option<&Vec<[f64; 3]>> = match reference {
                Some(RefData::Curve { pts }) if pts.len() > 1 => Some(pts),
                _ => None,
            };
            if mode == "radial" {
                let k = axis_index(param_str(p, "axis", "z"), 2);
                let angle = param_num(p, "angle", 360.0);
                let full = (angle.abs() - 360.0).abs() < 1e-9;
                let step = ((angle * core::f64::consts::PI) / 180.0) / if full { n as f64 } else { (n - 1).max(1) as f64 };
                let i1 = (k + 1) % 3;
                let i2 = (k + 2) % 3;
                for i in 0..n {
                    let a = step * i as f64;
                    let c = a.jcos();
                    let s = a.jsin();
                    maps.push(Box::new(move |q: [f64; 3]| {
                        let mut r = q;
                        r[i1] = q[i1] * c - q[i2] * s;
                        r[i2] = q[i1] * s + q[i2] * c;
                        r
                    }));
                }
            } else if mode == "curve" && curve_pts.is_some() {
                if let Some(pts) = curve_pts {
                    let f = curve_frames(pts);
                    let r0 = if rel[0] == 0.0 { 1.0 } else { rel[0] };
                    let len0 = (size[0] * r0 + abs[0]).max(1e-9);
                    let mut i = 0usize;
                    while i < n && (i as f64) * len0 <= f.length + 1e-9 {
                        let fr = f.at(i as f64 * len0 + size[0] / 2.0);
                        let x0 = b.min[0] + size[0] / 2.0;
                        maps.push(Box::new(move |q: [f64; 3]| {
                            let x = q[0] - x0;
                            add3(fr.p, add3(add3(mul3(fr.t, x), mul3(fr.b, -q[1])), mul3(fr.n, q[2])))
                        }));
                        i += 1;
                    }
                }
            } else {
                let d = [size[0] * rel[0] + abs[0], size[1] * rel[1] + abs[1], size[2] * rel[2] + abs[2]];
                for i in 0..n {
                    let off = [d[0] * i as f64, d[1] * i as f64, d[2] * i as f64];
                    maps.push(Box::new(move |q: [f64; 3]| add3(q, off)));
                }
            }
            if maps.is_empty() {
                mesh.clone_mesh()
            } else {
                let parts: Vec<CombinePart> = maps.iter().map(|f| CombinePart { mesh, map: Some(&**f), flip: false }).collect();
                let mut out = clone_from_parts(&parts)?;
                if param_bool(p, "merge", false) {
                    crate::mesh_ops::merge_by_distance(&mut out, param_num(p, "dist", 0.001), None);
                }
                out
            }
        }
        "subsurf" => {
            let levels = param_num(p, "levels", 1.0) as i32;
            let mut l = if render { param_num(p, "renderLevels", 2.0) as i32 } else { levels };
            if !render && param_bool(p, "adaptive", true) && budget > 0.0 {
                while l > 0 && subdivided_faces(mesh, l) > budget {
                    l -= 1;
                }
                if l < levels {
                    info["level"] = serde_json::json!(l);
                }
            }
            let flat = param_bool(p, "flat", false);
            let mut r = crate::subdiv::subdivide(mesh, l, flat)?;
            if render && param_bool(p, "limit", true) && !flat && l > 0 {
                let lp = crate::subdiv::limit_positions(&r);
                for v in 0..r.nv {
                    if r.vert_dead(v as i32) {
                        continue;
                    }
                    let i = v * 3;
                    r.set_pos(v as i32, lp[i], lp[i + 1], lp[i + 2]);
                }
            }
            r
        }
        "bevel" => {
            let width = param_num(p, "width", 0.02);
            let segments = param_num(p, "segments", 2.0).round().max(1.0) as usize;
            let profile = param_num(p, "profile", 0.5);
            let angle = param_num(p, "angle", 30.0);
            let mut m = mesh.clone_mesh();
            let lim = (angle * core::f64::consts::PI / 180.0).jcos();
            let mut es: Vec<i32> = Vec::new();
            for h in 0..m.nh as i32 {
                let t = m.half_edge_twin(h);
                if m.he_dead(h) || t < h {
                    continue;
                }
                let a = m.face_normal(m.half_edge_face(h));
                let b = m.face_normal(m.half_edge_face(t));
                if dot3(a, b) < lim {
                    es.push(h);
                }
            }
            if es.is_empty() || !(width > 0.0) {
                m
            } else {
                match crate::mesh_ops::bevel(&mut m, &es, &[], width, segments, profile) {
                    Ok(_) => m,
                    Err(_) => {
                        notes.push("bevel".to_string());
                        mesh.clone_mesh()
                    }
                }
            }
        }
        "solidify" => {
            let n = crate::mesh_ops::vertex_normals(mesh, None);
            let t = param_num(p, "thickness", 0.05);
            let offset = param_num(p, "offset", -1.0);
            let o1 = t * (offset + 1.0) / 2.0;
            let o2 = t * (offset - 1.0) / 2.0;
            let mut outer = mesh.clone_mesh();
            let mut inner = mesh.clone_mesh();
            for (m, d) in [(&mut outer, o1), (&mut inner, o2)] {
                for v in 0..m.nv {
                    if m.vert_dead(v as i32) {
                        continue;
                    }
                    let q = m.pos(v as i32);
                    m.set_pos(v as i32, q[0] + n[v * 3] * d, q[1] + n[v * 3 + 1] * d, q[2] + n[v * 3 + 2] * d);
                }
            }
            let nv_outer = outer.to_arrays().nv as i32;
            let parts = [CombinePart { mesh: &outer, map: None, flip: false }, CombinePart { mesh: &inner, map: None, flip: true }];
            let mut out = clone_from_parts(&parts)?;
            if param_bool(p, "rim", true) {
                let mut adds: Vec<crate::mesh_ws::AddFace> = Vec::new();
                for h in 0..out.nh as i32 {
                    if out.he_dead(h) || out.half_edge_twin(h) >= 0 {
                        continue;
                    }
                    let a = out.half_edge_vertex(h);
                    let b = out.head(h);
                    if a >= nv_outer || b >= nv_outer {
                        continue;
                    }
                    let f = out.half_edge_face(h);
                    let nx = out.half_edge_next(h);
                    adds.push(crate::mesh_ws::AddFace {
                        verts: vec![b, a, a + nv_outer, b + nv_outer],
                        mat: Some(out.face_mat_index(f)),
                        from: Some(f),
                        corners: Some(vec![
                            Some(crate::mesh_ws::CornerSource::One(nx)),
                            Some(crate::mesh_ws::CornerSource::One(h)),
                            Some(crate::mesh_ws::CornerSource::One(h)),
                            Some(crate::mesh_ws::CornerSource::One(nx)),
                        ]),
                    });
                }
                if !adds.is_empty() && out.replace_faces(&[], &adds, true).is_err() {
                    notes.push("solidify".to_string());
                }
            }
            out
        }
        "boolean" => {
            let target = match reference {
                Some(RefData::Object { pos, tri }) => Some((pos, tri)),
                _ => None,
            };
            match target {
                Some((tpos, ttri)) => {
                    if let Some(mm) = manifold.as_deref_mut() {
                        let (apos, atri) = triangles_of(mesh);
                        let a = tri_soup(&apos, &atri);
                        let b = tri_soup(tpos, ttri);
                        match mm.boolean(param_str(p, "op", "difference"), &a, &b) {
                            Ok(tris) => {
                                let mut vmap: HashMap<(u64, u64, u64), i32> = HashMap::new();
                                let mut pos: Vec<f64> = Vec::new();
                                let mut tri: Vec<i32> = Vec::new();
                                for t in &tris {
                                    for q in t {
                                        let key = (q[0].to_bits(), q[1].to_bits(), q[2].to_bits());
                                        let idx = match vmap.get(&key) {
                                            Some(&x) => x,
                                            None => {
                                                let x = (pos.len() / 3) as i32;
                                                vmap.insert(key, x);
                                                pos.push(q[0]);
                                                pos.push(q[1]);
                                                pos.push(q[2]);
                                                x
                                            }
                                        };
                                        tri.push(idx);
                                    }
                                }
                                match from_tris(&pos, &tri, 30.0) {
                                    Ok(m) => m,
                                    Err(_) => {
                                        notes.push("boolean_not_solid".to_string());
                                        mesh.clone_mesh()
                                    }
                                }
                            }
                            Err(_) => {
                                notes.push("boolean_not_solid".to_string());
                                mesh.clone_mesh()
                            }
                        }
                    } else {
                        notes.push("boolean_later".to_string());
                        mesh.clone_mesh()
                    }
                }
                None => {
                    notes.push(if manifold.is_some() { "boolean_target" } else { "boolean_later" }.to_string());
                    mesh.clone_mesh()
                }
            }
        }
        "displace" => {
            let strength = param_num(p, "strength", 0.05);
            let scale = param_num(p, "scale", 1.0);
            let seed = param_num(p, "seed", 1.0).round() as i32;
            let dir = param_str(p, "dir", "normal");
            let k: i32 = match dir {
                "x" => 0,
                "y" => 1,
                "z" => 2,
                _ => -1,
            };
            let mut m = mesh.clone_mesh();
            let n = crate::mesh_ops::vertex_normals(&m, None);
            for v in 0..m.nv {
                if m.vert_dead(v as i32) {
                    continue;
                }
                let q = m.pos(v as i32);
                let d = noise3(q[0] / scale, q[1] / scale, q[2] / scale, seed) * strength;
                if k < 0 {
                    m.set_pos(v as i32, q[0] + n[v * 3] * d, q[1] + n[v * 3 + 1] * d, q[2] + n[v * 3 + 2] * d);
                } else {
                    let mut r = q;
                    r[k as usize] += d;
                    m.set_pos(v as i32, r[0], r[1], r[2]);
                }
            }
            m
        }
        "relief" => {
            let pattern = param_str(p, "pattern", "knurl");
            let pic = pattern == "picture";
            let has_image = matches!(reference, Some(RefData::Picture(_)));
            let loading = matches!(reference, Some(RefData::Loading));
            if pic && !has_image && !loading {
                notes.push("relief_picture".to_string());
            }
            let image = if pic {
                match reference {
                    Some(RefData::Picture(im)) => Some(im),
                    _ => None,
                }
            } else {
                None
            };
            let r = crate::mesh_relief::relief(mesh, p, image);
            if r.no_uv {
                notes.push("relief_uv".to_string());
            }
            info["ball"] = match &r.ball {
                Some(b) => serde_json::json!({"adjust": b.adjust, "far": b.far, "periods": b.periods}),
                None => serde_json::Value::Null,
            };
            let size = param_num(p, "size", 0.005);
            info["edge"] = serde_json::json!(r.edge);
            info["longest"] = serde_json::json!(r.longest);
            info["coarse"] = serde_json::json!(r.edge > crate::mesh_relief::coarse_limit(pattern, size) * (1.0 + 1e-9));
            r.mesh
        }
        "pattern" => {
            let r = match manifold.as_deref_mut() {
                Some(mm) => crate::mesh_pattern::pattern(mesh, p, Some(mm))?,
                None => crate::mesh_pattern::pattern(mesh, p, None)?,
            };
            for n in r.notes {
                notes.push(n);
            }
            let mut obj = serde_json::json!({
                "estimate": r.info.estimate,
                "tris": r.info.tris,
                "big": r.info.big,
                "slivers": r.info.slivers,
                "open": r.info.open,
                "pieces": r.info.pieces,
                "joined": r.info.joined,
            });
            if let Some(why) = &r.info.why {
                obj["why"] = serde_json::json!(why);
            }
            info["pattern"] = obj;
            r.mesh
        }
        "weld" => {
            let mut m = mesh.clone_mesh();
            crate::mesh_ops::merge_by_distance(&mut m, param_num(p, "dist", 0.001), None);
            m
        }
        "decimate" => {
            let ratio = param_num(p, "ratio", 0.5);
            if ratio >= 1.0 {
                mesh.clone_mesh()
            } else {
                let (pos, tri) = triangles_of(mesh);
                let target = ((tri.len() as f64 / 3.0) * ratio).round().max(4.0) as usize;
                let r = decimate_tris(&pos, &tri, target, &DecimateOpts::default());
                from_tris(&r.pos, &r.tri, 30.0)?
            }
        }
        "smooth" => {
            let mut m = mesh.clone_mesh();
            let vs: Vec<i32> = (0..m.nv as i32).filter(|&v| !m.vert_dead(v)).collect();
            crate::mesh_ops::smooth_verts(&mut m, &vs, param_num(p, "factor", 0.5), param_num(p, "repeat", 1.0).max(1.0) as usize);
            m
        }
        "lattice" => match reference {
            Some(RefData::Lattice { res, min, max, disp }) => {
                let cage = Lattice { res: *res, min: *min, max: *max, disp };
                let mut m = mesh.clone_mesh();
                for v in 0..m.nv {
                    if m.vert_dead(v as i32) {
                        continue;
                    }
                    let q = m.pos(v as i32);
                    let d = lattice_displace(q, &cage);
                    m.set_pos(v as i32, q[0] + d[0], q[1] + d[1], q[2] + d[2]);
                }
                m
            }
            _ => {
                notes.push("lattice_cage".to_string());
                mesh.clone_mesh()
            }
        },
        "curve" => match reference {
            Some(RefData::Curve { pts }) if pts.len() >= 2 => {
                let f = curve_frames(pts);
                let k = axis_index(param_str(p, "axis", "x"), 0);
                let i1 = (k + 1) % 3;
                let i2 = (k + 2) % 3;
                let mut m = mesh.clone_mesh();
                for v in 0..m.nv {
                    if m.vert_dead(v as i32) {
                        continue;
                    }
                    let q = m.pos(v as i32);
                    let fr = f.at(q[k]);
                    let r = add3(fr.p, add3(mul3(fr.b, -q[i1]), mul3(fr.n, q[i2])));
                    m.set_pos(v as i32, r[0], r[1], r[2]);
                }
                m
            }
            _ => {
                notes.push("curve_ref".to_string());
                mesh.clone_mesh()
            }
        },
        "deform" => {
            let kind = param_str(p, "kind", "twist");
            let k = axis_index(param_str(p, "axis", "z"), 2);
            let i1 = (k + 1) % 3;
            let i2 = (k + 2) % 3;
            let angle = param_num(p, "angle", 90.0);
            let factor = param_num(p, "factor", if kind == "stretch" { 0.0 } else { 1.0 });
            let lo = param_num(p, "lo", 0.0);
            let hi = param_num(p, "hi", 1.0);
            let lock_a = param_bool(p, "lockA", false);
            let lock_b = param_bool(p, "lockB", false);
            let mut m = mesh.clone_mesh();
            let ang = if kind == "twist" || kind == "bend" { angle } else { 0.0 };
            let none = if kind == "taper" {
                factor == 1.0
            } else if kind == "stretch" {
                factor == 0.0
            } else {
                ang == 0.0
            };
            let mut t0 = f64::INFINITY;
            let mut t1 = f64::NEG_INFINITY;
            for v in 0..m.nv {
                if m.vert_dead(v as i32) {
                    continue;
                }
                let t = m.pos(v as i32)[k];
                if t < t0 {
                    t0 = t;
                }
                if t > t1 {
                    t1 = t;
                }
            }
            if !(t1 - t0 > 1e-12) {
                notes.push("deform_flat".to_string());
                m
            } else if none {
                m
            } else {
                let len = t1 - t0;
                let a0 = t0 + lo * len;
                let a1 = t0 + hi * len;
                let w = a1 - a0;
                let th = (ang * core::f64::consts::PI) / 180.0;
                let g = 1.0 / (1.0 + factor).sqrt();
                for v in 0..m.nv {
                    if m.vert_dead(v as i32) {
                        continue;
                    }
                    let o = m.pos(v as i32);
                    let t = o[k];
                    let a = o[i1];
                    let b = o[i2];
                    let s = if w > 1e-12 {
                        ((t - a0) / w).clamp(0.0, 1.0)
                    } else if t >= a0 {
                        1.0
                    } else {
                        0.0
                    };
                    let mut nt = t;
                    let mut na = a;
                    let mut nb = b;
                    if kind == "twist" {
                        let f = th * s;
                        let c = f.jcos();
                        let sn = f.jsin();
                        na = a * c - b * sn;
                        nb = a * sn + b * c;
                    } else if kind == "taper" {
                        let f = 1.0 + (factor - 1.0) * s;
                        na = a * f;
                        nb = b * f;
                    } else if kind == "stretch" {
                        let e = 1.0 + factor;
                        let c = if t >= a0 - 1e-12 { g } else { 1.0 };
                        nt = a0 + (t.clamp(a0, a1) - a0) * e + if t < a0 { t - a0 } else { 0.0 } + if t > a1 { t - a1 } else { 0.0 };
                        na = a * c;
                        nb = b * c;
                    } else if w > 1e-12 {
                        // bend: the axis onto a circular arc of angle th over a0..a1 (length kept), curling towards the
                        // first other axis; outside it carries on straight
                        let r = w / th;
                        let u = (t - a0).clamp(0.0, w);
                        let ph = u / r;
                        let rr = r - a;
                        nt = a0 + rr * ph.jsin();
                        na = r - rr * ph.jcos();
                        if t < a0 {
                            nt += t - a0;
                        } else if t > a1 {
                            nt += (t - a1) * th.jcos();
                            na += (t - a1) * th.jsin();
                        }
                    }
                    if lock_a {
                        na = a;
                    }
                    if lock_b {
                        nb = b;
                    }
                    let mut r = [0.0; 3];
                    r[k] = nt;
                    r[i1] = na;
                    r[i2] = nb;
                    m.set_pos(v as i32, r[0], r[1], r[2]);
                }
                m
            }
        }
        "shrinkwrap" => match reference {
            Some(RefData::Object { pos, tri }) => {
                let near = NearestOnTris::new(pos, tri);
                let offset = param_num(p, "offset", 0.0);
                let mut m = mesh.clone_mesh();
                let n = crate::mesh_ops::vertex_normals(&m, None);
                for v in 0..m.nv {
                    if m.vert_dead(v as i32) {
                        continue;
                    }
                    let q = m.pos(v as i32);
                    if let Some(hit) = near.nearest(q) {
                        let r = [hit.q[0] + n[v * 3] * offset, hit.q[1] + n[v * 3 + 1] * offset, hit.q[2] + n[v * 3 + 2] * offset];
                        m.set_pos(v as i32, r[0], r[1], r[2]);
                    }
                }
                m
            }
            _ => {
                notes.push("shrinkwrap_target".to_string());
                mesh.clone_mesh()
            }
        },
        _ => mesh.clone_mesh(),
    };
    Ok(ApplyOut { mesh: out, notes, info })
}

/// `evaluate(mesh, mods, {render, refs, manifold, upTo, budget})`: the stack applied in turn (only modifiers that are
/// on and on for the view or the render as asked). `up_to` is the last modifier index applied (JS `upTo`; None is
/// Infinity).
pub fn evaluate<'a, 'b>(
    mesh: &Mesh,
    mods: &[ModSpec],
    render: bool,
    refs: &HashMap<usize, RefData>,
    mut manifold: Option<ManifoldRef<'a, 'b>>,
    up_to: Option<usize>,
    budget: f64,
) -> Result<EvalOut, &'static str> {
    let mut cur: Option<Mesh> = None;
    let mut notes: Vec<String> = Vec::new();
    let mut info: Vec<serde_json::Value> = Vec::new();
    for (i, m) in mods.iter().enumerate() {
        if up_to.is_some_and(|u| i > u) || !m.on || !(if render { m.render } else { m.view }) {
            continue;
        }
        let base: &Mesh = cur.as_ref().unwrap_or(mesh);
        let r = apply_mod(base, m, render, refs.get(&i), manifold.as_mut().map(|x| &mut **x), budget)?;
        notes.extend(r.notes);
        while info.len() <= i {
            info.push(serde_json::Value::Null);
        }
        info[i] = r.info;
        cur = Some(r.mesh);
    }
    let out = match cur {
        Some(m) => m,
        None => mesh.clone_mesh(),
    };
    Ok(EvalOut { mesh: out, notes, info })
}

// ---- the pure helpers of mesh/mod-eval.js ----

/// Faces (in times out) up to which a stack runs at once on the page; above it the pool takes it.
pub const INLINE_FACES: usize = 40_000;
/// Faces per mesh the view takes before Subdivision's adaptive level comes down, by compute's real-time tier.
pub const VIEW_FACES: [(&str, usize); 3] = [("high", 4_000_000), ("medium", 1_000_000), ("low", 300_000)];

/// A lattice cage's description: the grid resolution, the rest box and the grid point vertex ids.
#[derive(Clone, Debug, PartialEq)]
pub struct Cage {
    pub res: [usize; 3],
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub ids: std::collections::BTreeMap<String, i32>,
}

#[allow(clippy::too_many_arguments)]
fn cage_point(
    i: usize,
    j: usize,
    k: usize,
    grid: &[usize; 3],
    min: [f64; 3],
    max: [f64; 3],
    pts: &mut Vec<[f64; 3]>,
    ids: &mut std::collections::BTreeMap<String, i32>,
    at: &mut HashMap<String, i32>,
) -> i32 {
    let key = format!("{i},{j},{k}");
    if let Some(&v) = at.get(&key) {
        return v;
    }
    let v = pts.len() as i32;
    at.insert(key.clone(), v);
    ids.insert(key, v);
    let f = |a: f64, b: f64, x: usize, n: usize| a + (b - a) * x as f64 / (n - 1) as f64;
    pts.push([f(min[0], max[0], i, grid[0]), f(min[1], max[1], j, grid[1]), f(min[2], max[2], k, grid[2])]);
    v
}

/// `makeLattice(mesh, res, {pad})`: a cage round a mesh's bounds — the surface of a res grid (a box of quads) and its
/// description.
pub fn make_lattice(mesh: &Mesh, res: [f64; 3], pad: f64) -> Result<(Mesh, Cage), &'static str> {
    let b = mesh.bounds().unwrap_or(crate::mesh_ws::Bounds { min: [0.0, 0.0, 0.0], max: [1.0, 1.0, 1.0] });
    let size = [(b.max[0] - b.min[0]).max(1e-6), (b.max[1] - b.min[1]).max(1e-6), (b.max[2] - b.min[2]).max(1e-6)];
    let d = size[0].max(size[1]).max(size[2]) * pad;
    let min = [b.min[0] - d, b.min[1] - d, b.min[2] - d];
    let max = [b.max[0] + d, b.max[1] + d, b.max[2] + d];
    let r = |x: f64| -> usize {
        let v = if x.is_finite() { x.round() } else { 2.0 };
        v.clamp(2.0, 8.0) as usize
    };
    let grid = [r(res[0]), r(res[1]), r(res[2])];
    let (nx, ny, nz) = (grid[0], grid[1], grid[2]);
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let mut ids: std::collections::BTreeMap<String, i32> = std::collections::BTreeMap::new();
    let mut at: HashMap<String, i32> = HashMap::new();
    let p_of = |i: usize,
                j: usize,
                k: usize,
                pts: &mut Vec<[f64; 3]>,
                ids: &mut std::collections::BTreeMap<String, i32>,
                at: &mut HashMap<String, i32>|
     -> i32 { cage_point(i, j, k, &grid, min, max, pts, ids, at) };
    let mut faces: Vec<Vec<i32>> = Vec::new();
    for j in 0..ny - 1 {
        for k in 0..nz - 1 {
            faces.push(vec![
                p_of(0, j, k, &mut pts, &mut ids, &mut at),
                p_of(0, j, k + 1, &mut pts, &mut ids, &mut at),
                p_of(0, j + 1, k + 1, &mut pts, &mut ids, &mut at),
                p_of(0, j + 1, k, &mut pts, &mut ids, &mut at),
            ]);
            faces.push(vec![
                p_of(nx - 1, j, k, &mut pts, &mut ids, &mut at),
                p_of(nx - 1, j + 1, k, &mut pts, &mut ids, &mut at),
                p_of(nx - 1, j + 1, k + 1, &mut pts, &mut ids, &mut at),
                p_of(nx - 1, j, k + 1, &mut pts, &mut ids, &mut at),
            ]);
        }
    }
    for i in 0..nx - 1 {
        for k in 0..nz - 1 {
            faces.push(vec![
                p_of(i, 0, k, &mut pts, &mut ids, &mut at),
                p_of(i + 1, 0, k, &mut pts, &mut ids, &mut at),
                p_of(i + 1, 0, k + 1, &mut pts, &mut ids, &mut at),
                p_of(i, 0, k + 1, &mut pts, &mut ids, &mut at),
            ]);
            faces.push(vec![
                p_of(i, ny - 1, k, &mut pts, &mut ids, &mut at),
                p_of(i, ny - 1, k + 1, &mut pts, &mut ids, &mut at),
                p_of(i + 1, ny - 1, k + 1, &mut pts, &mut ids, &mut at),
                p_of(i + 1, ny - 1, k, &mut pts, &mut ids, &mut at),
            ]);
        }
    }
    for i in 0..nx - 1 {
        for j in 0..ny - 1 {
            faces.push(vec![
                p_of(i, j, 0, &mut pts, &mut ids, &mut at),
                p_of(i, j + 1, 0, &mut pts, &mut ids, &mut at),
                p_of(i + 1, j + 1, 0, &mut pts, &mut ids, &mut at),
                p_of(i + 1, j, 0, &mut pts, &mut ids, &mut at),
            ]);
            faces.push(vec![
                p_of(i, j, nz - 1, &mut pts, &mut ids, &mut at),
                p_of(i + 1, j, nz - 1, &mut pts, &mut ids, &mut at),
                p_of(i + 1, j + 1, nz - 1, &mut pts, &mut ids, &mut at),
                p_of(i, j + 1, nz - 1, &mut pts, &mut ids, &mut at),
            ]);
        }
    }
    let mut cage = Mesh::from_lists(&pts, &faces)?;
    for h in 0..cage.nh as i32 {
        cage.set_edge_flag(h, crate::mesh_ws::FL_SHARP, true);
    }
    Ok((cage, Cage { res: grid, min, max, ids }))
}

fn parse_cage_key(key: &str) -> Option<(usize, usize, usize)> {
    let b = key.as_bytes();
    if b.len() != 5 || b.get(1) != Some(&b',') || b.get(3) != Some(&b',') {
        return None;
    }
    let d = |c: Option<&u8>| -> Option<usize> {
        match c {
            Some(&c) if c.is_ascii_digit() => Some(usize::from(c - b'0')),
            _ => None,
        }
    };
    Some((d(b.first())?, d(b.get(2))?, d(b.get(4))?))
}

/// `cleanLattice(x, mesh)`: a cage's description from a file (untrusted): res 2…8, finite boxes, ids naming vertices
/// of `mesh` on the grid's surface.
pub fn clean_lattice(x: &serde_json::Value, mesh: Option<&Mesh>) -> Option<Cage> {
    let obj = x.as_object()?;
    let res_a = obj.get("res")?.as_array()?;
    if res_a.len() != 3 {
        return None;
    }
    let mut res = [0usize; 3];
    for (i, slot) in res.iter_mut().enumerate() {
        let v = res_a.get(i)?.as_f64()?;
        if !v.is_finite() {
            return None;
        }
        let r = v.round();
        if !(2.0..=8.0).contains(&r) {
            return None;
        }
        *slot = r as usize;
    }
    let v3 = |k: &str| -> Option<[f64; 3]> {
        let a = obj.get(k)?.as_array()?;
        if a.len() != 3 {
            return None;
        }
        let mut out = [0.0; 3];
        for (i, slot) in out.iter_mut().enumerate() {
            let v = a.get(i)?.as_f64()?;
            if !v.is_finite() || v.abs() >= 1e7 {
                return None;
            }
            *slot = v;
        }
        Some(out)
    };
    let min = v3("min")?;
    let max = v3("max")?;
    let ids_o = obj.get("ids")?.as_object()?;
    let nv = mesh.map(|m| m.nv).unwrap_or(0) as f64;
    let mut ids: std::collections::BTreeMap<String, i32> = std::collections::BTreeMap::new();
    for (key, val) in ids_o.iter().take(600) {
        let Some((i, j, k)) = parse_cage_key(key) else { continue };
        if i >= res[0] || j >= res[1] || k >= res[2] {
            continue;
        }
        let Some(v) = val.as_f64() else { continue };
        if v.fract() != 0.0 || v < 0.0 || v >= nv {
            continue;
        }
        ids.insert(key.clone(), v as i32);
    }
    Some(Cage { res, min, max, ids })
}
