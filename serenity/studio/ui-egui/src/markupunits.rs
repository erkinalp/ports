//! Settings › General › Units for MarkupCraft (0.7 UNITS, `unit-settings.js`): one list per kind, a switch per unit
//! (shown in unit dropdowns), a star (the default for new drawings) and Reset. The state is `UnitPrefs` and is kept in
//! the tool prefs (`units`), the same JSON `unit-prefs.js` stores in `cc-units`.

use cc_markup::i18n::t0;
use cc_markup::unittable::{KINDS, unit_name, units_of};

use crate::pdfview::PdfView;

impl PdfView {
    /// The dialog itself (`mountUnitSettings`'s rendering).
    pub fn units_dialog(&mut self, ctx: &egui::Context) {
        if !self.tools.units_open {
            return;
        }
        let mut open = true;
        let mut toggled: Option<(String, bool)> = None;
        let mut starred: Option<(String, String)> = None;
        let mut reset = false;
        crate::shell::Dialog::new(t0("shell.units.legend")).collapsible(false).show(ctx, |ui| {
            ui.label(cc_markup::i18n::t0("shell.units.hint"));
            egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                for kind in KINDS {
                    ui.label(egui::RichText::new(cc_markup::i18n::t(&format!("shell.units.kind.{kind}"), &[])).strong());
                    let on = self.tools.unit_prefs.units_on(kind);
                    let star = self.tools.unit_prefs.star_of(kind);
                    for u in units_of(kind) {
                        let id = u.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        if id.is_empty() {
                            continue;
                        }
                        let name = unit_name(
                            &id,
                            Some(&|k| {
                                let s = cc_markup::i18n::t0(k);
                                if s == k { String::new() } else { s }
                            }),
                        );
                        ui.horizontal(|ui| {
                            let mut checked = on.iter().any(|x| *x == id);
                            if ui.checkbox(&mut checked, &name).changed() {
                                toggled = Some((id.clone(), checked));
                            }
                            let is_star = star.as_deref() == Some(id.as_str());
                            if ui.small_button(if is_star { "★" } else { "☆" }).clicked() {
                                starred = Some((kind.to_string(), id.clone()));
                            }
                        });
                    }
                    ui.separator();
                }
                if ui.button(t0("shell.units.reset")).clicked() {
                    reset = true;
                }
            });
            crate::shell::foot(ui, |ui| {
                if ui.add(crate::shell::Btn::primary(t0("dlg.ok"))).clicked() {
                    open = false;
                }
            });
        });
        if let Some((id, on)) = toggled {
            self.tools.unit_prefs.set_on(&id, on);
            self.tools.prefs_dirty = true;
        }
        if let Some((kind, id)) = starred {
            let now = if self.tools.unit_prefs.star_of(&kind).as_deref() == Some(id.as_str()) { None } else { Some(id.as_str()) };
            self.tools.unit_prefs.set_star(&kind, now);
            self.tools.prefs_dirty = true;
        }
        if reset {
            self.tools.unit_prefs.reset(None);
            self.tools.prefs_dirty = true;
        }
        self.tools.units_open = open;
    }

    /// `markup.units`: open | close | toggle:<id>:on|off | star:<kind>:<id> | reset.
    pub fn units_act(&mut self, name: &str) -> Result<(), String> {
        let (k, rest) = name.split_once(':').unwrap_or((name, ""));
        match k {
            "open" => self.tools.units_open = true,
            "close" => self.tools.units_open = false,
            "toggle" => {
                let (id, val) = rest.rsplit_once(':').ok_or("markup.units: toggle:<id>:on|off")?;
                let on = match val {
                    "on" | "true" | "1" => true,
                    "off" | "false" | "0" => false,
                    _ => return Err("markup.units: value must be on or off".into()),
                };
                self.tools.unit_prefs.set_on(id, on);
                self.tools.prefs_dirty = true;
            }
            "star" => {
                let (kind, id) = rest.split_once(':').ok_or("markup.units: star:<kind>:<id>")?;
                if !KINDS.contains(&kind) {
                    return Err(format!("markup.units: unknown kind {kind}"));
                }
                self.tools.unit_prefs.set_star(kind, Some(id));
                self.tools.prefs_dirty = true;
            }
            "reset" => {
                self.tools.unit_prefs.reset(None);
                self.tools.prefs_dirty = true;
            }
            other => return Err(format!("markup.units: unknown action {other}")),
        }
        self.tools.on_units_change();
        Ok(())
    }
}
