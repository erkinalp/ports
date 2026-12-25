//! drafting-spline.js — the smooth curve of a drafting spline (MW.660). No DOM (the JavaScript 0.16.0
//! `app/drafting-spline.js`). Plan millimetres.
//!
//! A spline is made from the points a person placed, in one of two modes:
//!   'control'  the points are the control points of a uniform cubic B-spline (an open one starts and ends on its end points)
//!   'through'  the curve passes through every point: a cubic spline with centripetal parameters, curvature zero at the free ends
//! and may be closed (a cut piece is 'exact': see MW.717 below). Either way the result is ONE clamped B-spline
//! `{ degree, ctrl, knots }`, so drawing, IFC, DXF and Convert all read the same exact curve.
//!
//!   splineCurve({ mode, pts, closed }) → { degree, ctrl, knots } | null     evalCurve(curve, u) → [x, y]
//!   sampleCurve(curve, tol) → { pts, us }     chords that stay within tol of the curve
//!   curvePieces(curve, spacing) → [[x, y]…]   equal pieces no longer than spacing, measured along the curve, ends on it
//!   spanMids({ mode, pts, closed }) → [{ p, after }]   where a new point can be pulled out, one between each pair
//!
//! MW.717, cutting a curve where it lies (exact: knot insertion, so no point of the curve moves). A third mode 'exact' keeps
//! `{ degree, ctrl, knots }` as the definition of a cut piece:
//!   subCurve(curve, u0, u1) → curve          the part between two parameters (u0 < u1), clamped
//!   splitAt(curve, u) → [curve, curve] | null            two pieces; null at (or within 1e-6 of) an end
//!   openAt(curve, u) → curve                 a closed curve (ends meet) started again at u
//!   between(curve, u0, u1) → curve           on a closed curve, from u0 forward to u1 (over the start when u1 <= u0)
//!   curveLength(curve, u0, u1) · paramNear(curve, p) → u · intersectSpline(curve, edge) → [{ u, p, v }] sorted by u
//!       edge = { a, b } (v along a→b, may lie outside 0…1), { c, r, a0, a1 } (radians) or another curve

use crate::js;

/// `SPLINE_MODES`
pub const SPLINE_MODES: [&str; 2] = ["control", "through"];
/// `MAX_SPLINE_POINTS`
pub const MAX_SPLINE_POINTS: usize = 200;
/// `MAX_PIECES`
pub const MAX_PIECES: usize = 5000;
/// `MAX_EXACT_CTRL`
pub const MAX_EXACT_CTRL: usize = 1000;

/// A clamped B-spline: `{ degree, ctrl, knots }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub degree: usize,
    pub ctrl: Vec<[f64; 2]>,
    pub knots: Vec<f64>,
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// The knot span k with knots[k] ≤ u < knots[k + 1] (the last span for the end).
fn span_of(knots: &[f64], degree: usize, n: usize, u: f64) -> usize {
    let mut lo = degree;
    let mut hi = n.saturating_sub(1);
    while lo < hi {
        let m = (lo + hi + 1) >> 1;
        if knots.get(m).copied().unwrap_or(f64::INFINITY) <= u {
            lo = m;
        } else {
            hi = m.saturating_sub(1);
        }
    }
    lo
}

/// de Boor with one parameter per level (all the same = the point on the curve; mixed = a blossom value).
fn de_boor(c: &Curve, k: usize, args: &[f64]) -> [f64; 2] {
    let p = c.degree;
    let mut d: Vec<[f64; 2]> = (0..=p)
        .map(|j| {
            let idx = (k + j).saturating_sub(p);
            c.ctrl.get(idx).copied().unwrap_or([0.0, 0.0])
        })
        .collect();
    for r in 1..=p {
        let u = args.get(r - 1).copied().unwrap_or(0.0);
        for j in (r..=p).rev() {
            let i = (k + j).saturating_sub(p);
            let den = c.knots.get(i + p - r + 1).copied().unwrap_or(0.0) - c.knots.get(i).copied().unwrap_or(0.0);
            let a = if den > 0.0 { (u - c.knots.get(i).copied().unwrap_or(0.0)) / den } else { 0.0 };
            let prev = d.get(j - 1).copied().unwrap_or([0.0, 0.0]);
            let cur = d.get(j).copied().unwrap_or([0.0, 0.0]);
            d[j] = [(1.0 - a) * prev[0] + a * cur[0], (1.0 - a) * prev[1] + a * cur[1]];
        }
    }
    d.get(p).copied().unwrap_or([0.0, 0.0])
}

/// `evalCurve(c, u)`: the point on the curve at parameter `u`.
pub fn eval_curve(c: &Curve, u: f64) -> [f64; 2] {
    let k = span_of(&c.knots, c.degree, c.ctrl.len(), u);
    de_boor(c, k, &vec![u; c.degree])
}

/// The values of the degree+1 basis functions that are not zero at u (in span k), for d = 0, 1 or 2 derivatives.
fn basis(knots: &[f64], p: usize, k: usize, u: f64, deriv: usize) -> Vec<f64> {
    fn at(knots: &[f64], deg: usize, i: usize, k: usize, u: f64) -> f64 {
        if deg == 0 {
            return if i == k { 1.0 } else { 0.0 };
        }
        let d1 = knots.get(i + deg).copied().unwrap_or(0.0) - knots.get(i).copied().unwrap_or(0.0);
        let d2 = knots.get(i + deg + 1).copied().unwrap_or(0.0) - knots.get(i + 1).copied().unwrap_or(0.0);
        let a = if d1 > 0.0 { (u - knots.get(i).copied().unwrap_or(0.0)) / d1 * at(knots, deg - 1, i, k, u) } else { 0.0 };
        let b = if d2 > 0.0 { (knots.get(i + deg + 1).copied().unwrap_or(0.0) - u) / d2 * at(knots, deg - 1, i + 1, k, u) } else { 0.0 };
        a + b
    }
    fn der(knots: &[f64], order: usize, deg: usize, i: usize, k: usize, u: f64) -> f64 {
        if order == 0 {
            return at(knots, deg, i, k, u);
        }
        let d1 = knots.get(i + deg).copied().unwrap_or(0.0) - knots.get(i).copied().unwrap_or(0.0);
        let d2 = knots.get(i + deg + 1).copied().unwrap_or(0.0) - knots.get(i + 1).copied().unwrap_or(0.0);
        let a = if d1 > 0.0 { der(knots, order - 1, deg - 1, i, k, u) / d1 } else { 0.0 };
        let b = if d2 > 0.0 { der(knots, order - 1, deg - 1, i + 1, k, u) / d2 } else { 0.0 };
        deg as f64 * (a - b)
    }
    let mut out = Vec::with_capacity(p + 1);
    for j in 0..=p {
        out.push(der(knots, deriv, p, (k + j).saturating_sub(p), k, u));
    }
    out
}

/// Dense Gauss elimination with row pivoting: A x = b for x and y at once. None when singular.
fn solve(a: &mut [Vec<f64>], b: &mut [[f64; 2]]) -> Option<Vec<[f64; 2]>> {
    let n = a.len();
    for c in 0..n {
        let mut best = c;
        for r in (c + 1)..n {
            if a[r][c].abs() > a[best][c].abs() {
                best = r;
            }
        }
        if !(a[best][c].abs() > 1e-12) {
            return None;
        }
        a.swap(c, best);
        b.swap(c, best);
        for r in (c + 1)..n {
            let f = a[r][c] / a[c][c];
            if f == 0.0 || f.is_nan() {
                continue;
            }
            for k in c..n {
                a[r][k] -= f * a[c][k];
            }
            b[r][0] -= f * b[c][0];
            b[r][1] -= f * b[c][1];
        }
    }
    let mut x = vec![[0.0f64; 2]; n];
    for r in (0..n).rev() {
        let mut sx = b[r][0];
        let mut sy = b[r][1];
        for k in (r + 1)..n {
            sx -= a[r][k] * x[k][0];
            sy -= a[r][k] * x[k][1];
        }
        x[r] = [sx / a[r][r], sy / a[r][r]];
    }
    Some(x)
}

/// Centripetal parameters: each step the square root of the chord.
fn params(pts: &[[f64; 2]]) -> Vec<f64> {
    let mut t = vec![0.0];
    for i in 1..pts.len() {
        let next = t[i - 1] + dist(pts[i - 1], pts[i]).sqrt();
        t.push(next);
    }
    t
}

fn clamped_uniform(n: usize, p: usize) -> Vec<f64> {
    let mut knots = Vec::new();
    for i in 0..(n + p + 1) {
        let v = (i as isize - p as isize).clamp(0, (n as isize - p as isize).max(0));
        knots.push(v as f64);
    }
    knots
}

/// A periodic cubic B-spline (control points q, breaks t0 … tn with tn = one period) re-expressed as a clamped one.
fn clamp_periodic(q: &[[f64; 2]], t: &[f64]) -> Curve {
    let n = q.len();
    let period = t.get(n).copied().unwrap_or(0.0) - t.first().copied().unwrap_or(0.0);
    let at = |i: isize| -> f64 {
        let nn = n as isize;
        let idx = i.rem_euclid(nn.max(1)) as usize;
        let cycles = (i.div_euclid(nn.max(1))) as f64;
        t.get(idx).copied().unwrap_or(0.0) + cycles * period
    };
    let mut knots = Vec::new();
    for i in -3isize..=(n as isize + 3) {
        knots.push(at(i));
    }
    let mut wide_ctrl = q.to_vec();
    for j in 0..3 {
        wide_ctrl.push(q[j % n]);
    }
    let wide = Curve { degree: 3, ctrl: wide_ctrl, knots };
    let mut ctrl: Vec<[f64; 2]> = Vec::new();
    let mut out = vec![t[0], t[0], t[0], t[0]];
    for s in 0..n {
        let a = t[s];
        let b = t[s + 1];
        let k = s + 3;
        if s == 0 {
            ctrl.push(de_boor(&wide, k, &[a, a, a]));
        }
        ctrl.push(de_boor(&wide, k, &[a, a, b]));
        ctrl.push(de_boor(&wide, k, &[a, b, b]));
        ctrl.push(de_boor(&wide, k, &[b, b, b]));
        out.push(b);
        out.push(b);
        out.push(b);
    }
    out.push(t[n]);
    Curve { degree: 3, ctrl, knots: out }
}

fn control_curve(p: &[[f64; 2]], closed: bool) -> Curve {
    let n = p.len();
    if closed {
        let t: Vec<f64> = (0..=n).map(|i| i as f64).collect();
        return clamp_periodic(p, &t);
    }
    let degree = p.len().saturating_sub(1).min(3);
    Curve { degree, ctrl: p.to_vec(), knots: clamped_uniform(n, degree) }
}

fn through_curve(p: &[[f64; 2]], closed: bool) -> Option<Curve> {
    let n = p.len();
    if !closed {
        if n == 2 {
            return Some(Curve { degree: 1, ctrl: p.to_vec(), knots: vec![0.0, 0.0, 1.0, 1.0] });
        }
        let t = params(p);
        let m = n + 2;
        let end = t[n - 1];
        let mut knots = vec![0.0, 0.0, 0.0];
        knots.extend_from_slice(&t);
        knots.extend_from_slice(&[end, end, end]);
        let mut a: Vec<Vec<f64>> = Vec::new();
        let mut b: Vec<[f64; 2]> = Vec::new();
        let mut row = |u: f64, deriv: usize, value: [f64; 2]| {
            let k = span_of(&knots, 3, m, u);
            let nn = basis(&knots, 3, k, u, deriv);
            let mut r = vec![0.0; m];
            for j in 0..=3 {
                let idx = k as isize - 3 + j as isize;
                if idx >= 0 && (idx as usize) < m {
                    r[idx as usize] = nn.get(j).copied().unwrap_or(0.0);
                }
            }
            a.push(r);
            b.push(value);
        };
        row(0.0, 0, p[0]);
        row(0.0, 2, [0.0, 0.0]);
        for i in 1..(n - 1) {
            row(t[i], 0, p[i]);
        }
        row(end, 2, [0.0, 0.0]);
        row(end, 0, p[n - 1]);
        let ctrl = solve(&mut a, &mut b)?;
        return Some(Curve { degree: 3, ctrl, knots });
    }
    let mut pp = p.to_vec();
    pp.push(p[0]);
    let t = params(&pp);
    let period = t[n];
    let at = |i: isize| -> f64 {
        let nn = n as isize;
        let idx = i.rem_euclid(nn.max(1)) as usize;
        let cycles = (i.div_euclid(nn.max(1))) as f64;
        t.get(idx).copied().unwrap_or(0.0) + cycles * period
    };
    let mut knots = Vec::new();
    for i in -3isize..=(n as isize + 3) {
        knots.push(at(i));
    }
    let mut a: Vec<Vec<f64>> = Vec::new();
    let mut b: Vec<[f64; 2]> = Vec::new();
    for s in 0..n {
        let nn = basis(&knots, 3, s + 3, t[s], 0);
        let mut r = vec![0.0; n];
        for j in 0..=3 {
            r[(s + j) % n] += nn.get(j).copied().unwrap_or(0.0);
        }
        a.push(r);
        b.push(p[s]);
    }
    let q = solve(&mut a, &mut b)?;
    Some(clamp_periodic(&q, &t))
}

/// MW.717: the curve an 'exact' spline keeps, checked (degree 1 to 3, one clamped knot vector); None when damaged.
pub fn exact_curve(degree: f64, ctrl: &[[f64; 2]], knots: &[f64]) -> Option<Curve> {
    let n = ctrl.len();
    if !(degree.is_finite() && degree.fract() == 0.0 && (1.0..=3.0).contains(&degree)) {
        return None;
    }
    let p = degree as usize;
    if !(n > p && n <= MAX_EXACT_CTRL) || knots.len() != n + p + 1 {
        return None;
    }
    if !ctrl.iter().all(|q| q[0].is_finite() && q[1].is_finite()) {
        return None;
    }
    for (i, k) in knots.iter().enumerate() {
        if !k.is_finite() || (i > 0 && *k < knots[i - 1]) {
            return None;
        }
    }
    if !(knots[n] > knots[p]) || knots[0] != knots[p] || knots[n] != knots[n + p] {
        return None;
    }
    for i in 1..n {
        if knots[i + p] <= knots[i] {
            return None;
        }
    }
    Some(Curve { degree: p, ctrl: ctrl.to_vec(), knots: knots.to_vec() })
}

/// `splineCurve({ mode, pts, closed, deg, knots })`: the clamped B-spline of the placed points; None when it makes no curve.
pub fn spline_curve(mode: &str, pts: &[[f64; 2]], closed: bool, deg: Option<f64>, knots: Option<&[f64]>) -> Option<Curve> {
    if mode == "exact" {
        return exact_curve(deg.unwrap_or(f64::NAN), pts, knots.unwrap_or(&[]));
    }
    let p: Vec<[f64; 2]> = pts.iter().filter(|q| q[0].is_finite() && q[1].is_finite()).copied().collect();
    if p.len() < 2 || p.len() > MAX_SPLINE_POINTS {
        return None;
    }
    let shut = closed && p.len() >= 3;
    if mode == "through" { through_curve(&p, shut) } else { Some(control_curve(&p, shut)) }
}

fn off_chord(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l2 = dx * dx + dy * dy;
    let k = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - k * dx).hypot(p[1] - a[1] - k * dy)
}

/// Chords that stay within `tol` of the curve (their points and parameters).
pub struct Sample {
    pub pts: Vec<[f64; 2]>,
    pub us: Vec<f64>,
}

/// `sampleCurve(curve, tol)`.
pub fn sample_curve(c: &Curve, tol: f64) -> Sample {
    let mut breaks: Vec<f64> = Vec::new();
    let start = c.degree.min(c.knots.len());
    let end = (c.ctrl.len() + 1).min(c.knots.len());
    for k in &c.knots[start..end] {
        if !breaks.iter().any(|b| b == k) {
            breaks.push(*k);
        }
    }
    let first = breaks.first().copied().unwrap_or(0.0);
    let mut pts = vec![eval_curve(c, first)];
    let mut us = vec![first];
    fn cut(c: &Curve, u0: f64, p0: [f64; 2], u1: f64, p1: [f64; 2], depth: usize, tol: f64, pts: &mut Vec<[f64; 2]>, us: &mut Vec<f64>) {
        let um = (u0 + u1) / 2.0;
        let pm = eval_curve(c, um);
        let flat = [eval_curve(c, (u0 + um) / 2.0), pm, eval_curve(c, (um + u1) / 2.0)].iter().all(|p| off_chord(*p, p0, p1) <= tol);
        if (flat && depth >= 2) || depth >= 9 {
            pts.push(p1);
            us.push(u1);
            return;
        }
        cut(c, u0, p0, um, pm, depth + 1, tol, pts, us);
        cut(c, um, pm, u1, p1, depth + 1, tol, pts, us);
    }
    for i in 0..breaks.len().saturating_sub(1) {
        let u0 = breaks[i];
        let u1 = breaks[i + 1];
        let p0 = *pts.last().unwrap_or(&[0.0, 0.0]);
        let p1 = eval_curve(c, u1);
        cut(c, u0, p0, u1, p1, 0, tol, &mut pts, &mut us);
    }
    Sample { pts, us }
}

/// `curvePieces(curve, spacing)`: equal pieces no longer than `spacing`, measured along the curve, ends on it.
pub fn curve_pieces(c: &Curve, spacing: f64) -> Option<Vec<[f64; 2]>> {
    if !(spacing > 0.0) {
        return None;
    }
    let s = sample_curve(c, js::min(0.01, spacing / 100.0));
    let mut acc = vec![0.0];
    for i in 1..s.pts.len() {
        let next = acc[i - 1] + dist(s.pts[i - 1], s.pts[i]);
        acc.push(next);
    }
    let l = acc.last().copied().unwrap_or(0.0);
    let nf = (l / spacing - 1e-9).ceil();
    if !(nf >= 1.0) || nf > MAX_PIECES as f64 {
        return None;
    }
    let n = nf as usize;
    let mut out = vec![s.pts[0]];
    let mut j = 1usize;
    for i in 1..n {
        let want = l * i as f64 / n as f64;
        while j < s.pts.len().saturating_sub(1) && acc.get(j).copied().unwrap_or(0.0) < want {
            j += 1;
        }
        let den = acc.get(j).copied().unwrap_or(0.0) - acc.get(j - 1).copied().unwrap_or(0.0);
        let den = if den != 0.0 && !den.is_nan() { den } else { 1.0 };
        let k = (want - acc.get(j - 1).copied().unwrap_or(0.0)) / den;
        let u0 = s.us.get(j - 1).copied().unwrap_or(0.0);
        let u1 = s.us.get(j).copied().unwrap_or(u0);
        out.push(eval_curve(c, u0 + (u1 - u0) * k));
    }
    out.push(s.pts[s.pts.len() - 1]);
    Some(out)
}

/// `spanMids({ mode, pts, closed })`: where a new point can be pulled out, one between each pair.
pub fn span_mids(mode: &str, pts: &[[f64; 2]], closed: bool) -> Vec<([f64; 2], usize)> {
    let n = pts.len();
    let spans = if closed && n >= 3 { n } else { n.saturating_sub(1) };
    let c = if mode == "through" { spline_curve(mode, pts, closed, None, None) } else { None };
    let t = match &c {
        Some(_) => {
            let mut pp = pts.to_vec();
            if closed && n >= 3 {
                pp.push(pts[0]);
            }
            Some(params(&pp))
        }
        None => None,
    };
    let mut out = Vec::with_capacity(spans);
    for i in 0..spans {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let p = match (&c, &t) {
            (Some(curve), Some(t)) if curve.degree == 3 => eval_curve(curve, (t[i] + t[i + 1]) / 2.0),
            _ => [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0],
        };
        out.push((p, i));
    }
    out
}

// ------------------------------------------------------------------------------------------------ MW.717 cutting a curve
fn range(c: &Curve) -> (f64, f64) {
    (c.knots.get(c.degree).copied().unwrap_or(0.0), c.knots.get(c.ctrl.len()).copied().unwrap_or(0.0))
}
fn snap_gap(c: &Curve) -> f64 {
    let (a, b) = range(c);
    1e-9 * js::max(1.0, b - a)
}
/// A parameter taken onto a knot when it is within rounding of one.
fn on_knot(c: &Curve, u: f64) -> f64 {
    let g = snap_gap(c);
    c.knots.iter().find(|x| (**x - u).abs() <= g).copied().unwrap_or(u)
}
fn mult_of(knots: &[f64], u: f64) -> usize {
    knots.iter().filter(|k| **k == u).count()
}

/// Boehm: the knot u once more; the curve does not change.
fn insert_knot(c: &Curve, u: f64) -> Curve {
    let p = c.degree;
    let mut k = 0usize;
    while k + 1 < c.knots.len() && c.knots[k + 1] <= u {
        k += 1;
    }
    let mut q: Vec<[f64; 2]> = Vec::with_capacity(c.ctrl.len() + 1);
    for i in 0..=c.ctrl.len() {
        let ii = i as isize;
        let kk = k as isize;
        if ii <= kk - p as isize {
            q.push(c.ctrl[i]);
        } else if ii > kk {
            q.push(c.ctrl[i - 1]);
        } else {
            let den = c.knots.get(i + p).copied().unwrap_or(0.0) - c.knots.get(i).copied().unwrap_or(0.0);
            let a = if den != 0.0 && !den.is_nan() { (u - c.knots.get(i).copied().unwrap_or(0.0)) / den } else { 0.0 };
            let prev = c.ctrl[i - 1];
            let cur = c.ctrl[i];
            q.push([(1.0 - a) * prev[0] + a * cur[0], (1.0 - a) * prev[1] + a * cur[1]]);
        }
    }
    let mut knots = c.knots[..=k.min(c.knots.len().saturating_sub(1))].to_vec();
    knots.push(u);
    if k + 1 <= c.knots.len() {
        knots.extend_from_slice(&c.knots[k + 1..]);
    }
    Curve { degree: p, ctrl: q, knots }
}

/// One occurrence of the interior knot u taken out, only where the curve stays the same (within tol mm); else None.
fn remove_knot(c: &Curve, u: f64, tol: f64) -> Option<Curve> {
    let p = c.degree;
    let s = mult_of(&c.knots, u);
    let r = c.knots.iter().rposition(|k| *k == u)?;
    if s == 0 || s > p || r <= p || r >= c.ctrl.len() {
        return None;
    }
    let first = r - p;
    let last = r - s;
    let off = first - 1;
    let mut temp: Vec<[f64; 2]> = vec![[0.0, 0.0]; last - off + 2];
    temp[0] = c.ctrl[off];
    if let Some(slot) = temp.get_mut(last + 1 - off) {
        *slot = c.ctrl[last + 1];
    }
    let mut i = first as isize;
    let mut j = last as isize;
    let mut ii = 1isize;
    let mut jj = (last - off) as isize;
    let p_i = p as isize;
    while j - i > 0 {
        let ki = i.max(0) as usize;
        let kj = j.max(0) as usize;
        let ai_den = c.knots.get(ki + p + 1).copied().unwrap_or(0.0) - c.knots.get(ki).copied().unwrap_or(0.0);
        let aj_den = c.knots.get(kj + p + 1).copied().unwrap_or(0.0) - c.knots.get(kj).copied().unwrap_or(0.0);
        let ai = if ai_den != 0.0 { (u - c.knots.get(ki).copied().unwrap_or(0.0)) / ai_den } else { 0.0 };
        let aj = if aj_den != 0.0 { (u - c.knots.get(kj).copied().unwrap_or(0.0)) / aj_den } else { 0.0 };
        if !(ai > 0.0) || !(aj < 1.0) {
            return None;
        }
        let ci = c.ctrl.get(ki).copied().unwrap_or([0.0, 0.0]);
        let ti = temp.get((ii - 1).max(0) as usize).copied().unwrap_or([0.0, 0.0]);
        let cj = c.ctrl.get(kj).copied().unwrap_or([0.0, 0.0]);
        let tj = temp.get((jj + 1).max(0) as usize).copied().unwrap_or([0.0, 0.0]);
        let ni = [(ci[0] - (1.0 - ai) * ti[0]) / ai, (ci[1] - (1.0 - ai) * ti[1]) / ai];
        let nj = [(cj[0] - aj * tj[0]) / (1.0 - aj), (cj[1] - aj * tj[1]) / (1.0 - aj)];
        if let Some(slot) = temp.get_mut(ii.max(0) as usize) {
            *slot = ni;
        }
        if let Some(slot) = temp.get_mut(jj.max(0) as usize) {
            *slot = nj;
        }
        i += 1;
        ii += 1;
        j -= 1;
        jj -= 1;
        let _ = p_i;
    }
    if j - i < 0 {
        let ta = temp.get((ii - 1).max(0) as usize).copied().unwrap_or([0.0, 0.0]);
        let tb = temp.get((jj + 1).max(0) as usize).copied().unwrap_or([0.0, 0.0]);
        if dist(ta, tb) > tol {
            return None;
        }
    } else {
        let ki = i.max(0) as usize;
        let den = c.knots.get(ki + p + 1).copied().unwrap_or(0.0) - c.knots.get(ki).copied().unwrap_or(0.0);
        let ai = if den != 0.0 { (u - c.knots.get(ki).copied().unwrap_or(0.0)) / den } else { 0.0 };
        let a = temp.get((ii + 1).max(0) as usize).copied().unwrap_or([0.0, 0.0]);
        let b = temp.get((ii - 1).max(0) as usize).copied().unwrap_or([0.0, 0.0]);
        let want = [ai * a[0] + (1.0 - ai) * b[0], ai * a[1] + (1.0 - ai) * b[1]];
        if dist(c.ctrl.get(ki).copied().unwrap_or([0.0, 0.0]), want) > tol {
            return None;
        }
    }
    let mut pctrl = c.ctrl.clone();
    let mut i = first as isize;
    let mut j = last as isize;
    while j - i > 0 {
        let ti = temp.get((i - off as isize).max(0) as usize).copied().unwrap_or([0.0, 0.0]);
        let tj = temp.get((j - off as isize).max(0) as usize).copied().unwrap_or([0.0, 0.0]);
        if let Some(slot) = pctrl.get_mut(i.max(0) as usize) {
            *slot = ti;
        }
        if let Some(slot) = pctrl.get_mut(j.max(0) as usize) {
            *slot = tj;
        }
        i += 1;
        j -= 1;
    }
    let idx = ((2 * r) as isize - s as isize - p as isize) / 2;
    let idx = idx.max(0) as usize;
    if idx < pctrl.len() {
        pctrl.remove(idx);
    }
    let mut knots = c.knots[..r].to_vec();
    knots.extend_from_slice(&c.knots[r + 1..]);
    Some(Curve { degree: p, ctrl: pctrl, knots })
}

/// Knots the curve does not need (left over from clamping a closed curve) taken out, so a piece has few control points.
fn tidy(c: &Curve) -> Curve {
    let mut cur = c.clone();
    let mut us: Vec<f64> = Vec::new();
    let s0 = (cur.degree + 1).min(cur.knots.len());
    let s1 = cur.ctrl.len().min(cur.knots.len());
    for k in &cur.knots[s0..s1] {
        if !us.iter().any(|u| u == k) {
            us.push(*k);
        }
    }
    for u in us {
        while mult_of(&cur.knots, u) > 0 {
            match remove_knot(&cur, u, 1e-7) {
                Some(next) => cur = next,
                None => break,
            }
        }
    }
    cur
}

/// Knots from 0, so numbers stay small however often a curve is cut.
fn from_zero(c: &Curve) -> Curve {
    let z = c.knots.first().copied().unwrap_or(0.0);
    Curve { degree: c.degree, ctrl: c.ctrl.clone(), knots: c.knots.iter().map(|k| k - z).collect() }
}

fn raw_sub(c: &Curve, u0: f64, u1: f64) -> Curve {
    let p = c.degree;
    let mut w = c.clone();
    let u0 = on_knot(c, u0);
    let u1 = on_knot(c, u1);
    for u in [u0, u1] {
        let mut m = mult_of(&w.knots, u);
        while m < p {
            w = insert_knot(&w, u);
            m = mult_of(&w.knots, u);
        }
    }
    let mut k0 = 0usize;
    while k0 + 1 < w.knots.len() && w.knots[k0 + 1] <= u0 {
        k0 += 1;
    }
    let k1 = w.knots.iter().position(|k| *k == u1).unwrap_or(w.knots.len());
    let start = k0.saturating_sub(p);
    let ctrl: Vec<[f64; 2]> = if start <= k1 { w.ctrl[start..k1.min(w.ctrl.len())].to_vec() } else { Vec::new() };
    let a = (k0 + 1).saturating_sub(p);
    let b = (k1 + p).min(w.knots.len());
    let mut middle = if a <= b { w.knots[a..b].to_vec() } else { Vec::new() };
    let mut knots = vec![u0];
    knots.append(&mut middle);
    knots.push(u1);
    let len = knots.len();
    let mapped: Vec<f64> = knots
        .iter()
        .enumerate()
        .map(|(i, k)| {
            if i <= p {
                u0
            } else if i >= len.saturating_sub(p + 1) {
                u1
            } else {
                *k
            }
        })
        .collect();
    Curve { degree: p, ctrl, knots: mapped }
}

/// `subCurve(c, u0, u1)`: the part between two parameters (u0 &lt; u1), clamped.
pub fn sub_curve(c: &Curve, u0: f64, u1: f64) -> Option<Curve> {
    let (lo, hi) = range(c);
    let a = js::max(lo, u0);
    let b = js::min(hi, u1);
    if b - a > snap_gap(c) { Some(from_zero(&tidy(&raw_sub(c, a, b)))) } else { None }
}

/// `splitAt(c, u)`: two pieces; None at (or within 1e-6 of) an end.
pub fn split_at(c: &Curve, u: f64) -> Option<(Curve, Curve)> {
    let (lo, hi) = range(c);
    if !(u - lo > 1e-6 && hi - u > 1e-6) {
        return None;
    }
    let a = sub_curve(c, lo, u)?;
    let b = sub_curve(c, u, hi)?;
    Some((a, b))
}

/// Two clamped curves of one degree, the second starting where the first ends, as one.
fn join(a: &Curve, b: &Curve) -> Curve {
    let p = a.degree;
    let end = a.knots.last().copied().unwrap_or(0.0);
    let shift = end - b.knots.first().copied().unwrap_or(0.0);
    let mut ctrl = a.ctrl.clone();
    if b.ctrl.len() > 1 {
        ctrl.extend_from_slice(&b.ctrl[1..]);
    }
    let mut knots = a.knots[..a.knots.len().saturating_sub(1)].to_vec();
    let start = (p + 1).min(b.knots.len());
    knots.extend(b.knots[start..].iter().map(|k| k + shift));
    Curve { degree: p, ctrl, knots }
}

/// `between(c, u0, u1)`: on a closed curve, from u0 forward to u1 (over the start when u1 ≤ u0).
pub fn between(c: &Curve, u0: f64, u1: f64) -> Option<Curve> {
    let (lo, hi) = range(c);
    let g = snap_gap(c);
    if u1 - u0 > g {
        return sub_curve(c, u0, u1);
    }
    if hi - u0 <= g {
        return sub_curve(c, lo, u1);
    }
    if u1 - lo <= g {
        return sub_curve(c, u0, if u1 - u0 > g { u1 } else { hi });
    }
    Some(from_zero(&tidy(&join(&raw_sub(c, u0, hi), &raw_sub(c, lo, u1)))))
}

/// `openAt(c, u)`: a closed curve (ends meet) started again at u.
pub fn open_at(c: &Curve, u: f64) -> Curve {
    let (lo, hi) = range(c);
    let g = snap_gap(c);
    if u - lo <= g || hi - u <= g {
        return from_zero(c);
    }
    from_zero(&tidy(&join(&raw_sub(c, u, hi), &raw_sub(c, lo, u))))
}

/// The length of the curve between two parameters, from chords fine enough for a cut's own checks.
pub fn curve_length(c: &Curve, u0: f64, u1: f64) -> f64 {
    let (lo, hi) = range(c);
    let s = sample_curve(c, 0.01);
    if u1 < u0 {
        return curve_length(c, u0, hi) + curve_length(c, lo, u1);
    }
    let mut prev = eval_curve(c, u0);
    let mut l = 0.0;
    for u in s.us.iter().filter(|x| **x > u0 && **x < u1).copied().chain(std::iter::once(u1)) {
        let q = eval_curve(c, u);
        l += dist(prev, q);
        prev = q;
    }
    l
}

fn dist_to_curve(c: &Curve, u: f64, p: [f64; 2]) -> f64 {
    dist(eval_curve(c, u), p)
}

/// `paramNear(c, p)`: the parameter of the point of the curve nearest p.
pub fn param_near(c: &Curve, p: [f64; 2]) -> f64 {
    let s = sample_curve(c, 0.1);
    let d = |u: f64| dist_to_curve(c, u, p);
    let mut best = 0usize;
    let mut bd = f64::INFINITY;
    for (i, u) in s.us.iter().enumerate() {
        let v = d(*u);
        if v < bd {
            bd = v;
            best = i;
        }
    }
    let mut lo = s.us[best.saturating_sub(1)];
    let mut hi = s.us[(best + 1).min(s.us.len().saturating_sub(1))];
    let g = (5.0f64.sqrt() - 1.0) / 2.0;
    let mut a = hi - g * (hi - lo);
    let mut b = lo + g * (hi - lo);
    let mut da = d(a);
    let mut db = d(b);
    let mut k = 0;
    while k < 90 && hi - lo > 1e-12 {
        if da < db {
            hi = b;
            b = a;
            db = da;
            a = hi - g * (hi - lo);
            da = d(a);
        } else {
            lo = a;
            a = b;
            da = db;
            b = lo + g * (hi - lo);
            db = d(b);
        }
        k += 1;
    }
    let u = (lo + hi) / 2.0;
    if d(u) <= bd { u } else { s.us[best] }
}

/// An edge a spline crosses: a line, an arc (angles in radians) or another curve.
pub enum Edge<'a> {
    Line([f64; 2], [f64; 2]),
    Arc([f64; 2], f64, f64, f64),
    Curve(&'a Curve),
}

/// A crossing of a spline and an edge: `u` on the spline, `p` the point, `v` along the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub u: f64,
    pub p: [f64; 2],
    pub v: f64,
}

/// Where the curve crosses an edge. Candidates come from the chords; each is closed in on the true curve to 1e-9 or better.
pub fn intersect_spline(c: &Curve, edge: &Edge<'_>) -> Vec<Hit> {
    let (lo, hi) = range(c);
    let s = sample_curve(c, 0.05);
    let pts = &s.pts;
    let us = &s.us;
    let mut out: Vec<Hit> = Vec::new();
    let side: Box<dyn Fn([f64; 2]) -> f64>;
    let along: Box<dyn Fn([f64; 2]) -> f64>;
    match edge {
        Edge::Line(a, b) => {
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let l = dx.hypot(dy);
            if !(l > 0.0) {
                return out;
            }
            let (a0, dx0, dy0, l0) = (*a, dx, dy, l);
            side = Box::new(move |q: [f64; 2]| ((q[0] - a0[0]) * -dy0 + (q[1] - a0[1]) * dx0) / l0);
            along = Box::new(move |q: [f64; 2]| ((q[0] - a0[0]) * dx0 + (q[1] - a0[1]) * dy0) / (l0 * l0));
        }
        Edge::Arc(center, r, a0, a1) => {
            let (c0, rr, start, sweep) = (*center, *r, *a0, *a1 - *a0);
            side = Box::new(move |q: [f64; 2]| (q[0] - c0[0]).hypot(q[1] - c0[1]) - rr);
            let t = 2.0 * std::f64::consts::PI;
            along = Box::new(move |q: [f64; 2]| {
                let mut v = ((q[1] - c0[1]).atan2(q[0] - c0[0]) - start) % t;
                if v < -1e-12 {
                    v += t;
                }
                v / if sweep != 0.0 && !sweep.is_nan() { sweep } else { t }
            });
        }
        Edge::Curve(other) => {
            let o = sample_curve(other, 0.05).pts;
            for i in 0..o.len().saturating_sub(1) {
                for h in intersect_spline(c, &Edge::Line(o[i], o[i + 1])) {
                    if h.v < -1e-9 || h.v > 1.0 + 1e-9 {
                        continue;
                    }
                    let mut u = h.u;
                    let mut w = param_near(other, h.p);
                    for _ in 0..40 {
                        let q = eval_curve(other, w);
                        let nu = param_near(c, q);
                        let p2 = eval_curve(c, nu);
                        w = param_near(other, p2);
                        if (nu - u).abs() < 1e-12 {
                            u = nu;
                            break;
                        }
                        u = nu;
                    }
                    let p = eval_curve(c, u);
                    if dist(p, eval_curve(other, w)) < 1e-4 && !out.iter().any(|x| dist(x.p, p) < 0.01) {
                        out.push(Hit { u, p, v: w });
                    }
                }
            }
            out.sort_by(|a, b| a.u.partial_cmp(&b.u).unwrap_or(std::cmp::Ordering::Equal));
            return out;
        }
    }
    let mut add = |out: &mut Vec<Hit>, u: f64| {
        let p = eval_curve(c, u);
        if !out.iter().any(|x| dist(x.p, p) < 1e-6 && (x.u - u).abs() < (hi - lo) / 2.0) {
            out.push(Hit { u, p, v: along(p) });
        }
    };
    let f = |u: f64| side(eval_curve(c, u));
    let mut f0 = side(pts[0]);
    if f0.abs() <= 1e-9 {
        add(&mut out, us[0]);
    }
    for i in 1..pts.len() {
        let f1 = side(pts[i]);
        if f1.abs() <= 1e-9 {
            add(&mut out, us[i]);
        } else if f0.abs() > 1e-9 && (f0 < 0.0) != (f1 < 0.0) {
            let mut a = us[i - 1];
            let mut b = us[i];
            let mut fa = f0;
            let mut k = 0;
            while k < 80 && b - a > 1e-14 * js::max(1.0, hi - lo) {
                let m = (a + b) / 2.0;
                let fm = f(m);
                if (fm < 0.0) == (fa < 0.0) {
                    a = m;
                    fa = fm;
                } else {
                    b = m;
                }
                k += 1;
            }
            add(&mut out, (a + b) / 2.0);
        }
        f0 = f1;
    }
    out.sort_by(|a, b| a.u.partial_cmp(&b.u).unwrap_or(std::cmp::Ordering::Equal));
    out
}
