//! nurbs/surface.js — cc-nurbs (0.8 SU.747b): untrimmed tensor-product NURBS surfaces `{degU, degV, knotsU, knotsV,
//! cvs[i][j], w[i][j]}`. This first part ports cleanSurface, domainU/V, hgrid, fromHGrid, point (A4.3), derivs (A3.6/
//! A4.4), normal, forms, curvature, normalCurvature and isoCurve; the surface operations (insertKnot/refine/elevate/
//! split/area/closestPoint/tessellate) and the curve/surface edge helpers are open.

use crate::nurbs_basis::{basis_funs, binomial, ders_basis_funs, find_span, knot_problem};
use crate::nurbs_curve::{Curve, from_h};
use crate::nurbs_vec as v;

#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub deg_u: usize,
    pub deg_v: usize,
    pub knots_u: Vec<f64>,
    pub knots_v: Vec<f64>,
    pub cvs: Vec<Vec<[f64; 3]>>,
    pub w: Option<Vec<Vec<f64>>>,
}

/// `cleanSurface(x, {maxCvs, maxDeg})`: an untrusted surface checked, or its `nurbs.err.*` code.
pub fn clean_surface(
    deg_u: i64,
    deg_v: i64,
    knots_u: &[f64],
    knots_v: &[f64],
    cvs: &[Vec<[f64; 3]>],
    w: Option<&[Vec<f64>]>,
    max_cvs: usize,
    max_deg: usize,
) -> Result<Surface, &'static str> {
    for d in [deg_u, deg_v] {
        if !(1..=max_deg as i64).contains(&d) {
            return Err("nurbs.err.degree");
        }
    }
    let (deg_u, deg_v) = (deg_u as usize, deg_v as usize);
    if cvs.len() < deg_u + 1 {
        return Err("nurbs.err.cv_count");
    }
    let nv = cvs.first().map(|r| r.len()).unwrap_or(0);
    if nv < deg_v + 1 {
        return Err("nurbs.err.cv_count");
    }
    if cvs.iter().any(|r| r.len() != nv) {
        return Err("nurbs.err.cv_grid");
    }
    if cvs.len() * nv > max_cvs {
        return Err("nurbs.err.too_many");
    }
    if cvs.iter().any(|r| r.iter().any(|p| p.iter().any(|x| !x.is_finite()))) {
        return Err("nurbs.err.cv_value");
    }
    if let Some(k) = knot_problem(knots_u, deg_u, cvs.len()) {
        return Err(k);
    }
    if let Some(k) = knot_problem(knots_v, deg_v, nv) {
        return Err(k);
    }
    let mut weights = None;
    if let Some(w) = w {
        if w.len() != cvs.len() || w.iter().any(|r| r.len() != nv) {
            return Err("nurbs.err.weights");
        }
        if w.iter().any(|r| r.iter().any(|x| !x.is_finite() || *x <= 0.0)) {
            return Err("nurbs.err.weights");
        }
        if w.iter().any(|r| r.iter().any(|x| *x != 1.0)) {
            weights = Some(w.to_vec());
        }
    }
    Ok(Surface { deg_u, deg_v, knots_u: knots_u.to_vec(), knots_v: knots_v.to_vec(), cvs: cvs.to_vec(), w: weights })
}

pub fn domain_u(s: &Surface) -> (f64, f64) {
    (s.knots_u[s.deg_u], s.knots_u[s.cvs.len()])
}
pub fn domain_v(s: &Surface) -> (f64, f64) {
    (s.knots_v[s.deg_v], s.knots_v[s.cvs[0].len()])
}

/// `hgrid(s)`: homogeneous control grid [wx, wy, wz, w].
pub fn hgrid(s: &Surface) -> Vec<Vec<[f64; 4]>> {
    s.cvs
        .iter()
        .enumerate()
        .map(|(i, row)| {
            row.iter()
                .enumerate()
                .map(|(j, p)| {
                    let w = s.w.as_ref().and_then(|w| w.get(i)).and_then(|r| r.get(j)).copied().unwrap_or(1.0);
                    [p[0] * w, p[1] * w, p[2] * w, w]
                })
                .collect()
        })
        .collect()
}

/// `fromHGrid(degU, degV, knotsU, knotsV, Pw)`.
pub fn from_h_grid(deg_u: usize, deg_v: usize, knots_u: &[f64], knots_v: &[f64], pw: &[Vec<[f64; 4]>]) -> Surface {
    let rational = pw.iter().any(|row| row.iter().any(|q| (q[3] - 1.0).abs() > 1e-14));
    Surface {
        deg_u,
        deg_v,
        knots_u: knots_u.to_vec(),
        knots_v: knots_v.to_vec(),
        cvs: pw.iter().map(|row| row.iter().map(|q| [q[0] / q[3], q[1] / q[3], q[2] / q[3]]).collect()).collect(),
        w: if rational { Some(pw.iter().map(|row| row.iter().map(|q| q[3]).collect()).collect()) } else { None },
    }
}

fn clamp(x: f64, a: f64, b: f64) -> f64 {
    if x < a {
        a
    } else if x > b {
        b
    } else {
        x
    }
}

/// A4.3 `point(s, u, v)`.
pub fn point(s: &Surface, u: f64, vv: f64) -> [f64; 3] {
    let (ua, ub) = domain_u(s);
    let (va, vb) = domain_v(s);
    let u = clamp(u, ua, ub);
    let vv = clamp(vv, va, vb);
    let nu = s.cvs.len() - 1;
    let nv = s.cvs[0].len() - 1;
    let ku = find_span(nu, s.deg_u, u, &s.knots_u);
    let kv = find_span(nv, s.deg_v, vv, &s.knots_v);
    let nu_b = basis_funs(ku, u, s.deg_u, &s.knots_u);
    let nv_b = basis_funs(kv, vv, s.deg_v, &s.knots_v);
    let (mut x, mut y, mut z, mut w) = (0.0, 0.0, 0.0, 0.0);
    for a in 0..=s.deg_u {
        let i = ku - s.deg_u + a;
        for b in 0..=s.deg_v {
            let j = kv - s.deg_v + b;
            let q = s.cvs[i][j];
            let wij = s.w.as_ref().and_then(|w| w.get(i)).and_then(|r| r.get(j)).copied().unwrap_or(1.0);
            let f = nu_b[a] * nv_b[b] * wij;
            x += f * q[0];
            y += f * q[1];
            z += f * q[2];
            w += f;
        }
    }
    [x / w, y / w, z / w]
}

/// A3.6/A4.4 `derivs(s, u, v, d)`: `S[k][l]` = ∂^(k+l)/∂u^k∂v^l, for k + l <= d.
pub fn derivs(s: &Surface, u: f64, vv: f64, d: usize) -> Vec<Vec<[f64; 3]>> {
    let (ua, ub) = domain_u(s);
    let (va, vb) = domain_v(s);
    let u = clamp(u, ua, ub);
    let vv = clamp(vv, va, vb);
    let (pu, pv) = (s.deg_u, s.deg_v);
    let (nu, nv) = (s.cvs.len() - 1, s.cvs[0].len() - 1);
    let du = d.min(pu);
    let dv = d.min(pv);
    let ku = find_span(nu, pu, u, &s.knots_u);
    let kv = find_span(nv, pv, vv, &s.knots_v);
    let nu_b = ders_basis_funs(ku, u, pu, du, &s.knots_u);
    let nv_b = ders_basis_funs(kv, vv, pv, dv, &s.knots_v);
    let mut a: Vec<Vec<[f64; 3]>> = Vec::new();
    let mut w: Vec<Vec<f64>> = Vec::new();
    for k in 0..=d {
        let mut ak: Vec<[f64; 3]> = Vec::new();
        let mut wk: Vec<f64> = Vec::new();
        for l in 0..=d - k {
            let (mut x, mut y, mut z, mut ww) = (0.0, 0.0, 0.0, 0.0);
            if k <= du && l <= dv {
                for ia in 0..=pu {
                    let i = ku - pu + ia;
                    for ib in 0..=pv {
                        let j = kv - pv + ib;
                        let q = s.cvs[i][j];
                        let wij = s.w.as_ref().and_then(|w| w.get(i)).and_then(|r| r.get(j)).copied().unwrap_or(1.0);
                        let f = nu_b[k][ia] * nv_b[l][ib] * wij;
                        x += f * q[0];
                        y += f * q[1];
                        z += f * q[2];
                        ww += f;
                    }
                }
            }
            ak.push([x, y, z]);
            wk.push(ww);
        }
        a.push(ak);
        w.push(wk);
    }
    let mut out: Vec<Vec<[f64; 3]>> = Vec::new();
    for k in 0..=d {
        let mut sk: Vec<[f64; 3]> = Vec::new();
        for l in 0..=d - k {
            let mut p = a[k][l];
            for j in 1..=l {
                let prev = sk[l - j];
                let f = binomial(l, j as i64) * w[0][j];
                p = [p[0] - prev[0] * f, p[1] - prev[1] * f, p[2] - prev[2] * f];
            }
            for i in 1..=k {
                let prev = out[k - i][l];
                let f = binomial(k, i as i64) * w[i][0];
                p = [p[0] - prev[0] * f, p[1] - prev[1] * f, p[2] - prev[2] * f];
                let mut p2 = [0.0; 3];
                for j in 1..=l {
                    let q = out[k - i][l - j];
                    let f2 = binomial(l, j as i64) * w[i][j];
                    p2 = [p2[0] + q[0] * f2, p2[1] + q[1] * f2, p2[2] + q[2] * f2];
                }
                let f = binomial(k, i as i64);
                p = [p[0] - p2[0] * f, p[1] - p2[1] * f, p[2] - p2[2] * f];
            }
            let inv = 1.0 / w[0][0];
            sk.push([p[0] * inv, p[1] * inv, p[2] * inv]);
        }
        out.push(sk);
    }
    out
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    v::cross(a, b)
}

/// Unit normal Su × Sv; collapsed edges use the limit from inside the domain.
pub fn normal(s: &Surface, u: f64, vv: f64) -> [f64; 3] {
    let d = derivs(s, u, vv, 1);
    let (su, sv) = (d[1][0], d[0][1]);
    let l1 = v::len(&su);
    let l2 = v::len(&sv);
    let mut n = cross3(su, sv);
    let degenerate = l1 <= 1e-9 * l2 || l2 <= 1e-9 * l1;
    if !degenerate && v::len(&n) > 1e-10 * l1 * l2 {
        let q = v::norm(&n);
        return [q[0], q[1], q[2]];
    }
    let (ua, ub) = domain_u(s);
    let (va, vb) = domain_v(s);
    let d2 = derivs(s, u, vv, 2);
    let lu = v::len(&d2[1][0]);
    let lv = v::len(&d2[0][1]);
    if lv <= 1e-9 * lu.max(1e-300) && lu > 1e-300 {
        let m = cross3(d2[1][0], d2[1][1]);
        let sg = if u - ua <= ub - u { 1.0 } else { -1.0 };
        if v::len(&m) > 1e-12 * lu * v::len(&d2[1][1]) {
            let q = v::norm(&m);
            return [q[0] * sg, q[1] * sg, q[2] * sg];
        }
    }
    if lu <= 1e-9 * lv.max(1e-300) && lv > 1e-300 {
        let m = cross3(d2[1][1], d2[0][1]);
        let sg = if vv - va <= vb - vv { 1.0 } else { -1.0 };
        if v::len(&m) > 1e-12 * lv * v::len(&d2[1][1]) {
            let q = v::norm(&m);
            return [q[0] * sg, q[1] * sg, q[2] * sg];
        }
    }
    for h in [1e-7_f64, 1e-5, 1e-3] {
        let uu = u + if u - ua < (ub - ua) / 2.0 { 1.0 } else { -1.0 } * h * (ub - ua);
        let vv2 = vv + if vv - va < (vb - va) / 2.0 { 1.0 } else { -1.0 } * h * (vb - va);
        let e = derivs(s, uu, vv2, 1);
        n = cross3(e[1][0], e[0][1]);
        if v::len(&n) > 1e-300 {
            let q = v::norm(&n);
            return [q[0], q[1], q[2]];
        }
    }
    [0.0, 0.0, 1.0]
}

fn inside(s: &Surface, u: f64, vv: f64) -> (f64, f64) {
    let d = derivs(s, u, vv, 1);
    let l1 = v::len(&d[1][0]);
    let l2 = v::len(&d[0][1]);
    if !(l1 <= 1e-6 * l2 || l2 <= 1e-6 * l1) {
        return (u, vv);
    }
    let (ua, ub) = domain_u(s);
    let (va, vb) = domain_v(s);
    let h = 1e-5;
    let uu = if l1 <= 1e-6 * l2 { u } else { u + if u - ua <= ub - u { 1.0 } else { -1.0 } * h * (ub - ua) };
    let vv2 = if l2 <= 1e-6 * l1 { vv } else { vv + if vv - va <= vb - vv { 1.0 } else { -1.0 } * h * (vb - va) };
    (uu, vv2)
}

pub struct Forms {
    pub e: f64,
    pub f: f64,
    pub g: f64,
    pub l: f64,
    pub m: f64,
    pub n: f64,
    pub normal: [f64; 3],
    pub su: [f64; 3],
    pub sv: [f64; 3],
}

pub fn forms(s: &Surface, u: f64, vv: f64) -> Forms {
    let (u, vv) = inside(s, u, vv);
    let d = derivs(s, u, vv, 2);
    let (su, sv) = (d[1][0], d[0][1]);
    let n = normal(s, u, vv);
    Forms {
        e: v::dot(&su, &su),
        f: v::dot(&su, &sv),
        g: v::dot(&sv, &sv),
        l: v::dot(&d[2][0], &n),
        m: v::dot(&d[1][1], &n),
        n: v::dot(&d[0][2], &n),
        normal: n,
        su,
        sv,
    }
}

pub struct Curvature {
    pub k: f64,
    pub h: f64,
    pub k1: f64,
    pub k2: f64,
    pub d1: [f64; 3],
    pub d2: [f64; 3],
}

pub fn curvature(s: &Surface, u: f64, vv: f64) -> Curvature {
    let f = forms(s, u, vv);
    let det = f.e * f.g - f.f * f.f;
    if !(det > 1e-300) {
        return Curvature { k: 0.0, h: 0.0, k1: 0.0, k2: 0.0, d1: f.su, d2: f.sv };
    }
    let k = (f.l * f.n - f.m * f.m) / det;
    let h = (f.e * f.n - 2.0 * f.f * f.m + f.g * f.l) / (2.0 * det);
    let disc = (h * h - k).max(0.0).sqrt();
    let (k1, k2) = (h + disc, h - disc);
    let dir_for = |kk: f64| -> [f64; 3] {
        let mut a = -(f.m - kk * f.f);
        let mut b = f.l - kk * f.e;
        if a.abs() + b.abs() < 1e-12 * (f.l.abs() + f.m.abs() + kk.abs() * (f.e + f.g) + 1e-300) {
            a = -(f.n - kk * f.g);
            b = f.m - kk * f.f;
        }
        if a.abs() + b.abs() < 1e-300 {
            let q = v::norm(&f.su);
            return [q[0], q[1], q[2]];
        }
        let q = v::add(&v::mul(&f.su, a), &v::mul(&f.sv, b));
        let q = v::norm(&q);
        [q[0], q[1], q[2]]
    };
    let mut d1 = dir_for(k1);
    let mut d2 = dir_for(k2);
    if disc < 1e-12 * (h.abs() + 1e-300) {
        let q = v::norm(&f.su);
        d1 = [q[0], q[1], q[2]];
        let q2 = v::norm(&cross3(f.normal, d1));
        d2 = [q2[0], q2[1], q2[2]];
    }
    Curvature { k, h, k1, k2, d1, d2 }
}

/// The normal curvature in the 3-D tangent direction t (signed against normal(s, u, v)).
pub fn normal_curvature(s: &Surface, u: f64, vv: f64, t: [f64; 3]) -> f64 {
    let f = forms(s, u, vv);
    let det = f.e * f.g - f.f * f.f;
    if !(det > 1e-300) {
        return 0.0;
    }
    let p = v::dot(&t, &f.su);
    let q = v::dot(&t, &f.sv);
    let a = (f.g * p - f.f * q) / det;
    let b = (f.e * q - f.f * p) / det;
    let ii = f.e * a * a + 2.0 * f.f * a * b + f.g * b * b;
    if ii > 1e-300 { (f.l * a * a + 2.0 * f.m * a * b + f.n * b * b) / ii } else { 0.0 }
}

/// `isoCurve(s, 'u' | 'v', t)`: u fixed gives a curve in v; v fixed a curve in u.
pub fn iso_curve(s: &Surface, dir: char, t: f64) -> Curve {
    let pw = hgrid(s);
    if dir == 'u' {
        let (ua, ub) = domain_u(s);
        let nu = s.cvs.len() - 1;
        let u = clamp(t, ua, ub);
        let k = find_span(nu, s.deg_u, u, &s.knots_u);
        let nb = basis_funs(k, u, s.deg_u, &s.knots_u);
        let row: Vec<[f64; 4]> = (0..pw[0].len())
            .map(|j| {
                let mut q = [0.0; 4];
                for a in 0..=s.deg_u {
                    let p = pw[k - s.deg_u + a][j];
                    for x in 0..4 {
                        q[x] += p[x] * nb[a];
                    }
                }
                q
            })
            .collect();
        return from_h(s.deg_v, &s.knots_v, &row);
    }
    let (va, vb) = domain_v(s);
    let nv = s.cvs[0].len() - 1;
    let vv = clamp(t, va, vb);
    let k = find_span(nv, s.deg_v, vv, &s.knots_v);
    let nb = basis_funs(k, vv, s.deg_v, &s.knots_v);
    let col: Vec<[f64; 4]> = pw
        .iter()
        .map(|r| {
            let mut q = [0.0; 4];
            for b in 0..=s.deg_v {
                let p = r[k - s.deg_v + b];
                for x in 0..4 {
                    q[x] += p[x] * nb[b];
                }
            }
            q
        })
        .collect();
    from_h(s.deg_u, &s.knots_u, &col)
}
