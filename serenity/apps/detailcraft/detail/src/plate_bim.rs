//! app/frame/plate-bim.js (0.8 SU.1056 step 2 / 0.9 SU.1056): slabs and walls of a building model as plates in the
//! frame model — concrete material default (E = 4700 √f'c, G = E/2.4, 2400 kg/m³), meshing through `plate-mesh.js`
//! with all-or-nothing rollback and unique plate ids, reference tagging, quality/warnings, and floor-load cases.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop
)]

use crate::plate_mesh::{MESH_LIMIT, slab_plates, wall_plates};
use serde_json::{Map, Value, json};
use std::collections::HashSet;

fn fam(v: &Value) -> String {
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
        _ => String::new(),
    }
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
/// `addPlates(raw, { slabs, walls }, { fc, size, material })`.
pub fn add_plates(raw: &mut Value, elements: &Value, opts: &Value) -> Value {
    if raw.get("materials").and_then(Value::as_array).is_none() {
        if let Some(o) = raw.as_object_mut() {
            o.insert("materials".into(), json!([]));
        }
    }
    if raw.get("nodes").and_then(Value::as_array).is_none() {
        if let Some(o) = raw.as_object_mut() {
            o.insert("nodes".into(), json!([]));
        }
    }
    if raw.get("plates").and_then(Value::as_array).is_none() {
        if let Some(o) = raw.as_object_mut() {
            o.insert("plates".into(), json!([]));
        }
    }
    let fc = opts.get("fc").and_then(Value::as_f64).unwrap_or(28.0);
    let size_opt = opts.get("size").and_then(Value::as_f64).unwrap_or(0.0);
    let material = opts.get("material").and_then(Value::as_str).map(ToString::to_string);
    let existing_ids: Vec<String> = raw
        .get("materials")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|m| m.get("id").and_then(Value::as_str).map(ToString::to_string))
        .collect();
    let mat = match &material {
        Some(m) if existing_ids.contains(m) => m.clone(),
        _ => {
            let e = 4700.0 * fc.sqrt();
            let id = format!("concrete-{}", fam(&json!(fc)));
            if !existing_ids.contains(&id) {
                if let Some(arr) = raw.get_mut("materials").and_then(Value::as_array_mut) {
                    arr.push(json!({
                        "id": id, "name": format!("f'c {} MPa", fam(&json!(fc))),
                        "E": e, "G": e / 2.4, "rho": 2400
                    }));
                }
            }
            id
        }
    };
    let mut skipped: Vec<Value> = Vec::new();
    let mut warnings: Vec<Value> = Vec::new();
    let mut added = 0usize;
    let mut nodes = 0usize;
    let mut worst: Option<Value> = None;
    let mut seen: HashSet<String> = HashSet::new();
    let mut uid = |prefix: &str, id: &str| -> String {
        let mut k = format!("{prefix}{id}");
        while seen.contains(&k) {
            k.push('_');
        }
        seen.insert(k.clone());
        k
    };
    let from_for = |rv: &Value| -> Option<Value> {
        if !truthy(rv) {
            return None;
        }
        let app = rv.get("app").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("bimcraft");
        let rref = match rv.get("ref") {
            Some(x) if truthy(x) => fam(x),
            _ => fam(rv),
        };
        let short: String = rref.chars().take(60).collect();
        Some(json!({ "app": app, "ref": short }))
    };
    let take_result = |raw: &mut Value,
                       id: &str,
                       from: Option<Value>,
                       r: Result<Value, Value>,
                       skipped: &mut Vec<Value>,
                       warnings: &mut Vec<Value>,
                       added: &mut usize,
                       nodes: &mut usize,
                       worst: &mut Option<Value>,
                       n0: usize,
                       p0: usize| {
        match r {
            Err(e) => {
                if let Some(a) = raw.get_mut("nodes").and_then(Value::as_array_mut) {
                    a.truncate(n0);
                }
                if let Some(a) = raw.get_mut("plates").and_then(Value::as_array_mut) {
                    a.truncate(p0);
                }
                skipped.push(json!({ "id": id, "why": e.get("code").and_then(Value::as_str).unwrap_or("mesh-outline") }));
            }
            Ok(rv) => {
                let made = raw.get("plates").and_then(Value::as_array).map_or(0, Vec::len).saturating_sub(p0);
                if made + *added > MESH_LIMIT {
                    if let Some(a) = raw.get_mut("nodes").and_then(Value::as_array_mut) {
                        a.truncate(n0);
                    }
                    if let Some(a) = raw.get_mut("plates").and_then(Value::as_array_mut) {
                        a.truncate(p0);
                    }
                    skipped.push(json!({ "id": id, "why": "too-many" }));
                    return;
                }
                if let Some(fromv) = &from {
                    if let Some(pls) = raw.get_mut("plates").and_then(Value::as_array_mut) {
                        for p in pls.iter_mut().skip(p0) {
                            if let Some(o) = p.as_object_mut() {
                                o.insert("from".into(), fromv.clone());
                            }
                        }
                    }
                }
                *added += made;
                *nodes += rv.get("nodes").and_then(Value::as_u64).unwrap_or(0) as usize;
                for w in rv.get("warnings").and_then(Value::as_array).into_iter().flatten() {
                    match w {
                        Value::String(s) => warnings.push(json!({ "id": id, "code": s })),
                        Value::Object(o) => {
                            let mut m = Map::new();
                            m.insert("id".into(), json!(id));
                            for (k, v) in o {
                                m.insert(k.clone(), v.clone());
                            }
                            warnings.push(Value::Object(m));
                        }
                        other => warnings.push(other.clone()),
                    }
                }
                if let Some(qual) = rv.get("quality").filter(|q| !q.is_null()) {
                    let qw = qual.get("worst").and_then(Value::as_f64).unwrap_or(0.0);
                    let ww = worst.as_ref().and_then(|q| q.get("worst")).and_then(Value::as_f64).unwrap_or(0.0);
                    if worst.is_none() || qw > ww {
                        *worst = Some(qual.clone());
                    }
                }
            }
        }
    };
    let slabs = elements.get("slabs").and_then(Value::as_array).cloned().unwrap_or_default();
    for s in &slabs {
        let sid = fam(s.get("id").unwrap_or(&Value::Null));
        let id = uid("slab-", &sid);
        let rv = match s.get("ref") {
            Some(x) if !x.is_null() => x.clone(),
            _ => s.get("id").cloned().unwrap_or(Value::Null),
        };
        let fromv = from_for(&rv);
        let mut o = Map::new();
        o.insert("id".into(), json!(id));
        o.insert("outline".into(), s.get("outline").cloned().unwrap_or(Value::Null));
        o.insert("holes".into(), s.get("holes").cloned().unwrap_or_else(|| json!([])));
        if let Some(z) = s.get("z") {
            o.insert("z".into(), z.clone());
        }
        if let Some(t) = s.get("t") {
            o.insert("t".into(), t.clone());
        }
        o.insert("material".into(), json!(mat));
        let sz = if size_opt != 0.0 { size_opt } else { s.get("size").and_then(Value::as_f64).unwrap_or(0.0) };
        o.insert("size".into(), json!(sz));
        o.insert("points".into(), s.get("points").cloned().unwrap_or_else(|| json!([])));
        let n0 = raw.get("nodes").and_then(Value::as_array).map_or(0, Vec::len);
        let p0 = raw.get("plates").and_then(Value::as_array).map_or(0, Vec::len);
        let r = slab_plates(raw, &Value::Object(o));
        take_result(raw, &id, fromv, r, &mut skipped, &mut warnings, &mut added, &mut nodes, &mut worst, n0, p0);
    }
    let walls = elements.get("walls").and_then(Value::as_array).cloned().unwrap_or_default();
    for w in &walls {
        let wid = fam(w.get("id").unwrap_or(&Value::Null));
        let id = uid("wall-", &wid);
        let rv = match w.get("ref") {
            Some(x) if !x.is_null() => x.clone(),
            _ => w.get("id").cloned().unwrap_or(Value::Null),
        };
        let fromv = from_for(&rv);
        let mut o = Map::new();
        o.insert("id".into(), json!(id));
        for k in ["from", "to", "z0", "z1", "t"] {
            if let Some(v) = w.get(k) {
                o.insert(k.to_string(), v.clone());
            }
        }
        o.insert("material".into(), json!(mat));
        let sz = if size_opt != 0.0 { size_opt } else { w.get("size").and_then(Value::as_f64).unwrap_or(0.0) };
        o.insert("size".into(), json!(sz));
        o.insert("openings".into(), w.get("openings").cloned().unwrap_or_else(|| json!([])));
        o.insert("points".into(), w.get("points").cloned().unwrap_or_else(|| json!([])));
        let n0 = raw.get("nodes").and_then(Value::as_array).map_or(0, Vec::len);
        let p0 = raw.get("plates").and_then(Value::as_array).map_or(0, Vec::len);
        let r = wall_plates(raw, &Value::Object(o));
        take_result(raw, &id, fromv, r, &mut skipped, &mut warnings, &mut added, &mut nodes, &mut worst, n0, p0);
    }
    json!({
        "plates": added, "nodes": nodes, "skipped": skipped, "warnings": warnings,
        "quality": worst.unwrap_or(Value::Null), "material": mat
    })
}

/// `floorLoadCases(raw, cases)`: floor pressures become area loads on every `slab-*` plate; returns plates loaded.
pub fn floor_load_cases(raw: &mut Value, cases: &Value) -> usize {
    let slabs: Vec<String> = raw
        .get("plates")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| p.get("id").and_then(Value::as_str).filter(|id| id.starts_with("slab-")).map(ToString::to_string))
        .collect();
    let mut n = 0usize;
    let cases_arr = cases.as_array().cloned().unwrap_or_default();
    for (k, c) in cases_arr.iter().enumerate() {
        let Some(target) = raw.get_mut("cases").and_then(Value::as_array_mut).and_then(|a| a.get_mut(k)) else { continue };
        if target.get("id") != c.get("id") {
            continue;
        }
        let floor_loads: Vec<Value> = c
            .get("loads")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|l| {
                l.get("type").and_then(Value::as_str) == Some("floor") && l.get("p").and_then(Value::as_f64).is_some_and(f64::is_finite)
            })
            .map(|l| l.get("p").cloned().unwrap_or(Value::Null))
            .collect();
        if floor_loads.is_empty() {
            continue;
        }
        if let Some(o) = target.as_object_mut() {
            if !o.get("loads").is_some_and(Value::is_array) {
                o.insert("loads".into(), json!([]));
            }
            if let Some(loads) = o.get_mut("loads").and_then(Value::as_array_mut) {
                for p in &floor_loads {
                    for sid in &slabs {
                        loads.push(json!({ "type": "area", "plate": sid, "dir": "Z", "p": p }));
                    }
                }
            }
        }
        n = slabs.len();
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fem_bim::{from_frame, slabs_and_walls};
    use serde_json::json;

    fn rel(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t * b.abs().max(1.0), "{a} vs {b}");
    }

    #[test]
    fn plate_bim_oracle() {
        // oracle: node on app/frame/plate-bim.js + app/fem/bim.js
        let mut raw = json!({
            "format": "cadcraft-frame", "version": 1, "name": "t",
            "nodes": [
                { "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 4000, "y": 0, "z": 0 },
                { "id": "n3", "x": 4000, "y": 3000, "z": 0 }, { "id": "n4", "x": 0, "y": 3000, "z": 0 }
            ],
            "materials": [{ "id": "steel", "name": "steel", "E": 200000, "G": 77000, "rho": 7850 }],
            "sections": [], "members": [],
            "supports": [{ "node": "n1", "fix": [true, true, true, true, true, true] }],
            "plates": [], "cases": [{ "id": "c1", "name": "C1", "kind": "dead", "loads": [] }], "combos": []
        });
        let elements = json!({
            "slabs": [{ "id": "s1", "outline": [[0,0],[4000,0],[4000,3000],[0,3000]], "z": 0, "t": 150, "size": 2000 }],
            "walls": [{ "id": "w1", "from": [0, 3000], "to": [4000, 3000], "z0": 0, "z1": 1500, "t": 200, "size": 2000 }]
        });
        let add = add_plates(&mut raw, &elements, &json!({ "fc": 28, "size": 2000 }));
        assert_eq!(add["plates"], json!(6));
        assert_eq!(add["nodes"], json!(8));
        assert_eq!(add["skipped"], json!([]));
        assert_eq!(add["warnings"], json!([]));
        assert_eq!(add["material"], json!("concrete-28"));
        rel(add["quality"]["maxAspect"].as_f64().unwrap_or(0.0), 1.3333333333333333, 1e-12);
        rel(add["quality"]["minAngle"].as_f64().unwrap_or(0.0), 90.0, 1e-9);
        let mats = raw["materials"].as_array().cloned().unwrap_or_default();
        assert_eq!(mats.len(), 2);
        assert_eq!(mats[1]["id"], json!("concrete-28"));
        assert_eq!(mats[1]["name"], json!("f'c 28 MPa"));
        rel(mats[1]["E"].as_f64().unwrap_or(0.0), 24870.062324007155, 1e-12);
        rel(mats[1]["G"].as_f64().unwrap_or(0.0), 10362.525968336315, 1e-12);
        assert_eq!(mats[1]["rho"], json!(2400));
        let pls = raw["plates"].as_array().cloned().unwrap_or_default();
        assert_eq!(pls.len(), 6);
        assert_eq!(pls[0]["id"], json!("slab-s1.p1"));
        assert_eq!(pls[0]["from"], json!({ "app": "bimcraft", "ref": "s1" }));
        assert_eq!(pls[0]["t"], json!(150));
        assert_eq!(pls[0]["material"], json!("concrete-28"));
        assert_eq!(pls[4]["id"], json!("wall-w1.p1"));
        assert_eq!(pls[4]["t"], json!(200));
        assert_eq!(pls[4]["from"], json!({ "app": "bimcraft", "ref": "w1" }));
        let ids: Vec<String> = raw["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n.get("id").and_then(Value::as_str).map(ToString::to_string))
            .collect();
        assert_eq!(ids.len(), 12);
        assert_eq!(&ids[4..9], &["slab-s1.1", "slab-s1.2", "slab-s1.3", "slab-s1.4", "slab-s1.5"]);
        assert_eq!(&ids[9..12], &["wall-w1.1", "wall-w1.2", "wall-w1.3"]);
        // floor load cases
        let n = floor_load_cases(&mut raw, &json!([{ "id": "c1", "loads": [{ "type": "floor", "p": -0.005 }] }]));
        assert_eq!(n, 4);
        let loads = raw["cases"][0]["loads"].as_array().cloned().unwrap_or_default();
        assert_eq!(loads.len(), 4);
        assert_eq!(loads[0], json!({ "type": "area", "plate": "slab-s1.p1", "dir": "Z", "p": -0.005 }));
        // skipping a self-crossing outline (all or nothing)
        let mut raw2 = json!({
            "format": "cadcraft-frame", "version": 1, "nodes": [], "materials": [], "sections": [],
            "members": [], "supports": [], "plates": [], "cases": [], "combos": []
        });
        let add2 = add_plates(
            &mut raw2,
            &json!({ "slabs": [{ "id": "bad", "outline": [[0,0],[1000,1000],[1000,0],[0,1000]], "z": 0, "t": 150, "size": 500 }], "walls": [] }),
            &json!({ "fc": 30, "size": 500 }),
        );
        assert_eq!(add2["plates"], json!(0));
        assert_eq!(add2["nodes"], json!(0));
        assert_eq!(add2["skipped"], json!([{ "id": "slab-bad", "why": "mesh-outline" }]));
        assert_eq!(add2["material"], json!("concrete-30"));
        assert_eq!(raw2["nodes"].as_array().map_or(0, Vec::len), 0);
        assert_eq!(raw2["plates"].as_array().map_or(0, Vec::len), 0);
        // slabsAndWalls: mesh, cleanFrame, fromFrame
        let raw3 = json!({
            "format": "cadcraft-frame", "version": 1, "name": "t2",
            "nodes": [
                { "id": "n1", "x": 0, "y": 0, "z": 0 }, { "id": "n2", "x": 4000, "y": 0, "z": 0 },
                { "id": "n3", "x": 4000, "y": 3000, "z": 0 }, { "id": "n4", "x": 0, "y": 3000, "z": 0 }
            ],
            "materials": [], "sections": [], "members": [],
            "supports": [{ "node": "n1", "fix": [true, true, true, true, true, true] }],
            "plates": [], "cases": [], "combos": []
        });
        let sw = slabs_and_walls(
            &raw3,
            &json!({ "slabs": [{ "id": "s1", "outline": [[0,0],[4000,0],[4000,3000],[0,3000]], "z": 0, "t": 150 }], "walls": [] }),
            &json!({ "size": 2000 }),
        )
        .expect("slabsAndWalls");
        assert_eq!(sw["fem"]["shells"].as_array().map_or(0, Vec::len), 4);
        assert_eq!(sw["frame"]["plates"].as_array().map_or(0, Vec::len), 4);
        assert_eq!(sw["fem"]["nodes"].as_array().map_or(0, Vec::len), 9);
        assert_eq!(sw["skipped"], json!([]));
        assert_eq!(sw["warnings"], json!([]));
        rel(sw["quality"]["maxAspect"].as_f64().unwrap_or(0.0), 1.3333333333333333, 1e-12);
        let shell = &sw["fem"]["shells"][0];
        assert_eq!(shell["n"], json!([0, 4, 5, 6]));
        rel(shell["E"].as_f64().unwrap_or(0.0), 24870.062324007155, 1e-12);
        rel(shell["nu"].as_f64().unwrap_or(0.0), 0.19999999999999996, 1e-12);
        assert_eq!(shell["t"], json!(150.0));
        assert_eq!(shell["rho"], json!(2400.0));
        assert_eq!(shell["bending"], json!("mitc4"));
        assert_eq!(shell["id"], json!("slab-s1.p1"));
        assert_eq!(sw["frame"]["materials"][0]["id"], json!("concrete-28"));
        let _ = from_frame(&sw["frame"]);
    }
}
