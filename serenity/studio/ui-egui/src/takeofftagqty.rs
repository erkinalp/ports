//! TakeoffCraft's Tag schedule dialog (`tagqty-ui.js`, 0.8 SU.915): pick the CSV a BimCraft tag schedule left, say which
//! column names the line and which holds the number, see the quantities it will make, and add them (each distinct name
//! becomes a typed quantity through `cc_takeoff::tagqty` → `fixedqty::import_quantities`, one undo step). The state
//! (`load`, `preview`, `clear`) is `cc_takeoff::tagqty::Picker`; the import command `takeoff.tagqty import:PATH|text:TEXT`
//! lives in `pdfcmd.rs`.

use egui::RichText;
use serde_json::Value;

use cc_takeoff::i18n::{F, t, tf};
use cc_takeoff::jv;
use cc_takeoff::tagqty::{self, Picker};
use cc_takeoff::units;

use crate::takeofftools::TakeoffMode;

/// The Tag schedule dialog's UI state.
pub struct TagQtyUi {
    pub open: bool,
    pub msg: String,
    /// the Pick button asked for the host file picker
    pub want_pick: bool,
    pub picker: Picker,
}

impl Default for TagQtyUi {
    fn default() -> Self {
        TagQtyUi { open: false, msg: String::new(), want_pick: false, picker: Picker::default() }
    }
}

impl TagQtyUi {
    /// `load(file)`: keep the read error's words, or the guess `Picker::load` took.
    pub fn load(&mut self, name: &str, text: &str) {
        match self.picker.load(name, text) {
            Ok(()) => self.msg.clear(),
            Err(code) => {
                self.msg = tf("eg915.file.err", &[("file", F::S(name.into())), ("why", F::S(t(&format!("eg915.err.{code}"))))]);
            }
        }
    }

    /// `addNow()`: import the previewed quantities into the takeoff (one undo step); clears the file on success.
    pub fn add(&mut self, tk: &mut cc_takeoff::model::Takeoff, project: &str, now: &str) -> Option<Value> {
        let b = self.picker.preview(project, now)?;
        if b.get("ok") != Some(&Value::Bool(true)) {
            let why = b.get("error").and_then(Value::as_str).unwrap_or("none");
            self.msg = tf("eg915.file.err", &[("file", F::S(self.picker.file.clone())), ("why", F::S(t(&format!("eg915.err.{why}"))))]);
            return None;
        }
        let qf = cc_takeoff::fixedqty::read_quantities(b.get("file").unwrap_or(&Value::Null));
        if qf.get("ok") != Some(&Value::Bool(true)) {
            self.msg = qf.get("error").and_then(Value::as_str).unwrap_or("refused").to_string();
            return None;
        }
        match cc_takeoff::fixedqty::import_quantities(tk, &qf, now) {
            Ok(res) => {
                let n = |k: &str| res.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                self.msg = format!("Added {:.0} quantities, updated {:.0}, unchanged {:.0}.", n("added"), n("updated"), n("same"));
                self.picker.clear();
                Some(b)
            }
            Err(e) => {
                self.msg = e;
                None
            }
        }
    }
}

impl TakeoffMode {
    /// The dialog (`tagqty-ui.js`'s render + addNow).
    pub fn tagqty_dialog(&mut self, ctx: &egui::Context, tok: &crate::theme::Tokens) {
        if !self.tagqty.open {
            return;
        }
        let mut pick = self.tagqty.picker.clone();
        let msg = self.tagqty.msg.clone();
        let mut open = true;
        let mut want_pick = false;
        let mut add = false;
        let project = tagqty::project_of(&pick.file);
        let now = cc_takeoff::bids_ui::to_iso(cc_clock::now_ms());
        crate::shell::Dialog::new(t("eg915.h")).collapsible(false).show(ctx, |ui| {
            ui.set_max_width(680.0);
            let Some(sched) = pick.sched.as_ref() else {
                ui.label(RichText::new(t("eg915.lead.text")).small().color(tok.text_dim));
                if ui.button(t("eg915.pick")).clicked() {
                    want_pick = true;
                }
                if !msg.is_empty() {
                    ui.label(RichText::new(&msg).small().color(tok.text_dim));
                }
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::primary(t("btn.close"))).clicked() {
                        open = false;
                    }
                });
                return;
            };
            let head: Vec<String> = jv::arr(sched.get("head"))
                .map(Vec::as_slice)
                .unwrap_or(&[])
                .iter()
                .map(|v| jv::str(Some(v)).unwrap_or("").to_string())
                .collect();
            let rows_n = jv::arr(sched.get("rows")).map_or(0, Vec::len) as f64;
            ui.horizontal_wrapped(|ui| {
                ui.label(tf("eg915.file", &[("file", F::S(pick.file.clone())), ("n", F::N(rows_n))]));
                if ui.button(t("eg915.pick")).clicked() {
                    want_pick = true;
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(t("eg915.name"));
                let shown = head
                    .get(pick.name_col)
                    .filter(|h| !h.is_empty())
                    .cloned()
                    .unwrap_or_else(|| format!("#{}", pick.name_col.saturating_add(1)));
                egui::ComboBox::from_id_salt("tk_tagqty_name").selected_text(shown).show_ui(ui, |ui| {
                    for (i, h) in head.iter().enumerate() {
                        let label = if h.is_empty() { format!("#{}", i.saturating_add(1)) } else { h.clone() };
                        ui.selectable_value(&mut pick.name_col, i, label);
                    }
                });
                ui.label(t("eg915.qty"));
                let qty_shown =
                    pick.qty_col.and_then(|i| head.get(i)).filter(|h| !h.is_empty()).cloned().unwrap_or_else(|| t("eg915.rows"));
                egui::ComboBox::from_id_salt("tk_tagqty_qty").selected_text(qty_shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut pick.qty_col, None, t("eg915.rows"));
                    for (i, h) in head.iter().enumerate() {
                        let label = if h.is_empty() { format!("#{}", i.saturating_add(1)) } else { h.clone() };
                        ui.selectable_value(&mut pick.qty_col, Some(i), label);
                    }
                });
                ui.label(t("eg915.unit"));
                egui::ComboBox::from_id_salt("tk_tagqty_unit").selected_text(pick.unit.clone()).show_ui(ui, |ui| {
                    for u in units::units_for("fixed") {
                        ui.selectable_value(&mut pick.unit, (*u).to_string(), *u);
                    }
                });
                ui.label(t("eg915.mult"));
                ui.add(egui::DragValue::new(&mut pick.mult).speed(0.1).range(1e-9..=1e9));
            });
            let b = tagqty::build(sched, pick.name_col, pick.qty_col, &pick.unit, pick.mult, &project, "", &now);
            let ok = b.get("ok") == Some(&Value::Bool(true));
            if ok {
                let groups = b.get("groups").and_then(Value::as_f64).unwrap_or(0.0);
                let skipped = b.get("skipped").and_then(Value::as_f64).unwrap_or(0.0);
                ui.label(
                    RichText::new(tf("eg915.summary", &[("n", F::N(groups)), ("skipped", F::N(skipped))])).small().color(tok.text_dim),
                );
                let items: &[Value] = jv::arr(b.get("file").and_then(|f| f.get("items"))).map(Vec::as_slice).unwrap_or(&[]);
                egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                    for it in items.iter().take(12) {
                        let name = jv::str(it.get("name")).unwrap_or("");
                        let qty = jv::num(it.get("qty")).unwrap_or(0.0);
                        let u = jv::str(it.get("unit")).unwrap_or("");
                        let note = jv::str(it.get("note")).unwrap_or("");
                        ui.label(format!("{name}   {qty} {u} - {note}"));
                    }
                });
                if groups > 12.0 {
                    ui.label(RichText::new(tf("eg915.more", &[("n", F::N(groups - 12.0))])).small().color(tok.text_dim));
                }
            } else {
                let why = b.get("error").and_then(Value::as_str).unwrap_or("none");
                ui.label(RichText::new(t(&format!("eg915.err.{why}"))).small().color(tok.text_dim));
            }
            if !msg.is_empty() {
                ui.label(RichText::new(&msg).small().color(tok.text_dim));
            }
            crate::shell::foot(ui, |ui| {
                if ui.add_enabled(ok, crate::shell::Btn::new(t("eg915.add"))).clicked() {
                    add = true;
                }
                if ui.add(crate::shell::Btn::primary(t("btn.close"))).clicked() {
                    open = false;
                }
            });
        });
        self.tagqty.picker = pick;
        if want_pick {
            self.tagqty.want_pick = true;
        }
        let mut next_open = open;
        if add {
            if self.tagqty.add(&mut self.tk, &project, &now).is_some() {
                self.message = self.tagqty.msg.clone();
                next_open = false;
            }
        }
        self.tagqty.open = next_open;
    }
}

impl crate::pdfview::PdfView {
    /// A tag-schedule CSV chosen in the dialog: read it and keep the guess (or say why it was refused).
    pub fn takeoff_tagqty_import(&mut self, name: &str, bytes: &[u8]) {
        self.sync_takeoff();
        match String::from_utf8(bytes.to_vec()) {
            Ok(text) => self.takeoff.tagqty.load(name, &text),
            Err(_) => self.takeoff.tagqty.msg = tf("eg915.file.bad", &[("file", F::S(name.into()))]),
        }
    }
}

impl crate::pdfview::PdfView {
    /// A `cadcraft-quantities` JSON chosen in the file picker: validate it and join the takeoff in one undo step, with
    /// `importQuantityFile`'s status line (`fixedqty::import_message`).
    pub fn takeoff_quantities_import(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let v: Value = serde_json::from_slice(bytes).map_err(|_| "takeoff.quantities: not JSON".to_string())?;
        if !cc_takeoff::fixedqty::is_quantities(&v) {
            return Err("takeoff.quantities: not a cadcraft-quantities file".into());
        }
        let r = cc_takeoff::fixedqty::read_quantities(&v);
        let now = cc_takeoff::bids_ui::to_iso(cc_clock::now_ms());
        if r.get("ok") == Some(&Value::Bool(true)) {
            match cc_takeoff::fixedqty::import_quantities(&mut self.takeoff.tk, &r, &now) {
                Ok(res) => self.takeoff.message = cc_takeoff::fixedqty::import_message(name, &r, &res),
                Err(e) => return Err(e),
            }
        } else {
            let err = r.get("error").and_then(|x| x.as_str()).unwrap_or("").to_string();
            self.takeoff.message = tf("qty.in.failed", &[("file", F::S(name.to_string())), ("error", F::S(err))]);
        }
        Ok(())
    }
}
