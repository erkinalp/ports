//! render/pt-post.js — the path tracer's post and colour (0.7 RN.8; RENDER-SPEC § 2, § 7). No DOM; imports pt-spec and
//! exr/cube. Everything runs on the linear picture the kernels leave (AP1 means). Ported from
//! `modelcraft-v0.14.0/app/render/pt-post.js`: VIEWS, STREAKS, POST_DEFAULTS, clean_post, is_plain_post, view_transform
//! (aces / agx / filmic / standard), blur, bloom_pass, glare_pass and post (bytes or float output, white balance, exposure,
//! bloom, glare, vignette, highlight knee, contrast, view transform, LUT).

use std::f64::consts::PI;

use serde_json::Value;

use crate::exr_cube::{Cube, apply_cube};
use crate::js::{hypot2, round};
use crate::jsmath::JsMath;
use crate::pt_spec::{AP1_TO_REC709, aces_filmic, linear_to_srgb, mul3};

pub const VIEWS: [&str; 4] = ["aces", "agx", "filmic", "standard"];
pub const STREAKS: [i64; 3] = [4, 6, 8];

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

/// The post settings (POST_DEFAULTS / `settings.post`).
#[derive(Debug, Clone, PartialEq)]
pub struct PostSettings {
    pub view: String,
    pub contrast: f64,
    pub highlights: f64,
    pub bloom: f64,
    pub bloom_size: f64,
    pub glare: f64,
    pub streaks: i64,
    pub vignette: f64,
    pub lut_name: String,
    pub lut_strength: f64,
}
impl Default for PostSettings {
    fn default() -> PostSettings {
        PostSettings {
            view: "aces".to_string(),
            contrast: 0.0,
            highlights: 0.0,
            bloom: 0.0,
            bloom_size: 0.02,
            glare: 0.0,
            streaks: 6,
            vignette: 0.0,
            lut_name: String::new(),
            lut_strength: 1.0,
        }
    }
}

/// `num(v, lo, hi, d)`: a finite JSON number clamped to [lo, hi], else the default.
fn num(v: Option<&Value>, lo: f64, hi: f64, d: f64) -> f64 {
    match v {
        Some(Value::Number(n)) => match n.as_f64() {
            Some(x) if x.is_finite() => jmin(hi, jmax(lo, x)),
            _ => d,
        },
        _ => d,
    }
}

/// `cleanPost(o)`: the saved settings cleaned as untrusted input (defaults for anything invalid).
pub fn clean_post(o: Option<&Value>) -> PostSettings {
    let obj = match o {
        Some(v) if v.is_object() => Some(v),
        _ => None,
    };
    let g = |k: &str| obj.and_then(|v| v.get(k));
    let view = match g("view").and_then(|v| v.as_str()) {
        Some(s) if VIEWS.contains(&s) => s.to_string(),
        _ => "aces".to_string(),
    };
    let streaks = match g("streaks").and_then(|v| v.as_f64()) {
        Some(x) if x.fract() == 0.0 && STREAKS.contains(&(x as i64)) => x as i64,
        _ => 6,
    };
    let lut_name = match g("lutName").and_then(|v| v.as_str()) {
        Some(s) => s.chars().filter(|c| !(*c <= '\u{1f}')).take(120).collect(),
        None => String::new(),
    };
    PostSettings {
        view,
        contrast: round(num(g("contrast"), -0.5, 0.5, 0.0) * 100.0) / 100.0,
        highlights: round(num(g("highlights"), 0.0, 1.0, 0.0) * 100.0) / 100.0,
        bloom: round(num(g("bloom"), 0.0, 1.0, 0.0) * 100.0) / 100.0,
        bloom_size: round(num(g("bloomSize"), 0.005, 0.1, 0.02) * 1000.0) / 1000.0,
        glare: round(num(g("glare"), 0.0, 1.0, 0.0) * 100.0) / 100.0,
        streaks,
        vignette: round(num(g("vignette"), 0.0, 1.0, 0.0) * 100.0) / 100.0,
        lut_name,
        lut_strength: round(num(g("lutStrength"), 0.0, 1.0, 1.0) * 100.0) / 100.0,
    }
}

/// `isPlainPost(p)`: true when nothing but the view transform runs.
pub fn is_plain_post(p: Option<&Value>) -> bool {
    let Some(v) = p else { return true };
    let truthy = |k: &str| -> bool {
        match v.get(k) {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
            Some(Value::String(s)) => !s.is_empty(),
            _ => true,
        }
    };
    !(truthy("contrast") || truthy("highlights") || truthy("bloom") || truthy("glare") || truthy("vignette") || truthy("lutName"))
}

// ---- view transforms ----
const R709_TO_2020: [[f64; 3]; 3] = [[0.6274, 0.3293, 0.0433], [0.0691, 0.9195, 0.0113], [0.0164, 0.088, 0.8956]];
const R2020_TO_709: [[f64; 3]; 3] = [[1.6605, -0.5876, -0.0728], [-0.1246, 1.1329, -0.0083], [-0.0182, -0.1006, 1.1187]];
const AGX_INSET: [[f64; 3]; 3] = [
    [0.856627153315983, 0.0951212405381588, 0.0482516061458583],
    [0.137318972929847, 0.761241990602591, 0.101439036467562],
    [0.11189821299995, 0.0767994186031903, 0.811302368396859],
];
const AGX_OUTSET: [[f64; 3]; 3] = [
    [1.1271005818144368, -0.11060664309660323, -0.016493938717834573],
    [-0.1413297634984383, 1.157823702216272, -0.016493938717834257],
    [-0.14132976349843826, -0.11060664309660294, 1.2519364065950405],
];
const AGX_MIN: f64 = -12.47393;
const AGX_MAX: f64 = 4.026069;
fn agx_curve(x: f64) -> f64 {
    let x2 = x * x;
    let x4 = x2 * x2;
    15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232
}
fn hable(x: f64) -> f64 {
    ((x * (0.15 * x + 0.1 * 0.5) + 0.2 * 0.02) / (x * (0.15 * x + 0.5) + 0.2 * 0.3)) - 0.02 / 0.3
}

/// A view transform: display-linear [0, 1]³ before the sRGB encoding.
pub fn view_transform(kind: &str, c: [f64; 3]) -> [f64; 3] {
    if kind == "agx" {
        let mut v = mul3(AGX_INSET, mul3(R709_TO_2020, c));
        for x in v.iter_mut() {
            let y = jmin(1.0, jmax(0.0, (libm::log2(jmax(*x, 1e-10)) - AGX_MIN) / (AGX_MAX - AGX_MIN)));
            *x = agx_curve(y);
        }
        v = mul3(AGX_OUTSET, v);
        for x in v.iter_mut() {
            *x = jmax(0.0, *x).jpow(2.2);
        }
        let o = mul3(R2020_TO_709, v);
        return [jmin(1.0, jmax(0.0, o[0])), jmin(1.0, jmax(0.0, o[1])), jmin(1.0, jmax(0.0, o[2]))];
    }
    if kind == "filmic" {
        let hw = hable(11.2);
        return c.map(|x| jmin(1.0, jmax(0.0, hable(2.0 * jmax(0.0, x)) / hw)));
    }
    if kind == "standard" {
        return c.map(|x| jmin(1.0, jmax(0.0, x)));
    }
    aces_filmic(c, 0.0)
}

// ---- image-wide passes on linear Rec.709 (f32 w·h·3) ----
/// Three box blurs per axis ≈ a Gaussian of standard deviation σ (pixels); edges clamp.
fn blur(src: &[f32], w: usize, h: usize, sigma: f64) -> Vec<f32> {
    let r = jmax(1.0, round((12.0 * sigma * sigma) / 3.0 + 1.0).sqrt() / 2.0) as i64;
    let mut a: Vec<f32> = src.to_vec();
    let mut b = vec![0.0f32; src.len()];
    let pass = |from: &[f32], to: &mut [f32], horiz: bool| {
        let n = if horiz { w } else { h } as i64;
        let m = if horiz { h } else { w } as i64;
        let inv = 1.0 / (2 * r + 1) as f64;
        for j in 0..m {
            for c in 0..3usize {
                let at = |i: i64| -> usize {
                    let ii = i.min(n - 1).max(0);
                    (if horiz { j * w as i64 + ii } else { ii * w as i64 + j }) as usize * 3 + c
                };
                let mut s = 0.0f64;
                for i in -r..=r {
                    s += from[at(i)] as f64;
                }
                for i in 0..n {
                    to[at(i)] = (s * inv) as f32;
                    s += from[at(i + r + 1)] as f64 - from[at(i - r)] as f64;
                }
            }
        }
    };
    for _ in 0..3 {
        pass(&a, &mut b, true);
        std::mem::swap(&mut a, &mut b);
    }
    for _ in 0..3 {
        pass(&a, &mut b, false);
        std::mem::swap(&mut a, &mut b);
    }
    a
}

/// Energy-preserving bloom: the picture blended with a wide blur of itself (three dyadic blurs).
pub fn bloom_pass(img: &[f32], w: usize, h: usize, amount: f64, size: f64) -> Vec<f32> {
    let d = hypot2(w as f64, h as f64) * size;
    let mut out = vec![0.0f32; img.len()];
    let blurs: Vec<(Vec<f32>, f64)> = [(d, 0.5), (d * 2.0, 0.3), (d * 4.0, 0.2)].iter().map(|&(s, wt)| (blur(img, w, h, s), wt)).collect();
    for i in 0..img.len() {
        let mut b = 0.0f64;
        for (bl, wt) in &blurs {
            b += bl[i] as f64 * wt;
        }
        out[i] = (img[i] as f64 * (1.0 - amount) + b * amount) as f32;
    }
    out
}

/// Glare: streaks from what is brighter than display white, smeared along `streaks` directions.
pub fn glare_pass(img: &[f32], w: usize, h: usize, amount: f64, streaks: i64) -> Vec<f32> {
    let mut src = vec![0.0f32; img.len()];
    for i in 0..img.len() {
        src[i] = jmax(0.0, img[i] as f64 - 1.0) as f32;
    }
    let mut add = vec![0.0f32; img.len()];
    let l_len = jmax(8.0, round(hypot2(w as f64, h as f64) * 0.08)) as i64;
    for k in 0..streaks {
        let a = (PI * k as f64) / streaks as f64 + PI / 4.0;
        let dx = a.jcos();
        let dy = a.jsin();
        for y in 0..h {
            for x in 0..w {
                let o = (y * w + x) * 3;
                // typed-array semantics: an index past the end reads undefined (NaN here) and is never compared true
                let sget = |i: usize| -> f64 { src.get(i).map(|v| *v as f64).unwrap_or(f64::NAN) };
                if !(sget(o) > 0.0 || sget(o + 1) > 0.0 || sget(o + 2) > 0.0) {
                    continue;
                }
                for sgn in [1.0f64, -1.0] {
                    for t in 1..l_len {
                        let xi = round(x as f64 + sgn * dx * t as f64) as i64;
                        let yi = round(y as f64 + sgn * dy * t as f64) as i64;
                        if xi < 0 || yi < 0 || xi >= w as i64 || yi >= h as i64 {
                            break;
                        }
                        let f = libm::exp((-4 * t) as f64 / l_len as f64) / l_len as f64;
                        let q = (yi as usize * w + xi as usize) * 3;
                        for c in 0..3 {
                            if let Some(slot) = add.get_mut(q + c) {
                                *slot = (*slot as f64 + sget(o + c) * f) as f32;
                            }
                        }
                    }
                }
            }
        }
    }
    let mut out: Vec<f32> = img.to_vec();
    for i in 0..img.len() {
        out[i] = (img[i] as f64 + (add[i] as f64 * amount * 4.0) / streaks as f64) as f32;
    }
    out
}

/// The output of `post`: RGBA bytes, or the display values in [0, 1] when `float`.
#[derive(Debug, Clone, PartialEq)]
pub enum PostOut {
    Bytes(Vec<u8>),
    Float(Vec<f32>),
}

/// The post: AP1 × white balance → Rec.709 × 2^exposure → bloom / glare → vignette → highlight knee → contrast → view
/// transform → sRGB → LUT → bytes (or float).
pub fn post(
    lin: &[f32],
    w: usize,
    h: usize,
    p: Option<&PostSettings>,
    exposure: f64,
    wb: Option<[f64; 3]>,
    lut: Option<&Cube>,
    float: bool,
) -> PostOut {
    let default = PostSettings::default();
    let p = p.unwrap_or(&default);
    let n = w * h;
    let k = 2.0_f64.jpow(exposure);
    let mut img = vec![0.0f32; n * 3];
    for i in 0..n {
        let a = [
            lin[i * 3] as f64 * wb.map_or(1.0, |w| w[0]),
            lin[i * 3 + 1] as f64 * wb.map_or(1.0, |w| w[1]),
            lin[i * 3 + 2] as f64 * wb.map_or(1.0, |w| w[2]),
        ];
        let c = mul3(AP1_TO_REC709, a);
        for j in 0..3 {
            img[i * 3 + j] = (if c[j].is_finite() { jmax(0.0, c[j]) * k } else { 0.0 }) as f32;
        }
    }
    if p.bloom > 0.0 {
        img = bloom_pass(&img, w, h, p.bloom, p.bloom_size);
    }
    if p.glare > 0.0 {
        img = glare_pass(&img, w, h, p.glare, p.streaks);
    }
    let cx = (w as f64 - 1.0) / 2.0;
    let cy = (h as f64 - 1.0) / 2.0;
    let rmax = or1(hypot2(cx, cy));
    let mut out_b: Vec<u8> = if float { Vec::new() } else { vec![0u8; n * 4] };
    let mut out_f: Vec<f32> = if float { vec![0.0f32; n * 3] } else { Vec::new() };
    let knee = 1.0f64;
    let hs = p.highlights * 2.0;
    for i in 0..n {
        let mut px = [img[i * 3] as f64, img[i * 3 + 1] as f64, img[i * 3 + 2] as f64];
        if p.vignette > 0.0 {
            let r = hypot2((i % w) as f64 - cx, ((i / w) as f64) - cy) / rmax;
            let t = jmin(1.0, jmax(0.0, (r - 0.2) / 0.8));
            let f = 1.0 - p.vignette * t * t * (3.0 - 2.0 * t);
            px[0] *= f;
            px[1] *= f;
            px[2] *= f;
        }
        if hs > 0.0 {
            let l = 0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2];
            if l > knee {
                let l2 = knee + (l - knee) / (1.0 + (l - knee) * hs);
                let s = l2 / l;
                px[0] *= s;
                px[1] *= s;
                px[2] *= s;
            }
        }
        if p.contrast != 0.0 && !p.contrast.is_nan() {
            for j in 0..3 {
                px[j] = 0.18 * (px[j] / 0.18).jpow(1.0 + p.contrast);
            }
        }
        // ACES keeps its own 1/0.6 pre-scale (aces_filmic), so the default path is display_pixel's, number for number
        let t = if p.view == "aces" { aces_filmic(px, 0.0) } else { view_transform(&p.view, px) };
        let mut r = linear_to_srgb(t[0]);
        let mut g = linear_to_srgb(t[1]);
        let mut b = linear_to_srgb(t[2]);
        if let Some(lut) = lut {
            if p.lut_strength > 0.0 {
                let mut lo = [0.0f64; 3];
                apply_cube(lut, r, g, b, &mut lo, false);
                let s = p.lut_strength;
                r += (lo[0] - r) * s;
                g += (lo[1] - g) * s;
                b += (lo[2] - b) * s;
            }
        }
        if float {
            out_f[i * 3] = jmin(1.0, jmax(0.0, r)) as f32;
            out_f[i * 3 + 1] = jmin(1.0, jmax(0.0, g)) as f32;
            out_f[i * 3 + 2] = jmin(1.0, jmax(0.0, b)) as f32;
            continue;
        }
        out_b[i * 4] = round(jmin(1.0, jmax(0.0, r)) * 255.0) as u8;
        out_b[i * 4 + 1] = round(jmin(1.0, jmax(0.0, g)) * 255.0) as u8;
        out_b[i * 4 + 2] = round(jmin(1.0, jmax(0.0, b)) * 255.0) as u8;
        out_b[i * 4 + 3] = 255;
    }
    if float { PostOut::Float(out_f) } else { PostOut::Bytes(out_b) }
}
