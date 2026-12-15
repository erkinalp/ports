//! frame-weld.js (0.10 SU.1811) foundation: weld group line-section properties, the elastic vector line forces,
//! weld-metal settings and the capacity checks of one segment. The full `checkWelds` driver, `perimeterSegments`
//! and report tables follow.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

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

/// `EDITION`.
pub fn edition(code: &str) -> &'static str {
    if code == "en" { "EN 1993-1-8:2005+AC:2009" } else { "ANSI/AISC 360-16 Chapter J" }
}
/// `SOURCES` as the JS module carries them.
pub fn sources() -> Vec<&'static str> {
    vec![
        "ANSI/AISC 360-16, Specification for Structural Steel Buildings, Chapter J: §J2.2a effective area, §J2.2b minimum and maximum size, Table J2.4, §J2.4 Eq. J2-4/J2-5, Table J2.5, §J4.2",
        "ANSI/AISC 360-16 Commentary / AISC Steel Construction Manual 15th ed., Part 8: weld group as lines, elastic vector method; 1.392 kip/in per sixteenth of an inch for an E70 fillet (= 0.75 · 0.60 · 70 · 0.7071 / 16)",
        "EN 1993-1-8:2005+AC:2009: §4.5.1, §4.5.2, §4.5.3.3 Eq. (4.3)-(4.4), Table 4.1, §4.7.1; National Annex γM2 (recommended 1.25) in the project settings",
        "R. J. Blodgett, Design of Welded Structures, James F. Lincoln Arc Welding Foundation, 1966, §7.4 (weld groups treated as lines)",
    ]
}
fn segment_material(seg: &Value, w: &Value) -> Result<Value, &'static str> {
    let g = |k: &str| seg.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let code = w.get("code").and_then(Value::as_str).unwrap_or("asce-aisc");
    let wg = w.get("grade").and_then(Value::as_str).unwrap_or("");
    let g1name = if !g("grade").is_empty() { g("grade") } else { wg.to_string() };
    let g1 = crate::frame_design::grade_props(code, &g1name, seg.get("t").and_then(Value::as_f64).unwrap_or(0.0));
    let g2name = if !g("grade2").is_empty() { g("grade2") } else { g1name.clone() };
    let g2 = crate::frame_design::grade_props(
        code,
        &g2name,
        if g("grade2").is_empty() { seg.get("t").and_then(Value::as_f64).unwrap_or(0.0) } else { 0.0 },
    );
    let (Some(g1), Some(g2)) = (g1, g2) else { return Err("no-grade") };
    let f = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let fu = seg.get("fu").and_then(Value::as_f64).filter(|v| *v > 0.0).unwrap_or_else(|| f(&g1, "fu").min(f(&g2, "fu")));
    let fy = f(&g1, "fy").min(f(&g2, "fy"));
    let mut beta_val = Value::Null;
    if code == "en" && seg.get("kind").and_then(Value::as_str) == Some("fillet") && w.get("betaW").is_none_or(Value::is_null) {
        let key = |n: &str| -> String {
            n.chars().take_while(|c| c.is_ascii_digit() || *c == 'S' || *c == ' ').collect::<String>().trim().to_string()
        };
        let bs = beta_w();
        let b1 = bs.get(key(&g1name).as_str()).and_then(Value::as_f64);
        let b2 = bs.get(key(&g2name).as_str()).and_then(Value::as_f64);
        let (Some(b1), Some(b2)) = (b1, b2) else { return Err("no-beta") };
        beta_val = json!(b1.max(b2));
    }
    Ok(json!({ "fu": fu, "fy": fy, "betaW": beta_val }))
}
fn detailing(seg: &Value, w: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    let g = |k: &str| seg.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let l = seg_len(seg);
    if seg.get("kind").and_then(Value::as_str) == Some("fillet") {
        let size = g("size");
        let t = g("t");
        if w.get("code").and_then(Value::as_str) == Some("asce-aisc") {
            if t > 0.0 && size < min_leg_aisc(t) {
                out.push(json!({ "code": "min-leg", "need": min_leg_aisc(t), "clause": "AISC 360-16 Table J2.4" }));
            }
            if t > 0.0 && size > if t >= 6.0 { t - 2.0 } else { t } {
                out.push(json!({ "code": "max-leg", "need": if t >= 6.0 { t - 2.0 } else { t }, "clause": "AISC 360-16 §J2.2b(b)" }));
            }
            if l < 4.0 * size {
                out.push(json!({ "code": "min-length", "need": 4.0 * size, "clause": "AISC 360-16 §J2.2b(c)" }));
            }
        } else {
            let a = size / std::f64::consts::SQRT_2;
            if a < 3.0 {
                out.push(json!({ "code": "min-throat", "need": 3.0, "clause": "EN 1993-1-8 §4.5.1" }));
            }
            if l < 30.0f64.max(6.0 * a) {
                out.push(json!({ "code": "min-length", "need": 30.0f64.max(6.0 * a), "clause": "EN 1993-1-8 §4.5.1" }));
            }
        }
    }
    out
}
/// `perimeterSegments(shape, size, opts)`: weld segments all round an I/RHS/CHS shape.
pub fn perimeter_segments(shape: &Value, size: f64, opts: Option<&Value>) -> Vec<Value> {
    let parts = opts.and_then(|o| o.get("parts")).and_then(Value::as_str).unwrap_or("all");
    let t = opts.and_then(|o| o.get("t")).and_then(Value::as_f64).filter(|v| *v > 0.0);
    let kind = opts.and_then(|o| o.get("kind")).and_then(Value::as_str).unwrap_or("fillet");
    let grade = opts.and_then(|o| o.get("grade")).and_then(Value::as_str).filter(|s| !s.is_empty());
    let grade2 = opts.and_then(|o| o.get("grade2")).and_then(Value::as_str).filter(|s| !s.is_empty());
    let mut s: Vec<Value> = Vec::new();
    let f = |o: &Value, k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let add = |s: &mut Vec<Value>, y1: f64, z1: f64, y2: f64, z2: f64, tt: Option<f64>| {
        let mut m = Map::new();
        m.insert("id".into(), json!(format!("w{}", s.len() + 1)));
        m.insert("kind".into(), json!(kind));
        m.insert("size".into(), json!(size));
        m.insert("y1".into(), json!(y1));
        m.insert("z1".into(), json!(z1));
        m.insert("y2".into(), json!(y2));
        m.insert("z2".into(), json!(z2));
        if let Some(tt) = tt {
            m.insert("t".into(), json!(tt));
        }
        if let Some(g) = grade {
            m.insert("grade".into(), json!(g));
        }
        if let Some(g) = grade2 {
            m.insert("grade2".into(), json!(g));
        }
        s.push(Value::Object(m));
    };
    match shape.get("kind").and_then(Value::as_str) {
        Some("I") => {
            let (d, bf, tw, tf, r) = (f(shape, "d"), f(shape, "bf"), f(shape, "tw"), f(shape, "tf"), f(shape, "r"));
            let h = d / 2.0;
            if parts != "web" {
                for sg in [1.0, -1.0] {
                    add(&mut s, -bf / 2.0, sg * h, bf / 2.0, sg * h, Some(tf));
                    let zi = sg * (h - tf);
                    add(&mut s, -bf / 2.0, zi, -(tw / 2.0 + r), zi, Some(tf));
                    add(&mut s, tw / 2.0 + r, zi, bf / 2.0, zi, Some(tf));
                }
            }
            if parts != "flanges" {
                for sy in [1.0, -1.0] {
                    add(&mut s, sy * tw / 2.0, -(h - tf - r), sy * tw / 2.0, h - tf - r, Some(tw));
                }
            }
        }
        Some("RHS") => {
            let (h, b) = (f(shape, "h"), f(shape, "b"));
            add(&mut s, -b / 2.0, h / 2.0, b / 2.0, h / 2.0, t);
            add(&mut s, b / 2.0, h / 2.0, b / 2.0, -h / 2.0, t);
            add(&mut s, b / 2.0, -h / 2.0, -b / 2.0, -h / 2.0, t);
            add(&mut s, -b / 2.0, -h / 2.0, -b / 2.0, h / 2.0, t);
        }
        Some("CHS") => {
            let r = f(shape, "D") / 2.0;
            let m = 48usize;
            for i in 0..m {
                let a = 2.0 * std::f64::consts::PI * i as f64 / m as f64;
                let b = 2.0 * std::f64::consts::PI * (i + 1) as f64 / m as f64;
                add(&mut s, r * a.cos(), r * a.sin(), r * b.cos(), r * b.sin(), t);
            }
        }
        _ => {}
    }
    s
}
/// `checkWelds(model, sol, groups, weldIn)`: every strength combination against every group's segments (21 points each).
pub fn check_welds(model: &Value, sol: &Value, groups: &Value, weld_in: Option<&Value>) -> Value {
    let w = clean_weld_settings(weld_in);
    if sol.get("ok").and_then(Value::as_bool) != Some(true) {
        return json!({ "ok": false, "error": "no-solution" });
    }
    let strength: Vec<Value> = model
        .get("combos")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|c| {
            c.get("limit").and_then(Value::as_str) == Some("strength")
                && sol.pointer(&format!("/results/combo:{}", crate::js::string_of(c.get("id")))).is_some()
        })
        .cloned()
        .collect();
    if strength.is_empty() {
        return json!({ "ok": false, "error": "no-combos" });
    }
    let members: Vec<String> =
        model.get("members").and_then(Value::as_array).into_iter().flatten().map(|m| crate::js::string_of(m.get("id"))).collect();
    let mut res = Vec::new();
    for g in groups.as_array().into_iter().flatten() {
        let gid = crate::js::string_of(g.get("id"));
        let member = crate::js::string_of(g.get("member"));
        let end = if g.get("end").and_then(Value::as_str) == Some("j") { "j" } else { "i" };
        let mut row = json!({
            "id": gid, "member": member, "end": end, "ref": crate::js::string_of(g.get("ref")), "status": "ok", "util": 0.0,
            "set": "", "setName": "", "governs": Value::Null, "segments": [], "warnings": []
        });
        let k = members.iter().position(|m| *m == member);
        let segs: Vec<Value> = g
            .get("segments")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|s| {
                let kind = s.get("kind").and_then(Value::as_str).unwrap_or("");
                let size = s.get("size").and_then(Value::as_f64).unwrap_or(f64::NAN);
                ["y1", "z1", "y2", "z2"].iter().all(|k| s.get(*k).and_then(Value::as_f64).is_some_and(f64::is_finite))
                    && seg_len(s) > 0.0
                    && ["fillet", "cjp"].contains(&kind)
                    && size.is_finite()
                    && size > 0.0
            })
            .cloned()
            .collect();
        let Some(k) = k else {
            row["status"] = json!("not-checked");
            row["util"] = Value::Null;
            row["why"] = json!("no-member");
            res.push(row);
            continue;
        };
        if segs.is_empty() {
            row["status"] = json!("not-checked");
            row["util"] = Value::Null;
            row["why"] = json!("no-segments");
            res.push(row);
            continue;
        }
        let mut mats: Vec<Value> = Vec::new();
        let mut bad = None;
        for sgm in &segs {
            match segment_material(sgm, &w) {
                Ok(m) => mats.push(m),
                Err(e) => {
                    bad = Some(e);
                    break;
                }
            }
        }
        if let Some(e) = bad {
            row["status"] = json!("not-checked");
            row["util"] = Value::Null;
            row["why"] = json!(e);
            res.push(row);
            continue;
        }
        let p = group_props(&Value::Array(segs.clone()));
        let mut seg_rows: Vec<Value> = segs
            .iter()
            .enumerate()
            .map(|(i, s)| {
                json!({
                    "id": s.get("id").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("s{}", i + 1)),
                    "kind": s.get("kind").cloned().unwrap_or(Value::Null), "size": s.get("size").cloned().unwrap_or(Value::Null),
                    "length": seg_len(s), "util": 0.0, "set": "", "check": Value::Null, "q": 0.0
                })
            })
            .collect();
        let mut warnings = Vec::new();
        for sgm in &segs {
            for mut ww in detailing(sgm, &w) {
                ww["segment"] = sgm.get("id").cloned().unwrap_or(Value::Null);
                warnings.push(ww);
            }
        }
        let mut per_set = Vec::new();
        let mut row_util = 0.0f64;
        let mut row_set = String::new();
        let mut row_set_name = String::new();
        let mut governs: Option<Value> = None;
        for cb in &strength {
            let cb_id = crate::js::string_of(cb.get("id"));
            let cb_name = crate::js::string_of(cb.get("name"));
            let ends = sol.pointer(&format!("/results/combo:{cb_id}/ends")).and_then(Value::as_array).cloned().unwrap_or_default();
            let base = 12 * k + if end == "j" { 6 } else { 0 };
            let e: Vec<f64> = (base..base + 6).map(|i| ends.get(i).and_then(Value::as_f64).unwrap_or(0.0)).collect();
            let c = centroid_actions(&p, &e);
            let mut set_worst: Option<Value> = None;
            for (i, sgm) in segs.iter().enumerate() {
                let g = |key: &str| sgm.get(key).and_then(Value::as_f64).unwrap_or(0.0);
                for pt in 0..21usize {
                    let u = pt as f64 / 20.0;
                    let y = g("y1") + (g("y2") - g("y1")) * u;
                    let z = g("z1") + (g("z2") - g("z1")) * u;
                    let f = line_force_at(&p, &e, y, z);
                    let cks = segment_checks(sgm, &f, &w, mats.get(i).unwrap_or(&json!({})));
                    for ck in cks {
                        let ratio = ck.get("ratio").and_then(Value::as_f64).unwrap_or(0.0);
                        let seg_id = seg_rows.get(i).and_then(|r| r.get("id")).cloned().unwrap_or(Value::Null);
                        let cand = json!({
                            "id": ck.get("id"), "clause": ck.get("clause"), "demand": ck.get("demand"), "capacity": ck.get("capacity"),
                            "unit": ck.get("unit"), "ratio": ratio, "segment": seg_id, "s": u, "f": f, "set": cb_id, "setName": cb_name
                        });
                        if set_worst.as_ref().and_then(|x| x.get("ratio")).and_then(Value::as_f64).is_none_or(|r| ratio > r) {
                            set_worst = Some(cand);
                        }
                        if let Some(sr) = seg_rows.get_mut(i)
                            && sr.get("util").and_then(Value::as_f64).is_none_or(|u0| ratio > u0)
                        {
                            sr["util"] = json!(ratio);
                            sr["set"] = json!(cb_id);
                            sr["setName"] = json!(cb_name);
                            sr["check"] = json!({ "id": ck.get("id"), "clause": ck.get("clause"), "demand": ck.get("demand"), "capacity": ck.get("capacity"), "unit": ck.get("unit"), "s": u });
                            let (qx, qy, qz) = (
                                f.get("qx").and_then(Value::as_f64).unwrap_or(0.0),
                                f.get("qy").and_then(Value::as_f64).unwrap_or(0.0),
                                f.get("qz").and_then(Value::as_f64).unwrap_or(0.0),
                            );
                            sr["q"] = json!((qx * qx + qy * qy + qz * qz).sqrt());
                        }
                    }
                }
            }
            let set_w = set_worst.unwrap_or(json!({ "ratio": -1.0 }));
            let set_util = set_w.get("ratio").and_then(Value::as_f64).unwrap_or(-1.0);
            per_set.push(json!({ "set": cb_id, "name": cb_name, "util": set_util, "centroid": c, "worst": set_w }));
            if set_util > row_util || governs.is_none() {
                row_util = set_util;
                row_set = cb_id.clone();
                row_set_name = cb_name.clone();
                governs = Some(json!({
                    "segment": set_w.get("segment"), "s": set_w.get("s"), "check": set_w.get("id"), "clause": set_w.get("clause"),
                    "demand": set_w.get("demand"), "capacity": set_w.get("capacity"), "unit": set_w.get("unit"), "f": set_w.get("f")
                }));
            }
        }
        row["util"] = json!(row_util);
        row["set"] = json!(row_set);
        row["setName"] = json!(row_set_name);
        row["governs"] = governs.unwrap_or(Value::Null);
        row["props"] = p;
        row["sets"] = Value::Array(per_set);
        row["segments"] = Value::Array(seg_rows);
        row["warnings"] = Value::Array(warnings);
        row["status"] = json!(if row_util > 1.0 { "fail" } else { "ok" });
        res.push(row);
    }
    let checked: Vec<&Value> = res.iter().filter(|r| r.get("util").and_then(Value::as_f64).is_some()).collect();
    let mut clauses: Vec<String> = Vec::new();
    for r in &checked {
        for sgm in r.get("segments").and_then(Value::as_array).into_iter().flatten() {
            if let Some(c) = sgm.pointer("/check/clause").and_then(Value::as_str)
                && !clauses.contains(&c.to_string())
            {
                clauses.push(c.to_string());
            }
        }
    }
    clauses.sort();
    let max_util = checked.iter().filter_map(|r| r.get("util").and_then(Value::as_f64)).fold(0.0f64, f64::max);
    let failed = checked.iter().filter(|r| r.get("status").and_then(Value::as_str) == Some("fail")).count();
    let code = w.get("code").and_then(Value::as_str).unwrap_or("asce-aisc").to_string();
    json!({
        "ok": true, "code": code, "edition": edition(&code), "weld": w, "groups": res, "max": max_util,
        "counts": { "groups": res.len(), "failed": failed, "notChecked": res.len() - checked.len(), "combos": strength.len() },
        "clauses": clauses, "sources": sources()
    })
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
        // checkWelds driver and perimeter segments
        let model = json!({ "members": [{ "id": "m1" }], "combos": [{ "id": "C1", "name": "C1", "limit": "strength" }, { "id": "C2", "name": "C2", "limit": "service" }] });
        let mut ends = vec![0.0; 12];
        ends[0] = 10000.0;
        ends[1] = 3000.0;
        ends[2] = -2000.0;
        ends[3] = 500000.0;
        ends[4] = 2000000.0;
        ends[5] = -1000000.0;
        let sol = json!({ "ok": true, "results": { "combo:C1": { "ends": ends } } });
        let groups = json!([{ "id": "g1", "member": "m1", "end": "i", "segments": [{ "id": "s1", "kind": "fillet", "size": 8.0, "y1": 0.0, "z1": -100.0, "y2": 0.0, "z2": 100.0, "t": 10.0 }] }]);
        let r = check_welds(&model, &sol, &groups, Some(&json!({ "code": "asce-aisc", "grade": "A992" })));
        assert_eq!(r["ok"], json!(true));
        assert_eq!(r["code"], json!("asce-aisc"));
        assert!((r["max"].as_f64().unwrap_or(0.0) - 0.19281892085155958).abs() < 1e-9);
        assert_eq!(r["counts"]["combos"], json!(1));
        let g = &r["groups"][0];
        assert_eq!(g["status"], json!("ok"));
        assert_eq!(g["set"], json!("C1"));
        assert_eq!(g["governs"]["segment"], json!("s1"));
        assert_eq!(g["governs"]["s"].as_f64(), Some(1.0));
        assert_eq!(g["governs"]["check"], json!("fillet-weld"));
        assert!((g["governs"]["demand"].as_f64().unwrap_or(0.0) - 355.2463933666322).abs() < 1e-9);
        assert!((g["governs"]["capacity"].as_f64().unwrap_or(0.0) - 1842.3834745974768).abs() < 1e-6);
        assert_eq!(g["segments"][0]["check"]["id"], json!("fillet-weld"));
        assert!((g["segments"][0]["check"]["s"].as_f64().unwrap_or(0.0) - 1.0).abs() < 1e-12);
        assert_eq!(r["clauses"][0], json!("AISC 360-16 §J2.4(a), Eq. J2-4, J2-5"));
        let pi = perimeter_segments(&json!({ "kind": "I", "d": 200.0, "bf": 100.0, "tw": 8.0, "tf": 12.0, "r": 10.0 }), 6.0, None);
        assert_eq!(pi.len(), 8);
        assert_eq!(pi[0]["id"], json!("w1"));
        assert_eq!(pi[0]["y1"].as_f64(), Some(-50.0));
        assert_eq!(pi[0]["z1"].as_f64(), Some(100.0));
        assert_eq!(pi[0]["t"].as_f64(), Some(12.0));
        assert_eq!(pi[6]["y1"].as_f64(), Some(4.0));
        assert_eq!(pi[6]["t"].as_f64(), Some(8.0));
        let pr = perimeter_segments(&json!({ "kind": "RHS", "h": 100.0, "b": 50.0 }), 6.0, Some(&json!({ "t": 5.0 })));
        assert_eq!(pr.len(), 4);
        assert_eq!(pr[0]["t"].as_f64(), Some(5.0));
        assert_eq!(perimeter_segments(&json!({ "kind": "CHS", "D": 100.0 }), 6.0, None).len(), 48);
    }
}
