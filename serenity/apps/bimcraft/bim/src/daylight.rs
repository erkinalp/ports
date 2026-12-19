//! daylight-bim.js — the average daylight factor of each room and the sky angle a window sees (0.6 LC.20; the
//! JavaScript 0.14.0 `app/daylight-bim.js`). Design aid by the published formula (Littlefair; BRE 209, BS 8206-2,
//! CIBSE LG10), not a simulation and not a compliance check:
//!
//!   ADF (%) = T · Ag · θ · M / (A · (1 − R²))   summed over the room's windows
//!
//! This module is the pure half: the exact section sky angle through triangles, the mean reflectance, the average
//! daylight factor, its bands and the window facing. The model walk (gatherRooms, daylight, daylightCsv) waits on
//! the IFC geometry in cc-io-ifc.

#![allow(clippy::arithmetic_side_effects)]

use crate::js::max;

pub const DEFAULT_T: f64 = 0.7;
pub const DEFAULT_GLAZED_SHARE: f64 = 0.75;
pub const DEFAULT_M: f64 = 1.0;
pub const GLASS_R: f64 = 0.1;
const D2R: f64 = std::f64::consts::PI / 180.0;
const R2D: f64 = 180.0 / std::f64::consts::PI;
const EPS: f64 = 1e-6;
/// How far a window may sit from a room's inside surface and still be its window (a thick wall and half the frame), m.
pub const NEAR: f64 = 0.75;
/// Where across the window's width θ is measured; θ = the mean of the five.
pub const SECTIONS: [f64; 5] = [0.1, 0.3, 0.5, 0.7, 0.9];

/// Floor, wall and ceiling reflectances.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reflectance {
    pub floor: f64,
    pub wall: f64,
    pub ceiling: f64,
}

impl Default for Reflectance {
    fn default() -> Self {
        Reflectance { floor: 0.2, wall: 0.5, ceiling: 0.7 }
    }
}

/// The inside surfaces of a room (m²), as gatherRooms gives them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Areas {
    pub floor: f64,
    pub wall: f64,
    pub ceiling: f64,
    pub glass: f64,
}

/// One window's glazed area (m²) and sky angle (degrees).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WindowDf {
    pub glazed: f64,
    pub theta: f64,
}

/// `sectionTheta(origin, n, tris)`: the sky angle θ (degrees) a window sees and the blocked angular intervals (degrees).
/// `origin` [x, y, z] m; `n` the outward horizontal unit vector (only n[0], n[1] used); `tris` a flat array of 9
/// numbers per triangle (m, Z up).
#[derive(Debug, Clone, PartialEq)]
pub struct SectionTheta {
    pub theta: f64,
    pub blocked: Vec<[f64; 2]>,
}

/// Merge intervals and return their total length (degrees), clipped to [lo, hi].
fn covered(list: &[[f64; 2]], lo: f64, hi: f64) -> (f64, Vec<[f64; 2]>) {
    let mut a: Vec<[f64; 2]> =
        list.iter().map(|iv| [max(lo, iv[0].min(iv[1])), (hi).min(iv[0].max(iv[1]))]).filter(|iv| iv[1] > iv[0]).collect();
    a.sort_by(|p, q| p[0].partial_cmp(&q[0]).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<[f64; 2]> = Vec::new();
    for iv in a {
        if let Some(last) = out.last_mut()
            && iv[0] <= last[1] + 1e-9
        {
            last[1] = max(last[1], iv[1]);
            continue;
        }
        out.push(iv);
    }
    let total = out.iter().map(|iv| iv[1] - iv[0]).sum();
    (total, out)
}

fn tri_point(tris: &[f64], i: usize) -> Option<[f64; 3]> {
    Some([*tris.get(i)?, *tris.get(i + 1)?, *tris.get(i + 2)?])
}

/// `sectionTheta(origin, n, tris)`.
pub fn section_theta(origin: [f64; 3], n: [f64; 3], tris: &[f64]) -> SectionTheta {
    let s = [n[1], -n[0]];
    let [ox, oy, oz] = origin;
    let mut blocked: Vec<[f64; 2]> = Vec::new();
    let mut i = 0usize;
    while i + 8 < tris.len() {
        if let (Some(p0), Some(p1), Some(p2)) = (tri_point(tris, i), tri_point(tris, i + 3), tri_point(tris, i + 6)) {
            let d = [
                (p0[0] - ox) * s[0] + (p0[1] - oy) * s[1],
                (p1[0] - ox) * s[0] + (p1[1] - oy) * s[1],
                (p2[0] - ox) * s[0] + (p2[1] - oy) * s[1],
            ];
            let all_pos = d[0] > EPS && d[1] > EPS && d[2] > EPS;
            let all_neg = d[0] < -EPS && d[1] < -EPS && d[2] < -EPS;
            if !(all_pos || all_neg) {
                let uv = |q: [f64; 3]| [(q[0] - ox) * n[0] + (q[1] - oy) * n[1], q[2] - oz];
                let uvs = [uv(p0), uv(p1), uv(p2)];
                if !(uvs[0][0] <= EPS && uvs[1][0] <= EPS && uvs[2][0] <= EPS) {
                    let mut pts: Vec<[f64; 2]> = Vec::new();
                    for k in 0..3usize {
                        let a = k;
                        let b = (k + 1) % 3;
                        let (Some(&da), Some(&ua)) = (d.get(a), uvs.get(a)) else { continue };
                        if da.abs() <= EPS {
                            pts.push(ua);
                        }
                        if let (Some(&db), Some(&ub)) = (d.get(b), uvs.get(b))
                            && ((da > EPS && db < -EPS) || (da < -EPS && db > EPS))
                        {
                            let t = da / (da - db);
                            pts.push([ua[0] + t * (ub[0] - ua[0]), ua[1] + t * (ub[1] - ua[1])]);
                        }
                    }
                    if pts.len() >= 2 {
                        let ang = |p: [f64; 2]| -> f64 {
                            if p[0] <= EPS * 1.000001 {
                                if p[1] >= 0.0 { std::f64::consts::FRAC_PI_2 } else { -std::f64::consts::FRAC_PI_2 }
                            } else {
                                p[1].atan2(p[0])
                            }
                        };
                        let mut front: Vec<[f64; 2]> = Vec::new();
                        for a in 0..pts.len() {
                            for b in (a + 1)..pts.len() {
                                let Some(&pa) = pts.get(a) else { continue };
                                let Some(&qb) = pts.get(b) else { continue };
                                let mut p = pa;
                                let mut q = qb;
                                if p[0] < EPS && q[0] < EPS {
                                    continue;
                                }
                                if p[0] < EPS || q[0] < EPS {
                                    let den = q[0] - p[0];
                                    if den == 0.0 {
                                        continue;
                                    }
                                    let t = (EPS - p[0]) / den;
                                    let m = [EPS, p[1] + t * (q[1] - p[1])];
                                    if p[0] < EPS {
                                        p = m;
                                    } else {
                                        q = m;
                                    }
                                }
                                front.push(p);
                                front.push(q);
                            }
                        }
                        if let Some(&f0) = front.first() {
                            let mut lo_a = ang(f0);
                            let mut hi_a = lo_a;
                            for p in &front {
                                let a = ang(*p);
                                if a < lo_a {
                                    lo_a = a;
                                }
                                if a > hi_a {
                                    hi_a = a;
                                }
                            }
                            let a0 = lo_a * R2D;
                            let a1 = hi_a * R2D;
                            if a1 > 0.0 && a0 < 90.0 {
                                blocked.push([a0, a1]);
                            }
                        }
                    }
                }
            }
        }
        i += 9;
    }
    let c = covered(&blocked, 0.0, 90.0);
    SectionTheta { theta: max(0.0, 90.0 - c.0), blocked: c.1 }
}

/// `meanReflectance(areas, refl)`
pub fn mean_reflectance(areas: Areas, refl: Reflectance) -> f64 {
    let a = areas.floor + areas.wall + areas.ceiling + areas.glass;
    if a > 0.0 {
        (areas.floor * refl.floor + areas.wall * refl.wall + areas.ceiling * refl.ceiling + areas.glass * GLASS_R) / a
    } else {
        0.0
    }
}

/// `averageDF({ A, R, windows }, { T, M })`, in percent.
pub fn average_df(a: f64, r: f64, windows: &[WindowDf], t: f64, m: f64) -> f64 {
    if !(a > 0.0) || !(r < 1.0) {
        return 0.0;
    }
    let mut s = 0.0;
    for w in windows {
        s += t * w.glazed * w.theta * m;
    }
    s / (a * (1.0 - r * r))
}

/// `band(df)`: under 2 % low, 2–5 % mid, 5 % and over high.
pub fn band(df: f64) -> &'static str {
    if df < 2.0 {
        "low"
    } else if df < 5.0 {
        "mid"
    } else {
        "high"
    }
}

/// `facing(tris)`: the level direction across which a window is thinnest (its glass faces that way, one way or the
/// other), as [cos, sin].
pub fn facing(tris: &[f64]) -> [f64; 2] {
    let width = |a: f64| -> f64 {
        let (x, y) = (a.cos(), a.sin());
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        let mut i = 0usize;
        while i + 2 < tris.len() {
            if let (Some(&px), Some(&py)) = (tris.get(i), tris.get(i + 1)) {
                let u = px * x + py * y;
                if u < lo {
                    lo = u;
                }
                if u > hi {
                    hi = u;
                }
            }
            i += 3;
        }
        hi - lo
    };
    let mut best = 0.0;
    let mut bw = f64::INFINITY;
    let mut d = 0usize;
    while d < 180 {
        let w = width(d as f64 * D2R);
        if w < bw - 1e-12 {
            bw = w;
            best = d as f64;
        }
        d += 1;
    }
    let mut fine = best;
    let mut f = best - 1.0;
    while f <= best + 1.0 {
        let w = width(f * D2R);
        if w < bw - 1e-12 {
            bw = w;
            fine = f;
        }
        f += 0.1;
    }
    let a = fine * D2R;
    [a.cos(), a.sin()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3]) -> Vec<f64> {
        let mut v = Vec::with_capacity(18);
        for p in [a, b, c, a, c, d] {
            v.extend_from_slice(&p);
        }
        v
    }

    #[test]
    fn sections_exactly_as_the_js_cases() {
        let o = [0.0, 0.0, 0.0];
        let n = [0.0, -1.0, 0.0];
        assert_eq!(section_theta(o, n, &[]).theta, 90.0);
        let facing_wall = quad([-20.0, -10.0, -2.0], [20.0, -10.0, -2.0], [20.0, -10.0, 8.0], [-20.0, -10.0, 8.0]);
        let t = section_theta(o, n, &facing_wall).theta;
        assert!((t - (90.0 - (8.0f64 / 10.0).atan() * R2D)).abs() < 1e-9);
        let side = quad([5.0, -10.0, -2.0], [20.0, -10.0, -2.0], [20.0, -10.0, 8.0], [5.0, -10.0, 8.0]);
        assert_eq!(section_theta(o, n, &side).theta, 90.0);
        let behind = quad([-20.0, 10.0, -2.0], [20.0, 10.0, -2.0], [20.0, 10.0, 8.0], [-20.0, 10.0, 8.0]);
        assert_eq!(section_theta(o, n, &behind).theta, 90.0);
        let over = quad([-3.0, 0.0, 2.0], [3.0, 0.0, 2.0], [3.0, -1.0, 2.0], [-3.0, -1.0, 2.0]);
        let mut both = facing_wall.clone();
        both.extend_from_slice(&over);
        assert!((section_theta(o, n, &over).theta - 2.0f64.atan() * R2D).abs() < 1e-6);
        assert!((section_theta(o, n, &both).theta - (2.0f64.atan() - 0.8f64.atan()) * R2D).abs() < 1e-6);
        let low = quad([-20.0, -5.0, -3.0], [20.0, -5.0, -3.0], [20.0, -5.0, -1.0], [-20.0, -5.0, -1.0]);
        assert_eq!(section_theta(o, n, &low).theta, 90.0);
        let st = section_theta(o, n, &facing_wall);
        assert_eq!(st.blocked.len(), 1);
        assert!((st.blocked[0][0] - 0.0).abs() < 1e-9 && (st.blocked[0][1] - 38.659_808_254_090_095).abs() < 1e-6);
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn formula_reflectance_band_and_facing() {
        let adf = average_df(102.0, 0.5, &[WindowDf { glazed: 2.25, theta: 90.0 }], 0.7, 1.0);
        assert!((adf - (0.7 * 2.25 * 90.0) / (102.0 * 0.75)).abs() < 1e-12);
        let mr = mean_reflectance(Areas { floor: 24.0, wall: 51.0, ceiling: 24.0, glass: 3.0 }, Reflectance::default());
        assert!((mr - 47.4 / 102.0).abs() < 1e-12);
        assert_eq!(band(1.99), "low");
        assert_eq!(band(2.0), "mid");
        assert_eq!(band(4.99), "mid");
        assert_eq!(band(5.0), "high");
        assert_eq!(average_df(0.0, 0.5, &[], 0.7, 1.0), 0.0);
        assert_eq!(average_df(10.0, 1.0, &[], 0.7, 1.0), 0.0);
        let tris = quad([-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 1.5], [-1.0, 0.0, 1.5]);
        let f = facing(&tris);
        assert!((f[0] - 6.123233995736766e-17).abs() < 1e-9 && (f[1] - 1.0).abs() < 1e-9, "{f:?}");
        let f2 = facing(&quad([0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1.0, 1.0, 1.0], [0.0, 0.0, 1.0]));
        assert!((f2[0] + 0.7071067811865475).abs() < 1e-9 && (f2[1] - 0.7071067811865476).abs() < 1e-9, "{f2:?}");
    }
}
