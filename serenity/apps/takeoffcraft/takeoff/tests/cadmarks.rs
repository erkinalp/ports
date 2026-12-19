//! `cadmarks.js` against the JS module run under node on the same sheet set and refs (tests/data/cadmarks_*.json):
//! planMarks on the model sheet, on a layout through two viewports (one frozen layer, one twisted), across the whole
//! drawing (model objects on Model, paper objects on their layout), existing marks matched once by place, two objects on
//! top of each other kept as two, unplaced refs, and the key callback.

use cc_takeoff::cadmarks::*;
use cc_takeoff::jv;
use serde_json::{Value, json};

fn case() -> Value {
    serde_json::from_str(include_str!("data/cadmarks_case.json")).unwrap_or(Value::Null)
}
fn exp() -> Value {
    serde_json::from_str(include_str!("data/cadmarks_expected.json")).unwrap_or(Value::Null)
}
fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}
fn found() -> Vec<Value> {
    case().get("found").and_then(Value::as_array).cloned().unwrap_or_default()
}
fn existing() -> Vec<Value> {
    case().get("existing").and_then(Value::as_array).cloned().unwrap_or_default()
}
fn set() -> Value {
    case().get("set").cloned().unwrap_or(Value::Null)
}
fn n(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * 1.0f64.max(a.abs()).max(b.abs())
}

#[test]
fn planning_matches_the_js_oracle() {
    let s = set();
    let e = exp();
    let f = found();
    let tol = 0.25;
    let sheet0 = plan_marks(&s, 0, "sheet", &f, &[], tol);
    assert!(same(&sheet0, e.get("sheet0").unwrap_or(&Value::Null)), "model sheet differs: {}", jv::stringify(&sheet0));
    assert_eq!(sheet0.get("list").and_then(Value::as_array).map(Vec::len), Some(6));
    assert_eq!(n(&sheet0, "stacked"), 2.0, "the three objects at one point: two sit on another");
    assert_eq!(n(&sheet0, "unplaced"), 2.0, "the two paper-space refs are not on the model sheet");
    assert!(
        sheet0
            .get("list")
            .and_then(Value::as_array)
            .is_some_and(|a| a.iter().all(|m| m.get("sheet").and_then(Value::as_str) == Some("cadmarkhash:0")))
    );

    let sheet1 = plan_marks(&s, 1, "sheet", &f, &[], tol);
    assert!(same(&sheet1, e.get("sheet1").unwrap_or(&Value::Null)), "layout sheet differs: {}", jv::stringify(&sheet1));
    let li = sheet1.get("list").and_then(Value::as_array).cloned().unwrap_or_default();
    // a model object through the untwisted viewport: (100,50) → (150,90) → page (460,290)
    let first = li
        .first()
        .and_then(|m| m.get("pts"))
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    assert_eq!(first.first().and_then(Value::as_f64), Some(460.0));
    assert_eq!(first.get(1).and_then(Value::as_f64), Some(290.0));
    // the ref that only the twisted viewport shows
    let twisted = li.iter().find(|m| {
        m.get("pts")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_array)
            .and_then(|p| p.first())
            .and_then(Value::as_f64)
            .is_some_and(|x| close(x, 527.933_981_232_312_5))
    });
    assert!(twisted.is_some(), "a twisted viewport places the block where the sheet shows it: {}", jv::stringify(&sheet1));
    // the paper-space object sits directly on the sheet's toPage: (10,20) → (40,80)
    assert!(li.iter().any(|m| {
        let pt = m.get("pts").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_array).cloned().unwrap_or_default();
        pt.first().and_then(Value::as_f64) == Some(40.0) && pt.get(1).and_then(Value::as_f64) == Some(80.0)
    }));
    assert_eq!(n(&sheet1, "unplaced"), 3.0, "frozen layer, off-window model object, other layout");
    assert_eq!(n(&sheet1, "stacked"), 2.0);

    let drawing = plan_marks(&s, 1, "drawing", &f, &[], tol);
    assert!(same(&drawing, e.get("drawing").unwrap_or(&Value::Null)), "whole-drawing scope differs: {}", jv::stringify(&drawing));
    let dl = drawing.get("list").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(
        dl.iter().filter(|m| m.get("sheet").and_then(Value::as_str) == Some("cadmarkhash:0")).count(),
        6,
        "model objects land on Model"
    );
    assert_eq!(
        dl.iter().filter(|m| m.get("sheet").and_then(Value::as_str) == Some("cadmarkhash:1")).count(),
        1,
        "the layout's own object lands on its layout"
    );
    assert_eq!(n(&drawing, "unplaced"), 1.0, "the ref whose layout is not open");
}

#[test]
fn existing_marks_are_matched_once_and_stacking_is_reported() {
    let s = set();
    let e = exp();
    let f = found();
    let ex = existing();
    let tol = 0.25;
    let ex0 = plan_marks(&s, 1, "drawing", &f, &ex, tol);
    assert!(same(&ex0, e.get("existingSheet0").unwrap_or(&Value::Null)), "existing marks on drawing scope differ");
    assert_eq!(n(&ex0, "already"), 3.0);
    let ex1 = plan_marks(&s, 1, "sheet", &f, &ex, tol);
    assert!(same(&ex1, e.get("existingSheet1").unwrap_or(&Value::Null)), "existing marks on the layout differ");
    assert_eq!(n(&ex1, "already"), 2.0, "one mark at the point stands for one object (array and object pts both read)");
    assert_eq!(n(&ex1, "stacked"), 1.0, "the second of two new objects at one point is stacked");
    let one = plan_marks(&s, 1, "drawing", &f, &ex[2..3], tol);
    assert!(same(&one, e.get("existingOne").unwrap_or(&Value::Null)), "one existing mark differs");
    assert_eq!(n(&one, "already"), 1.0, "each existing mark is used once");
    assert_eq!(n(&one, "stacked"), 1.0);

    let keyed = plan_marks_with_key(&s, 0, "sheet", &f, &[], tol, &|i| format!("k{}", jv::to_string(Some(i))));
    assert!(same(&keyed, e.get("keyed").unwrap_or(&Value::Null)), "the key callback differs");
    assert!(
        keyed.get("list").and_then(Value::as_array).is_some_and(|a| a.iter().all(|m| m.get("sheet").and_then(Value::as_str) == Some("k0")))
    );

    let none = plan_marks(&s, 9, "sheet", &f, &[], tol);
    assert!(same(&none, e.get("noSheet").unwrap_or(&Value::Null)), "no such sheet leaves every ref unplaced");
    assert_eq!(n(&none, "unplaced"), 8.0);
}

#[test]
fn placement_and_the_viewport_matrix() {
    let s = set();
    let sheets = s.get("cad").and_then(|c| c.get("sheets")).and_then(Value::as_array).cloned().unwrap_or_default();
    let model = sheets.first().cloned().unwrap_or(Value::Null);
    let layout = sheets.get(1).cloned().unwrap_or(Value::Null);
    let v1 = layout.get("viewports").and_then(Value::as_array).and_then(|a| a.first()).cloned().unwrap_or(Value::Null);
    let v2 = layout.get("viewports").and_then(Value::as_array).and_then(|a| a.get(1)).cloned().unwrap_or(Value::Null);
    assert_eq!(vp_matrix(&v1), [1.0, 0.0, 0.0, 1.0, 50.0, 40.0]);
    let m2 = vp_matrix(&v2);
    assert!(close(m2[0], 0.5f64.cos()) && close(m2[1], 0.5f64.sin()) && close(m2[2], -0.5f64.sin()) && close(m2[3], 0.5f64.cos()));
    let mut handles = std::collections::HashMap::new();
    handles.insert("A-WALL".to_string(), "20".to_string());
    handles.insert("A-FROZ".to_string(), "30".to_string());
    let ref_at = |x: f64, y: f64, layer: &str, space: &str| json!({ "x": x, "y": y, "layer": layer, "space": space });
    assert_eq!(place_ref(&model, &ref_at(3.0, 4.0, "A-WALL", "model"), &handles), Place::Point { x: 106.0, y: 58.0 });
    assert_eq!(place_ref(&model, &ref_at(3.0, 4.0, "A-WALL", "layout:L1"), &handles), Place::None);
    assert_eq!(place_ref(&layout, &ref_at(10.0, 20.0, "A-WALL", "layout:L1"), &handles), Place::Point { x: 40.0, y: 80.0 });
    assert_eq!(place_ref(&layout, &ref_at(0.0, 0.0, "A-FROZ", "model"), &handles), Place::Hidden, "frozen in the first viewport");
    assert_eq!(place_ref(&layout, &ref_at(0.0, 0.0, "A-WALL", "model"), &handles), Place::Point { x: 160.0, y: 140.0 });
    assert_eq!(place_ref(&layout, &ref_at(200.0, 200.0, "A-WALL", "model"), &handles), Place::None);
}
