//! app/fem/bim.js (0.9 SU.1056 library side, frame-to-FEM part): a cleaned `lib/frame` model (members, plates,
//! supports, diaphragms, cases) as a `lib/fem` model — beams with releases, shells with nu = E/2G − 1, held dofs and
//! springs, rigid floors; one load case as nodal/area/gravity loads; area loads by X/Y/Z/normal to q vectors.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::too_many_lines, clippy::cast_possible_truncation)]

use crate::fem_shell::shell_axes;
use crate::frame_model::G_ACC;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Conversion result: the FEM model, node-id → index map and warnings.
#[derive(Clone, Debug)]
pub struct FemConv {
    pub model: Value,
    pub ids: HashMap<String, usize>,
    pub warnings: Vec<Value>,
}

fn f(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(0.0)
}
fn id_of(v: &Value) -> String {
    v.as_str().map(ToString::to_string).unwrap_or_default()
}
fn by_id<'a>(list: Option<&'a Value>, id: &str) -> Option<&'a Value> {
    list.and_then(Value::as_array).into_iter().flatten().find(|m| m.get("id").and_then(Value::as_str) == Some(id))
}
fn arr3(v: Option<&Value>) -> [f64; 3] {
    [
        v.and_then(|q| q.get(0)).and_then(Value::as_f64).unwrap_or(0.0),
        v.and_then(|q| q.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
        v.and_then(|q| q.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
    ]
}

/// `fromFrame(frame)`: members/plates/supports/diaphragms as a `lib/fem` model.
pub fn from_frame(frame: &Value) -> FemConv {
    let nodes_v = frame.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut ids = HashMap::new();
    let mut nodes = Vec::with_capacity(nodes_v.len());
    for (k, n) in nodes_v.iter().enumerate() {
        if let Some(id) = n.get("id").and_then(Value::as_str) {
            ids.insert(id.to_string(), k);
        }
        nodes.push(json!([
            n.get("x").and_then(Value::as_f64).unwrap_or(0.0),
            n.get("y").and_then(Value::as_f64).unwrap_or(0.0),
            n.get("z").and_then(Value::as_f64).unwrap_or(0.0),
        ]));
    }
    let mats = frame.get("materials");
    let secs = frame.get("sections");
    let mut beams = Vec::new();
    for m in frame.get("members").and_then(Value::as_array).into_iter().flatten() {
        let sid = id_of(m.get("section").unwrap_or(&Value::Null));
        let mid = id_of(m.get("material").unwrap_or(&Value::Null));
        let Some(s) = by_id(secs, &sid) else { continue };
        let Some(mt) = by_id(mats, &mid) else { continue };
        let mut beam = Map::new();
        let i = m.get("i").and_then(Value::as_str).and_then(|s| ids.get(s)).copied().unwrap_or(0);
        let j = m.get("j").and_then(Value::as_str).and_then(|s| ids.get(s)).copied().unwrap_or(0);
        beam.insert("i".into(), json!(i));
        beam.insert("j".into(), json!(j));
        beam.insert("E".into(), json!(f(mt.get("E"))));
        beam.insert("G".into(), json!(f(mt.get("G"))));
        beam.insert("A".into(), json!(f(s.get("A"))));
        beam.insert("Iy".into(), json!(f(s.get("Iy"))));
        beam.insert("Iz".into(), json!(f(s.get("Iz"))));
        beam.insert("J".into(), json!(f(s.get("J"))));
        let rho = f(mt.get("rho"));
        beam.insert("rho".into(), json!(if rho != 0.0 { rho } else { 0.0 }));
        beam.insert("roll".into(), json!(f(m.get("roll"))));
        if let Some(id) = m.get("id").and_then(Value::as_str) {
            beam.insert("id".into(), json!(id));
        }
        if let Some(rel) = m.get("rel").filter(|v| !v.is_null()) {
            let bi: Vec<bool> =
                rel.get("i").and_then(Value::as_array).into_iter().flatten().map(|v| v.as_bool().unwrap_or(false)).collect();
            let bj: Vec<bool> =
                rel.get("j").and_then(Value::as_array).into_iter().flatten().map(|v| v.as_bool().unwrap_or(false)).collect();
            if bi.iter().any(|&v| v) || bj.iter().any(|&v| v) {
                beam.insert("rel".into(), json!({ "i": bi, "j": bj }));
            }
        }
        beams.push(Value::Object(beam));
    }
    let mut shells = Vec::new();
    for p in frame.get("plates").and_then(Value::as_array).into_iter().flatten() {
        let mid = id_of(p.get("material").unwrap_or(&Value::Null));
        let Some(mt) = by_id(mats, &mid) else { continue };
        let e = f(mt.get("E"));
        let g = f(mt.get("G"));
        let nu = e / (2.0 * g) - 1.0;
        let ns: Vec<usize> = p
            .get("nodes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .map(|q| q.as_str().and_then(|s| ids.get(s)).copied().unwrap_or(0))
            .collect();
        let rho = f(mt.get("rho"));
        let mut sh = Map::new();
        sh.insert("n".into(), json!(ns));
        sh.insert("E".into(), json!(e));
        sh.insert("nu".into(), json!(nu));
        sh.insert("t".into(), json!(f(p.get("t"))));
        sh.insert("rho".into(), json!(if rho != 0.0 { rho } else { 0.0 }));
        sh.insert("bending".into(), json!("mitc4"));
        if let Some(id) = p.get("id").and_then(Value::as_str) {
            sh.insert("id".into(), json!(id));
        }
        shells.push(Value::Object(sh));
    }
    let diaphragms: Vec<Value> = frame
        .get("diaphragms")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|d| {
            let ns: Vec<usize> = d
                .get("nodes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|n| n.as_str().and_then(|s| ids.get(s)).copied())
                .collect();
            let mut m = Map::new();
            if let Some(id) = d.get("id") {
                m.insert("id".into(), id.clone());
            }
            m.insert("nodes".into(), json!(ns));
            Value::Object(m)
        })
        .collect();
    let mut fix = Vec::new();
    let mut springs = Vec::new();
    for s in frame.get("supports").and_then(Value::as_array).into_iter().flatten() {
        let node = s.get("node").and_then(Value::as_str).and_then(|id| ids.get(id)).copied().unwrap_or(0);
        let fixv: Vec<bool> = s.get("fix").and_then(Value::as_array).into_iter().flatten().map(|v| v.as_bool().unwrap_or(false)).collect();
        let dofs: Vec<usize> = (0..fixv.len()).filter(|&d| fixv[d]).collect();
        if !dofs.is_empty() {
            fix.push(json!({ "node": node, "dofs": dofs }));
        }
        if let Some(kv) = s.get("k").and_then(Value::as_array) {
            for (d, k) in kv.iter().enumerate() {
                let kval = k.as_f64().unwrap_or(0.0);
                if kval > 0.0 && !fixv.get(d).copied().unwrap_or(false) {
                    springs.push(json!({ "node": node, "dof": d, "k": kval }));
                }
            }
        }
    }
    let mut model = Map::new();
    model.insert("nodes".into(), json!(nodes));
    model.insert("beams".into(), json!(beams));
    model.insert("shells".into(), json!(shells));
    model.insert("fix".into(), json!(fix));
    model.insert("springs".into(), json!(springs));
    if !diaphragms.is_empty() {
        model.insert("diaphragms".into(), json!(diaphragms));
    }
    FemConv { model: Value::Object(model), ids, warnings: Vec::new() }
}

/// `frameLoads(frame, ids, caseId)`: one load case as FEM loads, with warnings for unsupported loads.
pub fn frame_loads(frame: &Value, ids: &HashMap<String, usize>, case_id: &str) -> Value {
    let empty_loads = json!({ "nodal": [], "area": [] });
    let Some(c) =
        frame.get("cases").and_then(Value::as_array).into_iter().flatten().find(|q| q.get("id").and_then(Value::as_str) == Some(case_id))
    else {
        return json!({ "loads": empty_loads, "warnings": [{ "code": "no-case", "id": case_id }] });
    };
    let mut nodal = Vec::new();
    let mut area = Vec::new();
    let mut warnings = Vec::new();
    let plates: Vec<&Value> = frame.get("plates").and_then(Value::as_array).into_iter().flatten().collect();
    for l in c.get("loads").and_then(Value::as_array).into_iter().flatten() {
        match l.get("type").and_then(Value::as_str).unwrap_or("") {
            "node" => {
                let node = l.get("node").and_then(Value::as_str).and_then(|s| ids.get(s)).copied().unwrap_or(0);
                let fv = l.get("F").cloned().unwrap_or_else(|| json!([0.0, 0.0, 0.0, 0.0, 0.0, 0.0]));
                nodal.push(json!({ "node": node, "F": fv }));
            }
            "area" => {
                let pid = l.get("plate").and_then(Value::as_str).unwrap_or("");
                let Some(k) = plates.iter().position(|p| p.get("id").and_then(Value::as_str) == Some(pid)) else { continue };
                area.push(json!({ "shell": k, "dir": l.get("dir").cloned().unwrap_or(Value::Null), "p": f(l.get("p")) }));
            }
            _ => warnings.push(json!({ "code": "member-loads" })),
        }
    }
    let mut loads = Map::new();
    loads.insert("nodal".into(), json!(nodal));
    loads.insert("area".into(), json!(area));
    let sw = f(c.get("selfWeight"));
    if sw != 0.0 {
        loads.insert("gravity".into(), json!([0.0, 0.0, -G_ACC * sw]));
    }
    json!({ "loads": Value::Object(loads), "warnings": warnings })
}

/// Area loads of the frame model ('X' 'Y' 'Z' or the plate's normal 'n') as global force-per-area vectors.
pub fn resolve_area_loads(fem: &Value, loads: &Value) -> Value {
    let mut out = loads.as_object().cloned().unwrap_or_default();
    let mut areas = Vec::new();
    for l in loads.get("area").and_then(Value::as_array).into_iter().flatten() {
        if let Some(q) = l.get("q").filter(|v| !v.is_null() && **v != Value::Bool(false)) {
            let mut m = l.as_object().cloned().unwrap_or_default();
            m.insert("q".into(), q.clone());
            areas.push(Value::Object(m));
            continue;
        }
        let si = l.get("shell").and_then(Value::as_u64).unwrap_or(0) as usize;
        let p = f(l.get("p"));
        let q = if l.get("dir").and_then(Value::as_str) == Some("n") {
            let mut pts = [[0.0f64; 3]; 4];
            if let Some(s) = fem.get("shells").and_then(Value::as_array).and_then(|a| a.get(si)) {
                let ns: Vec<usize> =
                    s.get("n").and_then(Value::as_array).into_iter().flatten().map(|v| v.as_u64().unwrap_or(0) as usize).collect();
                let nodes = fem.get("nodes").and_then(Value::as_array);
                for (a, &n) in ns.iter().enumerate().take(4) {
                    let v = nodes.and_then(|q| q.get(n)).cloned().unwrap_or(Value::Null);
                    pts[a] = arr3(Some(&v));
                }
            }
            let ax = shell_axes(&pts);
            [ax.ez[0] * p, ax.ez[1] * p, ax.ez[2] * p]
        } else {
            let d = l.get("dir").and_then(Value::as_str).unwrap_or("");
            [if d == "X" { p } else { 0.0 }, if d == "Y" { p } else { 0.0 }, if d == "Z" { p } else { 0.0 }]
        };
        areas.push(json!({ "shell": l.get("shell").cloned().unwrap_or(json!(si)), "q": q }));
    }
    out.insert("area".into(), json!(areas));
    Value::Object(out)
}

/// `slabsAndWalls(raw, elements, opts)` (bim.js): mesh slabs/walls into the raw frame (`addPlates`), clean the frame and
/// convert it to a FEM model.
pub fn slabs_and_walls(raw: &Value, elements: &Value, opts: &Value) -> Result<Value, Value> {
    let mut r = raw.clone();
    let made = crate::plate_bim::add_plates(&mut r, elements, opts);
    let clean = crate::frame_model::clean_frame(&r)?;
    let frame = clean.get("model").cloned().unwrap_or(clean);
    let conv = from_frame(&frame);
    let mut ids = Map::new();
    for (k, v) in &conv.ids {
        ids.insert(k.clone(), json!(v));
    }
    Ok(json!({
        "frame": frame, "fem": conv.model, "ids": Value::Object(ids),
        "warnings": conv.warnings, "skipped": made["skipped"], "quality": made["quality"]
    }))
}
