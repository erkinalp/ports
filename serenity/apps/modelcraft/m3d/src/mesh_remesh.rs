//! mesh/remesh.js (0.7 MD.8) — voxel remesh and retopology helpers. Ported from
//! `modelcraft-v0.14.0/app/mesh/remesh.js`: the signed-distance grid `sdfGrid` (exact distances in a band two voxels wide
//! round the surface, the sign by a winding count along +x rows), the retopology surface `surfaceNear` and
//! `projectVerts`, and the `voxelRemesh` wrapper through the `LevelSet` trait (the JS calls manifold-3d's
//! `Manifold.levelSet`; the Rust manifold wrapper has no level set yet, so no implementer ships here and the voxel
//! remesh itself is untested).

use crate::bvh::BoxTree;
use crate::js;
use crate::mesh_modifiers::{NearestOnTris, triangles_of};
use crate::mesh_ws::Mesh;

/// Squared distance from (px, py, pz) to triangle abc (Ericson 5.1.5, `dist2Tri`).
#[allow(clippy::too_many_arguments)]
fn dist2_tri(px: f64, py: f64, pz: f64, p: &[f64], a: usize, b: usize, c: usize) -> f64 {
    let g = |v: usize, k: usize| p.get(v * 3 + k).copied().unwrap_or(0.0);
    let (ax, ay, az) = (g(a, 0), g(a, 1), g(a, 2));
    let (abx, aby, abz) = (g(b, 0) - ax, g(b, 1) - ay, g(b, 2) - az);
    let (acx, acy, acz) = (g(c, 0) - ax, g(c, 1) - ay, g(c, 2) - az);
    let (apx, apy, apz) = (px - ax, py - ay, pz - az);
    let d1 = abx * apx + aby * apy + abz * apz;
    let d2 = acx * apx + acy * apy + acz * apz;
    let (mut qx, mut qy, mut qz) = (0.0, 0.0, 0.0);
    let at = |s: f64, t: f64, qx: &mut f64, qy: &mut f64, qz: &mut f64| {
        *qx = ax + abx * s + acx * t;
        *qy = ay + aby * s + acy * t;
        *qz = az + abz * s + acz * t;
    };
    if d1 <= 0.0 && d2 <= 0.0 {
        at(0.0, 0.0, &mut qx, &mut qy, &mut qz);
    } else {
        let (bpx, bpy, bpz) = (px - g(b, 0), py - g(b, 1), pz - g(b, 2));
        let d3 = abx * bpx + aby * bpy + abz * bpz;
        let d4 = acx * bpx + acy * bpy + acz * bpz;
        if d3 >= 0.0 && d4 <= d3 {
            at(1.0, 0.0, &mut qx, &mut qy, &mut qz);
        } else {
            let vc = d1 * d4 - d3 * d2;
            if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
                at(d1 / (d1 - d3), 0.0, &mut qx, &mut qy, &mut qz);
            } else {
                let (cpx, cpy, cpz) = (px - g(c, 0), py - g(c, 1), pz - g(c, 2));
                let d5 = abx * cpx + aby * cpy + abz * cpz;
                let d6 = acx * cpx + acy * cpy + acz * cpz;
                if d6 >= 0.0 && d5 <= d6 {
                    at(0.0, 1.0, &mut qx, &mut qy, &mut qz);
                } else {
                    let vb = d5 * d2 - d1 * d6;
                    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
                        at(0.0, d2 / (d2 - d6), &mut qx, &mut qy, &mut qz);
                    } else {
                        let va = d3 * d6 - d5 * d4;
                        if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
                            let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
                            at(1.0 - w, w, &mut qx, &mut qy, &mut qz);
                        } else {
                            let den = 1.0 / (va + vb + vc);
                            at(vb * den, vc * den, &mut qx, &mut qy, &mut qz);
                        }
                    }
                }
            }
        }
    }
    let dx = px - qx;
    let dy = py - qy;
    let dz = pz - qz;
    dx * dx + dy * dy + dz * dz
}

/// The signed-distance samples: positions on a grid of spacing voxel / 2 round the mesh (two voxels of room each side);
/// inside is negative here (turned for the level set by `voxel_remesh`). `Err("grid")` when the grid is too big.
pub struct SdfGrid {
    pub min: [f64; 3],
    pub g: f64,
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    pub d: Vec<f64>,
}

/// `sdfGrid(m, {voxel})`: the samples, or None when the mesh has no bounds or no triangles.
pub fn sdf_grid(m: &Mesh, voxel: f64) -> Result<Option<SdfGrid>, &'static str> {
    let (pos, tri) = triangles_of(m);
    let n = tri.len() / 3;
    let Some(b) = m.bounds() else { return Ok(None) };
    if n == 0 {
        return Ok(None);
    }
    let g = voxel / 2.0;
    let pad = 2.0 * voxel;
    let min = [b.min[0] - pad, b.min[1] - pad, b.min[2] - pad];
    let nx = ((b.max[0] - b.min[0] + 2.0 * pad) / g).ceil() as usize + 1;
    let ny = ((b.max[1] - b.min[1] + 2.0 * pad) / g).ceil() as usize + 1;
    let nz = ((b.max[2] - b.min[2] + 2.0 * pad) / g).ceil() as usize + 1;
    if nx * ny * nz > 24_000_000 {
        return Err("grid");
    }
    let band = 2.0 * voxel;
    let far = band * band;
    let mut d = vec![(far as f32) as f64; nx * ny * nz];
    let at = |i: usize, j: usize, k: usize| -> usize { (k * ny + j) * nx + i };
    // the band: each triangle against the grid points in its box grown by the band
    for t in 0..n {
        let a = tri[t * 3];
        let bb = tri[t * 3 + 1];
        let c = tri[t * 3 + 2];
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for v in [a, bb, c] {
            for q in 0..3 {
                let x = pos.get(v as usize * 3 + q).copied().unwrap_or(0.0);
                if x < lo[q] {
                    lo[q] = x;
                }
                if x > hi[q] {
                    hi[q] = x;
                }
            }
        }
        let i0 = (((lo[0] - band - min[0]) / g).floor() as i64).max(0);
        let j0 = (((lo[1] - band - min[1]) / g).floor() as i64).max(0);
        let k0 = (((lo[2] - band - min[2]) / g).floor() as i64).max(0);
        let i1 = (((hi[0] + band - min[0]) / g).ceil() as i64).min(nx as i64 - 1);
        let j1 = (((hi[1] + band - min[1]) / g).ceil() as i64).min(ny as i64 - 1);
        let k1 = (((hi[2] + band - min[2]) / g).ceil() as i64).min(nz as i64 - 1);
        if i1 < i0 || j1 < j0 || k1 < k0 {
            continue;
        }
        for k in k0..=k1 {
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let idx = at(i as usize, j as usize, k as usize);
                    let q = dist2_tri(
                        min[0] + i as f64 * g,
                        min[1] + j as f64 * g,
                        min[2] + k as f64 * g,
                        &pos,
                        a as usize,
                        bb as usize,
                        c as usize,
                    );
                    if q < d[idx] {
                        d[idx] = (q as f32) as f64;
                    }
                }
            }
        }
    }
    for x in d.iter_mut() {
        *x = ((*x).sqrt() as f32) as f64;
    }
    // the sign: along each row (j, k) a ray in +x; the winding count (+1 through a face turned against the ray, −1 with
    // it)
    let mut boxes = vec![0.0; n * 6];
    for t in 0..n {
        for q in 0..3 {
            let vs = [tri[t * 3], tri[t * 3 + 1], tri[t * 3 + 2]];
            let xs = [
                pos.get(vs[0] as usize * 3 + q).copied().unwrap_or(0.0),
                pos.get(vs[1] as usize * 3 + q).copied().unwrap_or(0.0),
                pos.get(vs[2] as usize * 3 + q).copied().unwrap_or(0.0),
            ];
            boxes[t * 6 + q] = xs[0].min(xs[1]).min(xs[2]);
            boxes[t * 6 + 3 + q] = xs[0].max(xs[1]).max(xs[2]);
        }
    }
    let tree = BoxTree::new(&boxes);
    let size = {
        let l = js::hypot3(b.max[0] - b.min[0], b.max[1] - b.min[1], b.max[2] - b.min[2]);
        if l == 0.0 { 1.0 } else { l }
    };
    let jit = size * 3.1e-7;
    for k in 0..nz {
        for j in 0..ny {
            let y = min[1] + j as f64 * g + jit;
            let z = min[2] + k as f64 * g + jit * 1.7;
            let mut xs: Vec<(f64, i32)> = Vec::new();
            tree.ray([min[0] - g, y, z], [1.0, 0.0, 0.0], f64::INFINITY, |t| {
                let t = t as usize;
                let a = tri.get(t * 3).copied().unwrap_or(0) as usize;
                let bb = tri.get(t * 3 + 1).copied().unwrap_or(0) as usize;
                let c = tri.get(t * 3 + 2).copied().unwrap_or(0) as usize;
                let gq = |v: usize, q: usize| pos.get(v * 3 + q).copied().unwrap_or(0.0);
                let (ay, az) = (gq(a, 1) - y, gq(a, 2) - z);
                let (by, bz) = (gq(bb, 1) - y, gq(bb, 2) - z);
                let (cy, cz) = (gq(c, 1) - y, gq(c, 2) - z);
                let w0 = by * cz - bz * cy;
                let w1 = cy * az - cz * ay;
                let w2 = ay * bz - az * by;
                if !((w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0) || (w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0)) {
                    return false;
                }
                let s = w0 + w1 + w2;
                if s.abs() < 1e-30 {
                    return false;
                }
                xs.push(((w0 * gq(a, 0) + w1 * gq(bb, 0) + w2 * gq(c, 0)) / s, if s < 0.0 { 1 } else { -1 }));
                false
            });
            xs.sort_by(|p, q| p.0.partial_cmp(&q.0).unwrap_or(std::cmp::Ordering::Equal));
            let mut c = 0usize;
            let mut wind = 0i32;
            for i in 0..nx {
                let x = min[0] + i as f64 * g;
                while c < xs.len() && xs[c].0 < x {
                    wind += xs[c].1;
                    c += 1;
                }
                if wind > 0 {
                    let idx = at(i, j, k);
                    d[idx] = -d[idx]; // inside: negative here, turned for the level set
                }
            }
        }
    }
    Ok(Some(SdfGrid { min, g, nx, ny, nz, d }))
}

/// A level-set mesher: the JS passes manifold-3d's `Manifold.levelSet(sdf, {min, max}, voxel, 0, -1)` and reads the
/// triangles back from the surface. Returns (points, triangles).
pub trait LevelSet {
    fn level_set(
        &mut self,
        sdf: &dyn Fn([f64; 3]) -> f64,
        min: [f64; 3],
        max: [f64; 3],
        voxel: f64,
    ) -> Result<(Vec<[f64; 3]>, Vec<[i32; 3]>), &'static str>;
}

pub struct RemeshOut {
    pub mesh: Mesh,
    pub notes: Vec<String>,
}

/// `voxelRemesh(M, m, {voxel})` → {mesh, notes}: the SDF grid, then the level set, then the mesh from the triangles.
pub fn voxel_remesh(m: &Mesh, voxel: f64, level: &mut dyn LevelSet) -> Result<RemeshOut, &'static str> {
    let mut notes: Vec<String> = Vec::new();
    if !m.info().closed {
        notes.push("open".to_string());
    }
    let Some(grid) = sdf_grid(m, voxel)? else {
        return Ok(RemeshOut { mesh: m.clone_mesh(), notes: vec!["empty".to_string()] });
    };
    let SdfGrid { min, g, nx, ny, nz, d } = grid;
    let val = |i: i64, j: i64, k: i64| -> f64 {
        let k = k.clamp(0, nz as i64 - 1) as usize;
        let j = j.clamp(0, ny as i64 - 1) as usize;
        let i = i.clamp(0, nx as i64 - 1) as usize;
        d[(k * ny + j) * nx + i]
    };
    // manifold wants positive inside: the grid holds inside as negative
    let sdf = |p: [f64; 3]| -> f64 {
        let fx = (p[0] - min[0]) / g;
        let fy = (p[1] - min[1]) / g;
        let fz = (p[2] - min[2]) / g;
        let i = fx.floor() as i64;
        let j = fy.floor() as i64;
        let k = fz.floor() as i64;
        let (u, v, w) = (fx - i as f64, fy - j as f64, fz - k as f64);
        let c00 = val(i, j, k) * (1.0 - u) + val(i + 1, j, k) * u;
        let c10 = val(i, j + 1, k) * (1.0 - u) + val(i + 1, j + 1, k) * u;
        let c01 = val(i, j, k + 1) * (1.0 - u) + val(i + 1, j, k + 1) * u;
        let c11 = val(i, j + 1, k + 1) * (1.0 - u) + val(i + 1, j + 1, k + 1) * u;
        -((c00 * (1.0 - v) + c10 * v) * (1.0 - w) + (c01 * (1.0 - v) + c11 * v) * w)
    };
    let max = [min[0] + (nx - 1) as f64 * g, min[1] + (ny - 1) as f64 * g, min[2] + (nz - 1) as f64 * g];
    let (pts, tris) = level.level_set(&sdf, min, max, voxel)?;
    let faces: Vec<Vec<i32>> = tris.iter().map(|t| vec![t[0], t[1], t[2]]).collect();
    let out = Mesh::from_lists(&pts, &faces)?;
    if out.face_count() == 0 {
        notes.push("empty".to_string());
    }
    Ok(RemeshOut { mesh: out, notes })
}

// ---- retopology ----
/// `surfaceNear(tris)`: a surface to snap to, near(p) → the nearest point on it and its distance.
pub fn surface_near(pos: &[f64], tri: &[i32]) -> NearestOnTris {
    NearestOnTris::new(pos, tri)
}

/// Put each vertex on the surface (one undo step's worth: run it inside a mesh edit) → the number moved.
pub fn project_verts(m: &mut Mesh, verts: &[i32], near: &NearestOnTris) -> usize {
    let mut n = 0usize;
    for &v in verts {
        if v < 0 || v as usize >= m.nv || m.vert_dead(v) {
            continue;
        }
        let p = m.pos(v);
        let Some(h) = near.nearest(p) else { continue };
        m.set_pos(v, h.q[0], h.q[1], h.q[2]);
        n += 1;
    }
    n
}
