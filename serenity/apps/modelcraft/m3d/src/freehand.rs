//! freehand.js (0.14 MW.347): turning a hand-drawn stroke into a smooth curve with few points — DOM-free, no tool
//! state. Ported from `modelcraft-v0.14.0/app/freehand.js`: a stroke on its plane `[u, v]` in metres becomes a line,
//! a circle or a curve through the kept points, with the smoothing tolerance, circle fit and an interior point.

use std::collections::BTreeSet;

use crate::js;
use crate::ops::{SPLINE_SEGS, smooth_pts};
use crate::vec::P3;

pub const SMOOTH_MIN: f64 = 1.0;
pub const SMOOTH_MAX: f64 = 10.0;
pub const SMOOTH_DEFAULT: f64 = 5.0;
const MAX_POINTS: usize = 200_000;
pub const SETTINGS_KEY: &str = "modelcraft.freehand";

pub type P2 = [f64; 2];

/// The stored options (untrusted): smoothing 1..10, whether to pull up, whether to snap.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub smoothing: i64,
    pub pull_up: bool,
    pub snap: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { smoothing: 5, pull_up: false, snap: true }
    }
}

/// `cleanSettings(v)`.
pub fn clean_settings(v: &serde_json::Value) -> Settings {
    let mut out = Settings::default();
    let Some(o) = v.as_object() else { return out };
    if let Some(x) = o.get("smoothing").and_then(serde_json::Value::as_f64)
        && x.is_finite()
        && x.fract() == 0.0
        && (SMOOTH_MIN..=SMOOTH_MAX).contains(&x)
    {
        out.smoothing = x as i64;
    }
    if let Some(b) = o.get("pullUp").and_then(serde_json::Value::as_bool) {
        out.pull_up = b;
    }
    if let Some(b) = o.get("snap").and_then(serde_json::Value::as_bool) {
        out.snap = b;
    }
    out
}

/// Smoothing 1..10 as a distance on the screen (1.5 px to 12 px), then in meters.
pub fn smoothing_tol(level: f64, meters_per_pixel: f64) -> f64 {
    let s = if level.is_finite() { level } else { SMOOTH_DEFAULT }.clamp(SMOOTH_MIN, SMOOTH_MAX);
    (1.5 + (s - 1.0) * (10.5 / 9.0)) * meters_per_pixel.max(1e-12)
}

fn sub2(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}
fn len2(a: P2) -> f64 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
}
fn dot2(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// `planeBasis(n, hintX)`: two unit vectors in the plane with normal n.
pub fn plane_basis(n: [f64; 3], hint_x: [f64; 3]) -> (P3, P3) {
    let nl = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    let nl = if nl > 0.0 { nl } else { 1.0 };
    let nn = [n[0] / nl, n[1] / nl, n[2] / nl];
    let d = hint_x[0] * nn[0] + hint_x[1] * nn[1] + hint_x[2] * nn[2];
    let mut u = [hint_x[0] - d * nn[0], hint_x[1] - d * nn[1], hint_x[2] - d * nn[2]];
    let mut ul = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
    if ul < 1e-9 {
        let alt = if nn[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
        let da = alt[0] * nn[0] + alt[1] * nn[1] + alt[2] * nn[2];
        u = [alt[0] - da * nn[0], alt[1] - da * nn[1], alt[2] - da * nn[2]];
        ul = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
    }
    let ul = if ul > 0.0 { ul } else { 1.0 };
    let uu = [u[0] / ul, u[1] / ul, u[2] / ul];
    let vv = [nn[1] * uu[2] - nn[2] * uu[1], nn[2] * uu[0] - nn[0] * uu[2], nn[0] * uu[1] - nn[1] * uu[0]];
    (uu, vv)
}

/// The distance from p to the segment ab.
fn dist_seg(p: P2, a: P2, b: P2) -> f64 {
    let ab = sub2(b, a);
    let l2 = dot2(ab, ab);
    if l2 < 1e-30 {
        return len2(sub2(p, a));
    }
    let t = dot2(sub2(p, a), ab) / l2;
    let t = t.clamp(0.0, 1.0);
    len2(sub2(p, [a[0] + ab[0] * t, a[1] + ab[1] * t]))
}

fn line_dist(p: P2, a: P2, b: P2) -> f64 {
    let ab = sub2(b, a);
    let l = len2(ab);
    if l < 1e-30 {
        return len2(sub2(p, a));
    }
    ((p[0] - a[0]) * ab[1] - (p[1] - a[1]) * ab[0]).abs() / l
}

/// Ramer-Douglas-Peucker on P[i0..j0]: the indices to keep (both ends included), without recursion.
fn rdp(p: &[P2], i0: usize, j0: usize, tol: f64) -> Vec<usize> {
    let mut keep: BTreeSet<usize> = BTreeSet::new();
    keep.insert(i0);
    keep.insert(j0);
    let mut stack = vec![(i0, j0)];
    while let Some((i, j)) = stack.pop() {
        let (Some(pi), Some(pj)) = (p.get(i), p.get(j)) else { continue };
        let mut worst: Option<usize> = None;
        let mut wd = tol;
        let mut k = i.saturating_add(1);
        while k < j {
            if let Some(pk) = p.get(k) {
                let d = dist_seg(*pk, *pi, *pj);
                if d > wd {
                    wd = d;
                    worst = Some(k);
                }
            }
            k += 1;
        }
        if let Some(w) = worst {
            keep.insert(w);
            stack.push((i, w));
            stack.push((w, j));
        }
    }
    keep.into_iter().collect()
}

/// A least-squares circle through the points (Kasa): centre and radius, or None when they are in a line.
pub fn fit_circle(p: &[P2]) -> Option<(P2, f64)> {
    let n = p.len();
    if n < 3 {
        return None;
    }
    let nf = n as f64;
    let mut mx = 0.0;
    let mut my = 0.0;
    for q in p {
        mx += q[0];
        my += q[1];
    }
    mx /= nf;
    my /= nf;
    let mut suu = 0.0;
    let mut suv = 0.0;
    let mut svv = 0.0;
    let mut suuu = 0.0;
    let mut svvv = 0.0;
    let mut suvv = 0.0;
    let mut svuu = 0.0;
    for q in p {
        let u = q[0] - mx;
        let v = q[1] - my;
        suu += u * u;
        suv += u * v;
        svv += v * v;
        suuu += u * u * u;
        svvv += v * v * v;
        suvv += u * v * v;
        svuu += v * u * u;
    }
    let det = suu * svv - suv * suv;
    if det.abs() < 1e-18 * 1.0_f64.max(suu * svv) {
        return None;
    }
    let a = (suuu + suvv) / 2.0;
    let b = (svvv + svuu) / 2.0;
    let uc = (a * svv - b * suv) / det;
    let vc = (b * suu - a * suv) / det;
    let r = (uc * uc + vc * vc + (suu + svv) / nf).sqrt();
    if r.is_finite() && r > 0.0 { Some(([uc + mx, vc + my], r)) } else { None }
}

/// A fitted stroke.
#[derive(Clone, Debug, PartialEq)]
pub enum Fit {
    Line { pts: [P2; 2] },
    Circle { c: P2, r: f64 },
    Curve { closed: bool, pts: Vec<P2> },
}

impl Fit {
    pub fn kind(&self) -> &'static str {
        match self {
            Fit::Line { .. } => "line",
            Fit::Circle { .. } => "circle",
            Fit::Curve { .. } => "curve",
        }
    }
    pub fn closed(&self) -> bool {
        match self {
            Fit::Line { .. } => false,
            Fit::Circle { .. } => true,
            Fit::Curve { closed, .. } => *closed,
        }
    }
    pub fn pts(&self) -> Vec<P2> {
        match self {
            Fit::Line { pts } => pts.to_vec(),
            Fit::Circle { c, r } => {
                let mut out = Vec::with_capacity(48);
                for i in 0..48 {
                    let a = (i as f64 / 48.0) * std::f64::consts::TAU;
                    out.push([c[0] + r * a.cos(), c[1] + r * a.sin()]);
                }
                out
            }
            Fit::Curve { pts, .. } => pts.clone(),
        }
    }
}

/// The curve a fit is drawn as, as a polyline of `[u, v]`.
pub fn curve_polyline(fit: &Fit) -> Vec<P2> {
    match fit {
        Fit::Line { pts } => pts.to_vec(),
        Fit::Circle { .. } => fit.pts(),
        Fit::Curve { closed, pts } => {
            let p3: Vec<P3> = pts.iter().map(|p| [p[0], p[1], 0.0]).collect();
            smooth_pts(&p3, *closed, SPLINE_SEGS).into_iter().map(|p| [p[0], p[1]]).collect()
        }
    }
}

/// The largest distance from a point of the stroke to the curve drawn through the fit's points.
pub fn stroke_error(stroke: &[P2], fit: &Fit, samples: Option<f64>) -> f64 {
    let poly = curve_polyline(fit);
    let closed = fit.closed();
    let stride = match samples {
        Some(s) if s.is_finite() && s > 0.0 => ((stroke.len() as f64) / s).ceil().max(1.0) as usize,
        _ => 1,
    };
    let stride = stride.max(1);
    let mut worst = 0.0f64;
    let mut k = 0usize;
    while k < stroke.len() {
        if let Some(p) = stroke.get(k) {
            let mut best = f64::INFINITY;
            let n = poly.len();
            let count = if closed { n } else { n.saturating_sub(1) };
            for i in 0..count {
                if let (Some(a), Some(b)) = (poly.get(i), poly.get((i + 1) % n.max(1))) {
                    best = best.min(dist_seg(*p, *a, *b));
                }
            }
            if best > worst {
                worst = best;
            }
        }
        k = k.saturating_add(stride);
    }
    worst
}

fn simplify(q: &[P2], closed: bool, tol: f64) -> Option<Fit> {
    if !closed {
        if q.len() < 2 {
            return None;
        }
        let keep: Vec<P2> = rdp(q, 0, q.len().saturating_sub(1), tol).into_iter().filter_map(|i| q.get(i).copied()).collect();
        if keep.len() >= 2 { Some(Fit::Curve { closed: false, pts: keep }) } else { None }
    } else {
        let first = q.first().copied()?;
        let mut far = 0usize;
        let mut fd = -1.0f64;
        for (i, p) in q.iter().enumerate().skip(1) {
            let d = len2(sub2(*p, first));
            if d > fd {
                fd = d;
                far = i;
            }
        }
        let mut wrap = q.to_vec();
        wrap.push(first);
        let a = rdp(&wrap, 0, far, tol);
        let b = rdp(&wrap, far, wrap.len().saturating_sub(1), tol);
        let mut idx = a;
        if b.len() > 2 {
            idx.extend(b.iter().skip(1).take(b.len().saturating_sub(2)).copied());
        }
        let pts: Vec<P2> = idx.into_iter().filter_map(|i| wrap.get(i).copied()).collect();
        if pts.len() >= 3 { Some(Fit::Curve { closed: true, pts }) } else { None }
    }
}

/// `fitStroke(raw, {tol, closeDist, snap})`.
pub fn fit_stroke(raw: &[P2], tol: f64, close_dist: Option<f64>, snap: bool) -> Option<Fit> {
    if raw.len() < 2 {
        return None;
    }
    let tol = tol.max(1e-9);
    let close_at = match close_dist {
        None => tol * 4.0,
        Some(c) => c.max(0.0),
    };
    let mut p: Vec<P2> = Vec::new();
    for q in raw.iter().take(MAX_POINTS) {
        if !(q[0].is_finite() && q[1].is_finite()) {
            continue;
        }
        if p.last().is_none_or(|last| len2(sub2(*q, *last)) > tol * 0.05) {
            p.push(*q);
        }
    }
    if p.len() < 2 {
        return None;
    }
    let mut path = 0.0;
    for i in 1..p.len() {
        if let (Some(a), Some(b)) = (p.get(i), p.get(i.saturating_sub(1))) {
            path += len2(sub2(*a, *b));
        }
    }
    if path < tol * 2.0 {
        return None;
    }
    let first = *p.first()?;
    let last = *p.last()?;
    let closed = p.len() >= 4 && len2(sub2(first, last)) <= close_at && path > close_at * 3.0;
    if closed && len2(sub2(first, last)) <= tol * 0.5 + 1e-12 {
        p.pop();
    }
    let passes = js::round(tol / (path / (p.len().max(1) as f64)).max(1e-12)).max(1.0) as usize;
    let mut q = p.clone();
    for _ in 0..passes.min(3) {
        let n = q.len();
        let mut r = q.clone();
        for i in 0..n {
            if !closed && (i == 0 || i + 1 == n) {
                continue;
            }
            let Some(a) = q.get((i + n.saturating_sub(1)) % n).copied() else { continue };
            let Some(b) = q.get(i).copied() else { continue };
            let Some(c) = q.get((i + 1) % n).copied() else { continue };
            if let Some(slot) = r.get_mut(i) {
                *slot = [(a[0] + 2.0 * b[0] + c[0]) / 4.0, (a[1] + 2.0 * b[1] + c[1]) / 4.0];
            }
        }
        q = r;
    }
    if snap {
        if !closed {
            if let (Some(a), Some(b)) = (q.first().copied(), q.last().copied()) {
                let mut dev = 0.0f64;
                for x in &q {
                    let d = if dist_seg(*x, a, b) == 0.0 { 0.0 } else { line_dist(*x, a, b) };
                    dev = dev.max(d);
                }
                if len2(sub2(b, a)) >= tol * 3.0 && dev <= tol * 0.75 {
                    return Some(Fit::Line { pts: [a, b] });
                }
            }
        } else if let Some((c, r)) = fit_circle(&q)
            && r > tol * 2.0
        {
            let mut err = 0.0f64;
            for x in &q {
                err = err.max((len2(sub2(*x, c)) - r).abs());
            }
            if err <= (0.06 * r).max(tol * 0.8) {
                return Some(Fit::Circle { c, r });
            }
        }
    }
    let mut t = tol;
    let mut fit: Option<Fit> = None;
    for _ in 0..8 {
        fit = simplify(&q, closed, t);
        let f = fit.as_ref()?;
        let npts = match f {
            Fit::Line { .. } => 2,
            Fit::Circle { .. } => 48,
            Fit::Curve { pts, .. } => pts.len(),
        };
        if stroke_error(&q, f, Some(3000.0)) <= tol * 1.5 || npts >= q.len() {
            break;
        }
        t *= 0.7;
    }
    fit
}

/// A point inside a polygon (outer loop first, holes after): the grid sample farthest from every edge.
pub fn interior_point(loops: &[Vec<P2>]) -> P2 {
    let inside = |p: P2| -> bool {
        let mut c = false;
        for l in loops {
            let n = l.len();
            if n == 0 {
                continue;
            }
            let mut j = n.saturating_sub(1);
            for i in 0..n {
                if let (Some(li), Some(lj)) = (l.get(i), l.get(j)) {
                    if (li[1] > p[1]) != (lj[1] > p[1]) && p[0] < (lj[0] - li[0]) * (p[1] - li[1]) / (lj[1] - li[1]) + li[0] {
                        c = !c;
                    }
                }
                j = i;
            }
        }
        c
    };
    let edge_dist = |p: P2| -> f64 {
        let mut d = f64::INFINITY;
        for l in loops {
            let n = l.len();
            for i in 0..n {
                if let (Some(a), Some(b)) = (l.get(i), l.get((i + 1) % n)) {
                    d = d.min(dist_seg(p, *a, *b));
                }
            }
        }
        d
    };
    let mut x0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y0 = f64::INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for l in loops {
        for p in l {
            x0 = x0.min(p[0]);
            x1 = x1.max(p[0]);
            y0 = y0.min(p[1]);
            y1 = y1.max(p[1]);
        }
    }
    let mut best: Option<P2> = None;
    let mut bd = -1.0f64;
    let n = 24usize;
    for i in 0..=n {
        for j in 0..=n {
            let p = [x0 + ((x1 - x0) * (i as f64 + 0.5)) / ((n + 1) as f64), y0 + ((y1 - y0) * (j as f64 + 0.5)) / ((n + 1) as f64)];
            if !inside(p) {
                continue;
            }
            let d = edge_dist(p);
            if d > bd {
                bd = d;
                best = Some(p);
            }
        }
    }
    if let Some(b) = best {
        return b;
    }
    let mut c = [0.0, 0.0];
    if let Some(l) = loops.first() {
        let n = l.len().max(1) as f64;
        for p in l {
            c[0] += p[0] / n;
            c[1] += p[1] / n;
        }
    }
    c
}
