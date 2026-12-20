//! render/pt-sky.js — the physical sky and environment maps for the path tracer (0.7 RN.3; RENDER-SPEC § 5.3). No DOM; only
//! pt-spec (REC709_TO_AP1, mul3). Ported from `modelcraft-v0.14.0/app/render/pt-sky.js`: optical_mass (Kasten),
//! sun_transmittance (Rayleigh × Ångström), preetham (Perez distribution, Appendix A.2 coefficients, zenith luminance and
//! chromaticity, CIE xyY → XYZ → linear Rec.709), the equirectangular map convention (frame, env_dir, env_pixel),
//! bake_env_map, env_from_image (box-filtered to ≤ max_w), env_tables (CDFs ∝ luminance · sin θ), find_cdf, sample_env,
//! env_pdf and lookup_env (nearest pixel).

use std::f64::consts::PI;

use crate::js::hypot3;
use crate::jsmath::JsMath;
use crate::pt_spec::{REC709_TO_AP1, mul3};

const PERZ_Y: [[f64; 2]; 5] = [[0.1787, -1.4630], [-0.3554, 0.4275], [-0.0227, 5.3251], [0.1206, -2.5771], [-0.0670, 0.3703]];
const PERZ_X: [[f64; 2]; 5] = [[-0.0193, -0.2592], [-0.0665, 0.0008], [-0.0004, 0.2125], [-0.0641, -0.8989], [-0.0033, 0.0452]];
const PERZ_Y2: [[f64; 2]; 5] = [[-0.0167, -0.2608], [-0.0950, 0.0092], [-0.0079, 0.2102], [-0.0441, -1.6537], [-0.0109, 0.0529]];
const XZ: [[f64; 4]; 3] = [[0.0017, -0.0037, 0.0021, 0.0000], [-0.0290, 0.0638, -0.0320, 0.0039], [0.1169, -0.2120, 0.0605, 0.2589]];
const YZ: [[f64; 4]; 3] = [[0.0028, -0.0061, 0.0032, 0.0000], [-0.0421, 0.0897, -0.0415, 0.0052], [0.1535, -0.2676, 0.0667, 0.2669]];
const XYZ_TO_REC709: [[f64; 3]; 3] = [[3.2406, -1.5372, -0.4986], [-0.9689, 1.8758, 0.0415], [0.0557, -0.2040, 1.0570]];

fn jmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}
fn jmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}
fn or1(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() { 1.0 } else { x }
}
fn vnorm(v: [f64; 3]) -> [f64; 3] {
    let l = or1(hypot3(v[0], v[1], v[2]));
    [v[0] / l, v[1] / l, v[2] / l]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn exp(x: f64) -> f64 {
    libm::exp(x)
}
fn perez(c: &[f64; 5], theta: f64, gamma: f64) -> f64 {
    (1.0 + c[0] * exp(c[1] / jmax(0.01, theta.jcos()))) * (1.0 + c[2] * exp(c[3] * gamma) + c[4] * gamma.jcos().jpow(2.0))
}

/// Relative optical mass (Kasten), the sun at zenith angle θs (radians).
pub fn optical_mass(theta_s: f64) -> f64 {
    let deg = (theta_s * 180.0) / PI;
    let p = jmax(1e-3, 93.885 - deg).jpow(-1.253);
    1.0 / (theta_s.jcos() + 0.15 * p)
}
/// Direct sunlight's transmittance at 650, 550, 450 nm (λ in µm).
pub fn sun_transmittance(cos_sun: f64, turbidity: f64) -> [f64; 3] {
    let m = optical_mass(jmin(1.0, jmax(-1.0, cos_sun)).jacos());
    let beta = 0.04608 * turbidity - 0.04586;
    let alpha = 1.3;
    [0.65, 0.55, 0.45].map(|l| exp(-0.008735 * l.jpow(-4.08) * m) * exp(-beta * l.jpow(-alpha) * m))
}

/// A Preetham sky for a sun direction (toward the sun) and turbidity.
#[derive(Debug, Clone)]
pub struct Sky {
    pub zenith_y: f64,
    pub turbidity: f64,
    pub theta_s: f64,
    s: [f64; 3],
    u: [f64; 3],
    c_y: [f64; 5],
    c_x: [f64; 5],
    c_y2: [f64; 5],
    xz: f64,
    yz: f64,
    n_y: f64,
    n_x: f64,
    n_y2: f64,
}
impl Sky {
    /// The sky's radiance (linear Rec.709, kcd/m² luminance scale) toward a direction.
    pub fn radiance(&self, dir: [f64; 3]) -> [f64; 3] {
        let d = vnorm(dir);
        let cz = dot(d, self.u);
        let theta = jmin(1.0, jmax(0.0, cz)).jacos(); // below the horizon: the horizon's colour
        let gamma = jmin(1.0, jmax(-1.0, dot(d, self.s))).jacos();
        let y = (self.zenith_y * perez(&self.c_y, theta, gamma)) / self.n_y;
        let x = (self.xz * perez(&self.c_x, theta, gamma)) / self.n_x;
        let yy = (self.yz * perez(&self.c_y2, theta, gamma)) / self.n_y2;
        let xx = (x / jmax(1e-6, yy)) * y;
        let zz = ((1.0 - x - yy) / jmax(1e-6, yy)) * y;
        let o = mul3(XYZ_TO_REC709, [xx, y, zz]);
        [jmax(0.0, o[0]), jmax(0.0, o[1]), jmax(0.0, o[2])]
    }
}

/// Preetham's sky for a sun direction (toward the sun) and turbidity (2 = very clear … 10 = hazy).
pub fn preetham(sun_dir: [f64; 3], up: [f64; 3], turbidity: f64) -> Sky {
    let t = jmin(10.0, jmax(1.7, turbidity));
    let s = vnorm(sun_dir);
    let u = vnorm(up);
    let theta_s = jmin(1.0, jmax(0.0, dot(s, u))).jacos(); // the sky model wants the sun at or above the horizon
    let co = |tab: [[f64; 2]; 5]| -> [f64; 5] {
        let mut out = [0.0; 5];
        for i in 0..5 {
            out[i] = tab[i][0] * t + tab[i][1];
        }
        out
    };
    let c_y = co(PERZ_Y);
    let c_x = co(PERZ_X);
    let c_y2 = co(PERZ_Y2);
    let chi = (4.0 / 9.0 - t / 120.0) * (PI - 2.0 * theta_s);
    let yz_zen = jmax(0.0, (4.0453 * t - 4.9710) * chi.jtan() - 0.2155 * t + 2.4192);
    let ts = [theta_s.jpow(3.0), theta_s.jpow(2.0), theta_s, 1.0];
    let tv = [t * t, t, 1.0];
    let mat = |m: [[f64; 4]; 3]| -> f64 {
        let mut acc = 0.0;
        for r in 0..3 {
            let mut inner = 0.0;
            for k in 0..4 {
                inner += m[r][k] * ts[k];
            }
            acc += tv[r] * inner;
        }
        acc
    };
    let xz_val = mat(XZ);
    let yz_val = mat(YZ);
    let n_y = perez(&c_y, 0.0, theta_s);
    let n_x = perez(&c_x, 0.0, theta_s);
    let n_y2 = perez(&c_y2, 0.0, theta_s);
    Sky { zenith_y: yz_zen, turbidity: t, theta_s, s, u, c_y, c_x, c_y2, xz: xz_val, yz: yz_val, n_y, n_x, n_y2 }
}

/// The map's basis: u = up, e1/e2 spanning the equator (rotated by `rotation`).
fn frame(up: [f64; 3], rotation: f64) -> ([f64; 3], [f64; 3], [f64; 3]) {
    let u = vnorm(up);
    let ax = if u[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let mut e1 = vnorm([u[1] * ax[2] - u[2] * ax[1], u[2] * ax[0] - u[0] * ax[2], u[0] * ax[1] - u[1] * ax[0]]);
    let mut e2 = [u[1] * e1[2] - u[2] * e1[1], u[2] * e1[0] - u[0] * e1[2], u[0] * e1[1] - u[1] * e1[0]];
    if rotation != 0.0 && !rotation.is_nan() {
        let c = rotation.jcos();
        let s = rotation.jsin();
        let a = [e1[0] * c + e2[0] * s, e1[1] * c + e2[1] * s, e1[2] * c + e2[2] * s];
        let b = [-e1[0] * s + e2[0] * c, -e1[1] * s + e2[1] * c, -e1[2] * s + e2[2] * c];
        e1 = a;
        e2 = b;
    }
    (u, e1, e2)
}

/// The map's direction for the continuous pixel (i + fx, j + fy).
pub fn env_dir(i: f64, j: f64, fx: f64, fy: f64, w: usize, h: usize, up: [f64; 3], rotation: f64) -> [f64; 3] {
    let (u, e1, e2) = frame(up, rotation);
    let phi = (2.0 * PI * (i + fx)) / w as f64;
    let theta = (PI * (j + fy)) / h as f64;
    let st = theta.jsin();
    let ct = theta.jcos();
    let cp = phi.jcos();
    let sp = phi.jsin();
    let mut out = [0.0; 3];
    for k in 0..3 {
        out[k] = e1[k] * cp * st + e2[k] * sp * st + u[k] * ct;
    }
    out
}
/// Direction → continuous pixel coordinates (x in [0, w), y in [0, h)).
pub fn env_pixel(dir: [f64; 3], w: usize, h: usize, up: [f64; 3], rotation: f64) -> (f64, f64) {
    let (u, e1, e2) = frame(up, rotation);
    let d = vnorm(dir);
    let ct = jmin(1.0, jmax(-1.0, dot(d, u)));
    let theta = ct.jacos();
    let mut phi = dot(d, e2).jatan2(dot(d, e1));
    if phi < 0.0 {
        phi += 2.0 * PI;
    }
    ((phi / (2.0 * PI)) * w as f64, (theta / PI) * h as f64)
}

/// An equirectangular map in linear AP1, RGBA f32 (alpha 1).
#[derive(Debug, Clone, PartialEq)]
pub struct EnvMap {
    pub w: usize,
    pub h: usize,
    pub rgb: Vec<f32>,
}
/// An HDRI picture (linear Rec.709, top row = zenith), RGBA.
#[derive(Debug, Clone, PartialEq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub data: Vec<f64>,
}

/// Bake an equirectangular map from a direction → AP1 radiance function.
pub fn bake_env_map<F: Fn([f64; 3]) -> [f64; 3]>(f: F, w: usize, h: usize, up: [f64; 3], rotation: f64) -> EnvMap {
    let mut rgb = vec![0.0f32; w * h * 4];
    for j in 0..h {
        for i in 0..w {
            let c = f(env_dir(i as f64, j as f64, 0.5, 0.5, w, h, up, rotation));
            let o = (j * w + i) * 4;
            rgb[o] = c[0] as f32;
            rgb[o + 1] = c[1] as f32;
            rgb[o + 2] = c[2] as f32;
            rgb[o + 3] = 1.0;
        }
    }
    EnvMap { w, h, rgb }
}

/// An HDRI picture → a map in AP1, box-filtered down to ≤ max_w wide.
pub fn env_from_image(img: &Image, max_w: usize) -> EnvMap {
    let k = ((img.width + max_w - 1) / max_w).max(1);
    let w = (img.width / k).max(1);
    let h = (img.height / k).max(1);
    let mut rgb = vec![0.0f32; w * h * 4];
    for j in 0..h {
        for i in 0..w {
            let (mut r, mut g, mut b, mut n) = (0.0f64, 0.0f64, 0.0f64, 0usize);
            for y in j * k..img.height.min((j + 1) * k) {
                for x in i * k..img.width.min((i + 1) * k) {
                    let o = (y * img.width + x) * 4;
                    let (rr, gg, bb) = (img.data[o], img.data[o + 1], img.data[o + 2]);
                    if rr.is_finite() && gg.is_finite() && bb.is_finite() {
                        r += jmax(0.0, rr);
                        g += jmax(0.0, gg);
                        b += jmax(0.0, bb);
                        n += 1;
                    }
                }
            }
            let c = mul3(REC709_TO_AP1, if n > 0 { [r / n as f64, g / n as f64, b / n as f64] } else { [0.0, 0.0, 0.0] });
            let o = (j * w + i) * 4;
            rgb[o] = c[0] as f32;
            rgb[o + 1] = c[1] as f32;
            rgb[o + 2] = c[2] as f32;
            rgb[o + 3] = 1.0;
        }
    }
    EnvMap { w, h, rgb }
}

fn lum_a(r: f64, g: f64, b: f64) -> f64 {
    0.2722 * r + 0.6741 * g + 0.0537 * b
}

/// CDFs for importance sampling: a pixel's weight = luminance × sin θ (its solid angle).
#[derive(Debug, Clone, PartialEq)]
pub struct EnvTables {
    pub marginal: Vec<f32>,
    pub conditional: Vec<f32>,
    pub total: f64,
}
pub fn env_tables(map: &EnvMap) -> EnvTables {
    let (w, h, rgb) = (map.w, map.h, &map.rgb);
    let mut marginal = vec![0.0f32; h + 1];
    let mut conditional = vec![0.0f32; h * (w + 1)];
    let mut total = 0.0f64;
    for j in 0..h {
        let st = (PI * (j as f64 + 0.5) / h as f64).jsin();
        let mut row = 0.0f64;
        conditional[j * (w + 1)] = 0.0;
        for i in 0..w {
            let o = (j * w + i) * 4;
            row += jmax(1e-12, lum_a(rgb[o] as f64, rgb[o + 1] as f64, rgb[o + 2] as f64)) * st;
            conditional[j * (w + 1) + i + 1] = row as f32;
        }
        for i in 1..=w {
            conditional[j * (w + 1) + i] = (conditional[j * (w + 1) + i] as f64 / row) as f32;
        }
        total += row;
        marginal[j + 1] = total as f32;
    }
    for j in 1..=h {
        marginal[j] = (marginal[j] as f64 / total) as f32;
    }
    EnvTables { marginal, conditional, total }
}

/// The first index i in [0, n) with cdf[i + 1] > u (cdf has n + 1 entries, 0 … 1).
fn find_cdf(cdf: &[f32], off: usize, n: usize, u: f64) -> usize {
    let (mut lo, mut hi) = (0usize, n - 1);
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if cdf[off + mid + 1] as f64 > u {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

/// Importance sample the map: the pdf (solid angle) and the direction.
pub fn sample_env(map: &EnvMap, t: &EnvTables, u: f64, v: f64, up: [f64; 3], rotation: f64) -> ([f64; 3], f64) {
    let (w, h) = (map.w, map.h);
    let j = find_cdf(&t.marginal, 0, h, u);
    let pj = t.marginal[j + 1] as f64 - t.marginal[j] as f64;
    let fy = if pj > 0.0 { (u - t.marginal[j] as f64) / pj } else { 0.5 };
    let o = j * (w + 1);
    let i = find_cdf(&t.conditional, o, w, v);
    let pi = t.conditional[o + i + 1] as f64 - t.conditional[o + i] as f64;
    let fx = if pi > 0.0 { (v - t.conditional[o + i] as f64) / pi } else { 0.5 };
    let dir = env_dir(i as f64, j as f64, fx, fy, w, h, up, rotation);
    let st = (PI * (j as f64 + fy) / h as f64).jsin();
    let pdf = if st > 0.0 { (pj * pi * w as f64 * h as f64) / (2.0 * PI * PI * st) } else { 0.0 };
    (dir, pdf)
}
/// The solid-angle pdf of a direction under the tables.
pub fn env_pdf(map: &EnvMap, t: &EnvTables, dir: [f64; 3], up: [f64; 3], rotation: f64) -> f64 {
    let (w, h) = (map.w, map.h);
    let (x, y) = env_pixel(dir, w, h, up, rotation);
    let i = jmin((w - 1) as f64, jmax(0.0, x.floor())) as usize;
    let j = jmin((h - 1) as f64, jmax(0.0, y.floor())) as usize;
    let pj = t.marginal[j + 1] as f64 - t.marginal[j] as f64;
    let o = j * (w + 1);
    let pi = t.conditional[o + i + 1] as f64 - t.conditional[o + i] as f64;
    let st = (PI * y / h as f64).jsin();
    if st > 0.0 { (pj * pi * w as f64 * h as f64) / (2.0 * PI * PI * st) } else { 0.0 }
}
/// Nearest-pixel lookup: the same pixel the sampling tables describe (so the pdf and the radiance agree).
pub fn lookup_env(map: &EnvMap, dir: [f64; 3], up: [f64; 3], rotation: f64) -> [f64; 3] {
    let (w, h, rgb) = (map.w, map.h, &map.rgb);
    let (x, y) = env_pixel(dir, w, h, up, rotation);
    let i = jmin((w - 1) as f64, jmax(0.0, x.floor())) as usize;
    let j = jmin((h - 1) as f64, jmax(0.0, y.floor())) as usize;
    let o = (j * w + i) * 4;
    [rgb[o] as f64, rgb[o + 1] as f64, rgb[o + 2] as f64]
}
