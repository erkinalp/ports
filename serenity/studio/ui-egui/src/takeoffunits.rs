//! TakeoffCraft's Settings › Units dialog (0.7 UNITS), over `cc_takeoff::unittable`/`unitprefs`: one list per kind,
//! switches, stars and Reset; the state lives in `TakeoffMode` (`unit_prefs`, `units_open`).

use cc_takeoff::i18n::t as tx;
use cc_takeoff::unittable::{KINDS, unit_name, units_of};

use crate::takeofftools::TakeoffMode;

impl TakeoffMode {
    /// The dialog (`takeoffunits`); `ctx` only, called from the Takeoff panel.
    pub fn takeoff_units_dialog(&mut self, ctx: &egui::Context) {
        if !self.units_open {
            return;
        }
        let mut open = true;
        let mut toggled: Option<(String, bool)> = None;
        let mut starred: Option<(String, String)> = None;
        let mut reset = false;
        crate::shell::Dialog::new(tx("shell.units.legend")).collapsible(false).show(ctx, |ui| {
            ui.label(tx("shell.units.hint"));
            egui::ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                for kind in KINDS {
                    ui.label(egui::RichText::new(tx(&format!("shell.units.kind.{kind}"))).strong());
                    let on = self.unit_prefs.units_on(kind);
                    let star = self.unit_prefs.star_of(kind);
                    for u in units_of(kind) {
                        let id = u.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
                        if id.is_empty() {
                            continue;
                        }
                        let name = unit_name(
                            &id,
                            Some(&|k| {
                                let s = tx(k);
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
                if ui.button(tx("shell.units.reset")).clicked() {
                    reset = true;
                }
            });
            crate::shell::foot(ui, |ui| {
                if ui.add(crate::shell::Btn::primary(tx("dlg.ok"))).clicked() {
                    open = false;
                }
            });
        });
        if let Some((id, on)) = toggled {
            self.unit_prefs.set_on(&id, on);
        }
        if let Some((kind, id)) = starred {
            let now = if self.unit_prefs.star_of(&kind).as_deref() == Some(id.as_str()) { None } else { Some(id.as_str()) };
            self.unit_prefs.set_star(&kind, now);
        }
        if reset {
            self.unit_prefs.reset(None);
        }
        self.units_open = open;
    }

    /// `takeoff.units`: open | close | toggle:<id>:on|off | star:<kind>:<id> | reset.
    pub fn takeoff_units_act(&mut self, name: &str) -> Result<(), String> {
        let (k, rest) = name.split_once(':').unwrap_or((name, ""));
        match k {
            "open" => self.units_open = true,
            "close" => self.units_open = false,
            "toggle" => {
                let (id, val) = rest.rsplit_once(':').ok_or("takeoff.units: toggle:<id>:on|off")?;
                let on = match val {
                    "on" | "true" | "1" => true,
                    "off" | "false" | "0" => false,
                    _ => return Err("takeoff.units: value must be on or off".into()),
                };
                self.unit_prefs.set_on(id, on);
            }
            "star" => {
                let (kind, id) = rest.split_once(':').ok_or("takeoff.units: star:<kind>:<id>")?;
                if !KINDS.contains(&kind) {
                    return Err(format!("takeoff.units: unknown kind {kind}"));
                }
                self.unit_prefs.set_star(kind, Some(id));
            }
            "reset" => self.unit_prefs.reset(None),
            other => return Err(format!("takeoff.units: unknown action {other}")),
        }
        Ok(())
    }
}
