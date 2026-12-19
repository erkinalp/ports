//! `geom-vec.js` — the array-vector one-liners every app typed again (MarkupCraft 0.11 PERF.74). Pure functions.
//!
//! 3D, `[x, y, z]`: dot3 sub3 add3 cross3 len3 dist3 scale3 lerp3 unit3 (a zero vector stays [0, 0, 0]).
//! 2D, `[x, y]`:     dot2 sub2 add2 cross2 len2 dist2 scale2 mid2 unit2.
//! 2D affine:        affine_mul(a, b) — PDF-style [a b c d e f] matrices: the matrix that applies b first, then a.

pub type P2 = [f64; 2];
pub type P3 = [f64; 3];

pub fn dot3(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn sub3(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn add3(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn cross3(a: P3, b: P3) -> P3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn hypot3(a: f64, b: f64, c: f64) -> f64 {
    a.hypot(b).hypot(c)
}
pub fn len3(a: P3) -> f64 {
    hypot3(a[0], a[1], a[2])
}
pub fn dist3(a: P3, b: P3) -> f64 {
    hypot3(a[0] - b[0], a[1] - b[1], a[2] - b[2])
}
pub fn scale3(a: P3, s: f64) -> P3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn lerp3(a: P3, b: P3, t: f64) -> P3 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// a / |a|; a zero vector is divided by 1 (so `[0, 0, 0]` stays `[0, 0, 0]`), as the copies did.
pub fn unit3(a: P3) -> P3 {
    let l = len3(a);
    let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}

pub fn dot2(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
pub fn sub2(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}
pub fn add2(a: P2, b: P2) -> P2 {
    [a[0] + b[0], a[1] + b[1]]
}
pub fn cross2(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
pub fn len2(a: P2) -> f64 {
    a[0].hypot(a[1])
}
pub fn dist2(a: P2, b: P2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
pub fn scale2(a: P2, s: f64) -> P2 {
    [a[0] * s, a[1] * s]
}
pub fn mid2(a: P2, b: P2) -> P2 {
    [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]
}
/// a / |a|; a zero (or NaN) vector gives `[1, 0]`, as the copies did.
pub fn unit2(v: P2) -> P2 {
    let l = len2(v);
    if l > 0.0 { [v[0] / l, v[1] / l] } else { [1.0, 0.0] }
}

/// The 2D affine product of `[a b c d e f]` matrices (a point goes through b first, then a).
pub fn affine_mul(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}
