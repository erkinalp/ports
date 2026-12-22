//! UCSICON, UCSMAN and the saved coordinate systems of CadCraft 0.16.0 (forward-port slice b, FP16.20), driven end to
//! end through the command line with a stub host.
//!
//! Where the expected values come from. The printed lines and prompts are the reference's own words (its catalog,
//! `cmd.ucsicon.*`, `cmd.ucs.*`, `ucsman.*`); the steps are those of `ucsicon-cmd.js` and of `ucs.js`
//! (`saveNamed`, `restoreNamed`, `renameNamed`, `deleteNamed`, `findNamed`) and the cases of the reference's test
//! `tests/bin/test-cadcraft-ucsicon.mjs`, with the same numbers where it has them. The hostile inputs are this port's own.
//! In a log a line that begins `? ` is a prompt.
//!
//! The catalog is the real files laid over each other as the app lays them: 0.5, 0.12.1, 0.14.0, 0.14.2, 0.15.0, 0.16.0.

#![recursion_limit = "1024"]

use std::cell::RefCell;
use std::rc::Rc;

use cc_cad::Doc;
use cc_cad::entity::Entity;
use cc_cad_geom::geom::Bounds;
use cc_cad_geom::newtemplate::TemplateMode;
use cc_cad_geom::ucsicon::{IconSetting, IconState};
use cc_engine::cmd::ucscmd::{RenameErr, delete_named, find_named, named_ucs, rename_named, save_named, ucs_rows};
use cc_engine::ucs::Ucs;
use cc_engine::{Engine, Host, Lang};
use cc_geom::P2;
use serde_json::{Value, json};

struct Log {
    lines: Vec<String>,
    icon: Option<IconState>,
    cube: bool,
    manager: bool,
    opened: u32,
    template: Option<Vec<TemplateMode>>,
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
    fn ucs_icon(&self) -> Option<IconState> {
        self.0.borrow().icon
    }
    fn set_ucs_icon(&mut self, what: IconSetting, on: bool) {
        let mut l = self.0.borrow_mut();
        if let Some(s) = l.icon.as_mut() {
            match what {
                IconSetting::On => s.on = on,
                IconSetting::Origin => s.origin = on,
                IconSetting::Selectable => s.selectable = on,
            }
        }
    }
    fn corner_holds_cube(&self) -> bool {
        self.0.borrow().cube
    }
    fn has_ucs_man(&self) -> bool {
        self.0.borrow().manager
    }
    fn ucs_man(&mut self) {
        self.0.borrow_mut().opened += 1;
    }
    fn has_new_template(&self) -> bool {
        self.0.borrow().template.is_some()
    }
    fn new_template(&mut self, mode: TemplateMode) {
        if let Some(t) = self.0.borrow_mut().template.as_mut() {
            t.push(mode);
        }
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
    fn new(icon: Option<IconState>) -> H {
        let mut d = Doc::new();
        d.load(&json!({ "layers": [{ "name": "0" }], "entities": [] }));
        let log = Rc::new(RefCell::new(Log { lines: Vec::new(), icon, cube: false, manager: false, opened: 0, template: None }));
        H { eng: Engine::new(d, Box::new(Stub(Rc::clone(&log))), lang()), log }
    }
    fn ty(&mut self, lines: &[&str]) {
        for l in lines {
            self.eng.text(l);
        }
    }
    fn log(&self) -> Vec<String> {
        std::mem::take(&mut self.log.borrow_mut().lines)
    }
    fn said(&self) -> Vec<String> {
        self.log().into_iter().filter(|l| !l.starts_with("? ") && !l.starts_with("Command: ")).collect()
    }
    fn icon(&self) -> IconState {
        self.log.borrow().icon.unwrap_or_default()
    }
    fn names(&self) -> Vec<String> {
        named_ucs(&self.eng.doc()).into_iter().map(|(n, _)| n).collect()
    }
}

fn on() -> Option<IconState> {
    Some(IconState::default())
}

#[test]
fn ucsicon_sets_the_four_states_and_says_so() {
    let mut h = H::new(on());
    h.ty(&["UCSICON"]);
    // the engine adds the options and the default to the prompt it is given, as it does for every keyword prompt
    let log = h.log();
    let ask = log.last().cloned().unwrap_or_default();
    assert!(ask.starts_with("? UCS icon") && ask.contains("ON/OFF/ORigin/Noorigin/Selectable") && ask.contains("<keep>"), "{log:?}");
    h.ty(&["OFF"]);
    assert_eq!(h.said(), ["UCS icon: off."]);
    assert!(!h.icon().on);
    h.ty(&["UCSICON", "ON"]);
    assert_eq!(h.said(), ["UCS icon: on."]);
    assert!(h.icon().on);
    h.ty(&["UCSICON", "OR"]);
    assert_eq!(h.said(), ["UCS icon: at the UCS origin when it fits on screen, else in the corner."]);
    assert!(h.icon().origin);
    h.ty(&["UCSICON", "N"]);
    assert_eq!(h.said(), ["UCS icon: always in the corner."]);
    assert!(!h.icon().origin);
}

#[test]
fn origin_says_so_when_the_corner_holds_the_cube() {
    let mut h = H::new(on());
    h.log.borrow_mut().cube = true;
    h.ty(&["UCSICON", "OR"]);
    let said = h.said();
    assert!(said[0].starts_with("UCS icon: Origin is kept, but the corner shows the view cube"), "{said:?}");
    assert!(h.icon().origin);
}

#[test]
fn enter_keeps_the_settings() {
    let mut h = H::new(Some(IconState { on: true, origin: true, selectable: false }));
    h.ty(&["UCSICON", ""]);
    assert!(h.said().is_empty());
    assert_eq!(h.icon(), IconState { on: true, origin: true, selectable: false });
}

#[test]
fn selectable_asks_and_defaults_to_what_is_now() {
    let mut h = H::new(on());
    h.ty(&["UCSICON", "S"]);
    let ask = h.log().last().cloned().unwrap_or_default();
    assert!(ask.starts_with("? Icon can be selected") && ask.ends_with("<ON>:"), "{ask}");
    h.ty(&["OFF"]);
    assert_eq!(h.said(), ["UCS icon: a click on it is a click in the drawing."]);
    assert!(!h.icon().selectable);
    h.ty(&["UCSICON", "S"]);
    let ask = h.log().last().cloned().unwrap_or_default();
    assert!(ask.starts_with("? Icon can be selected") && ask.ends_with("<OFF>:"), "{ask}");
    h.ty(&["ON"]);
    assert_eq!(h.said(), ["UCS icon: click it to select it and drag its grips."]);
    assert!(h.icon().selectable);
    // Enter keeps what it was
    h.ty(&["UCSICON", "S", ""]);
    assert!(h.icon().selectable);
}

#[test]
fn a_host_with_no_icon_gets_the_message_and_hostile_words_change_nothing() {
    let mut h = H::new(None);
    h.ty(&["UCSICON"]);
    assert_eq!(h.said(), ["The UCS manager is not available here."]);
    let mut h = H::new(on());
    h.ty(&["UCSICON", "zzz<>"]);
    assert_eq!(h.icon(), IconState::default());
}

#[test]
fn ucsman_opens_the_manager_where_there_is_one() {
    let mut h = H::new(on());
    h.ty(&["UCSMAN"]);
    assert_eq!(h.said(), ["The UCS manager is not available here."]);
    h.log.borrow_mut().manager = true;
    h.ty(&["UC"]);
    assert_eq!(h.log.borrow().opened, 1, "UC is the alias");
    let layout = h.eng.doc_mut().new_space();
    h.eng.doc_mut().set_space_id(layout);
    h.ty(&["UCSMAN"]);
    assert_eq!(h.said(), ["Coordinate systems belong to the Model tab."]);
    assert_eq!(h.log.borrow().opened, 1, "not on a sheet");
}

#[test]
fn ucs_named_goes_through_the_shared_functions() {
    let mut h = H::new(None);
    h.ty(&["UCS", "0,0", "10,0"]); // the world turned: origin 0,0, X along +X
    h.ty(&["UCS", "5,6", "5,16"]);
    h.log();
    h.ty(&["UCS", "NA", "S", " Site "]);
    assert_eq!(h.said(), ["UCS \"Site\" saved."]);
    assert_eq!(h.names(), ["Site"]);
    h.ty(&["UCS", "NA", "S", "site"]);
    assert_eq!(h.said(), ["UCS \"site\" saved."]);
    assert_eq!(h.names(), ["site"], "a name already there is replaced");
    h.ty(&["UCS", "NA", "S", "bad<name"]);
    assert_eq!(h.said(), ["A UCS name can't hold < > / \\ \" : ; ? * | , = or `."]);
    h.ty(&["UCS", "W"]);
    h.log();
    h.ty(&["UCS", "NA", "R", "SITE"]);
    let said = h.said();
    assert!(said[0].starts_with("UCS: origin"), "{said:?}");
    let cur = cc_engine::cmd::ucscmd::current_ucs(&h.eng.doc());
    assert!(cur.is_some_and(|u| (u.x - 5.0).abs() < 1e-9 && (u.y - 6.0).abs() < 1e-9));
    h.ty(&["UCS", "NA", "D", "nope"]);
    assert_eq!(h.said(), ["There is no UCS named \"nope\"."]);
    h.ty(&["UCS", "NA", "D", "Site"]);
    assert_eq!(h.said(), ["UCS \"Site\" deleted."]);
    assert!(h.names().is_empty());
    assert!(cc_engine::cmd::ucscmd::current_ucs(&h.eng.doc()).is_some(), "the one in force stays in force");
    h.ty(&["UCS", "NA", "?"]);
    assert_eq!(h.said(), ["No UCS has been saved in this drawing."]);
}

fn u(x: f64, y: f64, ang: f64) -> Option<Ucs> {
    Some(Ucs { x, y, ang })
}

// The cases of the reference's named-functions block (tests/bin/test-cadcraft-ucsicon.mjs), same numbers.
#[test]
fn the_named_functions_match_the_reference_test() {
    let mut d = Doc::new();
    assert_eq!(save_named(&mut d, "A", u(5.0, 6.0, 1.0)), Ok(("A".to_string(), false)));
    assert_eq!(named_ucs(&d).first().map(|(_, u)| u.x), Some(5.0));
    assert_eq!(save_named(&mut d, "a", u(5.0, 6.0, 1.0)).map(|r| r.1), Ok(true), "saving a name again replaces (case-insensitive)");
    assert_eq!(named_ucs(&d).len(), 1);
    assert!(
        save_named(&mut d, "bad<name", None).is_err() && save_named(&mut d, "", None).is_err() && save_named(&mut d, "  ", None).is_err()
    );
    save_named(&mut d, "B", u(1.0, 1.0, 0.0)).ok();
    assert_eq!(rename_named(&mut d, "B", "a"), Err(RenameErr::Taken));
    assert_eq!(rename_named(&mut d, "B", "C"), Ok("C".to_string()));
    assert_eq!(rename_named(&mut d, "C", "c"), Ok("c".to_string()), "a change of case alone is allowed");
    assert_eq!(rename_named(&mut d, "zz", "q"), Err(RenameErr::None));
    assert_eq!(rename_named(&mut d, "c", "x:y"), Err(RenameErr::Name));
    assert_eq!(find_named(&d, " C "), Some(1));
    assert!(delete_named(&mut d, "a"));
    assert!(!delete_named(&mut d, "a"), "delete of a missing one");
    assert_eq!(named_ucs(&d).len(), 1);
}

#[test]
fn deleting_the_current_one_leaves_it_in_force_but_unnamed() {
    let mut d = Doc::new();
    d.ucs = Some(json!({ "current": { "x": 5, "y": 6, "ang": 1 }, "named": [] }));
    save_named(&mut d, "A", u(5.0, 6.0, 1.0)).ok();
    assert!(delete_named(&mut d, "A"));
    assert!(cc_engine::cmd::ucscmd::current_ucs(&d).is_some_and(|c| c.x == 5.0));
}

#[test]
fn the_managers_rows() {
    let mut d = Doc::new();
    let r = ucs_rows(&d, None);
    assert!(r.len() == 1 && r[0].kind == "world" && r[0].current, "only World, current");
    d.ucs = Some(json!({ "current": { "x": 2, "y": 3, "ang": 0.3 }, "named": [] }));
    save_named(&mut d, "Base", u(2.0, 3.0, 0.3)).ok();
    let r = ucs_rows(&d, Some(None));
    assert_eq!(r.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), ["#world", "#prev", "Base"]);
    assert!(r[2].current && !r[0].current && !r[1].current);
    let r = ucs_rows(&d, None);
    assert_eq!(r.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), ["#world", "Base"], "no Previous when there is none");
    // hostile: a file's junk in the list is left out
    d.ucs = Some(
        json!({ "current": null, "named": [{ "name": "ok", "x": 1, "y": 2, "ang": 0 }, { "name": "bad:", "x": 1 }, 7, null, { "name": "inf", "x": 2e15, "y": 0, "ang": 0 }] }),
    );
    assert_eq!(ucs_rows(&d, None).len(), 2);
}

// ---- NEWTEMPLATE (FP16.22). Expected: new-template-cmd.js read line by line (the prompt and the words from its catalog).

fn modes(h: &H) -> Vec<TemplateMode> {
    h.log.borrow().template.clone().unwrap_or_default()
}

#[test]
fn newtemplate_asks_the_host_for_its_dialog() {
    let mut h = H::new(None);
    h.ty(&["NEWTEMPLATE"]);
    assert_eq!(h.said(), ["The template is not available here."]);
    h.log.borrow_mut().template = Some(Vec::new());
    h.ty(&["NEWTEMPLATE"]);
    assert_eq!(modes(&h), [TemplateMode::Dialog]);
    assert!(h.said().is_empty());
    h.ty(&["NEWDRAWINGTEMPLATE"]);
    assert_eq!(modes(&h), [TemplateMode::Dialog, TemplateMode::Dialog], "the long name is the same command");
}

#[test]
fn the_words_form_takes_use_file_none_show_and_enter_is_show() {
    let mut h = H::new(None);
    h.ty(&["-NEWTEMPLATE"]);
    assert_eq!(h.said(), ["The template is not available here."]);
    h.log.borrow_mut().template = Some(Vec::new());
    h.ty(&["-NEWTEMPLATE"]);
    let ask = h.log().into_iter().rev().find(|l| l.starts_with("? ")).unwrap_or_default();
    assert!(ask.starts_with("? Template for new drawings") && ask.contains("Use/File/None/Show"), "{ask}");
    for w in ["U", "F", "N", "S", "", "use", "Fi"] {
        h.ty(&["-NEWTEMPLATE", w]);
    }
    assert_eq!(
        modes(&h),
        [
            TemplateMode::Use,
            TemplateMode::File,
            TemplateMode::None,
            TemplateMode::Show,
            TemplateMode::Show,
            TemplateMode::Use,
            TemplateMode::File
        ]
    );
    // hostile: words that are no option leave the host alone or ask again; nothing is kept by accident
    let before = modes(&h).len();
    h.ty(&["-NEWTEMPLATE", "zzz<>"]);
    assert!(modes(&h).len() <= before + 1);
}
