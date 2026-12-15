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

#[derive(Clone, Copy, Debug)]
pub struct EdgeParams {
    pub dir: char,
    pub fixed: f64,
    pub a: f64,
    pub b: f64,
    pub inward: i32,
}

/// `edgeParams(s, edge)` for 'u0', 'u1', 'v0', 'v1'.
pub fn edge_params(s: &Surface, edge: &str) -> Result<EdgeParams, &'static str> {
    let (ua, ub) = domain_u(s);
    let (va, vb) = domain_v(s);
    match edge {
        "u0" => Ok(EdgeParams { dir: 'u', fixed: ua, a: va, b: vb, inward: 1 }),
        "u1" => Ok(EdgeParams { dir: 'u', fixed: ub, a: va, b: vb, inward: -1 }),
        "v0" => Ok(EdgeParams { dir: 'v', fixed: va, a: ua, b: ub, inward: 1 }),
        "v1" => Ok(EdgeParams { dir: 'v', fixed: vb, a: ua, b: ub, inward: -1 }),
        _ => Err("nurbs.err.edge"),
    }
}

/// The (u, v) of the point at parameter t along an edge.
pub fn edge_uv(s: &Surface, edge: &str, t: f64) -> Result<(f64, f64), &'static str> {
    let e = edge_params(s, edge)?;
    Ok(if e.dir == 'u' { (e.fixed, t) } else { (t, e.fixed) })
}

/// The exact curve along an edge.
pub fn edge_curve(s: &Surface, edge: &str) -> Result<Curve, &'static str> {
    let e = edge_params(s, edge)?;
    Ok(iso_curve(s, e.dir, e.fixed))
}

/// Columns (dir 'u') or rows (dir 'v') of the net as homogeneous curves.
fn rows_of(s: &Surface, dir: char) -> Vec<Curve> {
    let pw = hgrid(s);
    if dir == 'v' {
        return pw.iter().map(|row| from_h(s.deg_v, &s.knots_v, row)).collect();
    }
    (0..pw[0].len())
        .map(|j| {
            let col: Vec<[f64; 4]> = pw.iter().map(|r| r[j]).collect();
            from_h(s.deg_u, &s.knots_u, &col)
        })
        .collect()
}

fn from_rows(s: &Surface, dir: char, rows: &[Curve]) -> Option<Surface> {
    let h: Vec<Vec<[f64; 4]>> = rows.iter().map(crate::nurbs_curve::hcvs).collect();
    let k0 = rows.first()?.knots.clone();
    for c in rows {
        if c.knots.len() != k0.len() {
            return None;
        }
        for (x, y) in c.knots.iter().zip(&k0) {
            if (x - y).abs() > 1e-12 * (1.0 + y.abs()) {
                return None;
            }
        }
    }
    if dir == 'v' {
        return Some(from_h_grid(s.deg_u, rows[0].deg, &s.knots_u, &k0, &h));
    }
    let pw: Vec<Vec<[f64; 4]>> = (0..h[0].len()).map(|i| h.iter().map(|col| col[i]).collect()).collect();
    Some(from_h_grid(rows[0].deg, s.deg_v, &k0, &s.knots_v, &pw))
}

fn check_dir(dir: char) -> Result<(), &'static str> {
    if dir == 'u' || dir == 'v' { Ok(()) } else { Err("nurbs.err.dir") }
}

/// `insertKnot(s, dir, t, r)`: the surface operation is the curve insertion on every row of the net.
pub fn insert_knot(s: &Surface, dir: char, t: f64, r: usize) -> Result<Surface, &'static str> {
    check_dir(dir)?;
    let rows = rows_of(s, dir);
    let mut out = Vec::new();
    for c in &rows {
        out.push(crate::nurbs_curve::insert_knot(c, t, r)?);
    }
    from_rows(s, dir, &out).ok_or("nurbs.err.failed")
}

pub fn refine(s: &Surface, dir: char, xs: &[f64]) -> Result<Surface, &'static str> {
    let mut out = s.clone();
    for &t in xs {
        out = insert_knot(&out, dir, t, 1)?;
    }
    Ok(out)
}

pub fn elevate(s: &Surface, dir: char, t: usize) -> Result<Surface, &'static str> {
    check_dir(dir)?;
    let rows = rows_of(s, dir);
    let mut out = Vec::new();
    for c in &rows {
        out.push(crate::nurbs_curve::elevate(c, t)?);
    }
    from_rows(s, dir, &out).ok_or("nurbs.err.failed")
}

pub fn reverse(s: &Surface, dir: char) -> Result<Surface, &'static str> {
    check_dir(dir)?;
    let rows: Vec<Curve> = rows_of(s, dir).iter().map(crate::nurbs_curve::reverse).collect();
    from_rows(s, dir, &rows).ok_or("nurbs.err.failed")
}

/// `swap(s)`: u and v exchanged.
pub fn swap(s: &Surface) -> Surface {
    let nu = s.cvs.len();
    let nv = s.cvs[0].len();
    let mut cvs = Vec::new();
    let mut w: Option<Vec<Vec<f64>>> = if s.w.is_some() { Some(Vec::new()) } else { None };
    for j in 0..nv {
        let mut row = Vec::new();
        for i in 0..nu {
            row.push(s.cvs[i][j]);
        }
        cvs.push(row);
        if let (Some(sw), Some(wv)) = (&s.w, w.as_mut()) {
            let mut wr = Vec::new();
            for i in 0..nu {
                wr.push(sw[i][j]);
            }
            wv.push(wr);
        }
    }
    Surface { deg_u: s.deg_v, deg_v: s.deg_u, knots_u: s.knots_v.clone(), knots_v: s.knots_u.clone(), cvs, w }
}

pub fn split(s: &Surface, dir: char, t: f64) -> Result<(Surface, Surface), &'static str> {
    check_dir(dir)?;
    let rows = rows_of(s, dir);
    let mut left = Vec::new();
    let mut right = Vec::new();
    for c in &rows {
        let (a, b) = crate::nurbs_curve::split(c, t)?;
        left.push(a);
        right.push(b);
    }
    let l = from_rows(s, dir, &left).ok_or("nurbs.err.failed")?;
    let r = from_rows(s, dir, &right).ok_or("nurbs.err.failed")?;
    Ok((l, r))
}

fn map_knots(k: &[f64], p: usize, n: usize, a: f64, b: f64) -> Vec<f64> {
    let ka = k[p];
    let kb = k[n];
    let f = (b - a) / (kb - ka);
    let mut out: Vec<f64> = k.iter().map(|x| a + (x - ka) * f).collect();
    for i in 0..=p {
        out[i] = a;
        let len = out.len();
        out[len - 1 - i] = b;
    }
    out
}

/// `reparam(s, [a,b], [c,d])`.
pub fn reparam(s: &Surface, ab: (f64, f64), cd: (f64, f64)) -> Surface {
    let ru = map_knots(&s.knots_u, s.deg_u, s.cvs.len(), ab.0, ab.1);
    let rv = map_knots(&s.knots_v, s.deg_v, s.cvs[0].len(), cd.0, cd.1);
    Surface { deg_u: s.deg_u, deg_v: s.deg_v, knots_u: ru, knots_v: rv, cvs: s.cvs.clone(), w: s.w.clone() }
}

pub fn transform(s: &Surface, m: &[f64; 16]) -> Surface {
    Surface {
        deg_u: s.deg_u,
        deg_v: s.deg_v,
        knots_u: s.knots_u.clone(),
        knots_v: s.knots_v.clone(),
        cvs: s.cvs.iter().map(|r| r.iter().map(|q| v::xform(m, *q, 1.0)).collect()).collect(),
        w: s.w.clone(),
    }
}

pub fn bbox(s: &Surface) -> ([f64; 3], [f64; 3]) {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for r in &s.cvs {
        for q in r {
            for i in 0..3 {
                if q[i] < min[i] {
                    min[i] = q[i];
                }
                if q[i] > max[i] {
                    max[i] = q[i];
                }
            }
        }
    }
    (min, max)
}

pub fn size(s: &Surface) -> f64 {
    let (lo, hi) = bbox(s);
    let d = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    v::len(&d).max(1e-9)
}

const GX: [f64; 5] = [-0.9061798459386640, -0.5384693101056831, 0.0, 0.5384693101056831, 0.9061798459386640];
const GW: [f64; 5] = [0.2369268850561891, 0.4786286704993665, 0.5688888888888889, 0.4786286704993665, 0.2369268850561891];

/// `area(s)`: 5 × 5 Gauss–Legendre on 2 × 2 pieces of every knot-span cell.
pub fn area(s: &Surface) -> f64 {
    let us: Vec<f64> = crate::nurbs_basis::distinct_knots(&s.knots_u, crate::nurbs_basis::KTOL).into_iter().map(|(u, _)| u).collect();
    let vs: Vec<f64> = crate::nurbs_basis::distinct_knots(&s.knots_v, crate::nurbs_basis::KTOL).into_iter().map(|(u, _)| u).collect();
    let sub = |lst: &[f64]| -> Vec<(f64, f64)> {
        let mut o = Vec::new();
        for i in 0..lst.len().saturating_sub(1) {
            let m = (lst[i] + lst[i + 1]) / 2.0;
            o.push((lst[i], m));
            o.push((m, lst[i + 1]));
        }
        o
    };
    let mut a = 0.0;
    for (u0, u1) in sub(&us) {
        for (v0, v1) in sub(&vs) {
            let (hu, hv) = ((u1 - u0) / 2.0, (v1 - v0) / 2.0);
            for ia in 0..5 {
                for ib in 0..5 {
                    let u = u0 + hu * (1.0 + GX[ia]);
                    let vv = v0 + hv * (1.0 + GX[ib]);
                    let d = derivs(s, u, vv, 1);
                    a += GW[ia] * GW[ib] * hu * hv * v::len(&cross3(d[1][0], d[0][1]));
                }
            }
        }
    }
    a
}

/// `closestPoint(s, p, {uv0})`: sample the spans at deg+2 per span, then up to 40 damped Newton steps on
/// (S−P)·Su = (S−P)·Sv = 0. (The JS's pole and seam-wrap refinements are open; a closed seam clamps at its edge.)
pub fn closest_point(s: &Surface, p: [f64; 3], uv0: Option<(f64, f64)>) -> (f64, f64, [f64; 3], f64) {
    let (ua, ub) = domain_u(s);
    let (va, vb) = domain_v(s);
    let mut bu;
    let mut bv;
    let mut bd;
    if let Some((u, vv)) = uv0 {
        bu = u;
        bv = vv;
        bd = v::dist(&point(s, bu, bv), &p);
    } else {
        let us: Vec<f64> = crate::nurbs_basis::distinct_knots(&s.knots_u, crate::nurbs_basis::KTOL).into_iter().map(|(u, _)| u).collect();
        let vs: Vec<f64> = crate::nurbs_basis::distinct_knots(&s.knots_v, crate::nurbs_basis::KTOL).into_iter().map(|(u, _)| u).collect();
        let pu = s.deg_u + 2;
        let pv = s.deg_v + 2;
        let size = v::dist(&point(s, ua, va), &point(s, ub, vb)).max(v::dist(&point(s, ua, vb), &point(s, ub, va))).max(1e-300);
        let one = |q0: [f64; 3], q1: [f64; 3], q2: [f64; 3]| v::dist(&q0, &q1) < 1e-12 * size && v::dist(&q0, &q2) < 1e-12 * size;
        let pole_u = |u: f64| one(point(s, u, va), point(s, u, (va + vb) / 2.0), point(s, u, vb));
        let pole_v = |vv: f64| one(point(s, ua, vv), point(s, (ua + ub) / 2.0, vv), point(s, ub, vv));
        bu = (ua + ub) / 2.0;
        bv = (va + vb) / 2.0;
        bd = v::dist(&point(s, bu, bv), &p);
        for a in 0..us.len().saturating_sub(1) {
            for i in 0..=pu {
                let u = us[a] + (us[a + 1] - us[a]) * i as f64 / pu as f64;
                for b in 0..vs.len().saturating_sub(1) {
                    for j in 0..=pv {
                        let vv = vs[b] + (vs[b + 1] - vs[b]) * j as f64 / pv as f64;
                        let d = v::dist(&point(s, u, vv), &p);
                        if d < bd {
                            // an iso-curve that is one point (a pole) says nothing about that parameter: such samples
                            // count only when they are the point itself
                            let is_pole = ((u == ua || u == ub) && pole_u(u)) || ((vv == va || vv == vb) && pole_v(vv));
                            if d < 1e-12 * size || !is_pole {
                                bd = d;
                                bu = u;
                                bv = vv;
                            }
                        }
                    }
                }
            }
        }
    }
    // seam wrap: when the two ends along a direction are the same curve, go round instead of sticking at the edge
    let scale = v::dist(&point(s, ua, va), &point(s, ub, vb))
        .max(v::dist(&point(s, ua, vb), &point(s, ub, va)))
        .max(v::dist(&point(s, (ua + ub) / 2.0, va), &point(s, (ua + ub) / 2.0, vb)))
        .max(1e-300);
    let meets = |f: &dyn Fn(f64) -> f64| [0.0, 0.37, 0.71, 1.0].iter().all(|x| f(*x) < 1e-9 * scale);
    let wrap_u = meets(&|x| v::dist(&point(s, ua, va + (vb - va) * x), &point(s, ub, va + (vb - va) * x)));
    let wrap_v = meets(&|x| v::dist(&point(s, ua + (ub - ua) * x, va), &point(s, ua + (ub - ua) * x, vb)));
    let step_u = |x: f64| if wrap_u { ua + (((x - ua) % (ub - ua)) + (ub - ua)) % (ub - ua) } else { clamp(x, ua, ub) };
    let step_v = |x: f64| if wrap_v { va + (((x - va) % (vb - va)) + (vb - va)) % (vb - va) } else { clamp(x, va, vb) };
    let mut u = bu;
    let mut vv = bv;
    for _ in 0..40 {
        let d = derivs(s, u, vv, 2);
        let (s0, su, sv) = (d[0][0], d[1][0], d[0][1]);
        let r = v::sub(&s0, &p);
        let f = v::dot(&r, &su);
        let g = v::dot(&r, &sv);
        let j00 = v::dot(&su, &su) + v::dot(&r, &d[2][0]);
        let j01 = v::dot(&su, &sv) + v::dot(&r, &d[1][1]);
        let j11 = v::dot(&sv, &sv) + v::dot(&r, &d[0][2]);
        let det = j00 * j11 - j01 * j01;
        if det.abs() < 1e-300 {
            break;
        }
        let du = -(j11 * f - j01 * g) / det;
        let dv = -(j00 * g - j01 * f) / det;
        let mut un = step_u(u + du);
        let mut vn = step_v(vv + dv);
        if v::dist(&point(s, un, vn), &p) > v::len(&r) * (1.0 + 1e-12) {
            un = step_u(u + du / 2.0);
            vn = step_v(vv + dv / 2.0);
        }
        let moved = (un - u).abs().min(if wrap_u { (ub - ua) - (un - u).abs() } else { f64::INFINITY }) / (ub - ua)
            + (vn - vv).abs().min(if wrap_v { (vb - va) - (vn - vv).abs() } else { f64::INFINITY }) / (vb - va);
        u = un;
        vv = vn;
        if moved < 1e-15 {
            break;
        }
    }
    let q = point(s, u, vv);
    let d = v::dist(&q, &p);
    if d <= bd { (u, vv, q, d) } else { (bu, bv, point(s, bu, bv), bd) }
}

/// The parameter lines of a grid per knot span from the second-derivative bound (n >= h·sqrt(M/(4·tol))).
fn span_params(s: &Surface, dir: char, tol: f64, max_per_span: usize) -> Vec<f64> {
    let knots = if dir == 'u' { &s.knots_u } else { &s.knots_v };
    let ks: Vec<f64> = crate::nurbs_basis::distinct_knots(knots, crate::nurbs_basis::KTOL).into_iter().map(|(u, _)| u).collect();
    let (oa, ob) = if dir == 'u' { domain_v(s) } else { domain_u(s) };
    let deg = if dir == 'u' { s.deg_u } else { s.deg_v };
    let mut out = vec![ks[0]];
    for k in 0..ks.len().saturating_sub(1) {
        let (a, b) = (ks[k], ks[k + 1]);
        let h = b - a;
        let mut m = 0.0_f64;
        if deg > 1 {
            for i in 0..=4 {
                for j in 0..=6 {
                    let t = a + h * i as f64 / 4.0;
                    let o = oa + (ob - oa) * j as f64 / 6.0;
                    let d = derivs(s, t, o, 2);
                    let q = if dir == 'u' { d[2][0] } else { d[0][2] };
                    m = m.max(v::len(&q));
                }
            }
        }
        let n = if deg > 1 { ((h * (m / (4.0 * tol)).sqrt()).ceil() as usize).clamp(2, max_per_span) } else { 1 };
        for i in 1..=n {
            out.push(a + h * i as f64 / n as f64);
        }
    }
    out
}

pub struct Tess {
    pub positions: Vec<[f64; 3]>,
    pub normals: Vec<[f64; 3]>,
    pub uvs: Vec<[f64; 2]>,
    pub indices: Vec<u32>,
    pub nu: usize,
    pub nv: usize,
    pub u_params: Vec<f64>,
    pub v_params: Vec<f64>,
    pub k: Option<Vec<f64>>,
    pub h: Option<Vec<f64>>,
}

/// `tessellate(s, {tol, maxPerSpan, curvature})`: a parameter grid with analytic normals and the triangle indices.
pub fn tessellate(s: &Surface, tol: f64, max_per_span: usize, with_k: bool) -> Tess {
    let up = span_params(s, 'u', tol, max_per_span);
    let vp = span_params(s, 'v', tol, max_per_span);
    let (nu, nv) = (up.len(), vp.len());
    let mut positions = Vec::with_capacity(nu * nv);
    let mut normals = Vec::with_capacity(nu * nv);
    let mut uvs = Vec::with_capacity(nu * nv);
    let (mut kk, mut hh) = if with_k { (Some(Vec::with_capacity(nu * nv)), Some(Vec::with_capacity(nu * nv))) } else { (None, None) };
    for i in 0..nu {
        for j in 0..nv {
            positions.push(point(s, up[i], vp[j]));
            normals.push(normal(s, up[i], vp[j]));
            uvs.push([up[i], vp[j]]);
            if with_k {
                let c = curvature(s, up[i], vp[j]);
                if let Some(kvec) = kk.as_mut() {
                    kvec.push(c.k);
                }
                if let Some(hvec) = hh.as_mut() {
                    hvec.push(c.h);
                }
            }
        }
    }
    let mut indices: Vec<u32> = Vec::with_capacity((nu - 1) * (nv - 1) * 6);
    for i in 0..nu.saturating_sub(1) {
        for j in 0..nv.saturating_sub(1) {
            let a = (i * nv + j) as u32;
            let b = a + nv as u32;
            let c = b + 1;
            let d = a + 1;
            indices.extend([a, b, c, a, c, d]);
        }
    }
    Tess { positions, normals, uvs, indices, nu, nv, u_params: up, v_params: vp, k: kk, h: hh }
}
