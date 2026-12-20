//! exr/util.js (the half-float part): IEEE 754 binary16 ↔ number (round to nearest even, overflow → ±Inf), with the
//! 65,536-entry half → float table built on first use. The rest of util.js (the ExrError class, size limits and the
//! bounds-checked reader) belongs to the EXR reader and is still to come.

use std::sync::OnceLock;

fn half_of(h: u32) -> f32 {
    let s = if h & 0x8000 != 0 { -1.0f64 } else { 1.0 };
    let e = (h >> 10) & 0x1f;
    let m = h & 0x3ff;
    let v: f64 = if e == 0 {
        s * m as f64 * 2.0_f64.powi(-24)
    } else if e == 31 {
        if m != 0 { f64::NAN } else { s * f64::INFINITY }
    } else {
        s * (1.0 + m as f64 / 1024.0) * 2.0_f64.powi(e as i32 - 15)
    };
    v as f32
}

/// The binary16 → number table (Float32Array(65536)), built on first use.
pub fn half_table() -> &'static [f32] {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    T.get_or_init(|| (0..65536u32).map(half_of).collect())
}

/// `halfToFloat(h)`: the number a binary16 bit pattern names.
pub fn half_to_float(h: u16) -> f32 {
    half_table()[(h & 0xffff) as usize]
}

/// `floatToHalf(f)`: the binary16 bit pattern of a number (f32 rounded first, then round to nearest even).
pub fn float_to_half(f: f64) -> u16 {
    let x = (f as f32).to_bits();
    let sign = (x >> 16) & 0x8000;
    let e = ((x >> 23) & 0xff) as i32;
    let mut m = x & 0x7fffff;
    if e == 0xff {
        return (sign | 0x7c00 | if m != 0 { 0x200 | (m >> 13) } else { 0 }) as u16; // Inf, NaN (kept a NaN)
    }
    let mut he = e - 127 + 15;
    if he >= 31 {
        return (sign | 0x7c00) as u16; // overflow → Inf
    }
    if he <= 0 {
        // subnormal half (or zero)
        if he < -10 {
            return sign as u16;
        }
        m |= 0x800000;
        let shift = (14 - he) as u32;
        let mut hm = m >> shift;
        let rem = m & ((1u32 << shift) - 1);
        let half = 1u32 << (shift - 1);
        if rem > half || (rem == half && (hm & 1) != 0) {
            hm += 1;
        }
        return (sign | hm) as u16;
    }
    let mut hm = m >> 13;
    let rem = m & 0x1fff;
    if rem > 0x1000 || (rem == 0x1000 && (hm & 1) != 0) {
        hm += 1;
        if hm == 0x400 {
            hm = 0;
            he += 1;
            if he >= 31 {
                return (sign | 0x7c00) as u16;
            }
        }
    }
    (sign | ((he as u32) << 10) | hm) as u16
}
