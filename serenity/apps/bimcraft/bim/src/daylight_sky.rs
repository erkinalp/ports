//! daylight-bim-sky.js — what each window sees of the sky and the sun (0.7 LC.20 item 6; the JavaScript 0.14.0
//! `app/daylight-bim-sky.js`). Design aids by published methods, not simulations and not compliance calculations.
//!
//! This module is the pure half: the sky profiles across the window's front (`profile`, `cut`), the vertical sky
//! component `vsc`, `skyFraction`, the obstruction angle, the clear-sky model of Hottel/Liu & Jordan (`clearSky`), the
//! climate choice, the BRE `cOf` table and the internally reflected component `irc`. The geometry walk
//! (`frontTris`, `roomGrid`, `pointComponents`, `gridDaylight`) waits on the IFC geometry in cc-io-ifc.

#![allow(clippy::arithmetic_side_effects)]

use crate::daylight::{Areas, Reflectance, mean_reflectance, section_theta};
use crate::js::{max, min, round};

const D2R: f64 = std::f64::consts::PI / 180.0;
const EPS: f64 = 1e-6;

/// Horizontal illuminance of the whole CIE overcast sky, in Lz.
pub const EH: f64 = 7.0 * std::f64::consts::PI / 9.0;
/// Global solar constant, W/m².
pub const GSC: f64 = 1367.0;

/// ∫₀^θ L(t)/Lz cos²t dt for the CIE overcast sky (θ radians).
pub fn cie_f(th: f64) -> f64 {
    (th / 2.0 + (2.0 * th).sin() / 4.0) / 3.0 + (2.0 / 9.0) * (1.0 - th.cos().powi(3))
}

/// ∫₀^θ cos²t dt (a uniform sky).
fn iso_f(th: f64) -> f64 {
    th / 2.0 + (2.0 * th).sin() / 4.0
}

/// L(θ) of the CIE overcast sky.
pub fn l_of(th: f64) -> f64 {
    (1.0 + 2.0 * th.sin()) / 3.0
}

/// Merge intervals (degrees), clipped to [lo, hi].
pub fn merge(list: &[[f64; 2]], lo: f64, hi: f64) -> Vec<[f64; 2]> {
    let mut a: Vec<[f64; 2]> =
        list.iter().map(|iv| [max(lo, min(iv[0], iv[1])), min(hi, max(iv[0], iv[1]))]).filter(|iv| iv[1] > iv[0]).collect();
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
    out
}

fn visible(blocked: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    let mut at = 0.0;
    for iv in blocked {
        let (a, b) = (iv[0], iv[1]);
        if a > at {
            out.push([at, a]);
        }
        at = max(at, b);
    }
    if at < 90.0 {
        out.push([at, 90.0]);
    }
    out
}

fn turn(n: [f64; 3], s: [f64; 3], phi_deg: f64) -> [f64; 3] {
    let (c, si) = ((phi_deg * D2R).cos(), (phi_deg * D2R).sin());
    [c * n[0] + si * s[0], c * n[1] + si * s[1], 0.0]
}

/// An axis-aligned box of a product, in metres.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BBox {
    pub lo: [f64; 3],
    pub hi: [f64; 3],
}

/// One obstruction: its triangles (flat 9 numbers each) and, when it is a whole product, its plan box.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Obstruction {
    pub tris: Vec<f64>,
    pub bbox: Option<BBox>,
}

/// A window seen from its outer face: origin, outward normal `n` and its side `s` (unit vectors, Z up).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WindowSky {
    pub origin: [f64; 3],
    pub n: [f64; 3],
    pub s: [f64; 3],
}

/// The altitudes hidden along the level direction `d` from `origin` (merged).
pub fn cut(origin: [f64; 3], d: [f64; 3], list: &[Obstruction]) -> Vec<[f64; 2]> {
    let s = [d[1], -d[0]];
    let mut all: Vec<[f64; 2]> = Vec::new();
    for o in list {
        if let Some(b) = &o.bbox {
            let mut neg = false;
            let mut pos = false;
            let mut ahead = false;
            for x in [b.lo[0], b.hi[0]] {
                for y in [b.lo[1], b.hi[1]] {
                    let side = (x - origin[0]) * s[0] + (y - origin[1]) * s[1];
                    if side < EPS {
                        neg = true;
                    }
                    if side > -EPS {
                        pos = true;
                    }
                    if (x - origin[0]) * d[0] + (y - origin[1]) * d[1] > EPS {
                        ahead = true;
                    }
                }
            }
            if !(neg && pos) || !ahead {
                continue;
            }
        }
        let st = section_theta(origin, d, &o.tris);
        all.extend(st.blocked);
    }
    merge(&all, 0.0, 90.0)
}

/// The sky profile across a window's front (azimuths −90°…90°, `step` degrees apart) and the square section.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Profile {
    pub step: f64,
    pub phi: Vec<f64>,
    pub blocked: Vec<Vec<[f64; 2]>>,
    pub square: Vec<[f64; 2]>,
}

/// `profile(win, tris, { step })`
pub fn profile(win: &WindowSky, list: &[Obstruction], step: f64) -> Profile {
    let kf = round(180.0 / step);
    let k = if kf.is_finite() && kf > 0.0 { f_to_usize(kf) } else { 0 };
    let mut phi = Vec::with_capacity(k);
    let mut blocked = Vec::with_capacity(k);
    for i in 0..k {
        let f = -90.0 + step / 2.0 + (i as f64) * step;
        phi.push(f);
        blocked.push(cut(win.origin, turn(win.n, win.s, f), list));
    }
    let square = cut(win.origin, win.n, list);
    Profile { step, phi, blocked, square }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn f_to_usize(x: f64) -> usize {
    if x.is_finite() && x >= 0.0 { x as usize } else { 0 }
}

fn band_weight(f: f64, step: f64) -> f64 {
    ((f + step / 2.0) * D2R).sin() - ((f - step / 2.0) * D2R).sin()
}

/// `vsc(profile)` in percent: the vertical sky component at the window's centre.
pub fn vsc(prof: &Profile) -> f64 {
    let mut e = 0.0;
    for (i, f) in prof.phi.iter().enumerate() {
        let Some(bl) = prof.blocked.get(i) else { continue };
        let mut s = 0.0;
        for iv in visible(bl) {
            s += cie_f(iv[1] * D2R) - cie_f(iv[0] * D2R);
        }
        e += band_weight(*f, prof.step) * s;
    }
    (e / EH) * 100.0
}

/// `skyFraction(profile)`: the share of a uniform sky's light a vertical window still gets.
pub fn sky_fraction(prof: &Profile) -> f64 {
    let mut e = 0.0;
    let mut full = 0.0;
    for (i, f) in prof.phi.iter().enumerate() {
        let w = band_weight(*f, prof.step);
        let mut s = 0.0;
        if let Some(bl) = prof.blocked.get(i) {
            for iv in visible(bl) {
                s += iso_f(iv[1] * D2R) - iso_f(iv[0] * D2R);
            }
        }
        e += w * s;
        full += w * iso_f(std::f64::consts::FRAC_PI_2);
    }
    if full > 0.0 { e / full } else { 0.0 }
}

/// `obstructionAngle(profile)`: the top of whatever hides the horizon square to the window (0 when clear).
pub fn obstruction_angle(prof: &Profile) -> f64 {
    for iv in &prof.square {
        if iv[0] <= 1e-9 {
            return iv[1];
        }
    }
    0.0
}

/// `blockedAt(prof, phiDeg, altDeg)`: is that sky direction hidden?
pub fn blocked_at(prof: &Profile, phi_deg: f64, alt_deg: f64) -> bool {
    if prof.phi.is_empty() {
        return false;
    }
    let idx_f = (phi_deg + 90.0) / prof.step;
    let i = if idx_f.is_finite() {
        let fi = idx_f.floor();
        let last = (prof.phi.len() as f64) - 1.0;
        max(0.0, min(last, fi))
    } else {
        0.0
    };
    let i = f_to_usize(i);
    prof.blocked.get(i).is_some_and(|bl| bl.iter().any(|iv| alt_deg >= iv[0] && alt_deg <= iv[1]))
}

/// Clear-sky ratios by climate (Hottel 1976 climate factors).
pub fn climate_rates(climate: &str) -> [f64; 3] {
    match climate {
        "tropical" => [0.95, 0.98, 1.02],
        "subarctic-summer" => [0.99, 0.99, 1.01],
        "midlat-winter" => [1.03, 1.01, 1.0],
        _ => [0.97, 0.99, 1.02],
    }
}

/// The clear-sky result: extraterrestrial, beam transmittance, beam normal, beam horizontal, diffuse horizontal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClearSky {
    pub gon: f64,
    pub tau_b: f64,
    pub gbn: f64,
    pub gbh: f64,
    pub gdh: f64,
}

/// `clearSky(dayOfYear, cosZenith, { altitudeKm, climate })`
pub fn clear_sky(n: f64, cos_z: f64, altitude_km: f64, climate: &str) -> ClearSky {
    let a = max(0.0, min(2.5, altitude_km));
    let [r0, r1, rk] = climate_rates(climate);
    let a0 = r0 * (0.4237 - 0.00821 * (6.0 - a).powi(2));
    let a1 = r1 * (0.5055 + 0.00595 * (6.5 - a).powi(2));
    let k = rk * (0.2711 + 0.01858 * (2.5 - a).powi(2));
    let gon = GSC * (1.0 + 0.033 * (2.0 * std::f64::consts::PI * n / 365.0).cos());
    if !(cos_z > 0.0) {
        return ClearSky { gon, tau_b: 0.0, gbn: 0.0, gbh: 0.0, gdh: 0.0 };
    }
    let tau_b = a0 + a1 * (-k / cos_z).exp();
    let tau_d = 0.271 - 0.294 * tau_b;
    ClearSky { gon, tau_b, gbn: gon * tau_b, gbh: gon * tau_b * cos_z, gdh: gon * cos_z * tau_d }
}

/// `climateFor(lat, month)`: tropical inside the tropics, else summer in the warm half of the year.
pub fn climate_for(lat: f64, month: f64) -> &'static str {
    if lat.abs() < 23.5 {
        "tropical"
    } else if (lat >= 0.0) == (4.0..=9.0).contains(&month) {
        "midlat-summer"
    } else {
        "midlat-winter"
    }
}

/// C in the BRE internally reflected component by the angle of obstruction (Hopkinson et al.).
pub const C_TABLE: [(f64, f64); 9] =
    [(0.0, 39.0), (10.0, 35.0), (20.0, 31.0), (30.0, 25.0), (40.0, 20.0), (50.0, 14.0), (60.0, 10.0), (70.0, 7.0), (80.0, 5.0)];

/// `cOf(alpha)`: straight lines between the table's points; 5 above 80°.
pub fn c_of(alpha: f64) -> f64 {
    let a = max(0.0, min(80.0, alpha));
    for i in 1..C_TABLE.len() {
        let Some(&(x1, y1)) = C_TABLE.get(i) else { continue };
        if a <= x1 {
            let Some(&(x0, y0)) = C_TABLE.get(i - 1) else { continue };
            return y0 + ((a - x0) / (x1 - x0)) * (y1 - y0);
        }
    }
    5.0
}

/// A window as `irc` needs it: its area (m²) and the angle of obstruction above the horizon (degrees).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct IrcWindow {
    pub area: f64,
    pub alpha: f64,
}

/// `irc(room, { T, glazedShare, M, refl })`: the internally reflected component (%).
pub fn irc(room_a: f64, areas: Areas, windows: &[IrcWindow], t: f64, glazed_share: f64, m: f64, refl: Reflectance) -> f64 {
    let r = mean_reflectance(areas, refl);
    let wg: f64 = windows.iter().map(|w| w.area * glazed_share).sum();
    if !(wg > 0.0) || !(room_a > 0.0) || r >= 1.0 {
        return 0.0;
    }
    let num: f64 = windows.iter().map(|w| w.area * c_of(w.alpha)).sum();
    let den: f64 = windows.iter().map(|w| w.area).sum();
    let c = if den != 0.0 { num / den } else { num / 0.0 };
    let rfw_den = areas.floor + 0.5 * areas.wall;
    let rfw = (areas.floor * refl.floor + 0.5 * areas.wall * refl.wall) / if rfw_den != 0.0 { rfw_den } else { 1.0 };
    let rcw_den = areas.ceiling + 0.5 * areas.wall;
    let rcw = (areas.ceiling * refl.ceiling + 0.5 * areas.wall * refl.wall) / if rcw_den != 0.0 { rcw_den } else { 1.0 };
    ((t * wg) / (room_a * (1.0 - r))) * (c * rfw + 5.0 * rcw) * m
}

/// A product for `frontTris`: its id, IFC class, box and triangles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkyProduct {
    pub id: String,
    pub cls: String,
    pub bbox: BBox,
    pub tris: Vec<f64>,
}

/// `frontTris(prods, win)`: every obstruction in front of the window (not the window, its host or rooms).
pub fn front_tris(prods: &[SkyProduct], win: &WindowSky, win_id: &str, host: &str) -> Vec<Obstruction> {
    let mut out = Vec::new();
    let [ox, oy, _] = win.origin;
    let n = win.n;
    for p in prods {
        if p.id == win_id || p.id == host || p.cls == "IFCSPACE" {
            continue;
        }
        let b = &p.bbox;
        let mut front = false;
        for x in [b.lo[0], b.hi[0]] {
            for y in [b.lo[1], b.hi[1]] {
                if (x - ox) * n[0] + (y - oy) * n[1] > EPS {
                    front = true;
                }
            }
        }
        if front {
            out.push(Obstruction { tris: p.tris.clone(), bbox: Some(b.clone()) });
        }
    }
    out
}

/// The default `{ T, M }` of the daylight formula (the same DEFAULTS as `daylight-bim.js`).
pub const DEFAULT_T: f64 = 0.7;
pub const DEFAULT_GLAZED_SHARE: f64 = 0.75;
pub const DEFAULT_M: f64 = 1.0;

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
    fn profile_vsc_sky_and_obstruction() {
        let wall = Obstruction {
            tris: quad([-20.0, -10.0, -2.0], [20.0, -10.0, -2.0], [20.0, -10.0, 8.0], [-20.0, -10.0, 8.0]),
            bbox: Some(BBox { lo: [-20.0, -10.0, -2.0], hi: [20.0, -10.0, 8.0] }),
        };
        let win = WindowSky { origin: [0.0, 0.0, 0.0], n: [0.0, -1.0, 0.0], s: [1.0, 0.0, 0.0] };
        let prof = profile(&win, &[wall], 2.0);
        assert_eq!(prof.phi.len(), 90);
        assert_eq!(prof.step, 2.0);
        assert_eq!(prof.square.len(), 1);
        assert!((prof.square[0][1] - 38.659_808_254_090_095).abs() < 1e-6);
        assert!((vsc(&prof) - 19.912_053_741_980_65).abs() < 1e-6);
        assert!((sky_fraction(&prof) - 0.404_340_454_817_620_8).abs() < 1e-9);
        assert!((obstruction_angle(&prof) - 38.659_808_254_090_095).abs() < 1e-6);
        let free = profile(&win, &[], 2.0);
        assert!((vsc(&free) - 39.617_707_781_930_88).abs() < 1e-6);
        assert!((sky_fraction(&free) - 1.0).abs() < 1e-9);
        assert_eq!(obstruction_angle(&free), 0.0);
        assert!(blocked_at(&prof, 0.0, 30.0));
        assert!(!blocked_at(&prof, 0.0, 60.0));
        assert!(!blocked_at(&free, 0.0, 30.0));
    }

    #[test]
    fn sky_math_climate_and_irc() {
        assert!((cie_f(1.0) - 0.429_612_873_290_808_33).abs() < 1e-12);
        assert!((l_of(0.5) - 0.652_950_359_069_468_6).abs() < 1e-12);
        assert!((EH - 2.443_460_952_792_061).abs() < 1e-12);
        assert_eq!(
            merge(&[[10.0, 20.0], [5.0, 15.0], [30.0, 40.0], [35.0, 50.0], [75.0, 95.0]], 0.0, 90.0),
            vec![[5.0, 20.0], [30.0, 50.0], [75.0, 90.0]]
        );
        let c = clear_sky(172.0, 0.8, 0.0, "midlat-summer");
        assert!((c.gon - 1322.6238900485787).abs() < 1e-8);
        assert!((c.tau_b - 0.581647380829228).abs() < 1e-12);
        assert!((c.gbn - 769.3007214689205).abs() < 1e-8);
        assert!((c.gbh - 615.4405771751365).abs() < 1e-8);
        assert!((c.gdh - 105.80532967304178).abs() < 1e-8);
        let c = clear_sky(172.0, -0.1, 0.0, "midlat-summer");
        assert_eq!((c.tau_b, c.gbn, c.gbh, c.gdh), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(climate_for(0.0, 1.0), "tropical");
        assert_eq!(climate_for(23.4, 4.0), "tropical");
        assert_eq!(climate_for(23.5, 1.0), "midlat-winter");
        assert_eq!(climate_for(23.5, 4.0), "midlat-summer");
        assert_eq!(climate_for(-30.0, 1.0), "midlat-summer");
        assert_eq!(climate_for(30.0, 1.0), "midlat-winter");
        assert_eq!(c_of(0.0), 39.0);
        assert_eq!(c_of(5.0), 37.0);
        assert_eq!(c_of(15.0), 33.0);
        assert_eq!(c_of(80.0), 5.0);
        assert_eq!(c_of(100.0), 5.0);
        assert_eq!(c_of(-5.0), 39.0);
        assert_eq!(c_of(f64::NAN), 5.0);
        let room = irc(
            102.0,
            Areas { floor: 24.0, wall: 54.0, ceiling: 24.0, glass: 0.0 },
            &[IrcWindow { area: 3.0, alpha: 0.0 }, IrcWindow { area: 1.2, alpha: 10.0 }],
            DEFAULT_T,
            DEFAULT_GLAZED_SHARE,
            DEFAULT_M,
            Reflectance::default(),
        );
        assert!((room - 0.683_575_677_461_995_7).abs() < 1e-9);
    }
}
