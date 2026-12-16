//! The layer moves of CadCraft 0.15.0 (forward-port slice a), driven
//! end to end through the command line with a stub host.
//!
//! Where the expected values come from. The moves' own test in the reference (`tests/bin/test-cadcraft-layermove.mjs`)
//! types a few of these lines; where it asserts the same value the test says so. Everything else, the prompts and the
//! printed lines included, is from running the reference under Node: its `Engine` over its `Doc` with a stub host, the
//! same lines typed, the printed lines, prompts and drawing read back. In a log a line that begins `? ` is a prompt.
//! The hostile inputs not in such a run are this port's own.
//!
//! The catalog is the real files laid over each other as the app lays them: 0.5, 0.12.1, 0.14.0, 0.14.2, 0.15.0.

#![recursion_limit = "1024"]

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::entity::{Entity, Geo};
use cc_cad_geom::geom::Bounds;
use cc_cad_geom::pick::dist_to_entity;
use cc_engine::{Engine, Host, Lang};
use cc_geom::P2;
use serde_json::{Value, json};

#[derive(Default)]
struct Log {
    lines: Vec<String>,
    selection: Vec<u64>,
}

struct Stub(Rc<RefCell<Log>>);

impl Host for Stub {
    fn print(&mut self, s: &str) {
        self.0.borrow_mut().lines.push(s.into());
    }
    fn prompt(&mut self, s: &str) {
        if !s.is_empty() {
            self.0.borrow_mut().lines.push(format!("? {s}"));
        }
    }
    fn cursor(&self) -> Option<P2> {
        Some(P2::new(0.0, 0.0))
    }
    fn selection(&self) -> Vec<u64> {
        self.0.borrow().selection.clone()
    }
    fn set_selection(&mut self, ids: &[u64]) {
        self.0.borrow_mut().selection = ids.to_vec();
    }
    fn pick_at(&self, doc: &Doc, p: P2) -> Option<u64> {
        doc.entities().find(|e| dist_to_entity(e, p, Some(&doc.blocks)) < 0.1).and_then(|e| e.id)
    }
    fn pick_window(&self, _doc: &Doc, _w: &Bounds, _crossing: bool) -> Vec<u64> {
        Vec::new()
    }
    fn preview(&mut self, _ents: Vec<Entity>) {}
    fn zoom_extents(&mut self) {}
    fn zoom_window(&mut self, _a: P2, _b: P2, _exact: bool) {}
}

fn lang() -> Lang {
    let mut all = serde_json::Map::new();
    for text in [
        include_str!("../../../../assets/lang/cadcraft/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.12.1/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.14.0/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.14.2/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.15.0/en.json"),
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
    /// Layers 0, A (red) and Beta (yellow); two lines (1, 2) and an ellipse (3) on layer 0.
    fn new() -> H {
        let line = |id: u64| json!({ "id": id, "type": "line", "layer": "0", "x1": 0, "y1": id, "x2": 2, "y2": id });
        let mut d = Doc::new();
        d.load(&json!({
            "layers": [{ "name": "0" }, { "name": "A", "color": 1 }, { "name": "Beta", "color": 2 }],
            "entities": [line(1), line(2), { "id": 3, "type": "ellipse", "layer": "0", "cx": 0, "cy": 9, "rx": 2, "ry": 1, "rot": 0 }]
        }));
        let log = Rc::new(RefCell::new(Log::default()));
        H { eng: Engine::new(d, Box::new(Stub(Rc::clone(&log))), lang()), log }
    }
    fn with(sel: &[u64]) -> H {
        let h = H::new();
        h.log.borrow_mut().selection = sel.to_vec();
        h
    }
    fn ty(&mut self, lines: &[&str]) {
        for l in lines {
            self.eng.text(l);
        }
    }
    /// The log since the last call.
    fn log(&self) -> Vec<String> {
        std::mem::take(&mut self.log.borrow_mut().lines)
    }
    fn said(&self) -> Vec<String> {
        self.log().into_iter().filter(|l| !l.starts_with("? ")).collect()
    }
    fn sel(&self) -> Vec<u64> {
        self.log.borrow().selection.clone()
    }
    fn depth(&self) -> usize {
        self.eng.doc().undo_stack.len()
    }
    fn ent(&self, id: u64) -> Entity {
        self.eng.doc().get(id).cloned().unwrap_or_else(|| panic!("no object {id}"))
    }
    fn layers(&self) -> Vec<String> {
        self.eng.doc().entities().map(|e| e.layer_str().to_string()).collect()
    }
    /// `[x1, y1, x2, y2]` of line `id`.
    fn line(&self, id: u64) -> [f64; 4] {
        match self.ent(id).geo {
            Geo::Line(l) => [l.x1, l.y1, l.x2, l.y2],
            other => panic!("{id} is not a line: {other:?}"),
        }
    }
    fn lock(&self, layer: &str) {
        let patch = json!({ "locked": true });
        self.eng.doc_mut().change("lock", |d| d.set_layer(layer, patch.as_object().expect("object"), false)).expect("locked");
    }
    fn running(&self) -> bool {
        self.eng.running().is_some()
    }
}

// ---------------------------------------------------------------------------------------------- LAYMCH, COPYTOLAYER

#[test]
fn laymch_asks_until_it_has_a_layer() {
    let mut h = H::with(&[1, 2]);
    h.ty(&["LAYMCH", "?", "O", "", "N", "nope", "NEW", "x:y", "be"]);
    let target = "? Layer to move to: type its name, or [Object/Name/New] (? lists the layers):";
    assert_eq!(
        h.log(),
        [
            "Command: LAYMCH",
            "2 found",
            target,
            "0, A, Beta",
            target,
            "? Select an object on the target layer:",
            target,
            "? Enter layer name:",
            "There is no layer called nope.",
            target,
            "? Name of the new layer:",
            "x:y cannot be used as a layer name (it is empty, too long, or has one of < > / \\ \" : ; ? * | , = `).",
            target,
            "Moved 2 objects to Beta.",
        ]
    );
    assert_eq!(h.layers(), ["Beta", "Beta", "0"]);
    assert_eq!((h.depth(), h.sel()), (1, vec![1, 2]));
}

#[test]
fn laymch_new_layer_and_move_to_layer_alias() {
    // test-cadcraft-layermove.mjs "LAYMCH and COPYTOLAYER at the command line"
    let mut h = H::with(&[1, 2]);
    h.ty(&["LAYMCH", "a"]);
    assert_eq!(h.said().last().map(String::as_str), Some("Moved 2 objects to A."));
    h.ty(&["LAYMCH", "NEW", "Brand new"]);
    assert_eq!(h.layers(), ["Brand new", "Brand new", "0"]);
    assert_eq!(h.depth(), 2);
    h.eng.doc_mut().undo();
    assert!(!h.eng.doc().layers.contains_key("Brand new"));
    assert_eq!(h.layers(), ["A", "A", "0"]);
    h.lock("A");
    h.log.borrow_mut().selection = vec![1, 2, 3];
    h.log();
    h.ty(&["MOVETOLAYER", "Beta"]);
    assert_eq!(h.layers(), ["A", "A", "Beta"]);
    assert_eq!(h.said()[2..], ["Moved 1 object to Beta.", "2 objects are on locked layers and stayed where they were."]);
}

#[test]
fn laymch_pick_an_object_on_the_layer() {
    let mut h = H::with(&[1]);
    h.ty(&["LAYMCH", "NEW", "Top"]);
    h.log.borrow_mut().selection = vec![2];
    h.ty(&["LAYMCH", "OBJECT"]);
    assert!(h.eng.click(P2::new(1.0, 1.0), None, P2::new(1.0, 1.0)));
    assert_eq!(h.layers(), ["Top", "Top", "0"]);
}

#[test]
fn laymch_with_nothing_and_already_there() {
    let mut h = H::new();
    h.ty(&["LAYMCH", ""]);
    assert_eq!(h.log(), ["Command: LAYMCH", "? Select objects to move to another layer:", "Nothing is selected, so nothing was moved."]);
    let mut h = H::with(&[1]);
    h.ty(&["LAYMCH", "0"]);
    assert_eq!(h.said().last().map(String::as_str), Some("Everything selected is already on 0."));
    assert_eq!((h.depth(), h.sel()), (0, vec![1]));
}

#[test]
fn laymch_enter_and_escape_change_nothing() {
    let mut h = H::with(&[1]);
    h.ty(&["LAYMCH", ""]);
    assert!(!h.running());
    h.ty(&["LAYMCH", &"z".repeat(5000)]);
    assert!(h.running());
    assert!(h.log().iter().any(|l| *l == format!("There is no layer called {}.", "z".repeat(60))));
    h.eng.escape();
    assert_eq!((h.depth(), h.layers()), (0, vec!["0".to_string(); 3]));
}

#[test]
fn copytolayer_copies_in_place_and_selects_the_copies() {
    let mut h = H::with(&[1]);
    h.ty(&["COPYTOLAYER", "0"]);
    assert_eq!(
        h.log(),
        [
            "Command: COPYTOLAYER",
            "1 found",
            "? Layer to copy onto: type its name, or [Object/Name/New] (? lists the layers):",
            "Copied 1 object onto 0.",
        ]
    );
    assert_eq!((h.depth(), h.sel(), h.layers().len()), (1, vec![4], 4));
    assert_eq!(h.line(4), h.line(1));
    h.eng.doc_mut().undo();
    assert_eq!(h.layers().len(), 3);
}

// ---------------------------------------------------------------------------------------------- LAYDUP

#[test]
fn laydup_the_current_layer() {
    for line in [["LAYDUP", ""], ["DUPLICATELAYER", "0"]] {
        let mut h = H::new();
        h.ty(&line);
        assert_eq!(h.log(), ["Command: LAYDUP", "? Layer to duplicate <current>:", "Layer 0 copy made from 0: 3 objects copied."]);
        assert_eq!(h.depth(), 1);
        assert_eq!(h.layers(), ["0", "0", "0", "0 copy", "0 copy", "0 copy"]);
        h.eng.doc_mut().undo();
        assert!(!h.eng.doc().layers.contains_key("0 copy"));
    }
}

#[test]
fn laydup_an_unknown_layer() {
    let mut h = H::new();
    h.ty(&["LAYDUP", "zz"]);
    assert_eq!(h.said().last().map(String::as_str), Some("There is no layer called zz."));
    assert_eq!((h.depth(), h.running()), (0, false));
}
