//! rc-design.js (0.8 SU.1056 step 3): ACI 318-19 reinforced concrete member checks on a solved frame.
//! This slice ports `cleanRc` and `magnifyNonSway`; `checkRcFrame`, its section setup and Bresler/beam/column
//! checks follow once rc-aci318 is ported.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
use serde_json::{Map, Value, json};

fn num(v: Option<&Value>, d: Option<f64>, lo: f64, hi: f64) -> Option<f64> {
    match v {
        Some(Value::Number(x)) => x.as_f64().filter(|x| x.is_finite() && *x >= lo && *x <= hi),
        _ => d,
    }
}
fn dflt(v: Option<&Value>, d: f64, lo: f64, hi: f64) -> f64 {
    num(v, Some(d), lo, hi).unwrap_or(d)
}
/// `cleanRc(x)`: rc settings (code, material, sway/k/betaDns, sections with bars/ties/role/spiral).
pub fn clean_rc(x: Option<&Value>) -> Value {
    let empty = json!({});
    let o = x.filter(|v| v.is_object()).unwrap_or(&empty);
    let code = if o.get("code").and_then(Value::as_str) == Some("aci318") { "aci318" } else { "none" };
    let mut out = Map::new();
    out.insert("code".into(), json!(code));
    out.insert("fc".into(), json!(dflt(o.get("fc"), 28.0, 10.0, 120.0)));
    out.insert("fy".into(), json!(dflt(o.get("fy"), 420.0, 200.0, 700.0)));
    out.insert("fyt".into(), json!(dflt(o.get("fyt"), 420.0, 200.0, 700.0)));
    out.insert("lambda".into(), json!(dflt(o.get("lambda"), 1.0, 0.75, 1.0)));
    out.insert("sway".into(), json!(o.get("sway") != Some(&json!(false))));
    out.insert("k".into(), json!(dflt(o.get("k"), 1.0, 0.5, 5.0)));
    out.insert("betaDns".into(), json!(dflt(o.get("betaDns"), 0.6, 0.0, 1.0)));
    let mut sections = Map::new();
    if let Some(secs) = o.get("sections").and_then(Value::as_object) {
        for (id, s) in secs.iter().take(2000) {
            if !s.is_object() {
                continue;
            }
            let (Some(b), Some(h)) = (num(s.get("b"), None, 50.0, 5000.0), num(s.get("h"), None, 50.0, 5000.0)) else { continue };
            let Some(bars) = s.get("bars").and_then(Value::as_array) else { continue };
            let bars: Vec<Value> = bars
                .iter()
                .take(500)
                .filter_map(|r| {
                    let y = num(r.get("y"), None, -b / 2.0, b / 2.0)?;
                    let z = num(r.get("z"), None, -h / 2.0, h / 2.0)?;
                    let a = num(r.get("A"), None, 1.0, 1e5)?;
                    Some(json!({ "y": y, "z": z, "A": a }))
                })
                .collect();
            if bars.is_empty() {
                continue;
            }
            let role = if matches!(s.get("role").and_then(Value::as_str), Some("beam" | "column")) {
                s.get("role").and_then(Value::as_str).unwrap_or("auto")
            } else {
                "auto"
            };
            let mut sec = Map::new();
            sec.insert("b".into(), json!(b));
            sec.insert("h".into(), json!(h));
            sec.insert("bars".into(), json!(bars));
            sec.insert("role".into(), json!(role));
            sec.insert("spiral".into(), json!(s.get("spiral") == Some(&json!(true))));
            let av = num(s.pointer("/ties/Av"), Some(0.0), 0.0, 1e5).unwrap_or(0.0);
            let sp = num(s.pointer("/ties/s"), Some(0.0), 0.0, 5000.0).unwrap_or(0.0);
            if av > 0.0 && sp > 0.0 {
                sec.insert("ties".into(), json!({ "Av": av, "s": sp }));
            }
            let key: String = id.chars().take(40).collect();
            sections.insert(key, Value::Object(sec));
        }
    }
    out.insert("sections".into(), Value::Object(sections));
    Value::Object(out)
}
/// `magnifyNonSway({ Ms, Pu, dim, Ig, L, rc })` (ACI 318-19 6.6.4.5).
pub fn magnify_non_sway(ms: &[f64], pu: f64, dim: f64, ig: f64, l: f64, rc: &Value) -> Value {
    if ms.is_empty() {
        return json!({ "slender": false, "kLr": 0.0, "limit": 40.0 });
    }
    let m1 = ms[0];
    let m2 = ms[ms.len() - 1];
    let big = if m1.abs() > m2.abs() { m1 } else { m2 };
    let small = if big == m1 { m2 } else { m1 };
    let ratio = if big.abs() > 1e-9 { small / big } else { 1.0 };
    let k = rc.get("k").and_then(Value::as_f64).unwrap_or(1.0);
    let fc = rc.get("fc").and_then(Value::as_f64).unwrap_or(28.0);
    let beta = rc.get("betaDns").and_then(Value::as_f64).unwrap_or(0.6);
    let klr = k * l / (0.3 * dim);
    let limit = (34.0 + 12.0 * ratio).min(40.0);
    if klr <= limit {
        return json!({ "slender": false, "kLr": klr, "limit": limit });
    }
    let ec = 4700.0 * fc.sqrt();
    let ei = 0.4 * ec * ig / (1.0 + beta);
    let pc = std::f64::consts::PI * std::f64::consts::PI * ei / (k * l).powi(2);
    if pu >= 0.75 * pc {
        return json!({ "slender": true, "unstable": true, "Pc": pc, "kLr": klr, "limit": limit });
    }
    let abs_big = big.abs();
    let m2min = pu.max(0.0) * (15.0 + 0.03 * dim);
    let mid = ms[ms.len() / 2];
    let span = abs_big.max(mid.abs()).max(1e-9);
    let transverse = (mid - (m1 + m2) / 2.0).abs() > 0.05 * span;
    let cm = if transverse || abs_big < m2min { 1.0 } else { (0.6 + 0.4 * ratio).max(0.4) };
    let delta = (cm / (1.0 - pu / (0.75 * pc))).max(1.0);
    json!({
        "slender": true, "unstable": false, "delta": delta, "Mc": delta * abs_big.max(m2min), "M2": abs_big,
        "Pc": pc, "Cm": cm, "M2min": m2min, "kLr": klr, "limit": limit
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn rc_cleaning_and_magnification() {
        let x = json!({
            "code": "aci318", "fc": 30, "fy": 420, "fyt": 420, "sway": false,
            "sections": {
                "s1": { "b": 300, "h": 600, "bars": [{ "y": -100, "z": -250, "A": 314 }, { "y": 100, "z": -250, "A": 314 }], "ties": { "Av": 157, "s": 150 }, "role": "beam" },
                "bad": { "b": 10, "h": 600, "bars": [] },
                "s2": { "b": 400, "h": 400, "bars": [{ "y": 0, "z": 0, "A": 500 }], "role": "column", "spiral": true }
            }
        });
        let rc = clean_rc(Some(&x));
        assert_eq!(rc["code"], json!("aci318"));
        assert_eq!(rc["fc"].as_f64(), Some(30.0));
        assert_eq!(rc["sway"], json!(false));
        assert_eq!(rc["sections"].as_object().map_or(0, |o| o.len()), 2);
        let s1 = &rc["sections"]["s1"];
        assert_eq!(s1["b"].as_f64(), Some(300.0));
        assert_eq!(s1["bars"].as_array().map_or(0, Vec::len), 2);
        assert_eq!(s1["bars"][0]["y"].as_f64(), Some(-100.0));
        assert_eq!(s1["ties"]["Av"].as_f64(), Some(157.0));
        assert_eq!(s1["role"], json!("beam"));
        assert_eq!(rc["sections"]["s2"]["spiral"], json!(true));
        let empty = clean_rc(None);
        assert_eq!(empty["code"], json!("none"));
        assert_eq!(empty["fc"].as_f64(), Some(28.0));
        let r = clean_rc(Some(&json!({ "code": "aci318", "fc": 28.0, "k": 1.0, "betaDns": 0.6 })));
        let short = magnify_non_sway(&[1000000.0, 1500000.0, 2000000.0], 200000.0, 600.0, 5.4e9, 10000.0, &r);
        assert_eq!(short["slender"], json!(true));
        assert_eq!(short["unstable"], json!(false));
        assert!((short["delta"].as_f64().unwrap_or(0.0) - 1.0875174333262119).abs() < 1e-12);
        assert!((short["Mc"].as_f64().unwrap_or(0.0) - 7177615.0599529985).abs() < 1e-6);
        assert!((short["Pc"].as_f64().unwrap_or(0.0) - 3313678.633673233).abs() < 1e-6);
        assert!((short["M2min"].as_f64().unwrap_or(0.0) - 6600000.0).abs() < 1e-6);
        assert_eq!(short["Cm"].as_f64(), Some(1.0));
        let unstable = magnify_non_sway(&[1000000.0, 1500000.0, 2000000.0], 9000000.0, 600.0, 5.4e9, 10000.0, &r);
        assert_eq!(unstable["slender"], json!(true));
        assert_eq!(unstable["unstable"], json!(true));
        let stubby = magnify_non_sway(&[1000000.0, 1500000.0, 2000000.0], 200000.0, 600.0, 5.4e9, 4000.0, &r);
        assert_eq!(stubby["slender"], json!(false));
        assert!((stubby["kLr"].as_f64().unwrap_or(0.0) - 22.22222222222222).abs() < 1e-12);
    }
}
