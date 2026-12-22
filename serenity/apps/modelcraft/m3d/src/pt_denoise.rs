//! render/pt-denoise.js — the path tracer's denoiser (0.7 RN.5; docs/spikes/RN.5-denoiser.md): Intel Open Image Denoise's
//! published network weights run by our own code. This file is the CPU path and everything the pure side shares: reading
//! the weights (readTza), the PU curve, autoexposure, prepare/finish, the U-Net on one tensor (conv, pool, upConcat, unet),
//! tiling (tilesFor, tileInput, placeTile) and denoiseCpu. Ported from `modelcraft-v0.14.0/app/render/pt-denoise.js`. The
//! page and pool pieces (weightsUrl, loadWeights, loadNet, denoisePool, pt-denoise-gpu.js, pt-denoise-job.js) are deferred.

use crate::exr_util::half_to_float;
use crate::jsmath::JsMath;

pub const WEIGHTS_SPEC: &str = "oidn-weights";
const PU_A: f64 = 1.41283765e+03;
const PU_B: f64 = 1.64593172e+00;
const PU_C: f64 = 4.31384981e-01;
const PU_D: f64 = -2.94139609e-03;
const PU_E: f64 = 1.92653254e-01;
const PU_F: f64 = 6.26026094e-03;
const PU_G: f64 = 9.98620152e-01;
const PU_Y0: f64 = 1.57945760e-06;
const PU_Y1: f64 = 3.22087631e-02;
const PU_X0: f64 = 2.23151711e-03;
const PU_X1: f64 = 3.70974749e-01;

pub fn pu_forward(y: f64) -> f64 {
    if y <= PU_Y0 {
        PU_A * y
    } else if y <= PU_Y1 {
        PU_B * y.jpow(PU_C) + PU_D
    } else {
        PU_E * libm::log(y + PU_F) + PU_G
    }
}
pub fn pu_inverse(x: f64) -> f64 {
    if x <= PU_X0 {
        x / PU_A
    } else if x <= PU_X1 {
        ((x - PU_D) / PU_B).jpow(1.0 / PU_C)
    } else {
        libm::exp((x - PU_G) / PU_E) - PU_F
    }
}
/// 1 / puForward(65504).
pub fn pu_norm() -> f64 {
    1.0 / pu_forward(65504.0)
}
pub const LAYERS: [&str; 16] = [
    "enc_conv0",
    "enc_conv1",
    "enc_conv2",
    "enc_conv3",
    "enc_conv4",
    "enc_conv5a",
    "enc_conv5b",
    "dec_conv4a",
    "dec_conv4b",
    "dec_conv3a",
    "dec_conv3b",
    "dec_conv2a",
    "dec_conv2b",
    "dec_conv1a",
    "dec_conv1b",
    "dec_conv0",
];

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

/// A refused weights file: code 'bad_weights', message "weights: …".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DenoiseError {
    pub code: &'static str,
    pub message: String,
}
impl std::fmt::Display for DenoiseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.message, self.code)
    }
}
impl std::error::Error for DenoiseError {}
fn bad(why: impl Into<String>) -> DenoiseError {
    DenoiseError { code: "bad_weights", message: format!("weights: {}", why.into()) }
}

/// A named tensor of the weights: dims and f32 data.
#[derive(Debug, Clone, PartialEq)]
pub struct Tensor {
    pub dims: Vec<usize>,
    pub data: Vec<f32>,
}
/// The network weights: the tensors by name and whether this is the small network.
#[derive(Debug, Clone, PartialEq)]
pub struct Net {
    pub tensors: Vec<(String, Tensor)>,
    pub small: bool,
}
impl Net {
    pub fn get(&self, name: &str) -> Option<&Tensor> {
        self.tensors.iter().find(|(k, _)| k == name).map(|(_, t)| t)
    }
    fn weight(&self, layer: &str) -> &Tensor {
        self.get(&format!("{layer}.weight")).expect("layer weight")
    }
    fn bias(&self, layer: &str) -> &Tensor {
        self.get(&format!("{layer}.bias")).expect("layer bias")
    }
}

fn u16le(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}
fn u32le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}
fn u64le(b: &[u8], at: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(a)
}

/// Read a TZA weights file (untrusted: every size is checked).
pub fn read_tza(bytes: &[u8]) -> Result<Net, DenoiseError> {
    let len = bytes.len();
    if len < 16 || u16le(bytes, 0) != 0x41d7 {
        return Err(bad("not a TZA file"));
    }
    if bytes[2] != 2 {
        return Err(bad(format!("version {}", bytes[2])));
    }
    let o_f = u64le(bytes, 4) as f64;
    if !(o_f + 4.0 <= len as f64) {
        return Err(bad("table"));
    }
    let mut o = o_f as usize;
    let n = u32le(bytes, o) as usize;
    o += 4;
    if n > 256 {
        return Err(bad("too many tensors"));
    }
    let mut tensors: Vec<(String, Tensor)> = Vec::new();
    for _ in 0..n {
        if o + 3 > len {
            return Err(bad("table cut short"));
        }
        let nl = u16le(bytes, o) as usize;
        o += 2;
        if o + nl + 1 > len || nl > 128 {
            return Err(bad("name"));
        }
        let name = String::from_utf8_lossy(&bytes[o..o + nl]).to_string();
        o += nl;
        let nd = bytes[o] as usize;
        o += 1;
        if nd < 1 || nd > 4 || o + nd * 5 + 9 > len {
            return Err(bad("dims"));
        }
        let mut dims: Vec<usize> = Vec::new();
        for _ in 0..nd {
            let d = u32le(bytes, o);
            o += 4;
            if d < 1 || d > 4096 {
                return Err(bad("dim"));
            }
            dims.push(d as usize);
        }
        o += nd;
        let dt = bytes[o] as char;
        o += 1;
        let off_f = u64le(bytes, o) as f64;
        o += 8;
        let count: usize = dims.iter().product();
        let size: f64 = if dt == 'h' {
            2.0
        } else if dt == 'f' {
            4.0
        } else {
            return Err(bad("type"));
        };
        if count > 1 << 22 || off_f + count as f64 * size > len as f64 {
            return Err(bad("data"));
        }
        let off = off_f as usize;
        let mut data = vec![0.0f32; count];
        for k in 0..count {
            data[k] = if dt == 'h' {
                half_to_float(u16le(bytes, off + k * 2))
            } else {
                f32::from_le_bytes([bytes[off + k * 4], bytes[off + k * 4 + 1], bytes[off + k * 4 + 2], bytes[off + k * 4 + 3]])
            };
        }
        if let Some(slot) = tensors.iter_mut().find(|(key, _)| *key == name) {
            slot.1 = Tensor { dims, data };
        } else {
            tensors.push((name, Tensor { dims, data }));
        }
    }
    for l in LAYERS {
        let w = tensors.iter().find(|(k, _)| *k == format!("{l}.weight"));
        let b = tensors.iter().find(|(k, _)| *k == format!("{l}.bias"));
        let missing = w.is_none() || b.is_none() || w.map(|(_, t)| t.dims.len() != 4).unwrap_or(true);
        if missing {
            return Err(bad(format!("missing {l}")));
        }
    }
    let get = |name: &str| tensors.iter().find(|(k, _)| k == name).map(|(_, t)| &t.dims);
    if get("enc_conv0.weight").map(|d| d[1]) != Some(9) || get("dec_conv0.weight").map(|d| d[0]) != Some(3) {
        return Err(bad("not a color + albedo + normal network"));
    }
    let small = get("enc_conv0.weight").map(|d| d[0]) == Some(32) && get("dec_conv4a.weight").map(|d| d[0]) == Some(64);
    Ok(Net { tensors, small })
}

/// Key 0.18 ÷ the log-average luminance of the picture in 16 × 16-pixel bins (Rec.709 weights).
pub fn autoexposure(rgb: &[f32], w: usize, h: usize) -> f64 {
    let nbh = h.div_ceil(16);
    let nbw = w.div_ceil(16);
    let mut s = 0.0f64;
    let mut n = 0usize;
    let or0 = |v: Option<&f32>| -> f64 {
        match v {
            Some(x) if *x != 0.0 && !x.is_nan() => *x as f64,
            _ => 0.0,
        }
    };
    for i in 0..nbh {
        for j in 0..nbw {
            let h0 = ((i * h) as f64 / nbh as f64).floor() as usize;
            let h1 = (((i + 1) * h) as f64 / nbh as f64).floor() as usize;
            let w0 = ((j * w) as f64 / nbw as f64).floor() as usize;
            let w1 = (((j + 1) * w) as f64 / nbw as f64).floor() as usize;
            let mut l = 0.0f64;
            for y in h0..h1 {
                for x in w0..w1 {
                    let o = (y * w + x) * 3;
                    l += 0.212671 * jmax(0.0, or0(rgb.get(o)))
                        + 0.71516 * jmax(0.0, or0(rgb.get(o + 1)))
                        + 0.072169 * jmax(0.0, or0(rgb.get(o + 2)));
                }
            }
            l /= jmax(1.0, ((h1 - h0) * (w1 - w0)) as f64);
            if l > 1e-8 {
                s += libm::log2(l);
                n += 1;
            }
        }
    }
    if n > 0 { 0.18 / 2.0_f64.jpow(s / n as f64) } else { 1.0 }
}

/// The network's input: colour × the auto-exposure scale through the PU curve normalised to 65 504, albedo clamped to
/// [0, 1], normals mapped to [0, 1] (channel-major, 9·w·h). Returns the input and the scale used.
pub fn prepare(rgb: &[f32], alb: &[f32], nrm: &[f32], w: usize, h: usize, scale: Option<f64>) -> (Vec<f32>, f64) {
    let n = w * h;
    let scale = scale.unwrap_or_else(|| autoexposure(rgb, w, h));
    let pn = pu_norm();
    let fin = |x: f64| if x.is_finite() { x } else { 0.0 };
    let mut input = vec![0.0f32; 9 * n];
    for p in 0..n {
        for k in 0..3 {
            input[k * n + p] = (pu_forward(jmin(65504.0, jmax(0.0, fin(rgb[p * 3 + k] as f64) * scale))) * pn) as f32;
            input[(3 + k) * n + p] = jmin(1.0, jmax(0.0, fin(alb[p * 3 + k] as f64))) as f32;
            input[(6 + k) * n + p] = (jmin(1.0, jmax(-1.0, fin(nrm[p * 3 + k] as f64))) * 0.5 + 0.5) as f32;
        }
    }
    (input, scale)
}

/// The inverse curve ÷ the scale (linear, the colour's own units).
pub fn finish(out3: &[f32], w: usize, h: usize, scale: f64) -> Vec<f32> {
    let n = w * h;
    let inv = if scale > 0.0 { 1.0 / scale } else { 0.0 };
    let pn = pu_norm();
    let mut res = vec![0.0f32; n * 3];
    for p in 0..n {
        for k in 0..3 {
            let x = out3[k * n + p] as f64;
            let arg = if x.is_finite() { jmax(0.0, x) / pn } else { 0.0 };
            res[p * 3 + k] = (pu_inverse(arg) * inv) as f32;
        }
    }
    res
}

// ---- the network on the CPU ----
/// A single tensor of the network's data: c channels of h × w.
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    pub c: usize,
    pub h: usize,
    pub w: usize,
    pub d: Vec<f32>,
}
fn tmap(c: usize, h: usize, w: usize) -> Map {
    Map { c, h, w, d: vec![0.0f32; c * h * w] }
}

/// 3 × 3 convolution with zero padding, bias and ReLU.
fn conv(x: &Map, w: &Tensor, b: &Tensor) -> Map {
    let o_n = w.dims[0];
    let i_n = w.dims[1];
    let (h, wd) = (x.h, x.w);
    let plane = h * wd;
    let mut y = tmap(o_n, h, wd);
    for o in 0..o_n {
        let yo = o * plane;
        for p in yo..yo + plane {
            y.d[p] = b.data[o];
        }
        for i in 0..i_n {
            let xi = i * plane;
            let wo = (o * i_n + i) * 9;
            for ky in 0..3i64 {
                for kx in 0..3i64 {
                    let k = w.data[wo + (ky * 3 + kx) as usize] as f64;
                    if k == 0.0 {
                        continue;
                    }
                    let dy = ky - 1;
                    let dx = kx - 1;
                    let y0 = (0i64 - dy).max(0) as usize;
                    let y1 = (h as i64).min(h as i64 - dy) as usize;
                    let x0 = (0i64 - dx).max(0) as usize;
                    let x1 = (wd as i64).min(wd as i64 - dx) as usize;
                    for yy in y0..y1 {
                        let row = yo + yy * wd;
                        let src = xi as i64 + (yy as i64 + dy) * wd as i64 + dx;
                        for xx in x0..x1 {
                            y.d[row + xx] = (y.d[row + xx] as f64 + k * x.d[(src + xx as i64) as usize] as f64) as f32;
                        }
                    }
                }
            }
        }
        for p in yo..yo + plane {
            if y.d[p] < 0.0 {
                y.d[p] = 0.0;
            }
        }
    }
    y
}
fn pool(x: &Map) -> Map {
    let mut y = tmap(x.c, x.h >> 1, x.w >> 1);
    for c in 0..x.c {
        for yy in 0..y.h {
            for xx in 0..y.w {
                let s = c * x.h * x.w + yy * 2 * x.w + xx * 2;
                let v = jmax(jmax(x.d[s] as f64, x.d[s + 1] as f64), jmax(x.d[s + x.w] as f64, x.d[s + x.w + 1] as f64));
                y.d[c * y.h * y.w + yy * y.w + xx] = v as f32;
            }
        }
    }
    y
}
fn up_concat(x: &Map, skip: &Map) -> Map {
    let mut y = tmap(x.c + skip.c, skip.h, skip.w);
    for c in 0..x.c {
        for yy in 0..skip.h {
            for xx in 0..skip.w {
                y.d[c * skip.h * skip.w + yy * skip.w + xx] = x.d[c * x.h * x.w + (yy >> 1) * x.w + (xx >> 1)];
            }
        }
    }
    let off = x.c * skip.h * skip.w;
    y.d[off..off + skip.d.len()].copy_from_slice(&skip.d);
    y
}

/// The U-Net on one tensor whose h and w are multiples of 16.
pub fn unet(net: &Net, inp: &Map) -> Map {
    let c = |name: &str, x: &Map| conv(x, net.weight(name), net.bias(name));
    let x = c("enc_conv0", inp);
    let p1 = pool(&c("enc_conv1", &x));
    let p2 = pool(&c("enc_conv2", &p1));
    let p3 = pool(&c("enc_conv3", &p2));
    let p4 = pool(&c("enc_conv4", &p3));
    let x = c("enc_conv5b", &c("enc_conv5a", &p4));
    let x = c("dec_conv4b", &c("dec_conv4a", &up_concat(&x, &p3)));
    let x = c("dec_conv3b", &c("dec_conv3a", &up_concat(&x, &p2)));
    let x = c("dec_conv2b", &c("dec_conv2a", &up_concat(&x, &p1)));
    let x = c("dec_conv1b", &c("dec_conv1a", &up_concat(&x, inp)));
    c("dec_conv0", &x)
}

/// One tile: the part read (x0..x1, y0..y1) and the part kept (cx0..cx1, cy0..cy1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
    pub cx0: usize,
    pub cy0: usize,
    pub cx1: usize,
    pub cy1: usize,
}
/// Tiles of at most `core` kept pixels, read with `overlap` around (clamped to the picture).
pub fn tiles_for(w: usize, h: usize, core: usize, overlap: usize) -> Vec<Tile> {
    let mut out = Vec::new();
    let mut cy0 = 0usize;
    while cy0 < h {
        let mut cx0 = 0usize;
        while cx0 < w {
            let cx1 = w.min(cx0 + core);
            let cy1 = h.min(cy0 + core);
            let x0 = cx0.saturating_sub(overlap);
            let y0 = cy0.saturating_sub(overlap);
            let x1 = w.min(cx1 + overlap);
            let y1 = h.min(cy1 + overlap);
            out.push(Tile { x0, y0, x1, y1, cx0, cy0, cx1, cy1 });
            cx0 += core;
        }
        cy0 += core;
    }
    out
}
/// One tile's input (zero-padded to multiples of 16) from the whole picture's prepared input.
pub fn tile_input(input: &[f32], w: usize, h: usize, t: &Tile) -> Map {
    let tw = t.x1 - t.x0;
    let th = t.y1 - t.y0;
    let w16 = tw.div_ceil(16) * 16;
    let h16 = th.div_ceil(16) * 16;
    let mut x = tmap(9, h16, w16);
    let n = w * h;
    for c in 0..9 {
        for yy in 0..th {
            let src = c * n + (t.y0 + yy) * w + t.x0;
            let dst = c * h16 * w16 + yy * w16;
            x.d[dst..dst + tw].copy_from_slice(&input[src..src + tw]);
        }
    }
    x
}
/// Put a tile's kept part of the 3-channel output into the whole picture's (channel-major) output.
#[allow(clippy::too_many_arguments)]
pub fn place_tile(out3: &mut [f32], w: usize, h: usize, t: &Tile, y: &[f32], w16: usize, h16: usize) {
    let n = w * h;
    for c in 0..3 {
        for yy in t.cy0..t.cy1 {
            for xx in t.cx0..t.cx1 {
                out3[c * n + yy * w + xx] = y[c * h16 * w16 + (yy - t.y0) * w16 + (xx - t.x0)];
            }
        }
    }
}

/// The CPU denoiser: tiles through the U-Net, then finish (linear). Signals, progress and the compute pool are the
/// page's (deferred).
pub fn denoise_cpu(net: &Net, rgb: &[f32], alb: &[f32], nrm: &[f32], w: usize, h: usize, core: usize, overlap: usize) -> Vec<f32> {
    let (input, scale) = prepare(rgb, alb, nrm, w, h, None);
    let mut out3 = vec![0.0f32; 3 * w * h];
    let tiles = tiles_for(w, h, core, overlap);
    for t in &tiles {
        let x = tile_input(&input, w, h, t);
        let y = unet(net, &x);
        place_tile(&mut out3, w, h, t, &y.d, x.w, x.h);
    }
    finish(&out3, w, h, scale)
}
