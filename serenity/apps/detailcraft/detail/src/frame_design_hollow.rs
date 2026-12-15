//! frame-design-hollow.js — member checks of rectangular/square hollow sections (RHS/SHS) and round hollow sections
//! (CHS/pipe) to ANSI/AISC 360-16 (LRFD) and EN 1993-1-1:2005+A1:2014 (0.10 SU.1811). The limits of what is not
//! built are reported as `why` (slender walls, noncompact bending, LTB of HSS beyond Lp, EN class 4, torsion).

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::too_many_lines)]

use serde_json::{Value, json};

pub const SQRT3: f64 = 1.7320508075688772;
fn f(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
/// `hollowShape(sec)` → `{ kind, h, b, t, ro, hot }` or `{ kind:'CHS', D, t, hot }` or null.
pub fn hollow_shape(sec: &Value) -> Option<Value> {
    let s = sec.get("shape")?;
    let ok = |v: f64, lo: f64| v.is_finite() && v >= lo;
    match s.get("kind").and_then(Value::as_str)? {
        "RHS" => {
            let (h, b, t) = (f(s, "h"), f(s, "b"), f(s, "t"));
            if ok(h, 1.0) && ok(b, 1.0) && ok(t, 0.1) && 2.0 * t < h.min(b) {
                let ro = if ok(f(s, "ro"), 0.0) { f(s, "ro") } else { 2.0 * t };
                return Some(
                    json!({ "kind": "RHS", "h": h, "b": b, "t": t, "ro": ro, "hot": s.get("hot").is_some_and(|v| v == &json!(true)) }),
                );
            }
            None
        }
        "CHS" => {
            let (d, t) = (f(s, "D"), f(s, "t"));
            if ok(d, 1.0) && ok(t, 0.1) && 2.0 * t < d {
                return Some(json!({ "kind": "CHS", "D": d, "t": t, "hot": s.get("hot").is_some_and(|v| v == &json!(true)) }));
            }
            None
        }
        _ => None,
    }
}
fn plastic_rr(hh: f64, bb: f64, r: f64) -> f64 {
    let fc = (10.0 - 3.0 * std::f64::consts::PI) / (3.0 * (4.0 - std::f64::consts::PI));
    bb * hh * hh / 4.0 - 4.0 * (1.0 - std::f64::consts::PI / 4.0) * r * r * (hh / 2.0 - fc * r)
}
fn plastic_rhs(h: f64, b: f64, t: f64, ro: f64) -> f64 {
    plastic_rr(h, b, ro) - plastic_rr(h - 2.0 * t, b - 2.0 * t, (ro - t).max(0.0))
}
/// `props(shape, sec)` → hollow section properties.
pub fn props(shape: &Value, sec: &Value) -> Value {
    let (a, iy, iz) = (f(sec, "A"), f(sec, "Iy"), f(sec, "Iz"));
    if shape.get("kind").and_then(Value::as_str) == Some("CHS") {
        let (d, t) = (f(shape, "D"), f(shape, "t"));
        let di = d - 2.0 * t;
        let zx = (d * d * d - di * di * di) / 6.0;
        return json!({
            "kind": "CHS", "D": d, "t": t, "A": a, "Iy": iy, "Iz": iz, "J": f(sec, "J"),
            "rx": (iy / a).sqrt(), "ry": (iz / a).sqrt(), "Sx": iy / (d / 2.0), "Sy": iz / (d / 2.0),
            "Zx": zx, "Zy": zx, "dt": d / t, "Av": 2.0 * a / std::f64::consts::PI
        });
    }
    let (h, b, t, ro) = (f(shape, "h"), f(shape, "b"), f(shape, "t"), f(shape, "ro"));
    let zx = plastic_rhs(h, b, t, ro);
    let zy = plastic_rhs(b, h, t, ro);
    json!({
        "kind": "RHS", "h": h, "b": b, "t": t, "A": a, "Iy": iy, "Iz": iz, "J": f(sec, "J"),
        "rx": (iy / a).sqrt(), "ry": (iz / a).sqrt(), "Sx": iy / (h / 2.0), "Sy": iz / (b / 2.0),
        "Zx": zx, "Zy": zy, "ht": (h - 3.0 * t) / t, "bt": (b - 3.0 * t) / t,
        "Avz": a * h / (b + h), "Avy": a * b / (b + h), "square": (h - b).abs() < 1e-9
    })
}
/// AISC 360-16 hollow section wall slenderness refusals.
pub fn aisc_slender(p: &Value, fy: f64, e: f64) -> Value {
    let k = (e / fy).sqrt();
    let mut comp = Value::Null;
    let mut bend = Value::Null;
    if p.get("kind").and_then(Value::as_str) == Some("RHS") {
        if f(p, "ht").max(f(p, "bt")) > 1.40 * k {
            comp = json!({ "why": "slender-compression", "clause": "E7" });
        }
        if f(p, "bt") > 1.12 * k || f(p, "ht") > 2.42 * k {
            bend = json!({ "why": "noncompact-hss", "clause": "F7" });
        }
    } else {
        if f(p, "dt") > 0.11 * e / fy {
            comp = json!({ "why": "slender-compression", "clause": "E7" });
        }
        if f(p, "dt") > 0.07 * e / fy {
            bend = json!({ "why": "noncompact-hss", "clause": "F8" });
        }
    }
    json!({ "compression": comp, "bending": bend })
}
/// AISC tension D2(a).
pub fn aisc_tension(p: &Value, fy: f64) -> Value {
    json!({ "phiPn": 0.9 * fy * f(p, "A"), "clause": "D2(a)" })
}
/// AISC compression E3 (closed sections: no E4 torsional).
pub fn aisc_compression(p: &Value, fy: f64, e: f64, lcy: f64, lcz: f64) -> Value {
    let klry = lcy / f(p, "rx");
    let klrz = lcz / f(p, "ry");
    let fe = std::f64::consts::PI * std::f64::consts::PI * e / klry.max(klrz).powi(2);
    let fcr = if fy / fe <= 2.25 { (0.658f64).powf(fy / fe) * fy } else { 0.877 * fe };
    json!({ "phiPn": 0.9 * fcr * f(p, "A"), "Fe": fe, "Fcr": fcr, "KLry": klry, "KLrz": klrz })
}
/// AISC flexure F7/F8 compact walls (and the LTB refusal beyond Lp).
pub fn aisc_flexure(p: &Value, fy: f64, e: f64, lb: f64) -> Value {
    let mut out = json!({
        "major": { "phiMn": 0.9 * fy * f(p, "Zx") }, "minor": { "phiMn": 0.9 * fy * f(p, "Zy") }, "ltb": Value::Null
    });
    if p.get("kind").and_then(Value::as_str) == Some("RHS") && p.get("square") != Some(&json!(true)) && f(p, "h") > f(p, "b") {
        let mp = fy * f(p, "Zx");
        let lp = 0.13 * e * f(p, "ry") * (f(p, "J") * f(p, "A")).sqrt() / mp;
        if lb > lp {
            out["ltb"] = json!({ "Lp": lp, "why": "ltb-hss", "clause": "F7.4" });
        }
    }
    out
}
/// AISC shear G4/G5.
pub fn aisc_shear(p: &Value, fy: f64, e: f64) -> Value {
    if p.get("kind").and_then(Value::as_str) == Some("RHS") {
        let c = crate::frame_design_aisc::cv(f(p, "ht"), 5.0, fy, e);
        return json!({
            "z": { "phiVn": 0.9 * 0.6 * fy * (2.0 * f(p, "h") * f(p, "t")) * c, "clause": "G4" },
            "y": { "phiVn": 0.9 * 0.6 * fy * (2.0 * f(p, "b") * f(p, "t")) * (1.0f64).min(crate::frame_design_aisc::cv(f(p, "bt"), 5.0, fy, e)), "clause": "G4" }
        });
    }
    let fcr = (0.78 * e / f(p, "dt").powf(1.5)).min(0.6 * fy);
    let v = json!({ "phiVn": 0.9 * fcr * f(p, "A") / 2.0, "clause": "G5" });
    json!({ "z": v, "y": v })
}
/// EN Table 5.2 classification of internal parts (RHS) and tubes (CHS).
pub fn en_classify(p: &Value, fy: f64) -> Value {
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
    if p.get("kind").and_then(Value::as_str) == Some("CHS") {
        let e2 = eps * eps;
        let dt = f(p, "dt");
        let k = if dt <= 50.0 * e2 {
            1
        } else if dt <= 70.0 * e2 {
            2
        } else if dt <= 90.0 * e2 {
            3
        } else {
            4
        };
        return json!({ "compression": k, "bending": k, "epsilon": eps });
    }
    let flange = cls(f(p, "bt").max(f(p, "ht")), 33.0, 38.0, 42.0);
    let flange_b = cls(f(p, "bt"), 33.0, 38.0, 42.0);
    let web_b = cls(f(p, "ht"), 72.0, 83.0, 124.0);
    let flange_b2 = cls(f(p, "ht"), 33.0, 38.0, 42.0);
    let web_b2 = cls(f(p, "bt"), 72.0, 83.0, 124.0);
    json!({
        "compression": flange,
        "bending": flange_b.max(web_b).max(flange_b2).max(web_b2), "epsilon": eps
    })
}
/// EN 6.2 resistances of hollow sections.
pub fn en_resist(p: &Value, fy: f64, na: &Value, cls: i64) -> Value {
    let g0 = na.get("gammaM0").and_then(Value::as_f64).unwrap_or(1.0);
    let w = |pl: f64, el: f64| if cls <= 2 { pl } else { el };
    let npl = f(p, "A") * fy / g0;
    let my = w(f(p, "Zx"), f(p, "Sx")) * fy / g0;
    let mz = w(f(p, "Zy"), f(p, "Sy")) * fy / g0;
    let (avz, avy) =
        if p.get("kind").and_then(Value::as_str) == Some("CHS") { (f(p, "Av"), f(p, "Av")) } else { (f(p, "Avz"), f(p, "Avy")) };
    json!({
        "Npl": npl, "MyRd": my, "MzRd": mz,
        "VzRd": avz * fy / (SQRT3 * g0), "VyRd": avy * fy / (SQRT3 * g0),
        "Mply": f(p, "Zx") * fy / g0, "Mplz": f(p, "Zy") * fy / g0
    })
}
/// EN 6.3.1 flexural buckling of hollow sections (curve c cold formed; a hot finished).
pub fn en_buckling(p: &Value, fy: f64, e: f64, lcy: f64, lcz: f64, na: &Value, hot: bool) -> Value {
    let curve = if hot { "a" } else { "c" };
    let alpha = if hot { 0.21 } else { 0.49 };
    let na_val = f(p, "A") * fy;
    let lam_y = (na_val / (std::f64::consts::PI * std::f64::consts::PI * e * f(p, "Iy") / (lcy * lcy))).sqrt();
    let lam_z = (na_val / (std::f64::consts::PI * std::f64::consts::PI * e * f(p, "Iz") / (lcz * lcz))).sqrt();
    let chi_y = crate::frame_design_en::chi_of(lam_y, alpha, 0.2);
    let chi_z = crate::frame_design_en::chi_of(lam_z, alpha, 0.2);
    let gm1 = na.get("gammaM1").and_then(Value::as_f64).unwrap_or(1.0);
    json!({
        "NbRd": chi_y.min(chi_z) * na_val / gm1, "chiY": chi_y, "chiZ": chi_z,
        "lamY": lam_y, "lamZ": lam_z, "curve": curve
    })
}
/// EN 6.2.9.1 time moment + axial for hollow sections.
pub fn en_moment_axial(p: &Value, fy: f64, na: &Value, cls: i64, n: f64, my: f64, mz: f64) -> Value {
    let r = en_resist(p, fy, na, cls);
    let g = |k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    if cls == 3 {
        let ratio = (n.abs() / f(p, "A") + my.abs() / f(p, "Sx") + mz.abs() / f(p, "Sy"))
            / (fy / na.get("gammaM0").and_then(Value::as_f64).unwrap_or(1.0));
        return json!({ "ratio": ratio, "eq": "6.42" });
    }
    let nn = n.abs() / g("Npl");
    if nn >= 1.0 {
        return json!({ "ratio": f64::INFINITY, "eq": "6.41" });
    }
    if p.get("kind").and_then(Value::as_str) == Some("CHS") {
        let mn = g("Mply") * (1.0 - nn.powf(1.7));
        return json!({ "ratio": (my.hypot(mz) / mn).powi(2), "eq": "6.41" });
    }
    let aw = ((f(p, "A") - 2.0 * f(p, "b") * f(p, "t")) / f(p, "A")).min(0.5);
    let af = ((f(p, "A") - 2.0 * f(p, "h") * f(p, "t")) / f(p, "A")).min(0.5);
    let mny = (g("Mply") * (1.0 - nn) / (1.0 - 0.5 * aw)).min(g("Mply"));
    let mnz = (g("Mplz") * (1.0 - nn) / (1.0 - 0.5 * af)).min(g("Mplz"));
    let ex = (1.66 / (1.0 - 1.13 * nn * nn)).min(6.0);
    json!({ "ratio": (my.abs() / mny).powf(ex) + (mz.abs() / mnz).powf(ex), "eq": "6.41" })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame_design::clean_steel_na;
    use serde_json::json;
    #[test]
    fn hollow_section_checks() {
        let rhs_sec =
            json!({ "shape": { "kind": "RHS", "h": 200.0, "b": 100.0, "t": 6.0 }, "A": 3400.0, "Iy": 2.1e7, "Iz": 6.4e6, "J": 2.5e7 });
        let chs_sec = json!({ "shape": { "kind": "CHS", "D": 200.0, "t": 8.0 }, "A": 4825.0, "Iy": 2.2e7, "Iz": 2.2e7, "J": 4.4e7 });
        let sr = hollow_shape(&rhs_sec).expect("shape rhs");
        let sc = hollow_shape(&chs_sec).expect("shape chs");
        assert_eq!(sr["ro"].as_f64(), Some(12.0));
        assert_eq!(sr["hot"], json!(false));
        assert!(hollow_shape(&json!({ "shape": { "kind": "RHS", "h": 100.0, "b": 100.0, "t": 60.0 } })).is_none());
        let pr = props(&sr, &rhs_sec);
        let pc = props(&sc, &chs_sec);
        assert_eq!(pr["Zx"].as_f64(), Some(213265.69657971733));
        assert_eq!(pr["Zy"].as_f64(), Some(131501.09625033254));
        assert!((pr["rx"].as_f64().unwrap_or(0.0) - 78.59052479933757).abs() < 1e-12);
        assert!((pr["Avz"].as_f64().unwrap_or(0.0) - 2266.6666666666665).abs() < 1e-9);
        assert_eq!(pr["ht"].as_f64(), Some(30.333333333333332));
        assert_eq!(pr["bt"].as_f64(), Some(13.666666666666666));
        assert!((pc["Zx"].as_f64().unwrap_or(0.0) - 295082.6666666667).abs() < 1e-9);
        assert_eq!(pc["dt"].as_f64(), Some(25.0));
        assert!((pc["Av"].as_f64().unwrap_or(0.0) - 3071.6904016735803).abs() < 1e-9);
        let slr = aisc_slender(&pr, 345.0, 200000.0);
        assert_eq!(slr["compression"], Value::Null);
        assert_eq!(slr["bending"], Value::Null);
        assert_eq!(aisc_tension(&pr, 345.0)["phiPn"].as_f64(), Some(1055700.0));
        let comp = aisc_compression(&pr, 345.0, 200000.0, 4000.0, 4000.0);
        assert!((comp["phiPn"].as_f64().unwrap_or(0.0) - 566882.3513757634).abs() < 1e-6);
        assert!((comp["Fe"].as_f64().unwrap_or(0.0) - 232.2259859079849).abs() < 1e-9);
        let fl = aisc_flexure(&pr, 345.0, 200000.0, 2000.0);
        assert!((fl["major"]["phiMn"].as_f64().unwrap_or(0.0) - 66218998.78800223).abs() < 1e-6);
        assert!((fl["minor"]["phiMn"].as_f64().unwrap_or(0.0) - 40831090.385728255).abs() < 1e-6);
        assert_eq!(fl["ltb"], Value::Null);
        let sh = aisc_shear(&pr, 345.0, 200000.0);
        assert_eq!(sh["z"]["phiVn"].as_f64(), Some(447120.0));
        assert_eq!(sh["y"]["phiVn"].as_f64(), Some(223560.0));
        let shc = aisc_shear(&pc, 345.0, 200000.0);
        assert!((shc["z"]["phiVn"].as_f64().unwrap_or(0.0) - 449448.75).abs() < 1e-9);
        let na = clean_steel_na(None);
        assert_eq!(en_classify(&pr, 345.0)["compression"].as_f64(), Some(2.0));
        assert_eq!(en_classify(&pr, 345.0)["bending"].as_f64(), Some(2.0));
        assert_eq!(en_classify(&pc, 345.0)["compression"].as_f64(), Some(1.0));
        let rr = en_resist(&pr, 345.0, &na, 1);
        assert_eq!(rr["Npl"].as_f64(), Some(1173000.0));
        assert!((rr["MyRd"].as_f64().unwrap_or(0.0) - 73576665.32000248).abs() < 1e-6);
        assert!((rr["MzRd"].as_f64().unwrap_or(0.0) - 45367878.20636473).abs() < 1e-6);
        assert!((rr["VzRd"].as_f64().unwrap_or(0.0) - 451487.91050628736).abs() < 1e-9);
        let bk = en_buckling(&pr, 345.0, 200000.0, 4000.0, 4000.0, &na, false);
        assert!((bk["NbRd"].as_f64().unwrap_or(0.0) - 498370.65508086584).abs() < 1e-6);
        assert!((bk["chiZ"].as_f64().unwrap_or(0.0) - 0.42486841865376457).abs() < 1e-12);
        assert_eq!(bk["curve"], json!("c"));
        let ma = en_moment_axial(&pr, 345.0, &na, 1, 100000.0, 50000000.0, 10000000.0);
        assert!((ma["ratio"].as_f64().unwrap_or(0.0) - 0.6034099626169125).abs() < 1e-12);
        assert_eq!(ma["eq"], json!("6.41"));
        let mac = en_moment_axial(&pc, 345.0, &na, 1, 100000.0, 50000000.0, 10000000.0);
        assert!((mac["ratio"].as_f64().unwrap_or(0.0) - 0.2551326062305617).abs() < 1e-12);
    }
}
