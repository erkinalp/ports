//! app/fem/frame-dyn.js (0.9 SU.1056): response-spectrum and time-history analyses of a lib/frame model for the
//! Analysis panels — modal setup (reduced modes, participation, member end forces, story drifts), CQC/SRSS/ABS/tenpct
//! combination of arrays, directional rules, base shear and scale factors, per-floor motion and drifts; modal
//! superposition and direct Newmark time histories with series, peaks, hinge events, damping and warnings.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]

use crate::fem_dyn::{
    HistMode, NewmarkOpts, Spectrum, ccqc, directional, dot, influence, modal_damping, modal_history, mul_csr, newmark_with,
    rayleigh_coeffs, reduce_vec, resample,
};
use crate::fem_frame::ModalFrameOut;
use crate::fem_linalg::Csr;
use crate::fem_model::{Sys, beam_ends, expand_full};
use crate::fem_stories::{drift_rows, drift_vector, floor_motion, stories_of};
use serde_json::{Map, Value, json};

const AX: [&str; 3] = ["X", "Y", "Z"];
const NOTE: &str = crate::fem_dyn::NOTE;

fn onum(v: &Value, k: &str, d: f64) -> f64 {
    match v.get(k) {
        None | Some(Value::Null) => d,
        Some(x) => x.as_f64().unwrap_or(d),
    }
}
fn otruth(v: Option<&Value>, d: bool) -> bool {
    match v {
        None | Some(Value::Null) => d,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(s)) => !s.is_empty(),
        _ => d,
    }
}
struct Setup {
    sys: Sys,
    fem: Value,
    nm: usize,
    w: Vec<f64>,
    phi_full: Vec<Vec<f64>>,
    gamma: Vec<[f64; 3]>,
    stories: Value,
    ends: Vec<Vec<f64>>,
    drift: Vec<Vec<f64>>,
    total_mass: [f64; 3],
    nb: usize,
}
impl Setup {
    fn share(&self) -> Vec<[f64; 3]> {
        self.gamma
            .iter()
            .map(|g| {
                let mut s = [0.0; 3];
                for a in 0..3 {
                    s[a] = if self.total_mass[a] > 0.0 { g[a] * g[a] / self.total_mass[a] } else { 0.0 };
                }
                s
            })
            .collect()
    }
}
fn setup(out: &ModalFrameOut, frame: &Value, n_opt: Option<f64>) -> Option<Setup> {
    let sys = out.sys.clone()?;
    let conv = out.conv.clone()?;
    let modal = out.modal.clone()?;
    let fem = conv.model;
    let n_o = modal.omega.len();
    let n = n_opt.unwrap_or(0.0);
    let nm = if n != 0.0 && !n.is_nan() { (n as usize).min(n_o) } else { n_o };
    let w: Vec<f64> = modal.omega.iter().take(nm).cloned().collect();
    let phi_full: Vec<Vec<f64>> = modal.modes.iter().take(nm).cloned().collect();
    let phi: Vec<Vec<f64>> = phi_full.iter().map(|f| reduce_vec(&sys, f)).collect();
    let m = sys.m.as_ref()?;
    let mr: Vec<Vec<f64>> = (0..3).map(|a| mul_csr(m, &influence(&sys, a))).collect();
    let gamma: Vec<[f64; 3]> = phi
        .iter()
        .map(|p| {
            let mut g = [0.0; 3];
            for a in 0..3 {
                g[a] = dot(p, &mr[a]);
            }
            g
        })
        .collect();
    let stories_v = stories_of(&fem, frame);
    let stories = stories_v.get("stories").cloned().unwrap_or(json!([]));
    let nb = fem.get("beams").and_then(Value::as_array).map_or(0, Vec::len);
    let ends: Vec<Vec<f64>> = phi_full
        .iter()
        .map(|f| {
            let mut e = vec![0.0f64; 12 * nb];
            for m_i in 0..nb {
                if let Some(be) = beam_ends(&sys, f, m_i) {
                    for (i, v) in be.iter().enumerate() {
                        if 12 * m_i + i < e.len() {
                            e[12 * m_i + i] = *v;
                        }
                    }
                }
            }
            e
        })
        .collect();
    let drift: Vec<Vec<f64>> = phi_full.iter().map(|f| drift_vector(&fem, &stories, f)).collect();
    let mut total_mass = [0.0; 3];
    for a in 0..3 {
        total_mass[a] = dot(&influence(&sys, a), &mr[a]);
    }
    Some(Setup { sys, fem, nm, w, phi_full, gamma, stories, ends, drift, total_mass, nb })
}

/// Combine nm signed modal arrays into one array of magnitudes.
fn combine_arrays(v: &[Vec<f64>], w: &[f64], method: &str, xi: f64) -> Vec<f64> {
    let nm = v.len();
    let len = if nm > 0 { v[0].len() } else { 0 };
    let mut out = vec![0.0f64; len];
    if method == "abs" {
        for vi in v {
            for k in 0..len {
                out[k] += vi.get(k).copied().unwrap_or(0.0).abs();
            }
        }
        return out;
    }
    let mut rho = vec![vec![0.0f64; nm]; nm];
    for i in 0..nm {
        for j in 0..nm {
            rho[i][j] = if i == j {
                1.0
            } else if method == "cqc" {
                ccqc(w[j] / w[i], xi)
            } else if method == "tenpct" {
                if (w[j] - w[i]).abs() <= 0.1 * w[i].min(w[j]) { 1.0 } else { 0.0 }
            } else {
                0.0
            };
        }
    }
    let abs = method == "tenpct";
    for k in 0..len {
        let mut s = 0.0;
        for i in 0..nm {
            let ra = v[i].get(k).copied().unwrap_or(0.0);
            let a = if abs { ra.abs() } else { ra };
            if a == 0.0 {
                continue;
            }
            s += a * a;
            for j in i + 1..nm {
                if rho[i][j] == 0.0 {
                    continue;
                }
                let rb = v[j].get(k).copied().unwrap_or(0.0);
                let b = if abs { rb.abs() } else { rb };
                s += 2.0 * rho[i][j] * a * b;
            }
        }
        out[k] = s.max(0.0).sqrt();
    }
    out
}

/// `responseSpectrum(out, frame, opts)` with `opts.spectrum` passed as a compiled `Spectrum`.
pub fn response_spectrum(out: &ModalFrameOut, frame: &Value, opts: &Value, spectrum: &Spectrum) -> Value {
    let mut warnings: Vec<Value> = Vec::new();
    if !out.ok {
        return json!({ "ok": false, "error": { "code": "no-modes" }, "warnings": warnings });
    }
    let xi = onum(opts, "xi", 0.05);
    let method = match opts.get("method").and_then(Value::as_str) {
        Some(s) if !s.is_empty() => s,
        _ => "cqc",
    };
    let rule = match opts.get("directional").and_then(Value::as_str) {
        Some(s) if !s.is_empty() => s,
        _ => "100-30",
    };
    let dirs_v = opts.get("dirs").cloned().unwrap_or(Value::Null);
    let dirs_on: Vec<&str> = AX.iter().copied().filter(|a| dirs_v.get(a).and_then(Value::as_f64).unwrap_or(0.0) > 0.0).collect();
    if dirs_on.is_empty() {
        return json!({ "ok": false, "error": { "code": "no-direction" }, "warnings": warnings });
    }
    let nm_opt = opts.get("nModes").and_then(Value::as_f64);
    let Some(s) = setup(out, frame, nm_opt) else {
        return json!({ "ok": false, "error": { "code": "no-modes" }, "warnings": warnings });
    };
    let share = s.share();
    let mut cum = [0.0f64; 3];
    let mut rows: Vec<Value> = Vec::new();
    for k in 0..s.w.len() {
        for a in 0..3 {
            cum[a] += share[k][a];
        }
        let om = s.w[k];
        let period = 2.0 * std::f64::consts::PI / om;
        rows.push(json!({
            "n": k + 1, "omega": om, "hz": om / (2.0 * std::f64::consts::PI), "period": period,
            "gamma": s.gamma[k], "share": share[k], "cum": cum, "Sa": spectrum.at(period)
        }));
    }
    let need: Vec<&str> = dirs_on
        .iter()
        .copied()
        .filter(|a| {
            let ai = AX.iter().position(|x| x == a).unwrap_or(0);
            cum[ai] < 0.9
        })
        .collect();
    if !need.is_empty() {
        let pct = need.iter().map(|a| cum[AX.iter().position(|x| x == a).unwrap_or(0)]).fold(f64::INFINITY, f64::min);
        warnings.push(json!({ "code": "mass-short", "dirs": need.join(", "), "pct": (100.0 * pct).round() }));
    }
    if rows.iter().any(|r| r["Sa"].as_f64().unwrap_or(0.0) == 0.0) {
        warnings.push(json!({ "code": "zero-sa" }));
    }
    let nn6 = 6 * s.fem.get("nodes").and_then(Value::as_array).map_or(0, Vec::len);
    let sc = opts.get("scale").cloned().unwrap_or_else(|| json!({ "mode": "none" }));
    let sc_mode = sc.get("mode").and_then(Value::as_str).unwrap_or("none");
    let mut per_dir = Map::new();
    let mut mag_d: Vec<(&str, Vec<f64>)> = Vec::new();
    let mut mag_r: Vec<(&str, Vec<f64>)> = Vec::new();
    let mut mag_e: Vec<(&str, Vec<f64>)> = Vec::new();
    let mut mag_bs: Vec<(&str, [f64; 3])> = Vec::new();
    for a in &dirs_on {
        let ai = AX.iter().position(|x| x == a).unwrap_or(0);
        let s_in = dirs_v.get(*a).and_then(Value::as_f64).unwrap_or(0.0);
        let sa: Vec<f64> = rows.iter().map(|r| r["Sa"].as_f64().unwrap_or(0.0) * s_in).collect();
        let c: Vec<f64> = (0..s.w.len()).map(|k| s.gamma[k][ai] * sa[k] / (s.w[k] * s.w[k])).collect();
        let v: Vec<f64> = (0..3)
            .map(|b| {
                let arr: Vec<Vec<f64>> = (0..s.w.len()).map(|k| vec![s.gamma[k][b] * s.gamma[k][ai] * sa[k]]).collect();
                combine_arrays(&arr, &s.w, method, xi).first().copied().unwrap_or(0.0)
            })
            .collect();
        let mut f = 1.0f64;
        if sc_mode == "factor" {
            let vf = sc.get("factor").and_then(Value::as_f64).unwrap_or(0.0);
            f = if vf > 0.0 { vf } else { 1.0 };
        } else if sc_mode == "target" {
            let tgt = sc.get("target").and_then(|t| t.get(*a)).and_then(Value::as_f64).unwrap_or(0.0);
            if tgt > 0.0 && v[ai] > 0.0 {
                f = tgt / v[ai];
                if otruth(sc.get("upOnly"), true) {
                    f = f.max(1.0);
                }
            }
        }
        per_dir.insert(
            (*a).to_string(),
            json!({
                "scaleIn": s_in,
                "baseShear": v.iter().map(|x| x * f).collect::<Vec<f64>>(),
                "baseShearUnscaled": v,
                "factor": f
            }),
        );
        let disp_m: Vec<Vec<f64>> = (0..s.w.len()).map(|k| s.phi_full[k].iter().map(|x| x * c[k]).collect()).collect();
        let mut d = combine_arrays(&disp_m, &s.w, method, xi);
        for x in &mut d {
            *x *= f;
        }
        mag_d.push((a, d));
        let drift_m: Vec<Vec<f64>> = (0..s.w.len()).map(|k| s.drift[k].iter().map(|x| x * c[k]).collect()).collect();
        let mut r = combine_arrays(&drift_m, &s.w, method, xi);
        for x in &mut r {
            *x *= f;
        }
        mag_r.push((a, r));
        let end_m: Vec<Vec<f64>> = (0..s.w.len()).map(|k| s.ends[k].iter().map(|x| x * c[k]).collect()).collect();
        let mut e = combine_arrays(&end_m, &s.w, method, xi);
        for x in &mut e {
            *x *= f;
        }
        mag_e.push((a, e));
        let mut bs = [0.0; 3];
        for b in 0..3 {
            bs[b] = v[b] * f;
        }
        mag_bs.push((a, bs));
    }
    let map_obj = |pairs: &[(&str, Vec<f64>)]| -> Value {
        let mut m = Map::new();
        for (a, v) in pairs {
            m.insert((*a).to_string(), json!(v));
        }
        Value::Object(m)
    };
    let disp = directional(&map_obj(&mag_d), rule, 0.3).unwrap_or_default();
    let dvec = directional(&map_obj(&mag_r), rule, 0.3).unwrap_or_default();
    let ends = directional(&map_obj(&mag_e), rule, 0.3).unwrap_or_default();
    let mut base_shear = vec![0.0f64; 3];
    for b in 0..3 {
        let mut m = Map::new();
        for (a, bs) in &mag_bs {
            m.insert((*a).to_string(), json!([bs[b]]));
        }
        base_shear[b] = directional(&Value::Object(m), rule, 0.3).and_then(|v| v.first().copied()).unwrap_or(0.0);
    }
    if s.nm < 3 {
        warnings.push(json!({ "code": "few-modes", "n": s.nm }));
    }
    let drifts = drift_rows(&s.stories, &dvec);
    json!({
        "ok": true, "modes": rows, "cum": cum, "dirs": dirs_on, "perDir": Value::Object(per_dir),
        "disp": disp, "nn": nn6 / 6, "drifts": drifts, "ends": ends, "baseShear": base_shear,
        "baseShearDir": (0..3).map(|b| json!({ "axis": AX[b], "v": base_shear[b] })).collect::<Vec<_>>(),
        "method": method, "rule": rule, "xi": xi, "warnings": warnings,
        "stories": s.stories, "fem": s.fem, "note": NOTE
    })
}

fn damping_json(dmp: &Value) -> Value {
    let mut m = Map::new();
    if let Some(k) = dmp.get("kind") {
        m.insert("kind".into(), k.clone());
    }
    for k in ["xi", "a0", "a1"] {
        if let Some(v) = dmp.get(k) {
            m.insert(k.into(), v.clone());
        }
    }
    Value::Object(m)
}
fn dmp_val(dmp: &Value, k: &str) -> f64 {
    dmp.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

/// `timeHistory(out, frame, opts)`: modal superposition or direct Newmark integration.
pub fn time_history(out: &ModalFrameOut, frame: &Value, opts: &Value) -> Value {
    let mut warnings: Vec<Value> = Vec::new();
    if !out.ok {
        return json!({ "ok": false, "error": { "code": "no-modes" }, "warnings": warnings });
    }
    let rec = opts.get("record").cloned().unwrap_or(Value::Null);
    let rec_a: Vec<f64> = rec.get("a").and_then(Value::as_array).into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0)).collect();
    if rec_a.len() < 2 {
        return json!({ "ok": false, "error": { "code": "no-record" }, "warnings": warnings });
    }
    let dir = match opts.get("dir").and_then(Value::as_str) {
        Some(s) if !s.is_empty() => s,
        _ => "X",
    };
    let ai = AX.iter().position(|x| *x == dir).unwrap_or(0);
    let unit = match opts.get("unit").and_then(Value::as_str) {
        Some("g") => 9806.65,
        Some("mms2") => 1.0,
        _ => 1000.0,
    };
    let sc = onum(opts, "scale", 1.0) * unit;
    let rec_dt = rec.get("dt").and_then(Value::as_f64).unwrap_or(0.0);
    let h = if onum(opts, "h", 0.0) > 0.0 { onum(opts, "h", 0.0) } else { rec_dt };
    if h > rec_dt * 1.0000001 {
        warnings.push(json!({ "code": "step-coarse" }));
    }
    let tail = onum(opts, "tail", 0.0).max(0.0);
    let rs = resample(&rec, h, tail);
    let a: Vec<f64> = rs.get("a").and_then(Value::as_array).into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0) * sc).collect();
    let nsteps = a.len();
    if nsteps > 200000 {
        return json!({ "ok": false, "error": { "code": "too-many-steps", "n": nsteps }, "warnings": warnings });
    }
    let nm_opt = opts.get("nModes").and_then(Value::as_f64);
    let Some(s) = setup(out, frame, nm_opt) else {
        return json!({ "ok": false, "error": { "code": "no-modes" }, "warnings": warnings });
    };
    let kind = if opts.get("method").and_then(Value::as_str) == Some("direct") { "direct" } else { "modal" };
    let mut dmp = match opts.get("damping") {
        Some(d) if d.is_object() => d.clone(),
        _ => json!({ "kind": "modal", "xi": 0.05 }),
    };
    let dmp_kind = dmp.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
    if dmp_kind == "rayleigh" {
        let modal = match out.modal.as_ref() {
            Some(m) => m,
            None => return json!({ "ok": false, "error": { "code": "no-modes" }, "warnings": warnings }),
        };
        let n_o = modal.omega.len();
        let modes_arr: Vec<f64> =
            dmp.get("modes").and_then(Value::as_array).into_iter().flatten().map(|x| x.as_f64().unwrap_or(0.0)).collect();
        let m0 = modes_arr.first().copied().unwrap_or(1.0);
        let mut i = (1.0f64.max(m0).min(n_o as f64)) as usize;
        let m1 = modes_arr.get(1).copied().unwrap_or(n_o as f64);
        let mut j = (1.0f64.max(m1).min(n_o as f64)) as usize;
        if i == j {
            j = n_o.min(i + 1);
        }
        if i == j {
            i = 1usize.max(j.saturating_sub(1));
        }
        let xi0 = dmp.get("xi").and_then(Value::as_f64).unwrap_or(0.05);
        let ray = rayleigh_coeffs(modal.omega[i.saturating_sub(1)], modal.omega[j.saturating_sub(1)], xi0);
        dmp = json!({ "kind": "rayleigh", "a0": ray.0, "a1": ray.1 });
    } else if kind == "direct" {
        let modal = match out.modal.as_ref() {
            Some(m) => m,
            None => return json!({ "ok": false, "error": { "code": "no-modes" }, "warnings": warnings }),
        };
        let xi0 = dmp.get("xi").and_then(Value::as_f64).unwrap_or(0.05);
        let w0 = modal.omega.first().copied().unwrap_or(0.0);
        let w1 = modal.omega.get(1.max(s.nm.saturating_sub(1))).copied().unwrap_or(w0);
        let ray = rayleigh_coeffs(w0, w1, xi0);
        dmp = json!({ "kind": "rayleigh", "a0": ray.0, "a1": ray.1 });
        warnings.push(json!({ "code": "direct-rayleigh" }));
    }
    let d_a0 = dmp_val(&dmp, "a0");
    let d_a1 = dmp_val(&dmp, "a1");
    let t: Vec<f64> = (0..nsteps).map(|i| i as f64 * h).collect();
    let st_arr = s.stories.as_array().cloned().unwrap_or_default();
    let ns_st = st_arr.len();
    let top: isize = ns_st as isize - 1;
    let np: usize = st_arr.iter().map(|q| q.get("probes").and_then(Value::as_array).map_or(0, Vec::len)).sum();
    let nb = s.nb;
    let mut roof = vec![0.0f64; nsteps];
    let mut base = vec![0.0f64; nsteps];
    let mut floors: Vec<Vec<f64>> = vec![vec![0.0; nsteps]; ns_st];
    let mut drift_max = vec![0.0f64; 2 * np];
    let mut drift_at = vec![0.0f64; 2 * np];
    let mut drift_series: Vec<Vec<f64>> = vec![vec![0.0; nsteps]; ns_st];
    let mut emax = vec![f64::NEG_INFINITY; 12 * nb];
    let mut emin = vec![f64::INFINITY; 12 * nb];
    let mot: Vec<Vec<[f64; 3]>> = s.phi_full.iter().map(|f| st_arr.iter().map(|st| floor_motion(&s.fem, st, f)).collect()).collect();
    let axis = if ai == 1 { 1 } else { 0 };
    let mut probe_at: Vec<(usize, usize)> = Vec::new();
    let mut at = 0usize;
    for (si, st) in st_arr.iter().enumerate() {
        let npr = st.get("probes").and_then(Value::as_array).map_or(0, Vec::len);
        for _ in 0..npr {
            probe_at.push((si, at));
            at += 2;
        }
    }
    let on_step = |i: usize,
                   drift2: &[f64],
                   floors_u: &[[f64; 3]],
                   ends: &[f64],
                   vb: f64,
                   roof: &mut Vec<f64>,
                   base: &mut Vec<f64>,
                   floors: &mut Vec<Vec<f64>>,
                   drift_max: &mut Vec<f64>,
                   drift_at: &mut Vec<f64>,
                   drift_series: &mut Vec<Vec<f64>>,
                   emax: &mut Vec<f64>,
                   emin: &mut Vec<f64>| {
        if ns_st > 0 && top >= 0 {
            roof[i] = floors_u[top as usize][axis];
        }
        for si in 0..ns_st {
            floors[si][i] = floors_u[si][axis];
        }
        base[i] = vb;
        let mut wr = vec![0.0f64; ns_st];
        for &(si, k) in &probe_at {
            if k + axis < drift2.len() {
                let v = drift2[k + axis].abs();
                if v > wr[si] {
                    wr[si] = v;
                    drift_series[si][i] = drift2[k + axis];
                }
            }
        }
        for k in 0..2 * np {
            if k < drift2.len() {
                let v = drift2[k].abs();
                if v > drift_max[k] {
                    drift_max[k] = v;
                    drift_at[k] = i as f64 * h;
                }
            }
        }
        for (k, v) in ends.iter().enumerate() {
            if k < emax.len() {
                if *v > emax[k] {
                    emax[k] = *v;
                }
                if *v < emin[k] {
                    emin[k] = *v;
                }
            }
        }
    };
    if kind == "modal" {
        let xis = modal_damping(&dmp, &s.w);
        if xis.iter().any(|x| !(*x > 0.0 && *x < 1.0)) {
            return json!({ "ok": false, "error": { "code": "bad-damping" }, "warnings": warnings });
        }
        let modes_hist: Vec<HistMode> = (0..s.w.len()).map(|k| HistMode { w: s.w[k], gamma: s.gamma[k][ai], xi: xis[k] }).collect();
        let hist = modal_history(&modes_hist, &a, h);
        let mut d2 = vec![0.0f64; 2 * np];
        let mut fu = vec![[0.0f64; 3]; ns_st];
        let mut en = vec![0.0f64; 12 * nb];
        for i in 0..nsteps {
            for x in &mut d2 {
                *x = 0.0;
            }
            for x in &mut en {
                *x = 0.0;
            }
            for f in &mut fu {
                *f = [0.0; 3];
            }
            let mut vb = 0.0;
            for k in 0..s.nm {
                let q = hist[k].q.get(i).copied().unwrap_or(0.0);
                if q == 0.0 {
                    continue;
                }
                let dk = &s.drift[k];
                let ek = &s.ends[k];
                for m_i in 0..d2.len().min(dk.len()) {
                    d2[m_i] += q * dk[m_i];
                }
                for m_i in 0..en.len().min(ek.len()) {
                    en[m_i] += q * ek[m_i];
                }
                for (si, f) in fu.iter_mut().enumerate().take(ns_st) {
                    let mm = mot[k][si];
                    f[0] += q * mm[0];
                    f[1] += q * mm[1];
                }
                vb += s.gamma[k][ai] * s.w[k] * s.w[k] * q;
            }
            on_step(
                i,
                &d2,
                &fu,
                &en,
                vb,
                &mut roof,
                &mut base,
                &mut floors,
                &mut drift_max,
                &mut drift_at,
                &mut drift_series,
                &mut emax,
                &mut emin,
            );
        }
    } else {
        if s.sys.ndof > 6000 || nsteps * nb > 4_000_000 {
            return json!({ "ok": false, "error": { "code": "too-big-direct" }, "warnings": warnings });
        }
        let r = influence(&s.sys, ai);
        let kr = s.sys.k.clone();
        let res = newmark_with::<&mut dyn FnMut(usize, &[f64], &[f64], &[f64])>(
            &s.sys,
            &r,
            &a,
            h,
            &NewmarkOpts { a0: d_a0, a1: d_a1, ..NewmarkOpts::default() },
            &mut |i, u, _v, _acc| {
                let full = expand_full(&s.sys, u);
                let mut en = vec![0.0f64; 12 * nb];
                for m_i in 0..nb {
                    if let Some(be) = beam_ends(&s.sys, &full, m_i) {
                        for (j, x) in be.iter().enumerate() {
                            if 12 * m_i + j < en.len() {
                                en[12 * m_i + j] = *x;
                            }
                        }
                    }
                }
                let fu: Vec<[f64; 3]> = st_arr.iter().map(|st| floor_motion(&s.fem, st, &full)).collect();
                let ku = mul_csr(&kr, u);
                let mut vb = 0.0;
                for q in 0..r.len() {
                    vb += r[q] * ku.get(q).copied().unwrap_or(0.0);
                }
                on_step(
                    i,
                    &drift_vector(&s.fem, &s.stories, &full),
                    &fu,
                    &en,
                    vb,
                    &mut roof,
                    &mut base,
                    &mut floors,
                    &mut drift_max,
                    &mut drift_at,
                    &mut drift_series,
                    &mut emax,
                    &mut emin,
                );
            },
        );
        if !res.ok {
            return json!({ "ok": false, "error": { "code": "solver", "step": res.step.unwrap_or(0) }, "warnings": warnings });
        }
    }
    let peak = |arr: &[f64]| -> Value {
        let mut m = 0.0f64;
        let mut k = 0usize;
        for (i, x) in arr.iter().enumerate() {
            if x.abs() > m {
                m = x.abs();
                k = i;
            }
        }
        json!({ "value": m, "t": k as f64 * h })
    };
    let pga = peak(&a);
    let mut off = 0usize;
    let mut drifts = Vec::new();
    for st in &st_arr {
        let probes = st.get("probes").and_then(Value::as_array).cloned().unwrap_or_default();
        let mut mx = 0.0f64;
        let mut my = 0.0f64;
        let mut tx = 0.0f64;
        let mut ty = 0.0f64;
        let mut nx: Option<Value> = None;
        let mut ny: Option<Value> = None;
        for (pi, p) in probes.iter().enumerate() {
            let k = 2 * (off + pi);
            if k < drift_max.len() && drift_max[k] > mx {
                mx = drift_max[k];
                tx = drift_at[k];
                nx = p.get("node").cloned();
            }
            if k + 1 < drift_max.len() && drift_max[k + 1] > my {
                my = drift_max[k + 1];
                ty = drift_at[k + 1];
                ny = p.get("node").cloned();
            }
        }
        off += probes.len();
        let hh = st.get("h").and_then(Value::as_f64).unwrap_or(0.0);
        drifts.push(json!({
            "name": st.get("name"), "z": st.get("z"), "h": st.get("h"), "dx": mx, "dy": my,
            "tX": tx, "tY": ty, "nodeX": nx.unwrap_or(Value::Null), "nodeY": ny.unwrap_or(Value::Null),
            "ratioX": if hh > 0.0 { Some(mx / hh) } else { None },
            "ratioY": if hh > 0.0 { Some(my / hh) } else { None }
        }));
    }
    let series = json!({
        "roof": { "label": "roof", "data": roof, "peak": peak(&roof) },
        "base": { "label": "base", "data": base, "peak": peak(&base) },
        "input": { "label": "input", "data": a, "peak": pga },
        "floors": (0..ns_st).map(|si| json!({ "name": st_arr[si].get("name"), "data": floors[si], "peak": peak(&floors[si]) })).collect::<Vec<_>>(),
        "drift": (0..ns_st).map(|si| json!({ "name": st_arr[si].get("name"), "data": drift_series[si], "peak": peak(&drift_series[si]) })).collect::<Vec<_>>()
    });
    let share = s.share();
    let cum_dir: f64 = share.iter().map(|r| r[ai]).sum();
    json!({
        "ok": true, "t": t, "h": h, "dt": h, "steps": nsteps, "series": series, "drifts": drifts,
        "ends": { "max": emax, "min": emin }, "damping": damping_json(&dmp), "method": kind, "dir": dir,
        "warnings": warnings, "stories": s.stories, "fem": s.fem, "note": NOTE,
        "modes": (0..s.nm).map(|k| json!({ "n": k + 1, "hz": s.w[k] / (2.0 * std::f64::consts::PI), "gamma": s.gamma[k][ai] })).collect::<Vec<_>>(),
        "cum": cum_dir
    })
}

/// Keep unused imports explicit for the callers that need CSR type checks.
#[allow(dead_code)]
fn _csr_type_check(_: &Csr) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fem_dyn::spectrum_fn;
    use crate::fem_frame::modal_of_frame;
    use serde_json::json;

    fn rel(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t * b.abs().max(1.0), "{a} vs {b}");
    }
    fn frame() -> Value {
        json!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [
                { "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 1000, "y": 0, "z": 0 },
                { "id": "n3", "x": 0, "y": 0, "z": 3000 }, { "id": "n4", "x": 1000, "y": 0, "z": 3000 }
            ],
            "materials": [{ "id": "m1", "E": 30000, "G": 12500, "rho": 2400 }],
            "sections": [{ "id": "s1", "A": 150000, "Iy": 3.125e9, "Iz": 1.125e9, "J": 4e9, "shape": { "kind": "rect", "b": 300, "h": 500 } }],
            "members": [
                { "id": "e1", "i": "n1", "j": "n3", "section": "s1", "material": "m1", "roll": 0 },
                { "id": "e2", "i": "n2", "j": "n4", "section": "s1", "material": "m1", "roll": 0 }
            ],
            "supports": [
                { "node": "n1", "fix": [true, true, true, true, true, true] },
                { "node": "n2", "fix": [true, true, true, true, true, true] }
            ],
            "plates": [], "diaphragms": [], "cases": [], "combos": []
        })
    }

    #[test]
    fn frame_dyn_oracle() {
        // oracle: node on app/fem/frame-dyn.js (two-column portal; degenerate pairs make per-mode gamma
        // basis-dependent, so the invariant combined results are pinned)
        let frame = frame();
        let out = modal_of_frame(&frame, 4.0, "mitc4", None);
        assert!(out.ok);
        assert_eq!(out.dofs, 12);
        let md = out.modal.as_ref().expect("modal");
        assert_eq!(md.iter, 4);
        assert!(
            md.omega
                .iter()
                .zip([120.18596775257258, 120.18596775257262, 200.30994625428818, 200.30994625428832])
                .all(|(a, b)| (a - b).abs() <= 1e-6 * b.abs().max(1.0))
        );
        let spec = spectrum_fn(&json!([[0.0, 0.5], [10.0, 0.5]]), "g").expect("spectrum");
        let rs = response_spectrum(
            &out,
            &frame,
            &json!({ "dirs": { "X": 1, "Y": 0.5 }, "xi": 0.05, "method": "cqc", "directional": "100-30", "scale": { "mode": "none" } }),
            &spec,
        );
        assert_eq!(rs["ok"], json!(true));
        assert_eq!(rs["dirs"], json!(["X", "Y"]));
        assert_eq!(rs["method"], json!("cqc"));
        assert_eq!(rs["rule"], json!("100-30"));
        assert_eq!(rs["nn"], json!(4));
        let modes = rs["modes"].as_array().cloned().unwrap_or_default();
        assert_eq!(modes.len(), 4);
        rel(modes[0]["omega"].as_f64().unwrap_or(0.0), 120.18596775257258, 1e-7);
        rel(modes[0]["hz"].as_f64().unwrap_or(0.0), 19.128190858105057, 1e-7);
        rel(modes[0]["period"].as_f64().unwrap_or(0.0), 0.05227885937661882, 1e-7);
        rel(modes[0]["Sa"].as_f64().unwrap_or(0.0), 4903.325, 1e-9);
        rel(modes[2]["omega"].as_f64().unwrap_or(0.0), 200.30994625428818, 1e-7);
        // cumulative effective mass (degenerate basis invariant)
        rel(rs["cum"][0].as_f64().unwrap_or(0.0), 0.9834638510453542, 1e-6);
        rel(rs["cum"][1].as_f64().unwrap_or(0.0), 0.9834638489926052, 1e-6);
        // base shears per direction (unscaled and scaled)
        rel(rs["perDir"]["X"]["scaleIn"].as_f64().unwrap_or(0.0), 1.0, 0.0);
        rel(rs["perDir"]["X"]["baseShear"][0].as_f64().unwrap_or(0.0), 3868.8165793985454, 1e-5);
        rel(rs["perDir"]["X"]["baseShear"][1].as_f64().unwrap_or(0.0), 0.0, 1e-5);
        rel(rs["perDir"]["X"]["factor"].as_f64().unwrap_or(0.0), 1.0, 0.0);
        rel(rs["perDir"]["Y"]["baseShear"][1].as_f64().unwrap_or(0.0), 1934.4082856616512, 1e-5);
        rel(rs["perDir"]["Y"]["baseShear"][0].as_f64().unwrap_or(0.0), 0.0, 1e-5);
        // combined displacement, ends, base shear
        for (i, want) in [
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.149159431421675,
            0.20716587907902356,
            0.0,
            0.00009512373531438084,
            0.00006848908525224529,
            0.0,
            0.14915943140488042,
            0.2071658790847587,
            0.0,
            0.00009512373532736291,
            0.00006848908520874266,
            0.0,
        ]
        .iter()
        .enumerate()
        {
            rel(rs["disp"][i].as_f64().unwrap_or(0.0), *want, 1e-6);
        }
        for (i, want) in [
            7.770316233502346e-9,
            967.2041441058724,
            1934.4084865959796,
            0.0,
            5041896.640215678,
            2520948.2367557934,
            7.770316233502346e-9,
            967.2041441058724,
            1934.4084865959796,
            0.0,
            761328.8195730876,
            380664.19556216284,
            1.1900107303864548e-7,
            967.2041449918161,
            1934.4084856538043,
            0.0,
            5041896.639449311,
            2520948.237490896,
            1.1900107303864548e-7,
            967.2041449918161,
            1934.4084856538043,
            0.0,
            761328.8175124894,
            380664.1974850404,
        ]
        .iter()
        .enumerate()
        {
            rel(rs["ends"][i].as_f64().unwrap_or(0.0), *want, 1e-4);
        }
        rel(rs["baseShear"][0].as_f64().unwrap_or(0.0), 3868.816579445194, 1e-5);
        rel(rs["baseShear"][1].as_f64().unwrap_or(0.0), 1934.4082857549479, 1e-5);
        rel(rs["drifts"][0]["dx"].as_f64().unwrap_or(0.0), 0.1491594314132777, 1e-6);
        rel(rs["drifts"][0]["dy"].as_f64().unwrap_or(0.0), 0.20716587908475867, 1e-6);
        rel(rs["drifts"][0]["ratioX"].as_f64().unwrap_or(0.0), 0.000049719810471092565, 1e-6);
        assert!(rs["warnings"].as_array().is_some_and(Vec::is_empty));
        // refusals
        let bad = ModalFrameOut {
            ok: false,
            error: None,
            rows: vec![],
            total: [0.0; 3],
            mass: 0.0,
            dofs: 0,
            warnings: vec![],
            sys: None,
            modal: None,
            conv: None,
        };
        assert_eq!(response_spectrum(&bad, &frame, &json!({ "dirs": { "X": 1 } }), &spec)["error"]["code"], json!("no-modes"));
        let nodir = response_spectrum(&out, &frame, &json!({ "dirs": {} }), &spec);
        assert_eq!(nodir["ok"], json!(false));
        assert_eq!(nodir["error"]["code"], json!("no-direction"));

        // modal time history
        let rec = json!({ "dt": 0.02, "a": [0, 0.1, 0.2, 0.1, 0] });
        let th = time_history(
            &out,
            &frame,
            &json!({ "record": rec, "unit": "g", "dir": "X", "scale": 0.02, "method": "modal", "damping": { "kind": "modal", "xi": 0.05 }, "h": 0.02 }),
        );
        assert_eq!(th["ok"], json!(true));
        assert_eq!(th["steps"], json!(5));
        assert_eq!(th["h"], json!(0.02));
        assert_eq!(th["method"], json!("modal"));
        assert_eq!(th["dir"], json!("X"));
        for (i, want) in
            [0.0, -0.0006657863856194557, -0.0010786064122227323, -0.0004937597779389345, -0.00022752651026699373].iter().enumerate()
        {
            rel(th["series"]["roof"]["data"][i].as_f64().unwrap_or(0.0), *want, 1e-6);
        }
        rel(th["series"]["roof"]["peak"]["value"].as_f64().unwrap_or(0.0), 0.0010786064122227323, 1e-6);
        rel(th["series"]["roof"]["peak"]["t"].as_f64().unwrap_or(0.0), 0.04, 1e-12);
        for (i, want) in [0.0, -17.268806825841967, -27.97630918280005, -12.80687380782771, -5.90145944468806].iter().enumerate() {
            rel(th["series"]["base"]["data"][i].as_f64().unwrap_or(0.0), *want, 1e-6);
        }
        for (i, want) in [0.0, 19.613300000000002, 39.226600000000005, 19.613300000000002, 0.0].iter().enumerate() {
            rel(th["series"]["input"]["data"][i].as_f64().unwrap_or(0.0), *want, 1e-12);
        }
        assert_eq!(th["series"]["floors"][0]["name"], json!("Level 1"));
        rel(th["drifts"][0]["dx"].as_f64().unwrap_or(0.0), 0.0010786064122227323, 1e-6);
        rel(th["drifts"][0]["tX"].as_f64().unwrap_or(0.0), 0.04, 1e-12);
        assert_eq!(th["drifts"][0]["nodeX"], json!(3));
        rel(th["drifts"][0]["ratioX"].as_f64().unwrap_or(0.0), 3.5953547074091076e-7, 1e-6);
        assert_eq!(th["damping"]["kind"], json!("modal"));
        rel(th["damping"]["xi"].as_f64().unwrap_or(0.0), 0.05, 1e-12);
        assert!(th["warnings"].as_array().is_some_and(Vec::is_empty));
        let th_ends_max = th["ends"]["max"].as_array().cloned().unwrap_or_default();
        rel(th_ends_max[2].as_f64().unwrap_or(0.0), 13.988155994853644, 1e-5);
        rel(th_ends_max[17].as_f64().unwrap_or(0.0), 1.0643881611043656e-11, 1e-6);
        let th_ends_min = th["ends"]["min"].as_array().cloned().unwrap_or_default();
        rel(th_ends_min[4].as_f64().unwrap_or(0.0), -36459.12291647206, 1e-5);
        rel(th["cum"].as_f64().unwrap_or(0.0), 0.9834638510453542, 1e-6);
        assert_eq!(th["modes"].as_array().map_or(0, Vec::len), 4);
        rel(th["modes"][3]["gamma"].as_f64().unwrap_or(0.0), 0.7708539167471422, 1e-6);
        assert_eq!(time_history(&out, &frame, &json!({}))["error"]["code"], json!("no-record"));

        // direct time history (Rayleigh damping from the first modes)
        let thd = time_history(
            &out,
            &frame,
            &json!({ "record": rec, "unit": "g", "dir": "X", "scale": 0.02, "method": "direct", "damping": { "kind": "modal", "xi": 0.05 }, "h": 0.02 }),
        );
        assert_eq!(thd["ok"], json!(true));
        assert_eq!(thd["steps"], json!(5));
        for (i, want) in
            [0.0, -0.00045817831966265453, -0.0013039855912358237, -0.0008207069684237783, 0.0003187001421845069].iter().enumerate()
        {
            rel(thd["series"]["roof"]["data"][i].as_f64().unwrap_or(0.0), *want, 1e-6);
        }
        for (i, want) in [0.0, -12.163500850617158, -34.40086198408939, -21.58494239322195, 8.26656536880439].iter().enumerate() {
            rel(thd["series"]["base"]["data"][i].as_f64().unwrap_or(0.0), *want, 1e-6);
        }
        assert_eq!(thd["damping"]["kind"], json!("rayleigh"));
        rel(thd["damping"]["a0"].as_f64().unwrap_or(0.0), 7.511622984535795, 1e-4);
        rel(thd["damping"]["a1"].as_f64().unwrap_or(0.0), 0.0003120164583373106, 1e-7);
        assert_eq!(thd["warnings"], json!([{ "code": "direct-rayleigh" }]));
    }
}
