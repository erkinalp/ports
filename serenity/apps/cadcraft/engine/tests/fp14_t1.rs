//! The drawing tools CadCraft 0.14.0 added (forward-port slice T1), driven end to end through the command line with a
//! stub host: READYOUTLINE / -READYOUTLINE, QRCODE, TCIRCLE, CHAMFERNOTE and BOXJOINT / -BOXJOINT.
//!
//! The reference's own tests (`tests/bin/test-cadcraft*.mjs`) have no case for these commands, so the expected lines
//! and objects here come from running the reference itself under Node: its `Engine` over its `Doc` with the stub host
//! of `test-cadcraft.mjs` (`harness()`), the same lines typed, the printed lines and the drawing read back. Where a
//! value was worked out another way the test says so. The CHAMFERNOTE runs were made with the reference's "keys on
//! objects" setting off, which is the state of this port (see `cc_cad_geom::chamfernote`).
//!
//! The catalog is the real files, laid over each other as the app lays them: the 0.5 words, then 0.12.1's, then
//! 0.14.0's.

#![recursion_limit = "1024"]

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::entity::{Color, Entity, Geo};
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

/// The app's English catalog: `en.json` (0.5), then the words 0.12.1 added, then the words 0.14.0 added.
fn lang() -> Lang {
    let mut all = serde_json::Map::new();
    for text in [
        include_str!("../../../../assets/lang/cadcraft/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.12.1/en.json"),
        include_str!("../../../../assets/lang/cadcraft/0.14.0/en.json"),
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
    fn new() -> H {
        H::with(Doc::new())
    }
    fn load(v: Value) -> H {
        let mut d = Doc::new();
        d.load(&v);
        H::with(d)
    }
    fn with(doc: Doc) -> H {
        let log = Rc::new(RefCell::new(Log { cursor: Some(P2::new(0.0, 0.0)), ..Log::default() }));
        let eng = Engine::new(doc, Box::new(Stub(Rc::clone(&log))), lang());
        H { eng, log }
    }
    fn ty(&mut self, lines: &[&str]) {
        for l in lines {
            self.eng.text(l);
        }
    }
    #[allow(dead_code)]
    fn click(&mut self, x: f64, y: f64) -> bool {
        self.eng.click(P2::new(x, y), None, P2::new(x, y))
    }
    fn count(&self) -> usize {
        self.eng.doc().count()
    }
    fn all(&self) -> Vec<Entity> {
        self.eng.doc().all()
    }
    fn printed(&self) -> Vec<String> {
        self.log.borrow().printed.clone()
    }
    #[allow(dead_code)]
    fn said(&self, s: &str) -> bool {
        self.log.borrow().printed.iter().any(|p| p == s)
    }
    fn last(&self) -> String {
        self.log.borrow().printed.last().cloned().unwrap_or_default()
    }
    fn prompt(&self) -> String {
        self.log.borrow().last_prompt.clone()
    }
    #[allow(dead_code)]
    fn sel(&self) -> Vec<u64> {
        self.log.borrow().selection.clone()
    }
    #[allow(dead_code)]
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

/// A polyline's points as (x, y, bulge), and whether it is closed.
fn poly(e: &Entity) -> (Vec<(f64, f64, f64)>, bool) {
    match &e.geo {
        Geo::Poly(p) => (p.pts.iter().map(|v| (v.x, v.y, v.bulge())).collect(), p.is_closed()),
        other => panic!("not a polyline: {other:?}"),
    }
}

fn same_pts(got: &[(f64, f64, f64)], want: &[(f64, f64, f64)]) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!(near(g.0, w.0) && near(g.1, w.1) && near(g.2, w.2), "point {i}: {g:?} is not {w:?}");
    }
}

// ---------------------------------------------------------------------------------------------------------------
// READYOUTLINE (FP14.10)

/// -READYOUTLINE asks the shape, each size and the corner radius with the reference's words and defaults, then the
/// point; the outline is one closed polyline with exact arcs, made in one undo step.
#[test]
fn readyoutline_draws_a_rounded_star_from_typed_sizes() {
    let mut h = H::new();
    h.ty(&["-READYOUTLINE"]);
    assert_eq!(
        h.prompt(),
        "Shape: Star, Heart, Arrow, Gear, Slot, Cross, Ring or Tag [Star/Heart/Arrow/Gear outline/Slot/Cross/Ring/Tag with hole] <STAR>:"
    );
    h.ty(&["star"]);
    assert_eq!(h.prompt(), "Points <5>:");
    h.ty(&[""]);
    assert_eq!(h.prompt(), "Outer diameter <60>:");
    h.ty(&["60"]);
    assert_eq!(h.prompt(), "Inner diameter <24>:");
    h.ty(&["24"]);
    assert_eq!(h.prompt(), "Corner radius (0 for sharp corners) <0>:");
    h.ty(&["2"]);
    assert_eq!(h.prompt(), "Specify where the outline goes (its center):");
    assert_eq!(h.count(), 0, "nothing is drawn before the point");
    h.ty(&["100,50"]);
    assert!(!h.running());
    assert_eq!(h.printed(), ["Command: -READYOUTLINE", "Drew a star: 57.06339 by 54.27051."]);
    let all = h.all();
    assert_eq!(all.len(), 1);
    let e = &all[0];
    assert_eq!((e.layer.as_deref(), e.color.clone()), (Some("0"), Some(Color::Null)));
    let (pts, closed) = poly(e);
    assert!(closed);
    same_pts(
        &pts,
        &[
            (101.88912623313313, 74.56522540630355, 0.7110907624259759),
            (98.11087376686687, 74.56522540630355, 0.0),
            (93.40352108801405, 61.02277371943663, -0.31369309411777757),
            (91.55514331332246, 59.67984865830328, 0.0),
            (77.2208544136334, 59.3877379353244, 0.7110907624259759),
            (76.05331019251807, 55.79440630707364, 0.0),
            (87.47829513964321, 47.13260015060766, -0.31369309411777757),
            (88.1843126255255, 44.95970175734987, 0.0),
            (84.03258755981017, 31.236715715203683, 0.7110907624259759),
            (87.08925801405861, 29.015914636094717, 0.0),
            (98.8576397111907, 37.20507571430257, -0.3136930941177776),
            (101.14236028880929, 37.20507571430257, 0.0),
            (112.91074198594137, 29.015914636094713, 0.7110907624259759),
            (115.96741244018983, 31.23671571520368, 0.0),
            (111.8156873744745, 44.95970175734986, -0.31369309411777757),
            (112.52170486035679, 47.13260015060765, 0.0),
            (123.94668980748193, 55.794406307073636, 0.7110907624259759),
            (122.7791455863666, 59.387737935324395, 0.0),
            (108.44485668667755, 59.67984865830327, -0.3136930941177775),
            (106.59647891198597, 61.02277371943662, 0.0),
        ],
    );
    assert_eq!(h.undo_depth(), 1, "one undo step");
    h.ty(&["U"]);
    assert_eq!(h.count(), 0);
}

/// The sizes and the radius of each shape are remembered for the window; READYOUTLINE and its alias ROL ask the same
/// questions; a radius that does not fit is refused with the largest that does, and nothing is drawn.
#[test]
fn readyoutline_remembers_the_last_sizes_and_refuses_a_radius_that_does_not_fit() {
    let mut h = H::new();
    h.ty(&["-READYOUTLINE", "star", "", "60", "24", "2", "100,50"]);
    assert_eq!(h.count(), 1);
    h.ty(&["ROL"]);
    assert!(h.prompt().ends_with("<STAR>:"), "{}", h.prompt());
    h.ty(&[""]);
    assert_eq!(h.prompt(), "Points <5>:");
    h.ty(&["6"]);
    assert_eq!(h.prompt(), "Outer diameter <60>:");
    h.ty(&["", ""]);
    assert_eq!(h.prompt(), "Corner radius (0 for sharp corners) <2>:", "the radius typed last time is the default");
    h.ty(&["50"]);
    assert_eq!(
        h.printed(),
        [
            "Command: -READYOUTLINE",
            "Drew a star: 57.06339 by 54.27051.",
            "Command: READYOUTLINE",
            "A corner radius of 50 is too large for this shape. The largest that fits is 4.8821.",
        ]
    );
    assert!(!h.running());
    assert_eq!(h.count(), 1, "a refused shape draws nothing");
    // a refused shape is not remembered: the star still has 5 points
    h.ty(&["READYOUTLINE", ""]);
    assert_eq!(h.prompt(), "Points <5>:");
    h.eng.escape();
    // the shape drawn last is the default the next time
    h.ty(&["-READYOUTLINE", "ring", "60", "40", "10,10"]);
    h.ty(&["-READYOUTLINE"]);
    assert!(h.prompt().ends_with("<RING>:"), "{}", h.prompt());
    h.eng.escape();
}

/// A ring and a tag with a hole are two closed polylines; a slot and a ring have no corners, so no radius is asked.
#[test]
fn readyoutline_draws_a_ring_and_a_tag_with_its_hole() {
    let mut h = H::new();
    h.ty(&["-READYOUTLINE", "ring", "60", "40"]);
    assert_eq!(h.prompt(), "Specify where the outline goes (its center):", "no corner radius for a ring");
    h.ty(&["10,10"]);
    assert_eq!(h.last(), "Drew a ring: 60 by 60.");
    let all = h.all();
    assert_eq!(all.len(), 2);
    let (outer, c0) = poly(&all[0]);
    let (inner, c1) = poly(&all[1]);
    assert!(c0 && c1);
    same_pts(&outer, &[(40.0, 10.0, 1.0), (-20.0, 10.0, 1.0)]);
    same_pts(&inner, &[(30.0, 10.0, 1.0), (-10.0, 10.0, 1.0)]);
    assert_eq!(h.undo_depth(), 1, "both loops in one undo step");
    // a tag from its starting sizes, corners rounded to 1
    h.ty(&["-READYOUTLINE", "tag", "", "", "", "", ""]);
    assert_eq!(h.prompt(), "Corner radius (0 for sharp corners) <0>:");
    h.ty(&["1", "0,0"]);
    assert_eq!(h.last(), "Drew a tag with hole: 80 by 40.");
    let all = h.all();
    assert_eq!(all.len(), 4);
    let (tag, _) = poly(&all[2]);
    let (hole, _) = poly(&all[3]);
    assert_eq!((tag.len(), hole.len()), (12, 2));
    same_pts(&hole, &[(-22.0, 0.0, 1.0), (-30.0, 0.0, 1.0)]);
}

/// The reference's refusals, word for word; and a negative radius is not taken (the radius stays what it was).
#[test]
fn readyoutline_refuses_sizes_that_make_no_shape() {
    let mut h = H::new();
    h.ty(&["-READYOUTLINE", "slot", "20", "20"]);
    assert!(!h.running());
    assert_eq!(h.last(), "The slot must be longer than it is wide.");
    h.ty(&["-READYOUTLINE", "gear", "2.5", "", "", ""]);
    assert_eq!(h.last(), "A whole number of teeth from 3 to 200 is needed.");
    h.ty(&["-READYOUTLINE", "heart", "", "", "99"]);
    assert_eq!(h.last(), "A corner radius of 99 is too large for this shape. The largest that fits is 15.");
    h.ty(&["-READYOUTLINE", "arrow", "100", "50", "100", "20", "0"]);
    assert_eq!(h.last(), "The head must be shorter than the arrow.");
    h.ty(&["-READYOUTLINE", "cross", "-5", "20", "0"]);
    assert_eq!(h.last(), "Every size must be a number above zero.");
    assert_eq!(h.count(), 0);
    h.ty(&["-READYOUTLINE", "HEART", "", "", "-3"]);
    assert_eq!(h.prompt(), "Specify where the outline goes (its center):");
    h.ty(&["5,5"]);
    assert_eq!(h.last(), "Drew a heart: 60 by 54.");
    assert_eq!(h.count(), 1);
    // Enter at the point ends the command with nothing drawn
    h.ty(&["-READYOUTLINE", "slot", "60", "20", ""]);
    assert!(!h.running());
    assert_eq!(h.count(), 1);
}

/// In a drawing in inches the starting sizes are the millimeter ones converted, and the outline goes on the current
/// layer in the current color.
#[test]
fn readyoutline_starts_from_sizes_in_the_drawings_units_on_the_current_layer() {
    let mut h = H::load(json!({ "layers": [{ "name": "0" }, { "name": "CUT", "color": 1 }], "meta": { "units": "inches" } }));
    {
        let mut d = h.eng.doc_mut();
        d.current.layer = "CUT".into();
        d.current.color = Color::Num(3.0);
    }
    h.ty(&["-READYOUTLINE", "cross"]);
    assert_eq!(h.prompt(), "Overall size <2.3622>:");
    h.ty(&["", "", ""]);
    assert_eq!(h.prompt(), "Specify where the outline goes (its center):");
    h.ty(&["1,1"]);
    assert_eq!(h.last(), "Drew a cross: 2.3622 by 2.3622.");
    let all = h.all();
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].layer.as_deref(), all[0].color.clone()), (Some("CUT"), Some(Color::Num(3.0))));
    let (pts, closed) = poly(&all[0]);
    assert!(closed);
    same_pts(
        &pts,
        &[
            (1.3937, -0.18110000000000004, 0.0),
            (1.3937, 0.6063000000000001, 0.0),
            (2.1811, 0.6063000000000001, 0.0),
            (2.1811, 1.3937, 0.0),
            (1.3937, 1.3937, 0.0),
            (1.3937, 2.1811, 0.0),
            (0.6063000000000001, 2.1811, 0.0),
            (0.6063000000000001, 1.3937, 0.0),
            (-0.18110000000000004, 1.3937, 0.0),
            (-0.18110000000000004, 0.6063000000000001, 0.0),
            (0.6063000000000001, 0.6063000000000001, 0.0),
            (0.6063000000000001, -0.18110000000000004, 0.0),
        ],
    );
}

// ---------------------------------------------------------------------------------------------------------------
// QRCODE (FP14.11)

/// The block a reference names, as (name, base, objects).
fn block_of(h: &H, name: &str) -> (P2, Vec<Entity>) {
    let d = h.eng.doc();
    let b = d.blocks.get(name).expect("the block");
    (b.base, b.entities.iter().cloned().collect())
}

fn xd_of(h: &H, id: u64) -> Option<Value> {
    h.eng.doc().get(id).and_then(|e| e.extra.get("xd").cloned())
}

fn insert_of(e: &Entity) -> (String, f64, f64, f64) {
    match &e.geo {
        Geo::Insert(i) => (i.block.clone(), i.x, i.y, i.rot.unwrap_or(0.0)),
        other => panic!("not a block reference: {other:?}"),
    }
}

/// QRCODE asks the text, shows what the code is, then takes the corner and the angle: an unnamed block of one solid
/// hatch per run of dark squares and one reference to it carrying the recipe, in one undo step.
#[test]
fn qrcode_places_a_code_as_a_block_of_hatches_with_its_recipe() {
    let mut h = H::new();
    h.ty(&["QRCODE"]);
    assert_eq!(h.prompt(), "Text or link for the QR code:");
    h.ty(&[""]);
    assert_eq!(h.last(), "The code needs some text.");
    assert_eq!(h.prompt(), "Text or link for the QR code:", "it asks again");
    h.ty(&["https://getcadcraft.com"]);
    assert_eq!(h.last(), "Level M, whole square 30, margin Yes, outline No, invert No; version 2, 25 × 25 squares, whole square 30");
    assert_eq!(
        h.prompt(),
        "Specify insertion point (lower-left corner of the whole square, margin included) [Ecc/Size/Module/Margin/Outline/Invert]:"
    );
    h.ty(&["10,20"]);
    assert_eq!(h.prompt(), "Specify rotation angle <0>:");
    h.ty(&[""]);
    assert!(!h.running());
    assert_eq!(
        h.printed(),
        [
            "Command: QRCODE",
            "The code needs some text.",
            "Level M, whole square 30, margin Yes, outline No, invert No; version 2, 25 × 25 squares, whole square 30",
            "QR code placed: version 2, 25 × 25 squares, 164 rows of squares.",
        ]
    );
    let all = h.all();
    assert_eq!(all.len(), 1);
    let e = &all[0];
    assert_eq!(insert_of(e), ("*U1".to_string(), 10.0, 20.0, 0.0));
    assert_eq!((e.layer.as_deref(), e.color.clone()), (Some("0"), Some(Color::Null)));
    assert_eq!(
        xd_of(&h, 1),
        Some(
            json!({ "CADCRAFT_QR": [[1000, "{\"v\":1,\"text\":\"https://getcadcraft.com\",\"ecc\":\"M\",\"size\":30,\"module\":0,\"margin\":true,\"outline\":false,\"invert\":false}"]] })
        )
    );
    let (base, ents) = block_of(&h, "*U1");
    assert_eq!((base.x, base.y, ents.len()), (0.0, 0.0, 164));
    // the block's first and last hatch, from the reference
    let loops = |e: &Entity| match &e.geo {
        Geo::Hatch(x) => (x.loops.clone(), x.solid),
        other => panic!("not a hatch: {other:?}"),
    };
    let (first, solid) = loops(&ents[0]);
    assert_eq!(solid, Some(true));
    assert_eq!((ents[0].layer.as_deref(), ents[0].color.clone()), (Some("0"), Some(Color::Num(0.0))), "layer 0, ByBlock");
    let want_first = [
        3.6363636363636362,
        25.454545454545453,
        10.0,
        25.454545454545453,
        10.0,
        26.363636363636363,
        3.6363636363636362,
        26.363636363636363,
        3.6363636363636362,
        25.454545454545453,
    ];
    let want_last = [
        20.90909090909091,
        3.636363636363636,
        26.363636363636363,
        3.636363636363636,
        26.363636363636363,
        4.545454545454545,
        20.90909090909091,
        4.545454545454545,
        20.90909090909091,
        3.636363636363636,
    ];
    let (last, _) = loops(&ents[163]);
    for (got, want) in [(&first[0], &want_first), (&last[0], &want_last)] {
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(want.iter()) {
            assert!(near(*g, *w), "{got:?}");
        }
    }
    assert_eq!(h.undo_depth(), 1, "one undo step");
    h.ty(&["U"]);
    assert_eq!(h.count(), 0);
    assert!(h.eng.doc().blocks.get("*U1").is_none(), "undo takes the block too");
}

/// With a code selected QRCODE opens it again: same place and block, new pattern, one undo step. The options change
/// the recipe as the reference's do, and the next new code starts from them.
#[test]
fn qrcode_changes_a_selected_code_and_remembers_the_options() {
    let mut h = H::new();
    h.ty(&["QRCODE", "https://getcadcraft.com", "10,20", ""]);
    h.set_sel(&[1]);
    h.ty(&["QRCODE"]);
    assert_eq!(h.prompt(), "Text or link for the QR code <https://getcadcraft.com>:");
    h.ty(&["HELLO"]);
    assert_eq!(h.prompt(), "Press Enter to rebuild the code, or [Ecc/Size/Module/Margin/Outline/Invert]:");
    h.ty(&["E"]);
    assert_eq!(h.prompt(), "Error correction level [L/M/Q/H] <M>:");
    h.ty(&["H", "O", "I", "MA", "MO"]);
    assert_eq!(h.prompt(), "Side of one square:");
    h.ty(&["2"]);
    let p = h.printed();
    assert_eq!(
        &p[4..],
        [
            "Level M, whole square 30, margin Yes, outline No, invert No; version 1, 21 × 21 squares, whole square 30",
            "Level H, whole square 30, margin Yes, outline No, invert No; version 1, 21 × 21 squares, whole square 30",
            "Outline: closed polylines, no fills. A laser engraves fills, not outlines.",
            "Level H, whole square 30, margin Yes, outline Yes, invert No; version 1, 21 × 21 squares, whole square 30",
            "Invert: the margin and the light squares are dark.",
            "Level H, whole square 30, margin Yes, outline Yes, invert Yes; version 1, 21 × 21 squares, whole square 30",
            "Margin off: the code runs to the edge of its square.",
            "Level H, whole square 30, margin No, outline Yes, invert Yes; version 1, 21 × 21 squares, whole square 30",
            "Level H, one square 2, margin No, outline Yes, invert Yes; version 1, 21 × 21 squares, whole square 42",
        ]
    );
    // a click on an edit is not a place: the prompt stays
    assert!(h.click(5.0, 5.0));
    assert!(h.running());
    h.ty(&[""]);
    assert!(!h.running());
    assert_eq!(h.last(), "QR code changed: version 1, 21 × 21 squares, 107 rows of squares.");
    let all = h.all();
    assert_eq!(all.len(), 1);
    assert_eq!(insert_of(&all[0]), ("*U1".to_string(), 10.0, 20.0, 0.0), "same place, same block");
    assert_eq!(
        xd_of(&h, 1),
        Some(
            json!({ "CADCRAFT_QR": [[1000, "{\"v\":1,\"text\":\"HELLO\",\"ecc\":\"H\",\"size\":0,\"module\":2,\"margin\":false,\"outline\":true,\"invert\":true}"]] })
        )
    );
    let (_, ents) = block_of(&h, "*U1");
    assert_eq!(ents.len(), 107);
    let (pts, closed) = poly(&ents[0]);
    assert!(closed);
    same_pts(&pts, &[(14.0, 40.0, 0.0), (18.0, 40.0, 0.0), (18.0, 42.0, 0.0), (14.0, 42.0, 0.0)]);
    assert_eq!(h.eng.doc().blocks.len(), 1);
    assert_eq!(h.undo_depth(), 2, "the change is one more undo step");
    // the next new code starts from the options of the last one; Size asks with the size kept from before
    h.set_sel(&[]);
    h.ty(&["QRCODE", "abc"]);
    assert_eq!(h.last(), "Level H, one square 2, margin No, outline Yes, invert Yes; version 1, 21 × 21 squares, whole square 42");
    h.ty(&["S"]);
    assert_eq!(h.prompt(), "Size of the whole square, margin included <30>:");
    h.ty(&["-4"]);
    let p = h.printed();
    assert_eq!(p[p.len() - 2], "Enter a number above zero.");
    h.ty(&["S", ""]);
    assert_eq!(h.last(), "Level H, whole square 30, margin No, outline Yes, invert Yes; version 1, 21 × 21 squares, whole square 30");
    h.ty(&["S", "40"]);
    assert_eq!(h.last(), "Level H, whole square 40, margin No, outline Yes, invert Yes; version 1, 21 × 21 squares, whole square 40");
    h.ty(&["0,0", "90"]);
    assert_eq!(h.last(), "QR code placed: version 1, 21 × 21 squares, 102 rows of squares.");
    let all = h.all();
    assert_eq!(all.len(), 2);
    let (block, x, y, rot) = insert_of(&all[1]);
    assert_eq!((block.as_str(), x, y), ("*U2", 0.0, 0.0));
    assert!(near(rot, std::f64::consts::FRAC_PI_2));
    assert_eq!(
        xd_of(&h, 2),
        Some(
            json!({ "CADCRAFT_QR": [[1000, "{\"v\":1,\"text\":\"abc\",\"ecc\":\"H\",\"size\":40,\"module\":0,\"margin\":false,\"outline\":true,\"invert\":true}"]] })
        )
    );
}

/// A text that does not fit is refused with the bytes that do; a level that stops fitting falls back to the first one
/// that holds the text; Enter at the point ends the command with nothing made.
#[test]
fn qrcode_refuses_a_text_that_does_not_fit() {
    let mut h = H::new();
    let long = "x".repeat(300);
    h.ty(&["QRCODE", &long]);
    assert_eq!(h.printed(), ["Command: QRCODE", "The text is too long: 300 bytes, and 213 fit at this level of error correction."]);
    assert_eq!(h.prompt(), "Text or link for the QR code:");
    let fits = "x".repeat(200);
    h.ty(&[&fits]);
    assert_eq!(h.last(), "Level M, whole square 30, margin Yes, outline No, invert No; version 10, 57 × 57 squares, whole square 30");
    h.ty(&["E", "H"]);
    let p = h.printed();
    assert_eq!(
        &p[p.len() - 2..],
        [
            "The text is too long: 200 bytes, and 119 fit at this level of error correction.",
            "Level L, whole square 30, margin Yes, outline No, invert No; version 9, 53 × 53 squares, whole square 30",
        ]
    );
    h.ty(&["E", "q"]);
    let p = h.printed();
    assert_eq!(p[p.len() - 2], "The text is too long: 200 bytes, and 151 fit at this level of error correction.");
    h.ty(&[""]);
    assert!(!h.running());
    assert_eq!(h.last(), "*Cancel*");
    assert_eq!(h.count(), 0);
    assert!(h.eng.doc().blocks.is_empty(), "nothing was made");
}

/// Two references that share a code's block: changing one gives it a block of its own. A code on a locked layer is
/// refused.
#[test]
fn qrcode_gives_a_shared_code_its_own_block_and_refuses_a_locked_one() {
    let mut h = H::new();
    h.ty(&["QRCODE", "one", "0,0", ""]);
    {
        let mut d = h.eng.doc_mut();
        let mut copy = d.get(1).cloned().expect("the code");
        if let Geo::Insert(i) = &mut copy.geo {
            i.x = 50.0;
        }
        d.change("copy", |d| d.add(copy)).expect("copied");
    }
    h.set_sel(&[1]);
    h.ty(&["QRCODE", "two", ""]);
    assert_eq!(h.last(), "QR code changed: version 1, 21 × 21 squares, 119 rows of squares.");
    let got: Vec<(u64, String, f64)> = h.all().iter().map(|e| (e.id.unwrap_or(0), insert_of(e).0, insert_of(e).1)).collect();
    assert_eq!(got, [(1, "*U2".to_string(), 0.0), (2, "*U1".to_string(), 50.0)]);
    assert_eq!(block_of(&h, "*U2").1.len(), 119);
    {
        let mut d = h.eng.doc_mut();
        let patch = json!({ "locked": true });
        d.change("lock", |d| d.set_layer("0", patch.as_object().expect("a patch"), false)).expect("locked");
    }
    h.set_sel(&[1]);
    h.ty(&["QRCODE"]);
    assert!(!h.running());
    assert_eq!(h.last(), "That code is on a locked layer.");
}

// ---------------------------------------------------------------------------------------------------------------
// TCIRCLE (FP14.12)

fn tcircle_drawing() -> H {
    H::load(json!({
        "layers": [{ "name": "0" }, { "name": "A", "color": 1 }],
        "blocks": [{ "name": "B", "base": { "x": 0, "y": 0 }, "entities": [{ "type": "text", "layer": "0", "x": 0, "y": 0, "h": 1, "s": "in" }] }],
        "entities": [
            { "id": 1, "type": "text", "layer": "A", "x": 0, "y": 0, "h": 2.5, "s": "ABC" },
            { "id": 2, "type": "text", "layer": "0", "x": 10, "y": 5, "h": 3, "s": "Hello world", "rot": std::f64::consts::PI / 6.0 },
            { "id": 3, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 1, "y2": 1 },
            { "id": 4, "type": "text", "layer": "0", "x": 30, "y": 0, "h": 2.5, "s": "  " },
            { "id": 5, "type": "insert", "layer": "0", "block": "B", "x": 40, "y": 40, "sx": 1, "sy": 1, "rot": 0 }
        ]
    }))
}

fn circle_of(e: &Entity) -> (f64, f64, f64) {
    match &e.geo {
        Geo::Circle(c) => (c.cx, c.cy, c.r),
        other => panic!("not a circle: {other:?}"),
    }
}

/// TCIRCLE frames each chosen text with a circle on the text's layer, says what it skipped, and refuses an offset
/// factor outside 0 to 5 by asking again.
#[test]
fn tcircle_draws_a_circle_round_each_text_and_says_what_it_skipped() {
    let mut h = tcircle_drawing();
    h.ty(&["TCIRCLE"]);
    assert_eq!(h.prompt(), "Select texts to frame:");
    h.ty(&["ALL", ""]);
    assert_eq!(h.prompt(), "Offset factor (0 to 5: the gap round the text as a share of its height) <0.35>:");
    h.ty(&["9"]);
    assert_eq!(h.last(), "An offset factor is 0 to 5.");
    assert_eq!(h.prompt(), "Offset factor (0 to 5: the gap round the text as a share of its height) <0.35>:");
    h.ty(&[""]);
    assert_eq!(h.prompt(), "Frame shape [Circles/Slots/Rectangles] <C>:");
    h.ty(&[""]);
    assert_eq!(h.prompt(), "Frame size [Variable/Constant] <V>:");
    h.ty(&[""]);
    assert!(!h.running());
    assert_eq!(
        h.printed(),
        [
            "Command: TCIRCLE",
            "5 found",
            "An offset factor is 0 to 5.",
            "2 frames made.",
            "2 picked objects were not text.",
            "Text inside a block is not framed.",
            "1 text with no height or no words was skipped.",
        ]
    );
    let all = h.all();
    assert_eq!(all.len(), 7);
    let (a, b) = (circle_of(&all[5]), circle_of(&all[6]));
    assert!(near(a.0, 3.579387186629527) && near(a.1, 1.25) && near(a.2, 4.93530041724), "{a:?}");
    assert!(near(b.0, 18.196717872661665) && near(b.1, 11.464428077821506) && near(b.2, 11.662960693595197), "{b:?}");
    assert_eq!((all[5].layer.as_deref(), all[5].color.clone()), (Some("A"), Some(Color::Null)), "its text's layer, ByLayer");
    assert_eq!((all[6].layer.as_deref(), all[6].color.clone()), (Some("0"), Some(Color::Null)));
    assert_eq!(h.undo_depth(), 1, "one undo step");
    h.ty(&["U"]);
    assert_eq!(h.count(), 5);
}

/// Slots of one size holding the width, then rectangles; the offset factor typed is the default the next time.
#[test]
fn tcircle_draws_slots_of_one_width_and_rectangles() {
    let mut h = tcircle_drawing();
    h.ty(&["TCIRCLE", "ALL", "", "0.5", "S", "C"]);
    assert_eq!(h.prompt(), "Keep constant [Width/Height/Both] <B>:");
    h.ty(&["W"]);
    let p = h.printed();
    assert_eq!(
        &p[p.len() - 4..],
        [
            "2 frames made.",
            "2 picked objects were not text.",
            "Text inside a block is not framed.",
            "1 text with no height or no words was skipped."
        ]
    );
    let all = h.all();
    assert_eq!(all.len(), 7);
    let (s1, c1) = poly(&all[5]);
    let (s2, c2) = poly(&all[6]);
    assert!(c1 && c2);
    same_pts(
        &s1,
        &[
            (-8.251392757660168, -1.25, 0.0),
            (15.410167130919222, -1.25, 1.0),
            (15.410167130919222, 3.75, 0.0),
            (-8.251392757660168, 3.75, 1.0),
        ],
    );
    same_pts(
        &s2,
        &[
            (9.450961894323342, 2.950961894323343, 0.0),
            (29.94247385099999, 14.781741838613037, 1.0),
            (26.94247385099999, 19.97789426131967, 0.0),
            (6.450961894323342, 8.147114317029974, 1.0),
        ],
    );
    h.ty(&["TCIRCLE", "ALL", ""]);
    assert_eq!(h.prompt(), "Offset factor (0 to 5: the gap round the text as a share of its height) <0.5>:");
    h.ty(&["", "R", "V"]);
    assert!(!h.running(), "variable rectangles ask nothing more");
    let p = h.printed();
    assert_eq!(&p[p.len() - 4..p.len() - 2], ["2 frames made.", "4 picked objects were not text."], "the two slots are not text either");
    let all = h.all();
    assert_eq!(all.len(), 9);
    let (r1, _) = poly(&all[7]);
    same_pts(
        &r1,
        &[
            (-1.2499999999999996, -1.25, 0.0),
            (8.408774373259053, -1.25, 0.0),
            (8.408774373259053, 3.75, 0.0),
            (-1.2499999999999996, 3.75, 0.0),
        ],
    );
    let (r2, _) = poly(&all[8]);
    same_pts(
        &r2,
        &[
            (9.450961894323342, 2.950961894323343, 0.0),
            (29.94247385099999, 14.781741838613037, 0.0),
            (26.94247385099999, 19.97789426131967, 0.0),
            (6.450961894323342, 8.147114317029974, 0.0),
        ],
    );
}

/// Nothing chosen, or nothing that can be framed: the reference's lines, and nothing is asked or drawn.
#[test]
fn tcircle_with_no_text_to_frame_says_so() {
    let mut h = H::load(json!({
        "layers": [{ "name": "0" }],
        "entities": [
            { "id": 1, "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 1, "y2": 1 },
            { "id": 2, "type": "text", "layer": "0", "x": 30, "y": 0, "h": 2.5, "s": "  " }
        ]
    }));
    h.ty(&["TCIRCLE", ""]);
    assert_eq!(h.printed(), ["Command: TCIRCLE", "No texts to frame."]);
    h.ty(&["TCIRCLE", "ALL", ""]);
    assert!(!h.running());
    let p = h.printed();
    assert_eq!(
        &p[2..],
        [
            "Command: TCIRCLE",
            "2 found",
            "1 picked object was not text.",
            "1 text with no height or no words was skipped.",
            "No texts to frame."
        ]
    );
    assert_eq!(h.count(), 2);
    assert_eq!(h.undo_depth(), 0);
}

// ---------------------------------------------------------------------------------------------------------------
// CHAMFERNOTE (FP14.13)

fn corner(a: (f64, f64), b: (f64, f64), c: (f64, f64), d: (f64, f64)) -> H {
    H::load(json!({
        "layers": [{ "name": "0" }],
        "entities": [
            { "id": 1, "type": "line", "layer": "0", "x1": a.0, "y1": a.1, "x2": b.0, "y2": b.1 },
            { "id": 2, "type": "line", "layer": "0", "x1": b.0, "y1": b.1, "x2": c.0, "y2": c.1 },
            { "id": 3, "type": "line", "layer": "0", "x1": c.0, "y1": c.1, "x2": d.0, "y2": d.1 }
        ]
    }))
}

/// A 2 x 2 chamfer at the corner (10, 0) of two lines.
fn square_corner() -> H {
    corner((0.0, 0.0), (8.0, 0.0), (10.0, 2.0), (10.0, 10.0))
}

fn key_of(h: &H, id: u64) -> String {
    h.eng.doc().get(id).and_then(|e| e.extra.get("key").and_then(Value::as_str).map(str::to_string)).unwrap_or_default()
}

/// The words of a note (a text's or a multileader's).
fn words(h: &H, id: u64) -> String {
    match h.eng.doc().get(id).map(|e| e.geo.clone()) {
        Some(Geo::Text(t)) => t.s,
        Some(Geo::Mleader(m)) => m.s.unwrap_or_default(),
        other => panic!("not a note: {other:?}"),
    }
}

/// One pick places the note on a leader pointing at the corner the chamfer cut off; a pick that is no chamfer says why
/// and asks again. The chamfer and its sides get keys and the note names them; all of it is one undo step.
#[test]
fn chamfernote_places_a_note_on_a_leader_with_one_pick() {
    let mut h = square_corner();
    h.ty(&["CHAMFERNOTE"]);
    assert_eq!(h.prompt(), "Select the chamfer line (a line, or a straight piece of a polyline) [Settings]:");
    h.click(5.0, 5.0);
    assert_eq!(h.last(), "Nothing found there.");
    h.click(4.0, 0.0);
    assert_eq!(h.last(), "The chamfer needs a line on each side, touching its ends.");
    assert_eq!(h.prompt(), "Select the chamfer line (a line, or a straight piece of a polyline) [Settings]:", "it asks again");
    h.click(9.0, 1.0);
    assert!(!h.running());
    assert_eq!(
        h.printed(),
        [
            "Command: CHAMFERNOTE",
            "Nothing found there.",
            "The chamfer needs a line on each side, touching its ends.",
            "Chamfer note 2 x 45° placed.",
        ]
    );
    let all = h.all();
    assert_eq!(all.len(), 4);
    let Geo::Mleader(m) = &all[3].geo else { panic!("not a multileader: {:?}", all[3].geo) };
    assert_eq!((m.s.as_deref(), m.h, m.dir), (Some("2 x 45°"), Some(2.5), Some(1.0)));
    assert_eq!(m.pts.len(), 2);
    assert!(
        near(m.pts[0].x, 9.0) && near(m.pts[0].y, 1.0) && near(m.pts[1].x, 17.838834764831844) && near(m.pts[1].y, -7.838834764831843),
        "{:?}",
        m.pts
    );
    assert_eq!(m.st.as_ref().map(|s| Value::Object(s.clone())), Some(json!({ "asz": 2.5, "dogleg": 2.5, "gap": 0.625 })));
    assert_eq!((all[3].layer.as_deref(), all[3].color.clone()), (Some("0"), Some(Color::Null)));
    // the three lines have keys of their own, and the note names the chamfer first, then its sides
    let keys = [key_of(&h, 1), key_of(&h, 2), key_of(&h, 3)];
    assert!(keys.iter().all(|k| k.len() == 11 && k.starts_with('n') && k.bytes().all(|b| b.is_ascii_alphanumeric())), "{keys:?}");
    assert!(keys[0] != keys[1] && keys[1] != keys[2] && keys[0] != keys[2], "{keys:?}");
    assert_eq!(
        xd_of(&h, 4),
        Some(
            json!({ "CADCRAFT_CHAMFERNOTE": [[1000, "CN1"], [1000, keys[1]], [1070, 0], [1000, "multx"], [1000, "x"], [1000, keys[0]], [1000, keys[2]]] })
        )
    );
    assert_eq!(h.undo_depth(), 1, "the keys and the note are one undo step");
    assert!(h.sel().is_empty());
    // a second note on the same chamfer keeps the keys
    h.ty(&["CHN"]);
    h.click(9.0, 1.0);
    assert_eq!(h.last(), "Chamfer note 2 x 45° placed.");
    assert_eq!(h.count(), 5);
    assert_eq!([key_of(&h, 1), key_of(&h, 2), key_of(&h, 3)], keys);
    h.ty(&["U", "U"]);
    assert_eq!(h.count(), 3);
    assert_eq!(key_of(&h, 2), "", "undo takes the keys back too");
}

/// The note follows its chamfer: when the corner is cut deeper the words change in the same undo step (the
/// reference's own run of the same stretch). The MOVE cases are read from the reference's hook rather than run: a
/// move of the whole corner changes no number, and where no chamfer is left to measure the note keeps its words.
#[test]
fn chamfernote_follows_the_chamfer_when_the_corner_changes() {
    let mut h = square_corner();
    h.ty(&["CHAMFERNOTE"]);
    h.click(9.0, 1.0);
    assert_eq!(words(&h, 4), "2 x 45°");
    {
        let mut d = h.eng.doc_mut();
        let get = |d: &Doc, id: u64| d.get(id).cloned().expect("a line");
        let (mut a, mut b, mut c) = (get(&d, 1), get(&d, 2), get(&d, 3));
        if let (Geo::Line(a), Geo::Line(b), Geo::Line(c)) = (&mut a.geo, &mut b.geo, &mut c.geo) {
            a.x2 = 6.0;
            (b.x1, b.x2, b.y2) = (6.0, 10.0, 4.0);
            c.y1 = 4.0;
        }
        d.change("stretch", |d| {
            d.update(1, a)?;
            d.update(2, b)?;
            d.update(3, c).map(|_| ())
        })
        .expect("stretched");
    }
    assert_eq!(words(&h, 4), "4 x 45°");
    assert_eq!(h.undo_depth(), 2, "the new words are part of the stretch's step");
    h.ty(&["U"]);
    assert_eq!(words(&h, 4), "2 x 45°");
    // MOVE of the whole corner changes no number; a move of one side alone leaves no chamfer, and the note keeps its words
    h.set_sel(&[1, 2, 3]);
    h.ty(&["MOVE", "0,0", "5,5"]);
    assert_eq!(words(&h, 4), "2 x 45°");
    h.set_sel(&[3]);
    h.ty(&["MOVE", "0,0", "50,0"]);
    assert_eq!(words(&h, 4), "2 x 45°");
}

/// Option Settings asks the format, the sign and the place with the reference's words, keeps them in the drawing
/// (`doc.meta.mech`), and the next note is written with them: C2 along the chamfer.
#[test]
fn chamfernote_settings_write_c2_along_the_chamfer() {
    let mut h = square_corner();
    h.ty(&["CHAMFERNOTE", "S"]);
    assert_eq!(
        h.prompt(),
        "Write chamfer notes as [Distance and angle (2 x 45°)/Two distances (2 x 2)/C and the distance (C2)/Length and angle (2.83 / 45°)] <D>:"
    );
    h.ty(&["C"]);
    assert_eq!(h.prompt(), "Multiplier sign [x (the letter)/× (the multiplication sign) (M)] <X>:");
    h.ty(&["M"]);
    assert_eq!(h.prompt(), "Place the note [On a leader (L)/Along the chamfer] <L>:");
    h.ty(&["A"]);
    assert_eq!(
        h.last(),
        "New chamfer notes are written as C and the distance (C2), with × (the multiplication sign), along the chamfer. Notes already placed keep the way they were written; they change their numbers when the chamfer changes."
    );
    assert_eq!(h.eng.doc().meta.get("mech"), Some(&json!({ "fmt": "c", "mult": "×", "place": "along" })));
    assert_eq!(h.prompt(), "Select the chamfer line (a line, or a straight piece of a polyline) [Settings]:", "back at the pick");
    h.click(9.0, 1.0);
    assert_eq!(h.last(), "Chamfer note C2 placed.");
    let all = h.all();
    let Geo::Text(t) = &all[3].geo else { panic!("not a text: {:?}", all[3].geo) };
    assert_eq!((t.s.as_str(), t.h, t.ha.as_deref(), t.va.as_deref(), t.wf), ("C2", 2.5, Some("center"), Some("baseline"), Some(1.0)));
    assert!(
        near(t.x, 10.060660171779821) && near(t.y, -0.060660171779821415) && near(t.rot.unwrap_or(0.0), std::f64::consts::FRAC_PI_4),
        "{t:?}"
    );
    let keys = [key_of(&h, 1), key_of(&h, 2), key_of(&h, 3)];
    assert_eq!(
        xd_of(&h, 4),
        Some(
            json!({ "CADCRAFT_CHAMFERNOTE": [[1000, "CN1"], [1000, keys[1]], [1070, 0], [1000, "c"], [1000, "u"], [1000, keys[0]], [1000, keys[2]]] })
        )
    );
    // Enter at each setting keeps it; Enter at the pick ends the command
    h.ty(&["CHAMFERNOTE", "S", "", "", ""]);
    assert_eq!(h.eng.doc().meta.get("mech"), Some(&json!({ "fmt": "c", "mult": "×", "place": "along" })));
    h.ty(&[""]);
    assert!(!h.running());
    assert_eq!(h.count(), 4);
}

/// Unequal legs under format C are written as the two legs, and the command says so; the count goes in front; the
/// note's size and leader come from the dimension settings, its decimals too.
#[test]
fn chamfernote_counts_alike_features_and_falls_back_from_c_for_unequal_legs() {
    let mut h = corner((0.0, 0.0), (7.0, 0.0), (10.0, 1.5), (10.0, 10.0));
    {
        let mut d = h.eng.doc_mut();
        d.meta.insert("mech".into(), json!({ "fmt": "c", "count": true }));
        for (k, v) in [("txt", 3.0), ("scale", 2.0), ("asz", 1.5), ("gap", 0.0), ("dec", 3.0)] {
            d.current.dim.insert(k.into(), json!(v));
        }
        d.current.color = Color::Num(2.0);
    }
    h.ty(&["CHAMFERNOTE"]);
    h.click(8.5, 0.75);
    assert_eq!(h.prompt(), "How many alike (written first, such as 4x) <1>:");
    h.ty(&["4"]);
    assert_eq!(
        h.printed(),
        [
            "Command: CHAMFERNOTE",
            "Chamfer note 4x 3 x 1.5 placed.",
            "The two distances are not equal, so the note is written as 4x 3 x 1.5."
        ]
    );
    let all = h.all();
    let Geo::Mleader(m) = &all[3].geo else { panic!("not a multileader") };
    assert_eq!((m.s.as_deref(), m.h, m.dir), (Some("4x 3 x 1.5"), Some(6.0), Some(1.0)));
    assert!(near(m.pts[1].x, 35.33281572999748) && near(m.pts[1].y, -12.666407864998737), "{:?}", m.pts);
    assert_eq!(m.st.as_ref().map(|s| Value::Object(s.clone())), Some(json!({ "asz": 3, "dogleg": 3, "gap": 0 })));
    assert_eq!(all[3].color, Some(Color::Num(2.0)), "the current color");
    let rows = xd_of(&h, 4).and_then(|x| x.get("CADCRAFT_CHAMFERNOTE").cloned()).expect("the record");
    assert_eq!(rows.as_array().map(Vec::len), Some(8));
    assert_eq!(rows.get(7), Some(&json!([1070, 4])), "the count is kept");
    // a count that is not 1 to 999, or not whole, is 1
    for typed in ["1000", "2.5"] {
        h.ty(&["CHAMFERNOTE"]);
        h.click(8.5, 0.75);
        h.ty(&[typed]);
        let p = h.printed();
        assert_eq!(p[p.len() - 2], "Chamfer note 3 x 1.5 placed.", "{typed}");
    }
    // length and angle along the chamfer, with the dimensions' 3 decimals
    h.eng.doc_mut().meta.insert("mech".into(), json!({ "fmt": "lenang", "mult": "×", "place": "along", "count": true }));
    h.ty(&["CHAMFERNOTE"]);
    h.click(8.5, 0.75);
    h.ty(&[""]);
    assert_eq!(h.last(), "Chamfer note 3.354 / 26.57° placed.");
    let all = h.all();
    let Geo::Text(t) = &all[6].geo else { panic!("not a text") };
    assert_eq!((t.s.as_str(), t.h), ("3.354 / 26.57°", 6.0));
    assert!(near(t.x, 10.10996894379985) && near(t.y, -2.4699378875996967) && near(t.rot.unwrap_or(0.0), 0.4636476090008061), "{t:?}");
}

/// A plate drawn as one closed polyline: the piece under the pick is the chamfer, the one object carries the key for
/// the chamfer and both sides, and the note follows when the polyline's corners move.
#[test]
fn chamfernote_reads_a_polylines_piece_and_follows_it() {
    let mut h = H::load(json!({
        "layers": [{ "name": "0" }],
        "entities": [{ "id": 1, "type": "poly", "layer": "0", "closed": true, "pts": [
            { "x": 0, "y": 0, "b": 0 }, { "x": 35, "y": 0, "b": 0 }, { "x": 40, "y": 5, "b": 0 }, { "x": 40, "y": 20, "b": 0 }, { "x": 0, "y": 20, "b": 0 }] }]
    }));
    h.ty(&["CHAMFERNOTE"]);
    h.click(37.5, 2.5);
    assert_eq!(h.printed(), ["Command: CHAMFERNOTE", "Chamfer note 5 x 45° placed."]);
    let k = key_of(&h, 1);
    assert!(!k.is_empty());
    assert_eq!(
        xd_of(&h, 2),
        Some(json!({ "CADCRAFT_CHAMFERNOTE": [[1000, "CN1"], [1000, k], [1070, 1], [1000, "multx"], [1000, "x"], [1000, k], [1000, k]] }))
    );
    let all = h.all();
    let Geo::Mleader(m) = &all[1].geo else { panic!("not a multileader") };
    assert!(
        near(m.pts[0].x, 37.5) && near(m.pts[0].y, 2.5) && near(m.pts[1].x, 46.338834764831844) && near(m.pts[1].y, -6.338834764831843),
        "{:?}",
        m.pts
    );
    {
        let mut d = h.eng.doc_mut();
        let mut p = d.get(1).cloned().expect("the plate");
        if let Geo::Poly(poly) = &mut p.geo {
            poly.pts[1].x = 30.0;
            poly.pts[2].y = 10.0;
        }
        d.change("grip", |d| d.update(1, p).map(|_| ())).expect("moved");
    }
    assert_eq!(words(&h, 2), "10 x 45°");
}

// ---------------------------------------------------------------------------------------------------------------
// BOXJOINT (FP14.14)

/// What the reference run printed for each object: a polyline's layer, point count, the checksum Σ (i + 1)·(x + 2y)
/// and first point; a text's layer, words, place and height.
#[derive(Debug)]
enum Brief {
    Poly(&'static str, usize, f64, f64, f64),
    Text(&'static str, &'static str, f64, f64, f64),
}

fn same_brief(got: &[Entity], want: &[Brief]) {
    assert_eq!(got.len(), want.len());
    for (e, w) in got.iter().zip(want) {
        assert_eq!(e.color, Some(Color::Null), "ByLayer: {w:?}");
        match (&e.geo, w) {
            (Geo::Poly(p), Brief::Poly(layer, n, sum, x0, y0)) => {
                assert_eq!((e.layer.as_deref(), p.closed, p.pts.len()), (Some(*layer), Some(true), *n), "{w:?}");
                let got: f64 = p.pts.iter().enumerate().map(|(i, v)| (i as f64 + 1.0) * (v.x + 2.0 * v.y)).sum();
                assert!((got - sum).abs() <= 1e-9 * sum.abs(), "{w:?}: checksum {got}");
                assert!(near(p.pts[0].x, *x0) && near(p.pts[0].y, *y0) && p.pts.iter().all(|v| v.bulge() == 0.0), "{w:?}: {:?}", p.pts[0]);
            }
            (Geo::Text(t), Brief::Text(layer, s, x, y, h)) => {
                assert_eq!((e.layer.as_deref(), t.s.as_str()), (Some(*layer), *s));
                assert!(near(t.x, *x) && near(t.y, *y) && near(t.h, *h), "{w:?}: {t:?}");
                assert_eq!((t.rot, t.ha.as_deref(), t.va.as_deref(), t.wf), (Some(0.0), Some("center"), Some("middle"), Some(1.0)));
            }
            (geo, w) => panic!("{geo:?} is not {w:?}"),
        }
    }
}

fn layer_list(h: &H) -> Vec<(String, Color, bool)> {
    h.eng.doc().layers.values().map(|l| (l.name.clone(), l.color.clone(), l.on)).collect()
}

/// -BOXJOINT prints the fingers as fitted and asks the corner: six panels in a row as closed polylines on layer BOX,
/// each panel's name on layer BOX-TEXT, both layers made, in one undo step.
#[test]
fn boxjoint_draws_the_six_panels_of_a_closed_box() {
    let mut h = H::new();
    h.ty(&["-BOXJOINT"]);
    assert_eq!(h.prompt(), "Lower-left corner of the first panel [Width/Depth/Height/Measure/Thickness/Finger/Kerf/FIt/TYpe]:");
    assert_eq!(
        h.last(),
        "Finger width as fitted: 8.5455 (11 fingers) along the width, 7.7143 (7 fingers) along the depth, 6.8 (5 fingers) up the corners."
    );
    h.ty(&["10,20"]);
    assert!(!h.running());
    assert_eq!(
        h.printed(),
        [
            "Command: -BOXJOINT",
            "Finger width as fitted: 8.5455 (11 fingers) along the width, 7.7143 (7 fingers) along the depth, 6.8 (5 fingers) up the corners.",
            "Box with finger joints: 6 panels for a box 100 × 60 × 40 outside.",
        ]
    );
    assert_eq!(
        layer_list(&h),
        [
            ("0".to_string(), Color::Num(7.0), true),
            ("BOX".to_string(), Color::Num(1.0), true),
            ("BOX-TEXT".to_string(), Color::Num(3.0), true)
        ]
    );
    same_brief(
        &h.all(),
        &[
            Brief::Poly("BOX", 68, 390931.99999999994, 21.545454545454547, 20.0),
            Brief::Text("BOX-TEXT", "Bottom", 60.0, 50.0, 5.0),
            Brief::Poly("BOX", 68, 639608.0000000002, 127.54545454545455, 20.0),
            Brief::Text("BOX-TEXT", "Top", 166.0, 50.0, 5.0),
            Brief::Poly("BOX", 60, 651719.9999999999, 233.54545454545453, 23.0),
            Brief::Text("BOX-TEXT", "Front", 272.0, 40.0, 5.0),
            Brief::Poly("BOX", 60, 845700.0, 339.54545454545456, 23.0),
            Brief::Text("BOX-TEXT", "Back", 378.0, 40.0, 5.0),
            Brief::Poly("BOX", 44, 542124.0, 444.7142857142857, 23.0),
            Brief::Text("BOX-TEXT", "Left", 464.0, 40.0, 5.0),
            Brief::Poly("BOX", 44, 607464.0000000001, 510.7142857142857, 23.0),
            Brief::Text("BOX-TEXT", "Right", 530.0, 40.0, 5.0),
        ],
    );
    assert_eq!(h.undo_depth(), 1, "one undo step");
    h.ty(&["U"]);
    assert_eq!(h.count(), 0);
}

/// The options change the recipe with the reference's prompts, defaults and lines; a recipe that makes no box is told
/// and a click then places nothing; a sliding-lid box with inside sizes, a kerf and a loose fit is drawn; and the
/// recipe is the starting one the next time.
#[test]
fn boxjoint_options_make_a_sliding_lid_box_and_are_remembered() {
    let mut h = H::new();
    h.ty(&["-BOXJOINT", "10,20"]);
    h.ty(&["BOXJOINT", "W"]);
    assert_eq!(h.prompt(), "Width of the box <100>:");
    h.ty(&["120"]);
    assert_eq!(
        h.last(),
        "Finger width as fitted: 7.6 (15 fingers) along the width, 7.7143 (7 fingers) along the depth, 6.8 (5 fingers) up the corners."
    );
    h.ty(&["D", "80", "H", "50", "T"]);
    assert_eq!(h.prompt(), "Material thickness <3>:");
    h.ty(&["4", "F"]);
    assert_eq!(h.prompt(), "Finger width wanted <8>:");
    h.ty(&["10", "K"]);
    assert_eq!(h.prompt(), "Kerf of the laser (0 for none) <0>:");
    h.ty(&["0.2"]);
    assert_eq!(
        h.last(),
        "Finger width as fitted: 10.1818 (11 fingers) along the width, 10.2857 (7 fingers) along the depth, 8.4 (5 fingers) up the corners."
    );
    h.ty(&["M"]);
    let p = h.printed();
    assert_eq!(
        &p[p.len() - 2..],
        [
            "Sizes are now read as: Inside sizes",
            "Finger width as fitted: 9.2308 (13 fingers) along the width, 8.8889 (9 fingers) along the depth, 10 (5 fingers) up the corners.",
        ]
    );
    h.ty(&["FI"]);
    assert_eq!(h.prompt(), "Fit of the joints [Loose/Snug/Tight] <S>:");
    h.ty(&["L", "TY"]);
    assert_eq!(h.prompt(), "Kind of box [Closed/Open top/Sliding lid] <C>:");
    h.ty(&["S"]);
    let sliding = "Finger width as fitted: 9.2308 (13 fingers) along the width, 8.8889 (9 fingers) along the depth, 9.2 (5 fingers) up the back corners, 10 (5 fingers) up the front corners.";
    assert_eq!(h.last(), sliding);
    // a kerf below zero and a width of zero are not taken
    for bad in [["K", "-1"], ["W", "0"]] {
        h.ty(&bad);
        let p = h.printed();
        assert_eq!(
            &p[p.len() - 2..],
            ["Each size, the thickness and the finger width must be a number above zero; the kerf zero or more.", sliding],
            "{bad:?}"
        );
    }
    // a finger thinner than half the sheet: told, and a click then places nothing
    h.ty(&["F", "1"]);
    assert_eq!(h.last(), "The finger is narrower than half the material thickness. Use 2 or more.");
    h.click(5.0, 5.0);
    assert!(h.running());
    assert_eq!(h.count(), 12);
    h.ty(&["F", "10", "500,0"]);
    assert!(!h.running());
    let p = h.printed();
    assert_eq!(
        &p[p.len() - 3..],
        [
            sliding,
            "Box with finger joints: 6 panels for a box 128 × 88 × 62.2 outside.",
            "The kerf of 0.2 is already in these outlines: leave Kerf at 0 for layer BOX in the Laser panel.",
        ]
    );
    let all = h.all();
    assert_eq!(all.len(), 25);
    same_brief(
        &all[12..],
        &[
            Brief::Poly("BOX", 84, 2366468.999999999, 513.3807692307693, 0.0),
            Brief::Text("BOX-TEXT", "Bottom", 564.1, 44.099999999999994, 5.0),
            Brief::Poly("BOX", 44, 733686.2000000002, 649.4807692307693, 4.0),
            Brief::Text("BOX-TEXT", "Front", 700.3000000000001, 27.1, 5.0),
            Brief::Poly("BOX", 48, 1037205.7999999998, 785.6807692307692, 4.0),
            Brief::Poly("BOX", 4, 9505.0, 780.6, 54.2),
            Brief::Text("BOX-TEXT", "Back", 836.5, 31.200000000000003, 5.0),
            Brief::Poly("BOX", 42, 911779.233333333, 921.5388888888888, 4.0),
            Brief::Text("BOX-TEXT", "Left", 952.6999999999999, 31.200000000000003, 5.0),
            Brief::Poly("BOX", 42, 998647.8333333335, 1017.7388888888888, 4.0),
            Brief::Text("BOX-TEXT", "Right", 1048.8999999999999, 31.200000000000003, 5.0),
            Brief::Poly("BOX", 8, 47105.20000000001, 1101.0, 0.0),
            Brief::Text("BOX-TEXT", "Lid", 1165.0, 44.099999999999994, 5.0),
        ],
    );
    assert_eq!(h.undo_depth(), 2);
    // the recipe is where the next box starts
    h.ty(&["-BOXJOINT"]);
    assert_eq!(h.last(), sliding);
    h.ty(&["W"]);
    assert_eq!(h.prompt(), "Width of the box <120>:");
    h.ty(&["", ""]);
    assert!(!h.running());
    assert_eq!(h.last(), "*Cancel*");
    assert_eq!(h.count(), 25);
}

/// The reference's refusals, word for word.
#[test]
fn boxjoint_says_why_a_recipe_makes_no_box() {
    let mut h = H::new();
    h.ty(&["-BOXJOINT", "T", "11"]);
    assert_eq!(
        h.last(),
        "The material is thicker than a quarter of the smallest side (40). Use a thickness of 10 or less, or a bigger box."
    );
    h.ty(&["T", "3", "D", "26"]);
    assert_eq!(h.last(), "The depth is too short for three fingers of that width. Use a finger of 6.666 or less, or a bigger box.");
    h.ty(&["D", "60", "K", "9"]);
    assert_eq!(h.last(), "The finger is narrower than the kerf. Choose a wider finger.");
    h.ty(&["K", "0", "TY", "S", "W", "30", "D", "30", "H", "60", "F", "4", "T", "6"]);
    assert_eq!(h.last(), "The box is too narrow for a sliding lid with this thickness. Make it wider.");
    h.ty(&[""]);
    assert!(!h.running());
    assert_eq!(h.count(), 0);
    assert_eq!(layer_list(&h).len(), 1, "no layer is made for a box that was not drawn");
}

/// A drawing in inches starts from round inch sizes; a BOX layer the drawing already has is kept as it is, and the
/// command says when what it drew does not show.
#[test]
fn boxjoint_in_inches_keeps_an_existing_box_layer_and_says_when_it_is_off() {
    let mut h = H::load(json!({ "layers": [{ "name": "0" }, { "name": "BOX", "color": 5, "on": false }], "meta": { "units": "inches" } }));
    h.ty(&["-BOXJOINT"]);
    assert_eq!(
        h.last(),
        "Finger width as fitted: 0.2885 (13 fingers) along the width, 0.3214 (7 fingers) along the depth, 0.25 (5 fingers) up the corners."
    );
    h.ty(&["TY", "O", "0,0"]);
    let p = h.printed();
    assert_eq!(
        &p[p.len() - 3..],
        [
            "Finger width as fitted: 0.2885 (13 fingers) along the width, 0.3214 (7 fingers) along the depth, 0.275 (5 fingers) up the corners.",
            "Box with finger joints: 5 panels for a box 4 × 2.5 × 1.5 outside.",
            "Layer BOX is off or frozen, so what was drawn there does not show.",
        ]
    );
    assert_eq!(
        layer_list(&h),
        [
            ("0".to_string(), Color::Num(7.0), true),
            ("BOX".to_string(), Color::Num(5.0), false),
            ("BOX-TEXT".to_string(), Color::Num(3.0), true)
        ]
    );
    let all = h.all();
    assert_eq!(all.len(), 10);
    same_brief(
        &all[..2],
        &[
            Brief::Poly("BOX", 76, 14297.500000000004, 0.41346153846153844, 0.0),
            Brief::Text("BOX-TEXT", "Bottom", 2.0, 1.25, 0.1968503937007874),
        ],
    );
}
