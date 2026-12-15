//! nurbs/analysis.js — cc-nurbs (0.8 SU.747b): the quality views. This first part ports the zebra reflection stripes
//! (`zebraValue`, `zebra`) and `ranges`; `maps`, `comb`, `isoLines` and `deviation` need curve/surface and are open.

use crate::nurbs_vec as v;

/// The continuous stripe phase in [0, 1) of the reflection of `view` about `n`.
pub fn zebra_value(n: [f64; 3], view: [f64; 3], axis: [f64; 3], stripes: f64) -> f64 {
    let d = v::dot(&view, &n);
    let r = v::sub(&view, &v::mul(&n, 2.0 * d));
    let a = v::norm(&axis);
    let x = v::perp([a[0], a[1], a[2]]);
    let y = v::cross([a[0], a[1], a[2]], x);
    let ang = v::dot(&r, &y).atan2(v::dot(&r, &x));
    let ph = ((ang / (2.0 * core::f64::consts::PI)) * stripes) % 1.0;
    if ph < 0.0 { ph + 1.0 } else { ph }
}

/// 0 | 1: the striped environment seen in the reflection.
pub fn zebra(n: [f64; 3], view: [f64; 3], axis: [f64; 3], stripes: f64) -> i32 {
    if zebra_value(n, view, axis, stripes) < 0.5 { 0 } else { 1 }
}

/// `ranges(values)`: min and max of the finite values (0, 0 when none).
pub fn ranges(values: &[f64]) -> (f64, f64) {
    let mut min = f64::INFINITY;
    let mut max = f64::NEG_INFINITY;
    for &x in values {
        if x.is_finite() {
            if x < min {
                min = x;
            }
            if x > max {
                max = x;
            }
        }
    }
    if min == f64::INFINITY { (0.0, 0.0) } else { (min, max) }
}
