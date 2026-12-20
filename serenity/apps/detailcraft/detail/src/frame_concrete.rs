//! frame-concrete.js (0.8 SU.1056): concrete settings, material/stiffness, diaphragms and suggestFloors.
//! rcOf/seismicCases/rayleighPeriods/floorWeights/drift rows follow once rc-design and plate-solve are in.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::collapsible_if
)]
use serde_json::{Map, Value, json};

pub const SYSTEMS: [&str; 4] = ["steel-mf", "concrete-mf", "steel-ebf", "other"];
pub const RISKS: [&str; 3] = ["II", "III", "IV"];
pub const ROLES: [&str; 3] = ["auto", "beam", "column"];
pub const GEN: &str = "elf";
fn n(v: Option<&Value>, d: f64, lo: f64, hi: f64) -> f64 {
    match number(v) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => x,
        _ => d,
    }
}
fn opt(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    number(v).filter(|x| x.is_finite() && *x >= lo && *x <= hi)
}
fn number(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::String(s)) if !s.trim().is_empty() => s.trim().parse::<f64>().ok(),
        Some(Value::Number(x)) => x.as_f64(),
        Some(Value::Null) | None => None,
        _ => None,
    }
}
fn txt(s: Option<&Value>, max: usize) -> String {
    let s = match s {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().chars().take(max).collect()
}
fn row(v: Option<&Value>, dn: f64, dd: f64) -> Value {
    json!({
        "n": n(v.and_then(|v| v.get("n")), dn, 0.0, 40.0).round(),
        "d": n(v.and_then(|v| v.get("d")), dd, 6.0, 60.0)
    })
}
/// `cleanConcrete(x)`: untrusted concrete settings → clean, or null when absent.
pub fn clean_concrete(x: Option<&Value>) -> Option<Value> {
    let x = x?.as_object()?;
    let m = x.get("mat").cloned().unwrap_or(json!({}));
    let s = x.get("seismic").cloned().unwrap_or(json!({}));
    let mut out = Map::new();
    out.insert(
        "mat".into(),
        json!({
            "fc": n(m.get("fc"), 28.0, 10.0, 120.0), "fy": n(m.get("fy"), 420.0, 200.0, 700.0), "fyt": n(m.get("fyt"), 420.0, 200.0, 700.0),
            "lambda": n(m.get("lambda"), 1.0, 0.75, 1.0), "sway": m.get("sway") != Some(&json!(false)), "k": n(m.get("k"), 1.0, 0.5, 5.0),
            "betaDns": n(m.get("betaDns"), 0.6, 0.0, 1.0), "cracked": m.get("cracked") != Some(&json!(false))
        }),
    );
    let mut forms = Map::new();
    if let Some(fm) = x.get("forms").and_then(Value::as_object) {
        for (name, f) in fm.iter().take(500) {
            let Some(fo) = f.as_object() else { continue };
            let (Some(b), Some(h)) = (opt(fo.get("b"), 50.0, 5000.0), opt(fo.get("h"), 50.0, 5000.0)) else { continue };
            let cover = n(fo.get("cover"), 50.0, 10.0, b.min(h) / 2.0 - 1.0);
            let cage = fo.get("cage").and_then(Value::as_object).map(|c| json!({
                "ny": n(c.get("ny"), 3.0, 2.0, 20.0).round(), "nz": n(c.get("nz"), 3.0, 2.0, 20.0).round(), "d": n(c.get("d"), 25.0, 6.0, 60.0)
            }));
            let tie = fo.get("tie").cloned().unwrap_or(json!({}));
            let role = fo.get("role").and_then(Value::as_str).filter(|r| ROLES.contains(r)).unwrap_or("auto");
            forms.insert(txt(Some(&json!(name)), 40).to_uppercase(), json!({
                "b": b, "h": h, "cover": cover,
                "top": row(fo.get("top"), 2.0, 20.0), "bottom": row(fo.get("bottom"), 3.0, 20.0), "side": row(fo.get("side"), 0.0, 12.0),
                "cage": cage.unwrap_or(Value::Null),
                "tie": { "legs": n(tie.get("legs"), 2.0, 0.0, 12.0).round(), "d": n(tie.get("d"), 10.0, 6.0, 32.0), "s": n(tie.get("s"), 150.0, 20.0, 1000.0) },
                "role": role, "spiral": fo.get("spiral") == Some(&json!(true))
            }));
        }
    }
    out.insert("forms".into(), Value::Object(forms));
    out.insert("floors".into(), json!([]));
    out.insert("wcases".into(), json!({}));
    out.insert("seismic".into(), json!({
        "SDS": n(s.get("SDS"), 1.0, 0.0, 5.0), "SD1": n(s.get("SD1"), 0.6, 0.0, 3.0), "S1": n(s.get("S1"), 0.5, 0.0, 3.0),
        "R": n(s.get("R"), 5.0, 1.0, 12.0), "Ie": n(s.get("Ie"), 1.0, 1.0, 1.5), "Cd": n(s.get("Cd"), 4.5, 1.0, 8.0), "TL": n(s.get("TL"), 8.0, 1.0, 30.0),
        "system": s.get("system").and_then(Value::as_str).filter(|x| SYSTEMS.contains(x)).unwrap_or("concrete-mf"),
        "risk": s.get("risk").and_then(Value::as_str).filter(|x| RISKS.contains(x)).unwrap_or("II"),
        "dir": s.get("dir").and_then(Value::as_str).filter(|x| ["X", "Y", "both"].contains(x)).unwrap_or("both"),
        "useT": s.get("useT") == Some(&json!(true)), "Tx": opt(s.get("Tx"), 0.01, 30.0), "Ty": opt(s.get("Ty"), 0.01, 30.0)
    }));
    let mut wcases = Map::new();
    if let Some(wc) = x.get("wcases").and_then(Value::as_object) {
        for (id, f) in wc.iter().take(100) {
            if let Some(v) = opt(Some(f), 0.0, 10.0) {
                wcases.insert(txt(Some(&json!(id)), 20), json!(v));
            }
        }
    }
    out.insert("wcases".into(), Value::Object(wcases));
    let mut floors = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    for fl in x.get("floors").and_then(Value::as_array).into_iter().flatten().take(200) {
        let id = txt(fl.get("id"), 20);
        let Some(z) = opt(fl.get("z"), -1e6, 1e6) else { continue };
        if id.is_empty() || ids.contains(&id) {
            continue;
        }
        ids.push(id.clone());
        let nm = txt(fl.get("name"), 40);
        let name = if nm.is_empty() { id.clone() } else { nm };
        floors.push(json!({ "id": id, "name": name, "z": z, "w": n(fl.get("w"), 0.0, 0.0, 1e9) }));
    }
    out.insert("floors".into(), json!(floors));
    Some(Value::Object(out))
}
/// `concreteMaterial(mat)`: E = 4700 √f'c, G = E/2.4, ρ 2400.
pub fn concrete_material(mat: &Value) -> Value {
    let e = 4700.0 * mat.get("fc").and_then(Value::as_f64).unwrap_or(28.0).sqrt();
    json!({ "E": e, "G": e / 2.4, "rho": 2400.0 })
}
/// `stiffnessFactor(mat, vertical)`: 0.70 columns / 0.35 beams when cracked.
pub fn stiffness_factor(mat: &Value, vertical: bool) -> f64 {
    if mat.get("cracked") != Some(&json!(false)) { if vertical { 0.7 } else { 0.35 } } else { 1.0 }
}
/// `diaphragmsOf(floors)`.
pub fn diaphragms_of(floors: &[Value]) -> Vec<Value> {
    floors.iter().map(|f| json!({ "id": f.get("id"), "name": f.get("name"), "z": f.get("z"), "tol": 1.0 })).collect()
}
/// `suggestFloors(model)`: levels above the lowest support where at least two level members meet.
pub fn suggest_floors(model: &Value) -> Vec<Value> {
    let nodes = model.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let at = |id: &str| nodes.iter().find(|q| q.get("id").and_then(Value::as_str) == Some(id)).cloned();
    let base = model
        .get("supports")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|s| at(s.get("node").and_then(Value::as_str).unwrap_or("")).and_then(|q| q.get("z").and_then(Value::as_f64)).unwrap_or(0.0))
        .fold(f64::INFINITY, f64::min);
    let mut levels: Vec<(f64, Vec<String>)> = Vec::new();
    for m in model.get("members").and_then(Value::as_array).into_iter().flatten() {
        let (Some(a), Some(b)) =
            (at(m.get("i").and_then(Value::as_str).unwrap_or("")), at(m.get("j").and_then(Value::as_str).unwrap_or("")))
        else {
            continue;
        };
        let (za, zb) = (a.get("z").and_then(Value::as_f64).unwrap_or(0.0), b.get("z").and_then(Value::as_f64).unwrap_or(0.0));
        if (za - zb).abs() > 1.0 {
            continue;
        }
        let z = (za + zb) / 2.0;
        let ids =
            [m.get("i").and_then(Value::as_str).unwrap_or("").to_string(), m.get("j").and_then(Value::as_str).unwrap_or("").to_string()];
        if let Some(l) = levels.iter_mut().find(|(lz, _)| (*lz - z).abs() <= 1.0) {
            for id in ids {
                if !l.1.contains(&id) {
                    l.1.push(id);
                }
            }
        } else {
            levels.push((z, ids.to_vec()));
        }
    }
    let mut out: Vec<(f64, Vec<String>)> =
        levels.into_iter().filter(|(z, ids)| base.is_finite() && *z > base + 1.0 && ids.len() >= 2).collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter()
        .enumerate()
        .map(|(k, (z, _))| {
            let id = format!("F{}", k + 1);
            json!({ "id": id, "name": id, "z": (z * 10.0).round() / 10.0, "w": 0.0 })
        })
        .collect()
}

/// `rcOf(concrete, model)`: the bars and ties of every form whose name a model section carries, keyed by section id.
pub fn rc_of(concrete: Option<&Value>, model: &Value) -> Value {
    let c = clean_concrete(concrete).or_else(|| clean_concrete(Some(&json!({})))).unwrap_or(json!({}));
    let area = |d: f64| std::f64::consts::PI * d * d / 4.0;
    let mut sections = Map::new();
    for s in model.get("sections").and_then(Value::as_array).into_iter().flatten() {
        let name = s.get("name").and_then(Value::as_str).unwrap_or("").to_uppercase();
        let Some(f) = c.get("forms").and_then(|fm| fm.get(&name)) else { continue };
        let b = f["b"].as_f64().unwrap_or(0.0);
        let h = f["h"].as_f64().unwrap_or(0.0);
        let cover = f["cover"].as_f64().unwrap_or(50.0);
        let bars: Vec<Value> = if let Some(cage) = f.get("cage").filter(|v| !v.is_null()) {
            crate::rc::section::perimeter_bars(
                b,
                h,
                cover,
                cage["ny"].as_f64().unwrap_or(3.0),
                cage["nz"].as_f64().unwrap_or(3.0),
                area(cage["d"].as_f64().unwrap_or(25.0)),
            )
            .into_iter()
            .map(|p| json!({ "y": p.y, "z": p.z, "A": p.a }))
            .collect()
        } else {
            let row = |k: &str, default_d: f64| -> Option<crate::rc::section::BarRow> {
                let r = f.get(k).unwrap_or(&Value::Null);
                let n = r["n"].as_f64().unwrap_or(0.0);
                (n > 0.0).then(|| crate::rc::section::BarRow { n, a: area(r["d"].as_f64().unwrap_or(default_d)), cover })
            };
            crate::rc::section::rect_bars(b, h, row("top", 20.0), row("bottom", 20.0), row("side", 12.0))
                .into_iter()
                .map(|p| json!({ "y": p.y, "z": p.z, "A": p.a }))
                .collect()
        };
        let role = f["role"].as_str().unwrap_or("auto");
        let mut sec = json!({ "b": b, "h": h, "bars": bars, "role": role, "spiral": f["spiral"] });
        let legs = f.pointer("/tie/legs").and_then(Value::as_f64).unwrap_or(0.0);
        if legs > 0.0 {
            sec["ties"] = json!({ "Av": legs * area(f.pointer("/tie/d").and_then(Value::as_f64).unwrap_or(10.0)), "s": f.pointer("/tie/s").and_then(Value::as_f64).unwrap_or(150.0) });
        }
        sections.insert(s.get("id").and_then(Value::as_str).unwrap_or("").to_string(), sec);
    }
    let mut input = c.get("mat").cloned().unwrap_or(json!({}));
    input["code"] = json!("aci318");
    input["sections"] = Value::Object(sections);
    crate::rc_design::clean_rc(Some(&input))
}

/// `seismicCases(frame, concrete, { name })`: ELF cases per direction/sign with the floors' forces on the diaphragms.
pub fn seismic_cases(frame: &Value, concrete: Option<&Value>, name: Option<&dyn Fn(&str, i64) -> String>) -> Value {
    let Some(c) = clean_concrete(concrete) else {
        return json!({ "ok": false, "error": "no-floors" });
    };
    let floors_all = c["floors"].as_array().cloned().unwrap_or_default();
    if floors_all.is_empty() {
        return json!({ "ok": false, "error": "no-floors" });
    }
    let model = frame.get("model").cloned().unwrap_or(json!({}));
    let have: Vec<String> = model
        .get("diaphragms")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|d| d.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    let floors: Vec<Value> = floors_all
        .iter()
        .filter(|f| f.get("id").and_then(Value::as_str).is_some_and(|id| have.contains(&id.to_string())))
        .cloned()
        .collect();
    let skipped: Vec<Value> = floors_all
        .iter()
        .filter(|f| f.get("id").and_then(Value::as_str).is_none_or(|id| !have.contains(&id.to_string())))
        .filter_map(|f| f.get("id").cloned())
        .collect();
    if floors.is_empty() {
        return json!({ "ok": false, "error": "no-floors", "skipped": skipped });
    }
    if !floors.iter().any(|f| f.get("w").and_then(Value::as_f64).unwrap_or(0.0) > 0.0) {
        return json!({ "ok": false, "error": "no-weights", "skipped": skipped });
    }
    let nodes = model.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let at = |id: &str| nodes.iter().find(|q| q.get("id").and_then(Value::as_str) == Some(id)).cloned();
    let sup: Vec<f64> = model
        .get("supports")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| at(s.get("node").and_then(Value::as_str).unwrap_or("")).and_then(|q| q.get("z").and_then(Value::as_f64)))
        .collect();
    if sup.is_empty() {
        return json!({ "ok": false, "error": "no-base" });
    }
    let base = sup.iter().copied().fold(f64::INFINITY, f64::min);
    let s = c["seismic"].clone();
    let levels: Vec<Value> = floors
        .iter()
        .filter(|f| f.get("w").and_then(Value::as_f64).unwrap_or(0.0) > 0.0)
        .map(|f| json!({ "id": f["id"], "z": f["z"], "w": f["w"].as_f64().unwrap_or(0.0) * 1000.0 }))
        .collect();
    let dirs: Vec<&str> = if s["dir"].as_str() == Some("both") { vec!["X", "Y"] } else { vec![s["dir"].as_str().unwrap_or("X")] };
    let mut elf_by = Map::new();
    for dir in &dirs {
        let t = if s["useT"] == json!(true) {
            if *dir == "X" { s.get("Tx").cloned().unwrap_or(Value::Null) } else { s.get("Ty").cloned().unwrap_or(Value::Null) }
        } else {
            Value::Null
        };
        let e = crate::loads_asce7::elf(&json!({
            "levels": levels, "base": base, "SDS": s["SDS"], "SD1": s["SD1"], "S1": s["S1"], "R": s["R"], "Ie": s["Ie"],
            "T": t, "TL": s["TL"], "system": s["system"]
        }));
        elf_by.insert((*dir).to_string(), e);
    }
    let first = elf_by.get(dirs[0]).cloned().unwrap_or(Value::Null);
    let mut cases = Vec::new();
    for dir in &dirs {
        for sign in [1i64, -1i64] {
            let id = format!("E{}{}", dir, if sign > 0 { "1" } else { "2" });
            let nm = name.map(|f| f(dir, sign)).unwrap_or_else(|| format!("E{dir}{}", if sign > 0 { "1" } else { "2" }));
            let e = elf_by.get(*dir).cloned().unwrap_or(Value::Null);
            let forces: Map<String, Value> = e["levels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|l| Some((l.get("id")?.as_str()?.to_string(), l.get("Fx")?.clone())))
                .collect();
            let fc = crate::loads_asce7::floor_case(
                &model,
                &json!({ "id": id, "name": nm, "kind": "seismic", "dir": dir, "forces": forces, "sign": sign }),
            );
            let loads: Vec<Value> = fc["loads"].as_array().into_iter().flatten().filter_map(|l| {
                let q = at(l.get("node").and_then(Value::as_str).unwrap_or(""))?;
                Some(json!({ "type": "node", "at": [q.get("x")?.as_f64()?, q.get("y")?.as_f64()?, q.get("z")?.as_f64()?], "F": l.get("F")?.clone() }))
            }).collect();
            cases.push(
                json!({ "id": id, "name": fc["name"], "kind": "seismic", "selfWeight": 0.0, "gen": GEN, "dir": dir, "loads": loads }),
            );
        }
    }
    json!({ "ok": true, "elf": first, "elfBy": elf_by, "cases": cases, "skipped": skipped })
}

fn f2(v: f64, d: usize) -> String {
    format!("{v:.d$}")
}
/// `problemsOf({ rc, drift, drawn, label, t })`: shared Problems for failed/partial RC members and over-limit drifts.
pub fn problems_of(
    rc: &Value,
    drift: &Value,
    drawn: Option<&dyn Fn(&str) -> String>,
    label: Option<&dyn Fn(&str) -> String>,
    t: &dyn Fn(&str, &Value) -> String,
) -> Vec<Value> {
    let mut out = Vec::new();
    let source = json!({ "name": "detailcraft.frame" });
    let mut seen: Vec<String> = Vec::new();
    if rc.get("ok") == Some(&json!(true)) {
        for m in rc.get("members").and_then(Value::as_array).into_iter().flatten() {
            let id = drawn.map(|f| f(m["id"].as_str().unwrap_or(""))).unwrap_or_else(|| m["id"].as_str().unwrap_or("").to_string());
            let st = m["status"].as_str().unwrap_or("");
            if st == "fail" {
                let key = format!("rc.fail|{id}");
                if seen.contains(&key) {
                    continue;
                }
                seen.push(key);
                let util = m["util"].as_f64().unwrap_or(0.0);
                let chk = m["check"].clone();
                let check_id = chk["id"].as_str().unwrap_or("");
                let clause = chk["clause"].as_str().unwrap_or("");
                let check_t = t(&format!("frame.rc.check.{check_id}"), &json!({}));
                let text = t("frame.rc.prob.fail", &json!({ "util": f2(util * 100.0, 1), "check": check_t, "clause": clause }));
                out.push(json!({
                    "id": format!("rc.fail:{id}"), "code": "rc.fail", "severity": "warning", "source": source,
                    "about": [{ "kind": "member", "id": id, "label": label.map(|f| f(&id)).unwrap_or_default() }],
                    "msg": { "key": "frame.rc.prob.fail", "vars": { "util": (util * 1000.0).round() / 10.0, "check": check_id, "clause": clause } },
                    "text": text, "req": { "op": "<=", "value": 1.0, "unit": "ratio" },
                    "found": { "value": (util * 1e4).round() / 1e4, "unit": "ratio" }
                }));
            } else if st == "partial" {
                let key = format!("rc.partial|{id}");
                if seen.contains(&key) {
                    continue;
                }
                seen.push(key);
                let why = m["partial"].as_array().and_then(|a| a.first()).and_then(Value::as_str).unwrap_or("");
                let why_t = t(&format!("frame.rc.why.{why}"), &json!({}));
                let text = t("frame.rc.prob.partial", &json!({ "why": why_t }));
                out.push(json!({
                    "id": format!("rc.partial:{id}"), "code": "rc.partial", "severity": "note", "source": source,
                    "about": [{ "kind": "member", "id": id, "label": label.map(|f| f(&id)).unwrap_or_default() }],
                    "msg": { "key": "frame.rc.prob.partial", "vars": { "why": why } }, "text": text
                }));
            }
        }
    }
    for d in drift.as_array().into_iter().flatten() {
        let ratio = d["ratio"].as_f64().unwrap_or(0.0);
        if ratio <= 1.0 {
            continue;
        }
        let name = d["name"].as_str().unwrap_or("");
        let set = d["set"].as_str().unwrap_or("");
        let set_name = d["setName"].as_str().unwrap_or("");
        let design = d["design"].as_f64().unwrap_or(0.0);
        let allowed = d["allowed"].as_f64().unwrap_or(0.0);
        let text = t(
            "frame.eq.prob.drift",
            &json!({ "floor": name, "set": set_name, "design": f2(design, 1), "allowed": f2(allowed, 1), "ratio": f2(ratio * 100.0, 1) }),
        );
        out.push(json!({
            "id": format!("drift:{set}:{}", d["id"].as_str().unwrap_or("")), "code": "seismic.drift", "severity": "warning", "source": source,
            "about": [], "msg": { "key": "frame.eq.prob.drift", "vars": { "floor": name, "ratio": (ratio * 1000.0).round() / 10.0 } },
            "text": text, "req": { "op": "<=", "value": (allowed * 100.0).round() / 100.0, "unit": "mm" },
            "found": { "value": (design * 100.0).round() / 100.0, "unit": "mm" }
        }));
    }
    out
}

/// `floorWeights(model, entries, floors)`: the vertical load of each floor (N) from scaled cases, the total and the
/// ground share. Frame-only (plates' own weight/area loads need prepareShell).
pub fn floor_weights(model: &Value, entries: &Value, floors: &Value) -> Value {
    let prep = crate::frame_solve::prepare(model, None);
    if prep.get("error").is_some_and(|e| !e.is_null()) {
        let code = prep.pointer("/error/code").and_then(Value::as_str).unwrap_or("no-solution").to_string();
        return json!({ "ok": false, "error": code });
    }
    let cases = model.get("cases").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut list = Vec::new();
    for e in entries.as_array().into_iter().flatten() {
        let cid = e.get("id").and_then(Value::as_str).unwrap_or("");
        let f = e.get("f").and_then(Value::as_f64).unwrap_or(0.0);
        if f == 0.0 {
            continue;
        }
        if let Some(c) = cases.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(cid)) {
            let mut c2 = c.clone();
            if let Some(loads) = c.get("loads").and_then(Value::as_array) {
                c2["loads"] =
                    json!(loads.iter().filter(|l| l.get("type").and_then(Value::as_str) != Some("area")).cloned().collect::<Vec<_>>());
            }
            list.push(json!({ "c": c2, "f": f }));
        }
    }
    let ls = crate::frame_solve::load_set(&prep, &Value::Array(list));
    let nn = prep.get("nn").and_then(Value::as_u64).unwrap_or(0) as usize;
    let node_f: Vec<f64> = ls["nodeF"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    let mut fz: Vec<f64> = (0..nn).map(|k| node_f.get(6 * k + 2).copied().unwrap_or(0.0)).collect();
    let mem_loads: Vec<Vec<Value>> =
        ls["memLoads"].as_array().into_iter().flatten().map(|a| a.as_array().cloned().unwrap_or_default()).collect();
    for (k, e) in prep.get("mem").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let i = e.get("i").and_then(Value::as_u64).unwrap_or(0) as usize;
        let j = e.get("j").and_then(Value::as_u64).unwrap_or(0) as usize;
        let l = e.pointer("/ax/L").and_then(Value::as_f64).unwrap_or(0.0);
        let ex: Vec<f64> = e.pointer("/ax/ex").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let ey: Vec<f64> = e.pointer("/ax/ey").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        let ez: Vec<f64> = e.pointer("/ax/ez").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_f64).collect();
        for pz in mem_loads.get(k).map(Vec::as_slice).unwrap_or(&[]) {
            let p = crate::frame_solve::equivalent_loads(pz, l);
            let g = |a: &Vec<f64>, idx: usize| a.get(idx).copied().unwrap_or(0.0);
            if let Some(pa) = p.as_array() {
                let pv = |idx: usize| pa.get(idx).and_then(Value::as_f64).unwrap_or(0.0);
                fz[i] += g(&ex, 2) * pv(0) + g(&ey, 2) * pv(1) + g(&ez, 2) * pv(2);
                fz[j] += g(&ex, 2) * pv(6) + g(&ey, 2) * pv(7) + g(&ez, 2) * pv(8);
            }
        }
    }
    let mut fl: Vec<Value> = floors.as_array().cloned().unwrap_or_default();
    fl.sort_by(|a, b| a.get("z").and_then(Value::as_f64).unwrap_or(0.0).total_cmp(&b.get("z").and_then(Value::as_f64).unwrap_or(0.0)));
    let mut weights: Map<String, Value> = Map::new();
    for f in &fl {
        weights.insert(f.get("id").and_then(Value::as_str).unwrap_or("").to_string(), json!(0.0));
    }
    let p: Vec<[f64; 3]> = prep
        .get("P")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|q| {
            let a = q.as_array();
            [
                a.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
                a.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
            ]
        })
        .collect();
    let mut base = f64::INFINITY;
    for s in model.get("supports").and_then(Value::as_array).into_iter().flatten() {
        if let Some(n) = s.get("node").and_then(Value::as_str).and_then(|id| prep.pointer(&format!("/idx/{id}"))).and_then(Value::as_u64) {
            base = base.min(p.get(n as usize).map(|q| q[2]).unwrap_or(0.0));
        }
    }
    let (mut ground, mut total) = (0.0f64, 0.0f64);
    for k in 0..nn {
        let z = p.get(k).map(|q| q[2]).unwrap_or(0.0);
        let w = -fz[k];
        total += w;
        if fl.is_empty() || z <= base + 1.0 {
            ground += w;
            continue;
        }
        let up = fl.iter().find(|f| f.get("z").and_then(Value::as_f64).unwrap_or(0.0) >= z - 1.0).or_else(|| fl.last());
        if let Some(up) = up
            && let Some(id) = up.get("id").and_then(Value::as_str)
        {
            let old = weights.get(id).and_then(Value::as_f64).unwrap_or(0.0);
            weights.insert(id.to_string(), json!(old + w));
        }
    }
    json!({ "ok": true, "weights": Value::Object(weights), "total": total, "ground": ground })
}

/// `rayleighPeriods(frame, sol, concrete)`: the Rayleigh period of the solved frame from each seismic direction's
/// floor displacements (X/Y), using the floors' weights and the seismic-case floor forces.
pub fn rayleigh_periods(frame: &Value, sol: &Value, concrete: Option<&Value>) -> Value {
    let Some(c) = clean_concrete(concrete) else { return json!({ "ok": false, "error": "no-cases" }) };
    if sol.get("ok").and_then(Value::as_bool) != Some(true)
        || frame.pointer("/model/diaphragms").and_then(Value::as_array).is_none_or(Vec::is_empty)
    {
        return json!({ "ok": false, "error": "no-cases" });
    }
    let model = frame.get("model").cloned().unwrap_or(json!({}));
    let mut floor_of: Vec<(String, String)> = Vec::new();
    for d in model.get("diaphragms").and_then(Value::as_array).into_iter().flatten() {
        let did = d.get("id").and_then(Value::as_str).unwrap_or("");
        for nd in d.get("nodes").and_then(Value::as_array).into_iter().flatten() {
            if let Some(s) = nd.as_str() {
                if !floor_of.iter().any(|(n, _)| n == s) {
                    floor_of.push((s.to_string(), did.to_string()));
                }
            }
        }
    }
    let floors_c = c["floors"].as_array().cloned().unwrap_or_default();
    let mut out = Map::new();
    out.insert("ok".into(), json!(false));
    let mut weights = false;
    for dir in ["X", "Y"] {
        let key = format!("case:E{dir}1");
        let r = sol.pointer(&format!("/results/{key}")).cloned();
        let cs = model
            .get("cases")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|q| q.get("id").and_then(Value::as_str) == Some(format!("E{dir}1").as_str()));
        let (Some(r), Some(cs)) = (r, cs) else { continue };
        let idx = if dir == "X" { 0 } else { 1 };
        let mut fmap: Vec<(String, f64)> = Vec::new();
        for l in cs.get("loads").and_then(Value::as_array).into_iter().flatten() {
            if l.get("type").and_then(Value::as_str) != Some("node") {
                continue;
            }
            let node = l.get("node").and_then(Value::as_str).unwrap_or("");
            if let Some((_, fid)) = floor_of.iter().find(|(n, _)| n == node) {
                let f = l.get("F").and_then(Value::as_array).and_then(|a| a.get(idx)).and_then(Value::as_f64).unwrap_or(0.0);
                let old = fmap.iter().find(|(id, _)| id == fid).map(|(_, v)| *v).unwrap_or(0.0);
                if let Some(slot) = fmap.iter_mut().find(|(id, _)| id == fid) {
                    slot.1 = old + f.abs();
                } else {
                    fmap.push((fid.clone(), old + f.abs()));
                }
            }
        }
        let drifts = crate::plate_solve::story_drifts(sol.get("prep").unwrap_or(&Value::Null), &r);
        let (mut cum, mut sw, mut sf) = (0.0f64, 0.0f64, 0.0f64);
        let mut floors = Vec::new();
        for d in &drifts {
            let id = d.get("id").and_then(Value::as_str).unwrap_or("");
            cum += d.get(if idx == 0 { "dx" } else { "dy" }).and_then(Value::as_f64).unwrap_or(0.0);
            let fl = floors_c.iter().find(|q| q.get("id").and_then(Value::as_str) == Some(id));
            let w = fl.and_then(|q| q.get("w")).and_then(Value::as_f64).unwrap_or(0.0) * 1000.0;
            let ff = fmap.iter().find(|(k, _)| k == id).map(|(_, v)| *v).unwrap_or(0.0);
            let delta = cum / 1000.0;
            floors.push(json!({ "id": id, "w": w, "f": ff, "delta": delta }));
            if w > 0.0 {
                weights = true;
                sw += w * delta * delta;
            }
            sf += ff * delta;
        }
        if !(sw > 0.0) || !(sf > 0.0) {
            continue;
        }
        let t = 2.0 * std::f64::consts::PI * (sw / (crate::frame_model::G_ACC * sf)).sqrt();
        out.insert(dir.to_string(), json!({ "T": t, "floors": floors }));
        out.insert("ok".into(), json!(true));
    }
    if out.get("ok") != Some(&json!(true)) {
        out.insert("error".into(), json!(if weights { "no-motion" } else { "no-weights" }));
    }
    Value::Object(out)
}

/// `driftRows(frame, sol, concrete)`: drift-check rows for each seismic case EX1/EY1/EX2/EY2 in sol.results, per floor.
pub fn drift_rows(frame: &Value, sol: &Value, concrete: Option<&Value>) -> Vec<Value> {
    let Some(c) = clean_concrete(concrete) else { return Vec::new() };
    if sol.get("ok").and_then(Value::as_bool) != Some(true)
        || frame.pointer("/model/diaphragms").and_then(Value::as_array).is_none_or(Vec::is_empty)
    {
        return Vec::new();
    }
    let seismic = c.get("seismic").cloned().unwrap_or(json!({}));
    let mut out = Vec::new();
    for (key, r) in sol.get("results").and_then(Value::as_object).into_iter().flatten() {
        if !key.starts_with("case:") {
            continue;
        }
        let rid = r.get("id").and_then(Value::as_str).unwrap_or("");
        let b = rid.as_bytes();
        if rid.len() != 3 || b[0] != b'E' || (b[1] != b'X' && b[1] != b'Y') || (b[2] != b'1' && b[2] != b'2') {
            continue;
        }
        let dir = if b[1] == b'X' { "X" } else { "Y" };
        let drifts = crate::plate_solve::story_drifts(sol.get("prep").unwrap_or(&Value::Null), r);
        let rows = crate::loads_asce7::drift_check(
            &json!(drifts),
            &json!({
                "Cd": seismic.get("Cd"), "Ie": seismic.get("Ie"), "risk": seismic.get("risk"), "dir": dir
            }),
        );
        for mut d in rows.as_array().cloned().unwrap_or_default() {
            d["dir"] = json!(dir);
            d["set"] = r.get("id").cloned().unwrap_or(Value::Null);
            d["setName"] = r.get("name").cloned().unwrap_or(Value::Null);
            out.push(d);
        }
    }
    out
}

fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}
fn num_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                let f = n.as_f64().unwrap_or(0.0);
                if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { format!("{f}") }
            }
        }
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        other => other.to_string(),
    }
}
fn fmt2(v: f64, d: usize) -> String {
    if !v.is_finite() {
        return String::new();
    }
    let p = 10f64.powi(d as i32);
    let r = js_round(v * p) / p;
    format!("{r:.d$}")
}
fn pc(v: Option<&Value>) -> String {
    let Some(x) = v.and_then(Value::as_f64) else { return String::new() };
    if !x.is_finite() {
        return String::new();
    }
    let r = js_round(x * 1000.0) / 10.0;
    format!("{r:.1} %")
}
fn gv(v: &Value, k: &str) -> Value {
    v.get(k).cloned().unwrap_or(Value::Null)
}
fn gs(v: &Value, k: &str) -> String {
    v.get(k).map(num_text).unwrap_or_default()
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
/// `concreteTables({ rc, elf, drift, concrete, slab }, tr)`: assumptions, RC summary, slender, slab, seismic, forces,
/// clauses and drift report tables.
pub fn concrete_tables(state: &Value, tr: &dyn Fn(&str, Option<&Value>) -> String) -> Vec<Value> {
    let t1 = |k: &str| tr(k, None);
    let mut out: Vec<Value> = Vec::new();
    let c = clean_concrete(state.get("concrete")).or_else(|| clean_concrete(Some(&json!({})))).unwrap_or_else(|| json!({}));
    let cm = c.get("mat").cloned().unwrap_or(json!({}));
    let rc = state.get("rc").cloned().unwrap_or(Value::Null);
    if truthy(rc.get("ok").unwrap_or(&Value::Null)) {
        let rows = vec![
            json!([t1("frame.rc.not-reviewed"), ""]),
            json!([t1("frame.des.code"), "ACI 318-19"]),
            json!([
                t1("frame.rc.materials"),
                format!("f'c {} MPa, fy {} MPa, fyt {} MPa, λ {}", gs(&cm, "fc"), gs(&cm, "fy"), gs(&cm, "fyt"), gs(&cm, "lambda"))
            ]),
            json!([
                t1("frame.rc.assume"),
                tr(
                    "frame.rc.assume-text",
                    Some(&json!({
                        "k": cm.get("k").cloned().unwrap_or(json!(1)),
                        "sway": t1(if cm.get("sway").map(truthy).unwrap_or(true) { "frame.rc.sway" } else { "frame.rc.nonsway" }),
                        "stiff": t1(if cm.get("cracked").map(truthy).unwrap_or(true) { "frame.rc.stiff-cracked" } else { "frame.rc.stiff-gross" })
                    }))
                )
            ]),
            json!([t1("frame.des.not-built"), t1("frame.rc.not-built-text")]),
            json!([
                t1("frame.des.counts"),
                tr(
                    "frame.des.counts-text",
                    Some(&json!({
                        "n": rc.pointer("/counts/checked").cloned().unwrap_or(json!(0)),
                        "partial": rc.pointer("/counts/partial").cloned().unwrap_or(json!(0)),
                        "bad": rc.pointer("/counts/failed").cloned().unwrap_or(json!(0)),
                        "skip": rc.pointer("/counts/notChecked").cloned().unwrap_or(json!(0)),
                        "combos": rc.get("combos").cloned().unwrap_or(json!(0))
                    }))
                )
            ]),
        ];
        out.push(
            json!({ "title": t1("frame.rc.title"), "head": [t1("frame.rep.item"), t1("frame.rep.value")], "numeric": [], "rows": rows }),
        );
        let mut srows: Vec<Value> = Vec::new();
        for m in rc.get("members").and_then(Value::as_array).into_iter().flatten() {
            let status = gs(m, "status");
            let gov = if status == "not-checked" {
                t1(&format!("frame.rc.why.{}", gs(m, "why")))
            } else {
                let check = m.get("check").cloned().unwrap_or(json!({}));
                let mut g = format!("{} · {}", t1(&format!("frame.rc.check.{}", gs(&check, "id"))), gs(&check, "clause"));
                if let Some(p0) = m.get("partial").and_then(Value::as_array).and_then(|a| a.first()) {
                    g.push_str(" · ");
                    g.push_str(&tr("frame.des.partial", Some(&json!({ "why": t1(&format!("frame.rc.why.{}", num_text(p0))) }))));
                }
                g
            };
            let mut set_name = String::new();
            if let Some(setv) = m.get("set").filter(|v| truthy(v)) {
                let set_s = num_text(setv);
                if let Some(sets) = m.get("sets").and_then(Value::as_array) {
                    if let Some(found) = sets.iter().find(|s2| s2.get("set").map(num_text).as_deref() == Some(set_s.as_str())) {
                        set_name = gs(found, "name");
                    }
                }
            }
            srows.push(json!([
                gv(m, "id"),
                gv(m, "ref"),
                gv(m, "section"),
                pc(m.get("util")),
                t1(&format!("frame.des.st.{status}")),
                gov,
                set_name
            ]));
        }
        out.push(json!({
            "title": t1("frame.rc.summary"),
            "head": [t1("frame.rep.member"), t1("frame.rep.part"), t1("frame.rep.section"), t1("frame.des.util"), t1("frame.des.state"), t1("frame.des.governs"), t1("frame.des.set")],
            "numeric": [3], "rows": srows
        }));
        let slender: Vec<&Value> = rc
            .get("members")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|m| {
                let mag = m.get("mag");
                mag.is_some_and(truthy)
                    && (mag.and_then(|x| x.get("y")).is_some_and(truthy) || mag.and_then(|x| x.get("z")).is_some_and(truthy))
            })
            .collect();
        if !slender.is_empty() {
            let mut rows: Vec<Value> = Vec::new();
            for m in &slender {
                let mag = m.get("mag").cloned().unwrap_or(json!({}));
                for ax in ["y", "z"] {
                    let g = mag.get(ax).cloned().unwrap_or(Value::Null);
                    if !truthy(&g) {
                        continue;
                    }
                    let unstable = g.get("unstable").map(truthy).unwrap_or(false);
                    if unstable {
                        rows.push(json!([
                            gv(m, "id"),
                            ax,
                            fmt2(g.get("kLr").and_then(Value::as_f64).unwrap_or(0.0), 1),
                            fmt2(g.get("limit").and_then(Value::as_f64).unwrap_or(0.0), 1),
                            fmt2(g.get("Pc").and_then(Value::as_f64).unwrap_or(0.0) / 1e3, 0),
                            "",
                            "",
                            "",
                            t1("frame.rc.buckles")
                        ]));
                    } else {
                        rows.push(json!([
                            gv(m, "id"),
                            ax,
                            fmt2(g.get("kLr").and_then(Value::as_f64).unwrap_or(0.0), 1),
                            fmt2(g.get("limit").and_then(Value::as_f64).unwrap_or(0.0), 1),
                            fmt2(g.get("Pc").and_then(Value::as_f64).unwrap_or(0.0) / 1e3, 0),
                            fmt2(g.get("Cm").and_then(Value::as_f64).unwrap_or(0.0), 2),
                            fmt2(g.get("delta").and_then(Value::as_f64).unwrap_or(0.0), 3),
                            fmt2(g.get("M2min").and_then(Value::as_f64).unwrap_or(0.0) / 1e6, 1),
                            fmt2(g.get("Mc").and_then(Value::as_f64).unwrap_or(0.0) / 1e6, 1)
                        ]));
                    }
                }
            }
            out.push(json!({
                "title": t1("frame.rc.slender-title"),
                "head": [t1("frame.rep.member"), t1("frame.rc.axis"), "kℓu/r", t1("frame.rc.limit"), "Pc (kN)", "Cm", "δns", "M2,min (kN·m)", "Mc (kN·m)"],
                "numeric": [2, 3, 4, 5, 6, 7, 8], "rows": rows
            }));
        }
        let crows: Vec<Value> = rc.get("clauses").and_then(Value::as_array).into_iter().flatten().map(|x| json!([x])).collect();
        out.push(json!({ "title": t1("frame.des.clauses"), "head": [t1("frame.des.clause")], "numeric": [], "rows": crows }));
    }
    let slab = state.get("slab").cloned().unwrap_or(Value::Null);
    if truthy(slab.get("ok").unwrap_or(&Value::Null)) {
        let mut rows: Vec<Value> = Vec::new();
        for r in slab.get("rows").and_then(Value::as_array).into_iter().flatten() {
            rows.push(json!([
                t1(&format!("frame.slab.l.{}", gs(r, "key"))),
                fmt2(r.get("Mu").and_then(Value::as_f64).unwrap_or(0.0), 1),
                fmt2(r.get("d").and_then(Value::as_f64).unwrap_or(0.0), 0),
                fmt2(r.get("need").and_then(Value::as_f64).unwrap_or(0.0), 0),
                format!("{} ({} @ {})", fmt2(r.get("prov").and_then(Value::as_f64).unwrap_or(0.0), 0), gs(r, "bar"), gs(r, "s")),
                pc(r.get("ratio")),
                format!("{} · {}", gs(r, "plate"), gs(r, "set"))
            ]));
        }
        for cc in slab.get("checks").and_then(Value::as_array).into_iter().flatten() {
            let dem = cc.get("demand").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
            let cap = cc.get("capacity").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0;
            rows.push(json!([
                t1("frame.slab.shear"),
                "",
                fmt2(cc.get("d").and_then(Value::as_f64).unwrap_or(0.0), 0),
                format!("{} kN/m", fmt2(dem, 1)),
                format!("{} kN/m", fmt2(cap, 1)),
                pc(cc.get("ratio")),
                format!("{} · {}", gs(cc, "plate"), gs(cc, "set"))
            ]));
        }
        out.push(json!({
            "title": t1("frame.slab.title"),
            "head": [t1("frame.slab.layer"), "Mu (kN·m/m)", "d (mm)", t1("frame.slab.need"), t1("frame.slab.prov"), t1("frame.des.util"), t1("frame.slab.where")],
            "numeric": [1, 2, 3, 4, 5], "rows": rows
        }));
    }
    let elf = state.get("elf").cloned().unwrap_or(Value::Null);
    if truthy(&elf) {
        let s = c.get("seismic").cloned().unwrap_or(json!({}));
        out.push(json!({
            "title": t1("frame.eq.title"), "head": [t1("frame.rep.item"), t1("frame.rep.value")], "numeric": [],
            "rows": [
                [t1("frame.rc.not-reviewed"), ""],
                [t1("frame.des.code"), "ASCE/SEI 7-22"],
                [t1("frame.eq.params"), format!("SDS {} g, SD1 {} g, S1 {} g, R {}, Ie {}, Cd {}, TL {} s", gs(&s, "SDS"), gs(&s, "SD1"), gs(&s, "S1"), gs(&s, "R"), gs(&s, "Ie"), gs(&s, "Cd"), gs(&s, "TL"))],
                [t1("frame.eq.system"), format!("{} · {}", t1(&format!("frame.eq.sys-{}", gs(&s, "system"))), tr("frame.eq.risk", Some(&json!({ "risk": s.get("risk").cloned().unwrap_or(json!("II")) }))))],
                [t1("frame.eq.period"), tr("frame.eq.period-text", Some(&json!({
                    "Ta": fmt2(elf.get("Ta").and_then(Value::as_f64).unwrap_or(0.0), 3),
                    "T": fmt2(elf.get("T").and_then(Value::as_f64).unwrap_or(0.0), 3),
                    "hn": fmt2(elf.get("hn").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0, 2),
                    "k": fmt2(elf.get("k").and_then(Value::as_f64).unwrap_or(0.0), 2)
                })))],
                [t1("frame.eq.base"), tr("frame.eq.base-text", Some(&json!({
                    "Cs": fmt2(elf.get("Cs").and_then(Value::as_f64).unwrap_or(0.0), 4),
                    "eq": elf.get("csEq").cloned().unwrap_or(Value::Null),
                    "W": fmt2(elf.get("W").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0, 0),
                    "V": fmt2(elf.get("V").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0, 1)
                })))],
                [t1("frame.des.not-built"), t1("frame.eq.not-built-text")]
            ]
        }));
        let mut frows: Vec<Value> = Vec::new();
        for l in elf.get("levels").and_then(Value::as_array).into_iter().flatten() {
            frows.push(json!([
                gv(l, "id"),
                fmt2(l.get("hx").and_then(Value::as_f64).unwrap_or(0.0), 0),
                fmt2(l.get("w").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0, 1),
                fmt2(l.get("Cvx").and_then(Value::as_f64).unwrap_or(0.0), 4),
                fmt2(l.get("Fx").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0, 1),
                fmt2(l.get("Vx").and_then(Value::as_f64).unwrap_or(0.0) / 1000.0, 1)
            ]));
        }
        out.push(json!({
            "title": t1("frame.eq.forces"),
            "head": [t1("frame.eq.floor"), "z (mm)", "w (kN)", "Cvx", "Fx (kN)", "Vx (kN)"],
            "numeric": [1, 2, 3, 4, 5], "rows": frows
        }));
        let mut clauses: Vec<Value> = elf.get("clauses").and_then(Value::as_array).into_iter().flatten().map(|x| json!([x])).collect();
        clauses.push(json!(["ASCE/SEI 7-22 12.8.4.2"]));
        out.push(json!({ "title": t1("frame.des.clauses"), "head": [t1("frame.des.clause")], "numeric": [], "rows": clauses }));
    }
    let drift = state.get("drift").and_then(Value::as_array).cloned().unwrap_or_default();
    if !drift.is_empty() {
        let rows: Vec<Value> = drift
            .iter()
            .map(|d| {
                json!([
                    gv(d, "name"),
                    gv(d, "setName"),
                    fmt2(d.get("h").and_then(Value::as_f64).unwrap_or(0.0), 0),
                    fmt2(d.get("elastic").and_then(Value::as_f64).unwrap_or(0.0), 2),
                    fmt2(d.get("design").and_then(Value::as_f64).unwrap_or(0.0), 2),
                    fmt2(d.get("allowed").and_then(Value::as_f64).unwrap_or(0.0), 1),
                    pc(d.get("ratio"))
                ])
            })
            .collect();
        out.push(json!({
            "title": t1("frame.eq.drift"),
            "head": [t1("frame.eq.floor"), t1("frame.des.set"), "h (mm)", "δxe (mm)", "Cd δxe/Ie (mm)", t1("frame.eq.allowed"), t1("frame.des.util")],
            "numeric": [2, 3, 4, 5, 6], "rows": rows
        }));
    }
    out
}

#[cfg(test)]
mod tables_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn concrete_tables_oracle() {
        // oracle: node on app/frame/frame-concrete.js concreteTables with deterministic tr()
        let state = json!({
            "concrete": { "mat": { "fc": 30, "fy": 420, "fyt": 420, "lambda": 0.75, "k": 0.8, "cracked": true, "sway": true } },
            "rc": {
                "ok": true, "counts": { "checked": 2, "partial": 1, "failed": 0, "notChecked": 0 }, "combos": 3,
                "clauses": ["ACI 318-19 6.6.4.5", "ACI 318-19 22.4.2"],
                "members": [
                    { "id": "e1", "ref": "B1", "section": "s1", "util": 0.4567, "status": "ok", "check": { "id": "flex-pos", "clause": "21.2.2" }, "partial": [], "set": "s1", "sets": [{ "set": "s1", "name": "1.2D+1.6L" }] },
                    { "id": "e2", "ref": "C1", "section": "s2", "util": null, "status": "not-checked", "why": "role-auto", "set": null, "sets": [] },
                    { "id": "e3", "ref": "C2", "section": "s3", "util": 1.234, "status": "fail", "check": { "id": "pm", "clause": "22.4" }, "partial": ["few-bar"], "set": "c1", "sets": [{ "set": "c1", "name": "Combo C" }] },
                    { "id": "e4", "ref": "C3", "section": "s4", "util": 0.9, "status": "ok", "check": { "id": "pm", "clause": "22.4" }, "partial": [], "set": "s2", "sets": [{ "set": "s2", "name": "Set 2" }],
                      "mag": { "y": { "kLr": 45.67, "limit": 40, "Pc": 1234567, "Cm": 0.85, "delta": 1.2345, "M2min": 12345678, "Mc": 23456789 }, "z": { "kLr": 50, "limit": 40, "Pc": 900000, "unstable": true } } }
                ]
            },
            "slab": {
                "ok": true,
                "rows": [{ "key": "top-x", "Mu": 12345678, "d": 120.4, "need": 500, "prov": 600, "bar": "H16", "s": 200, "ratio": 0.8333, "plate": "slab-s1.p1", "set": "1.2D+1.6L" }],
                "checks": [{ "d": 120.4, "demand": 123456, "capacity": 234567, "ratio": 0.526, "plate": "slab-s1.p2", "set": "1.2D+1.6L" }]
            },
            "elf": {
                "Ta": 0.12345, "T": 0.45678, "hn": 12345, "k": 1.234, "Cs": 0.12345, "csEq": "0.1234", "W": 1234567, "V": 123456.7,
                "levels": [{ "id": "L1", "hx": 3000.4, "w": 123456.7, "Cvx": 0.12345, "Fx": 234567.8, "Vx": 345678.9 }],
                "clauses": ["ASCE/SEI 7-22 11.4.5"]
            },
            "drift": [{ "name": "Level 1", "setName": "EX1", "h": 3000, "elastic": 1.2345, "design": 2.34567, "allowed": 30.4, "ratio": 0.078 }]
        });
        let tr = |k: &str, p: Option<&Value>| -> String {
            match p.and_then(Value::as_object) {
                Some(o) => {
                    let mut keys: Vec<&String> = o.keys().collect();
                    keys.sort();
                    let parts: Vec<String> = keys.iter().map(|x| format!("{x}={}", o.get(*x).map(num_text).unwrap_or_default())).collect();
                    format!("{k}|{}", parts.join(","))
                }
                None => k.to_string(),
            }
        };
        let t = concrete_tables(&state, &tr);
        assert_eq!(t.len(), 9);
        assert_eq!(t[0]["title"], json!("frame.rc.title"));
        assert_eq!(t[0]["rows"][2], json!(["frame.rc.materials", "f'c 30 MPa, fy 420 MPa, fyt 420 MPa, λ 0.75"]));
        assert_eq!(
            t[0]["rows"][3],
            json!(["frame.rc.assume", "frame.rc.assume-text|k=0.8,stiff=frame.rc.stiff-cracked,sway=frame.rc.sway"])
        );
        assert_eq!(t[0]["rows"][5], json!(["frame.des.counts", "frame.des.counts-text|bad=0,combos=3,n=2,partial=1,skip=0"]));
        assert_eq!(t[1]["title"], json!("frame.rc.summary"));
        assert_eq!(
            t[1]["rows"][0],
            json!(["e1", "B1", "s1", "45.7 %", "frame.des.st.ok", "frame.rc.check.flex-pos · 21.2.2", "1.2D+1.6L"])
        );
        assert_eq!(t[1]["rows"][1], json!(["e2", "C1", "s2", "", "frame.des.st.not-checked", "frame.rc.why.role-auto", ""]));
        assert_eq!(
            t[1]["rows"][2],
            json!([
                "e3",
                "C2",
                "s3",
                "123.4 %",
                "frame.des.st.fail",
                "frame.rc.check.pm · 22.4 · frame.des.partial|why=frame.rc.why.few-bar",
                "Combo C"
            ])
        );
        assert_eq!(t[2]["title"], json!("frame.rc.slender-title"));
        assert_eq!(t[2]["rows"][0], json!(["e4", "y", "45.7", "40.0", "1235", "0.85", "1.235", "12.3", "23.5"]));
        assert_eq!(t[2]["rows"][1], json!(["e4", "z", "50.0", "40.0", "900", "", "", "", "frame.rc.buckles"]));
        assert_eq!(t[3]["title"], json!("frame.des.clauses"));
        assert_eq!(t[3]["rows"], json!([["ACI 318-19 6.6.4.5"], ["ACI 318-19 22.4.2"]]));
        assert_eq!(t[4]["title"], json!("frame.slab.title"));
        assert_eq!(
            t[4]["rows"][0],
            json!(["frame.slab.l.top-x", "12345678.0", "120", "500", "600 (H16 @ 200)", "83.3 %", "slab-s1.p1 · 1.2D+1.6L"])
        );
        assert_eq!(t[4]["rows"][1], json!(["frame.slab.shear", "", "120", "123.5 kN/m", "234.6 kN/m", "52.6 %", "slab-s1.p2 · 1.2D+1.6L"]));
        assert_eq!(t[5]["title"], json!("frame.eq.title"));
        assert_eq!(t[5]["rows"][2], json!(["frame.eq.params", "SDS 1 g, SD1 0.6 g, S1 0.5 g, R 5, Ie 1, Cd 4.5, TL 8 s"]));
        assert_eq!(t[5]["rows"][3], json!(["frame.eq.system", "frame.eq.sys-concrete-mf · frame.eq.risk|risk=II"]));
        assert_eq!(t[5]["rows"][4], json!(["frame.eq.period", "frame.eq.period-text|T=0.457,Ta=0.123,hn=12.35,k=1.23"]));
        assert_eq!(t[5]["rows"][5], json!(["frame.eq.base", "frame.eq.base-text|Cs=0.1235,V=123.5,W=1235,eq=0.1234"]));
        assert_eq!(t[6]["title"], json!("frame.eq.forces"));
        assert_eq!(t[6]["rows"][0], json!(["L1", "3000", "123.5", "0.1235", "234.6", "345.7"]));
        assert_eq!(t[7]["rows"], json!([["ASCE/SEI 7-22 11.4.5"], ["ASCE/SEI 7-22 12.8.4.2"]]));
        assert_eq!(t[8]["title"], json!("frame.eq.drift"));
        assert_eq!(t[8]["rows"][0], json!(["Level 1", "EX1", "3000", "1.23", "2.35", "30.4", "7.8 %"]));
        // empty input still yields the two RC-less tables? no rc/slab/elf/drift => no tables
        assert_eq!(concrete_tables(&json!({}), &tr).len(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn concrete_settings_helpers() {
        let x = json!({
            "mat": { "fc": 30, "fy": 420, "fyt": 420, "cracked": false }, "seismic": { "SDS": 1.2, "R": 6, "dir": "X" },
            "forms": { "b1": { "b": 300, "h": 600, "cover": 40, "top": { "n": 2, "d": 20 }, "bottom": { "n": 3, "d": 25 }, "tie": { "legs": 2, "d": 10, "s": 150 } }, "bad": { "b": 10, "h": 600 } },
            "floors": [{ "id": "F1", "z": 4000, "w": 100 }, { "id": "F1", "z": 8000 }], "wcases": { "dead": 1.0 }
        });
        let c = clean_concrete(Some(&x)).expect("clean concrete");
        assert_eq!(c["mat"]["fc"].as_f64(), Some(30.0));
        assert_eq!(c["mat"]["cracked"], json!(false));
        assert_eq!(c["seismic"]["SDS"].as_f64(), Some(1.2));
        assert_eq!(c["seismic"]["R"].as_f64(), Some(6.0));
        assert_eq!(c["seismic"]["dir"], json!("X"));
        assert_eq!(c["seismic"]["Tx"], Value::Null);
        assert_eq!(c["forms"].as_object().map_or(0, |o| o.len()), 1);
        let f = &c["forms"]["B1"];
        assert_eq!(f["b"].as_f64(), Some(300.0));
        assert_eq!(f["cover"].as_f64(), Some(40.0));
        assert_eq!(f["top"]["n"].as_f64(), Some(2.0));
        assert_eq!(f["side"]["d"].as_f64(), Some(12.0));
        assert_eq!(f["tie"]["s"].as_f64(), Some(150.0));
        assert_eq!(c["floors"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(c["wcases"]["dead"].as_f64(), Some(1.0));
        assert_eq!(clean_concrete(None), None);
        let empty = clean_concrete(Some(&json!({}))).expect("empty");
        assert_eq!(empty["mat"]["fc"].as_f64(), Some(28.0));
        assert_eq!(empty["seismic"]["dir"], json!("both"));
        let mat = concrete_material(&json!({ "fc": 30.0 }));
        assert!((mat["E"].as_f64().unwrap_or(0.0) - 25742.960202742808).abs() < 1e-6);
        assert_eq!(mat["rho"].as_f64(), Some(2400.0));
        assert_eq!(stiffness_factor(&json!({ "cracked": true }), true), 0.7);
        assert_eq!(stiffness_factor(&json!({ "cracked": false }), true), 1.0);
        let d = diaphragms_of(&[json!({ "id": "F1", "name": "F1", "z": 4000.0 })]);
        assert_eq!(d[0], json!({ "id": "F1", "name": "F1", "z": 4000.0, "tol": 1.0 }));
        let model = json!({
            "nodes": [{ "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 4000, "y": 0, "z": 0 }, { "id": "n3", "x": 0, "y": 0, "z": 4000 }, { "id": "n4", "x": 4000, "y": 0, "z": 4000 }, { "id": "n5", "x": 0, "y": 4000, "z": 4000 }],
            "members": [{ "id": "c1", "i": "n1", "j": "n3" }, { "id": "b1", "i": "n3", "j": "n4" }, { "id": "b2", "i": "n3", "j": "n5" }], "supports": [{ "node": "n1" }]
        });
        let fl = suggest_floors(&model);
        assert_eq!(fl.len(), 1);
        assert_eq!(fl[0], json!({ "id": "F1", "name": "F1", "z": 4000.0, "w": 0.0 }));
        let rc = rc_of(
            Some(&json!({
                "mat": { "fc": 30, "fy": 420, "fyt": 420 },
                "forms": {
                    "B1": { "b": 300, "h": 600, "cover": 40, "top": { "n": 2, "d": 20 }, "bottom": { "n": 3, "d": 25 }, "side": { "n": 2, "d": 12 }, "tie": { "legs": 2, "d": 10, "s": 150 } },
                    "S1": { "b": 400, "h": 400, "cover": 40, "cage": { "ny": 3, "nz": 3, "d": 20 }, "tie": { "legs": 2, "d": 10, "s": 200 }, "role": "column" }
                }
            })),
            &json!({ "sections": [{ "id": "s1", "name": "B1" }, { "id": "s2", "name": "S1" }, { "id": "s3", "name": "OTHER" }] }),
        );
        assert_eq!(rc["code"], json!("aci318"));
        assert_eq!(rc["fc"].as_f64(), Some(30.0));
        assert_eq!(rc["sections"].as_object().map_or(0, |o| o.len()), 2);
        let s1 = &rc["sections"]["s1"];
        assert_eq!(s1["b"].as_f64(), Some(300.0));
        assert_eq!(s1["bars"].as_array().map_or(0, Vec::len), 9);
        assert!((s1["bars"][0]["y"].as_f64().unwrap_or(0.0) + 110.0).abs() < 1e-9);
        assert!((s1["bars"][0]["z"].as_f64().unwrap_or(0.0) - 260.0).abs() < 1e-9);
        assert!((s1["bars"][0]["A"].as_f64().unwrap_or(0.0) - 314.1592653589793).abs() < 1e-9);
        assert!((s1["ties"]["Av"].as_f64().unwrap_or(0.0) - 157.07963267948966).abs() < 1e-9);
        assert_eq!(s1["role"], json!("auto"));
        assert_eq!(rc["sections"]["s2"]["role"], json!("column"));
        assert_eq!(rc["sections"]["s2"]["bars"].as_array().map_or(0, Vec::len), 8);
        let fix = json!([true, true, true, false, false, false]);
        let frame = json!({ "model": {
            "nodes": [{ "id": "na", "x": 0, "y": 0, "z": 0 }, { "id": "nb", "x": 0, "y": 0, "z": 4000 }, { "id": "nc", "x": 4000, "y": 0, "z": 4000 }, { "id": "nd", "x": 0, "y": 4000, "z": 4000 }],
            "supports": [{ "node": "na", "fix": fix }, { "node": "nb", "fix": fix }],
            "diaphragms": [{ "id": "F1", "name": "F1", "z": 4000, "tol": 1, "nodes": ["nb", "nc", "nd"] }]
        } });
        let conc = json!({
            "mat": { "fc": 30 }, "floors": [{ "id": "F1", "name": "F1", "z": 4000, "w": 100 }, { "id": "F2", "name": "F2", "z": 8000, "w": 50 }],
            "seismic": { "SDS": 1, "SD1": 0.6, "S1": 0.5, "R": 5, "Ie": 1, "Cd": 4.5, "TL": 8, "system": "concrete-mf", "risk": "II", "dir": "both" }
        });
        let nm = |dir: &str, sign: i64| format!("E{dir}{}", if sign > 0 { "+" } else { "-" });
        let sc = seismic_cases(&frame, Some(&conc), Some(&nm));
        assert_eq!(sc["ok"], json!(true));
        assert_eq!(sc["elf"]["V"].as_f64(), Some(20000.0));
        assert!((sc["elf"]["T"].as_f64().unwrap_or(0.0) - 0.1623156923088172).abs() < 1e-12);
        assert_eq!(sc["skipped"], json!(["F2"]));
        assert_eq!(sc["cases"].as_array().map_or(0, Vec::len), 4);
        assert_eq!(sc["cases"][0]["id"], json!("EX1"));
        assert_eq!(sc["cases"][0]["name"], json!("EX+"));
        assert_eq!(sc["cases"][0]["gen"], json!("elf"));
        assert_eq!(sc["cases"][0]["loads"][0]["at"], json!([4000.0, 0.0, 4000.0]));
        assert_eq!(sc["cases"][0]["loads"][0]["F"][0].as_f64(), Some(20000.0));
        assert_eq!(sc["cases"][0]["loads"][0]["F"][5].as_f64(), Some(-36000000.0));
        assert_eq!(sc["cases"][1]["loads"][0]["F"][5].as_f64(), Some(-44000000.0));
        assert_eq!(sc["cases"][2]["id"], json!("EY1"));
        assert_eq!(sc["cases"][2]["loads"][0]["F"][1].as_f64(), Some(20000.0));
        let t = |k: &str, v: &Value| format!("{k}|{}", v);
        let rc = json!({ "ok": true, "members": [
            { "id": "m1", "status": "fail", "util": 1.23456, "check": { "id": "rc-flexure", "clause": "ACI 318-19 22.2" }, "partial": [] },
            { "id": "m2", "status": "partial", "util": 0.9, "partial": ["area-mismatch"] },
            { "id": "m3", "status": "ok", "util": 0.5 }
        ] });
        let drift =
            json!([{ "id": "F1", "name": "Floor 1", "set": "EX1", "setName": "EX+", "ratio": 1.2, "design": 12.5, "allowed": 10.0 }]);
        let probs = problems_of(&rc, &drift, None, None, &t);
        assert_eq!(probs.len(), 3);
        assert_eq!(probs[0]["id"], json!("rc.fail:m1"));
        assert_eq!(probs[0]["code"], json!("rc.fail"));
        assert_eq!(probs[0]["severity"], json!("warning"));
        assert_eq!(probs[0]["msg"]["vars"]["util"].as_f64(), Some(123.5));
        assert_eq!(probs[0]["msg"]["vars"]["check"], json!("rc-flexure"));
        assert_eq!(probs[0]["found"]["value"].as_f64(), Some(1.2346));
        assert_eq!(probs[0]["req"]["value"].as_f64(), Some(1.0));
        assert_eq!(probs[0]["source"]["name"], json!("detailcraft.frame"));
        assert_eq!(probs[1]["id"], json!("rc.partial:m2"));
        assert_eq!(probs[1]["msg"]["vars"]["why"], json!("area-mismatch"));
        assert_eq!(probs[2]["id"], json!("drift:EX1:F1"));
        assert_eq!(probs[2]["code"], json!("seismic.drift"));
        assert_eq!(probs[2]["msg"]["vars"]["ratio"].as_f64(), Some(120.0));
        assert_eq!(probs[2]["req"]["value"].as_f64(), Some(10.0));
        assert_eq!(probs[2]["found"]["value"].as_f64(), Some(12.5));
        let fixb = json!([true, true, true, true, true, true]);
        let model = json!({
            "format": "cadcraft-frame", "version": 1,
            "nodes": [{ "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 0, "y": 0, "z": 4000 }],
            "materials": [{ "id": "m1", "E": 200000, "G": 77000, "rho": 7850 }],
            "sections": [{ "id": "s1", "A": 9000, "Iy": 3.2e8, "Iz": 2.1e7, "J": 1.1e6 }],
            "members": [{ "id": "c1", "i": "n1", "j": "n2", "section": "s1", "material": "m1", "roll": 0, "rel": { "i": [false,false,false,false,false,false], "j": [false,false,false,false,false,false] } }],
            "supports": [{ "node": "n1", "fix": fixb }],
            "cases": [{ "id": "c1", "name": "D", "kind": "dead", "selfWeight": 0, "loads": [{ "type": "node", "node": "n2", "F": [0, 0, -10000, 0, 0, 0] }] }], "combos": []
        });
        let fw = floor_weights(&model, &json!([{ "id": "c1", "f": 1.0 }]), &json!([{ "id": "F1", "name": "F1", "z": 4000.0, "w": 0.0 }]));
        assert_eq!(fw["ok"], json!(true));
        assert_eq!(fw["weights"]["F1"].as_f64(), Some(10000.0));
        assert_eq!(fw["total"].as_f64(), Some(10000.0));
        assert_eq!(fw["ground"].as_f64(), Some(0.0));
        let prep = json!({
            "P": [[0,0,0],[0,0,4000],[0,0,8000]], "idx": { "n0": 0, "n1": 1, "n2": 2 },
            "model": { "supports": [{ "node": "n0" }], "nodes": [{ "id": "n0" }, { "id": "n1" }, { "id": "n2" }] },
            "shell": { "floors": [
                { "id": "F1", "name": "F1", "z": 4000, "nodes": [1], "xm": 0, "ym": 0, "k": 0 },
                { "id": "F2", "name": "F2", "z": 8000, "nodes": [2], "xm": 0, "ym": 0, "k": 1 }
            ] }
        });
        let r = json!({ "masters": [0.001, 0.0005, 0.0001, 0.002, -0.0004, -0.0002] });
        let frame = json!({ "model": {
            "diaphragms": [{ "id": "F1", "nodes": ["n1"] }, { "id": "F2", "nodes": ["n2"] }],
            "cases": [{ "id": "EX1", "loads": [
                { "type": "node", "node": "n1", "F": [1000, 0, 0, 0, 0, 0] },
                { "type": "node", "node": "n2", "F": [2000, 0, 0, 0, 0, 0] }
            ] }]
        } });
        let sol = json!({ "ok": true, "prep": prep, "results": { "case:EX1": r } });
        let conc = json!({ "floors": [{ "id": "F1", "z": 4000, "w": 10 }, { "id": "F2", "z": 8000, "w": 20 }], "seismic": { "Cd": 4.5, "Ie": 1, "risk": "II" } });
        let rp = rayleigh_periods(&frame, &sol, Some(&conc));
        assert_eq!(rp["ok"], json!(true));
        assert!((rp["X"]["T"].as_f64().unwrap_or(0.0) - 0.008512473699752485).abs() < 1e-12, "rp={rp}");
        assert_eq!(rp["X"]["floors"][0]["w"].as_f64(), Some(10000.0));
        assert_eq!(rp["X"]["floors"][0]["f"].as_f64(), Some(1000.0));
        assert_eq!(rp["X"]["floors"][1]["delta"].as_f64(), Some(0.000002));
        assert_eq!(rp["Y"], Value::Null);
        let prep2 = json!({
            "P": [[0,0,0],[0,0,4000],[0,0,8000]], "idx": { "n0": 0, "n1": 1, "n2": 2 },
            "model": { "supports": [{ "node": "n0" }], "nodes": [{ "id": "n0" }, { "id": "n1" }, { "id": "n2" }] },
            "shell": { "floors": [
                { "id": "F1", "name": "F1", "z": 4000, "nodes": [1], "xm": 0, "ym": 0, "k": 0 },
                { "id": "F2", "name": "F2", "z": 8000, "nodes": [2], "xm": 0, "ym": 0, "k": 1 }
            ] }
        });
        let rf = json!({ "id": "EX1", "name": "EX+", "masters": [0.001, 0.0005, 0.0001, 0.002, -0.0004, -0.0002] });
        let frame2 = json!({ "model": { "diaphragms": [{ "id": "F1", "nodes": ["n1"] }, { "id": "F2", "nodes": ["n2"] }] } });
        let sol2 = json!({ "ok": true, "prep": prep2, "results": { "case:EX1": rf } });
        let dr = drift_rows(&frame2, &sol2, Some(&json!({ "seismic": { "Cd": 4.5, "Ie": 1, "risk": "II" } })));
        assert_eq!(dr.len(), 2);
        assert_eq!(dr[0]["id"], json!("F1"));
        assert_eq!(dr[0]["h"].as_f64(), Some(4000.0));
        assert_eq!(dr[0]["elastic"].as_f64(), Some(0.001));
        assert_eq!(dr[0]["design"].as_f64(), Some(0.0045000000000000005));
        assert_eq!(dr[0]["allowed"].as_f64(), Some(80.0));
        assert!((dr[0]["ratio"].as_f64().unwrap_or(0.0) - 0.000056250000000000005).abs() < 1e-15);
        assert_eq!(dr[0]["node"], json!("n1"));
        assert_eq!(dr[0]["dir"], json!("X"));
        assert_eq!(dr[0]["set"], json!("EX1"));
        assert_eq!(dr[0]["setName"], json!("EX+"));
        assert_eq!(dr[1]["id"], json!("F2"));
        assert_eq!(dr[1]["node"], json!("n2"));
    }
}
