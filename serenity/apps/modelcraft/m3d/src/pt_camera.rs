//! render/pt-camera.js — the physical camera (0.7 RN.4; RENDER-SPEC § 6.1 words 86–92, § 6.12): exposure, white balance,
//! level camera, aperture, header words, motion and the camera ray. No DOM; only pt-spec (HW). Ported from
//! `modelcraft-v0.14.0/app/render/pt-camera.js`: PROJ, STEREO_IPD, ev100, camera_stops, cct_to_xy, white_balance,
//! level_camera, lens_point, camera_words, write_motion, camera_ray (pinhole, moving, thin lens, equirect, stereo, cube).

use std::f64::consts::PI;

use serde_json::Value;

use crate::js::hypot3;
use crate::jsmath::JsMath;
use crate::pt_spec::HW;

const SENSOR_H: f64 = 0.024;
/// The projections (`looks.js` PROJECTIONS), as the header's PROJ word.
pub const PROJ: [(&str, u32); 4] = [("normal", 0), ("equirect", 1), ("stereo", 2), ("cube", 3)];
pub const STEREO_IPD: f64 = 0.064;

fn hw(name: &str) -> usize {
    HW.iter().find(|(k, _)| *k == name).map(|(_, v)| *v as usize).unwrap_or(0)
}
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
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}
/// `x || d` for numbers from a settings object.
fn num_or(v: Option<&Value>, d: f64) -> f64 {
    match v.and_then(|x| x.as_f64()) {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => d,
    }
}
fn num_of(v: Option<&Value>) -> Option<f64> {
    v.and_then(|x| x.as_f64())
}
fn js_to_i32_num(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    let m = x.trunc().rem_euclid(4294967296.0);
    if m >= 2147483648.0 { (m - 4294967296.0) as i32 } else { m as i32 }
}
fn to_i32_value(v: Option<&Value>) -> i32 {
    match v {
        Some(Value::Number(n)) => js_to_i32_num(n.as_f64().unwrap_or(0.0)),
        Some(Value::String(s)) => js_to_i32_num(s.trim().parse::<f64>().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => {
            if *b {
                1
            } else {
                0
            }
        }
        _ => 0,
    }
}
fn f32v(bits: u32) -> f64 {
    f32::from_bits(bits) as f64
}
fn bits_of(x: f64) -> u32 {
    (x as f32).to_bits()
}

/// EV₁₀₀ of the settings (f-stop, shutter seconds, ISO; defaults 8, 1/125, 100).
pub fn ev100(s: &Value) -> f64 {
    let n = num_or(s.get("fstop"), 8.0);
    let t = num_or(s.get("shutter"), 1.0 / 125.0);
    let iso = num_or(s.get("iso"), 100.0);
    libm::log2((n * n) / t) - libm::log2(iso / 100.0)
}
/// Exposure stops: the manual exposure, or in camera mode the settings' stops relative to ISO 100.
pub fn camera_stops(s: Option<&Value>) -> f64 {
    let base = match s {
        Some(v) => num_or(v.get("exposure"), 0.0),
        None => 0.0,
    };
    let Some(s) = s else { return base };
    if s.get("exposureMode").and_then(|v| v.as_str()) != Some("camera") {
        return base;
    }
    let n = num_or(s.get("fstop"), 8.0);
    let t = num_or(s.get("shutter"), 1.0 / 125.0);
    let iso = num_or(s.get("iso"), 100.0);
    base + libm::log2((t * iso * 256.0) / (n * n))
}

/// CIE xy of a black body at T kelvin (1667 … 25000; the two published fits).
pub fn cct_to_xy(t_in: f64) -> [f64; 2] {
    let t = jmin(25000.0, jmax(1667.0, t_in));
    let (x, y);
    if t < 4000.0 {
        let x1 = -0.2661239e9 / t.jpow(3.0) - 0.2343589e6 / t.jpow(2.0) + 0.8776956e3 / t + 0.17991;
        let y1 = if t < 2222.0 {
            -1.1063814 * x1.jpow(3.0) - 1.3481102 * x1.jpow(2.0) + 2.18555832 * x1 - 0.20219683
        } else {
            -0.9549476 * x1.jpow(3.0) - 1.37418593 * x1.jpow(2.0) + 2.09137015 * x1 - 0.16748867
        };
        x = x1;
        y = y1;
    } else {
        let x1 = if t <= 7000.0 {
            -4.607e9 / t.jpow(3.0) + 2.9678e6 / t.jpow(2.0) + 0.09911e3 / t + 0.244063
        } else {
            -2.0064e9 / t.jpow(3.0) + 1.9018e6 / t.jpow(2.0) + 0.24748e3 / t + 0.23704
        };
        x = x1;
        y = -3.0 * x1 * x1 + 2.87 * x1 - 0.275;
    }
    [x, y]
}
/// XYZ → AP1 (ACES 2065-1 → AP1 via the published AP1 primaries, D60 white).
const XYZ_TO_AP1: [[f64; 3]; 3] =
    [[1.6410234, -0.3248033, -0.2364247], [-0.6636629, 1.6153316, 0.0167563], [0.0117219, -0.0082844, 0.9883949]];
fn ap1_of_xy(xy: [f64; 2]) -> [f64; 3] {
    let (x, y) = (xy[0], xy[1]);
    let big_x = x / y;
    let big_z = (1.0 - x - y) / y;
    [
        XYZ_TO_AP1[0][0] * big_x + XYZ_TO_AP1[0][1] + XYZ_TO_AP1[0][2] * big_z,
        XYZ_TO_AP1[1][0] * big_x + XYZ_TO_AP1[1][1] + XYZ_TO_AP1[1][2] * big_z,
        XYZ_TO_AP1[2][0] * big_x + XYZ_TO_AP1[2][1] + XYZ_TO_AP1[2][2] * big_z,
    ]
}
fn lum_ap1(c: [f64; 3]) -> f64 {
    0.2722 * c[0] + 0.6741 * c[1] + 0.0537 * c[2]
}
/// White-balance gains (AP1) that take the light at K kelvin to 6500 K, scaled so luminance stays.
pub fn white_balance(k: f64) -> [f64; 3] {
    if k == 0.0 || k.is_nan() || (k - 6500.0).abs() < 1.0 {
        return [1.0, 1.0, 1.0];
    }
    let r = ap1_of_xy(cct_to_xy(6500.0));
    let w = ap1_of_xy(cct_to_xy(k));
    let kk = lum_ap1(w) / lum_ap1(r);
    [0, 1, 2].map(|i| (r[i] / w[i]) * kk)
}

fn norm(v: [f64; 3]) -> [f64; 3] {
    let l = or1(hypot3(v[0], v[1], v[2]));
    [v[0] / l, v[1] / l, v[2] / l]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Two-point perspective (perspective views only; a parallel view or one looking straight up/down is returned as it was).
pub fn level_camera(world: &[f64; 16], proj: &[f64; 16], up: [f64; 3]) -> ([f64; 16], [f64; 16]) {
    if proj[11] != -1.0 {
        return (*world, *proj);
    }
    let u = norm(up);
    let fwd = norm([-world[8], -world[9], -world[10]]);
    let s = dot(fwd, u);
    if s.abs() > 0.97 {
        return (*world, *proj);
    }
    let f = norm([fwd[0] - s * u[0], fwd[1] - s * u[1], fwd[2] - s * u[2]]);
    let r = norm(cross(f, u));
    let w: [f64; 16] = [r[0], r[1], r[2], 0.0, u[0], u[1], u[2], 0.0, -f[0], -f[1], -f[2], 0.0, world[12], world[13], world[14], 1.0];
    // the old centre direction sits at height tan α above the level horizon; shift the frame up by P5 · tan α (NDC)
    let sy = proj[5] * (s / (1.0 - s * s).sqrt());
    let mut p = *proj;
    for col in 0..4 {
        p[col * 4 + 1] += sy * -p[col * 4 + 3];
    }
    (w, p)
}

/// A point of the lens aperture: the unit disk (Shirley–Chiu concentric map) or a regular polygon of `blades` sides.
pub fn lens_point(u: f64, v: f64, blades: f64, rot: f64) -> [f64; 2] {
    if !(blades >= 3.0) {
        // Shirley–Chiu concentric map
        let a = 2.0 * u - 1.0;
        let b = 2.0 * v - 1.0;
        if a == 0.0 && b == 0.0 {
            return [0.0, 0.0];
        }
        let (r, ph);
        if a.abs() > b.abs() {
            r = a;
            ph = (PI / 4.0) * (b / a);
        } else {
            r = b;
            ph = PI / 2.0 - (PI / 4.0) * (a / b);
        }
        return [r * ph.jcos(), r * ph.jsin()];
    }
    // a regular polygon of `blades` sides: pick a triangle (centre, corner k, corner k + 1), then a uniform point in it
    let n = blades;
    let k = jmin(n - 1.0, (u * n).floor());
    let uu = u * n - k;
    let a0 = rot + (2.0 * PI * k) / n;
    let a1 = a0 + (2.0 * PI) / n;
    let su = uu.sqrt();
    let b1 = su * (1.0 - v);
    let b2 = su * v;
    [b1 * a0.jcos() + b2 * a1.jcos(), b1 * a0.jsin() + b2 * a1.jsin()]
}

/// The camera's header words (§ 6.1 86–92): PROJ, LENS_R (f32 bits), FOCUS (f32 bits), BLADES, BLADE_ROT (f32 bits),
/// STEREO_IPD (f32 bits).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameraWords {
    pub proj: u32,
    pub lens_r: u32,
    pub focus: u32,
    pub blades: u32,
    pub blade_rot: u32,
    pub stereo_ipd: u32,
}
/// `focus` = the auto-focus distance when settings.focus is 0.
pub fn camera_words(s: Option<&Value>, camera_proj: &[f64; 16], focus: f64) -> CameraWords {
    let so = s.and_then(|v| v.as_object());
    let kind: u32 = match so.and_then(|o| o.get("projection")).and_then(|v| v.as_str()) {
        Some("normal") => 0,
        Some("equirect") => 1,
        Some("stereo") => 2,
        Some("cube") => 3,
        _ => 0,
    };
    let mut radius = 0.0f64;
    if kind == 0 && so.is_some() && so.map(|o| truthy(o.get("dof"))).unwrap_or(false) && camera_proj[11] == -1.0 {
        let fl = SENSOR_H / 2.0 * camera_proj[5]; // focal length (m) = (h/2) / tan(fov/2)
        radius = fl / num_or(so.and_then(|o| o.get("fstop")), 8.0) / 2.0;
    }
    let fd = match so.and_then(|o| num_of(o.get("focus"))) {
        Some(x) if x > 0.0 => x,
        _ => focus,
    };
    let blades = to_i32_value(so.and_then(|o| o.get("blades"))) as u32;
    let rot_deg = match so.and_then(|o| num_of(o.get("bladeRot"))) {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => 0.0,
    };
    CameraWords {
        proj: kind,
        lens_r: bits_of(radius),
        focus: bits_of(jmax(0.01, fd)),
        blades,
        blade_rot: bits_of((rot_deg * PI) / 180.0),
        stereo_ipd: bits_of(STEREO_IPD),
    }
}

/// The camera at the shutter's close: world (16) + inverse projection (16) in words 96–127; word 91 = 1.
pub fn write_motion(hf: &mut [f64], hu: &mut [u32], world: &[f64; 16], inv_proj: &[f64; 16]) {
    hu[hw("MOTION")] = 1;
    let cw = hw("CAM1_W");
    hf[cw..cw + 16].copy_from_slice(world);
    let cp = hw("CAM1_PI");
    hf[cp..cp + 16].copy_from_slice(inv_proj);
}

// ---- the camera ray (pt-ref.js; pt-wgsl.js gen is the same) ----
fn unproject(pi: &[f64; 16], x: f64, y: f64, z: f64) -> [f64; 3] {
    let mut un = [0.0f64; 4];
    for r in 0..4 {
        un[r] = pi[r] * x + pi[4 + r] * y + pi[8 + r] * z + pi[12 + r];
    }
    [un[0] / un[3], un[1] / un[3], un[2] / un[3]]
}
fn pinhole(w: &[f64; 16], pi: &[f64; 16], x: f64, y: f64, o: &mut [f64; 3], d: &mut [f64; 3]) {
    let ca = unproject(pi, x, y, -1.0);
    let cb = unproject(pi, x, y, 1.0);
    let (dx, dy, dz) = (cb[0] - ca[0], cb[1] - ca[1], cb[2] - ca[2]);
    for r in 0..3 {
        o[r] = w[r] * ca[0] + w[4 + r] * ca[1] + w[8 + r] * ca[2] + w[12 + r];
        d[r] = w[r] * dx + w[4 + r] * dy + w[8 + r] * dz;
    }
    let l = or1(hypot3(d[0], d[1], d[2]));
    d[0] /= l;
    d[1] /= l;
    d[2] /= l;
}
/// A direction of a panorama / cube pixel in the camera's own frame (x right, y up, −z forward) → world through W's columns.
fn pano_dir(kind: f64, w: &[f64; 16], u: f64, v: f64, d: &mut [f64; 3], eye_ipd: f64) -> Option<[f64; 3]> {
    let (mut cx, mut cy, mut cz);
    let mut eye: Option<[f64; 3]> = None;
    if kind == 3.0 {
        // cube 3 × 2: (0,0) right (+x), (1,0) left (−x), (2,0) up (+y) / (0,1) down (−y), (1,1) front (−z), (2,1) back (+z)
        let fx = jmin(2.0, (u * 3.0).floor());
        let fy: i32 = if v < 0.5 { 0 } else { 1 };
        let a = (u * 3.0 - fx) * 2.0 - 1.0;
        let b = 1.0 - ((v * 2.0) % 1.0) * 2.0;
        let f = fx as i32 + 3 * fy;
        match f {
            0 => {
                cx = 1.0;
                cy = b;
                cz = a;
            }
            1 => {
                cx = -1.0;
                cy = b;
                cz = -a;
            }
            2 => {
                cx = a;
                cy = 1.0;
                cz = -b;
            }
            3 => {
                cx = a;
                cy = -1.0;
                cz = b;
            }
            4 => {
                cx = a;
                cy = b;
                cz = -1.0;
            }
            _ => {
                cx = -a;
                cy = b;
                cz = 1.0;
            }
        }
    } else {
        let vv = if kind == 2.0 { (v * 2.0) % 1.0 } else { v };
        let lon = 2.0 * PI * (u - 0.5);
        let lat = PI * (0.5 - vv);
        cx = lat.jcos() * lon.jsin();
        cy = lat.jsin();
        cz = -lat.jcos() * lon.jcos();
        if eye_ipd != 0.0 {
            // omni-directional stereo: each column's eye sits on a circle, at right angles to that column's heading
            let s = (if v < 0.5 { -1.0 } else { 1.0 }) * eye_ipd / 2.0;
            eye = Some([s * lon.jcos(), 0.0, s * lon.jsin()]);
        }
    }
    let l = hypot3(cx, cy, cz);
    cx /= l;
    cy /= l;
    cz /= l;
    for r in 0..3 {
        d[r] = w[r] * cx + w[4 + r] * cy + w[8 + r] * cz;
    }
    let dl = or1(hypot3(d[0], d[1], d[2]));
    d[0] /= dl;
    d[1] /= dl;
    d[2] /= dl;
    eye
}
/// The camera ray for a pixel (+ jitter): origin and direction into o and d. The header is the 128 u32 words of § 6.1
/// with the float words read as f32 (word 16..32 world, 32..48 inverse projection, 87 lens radius, 88 focus, 90 blade
/// rotation, 96..112 the closing camera, 112..128 its inverse projection).
#[allow(clippy::too_many_arguments)]
pub fn camera_ray(
    h: &[u32],
    px: f64,
    py: f64,
    w_px: f64,
    h_px: f64,
    jx: f64,
    jy: f64,
    l1: f64,
    l2: f64,
    tm: f64,
    o: &mut [f64; 3],
    d: &mut [f64; 3],
) {
    let kind = h[hw("PROJ")] as f64;
    let mut w = [0.0f64; 16];
    for i in 0..16 {
        w[i] = f32v(h[16 + i]);
    }
    let mut pi = [0.0f64; 16];
    for i in 0..16 {
        pi[i] = f32v(h[32 + i]);
    }
    if kind != 0.0 {
        let u = (px + jx) / w_px;
        let v = (py + jy) / h_px;
        let eye_ipd = if kind == 2.0 { f32v(h[hw("STEREO_IPD")]) } else { 0.0 };
        let mut dd = [0.0f64; 3];
        let eye = pano_dir(kind, &w, u, v, &mut dd, eye_ipd);
        for r in 0..3 {
            o[r] = w[12 + r]
                + match eye {
                    Some(e) => w[r] * e[0] + w[4 + r] * e[1] + w[8 + r] * e[2],
                    None => 0.0,
                };
            d[r] = dd[r];
        }
        return;
    }
    let x = (2.0 * (px + jx)) / w_px - 1.0;
    let y = 1.0 - (2.0 * (py + jy)) / h_px;
    pinhole(&w, &pi, x, y, o, d);
    if h[hw("MOTION")] == 1 && tm > 0.0 {
        let cw = hw("CAM1_W");
        let cp = hw("CAM1_PI");
        let mut w1 = [0.0f64; 16];
        let mut pi1 = [0.0f64; 16];
        for i in 0..16 {
            w1[i] = f32v(h[cw + i]);
            pi1[i] = f32v(h[cp + i]);
        }
        let (mut o2, mut d2) = ([0.0f64; 3], [0.0f64; 3]);
        pinhole(&w1, &pi1, x, y, &mut o2, &mut d2);
        for r in 0..3 {
            o[r] += (o2[r] - o[r]) * tm;
            d[r] += (d2[r] - d[r]) * tm;
        }
        let l = or1(hypot3(d[0], d[1], d[2]));
        d[0] /= l;
        d[1] /= l;
        d[2] /= l;
    }
    let radius = f32v(h[hw("LENS_R")]);
    if radius > 0.0 {
        // thin lens: the point this ray reaches on the focus plane stays sharp; the ray leaves from a point on the aperture
        let fwd = [-w[8], -w[9], -w[10]];
        let fl = or1(hypot3(fwd[0], fwd[1], fwd[2]));
        let c = (d[0] * fwd[0] + d[1] * fwd[1] + d[2] * fwd[2]) / fl;
        if !(c > 1e-6) {
            return;
        }
        let ahead = ((o[0] - w[12]) * fwd[0] + (o[1] - w[13]) * fwd[1] + (o[2] - w[14]) * fwd[2]) / fl;
        let t = (f32v(h[hw("FOCUS")]) - ahead) / c;
        let pf = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
        let ab = lens_point(l1, l2, h[hw("BLADES")] as f64, f32v(h[hw("BLADE_ROT")]));
        let (a, b) = (ab[0], ab[1]);
        let rx = or1(hypot3(w[0], w[1], w[2]));
        let ry = or1(hypot3(w[4], w[5], w[6]));
        for r in 0..3 {
            o[r] += (w[r] / rx) * a * radius + (w[4 + r] / ry) * b * radius;
        }
        for r in 0..3 {
            d[r] = pf[r] - o[r];
        }
        let l = or1(hypot3(d[0], d[1], d[2]));
        d[0] /= l;
        d[1] /= l;
        d[2] /= l;
    }
}
