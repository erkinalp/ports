//! gridding.js — choose how scattered survey points become a ground surface (0.9 D9.6, from /suggest #1237; 0.9.1
//! ABOS; 0.13 areas with a method of their own and cokriging). No DOM, no strings beyond the catalog words of the report.
//!
//! Written from the published maths (Shepard 1968, Franke–Little weights, Hardy multiquadrics, Matheron/ordinary kriging,
//! Briggs 1974 minimum curvature, Sibson/Laplace natural neighbours; ABOS from M. Dressler's description). The same
//! floating-point order as the JS where it decides the numbers.

use crate::geo::{P2, P3};
use crate::i18n::t;
use crate::js::{arr, fin, hypot, jnum, num_to_string, pow, round, str_to_number, to_fixed, truthy, usize_of};
use crate::tin::{self, Bounds, Surface, ZPt};
use serde_json::{Map, Value, json};

pub const MAX_NODES: usize = 250_000;

/// One method of `METHODS` (`{ key, exact, local, metric? }`).
#[derive(Clone, Copy, Debug)]
pub struct GridMethod {
    pub key: &'static str,
    pub exact: bool,
    pub local: bool,
    pub metric: Option<&'static str>,
}

pub const METHODS: [GridMethod; 19] = [
    GridMethod { key: "idw", exact: true, local: true, metric: None },
    GridMethod { key: "nearest", exact: true, local: true, metric: None },
    GridMethod { key: "movavg", exact: false, local: true, metric: None },
    GridMethod { key: "shepard", exact: true, local: true, metric: None },
    GridMethod { key: "natural", exact: true, local: true, metric: None },
    GridMethod { key: "polyreg", exact: false, local: false, metric: None },
    GridMethod { key: "localpoly", exact: false, local: true, metric: None },
    GridMethod { key: "rbf", exact: true, local: false, metric: None },
    GridMethod { key: "mincurv", exact: true, local: false, metric: None },
    GridMethod { key: "kriging", exact: true, local: true, metric: None },
    GridMethod { key: "krigerr", exact: false, local: true, metric: None },
    GridMethod { key: "cokriging", exact: true, local: true, metric: None },
    GridMethod { key: "abos", exact: false, local: false, metric: None },
    GridMethod { key: "metric-count", exact: false, local: true, metric: Some("count") },
    GridMethod { key: "metric-mean", exact: false, local: true, metric: Some("mean") },
    GridMethod { key: "metric-min", exact: false, local: true, metric: Some("min") },
    GridMethod { key: "metric-max", exact: false, local: true, metric: Some("max") },
    GridMethod { key: "metric-range", exact: false, local: true, metric: Some("range") },
    GridMethod { key: "metric-std", exact: false, local: true, metric: Some("std") },
];

/// A point to grid: its height and, for cokriging, an optional second reading (`v`). A point without a height
/// (`z` NaN) enters only the second reading.
#[derive(Clone, Copy, Debug, Default)]
pub struct GridPoint {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub v: Option<f64>,
}

/// An area with a gridding method of its own (`opts.areas`).
#[derive(Clone, Debug, Default)]
pub struct GridArea {
    pub name: String,
    pub poly: Vec<P2>,
    pub method: String,
    pub power: f64,
    pub q: f64,
    pub acc: f64,
}

/// A grid the caller fixes (an area's pass uses the whole surface's own nodes).
#[derive(Clone, Copy, Debug)]
pub struct FixedGrid {
    pub nx: usize,
    pub ny: usize,
    pub x0: f64,
    pub y0: f64,
    pub step: f64,
}

/// The options of [`grid_surface`] (`gridSurface(points, opts)`).
pub struct GridOpts<'a> {
    pub method: String,
    pub step: f64,
    pub power: f64,
    pub order: f64,
    pub radius: f64,
    pub neighbours: f64,
    pub max_nodes: f64,
    pub abos_q: f64,
    pub abos_accuracy: f64,
    pub abos_les: bool,
    pub lines: Vec<Vec<P3>>,
    pub boundary: Option<Vec<P2>>,
    pub areas: Vec<GridArea>,
    pub base_surface: Option<&'a Surface>,
    pub fixed_grid: Option<FixedGrid>,
    pub raw_only: bool,
    pub mask: Option<&'a dyn Fn(f64, f64) -> bool>,
}
impl Default for GridOpts<'_> {
    fn default() -> Self {
        GridOpts {
            method: String::new(),
            step: f64::NAN,
            power: f64::NAN,
            order: f64::NAN,
            radius: f64::NAN,
            neighbours: f64::NAN,
            max_nodes: f64::NAN,
            abos_q: f64::NAN,
            abos_accuracy: f64::NAN,
            abos_les: false,
            lines: Vec::new(),
            boundary: None,
            areas: Vec::new(),
            base_surface: None,
            fixed_grid: None,
            raw_only: false,
            mask: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Residuals {
    pub rms: f64,
    pub max: f64,
    pub n: f64,
}

/// The result of [`grid_surface`]. `error` is one of `method`, `few`, `flat`, `fit`, `nofaces`.
#[derive(Clone, Debug, Default)]
pub struct Gridded {
    pub error: Option<&'static str>,
    pub notes: Vec<Value>,
    pub pts: Vec<P3>,
    pub faces: Vec<[u32; 3]>,
    pub nx: usize,
    pub ny: usize,
    pub x0: f64,
    pub y0: f64,
    pub step: f64,
    pub z: Vec<f64>,
    pub sigma: Option<Vec<f64>>,
    pub residuals: Option<Residuals>,
    pub method: String,
    pub raw_only: bool,
}

impl Gridded {
    pub fn grid_json(&self) -> Value {
        json!({
            "nx": jnum(self.nx as f64), "ny": jnum(self.ny as f64), "x0": jnum(self.x0), "y0": jnum(self.y0), "step": jnum(self.step),
            "z": self.z.iter().map(|v| jnum(*v)).collect::<Vec<_>>(),
        })
    }
    /// The result as the JS returns it (`{ error, notes }` or the whole record).
    pub fn to_value(&self) -> Value {
        if let Some(e) = self.error {
            return json!({ "error": e, "notes": self.notes });
        }
        if self.raw_only {
            return json!({
                "grid": self.grid_json(), "sigma": self.sigma.as_ref().map(|s| s.iter().map(|v| jnum(*v)).collect::<Vec<_>>()),
                "notes": self.notes, "method": self.method, "step": jnum(self.step),
            });
        }
        let mut m = Map::new();
        m.insert("pts".into(), Value::Array(self.pts.iter().map(|p| json!({ "x": jnum(p.x), "y": jnum(p.y), "z": jnum(p.z) })).collect()));
        m.insert(
            "faces".into(),
            Value::Array(self.faces.iter().map(|f| json!([jnum(f64::from(f[0])), jnum(f64::from(f[1])), jnum(f64::from(f[2]))])).collect()),
        );
        m.insert("grid".into(), self.grid_json());
        if let Some(s) = &self.sigma {
            m.insert("sigma".into(), Value::Array(s.iter().map(|v| jnum(*v)).collect()));
        }
        if let Some(r) = &self.residuals {
            m.insert("residuals".into(), json!({ "rms": jnum(r.rms), "max": jnum(r.max), "n": jnum(r.n) }));
        }
        m.insert("notes".into(), Value::Array(self.notes.clone()));
        m.insert("method".into(), Value::String(self.method.clone()));
        m.insert("step".into(), jnum(self.step));
        Value::Object(m)
    }
}

// ------------------------------------------------------------------------------------------------------------ small helpers

#[inline]
fn gv(v: &[f64], i: usize) -> f64 {
    v.get(i).copied().unwrap_or(f64::NAN)
}
#[inline]
fn sv(v: &mut [f64], i: usize, x: f64) {
    if let Some(q) = v.get_mut(i) {
        *q = x;
    }
}

/// A dense square matrix in one vector (reads and writes past the end are ignored, never a panic).
#[derive(Clone, Debug)]
struct Mat {
    n: usize,
    d: Vec<f64>,
}
impl Mat {
    fn new(n: usize) -> Self {
        Mat { n, d: vec![0.0; n.saturating_mul(n)] }
    }
    fn get(&self, r: usize, c: usize) -> f64 {
        self.d.get(r.saturating_mul(self.n).saturating_add(c)).copied().unwrap_or(f64::NAN)
    }
    fn set(&mut self, r: usize, c: usize, v: f64) {
        if let Some(q) = self.d.get_mut(r.saturating_mul(self.n).saturating_add(c)) {
            *q = v;
        }
    }
    fn add(&mut self, r: usize, c: usize, v: f64) {
        let x = self.get(r, c) + v;
        self.set(r, c, x);
    }
}

/// Solve A x = b (n×n) by Gaussian elimination with partial pivoting; None when singular. A and b are updated as the JS
/// leaves them (forward elimination), which the kriging variance reads after the call, as `gridding.js` does.
fn solve(a: &mut Mat, b: &mut [f64]) -> Option<Vec<f64>> {
    let n = a.n.min(b.len());
    for i in 0..n {
        let mut p = i;
        for r in (i + 1)..n {
            if a.get(r, i).abs() > a.get(p, i).abs() {
                p = r;
            }
        }
        if a.get(p, i).abs() < 1e-300 {
            return None;
        }
        if p != i {
            for c in 0..n {
                let t = a.get(i, c);
                a.set(i, c, a.get(p, c));
                a.set(p, c, t);
            }
            let t = b.get(i).copied().unwrap_or(f64::NAN);
            let bp = b.get(p).copied().unwrap_or(f64::NAN);
            if let Some(q) = b.get_mut(i) {
                *q = bp;
            }
            if let Some(q) = b.get_mut(p) {
                *q = t;
            }
        }
        for r in (i + 1)..n {
            let f = a.get(r, i) / a.get(i, i);
            if f == 0.0 {
                continue;
            }
            for c in i..n {
                a.add(r, c, -f * a.get(i, c));
            }
            let bi = b.get(i).copied().unwrap_or(f64::NAN);
            if let Some(q) = b.get_mut(r) {
                *q -= f * bi;
            }
        }
    }
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = b.get(i).copied().unwrap_or(f64::NAN);
        for c in (i + 1)..n {
            s -= a.get(i, c) * x.get(c).copied().unwrap_or(f64::NAN);
        }
        let xi = s / a.get(i, i);
        if let Some(q) = x.get_mut(i) {
            *q = xi;
        }
    }
    Some(x)
}

/// Uniform hash for nearest-k queries (`makeIndex`).
#[derive(Clone, Debug)]
pub struct Index {
    pub cell: f64,
    min_x: f64,
    min_y: f64,
    cols: usize,
    rows: usize,
    bins: std::collections::HashMap<i64, Vec<usize>>,
    p: Vec<P2>,
}

#[derive(Clone, Copy, Debug)]
pub struct Near {
    pub q: usize,
    pub d: f64,
}

#[allow(clippy::cast_possible_truncation)]
fn i64_of_f(x: f64) -> i64 {
    if !x.is_finite() || x.abs() >= 9.0e15 { 0 } else { x.trunc() as i64 }
}
fn as_i64(x: usize) -> i64 {
    i64::try_from(x).unwrap_or(i64::MAX)
}

/// `makeIndex(P, bounds)`.
pub fn make_index(p: &[P2], bounds: Bounds) -> Index {
    let w = (bounds.max_x - bounds.min_x).max(1e-9);
    let h = (bounds.max_y - bounds.min_y).max(1e-9);
    let cell = (((w * h) / (p.len().max(1) as f64)).sqrt() * 1.5).max(w.max(h) / 2000.0).max(1e-9);
    let cols = usize::try_from(i64_of_f(w / cell).saturating_add(1).max(1)).unwrap_or(1).max(1);
    let rows = usize::try_from(i64_of_f(h / cell).saturating_add(1).max(1)).unwrap_or(1).max(1);
    let mut bins: std::collections::HashMap<i64, Vec<usize>> = std::collections::HashMap::new();
    for (i, q) in p.iter().enumerate() {
        let k = i64_of_f((q.y - bounds.min_y) / cell) * as_i64(cols) + i64_of_f((q.x - bounds.min_x) / cell);
        bins.entry(k).or_default().push(i);
    }
    Index { cell, min_x: bounds.min_x, min_y: bounds.min_y, cols, rows, bins, p: p.to_vec() }
}

impl Index {
    /// Indexes of the k nearest points to (x, y), nearest first, with their distances.
    pub fn nearest(&self, x: f64, y: f64, k: usize) -> Vec<Near> {
        if k == 0 {
            return Vec::new();
        }
        let cx = i64_of_f(((x - self.min_x) / self.cell).floor());
        let cy = i64_of_f(((y - self.min_y) / self.cell).floor());
        let mut found: Vec<usize> = Vec::new();
        let mut ring: i64 = 0;
        let maxr = as_i64(self.cols.max(self.rows));
        loop {
            for j in (cy - ring)..=(cy + ring) {
                if j < 0 || j >= as_i64(self.rows) {
                    continue;
                }
                for i in (cx - ring)..=(cx + ring) {
                    if i < 0 || i >= as_i64(self.cols) {
                        continue;
                    }
                    if ring != 0 && j != cy - ring && j != cy + ring && i != cx - ring && i != cx + ring {
                        continue;
                    }
                    if let Some(bin) = self.bins.get(&(j * as_i64(self.cols) + i)) {
                        found.extend(bin.iter().copied());
                    }
                }
            }
            if found.len() >= k {
                let mut d: Vec<f64> = found
                    .iter()
                    .map(|&q| match self.p.get(q) {
                        Some(p) => hypot(p.x - x, p.y - y),
                        None => f64::NAN,
                    })
                    .collect();
                d.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                if d.get(k - 1).copied().unwrap_or(f64::NAN) <= ring as f64 * self.cell || ring > maxr {
                    break;
                }
            } else if ring > maxr {
                break;
            }
            ring += 1;
        }
        let mut sorted: Vec<Near> = found
            .iter()
            .map(|&q| {
                let d = match self.p.get(q) {
                    Some(p) => hypot(p.x - x, p.y - y),
                    None => f64::NAN,
                };
                Near { q, d }
            })
            .collect();
        sorted.sort_by(|a, b| a.d.partial_cmp(&b.d).unwrap_or(std::cmp::Ordering::Equal));
        sorted.truncate(k);
        sorted
    }
}

fn neighbours_or(v: f64, d: f64) -> f64 {
    if v.is_finite() && v != 0.0 { v } else { d }
}
// --------------------------------------------------------------------------------------------------------------- estimators

type F1 = Box<dyn Fn(f64, f64) -> f64>;
type F2 = Box<dyn Fn(f64, f64) -> (f64, f64)>;

fn est_idw(p: &[GridPoint], ix: &Index, o: &GridOpts) -> F1 {
    let p = p.to_vec();
    let ix = ix.clone();
    let k = usize_of(neighbours_or(o.neighbours, 16.0).min(p.len() as f64)).unwrap_or(16).max(1);
    let pw = if fin(Some(&jnum(o.power))).is_some() && o.power > 0.0 { o.power } else { 2.0 };
    Box::new(move |x, y| {
        let mut sw = 0.0;
        let mut sz = 0.0;
        for n in ix.nearest(x, y, k) {
            if n.d < 1e-12 {
                return p.get(n.q).map(|q| q.z).unwrap_or(f64::NAN);
            }
            let w = 1.0 / pow(n.d, pw);
            sw += w;
            sz += w * p.get(n.q).map(|q| q.z).unwrap_or(f64::NAN);
        }
        sz / sw
    })
}

fn est_nearest(p: &[GridPoint], ix: &Index) -> F1 {
    let p = p.to_vec();
    let ix = ix.clone();
    Box::new(move |x, y| ix.nearest(x, y, 1).first().and_then(|n| p.get(n.q)).map(|q| q.z).unwrap_or(f64::NAN))
}

fn est_movavg(p: &[GridPoint], ix: &Index, o: &GridOpts, mean_spacing: f64) -> F1 {
    let p = p.to_vec();
    let ix = ix.clone();
    let r = if o.radius > 0.0 { o.radius } else { 2.5 * mean_spacing };
    let k = p.len().min(64);
    Box::new(move |x, y| {
        let near = ix.nearest(x, y, k);
        let mut n = 0usize;
        let mut s = 0.0;
        for q in &near {
            if q.d <= r {
                n += 1;
                s += p.get(q.q).map(|z| z.z).unwrap_or(f64::NAN);
            }
        }
        if n > 0 { s / n as f64 } else { near.first().and_then(|q| p.get(q.q)).map(|q| q.z).unwrap_or(f64::NAN) }
    })
}

fn est_shepard(p: &[GridPoint], ix: &Index, o: &GridOpts) -> F1 {
    let p = p.to_vec();
    let ix = ix.clone();
    let k = usize_of(neighbours_or(o.neighbours, 12.0).min(p.len() as f64)).unwrap_or(12).max(1);
    Box::new(move |x, y| {
        let near = ix.nearest(x, y, p.len().min(k + 1));
        let rr = near.last().map(|n| n.d * 1.0000001).unwrap_or(f64::NAN);
        let mut sw = 0.0;
        let mut sz = 0.0;
        for q in &near {
            if q.d < 1e-12 {
                return p.get(q.q).map(|z| z.z).unwrap_or(f64::NAN);
            }
            if q.d >= rr {
                continue;
            }
            let w = ((rr - q.d) / (rr * q.d)).powi(2);
            sw += w;
            sz += w * p.get(q.q).map(|z| z.z).unwrap_or(f64::NAN);
        }
        if sw != 0.0 { sz / sw } else { near.first().and_then(|q| p.get(q.q)).map(|z| z.z).unwrap_or(f64::NAN) }
    })
}

fn est_polyreg(p: &[GridPoint], o: &GridOpts) -> Option<F1> {
    let p = p.to_vec();
    let oo = if o.order.is_finite() && o.order != 0.0 { o.order } else { 1.0 };
    let order = usize_of(round(oo).clamp(1.0, 3.0)).unwrap_or(1);
    let mut terms: Vec<(u32, u32)> = Vec::new();
    for a in 0..=order {
        for b in 0..=(order.saturating_sub(a)) {
            terms.push((u32::try_from(a).unwrap_or(0), u32::try_from(b).unwrap_or(0)));
        }
    }
    let m = terms.len();
    if p.len() < m {
        return None;
    }
    let basis = |terms: &[(u32, u32)], x: f64, y: f64| -> Vec<f64> {
        terms.iter().map(|&(a, b)| pow(x, f64::from(a)) * pow(y, f64::from(b))).collect()
    };
    let mut a = Mat::new(m);
    let mut r = vec![0.0; m];
    for q in &p {
        let f = basis(&terms, q.x, q.y);
        for i in 0..m {
            if let Some(ri) = r.get_mut(i) {
                *ri += gv(&f, i) * q.z;
            }
            for j in 0..m {
                a.add(i, j, gv(&f, i) * gv(&f, j));
            }
        }
    }
    let c = solve(&mut a, &mut r)?;
    Some(Box::new(move |x, y| {
        let f = basis(&terms, x, y);
        let mut s = 0.0;
        for i in 0..m {
            s += gv(&c, i) * gv(&f, i);
        }
        s
    }))
}

fn est_localpoly(p: &[GridPoint], ix: &Index, o: &GridOpts) -> F1 {
    let p = p.to_vec();
    let ix = ix.clone();
    let k = usize_of(neighbours_or(o.neighbours, 16.0).min(p.len() as f64)).unwrap_or(16).max(1);
    Box::new(move |x, y| {
        let near = ix.nearest(x, y, p.len().min(k).max(1));
        let z0 = near.first().and_then(|n| p.get(n.q)).map(|q| q.z).unwrap_or(f64::NAN);
        if near.first().map(|n| n.d).unwrap_or(f64::INFINITY) < 1e-12 {
            return z0;
        }
        let h = near.last().map(|n| n.d * 1.0000001).unwrap_or(f64::NAN);
        let quad = near.len() >= 8;
        let terms: Vec<(u32, u32)> = if quad { vec![(0, 0), (1, 0), (0, 1), (2, 0), (1, 1), (0, 2)] } else { vec![(0, 0), (1, 0), (0, 1)] };
        let m = terms.len();
        if near.len() < m {
            return z0;
        }
        let mut a = Mat::new(m);
        let mut r = vec![0.0; m];
        for q in &near {
            let pq = p.get(q.q).copied().unwrap_or_default();
            let w = (1.0 - (q.d / h).powi(2)).powi(2) + 1e-6;
            let dx = pq.x - x;
            let dy = pq.y - y;
            let f: Vec<f64> = terms.iter().map(|&(ta, tb)| pow(dx, f64::from(ta)) * pow(dy, f64::from(tb))).collect();
            for i in 0..m {
                if let Some(ri) = r.get_mut(i) {
                    *ri += w * gv(&f, i) * pq.z;
                }
                for j in 0..m {
                    a.add(i, j, w * gv(&f, i) * gv(&f, j));
                }
            }
        }
        for i in 0..m {
            let aii = a.get(i, i);
            let base = if aii != 0.0 && !aii.is_nan() { aii } else { 1.0 };
            a.add(i, i, 1e-9 * base);
        }
        match solve(&mut a, &mut r) {
            Some(c) => gv(&c, 0),
            None => z0,
        }
    })
}

fn est_rbf(p: &[GridPoint], o: &GridOpts, spacing: f64, notes: &mut Vec<Value>) -> Option<F1> {
    let mut s = p.to_vec();
    if p.len() > 1500 {
        let n = p.len();
        let mut thinned: Vec<GridPoint> = Vec::with_capacity(1500);
        for i in 0..1500 {
            let idx = i * n / 1500;
            if let Some(q) = p.get(idx) {
                thinned.push(*q);
            }
        }
        s = thinned;
        notes.push(json!({ "code": "rbf.thinned", "used": s.len(), "of": n }));
    }
    let n = s.len();
    let r0 = if o.radius > 0.0 { o.radius } else { spacing };
    let c2 = r0 * r0;
    let phi = move |d2: f64| -> f64 { (d2 + c2).sqrt() };
    let mut a = Mat::new(n + 3);
    let mut b = vec![0.0; n + 3];
    for i in 0..n {
        let si = s.get(i).copied().unwrap_or_default();
        for j in 0..n {
            let sj = s.get(j).copied().unwrap_or_default();
            a.set(i, j, phi((si.x - sj.x).powi(2) + (si.y - sj.y).powi(2)));
        }
        a.set(i, n, 1.0);
        a.set(n, i, 1.0);
        a.set(i, n + 1, si.x);
        a.set(n + 1, i, si.x);
        a.set(i, n + 2, si.y);
        a.set(n + 2, i, si.y);
        if let Some(bi) = b.get_mut(i) {
            *bi = si.z;
        }
    }
    let w = solve(&mut a, &mut b)?;
    Some(Box::new(move |x, y| {
        let mut v = gv(&w, n) + gv(&w, n + 1) * x + gv(&w, n + 2) * y;
        for i in 0..n {
            let si = s.get(i).copied().unwrap_or_default();
            v += gv(&w, i) * phi((x - si.x).powi(2) + (y - si.y).powi(2));
        }
        v
    }))
}

fn circum4(qx: f64, qy: f64, ax: f64, ay: f64, bx: f64, by: f64) -> (f64, f64) {
    let d = 2.0 * (qx * (ay - by) + ax * (by - qy) + bx * (qy - ay));
    let q2 = qx * qx + qy * qy;
    let a2 = ax * ax + ay * ay;
    let b2 = bx * bx + by * by;
    ((q2 * (ay - by) + a2 * (by - qy) + b2 * (qy - ay)) / d, (q2 * (bx - ax) + a2 * (qx - bx) + b2 * (ax - qx)) / d)
}

/// Natural-neighbour interpolation with Laplace (non-Sibsonian) weights from the Delaunay triangulation of the points.
fn est_natural(p: &[GridPoint], ix: &Index) -> Option<F1> {
    let zpts: Vec<ZPt> = p.iter().map(|q| ZPt { x: q.x, y: q.y, z: Some(q.z) }).collect();
    let built = tin::build_surface(&zpts, &[], None, 0.0);
    let surface = built.surface?;
    let n_t = surface.n_t;
    let tris = surface.tris.as_vec().clone();
    let mut cc = vec![0.0; n_t * 3];
    for t in 0..n_t {
        let a = tris.get(3 * t).copied().unwrap_or(0) as usize;
        let b = tris.get(3 * t + 1).copied().unwrap_or(0) as usize;
        let c = tris.get(3 * t + 2).copied().unwrap_or(0) as usize;
        let xa = surface.x.g(a);
        let ya = surface.y.g(a);
        let xb = surface.x.g(b);
        let yb = surface.y.g(b);
        let xc = surface.x.g(c);
        let yc = surface.y.g(c);
        let d = 2.0 * (xa * (yb - yc) + xb * (yc - ya) + xc * (ya - yb));
        let a2 = xa * xa + ya * ya;
        let b2 = xb * xb + yb * yb;
        let c2 = xc * xc + yc * yc;
        let ux = (a2 * (yb - yc) + b2 * (yc - ya) + c2 * (ya - yb)) / d;
        let uy = (a2 * (xc - xb) + b2 * (xa - xc) + c2 * (xb - xa)) / d;
        sv(&mut cc, 3 * t, ux);
        sv(&mut cc, 3 * t + 1, uy);
        sv(&mut cc, 3 * t + 2, (xa - ux).powi(2) + (ya - uy).powi(2));
    }
    let cell = (ix.cell * 2.0).max(1e-9);
    let mut bins: std::collections::HashMap<i64, Vec<usize>> = std::collections::HashMap::new();
    let mut big: Vec<usize> = Vec::new();
    for t in 0..n_t {
        let r = gv(&cc, 3 * t + 2).max(0.0).sqrt();
        if !(r < cell * 8.0) {
            big.push(t);
            continue;
        }
        let cx = gv(&cc, 3 * t);
        let cy = gv(&cc, 3 * t + 1);
        let j0 = i64_of_f(((cy - r) / cell).floor());
        let j1 = i64_of_f(((cy + r) / cell).floor());
        let i0 = i64_of_f(((cx - r) / cell).floor());
        let i1 = i64_of_f(((cx + r) / cell).floor());
        for j in j0..=j1 {
            for i in i0..=i1 {
                bins.entry(j * 100_003 + i).or_default().push(t);
            }
        }
    }
    let p = p.to_vec();
    let ix = ix.clone();
    Some(Box::new(move |px, py| {
        let x = px - surface.ox;
        let y = py - surface.oy;
        let mut cav: Vec<usize> = Vec::new();
        let test = |t: usize, cav: &mut Vec<usize>| {
            let dx = x - gv(&cc, 3 * t);
            let dy = y - gv(&cc, 3 * t + 1);
            if dx * dx + dy * dy < gv(&cc, 3 * t + 2) {
                cav.push(t);
            }
        };
        if let Some(list) = bins.get(&(i64_of_f((y / cell).floor()) * 100_003 + i64_of_f((x / cell).floor()))) {
            for &t in list {
                test(t, &mut cav);
            }
        }
        for &t in &big {
            test(t, &mut cav);
        }
        let fallback = || -> f64 { ix.nearest(px, py, 1).first().and_then(|n| p.get(n.q)).map(|q| q.z).unwrap_or(f64::NAN) };
        if cav.is_empty() {
            return fallback();
        }
        let mut edges: Vec<(u32, u32)> = Vec::new();
        let mut eset: std::collections::HashSet<(u32, u32)> = std::collections::HashSet::new();
        for &t in &cav {
            for e in 0..3 {
                let a = tris.get(3 * t + e).copied().unwrap_or(0);
                let b = tris.get(3 * t + (e + 1) % 3).copied().unwrap_or(0);
                if eset.insert((a, b)) {
                    edges.push((a, b));
                }
            }
        }
        let mut bnd: Vec<(u32, u32)> = Vec::new();
        for &(a, b) in &edges {
            if !eset.contains(&(b, a)) {
                bnd.push((a, b));
            }
        }
        let mut next: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
        let mut dup = false;
        for &(a, b) in &bnd {
            if next.insert(a, b).is_some() {
                dup = true;
            }
        }
        if dup || next.len() != bnd.len() || bnd.is_empty() {
            return fallback();
        }
        let start = bnd.first().map(|e| e.0).unwrap_or(0);
        let mut cyc: Vec<u32> = vec![start];
        let mut v = next.get(&start).copied();
        while let Some(nv) = v {
            if nv == start {
                break;
            }
            cyc.push(nv);
            if cyc.len() > bnd.len() {
                return fallback();
            }
            v = next.get(&nv).copied();
        }
        if cyc.len() != bnd.len() {
            return fallback();
        }
        let n = cyc.len();
        let mut cen: Vec<(f64, f64)> = Vec::with_capacity(n);
        for i in 0..n {
            let a = cyc.get(i).copied().unwrap_or(0) as usize;
            let b = cyc.get((i + 1) % n).copied().unwrap_or(0) as usize;
            cen.push(circum4(x, y, surface.x.g(a), surface.y.g(a), surface.x.g(b), surface.y.g(b)));
        }
        let mut sw = 0.0;
        let mut sz = 0.0;
        for i in 0..n {
            let a = cyc.get(i).copied().unwrap_or(0) as usize;
            let dist = hypot(surface.x.g(a) - x, surface.y.g(a) - y);
            if dist < 1e-12 {
                return surface.z.g(a);
            }
            let c0 = cen.get((i + n - 1) % n).copied().unwrap_or((f64::NAN, f64::NAN));
            let c1 = cen.get(i).copied().unwrap_or((f64::NAN, f64::NAN));
            let w = hypot(c1.0 - c0.0, c1.1 - c0.1) / dist;
            if !w.is_finite() {
                return fallback();
            }
            sw += w;
            sz += w * surface.z.g(a);
        }
        if sw > 0.0 { sz / sw } else { fallback() }
    }))
}

/// Data metrics: a statistic of the points near each node (a count of 0 is a real answer).
fn est_metric(p: &[GridPoint], ix: &Index, o: &GridOpts, spacing: f64, metric: &'static str) -> F1 {
    let p = p.to_vec();
    let ix = ix.clone();
    let r = if o.radius > 0.0 { o.radius } else { 2.5 * spacing };
    let k = p.len().min(256);
    Box::new(move |x, y| {
        let near: Vec<f64> = ix.nearest(x, y, k).into_iter().filter(|q| q.d <= r).filter_map(|q| p.get(q.q).map(|z| z.z)).collect();
        let n = near.len();
        if metric == "count" {
            return n as f64;
        }
        if n == 0 {
            return f64::NAN;
        }
        let sum: f64 = near.iter().sum();
        match metric {
            "mean" => sum / n as f64,
            "min" => near.iter().copied().fold(f64::INFINITY, f64::min),
            "max" => near.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            "range" => {
                let lo = near.iter().copied().fold(f64::INFINITY, f64::min);
                let hi = near.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                hi - lo
            }
            _ => {
                let m = sum / n as f64;
                (near.iter().map(|z| (z - m).powi(2)).sum::<f64>() / n as f64).sqrt()
            }
        }
    })
}

// --------------------------------------------------------------------------------------------------------------- kriging

#[derive(Clone, Copy, Debug)]
pub struct Variogram {
    pub range: f64,
    pub sill: f64,
    pub nugget: f64,
}

/// Spherical variogram fitted to the points: nugget 0, the range that gives the least squared misfit, the sill with it.
pub fn fit_variogram(p: &[GridPoint]) -> Variogram {
    let s: Vec<GridPoint> = if p.len() > 400 { (0..400).filter_map(|i| p.get(i * p.len() / 400).copied()).collect() } else { p.to_vec() };
    let mut pairs: Vec<(f64, f64)> = Vec::new();
    let mut max_d = 0.0f64;
    for i in 0..s.len() {
        let pi = s.get(i).copied().unwrap_or_default();
        for j in (i + 1)..s.len() {
            let pj = s.get(j).copied().unwrap_or_default();
            let d = hypot(pi.x - pj.x, pi.y - pj.y);
            if d > max_d {
                max_d = d;
            }
            pairs.push((d, 0.5 * (pi.z - pj.z).powi(2)));
        }
    }
    if pairs.is_empty() || max_d == 0.0 {
        return Variogram { range: 1.0, sill: 1e-9, nugget: 0.0 };
    }
    let nb = 15usize;
    let mut sum = vec![0.0f64; nb];
    let mut cnt = vec![0.0f64; nb];
    let mut dm = vec![0.0f64; nb];
    let lim = max_d / 2.0;
    for &(d, g) in &pairs {
        if d > lim {
            continue;
        }
        let b = (d / lim * nb as f64).floor();
        let b = if b.is_nan() || b < 0.0 { 0 } else { usize_of(b.min((nb - 1) as f64)).unwrap_or(0).min(nb - 1) };
        if let Some(x) = sum.get_mut(b) {
            *x += g;
        }
        if let Some(x) = cnt.get_mut(b) {
            *x += 1.0;
        }
        if let Some(x) = dm.get_mut(b) {
            *x += d;
        }
    }
    let mut bins: Vec<(f64, f64, f64)> = Vec::new();
    for b in 0..nb {
        let c = gv(&cnt, b);
        if c != 0.0 {
            bins.push((gv(&dm, b) / c, gv(&sum, b) / c, c));
        }
    }
    if bins.is_empty() {
        return Variogram { range: max_d, sill: 1e-9, nugget: 0.0 };
    }
    let mut best: Option<(f64, f64, f64)> = None;
    for r in 1..=24 {
        let range = lim * r as f64 / 16.0;
        let sh = |h: f64| -> f64 { if h >= range { 1.0 } else { 1.5 * h / range - 0.5 * (h / range).powi(3) } };
        let mut num = 0.0;
        let mut den = 0.0;
        for &(h, g, n) in &bins {
            num += n * g * sh(h);
            den += n * sh(h).powi(2);
        }
        let sill = (if den != 0.0 { num / den } else { 0.0 }).max(1e-12);
        let mut sse = 0.0;
        for &(h, g, n) in &bins {
            sse += n * (g - sill * sh(h)).powi(2);
        }
        if best.is_none_or(|(_, _, bse)| sse < bse) {
            best = Some((range, sill, sse));
        }
    }
    match best {
        Some((range, sill, _)) => Variogram { range, sill, nugget: 0.0 },
        None => Variogram { range: 1.0, sill: 1e-9, nugget: 0.0 },
    }
}

fn fit_kriging(p: &[GridPoint], ix: &Index, neighbours: f64, notes: &mut Vec<Value>) -> F2 {
    let p = p.to_vec();
    let ix = ix.clone();
    let v = fit_variogram(&p);
    let k = usize_of(neighbours_or(neighbours, 16.0).min(p.len() as f64)).unwrap_or(16).max(1);
    notes.push(json!({ "code": "kriging.variogram", "range": jnum(v.range), "sill": jnum(v.sill) }));
    let gam = move |h: f64| -> f64 {
        if h <= 0.0 {
            0.0
        } else if h >= v.range {
            v.sill + v.nugget
        } else {
            v.nugget + v.sill * (1.5 * h / v.range - 0.5 * (h / v.range).powi(3))
        }
    };
    Box::new(move |x, y| {
        let near = ix.nearest(x, y, k);
        let first = near.first().copied().unwrap_or(Near { q: 0, d: f64::NAN });
        if first.d < 1e-12 {
            return (p.get(first.q).map(|q| q.z).unwrap_or(f64::NAN), 0.0);
        }
        let n = near.len();
        let mut a = Mat::new(n + 1);
        for r in 0..=n {
            for c in 0..=n {
                a.set(r, c, 1.0);
            }
        }
        let mut b = vec![1.0; n + 1];
        for i in 0..n {
            let qi = near.get(i).copied().unwrap_or(first);
            let pi = p.get(qi.q).copied().unwrap_or_default();
            for j in 0..n {
                let qj = near.get(j).copied().unwrap_or(first);
                let pj = p.get(qj.q).copied().unwrap_or_default();
                a.set(i, j, gam(hypot(pi.x - pj.x, pi.y - pj.y)));
            }
            a.set(i, i, 0.0);
            if let Some(bi) = b.get_mut(i) {
                *bi = gam(qi.d);
            }
        }
        a.set(n, n, 0.0);
        match solve(&mut a, &mut b) {
            None => (p.get(first.q).map(|q| q.z).unwrap_or(f64::NAN), f64::NAN),
            Some(w) => {
                let mut z = 0.0;
                let mut s2 = gv(&w, n);
                for i in 0..n {
                    let qi = near.get(i).copied().unwrap_or(first);
                    z += gv(&w, i) * p.get(qi.q).map(|q| q.z).unwrap_or(f64::NAN);
                    s2 += gv(&w, i) * gv(&b, i);
                }
                (z, s2.max(0.0).sqrt())
            }
        }
    })
}

/// The second reading of cokriging.
#[derive(Clone, Copy, Debug, Default)]
pub struct SecondPt {
    pub x: f64,
    pub y: f64,
    pub v: f64,
}

/// A point that carries both the height and the second reading (the cross-variogram comes from them).
#[derive(Clone, Copy, Debug, Default)]
pub struct BothPt {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub v: f64,
}

/// A fixed model for the hand-worked cokriging test (`o.model = { range, b11, b22, rho }`).
#[derive(Clone, Copy, Debug)]
pub struct CokModel {
    pub range: f64,
    pub b11: f64,
    pub b22: f64,
    pub rho: f64,
}

/// The options of [`est_cokriging`].
#[derive(Clone, Debug, Default)]
pub struct CokOpts {
    pub second: Vec<SecondPt>,
    pub both: Vec<BothPt>,
    pub model: Option<CokModel>,
    pub neighbours: f64,
}

fn sill_of(pairs: &[(f64, f64)], range: f64, lim: f64) -> (f64, f64) {
    let nb = 15usize;
    let mut sum = vec![0.0f64; nb];
    let mut cnt = vec![0.0f64; nb];
    let mut dm = vec![0.0f64; nb];
    for &(d, g) in pairs {
        if d > lim {
            continue;
        }
        let b = (d / lim * nb as f64).floor();
        let b = if b.is_nan() || b < 0.0 { 0 } else { usize_of(b.min((nb - 1) as f64)).unwrap_or(0).min(nb - 1) };
        if let Some(x) = sum.get_mut(b) {
            *x += g;
        }
        if let Some(x) = cnt.get_mut(b) {
            *x += 1.0;
        }
        if let Some(x) = dm.get_mut(b) {
            *x += d;
        }
    }
    let mut num = 0.0;
    let mut den = 0.0;
    let mut n = 0.0;
    for b in 0..nb {
        let c = gv(&cnt, b);
        if c == 0.0 {
            continue;
        }
        let h = gv(&dm, b) / c;
        let sh = if h >= range { 1.0 } else { 1.5 * h / range - 0.5 * (h / range).powi(3) };
        num += c * (gv(&sum, b) / c) * sh;
        den += c * sh * sh;
        n += c;
    }
    (if den != 0.0 { num / den } else { 0.0 }, n)
}

fn evenly<T: Clone>(a: &[T], m: usize) -> Vec<T> {
    if a.len() > m { (0..m).filter_map(|i| a.get(i * a.len() / m).cloned()).collect() } else { a.to_vec() }
}

/// Ordinary cokriging of the primary variable (z) with a second reading (v) carried by some points. Linear model of
/// coregionalization with ONE spherical structure (range fitted to the heights); cross-correlation clamped to ±0.95.
pub fn est_cokriging(p: &[GridPoint], ix: &Index, o: &CokOpts, spacing: f64, notes: &mut Vec<Value>, bounds: Bounds) -> Option<F2> {
    let s2 = o.second.clone();
    let bset = o.both.clone();
    if o.model.is_none() && (s2.len() < 8 || bset.len() < 8) {
        notes.push(json!({ "code": "cokriging.none", "n": s2.len(), "both": bset.len() }));
        return Some(fit_kriging(p, ix, o.neighbours, notes));
    }
    let fixed = o.model;
    let v1 = match fixed {
        Some(m) => Variogram { range: m.range, sill: m.b11, nugget: 0.0 },
        None => fit_variogram(p),
    };
    let range = v1.range;
    let b11 = v1.sill;
    let (b22, b12) = match fixed {
        Some(m) => (m.b22, m.rho * (b11 * m.b22).sqrt()),
        None => {
            let sample = evenly(&s2, 400);
            let cross = evenly(&bset, 400);
            let mut max_d = 0.0f64;
            let mut pv: Vec<(f64, f64)> = Vec::new();
            let mut pc: Vec<(f64, f64)> = Vec::new();
            for i in 0..sample.len() {
                let a = sample.get(i).copied().unwrap_or_default();
                for j in (i + 1)..sample.len() {
                    let b = sample.get(j).copied().unwrap_or_default();
                    let d = hypot(a.x - b.x, a.y - b.y);
                    if d > max_d {
                        max_d = d;
                    }
                    pv.push((d, 0.5 * (a.v - b.v).powi(2)));
                }
            }
            for i in 0..cross.len() {
                let a = cross.get(i).copied().unwrap_or_default();
                for j in (i + 1)..cross.len() {
                    let b = cross.get(j).copied().unwrap_or_default();
                    let d = hypot(a.x - b.x, a.y - b.y);
                    if d > max_d {
                        max_d = d;
                    }
                    pc.push((d, 0.5 * (a.z - b.z) * (a.v - b.v)));
                }
            }
            let lim = (max_d / 2.0).max(range / 2.0);
            let b22 = sill_of(&pv, range, lim).0.max(1e-12);
            let b12raw = sill_of(&pc, range, lim).0;
            let rho = (b12raw / (b11 * b22).sqrt()).clamp(-0.95, 0.95);
            (b22, rho * (b11 * b22).sqrt())
        }
    };
    let rho = if b11 * b22 != 0.0 { b12 / (b11 * b22).sqrt() } else { 0.0 };
    notes.push(json!({ "code": "cokriging.model", "range": jnum(range), "rho": jnum(rho), "n2": s2.len(), "both": bset.len() }));
    let shape = move |h: f64| -> f64 { if h >= range { 0.0 } else { 1.0 - (1.5 * h / range - 0.5 * (h / range).powi(3)) } };
    let p = p.to_vec();
    let ix = ix.clone();
    let k1 = usize_of(neighbours_or(o.neighbours, 16.0).min(p.len() as f64)).unwrap_or(16).max(1);
    let k2 = usize_of(neighbours_or(o.neighbours, 16.0).min(s2.len() as f64)).unwrap_or(16).max(1);
    let mut bnds = bounds;
    for q in &s2 {
        bnds.min_x = bnds.min_x.min(q.x);
        bnds.min_y = bnds.min_y.min(q.y);
        bnds.max_x = bnds.max_x.max(q.x);
        bnds.max_y = bnds.max_y.max(q.y);
    }
    let pxy2: Vec<P2> = s2.iter().map(|q| P2 { x: q.x, y: q.y }).collect();
    let ix2 = make_index(&pxy2, bnds);
    let _ = spacing;
    Some(Box::new(move |x, y| {
        let n1 = ix.nearest(x, y, k1);
        let first = n1.first().copied().unwrap_or(Near { q: 0, d: f64::NAN });
        if first.d < 1e-12 {
            return (p.get(first.q).map(|q| q.z).unwrap_or(f64::NAN), 0.0);
        }
        let n2 = ix2.nearest(x, y, k2);
        let a = n1.len();
        let b = n2.len();
        let n = a + b + 2;
        let mut mat = Mat::new(n);
        let mut r = vec![0.0; n];
        for i in 0..a {
            let ni = n1.get(i).copied().unwrap_or(first);
            let pxi = p.get(ni.q).copied().unwrap_or_default();
            for j in 0..a {
                let nj = n1.get(j).copied().unwrap_or(first);
                let pxj = p.get(nj.q).copied().unwrap_or_default();
                mat.set(i, j, b11 * shape(hypot(pxi.x - pxj.x, pxi.y - pxj.y)));
            }
            for j in 0..b {
                let nj = n2.get(j).copied().unwrap_or(Near { q: 0, d: f64::NAN });
                let sxj = s2.get(nj.q).copied().unwrap_or_default();
                let c = b12 * shape(hypot(pxi.x - sxj.x, pxi.y - sxj.y));
                mat.set(i, a + j, c);
                mat.set(a + j, i, c);
            }
            mat.set(i, a + b, 1.0);
            mat.set(a + b, i, 1.0);
            if let Some(ri) = r.get_mut(i) {
                *ri = b11 * shape(ni.d);
            }
        }
        for i in 0..b {
            let ni = n2.get(i).copied().unwrap_or(Near { q: 0, d: f64::NAN });
            let sxi = s2.get(ni.q).copied().unwrap_or_default();
            for j in 0..b {
                let nj = n2.get(j).copied().unwrap_or(Near { q: 0, d: f64::NAN });
                let sxj = s2.get(nj.q).copied().unwrap_or_default();
                mat.set(a + i, a + j, b22 * shape(hypot(sxi.x - sxj.x, sxi.y - sxj.y)));
            }
            mat.set(a + i, a + b + 1, 1.0);
            mat.set(a + b + 1, a + i, 1.0);
            if let Some(ri) = r.get_mut(a + i) {
                *ri = b12 * shape(ni.d);
            }
        }
        if let Some(ri) = r.get_mut(a + b) {
            *ri = 1.0;
        }
        let rhs = r.clone();
        match solve(&mut mat, &mut r) {
            None => (p.get(first.q).map(|q| q.z).unwrap_or(f64::NAN), f64::NAN),
            Some(w) => {
                let mut z = 0.0;
                let mut s2v = b11 - gv(&w, a + b);
                for i in 0..a {
                    let ni = n1.get(i).copied().unwrap_or(first);
                    z += gv(&w, i) * p.get(ni.q).map(|q| q.z).unwrap_or(f64::NAN);
                    s2v -= gv(&w, i) * gv(&rhs, i);
                }
                for j in 0..b {
                    let nj = n2.get(j).copied().unwrap_or(Near { q: 0, d: f64::NAN });
                    let sx = s2.get(nj.q).copied().unwrap_or_default();
                    z += gv(&w, a + j) * sx.v;
                    s2v -= gv(&w, a + j) * gv(&rhs, a + j);
                }
                (z, s2v.max(0.0).sqrt())
            }
        }
    }))
}

// ------------------------------------------------------------------------------------------------------------ min curvature

#[allow(clippy::too_many_arguments)]
fn min_curv(c: &[GridPoint], nx: usize, ny: usize, x0: f64, y0: f64, step: f64, inside: &[u8], z: &mut [f64], notes: &mut Vec<Value>) {
    let n = nx * ny;
    let mut pin = vec![f64::NAN; n];
    let mut cnt = vec![0u32; n];
    for p in c {
        let i = usize_of(round((p.x - x0) / step).clamp(0.0, (nx.saturating_sub(1)) as f64)).unwrap_or(0);
        let j = usize_of(round((p.y - y0) / step).clamp(0.0, (ny.saturating_sub(1)) as f64)).unwrap_or(0);
        let k = j * nx + i;
        let old = gv(&pin, k);
        sv(&mut pin, k, if old.is_nan() { p.z } else { old + p.z });
        if let Some(q) = cnt.get_mut(k) {
            *q = q.saturating_add(1);
        }
    }
    for k in 0..n {
        if cnt.get(k).copied().unwrap_or(0) > 1 {
            let v = gv(&pin, k) / cnt.get(k).copied().unwrap_or(1) as f64;
            sv(&mut pin, k, v);
        }
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in c {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    let pxy: Vec<P2> = c.iter().map(|q| P2 { x: q.x, y: q.y }).collect();
    let ix = make_index(&pxy, Bounds { min_x, min_y, max_x, max_y });
    let f = est_idw(c, &ix, &GridOpts { power: 2.0, neighbours: 8.0, ..GridOpts::default() });
    let mut v = vec![0.0; n];
    for j in 0..ny {
        for i in 0..nx {
            let k = j * nx + i;
            let pv = gv(&pin, k);
            let val = if pv.is_nan() { f(x0 + i as f64 * step, y0 + j as f64 * step) } else { pv };
            sv(&mut v, k, val);
        }
    }
    let g = |v: &Vec<f64>, i: i64, j: i64| -> f64 {
        let jj = usize::try_from(j.clamp(0, as_i64(ny.saturating_sub(1)))).unwrap_or(0);
        let ii = usize::try_from(i.clamp(0, as_i64(nx.saturating_sub(1)))).unwrap_or(0);
        gv(v, jj * nx + ii)
    };
    let (mut zmin, mut zmax) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in c {
        zmin = zmin.min(p.z);
        zmax = zmax.max(p.z);
    }
    let spread = zmax - zmin;
    let tol = 1e-5 * if spread != 0.0 { spread } else { 1.0 };
    let mut it = 0usize;
    let mut delta = f64::INFINITY;
    while it < 3000 && delta > tol {
        delta = 0.0;
        for j in 0..ny {
            for i in 0..nx {
                let k = j * nx + i;
                if !gv(&pin, k).is_nan() {
                    continue;
                }
                let (ii, jj) = (i64::try_from(i).unwrap_or(0), i64::try_from(j).unwrap_or(0));
                let nz = (8.0 * (g(&v, ii - 1, jj) + g(&v, ii + 1, jj) + g(&v, ii, jj - 1) + g(&v, ii, jj + 1))
                    - 2.0 * (g(&v, ii - 1, jj - 1) + g(&v, ii + 1, jj - 1) + g(&v, ii - 1, jj + 1) + g(&v, ii + 1, jj + 1))
                    - (g(&v, ii - 2, jj) + g(&v, ii + 2, jj) + g(&v, ii, jj - 2) + g(&v, ii, jj + 2)))
                    / 20.0;
                let old = gv(&v, k);
                delta = delta.max((nz - old).abs());
                sv(&mut v, k, old + 0.9 * (nz - old));
            }
        }
        it += 1;
    }
    notes.push(json!({ "code": "mincurv.iter", "n": it, "converged": delta <= tol }));
    for k in 0..n {
        if inside.get(k).copied().unwrap_or(0) != 0 {
            sv(z, k, gv(&v, k));
        }
    }
}

// ------------------------------------------------------------------------------------------------------------------- ABOS

#[allow(clippy::too_many_arguments)]
fn abos(
    c: &[GridPoint],
    nx: usize,
    ny: usize,
    x0: f64,
    y0: f64,
    step: f64,
    inside: &[u8],
    z: &mut [f64],
    o: &GridOpts,
    notes: &mut Vec<Value>,
) {
    let q = if fin(Some(&jnum(o.abos_q))).is_some() && o.abos_q > 0.0 { o.abos_q } else { 0.5 };
    let acc = if fin(Some(&jnum(o.abos_accuracy))).is_some() && o.abos_accuracy >= 0.0 { o.abos_accuracy } else { 1.0 };
    let les = o.abos_les;
    // 4.2.1 filtering (points sorted by x)
    let mut f: Vec<Option<GridPoint>> = c.iter().map(|p| Some(GridPoint { x: p.x, y: p.y, z: p.z, v: p.v })).collect();
    crate::js::sort_by(&mut f, |a, b| match (a, b) {
        (Some(x), Some(y)) => x.x - y.x,
        _ => 0.0,
    });
    let mut merged = 0usize;
    let mut i = 0usize;
    while i < f.len() {
        let Some(fi) = f.get(i).copied().flatten() else {
            i += 1;
            continue;
        };
        let _ = fi;
        let mut j = i + 1;
        while j < f.len() {
            let Some(fj) = f.get(j).copied().flatten() else {
                j += 1;
                continue;
            };
            let Some(cur) = f.get(i).copied().flatten() else { break };
            if !((fj.x - cur.x).abs() < step) {
                break;
            }
            if (fj.y - cur.y).abs() >= step {
                j += 1;
                continue;
            }
            if let Some(slot) = f.get_mut(i) {
                *slot = Some(GridPoint { x: (cur.x + fj.x) / 2.0, y: (cur.y + fj.y) / 2.0, z: (cur.z + fj.z) / 2.0, v: None });
            }
            if let Some(slot) = f.get_mut(j) {
                *slot = None;
            }
            merged += 1;
            j += 1;
        }
        i += 1;
    }
    let d: Vec<GridPoint> = f.into_iter().flatten().collect();
    let n = d.len();
    let nn = nx * ny;
    let (mut z1, mut z2) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut bx0, mut by0, mut bx1, mut by1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in &d {
        z1 = z1.min(p.z);
        z2 = z2.max(p.z);
        bx0 = bx0.min(p.x);
        by0 = by0.min(p.y);
        bx1 = bx1.max(p.x);
        by1 = by1.max(p.y);
    }
    // 4.2.3 NB, K and the vector (u, v) from each node to its nearest point's node
    let pxy: Vec<P2> = d.iter().map(|p| P2 { x: p.x, y: p.y }).collect();
    let ix = make_index(&pxy, Bounds { min_x: bx0, min_y: by0, max_x: bx1, max_y: by1 });
    let mut nb = vec![0usize; nn];
    let mut kk = vec![0.0f64; nn];
    let mut uu = vec![0.0f64; nn];
    let mut vv = vec![0.0f64; nn];
    let mut kmax = 0.0f64;
    for j in 0..ny {
        for i in 0..nx {
            let m = j * nx + i;
            let r = ix.nearest(x0 + i as f64 * step, y0 + j as f64 * step, 1);
            let r = r.first().copied().unwrap_or(Near { q: 0, d: f64::NAN });
            if let Some(s) = nb.get_mut(m) {
                *s = r.q;
            }
            let km = round(r.d / step);
            if let Some(s) = kk.get_mut(m) {
                *s = km;
            }
            if km > kmax {
                kmax = km;
            }
            let dp = d.get(r.q).copied().unwrap_or_default();
            if let Some(s) = uu.get_mut(m) {
                *s = round((dp.x - x0) / step) - i as f64;
            }
            if let Some(s) = vv.get_mut(m) {
                *s = round((dp.y - y0) / step) - j as f64;
            }
        }
    }
    let kl = kmax.max(10.0);
    let lc = 1.0 / ((0.107 * kl - 0.714) * kl);
    let cl = |v: f64, hi: usize| -> f64 {
        if v < 0.0 {
            0.0
        } else if v > hi as f64 {
            hi as f64
        } else {
            v
        }
    };
    let g = |a: &Vec<f64>, i: f64, j: f64| -> f64 {
        let jj = usize_of(cl(j, ny.saturating_sub(1))).unwrap_or(0);
        let ii = usize_of(cl(i, nx.saturating_sub(1))).unwrap_or(0);
        gv(a, jj * nx + ii)
    };
    let bil = |a: &Vec<f64>, x: f64, y: f64| -> f64 {
        let fx = (x - x0) / step;
        let fy = (y - y0) / step;
        let i = usize_of(fx.floor().clamp(0.0, (nx.saturating_sub(2)) as f64)).unwrap_or(0);
        let j = usize_of(fy.floor().clamp(0.0, (ny.saturating_sub(2)) as f64)).unwrap_or(0);
        let tx = fx - i as f64;
        let ty = fy - j as f64;
        gv(a, j * nx + i) * (1.0 - tx) * (1.0 - ty)
            + gv(a, j * nx + i + 1) * tx * (1.0 - ty)
            + gv(a, (j + 1) * nx + i) * (1.0 - tx) * ty
            + gv(a, (j + 1) * nx + i + 1) * tx * ty
    };
    let mut dz: Vec<f64> = d.iter().map(|p| p.z).collect();
    let mut p = vec![0.0; nn];
    let mut t = vec![0.0; nn];
    let mut w = vec![0.0; nn];
    let mut dp = vec![0.0; nn];
    let mut prev_max = f64::INFINITY;
    let mut cycles = 0usize;
    let mut converged = false;
    let mut max_diff = f64::INFINITY;
    let mut stalled = false;
    let tol = acc * (z2 - z1) / 100.0;
    let n_ten = round(4.0f64.max((kmax / 2.0).floor() + 2.0));
    let n_sm = round(4.0f64.max((kmax * kmax / 16.0).floor()));
    while cycles < 200 {
        cycles += 1;
        // 4.2.4
        for m in 0..nn {
            let val = gv(&dz, nb.get(m).copied().unwrap_or(0));
            sv(&mut p, m, val);
        }
        // 4.2.5 tensioning
        let mut nn_ = n_ten;
        while nn_ >= 1.0 {
            for j in 0..ny {
                for i in 0..nx {
                    let m = j * nx + i;
                    let k = kk.get(m).copied().unwrap_or(0.0).min(nn_);
                    let val = if k != 0.0 {
                        (g(&p, i as f64 + k, j as f64)
                            + g(&p, i as f64, j as f64 + k)
                            + g(&p, i as f64 - k, j as f64)
                            + g(&p, i as f64, j as f64 - k))
                            / 4.0
                    } else {
                        gv(&p, m)
                    };
                    sv(&mut t, m, val);
                }
            }
            std::mem::swap(&mut p, &mut t);
            nn_ -= 1.0;
        }
        // 4.2.6 linear tensioning
        let mut nn_ = n_ten;
        while nn_ >= 1.0 {
            for j in 0..ny {
                for i in 0..nx {
                    let m = j * nx + i;
                    let km = kk.get(m).copied().unwrap_or(0.0);
                    if km == 0.0 {
                        let val = gv(&p, m);
                        sv(&mut t, m, val);
                        continue;
                    }
                    let mut u = uu.get(m).copied().unwrap_or(0.0);
                    let mut v = vv.get(m).copied().unwrap_or(0.0);
                    let len = hypot(u, v);
                    if len > nn_ {
                        u = round(u * nn_ / len);
                        v = round(v * nn_ / len);
                    }
                    if u == 0.0 && v == 0.0 {
                        let val = gv(&p, m);
                        sv(&mut t, m, val);
                        continue;
                    }
                    let qq = lc * (kmax - km).powi(2);
                    let (ii, jj) = (i as f64, j as f64);
                    let val = (qq * (g(&p, ii + u, jj + v) + g(&p, ii - u, jj - v)) + g(&p, ii - v, jj + u) + g(&p, ii + v, jj - u))
                        / (2.0 * qq + 2.0);
                    sv(&mut t, m, val);
                }
            }
            std::mem::swap(&mut p, &mut t);
            nn_ -= 1.0;
        }
        // 4.2.7 smoothing
        let mut first = true;
        let mut nn_ = n_sm;
        while nn_ >= 1.0 {
            if first {
                w.fill(0.0);
            } else {
                let mut wmax = 0.0f64;
                for j in 0..ny {
                    for i in 0..nx {
                        let m = j * nx + i;
                        let c0 = gv(&p, m);
                        let mut s = 0.0;
                        for b in -2..=2 {
                            for a in -2..=2 {
                                let dd = c0 - g(&p, i as f64 + a as f64, j as f64 + b as f64);
                                s += dd * dd;
                            }
                        }
                        sv(&mut w, m, s);
                        if s > wmax {
                            wmax = s;
                        }
                    }
                }
                if wmax > 0.0 {
                    for m in 0..nn {
                        let val = gv(&w, m) * 100.0 / wmax;
                        sv(&mut w, m, val);
                    }
                }
            }
            first = false;
            for j in 0..ny {
                for i in 0..nx {
                    let m = j * nx + i;
                    if les && nn_ > kk.get(m).copied().unwrap_or(0.0) + 1.0 {
                        let val = gv(&p, m);
                        sv(&mut t, m, val);
                        continue;
                    }
                    let mut s = 0.0;
                    for b in -1..=1 {
                        for a in -1..=1 {
                            if a != 0 || b != 0 {
                                s += g(&p, i as f64 + a as f64, j as f64 + b as f64);
                            }
                        }
                    }
                    let qt = q * gv(&w, m);
                    let val = (s + qt * gv(&p, m)) / (qt + 8.0);
                    sv(&mut t, m, val);
                }
            }
            std::mem::swap(&mut p, &mut t);
            nn_ -= 1.0;
        }
        // 4.2.8: a·P + b closest to what is left at the points
        {
            let (mut sf, mut sd, mut sff, mut sfd) = (0.0, 0.0, 0.0, 0.0);
            for k in 0..n {
                let qp = d.get(k).copied().unwrap_or_default();
                let ff = bil(&p, qp.x, qp.y);
                let dzv = gv(&dz, k);
                sf += ff;
                sd += dzv;
                sff += ff * ff;
                sfd += ff * dzv;
            }
            let den = n as f64 * sff - sf * sf;
            if den.abs() > 1e-12 * ((n as f64 * sff).abs() + 1e-300) {
                let aa = (n as f64 * sfd - sf * sd) / den;
                let bb = (sd - aa * sf) / n as f64;
                if aa.is_finite() && bb.is_finite() {
                    for m in 0..nn {
                        let val = aa * gv(&p, m) + bb;
                        sv(&mut p, m, val);
                    }
                }
            }
        }
        for m in 0..nn {
            let val = gv(&p, m) + gv(&dp, m);
            sv(&mut p, m, val);
        }
        max_diff = 0.0;
        for k in 0..n {
            let qp = d.get(k).copied().unwrap_or_default();
            let val = qp.z - bil(&p, qp.x, qp.y);
            sv(&mut dz, k, val);
            max_diff = max_diff.max(val.abs());
        }
        if max_diff <= tol && (acc > 0.0 || max_diff == 0.0) {
            converged = true;
            break;
        }
        if !(max_diff < prev_max) {
            stalled = true;
            if max_diff > prev_max {
                p = dp.clone();
                max_diff = prev_max;
            }
            break;
        }
        prev_max = max_diff;
        dp = p.clone();
    }
    notes.push(json!({
        "code": "abos.iter", "n": cycles, "converged": converged, "stalled": stalled, "max": jnum(max_diff), "tol": jnum(tol),
        "merged": merged, "kmax": jnum(kmax), "q": jnum(q), "accuracy": jnum(acc),
    }));
    for m in 0..nn {
        if inside.get(m).copied().unwrap_or(0) != 0 {
            sv(z, m, gv(&p, m));
        }
    }
}

// --------------------------------------------------------------------------------------------------------------- gridSurface

fn node_cap(method: &str) -> usize {
    match method {
        "mincurv" | "kriging" | "cokriging" => 40_000,
        "rbf" | "abos" => 90_000,
        _ => MAX_NODES,
    }
}

fn method_def(method: &str) -> Option<GridMethod> {
    METHODS.iter().copied().find(|m| m.key == method)
}

fn is_area_method(method: &str) -> bool {
    method_def(method).is_some_and(|m| m.metric.is_none() && m.key != "krigerr")
}

pub fn area_of(v: &Value) -> Option<GridArea> {
    if !v.is_object() {
        return None;
    }
    let method = v.get("method").and_then(Value::as_str).unwrap_or("").to_string();
    if !is_area_method(&method) {
        return None;
    }
    let poly: Vec<P2> = arr(v.get("poly"))
        .iter()
        .filter_map(|q| {
            let x = q.get("x").and_then(Value::as_f64)?;
            let y = q.get("y").and_then(Value::as_f64)?;
            (x.is_finite() && y.is_finite()).then_some(P2 { x, y })
        })
        .collect();
    if poly.len() < 3 {
        return None;
    }
    let opt = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(f64::NAN);
    Some(GridArea {
        name: v.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
        poly,
        method,
        power: opt("power"),
        q: opt("q"),
        acc: opt("acc"),
    })
}

fn err_result(error: &'static str, notes: Vec<Value>) -> Gridded {
    Gridded { error: Some(error), notes, ..Gridded::default() }
}

/// `gridSurface(points, opts)`.
pub fn grid_surface(points: &[GridPoint], opts: &GridOpts<'_>) -> Gridded {
    let mut notes: Vec<Value> = Vec::new();
    let areas: Vec<GridArea> = opts.areas.iter().filter(|a| a.poly.len() >= 3 && is_area_method(&a.method)).cloned().collect();
    let tin_base = opts.method == "tin" && !areas.is_empty() && opts.base_surface.is_some();
    let method = if tin_base { "nearest".to_string() } else { opts.method.clone() };
    let use_areas =
        !areas.is_empty() && (tin_base || (!opts.method.is_empty() && !opts.method.starts_with("metric-") && opts.method != "krigerr"));
    let Some(def) = method_def(&method) else {
        return err_result("method", notes);
    };
    let p: Vec<GridPoint> = points.iter().filter(|q| q.x.is_finite() && q.y.is_finite() && q.z.is_finite()).copied().collect();
    if p.len() < 3 {
        return err_result("few", notes);
    }
    // points at the same x, y are averaged
    let mut by_xy: Vec<(String, GridPoint, usize)> = Vec::new();
    let mut by_at: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for q in &p {
        let key = format!("{},{}", num_to_string(q.x), num_to_string(q.y));
        if let Some(&idx) = by_at.get(&key) {
            if let Some(e) = by_xy.get_mut(idx) {
                e.1.z += q.z;
                e.2 += 1;
            }
        } else {
            by_at.insert(key.clone(), by_xy.len());
            by_xy.push((key, *q, 1usize));
        }
    }
    let dupes = p.len().saturating_sub(by_xy.len());
    if dupes > 0 {
        notes.push(json!({ "code": "dupes", "n": dupes }));
    }
    let (mut cx, mut cy) = (0.0, 0.0);
    for e in &by_xy {
        cx += e.1.x;
        cy += e.1.y;
    }
    let cnt = by_xy.len().max(1) as f64;
    cx /= cnt;
    cy /= cnt;
    let mut c: Vec<GridPoint> = by_xy.iter().map(|(_, q, n)| GridPoint { x: q.x - cx, y: q.y - cy, z: q.z / *n as f64, v: None }).collect();
    let mut second: Vec<SecondPt> = Vec::new();
    let mut both: Vec<BothPt> = Vec::new();
    if method == "cokriging" {
        let mut sv_map: Vec<(String, GridPoint, usize)> = Vec::new();
        let mut sv_at: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for q in points {
            let Some(v) = q.v.filter(|v| v.is_finite()) else { continue };
            if !(q.x.is_finite() && q.y.is_finite()) {
                continue;
            }
            let key = format!("{},{}", num_to_string(q.x), num_to_string(q.y));
            if let Some(&idx) = sv_at.get(&key) {
                if let Some(e) = sv_map.get_mut(idx) {
                    e.1.v = Some(e.1.v.unwrap_or(0.0) + v);
                    e.2 += 1;
                }
            } else {
                sv_at.insert(key.clone(), sv_map.len());
                sv_map.push((key, GridPoint { x: q.x, y: q.y, z: 0.0, v: Some(v) }, 1usize));
            }
        }
        for (key, q, n) in &sv_map {
            let q = GridPoint { x: q.x - cx, y: q.y - cy, z: 0.0, v: q.v.map(|v| v / *n as f64) };
            if let Some(v) = q.v {
                second.push(SecondPt { x: q.x, y: q.y, v });
                if let Some(&idx) = by_at.get(key)
                    && let Some(e) = by_xy.get(idx)
                {
                    both.push(BothPt { x: q.x, y: q.y, v, z: e.1.z / e.2 as f64 });
                }
            }
        }
    }
    if c.len() < 3 {
        return err_result("few", notes);
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for q in &c {
        min_x = min_x.min(q.x);
        min_y = min_y.min(q.y);
        max_x = max_x.max(q.x);
        max_y = max_y.max(q.y);
    }
    let w = max_x - min_x;
    let h = max_y - min_y;
    if !(w > 0.0 && h > 0.0) {
        return err_result("flat", notes);
    }
    let hull_pts: Vec<P2> = c.iter().map(|q| P2 { x: q.x, y: q.y }).collect();
    let hull = tin::convex_hull(&hull_pts);
    let area2 = |hull: &[P2]| -> f64 { (tin::poly_area(hull)).abs() };
    if hull.len() < 3 || area2(&hull) < 1e-9 * w * h {
        return err_result("flat", notes);
    }
    let spacing = {
        let a = area2(&hull) / c.len() as f64;
        if a > 0.0 {
            a.sqrt()
        } else if w.max(h) / 10.0 > 0.0 {
            w.max(h) / 10.0
        } else {
            f64::NAN
        }
    };
    let mut line_added = 0usize;
    if !opts.lines.is_empty() && def.metric.is_none() && method != "krigerr" {
        let gap = (if opts.step > 0.0 { opts.step } else { spacing / 2.0 }).max(1e-9);
        let mut seen: std::collections::HashSet<String> =
            c.iter().map(|q| format!("{},{}", num_to_string(q.x), num_to_string(q.y))).collect();
        for ln in &opts.lines {
            let l: Vec<P3> = ln.iter().copied().filter(|q| q.x.is_finite() && q.y.is_finite() && q.z.is_finite()).collect();
            for i in 0..l.len() {
                let a = l.get(i).copied().unwrap_or_default();
                let b = l.get(i + 1).copied();
                let pieces = match b {
                    Some(b) => {
                        let n = (hypot(b.x - a.x, b.y - a.y) / gap).ceil();
                        if n.is_finite() { n.clamp(1.0, 2000.0) } else { 1.0 }
                    }
                    None => 1.0,
                };
                let count = if b.is_some() { usize_of(pieces).unwrap_or(1) } else { 1 };
                for k in 0..count {
                    let f = k as f64 / pieces;
                    let q = match b {
                        Some(b) => {
                            GridPoint { x: a.x + (b.x - a.x) * f - cx, y: a.y + (b.y - a.y) * f - cy, z: a.z + (b.z - a.z) * f, v: None }
                        }
                        None => GridPoint { x: a.x - cx, y: a.y - cy, z: a.z, v: None },
                    };
                    let key = format!("{},{}", num_to_string(q.x), num_to_string(q.y));
                    if seen.insert(key) {
                        c.push(q);
                        line_added += 1;
                    }
                }
            }
        }
        if line_added > 0 {
            notes.push(json!({ "code": "lines", "n": line_added }));
            for q in &c {
                min_x = min_x.min(q.x);
                min_y = min_y.min(q.y);
                max_x = max_x.max(q.x);
                max_y = max_y.max(q.y);
            }
        }
    }
    let w2 = max_x - min_x;
    let h2 = max_y - min_y;
    let hull2: Vec<P2> = if line_added > 0 {
        let pts: Vec<P2> = c.iter().map(|q| P2 { x: q.x, y: q.y }).collect();
        tin::convex_hull(&pts)
    } else {
        hull
    };
    let max_nodes = if opts.max_nodes.is_finite() && opts.max_nodes > 0.0 { opts.max_nodes } else { MAX_NODES as f64 };
    let mut cap = max_nodes.min(node_cap(&method) as f64);
    if use_areas {
        for a in &areas {
            cap = cap.min(node_cap(&a.method) as f64);
        }
    }
    let mut step = if opts.step > 0.0 { opts.step } else { spacing / if method == "abos" { 8.0 } else { 2.0 } };
    let nodes = |s: f64| -> f64 { ((w2 / s).floor() + 2.0) * ((h2 / s).floor() + 2.0) };
    if nodes(step) > cap {
        let was = step;
        while nodes(step) > cap {
            step *= 1.05;
        }
        notes.push(json!({ "code": "step.raised", "from": jnum(was), "to": jnum(step), "nodes": jnum(nodes(step)) }));
    }
    let nx = usize_of((w2 / step).floor() + 2.0).unwrap_or(2).max(2);
    let ny = usize_of((h2 / step).floor() + 2.0).unwrap_or(2).max(2);
    let mut x0 = min_x - (nx as f64 * step - w2) / 2.0;
    let mut y0 = min_y - (ny as f64 * step - h2) / 2.0;
    let (mut nx, mut ny) = (nx, ny);
    if let Some(fg) = opts.fixed_grid {
        nx = fg.nx.max(2);
        ny = fg.ny.max(2);
        step = fg.step;
        x0 = fg.x0 - cx;
        y0 = fg.y0 - cy;
    }
    let pxy: Vec<P2> = c.iter().map(|q| P2 { x: q.x, y: q.y }).collect();
    let ix = make_index(&pxy, Bounds { min_x, min_y, max_x, max_y });
    let n_nodes = nx.saturating_mul(ny);
    let mut z = vec![f64::NAN; n_nodes];
    let mut inside = vec![0u8; n_nodes];
    let bnd: Option<Vec<P2>> = opts
        .boundary
        .as_ref()
        .filter(|b| b.len() >= 3)
        .map(|b| b.iter().filter(|q| q.x.is_finite() && q.y.is_finite()).map(|q| P2 { x: q.x - cx, y: q.y - cy }).collect());
    let bnd = bnd.filter(|b: &Vec<P2>| b.len() >= 3);
    if let Some(b) = &bnd {
        notes.push(json!({ "code": "boundary", "n": b.len() }));
    }
    for j in 0..ny {
        for i in 0..nx {
            let x = x0 + i as f64 * step;
            let y = y0 + j as f64 * step;
            let ok = tin::point_in_poly(x, y, &hull2)
                && bnd.as_ref().is_none_or(|b| tin::point_in_poly(x, y, b))
                && opts.mask.is_none_or(|m| m(x + cx, y + cy));
            if let Some(s) = inside.get_mut(j * nx + i) {
                *s = u8::from(ok);
            }
        }
    }
    let mut sigma: Option<Vec<f64>> = if method == "kriging" || method == "cokriging" { Some(vec![f64::NAN; n_nodes]) } else { None };
    if method == "mincurv" {
        min_curv(&c, nx, ny, x0, y0, step, &inside, &mut z, &mut notes);
    } else if method == "abos" {
        abos(&c, nx, ny, x0, y0, step, &inside, &mut z, opts, &mut notes);
    } else {
        enum E {
            Z(F1),
            ZS(F2),
        }
        let est: Option<E> = if let Some(metric) = def.metric {
            Some(E::Z(est_metric(&c, &ix, opts, spacing, metric)))
        } else if method == "cokriging" {
            let co = CokOpts { second: second.clone(), both: both.clone(), model: None, neighbours: opts.neighbours };
            est_cokriging(&c, &ix, &co, spacing, &mut notes, Bounds { min_x, min_y, max_x, max_y }).map(E::ZS)
        } else {
            match method.as_str() {
                "idw" => Some(E::Z(est_idw(&c, &ix, opts))),
                "nearest" => Some(E::Z(est_nearest(&c, &ix))),
                "movavg" => Some(E::Z(est_movavg(&c, &ix, opts, spacing))),
                "shepard" => Some(E::Z(est_shepard(&c, &ix, opts))),
                "natural" => est_natural(&c, &ix).map(E::Z),
                "polyreg" => est_polyreg(&c, opts).map(E::Z),
                "localpoly" => Some(E::Z(est_localpoly(&c, &ix, opts))),
                "rbf" => est_rbf(&c, opts, spacing, &mut notes).map(E::Z),
                "kriging" | "krigerr" => Some(E::ZS(fit_kriging(&c, &ix, opts.neighbours, &mut notes))),
                _ => None,
            }
        };
        let Some(est) = est else {
            return err_result("fit", notes);
        };
        match est {
            E::Z(f) => {
                for j in 0..ny {
                    for i in 0..nx {
                        let k = j * nx + i;
                        if inside.get(k).copied().unwrap_or(0) != 0 {
                            let v = f(x0 + i as f64 * step, y0 + j as f64 * step);
                            sv(&mut z, k, v);
                        }
                    }
                }
            }
            E::ZS(f) => {
                for j in 0..ny {
                    for i in 0..nx {
                        let k = j * nx + i;
                        if inside.get(k).copied().unwrap_or(0) != 0 {
                            let (zz, sg) = f(x0 + i as f64 * step, y0 + j as f64 * step);
                            if method == "krigerr" {
                                sv(&mut z, k, sg);
                            } else {
                                sv(&mut z, k, zz);
                                if let Some(s) = sigma.as_mut() {
                                    sv(s, k, sg);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if opts.raw_only {
        return Gridded {
            error: None,
            notes,
            pts: Vec::new(),
            faces: Vec::new(),
            nx,
            ny,
            x0: x0 + cx,
            y0: y0 + cy,
            step,
            z,
            sigma,
            residuals: None,
            method,
            raw_only: true,
        };
    }
    if tin_base && let Some(base) = opts.base_surface {
        for j in 0..ny {
            for i in 0..nx {
                let k = j * nx + i;
                if inside.get(k).copied().unwrap_or(0) != 0 {
                    let v = base.elevation_at(x0 + i as f64 * step + cx, y0 + j as f64 * step + cy, 1e-6);
                    sv(&mut z, k, v.filter(|v| v.is_finite()).unwrap_or(f64::NAN));
                }
            }
        }
        notes.push(json!({ "code": "areas.tin" }));
        sigma = None;
    }
    if use_areas {
        let band = 2.0 * step;
        for a in &areas {
            let rel: Vec<P2> =
                a.poly.iter().filter(|q| q.x.is_finite() && q.y.is_finite()).map(|q| P2 { x: q.x - cx, y: q.y - cy }).collect();
            let (mut mnx, mut mny, mut mxx, mut mxy) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
            for q in &rel {
                mnx = mnx.min(q.x);
                mny = mny.min(q.y);
                mxx = mxx.max(q.x);
                mxy = mxy.max(q.y);
            }
            let mut mine = vec![0u8; n_nodes];
            let mut count = 0usize;
            for j in 0..ny {
                for i in 0..nx {
                    let k = j * nx + i;
                    let x = x0 + i as f64 * step;
                    let y = y0 + j as f64 * step;
                    if inside.get(k).copied().unwrap_or(0) != 0
                        && x >= mnx
                        && x <= mxx
                        && y >= mny
                        && y <= mxy
                        && tin::point_in_poly(x, y, &rel)
                    {
                        if let Some(slot) = mine.get_mut(k) {
                            *slot = 1;
                        }
                        count += 1;
                    }
                }
            }
            if count == 0 {
                notes.push(json!({ "code": "area.empty", "name": a.name, "method": a.method }));
                continue;
            }
            let adef = method_def(&a.method);
            let local = adef.is_some_and(|m| m.local);
            let sub_res: Gridded;
            {
                let mask_closure = |x: f64, y: f64| -> bool {
                    let kk = round((x - cx - x0) / step) + nx as f64 * round((y - cy - y0) / step);
                    if !(kk >= 0.0) {
                        return false;
                    }
                    match usize_of(kk) {
                        Some(idx) => mine.get(idx).copied().unwrap_or(0) != 0,
                        None => false,
                    }
                };
                let sub_opts = GridOpts {
                    method: a.method.clone(),
                    power: a.power,
                    order: a.power,
                    abos_q: a.q,
                    abos_accuracy: a.acc,
                    lines: opts.lines.clone(),
                    boundary: opts.boundary.clone(),
                    fixed_grid: Some(FixedGrid { nx, ny, x0: x0 + cx, y0: y0 + cy, step }),
                    raw_only: true,
                    mask: if local { Some(&mask_closure as &dyn Fn(f64, f64) -> bool) } else { None },
                    ..GridOpts::default()
                };
                sub_res = grid_surface(points, &sub_opts);
            }
            if let Some(e) = sub_res.error {
                notes.push(json!({ "code": "area.failed", "name": a.name, "method": a.method, "error": e }));
                continue;
            }
            let mut used = 0usize;
            let mut blended = 0usize;
            let n_e = rel.len();
            for j in 0..ny {
                for i in 0..nx {
                    let k = j * nx + i;
                    if mine.get(k).copied().unwrap_or(0) == 0 {
                        continue;
                    }
                    let za = gv(&sub_res.z, k);
                    if !za.is_finite() {
                        continue;
                    }
                    let x = x0 + i as f64 * step;
                    let y = y0 + j as f64 * step;
                    let mut d2 = f64::INFINITY;
                    for e in 0..n_e {
                        let p0 = rel.get(e).copied().unwrap_or_default();
                        let q0 = rel.get((e + 1) % n_e).copied().unwrap_or_default();
                        let dx = q0.x - p0.x;
                        let dy = q0.y - p0.y;
                        let l2 = dx * dx + dy * dy;
                        let u = if l2 > 0.0 { (((x - p0.x) * dx + (y - p0.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
                        let ex = x - (p0.x + u * dx);
                        let ey = y - (p0.y + u * dy);
                        let dd = ex * ex + ey * ey;
                        if dd < d2 {
                            d2 = dd;
                        }
                    }
                    let f = (d2.max(0.0).sqrt() / band).min(1.0);
                    let tt = f * f * (3.0 - 2.0 * f);
                    let zb = gv(&z, k);
                    let val = if zb.is_finite() { zb * (1.0 - tt) + za * tt } else { za };
                    sv(&mut z, k, val);
                    used += 1;
                    if tt < 1.0 {
                        blended += 1;
                    }
                }
            }
            notes.push(json!({
                "code": "area", "name": a.name, "method": a.method, "nodes": used, "blended": blended, "band": jnum(band),
                "sub": Value::Array(sub_res.notes.clone()),
            }));
        }
        sigma = None;
    }
    // points and triangles (two per cell, split along the diagonal that is flatter in z)
    let mut idx = vec![-1i64; n_nodes];
    let mut pts: Vec<P3> = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            let k = j * nx + i;
            if inside.get(k).copied().unwrap_or(0) != 0 && gv(&z, k).is_finite() {
                if let Some(s) = idx.get_mut(k) {
                    *s = i64::try_from(pts.len()).unwrap_or(i64::MAX);
                }
                pts.push(P3 { x: x0 + i as f64 * step + cx, y: y0 + j as f64 * step + cy, z: gv(&z, k) });
            }
        }
    }
    let mut faces: Vec<[u32; 3]> = Vec::new();
    for j in 0..ny.saturating_sub(1) {
        for i in 0..nx.saturating_sub(1) {
            let a = idx.get(j * nx + i).copied().unwrap_or(-1);
            let b = idx.get(j * nx + i + 1).copied().unwrap_or(-1);
            let c = idx.get((j + 1) * nx + i + 1).copied().unwrap_or(-1);
            let d = idx.get((j + 1) * nx + i).copied().unwrap_or(-1);
            if a < 0 || b < 0 || c < 0 || d < 0 {
                continue;
            }
            let (au, bu, cu, du) = (
                u32::try_from(a).unwrap_or(0),
                u32::try_from(b).unwrap_or(0),
                u32::try_from(c).unwrap_or(0),
                u32::try_from(d).unwrap_or(0),
            );
            let za = pts.get(usize::try_from(a).unwrap_or(0)).map(|p| p.z).unwrap_or(f64::NAN);
            let zb = pts.get(usize::try_from(b).unwrap_or(0)).map(|p| p.z).unwrap_or(f64::NAN);
            let zc = pts.get(usize::try_from(c).unwrap_or(0)).map(|p| p.z).unwrap_or(f64::NAN);
            let zd = pts.get(usize::try_from(d).unwrap_or(0)).map(|p| p.z).unwrap_or(f64::NAN);
            if (za - zc).abs() <= (zb - zd).abs() {
                faces.push([au, bu, cu]);
                faces.push([au, cu, du]);
            } else {
                faces.push([au, bu, du]);
                faces.push([bu, cu, du]);
            }
        }
    }
    if faces.is_empty() {
        return err_result("nofaces", notes);
    }
    let at = |x: f64, y: f64| -> f64 {
        let fx = (x - x0) / step;
        let fy = (y - y0) / step;
        let i = usize_of(fx.floor().clamp(0.0, (nx.saturating_sub(2)) as f64)).unwrap_or(0);
        let j = usize_of(fy.floor().clamp(0.0, (ny.saturating_sub(2)) as f64)).unwrap_or(0);
        let tx = fx - i as f64;
        let ty = fy - j as f64;
        let v = [gv(&z, j * nx + i), gv(&z, j * nx + i + 1), gv(&z, (j + 1) * nx + i), gv(&z, (j + 1) * nx + i + 1)];
        if v.iter().any(|q| !q.is_finite()) {
            return f64::NAN;
        }
        gv(&v, 0) * (1.0 - tx) * (1.0 - ty) + gv(&v, 1) * tx * (1.0 - ty) + gv(&v, 2) * (1.0 - tx) * ty + gv(&v, 3) * tx * ty
    };
    let (mut ss, mut mx, mut n): (f64, f64, usize) = (0.0, 0.0, 0);
    for q in &c {
        let g = at(q.x, q.y);
        if !g.is_finite() {
            continue;
        }
        let r = g - q.z;
        ss += r * r;
        mx = mx.max(r.abs());
        n += 1;
    }
    Gridded {
        error: None,
        notes,
        pts,
        faces,
        nx,
        ny,
        x0: x0 + cx,
        y0: y0 + cy,
        step,
        z,
        sigma,
        residuals: Some(Residuals { rms: if n > 0 { (ss / n as f64).sqrt() } else { f64::NAN }, max: mx, n: n as f64 }),
        method: opts.method.clone(),
        raw_only: false,
    }
}

// ------------------------------------------------------------------------------------------------- the project's gridEg

fn fmt_num(v: f64, d: usize) -> String {
    if v.is_finite() { num_to_string(str_to_number(&to_fixed(v, d))) } else { "–".into() }
}

fn note_n(n: &Value, k: &str) -> f64 {
    n.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn line_base(n: &Value, notes: &mut Vec<String>) {
    let code = n.get("code").and_then(Value::as_str).unwrap_or("");
    match code {
        "mincurv.iter" => {
            let conv = truthy(n.get("converged"));
            notes.push(t(if conv { "cv.grid.n.mincurv" } else { "cv.grid.n.mincurv.no" }, &[("n", note_n(n, "n").into())]));
        }
        "kriging.variogram" => notes.push(t(
            "cv.grid.n.kriging",
            &[("range", fmt_num(note_n(n, "range"), 1).into()), ("sill", fmt_num(note_n(n, "sill"), 3).into())],
        )),
        "cokriging.model" => notes.push(t(
            "cv.grid.n.cokriging.model",
            &[
                ("range", fmt_num(note_n(n, "range"), 1).into()),
                ("rho", fmt_num(note_n(n, "rho"), 2).into()),
                ("n2", note_n(n, "n2").into()),
                ("both", note_n(n, "both").into()),
            ],
        )),
        "cokriging.none" => notes.push(t("cv.grid.n.cokriging.none", &[("n", note_n(n, "n").into()), ("both", note_n(n, "both").into())])),
        "abos.iter" => {
            let conv = truthy(n.get("converged"));
            notes.push(t(
                if conv { "cv.grid.n.abos" } else { "cv.grid.n.abos.no" },
                &[
                    ("n", note_n(n, "n").into()),
                    ("max", fmt_num(note_n(n, "max"), 3).into()),
                    ("tol", fmt_num(note_n(n, "tol"), 3).into()),
                    ("q", fmt_num(note_n(n, "q"), 2).into()),
                    ("acc", fmt_num(note_n(n, "accuracy"), 2).into()),
                    ("merged", note_n(n, "merged").into()),
                ],
            ));
        }
        "dupes" => notes.push(t("cv.grid.n.dupes", &[("n", note_n(n, "n").into())])),
        "step.raised" => notes.push(t(
            "cv.grid.n.step.raised",
            &[
                ("from", fmt_num(note_n(n, "from"), 2).into()),
                ("to", fmt_num(note_n(n, "to"), 2).into()),
                ("nodes", note_n(n, "nodes").into()),
            ],
        )),
        "rbf.thinned" => notes.push(t("cv.grid.n.rbf.thinned", &[("used", note_n(n, "used").into()), ("of", note_n(n, "of").into())])),
        "lines" => notes.push(t("cv.grid.n.lines", &[("n", note_n(n, "n").into())])),
        "boundary" => notes.push(t("cv.grid.n.boundary", &[("n", note_n(n, "n").into())])),
        _ => notes.push(t(&format!("cv.grid.n.{code}"), &[])),
    }
}

fn line_note(n: &Value, pre: &str, notes: &mut Vec<String>) {
    let code = n.get("code").and_then(Value::as_str).unwrap_or("");
    if code == "area" {
        notes.push(t(
            "cv.grid.n.area",
            &[
                ("name", n.get("name").and_then(Value::as_str).unwrap_or("").into()),
                ("method", t(&format!("cv.grid.m.{}", n.get("method").and_then(Value::as_str).unwrap_or("")), &[]).into()),
                ("nodes", note_n(n, "nodes").into()),
                ("band", fmt_num(note_n(n, "band"), 2).into()),
            ],
        ));
        let name = n.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        for x in arr(n.get("sub")) {
            line_note(x, &name, notes);
        }
        return;
    }
    if code == "area.empty" {
        notes.push(t("cv.grid.n.area.empty", &[("name", n.get("name").and_then(Value::as_str).unwrap_or("").into())]));
        return;
    }
    if code == "area.failed" {
        notes.push(t(
            "cv.grid.n.area.failed",
            &[
                ("name", n.get("name").and_then(Value::as_str).unwrap_or("").into()),
                ("method", t(&format!("cv.grid.m.{}", n.get("method").and_then(Value::as_str).unwrap_or("")), &[]).into()),
            ],
        ));
        return;
    }
    if code == "areas.tin" {
        notes.push(t("cv.grid.n.areas.tin", &[]));
        return;
    }
    if !pre.is_empty() && !["mincurv.iter", "kriging.variogram", "cokriging.model", "cokriging.none", "abos.iter"].contains(&code) {
        return;
    }
    let before = notes.len();
    line_base(n, notes);
    if !pre.is_empty()
        && notes.len() > before
        && let Some(last) = notes.last_mut()
    {
        *last = format!("{pre}: {last}");
    }
}

/// `gridEg(s, points, lines, boundary, areas, baseSurface)` → `{ surface, report }` with the catalog's report words.
pub fn grid_eg(
    s: &Value,
    points: &[GridPoint],
    lines: &[Vec<P3>],
    boundary: Option<&[P2]>,
    areas: &[GridArea],
    base_surface: Option<&Surface>,
) -> tin::Built {
    let mut report = tin::Report::default();
    let method = s.get("method").and_then(Value::as_str).unwrap_or("tin").to_string();
    let step = s.get("gridStep").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let power = s.get("gridPower").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let opts = GridOpts {
        method: method.clone(),
        step,
        power,
        order: power,
        abos_q: s.get("gridQ").and_then(Value::as_f64).unwrap_or(f64::NAN),
        abos_accuracy: s.get("gridAcc").and_then(Value::as_f64).unwrap_or(f64::NAN),
        lines: lines.to_vec(),
        boundary: boundary.map(|b| b.to_vec()),
        areas: areas.to_vec(),
        base_surface,
        ..GridOpts::default()
    };
    let r = grid_surface(points, &opts);
    if let Some(e) = r.error {
        report.errors.push(t(&format!("cv.grid.err.{e}"), &[]));
        return tin::Built { surface: None, report };
    }
    let f = fmt_num;
    let measure = method.starts_with("metric-") || method == "krigerr";
    let step_s = f(r.step, 2);
    let mw = t(&format!("cv.grid.m.{method}"), &[]);
    if measure {
        report.notes.push(t("cv.grid.n.measure", &[("method", mw.into()), ("step", step_s.into())]));
    } else {
        let res = r.residuals.unwrap_or_default();
        report.notes.push(t(
            "cv.grid.n.used",
            &[
                ("method", mw.into()),
                ("step", step_s.into()),
                ("n", res.n.into()),
                ("rms", f(res.rms, 3).into()),
                ("max", f(res.max, 3).into()),
            ],
        ));
    }
    for n in &r.notes {
        line_note(n, "", &mut report.notes);
    }
    let pts: Vec<Option<P3>> = r.pts.iter().map(|p| Some(*p)).collect();
    let faces: Vec<Vec<f64>> = r.faces.iter().map(|fa| vec![f64::from(fa[0]), f64::from(fa[1]), f64::from(fa[2])]).collect();
    let built = tin::surface_from_faces(&pts, &faces);
    report.notes.extend(built.report.notes.clone());
    report.errors.extend(built.report.errors.clone());
    tin::Built { surface: built.surface, report }
}
