//! rc-design.js (0.8 SU.1056 step 3): ACI 318-19 reinforced concrete member checks on a solved frame.
//! This slice ports `cleanRc` and `magnifyNonSway`; `checkRcFrame`, its section setup and Bresler/beam/column
//! checks follow once rc-aci318 is ported.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::option_map_unit_fn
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

fn g(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}
fn aci_flex(sec: &Value, rc: &Value, axis: &str, sign: f64) -> Option<Value> {
    let r = crate::rc::aci318::beam_flexure(&json!({
        "b": sec["b"], "h": sec["h"], "bars": sec["bars"], "fc": rc["fc"], "fy": rc["fy"], "axis": axis, "sign": sign
    }));
    (r.get("ok").and_then(Value::as_bool) == Some(true)).then_some(r)
}
fn section_setup(sec: &Value, rc: &Value) -> Value {
    let (b, h) = (sec["b"].as_f64().unwrap_or(0.0), sec["h"].as_f64().unwrap_or(0.0));
    let mut flex = serde_json::Map::new();
    for axis in ["y", "z"] {
        for sign in [1.0, -1.0] {
            flex.insert(format!("{axis}{}", if sign > 0.0 { "+" } else { "-" }), aci_flex(sec, rc, axis, sign).unwrap_or(Value::Null));
        }
    }
    let dy = crate::rc::aci318::interaction(
        &json!({ "b": b, "h": h, "bars": sec["bars"], "fc": rc["fc"], "fy": rc["fy"], "axis": "y", "spiral": sec["spiral"] }),
    );
    let dz = crate::rc::aci318::interaction(
        &json!({ "b": b, "h": h, "bars": sec["bars"], "fc": rc["fc"], "fy": rc["fy"], "axis": "z", "spiral": sec["spiral"] }),
    );
    let bars: Vec<crate::rc::section::BarPt> = sec["bars"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| crate::rc::section::BarPt { y: g(r, "y"), z: g(r, "z"), a: g(r, "A") })
        .collect();
    let mut shear = serde_json::Map::new();
    for (dir, axis) in [("z", "y"), ("y", "z")] {
        let lay = crate::rc::section::layers_for(&bars, b, h, axis, 1.0);
        let depth = lay.depth;
        let mut as_ = 0.0;
        let mut sum = 0.0;
        for l in &lay.layers {
            if l.d > depth / 2.0 {
                as_ += l.as_;
                sum += l.as_ * l.d;
            }
        }
        let d = if as_ > 0.0 { sum / as_ } else { 0.8 * depth };
        shear.insert(dir.to_string(), json!({ "bw": lay.width, "d": d, "h": depth, "As": as_ }));
    }
    let tth = crate::rc::aci318::torsion_threshold(&json!({ "b": b, "h": h, "fc": rc["fc"], "lambda": rc["lambda"] }));
    json!({ "flex": flex, "D": { "y": dy, "z": dz }, "shear": shear, "Ag": b * h, "Tth": tth })
}
fn moment_at(d: &Value, pu: f64) -> f64 {
    let pts = d.get("points").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut best: f64 = 0.0;
    for k in 0..pts.len().saturating_sub(1) {
        let (a, b) = (&pts[k], &pts[k + 1]);
        if (g(a, "phiPn") - pu) * (g(b, "phiPn") - pu) > 0.0 {
            continue;
        }
        let den = g(b, "phiPn") - g(a, "phiPn");
        let t = if den.abs() < 1e-12 { 0.0 } else { (pu - g(a, "phiPn")) / den };
        best = best.max(g(a, "phiMn") + t * (g(b, "phiMn") - g(a, "phiMn")));
    }
    best
}
fn ray_uncapped(d: &Value, pu: f64, mu: f64) -> f64 {
    let pts: Vec<Value> = d
        .get("points")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|p| json!({ "phi": p.get("phi"), "Pn": p.get("Pn"), "phiPn": g(p, "phi") * g(p, "Pn"), "phiMn": p.get("phiMn") }))
        .collect();
    let first = pts.first().cloned().unwrap_or(json!({ "phi": 0.65, "Pn": 0.0 }));
    let mut dd = d.clone();
    dd["phiPnMax"] = json!(g(&first, "phi") * g(&first, "Pn"));
    dd["points"] = json!(pts);
    crate::rc::aci318::pm_ratio(&dd, pu, mu)
}
fn add_chk(
    checks: &mut Vec<Value>,
    clauses: &mut std::collections::BTreeSet<String>,
    id: &str,
    clause: &str,
    demand: f64,
    capacity: f64,
    x: Value,
    unit: &str,
) {
    let ratio = if capacity > 0.0 {
        demand / capacity
    } else if demand > 0.0 {
        f64::INFINITY
    } else {
        0.0
    };
    checks.push(json!({ "id": id, "clause": clause, "demand": demand, "capacity": capacity, "ratio": ratio, "unit": unit, "x": x }));
    clauses.insert(clause.to_string());
}
fn keep(worst: &mut std::collections::BTreeMap<String, Value>, id: &str, clause: &str, demand: f64, capacity: f64, x: Value, unit: &str) {
    let r = if capacity > 0.0 {
        demand / capacity
    } else if demand > 0.0 {
        f64::INFINITY
    } else {
        0.0
    };
    let replace = worst.get(id).and_then(|w| w.get("r").and_then(Value::as_f64)).is_none_or(|old| r > old);
    if replace {
        worst.insert(
            id.to_string(),
            json!({ "id": id, "clause": clause, "demand": demand, "capacity": capacity, "x": x, "unit": unit, "r": r }),
        );
    }
}
/// `checkRcFrame(model, sol, rc, { n })`: ACI 318-19 member checks over solved strength combinations.
pub fn check_rc_frame(model: &Value, sol: &Value, rc_in: Option<&Value>, n: usize) -> Value {
    let rc = clean_rc(rc_in);
    if rc.get("code").and_then(Value::as_str) != Some("aci318") {
        return json!({ "ok": false, "error": "no-code" });
    }
    if sol.get("ok").and_then(Value::as_bool) != Some(true) {
        return json!({ "ok": false, "error": "no-solution" });
    }
    let prep = sol.get("prep").cloned().unwrap_or(json!({}));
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
    let mut setups = serde_json::Map::new();
    let mut members = Vec::new();
    let mut clauses_all = std::collections::BTreeSet::new();
    let members_in = model.get("members").and_then(Value::as_array).cloned().unwrap_or_default();
    for (k, m) in members_in.iter().enumerate() {
        let mid = crate::js::string_of(m.get("id"));
        let sid = crate::js::string_of(m.get("section"));
        let sec = rc.get("sections").and_then(|s| s.get(&sid)).cloned();
        let sec_name = model
            .get("sections")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|s| s.get("id").and_then(Value::as_str) == Some(sid.as_str()))
            .and_then(|s| s.get("name"))
            .cloned()
            .unwrap_or(json!(sid));
        let mut base = json!({
            "id": mid, "ref": m.pointer("/from/ref").cloned().unwrap_or(json!("")), "section": sec_name, "status": "ok", "util": 0.0, "set": "",
            "check": Value::Null, "sets": [], "partial": []
        });
        let Some(sec) = sec else {
            base["status"] = json!("not-checked");
            base["why"] = json!("no-rc-section");
            base["util"] = Value::Null;
            members.push(base);
            continue;
        };
        if !setups.contains_key(&sid) {
            setups.insert(sid.clone(), section_setup(&sec, &rc));
        }
        let s = setups.get(&sid).cloned().unwrap_or(Value::Null);
        let l = prep.pointer(&format!("/mem/{k}/ax/L")).and_then(Value::as_f64).unwrap_or(0.0);
        let mut partial: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        let msec = model
            .get("sections")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|s| s.get("id").and_then(Value::as_str) == Some(sid.as_str()))
            .cloned();
        let ag = g(&s, "Ag");
        if let Some(ms) = &msec
            && (g(ms, "A") - ag).abs() > 0.05 * ag
        {
            partial.insert("area-mismatch".into());
        }
        let like_ig = |i: f64, ig: f64| [1.0, 0.7, 0.35].iter().any(|f| (i - f * ig).abs() <= 0.05 * f * ig);
        let b = g(&sec, "b");
        let h = g(&sec, "h");
        if let Some(ms) = &msec
            && !partial.contains("area-mismatch")
            && !(like_ig(g(ms, "Iy"), b * h * h * h / 12.0) && like_ig(g(ms, "Iz"), h * b * b * b / 12.0))
        {
            partial.insert("axes-mismatch".into());
        }
        let mut diags = Vec::new();
        let mut max_pu: f64 = 0.0;
        for cb in &strength {
            let cid = crate::js::string_of(cb.get("id"));
            let r = sol.pointer(&format!("/results/combo:{cid}")).cloned().unwrap_or(Value::Null);
            let dd = crate::frame_solve::diagram(&prep, &r, k, n);
            if let Some(ns) = dd.get("N").and_then(Value::as_array) {
                for v in ns {
                    max_pu = max_pu.max(-v.as_f64().unwrap_or(0.0));
                }
            }
            diags.push(dd);
        }
        let ex_z = prep.pointer(&format!("/mem/{k}/ax/ex/2")).and_then(Value::as_f64).unwrap_or(0.0);
        let vertical = ex_z.abs() > 0.999999;
        let role = match sec.get("role").and_then(Value::as_str) {
            Some("beam") => "beam",
            Some("column") => "column",
            _ => {
                if vertical || max_pu >= 0.1 * g(&rc, "fc") * ag {
                    "column"
                } else {
                    "beam"
                }
            }
        };
        let igy = b * h * h * h / 12.0;
        let igz = h * b * b * b / 12.0;
        let columns = role == "column" && rc.get("sway") == Some(&json!(false));
        let mag_all: Vec<Value> = if columns {
            diags
                .iter()
                .map(|dd| {
                    let pu = dd
                        .get("N")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .map(|v| -v.as_f64().unwrap_or(0.0))
                        .fold(0.0f64, f64::max)
                        .max(0.0);
                    let my: Vec<f64> = dd.get("My").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
                    let mz: Vec<f64> = dd.get("Mz").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
                    json!({ "y": magnify_non_sway(&my, pu, h, igy, l, &rc), "z": magnify_non_sway(&mz, pu, b, igz, l, &rc) })
                })
                .collect()
        } else {
            Vec::new()
        };
        if columns {
            let worst = |ax: &str| -> Value {
                let mut best: Option<(f64, Value)> = None;
                for m in &mag_all {
                    let mv = &m[ax];
                    if mv.get("slender") != Some(&json!(true)) {
                        continue;
                    }
                    let rank =
                        if mv.get("unstable") == Some(&json!(true)) { 1e9 } else { mv.get("delta").and_then(Value::as_f64).unwrap_or(1.0) };
                    if best.as_ref().is_none_or(|(r, _)| rank > *r) {
                        best = Some((rank, mv.clone()));
                    }
                }
                best.map(|(_, v)| v).unwrap_or(Value::Null)
            };
            base["mag"] = json!({ "y": worst("y"), "z": worst("z") });
        }
        for (ci, cb) in strength.iter().enumerate() {
            let d = &diags[ci];
            let mag = if columns { Some(&mag_all[ci]) } else { None };
            let mut checks: Vec<Value> = Vec::new();
            let mut worst: std::collections::BTreeMap<String, Value> = std::collections::BTreeMap::new();
            let xs: Vec<f64> = d.get("x").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
            for q in 0..xs.len() {
                let x = json!(xs[q]);
                let get = |key: &str| d.get(key).and_then(Value::as_array).and_then(|a| a.get(q)).and_then(Value::as_f64).unwrap_or(0.0);
                let pu = -get("N");
                let vy = get("Vy").abs();
                let vz = get("Vz").abs();
                let t = get("T").abs();
                let mut my = get("My");
                let mut mz = get("Mz");
                if let Some(mg) = mag {
                    for ax in ["y", "z"] {
                        let gg = &mg[ax];
                        if gg.get("slender") != Some(&json!(true)) || gg.get("unstable") == Some(&json!(true)) {
                            continue;
                        }
                        let m2 = gg["M2"].as_f64().unwrap_or(0.0);
                        let m2min = gg["M2min"].as_f64().unwrap_or(0.0);
                        if m2 >= m2min {
                            let mc = gg["Mc"].as_f64().unwrap_or(0.0);
                            if ax == "y" {
                                my = if my == 0.0 { 1.0 } else { my.signum() } * my.abs().max(mc);
                            } else {
                                mz = if mz == 0.0 { 1.0 } else { mz.signum() } * mz.abs().max(mc);
                            }
                        } else {
                            let cl = format!("ACI 318-19 6.6.4.5.4 (M2,min about {ax})");
                            let r = crate::rc::aci318::pm_ratio(&s["D"][ax], pu, gg["Mc"].as_f64().unwrap_or(0.0));
                            keep(&mut worst, "rc-pm", &cl, r, 1.0, x.clone(), "");
                        }
                    }
                }
                if let Some(mg) = mag
                    && q == 0
                {
                    for ax in ["y", "z"] {
                        if mg[ax].get("unstable") == Some(&json!(true)) {
                            keep(
                                &mut worst,
                                "rc-slender-buckling",
                                "ACI 318-19 6.6.4.5.2",
                                pu,
                                0.75 * mg[ax]["Pc"].as_f64().unwrap_or(0.0),
                                x.clone(),
                                "N",
                            );
                        }
                    }
                }
                if role == "beam" {
                    let fy = &s["flex"][format!("y{}", if my >= 0.0 { "+" } else { "-" })];
                    let fz = &s["flex"][format!("z{}", if mz >= 0.0 { "+" } else { "-" })];
                    let ry = if fy.is_null() { f64::INFINITY } else { my.abs() / fy["phiMn"].as_f64().unwrap_or(0.0) };
                    let rz = if fz.is_null() { f64::INFINITY } else { mz.abs() / fz["phiMn"].as_f64().unwrap_or(0.0) };
                    keep(
                        &mut worst,
                        "rc-flexure",
                        "ACI 318-19 22.2 + Table 21.2.2",
                        ry + if mz.abs() > 1e-9 { rz } else { 0.0 },
                        1.0,
                        x.clone(),
                        "",
                    );
                    if my.abs() > 1e-6 && !fy.is_null() {
                        if fy.get("ductile") != Some(&json!(true)) {
                            keep(
                                &mut worst,
                                "rc-ductility",
                                "ACI 318-19 9.3.3.1",
                                0.004,
                                fy["epsT"].as_f64().unwrap_or(0.0),
                                x.clone(),
                                "",
                            );
                        }
                        if fy.get("AsMinOk") != Some(&json!(true)) {
                            keep(
                                &mut worst,
                                "rc-as-min",
                                "ACI 318-19 9.6.1.2",
                                fy["AsMin"].as_f64().unwrap_or(0.0),
                                fy["As"].as_f64().unwrap_or(0.0),
                                x.clone(),
                                "mm²",
                            );
                        }
                    }
                } else {
                    let uy = crate::rc::aci318::pm_ratio(&s["D"]["y"], pu, my);
                    let uz = crate::rc::aci318::pm_ratio(&s["D"]["z"], pu, mz);
                    let both = my.abs().min(mz.abs()) > 0.01 * my.abs().max(mz.abs()).max(1e-9);
                    let (r, clause) = if !both {
                        (if my.abs() >= mz.abs() { uy } else { uz }, "ACI 318-19 22.4 + Table 21.2.2")
                    } else if pu >= 0.1 * g(&rc, "fc") * ag {
                        let first =
                            s["D"]["y"]["points"].as_array().and_then(|a| a.first()).cloned().unwrap_or(json!({ "phi": 0.65, "Po": 1.0 }));
                        (
                            ray_uncapped(&s["D"]["y"], pu, my) + ray_uncapped(&s["D"]["z"], pu, mz)
                                - pu / (g(&first, "phi") * g(&first, "Po")),
                            "ACI 318-19 R22.4 (Bresler 1960)",
                        )
                    } else {
                        (
                            my.abs() / moment_at(&s["D"]["y"], pu).max(1e-9) + mz.abs() / moment_at(&s["D"]["z"], pu).max(1e-9),
                            "ACI 318-19 R22.4 (linear, low axial load)",
                        )
                    };
                    let r2 =
                        if both && pu >= 0.1 * g(&rc, "fc") * ag { r.max(pu / s["D"]["y"]["phiPnMax"].as_f64().unwrap_or(1.0)) } else { r };
                    keep(&mut worst, "rc-pm", clause, r2, 1.0, x.clone(), "");
                }
                for (axis, v) in [("z", vz), ("y", vy)] {
                    if v < 1e-6 && axis == "y" {
                        continue;
                    }
                    let sh = &s["shear"][axis];
                    let ties_av = sec.pointer("/ties/Av").and_then(Value::as_f64).unwrap_or(0.0);
                    let ties_s = sec.pointer("/ties/s").and_then(Value::as_f64).unwrap_or(0.0);
                    let r = crate::rc::aci318::beam_shear(&json!({
                        "bw": sh["bw"], "d": sh["d"], "h": sh["h"], "fc": rc["fc"], "fyt": rc["fyt"], "Av": ties_av, "s": ties_s,
                        "Vu": v, "Nu": pu, "As": sh["As"], "lambda": rc["lambda"], "Ag": ag
                    }));
                    keep(
                        &mut worst,
                        &format!("rc-shear-{axis}"),
                        "ACI 318-19 22.5.1.1 + Table 22.5.5.1",
                        v,
                        r["phiVn"].as_f64().unwrap_or(0.0),
                        x.clone(),
                        "N",
                    );
                    if r.get("sizeOk") != Some(&json!(true)) {
                        let cap = crate::rc::aci318::PHI_SHEAR
                            * (r["Vc"].as_f64().unwrap_or(0.0)
                                + 0.66 * g(&rc, "fc").sqrt().min(8.3) * sh["bw"].as_f64().unwrap_or(0.0) * sh["d"].as_f64().unwrap_or(0.0));
                        keep(&mut worst, "rc-shear-size", "ACI 318-19 22.5.1.2", v, cap, x.clone(), "N");
                    }
                    if r.get("AvMinOk") != Some(&json!(true)) {
                        keep(&mut worst, "rc-av-min", "ACI 318-19 9.6.3.1", r["AvMin"].as_f64().unwrap_or(0.0), ties_av, x.clone(), "mm²");
                    }
                    if sec.get("ties").is_some() && r.get("sOk") != Some(&json!(true)) {
                        let cl = if role == "column" { "ACI 318-19 10.7.6.5.2" } else { "ACI 318-19 9.7.6.2.2" };
                        keep(&mut worst, "rc-spacing", cl, ties_s, r["sMax"].as_f64().unwrap_or(0.0), x.clone(), "mm");
                    }
                }
                if t > g(&s, "Tth") {
                    partial.insert("torsion".into());
                }
            }
            for w in worst.values() {
                let unit = w["unit"].as_str().unwrap_or("");
                add_chk(
                    &mut checks,
                    &mut clauses_all,
                    w["id"].as_str().unwrap_or(""),
                    w["clause"].as_str().unwrap_or(""),
                    w["demand"].as_f64().unwrap_or(0.0),
                    w["capacity"].as_f64().unwrap_or(0.0),
                    w["x"].clone(),
                    unit,
                );
            }
            let gov = checks
                .iter()
                .max_by(|a, b| a["ratio"].as_f64().unwrap_or(-1.0).total_cmp(&b["ratio"].as_f64().unwrap_or(-1.0)))
                .cloned()
                .unwrap_or(json!({ "ratio": -1.0 }));
            let gu = gov["ratio"].as_f64().unwrap_or(-1.0);
            base["sets"].as_array_mut().map(|a| a.push(json!({ "set": cb["id"], "name": cb["name"], "clause": cb.get("clause").cloned().unwrap_or(Value::Null), "util": gu, "checks": checks })));
            let better = base["check"].is_null() || gu > base["util"].as_f64().unwrap_or(0.0);
            if better {
                base["util"] = json!(gu);
                base["set"] = cb["id"].clone();
                base["check"] = json!({ "id": gov["id"], "clause": gov["clause"], "ratio": gov["ratio"], "x": gov["x"] });
            }
        }
        if role == "column" && rc.get("sway") != Some(&json!(false)) {
            let kf = g(&rc, "k");
            if ["y", "z"].iter().any(|axis| kf * l / (0.3 * (if *axis == "y" { h } else { b })) > 22.0) {
                partial.insert("slender-sway".into());
            }
        }
        base["role"] = json!(role);
        base["partial"] = json!(partial.iter().collect::<Vec<_>>());
        base["status"] = json!(if base["util"].as_f64().unwrap_or(0.0) > 1.0 {
            "fail"
        } else if !partial.is_empty() {
            "partial"
        } else {
            "ok"
        });
        base["L"] = json!(l);
        members.push(base);
    }
    let checked: Vec<&Value> = members.iter().filter(|m| m.get("util").and_then(Value::as_f64).is_some()).collect();
    let max_u = checked.iter().filter_map(|m| m.get("util").and_then(Value::as_f64)).fold(0.0f64, f64::max);
    json!({
        "ok": true, "code": "aci318", "edition": crate::rc::aci318::EDITION, "design": rc, "members": members, "max": max_u,
        "counts": {
            "checked": checked.len(),
            "failed": checked.iter().filter(|m| m["status"] == json!("fail")).count(),
            "partial": checked.iter().filter(|m| m["status"] == json!("partial")).count(),
            "notChecked": members.len() - checked.len()
        },
        "clauses": clauses_all.iter().collect::<Vec<_>>(), "combos": strength.len()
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
    #[test]
    fn rc_frame_member_checks() {
        let identity = json!([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
        let prep = json!({ "nn": 2, "mem": [{ "id": "m1", "i": 0, "j": 1, "ax": { "L": 4000.0, "ex": [1.0, 0.0, 0.0], "ey": [0.0, 1.0, 0.0], "ez": [0.0, 0.0, 1.0] }, "T": identity, "c": [0,0,0], "kg": 0, "E": 200000.0, "G": 77000.0, "rho": 7850.0, "A": 180000.0, "Iy": 5.4e9, "Iz": 1.35e9, "J": 1.0e10 }] });
        let ends = json!([0.0, 0.0, 0.0, 0.0, 30000000.0, -10000000.0, 0.0, 0.0, 0.0, 0.0, -30000000.0, -10000000.0]);
        let r = json!({ "ends": ends, "u": vec![0.0; 12], "loads": [[]] });
        let model = json!({
            "members": [{ "id": "m1", "section": "s1" }],
            "sections": [{ "id": "s1", "name": "B", "A": 180000.0, "Iy": 5.4e9, "Iz": 1.35e9 }],
            "combos": [{ "id": "C1", "name": "C1", "limit": "strength" }]
        });
        let sol = json!({ "ok": true, "prep": prep, "results": { "combo:C1": r } });
        let rc = json!({
            "code": "aci318", "fc": 28.0, "fy": 420.0, "fyt": 420.0, "sway": false, "k": 1.0, "betaDns": 0.6,
            "sections": { "s1": { "b": 300.0, "h": 600.0, "bars": [
                { "y": -100.0, "z": -250.0, "A": 314.0 }, { "y": 100.0, "z": -250.0, "A": 314.0 },
                { "y": -100.0, "z": 250.0, "A": 314.0 }, { "y": 100.0, "z": 250.0, "A": 314.0 }
            ], "ties": { "Av": 157.0, "s": 150.0 } } }
        });
        let res = check_rc_frame(&model, &sol, Some(&rc), 8);
        assert_eq!(res["ok"], json!(true));
        assert_eq!(res["code"], json!("aci318"));
        assert_eq!(res["edition"], json!("ACI 318-19"));
        assert!((res["max"].as_f64().unwrap_or(0.0) - 0.4015002139620898).abs() < 1e-10);
        assert_eq!(res["counts"]["checked"], json!(1));
        assert_eq!(res["counts"]["failed"], json!(0));
        assert_eq!(res["combos"], json!(1));
        assert_eq!(res["clauses"], json!(["ACI 318-19 22.2 + Table 21.2.2", "ACI 318-19 22.5.1.1 + Table 22.5.5.1"]));
        let m = &res["members"][0];
        assert_eq!(m["role"], json!("beam"));
        assert_eq!(m["status"], json!("ok"));
        assert_eq!(m["section"], json!("B"));
        assert_eq!(m["L"].as_f64(), Some(4000.0));
        assert_eq!(m["partial"], json!([]));
        assert_eq!(m["check"]["id"], json!("rc-flexure"));
        assert!((m["check"]["ratio"].as_f64().unwrap_or(0.0) - 0.4015002139620898).abs() < 1e-10);
        assert_eq!(m["sets"][0]["checks"].as_array().map_or(0, Vec::len), 2);
    }
}
