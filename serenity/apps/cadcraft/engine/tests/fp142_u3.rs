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
