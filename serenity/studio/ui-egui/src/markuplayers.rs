//! MarkupCraft's Layers panel in the Sheets panel (`layers-ui.js` of 0.16.0; the layer colour model is 0.15 VX.9):
//! the folding row under Spaces, one row per layer (show/hide, lock/unlock, colour swatch, the name that makes it the
//! layer new markups go on, its markup count, rename) and the "No layer" row; the New layer button and the layer-name
//! dialog (`askLayerName`), the `layerSelect` helper the Properties panel uses, and the `markup.layers` command.
//!
//! `cc_markup::model` holds the layer view state: `LayerState { hidden, locked, color }`, `set_layer` / `drop_layer` /
//! `layer_names` / `layer_state` / `layer_color` (`LAYER_PALETTE`, `clean_layer_color`). The view state is not
//! undoable (as the JS says); renaming moves the markups that name the old layer in one undo step
//! (`undo.layer.rename`, `touch: false` so no modified date changes). The panel's state is `MarkupTools::cur_layer`
//! (the layer new markups go on) and `MarkupTools::layer_dlg` (the open name dialog).
//!
//! Commands (`markup.layers`): see [`LAYER_ACTIONS`].
//!
//! Spec gaps: the desktop port's Properties panel has no layer select for a multi-selection (the JS `multiProps`
//! row, props-ui.js FX.1338), only for one markup; the layer colour is shown and saved (`pdf-write.js` keeps it in
//! `/MarkupCraftLayers` and the panel uses it) but the layer-coloured selection handles (`handles-layer.js` /
//! `handlecolor.js`, 0.15 VX.9) are not ported (see docs/gaps.md, "Against 0.15.0"); the JS `<input type="color">`
//! is egui's `color_edit_button_srgb`; the JS dialog submits on Enter, here the OK button submits as in the other
//! egui dialogs.

use cc_markup::i18n::{Fill, t, t0};
use cc_markup::model::{Store, clean_layer_color_str, clean_layer_str};
use egui::RichText;

use crate::pdfview::PdfView;
use crate::theme::Tokens;

/// `markup.layers`' one-line description of its actions (the command's params doc mirrors this).
pub const LAYER_ACTIONS: &str =
    "new:NAME | rename:FROM|TO | current:NAME | hide:NAME | show:NAME | lock:NAME | unlock:NAME | color:NAME|#rrggbb";
/// `layerSelect`'s New layer… option value (`\u0001new`).
pub const LAYER_NEW: &str = "\u{1}new";

/// What a new layer's name is for when `askLayerName` closes with OK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerThen {
    /// the Layers panel's New layer: make it current
    Current,
    /// `layerSelect` in the Properties panel: put the selected markups on it
    SetSelection,
}

/// `askLayerName`: the layer name dialog (the Layers panel's New layer / rename, and layerSelect's New layer…).
#[derive(Debug, Clone)]
pub struct LayerDlg {
    /// Some(name) = rename that layer; None = a new layer
    pub rename: Option<String>,
    /// what a new layer's name is for (ignored while renaming)
    pub then: LayerThen,
    /// the name typed (`cleanLayerName` on OK)
    pub value: String,
    /// `layer.name.need` while the name is empty
    pub error: String,
}

impl LayerDlg {
    pub fn new(then: LayerThen) -> LayerDlg {
        LayerDlg { rename: None, then, value: String::new(), error: String::new() }
    }
    pub fn rename_layer(name: &str) -> LayerDlg {
        LayerDlg { rename: Some(name.to_string()), then: LayerThen::Current, value: name.to_string(), error: String::new() }
    }
}

/// `layerSelect(id, value, onPick)`: the layer select — No layer, every layer's name, New layer… — returning the
/// value chosen (`''` = No layer, [`LAYER_NEW`] = New layer…). Nothing when the same value is picked, as a select's
/// change event only fires when it changes.
pub fn layer_select(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    store: &Store,
    value: &str,
    shown: &str,
) -> (egui::Response, Option<String>) {
    let mut pick = None;
    let resp = egui::ComboBox::from_id_salt(id_salt)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            if ui.selectable_label(value.is_empty(), t0("layer.none")).clicked() && !value.is_empty() {
                pick = Some(String::new());
            }
            for n in store.layer_names() {
                if ui.selectable_label(value == n, &n).clicked() && value != n {
                    pick = Some(n);
                }
            }
            if ui.selectable_label(false, t0("layer.new_option")).clicked() {
                pick = Some(LAYER_NEW.to_string());
            }
        })
        .response;
    (resp, pick)
}

/// A row's 20 px icon button (`.mc-layer-btn`), hover fill and the icon painted by the ribbon.
fn layer_icon_button(ui: &mut egui::Ui, tok: &Tokens, icon: &str) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 2.0, tok.hover);
    }
    crate::ribbon::paint_icon(ui.painter(), r.shrink(3.0), icon, tok.text);
    resp
}

/// `#rrggbb` → its three channels (anything else reads as black; the store's colours are always well formed).
fn rgb_of(s: &str) -> [u8; 3] {
    let p = |i: usize| u8::from_str_radix(s.get(i..i.saturating_add(2)).unwrap_or(""), 16).unwrap_or(0);
    [p(1), p(3), p(5)]
}

/// `[r, g, b]` → `#rrggbb` lowercased.
fn hex_of(rgb: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// One action the layer rows ask for; applied after the rows are drawn (the widget closures borrow the store).
enum LayerAct {
    Eye(String),
    Lock(String),
    Color(String, String),
    Current(String),
    Rename(String),
    New,
}

impl PdfView {
    /// The Layers fold row of the Sheets panel (`layers-ui.js` `renderLayers`): its summary carries the current layer.
    pub fn layers_panel(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        let cur = self.tools.cur_layer.clone();
        let note = if cur.is_empty() { String::new() } else { t("layer.current", &[("name", Fill::S(cur))]) };
        crate::shell::fold_row_note(ui, tok, "mc-layers", "layers", &t0("layer.h"), &note, &t0("layer.h.title"), None, |ui| {
            self.render_layers(ui, tok);
        });
    }

    /// `renderLayers`: the "No layer" row, then each layer in name order, then the New layer button.
    fn render_layers(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        let names = self.store.layer_names();
        let cur = self.tools.cur_layer.clone();
        let mut count = std::collections::HashMap::<String, usize>::new();
        for m in self.store.all() {
            *count.entry(m.layer.clone()).or_default() += 1;
        }
        let n_of = |k: &str| count.get(k).copied().unwrap_or(0);
        let mut acts: Vec<LayerAct> = Vec::new();
        ui.horizontal(|ui| {
            // the pad where a layer row has its eye, lock and colour controls
            let gap = ui.spacing().item_spacing.x;
            ui.add_space(20.0 + gap + 20.0 + gap + 26.0 + gap);
            let tip = t0("layer.current.none");
            if ui.selectable_label(cur.is_empty(), RichText::new(t0("layer.none")).color(tok.text)).on_hover_text(tip).clicked() {
                acts.push(LayerAct::Current(String::new()));
            }
            ui.label(RichText::new(n_of("").to_string()).small().color(tok.text_dim));
        });
        for n in &names {
            let st = self.store.layer_state(n);
            ui.horizontal(|ui| {
                let eye = if st.hidden { "eye-slash" } else { "eye" };
                let eye_tip = t(if st.hidden { "layer.show" } else { "layer.hide" }, &[("name", Fill::S(n.clone()))]);
                if layer_icon_button(ui, tok, eye).on_hover_text(eye_tip).clicked() {
                    acts.push(LayerAct::Eye(n.clone()));
                }
                let lock = if st.locked { "lock" } else { "unlock" };
                let lock_tip = t(if st.locked { "layer.unlock" } else { "layer.lock" }, &[("name", Fill::S(n.clone()))]);
                if layer_icon_button(ui, tok, lock).on_hover_text(lock_tip).clicked() {
                    acts.push(LayerAct::Lock(n.clone()));
                }
                let mut rgb = rgb_of(&self.store.layer_color(n));
                let color_tip = t("layer.color", &[("name", Fill::S(n.clone()))]);
                if ui.color_edit_button_srgb(&mut rgb).on_hover_text(color_tip).changed() {
                    acts.push(LayerAct::Color(n.clone(), hex_of(rgb)));
                }
                let cur_tip = t("layer.current.title", &[("name", Fill::S(n.clone()))]);
                if ui.selectable_label(n == &cur, RichText::new(n).color(tok.text)).on_hover_text(cur_tip).clicked() {
                    acts.push(LayerAct::Current(n.clone()));
                }
                ui.label(RichText::new(n_of(n).to_string()).small().color(tok.text_dim));
                let more = t("layer.more", &[("name", Fill::S(n.clone()))]);
                if layer_icon_button(ui, tok, "pencil").on_hover_text(more).clicked() {
                    acts.push(LayerAct::Rename(n.clone()));
                }
            });
        }
        if ui.add(crate::shell::Btn::new(t0("layer.new"))).clicked() {
            acts.push(LayerAct::New);
        }
        for a in acts {
            match a {
                LayerAct::Eye(n) => self.layer_toggle_hidden(&n),
                LayerAct::Lock(n) => self.layer_toggle_locked(&n),
                LayerAct::Color(n, c) => self.layer_set_color(&n, &c),
                LayerAct::Current(n) => self.layer_current(&n),
                LayerAct::Rename(n) => self.tools.layer_dlg = Some(LayerDlg::rename_layer(&n)),
                LayerAct::New => self.tools.layer_dlg = Some(LayerDlg::new(LayerThen::Current)),
            }
        }
    }

    /// The layer name dialog (`askLayerName`), drawn over the sheet.
    pub fn layers_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tools.layer_dlg.take() else { return };
        let renaming = d.rename.is_some();
        let mut close = false;
        let mut ok = false;
        let title = if renaming { t0("layer.rename.title") } else { t0("layer.new.title") };
        crate::shell::Dialog::new(title).collapsible(false).resizable(false).show(ctx, |ui| {
            let l = ui.label(t0("layer.name"));
            ui.add(crate::shell::field(&mut d.value).char_limit(60)).labelled_by(l.id);
            if !d.error.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, &d.error);
            }
            crate::shell::foot(ui, |ui| {
                close = ui.add(crate::shell::Btn::new(t0("dlg.cancel"))).clicked();
                ok = ui.add(crate::shell::Btn::primary(if renaming { t0("layer.rename.ok") } else { t0("layer.new.ok") })).clicked();
            });
        });
        if close {
            self.tools.layer_dlg = None;
        } else if ok {
            if self.layer_dlg_submit(&mut d) {
                self.tools.layer_dlg = None;
            } else {
                self.tools.layer_dlg = Some(d);
            }
        } else {
            self.tools.layer_dlg = Some(d);
        }
    }

    /// `askLayerName`'s OK: the name is cleaned and must not be empty (`layer.name.need` keeps the dialog open), then
    /// the rename / New layer / layerSelect's set-selection runs. Returns whether the dialog closes.
    pub fn layer_dlg_submit(&mut self, d: &mut LayerDlg) -> bool {
        let nn = clean_layer_str(&d.value);
        if nn.is_empty() {
            d.error = t0("layer.name.need");
            return false;
        }
        if let Some(from) = d.rename.clone() {
            if nn != from {
                self.layer_rename(&from, &nn);
            }
            return true;
        }
        match d.then {
            LayerThen::Current => self.layer_new(&nn),
            LayerThen::SetSelection => {
                if let Err(e) = self.prop("layer", &nn) {
                    self.tools.message = e;
                }
            }
        }
        true
    }

    /// The eye button (`layerAct: eye`): hide or show the layer.
    pub fn layer_toggle_hidden(&mut self, name: &str) {
        let st = self.store.layer_state(name);
        self.layer_hide(name, !st.hidden);
    }

    /// Set a layer's hidden state; hiding takes off the selection what is no longer open (`store.open`).
    pub fn layer_hide(&mut self, name: &str, hidden: bool) {
        let was = self.store.layer_state(name).hidden;
        self.store.set_layer(name, Some(hidden), None, None);
        if !was && hidden {
            self.layer_keep_open();
        }
    }

    /// The lock button (`layerAct: lock`): lock or unlock the layer.
    pub fn layer_toggle_locked(&mut self, name: &str) {
        let st = self.store.layer_state(name);
        self.layer_lock(name, !st.locked);
    }

    /// Set a layer's locked state; locking takes off the selection what is no longer open (`store.open`).
    pub fn layer_lock(&mut self, name: &str, locked: bool) {
        let was = self.store.layer_state(name).locked;
        self.store.set_layer(name, None, Some(locked), None);
        if !was && locked {
            self.layer_keep_open();
        }
    }

    /// `ST.sel = [...ST.sel].filter((id) => store.open(store.get(id) || {}))`: an id the store does not know stays,
    /// as `open({})` is true.
    fn layer_keep_open(&mut self) {
        self.tools.sel.retain(|id| self.store.get(id).is_none_or(|m| self.store.open(m)));
    }

    /// `.mc-layer-color` onchange: the layer's own colour (`cleanLayerColor`; an invalid value changes nothing).
    pub fn layer_set_color(&mut self, name: &str, color: &str) {
        let c = clean_layer_color_str(color);
        if c.is_empty() {
            return;
        }
        self.store.set_layer(name, None, None, Some(&c));
    }

    /// `layerAct: current`: the layer new markups go on (`''` = none); a hidden layer being made current shows.
    pub fn layer_current(&mut self, name: &str) {
        let n = clean_layer_str(name);
        self.tools.cur_layer = n.clone();
        if !n.is_empty() && self.store.layer_state(&n).hidden {
            self.store.set_layer(&n, Some(false), None, None);
        }
        self.tools.message = if n.is_empty() { t0("layer.current.none") } else { t("layer.current", &[("name", Fill::S(n))]) };
    }

    /// `[data-act="layer-new"]`: a new layer made current.
    pub fn layer_new(&mut self, name: &str) {
        let n = clean_layer_str(name);
        if n.is_empty() {
            return;
        }
        self.store.set_layer(&n, None, None, None);
        self.tools.cur_layer = n.clone();
        self.tools.message = t("layer.current", &[("name", Fill::S(n))]);
    }

    /// `layerAct: rename`: the layer's state moves to the new name, its markups follow in one undo step
    /// (`touch: false`), the current layer follows it too, and the status line says how many markups moved.
    pub fn layer_rename(&mut self, from: &str, to: &str) {
        let from = clean_layer_str(from);
        let to = clean_layer_str(to);
        if to.is_empty() || to == from {
            return;
        }
        let st = self.store.layer_state(&from);
        let ids: Vec<String> = self.store.all().into_iter().filter(|m| m.layer == from).map(|m| m.id.clone()).collect();
        let color = Some(st.color.as_str()).filter(|c| !c.is_empty());
        self.store.set_layer(&to, Some(st.hidden), Some(st.locked), color);
        self.store.drop_layer(&from);
        if !ids.is_empty() {
            let mut patch = serde_json::Map::new();
            patch.insert("layer".into(), serde_json::Value::String(to.clone()));
            let label = t0("undo.layer.rename");
            if let Err(e) = self.store.change(&label, |tx| {
                for id in &ids {
                    tx.update(id, &patch, false);
                }
                Ok(())
            }) {
                self.tools.message = e.to_string();
            }
        }
        if self.tools.cur_layer == from {
            self.tools.cur_layer = to.clone();
        }
        #[allow(clippy::cast_precision_loss)]
        let n = ids.len() as f64;
        self.tools.message = t("layer.renamed", &[("from", Fill::S(from)), ("to", Fill::S(to)), ("n", Fill::N(n))]);
    }

    /// `markup.layers`: the actions in [`LAYER_ACTIONS`].
    pub fn layers_act(&mut self, name: &str) -> Result<(), String> {
        if let Some(n) = name.strip_prefix("new:") {
            self.layer_new(n);
        } else if let Some(n) = name.strip_prefix("current:") {
            self.layer_current(n);
        } else if let Some(n) = name.strip_prefix("hide:") {
            self.layer_hide(n, true);
        } else if let Some(n) = name.strip_prefix("show:") {
            self.layer_hide(n, false);
        } else if let Some(n) = name.strip_prefix("lock:") {
            self.layer_lock(n, true);
        } else if let Some(n) = name.strip_prefix("unlock:") {
            self.layer_lock(n, false);
        } else if let Some(rest) = name.strip_prefix("color:") {
            let (n, c) = rest.rsplit_once('|').ok_or("markup.layers: color:NAME|#rrggbb")?;
            if clean_layer_color_str(c).is_empty() {
                return Err(format!("markup.layers: color:NAME|#rrggbb (got {c})"));
            }
            self.layer_set_color(n, c);
        } else if let Some(rest) = name.strip_prefix("rename:") {
            let (from, to) = rest.split_once('|').ok_or("markup.layers: rename:FROM|TO")?;
            self.layer_rename(from, to);
        } else {
            return Err(format!("markup.layers: unknown action {name} ({LAYER_ACTIONS})"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn blank() -> Vec<u8> {
        cc_io_markup::pages::blank_pdf(Some(&json!({ "paper": "letter", "grid": "none", "pages": 1 })), "", 0.0)
    }

    fn fresh() -> PdfView {
        let mut v = PdfView::open("a.pdf", &blank()).unwrap();
        v.set_zoom(1.0);
        v.clock = Some(1_791_806_400_000.0);
        v
    }

    fn add(v: &mut PdfView, fields: Value) -> String {
        let f = fields.as_object().cloned().unwrap_or_default();
        v.store.change("add", |tx| Ok(tx.add_fields(&f)?.id)).unwrap_or_default()
    }

    #[test]
    fn layers_list_their_markups_and_choose_the_current_one() {
        let mut v = fresh();
        v.tools.author = "Sam".into();
        let a = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[10.0,10.0,50.0,40.0],"layer":"Site"}));
        let b = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[20.0,20.0,60.0,50.0],"layer":"Site"}));
        let _c = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[30.0,30.0,70.0,60.0]}));
        assert_eq!(v.store.layer_names(), vec!["Site"]);
        // a layer named only by markups is listed, with the palette colour for its place
        assert_eq!(v.store.layer_color("Site"), "#1e48c8");
        assert_eq!(v.store.layer_color(""), "");
        let count = |v: &PdfView, k: &str| v.store.all().iter().filter(|m| m.layer == k).count();
        assert!(count(&v, "Site") == 2 && count(&v, "") == 1, "the panel counts each layer's markups");
        // new markups go on the current layer; No layer clears it
        v.layer_new("Site");
        assert_eq!(v.tools.cur_layer, "Site");
        assert_eq!(v.tools.message, t("layer.current", &[("name", Fill::S("Site".into()))]));
        let key = v.sheet_key();
        v.tools.set_tool(&mut v.store, &key, "rect");
        v.gesture_down([100.0, 100.0], v.screen_of([100.0, 100.0]), false, false);
        v.gesture_up([160.0, 140.0], v.screen_of([160.0, 140.0]), false);
        let made = v.store.get(&v.tools.sel[0]).unwrap().clone();
        assert_eq!(made.layer, "Site", "a new markup takes the current layer");
        v.layer_current("");
        assert_eq!(v.tools.cur_layer, "");
        assert_eq!(v.tools.message, t0("layer.current.none"));
        v.gesture_down([200.0, 200.0], v.screen_of([200.0, 200.0]), false, false);
        v.gesture_up([260.0, 240.0], v.screen_of([260.0, 240.0]), false);
        let made = v.store.get(&v.tools.sel[0]).unwrap().clone();
        assert_eq!(made.layer, "", "No layer leaves a new markup on no layer");
        // a hidden layer made current shows
        v.layer_hide("Site", true);
        v.layer_current("Site");
        assert!(!v.store.layer_state("Site").hidden);
        assert_eq!(v.store.get(&a).unwrap().layer, "Site");
        assert_eq!(v.store.get(&b).unwrap().layer, "Site");
    }

    #[test]
    fn hiding_and_locking_drop_what_is_no_longer_open_from_the_selection() {
        let mut v = fresh();
        v.tools.author = "Sam".into();
        let a = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[10.0,10.0,50.0,40.0],"layer":"Arch"}));
        let b = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[20.0,20.0,60.0,50.0],"layer":"Mech"}));
        v.store.set_layer("Mech", None, None, None);
        v.tools.sel = vec![a.clone(), b.clone(), "missing".into()];
        // hiding Arch keeps the selection on Mech and the unknown id (open({}) is true), drops Arch
        v.layer_toggle_hidden("Arch");
        assert!(v.store.layer_state("Arch").hidden);
        assert_eq!(v.tools.sel, vec![b.clone(), "missing".into()]);
        // showing it changes no selection
        v.layer_toggle_hidden("Arch");
        assert!(!v.store.layer_state("Arch").hidden);
        assert_eq!(v.tools.sel, vec![b.clone(), "missing".into()]);
        // locking Mech drops Mech, leaves Arch
        v.tools.sel = vec![a.clone(), b.clone()];
        v.layer_toggle_locked("Mech");
        assert!(v.store.layer_state("Mech").locked);
        assert_eq!(v.tools.sel, vec![a.clone()]);
        // an already-locked layer's unlock keeps the selection
        v.tools.sel = vec![a.clone(), b.clone()];
        v.layer_toggle_locked("Mech");
        assert_eq!(v.tools.sel, vec![a.clone(), b.clone()]);
        // hiding a layer via the command filters too; hide/show/lock/unlock set the state
        v.layers_act("hide:Arch").unwrap();
        assert!(v.store.layer_state("Arch").hidden);
        assert_eq!(v.tools.sel, vec![b.clone()], "Arch's markup leaves the selection");
        v.layers_act("show:Arch").unwrap();
        v.layers_act("lock:Mech").unwrap();
        assert!(!v.store.layer_state("Arch").hidden && v.store.layer_state("Mech").locked);
        v.layers_act("unlock:Mech").unwrap();
        assert!(!v.store.layer_state("Mech").locked);
    }

    #[test]
    fn a_colour_is_cleaned_and_falls_back_to_the_palette() {
        let mut v = fresh();
        v.layers_act("new:Site").unwrap();
        assert_eq!(v.store.layer_color("Site"), "#1e48c8");
        v.layers_act("color:Site|#B3122E").unwrap();
        assert_eq!(v.store.layer_state("Site").color, "#b3122e");
        assert_eq!(v.store.layer_color("Site"), "#b3122e");
        // an invalid colour changes nothing (the JS skips setLayer when cleanLayerColor is '')
        v.layer_set_color("Site", "red");
        assert_eq!(v.store.layer_color("Site"), "#b3122e");
        let err = v.layers_act("color:Site|nope").unwrap_err();
        assert!(err.contains("color:NAME|#rrggbb"), "{err}");
        // setLayer's patch: no colour keeps the own one, '' removes it
        v.store.set_layer("Site", Some(false), None, None);
        assert_eq!(v.store.layer_color("Site"), "#b3122e");
        v.store.set_layer("Site", None, None, Some("#000000"));
        assert_eq!(v.store.layer_color("Site"), "#000000");
        v.store.set_layer("Site", None, None, Some(""));
        assert_eq!(v.store.layer_color("Site"), "#1e48c8");
        // a second layer takes the palette colour of its place in name order: Roof before Site
        v.layers_act("new:Roof").unwrap();
        assert_eq!(v.store.layer_color("Roof"), "#1e48c8");
        assert_eq!(v.store.layer_color("Site"), "#b3122e");
    }

    #[test]
    fn renaming_moves_the_state_and_the_markups_in_one_undo_step_without_touching_dates() {
        let mut v = fresh();
        v.tools.author = "Sam".into();
        let a = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[10.0,10.0,50.0,40.0],"layer":"Arch"}));
        let b = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[20.0,20.0,60.0,50.0],"layer":"Mech"}));
        let c = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[30.0,30.0,70.0,60.0]}));
        v.store.set_layer("Arch", Some(true), Some(true), Some("#b3122e"));
        v.tools.cur_layer = "Arch".into();
        let modified = v.store.get(&a).unwrap().modified.clone();
        v.layer_rename("Arch", "Architecture");
        assert!(v.store.layer_names() == vec!["Architecture", "Mech"], "{:?}", v.store.layer_names());
        assert!(!v.store.layer_names().contains(&"Arch".to_string()));
        let st = v.store.layer_state("Architecture");
        assert!(st.hidden && st.locked && st.color == "#b3122e", "the state moves: {st:?}");
        assert_eq!(v.store.get(&a).unwrap().layer, "Architecture");
        assert_eq!(v.store.get(&b).unwrap().layer, "Mech", "other layers' markups stay");
        assert_eq!(v.store.get(&c).unwrap().layer, "", "unlayered markups stay");
        assert_eq!(v.store.get(&a).unwrap().modified, modified, "touch: false keeps the modified date");
        assert_eq!(v.tools.cur_layer, "Architecture", "the current layer follows");
        assert_eq!(v.store.undo_stack.last().map(|s| s.label.as_str()), Some(t0("undo.layer.rename").as_str()));
        assert_eq!(
            v.tools.message,
            t("layer.renamed", &[("from", Fill::S("Arch".into())), ("to", Fill::S("Architecture".into())), ("n", Fill::N(1.0))])
        );
        // undo puts the markup back on the old name (the layer's view state is not undoable)
        v.store.undo();
        assert_eq!(v.store.get(&a).unwrap().layer, "Arch");
        v.store.redo();
        assert_eq!(v.store.get(&a).unwrap().layer, "Architecture");
        // the same name is a no-op; an empty one too
        let steps = v.store.undo_stack.len();
        v.layer_rename("Architecture", "Architecture");
        v.layer_rename("Architecture", "");
        assert_eq!(v.store.undo_stack.len(), steps);
        v.layer_rename("Architecture", "Architecture");
        // a layer with its own colour carries it over the target's (the JS patch spreads st)
        v.store.set_layer("Mech", None, None, Some("#17703a"));
        v.layer_rename("Architecture", "Mech");
        let st = v.store.layer_state("Mech");
        assert!(st.hidden && st.locked, "the renamed layer's hidden/locked take over");
        assert_eq!(st.color, "#b3122e", "and its own colour does too");
        assert_eq!(v.store.get(&a).unwrap().layer, "Mech");
        assert_eq!(v.tools.cur_layer, "Mech");
        // a layer named only by a markup has no own colour: the target keeps its own, hidden/locked come from the source
        let d = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[40.0,40.0,80.0,70.0],"layer":"Plain"}));
        v.layer_rename("Plain", "Mech");
        let st = v.store.layer_state("Mech");
        assert!(!st.hidden && !st.locked, "the source's state (the default) takes over");
        assert_eq!(st.color, "#b3122e", "the target keeps its own colour when the source has none");
        assert_eq!(v.store.get(&d).unwrap().layer, "Mech");
        // the command form
        v.layers_act("rename:Mech|Site").unwrap();
        assert!(v.store.layer_names() == vec!["Site"]);
        assert!(v.layers_act("rename:Site").is_err(), "needs FROM|TO");
        assert!(v.layers_act("bogus").is_err(), "unknown action");
    }

    #[test]
    fn the_name_dialog_checks_and_applies_the_name() {
        let mut v = fresh();
        // empty name: layer.name.need keeps the dialog open
        let mut d = LayerDlg::new(LayerThen::Current);
        assert!(!v.layer_dlg_submit(&mut d));
        assert_eq!(d.error, t0("layer.name.need"));
        assert!(v.store.layer_names().is_empty());
        // New layer: cleaned, made current, status
        d.value = "  Site \u{7} ".into();
        assert!(v.layer_dlg_submit(&mut d));
        assert!(v.store.layer_names() == vec!["Site"]);
        assert_eq!(v.tools.cur_layer, "Site");
        assert_eq!(v.tools.message, t("layer.current", &[("name", Fill::S("Site".into()))]));
        // rename: the typed name cleaned; the same name closes without a change
        let mut r = LayerDlg::rename_layer("Site");
        assert_eq!(r.rename.as_deref(), Some("Site"));
        assert_eq!(r.value, "Site");
        r.value = "Site".into();
        assert!(v.layer_dlg_submit(&mut r));
        assert!(v.store.layer_names() == vec!["Site"]);
        r.value = "Roof".into();
        assert!(v.layer_dlg_submit(&mut r));
        assert!(v.store.layer_names() == vec!["Roof"]);
        assert_eq!(v.tools.cur_layer, "Roof");
        // layerSelect's New layer…: the selected markup moves onto the named layer
        let id = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[10.0,10.0,50.0,40.0]}));
        v.tools.sel = vec![id.clone()];
        let mut s = LayerDlg::new(LayerThen::SetSelection);
        s.value = "Walls".into();
        assert!(v.layer_dlg_submit(&mut s));
        assert_eq!(v.store.get(&id).unwrap().layer, "Walls");
        assert!(v.store.layer_names().contains(&"Walls".to_string()));
        assert_eq!(v.store.undo_stack.last().map(|s| s.label.as_str()), Some(t0("undo.layer").as_str()));
        // with nothing selected the set-selection form only says so, and the dialog still closes
        v.tools.sel.clear();
        s.value = "Empty".into();
        assert!(v.layer_dlg_submit(&mut s));
        assert_eq!(v.tools.message, "markup.prop: select a markup first");
    }

    #[test]
    fn the_panel_select_and_dialog_draw_and_wire_into_the_sheets_panel() {
        let mut v = fresh();
        v.tools.author = "Sam".into();
        let _a = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[10.0,10.0,50.0,40.0],"layer":"Site"}));
        let _b = add(&mut v, json!({"sheet":"f1:0","type":"rect","rect":[20.0,20.0,60.0,50.0],"layer":"Arch"}));
        v.store.set_layer("Arch", Some(true), Some(true), Some("#b3122e"));
        v.tools.cur_layer = "Site".into();
        let tok = crate::theme::Tokens::preset(crate::theme::Preset::Light);
        let ctx = egui::Context::default();
        let draw = |v: &mut PdfView| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| v.sheets_and_spaces(ui, &tok));
                v.layers_dialog(ui.ctx());
            });
            out.textures_delta.clear();
        };
        draw(&mut v);
        // the dialog draws for a new layer and for a rename
        v.tools.layer_dlg = Some(LayerDlg::new(LayerThen::Current));
        draw(&mut v);
        v.tools.layer_dlg = Some(LayerDlg::rename_layer("Site"));
        draw(&mut v);
        // layerSelect draws its options for a value and the layer list; a layer of its own and no layer
        let ctx2 = egui::Context::default();
        for value in ["Site", "", "Arch"] {
            let shown = if value.is_empty() { t0("layer.none") } else { value.to_string() };
            let mut out = ctx2.run_ui(egui::RawInput::default(), |ui| {
                let (_r, pick) = layer_select(ui, "t-layer", &v.store, value, &shown);
                assert!(pick.is_none(), "nothing was clicked");
            });
            out.textures_delta.clear();
        }
    }
}
