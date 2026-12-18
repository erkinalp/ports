//! frame/rc-aci318.js — reinforced concrete member strength by ACI 318-19 (SI) for rectangular nonprestressed sections
//! (0.8 SU.1056 step 3). DOM-free; imports rc-section. An aid until an engineer has reviewed it: every result names
//! its clause, and what is not built says "not checked", never a number.

use crate::js::{max, min, round, to_number, truthy};
use crate::rc::section::{BarPt, Layer, Layers, Mat, forces_at, layers_for, neutral_axis_for_p};
use serde_json::{Map, Value, json};

pub const EDITION: &str = "ACI 318-19";
pub const ES: f64 = 200_000.0;
pub const PHI_SHEAR: f64 = 0.75;

/// `beta1(fc)`.
pub fn beta1(fc: f64) -> f64 {
    if fc <= 28.0 {
        0.85
    } else if fc >= 55.0 {
        0.65
    } else {
        0.85 - 0.05 * (fc - 28.0) / 7.0
    }
}
/// `phiAxialFlexure(epsT, epsTy, spiral)`.
pub fn phi_axial_flexure(eps_t: f64, eps_ty: f64, spiral: bool) -> f64 {
    let lo = if spiral { 0.75 } else { 0.65 };
    if eps_t >= eps_ty + 0.003 {
        0.9
    } else if eps_t <= eps_ty {
        lo
    } else {
        lo + (0.9 - lo) * (eps_t - eps_ty) / 0.003
    }
}
/// `material({ fc, fy, Es })`.
pub fn material(fc: f64, fy: f64, es: f64) -> Mat {
    Mat { fc, fy, es, alpha1: 0.85, beta1: beta1(fc), eps_cu: 0.003 }
}
fn sqrt_fc(fc: f64) -> f64 {
    min(libm::sqrt(fc), 8.3)
}
fn bars_from_json(v: &Value) -> Vec<BarPt> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|b| BarPt {
            y: b.get("y").map(to_number).unwrap_or(0.0),
            z: b.get("z").map(to_number).unwrap_or(0.0),
            a: b.get("A").or_else(|| b.get("a")).map(to_number).unwrap_or(0.0),
        })
        .collect()
}
fn layers_from_json(v: &Value) -> Vec<Layer> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|l| Layer {
            d: l.get("d").map(to_number).unwrap_or(0.0),
            as_: l.get("As").or_else(|| l.get("as")).map(to_number).unwrap_or(0.0),
        })
        .collect()
}
fn section_layers(o: &Value) -> Layers {
    let b = o.get("b").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let h = o.get("h").and_then(Value::as_f64).unwrap_or(f64::NAN);
    if let Some(ls) = o.get("layers").and_then(Value::as_array) {
        return Layers { depth: h, width: b, layers: layers_from_json(&Value::Array(ls.clone())) };
    }
    let axis = o.get("axis").and_then(Value::as_str).unwrap_or("y");
    let sign = o.get("sign").and_then(Value::as_f64).unwrap_or(1.0);
    let bars = bars_from_json(o.get("bars").unwrap_or(&Value::Null));
    layers_for(&bars, b, h, axis, sign)
}
/// `beamFlexure({ b, h, layers | bars, fc, fy, Es, axis, sign })`.
pub fn beam_flexure(o: &Value) -> Value {
    let fc = o.get("fc").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let fy = o.get("fy").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let es = o.get("Es").and_then(Value::as_f64).unwrap_or(ES);
    let m = material(fc, fy, es);
    let l = section_layers(o);
    let Some(c) = neutral_axis_for_p(&l, 0.0, &m) else {
        return json!({ "ok": false, "why": "no-equilibrium" });
    };
    let f = forces_at(&l, c, &m);
    let eps_ty = m.fy / m.es;
    let phi = phi_axial_flexure(f.eps_t, eps_ty, false);
    let tension: Vec<&Layer> = l.layers.iter().filter(|ly| ly.d > f.c).collect();
    let as_: f64 = tension.iter().map(|ly| ly.as_).sum();
    let d = if as_ != 0.0 { tension.iter().map(|ly| ly.as_ * ly.d).sum::<f64>() / as_ } else { f.dt };
    let as_min = max(0.25 * libm::sqrt(fc) / fy, 1.4 / fy) * l.width * d;
    let steel: Vec<Value> = f.steel.iter().map(|s| json!({ "d": s.d, "As": s.as_, "eps": s.eps, "fs": s.fs, "F": s.f })).collect();
    json!({
        "ok": true, "Mn": f.m, "phi": phi, "phiMn": phi * f.m, "c": f.c, "a": f.a, "epsT": f.eps_t, "dt": f.dt,
        "d": d, "epsTy": eps_ty, "As": as_, "AsMin": as_min, "AsMinOk": as_ >= as_min - 1e-9,
        "tensionControlled": f.eps_t >= eps_ty + 0.003 - 1e-12, "ductile": f.eps_t >= 0.004 - 1e-12,
        "steel": steel, "beta1": m.beta1,
        "clauses": ["ACI 318-19 22.2", "ACI 318-19 Table 21.2.2", "ACI 318-19 9.3.3.1", "ACI 318-19 9.6.1.2"]
    })
}
/// `requiredAs({ b, d, fc, fy, Mu, phi })`.
pub fn required_as(o: &Value) -> Value {
    let b = o.get("b").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let d = o.get("d").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let fc = o.get("fc").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let fy = o.get("fy").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let mu = o.get("Mu").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let phi = o.get("phi").and_then(Value::as_f64).unwrap_or(0.9);
    let rn = mu / (phi * b * d * d);
    let disc = 1.0 - 2.0 * rn / (0.85 * fc);
    if disc < 0.0 {
        return Value::Null;
    }
    Value::from(0.85 * fc / fy * (1.0 - libm::sqrt(disc)) * b * d)
}
/// `beamShear({ bw, d, h, fc, fyt, Av, s, Vu, Nu, As, lambda, Ag })`.
pub fn beam_shear(o: &Value) -> Value {
    let bw = o.get("bw").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let d = o.get("d").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let h = o.get("h").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let fc = o.get("fc").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let fyt = o.get("fyt").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let av = o.get("Av").and_then(Value::as_f64).unwrap_or(0.0);
    let s = o.get("s").and_then(Value::as_f64).unwrap_or(0.0);
    let vu = o.get("Vu").and_then(Value::as_f64).unwrap_or(0.0);
    let nu = o.get("Nu").and_then(Value::as_f64).unwrap_or(0.0);
    let as_ = o.get("As").and_then(Value::as_f64).unwrap_or(0.0);
    let lambda = o.get("lambda").and_then(Value::as_f64).unwrap_or(1.0);
    let ag = o.get("Ag").and_then(Value::as_f64).unwrap_or(bw * h);
    let fyt_use = min(fyt, 420.0);
    let rf = sqrt_fc(fc);
    let av_min = if s > 0.0 { max(0.062 * libm::sqrt(fc), 0.35) * bw * s / fyt_use } else { f64::INFINITY };
    let has_min = av > 0.0 && s > 0.0 && av >= av_min - 1e-9;
    let rho = max(as_ / (bw * d), 0.0);
    let axial = min(nu / (6.0 * ag), 0.05 * fc);
    let lam_s = min(1.0, libm::sqrt(2.0 / (1.0 + 0.004 * d)));
    let (vc0, eq) = if has_min {
        let a = (0.17 * lambda * rf + axial) * bw * d;
        let b = (0.66 * lambda * libm::cbrt(rho) * rf + axial) * bw * d;
        (max(a, b), if a >= b { "(a)" } else { "(b)" })
    } else {
        ((0.66 * lam_s * lambda * libm::cbrt(rho) * rf + axial) * bw * d, "(c)")
    };
    let vc = max(0.0, min(vc0, 0.42 * lambda * rf * bw * d));
    let vs = if av > 0.0 && s > 0.0 { av * fyt_use * d / s } else { 0.0 };
    let vn = vc + vs;
    let phi_vn = PHI_SHEAR * vn;
    let vs_max = 0.66 * rf * bw * d;
    let size_ok = vu.abs() <= PHI_SHEAR * (vc + vs_max) + 1e-9;
    let av_min_needed = vu.abs() > PHI_SHEAR * 0.083 * lambda * rf * bw * d;
    let s_max = if vs > 0.33 * rf * bw * d { min(d / 4.0, 300.0) } else { min(d / 2.0, 600.0) };
    json!({
        "Vc": vc, "Vs": vs, "Vn": vn, "phiVn": phi_vn, "eq": eq, "lamS": lam_s, "rho": rho, "AvMin": av_min,
        "hasMin": has_min, "AvMinNeeded": av_min_needed, "AvMinOk": !av_min_needed || has_min,
        "sMax": s_max, "sOk": !(s > 0.0) || s <= s_max + 1e-9, "sizeOk": size_ok, "fytUse": fyt_use,
        "clauses": ["ACI 318-19 22.5.1.1", "ACI 318-19 Table 22.5.5.1", "ACI 318-19 22.5.8.5.3", "ACI 318-19 22.5.1.2", "ACI 318-19 9.6.3.1", "ACI 318-19 9.6.3.4", "ACI 318-19 9.7.6.2.2"]
    })
}
/// `interaction({ b, h, bars, layers, fc, fy, Es, axis, spiral, n })`.
pub fn interaction(o: &Value) -> Value {
    let b = o.get("b").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let h = o.get("h").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let fc = o.get("fc").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let fy = o.get("fy").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let es = o.get("Es").and_then(Value::as_f64).unwrap_or(ES);
    let axis = o.get("axis").and_then(Value::as_str).unwrap_or("y");
    let spiral = o.get("spiral").is_some_and(|v| truthy(Some(v)));
    let n = o.get("n").and_then(Value::as_f64).unwrap_or(120.0);
    let m = material(fc, fy, es);
    let l = if let Some(ls) = o.get("layers").and_then(Value::as_array) {
        Layers { depth: h, width: b, layers: layers_from_json(&Value::Array(ls.clone())) }
    } else {
        layers_for(&bars_from_json(o.get("bars").unwrap_or(&Value::Null)), b, h, axis, 1.0)
    };
    let ast: f64 = l.layers.iter().map(|ly| ly.as_).sum();
    let ag = b * h;
    let po = 0.85 * fc * (ag - ast) + fy * ast;
    let pn_max = (if spiral { 0.85 } else { 0.8 }) * po;
    let lo = if spiral { 0.75 } else { 0.65 };
    let eps_ty = fy / m.es;
    let dt = l.layers.iter().map(|ly| ly.d).fold(f64::NEG_INFINITY, f64::max);
    let mut cs: Vec<f64> = Vec::new();
    let ni = usize::try_from(cc_civil::js::i64_of(n).unwrap_or(0)).unwrap_or(0);
    for k in 0..=ni {
        let c = l.depth * 20.0 * libm::pow(1e-3 / 20.0, (k as f64) / n);
        if !cs.contains(&c) {
            cs.push(c);
        }
    }
    let add_c = |c: f64, cs: &mut Vec<f64>| {
        if !cs.contains(&c) {
            cs.push(c);
        }
    };
    add_c(dt * 0.003 / (0.003 + eps_ty), &mut cs);
    add_c(dt * 0.003 / (0.006 + eps_ty), &mut cs);
    if let Some(c0) = neutral_axis_for_p(&l, 0.0, &m) {
        add_c(c0, &mut cs);
    }
    cs.sort_by(|x, y| y.total_cmp(x));
    let mut pts: Vec<Value> = Vec::new();
    for c in cs {
        let f = forces_at(&l, c, &m);
        let phi = phi_axial_flexure(f.eps_t, eps_ty, spiral);
        pts.push(json!({
            "c": c, "Pn": f.p, "Mn": f.m, "phi": phi,
            "phiPn": min(phi * f.p, lo * pn_max), "phiMn": phi * f.m, "epsT": f.eps_t,
            "capped": phi * f.p > lo * pn_max
        }));
    }
    let pnt = -fy * ast;
    pts.push(json!({ "c": 0, "Pn": pnt, "Mn": 0, "phi": 0.9, "phiPn": 0.9 * pnt, "phiMn": 0, "epsT": Value::Null, "capped": false }));
    json!({
        "points": pts, "Po": po, "PnMax": pn_max, "phiPnMax": lo * pn_max, "Pnt": pnt, "phiPnt": 0.9 * pnt,
        "Ast": ast, "Ag": ag, "axis": axis, "spiral": spiral,
        "clauses": ["ACI 318-19 22.4.2.1", "ACI 318-19 22.4.2.2", "ACI 318-19 22.4.3.1", "ACI 318-19 Table 21.2.2", "ACI 318-19 22.2"]
    })
}
/// `pmRatio(D, Pu, Mu)`: utilisation of (Pu, |Mu|) on the φ diagram (a ray from the origin; ≤ 1 = inside).
pub fn pm_ratio(d: &Value, pu: f64, mu: f64) -> f64 {
    let m_abs = mu.abs();
    let phi_pn_max = d.get("phiPnMax").and_then(Value::as_f64).unwrap_or(0.0);
    let mut poly: Vec<(f64, f64)> = vec![(0.0, phi_pn_max)];
    if let Some(pts) = d.get("points").and_then(Value::as_array) {
        for p in pts {
            poly.push((p.get("phiMn").and_then(Value::as_f64).unwrap_or(0.0), p.get("phiPn").and_then(Value::as_f64).unwrap_or(0.0)));
        }
    }
    let dist = crate::js::hypot(m_abs, pu);
    if dist < 1e-12 {
        return 0.0;
    }
    let ang = crate::js::atan2(pu, m_abs);
    let dx = crate::js::cos(ang);
    let dy = crate::js::sin(ang);
    for k in 0..poly.len().saturating_sub(1) {
        let Some(&(ax, ay)) = poly.get(k) else { continue };
        let Some(&(bx, by)) = poly.get(k + 1) else { continue };
        let (ex, ey) = (bx - ax, by - ay);
        let den = dx * ey - dy * ex;
        if den.abs() < 1e-18 {
            continue;
        }
        let t = (ax * ey - ay * ex) / den;
        let s = (ax * dy - ay * dx) / den;
        if t > 0.0 && (-1e-12..=1.0 + 1e-12).contains(&s) {
            return dist / t;
        }
    }
    f64::INFINITY
}
/// `torsionThreshold({ b, h, fc, lambda })` → φ Tth (N·mm).
pub fn torsion_threshold(o: &Value) -> f64 {
    let b = o.get("b").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let h = o.get("h").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let fc = o.get("fc").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let lambda = o.get("lambda").and_then(Value::as_f64).unwrap_or(1.0);
    let acp = b * h;
    let pcp = 2.0 * (b + h);
    PHI_SHEAR * 0.083 * lambda * sqrt_fc(fc) * acp * acp / pcp
}
/// A diagram's point of interest by c (for callers/tests): its `{c,Pn,Mn,phi,phiPn,phiMn,epsT}`.
pub fn point_at_c(d: &Value, c: f64) -> Option<Value> {
    d.get("points")
        .and_then(Value::as_array)?
        .iter()
        .find(|p| p.get("c").and_then(Value::as_f64).is_some_and(|x| (x - c).abs() < 1e-9))
        .cloned()
}
/// Some JSON fields of a beamFlexure result in a map (a small helper for future UI).
pub fn result_map(v: &Value) -> Option<Map<String, Value>> {
    v.as_object().cloned()
}
/// Keep `round` referenced for parity helpers/UI.
pub fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rc::section::{BarRow, perimeter_bars, rect_bars};
    use serde_json::json;
    fn rel(a: f64, b: f64) -> bool {
        (a - b).abs() / f64::max(b.abs(), 1e-300) < 1e-9
    }
    fn layers_json(l: &[Layer]) -> Value {
        Value::Array(l.iter().map(|x| json!({ "d": x.d, "As": x.as_ })).collect())
    }
    #[test]
    fn beta_phi_beams_and_shear() {
        assert_eq!(beta1(28.0), 0.85);
        assert_eq!(beta1(20.0), 0.85);
        assert!(rel(beta1(35.0), 0.80));
        assert!(rel(beta1(42.0), 0.75));
        assert_eq!(beta1(55.0), 0.65);
        assert_eq!(beta1(70.0), 0.65);
        let ety = 420.0 / 200_000.0;
        assert_eq!(phi_axial_flexure(0.0051, ety, false), 0.9);
        assert_eq!(phi_axial_flexure(0.002, ety, false), 0.65);
        assert!(rel(phi_axial_flexure(ety + 0.0015, ety, false), 0.775));
        assert!(rel(phi_axial_flexure(ety + 0.0015, ety, true), 0.825));
        let o = json!({ "b": 300, "h": 600, "layers": [{ "d": 540, "As": 1500 }], "fc": 28, "fy": 420 });
        let r = beam_flexure(&o);
        let a = 1500.0 * 420.0 / (0.85 * 28.0 * 300.0);
        let c = a / 0.85;
        let mn = 1500.0 * 420.0 * (540.0 - a / 2.0);
        assert!(rel(r["a"].as_f64().unwrap_or(0.0), a));
        assert!(rel(r["c"].as_f64().unwrap_or(0.0), c));
        assert!(rel(r["Mn"].as_f64().unwrap_or(0.0), mn));
        assert!((mn - 312.4059e6).abs() / 312.4059e6 < 1e-6);
        assert_eq!(r["phi"].as_f64(), Some(0.9));
        assert_eq!(r["tensionControlled"], json!(true));
        assert_eq!(r["ductile"], json!(true));
        assert!(rel(r["AsMin"].as_f64().unwrap_or(0.0), 540.0));
        assert_eq!(r["AsMinOk"], json!(true));
        let req = required_as(&json!({ "b": 300, "d": 540, "fc": 28, "fy": 420, "Mu": mn * 0.9 }));
        assert!(rel(req.as_f64().unwrap_or(0.0), 1500.0));
        // three 500 mm² bars at 60 mm cover from rectBars give the same Mn (axis y, sign 1)
        let bars = rect_bars(300.0, 600.0, None, Some(BarRow { n: 3.0, a: 500.0, cover: 60.0 }), None);
        let barsj = Value::Array(bars.iter().map(|b| json!({ "y": b.y, "z": b.z, "A": b.a })).collect());
        let r2 = beam_flexure(&json!({ "b": 300, "h": 600, "bars": barsj, "fc": 28, "fy": 420, "axis": "y", "sign": 1 }));
        assert!(rel(r2["Mn"].as_f64().unwrap_or(0.0), mn));
        let over = beam_flexure(&json!({ "b": 300, "h": 600, "layers": [{ "d": 540, "As": 6000 }], "fc": 28, "fy": 420 }));
        assert_eq!(over["ductile"], json!(false));
        assert_eq!(over["phi"].as_f64(), Some(0.65));
        assert!(over["steel"][0]["fs"].as_f64().unwrap_or(0.0) < 420.0);
        // doubly reinforced
        let dbl = beam_flexure(
            &json!({ "b": 300, "h": 600, "layers": [{ "d": 60, "As": 1000 }, { "d": 540, "As": 3000 }], "fc": 28, "fy": 420 }),
        );
        assert!(rel(dbl["c"].as_f64().unwrap_or(0.0), 151.758) || (dbl["c"].as_f64().unwrap_or(0.0) - 151.758).abs() < 0.05);
        assert_eq!(dbl["phi"].as_f64(), Some(0.9));
        let sh = beam_shear(&json!({ "bw": 300, "d": 540, "h": 600, "fc": 28, "fyt": 420, "Av": 142, "s": 200, "Vu": 200000, "As": 1500 }));
        let vca = 0.17 * libm::sqrt(28.0) * 300.0 * 540.0;
        assert!(rel(sh["AvMin"].as_f64().unwrap_or(0.0), 50.0));
        assert!(rel(sh["Vc"].as_f64().unwrap_or(0.0), vca));
        assert_eq!(sh["eq"], json!("(a)"));
        assert!(rel(sh["Vs"].as_f64().unwrap_or(0.0), 161028.0));
        assert!(rel(sh["phiVn"].as_f64().unwrap_or(0.0), 0.75 * (vca + 161028.0)));
        assert_eq!(sh["sMax"].as_f64(), Some(270.0));
        assert_eq!(sh["sOk"], json!(true));
        assert_eq!(sh["sizeOk"], json!(true));
        assert_eq!(sh["AvMinNeeded"], json!(true));
        let none = beam_shear(&json!({ "bw": 300, "d": 540, "h": 600, "fc": 28, "fyt": 420, "Av": 0, "s": 0, "Vu": 20000, "As": 1500 }));
        let ls = libm::sqrt(2.0 / (1.0 + 0.004 * 540.0));
        assert!(rel(none["lamS"].as_f64().unwrap_or(0.0), ls));
        assert_eq!(none["eq"], json!("(c)"));
        assert_eq!(none["AvMinNeeded"], json!(false));
        let big =
            beam_shear(&json!({ "bw": 300, "d": 540, "h": 600, "fc": 28, "fyt": 420, "Av": 142, "s": 100, "Vu": 900000, "As": 1500 }));
        assert_eq!(big["sizeOk"], json!(false));
        assert_eq!(big["sMax"].as_f64(), Some(135.0));
        let hi = beam_shear(&json!({ "bw": 300, "d": 540, "h": 600, "fc": 100, "fyt": 500, "Av": 142, "s": 200, "As": 1500 }));
        assert!(rel(hi["Vc"].as_f64().unwrap_or(0.0), 0.17 * 8.3 * 162000.0));
        assert_eq!(hi["fytUse"].as_f64(), Some(420.0));
    }
    #[test]
    fn column_interaction_pm_ratio_and_torsion() {
        let bars = perimeter_bars(400.0, 400.0, 60.0, 3.0, 3.0, 510.0);
        assert_eq!(bars.len(), 8);
        let barsj = Value::Array(bars.iter().map(|b| json!({ "y": b.y, "z": b.z, "A": b.a })).collect());
        let d = interaction(&json!({ "b": 400, "h": 400, "bars": barsj, "fc": 28, "fy": 420 }));
        assert!(rel(d["Po"].as_f64().unwrap_or(0.0), 5424496.0));
        assert!(rel(d["phiPnMax"].as_f64().unwrap_or(0.0), 0.65 * 0.8 * 5424496.0));
        let bal = point_at_c(&d, 200.0).unwrap_or(Value::Null);
        assert!(rel(bal["Pn"].as_f64().unwrap_or(0.0), 1581986.0));
        assert!(rel(bal["Mn"].as_f64().unwrap_or(0.0), 360946040.0));
        assert_eq!(bal["phi"].as_f64(), Some(0.65));
        assert!(rel(d["Pnt"].as_f64().unwrap_or(0.0), -420.0 * 4080.0));
        assert!(rel(d["phiPnt"].as_f64().unwrap_or(0.0), 0.9 * d["Pnt"].as_f64().unwrap_or(0.0)));
        let phi_pn = bal["phiPn"].as_f64().unwrap_or(0.0);
        let phi_mn = bal["phiMn"].as_f64().unwrap_or(0.0);
        assert!((pm_ratio(&d, phi_pn, phi_mn) - 1.0).abs() < 1e-9);
        assert!(rel(pm_ratio(&d, phi_pn / 2.0, phi_mn / 2.0), 0.5));
        assert!(rel(pm_ratio(&d, d["phiPnMax"].as_f64().unwrap_or(0.0) * 0.8, 0.0), 0.8));
        let flex = beam_flexure(&json!({ "b": 400, "h": 400, "bars": barsj, "fc": 28, "fy": 420 }));
        let pure = d["points"]
            .as_array()
            .and_then(|a| a.iter().find(|p| p["Pn"].as_f64().unwrap_or(1.0).abs() < 1e-3))
            .cloned()
            .unwrap_or(Value::Null);
        if pure.get("Mn").and_then(Value::as_f64).is_some() {
            assert!(rel(pure["Mn"].as_f64().unwrap_or(0.0), flex["Mn"].as_f64().unwrap_or(0.0)));
        }
        let sp = interaction(&json!({ "b": 400, "h": 400, "bars": barsj, "fc": 28, "fy": 420, "spiral": true }));
        assert!(rel(sp["phiPnMax"].as_f64().unwrap_or(0.0), 0.75 * 0.85 * 5424496.0));
        assert!(rel(
            torsion_threshold(&json!({ "b": 300, "h": 600, "fc": 28 })),
            0.75 * 0.083 * libm::sqrt(28.0) * 180000.0f64.powi(2) / 1800.0
        ));
        let _ = layers_json(&[]);
        let _ = result_map(&d);
        let _ = r3(1.2345);
        let _ = layers_for(&bars, 400.0, 400.0, "y", 1.0);
        let _ = max(1.0, 2.0);
        let _ = truthy(Some(&json!(true)));
    }
}
