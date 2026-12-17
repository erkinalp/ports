//! `cadgeom.js` against the JS module run under node on the same drawing model and sheets (tests/data/cadgeom_*.json):
//! collectGeometry on the model sheet and on a layout with two viewports (frozen layer, clipping, each object once),
//! hitTest (nearest, inside a hatch, its hole, empty paper), inWindow, marksFor, totals and the layer override.

use cc_takeoff::cadgeom::*;
use cc_takeoff::jv;
use serde_json::{Value, json};

fn set() -> Value {
    serde_json::from_str(include_str!("data/cadgeom_set.json")).unwrap_or(Value::Null)
}
fn exp() -> Value {
    serde_json::from_str(include_str!("data/cadgeom_expected.json")).unwrap_or(Value::Null)
}
fn same(a: &Value, b: &Value) -> bool {
    jv::stringify(a) == jv::stringify(b)
}
fn items(v: &Value) -> Vec<Value> {
    v.get("items").and_then(Value::as_array).cloned().unwrap_or_default()
}
fn by_handle<'a>(list: &'a [Value], handle: &str) -> &'a Value {
    list.iter().find(|i| i.get("handle").and_then(Value::as_str) == Some(handle)).unwrap_or(&Value::Null)
}
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * 1.0f64.max(a.abs()).max(b.abs())
}
fn with_override(base: &Value, ov: Value) -> Value {
    let mut s = base.clone();
    if let Some(cad) = s.get_mut("cad").and_then(Value::as_object_mut) {
        cad.insert("layerOverride".into(), ov);
    }
    s
}

#[test]
fn geometry_matches_the_js_oracle() {
    let s = set();
    let e = exp();
    let model = collect_geometry(&s, 0);
    let got = model.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(got.len(), 14, "the 14 measurable objects on the model sheet");
    assert!(same(&model, e.get("model").unwrap_or(&Value::Null)), "model geometry differs from the JS oracle");
    let layout = collect_geometry(&s, 1);
    assert!(same(&layout, e.get("layout").unwrap_or(&Value::Null)), "layout geometry differs from the JS oracle");
    assert!(same(&collect_geometry(&s, 9), e.get("noSheet").unwrap_or(&Value::Null)), "no such sheet is empty");
    let lim = collect_geometry_limits(&s, 0, Some(&json!({ "items": 2 })));
    assert!(same(&lim, e.get("limits2").unwrap_or(&Value::Null)), "the items limit truncates");
    assert_eq!(lim.get("truncated"), Some(&Value::Bool(true)));

    // the skipped objects are listed by type, never dropped without a word
    assert!(same(
        model.get("skipped").unwrap_or(&Value::Null),
        &json!({ "AcDbProxyThing": 1, "WIPEOUT": 1, "POLYLINE_3D": 1 })
    ));
    assert!(same(
        layout.get("skipped").unwrap_or(&Value::Null),
        &json!({ "AcDbProxyThing": 2, "WIPEOUT": 2, "POLYLINE_3D": 2 })
    ));
    assert_eq!(layout.get("clipped").and_then(Value::as_f64), Some(6.0), "two viewports clip the three off-window shapes each");

    // only the layout's own border and the two layer-0 model lines (A-WALL frozen in the viewport) are taken once
    let li = items(&layout);
    let names: Vec<String> = li.iter().map(|i| i.get("handle").and_then(Value::as_str).unwrap_or("").to_string()).collect();
    assert_eq!(names, vec!["PB1", "L1", "MIR1"]);

    // exact geometry from the takeoff's own arithmetic
    let l1 = by_handle(&got, "L1");
    assert!(close(totals(&[l1.clone()], "linear").get("len").and_then(Value::as_f64).unwrap_or(0.0), 120.0));
    let a1 = by_handle(&got, "A1");
    let arc_len = totals(&[a1.clone()], "linear").get("len").and_then(Value::as_f64).unwrap_or(0.0);
    assert!(close(arc_len, 25.0 * core::f64::consts::PI), "a 90° arc of r 50 is 25π");
    let c1 = by_handle(&got, "C1");
    let c_len = totals(&[c1.clone()], "linear").get("len").and_then(Value::as_f64).unwrap_or(0.0);
    let c_area = totals(&[c1.clone()], "area").get("area").and_then(Value::as_f64).unwrap_or(0.0);
    assert!(close(c_len, 60.0 * core::f64::consts::PI) && close(c_area, 900.0 * core::f64::consts::PI), "circle r 30");
    let p1 = by_handle(&got, "P1");
    assert!(close(totals(&[p1.clone()], "linear").get("len").and_then(Value::as_f64).unwrap_or(0.0), 400.0));
    assert!(close(totals(&[p1.clone()], "area").get("area").and_then(Value::as_f64).unwrap_or(0.0), 10000.0));
    let p2 = by_handle(&got, "P2");
    let slot_len = totals(&[p2.clone()], "linear").get("len").and_then(Value::as_f64).unwrap_or(0.0);
    let slot_area = totals(&[p2.clone()], "area").get("area").and_then(Value::as_f64).unwrap_or(0.0);
    assert!(close(slot_len, 200.0 + 20.0 * core::f64::consts::PI), "slot perimeter 200 + 20π (bulge 1 kept)");
    assert!(close(slot_area, 2000.0 + 100.0 * core::f64::consts::PI), "slot area 2000 + 100π");
    let p3 = by_handle(&got, "P3");
    assert!(close(totals(&[p3.clone()], "linear").get("len").and_then(Value::as_f64).unwrap_or(0.0), 250.0));
    assert_eq!(p3.get("closed"), Some(&Value::Bool(false)));
    let h1 = by_handle(&got, "H1");
    assert_eq!(h1.get("holes").and_then(Value::as_array).map(Vec::len), Some(1), "the hatch keeps its hole");
    assert!(close(totals(&[h1.clone()], "area").get("area").and_then(Value::as_f64).unwrap_or(0.0), 9600.0));
    assert_eq!(h1.get("approx"), Some(&Value::Bool(false)));
    let e1 = by_handle(&got, "E1");
    assert_eq!(e1.get("approx"), Some(&Value::Bool(true)));
    let el_area = totals(&[e1.clone()], "area").get("area").and_then(Value::as_f64).unwrap_or(0.0);
    assert!((el_area - core::f64::consts::PI * 40.0 * 20.0).abs() < 1e-3 * el_area, "ellipse area within 0.001 %");
    assert_eq!(by_handle(&got, "S1").get("approx"), Some(&Value::Bool(true)));
    assert_eq!(by_handle(&got, "Q1").get("approx"), Some(&Value::Bool(true)), "a spline-fit polyline is only its frame");
    assert_eq!(by_handle(&got, "H2").get("approx"), Some(&Value::Bool(true)), "an edge hatch is approximate");
    // the -Z extrusion mirrors X (as the sheet compiler draws it)
    let mir = by_handle(&got, "MIR1");
    let mp = mir.get("pts").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(mp.first().and_then(|p| p.get("x")).and_then(Value::as_f64), Some(-10.0));
    assert_eq!(mp.first().and_then(|p| p.get("y")).and_then(Value::as_f64), Some(10.0));

    // the oracle objects (spline points, hatch loops)
    assert!(same(by_handle(&got, "S1"), e.get("spline").unwrap_or(&Value::Null)));
    assert!(same(by_handle(&got, "H1"), e.get("hatchH1").unwrap_or(&Value::Null)));
    assert!(same(by_handle(&got, "H2"), e.get("hatchH2").unwrap_or(&Value::Null)));
}

#[test]
fn picking_windows_marks_and_totals_match_the_js_oracle() {
    let s = set();
    let e = exp();
    let g = collect_geometry(&s, 0);
    let li = items(&g);
    let at = |x: f64, y: f64, tol: f64| hit_test(&li, &json!({ "x": x, "y": y }), tol);
    let line = at(60.0, 0.0, 1.0);
    assert_eq!(line.get("type").and_then(Value::as_str), Some("LINE"));
    assert!(same(&line, e.get("hitLine").unwrap_or(&Value::Null)));
    let slot = at(110.0, 410.0, 1.0);
    assert_eq!(slot.get("type").and_then(Value::as_str), Some("LWPOLYLINE"));
    assert_eq!(slot.get("pts").and_then(Value::as_array).and_then(|a| a.get(1)).and_then(|p| p.get("b")).and_then(Value::as_f64), Some(1.0));
    assert!(same(&slot, e.get("hitSlot").unwrap_or(&Value::Null)));
    let hatch = at(850.0, 650.0, 0.0001);
    assert_eq!(hatch.get("type").and_then(Value::as_str), Some("HATCH"));
    assert!(same(&hatch, e.get("hitHatch").unwrap_or(&Value::Null)));
    assert!(same(&at(830.0, 630.0, 0.0001), e.get("hitHole").unwrap_or(&Value::Null)), "not inside the hatch's hole");
    assert_eq!(at(1000.0, 1000.0, 1.0), Value::Null, "nothing on empty paper");

    let win = in_window(&li, &json!({ "x": -5.0, "y": 195.0 }), &json!({ "x": 105.0, "y": 305.0 }));
    assert_eq!(win.len(), 1, "a window round the square takes only the square");
    assert_eq!(win.first().and_then(|i| i.get("handle")).and_then(Value::as_str), Some("P1"));
    assert!(same(&Value::Array(win.clone()), &e.get("winSquare").unwrap_or(&Value::Null)));
    let all = in_window(&li, &json!({ "x": -100000.0, "y": -100000.0 }), &json!({ "x": 100000.0, "y": 100000.0 }));
    assert_eq!(all.len(), 14);
    assert!(same(&Value::Array(all), &e.get("winAll").unwrap_or(&Value::Null)));
    assert!(same(&totals(&win, "linear"), e.get("totWinLinear").unwrap_or(&Value::Null)));
    assert!(same(&totals(&win, "area"), e.get("totWinArea").unwrap_or(&Value::Null)));
    assert!(same(&totals(&li, "linear"), e.get("totAllLinear").unwrap_or(&Value::Null)));
    assert!(same(&totals(&li, "area"), e.get("totAllArea").unwrap_or(&Value::Null)));
    assert!(close(totals(&win, "linear").get("len").and_then(Value::as_f64).unwrap_or(0.0), 400.0));

    let lin = marks_for(&li, "linear");
    let ar = marks_for(&li, "area");
    assert!(same(&lin, e.get("marksLinear").unwrap_or(&Value::Null)), "linear marks differ");
    assert!(same(&ar, e.get("marksArea").unwrap_or(&Value::Null)), "area marks differ");
    assert_eq!(lin.get("skipped").and_then(|s| s.get("hatch")).and_then(Value::as_f64), Some(2.0));
    assert_eq!(lin.get("approx").and_then(Value::as_f64), Some(3.0));
    assert_eq!(ar.get("skipped").and_then(|s| s.get("open")).and_then(Value::as_f64), Some(6.0));
    assert_eq!(ar.get("list").and_then(Value::as_array).map(Vec::len), Some(8));
    assert_eq!(lin.get("list").and_then(Value::as_array).map(Vec::len), Some(12));
    // a closed linear mark repeats the first point (without a bulge) to close the run
    let slot_mark = lin
        .get("list")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find(|m| m.get("pts").and_then(Value::as_array).is_some_and(|p| p.len() == 5)));
    assert!(slot_mark.is_some(), "the closed slot's mark has its closing point");
    let pts = slot_mark.and_then(|m| m.get("pts")).and_then(Value::as_array).cloned().unwrap_or_default();
    let last = pts.last().cloned().unwrap_or(Value::Null);
    assert_eq!(last.get("x"), pts.first().and_then(|p| p.get("x")));
    assert_eq!(last.get("y"), pts.first().and_then(|p| p.get("y")));
    assert!(last.get("b").is_none(), "the closing point carries no bulge");
}

#[test]
fn the_layer_panel_overrides_the_file_both_ways() {
    let s = set();
    let e = exp();
    let hidden_on = collect_geometry(&with_override(&s, json!({ "A-HID": true })), 0);
    assert!(same(&hidden_on, e.get("overrideHidden").unwrap_or(&Value::Null)), "a hidden layer turned on");
    assert_eq!(items(&hidden_on).len(), 15);
    let wall_off = collect_geometry(&with_override(&s, json!({ "A-WALL": false })), 0);
    assert!(same(&wall_off, e.get("overrideWallOff").unwrap_or(&Value::Null)), "a shown layer turned off");
    assert_eq!(items(&wall_off).len(), 5);
}
