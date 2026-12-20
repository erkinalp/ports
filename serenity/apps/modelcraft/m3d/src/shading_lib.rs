//! shading/lib.js (0.7 MT.1 / MT.2) — the maths node materials are made of, twice: as JS functions (the reference bake,
//! shading/bake.js) and as the same functions in WGSL (`WGSL_LIB`, the GPU bake). The hashes are 32-bit integer
//! arithmetic, so lattice values are the same bits on both sides. Ported from `modelcraft-v0.14.0/app/shading/lib.js`:
//! hash01 (the pcg of RENDER-SPEC § 4, copied here until render/pt-spec.js is ported), vnoise (wrapping value noise),
//! fbm, voronoi (3 × 3 wrapping search), waveProfile, srgbDecode/srgbEncode, hexLinear/linearHex, luminance,
//! rgbToHsv/hsvToRgb and the WGSL_LIB source.

use crate::jsmath::JsMath;

/// `pcg(v)` of render/pt-spec.js: 32-bit PCG (state advance, xorshift, multiply).
pub fn pcg(v: u32) -> u32 {
    let state = v.wrapping_mul(747796405).wrapping_add(2891336453);
    let word = ((state >> ((state >> 28).wrapping_add(4))) ^ state).wrapping_mul(277803737);
    (word >> 22) ^ word
}

/// `>>> 0`: ToUint32 of a JS number (truncate toward zero, wrap into 32 bits).
pub fn to_u32(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    let t = x.trunc();
    let m = t.rem_euclid(4294967296.0);
    m as u32
}

/// `hash01(x, y, seed)`: pcg of three integers, 24 bits, in [0, 1).
pub fn hash01(x: f64, y: f64, seed: f64) -> f64 {
    let inner = pcg(to_u32(seed));
    let mid = pcg(to_u32(y) ^ inner);
    let outer = pcg(to_u32(x) ^ mid);
    (outer >> 8) as f64 / 16777216.0
}

fn wrap(a: f64, n: f64) -> f64 {
    ((a % n) + n) % n
}

/// `smooth(t)`: the fade t²(3 − 2t).
pub fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// Value noise, smoothstep-faded, wrapping every px × py cells.
pub fn vnoise(x: f64, y: f64, px: f64, py: f64, seed: f64) -> f64 {
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = smooth(x - x0);
    let fy = smooth(y - y0);
    let xa = wrap(x0, px);
    let xb = wrap(x0 + 1.0, px);
    let ya = wrap(y0, py);
    let yb = wrap(y0 + 1.0, py);
    let a = hash01(xa, ya, seed);
    let b = hash01(xb, ya, seed);
    let c = hash01(xa, yb, seed);
    let d = hash01(xb, yb, seed);
    a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy
}

/// Fractal sum of vnoise (lacunarity 2), normalised to [0, 1].
pub fn fbm(x: f64, y: f64, px: f64, py: f64, octaves: i32, gain: f64, seed: f64) -> f64 {
    let mut s = 0.0;
    let mut amp = 1.0;
    let mut norm = 0.0;
    let mut f = 1.0;
    for o in 0..octaves {
        s += amp * vnoise(x * f, y * f, px * f, py * f, to_u32(seed + o as f64 * 101.0) as f64);
        norm += amp;
        amp *= gain;
        f *= 2.0;
    }
    if norm > 0.0 { s / norm } else { 0.0 }
}

/// The nearest and second feature points of a wrapping grid of cells, one jittered point per cell, 3 × 3 search:
/// out = [F1, F2, cell x, cell y].
pub fn voronoi(x: f64, y: f64, px: f64, py: f64, rand: f64, seed: f64, manhattan: bool, out: &mut [f64; 4]) -> [f64; 4] {
    let ix = x.floor();
    let iy = y.floor();
    let (mut f1, mut f2, mut cx, mut cy) = (1e9_f64, 1e9_f64, 0.0_f64, 0.0_f64);
    for j in -1..=1 {
        for i in -1..=1 {
            let gx = ix + i as f64;
            let gy = iy + j as f64;
            let wx = wrap(gx, px);
            let wy = wrap(gy, py);
            let dx = gx + 0.5 + (hash01(wx, wy, seed) - 0.5) * rand - x;
            let dy = gy + 0.5 + (hash01(wx, wy, to_u32(seed + 1.0) as f64) - 0.5) * rand - y;
            let d = if manhattan { dx.abs() + dy.abs() } else { (dx * dx + dy * dy).sqrt() };
            if d < f1 {
                f2 = f1;
                f1 = d;
                cx = wx;
                cy = wy;
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    out[0] = f1;
    out[1] = f2;
    out[2] = cx;
    out[3] = cy;
    *out
}

/// `waveProfile(p, kind)`: 0 sine, 1 saw, 2 triangle.
pub fn wave_profile(p: f64, kind: i32) -> f64 {
    let f = p - p.floor();
    if kind == 1 {
        f
    } else if kind == 2 {
        1.0 - (2.0 * f - 1.0).abs()
    } else {
        0.5 + 0.5 * (2.0 * core::f64::consts::PI * p).jsin()
    }
}

/// sRGB → linear (per channel).
pub fn srgb_decode(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).jpow(2.4) }
}
/// linear → sRGB (per channel).
pub fn srgb_encode(c: f64) -> f64 {
    if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.jpow(1.0 / 2.4) - 0.055 }
}
fn is_hex6(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}
/// '#rrggbb' (sRGB) → [r, g, b] linear Rec.709 (bad text → #cccccc).
pub fn hex_linear(hex: &str) -> [f64; 3] {
    let h = if is_hex6(hex) { hex } else { "#cccccc" };
    let ch = |i: usize| -> f64 {
        let v = u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64 / 255.0;
        srgb_decode(v)
    };
    [ch(1), ch(3), ch(5)]
}
/// [r, g, b] linear → '#rrggbb'.
pub fn linear_hex(c: [f64; 3]) -> String {
    let b = |x: f64| -> String {
        let v = srgb_encode(x.clamp(0.0, 1.0));
        let n = (v * 255.0 + 0.5).floor().clamp(0.0, 255.0) as i32;
        format!("{n:02x}")
    };
    format!("#{}{}{}", b(c[0]), b(c[1]), b(c[2]))
}
/// 0.2126 r + 0.7152 g + 0.0722 b.
pub fn luminance(c: [f64; 3]) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}
/// `rgbToHsv(c)` in place: [r, g, b] (0…1) → [h, s, v] (h in turns).
pub fn rgb_to_hsv(c: &mut [f64; 3]) {
    let (r, g, b) = (c[0], c[1], c[2]);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let d = mx - mn;
    let mut h = 0.0;
    if d > 0.0 {
        if mx == r {
            h = (g - b) / d + if g < b { 6.0 } else { 0.0 };
        } else if mx == g {
            h = (b - r) / d + 2.0;
        } else {
            h = (r - g) / d + 4.0;
        }
        h /= 6.0;
    }
    c[0] = h;
    c[1] = if mx > 0.0 { d / mx } else { 0.0 };
    c[2] = mx;
}
/// `hsvToRgb(c)` in place: [h, s, v] → [r, g, b].
pub fn hsv_to_rgb(c: &mut [f64; 3]) {
    let h = (c[0] - c[0].floor()) * 6.0;
    let s = c[1];
    let v = c[2];
    let i = h.floor();
    let f = h - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    match (i as i64) % 6 {
        0 => {
            c[0] = v;
            c[1] = t;
            c[2] = p;
        }
        1 => {
            c[0] = q;
            c[1] = v;
            c[2] = p;
        }
        2 => {
            c[0] = p;
            c[1] = v;
            c[2] = t;
        }
        3 => {
            c[0] = p;
            c[1] = q;
            c[2] = v;
        }
        4 => {
            c[0] = t;
            c[1] = p;
            c[2] = v;
        }
        _ => {
            c[0] = v;
            c[1] = p;
            c[2] = q;
        }
    }
}

/// The same functions in WGSL, as shading/lib.js writes them.
pub const WGSL_LIB: &str = r#"
fn pcg(v: u32) -> u32 {
  let state = v * 747796405u + 2891336453u;
  let word = ((state >> ((state >> 28u) + 4u)) ^ state) * 277803737u;
  return (word >> 22u) ^ word;
}
fn hash01(x: i32, y: i32, seed: u32) -> f32 { return f32(pcg(bitcast<u32>(x) ^ pcg(bitcast<u32>(y) ^ pcg(seed))) >> 8u) * (1.0 / 16777216.0); }
fn wrapI(a: i32, n: i32) -> i32 { return ((a % n) + n) % n; }
fn smooth1(t: f32) -> f32 { return t * t * (3.0 - 2.0 * t); }
fn vnoise(x: f32, y: f32, px: i32, py: i32, seed: u32) -> f32 {
  let x0 = floor(x); let y0 = floor(y);
  let fx = smooth1(x - x0); let fy = smooth1(y - y0);
  let ix = i32(x0); let iy = i32(y0);
  let xa = wrapI(ix, px); let xb = wrapI(ix + 1, px); let ya = wrapI(iy, py); let yb = wrapI(iy + 1, py);
  let a = hash01(xa, ya, seed); let b = hash01(xb, ya, seed); let c = hash01(xa, yb, seed); let d = hash01(xb, yb, seed);
  return a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy;
}
fn fbm(x: f32, y: f32, px: i32, py: i32, octaves: i32, gain: f32, seed: u32) -> f32 {
  var s = 0.0; var amp = 1.0; var norm = 0.0; var f = 1.0; var fi = 1;
  for (var o = 0; o < octaves; o++) {
    s += amp * vnoise(x * f, y * f, px * fi, py * fi, seed + u32(o) * 101u);
    norm += amp; amp *= gain; f *= 2.0; fi *= 2;
  }
  return select(0.0, s / norm, norm > 0.0);
}
fn voronoi(x: f32, y: f32, px: i32, py: i32, rand: f32, seed: u32, manhattan: bool) -> vec4f {
  let ix = i32(floor(x)); let iy = i32(floor(y));
  var f1 = 1e9; var f2 = 1e9; var cx = 0; var cy = 0;
  for (var j = -1; j <= 1; j++) {
    for (var i = -1; i <= 1; i++) {
      let gx = ix + i; let gy = iy + j; let wx = wrapI(gx, px); let wy = wrapI(gy, py);
      let dx = f32(gx) + 0.5 + (hash01(wx, wy, seed) - 0.5) * rand - x;
      let dy = f32(gy) + 0.5 + (hash01(wx, wy, seed + 1u) - 0.5) * rand - y;
      let d = select(sqrt(dx * dx + dy * dy), abs(dx) + abs(dy), manhattan);
      if (d < f1) { f2 = f1; f1 = d; cx = wx; cy = wy; } else if (d < f2) { f2 = d; }
    }
  }
  return vec4f(f1, f2, f32(cx), f32(cy));
}
fn waveProfile(p: f32, kind: i32) -> f32 {
  let f = p - floor(p);
  if (kind == 1) { return f; }
  if (kind == 2) { return 1.0 - abs(2.0 * f - 1.0); }
  return 0.5 + 0.5 * sin(6.283185307179586 * p);
}
fn srgbDecode(c: f32) -> f32 { return select(pow((c + 0.055) / 1.055, 2.4), c / 12.92, c <= 0.04045); }
fn srgbEncode(c: f32) -> f32 { return select(1.055 * pow(c, 1.0 / 2.4) - 0.055, 12.92 * c, c <= 0.0031308); }
fn srgbDecode3(c: vec3f) -> vec3f { return vec3f(srgbDecode(c.x), srgbDecode(c.y), srgbDecode(c.z)); }
fn luminance(c: vec3f) -> f32 { return 0.2126 * c.x + 0.7152 * c.y + 0.0722 * c.z; }
fn rgbToHsv(c: vec3f) -> vec3f {
  let mx = max(c.x, max(c.y, c.z)); let mn = min(c.x, min(c.y, c.z)); let d = mx - mn;
  var h = 0.0;
  if (d > 0.0) {
    if (mx == c.x) { h = (c.y - c.z) / d + select(0.0, 6.0, c.y < c.z); }
    else if (mx == c.y) { h = (c.z - c.x) / d + 2.0; }
    else { h = (c.x - c.y) / d + 4.0; }
    h = h / 6.0;
  }
  return vec3f(h, select(0.0, d / mx, mx > 0.0), mx);
}
fn hsvToRgb(c: vec3f) -> vec3f {
  let h = (c.x - floor(c.x)) * 6.0; let s = c.y; let v = c.z;
  let fi = floor(h); let f = h - fi; let i = i32(fi) % 6;
  let p = v * (1.0 - s); let q = v * (1.0 - s * f); let t = v * (1.0 - s * (1.0 - f));
  if (i == 0) { return vec3f(v, t, p); }
  if (i == 1) { return vec3f(q, v, p); }
  if (i == 2) { return vec3f(p, v, t); }
  if (i == 3) { return vec3f(p, q, v); }
  if (i == 4) { return vec3f(t, p, v); }
  return vec3f(v, p, q);
}
"#;
