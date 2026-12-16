//! CadCraft 0.15.0, forward-port slice B: US survey feet as a drawing unit, SCRIPT and BESTFIT, driven through the
//! command line with a stub host.
//!
//! Where the expected values come from. The reference's own tests of US survey feet run in a browser
//! (`tests/tools/cadcraft-test/browser-mw851.mjs`); where they assert the same value the test says so. The printed lines
//! come from running the reference's `Engine` over its `Doc` under Node with the stub host of `test-cadcraft.mjs`.
//!
//! The catalog is the real files, laid over each other as the app lays them.

#![recursion_limit = "1024"]

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::doc::Layout;
use cc_cad::entity::Entity;
use cc_cad_geom::geom::Bounds;
use cc_cad_geom::pick::{dist_to_entity, in_window};
use cc_engine::clip::{Clip, Shared};
use cc_engine::{Engine, Host, Lang, Pick, PickedFile};
use cc_geom::P2;
use serde_json::{Value, json};

#[derive(Default)]
struct Log {
    printed: Vec<String>,
    cursor: Option<P2>,
    selection: Vec<u64>,
    /// the shared clipboard store
    clip: Option<Clip>,
    /// what the file picker hands out next
    file: Option<PickedFile>,
    accept: String,
    no_picker: bool,
    picker_later: bool,
}

struct Stub(Rc<RefCell<Log>>);

impl Host for Stub {
    fn print(&mut self, s: &str) {
        self.0.borrow_mut().printed.push(s.into());
    }
    fn prompt(&mut self, _s: &str) {}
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
    fn clip_put(&mut self, clip: &Clip) -> bool {
        self.0.borrow_mut().clip = Some(clip.clone());
        true
    }
    fn clip_get(&self) -> Option<Shared> {
        self.0.borrow().clip.clone().map(Shared::Clip)
    }
    fn pick_text_file(&mut self, _title: &str, accept: &str) -> Pick<Option<PickedFile>> {
        let mut l = self.0.borrow_mut();
        l.accept = accept.into();
        if l.no_picker {
            Pick::Unsupported
        } else if l.picker_later {
            Pick::Later
        } else {
            Pick::Now(l.file.take())
        }
    }
}

/// The app's English catalog: `en.json` (0.5), then the words 0.12.1, 0.14.0, 0.14.2 and 0.15.0 added.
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
    e: Engine,
    log: Rc<RefCell<Log>>,
}

impl H {
    fn over(doc: Doc) -> H {
        let log = Rc::new(RefCell::new(Log::default()));
        H { e: Engine::new(doc, Box::new(Stub(log.clone())), lang()), log }
    }
    fn units(units: &str) -> H {
        let mut d = Doc::new();
        d.meta.insert("units".into(), json!(units));
        H::over(d)
    }
    fn ty(&mut self, lines: &[&str]) {
        for l in lines {
            self.e.text(l);
        }
    }
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.log.borrow_mut().printed)
    }
    fn said(&self, line: &str) {
        let p = &self.log.borrow().printed;
        assert!(p.iter().any(|l| l == line), "{line:?} not in {p:#?}");
    }
    fn click(&mut self, x: f64, y: f64) {
        let p = P2::new(x, y);
        self.log.borrow_mut().cursor = Some(p);
        self.e.click(p, None, p);
    }
    fn all(&self) -> Vec<Value> {
        self.e.doc().entities().map(Entity::to_value).collect()
    }
    fn select_all(&mut self) {
        let ids: Vec<u64> = self.e.doc().entities().filter_map(|e| e.id).collect();
        self.log.borrow_mut().selection = ids;
    }
    fn undo_steps(&self) -> usize {
        self.e.doc().undo_stack.len()
    }
    fn undo_labels(&self) -> Vec<String> {
        self.e.doc().undo_stack.iter().map(|s| s.label.clone()).collect()
    }
    /// A copy of everything in this drawing, put in `to`'s clipboard store.
    fn copy_to(&mut self, to: &H) {
        self.select_all();
        self.ty(&["COPYCLIP"]);
        let clip = self.log.borrow().clip.clone();
        assert!(clip.is_some(), "nothing was copied");
        to.log.borrow_mut().clip = clip;
    }
}

fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(f64::NAN)
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

// ---- US survey feet ----

#[test]
fn survey_feet_are_kept_in_dxf_and_dwg() {
    let mut h = H::units("ussurveyfeet");
    h.ty(&["LINE", "0,0", "100,0", ""]);
    // browser-mw851.mjs: "the saved DXF header holds $INSUNITS 21", and both files reopen in US survey feet
    let (dxf, _) = cc_io_cad::dxf_write::write_dxf(&h.e.doc()).expect("a DXF");
    let squeezed: String = dxf.chars().filter(|c| *c != ' ' && *c != '\r').collect();
    assert!(squeezed.contains("$INSUNITS\n70\n21\n"));
    assert_eq!(cc_io_cad::dxf_read::read_dxf(&dxf).expect("reads back")["meta"]["units"], "ussurveyfeet");
    let (dxf2000, _) = cc_io_cad::dxf2000::write_dxf2000(&h.e.doc()).expect("a DXF 2000");
    assert_eq!(cc_io_cad::dxf_read::read_dxf(&dxf2000).expect("reads back")["meta"]["units"], "ussurveyfeet");
    for v in ["2000", "2018"] {
        let opts = cc_io_cad::dwg_save::SaveOpts { version: v.into(), created_ms: Some(1_791_720_000_000.0), ..Default::default() };
        let saved = cc_io_cad::dwg_save::save_dwg(&h.e.doc(), &opts).expect("a DWG");
        let tag = String::from_utf8_lossy(saved.bytes.get(..6).expect("a header")).into_owned();
        let db = cc_io_dwg::read_dwg(&saved.bytes, &cc_io_dwg::ReadOpts::default());
        let back = cc_io_cad::import_dwg(&db, &tag).expect("reads back");
        assert_eq!(back["meta"]["units"], "ussurveyfeet", "DWG {v}");
    }
}

#[test]
fn a_copy_between_meters_and_survey_feet_keeps_its_real_size() {
    let mut src = H::units("meters");
    src.ty(&["LINE", "0,0", "1000,0", ""]);
    let mut d = H::units("ussurveyfeet");
    src.copy_to(&d);
    d.take();
    d.ty(&["PASTEORIG"]);
    d.said("The copy came from a drawing in meters; this one is in US survey feet. It went in at scale 3.280833333, so it keeps its real size.");
    // browser-mw851.mjs: the 1000 m line is 3280.833 US ft
    assert!(near(n(&d.all()[0], "x2"), 3280.8333333333335), "{:?}", d.all());

    // PASTECLIP scales about the copy's base point, which lands on the point picked (Node: 5,5 to 1000005,5)
    let mut mm = H::units("millimeters");
    src.copy_to(&mm);
    mm.ty(&["PASTECLIP", "5,5"]);
    assert_eq!((n(&mm.all()[0], "x1"), n(&mm.all()[0], "y1"), n(&mm.all()[0], "x2")), (5.0, 5.0, 1_000_005.0));

    // international feet are not US survey feet (Node: 100 US ft is 100.0002000004 ft)
    let mut us = H::units("ussurveyfeet");
    us.ty(&["LINE", "0,0", "100,0", ""]);
    let mut ft = H::units("feet");
    us.copy_to(&ft);
    ft.take();
    ft.ty(&["PASTEORIG"]);
    ft.said(
        "The copy came from a drawing in US survey feet; this one is in feet. It went in at scale 1.000002, so it keeps its real size.",
    );
    assert!(near(n(&ft.all()[0], "x2"), 100.0002000004));
}

#[test]
fn a_copy_without_units_or_into_a_sheet_keeps_its_numbers() {
    // clipboard.js `pasteScale`: 1 unless both drawings have units and both ends are model space
    let mut src = H::units("meters");
    src.ty(&["LINE", "0,0", "10,0", ""]);
    let mut none = H::units("");
    src.copy_to(&none);
    none.ty(&["PASTEORIG"]);
    assert_eq!(n(&none.all()[0], "x2"), 10.0);

    let mut odd = H::units("parsecs");
    src.copy_to(&odd);
    odd.take();
    odd.ty(&["PASTEORIG"]);
    assert_eq!(n(&odd.all()[0], "x2"), 10.0);
    odd.said(
        "The copy came from a drawing in meters; this one is in parsecs. It went in at the same size in numbers: use SCALE to convert it.",
    );

    let mut sheet = H::units("feet");
    src.copy_to(&sheet);
    let space = sheet.e.doc_mut().new_space();
    let list = vec![Layout { name: "Layout1".into(), paper: Default::default(), space }];
    sheet.e.doc_mut().change("LAYOUT", |d| d.set_layouts(list)).expect("a sheet");
    sheet.e.doc_mut().space = space;
    sheet.ty(&["PASTEORIG"]);
    let got = sheet.all();
    assert_eq!(n(got.last().expect("pasted"), "x2"), 10.0);
}

#[test]
fn a_rescaled_copy_arrives_without_its_constraints_and_says_so() {
    let mut src = H::units("meters");
    src.ty(&["LINE", "0,0", "10,1", ""]);
    src.ty(&["GCHORIZONTAL"]);
    src.click(5.0, 0.5);
    assert_eq!(src.e.doc().constraints.len(), 1, "{:?}", src.take());
    let mut d = H::units("millimeters");
    src.copy_to(&d);
    d.take();
    d.ty(&["PASTEORIG"]);
    d.said("The copy came from a drawing in meters; this one is in millimeters. It went in at scale 1000, so it keeps its real size. Its constraints did not come along.");
    assert!(d.e.doc().constraints.is_empty());
}

#[test]
fn inquiries_name_the_survey_foot() {
    // Node; browser-mw851.mjs asserts "Area = 5000 sq US ft" in the same words
    let mut h = H::units("ussurveyfeet");
    h.ty(&["DIST", "0,0", "100,0"]);
    h.said("Distance = 100 US ft,  Angle = 0°,  Delta X = 100 US ft,  Delta Y = 0 US ft");
    h.ty(&["AREA", "0,0", "100,0", "100,50", "0,50", ""]);
    // the typed points after the first are read the same way the port reads them for any drawing
    h.take();
    h.ty(&["CIRCLE", "0,0", "10", "AREA", "O"]);
    h.click(0.0, 10.0);
    h.said("Area = 314.1593 sq US ft, Circumference = 62.8319 US ft");
    h.ty(&["MEASUREGEOM", "R"]);
    h.click(0.0, 10.0);
    h.said("Radius = 10 US ft, Diameter = 20 US ft");
    h.ty(&["X"]);

    // feet and inches read one drawing unit as one inch: no unit is added, and UNITS warns
    h.take();
    h.ty(&["UNITS", "A", "16"]);
    h.said("Feet and inches read one drawing unit as one inch, but this drawing's units are US survey feet. Change Units in Properties if it is drawn in inches.");
    h.ty(&["DIST", "0,0", "100,0"]);
    h.said("Distance = 8'-4\",  Angle = 0°,  Delta X = 8'-4\",  Delta Y = 0'-0\"");

    let mut ft = H::units("feet");
    ft.ty(&["DIST", "0,0", "100,0"]);
    ft.said("Distance = 100,  Angle = 0°,  Delta X = 100,  Delta Y = 0");
}

#[test]
fn inserting_and_attaching_a_meter_drawing_scales_it() {
    use cc_engine::cmd::blockcopy::{Which, plan_copy};
    use cc_engine::cmd::xref::{XSource, attach_xref};
    let src = XSource::from_value(&json!({ "meta": { "units": "meters" },
        "entities": [{ "type": "line", "layer": "0", "x1": 0, "y1": 0, "x2": 1000, "y2": 0 }] }));
    let mut d = Doc::new();
    d.meta.insert("units".into(), json!("ussurveyfeet"));
    // browser-mw851.mjs: scale 3937/1200, stated as 3.28083
    let plan = plan_copy(&d, &src, Which::Whole("meterline.dxf"), &lang()).expect("planned");
    assert!(near(plan.scale, 3937.0 / 1200.0), "{}", plan.scale);
    assert_eq!(plan.note, "The other drawing is in meters, this one in US survey feet: it goes in at scale 3.28083.");
    let got = d.change("XATTACH", |d| attach_xref(d, src, "meterxref.dxf", None, &lang())).expect("attached");
    assert!(near(got.scale, 3937.0 / 1200.0));
    assert!(got.note.contains("US survey feet") && got.note.contains("3.28083") && !got.note.contains("ussurveyfeet"), "{}", got.note);
}

#[test]
fn every_table_of_lengths_knows_the_survey_foot() {
    let us = 1_200_000.0 / 3937.0;
    assert_eq!(cc_cad_geom::units::mm_per_drawing_unit(2.0, "ussurveyfeet"), Some(us));
    assert_eq!(cc_io_cad::small::unit_mm("ussurveyfeet"), Some(us));
    assert_eq!(cc_io_cad::plot::unit_mm("ussurveyfeet"), Some(us));
    assert!(near(cc_engine::cloud::m_per_unit("ussurveyfeet"), 1200.0 / 3937.0));
    assert!(near(cc_io_cad::m3dmodel::m_per_unit("ussurveyfeet"), 1200.0 / 3937.0));
    let mut d = Doc::new();
    d.meta.insert("units".into(), json!("ussurveyfeet"));
    assert!(!cc_cad_geom::hatch::hatch_is_metric_doc(None, &d), "an inch pattern, as in a drawing in feet");
}

// ---- SCRIPT ----

fn file(name: &str, text: &str) -> Option<PickedFile> {
    Some(PickedFile { name: name.into(), bytes: text.as_bytes().to_vec() })
}

fn script(h: &mut H, name: &str, text: &str) -> Vec<String> {
    h.take();
    h.log.borrow_mut().file = file(name, text);
    h.ty(&["SCRIPT"]);
    h.take()
}

fn kinds(h: &H) -> Vec<String> {
    h.all().iter().map(|e| e["type"].as_str().unwrap_or("").to_string()).collect()
}

/// The printed lines of each are those of the reference's `runInput` under Node; the cases are
/// `bin/test-cadcraft-script.mjs`'s.
#[test]
fn a_script_runs_as_typed_in_one_undo_step() {
    let mut h = H::units("");
    let said = script(&mut h, "box.scr", "RECTANG 0,0 100,50\nCIRCLE 50,25 20\n");
    assert_eq!(h.log.borrow().accept, ".scr,.txt");
    assert_eq!(
        said,
        [
            "Command: SCRIPT",
            "SCRIPT box.scr: running 2 lines.",
            "Command: RECTANG",
            "Command: CIRCLE",
            "SCRIPT box.scr: done. 2 added, 0 changed, 0 removed. Undo takes the whole script back.",
        ]
    );
    assert_eq!(kinds(&h), ["poly", "circle"]);
    let labels: Vec<String> = h.e.doc().undo_stack.iter().map(|s| s.label.clone()).collect();
    assert_eq!(labels, ["SCRIPT box.scr"]);
    h.e.doc_mut().undo();
    assert!(h.all().is_empty(), "one Undo takes the whole script back");
    assert_eq!(h.e.running(), None);
}

#[test]
fn an_empty_line_is_enter_and_a_command_left_waiting_is_ended() {
    let mut h = H::units("");
    script(&mut h, "lines.scr", "LINE 0,0 10,0 10,10\n\nCIRCLE 5,5 2\r\n");
    assert_eq!(kinds(&h), ["line", "line", "circle"]);

    let mut h = H::units("");
    let said = script(&mut h, "open.scr", "LINE 0,0 10,0");
    assert_eq!(said[3..], ["*Cancel*", "SCRIPT open.scr: done. 1 added, 0 changed, 0 removed. Undo takes the whole script back."]);
    assert_eq!(kinds(&h), ["line"]);
    assert_eq!(h.e.running(), None);

    // a text takes the rest of its line, spaces and all
    let mut h = H::units("");
    script(&mut h, "text.scr", "TEXT 0,0 2 0\nTwo words here\n\n");
    assert_eq!(h.all()[0]["s"], "Two words here", "{:?}", h.all());
}

#[test]
fn a_script_counts_what_it_added_changed_and_removed() {
    let mut h = H::units("");
    h.ty(&["CIRCLE", "0,0", "3", "CIRCLE", "9,9", "1"]);
    // Node: "1 added, 0 changed, 2 removed", and the two circles drawn before keep their own undo steps
    let said = script(&mut h, "edit.scr", "MOVE ALL  0,0 5,0\nERASE ALL \nLINE 1,1 2,2 \n");
    assert_eq!(
        said.last().map(String::as_str),
        Some("SCRIPT edit.scr: done. 1 added, 0 changed, 2 removed. Undo takes the whole script back.")
    );
    assert_eq!(h.undo_labels(), ["CIRCLE", "CIRCLE", "SCRIPT edit.scr"]);
}

#[test]
fn a_script_through_a_picker_that_answers_later_runs_when_the_file_arrives() {
    let mut h = H::units("");
    h.log.borrow_mut().picker_later = true;
    h.ty(&["SCRIPT"]);
    assert_eq!(h.e.running(), Some("SCRIPT"));
    h.e.deliver_files(vec![PickedFile { name: "late.scr".into(), bytes: b"CIRCLE 0,0 5".to_vec() }]);
    assert_eq!(kinds(&h), ["circle"]);
    assert_eq!(h.e.running(), None);
    // closed without a file: nothing
    h.ty(&["SCRIPT"]);
    h.take();
    h.e.deliver_files(Vec::new());
    assert!(h.take().is_empty());
}

#[test]
fn a_script_that_cannot_run_is_said() {
    let mut h = H::units("");
    assert_eq!(script(&mut h, "empty.scr", "  \n")[1..], ["empty.scr is empty."]);
    let big = "L".repeat(1_000_001);
    assert_eq!(script(&mut h, "big.scr", &big)[1..], ["big.scr is too long to run (more than a million characters)."]);
    let huge = "L".repeat(4_000_000);
    assert_eq!(script(&mut h, "huge.scr", &huge)[1..], ["huge.scr is too long to run (more than a million characters)."]);
    h.log.borrow_mut().no_picker = true;
    assert_eq!(script(&mut h, "x.scr", "LINE")[1..], ["Scripts cannot be run here."]);
    assert!(h.all().is_empty() && h.undo_labels().is_empty());
}

#[test]
fn a_script_does_not_start_another() {
    let mut h = H::units("");
    let said = script(&mut h, "nest.scr", "SCRIPT\nCIRCLE 0,0 1");
    assert!(said.iter().any(|l| l == "A script is already running."), "{said:#?}");
    assert_eq!(kinds(&h), ["circle"]);
}

#[test]
fn a_script_of_junk_ends_with_an_idle_command_line() {
    let mut h = H::units("");
    // the reference does not skip a ";" line: it is typed like any other (Node: Unknown command ";", then A is ARC)
    let said = script(&mut h, "note.scr", "; a note\nCIRCLE 0,0 1\n");
    assert!(said.iter().any(|l| l.starts_with("Unknown command \";\"")), "{said:#?}");
    assert_eq!(h.e.running(), None);
    let junk = "\u{0}\u{7f} (((( )))) \"\n!nope\n((defun\nLINE 1e999,nan @<< \n@@@\nU U U\nUNDO\n".repeat(20);
    script(&mut h, "junk.scr", &junk);
    assert_eq!(h.e.running(), None);
    let mut bytes = vec![0xff, 0xfe, 0x00, 0x81];
    bytes.extend_from_slice(b"\nCIRCLE 0,0 2");
    h.log.borrow_mut().file = Some(PickedFile { name: "latin.scr".into(), bytes });
    h.ty(&["SCRIPT"]);
    assert_eq!(h.e.running(), None);
}

#[test]
fn a_script_runs_lisp_expressions() {
    let mut h = H::units("");
    let said = script(&mut h, "lisp.scr", "(command \"CIRCLE\" \"0,0\" \"4\")\n(command \"LINE\" \"0,0\" \"1,1\" \"\")");
    assert!(!said.iter().any(|l| l.starts_with("Unknown command")), "{said:#?}");
    assert_eq!(kinds(&h), ["circle", "line"]);
    assert_eq!(h.undo_labels(), ["SCRIPT lisp.scr"]);
    // an expression over two lines, and one the script never closes
    script(&mut h, "two.scr", "(command \"CIRCLE\"\n  \"5,5\" \"1\")\n(command \"CIRCLE\"");
    assert_eq!(kinds(&h), ["circle", "line", "circle"]);
    assert!(!h.e.lisp_typing(""));
}

#[test]
fn the_window_runs_a_dropped_script() {
    let mut h = H::units("");
    assert!(h.e.run_script_text("drop.scr", "CIRCLE 0,0 1"));
    assert_eq!(h.undo_labels(), ["SCRIPT drop.scr"]);
    assert_eq!(cc_engine::cmd::script::script_stats("LINE 0,0 1,1\n\n; a note\nCIRCLE 0,0 1\n"), (4, 2));
}

// ---- BESTFIT ----

const C30: f64 = 0.866_025_403_784_438_6;

/// (x, y) turned 30°, doubled and moved to (100, 50), typed.
fn c60(x: f64, y: f64) -> String {
    format!("{},{}", 100.0 + 2.0 * (C30 * x - 0.5 * y), 50.0 + 2.0 * (0.5 * x + C30 * y))
}

/// `bin/test-cadcraft.mjs` "Best fit onto points", with the printed lines of the same run under Node.
#[test]
fn bestfit_shows_each_pairs_error_and_applies_in_one_undo_step() {
    let mut h = H::units("");
    h.ty(&["RECTANG", "-1,-1", "1,1"]);
    h.take();
    let off = format!("{},{}", 100.0 + 2.0 * (C30 - 0.5) + 1.0, 50.0 + 2.0 * (0.5 + C30));
    h.ty(&["BESTFIT", "ALL", "", "-1,-1", &c60(-1.0, -1.0), ""]);
    h.said("Best fit needs at least two point pairs.");
    h.ty(&["-1,-1"]);
    h.said("That is the source point of pair 1 already. Pick a different one.");
    h.take();
    h.ty(&["1,-1", &c60(1.0, -1.0), "1,1", &off, "-1,1", &c60(-1.0, 1.0), ""]);
    assert_eq!(
        h.take(),
        [
            "Best fit, Helmert (move, rotate, one scale): 4 of 4 pairs",
            "Scale 2.05286695",
            "Rotation 25.228744°",
            "Pair 1: residual 0 (x 0, y 0)",
            "Pair 2: residual 0.3536 (x -0.25, y 0.25)",
            "Pair 3: residual 0.5 (x 0.5, y 0)",
            "Pair 4: residual 0.3536 (x -0.25, y -0.25)",
            "RMS 0.3536",
        ]
    );
    assert_eq!(h.undo_steps(), 1, "the fit is shown before anything moves");
    h.ty(&["3"]);
    h.said("Pair 3, left out: residual 1 (x 1, y 0)");
    h.said("Scale 2");
    h.said("Rotation 30°");
    h.said("RMS 0");
    h.take();
    // a number that is no pair's (Node: the keyword is refused and the fit is not repeated)
    for n in ["7", "0", "99999999999999999999999999"] {
        h.ty(&[n]);
        assert_eq!(h.take(), ["Invalid option keyword."], "{n}");
    }
    h.ty(&["H"]);
    assert_eq!(
        h.take(),
        [
            "Best fit, Helmert, scale held at 1: 3 of 4 pairs",
            "Scale 1",
            "Rotation 30°",
            "Pair 1: residual 0.9428 (x -0.244, y -0.9107)",
            "Pair 2: residual 1.4907 (x 1.488, y 0.0893)",
            "Pair 3, left out: residual 2.3519 (x 1.488, y 1.8214)",
            "Pair 4: residual 1.4907 (x -1.244, y 0.8214)",
            "RMS 1.3333",
        ]
    );
    h.ty(&["A"]);
    h.said("Fitted 1 object.");
    assert_eq!(h.e.running(), None);
    assert_eq!(h.undo_steps(), 2);
    let pts = h.all()[0]["pts"].clone();
    assert!(near(n(&pts[0], "x"), 99.511_966_128_287_41) && near(n(&pts[0], "y"), 48.178_632_794_954_08), "{pts}");
    h.e.doc_mut().undo();
    assert_eq!(n(&h.all()[0]["pts"][0], "x"), -1.0);
    // the scale stays held for the session, as the reference keeps it on the engine
    h.take();
    h.ty(&["BFIT", "ALL", "", "-1,-1", "0,0", "1,-1", "4,0", "", "C"]);
    h.said("Best fit, Helmert, scale held at 1: 2 of 2 pairs");
    h.said("Best fit cancelled: nothing moved.");
    assert_eq!(h.undo_steps(), 1);
}

#[test]
fn bestfit_affine_shears_lines_and_refuses_what_it_cannot_keep() {
    let mut h = H::units("");
    h.ty(&["LINE", "0,0", "1,0", "1,1", "0,1", "C"]);
    h.ty(&["BESTFIT", "ALL", "", "0,0", "0,0", "1,0", "2,0", "0,1", "1,1", "", "E"]);
    h.said("Best fit, Affine (six parameters): 3 of 3 pairs");
    h.said("Scale X 2, Y 1");
    h.said("Shear 45°");
    h.ty(&["H"]);
    h.said("Affine finds its own scales: the scale can be held only with Helmert.");
    h.ty(&["A"]);
    assert_eq!(h.e.running(), None);
    assert!(h.all().iter().any(|e| near(n(e, "x1"), 3.0) && near(n(e, "y1"), 1.0)), "corner 1,1 goes to 3,1: {:?}", h.all());

    let mut h = H::units("");
    h.ty(&["CIRCLE", "5,5", "1", "LINE", "0,0", "1,0", "", "ARC", "0,0", "1,1", "2,0", "TEXT", "0,0", "1", "0", "x", ""]);
    let before = h.all();
    h.take();
    h.ty(&["BESTFIT", "ALL", "", "0,0", "0,0", "1,0", "2,0", "0,1", "1,1", "", "E", "A"]);
    h.said("Affine cannot keep 3 of the picked objects exact (1 × Circle, 1 × Arc, 1 × Text), so nothing can be applied. Pick only points, lines and straight polylines, or use Helmert.");
    assert_eq!(h.e.running(), Some("BESTFIT"));
    assert_eq!(h.all(), before);
    // switched to Helmert, it applies
    h.ty(&["E", "A"]);
    assert_eq!(h.e.running(), None);
    assert_ne!(h.all(), before);
}

#[test]
fn bestfit_refusals_leave_the_drawing_alone() {
    let mut h = H::units("");
    h.ty(&["CIRCLE", "5,5", "1"]);
    let before = h.all();
    // nothing picked, or Enter before the first point
    h.ty(&["BESTFIT", ""]);
    h.ty(&["BESTFIT", "ALL", "", ""]);
    assert_eq!(h.e.running(), None);
    // two pairs and the affine method remembered: said, nothing to apply
    h.ty(&["BESTFIT", "ALL", "", "0,0", "0,0", "1,0", "2,0", "", "E"]);
    h.said("Not enough pairs: Helmert needs two, affine needs three.");
    h.ty(&["A"]);
    assert_eq!(h.e.running(), Some("BESTFIT"));
    h.ty(&["E", "C"]);
    // destinations on one spot
    h.ty(&["BESTFIT", "ALL", "", "0,0", "3,3", "1,0", "3,3", ""]);
    h.said("The destination points would flatten the drawing: no fit.");
    h.ty(&["A", "C"]);
    // coordinates no arithmetic can hold, and junk at the question
    h.ty(&["BESTFIT", "ALL", "", "0,0", "1e308,1e308", "1e308,0", "-1e308,0", "", "A", "junk", "-1", "1.5", "C"]);
    assert_eq!(h.e.running(), None);
    assert_eq!(h.all(), before);
}

// ---- the undo list at its 500 steps ----

fn full_of_points(n: usize) -> H {
    let h = H::units("");
    for i in 0..n {
        h.e.doc_mut()
            .change("POINT", |d| d.add_id(Entity::from_value(&json!({ "type": "point", "x": i, "y": 0 }))).map(|_| ()))
            .expect("a point");
    }
    h
}

fn count(h: &H, kind: &str) -> usize {
    h.all().iter().filter(|e| e["type"] == kind).count()
}

#[test]
fn a_script_is_one_undo_step_on_a_full_undo_list_and_past_500_commands() {
    for (before, circles) in [(500, 3), (400, 200), (0, 600)] {
        let mut h = full_of_points(before);
        assert!(h.e.run_script_text("a.scr", &"CIRCLE 0,0 1\n".repeat(circles)));
        assert_eq!(count(&h, "circle"), circles);
        assert_eq!(h.undo_steps(), 500.min(before + 1));
        h.e.doc_mut().undo();
        assert_eq!((count(&h, "circle"), count(&h, "point")), (0, before), "{before} steps before, {circles} circles");
    }
}

#[test]
fn a_command_on_a_full_undo_list_is_one_step_and_its_undo_works() {
    let mut h = full_of_points(500);
    h.ty(&["CIRCLE", "0,0", "3"]);
    h.select_all();
    h.ty(&["CHPROP", "C", "1", "S", "2", ""]);
    assert_eq!(h.undo_labels()[498..], ["CIRCLE".to_string(), "CHPROP".to_string()]);

    let mut h = full_of_points(500);
    h.ty(&["CIRCLE", "20,20", "1", "COPY", "L", "", "0,0", "5,0", "10,0"]);
    assert_eq!(count(&h, "circle"), 3);
    h.take();
    h.ty(&["U"]);
    assert_eq!(count(&h, "circle"), 2, "{:?}", h.take());
}

// ---- a long script is read in one pass ----

#[test]
fn a_long_unclosed_or_spaced_out_script_is_read_in_one_pass() {
    let mut h = H::units("");
    let started = std::time::Instant::now();
    h.e.run_script_text("open.scr", &format!("(command \"CIRCLE\"\n{}\"0,0\" \"2\")", "\n".repeat(30_000)));
    assert_eq!(count(&h, "circle"), 1, "the expression still runs once it closes");
    h.e.run_script_text("spaces.scr", &" ".repeat(200_000));
    assert!(started.elapsed() < std::time::Duration::from_secs(5), "{:?}", started.elapsed());
}

// ---- UNDO inside a script ----

#[test]
fn undo_inside_a_script_stops_at_the_scripts_start() {
    let mut h = H::units("");
    h.ty(&["CIRCLE", "0,0", "1", "CIRCLE", "5,0", "1"]);
    h.take();
    h.e.run_script_text("u.scr", "U\n(command \"UNDO\")\nLINE 0,0 1,1\n\nLINE 2,2 3,3\n\n");
    assert_eq!((count(&h, "circle"), count(&h, "line")), (2, 2), "{:?}", h.take());
    assert_eq!(h.undo_labels(), ["CIRCLE", "CIRCLE", "SCRIPT u.scr"]);
    // the script's own steps can be taken back, and no more
    h.e.run_script_text("own.scr", "CIRCLE 9,9 1\nU\nU\n");
    assert_eq!((count(&h, "circle"), count(&h, "line")), (2, 2));
    // afterwards UNDO reaches everything again
    h.ty(&["U", "U", "U"]);
    assert_eq!(h.all().len(), 0);
}
