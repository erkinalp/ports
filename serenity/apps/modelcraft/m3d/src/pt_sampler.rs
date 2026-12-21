//! render/pt-sampler.js — the blue-noise mask and the per-sample random numbers (0.7 RN.1; RENDER-SPEC § 4). No DOM; only
//! pt-spec (hash4, alpha_for, u32_to_unit, DIMS.BN_LIMIT). Ported from `modelcraft-v0.14.0/app/render/pt-sampler.js`:
//! BN_SIZE, blue_noise (void-and-cluster rank of a toroidal Gaussian kernel, seed 1 + c·7919 for the four channels, cached),
//! and sample (d < BN_LIMIT: additive recurrence rotated by blue noise in 32-bit fixed point; else a PCG hash).

use std::sync::OnceLock;

use crate::pt_spec::{DIMS, alpha_for, hash4, u32_to_unit};

pub const BN_SIZE: usize = 64;
const N: usize = BN_SIZE * BN_SIZE;
/// DIMS.BN_LIMIT (45) — the highest blue-noise dimension + 1.
fn bn_limit() -> i64 {
    DIMS.iter().find(|(k, _)| *k == "BN_LIMIT").map(|(_, v)| *v).unwrap_or(45)
}

/// The 32-bit fixed-point PRNG the void-and-cluster ranks start from.
struct Rng {
    a: u32,
}
impl Rng {
    fn new(seed: u32) -> Rng {
        Rng { a: seed }
    }
    fn next(&mut self) -> f64 {
        self.a = self.a.wrapping_add(0x6d2b79f5);
        let mut t = self.a;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }
}

fn add(energy: &mut [f64], kernel: &[f64], i: usize, sgn: f64) {
    let s = BN_SIZE as i64;
    let ix = (i % BN_SIZE) as i64;
    let iy = (i / BN_SIZE) as i64;
    for y in 0..BN_SIZE as i64 {
        let ky = (((y - iy + s) % s) as usize) * BN_SIZE;
        let row = (y as usize) * BN_SIZE;
        for x in 0..BN_SIZE as i64 {
            energy[row + x as usize] += sgn * kernel[ky + (((x - ix + s) % s) as usize)];
        }
    }
}

/// One channel's ranks 0 … N−1.
fn void_and_cluster(seed: u32, kernel: &[f64]) -> Vec<i32> {
    let mut bits = vec![0u8; N];
    let mut energy = vec![0.0f64; N];
    let mut rank = vec![0i32; N];
    let mut r = Rng::new(seed);
    let tightest = |bits: &[u8], energy: &[f64]| -> i64 {
        let mut b: i64 = -1;
        let mut e = f64::NEG_INFINITY;
        for i in 0..N {
            if bits[i] != 0 && energy[i] > e {
                e = energy[i];
                b = i as i64;
            }
        }
        b
    };
    let largest_void = |bits: &[u8], energy: &[f64]| -> i64 {
        let mut b: i64 = -1;
        let mut e = f64::INFINITY;
        for i in 0..N {
            if bits[i] == 0 && energy[i] < e {
                e = energy[i];
                b = i as i64;
            }
        }
        b
    };
    // initial pattern: ~10% ones
    let ones0 = crate::js::round(N as f64 * 0.1) as i32;
    let mut placed = 0i32;
    while placed < ones0 {
        let i = (r.next() * N as f64).floor() as usize;
        if bits[i] == 0 {
            bits[i] = 1;
            add(&mut energy, kernel, i, 1.0);
            placed += 1;
        }
    }
    for _guard in 0..N {
        let c = tightest(&bits, &energy);
        bits[c as usize] = 0;
        add(&mut energy, kernel, c as usize, -1.0);
        let v = largest_void(&bits, &energy);
        if v == c {
            bits[c as usize] = 1;
            add(&mut energy, kernel, c as usize, 1.0);
            break;
        }
        bits[v as usize] = 1;
        add(&mut energy, kernel, v as usize, 1.0);
    }
    let proto = bits.clone();
    let proto_e = energy.clone();
    // phase 1: rank the prototype's ones by removing clusters
    let mut ones = ones0;
    while ones > 0 {
        let c = tightest(&bits, &energy);
        bits[c as usize] = 0;
        add(&mut energy, kernel, c as usize, -1.0);
        ones -= 1;
        rank[c as usize] = ones;
    }
    // phases 2–3: from the prototype, fill voids
    bits = proto;
    energy = proto_e;
    ones = ones0;
    while ones < N as i32 {
        let v = largest_void(&bits, &energy);
        bits[v as usize] = 1;
        add(&mut energy, kernel, v as usize, 1.0);
        rank[v as usize] = ones;
        ones += 1;
    }
    rank
}

/// The 64 × 64 × 4 blue-noise mask (cached).
pub fn blue_noise() -> &'static [u8] {
    static MASK: OnceLock<Vec<u8>> = OnceLock::new();
    MASK.get_or_init(|| {
        let s = BN_SIZE as f64;
        let s2 = 2.0 * 1.5 * 1.5;
        let mut kernel = vec![0.0f64; N];
        for y in 0..BN_SIZE {
            for x in 0..BN_SIZE {
                let dx = x.min(BN_SIZE - x) as f64;
                let dy = y.min(BN_SIZE - y) as f64;
                kernel[y * BN_SIZE + x] = libm::exp(-(dx * dx + dy * dy) / s2);
            }
        }
        let _ = s;
        let mut out = vec![0u8; N * 4];
        for c in 0..4usize {
            let rank = void_and_cluster(1 + (c as u32) * 7919, &kernel);
            for i in 0..N {
                out[i * 4 + c] = ((rank[i] as i64 * 256) / N as i64) as u8;
            }
        }
        out
    })
}

/// The sample for pixel (px, py), sample index s, dimension d.
pub fn sample(mask: &[u8], px: i64, py: i64, s: i64, d: i64) -> f64 {
    if d < bn_limit() {
        let q = d >> 2;
        let ox = (13 * q) & 63;
        let oy = (29 * q) & 63;
        let idx = (((((py + oy) & 63) * 64) + ((px + ox) & 63)) << 2) + (d & 3);
        let bn = mask[idx as usize] as u32;
        let off = (bn << 24) | (hash4(px as u32, py as u32, d as u32, 0x5bd1e995) & 0xffffff);
        return u32_to_unit((s as u32).wrapping_mul(alpha_for(d)).wrapping_add(off));
    }
    u32_to_unit(hash4(px as u32, py as u32, s as u32, d as u32))
}
