//! What CadCraft 0.15.0 fixed that applies to this port (forward-port slice c): the QR code's timing squares, the
//! words for a mixed selection, and the alias import taking a plain list. A check that a new drawing is unchanged is
//! here too (the reference's fix is for a panel this port does not have).
//!
//! The catalog is the real files laid over each other: 0.5's `en.json`, then 0.12.1, 0.14.0, 0.14.2 and 0.15.0.

#![recursion_limit = "1024"]

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::entity::{Entity, Geo};
use cc_cad_geom::geom::Bounds;
use cc_cad_geom::qrencode::{Ecc, encode_qr};
use cc_engine::lisp::aliases::list_to_pgp;
use cc_engine::props::{groups_of, type_counts};
use cc_engine::{Engine, Host, Lang};
use cc_geom::P2;
use serde_json::{Value, json};

#[derive(Default)]
struct Log {
    printed: Vec<String>,
    aliases: String,
}

struct Stub(Rc<RefCell<Log>>);

impl Host for Stub {
    fn print(&mut self, s: &str) {
        self.0.borrow_mut().printed.push(s.into());
    }
    fn prompt(&mut self, _s: &str) {}
    fn cursor(&self) -> Option<P2> {
        None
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
    fn alias_text(&self) -> Option<String> {
        Some(self.0.borrow().aliases.clone())
    }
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

fn engine() -> (Engine, Rc<RefCell<Log>>) {
    let log = Rc::new(RefCell::new(Log::default()));
    (Engine::new(Doc::new(), Box::new(Stub(Rc::clone(&log))), lang()), log)
}

// ---- QR codes (MW.648) ----

fn hex(m: &[u8]) -> String {
    m.chunks(4).map(|c| format!("{:x}", (0..4).fold(0u8, |v, k| (v << 1) | c.get(k).copied().unwrap_or(0)))).collect()
}

/// The two squares of the timing patterns beside the corner marks, (8, 6) and (6, 8), are dark in every code (both
/// are at an even place on a timing line). Grids: 0.15.0's `qr-encode.js` run under Node.
#[test]
fn a_qr_code_keeps_the_timing_squares_beside_the_corner_marks() {
    for (text, ecc) in [("HELLO", Ecc::M), ("https://getcadcraft.com", Ecc::M), ("", Ecc::H)] {
        let c = encode_qr(text, ecc, 0).expect("fits");
        assert_eq!((c.modules.get(6 * c.size + 8), c.modules.get(8 * c.size + 6)), (Some(&1), Some(&1)), "{text:?}");
    }
    let c = encode_qr("HELLO", Ecc::M, 0).expect("fits");
    assert_eq!(
        (c.mask, hex(&c.modules).as_str()),
        (4, "fed3fc13506e9ebb7525dba8aec15907faafe01f008bf7c8e5cbecace5c88d02e4e300772ffb31504322ba93add0c2ee9cf1048c0fe8fa8")
    );
    let c = encode_qr("https://getcadcraft.com", Ecc::M, 0).expect("fits");
    assert_eq!(
        (c.mask, hex(&c.modules).as_str()),
        (
            2,
            "fe10bfc117d06eae4bb75ee5dbab2aec179907faaafe010000be0dbe6e5a48afc9ff7c880e14eef6bc8b06aaad75f763a7718b57fa0056c63f91aaf05d51abacffbdd6237eeaec1b046779feb85f8"
        )
    );
}

// ---- totals of a mixed selection (FX.1269) ----

fn entities(types: &[&str]) -> Vec<Entity> {
    types
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let mut e = Entity::new(Geo::Other);
            e.extra.insert("type".into(), json!(t));
            e.id = Some(i as u64 + 1);
            e
        })
        .collect()
}

/// Words: 0.15.0's `type.<key>.n` plural forms; a type without them keeps "{n} name" (props.js `countOf`).
#[test]
fn a_mixed_selection_counts_in_the_plural() {
    let l = lang();
    let g = groups_of(&entities(&["line", "line", "circle", "insert", "insert", "xline"]), &l);
    assert_eq!(type_counts(&g, &l), "2 lines, 1 circle, 2 block references, 1 construction line");
    let g = groups_of(&entities(&["solid", "solid", "arc", "arc", "arc"]), &l);
    assert_eq!(type_counts(&g, &l), "2 solid, 3 arcs");
    assert_eq!(type_counts(&[], &l), "");
}

// ---- alias import of a plain list ----

/// The list and what it becomes: the reference's own test (`test-cadcraft-lisp.mjs`, `listToPgp`).
#[test]
fn a_plain_list_of_short_names_is_read_as_aliases() {
    let note = lang().s("aliases.list.macro");
    let list = "C _Circle\nL !_Line\nQQ _NoSuchThing\nLC _Line _Circle\n; note\n\nZZ '-Zoom";
    let (text, converted, comments) = list_to_pgp(list, &note);
    assert!(converted);
    assert_eq!(comments, 1);
    assert_eq!(
        text.split('\n').collect::<Vec<_>>(),
        [
            "C, *Circle",
            "L, *Line",
            "QQ, *NoSuchThing",
            "; LC _Line _Circle  (not an alias: more than one word after the command)",
            "; note",
            "",
            "ZZ, *Zoom"
        ]
    );
    // applied: three short names work and the missing command is listed by its line
    let (mut eng, log) = engine();
    log.borrow_mut().aliases = text;
    eng.text("REINIT");
    let printed = log.borrow().printed.clone();
    assert!(printed.iter().any(|p| p.starts_with("Line 3: ") && p.contains("NOSUCHTHING")), "{printed:?}");
    assert_eq!(eng.lookup("ZZ").map(|c| c.name), Some("ZOOM"));
}

/// A `.pgp` file passes as it is; hostile text neither converts into something else nor stops the reader.
#[test]
fn a_pgp_file_and_odd_lines_pass_unchanged() {
    for pgp in ["LL,  *LINE\nbad line", "L, *LINE\r\nC _Circle"] {
        assert_eq!(list_to_pgp(pgp, "n"), (pgp.to_string(), false, 0));
    }
    assert_eq!(list_to_pgp("", "n"), (String::new(), true, 0));
    // one word, a comma in the short name, a command that is only prefix marks: left for the usual check
    let odd = "ALONE\nA,B Line\nX !'_-\n\u{0}\u{0}";
    assert_eq!(list_to_pgp(odd, "n"), (odd.to_string(), true, 0));
    let long = "a ".repeat(100_000);
    assert_eq!(list_to_pgp(&long, "n").2, 1);
}

// ---- a new drawing ----

/// 0.15.0 (FX.1197) stopped a panel's stamp from marking a new drawing changed. This port has no such stamp.
#[test]
fn a_new_drawing_is_unchanged_and_has_nothing_to_undo() {
    let (eng, _log) = engine();
    assert!(!eng.doc().dirty() && !eng.doc().can_undo());
}
