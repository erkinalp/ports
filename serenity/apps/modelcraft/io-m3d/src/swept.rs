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
    let tris = tris_of(&all, o);
    if tris.is_empty() || !is_closed(&tris) {
        return Err("failed");
    }
    let volume = signed_volume(&tris, tris[0][0]);
    if !(volume >= own * (1.0 - 1e-3)) {
        return Err("failed");
    }
    Ok(Sweep { tris, volume })
}
