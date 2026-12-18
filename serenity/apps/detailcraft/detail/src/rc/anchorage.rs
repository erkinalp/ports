//! rc/anchorage.js — development (anchorage) lengths and lap splice lengths of deformed bars, by the clause they come
//! from (cc-rc, 0.9 RC.1). No DOM, no words: every result carries `clause` and `terms` for the app to print.
//! Millimetres and MPa. Results are for checking by an engineer.

use crate::js::{max, min, round};
use serde_json::{Value, json};

pub const ACI: &str = "ACI 318-19";
pub const EC2: &str = "EN 1992-1-1";
fn r1(v: f64) -> f64 {
    round(v * 10.0) / 10.0
}
fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0
}
fn opt(o: &Value, k: &str, d: f64) -> f64 {
    o.get(k).and_then(Value::as_f64).unwrap_or(d)
}
fn flag(o: &Value, k: &str) -> bool {
    o.get(k).is_some_and(|v| crate::js::truthy(Some(v)))
}
fn code_of(o: &Value) -> &str {
    o.get("code").and_then(Value::as_str).unwrap_or("aci")
}
/// `psiG(fy)` (ACI 318-19 25.4.2.5).
pub fn psi_g(fy: f64) -> f64 {
    if fy <= 420.0 + 1e-9 {
        1.0
    } else if fy <= 550.0 + 1e-9 {
        1.15
    } else {
        1.3
    }
}
/// `psiE(coating, db, cover, clear)` (ACI 318-19 25.4.2.5).
pub fn psi_e(coating: &str, db: f64, cover: f64, clear: f64) -> f64 {
    if coating != "epoxy" {
        return 1.0;
    }
    if cover < 3.0 * db || clear < 6.0 * db { 1.5 } else { 1.2 }
}
fn sqrt_fc(fc: f64) -> f64 {
    min(libm::sqrt(fc), 8.3)
}
/// EN 1992-1-1 Table 3.1 `fctm` (MPa).
pub fn fctm(fck: f64) -> f64 {
    if fck <= 50.0 { 0.30 * libm::pow(fck, 2.0 / 3.0) } else { 2.12 * libm::log(1.0 + (fck + 8.0) / 10.0) }
}
/// EN 1992-1-1 8.4.2 (2) `fbd` (MPa).
pub fn fbd(db: f64, o: &Value) -> Value {
    let eta1 = if flag(o, "top") { 0.7 } else { 1.0 };
    let eta2 = if db <= 32.0 { 1.0 } else { (132.0 - db) / 100.0 };
    let fctk = 0.7 * fctm(min(opt(o, "fc", 28.0), 60.0));
    let fctd = opt(o, "alphaCt", 1.0) * fctk / opt(o, "gammaC", 1.5);
    json!({ "value": 2.25 * eta1 * eta2 * fctd, "eta1": eta1, "eta2": eta2, "fctd": fctd, "fctk": fctk })
}
/// EN 1992-1-1 8.4.3 (8.3) `lb,rqd` (mm), with σsd = stress·fyk/γs.
pub fn lb_rqd(db: f64, o: &Value) -> Value {
    let f = fbd(db, o);
    let fv = f.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let sigma = opt(o, "stress", 1.0) * opt(o, "fy", 420.0) / opt(o, "gammaS", 1.15);
    json!({ "value": db / 4.0 * sigma / fv, "sigma": sigma, "fbd": f })
}
fn cd_of(_db: f64, o: &Value) -> f64 {
    let clear = opt(o, "clear", f64::INFINITY);
    let cover = opt(o, "cover", f64::INFINITY);
    max(0.0, min(clear / 2.0, cover))
}
fn alpha2(db: f64, o: &Value) -> f64 {
    if flag(o, "compression") { 1.0 } else { (1.0 - 0.15 * (min(cd_of(db, o), 1e6) - db) / db).clamp(0.7, 1.0) }
}
/// Development (anchorage) length of a straight bar (mm).
pub fn develop(db: f64, oin: &Value) -> Value {
    let code = code_of(oin);
    if code == "ec2" {
        let lb = lb_rqd(db, oin);
        let lbv = lb.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let comp = flag(oin, "compression");
        let a1 = if flag(oin, "hooked") && !comp && cd_of(db, oin) > 3.0 * db { 0.7 } else { 1.0 };
        let a2 = alpha2(db, oin);
        let prod = max(a2, 0.7);
        let min_v = if comp { max(max(0.6 * lbv, 10.0 * db), 100.0) } else { max(max(0.3 * lbv, 10.0 * db), 100.0) };
        let value = max(a1 * prod * lbv, min_v);
        let f = lb.get("fbd").cloned().unwrap_or(Value::Null);
        return json!({
            "value": value, "clause": format!("{EC2} 8.4.4 (8.4)"), "method": if comp { "ec2-comp" } else { "ec2" },
            "min": r1(min_v),
            "terms": {
                "lb,rqd": r1(lbv), "fbd": r3(f.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN)),
                "η1": f.get("eta1").cloned().unwrap_or(Value::Null), "η2": r3(f.get("eta2").and_then(Value::as_f64).unwrap_or(f64::NAN)),
                "fctd": r3(f.get("fctd").and_then(Value::as_f64).unwrap_or(f64::NAN)),
                "σsd": r1(lb.get("sigma").and_then(Value::as_f64).unwrap_or(f64::NAN)),
                "α1": a1, "α2": r3(a2), "α3": 1, "α4": 1, "α5": 1
            }
        });
    }
    let sq = sqrt_fc(opt(oin, "fc", 28.0));
    let lam = if opt(oin, "lambda", 1.0) == 0.0 { 1.0 } else { opt(oin, "lambda", 1.0) };
    let fy = opt(oin, "fy", 420.0);
    if flag(oin, "compression") {
        let psi_r = 1.0;
        let a = 0.24 * fy * psi_r / (lam * sq) * db;
        let b = 0.043 * fy * psi_r * db;
        return json!({
            "value": max(max(a, b), 200.0), "clause": format!("{ACI} 25.4.9.2"), "method": "aci-comp", "min": 200,
            "terms": { "ψr": psi_r, "λ": lam, "√fc": r3(sq) }
        });
    }
    let coating = oin.get("coating").and_then(Value::as_str).unwrap_or("none");
    let pe = psi_e(coating, db, opt(oin, "cover", f64::INFINITY), opt(oin, "clear", f64::INFINITY));
    let pt = if flag(oin, "top") { 1.3 } else { 1.0 };
    let pg = psi_g(fy);
    let pte = min(pt * pe, 1.7);
    let small = db <= 19.1 + 1e-6;
    let clear = opt(oin, "clear", 0.0);
    let cover = opt(oin, "cover", 0.0);
    let easy = clear >= db - 1e-6 && cover >= db - 1e-6 && (flag(oin, "confined") || clear >= 2.0 * db - 1e-6);
    let k = if easy {
        if small { 2.1 } else { 1.7 }
    } else if small {
        1.4
    } else {
        1.1
    };
    let raw = fy * pte * pg / (k * lam * sq) * db;
    json!({
        "value": max(raw, 300.0), "raw": raw, "clause": format!("{ACI} 25.4.2.3"), "method": "aci", "min": 300,
        "terms": { "ψt": pt, "ψe": pe, "ψt·ψe": r3(pte), "ψg": pg, "λ": lam, "√fc": r3(sq), "k": k, "row": if easy { "spacing ≥ db" } else { "other" } }
    })
}
/// Development of a standard hook in tension (ACI 318-19 25.4.3.1), mm.
pub fn hook_develop(db: f64, oin: &Value) -> Value {
    if code_of(oin) == "ec2" {
        let mut o = oin.clone();
        if let Some(m) = o.as_object_mut() {
            m.insert("hooked".into(), json!(true));
        }
        let mut d = develop(db, &o);
        if let Some(m) = d.as_object_mut() {
            m.insert("clause".into(), json!(format!("{EC2} 8.4.4 (8.4), Table 8.2 α1")));
        }
        return d;
    }
    let sq = sqrt_fc(opt(oin, "fc", 28.0));
    let lam = if opt(oin, "lambda", 1.0) == 0.0 { 1.0 } else { opt(oin, "lambda", 1.0) };
    let coating = oin.get("coating").and_then(Value::as_str).unwrap_or("none");
    let pe = if coating == "epoxy" { 1.2 } else { 1.0 };
    let pr = if flag(oin, "confinedHook") { 1.0 } else { 1.6 };
    let po = if flag(oin, "inCore") { 1.0 } else { 1.25 };
    let fc = opt(oin, "fc", 28.0);
    let pc = if fc < 40.0 { fc / 105.0 + 0.6 } else { 1.0 };
    let fy = opt(oin, "fy", 420.0);
    let a = fy * pe * pr * po * pc / (23.0 * lam * sq) * libm::pow(db, 1.5);
    let min_v = max(8.0 * db, 150.0);
    json!({
        "value": max(a, min_v), "clause": format!("{ACI} 25.4.3.1"), "min": r1(min_v),
        "terms": { "ψe": pe, "ψr": pr, "ψo": po, "ψc": r3(pc), "λ": lam, "√fc": r3(sq) }
    })
}
/// Lap splice length (mm). Tension unless `o.compression`.
pub fn lap(db: f64, oin: &Value) -> Value {
    let code = code_of(oin);
    if code == "ec2" {
        let lb = lb_rqd(db, oin);
        let lbv = lb.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let f = lb.get("fbd").cloned().unwrap_or(Value::Null);
        let a2 = alpha2(db, oin);
        let prod = max(a2, 0.7);
        let lap_pct = opt(oin, "lapPct", 100.0);
        let a6 = libm::sqrt(max(lap_pct, 0.0) / 25.0).clamp(1.0, 1.5);
        let min_v = max(max(0.3 * a6 * lbv, 15.0 * db), 200.0);
        let value = max(prod * a6 * lbv, min_v);
        return json!({
            "value": value, "clause": format!("{EC2} 8.7.3 (8.10)"), "min": r1(min_v),
            "terms": {
                "lb,rqd": r1(lbv), "fbd": r3(f.get("value").and_then(Value::as_f64).unwrap_or(f64::NAN)),
                "η1": f.get("eta1").cloned().unwrap_or(Value::Null),
                "α1": 1, "α2": r3(a2), "α3": 1, "α5": 1, "α6": r3(a6), "ρ1 %": lap_pct
            }
        });
    }
    let no_lap = db > 36.0;
    let fy = opt(oin, "fy", 420.0);
    let fc = opt(oin, "fc", 28.0);
    if flag(oin, "compression") {
        let mut v = if fy <= 420.0 { 0.071 * fy * db } else { (0.13 * fy - 24.0) * db };
        v = max(v, 300.0);
        if fc < 21.0 {
            v *= 4.0 / 3.0;
        }
        return json!({
            "value": v, "clause": format!("{ACI} 25.5.5.1"), "min": 300, "noLap": no_lap,
            "terms": { "fy": fy, "f'c < 21": if fc < 21.0 { "yes" } else { "no" } }
        });
    }
    let mut o = oin.clone();
    if let Some(m) = o.as_object_mut() {
        m.insert("compression".into(), json!(false));
    }
    let d = develop(db, &o);
    let class = oin.get("lapClass").and_then(Value::as_str).unwrap_or("B");
    let f = if class == "A" { 1.0 } else { 1.3 };
    let raw = d.get("raw").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let mut terms = d.get("terms").cloned().unwrap_or(json!({}));
    if let Some(m) = terms.as_object_mut() {
        m.insert("ld".into(), json!(r1(raw)));
        m.insert("class".into(), json!(if class == "A" { "A" } else { "B" }));
        m.insert("factor".into(), json!(f));
    }
    json!({
        "value": max(f * raw, 300.0), "clause": format!("{ACI} 25.5.2.1"),
        "cls": if class == "A" { "A" } else { "B" }, "min": 300, "noLap": no_lap, "terms": terms
    })
}
/// Rounds a length up to the next 25 mm (what a detail would carry).
pub fn round_up(v: f64, step: f64) -> f64 {
    (v / step - 1e-9).ceil() * step
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }
    #[test]
    fn development_hooks_and_laps() {
        let db = 19.05;
        let r = develop(db, &json!({ "code": "aci", "fc": 28, "fy": 420 }));
        assert!(near(r["value"].as_f64().unwrap_or(0.0), 1080.033481623867, 1e-6));
        assert_eq!(r["clause"], json!("ACI 318-19 25.4.2.3"));
        assert_eq!(r["terms"]["k"].as_f64(), Some(1.4));
        let rc = develop(db, &json!({ "code": "aci", "fc": 28, "fy": 420, "compression": true }));
        assert!(near(rc["value"].as_f64().unwrap_or(0.0), 362.89124982561924, 1e-6));
        let rt = develop(db, &json!({ "code": "aci", "fc": 28, "fy": 420, "top": true, "cover": 40, "clear": 60 }));
        assert!(near(rt["value"].as_f64().unwrap_or(0.0), 936.0290174073511, 1e-6));
        assert_eq!(rt["terms"]["k"].as_f64(), Some(2.1));
        let re = develop(db, &json!({ "code": "aci", "fc": 28, "fy": 420, "coating": "epoxy", "cover": 40, "clear": 60 }));
        assert!(near(re["value"].as_f64().unwrap_or(0.0), 1080.0334816238667, 1e-6));
        let rf = develop(db, &json!({ "code": "aci", "fc": 28, "fy": 420, "confined": true, "cover": 60, "clear": 60 }));
        assert!(near(rf["value"].as_f64().unwrap_or(0.0), 720.0223210825777, 1e-6));
        let ec = develop(db, &json!({ "code": "ec2", "fc": 28, "fy": 420 }));
        assert!(near(ec["value"].as_f64().unwrap_or(0.0), 419.1813037263144, 1e-6));
        assert_eq!(ec["method"], json!("ec2"));
        let ecc = develop(db, &json!({ "code": "ec2", "fc": 28, "fy": 420, "compression": true }));
        assert!(near(ecc["value"].as_f64().unwrap_or(0.0), 598.8304338947349, 1e-6));
        let ect = develop(db, &json!({ "code": "ec2", "fc": 28, "fy": 420, "top": true, "cover": 40, "clear": 60 }));
        assert!(near(ect["value"].as_f64().unwrap_or(0.0), 781.7128442461642, 1e-6));
        let hook = hook_develop(db, &json!({ "fc": 28, "fy": 420 }));
        assert!(near(hook["value"].as_f64().unwrap_or(0.0), 497.35558325288423, 1e-6));
        let lp = lap(db, &json!({ "fc": 28, "fy": 420, "lapClass": "B" }));
        assert!(near(lp["value"].as_f64().unwrap_or(0.0), 1404.043526111027, 1e-6));
        assert_eq!(lp["cls"], json!("B"));
        let le = lap(db, &json!({ "code": "ec2", "fc": 28, "fy": 500, "lapPct": 50 }));
        assert!(near(le["value"].as_f64().unwrap_or(0.0), 705.7284343130827, 1e-6));
        assert_eq!(round_up(123.0, 25.0), 125.0);
        assert_eq!(psi_g(420.0), 1.0);
        assert_eq!(psi_g(550.0), 1.15);
        assert_eq!(psi_g(690.0), 1.3);
        assert_eq!(psi_e("epoxy", 20.0, 10.0, 100.0), 1.5);
        assert_eq!(psi_e("none", 20.0, 10.0, 100.0), 1.0);
        assert!((fctm(28.0) - 0.30 * libm::pow(28.0, 2.0 / 3.0)).abs() < 1e-9);
        let _ = fbd(db, &json!({}));
        let _ = lb_rqd(db, &json!({}));
        let _ = max(1.0, 2.0);
    }
}
