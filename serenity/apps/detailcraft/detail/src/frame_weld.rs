//! frame-weld.js (0.10 SU.1811) foundation: weld group line-section properties, the elastic vector line forces,
//! weld-metal settings and the capacity checks of one segment. The full `checkWelds` driver, `perimeterSegments`
//! and report tables follow.

use crate::js::num;
use serde_json::{Map, Value, json};

pub const FEXX_E70: f64 = 482.6;
pub fn beta_w() -> Value {
    json!({ "S235": 0.8, "S275": 0.85, "S355": 0.9, "S420": 1.0, "S460": 1.0 })
}
pub fn min_leg() -> Vec<(f64, f64)> {
    vec![(6.0, 3.0), (13.0, 5.0), (19.0, 6.0), (f64::INFINITY, 8.0)]
}
/// `cleanWeldSettings(x)`: code/grade/fexx/betaW plus the cleaned design settings.
pub fn clean_weld_settings(x: Option<&Value>) -> Value {
    let o = x.filter(|v| v.is_object()).unwrap_or(&Value::Null);
    let code = if o.get("code").and_then(Value::as_str) == Some("en") { "en" } else { "asce-aisc" };
    let d = crate::frame_design::clean_design(Some(&json!({ "code": code, "grade": o.get("grade"), "na": o.get("na") })));
    let f = |v: Option<&Value>, def: f64, lo: f64, hi: f64| -> f64 {
        let n = num(v);
        if n.is_finite() && n >= lo && n <= hi { n } else { def }
    };
    let beta = o.get("betaW").and_then(Value::as_f64).filter(|v| v.is_finite() && (0.5..=2.0).contains(v));
    json!({
        "code": code, "grade": d.get("grade").cloned().unwrap_or(Value::Null),
        "fexx": f(o.get("fexx"), FEXX_E70, 200.0, 1000.0),
        "betaW": beta.map_or(Value::Null, |v| json!(v)),
        "na": d.get("na").cloned().unwrap_or(json!({})), "design": d
    })
}
fn seg_len(s: &Value) -> f64 {
    let g = |k: &str| s.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    (g("y2") - g("y1")).hypot(g("z2") - g("z1"))
}
/// `groupProps(segments)`: line-section properties about the group centroid.
pub fn group_props(segments: &Value) -> Value {
    let segs = segments.as_array().cloned().unwrap_or_default();
    let g = |s: &Value, k: &str| s.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let mut l = 0.0;
    let mut sy = 0.0;
    let mut sz = 0.0;
    for s in &segs {
        let li = seg_len(s);
        l += li;
        sy += li * (g(s, "y1") + g(s, "y2")) / 2.0;
        sz += li * (g(s, "z1") + g(s, "z2")) / 2.0;
    }
    if !(l > 0.0) {
        return json!({ "L": 0.0, "yc": 0.0, "zc": 0.0, "Iy": 0.0, "Iz": 0.0, "Iyz": 0.0, "Ip": 0.0 });
    }
    let yc = sy / l;
    let zc = sz / l;
    let (mut iy, mut iz, mut iyz) = (0.0, 0.0, 0.0);
    for s in &segs {
        let li = seg_len(s);
        let y1 = g(s, "y1") - yc;
        let z1 = g(s, "z1") - zc;
        let y2 = g(s, "y2") - yc;
        let z2 = g(s, "z2") - zc;
        iy += li * (z1 * z1 + z1 * z2 + z2 * z2) / 3.0;
        iz += li * (y1 * y1 + y1 * y2 + y2 * y2) / 3.0;
        iyz += li * (2.0 * y1 * z1 + y1 * z2 + y2 * z1 + 2.0 * y2 * z2) / 6.0;
    }
    json!({ "L": l, "yc": yc, "zc": zc, "Iy": iy, "Iz": iz, "Iyz": iyz, "Ip": iy + iz })
}
/// `centroidActions(P, a)`: move end actions [N Vy Vz T My Mz] to the group centroid.
pub fn centroid_actions(p: &Value, a: &[f64]) -> Value {
    let g = |k: &str| p.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let n = a.first().copied().unwrap_or(0.0);
    let vy = a.get(1).copied().unwrap_or(0.0);
    let vz = a.get(2).copied().unwrap_or(0.0);
    let t = a.get(3).copied().unwrap_or(0.0);
    let my = a.get(4).copied().unwrap_or(0.0);
    let mz = a.get(5).copied().unwrap_or(0.0);
    let (yc, zc) = (g("yc"), g("zc"));
    json!({
        "Fx": n, "Fy": vy, "Fz": vz,
        "Mx": t - (yc * vz - zc * vy), "My": my - zc * n, "Mz": mz + yc * n
    })
}
fn line_coeffs(p: &Value, a: &[f64]) -> (Value, f64, f64, f64, f64, f64, f64) {
    let c = centroid_actions(p, a);
    let g = |k: &str| c.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let l = p.get("L").and_then(Value::as_f64).unwrap_or(0.0);
    let qx0 = g("Fx") / l;
    let qy0 = g("Fy") / l;
    let qz0 = g("Fz") / l;
    let iy = p.get("Iy").and_then(Value::as_f64).unwrap_or(0.0);
    let iz = p.get("Iz").and_then(Value::as_f64).unwrap_or(0.0);
    let iyz = p.get("Iyz").and_then(Value::as_f64).unwrap_or(0.0);
    let ip = p.get("Ip").and_then(Value::as_f64).unwrap_or(0.0);
    let det = iyz * iyz - iy * iz;
    let (mut b, mut cc) = (0.0, 0.0);
    if det.abs() > 1e-12 * (1.0f64).max(iy * iz) {
        b = (g("My") * iyz + iy * g("Mz")) / det;
        cc = (iyz * (-g("Mz")) - iz * g("My")) / det;
    } else if iy > 0.0 && iz <= 1e-12 * iy {
        cc = g("My") / iy;
    } else if iz > 0.0 && iy <= 1e-12 * iz {
        b = -g("Mz") / iz;
    }
    let kappa = if ip > 0.0 { g("Mx") / ip } else { 0.0 };
    (c, qx0, qy0, qz0, kappa, b, cc)
}
/// `lineForces(P, a)` at a point (y, z): force per unit length `{ qx, qy, qz }`.
pub fn line_force_at(p: &Value, a: &[f64], y: f64, z: f64) -> Value {
    let (c, qx0, qy0, qz0, kappa, b, cc) = line_coeffs(p, a);
    let _ = c;
    let yc = p.get("yc").and_then(Value::as_f64).unwrap_or(0.0);
    let zc = p.get("zc").and_then(Value::as_f64).unwrap_or(0.0);
    let (yp, zp) = (y - yc, z - zc);
    json!({ "qx": qx0 + b * yp + cc * zp, "qy": qy0 - kappa * zp, "qz": qz0 + kappa * yp })
}
fn mkcheck(id: &str, clause: &str, demand: f64, capacity: f64, unit: &str) -> Value {
    let ratio = if capacity > 0.0 { demand / capacity } else { f64::INFINITY };
    json!({ "id": id, "clause": clause, "demand": demand, "capacity": capacity, "ratio": ratio, "unit": unit })
}
/// `segmentChecks(seg, f, W, mat)`: capacity checks of one weld segment at one point.
pub fn segment_checks(seg: &Value, f: &Value, w: &Value, mat: &Value) -> Vec<Value> {
    let g = |o: &Value, k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let l = (g(seg, "y2") - g(seg, "y1")).hypot(g(seg, "z2") - g(seg, "z1"));
    let l = if l == 0.0 { 1.0 } else { l };
    let ty = (g(seg, "y2") - g(seg, "y1")) / l;
    let tz = (g(seg, "z2") - g(seg, "z1")) / l;
    let (qx, qy, qz) = (g(f, "qx"), g(f, "qy"), g(f, "qz"));
    let q = (qx * qx + qy * qy + qz * qz).sqrt();
    let ql = (qy * ty + qz * tz).abs();
    let qin_t = (-qy * tz + qz * ty).abs();
    let mut out = Vec::new();
    let size = g(seg, "size");
    if seg.get("kind").and_then(Value::as_str) == Some("fillet") {
        let a = size / std::f64::consts::SQRT_2;
        if w.get("code").and_then(Value::as_str) == Some("asce-aisc") {
            let sin_t = if q > 1e-12 { (1.0 - (ql / q).min(1.0).powi(2)).max(0.0).sqrt() } else { 0.0 };
            let fnw = 0.60 * g(w, "fexx") * (1.0 + 0.5 * sin_t.powf(1.5));
            out.push(mkcheck("fillet-weld", "AISC 360-16 §J2.4(a), Eq. J2-4, J2-5", q, 0.75 * fnw * a, "N/mm"));
            let t = g(seg, "t");
            if t > 0.0 && g(mat, "fu") != 0.0 {
                out.push(mkcheck("base-shear", "AISC 360-16 §J4.2(b)", q, 0.75 * 0.60 * g(mat, "fu") * t, "N/mm"));
            }
        } else {
            let beta = w.get("betaW").and_then(Value::as_f64).unwrap_or(g(mat, "betaW"));
            let gamma = w.pointer("/na/steel/gammaM2").and_then(Value::as_f64).unwrap_or(1.25);
            out.push(mkcheck(
                "fillet-weld",
                "EN 1993-1-8 §4.5.3.3, Eq. (4.3), (4.4)",
                q,
                g(mat, "fu") / 3.0f64.sqrt() / (beta * gamma) * a,
                "N/mm",
            ));
        }
    } else {
        let t = size;
        let sig = qx.abs() / t;
        let tau = ql.hypot(qin_t) / t;
        if w.get("code").and_then(Value::as_str) == Some("asce-aisc") {
            out.push(mkcheck(
                "butt-normal",
                "AISC 360-16 Table J2.5 (CJP, tension/compression normal to the weld axis)",
                sig,
                0.90 * g(mat, "fy"),
                "MPa",
            ));
            out.push(mkcheck("butt-shear", "AISC 360-16 Table J2.5, §J4.2(a) (CJP, shear)", tau, 0.60 * g(mat, "fy"), "MPa"));
        } else {
            let gamma0 = w.pointer("/na/steel/gammaM0").and_then(Value::as_f64).unwrap_or(1.0);
            let fyd = g(mat, "fy") / gamma0;
            out.push(mkcheck("butt-normal", "EN 1993-1-8 §4.7.1(1) with EN 1993-1-1 (6.1)", sig, fyd, "MPa"));
            out.push(mkcheck("butt-shear", "EN 1993-1-8 §4.7.1(1) with EN 1993-1-1 (6.18)", tau, fyd / 3.0f64.sqrt(), "MPa"));
            out.push(mkcheck(
                "butt-combined",
                "EN 1993-1-8 §4.7.1(1) with EN 1993-1-1 (6.1), von Mises",
                (sig * sig + 3.0 * tau * tau).sqrt(),
                fyd,
                "MPa",
            ));
        }
    }
    out
}
/// Minimum fillet leg (mm) of AISC Table J2.4 for the thinner part t (mm).
pub fn min_leg_aisc(t: f64) -> f64 {
    min_leg().into_iter().find(|(hi, _)| t <= *hi).map_or(8.0, |(_, v)| v)
}
pub fn _keep(_: Option<&Value>) -> Value {
    let mut m = Map::new();
    m.insert("b".into(), json!(beta_w()));
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn weld_group_and_segment_checks() {
        let segs = json!([
            { "id": "s1", "kind": "fillet", "size": 8.0, "y1": 0.0, "z1": -100.0, "y2": 0.0, "z2": 100.0, "t": 10.0 },
            { "id": "s2", "kind": "fillet", "size": 8.0, "y1": -50.0, "z1": 100.0, "y2": 50.0, "z2": 100.0, "t": 10.0 }
        ]);
        let p = group_props(&segs);
        assert!((p["L"].as_f64().unwrap_or(0.0) - 300.0).abs() < 1e-9);
        assert!(p["yc"].as_f64().unwrap_or(0.0).abs() < 1e-9);
        assert!((p["zc"].as_f64().unwrap_or(0.0) - 33.333333333333336).abs() < 1e-9);
        assert!((p["Iy"].as_f64().unwrap_or(0.0) - 1333333.3333333333).abs() < 1e-3);
        assert!((p["Iz"].as_f64().unwrap_or(0.0) - 83333.33333333333).abs() < 1e-3);
        assert!((p["Ip"].as_f64().unwrap_or(0.0) - 1416666.6666666665).abs() < 1e-3);
        let a = [10000.0, 3000.0, -2000.0, 500000.0, 2000000.0, -1000000.0];
        let c = centroid_actions(&p, &a);
        assert_eq!(c["Mx"].as_f64(), Some(600000.0));
        assert!((c["My"].as_f64().unwrap_or(0.0) - 1666666.6666666665).abs() < 1e-6);
        assert!((c["Mz"].as_f64().unwrap_or(0.0) + 1000000.0).abs() < 1e-6);
        let f = line_force_at(&p, &a, 0.0, 100.0);
        assert!((f["qx"].as_f64().unwrap_or(0.0) - 116.66666666666663).abs() < 1e-9);
        assert!((f["qy"].as_f64().unwrap_or(0.0) + 18.235294117647058).abs() < 1e-9);
        assert!((f["qz"].as_f64().unwrap_or(0.0) + 6.666666666666667).abs() < 1e-9);
        let f2 = line_force_at(&p, &a, 50.0, 100.0);
        assert!((f2["qx"].as_f64().unwrap_or(0.0) - 716.6666666666666).abs() < 1e-9);
        assert!((f2["qz"].as_f64().unwrap_or(0.0) - 14.50980392156863).abs() < 1e-9);
        let ws = clean_weld_settings(Some(&json!({ "code": "asce-aisc", "grade": "A992" })));
        assert_eq!(ws["code"], json!("asce-aisc"));
        assert_eq!(ws["grade"], json!("A992"));
        assert_eq!(ws["fexx"].as_f64(), Some(482.6));
        assert_eq!(ws["betaW"], Value::Null);
        assert_eq!(ws["na"]["steel"]["gammaM2"].as_f64(), Some(1.25));
        let mat = json!({ "fy": 345.0, "fu": 450.0, "betaW": Value::Null });
        let chk = segment_checks(&segs[0], &f, &ws, &mat);
        assert_eq!(chk[0]["id"], json!("fillet-weld"));
        assert!((chk[0]["demand"].as_f64().unwrap_or(0.0) - 118.27122011340138).abs() < 1e-9);
        assert!((chk[0]["capacity"].as_f64().unwrap_or(0.0) - 1841.2842289555708).abs() < 1e-6);
        assert!((chk[1]["capacity"].as_f64().unwrap_or(0.0) - 2024.9999999999998).abs() < 1e-6);
        let we = clean_weld_settings(Some(&json!({ "code": "en", "grade": "S355" })));
        let chke = segment_checks(&segs[0], &f, &we, &json!({ "fy": 355.0, "fu": 490.0, "betaW": 0.9 }));
        assert!((chke[0]["capacity"].as_f64().unwrap_or(0.0) - 1422.518487660749).abs() < 1e-6);
        assert_eq!(min_leg_aisc(6.0), 3.0);
        assert_eq!(min_leg_aisc(13.0), 5.0);
        assert_eq!(min_leg_aisc(100.0), 8.0);
    }
}
