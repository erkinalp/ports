//! TakeoffCraft's "Count from the drawing" dialog (`cadcount-ui.js`): counts the open DWG / DXF drawing by block, by
//! layer + entity type or by text over the retained CAD set (`PdfFile::cad`), plans the marks on the sheets, and adds
//! them to a count item in one undo step (`Takeoff::add_counted`). The counting state is `cc_takeoff::cad_ui`.

use egui::RichText;
use serde_json::Value;

use cc_takeoff::cad_ui::{CountDialog, LIST_MAX};
use cc_takeoff::i18n::{F, t, tf};
use cc_takeoff::jv;

use crate::pdfview::PdfView;

fn arr_of<'a>(v: Option<&'a Value>) -> &'a [Value] {
    jv::arr(v).map(Vec::as_slice).unwrap_or(&[])
}

/// The CAD dialog's UI state: the count dialog and the cached catalog / count / plan (recomputed when the state changes).
pub struct CadUi {
    pub open: bool,
    pub msg: String,
    pub count: CountDialog,
    cat_key: String,
    cat: Option<Value>,
    hidden: Vec<Value>,
    sig: String,
    res: Option<Value>,
    plan: Value,
    name: String,
}

impl Default for CadUi {
    fn default() -> Self {
        CadUi {
            open: false,
            msg: String::new(),
            count: CountDialog::new(),
            cat_key: String::new(),
            cat: None,
            hidden: Vec::new(),
            sig: String::new(),
            res: None,
            plan: Value::Null,
            name: String::new(),
        }
    }
}

impl CadUi {
    /// Forget the cached catalog/count/plan (the drawing's layers changed).
    pub fn invalidate(&mut self) {
        self.cat_key.clear();
        self.sig.clear();
    }

    /// Recompute the cached catalog, hidden layers, count, plan and default name when the dialog's state changed.
    fn refresh(&mut self, set: &Value, tk_state: &Value, page: usize) {
        let key = format!("{}:{page}", self.count.scope);
        if self.cat_key != key {
            self.cat_key = key;
            self.cat = Some(self.count.catalog(set, page));
            self.hidden = self.count.hidden_layers(set, page);
        }
        let sig = jv::stringify(&serde_json::json!({
            "tab": self.count.tab, "scope": self.count.scope, "block": self.count.block, "variant": self.count.variant,
            "nested": self.count.nested, "layer": self.count.layer, "hidden": self.count.hidden,
            "shape_layer": self.count.shape_layer, "shape_type": self.count.shape_type, "inside": self.count.inside,
            "text": self.count.text, "mode": self.count.mode, "attr": self.count.attr, "target": self.count.target,
            "marks": jv::arr(tk_state.get("marks")).map_or(0, Vec::len), "page": page, "hash": set.get("hash"),
        }));
        if self.sig == sig {
            return;
        }
        self.sig = sig;
        self.res = self.count.count(set, page);
        self.plan = match &self.res {
            Some(r) => {
                let found = jv::arr(r.get("found")).map(Vec::as_slice).unwrap_or(&[]);
                let existing: Vec<Value> =
                    if self.count.target.is_empty() { Vec::new() } else { CountDialog::marks_of(tk_state, &self.count.target) };
                self.count.plan(set, page, found, &existing)
            }
            None => Value::Null,
        };
        self.name = self.count.name_for(set, page);
    }
}

impl PdfView {
    /// The layer panel's choice on the open drawing: set (`Some(on)`) or clear (`None`) the layer's override, redraw
    /// its sheets with `cad_sheets_pdf` and keep the file's takeoff sheet keys (its hash).
    pub fn set_cad_layer(&mut self, name: &str, on: Option<bool>) -> Result<(), String> {
        let Some(set) = self.cur.cad.clone() else { return Err(t("cad.count.needs")) };
        let set2 = cc_takeoff::cad_ui::set_layer_override(&set, name, on);
        let n = set2.get("cad").and_then(|c| c.get("sheets")).and_then(Value::as_array).map_or(0, Vec::len);
        let indexes: Vec<usize> = (0..n).collect();
        let made = cc_io_takeoff::cadpdf::cad_sheets_pdf(&set2, &indexes);
        let doc = cc_io_takeoff::pdfread::open(&made.bytes)?;
        let pages = cc_io_takeoff::pdfread::pages(&doc);
        if pages.len() != self.cur.pages.len() {
            return Err("takeoff.cad: the drawing's sheets changed".into());
        }
        let keep = self.cur.doc.hash.clone();
        self.cur.doc = doc;
        self.cur.doc.hash = keep;
        self.cur.pages = pages;
        self.cur.bytes = std::sync::Arc::new(made.bytes);
        self.cur.cad = Some(set2);
        self.tex = None;
        self.takeoff.cad.invalidate();
        Ok(())
    }

    /// The drawing's layers panel (`layers-ui.js`): the layers of the open DWG / DXF, on and off, the file's own
    /// choice respected; a layer whose panel choice equals the file's state carries no override.
    pub fn takeoff_cad_layers(&mut self, ui: &mut egui::Ui, tok: &crate::theme::Tokens) {
        let Some(set) = self.cur.cad.clone() else { return };
        let page = self.page;
        let names = cc_takeoff::cad_ui::layer_names(&set, page);
        let counts = cc_takeoff::cad_ui::layer_counts(&set, page);
        let mut changes: Vec<(String, Option<bool>)> = Vec::new();
        egui::CollapsingHeader::new(RichText::new(t("cad.layers")).strong().family(crate::theme::bold_family()))
            .id_salt("tk_cad_layers")
            .default_open(false)
            .show(ui, |ui| {
                ui.label(RichText::new(t("cad.layers.title")).small().color(tok.text_dim));
                ui.horizontal(|ui| {
                    if ui.small_button(t("cad.layers.showall")).clicked() {
                        for n in &names {
                            if !cc_takeoff::cadset::layer_shown(&set, n) {
                                changes.push((n.clone(), Some(true)));
                            }
                        }
                    }
                    let any = names.iter().any(|n| cc_takeoff::cad_ui::has_override(&set, n));
                    if ui.add_enabled(any, egui::Button::new(t("cad.layers.reset"))).clicked() {
                        for n in &names {
                            if cc_takeoff::cad_ui::has_override(&set, n) {
                                changes.push((n.clone(), None));
                            }
                        }
                    }
                });
                ui.label(RichText::new(t("cad.layers.note")).small().color(tok.text_dim));
                egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                    for n in &names {
                        let shown = cc_takeoff::cadset::layer_shown(&set, n);
                        let cnt = counts
                            .iter()
                            .find(|x| jv::str(x.get("name")) == Some(n.as_str()))
                            .map(|x| jv::num(x.get("count")).unwrap_or(0.0))
                            .unwrap_or(0.0);
                        let state = cc_takeoff::cad_ui::file_state(&set, n);
                        let mut words: Vec<String> = Vec::new();
                        if state == "frozen" {
                            words.push(t("cad.layers.frozen"));
                        } else if state == "off" {
                            words.push(t("cad.layers.off"));
                        }
                        if cc_takeoff::cad_ui::has_override(&set, n) {
                            words.push(t("cad.layers.here"));
                        }
                        let mut label = n.clone();
                        if cnt > 0.0 {
                            label.push_str(&format!("  ·  {}", cc_takeoff::i18n::tn("cad.layers.n", cnt)));
                        }
                        if !words.is_empty() {
                            label.push_str(&format!("  ({})", words.join(", ")));
                        }
                        let mut c = shown;
                        if ui.checkbox(&mut c, label).changed() {
                            let hidden = cc_takeoff::cad_ui::file_hidden(&set, n);
                            let on = if c == !hidden { None } else { Some(c) };
                            changes.push((n.clone(), on));
                        }
                    }
                });
            });
        for (n, on) in changes {
            if let Err(e) = self.set_cad_layer(&n, on) {
                self.takeoff.message = e;
                break;
            }
        }
    }

    /// The dialog, called from the Takeoff panel each frame; closed at once when the open file is not a drawing.
    pub fn takeoff_cad_dialog(&mut self, ctx: &egui::Context, tok: &crate::theme::Tokens) {
        if !self.takeoff.cad.open {
            return;
        }
        let Some(set) = self.cur.cad.clone() else {
            self.takeoff.cad.open = false;
            self.takeoff.message = t("cad.count.needs");
            return;
        };
        let page = self.page;
        let file = jv::str(set.get("name")).unwrap_or("").to_string();
        let sheet_name = set
            .get("cad")
            .and_then(|c| c.get("sheets"))
            .and_then(Value::as_array)
            .and_then(|a| a.get(page))
            .map(|s| {
                let name = jv::str(s.get("name")).unwrap_or("");
                if name.is_empty() {
                    jv::str(s.get("info").and_then(|i| i.get("label"))).unwrap_or("Model").to_string()
                } else {
                    name.to_string()
                }
            })
            .unwrap_or_default();
        self.takeoff.cad.refresh(&set, &self.takeoff.tk.state, page);
        let mut d = self.takeoff.cad.count.clone();
        let cat = self.takeoff.cad.cat.clone().unwrap_or(Value::Null);
        let hidden = self.takeoff.cad.hidden.clone();
        let res = self.takeoff.cad.res.clone();
        let plan = self.takeoff.cad.plan.clone();
        let name_for = self.takeoff.cad.name.clone();
        let targets: Vec<(String, String, f64)> = self
            .takeoff
            .tk
            .items()
            .iter()
            .filter(|i| jv::str(i.get("type")) == Some("count"))
            .map(|i| {
                let id = jv::str(i.get("id")).unwrap_or("").to_string();
                let name = jv::str(i.get("name")).unwrap_or("").to_string();
                let n = CountDialog::marks_of(&self.takeoff.tk.state, &id).len() as f64;
                (id, name, n)
            })
            .collect();
        let mut open = true;
        let mut add = false;
        crate::shell::Dialog::new(tf("cad.count.title", &[("file", F::S(file))])).collapsible(false).show(ctx, |ui| {
            ui.set_max_width(720.0);
            // what to count: the sheet or the whole drawing
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut d.scope, "sheet".into(), tf("cad.count.scope.sheet", &[("sheet", F::S(sheet_name.clone()))]));
                ui.selectable_value(&mut d.scope, "drawing".into(), t("cad.count.scope.drawing"));
            });
            ui.horizontal(|ui| {
                for (k, key) in [("block", "cad.count.tab.block"), ("shape", "cad.count.tab.shape"), ("text", "cad.count.tab.text")] {
                    if ui.selectable_label(d.tab == k, t(key)).clicked() {
                        d.tab = k.to_string();
                        d.new_name.clear();
                    }
                }
            });
            match d.tab.as_str() {
                "block" => {
                    ui.add(crate::shell::field(&mut d.q).hint_text(t("cad.count.search")));
                    let q = d.q.trim().to_lowercase();
                    let blocks: Vec<Value> = arr_of(cat.get("blocks"))
                        .iter()
                        .filter(|b| q.is_empty() || jv::to_string(b.get("name")).to_lowercase().contains(&q))
                        .take(LIST_MAX)
                        .cloned()
                        .collect();
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        for b in &blocks {
                            let key = jv::str(b.get("key")).unwrap_or("").to_string();
                            let name = jv::str(b.get("name")).unwrap_or("");
                            let n = jv::num(b.get("count")).unwrap_or(0.0);
                            let on = d.block.as_deref() == Some(key.as_str());
                            if ui.selectable_label(on, format!("{name}   {n}")).clicked() {
                                d.block = Some(key);
                                d.variant = None;
                                d.layer.clear();
                                d.new_name.clear();
                            }
                        }
                    });
                    let cur = arr_of(cat.get("blocks")).iter().find(|b| jv::str(b.get("key")) == d.block.as_deref()).cloned();
                    if let Some(cur) = &cur {
                        let variants: Vec<Value> = arr_of(cur.get("variants")).to_vec();
                        if !variants.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                if ui.selectable_label(d.variant.is_none(), t("cad.count.variant.all")).clicked() {
                                    d.variant = None;
                                }
                                for v in &variants {
                                    let state = jv::str(v.get("state")).unwrap_or("").to_string();
                                    let label = if state.is_empty() { t("cad.count.variant.unknown") } else { state.clone() };
                                    if ui.selectable_label(d.variant.as_deref() == Some(state.as_str()), label).clicked() {
                                        d.variant = Some(state);
                                    }
                                }
                            });
                        }
                        let layers: Vec<Value> = arr_of(cur.get("layers")).to_vec();
                        if layers.len() > 1 {
                            ui.horizontal(|ui| {
                                ui.label(t("cad.count.layer"));
                                egui::ComboBox::from_id_salt("tk_cad_cnt_layer")
                                    .selected_text(if d.layer.is_empty() { t("cad.count.layer.all") } else { d.layer.clone() })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut d.layer, String::new(), t("cad.count.layer.all"));
                                        for l in &layers {
                                            let name = jv::str(l.get("name")).unwrap_or("").to_string();
                                            let n = jv::num(l.get("count")).unwrap_or(0.0);
                                            ui.selectable_value(&mut d.layer, name.clone(), format!("{name} ({n})"));
                                        }
                                    });
                            });
                        }
                        ui.checkbox(&mut d.nested, t("cad.count.nested.on"));
                    }
                }
                "shape" => {
                    let shapes: Vec<Value> = arr_of(cat.get("shapes")).to_vec();
                    let mut layers: Vec<String> = Vec::new();
                    let mut types: Vec<String> = Vec::new();
                    for s in &shapes {
                        let l = jv::str(s.get("layer")).unwrap_or("").to_string();
                        let ty = jv::str(s.get("type")).unwrap_or("").to_string();
                        if !layers.contains(&l) {
                            layers.push(l);
                        }
                        if (d.shape_layer.is_empty() || jv::str(s.get("layer")) == Some(d.shape_layer.as_str())) && !types.contains(&ty) {
                            types.push(ty);
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.label(t("cad.count.layer"));
                        egui::ComboBox::from_id_salt("tk_cad_cnt_slayer")
                            .selected_text(if d.shape_layer.is_empty() { t("cad.count.layer.all") } else { d.shape_layer.clone() })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut d.shape_layer, String::new(), t("cad.count.layer.all"));
                                for l in &layers {
                                    ui.selectable_value(&mut d.shape_layer, l.clone(), l.clone());
                                }
                            });
                        ui.label(t("cad.count.type"));
                        egui::ComboBox::from_id_salt("tk_cad_cnt_stype")
                            .selected_text(if d.shape_type.is_empty() { t("cad.count.type.all") } else { d.shape_type.clone() })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut d.shape_type, String::new(), t("cad.count.type.all"));
                                for ty in &types {
                                    ui.selectable_value(&mut d.shape_type, ty.clone(), ty.clone());
                                }
                            });
                    });
                    ui.checkbox(&mut d.inside, t("cad.count.inside"));
                }
                _ => {
                    ui.horizontal(|ui| {
                        ui.label(t("cad.count.text"));
                        ui.add(crate::shell::field(&mut d.text).hint_text(t("cad.count.text")));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(t("cad.count.mode"));
                        egui::ComboBox::from_id_salt("tk_cad_cnt_mode").selected_text(t(&format!("cad.count.mode.{}", d.mode))).show_ui(
                            ui,
                            |ui| {
                                for m in ["exact", "contains", "word"] {
                                    ui.selectable_value(&mut d.mode, m.to_string(), t(&format!("cad.count.mode.{m}")));
                                }
                            },
                        );
                        let mut tags: Vec<String> = Vec::new();
                        for a in arr_of(cat.get("attributes")) {
                            let tag = jv::str(a.get("tag")).unwrap_or("").to_string();
                            if !tag.is_empty() && !tags.contains(&tag) {
                                tags.push(tag);
                            }
                        }
                        if !tags.is_empty() {
                            ui.label(t("cad.count.attr"));
                            egui::ComboBox::from_id_salt("tk_cad_cnt_attr")
                                .selected_text(if d.attr.is_empty() { t("cad.count.attr.any") } else { d.attr.clone() })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut d.attr, String::new(), t("cad.count.attr.any"));
                                    for tag in &tags {
                                        ui.selectable_value(&mut d.attr, tag.clone(), tag.clone());
                                    }
                                });
                        }
                    });
                    let common: Vec<Value> = arr_of(cat.get("texts")).iter().take(12).cloned().collect();
                    if !common.is_empty() {
                        ui.label(RichText::new(t("cad.count.common")).small().color(tok.text_dim));
                        ui.horizontal_wrapped(|ui| {
                            for x in &common {
                                let text = jv::str(x.get("text")).unwrap_or("").to_string();
                                let n = jv::num(x.get("count")).unwrap_or(0.0);
                                if ui.small_button(format!("{text} ({n})")).clicked() {
                                    d.text = text;
                                    d.mode = "exact".into();
                                    d.new_name.clear();
                                }
                            }
                        });
                    }
                }
            }
            // hidden layers and the drawing's notes
            let hn: f64 = hidden.iter().map(|l| jv::num(l.get("count")).unwrap_or(0.0)).sum();
            if hn > 0.0 {
                let list: Vec<String> = hidden.iter().take(4).map(|l| jv::str(l.get("name")).unwrap_or("").to_string()).collect();
                ui.checkbox(&mut d.hidden, tf("cad.count.hidden", &[("n", F::N(hn)), ("layers", F::S(list.join(", ")))]));
            }
            if res.is_some() {
                let found_n = jv::num(res.as_ref().and_then(|r| r.get("total"))).unwrap_or(0.0);
                let add_n = jv::arr(plan.get("list")).map_or(0, Vec::len) as f64;
                let already = jv::num(plan.get("already")).unwrap_or(0.0);
                let mut line = tf("cad.count.found", &[("n", F::N(found_n)), ("add", F::N(add_n))]);
                if already > 0.0 {
                    line.push(' ');
                    line.push_str(&tf("cad.count.already", &[("n", F::N(already))]));
                }
                if let Some(stacked) = jv::num(plan.get("stacked")).filter(|s| *s > 0.0) {
                    line.push(' ');
                    line.push_str(&tf("cad.count.stacked", &[("n", F::N(stacked))]));
                }
                ui.label(RichText::new(line).strong());
            } else {
                ui.label(RichText::new(t("cad.count.pick")).color(tok.text_dim));
            }
            // the target count item
            ui.horizontal_wrapped(|ui| {
                ui.label(t("cad.count.target"));
                let shown = targets
                    .iter()
                    .find(|(id, _, _)| d.target == *id)
                    .map(|(_, name, n)| format!("{name} ({} marks)", jv::to_string(Some(&serde_json::json!(n)))))
                    .unwrap_or_else(|| t("cad.count.target.new"));
                egui::ComboBox::from_id_salt("tk_cad_cnt_target").selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut d.target, String::new(), t("cad.count.target.new"));
                    for (id, name, n) in &targets {
                        ui.selectable_value(&mut d.target, id.clone(), format!("{name} ({n} marks)"));
                    }
                });
            });
            if d.target.is_empty() {
                let mut name = if d.new_name.is_empty() { name_for.clone() } else { d.new_name.clone() };
                ui.add(crate::shell::field(&mut name).hint_text(t("cad.count.newname")));
                if name != name_for {
                    d.new_name = name;
                }
            }
            if !self.takeoff.cad.msg.is_empty() {
                ui.label(RichText::new(&self.takeoff.cad.msg).small().color(tok.text_dim));
            }
            let add_n = jv::arr(plan.get("list")).map_or(0, Vec::len);
            crate::shell::foot(ui, |ui| {
                let label = if add_n > 0 { tf("cad.count.add", &[("n", F::N(add_n as f64))]) } else { t("cad.count.add.none") };
                if ui.add_enabled(add_n > 0, crate::shell::Btn::new(label)).clicked() {
                    add = true;
                }
                if ui.add(crate::shell::Btn::primary(t("btn.close"))).clicked() {
                    open = false;
                }
            });
        });
        self.takeoff.cad.count = d.clone();
        if add {
            let list: Vec<Value> = arr_of(plan.get("list")).to_vec();
            let what = if d.new_name.trim().is_empty() { name_for.clone() } else { d.new_name.trim().to_string() };
            let name: String = if d.target.is_empty() { what.chars().take(120).collect() } else { String::new() };
            if list.is_empty() {
                self.takeoff.cad.msg = t("cad.count.nothing");
            } else if d.target.is_empty() && name.trim().is_empty() {
                self.takeoff.cad.msg = t("cad.count.noname");
            } else {
                let create = if d.target.is_empty() { serde_json::json!({ "name": name }).as_object().cloned() } else { None };
                let label = tf("cad.count.undo", &[("n", F::N(list.len() as f64)), ("what", F::S(what))]);
                match self.takeoff.tk.add_counted(
                    if d.target.is_empty() { None } else { Some(d.target.as_str()) },
                    create.as_ref(),
                    &list,
                    &label,
                ) {
                    Ok(out) => {
                        let item_id = jv::str(out.get("item")).unwrap_or("").to_string();
                        let item_name =
                            self.takeoff.tk.item(&item_id).map(|it| jv::to_string(it.get("name"))).unwrap_or_else(|| name.clone());
                        let already = jv::num(plan.get("already")).unwrap_or(0.0);
                        self.takeoff.message =
                            tf("cad.count.done", &[("n", F::N(list.len() as f64)), ("item", F::S(item_name)), ("already", F::N(already))]);
                        self.takeoff.cad.msg = self.takeoff.message.clone();
                        if self.takeoff.item.is_none() {
                            self.takeoff.item = Some(item_id);
                        }
                        open = false;
                    }
                    Err(e) => self.takeoff.cad.msg = e,
                }
            }
        }
        self.takeoff.cad.open = open;
    }
}
