//! rc-detail.js (0.9 RC.1) adapter helpers that do not depend on rc/elements.js: `barOf` (bar table plus custom Ø sizes),
//! `mergeInto` (deep merge), `cleanMeshTypes`, `rcLabels`, `mergeSchedule`, `meshTable`. `cleanRc`, `rcBuild`,
//! `checkText`, `rcProblems`, `rcAnchor`, `roleText` and `looseGroups` wait for `rc/elements.js`.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::needless_range_loop)]

use crate::js::round;
use crate::rc::mesh::clean_sheet_type;
use crate::rebar;
use serde_json::{Value, json};
use std::f64::consts::PI;

pub const MAX_ELEMENTS: usize = 5000;
pub const MAX_LOOSE: usize = 200_000;

fn bar_json(b: &rebar::Bar) -> Value {
    let mut o = serde_json::Map::new();
    o.insert("name".into(), json!(b.name));
    o.insert("num".into(), json!(b.num));
    o.insert("db".into(), json!(b.db));
    o.insert("mass".into(), json!(b.mass));
    o.insert("area".into(), json!(b.area));
    o.insert("bendD".into(), json!(b.bend_d));
    if let Some(p) = b.pub_ {
        o.insert("pub".into(), json!({ "d": p[0], "w": p[1], "a": p[2] }));
    }
    o.insert("set".into(), json!(b.set));
    o.insert("markPre".into(), json!(b.mark_pre));
    o.insert("metric".into(), json!(b.metric));
    Value::Object(o)
}
/// `barOf(name)`: a bar of the table, or one read from a file at a size the table does not have (`Ø<d>`), or null.
pub fn bar_of(name: &str) -> Value {
    if let Some(b) = rebar::bar(name) {
        return bar_json(b);
    }
    let Some(rest) = name.strip_prefix('Ø') else { return Value::Null };
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit() || c == '.') || rest.matches('.').count() > 1 {
        return Value::Null;
    }
    let db: f64 = match rest.parse() {
        Ok(v) => v,
        Err(_) => return Value::Null,
    };
    let area = PI * db * db / 4.0;
    json!({
        "name": name, "num": db, "db": db, "area": area, "mass": area * 7850.0 * 1e-6, "bendD": 4.0 * db,
        "set": "other", "markPre": format!("D{}", round(db)), "metric": name
    })
}
/// `mergeInto(obj, patch)`: a deep merge (objects only; arrays and values replace).
pub fn merge_into(obj: &Value, patch: &Value) -> Value {
    let mut out: serde_json::Map<String, Value> = match obj {
        Value::Object(o) => o.clone(),
        _ => serde_json::Map::new(),
    };
    if let Some(po) = patch.as_object() {
        for (k, v) in po {
            let both_objects = v.is_object() && obj.get(k).is_some_and(Value::is_object);
            out.insert(k.clone(), if both_objects { merge_into(obj.get(k).unwrap_or(&Value::Null), v) } else { v.clone() });
        }
    }
    Value::Object(out)
}
/// The saved sheet types of a file: named, each cleaned, no repeated name, at most 100.
pub fn clean_mesh_types(list: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let arr = list.and_then(Value::as_array).cloned().unwrap_or_default();
    for x in arr.iter().take(100) {
        let r = clean_sheet_type(x);
        if r.get("ok").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let Some(t) = r.get("type") else { continue };
        let name = t.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        if name.is_empty() || seen.contains(&name) {
            continue;
        }
        seen.push(name);
        out.push(t.clone());
    }
    out
}
/// `rcLabels(rc)`: element labels — its name, else "Concrete beam 2" (numbered per kind in model order).
pub fn rc_labels(rc: &Value, t: &dyn Fn(&str, Option<&Value>) -> String) -> Vec<Value> {
    let mut n: Vec<(String, i64)> = Vec::new();
    let mut out: Vec<Value> = Vec::new();
    for el in rc.get("elements").and_then(Value::as_array).into_iter().flatten() {
        let kind = el.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
        let count = match n.iter_mut().find(|(k, _)| *k == kind) {
            Some(e) => {
                e.1 += 1;
                e.1
            }
            None => {
                n.push((kind.clone(), 1));
                1
            }
        };
        let id = el.get("id").cloned().unwrap_or(Value::Null);
        let name = el.get("name").and_then(Value::as_str).unwrap_or("");
        let label = if !name.is_empty() {
            name.to_string()
        } else {
            let kind_word = t(&format!("rc.kind.{kind}"), None);
            t("rc.label", Some(&json!({ "kind": kind_word, "n": count })))
        };
        out.push(json!([id, label]));
    }
    out
}
/// `mergeSchedule(foot, rcs)`: footing rows then the structure's rows (one table, one CSV, one total).
pub fn merge_schedule(foot: &Value, rcs: &Value) -> Value {
    let rows_of = |v: &Value| v.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    let foot_rows = rows_of(foot);
    let rc_rows = rcs.get("schedule").and_then(|s| s.get("rows")).and_then(Value::as_array).cloned().unwrap_or_default();
    let mut rows = foot_rows.clone();
    rows.extend(rc_rows.clone());
    json!({
        "rows": rows,
        "byFooting": foot.get("byFooting").cloned().unwrap_or(Value::Null),
        "byElement": rcs.get("schedule").and_then(|s| s.get("byElement")).cloned().unwrap_or(Value::Null),
        "footRows": foot_rows,
        "rcRows": rc_rows
    })
}
/// `meshTable(mesh)`: the mesh list as a table (header, rows, total): sizes in mm, areas in m², weight in kg.
pub fn mesh_table(mesh: &Value, t: &dyn Fn(&str, Option<&Value>) -> String) -> Value {
    let m2 = |v: f64| round(v / 1e4) / 100.0;
    let kg = |v: f64| round(v * 100.0) / 100.0;
    let head: Vec<Value> = [
        "rc.mesh.col.mark",
        "rc.mesh.col.kind",
        "rc.mesh.col.length",
        "rc.mesh.col.width",
        "rc.mesh.col.count",
        "rc.mesh.col.wl",
        "rc.mesh.col.wc",
        "rc.mesh.col.laid",
        "rc.mesh.col.bought",
        "rc.mesh.col.kg",
    ]
    .iter()
    .map(|k| json!(t(k, None)))
    .collect();
    let mut out: Vec<Value> = vec![Value::Array(head)];
    let rows = mesh.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    for r in &rows {
        let g = |k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let full = r.get("full").is_some_and(|v| v.as_bool().unwrap_or(false));
        out.push(json!([
            r.get("mark").cloned().unwrap_or(Value::Null),
            t(if full { "rc.mesh.kind.full" } else { "rc.mesh.kind.cut" }, None),
            json!(round(g("length"))),
            json!(round(g("width"))),
            r.get("count").cloned().unwrap_or(json!(0)),
            r.get("nL").cloned().unwrap_or(json!(0)),
            r.get("nC").cloned().unwrap_or(json!(0)),
            json!(m2(g("areaLaid"))),
            json!(m2(g("areaBought"))),
            json!(kg(g("weight")))
        ]));
    }
    let tot = mesh.get("totals").cloned().unwrap_or_else(|| json!({}));
    let g = |k: &str| tot.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    out.push(json!([
        t("rc.mesh.col.total", None),
        "",
        "",
        "",
        tot.get("count").cloned().unwrap_or(json!(0)),
        "",
        "",
        json!(m2(g("areaLaid"))),
        json!(m2(g("areaBought"))),
        json!(kg(g("weight")))
    ]));
    Value::Array(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rel(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }
    fn key_t(k: &str, _: Option<&Value>) -> String {
        k.to_string()
    }
    /// whole floats written as integers (JSON.stringify does), for comparing with the oracle
    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }

    #[test]
    fn rc_detail_helpers_oracle() {
        // oracle: node on app/rc-detail.js (i18n not loaded: t returns keys)
        let b = bar_of("Ø16");
        assert_eq!(b["name"], json!("Ø16"));
        assert_eq!(b["num"], json!(16.0));
        assert_eq!(b["db"], json!(16.0));
        rel(b["area"].as_f64().unwrap_or(0.0), 201.06192982974676, 1e-9);
        rel(b["mass"].as_f64().unwrap_or(0.0), 1.578336149163512, 1e-12);
        assert_eq!(b["bendD"], json!(64.0));
        assert_eq!(b["set"], json!("other"));
        assert_eq!(b["markPre"], json!("D16"));
        assert_eq!(b["metric"], json!("Ø16"));
        let b = bar_of("#6");
        assert_eq!(b["name"], json!("#6"));
        rel(b["db"].as_f64().unwrap_or(0.0), 19.049999999999997, 1e-12);
        rel(b["area"].as_f64().unwrap_or(0.0), 283.87039999999996, 1e-9);
        rel(b["mass"].as_f64().unwrap_or(0.0), 2.23522223788, 1e-12);
        assert_eq!(b["bendD"], json!(114.3));
        assert_eq!(b["set"], json!("astm"));
        assert_eq!(b["markPre"], json!("6"));
        assert_eq!(b["metric"], json!("#19"));
        assert_eq!(b["pub"], json!({ "d": 0.75, "w": 1.502, "a": 0.44 }));
        assert_eq!(bar_of("x"), Value::Null);
        assert_eq!(bar_of(""), Value::Null);
        let b4 = bar_of("Ø12.5");
        rel(b4["area"].as_f64().unwrap_or(0.0), 122.7184630308513, 1e-9);
        rel(b4["mass"].as_f64().unwrap_or(0.0), 0.9633399347921826, 1e-12);
        assert_eq!(b4["bendD"], json!(50.0));
        assert_eq!(b4["markPre"], json!("D13"));
        // mergeInto
        let m = merge_into(
            &json!({ "a": { "b": 1, "c": 2 }, "d": [1, 2], "e": 3 }),
            &json!({ "a": { "c": 9, "x": 1 }, "d": [3], "e": { "y": 2 }, "f": 4 }),
        );
        assert_eq!(m, json!({ "a": { "b": 1, "c": 9, "x": 1 }, "d": [3], "e": { "y": 2 }, "f": 4 }));
        assert_eq!(merge_into(&Value::Null, &json!({ "a": 1, "b": { "c": 2 } })), json!({ "a": 1, "b": { "c": 2 } }));
        // cleanMeshTypes
        let mt = clean_mesh_types(Some(&json!([
            { "name": "M1", "dL": 6, "dC": 6, "pL": 200, "pC": 200 },
            { "name": "M1", "dL": 5 },
            { "name": "" },
            { "dL": 1 },
            { "name": "M2" },
            null
        ])));
        assert_eq!(
            norm(&Value::Array(mt)),
            json!([
                { "name": "M1", "dL": 6, "dC": 6, "pL": 200, "pC": 200, "length": 4800, "width": 2400, "ohL0": 0, "ohL1": 0, "ohC0": 0, "ohC1": 0, "outer": "L" },
                { "name": "M2", "dL": 8, "dC": 8, "pL": 200, "pC": 200, "length": 4800, "width": 2400, "ohL0": 0, "ohL1": 0, "ohC0": 0, "ohC1": 0, "outer": "L" }
            ])
        );
        // rcLabels (key t)
        let labels = rc_labels(
            &json!({ "elements": [
            { "id": "e1", "kind": "beam", "name": "B-one" }, { "id": "e2", "kind": "beam" }, { "id": "e3", "kind": "column" }, { "id": "e4", "kind": "slab", "name": "" }
        ] }),
            &key_t,
        );
        assert_eq!(Value::Array(labels), json!([["e1", "B-one"], ["e2", "rc.label"], ["e3", "rc.label"], ["e4", "rc.label"]]));
        // mergeSchedule
        let ms = merge_schedule(
            &json!({ "rows": [{ "mark": "F1", "total": 10 }], "byFooting": [["f1", ["F1"]]] }),
            &json!({ "schedule": { "rows": [{ "mark": "R1", "total": 20 }], "byElement": [["e1", ["R1"]]] } }),
        );
        assert_eq!(
            ms,
            json!({
                "rows": [{ "mark": "F1", "total": 10 }, { "mark": "R1", "total": 20 }],
                "byFooting": [["f1", ["F1"]]], "byElement": [["e1", ["R1"]]],
                "footRows": [{ "mark": "F1", "total": 10 }], "rcRows": [{ "mark": "R1", "total": 20 }]
            })
        );
        // meshTable (key t)
        let table = mesh_table(
            &json!({
                "rows": [{ "mark": "M1", "full": true, "length": 4800.4, "width": 2400.2, "count": 2, "nL": 3, "nC": 2, "areaLaid": 123456, "areaBought": 200000, "weight": 333.336 }],
                "totals": { "count": 2, "areaLaid": 123456, "areaBought": 200000, "weight": 333.336 }
            }),
            &key_t,
        );
        assert_eq!(
            norm(&table),
            json!([
                [
                    "rc.mesh.col.mark",
                    "rc.mesh.col.kind",
                    "rc.mesh.col.length",
                    "rc.mesh.col.width",
                    "rc.mesh.col.count",
                    "rc.mesh.col.wl",
                    "rc.mesh.col.wc",
                    "rc.mesh.col.laid",
                    "rc.mesh.col.bought",
                    "rc.mesh.col.kg"
                ],
                ["M1", "rc.mesh.kind.full", 4800, 2400, 2, 3, 2, 0.12, 0.2, 333.34],
                ["rc.mesh.col.total", "", "", "", 2, "", "", 0.12, 0.2, 333.34]
            ])
        );
        assert_eq!((MAX_ELEMENTS, MAX_LOOSE), (5000, 200000));
    }
}
