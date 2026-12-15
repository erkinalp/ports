//! The 0.14.2 forward-port, slice U4: UNITS says that angles stay in degrees when lengths are in feet and inches
//! (`commands.js` of 0.14.2, the line after `cmd.units.typing`). Driven end to end with a stub host and typed lines;
//! the words are the real catalog files, merged in the order the window lays them (0.5's `en.json`, then
//! `0.12.1/en.json`, `0.14.0/en.json`, `0.14.2/en.json`).
//!
//! Expected lines: the order is the reference's (`cmd.units.set`, `cmd.units.typing`, `cmd.units.angles`, then
//! `cmd.units.inches` when the drawing's unit is not inches), read from the 0.14.2 source; the texts are the catalog's.

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::entity::Entity;
use cc_cad_geom::geom::Bounds;
use cc_engine::{Engine, Host, Lang};
use cc_geom::P2;
use serde_json::Value;

struct Stub(Rc<RefCell<Vec<String>>>);

impl Host for Stub {
    fn print(&mut self, s: &str) {
        self.0.borrow_mut().push(s.into());
    }
    fn prompt(&mut self, _s: &str) {}
    fn cursor(&self) -> Option<P2> {
        Some(P2::new(0.0, 0.0))
    }
    fn selection(&self) -> Vec<u64> {
        Vec::new()
    }
    fn set_selection(&mut self, _ids: &[u64]) {}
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

fn catalog() -> serde_json::Map<String, Value> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/lang/cadcraft/");
    let mut all = serde_json::Map::new();
    for f in ["en.json", "0.12.1/en.json", "0.14.0/en.json", "0.14.2/en.json"] {
        let text = std::fs::read_to_string(format!("{dir}{f}")).unwrap_or_else(|e| panic!("{f}: {e}"));
        let v: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{f}: {e}"));
        for (k, s) in v.as_object().unwrap_or_else(|| panic!("{f}: not an object")) {
            all.insert(k.clone(), s.clone());
        }
    }
    all
}

/// Run UNITS with the typed answers on a new drawing → the lines printed after the command's own line.
fn units(answers: &[&str]) -> Vec<String> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut eng = Engine::new(Doc::new(), Box::new(Stub(Rc::clone(&log))), Lang::new(&Value::Object(catalog())));
    eng.text("UNITS");
    for a in answers {
        eng.text(a);
    }
    assert!(eng.running().is_none(), "UNITS ended");
    let p = log.borrow().clone();
    let from = p.iter().rposition(|l| l.starts_with("Command: ")).map_or(0, |i| i + 1);
    p[from..].to_vec()
}

fn word(key: &str) -> String {
    catalog().get(key).and_then(Value::as_str).unwrap_or_else(|| panic!("{key} is in no catalog file")).to_string()
}

#[test]
fn in_feet_and_inches_units_says_that_angles_stay_in_degrees() {
    let angles = word("cmd.units.angles");
    assert_eq!(
        angles,
        "Angles are separate from lengths: they always show in degrees, such as 17.6°, even in feet and inches. To change how angles show, type AUNITS."
    );
    // Architectural and Engineering are the two formats in feet and inches
    for answers in [["A", ""], ["E", ""]] {
        let lines = units(&answers);
        let at = lines.iter().position(|l| *l == word("cmd.units.typing")).unwrap_or_else(|| panic!("no typing line in {lines:?}"));
        assert_eq!(lines.get(at + 1), Some(&angles), "the angles line follows the typing line: {lines:?}");
        assert_eq!(lines.iter().filter(|l| **l == angles).count(), 1);
    }
}

#[test]
fn in_decimal_units_the_angles_line_is_not_printed() {
    let lines = units(&["D", ""]);
    assert!(!lines.is_empty(), "UNITS printed its result");
    assert!(!lines.contains(&word("cmd.units.angles")), "{lines:?}");
    assert!(!lines.contains(&word("cmd.units.typing")), "{lines:?}");
}
