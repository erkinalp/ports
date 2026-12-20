//! mesh/uv.js (0.7 MD.5; 0.14 MW.141) — UV tools for ModelCraft's meshes. UVs live in the mesh's `uv` corner layer (one
//! [u, v] per face corner) or a second layer (`uv.1`); every function writes through the mesh. Ported from
//! `modelcraft-v0.14.0/app/mesh/uv.js`: seams (markSeams, clearSeams, seamsFromSharp, seamsFromIslands), islands and
//! wedges, LSCM (CGLS with column scaling) and ABF (Newton on the angle constraints' Schur complement by PCG),
//! unwrap (angle/conformal, pins and first guess, packed or not), projections (box, cylinder, sphere, view), uvIslands,
//! bestAngle, pack (shelves with margins or the exact gap packer), stretch (singular values), the second set
//! (overlaps, checkSet, copyFirstToSecond, removeSecondSet, makeSecondSet with charts and flat fallbacks).

use std::collections::{HashMap, HashSet};

use crate::js;
use crate::jsmath::JsMath;
use crate::mesh_ws::{AttrType, Domain, FL_HIDE, FL_SEAM, FL_SHARP, Mesh};

const TAU: f64 = core::f64::consts::PI * 2.0;
const EPS_UV: f64 = 1e-7;
/// the second UV set (for baked light)
pub const SECOND: &str = "uv.1";
const OV_EPS: f64 = 1e-6;

fn pos(m: &Mesh, h: i32) -> [f64; 3] {
    m.pos(m.half_edge_vertex(h))
}
fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len3(a: [f64; 3]) -> f64 {
    js::hypot3(a[0], a[1], a[2])
}
fn norm3(a: [f64; 3]) -> [f64; 3] {
    let l = len3(a);
    if l > 0.0 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.0, 0.0, 0.0] }
}

fn face_list(m: &Mesh, faces: Option<&[i32]>, hidden: bool) -> Vec<i32> {
    let use_f = |f: i32| -> bool { if hidden { !m.face_dead(f) } else { !m.face_dead(f) && !m.face_flag(f, FL_HIDE) } };
    if let Some(fs) = faces
        && !fs.is_empty()
    {
        return fs.iter().copied().filter(|&f| use_f(f)).collect();
    }
    (0..m.nf as i32).filter(|&f| use_f(f)).collect()
}
fn ensure_uv(m: &mut Mesh, layer: &str) {
    if !m.has_attr(layer) {
        let _ = m.add_attr(layer, Domain::Corner, 2, AttrType::F32, 0.0);
    }
}
fn put_uv(m: &mut Mesh, h: i32, u: f64, v: f64, layer: &str) {
    // the UV layer is an F32 attribute: the value is rounded to 32 bits when stored, as the JS Float32Array does
    let _ = m.set_attr(layer, h, &[(u as f32) as f64, (v as f32) as f64]);
}
/// The UV layer read back as 32-bit values (the corner of an island is the stored f32).
fn read_uv(m: &Mesh, layer: &str) -> Option<Vec<f64>> {
    m.attr_array(layer).map(|a| a.iter().map(|x| (*x as f32) as f64).collect())
}
fn same_uv(uv: &[f64], a: i32, b: i32) -> bool {
    let (au, av) = (uv.get(a as usize * 2).copied().unwrap_or(0.0), uv.get(a as usize * 2 + 1).copied().unwrap_or(0.0));
    let (bu, bv) = (uv.get(b as usize * 2).copied().unwrap_or(0.0), uv.get(b as usize * 2 + 1).copied().unwrap_or(0.0));
    (au - bu).abs() <= EPS_UV && (av - bv).abs() <= EPS_UV
}
/// Do the two faces of edge h / t share both ends' UVs? (h runs a→b in its face, t b→a: a's corners are h and next(t).)
fn uv_joined(m: &Mesh, uv: &[f64], h: i32, t: i32) -> bool {
    same_uv(uv, h, m.half_edge_next(t)) && same_uv(uv, m.half_edge_next(h), t)
}

// ---- seams ----
/// `markSeams(m, edges, on)`: mark the edges as seams (both halves).
pub fn mark_seams(m: &mut Mesh, edges: &[i32], on: bool) -> usize {
    for &h in edges {
        m.set_edge_flag(h, FL_SEAM, on);
    }
    edges.len()
}
/// `clearSeams(m)`: remove every seam → the number cleared (one per edge).
pub fn clear_seams(m: &mut Mesh) -> usize {
    let mut n = 0usize;
    for h in 0..m.nh as i32 {
        if !m.he_dead(h) && m.edge_flag(h, FL_SEAM) && m.edge_of(h) == h {
            m.set_edge_flag(h, FL_SEAM, false);
            n += 1;
        }
    }
    n
}
/// Seams on sharp edges: marked sharp, or where the faces meet at more than `deg` degrees.
pub fn seams_from_sharp(m: &mut Mesh, deg: f64) -> usize {
    let lim = (deg * core::f64::consts::PI / 180.0).jcos();
    let mut n = 0usize;
    for h in 0..m.nh as i32 {
        let t = m.half_edge_twin(h);
        if m.he_dead(h) || t < 0 || m.edge_of(h) != h {
            continue;
        }
        let a = m.face_normal(m.half_edge_face(h));
        let b = m.face_normal(m.half_edge_face(t));
        if m.edge_flag(h, FL_SHARP) || dot3(a, b) < lim {
            if !m.edge_flag(h, FL_SEAM) {
                m.set_edge_flag(h, FL_SEAM, true);
                n += 1;
            }
        }
    }
    n
}
/// Seams where the UVs already break (the borders of the UV islands).
pub fn seams_from_islands(m: &mut Mesh, layer: &str) -> usize {
    let Some(uv) = read_uv(m, layer) else { return 0 };
    let mut n = 0usize;
    for h in 0..m.nh as i32 {
        let t = m.half_edge_twin(h);
        if m.he_dead(h) || t < 0 || m.edge_of(h) != h || m.edge_flag(h, FL_SEAM) {
            continue;
        }
        if !uv_joined(m, &uv, h, t) {
            m.set_edge_flag(h, FL_SEAM, true);
            n += 1;
        }
    }
    n
}

// ---- islands and wedges ----
#[derive(Clone, Debug)]
pub struct Island {
    pub faces: Vec<i32>,
    /// the wedge index of each half-edge
    pub wedges: Vec<i32>,
    pub n_w: usize,
    /// 1 for a wedge on the island's border (seam, open edge or edge of the set)
    pub boundary: Vec<u8>,
    pub closed: bool,
}

/// `islands(m, faces, {hidden})`: islands of `faces` cut at seams, open edges and the edge of the set; the corners round
/// one vertex that are not split by a seam are one wedge.
pub fn islands(m: &Mesh, faces: Option<&[i32]>, hidden: bool) -> Vec<Island> {
    let list = face_list(m, faces, hidden);
    let mut in_set = vec![-1i32; m.nf];
    for &f in &list {
        if (f as usize) < in_set.len() {
            in_set[f as usize] = 0;
        }
    }
    let mut isl_of = vec![-1i32; m.nf];
    let mut out: Vec<Island> = Vec::new();
    let crosses = |h: i32| -> bool {
        let t = m.half_edge_twin(h);
        t >= 0 && !m.edge_flag(h, FL_SEAM) && in_set.get(m.half_edge_face(t) as usize).copied().unwrap_or(-1) >= 0
    };
    for &f0 in &list {
        if isl_of[f0 as usize] >= 0 {
            continue;
        }
        let id = out.len() as i32;
        let mut fs = vec![f0];
        isl_of[f0 as usize] = id;
        let mut i = 0usize;
        while i < fs.len() {
            for h in m.face_corners(fs[i]) {
                if crosses(h) {
                    let g = m.half_edge_face(m.half_edge_twin(h));
                    if g >= 0 && isl_of[g as usize] < 0 {
                        isl_of[g as usize] = id;
                        fs.push(g);
                    }
                }
            }
            i += 1;
        }
        out.push(Island { faces: fs, wedges: Vec::new(), n_w: 0, boundary: Vec::new(), closed: false });
    }
    // wedges: union of corners across the island's inner edges
    let mut parent: Vec<usize> = (0..m.nh).collect();
    fn find(parent: &mut [usize], mut x: usize) -> usize {
        while parent[x] != x {
            let p = parent[x];
            parent[x] = parent[p];
            x = parent[x];
        }
        x
    }
    let join = |parent: &mut Vec<usize>, a: i32, b: i32| {
        if a < 0 || b < 0 {
            return;
        }
        let (a, b) = (find(parent, a as usize), find(parent, b as usize));
        if a != b {
            parent[b] = a;
        }
    };
    for &f in &list {
        for h in m.face_corners(f) {
            if crosses(h) {
                let t = m.half_edge_twin(h);
                join(&mut parent, h, m.half_edge_next(t));
                join(&mut parent, m.half_edge_next(h), t);
            }
        }
    }
    for isl_i in out.iter_mut() {
        let mut w = vec![-1i32; m.nh];
        let mut roots: Vec<(usize, usize)> = Vec::new();
        for &f in &isl_i.faces {
            for h in m.face_corners(f) {
                let r = find(&mut parent, h as usize);
                let k = match roots.iter().position(|(rr, _)| *rr == r) {
                    Some(p) => roots[p].1,
                    None => {
                        let k = roots.len();
                        roots.push((r, k));
                        k
                    }
                };
                w[h as usize] = k as i32;
            }
        }
        let mut boundary = vec![0u8; roots.len()];
        for &f in &isl_i.faces {
            for h in m.face_corners(f) {
                if !crosses(h) {
                    let a = w[h as usize];
                    let b = w[m.half_edge_next(h) as usize];
                    if a >= 0 && (a as usize) < boundary.len() {
                        boundary[a as usize] = 1;
                    }
                    if b >= 0 && (b as usize) < boundary.len() {
                        boundary[b as usize] = 1;
                    }
                }
            }
        }
        isl_i.closed = !boundary.iter().any(|x| *x != 0);
        isl_i.wedges = w;
        isl_i.n_w = roots.len();
        isl_i.boundary = boundary;
    }
    out
}

// ---- a sparse least-squares solve (CGLS with column scaling) ----
struct Row {
    c: Vec<usize>,
    v: Vec<f64>,
    b: f64,
}
fn dot_slice(a: &[f64], b: &[f64]) -> f64 {
    let mut s = 0.0;
    for i in 0..a.len().min(b.len()) {
        s += a[i] * b[i];
    }
    s
}
/// Rows: [{c: cols, v: vals, b}]; n unknowns; x0 start. Minimises |A x − b|.
fn cgls(rows: &[Row], n: usize, x0: &[f64], iters: usize, tol: f64) -> Vec<f64> {
    let mut col_n = vec![0.0; n];
    for r in rows {
        for k in 0..r.c.len() {
            if let Some(slot) = col_n.get_mut(r.c[k]) {
                *slot += r.v[k] * r.v[k];
            }
        }
    }
    let d: Vec<f64> = (0..n).map(|j| if col_n[j] > 0.0 { 1.0 / col_n[j].sqrt() } else { 0.0 }).collect();
    let av = |y: &[f64], out: &mut [f64]| {
        for (i, r) in rows.iter().enumerate() {
            let mut s = 0.0;
            for k in 0..r.c.len() {
                s += r.v[k] * d[r.c[k]] * y[r.c[k]];
            }
            if i < out.len() {
                out[i] = s;
            }
        }
    };
    let atv = |z: &[f64], out: &mut [f64]| {
        out.fill(0.0);
        for (i, r) in rows.iter().enumerate() {
            let zi = z.get(i).copied().unwrap_or(0.0);
            if zi == 0.0 {
                continue;
            }
            for k in 0..r.c.len() {
                out[r.c[k]] += r.v[k] * d[r.c[k]] * zi;
            }
        }
    };
    let mut y = vec![0.0; n];
    for j in 0..n {
        y[j] = if d[j] > 0.0 { x0[j] / d[j] } else { 0.0 };
    }
    let rn = rows.len();
    let mut r = vec![0.0; rn];
    let mut q = vec![0.0; rn];
    let mut s = vec![0.0; n];
    let mut p = vec![0.0; n];
    av(&y, &mut r);
    for i in 0..rn {
        r[i] = rows[i].b - r[i];
    }
    atv(&r, &mut s);
    p.copy_from_slice(&s);
    let mut gamma = dot_slice(&s, &s);
    let g0 = gamma;
    let mut it = 0usize;
    while it < iters && gamma > tol * tol * 1.0_f64.max(g0) {
        av(&p, &mut q);
        let qq = dot_slice(&q, &q);
        if !(qq > 0.0) {
            break;
        }
        let a = gamma / qq;
        for j in 0..n {
            y[j] += a * p[j];
        }
        for i in 0..rn {
            r[i] -= a * q[i];
        }
        atv(&r, &mut s);
        let g2 = dot_slice(&s, &s);
        let b = g2 / gamma;
        gamma = g2;
        for j in 0..n {
            p[j] = s[j] + b * p[j];
        }
        it += 1;
    }
    (0..n).map(|j| y[j] * d[j]).collect()
}

/// `lscm(nW, tri, loc, pins, init)`: LSCM: wedge UVs from triangles (tri: wedge triples) with their own 2-D shapes (loc:
/// 6 numbers per triangle). Two wedges pinned; `init` a starting guess (2 per wedge).
pub fn lscm(n_w: usize, tri: &[i32], loc: &[f64], pins: &[(usize, f64, f64)], init: Option<&[f64]>) -> Vec<f64> {
    let mut pinned: Vec<(usize, [f64; 2])> = Vec::new();
    for &(w, u, v) in pins {
        if let Some(e) = pinned.iter_mut().find(|(ww, _)| *ww == w) {
            e.1 = [u, v];
        } else {
            pinned.push((w, [u, v]));
        }
    }
    // unknowns: the free wedges' u and v
    let mut col = vec![-1i32; n_w];
    let mut n = 0usize;
    for w in 0..n_w {
        if pinned.iter().any(|(ww, _)| *ww == w) {
            continue;
        }
        col[w] = n as i32;
        n += 1;
    }
    let mut rows: Vec<Row> = Vec::new();
    let nt = tri.len() / 3;
    for t in 0..nt {
        let x0 = loc.get(t * 6).copied().unwrap_or(0.0);
        let y0 = loc.get(t * 6 + 1).copied().unwrap_or(0.0);
        let x1 = loc.get(t * 6 + 2).copied().unwrap_or(0.0);
        let y1 = loc.get(t * 6 + 3).copied().unwrap_or(0.0);
        let x2 = loc.get(t * 6 + 4).copied().unwrap_or(0.0);
        let y2 = loc.get(t * 6 + 5).copied().unwrap_or(0.0);
        let d = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0);
        if !(d.abs() > 1e-30) {
            continue;
        }
        let s = 1.0 / d.abs().sqrt();
        let wgt = [[(x2 - x1) * s, (y2 - y1) * s], [(x0 - x2) * s, (y0 - y2) * s], [(x1 - x0) * s, (y1 - y0) * s]];
        // real part: Σ a u − b v; imaginary part: Σ b u + a v
        for part in 0..2 {
            let mut c: Vec<usize> = Vec::new();
            let mut v: Vec<f64> = Vec::new();
            let mut b = 0.0;
            for j in 0..3 {
                let w = tri[t * 3 + j].max(0) as usize;
                let [a, bb] = wgt[j];
                let cu = if part == 1 { bb } else { a };
                let cv = if part == 1 { a } else { -bb };
                if let Some((_, p)) = pinned.iter().find(|(ww, _)| *ww == w) {
                    b -= cu * p[0] + cv * p[1];
                    continue;
                }
                let cw = col.get(w).copied().unwrap_or(-1);
                if cw < 0 {
                    continue;
                }
                c.push(cw as usize * 2);
                c.push(cw as usize * 2 + 1);
                v.push(cu);
                v.push(cv);
            }
            if !c.is_empty() {
                rows.push(Row { c, v, b });
            }
        }
    }
    let mut x0 = vec![0.0; n * 2];
    if let Some(init) = init {
        for w in 0..n_w {
            let cw = col[w];
            if cw >= 0 {
                x0[cw as usize * 2] = init.get(w * 2).copied().unwrap_or(0.0);
                x0[cw as usize * 2 + 1] = init.get(w * 2 + 1).copied().unwrap_or(0.0);
            }
        }
    }
    let iters = (n * 4).clamp(400, 20000);
    let x = cgls(&rows, n * 2, &x0, iters, 1e-12);
    let mut out = vec![0.0; n_w * 2];
    for w in 0..n_w {
        if let Some((_, p)) = pinned.iter().find(|(ww, _)| *ww == w) {
            out[w * 2] = p[0];
            out[w * 2 + 1] = p[1];
        } else {
            let cw = col[w].max(0) as usize;
            out[w * 2] = x.get(cw * 2).copied().unwrap_or(0.0);
            out[w * 2 + 1] = x.get(cw * 2 + 1).copied().unwrap_or(0.0);
        }
    }
    out
}

fn pcg(a: &dyn Fn(&[f64], &mut [f64]), b: &[f64], minv: &[f64], n: usize) -> Vec<f64> {
    let (iters, tol) = (2000usize, 1e-14_f64);
    let mut x = vec![0.0; n];
    let mut r = b.to_vec();
    let mut z = vec![0.0; n];
    let mut p = vec![0.0; n];
    let mut q = vec![0.0; n];
    for i in 0..n {
        z[i] = r[i] * minv[i];
    }
    p.copy_from_slice(&z);
    let mut rz = dot_slice(&r, &z);
    let r0 = dot_slice(&r, &r).max(1e-300);
    for _ in 0..iters {
        a(&p, &mut q);
        let pq = dot_slice(&p, &q);
        if !(pq > 0.0) {
            break;
        }
        let al = rz / pq;
        for i in 0..n {
            x[i] += al * p[i];
            r[i] -= al * q[i];
        }
        if dot_slice(&r, &r) < tol * r0 {
            break;
        }
        for i in 0..n {
            z[i] = r[i] * minv[i];
        }
        let rz2 = dot_slice(&r, &z);
        let be = rz2 / rz;
        rz = rz2;
        for i in 0..n {
            p[i] = z[i] + be * p[i];
        }
    }
    x
}

/// `abfAngles(nW, tri, beta, inner)`: ABF: triangle corner angles close to the surface's own that a flat triangulation
/// can have (each triangle π, each inner wedge 2π, each inner wedge's wheel closes). → angles (3 per triangle), or None
/// when it did not settle.
pub fn abf_angles(n_w: usize, tri: &[i32], beta: &[f64], inner: &[u8]) -> Option<Vec<f64>> {
    let t_count = tri.len() / 3;
    let n = t_count * 3;
    // the corners of each inner wedge
    let mut at: Vec<Vec<usize>> = vec![Vec::new(); n_w];
    for i in 0..n {
        let w = tri.get(i).copied().unwrap_or(0).max(0) as usize;
        if w < n_w {
            at[w].push(i);
        }
    }
    let inner_w: Vec<usize> = (0..n_w).filter(|&w| inner.get(w).copied().unwrap_or(0) != 0 && at[w].len() >= 3).collect();
    let mut b = beta.to_vec();
    for &w in &inner_w {
        let s: f64 = at[w].iter().map(|&i| b[i]).sum();
        if s > 0.0 {
            for &i in &at[w] {
                b[i] *= TAU / s;
            }
        }
    }
    let mut wt = vec![0.0; n];
    for i in 0..n {
        let x = b[i];
        let clamped = if x < 1e-3 {
            1e-3
        } else if x > core::f64::consts::PI - 1e-3 {
            core::f64::consts::PI - 1e-3
        } else {
            x
        };
        b[i] = clamped;
        wt[i] = 1.0 / (b[i] * b[i]);
    }
    let mut a = b.clone();
    let r = t_count + 2 * inner_w.len();
    let mut lam = vec![0.0; r];
    let next = |i: usize| i - (i % 3) + ((i % 3) + 1) % 3;
    let prev = |i: usize| i - (i % 3) + ((i % 3) + 2) % 3;
    for iter in 0..30 {
        let mut rows: Vec<(Vec<usize>, Vec<f64>)> = Vec::new();
        let mut cvec = vec![0.0; r];
        for t in 0..t_count {
            rows.push((vec![t * 3, t * 3 + 1, t * 3 + 2], vec![1.0, 1.0, 1.0]));
            cvec[t] = a[t * 3] + a[t * 3 + 1] + a[t * 3 + 2] - core::f64::consts::PI;
        }
        for (k, &w) in inner_w.iter().enumerate() {
            let cs = at[w].clone();
            rows.push((cs.clone(), vec![1.0; cs.len()]));
            let s: f64 = cs.iter().map(|&i| a[i]).sum();
            cvec[t_count + k] = s - TAU;
        }
        for (k, &w) in inner_w.iter().enumerate() {
            let mut c: Vec<usize> = Vec::new();
            let mut v: Vec<f64> = Vec::new();
            let mut s = 0.0;
            for &i in &at[w] {
                let ni = next(i);
                let pi = prev(i);
                s += a[ni].jsin().ln() - a[pi].jsin().ln();
                c.push(ni);
                c.push(pi);
                v.push(1.0 / a[ni].jtan());
                v.push(-1.0 / a[pi].jtan());
            }
            rows.push((c, v));
            cvec[t_count + inner_w.len() + k] = s;
        }
        let mut worst = 0.0_f64;
        for x in &cvec {
            worst = worst.max(x.abs());
        }
        if worst < 1e-9 && iter > 0 {
            break;
        }
        let dinv: Vec<f64> = (0..n).map(|i| 1.0 / (2.0 * wt[i])).collect();
        let mut gl = vec![0.0; n];
        for i in 0..n {
            gl[i] = 2.0 * wt[i] * (a[i] - b[i]);
        }
        for (k, (c, v)) in rows.iter().enumerate() {
            let l = lam.get(k).copied().unwrap_or(0.0);
            if l != 0.0 {
                for j in 0..c.len() {
                    gl[c[j]] += v[j] * l;
                }
            }
        }
        let mut rhs = vec![0.0; r];
        for (k, (c, v)) in rows.iter().enumerate() {
            let mut s = 0.0;
            for j in 0..c.len() {
                s += v[j] * dinv[c[j]] * gl[c[j]];
            }
            if k < rhs.len() {
                rhs[k] = cvec[k] - s;
            }
        }
        let s_fn = |y: &[f64], out: &mut [f64]| {
            let mut tmp = vec![0.0; n];
            for (k, (c, v)) in rows.iter().enumerate() {
                let l = y.get(k).copied().unwrap_or(0.0);
                if l != 0.0 {
                    for j in 0..c.len() {
                        tmp[c[j]] += v[j] * l;
                    }
                }
            }
            for i in 0..n {
                tmp[i] *= dinv[i];
            }
            for (k, (c, v)) in rows.iter().enumerate() {
                let mut s = 0.0;
                for j in 0..c.len() {
                    s += v[j] * tmp[c[j]];
                }
                if k < out.len() {
                    out[k] = s;
                }
            }
        };
        let mut diag = vec![0.0; r];
        for (k, (c, v)) in rows.iter().enumerate() {
            let mut s = 0.0;
            for j in 0..c.len() {
                s += v[j] * v[j] * dinv[c[j]];
            }
            if k < diag.len() {
                diag[k] = if s > 0.0 { 1.0 / s } else { 0.0 };
            }
        }
        let dl = pcg(&s_fn, &rhs, &diag, r);
        let mut jt = vec![0.0; n];
        for (k, (c, v)) in rows.iter().enumerate() {
            let l = dl.get(k).copied().unwrap_or(0.0);
            if l != 0.0 {
                for j in 0..c.len() {
                    jt[c[j]] += v[j] * l;
                }
            }
        }
        let mut step = 0.0_f64;
        for i in 0..n {
            let d = -dinv[i] * (gl[i] + jt[i]);
            let mut x = a[i] + d;
            if x < 1e-4 {
                x = 1e-4;
            }
            if x > core::f64::consts::PI - 1e-4 {
                x = core::f64::consts::PI - 1e-4;
            }
            a[i] = x;
            step = step.max(d.abs());
        }
        for k in 0..r {
            lam[k] += dl.get(k).copied().unwrap_or(0.0);
        }
        if !a.iter().all(|x| x.is_finite()) {
            return None;
        }
        if step < 1e-12 {
            break;
        }
    }
    // settled?
    let mut worst = 0.0_f64;
    for t in 0..t_count {
        worst = worst.max((a[t * 3] + a[t * 3 + 1] + a[t * 3 + 2] - core::f64::consts::PI).abs());
    }
    for &w in &inner_w {
        let s: f64 = at[w].iter().map(|&i| a[i]).sum();
        worst = worst.max((s - TAU).abs());
    }
    if worst < 1e-5 { Some(a) } else { None }
}

// ---- unwrap ----
/// Corner angles of a 3-D triangle.
fn angles3(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let ang = |p: [f64; 3], q: [f64; 3], r: [f64; 3]| -> f64 {
        let u = sub3(q, p);
        let v = sub3(r, p);
        let l = len3(u) * len3(v);
        if l > 0.0 { (dot3(u, v) / l).clamp(-1.0, 1.0).jacos() } else { core::f64::consts::PI / 3.0 }
    };
    [ang(a, b, c), ang(b, c, a), ang(c, a, b)]
}
/// A triangle's own 2-D shape: A at 0, B on +x.
fn local2(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 6] {
    let ab = sub3(b, a);
    let ac = sub3(c, a);
    let l = len3(ab);
    let l = if l == 0.0 { 1e-30 } else { l };
    let x = [ab[0] / l, ab[1] / l, ab[2] / l];
    let n = cross3(ab, ac);
    let y = cross3(n, ab);
    let ly = len3(y);
    let ly = if ly == 0.0 { 1e-30 } else { ly };
    [0.0, 0.0, l, 0.0, dot3(ac, x), dot3(ac, [y[0] / ly, y[1] / ly, y[2] / ly])]
}
/// A triangle's shape from its angles (law of sines).
fn from_angles(a0: f64, a1: f64, a2: f64) -> [f64; 6] {
    let c = a2.jsin();
    let b = a1.jsin();
    [0.0, 0.0, c, 0.0, b * a0.jcos(), b * a0.jsin()]
}

pub struct UnwrapOut {
    pub islands: usize,
    pub notes: Vec<String>,
}

/// `unwrap(m, faces, {method, pack, margin, layer, hidden})`: unwrap islands of the faces flat; then pack them into the
/// unit square (unless pack false).
pub fn unwrap(m: &mut Mesh, faces: Option<&[i32]>, method: &str, do_pack: bool, margin: f64, layer: &str, hidden: bool) -> UnwrapOut {
    ensure_uv(m, layer);
    let isl = islands(m, faces, hidden);
    let mut notes: Vec<String> = Vec::new();
    let t_tri = m.triangulate(hidden);
    let mut tri_of: Vec<Vec<i32>> = vec![Vec::new(); m.nf];
    for i in 0..t_tri.n {
        let f = t_tri.face.get(i).copied().unwrap_or(-1);
        if f >= 0 && (f as usize) < tri_of.len() {
            tri_of[f as usize].push(t_tri.tri[i * 3]);
            tri_of[f as usize].push(t_tri.tri[i * 3 + 1]);
            tri_of[f as usize].push(t_tri.tri[i * 3 + 2]);
        }
    }
    let mut angle_fell = 0usize;
    for isl_i in &isl {
        if isl_i.closed {
            notes.push("closed".to_string());
        }
        let mut corners: Vec<i32> = Vec::new();
        for &f in &isl_i.faces {
            if let Some(l) = tri_of.get(f as usize) {
                corners.extend_from_slice(l);
            }
        }
        if corners.is_empty() {
            continue;
        }
        let tri: Vec<i32> = corners.iter().map(|h| isl_i.wedges.get(*h as usize).copied().unwrap_or(0)).collect();
        let n_t = corners.len() / 3;
        // 3-D positions per wedge (any of its corners), for pins and the first guess
        let mut wp = vec![0.0; isl_i.n_w * 3];
        let wp_pos: Vec<[f64; 3]> = corners.iter().map(|&h| pos(m, h)).collect();
        for (ci, &h) in corners.iter().enumerate() {
            let w = isl_i.wedges.get(h as usize).copied().unwrap_or(0).max(0) as usize;
            if w * 3 + 2 < wp.len() {
                let p = wp_pos[ci];
                wp[w * 3] = p[0];
                wp[w * 3 + 1] = p[1];
                wp[w * 3 + 2] = p[2];
            }
        }
        let mut loc = vec![0.0; n_t * 6];
        for t in 0..n_t {
            let l = local2(wp_pos[t * 3], wp_pos[t * 3 + 1], wp_pos[t * 3 + 2]);
            loc[t * 6..t * 6 + 6].copy_from_slice(&l);
        }
        if method == "angle" && n_t > 1 {
            let mut beta = vec![0.0; n_t * 3];
            for t in 0..n_t {
                let a = angles3(wp_pos[t * 3], wp_pos[t * 3 + 1], wp_pos[t * 3 + 2]);
                beta[t * 3..t * 3 + 3].copy_from_slice(&a);
            }
            let inner: Vec<u8> = (0..isl_i.n_w).map(|w| if isl_i.boundary.get(w).copied().unwrap_or(0) != 0 { 0 } else { 1 }).collect();
            let a = if isl_i.closed { None } else { abf_angles(isl_i.n_w, &tri, &beta, &inner) };
            if let Some(a) = a {
                let mut nl = vec![0.0; n_t * 6];
                for t in 0..n_t {
                    nl[t * 6..t * 6 + 6].copy_from_slice(&from_angles(a[t * 3], a[t * 3 + 1], a[t * 3 + 2]));
                }
                loc = nl;
            } else if !isl_i.closed {
                angle_fell += 1;
            }
        }
        let (pins, init) = pins_and_guess(isl_i.n_w, &wp);
        let uv = lscm(isl_i.n_w, &tri, &loc, &pins, Some(&init));
        // conformal maps can come out mirrored: keep the faces facing up
        let mut signed = 0.0_f64;
        for t in 0..n_t {
            let (a, b, c) = (tri[t * 3] as usize * 2, tri[t * 3 + 1] as usize * 2, tri[t * 3 + 2] as usize * 2);
            signed += (uv[b] - uv[a]) * (uv[c + 1] - uv[a + 1]) - (uv[c] - uv[a]) * (uv[b + 1] - uv[a + 1]);
        }
        let flip = signed < 0.0;
        for &f in &isl_i.faces {
            for h in m.face_corners(f) {
                let w = isl_i.wedges.get(h as usize).copied().unwrap_or(0).max(0) as usize;
                let u = uv.get(w * 2).copied().unwrap_or(0.0);
                let v = uv.get(w * 2 + 1).copied().unwrap_or(0.0);
                put_uv(m, h, if flip { -u } else { u }, v, layer);
            }
        }
    }
    if angle_fell > 0 {
        notes.push("angle_fell".to_string());
    }
    if do_pack {
        let list = face_list(m, faces, hidden);
        pack(m, Some(&list), margin, true, layer, None, None);
    }
    // [...new Set(notes)]
    let mut uniq: Vec<String> = Vec::new();
    for n in notes {
        if !uniq.contains(&n) {
            uniq.push(n);
        }
    }
    UnwrapOut { islands: isl.len(), notes: uniq }
}

fn pins_and_guess(n_w: usize, wp: &[f64]) -> (Vec<(usize, f64, f64)>, Vec<f64>) {
    // the longest axis of the box round the wedges, its two ends pinned at their true distance apart
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let gw = |w: usize, k: usize| wp.get(w * 3 + k).copied().unwrap_or(0.0);
    for w in 0..n_w {
        for k in 0..3 {
            let x = gw(w, k);
            lo[k] = lo[k].min(x);
            hi[k] = hi[k].max(x);
        }
    }
    let mut ax = 0usize;
    for k in 0..3 {
        if hi[k] - lo[k] > hi[ax] - lo[ax] {
            ax = k;
        }
    }
    let mut a = 0usize;
    let mut b = 0usize;
    for w in 0..n_w {
        if gw(w, ax) < gw(a, ax) {
            a = w;
        }
        if gw(w, ax) > gw(b, ax) {
            b = w;
        }
    }
    if a == b {
        b = (a + 1) % n_w.max(1);
    }
    let pa = [gw(a, 0), gw(a, 1), gw(a, 2)];
    let pb = [gw(b, 0), gw(b, 1), gw(b, 2)];
    let d0 = js::hypot3(pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]);
    let d = if d0 == 0.0 { 1.0 } else { d0 };
    // a first guess: the wedges projected on the plane that fits them best, placed like the pins
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let e1 = norm3(sub3(pb, pa));
    // the direction of most spread square to e1
    let mut best = [0.0; 3];
    let mut bl = -1.0_f64;
    for k in 0..3 {
        let mut t = [0.0; 3];
        t[k] = 1.0;
        let dt = dot3(t, e1);
        let s = sub3(t, [e1[0] * dt, e1[1] * dt, e1[2] * dt]);
        let l = len3(s);
        if l > bl {
            bl = l;
            best = s;
        }
    }
    let mut e2 = norm3(best);
    let mut spread = 0.0;
    let mut spread_n = 0.0;
    let e3 = norm3(cross3(e1, e2));
    for w in 0..n_w {
        let p = sub3([gw(w, 0), gw(w, 1), gw(w, 2)], c);
        spread += dot3(p, e2).abs();
        spread_n += dot3(p, e3).abs();
    }
    if spread_n > spread {
        e2 = norm3(cross3(e1, e2));
    }
    let mut init = vec![0.0; n_w * 2];
    for w in 0..n_w {
        let p = sub3([gw(w, 0), gw(w, 1), gw(w, 2)], pa);
        init[w * 2] = dot3(p, e1);
        init[w * 2 + 1] = dot3(p, e2);
    }
    (vec![(a, 0.0, 0.0), (b, d, 0.0)], init)
}

// ---- projections ----
struct Bounds3 {
    lo: [f64; 3],
    hi: [f64; 3],
    c: [f64; 3],
    size: f64,
}
fn bounds_of(m: &Mesh, list: &[i32]) -> Bounds3 {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for &f in list {
        for h in m.face_corners(f) {
            let p = pos(m, h);
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let mut size = 1e-12_f64;
    for k in 0..3 {
        size = size.max(hi[k] - lo[k]);
    }
    Bounds3 { lo, hi, c, size }
}
fn axis_of(axis: &str) -> usize {
    match axis {
        "x" => 0,
        "y" => 1,
        _ => 2,
    }
}
/// Each face onto the side of a box its normal faces most; `size` the box (default: the faces' largest extent).
pub fn project_box(m: &mut Mesh, faces: Option<&[i32]>, size: Option<f64>, layer: &str) -> usize {
    ensure_uv(m, layer);
    let list = face_list(m, faces, false);
    let b = bounds_of(m, &list);
    let s = match size {
        Some(x) if x != 0.0 => x,
        _ => b.size,
    };
    for &f in &list {
        let n = m.face_normal(f);
        let mut k = 0usize;
        for i in 0..3 {
            if n[i].abs() > n[k].abs() {
                k = i;
            }
        }
        // the two other axes, turned so the face reads the right way round from outside
        let (i, j) = if k == 0 {
            (1usize, 2usize)
        } else if k == 1 {
            (0, 2)
        } else {
            (0, 1)
        };
        let sg = if n[k] >= 0.0 { 1.0 } else { -1.0 };
        for h in m.face_corners(f) {
            let p = pos(m, h);
            let mut u = (p[i] - b.lo[i]) / s;
            let v = (p[j] - b.lo[j]) / s;
            if (k == 1 && sg > 0.0) || (k != 1 && sg < 0.0) {
                u = 1.0 - u;
            }
            put_uv(m, h, u, v, layer);
        }
    }
    list.len()
}
/// Round an axis (through the faces' centre): u the angle round it, v the height along it.
pub fn project_cylinder(m: &mut Mesh, faces: Option<&[i32]>, axis: &str, layer: &str) -> usize {
    ensure_uv(m, layer);
    let list = face_list(m, faces, false);
    let b = bounds_of(m, &list);
    let k = axis_of(axis);
    let i = (k + 1) % 3;
    let j = (k + 2) % 3;
    let hgt = (b.hi[k] - b.lo[k]).max(1e-12);
    for &f in &list {
        let fnc = |p: [f64; 3]| -> [f64; 2] {
            let ang = (p[j] - b.c[j]).jatan2(p[i] - b.c[i]);
            [((ang / TAU + 1.0) % 1.0), (p[k] - b.lo[k]) / hgt]
        };
        wrap_face(m, f, &fnc, layer);
    }
    list.len()
}
/// From the faces' centre: u the angle round the axis, v the latitude.
pub fn project_sphere(m: &mut Mesh, faces: Option<&[i32]>, axis: &str, layer: &str) -> usize {
    ensure_uv(m, layer);
    let list = face_list(m, faces, false);
    let b = bounds_of(m, &list);
    let k = axis_of(axis);
    let i = (k + 1) % 3;
    let j = (k + 2) % 3;
    for &f in &list {
        let fnc = |p: [f64; 3]| -> [f64; 2] {
            let d = sub3(p, b.c);
            let r0 = len3(d);
            let r = if r0 == 0.0 { 1.0 } else { r0 };
            let ang = d[j].jatan2(d[i]);
            let lat = (d[k] / r).clamp(-1.0, 1.0).jacos();
            [((ang / TAU + 1.0) % 1.0), 1.0 - lat / core::f64::consts::PI]
        };
        wrap_face(m, f, &fnc, layer);
    }
    list.len()
}
/// A face's corners mapped by fn; a face across the wrap (u jumping over 0.5) gets its small u's moved up by one.
fn wrap_face(m: &mut Mesh, f: i32, fnc: &dyn Fn([f64; 3]) -> [f64; 2], layer: &str) {
    let cs = m.face_corners(f);
    let mut uv: Vec<[f64; 2]> = cs.iter().map(|&h| fnc(pos(m, h))).collect();
    let us: Vec<f64> = uv.iter().map(|x| x[0]).collect();
    let mx = us.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mn = us.iter().copied().fold(f64::INFINITY, f64::min);
    if mx - mn > 0.5 {
        for x in uv.iter_mut() {
            if x[0] < 0.5 {
                x[0] += 1.0;
            }
        }
    }
    for (q, &h) in cs.iter().enumerate() {
        put_uv(m, h, uv[q][0], uv[q][1], layer);
    }
}
/// As seen: toScreen(p) → [x, y]; fitted to the unit square.
pub fn project_view(m: &mut Mesh, faces: Option<&[i32]>, to_screen: &dyn Fn([f64; 3]) -> Option<[f64; 2]>, layer: &str) -> usize {
    ensure_uv(m, layer);
    let list = face_list(m, faces, false);
    let mut pts: Vec<(i32, [f64; 2])> = Vec::new();
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for &f in &list {
        for h in m.face_corners(f) {
            if let Some(s) = to_screen(pos(m, h)) {
                pts.push((h, s));
                x0 = x0.min(s[0]);
                y0 = y0.min(s[1]);
                x1 = x1.max(s[0]);
                y1 = y1.max(s[1]);
            }
        }
    }
    let s = 1e-12_f64.max(x1 - x0).max(y1 - y0);
    for (h, p) in pts {
        put_uv(m, h, (p[0] - x0) / s, 1.0 - (p[1] - y0) / s, layer); // screen y runs down
    }
    list.len()
}

// ---- UV islands, packing ----
/// `uvIslands(m, faces, {layer, hidden})`: faces joined where their UVs are continuous (and no seam between).
pub fn uv_islands(m: &Mesh, faces: Option<&[i32]>, layer: &str, hidden: bool) -> Vec<Vec<i32>> {
    let uv: Option<Vec<f64>> = read_uv(m, layer);
    let list = face_list(m, faces, hidden);
    let mut in_set = vec![0u8; m.nf];
    for &f in &list {
        if (f as usize) < in_set.len() {
            in_set[f as usize] = 1;
        }
    }
    let mut seen = vec![-1i32; m.nf];
    let mut out: Vec<Vec<i32>> = Vec::new();
    for &f0 in &list {
        if seen[f0 as usize] >= 0 {
            continue;
        }
        let mut fs = vec![f0];
        seen[f0 as usize] = out.len() as i32;
        let mut i = 0usize;
        while i < fs.len() {
            for h in m.face_corners(fs[i]) {
                let t = m.half_edge_twin(h);
                let Some(ref uv) = uv else { continue };
                if t < 0 || m.edge_flag(h, FL_SEAM) {
                    continue;
                }
                let g = m.half_edge_face(t);
                if g < 0 || (g as usize) >= in_set.len() || in_set[g as usize] == 0 || seen[g as usize] >= 0 || !uv_joined(m, uv, h, t) {
                    continue;
                }
                seen[g as usize] = out.len() as i32;
                fs.push(g);
            }
            i += 1;
        }
        out.push(fs);
    }
    out
}

fn hull(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut p = pts.to_vec();
    p.sort_by(|a, b| {
        a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal).then(a[1].partial_cmp(&b[1]).unwrap_or(std::cmp::Ordering::Equal))
    });
    if p.len() < 3 {
        return p;
    }
    let cr = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| -> f64 { (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]) };
    let mut lo: Vec<[f64; 2]> = Vec::new();
    let mut hi: Vec<[f64; 2]> = Vec::new();
    for &q in &p {
        while lo.len() >= 2 && cr(lo[lo.len() - 2], lo[lo.len() - 1], q) <= 0.0 {
            lo.pop();
        }
        lo.push(q);
    }
    for i in (0..p.len()).rev() {
        let q = p[i];
        while hi.len() >= 2 && cr(hi[hi.len() - 2], hi[hi.len() - 1], q) <= 0.0 {
            hi.pop();
        }
        hi.push(q);
    }
    let mut out = lo[..lo.len().saturating_sub(1)].to_vec();
    out.extend_from_slice(&hi[..hi.len().saturating_sub(1)]);
    out
}
/// The angle that makes the points' bounding rectangle smallest (each hull edge tried).
pub fn best_angle(pts: &[[f64; 2]]) -> f64 {
    let h = hull(pts);
    let mut best = 0.0_f64;
    let mut area = f64::INFINITY;
    let hn = h.len();
    for i in 0..hn {
        let a = h[i];
        let b = h[(i + 1) % hn];
        let ang = -(b[1] - a[1]).jatan2(b[0] - a[0]);
        let c = ang.jcos();
        let s = ang.jsin();
        let mut x0 = f64::INFINITY;
        let mut y0 = f64::INFINITY;
        let mut x1 = f64::NEG_INFINITY;
        let mut y1 = f64::NEG_INFINITY;
        for &q in &h {
            let x = q[0] * c - q[1] * s;
            let y = q[0] * s + q[1] * c;
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        let ar = (x1 - x0) * (y1 - y0);
        if ar < area - 1e-15 {
            area = ar;
            best = ang;
        }
    }
    best
}

struct Shelves {
    at: Vec<[f64; 2]>,
    height: f64,
    width: f64,
}
/// Rectangles [w, h] into shelves `width` wide → {at: [[x, y]], height}. Tallest first.
fn shelves(rects: &[[f64; 2]], width: f64) -> Shelves {
    let mut order: Vec<usize> = (0..rects.len()).collect();
    order.sort_by(|&a, &b| {
        rects[b][1]
            .partial_cmp(&rects[a][1])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(rects[b][0].partial_cmp(&rects[a][0]).unwrap_or(std::cmp::Ordering::Equal))
    });
    let mut at = vec![[0.0, 0.0]; rects.len()];
    let (mut x, mut y, mut row_h, mut max_w) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for i in order {
        let (w, h) = (rects[i][0], rects[i][1]);
        if x > 0.0 && x + w > width {
            y += row_h;
            x = 0.0;
            row_h = 0.0;
        }
        at[i] = [x, y];
        x += w;
        row_h = row_h.max(h);
        max_w = max_w.max(x);
    }
    Shelves { at, height: y + row_h, width: max_w }
}

#[derive(Clone, Debug)]
pub struct PackOut {
    pub islands: usize,
    pub side: f64,
    pub failed: bool,
}

struct PackIsl {
    corners: Vec<i32>,
    pts: Vec<[f64; 2]>,
    w: f64,
    h: f64,
}

/// `pack(m, faces, {margin, rotate, layer, gap, groups})`: pack the UV islands of the faces into the unit square.
pub fn pack(
    m: &mut Mesh,
    faces: Option<&[i32]>,
    margin: f64,
    rotate: bool,
    layer: &str,
    gap: Option<f64>,
    given: Option<&[Vec<i32>]>,
) -> PackOut {
    ensure_uv(m, layer);
    let uv: Vec<f64> = read_uv(m, layer).unwrap_or_default();
    let groups: Vec<Vec<i32>> = match given {
        Some(g) => g.to_vec(),
        None => uv_islands(m, faces, layer, false),
    };
    if groups.is_empty() {
        return PackOut { islands: 0, side: 0.0, failed: false };
    }
    let hidden = given.is_some();
    let t_tri = m.triangulate(hidden);
    let mut tri_of: Vec<Vec<i32>> = vec![Vec::new(); m.nf];
    for i in 0..t_tri.n {
        let f = t_tri.face.get(i).copied().unwrap_or(-1);
        if f >= 0 && (f as usize) < tri_of.len() {
            tri_of[f as usize].push(t_tri.tri[i * 3]);
            tri_of[f as usize].push(t_tri.tri[i * 3 + 1]);
            tri_of[f as usize].push(t_tri.tri[i * 3 + 2]);
        }
    }
    let mut isl: Vec<PackIsl> = Vec::new();
    for fs in &groups {
        let (mut a3, mut a2) = (0.0_f64, 0.0_f64);
        for &f in fs {
            let t = tri_of.get(f as usize).map(|v| v.as_slice()).unwrap_or(&[]);
            let mut i = 0usize;
            while i + 2 < t.len() {
                let (ha, hb, hc) = (t[i], t[i + 1], t[i + 2]);
                a3 += len3(cross3(sub3(pos(m, hb), pos(m, ha)), sub3(pos(m, hc), pos(m, ha)))) / 2.0;
                let ua = (uv.get(ha as usize * 2).copied().unwrap_or(0.0), uv.get(ha as usize * 2 + 1).copied().unwrap_or(0.0));
                let ub = (uv.get(hb as usize * 2).copied().unwrap_or(0.0), uv.get(hb as usize * 2 + 1).copied().unwrap_or(0.0));
                let uc = (uv.get(hc as usize * 2).copied().unwrap_or(0.0), uv.get(hc as usize * 2 + 1).copied().unwrap_or(0.0));
                a2 += ((ub.0 - ua.0) * (uc.1 - ua.1) - (uc.0 - ua.0) * (ub.1 - ua.1)).abs() / 2.0;
                i += 3;
            }
        }
        let k = if a2 > 1e-30 { (a3 / a2).sqrt() } else { 1.0 };
        let mut corners: Vec<i32> = Vec::new();
        for &f in fs {
            corners.extend(m.face_corners(f));
        }
        let mut pts: Vec<[f64; 2]> = corners
            .iter()
            .map(|&h| [uv.get(h as usize * 2).copied().unwrap_or(0.0) * k, uv.get(h as usize * 2 + 1).copied().unwrap_or(0.0) * k])
            .collect();
        let ang = if rotate { best_angle(&pts) } else { 0.0 };
        let (c, s) = (ang.jcos(), ang.jsin());
        pts = pts.iter().map(|&[x, y]| [x * c - y * s, x * s + y * c]).collect();
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for &[x, y] in &pts {
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        // lying flat: wider than tall
        if rotate && y1 - y0 > x1 - x0 {
            let (ox0, ox1) = (x0, x1);
            let (oy0, oy1) = (y0, y1);
            pts = pts.iter().map(|&[x, y]| [y, -x]).collect();
            x0 = oy0;
            x1 = oy1;
            y0 = -ox1;
            y1 = -ox0;
        }
        let w = x1 - x0;
        let h = y1 - y0;
        let pts = pts.iter().map(|&[x, y]| [x - x0, y - y0]).collect();
        isl.push(PackIsl { corners, pts, w, h });
    }
    if let Some(g) = gap {
        let Some(fit) = pack_exact(&isl, g) else {
            return PackOut { islands: isl.len(), side: 0.0, failed: true };
        };
        for (i, it) in isl.iter().enumerate() {
            let [ox, oy] = fit.at[i];
            for (q, &h) in it.corners.iter().enumerate() {
                let p = it.pts[q];
                put_uv(m, h, (ox + fit.pad + p[0]) / fit.side, (oy + fit.pad + p[1]) / fit.side, layer);
            }
        }
        return PackOut { islands: isl.len(), side: fit.side, failed: false };
    }
    // margins in the units of the packed result: a share of the square root of the total area, then a few widths tried
    let total: f64 = isl.iter().map(|i| i.w * i.h).sum();
    let pad = margin * total.max(1e-30).sqrt() * 1.1;
    let rects: Vec<[f64; 2]> = isl.iter().map(|i| [i.w + 2.0 * pad, i.h + 2.0 * pad]).collect();
    let widest = rects.iter().map(|r| r[0]).fold(f64::NEG_INFINITY, f64::max);
    let sum: f64 = rects.iter().map(|r| r[0] * r[1]).sum();
    let mut best: Option<(Shelves, f64)> = None;
    for k in 0..24 {
        let w = widest.max(sum.sqrt() * (0.7 + k as f64 * 0.05));
        let r = shelves(&rects, w);
        let side = r.width.max(r.height);
        if best.as_ref().is_none_or(|(_, bs)| side < bs - 1e-15) {
            best = Some((r, side));
        }
    }
    let Some((r, side)) = best else { return PackOut { islands: isl.len(), side: 1.0, failed: false } };
    let s = if side == 0.0 { 1.0 } else { side };
    for (i, it) in isl.iter().enumerate() {
        let [ox, oy] = r.at[i];
        for (q, &h) in it.corners.iter().enumerate() {
            let p = it.pts[q];
            put_uv(m, h, (ox + pad + p[0]) / s, (oy + pad + p[1]) / s, layer);
        }
    }
    PackOut { islands: isl.len(), side: s, failed: false }
}

struct Fit {
    at: Vec<[f64; 2]>,
    pad: f64,
    side: f64,
}
/// The smallest square side S for shelves in which every island keeps g·S from the others and from the square's edge.
fn pack_exact(isl: &[PackIsl], g: f64) -> Option<Fit> {
    let gg = if g > 0.0 { g + 4e-7 } else { 0.0 }; // UVs are stored in 32 bits: a hair more
    let attempt = |s: f64| -> Option<Fit> {
        let pad = (gg * s) / 2.0;
        let room = s * (1.0 - gg);
        let rects: Vec<[f64; 2]> = isl.iter().map(|i| [i.w + 2.0 * pad, i.h + 2.0 * pad]).collect();
        if rects.iter().any(|r| r[0] > room || r[1] > room) {
            return None;
        }
        let r = shelves(&rects, room);
        if r.height <= room && r.width <= room {
            Some(Fit { at: r.at.iter().map(|&[x, y]| [x + pad, y + pad]).collect(), pad, side: s })
        } else {
            None
        }
    };
    let mut start = 1e-30_f64;
    for i in isl {
        start = start.max(i.w).max(i.h);
    }
    start = start.max(isl.iter().map(|i| i.w * i.h).sum::<f64>().sqrt());
    let (mut lo, mut hi, mut best) = (0.0_f64, start, None);
    for _ in 0..40 {
        match attempt(hi) {
            Some(r) => {
                best = Some(r);
                break;
            }
            None => {
                lo = hi;
                hi *= 1.5;
            }
        }
    }
    best.as_ref()?;
    for _ in 0..30 {
        let mid = (lo + hi) / 2.0;
        match attempt(mid) {
            Some(r) => {
                best = Some(r);
                hi = mid;
            }
            None => lo = mid,
        }
    }
    best
}

// ---- stretch ----
/// How much each face's UVs stretch it, 0 none … 1 a lot: 'angle' 1 − σ₂/σ₁, 'area' |log(σ₁σ₂)| over log 4.
pub fn stretch(m: &Mesh, mode: &str, layer: &str) -> Vec<f32> {
    let uv: Option<Vec<f64>> = read_uv(m, layer);
    let mut out = vec![0.0_f32; m.nf];
    let Some(uv) = uv else {
        out.fill(1.0);
        return out;
    };
    let t = m.triangulate(false);
    struct Per {
        f: i32,
        l: [f64; 6],
        d: [f64; 4],
        area3: f64,
        area2: f64,
    }
    let mut per: Vec<Per> = Vec::new();
    let (mut a3, mut a2) = (0.0_f64, 0.0_f64);
    for i in 0..t.n {
        let (ha, hb, hc) = (t.tri[i * 3], t.tri[i * 3 + 1], t.tri[i * 3 + 2]);
        let l = local2(pos(m, ha), pos(m, hb), pos(m, hc));
        let area3 = (l[2] * l[5]).abs() / 2.0;
        let g = |h: i32, k: usize| uv.get(h as usize * 2 + k).copied().unwrap_or(0.0);
        let du1 = g(hb, 0) - g(ha, 0);
        let dv1 = g(hb, 1) - g(ha, 1);
        let du2 = g(hc, 0) - g(ha, 0);
        let dv2 = g(hc, 1) - g(ha, 1);
        let area2 = (du1 * dv2 - du2 * dv1) / 2.0;
        a3 += area3;
        a2 += area2.abs();
        per.push(Per { f: t.face[i], l, d: [du1, dv1, du2, dv2], area3, area2 });
    }
    let k = if a3 > 0.0 && a2 > 0.0 { (a2 / a3).sqrt() } else { 1.0 };
    let mut sum = vec![0.0_f64; m.nf];
    let mut wsum = vec![0.0_f64; m.nf];
    for t in &per {
        if !(t.area3 > 0.0) {
            continue;
        }
        let s;
        if !(t.area2 > 1e-30) {
            s = 1.0;
        } else {
            // Jacobian of (x, y) → (u, v) for the triangle: local A (0,0), B (L2, 0), C (L4, L5)
            let (x1, x2, y2) = (t.l[2], t.l[4], t.l[5]);
            let [du1, dv1, du2, dv2] = t.d;
            let ju = [du1 / x1, (du2 - du1 * x2 / x1) / y2];
            let jv = [dv1 / x1, (dv2 - dv1 * x2 / x1) / y2];
            let a = (ju[0] * ju[0] + jv[0] * jv[0]) / (k * k);
            let c = (ju[1] * ju[1] + jv[1] * jv[1]) / (k * k);
            let b = (ju[0] * ju[1] + jv[0] * jv[1]) / (k * k);
            let tr = a + c;
            let det = (a * c - b * b).max(0.0);
            let disc = (tr * tr / 4.0 - det).max(0.0).sqrt();
            let s1 = (tr / 2.0 + disc).max(0.0).sqrt();
            let s2 = (tr / 2.0 - disc).max(0.0).sqrt();
            s = if mode == "area" {
                ((s1 * s2).max(1e-12).ln().abs() / 4.0_f64.ln()).min(1.0)
            } else if s1 > 0.0 {
                1.0 - s2 / s1
            } else {
                1.0
            };
        }
        if let Some(slot) = sum.get_mut(t.f as usize) {
            *slot += s * t.area3;
        }
        if let Some(slot) = wsum.get_mut(t.f as usize) {
            *slot += t.area3;
        }
    }
    for f in 0..m.nf {
        out[f] = if wsum[f] > 0.0 { (sum[f] / wsum[f]) as f32 } else { 0.0 };
    }
    out
}

// ---- the second set, 'uv.1', for baked light (0.14 MW.141) ----
#[derive(Clone, Debug)]
struct UvTri {
    f: i32,
    p: [f64; 6],
    area: f64,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    isl: usize,
}
/// The triangles of each face as UV points (hidden faces too).
fn uv_tris(m: &Mesh, uv: &[f64]) -> Vec<Vec<UvTri>> {
    let t = m.triangulate(true);
    let mut of: Vec<Vec<UvTri>> = vec![Vec::new(); m.nf];
    let g = |h: i32| -> [f64; 2] { [uv.get(h as usize * 2).copied().unwrap_or(0.0), uv.get(h as usize * 2 + 1).copied().unwrap_or(0.0)] };
    for i in 0..t.n {
        let a = t.tri[i * 3];
        let b = t.tri[i * 3 + 1];
        let c = t.tri[i * 3 + 2];
        let (pa, pb, pc) = (g(a), g(b), g(c));
        let p = [pa[0], pa[1], pb[0], pb[1], pc[0], pc[1]];
        let area = ((p[2] - p[0]) * (p[5] - p[1]) - (p[4] - p[0]) * (p[3] - p[1])).abs() / 2.0;
        let tri = UvTri {
            f: t.face[i],
            p,
            area,
            x0: p[0].min(p[2]).min(p[4]),
            y0: p[1].min(p[3]).min(p[5]),
            x1: p[0].max(p[2]).max(p[4]),
            y1: p[1].max(p[3]).max(p[5]),
            isl: 0,
        };
        if let Some(slot) = of.get_mut(t.face[i] as usize) {
            slot.push(tri);
        }
    }
    of
}
/// Do two triangles share area? Separating axes: apart (or only touching) along any edge's normal means no.
pub fn tris_overlap(a: &[f64], b: &[f64]) -> bool {
    for t in [a, b] {
        for i in 0..3 {
            let j = (i + 1) % 3;
            let ex = t[j * 2] - t[i * 2];
            let ey = t[j * 2 + 1] - t[i * 2 + 1];
            let l = js::hypot2(ex, ey);
            if !(l > 0.0) {
                return false;
            }
            let nx = -ey / l;
            let ny = ex / l;
            let (mut a0, mut a1, mut b0, mut b1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
            let mut k = 0usize;
            while k < 6 {
                let p = (a[k] - t[i * 2]) * nx + (a[k + 1] - t[i * 2 + 1]) * ny;
                let q = (b[k] - t[i * 2]) * nx + (b[k + 1] - t[i * 2 + 1]) * ny;
                a0 = a0.min(p);
                a1 = a1.max(p);
                b0 = b0.min(q);
                b1 = b1.max(q);
                k += 2;
            }
            if a1 <= b0 + OV_EPS || b1 <= a0 + OV_EPS {
                return false;
            }
        }
    }
    true
}
fn solid(t: &UvTri) -> bool {
    t.area > 1e-12 && t.area.is_finite()
}
fn near_uv(s: &UvTri, t: &UvTri) -> bool {
    s.x0 < t.x1 && t.x0 < s.x1 && s.y0 < t.y1 && t.y0 < s.y1
}
/// A cell size that suits the triangles (their mean extent), never finer than 1/1024 of what they cover.
fn cell_for(tris: &[UvTri]) -> f64 {
    let mut sum = 0.0;
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for t in tris {
        sum += (t.x1 - t.x0).max(t.y1 - t.y0);
        x0 = x0.min(t.x0);
        y0 = y0.min(t.y0);
        x1 = x1.max(t.x1);
        y1 = y1.max(t.y1);
    }
    (sum / tris.len().max(1) as f64).max(((x1 - x0).max(y1 - y0)) / 1024.0).max(1e-9)
}
/// A grid of triangles: add(t) · any(t, hit) → true when hit(other) is true for a neighbour of t (each asked once).
struct TriGrid {
    cell: f64,
    map: HashMap<(i64, i64), Vec<usize>>,
}
impl TriGrid {
    fn new(cell: f64) -> TriGrid {
        TriGrid { cell, map: HashMap::new() }
    }
    fn at(&self, x: f64) -> i64 {
        (x / self.cell).floor() as i64
    }
    fn add(&mut self, idx: usize, t: &UvTri) {
        let (i0, i1, j0, j1) = (self.at(t.x0), self.at(t.x1), self.at(t.y0), self.at(t.y1));
        for i in i0..=i1 {
            for j in j0..=j1 {
                self.map.entry((i, j)).or_default().push(idx);
            }
        }
    }
    fn any(&self, tris: &[UvTri], t: &UvTri, hit: &mut dyn FnMut(usize) -> bool) -> bool {
        let (i0, i1, j0, j1) = (self.at(t.x0), self.at(t.x1), self.at(t.y0), self.at(t.y1));
        for i in i0..=i1 {
            for j in j0..=j1 {
                if let Some(list) = self.map.get(&(i, j)) {
                    for &o in list {
                        let ot = match tris.get(o) {
                            Some(x) => x,
                            None => continue,
                        };
                        if !near_uv(t, ot) || self.at(t.x0.max(ot.x0)) != i || self.at(t.y0.max(ot.y0)) != j {
                            continue; // asked in one shared cell only
                        }
                        if hit(o) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}
/// The island pairs whose triangles share area in UV; [i, i] = island i lies over itself.
pub fn overlaps(m: &Mesh, layer: &str, groups: Option<&[Vec<i32>]>) -> Vec<[usize; 2]> {
    let Some(uv) = read_uv(m, layer) else { return Vec::new() };
    let g: Vec<Vec<i32>> = match groups {
        Some(gr) => gr.to_vec(),
        None => uv_islands(m, None, layer, true),
    };
    let of = uv_tris(m, &uv);
    let mut all: Vec<UvTri> = Vec::new();
    for (i, fs) in g.iter().enumerate() {
        for &f in fs {
            if let Some(ts) = of.get(f as usize) {
                for t in ts {
                    if solid(t) {
                        let mut tt = t.clone();
                        tt.isl = i;
                        all.push(tt);
                    }
                }
            }
        }
    }
    let mut grid = TriGrid::new(cell_for(&all));
    let mut found: Vec<(usize, [usize; 2])> = Vec::new();
    let glen = g.len();
    for idx in 0..all.len() {
        let t_isl = all[idx].isl;
        let t_p = all[idx].p;
        grid.any(&all, &all[idx], &mut |o| {
            let a = all[o].isl.min(t_isl);
            let b = all[o].isl.max(t_isl);
            let k = a * glen + b;
            if !found.iter().any(|(kk, _)| *kk == k) && tris_overlap(&t_p, &all[o].p) {
                found.push((k, [a, b]));
            }
            false
        });
        grid.add(idx, &all[idx]);
    }
    let mut out: Vec<[usize; 2]> = found.into_iter().map(|(_, v)| v).collect();
    out.sort_by(|p, q| p[0].cmp(&q[0]).then(p[1].cmp(&q[1])));
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CheckSet {
    pub overlaps: usize,
    pub outside: usize,
    pub empty: usize,
    pub used: f64,
    pub islands: usize,
}
/// `checkSet(m, layer)` → {overlaps (pairs), outside (faces past the square), empty (faces with no area in UV), used
/// (share), islands}.
pub fn check_set(m: &Mesh, layer: &str) -> CheckSet {
    let Some(uv) = read_uv(m, layer) else {
        return CheckSet { overlaps: 0, outside: 0, empty: 0, used: 0.0, islands: 0 };
    };
    let g = uv_islands(m, None, layer, true);
    let of = uv_tris(m, &uv);
    let mut outside = 0usize;
    let mut empty = 0usize;
    let mut used = 0.0_f64;
    for ts in &of {
        if ts.is_empty() {
            continue;
        }
        let mut a = 0.0;
        for t in ts {
            a += t.area;
        }
        used += a;
        let f = ts[0].f;
        if !(a > 1e-12) && m.face_area(f) > 0.0 {
            empty += 1;
        }
        if !ts.iter().all(|t| t.x0 >= -OV_EPS && t.y0 >= -OV_EPS && t.x1 <= 1.0 + OV_EPS && t.y1 <= 1.0 + OV_EPS) {
            outside += 1;
        }
    }
    CheckSet { overlaps: overlaps(m, layer, Some(&g)).len(), outside, empty, used, islands: g.len() }
}
/// `copyFirstToSecond(m)`: copy the first UV set into `uv.1`.
pub fn copy_first_to_second(m: &mut Mesh) -> usize {
    let Some(a) = read_uv(m, "uv") else { return 0 };
    ensure_uv(m, SECOND);
    let mut n = 0usize;
    for f in face_list(m, None, true) {
        for h in m.face_corners(f) {
            put_uv(m, h, a[h as usize * 2], a[h as usize * 2 + 1], SECOND);
            n += 1;
        }
    }
    n
}
/// `removeSecondSet(m)`: drop the `uv.1` layer → true when it existed.
pub fn remove_second_set(m: &mut Mesh) -> bool {
    if !m.has_attr(SECOND) {
        return false;
    }
    m.remove_attr(SECOND);
    true
}
/// A face that cannot be used as it lies: squashed to a line or a point, or folded over itself.
fn unusable(m: &Mesh, f: i32, ts: &[UvTri]) -> bool {
    let Some(uv) = read_uv(m, SECOND) else { return false };
    let (mut a2, mut l2) = (0.0_f64, 0.0_f64);
    let cs = m.face_corners(f);
    for t in ts {
        a2 += t.area;
    }
    for &h in &cs {
        let n = m.half_edge_next(h);
        l2 += js::hypot2(
            uv.get(n as usize * 2).copied().unwrap_or(0.0) - uv.get(h as usize * 2).copied().unwrap_or(0.0),
            uv.get(n as usize * 2 + 1).copied().unwrap_or(0.0) - uv.get(h as usize * 2 + 1).copied().unwrap_or(0.0),
        );
    }
    let fa = m.face_area(f);
    if !(fa > 0.0) {
        return false;
    }
    if !(a2 > 1e-12) || !(a2 > 1e-5 * l2 * l2) {
        // a sliver on the mesh too is allowed to be a sliver here
        let mut l = 0.0;
        for &h in &cs {
            l += len3(sub3(pos(m, m.half_edge_next(h)), pos(m, h)));
        }
        if fa > 1e-4 * l * l {
            return true;
        }
    }
    for i in 0..ts.len() {
        for j in (i + 1)..ts.len() {
            if solid(&ts[i]) && solid(&ts[j]) && tris_overlap(&ts[i].p, &ts[j].p) {
                return true;
            }
        }
    }
    false
}
/// The side of a box a face looks at most: 0 … 5.
fn box_side(m: &Mesh, f: i32) -> usize {
    let n = m.face_normal(f);
    let mut k = 0usize;
    for i in 0..3 {
        if n[i].abs() > n[k].abs() {
            k = i;
        }
    }
    k * 2 + if n[k] < 0.0 { 1 } else { 0 }
}
/// Unwrap `faces` into the second set, cut at sharp edges and, where a piece still is not one sheet, by the side of a
/// box each face looks at. → the pieces as face lists.
fn unwrap_second(m: &mut Mesh, faces: Option<&[i32]>) -> Vec<Vec<i32>> {
    let mut had = vec![0u8; m.nh];
    for h in 0..m.nh as i32 {
        had[h as usize] = if m.edge_flag(h, FL_SEAM) { 1 } else { 0 };
    }
    seams_from_sharp(m, 60.0);
    let isl = islands(m, faces, true);
    for i in &isl {
        let mut edges: HashSet<usize> = HashSet::new();
        for &f in &i.faces {
            for h in m.face_corners(f) {
                let a = i.wedges.get(h as usize).copied().unwrap_or(0).max(0) as usize;
                let b = i.wedges.get(m.half_edge_next(h) as usize).copied().unwrap_or(0).max(0) as usize;
                let key = if a < b { a * i.n_w + b } else { b * i.n_w + a };
                edges.insert(key);
            }
        }
        if (i.n_w as i64) - (edges.len() as i64) + (i.faces.len() as i64) == 1 {
            continue; // a disk lies flat as it is
        }
        let mine: HashSet<i32> = i.faces.iter().copied().collect();
        for &f in &i.faces {
            for h in m.face_corners(f) {
                let t = m.half_edge_twin(h);
                if t >= 0 && mine.contains(&m.half_edge_face(t)) && box_side(m, f) != box_side(m, m.half_edge_face(t)) {
                    m.set_edge_flag(h, FL_SEAM, true);
                }
            }
        }
    }
    unwrap(m, faces, "angle", false, 0.01, SECOND, true);
    let out: Vec<Vec<i32>> = islands(m, faces, true).iter().map(|i| i.faces.clone()).collect();
    for h in 0..m.nh as i32 {
        if !m.he_dead(h) && m.edge_flag(h, FL_SEAM) && had[h as usize] == 0 {
            m.set_edge_flag(h, FL_SEAM, false);
        }
    }
    out
}
/// A face laid flat on its own plane (the last resort: it always has its true shape).
fn flat_face(m: &mut Mesh, f: i32) {
    let cs = m.face_corners(f);
    if cs.is_empty() {
        return;
    }
    let n = m.face_normal(f);
    let p0 = pos(m, cs[0]);
    let p1 = pos(m, *cs.get(1).unwrap_or(&cs[0]));
    let e1 = norm3(sub3(p1, p0));
    let e2 = norm3(cross3(n, e1));
    for &h in &cs {
        let p = sub3(pos(m, h), p0);
        put_uv(m, h, dot3(p, e1), dot3(p, e2), SECOND);
    }
}
/// An island cut into charts that do not lie over themselves: grown face by face from a start, a face taken when it fits.
fn charts(m: &Mesh, fs: &[i32], of: &[Vec<UvTri>]) -> Vec<Vec<i32>> {
    let uv: Vec<f64> = read_uv(m, SECOND).unwrap_or_default();
    let in_isl: HashSet<i32> = fs.iter().copied().collect();
    let mut done: HashSet<i32> = HashSet::new();
    let mut out: Vec<Vec<i32>> = Vec::new();
    let solid_tris: Vec<UvTri> =
        fs.iter().flat_map(|&f| of.get(f as usize).map(|v| v.as_slice()).unwrap_or(&[]).iter().filter(|t| solid(t)).cloned()).collect();
    let cell = cell_for(&solid_tris);
    for &f0 in fs {
        if done.contains(&f0) {
            continue;
        }
        let mut chart: Vec<i32> = Vec::new();
        let mut all: Vec<UvTri> = Vec::new();
        let mut grid = TriGrid::new(cell);
        let mut asked: HashSet<i32> = HashSet::new();
        asked.insert(f0);
        let mut queue: Vec<i32> = vec![f0];
        let mut i = 0usize;
        while i < queue.len() {
            let f = queue[i];
            i += 1;
            let ts: Vec<UvTri> = of.get(f as usize).map(|v| v.as_slice()).unwrap_or(&[]).iter().filter(|t| solid(t)).cloned().collect();
            let mut blocked = false;
            for t in &ts {
                let tp = t.p;
                if grid.any(&all, t, &mut |o| tris_overlap(&tp, &all[o].p)) {
                    blocked = true;
                    break;
                }
            }
            if blocked {
                continue; // left for a later chart
            }
            for t in &ts {
                all.push(t.clone());
                let idx = all.len() - 1;
                let tc = all[idx].clone();
                grid.add(idx, &tc);
            }
            chart.push(f);
            done.insert(f);
            for h in m.face_corners(f) {
                let tw = m.half_edge_twin(h);
                if tw < 0 || m.edge_flag(h, FL_SEAM) {
                    continue;
                }
                let g = m.half_edge_face(tw);
                if in_isl.contains(&g) && !done.contains(&g) && !asked.contains(&g) && uv_joined(m, &uv, h, tw) {
                    asked.insert(g);
                    queue.push(g);
                }
            }
        }
        out.push(chart);
    }
    out
}

pub struct SecondSetOut {
    pub islands: usize,
    pub used: f64,
    pub overlaps: usize,
    pub from: &'static str,
}

/// `makeSecondSet(m, {size, marginPx, from})`: the first set copied (`from: 'first'`, when the mesh has one) or an
/// unwrap of its own; islands that lie over each other or over themselves taken apart; every island at one texel size;
/// packed into the square with `marginPx` pixels of a `size` picture between islands and to the edge.
pub fn make_second_set(m: &mut Mesh, size: f64, margin_px: f64, from: &str) -> Result<SecondSetOut, &'static str> {
    if !(size >= 16.0 && size <= 16384.0) || !(margin_px >= 0.0 && margin_px / size <= 0.1) {
        return Err("uv_range");
    }
    let all = face_list(m, None, true);
    if all.is_empty() {
        return Err("uv_nofaces");
    }
    let first = from != "unwrap" && m.has_attr("uv");
    ensure_uv(m, SECOND);
    let mut groups: Vec<Vec<i32>>;
    if first {
        copy_first_to_second(m);
        let uv1: Vec<f64> = read_uv(m, SECOND).unwrap_or_default();
        let of = uv_tris(m, &uv1);
        let bad: Vec<i32> =
            all.iter().copied().filter(|&f| unusable(m, f, of.get(f as usize).map(|v| v.as_slice()).unwrap_or(&[]))).collect();
        let bad_set: HashSet<i32> = bad.iter().copied().collect();
        let good: Vec<i32> = all.iter().copied().filter(|f| !bad_set.contains(f)).collect();
        groups = if !good.is_empty() { uv_islands(m, Some(&good), SECOND, true) } else { Vec::new() };
        if !bad.is_empty() {
            groups.extend(unwrap_second(m, Some(&bad)));
        }
    } else {
        groups = unwrap_second(m, Some(&all));
    }
    let uv1: Vec<f64> = read_uv(m, SECOND).unwrap_or_default();
    let mut of = uv_tris(m, &uv1);
    let flat: Vec<i32> = all.iter().copied().filter(|&f| unusable(m, f, of.get(f as usize).map(|v| v.as_slice()).unwrap_or(&[]))).collect();
    let flat_set: HashSet<i32> = flat.iter().copied().collect();
    if !flat.is_empty() {
        for &f in &flat {
            flat_face(m, f);
        }
        let mut ng: Vec<Vec<i32>> = groups
            .iter()
            .map(|g| g.iter().copied().filter(|f| !flat_set.contains(f)).collect::<Vec<_>>())
            .filter(|g| !g.is_empty())
            .collect();
        ng.extend(flat.iter().map(|&f| vec![f]));
        groups = ng;
        let uv2: Vec<f64> = read_uv(m, SECOND).unwrap_or_default();
        of = uv_tris(m, &uv2);
    }
    let parts: Vec<Vec<i32>> = groups.iter().flat_map(|g| charts(m, g, &of)).collect();
    let r = pack(m, Some(&all), 0.01, true, SECOND, Some(margin_px / size), Some(&parts));
    if r.failed {
        return Err("uv_margin");
    }
    let c = check_set(m, SECOND);
    Ok(SecondSetOut { islands: parts.len(), used: c.used, overlaps: c.overlaps, from: if first { "first" } else { "unwrap" } })
}
