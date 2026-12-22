//! pv-shade.js — shadows on a PV array from the model (0.8 EG.15). No DOM. For each sample point of each module and
//! each sun position of the representative days a ray goes toward the sun; the point is shaded when it meets a
//! triangle of the model or the table of another row. This is the same ray test energy-bim.js uses to find what
//! bounds a room, with Möller & Trumbore's (1997) ray–triangle intersection.
//!
//!   obstructions(items) → obs      items [{ owner (id or null), tris (flat mm) }]; owner is a row's table, which
//!                                  does not shade itself
//!   tableTris(corners) → flat tris   a table's rectangle as two triangles (rows shade the rows behind them)
//!   shadeGrid(modules, normal, sunGrid, obs, { owner, perModule, maxModules, lift }) → { frac: [12][24], samples,
//!       rays, triangles }
//!       frac[m][h] = the share of the sample points shaded from the beam at solar hour h (mid-hour) of month m + 1;
//!       null where the sun is down or behind the plane; sunGrid[m][h] is a pv-sun `sunAt` direction or null
//!   beamLoss(frac, beamGrid) → share of the year's (or a month's) beam lost, weighted by the beam each hour would
//!       have delivered
//! What it does not do: shade the diffuse light, or follow a shadow edge across a cell. A part-shaded module is
//! counted as losing that share of its beam.

const EPS: f64 = 1e-9;

/// One obstruction: its flat triangles (mm) and its owner (a row's table id, or none).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ObsItem {
    pub owner: Option<String>,
    pub tris: Vec<f64>,
}

/// The obstruction triangles flat, with their owner and their box, for the ray test.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Obs {
    pub tri: Vec<f64>,
    pub owner: Vec<Option<String>>,
    pub lo: Vec<f64>,
    pub hi: Vec<f64>,
    pub count: usize,
}

/// `obstructions(items)`: the triangles of every item, flat (9 numbers each), with the owner and the box.
pub fn obstructions(items: &[ObsItem]) -> Obs {
    let mut out = Obs::default();
    for it in items {
        let t = &it.tris;
        let mut i = 0usize;
        while i + 8 < t.len() {
            for q in 0..9 {
                out.tri.push(t[i + q]);
            }
            out.owner.push(it.owner.clone());
            out.lo.push(crate::js::min(t[i], crate::js::min(t[i + 3], t[i + 6])));
            out.lo.push(crate::js::min(t[i + 1], crate::js::min(t[i + 4], t[i + 7])));
            out.lo.push(crate::js::min(t[i + 2], crate::js::min(t[i + 5], t[i + 8])));
            out.hi.push(crate::js::max(t[i], crate::js::max(t[i + 3], t[i + 6])));
            out.hi.push(crate::js::max(t[i + 1], crate::js::max(t[i + 4], t[i + 7])));
            out.hi.push(crate::js::max(t[i + 2], crate::js::max(t[i + 5], t[i + 8])));
            i += 9;
        }
    }
    out.count = out.owner.len();
    out
}

/// `tableTris(corners)`: a table's rectangle as two triangles.
pub fn table_tris(c: [[f64; 3]; 4]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::with_capacity(18);
    for p in [c[0], c[1], c[2], c[0], c[2], c[3]] {
        out.extend_from_slice(&p);
    }
    out
}

/// Does the ray from `o` along `d` meet a triangle of `obs` (not owned by `skip`)? `t_min` is the nearest hit distance
/// that counts (mm; the JS `tMin`, default 1).
pub fn blocked(obs: &Obs, o: [f64; 3], d: [f64; 3], skip: Option<&str>, t_min: f64) -> bool {
    let inv = [
        1.0 / if d[0].abs() < EPS { EPS } else { d[0] },
        1.0 / if d[1].abs() < EPS { EPS } else { d[1] },
        1.0 / if d[2].abs() < EPS { EPS } else { d[2] },
    ];
    let t = &obs.tri;
    let (lo, hi) = (&obs.lo, &obs.hi);
    for k in 0..obs.count {
        if let Some(s) = skip
            && obs.owner.get(k).and_then(|x| x.as_deref()) == Some(s)
        {
            continue;
        }
        let j = k * 3;
        let mut t0 = 0.0_f64;
        let mut t1 = f64::INFINITY;
        for a in 0..3 {
            let mut ta = (lo[j + a] - o[a]) * inv[a];
            let mut tb = (hi[j + a] - o[a]) * inv[a];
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
        let (e1x, e1y, e1z) = (t[i + 3] - t[i], t[i + 4] - t[i + 1], t[i + 5] - t[i + 2]);
        let (e2x, e2y, e2z) = (t[i + 6] - t[i], t[i + 7] - t[i + 1], t[i + 8] - t[i + 2]);
        let px = d[1] * e2z - d[2] * e2y;
        let py = d[2] * e2x - d[0] * e2z;
        let pz = d[0] * e2y - d[1] * e2x;
        let det = e1x * px + e1y * py + e1z * pz;
        if det.abs() < 1e-12 {
            continue;
        }
        let id = 1.0 / det;
        let (tx, ty, tz) = (o[0] - t[i], o[1] - t[i + 1], o[2] - t[i + 2]);
        let u = (tx * px + ty * py + tz * pz) * id;
        if !(0.0..=1.0).contains(&u) {
            continue;
        }
        let qx = ty * e1z - tz * e1y;
        let qy = tz * e1x - tx * e1z;
        let qz = tx * e1y - ty * e1x;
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

/// A module: its four corners in mm (in order round the rectangle).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Module {
    pub corners: [[f64; 3]; 4],
}

/// `samplePoints`' options.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleOpt {
    pub per_module: f64,
    pub max_modules: f64,
    pub lift: f64,
}

impl Default for SampleOpt {
    fn default() -> Self {
        SampleOpt { per_module: 2.0, max_modules: 400.0, lift: 20.0 }
    }
}

/// Sample points of an array's modules (mm, lifted off the plane) and the module stride they were taken at.
pub fn sample_points(modules: &[Module], normal: [f64; 3], o: &SampleOpt) -> (Vec<[f64; 3]>, f64) {
    let n = modules.len() as f64;
    let stride = crate::js::max(1.0, (n / o.max_modules).ceil());
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let k = crate::js::max(1.0, crate::js::min(4.0, o.per_module.trunc()));
    let k = k as i64;
    let mut m = 0usize;
    while m < modules.len() {
        let c = &modules[m].corners;
        for a in 0..k {
            for b in 0..k {
                let s = (a as f64 + 0.5) / k as f64;
                let t = (b as f64 + 0.5) / k as f64;
                let mut p = [0.0_f64; 3];
                for q in 0..3 {
                    p[q] = c[0][q] * (1.0 - s) * (1.0 - t) + c[1][q] * s * (1.0 - t) + c[2][q] * s * t + c[3][q] * (1.0 - s) * t;
                }
                pts.push([p[0] + normal[0] * o.lift, p[1] + normal[1] * o.lift, p[2] + normal[2] * o.lift]);
            }
        }
        m += stride as usize;
    }
    (pts, stride)
}

/// `shadeGrid`'s options: the row's own owner (its table does not shade it) and the sampling.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShadeOpt {
    pub owner: Option<String>,
    pub per_module: f64,
    pub max_modules: f64,
    pub lift: f64,
}

impl ShadeOpt {
    pub fn standard() -> ShadeOpt {
        ShadeOpt { owner: None, per_module: 2.0, max_modules: 400.0, lift: 20.0 }
    }
}

/// `shadeGrid`'s answer: `frac[m][h]` (share of sample points shaded; none where the sun is down or behind the
/// plane), the sample count, the rays cast and the triangles kept.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShadeGrid {
    pub frac: Vec<Vec<Option<f64>>>,
    pub samples: usize,
    pub rays: usize,
    pub triangles: usize,
}

/// `shadeGrid(modules, normal, sunGrid, obs, { owner, perModule, maxModules, lift })`: the shaded share of each
/// month's representative-day hour. `sun_grid[m][h]` is the sun's direction (a `pv_sun::SunAt`'s `dir`) or none.
pub fn shade_grid(modules: &[Module], normal: [f64; 3], sun_grid: &[Vec<Option<[f64; 3]>>], obs: &Obs, o: &ShadeOpt) -> ShadeGrid {
    let per = if (modules.len() as f64) * o.per_module * o.per_module > o.max_modules * 4.0 { 1.0 } else { o.per_module };
    let (pts, _stride) = sample_points(modules, normal, &SampleOpt { per_module: per, max_modules: o.max_modules, lift: o.lift });
    // triangles that can never be hit: wholly below the lowest sample point (the ray only climbs)
    let mut zmin = f64::INFINITY;
    for p in &pts {
        zmin = crate::js::min(zmin, p[2]);
    }
    let mut keep = Obs::default();
    for k in 0..obs.count {
        if obs.hi[k * 3 + 2] < zmin - 1.0 {
            continue;
        }
        for q in 0..9 {
            keep.tri.push(obs.tri[k * 9 + q]);
        }
        keep.owner.push(obs.owner[k].clone());
        for q in 0..3 {
            keep.lo.push(obs.lo[k * 3 + q]);
            keep.hi.push(obs.hi[k * 3 + q]);
        }
        keep.count += 1;
    }
    let mut frac: Vec<Vec<Option<f64>>> = Vec::new();
    let mut rays = 0usize;
    for m in 0..12 {
        let mut row: Vec<Option<f64>> = Vec::new();
        for h in 0..24 {
            let s = sun_grid.get(m).and_then(|r| r.get(h)).copied().flatten();
            let Some(dir) = s else {
                row.push(None);
                continue;
            };
            if dir[0] * normal[0] + dir[1] * normal[1] + dir[2] * normal[2] <= 0.0 {
                row.push(None);
                continue;
            }
            let mut n = 0usize;
            if keep.count > 0 {
                for p in &pts {
                    rays += 1;
                    if blocked(&keep, *p, dir, o.owner.as_deref(), 1.0) {
                        n += 1;
                    }
                }
            }
            row.push(Some(if pts.is_empty() { 0.0 } else { n as f64 / pts.len() as f64 }));
        }
        frac.push(row);
    }
    ShadeGrid { frac, samples: pts.len(), rays, triangles: keep.count }
}

/// `beamLoss(frac, beamGrid, months)`: the share of the beam lost to shadows, weighted by the beam each hour would
/// have delivered. `beam_grid[m][h]` is that beam (0 where there is none); `months` limits the sum to those
/// (0-based) months.
pub fn beam_loss(frac: &[Vec<Option<f64>>], beam_grid: &[Vec<f64>], months: Option<&[usize]>) -> f64 {
    let mut lost = 0.0_f64;
    let mut all = 0.0_f64;
    for m in 0..12 {
        if let Some(ms) = months
            && !ms.contains(&m)
        {
            continue;
        }
        for h in 0..24 {
            let b = beam_grid.get(m).and_then(|r| r.get(h)).copied().unwrap_or(0.0);
            let f = frac.get(m).and_then(|r| r.get(h)).copied().flatten();
            if b > 0.0
                && let Some(f) = f
            {
                lost += b * f;
                all += b;
            }
        }
    }
    if all > 0.0 { lost / all } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modules() -> Vec<Module> {
        vec![
            Module { corners: [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 866.0, 500.0], [0.0, 866.0, 500.0]] },
            Module { corners: [[0.0, 1500.0, 0.0], [1000.0, 1500.0, 0.0], [1000.0, 2366.0, 500.0], [0.0, 2366.0, 500.0]] },
        ]
    }

    #[test]
    fn pv_shade_as_the_js_oracle() {
        let normal = [0.0, -0.5, 0.8660254037844386];
        // Node oracle (app/pv-shade.js on the same input): a 500 mm wide wall at y = 3000 (owner 1) and a flat table
        // behind the array (owner none)
        let wall =
            vec![0.0, 3000.0, 0.0, 500.0, 3000.0, 0.0, 0.0, 3000.0, 8000.0, 0.0, 3000.0, 0.0, 0.0, 3000.0, 8000.0, 500.0, 3000.0, 8000.0];
        let table = table_tris([[0.0, -500.0, 0.0], [1000.0, -500.0, 0.0], [1000.0, -600.0, 0.0], [0.0, -600.0, 0.0]]);
        assert_eq!(
            table,
            vec![0.0, -500.0, 0.0, 1000.0, -500.0, 0.0, 1000.0, -600.0, 0.0, 0.0, -500.0, 0.0, 1000.0, -600.0, 0.0, 0.0, -600.0, 0.0]
        );
        assert_eq!(
            table_tris([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]]),
            vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0, 0.0]
        );
        let obs = obstructions(&[ObsItem { owner: Some("1".into()), tris: wall }, ObsItem { owner: None, tris: table }]);
        assert_eq!(obs.count, 4);
        assert_eq!(obs.owner, vec![Some("1".to_string()), Some("1".to_string()), None, None]);
        assert_eq!(
            obs.tri,
            vec![
                0.0, 3000.0, 0.0, 500.0, 3000.0, 0.0, 0.0, 3000.0, 8000.0, 0.0, 3000.0, 0.0, 0.0, 3000.0, 8000.0, 500.0, 3000.0, 8000.0,
                0.0, -500.0, 0.0, 1000.0, -500.0, 0.0, 1000.0, -600.0, 0.0, 0.0, -500.0, 0.0, 1000.0, -600.0, 0.0, 0.0, -600.0, 0.0
            ]
        );
        assert_eq!(obs.lo, vec![0.0, 3000.0, 0.0, 0.0, 3000.0, 0.0, 0.0, -600.0, 0.0, 0.0, -600.0, 0.0]);
        assert_eq!(obs.hi, vec![500.0, 3000.0, 8000.0, 500.0, 3000.0, 8000.0, 1000.0, -500.0, 0.0, 1000.0, -500.0, 0.0]);

        // a ray toward the wall hits; the wall's owner skips it; another owner's skip leaves it; away misses; a tMin
        // beyond the hit misses
        let o = [250.0, 100.0, 200.0];
        assert!(blocked(&obs, o, [0.0, 0.9, 0.3], None, 1.0));
        assert!(!blocked(&obs, o, [0.0, 0.9, 0.3], Some("1"), 1.0));
        assert!(blocked(&obs, o, [0.0, 0.9, 0.3], Some("2"), 1.0));
        assert!(!blocked(&obs, o, [0.0, -0.9, 0.3], None, 1.0));
        assert!(!blocked(&obs, o, [0.0, 0.9, 0.3], None, 4000.0));

        // the sample points: two per side, 20 mm above the plane
        let mods = modules();
        let (pts, stride) = sample_points(&mods, normal, &SampleOpt::default());
        assert_eq!(stride, 1.0);
        assert_eq!(
            pts,
            vec![
                [250.0, 206.5, 142.32050807568876],
                [250.0, 639.5, 392.3205080756888],
                [750.0, 206.5, 142.32050807568876],
                [750.0, 639.5, 392.3205080756888],
                [250.0, 1706.5, 142.32050807568876],
                [250.0, 2139.5, 392.3205080756888],
                [750.0, 1706.5, 142.32050807568876],
                [750.0, 2139.5, 392.3205080756888]
            ]
        );
        // three per side, every 2nd module past the max, 50 mm up
        let (pts1, stride1) = sample_points(&mods, normal, &SampleOpt { per_module: 3.0, max_modules: 1.0, lift: 50.0 });
        assert_eq!(stride1, 2.0);
        assert_eq!(pts1.len(), 9);
        assert_eq!(pts1[0], [166.66666666666666, 119.33333333333334, 126.63460352255527]);
        assert_eq!(pts1[1], [166.66666666666666, 408.0, 293.30127018922195]);
        assert_eq!(pts1[2], [166.66666666666666, 696.6666666666667, 459.96793685588864]);
        assert_eq!(pts1[6], [833.3333333333334, 119.33333333333334, 126.63460352255527]);
        assert_eq!(pts1[8], [833.3333333333333, 696.6666666666667, 459.9679368558886]);

        // the sun grid: hours 6..18 with a +y direction that climbs (month 6 hour 12 is behind the plane)
        let sun_grid: Vec<Vec<Option<[f64; 3]>>> = (0..12)
            .map(|mi| {
                (0..24)
                    .map(|h| {
                        if !(6..=18).contains(&h) {
                            return None;
                        }
                        if mi == 6 && h == 12 {
                            return Some([0.1, 0.2, -0.1]);
                        }
                        let t = (h - 6) as f64 / 12.0 * std::f64::consts::PI;
                        Some([0.1 + 0.05 * t.sin(), 0.9, 0.6 + 0.02 * mi as f64])
                    })
                    .collect()
            })
            .collect();
        let g = shade_grid(&mods, normal, &sun_grid, &obs, &ShadeOpt::standard());
        assert_eq!((g.samples, g.rays, g.triangles), (8, 1240, 2));
        let want0: Vec<Option<f64>> = vec![
            None,
            None,
            None,
            None,
            None,
            None,
            Some(0.25),
            Some(0.25),
            Some(0.25),
            Some(0.125),
            Some(0.125),
            Some(0.125),
            Some(0.125),
            Some(0.125),
            Some(0.125),
            Some(0.125),
            Some(0.25),
            Some(0.25),
            Some(0.25),
            None,
            None,
            None,
            None,
            None,
        ];
        assert_eq!(g.frac[0], want0);
        let want6: Vec<Option<f64>> = vec![
            None,
            None,
            None,
            None,
            None,
            None,
            Some(0.25),
            Some(0.25),
            Some(0.125),
            Some(0.125),
            Some(0.125),
            Some(0.125),
            None,
            Some(0.125),
            Some(0.125),
            Some(0.125),
            Some(0.125),
            Some(0.25),
            Some(0.25),
            None,
            None,
            None,
            None,
            None,
        ];
        assert_eq!(g.frac[6], want6);
        // the beam each hour would have delivered: 100 + h·10 on hours 7..17
        let beam: Vec<Vec<f64>> =
            (0..12).map(|_| (0..24).map(|h| if (7..=17).contains(&h) { 100.0 + h as f64 * 10.0 } else { 0.0 }).collect()).collect();
        assert_eq!(beam_loss(&g.frac, &beam, None), 0.15744274809160305);
        assert_eq!(beam_loss(&g.frac, &beam, Some(&[5, 6, 7])), 0.1484375);
        assert_eq!(beam_loss(&g.frac, &beam, Some(&[0])), 0.17045454545454544);
        // the owner's own table does not shade it: the wall is skipped, everything is clear
        let g2 = shade_grid(&mods, normal, &sun_grid, &obs, &ShadeOpt { owner: Some("1".into()), ..ShadeOpt::standard() });
        assert_eq!(g2.rays, 1240);
        assert!(g2.frac[0].iter().skip(6).take(13).all(|f| *f == Some(0.0)));
        // a grid whose directions all face away (or are down): no rays, all none
        let down: Vec<Vec<Option<[f64; 3]>>> = (0..12).map(|_| (0..24).map(|_| Some([0.0, 0.0, -1.0])).collect()).collect();
        let g3 = shade_grid(&mods, normal, &down, &obs, &ShadeOpt::standard());
        assert_eq!(g3.rays, 0);
        assert!(g3.frac.iter().all(|r| r.iter().all(|f| f.is_none())));
    }
}
