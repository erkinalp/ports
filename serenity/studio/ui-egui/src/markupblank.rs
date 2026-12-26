//! MarkupCraft's New blank pages (0.16.0 `blank-ui.js` `askBlank` / `newBlank`), over the already ported `blank.js` /
//! pdf-lib half (`cc_markup::pages::{clean_blank, papers, ORIENTS, GRIDS, MAX_PAGES, untitled_name}` and
//! `cc_io_markup::pages::blank_pdf`): the dialog picks the paper size (inch and metric groups), orientation, grid and
//! pages; the PDF is named `Untitled-N.pdf` (the next number after the open files' names), made here and opened like
//! any other file (status line `new.done`, not calibrated). The last choices are kept in `localStorage
//! 'markupcraft.blank'` in the JS: the prefs' `blank` key (`markupcraft.json` on the desktop), cleaned on read as the
//! JS cleans what it gets back. The dialog itself is `BlankDlg` on `UiApp`, drawn by [`dialog`]; the JS's
//! `window.markupcraft.newBlank(given)` is `UiApp::blank_new` and the command `markup.new` (empty name: ask;
//! `{paper, orient, grid, pages}` JSON: made at once, as tests and scripts call `newBlank(given)`).
//!
//! Differences from the JS, kept in `docs/gaps.md`: the JS yields a frame for `busy('new.making')` (the make here is
//! immediate, no busy line), it shows a failed make in an `ask(...)` dialog (here the error goes to the status bar and
//! the dialog stays open with it), and `window.dispatchEvent(new CustomEvent('cc-doc-new'))` (DI.1: the shell starts the
//! document's details) has no counterpart in this port.

use cc_markup::i18n::{Fill, t, t0};
use cc_markup::pages::{BlankSpec, GRIDS, MAX_PAGES, ORIENTS, clean_blank, papers};
use serde_json::{Map, Value, json};

use crate::{ImportedFile, UiApp};

/// The prefs key the last choices go under (`localStorage 'markupcraft.blank'` in the JS, `markupcraft.json` here).
pub const BLANK_PREFS_KEY: &str = "blank";

/// The dialog `askBlank` draws: paper, orientation, grid, pages (as typed) and the error it is showing.
#[derive(Debug, Clone, PartialEq)]
pub struct BlankDlg {
    pub paper: String,
    pub orient: String,
    pub grid: String,
    pub pages: String,
    pub error: String,
}

impl BlankDlg {
    /// The dialog's fields from cleaned choices (`cleanBlank(lsGet(LS_BLANK, {}))` in the JS).
    pub fn from_spec(spec: &BlankSpec) -> BlankDlg {
        BlankDlg {
            paper: spec.paper.to_string(),
            orient: spec.orient.to_string(),
            grid: spec.grid.to_string(),
            pages: cc_markup::js::num_to_string(spec.pages),
            error: String::new(),
        }
    }

    /// The dialog `askBlank` opens: the last choices kept in the prefs' `blank` key, cleaned as the JS cleans what
    /// its localStorage gives back.
    pub fn from_prefs(prefs: &Value) -> BlankDlg {
        BlankDlg::from_spec(&load_prefs(prefs))
    }

    /// `check()`: `Number(pages.value)` must be an integer from 1 to `MAX_PAGES` (`new.err.pages` otherwise), then
    /// the cleaned spec (`cleanBlank({paper, orient, grid, pages: n})`).
    pub fn spec(&self) -> Result<BlankSpec, String> {
        let n = cc_markup::js::str_to_number(&self.pages);
        if !n.is_finite() || n.fract() != 0.0 || n < 1.0 || n > MAX_PAGES {
            return Err(t("new.err.pages", &[("max", Fill::N(MAX_PAGES))]));
        }
        let raw = json!({ "paper": self.paper, "orient": self.orient, "grid": self.grid, "pages": n });
        Ok(clean_blank(Some(&raw)))
    }
}

/// The last choices kept (`localStorage['markupcraft.blank']` → prefs `blank`), cleaned (`cleanBlank`).
pub fn load_prefs(prefs: &Value) -> BlankSpec {
    clean_blank(prefs.get(BLANK_PREFS_KEY))
}

/// A cleaned spec as the prefs keep it (`{paper, orient, grid, pages}`).
pub fn spec_json(spec: &BlankSpec) -> Value {
    json!({ "paper": spec.paper, "orient": spec.orient, "grid": spec.grid, "pages": spec.pages })
}

/// `lsSet(LS_BLANK, spec)`: the last choices go into the prefs (an absent or non-object prefs value is made an object).
pub fn store_prefs(prefs: &mut Value, spec: &BlankSpec) {
    if !prefs.is_object() {
        *prefs = Value::Object(Map::new());
    }
    if let Some(o) = prefs.as_object_mut() {
        o.insert(BLANK_PREFS_KEY.into(), spec_json(spec));
    }
}

/// Keep the kept `blank` choices when the shell rewrites the MarkupCraft prefs from the tools' (`prefs_json`).
pub fn keep_prefs(old: &Value, new: &mut Value) {
    if let Some(b) = old.get(BLANK_PREFS_KEY)
        && let Some(o) = new.as_object_mut()
    {
        o.insert(BLANK_PREFS_KEY.into(), b.clone());
    }
}

/// `name.replace(/\.pdf$/i, '')` for the PDF title (the name `untitledName` gave always ends `.pdf`).
fn pdf_title(name: &str) -> &str {
    if name.to_ascii_lowercase().ends_with(".pdf") { name.get(..name.len() - 4).unwrap_or(name) } else { name }
}

fn now_ms() -> f64 {
    cc_clock::now_ms()
}

impl UiApp {
    /// `askBlank()`: open the dialog with the last choices (after `commitEdit(); cancelOps()`).
    pub fn blank_ask(&mut self) {
        if let Some(p) = self.pdf.as_mut() {
            p.settle();
        }
        self.blank_dlg = Some(BlankDlg::from_prefs(&self.mc_prefs));
    }

    /// `newBlank(given)`: with `given`, `cleanBlank(given)` makes the PDF at once; without, the dialog opens
    /// (`askBlank`) and the dialog's Create makes it. Returns whether the set was made (only with `given`).
    pub fn blank_new(&mut self, given: Option<&Value>) -> Result<bool, String> {
        match given {
            Some(v) => match self.blank_make(&clean_blank(Some(v))) {
                Ok(()) => Ok(true),
                Err(e) => Err(e),
            },
            None => {
                self.blank_ask();
                Ok(false)
            }
        }
    }

    /// `newBlank`'s work once the spec is known: `commitEdit(); cancelOps()`, keep the choices, `untitledName` over
    /// the open files' names, `blankPdf` with the title, open it like any other file, and say `new.done`.
    pub fn blank_make(&mut self, spec: &BlankSpec) -> Result<(), String> {
        if let Some(p) = self.pdf.as_mut() {
            p.settle();
        }
        store_prefs(&mut self.mc_prefs, spec);
        // `files.map((f) => f.name)`: every open file of the plan set, in open order
        let names: Vec<String> = self.pdf.as_ref().map(|p| p.files().into_iter().map(|f| f.name.clone()).collect()).unwrap_or_default();
        let (name, seq) = cc_markup::pages::untitled_name(&names, self.untitled_seq);
        self.untitled_seq = seq;
        let title = pdf_title(&name).to_string();
        let bytes = cc_io_markup::pages::blank_pdf(Some(&spec_json(spec)), &title, now_ms());
        self.open_file(&ImportedFile { name: name.clone(), bytes, dir: None });
        let opened = self.pdf.as_ref().is_some_and(|p| p.files().into_iter().any(|f| f.name == name));
        if !opened {
            let why = self.error.take().unwrap_or_default();
            return Err(if why.is_empty() { t0("new.failed") } else { format!("{}: {why}", t0("new.failed")) });
        }
        let paper = t0(&format!("new.paper.{}", spec.paper));
        // `t('new.orient.' + spec.orient).toLocaleLowerCase(...)`: Portrait → portrait (Spanish: Vertical → vertical)
        let orient = t0(&format!("new.orient.{}", spec.orient)).to_lowercase();
        let said =
            t("new.done", &[("name", Fill::S(name)), ("n", Fill::N(spec.pages)), ("paper", Fill::S(paper)), ("orient", Fill::S(orient))]);
        if let Some(p) = self.pdf.as_mut() {
            p.tools.message = said;
        }
        Ok(())
    }
}

/// The `markup.new` command: an empty name opens the dialog (`newBlank()`); otherwise the name is the JSON
/// `{paper, orient, grid, pages}` that `newBlank(given)` takes (cleaned by `cleanBlank`).
pub fn run(app: &mut UiApp, name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        app.blank_ask();
        return Ok(());
    }
    let v: Value = serde_json::from_str(name).map_err(|e| format!("markup.new: name = JSON {{paper, orient, grid, pages}} ({e})"))?;
    app.blank_make(&clean_blank(Some(&v)))
}

/// `askBlank`'s dialog: title, text, paper / orientation / grid / pages, the grid hint, the error, Cancel and Create.
/// Create checks the pages count the way the JS does; a bad count (or a make that failed) keeps the dialog open with
/// the words; Cancel closes it. The JS dialog's Enter submits (`submit: 'ok'`); here the Create button submits.
pub fn dialog(app: &mut UiApp, ctx: &egui::Context) {
    let Some(mut dlg) = app.blank_dlg.take() else { return };
    let mut ok = false;
    let mut cancel = false;
    crate::shell::Dialog::new(t0("new.title")).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.label(t0("new.text"));
        egui::Grid::new("mc-new-blank").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
            let l = ui.label(t0("new.paper"));
            egui::ComboBox::from_id_salt("mc-dlg-paper")
                .selected_text(t0(&format!("new.paper.{}", dlg.paper)))
                .show_ui(ui, |ui| {
                    for (group, metric) in [("new.paper.inch", false), ("new.paper.metric", true)] {
                        ui.label(egui::RichText::new(t0(group)).strong());
                        for p in papers().into_iter().filter(|p| p.metric == metric) {
                            ui.selectable_value(&mut dlg.paper, p.key.to_string(), t0(&format!("new.paper.{}", p.key)));
                        }
                    }
                })
                .response
                .labelled_by(l.id);
            ui.end_row();

            let l = ui.label(t0("new.orient"));
            ui.horizontal(|ui| {
                for v in ORIENTS {
                    ui.radio_value(&mut dlg.orient, v.to_string(), t0(&format!("new.orient.{v}")));
                }
            })
            .response
            .labelled_by(l.id);
            ui.end_row();

            let l = ui.label(t0("new.grid"));
            ui.horizontal(|ui| {
                for v in GRIDS {
                    ui.radio_value(&mut dlg.grid, v.to_string(), t0(&format!("new.grid.{v}")));
                }
            })
            .response
            .labelled_by(l.id);
            ui.end_row();

            let l = ui.label(t("new.pages", &[("max", Fill::N(MAX_PAGES))]));
            ui.add(crate::shell::field(&mut dlg.pages).desired_width(90.0)).labelled_by(l.id);
            ui.end_row();
        });
        ui.label(egui::RichText::new(t0("new.grid.hint")).small());
        if !dlg.error.is_empty() {
            ui.colored_label(ui.visuals().error_fg_color, &dlg.error);
        }
        crate::shell::foot(ui, |ui| {
            cancel = ui.add(crate::shell::Btn::new(t0("dlg.cancel"))).clicked();
            ok = ui.add(crate::shell::Btn::primary(t0("new.ok"))).clicked();
        });
    });
    if cancel {
        app.blank_dlg = None;
        return;
    }
    if ok {
        match dlg.spec().and_then(|spec| app.blank_make(&spec)) {
            Ok(()) => {
                app.blank_dlg = None;
            }
            Err(e) => {
                dlg.error = e;
                app.blank_dlg = Some(dlg);
            }
        }
        return;
    }
    app.blank_dlg = Some(dlg);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Params;

    #[test]
    fn last_choices_are_cleaned_kept_and_checked_as_the_js_does() {
        // nothing kept: cleanBlank({}) → Letter, portrait, no grid, 1 page
        let defaults = load_prefs(&Value::Null);
        assert_eq!((defaults.paper, defaults.orient, defaults.grid, defaults.pages), ("letter", "portrait", "none", 1.0));
        // junk in the prefs is cleaned, a valid choice is kept
        let prefs = json!({ "blank": { "paper": "a3", "orient": "sideways", "grid": "dot", "pages": 999 } });
        let spec = load_prefs(&prefs);
        assert_eq!((spec.paper, spec.orient, spec.grid, spec.pages), ("a3", "portrait", "dot", 20.0));
        // the dialog opens on those choices, pages typed as the JS String(n) prints them
        let dlg = BlankDlg::from_prefs(&prefs);
        assert_eq!((dlg.paper.as_str(), dlg.orient.as_str(), dlg.grid.as_str(), dlg.pages.as_str()), ("a3", "portrait", "dot", "20"));
        // check(): Number(pages.value) an integer 1..20; a valid typed count is cleaned
        for bad in ["", "0", "-1", "2.5", "21", "many", "1e3"] {
            let mut d = BlankDlg::from_spec(&spec);
            d.pages = bad.into();
            assert_eq!(d.spec().unwrap_err(), t("new.err.pages", &[("max", Fill::N(MAX_PAGES))]), "{bad}");
        }
        let mut d = BlankDlg::from_spec(&spec);
        d.pages = " 3 ".into();
        d.paper = "arch-d".into();
        d.orient = "landscape".into();
        d.grid = "square".into();
        let made = d.spec().unwrap();
        assert_eq!((made.paper, made.orient, made.grid, made.pages), ("arch-d", "landscape", "square", 3.0));
        // lsSet(LS_BLANK, spec): stored under the prefs' blank key (an absent prefs value becomes an object)
        let mut kept = Value::Null;
        store_prefs(&mut kept, &made);
        assert_eq!(kept["blank"], json!({ "paper": "arch-d", "orient": "landscape", "grid": "square", "pages": 3.0 }));
        assert_eq!(load_prefs(&kept), made);
        // the choices survive the shell rewriting the prefs from the tools' (chest, stamp, styles …)
        let mut tools = json!({ "chest": [] });
        keep_prefs(&kept, &mut tools);
        assert_eq!(tools["blank"], kept["blank"]);
        assert_eq!(tools["chest"], json!([]));
    }

    #[test]
    fn markup_new_makes_untitled_pdfs_opens_them_like_any_file_and_remembers_the_choices() {
        let mut app = UiApp::default();
        // newBlank(given): 2 pages, A4 landscape, dots
        let given = json!({ "paper": "a4", "orient": "landscape", "grid": "dot", "pages": 2 });
        assert!(app.blank_new(Some(&given)).unwrap());
        let p = app.pdf.as_ref().expect("the blank set opened");
        assert_eq!(p.files().len(), 1);
        assert_eq!(p.cur.name, "Untitled-1.pdf");
        assert_eq!(p.cur.pages.len(), 2);
        // the choices are kept in the prefs' blank key
        assert_eq!(app.mc_prefs["blank"], json!({ "paper": "a4", "orient": "landscape", "grid": "dot", "pages": 2.0 }));
        // the status line says new.done, as status(t('new.done', …)) does
        let said = t(
            "new.done",
            &[
                ("name", Fill::S("Untitled-1.pdf".into())),
                ("n", Fill::N(2.0)),
                ("paper", Fill::S(t0("new.paper.a4"))),
                ("orient", Fill::S(t0("new.orient.landscape").to_lowercase())),
            ],
        );
        assert_eq!(app.pdf.as_ref().unwrap().tools.message, said);
        // the command with the JSON spec makes the next one in the same set: Untitled-2.pdf, named after the open files
        app.run(
            "markup.new",
            &Params { name: Some(json!({ "paper": "letter", "grid": "none", "pages": 1 }).to_string()), ..Default::default() },
        )
        .unwrap();
        let p = app.pdf.as_ref().unwrap();
        assert_eq!(p.files().len(), 2);
        assert_eq!(p.files()[1].name, "Untitled-2.pdf");
        // Untitled-1.pdf already exists, so the sequence takes the next free number past what the names carry
        app.untitled_seq = 0.0;
        app.run("markup.new", &Params { name: Some(json!({ "paper": "tabloid", "pages": 3 }).to_string()), ..Default::default() }).unwrap();
        assert_eq!(app.pdf.as_ref().unwrap().files()[2].name, "Untitled-3.pdf");
        // the dialog's last choices are the last spec made (the dialog's own spec() is tested above)
        assert_eq!(load_prefs(&app.mc_prefs), clean_blank(Some(&json!({ "paper": "tabloid", "pages": 3 }))));
        // markup.new with no name asks: the dialog opens on the kept choices, nothing is made yet
        let before = app.pdf.as_ref().unwrap().files().len();
        app.run("markup.new", &Params::default()).unwrap();
        let dlg = app.blank_dlg.clone().expect("the dialog opens");
        assert_eq!((dlg.paper.as_str(), dlg.pages.as_str()), ("tabloid", "3"));
        assert_eq!(app.pdf.as_ref().unwrap().files().len(), before);
        // a name that is not JSON is refused
        assert!(app.run("markup.new", &Params { name: Some("not json".into()), ..Default::default() }).is_err());
    }

    #[test]
    fn the_dialog_draws_its_fields_and_hint() {
        let mut app = UiApp::default();
        app.blank_ask();
        assert!(app.blank_dlg.is_some());
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            dialog(&mut app, ui.ctx());
        });
        out.textures_delta.clear();
        // the dialog stays open until Create or Cancel (no click here)
        assert!(app.blank_dlg.is_some());
        // the error line draws too
        app.blank_dlg.as_mut().unwrap().error = t("new.err.pages", &[("max", Fill::N(MAX_PAGES))]);
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            dialog(&mut app, ui.ctx());
        });
        out.textures_delta.clear();
        assert!(app.blank_dlg.is_some());
    }
}
