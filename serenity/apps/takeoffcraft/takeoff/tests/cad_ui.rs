//! `cadcount-ui.js`'s pure state against the drawing fixture (`tests/data/cadcount_cases.json`): the scoped refs, the
//! catalog and hidden layers, the block/shape/text counts, the new item's name and the planned marks.

use cc_takeoff::cad_ui::*;
use cc_takeoff::cadset::{BuildOpts, build_set};
use cc_takeoff::jv;
use serde_json::{Value, json};

fn model() -> Value {
    let cases: Value = serde_json::from_str(include_str!("data/cadcount_cases.json")).unwrap_or(Value::Null);
    cases.get("model").cloned().unwrap_or(Value::Null)
}

fn set() -> Value {
    build_set(&model(), &BuildOpts { name: "count.dwg", hash: "h", size: 10.0, format: "dwg", xrefs: &[] })
}

#[test]
fn the_dialog_counts_and_names_a_block() {
    let s = set();
    let mut d = CountDialog::new();
    assert!(d.count(&s, 0).is_none(), "no block picked yet");
    // SHELF-18X48: 3 found across the drawing, one left out on a hidden layer
    d.block = Some("shelf-18x48".into());
    d.scope = "drawing".into();
    let res = d.count(&s, 0).unwrap_or(Value::Null);
    assert_eq!(jv::num(res.get("total")), Some(3.0));
    assert_eq!(jv::num(res.get("hiddenSkipped")), Some(1.0));
    assert_eq!(d.name_for(&s, 0), "SHELF-18X48");
    d.variant = Some("".into());
    assert_eq!(d.name_for(&s, 0), "SHELF-18X48");
    d.variant = Some("x".into());
    assert_eq!(d.name_for(&s, 0), "SHELF-18X48 – x");
    // the catalog and hidden layers follow the scope
    d.variant = None;
    d.scope = "sheet".into();
    let cat = d.catalog(&s, 0);
    assert!(cat.get("blocks").and_then(Value::as_array).is_some_and(|b| !b.is_empty()));
    assert!(cat.get("shapes").and_then(Value::as_array).is_some_and(|b| !b.is_empty()));
    let hidden = d.hidden_layers(&s, 0);
    assert!(hidden.iter().any(|l| jv::str(l.get("name")) == Some("K-OLD")));
    // shape and text counts
    d.tab = "shape".into();
    d.shape_layer = "E-LITE".into();
    d.shape_type = "CIRCLE".into();
    let res = d.count(&s, 0).unwrap_or(Value::Null);
    assert!(jv::num(res.get("total")).unwrap_or(0.0) >= 1.0);
    assert_eq!(d.name_for(&s, 0), "E-LITE CIRCLE");
    d.tab = "text".into();
    d.scope = "drawing".into();
    d.text = "A3".into();
    let res = d.count(&s, 0).unwrap_or(Value::Null);
    assert_eq!(jv::num(res.get("total")), Some(6.0));
    assert_eq!(d.name_for(&s, 0), "A3");
    d.text = "  ".into();
    assert!(d.count(&s, 0).is_none());
}

#[test]
fn the_dialog_plans_new_marks_and_leaves_the_known_ones() {
    let s = set();
    let mut d = CountDialog::new();
    d.block = Some("shelf-18x48".into());
    d.scope = "drawing".into();
    let found = d.count(&s, 0).unwrap_or(Value::Null);
    let list = found.get("found").and_then(Value::as_array).cloned().unwrap_or_default();
    let plan = d.plan(&s, 0, &list, &[]);
    assert_eq!(plan.get("list").and_then(Value::as_array).map(Vec::len), Some(3));
    assert_eq!(jv::num(plan.get("already")), Some(0.0));
    assert!(
        plan.get("list")
            .and_then(Value::as_array)
            .and_then(|l| l.first())
            .and_then(|m| m.get("sheet"))
            .and_then(Value::as_str)
            .is_some_and(|k| k.starts_with("h:"))
    );
    // with the target's marks given, the same objects are not planned again
    let existing = plan.get("list").cloned().unwrap_or(Value::Array(Vec::new()));
    let again = d.plan(&s, 0, &list, existing.as_array().map(Vec::as_slice).unwrap_or(&[]));
    assert_eq!(jv::num(again.get("already")), Some(3.0));
    assert_eq!(again.get("list").and_then(Value::as_array).map(Vec::len), Some(0));
    // marks_of picks one item's marks
    let tk = json!({ "marks": [ { "item": "a" }, { "item": "b" }, { "item": "a" } ] });
    assert_eq!(CountDialog::marks_of(&tk, "a").len(), 2);
    assert_eq!(CountDialog::marks_of(&tk, "c").len(), 0);
}

#[test]
fn add_counted_makes_the_item_and_its_marks_in_one_undo_step() {
    use cc_takeoff::model::Takeoff;
    let o = |v: Value| v.as_object().cloned().unwrap_or_default();
    let mut t = Takeoff::default();
    let list = vec![json!({ "sheet": "h:0", "pts": [{ "x": 1, "y": 2 }] }), json!({ "sheet": "h:0", "pts": [{ "x": 3, "y": 4 }] })];
    let create = o(json!({ "name": "Shelves" }));
    let out = t.add_counted(None, Some(&create), &list, "Count 2 from the drawing: Shelves").unwrap_or(Value::Null);
    let item_id = jv::str(out.get("item")).unwrap_or("").to_string();
    assert!(!item_id.is_empty());
    assert_eq!(out.get("ids").and_then(Value::as_array).map(Vec::len), Some(2));
    let items = t.state.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].get("type"), Some(&json!("count")));
    assert_eq!(items[0].get("name"), Some(&json!("Shelves")));
    assert_eq!(t.marks().len(), 2);
    // one undo step takes both the new item and its marks back
    assert!(t.undo().is_some());
    assert_eq!(t.state.get("items").and_then(Value::as_array).map(Vec::len), Some(0));
    assert_eq!(t.marks().len(), 0);
    // into an existing count item
    let outlets = o(json!({ "name": "Outlets", "type": "count" }));
    let id = t.add_item(&outlets).unwrap_or(None).unwrap_or_default();
    let out2 = t.add_counted(Some(&id), None, &list, "Count 2 from the drawing: Outlets").unwrap_or(Value::Null);
    assert_eq!(out2.get("item"), Some(&json!(id)));
    assert_eq!(t.marks().len(), 2);
    // a linear item refuses count marks; an empty list adds nothing
    let wall = o(json!({ "name": "Wall", "type": "linear" }));
    let lin = t.add_item(&wall).unwrap_or(None).unwrap_or_default();
    assert!(t.add_counted(Some(&lin), None, &list, "x").is_err());
    let out3 = t.add_counted(None, Some(&create), &[], "x").unwrap_or(Value::Null);
    assert_eq!(out3.get("item"), Some(&Value::Null));
}

#[test]
fn shapes_inside_blocks_are_limited_to_the_sheet_and_layers_toggle() {
    use cc_takeoff::cadset::layer_shown;
    let s = set();
    let mut d = CountDialog::new();
    d.tab = "shape".into();
    d.shape_layer = "E-LITE".into();
    d.shape_type = "CIRCLE".into();
    d.inside = true;
    d.scope = "drawing".into();
    let all = d.count(&s, 0).unwrap_or(Value::Null);
    assert_eq!(jv::num(all.get("total")), Some(4.0), "the 3 circles on E-LITE plus the one inside the block");
    d.scope = "sheet".into();
    let sheet = d.count(&s, 0).unwrap_or(Value::Null);
    assert!(jv::num(sheet.get("total")).unwrap_or(0.0) <= 4.0, "the sheet only counts what it shows");
    // the layer panel
    let names = layer_names(&s, 0);
    assert!(names.iter().any(|n| n == "E-LITE") && names.iter().any(|n| n == "A-WALL"));
    let counts = layer_counts(&s, 0);
    assert!(counts.iter().any(|c| jv::str(c.get("name")) == Some("E-LITE") && jv::num(c.get("count")).unwrap_or(0.0) > 0.0));
    assert!(file_hidden(&s, "A-HIDDEN"));
    assert!(!file_hidden(&s, "A-WALL"));
    let cad = |v: &Value| v.get("cad").cloned().unwrap_or(Value::Null);
    assert!(!layer_shown(&cad(&s), "A-HIDDEN"));
    let hid = set_layer_override(&s, "A-HIDDEN", Some(true));
    assert!(layer_shown(&cad(&hid), "A-HIDDEN"));
    let back = set_layer_override(&hid, "A-HIDDEN", None);
    assert!(!layer_shown(&cad(&back), "A-HIDDEN"));
    let off = set_layer_override(&s, "E-LITE", Some(false));
    assert!(!layer_shown(&cad(&off), "E-LITE"));
    assert!(layer_shown(&cad(&s), "E-LITE"), "the original set is not changed");
    assert_eq!(file_state(&s, "A-HIDDEN"), "off");
    assert_eq!(file_state(&s, "K-OLD"), "frozen");
    assert_eq!(file_state(&s, "A-WALL"), "");
    assert!(!has_override(&s, "E-LITE"));
    assert!(has_override(&off, "E-LITE"));
}

#[test]
fn the_geometry_pick_tool_collects_picks_and_marks() {
    let s: Value = serde_json::from_str(include_str!("data/cadgeom_set.json")).unwrap_or(Value::Null);
    let mut g = GeomTool::new();
    g.refresh(&s, 0, "h:0");
    assert_eq!(g.items.len(), 14);
    assert!(g.sel.is_empty());
    // pick an object by clicking one of its points; a second click takes it out again
    let first = g.items.first().cloned().unwrap_or(Value::Null);
    let p = first.get("pts").and_then(Value::as_array).and_then(|a| a.first()).cloned().unwrap_or(json!({ "x": 0, "y": 0 }));
    g.click(&p, 2.0, false);
    let n = g.sel.len();
    assert!(n > 0);
    g.click(&p, 2.0, false);
    assert_eq!(g.sel.len(), n.saturating_sub(1));
    // a window takes everything inside it
    g.window(&json!({ "x": -1e6, "y": -1e6 }), &json!({ "x": 1e6, "y": 1e6 }), false);
    assert_eq!(g.sel.len(), 14);
    let m = g.marks("linear");
    assert!(jv::arr(m.get("list")).is_some_and(|l| !l.is_empty()));
    assert!(jv::num(g.totals("linear").get("len")).unwrap_or(0.0) > 0.0);
    // the active item's kind
    assert_eq!(GeomTool::kind_of(Some(&json!({ "type": "linear" }))), Some("linear"));
    assert_eq!(GeomTool::kind_of(Some(&json!({ "type": "area" }))), Some("area"));
    assert_eq!(GeomTool::kind_of(Some(&json!({ "type": "count" }))), None);
    // add the picked objects to a takeoff item in one undo step
    let o = |v: Value| v.as_object().cloned().unwrap_or_default();
    let mut t = cc_takeoff::model::Takeoff::default();
    let item = t.add_item(&o(json!({ "name": "Lines", "type": "linear" }))).unwrap_or(None).unwrap_or_default();
    let ids = g.add_marks(&mut t, "h:0", &item, "linear", "Take objects from the drawing: Lines", None).unwrap_or_default();
    assert!(!ids.is_empty());
    assert!(t.marks().iter().all(|mk| jv::str(mk.get("sheet")) == Some("h:0")));
    assert_eq!(t.marks().len(), ids.len());
    assert!(t.undo().is_some());
    assert_eq!(t.marks().len(), 0);
    // a layer panel change collects the sheet again and clears the pick
    g.click(&p, 2.0, false);
    let mut s2 = s.clone();
    if let Some(cad) = s2.get_mut("cad") {
        cad["layerOverride"] = json!({ "A-WALL": false });
    }
    g.refresh(&s2, 0, "h:0");
    assert!(g.sel.is_empty());
}
