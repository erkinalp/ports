//! Model › Model report… (0.14 MW.283; model-report-panel.js): what the model is made of, by tag, material or component.
//! The figures are cc_m3d::report; this file is the panel: scope (whole model / selection), grouping, hidden things, the
//! live table, click a line to select what it counts, Copy (tab-separated) and Save as CSV. Nothing in the model
//! changes, so there is no undo step.
//!
//! Actions (`model.edit=<action>`): model-report (opens; rescopes to the selection when already open), report-close,
//! report-all, report-selection, report-by:<tag|material|component>, report-hidden:<on|off>, report-pick:<row key>,
//! report-copy (the dialog's Copy has already put the text on the clipboard; this says so), report-csv.

use cc_m3d::ops::Sel;
use cc_m3d::report::{BY, Opts, Report, build_report, report_csv};

use crate::mcact::color_label;
use crate::modelcraft::{ModelView, mt};

/// The report panel's state: its choices and the scope captured when it was asked for.
#[derive(Clone, Debug)]
pub struct ReportDlg {
    pub by: String,
    pub hidden: bool,
    /// None: the whole model. Some: the selected things at that path (the JS scope captured on open / Selection).
    pub scope: Option<(Vec<Sel>, Vec<f64>)>,
}

impl ModelView {
    /// The report actions; None when `name` is not one of them.
    pub fn report_act(&mut self, name: &str, arg: &str) -> Option<Result<(), String>> {
        let r = match name {
            "model-report" => {
                self.report_open();
                Ok(())
            }
            "report-close" => {
                self.report_dlg = None;
                Ok(())
            }
            "report-all" => {
                if let Some(d) = self.report_dlg.as_mut() {
                    d.scope = None;
                }
                Ok(())
            }
            "report-selection" => {
                let sel: Vec<Sel> = self.tools.host.sel.iter().filter(|s| s.t == "i" || s.t == "f").cloned().collect();
                if sel.is_empty() {
                    self.print(mt("mrep.nothing_selected", &[]));
                } else if let Some(d) = self.report_dlg.as_mut() {
                    d.scope = Some((sel, self.tools.host.path.clone()));
                }
                Ok(())
            }
            "report-by" => {
                let by = if BY.contains(&arg) { arg } else { "tag" };
                self.report_by = by.to_string();
                if let Some(d) = self.report_dlg.as_mut() {
                    d.by = by.to_string();
                }
                Ok(())
            }
            "report-hidden" => {
                let on = matches!(arg, "on" | "true" | "1");
                self.report_hidden = on;
                if let Some(d) = self.report_dlg.as_mut() {
                    d.hidden = on;
                }
                Ok(())
            }
            "report-copied" => {
                self.print(mt("mrep.copied", &[]));
                Ok(())
            }
            "report-csv" => {
                let Some(d) = self.report_dlg.clone() else { return Some(Ok(())) };
                let rep = self.report_now(&d);
                let u = self.tools.host.model.units.clone();
                let tr = |k: &str| mt(k, &[]);
                let area = |v: f64| cc_m3d::units::format_area(v, &u);
                let volume = |v: f64| cc_m3d::units::format_volume(v, &u);
                let csv = report_csv(&rep, &tr, &area, &volume, ',');
                let name = format!("{}-model-report-{}.csv", self.base_name(), d.by);
                let mut bytes = Vec::with_capacity(csv.len() + 3);
                bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
                bytes.extend_from_slice(csv.as_bytes());
                self.pending_save = Some((name.clone(), bytes));
                self.print(mt("mrep.saved_file", &[("name", &name)]));
                Ok(())
            }
            "report-pick" => {
                self.report_pick(arg);
                Ok(())
            }
            _ => return None,
        };
        Some(r)
    }

    /// openModelReport: the selection is the scope when there is one; an already-open panel is rescoped.
    pub fn report_open(&mut self) {
        let sel: Vec<Sel> = self.tools.host.sel.iter().filter(|s| s.t == "i" || s.t == "f").cloned().collect();
        let scope = if sel.is_empty() { None } else { Some((sel, self.tools.host.path.clone())) };
        if let Some(d) = self.report_dlg.as_mut() {
            d.scope = scope;
        } else {
            self.report_dlg = Some(ReportDlg { by: self.report_by.clone(), hidden: self.report_hidden, scope });
        }
    }

    fn report_now(&self, d: &ReportDlg) -> Report {
        let model = &self.tools.host.model;
        let (sel, path): (Option<&[Sel]>, &[f64]) = match &d.scope {
            Some((s, p)) => (Some(s.as_slice()), p.as_slice()),
            None => (None, &[]),
        };
        let opts = Opts { by: &d.by, hidden_count: d.hidden, sel, path };
        let mut label = |c: Option<&str>, _s: Option<&str>| color_label(model, c);
        build_report(model, &opts, &mut label)
    }

    /// A click on a report line: select what it counts at the most common place in the model.
    fn report_pick(&mut self, key: &str) {
        let Some(d) = self.report_dlg.clone() else { return };
        let rep = self.report_now(&d);
        let Some(r) = rep.rows.iter().find(|r| r.key == key) else { return };
        let mut at: Vec<(Vec<f64>, Vec<Sel>)> = Vec::new();
        for f in &r.refs {
            if let Some(e) = at.iter_mut().find(|(p, _)| *p == f.path) {
                e.1.push(Sel::new(&f.t, f.id));
            } else {
                at.push((f.path.clone(), vec![Sel::new(&f.t, f.id)]));
            }
        }
        let Some((path, items)) = at.into_iter().max_by_key(|(_, i)| i.len()) else { return };
        let _ = self.tools.escape();
        if path != self.tools.host.path {
            self.tools.host.path = path.clone();
            self.seen_path = path;
        }
        self.set_tool("select");
        self.tools.host.set_sel(items);
        let total = r.refs.len();
        let multiple = self.report_now(&d).rows.iter().find(|x| x.key == key).is_some_and(|x| {
            let mut paths: Vec<&Vec<f64>> = Vec::new();
            for f in &x.refs {
                if !paths.contains(&&f.path) {
                    paths.push(&f.path);
                }
            }
            paths.len() > 1
        });
        let n = self.tools.host.sel.len();
        let msg = mt(if multiple { "mrep.picked.some" } else { "mrep.picked" }, &[("n", &n.to_string()), ("total", &total.to_string())]);
        self.print(msg);
    }

    /// The report panel.
    pub fn report_dialog_ui(&mut self, ctx: &egui::Context, act: &mut Option<String>) {
        let Some(d) = self.report_dlg.clone() else { return };
        let u = self.tools.host.model.units.clone();
        let rep = self.report_now(&d);
        let mut a: Option<String> = None;
        crate::shell::Dialog::new(mt("mrep.title", &[]))
            .modeless()
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(mt(if d.scope.is_some() { "mrep.scope.of_selection" } else { "mrep.scope.of_all" }, &[]))
                            .small(),
                    );
                });
                ui.horizontal(|ui| {
                    if ui.selectable_label(d.scope.is_none(), mt("mrep.scope.all", &[])).clicked() {
                        a = Some("report-all".into());
                    }
                    if ui.selectable_label(d.scope.is_some(), mt("mrep.scope.selection", &[])).clicked() {
                        a = Some("report-selection".into());
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(mt("mrep.by", &[]));
                    let shown = mt(&format!("mrep.by.{}", d.by), &[]);
                    egui::ComboBox::from_id_salt("mc-mrep-by").width(120.0).selected_text(shown).show_ui(ui, |ui| {
                        for (k, key) in BY.iter().enumerate() {
                            let key = *key;
                            let _ = k;
                            if ui.selectable_label(d.by == key, mt(&format!("mrep.by.{key}"), &[])).clicked() {
                                a = Some(format!("report-by:{key}"));
                            }
                        }
                    });
                    let mut hid = d.hidden;
                    if ui.checkbox(&mut hid, mt("mrep.hidden", &[])).changed() {
                        a = Some(format!("report-hidden:{}", if hid { "on" } else { "off" }));
                    }
                });
                let any = rep.rows.iter().any(|r| r.area > 0.0 || r.groups > 0.0 || r.components > 0.0 || r.meshes > 0.0 || r.copies > 0.0)
                    || rep.totals.area > 0.0
                    || rep.totals.groups > 0.0
                    || rep.totals.components > 0.0
                    || rep.totals.meshes > 0.0;
                if !any {
                    ui.label(mt("mrep.none", &[]));
                } else {
                    let area = |v: f64| cc_m3d::units::format_area(v, &u);
                    let vol = |v: f64| cc_m3d::units::format_volume(v, &u);
                    let num = |n: f64| if n == 0.0 { "–".to_string() } else { cc_m3d::js::num_str(n) };
                    let t = &rep.totals;
                    egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                        egui::Grid::new("mc-mrep-table").striped(true).num_columns(6).show(ui, |ui| {
                            if rep.by == "tag" {
                                for h in [
                                    "mrep.col.tag",
                                    "mrep.col.area",
                                    "mrep.col.volume",
                                    "mrep.col.groups",
                                    "mrep.col.components",
                                    "mrep.col.open",
                                ] {
                                    ui.label(egui::RichText::new(mt(h, &[])).strong());
                                }
                                ui.end_row();
                                for r in &rep.rows {
                                    let name = if r.key.is_empty() { mt("mrep.untagged", &[]) } else { r.name.clone() };
                                    if r.refs.is_empty() {
                                        ui.label(name);
                                    } else if ui.selectable_label(false, name).clicked() {
                                        a = Some(format!("report-pick:{}", r.key));
                                    }
                                    ui.label(area(r.area));
                                    ui.label(if r.solids != 0.0 { vol(r.volume) } else { "–".into() });
                                    ui.label(num(r.groups));
                                    ui.label(num(r.components));
                                    ui.label(num(r.open));
                                    ui.end_row();
                                }
                                ui.label(mt("mrep.total", &[]));
                                ui.label(area(t.area));
                                ui.label(if t.solids != 0.0 { vol(t.volume) } else { "–".into() });
                                ui.label(num(t.groups));
                                ui.label(num(t.components));
                                ui.label(num(t.open));
                                ui.end_row();
                            } else if rep.by == "material" {
                                for h in ["mrep.col.material", "mrep.col.area", "mrep.col.volume", "mrep.col.solids", "mrep.col.open"] {
                                    ui.label(egui::RichText::new(mt(h, &[])).strong());
                                }
                                ui.label("");
                                ui.end_row();
                                for r in &rep.rows {
                                    if r.refs.is_empty() {
                                        ui.label(r.name.clone());
                                    } else if ui.selectable_label(false, r.name.clone()).clicked() {
                                        a = Some(format!("report-pick:{}", r.key));
                                    }
                                    ui.label(area(r.area));
                                    ui.label(if r.solids != 0.0 { vol(r.volume) } else { "–".into() });
                                    ui.label(num(r.solids));
                                    ui.label(num(r.open));
                                    ui.label("");
                                    ui.end_row();
                                }
                                ui.label(mt("mrep.total", &[]));
                                ui.label(area(t.area));
                                ui.label(if t.solids != 0.0 { vol(t.volume) } else { "–".into() });
                                ui.label(num(t.solids));
                                ui.label(num(t.open));
                                ui.label("");
                                ui.end_row();
                            } else {
                                for h in [
                                    "mrep.col.component",
                                    "mrep.col.copies",
                                    "mrep.col.area_one",
                                    "mrep.col.volume_one",
                                    "mrep.col.area_all",
                                    "mrep.col.volume_all",
                                ] {
                                    ui.label(egui::RichText::new(mt(h, &[])).strong());
                                }
                                ui.end_row();
                                for r in &rep.rows {
                                    let name = if r.name.is_empty() { mt("mrep.unnamed", &[]) } else { r.name.clone() };
                                    if ui.selectable_label(false, name).clicked() {
                                        a = Some(format!("report-pick:{}", r.key));
                                    }
                                    ui.label(num(r.copies));
                                    ui.label(area(r.area_one));
                                    ui.label(if r.volume_one != 0.0 { vol(r.volume_one) } else { "–".into() });
                                    ui.label(area(r.area));
                                    ui.label(if r.volume != 0.0 { vol(r.volume) } else { "–".into() });
                                    ui.label("");
                                    ui.end_row();
                                }
                                ui.label(format!("{} ({})", mt("mrep.total", &[]), mt("mrep.model", &[])));
                                ui.label(num(t.components));
                                ui.label("");
                                ui.label("");
                                ui.label(area(t.area));
                                ui.label(if t.solids != 0.0 { vol(t.volume) } else { "–".into() });
                                ui.end_row();
                            }
                        });
                    });
                    if rep.by != "component" {
                        let note = if rep.by == "tag" { "mrep.note.tag" } else { "mrep.note.material" };
                        ui.label(egui::RichText::new(mt(note, &[])).small());
                    } else {
                        ui.label(egui::RichText::new(mt("mrep.note.component", &[])).small());
                    }
                    if t.open != 0.0 {
                        let k = if t.open == 1.0 { "mrep.note.open.one" } else { "mrep.note.open.many" };
                        ui.label(egui::RichText::new(mt(k, &[("n", &num(t.open))])).small());
                    }
                    if t.loose != 0.0 {
                        let k = if t.loose == 1.0 { "mrep.note.loose.one" } else { "mrep.note.loose.many" };
                        ui.label(egui::RichText::new(mt(k, &[("n", &num(t.loose))])).small());
                    }
                    if rep.cut {
                        ui.label(egui::RichText::new(mt("mrep.note.cut", &[])).small());
                    }
                }
                crate::shell::foot(ui, |ui| {
                    if ui.add_enabled(any, crate::shell::Btn::new(mt("mrep.copy", &[]))).clicked() {
                        let tr = |k: &str| mt(k, &[]);
                        let area = |v: f64| cc_m3d::units::format_area(v, &u);
                        let volume = |v: f64| cc_m3d::units::format_volume(v, &u);
                        let tsv = report_csv(&rep, &tr, &area, &volume, '\t');
                        ui.ctx().copy_text(tsv);
                        a = Some("report-copied".into());
                    }
                    if ui.add_enabled(any, crate::shell::Btn::primary(mt("mrep.csv", &[]))).clicked() {
                        a = Some("report-csv".into());
                    }
                    if ui.add(crate::shell::Btn::new(mt("mrep.close", &[]))).clicked() {
                        a = Some("report-close".into());
                    }
                });
            });
        if a.is_some() {
            *act = a;
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::mcedit::testkit::groups;
    use crate::modelcraft::ModelView;

    #[test]
    fn report_panel_opens_and_scopes() {
        let mut v = groups(&[0.0, 0.5]);
        v.act("units:m").unwrap();
        v.act("select-all").unwrap();
        v.act("model-report").unwrap();
        let d = v.report_dlg.clone().unwrap();
        assert_eq!(d.by, "tag");
        assert!(d.scope.is_some(), "opened with a selection: scoped to it");
        v.act("report-by:material").unwrap();
        assert_eq!(v.report_dlg.as_ref().map(|d| d.by.as_str()), Some("material"));
        v.act("report-hidden:on").unwrap();
        assert!(v.report_dlg.as_ref().is_some_and(|d| d.hidden));
        v.act("report-all").unwrap();
        assert!(v.report_dlg.as_ref().is_some_and(|d| d.scope.is_none()));
        v.act("report-close").unwrap();
        assert!(v.report_dlg.is_none());
        v.act("report-copied").unwrap();
        assert_eq!(v.message, crate::modelcraft::mt("mrep.copied", &[]), "the copied message prints");
    }

    #[test]
    fn report_pick_selects_refs() {
        let mut v = groups(&[0.0, 0.5]);
        v.act("units:m").unwrap();
        v.act("select-none").unwrap();
        v.act("model-report").unwrap();
        v.act("report-all").unwrap();
        v.act("report-pick:").unwrap();
        assert!(v.tools.host.sel.len() >= 2, "untagged row selects the two groups");
    }
}
