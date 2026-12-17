//! `modeltakeoff/panel.js` against the JS module run under node: the JS panel is DOM code, so the oracle ran
//! `mountModelPanel` under a minimal DOM stub (`document.createElement` returning plain nodes, a canvas with no WebGL
//! context, and a `t` stub that records `[key, vars]` and returns `key` or `key|JSON.stringify(vars)`). It pinned:
//! - the state defaults (by type, metric/imperial, name from the file stem, all rows picked, show3d),
//! - `file()` (with `made` supplied by the port) and the CSV texts/names/mime, add eligibility,
//! - `paint()` (colors/hidden/lit) with one row picked and selected, and with two rows picked and none selected,
//! - the whole `render()` `t`-call sequence (73 calls for one picked row: the quantities file, body, head, summary,
//!   notes, controls, compare block and foot) and the rendered table body (cells, `data-mt-kind`, titles, headings,
//!   selected row), in metric and in imperial (view3d off),
//! - `select()` clearing a filter that hides the selected row, `pickedPart()` cycling a layered wall's rows in
//!   `type` and `material` groups, the download stem (punctuation, 60-unit trim, fallback to the file stem),
//! - the `.rvt` note without fabric/release, the over-MAX_ITEMS state (532 quantities), no drawable elements,
//!   the `DOOR` filter, `hue`/`color_of`/`css` and `fmt` (`toLocaleString('en-US', { maximumFractionDigits })`).
//!
//! The oracle values are in `tests/data/model_panel.json`; the small model is the one the probe built.

use std::cell::RefCell;

use cc_takeoff::jv::stringify;
use cc_takeoff::model_panel::*;
use cc_takeoff::model_rows;
use serde_json::{Value, json};

fn want(s: &str) -> Value {
    serde_json::from_str(s).unwrap_or(Value::Null)
}

fn oracle() -> Value {
    want(include_str!("data/model_panel.json"))
}

fn close(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
            (x - y).abs() <= 1e-9 * 1.0f64.max(x.abs()).max(y.abs())
        }
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(u, v)| close(u, v)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).map(|w| close(v, w)).unwrap_or(false)),
        _ => false,
    }
}

/// The `t` stub the oracle used: records `[key, vars]` and returns `key` or `key|JSON.stringify(vars)`.
struct Rec {
    log: RefCell<Vec<Value>>,
}
impl Rec {
    fn new() -> Rec {
        Rec { log: RefCell::new(Vec::new()) }
    }
    fn t(&self, key: &str, vars: &Value) -> String {
        self.log.borrow_mut().push(json!([key, vars]));
        if vars.is_null() { key.to_string() } else { format!("{key}|{}", stringify(vars)) }
    }
    fn take(&self) -> Vec<Value> {
        self.log.borrow_mut().drain(..).collect()
    }
}

fn t_stub(key: &str, vars: &Value) -> String {
    if vars.is_null() { key.to_string() } else { format!("{key}|{}", stringify(vars)) }
}

fn model() -> Value {
    want(
        r#"{"schema":"IFC4","project":"House","application":"Test","spaces":1,"storeys":["L1","L2"],"elements":[{"id":"e1","cls":"IfcWallStandardCase","type":"Basic Wall","storey":"L1","size":null,"layers":[{"material":"Gypsum board","name":"Gypsum board","thickness":0.0125},{"name":"Studs","thickness":0.09},{"material":"Insulation","thickness":0.05}],"materials":["Gypsum board","Studs"],"box":false,"open":0,"q":{"length":{"v":10,"from":"shape","exact":true},"side":{"v":30,"from":"shape","exact":true},"volume":{"v":0.6,"from":"file","exact":true}},"mesh":{"v":[0,0,0,0,0,1,1,0,0,0,0,1,0,1,0,0,0,1],"i":[0,1,2]},"bbox":[0,0,0,10,0.3,3],"capped":false},{"id":"e2","cls":"IfcWall","type":"Basic Wall","storey":"L1","size":null,"materials":["Gypsum board","Studs"],"box":false,"open":1,"q":{"length":{"v":5,"from":"shape","exact":true},"side":{"v":12,"from":"shape","exact":false},"volume":null},"mesh":{"v":[0,0,0,0,0,1,1,0,0,0,0,1,0,1,0,0,0,1],"i":[0,1,2]},"bbox":[0,0,0,5,0.2,3],"capped":false},{"id":"e3","cls":"IfcDoor","type":"Door","storey":"L1","size":{"w":0.9,"h":2.1},"q":{},"box":false,"open":0,"mesh":{"v":[0,0,0,0,0,1,1,0,0,0,0,1,0,1,0,0,0,1],"i":[0,1,2]},"bbox":[1,0,0,2,0.1,2.1],"capped":false},{"id":"e4","cls":"IfcWindow","type":"Window","storey":"L2","size":{"w":1.2,"h":1.5},"q":{},"box":false,"open":0,"mesh":{"v":[0,0,0,0,0,1,1,0,0,0,0,1,0,1,0,0,0,1],"i":[0,1,2]},"bbox":[3,0,1,4.2,0.1,2.5],"capped":false},{"id":"e5","cls":"IfcSlab","type":"Floor","storey":"L1","size":null,"layers":[{"material":"Concrete","thickness":0.2}],"q":{"plan":{"v":20,"from":"shape","exact":true},"volume":{"v":4,"from":"shape","exact":true}},"box":false,"open":0,"mesh":{"v":[0,0,0,0,0,1,1,0,0,0,0,1,0,1,0,0,0,1],"i":[0,1,2]},"bbox":[0,0,0,10,10,0.2],"capped":false},{"id":"e6","cls":"IfcFurniture","type":"Chair","storey":"L1","size":null,"q":{},"box":true,"open":0,"mesh":{"v":[0,0,0,0,0,1,1,0,0,0,0,1,0,1,0,0,0,1],"i":[0,1,2]},"bbox":[2,2,0,3,3,1],"capped":false},{"id":"e7","cls":"IfcPipeSegment","type":"Pipe","storey":"L1","size":null,"q":{"length":{"v":3,"from":"shape","exact":true}},"box":false,"open":0,"mesh":{"v":[0,0,0,0,0,1,1,0,0,0,0,1,0,1,0,0,0,1],"i":[0,1,2]},"bbox":[0,0,0,8,0.1,0.1],"capped":true},{"id":"e8","cls":"IfcSpace","type":"Office","storey":"L1","size":null,"q":{"plan":{"v":15,"from":"shape","exact":true},"volume":{"v":30,"from":"shape","exact":true}},"box":false,"open":0,"mesh":{"v":[0,0,0,0,0,1,1,0,0,0,0,1,0,1,0,0,0,1],"i":[0,1,2]},"bbox":[0,0,0,5,5,3],"capped":false}]}"#,
    )
}

fn big_model() -> Value {
    let mut m = model();
    if let Some(els) = m.get_mut("elements").and_then(Value::as_array_mut) {
        els.retain(|e| e.get("cls").and_then(Value::as_str) != Some("IfcSpace"));
    }
    if let Some(o) = m.as_object_mut() {
        o.insert("spaces".to_string(), json!(0));
    }
    for i in 0..130usize {
        let e = json!({
            "id": format!("w{i}"),
            "cls": "IfcWall",
            "type": format!("T{i:03}"),
            "storey": "L1",
            "size": null,
            "q": {
                "length": {"v": 1, "from": "shape", "exact": true},
                "side": {"v": 2, "from": "shape", "exact": true},
                "volume": {"v": 0.1, "from": "shape", "exact": true},
            },
            "box": false,
            "open": 0,
            "mesh": {"v": [0,0,0,0,0,1,1,0,0,0,0,1,0,1,0,0,0,1], "i": [0,1,2]},
            "bbox": [0,0,0,1,1,1],
        });
        if let Some(els) = m.get_mut("elements").and_then(Value::as_array_mut) {
            els.push(e);
        }
    }
    m
}

fn existing_for(m: &Value) -> Vec<Value> {
    let rows = model_rows::group_rows(m, "type");
    let file = model_rows::quantities_file(&rows, &t_stub, "metric", None, "Tower 60 percent", "Model", "2026-01-01T00:00:00Z");
    let items = file.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut existing: Vec<Value> = Vec::new();
    if let Some(first) = items.first() {
        existing.push(json!({
            "name": first.get("name").cloned().unwrap_or(Value::Null),
            "unit": first.get("unit").cloned().unwrap_or(Value::Null),
            "qty": first.get("qty").cloned().unwrap_or(Value::Null),
            "origin": {"app": "Model", "project": "Tower 60 percent", "key": first.get("key").cloned().unwrap_or(Value::Null)},
        }));
    }
    for it in items.iter().skip(1).take(10) {
        let qty = it.get("qty").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
        existing.push(json!({
            "name": it.get("name").cloned().unwrap_or(Value::Null),
            "unit": it.get("unit").cloned().unwrap_or(Value::Null),
            "qty": qty,
            "origin": {"app": "Model", "project": "Tower 60 percent", "key": it.get("key").cloned().unwrap_or(Value::Null)},
        }));
    }
    for i in 0..10 {
        existing.push(json!({
            "name": format!("Gone {i}"),
            "unit": "EA",
            "qty": 1,
            "origin": {"app": "Model", "project": "Tower 60 percent", "key": format!("zz:{i}")},
        }));
    }
    existing
}

fn names() -> Vec<String> {
    vec!["Tower".to_string(), String::new(), "Tower".to_string(), "Tower 60 percent".to_string()]
}

fn row_ids(state: &PanelState) -> Vec<String> {
    state.rows.iter().map(|r| r.get("id").and_then(Value::as_str).unwrap_or("").to_string()).collect()
}

fn cell_json(c: &CellView) -> Value {
    match c {
        CellView::Empty => json!({"text": "", "kind": null, "title": null, "part": null}),
        CellView::None { title } => json!({"text": "—", "kind": null, "title": title, "part": null}),
        CellView::Value { kind, shown, title, .. } => json!({"text": shown, "kind": kind, "title": null, "part": title}),
    }
}

/// The table body as the DOM stub dumped it: headings, row attributes and each cell's text/kind/title.
fn body_json(view: &RenderView) -> Value {
    let mut out: Vec<Value> = Vec::new();
    for b in &view.body {
        match b {
            BodyRow::Head { group, .. } => out.push(json!({"head": group})),
            BodyRow::Row(row) => {
                let mut cells: Vec<Value> = vec![json!({"text": "", "kind": null, "title": null, "part": null})];
                let mut label = row.label.clone();
                if let Some(s) = &row.size {
                    label.push_str(s);
                }
                if let Some(s) = &row.storey {
                    label.push_str(s);
                }
                if let Some(s) = &row.boxes_text {
                    label.push_str(s);
                }
                if let Some(s) = &row.from_file {
                    label.push_str(s);
                }
                cells.push(json!({"text": label, "kind": null, "title": null, "part": null}));
                cells.push(json!({"text": row.count, "kind": "count", "title": null, "part": null}));
                for c in &row.cells {
                    cells.push(cell_json(c));
                }
                out.push(json!({
                    "id": row.id,
                    "cls": if row.selected { Value::from("mt-sel") } else { Value::Null },
                    "aria": if row.selected { Value::from("true") } else { Value::Null },
                    "cells": cells,
                }));
            }
        }
    }
    Value::Array(out)
}

#[test]
fn panel_defaults_file_csv_and_paint() {
    let o = oracle();
    let m = model();
    let state = PanelState::new(&m, "Tower 60 percent.rvt", "metric", true);
    let got = json!({
        "by": state.by,
        "units": state.units,
        "name": state.name,
        "filter": state.filter,
        "rows": row_ids(&state),
        "pick": state.pick.clone(),
        "touched": state.touched,
        "sel": state.sel.clone(),
        "show3d": state.show3d,
    });
    assert_eq!(stringify(&got), stringify(&o["defaults"]));
    assert_eq!(base_name("Tower 60 percent.rvt"), "Tower 60 percent");
    assert_eq!(base_name("a.b.c"), "a.b");
    assert_eq!(base_name("noext"), "noext");
    assert_eq!(base_name("trailing."), "trailing.");
    assert_eq!(base_name(""), "");

    // file() with the port's made
    let mut f = state.file(&t_stub, Some("Model"), "2026-01-01T00:00:00Z");
    assert_eq!(f.get("made").and_then(Value::as_str), Some("2026-01-01T00:00:00Z"));
    if let Some(obj) = f.as_object_mut() {
        obj.remove("made");
    }
    assert_eq!(stringify(&f), stringify(&o["file"]));
    // default app when empty / absent
    let mut f2 = state.file(&t_stub, None, "2026-01-01T00:00:00Z");
    if let Some(obj) = f2.as_object_mut() {
        obj.remove("made");
    }
    assert_eq!(stringify(&f2), stringify(&o["file"]));
    let mut f3 = state.file(&t_stub, Some(""), "2026-01-01T00:00:00Z");
    if let Some(obj) = f3.as_object_mut() {
        obj.remove("made");
    }
    assert_eq!(stringify(&f3), stringify(&o["file"]));
    assert!(state.add_file(&t_stub, Some("Model"), "2026-01-01T00:00:00Z").is_some());

    // csv() / openingsCsv(): name, text, mime
    assert_eq!(state.csv_text(&t_stub), o["saved"][0]["text"].as_str().unwrap_or(""));
    assert_eq!(state.openings_text(&m, &t_stub), o["saved"][1]["text"].as_str().unwrap_or(""));
    assert_eq!(state.csv_name(), o["saved"][0]["name"].as_str().unwrap_or(""));
    assert_eq!(state.openings_name(), o["saved"][1]["name"].as_str().unwrap_or(""));
    assert_eq!(o["saved"][0]["mime"].as_str(), Some(CSV_MIME));
    assert_eq!(o["saved"][1]["mime"].as_str(), Some(CSV_MIME));

    // paint(): one row picked and selected
    let mut s = PanelState::new(&m, "Tower 60 percent.rvt", "metric", true);
    let ids = row_ids(&s);
    s.pick = vec![ids[0].clone()];
    s.sel = Some(ids[0].clone());
    let p = s.paint(&m);
    let pj = json!({
        "colors": p.colors.iter().map(|(id, c)| json!([id, c.to_vec()])).collect::<Vec<_>>(),
        "hidden": p.hidden,
        "lit": p.lit,
    });
    assert!(close(&pj, &o["paintOne"]), "paintOne {pj}");
    // two rows picked, none selected
    s.pick = vec![ids[0].clone(), ids[ids.len() - 1].clone()];
    s.sel = None;
    let p = s.paint(&m);
    let pj = json!({
        "colors": p.colors.iter().map(|(id, c)| json!([id, c.to_vec()])).collect::<Vec<_>>(),
        "hidden": p.hidden,
        "lit": p.lit,
    });
    assert!(close(&pj, &o["paintTwo"]), "paintTwo {pj}");
}

#[test]
fn panel_render_matches_the_js() {
    let o = oracle();
    let m = model();
    let existing = existing_for(&m);
    let names = names();
    let src = want(r#"{"kind":"rvt","release":"2024","boxes":3,"fabric":true,"elements":8}"#);
    let state = PanelState::new(&m, "Tower 60 percent.rvt", "metric", true);
    let mut s = state.clone();
    let ids = row_ids(&s);
    s.pick = vec![ids[0].clone()];
    s.sel = Some(ids[0].clone());
    let host = Host {
        file_name: "Tower 60 percent.rvt",
        source: Some(&src),
        booleans: Some(false),
        existing: &existing,
        names: &names,
        app: Some("Model"),
        made: "2026-01-01T00:00:00Z",
    };
    let rec = Rec::new();
    let _view = s.render_view(&m, &host, &|k, v| rec.t(k, v));
    let log = Value::Array(rec.take());
    assert_eq!(stringify(&log), stringify(&o["renderLog"]));

    // the table body of the initial state (all rows picked, no selection)
    let full = PanelState::new(&m, "Tower 60 percent.rvt", "metric", true);
    let host_full = Host {
        file_name: "Tower 60 percent.rvt",
        source: Some(&src),
        booleans: Some(false),
        existing: &existing,
        names: &names,
        app: Some("Model"),
        made: "2026-01-01T00:00:00Z",
    };
    let rec2 = Rec::new();
    let view_full = full.render_view(&m, &host_full, &|k, v| rec2.t(k, v));
    assert_eq!(stringify(&body_json(&view_full)), stringify(&o["body"]));
    assert!(view_full.compare_visible);
    assert_eq!(view_full.n, 15);
    assert_eq!(view_full.elements, 7.0);
    assert_eq!(view_full.drawable, 7);
    assert_eq!(view_full.capped, 1);
    assert_eq!(view_full.boxes, 1.0);
    assert_eq!(view_full.names, vec!["Tower", "Tower 60 percent"]);
    assert!(view_full.all_on && view_full.some_on);
    assert!(view_full.csv_enabled && view_full.openings_available && view_full.add_enabled);
    assert_eq!(view_full.count_text, t_stub("mt.count", &json!({"n": 15, "rows": 7})));
    assert_eq!(view_full.over, false);

    // selected row's class and aria-selected
    let mut sel = PanelState::new(&m, "Tower 60 percent.rvt", "metric", true);
    let sids = row_ids(&sel);
    let rec3 = Rec::new();
    assert!(sel.select_row(Some(&sids[1]), true, &|k, v| rec3.t(k, v)));
    let host_sel = Host {
        file_name: "Tower 60 percent.rvt",
        source: Some(&src),
        booleans: Some(false),
        existing: &existing,
        names: &names,
        app: Some("Model"),
        made: "2026-01-01T00:00:00Z",
    };
    let rec4 = Rec::new();
    let view_sel = sel.render_view(&m, &host_sel, &|k, v| rec4.t(k, v));
    assert_eq!(stringify(&body_json(&view_sel)), stringify(&o["bodySelected"]));

    // imperial, view3d off, no source, booleans true
    let imperial = PanelState::new(&m, "Tower.ifc", "imperial", false);
    assert_eq!(imperial.units, "imperial");
    assert_eq!(imperial.name, "Tower");
    assert!(!imperial.show3d);
    let host_imp = Host {
        file_name: "Tower.ifc",
        source: None,
        booleans: Some(true),
        existing: &existing,
        names: &names,
        app: Some("Model"),
        made: "2026-01-01T00:00:00Z",
    };
    let rec5 = Rec::new();
    let view_imp = imperial.render_view(&m, &host_imp, &|k, v| rec5.t(k, v));
    assert_eq!(stringify(&Value::Array(rec5.take())), stringify(&o["imperialLog"]));
    assert_eq!(stringify(&body_json(&view_imp)), stringify(&o["imperialBody"]));
    assert_eq!(imperial.csv_text(&t_stub), o["imperialSaved"][0]["text"].as_str().unwrap_or(""));
    assert_eq!(imperial.csv_name(), o["imperialSaved"][0]["name"].as_str().unwrap_or(""));
    assert_eq!(view_imp.source_note, None);
    assert_eq!(view_imp.booleans_note, None);
    assert!(view_imp.drawable_exists);
    assert!(!view_imp.show3d);
    assert_eq!(view_imp.view_show_label.as_deref(), Some("mt.view.show"));
    assert_eq!(view_imp.capped_note, None);
}

#[test]
fn panel_selection_and_picked_part() {
    let o = oracle();
    let m = model();
    let mut s = PanelState::new(&m, "Tower 60 percent.rvt", "metric", true);
    let ids = row_ids(&s);
    s.filter = "nomatch-zzz".to_string();
    let focus = s.select_row(Some(&ids[0]), true, &t_stub);
    assert!(focus, "select with focus on a selected row asks the view to focus");
    assert_eq!(s.sel.as_deref(), Some(ids[0].as_str()));
    assert_eq!(s.filter, o["selectClearsFilter"]["filter"].as_str().unwrap_or(""));
    assert_eq!(s.sel.as_deref(), o["selectClearsFilter"]["sel"].as_str());
    let focus = s.select_row(None, true, &t_stub);
    assert!(!focus);
    assert_eq!(s.sel, None);
    assert_eq!(o["selectNull"]["sel"], Value::Null);

    // pickedPart in type grouping: e1's single row; an unknown id clears the selection
    let mut s = PanelState::new(&m, "Tower 60 percent.rvt", "metric", true);
    s.picked_part(Some(&Value::from("e1")), &t_stub);
    assert_eq!(s.sel.clone(), o["pickPartType"][0].as_str().map(str::to_string));
    s.picked_part(Some(&Value::from("missing")), &t_stub);
    assert_eq!(s.sel, None);
    assert_eq!(o["pickPartMissing"][0], Value::Null);
    s.picked_part(None, &t_stub);
    assert_eq!(s.sel, None);

    // material grouping: a layered wall is in three rows, cycling in order
    let mut s = PanelState::new(&m, "Tower 60 percent.rvt", "metric", true);
    s.by = "material".to_string();
    s.regroup(&m);
    assert_eq!(stringify(&json!(row_ids(&s))), stringify(&o["materialRows"]));
    let mut seq: Vec<Value> = Vec::new();
    for _ in 0..4 {
        s.picked_part(Some(&Value::from("e1")), &t_stub);
        seq.push(json!(s.sel.clone()));
    }
    assert_eq!(stringify(&Value::Array(seq)), stringify(&o["pickPartMaterial"]["seq"]));
    assert_eq!(json!(s.sel.clone()), o["pickPartMaterial"]["sel"]);

    // empty pick: no file, add refuses; set_pick/pick_all mark touched
    s.pick.clear();
    assert_eq!(s.file(&t_stub, Some("Model"), "2026-01-01T00:00:00Z"), Value::Null);
    assert_eq!(o["emptyFile"], Value::Null);
    assert!(s.add_file(&t_stub, Some("Model"), "2026-01-01T00:00:00Z").is_none());
    assert_eq!(o["emptyAdd"], Value::Null);
    s.touched = false;
    s.set_pick(&ids[0], false); // not picked; still touched
    assert!(s.touched);
    let n0 = s.pick.len();
    s.set_pick(&ids[0], true);
    assert!(s.is_picked(&ids[0]));
    assert_eq!(s.pick.len(), n0 + 1);
    let shown = s.shown_indices(&t_stub);
    s.pick_all(true, &shown);
    assert!(shown.iter().all(|&i| s.is_picked(&row_ids(&s)[i])));
    s.pick_all(false, &shown);
    assert!(shown.iter().all(|&i| !s.is_picked(&row_ids(&s)[i])));
}

#[test]
fn panel_stems_names_and_notes() {
    let o = oracle();
    let m = model();
    let existing = existing_for(&m);
    let names = names();
    let mut s = PanelState::new(&m, "Tower.ifc", "imperial", false);
    s.name = "  My Model / v2!  ".to_string();
    assert_eq!(s.csv_name(), o["stemSaved"][0].as_str().unwrap_or(""));
    s.name = "x".repeat(70);
    assert_eq!(s.csv_name(), o["stemSaved"][1].as_str().unwrap_or(""));
    s.name = String::new();
    assert_eq!(s.csv_name(), o["stemSaved"][2].as_str().unwrap_or(""));
    s.name = "   ".to_string();
    assert_eq!(s.csv_name(), o["stemFallback"].as_str().unwrap_or(""));

    // .rvt without fabric or release
    let src2 = want(r#"{"kind":"rvt","boxes":1,"elements":4,"fabric":false}"#);
    let host = Host {
        file_name: "Tower.ifc",
        source: Some(&src2),
        booleans: Some(true),
        existing: &existing,
        names: &names,
        app: Some("Model"),
        made: "2026-01-01T00:00:00Z",
    };
    let rec = Rec::new();
    let _ = s.render_view(&m, &host, &|k, v| rec.t(k, v));
    let rvt: Vec<Value> = rec.take().into_iter().filter(|x| x[0].as_str().unwrap_or("").starts_with("mt.rvt")).collect();
    assert_eq!(stringify(&Value::Array(rvt)), stringify(&o["rvtNoFabric"]));
}

#[test]
fn panel_over_max_items_and_no_drawable() {
    let o = oracle();
    let big = big_model();
    let s = PanelState::new(&big, "Big.ifc", "metric", false);
    let file = s.file(&t_stub, Some("Model"), "2026-01-01T00:00:00Z");
    let n = file.get("items").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
    assert_eq!(n as f64, o["over"]["n"].as_f64().unwrap_or(-1.0));
    assert!(s.add_file(&t_stub, Some("Model"), "2026-01-01T00:00:00Z").is_none());
    assert_eq!(o["over"]["add"], Value::Null);
    let host = Host {
        file_name: "Big.ifc",
        source: None,
        booleans: Some(true),
        existing: &[],
        names: &[],
        app: Some("Model"),
        made: "2026-01-01T00:00:00Z",
    };
    let rec = Rec::new();
    let view = s.render_view(&big, &host, &|k, v| rec.t(k, v));
    assert!(view.over && view.count_warn);
    assert!(!view.add_enabled && view.csv_enabled && view.openings_available);
    let over_entry = o["over"]["tail"][0].clone();
    let var = over_entry.get(1).cloned().unwrap_or(Value::Null);
    assert_eq!(view.count_text, t_stub("mt.over", &var));
    assert!(!s.csv_text(&t_stub).is_empty());

    // no drawable elements: the mesh-less model, view3d off
    let mut m = model();
    if let Some(els) = m.get_mut("elements").and_then(Value::as_array_mut) {
        for e in els.iter_mut() {
            if let Some(o) = e.as_object_mut() {
                o.insert("mesh".to_string(), Value::Null);
            }
        }
    }
    let s = PanelState::new(&m, "NoMesh.ifc", "metric", false);
    let host =
        Host { file_name: "NoMesh.ifc", source: None, booleans: None, existing: &[], names: &[], app: None, made: "2026-01-01T00:00:00Z" };
    let rec = Rec::new();
    let view = s.render_view(&m, &host, &|k, v| rec.t(k, v));
    assert!(!view.drawable_exists && view.drawable == 0);
    assert_eq!(view.view_show_label, None);
    assert!(!view.show3d);
    assert_eq!(o["noDrawable"]["viewShow"], Value::Bool(false));
    assert_eq!(o["noDrawable"]["stateShow3d"], Value::Bool(false));
    assert_eq!(view.n as f64, o["noDrawable"]["file"].as_f64().unwrap_or(-1.0));

    // DOOR filter
    let m = model();
    let mut s = PanelState::new(&m, "Tower.ifc", "metric", false);
    s.filter = "DOOR".to_string();
    let shown = s.shown_indices(&t_stub);
    let ids: Vec<String> =
        shown.iter().filter_map(|&i| s.rows.get(i)).map(|r| r.get("id").and_then(Value::as_str).unwrap_or("").to_string()).collect();
    assert_eq!(stringify(&json!(ids)), stringify(&o["filter"]["ids"]));
    let host =
        Host { file_name: "Tower.ifc", source: None, booleans: None, existing: &[], names: &[], app: None, made: "2026-01-01T00:00:00Z" };
    let rec = Rec::new();
    let _ = s.render_view(&m, &host, &|k, v| rec.t(k, v));
    let rows: Vec<Value> = rec.take().into_iter().filter(|x| x[0] == "mt.pick.row").collect();
    assert_eq!(stringify(&Value::Array(rows)), stringify(&o["filter"]["log"]));
}

#[test]
fn panel_fmt_and_hues() {
    let o = oracle();
    for pair in o["fmt"].as_array().cloned().unwrap_or_default() {
        let label = pair.get(0).and_then(Value::as_str).unwrap_or("");
        let exp = pair.get(1).and_then(Value::as_str).unwrap_or("");
        let v: f64 = label.parse().unwrap_or(f64::NAN);
        assert_eq!(fmt(v), exp, "{label}");
    }
    assert_eq!(fmt(f64::NAN), "NaN");
    assert_eq!(fmt(f64::INFINITY), "∞");
    assert_eq!(fmt(f64::NEG_INFINITY), "-∞");

    for h in o["hues"].as_array().cloned().unwrap_or_default() {
        let i = h.get("i").and_then(Value::as_u64).unwrap_or(0) as usize;
        let c = hue(i);
        assert!(close(&json!(c.to_vec()), h.get("rgb").unwrap_or(&Value::Null)), "hue {i}");
        assert_eq!(color_of(i), c);
        assert_eq!(css(c), h.get("css").and_then(Value::as_str).unwrap_or(""));
    }
    assert_eq!(css([0.793, 0.28700000000000003, 0.28700000000000003]), "rgb(202,73,73)");
}
