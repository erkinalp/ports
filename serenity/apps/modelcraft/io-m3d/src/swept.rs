//! swept-solid.js (0.14 MW.122) — Swept solid, the straight slide: the space a closed solid passes through when slid
//! along d, as one faceted solid, through the manifold kernel. Ported from `modelcraft-v0.14.0/app/swept-solid.js`
//! (`slideSolid`): the union of the solid, the solid moved by d, and for every triangle facing the way of travel the
//! convex hull of the triangle and its moved copy. Corners on the 1 µm grid and the shell tidy of the JS are not yet
//! ported; the result is checked closed and not smaller than the solid. Open: turnSolid, keepSolid, turnSteps.

use cc_manifold::{Manifold, Mesh, Status};

type Tri = [[f64; 3]; 3];
pub const SWEEP_MAX_TRIS: usize = 60000;
const GRID: f64 = 8_388_608.0; // 2^23

pub fn signed_volume(tris: &[Tri], o: [f64; 3]) -> f64 {
    let mut v = 0.0;
    for t in tris {
        let a = [t[0][0] - o[0], t[0][1] - o[1], t[0][2] - o[2]];
        let b = [t[1][0] - o[0], t[1][1] - o[1], t[1][2] - o[2]];
        let c = [t[2][0] - o[0], t[2][1] - o[1], t[2][2] - o[2]];
        v += (a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
    }
    v
}

/// Is every edge shared by exactly two triangles, once each way? (corners compared on the 1 µm grid)
pub fn is_closed(tris: &[Tri]) -> bool {
    use std::collections::{HashMap, HashSet};
    let mut id: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut edges: HashSet<(u32, u32)> = HashSet::new();
    let mut vid = |p: [f64; 3]| -> u32 {
        let k = (cc_m3d::js::round(p[0] * 1e6) as i64, cc_m3d::js::round(p[1] * 1e6) as i64, cc_m3d::js::round(p[2] * 1e6) as i64);
        let n = id.len() as u32;
        *id.entry(k).or_insert(n)
    };
    for t in tris {
        let v = [vid(t[0]), vid(t[1]), vid(t[2])];
        for i in 0..3 {
            let (a, b) = (v[i], v[(i + 1) % 3]);
            if a == b || edges.contains(&(a, b)) {
                return false;
            }
            edges.insert((a, b));
        }
    }
    for &(a, b) in &edges {
        if !edges.contains(&(b, a)) {
            return false;
        }
    }
    !tris.is_empty()
}

/// manifold-3d takes corners as 32-bit floats: the hulls must use the very same numbers.
fn single(p: [f64; 3]) -> [f64; 3] {
    let q = |x: f64| f64::from(((x * GRID).round() / GRID) as f32);
    [q(p[0]), q(p[1]), q(p[2])]
}

fn to_manifold(tris: &[Tri]) -> Option<Manifold> {
    use std::collections::HashMap;
    let mut key: HashMap<(i64, i64, i64), u32> = HashMap::new();
    let mut verts: Vec<f32> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    for t in tris {
        let mut vid = |p: [f64; 3]| -> u32 {
            let k = (cc_m3d::js::round(p[0] * 1e7) as i64, cc_m3d::js::round(p[1] * 1e7) as i64, cc_m3d::js::round(p[2] * 1e7) as i64);
            if let Some(&i) = key.get(&k) {
                return i;
            }
            let i = (verts.len() / 3) as u32;
            key.insert(k, i);
            verts.extend(p.iter().map(|&x| x as f32));
            i
        };
        let a = vid(t[0]);
        let b = vid(t[1]);
        let c = vid(t[2]);
        if a != b && b != c && a != c {
            idx.extend_from_slice(&[a, b, c]);
        }
    }
    if idx.is_empty() {
        return None;
    }
    let mut mesh = Mesh::new(3, verts, idx);
    mesh.merge();
    let man = Manifold::from_mesh_unchecked(&mesh);
    if man.status() != Status::NoError || man.is_empty() {
        return None;
    }
    Some(man)
}

fn tris_of(man: &Manifold, o: [f64; 3]) -> Vec<Tri> {
    let g = man.get_mesh();
    let np = usize::try_from(g.num_prop).unwrap_or(3);
    let vp = |i: u32, k: usize| -> f32 {
        let i = usize::try_from(i).unwrap_or(usize::MAX);
        g.vert_properties.get(i.saturating_mul(np).saturating_add(k)).copied().unwrap_or(f32::NAN)
    };
    let pt = |i: u32| -> [f64; 3] { [o[0] + f64::from(vp(i, 0)), o[1] + f64::from(vp(i, 1)), o[2] + f64::from(vp(i, 2))] };
    g.tri_verts.as_chunks::<3>().0.iter().map(|&[a, b, c]| [pt(a), pt(b), pt(c)]).collect()
}

/// Weld the triangles by corner position, then the shell tidy of swept-solid.js: `solidShells(tidy(P, T))`, `widen`,
/// back to triangles. (The `apart` nudge is kept in the turn's own output path before this.)
pub fn clean_tris(tris: &[Tri]) -> Vec<Tri> {
    use std::collections::HashMap;
    let mut id: HashMap<(i64, i64, i64), usize> = HashMap::new();
    let mut p: Vec<[f64; 3]> = Vec::new();
    let mut key = |q: [f64; 3]| -> (i64, i64, i64) {
        (cc_m3d::js::round(q[0] * 1e6) as i64, cc_m3d::js::round(q[1] * 1e6) as i64, cc_m3d::js::round(q[2] * 1e6) as i64)
    };
    let mut t: Vec<[usize; 3]> = Vec::with_capacity(tris.len());
    for tri in tris {
        let mut ix = [0usize; 3];
        for (i, pnt) in tri.iter().enumerate() {
            let k = key(*pnt);
            let n = if let Some(&v) = id.get(&k) {
                v
            } else {
                let v = p.len();
                id.insert(k, v);
                p.push(*pnt);
                v
            };
            ix[i] = n;
        }
        if ix[0] != ix[1] && ix[1] != ix[2] && ix[0] != ix[2] {
            t.push(ix);
        }
    }
    let t = tidy(&p, &t);
    let t = solid_shells(&p, &t);
    widen(&mut p, &t);
    t.iter().map(|tri| [p[tri[0]], p[tri[1]], p[tri[2]]]).collect()
}

pub struct Sweep {
    pub tris: Vec<Tri>,
    pub volume: f64,
}

fn ready(tris: &[Tri]) -> Result<(Vec<Tri>, f64), &'static str> {
    if tris.is_empty() {
        return Err("not-solid");
    }
    if tris.len() > SWEEP_MAX_TRIS {
        return Err("too-fine");
    }
    if tris.iter().any(|t| t.iter().any(|p| !p.iter().all(|x| x.is_finite()))) {
        return Err("bad");
    }
    let v = signed_volume(tris, tris[0][0]);
    if v == 0.0 || !v.is_finite() {
        return Err("not-solid");
    }
    if v < 0.0 {
        let flipped: Vec<Tri> = tris.iter().map(|t| [t[0], t[2], t[1]]).collect();
        Ok((flipped, -v))
    } else {
        Ok((tris.to_vec(), v))
    }
}

/// `slideSolid(tris, d)`: the swept solid of a slide along `d`. Codes: not-solid, zero-slide, too-fine, bad, failed.
pub fn slide_solid(tris: &[Tri], d: [f64; 3]) -> Result<Sweep, &'static str> {
    if !d.iter().all(|x| x.is_finite()) {
        return Err("bad");
    }
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if !(len > 1e-6) {
        return Err("zero-slide");
    }
    let (ready_tris, own) = ready(tris)?;
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for t in &ready_tris {
        for p in t {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    let o = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let local: Vec<Tri> = ready_tris.iter().map(|t| t.map(|p| single([p[0] - o[0], p[1] - o[1], p[2] - o[2]]))).collect();
    let dloc = single(d);
    let Some(a) = to_manifold(&local) else { return Err("not-solid") };
    let mut hulls: Vec<Manifold> = Vec::new();
    for t in &local {
        let (p0, p1, p2) = (t[0], t[1], t[2]);
        let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let v = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let along = n[0] * dloc[0] + n[1] * dloc[1] + n[2] * dloc[2];
        if !(along > 1e-9 * nl * len) {
            continue;
        }
        let pts: Vec<[f64; 3]> = [p0, p1, p2].iter().flat_map(|p| [*p, [p[0] + dloc[0], p[1] + dloc[1], p[2] + dloc[2]]]).collect();
        let h = Manifold::hull_points(&pts);
        if !h.is_empty() {
            hulls.push(h);
        }
    }
    let moved = a.translate(dloc);
    let mut list: Vec<Manifold> = vec![a, moved];
    if !hulls.is_empty() {
        let u = Manifold::union(&hulls);
        if !u.is_empty() {
            list.push(u);
        }
    }
    let all = Manifold::union(&list);
    if all.is_empty() {
        return Err("failed");
    }
    let tris = clean_tris(&tris_of(&all, o));
    if tris.is_empty() || !is_closed(&tris) {
        return Err("failed");
    }
    let volume = signed_volume(&tris, tris[0][0]);
    if !(volume >= own * (1.0 - 1e-3)) {
        return Err("failed");
    }
    Ok(Sweep { tris, volume })
}

pub const TURN_MAX_STEPS: usize = 360;
pub const TURN_MAX_PIECES: usize = 60000;
const STEP_MAX_DEG: f64 = 45.0;

pub struct TurnSteps {
    pub steps: usize,
    pub gap: f64,
}

/// `turnSteps(rMax, angleDeg, maxGap)`: the steps a turn is cut into and the sagitta really reached.
pub fn turn_steps(r_max: f64, angle_deg: f64, max_gap: f64) -> TurnSteps {
    let a = angle_deg.abs().min(360.0) * core::f64::consts::PI / 180.0;
    let mut steps = (a / (STEP_MAX_DEG * core::f64::consts::PI / 180.0) - 1e-9).ceil();
    if r_max > 0.0 && max_gap < 2.0 * r_max {
        let v = max_gap / (2.0 * r_max);
        let d = 4.0 * v.sqrt().asin();
        if d > 0.0 {
            steps = steps.max((a / d - 1e-9).ceil());
        }
    }
    let steps = steps.max(1.0).min(TURN_MAX_STEPS as f64);
    let n = core::f64::consts::PI / 180.0;
    let _ = n;
    let s = (a / steps / 4.0).sin();
    TurnSteps { steps: steps as usize, gap: 2.0 * r_max * s * s }
}

struct AxisFrame {
    o: [f64; 3],
    u: [f64; 3],
    v: [f64; 3],
    w: [f64; 3],
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn axis_frame(o: [f64; 3], dir: [f64; 3]) -> AxisFrame {
    let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    let k = [dir[0] / len, dir[1] / len, dir[2] / len];
    let mut e = None;
    for i in 0..3 {
        if dir[(i + 1) % 3] == 0.0 && dir[(i + 2) % 3] == 0.0 {
            e = Some(i);
        }
    }
    let (u, v, w) = if let Some(i) = e {
        let unit = |j: usize, s: f64| -> [f64; 3] {
            let mut q = [0.0, 0.0, 0.0];
            q[j] = s;
            q
        };
        let s = dir[i].signum();
        (unit((i + 1) % 3, 1.0), unit((i + 2) % 3, s), unit(i, s))
    } else {
        let a = if k[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let x = cross(a, k);
        let n = (x[0] * x[0] + x[1] * x[1] + x[2] * x[2]).sqrt();
        let u = [x[0] / n, x[1] / n, x[2] / n];
        (u, cross(k, u), k)
    };
    AxisFrame { o, u, v, w }
}
impl AxisFrame {
    fn to(&self, p: [f64; 3]) -> [f64; 3] {
        let q = [p[0] - self.o[0], p[1] - self.o[1], p[2] - self.o[2]];
        [dot(q, self.u), dot(q, self.v), dot(q, self.w)]
    }
    fn back(&self, q: [f64; 3]) -> [f64; 3] {
        [
            self.o[0] + q[0] * self.u[0] + q[1] * self.v[0] + q[2] * self.w[0],
            self.o[1] + q[0] * self.u[1] + q[1] * self.v[1] + q[2] * self.w[1],
            self.o[2] + q[0] * self.u[2] + q[1] * self.v[2] + q[2] * self.w[2],
        ]
    }
}

fn forward_part(t: &Tri, w: [f64; 3]) -> Vec<[f64; 3]> {
    let mut out = Vec::new();
    for i in 0..3 {
        let j = (i + 1) % 3;
        let (a, b) = (t[i], t[j]);
        let (wa, wb) = (w[i], w[j]);
        if wa >= 0.0 {
            out.push(a);
        }
        if (wa > 0.0 && wb < 0.0) || (wa < 0.0 && wb > 0.0) {
            let s = wa / (wa - wb);
            out.push([a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s, a[2] + (b[2] - a[2]) * s]);
        }
    }
    out
}

fn cut_narrow(tris: &[Tri], max: f64, cap: usize) -> Option<(Vec<Tri>, f64)> {
    let mut out: Vec<Tri> = Vec::new();
    let mut stack: Vec<Tri> = tris.to_vec();
    let m2 = max * max;
    let mut widest = 0.0_f64;
    while let Some(t) = stack.pop() {
        let mut k = 0;
        let mut w = -1.0_f64;
        for i in 0..3 {
            let (a, b) = (t[i], t[(i + 1) % 3]);
            let x = (b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]);
            if x > w {
                w = x;
                k = i;
            }
        }
        if w <= m2 {
            out.push(t);
            if w > widest {
                widest = w;
            }
        } else {
            let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
            let h = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
            stack.push([a, h, c]);
            stack.push([h, b, c]);
        }
        if out.len() + stack.len() > cap {
            return None;
        }
    }
    Some((out, widest.sqrt()))
}

pub struct Turn {
    pub tris: Vec<Tri>,
    pub volume: f64,
    pub steps: usize,
    pub gap: f64,
    pub outside: f64,
    pub widest: f64,
}

fn turned(m: &Manifold, k: usize, th: f64) -> Manifold {
    let deg = th * k as f64 * 180.0 / core::f64::consts::PI;
    m.rotate(0.0, 0.0, deg)
}

/// `turnSolid(tris, axisPoint, axisDir, angleDeg, maxGap)`: the swept solid of a turn about an axis.
pub fn turn_solid(tris: &[Tri], axis_point: [f64; 3], axis_dir: [f64; 3], angle_deg: f64, max_gap: f64) -> Result<Turn, &'static str> {
    if !(axis_point.iter().all(|x| x.is_finite()) && axis_dir.iter().all(|x| x.is_finite()) && angle_deg.is_finite() && max_gap > 0.0) {
        return Err("bad");
    }
    let dlen = (axis_dir[0] * axis_dir[0] + axis_dir[1] * axis_dir[1] + axis_dir[2] * axis_dir[2]).sqrt();
    if !(dlen > 1e-9) {
        return Err("axis");
    }
    if !(angle_deg.abs() > 1e-6) {
        return Err("zero-turn");
    }
    let (ready_tris, own) = ready(tris)?;
    let f = axis_frame(axis_point, axis_dir);
    let local: Vec<Tri> = ready_tris.iter().map(|t| t.map(|p| f.to(p))).collect();
    let mut r_max = 0.0_f64;
    for t in &local {
        for p in t {
            r_max = r_max.max((p[0] * p[0] + p[1] * p[1]).sqrt());
        }
    }
    let angle = angle_deg.signum() * angle_deg.abs().min(360.0);
    let ts = turn_steps(r_max, angle, max_gap);
    let steps = ts.steps;
    let gap = ts.gap;
    let th = angle / steps as f64 * core::f64::consts::PI / 180.0;
    let (co, si) = (th.cos(), th.sin());
    let way = angle.signum();
    let rot = |p: [f64; 3]| -> [f64; 3] { [p[0] * co - p[1] * si, p[0] * si + p[1] * co, p[2]] };
    let Some(a) = to_manifold(&local) else { return Err("not-solid") };
    let mut front: Vec<Tri> = Vec::new();
    for t in &local {
        let (p0, p1, p2) = (t[0], t[1], t[2]);
        let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let v = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        let eps = 1e-9 * nl * r_max;
        let w = t.map(|p| {
            let x = way * (n[1] * p[0] - n[0] * p[1]);
            if x.abs() <= eps { 0.0 } else { x }
        });
        if !(w.iter().cloned().fold(f64::NEG_INFINITY, f64::max) > 0.0) {
            continue;
        }
        let poly = forward_part(t, w);
        for i in 1..poly.len().saturating_sub(1) {
            front.push([poly[0], poly[i], poly[i + 1]]);
        }
    }
    let mut wide = 4.0 * gap / th.abs();
    let cap = TURN_MAX_PIECES.max(4 * front.len());
    let cut = loop {
        if let Some(c) = cut_narrow(&front, wide, cap) {
            break c;
        }
        wide *= 1.5;
    };
    let mut hulls: Vec<Manifold> = Vec::new();
    for t in &cut.0 {
        let pts: Vec<[f64; 3]> = t.iter().flat_map(|p| [*p, rot(*p)]).collect();
        let h = Manifold::hull_points(&pts);
        if !h.is_empty() {
            hulls.push(h);
        }
    }
    let outside = gap + th.abs() * cut.1 / 4.0;
    let mut block_parts: Vec<Manifold> = vec![a.clone(), turned(&a, 1, th)];
    if !hulls.is_empty() {
        let u = Manifold::union(&hulls);
        if !u.is_empty() {
            block_parts.push(u);
        }
    }
    let mut block = Manifold::union(&block_parts);
    if block.is_empty() {
        return Err("failed");
    }
    let mut acc: Option<Manifold> = None;
    let mut done = 0usize;
    let mut n = steps;
    let mut m = 1usize;
    while n > 0 {
        if n % 2 == 1 {
            let part = if done > 0 { turned(&block, done, th) } else { block.clone() };
            acc = Some(match acc {
                Some(a) => Manifold::union(&[a, part]),
                None => part,
            });
            done += m;
        }
        if n > 1 {
            let b2 = turned(&block, m, th);
            block = Manifold::union(&[block, b2]);
        }
        n /= 2;
        m *= 2;
    }
    let Some(acc) = acc else { return Err("failed") };
    if acc.is_empty() {
        return Err("failed");
    }
    let g = acc.get_mesh();
    let np = usize::try_from(g.num_prop).unwrap_or(3);
    let vp = |i: u32, k: usize| -> f32 {
        let i = usize::try_from(i).unwrap_or(usize::MAX);
        g.vert_properties.get(i.saturating_mul(np).saturating_add(k)).copied().unwrap_or(f32::NAN)
    };
    let r6 = |x: f64| cc_m3d::js::round(x * 1e6) / 1e6;
    let nv = g.vert_properties.len() / np;
    let mut pos: Vec<[f64; 3]> = (0..nv as u32)
        .map(|i| {
            let q = f.back([f64::from(vp(i, 0)), f64::from(vp(i, 1)), f64::from(vp(i, 2))]);
            [r6(q[0]), r6(q[1]), r6(q[2])]
        })
        .collect();
    let idx: Vec<[usize; 3]> = g.tri_verts.as_chunks::<3>().0.iter().map(|&[i, j, k]| [i as usize, j as usize, k as usize]).collect();
    // apart(P,T): corners on the 1 µm grid, nudging a corner that would share a place into its own side
    {
        use std::collections::HashSet;
        let mut nacc = vec![[0.0_f64; 3]; nv];
        let mut used = vec![false; nv];
        for t in &idx {
            let a = pos[t[0]];
            let b = pos[t[1]];
            let c = pos[t[2]];
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let nn = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            for &i in t {
                used[i] = true;
                for k in 0..3 {
                    nacc[i][k] += nn[k];
                }
            }
        }
        let mut taken: HashSet<(i64, i64, i64)> = HashSet::new();
        let grid = |p: [f64; 3]| -> (i64, i64, i64) {
            (cc_m3d::js::round(p[0] * 1e6) as i64, cc_m3d::js::round(p[1] * 1e6) as i64, cc_m3d::js::round(p[2] * 1e6) as i64)
        };
        let mut outpos = pos.clone();
        for i in 0..nv {
            if !used[i] {
                continue;
            }
            let p = pos[i];
            let mut q = [r6(p[0]), r6(p[1]), r6(p[2])];
            let len = (nacc[i][0] * nacc[i][0] + nacc[i][1] * nacc[i][1] + nacc[i][2] * nacc[i][2]).sqrt();
            let dir = if len > 0.0 { [-nacc[i][0] / len, -nacc[i][1] / len, -nacc[i][2] / len] } else { [1.0, 0.0, 0.0] };
            let mut k = 1usize;
            while taken.contains(&grid(q)) {
                let mut nq = [0.0; 3];
                for j in 0..3 {
                    let extra = if k > 8 && j == k % 3 { (k - 8) as f64 * 1e-6 } else { 0.0 };
                    nq[j] = r6(p[j] + dir[j] * k as f64 * 1.8e-6 + extra);
                }
                q = nq;
                k += 1;
                if k > 100000 {
                    break;
                }
            }
            taken.insert(grid(q));
            outpos[i] = q;
        }
        pos = outpos;
    }
    let out = clean_tris(&idx.iter().map(|t| [pos[t[0]], pos[t[1]], pos[t[2]]]).collect::<Vec<_>>());
    if out.is_empty() {
        return Err("failed");
    }
    if !is_closed(&out) {
        return Err("failed");
    }
    let volume = signed_volume(&out, out[0][0]);
    if !(volume >= own * (1.0 - 1e-3)) {
        return Err("failed");
    }
    Ok(Turn { tris: out, volume, steps, gap, outside, widest: cut.1 })
}

/// `solidShells(P, T)`: without the shells thinner than a micrometre (slivers a union of many touching pieces can
/// leave inside or beside it). P are the corners, T triangles of corner indices.
pub fn solid_shells(p: &[[f64; 3]], t: &[[usize; 3]]) -> Vec<[usize; 3]> {
    let n = p.len();
    let mut up: Vec<usize> = (0..n).collect();
    fn find(up: &mut [usize], mut x: usize) -> usize {
        while up[x] != x {
            let y = up[x];
            up[x] = up[y];
            x = up[x];
        }
        x
    }
    for tri in t {
        let a = find(&mut up, tri[0]);
        for &v in &tri[1..] {
            let b = find(&mut up, v);
            if b != a {
                up[b] = a;
            }
        }
    }
    let mut shells: std::collections::HashMap<usize, (Vec<usize>, f64, [f64; 3])> = std::collections::HashMap::new();
    for (i, tri) in t.iter().enumerate() {
        let k = find(&mut up, tri[0]);
        let e = shells.entry(k).or_insert_with(|| (Vec::new(), 0.0, p[tri[0]]));
        let (a, b, c) = (p[tri[0]], p[tri[1]], p[tri[2]]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let nn = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        e.1 += (nn[0] * nn[0] + nn[1] * nn[1] + nn[2] * nn[2]).sqrt() / 2.0;
        e.0.push(i);
    }
    let mut out = Vec::new();
    for (_, (idx, area, o)) in shells {
        let shell: Vec<Tri> = idx.iter().map(|&i| [p[t[i][0]], p[t[i][1]], p[t[i][2]]]).collect();
        if signed_volume(&shell, o).abs() > area * 1e-6 {
            for ti in idx {
                out.push(t[ti]);
            }
        }
    }
    out
}

/// `widen(Q, T)`: no triangle without area (the model reads such a face as nothing, which opens the solid): its
/// middle corner steps aside.
pub fn widen(q: &mut Vec<[f64; 3]>, t: &[[usize; 3]]) {
    const THIN: f64 = 3e-12;
    let key = |p: [f64; 3]| -> (i64, i64, i64) {
        (cc_m3d::js::round(p[0] * 1e6) as i64, cc_m3d::js::round(p[1] * 1e6) as i64, cc_m3d::js::round(p[2] * 1e6) as i64)
    };
    let mut used: std::collections::HashSet<(i64, i64, i64)> = std::collections::HashSet::new();
    for tri in t {
        for &i in tri {
            used.insert(key(q[i]));
        }
    }
    for pass in 0..6 {
        let mut flat = 0;
        for tri in t {
            let (a, b, c) = (q[tri[0]], q[tri[1]], q[tri[2]]);
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let nn = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            if (nn[0] * nn[0] + nn[1] * nn[1] + nn[2] * nn[2]).sqrt() > THIN {
                continue;
            }
            flat += 1;
            let mut e = 0;
            let mut w = -1.0_f64;
            for i in 0..3 {
                let (p, r) = (q[tri[i]], q[tri[(i + 1) % 3]]);
                let x = ((r[0] - p[0]).powi(2) + (r[1] - p[1]).powi(2) + (r[2] - p[2]).powi(2)).sqrt();
                if x > w {
                    w = x;
                    e = i;
                }
            }
            let (p, r, m) = (q[tri[e]], q[tri[(e + 1) % 3]], tri[(e + 2) % 3]);
            let d = [r[0] - p[0], r[1] - p[1], r[2] - p[2]];
            let k = pass % 3;
            let ax = [if k == 0 { 1.0 } else { 0.0 }, if k == 1 { 1.0 } else { 0.0 }, if k == 2 { 1.0 } else { 0.0 }];
            let mut n = [d[1] * ax[2] - d[2] * ax[1], d[2] * ax[0] - d[0] * ax[2], d[0] * ax[1] - d[1] * ax[0]];
            let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if !(nl > 1e-3 * w) {
                let dotd = d[0] * d[1] + d[1] * d[2] + d[2] * d[0];
                n = [d[1], d[2], d[0]].map(|x: f64| x - d[0] * 0.0 - dotd / (w * w) * d[0]);
                n = [d[1] - d[0] * dotd / (w * w), d[2] - d[1] * dotd / (w * w), d[0] - d[2] * dotd / (w * w)];
            }
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            let len = if len == 0.0 { 1.0 } else { len };
            let step = (1.5e-6_f64).max(2.0 * THIN / w) * (pass + 1) as f64;
            let moved = [
                cc_m3d::js::round((q[m][0] + n[0] / len * step) * 1e6) / 1e6,
                cc_m3d::js::round((q[m][1] + n[1] / len * step) * 1e6) / 1e6,
                cc_m3d::js::round((q[m][2] + n[2] / len * step) * 1e6) / 1e6,
            ];
            if used.contains(&key(moved)) {
                continue;
            }
            used.insert(key(moved));
            q[m] = moved;
        }
        if flat == 0 {
            break;
        }
    }
}

/// `tidy(P, T)`: edges shorter than SHORT are collapsed and triangles flatter than FLAT flipped, only where the
/// surface stays closed. Returns the kept triangles.
pub fn tidy(p: &[[f64; 3]], t: &[[usize; 3]]) -> Vec<[usize; 3]> {
    const SHORT: f64 = 4e-6;
    const FLAT: f64 = 1e-6;
    let mut tris: Vec<Option<[usize; 3]>> = t.iter().map(|x| Some(*x)).collect();
    let mut at: Vec<std::collections::HashSet<usize>> = vec![Default::default(); p.len()];
    for (k, tri) in tris.iter().enumerate() {
        if let Some(tri) = tri {
            for &v in tri {
                at[v].insert(k);
            }
        }
    }
    let d2 = |a: usize, b: usize| -> f64 { (p[a][0] - p[b][0]).powi(2) + (p[a][1] - p[b][1]).powi(2) + (p[a][2] - p[b][2]).powi(2) };
    let around =
        |at: &Vec<std::collections::HashSet<usize>>, tris: &Vec<Option<[usize; 3]>>, v: usize| -> std::collections::HashSet<usize> {
            let mut n = std::collections::HashSet::new();
            for &k in &at[v] {
                if let Some(tri) = tris[k] {
                    for &w in &tri {
                        if w != v {
                            n.insert(w);
                        }
                    }
                }
            }
            n
        };
    let mut collapse = |at: &mut Vec<std::collections::HashSet<usize>>, tris: &mut Vec<Option<[usize; 3]>>, u: usize, v: usize| -> bool {
        let both: Vec<usize> = at[v].iter().copied().filter(|&k| tris[k].is_some_and(|tri| tri.contains(&u))).collect();
        if both.len() != 2 {
            return false;
        }
        let nu = around(at, tris, u);
        let shared = around(at, tris, v).iter().filter(|w| nu.contains(w)).count();
        if shared != 2 {
            return false;
        }
        for k in both {
            if let Some(tri) = tris[k] {
                for &x in &tri {
                    at[x].remove(&k);
                }
            }
            tris[k] = None;
        }
        let ks: Vec<usize> = at[v].iter().copied().collect();
        for k in ks {
            if let Some(tri) = tris[k].as_mut() {
                for x in tri.iter_mut() {
                    if *x == v {
                        *x = u;
                    }
                }
                at[u].insert(k);
            }
        }
        at[v].clear();
        true
    };
    for _pass in 0..6 {
        let mut changed = false;
        for k in 0..tris.len() {
            for i in 0..3 {
                if tris[k].is_none() {
                    break;
                }
                let tri = tris[k].unwrap_or([0; 3]);
                let (a, b) = (tri[i], tri[(i + 1) % 3]);
                if d2(a, b) < SHORT * SHORT && (collapse(&mut at, &mut tris, a, b) || collapse(&mut at, &mut tris, b, a)) {
                    changed = true;
                }
            }
            let Some(tri) = tris[k] else { continue };
            let mut e = 0;
            for i in 1..3 {
                if d2(tri[i], tri[(i + 1) % 3]) > d2(tri[e], tri[(e + 1) % 3]) {
                    e = i;
                }
            }
            let (a, b, c) = (tri[e], tri[(e + 1) % 3], tri[(e + 2) % 3]);
            let u = [p[b][0] - p[a][0], p[b][1] - p[a][1], p[b][2] - p[a][2]];
            let v = [p[c][0] - p[a][0], p[c][1] - p[a][1], p[c][2] - p[a][2]];
            let nn = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            if (nn[0] * nn[0] + nn[1] * nn[1] + nn[2] * nn[2]).sqrt() > FLAT * d2(a, b).sqrt() {
                continue;
            }
            let other: Vec<usize> = at[a].iter().copied().filter(|&j| j != k && tris[j].is_some_and(|tr| tr.contains(&b))).collect();
            if other.len() != 1 {
                continue;
            }
            let j = other[0];
            let Some(tj) = tris[j] else { continue };
            let Some(d) = tj.iter().copied().find(|&v| v != a && v != b) else { continue };
            if d == c || around(&at, &tris, c).contains(&d) {
                continue;
            }
            for &v in &tri {
                at[v].remove(&k);
            }
            for &v in &tj {
                at[v].remove(&j);
            }
            tris[k] = Some([a, d, c]);
            tris[j] = Some([d, b, c]);
            for x in [k, j] {
                if let Some(tr) = tris[x] {
                    for &v in &tr {
                        at[v].insert(x);
                    }
                }
            }
            changed = true;
        }
        if !changed {
            break;
        }
    }
    tris.into_iter().flatten().collect()
}
