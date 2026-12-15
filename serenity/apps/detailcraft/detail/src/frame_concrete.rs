//! frame-concrete.js (0.8 SU.1056): concrete settings, material/stiffness, diaphragms and suggestFloors.
//! rcOf/seismicCases/rayleighPeriods/floorWeights/drift rows follow once rc-design and plate-solve are in.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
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
        Some(Value::Null) | None => Some(0.0),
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
    }
}
