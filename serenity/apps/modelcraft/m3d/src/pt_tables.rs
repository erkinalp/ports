//! render/pt-tables.js — the directional-albedo tables the OpenPBR layering needs (0.7 RN.2; RENDER-SPEC § 5.1, § 6.7).
//! Made once by deterministic quadrature (Hammersley points, GGX visible-normal importance sampling), cached. Ported from
//! `modelcraft-v0.14.0/app/render/pt-tables.js`: N_SPEC / N_COND / N_FUZZ / Q, TABLE_LAYOUT (offsets and sizes),
//! TABLE_FLOATS, tables (the Float32Array words), lookup_spec, lookup_cond, lookup_cond_avg, lookup_fuzz.

use std::f64::consts::PI;
use std::sync::OnceLock;

use crate::js;
use crate::jsmath::JsMath;
use crate::pt_ggx::{charlie_d, charlie_v, fr_dielectric, ggx_lambda, sample_vndf};
use crate::pt_spec::MIN_ALPHA;

pub const N_SPEC: usize = 16;
pub const N_COND: usize = 32;
pub const N_FUZZ: usize = 32;
pub const Q: usize = 256;

pub const SPEC_OFFSET: usize = 0;
pub const SPEC_SIZE: usize = N_SPEC * N_SPEC * N_SPEC;
pub const COND_OFFSET: usize = SPEC_SIZE;
pub const COND_SIZE: usize = N_COND * N_COND;
pub const COND_AVG_OFFSET: usize = COND_OFFSET + COND_SIZE;
pub const COND_AVG_SIZE: usize = N_COND;
pub const FUZZ_OFFSET: usize = COND_AVG_OFFSET + COND_AVG_SIZE;
pub const FUZZ_SIZE: usize = N_FUZZ * N_FUZZ;
/// Floats in the `words` buffer.
pub const TABLE_FLOATS: usize = FUZZ_OFFSET + FUZZ_SIZE;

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

/// Radical inverse base 2 (Hammersley's second coordinate).
fn vdc(i: usize) -> f64 {
    let mut b = i as u32;
    let mut r = 0.0f64;
    let mut f = 0.5f64;
    while b != 0 {
        if b & 1 != 0 {
            r += f;
        }
        b >>= 1;
        f *= 0.5;
    }
    r
}

/// Grid points from 0 to 1, end points included.
fn axis(i: usize, n: usize) -> f64 {
    i as f64 / (n - 1) as f64
}
const ETA0: f64 = 1.0;
const ETA1: f64 = 3.0;

/// E of GGX dielectric reflection at grazing cosine mu, roughness and eta (None = conductor with F = 1).
fn spec_albedo(mu: f64, rough: f64, eta: Option<f64>) -> f64 {
    let a = jmax(MIN_ALPHA, rough * rough);
    let wo = [jmax(0.0, 1.0 - mu * mu).sqrt(), 0.0, jmax(1e-4, mu)];
    let g1o = 1.0 / (1.0 + ggx_lambda(wo[0], wo[1], wo[2], a, a));
    let mut s = 0.0f64;
    for i in 0..Q {
        let m = sample_vndf(wo, a, a, (i as f64 + 0.5) / Q as f64, vdc(i));
        let d = wo[0] * m[0] + wo[1] * m[1] + wo[2] * m[2];
        let wi = [2.0 * d * m[0] - wo[0], 2.0 * d * m[1] - wo[1], 2.0 * d * m[2] - wo[2]];
        if wi[2] <= 0.0 {
            continue;
        }
        let g2 = 1.0 / (1.0 + ggx_lambda(wo[0], wo[1], wo[2], a, a) + ggx_lambda(wi[0], wi[1], wi[2], a, a));
        let f = match eta {
            Some(e) => fr_dielectric(d, e),
            None => 1.0,
        };
        s += f * (g2 / g1o);
    }
    s / Q as f64
}

/// E of the fuzz lobe (Charlie sheen, F = 1).
fn fuzz_albedo(mu: f64, rough: f64) -> f64 {
    let nv = jmax(1e-4, mu);
    let sv = jmax(0.0, 1.0 - nv * nv).sqrt();
    let mut s = 0.0f64;
    for i in 0..Q {
        let u1 = (i as f64 + 0.5) / Q as f64;
        let u2 = vdc(i);
        let r = u1.sqrt();
        let ph = 2.0 * PI * u2;
        let wi = [r * ph.jcos(), r * ph.jsin(), jmax(0.0, 1.0 - u1).sqrt()];
        let hx = wi[0] + sv;
        let hy = wi[1];
        let hz = wi[2] + nv;
        let hl0 = js::hypot3(hx, hy, hz);
        let hl = if hl0 == 0.0 || hl0.is_nan() { 1.0 } else { hl0 };
        s += PI * charlie_d(hz / hl, rough) * charlie_v(wi[2], nv);
    }
    s / Q as f64
}

/// The table words (cached): spec 16³, cond 32², condAvg 32, fuzz 32².
pub fn tables() -> &'static [f32] {
    static CACHE: OnceLock<Vec<f32>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let mut words = vec![0.0f32; TABLE_FLOATS];
        for k in 0..N_SPEC {
            for j in 0..N_SPEC {
                for i in 0..N_SPEC {
                    let eta = ETA0 + (ETA1 - ETA0) * axis(k, N_SPEC);
                    words[SPEC_OFFSET + (k * N_SPEC + j) * N_SPEC + i] = spec_albedo(axis(i, N_SPEC), axis(j, N_SPEC), Some(eta)) as f32;
                }
            }
        }
        for j in 0..N_COND {
            let mut avg = 0.0f64;
            for i in 0..N_COND {
                let mu = axis(i, N_COND);
                let e = spec_albedo(mu, axis(j, N_COND), None);
                words[COND_OFFSET + j * N_COND + i] = e as f32;
                avg += (2.0 * e * mu * if i == 0 || i == N_COND - 1 { 0.5 } else { 1.0 }) / (N_COND - 1) as f64;
            }
            words[COND_AVG_OFFSET + j] = avg as f32;
        }
        for j in 0..N_FUZZ {
            for i in 0..N_FUZZ {
                words[FUZZ_OFFSET + j * N_FUZZ + i] = jmin(1.0, fuzz_albedo(axis(i, N_FUZZ), axis(j, N_FUZZ))) as f32;
            }
        }
        words
    })
}

/// Linear interpolation on an axis of n grid points from lo to hi: the two indices and the weight.
fn cell(x: f64, n: usize, lo: f64, hi: f64) -> (usize, usize, f64) {
    let f = jmin((n - 1) as f64, jmax(0.0, ((x - lo) / (hi - lo)) * (n - 1) as f64));
    let i0 = f.floor() as i64;
    let i0 = i0.clamp(0, n as i64 - 1) as usize;
    let i1 = (i0 + 1).min(n - 1);
    (i0, i1, f - f.floor())
}

/// The directional albedo of GGX dielectric reflection (16 × 16 × 16, eta 1..3), trilinear.
pub fn lookup_spec(words: &[f32], mu: f64, rough: f64, eta: f64) -> f64 {
    let w = words;
    let o = SPEC_OFFSET;
    let n = N_SPEC;
    let (a0, a1, ta) = cell(mu, n, 0.0, 1.0);
    let (b0, b1, tb) = cell(rough, n, 0.0, 1.0);
    let (c0, c1, tc) = cell(eta, n, ETA0, ETA1);
    let at = |i: usize, j: usize, k: usize| w[o + (k * n + j) * n + i] as f64;
    let l =
        |k: usize| (at(a0, b0, k) * (1.0 - ta) + at(a1, b0, k) * ta) * (1.0 - tb) + (at(a0, b1, k) * (1.0 - ta) + at(a1, b1, k) * ta) * tb;
    l(c0) * (1.0 - tc) + l(c1) * tc
}
fn lookup2(words: &[f32], off: usize, n: usize, mu: f64, rough: f64) -> f64 {
    let (a0, a1, ta) = cell(mu, n, 0.0, 1.0);
    let (b0, b1, tb) = cell(rough, n, 0.0, 1.0);
    let at = |i: usize, j: usize| words[off + j * n + i] as f64;
    (at(a0, b0) * (1.0 - ta) + at(a1, b0) * ta) * (1.0 - tb) + (at(a0, b1) * (1.0 - ta) + at(a1, b1) * ta) * tb
}
/// The directional albedo of a GGX conductor with F = 1 (32 × 32), bilinear.
pub fn lookup_cond(words: &[f32], mu: f64, rough: f64) -> f64 {
    lookup2(words, COND_OFFSET, N_COND, mu, rough)
}
/// The directional albedo of the fuzz lobe (32 × 32), bilinear.
pub fn lookup_fuzz(words: &[f32], mu: f64, rough: f64) -> f64 {
    lookup2(words, FUZZ_OFFSET, N_FUZZ, mu, rough)
}
/// The conductor's cosine-weighted hemispherical average (32), linear.
pub fn lookup_cond_avg(words: &[f32], rough: f64) -> f64 {
    let (b0, b1, tb) = cell(rough, N_COND, 0.0, 1.0);
    words[COND_AVG_OFFSET + b0] as f64 * (1.0 - tb) + words[COND_AVG_OFFSET + b1] as f64 * tb
}
