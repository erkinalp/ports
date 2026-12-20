//! pv/pv-shade.js (0.8 EG.15): shadows on a PV array — `obstructions`, `tableTris`, `blocked` (Möller & Trumbore
//! ray–triangle intersection), `samplePoints`, `shadeGrid` and `beamLoss`.

use crate::js::{arr, jnum, max, min};
use crate::pv::SunAt;
use serde_json::Value;

const EPS: f64 = 1e-9;

/// The obstructions: flat triangles (9 mm values each), the owner of each triangle (`null` or an id) and its bounds.
#[derive(Clone, Debug, Default)]
pub struct Obstructions {
    pub tri: Vec<f64>,
    pub owner: Vec<Value>,
    pub lo: Vec<f64>,
    pub hi: Vec<f64>,
    pub count: usize,
}

/// `obstructions(items)`: items `[{ owner, tris }]` → the triangles and their bounds.
pub fn obstructions(items: &[Value]) -> Obstructions {
    let mut out = Obstructions::default();
    for it in items {
        let t = arr(it.get("tris"));
        let owner = it.get("owner").cloned().unwrap_or(Value::Null);
        let v = |k: usize| t.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let mut i = 0usize;
        while i + 8 < t.len() {
            let tri = [v(i), v(i + 1), v(i + 2), v(i + 3), v(i + 4), v(i + 5), v(i + 6), v(i + 7), v(i + 8)];
            out.tri.extend_from_slice(&tri);
            out.owner.push(owner.clone());
            out.lo.extend_from_slice(&[
                min(min(tri[0], tri[3]), tri[6]),
                min(min(tri[1], tri[4]), tri[7]),
                min(min(tri[2], tri[5]), tri[8]),
            ]);
            out.hi.extend_from_slice(&[
                max(max(tri[0], tri[3]), tri[6]),
                max(max(tri[1], tri[4]), tri[7]),
                max(max(tri[2], tri[5]), tri[8]),
            ]);
            i += 9;
        }
    }
    out.count = out.owner.len();
    out
}

/// `tableTris(corners)`: a table's rectangle as two triangles (`c0 c1 c2`, `c0 c2 c3`).
pub fn table_tris(c: &[[f64; 3]]) -> Vec<f64> {
    let mut out = Vec::with_capacity(18);
    for idx in [0usize, 1, 2, 0, 2, 3] {
        if let Some(p) = c.get(idx) {
            out.extend_from_slice(p);
        }
    }
    out
}

/// `blocked(obs, o, d, skip, tMin)`: does the ray from `o` along `d` meet a triangle of `obs` not owned by `skip`
/// (farther than `tMin`)?
pub fn blocked(obs: &Obstructions, o: [f64; 3], d: [f64; 3], skip: Option<&Value>, t_min: f64) -> bool {
    let inv = [0, 1, 2].map(|a| 1.0 / if d[a].abs() < EPS { EPS } else { d[a] });
    for k in 0..obs.count {
        if let Some(s) = skip
            && obs.owner.get(k) == Some(s)
        {
            continue;
        }
        let j = k * 3;
        let mut t0 = 0.0f64;
        let mut t1 = f64::INFINITY;
        for a in [0usize, 1, 2] {
            let lo = obs.lo.get(j + a).copied().unwrap_or(f64::NAN);
            let hi = obs.hi.get(j + a).copied().unwrap_or(f64::NAN);
            let mut ta = (lo - o[a]) * inv[a];
            let mut tb = (hi - o[a]) * inv[a];
            if ta > tb {
                std::mem::swap(&mut ta, &mut tb);
            }
            if ta > t0 {
                t0 = ta;
            }
            if tb < t1 {
                t1 = tb;
            }
            if t0 > t1 {
                break;
            }
        }
        if t0 > t1 {
            continue;
        }
        let i = k * 9;
        let tv = |q: usize| obs.tri.get(i + q).copied().unwrap_or(f64::NAN);
        let (e1x, e1y, e1z) = (tv(3) - tv(0), tv(4) - tv(1), tv(5) - tv(2));
        let (e2x, e2y, e2z) = (tv(6) - tv(0), tv(7) - tv(1), tv(8) - tv(2));
        let (px, py, pz) = (d[1] * e2z - d[2] * e2y, d[2] * e2x - d[0] * e2z, d[0] * e2y - d[1] * e2x);
        let det = e1x * px + e1y * py + e1z * pz;
        if det.abs() < 1e-12 {
            continue;
        }
        let id = 1.0 / det;
        let (tx, ty, tz) = (o[0] - tv(0), o[1] - tv(1), o[2] - tv(2));
        let u = (tx * px + ty * py + tz * pz) * id;
        if u < 0.0 || u > 1.0 {
            continue;
        }
        let (qx, qy, qz) = (ty * e1z - tz * e1y, tz * e1x - tx * e1z, tx * e1y - ty * e1x);
        let v = (d[0] * qx + d[1] * qy + d[2] * qz) * id;
        if v < 0.0 || u + v > 1.0 {
            continue;
        }
        if (e2x * qx + e2y * qy + e2z * qz) * id > t_min {
            return true;
        }
    }
    false
}

/// The sample points of the modules (`[x, y, z]` in mm) and the module stride used.
#[derive(Clone, Debug, Default)]
pub struct SamplePoints {
    pub pts: Vec<[f64; 3]>,
    pub stride: f64,
}

/// `samplePoints(modules, normal, { perModule, maxModules, lift })`: `perModule` × `perModule` points on each module
/// (every `perModule` is clamped to 1..4), every `stride`-th module past `maxModules`, `lift` mm off the plane.
pub fn sample_points(modules: &[Value], normal: [f64; 3], per_module: f64, max_modules: f64, lift: f64) -> SamplePoints {
    let n = modules.len() as f64;
    let stride = max(1.0, (n / max_modules).ceil());
    let k = max(1.0, min(4.0, crate::js::int32(per_module)));
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let mut m = 0.0f64;
    while m < n {
        if let Some(module) = modules.get(m as usize) {
            let cs = arr(module.get("corners"));
            let cc = |ci: usize, q: usize| cs.get(ci).and_then(|c| c.get(q)).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let mut a_i = 0.0f64;
            while a_i < k {
                let mut b_i = 0.0f64;
                while b_i < k {
                    let s = (a_i + 0.5) / k;
                    let t = (b_i + 0.5) / k;
                    let mut p = [0.0; 3];
                    for (q, slot) in p.iter_mut().enumerate() {
                        *slot = cc(0, q) * (1.0 - s) * (1.0 - t)
                            + cc(1, q) * s * (1.0 - t)
                            + cc(2, q) * s * t
                            + cc(3, q) * (1.0 - s) * t
                            + normal[q] * lift;
                    }
                    pts.push(p);
                    b_i += 1.0;
                }
                a_i += 1.0;
            }
        }
        m += stride;
    }
    SamplePoints { pts, stride }
}

/// A `[12][24]` beam-shading fraction matrix (`None` where the sun is down or behind the plane).
pub type Frac = Vec<Vec<Option<f64>>>;

/// The shade grid: the fractions, the sample count, the rays cast and the triangles kept.
#[derive(Clone, Debug)]
pub struct ShadeGrid {
    pub frac: Frac,
    pub samples: usize,
    pub rays: u64,
    pub triangles: usize,
}

/// `shadeGrid(modules, normal, sunGrid, obs, { owner, perModule, maxModules, lift })`: the share of the sample points
/// shaded from the beam at each solar hour of each month.
pub fn shade_grid(
    modules: &[Value],
    normal: [f64; 3],
    sun_grid: &[Vec<Option<SunAt>>],
    obs: &Obstructions,
    owner: Option<&Value>,
    per_module: f64,
    max_modules: f64,
    lift: f64,
) -> ShadeGrid {
    let pm = if (modules.len() as f64) * per_module * per_module > max_modules * 4.0 { 1.0 } else { per_module };
    let pts = sample_points(modules, normal, pm, max_modules, lift).pts;
    // triangles that can never be hit: wholly below the lowest sample point (the ray only climbs)
    let mut zmin = f64::INFINITY;
    for p in &pts {
        zmin = min(zmin, p[2]);
    }
    let mut keep = Obstructions::default();
    for k in 0..obs.count {
        let hiz = obs.hi.get(k * 3 + 2).copied().unwrap_or(f64::NAN);
        if hiz < zmin - 1.0 {
            continue;
        }
        for q in 0..9 {
            keep.tri.push(obs.tri.get(k * 9 + q).copied().unwrap_or(f64::NAN));
        }
        keep.owner.push(obs.owner.get(k).cloned().unwrap_or(Value::Null));
        for q in 0..3 {
            keep.lo.push(obs.lo.get(k * 3 + q).copied().unwrap_or(f64::NAN));
            keep.hi.push(obs.hi.get(k * 3 + q).copied().unwrap_or(f64::NAN));
        }
        keep.count += 1;
    }
    let mut frac: Frac = Vec::with_capacity(12);
    let mut rays: u64 = 0;
    for m in 0..12 {
        let mut row: Vec<Option<f64>> = Vec::with_capacity(24);
        for h in 0..24 {
            let s = sun_grid.get(m).and_then(|r| r.get(h)).copied().flatten();
            let Some(s) = s else {
                row.push(None);
                continue;
            };
            let dot = s.dir[0] * normal[0] + s.dir[1] * normal[1] + s.dir[2] * normal[2];
            if dot <= 0.0 {
                row.push(None);
                continue;
            }
            let mut n = 0usize;
            if keep.count > 0 {
                for p in &pts {
                    rays += 1;
                    if blocked(&keep, *p, s.dir, owner, 1.0) {
                        n += 1;
                    }
                }
            }
            row.push(if pts.is_empty() { Some(0.0) } else { Some(n as f64 / pts.len() as f64) });
        }
        frac.push(row);
    }
    ShadeGrid { frac, samples: pts.len(), rays, triangles: keep.count }
}

/// A `Frac` as JSON (`null` or a number per hour).
pub fn frac_json(frac: &Frac) -> Value {
    Value::Array(frac.iter().map(|row| Value::Array(row.iter().map(|v| v.map_or(Value::Null, jnum)).collect())).collect())
}

/// `beamLoss(frac, beamGrid, months)`: the share of the beam lost to shadows, weighted by the beam each hour would
/// have delivered; `months` limits the months (default all).
pub fn beam_loss(frac: &Frac, beam_grid: &[Vec<f64>], months: Option<&[usize]>) -> f64 {
    let mut lost = 0.0;
    let mut all = 0.0;
    for m in 0..12 {
        if let Some(ms) = months
            && !ms.contains(&m)
        {
            continue;
        }
        for h in 0..24 {
            let b0 = beam_grid.get(m).and_then(|r| r.get(h)).copied().unwrap_or(0.0);
            let b = if b0 == 0.0 || b0.is_nan() { 0.0 } else { b0 };
            if b > 0.0
                && let Some(f) = frac.get(m).and_then(|r| r.get(h)).copied().flatten()
            {
                lost += b * f;
                all += b;
            }
        }
    }
    if all > 0.0 { lost / all } else { 0.0 }
}
