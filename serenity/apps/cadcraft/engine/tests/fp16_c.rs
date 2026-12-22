//! The 0.16.0 forward-port, slice c, driven end to end through the command line with a stub host.
//!
//! FP16.30, DIMREBUILD reads angular dimensions. The seed is two angular dimensions exploded into loose pieces (what
//! EXPLODE leaves of our own), the second with its number changed to 50. The expected objects, counts and points are
//! 0.16.0's `dim-rebuild.js` and `dim-rebuild-cmd.js` run under node on the same seed (`scanLoose`, `applyRebuild`);
//! the printed lines are the catalog's words (0.16.0's `dimreb.kind.angular` laid over the earlier files). The ordinate
//! dimension of the same reference slice is not in this tree (see the report) and is not tested here.
//! The hostile inputs are this port's own.

#![recursion_limit = "1024"]

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::entity::{Entity, Geo};
use cc_cad_geom::corners::explode_entity;
use cc_cad_geom::geom::Bounds;
use cc_engine::cmd::dimrebuild::{keeps_text, scan_loose};
use cc_engine::{Engine, Host, Lang};
use cc_geom::P2;
use serde_json::{Value, json};

#[derive(Default)]
struct Log {
    printed: Vec<String>,
    last_prompt: String,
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
        Some(P2::new(0.0, 0.0))
    }
    fn selection(&self) -> Vec<u64> {
        self.0.borrow().selection.clone()
    }
    fn set_selection(&mut self, ids: &[u64]) {
        self.0.borrow_mut().selection = ids.to_vec();
    }
    fn pick_at(&self, _doc: &Doc, _p: P2) -> Option<u64> {
        None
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
    fn with(doc: Doc) -> H {
        let log = Rc::new(RefCell::new(Log::default()));
        H { eng: Engine::new(doc, Box::new(Stub(Rc::clone(&log))), lang()), log }
    }
    fn ty(&mut self, lines: &[&str]) {
        for l in lines {
            self.eng.text(l);
        }
    }
    fn since_command(&self) -> Vec<String> {
        let p = self.log.borrow().printed.clone();
        let from = p.iter().rposition(|l| l.starts_with("Command: ")).map_or(0, |i| i + 1);
        p.get(from..).map(<[String]>::to_vec).unwrap_or_default()
    }
    fn count(&self) -> usize {
        self.eng.doc().all().len()
    }
    fn dims(&self) -> Vec<Entity> {
        self.eng.doc().all().into_iter().filter(|e| matches!(e.geo, Geo::Dim(_))).collect()
    }
}

fn at(c: (f64, f64), th: f64, r: f64) -> Value {
    json!({ "x": c.0 + r * th.cos(), "y": c.1 + r * th.sin() })
}

/// Two legs, and an angular dimension of `deg` degrees (its number `text`, when given) exploded into loose pieces.
fn seed_angle(doc: &mut Doc, c: (f64, f64), deg: f64, text: Option<&str>) {
    let b = deg.to_radians();
    doc.change("seed", |d| {
        for th in [0.0, b] {
            let p = at(c, th, 50.0);
            d.add(Entity::from_value(&json!({ "type": "line", "layer": "0", "x1": c.0, "y1": c.1, "x2": p["x"], "y2": p["y"] })))?;
        }
        let dim = Entity::from_value(&json!({
            "type": "dim", "kind": "angular", "layer": "0", "color": null, "text": "",
            "st": { "txt": 2.5, "asz": 2.5, "exe": 1.25, "exo": 0.625, "gap": 0.625, "dli": 3.75, "dec": 2, "adec": 0, "scale": 1, "tad": 1, "zin": 8 },
            "c": { "x": c.0, "y": c.1 }, "p1": at(c, 0.0, 50.0), "p2": at(c, b, 50.0), "loc": at(c, b / 2.0, 30.0)
        }));
        for mut e in explode_entity(&dim, None).expect("a dimension explodes") {
            if let (Some(s), Geo::Text(t)) = (text, &mut e.geo) {
                t.s = s.into();
            }
            e.id = None;
            d.add(e)?;
        }
        Ok(())
    })
    .expect("seeded");
}

const ASK: &str = "All without doubts, or Enter to leave the drawing as it is [All] [All]:";

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// DIMREBUILD lists an angular dimension, A makes it: one dimension that says 45°, the five loose pieces gone, the two
/// legs kept, one Undo brings it all back; the wrong number (50 on an arc of 60) is listed doubtful and left alone.
#[test]
fn dimrebuild_reads_angular_dimensions() {
    let mut doc = Doc::new();
    seed_angle(&mut doc, (0.0, 0.0), 45.0, None);
    seed_angle(&mut doc, (200.0, 0.0), 60.0, Some("50\u{B0}"));
    let mut h = H::with(doc);
    assert_eq!(h.count(), 14);
    h.ty(&["DIMREBUILD"]);
    // top to bottom: the 60 degree one (its number sits higher)
    assert_eq!(
        h.since_command(),
        [
            "2 found (2 angular), 1 doubtful.",
            "  1. Angular \u{b7} 50\u{b0} \u{b7} measured 60\u{b0} \u{b7} the number does not fit the drawn size",
            "  2. Angular \u{b7} 45\u{b0} \u{b7} measured 45\u{b0}",
        ]
    );
    assert_eq!(h.log.borrow().last_prompt, ASK);
    h.ty(&["A"]);
    assert_eq!(h.since_command().last().map(String::as_str), Some("1 dimensions made. 5 loose pieces deleted."));
    assert_eq!(h.count(), 14 - 5 + 1);
    let dims = h.dims();
    let [d] = dims.as_slice() else { panic!("one dimension, got {}", dims.len()) };
    let Geo::Dim(dim) = &d.geo else { panic!("a dimension") };
    // the reference's dimension: c, p1 and p2 on the arc, loc on it, no text of its own
    assert_eq!(dim.kind(), "angular");
    let (c, p1, p2, loc) = (dim.c.expect("c"), dim.p1.expect("p1"), dim.p2.expect("p2"), dim.loc.expect("loc"));
    assert!(near(c.x, 0.0) && near(c.y, 0.0), "{c:?}");
    assert!(near(p1.x, 30.0) && near(p1.y, 0.0), "{p1:?}");
    assert!(near(p2.x, 21.213203435596427) && near(p2.y, 21.213203435596427), "{p2:?}");
    assert!(near(loc.x, 27.716385975338607) && near(loc.y, 11.480502970952696), "{loc:?}");
    assert_eq!(dim.text.as_deref(), Some(""));
    assert_eq!(cc_cad_geom::dims::dim_text(d), "45\u{b0}");
    // one Undo brings all the pieces back
    h.eng.doc_mut().undo();
    assert_eq!((h.count(), h.dims().len()), (14, 0));
}

/// An angle keeps its text only when the number is not what the dimension shows (`keepsText`).
#[test]
fn angular_find_keeps_text_only_when_the_number_differs() {
    let mut doc = Doc::new();
    seed_angle(&mut doc, (0.0, 0.0), 45.0, Some("50\u{B0}"));
    let found = scan_loose(&doc, None);
    let [f] = found.finds.as_slice() else { panic!("one find") };
    assert!(keeps_text(f, 1.0));
    let mut doc = Doc::new();
    seed_angle(&mut doc, (0.0, 0.0), 45.0, None);
    let found = scan_loose(&doc, None);
    let [f] = found.finds.as_slice() else { panic!("one find") };
    assert!(!keeps_text(f, 1.0) && found.stats.kind(cc_cad_geom::dimrebuild::Kind::Angular) == 1);
}

/// An angle written with a decimal the style does not show: the dimension gets the decimals (`adec`) the old number had.
#[test]
fn angular_decimals_come_from_the_old_number() {
    let mut doc = Doc::new();
    seed_angle(&mut doc, (0.0, 0.0), 30.5, Some("30.5\u{B0}"));
    let mut h = H::with(doc);
    h.ty(&["DIMREBUILD", "A"]);
    let dims = h.dims();
    let [d] = dims.as_slice() else { panic!("one dimension, got {}", dims.len()) };
    assert_eq!(cc_cad_geom::dims::dim_text(d), "30.5\u{b0}");
}

/// Hostile input: nothing to find, a selection of nothing, and an angle number with no arc.
#[test]
fn dimrebuild_with_angle_texts_but_no_drawing_finds_nothing() {
    let mut doc = Doc::new();
    doc.change("seed", |d| {
        for s in ["45\u{B0}", "999999\u{B0}", "-3\u{B0}", "\u{B0}"] {
            d.add(Entity::from_value(&json!({ "type": "text", "layer": "0", "s": s, "x": 0, "y": 0, "h": 2.5, "rot": 0 })))?;
        }
        Ok(())
    })
    .expect("seeded");
    let mut h = H::with(doc);
    h.ty(&["DIMREBUILD"]);
    let said = h.since_command();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(h.eng.running().is_none());
}

// ---------------------------------------------------------------------------------------------- FP16.31 PBTABLE

fn door() -> Value {
    json!({
        "blocks": [{
            "name": "DOOR", "base": { "x": 0, "y": 0 },
            "entities": [{ "type": "line", "x1": 0, "y1": 0, "x2": 10, "y2": 0, "bpk": 5 }],
            "bp": {
                "params": [{ "name": "W", "expr": "300", "min": 100, "max": 900, "step": 50 }],
                "tables": [{ "name": "Sizes", "cols": ["W"], "rows": [{ "name": "Small", "vals": ["300"] }, { "name": "Large", "vals": ["600"] }] }]
            }
        }],
        "entities": [{ "type": "insert", "block": "DOOR", "x": 0, "y": 0 }]
    })
}

/// PBTABLE (SIZETABLE, LOOKUPTABLE) is registered like BPARAMS, and where the window has no manager it says exactly
/// what BPARAMS says (the reference: `bparams(c, !!c.host.blockParamsManager)` for both).
#[test]
fn pbtable_is_the_block_manager_and_has_two_aliases() {
    let run = |cmd: &str| {
        let mut d = Doc::new();
        d.load(&door());
        let id = d.entities().find(|e| matches!(e.geo, Geo::Insert(_))).and_then(|e| e.id).expect("an insert");
        let mut h = H::with(d);
        h.log.borrow_mut().selection = vec![id];
        h.ty(&[cmd, "D"]);
        h.since_command()
    };
    let h = H::with(Doc::new());
    for name in ["PBTABLE", "SIZETABLE", "LOOKUPTABLE"] {
        let cmd = h.eng.lookup(name).unwrap_or_else(|| panic!("{name} is a command"));
        assert_eq!((cmd.name, cmd.no_repeat, cmd.keep_selection), ("PBTABLE", true, true), "{name}");
    }
    let by_manager = run("BPARAMS");
    assert!(by_manager.iter().any(|l| l.contains("DOOR")), "{by_manager:?}");
    for name in ["PBTABLE", "SIZETABLE", "LOOKUPTABLE"] {
        assert_eq!(run(name), by_manager, "{name}");
    }
    // no block named: the same question and the same refusal
    let mut h = H::with(Doc::new());
    h.ty(&["PBTABLE", "NoSuchBlock"]);
    assert!(h.since_command().iter().any(|l| l == "There is no block called NoSuchBlock."));
}
