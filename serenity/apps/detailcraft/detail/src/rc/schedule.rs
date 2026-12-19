//! rc/schedule.js — bar marks and the bending schedule over a whole structure (cc-rc, 0.9 RC.1). No DOM.
//!
//! `rcSchedule(items, { bars, roleLabel })` → `{ rows, byElement }`: identical bars (size, shape, schedule dimensions and
//! cut length to the millimetre) of the same kind of element share one mark, numbered per size in the order the model
//! lists them: `<size><K><n>` with K = B beam, C column, S slab, W wall (loose bars keep their file mark or X).

use crate::js::{num_to_string, round, string_of, to_js_string, truthy};
use serde_json::{Map, Value, json};

/// The bar fields the schedule reads.
#[derive(Clone, Debug)]
pub struct ScheduleBar {
    pub mark_pre: String,
    pub mass: f64,
}

/// `KIND_LETTER`.
pub fn kind_letter(kind: &str) -> &'static str {
    match kind {
        "beam" => "B",
        "column" => "C",
        "slab" => "S",
        "wall" => "W",
        _ => "X",
    }
}

/// `rcSchedule(items, { barOf, roleLabel })`.
pub fn rc_schedule(items: &Value, bar_of: &dyn Fn(&str) -> Option<ScheduleBar>, role_label: &dyn Fn(&Value, &Value) -> String) -> Value {
    struct Row {
        mark: String,
        bar: String,
        shape: String,
        dims: Value,
        count: f64,
        length: f64,
        mass: f64,
        roles: Vec<String>,
        elements: Vec<Value>,
    }
    let mut by_key: Vec<(String, usize)> = Vec::new();
    let mut rows: Vec<Row> = Vec::new();
    let mut by_element: Vec<(String, Value)> = Vec::new();
    let mut counters: Vec<(String, f64)> = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    for item in items.as_array().into_iter().flatten() {
        let el = item.get("el").cloned().unwrap_or(json!({}));
        let el_id = el.get("id").cloned().unwrap_or(Value::Null);
        let el_id_s = string_of(Some(&el_id));
        let kind = el.get("kind").and_then(Value::as_str).unwrap_or("");
        let kletter = kind_letter(kind);
        let mut list: Vec<Value> = Vec::new();
        for g in item.get("groups").and_then(Value::as_array).into_iter().flatten() {
            let bar_name = g.get("bar").and_then(Value::as_str).unwrap_or("").to_string();
            let Some(b) = bar_of(&bar_name) else { continue };
            let dims = g.get("dims").cloned().unwrap_or(json!({}));
            let mut dkeys: Vec<String> = dims.as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
            dkeys.sort();
            let dim_key = dkeys
                .iter()
                .map(|k| {
                    let v = dims.get(k).map(|x| crate::js::num(Some(x))).unwrap_or(f64::NAN);
                    format!("{}{}", k, num_to_string(round(v)))
                })
                .collect::<Vec<_>>()
                .join(",");
            let shape = g.get("shape").and_then(Value::as_str).unwrap_or("").to_string();
            let len = g.get("length").map(|v| crate::js::num(Some(v))).unwrap_or(f64::NAN);
            let file_mark =
                if kind == "loose" && truthy(g.get("mark")) { to_js_string(g.get("mark").unwrap_or(&Value::Null)) } else { String::new() };
            let key = format!(
                "{}|{}|{}|{}|{}",
                if file_mark.is_empty() { kletter } else { &file_mark },
                bar_name,
                shape,
                dim_key,
                num_to_string(round(len))
            );
            let row_idx = if let Some(&(_, i)) = by_key.iter().find(|(k, _)| *k == key) {
                i
            } else {
                let mut mark = if !file_mark.is_empty() && !taken.contains(&file_mark) { file_mark.clone() } else { String::new() };
                if mark.is_empty() {
                    let pre = format!("{}{}", b.mark_pre, kletter);
                    let n0 = counters.iter().find(|(k, _)| *k == pre).map_or(0.0, |(_, v)| *v) + 1.0;
                    let mut n = n0;
                    while taken.contains(&format!("{}{}", pre, num_to_string(n))) {
                        n += 1.0;
                    }
                    if let Some(c) = counters.iter_mut().find(|(k, _)| *k == pre) {
                        c.1 = n;
                    } else {
                        counters.push((pre.clone(), n));
                    }
                    mark = format!("{}{}", pre, num_to_string(n));
                }
                taken.push(mark.clone());
                let idx = rows.len();
                rows.push(Row {
                    mark,
                    bar: bar_name,
                    shape,
                    dims,
                    count: 0.0,
                    length: len,
                    mass: b.mass,
                    roles: Vec::new(),
                    elements: Vec::new(),
                });
                by_key.push((key, idx));
                idx
            };
            if let Some(r) = rows.get_mut(row_idx) {
                r.count += g.get("count").map(|v| crate::js::num(Some(v))).unwrap_or(0.0);
                let label = role_label(&el, g);
                if !r.roles.contains(&label) {
                    r.roles.push(label);
                }
                if !r.elements.contains(&el_id) {
                    r.elements.push(el_id.clone());
                }
                list.push(json!({ "group": g, "mark": r.mark }));
            }
        }
        if let Some(pos) = by_element.iter().position(|(k, _)| *k == el_id_s) {
            if let Some(slot) = by_element.get_mut(pos) {
                slot.1 = Value::Array(list);
            }
        } else {
            by_element.push((el_id_s, Value::Array(list)));
        }
    }
    let mut out_rows: Vec<Value> = Vec::new();
    for r in rows {
        let total_length = r.length * r.count;
        let unit_weight = r.mass * r.length / 1000.0;
        let total_weight = unit_weight * r.count;
        let mut m = Map::new();
        m.insert("mark".into(), json!(r.mark));
        m.insert("bar".into(), json!(r.bar));
        m.insert("shape".into(), json!(r.shape));
        m.insert("dims".into(), r.dims);
        m.insert("count".into(), json!(r.count));
        m.insert("length".into(), json!(r.length));
        m.insert("mass".into(), json!(r.mass));
        m.insert("roles".into(), Value::Array(r.roles.into_iter().map(Value::from).collect()));
        m.insert("elements".into(), Value::Array(r.elements));
        m.insert("totalLength".into(), json!(total_length));
        m.insert("unitWeight".into(), json!(unit_weight));
        m.insert("totalWeight".into(), json!(total_weight));
        out_rows.push(Value::Object(m));
    }
    let mut be = Map::new();
    for (k, v) in by_element {
        be.insert(k, v);
    }
    json!({ "rows": out_rows, "byElement": Value::Object(be) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn marks_and_rows() {
        let items = json!([
            { "el": { "id": "e1", "kind": "beam" }, "groups": [
                { "role": "Bottom", "bar": "#8", "shape": "S", "dims": { "A": 5000.4 }, "count": 2, "length": 5000 },
                { "role": "Bottom", "bar": "#8", "shape": "S", "dims": { "A": 5000.6 }, "count": 1, "length": 5000 }
            ] },
            { "el": { "id": "e2", "kind": "column" }, "groups": [
                { "role": "Tie", "bar": "#5", "shape": "T", "dims": { "B": 300, "A": 400, "C": 60 }, "count": 4, "length": 1400 }
            ] },
            { "el": { "id": "e3", "kind": "loose" }, "groups": [
                { "role": "Loose", "bar": "#5", "shape": "S", "dims": { "A": 1000 }, "count": 1, "length": 1000, "mark": "Z9" }
            ] }
        ]);
        let bar_of = |n: &str| -> Option<ScheduleBar> {
            match n {
                "#8" => Some(ScheduleBar { mark_pre: "8".into(), mass: 3.973 }),
                "#5" => Some(ScheduleBar { mark_pre: "5".into(), mass: 0.994 }),
                _ => None,
            }
        };
        let role_label = |_el: &Value, g: &Value| -> String { g.get("role").and_then(Value::as_str).unwrap_or("").to_string() };
        let r = rc_schedule(&items, &bar_of, &role_label);
        let rows = r["rows"].as_array().cloned().unwrap_or_default();
        // 5000.4 rounds to 5000 and 5000.6 to 5001, so the two bars do not share a mark; the 5000 rows differ
        assert_eq!(rows.len(), 4);
        let r8 = &rows[0];
        assert_eq!(r8["mark"], json!("8B1"));
        assert_eq!(r8["count"].as_f64(), Some(2.0));
        assert_eq!(r8["roles"], json!(["Bottom"]));
        assert_eq!(r8["elements"], json!(["e1"]));
        assert_eq!(r8["totalWeight"].as_f64().unwrap_or(0.0), (3.973_f64 * 5000.0 / 1000.0) * 2.0);
        assert_eq!(rows[1]["mark"], json!("8B2"));
        assert_eq!(rows[1]["count"].as_f64(), Some(1.0));
        let rt = &rows[2];
        assert_eq!(rt["mark"], json!("5C1"));
        assert_eq!(rt["dims"], json!({ "A": 400, "B": 300, "C": 60 }));
        assert_eq!(rows[3]["mark"], json!("Z9"));
        assert_eq!(r["byElement"]["e1"].as_array().map_or(0, Vec::len), 2);
    }
}
