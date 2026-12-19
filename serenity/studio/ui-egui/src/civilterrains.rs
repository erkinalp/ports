//! Proposed terrains built from feature lines (`terrains.js`, 0.12 SU.2115) as the `civil.terrain` command:
//!
//! `civil.terrain` {name: JSON `{set?: terrain, remove?: id, build?: id, list?: true}`} → saves or removes a terrain from
//! feature lines and survey points (one undo step each), builds its own surface and reports its figures, or lists the
//! terrains. The terrain's grading into the proposed surface awaits the terrain grading item.

use cc_civil::js::{arr, num_to_string};
use cc_civil::terrains as tn;
use serde_json::{Map, Value};

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.terrain: {e}"))
}

/// `civil.terrain`.
pub fn terrain_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(set) = v.get("set") {
        let Some(mut c) = tn::clean_terrain(Some(set)) else {
            return Err("civil.terrain: set = a terrain {name, features, points, boundary, holes}".into());
        };
        let existing = arr(cv.project.state.get("terrains")).to_vec();
        let id_ok = c.get("id").and_then(Value::as_str).is_some_and(|s| !s.is_empty());
        let dup =
            c.get("id").and_then(Value::as_str).is_some_and(|id| existing.iter().any(|x| x.get("id").and_then(Value::as_str) == Some(id)));
        if !id_ok || dup {
            let nid = cv.project.next_id("tn");
            if let Some(o) = c.as_object_mut() {
                o.insert("id".into(), Value::String(nid));
            }
        }
        let j = c.clone();
        let id = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        cv.project.change("Change a terrain", &mut |s: &mut Value| {
            if !s.get("terrains").is_some_and(Value::is_array)
                && let Some(o) = s.as_object_mut()
            {
                o.insert("terrains".into(), Value::Array(Vec::new()));
            }
            if let Some(a) = s.get_mut("terrains").and_then(Value::as_array_mut) {
                let mut found = false;
                for x in a.iter_mut() {
                    if x.get("id").and_then(Value::as_str) == Some(id.as_str()) {
                        *x = j.clone();
                        found = true;
                    }
                }
                if !found {
                    a.push(j.clone());
                }
            }
        });
        cv.message =
            format!("terrain {id} saved: {} feature line(s), {} point(s)", arr(c.get("features")).len(), arr(c.get("points")).len());
        return Ok(());
    }
    if let Some(rm) = v.get("remove").and_then(Value::as_str) {
        if !arr(cv.project.state.get("terrains")).iter().any(|x| x.get("id").and_then(Value::as_str) == Some(rm)) {
            return Err(format!("civil.terrain: no terrain {rm}"));
        }
        let rm = rm.to_string();
        cv.project.change("Remove a terrain", &mut |s: &mut Value| {
            if let Some(a) = s.get_mut("terrains").and_then(Value::as_array_mut) {
                a.retain(|x| x.get("id").and_then(Value::as_str) != Some(rm.as_str()));
            }
        });
        cv.message = format!("terrain {rm} removed");
        return Ok(());
    }
    if let Some(b) = v.get("build") {
        let id = b.as_str().unwrap_or("");
        let list: Vec<Value> = arr(cv.project.state.get("terrains"))
            .iter()
            .filter(|x| id.is_empty() || x.get("id").and_then(Value::as_str) == Some(id))
            .cloned()
            .collect();
        if list.is_empty() {
            return Err(format!("civil.terrain: no terrain {id}"));
        }
        let mut msgs: Vec<String> = Vec::new();
        let mut report: Vec<String> = Vec::new();
        for terrain in &list {
            let built = cv.project.terrain_built(terrain);
            let nm = terrain.get("name").and_then(Value::as_str).unwrap_or("");
            let tid = terrain.get("id").and_then(Value::as_str).unwrap_or("");
            if let Some(s) = built.surface.as_ref() {
                let st = s.stats();
                msgs.push(format!("{tid} {nm}: {} triangles, area {} · {} points", st.triangles, num_to_string(st.area2d), st.points));
            } else {
                msgs.push(format!("{tid} {nm}: no surface ({})", built.problems.join("; ")));
            }
            report.extend(built.problems.clone());
            report.extend(built.notes.clone());
        }
        cv.message = msgs.join(" | ");
        cv.report = report;
        return Ok(());
    }
    let list = arr(cv.project.state.get("terrains")).to_vec();
    if list.is_empty() {
        cv.message = "no terrains".to_string();
        return Ok(());
    }
    cv.message = list
        .iter()
        .map(|x| {
            format!(
                "{} {} ({} features, {} points{})",
                x.get("id").and_then(Value::as_str).unwrap_or(""),
                x.get("name").and_then(Value::as_str).unwrap_or(""),
                arr(x.get("features")).len(),
                arr(x.get("points")).len(),
                if x.get("on") == Some(&Value::Bool(false)) { ", off" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join(" | ");
    Ok(())
}
