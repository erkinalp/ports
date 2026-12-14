//! frame/wind-asce7.js — wind loads on an enclosed, rigid building by the ASCE 7 directional procedure for the main
//! wind force resisting system (chapter 27, Part 1), turned into storey forces for the frame's rigid floors (0.9
//! SU.1056b). DOM-free, imports nothing. An aid until an engineer has reviewed it; not a code check.

use crate::js::{max, round, string_of};
use serde_json::{Map, Value, json};

pub const EDITIONS: [&str; 2] = ["7-16", "7-10"];
pub const FT: f64 = 0.3048;
pub const MPH: f64 = 0.44704;
pub const PSF: f64 = 4.4482216152605 / (FT * FT);
pub const KD_BUILDING: f64 = 0.85;
pub const G_RIGID: f64 = 0.85;
pub const CP_WINDWARD: f64 = 0.8;
pub const CP_SIDE: f64 = -0.7;
pub const CP_LEEWARD: f64 = -0.5;
pub const MIN_WALL_PSF: f64 = 16.0;

fn exposure_row(code: &str) -> Option<(f64, f64)> {
    match code {
        "B" => Some((7.0, 1200.0)),
        "C" => Some((9.5, 900.0)),
        "D" => Some((11.5, 700.0)),
        _ => None,
    }
}
/// `kz(z_mm, exposure = 'C')`: below 15 ft the 15 ft value.
pub fn kz(z: f64, exposure: &str) -> Result<f64, String> {
    let (alpha, zg) = exposure_row(exposure).ok_or_else(|| format!("exposure {exposure}"))?;
    let zft = f64::max(z / 1000.0 / FT, 15.0);
    Ok(2.01 * libm::pow(zft / zg, 2.0 / alpha))
}
/// `ke(ze_m)`.
pub fn ke(ze: f64) -> f64 {
    libm::exp(-0.0000362 * (ze / FT))
}
/// `kzt(K1, K2, K3)`.
pub fn kzt(k1: f64, k2: f64, k3: f64) -> f64 {
    libm::pow(1.0 + k1 * k2 * k3, 2.0)
}
/// `velocityPressure({ V, exposure, z, Kzt, Kd, Ke, edition })` → Pa.
pub fn velocity_pressure(p: &Value) -> Result<f64, String> {
    let v = p.get("V").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let exposure = p.get("exposure").and_then(Value::as_str).unwrap_or("C");
    let z = p.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let kzt_ = p.get("Kzt").and_then(Value::as_f64).unwrap_or(1.0);
    let kd = p.get("Kd").and_then(Value::as_f64).unwrap_or(KD_BUILDING);
    let ke_ = p.get("Ke").and_then(Value::as_f64).unwrap_or(1.0);
    let edition = p.get("edition").and_then(Value::as_str).unwrap_or("7-16");
    let mph = v / MPH;
    let psf = 0.00256 * kz(z, exposure)? * kzt_ * kd * if edition == "7-10" { 1.0 } else { ke_ } * mph * mph;
    Ok(psf * PSF)
}
fn warn(codes: &mut Vec<Value>, code: &str) {
    codes.push(json!({ "code": code }));
}
/// `windStories({ V, exposure, edition, Kzt, Kd, Ke, G, enclosure, floors, base, h?, B, L, cpLee? })`.
pub fn wind_stories(p: &Value) -> Value {
    let mut warnings: Vec<Value> = Vec::new();
    let mut floors: Vec<(Value, f64)> = p
        .get("floors")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|f| {
            let id = f.get("id").cloned().unwrap_or(Value::Null);
            let z = f.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
            (id, z)
        })
        .collect();
    floors.sort_by(|a, b| a.1.total_cmp(&b.1));
    if floors.is_empty() {
        return json!({ "qh": 0.0, "rows": [], "total": 0.0, "warnings": [{ "code": "no-floors" }] });
    }
    let exposure = p.get("exposure").and_then(Value::as_str).unwrap_or("C");
    let edition = p.get("edition").and_then(Value::as_str).unwrap_or("7-16");
    let kzt_ = p.get("Kzt").and_then(Value::as_f64).unwrap_or(1.0);
    let kd = p.get("Kd").and_then(Value::as_f64).unwrap_or(KD_BUILDING);
    let ke_ = p.get("Ke").and_then(Value::as_f64).unwrap_or(1.0);
    let g = p.get("G").and_then(Value::as_f64).unwrap_or(G_RIGID);
    let enclosure = p.get("enclosure").and_then(Value::as_str).unwrap_or("enclosed");
    let base = p.get("base").and_then(Value::as_f64).unwrap_or(0.0);
    let b = p.get("B").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let l = p.get("L").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let top = floors.last().map_or(0.0, |f| f.1);
    let h_in = match p.get("h") {
        Some(Value::Null) | None => top,
        Some(v) => v.as_f64().unwrap_or(f64::NAN),
    };
    let h = f64::max(h_in, base + 1.0);
    let v = p.get("V").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let q = |z: f64| -> f64 {
        velocity_pressure(&json!({ "V": v, "exposure": exposure, "z": z, "Kzt": kzt_, "Kd": kd, "Ke": ke_, "edition": edition }))
            .unwrap_or(f64::NAN)
    };
    let qh = q(h);
    let lb = l / b;
    let typed = matches!(p.get("cpLee"), Some(v) if !v.is_null());
    let cpl = if typed { p.get("cpLee").and_then(Value::as_f64).unwrap_or(f64::NAN) } else { CP_LEEWARD };
    if !typed && lb > 1.0 {
        warnings.push(json!({ "code": "leeward-cp", "LB": lb }));
    }
    if g != G_RIGID {
        warn(&mut warnings, "gust-changed");
    }
    let min_pa = MIN_WALL_PSF * PSF;
    let mut rows: Vec<Map<String, Value>> = Vec::new();
    let nf = floors.len();
    for (i, (id, fz)) in floors.iter().enumerate() {
        let lo = if i == 0 {
            (base + *fz) / 2.0
        } else {
            let prev = floors.get(i - 1).map_or(base, |f| f.1);
            (prev + *fz) / 2.0
        };
        let hi_raw = if i + 1 == nf {
            h
        } else {
            let next = floors.get(i + 1).map_or(h, |f| f.1);
            (*fz + next) / 2.0
        };
        let hi = f64::min(hi_raw, h);
        let band = max(hi - lo, 0.0);
        let n_f = max(8.0, (band / 250.0).ceil());
        let n = usize::try_from(cc_civil::js::i64_of(n_f).unwrap_or(8)).unwrap_or(8).max(8);
        let mut wind = 0.0;
        for k in 0..n {
            let z = lo + ((k as f64) + 0.5) * band / (n as f64);
            wind += q(z) * g * CP_WINDWARD * (band / (n as f64));
        }
        let lee = qh * g * cpl.abs() * band;
        let mut f = (wind + lee) * b / 1e6;
        let fmin = min_pa * band * b / 1e6;
        let mut minimum = false;
        if f < fmin {
            f = fmin;
            minimum = true;
        }
        let mut r = Map::new();
        r.insert("id".into(), id.clone());
        r.insert("z".into(), json!(fz));
        r.insert("band".into(), json!([lo, hi]));
        r.insert("qz".into(), json!(q(*fz)));
        r.insert("pWind".into(), json!(q(*fz) * g * CP_WINDWARD));
        r.insert("pLee".into(), json!(qh * g * cpl));
        r.insert("pSide".into(), json!(qh * g * CP_SIDE));
        r.insert("F".into(), json!(f));
        r.insert("minimum".into(), json!(minimum));
        rows.push(r);
    }
    let gcpi = match enclosure {
        "partial" => 0.55,
        "open" => 0.0,
        _ => 0.18,
    };
    let mut any_min = false;
    let mut total = 0.0;
    for r in rows.iter_mut() {
        let pwind = r.get("pWind").and_then(Value::as_f64).unwrap_or(f64::NAN);
        r.insert("pInPlus".into(), json!(pwind - qh * gcpi));
        r.insert("pInMinus".into(), json!(pwind + qh * gcpi));
        if r.get("minimum").and_then(Value::as_bool) == Some(true) {
            any_min = true;
        }
        total += r.get("F").and_then(Value::as_f64).unwrap_or(0.0);
    }
    if any_min {
        warn(&mut warnings, "minimum");
    }
    if h < top - 1.0 {
        warn(&mut warnings, "roof-below-top");
    }
    json!({
        "qh": qh, "Cpl": cpl, "gcpi": gcpi,
        "rows": rows.into_iter().map(Value::Object).collect::<Vec<_>>(),
        "total": total, "warnings": warnings, "h": h, "LB": lb
    })
}
/// `windCase(model, { id, name, dir, sign, forces, ecc, torsion })`: a floor load case of the wind forces.
pub fn wind_case(model: &Value, p: &Value) -> Value {
    let id = string_of(p.get("id"));
    let name = p.get("name").cloned().unwrap_or(Value::Null);
    let dir = p.get("dir").and_then(Value::as_str).unwrap_or("X");
    let sign = p.get("sign").and_then(Value::as_f64).unwrap_or(1.0);
    let ecc = p.get("ecc").and_then(Value::as_f64).unwrap_or(0.0);
    let torsion = p.get("torsion").and_then(Value::as_f64).unwrap_or(1.0);
    let forces = p.get("forces").cloned().unwrap_or(json!({}));
    let mut f = Map::new();
    if let Some(o) = forces.as_object() {
        for (k, v) in o {
            f.insert(k.clone(), json!(sign * v.as_f64().unwrap_or(0.0)));
        }
    }
    crate::loads_asce7::floor_case(
        model,
        &json!({ "id": id, "name": name, "kind": "wind", "dir": dir, "forces": Value::Object(f), "ecc": ecc, "sign": torsion }),
    )
}
/// A small convenience used by callers that name floor ids: the row for `id`, if any.
pub fn row_force(stories: &Value, id: &str) -> Option<f64> {
    stories
        .get("rows")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id)).and_then(|r| r.get("F").and_then(Value::as_f64)))
}
/// A floor's id as the JS `String()` would write it (kept for callers building case ids).
pub fn id_string(v: &Value) -> String {
    string_of(Some(v))
}
/// `round` re-exported for callers that format storey forces (matches the JS).
pub fn r1(v: f64) -> f64 {
    round(v * 10.0) / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn rel(a: f64, b: f64) -> bool {
        (a - b).abs() / f64::max(b.abs(), 1e-300) < 1e-9
    }
    #[test]
    fn wind_pressures_and_storey_forces() {
        let ft = 304.8;
        assert!((kz(20.0 * ft, "B").unwrap_or(0.0) - 0.6239543877).abs() / 0.6239543877 < 1e-9);
        assert!((kz(15.0 * ft, "B").unwrap_or(0.0) - 0.5747).abs() < 5e-4);
        assert_eq!(kz(5.0 * ft, "B").ok(), kz(15.0 * ft, "B").ok());
        let qpsf = |zft: f64, ex: &str, v: f64| -> f64 {
            velocity_pressure(&json!({ "V": v * MPH, "exposure": ex, "z": zft * ft, "edition": "7-10" })).unwrap_or(f64::NAN) / PSF
        };
        assert!((qpsf(20.0, "B", 110.0) - 16.42847).abs() / 16.42847 < 1e-6);
        for (z, q) in [(16.0, 15.41), (17.0, 15.68), (18.0, 15.94), (19.0, 16.19)] {
            assert!((qpsf(z, "B", 110.0) - q).abs() < 0.006);
        }
        for (z, k) in [(10.0, 0.85), (15.0, 0.85), (20.0, 0.90), (30.0, 0.98)] {
            assert!((kz(z * ft, "C").unwrap_or(0.0) - k).abs() < 0.0051);
        }
        for (z, k) in [(10.0, 0.57), (20.0, 0.62), (30.0, 0.70), (40.0, 0.76)] {
            assert!((kz(z * ft, "B").unwrap_or(0.0) - k).abs() < 0.0051);
        }
        assert!((ke(110.0) - 0.987).abs() / 0.987 < 1e-3);
        assert!((ke(230.0 * ft / 1000.0) - 0.9917).abs() / 0.9917 < 1e-4);
        assert_eq!(kzt(0.3, 0.5, 0.8), libm::pow(1.12, 2.0));
        let sk = |z: f64| {
            velocity_pressure(&json!({ "V": 52, "exposure": "C", "z": z, "Kd": 0.85, "Ke": 0.987, "edition": "7-16" })).unwrap_or(f64::NAN)
        };
        assert!((kz(5000.0, "C").unwrap_or(0.0) - 0.865).abs() < 5e-4);
        assert!((kz(6500.0, "C").unwrap_or(0.0) - 0.914).abs() < 5e-4);
        assert!((sk(5000.0) - 1202.87).abs() / 1202.87 < 1e-3);
        assert!((sk(6500.0) - 1271.01).abs() / 1271.01 < 1e-3);
        let qh = sk(6500.0);
        assert!((qh * 0.85 * 0.8 - 864.288).abs() / 864.288 < 1e-3);
        assert!((qh * 0.85 * 0.5 - 540.18).abs() / 540.18 < 1e-3);
        assert!((qh * 0.85 * 0.7 - 756.252).abs() / 756.252 < 1e-3);
        let v = 40.0;
        let b = 10000.0;
        let h = 6000.0;
        let r = wind_stories(&json!({
            "V": v, "exposure": "C", "edition": "7-16",
            "floors": [{ "id": "F1", "z": 3000 }, { "id": "F2", "z": 6000 }], "base": 0, "B": b, "L": 8000
        }));
        let q = |z: f64| velocity_pressure(&json!({ "V": v, "exposure": "C", "z": z, "edition": "7-16" })).unwrap_or(f64::NAN);
        let n = 6000usize;
        let lo0 = 1500.0;
        let mut integ = 0.0;
        for k in 0..n {
            let z = lo0 + ((k as f64) + 0.5) * (h - lo0) / (n as f64);
            integ += q(z) * ((h - lo0) / (n as f64));
        }
        let total = (integ * 0.85 * 0.8 + q(h) * 0.85 * 0.5 * (h - lo0)) * b / 1e6;
        assert!((r["total"].as_f64().unwrap_or(0.0) - total).abs() / total < 2e-3);
        assert_eq!(r["rows"].as_array().map_or(0, Vec::len), 2);
        assert!(!r["rows"].as_array().is_some_and(|a| a.iter().any(|x| x["minimum"] == json!(true))));
        let f1 = r["rows"][0]["F"].as_f64().unwrap_or(0.0);
        let f2 = r["rows"][1]["F"].as_f64().unwrap_or(0.0);
        assert!(((f1 + f2) - r["total"].as_f64().unwrap_or(0.0)).abs() < 1e-9);
        assert!(f2 > f1 * 0.4);
        assert!((r["qh"].as_f64().unwrap_or(0.0) - q(h)).abs() < 1e-9);
        assert!((r["rows"][1]["pLee"].as_f64().unwrap_or(0.0) - (-q(h) * 0.85 * 0.5)).abs() < 1e-9);
        assert!((r["rows"][1]["pSide"].as_f64().unwrap_or(0.0) - (-q(h) * 0.85 * 0.7)).abs() < 1e-9);
        assert!(
            (r["rows"][0]["pInPlus"].as_f64().unwrap_or(0.0) - (r["rows"][0]["pWind"].as_f64().unwrap_or(0.0) - q(h) * 0.18)).abs() < 1e-9
        );
        assert_eq!(r["gcpi"].as_f64(), Some(0.18));
        let pe = wind_stories(
            &json!({ "V": v, "exposure": "C", "floors": [{ "id": "F1", "z": 6000 }], "base": 0, "B": b, "L": 8000, "enclosure": "partial" }),
        );
        assert_eq!(pe["gcpi"].as_f64(), Some(0.55));
        let lb = wind_stories(&json!({ "V": v, "exposure": "C", "floors": [{ "id": "F1", "z": 6000 }], "base": 0, "B": b, "L": 20000 }));
        assert!(lb["warnings"].as_array().is_some_and(|a| a.iter().any(|x| x["code"] == json!("leeward-cp"))));
        assert_eq!(lb["Cpl"].as_f64(), Some(-0.5));
        let typed = wind_stories(
            &json!({ "V": v, "exposure": "C", "floors": [{ "id": "F1", "z": 6000 }], "base": 0, "B": b, "L": 20000, "cpLee": -0.3 }),
        );
        assert!(!typed["warnings"].as_array().is_some_and(|a| a.iter().any(|x| x["code"] == json!("leeward-cp"))));
        let lo = wind_stories(&json!({ "V": 5, "exposure": "B", "floors": [{ "id": "F1", "z": 3000 }], "base": 0, "B": b, "L": 8000 }));
        assert_eq!(lo["rows"][0]["minimum"], json!(true));
        assert!((lo["rows"][0]["F"].as_f64().unwrap_or(0.0) - 16.0 * PSF * 1500.0 * b / 1e6).abs() < 1e-9);
        let _ = rel(1.0, 1.0);
        let _ = row_force(&r, "F1");
        let model = json!({
            "nodes": [{ "id": "a", "x": 0, "y": 0, "z": 0 }, { "id": "b", "x": 6000, "y": 0, "z": 0 },
                      { "id": "c", "x": 6000, "y": 4000, "z": 0 }, { "id": "d", "x": 0, "y": 4000, "z": 0 }],
            "supports": [], "diaphragms": [{ "id": "L1", "z": 3500, "nodes": ["a", "b", "c", "d"] }]
        });
        let wc = wind_case(&model, &json!({ "id": "WX1", "dir": "X", "sign": 1, "forces": { "L1": 5000 } }));
        assert_eq!(wc["kind"], json!("wind"));
        assert_eq!(wc["loads"][0]["F"][0].as_f64(), Some(5000.0));
        let wa = wind_case(&model, &json!({ "id": "e", "dir": "X", "sign": 1, "forces": { "L1": 5000 }, "ecc": 0.1 }));
        let wb = wind_case(&model, &json!({ "id": "e", "dir": "X", "sign": 1, "forces": { "L1": 5000 }, "ecc": 0.1, "torsion": -1 }));
        assert_ne!(wa["loads"][0]["F"][5], wb["loads"][0]["F"][5]);
        let _ = id_string(&json!("F1"));
        let _ = r1(1.26);
    }
}
