//! MarkupCraft's Settings › MarkupCraft dialog (`settings-panel-ui.js`'s fields, over the pure `markupsettings` model):
//! the mark colour, line weight, paste place, Select drag shape, page contrast and page mode. The values are kept in
//! the tool prefs (`markupchest.rs`).

use cc_markup::i18n::t0;

use crate::pdfview::PdfView;

impl PdfView {
    /// `markup.settings`: open | close | toggle.
    pub fn settings_act(&mut self, name: &str) -> Result<(), String> {
        match name {
            "open" => self.tools.settings_open = true,
            "close" => self.tools.settings_open = false,
            "toggle" => self.tools.settings_open = !self.tools.settings_open,
            other => return Err(format!("markup.settings: unknown action {other} (open, close, toggle)")),
        }
        Ok(())
    }

    pub fn settings_dialog(&mut self, ctx: &egui::Context) {
        if !self.tools.settings_open {
            return;
        }
        let mut open = true;
        let mut dirty = false;
        crate::shell::Dialog::new(t0("set.new.h")).collapsible(false).show(ctx, |ui| {
            ui.label(t0("set.new.hint"));
            ui.horizontal(|ui| {
                ui.label(t0("set.color"));
                if ui.text_edit_singleline(&mut self.tools.mark_color).changed() {
                    dirty = true;
                }
            });
            let mut weight = self.tools.weight.clone();
            egui::ComboBox::from_id_salt("mc-settings-weight")
                .selected_text(format!("{}", weight_label(&weight)))
                .show_ui(ui, |ui| {
                    for w in ["thin", "normal", "heavy"] {
                        if ui.selectable_label(weight == w, weight_label(w)).clicked() {
                            weight = w.to_string();
                        }
                    }
                });
            if weight != self.tools.weight {
                self.tools.weight = weight;
                dirty = true;
            }
            ui.label(t0("set.paste.h"));
            for p in ["pointer", "offset"] {
                if ui.radio(self.tools.paste_at == p, t0(&format!("set.paste.{p}"))).clicked() {
                    self.tools.paste_at = p.to_string();
                    dirty = true;
                }
            }
            ui.label(t0("set.seldrag.h"));
            for d in cc_markup::markupsettings::SEL_DRAG {
                if ui.radio(self.tools.sel_drag == d, t0(&format!("set.seldrag.{d}"))).clicked() {
                    self.tools.sel_drag = d.to_string();
                    dirty = true;
                }
            }
            ui.label(t0("set.contrast.h"));
            for c in ["normal", "stronger", "strongest"] {
                if ui.radio(self.tools.contrast == c, t0(&format!("set.contrast.{c}"))).clicked() {
                    self.tools.contrast = c.to_string();
                    dirty = true;
                }
            }
            ui.label("Pages");
            for m in ["tabs", "scroll"] {
                if ui.radio(self.tools.page_mode == m, if m == "tabs" { "One page at a time" } else { "Scroll pages" }).clicked() {
                    self.tools.page_mode = m.to_string();
                    dirty = true;
                }
            }
            crate::shell::foot(ui, |ui| {
                if ui.add(crate::shell::Btn::primary(t0("dlg.cancel"))).clicked() {
                    open = false;
                }
            });
        });
        if dirty {
            self.tools.prefs_dirty = true;
            self.tex = None;
        }
        self.tools.settings_open = open;
    }
}

fn weight_label(w: &str) -> String {
    t0(&format!("set.weight.{w}"))
}
