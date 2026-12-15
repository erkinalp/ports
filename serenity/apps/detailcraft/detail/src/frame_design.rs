//! frame-design.js (code-neutral foundation, 0.7 SU.878): steel grade tables, `gradeProps`, the editable National Annex
//! cleaning, `cleanDesign`, I-shape records and the utilisation colour ramp. The member checks themselves wait for the
//! solved-frame diagram and code modules.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects)]

use crate::js::truthy;
use serde_json::{Map, Value, json};

/// `GRADES`.
pub fn grades() -> Value {
    json!({
        "asce-aisc": {
            "A992": { "fy": 345, "fu": 450 }, "A36": { "fy": 250, "fu": 400 },
            "A572 Gr 50": { "fy": 345, "fu": 450 }, "A913 Gr 65": { "fy": 450, "fu": 550 }
        },
        "en": {
            "S235": { "fy": 235, "fu": 360, "fy40": 215, "fu40": 360 },
            "S275": { "fy": 275, "fu": 430, "fy40": 255, "fu40": 410 },
            "S355": { "fy": 355, "fu": 490, "fy40": 335, "fu40": 470 },
            "S450": { "fy": 440, "fu": 550, "fy40": 410, "fu40": 550 }
        }
    })
}
pub fn default_grade() -> Value {
    json!({ "asce-aisc": "A992", "en": "S355" })
}
/// `gradeProps(code, name, tmax)` → `{ fy, fu }` or null.
pub fn grade_props(code: &str, name: &str, tmax: f64) -> Option<Value> {
    let g = grades().get(code)?.get(name)?.clone();
    let pick = |k: &str| g.get(k).and_then(Value::as_f64);
    if code == "en" && tmax > 40.0 {
        Some(json!({ "fy": pick("fy40")?, "fu": pick("fu40")? }))
    } else {
        Some(json!({ "fy": pick("fy")?, "fu": pick("fu")? }))
    }
}
fn n(v: Option<&Value>, d: f64, lo: f64, hi: f64) -> f64 {
    match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => x,
        _ => d,
    }
}
fn nv(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => Some(x),
        _ => None,
    }
}
/// `cleanNA(x)` (frame-combos.js): the EN 1990 National Annex table with every value finite and in range.
pub fn clean_na(x: Option<&Value>) -> Value {
    let x = x.unwrap_or(&Value::Null);
    let set = |k: &str, d: &[(&str, f64)]| -> Value {
        let o = x.get(k);
        let mut m = Map::new();
        for (name, dv) in d {
            m.insert((*name).into(), json!(n(o.and_then(|o| o.get(*name)), *dv, 0.0, 1.0)));
        }
        Value::Object(m)
    };
    json!({
        "gammaG": n(x.get("gammaG"), 1.35, 0.5, 3.0), "gammaGinf": n(x.get("gammaGinf"), 1.0, 0.5, 3.0),
        "gammaQ": n(x.get("gammaQ"), 1.5, 0.5, 3.0), "xi": n(x.get("xi"), 0.85, 0.5, 1.0),
        "psi0": set("psi0", &[("live", 0.7), ("roof", 0.0), ("snow", 0.5), ("wind", 0.6)]),
        "psi1": set("psi1", &[("live", 0.5), ("roof", 0.0), ("snow", 0.2), ("wind", 0.2)]),
        "psi2": set("psi2", &[("live", 0.3), ("roof", 0.0), ("snow", 0.0), ("wind", 0.0)])
    })
}
/// `cleanSteelNA(x)` (frame-design-en.js): the editable steel National Annex partial factors.
pub fn clean_steel_na(x: Option<&Value>) -> Value {
    let x = x.unwrap_or(&Value::Null);
    json!({
        "gammaM0": n(x.get("gammaM0"), 1.0, 0.8, 2.0), "gammaM1": n(x.get("gammaM1"), 1.0, 0.8, 2.0),
        "gammaM2": n(x.get("gammaM2"), 1.25, 0.8, 2.0), "eta": n(x.get("eta"), 1.2, 1.0, 1.5),
        "ltbMethod": if x.get("ltbMethod").and_then(Value::as_str) == Some("rolled") { "rolled" } else { "general" },
        "lamLT0": n(x.get("lamLT0"), 0.4, 0.2, 0.4), "beta": n(x.get("beta"), 0.75, 0.75, 1.0),
        "gammaC": n(x.get("gammaC"), 1.5, 1.0, 2.0), "betaJ": n(x.get("betaJ"), 2.0 / 3.0, 0.5, 1.0)
    })
}
/// `cleanDesign(x)`: the untrusted design settings → clean.
pub fn clean_design(x: Option<&Value>) -> Value {
    let o = x.filter(|v| v.is_object()).unwrap_or(&Value::Null);
    let code = match o.get("code").and_then(Value::as_str) {
        Some("asce-aisc") => "asce-aisc",
        Some("en") => "en",
        _ => "none",
    };
    let gr = grades();
    let grade = if code != "none" && gr.get(code).and_then(|g| g.get(o.get("grade").and_then(Value::as_str).unwrap_or(""))).is_some() {
        o.get("grade").and_then(Value::as_str).unwrap_or("").to_string()
    } else {
        default_grade().get(code).and_then(Value::as_str).unwrap_or("").to_string()
    };
    let mut overrides = Map::new();
    if let Some(ov) = o.get("overrides").and_then(Value::as_object) {
        for (id, v) in ov.iter().take(5000) {
            if !v.is_object() {
                continue;
            }
            let mut r = Map::new();
            let _ = nv(v.get("ky"), 0.1, 10.0).map(|x| r.insert("ky".into(), json!(x)));
            let _ = nv(v.get("kz"), 0.1, 10.0).map(|x| r.insert("kz".into(), json!(x)));
            let _ = nv(v.get("lb"), 1.0, 1e7).map(|x| r.insert("lb".into(), json!(x)));
            if code != "none"
                && let Some(g) = v.get("grade").and_then(Value::as_str)
                && gr.get(code).and_then(|gg| gg.get(g)).is_some()
            {
                r.insert("grade".into(), json!(g));
            }
            if !r.is_empty() {
                overrides.insert(id.chars().take(80).collect::<String>(), Value::Object(r));
            }
        }
    }
    json!({
        "code": code, "grade": grade,
        "ky": n(o.get("ky"), 1.0, 0.1, 10.0), "kz": n(o.get("kz"), 1.0, 0.1, 10.0),
        "lbRatio": n(o.get("lbRatio"), 1.0, 0.01, 1.0), "deflLimit": n(o.get("deflLimit"), 360.0, 10.0, 5000.0),
        "eq": if o.get("eq").and_then(Value::as_str) == Some("6.10ab") { "6.10ab" } else { "6.10" },
        "torsionFree": o.get("torsionFree").is_none_or(|v| truthy(Some(v))),
        "na": { "combos": clean_na(o.pointer("/na/combos")), "steel": clean_steel_na(o.pointer("/na/steel")) },
        "overrides": Value::Object(overrides)
    })
}
/// `shapeOf(sec)`: an I-shape record of a section, or null.
pub fn shape_of(sec: &Value) -> Option<Value> {
    let s = sec.get("shape").filter(|s| s.get("kind").and_then(Value::as_str) == Some("I"))?;
    let g = |k: &str| s.get(k).and_then(Value::as_f64);
    let (d, bf, tw, tf) = (g("d")?, g("bf")?, g("tw")?, g("tf")?);
    if ![d, bf, tw, tf].iter().all(|v| v.is_finite() && *v > 0.0) {
        return None;
    }
    let r = g("r").filter(|v| *v >= 0.0).unwrap_or(0.0);
    Some(json!({ "d": d, "bf": bf, "tw": tw, "tf": tf, "r": r, "welded": s.get("welded").is_some_and(|v| truthy(Some(v))) }))
}
/// `utilRamp(u)`: the colour of a utilisation (0–1), blue → green → ochre → red.
pub fn util_ramp(u: f64) -> [f64; 3] {
    let stops =
        [(0.0, [0.25, 0.45, 0.85]), (0.5, [0.2, 0.7, 0.4]), (0.85, [0.85, 0.7, 0.15]), (1.0, [0.9, 0.35, 0.1]), (1.0001, [0.8, 0.05, 0.1])];
    if !u.is_finite() {
        return [0.55, 0.55, 0.55];
    }
    if u >= 1.0001 {
        return stops[4].1;
    }
    for k in 1..stops.len() {
        if u <= stops[k].0 {
            let (a, ca) = stops[k - 1];
            let (b, cb) = stops[k];
            let f = (u - a) / if b - a != 0.0 { b - a } else { 1.0 };
            return [ca[0] + f * (cb[0] - ca[0]), ca[1] + f * (cb[1] - ca[1]), ca[2] + f * (cb[2] - ca[2])];
        }
    }
    stops[4].1
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grades_and_design_settings() {
        let d = clean_design(None);
        assert_eq!(d["code"], json!("none"));
        assert_eq!(d["grade"], json!(""));
        assert_eq!(d["ky"].as_f64(), Some(1.0));
        assert_eq!(d["eq"], json!("6.10"));
        assert_eq!(d["torsionFree"], json!(true));
        let d = clean_design(Some(
            &json!({ "code": "en", "grade": "S355", "overrides": { "m1": { "ky": 1.2, "lb": 3000, "grade": "S275" } } }),
        ));
        assert_eq!(d["code"], json!("en"));
        assert_eq!(d["grade"], json!("S355"));
        assert_eq!(d["overrides"]["m1"]["ky"].as_f64(), Some(1.2));
        assert_eq!(d["overrides"]["m1"]["grade"], json!("S275"));
        assert_eq!(d["na"]["steel"]["gammaM2"].as_f64(), Some(1.25));
        let g = grade_props("en", "S355", 0.0).expect("grade");
        assert_eq!(g["fy"].as_f64(), Some(355.0));
        let g = grade_props("en", "S355", 50.0).expect("grade thick");
        assert_eq!(g["fy"].as_f64(), Some(335.0));
        let g = grade_props("asce-aisc", "A992", 0.0).expect("A992");
        assert_eq!(g["fy"].as_f64(), Some(345.0));
        assert!(grade_props("asce-aisc", "S355", 0.0).is_none());
        let sh = shape_of(&json!({ "shape": { "kind": "I", "d": 400, "bf": 200, "tw": 10, "tf": 16, "r": 12 } })).expect("shape");
        assert_eq!(sh["d"].as_f64(), Some(400.0));
        assert_eq!(sh["welded"], json!(false));
        assert!(shape_of(&json!({ "shape": { "kind": "RHS", "h": 200 } })).is_none());
        assert_eq!(util_ramp(0.0), [0.25, 0.45, 0.85]);
        assert_eq!(util_ramp(0.5), [0.2, 0.7, 0.4]);
        assert_eq!(util_ramp(1.0001), [0.8, 0.05, 0.1]);
        let na = clean_na(Some(&json!({ "gammaG": 1.5, "psi0": { "live": 0.8 } })));
        assert_eq!(na["gammaG"].as_f64(), Some(1.5));
        assert_eq!(na["psi0"]["live"].as_f64(), Some(0.8));
    }
}
