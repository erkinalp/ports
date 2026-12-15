//! The hole notes CadCraft 0.14.2 added (forward-port slice U3), driven end to end through the command line with a
//! stub host, one section for each command.
//!
//! Where the expected values come from. The reference's own test of these notes
//! (`tests/tools/cadcraft-test/holenote.mjs`) calls the model and the placing functions; it types no command. So the
//! prompts, the printed lines and the objects here come from running the reference itself under Node: its `Engine`
//! over its `Doc` with the stub host of `test-cadcraft.mjs`, the same lines typed and the same points clicked, the
//! printed lines and the drawing read back. Each test is one such run, typed here in the same order. Where
//! `holenote.mjs` asserts the same value the test says so; the two expectations that are this port's own (records the
//! reference throws on) say so too. The runs were made with the reference's "keys on objects" setting off, which is
//! the state of this port (see `cc_cad_geom::chamfernote`); the runs of a file that carries keys had it on.
//!
//! The catalog is the real files, laid over each other as the app lays them: the 0.5 words, then 0.12.1's, 0.14.0's
//! and 0.14.2's.

#![recursion_limit = "1024"]

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::entity::{Color, Entity, Geo, Mleader};
use cc_cad_geom::geom::Bounds;
use cc_cad_geom::pick::{dist_to_entity, in_window};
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

/// The app's English catalog: `en.json` (0.5), then the words 0.12.1, 0.14.0 and 0.14.2 added.
fn lang() -> Lang {
    let mut all = serde_json::Map::new();
    for text in [
        include_str!("../../../../assets/lang/cadcraft/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.12.1/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.14.0/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.14.2/en.json"),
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
    fn count(&self) -> usize {
        self.eng.doc().count()
    }
    fn printed(&self) -> Vec<String> {
        self.log.borrow().printed.clone()
    }
    /// The last `n` printed lines.
    fn tail(&self, n: usize) -> Vec<String> {
        let p = self.printed();
        p[p.len().saturating_sub(n)..].to_vec()
    }
    fn last(&self) -> String {
        self.log.borrow().printed.last().cloned().unwrap_or_default()
    }
    fn prompt(&self) -> String {
        self.log.borrow().last_prompt.clone()
    }
    fn sel(&self) -> Vec<u64> {
        self.log.borrow().selection.clone()
    }
    fn set_sel(&self, ids: &[u64]) {
        self.log.borrow_mut().selection = ids.to_vec();
    }
    fn undo_depth(&self) -> usize {
        self.eng.doc().undo_stack.len()
    }
    fn running(&self) -> bool {
        self.eng.running().is_some()
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9
}

fn circ(id: u64, x: f64, y: f64, r: f64, layer: &str) -> Value {
    json!({ "id": id, "type": "circle", "layer": layer, "cx": x, "cy": y, "r": r })
}

/// A plate: four holes of 6.5 at its corners and one of 12 in the middle on layer 0, a hole of 6.5 on layer B, and a
/// line (the drawing of `holenote.mjs`'s "placing and following", plus the line).
fn plate() -> H {
    H::load(json!({
        "layers": [{ "name": "0" }, { "name": "B" }],
        "entities": [
            circ(1, 10.0, 10.0, 3.25, "0"),
            circ(2, 40.0, 10.0, 3.25, "0"),
            circ(3, 10.0, 30.0, 3.25, "0"),
            circ(4, 40.0, 30.0, 3.25, "0"),
            circ(5, 25.0, 20.0, 6.0, "0"),
            circ(6, 5.0, 5.0, 3.25, "B"),
            { "id": 7, "type": "line", "layer": "0", "x1": 0, "y1": 50, "x2": 50, "y2": 50 }
        ]
    }))
}

fn xd_of(h: &H, id: u64) -> Option<Value> {
    h.eng.doc().get(id).and_then(|e| e.extra.get("xd").cloned())
}

fn key_of(h: &H, id: u64) -> String {
    h.eng.doc().get(id).and_then(|e| e.extra.get("key").and_then(Value::as_str).map(str::to_string)).unwrap_or_default()
}

/// The circles that have a key, by id.
fn keyed(h: &H) -> Vec<u64> {
    h.eng.doc().entities().filter(|e| matches!(e.geo, Geo::Circle(_)) && e.extra.contains_key("key")).filter_map(|e| e.id).collect()
}

fn entity(h: &H, id: u64) -> Entity {
    h.eng.doc().get(id).cloned().unwrap_or_else(|| panic!("no object {id}"))
}

fn leader(h: &H, id: u64) -> Mleader {
    match entity(h, id).geo {
        Geo::Mleader(m) => m,
        other => panic!("{id} is not a multileader: {other:?}"),
    }
}

/// The multileaders of the drawing, by id, in the drawing's order.
fn notes(h: &H) -> Vec<u64> {
    h.eng.doc().entities().filter(|e| matches!(e.geo, Geo::Mleader(_))).filter_map(|e| e.id).collect()
}

/// Note `id` says `text` and its leader runs through `pts`.
fn is(h: &H, id: u64, text: &str, pts: &[(f64, f64)]) {
    let m = leader(h, id);
    assert_eq!(m.s.as_deref(), Some(text), "note {id}");
    assert_eq!(m.pts.len(), pts.len(), "note {id}: {:?}", m.pts);
    for (g, w) in m.pts.iter().zip(pts) {
        assert!(near(g.x, w.0) && near(g.y, w.1), "note {id}: {:?} is not {pts:?}", m.pts);
    }
}

/// The values of a note's record under `app`, one for each row (the row's second cell).
fn record(h: &H, id: u64, app: &str) -> Value {
    let rows = xd_of(h, id).and_then(|x| x.get(app).and_then(Value::as_array).cloned()).unwrap_or_default();
    Value::Array(rows.iter().map(|r| r.get(1).cloned().unwrap_or(Value::Null)).collect())
}

fn set_mech(h: &H, v: Value) {
    h.eng.doc_mut().meta.insert("mech".into(), v);
}

/// Change a circle the way a grip or the Properties panel does: one change of the drawing.
fn set_circle(h: &H, id: u64, label: &str, f: impl FnOnce(&mut cc_cad::entity::Circle)) {
    let mut e = entity(h, id);
    match &mut e.geo {
        Geo::Circle(c) => f(c),
        other => panic!("{id} is not a circle: {other:?}"),
    }
    h.eng.doc_mut().change(label, |d| d.update(id, e)).expect("changed");
}
fn set_r(h: &H, id: u64, r: f64) {
    set_circle(h, id, "resize", |c| c.r = r);
}
fn set_c(h: &H, id: u64, cx: f64, cy: f64) {
    set_circle(h, id, "move", |c| (c.cx, c.cy) = (cx, cy));
}
fn radius(h: &H, id: u64) -> f64 {
    match entity(h, id).geo {
        Geo::Circle(c) => c.r,
        other => panic!("{id} is not a circle: {other:?}"),
    }
}

/// The wording a note is written with when the drawing has no note settings, as its record keeps it.
const SET: &str = "{\"h\":{\"ord\":\"cdp\",\"sep\":\" \",\"sym\":\"sym\",\"thru\":\"THRU\",\"up\":true},\"t\":{\"pitch\":false,\"dword\":\"sym\",\"sep\":\" \"}}";
const HN: &str = "CADCRAFT_HOLENOTE";
const P_HOLE: &str = "Select the hole (a circle) [Find equal: off/Several circles]:";
const P_HOLE_ON: &str = "Select the hole (a circle) [Find equal: on/Several circles]:";
const P_DEPTH: &str = "Depth (0 for through) <0>:";
const FIND_ON: &str = "Find equal is on: circles of the same size on the same layer are counted.";
const FIND_OFF: &str = "Find equal is off: the note counts one hole.";
const HALF_PI: &str = "1.5707963267948966";
const QUARTER_PI: &str = "0.7853981633974483";

// ---------------------------------------------------------------------------------------------------------------
// HOLENOTE (FP142.10)

/// One pick places the note on a leader that starts on the circle where it was picked, five text heights long; the
/// depth is asked with THRU as the default. A pick that is no circle says why and asks again. The circle gets a key
/// and the note's record names it; the key and the note are one undo step.
#[test]
fn holenote_places_the_diameter_and_thru_or_the_typed_depth_with_one_pick() {
    let mut h = plate();
    h.ty(&["HOLENOTE"]);
    assert_eq!(h.prompt(), P_HOLE);
    h.click(60.0, 60.0);
    h.click(20.0, 50.0);
    assert_eq!(h.prompt(), P_HOLE, "it asks again");
    h.click(13.25, 10.0);
    assert_eq!(h.prompt(), P_DEPTH);
    h.ty(&[""]);
    assert!(!h.running());
    assert_eq!(h.printed(), ["Command: HOLENOTE", "Nothing found there.", "That is not a circle.", "Hole note Ø6.5 THRU placed."]);
    assert_eq!(notes(&h), [8]);
    is(&h, 8, "Ø6.5 THRU", &[(13.25, 10.0), (25.75, 10.0)]);
    let (e, m) = (entity(&h, 8), leader(&h, 8));
    assert_eq!((m.dir, m.h, m.ww, m.ls), (Some(1.0), Some(2.5), None, None));
    assert_eq!(m.st.map(Value::Object), Some(json!({ "asz": 2.5, "dogleg": 2.5, "gap": 0.625 })));
    assert_eq!((e.layer.as_deref(), e.lt, e.lw), (Some("0"), None, None));
    // only the picked circle gets a key, and the note's record names it
    assert_eq!(keyed(&h), [1]);
    let key = key_of(&h, 1);
    assert!(key.len() == 11 && key.starts_with('n') && key.bytes().all(|b| b.is_ascii_alphanumeric()), "{key}");
    assert_eq!(
        xd_of(&h, 8),
        Some(
            json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, key], [1000, "h"], [1000, "0"], [1000, ""], [1000, "0"], [1070, 1], [1000, "0"], [1000, SET]] })
        )
    );
    assert_eq!(h.undo_depth(), 1, "the key and the note are one undo step");
    assert!(h.sel().is_empty());

    // a typed depth, picked at the top of the circle: the leader goes up
    h.ty(&["HN"]);
    h.click(10.0, 13.25);
    h.ty(&["12"]);
    assert_eq!(h.tail(2), ["Command: HOLENOTE", "Hole note Ø6.5 ↧12 placed."]);
    is(&h, 9, "Ø6.5 ↧12", &[(10.0, 13.25), (10.0, 25.75)]);
    assert_eq!(leader(&h, 9).dir, Some(1.0));
    assert_eq!(record(&h, 9, HN), json!(["HN1", key, "h", "12", "", "0", 1, HALF_PI, SET]));
    assert_eq!(h.undo_depth(), 2);
    // a depth below 0 is through; picked on the left the leader and its text go left
    h.ty(&["HN"]);
    h.click(6.75, 10.0);
    h.ty(&["-5"]);
    assert_eq!(h.tail(2), ["Command: HOLENOTE", "Hole note Ø6.5 THRU placed."]);
    is(&h, 10, "Ø6.5 THRU", &[(6.75, 10.0), (-5.75, 10.000000000000002)]);
    assert_eq!(leader(&h, 10).dir, Some(-1.0));
    // what is no number is asked again
    h.ty(&["HN"]);
    h.click(10.0, 6.75);
    h.ty(&["abc"]);
    assert_eq!(h.tail(2), ["Command: HOLENOTE", "Requires a number."]);
    assert_eq!(h.prompt(), P_DEPTH);
    h.ty(&["2.5"]);
    is(&h, 11, "Ø6.5 ↧2.5", &[(10.0, 6.75), (10.0, -5.75)]);
    assert_eq!(leader(&h, 11).dir, Some(1.0));
    // undo takes each note back, and with the first one the circle's key
    h.ty(&["U", "U", "U", "U"]);
    assert_eq!(h.count(), 7);
    assert!(keyed(&h).is_empty());
    // Enter at the first question ends the command
    h.ty(&["HOLENOTE", ""]);
    assert!(!h.running());
    assert_eq!(h.last(), "Command: HOLENOTE");
    assert_eq!((h.count(), h.undo_depth()), (7, 0));
}

/// Option F switches Find equal: the note then counts the circles of the same size on the same layer (four of the
/// five holes of 6.5: the one on layer B is not counted). `holenote.mjs` has the same text for the same plate.
#[test]
fn holenote_find_equal_counts_the_circles_of_one_size_on_one_layer() {
    let mut h = plate();
    h.ty(&["HOLENOTE", "F"]);
    assert_eq!(h.printed(), ["Command: HOLENOTE", FIND_ON]);
    assert_eq!(h.prompt(), P_HOLE_ON);
    h.click(13.25, 10.0);
    h.ty(&[""]);
    assert_eq!(h.printed(), ["Command: HOLENOTE", FIND_ON, "Hole note 4X Ø6.5 THRU placed."]);
    assert_eq!(record(&h, 8, HN).get(6), Some(&json!(4)));
    assert_eq!(keyed(&h), [1], "the counted circles get no key");
}

/// Option S takes several circles and makes one note for each size (same radius and layer), counting the circles of
/// that size, each leader starting at 45°; all the notes are one undo step. A selection made before the command is
/// taken as it is.
#[test]
fn holenote_several_circles_make_one_note_for_each_size() {
    let mut h = plate();
    h.ty(&["HOLENOTE", "S"]);
    assert_eq!(h.prompt(), "Select the circles: one note is made for each size:");
    h.ty(&[""]);
    assert_eq!(h.printed(), ["Command: HOLENOTE", "No circle was selected."]);
    assert_eq!(h.prompt(), P_HOLE);
    h.ty(&["S"]);
    // two holes of 6.5 on layer 0, the hole of 12, the hole of 6.5 on layer B, and the line
    for (x, y) in [(13.25, 10.0), (43.25, 10.0), (31.0, 20.0), (8.25, 5.0), (20.0, 50.0)] {
        h.click(x, y);
    }
    h.ty(&[""]);
    assert_eq!(h.prompt(), P_DEPTH);
    h.ty(&["3"]);
    assert_eq!(
        h.printed(),
        [
            "Command: HOLENOTE",
            "No circle was selected.",
            "Hole note 2X Ø6.5 ↧3 placed.",
            "Hole note Ø12 ↧3 placed.",
            "Hole note Ø6.5 ↧3 placed.",
        ]
    );
    assert_eq!(notes(&h), [8, 9, 10]);
    is(&h, 8, "2X Ø6.5 ↧3", &[(12.29809703885628, 12.29809703885628), (21.136931803688125, 21.13693180368812)]);
    is(&h, 9, "Ø12 ↧3", &[(29.242640687119284, 24.242640687119284), (38.08147545195113, 33.08147545195113)]);
    is(&h, 10, "Ø6.5 ↧3", &[(7.29809703885628, 7.298097038856279), (16.136931803688125, 16.13693180368812)]);
    let keys = [key_of(&h, 1), key_of(&h, 5), key_of(&h, 6)];
    assert_eq!(record(&h, 8, HN), json!(["HN1", keys[0], "h", "3", "", "0", 2, QUARTER_PI, SET]));
    assert_eq!(record(&h, 9, HN), json!(["HN1", keys[1], "h", "3", "", "0", 1, QUARTER_PI, SET]));
    assert_eq!(record(&h, 10, HN), json!(["HN1", keys[2], "h", "3", "", "0", 1, QUARTER_PI, SET]));
    for id in [8, 9, 10] {
        assert_eq!((leader(&h, id).dir, entity(&h, id).layer.as_deref()), (Some(1.0), Some("0")), "note {id}");
    }
    assert_eq!(keyed(&h), [1, 5, 6], "the first circle of each size");
    assert_eq!(h.undo_depth(), 1, "the three notes are one undo step");
    // noun-verb: the selection made before the command is the answer to "Select the circles"
    h.set_sel(&[3, 4, 7]);
    h.ty(&["HN", "S"]);
    assert_eq!(h.prompt(), P_DEPTH);
    h.ty(&[""]);
    assert_eq!(h.tail(3), ["Command: HOLENOTE", "3 found", "Hole note 2X Ø6.5 THRU placed."]);
    assert_eq!(notes(&h).len(), 4);
}

/// Words mode and the other order come from the drawing's note settings (`doc.meta.mech`, the reference's Mechanical
/// page), the decimals from there too; the leader is sized by the dimension settings and drawn with the current
/// layer, colour, linetype and lineweight. The note's record keeps the wording it was written with.
#[test]
fn holenote_writes_words_from_the_note_settings_and_draws_with_the_current_properties() {
    let mut h = plate();
    set_mech(&h, json!({ "hole": { "sym": "words", "ord": "dpc", "up": false }, "dec": 1 }));
    {
        let mut d = h.eng.doc_mut();
        for (k, v) in [("txt", 3.0), ("scale", 2.0), ("asz", 1.5), ("gap", 0.5)] {
            d.current.dim.insert(k.into(), json!(v));
        }
    }
    h.ty(&["HOLENOTE", "F"]);
    h.click(13.25, 10.0);
    h.ty(&["12.34"]);
    assert_eq!(h.printed(), ["Command: HOLENOTE", FIND_ON, "Hole note DIA 6.5 DEEP 12.3 4x placed."]);
    is(&h, 8, "DIA 6.5 DEEP 12.3 4x", &[(13.25, 10.0), (43.25, 10.0)]);
    let m = leader(&h, 8);
    assert_eq!((m.dir, m.h), (Some(1.0), Some(6.0)));
    assert_eq!(m.st.map(Value::Object), Some(json!({ "asz": 3, "dogleg": 3, "gap": 1 })));
    let low = "{\"h\":{\"ord\":\"dpc\",\"sep\":\" \",\"sym\":\"words\",\"thru\":\"THRU\",\"up\":false},\"t\":{\"pitch\":false,\"dword\":\"sym\",\"sep\":\" \"}}";
    assert_eq!(record(&h, 8, HN), json!(["HN1", key_of(&h, 1), "h", "12.34", "", "0", 4, "0", low]), "the depth is kept as typed");

    h.ty(&["HN", "F"]);
    assert_eq!(h.last(), FIND_OFF);
    set_mech(&h, json!({ "hole": { "sym": "words" } }));
    {
        let mut d = h.eng.doc_mut();
        d.current.layer = "B".into();
        d.current.color = Color::Str("#ff0000".into());
        d.current.linetype = Some("DASHED".into());
        d.current.lineweight = Some(0.5);
    }
    h.click(25.0, 26.0);
    h.ty(&["7"]);
    assert_eq!(h.last(), "Hole note DIA 12 DEEP 7 placed.");
    is(&h, 9, "DIA 12 DEEP 7", &[(25.0, 26.0), (25.000000000000004, 56.0)]);
    let (e, m) = (entity(&h, 9), leader(&h, 9));
    assert_eq!(
        (e.layer.as_deref(), e.color, e.lt, e.lw, m.dir, m.h),
        (Some("B"), Some(Color::Str("#ff0000".into())), Some(Some("DASHED".to_string())), Some(Some(0.5)), Some(1.0), Some(6.0))
    );
    let up = "{\"h\":{\"ord\":\"cdp\",\"sep\":\" \",\"sym\":\"words\",\"thru\":\"THRU\",\"up\":true},\"t\":{\"pitch\":false,\"dword\":\"sym\",\"sep\":\" \"}}";
    assert_eq!(record(&h, 9, HN), json!(["HN1", key_of(&h, 5), "h", "7", "", "0", 1, HALF_PI, up]));
}

/// The note follows its circle: resized, the diameter and the leader's start change; moved, both ends of the leader
/// move; each in the same undo step as the circle, so undo takes both back. (`holenote.mjs` asserts the same words
/// and leader ends for the same resize and move.) MOVE on the command line does the same. A placed note keeps the
/// wording it was written with when the settings change; another circle changes nothing; an erased circle leaves
/// the note as it is.
#[test]
fn holenote_follows_a_resized_and_a_moved_circle_and_undo_takes_both_back() {
    let mut h = plate();
    let q = 3.25 * core::f64::consts::FRAC_1_SQRT_2;
    h.ty(&["HOLENOTE", "F"]);
    h.click(10.0 + q, 10.0 + q);
    h.ty(&[""]);
    let placed = [(12.29809703885628, 12.29809703885628), (21.136931803688125, 21.13693180368812)];
    let bigger = [(12.82842712474619, 12.82842712474619), (21.667261889578036, 21.66726188957803)];
    let moved = [(22.82842712474619, 17.82842712474619), (31.667261889578036, 26.66726188957803)];
    assert_eq!(h.last(), "Hole note 4X Ø6.5 THRU placed.");
    is(&h, 8, "4X Ø6.5 THRU", &placed);
    assert_eq!(record(&h, 8, HN).get(7), Some(&json!(QUARTER_PI)));
    assert_eq!(h.undo_depth(), 1);

    set_r(&h, 1, 4.0);
    is(&h, 8, "4X Ø8 THRU", &bigger);
    assert_eq!(h.undo_depth(), 2, "the note changed in the circle's own step");
    assert_eq!(h.eng.doc().undo_stack.last().map(|s| s.ops.len()), Some(2), "the circle and the note");
    h.eng.doc_mut().undo();
    is(&h, 8, "4X Ø6.5 THRU", &placed);
    assert_eq!(radius(&h, 1), 3.25);
    h.eng.doc_mut().redo();
    is(&h, 8, "4X Ø8 THRU", &bigger);
    assert_eq!(radius(&h, 1), 4.0);

    set_c(&h, 1, 20.0, 15.0);
    is(&h, 8, "4X Ø8 THRU", &moved);
    assert_eq!(h.undo_depth(), 3);
    h.eng.doc_mut().undo();
    is(&h, 8, "4X Ø8 THRU", &bigger);

    h.set_sel(&[1]);
    h.ty(&["MOVE", "0,0", "10,5"]);
    assert_eq!(h.tail(2), ["Command: MOVE", "1 found"]);
    is(&h, 8, "4X Ø8 THRU", &moved);
    assert_eq!(h.undo_depth(), 3, "MOVE and the note are one step");
    h.ty(&["U"]);
    is(&h, 8, "4X Ø8 THRU", &bigger);

    // a placed note keeps its writing until UPDATENOTES
    set_mech(&h, json!({ "hole": { "sym": "words", "ord": "dpc", "up": false } }));
    set_r(&h, 1, 5.0);
    let big = [(13.535533905932738, 13.535533905932738), (22.374368670764582, 22.37436867076458)];
    is(&h, 8, "4X Ø10 THRU", &big);
    assert_eq!(h.undo_depth(), 3);
    // another circle changes nothing; an erased circle leaves the note as it is
    set_r(&h, 2, 9.0);
    is(&h, 8, "4X Ø10 THRU", &big);
    assert_eq!(h.undo_depth(), 4);
    h.set_sel(&[1]);
    h.ty(&["ERASE"]);
    is(&h, 8, "4X Ø10 THRU", &big);
    assert_eq!((h.count(), h.undo_depth()), (7, 5));
}

// ---------------------------------------------------------------------------------------------------------------
// THREADNOTE (FP142.11)

const P_THREAD: &str = "Select the circle of the thread [Find equal: off/Several circles]:";
const P_PICK: &str = "Number of the thread, or type the thread's text <1>:";
const P_NONE: &str = "No thread in the list fits this size: type the thread's text:";

fn last_note(h: &H) -> u64 {
    notes(h).last().copied().expect("a note")
}

/// A drawing of four circles: 6, 5, 200 (no thread is that large) and 5 again.
fn threads() -> H {
    H::load(json!({
        "layers": [{ "name": "0" }],
        "entities": [circ(1, 10.0, 10.0, 3.0, "0"), circ(2, 40.0, 10.0, 2.5, "0"), circ(3, 100.0, 100.0, 100.0, "0"), circ(4, 40.0, 40.0, 2.5, "0")]
    }))
}

/// The record of a thread note's wording (`{"h":…,"t":…}`) with the hole's THRU word and the thread group given.
fn set_with(thru: &str, t: &str) -> String {
    format!("{{\"h\":{{\"ord\":\"cdp\",\"sep\":\" \",\"sym\":\"sym\",\"thru\":\"{thru}\",\"up\":true}},\"t\":{t}}}")
}

/// One pick lists the metric coarse threads the circle can stand for (its own size as the thread's diameter, or its
/// tap drill); a number picks one, Enter the first, any other text is the thread's own text; then the depth. The
/// pitch and the words for the depth come from the note settings. A circle no thread fits asks for the text alone,
/// and nothing typed there ends the command. One run of the reference, typed in the same order.
#[test]
fn threadnote_lists_the_threads_near_the_circle_or_takes_a_typed_text() {
    let mut h = threads();
    h.ty(&["THREADNOTE"]);
    assert_eq!(h.prompt(), P_THREAD);
    h.click(13.0, 10.0);
    assert_eq!(h.printed(), ["Command: THREADNOTE", "Threads near this size: 1 M6"]);
    assert_eq!(h.prompt(), P_PICK);
    h.ty(&[""]);
    assert_eq!(h.prompt(), P_DEPTH);
    h.ty(&["12"]);
    assert_eq!(h.printed(), ["Command: THREADNOTE", "Threads near this size: 1 M6", "Thread note M6 ↧12 placed."]);
    assert!(!h.running());
    is(&h, 5, "M6 ↧12", &[(13.0, 10.0), (25.5, 10.0)]);
    let (e, m) = (entity(&h, 5), leader(&h, 5));
    assert_eq!((e.layer.as_deref(), m.dir, m.h), (Some("0"), Some(1.0), Some(2.5)));
    assert_eq!(m.st.map(Value::Object), Some(json!({ "asz": 2.5, "dogleg": 2.5, "gap": 0.625 })));
    let k1 = key_of(&h, 1);
    assert_eq!(
        xd_of(&h, 5),
        Some(
            json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, k1], [1000, "t"], [1000, "12"], [1000, "M6"], [1000, "1"], [1070, 1], [1000, "0"], [1000, SET]] })
        )
    );
    assert_eq!((h.undo_depth(), keyed(&h)), (1, vec![1]));

    // a circle of 5 is M5's own size and M6's tap drill; "2" picks the second
    h.ty(&["TN"]);
    h.click(42.5, 10.0);
    assert_eq!(h.last(), "Threads near this size: 1 M5, 2 M6");
    h.ty(&["2", ""]);
    assert_eq!(h.last(), "Thread note M6 THRU placed.");
    let k2 = key_of(&h, 2);
    assert_eq!(record(&h, 6, HN), json!(["HN1", k2, "t", "0", "M6", "1", 1, "0", SET]));

    // the pitch, the word for the depth and the separator from the settings; the answer is trimmed
    set_mech(&h, json!({ "thread": { "pitch": true, "dword": "words", "sep": ", " }, "hole": { "thru": "THRU ALL" } }));
    h.ty(&["TN"]);
    h.click(40.0, 12.5);
    h.ty(&[" 1 ", "8"]);
    assert_eq!(h.last(), "Thread note M5X0.8, DEEP 8 placed.");
    // a text that is no number of the list is the thread's own text: written in capitals, kept as typed, no pitch
    h.ty(&["TN"]);
    h.click(37.5, 10.0);
    h.ty(&["1/4-20 unc", ""]);
    assert_eq!(h.last(), "Thread note 1/4-20 UNC, THRU ALL placed.");
    let words = set_with("THRU ALL", "{\"pitch\":true,\"dword\":\"words\",\"sep\":\", \"}");
    assert_eq!(record(&h, 8, HN), json!(["HN1", k2, "t", "0", "1/4-20 unc", "0", 1, "3.141592653589793", words]));
    // a number past the list, and 0, are texts too
    h.ty(&["TN"]);
    h.click(40.0, 7.5);
    h.ty(&["9", ""]);
    assert_eq!(h.last(), "Thread note 9, THRU ALL placed.");
    h.ty(&["TN"]);
    h.click(40.0, 42.5);
    h.ty(&["0", ""]);
    assert_eq!(h.last(), "Thread note 0, THRU ALL placed.");

    // a circle of 200: no thread fits, so the text is asked without a list
    set_mech(&h, json!({}));
    h.ty(&["TN"]);
    h.click(200.0, 100.0);
    assert_eq!(h.last(), "Command: THREADNOTE");
    assert_eq!(h.prompt(), P_NONE);
    h.ty(&["G1/2", "20"]);
    assert_eq!(h.last(), "Thread note G1/2 ↧20 placed.");
    is(&h, 11, "G1/2 ↧20", &[(200.0, 100.0), (212.5, 100.0)]);
    assert_eq!(record(&h, 11, HN), json!(["HN1", key_of(&h, 3), "t", "20", "G1/2", "0", 1, "0", SET]));
    // nothing typed there, or blanks, ends the command with nothing placed
    let (n, u) = (h.count(), h.undo_depth());
    for nothing in ["", "   "] {
        h.ty(&["TN"]);
        h.click(100.0, 200.0);
        h.ty(&[nothing]);
        assert!(!h.running());
        assert_eq!((h.last().as_str(), h.count(), h.undo_depth()), ("Command: THREADNOTE", n, u));
    }
    // a text longer than 80 is cut to 80
    let long = "x".repeat(100);
    h.ty(&["TN"]);
    h.click(100.0, 200.0);
    h.ty(&[long.as_str(), ""]);
    assert_eq!(h.last(), format!("Thread note {} THRU placed.", "X".repeat(80)));
    assert_eq!(record(&h, last_note(&h), HN).get(4), Some(&json!("x".repeat(80))));
}

/// Option S: the thread is asked once for each size, the depth once, and each size gets its note at 45°. When a size
/// has no list and nothing is typed for it, nothing at all is placed.
#[test]
fn threadnote_several_circles_ask_the_thread_of_each_size() {
    let mut h = threads();
    h.ty(&["TN", "S"]);
    // the circle of 6 and the two of 5
    h.click(13.0, 10.0);
    h.click(42.5, 40.0);
    h.click(37.5, 40.0);
    h.ty(&[""]);
    assert_eq!(h.printed(), ["Command: THREADNOTE", "Threads near this size: 1 M6"]);
    assert_eq!(h.prompt(), P_PICK);
    h.ty(&[""]);
    assert_eq!(h.last(), "Threads near this size: 1 M5, 2 M6");
    assert_eq!(h.prompt(), P_PICK);
    h.ty(&["2"]);
    assert_eq!(h.prompt(), P_DEPTH);
    h.ty(&["5"]);
    assert_eq!(h.tail(3), ["Threads near this size: 1 M5, 2 M6", "Thread note M6 ↧5 placed.", "Thread note M6 ↧5 placed."]);
    assert_eq!(notes(&h), [5, 6]);
    is(&h, 5, "M6 ↧5", &[(12.121320343559642, 12.121320343559642), (20.960155108391486, 20.960155108391483)]);
    is(&h, 6, "M6 ↧5", &[(41.76776695296637, 41.76776695296637), (50.60660171779821, 50.60660171779821)]);
    assert_eq!(record(&h, 5, HN), json!(["HN1", key_of(&h, 1), "t", "5", "M6", "1", 1, QUARTER_PI, SET]));
    // Several counts the picked circles of a size: one was picked twice here, so the note says 1
    assert_eq!(record(&h, 6, HN), json!(["HN1", key_of(&h, 4), "t", "5", "M6", "1", 1, QUARTER_PI, SET]));
    assert_eq!(h.undo_depth(), 1);
    // the circle of 6 and the circle of 200: Enter for the first, nothing for the second
    h.ty(&["TN", "S"]);
    h.click(13.0, 10.0);
    h.click(0.0, 100.0);
    h.ty(&["", "", ""]);
    assert!(!h.running());
    assert_eq!(h.tail(2), ["Command: THREADNOTE", "Threads near this size: 1 M6"]);
    assert_eq!((notes(&h).len(), h.undo_depth()), (2, 1));
}

/// Find equal is one switch for the session: switched on in HOLENOTE, THREADNOTE shows it on and counts; a counted
/// thread note with a typed text says so too.
#[test]
fn threadnote_counts_equal_circles_with_the_switch_holenote_set() {
    let mut h = plate();
    h.ty(&["HOLENOTE", "F"]);
    h.click(13.25, 10.0);
    h.ty(&[""]);
    assert_eq!(h.last(), "Hole note 4X Ø6.5 THRU placed.");
    h.ty(&["TN"]);
    assert_eq!(h.prompt(), "Select the circle of the thread [Find equal: on/Several circles]:");
    h.click(31.0, 20.0);
    assert_eq!(h.last(), "Threads near this size: 1 M12, 2 M14");
    h.ty(&["", ""]);
    assert_eq!(h.last(), "Thread note M12 THRU placed.");
    assert_eq!(record(&h, 9, HN), json!(["HN1", key_of(&h, 5), "t", "0", "M12", "1.75", 1, "0", SET]));
    h.ty(&["HN", "f"]);
    assert_eq!(h.last(), FIND_OFF);
    assert_eq!(h.prompt(), P_HOLE);
    h.click(43.25, 10.0);
    h.ty(&[""]);
    assert_eq!(h.last(), "Hole note Ø6.5 THRU placed.");
    assert_eq!(keyed(&h), [1, 2, 5]);

    // a second run: a circle of 6.5 fits no thread of the list; the typed text is counted like a hole
    let mut h = plate();
    h.ty(&["TN", "F"]);
    assert_eq!(h.prompt(), "Select the circle of the thread [Find equal: on/Several circles]:");
    h.click(13.25, 10.0);
    assert_eq!(h.prompt(), P_NONE);
    h.ty(&["M7x1", ""]);
    assert_eq!(h.printed(), ["Command: THREADNOTE", FIND_ON, "Thread note 4X M7X1 THRU placed."]);
    is(&h, 8, "4X M7X1 THRU", &[(13.25, 10.0), (25.75, 10.0)]);
    assert_eq!(record(&h, 8, HN), json!(["HN1", key_of(&h, 1), "t", "0", "M7x1", "0", 4, "0", SET]));
}

/// A thread note follows its circle like a hole note: the leader's start stays on the circle; the thread's name is
/// what was chosen, so a new size does not change the words.
#[test]
fn threadnote_follows_its_circle() {
    let mut h = H::load(json!({ "layers": [{ "name": "0" }], "entities": [circ(1, 10.0, 10.0, 3.0, "0")] }));
    h.ty(&["TN"]);
    h.click(10.0, 13.0);
    h.ty(&["", "12"]);
    assert_eq!(h.last(), "Thread note M6 ↧12 placed.");
    is(&h, 2, "M6 ↧12", &[(10.0, 13.0), (10.0, 25.5)]);
    set_r(&h, 1, 5.0);
    is(&h, 2, "M6 ↧12", &[(10.0, 15.0), (10.0, 27.5)]);
    set_c(&h, 1, -10.0, 0.0);
    is(&h, 2, "M6 ↧12", &[(-10.0, 5.0), (-10.0, 17.5)]);
    assert_eq!(h.undo_depth(), 3);
    h.ty(&["U", "U"]);
    is(&h, 2, "M6 ↧12", &[(10.0, 13.0), (10.0, 25.5)]);
}

// ---------------------------------------------------------------------------------------------------------------
// CBORENOTE (FP142.12)

const HN2: &str = "CADCRAFT_HOLENOTE2";
const P_BORE: &str = "Select the hole or its counter circle (a circle with another circle around or inside it) [Find equal: off]:";
const P_BORE_ON: &str = "Select the hole or its counter circle (a circle with another circle around or inside it) [Find equal: on]:";
const P_BORE_DEPTH: &str = "Depth of the counterbore (0 to leave it out) <0>:";
/// The wording a counterbore or countersink note keeps: the hole group alone.
const SET_H: &str = "{\"h\":{\"ord\":\"cdp\",\"sep\":\" \",\"sym\":\"sym\",\"thru\":\"THRU\",\"up\":true}}";
const SET_H_WORDS: &str = "{\"h\":{\"ord\":\"cdp\",\"sep\":\" \",\"sym\":\"words\",\"thru\":\"THRU\",\"up\":false}}";

/// Two holes of 6.5 with a counter circle of 11, one of 6 with a counter circle of 12, a lone circle, and a line
/// when asked (the drawing of `holenote.mjs`'s "counterbore, countersink", plus the line).
fn bores(line: bool) -> H {
    let mut ents = vec![
        circ(1, 10.0, 10.0, 3.25, "0"),
        circ(2, 10.0, 10.0, 5.5, "0"),
        circ(3, 40.0, 10.0, 3.25, "0"),
        circ(4, 40.0, 10.0, 5.5, "0"),
        circ(5, 70.0, 10.0, 3.0, "0"),
        circ(6, 70.0, 10.0, 6.0, "0"),
        circ(7, 100.0, 10.0, 2.0, "0"),
    ];
    if line {
        ents.push(json!({ "id": 8, "type": "line", "layer": "0", "x1": 0, "y1": 50, "x2": 50, "y2": 50 }));
    }
    H::load(json!({ "layers": [{ "name": "0" }], "entities": ents }))
}

/// One pick on either circle finds the pair by the shared centre; the hole's depth and the counterbore's depth are
/// asked; the leader starts on the outer circle. Both circles get keys and the note's record names them (hole first);
/// all of it is one undo step. A lone circle and a line say why and ask again. Find equal counts the equal pairs.
/// One run of the reference, typed in the same order; `holenote.mjs` has "2X Ø6.5 THRU ⌴ Ø11 ↧6.5" and the words
/// form for the same sizes.
#[test]
fn cborenote_finds_the_two_circles_and_writes_the_hole_and_its_counterbore() {
    let mut h = bores(true);
    h.ty(&["CBORENOTE"]);
    assert_eq!(h.prompt(), P_BORE);
    h.click(102.0, 10.0);
    assert_eq!(h.prompt(), P_BORE, "it asks again");
    h.click(20.0, 50.0);
    h.click(15.5, 10.0);
    assert_eq!(h.prompt(), P_DEPTH);
    h.ty(&[""]);
    assert_eq!(h.prompt(), P_BORE_DEPTH);
    h.ty(&["6.5"]);
    assert_eq!(
        h.printed(),
        [
            "Command: CBORENOTE",
            "That circle has no circle with the same center to pair with.",
            "That is not a circle.",
            "Hole note Ø6.5 THRU ⌴ Ø11 ↧6.5 placed.",
        ]
    );
    assert!(!h.running());
    assert_eq!(notes(&h), [9]);
    is(&h, 9, "Ø6.5 THRU ⌴ Ø11 ↧6.5", &[(15.5, 10.0), (28.0, 10.0)]);
    let (e, m) = (entity(&h, 9), leader(&h, 9));
    assert_eq!((e.layer.as_deref(), m.dir, m.h), (Some("0"), Some(1.0), Some(2.5)));
    assert_eq!(m.st.map(Value::Object), Some(json!({ "asz": 2.5, "dogleg": 2.5, "gap": 0.625 })));
    assert_eq!(keyed(&h), [1, 2]);
    let (k1, k2) = (key_of(&h, 1), key_of(&h, 2));
    assert!(k1 != k2 && k1.len() == 11 && k2.len() == 11, "{k1} {k2}");
    assert_eq!(
        xd_of(&h, 9),
        Some(
            json!({ "CADCRAFT_HOLENOTE2": [[1000, "HN2"], [1000, k1], [1000, k2], [1000, "b"], [1000, "0"], [1000, "6.5"], [1070, 1], [1000, "0"], [1000, SET_H]] })
        )
    );
    assert_eq!(h.undo_depth(), 1, "the two keys and the note are one undo step");
    assert!(h.sel().is_empty());

    // picked on the hole: the same pair, and the leader still starts on the outer circle; no counterbore depth
    h.ty(&["CBN"]);
    h.click(10.0, 13.25);
    h.ty(&["12", ""]);
    assert_eq!(h.last(), "Hole note Ø6.5 ↧12 ⌴ Ø11 placed.");
    is(&h, 10, "Ø6.5 ↧12 ⌴ Ø11", &[(10.0, 15.5), (10.0, 28.0)]);
    assert_eq!(record(&h, 10, HN2), json!(["HN2", k1, k2, "b", "12", "0", 1, HALF_PI, SET_H]));
    // Find equal: two pairs of 6.5 in 11; a depth below 0 is none
    h.ty(&["CBN", "F"]);
    assert_eq!(h.last(), FIND_ON);
    assert_eq!(h.prompt(), P_BORE_ON);
    h.click(40.0, 15.5);
    h.ty(&["", "-2"]);
    assert_eq!(h.last(), "Hole note 2X Ø6.5 THRU ⌴ Ø11 placed.");
    is(&h, 11, "2X Ø6.5 THRU ⌴ Ø11", &[(40.0, 15.5), (40.0, 28.0)]);
    assert_eq!(record(&h, 11, HN2), json!(["HN2", key_of(&h, 3), key_of(&h, 4), "b", "0", "0", 2, HALF_PI, SET_H]));
    // words mode, lower case
    set_mech(&h, json!({ "hole": { "sym": "words", "up": false } }));
    h.ty(&["CBN"]);
    h.click(4.5, 10.0);
    h.ty(&["20", "6"]);
    assert_eq!(h.last(), "Hole note 2x DIA 6.5 DEEP 20 CBORE DIA 11 DEEP 6 placed.");
    is(&h, 12, "2x DIA 6.5 DEEP 20 CBORE DIA 11 DEEP 6", &[(4.5, 10.0), (-8.0, 10.000000000000002)]);
    assert_eq!(leader(&h, 12).dir, Some(-1.0));
    assert_eq!(record(&h, 12, HN2), json!(["HN2", k1, k2, "b", "20", "6", 2, "3.141592653589793", SET_H_WORDS]));
    assert_eq!((h.count(), h.undo_depth()), (12, 4));
    // Enter at the first question ends the command
    h.ty(&["CBN", ""]);
    assert!(!h.running());
    assert_eq!((h.count(), h.undo_depth()), (12, 4));
}

/// A counterbore note follows both of its circles: the outer one moves the leader's start and changes the
/// counterbore's diameter, the inner one the hole's (`holenote.mjs` asserts the same two texts). Undo takes each
/// back; MOVE of the pair moves the note; an outer circle made smaller than the hole leaves the note as it is.
#[test]
fn cborenote_follows_both_of_its_circles() {
    let mut h = bores(false);
    h.ty(&["CBN", "F"]);
    h.click(15.5, 10.0);
    h.ty(&["", "6.5"]);
    assert_eq!(h.last(), "Hole note 2X Ø6.5 THRU ⌴ Ø11 ↧6.5 placed.");
    is(&h, 8, "2X Ø6.5 THRU ⌴ Ø11 ↧6.5", &[(15.5, 10.0), (28.0, 10.0)]);
    set_r(&h, 2, 6.0);
    is(&h, 8, "2X Ø6.5 THRU ⌴ Ø12 ↧6.5", &[(16.0, 10.0), (28.5, 10.0)]);
    set_r(&h, 1, 3.5);
    is(&h, 8, "2X Ø7 THRU ⌴ Ø12 ↧6.5", &[(16.0, 10.0), (28.5, 10.0)]);
    h.eng.doc_mut().undo();
    h.eng.doc_mut().undo();
    is(&h, 8, "2X Ø6.5 THRU ⌴ Ø11 ↧6.5", &[(15.5, 10.0), (28.0, 10.0)]);
    set_r(&h, 1, 3.5);
    set_r(&h, 2, 6.0);
    h.set_sel(&[1, 2]);
    h.ty(&["MOVE", "0,0", "0,20"]);
    is(&h, 8, "2X Ø7 THRU ⌴ Ø12 ↧6.5", &[(16.0, 30.0), (28.5, 30.0)]);
    assert_eq!(h.undo_depth(), 4);
    h.ty(&["U"]);
    is(&h, 8, "2X Ø7 THRU ⌴ Ø12 ↧6.5", &[(16.0, 10.0), (28.5, 10.0)]);
    // the outer circle made smaller than the hole: there is no counterbore to write, the note stays
    set_r(&h, 2, 3.0);
    is(&h, 8, "2X Ø7 THRU ⌴ Ø12 ↧6.5", &[(16.0, 10.0), (28.5, 10.0)]);
}

// ---------------------------------------------------------------------------------------------------------------
// CSINKNOTE (FP142.13)

const P_ANGLE: &str = "Included angle of the countersink in degrees <90>:";

/// The same pick as CBORENOTE; after the hole's depth the included angle is asked, 90 by default, and an angle that
/// is not above 0 and below 180 is 90. One run of the reference, typed in the same order.
#[test]
fn csinknote_writes_the_hole_and_its_countersink_with_the_included_angle() {
    let mut h = bores(true);
    h.ty(&["CSINKNOTE"]);
    assert_eq!(h.prompt(), P_BORE);
    h.click(73.0, 10.0);
    assert_eq!(h.prompt(), P_DEPTH);
    h.ty(&[""]);
    assert_eq!(h.prompt(), P_ANGLE);
    h.ty(&[""]);
    assert_eq!(h.printed(), ["Command: CSINKNOTE", "Hole note Ø6 THRU ⌵ Ø12 X 90° placed."]);
    assert!(!h.running());
    // picked on the hole of 6: the leader starts on the outer circle of 12
    is(&h, 9, "Ø6 THRU ⌵ Ø12 X 90°", &[(76.0, 10.0), (88.5, 10.0)]);
    let (e, m) = (entity(&h, 9), leader(&h, 9));
    assert_eq!((e.layer.as_deref(), m.dir, m.h), (Some("0"), Some(1.0), Some(2.5)));
    assert_eq!(m.st.map(Value::Object), Some(json!({ "asz": 2.5, "dogleg": 2.5, "gap": 0.625 })));
    assert_eq!(keyed(&h), [5, 6]);
    let (k5, k6) = (key_of(&h, 5), key_of(&h, 6));
    assert_eq!(
        xd_of(&h, 9),
        Some(
            json!({ "CADCRAFT_HOLENOTE2": [[1000, "HN2"], [1000, k5], [1000, k6], [1000, "s"], [1000, "0"], [1000, "90"], [1070, 1], [1000, "0"], [1000, SET_H]] })
        )
    );
    assert_eq!(h.undo_depth(), 1);

    h.ty(&["CSN"]);
    h.click(70.0, 16.0);
    h.ty(&["8", "82"]);
    assert_eq!(h.last(), "Hole note Ø6 ↧8 ⌵ Ø12 X 82° placed.");
    is(&h, 10, "Ø6 ↧8 ⌵ Ø12 X 82°", &[(70.0, 16.0), (70.0, 28.5)]);
    assert_eq!(record(&h, 10, HN2), json!(["HN2", k5, k6, "s", "8", "82", 1, HALF_PI, SET_H]));
    // 200 and 180 are no included angle: 90
    h.ty(&["CSN"]);
    h.click(64.0, 10.0);
    h.ty(&["", "200"]);
    assert_eq!(h.last(), "Hole note Ø6 THRU ⌵ Ø12 X 90° placed.");
    is(&h, 11, "Ø6 THRU ⌵ Ø12 X 90°", &[(64.0, 10.0), (51.5, 10.000000000000002)]);
    assert_eq!(record(&h, 11, HN2), json!(["HN2", k5, k6, "s", "0", "90", 1, "3.141592653589793", SET_H]));
    h.ty(&["CSN"]);
    h.click(70.0, 4.0);
    h.ty(&["", "180"]);
    assert_eq!(h.last(), "Hole note Ø6 THRU ⌵ Ø12 X 90° placed.");
    h.ty(&["CSN"]);
    h.click(70.0, 7.0);
    h.ty(&["", "179.5"]);
    assert_eq!(h.last(), "Hole note Ø6 THRU ⌵ Ø12 X 179.5° placed.");
    assert_eq!(record(&h, 13, HN2), json!(["HN2", k5, k6, "s", "0", "179.5", 1, "-1.5707963267948966", SET_H]));
    // words mode, lower case
    set_mech(&h, json!({ "hole": { "sym": "words", "up": false } }));
    h.ty(&["CSN"]);
    h.click(67.0, 10.0);
    h.ty(&["", "100"]);
    assert_eq!(h.last(), "Hole note DIA 6 THRU CSK DIA 12 X 100 DEG placed.");
    // a lone circle and a line say why; Enter ends
    h.ty(&["CSN"]);
    h.click(102.0, 10.0);
    assert_eq!(h.last(), "That circle has no circle with the same center to pair with.");
    h.click(20.0, 50.0);
    assert_eq!(h.last(), "That is not a circle.");
    h.ty(&[""]);
    assert!(!h.running());
    assert_eq!((h.count(), h.undo_depth()), (14, 6));
}

/// Find equal counts the equal pairs, and the words form writes the count in lower case.
#[test]
fn csinknote_counts_equal_pairs() {
    let mut h = bores(true);
    set_mech(&h, json!({ "hole": { "sym": "words", "up": false } }));
    h.ty(&["CSINKNOTE", "F"]);
    assert_eq!(h.prompt(), P_BORE_ON);
    h.click(15.5, 10.0);
    h.ty(&["", ""]);
    assert_eq!(h.printed(), ["Command: CSINKNOTE", FIND_ON, "Hole note 2x DIA 6.5 THRU CSK DIA 11 X 90 DEG placed."]);
    is(&h, 9, "2x DIA 6.5 THRU CSK DIA 11 X 90 DEG", &[(15.5, 10.0), (28.0, 10.0)]);
    assert_eq!(record(&h, 9, HN2), json!(["HN2", key_of(&h, 1), key_of(&h, 2), "s", "0", "90", 2, "0", SET_H_WORDS]));
    assert_eq!((keyed(&h), h.undo_depth()), (vec![1, 2], 1));
    h.ty(&["CSN", "F", ""]);
    assert_eq!(h.last(), FIND_OFF);
}

/// A countersink note follows both of its circles, and undo takes every change back.
#[test]
fn csinknote_follows_both_of_its_circles() {
    let mut h = bores(true);
    h.ty(&["CSN"]);
    h.click(76.0, 10.0);
    h.ty(&["", "82"]);
    assert_eq!(h.last(), "Hole note Ø6 THRU ⌵ Ø12 X 82° placed.");
    is(&h, 9, "Ø6 THRU ⌵ Ø12 X 82°", &[(76.0, 10.0), (88.5, 10.0)]);
    set_r(&h, 6, 7.0);
    is(&h, 9, "Ø6 THRU ⌵ Ø14 X 82°", &[(77.0, 10.0), (89.5, 10.0)]);
    set_r(&h, 5, 2.0);
    is(&h, 9, "Ø4 THRU ⌵ Ø14 X 82°", &[(77.0, 10.0), (89.5, 10.0)]);
    h.set_sel(&[5, 6]);
    h.ty(&["MOVE", "0,0", "0,20"]);
    is(&h, 9, "Ø4 THRU ⌵ Ø14 X 82°", &[(77.0, 30.0), (89.5, 30.0)]);
    assert_eq!(h.undo_depth(), 4);
    h.ty(&["U", "U", "U"]);
    is(&h, 9, "Ø6 THRU ⌵ Ø12 X 82°", &[(76.0, 10.0), (88.5, 10.0)]);
    assert_eq!((h.undo_depth(), radius(&h, 5), radius(&h, 6)), (1, 3.0, 6.0));
}

// ---------------------------------------------------------------------------------------------------------------
// UPDATENOTES (FP142.14)

const UPDATED_1: &str = "1 notes rewritten with the Mechanical page's wording.";
const UPDATED_0: &str = "0 notes rewritten with the Mechanical page's wording.";

/// A placed note keeps the wording it was written with; UPDATENOTES writes every note again with the drawing's
/// present note settings and puts that wording in the note's record, as one undo step. (`holenote.mjs` asserts the
/// same change of the same note, "DIA … THRU 4x".) UNOTES is the same command, and Enter repeats it.
#[test]
fn updatenotes_rewrites_a_note_with_the_present_wording_as_one_undo_step() {
    let mut h = plate();
    let q = 3.25 * core::f64::consts::FRAC_1_SQRT_2;
    h.ty(&["HOLENOTE", "F"]);
    h.click(10.0 + q, 10.0 + q);
    h.ty(&[""]);
    set_mech(&h, json!({ "hole": { "sym": "words", "ord": "dpc", "up": false } }));
    set_r(&h, 1, 5.0);
    let at = [(13.535533905932738, 13.535533905932738), (22.374368670764582, 22.37436867076458)];
    is(&h, 8, "4X Ø10 THRU", &at);
    assert_eq!(h.undo_depth(), 2);

    h.ty(&["UPDATENOTES"]);
    assert!(!h.running());
    assert_eq!(h.tail(2), ["Command: UPDATENOTES", UPDATED_1]);
    is(&h, 8, "DIA 10 THRU 4x", &at);
    let low = "{\"h\":{\"ord\":\"dpc\",\"sep\":\" \",\"sym\":\"words\",\"thru\":\"THRU\",\"up\":false},\"t\":{\"pitch\":false,\"dword\":\"sym\",\"sep\":\" \"}}";
    let key = key_of(&h, 1);
    assert_eq!(record(&h, 8, HN), json!(["HN1", key, "h", "0", "", "0", 4, QUARTER_PI, low]));
    assert_eq!(h.undo_depth(), 3);
    // the reference counts every note it writes, changed or not, and each run is a step
    h.ty(&["UNOTES"]);
    assert_eq!(h.tail(2), ["Command: UPDATENOTES", UPDATED_1]);
    assert_eq!(h.undo_depth(), 4);
    h.ty(&["U"]);
    is(&h, 8, "DIA 10 THRU 4x", &at);
    assert_eq!(h.undo_depth(), 3);
    h.ty(&["U"]);
    is(&h, 8, "4X Ø10 THRU", &at);
    assert_eq!(record(&h, 8, HN), json!(["HN1", key, "h", "0", "", "0", 4, QUARTER_PI, SET]), "undo takes the record's wording back too");
    assert_eq!(h.undo_depth(), 2);
    h.ty(&[""]);
    assert_eq!(h.tail(2), ["Command: UPDATENOTES", UPDATED_1]);
    is(&h, 8, "DIA 10 THRU 4x", &at);
}

/// A thread note is written again with the thread settings: the pitch and the word for the depth.
#[test]
fn updatenotes_rewrites_a_thread_note() {
    let mut h = H::load(json!({ "layers": [{ "name": "0" }], "entities": [circ(1, 10.0, 10.0, 3.0, "0")] }));
    h.ty(&["TN"]);
    h.click(10.0, 13.0);
    h.ty(&["", "12"]);
    set_r(&h, 1, 5.0);
    set_c(&h, 1, -10.0, 0.0);
    is(&h, 2, "M6 ↧12", &[(-10.0, 5.0), (-10.0, 17.5)]);
    set_mech(&h, json!({ "thread": { "pitch": true, "dword": "words" }, "hole": { "up": false }, "dec": 0 }));
    h.ty(&["UPDATENOTES"]);
    assert_eq!(h.last(), UPDATED_1);
    is(&h, 2, "M6x1 DEEP 12", &[(-10.0, 5.0), (-10.0, 17.5)]);
    let set = "{\"h\":{\"ord\":\"cdp\",\"sep\":\" \",\"sym\":\"sym\",\"thru\":\"THRU\",\"up\":false},\"t\":{\"pitch\":true,\"dword\":\"words\",\"sep\":\" \"}}";
    assert_eq!(record(&h, 2, HN), json!(["HN1", key_of(&h, 1), "t", "12", "M6", "1", 1, HALF_PI, set]));
}

/// Counterbore and countersink notes are written again too, from the sizes their circles have now. One run of the
/// reference (`holenote.mjs` asserts the first rewrite, "2x DIA 7 THRU CBORE DIA 12 DEEP 6.5").
#[test]
fn updatenotes_rewrites_counterbore_and_countersink_notes() {
    let mut h = bores(false);
    h.ty(&["CBN", "F"]);
    h.click(15.5, 10.0);
    h.ty(&["", "6.5"]);
    set_r(&h, 2, 6.0);
    set_r(&h, 1, 3.5);
    h.eng.doc_mut().undo();
    h.eng.doc_mut().undo();
    set_r(&h, 1, 3.5);
    set_r(&h, 2, 6.0);
    h.set_sel(&[1, 2]);
    h.ty(&["MOVE", "0,0", "0,20", "U"]);
    set_r(&h, 2, 3.0);
    h.eng.doc_mut().undo();
    is(&h, 8, "2X Ø7 THRU ⌴ Ø12 ↧6.5", &[(16.0, 10.0), (28.5, 10.0)]);

    set_mech(&h, json!({ "hole": { "sym": "words", "up": false } }));
    h.ty(&["UPDATENOTES"]);
    assert_eq!(h.last(), UPDATED_1);
    is(&h, 8, "2x DIA 7 THRU CBORE DIA 12 DEEP 6.5", &[(16.0, 10.0), (28.5, 10.0)]);
    assert_eq!(record(&h, 8, HN2), json!(["HN2", key_of(&h, 1), key_of(&h, 2), "b", "0", "6.5", 2, "0", SET_H_WORDS]));
    h.ty(&["CSN"]);
    h.click(76.0, 10.0);
    h.ty(&["", "82"]);
    assert_eq!(h.last(), "Hole note DIA 6 THRU CSK DIA 12 X 82 DEG placed.");
    is(&h, 9, "DIA 6 THRU CSK DIA 12 X 82 DEG", &[(76.0, 10.0), (88.5, 10.0)]);
    set_r(&h, 6, 7.0);
    is(&h, 9, "DIA 6 THRU CSK DIA 14 X 82 DEG", &[(77.0, 10.0), (89.5, 10.0)]);
    set_mech(&h, json!({}));
    h.ty(&["UPDATENOTES"]);
    assert_eq!(h.last(), "2 notes rewritten with the Mechanical page's wording.");
    is(&h, 8, "2X Ø7 THRU ⌴ Ø12 ↧6.5", &[(16.0, 10.0), (28.5, 10.0)]);
    is(&h, 9, "Ø6 THRU ⌵ Ø14 X 82°", &[(77.0, 10.0), (89.5, 10.0)]);
    assert_eq!(record(&h, 9, HN2), json!(["HN2", key_of(&h, 5), key_of(&h, 6), "s", "0", "82", 1, "0", SET_H]));
}

/// With no note to write the command says 0 and makes no undo step; a note whose circle was erased is left alone.
#[test]
fn updatenotes_with_no_note_to_write_says_so_and_makes_no_undo_step() {
    let mut h = plate();
    h.ty(&["UPDATENOTES"]);
    assert_eq!(h.printed(), ["Command: UPDATENOTES", UPDATED_0]);
    assert!(!h.running());
    assert_eq!(h.undo_depth(), 0);
    h.ty(&["HOLENOTE"]);
    h.click(13.25, 10.0);
    h.ty(&[""]);
    h.set_sel(&[1]);
    h.ty(&["ERASE"]);
    is(&h, 8, "Ø6.5 THRU", &[(13.25, 10.0), (25.75, 10.0)]);
    assert_eq!((h.count(), h.undo_depth()), (7, 2));
    set_mech(&h, json!({ "hole": { "sym": "words" } }));
    h.ty(&["UNOTES"]);
    assert_eq!(h.tail(2), ["Command: UPDATENOTES", UPDATED_0]);
    is(&h, 8, "Ø6.5 THRU", &[(13.25, 10.0), (25.75, 10.0)]);
    assert_eq!(h.undo_depth(), 2);
}

/// The words of a note (a text's or a multileader's).
fn words(h: &H, id: u64) -> String {
    match entity(h, id).geo {
        Geo::Text(t) => t.s,
        Geo::Mleader(m) => m.s.unwrap_or_default(),
        other => panic!("{id} is not a note: {other:?}"),
    }
}

/// A multileader as a file brings it, saying "old", with a record.
fn carried_note(id: u64, xd: Value) -> Value {
    json!({ "id": id, "type": "mleader", "layer": "0", "pts": [{ "x": 0, "y": 0 }, { "x": 5, "y": 5 }], "dir": 1, "s": "old", "h": 2.5, "xd": xd })
}

/// The nine rows of a hole note's record, with row `i` replaced.
fn hn_with(i: usize, row: Value) -> Value {
    let mut rows = vec![
        json!([1000, "HN1"]),
        json!([1000, "kc"]),
        json!([1000, "h"]),
        json!([1000, "0"]),
        json!([1000, ""]),
        json!([1000, "0"]),
        json!([1070, 1]),
        json!([1000, "0"]),
        json!([1000, SET]),
    ];
    rows[i] = row;
    json!({ "CADCRAFT_HOLENOTE": rows })
}

/// The nine rows of a countersink note's record, with row `i` replaced.
fn hn2_with(i: usize, row: Value) -> Value {
    let mut rows = vec![
        json!([1000, "HN2"]),
        json!([1000, "kc"]),
        json!([1000, "ko"]),
        json!([1000, "s"]),
        json!([1000, "0"]),
        json!([1000, "90"]),
        json!([1070, 1]),
        json!([1000, "0"]),
        json!([1000, SET]),
    ];
    rows[i] = row;
    json!({ "CADCRAFT_HOLENOTE2": rows })
}

/// The hole of 6.5 and its counter circle of 11 at (10, 10), with the keys a file brought.
fn keyed_pair() -> Vec<Value> {
    let (mut c1, mut c2) = (circ(1, 10.0, 10.0, 3.25, "0"), circ(2, 10.0, 10.0, 5.5, "0"));
    c1["key"] = json!("kc");
    c2["key"] = json!("ko");
    vec![c1, c2]
}

/// The words of every object that is not a circle and does not say "old", by id.
fn rewritten(h: &H) -> Vec<(u64, String)> {
    let ids: Vec<u64> = h.eng.doc().entities().filter(|e| !matches!(e.geo, Geo::Circle(_))).filter_map(|e| e.id).collect();
    ids.into_iter().map(|id| (id, words(h, id))).filter(|(_, s)| s != "old").collect()
}

fn said(got: &[(u64, String)], want: &[(u64, &str)]) {
    let got: Vec<(u64, &str)> = got.iter().map(|(id, s)| (*id, s.as_str())).collect();
    assert_eq!(got, want);
}

/// The notes' extended data read back from a file: a drawing that carries two keyed circles and notes naming them
/// follows MOVE and SCALE and is rewritten by UPDATENOTES; the notes whose records do not read (an unknown key, a
/// key that is none, too few rows, the two circles the wrong way round, a record that is no list) are left as they
/// are, and bad values in a record that reads (a depth that is no number, a pitch below 0, a count of a billion, an
/// infinite angle, settings that do not parse) are replaced. One run of the reference with the same file.
#[test]
fn notes_a_file_carries_are_read_back_and_follow_their_circles() {
    let hn = |key: &str, kind: &str, depth: &str, name: &str, pitch: &str, count: f64, ang: &str, set: &str| json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, key], [1000, kind], [1000, depth], [1000, name], [1000, pitch], [1070, count], [1000, ang], [1000, set]] });
    let hn2 = |k1: &str, k2: &str, kind: &str, cdepth: &str, count: u32, set: &str| json!({ "CADCRAFT_HOLENOTE2": [[1000, "HN2"], [1000, k1], [1000, k2], [1000, kind], [1000, "0"], [1000, cdepth], [1070, count], [1000, "0"], [1000, set]] });
    let mut ents = keyed_pair();
    ents.extend([
        carried_note(3, hn("kc", "h", "0", "", "0", 4.0, "0", SET)),
        carried_note(4, hn("kc", "t", "8", "M6", "1", 1.0, HALF_PI, SET)),
        carried_note(5, hn("nokey", "h", "0", "", "0", 1.0, "0", SET)),
        carried_note(6, hn("bad key", "h", "0", "", "0", 1.0, "0", SET)),
        carried_note(7, json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, "kc"]] })),
        carried_note(8, hn("kc", "h", "NaN", "", "-1", 1e9, "Infinity", "{bad")),
        carried_note(9, hn2("kc", "ko", "b", "6.5", 2, "{\"h\":{\"up\":false}}")),
        carried_note(10, hn2("ko", "kc", "s", "90", 1, SET)),
        carried_note(11, hn2("kc", "k?", "s", "90", 1, SET)),
        json!({ "id": 12, "type": "mleader", "layer": "0", "pts": [{ "x": 1, "y": 1 }], "dir": 1, "s": "old", "h": 2.5,
            "xd": hn("kc", "h", "2", "", "0", 1.0, "3.141592653589793", SET) }),
        json!({ "id": 13, "type": "text", "layer": "0", "x": 1, "y": 2, "h": 2.5, "s": "old", "xd": hn("kc", "h", "0", "", "0", 2.0, "0", SET) }),
        carried_note(14, json!({ "CADCRAFT_HOLENOTE": "x", "CADCRAFT_HOLENOTE2": 5 })),
        carried_note(15, json!({ "CADCRAFT_HOLENOTE": [], "CADCRAFT_HOLENOTE2": [[1000, "HN2"]] })),
    ]);
    let mut h = H::load(json!({ "layers": [{ "name": "0" }], "entities": ents }));
    assert_eq!((key_of(&h, 1), key_of(&h, 2)), ("kc".to_string(), "ko".to_string()), "the file's keys are kept");

    // MOVE of the hole: its notes go with it; the counterbore note starts on the outer circle, which stayed; a
    // leader of one point and a text get the words only
    h.set_sel(&[1]);
    h.ty(&["MOVE", "0,0", "10,5"]);
    said(
        &rewritten(&h),
        &[(3, "4X Ø6.5 THRU"), (4, "M6 ↧8"), (8, "Ø6.5 THRU"), (9, "2x Ø6.5 THRU ⌴ Ø11 ↧6.5"), (12, "Ø6.5 ↧2"), (13, "2X Ø6.5 THRU")],
    );
    is(&h, 3, "4X Ø6.5 THRU", &[(23.25, 15.0), (28.25, 20.0)]);
    is(&h, 4, "M6 ↧8", &[(20.0, 18.25), (25.0, 23.25)]);
    is(&h, 8, "Ø6.5 THRU", &[(23.25, 15.0), (28.25, 20.0)]);
    is(&h, 9, "2x Ø6.5 THRU ⌴ Ø11 ↧6.5", &[(15.5, 10.0), (20.5, 15.0)]);
    is(&h, 12, "Ø6.5 ↧2", &[(1.0, 1.0)]);
    for id in [5, 6, 7, 10, 11, 14, 15] {
        is(&h, id, "old", &[(0.0, 0.0), (5.0, 5.0)]);
    }
    assert_eq!(h.undo_depth(), 1, "the notes changed in MOVE's own step");
    h.ty(&["U"]);
    assert!(rewritten(&h).is_empty(), "undo takes the circle and every note back");
    assert_eq!(h.undo_depth(), 0);

    // UPDATENOTES writes the six notes that read, with the drawing's wording (the default here)
    h.ty(&["UPDATENOTES"]);
    assert_eq!(h.tail(2), ["Command: UPDATENOTES", "6 notes rewritten with the Mechanical page's wording."]);
    said(
        &rewritten(&h),
        &[(3, "4X Ø6.5 THRU"), (4, "M6 ↧8"), (8, "Ø6.5 THRU"), (9, "2X Ø6.5 THRU ⌴ Ø11 ↧6.5"), (12, "Ø6.5 ↧2"), (13, "2X Ø6.5 THRU")],
    );
    is(&h, 3, "4X Ø6.5 THRU", &[(13.25, 10.0), (18.25, 15.0)]);
    is(&h, 4, "M6 ↧8", &[(10.0, 13.25), (15.0, 18.25)]);
    is(&h, 9, "2X Ø6.5 THRU ⌴ Ø11 ↧6.5", &[(15.5, 10.0), (20.5, 15.0)]);
    // the record is written again from what was read: the bad values replaced, the wording the drawing's
    assert_eq!(record(&h, 8, HN), json!(["HN1", "kc", "h", "0", "", "0", 1, "0", SET]));
    assert_eq!(record(&h, 9, HN2), json!(["HN2", "kc", "ko", "b", "0", "6.5", 2, "0", SET_H]));
    assert_eq!(h.undo_depth(), 1);

    // SCALE of both circles by 2 about their centre
    h.set_sel(&[1, 2]);
    h.ty(&["SCALE", "10,10", "2"]);
    assert_eq!(h.tail(2), ["Command: SCALE", "2 found"]);
    said(
        &rewritten(&h),
        &[(3, "4X Ø13 THRU"), (4, "M6 ↧8"), (8, "Ø13 THRU"), (9, "2X Ø13 THRU ⌴ Ø22 ↧6.5"), (12, "Ø13 ↧2"), (13, "2X Ø13 THRU")],
    );
    is(&h, 3, "4X Ø13 THRU", &[(16.5, 10.0), (21.5, 15.0)]);
    is(&h, 4, "M6 ↧8", &[(10.0, 16.5), (15.0, 21.5)]);
    is(&h, 9, "2X Ø13 THRU ⌴ Ø22 ↧6.5", &[(21.0, 10.0), (26.0, 15.0)]);
    assert_eq!((h.undo_depth(), radius(&h, 1), radius(&h, 2)), (2, 6.5, 11.0));
}

/// Hostile extended data, one bad thing in each record: wrong lengths, another tag, bad keys and a record that is
/// an object are refused (the note is left as it is); a count out of range, a depth past the largest number, a
/// negative depth, angles that are no number and settings that are a list are replaced by the value the reference
/// replaces them with. One run of the reference with the same file: MOVE of the two circles, then UPDATENOTES.
#[test]
fn hostile_extended_data_is_refused_or_read_with_its_bad_values_replaced() {
    let good: Vec<Value> = hn_with(0, json!([1000, "HN1"]))["CADCRAFT_HOLENOTE"].as_array().cloned().expect("rows");
    let good2: Vec<Value> = hn2_with(0, json!([1000, "HN2"]))["CADCRAFT_HOLENOTE2"].as_array().cloned().expect("rows");
    let mut ents = keyed_pair();
    ents.extend([
        // refused
        carried_note(3, json!({ "CADCRAFT_HOLENOTE": good[..8] })),
        carried_note(4, hn_with(0, json!([1000, "HN2"]))),
        carried_note(5, hn_with(1, json!([1000, "k".repeat(41)]))),
        carried_note(6, hn_with(1, json!([1000, ""]))),
        carried_note(7, hn_with(1, json!([1000, null]))),
        carried_note(8, hn_with(1, json!([1000]))),
        carried_note(9, hn_with(1, json!([1000, "k c"]))),
        carried_note(10, json!({ "CADCRAFT_HOLENOTE": { "0": [1000, "HN1"], "length": 9 } })),
        carried_note(11, json!({ "CADCRAFT_HOLENOTE2": good2[..8] })),
        carried_note(12, hn2_with(0, json!([1000, "HN1"]))),
        carried_note(13, hn2_with(2, json!([1000, "k?"]))),
        carried_note(14, hn2_with(1, json!([1000, "nokey"]))),
        // read, with the bad value replaced
        carried_note(15, hn_with(6, json!([1070, 1000]))),
        carried_note(16, hn_with(6, json!([1070, 2.9]))),
        carried_note(17, hn_with(6, json!([1070, -5]))),
        carried_note(18, hn_with(3, json!([1000, "1e400"]))),
        carried_note(19, hn_with(3, json!([1000, "-4"]))),
        carried_note(20, hn_with(7, json!([1000, "NaN"]))),
        carried_note(21, hn_with(7, json!([1000, "-Infinity"]))),
        carried_note(22, hn_with(8, json!([1000, "[1]"]))),
        carried_note(23, hn2_with(5, json!([1000, "Infinity"]))),
        carried_note(24, hn2_with(5, json!([1000, "-3"]))),
        carried_note(25, hn2_with(6, json!([1070, "x"]))),
        carried_note(26, hn2_with(4, json!([1000, "NaN"]))),
        carried_note(27, hn2_with(7, json!([1000, "1e999"]))),
        carried_note(28, hn2_with(3, json!([1000, "q"]))),
    ]);
    let mut h = H::load(json!({ "layers": [{ "name": "0" }], "entities": ents }));
    let want: &[(u64, &str)] = &[
        (15, "Ø6.5 THRU"),
        (16, "2X Ø6.5 THRU"),
        (17, "Ø6.5 THRU"),
        (18, "Ø6.5 THRU"),
        (19, "Ø6.5 THRU"),
        (20, "Ø6.5 THRU"),
        (21, "Ø6.5 THRU"),
        (22, "Ø6.5 THRU"),
        (23, "Ø6.5 THRU ⌵ Ø11 X 0°"),
        (24, "Ø6.5 THRU ⌵ Ø11 X 0°"),
        (25, "Ø6.5 THRU ⌵ Ø11 X 90°"),
        (26, "Ø6.5 THRU ⌵ Ø11 X 90°"),
        (27, "Ø6.5 THRU ⌵ Ø11 X 90°"),
        (28, "Ø6.5 THRU ⌴ Ø11 ↧90"),
    ];
    let check = |h: &H| {
        said(&rewritten(h), want);
        for id in 3..=14 {
            is(h, id, "old", &[(0.0, 0.0), (5.0, 5.0)]);
        }
        for id in 15..=22 {
            is(h, id, want[(id - 15) as usize].1, &[(23.25, 15.0), (28.25, 20.0)]);
        }
        for id in 23..=28 {
            is(h, id, want[(id - 15) as usize].1, &[(25.5, 15.0), (30.5, 20.0)]);
        }
    };
    h.set_sel(&[1, 2]);
    h.ty(&["MOVE", "0,0", "10,5"]);
    check(&h);
    assert_eq!(h.undo_depth(), 1);
    h.ty(&["UPDATENOTES"]);
    assert_eq!(h.last(), "14 notes rewritten with the Mechanical page's wording.");
    check(&h);
    assert_eq!(h.undo_depth(), 2);
    h.ty(&["U", "U"]);
    assert!(rewritten(&h).is_empty());
    assert_eq!(h.undo_depth(), 0);
}

/// Records the reference throws on, so these expectations are this port's own (see `cc_cad_geom::holenote`): a row
/// that is null and settings that are the JSON `null` read as no note. The notes are left as they are, nothing
/// panics, and the other notes of the drawing are still written.
#[test]
fn records_the_reference_throws_on_are_left_alone() {
    let mut ents = keyed_pair();
    ents.extend([
        carried_note(3, json!({ "CADCRAFT_HOLENOTE": [[1000, "HN1"], [1000, "kc"], null, null, null, null, null, null, null] })),
        carried_note(4, hn_with(8, json!([1000, "null"]))),
        carried_note(5, json!({ "CADCRAFT_HOLENOTE2": [[1000, "HN2"], [1000, "kc"], [1000, "ko"], null, null, null, null, null, null] })),
        carried_note(6, hn_with(1, Value::Null)),
        carried_note(7, hn2_with(0, Value::Null)),
        carried_note(8, hn_with(6, json!([1070, 3]))),
    ]);
    let mut h = H::load(json!({ "layers": [{ "name": "0" }], "entities": ents }));
    h.set_sel(&[1, 2]);
    h.ty(&["MOVE", "0,0", "10,5"]);
    said(&rewritten(&h), &[(8, "3X Ø6.5 THRU")]);
    h.ty(&["UPDATENOTES"]);
    assert_eq!(h.last(), UPDATED_1);
    said(&rewritten(&h), &[(8, "3X Ø6.5 THRU")]);
    for id in 3..=7 {
        is(&h, id, "old", &[(0.0, 0.0), (5.0, 5.0)]);
    }
}
