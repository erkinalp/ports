//! Terrain filters (`terrain-filters.js`, 0.12 CV.6) as the `civil.terrainfilter` command:
//!
//! `civil.terrainfilter` {name: JSON `{set?: filter, remove?: id}` | `{match?: id | {match: match}}` |
//!   `{add?: {terrain?: id, filters?: [id]}}` | `{update?: terrain_id}` | `{}`} → saves or removes a named filter (one undo
//!   step each), lists the feature lines and design objects a filter picks, adds a filter's matches (feature lines and
//!   design objects such as pads) to a terrain or updates it from its remembered filters (one undo step), or lists the
//!   filters on the status line.

use cc_civil::js::{arr, num_to_string};
use cc_civil::terrain_filters as tf;
use serde_json::{Map, Value};

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.terrainfilter: {e}"))
}

/// `civil.terrainfilter`.
pub fn terrainfilter_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(set) = v.get("set") {
        let Some(mut c) = tf::clean_filter(Some(set)) else {
            return Err("civil.terrainfilter: set = a filter {name, match}".into());
        };
        let existing = arr(cv.project.state.get("terrainFilters")).to_vec();
        let id_ok = c.get("id").and_then(Value::as_str).is_some_and(|s| !s.is_empty());
        let dup =
            c.get("id").and_then(Value::as_str).is_some_and(|id| existing.iter().any(|f| f.get("id").and_then(Value::as_str) == Some(id)));
        if !id_ok || dup {
            let nid = cv.project.next_id("tf");
            if let Some(o) = c.as_object_mut() {
                o.insert("id".into(), Value::String(nid));
            }
        }
        let j = c.clone();
        let id = c.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        cv.project.change("Change a terrain filter", &mut |s: &mut Value| {
            if !s.get("terrainFilters").is_some_and(Value::is_array)
                && let Some(o) = s.as_object_mut()
            {
                o.insert("terrainFilters".into(), Value::Array(Vec::new()));
            }
            if let Some(a) = s.get_mut("terrainFilters").and_then(Value::as_array_mut) {
                let mut found = false;
                for f in a.iter_mut() {
                    if f.get("id").and_then(Value::as_str) == Some(id.as_str()) {
                        *f = j.clone();
                        found = true;
                    }
                }
                if !found {
                    a.push(j.clone());
                }
            }
        });
        let objs = cv.project.design_objects();
        cv.message = format!(
            "filter {id} saved: {}",
            tf::describe_match(
                j.get("match").unwrap_or(&Value::Null),
                &|x| num_to_string(x),
                if objs.is_empty() { None } else { Some(&objs) }
            )
        );
        return Ok(());
    }
    if let Some(rm) = v.get("remove").and_then(Value::as_str) {
        let existing = arr(cv.project.state.get("terrainFilters")).to_vec();
        if !existing.iter().any(|f| f.get("id").and_then(Value::as_str) == Some(rm)) {
            return Err(format!("civil.terrainfilter: no filter {rm}"));
        }
        let rm = rm.to_string();
        cv.project.change("Remove a terrain filter", &mut |s: &mut Value| {
            if let Some(a) = s.get_mut("terrainFilters").and_then(Value::as_array_mut) {
                a.retain(|f| f.get("id").and_then(Value::as_str) != Some(rm.as_str()));
            }
        });
        cv.message = format!("filter {rm} removed");
        return Ok(());
    }
    if let Some(m) = v.get("match") {
        let filter_match = match m {
            Value::String(id) => arr(cv.project.state.get("terrainFilters"))
                .iter()
                .find(|f| f.get("id").and_then(Value::as_str) == Some(id.as_str()))
                .and_then(|f| f.get("match").cloned()),
            obj if obj.is_object() => Some(tf::clean_match(obj.get("match").or(Some(obj)))),
            _ => None,
        };
        let Some(match_v) = filter_match else {
            return Err("civil.terrainfilter: match = a filter id or an object {match}".into());
        };
        let feats = arr(cv.project.state.get("features")).to_vec();
        let objs = cv.project.design_objects();
        let ids = tf::matching_ids(&match_v, &feats);
        let oids: Vec<String> =
            tf::matching_objects(&match_v, &objs).iter().filter_map(|o| o.get("id").and_then(Value::as_str).map(str::to_string)).collect();
        cv.message = if ids.is_empty() && oids.is_empty() {
            "no feature line or design object matches".to_string()
        } else {
            let mut parts: Vec<String> = Vec::new();
            if !ids.is_empty() {
                parts.push(format!("{} feature line(s): {}", ids.len(), ids.join(", ")));
            }
            if !oids.is_empty() {
                parts.push(format!("{} design object(s): {}", oids.len(), oids.join(", ")));
            }
            parts.join(" · ")
        };
        return Ok(());
    }
    if let Some(a) = v.get("add") {
        let tn = a.get("terrain").and_then(Value::as_str).ok_or("civil.terrainfilter: add.terrain is required")?;
        let ids: Vec<String> = arr(a.get("filters")).iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
        if ids.is_empty() {
            return Err("civil.terrainfilter: add.filters = [filter ids]".into());
        }
        if !arr(cv.project.state.get("terrains")).iter().any(|t| t.get("id").and_then(Value::as_str) == Some(tn)) {
            return Err(format!("civil.terrainfilter: no terrain {tn}"));
        }
        let objs = cv.project.design_objects();
        let tn_s = tn.to_string();
        let mut res = Value::Null;
        cv.project.change("Add filters to a terrain", &mut |st: &mut Value| {
            res = tf::add_by_filters(st, &tn_s, &ids, &objs);
        });
        cv.message = format!(
            "terrain {tn}: {} feature line(s) and {} design object(s) added ({} matched)",
            arr(res.get("added")).len(),
            arr(res.get("addedObjects")).len(),
            res.get("matched").and_then(Value::as_u64).unwrap_or(0)
        );
        return Ok(());
    }
    if let Some(u) = v.get("update").and_then(Value::as_str) {
        if !arr(cv.project.state.get("terrains")).iter().any(|t| t.get("id").and_then(Value::as_str) == Some(u)) {
            return Err(format!("civil.terrainfilter: no terrain {u}"));
        }
        let objs = cv.project.design_objects();
        let u_s = u.to_string();
        let mut res = Value::Null;
        cv.project.change("Update a terrain from its filters", &mut |st: &mut Value| {
            res = tf::update_terrain(st, &u_s, &objs);
        });
        cv.message = format!(
            "terrain {u}: {} feature line(s) and {} design object(s) added ({} matched)",
            arr(res.get("added")).len(),
            arr(res.get("addedObjects")).len(),
            res.get("matched").and_then(Value::as_u64).unwrap_or(0)
        );
        return Ok(());
    }
    let filters = arr(cv.project.state.get("terrainFilters")).to_vec();
    if filters.is_empty() {
        cv.message = "no terrain filters".to_string();
        return Ok(());
    }
    let objs = cv.project.design_objects();
    cv.message = filters
        .iter()
        .map(|f| {
            format!(
                "{} {}: {}",
                f.get("id").and_then(Value::as_str).unwrap_or(""),
                f.get("name").and_then(Value::as_str).unwrap_or(""),
                tf::describe_match(
                    f.get("match").unwrap_or(&Value::Null),
                    &|x| num_to_string(x),
                    if objs.is_empty() { None } else { Some(&objs) }
                )
            )
        })
        .collect::<Vec<_>>()
        .join(" | ");
    Ok(())
}
