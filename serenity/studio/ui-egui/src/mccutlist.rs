//! Edit › Cut list… (0.14 MW.247; cut-list-panel.js): the groups and components as boards, with lumber names, board
//! feet, sticks and sheets to buy and totals. The reading and figures are cc_m3d::cutlist; this file is the panel:
//! scope (whole model / selection), the settings, the tables and notes, click a line to select its parts, Copy (TSV),
//! Save CSV and Place in the model (3D text). Settings are kept for the session only (the JS stores them in the model
//! file's addons.cutlist, which this port does not carry).
//!
//! Actions (`model.edit=<action>`): cut-list (opens; rescopes to the selection when open), cutl-close, cutl-all,
//! cutl-selection, cutl-pick:<board|sheet>:<index>, cutl-copied, cutl-csv, cutl-place.

use cc_m3d::cutlist::{
    CutOpts, CutReport, PartsOut, ReadOpts, area_text, cut_csv, cut_report, group_parts, is_imperial, names_by_default, read_parts,
    volume_text,
};
use cc_m3d::ops::Sel;
use cc_m3d_tools::tools::ToolArg;
use serde_json::Value;

use crate::mcact::{color_label, ns};
use crate::modelcraft::{ModelView, mt};

#[derive(Clone, Debug)]
pub struct CutListDlg {
    pub scope: Option<(Vec<f64>, Vec<f64>)>,
    pub inside: String,
    pub names: bool,
    pub sheet_max: String,
    pub stock: String,
    pub sheet: String,
    pub waste: String,
    pub price: String,
    pub price_sheet: String,
}

const SHEET_MAX: &str = "20 mm";

fn stock_default(imp: bool) -> &'static str {
    if imp { "8', 10', 12', 14', 16'" } else { "2.4 m, 3 m, 3.6 m, 4.2 m, 4.8 m" }
}
fn sheet_default(imp: bool) -> &'static str {
    if imp { "4' x 8'" } else { "1220 mm x 2440 mm" }
}

impl ModelView {
    pub fn cutlist_act(&mut self, name: &str, arg: &str) -> Option<Result<(), String>> {
        let r = match name {
            "cut-list" => {
                self.cutlist_open();
                Ok(())
            }
            "cutl-close" => {
                self.cut_list_dlg = None;
                Ok(())
            }
            "cutl-all" => {
                if let Some(d) = self.cut_list_dlg.as_mut() {
                    d.scope = None;
                }
                Ok(())
            }
            "cutl-selection" => {
                let ids: Vec<f64> = self.tools.host.sel.iter().filter(|s| s.t == "i").map(|s| s.id).collect();
                if ids.is_empty() {
                    self.print(mt("cutl.nothing_selected", &[]));
                } else if let Some(d) = self.cut_list_dlg.as_mut() {
                    d.scope = Some((ids, self.tools.host.path.clone()));
                }
                Ok(())
            }
            "cutl-pick" => {
                self.cutlist_pick(arg);
                Ok(())
            }
            "cutl-copied" => {
                self.print(mt("cutl.copied", &[]));
                Ok(())
            }
            "cutl-csv" => {
                let Some(d) = self.cut_list_dlg.clone() else { return Some(Ok(())) };
                let (rep, _) = self.cutlist_now(&d);
                let u = self.tools.host.model.units.clone();
                let tr = |k: &str, v: &[(&str, &str)]| mt(k, v);
                let len = |v: f64| cc_m3d::units::format_length(v, &u);
                let mat = |c: Option<&str>| color_label(&self.tools.host.model, c);
                let csv = cut_csv(&rep, &len, &tr, &mat, ',');
                let name = format!("{}-cut-list.csv", self.base_name());
                self.pending_save = Some((name.clone(), csv.into_bytes()));
                self.print(mt("cutl.saved_file", &[("name", &name)]));
                Ok(())
            }
            "cutl-place" => {
                self.cutlist_place();
                Ok(())
            }
            _ => return None,
        };
        Some(r)
    }

    /// openCutList(): the selected placements are the scope when there are any; an open panel is rescoped.
    pub fn cutlist_open(&mut self) {
        let ids: Vec<f64> = self.tools.host.sel.iter().filter(|s| s.t == "i").map(|s| s.id).collect();
        let scope = if ids.is_empty() { None } else { Some((ids, self.tools.host.path.clone())) };
        if let Some(d) = self.cut_list_dlg.as_mut() {
            d.scope = scope;
            return;
        }
        let imp = is_imperial(&self.tools.host.model.units);
        self.cut_list_dlg = Some(CutListDlg {
            scope,
            inside: "0".into(),
            names: names_by_default(&self.tools.host.model.units),
            sheet_max: SHEET_MAX.into(),
            stock: stock_default(imp).into(),
            sheet: sheet_default(imp).into(),
            waste: "0".into(),
            price: String::new(),
            price_sheet: String::new(),
        });
    }

    fn cutlist_len(&self, s: &str) -> Option<f64> {
        self.parse_len(s.trim()).filter(|v| *v > 0.0)
    }

    fn cutlist_options(&self, d: &CutListDlg) -> (CutOpts, Vec<String>) {
        let u = self.tools.host.model.units.clone();
        let imp = is_imperial(&u);
        let mut bad: Vec<String> = Vec::new();
        let len = |x: &str| self.cutlist_len(x);
        let num = |label: &str, s: &str, bad: &mut Vec<String>| -> Option<f64> {
            if s.trim().is_empty() {
                return None;
            }
            let v = s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0);
            if v.is_none() {
                bad.push(label.to_string());
            }
            v
        };
        let sheet_max = len(&d.sheet_max);
        if sheet_max.is_none() {
            bad.push(mt("cutl.sheetmax", &[]));
        }
        let parse_list = |s: &str| -> Vec<Option<f64>> {
            s.split([',', ';']).map(str::trim).filter(|x| !x.is_empty()).take(30).map(|x| len(x)).collect()
        };
        let mut lengths = parse_list(&d.stock);
        let stock_label = mt("cutl.stock", &[]);
        if lengths.is_empty() || lengths.iter().any(Option::is_none) {
            bad.push(stock_label);
            lengths = parse_list(stock_default(imp));
        }
        let stock: Vec<f64> = lengths.into_iter().map(|v| v.unwrap_or(f64::NAN)).collect();
        let parse_two = |s: &str| -> Vec<Option<f64>> { s.split(['x', '×', 'X']).map(|x| len(x)).collect() };
        let mut size = parse_two(&d.sheet);
        let sheet_label = mt("cutl.sheetsize", &[]);
        if size.len() != 2 || size.iter().any(Option::is_none) {
            bad.push(sheet_label);
            size = parse_two(sheet_default(imp));
        }
        let sh = [size.first().and_then(|v| *v).unwrap_or(1.2192), size.get(1).and_then(|v| *v).unwrap_or(2.4384)];
        let waste_label = mt("cutl.waste", &[]);
        let waste = num(&waste_label, &d.waste, &mut bad).unwrap_or(0.0);
        let price_label = mt(if imp { "cutl.price.bf" } else { "cutl.price.m3" }, &[]);
        let price_lumber = num(&price_label, &d.price, &mut bad);
        let ps_label = mt("cutl.price.sheet", &[]);
        let price_sheet = num(&ps_label, &d.price_sheet, &mut bad);
        (
            CutOpts {
                imperial: imp,
                names: d.names,
                sheet_max: sheet_max.unwrap_or(0.02),
                stock,
                sheet: sh,
                waste,
                price_lumber,
                price_sheet,
            },
            bad,
        )
    }

    fn cutlist_now(&self, d: &CutListDlg) -> (CutReport, PartsOut) {
        let (opts, _) = self.cutlist_options(d);
        let inside = d.inside.trim().parse::<f64>().ok().filter(|v| v.is_finite()).unwrap_or(0.0).round().clamp(0.0, 8.0) as i64;
        let (ids, path) = match &d.scope {
            Some((ids, path)) => (Some(ids.clone()), path.clone()),
            None => (None, Vec::new()),
        };
        let ro = ReadOpts { ids, path, inside, auto_names: vec![mt("m3d.mesh.name", &[])] };
        let parts = read_parts(&self.tools.host.model, &ro);
        let lines = group_parts(&parts.parts);
        (cut_report(&lines, &opts), parts)
    }

    fn cutlist_pick(&mut self, arg: &str) {
        let mut it = arg.split(':');
        let (kind, idx) = (it.next().unwrap_or(""), it.next().and_then(|s| s.parse::<usize>().ok()));
        let Some(idx) = idx else { return };
        let Some(d) = self.cut_list_dlg.clone() else { return };
        let (rep, _) = self.cutlist_now(&d);
        let parts =
            if kind == "sheet" { rep.sheets.get(idx).map(|s| s.parts.clone()) } else { rep.boards.get(idx).map(|b| b.parts.clone()) };
        let Some(parts) = parts else { return };
        let mut at: Vec<(Vec<f64>, Vec<f64>)> = Vec::new();
        for p in &parts {
            if let Some(e) = at.iter_mut().find(|(path, _)| *path == p.ref_.path) {
                if !e.1.contains(&p.ref_.id) {
                    e.1.push(p.ref_.id);
                }
            } else {
                at.push((p.ref_.path.clone(), vec![p.ref_.id]));
            }
        }
        let mut best: Option<(Vec<f64>, Vec<f64>)> = None;
        for e in &at {
            if best.as_ref().is_none_or(|b| e.1.len() > b.1.len()) {
                best = Some(e.clone());
            }
        }
        let Some((path, ids)) = best else { return };
        let _ = self.tools.escape();
        if path != self.tools.host.path {
            self.tools.host.path = path.clone();
            self.seen_path = path;
        }
        self.set_tool("select");
        self.tools.host.set_sel(ids.iter().map(|&id| Sel::new("i", id)).collect());
        let n = ids.len();
        let total: f64 = parts.len() as f64;
        let msg = if at.len() > 1 {
            mt("cutl.picked.some", &[("n", &n.to_string()), ("total", &ns(total))])
        } else {
            mt("cutl.picked", &[("n", &n.to_string())])
        };
        self.print(msg);
    }

    fn cutlist_text_lines(&self, rep: &CutReport) -> String {
        let u = self.tools.host.model.units.clone();
        let len = |v: f64| cc_m3d::units::format_length(v, &u);
        let unit = mt(if rep.imperial { "cutl.unit.bf" } else { "cutl.unit.m3" }, &[]);
        let sq = mt(if rep.imperial { "cutl.unit.sqft" } else { "cutl.unit.m2" }, &[]);
        let section = |lum: Option<&cc_m3d::cutlist::Lumber>, t: f64, w: f64| -> String {
            match lum {
                Some(l) => l.name.clone(),
                None => format!("{} x {}", len(t), len(w)),
            }
        };
        let mut lines: Vec<String> = Vec::new();
        for b in &rep.boards {
            lines.push(format!(
                "{} x {}  {}  {} {}",
                ns(b.count),
                section(b.lumber.as_ref(), b.size[0], b.size[1]),
                len(b.size[2]),
                volume_text(b.qty, rep.imperial),
                unit
            ));
        }
        for p in &rep.sheets {
            let sz: Vec<String> = p.size.iter().map(|v| len(*v)).collect();
            lines.push(format!("{} x {}  {} {}", ns(p.count), sz.join(" x "), area_text(p.area, rep.imperial), sq));
        }
        let mut totals: Vec<String> = Vec::new();
        if !rep.boards.is_empty() {
            totals.push(format!("{} {}", volume_text(rep.totals.volume, rep.imperial), unit));
        }
        if !rep.sheets.is_empty() {
            totals.push(format!("{} {}", area_text(rep.totals.area, rep.imperial), sq));
        }
        if let Some(c) = rep.totals.cost {
            totals.push(format!("{} {:.2}", mt("cutl.col.cost", &[]), c));
        }
        let room = 48usize;
        let shown: Vec<String> = if lines.len() > room {
            let mut v = lines.get(..room.saturating_sub(1)).unwrap_or(&lines).to_vec();
            v.push(mt("cutl.more", &[("n", &(lines.len().saturating_sub(room).saturating_add(1)).to_string())]));
            v
        } else {
            lines
        };
        let mut out = vec![mt("cutl.title", &[])];
        out.extend(shown);
        out.push(format!("{}: {}", mt("cutl.total", &[]), totals.join(", ")));
        out.join("\n").replace('×', "x").replace('µ', "u").replace('³', "3").replace('²', "2")
    }

    fn cutlist_place(&mut self) {
        let Some(d) = self.cut_list_dlg.clone() else { return };
        let (rep, _) = self.cutlist_now(&d);
        let words = self.cutlist_text_lines(&rep);
        let imp = is_imperial(&self.tools.host.model.units);
        let height = if imp { 1.5 * cc_m3d::cutlist::IN } else { 0.04 };
        self.print(mt("app.text3d.loading", &[]));
        let name = mt("cutl.title", &[]);
        let r =
            self.tools.host.model.change(&mt("cutl.undo.place", &[]), |m| cc_io_m3d::text3d::text_def(m, &words, height, 0.0, 0.14, &name));
        match r {
            Ok(def_id) => {
                self.cut_list_dlg = None;
                self.after_history();
                let hint = mt("cutl.where", &[]);
                let _ = self.tools.set("place", ToolArg::Place { def_id, align: true, hint: Some(hint.clone()) });
                self.vcb.clear();
                self.print(hint);
            }
            Err(e) => self.print(e.to_string()),
        }
    }

    /// The Cut list panel.
    pub fn cutlist_dialog_ui(&mut self, ctx: &egui::Context, act: &mut Option<String>) {
        let Some(mut d) = self.cut_list_dlg.clone() else { return };
        let u = self.tools.host.model.units.clone();
        let imp = is_imperial(&u);
        let (rep, parts) = self.cutlist_now(&d);
        let (_, bad) = self.cutlist_options(&d);
        let mut a: Option<String> = None;
        let len = |v: f64| cc_m3d::units::format_length(v, &u);
        let mat_name = |c: Option<&str>| color_label(&self.tools.host.model, c);
        crate::shell::Dialog::new(mt("cutl.title", &[]))
            .modeless()
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let key = if d.scope.is_some() { "cutl.scope.of_selection" } else { "cutl.scope.of_all" };
                    ui.label(egui::RichText::new(mt(key, &[("n", &ns(rep.totals.pieces))])).small());
                    if ui.selectable_label(d.scope.is_none(), mt("cutl.scope.all", &[])).clicked() {
                        a = Some("cutl-all".into());
                    }
                    if ui.selectable_label(d.scope.is_some(), mt("cutl.scope.selection", &[])).clicked() {
                        a = Some("cutl-selection".into());
                    }
                });
                if !bad.is_empty() {
                    ui.colored_label(egui::Color32::from_rgb(0xd0, 0x22, 0x3e), mt("cutl.bad", &[("what", &bad.join(", "))]));
                }
                egui::ScrollArea::both().max_height(300.0).show(ui, |ui| {
                    if rep.boards.is_empty() && rep.sheets.is_empty() {
                        ui.label(mt("cutl.none", &[]));
                    }
                    if !rep.boards.is_empty() {
                        ui.label(egui::RichText::new(mt("cutl.boards", &[])).strong());
                        let vol = mt(if imp { "cutl.col.bf" } else { "cutl.col.m3" }, &[]);
                        egui::Grid::new("mc-cutl-boards").striped(true).show(ui, |ui| {
                            for h in [mt("cutl.col.size", &[]), mt("cutl.col.count", &[]), mt("cutl.col.l", &[]), vol.clone()] {
                                ui.label(egui::RichText::new(h).strong());
                            }
                            ui.end_row();
                            for (i, b) in rep.boards.iter().enumerate() {
                                let size = match &b.lumber {
                                    Some(l) => l.name.clone(),
                                    None => format!("{} × {}", len(b.size[0]), len(b.size[1])),
                                };
                                let bits = [Some(b.name.clone()), b.material.as_deref().map(|m| mat_name(Some(m)))]
                                    .into_iter()
                                    .flatten()
                                    .filter(|s| !s.is_empty())
                                    .collect::<Vec<_>>();
                                let label = if bits.is_empty() { size } else { format!("{size}\n{}", bits.join(" · ")) };
                                if ui.selectable_label(false, label).clicked() {
                                    a = Some(format!("cutl-pick:board:{i}"));
                                }
                                ui.label(ns(b.count));
                                ui.label(len(b.size[2]));
                                ui.label(volume_text(b.qty, imp));
                                ui.end_row();
                            }
                        });
                        let note = if !imp {
                            "cutl.note.m3"
                        } else if rep.boards.iter().any(|b| b.basis == "nominal") {
                            "cutl.note.nominal"
                        } else {
                            "cutl.note.measured"
                        };
                        ui.label(egui::RichText::new(mt(note, &[])).small());
                    }
                    if !rep.sheets.is_empty() {
                        ui.label(egui::RichText::new(mt("cutl.sheets", &[])).strong());
                        let area = mt(if imp { "cutl.col.sqft" } else { "cutl.col.m2" }, &[]);
                        egui::Grid::new("mc-cutl-sheets").striped(true).show(ui, |ui| {
                            for h in [mt("cutl.col.size", &[]), mt("cutl.col.count", &[]), area.clone()] {
                                ui.label(egui::RichText::new(h).strong());
                            }
                            ui.end_row();
                            for (i, p) in rep.sheets.iter().enumerate() {
                                let sz: Vec<String> = p.size.iter().map(|v| len(*v)).collect();
                                let bits = [Some(p.name.clone()), p.material.as_deref().map(|m| mat_name(Some(m)))]
                                    .into_iter()
                                    .flatten()
                                    .filter(|s| !s.is_empty())
                                    .collect::<Vec<_>>();
                                let label =
                                    if bits.is_empty() { sz.join(" × ") } else { format!("{}\n{}", sz.join(" × "), bits.join(" · ")) };
                                if ui.selectable_label(false, label).clicked() {
                                    a = Some(format!("cutl-pick:sheet:{i}"));
                                }
                                ui.label(ns(p.count));
                                ui.label(area_text(p.area, imp));
                                ui.end_row();
                            }
                        });
                    }
                    if !rep.sticks.is_empty() || !rep.over.is_empty() || !rep.buy.is_empty() {
                        ui.label(egui::RichText::new(mt("cutl.buy", &[])).strong());
                        for s in &rep.sticks {
                            let size = match &s.lumber {
                                Some(l) => l.name.clone(),
                                None => format!("{} × {}", len(s.t), len(s.w)),
                            };
                            let mut line = mt("cutl.buy.stick", &[("n", &ns(s.count)), ("size", &size), ("len", &len(s.stock))]);
                            if let Some(m) = &s.material {
                                line.push_str(&format!(" · {}", mat_name(Some(m))));
                            }
                            ui.label(format!("• {line}"));
                        }
                        for s in &rep.over {
                            let size = match &s.lumber {
                                Some(l) => l.name.clone(),
                                None => format!("{} × {}", len(s.t), len(s.w)),
                            };
                            ui.label(format!("• {size}: {}", mt("cutl.over", &[("len", &len(s.length))])));
                        }
                        for b in &rep.buy {
                            let mut line = mt("cutl.buy.sheet", &[("n", &ns(b.count)), ("t", &len(b.t))]);
                            if let Some(m) = &b.material {
                                line.push_str(&format!(" · {}", mat_name(Some(m))));
                            }
                            if b.too_big > 0.0 {
                                line.push_str(&format!(" · {}", mt("cutl.toobig", &[("n", &ns(b.too_big))])));
                            }
                            ui.label(format!("• {line}"));
                        }
                    }
                    if rep.totals.pieces > 0.0 {
                        ui.label(egui::RichText::new(mt("cutl.totals", &[])).strong());
                        let vol = mt(if imp { "cutl.col.bf" } else { "cutl.col.m3" }, &[]);
                        let area = mt(if imp { "cutl.col.sqft" } else { "cutl.col.m2" }, &[]);
                        egui::Grid::new("mc-cutl-totals").striped(true).show(ui, |ui| {
                            for h in [
                                mt("cutl.col.material", &[]),
                                mt("cutl.col.count", &[]),
                                vol.clone(),
                                mt("cutl.col.waste", &[("n", &ns(rep.waste))]),
                                area.clone(),
                                mt("cutl.col.cost", &[]),
                            ] {
                                ui.label(egui::RichText::new(h).strong());
                            }
                            ui.end_row();
                            let money = |v: Option<f64>| v.map_or_else(|| "–".to_string(), |x| format!("{x:.2}"));
                            let row = |ui: &mut egui::Ui, name: String, m: &cc_m3d::cutlist::Totals| {
                                ui.label(name);
                                ui.label(ns(m.pieces));
                                ui.label(volume_text(m.volume, imp));
                                ui.label(volume_text(m.volume_waste, imp));
                                ui.label(area_text(m.area, imp));
                                ui.label(money(m.cost));
                                ui.end_row();
                            };
                            if rep.materials.len() > 1 || rep.materials.first().is_some_and(|m| m.material.is_some()) {
                                for m in &rep.materials {
                                    row(ui, mat_name(m.material.as_deref()), &m.totals);
                                }
                            }
                            row(ui, mt("cutl.total", &[]), &rep.totals);
                        });
                        if rep.totals.cost.is_some() && rep.totals.unpriced {
                            ui.label(egui::RichText::new(mt("cutl.unpriced", &[])).small());
                        }
                    }
                    if parts.loose > 0 {
                        ui.label(egui::RichText::new(mt("cutl.loose", &[("n", &parts.loose.to_string())])).small());
                    }
                    if parts.flat + parts.empty > 0 {
                        ui.label(egui::RichText::new(mt("cutl.left_out", &[("n", &(parts.flat + parts.empty).to_string())])).small());
                    }
                    if parts.cut {
                        ui.label(egui::RichText::new(mt("cutl.too_many", &[])).small());
                    }
                });
                ui.separator();
                ui.label(egui::RichText::new(mt("cutl.settings", &[])).strong());
                egui::Grid::new("mc-cutl-settings").num_columns(2).show(ui, |ui| {
                    ui.label(mt("cutl.inside", &[]));
                    ui.add(crate::shell::field(&mut d.inside).desired_width(80.0));
                    ui.end_row();
                    ui.label("");
                    ui.checkbox(&mut d.names, mt("cutl.names", &[]));
                    ui.end_row();
                    ui.label(mt("cutl.sheetmax", &[]));
                    ui.add(crate::shell::field(&mut d.sheet_max).desired_width(120.0));
                    ui.end_row();
                    ui.label(mt("cutl.sheetsize", &[]));
                    ui.add(crate::shell::field(&mut d.sheet).desired_width(160.0));
                    ui.end_row();
                    ui.label(mt("cutl.stock", &[]));
                    ui.add(crate::shell::field(&mut d.stock).desired_width(240.0));
                    ui.end_row();
                    ui.label(mt("cutl.waste", &[]));
                    ui.add(crate::shell::field(&mut d.waste).desired_width(80.0));
                    ui.end_row();
                    ui.label(mt(if imp { "cutl.price.bf" } else { "cutl.price.m3" }, &[]));
                    ui.add(crate::shell::field(&mut d.price).desired_width(80.0));
                    ui.end_row();
                    ui.label(mt("cutl.price.sheet", &[]));
                    ui.add(crate::shell::field(&mut d.price_sheet).desired_width(80.0));
                    ui.end_row();
                });
                ui.label(egui::RichText::new(mt("cutl.saved", &[])).small());
                ui.label(egui::RichText::new(mt("cutl.limits", &[])).small());
                let any = rep.totals.pieces > 0.0;
                crate::shell::foot(ui, |ui| {
                    if ui.add_enabled(any, crate::shell::Btn::new(mt("cutl.copy", &[]))).clicked() {
                        let tr = |k: &str, v: &[(&str, &str)]| mt(k, v);
                        let tsv = cut_csv(&rep, &len, &tr, &mat_name, '\t');
                        ui.ctx().copy_text(tsv);
                        a = Some("cutl-copied".into());
                    }
                    if ui.add_enabled(any, crate::shell::Btn::new(mt("cutl.place", &[]))).clicked() {
                        a = Some("cutl-place".into());
                    }
                    if ui.add_enabled(any, crate::shell::Btn::primary(mt("cutl.csv", &[]))).clicked() {
                        a = Some("cutl-csv".into());
                    }
                    if ui.add(crate::shell::Btn::new(mt("cutl.close", &[]))).clicked() {
                        a = Some("cutl-close".into());
                    }
                });
            });
        self.cut_list_dlg = Some(d);
        if a.is_some() {
            *act = a;
        }
        let _ = Value::Null;
    }
}

#[cfg(test)]
mod tests {
    use crate::mcedit::testkit::groups;

    #[test]
    fn cut_list_panel_opens_and_saves_csv() {
        let mut v = groups(&[0.0, 0.5]);
        v.act("units:m").unwrap();
        v.act("select-all").unwrap();
        v.act("cut-list").unwrap();
        let d = v.cut_list_dlg.clone().unwrap();
        assert!(d.scope.is_some(), "opened with a selection: scoped to it");
        let (rep, _) = v.cutlist_now(&d);
        assert!(rep.totals.pieces >= 2.0);
        v.act("cutl-all").unwrap();
        assert!(v.cut_list_dlg.as_ref().is_some_and(|d| d.scope.is_none()));
        v.act("cutl-csv").unwrap();
        assert!(v.pending_save.as_ref().is_some_and(|(n, b)| n.ends_with("-cut-list.csv") && b.starts_with(&[0xEF, 0xBB, 0xBF])));
        v.act("cutl-close").unwrap();
        assert!(v.cut_list_dlg.is_none());
    }
}
