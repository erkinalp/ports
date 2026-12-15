//! nurbs/curve.js — cc-nurbs (0.8 SU.747b): 3-D NURBS curves, plain data `{deg, knots, cvs, w}`. This first part
//! ports cleanCurve, domain, isRational, hcvs, fromH, point (A4.1), derivs (A3.2/A4.2), tangent, curvature,
//! curvatureVector, torsion and line; knot insertion, elevation/reduction, closestParam, arc/circle and tessellation are
//! open. Ported from `modelcraft-v0.14.0/app/nurbs/curve.js`.

use crate::nurbs_basis::{basis_funs, binomial, ders_basis_funs, distinct_knots, find_span, knot_problem, multiplicity};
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

fn no_copy(c: &Curve) -> Curve {
    Curve { deg: c.deg, knots: c.knots.clone(), cvs: c.cvs.clone(), w: c.w.clone() }
}

/// A5.1 `insertKnot(c, u, r)`: a new curve with `r` more copies of u; the shape does not change.
pub fn insert_knot(c: &Curve, u: f64, r: usize) -> Result<Curve, &'static str> {
    let p = c.deg;
    let n = c.cvs.len() - 1;
    let (a, b) = domain(c);
    if !(u > a + 1e-12 * (b - a) && u < b - 1e-12 * (b - a)) {
        return Err("nurbs.err.knot_outside");
    }
    let s = multiplicity(&c.knots, u, crate::nurbs_basis::KTOL);
    if r == 0 {
        return Ok(no_copy(c));
    }
    if r + s > p {
        return Err("nurbs.err.knot_mult");
    }
    let k = find_span(n, p, u, &c.knots);
    let pw = hcvs(c);
    let mp = n + p + 1;
    let nq = n + r;
    let mut uq = vec![0.0; mp + r + 1];
    let mut qw = vec![[0.0; 4]; nq + 1];
    for i in 0..=k {
        uq[i] = c.knots[i];
    }
    for i in 1..=r {
        uq[k + i] = u;
    }
    for i in k + 1..=mp {
        uq[i + r] = c.knots[i];
    }
    for i in 0..=k - p {
        qw[i] = pw[i];
    }
    for i in k - s..=n {
        qw[i + r] = pw[i];
    }
    let mut rw: Vec<[f64; 4]> = (0..=p - s).map(|i| pw[k - p + i]).collect();
    let mut l = 0usize;
    for j in 1..=r {
        l = k - p + j;
        for i in 0..=p - j - s {
            let al = (u - c.knots[l + i]) / (c.knots[i + k + 1] - c.knots[l + i]);
            let a1 = rw[i + 1];
            let b1 = rw[i];
            rw[i] = [
                a1[0] * al + b1[0] * (1.0 - al),
                a1[1] * al + b1[1] * (1.0 - al),
                a1[2] * al + b1[2] * (1.0 - al),
                a1[3] * al + b1[3] * (1.0 - al),
            ];
        }
        qw[l] = rw[0];
        qw[k + r - j - s] = rw[p - j - s];
    }
    for i in l + 1..k - s {
        qw[i] = rw[i - l];
    }
    Ok(from_h(p, &uq, &qw))
}

/// `refine(c, X)`.
pub fn refine(c: &Curve, xs: &[f64]) -> Result<Curve, &'static str> {
    let mut out = no_copy(c);
    for &u in xs {
        out = insert_knot(&out, u, 1)?;
    }
    Ok(out)
}

/// `split(c, u)` → (left, right).
pub fn split(c: &Curve, u: f64) -> Result<(Curve, Curve), &'static str> {
    let (a, b) = domain(c);
    if !(u > a + 1e-12 * (b - a) && u < b - 1e-12 * (b - a)) {
        return Err("nurbs.err.knot_outside");
    }
    let p = c.deg;
    let s = multiplicity(&c.knots, u, crate::nurbs_basis::KTOL);
    let full = if s < p { insert_knot(c, u, p - s)? } else { no_copy(c) };
    let pw = hcvs(&full);
    let uu = &full.knots;
    let mut k = 0usize;
    for (i, x) in uu.iter().enumerate() {
        if (x - u).abs() <= 1e-12 * (b - a) {
            k = i;
            break;
        }
    }
    let mut lk: Vec<f64> = uu[..k + p].to_vec();
    lk.push(u);
    let mut rk: Vec<f64> = vec![u];
    rk.extend_from_slice(&uu[k..]);
    let left = from_h(p, &lk, &pw[..k]);
    let right = from_h(p, &rk, &pw[k - 1..]);
    Ok((left, right))
}

/// `segment(c, a, b)`.
pub fn segment(c: &Curve, a: f64, b: f64) -> Result<Curve, &'static str> {
    let (ca, cb) = domain(c);
    let eps = 1e-12 * (cb - ca);
    let mut out = no_copy(c);
    if b < cb - eps {
        out = split(&out, b)?.0;
    }
    if a > ca + eps {
        out = split(&out, a)?.1;
    }
    Ok(out)
}

/// `reverse(c)`.
pub fn reverse(c: &Curve) -> Curve {
    let (a, b) = domain(c);
    let mut knots: Vec<f64> = c.knots.iter().map(|x| a + b - x).collect();
    knots.reverse();
    let mut cvs = c.cvs.clone();
    cvs.reverse();
    let w = c.w.as_ref().map(|w| {
        let mut q = w.clone();
        q.reverse();
        q
    });
    Curve { deg: c.deg, knots, cvs, w }
}

/// `reparam(c, a, b)`: the same curve on [a, b].
pub fn reparam(c: &Curve, a: f64, b: f64) -> Curve {
    let (ca, cb) = domain(c);
    let f = (b - a) / (cb - ca);
    let mut knots: Vec<f64> = c.knots.iter().map(|x| a + (x - ca) * f).collect();
    for i in 0..=c.deg {
        knots[i] = a;
        let len = knots.len();
        knots[len - 1 - i] = b;
    }
    Curve { deg: c.deg, knots, cvs: c.cvs.clone(), w: c.w.clone() }
}

/// `transform(c, m)`: the control points moved by a 4×4 affine matrix.
pub fn transform(c: &Curve, m: &[f64; 16]) -> Curve {
    Curve { deg: c.deg, knots: c.knots.clone(), cvs: c.cvs.iter().map(|q| v::xform(m, *q, 1.0)).collect(), w: c.w.clone() }
}

pub fn ends_of(c: &Curve) -> ([f64; 3], [f64; 3]) {
    let (a, b) = domain(c);
    (point(c, a), point(c, b))
}

pub fn bbox(c: &Curve) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for q in &c.cvs {
        for i in 0..3 {
            if q[i] < min[i] {
                min[i] = q[i];
            }
            if q[i] > max[i] {
                max[i] = q[i];
            }
        }
    }
    (min, max)
}

const GL_X: [f64; 8] = [
    -0.9602898564975363,
    -0.7966664774136267,
    -0.5255324099163290,
    -0.1834346424956498,
    0.1834346424956498,
    0.5255324099163290,
    0.7966664774136267,
    0.9602898564975363,
];
const GL_W: [f64; 8] = [
    0.1012285362903763,
    0.2223810344533745,
    0.3137066458778873,
    0.3626837833783620,
    0.3626837833783620,
    0.3137066458778873,
    0.2223810344533745,
    0.1012285362903763,
];

/// `arcLength(c, a, b)`: Gauss–Legendre (8 points) on 4 pieces of each knot span.
pub fn arc_length(c: &Curve, a: Option<f64>, b: Option<f64>) -> f64 {
    let (ca, cb) = domain(c);
    let mut a = a.unwrap_or(ca);
    let mut b = b.unwrap_or(cb);
    if b < a {
        core::mem::swap(&mut a, &mut b);
    }
    let mut cuts = vec![a];
    for (u, _) in distinct_knots(&c.knots, crate::nurbs_basis::KTOL) {
        if u > a && u < b {
            cuts.push(u);
        }
    }
    cuts.push(b);
    let mut s = 0.0;
    for k in 0..cuts.len().saturating_sub(1) {
        for q in 0..4 {
            let x0 = cuts[k] + (cuts[k + 1] - cuts[k]) * q as f64 / 4.0;
            let x1 = cuts[k] + (cuts[k + 1] - cuts[k]) * (q + 1) as f64 / 4.0;
            let h = (x1 - x0) / 2.0;
            for g in 0..8 {
                let x = x0 + h * (1.0 + GL_X[g]);
                let d = derivs(c, x, 1);
                s += GL_W[g] * h * v::len(&d[1]);
            }
        }
    }
    s
}

/// `paramAtLength(c, s)`: Newton on the length, bracketed.
pub fn param_at_length(c: &Curve, s: f64) -> f64 {
    let (a, b) = domain(c);
    let total = arc_length(c, None, None);
    if s <= 0.0 {
        return a;
    }
    if s >= total {
        return b;
    }
    let (mut lo, mut hi) = (a, b);
    let mut u = a + (b - a) * s / total;
    for _ in 0..50 {
        let f = arc_length(c, Some(a), Some(u)) - s;
        if f.abs() <= 1e-12 * total {
            break;
        }
        if f > 0.0 {
            hi = u;
        } else {
            lo = u;
        }
        let d = derivs(c, u, 1);
        let sp = v::len(&d[1]);
        let mut un = if sp > 1e-300 { u - f / sp } else { (lo + hi) / 2.0 };
        if !(un > lo && un < hi) {
            un = (lo + hi) / 2.0;
        }
        u = un;
    }
    u
}

pub struct Tess {
    pub points: Vec<[f64; 3]>,
    pub params: Vec<f64>,
}

fn seg_dist(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = v::sub(&b, &a);
    let l2 = v::dot(&ab, &ab);
    if l2 < 1e-300 {
        return v::dist(&p, &a);
    }
    let pa = v::sub(&p, &a);
    let t = (v::dot(&pa, &ab) / l2).clamp(0.0, 1.0);
    let q = v::add(&a, &v::mul(&ab, t));
    v::dist(&p, &q)
}

/// `tessellate(c, {tol, maxSegs})`: chord deviation at 1/4, 1/2, 3/4 within tol, checked down to 20 levels.
pub fn tessellate(c: &Curve, tol: f64, max_segs: usize) -> Tess {
    let ks: Vec<f64> = distinct_knots(&c.knots, crate::nurbs_basis::KTOL).into_iter().map(|(u, _)| u).collect();
    let mut params = vec![ks[0]];
    let mut points = vec![point(c, ks[0])];
    let mut budget = max_segs;
    fn rec(
        c: &Curve,
        tol: f64,
        budget: &mut usize,
        params: &mut Vec<f64>,
        points: &mut Vec<[f64; 3]>,
        u0: f64,
        p0: [f64; 3],
        u1: f64,
        p1: [f64; 3],
        depth: usize,
    ) {
        let ok = [0.25, 0.5, 0.75].iter().all(|f| seg_dist(point(c, u0 + (u1 - u0) * f), p0, p1) <= tol);
        if (ok && depth >= 1) || depth > 20 || *budget <= 1 {
            params.push(u1);
            points.push(p1);
            *budget = budget.saturating_sub(1);
            return;
        }
        let um = (u0 + u1) / 2.0;
        let pm = point(c, um);
        rec(c, tol, budget, params, points, u0, p0, um, pm, depth + 1);
        rec(c, tol, budget, params, points, um, pm, u1, p1, depth + 1);
    }
    for s in 0..ks.len().saturating_sub(1) {
        let p1 = point(c, ks[s + 1]);
        let p0 = *points.last().unwrap_or(&p1);
        rec(c, tol, &mut budget, &mut params, &mut points, ks[s], p0, ks[s + 1], p1, if c.deg > 1 { 0 } else { 1 });
    }
    Tess { points, params }
}

/// `closestParam(c, p, {u0})`: the nearest point on the curve and its parameter (sample all spans, then Newton 30).
pub fn closest_param(c: &Curve, p: [f64; 3], u0: Option<f64>) -> (f64, [f64; 3], f64) {
    let (a, b) = domain(c);
    let mut best = u0;
    let mut bd = match u0 {
        Some(u) => v::dist(&point(c, u), &p),
        None => f64::INFINITY,
    };
    if u0.is_none() {
        let ks = distinct_knots(&c.knots, crate::nurbs_basis::KTOL);
        let per = 4 * c.deg + 4;
        for s in 0..ks.len().saturating_sub(1) {
            for i in 0..=per {
                let u = ks[s].0 + (ks[s + 1].0 - ks[s].0) * i as f64 / per as f64;
                let d = v::dist(&point(c, u), &p);
                if d < bd {
                    bd = d;
                    best = Some(u);
                }
            }
        }
    }
    let mut u = best.unwrap_or(a);
    for _ in 0..30 {
        let d = derivs(c, u, 2);
        let (cc, d1, d2) = (d[0], d[1], d[2]);
        let r = v::sub(&cc, &p);
        let f = v::dot(&d1, &r);
        let df = v::dot(&d2, &r) + v::dot(&d1, &d1);
        if df.abs() < 1e-300 {
            break;
        }
        let mut un = u - f / df;
        un = un.clamp(a, b);
        if (un - u).abs() <= 1e-15 * (b - a + 1.0) {
            u = un;
            break;
        }
        u = un;
    }
    let q = point(c, u);
    let d = v::dist(&q, &p);
    let bu = best.unwrap_or(a);
    if d <= bd { (u, q, d) } else { (bu, point(c, bu), bd) }
}

/// `polyline(pts)`: a degree-1 curve through the points, knots by cumulative chord length.
pub fn polyline(pts: &[[f64; 3]]) -> Result<Curve, &'static str> {
    if pts.len() < 2 {
        return Err("nurbs.err.cv_count");
    }
    let mut l = vec![0.0];
    for i in 1..pts.len() {
        l.push(l[i - 1] + v::dist(&pts[i], &pts[i - 1]).max(1e-12));
    }
    let total = l[l.len() - 1];
    let mut knots = vec![0.0];
    for x in &l {
        knots.push(x / total);
    }
    knots.push(1.0);
    Ok(Curve { deg: 1, knots, cvs: pts.to_vec(), w: None })
}

/// A7.1 `arc(center, xAxis, yAxis, r, a0, a1)`: a circular arc as a rational quadratic (1–4 pieces).
pub fn arc(center: [f64; 3], x_axis: [f64; 3], y_axis: [f64; 3], r: f64, a0: f64, a1: f64) -> Result<Curve, &'static str> {
    let mut th = a1 - a0;
    if !(th.abs() > 1e-12) {
        return Err("nurbs.err.arc");
    }
    let tau = core::f64::consts::TAU;
    if th.abs() > tau {
        th = th.signum() * tau;
    }
    let x = v::norm(&x_axis);
    let y = v::norm(&y_axis);
    let narcs = if th.abs() <= core::f64::consts::FRAC_PI_2 {
        1
    } else if th.abs() <= core::f64::consts::PI {
        2
    } else if th.abs() <= 1.5 * core::f64::consts::PI {
        3
    } else {
        4
    };
    let dth = th / narcs as f64;
    let w1 = (dth / 2.0).cos();
    let at = |ang: f64| -> [f64; 3] {
        let a = v::mul(&x, r * ang.cos());
        let b = v::mul(&y, r * ang.sin());
        let q = v::add(&a, &b);
        let out = v::add(&center, &q);
        [out[0], out[1], out[2]]
    };
    let tan = |ang: f64| -> Vec<f64> {
        let a = v::mul(&x, -ang.sin());
        let b = v::mul(&y, ang.cos());
        v::add(&a, &b)
    };
    let mut cvs = vec![at(a0)];
    let mut w = vec![1.0];
    let mut ang = a0;
    let mut p0 = at(a0);
    let mut t0 = tan(a0);
    for _ in 0..narcs {
        ang += dth;
        let p2 = at(ang);
        let t2 = tan(ang);
        let step = v::mul(&t0, r * (dth / 2.0).tan());
        let p1 = v::add(&p0, &step);
        cvs.push([p1[0], p1[1], p1[2]]);
        cvs.push(p2);
        w.push(w1);
        w.push(1.0);
        p0 = p2;
        t0 = t2;
    }
    let mut knots = vec![0.0, 0.0, 0.0];
    for i in 1..narcs {
        knots.push(i as f64 / narcs as f64);
        knots.push(i as f64 / narcs as f64);
    }
    knots.extend_from_slice(&[1.0, 1.0, 1.0]);
    Ok(Curve { deg: 2, knots, cvs, w: Some(w) })
}

/// `circle(center, normal, r)`.
pub fn circle(center: [f64; 3], normal: [f64; 3], r: f64) -> Result<Curve, &'static str> {
    let n = v::norm(&normal);
    let nn = [n[0], n[1], n[2]];
    let x = v::perp(nn);
    let y = v::cross(nn, x);
    arc(center, x, y, r, 0.0, core::f64::consts::TAU)
}

/// `sameCurve(a, b, tol, samples)`: sampled distance (closest point on b for each sample of a).
pub fn same_curve(a: &Curve, b: &Curve, tol: f64, samples: usize) -> bool {
    let (a0, a1) = domain(a);
    for i in 0..=samples {
        let p = point(a, a0 + (a1 - a0) * i as f64 / samples as f64);
        if closest_param(b, p, None).2 > tol {
            return false;
        }
    }
    true
}

fn h_tol(c: &Curve, tol: f64) -> f64 {
    let Some(w) = &c.w else { return tol };
    let wmin = w.iter().cloned().fold(f64::INFINITY, f64::min);
    let pmax = c.cvs.iter().map(|q| v::len(q)).fold(0.0_f64, f64::max);
    tol * wmin / (1.0 + pmax)
}

fn curve_size(c: &Curve) -> f64 {
    let (lo, hi) = bbox(c);
    let d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    v::len(&d).max(1e-9)
}

fn dist4(a: [f64; 4], b: [f64; 4]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2) + (a[3] - b[3]).powi(2)).sqrt()
}
fn get4(v: &[[f64; 4]], i: i64) -> [f64; 4] {
    if i >= 0 { v.get(i as usize).copied().unwrap_or([0.0; 4]) } else { [0.0; 4] }
}
fn set4(v: &mut Vec<[f64; 4]>, i: i64, q: [f64; 4]) {
    if i >= 0 {
        let u = i as usize;
        if u >= v.len() {
            v.resize(u + 1, [0.0; 4]);
        }
        v[u] = q;
    }
}

pub struct Removed {
    pub curve: Curve,
    pub removed: usize,
}

/// A5.8 `removeKnot(c, u, num, tol)`: remove up to `num` copies of the interior knot u while the curve moves no more
/// than tol (homogeneous tolerance as in § 5.4).
pub fn remove_knot(c: &Curve, u: f64, num: usize, tol: f64) -> Removed {
    let p = c.deg;
    let n = c.cvs.len() - 1;
    let ord = (p + 1) as i64;
    let mut uu = c.knots.clone();
    let mut pw = hcvs(c);
    let m = uu.len() - 1;
    let s = multiplicity(&uu, u, crate::nurbs_basis::KTOL);
    let (a, b) = domain(c);
    if s == 0 || !(u > a && u < b) {
        return Removed { curve: no_copy(c), removed: 0 };
    }
    let mut r: i64 = -1;
    for (i, x) in uu.iter().enumerate() {
        if (*x - u).abs() <= 1e-12 * (b - a) {
            r = i as i64;
        }
    }
    let tolg = h_tol(c, tol);
    let fout = (2 * r - s as i64 - p as i64) >> 1;
    let mut first = r - p as i64;
    let mut last = r - s as i64;
    let mut temp: Vec<[f64; 4]> = Vec::new();
    let mut t = 0usize;
    while t < num.min(s) {
        let off = first - 1;
        set4(&mut temp, 0, get4(&pw, off));
        set4(&mut temp, last + 1 - off, get4(&pw, last + 1));
        let mut i = first;
        let mut j = last;
        let mut ii: i64 = 1;
        let mut jj = last - off;
        let mut remflag = false;
        while j - i > t as i64 {
            let ui = get_u(&uu, i);
            let uj = get_u(&uu, j - t as i64);
            let alfi = (u - get_u(&uu, i)) / (get_u(&uu, i + ord + t as i64) - ui);
            let alfj = (u - get_u(&uu, j - t as i64)) / (get_u(&uu, j + ord) - uj);
            let left = get4(&pw, i);
            let lm = get4(&temp, ii - 1);
            set4(
                &mut temp,
                ii,
                [
                    (left[0] - lm[0] * (1.0 - alfi)) / alfi,
                    (left[1] - lm[1] * (1.0 - alfi)) / alfi,
                    (left[2] - lm[2] * (1.0 - alfi)) / alfi,
                    (left[3] - lm[3] * (1.0 - alfi)) / alfi,
                ],
            );
            let right = get4(&pw, j);
            let rp = get4(&temp, jj + 1);
            set4(
                &mut temp,
                jj,
                [
                    (right[0] - rp[0] * alfj) / (1.0 - alfj),
                    (right[1] - rp[1] * alfj) / (1.0 - alfj),
                    (right[2] - rp[2] * alfj) / (1.0 - alfj),
                    (right[3] - rp[3] * alfj) / (1.0 - alfj),
                ],
            );
            i += 1;
            ii += 1;
            j -= 1;
            jj -= 1;
        }
        if j - i < t as i64 {
            if dist4(get4(&temp, ii - 1), get4(&temp, jj + 1)) <= tolg {
                remflag = true;
            }
        } else {
            let alfi = (u - get_u(&uu, i)) / (get_u(&uu, i + ord + t as i64) - get_u(&uu, i));
            let ti = get4(&temp, ii + t as i64 + 1);
            let tm = get4(&temp, ii - 1);
            let combi = [
                ti[0] * alfi + tm[0] * (1.0 - alfi),
                ti[1] * alfi + tm[1] * (1.0 - alfi),
                ti[2] * alfi + tm[2] * (1.0 - alfi),
                ti[3] * alfi + tm[3] * (1.0 - alfi),
            ];
            if dist4(get4(&pw, i), combi) <= tolg {
                remflag = true;
            }
        }
        if !remflag {
            break;
        }
        let mut i = first;
        let mut j = last;
        while j - i > t as i64 {
            let qi = get4(&temp, i - off);
            let qj = get4(&temp, j - off);
            set4(&mut pw, i, qi);
            set4(&mut pw, j, qj);
            i += 1;
            j -= 1;
        }
        first -= 1;
        last += 1;
        t += 1;
    }
    if t == 0 {
        return Removed { curve: no_copy(c), removed: 0 };
    }
    let mut k = r as usize + 1;
    while k <= m {
        let target = k - t;
        let val = get_u(&uu, k as i64);
        if target < uu.len() {
            uu[target] = val;
        }
        k += 1;
    }
    uu.truncate(m + 1 - t);
    let mut j = fout;
    let mut i = j;
    for kk in 1..t {
        if kk % 2 == 1 {
            i += 1;
        } else {
            j -= 1;
        }
    }
    let mut k = i + 1;
    while k <= n as i64 {
        let val = get4(&pw, k);
        set4(&mut pw, j, val);
        j += 1;
        k += 1;
    }
    pw.truncate((n + 1 - t) as usize);
    Removed { curve: from_h(p, &uu, &pw), removed: t }
}

fn get_u(u: &[f64], i: i64) -> f64 {
    if i >= 0 { u.get(i as usize).copied().unwrap_or(0.0) } else { 0.0 }
}

/// `decompose(c)`: the curve as its Bézier pieces (one clamped curve per span, on that span's own interval).
pub fn decompose(c: &Curve) -> Result<Vec<Curve>, &'static str> {
    let p = c.deg;
    let ks0 = distinct_knots(&c.knots, crate::nurbs_basis::KTOL);
    let mut full = no_copy(c);
    for (u, m) in ks0.iter().skip(1).take(ks0.len().saturating_sub(2)) {
        if *m < p {
            full = insert_knot(&full, *u, p - *m)?;
        }
    }
    let pw = hcvs(&full);
    let ks = distinct_knots(&full.knots, crate::nurbs_basis::KTOL);
    let mut out = Vec::new();
    for s in 0..ks.len().saturating_sub(1) {
        let (a, b) = (ks[s].0, ks[s + 1].0);
        let seg = pw[s * p..(s * p + p + 1).min(pw.len())].to_vec();
        let mut knots = vec![a; p + 1];
        knots.extend(vec![b; p + 1]);
        out.push(from_h(p, &knots, &seg));
    }
    Ok(out)
}

/// Bézier pieces (homogeneous, sharing ends) back into one curve; interior knots have multiplicity p.
fn assemble(p: usize, pieces: &[Vec<[f64; 4]>], breaks: &[f64]) -> Curve {
    let mut knots = vec![*breaks.first().unwrap_or(&0.0); p + 1];
    for s in 1..breaks.len().saturating_sub(1) {
        for _ in 0..p {
            knots.push(breaks[s]);
        }
    }
    knots.extend(vec![*breaks.last().unwrap_or(&1.0); p + 1]);
    let mut pw: Vec<[f64; 4]> = Vec::new();
    for (s, seg) in pieces.iter().enumerate() {
        let start = if s > 0 { 1 } else { 0 };
        for q in seg.iter().skip(start) {
            pw.push(*q);
        }
    }
    from_h(p, &knots, &pw)
}

/// `elevate(c, t)`: the same curve of degree p + t (Bézier pieces raised with eq. 5.36 and assembled). Open: the knot
/// removal the JS does afterwards.
pub fn elevate(c: &Curve, t: usize) -> Result<Curve, &'static str> {
    if t == 0 {
        let (a, b) = domain(c);
        return Ok(reparam(c, a, b));
    }
    let p = c.deg;
    let ph = p + t;
    if ph > MAX_DEG {
        return Err("nurbs.err.degree");
    }
    let orig = distinct_knots(&c.knots, crate::nurbs_basis::KTOL);
    let breaks: Vec<f64> = orig.iter().map(|(u, _)| *u).collect();
    let pieces = decompose(c)?;
    let mut raised: Vec<Vec<[f64; 4]>> = Vec::new();
    for b in &pieces {
        let pp = hcvs(b);
        let mut q: Vec<[f64; 4]> = Vec::new();
        for i in 0..=ph {
            let mut acc = [0.0; 4];
            let lo = i.saturating_sub(t);
            let hi = p.min(i);
            for j in lo..=hi {
                let f = binomial(p, j as i64) * binomial(t, (i - j) as i64) / binomial(ph, i as i64);
                if let Some(pj) = pp.get(j) {
                    for k in 0..4 {
                        acc[k] += pj[k] * f;
                    }
                }
            }
            q.push(acc);
        }
        raised.push(q);
    }
    let mut out = assemble(ph, &raised, &breaks);
    let tol = 1e-10 * curve_size(c);
    for (u, m) in orig.iter().skip(1).take(orig.len().saturating_sub(2)) {
        out = remove_knot(&out, *u, p - *m, tol).curve;
    }
    Ok(out)
}

/// `reduce(c, tol)`: one degree lower when the curve moves no more than `tol`; the error is the bound from re-elevating
/// the Bézier pieces. Open: the knot removal the JS does afterwards.
pub fn reduce(c: &Curve, tol: f64) -> Option<(Curve, f64)> {
    let p = c.deg;
    if p < 2 {
        return None;
    }
    let orig = distinct_knots(&c.knots, crate::nurbs_basis::KTOL);
    let breaks: Vec<f64> = orig.iter().map(|(u, _)| *u).collect();
    let pieces = decompose(c).ok()?;
    let q = p - 1;
    let mut err = 0.0_f64;
    let mut reduced: Vec<Vec<[f64; 4]>> = Vec::new();
    for b in &pieces {
        let pp = hcvs(b);
        let mut l = vec![[0.0; 4]; p];
        let mut r = vec![[0.0; 4]; p];
        l[0] = pp[0];
        for i in 1..p {
            let al = i as f64 / p as f64;
            let prev = l[i - 1];
            l[i] = [
                (pp[i][0] - prev[0] * al) / (1.0 - al),
                (pp[i][1] - prev[1] * al) / (1.0 - al),
                (pp[i][2] - prev[2] * al) / (1.0 - al),
                (pp[i][3] - prev[3] * al) / (1.0 - al),
            ];
        }
        r[q] = pp[p];
        for i in (0..q).rev() {
            let al = (i + 1) as f64 / p as f64;
            let next = r[i + 1];
            r[i] = [
                (pp[i + 1][0] - next[0] * (1.0 - al)) / al,
                (pp[i + 1][1] - next[1] * (1.0 - al)) / al,
                (pp[i + 1][2] - next[2] * (1.0 - al)) / al,
                (pp[i + 1][3] - next[3] * (1.0 - al)) / al,
            ];
        }
        let mut qq: Vec<[f64; 4]> = Vec::new();
        for i in 0..=q {
            let lam = if q > 0 { i as f64 / q as f64 } else { 0.5 };
            qq.push([
                l[i][0] * (1.0 - lam) + r[i][0] * lam,
                l[i][1] * (1.0 - lam) + r[i][1] * lam,
                l[i][2] * (1.0 - lam) + r[i][2] * lam,
                l[i][3] * (1.0 - lam) + r[i][3] * lam,
            ]);
        }
        qq[0] = pp[0];
        qq[q] = pp[p];
        for i in 0..=p {
            let a = i as f64 / p as f64;
            let e = if i == 0 {
                qq[0]
            } else if i == p {
                qq[q]
            } else {
                [
                    qq[i - 1][0] * a + qq[i][0] * (1.0 - a),
                    qq[i - 1][1] * a + qq[i][1] * (1.0 - a),
                    qq[i - 1][2] * a + qq[i][2] * (1.0 - a),
                    qq[i - 1][3] * a + qq[i][3] * (1.0 - a),
                ]
            };
            let d = [e[0] / e[3] - pp[i][0] / pp[i][3], e[1] / e[3] - pp[i][1] / pp[i][3], e[2] / e[3] - pp[i][2] / pp[i][3]];
            err = err.max(v::len(&d));
        }
        reduced.push(qq);
    }
    if err > tol {
        return None;
    }
    let mut out = assemble(q, &reduced, &breaks);
    let rest = (tol - err).max(0.0);
    for (u, m) in orig.iter().skip(1).take(orig.len().saturating_sub(2)) {
        out = remove_knot(&out, *u, p - *m, rest).curve;
    }
    Some((out, err))
}

/// `join(curves, tol)`: join curves end to start (turning each next one round when its far end is the near one) into
/// one curve, C0 at the joints; each piece is degree-raised to the highest degree and reparameterised by arc length.
pub fn join(curves: &[Curve], tol: f64) -> Result<Curve, &'static str> {
    if curves.is_empty() {
        return Err("nurbs.err.cv_count");
    }
    let mut list: Vec<Curve> = vec![curves[0].clone()];
    for i in 1..curves.len() {
        let prev_end = ends_of(&list[i - 1]).1;
        let e = ends_of(&curves[i]);
        if v::dist(&prev_end, &e.0) <= tol {
            list.push(curves[i].clone());
        } else if v::dist(&prev_end, &e.1) <= tol {
            list.push(reverse(&curves[i]));
        } else if i == 1 && v::dist(&ends_of(&list[0]).0, &e.0) <= tol {
            list[0] = reverse(&list[0]);
            list.push(curves[i].clone());
        } else if i == 1 && v::dist(&ends_of(&list[0]).0, &e.1) <= tol {
            list[0] = reverse(&list[0]);
            list.push(reverse(&curves[i]));
        } else {
            return Err("nurbs.err.join_gap");
        }
    }
    let p = list.iter().map(|c| c.deg).max().unwrap_or(1);
    let lens: Vec<f64> = list.iter().map(|c| arc_length(c, None, None).max(1e-12)).collect();
    let total: f64 = lens.iter().sum();
    let mut at = 0.0;
    let mut knots: Vec<f64> = Vec::new();
    let mut pw: Vec<[f64; 4]> = Vec::new();
    for (i, c0) in list.iter().enumerate() {
        let mut c = elevate(c0, p - c0.deg)?;
        c = reparam(&c, at / total, (at + lens[i]) / total);
        at += lens[i];
        let mut h = hcvs(&c);
        if pw.is_empty() {
            knots = c.knots.clone();
            pw = h;
            continue;
        }
        let last_w = pw.last().map(|q| q[3]).unwrap_or(1.0);
        let first_w = h.first().map(|q| q[3]).unwrap_or(1.0);
        let f = last_w / first_w;
        for q in h.iter_mut() {
            for x in q.iter_mut() {
                *x *= f;
            }
        }
        let lp = *pw.last().unwrap_or(&[0.0; 4]);
        let h0 = h[0];
        let nb = *pw.last().unwrap_or(&[0.0; 4]);
        let _ = lp;
        if let Some(l) = pw.last_mut() {
            *l = [(nb[0] + h0[0]) * 0.5, (nb[1] + h0[1]) * 0.5, (nb[2] + h0[2]) * 0.5, (nb[3] + h0[3]) * 0.5];
        }
        pw.extend_from_slice(&h[1..]);
        let keep = knots.len().saturating_sub(1);
        knots.truncate(keep);
        knots.extend_from_slice(c.knots.get(p + 1..).unwrap_or(&[]));
    }
    if let Some(l) = knots.last_mut() {
        *l = 1.0;
    }
    let len = knots.len();
    for i in 0..=p {
        if len > i {
            knots[len - 1 - i] = 1.0;
        }
    }
    Ok(from_h(p, &knots, &pw))
}

pub struct CurvePair {
    pub s: f64,
    pub t: f64,
    pub d: f64,
}

/// `curveCurve(A, B)`: closest pair of parameters (polyline samples then Newton on |A(s) − B(t)|²).
pub fn curve_curve(a: &Curve, b: &Curve) -> CurvePair {
    let (a0, a1) = domain(a);
    let (b0, b1) = domain(b);
    let k = 96usize;
    let mut best = (a0, b0, f64::INFINITY);
    for i in 0..=k {
        let s = a0 + (a1 - a0) * i as f64 / k as f64;
        let p = point(a, s);
        let q = closest_param(b, p, None);
        if q.2 < best.2 {
            best = (s, q.0, q.2);
        }
    }
    let (mut s, mut t) = (best.0, best.1);
    for _ in 0..40 {
        let da = derivs(a, s, 2);
        let db = derivs(b, t, 2);
        let r = v::sub(&da[0], &db[0]);
        let f = v::dot(&r, &da[1]);
        let g = -v::dot(&r, &db[1]);
        let j00 = v::dot(&da[1], &da[1]) + v::dot(&r, &da[2]);
        let j01 = -v::dot(&da[1], &db[1]);
        let j11 = v::dot(&db[1], &db[1]) - v::dot(&r, &db[2]);
        let det = j00 * j11 - j01 * j01;
        if det.abs() < 1e-300 {
            break;
        }
        let ds = -(j11 * f - j01 * g) / det;
        let dt = -(j00 * g - j01 * f) / det;
        let sn = (s + ds).clamp(a0, a1);
        let tn = (t + dt).clamp(b0, b1);
        let moved = (sn - s).abs() + (tn - t).abs();
        s = sn;
        t = tn;
        if moved < 1e-15 {
            break;
        }
    }
    let d = v::dist(&point(a, s), &point(b, t));
    if d <= best.2 { CurvePair { s, t, d } } else { CurvePair { s: best.0, t: best.1, d: best.2 } }
}
