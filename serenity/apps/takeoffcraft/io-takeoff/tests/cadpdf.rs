//! `cadpdf.js`: a drawing's sheets as a vector PDF (`cadSheetsPdf`) and the takeoff state remapped onto those pages
//! (`remapState`). The drawing is `cc_takeoff`'s `cadset` fixture (the model compiled to spaces and sheets), with a
//! text entity added so the page's real (searchable) text can be checked; the papers are read back with this
//! crate's reader: page count, page size and the text operators the writer emitted.

use cc_io_takeoff::cadpdf::{cad_sheet_labels, cad_sheets_pdf, remap_state};
use cc_io_takeoff::pdfread;
use cc_io_takeoff::stdfont;
use cc_takeoff::cadset::{BuildOpts, build_set};
use cc_takeoff::jv::Obj;
use cc_takeoff::model::{self, Takeoff};
use serde_json::{Value, json};

fn cases() -> Value {
    serde_json::from_str(include_str!("../../takeoff/tests/data/cadset_cases.json")).unwrap_or(Value::Null)
}
fn at<'a>(v: &'a Value, k: &str) -> &'a Value {
    v.get(k).unwrap_or(&Value::Null)
}
fn o(v: Value) -> Obj {
    v.as_object().cloned().unwrap_or_default()
}

/// The `<hex> Tj` codes of a WinAnsi text, as the writer emits them.
fn hex_of(s: &str) -> String {
    cc_io_takeoff::pdfmarks::win_ansi(s).chars().filter_map(stdfont::winansi).map(|b| format!("{b:02X}")).collect()
}
fn has_text(bytes: &[u8], s: &str) -> bool {
    let needle = format!("<{}> Tj", hex_of(s));
    bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
}

fn model_with_text() -> Value {
    let mut m = at(&cases(), "model").clone();
    let ents = m.get_mut("blocks").and_then(|b| b.get_mut(0)).and_then(|b| b.get_mut("entities")).and_then(Value::as_array_mut);
    if let Some(ents) = ents {
        ents.push(json!({
            "type": "TEXT", "handle": "TX1", "layer": "A-WALL",
            "insert": { "x": 0, "y": 0, "z": 0 }, "value": "KITCHEN COUNT", "height": 10
        }));
    }
    m
}

fn build(model: &Value, name: &str, hash: &str) -> Value {
    build_set(model, &BuildOpts { name, hash, size: 1234.0, format: "dwg", xrefs: &[] })
}

#[test]
fn the_cad_sheets_pdf() {
    let set = build(&model_with_text(), "house.dwg", "abc");
    let cad = at(&set, "cad");
    let sheets = at(cad, "sheets").as_array().cloned().unwrap_or_default();
    assert_eq!(sheets.len(), 3, "Model, K-101 and K-102");
    let kw = at(&sheets[1], "width").as_f64().unwrap_or(0.0);
    let kh = at(&sheets[1], "height").as_f64().unwrap_or(0.0);
    assert!((kw - 2592.0).abs() < 1e-6 && (kh - 1728.0).abs() < 1e-6, "K-101 is 36 x 24 in in points");
    assert_eq!(cad_sheet_labels(&set, &[0, 1, 2]), vec!["Model".to_string(), "K-101".to_string(), "K-102".to_string()]);
    assert_eq!(cad_sheet_labels(&set, &[1, 9]), vec!["K-101".to_string()]);

    // sheet K-101 is drawn as one PDF page: the sheet's size, its searchable text and the title block
    let made = cad_sheets_pdf(&set, &[1]);
    assert_eq!(made.pages, vec![1]);
    assert!(made.bytes.starts_with(b"%PDF-"));
    let doc = pdfread::open(&made.bytes).expect("the drawing's PDF reads back");
    let pages = pdfread::pages(&doc);
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].view, [0.0, 0.0, 2592.0, 1728.0]);
    assert!(has_text(&made.bytes, "KITCHEN COUNT"), "the drawing's text is real text in the PDF");

    // both sheets, in order; the model sheet is the drawing's own extents
    let both = cad_sheets_pdf(&set, &[0, 1]);
    assert_eq!(both.pages, vec![0, 1]);
    let doc = pdfread::open(&both.bytes).expect("two pages");
    let pages = pdfread::pages(&doc);
    assert_eq!(pages.len(), 2);
    let mw = at(&sheets[0], "width").as_f64().unwrap_or(0.0);
    let mh = at(&sheets[0], "height").as_f64().unwrap_or(0.0);
    assert!((pages[0].view[2] - mw).abs() < 1e-6 && (pages[0].view[3] - mh).abs() < 1e-6);
    assert!(has_text(&both.bytes, "KITCHEN COUNT"));

    // a missing sheet is skipped; no sheets, no pages
    assert!(cad_sheets_pdf(&set, &[99]).pages.is_empty());
    assert!(cad_sheets_pdf(&set, &[]).pages.is_empty());

    // a layer the panel turned off is not in the PDF
    let mut hidden = set.clone();
    if let Some(cad) = hidden.get_mut("cad") {
        cad["layerOverride"] = json!({ "A-WALL": false });
    }
    let off = cad_sheets_pdf(&hidden, &[1]);
    assert!(!has_text(&off.bytes, "KITCHEN COUNT"), "A-WALL off: the text is left out");
}

#[test]
fn the_remapped_state() {
    let mut t = Takeoff::default();
    t.add_file(&o(json!({ "hash": "abc", "name": "house.dwg", "size": 10, "pages": 2 })));
    let s0 = model::sheet_key("abc", 0.0);
    let s1 = model::sheet_key("abc", 1.0);
    t.set_scale(&s1, &json!({ "method": "preset", "preset": "a1/4", "ftPerUnit": 0.25, "label": "x", "cal": null }), None).unwrap();
    let wall = t.add_item(&o(json!({ "name": "Wall", "type": "linear", "unit": "LF" }))).unwrap().unwrap();
    t.add_mark(&o(json!({ "item": wall, "sheet": s1, "pts": [{ "x": 0, "y": 0 }, { "x": 10, "y": 0 }] }))).unwrap();
    t.add_mark(&o(json!({ "item": wall, "sheet": s0, "pts": [{ "x": 0, "y": 0 }, { "x": 10, "y": 0 }] }))).unwrap();
    let state = t.state.clone();

    // only K-101 drawn: its marks move to page 0, the Model's are left out, and its scale goes with it
    let one = remap_state(&state, "abc", &[1]);
    let marks = one.get("marks").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].get("sheet").and_then(Value::as_str), Some("abc:0"));
    let sheets = one.get("sheets").and_then(Value::as_object).cloned().unwrap_or_default();
    assert!(sheets.contains_key("abc:0") && !sheets.contains_key("abc:1"));
    assert_eq!(sheets.get("abc:0").and_then(|s| s.get("scale")).and_then(|s| s.get("ftPerUnit")).and_then(Value::as_f64), Some(0.25));
    assert_eq!(one.get("notes").and_then(Value::as_array).map(Vec::len), Some(0));

    // both drawn, in order: the keys stay
    let both = remap_state(&state, "abc", &[0, 1]);
    assert_eq!(both.get("marks").and_then(Value::as_array).map(Vec::len), Some(2));
    assert!(
        both.get("marks")
            .and_then(Value::as_array)
            .is_some_and(|m| m.iter().all(|m| m.get("sheet").and_then(Value::as_str).is_some_and(|s| s == "abc:0" || s == "abc:1")))
    );

    // no sheets drawn: nothing remains
    let none = remap_state(&state, "abc", &[]);
    assert_eq!(none.get("marks").and_then(Value::as_array).map(Vec::len), Some(0));
    assert!(none.get("sheets").and_then(Value::as_object).is_some_and(|s| s.is_empty()));

    // the takeoff itself is not changed
    assert_eq!(state, t.state);
    assert!(state.get("marks").and_then(Value::as_array).is_some_and(|m| m.len() == 2));
}
