//! frame-design-en.js — steel member checks to EN 1993-1-1:2005+A1:2014, rolled I-shapes (0.7 SU.878). Units mm, N,
//! MPa, N·mm. Every function names the clause; the editable National Annex supplies the partial factors.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::manual_clamp,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use crate::js::max;
use serde_json::{Value, json};

pub const EDITION: &str = "EN 1993-1-1:2005+A1:2014";
fn alpha(letter: &str) -> f64 {
    match letter {
        "a0" => 0.13,
        "a" => 0.21,
        "b" => 0.34,
        "c" => 0.49,
        "d" => 0.76,
        _ => 0.21,
    }
}
fn f(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn gamma(na: &Value, k: &str) -> f64 {
    na.get(k).and_then(Value::as_f64).unwrap_or(1.0)
}
/// `props(shape, sec)` → EN section properties (plastic moduli, shear areas, radii).
pub fn props(shape: &Value, sec: &Value) -> Value {
    let (h, b, tw, tf) = (f(shape, "d"), f(shape, "bf"), f(shape, "tw"), f(shape, "tf"));
    let r = shape.get("r").and_then(Value::as_f64).unwrap_or(0.0);
    let hw = h - 2.0 * tf;
    let c = h - 2.0 * tf - 2.0 * r;
    let a = f(sec, "A");
    let af = (1.0 - std::f64::consts::PI / 4.0) * r * r;
    let hc = h - 2.0 * tf;
    let wply = b * tf * (h - tf) + tw * hc * hc / 4.0 + 4.0 * af * (hc / 2.0 - 0.2234 * r);
    let wplz = tf * b * b / 2.0 + hc * tw * tw / 4.0 + 4.0 * af * (tw / 2.0 + 0.2234 * r);
    let ix = f(sec, "Iy");
    let iy = f(sec, "Iz");
    let it = f(sec, "J");
    let wely = ix / (h / 2.0);
    let welz = iy / (b / 2.0);
    let iw = iy * (h - tf) * (h - tf) / 4.0;
    let avz = (a - 2.0 * b * tf + (tw + 2.0 * r) * tf).max(0.0);
    let avy = a - hw * tw;
    json!({
        "h": h, "b": b, "tw": tw, "tf": tf, "r": r, "hw": hw, "c": c, "A": a, "Iy": ix, "Iz": iy, "It": it, "Iw": iw,
        "Wply": wply, "Wplz": wplz, "Wely": wely, "Welz": welz, "Avz": avz, "Avy": avy,
        "iy": (ix / a).sqrt(), "iz": (iy / a).sqrt(), "cf": (b - tw - 2.0 * r) / 2.0, "hb": h / b
    })
}
/// `classify(p, fy)`: Table 5.2 classes for flange/web (bending and compression).
pub fn classify(p: &Value, fy: f64) -> Value {
    let eps = (235.0 / fy).sqrt();
    let cls = |v: f64, a: f64, b: f64, c: f64| -> i64 {
        if v <= a * eps {
            1
        } else if v <= b * eps {
            2
        } else if v <= c * eps {
            3
        } else {
            4
        }
    };
    let flange = cls(f(p, "cf") / f(p, "tf"), 9.0, 10.0, 14.0);
    let web_bend = cls(f(p, "c") / f(p, "tw"), 72.0, 83.0, 124.0);
    let web_comp = cls(f(p, "c") / f(p, "tw"), 33.0, 38.0, 42.0);
    json!({ "flange": flange, "webBend": web_bend, "webComp": web_comp, "bending": flange.max(web_bend), "compression": flange.max(web_comp), "epsilon": eps })
}
/// `tension(p, fy, fu, na, Anet)`: 6.2.3.
pub fn tension(p: &Value, fy: f64, fu: f64, na: &Value, anet: Option<f64>) -> Value {
    let npl = f(p, "A") * fy / gamma(na, "gammaM0");
    let nu = anet.map_or(f64::INFINITY, |a| 0.9 * a * fu / gamma(na, "gammaM2"));
    json!({ "NtRd": npl.min(nu), "clause": if nu < npl { "6.2.3(2)b" } else { "6.2.3(2)a" } })
}
/// `compressionCS(p, fy, na)`: 6.10.
pub fn compression_cs(p: &Value, fy: f64, na: &Value) -> Value {
    json!({ "NcRd": f(p, "A") * fy / gamma(na, "gammaM0") })
}
/// `bendingMajor(p, fy, na, cls)`: 6.13/6.14.
pub fn bending_major(p: &Value, fy: f64, na: &Value, cls: i64) -> Value {
    let w = if cls <= 2 { f(p, "Wply") } else { f(p, "Wely") };
    json!({ "McRd": w * fy / gamma(na, "gammaM0"), "Mpl": f(p, "Wply") * fy / gamma(na, "gammaM0") })
}
/// `bendingMinor(p, fy, na, cls)`.
pub fn bending_minor(p: &Value, fy: f64, na: &Value, cls: i64) -> Value {
    let w = if cls <= 2 { f(p, "Wplz") } else { f(p, "Welz") };
    json!({ "McRd": w * fy / gamma(na, "gammaM0") })
}
/// `shearMajor(p, fy, na)`: 6.2.6 (incl. EN 1993-1-5 web shear buckling when it applies).
pub fn shear_major(p: &Value, fy: f64, na: &Value) -> Value {
    let eta = na.get("eta").and_then(Value::as_f64).unwrap_or(1.2);
    let av = f(p, "Avz").max(eta * f(p, "hw") * f(p, "tw"));
    let eps = (235.0 / fy).sqrt();
    let vpl = av * fy / (3.0f64.sqrt() * gamma(na, "gammaM0"));
    let buckling = f(p, "hw") / f(p, "tw") > 72.0 * eps / eta;
    if !buckling {
        return json!({ "VplRd": vpl, "Av": av, "buckling": false, "VRd": vpl });
    }
    let lam_w = f(p, "hw") / (86.4 * f(p, "tw") * eps);
    let chi_w = if lam_w < 0.83 / eta { eta } else { 0.83 / lam_w };
    let vb = (chi_w * fy * f(p, "hw") * f(p, "tw") / (3.0f64.sqrt() * gamma(na, "gammaM1")))
        .min(eta * fy * f(p, "hw") * f(p, "tw") / (3.0f64.sqrt() * gamma(na, "gammaM1")));
    json!({ "VplRd": vpl, "Av": av, "buckling": true, "lamW": lam_w, "chiW": chi_w, "VbRd": vb, "VRd": vb })
}
/// `shearMinor(p, fy, na)`.
pub fn shear_minor(p: &Value, fy: f64, na: &Value) -> Value {
    json!({ "VplRd": f(p, "Avy") * fy / (3.0f64.sqrt() * gamma(na, "gammaM0")), "Av": f(p, "Avy") })
}
/// `bendingWithShear(p, fy, na, cls, VEd, VplRd)`: 6.2.8.
pub fn bending_with_shear(p: &Value, fy: f64, na: &Value, cls: i64, v_ed: f64, v_pl: f64) -> Value {
    let base = f(&bending_major(p, fy, na, cls), "McRd");
    if v_ed <= 0.5 * v_pl {
        return json!({ "McRd": base, "rho": 0.0 });
    }
    let rho = (2.0 * v_ed / v_pl - 1.0).powi(2);
    let aw = f(p, "hw") * f(p, "tw");
    let w = if cls <= 2 { f(p, "Wply") - rho * aw * aw / (4.0 * f(p, "tw")) } else { f(p, "Wely") };
    json!({ "McRd": base.min(w * fy / gamma(na, "gammaM0")), "rho": rho })
}
/// `momentAxial(p, fy, na, cls, NEd, My, Mz)`: 6.2.9.1.
pub fn moment_axial(p: &Value, fy: f64, na: &Value, cls: i64, n_ed: f64, my: f64, mz: f64) -> Value {
    let npl = f(p, "A") * fy / gamma(na, "gammaM0");
    if cls == 3 {
        let sig = n_ed.abs() / f(p, "A") + my.abs() / f(p, "Wely") + mz.abs() / f(p, "Welz");
        return json!({ "ratio": sig / (fy / gamma(na, "gammaM0")), "eq": "6.42" });
    }
    let n = n_ed.abs() / npl;
    let a = ((f(p, "A") - 2.0 * f(p, "b") * f(p, "tf")) / f(p, "A")).min(0.5);
    let mply = f(p, "Wply") * fy / gamma(na, "gammaM0");
    let mplz = f(p, "Wplz") * fy / gamma(na, "gammaM0");
    let mny = (mply * (1.0 - n) / (1.0 - 0.5 * a)).min(mply);
    let mnz = if n <= a { mplz } else { mplz * (1.0 - ((n - a) / (1.0 - a)).powi(2)) };
    if n >= 1.0 {
        return json!({ "ratio": f64::INFINITY, "eq": "6.41" });
    }
    let beta = (5.0 * n).max(1.0);
    json!({ "ratio": (my.abs() / mny).powi(2) + (mz.abs() / mnz).powf(beta), "eq": "6.41" })
}
/// `chiOf(lam, alpha, lam0)`: 6.49.
pub fn chi_of(lam: f64, a: f64, lam0: f64) -> f64 {
    if lam <= lam0 {
        return 1.0;
    }
    let phi = 0.5 * (1.0 + a * (lam - 0.2) + lam * lam);
    1.0f64.min(1.0 / (phi + (phi * phi - lam * lam).sqrt()))
}
/// `curves(p)`: Table 6.2 buckling curve letters.
pub fn curves(p: &Value) -> Value {
    let hb = f(p, "h") / f(p, "b");
    let t = f(p, "tf");
    if hb > 1.2 {
        if t <= 40.0 {
            json!({ "y": "a", "z": "b" })
        } else if t <= 100.0 {
            json!({ "y": "b", "z": "c" })
        } else {
            json!({ "y": "d", "z": "d" })
        }
    } else if t <= 100.0 {
        json!({ "y": "b", "z": "c" })
    } else {
        json!({ "y": "d", "z": "d" })
    }
}
/// `buckling(p, fy, E, G, Lcy, Lcz, Lt, na)`: 6.3.1.
pub fn buckling(p: &Value, fy: f64, e: f64, g: f64, lcy: f64, lcz: f64, lt: f64, na: &Value) -> Value {
    let cv = curves(p);
    let ncr = |i: f64, l: f64| -> f64 { std::f64::consts::PI * std::f64::consts::PI * e * i / (l * l) };
    let na_val = f(p, "A") * fy;
    let lam_y = (na_val / ncr(f(p, "Iy"), lcy)).sqrt();
    let lam_z = (na_val / ncr(f(p, "Iz"), lcz)).sqrt();
    let i0sq = (f(p, "Iy") + f(p, "Iz")) / f(p, "A");
    let ncr_t = (std::f64::consts::PI * std::f64::consts::PI * e * f(p, "Iw") / (lt * lt) + g * f(p, "It")) / i0sq;
    let lam_t = (na_val / ncr_t).sqrt();
    let cy = cv.get("y").and_then(Value::as_str).unwrap_or("a");
    let cz = cv.get("z").and_then(Value::as_str).unwrap_or("b");
    let chi_y = chi_of(lam_y, alpha(cy), 0.2);
    let chi_z = chi_of(lam_z, alpha(cz), 0.2);
    let chi_t = chi_of(lam_t, alpha(cz), 0.2);
    let list = [("y", chi_y, lam_y), ("z", chi_z, lam_z), ("t", chi_t, lam_t)];
    let mut best = list[0];
    for c in list {
        if c.1 < best.1 {
            best = c;
        }
    }
    json!({
        "NbRd": best.1 * na_val / gamma(na, "gammaM1"), "chi": best.1, "mode": best.0,
        "lamY": lam_y, "lamZ": lam_z, "lamT": lam_t, "chiY": chi_y, "chiZ": chi_z, "chiT": chi_t, "curves": cv
    })
}
/// `ltb(p, fy, E, G, Lb, C1, cls, na)`: 6.3.2.2 general case.
pub fn ltb(p: &Value, fy: f64, e: f64, g: f64, lb: f64, c1: f64, cls: i64, na: &Value) -> Value {
    let w = if cls <= 2 { f(p, "Wply") } else { f(p, "Wely") };
    let mcr = c1 * std::f64::consts::PI * std::f64::consts::PI * e * f(p, "Iz") / (lb * lb)
        * (f(p, "Iw") / f(p, "Iz") + lb * lb * g * f(p, "It") / (std::f64::consts::PI * std::f64::consts::PI * e * f(p, "Iz"))).sqrt();
    let lam = (w * fy / mcr).sqrt();
    let curve = if f(p, "h") / f(p, "b") <= 2.0 { "a" } else { "b" };
    let chi = chi_of(lam, alpha(curve), 0.2);
    json!({ "MbRd": chi * w * fy / gamma(na, "gammaM1"), "chiLT": chi, "lamLT": lam, "Mcr": mcr, "curve": curve })
}
/// `ltbRolled(p, fy, E, G, Lb, C1, cls, na, kcv)`: 6.3.2.3 rolled/equivalent welded.
pub fn ltb_rolled(p: &Value, fy: f64, e: f64, g: f64, lb: f64, c1: f64, cls: i64, na: &Value, kcv: f64) -> Value {
    let gg = ltb(p, fy, e, g, lb, c1, cls, na);
    let w = if cls <= 2 { f(p, "Wply") } else { f(p, "Wely") };
    let lam = gg.get("lamLT").and_then(Value::as_f64).unwrap_or(0.0);
    let curve = if f(p, "h") / f(p, "b") <= 2.0 { "b" } else { "c" };
    let cap = if lam > 0.0 { 1.0 / (lam * lam) } else { f64::INFINITY };
    let lam0 = na.get("lamLT0").and_then(Value::as_f64).unwrap_or(0.4);
    let beta = na.get("beta").and_then(Value::as_f64).unwrap_or(0.75);
    let phi = 0.5 * (1.0 + alpha(curve) * (lam - lam0) + beta * lam * lam);
    let raw = if lam <= lam0 { 1.0 } else { 1.0f64.min(cap).min(1.0 / (phi + (phi * phi - beta * lam * lam).sqrt())) };
    let fv = (1.0 - 0.5 * (1.0 - kcv) * (1.0 - 2.0 * (lam - 0.8) * (lam - 0.8))).min(1.0);
    let chi = 1.0f64.min(cap).min(raw / fv);
    json!({
        "MbRd": chi * w * fy / gamma(na, "gammaM1"), "chiLT": chi, "chiLTraw": raw, "f": fv, "kc": kcv,
        "lamLT": lam, "Mcr": gg.get("Mcr").cloned().unwrap_or(Value::Null), "curve": curve, "method": "rolled"
    })
}
/// `kc(x, M, hasPointLoad)`: Table 6.6.
pub fn kc(x: &[f64], moments: &[f64], has_point_load: bool) -> f64 {
    let n = moments.len().saturating_sub(1);
    if n == 0 {
        return 1.0;
    }
    let (m0, m1) = (moments[0], moments[n]);
    let peak = moments.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    if peak < 1e-9 {
        return 1.0;
    }
    let mut dev: f64 = 0.0;
    for k in 0..=n {
        let lin = m0 + (m1 - m0) * x[k] / x[n];
        dev = dev.max((moments[k] - lin).abs());
    }
    if dev <= 0.02 * peak {
        let (lo, hi) = if m0.abs() <= m1.abs() { (m0, m1) } else { (m1, m0) };
        let psi = if hi == 0.0 { 1.0 } else { (lo / hi).max(-1.0).min(1.0) };
        return 1.0 / (1.33 - 0.33 * psi);
    }
    let mut k_mid = 1usize;
    for k in 2..n {
        if moments[k].abs() > moments[k_mid].abs() {
            k_mid = k;
        }
    }
    let sgn = if moments[k_mid] >= 0.0 { 1.0 } else { -1.0 };
    let held = [m0, m1].into_iter().filter(|m| m * sgn < 0.0 && m.abs() > 0.02 * peak).count();
    if has_point_load {
        [0.86, 0.77, 0.82].get(held).copied().unwrap_or(0.86)
    } else {
        [0.94, 0.90, 0.91].get(held).copied().unwrap_or(0.94)
    }
}
/// `cm(x, M, hasPointLoad)`: equivalent uniform moment factor Cm (Table B.3).
pub fn cm(x: &[f64], moments: &[f64], has_point_load: bool) -> f64 {
    let n = moments.len().saturating_sub(1);
    if n == 0 {
        return 1.0;
    }
    let (m0, m1) = (moments[0], moments[n]);
    let big = m0.abs().max(m1.abs());
    let peak = moments.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    if big < 1e-9 && peak < 1e-9 {
        return 1.0;
    }
    let mut dev: f64 = 0.0;
    for k in 0..=n {
        let lin = m0 + (m1 - m0) * x[k] / x[n];
        dev = dev.max((moments[k] - lin).abs());
    }
    if dev <= 0.02 * peak {
        let (lo, hi) = if m0.abs() <= m1.abs() { (m0, m1) } else { (m1, m0) };
        let psi = if hi == 0.0 { 1.0 } else { lo / hi };
        return (0.6 + 0.4 * psi).max(0.4);
    }
    let ms = moments.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mh = 0.0f64.max(-m0.min(m1));
    let ah = if ms > 1e-9 { (mh / ms).min(1.0) } else { 0.0 };
    if has_point_load { 0.90 + 0.10 * ah } else { 0.95 + 0.05 * ah }
}
/// `interaction(f, R, b, l, cm, cls, na, braced)`: Annex B method 2 (6.61)/(6.62).
pub fn interaction(fv: &Value, r: &Value, b: &Value, l: &Value, cmv: &Value, cls: i64, na: &Value, braced: bool) -> Value {
    let g = |o: &Value, k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let n_ed = g(fv, "NEd");
    let my_ed = g(fv, "My");
    let mz_ed = g(fv, "Mz");
    let nrk = g(r, "NRk");
    let my_rk = g(r, "MyRk");
    let mz_rk = g(r, "MzRk");
    let chi_y = g(b, "chiY");
    let chi_z = g(b, "chiZ");
    let lam_y = g(b, "lamY");
    let lam_z = g(b, "lamZ");
    let chi_lt = g(l, "chiLT");
    let gm1 = gamma(na, "gammaM1");
    let ny = n_ed / (chi_y * nrk / gm1);
    let nz = n_ed / (chi_z * nrk / gm1);
    let (cy, cz, clt) = (g(cmv, "y"), g(cmv, "z"), g(cmv, "LT"));
    let (kyy, kzz, kyz, kzy);
    if cls <= 2 {
        kyy = (cy * (1.0 + (lam_y - 0.2) * ny)).min(cy * (1.0 + 0.8 * ny));
        kzz = (cz * (1.0 + (2.0 * lam_z - 0.6) * nz)).min(cz * (1.0 + 1.4 * nz));
        kyz = 0.6 * kzz;
    } else {
        kyy = (cy * (1.0 + 0.6 * lam_y * ny)).min(cy * (1.0 + 0.6 * ny));
        kzz = (cz * (1.0 + 0.6 * lam_z * nz)).min(cz * (1.0 + 0.6 * nz));
        kyz = kzz;
    }
    if braced {
        kzy = 0.6 * kyy;
    } else if cls <= 2 {
        kzy = (1.0 - 0.1 * lam_z / (clt - 0.25) * nz).max(1.0 - 0.1 / (clt - 0.25) * nz);
    } else {
        kzy = (1.0 - 0.05 * lam_z / (clt - 0.25) * nz).max(1.0 - 0.05 / (clt - 0.25) * nz);
    }
    let my = my_ed / (chi_lt * my_rk / gm1);
    let mz = mz_ed / (mz_rk / gm1);
    json!({
        "r1": n_ed / (chi_y * nrk / gm1) + kyy * my + kyz * mz,
        "r2": n_ed / (chi_z * nrk / gm1) + kzy * my + kzz * mz,
        "kyy": kyy, "kzz": kzz, "kyz": kyz, "kzy": kzy
    })
}
pub fn _keep() -> f64 {
    max(0.0, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_design::clean_steel_na;
    use serde_json::json;
    #[test]
    fn en_member_checks() {
        let shape = json!({ "d": 400.0, "bf": 200.0, "tw": 10.0, "tf": 16.0, "r": 12.0 });
        let sec = json!({ "A": 9000.0, "Iy": 3.2e8, "Iz": 2.1e7, "J": 1.1e6 });
        let na = clean_steel_na(None);
        let p = props(&shape, &sec);
        assert!((p["hw"].as_f64().unwrap_or(0.0) - 368.0).abs() < 1e-9);
        assert!((p["c"].as_f64().unwrap_or(0.0) - 344.0).abs() < 1e-9);
        assert!((p["Wply"].as_f64().unwrap_or(0.0) - 1589772.985598832).abs() < 1e-6);
        assert!((p["Wplz"].as_f64().unwrap_or(0.0) - 330149.4287410683).abs() < 1e-6);
        assert!((p["Iy"].as_f64().unwrap_or(0.0) - 3.2e8).abs() < 1e-6);
        assert!((p["Iw"].as_f64().unwrap_or(0.0) - 774144000000.0).abs() < 1e-3);
        assert!((p["Avz"].as_f64().unwrap_or(0.0) - 3144.0).abs() < 1e-9);
        assert!((p["Avy"].as_f64().unwrap_or(0.0) - 5320.0).abs() < 1e-9);
        let cls = classify(&p, 345.0);
        assert_eq!(cls["flange"].as_f64(), Some(1.0));
        assert_eq!(cls["webBend"].as_f64(), Some(1.0));
        assert_eq!(cls["webComp"].as_f64(), Some(3.0));
        assert!((cls["epsilon"].as_f64().unwrap_or(0.0) - 0.8253238275306579).abs() < 1e-12);
        let t = tension(&p, 345.0, 450.0, &na, None);
        assert_eq!(t["NtRd"].as_f64(), Some(3105000.0));
        assert_eq!(t["clause"], json!("6.2.3(2)a"));
        assert_eq!(compression_cs(&p, 345.0, &na)["NcRd"].as_f64(), Some(3105000.0));
        let bm = bending_major(&p, 345.0, &na, 1);
        assert!((bm["McRd"].as_f64().unwrap_or(0.0) - 548471680.031597).abs() < 1e-3);
        assert!((bending_minor(&p, 345.0, &na, 1)["McRd"].as_f64().unwrap_or(0.0) - 113901552.91566856).abs() < 1e-3);
        let sm = shear_major(&p, 345.0, &na);
        assert!((sm["VplRd"].as_f64().unwrap_or(0.0) - 879604.6821157787).abs() < 1e-6);
        assert_eq!(sm["buckling"], json!(false));
        assert!((shear_minor(&p, 345.0, &na)["VplRd"].as_f64().unwrap_or(0.0) - 1059668.684070639).abs() < 1e-6);
        let bws = bending_with_shear(&p, 345.0, &na, 1, 600000.0, 2000000.0);
        assert_eq!(bws["rho"].as_f64(), Some(0.0));
        let ma = moment_axial(&p, 345.0, &na, 1, 100000.0, 50000000.0, 10000000.0);
        assert!((ma["ratio"].as_f64().unwrap_or(0.0) - 0.09610570049492023).abs() < 1e-12);
        assert_eq!(ma["eq"], json!("6.41"));
        assert!((chi_of(1.0, 0.21, 0.2) - 0.665603059284607).abs() < 1e-12);
        let cv = curves(&p);
        assert_eq!(cv["y"], json!("a"));
        assert_eq!(cv["z"], json!("b"));
        let bk = buckling(&p, 345.0, 200000.0, 77000.0, 4000.0, 4000.0, 4000.0, &na);
        assert!((bk["NbRd"].as_f64().unwrap_or(0.0) - 1671619.4443413576).abs() < 1e-3);
        assert_eq!(bk["mode"], json!("z"));
        assert!((bk["lamY"].as_f64().unwrap_or(0.0) - 0.28044708734869167).abs() < 1e-12);
        assert!((bk["chiY"].as_f64().unwrap_or(0.0) - 0.9820212249116725).abs() < 1e-12);
        assert!((bk["chiT"].as_f64().unwrap_or(0.0) - 0.7195154010254096).abs() < 1e-12);
        let l = ltb(&p, 345.0, 200000.0, 77000.0, 2000.0, 1.5, 1, &na);
        assert!((l["MbRd"].as_f64().unwrap_or(0.0) - 521450927.3971866).abs() < 1e-3);
        assert!((l["lamLT"].as_f64().unwrap_or(0.0) - 0.40775003319673225).abs() < 1e-12);
        let lr = ltb_rolled(&p, 345.0, 200000.0, 77000.0, 2000.0, 1.5, 1, &na, 1.0);
        assert!((lr["MbRd"].as_f64().unwrap_or(0.0) - 546826221.7979401).abs() < 1e-3);
        assert_eq!(lr["curve"], json!("b"));
        assert!((kc(&[0.0, 1000.0, 2000.0], &[0.0, 100.0, -50.0], false) - 0.9).abs() < 1e-12);
        assert!((cm(&[0.0, 1000.0, 2000.0], &[0.0, 100.0, -50.0], false) - 0.975).abs() < 1e-12);
        let i = interaction(
            &json!({ "NEd": 100000.0, "My": 50000000.0, "Mz": 10000000.0 }),
            &json!({ "NRk": 1000000.0, "MyRk": 200000000.0, "MzRk": 50000000.0 }),
            &json!({ "chiY": 0.8, "chiZ": 0.7, "lamY": 1.0, "lamZ": 1.2 }),
            &json!({ "chiLT": 0.9 }),
            &json!({ "y": 1.0, "z": 1.0, "LT": 1.0 }),
            1,
            &na,
            false,
        );
        assert!((i["r1"].as_f64().unwrap_or(0.0) - 0.5745555555555556).abs() < 1e-12);
        assert!((i["r2"].as_f64().unwrap_or(0.0) - 0.6553439153439153).abs() < 1e-12);
        assert!((i["kyy"].as_f64().unwrap_or(0.0) - 1.1).abs() < 1e-12);
        assert!((i["kzy"].as_f64().unwrap_or(0.0) - 0.9809523809523809).abs() < 1e-12);
    }
}
