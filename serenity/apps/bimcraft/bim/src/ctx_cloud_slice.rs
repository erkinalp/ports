//! cloud-slice.js — drawing on a point cloud (0.6 DF.22, session bik-draw; the JavaScript 0.14.0 `app/cloud-slice.js`):
//! the cloud's slice at a level's cut height in the plan, a grid of its points for snapping, and what aligns a scan to
//! the building (its floor to a level, its walls square). No DOM, no three.js. Plan millimetres in a storey's own axes.
//!
//! The cloud is read as drawn: positions `pos` (3 per point, relative to the cloud's origin) taken to the plan by one
//! 4 × 4 `M` (column-major): the layer's matrix, the model's scene placement undone and the level's viewer-to-plan —
//! see `plan_matrix`.
//!
//!   plan_matrix(layerMatrix, modelMatrix, C, storeyWorldMm) → M (or None on a singular matrix)
//!   slice_points(pos, n, M, { cutZ, thick, max }) → { xy, n, zs, total }   points within thick / 2 of cutZ (1200 = the
//!       plan's own cut), thinned evenly to `max` (60 000); f64 so a cloud far from the origin keeps its digits
//!   SliceGrid::new(xy, n, cell).nearest(x, y, r) → [x, y] | None   the slice point nearest a plan point within r
//!   square_angle(xy, n, cell) → { angle (degrees, −45…45], strength 0…1, about, walls } | None   the walls' direction
//!       (principal axes of line-like cells voting into ±45°, strongest 0.5° bin smoothed, weighted mean within 1.5°,
//!       then the turn within ±1° in 0.02° steps piling points up along X and Y; worked relative to the slice's middle)
//!   floor_z(pos, n, M, step) → z | None   the densest 20 mm band in the lowest third of the cloud
//!   plan_adjust(A, Mvp) = inv(Mvp) · A · Mvp · rot_z(deg, about) · move_z(dz)

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::HashMap;

use crate::util::{M4, inv4, mul4};

/// `planMatrix(layerMatrix, modelMatrix, C, storeyWorldMm)`: cloud positions → the level's plan (mm, z above the
/// level). `None` when a matrix is singular.
pub fn plan_matrix(layer_matrix: &M4, model_matrix: &M4, c: &M4, storey_world_mm: &M4) -> Option<M4> {
    let s: M4 = [1000.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1000.0, 0.0, 0.0, -1000.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
    let inv_sw = inv4(storey_world_mm)?;
    let inv_c = inv4(c)?;
    let v_to_plan = mul4(&inv_sw, &mul4(&s, &inv_c));
    let inner = mul4(&inv4(model_matrix)?, layer_matrix);
    Some(mul4(&v_to_plan, &inner))
}

/// The slice of a cloud at a level's cut height.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Slice {
    /// x, y pairs of the kept (thinned) points in plan mm.
    pub xy: Vec<f64>,
    pub n: usize,
    pub zs: Vec<f64>,
    /// How many points fell in the band before thinning.
    pub total: usize,
}

/// `slicePoints(pos, n, M, { cutZ, thick, max })`.
pub fn slice_points(pos: &[f32], n: usize, m: &M4, cut_z: f64, thick: f64, max: usize) -> Slice {
    let half = thick / 2.0;
    let mut keep: Vec<usize> = Vec::new();
    let count = n.min(pos.len() / 3);
    for i in 0..count {
        let x = f64::from(pos[i * 3]);
        let y = f64::from(pos[i * 3 + 1]);
        let z = f64::from(pos[i * 3 + 2]);
        let pz = m[2] * x + m[6] * y + m[10] * z + m[14];
        if pz < cut_z - half || pz > cut_z + half {
            continue;
        }
        keep.push(i);
    }
    let step = if keep.len() > max { keep.len() as f64 / max as f64 } else { 1.0 };
    let cnt = keep.len().min(max);
    let mut xy = vec![0.0f64; cnt * 2];
    let mut zs = vec![0.0f64; cnt];
    for k in 0..cnt {
        let idx = ((k as f64 * step).floor() as usize).min(keep.len().saturating_sub(1));
        let Some(&i) = keep.get(idx) else { continue };
        let x = f64::from(pos[i * 3]);
        let y = f64::from(pos[i * 3 + 1]);
        let z = f64::from(pos[i * 3 + 2]);
        xy[k * 2] = m[0] * x + m[4] * y + m[8] * z + m[12];
        xy[k * 2 + 1] = m[1] * x + m[5] * y + m[9] * z + m[13];
        zs[k] = m[2] * x + m[6] * y + m[10] * z + m[14];
    }
    Slice { xy, n: cnt, zs, total: keep.len() }
}

fn grid_key(i: f64, j: f64) -> i32 {
    let a = (i.floor() * 73856093.0) as i64 as i32;
    let b = (j.floor() * 19349663.0) as i64 as i32;
    a ^ b
}

/// A grid of slice points for snapping: each cell keeps the indices of the points in it.
pub struct SliceGrid {
    xy: Vec<f64>,
    n: usize,
    cell: f64,
    map: HashMap<i32, Vec<usize>>,
}

impl SliceGrid {
    /// `new SliceGrid(xy, n, cell = 200)`.
    pub fn new(xy: Vec<f64>, n: usize, cell: f64) -> Self {
        let mut map: HashMap<i32, Vec<usize>> = HashMap::new();
        for i in 0..n {
            if i * 2 + 1 >= xy.len() {
                break;
            }
            let k = grid_key(xy[i * 2] / cell, xy[i * 2 + 1] / cell);
            map.entry(k).or_default().push(i);
        }
        SliceGrid { xy, n, cell, map }
    }

    /// `nearest(x, y, r)`: the slice point nearest a plan point within r, or `None`.
    pub fn nearest(&self, x: f64, y: f64, r: f64) -> Option<[f64; 2]> {
        let c = self.cell;
        let i0 = ((x - r) / c).floor();
        let i1 = ((x + r) / c).floor();
        let j0 = ((y - r) / c).floor();
        let j1 = ((y + r) / c).floor();
        let mut best: isize = -1;
        let mut bd = r * r;
        let mut i = i0;
        while i <= i1 {
            let mut j = j0;
            while j <= j1 {
                if let Some(a) = self.map.get(&grid_key(i, j)) {
                    for &k in a {
                        if k >= self.n || k * 2 + 1 >= self.xy.len() {
                            continue;
                        }
                        let dx = self.xy[k * 2] - x;
                        let dy = self.xy[k * 2 + 1] - y;
                        let d = dx * dx + dy * dy;
                        if d <= bd {
                            bd = d;
                            best = k as isize;
                        }
                    }
                }
                j += 1.0;
            }
            i += 1.0;
        }
        if best < 0 {
            None
        } else {
            let b = best as usize;
            Some([self.xy[b * 2], self.xy[b * 2 + 1]])
        }
    }
}

/// The walls' direction in a slice: degrees (−45…45], a 0…1 strength, the point to turn about and the wall points.
#[derive(Debug, Clone, PartialEq)]
pub struct Square {
    pub angle: f64,
    pub strength: f64,
    pub about: [f64; 2],
    pub walls: f64,
}

fn sharpness(xy: &[f64], n: usize, deg: f64, bin: f64) -> f64 {
    let a = -deg * std::f64::consts::PI / 180.0;
    let (c, s) = (a.cos(), a.sin());
    let mut hx: HashMap<i64, u64> = HashMap::new();
    let mut hy: HashMap<i64, u64> = HashMap::new();
    for i in 0..n {
        let x = xy[i * 2];
        let y = xy[i * 2 + 1];
        let kx = ((x * c - y * s) / bin).floor() as i64;
        let ky = ((x * s + y * c) / bin).floor() as i64;
        *hx.entry(kx).or_insert(0) += 1;
        *hy.entry(ky).or_insert(0) += 1;
    }
    let mut sum = 0.0;
    for v in hx.values() {
        sum += (*v as f64) * (*v as f64);
    }
    for v in hy.values() {
        sum += (*v as f64) * (*v as f64);
    }
    sum
}

struct Cell {
    n: f64,
    x0: f64,
    y0: f64,
    sx: f64,
    sy: f64,
    sxx: f64,
    syy: f64,
    sxy: f64,
}

struct FirstAngle {
    angle: f64,
    strength: f64,
    about: [f64; 2],
    walls: f64,
}

fn angle_once(xy: &[f64], n: usize, cell: f64) -> Option<FirstAngle> {
    let mut cells: Vec<Cell> = Vec::new();
    let mut index: HashMap<(i64, i64), usize> = HashMap::new();
    for i in 0..n {
        let x_raw = xy[i * 2];
        let y_raw = xy[i * 2 + 1];
        let i0 = (x_raw / cell).floor();
        let j0 = (y_raw / cell).floor();
        let key = (i0 as i64, j0 as i64);
        let idx = match index.get(&key) {
            Some(&k) => k,
            None => {
                let k = cells.len();
                cells.push(Cell { n: 0.0, x0: i0 * cell, y0: j0 * cell, sx: 0.0, sy: 0.0, sxx: 0.0, syy: 0.0, sxy: 0.0 });
                index.insert(key, k);
                k
            }
        };
        if let Some(s) = cells.get_mut(idx) {
            let x = x_raw - s.x0;
            let y = y_raw - s.y0;
            s.n += 1.0;
            s.sx += x;
            s.sy += y;
            s.sxx += x * x;
            s.syy += y * y;
            s.sxy += x * y;
        }
    }
    let mut bins = [0.0f64; 180];
    let mut votes: Vec<(f64, f64, f64, f64)> = Vec::new();
    let mut total = 0.0f64;
    for s in &cells {
        if s.n < 8.0 {
            continue;
        }
        let mx = s.sx / s.n;
        let my = s.sy / s.n;
        let cxx = s.sxx / s.n - mx * mx;
        let cyy = s.syy / s.n - my * my;
        let cxy = s.sxy / s.n - mx * my;
        let tr = cxx + cyy;
        let det = cxx * cyy - cxy * cxy;
        let disc = (tr * tr / 4.0 - det).max(0.0).sqrt();
        let l1 = tr / 2.0 + disc;
        let l2 = tr / 2.0 - disc;
        if !(l1 > 0.0) || l2 > l1 * 0.05 {
            continue;
        }
        let mut a = (l1 - cxx).atan2(cxy) * 180.0 / std::f64::consts::PI;
        if cxy.abs() < 1e-12 {
            a = if cxx >= cyy { 0.0 } else { 90.0 };
        }
        a = ((a % 90.0) + 90.0) % 90.0;
        let bi = (a * 2.0).floor().min(179.0).max(0.0) as usize;
        bins[bi] += s.n;
        votes.push((a, s.n, s.x0 + mx, s.y0 + my));
        total += s.n;
    }
    if total == 0.0 {
        return None;
    }
    let mut best = 0usize;
    let mut bw = -1.0f64;
    for i in 0..180 {
        let w = bins[(i + 179) % 180] + 2.0 * bins[i] + bins[(i + 1) % 180];
        if w > bw {
            bw = w;
            best = i;
        }
    }
    let w_a = bins[(best + 179) % 180];
    let w_b = bins[best];
    let w_c = bins[(best + 1) % 180];
    let peak = (best as f64 + 0.5) / 2.0;
    let mut sw = 0.0;
    let mut sa = 0.0;
    let mut sx = 0.0;
    let mut sy = 0.0;
    for &(a, wt, x, y) in &votes {
        let mut d = a - peak;
        if d > 45.0 {
            d -= 90.0;
        }
        if d < -45.0 {
            d += 90.0;
        }
        if d.abs() <= 1.5 {
            sw += wt;
            sa += wt * d;
            sx += wt * x;
            sy += wt * y;
        }
    }
    let mut angle = peak + if sw != 0.0 { sa / sw } else { 0.0 };
    if angle > 45.0 {
        angle -= 90.0;
    }
    if angle <= -45.0 {
        angle += 90.0;
    }
    Some(FirstAngle {
        angle,
        strength: (w_a + w_b + w_c) / total,
        about: if sw != 0.0 { [sx / sw, sy / sw] } else { [0.0, 0.0] },
        walls: sw,
    })
}

/// `squareAngle(xy, n, { cell })`: the walls' direction in the slice, or `None` with no line-like cells.
pub fn square_angle(xy: &[f64], n: usize, cell: f64) -> Option<Square> {
    if n == 0 {
        return None;
    }
    let mut ox = 0.0;
    let mut oy = 0.0;
    for i in 0..n {
        ox += xy[i * 2];
        oy += xy[i * 2 + 1];
    }
    ox /= n as f64;
    oy /= n as f64;
    let mut loc = vec![0.0f64; n * 2];
    for i in 0..n {
        loc[i * 2] = xy[i * 2] - ox;
        loc[i * 2 + 1] = xy[i * 2 + 1] - oy;
    }
    let first = angle_once(&loc, n, cell)?;
    let mut best = first.angle;
    let mut bs = -1.0f64;
    let mut d = -1.0f64;
    while d <= 1.0 + 1e-9 {
        let sc = sharpness(&loc, n, first.angle + d, 10.0);
        if sc > bs {
            bs = sc;
            best = first.angle + d;
        }
        d += 0.02;
    }
    Some(Square { angle: best, strength: first.strength, about: [first.about[0] + ox, first.about[1] + oy], walls: first.walls })
}

/// `floorZ(pos, n, M, { step })`: the floor's height in the plan's z (the densest band in the lowest third).
pub fn floor_z(pos: &[f32], n: usize, m: &M4, step: f64) -> Option<f64> {
    if n == 0 {
        return None;
    }
    let count = n.min(pos.len() / 3);
    let mut zs = vec![0.0f64; count];
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for i in 0..count {
        let x = f64::from(pos[i * 3]);
        let y = f64::from(pos[i * 3 + 1]);
        let z = f64::from(pos[i * 3 + 2]);
        let pz = m[2] * x + m[6] * y + m[10] * z + m[14];
        zs[i] = pz;
        if pz < lo {
            lo = pz;
        }
        if pz > hi {
            hi = pz;
        }
    }
    if !lo.is_finite() || !hi.is_finite() {
        return None;
    }
    let top = lo + (hi - lo) / 3.0;
    let nb = (1.0f64.max(((top - lo) / step).ceil() + 1.0)) as usize;
    let nb = nb.max(1);
    let mut bins = vec![0u32; nb];
    for &z in &zs {
        if z <= top {
            let k = (((z - lo) / step).floor().max(0.0) as usize).min(nb - 1);
            bins[k] += 1;
        }
    }
    let mut b = 0usize;
    for i in 1..nb {
        if bins[i] > bins[b] {
            b = i;
        }
    }
    let mut s = 0.0;
    let mut c = 0usize;
    for &z in &zs {
        let k = ((z - lo) / step).floor();
        if k == b as f64 {
            s += z;
            c += 1;
        }
    }
    if c > 0 { Some(s / c as f64) } else { None }
}

/// `rotZ(deg, about)`: a turn about a plan point (mm), column-major 4 × 4.
pub fn rot_z(deg: f64, about: [f64; 2]) -> M4 {
    let a = deg * std::f64::consts::PI / 180.0;
    let (c, s) = (a.cos(), a.sin());
    let [x, y] = about;
    [c, s, 0.0, 0.0, -s, c, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, x - c * x + s * y, y - s * x - c * y, 0.0, 1.0]
}

/// `moveZ(dz)`: a lift in plan mm.
pub fn move_z(dz: f64) -> M4 {
    [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, dz, 1.0]
}

/// `planAdjust(A, Mvp)`: the same change in the scene: inv(Mvp) · A · Mvp.
pub fn plan_adjust(a: &M4, mvp: &M4) -> Option<M4> {
    Some(mul4(&inv4(mvp)?, &mul4(a, mvp)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_cloud() -> (Vec<f32>, usize) {
        let mut seed: u64 = 7;
        let mut rnd = || -> f64 {
            // the JS seed = (seed * 1103515245 + 12345) & 0x7fffffff in doubles
            seed = ((seed as f64 * 1103515245.0 + 12345.0) as i64 & 0x7fffffff) as u64;
            seed as f64 / 0x7fffffff as f64
        };
        let a = 12.0f64.to_radians();
        let (ca, sa) = (a.cos(), a.sin());
        let mut pts: Vec<[f64; 3]> = Vec::new();
        let mut push = |x: f64, y: f64, z: f64| {
            pts.push([x * ca - y * sa, x * sa + y * ca, z]);
        };
        for i in 0..60 {
            push(i as f64 * 60.0, 0.0, 100.0 + (rnd() - 0.5) * 10.0);
            push(i as f64 * 60.0, 3000.0, 100.0 + (rnd() - 0.5) * 10.0);
            push(0.0, i as f64 * 50.0, 100.0 + (rnd() - 0.5) * 10.0);
            push(4000.0, i as f64 * 50.0, 100.0 + (rnd() - 0.5) * 10.0);
        }
        for i in 0..80 {
            for j in 0..50 {
                if (i * 7 + j * 13) % 5 == 0 {
                    push(i as f64 * 50.0 + rnd() * 10.0, j as f64 * 60.0, (rnd() - 0.5) * 20.0);
                }
            }
        }
        push(100.0, 200.0, 1100.0);
        push(200.0, 300.0, 1200.0);
        push(300.0, 400.0, 1300.0);
        let flat: Vec<f32> = pts.iter().flat_map(|p| p.iter().map(|v| *v as f32)).collect();
        (flat, pts.len())
    }

    #[test]
    fn slice_points_grid_angle_and_floor() {
        // Node oracle values from app/cloud-slice.js (2026-12-20).
        let (pos, n) = sample_cloud();
        let m: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let sp = slice_points(&pos, n, &m, 100.0, 30.0, 500);
        assert_eq!((sp.n, sp.total), (240, 240));
        assert!((sp.xy[0] - 0.0).abs() < 1e-9 && (sp.xy[1] - 0.0).abs() < 1e-9);
        assert!((sp.xy[2] + 623.7350463867188).abs() < 1e-4);
        assert!((sp.xy[3] - 2934.44287109375).abs() < 1e-4);
        assert!((sp.zs[0] - 100.9705581665039).abs() < 1e-4);
        assert!((sp.zs[1] - 97.99264526367188).abs() < 1e-4);
        // thinning keeps the count under max.
        let thin = slice_points(&pos, n, &m, 100.0, 30.0, 100);
        assert_eq!((thin.n, thin.total), (100, 240));
        // the grid snaps to the nearest point within r.
        let grid = SliceGrid::new(sp.xy.clone(), sp.n, 200.0);
        assert_eq!(grid.nearest(sp.xy[0], sp.xy[1], 5.0), Some([sp.xy[0], sp.xy[1]]));
        assert_eq!(grid.nearest(99999.0, 99999.0, 50.0), None);
        let n3 = grid.nearest(sp.xy[2], sp.xy[3], 1.0).unwrap_or([0.0, 0.0]);
        assert!((n3[0] + 623.7350463867188).abs() < 1e-4 && (n3[1] - 2934.44287109375).abs() < 1e-4);

        let sq = square_angle(&sp.xy, sp.n, 400.0).unwrap();
        assert!((sq.angle - 11.940002156306425).abs() < 1e-4, "angle {}", sq.angle);
        assert_eq!(sq.strength, 1.0);
        assert!((sq.about[0] - 2004.6511057159046).abs() < 1e-3 && (sq.about[1] - 1969.7098290714216).abs() < 1e-3);
        assert_eq!(sq.walls, 81.0);
        assert!(square_angle(&[], 0, 400.0).is_none());

        let fz = floor_z(&pos, n, &m, 20.0).unwrap_or(0.0);
        assert!((fz - 0.02542696787160821).abs() < 1e-6);
        let fz10 = floor_z(&pos, n, &m, 10.0).unwrap_or(0.0);
        assert!((fz10 + 4.84232126115569).abs() < 1e-4);
        assert_eq!(floor_z(&[], 0, &m, 20.0), None);
        let _ = n;
    }

    #[test]
    fn slice_matrices_adjust_and_transforms() {
        // Node oracle values from app/cloud-slice.js (2026-12-20).
        let storey: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1000.0, 2000.0, 0.0, 1.0];
        let c: M4 = [0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 500.0, 0.0, 0.0, 1.0];
        let model: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let layer: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 10.0, 20.0, 30.0, 1.0];
        let pm = plan_matrix(&layer, &model, &c, &storey).unwrap_or([0.0; 16]);
        let want: M4 = [0.0, 0.0, -1000.0, 0.0, 1000.0, 0.0, 0.0, 0.0, 0.0, -1000.0, 0.0, 0.0, 19000.0, -32000.0, 490000.0, 1.0];
        for (a, b) in pm.iter().zip(want.iter()) {
            assert!((a - b).abs() < 1e-9, "{pm:?}");
        }
        // a singular matrix gives None rather than panicking.
        let zero: M4 = [0.0; 16];
        assert!(plan_matrix(&layer, &model, &zero, &storey).is_none());

        let rz = rot_z(90.0, [10.0, 20.0]);
        assert!((rz[0] - 6.123233995736766e-17).abs() < 1e-12 && rz[1] == 1.0 && rz[4] == -1.0);
        assert!((rz[12] - 30.0).abs() < 1e-9 && (rz[13] - 10.0).abs() < 1e-9);
        let rz2 = rot_z(30.0, [0.0, 0.0]);
        assert!((rz2[0] - 0.8660254037844387).abs() < 1e-12 && (rz2[1] - 0.49999999999999994).abs() < 1e-12);
        assert_eq!(move_z(5.0), [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 5.0, 1.0]);
        let mvp: M4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 50.0, 1.0];
        let pa = plan_adjust(&rz, &mvp).unwrap_or([0.0; 16]);
        assert!((pa[1] - 1.0).abs() < 1e-12 && pi(pa[4], -1.0) && (pa[12] - 30.0).abs() < 1e-9 && (pa[13] - 10.0).abs() < 1e-9);
    }

    fn pi(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }
}
