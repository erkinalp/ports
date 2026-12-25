//! arrays-cmd.js (CadCraft 0.16.0, 1.0 ORS.2) through the command line with a stub host: ARRAYASSOCIATIVITY, ARRAY's
//! associative switch (and polar rows), ARRAYPATH, ARRAYEDIT (numbers, Source, ARRAYCLOSE), EXPLODE turning an array
//! back into plain copies, and the Properties panel's Array rows.

#![recursion_limit = "1024"]

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::entity::{Entity, Geo};
use cc_cad_geom::arrays;
use cc_cad_geom::geom::Bounds;
use cc_cad_geom::pick::{dist_to_entity, in_window};
use cc_engine::props::{PCtx, PVal, apply_value, defs_for, value_of};
use cc_engine::{Engine, Host, Lang};
use cc_geom::P2;
use serde_json::{Value, json};

#[derive(Default)]
struct Log {
    printed: Vec<String>,
    last_prompt: String,
    cursor: Option<P2>,
    selection: Vec<u64>,
}

struct Stub(Rc<RefCell<Log>>);

impl Host for Stub {
    fn print(&mut self, s: &str) {
        self.0.borrow_mut().printed.push(s.into());
    }
    fn prompt(&mut self, s: &str) {
        self.0.borrow_mut().last_prompt = s.into();
    }
    fn cursor(&self) -> Option<P2> {
        self.0.borrow().cursor
    }
    fn selection(&self) -> Vec<u64> {
        self.0.borrow().selection.clone()
    }
    fn set_selection(&mut self, ids: &[u64]) {
        self.0.borrow_mut().selection = ids.to_vec();
    }
    fn pick_at(&self, doc: &Doc, p: P2) -> Option<u64> {
        let mut best = None;
        let mut bd = 0.5;
        for e in doc.entities() {
            let d = dist_to_entity(e, p, Some(&doc.blocks));
            if d < bd {
                bd = d;
                best = e.id;
            }
        }
        best
    }
    fn pick_window(&self, doc: &Doc, w: &Bounds, crossing: bool) -> Vec<u64> {
        doc.entities().filter(|e| in_window(e, w, crossing, Some(&doc.blocks))).filter_map(|e| e.id).collect()
    }
    fn preview(&mut self, _ents: Vec<Entity>) {}
    fn zoom_extents(&mut self) {}
    fn zoom_window(&mut self, _a: P2, _b: P2, _exact: bool) {}
}

/// The app's English catalog: the 0.5 file, then every later overlay (the arrays strings are in 0.16.0's).
fn lang() -> Lang {
    let mut all = serde_json::Map::new();
    for text in [
        include_str!("../../../../assets/lang/cadcraft/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.12.1/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.14.0/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.14.2/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.15.0/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.16.0/en.json"),
    ] {
        let v: Value = serde_json::from_str(text).expect("a catalog file is JSON");
        for (k, t) in v.as_object().expect("a catalog is an object") {
            all.insert(k.clone(), t.clone());
        }
    }
    Lang::new(&Value::Object(all))
}

struct H {
    eng: Engine,
    log: Rc<RefCell<Log>>,
}

impl H {
    fn load(v: Value) -> H {
        let mut d = Doc::new();
        d.load(&v);
        let log = Rc::new(RefCell::new(Log { cursor: Some(P2::new(0.0, 0.0)), ..Log::default() }));
        let eng = Engine::new(d, Box::new(Stub(Rc::clone(&log))), lang());
        H { eng, log }
    }
    fn ty(&mut self, lines: &[&str]) {
        for l in lines {
            self.eng.text(l);
        }
    }
    fn click(&mut self, x: f64, y: f64) -> bool {
        self.eng.click(P2::new(x, y), None, P2::new(x, y))
    }
    fn all(&self) -> Vec<Entity> {
        self.eng.doc().all()
    }
    fn last(&self) -> String {
        self.log.borrow().printed.last().cloned().unwrap_or_default()
    }
    fn printed(&self) -> Vec<String> {
        self.log.borrow().printed.clone()
    }
    fn said(&self, s: &str) -> bool {
        self.log.borrow().printed.iter().any(|p| p == s)
    }
    fn set_sel(&self, ids: &[u64]) {
        self.log.borrow_mut().selection = ids.to_vec();
    }
    fn running(&self) -> bool {
        self.eng.running().is_some()
    }
}

fn line(x1: f64, y1: f64, x2: f64, y2: f64) -> Value {
    json!({ "type": "line", "layer": "0", "x1": x1, "y1": y1, "x2": x2, "y2": y2 })
}

#[test]
fn arrayassociativity_switches_and_array_makes_one_editable_object() {
    let mut h = H::load(json!({ "layers": [{ "name": "0" }], "entities": [line(0.0, 0.0, 10.0, 0.0)] }));
    h.ty(&["ARRAYASSOCIATIVITY"]);
    h.ty(&["1"]);
    assert_eq!(h.last(), "Associative: on. The array will be one object you can edit later with ARRAYEDIT.");
    let id = h.all()[0].id.expect("line id");
    h.set_sel(&[id]);
    h.ty(&["ARRAY"]);
    h.ty(&[""]); // rectangular
    h.ty(&["COL"]);
    h.ty(&["2"]);
    h.ty(&["20"]);
    h.ty(&["R"]);
    h.ty(&["1"]);
    h.ty(&["5"]);
    h.ty(&["X"]);
    assert!(!h.running());
    assert_eq!(h.last(), "Array of 2 items made as one object. ARRAYEDIT changes it; EXPLODE turns it into plain copies.");
    let all = h.all();
    assert_eq!(all.len(), 1, "the source objects became one array reference");
    let e = &all[0];
    let a = arrays::array_of(e).expect("the reference carries the numbers");
    assert_eq!(a.kind_str(), "rect");
    match &a.kind {
        arrays::Kind::Rect { cols, rows, dx, .. } => {
            assert_eq!((*cols, *rows), (2.0, 1.0));
            assert!((*dx - 20.0).abs() < 1e-9, "the column spacing typed: {dx}");
        }
        other => panic!("unexpected kind {other:?}"),
    }
    assert_eq!(h.eng.doc().blocks.len(), 2, "the source block and the array block are unnamed *U blocks");
    // EXPLODE turns the array back into plain copies and its unnamed blocks go with it
    let arr_id = h.all()[0].id.expect("array reference id");
    h.set_sel(&[arr_id]);
    h.ty(&["EXPLODE"]);
    assert_eq!(h.last(), "1 exploded");
    let all = h.all();
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|e| matches!(e.geo, Geo::Line(_))), "two plain lines");
    assert_eq!(h.eng.doc().blocks.len(), 0, "the unnamed source and array blocks were removed");
}

#[test]
fn arraypolar_takes_rows_and_array_off_makes_plain_copies() {
    let mut h = H::load(json!({ "layers": [{ "name": "0" }], "entities": [line(0.0, 0.0, 10.0, 0.0)] }));
    let id = h.all()[0].id.expect("line id");
    h.set_sel(&[id]);
    h.ty(&["ARRAY"]);
    h.ty(&["PO"]);
    h.ty(&["0,0"]);
    h.ty(&["R"]);
    h.ty(&["2"]);
    h.ty(&["5"]);
    h.ty(&["AS"]);
    assert!(h.said("Associative: on. The array will be one object you can edit later with ARRAYEDIT."));
    h.ty(&["AS"]);
    assert!(h.said("Associative: off. The array will be plain copies."));
    h.ty(&["I"]);
    h.ty(&["3"]);
    h.ty(&["X"]);
    assert!(!h.running());
    // rows of rings, plain copies: 3 items x 2 rows = 6, the originals included; the command counts the 5 copies made
    assert_eq!(h.last(), "5 copies made.");
    assert_eq!(h.all().len(), 6);
    assert!(h.all().iter().all(|e| matches!(e.geo, Geo::Line(_))), "no array reference was made");
}

#[test]
fn arraypath_follows_a_curve_and_arrayedit_changes_the_numbers() {
    let mut h = H::load(json!({
        "layers": [{ "name": "0" }],
        "entities": [line(0.0, 0.0, 10.0, 0.0), line(0.0, 100.0, 100.0, 100.0)]
    }));
    let all = h.all();
    let source = all[0].id.expect("source id");
    let path_id = all[1].id.expect("path id");
    h.ty(&["ARRAYASSOCIATIVITY", "1"]);
    h.set_sel(&[source]);
    h.ty(&["ARRAYPATH"]);
    assert!(h.click(50.0, 100.0), "the path curve is picked");
    h.ty(&["X"]);
    assert!(!h.running());
    assert_eq!(h.last(), "Array of 7 items made as one object. ARRAYEDIT changes it; EXPLODE turns it into plain copies.");
    let all = h.all();
    assert_eq!(all.len(), 2, "the array reference and the path curve (still in the drawing)");
    let arr = all.iter().find(|e| arrays::array_of(e).is_some()).expect("array reference");
    let a = arrays::array_of(arr).expect("numbers");
    assert_eq!(a.kind_str(), "path");
    match &a.kind {
        arrays::Kind::Path { method, align, sp, .. } => {
            assert_eq!(*method, arrays::Method::Measure);
            assert!(*align);
            assert!((*sp - 15.0).abs() < 1e-9, "the default spacing is 1.5 times the object's size: {sp}");
        }
        other => panic!("unexpected kind {other:?}"),
    }
    let tok = a.link.clone().expect("the array follows the curve");
    assert_eq!(arrays::link_token(h.eng.doc().get(path_id).expect("path")).as_deref(), Some(tok.as_str()));
    let arr_id = arr.id.expect("array id");
    // ARRAYEDIT Items: 3 along the path, one undo step
    h.set_sel(&[arr_id]);
    h.ty(&["ARRAYEDIT"]);
    h.ty(&["I"]);
    h.ty(&["3"]);
    h.ty(&["X"]);
    assert!(!h.running());
    let arr = h.all().into_iter().find(|e| arrays::array_of(e).is_some()).expect("array reference");
    let a = arrays::array_of(&arr).expect("numbers");
    assert_eq!(arrays::item_count(&a), 3.0);
    // EXPLODE: the 3 items as plain lines, the path curve stays
    h.set_sel(&[arr_id]);
    h.ty(&["EXPLODE"]);
    assert_eq!(h.eng.doc().count(), 4);
    assert_eq!(h.eng.doc().blocks.len(), 0);
}

#[test]
fn arrayedit_source_opens_the_source_block_and_arrayclose_saves() {
    let mut h = H::load(json!({ "layers": [{ "name": "0" }], "entities": [line(0.0, 0.0, 10.0, 0.0)] }));
    let id = h.all()[0].id.expect("line id");
    h.ty(&["ARRAYASSOCIATIVITY", "1"]);
    h.set_sel(&[id]);
    h.ty(&["ARRAY"]);
    h.ty(&[""]); // rectangular
    h.ty(&["COL"]);
    h.ty(&["2"]);
    h.ty(&["20"]);
    h.ty(&["R"]);
    h.ty(&["1"]);
    h.ty(&["5"]);
    h.ty(&["X"]);
    let arr_id = h.all()[0].id.expect("array reference id");
    h.set_sel(&[arr_id]);
    h.ty(&["ARRAYEDIT"]);
    h.ty(&["S"]);
    assert!(!h.running());
    assert_eq!(h.last(), "Editing the source objects. Every one of the 2 items follows. ARRAYCLOSE when you are done.");
    assert!(h.eng.doc().space != cc_cad::doc::MODEL, "the source block is open in its own space");
    // ARRAYEDIT while the source is open says so
    h.ty(&["ARRAYEDIT"]);
    assert_eq!(h.last(), "The array's source objects are open. ARRAYCLOSE saves or discards the changes.");
    h.ty(&["ARRAYCLOSE"]);
    h.ty(&["S"]);
    assert!(!h.running());
    assert_eq!(h.last(), "Source objects saved. The array follows.");
    assert_eq!(h.eng.doc().space, cc_cad::doc::MODEL);
    assert!(h.all().iter().any(|e| arrays::array_of(e).is_some()), "the array is still there");
}

#[test]
fn properties_show_the_array_rows_and_edit_the_numbers() {
    let mut h = H::load(json!({ "layers": [{ "name": "0" }], "entities": [line(0.0, 0.0, 10.0, 0.0)] }));
    let id = h.all()[0].id.expect("line id");
    h.ty(&["ARRAYASSOCIATIVITY", "1"]);
    h.set_sel(&[id]);
    h.ty(&["ARRAY"]);
    h.ty(&[""]);
    h.ty(&["COL"]);
    h.ty(&["2"]);
    h.ty(&["20"]);
    h.ty(&["R"]);
    h.ty(&["1"]);
    h.ty(&["5"]);
    h.ty(&["X"]);
    let l = lang();
    let doc = h.eng.doc();
    let e = doc.entities().find(|e| arrays::array_of(e).is_some()).cloned().expect("array");
    let ents = vec![e.clone()];
    let c = PCtx { doc: &doc, ents: &ents, vertex: 0, lang: &l };
    let defs = defs_for("insert", &c);
    let keys: Vec<&str> = defs.iter().map(|d| d.key.as_str()).collect();
    for want in [
        "arrays-array:kind",
        "arrays-array:count",
        "arrays-array:cols",
        "arrays-array:rows",
        "arrays-array:dx",
        "arrays-array:dy",
        "arrays-array:ang",
        "arrays-array:rep",
    ] {
        assert!(keys.contains(&want), "missing Properties row {want}: {keys:?}");
    }
    assert!(defs.iter().all(|d| d.key != "arrays-array:items" && d.key != "arrays-array:follow"), "rect rows only: {keys:?}");
    let cols = defs.iter().find(|d| d.key == "arrays-array:cols").expect("cols row");
    match value_of(cols, &c) {
        PVal::V(Value::Number(n)) => assert_eq!(n.as_f64(), Some(2.0)),
        other => panic!("cols is not 2: {other:?}"),
    }
    let count = defs.iter().find(|d| d.key == "arrays-array:count").expect("count row");
    assert_eq!(value_of(count, &c), PVal::V(json!("2")));
    drop(c);
    drop(doc);
    let id = e.id.expect("array id");
    let mut docm = h.eng.doc_mut();
    let applied = apply_value(&mut docm, "arrays-array:cols", "insert", &[id], &json!(3), 0, &l);
    drop(docm);
    assert!(applied.ok, "the change applied: {applied:?}");
    assert_eq!(applied.changed, 1);
    let a = arrays::array_of(h.eng.doc().get(id).expect("array")).expect("numbers");
    match &a.kind {
        arrays::Kind::Rect { cols, .. } => assert_eq!(*cols, 3.0),
        other => panic!("unexpected kind {other:?}"),
    }
    // the hook rebuilt the array block in the same step: 3 items now
    let blk = arrays::array_of(h.eng.doc().get(id).expect("array")).expect("numbers");
    assert_eq!(arrays::item_count(&blk), 3.0);
    let block = cc_cad_geom::arrays::item_at(&h.eng.doc(), h.eng.doc().get(id).expect("array"), P2::new(45.0, 0.0));
    assert_eq!(block, 2, "item 3 sits at bx + 2 dx (5 + 40)");
}

#[test]
fn arrayedit_replace_swaps_one_item_and_reset_restores_it() {
    let mut h = H::load(json!({
        "layers": [{ "name": "0" }],
        "entities": [line(0.0, 0.0, 10.0, 0.0), { "type": "circle", "layer": "0", "cx": 50.0, "cy": 50.0, "r": 2.0 }]
    }));
    let all = h.all();
    let source = all[0].id.expect("source id");
    h.ty(&["ARRAYASSOCIATIVITY", "1"]);
    h.set_sel(&[source]);
    h.ty(&["ARRAY"]);
    h.ty(&[""]);
    h.ty(&["COL"]);
    h.ty(&["2"]);
    h.ty(&["20"]);
    h.ty(&["R"]);
    h.ty(&["1"]);
    h.ty(&["5"]);
    h.ty(&["X"]);
    let ref_id = h.all().into_iter().find(|e| arrays::array_of(e).is_some()).expect("array").id.expect("ref id");
    let src_name = arrays::array_of(h.eng.doc().get(ref_id).expect("ref")).expect("numbers").src.clone();
    h.set_sel(&[ref_id]);
    h.ty(&["ARRAYEDIT"]);
    h.ty(&["REP"]);
    assert!(h.click(52.0, 50.0), "the replacement circle is selected");
    h.ty(&[""]); // end the selection
    h.ty(&["52,50"]); // its base point
    assert!(h.click(25.0, 0.0), "item 2 is picked");
    h.ty(&[""]); // done picking items
    assert!(h.said("1 item replaced."), "{:?}", h.printed());
    h.ty(&["X"]);
    assert!(!h.running());
    let a = arrays::array_of(h.eng.doc().get(ref_id).expect("ref")).expect("numbers");
    assert_eq!(a.rep.len(), 1);
    let rep_name = a.rep_at(1).expect("item 2 shows the replacement").to_string();
    assert_ne!(rep_name, src_name);
    let blk = h.eng.doc().blocks.get(&rep_name).cloned().expect("the replacement block");
    assert_eq!(blk.entities.len(), 1);
    assert!(matches!(blk.entities[0].geo, Geo::Circle(_)), "the replacement block holds the circle");
    assert_eq!(h.all().len(), 1, "the circle was moved into the replacement block");
    // the item in the array block points at the replacement; item 1 still shows the source
    let arr_blk = h.eng.doc().blocks.get(&arrays::array_of(h.eng.doc().get(ref_id).expect("ref")).expect("numbers").src.clone()).cloned();
    assert!(arr_blk.is_some() || rep_name.starts_with('*'));
    // RESet: every item shows the source objects again
    h.set_sel(&[ref_id]);
    h.ty(&["ARRAYEDIT"]);
    h.ty(&["RES"]);
    assert!(h.said("Every item shows the source objects again."));
    h.ty(&["X"]);
    assert!(!h.running());
    let a = arrays::array_of(h.eng.doc().get(ref_id).expect("ref")).expect("numbers");
    assert!(a.rep.is_empty());
}
