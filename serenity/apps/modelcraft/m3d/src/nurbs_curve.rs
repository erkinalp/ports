//! nurbs/curve.js — cc-nurbs (0.8 SU.747b): 3-D NURBS curves, plain data `{deg, knots, cvs, w}`. This first part
//! ports cleanCurve, domain, isRational, hcvs, fromH, point (A4.1), derivs (A3.2/A4.2), tangent, curvature,
//! curvatureVector, torsion and line; knot insertion, elevation/reduction, closestParam, arc/circle and tessellation are
//! open. Ported from `modelcraft-v0.14.0/app/nurbs/curve.js`.

use crate::nurbs_basis::{basis_funs, binomial, ders_basis_funs, find_span, knot_problem};
use crate::nurbs_vec as v;

pub const MAX_DEG: usize = 15;
pub const MAX_CVS: usize = 100000;

#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub deg: usize,
    pub knots: Vec<f64>,
    pub cvs: Vec<[f64; 3]>,
    pub w: Option<Vec<f64>>,
}

/// `cleanCurve(x, {maxCvs, maxDeg})`: an untrusted curve checked, or the `nurbs.err.*` code.
pub fn clean_curve(
    deg: i64,
    knots: &[f64],
    cvs: &[[f64; 3]],
    w: Option<&[f64]>,
    max_cvs: usize,
    max_deg: usize,
) -> Result<Curve, &'static str> {
    if !(1..=max_deg as i64).contains(&deg) {
        return Err("nurbs.err.degree");
    }
    let deg = deg as usize;
    if cvs.len() < deg + 1 {
        return Err("nurbs.err.cv_count");
    }
    if cvs.len() > max_cvs {
        return Err("nurbs.err.too_many");
    }
    if cvs.iter().any(|p| p.iter().any(|x| !x.is_finite())) {
        return Err("nurbs.err.cv_value");
    }
    if let Some(kp) = knot_problem(knots, deg, cvs.len()) {
        return Err(kp);
    }
    let weights = if let Some(w) = w {
        if w.len() != cvs.len() {
            return Err("nurbs.err.weights");
        }
        if w.iter().any(|x| !x.is_finite() || *x <= 0.0) {
            return Err("nurbs.err.weights");
        }
        if w.iter().all(|x| *x == 1.0) { None } else { Some(w.to_vec()) }
    } else {
        None
    };
    Ok(Curve { deg, knots: knots.to_vec(), cvs: cvs.to_vec(), w: weights })
}

/// `domain(c)`.
pub fn domain(c: &Curve) -> (f64, f64) {
    (c.knots[c.deg], c.knots[c.cvs.len()])
}
pub fn is_rational(c: &Curve) -> bool {
    c.w.is_some()
}
/// `hcvs(c)`: homogeneous [wx, wy, wz, w].
pub fn hcvs(c: &Curve) -> Vec<[f64; 4]> {
    c.cvs
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let w = c.w.as_ref().and_then(|w| w.get(i)).copied().unwrap_or(1.0);
            [p[0] * w, p[1] * w, p[2] * w, w]
        })
        .collect()
}

/// `fromH(deg, knots, Pw)`: a curve from homogeneous control points.
pub fn from_h(deg: usize, knots: &[f64], pw: &[[f64; 4]]) -> Curve {
    let rational = pw.iter().any(|q| (q[3] - 1.0).abs() > 1e-14);
    Curve {
        deg,
        knots: knots.to_vec(),
        cvs: pw.iter().map(|q| [q[0] / q[3], q[1] / q[3], q[2] / q[3]]).collect(),
        w: if rational { Some(pw.iter().map(|q| q[3]).collect()) } else { None },
    }
}

fn clamp_u(c: &Curve, u: f64) -> f64 {
    let (a, b) = domain(c);
    if u < a {
        a
    } else if u > b {
        b
    } else {
        u
    }
}

/// A4.1 `point(c, u)`.
pub fn point(c: &Curve, u: f64) -> [f64; 3] {
    let u = clamp_u(c, u);
    let n = c.cvs.len() - 1;
    let p = c.deg;
    let k = find_span(n, p, u, &c.knots);
    let nb = basis_funs(k, u, p, &c.knots);
    let (mut x, mut y, mut z, mut w) = (0.0, 0.0, 0.0, 0.0);
    for j in 0..=p {
        let i = k - p + j;
        let q = c.cvs[i];
        let wi = c.w.as_ref().and_then(|w| w.get(i)).copied().unwrap_or(1.0);
        let f = nb[j] * wi;
        x += f * q[0];
        y += f * q[1];
        z += f * q[2];
        w += f;
    }
    [x / w, y / w, z / w]
}

/// A3.2/A4.2 `derivs(c, u, d)`: [C, C', …, C^(d)] (zero above the degree for a polynomial).
pub fn derivs(c: &Curve, u: f64, d: usize) -> Vec<[f64; 3]> {
    let u = clamp_u(c, u);
    let n = c.cvs.len() - 1;
    let p = c.deg;
    let k = find_span(n, p, u, &c.knots);
    let du = d.min(p);
    let nd = ders_basis_funs(k, u, p, du, &c.knots);
    let mut a: Vec<[f64; 3]> = Vec::new();
    let mut w: Vec<f64> = Vec::new();
    for r in 0..=d {
        let (mut x, mut y, mut z, mut ww) = (0.0, 0.0, 0.0, 0.0);
        if r <= du {
            for j in 0..=p {
                let i = k - p + j;
                let q = c.cvs[i];
                let wi = c.w.as_ref().and_then(|w| w.get(i)).copied().unwrap_or(1.0);
                let f = nd[r][j] * wi;
                x += f * q[0];
                y += f * q[1];
                z += f * q[2];
                ww += f;
            }
        }
        a.push([x, y, z]);
        w.push(ww);
    }
    let mut ck: Vec<[f64; 3]> = Vec::new();
    for r in 0..=d {
        let mut q = a[r];
        for i in 1..=r {
            let f = binomial(r, i as i64) * w[i];
            let prev = ck[r - i];
            q = [q[0] - f * prev[0], q[1] - f * prev[1], q[2] - f * prev[2]];
        }
        let inv = 1.0 / w[0];
        ck.push([q[0] * inv, q[1] * inv, q[2] * inv]);
    }
    ck
}

pub fn tangent(c: &Curve, u: f64) -> [f64; 3] {
    let d = derivs(c, u, 1);
    let q = v::norm(&d[1]);
    [q[0], q[1], q[2]]
}

pub fn curvature(c: &Curve, u: f64) -> f64 {
    let d = derivs(c, u, 2);
    let (d1, d2) = (d[1], d[2]);
    let l = v::len(&d1);
    if l < 1e-300 {
        return 0.0;
    }
    let cr = v::cross(d1, d2);
    v::len(&cr) / (l * l * l)
}

/// κN: the curvature vector (points to the centre of curvature, length = curvature).
pub fn curvature_vector(c: &Curve, u: f64) -> [f64; 3] {
    let d = derivs(c, u, 2);
    let (d1, d2) = (d[1], d[2]);
    let l2 = v::dot(&d1, &d1);
    if l2 < 1e-300 {
        return [0.0, 0.0, 0.0];
    }
    let t = v::mul(&d1, 1.0 / l2.sqrt());
    let q = v::sub(&d2, &v::mul(&t, v::dot(&d2, &t)));
    let q = v::mul(&q, 1.0 / l2);
    [q[0], q[1], q[2]]
}

pub fn torsion(c: &Curve, u: f64) -> f64 {
    let d = derivs(c, u, 3);
    let (d1, d2, d3) = (d[1], d[2], d[3]);
    let x = v::cross(d1, d2);
    let l = v::dot(&x, &x);
    if l < 1e-300 {
        return 0.0;
    }
    // x · d3 / |x|²
    v::dot(&x, &d3) / l
}

/// `line(a, b)`.
pub fn line(a: [f64; 3], b: [f64; 3]) -> Curve {
    Curve { deg: 1, knots: vec![0.0, 0.0, 1.0, 1.0], cvs: vec![a, b], w: None }
}
