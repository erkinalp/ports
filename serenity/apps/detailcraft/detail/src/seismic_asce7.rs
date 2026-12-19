//! frame/seismic-asce7.js — the seismic design values of ASCE 7 that come before the equivalent lateral force:
//! site coefficients Fa and Fv (ASCE 7-16 Tables 11.4-1/2, classes A to D), SMS/SM1/SDS/SD1, systems, and the USGS
//! design-maps lookup (0.9 SU.1056b). DOM-free, imports nothing. An aid, not a code check.

use serde_json::{Map, Value, json};

pub const EDITIONS: [&str; 2] = ["7-16", "7-22"];
const SS_COLS: [f64; 6] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5];
const S1_COLS: [f64; 6] = [0.1, 0.2, 0.3, 0.4, 0.5, 0.6];
const FA: [[f64; 6]; 4] =
    [[0.8, 0.8, 0.8, 0.8, 0.8, 0.8], [0.9, 0.9, 0.9, 0.9, 0.9, 0.9], [1.3, 1.3, 1.2, 1.2, 1.2, 1.2], [1.6, 1.4, 1.2, 1.1, 1.0, 1.0]];
const FV: [[f64; 6]; 4] =
    [[0.8, 0.8, 0.8, 0.8, 0.8, 0.8], [0.8, 0.8, 0.8, 0.8, 0.8, 0.8], [1.5, 1.5, 1.5, 1.5, 1.5, 1.4], [2.4, 2.2, 2.0, 1.9, 1.8, 1.7]];
fn class_idx(c: &str) -> Option<usize> {
    match c {
        "A" => Some(0),
        "B" => Some(1),
        "C" => Some(2),
        "D" => Some(3),
        _ => None,
    }
}
fn lerp(cols: &[f64], row: &[f64], x: f64) -> f64 {
    let first = cols.first().copied().unwrap_or(0.0);
    let last = cols.last().copied().unwrap_or(0.0);
    if x <= first {
        return row.first().copied().unwrap_or(f64::NAN);
    }
    if x >= last {
        return row.last().copied().unwrap_or(f64::NAN);
    }
    for k in 1..cols.len() {
        let ck = cols.get(k).copied().unwrap_or(last);
        if x <= ck {
            let a = cols.get(k - 1).copied().unwrap_or(first);
            let ra = row.get(k - 1).copied().unwrap_or(f64::NAN);
            let rb = row.get(k).copied().unwrap_or(f64::NAN);
            return ra + (rb - ra) * (x - a) / (ck - a);
        }
    }
    row.last().copied().unwrap_or(f64::NAN)
}
/// `faOf(Ss, siteClass)`.
pub fn fa_of(ss: f64, site_class: &str) -> Result<f64, String> {
    let i = class_idx(site_class).ok_or_else(|| format!("site class {site_class}"))?;
    let row = FA.get(i).copied().unwrap_or([0.0; 6]);
    Ok(lerp(&SS_COLS, &row, ss))
}
/// `fvOf(S1, siteClass)`.
pub fn fv_of(s1: f64, site_class: &str) -> Result<f64, String> {
    let i = class_idx(site_class).ok_or_else(|| format!("site class {site_class}"))?;
    let row = FV.get(i).copied().unwrap_or([0.0; 6]);
    Ok(lerp(&S1_COLS, &row, s1))
}
/// `designValues(p)`.
pub fn design_values(p: &Value) -> Value {
    let edition = p.get("edition").and_then(Value::as_str).unwrap_or("7-16");
    if edition == "7-22" {
        let sms = p.get("SMS").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let sm1 = p.get("SM1").and_then(Value::as_f64).unwrap_or(f64::NAN);
        if !(sms > 0.0) || !(sm1 >= 0.0) {
            return json!({ "error": "values" });
        }
        return json!({ "SMS": sms, "SM1": sm1, "SDS": 2.0 / 3.0 * sms, "SD1": 2.0 / 3.0 * sm1, "warnings": [] });
    }
    let ss = p.get("Ss").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let s1 = p.get("S1").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let site_class = p.get("siteClass").and_then(Value::as_str).unwrap_or("D");
    if class_idx(site_class).is_none() {
        return json!({ "error": "site-class" });
    }
    if !(ss >= 0.0) || !(s1 >= 0.0) {
        return json!({ "error": "values" });
    }
    let mut warnings: Vec<Value> = Vec::new();
    let fa = fa_of(ss, site_class).unwrap_or(f64::NAN);
    let fv = fv_of(s1, site_class).unwrap_or(f64::NAN);
    let sms = fa * ss;
    let mut sm1 = fv * s1;
    if site_class == "D" && s1 >= 0.2 {
        if !p.get("d1exception").is_some_and(|v| crate::js::truthy(Some(v))) {
            return json!({ "error": "site-specific", "Fa": fa, "Fv": fv, "SMS": sms });
        }
        sm1 *= 1.5;
        warnings.push(json!({ "code": "d-exception" }));
    }
    json!({
        "Fa": fa, "Fv": fv, "SMS": sms, "SM1": sm1,
        "SDS": 2.0 / 3.0 * sms, "SD1": 2.0 / 3.0 * sm1, "warnings": warnings
    })
}
/// `SYSTEMS` (Table 12.2-1 rows with two sources for R, Ω0, Cd).
pub fn systems() -> Vec<Value> {
    vec![
        json!({ "id": "steel-smf", "label": "Steel special moment frame", "period": "steel-mf", "R": 8, "Omega0": 3, "Cd": 5.5, "edition": "7-16" }),
        json!({ "id": "steel-omf", "label": "Steel ordinary moment frame", "period": "steel-mf", "R": 3.5, "Omega0": 3, "Cd": 3, "edition": "7-16" }),
        json!({ "id": "steel-scbf", "label": "Steel special concentrically braced frame (building frame)", "period": "other", "R": 6, "Omega0": 2, "Cd": 5, "edition": "7-16" }),
        json!({ "id": "steel-ocbf", "label": "Steel ordinary concentrically braced frame", "period": "other", "R": 3.25, "Omega0": 2, "Cd": 3.25, "edition": "7-16" }),
        json!({ "id": "steel-nd", "label": "Steel systems not specifically detailed for seismic", "period": "other", "R": 3, "Omega0": 3, "Cd": 3, "edition": "7-16" }),
        json!({ "id": "rc-smf", "label": "Reinforced concrete special moment frame", "period": "concrete-mf", "R": 8, "Omega0": 3, "Cd": 5.5, "edition": "7-16" }),
        json!({ "id": "rc-coupled-walls", "label": "Ductile coupled reinforced concrete walls", "period": "other", "R": 8, "Omega0": 2.5, "Cd": 8, "edition": "7-22" }),
    ]
}
/// `systemById(id)`.
pub fn system_by_id(id: &str) -> Option<Value> {
    systems().into_iter().find(|s| s.get("id").and_then(Value::as_str) == Some(id))
}
/// `IE` (Ie for II and IV only; I and III have one source: type them).
pub fn ie() -> Value {
    json!({ "II": 1.0, "IV": 1.5 })
}
fn form_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'*' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
/// `usgsUrl({ edition, latitude, longitude, riskCategory, siteClass, title })`.
pub fn usgs_url(p: &Value) -> String {
    let edition = p.get("edition").and_then(Value::as_str).unwrap_or("7-16");
    let lat = crate::js::to_js_string(p.get("latitude").unwrap_or(&Value::Null));
    let lon = crate::js::to_js_string(p.get("longitude").unwrap_or(&Value::Null));
    let risk = p.get("riskCategory").and_then(Value::as_str).unwrap_or("II");
    let class = p.get("siteClass").and_then(Value::as_str).unwrap_or("D");
    let title = p.get("title").and_then(Value::as_str).unwrap_or("CadCraft");
    let q = format!(
        "latitude={}&longitude={}&riskCategory={}&siteClass={}&title={}",
        form_encode(&lat),
        form_encode(&lon),
        form_encode(risk),
        form_encode(class),
        form_encode(title)
    );
    format!("https://earthquake.usgs.gov/ws/building-codes/asce7-{}/calculate?{q}", if edition == "7-22" { "22" } else { "16" })
}
/// `parseUsgs(json)`.
pub fn parse_usgs(json: &Value) -> Value {
    let Some(d) = json.pointer("/response/data").filter(|v| v.is_object()) else {
        return json!({ "error": "usgs" });
    };
    let num = |k: &str| -> Value {
        match d.get(k) {
            Some(Value::Number(n)) if n.as_f64().is_some_and(f64::is_finite) => Value::from(n.as_f64().unwrap_or(0.0)),
            _ => Value::Null,
        }
    };
    let mut m = Map::new();
    for (k, key) in [("Ss", "ss"), ("S1", "s1"), ("SMS", "sms"), ("SM1", "sm1"), ("SDS", "sds"), ("SD1", "sd1"), ("TL", "tl")] {
        m.insert(k.into(), num(key));
    }
    let mp = d.get("multiPeriodDesignSpectrum");
    let periods = mp.and_then(|v| v.get("periods")).and_then(Value::as_array);
    let ords = mp.and_then(|v| v.get("ordinates")).and_then(Value::as_array);
    if let (Some(p), Some(o)) = (periods, ords)
        && p.len() == o.len()
        && p.iter().all(|v| v.as_f64().is_some_and(f64::is_finite))
        && o.iter().all(|v| v.as_f64().is_some_and(f64::is_finite))
    {
        m.insert("periods".into(), Value::Array(p.clone()));
        m.insert("ordinates".into(), Value::Array(o.clone()));
    }
    if m.get("Ss") == Some(&Value::Null) || m.get("S1") == Some(&Value::Null) {
        return json!({ "error": "usgs" });
    }
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn rel(a: f64, b: f64) -> bool {
        (a - b).abs() / f64::max(b.abs(), 1e-300) < 1e-9
    }
    #[test]
    fn site_values_systems_and_usgs() {
        assert!(rel(fa_of(0.52, "D").unwrap_or(0.0), 1.384));
        assert!(rel(fv_of(0.232, "D").unwrap_or(0.0), 2.136));
        let v = design_values(&json!({ "edition": "7-16", "Ss": 0.52, "S1": 0.232, "siteClass": "D", "d1exception": true }));
        assert!((v["SMS"].as_f64().unwrap_or(0.0) - 0.72).abs() < 0.001);
        assert!((v["SM1"].as_f64().unwrap_or(0.0) - 0.743).abs() < 0.001);
        assert!((v["SDS"].as_f64().unwrap_or(0.0) - 0.48).abs() < 0.001);
        assert!((v["SD1"].as_f64().unwrap_or(0.0) - 0.496).abs() < 0.001);
        assert_eq!(
            design_values(&json!({ "edition": "7-16", "Ss": 0.52, "S1": 0.232, "siteClass": "D" }))["error"],
            json!("site-specific")
        );
        let c = design_values(&json!({ "edition": "7-16", "Ss": 0.3, "S1": 0.1, "siteClass": "C" }));
        assert!((c["Fa"].as_f64().unwrap_or(0.0) - 1.3).abs() < 1e-12);
        assert!((c["Fv"].as_f64().unwrap_or(0.0) - 1.5).abs() < 1e-12);
        assert_eq!(fa_of(0.1, "D").unwrap_or(0.0), 1.6);
        assert_eq!(fa_of(2.0, "D").unwrap_or(0.0), 1.0);
        assert_eq!(fv_of(0.9, "D").unwrap_or(0.0), 1.7);
        assert_eq!(fa_of(1.0, "D").unwrap_or(0.0), 1.1);
        assert_eq!(design_values(&json!({ "edition": "7-16", "Ss": 1, "S1": 0.1, "siteClass": "E" }))["error"], json!("site-class"));
        let v22 = design_values(&json!({ "edition": "7-22", "SMS": 2.17, "SM1": 1.69 }));
        assert!((v22["SDS"].as_f64().unwrap_or(0.0) - 1.45).abs() < 0.005);
        assert!((v22["SD1"].as_f64().unwrap_or(0.0) - 1.13).abs() < 0.005);
        assert!(v22.get("Fa").is_none());
        assert_eq!(system_by_id("steel-smf").and_then(|s| s.get("R").and_then(Value::as_f64)), Some(8.0));
        assert_eq!(system_by_id("steel-ocbf").and_then(|s| s.get("Cd").and_then(Value::as_f64)), Some(3.25));
        assert_eq!(system_by_id("rc-smf").and_then(|s| s.get("Omega0").and_then(Value::as_f64)), Some(3.0));
        assert_eq!(ie()["II"].as_f64(), Some(1.0));
        assert_eq!(ie()["IV"].as_f64(), Some(1.5));
        assert!(ie().get("I").is_none());
        let url = usgs_url(
            &json!({ "edition": "7-22", "latitude": 34, "longitude": -118, "riskCategory": "II", "siteClass": "D", "title": "x" }),
        );
        assert_eq!(
            url,
            "https://earthquake.usgs.gov/ws/building-codes/asce7-22/calculate?latitude=34&longitude=-118&riskCategory=II&siteClass=D&title=x"
        );
        assert!(usgs_url(&json!({ "latitude": 1, "longitude": 2 })).contains("/asce7-16/"));
        let pu = parse_usgs(&json!({ "response": { "data": {
            "ss": 2.15, "s1": 0.75, "sms": 2.17, "sm1": 1.69, "sds": 1.45, "sd1": 1.13, "tl": 8,
            "multiPeriodDesignSpectrum": { "periods": [0, 0.2, 1], "ordinates": [0.5, 1.45, 1.13] }
        } } }));
        assert_eq!(pu["Ss"].as_f64(), Some(2.15));
        assert_eq!(pu["SM1"].as_f64(), Some(1.69));
        assert_eq!(pu["periods"].as_array().map_or(0, Vec::len), 3);
        assert_eq!(parse_usgs(&json!({}))["error"], json!("usgs"));
        assert_eq!(parse_usgs(&json!({ "response": { "data": { "ss": 1, "s1": 0.5, "sm1": null } } }))["SM1"], Value::Null);
    }
}
