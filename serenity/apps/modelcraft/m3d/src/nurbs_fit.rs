//! nurbs/fit.js — cc-nurbs (0.8 SU.747b): curves through or near points (Piegl & Tiller § 9.2 chords/averaging/A9.1 and
//! § 9.4.1 least squares with the ends fixed). This first part ports params, averagedKnots, interpolate, fitFixedKnots,
//! approximate, deviation and rebuild; interpolateMany, fitSurfaceGrid/To, fitTo, rebuildToTolerance and
//! curveFromPolyline are open.

use crate::nurbs_basis::{basis_funs, clamped_uniform, ders_basis_funs, find_span};
use crate::nurbs_curve::{Curve, clean_curve};
use crate::nurbs_vec as v;

/// `params(Q, kind)`: parameters by chord length ('chord'), centripetal (sqrt length) or 'uniform', 0…1.
pub fn params(q: &[[f64; 3]], kind: &str) -> Vec<f64> {
    let n = q.len();
    if n < 2 {
        return vec![0.0];
    }
    let mut d = vec![0.0];
    for i in 1..n {
        let l = v::dist(&q[i], &q[i - 1]);
        let step = if kind == "uniform" {
            1.0
        } else if kind == "centripetal" {
            l.sqrt()
        } else {
            l
        };
        d.push(d[i - 1] + step);
    }
    let total = d[n - 1];
    if !(total > 0.0) {
        return (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
    }
    d.iter().map(|x| x / total).collect()
}

/// `averagedKnots(t, p, count)`: clamped knots for `count` control points from the parameters (eq. 9.8 / A9.1).
pub fn averaged_knots(t: &[f64], p: usize, count: usize) -> Vec<f64> {
    let mut u = vec![0.0; p + 1];
    let inner = count.saturating_sub(p + 1);
    if t.len() == count {
        for j in 1..=inner {
            let mut s = 0.0;
            for i in j..j + p {
                s += t.get(i).copied().unwrap_or(0.0);
            }
            u.push(s / p as f64);
        }
    } else {
        let d = t.len() as f64 / (count - p) as f64;
        for j in 1..=inner {
            let fi = (j as f64 * d).floor();
            let i = fi as usize;
            let a = j as f64 * d - fi;
            let lo = t.get(i.saturating_sub(1)).copied().unwrap_or(0.0);
            let hi = t.get(i).copied().unwrap_or(0.0);
            u.push((1.0 - a) * lo + a * hi);
        }
    }
    u.extend(vec![1.0; p + 1]);
    u
}

fn row_at(p: usize, u: &[f64], n: usize, x: f64, der: usize) -> Vec<f64> {
    let mut row = vec![0.0; n + 1];
    let k = find_span(n, p, x, u);
    let nb = if der > 0 { ders_basis_funs(k, x, p, der, u).get(der).cloned().unwrap_or_default() } else { basis_funs(k, x, p, u) };
    for j in 0..=p {
        if let Some(r) = row.get_mut(k - p + j) {
            *r = nb.get(j).copied().unwrap_or(0.0);
        }
    }
    row
}

/// `interpolate(Q, p, {kind, params, d0, d1})`: a curve through every point (end derivatives add one row each).
pub fn interpolate(
    q: &[[f64; 3]],
    p: usize,
    kind: &str,
    params_in: Option<&[f64]>,
    d0: Option<[f64; 3]>,
    d1: Option<[f64; 3]>,
) -> Result<Curve, &'static str> {
    let m = q.len();
    if m < 2 {
        return Err("nurbs.err.cv_count");
    }
    let t: Vec<f64> = match params_in {
        Some(t) => t.to_vec(),
        None => params(q, kind),
    };
    let count = m + usize::from(d0.is_some()) + usize::from(d1.is_some());
    let deg = p.min(count - 1);
    let mut tk: Vec<f64> = Vec::new();
    if d0.is_some() {
        tk.push(t[0]);
    }
    tk.extend_from_slice(&t);
    if d1.is_some() {
        tk.push(t[m - 1]);
    }
    let u = averaged_knots(&tk, deg, count);
    let n = count - 1;
    let mut a: Vec<Vec<f64>> = Vec::new();
    let mut b: Vec<Vec<f64>> = Vec::new();
    for (i, pt) in q.iter().enumerate() {
        a.push(row_at(deg, &u, n, t[i], 0));
        b.push(vec![pt[0], pt[1], pt[2]]);
        if i == 0
            && let Some(d) = d0
        {
            a.push(row_at(deg, &u, n, t[0], 1));
            b.push(vec![d[0], d[1], d[2]]);
        }
        if i == m - 1
            && let Some(d) = d1
        {
            a.push(row_at(deg, &u, n, t[m - 1], 1));
            b.push(vec![d[0], d[1], d[2]]);
        }
    }
    let pmat = v::solve(&a, &b).ok_or("nurbs.err.fit_singular")?;
    let cvs: Vec<[f64; 3]> = pmat.iter().map(|r| [r[0], r[1], r.get(2).copied().unwrap_or(0.0)]).collect();
    clean_curve(deg as i64, &u, &cvs, None, crate::nurbs_curve::MAX_CVS, crate::nurbs_curve::MAX_DEG)
}

/// `fitFixedKnots(Q, t, p, U, {fixEnds})`: least squares with the given knots (ends fixed by default).
pub fn fit_fixed_knots(q: &[[f64; 3]], t: &[f64], p: usize, u: &[f64], fix_ends: bool) -> Result<Curve, &'static str> {
    let n = u.len() as i64 - p as i64 - 2;
    if n < 0 {
        return Err("nurbs.err.fit_singular");
    }
    let n = n as usize;
    let m = q.len().saturating_sub(1);
    let mut pts: Vec<Option<[f64; 3]>> = vec![None; n + 1];
    if fix_ends {
        pts[0] = Some(q[0]);
        pts[n] = Some(q[m]);
    }
    let lo = if fix_ends { 1 } else { 0 };
    let hi = if fix_ends { n.saturating_sub(1) } else { n };
    let k = hi as i64 - lo as i64 + 1;
    if k <= 0 {
        let cvs: Vec<[f64; 3]> = (0..=n).map(|i| pts[i].unwrap_or_else(|| q[(i * m / n.max(1)).min(m)])).collect();
        return clean_curve(p as i64, u, &cvs, None, crate::nurbs_curve::MAX_CVS, crate::nurbs_curve::MAX_DEG);
    }
    let k = k as usize;
    let mut ntn = vec![vec![0.0_f64; k]; k];
    let mut ntr = vec![[0.0_f64; 3]; k];
    for i in 0..=m {
        if fix_ends && (i == 0 || i == m) {
            continue;
        }
        let row = row_at(p, u, n, t[i], 0);
        let mut r = q[i];
        if fix_ends {
            let p0 = pts[0].unwrap_or([0.0; 3]);
            let pn = pts[n].unwrap_or([0.0; 3]);
            let c0 = row[0];
            let cn = row[n];
            r = [r[0] - p0[0] * c0 - pn[0] * cn, r[1] - p0[1] * c0 - pn[1] * cn, r[2] - p0[2] * c0 - pn[2] * cn];
        }
        for a in lo..=hi {
            let ra = row[a];
            if ra == 0.0 {
                continue;
            }
            for b in lo..=hi {
                let rb = row[b];
                if rb != 0.0 {
                    ntn[a - lo][b - lo] += ra * rb;
                }
            }
            for d in 0..3 {
                ntr[a - lo][d] += ra * r[d];
            }
        }
    }
    for a in 0..k {
        if ntn[a][a] < 1e-12 {
            ntn[a][a] += 2e-6;
            if a > 0 {
                ntn[a][a - 1] -= 1e-6;
            }
            if a + 1 < k {
                ntn[a][a + 1] -= 1e-6;
            }
        }
    }
    let ntrv: Vec<Vec<f64>> = ntr.iter().map(|r| r.to_vec()).collect();
    let x = v::solve(&ntn, &ntrv).ok_or("nurbs.err.fit_singular")?;
    for a in lo..=hi {
        let r = &x[a - lo];
        pts[a] = Some([r[0], r[1], r.get(2).copied().unwrap_or(0.0)]);
    }
    let cvs: Vec<[f64; 3]> = (0..=n).map(|i| pts[i].unwrap_or_else(|| q[(i * m / n.max(1)).min(m)])).collect();
    clean_curve(p as i64, u, &cvs, None, crate::nurbs_curve::MAX_CVS, crate::nurbs_curve::MAX_DEG)
}

/// `approximate(Q, p, count, {kind, params, knots})`: least squares with `count` control points, ends on the ends.
pub fn approximate(
    q: &[[f64; 3]],
    p: usize,
    count: usize,
    kind: &str,
    params_in: Option<&[f64]>,
    knots: Option<&[f64]>,
) -> Result<Curve, &'static str> {
    if count > q.len() {
        return Err("nurbs.err.cv_count");
    }
    let deg = p.min(count.saturating_sub(1));
    let t: Vec<f64> = match params_in {
        Some(t) => t.to_vec(),
        None => params(q, kind),
    };
    let u = match knots {
        Some(u) => u.to_vec(),
        None => averaged_knots(&t, deg, count),
    };
    fit_fixed_knots(q, &t, deg, &u, true)
}

pub struct FitDeviation {
    pub max: f64,
    pub mean: f64,
    pub at: usize,
}

/// `deviation(c, Q)`: closest-point distance of each point to the curve.
pub fn deviation(c: &Curve, q: &[[f64; 3]]) -> FitDeviation {
    let mut max = 0.0;
    let mut sum = 0.0;
    let mut at = 0;
    for (i, pt) in q.iter().enumerate() {
        let d = crate::nurbs_curve::closest_param(c, *pt, None).2;
        sum += d;
        if d > max {
            max = d;
            at = i;
        }
    }
    FitDeviation { max, mean: if q.is_empty() { 0.0 } else { sum / q.len() as f64 }, at }
}

/// `rebuild(c, count, p, {samples})`: the same shape sampled and least-squares fitted on clamped uniform knots.
pub fn rebuild(c: &Curve, count: usize, p: usize, samples: Option<usize>) -> Result<(Curve, FitDeviation), &'static str> {
    let (a, b) = crate::nurbs_curve::domain(c);
    let s = samples.unwrap_or(0).max(count * 4).max(32);
    let mut q = Vec::new();
    let mut t = Vec::new();
    for i in 0..=s {
        let u = a + (b - a) * i as f64 / s as f64;
        q.push(crate::nurbs_curve::point(c, u));
        t.push(i as f64 / s as f64);
    }
    let deg = p.min(count.saturating_sub(1));
    let knots = clamped_uniform(count, deg, 0.0, 1.0);
    let out = approximate(&q, deg, count, "chord", Some(&t), Some(&knots))?;
    let mut mm = Vec::with_capacity(s);
    for i in 0..s {
        mm.push(crate::nurbs_curve::point(c, a + (b - a) * (i as f64 + 0.5) / s as f64));
    }
    let dev = deviation(&out, &mm);
    Ok((out, dev))
}

/// `interpolateMany(lists, t, p, {d0, d1})`: one interpolation matrix for many homogeneous point lists (the columns
/// of a net); `rows[k]` are list k's control points.
pub struct InterpMany {
    pub deg: usize,
    pub knots: Vec<f64>,
    pub rows: Vec<Vec<[f64; 4]>>,
}

pub fn interpolate_many(
    lists: &[Vec<[f64; 4]>],
    t: &[f64],
    p: usize,
    d0: Option<&[[f64; 4]]>,
    d1: Option<&[[f64; 4]]>,
) -> Result<InterpMany, &'static str> {
    let m = t.len();
    if lists.is_empty() || m == 0 {
        return Err("nurbs.err.cv_count");
    }
    let count = m + usize::from(d0.is_some()) + usize::from(d1.is_some());
    let deg = p.min(count.saturating_sub(1));
    let mut tk: Vec<f64> = Vec::new();
    if d0.is_some() {
        tk.push(t[0]);
    }
    tk.extend_from_slice(t);
    if d1.is_some() {
        tk.push(t[m - 1]);
    }
    let u = averaged_knots(&tk, deg, count);
    let n = count - 1;
    let mut a: Vec<Vec<f64>> = Vec::new();
    let mut b: Vec<Vec<f64>> = Vec::new();
    for i in 0..m {
        a.push(row_at(deg, &u, n, t[i], 0));
        let mut row = Vec::new();
        for l in lists {
            row.extend_from_slice(&l[i]);
        }
        b.push(row);
        if i == 0
            && let Some(d) = d0
        {
            a.push(row_at(deg, &u, n, t[0], 1));
            let mut row = Vec::new();
            for q in d {
                row.extend_from_slice(q);
            }
            b.push(row);
        }
        if i == m - 1
            && let Some(d) = d1
        {
            a.push(row_at(deg, &u, n, t[m - 1], 1));
            let mut row = Vec::new();
            for q in d {
                row.extend_from_slice(q);
            }
            b.push(row);
        }
    }
    let x = v::solve(&a, &b).ok_or("nurbs.err.fit_singular")?;
    let rows: Vec<Vec<[f64; 4]>> = (0..lists.len())
        .map(|k| {
            x.iter()
                .map(|r| {
                    let b = k * 4;
                    [r[b], r[b + 1], r[b + 2], r[b + 3]]
                })
                .collect()
        })
        .collect();
    Ok(InterpMany { deg, knots: u, rows })
}

fn lsq_many(lists: &[Vec<[f64; 4]>], t: &[f64], p: usize, u: &[f64]) -> Result<Vec<Vec<[f64; 4]>>, &'static str> {
    let n = u.len() as i64 - p as i64 - 2;
    if n < 0 {
        return Err("nurbs.err.fit_singular");
    }
    let n = n as usize;
    let m = t.len().saturating_sub(1);
    if n == 1 {
        // both ends fixed: the two control points are the first and last points
        return Ok(lists.iter().map(|l| vec![l[0], l[m]]).collect());
    }
    if n == m {
        let a: Vec<Vec<f64>> = t.iter().map(|&x| row_at(p, u, n, x, 0)).collect();
        let mut b: Vec<Vec<f64>> = Vec::new();
        for i in 0..t.len() {
            let mut row = Vec::new();
            for l in lists {
                row.extend_from_slice(&l[i]);
            }
            b.push(row);
        }
        let x = v::solve(&a, &b).ok_or("nurbs.err.fit_singular")?;
        return Ok((0..lists.len())
            .map(|k| {
                x.iter()
                    .map(|r| {
                        let b = k * 4;
                        [r[b], r[b + 1], r[b + 2], r[b + 3]]
                    })
                    .collect()
            })
            .collect());
    }
    let k = n.saturating_sub(1);
    let rows: Vec<Vec<f64>> = (1..m).map(|i| row_at(p, u, n, t[i], 0)).collect();
    let mut ntn = vec![vec![0.0_f64; k]; k];
    for a in 0..k {
        for b in 0..k {
            let mut s = 0.0;
            for r in &rows {
                s += r.get(a + 1).copied().unwrap_or(0.0) * r.get(b + 1).copied().unwrap_or(0.0);
            }
            ntn[a][b] = s;
        }
        if ntn[a][a] < 1e-12 {
            ntn[a][a] = 1e-12;
        }
    }
    let dim = 4;
    let mut rhs = vec![vec![0.0_f64; lists.len() * dim]; k];
    for (ii, r) in rows.iter().enumerate() {
        let i = ii + 1;
        for (li, l) in lists.iter().enumerate() {
            for d in 0..dim {
                let rv = l[i][d] - r.first().copied().unwrap_or(0.0) * l[0][d] - r.get(n).copied().unwrap_or(0.0) * l[m][d];
                for a in 0..k {
                    if let Some(&ra) = r.get(a + 1) {
                        rhs[a][li * dim + d] += ra * rv;
                    }
                }
            }
        }
    }
    let x = v::solve(&ntn, &rhs).ok_or("nurbs.err.fit_singular")?;
    Ok((0..lists.len())
        .map(|li| {
            let mut out = Vec::new();
            out.push(lists[li][0]);
            for r in &x {
                let b = li * dim;
                out.push([r[b], r[b + 1], r[b + 2], r[b + 3]]);
            }
            out.push(lists[li][m]);
            out
        })
        .collect())
}

/// `fitSurfaceGrid(Q, tu, tv, du, dv, Ku, Kv)`: tensor least squares over a grid of points (rows along v, then columns
/// along u), corners on the grid's corners.
pub fn fit_surface_grid(
    q: &[Vec<[f64; 3]>],
    tu: &[f64],
    tv: &[f64],
    du: usize,
    dv: usize,
    ku: &[f64],
    kv: &[f64],
) -> Result<crate::nurbs_surface::Surface, &'static str> {
    let lists_v: Vec<Vec<[f64; 4]>> = q.iter().map(|row| row.iter().map(|p| [p[0], p[1], p[2], 1.0]).collect()).collect();
    let rows_v = lsq_many(&lists_v, tv, dv, kv)?;
    let nvc = rows_v[0].len();
    let cols: Vec<Vec<[f64; 4]>> = (0..nvc).map(|j| rows_v.iter().map(|r| r[j]).collect()).collect();
    let cols_u = lsq_many(&cols, tu, du, ku)?;
    let nuc = cols_u[0].len();
    let cvs: Vec<Vec<[f64; 3]>> = (0..nuc)
        .map(|i| {
            (0..nvc)
                .map(|j| {
                    let p = cols_u[j][i];
                    [p[0], p[1], p[2]]
                })
                .collect()
        })
        .collect();
    Ok(crate::nurbs_surface::Surface { deg_u: du, deg_v: dv, knots_u: ku.to_vec(), knots_v: kv.to_vec(), cvs, w: None })
}

/// `fitSurfaceTo(f, du, dv, tol, {maxCvs, samples, start})`: fit f(u, v) on [0, 1]², refining the control counts until
/// the sampled deviation is within tol.
pub fn fit_surface_to(
    f: &dyn Fn(f64, f64) -> [f64; 3],
    du: usize,
    dv: usize,
    tol: f64,
    max_cvs: usize,
    samples: usize,
    start: Option<(usize, usize)>,
) -> Result<(crate::nurbs_surface::Surface, f64), &'static str> {
    let (mut nu, mut nv) = match start {
        Some((a, b)) => (a.max(du + 1), b.max(dv + 1)),
        None => (du + 1, dv + 1),
    };
    loop {
        let su = (nu * samples).max(12);
        let sv = (nv * samples).max(12);
        let tu: Vec<f64> = (0..=su).map(|i| i as f64 / su as f64).collect();
        let tv: Vec<f64> = (0..=sv).map(|j| j as f64 / sv as f64).collect();
        let q: Vec<Vec<[f64; 3]>> = tu.iter().map(|&u| tv.iter().map(|&v| f(u, v)).collect()).collect();
        let s = fit_surface_grid(&q, &tu, &tv, du, dv, &clamped_uniform(nu, du, 0.0, 1.0), &clamped_uniform(nv, dv, 0.0, 1.0))?;
        let eval = |u: f64, v: f64| crate::nurbs_surface::point(&s, u, v);
        let mut max_u = 0.0_f64;
        let mut max_v = 0.0_f64;
        for i in 0..su {
            for j in (0..=sv).step_by((sv >> 3).max(1)) {
                let u = (i as f64 + 0.5) / su as f64;
                let d = v::dist(&eval(u, tv[j]), &f(u, tv[j]));
                if d > max_u {
                    max_u = d;
                }
            }
        }
        for j in 0..sv {
            for i in (0..=su).step_by((su >> 3).max(1)) {
                let v = (j as f64 + 0.5) / sv as f64;
                let d = v::dist(&eval(tu[i], v), &f(tu[i], v));
                if d > max_v {
                    max_v = d;
                }
            }
        }
        let mut mid = 0.0_f64;
        for i in (0..su).step_by((su >> 3).max(1)) {
            for j in (0..sv).step_by((sv >> 3).max(1)) {
                let u = (i as f64 + 0.5) / su as f64;
                let v = (j as f64 + 0.5) / sv as f64;
                let d = v::dist(&eval(u, v), &f(u, v));
                if d > mid {
                    mid = d;
                }
            }
        }
        let dev = max_u.max(max_v).max(mid);
        if dev <= tol || (nu >= max_cvs && nv >= max_cvs) {
            return Ok((s, dev));
        }
        let (nu0, nv0) = (nu, nv);
        if max_u >= max_v * 0.5 && nu < max_cvs {
            nu = max_cvs.min((nu as f64 * 1.5).ceil() as usize + 1);
        }
        if max_v >= max_u * 0.5 && nv < max_cvs {
            nv = max_cvs.min((nv as f64 * 1.5).ceil() as usize + 1);
        }
        if nu == nu0 && nv == nv0 {
            if nu < max_cvs {
                nu = max_cvs.min((nu as f64 * 1.5).ceil() as usize + 1);
            } else {
                nv = max_cvs.min((nv as f64 * 1.5).ceil() as usize + 1);
            }
        }
    }
}

/// `fitTo(f, p, tol, {maxCvs, samples, start})`: fit f(t) on [0, 1], refining the control count until the sampled
/// deviation is within tol.
pub fn fit_to(
    f: &dyn Fn(f64) -> [f64; 3],
    p: usize,
    tol: f64,
    max_cvs: usize,
    samples: usize,
    start: Option<usize>,
) -> Result<(Curve, f64), &'static str> {
    let mut count = (p + 1).max(start.unwrap_or(p + 1));
    loop {
        let s = (count * samples).max(24);
        let t: Vec<f64> = (0..=s).map(|i| i as f64 / s as f64).collect();
        let q: Vec<[f64; 3]> = t.iter().map(|&x| f(x)).collect();
        let c = fit_fixed_knots(&q, &t, p, &clamped_uniform(count, p, 0.0, 1.0), true)?;
        let mut max = 0.0_f64;
        for i in 0..s {
            let x = (i as f64 + 0.5) / s as f64;
            let d = v::dist(&crate::nurbs_curve::point(&c, x), &f(x));
            if d > max {
                max = d;
            }
        }
        if max <= tol || count >= max_cvs {
            return Ok((c, max));
        }
        count = max_cvs.min((count as f64 * 1.5).ceil() as usize + 1);
    }
}

/// Interior parameters where the curve turns a corner (the tangent jumps by more than `angle` radians).
pub fn corners(c: &Curve, angle: f64) -> Vec<f64> {
    let (a, b) = crate::nurbs_curve::domain(c);
    let mut vals: Vec<f64> = c.knots.iter().copied().filter(|u| *u > a && *u < b).collect();
    vals.sort_by(|x, y| x.partial_cmp(y).unwrap_or(core::cmp::Ordering::Equal));
    vals.dedup_by(|x, y| x == y);
    let mut out = Vec::new();
    for u in vals {
        let count = c.knots.iter().filter(|k| **k == u).count();
        if count < c.deg {
            continue;
        }
        let Ok((l, r)) = crate::nurbs_curve::split(c, u) else { continue };
        let (la, lb) = crate::nurbs_curve::domain(&l);
        let (ra, _) = crate::nurbs_curve::domain(&r);
        let d0 = crate::nurbs_curve::derivs(&l, lb, 1);
        let d1 = crate::nurbs_curve::derivs(&r, ra, 1);
        let (v0, v1) = (d0[1], d1[1]);
        let n = v::len(&v0) * v::len(&v1);
        if n > 0.0 {
            let ang = v::len(&v::cross(v0, v1)).atan2(v::dot(&v0, &v1));
            if ang > angle {
                out.push(u);
            }
            let _ = la;
        }
    }
    out.sort_by(|x, y| x.partial_cmp(y).unwrap_or(core::cmp::Ordering::Equal));
    out
}

/// Do the points run along the straight segment from the first to the last (within tol, never turning back)? → the
/// furthest, or None.
fn straightness(q: &[[f64; 3]], tol: f64) -> Option<f64> {
    let a = q[0];
    let b = q[q.len() - 1];
    let d = v::sub(&b, &a);
    let l = v::len(&d);
    if !(l > tol) {
        return None;
    }
    let e = v::mul(&d, 1.0 / l);
    let mut max = 0.0_f64;
    let mut last = -tol;
    for pt in q {
        let v = v::sub(pt, &a);
        let s = v::dot(&v, &e);
        let off = v::len(&v::sub(&v, &v::mul(&e, s)));
        if off > tol || s < last - tol || s > l + tol {
            return None;
        }
        last = last.max(s);
        max = max.max(off);
    }
    Some(max)
}

/// `curveFromPolyline(points, tol, {corner})`: a line, or a smooth curve through the points' run, split at corners.
/// This port keeps corners and straight runs, interpolating each smooth run at degree 3; the JS's rebuild-to-tolerance
/// pass (rebuildToTolerance/rebuildSmooth) is open.
pub fn curve_from_polyline(points: &[[f64; 3]], tol: f64, corner: f64) -> Result<(Curve, f64), &'static str> {
    let mut q: Vec<[f64; 3]> = Vec::new();
    for p in points {
        if q.last().map_or(true, |last| v::dist(p, last) > 1e-9) {
            q.push(*p);
        }
    }
    if q.len() < 2 {
        return Err("nurbs.err.cv_count");
    }
    let turn = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| -> f64 {
        let x = v::sub(&b, &a);
        let y = v::sub(&c, &b);
        v::len(&v::cross([x[0], x[1], x[2]], [y[0], y[1], y[2]])).atan2(v::dot(&x, &y))
    };
    let closed = q.len() > 3 && v::dist(&q[0], &q[q.len() - 1]) <= tol / 10.0_f64.max(1e-9);
    if closed {
        let ring: Vec<[f64; 3]> = q[..q.len() - 1].to_vec();
        let n = ring.len();
        let at = (0..n).find(|&i| {
            let prev = ring[(i + n - 1) % n];
            let next = ring[(i + 1) % n];
            turn(prev, ring[i], next) > corner
        });
        if let Some(at) = at
            && at > 0
        {
            let mut turned: Vec<[f64; 3]> = ring[at..].to_vec();
            turned.extend_from_slice(&ring[..at]);
            let first = turned[0];
            turned.push(first);
            q = turned;
        }
    }
    let mut pieces: Vec<Vec<[f64; 3]>> = vec![vec![q[0]]];
    for i in 1..q.len() {
        if let Some(last) = pieces.last_mut() {
            last.push(q[i]);
        }
        if i + 1 < q.len() && turn(q[i - 1], q[i], q[i + 1]) > corner {
            pieces.push(vec![q[i]]);
        }
    }
    let mut max_dev = 0.0_f64;
    let mut done: Vec<Curve> = Vec::new();
    for p in &pieces {
        if p.len() == 2 {
            done.push(crate::nurbs_curve::line(p[0], p[p.len() - 1]));
            continue;
        }
        if let Some(d) = straightness(p, tol) {
            max_dev = max_dev.max(d);
            done.push(crate::nurbs_curve::line(p[0], p[p.len() - 1]));
            continue;
        }
        let smooth_seam = closed && pieces.len() == 1;
        let t = params(p, "chord");
        let n = p.len() - 1;
        let seam = if smooth_seam {
            let a = v::sub(&p[1], &p[n - 1]);
            let denom = t[1] + 1.0 - t[n - 1];
            let s = v::mul(&a, 1.0 / denom);
            Some([s[0], s[1], s[2]])
        } else {
            None
        };
        let c = interpolate(p, 3, "chord", Some(&t), seam, seam)?;
        let dev = deviation(&c, p);
        max_dev = max_dev.max(dev.max);
        done.push(c);
    }
    let curve = if done.len() > 1 { crate::nurbs_curve::join(&done, tol.max(1e-6))? } else { done.remove(0) };
    Ok((curve, max_dev))
}
