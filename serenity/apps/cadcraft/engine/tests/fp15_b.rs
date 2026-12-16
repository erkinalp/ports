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

use cc_cad::doc::Layout;
use cc_cad::Doc;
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
    ft.said("The copy came from a drawing in US survey feet; this one is in feet. It went in at scale 1.000002, so it keeps its real size.");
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
    odd.said("The copy came from a drawing in meters; this one is in parsecs. It went in at the same size in numbers: use SCALE to convert it.");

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
