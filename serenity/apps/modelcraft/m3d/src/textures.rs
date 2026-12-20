//! `render/textures.js` (0.5 RC.11) — the material library's textures, drawn by code: seeded tileable noise and
//! simple geometry, no DOM, no imports. Ported from `modelcraft-v0.14.0/app/render/textures.js`: rng, hash2,
//! vnoise, fbm, fbm2, GENERATORS (brick, planks, siding, shingles, stone, tile, concrete, block, grass, stucco,
//! seam, gravel) and makeTexture. The same id and size always give the same pixels.

use crate::jsmath::JsMath;
use crate::materials::TexSpec;

/// A drawn texture: RGBA albedo (0…255), height (0…1) and roughness (0…1), w pixels across and h up.
#[derive(Clone, Debug, PartialEq)]
pub struct Texture {
    pub w: usize,
    pub h: usize,
    pub albedo: Vec<u8>,
    pub height: Vec<f32>,
    pub rough: Vec<f32>,
}

/// `makeTexture(spec, size)`'s input: the library `tex` spec ({kind, …options}) or any hand-made one.
#[derive(Clone, Debug, PartialEq)]
pub struct TexInput {
    pub kind: String,
    pub color: String,
    pub mortar: Option<String>,
    pub grout: Option<String>,
    pub size: Option<[f64; 2]>,
    pub seed: f64,
    pub cols: Option<f64>,
    pub rows: Option<f64>,
    pub tabs: Option<f64>,
    pub boards: Option<f64>,
    pub panels: Option<f64>,
    pub tiles: Option<f64>,
    pub cells: Option<f64>,
    pub joint: Option<f64>,
    pub grain: bool,
    pub ashlar: bool,
    pub ties: bool,
    pub figure: Option<f64>,
    pub rough: Option<f64>,
    pub dark: Option<String>,
    pub dry: Option<String>,
    pub aspect: Option<f64>,
}

impl Default for TexInput {
    fn default() -> Self {
        TexInput {
            kind: String::new(),
            color: "#e6e3dc".to_string(),
            mortar: None,
            grout: None,
            size: None,
            seed: 1.0,
            cols: None,
            rows: None,
            tabs: None,
            boards: None,
            panels: None,
            tiles: None,
            cells: None,
            joint: None,
            grain: false,
            ashlar: false,
            ties: false,
            figure: None,
            rough: None,
            dark: None,
            dry: None,
            aspect: None,
        }
    }
}

impl TexInput {
    /// A material library `tex` spec (`materials.js`) as makeTexture input.
    pub fn from_lib(t: &TexSpec) -> TexInput {
        TexInput {
            kind: t.kind.clone(),
            color: t.color.clone(),
            mortar: t.mortar.clone(),
            grout: t.grout.clone(),
            size: Some(t.size),
            seed: t.seed as f64,
            cols: None,
            rows: t.rows.map(|v| v as f64),
            tabs: t.tabs.map(|v| v as f64),
            boards: t.boards.map(|v| v as f64),
            panels: t.panels.map(|v| v as f64),
            tiles: t.tiles.map(|v| v as f64),
            cells: t.cells.map(|v| v as f64),
            joint: None,
            grain: t.grain,
            ashlar: t.ashlar,
            ties: t.ties,
            figure: t.figure,
            rough: t.rough,
            dark: None,
            dry: None,
            aspect: None,
        }
    }
}

/// `rng(seed)`: mulberry32, the seeded generator every texture draws its tone from.
pub fn rng(seed: u32) -> impl FnMut() -> f64 {
    let mut a = seed;
    move || {
        a = a.wrapping_add(0x6d2b79f5);
        let mut t = a;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }
}

fn to_u32(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    let t = x.trunc();
    t.rem_euclid(4294967296.0) as u32
}

/// `hash2(x, y, s)`: the 32-bit integer mix to a unit float.
pub fn hash2(x: f64, y: f64, s: f64) -> f64 {
    let mut h =
        to_u32(x).wrapping_mul(374761393).wrapping_add(to_u32(y).wrapping_mul(668265263)).wrapping_add(to_u32(s).wrapping_mul(2147483647));
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) as f64) / 4294967296.0
}

fn fade(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

/// JS `%` with a positive divisor folded back to 0…n (for non-negative a it is `a % n`).
fn jmod(a: f64, n: f64) -> f64 {
    ((a % n) + n) % n
}

/// Value noise at (x, y) in cells, wrapping every `px` cells across and `py` up (so it tiles).
fn vnoise(x: f64, y: f64, px: f64, seed: f64, py: f64) -> f64 {
    let x0 = x.floor();
    let y0 = y.floor();
    let fx = fade(x - x0);
    let fy = fade(y - y0);
    let a = hash2(jmod(x0, px), jmod(y0, py), seed);
    let b = hash2(jmod(x0 + 1.0, px), jmod(y0, py), seed);
    let c = hash2(jmod(x0, px), jmod(y0 + 1.0, py), seed);
    let d = hash2(jmod(x0 + 1.0, px), jmod(y0 + 1.0, py), seed);
    a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy
}

/// Fractal noise over the unit square (u, v in 0…1), tiling; `base` cells across at the first octave. 0…1.
pub fn fbm(u: f64, v: f64, base: f64, octaves: usize, seed: f64) -> f64 {
    fbm_gain(u, v, base, octaves, seed, 0.5)
}
/// `fbm` with an explicit gain.
pub fn fbm_gain(u: f64, v: f64, base: f64, octaves: usize, seed: f64, gain: f64) -> f64 {
    let mut s = 0.0;
    let mut amp = 1.0;
    let mut norm = 0.0;
    let mut f = base;
    for o in 0..octaves {
        s += amp * vnoise(u * f, v * f, f, seed + (o as f64) * 101.0, f);
        norm += amp;
        amp *= gain;
        f *= 2.0;
    }
    s / norm
}
/// Stretched fractal noise: `bu` cells across, `bv` up at the first octave (whole numbers, so it still tiles).
pub fn fbm2(u: f64, v: f64, bu: f64, bv: f64, octaves: usize, seed: f64) -> f64 {
    fbm2_gain(u, v, bu, bv, octaves, seed, 0.5)
}
/// `fbm2` with an explicit gain.
pub fn fbm2_gain(u: f64, v: f64, bu: f64, bv: f64, octaves: usize, seed: f64, gain: f64) -> f64 {
    let mut s = 0.0;
    let mut amp = 1.0;
    let mut norm = 0.0;
    let mut fu = bu;
    let mut fv = bv;
    for o in 0..octaves {
        s += amp * vnoise(u * fu, v * fv, fu, seed + (o as f64) * 101.0, fv);
        norm += amp;
        amp *= gain;
        fu *= 2.0;
        fv *= 2.0;
    }
    s / norm
}

fn hex(c: &str) -> [f64; 3] {
    let b = |a: usize, z: usize| f64::from(u8::from_str_radix(c.get(a..z).unwrap_or("00"), 16).unwrap_or(0));
    [b(1, 3), b(3, 5), b(5, 7)]
}
fn clamp01(x: f64) -> f64 {
    if x < 0.0 {
        0.0
    } else if x > 1.0 {
        1.0
    } else {
        x
    }
}
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn shade(c: [f64; 3], k: f64) -> [f64; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

/// JS `Uint8ClampedArray` assignment: clamp to 0…255, NaN → 0, ties to even.
fn u8_clamp(x: f64) -> u8 {
    if x.is_nan() || x <= 0.0 {
        0
    } else if x >= 255.0 {
        255
    } else {
        x.round_ties_even() as u8
    }
}

/// JS `||` on an optional number: any falsy value (absent, 0, NaN) picks the default.
fn or_num(v: Option<f64>, d: f64) -> f64 {
    match v {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => d,
    }
}

/// A canvas of size × size(×aspect): fill(u, v) → [rgb (0…255), height 0…1, roughness 0…1].
fn paint(w: usize, aspect: f64, fill: impl Fn(f64, f64) -> ([f64; 3], f64, f64)) -> Texture {
    let h = (crate::js::round(w as f64 * aspect).max(4.0)) as usize;
    let mut albedo = vec![0u8; w * h * 4];
    let mut height = vec![0f32; w * h];
    let mut rough = vec![0f32; w * h];
    for y in 0..h {
        let v = (y as f64 + 0.5) / h as f64;
        for x in 0..w {
            let u = (x as f64 + 0.5) / w as f64;
            let i = y * w + x;
            let (c, ht, r) = fill(u, v);
            albedo[i * 4] = u8_clamp(c[0]);
            albedo[i * 4 + 1] = u8_clamp(c[1]);
            albedo[i * 4 + 2] = u8_clamp(c[2]);
            albedo[i * 4 + 3] = 255;
            height[i] = clamp01(ht) as f32;
            rough[i] = clamp01(r) as f32;
        }
    }
    Texture { w, h, albedo, height, rough }
}

// ---- the generators: (spec, size, seed) → texture. v runs up the surface (courses, slope). ----

fn brick(s: &TexInput, size: usize, seed: u32) -> Texture {
    let cols = or_num(s.cols, 4.0);
    let rows = or_num(s.rows, 8.0);
    let [sw, sh] = s.size.unwrap_or([0.9, 0.6]);
    let m = s.joint.unwrap_or(0.01);
    let ju = (m * cols) / sw;
    let jv = (m * rows) / sh;
    let base = hex(&s.color);
    let mortar = hex(s.mortar.as_deref().filter(|x| !x.is_empty()).unwrap_or("#b9b2a6"));
    let mut r = rng(seed);
    let tint: Vec<f64> = (0..(cols * rows) as usize).map(|_| 0.82 + r() * 0.3).collect();
    let sf = seed as f64;
    let aspect = s.aspect.unwrap_or(1.0);
    paint(size, aspect, move |u, v| {
        let row = (v * rows).floor();
        let fv = v * rows - row;
        let cu = u * cols + (row % 2.0) * 0.5;
        let col = cu.floor();
        let fu = cu - col;
        let n = fbm(u, v, 16.0, 4, sf);
        if fv < jv / 2.0 || fv > 1.0 - jv / 2.0 || fu < ju / 2.0 || fu > 1.0 - ju / 2.0 {
            let k = 0.9 + n * 0.2;
            return (shade(mortar, k), 0.15 + n * 0.1, 0.95);
        }
        let idx = (row * cols + jmod(col, cols)) as usize;
        let k = tint[idx] * (0.88 + n * 0.24);
        let speck = if fbm(u, v, 64.0, 2, sf + 7.0) > 0.72 { 0.8 } else { 1.0 };
        (shade(base, k * speck), 0.75 + n * 0.25, 0.85)
    })
}

fn planks(s: &TexInput, size: usize, seed: u32) -> Texture {
    let boards = or_num(s.boards, 6.0);
    let base = hex(&s.color);
    let dark = hex(s.dark.as_deref().filter(|x| !x.is_empty()).unwrap_or("#000000"));
    let mut r = rng(seed);
    let tone: Vec<f64> = (0..(boards * 3.0) as usize).map(|_| 0.8 + r() * 0.35).collect();
    let cut: Vec<f64> = (0..boards as usize).map(|_| r()).collect();
    let sf = seed as f64;
    let figure = s.figure.unwrap_or(0.6);
    let rough = s.rough.unwrap_or(0.6);
    let aspect = s.aspect.unwrap_or(1.0);
    paint(size, aspect, move |u, v| {
        let b = (v * boards).floor();
        let fv = v * boards - b;
        let bi = b as usize;
        let mu = jmod(u + cut[bi], 1.0);
        let seg = (mu * 2.0).floor();
        let fu = mu * 2.0 - seg;
        let gap = fv < 0.035 || fv > 0.965 || fu < 0.004 || fu > 0.996;
        let grain = fbm2(u, v, 2.0, 32.0, 3, sf + b * 13.0);
        let rings = 0.5 + 0.5 * ((v * boards * 14.0 + grain * 9.0 + b * 3.1) * core::f64::consts::PI).jsin();
        let k = tone[bi * 3 + seg as usize] * (0.85 + 0.25 * rings * figure);
        let c = mix(shade(base, k), dark, (1.0 - rings) * 0.18 * figure);
        if gap { (shade(c, 0.45), 0.1, 0.9) } else { (c, 0.6 + 0.2 * rings, rough + grain * 0.1) }
    })
}

fn siding(s: &TexInput, size: usize, seed: u32) -> Texture {
    let boards = or_num(s.boards, 8.0);
    let base = hex(&s.color);
    let grain_on = s.grain;
    let rough = s.rough.unwrap_or(0.55);
    let sf = seed as f64;
    let aspect = s.aspect.unwrap_or(1.0);
    paint(size, aspect, move |u, v| {
        let b = (v * boards).floor();
        let fv = v * boards - b;
        let n = fbm(u, v, 24.0, 3, sf);
        let grain = if grain_on { fbm2(u, v, 2.0, 48.0, 2, sf + 3.0) } else { 0.5 };
        if fv < 0.07 {
            return (shade(base, 0.55 + fv * 3.0), 0.05 + fv, 0.8);
        }
        (shade(base, 0.92 + n * 0.1 + (grain - 0.5) * 0.12), 0.3 + fv * 0.6, rough)
    })
}

fn shingles(s: &TexInput, size: usize, seed: u32) -> Texture {
    let rows = or_num(s.rows, 8.0);
    let tabs = or_num(s.tabs, 6.0);
    let base = hex(&s.color);
    let mut r = rng(seed);
    let tone: Vec<f64> = (0..(rows * tabs * 2.0) as usize).map(|_| 0.78 + r() * 0.4).collect();
    let sf = seed as f64;
    let aspect = s.aspect.unwrap_or(1.0);
    paint(size, aspect, move |u, v| {
        let row = (v * rows).floor();
        let fv = v * rows - row;
        let cu = u * tabs + (row % 2.0) * 0.5;
        let t = cu.floor();
        let fu = cu - t;
        let grit = fbm(u, v, 48.0, 3, sf) * 0.35 + (hash2((u * size as f64).floor(), (v * size as f64).floor(), sf) - 0.5) * 0.25;
        let idx = jmod(row * tabs * 2.0 + jmod(t, tabs * 2.0), tone.len() as f64) as usize;
        let k = tone[idx];
        if fu < 0.03 || fu > 0.97 {
            return (shade(base, 0.35), 0.05, 0.95);
        }
        if fv < 0.12 {
            return (shade(base, 0.45 + fv * 2.5), 0.1 + fv * 3.0, 0.95);
        }
        (shade(base, k * (0.85 + grit)), 0.55 + fv * 0.4 + grit * 0.2, 0.92)
    })
}

fn stone(s: &TexInput, size: usize, seed: u32) -> Texture {
    let base = hex(&s.color);
    let mortar = hex(s.mortar.as_deref().filter(|x| !x.is_empty()).unwrap_or("#a9a39a"));
    let mut r = rng(seed);
    let sf = seed as f64;
    let aspect = s.aspect.unwrap_or(1.0);
    if s.ashlar {
        let rows = or_num(s.rows, 5.0);
        let lens: Vec<Vec<f64>> = (0..rows as usize)
            .map(|_| {
                let mut a = Vec::new();
                let mut x = 0.0;
                while x < 1.0 {
                    let l = 0.18 + r() * 0.3;
                    a.push((x + l).min(1.0));
                    x += l;
                }
                if let Some(last) = a.last_mut() {
                    *last = 1.0;
                }
                a
            })
            .collect();
        let tone: Vec<f64> = (0..rows as usize * 8).map(|_| 0.8 + r() * 0.35).collect();
        return paint(size, aspect, move |u, v| {
            let rr = (v * rows).floor();
            let row = rr as usize;
            let fv = v * rows - rr;
            let ends = &lens[row];
            let mut i = 0usize;
            while i < ends.len() - 1 && u > ends[i] {
                i += 1;
            }
            let start = if i > 0 { ends[i - 1] } else { 0.0 };
            let du = (u - start).min(ends[i] - u) * rows;
            let n = fbm(u, v, 12.0, 5, sf);
            if fv < 0.05 || fv > 0.95 || du < 0.04 {
                return (shade(mortar, 0.85 + n * 0.2), 0.1, 0.95);
            }
            (shade(base, tone[row * 8 + (i % 8)] * (0.8 + n * 0.35)), 0.7 + n * 0.3, 0.8)
        });
    }
    let cells = or_num(s.cells, 7.0);
    let ci_n = cells as usize;
    let mut pts: Vec<[f64; 3]> = Vec::with_capacity(ci_n * ci_n);
    for j in 0..ci_n {
        for i in 0..ci_n {
            pts.push([(i as f64 + 0.15 + r() * 0.7) / cells, (j as f64 + 0.15 + r() * 0.7) / cells, 0.75 + r() * 0.4]);
        }
    }
    let joint = s.joint.unwrap_or(0.12);
    paint(size, aspect, move |u, v| {
        let mut d1 = 9.0;
        let mut d2 = 9.0;
        let mut k = 1.0;
        let ci = (u * cells).floor() as i64;
        let cj = (v * cells).floor() as i64;
        for j in (cj - 2)..=(cj + 2) {
            for i in (ci - 2)..=(ci + 2) {
                let pidx = jmod(j as f64, cells) as usize * ci_n + jmod(i as f64, cells) as usize;
                let p = pts[pidx];
                let dx = u - (p[0] + ((i as f64) / cells).floor());
                let dy = v - (p[1] + ((j as f64) / cells).floor());
                let d = crate::js::hypot2(dx, dy);
                if d < d1 {
                    d2 = d1;
                    d1 = d;
                    k = p[2];
                } else if d < d2 {
                    d2 = d;
                }
            }
        }
        let edge = (d2 - d1) * cells;
        let n = fbm(u, v, 10.0, 5, sf);
        if edge < joint {
            return (shade(mortar, 0.8 + n * 0.25), 0.05 + edge, 0.95);
        }
        (shade(base, k * (0.78 + n * 0.4)), 0.55 + (edge * 0.8).min(0.45) * (0.7 + n * 0.3), 0.85)
    })
}

fn tile(s: &TexInput, size: usize, seed: u32) -> Texture {
    let n0 = or_num(s.tiles, 4.0);
    let base = hex(&s.color);
    let grout = hex(s.grout.as_deref().filter(|x| !x.is_empty()).unwrap_or("#cfcac2"));
    let mut r = rng(seed);
    let tone: Vec<f64> = (0..(n0 * n0) as usize).map(|_| 0.9 + r() * 0.16).collect();
    let sf = seed as f64;
    let joint = s.joint.unwrap_or(0.04);
    let rough = s.rough.unwrap_or(0.25);
    let aspect = s.aspect.unwrap_or(1.0);
    paint(size, aspect, move |u, v| {
        let i = (u * n0).floor();
        let j = (v * n0).floor();
        let fu = u * n0 - i;
        let fv = v * n0 - j;
        let g = joint;
        let n = fbm(u, v, 20.0, 3, sf);
        if fu < g / 2.0 || fu > 1.0 - g / 2.0 || fv < g / 2.0 || fv > 1.0 - g / 2.0 {
            return (shade(grout, 0.9 + n * 0.15), 0.1, 0.95);
        }
        let idx = (j * n0 + i) as usize;
        (shade(base, tone[idx] * (0.95 + n * 0.08)), 0.8, rough)
    })
}

fn concrete(s: &TexInput, size: usize, seed: u32) -> Texture {
    let base = hex(&s.color);
    let sf = seed as f64;
    let ties = s.ties;
    let aspect = s.aspect.unwrap_or(1.0);
    paint(size, aspect, move |u, v| {
        let n = fbm(u, v, 4.0, 6, sf);
        let p = hash2((u * size as f64).floor(), (v * size as f64).floor(), sf + 1.0);
        let mut k = 0.86 + n * 0.26;
        let mut h = 0.5 + n * 0.3;
        if p > 0.993 {
            k *= 0.6;
            h = 0.2;
        }
        if ties {
            let du = jmod(u * 2.0, 1.0) - 0.5;
            let dv = jmod(v * 2.0, 1.0) - 0.5;
            if crate::js::hypot2(du, dv) < 0.025 {
                k *= 0.45;
                h = 0.05;
            }
        }
        (shade(base, k), h, 0.85)
    })
}

fn block(s: &TexInput, size: usize, seed: u32) -> Texture {
    let mut b = s.clone();
    b.cols = Some(or_num(s.cols, 2.0));
    b.rows = Some(or_num(s.rows, 4.0));
    b.joint = Some(s.joint.unwrap_or(0.05));
    b.mortar = Some(s.mortar.clone().filter(|x| !x.is_empty()).unwrap_or_else(|| "#9d9a94".to_string()));
    brick(&b, size, seed)
}

fn grass(s: &TexInput, size: usize, seed: u32) -> Texture {
    let base = hex(&s.color);
    let dry = hex(s.dry.as_deref().filter(|x| !x.is_empty()).unwrap_or("#9c9a55"));
    let sf = seed as f64;
    let aspect = s.aspect.unwrap_or(1.0);
    paint(size, aspect, move |u, v| {
        let blades = fbm2(u, v, 120.0, 32.0, 3, sf);
        let patch = fbm(u, v, 3.0, 4, sf + 5.0);
        let fine = hash2((u * size as f64).floor(), (v * size as f64).floor(), sf);
        let c = mix(base, dry, clamp01((patch - 0.55) * 2.5) * 0.6);
        (shade(c, 0.7 + blades * 0.45 + (fine - 0.5) * 0.18), blades, 0.95)
    })
}

fn stucco(s: &TexInput, size: usize, seed: u32) -> Texture {
    let base = hex(&s.color);
    let sf = seed as f64;
    let aspect = s.aspect.unwrap_or(1.0);
    paint(size, aspect, move |u, v| {
        let n = fbm(u, v, 24.0, 4, sf);
        let f = hash2((u * size as f64).floor(), (v * size as f64).floor(), sf + 2.0);
        (shade(base, 0.9 + n * 0.12 + (f - 0.5) * 0.08), n * 0.7 + f * 0.3, 0.92)
    })
}

fn seam(s: &TexInput, size: usize, seed: u32) -> Texture {
    let panels = or_num(s.panels, 4.0);
    let base = hex(&s.color);
    let sf = seed as f64;
    let aspect = s.aspect.unwrap_or(1.0);
    paint(size, aspect, move |u, v| {
        let fu = jmod(u * panels, 1.0);
        let n = fbm(u, v, 8.0, 3, sf);
        if fu < 0.03 {
            return (shade(base, 1.15), 1.0, 0.35);
        }
        if fu < 0.06 {
            return (shade(base, 0.7), 0.4, 0.4);
        }
        (shade(base, 0.95 + n * 0.08), 0.5, 0.4)
    })
}

fn gravel(s: &TexInput, size: usize, seed: u32) -> Texture {
    let mut g = s.clone();
    g.cells = Some(or_num(s.cells, 22.0));
    g.joint = Some(0.08);
    g.mortar = Some(s.mortar.clone().filter(|x| !x.is_empty()).unwrap_or_else(|| "#6f6a62".to_string()));
    stone(&g, size, seed)
}

/// `GENERATORS` keys.
pub const GENERATOR_NAMES: [&str; 12] =
    ["brick", "planks", "siding", "shingles", "stone", "tile", "concrete", "block", "grass", "stucco", "seam", "gravel"];

/// One material's texture. The seed comes from the spec (so two materials of one kind still differ).
pub fn make_texture(spec: &TexInput, size: usize) -> Result<Texture, &'static str> {
    let g: fn(&TexInput, usize, u32) -> Texture = match spec.kind.as_str() {
        "brick" => brick,
        "planks" => planks,
        "siding" => siding,
        "shingles" => shingles,
        "stone" => stone,
        "tile" => tile,
        "concrete" => concrete,
        "block" => block,
        "grass" => grass,
        "stucco" => stucco,
        "seam" => seam,
        "gravel" => gravel,
        _ => return Err("unknown texture kind"),
    };
    // square pixels on the tile's real shape: aspect = size[1] / size[0] (overrides any explicit aspect)
    let mut s = spec.clone();
    if let Some([sw, sh]) = spec.size {
        s.aspect = Some(sh / sw);
    }
    let px = (size as f64).trunc();
    let px = px.max(16.0).min(1024.0) as usize;
    Ok(g(&s, px, to_u32(spec.seed)))
}
