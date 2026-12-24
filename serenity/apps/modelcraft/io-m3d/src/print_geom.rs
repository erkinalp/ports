//! print-geom.js — rays and distances on a printer mesh (modelcraft-v0.16.0), shared by the supports preview, the
//! wall-thickness check and hollowing; ported here for print-split's inside tests and connector clearance probes.
//!
//! A printer mesh is [`crate::print3d::Mesh`]: millimetres, Z up, triangles wound counter-clockwise seen from
//! outside (weld first so corners are shared).
//!
//!   tri_mesh(mesh)                          → T = {p, i, nt, n (unit normals, 3 per triangle), a (areas),
//!                                              tree (cc_m3d::bvh::BoxTree), lo, hi, size}
//!   ray_nearest(T, o, d, tmin, tmax, skip, hit) → the distance to the nearest triangle the ray meets with
//!                                              tmin < t ≤ tmax (−1: none); hit.tri = that triangle, hit.back = 1
//!                                              when the ray meets its back (the ray is inside the solid there)
//!   nearest_dist(T, x, y, z, r)             → the distance from a point to the nearest triangle within r
//!                                              (infinity when none)
//!   tri_point_dist2(T, t, x, y, z)          → the squared distance from a point to triangle t
//!
//! The reference keeps the traversal stack on T (an `Int32Array` that grows); here each query uses a local stack,
//! same traversal order and arithmetic.

use cc_m3d::bvh::BoxTree;

use crate::print3d::Mesh;

/// What `rayNearest` writes into its `hit` object.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RayHit {
    pub tri: i32,
    pub back: bool,
}

/// `triMesh(mesh)`: the mesh's triangles, normals, areas, boxes and box tree.
pub struct TriMesh {
    pub p: Vec<f64>,
    pub i: Vec<u32>,
    pub nt: usize,
    pub n: Vec<f64>,
    pub a: Vec<f64>,
    pub boxes: Vec<f64>,
    tree: BoxTree,
    pub lo: [f64; 3],
    pub hi: [f64; 3],
    pub size: [f64; 3],
}

#[inline]
fn at_or_nan(v: &[f64], i: usize) -> f64 {
    v.get(i).copied().unwrap_or(f64::NAN)
}

/// `triMesh(mesh)`.
pub fn tri_mesh(mesh: &Mesh) -> TriMesh {
    let p = mesh.positions.clone();
    let i = mesh.indices.clone();
    let nt = i.len() / 3;
    let mut n = vec![0.0f64; nt * 3];
    let mut a = vec![0.0f64; nt];
    let mut boxes = vec![0.0f64; nt * 6];
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let ix = |k: usize| -> usize { usize::try_from(i.get(k).copied().unwrap_or(0)).unwrap_or(0).saturating_mul(3) };
    for t in 0..nt {
        let (va, vb, vc) = (ix(t * 3), ix(t * 3 + 1), ix(t * 3 + 2));
        let ux = at_or_nan(&p, vb) - at_or_nan(&p, va);
        let uy = at_or_nan(&p, vb + 1) - at_or_nan(&p, va + 1);
        let uz = at_or_nan(&p, vb + 2) - at_or_nan(&p, va + 2);
        let vx = at_or_nan(&p, vc) - at_or_nan(&p, va);
        let vy = at_or_nan(&p, vc + 1) - at_or_nan(&p, va + 1);
        let vz = at_or_nan(&p, vc + 2) - at_or_nan(&p, va + 2);
        let (nx, ny, nz) = (uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx);
        let l = nx.hypot(ny).hypot(nz);
        a[t] = l / 2.0;
        if l != 0.0 && !l.is_nan() {
            n[t * 3] = nx / l;
            n[t * 3 + 1] = ny / l;
            n[t * 3 + 2] = nz / l;
        }
        for k in 0..3 {
            let (x, y, z) = (at_or_nan(&p, va + k), at_or_nan(&p, vb + k), at_or_nan(&p, vc + k));
            let mn = x.min(y).min(z);
            let mx = x.max(y).max(z);
            boxes[t * 6 + k] = mn;
            boxes[t * 6 + 3 + k] = mx;
            if mn < lo[k] {
                lo[k] = mn;
            }
            if mx > hi[k] {
                hi[k] = mx;
            }
        }
    }
    let tree = BoxTree::new(&boxes);
    TriMesh { p, i, nt, n, a, boxes, tree, lo, hi, size: [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]] }
}

/// The reference's `slab(b, o, ox, oy, oz, ix, iy, iz, t0, t1)`: does the ray cross the box within `[t0, t1]`?
#[allow(clippy::too_many_arguments)]
fn slab(b: &[f64], off: usize, ox: f64, oy: f64, oz: f64, ix: f64, iy: f64, iz: f64, mut t0: f64, mut t1: f64) -> bool {
    for a in 0..3 {
        let og = if a == 0 {
            ox
        } else if a == 1 {
            oy
        } else {
            oz
        };
        let inv = if a == 0 {
            ix
        } else if a == 1 {
            iy
        } else {
            iz
        };
        let blo = b.get(off + a).copied().unwrap_or(f64::NAN);
        let bhi = b.get(off + 3 + a).copied().unwrap_or(f64::NAN);
        let mut n = (blo - og) * inv;
        let mut f = (bhi - og) * inv;
        if n.is_nan() || f.is_nan() {
            if og < blo || og > bhi {
                return false;
            }
            continue;
        }
        if n > f {
            std::mem::swap(&mut n, &mut f);
        }
        if n > t0 {
            t0 = n;
        }
        if f < t1 {
            t1 = f;
        }
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// `rayNearest(T, o, d, tmin, tmax, skip, hit)`: the nearest hit distance, or −1 when the ray meets nothing in
/// `(tmin, tmax]`. `hit`, when given, receives the triangle and whether its back was met.
#[allow(clippy::too_many_arguments)]
pub fn ray_nearest(t: &TriMesh, o: [f64; 3], d: [f64; 3], tmin: f64, tmax: f64, skip: Option<usize>, mut hit: Option<&mut RayHit>) -> f64 {
    let (nb, kid, idx) = t.tree.arrays();
    if t.tree.n == 0 {
        return -1.0;
    }
    let (ox, oy, oz) = (o[0], o[1], o[2]);
    let (dx, dy, dz) = (d[0], d[1], d[2]);
    let (ix, iy, iz) = (1.0 / dx, 1.0 / dy, 1.0 / dz);
    let mut best = tmax;
    let mut best_tri: i32 = -1;
    let mut best_back = false;
    let mut stack: Vec<i32> = Vec::with_capacity(256);
    stack.push(0);
    while let Some(id) = stack.pop() {
        let off = usize::try_from(id).unwrap_or(0).saturating_mul(6);
        if !slab(nb, off, ox, oy, oz, ix, iy, iz, tmin, best) {
            continue;
        }
        let a = kid.get((id as usize).saturating_mul(2)).copied().unwrap_or(-1);
        let c = kid.get((id as usize).saturating_mul(2).saturating_add(1)).copied().unwrap_or(0);
        if a >= 0 {
            stack.push(c);
            stack.push(a);
            continue;
        }
        let start = usize::try_from(-1 - a).unwrap_or(0);
        let end = start.saturating_add(usize::try_from(c).unwrap_or(0));
        for k in start..end {
            let tri = idx.get(k).copied().unwrap_or(0);
            let triu = usize::try_from(tri).unwrap_or(usize::MAX);
            if skip == Some(triu) || !slab(&t.boxes, triu.saturating_mul(6), ox, oy, oz, ix, iy, iz, tmin, best) {
                continue;
            }
            // Möller–Trumbore
            let p0 = usize::try_from(t.i.get(triu * 3).copied().unwrap_or(0)).unwrap_or(0) * 3;
            let p1 = usize::try_from(t.i.get(triu * 3 + 1).copied().unwrap_or(0)).unwrap_or(0) * 3;
            let p2 = usize::try_from(t.i.get(triu * 3 + 2).copied().unwrap_or(0)).unwrap_or(0) * 3;
            let e1x = at_or_nan(&t.p, p1) - at_or_nan(&t.p, p0);
            let e1y = at_or_nan(&t.p, p1 + 1) - at_or_nan(&t.p, p0 + 1);
            let e1z = at_or_nan(&t.p, p1 + 2) - at_or_nan(&t.p, p0 + 2);
            let e2x = at_or_nan(&t.p, p2) - at_or_nan(&t.p, p0);
            let e2y = at_or_nan(&t.p, p2 + 1) - at_or_nan(&t.p, p0 + 1);
            let e2z = at_or_nan(&t.p, p2 + 2) - at_or_nan(&t.p, p0 + 2);
            let hx = dy * e2z - dz * e2y;
            let hy = dz * e2x - dx * e2z;
            let hz = dx * e2y - dy * e2x;
            let det = e1x * hx + e1y * hy + e1z * hz;
            if det.abs() < 1e-14 {
                continue;
            }
            let f = 1.0 / det;
            let sx = ox - at_or_nan(&t.p, p0);
            let sy = oy - at_or_nan(&t.p, p0 + 1);
            let sz = oz - at_or_nan(&t.p, p0 + 2);
            let u = f * (sx * hx + sy * hy + sz * hz);
            if !(-1e-9..=1.0 + 1e-9).contains(&u) {
                continue;
            }
            let qx = sy * e1z - sz * e1y;
            let qy = sz * e1x - sx * e1z;
            let qz = sx * e1y - sy * e1x;
            let v = f * (dx * qx + dy * qy + dz * qz);
            if v < -1e-9 || u + v > 1.0 + 1e-9 {
                continue;
            }
            let dist = f * (e2x * qx + e2y * qy + e2z * qz);
            if dist > tmin && dist <= best {
                best = dist;
                best_tri = i32::try_from(tri).unwrap_or(i32::MAX);
                best_back = det < 0.0;
            }
        }
    }
    if best_tri < 0 {
        return -1.0;
    }
    if let Some(h) = hit.as_mut() {
        h.tri = best_tri;
        h.back = best_back;
    }
    best
}

/// Squared distance from `(x, y, z)` to triangle `tri` (Ericson, Real-Time Collision Detection § 5.1.5).
pub fn tri_point_dist2(t: &TriMesh, tri: usize, x: f64, y: f64, z: f64) -> f64 {
    let idx_at = |k: usize| -> usize { usize::try_from(t.i.get(tri * 3 + k).copied().unwrap_or(0)).unwrap_or(0).saturating_mul(3) };
    let (a, b, c) = (idx_at(0), idx_at(1), idx_at(2));
    let (ax, ay, az) = (at_or_nan(&t.p, a), at_or_nan(&t.p, a + 1), at_or_nan(&t.p, a + 2));
    let (bx, by, bz) = (at_or_nan(&t.p, b), at_or_nan(&t.p, b + 1), at_or_nan(&t.p, b + 2));
    let (cx, cy, cz) = (at_or_nan(&t.p, c), at_or_nan(&t.p, c + 1), at_or_nan(&t.p, c + 2));
    let (abx, aby, abz) = (bx - ax, by - ay, bz - az);
    let (acx, acy, acz) = (cx - ax, cy - ay, cz - az);
    let (apx, apy, apz) = (x - ax, y - ay, z - az);
    let d1 = abx * apx + aby * apy + abz * apz;
    let d2 = acx * apx + acy * apy + acz * apz;
    let (qx, qy, qz);
    if d1 <= 0.0 && d2 <= 0.0 {
        qx = ax;
        qy = ay;
        qz = az;
    } else {
        let (bpx, bpy, bpz) = (x - bx, y - by, z - bz);
        let d3 = abx * bpx + aby * bpy + abz * bpz;
        let d4 = acx * bpx + acy * bpy + acz * bpz;
        let (cpx, cpy, cpz) = (x - cx, y - cy, z - cz);
        let d5 = abx * cpx + aby * cpy + abz * cpz;
        let d6 = acx * cpx + acy * cpy + acz * cpz;
        let vc = d1 * d4 - d3 * d2;
        let vb = d5 * d2 - d1 * d6;
        let va = d3 * d6 - d5 * d4;
        if d3 >= 0.0 && d4 <= d3 {
            qx = bx;
            qy = by;
            qz = bz;
        } else if d6 >= 0.0 && d5 <= d6 {
            qx = cx;
            qy = cy;
            qz = cz;
        } else if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
            let v = d1 / (d1 - d3);
            qx = ax + abx * v;
            qy = ay + aby * v;
            qz = az + abz * v;
        } else if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
            let w = d2 / (d2 - d6);
            qx = ax + acx * w;
            qy = ay + acy * w;
            qz = az + acz * w;
        } else if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
            let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
            qx = bx + (cx - bx) * w;
            qy = by + (cy - by) * w;
            qz = bz + (cz - bz) * w;
        } else {
            let den = 1.0 / (va + vb + vc);
            let v = vb * den;
            let w = vc * den;
            qx = ax + abx * v + acx * w;
            qy = ay + aby * v + acy * w;
            qz = az + abz * v + acz * w;
        }
    }
    (x - qx) * (x - qx) + (y - qy) * (y - qy) + (z - qz) * (z - qz)
}

#[inline]
fn box_d2(b: &[f64], off: usize, x: f64, y: f64, z: f64) -> f64 {
    let g = |i: usize| b.get(i).copied().unwrap_or(f64::NAN);
    let dx = if x < g(off) {
        g(off) - x
    } else if x > g(off + 3) {
        x - g(off + 3)
    } else {
        0.0
    };
    let dy = if y < g(off + 1) {
        g(off + 1) - y
    } else if y > g(off + 4) {
        y - g(off + 4)
    } else {
        0.0
    };
    let dz = if z < g(off + 2) {
        g(off + 2) - z
    } else if z > g(off + 5) {
        z - g(off + 5)
    } else {
        0.0
    };
    dx * dx + dy * dy + dz * dz
}

/// `nearestDist(T, x, y, z, r)`: the distance to the nearest triangle within `r`, or infinity when none.
pub fn nearest_dist(t: &TriMesh, x: f64, y: f64, z: f64, r: f64) -> f64 {
    let (nb, kid, idx) = t.tree.arrays();
    if t.tree.n == 0 {
        return f64::INFINITY;
    }
    let mut best2 = r * r;
    let mut found = false;
    let mut stack: Vec<i32> = Vec::with_capacity(256);
    stack.push(0);
    while let Some(id) = stack.pop() {
        let idu = usize::try_from(id).unwrap_or(0);
        if box_d2(nb, idu.saturating_mul(6), x, y, z) > best2 {
            continue;
        }
        let a = kid.get(idu.saturating_mul(2)).copied().unwrap_or(-1);
        let c = kid.get(idu.saturating_mul(2).saturating_add(1)).copied().unwrap_or(0);
        if a >= 0 {
            stack.push(c);
            stack.push(a);
            continue;
        }
        let start = usize::try_from(-1 - a).unwrap_or(0);
        let end = start.saturating_add(usize::try_from(c).unwrap_or(0));
        for k in start..end {
            let tri = idx.get(k).copied().unwrap_or(0);
            let triu = usize::try_from(tri).unwrap_or(usize::MAX);
            if box_d2(&t.boxes, triu.saturating_mul(6), x, y, z) > best2 {
                continue;
            }
            let d2 = tri_point_dist2(t, triu, x, y, z);
            if d2 <= best2 {
                best2 = d2;
                found = true;
            }
        }
    }
    if found { best2.sqrt() } else { f64::INFINITY }
}
