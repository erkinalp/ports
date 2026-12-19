//! Feature groups (`feature-groups.js`, 0.13 FX.777) as the `civil.featuregroup` command:
//!
//! `civil.featuregroup` {name: JSON `{set?: group, remove?: id, build?: id, list?: true}`} → saves or removes a group of
//! feature lines and survey points (one undo step each), builds its own surface and reports its figures, or lists the
//! groups. A group grades as one object and can be held by a terrain (kind `group`).

use cc_civil::feature_groups as fg;
use cc_civil::js::arr;
use serde_json::{Map, Value};

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.featuregroup: {e}"))
}

/// `civil.featuregroup`.
pub fn featuregroup_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(set) = v.get("set") {
        let Some(mut c) = fg::clean_group(Some(set)) else {
            return Err("civil.featuregroup: set = a group {name, members: [{kind, id}], boundary?}".into());
        };
        let existing = arr(cv.project.state.get("featureGroups")).to_vec();
        let id_ok = c.get("id").and_then(Value::as_str).is_some_and(|s| !s.is_empty());
        let dup =
            c.get("id").and_then(Value::as_str).is_some_and(|id| existing.iter().any(|x| x.get("id").and_then(Value::as_str) == Some(id)));
        if !id_ok || dup {
            let nid = cv.project.next_id("fg");
            if let Some(o) = c.as_object_mut() {
                o.insert("id".into(), Value::String(nid));
            }
        }
        let j = c.clone();
        let id = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        cv.project.change("Change a feature group", &mut |s: &mut Value| {
            if !s.get("featureGroups").is_some_and(Value::is_array)
                && let Some(o) = s.as_object_mut()
            {
                o.insert("featureGroups".into(), Value::Array(Vec::new()));
            }
            if let Some(a) = s.get_mut("featureGroups").and_then(Value::as_array_mut) {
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
        cv.message = format!("feature group {id} saved: {} member(s)", arr(c.get("members")).len());
        return Ok(());
    }
    if let Some(rm) = v.get("remove").and_then(Value::as_str) {
        if !arr(cv.project.state.get("featureGroups")).iter().any(|x| x.get("id").and_then(Value::as_str) == Some(rm)) {
            return Err(format!("civil.featuregroup: no group {rm}"));
        }
        let rm = rm.to_string();
        cv.project.change("Remove a feature group", &mut |s: &mut Value| {
            if let Some(a) = s.get_mut("featureGroups").and_then(Value::as_array_mut) {
                a.retain(|x| x.get("id").and_then(Value::as_str) != Some(rm.as_str()));
            }
        });
        cv.message = format!("feature group {rm} removed");
        return Ok(());
    }
    if let Some(b) = v.get("build") {
        let id = b.as_str().unwrap_or("");
        let list: Vec<Value> = arr(cv.project.state.get("featureGroups"))
            .iter()
            .filter(|x| id.is_empty() || x.get("id").and_then(Value::as_str) == Some(id))
            .cloned()
            .collect();
        if list.is_empty() {
            return Err(format!("civil.featuregroup: no group {id}"));
        }
        let mut msgs: Vec<String> = Vec::new();
        let mut report: Vec<String> = Vec::new();
        for g in &list {
            let built = cv.project.group_built(g);
            let nm = g.get("name").and_then(Value::as_str).unwrap_or("");
            let gid = g.get("id").and_then(Value::as_str).unwrap_or("");
            if let Some(st) = built.stats.as_ref() {
                msgs.push(format!(
                    "{gid} {nm}: {} triangle(s), area {} · {} point(s)",
                    st["triangles"].as_u64().unwrap_or(0),
                    st["area2d"].as_f64().unwrap_or(0.0),
                    st["points"].as_u64().unwrap_or(0)
                ));
            } else {
                msgs.push(format!("{gid} {nm}: no surface ({})", built.problems.join("; ")));
            }
            report.extend(built.problems.clone());
            report.extend(built.notes.clone());
        }
        cv.message = msgs.join(" | ");
        cv.report = report;
        return Ok(());
    }
    let list = arr(cv.project.state.get("featureGroups")).to_vec();
    if list.is_empty() {
        cv.message = "no feature groups".to_string();
        return Ok(());
    }
    cv.message = list
        .iter()
        .map(|g| {
            format!(
                "{} {} ({} member(s){})",
                g.get("id").and_then(Value::as_str).unwrap_or(""),
                g.get("name").and_then(Value::as_str).unwrap_or(""),
                arr(g.get("members")).len(),
                if g.get("on") == Some(&Value::Bool(false)) { ", off" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join(" | ");
    Ok(())
}
