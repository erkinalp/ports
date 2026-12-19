//! Edit › Soften edges… (0.14 MW.237; soften-panel.js): a panel with the angle slider, Smooth shading and Edges in one
//! plane, the count of candidate edges, and Apply / Cancel. The geometry is cc_m3d::soften (targets, prep, plan,
//! write); the model is not touched until Apply, one undo step. Weld edges / Explode curve are model.edit=weld-edges /
//! explode-curve (mcact.rs).
//!
//! Actions (`model.edit=<action>`): soften-edges (opens the panel), softp-apply:{deg, smooth, coplanar} (its Apply, as
//! typed), softp-cancel. The preview copy (shadowDefs) is computed; the view does not yet draw it.

use cc_m3d::ops::Sel;
use cc_m3d::soften::{Plan, Prep, soften_plan, soften_prep, soften_targets, write_soften};
use serde_json::Value;

use crate::modelcraft::{ModelView, mt};

/// The Soften edges panel: the selection it was opened on, its preparation and its controls.
#[derive(Clone, Debug)]
pub struct SoftenPanel {
    pub path: Vec<f64>,
    pub sel: Vec<Sel>,
    pub prep: Prep,
    pub skipped: usize,
    pub components: usize,
    pub deg: String,
    pub smooth: bool,
    pub coplanar: bool,
}

impl ModelView {
    /// The Soften edges actions; None when `name` is not one of them.
    pub fn soften_act(&mut self, name: &str, arg: &str) -> Option<Result<(), String>> {
        let r = match name {
            "soften-edges" => {
                self.soften_open();
                Ok(())
            }
            "softp-apply" => self.soften_apply(arg),
            "softp-cancel" => {
                self.soften_close();
                Ok(())
            }
            _ => return None,
        };
        Some(r)
    }

    /// openSoftenPanel(): prepare the candidates from the selection (or the open group when nothing is selected).
    pub fn soften_open(&mut self) {
        if self.soften_panel.is_some() {
            return;
        }
        let path = self.tools.host.path.clone();
        let sel = self.tools.host.sel.clone();
        let t = soften_targets(&self.tools.host.model, &path, &sel);
        let prep = soften_prep(&self.tools.host.model, &t);
        if prep.edges == 0 {
            self.print(mt(if t.skipped > 0 { "app.softp.skipped_all" } else { "app.softp.none" }, &[]));
            return;
        }
        self.soften_panel = Some(SoftenPanel {
            path,
            sel,
            prep,
            skipped: t.skipped,
            components: t.components,
            deg: crate::mcact::ns(self.soften_deg),
            smooth: true,
            coplanar: true,
        });
        self.tools.host.set_sel(Vec::new());
    }

    fn soften_close(&mut self) {
        if let Some(p) = self.soften_panel.take()
            && self.tools.host.path == p.path
        {
            self.tools.host.set_sel(p.sel);
        }
    }

    /// The panel's Apply: plan at the angle and settings, close, write one undo step.
    fn soften_apply(&mut self, arg: &str) -> Result<(), String> {
        let Some(p) = self.soften_panel.clone() else { return Ok(()) };
        let j: Value = serde_json::from_str(arg).map_err(|_| "model.edit: softp-apply:{\"deg\",\"smooth\",\"coplanar\"}".to_string())?;
        let deg = j
            .get("deg")
            .and_then(Value::as_str)
            .and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|d| d.is_finite() && (0.0..=180.0).contains(d));
        let Some(deg) = deg else {
            self.print(mt("app.soften.bad", &[]));
            return Ok(());
        };
        let smooth = j.get("smooth").and_then(Value::as_bool).unwrap_or(p.smooth);
        let coplanar = j.get("coplanar").and_then(Value::as_bool).unwrap_or(p.coplanar);
        let plan: Plan = soften_plan(&self.tools.host.model, &p.prep, deg, smooth, coplanar);
        self.soften_deg = deg;
        self.soften_close();
        if plan.changed > 0 {
            let label = mt("app.undo.soften", &[]);
            let _ = self.tools.host.model.change(&label, |m| Ok(write_soften(m, &plan) as f64));
        }
        self.print(mt("app.softp.done", &[("n", &plan.changed.to_string()), ("deg", &crate::mcact::ns(deg))]));
        self.after_history();
        Ok(())
    }

    /// The Soften edges panel.
    pub fn soften_dialog_ui(&mut self, ctx: &egui::Context, act: &mut Option<String>) {
        let Some(p) = self.soften_panel.clone() else { return };
        let mut deg = p.deg.clone();
        let mut smooth = p.smooth;
        let mut coplanar = p.coplanar;
        let mut a: Option<String> = None;
        let plan = deg
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|d| d.is_finite() && (0.0..=180.0).contains(d))
            .and_then(|d| Some(soften_plan(&self.tools.host.model, &p.prep, d, smooth, coplanar)));
        crate::shell::Dialog::new(mt("app.softp.title", &[]))
            .modeless()
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(egui::RichText::new(mt("app.softp.angle", &[])).small());
                let mut v = deg.trim().parse::<f64>().unwrap_or(0.0);
                if ui.add(egui::Slider::new(&mut v, 0.0..=180.0).clamping(egui::SliderClamping::Always)).changed() {
                    deg = crate::mcact::ns(v);
                }
                ui.horizontal(|ui| {
                    ui.add(crate::shell::field(&mut deg).desired_width(50.0));
                    ui.label("°");
                });
                ui.checkbox(&mut smooth, mt("app.softp.smooth", &[]));
                ui.checkbox(&mut coplanar, mt("app.softp.coplanar", &[]));
                match &plan {
                    Some(pl) => {
                        ui.label(
                            egui::RichText::new(mt(
                                "app.softp.count",
                                &[("n", &pl.soft.to_string()), ("total", &p.prep.edges.to_string())],
                            ))
                            .small(),
                        );
                    }
                    None => {
                        ui.colored_label(egui::Color32::from_rgb(0xd0, 0x22, 0x3e), mt("app.soften.bad", &[]));
                    }
                }
                if !smooth {
                    ui.label(egui::RichText::new(mt("app.softp.flat_note", &[])).small());
                }
                if p.components > 0 {
                    ui.label(egui::RichText::new(mt("app.softp.components", &[])).small());
                }
                if p.skipped > 0 {
                    ui.label(egui::RichText::new(mt("app.softp.skipped", &[("n", &p.skipped.to_string())])).small());
                }
                if p.prep.edges > cc_m3d::soften::LIVE_LIMIT {
                    ui.label(egui::RichText::new(mt("app.softp.large", &[("n", &p.prep.edges.to_string())])).small());
                }
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::new(mt("app.btn.cancel", &[]))).clicked() {
                        a = Some("softp-cancel".into());
                    }
                    if ui.add_enabled(plan.is_some(), crate::shell::Btn::primary(mt("app.softp.apply", &[]))).clicked() {
                        a = Some(format!("softp-apply:{}", serde_json::json!({ "deg": deg, "smooth": smooth, "coplanar": coplanar })));
                    }
                });
            });
        if let Some(sp) = self.soften_panel.as_mut() {
            sp.deg = deg;
            sp.smooth = smooth;
            sp.coplanar = coplanar;
        }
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
    fn soften_panel_opens_and_applies() {
        let mut v = groups(&[0.0]);
        v.act("units:m").unwrap();
        v.act("select-all").unwrap();
        v.act("make-group").unwrap();
        v.act("soften-edges").unwrap();
        let p = v.soften_panel.clone().unwrap();
        assert!(p.prep.edges == 12, "a cube has 12 candidate edges");
        assert!(v.tools.host.sel.is_empty(), "the panel clears the selection");
        v.act(r#"softp-apply:{"deg":"90","smooth":true,"coplanar":true}"#).unwrap();
        assert!(v.soften_panel.is_none());
        assert!(v.message.starts_with("Softened up to 90°"), "{}", v.message);
        let id = v.tools.host.model.root().unwrap().insts.keys().next().unwrap();
        let did = v.tools.host.model.root().unwrap().insts.get(id).unwrap().def.clone();
        assert!(v.tools.host.model.def(&did).unwrap().edges.values().any(|e| e.soft));
    }

    #[test]
    fn soften_panel_needs_edges() {
        let mut v = ModelView::new(cc_m3d::model::Model::new(), "t", false).unwrap();
        v.act("soften-edges").unwrap();
        assert!(v.soften_panel.is_none());
        assert_eq!(v.message, crate::modelcraft::mt("app.softp.none", &[]));
    }
}
