//! frame-design.js (code-neutral foundation, 0.7 SU.878): steel grade tables, `gradeProps`, the editable National Annex
//! cleaning, `cleanDesign`, I-shape records and the utilisation colour ramp. The member checks themselves wait for the
//! solved-frame diagram and code modules.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::collapsible_if,
    clippy::too_many_lines
)]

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

fn at_val(x: &[f64], a: &[f64], xq: f64) -> f64 {
    if x.is_empty() || a.is_empty() {
        return 0.0;
    }
    if xq <= x[0] {
        return a[0];
    }
    let n = x.len() - 1;
    if xq >= x[n] {
        return a.get(n).copied().unwrap_or(0.0);
    }
    let mut k = 0usize;
    while k + 1 < x.len() && x[k + 1] < xq {
        k += 1;
    }
    let f = if k + 1 < x.len() { (xq - x[k]) / if x[k + 1] - x[k] != 0.0 { x[k + 1] - x[k] } else { 1.0 } } else { 0.0 };
    a[k] + f * (a.get(k + 1).copied().unwrap_or(a[k]) - a[k])
}
fn seg_vals(d: &Value, x0: f64, x1: f64, keys: &[&str]) -> Value {
    let arr = |k: &str| -> Vec<f64> { d.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect() };
    let dx = arr("x");
    let inner: Vec<usize> = (0..dx.len()).filter(|&k| dx[k] > x0 + 1e-9 && dx[k] < x1 - 1e-9).collect();
    let xs: Vec<f64> = std::iter::once(x0).chain(inner.iter().map(|&k| dx[k])).chain(std::iter::once(x1)).collect();
    let mut out = Map::new();
    out.insert("x".into(), json!(xs));
    for key in keys {
        let a = arr(key);
        let mut vals: Vec<f64> = vec![at_val(&dx, &a, x0)];
        vals.extend(inner.iter().map(|&k| a.get(k).copied().unwrap_or(0.0)));
        vals.push(at_val(&dx, &a, x1));
        out.insert((*key).into(), json!(vals));
    }
    Value::Object(out)
}
fn quart(x: &[f64], m: &[f64]) -> Value {
    let l = x.last().copied().unwrap_or(0.0) - x.first().copied().unwrap_or(0.0);
    let q = |f: f64| at_val(x, m, x.first().copied().unwrap_or(0.0) + f * l).abs();
    let mx = m.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    json!({ "max": mx, "a": q(0.25), "b": q(0.5), "c": q(0.75) })
}
fn max_abs_arr(v: &Value) -> f64 {
    v.as_array().into_iter().flatten().filter_map(Value::as_f64).map(f64::abs).fold(0.0f64, f64::max)
}
fn min_arr(v: &Value) -> f64 {
    v.as_array().into_iter().flatten().filter_map(Value::as_f64).fold(f64::INFINITY, f64::min)
}
fn max_arr(v: &Value) -> f64 {
    v.as_array().into_iter().flatten().filter_map(Value::as_f64).fold(f64::NEG_INFINITY, f64::max)
}
fn add_check(out: &mut Vec<Value>, id: &str, clause: &str, demand: f64, capacity: f64, unit: &str, x: Value) {
    let ratio = if capacity > 0.0 { demand / capacity } else { f64::INFINITY };
    out.push(json!({ "id": id, "clause": clause, "demand": demand, "capacity": capacity, "ratio": ratio, "unit": unit, "x": x }));
}
fn member_setup(model: &Value, prep: &Value, k: usize, design: &Value, e: f64, g: f64) -> Value {
    let m = model.pointer(&format!("/members/{k}")).cloned().unwrap_or(Value::Null);
    let mid = crate::js::string_of(m.get("id"));
    let sec_id = m.get("section").cloned().unwrap_or(Value::Null);
    let sec = model
        .get("sections")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|s| s.get("id") == Some(&sec_id))
        .cloned()
        .unwrap_or(Value::Null);
    let ov = design.get("overrides").and_then(|o| o.get(&mid)).cloned().unwrap_or(Value::Null);
    let base = json!({ "id": mid, "ref": crate::js::string_of(m.pointer("/from/ref")), "section": sec.get("name").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| crate::js::string_of(m.get("section"))) });
    let hollow = if super::frame_design::shape_of(&sec).is_some() { None } else { super::frame_design_hollow::hollow_shape(&sec) };
    let shape = super::frame_design::shape_of(&sec).or(hollow.clone());
    let Some(shape) = shape else {
        let mut b = base;
        b["skip"] = json!("no-shape");
        return b;
    };
    if shape.get("welded").and_then(Value::as_bool) == Some(true) {
        let mut b = base;
        b["skip"] = json!("welded");
        return b;
    }
    let code = design.get("code").and_then(Value::as_str).unwrap_or("none");
    let grade = ov
        .get("grade")
        .and_then(Value::as_str)
        .filter(|x| !x.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| design.get("grade").and_then(Value::as_str).unwrap_or("").to_string());
    let tmax = if hollow.is_some() {
        hollow.as_ref().and_then(|h| h.get("t")).and_then(Value::as_f64).unwrap_or(0.0)
    } else {
        shape.get("tf").and_then(Value::as_f64).unwrap_or(0.0).max(shape.get("tw").and_then(Value::as_f64).unwrap_or(0.0))
    };
    let Some(gp) = super::frame_design::grade_props(code, &grade, tmax) else {
        let mut b = base;
        b["skip"] = json!("no-grade");
        return b;
    };
    let l = prep.pointer(&format!("/mem/{k}/ax/L")).and_then(Value::as_f64).unwrap_or(0.0);
    let ratio = design.get("lbRatio").and_then(Value::as_f64).unwrap_or(1.0);
    let lb = l.min(ov.get("lb").and_then(Value::as_f64).unwrap_or(ratio * l));
    let nseg_i = (l / lb - 1e-9).ceil();
    let nseg = if nseg_i.is_finite() { (nseg_i as i64).max(1) as usize } else { 1 };
    let bounds: Vec<f64> = (0..=nseg).map(|i| l.min(i as f64 * lb)).collect();
    let ky = ov.get("ky").and_then(Value::as_f64).unwrap_or(design.get("ky").and_then(Value::as_f64).unwrap_or(1.0));
    let kz = ov.get("kz").and_then(Value::as_f64).unwrap_or(design.get("kz").and_then(Value::as_f64).unwrap_or(1.0));
    let mut b = base;
    b["shape"] = shape;
    b["hollow"] = json!(hollow.is_some());
    b["sec"] = sec;
    b["L"] = json!(l);
    b["lb"] = json!(lb);
    b["bounds"] = json!(bounds);
    b["ky"] = json!(ky);
    b["kz"] = json!(kz);
    b["grade"] = json!(grade);
    b["fy"] = gp.get("fy").cloned().unwrap_or(json!(0.0));
    b["fu"] = gp.get("fu").cloned().unwrap_or(json!(0.0));
    b["E"] = json!(e);
    b["G"] = json!(g);
    b["Lcy"] = json!(ky * l);
    b["Lcz"] = json!(kz * lb);
    b["Lt"] = json!(lb);
    b
}
fn check_aisc(s: &Value, d: &Value) -> Value {
    let shape = s.get("shape").cloned().unwrap_or(Value::Null);
    let sec = s.get("sec").cloned().unwrap_or(Value::Null);
    let p = super::frame_design_aisc::props(&shape, &sec);
    let fy = s.get("fy").and_then(Value::as_f64).unwrap_or(0.0);
    let e = s.get("E").and_then(Value::as_f64).unwrap_or(0.0);
    let g = s.get("G").and_then(Value::as_f64).unwrap_or(0.0);
    let fu = s.get("fu").and_then(Value::as_f64).unwrap_or(0.0);
    let sl = super::frame_design_aisc::slender(&p, fy, e);
    let nmin = min_arr(d.get("N").unwrap_or(&Value::Null));
    let skip_comp = sl.get("compression").is_some_and(|v| !v.is_null()) && nmin < -1.0;
    if sl.get("bending").is_some_and(|v| !v.is_null())
        && max_abs_arr(d.get("My").unwrap_or(&Value::Null)).max(max_abs_arr(d.get("Mz").unwrap_or(&Value::Null))) > 1000.0
    {
        if let Some(b) = sl.get("bending") {
            return json!({ "skip": b.get("why").cloned().unwrap_or(Value::Null), "clause": format!("AISC 360-16 §{}", b.get("clause").and_then(Value::as_str).unwrap_or("")) });
        }
    }
    let mut out: Vec<Value> = Vec::new();
    let nmax = max_arr(d.get("N").unwrap_or(&Value::Null));
    let t = super::frame_design_aisc::tension(&p, fy, fu, None);
    if nmax > 0.0 {
        add_check(
            &mut out,
            "tension",
            &format!("AISC 360-16 §{}", t["clause"].as_str().unwrap_or("")),
            nmax,
            t["phiPn"].as_f64().unwrap_or(0.0),
            "N",
            Value::Null,
        );
    }
    let c = super::frame_design_aisc::compression(
        &p,
        fy,
        e,
        g,
        s.get("Lcy").and_then(Value::as_f64).unwrap_or(0.0),
        s.get("Lcz").and_then(Value::as_f64).unwrap_or(0.0),
        s.get("Lt").and_then(Value::as_f64).unwrap_or(0.0),
    );
    if nmin < -1.0 && !skip_comp {
        add_check(
            &mut out,
            "compression",
            &format!("AISC 360-16 §E3{}", if c["mode"] == json!("t") { ", E4" } else { "" }),
            -nmin,
            c["phiPn"].as_f64().unwrap_or(0.0),
            "N",
            Value::Null,
        );
    }
    let minor = super::frame_design_aisc::flexure_minor(&p, fy, e);
    let vmaj = super::frame_design_aisc::shear_major(&p, fy, e);
    let vmin = super::frame_design_aisc::shear_minor(&p, fy, e);
    add_check(
        &mut out,
        "shear-z",
        "AISC 360-16 §G2.1",
        max_abs_arr(d.get("Vz").unwrap_or(&Value::Null)),
        vmaj["phiVn"].as_f64().unwrap_or(0.0),
        "N",
        Value::Null,
    );
    add_check(
        &mut out,
        "shear-y",
        "AISC 360-16 §G4",
        max_abs_arr(d.get("Vy").unwrap_or(&Value::Null)),
        vmin["phiVn"].as_f64().unwrap_or(0.0),
        "N",
        Value::Null,
    );
    add_check(
        &mut out,
        "bending-z",
        "AISC 360-16 §F6",
        max_abs_arr(d.get("Mz").unwrap_or(&Value::Null)),
        minor["phiMn"].as_f64().unwrap_or(0.0),
        "N·mm",
        Value::Null,
    );
    let mut segs = Vec::new();
    let bounds: Vec<f64> = s.get("bounds").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    for w in 0..bounds.len().saturating_sub(1) {
        let sg = seg_vals(d, bounds[w], bounds[w + 1], &["My", "Mz", "N"]);
        let sgx: Vec<f64> = sg.get("x").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let sgmy: Vec<f64> = sg.get("My").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let c_val = super::frame_design_aisc::cb(&quart(&sgx, &sgmy));
        let fl = super::frame_design_aisc::flexure_major(&p, fy, e, bounds[w + 1] - bounds[w], c_val);
        let my = max_abs_arr(sg.get("My").unwrap_or(&Value::Null));
        add_check(
            &mut out,
            "bending-y",
            &format!("AISC 360-16 §F2{}", if fl["flb"].is_null() { "" } else { ", F3" }),
            my,
            fl["phiMn"].as_f64().unwrap_or(0.0),
            "N·mm",
            sgx.first().copied().map_or(Value::Null, |v| json!(v)),
        );
        let worst = json!({ "ratio": -1.0 });
        let _ = worst;
        let mut wratio = -1.0;
        let mut weq = String::new();
        let mut wx = Value::Null;
        for (k, x) in sgx.iter().enumerate() {
            let n_v = sg.pointer(&format!("/N/{k}")).and_then(Value::as_f64).unwrap_or(0.0);
            let pc = if n_v < 0.0 { c["phiPn"].as_f64().unwrap_or(0.0) } else { t["phiPn"].as_f64().unwrap_or(0.0) };
            if n_v < 0.0 && skip_comp {
                continue;
            }
            let h = super::frame_design_aisc::interaction(
                n_v.abs(),
                pc,
                sg.pointer(&format!("/My/{k}")).and_then(Value::as_f64).unwrap_or(0.0).abs(),
                fl["phiMn"].as_f64().unwrap_or(0.0),
                sg.pointer(&format!("/Mz/{k}")).and_then(Value::as_f64).unwrap_or(0.0).abs(),
                minor["phiMn"].as_f64().unwrap_or(0.0),
            );
            if h["ratio"].as_f64().unwrap_or(0.0) > wratio {
                wratio = h["ratio"].as_f64().unwrap_or(0.0);
                weq = h["eq"].as_str().unwrap_or("").to_string();
                wx = json!(x);
            }
        }
        if wratio >= 0.0 {
            add_check(&mut out, "interaction", &format!("AISC 360-16 §{weq}"), wratio, 1.0, "", wx);
        }
        segs.push(json!({ "Cb": c_val, "Lb": bounds[w + 1] - bounds[w], "Lp": fl["Lp"], "Lr": fl["Lr"], "zone": fl["zone"], "phiMn": fl["phiMn"] }));
    }
    let partial: Vec<Value> = if skip_comp { vec![sl.pointer("/compression/why").cloned().unwrap_or(Value::Null)] } else { vec![] };
    json!({
        "checks": out, "partial": partial, "info": {
            "Zx": p["Zx"], "Zy": p["Zy"], "phiPnc": c["phiPn"], "mode": c["mode"], "KLry": c["KLry"], "KLrz": c["KLrz"], "segs": segs, "Fy": fy
        }
    })
}
fn check_aisc_hollow(s: &Value, d: &Value) -> Value {
    let shape = s.get("shape").cloned().unwrap_or(Value::Null);
    let sec = s.get("sec").cloned().unwrap_or(Value::Null);
    let p = super::frame_design_hollow::props(&shape, &sec);
    let fy = s.get("fy").and_then(Value::as_f64).unwrap_or(0.0);
    let e = s.get("E").and_then(Value::as_f64).unwrap_or(0.0);
    let sl = super::frame_design_hollow::aisc_slender(&p, fy, e);
    let nmin = min_arr(d.get("N").unwrap_or(&Value::Null));
    let skip_comp = sl.get("compression").is_some_and(|v| !v.is_null()) && nmin < -1.0;
    if sl.get("bending").is_some_and(|v| !v.is_null())
        && max_abs_arr(d.get("My").unwrap_or(&Value::Null)).max(max_abs_arr(d.get("Mz").unwrap_or(&Value::Null))) > 1000.0
    {
        if let Some(b) = sl.get("bending") {
            return json!({ "skip": b.get("why").cloned().unwrap_or(Value::Null), "clause": format!("AISC 360-16 §{}", b.get("clause").and_then(Value::as_str).unwrap_or("")) });
        }
    }
    let mut out: Vec<Value> = Vec::new();
    let nmax = max_arr(d.get("N").unwrap_or(&Value::Null));
    let t = super::frame_design_hollow::aisc_tension(&p, fy);
    if nmax > 0.0 {
        add_check(
            &mut out,
            "tension",
            &format!("AISC 360-16 §{}", t["clause"].as_str().unwrap_or("")),
            nmax,
            t["phiPn"].as_f64().unwrap_or(0.0),
            "N",
            Value::Null,
        );
    }
    let c = super::frame_design_hollow::aisc_compression(
        &p,
        fy,
        e,
        s.get("Lcy").and_then(Value::as_f64).unwrap_or(0.0),
        s.get("Lcz").and_then(Value::as_f64).unwrap_or(0.0),
    );
    if nmin < -1.0 && !skip_comp {
        add_check(&mut out, "compression", "AISC 360-16 §E3", -nmin, c["phiPn"].as_f64().unwrap_or(0.0), "N", Value::Null);
    }
    let v = super::frame_design_hollow::aisc_shear(&p, fy, e);
    add_check(
        &mut out,
        "shear-z",
        &format!("AISC 360-16 §{}", v["z"]["clause"].as_str().unwrap_or("")),
        max_abs_arr(d.get("Vz").unwrap_or(&Value::Null)),
        v["z"]["phiVn"].as_f64().unwrap_or(0.0),
        "N",
        Value::Null,
    );
    add_check(
        &mut out,
        "shear-y",
        &format!("AISC 360-16 §{}", v["y"]["clause"].as_str().unwrap_or("")),
        max_abs_arr(d.get("Vy").unwrap_or(&Value::Null)),
        v["y"]["phiVn"].as_f64().unwrap_or(0.0),
        "N",
        Value::Null,
    );
    let fl = super::frame_design_hollow::aisc_flexure(&p, fy, e, s.get("lb").and_then(Value::as_f64).unwrap_or(0.0));
    let mut partial: Vec<Value> = if skip_comp { vec![sl.pointer("/compression/why").cloned().unwrap_or(Value::Null)] } else { vec![] };
    if fl.get("ltb").is_some_and(|x| !x.is_null()) && max_abs_arr(d.get("My").unwrap_or(&Value::Null)) > 1000.0 {
        partial.push(fl.pointer("/ltb/why").cloned().unwrap_or(Value::Null));
    }
    let kind = p.get("kind").and_then(Value::as_str).unwrap_or("RHS");
    let fclause = if kind == "CHS" { "AISC 360-16 §F8" } else { "AISC 360-16 §F7" };
    add_check(
        &mut out,
        "bending-z",
        fclause,
        max_abs_arr(d.get("Mz").unwrap_or(&Value::Null)),
        fl["minor"]["phiMn"].as_f64().unwrap_or(0.0),
        "N·mm",
        Value::Null,
    );
    let mut segs = Vec::new();
    let bounds: Vec<f64> = s.get("bounds").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    for w in 0..bounds.len().saturating_sub(1) {
        let sg = seg_vals(d, bounds[w], bounds[w + 1], &["My", "Mz", "N"]);
        let sgx: Vec<f64> = sg.get("x").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        add_check(
            &mut out,
            "bending-y",
            fclause,
            max_abs_arr(sg.get("My").unwrap_or(&Value::Null)),
            fl["major"]["phiMn"].as_f64().unwrap_or(0.0),
            "N·mm",
            sgx.first().copied().map_or(Value::Null, |v| json!(v)),
        );
        let mut wratio = -1.0;
        let mut weq = String::new();
        let mut wx = Value::Null;
        for (k, x) in sgx.iter().enumerate() {
            let n_v = sg.pointer(&format!("/N/{k}")).and_then(Value::as_f64).unwrap_or(0.0);
            let pc = if n_v < 0.0 { c["phiPn"].as_f64().unwrap_or(0.0) } else { t["phiPn"].as_f64().unwrap_or(0.0) };
            if n_v < 0.0 && skip_comp {
                continue;
            }
            let h = super::frame_design_aisc::interaction(
                n_v.abs(),
                pc,
                sg.pointer(&format!("/My/{k}")).and_then(Value::as_f64).unwrap_or(0.0).abs(),
                fl["major"]["phiMn"].as_f64().unwrap_or(0.0),
                sg.pointer(&format!("/Mz/{k}")).and_then(Value::as_f64).unwrap_or(0.0).abs(),
                fl["minor"]["phiMn"].as_f64().unwrap_or(0.0),
            );
            if h["ratio"].as_f64().unwrap_or(0.0) > wratio {
                wratio = h["ratio"].as_f64().unwrap_or(0.0);
                weq = h["eq"].as_str().unwrap_or("").to_string();
                wx = json!(x);
            }
        }
        if wratio >= 0.0 {
            add_check(&mut out, "interaction", &format!("AISC 360-16 §{weq}"), wratio, 1.0, "", wx);
        }
        segs.push(json!({ "Lb": bounds[w + 1] - bounds[w], "phiMn": fl["major"]["phiMn"] }));
    }
    json!({
        "checks": out, "partial": partial, "info": {
            "Zx": p["Zx"], "Zy": p["Zy"], "phiPnc": c["phiPn"], "KLry": c["KLry"], "KLrz": c["KLrz"], "segs": segs, "Fy": fy
        }
    })
}
fn check_en(s: &Value, d: &Value, design: &Value, has_point: bool) -> Value {
    let shape = s.get("shape").cloned().unwrap_or(Value::Null);
    let sec = s.get("sec").cloned().unwrap_or(Value::Null);
    let na = design.pointer("/na/steel").cloned().unwrap_or(json!({}));
    let p = super::frame_design_en::props(&shape, &sec);
    let fy = s.get("fy").and_then(Value::as_f64).unwrap_or(0.0);
    let fu = s.get("fu").and_then(Value::as_f64).unwrap_or(0.0);
    let e = s.get("E").and_then(Value::as_f64).unwrap_or(0.0);
    let g = s.get("G").and_then(Value::as_f64).unwrap_or(0.0);
    let cl = super::frame_design_en::classify(&p, fy);
    let nmin = min_arr(d.get("N").unwrap_or(&Value::Null));
    let nmax = max_arr(d.get("N").unwrap_or(&Value::Null));
    let has_n = nmin < -1.0;
    let has_m = max_abs_arr(d.get("My").unwrap_or(&Value::Null)).max(max_abs_arr(d.get("Mz").unwrap_or(&Value::Null))) > 1000.0;
    let cb = cl.get("bending").and_then(Value::as_i64).unwrap_or(1);
    let cc = cl.get("compression").and_then(Value::as_i64).unwrap_or(1);
    if has_m && cb == 4 {
        return json!({ "skip": "class-4", "clause": "EN 1993-1-1 Table 5.2" });
    }
    let skip_comp = has_n && cc == 4;
    let cls = (if has_m { cb } else { 1 }).max(if has_n && !skip_comp { cc } else { 1 });
    let mut out: Vec<Value> = Vec::new();
    let t = super::frame_design_en::tension(&p, fy, fu, &na, None);
    if nmax > 0.0 {
        add_check(
            &mut out,
            "tension",
            &format!("EN 1993-1-1 §{}", t["clause"].as_str().unwrap_or("")),
            nmax,
            t["NtRd"].as_f64().unwrap_or(0.0),
            "N",
            Value::Null,
        );
    }
    let cs = super::frame_design_en::compression_cs(&p, fy, &na);
    let bk = super::frame_design_en::buckling(
        &p,
        fy,
        e,
        g,
        s.get("Lcy").and_then(Value::as_f64).unwrap_or(0.0),
        s.get("Lcz").and_then(Value::as_f64).unwrap_or(0.0),
        s.get("Lt").and_then(Value::as_f64).unwrap_or(0.0),
        &na,
    );
    if nmin < -1.0 && !skip_comp {
        add_check(&mut out, "compression-section", "EN 1993-1-1 §6.2.4", -nmin, cs["NcRd"].as_f64().unwrap_or(0.0), "N", Value::Null);
        add_check(
            &mut out,
            "compression",
            &format!("EN 1993-1-1 §6.3.1{}", if bk["mode"] == json!("t") { ".4" } else { ".1" }),
            -nmin,
            bk["NbRd"].as_f64().unwrap_or(0.0),
            "N",
            Value::Null,
        );
    }
    let sz = super::frame_design_en::shear_major(&p, fy, &na);
    let sy = super::frame_design_en::shear_minor(&p, fy, &na);
    let vz = max_abs_arr(d.get("Vz").unwrap_or(&Value::Null));
    let buckling = sz["buckling"].as_bool().unwrap_or(false);
    add_check(
        &mut out,
        "shear-z",
        if buckling { "EN 1993-1-5 §5.2" } else { "EN 1993-1-1 §6.2.6" },
        vz,
        sz["VRd"].as_f64().unwrap_or(0.0),
        "N",
        Value::Null,
    );
    let mut partial: Vec<Value> = if skip_comp { vec![json!("class-4")] } else { vec![] };
    if buckling && vz > 0.5 * sz["VbRd"].as_f64().unwrap_or(0.0) {
        partial.push(json!("shear-buckling-interaction"));
    }
    add_check(
        &mut out,
        "shear-y",
        "EN 1993-1-1 §6.2.6",
        max_abs_arr(d.get("Vy").unwrap_or(&Value::Null)),
        sy["VplRd"].as_f64().unwrap_or(0.0),
        "N",
        Value::Null,
    );
    let bz = super::frame_design_en::bending_minor(&p, fy, &na, cb);
    add_check(
        &mut out,
        "bending-z",
        "EN 1993-1-1 §6.2.5",
        max_abs_arr(d.get("Mz").unwrap_or(&Value::Null)),
        bz["McRd"].as_f64().unwrap_or(0.0),
        "N·mm",
        Value::Null,
    );
    let bv = super::frame_design_en::bending_with_shear(&p, fy, &na, cb, vz, sz["VplRd"].as_f64().unwrap_or(0.0));
    let w_y = if cls <= 2 { p["Wply"].as_f64().unwrap_or(0.0) } else { p["Wely"].as_f64().unwrap_or(0.0) };
    let w_z = if cls <= 2 { p["Wplz"].as_f64().unwrap_or(0.0) } else { p["Welz"].as_f64().unwrap_or(0.0) };
    let r2 = json!({ "NRk": p["A"].as_f64().unwrap_or(0.0) * fy, "MyRk": w_y * fy, "MzRk": w_z * fy });
    let mut segs = Vec::new();
    let bounds: Vec<f64> = s.get("bounds").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    let rolled = na.get("ltbMethod").and_then(Value::as_str) == Some("rolled");
    for w in 0..bounds.len().saturating_sub(1) {
        let sg = seg_vals(d, bounds[w], bounds[w + 1], &["My", "Mz", "N"]);
        let sgx: Vec<f64> = sg.get("x").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let sgmy: Vec<f64> = sg.get("My").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let lb = bounds[w + 1] - bounds[w];
        let c1 = super::frame_design_aisc::cb(&quart(&sgx, &sgmy));
        let lt = if rolled {
            super::frame_design_en::ltb_rolled(&p, fy, e, g, lb, c1, cb, &na, super::frame_design_en::kc(&sgx, &sgmy, has_point))
        } else {
            super::frame_design_en::ltb(&p, fy, e, g, lb, c1, cb, &na)
        };
        let my = max_abs_arr(sg.get("My").unwrap_or(&Value::Null));
        add_check(
            &mut out,
            "bending-section",
            &format!("EN 1993-1-1 §6.2.5{}", if bv["rho"].as_f64().unwrap_or(0.0) != 0.0 { ", 6.2.8" } else { "" }),
            my,
            bv["McRd"].as_f64().unwrap_or(0.0),
            "N·mm",
            sgx.first().copied().map_or(Value::Null, |v| json!(v)),
        );
        add_check(
            &mut out,
            "bending-y",
            &format!("EN 1993-1-1 §6.3.2.{}", if rolled { "3" } else { "2" }),
            my,
            lt["MbRd"].as_f64().unwrap_or(0.0),
            "N·mm",
            sgx.first().copied().map_or(Value::Null, |v| json!(v)),
        );
        let sgmy2: Vec<f64> = sg.get("My").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let sgmz: Vec<f64> = sg.get("Mz").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let cmy = super::frame_design_en::cm(&sgx, &sgmy2, has_point);
        let cmz = super::frame_design_en::cm(&sgx, &sgmz, has_point);
        let mut w_cs = -1.0f64;
        let mut w_cs_x = Value::Null;
        let mut w_i = -1.0f64;
        let mut w_i_x = Value::Null;
        let mut w_i_which = String::new();
        for (k, x) in sgx.iter().enumerate() {
            let n_v = sg.pointer(&format!("/N/{k}")).and_then(Value::as_f64).unwrap_or(0.0);
            let my_ = sg.pointer(&format!("/My/{k}")).and_then(Value::as_f64).unwrap_or(0.0).abs();
            let mz_ = sg.pointer(&format!("/Mz/{k}")).and_then(Value::as_f64).unwrap_or(0.0).abs();
            if n_v < -1.0 && skip_comp {
                continue;
            }
            let ma = super::frame_design_en::moment_axial(&p, fy, &na, cls, n_v, my_, mz_);
            if ma["ratio"].as_f64().unwrap_or(0.0) > w_cs {
                w_cs = ma["ratio"].as_f64().unwrap_or(0.0);
                w_cs_x = json!(x);
            }
            if n_v < -1.0 {
                let it = super::frame_design_en::interaction(
                    &json!({ "NEd": -n_v, "My": my_, "Mz": mz_ }),
                    &r2,
                    &bk,
                    &lt,
                    &json!({ "y": cmy, "z": cmz, "LT": cmy }),
                    cls,
                    &na,
                    !design.get("torsionFree").and_then(Value::as_bool).unwrap_or(true),
                );
                let r = it["r1"].as_f64().unwrap_or(0.0).max(it["r2"].as_f64().unwrap_or(0.0));
                if r > w_i {
                    w_i = r;
                    w_i_x = json!(x);
                    w_i_which =
                        if it["r1"].as_f64().unwrap_or(0.0) >= it["r2"].as_f64().unwrap_or(0.0) { "6.61".into() } else { "6.62".into() };
                }
            }
        }
        if w_cs >= 0.0 {
            add_check(
                &mut out,
                "moment-axial",
                &format!("EN 1993-1-1 §6.2.9{}", if cls == 3 { ".2" } else { ".1" }),
                w_cs,
                1.0,
                "",
                w_cs_x,
            );
        }
        if w_i >= 0.0 {
            add_check(&mut out, "interaction", &format!("EN 1993-1-1 §6.3.3 ({w_i_which} )"), w_i, 1.0, "", w_i_x);
        }
        segs.push(json!({ "Lb": lb, "C1": c1, "chiLT": lt["chiLT"], "Mcr": lt["Mcr"], "cmY": cmy, "cmZ": cmz }));
    }
    json!({
        "checks": out, "partial": partial, "info": {
            "class": cls, "classes": cl, "Wpl": p["Wply"], "chi": bk["chi"], "mode": bk["mode"], "curves": bk["curves"], "segs": segs, "fy": fy, "NbRd": bk["NbRd"]
        }
    })
}
fn check_en_hollow(s: &Value, d: &Value, design: &Value, has_point: bool) -> Value {
    let shape = s.get("shape").cloned().unwrap_or(Value::Null);
    let sec = s.get("sec").cloned().unwrap_or(Value::Null);
    let na = design.pointer("/na/steel").cloned().unwrap_or(json!({}));
    let p = super::frame_design_hollow::props(&shape, &sec);
    let fy = s.get("fy").and_then(Value::as_f64).unwrap_or(0.0);
    let e = s.get("E").and_then(Value::as_f64).unwrap_or(0.0);
    let cl = super::frame_design_hollow::en_classify(&p, fy);
    let nmin = min_arr(d.get("N").unwrap_or(&Value::Null));
    let has_n = nmin < -1.0;
    let has_m = max_abs_arr(d.get("My").unwrap_or(&Value::Null)).max(max_abs_arr(d.get("Mz").unwrap_or(&Value::Null))) > 1000.0;
    let cb = cl.get("bending").and_then(Value::as_i64).unwrap_or(1);
    let cc = cl.get("compression").and_then(Value::as_i64).unwrap_or(1);
    if has_m && cb == 4 {
        return json!({ "skip": "class-4", "clause": "EN 1993-1-1 Table 5.2" });
    }
    let skip_comp = has_n && cc == 4;
    let cls = (if has_m { cb } else { 1 }).max(if has_n && !skip_comp { cc } else { 1 });
    let mut out: Vec<Value> = Vec::new();
    let nmax = max_arr(d.get("N").unwrap_or(&Value::Null));
    let rs = super::frame_design_hollow::en_resist(&p, fy, &na, cls);
    let hot = shape.get("hot").and_then(Value::as_bool).unwrap_or(false);
    let bk = super::frame_design_hollow::en_buckling(
        &p,
        fy,
        e,
        s.get("Lcy").and_then(Value::as_f64).unwrap_or(0.0),
        s.get("Lcz").and_then(Value::as_f64).unwrap_or(0.0),
        &na,
        hot,
    );
    if nmax > 0.0 {
        add_check(&mut out, "tension", "EN 1993-1-1 §6.2.3(2)a", nmax, rs["Npl"].as_f64().unwrap_or(0.0), "N", Value::Null);
    }
    if nmin < -1.0 && !skip_comp {
        add_check(&mut out, "compression-section", "EN 1993-1-1 §6.2.4", -nmin, rs["Npl"].as_f64().unwrap_or(0.0), "N", Value::Null);
        add_check(&mut out, "compression", "EN 1993-1-1 §6.3.1.1", -nmin, bk["NbRd"].as_f64().unwrap_or(0.0), "N", Value::Null);
    }
    add_check(
        &mut out,
        "shear-z",
        "EN 1993-1-1 §6.2.6",
        max_abs_arr(d.get("Vz").unwrap_or(&Value::Null)),
        rs["VzRd"].as_f64().unwrap_or(0.0),
        "N",
        Value::Null,
    );
    add_check(
        &mut out,
        "shear-y",
        "EN 1993-1-1 §6.2.6",
        max_abs_arr(d.get("Vy").unwrap_or(&Value::Null)),
        rs["VyRd"].as_f64().unwrap_or(0.0),
        "N",
        Value::Null,
    );
    let mut partial: Vec<Value> = if skip_comp { vec![json!("class-4")] } else { vec![] };
    if max_abs_arr(d.get("Vz").unwrap_or(&Value::Null)) > 0.5 * rs["VzRd"].as_f64().unwrap_or(0.0)
        || max_abs_arr(d.get("Vy").unwrap_or(&Value::Null)) > 0.5 * rs["VyRd"].as_f64().unwrap_or(0.0)
    {
        partial.push(json!("high-shear-hss"));
    }
    add_check(
        &mut out,
        "bending-z",
        "EN 1993-1-1 §6.2.5",
        max_abs_arr(d.get("Mz").unwrap_or(&Value::Null)),
        rs["MzRd"].as_f64().unwrap_or(0.0),
        "N·mm",
        Value::Null,
    );
    let r2 = json!({ "NRk": p["A"].as_f64().unwrap_or(0.0) * fy, "MyRk": if cls <= 2 { p["Zx"].as_f64().unwrap_or(0.0) } else { p["Sx"].as_f64().unwrap_or(0.0) } * fy, "MzRk": if cls <= 2 { p["Zy"].as_f64().unwrap_or(0.0) } else { p["Sy"].as_f64().unwrap_or(0.0) } * fy });
    let bki = json!({ "chiY": bk["chiY"], "chiZ": bk["chiZ"], "lamY": bk["lamY"], "lamZ": bk["lamZ"] });
    let lt = json!({ "chiLT": 1.0 });
    let mut segs = Vec::new();
    let bounds: Vec<f64> = s.get("bounds").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
    for w in 0..bounds.len().saturating_sub(1) {
        let sg = seg_vals(d, bounds[w], bounds[w + 1], &["My", "Mz", "N"]);
        let sgx: Vec<f64> = sg.get("x").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        add_check(
            &mut out,
            "bending-section",
            "EN 1993-1-1 §6.2.5",
            max_abs_arr(sg.get("My").unwrap_or(&Value::Null)),
            rs["MyRd"].as_f64().unwrap_or(0.0),
            "N·mm",
            sgx.first().copied().map_or(Value::Null, |v| json!(v)),
        );
        let sgmy: Vec<f64> = sg.get("My").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let sgmz: Vec<f64> = sg.get("Mz").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let cmy = super::frame_design_en::cm(&sgx, &sgmy, has_point);
        let cmz = super::frame_design_en::cm(&sgx, &sgmz, has_point);
        let mut w_cs = -1.0f64;
        let mut w_cs_x = Value::Null;
        let mut w_i = -1.0f64;
        let mut w_i_x = Value::Null;
        let mut w_i_which = String::new();
        for (k, x) in sgx.iter().enumerate() {
            let n_v = sg.pointer(&format!("/N/{k}")).and_then(Value::as_f64).unwrap_or(0.0);
            let my_ = sg.pointer(&format!("/My/{k}")).and_then(Value::as_f64).unwrap_or(0.0).abs();
            let mz_ = sg.pointer(&format!("/Mz/{k}")).and_then(Value::as_f64).unwrap_or(0.0).abs();
            if n_v < -1.0 && skip_comp {
                continue;
            }
            let ma = super::frame_design_hollow::en_moment_axial(&p, fy, &na, cls, n_v, my_, mz_);
            if ma["ratio"].as_f64().unwrap_or(0.0) > w_cs {
                w_cs = ma["ratio"].as_f64().unwrap_or(0.0);
                w_cs_x = json!(x);
            }
            if n_v < -1.0 {
                let it = super::frame_design_en::interaction(
                    &json!({ "NEd": -n_v, "My": my_, "Mz": mz_ }),
                    &r2,
                    &bki,
                    &lt,
                    &json!({ "y": cmy, "z": cmz, "LT": cmy }),
                    cls,
                    &na,
                    true,
                );
                let r = it["r1"].as_f64().unwrap_or(0.0).max(it["r2"].as_f64().unwrap_or(0.0));
                if r > w_i {
                    w_i = r;
                    w_i_x = json!(x);
                    w_i_which =
                        if it["r1"].as_f64().unwrap_or(0.0) >= it["r2"].as_f64().unwrap_or(0.0) { "6.61".into() } else { "6.62".into() };
                }
            }
        }
        if w_cs >= 0.0 {
            add_check(
                &mut out,
                "moment-axial",
                &format!("EN 1993-1-1 §6.2.9{}", if cls == 3 { ".2" } else { ".1" }),
                w_cs,
                1.0,
                "",
                w_cs_x,
            );
        }
        if w_i >= 0.0 {
            add_check(&mut out, "interaction", &format!("EN 1993-1-1 §6.3.3 ({w_i_which} )"), w_i, 1.0, "", w_i_x);
        }
        segs.push(json!({ "Lb": bounds[w + 1] - bounds[w], "cmY": cmz, "cmZ": cmz }));
    }
    json!({
        "checks": out, "partial": partial, "info": {
            "class": cls, "classes": cl, "Wpl": p["Zx"], "chi": bk["chiY"].as_f64().unwrap_or(0.0).min(bk["chiZ"].as_f64().unwrap_or(0.0)),
            "curves": { "y": bk["curve"], "z": bk["curve"] }, "segs": segs, "fy": fy, "NbRd": bk["NbRd"]
        }
    })
}
/// `checkFrame(model, sol, design, { n })`: the member design checks over solved combinations.
pub fn check_frame(model: &Value, sol: &Value, design: Option<&Value>, n: usize) -> Value {
    let d = clean_design(design);
    let code = d.get("code").and_then(Value::as_str).unwrap_or("none");
    if code == "none" {
        return json!({ "ok": false, "error": "no-code" });
    }
    if sol.get("ok").and_then(Value::as_bool) != Some(true) {
        return json!({ "ok": false, "error": "no-solution" });
    }
    let prep = sol.get("prep").cloned().unwrap_or(json!({}));
    let combos: Vec<Value> = model.get("combos").and_then(Value::as_array).into_iter().flatten().cloned().collect();
    let strength: Vec<Value> = combos
        .iter()
        .filter(|c| {
            c.get("limit").and_then(Value::as_str) == Some("strength")
                && sol.pointer(&format!("/results/combo:{}", crate::js::string_of(c.get("id")))).is_some()
        })
        .cloned()
        .collect();
    if strength.is_empty() {
        return json!({ "ok": false, "error": "no-combos" });
    }
    let service: Vec<Value> = combos
        .iter()
        .filter(|c| {
            c.get("limit").and_then(Value::as_str) == Some("service")
                && sol.pointer(&format!("/results/combo:{}", crate::js::string_of(c.get("id")))).is_some()
        })
        .cloned()
        .collect();
    let mat =
        model.get("materials").and_then(Value::as_array).and_then(|a| a.first()).cloned().unwrap_or(json!({ "E": 200000.0, "G": 77000.0 }));
    let en = code == "en";
    let e = if en { 210000.0 } else { mat.get("E").and_then(Value::as_f64).unwrap_or(200000.0) };
    let g = if en { 81000.0 } else { mat.get("G").and_then(Value::as_f64).unwrap_or(77000.0) };
    let modulus = if ((mat.get("E").and_then(Value::as_f64).unwrap_or(0.0) - e) / e).abs() > 0.005 {
        json!({ "model": mat.get("E"), "design": e })
    } else {
        Value::Null
    };
    let members_in = model.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut members = Vec::new();
    for k in 0..members_in.len() {
        let s = member_setup(model, &prep, k, &d, e, g);
        let mid = s.get("id").cloned().unwrap_or(Value::Null);
        let mut row = json!({
            "id": mid, "ref": s.get("ref").cloned().unwrap_or(json!("")), "section": s.get("section").cloned().unwrap_or(Value::Null),
            "status": "ok", "util": 0.0, "set": "", "check": Value::Null, "sets": [], "info": Value::Null
        });
        if let Some(skip) = s.get("skip").and_then(Value::as_str) {
            row["status"] = json!("not-checked");
            row["why"] = json!(skip);
            row["util"] = Value::Null;
            members.push(row);
            continue;
        }
        let mut skipped: Option<Value> = None;
        let mut max_t = 0.0f64;
        let mut partial: Vec<String> = Vec::new();
        let mut sets = Vec::new();
        let mut row_util = 0.0f64;
        let mut row_set = String::new();
        let mut row_check: Option<Value> = None;
        let mut row_info: Option<Value> = None;
        for cb in &strength {
            let cb_id = crate::js::string_of(cb.get("id"));
            let cb_name = crate::js::string_of(cb.get("name"));
            let r = sol.pointer(&format!("/results/combo:{cb_id}")).cloned().unwrap_or(Value::Null);
            let dg = crate::frame_solve::diagram(&prep, &r, k, n);
            max_t = max_t.max(max_abs_arr(dg.get("T").unwrap_or(&Value::Null)));
            let has_point = r
                .pointer(&format!("/loads/{k}"))
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|l| l.get("kind").and_then(Value::as_str) == Some("point")));
            let hollow = s.get("hollow").and_then(Value::as_bool) == Some(true);
            let res = if hollow {
                if en { check_en_hollow(&s, &dg, &d, has_point) } else { check_aisc_hollow(&s, &dg) }
            } else if en {
                check_en(&s, &dg, &d, has_point)
            } else {
                check_aisc(&s, &dg)
            };
            if let Some(skip) = res.get("skip").and_then(Value::as_str) {
                skipped = Some(json!({ "skip": skip, "clause": res.get("clause").cloned().unwrap_or(Value::Null) }));
                break;
            }
            for p in res.get("partial").and_then(Value::as_array).into_iter().flatten() {
                if let Some(ps) = p.as_str()
                    && !partial.contains(&ps.to_string())
                {
                    partial.push(ps.to_string());
                }
            }
            let checks = res.get("checks").and_then(Value::as_array).cloned().unwrap_or_default();
            let worst = checks
                .iter()
                .max_by(|a, b| a["ratio"].as_f64().unwrap_or(-1.0).total_cmp(&b["ratio"].as_f64().unwrap_or(-1.0)))
                .cloned()
                .unwrap_or(json!({ "ratio": -1.0 }));
            let wratio = worst["ratio"].as_f64().unwrap_or(-1.0);
            sets.push(json!({ "set": cb_id, "name": cb_name, "clause": cb.get("clause").cloned().unwrap_or(Value::Null), "util": wratio, "checks": checks }));
            if row_info.is_none() {
                row_info = res.get("info").cloned();
            }
            if row_check.is_none() || wratio > row_util {
                row_util = wratio;
                row_set = cb_id.clone();
                row_check = Some(json!({ "id": worst["id"], "clause": worst["clause"], "ratio": worst["ratio"], "x": worst["x"] }));
                row_info = res.get("info").cloned();
            }
        }
        if let Some(sk) = skipped {
            row["status"] = json!("not-checked");
            row["why"] = sk["skip"].clone();
            row["clause"] = sk["clause"].clone();
            row["util"] = Value::Null;
            row["sets"] = json!([]);
            row["check"] = Value::Null;
            members.push(row);
            continue;
        }
        let mut defl = json!({ "set": "", "ratio": 0.0, "value": 0.0 });
        for cb in &service {
            let cb_id = crate::js::string_of(cb.get("id"));
            let r = sol.pointer(&format!("/results/combo:{cb_id}")).cloned().unwrap_or(Value::Null);
            let dg = crate::frame_solve::diagram(&prep, &r, k, 24);
            let v =
                dg.get("rel").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).fold(f64::NEG_INFINITY, f64::max);
            let l = s.get("L").and_then(Value::as_f64).unwrap_or(0.0);
            let limit = d.get("deflLimit").and_then(Value::as_f64).unwrap_or(360.0);
            let ratio = v / (l / limit);
            if ratio > defl["ratio"].as_f64().unwrap_or(0.0) {
                defl = json!({ "set": cb_id, "ratio": ratio, "value": v, "name": cb.get("name").cloned().unwrap_or(Value::Null) });
            }
        }
        row["defl"] = if service.is_empty() {
            Value::Null
        } else {
            json!({ "set": defl["set"], "ratio": defl["ratio"], "value": defl["value"], "limit": d["deflLimit"], "L": s["L"], "name": defl.get("name").cloned().unwrap_or(Value::Null) })
        };
        row["torsion"] = json!(max_t);
        row["fy"] = s["fy"].clone();
        row["grade"] = s["grade"].clone();
        row["L"] = s["L"].clone();
        row["lb"] = s["lb"].clone();
        row["partial"] = json!(partial);
        row["status"] = json!(if row_util > 1.0 {
            "fail"
        } else if !partial.is_empty() {
            "partial"
        } else {
            "ok"
        });
        row["util"] = json!(row_util);
        row["set"] = json!(row_set);
        row["check"] = row_check.unwrap_or(Value::Null);
        row["info"] = row_info.unwrap_or(Value::Null);
        row["sets"] = Value::Array(sets);
        members.push(row);
    }
    let checked: Vec<&Value> = members.iter().filter(|m| m.get("util").and_then(Value::as_f64).is_some()).collect();
    let mut clauses: Vec<String> = Vec::new();
    for m in &checked {
        for set in m.get("sets").and_then(Value::as_array).into_iter().flatten() {
            for c in set.get("checks").and_then(Value::as_array).into_iter().flatten() {
                if let Some(cl) = c.get("clause").and_then(Value::as_str)
                    && !clauses.contains(&cl.to_string())
                {
                    clauses.push(cl.to_string());
                }
            }
            if let Some(cl) = set.get("clause").and_then(Value::as_str)
                && !clauses.contains(&cl.to_string())
            {
                clauses.push(cl.to_string());
            }
        }
    }
    clauses.sort();
    let max_util = checked.iter().filter_map(|m| m.get("util").and_then(Value::as_f64)).fold(0.0f64, f64::max);
    let failed = checked.iter().filter(|m| m.get("status").and_then(Value::as_str) == Some("fail")).count();
    let partial = checked.iter().filter(|m| m.get("status").and_then(Value::as_str) == Some("partial")).count();
    json!({
        "ok": true, "code": code,
        "edition": if en { "EN 1993-1-1:2005+A1:2014 + EN 1990" } else { "ANSI/AISC 360-16 + ASCE 7-16" },
        "design": d, "members": members, "max": max_util,
        "counts": { "checked": checked.len(), "failed": failed, "partial": partial, "notChecked": members.len() - checked.len() },
        "clauses": clauses, "combos": strength.len(), "modulus": modulus
    })
}

fn d_js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}
fn d_num_text(v: &Value) -> String {
    match v {
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                let f = n.as_f64().unwrap_or(0.0);
                if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { format!("{f}") }
            }
        }
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        other => other.to_string(),
    }
}
fn d_pc(v: Option<&Value>) -> String {
    let Some(x) = v.and_then(Value::as_f64) else { return String::new() };
    if !x.is_finite() {
        return String::new();
    }
    format!("{:.1} %", d_js_round(x * 1000.0) / 10.0)
}
fn fmt_f(v: f64, unit: &str) -> String {
    if !v.is_finite() {
        return String::new();
    }
    if unit == "N" {
        format!("{:.2} kN", d_js_round(v / 10.0) / 100.0)
    } else if unit == "N·mm" {
        format!("{:.2} kN·m", d_js_round(v / 1e4) / 100.0)
    } else {
        format!("{:.3}", d_js_round(v * 1000.0) / 1000.0)
    }
}
fn d_gs(v: &Value, k: &str) -> String {
    v.get(k).map(d_num_text).unwrap_or_default()
}
fn d_num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
/// `designTables(result, t)`: assumptions, summary, clauses, service deflections and per-member governing checks.
pub fn design_tables(res: &Value, t: &dyn Fn(&str, Option<&Value>) -> String) -> Vec<Value> {
    let t1 = |k: &str| t(k, None);
    let mut out: Vec<Value> = Vec::new();
    let d = res.get("design").cloned().unwrap_or(json!({}));
    let code = d.get("code").and_then(Value::as_str).unwrap_or("");
    let mut arows: Vec<Value> = vec![
        json!([t1("frame.des.not-reviewed"), ""]),
        json!([t1("frame.des.code"), res.get("edition").cloned().unwrap_or(Value::Null)]),
        json!([t1("frame.des.grade"), format!("{}{}", d_gs(&d, "grade"), if code == "en" { " (EN 10025-2)" } else { "" })]),
        json!([t1("frame.des.first-order"), t1("frame.des.first-order-text")]),
        json!([
            t1("frame.des.lengths"),
            t(
                "frame.des.lengths-text",
                Some(&json!({
                    "ky": d.get("ky").cloned().unwrap_or(json!(1)),
                    "kz": d.get("kz").cloned().unwrap_or(json!(1)),
                    "lb": d.get("lbRatio").cloned().unwrap_or(json!(1))
                }))
            )
        ]),
    ];
    if let Some(m) = res.get("modulus").filter(|v| truthy(Some(v))) {
        arows.push(json!([t1("frame.des.modulus"), t("frame.des.modulus-text", Some(m))]));
    }
    arows.push(json!([t1("frame.des.not-built"), t1("frame.des.not-built-text")]));
    if code == "en" {
        let na = d.get("na").cloned().unwrap_or(json!({}));
        let st = na.get("steel").cloned().unwrap_or(json!({}));
        let cb = na.get("combos").cloned().unwrap_or(json!({}));
        let ltb = if st.get("ltbMethod").and_then(Value::as_str) == Some("rolled") {
            format!(", {} (λ̄LT,0 {}, β {})", t1("frame.des.ltb-rolled"), d_gs(&st, "lamLT0"), d_gs(&st, "beta"))
        } else {
            String::new()
        };
        arows.push(json!([
            t1("frame.des.na"),
            format!(
                "γM0 {}, γM1 {}, γM2 {}, η {}{} · γG {}, γQ {}",
                d_gs(&st, "gammaM0"),
                d_gs(&st, "gammaM1"),
                d_gs(&st, "gammaM2"),
                d_gs(&st, "eta"),
                ltb,
                d_gs(&cb, "gammaG"),
                d_gs(&cb, "gammaQ")
            )
        ]));
    }
    arows.push(json!([
        t1("frame.des.counts"),
        t(
            "frame.des.counts-text",
            Some(&json!({
                "n": res.pointer("/counts/checked").cloned().unwrap_or(json!(0)),
                "partial": res.pointer("/counts/partial").cloned().unwrap_or(json!(0)),
                "bad": res.pointer("/counts/failed").cloned().unwrap_or(json!(0)),
                "skip": res.pointer("/counts/notChecked").cloned().unwrap_or(json!(0)),
                "combos": res.get("combos").cloned().unwrap_or(json!(0))
            }))
        )
    ]));
    out.push(json!({
        "title": t1("frame.des.title"),
        "head": [t1("frame.rep.item"), t1("frame.rep.value")], "numeric": [], "rows": arows
    }));
    let members = res.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut srows: Vec<Value> = Vec::new();
    for m in &members {
        let status = d_gs(m, "status");
        let gov = if status == "not-checked" {
            t1(&format!("frame.des.why.{}", d_gs(m, "why")))
        } else {
            let check = m.get("check").cloned().unwrap_or(json!({}));
            let mut g = format!("{} · {}", t1(&format!("frame.des.check.{}", d_gs(&check, "id"))), d_gs(&check, "clause"));
            if let Some(p0) = m.get("partial").and_then(Value::as_array).and_then(|a| a.first()) {
                g.push_str(" · ");
                g.push_str(&t("frame.des.partial", Some(&json!({ "why": t1(&format!("frame.des.why.{}", d_num_text(p0))) }))));
            }
            g
        };
        let mut set_name = String::new();
        if let Some(setv) = m.get("set").filter(|v| truthy(Some(v))) {
            if !members.is_empty() {
                let set_s = d_num_text(setv);
                if let Some(sets) = m.get("sets").and_then(Value::as_array) {
                    if let Some(found) = sets.iter().find(|s2| s2.get("set").map(d_num_text).as_deref() == Some(set_s.as_str())) {
                        set_name = d_gs(found, "name");
                    }
                }
            }
        }
        srows.push(json!([
            m.get("id").cloned().unwrap_or(Value::Null),
            m.get("ref").cloned().unwrap_or(Value::Null),
            m.get("section").cloned().unwrap_or(Value::Null),
            d_pc(m.get("util")),
            t1(&format!("frame.des.st.{status}")),
            gov,
            set_name
        ]));
    }
    out.push(json!({
        "title": t1("frame.des.summary"),
        "head": [t1("frame.rep.member"), t1("frame.rep.part"), t1("frame.rep.section"), t1("frame.des.util"), t1("frame.des.state"), t1("frame.des.governs"), t1("frame.des.set")],
        "numeric": [3], "rows": srows
    }));
    let crows: Vec<Value> = res.get("clauses").and_then(Value::as_array).into_iter().flatten().map(|c| json!([c])).collect();
    out.push(json!({ "title": t1("frame.des.clauses"), "head": [t1("frame.des.clause")], "numeric": [], "rows": crows }));
    let with_defl: Vec<&Value> = members.iter().filter(|m| m.get("defl").is_some_and(|v| truthy(Some(v)))).collect();
    if !with_defl.is_empty() {
        let rows: Vec<Value> = with_defl
            .iter()
            .map(|m| {
                let defl = m.get("defl").cloned().unwrap_or(json!({}));
                let val = d_num(&defl, "value");
                let shown = format!("{:.2} mm", d_js_round(val * 100.0) / 100.0);
                let limit = defl.get("limit").map(d_num_text).unwrap_or_default();
                json!([
                    m.get("id").cloned().unwrap_or(Value::Null),
                    shown,
                    format!("L/{limit}"),
                    d_pc(defl.get("ratio")),
                    defl.get("name").cloned().unwrap_or(json!(""))
                ])
            })
            .collect();
        out.push(json!({
            "title": t1("frame.des.service"),
            "head": [t1("frame.rep.member"), t1("frame.des.defl"), t1("frame.des.limit"), t1("frame.des.util"), t1("frame.des.set")],
            "numeric": [1, 2, 3], "rows": rows
        }));
    }
    for m in &members {
        if d_gs(m, "status") == "not-checked" || m.get("sets").and_then(Value::as_array).map_or(0, Vec::len) == 0 {
            continue;
        }
        let set_s = m.get("set").map(d_num_text).unwrap_or_default();
        let Some(gov) = m
            .get("sets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|s2| s2.get("set").map(d_num_text).as_deref() == Some(set_s.as_str()))
        else {
            continue;
        };
        let mut rows: Vec<Value> = Vec::new();
        for c in gov.get("checks").and_then(Value::as_array).into_iter().flatten() {
            let unit = c.get("unit").and_then(Value::as_str).unwrap_or("");
            let demand = c.get("demand").and_then(Value::as_f64).unwrap_or(0.0);
            let capacity = c.get("capacity").and_then(Value::as_f64).unwrap_or(0.0);
            let cap_shown =
                if capacity == 1.0 && !c.get("unit").is_some_and(|v| truthy(Some(v))) { "1.00".to_string() } else { fmt_f(capacity, unit) };
            rows.push(json!([
                t1(&format!("frame.des.check.{}", d_gs(c, "id"))),
                c.get("clause").cloned().unwrap_or(Value::Null),
                fmt_f(demand, unit),
                cap_shown,
                d_pc(c.get("ratio"))
            ]));
        }
        out.push(json!({
            "title": t("frame.des.member-title", Some(&json!({
                "id": m.get("id").cloned().unwrap_or(Value::Null),
                "set": gov.get("name").cloned().unwrap_or(Value::Null)
            }))),
            "head": [t1("frame.des.check-name"), t1("frame.des.clause"), t1("frame.des.demand"), t1("frame.des.capacity"), t1("frame.des.util")],
            "numeric": [2, 3, 4], "rows": rows
        }));
    }
    out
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
        // checkFrame on a synthetic solved member
        let identity = json!([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        let prep = json!({ "nn": 2, "mem": [{ "id": "m1", "i": 0, "j": 1, "ax": { "L": 1000.0 }, "T": identity, "c": [0,0,0], "kg": 0, "E": 200000.0, "G": 77000.0, "rho": 7850.0, "A": 9000.0, "Iy": 3.2e8, "Iz": 2.1e7, "J": 1.1e6 }] });
        let mut ends = vec![0.0; 12];
        ends[0] = 1000.0;
        ends[1] = 3000.0;
        ends[2] = -2000.0;
        ends[3] = 500000.0;
        ends[4] = 2000000.0;
        ends[5] = -1000000.0;
        let u = vec![0.0; 12];
        let r = json!({ "ends": ends, "u": u, "loads": [[]] });
        let model = json!({
            "members": [{ "id": "m1", "section": "s1" }],
            "sections": [{ "id": "s1", "name": "W", "shape": { "kind": "I", "d": 400.0, "bf": 200.0, "tw": 10.0, "tf": 16.0 }, "A": 9000.0, "Iy": 3.2e8, "Iz": 2.1e7, "J": 1.1e6 }],
            "materials": [{ "E": 200000.0, "G": 77000.0 }],
            "combos": [{ "id": "C1", "name": "C1", "limit": "strength" }]
        });
        let sol = json!({ "ok": true, "prep": prep, "results": { "combo:C1": r } });
        let res = check_frame(&model, &sol, Some(&json!({ "code": "asce-aisc", "grade": "A992" })), 4);
        assert_eq!(res["ok"], json!(true));
        assert_eq!(res["code"], json!("asce-aisc"));
        assert_eq!(res["edition"], json!("ANSI/AISC 360-16 + ASCE 7-16"));
        assert!((res["max"].as_f64().unwrap_or(0.0) - 0.039132587074897814).abs() < 1e-10);
        assert_eq!(res["counts"]["checked"], json!(1));
        assert_eq!(res["counts"]["partial"], json!(1));
        assert_eq!(res["counts"]["failed"], json!(0));
        assert_eq!(res["clauses"], json!(["AISC 360-16 §F2", "AISC 360-16 §F6", "AISC 360-16 §G2.1", "AISC 360-16 §G4"]));
        let m = &res["members"][0];
        assert_eq!(m["id"], json!("m1"));
        assert_eq!(m["section"], json!("W"));
        assert_eq!(m["status"], json!("partial"));
        assert!((m["util"].as_f64().unwrap_or(0.0) - 0.039132587074897814).abs() < 1e-10);
        assert_eq!(m["set"], json!("C1"));
        assert_eq!(m["check"]["id"], json!("bending-z"));
        assert_eq!(m["check"]["clause"], json!("AISC 360-16 §F6"));
        assert_eq!(m["check"]["x"], Value::Null);
        assert!((m["info"]["Zx"].as_f64().unwrap_or(0.0) - 1567360.0).abs() < 1e-6);
        assert!((m["info"]["Zy"].as_f64().unwrap_or(0.0) - 329200.0).abs() < 1e-6);
        assert!((m["info"]["phiPnc"].as_f64().unwrap_or(0.0) - 2708246.991168533).abs() < 1e-3);
        assert_eq!(m["info"]["mode"], json!("z"));
        assert_eq!(m["info"]["segs"][0]["zone"], json!("plastic"));
        assert_eq!(m["partial"], json!(["slender-compression"]));
        assert_eq!(m["defl"], Value::Null);
        assert_eq!(m["torsion"].as_f64(), Some(500000.0));
        assert_eq!(m["fy"].as_f64(), Some(345.0));
        assert_eq!(m["grade"], json!("A992"));
        assert_eq!(m["L"].as_f64(), Some(1000.0));
        assert_eq!(m["lb"].as_f64(), Some(1000.0));
        assert_eq!(m["sets"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(m["sets"][0]["util"].as_f64(), m["util"].as_f64());
    }

    #[test]
    fn design_tables_oracle() {
        // oracle: node on app/frame/frame-design.js designTables with deterministic t()
        let res = json!({
            "edition": "AISC 360-16", "combos": 4, "modulus": { "E": 200000, "G": 77000 },
            "design": { "grade": "A992", "code": "asce-aisc", "ky": 1, "kz": 1, "lbRatio": 1,
                "na": { "steel": { "gammaM0": 1, "gammaM1": 1, "gammaM2": 1.25, "eta": 1, "ltbMethod": "general", "lamLT0": 0.4, "beta": 0.75 }, "combos": { "gammaG": 1.35, "gammaQ": 1.5 } } },
            "counts": { "checked": 2, "partial": 1, "failed": 1, "notChecked": 1 },
            "clauses": ["AISC 360-16 F2", "AISC 360-16 H1.1"],
            "members": [
                { "id": "e1", "ref": "Beam", "section": "S1", "util": 0.4567, "status": "ok", "check": { "id": "flexMajor", "clause": "F2" }, "partial": [], "set": "s1",
                  "sets": [{ "set": "s1", "name": "1.2D+1.6L", "checks": [
                    { "id": "flexMajor", "clause": "F2", "demand": 123456789, "capacity": 234567890, "unit": "N·mm", "ratio": 0.526 },
                    { "id": "slender", "clause": "F2", "demand": 0.5, "capacity": 1, "unit": "", "ratio": 0.5 },
                    { "id": "count", "clause": "D2", "demand": 2, "capacity": 6, "unit": "", "ratio": 0.3333 }
                  ] }] },
                { "id": "e2", "ref": "Col", "section": "S2", "util": null, "status": "not-checked", "why": "role-auto", "set": null, "sets": [], "defl": { "value": 12.345, "limit": 240, "ratio": 0.0514, "name": "Live" } },
                { "id": "e3", "ref": "Col2", "section": "S3", "util": 1.234, "status": "fail", "check": { "id": "interaction", "clause": "H1.1" }, "partial": ["few-bar"], "set": "c1",
                  "sets": [{ "set": "c1", "name": "Combo C", "checks": [{ "id": "interaction", "clause": "H1.1", "demand": 1000, "capacity": 800, "unit": "N", "ratio": 1.25 }] }] }
            ]
        });
        let t = |k: &str, p: Option<&Value>| -> String {
            match p.and_then(Value::as_object) {
                Some(o) => {
                    let mut keys: Vec<&String> = o.keys().collect();
                    keys.sort();
                    let parts: Vec<String> =
                        keys.iter().map(|x| format!("{x}={}", o.get(*x).map(d_num_text).unwrap_or_default())).collect();
                    format!("{k}|{}", parts.join(","))
                }
                None => k.to_string(),
            }
        };
        let tabs = design_tables(&res, &t);
        assert_eq!(tabs.len(), 6);
        assert_eq!(tabs[0]["title"], json!("frame.des.title"));
        assert_eq!(tabs[0]["rows"][2], json!(["frame.des.grade", "A992"]));
        assert_eq!(tabs[0]["rows"][4], json!(["frame.des.lengths", "frame.des.lengths-text|ky=1,kz=1,lb=1"]));
        assert_eq!(tabs[0]["rows"][5], json!(["frame.des.modulus", "frame.des.modulus-text|E=200000,G=77000"]));
        assert_eq!(tabs[0]["rows"][7], json!(["frame.des.counts", "frame.des.counts-text|bad=1,combos=4,n=2,partial=1,skip=1"]));
        assert_eq!(tabs[1]["title"], json!("frame.des.summary"));
        assert_eq!(
            tabs[1]["rows"][0],
            json!(["e1", "Beam", "S1", "45.7 %", "frame.des.st.ok", "frame.des.check.flexMajor · F2", "1.2D+1.6L"])
        );
        assert_eq!(tabs[1]["rows"][1], json!(["e2", "Col", "S2", "", "frame.des.st.not-checked", "frame.des.why.role-auto", ""]));
        assert_eq!(
            tabs[1]["rows"][2],
            json!([
                "e3",
                "Col2",
                "S3",
                "123.4 %",
                "frame.des.st.fail",
                "frame.des.check.interaction · H1.1 · frame.des.partial|why=frame.des.why.few-bar",
                "Combo C"
            ])
        );
        assert_eq!(tabs[2]["title"], json!("frame.des.clauses"));
        assert_eq!(tabs[3]["title"], json!("frame.des.service"));
        assert_eq!(tabs[3]["rows"][0], json!(["e2", "12.35 mm", "L/240", "5.1 %", "Live"]));
        assert_eq!(tabs[4]["title"], json!("frame.des.member-title|id=e1,set=1.2D+1.6L"));
        assert_eq!(tabs[4]["rows"][0], json!(["frame.des.check.flexMajor", "F2", "123.46 kN·m", "234.57 kN·m", "52.6 %"]));
        assert_eq!(tabs[4]["rows"][1], json!(["frame.des.check.slender", "F2", "0.500", "1.00", "50.0 %"]));
        assert_eq!(tabs[4]["rows"][2], json!(["frame.des.check.count", "D2", "2.000", "6.000", "33.3 %"]));
        assert_eq!(tabs[5]["title"], json!("frame.des.member-title|id=e3,set=Combo C"));
        assert_eq!(tabs[5]["rows"][0], json!(["frame.des.check.interaction", "H1.1", "1.00 kN", "0.80 kN", "125.0 %"]));
    }
}
