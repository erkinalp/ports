//! `modeltakeoff/measure.js`: what one model element measures, from its triangles alone (0.11 MT.1). DOM-free.
//! The frame is the one cc-ifc streams: METRES, Y UP. An element is fed piece by piece (one placed geometry at a time),
//! then closed:
//!
//!   Measure::new() · add(verts, stride, indices, matrix) → done() → { tris, bbox: { min, max }, surface, volume,
//!       open, plan, slope, side, sideExact, run, thick, height, long } | null
//!
//!   surface   m²  every face
//!   volume    m³  the closed shells' volume, or null when a piece is not closed (nothing is guessed)
//!   open      how many pieces were not closed
//!   plan      m²  the faces that look up (within 60° of straight up), projected on the ground
//!   slope     m²  the same faces at their true size
//!   side      m²  one side of a wall-like element: the upright faces measured square to its main face, halved
//!   sideExact false when a good part of the upright faces is neither along nor across the main face
//!   run/thick/height/long   extents in plan along/across the main face, upward, and along the long axis in space
//!
//! Everything is 64-bit; triangles of no area are skipped. The closed test welds vertices within WELD of each other and
//! asks that every edge is used once in each direction.
//! `measureMesh(verts, indices, { stride, matrix })` → the same in one call (null for no triangles).

use serde_json::{Value, json};
use std::collections::HashMap;

pub const WELD: f64 = 1e-5;
const UP_COS: f64 = 0.5;
const UPRIGHT: f64 = 0.5;
const OBLIQUE_SHARE: f64 = 0.1;

fn js_round(x: f64) -> f64 {
    cc_m3d::js::round(x)
}

fn hypot3(x: f64, y: f64, z: f64) -> f64 {
    let m = x.abs().max(y.abs()).max(z.abs());
    if m == 0.0 {
        return 0.0;
    }
    let (a, b, c) = (x / m, y / m, z / m);
    m * (a * a + b * b + c * c).sqrt()
}

/// The accumulator of one element's measure.
#[derive(Clone, Debug)]
pub struct Measure {
    pub tris: f64,
    pub surface: f64,
    pub vol: f64,
    pub open: f64,
    pub plan: f64,
    pub slope: f64,
    min_v: [f64; 3],
    max_v: [f64; 3],
    cxx: f64,
    cxz: f64,
    czz: f64,
    up: Vec<f64>,                   // upright faces: hx, hz, area
    pts: Vec<(Vec<f64>, Vec<i64>)>, // per piece: positions, weld ids (-1 unused)
    s_a: f64,
    sx: f64,
    sy: f64,
    sz: f64,
    mxx: f64,
    mxy: f64,
    mxz: f64,
    myy: f64,
    myz: f64,
    mzz: f64,
}

impl Default for Measure {
    fn default() -> Self {
        Self::new()
    }
}

impl Measure {
    pub fn new() -> Measure {
        Measure {
            tris: 0.0,
            surface: 0.0,
            vol: 0.0,
            open: 0.0,
            plan: 0.0,
            slope: 0.0,
            min_v: [f64::INFINITY; 3],
            max_v: [f64::NEG_INFINITY; 3],
            cxx: 0.0,
            cxz: 0.0,
            czz: 0.0,
            up: Vec::new(),
            pts: Vec::new(),
            s_a: 0.0,
            sx: 0.0,
            sy: 0.0,
            sz: 0.0,
            mxx: 0.0,
            mxy: 0.0,
            mxz: 0.0,
            myy: 0.0,
            myz: 0.0,
            mzz: 0.0,
        }
    }

    /// Feed one placed geometry (verts: x y z (+ anything) every `stride` numbers; matrix: column-major 4×4 or None).
    pub fn add(&mut self, verts: &[f64], stride: usize, indices: &[i64], m: Option<&[f64; 16]>) {
        if stride == 0 {
            return;
        }
        let n = verts.len() / stride;
        let mut p = vec![0.0f64; n * 3];
        for i in 0..n {
            let x = verts[i * stride];
            let y = verts[i * stride + 1];
            let z = verts[i * stride + 2];
            if let Some(m) = m {
                p[i * 3] = m[0] * x + m[4] * y + m[8] * z + m[12];
                p[i * 3 + 1] = m[1] * x + m[5] * y + m[9] * z + m[13];
                p[i * 3 + 2] = m[2] * x + m[6] * y + m[10] * z + m[14];
            } else {
                p[i * 3] = x;
                p[i * 3 + 1] = y;
                p[i * 3 + 2] = z;
            }
        }
        let mut vol = 0.0f64;
        let mut used = 0u32;
        let mut edges: HashMap<String, (i64, i64)> = HashMap::new();
        let mut ids: HashMap<String, i64> = HashMap::new();
        let mut weld: Vec<i64> = vec![-1; n];
        let mut t = 0usize;
        while t + 2 < indices.len() {
            let a = indices[t] * 3;
            let b = indices[t + 1] * 3;
            let c = indices[t + 2] * 3;
            let (ax0, ay0, az0) = (p[a as usize], p[(a + 1) as usize], p[(a + 2) as usize]);
            let (bx, by, bz) = (p[b as usize], p[(b + 1) as usize], p[(b + 2) as usize]);
            let (cx, cy, cz) = (p[c as usize], p[(c + 1) as usize], p[(c + 2) as usize]);
            let (ux, uy, uz) = (bx - ax0, by - ay0, bz - az0);
            let (vx, vy, vz) = (cx - ax0, cy - ay0, cz - az0);
            let nx = uy * vz - uz * vy;
            let ny = uz * vx - ux * vz;
            let nz = ux * vy - uy * vx;
            let l = hypot3(nx, ny, nz);
            if !(l > 1e-14) {
                t += 3;
                continue;
            }
            let a_area = l / 2.0;
            let ux1 = nx / l;
            let uy1 = ny / l;
            let uz1 = nz / l;
            used += 1;
            self.surface += a_area;
            vol += (ax0 * (by * cz - bz * cy) + ay0 * (bz * cx - bx * cz) + az0 * (bx * cy - by * cx)) / 6.0;
            if uy1 > UP_COS {
                self.plan += a_area * uy1;
                self.slope += a_area;
            }
            if uy1.abs() < UPRIGHT {
                let h = (ux1 * ux1 + uz1 * uz1).sqrt();
                let hx = ux1 / h;
                let hz = uz1 / h;
                self.cxx += a_area * hx * hx;
                self.cxz += a_area * hx * hz;
                self.czz += a_area * hz * hz;
                self.up.push(hx);
                self.up.push(hz);
                self.up.push(a_area);
            }
            let gx = (ax0 + bx + cx) / 3.0;
            let gy = (ay0 + by + cy) / 3.0;
            let gz = (az0 + bz + cz) / 3.0;
            self.s_a += a_area;
            self.sx += a_area * gx;
            self.sy += a_area * gy;
            self.sz += a_area * gz;
            let k = a_area / 12.0;
            let sx = ax0 + bx + cx;
            let sy = ay0 + by + cy;
            let sz = az0 + bz + cz;
            self.mxx += k * (ax0 * ax0 + bx * bx + cx * cx + sx * sx);
            self.mxy += k * (ax0 * ay0 + bx * by + cx * cy + sx * sy);
            self.mxz += k * (ax0 * az0 + bx * bz + cx * cz + sx * sz);
            self.myy += k * (ay0 * ay0 + by * by + cy * cy + sy * sy);
            self.myz += k * (ay0 * az0 + by * bz + cy * cz + sy * sz);
            self.mzz += k * (az0 * az0 + bz * bz + cz * cz + sz * sz);
            // the closed test's welded ids and edges
            let id_of = |i: i64, weld: &mut Vec<i64>, ids: &mut HashMap<String, i64>| -> i64 {
                let iu = i as usize;
                if weld[iu] >= 0 {
                    return weld[iu];
                }
                let key = format!("{},{},{}", js_round(p[iu * 3] / WELD), js_round(p[iu * 3 + 1] / WELD), js_round(p[iu * 3 + 2] / WELD));
                let v = match ids.get(&key) {
                    Some(v) => *v,
                    None => {
                        let v = ids.len() as i64;
                        ids.insert(key, v);
                        v
                    }
                };
                weld[iu] = v;
                v
            };
            let ia = id_of(indices[t], &mut weld, &mut ids);
            let ib = id_of(indices[t + 1], &mut weld, &mut ids);
            let ic = id_of(indices[t + 2], &mut weld, &mut ids);
            let mut edge = |a: i64, b: i64, edges: &mut HashMap<String, (i64, i64)>| {
                if a == b {
                    return;
                }
                let (key, d) = if a < b { (format!("{a}_{b}"), 1i64) } else { (format!("{b}_{a}"), -1i64) };
                let e = edges.entry(key).or_insert((0, 0));
                e.0 += d;
                e.1 += 1;
            };
            edge(ia, ib, &mut edges);
            edge(ib, ic, &mut edges);
            edge(ic, ia, &mut edges);
            t += 3;
        }
        if used == 0 {
            return;
        }
        self.tris += used as f64;
        for i in 0..n {
            if weld[i] < 0 {
                continue;
            }
            for k in 0..3 {
                let v = p[i * 3 + k];
                if v < self.min_v[k] {
                    self.min_v[k] = v;
                }
                if v > self.max_v[k] {
                    self.max_v[k] = v;
                }
            }
        }
        self.pts.push((p, weld));
        let mut closed = true;
        for e in edges.values() {
            if e.0 != 0 || e.1 % 2 != 0 {
                closed = false;
                break;
            }
        }
        if closed {
            self.vol += vol.abs();
        } else {
            self.open += 1.0;
        }
    }

    /// Close the element: its measure, or null when no triangle had area.
    pub fn done(&self) -> Value {
        if !(self.tris > 0.0) {
            return Value::Null;
        }
        let mut dx = 1.0f64;
        let mut dz = 0.0f64;
        let mut side = Value::Null;
        let mut side_exact = true;
        let upright = self.cxx + self.czz;
        if upright > 1e-12 {
            let ang = 0.5 * (2.0 * self.cxz).atan2(self.cxx - self.czz);
            dx = ang.cos();
            dz = ang.sin();
            let mut along = 0.0f64;
            let mut oblique = 0.0f64;
            let mut i = 0usize;
            while i + 2 < self.up.len() {
                let c = (self.up[i] * dx + self.up[i + 1] * dz).abs();
                let a_area = self.up[i + 2];
                along += a_area * c;
                if c > 0.17 && c < 0.985 {
                    oblique += a_area;
                }
                i += 3;
            }
            side_exact = oblique <= OBLIQUE_SHARE * upright;
            side = Value::from((if side_exact { along } else { upright }) / 2.0);
        }
        let [ax, ay, az] = long_axis(self);
        let mut rmin = f64::INFINITY;
        let mut rmax = f64::NEG_INFINITY;
        let mut tmin = f64::INFINITY;
        let mut tmax = f64::NEG_INFINITY;
        let mut lmin = f64::INFINITY;
        let mut lmax = f64::NEG_INFINITY;
        for (p, w) in &self.pts {
            for (i, wi) in w.iter().enumerate() {
                if *wi < 0 {
                    continue;
                }
                let x = p[i * 3];
                let y = p[i * 3 + 1];
                let z = p[i * 3 + 2];
                let r = -dz * x + dx * z;
                let tt = dx * x + dz * z;
                let l = ax * x + ay * y + az * z;
                if r < rmin {
                    rmin = r;
                }
                if r > rmax {
                    rmax = r;
                }
                if tt < tmin {
                    tmin = tt;
                }
                if tt > tmax {
                    tmax = tt;
                }
                if l < lmin {
                    lmin = l;
                }
                if l > lmax {
                    lmax = l;
                }
            }
        }
        json!({
            "tris": self.tris,
            "bbox": { "min": self.min_v.to_vec(), "max": self.max_v.to_vec() },
            "surface": self.surface,
            "volume": if self.open > 0.0 { Value::Null } else { Value::from(self.vol) },
            "open": self.open,
            "plan": self.plan,
            "slope": self.slope,
            "side": side,
            "sideExact": side_exact,
            "run": rmax - rmin,
            "thick": tmax - tmin,
            "height": self.max_v[1] - self.min_v[1],
            "long": lmax - lmin,
        })
    }
}

/// The long axis: the eigenvector of the largest eigenvalue of the surface's covariance (Jacobi rotations on a 3×3).
fn long_axis(s: &Measure) -> [f64; 3] {
    if !(s.s_a > 0.0) {
        return [1.0, 0.0, 0.0];
    }
    let (mx, my, mz) = (s.sx / s.s_a, s.sy / s.s_a, s.sz / s.s_a);
    let mut a = [
        [s.mxx / s.s_a - mx * mx, s.mxy / s.s_a - mx * my, s.mxz / s.s_a - mx * mz],
        [0.0, s.myy / s.s_a - my * my, s.myz / s.s_a - my * mz],
        [0.0, 0.0, s.mzz / s.s_a - mz * mz],
    ];
    a[1][0] = a[0][1];
    a[2][0] = a[0][2];
    a[2][1] = a[1][2];
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _sweep in 0..24 {
        let off = a[0][1].abs() + a[0][2].abs() + a[1][2].abs();
        if off < 1e-18 {
            break;
        }
        for (p, q) in [(0usize, 1usize), (0, 2), (1, 2)] {
            if a[p][q].abs() < 1e-300 {
                continue;
            }
            let th = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
            let sgn = if th != 0.0 { if th > 0.0 { 1.0 } else { -1.0 } } else { 1.0 };
            let t = sgn / (th.abs() + (th * th + 1.0).sqrt());
            let c = 1.0 / (t * t + 1.0).sqrt();
            let sn = t * c;
            for k in 0..3 {
                let akp = a[k][p];
                let akq = a[k][q];
                a[k][p] = c * akp - sn * akq;
                a[k][q] = sn * akp + c * akq;
            }
            for k in 0..3 {
                let apk = a[p][k];
                let aqk = a[q][k];
                a[p][k] = c * apk - sn * aqk;
                a[q][k] = sn * apk + c * aqk;
            }
            for k in 0..3 {
                let vkp = v[k][p];
                let vkq = v[k][q];
                v[k][p] = c * vkp - sn * vkq;
                v[k][q] = sn * vkp + c * vkq;
            }
        }
    }
    let mut best = 0usize;
    for k in 1..3 {
        if a[k][k] > a[best][best] {
            best = k;
        }
    }
    [v[0][best], v[1][best], v[2][best]]
}

/// `measureMesh(verts, indices, { stride, matrix })`: measure a ready mesh in one call.
pub fn measure_mesh(verts: &[f64], indices: &[i64], stride: usize, matrix: Option<&[f64; 16]>) -> Value {
    let mut m = Measure::new();
    m.add(verts, stride, indices, matrix);
    m.done()
}
