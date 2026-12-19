//! frame/loads-asce7.js — seismic loads by the equivalent lateral force procedure of ASCE/SEI 7-22 chapter 12,
//! applied to the frame's rigid floors, and the storey-drift check (0.8 SU.1056 step 4). DOM-free, imports nothing.
//! An aid until an engineer has reviewed it.

use crate::js::{max, min, round, string_of, truthy};
use serde_json::{Value, json};

pub const EDITION: &str = "ASCE/SEI 7-22";
fn period_system(system: &str) -> (f64, f64) {
    match system {
        "steel-mf" => (0.028, 0.8),
        "concrete-mf" => (0.016, 0.9),
        "steel-ebf" => (0.03, 0.75),
        _ => (0.02, 0.75),
    }
}
/// `approxPeriod(system, hn_mm)` → Ta (s).
pub fn approx_period(system: &str, hn: f64) -> f64 {
    let (ct, x) = period_system(system);
    ct * libm::pow(hn / 304.8, x)
}
/// `cuFactor(SD1)`.
pub fn cu_factor(sd1: f64) -> f64 {
    let t = [(0.1, 1.7), (0.15, 1.6), (0.2, 1.5), (0.3, 1.4), (0.4, 1.4)];
    if let Some((x, v)) = t.first()
        && sd1 <= *x
    {
        return *v;
    }
    if let Some((x, _)) = t.last()
        && sd1 >= *x
    {
        return 1.4;
    }
    for k in 1..t.len() {
        let (Some((a, ca)), Some((b, cb))) = (t.get(k - 1), t.get(k)) else { continue };
        if sd1 <= *b {
            return ca + (cb - ca) * (sd1 - a) / (b - a);
        }
    }
    1.4
}
/// `periodUsed({ T, Ta, SD1 })`.
pub fn period_used(t: Option<f64>, ta: f64, sd1: f64) -> f64 {
    match t {
        Some(t) if t > 0.0 => min(t, cu_factor(sd1) * ta),
        _ => ta,
    }
}
/// `seismicCs({ SDS, SD1, S1, R, Ie, T, TL })`.
pub fn seismic_cs(o: &Value) -> Value {
    let sds = o.get("SDS").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let sd1 = o.get("SD1").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let s1 = o.get("S1").and_then(Value::as_f64).unwrap_or(0.0);
    let r = o.get("R").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let ie = o.get("Ie").and_then(Value::as_f64).unwrap_or(1.0);
    let t = o.get("T").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let tl = o.get("TL").and_then(Value::as_f64).unwrap_or(8.0);
    let ri = r / ie;
    let raw = sds / ri;
    let max_v = if t <= tl { sd1 / (t * ri) } else { sd1 * tl / (t * t * ri) };
    let mut min_v = max(0.044 * sds * ie, 0.01);
    let mut min_eq = "12.8-5";
    if s1 >= 0.6 && 0.5 * s1 / ri > min_v {
        min_v = 0.5 * s1 / ri;
        min_eq = "12.8-6";
    }
    let mut cs = raw;
    let mut eq = "12.8-2";
    if max_v < cs {
        cs = max_v;
        eq = if t <= tl { "12.8-3" } else { "12.8-4" };
    }
    if min_v > cs {
        cs = min_v;
        eq = min_eq;
    }
    json!({ "Cs": cs, "eq": eq, "raw": raw, "max": max_v, "min": min_v })
}
/// `exponentK(T)`.
pub fn exponent_k(t: f64) -> f64 {
    if t <= 0.5 {
        1.0
    } else if t >= 2.5 {
        2.0
    } else {
        1.0 + (t - 0.5) / 2.0
    }
}
/// `elf({ levels: [{ id, z, w }], base, SDS, SD1, S1, R, Ie, T?, TL, system })`.
pub fn elf(o: &Value) -> Value {
    let mut lv: Vec<(String, f64, f64)> = o
        .get("levels")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|l| {
            (
                l.get("id").map(|v| string_of(Some(v))).unwrap_or_default(),
                l.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN),
                l.get("w").and_then(Value::as_f64).unwrap_or(f64::NAN),
            )
        })
        .collect();
    lv.sort_by(|a, b| a.1.total_cmp(&b.1));
    let base = o.get("base").and_then(Value::as_f64).unwrap_or(0.0);
    let hn = lv.last().map_or(0.0, |l| l.1) - base;
    let system = o.get("system").and_then(Value::as_str).unwrap_or("other");
    let ta = approx_period(system, hn);
    let t_in = o.get("T").and_then(Value::as_f64);
    let sd1 = o.get("SD1").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let tu = period_used(t_in, ta, sd1);
    let cs = seismic_cs(&json!({
        "SDS": o.get("SDS").cloned().unwrap_or(Value::Null), "SD1": sd1,
        "S1": o.get("S1").cloned().unwrap_or(json!(0)), "R": o.get("R").cloned().unwrap_or(Value::Null),
        "Ie": o.get("Ie").cloned().unwrap_or(json!(1)), "T": tu,
        "TL": o.get("TL").cloned().unwrap_or(json!(8))
    }));
    let cs_v = cs.get("Cs").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let w_sum: f64 = lv.iter().map(|l| l.2).sum();
    let v = cs_v * w_sum;
    let k = exponent_k(tu);
    let sum: f64 = lv.iter().map(|l| l.2 * libm::pow((l.1 - base) / 1000.0, k)).sum();
    let mut out: Vec<(String, f64, f64, f64, f64, f64)> = Vec::new();
    for (id, z, w) in &lv {
        let cvx = w * libm::pow((*z - base) / 1000.0, k) / sum;
        out.push((id.clone(), *z, *z - base, *w, cvx, cvx * v));
    }
    let mut vx: Vec<f64> = vec![0.0; out.len()];
    let mut shear = 0.0;
    for i in (0..out.len()).rev() {
        if let Some(o) = out.get(i) {
            shear += o.5;
        }
        if let Some(slot) = vx.get_mut(i) {
            *slot = shear;
        }
    }
    let levels: Vec<Value> = out
        .iter()
        .zip(vx.iter())
        .map(|((id, z, hx, w, cvx, fx), vx)| json!({ "id": id, "z": z, "hx": hx, "w": w, "Cvx": cvx, "Fx": fx, "Vx": vx }))
        .collect();
    let eq = cs.get("eq").and_then(Value::as_str).unwrap_or("");
    json!({
        "V": v, "W": w_sum, "Cs": cs_v, "csEq": cs.get("eq").cloned().unwrap_or(Value::Null), "cs": cs,
        "T": tu, "Ta": ta, "Cu": cu_factor(sd1), "k": k, "hn": hn, "levels": levels,
        "clauses": [
            "ASCE/SEI 7-22 12.8.1",
            format!("ASCE/SEI 7-22 12.8.1.1 ({eq})"),
            "ASCE/SEI 7-22 12.8.2.1 (12.8-8, Table 12.8-2)",
            "ASCE/SEI 7-22 12.8.3"
        ]
    })
}
/// `floorCase(model, { id, name, kind, dir, forces, ecc, sign })`: storey forces on the floors (rigid diaphragms).
pub fn floor_case(model: &Value, p: &Value) -> Value {
    let nodes: Vec<(String, Value)> =
        model.get("nodes").and_then(Value::as_array).into_iter().flatten().map(|n| (string_of(n.get("id")), n.clone())).collect();
    let mut sup: Vec<String> = Vec::new();
    for s in model.get("supports").and_then(Value::as_array).into_iter().flatten() {
        let fixed = |i: usize| -> bool {
            s.get("fix").and_then(|f| f.get(i)).is_some_and(|v| truthy(Some(v)))
                || s.get("k").and_then(|k| k.get(i)).is_some_and(|v| truthy(Some(v)))
        };
        if (fixed(0) || fixed(1) || fixed(5))
            && let Some(n) = s.get("node").map(|v| string_of(Some(v)))
        {
            sup.push(n);
        }
    }
    let id = string_of(p.get("id"));
    let name = match p.get("name") {
        Some(v) if truthy(Some(v)) => string_of(Some(v)),
        _ => id.clone(),
    };
    let kind = p.get("kind").and_then(Value::as_str).unwrap_or("seismic");
    let dir = p.get("dir").and_then(Value::as_str).unwrap_or("X");
    let forces = p.get("forces").cloned().unwrap_or(json!({}));
    let ecc = p.get("ecc").and_then(Value::as_f64).unwrap_or(0.05);
    let sign = p.get("sign").and_then(Value::as_f64).unwrap_or(1.0);
    let mut loads: Vec<Value> = Vec::new();
    for d in model.get("diaphragms").and_then(Value::as_array).into_iter().flatten() {
        let did = string_of(d.get("id"));
        let Some(f) = forces.get(&did).map(crate::js::to_number).filter(|v| *v != 0.0 && !v.is_nan()) else {
            continue;
        };
        let mut ns: Vec<Value> = Vec::new();
        for nid in d.get("nodes").and_then(Value::as_array).into_iter().flatten() {
            let nid_s = string_of(Some(nid));
            if sup.contains(&nid_s) {
                continue;
            }
            if let Some((_, n)) = nodes.iter().find(|(k, _)| *k == nid_s) {
                ns.push(n.clone());
            }
        }
        if ns.is_empty() {
            continue;
        }
        let avg = |k: &str| ns.iter().filter_map(|n| n.get(k).and_then(Value::as_f64)).sum::<f64>() / (ns.len() as f64);
        let xm = d.get("master").and_then(|m| m.get("x")).and_then(Value::as_f64).unwrap_or_else(|| avg("x"));
        let ym = d.get("master").and_then(|m| m.get("y")).and_then(Value::as_f64).unwrap_or_else(|| avg("y"));
        let xs: Vec<f64> = ns.iter().filter_map(|n| n.get("x").and_then(Value::as_f64)).collect();
        let ys: Vec<f64> = ns.iter().filter_map(|n| n.get("y").and_then(Value::as_f64)).collect();
        let across = if dir == "X" {
            ys.iter().copied().fold(f64::NEG_INFINITY, f64::max) - ys.iter().copied().fold(f64::INFINITY, f64::min)
        } else {
            xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) - xs.iter().copied().fold(f64::INFINITY, f64::min)
        };
        let n0 = ns.first().cloned().unwrap_or(json!({}));
        let fx = if dir == "X" { f } else { 0.0 };
        let fy = if dir == "Y" { f } else { 0.0 };
        let nx = n0.get("x").and_then(Value::as_f64).unwrap_or(0.0);
        let ny = n0.get("y").and_then(Value::as_f64).unwrap_or(0.0);
        let mz = -((nx - xm) * fy - (ny - ym) * fx) + sign * ecc * across * f;
        loads.push(json!({ "type": "node", "node": n0.get("id").cloned().unwrap_or(Value::Null), "F": [fx, fy, 0.0, 0.0, 0.0, mz] }));
    }
    json!({ "id": id, "name": name, "kind": kind, "selfWeight": 0, "loads": loads })
}
/// `driftCheck(drifts, { Cd, Ie, risk, limit, dir })`.
pub fn drift_check(drifts: &Value, p: &Value) -> Value {
    let cd = p.get("Cd").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let ie = p.get("Ie").and_then(Value::as_f64).unwrap_or(1.0);
    let risk = p.get("risk").and_then(Value::as_str).unwrap_or("II");
    let limit = p.get("limit").and_then(Value::as_f64);
    let dir = p.get("dir").and_then(Value::as_str).unwrap_or("X");
    let risk_limit = match risk {
        "I" => 0.020,
        "II" => 0.020,
        "III" => 0.015,
        "IV" => 0.010,
        _ => 0.02,
    };
    let ratio = limit.unwrap_or(risk_limit);
    let mut out: Vec<Value> = Vec::new();
    for d in drifts.as_array().into_iter().flatten() {
        let side = if dir == "X" { d.get("maxX") } else { d.get("maxY") };
        let elastic = side.and_then(|x| x.get("value")).map(crate::js::to_number).unwrap_or(f64::NAN).abs();
        let h = d.get("h").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let design = cd * elastic / ie;
        let allowed = ratio * h;
        out.push(json!({
            "id": d.get("id").cloned().unwrap_or(Value::Null),
            "name": d.get("name").cloned().unwrap_or(Value::Null),
            "h": h, "elastic": elastic, "design": design, "allowed": allowed, "ratio": design / allowed,
            "node": side.and_then(|x| x.get("node")).cloned().unwrap_or(Value::Null),
            "clauses": ["ASCE/SEI 7-22 12.8.6 (12.8-15)", "ASCE/SEI 7-22 Table 12.12-1"]
        }));
    }
    Value::Array(out)
}
/// A tiny helper kept for hosts: `round` as the reference uses it.
pub fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn rel(a: f64, b: f64) -> bool {
        (a - b).abs() / f64::max(b.abs(), 1e-300) < 1e-9
    }
    #[test]
    fn periods_cs_elf_and_drift() {
        let ft = 304.8;
        let hn = 234.25 * ft;
        let ta = approx_period("other", hn);
        assert!(rel(ta, 1.2) || (ta - 1.2).abs() < 0.01);
        assert!((1.4 * ta - 1.68).abs() < 0.01);
        let cs = seismic_cs(&json!({ "SDS": 1.1, "SD1": 0.65, "S1": 0.65, "R": 8, "Ie": 1, "T": 1.4 * ta }));
        assert!((cs["raw"].as_f64().unwrap_or(0.0) - 0.138).abs() < 0.005);
        assert!((cs["max"].as_f64().unwrap_or(0.0) - 0.0485).abs() < 0.005);
        let exp: f64 = 0.5 * 0.65 / 8.0;
        assert!((exp - 0.041).abs() < 0.01);
        let csv = cs["Cs"].as_f64().unwrap_or(0.0);
        assert!((csv * 43099.0 - 2090.0).abs() / 2090.0 < 0.003);
        assert!(rel(approx_period("steel-mf", 10.0 * ft * 3.0), 0.028 * libm::pow(30.0, 0.8)));
        assert!(rel(approx_period("concrete-mf", 30.0 * ft), 0.016 * libm::pow(30.0, 0.9)));
        assert!(rel(approx_period("steel-ebf", 30.0 * ft), 0.03 * libm::pow(30.0, 0.75)));
        let mut levels = vec![
            json!({ "id": "Roof", "z": 238.0 * ft, "w": 1263.0 * 4448.2216 }),
            json!({ "id": "L2", "z": 17.0 * ft, "w": 1555.0 * 4448.2216 }),
        ];
        for k in 3..=18 {
            levels.push(json!({ "id": format!("L{k}"), "z": (30.0 + 13.0 * (k - 3) as f64) * ft, "w": 1440.0 * 4448.2216 }));
        }
        let e = elf(
            &json!({ "levels": levels, "base": 0, "SDS": 1.101, "SD1": 0.65, "S1": 0.65, "R": 8, "Ie": 1, "T": 1.7, "system": "steel-mf" }),
        );
        assert!((e["k"].as_f64().unwrap_or(0.0) - 1.6).abs() < 1e-12);
        assert!((e["T"].as_f64().unwrap_or(0.0) - 1.7).abs() < 1e-12);
        let v_total = e["V"].as_f64().unwrap_or(0.0);
        let ratio_to = |id: &str| -> f64 {
            e["levels"].as_array().into_iter().flatten().find(|l| l["id"] == json!(id)).and_then(|l| l["Fx"].as_f64()).unwrap_or(0.0)
                / v_total
                * 1238.0
        };
        for (id, want) in [("Roof", 146.2), ("L18", 152.3), ("L9", 47.1), ("L2", 2.7)] {
            assert!((ratio_to(id) - want).abs() < 0.15, "{id} got {}", ratio_to(id));
        }
        assert!((v_total / 4448.2216 - 1238.0).abs() / 1238.0 < 0.02);
        let dc = drift_check(
            &json!([{ "id": "F1", "name": "F1", "h": 3000, "maxX": { "value": 12.3, "node": "a" }, "maxY": { "value": 5.0, "node": "b" } }]),
            &json!({ "Cd": 5.5, "Ie": 1, "risk": "II" }),
        );
        assert_eq!(dc[0]["design"].as_f64().unwrap_or(0.0), 5.5 * 12.3);
        assert_eq!(dc[0]["allowed"].as_f64().unwrap_or(0.0), 0.02 * 3000.0);
        assert_eq!(dc[0]["node"], json!("a"));
        let _ = r3(1.2345);
    }
    #[test]
    fn floor_case_and_wind_case_inputs() {
        let model = json!({
            "nodes": [
                { "id": "a", "x": 0, "y": 0, "z": 0 }, { "id": "b", "x": 6000, "y": 0, "z": 0 },
                { "id": "c", "x": 6000, "y": 4000, "z": 0 }, { "id": "d", "x": 0, "y": 4000, "z": 0 }
            ],
            "supports": [{ "node": "a", "fix": [true, true, true, true, true, true] }],
            "diaphragms": [{ "id": "L1", "z": 3500, "nodes": ["a", "b", "c", "d"] }]
        });
        let lc = floor_case(&model, &json!({ "id": "WX1", "name": "Wind +X", "kind": "wind", "dir": "X", "forces": { "L1": 1000 } }));
        assert_eq!(lc["kind"], json!("wind"));
        assert_eq!(lc["loads"][0]["node"], json!("b"));
        assert_eq!(lc["loads"][0]["F"][0].as_f64(), Some(1000.0));
        let lc2 = floor_case(&model, &json!({ "id": "WX2", "dir": "X", "forces": { "L1": 1000 }, "ecc": 0.0 }));
        assert!(lc2["loads"][0]["F"][5].as_f64().unwrap_or(0.0).abs() > 1_000_000.0);
    }
}
