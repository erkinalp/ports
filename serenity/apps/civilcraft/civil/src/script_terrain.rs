//! The script ops of `terrain-filters.js` (`tf.*`) and `terrain-regions.js` (`treg.*`) for the call-script runner.

use crate::js::{arr, string_of};
use crate::script::{Call, Registry};
use crate::terrain_filters as tf;
use crate::terrain_regions as tr;
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn strings(v: Option<&Value>) -> Vec<String> {
    arr(v).iter().map(|x| string_of(Some(x))).collect()
}

pub fn handle(_reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "tf.cleanMatch" => Some(Ok(tf::clean_match(c.arg(0)))),
        "tf.cleanFilter" => Some(Ok(tf::clean_filter(c.arg(0)).unwrap_or(Value::Null))),
        "tf.hasConditions" => Some(Ok(Value::Bool(c.arg(0).is_some_and(tf::has_conditions)))),
        "tf.matchLine" => {
            let m = c.arg(0).cloned().unwrap_or(Value::Null);
            let f = c.arg(1).cloned().unwrap_or(Value::Null);
            let feats = arr(c.arg(2)).to_vec();
            let by_id: std::collections::HashMap<String, Value> =
                feats.iter().filter_map(|x| x.get("id").and_then(Value::as_str).map(|id| (id.to_string(), x.clone()))).collect();
            Some(Ok(Value::Bool(tf::match_line(&m, &f, &by_id))))
        }
        "tf.matchingIds" => {
            let m = c.arg(0).cloned().unwrap_or(Value::Null);
            let feats = arr(c.arg(1)).to_vec();
            Some(Ok(json!(tf::matching_ids(&m, &feats))))
        }
        "tf.matchingObjects" => {
            let m = c.arg(0).cloned().unwrap_or(Value::Null);
            let objs = arr(c.arg(1)).to_vec();
            Some(Ok(Value::Array(tf::matching_objects(&m, &objs))))
        }
        "tf.newMembers" => {
            let tn = c.arg(0).cloned().unwrap_or(Value::Null);
            let ids = strings(c.arg(1));
            Some(Ok(json!(tf::new_members(&tn, &ids))))
        }
        "tf.describeMatch" => {
            let m = c.arg(0).cloned().unwrap_or(Value::Null);
            let objs = arr(c.arg(1)).to_vec();
            let fmt = |v: f64| crate::js::num_to_string(v);
            Some(Ok(Value::String(tf::describe_match(&m, &fmt, if objs.is_empty() { None } else { Some(&objs) }))))
        }
        "tf.addByFilters" => {
            let mut state = c.arg(0).cloned().unwrap_or(Value::Null);
            let tn = string_of(c.arg(1));
            let ids = strings(c.arg(2));
            let objs = arr(c.arg(3)).to_vec();
            let r = tf::add_by_filters(&mut state, &tn, &ids, &objs);
            Some(Ok(json!({ "state": state, "result": r })))
        }
        "tf.updateTerrain" => {
            let mut state = c.arg(0).cloned().unwrap_or(Value::Null);
            let tn = string_of(c.arg(1));
            let objs = arr(c.arg(2)).to_vec();
            let r = tf::update_terrain(&mut state, &tn, &objs);
            Some(Ok(json!({ "state": state, "result": r })))
        }
        "tf.exportFilters" => {
            let filters = arr(c.arg(0)).to_vec();
            Some(Ok(Value::String(tf::export_filters(&filters))))
        }
        "tf.importFilters" => {
            let text = string_of(c.arg(0));
            let existing: Vec<String> = arr(c.arg(1))
                .iter()
                .map(|x| x.get("name").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| string_of(Some(x))))
                .collect();
            Some(Ok(tf::import_filters(&text, &existing)))
        }
        "treg.ttShapes" => Some(Ok(Value::Array(tr::tt_shapes(c.arg(0).unwrap_or(&Value::Null))))),
        "treg.cleanShapes" => {
            let list = c.arg(0).cloned().unwrap_or(Value::Null);
            let out = tr::clean_shapes(Some(&list), |clip| clip.is_object().then(|| clip.clone()));
            Some(Ok(Value::Array(out)))
        }
        "treg.makeRegion" => {
            let inc = arr(c.arg(0)).to_vec();
            let exc = arr(c.arg(1)).to_vec();
            Some(Ok(tr::make_region(&inc, &exc)))
        }
        "treg.regionHas" => Some(Ok(Value::Bool(tr::region_has(c.arg(0), c.num(1), c.num(2))))),
        "treg.regionBounds" => Some(Ok(tr::region_bounds(c.arg(0)).unwrap_or(Value::Null))),
        "treg.regionOutlines" => Some(Ok(Value::Array(tr::region_outlines(c.arg(0))))),
        _ => None,
    }
}
