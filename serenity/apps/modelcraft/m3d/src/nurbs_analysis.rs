//! nurbs/analysis.js — cc-nurbs (0.8 SU.747b): the quality views. This first part ports the zebra reflection stripes
//! (`zebraValue`, `zebra`) and `ranges`; `maps`, `comb`, `isoLines` and `deviation` need curve/surface and are open.

use crate::nurbs_curve as c;
use crate::nurbs_surface as s;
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

/// `maps(s, {tol, maxPerSpan})`: the tessellation with per-vertex K, H, kmax (largest |principal curvature|) and ranges.
pub struct Maps {
    pub tess: s::Tess,
    pub kmax: Vec<f64>,
    pub range_k: (f64, f64),
    pub range_h: (f64, f64),
    pub range_kmax: (f64, f64),
}

pub fn maps(surf: &s::Surface, tol: f64, max_per_span: usize) -> Maps {
    let t = s::tessellate(surf, tol, max_per_span, true);
    let h = t.h.clone().unwrap_or_default();
    let k = t.k.clone().unwrap_or_default();
    let mut kmax = Vec::with_capacity(k.len());
    for i in 0..k.len() {
        let hh = h[i];
        let kk = k[i];
        let d = (hh * hh - kk).max(0.0).sqrt();
        kmax.push((hh + d).abs().max((hh - d).abs()));
    }
    let range_k = ranges(&k);
    let range_h = ranges(&h);
    let range_kmax = ranges(&kmax);
    Maps { tess: t, kmax, range_k, range_h, range_kmax }
}

/// `comb(c, {samples, scale})`: the curvature comb; q = p − scale·κN.
pub struct Comb {
    pub teeth: Vec<(f64, [f64; 3], [f64; 3], f64)>,
    pub max: f64,
}

pub fn comb(c: &c::Curve, samples: usize, scale: f64) -> Comb {
    let (a, b) = c::domain(c);
    let mut teeth = Vec::new();
    let mut max = 0.0_f64;
    for i in 0..=samples {
        let u = a + (b - a) * i as f64 / samples as f64;
        let p = c::point(c, u);
        let kv = c::curvature_vector(c, u);
        let k = v::len(&kv);
        let qv = v::sub(&p, &v::mul(&kv, scale));
        teeth.push((u, p, [qv[0], qv[1], qv[2]], k));
        if k > max {
            max = k;
        }
    }
    Comb { teeth, max }
}

/// `isoLines(s, {u, v})`: exact iso-curves evenly spaced in parameter each way.
pub fn iso_lines(surf: &s::Surface, nu: usize, nv: usize) -> (Vec<c::Curve>, Vec<c::Curve>) {
    let (ua, ub) = s::domain_u(surf);
    let (va, vb) = s::domain_v(surf);
    let us = (0..=nu).map(|i| s::iso_curve(surf, 'u', ua + (ub - ua) * i as f64 / nu as f64)).collect();
    let vs = (0..=nv).map(|j| s::iso_curve(surf, 'v', va + (vb - va) * j as f64 / nv as f64)).collect();
    (us, vs)
}

/// `deviation(s, points)`: closest-point distances of the points to the surface.
pub struct Deviation {
    pub max: f64,
    pub mean: f64,
    pub rms: f64,
    pub at: usize,
    pub d: Vec<f64>,
}

pub fn deviation(surf: &s::Surface, points: &[[f64; 3]]) -> Deviation {
    let mut d = Vec::with_capacity(points.len());
    let mut max = 0.0_f64;
    let mut sum = 0.0;
    let mut sq = 0.0;
    let mut at = 0usize;
    for (i, p) in points.iter().enumerate() {
        let (_, _, _, dist) = s::closest_point(surf, *p, None);
        d.push(dist);
        sum += dist;
        sq += dist * dist;
        if dist > max {
            max = dist;
            at = i;
        }
    }
    let n = points.len().max(1) as f64;
    Deviation { max, mean: sum / n, rms: (sq / n).sqrt(), at, d }
}
