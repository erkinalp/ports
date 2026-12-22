//! app/fem/dyn-core.js (0.9 SU.1056): the numerical core of response-spectrum and time-history analysis — spectrum
//! tables, CQC/SRSS/ABS/ten-percent modal combinations, directional rules, influence vectors, CSR combination,
//! ground-motion text parsing, resampling, synthetic motions, exact piecewise-linear SDOF step, Rayleigh damping,
//! modal history and Newmark average-acceleration direct integration.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]

use crate::fem_linalg::{Coo, Csr, PcgOpts, Prec, csr_mul, pcg};
use crate::fem_model::Sys;
use serde_json::{Value, json};

pub const NOTE: &str = "Not a code check; your engineer reviews the results.";
pub const G_MM: f64 = 9806.65;

fn fv(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => s.parse::<f64>().unwrap_or(f64::NAN),
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Null) | None => 0.0,
        _ => f64::NAN,
    }
}
fn nv(v: Option<&Value>, d: f64) -> f64 {
    match v {
        None | Some(Value::Null) => d,
        Some(x) => x.as_f64().unwrap_or(d),
    }
}

/// A spectrum table `T (s) → Sa (mm/s²)`: linear between rows, constant outside.
#[derive(Clone, Debug)]
pub struct Spectrum {
    pub rows: Vec<(f64, f64)>,
    pub k: f64,
}
impl Spectrum {
    pub fn at(&self, t: f64) -> f64 {
        let r = &self.rows;
        if !(t > r[0].0) {
            return r[0].1 * self.k;
        }
        for i in 1..r.len() {
            if t <= r[i].0 {
                let a = r[i - 1];
                let b = r[i];
                let w = if b.0 > a.0 { (t - a.0) / (b.0 - a.0) } else { 1.0 };
                return (a.1 + w * (b.1 - a.1)) * self.k;
            }
        }
        r[r.len() - 1].1 * self.k
    }
}
/// `spectrumFn({ rows, unit = 'g' })`.
pub fn spectrum_fn(rows: &Value, unit: &str) -> Option<Spectrum> {
    let mut r: Vec<(f64, f64)> = rows
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|q| {
            let a = fv(q.get(0));
            let b = fv(q.get(1));
            if a.is_finite() && b.is_finite() && a >= 0.0 && b >= 0.0 { Some((a, b)) } else { None }
        })
        .collect();
    if r.is_empty() {
        return None;
    }
    r.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let k = if unit == "g" {
        G_MM
    } else if unit == "mms2" {
        1.0
    } else {
        1000.0
    };
    Some(Spectrum { rows: r, k })
}

/// Correlation of two modes of equal damping (Der Kiureghian 1981).
pub fn ccqc(r: f64, xi: f64) -> f64 {
    if !(r > 0.0) {
        return 0.0;
    }
    let num = 8.0 * xi * xi * (1.0 + r) * r.powf(1.5);
    let den = (1.0 - r * r).powi(2) + 4.0 * xi * xi * r * (1.0 + r).powi(2);
    if den > 0.0 { num / den } else { 1.0 }
}
/// One response from signed modal peaks `v` at frequencies `w` (rad/s).
pub fn combine(v: &[f64], w: &[f64], method: &str, xi: f64) -> f64 {
    let n = v.len();
    if method == "abs" {
        return v.iter().map(|x| x.abs()).sum();
    }
    let mut s = 0.0;
    for i in 0..n {
        s += v[i] * v[i];
        for j in i + 1..n {
            if v[i] == 0.0 || v[j] == 0.0 {
                continue;
            }
            if method == "cqc" {
                let wi = w.get(i).copied().unwrap_or(0.0);
                let wj = w.get(j).copied().unwrap_or(0.0);
                s += 2.0 * ccqc(wj / wi, xi) * v[i] * v[j];
            } else if method == "tenpct" {
                let wi = w.get(i).copied().unwrap_or(0.0);
                let wj = w.get(j).copied().unwrap_or(0.0);
                if (wj - wi).abs() <= 0.1 * wi.min(wj) {
                    s += 2.0 * (v[i] * v[j]).abs();
                }
            }
        }
    }
    s.max(0.0).sqrt()
}
/// `directional({X, Y, Z}, rule, factor)`: '100-30' or 'srss'.
pub fn directional(r: &Value, rule: &str, factor: f64) -> Option<Vec<f64>> {
    let mut list: Vec<Vec<f64>> = Vec::new();
    for d in ["X", "Y", "Z"] {
        if let Some(a) = r.get(d).and_then(Value::as_array) {
            list.push(a.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect());
        }
    }
    if list.is_empty() {
        return None;
    }
    let n = list[0].len();
    let mut out = vec![0.0f64; n];
    if rule == "srss" {
        for a in &list {
            for i in 0..n {
                let v = a.get(i).copied().unwrap_or(0.0);
                out[i] += v * v;
            }
        }
        for x in &mut out {
            *x = x.sqrt();
        }
        return Some(out);
    }
    for i in 0..n {
        let mut sum = 0.0;
        for a in &list {
            sum += a.get(i).copied().unwrap_or(0.0);
        }
        let mut best = 0.0f64;
        for a in &list {
            let v = a.get(i).copied().unwrap_or(0.0);
            best = best.max(v + factor * (sum - v));
        }
        out[i] = best;
    }
    Some(out)
}

/// Rigid-body translation along global axis (0,1,2) in the reduced numbering.
pub fn influence(sys: &Sys, axis: usize) -> Vec<f64> {
    let mut r = vec![0.0f64; sys.ndof];
    for d in 0..sys.red.len() {
        if sys.red[d] >= 0 && d % 6 == axis {
            r[sys.red[d] as usize] = 1.0;
        }
    }
    r
}
/// Full-dof vector restricted to the reduced numbering.
pub fn reduce_vec(sys: &Sys, full: &[f64]) -> Vec<f64> {
    let mut x = vec![0.0f64; sys.ndof];
    for d in 0..sys.red.len() {
        if sys.red[d] >= 0 && d < full.len() {
            x[sys.red[d] as usize] = full[d];
        }
    }
    x
}
/// `A x` as a new vector.
pub fn mul_csr(a: &Csr, x: &[f64]) -> Vec<f64> {
    let mut y = vec![0.0f64; a.n];
    csr_mul(a, x, &mut y);
    y
}
/// Dot product over the common length.
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut s = 0.0;
    for i in 0..a.len() {
        s += a[i] * b.get(i).copied().unwrap_or(0.0);
    }
    s
}
/// `alpha·A + beta·B` as a new Csr (patterns united).
pub fn csr_comb(alpha: f64, a: &Csr, beta: f64, b: Option<&Csr>) -> Csr {
    let mut c = Coo::new(a.n);
    for i in 0..a.n {
        for p in a.ptr[i] as usize..a.ptr[i + 1] as usize {
            c.add(i, a.col[p] as usize, alpha * a.val[p]);
        }
        if let Some(bb) = b {
            if i < bb.n {
                for p in bb.ptr[i] as usize..bb.ptr[i + 1] as usize {
                    c.add(i, bb.col[p] as usize, beta * bb.val[p]);
                }
            }
        }
    }
    c.to_csr()
}

fn is_num_token(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let mut digits = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        digits += 1;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E' || b[i] == b'd' || b[i] == b'D') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let mut ed = 0;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            ed += 1;
        }
        if ed == 0 {
            return false;
        }
    }
    i == b.len()
}
fn to_num(s: &str) -> f64 {
    let t = s.replace(['d', 'D'], "e");
    t.parse::<f64>().unwrap_or(f64::NAN)
}
/// Find a case-insensitive `DT = <number>` and whether `NPTS` appears on the line.
fn peer_dt(line: &str) -> Option<f64> {
    let low = line.to_ascii_lowercase();
    if !low.contains("npts") {
        return None;
    }
    let idx = low.find("dt")?;
    let mut i = idx + 2;
    let b = line.as_bytes();
    while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
        i += 1;
    }
    if i < b.len() && b[i] == b'=' {
        i += 1;
    }
    while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
        i += 1;
    }
    let start = i;
    while i < b.len() && (b[i].is_ascii_digit() || matches!(b[i], b'.' | b'e' | b'E' | b'+' | b'-')) {
        i += 1;
    }
    if i == start {
        return None;
    }
    line[start..i].parse::<f64>().ok()
}

/// `parseGroundMotion(text, { dt, maxPoints })`.
pub fn parse_ground_motion(text: &str, dt: f64, max_points: usize) -> Value {
    let clean = text.replace('\r', "");
    let mut header: Vec<Value> = Vec::new();
    let mut rows: Vec<Vec<f64>> = Vec::new();
    let mut peer = 0.0f64;
    for raw in clean.split('\n') {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(d) = peer_dt(line) {
            peer = d;
        }
        let parts: Vec<&str> = line.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|p| !p.is_empty()).collect();
        let starts_hash = line.starts_with('#');
        if starts_hash || !parts.iter().all(|p| is_num_token(p)) {
            if rows.is_empty() {
                header.push(json!(line.chars().take(120).collect::<String>()));
            }
            continue;
        }
        rows.push(parts.iter().map(|p| to_num(p)).collect());
        if rows.len() > max_points * 5 {
            break;
        }
    }
    let err = |code: &str, h: &Vec<Value>| json!({ "ok": false, "error": code, "header": h });
    if rows.is_empty() {
        return err("no-numbers", &header);
    }
    let cols = rows[0].len();
    let mut t: Option<Vec<f64>> = None;
    let a: Vec<f64>;
    if peer > 0.0 {
        a = rows.iter().flatten().copied().collect();
    } else if cols == 2 && rows.iter().all(|r| r.len() == 2) {
        t = Some(rows.iter().map(|r| r[0]).collect());
        a = rows.iter().map(|r| r[1]).collect();
    } else if cols == 1 || rows.iter().all(|r| r.len() == 1) {
        a = rows.iter().map(|r| r[0]).collect();
    } else {
        return err("columns", &header);
    }
    if a.len() < 2 {
        return err("too-short", &header);
    }
    if a.len() > max_points {
        return json!({ "ok": false, "error": "too-long", "header": header, "n": a.len() });
    }
    if !a.iter().all(|v| v.is_finite()) {
        return err("not-finite", &header);
    }
    if let Some(tv) = t {
        for i in 1..tv.len() {
            if !(tv[i] > tv[i - 1]) {
                return err("time-order", &header);
            }
        }
        let step = (tv[tv.len() - 1] - tv[0]) / (tv.len() as f64 - 1.0);
        let uniform =
            tv.iter().enumerate().all(|(i, v)| (v - tv[0] - i as f64 * step).abs() <= 1e-6 * step.max(1e-12) * (i as f64).max(1.0));
        let t0: Vec<f64> = tv.iter().map(|v| v - tv[0]).collect();
        return json!({ "ok": true, "t": t0, "dt": step, "a": a, "n": a.len(), "header": header, "uniform": uniform });
    }
    let step = if peer > 0.0 { peer } else { dt };
    if !(step > 0.0) {
        return err("need-dt", &header);
    }
    json!({ "ok": true, "t": Value::Null, "dt": step, "a": a, "n": a.len(), "header": header, "uniform": true })
}

/// `resample(rec, h, { tail })`: uniform record by linear interpolation.
pub fn resample(rec: &Value, h: f64, tail: f64) -> Value {
    let a: Vec<f64> = rec.get("a").and_then(Value::as_array).into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0)).collect();
    let tv: Option<Vec<f64>> = rec.get("t").and_then(Value::as_array).map(|arr| arr.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect());
    let rd = rec.get("dt").and_then(Value::as_f64).unwrap_or(0.0);
    let end_t = match &tv {
        Some(t) if !t.is_empty() => t[t.len() - 1],
        _ => (a.len() as f64 - 1.0) * rd,
    };
    let total = end_t + tail;
    let n = ((total / h + 1e-9).floor() + 1.0).max(0.0) as usize;
    let mut out = vec![0.0f64; n];
    for i in 0..n {
        let x = i as f64 * h;
        if x >= end_t {
            out[i] = if x - end_t < 1e-9 * end_t.max(1.0) { a.last().copied().unwrap_or(0.0) } else { 0.0 };
            continue;
        }
        match &tv {
            None => {
                let f = x / rd;
                let k = a.len().saturating_sub(2).min(f.floor().max(0.0) as usize);
                if a.len() >= 2 {
                    out[i] = a[k] + (f - k as f64) * (a[k + 1] - a[k]);
                }
            }
            Some(t) => {
                let mut lo = 0usize;
                let mut hi = t.len().saturating_sub(1);
                while hi > lo + 1 {
                    let mid = (lo + hi) / 2;
                    if t[mid] <= x {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                if hi < a.len() && lo < a.len() && t[hi] != t[lo] {
                    out[i] = a[lo] + (x - t[lo]) / (t[hi] - t[lo]) * (a[hi] - a[lo]);
                } else if lo < a.len() {
                    out[i] = a[lo];
                }
            }
        }
    }
    json!({ "dt": h, "a": out, "n": n })
}

/// `syntheticMotion(kind, p)`: 'sine', 'pulse-half-sine', 'pulse-rect' (labelled synthetic).
pub fn synthetic_motion(kind: &str, p: &Value) -> Option<Value> {
    let amp = nv(p.get("amp"), 1.0);
    let dt = nv(p.get("dt"), 0.005);
    if kind == "sine" {
        let f = nv(p.get("f"), 1.0);
        let cycles = nv(p.get("cycles"), 10.0).max(1.0);
        let t = cycles / f;
        let n = ((t / dt).round() + 1.0).max(0.0) as usize;
        let a: Vec<f64> = (0..n).map(|i| amp * (2.0 * std::f64::consts::PI * f * i as f64 * dt).sin()).collect();
        return Some(json!({ "kind": kind, "dt": dt, "a": a, "label": "synthetic", "text": "sine" }));
    }
    if kind == "pulse-half-sine" {
        let d = nv(p.get("dur"), 0.5);
        let n = ((d / dt).round() + 1.0).max(0.0) as usize;
        let a: Vec<f64> = (0..n).map(|i| amp * (std::f64::consts::PI * i as f64 * dt / d).sin()).collect();
        return Some(json!({ "kind": kind, "dt": dt, "a": a, "label": "synthetic", "text": "half-sine pulse" }));
    }
    if kind == "pulse-rect" {
        let d = nv(p.get("dur"), 0.5);
        let n = ((d / dt).round() + 1.0).max(0.0) as usize;
        let a: Vec<f64> = (0..n).map(|i| if n > 0 && i == n - 1 { 0.0 } else { amp }).collect();
        return Some(json!({ "kind": kind, "dt": dt, "a": a, "label": "synthetic", "text": "rectangular pulse" }));
    }
    None
}

/// One exact step of x'' + 2ξω x' + ω² x = p(t) with p linear from p0 to p1 over h.
pub fn sdof_step(w: f64, xi: f64, h: f64, x0: f64, v0: f64, p0: f64, p1: f64) -> [f64; 2] {
    let wd = w * (1.0 - xi * xi).sqrt();
    let dp = (p1 - p0) / h;
    let e = (-xi * w * h).exp();
    let c = (wd * h).cos();
    let s = (wd * h).sin();
    let xp0 = p0 / (w * w) - 2.0 * xi * dp / w.powi(3);
    let vp = dp / (w * w);
    let a = x0 - xp0;
    let b = (v0 - vp + xi * w * a) / wd;
    let xh = e * (a * c + b * s);
    let vh = e * ((-xi * w * a + wd * b) * c + (-xi * w * b - wd * a) * s);
    [xh + p1 / (w * w) - 2.0 * xi * dp / w.powi(3), vh + vp]
}

/// Rayleigh coefficients giving ξ at two circular frequencies.
pub fn rayleigh_coeffs(w1: f64, w2: f64, xi: f64) -> (f64, f64) {
    (2.0 * xi * w1 * w2 / (w1 + w2), 2.0 * xi / (w1 + w2))
}
/// Damping ratios for a spec `{ kind: 'modal', xi }` or `{ kind: 'rayleigh', a0, a1 }`.
pub fn modal_damping(spec: &Value, w: &[f64]) -> Vec<f64> {
    if spec.get("kind").and_then(Value::as_str) == Some("rayleigh") {
        let a0 = nv(spec.get("a0"), 0.0);
        let a1 = nv(spec.get("a1"), 0.0);
        w.iter().map(|x| 0.5 * (a0 / x + a1 * x)).collect()
    } else {
        let xi = nv(spec.get("xi"), 0.0);
        w.iter().map(|_| xi).collect()
    }
}

/// One modal coordinate definition for `modal_history`.
pub struct HistMode {
    pub w: f64,
    pub gamma: f64,
    pub xi: f64,
}
/// Modal coordinate history (displacement and velocity arrays per mode).
#[derive(Clone, Debug)]
pub struct ModalHist {
    pub q: Vec<f64>,
    pub qd: Vec<f64>,
}
/// Exact modal superposition for a piecewise-linear ground acceleration record.
pub fn modal_history(modes: &[HistMode], a: &[f64], h: f64) -> Vec<ModalHist> {
    let n = a.len();
    modes
        .iter()
        .map(|m| {
            let mut q = vec![0.0f64; n];
            let mut qd = vec![0.0f64; n];
            let (mut x, mut v) = (0.0f64, 0.0f64);
            for i in 0..n.saturating_sub(1) {
                let st = sdof_step(m.w, m.xi, h, x, v, -m.gamma * a[i], -m.gamma * a[i + 1]);
                x = st[0];
                v = st[1];
                q[i + 1] = x;
                qd[i + 1] = v;
            }
            ModalHist { q, qd }
        })
        .collect()
}

/// Newmark direct integration options (defaults β 0.25, γ 0.5, tol 1e-12).
#[derive(Clone, Debug)]
pub struct NewmarkOpts {
    pub a0: f64,
    pub a1: f64,
    pub beta: f64,
    pub gamma: f64,
    pub tol: f64,
}
impl Default for NewmarkOpts {
    fn default() -> Self {
        NewmarkOpts { a0: 0.0, a1: 0.0, beta: 0.25, gamma: 0.5, tol: 1e-12 }
    }
}
/// Newmark run result.
#[derive(Clone, Debug)]
pub struct NewmarkRun {
    pub ok: bool,
    pub step: Option<usize>,
    pub iter: usize,
    pub steps: usize,
    pub u: Vec<f64>,
}
/// Direct integration of `M u'' + C u' + K u = −M r a_g` with `C = a0 M + a1 K`, calling `each(i, u, v, a)`
/// after every step (including step 0). Stops on a non-converging PCG solve.
pub fn newmark_with<F: FnMut(usize, &[f64], &[f64], &[f64])>(
    sys: &Sys,
    r: &[f64],
    a: &[f64],
    h: f64,
    o: &NewmarkOpts,
    mut each: F,
) -> NewmarkRun {
    let n = sys.ndof;
    let k = &sys.k;
    let Some(m) = sys.m.as_ref() else {
        return NewmarkRun { ok: false, step: Some(0), iter: 0, steps: a.len(), u: vec![0.0; n] };
    };
    let mr = mul_csr(m, r);
    let k_m = 1.0 / (o.beta * h * h) + o.gamma * o.a0 / (o.beta * h);
    let k_k = 1.0 + o.gamma * o.a1 / (o.beta * h);
    let keff = csr_comb(k_m, m, k_k, Some(k));
    let mut u = vec![0.0f64; n];
    let mut v = vec![0.0f64; n];
    let a0v = a.first().copied().unwrap_or(0.0);
    let mut ac: Vec<f64> = r.iter().map(|x| -x * a0v).collect();
    let mut factor = None;
    let mut iters = 0usize;
    each(0, &u, &v, &ac);
    let mut tmp = vec![0.0f64; n];
    let mut rhs = vec![0.0f64; n];
    let c1 = 1.0 / (o.beta * h * h);
    let c2 = 1.0 / (o.beta * h);
    let c3 = 1.0 / (2.0 * o.beta) - 1.0;
    for i in 0..a.len().saturating_sub(1) {
        let mut x1 = vec![0.0f64; n];
        let mut x2 = vec![0.0f64; n];
        for kk in 0..n {
            x1[kk] = c1 * u[kk] + c2 * v[kk] + c3 * ac[kk];
            x2[kk] = o.gamma / (o.beta * h) * u[kk] + (o.gamma / o.beta - 1.0) * v[kk] + h * (o.gamma / (2.0 * o.beta) - 1.0) * ac[kk];
        }
        csr_mul(m, &x1, &mut tmp);
        for kk in 0..n {
            rhs[kk] = -mr[kk] * a[i + 1] + tmp[kk];
        }
        if o.a0 != 0.0 || o.a1 != 0.0 {
            csr_mul(m, &x2, &mut tmp);
            for kk in 0..n {
                rhs[kk] += o.a0 * tmp[kk];
            }
            csr_mul(k, &x2, &mut tmp);
            for kk in 0..n {
                rhs[kk] += o.a1 * tmp[kk];
            }
        }
        let sol = pcg(
            &keff,
            &rhs,
            &PcgOpts { tol: o.tol, max_iter: 200.max(4 * n), prec: Prec::Ic0, x0: Some(u.clone()), factor: factor.clone() },
        );
        let sol = match sol {
            Ok(s) => s,
            Err(_) => return NewmarkRun { ok: false, step: Some(i + 1), iter: iters, steps: a.len(), u },
        };
        if sol.factor.is_some() {
            factor = sol.factor.clone();
        }
        iters += sol.iter;
        if !sol.ok {
            return NewmarkRun { ok: false, step: Some(i + 1), iter: iters, steps: a.len(), u };
        }
        let un = sol.x;
        let mut vn = vec![0.0f64; n];
        let mut an = vec![0.0f64; n];
        for kk in 0..n {
            let du = un[kk] - u[kk];
            vn[kk] = o.gamma / (o.beta * h) * du + (1.0 - o.gamma / o.beta) * v[kk] + h * (1.0 - o.gamma / (2.0 * o.beta)) * ac[kk];
            an[kk] = c1 * du - c2 * v[kk] - c3 * ac[kk];
        }
        u = un;
        v = vn;
        ac = an;
        each(i + 1, &u, &v, &ac);
    }
    NewmarkRun { ok: true, step: None, iter: iters, steps: a.len(), u }
}
/// `newmark(sys, r, a, h, opts)` without a step callback.
pub fn newmark(sys: &Sys, r: &[f64], a: &[f64], h: f64, o: &NewmarkOpts) -> NewmarkRun {
    newmark_with(sys, r, a, h, o, |_, _, _, _| {})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fem_model::build;
    use serde_json::json;

    fn near(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }

    #[test]
    fn dyn_core_oracle() {
        // oracle: node on app/fem/dyn-core.js
        let rows = json!([[0, 0.5], [0.5, 1], [1, 0.4]]);
        let sp = spectrum_fn(&rows, "g").expect("spectrum");
        for (t, want) in [(0.0, 4903.325), (0.25, 7354.987499999999), (0.5, 9806.65), (0.75, 6864.655), (1.0, 3922.66), (2.0, 3922.66)] {
            near(sp.at(t), want, 1e-6);
        }
        let sp2 = spectrum_fn(&rows, "mms2").expect("spectrum mm");
        near(sp2.at(0.25), 0.75, 1e-12);
        near(sp2.at(2.0), 0.4, 1e-12);
        near(spectrum_fn(&json!([[0, 0.5], [0.5, 1]]), "ms2").expect("ms2").at(0.25), 750.0, 1e-9);
        assert!(spectrum_fn(&json!([]), "g").is_none());
        near(ccqc(1.0, 0.05), 1.0, 1e-15);
        near(ccqc(2.0, 0.05), 0.01848645179572674, 1e-15);
        near(ccqc(0.5, 0.05), 0.01848645179572674, 1e-15);
        assert_eq!(ccqc(0.0, 0.05), 0.0);
        let v = [3.0, -2.0, 1.0];
        let w = [10.0, 20.0, 35.0];
        near(combine(&v, &w, "cqc", 0.05), 3.6999770579582827, 1e-12);
        near(combine(&v, &w, "srss", 0.05), 3.7416573867739413, 1e-12);
        near(combine(&v, &w, "abs", 0.05), 6.0, 1e-12);
        near(combine(&v, &w, "tenpct", 0.05), 3.7416573867739413, 1e-12);
        near(combine(&[3.0, 2.9, 1.0], &[10.0, 10.5, 35.0], "tenpct", 0.05), 5.984145720150872, 1e-12);
        let dr = directional(&json!({ "X": [1, 2], "Y": [3, 4], "Z": [5, 6] }), "100-30", 0.3).unwrap_or_default();
        near(dr[0], 6.2, 1e-12);
        near(dr[1], 7.8, 1e-12);
        let ds = directional(&json!({ "X": [1, 2], "Y": [3, 4] }), "srss", 0.3).unwrap_or_default();
        near(ds[0], 3.1622776601683795, 1e-12);
        near(ds[1], 4.47213595499958, 1e-12);
        assert!(directional(&json!({}), "100-30", 0.3).is_none());
        let mut a = Coo::new(2);
        for (i, j, x) in [(0, 0, 2.0), (0, 1, 1.0), (1, 0, 1.0), (1, 1, 3.0)] {
            a.add(i, j, x);
        }
        let ac = a.to_csr();
        let mut b = Coo::new(2);
        b.add(0, 0, 1.0);
        b.add(1, 1, 4.0);
        let bc = b.to_csr();
        let c = csr_comb(2.0, &ac, -1.0, Some(&bc));
        assert_eq!(c.ptr, vec![0, 2, 4]);
        assert_eq!(c.col, vec![0, 1, 0, 1]);
        assert_eq!(c.val, vec![3.0, 2.0, 2.0, 2.0]);
        assert_eq!(mul_csr(&ac, &[1.0, 2.0]), vec![4.0, 7.0]);
        near(dot(&[1.0, 2.0, 3.0], &[4.0, 5.0, 6.0]), 32.0, 0.0);
        // parseGroundMotion
        let p2 = parse_ground_motion("0.0, 0.1\n0.01, 0.2\n0.02, -0.3", 0.0, 200000);
        assert_eq!(p2["ok"], json!(true));
        assert_eq!(p2["t"], json!([0.0, 0.01, 0.02]));
        assert_eq!(p2["dt"], json!(0.01));
        assert_eq!(p2["a"], json!([0.1, 0.2, -0.3]));
        assert_eq!(p2["n"], json!(3));
        assert_eq!(p2["uniform"], json!(true));
        let p1 = parse_ground_motion("0.1\n0.2\n0.3", 0.02, 200000);
        assert_eq!(p1["t"], Value::Null);
        assert_eq!(p1["dt"], json!(0.02));
        assert_eq!(p1["a"], json!([0.1, 0.2, 0.3]));
        let pp = parse_ground_motion("PEER NGA header\nNPTS= 3, DT= .02 SEC\n0.1 0.2\n0.3\n0.4", 0.0, 200000);
        assert_eq!(pp["ok"], json!(true));
        assert_eq!(pp["dt"], json!(0.02));
        assert_eq!(pp["a"], json!([0.1, 0.2, 0.3, 0.4]));
        assert_eq!(pp["header"], json!(["PEER NGA header", "NPTS= 3, DT= .02 SEC"]));
        let ph = parse_ground_motion("# comment line\nsome text\n0.0 0.1\n0.01 0.2", 0.0, 200000);
        assert_eq!(ph["header"], json!(["# comment line", "some text"]));
        assert_eq!(parse_ground_motion("hello", 0.0, 200000), json!({ "ok": false, "error": "no-numbers", "header": ["hello"] }));
        assert_eq!(parse_ground_motion("0.1\n0.2\n0.3", 0.0, 200000), json!({ "ok": false, "error": "need-dt", "header": [] }));
        assert_eq!(
            parse_ground_motion("0.0 1\n0.1 2\n0.2 3\n0.3 4", 0.0, 2),
            json!({ "ok": false, "error": "too-long", "header": [], "n": 4 })
        );
        assert_eq!(parse_ground_motion("0.0 1\n0.01 2\n0.01 3", 0.0, 200000), json!({ "ok": false, "error": "time-order", "header": [] }));
        assert_eq!(parse_ground_motion("0.0 1 2\n0.1 2 3", 0.0, 200000), json!({ "ok": false, "error": "columns", "header": [] }));
        let pn = parse_ground_motion("0 1\n0.01 2\n0.03 3", 0.0, 200000);
        assert_eq!(pn["uniform"], json!(false));
        near(pn["dt"].as_f64().unwrap_or(0.0), 0.015, 1e-15);
        // resample
        let rs = resample(&json!({ "dt": 0.01, "a": [0, 1, 2, 3, 4] }), 0.02, 0.0);
        assert_eq!(rs["a"], json!([0.0, 2.0, 4.0]));
        assert_eq!(rs["n"], json!(3));
        let rs2 = resample(&json!({ "dt": 0.01, "a": [0, 1, 2], "t": [0, 0.01, 0.03] }), 0.02, 0.02);
        assert_eq!(rs2["a"], json!([0.0, 1.5, 0.0]));
        assert_eq!(rs2["n"], json!(3));
        // synthetic
        let syn = synthetic_motion("sine", &json!({ "amp": 2, "f": 2, "cycles": 2, "dt": 0.05 })).expect("sine");
        assert_eq!(syn["kind"], json!("sine"));
        assert_eq!(syn["text"], json!("sine"));
        assert_eq!(syn["a"].as_array().map_or(0, Vec::len), 21);
        near(syn["a"][1].as_f64().unwrap_or(0.0), 1.1755705045849463, 1e-12);
        near(syn["a"][2].as_f64().unwrap_or(0.0), 1.902113032590307, 1e-12);
        let synp = synthetic_motion("pulse-half-sine", &json!({ "amp": 2, "dur": 0.1, "dt": 0.025 })).expect("half");
        assert_eq!(synp["text"], json!("half-sine pulse"));
        near(synp["a"][1].as_f64().unwrap_or(0.0), 1.414213562373095, 1e-12);
        near(synp["a"][2].as_f64().unwrap_or(0.0), 2.0, 1e-12);
        near(synp["a"][4].as_f64().unwrap_or(0.0), 2.4492935982947064e-16, 1e-15);
        let synr = synthetic_motion("pulse-rect", &json!({ "amp": 2, "dur": 0.1, "dt": 0.025 })).expect("rect");
        assert_eq!(synr["text"], json!("rectangular pulse"));
        assert_eq!(synr["a"], json!([2.0, 2.0, 2.0, 2.0, 0.0]));
        assert!(synthetic_motion("nope", &json!({})).is_none());
        // sdof step
        let s1 = sdof_step(10.0, 0.05, 0.01, 0.0, 0.0, 1.0, 2.0);
        near(s1[0], 0.00006640904213531598, 1e-15);
        near(s1[1], 0.014912817215787078, 1e-15);
        let s2 = sdof_step(3.0, 0.1, 0.2, 0.5, -1.0, 0.3, 0.1);
        near(s2[0], 0.24300177256378255, 1e-15);
        near(s2[1], -1.4892392605063776, 1e-14);
        let (r0, r1) = rayleigh_coeffs(10.0, 40.0, 0.05);
        near(r0, 0.8, 1e-15);
        near(r1, 0.002, 1e-15);
        let md = modal_damping(&json!({ "kind": "rayleigh", "a0": 0.8, "a1": 0.002 }), &[10.0, 20.0, 40.0]);
        for (got, want) in md.iter().zip([0.05, 0.04, 0.05]) {
            near(*got, want, 1e-15);
        }
        let mm = modal_damping(&json!({ "kind": "modal", "xi": 0.05 }), &[10.0, 20.0]);
        assert_eq!(mm, vec![0.05, 0.05]);
        let modes = [HistMode { w: 10.0, gamma: 1.2, xi: 0.05 }, HistMode { w: 20.0, gamma: -0.4, xi: 0.03 }];
        let hist = modal_history(&modes, &[0.0, 0.1, 0.2, 0.1, 0.0], 0.05);
        for (got, want) in
            hist[0].q.iter().zip([0.0, -0.00004877014288845883, -0.00037130175530035274, -0.0010662556297223074, -0.0017580472620260911])
        {
            near(*got, want, 1e-15);
        }
        for (got, want) in
            hist[0].qd.iter().zip([0.0, -0.0028898608673970892, -0.010680198705170445, -0.015491843434742261, -0.010637578255591348])
        {
            near(*got, want, 1e-14);
        }
        for (got, want) in
            hist[1].q.iter().zip([0.0, 0.00001562189220838412, 0.00010609919763667858, 0.00024432657906146876, 0.0002452433484899568])
        {
            near(*got, want, 1e-16);
        }
        for (got, want) in
            hist[1].qd.iter().zip([0.0, 0.0009015930831142505, 0.0027308576415035887, 0.0019982186544611753, -0.002259611610372108])
        {
            near(*got, want, 1e-14);
        }
        // newmark: two-dof system
        let model = json!({
            "nodes": [[0,0,0],[0,0,0]],
            "shells": [],
            "beams": [],
            "fix": [],
            "springs": []
        });
        let _ = model;
        // build a Sys by hand with the oracle K = [[4,-1],[-1,3]] and M = [[2,0],[0,1]]
        let mut k2 = Coo::new(2);
        for (i, j, x) in [(0, 0, 4.0), (0, 1, -1.0), (1, 0, -1.0), (1, 1, 3.0)] {
            k2.add(i, j, x);
        }
        let mut m2 = Coo::new(2);
        m2.add(0, 0, 2.0);
        m2.add(1, 1, 1.0);
        let mut sys_shell = build(&json!({ "nodes": [] }), false).expect("empty");
        sys_shell.ndof = 2;
        sys_shell.k = k2.to_csr();
        sys_shell.m = Some(m2.to_csr());
        let r = [1.0, 0.0];
        let ag = [0.0, 0.5, 1.0, 0.5, 0.0];
        let mut steps: Vec<(usize, Vec<f64>, Vec<f64>, Vec<f64>)> = Vec::new();
        let res = newmark_with(&sys_shell, &r, &ag, 0.1, &NewmarkOpts { a0: 0.1, a1: 0.01, ..NewmarkOpts::default() }, |i, u, v, a| {
            steps.push((i, u.to_vec(), v.to_vec(), a.to_vec()))
        });
        assert!(res.ok);
        assert_eq!(res.step, None);
        assert_eq!(res.iter, 4);
        assert_eq!(res.steps, 5);
        assert_eq!(steps.len(), 5);
        assert_eq!(steps[0].0, 0);
        assert_eq!(steps[0].2, vec![0.0, 0.0]);
        let last = steps.last().expect("last");
        assert_eq!(last.0, 4);
        near(last.1[0], -0.038443381584353384, 1e-12);
        near(last.1[1], -0.0005192557394587955, 1e-12);
        near(last.2[0], -0.18570066296287507, 1e-12);
        near(last.2[1], -0.005033806977880407, 1e-12);
        near(last.3[0], 0.09888604581963345, 1e-12);
        near(last.3[1], -0.03808822608848124, 1e-12);
        let res2 = newmark(&sys_shell, &r, &ag, 0.1, &NewmarkOpts::default());
        assert!(res2.ok);
        assert_eq!(res2.iter, 4);
        assert_eq!(res2.steps, 5);
    }
}
