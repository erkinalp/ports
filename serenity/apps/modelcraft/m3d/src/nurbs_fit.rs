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
