//! Terrain filters (`terrain-filters.js`, 0.12 CV.6) as the `civil.terrainfilter` command:
//!
//! `civil.terrainfilter` {name: JSON `{set?: filter, remove?: id}` | `{match?: id | {match: match}}` | `{}`} → saves or
//! removes a named filter (one undo step each), lists the feature lines a filter picks, or lists the filters on the
//! status line.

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
        cv.message =
            format!("filter {id} saved: {}", tf::describe_match(j.get("match").unwrap_or(&Value::Null), &|x| num_to_string(x), None));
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
        let ids = tf::matching_ids(&match_v, &feats);
        cv.message = if ids.is_empty() {
            "no feature line matches".to_string()
        } else {
            format!("{} feature line(s): {}", ids.len(), ids.join(", "))
        };
        return Ok(());
    }
    let filters = arr(cv.project.state.get("terrainFilters")).to_vec();
    if filters.is_empty() {
        cv.message = "no terrain filters".to_string();
        return Ok(());
    }
    cv.message = filters
        .iter()
        .map(|f| {
            format!(
                "{} {}: {}",
                f.get("id").and_then(Value::as_str).unwrap_or(""),
                f.get("name").and_then(Value::as_str).unwrap_or(""),
                tf::describe_match(f.get("match").unwrap_or(&Value::Null), &|x| num_to_string(x), None)
            )
        })
        .collect::<Vec<_>>()
        .join(" | ");
    Ok(())
}
