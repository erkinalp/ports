//! Swept solid dialog (0.14 MW.122; swept-solid-dialog.js): Slide or Turn of one selected solid, the volume (and for a
//! turn the steps and the gap bounds), a turnable preview, and Make keeping the swept triangles as a new solid (or a
//! mesh when they are too fine) beside the original, in one undo step. Open: the two-point slide/axis picking.

use serde_json::Value;

use cc_io_m3d::swept::{slide_solid, turn_solid};
use cc_m3d::wrap::keep_solid;

use crate::modelcraft::{ModelView, mt};

#[derive(Clone, Debug)]
pub struct SweptDlg {
    pub move_: String,
    pub dx: String,
    pub dy: String,
    pub dz: String,
    pub axis: String,
    pub px: String,
    pub py: String,
    pub pz: String,
    pub qx: String,
    pub qy: String,
    pub qz: String,
    pub angle: String,
    pub gap: String,
    pub err: Option<String>,
}

impl ModelView {
    fn sw_fmt(&self, v: f64) -> String {
        cc_m3d::units::format_length(v, &self.tools.host.model.units)
    }
    pub fn swept_act(&mut self, name: &str) -> Option<Result<(), String>> {
        match name {
            "swept-solid" => {
                let sel: Vec<&cc_m3d::ops::Sel> = self.tools.host.sel.iter().collect();
                if sel.len() != 1 || sel[0].t != "i" {
                    self.print(mt("sw.err.one", &[]));
                    return Some(Ok(()));
                }
                let iid = sel[0].id;
                let path = self.tools.host.path.clone();
                let Some(ctx) = self.tools.host.model.context(&path) else {
                    self.print(mt("sw.err.one", &[]));
                    return Some(Ok(()));
                };
                let def_id = self.tools.host.model.def(&ctx.def).and_then(|d| d.insts.get(iid)).map(|i| i.def.clone());
                let name = def_id
                    .as_deref()
                    .and_then(|d| self.tools.host.model.def(d))
                    .map(|d| d.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| mt("app.solid.a_solid", &[]));
                if !cc_io_m3d::solids::is_solid(&self.tools.host.model, &ctx.def, iid) {
                    self.print(mt("sw.err.solid", &[("name", &name)]));
                    return Some(Ok(()));
                }
                let parts = match self.tools.host.model.def(&ctx.def) {
                    Some(dd) => cc_m3d::wrap::placement_parts_tris(&self.tools.host.model, dd, iid),
                    None => Vec::new(),
                };
                let total: usize = parts.iter().map(|p| p.len()).sum();
                let tris: Vec<[[f64; 3]; 3]> = if total == 0 {
                    Vec::new()
                } else if parts.len() == 1 || total > cc_io_m3d::swept::SWEEP_MAX_TRIS {
                    if total > cc_io_m3d::swept::SWEEP_MAX_TRIS {
                        self.print(mt("sw.err.too-fine", &[("n", &cc_io_m3d::swept::SWEEP_MAX_TRIS.to_string())]));
                        return Some(Ok(()));
                    }
                    parts.into_iter().flatten().collect()
                } else {
                    use cc_m3d::gridbin::BoolOps;
                    let mut ops = cc_io_m3d::gridbin_bool::ManifoldBool;
                    match ops.join(&parts) {
                        Ok(t) => t,
                        Err(_) => {
                            self.print(mt("sw.err.solid", &[("name", &name)]));
                            return Some(Ok(()));
                        }
                    }
                };
                if tris.len() > cc_io_m3d::swept::SWEEP_MAX_TRIS {
                    self.print(mt("sw.err.too-fine", &[("n", &cc_io_m3d::swept::SWEEP_MAX_TRIS.to_string())]));
                    return Some(Ok(()));
                }
                let mut lo = [f64::INFINITY; 3];
                for t in &tris {
                    for p in t {
                        for k in 0..3 {
                            lo[k] = lo[k].min(p[k]);
                        }
                    }
                }
                self.swept_iid = iid;
                self.swept_tris = tris;
                self.swept_dlg = Some(SweptDlg {
                    move_: "slide".into(),
                    dx: self.sw_fmt(0.0),
                    dy: self.sw_fmt(0.0),
                    dz: self.sw_fmt(0.0),
                    axis: "z".into(),
                    px: self.sw_fmt(if lo[0].is_finite() { lo[0] } else { 0.0 }),
                    py: self.sw_fmt(if lo[1].is_finite() { lo[1] } else { 0.0 }),
                    pz: self.sw_fmt(if lo[2].is_finite() { lo[2] } else { 0.0 }),
                    qx: self.sw_fmt(if lo[0].is_finite() { lo[0] } else { 0.0 }),
                    qy: self.sw_fmt(if lo[1].is_finite() { lo[1] } else { 0.0 }),
                    qz: self.sw_fmt(if lo[2].is_finite() { lo[2] } else { 0.0 }),
                    angle: "90".into(),
                    gap: if matches!(self.tools.host.model.units.as_str(), "ft-in" | "ft" | "yd" | "mi" | "in" | "mil") {
                        "0.004\"".into()
                    } else {
                        "0.1 mm".into()
                    },
                    err: None,
                });
                Some(Ok(()))
            }
            "swept-pick-slide" | "swept-pick-axis" => {
                self.tools.swept_pick_axis = name == "swept-pick-axis";
                self.tools.swept_pick_pts.clear();
                self.tools.swept_pick_done = false;
                let _ = self.tools.set("sweptpts", cc_m3d_tools::tools::ToolArg::None);
                self.print(mt("sw.pick.first", &[]));
                Some(Ok(()))
            }
            "swept-cancel" => {
                self.swept_dlg = None;
                Some(Ok(()))
            }
            "swept-make" => {
                let Some(d) = self.swept_dlg.clone() else { return Some(Ok(())) };
                let Some(res) = self.sw_compute(&d) else { return Some(Ok(())) };
                let base = {
                    let path = self.tools.host.path.clone();
                    let def_id = self
                        .tools
                        .host
                        .model
                        .context(&path)
                        .and_then(|c| self.tools.host.model.def(&c.def))
                        .and_then(|dd| dd.insts.get(self.swept_iid))
                        .map(|i| i.def.clone());
                    def_id
                        .as_deref()
                        .and_then(|id| self.tools.host.model.def(id))
                        .map(|dd| dd.name.clone())
                        .unwrap_or_else(|| mt("app.solid.a_solid", &[]))
                };
                let base = base.split('#').next().unwrap_or(&base).trim_end().to_string();
                let want = mt("sw.name", &[("name", &base)]);
                let path = self.tools.host.path.clone();
                let label = mt("sw.undo", &[]);
                let mut iid = f64::NAN;
                let mut solid = false;
                let mut made_name = String::new();
                let r = self.tools.host.model.change(&label, |m| {
                    let name = m.unique_name(&want);
                    let nd = match keep_solid(m, &res.tris, &name) {
                        Some(id) => {
                            solid = true;
                            id
                        }
                        None => {
                            let polys: Vec<Value> = res.tris.iter().map(|t| serde_json::json!([t[0], t[1], t[2]])).collect();
                            cc_m3d::mesh::mesh_def(m, &polys, Some(&name), "mesh", &[])
                        }
                    };
                    made_name = name;
                    let ctx = m.context(&path).ok_or(cc_m3d::Error::Type)?;
                    let d = m.def_mut(&ctx.def).ok_or(cc_m3d::Error::Type)?;
                    iid = cc_m3d::model::place(d, &nd, &cc_m3d::vec::IDENT);
                    Ok(())
                });
                match r {
                    Ok(()) => {
                        self.swept_dlg = None;
                        self.after_history();
                        self.tools.host.set_sel(vec![cc_m3d::ops::Sel::new("i", iid)]);
                        let _ = made_name;
                        self.print(if solid { mt("sw.done", &[("name", &base)]) } else { mt("sw.done.mesh", &[("name", &base)]) });
                    }
                    Err(_) => {
                        if let Some(dd) = self.swept_dlg.as_mut() {
                            dd.err = Some("failed".into());
                        }
                    }
                }
                Some(Ok(()))
            }
            _ => None,
        }
    }

    /// The current sweep result and its kind ("slide" | "turn"), or None with the dialog error set.
    fn sw_compute(&self, d: &SweptDlg) -> Option<cc_io_m3d::swept::Sweep> {
        let tris = &self.swept_tris;
        if d.move_ == "turn" {
            let pt = [self.parse_len(&d.px)?, self.parse_len(&d.py)?, self.parse_len(&d.pz)?];
            let dir = match d.axis.as_str() {
                "x" => [1.0, 0.0, 0.0],
                "y" => [0.0, 1.0, 0.0],
                "pts" => [self.parse_len(&d.qx)? - pt[0], self.parse_len(&d.qy)? - pt[1], self.parse_len(&d.qz)? - pt[2]],
                _ => [0.0, 0.0, 1.0],
            };
            let angle = d.angle.trim().parse::<f64>().ok()?;
            let gap = self.parse_len(&d.gap)?;
            if !(gap >= 1e-6) {
                return None;
            }
            match turn_solid(tris, pt, dir, angle, gap) {
                Ok(t) => Some(cc_io_m3d::swept::Sweep { tris: t.tris, volume: t.volume }),
                Err(_) => None,
            }
        } else {
            let dv = [self.parse_len(&d.dx)?, self.parse_len(&d.dy)?, self.parse_len(&d.dz)?];
            match slide_solid(tris, dv) {
                Ok(s) => Some(s),
                Err(_) => None,
            }
        }
    }

    pub fn swept_dialog_ui(&mut self, ctx: &egui::Context, act: &mut Option<String>) {
        let Some(mut d) = self.swept_dlg.clone() else { return };
        let mut a: Option<String> = None;
        if self.tools.swept_pick_done && self.tools.swept_pick_pts.len() == 2 {
            let p0 = self.tools.swept_pick_pts[0];
            let p1 = self.tools.swept_pick_pts[1];
            self.tools.swept_pick_done = false;
            if self.tools.swept_pick_axis {
                d.axis = "pts".into();
                d.px = self.sw_fmt(p0[0]);
                d.py = self.sw_fmt(p0[1]);
                d.pz = self.sw_fmt(p0[2]);
                d.qx = self.sw_fmt(p1[0]);
                d.qy = self.sw_fmt(p1[1]);
                d.qz = self.sw_fmt(p1[2]);
            } else {
                d.dx = self.sw_fmt(p1[0] - p0[0]);
                d.dy = self.sw_fmt(p1[1] - p0[1]);
                d.dz = self.sw_fmt(p1[2] - p0[2]);
            }
        }
        // a live result for the preview and volume line
        let parsed_ok = if d.move_ == "turn" {
            self.parse_len(&d.px).is_some()
                && self.parse_len(&d.py).is_some()
                && self.parse_len(&d.pz).is_some()
                && d.angle.trim().parse::<f64>().is_ok()
                && self.parse_len(&d.gap).is_some()
        } else {
            self.parse_len(&d.dx).is_some() && self.parse_len(&d.dy).is_some() && self.parse_len(&d.dz).is_some()
        };
        let result = if parsed_ok {
            if d.move_ == "turn" {
                let pt = [self.parse_len(&d.px).unwrap_or(0.0), self.parse_len(&d.py).unwrap_or(0.0), self.parse_len(&d.pz).unwrap_or(0.0)];
                let dir = match d.axis.as_str() {
                    "x" => [1.0, 0.0, 0.0],
                    "y" => [0.0, 1.0, 0.0],
                    "pts" => [
                        self.parse_len(&d.qx).unwrap_or(0.0) - self.parse_len(&d.px).unwrap_or(0.0),
                        self.parse_len(&d.qy).unwrap_or(0.0) - self.parse_len(&d.py).unwrap_or(0.0),
                        self.parse_len(&d.qz).unwrap_or(0.0) - self.parse_len(&d.pz).unwrap_or(0.0),
                    ],
                    _ => [0.0, 0.0, 1.0],
                };
                let angle = d.angle.trim().parse::<f64>().unwrap_or(90.0);
                let gap = self.parse_len(&d.gap).unwrap_or(0.0001);
                turn_solid(&self.swept_tris, pt, dir, angle, gap).ok()
            } else {
                let dv = [self.parse_len(&d.dx).unwrap_or(0.0), self.parse_len(&d.dy).unwrap_or(0.0), self.parse_len(&d.dz).unwrap_or(0.0)];
                slide_solid(&self.swept_tris, dv).ok().map(|s| cc_io_m3d::swept::Turn {
                    tris: s.tris,
                    volume: s.volume,
                    steps: 0,
                    gap: 0.0,
                    outside: 0.0,
                    widest: 0.0,
                })
            }
        } else {
            None
        };
        let unit = self.tools.host.model.units.clone();
        let preview: Vec<[[f64; 3]; 3]> = result.as_ref().map(|t| t.tris.clone()).unwrap_or_default();
        crate::shell::Dialog::new(mt("sw.h", &[]))
            .modeless()
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::Grid::new("mc-sw").num_columns(2).show(ui, |ui| {
                    ui.label(mt("sw.move", &[]));
                    egui::ComboBox::from_id_salt("mc-sw-move")
                        .selected_text(mt(if d.move_ == "turn" { "sw.move.turn" } else { "sw.move.slide" }, &[]))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut d.move_, "slide".into(), mt("sw.move.slide", &[]));
                            ui.selectable_value(&mut d.move_, "turn".into(), mt("sw.move.turn", &[]));
                        });
                    ui.end_row();
                    let text_row = |ui: &mut egui::Ui, label: &str, s: &mut String| {
                        ui.label(label);
                        ui.add(crate::shell::field(s).desired_width(120.0));
                        ui.end_row();
                    };
                    if d.move_ == "turn" {
                        ui.label(mt("sw.axis", &[]));
                        egui::ComboBox::from_id_salt("mc-sw-axis").selected_text(mt(&format!("sw.axis.{}", d.axis), &[])).show_ui(
                            ui,
                            |ui| {
                                for k in ["z", "x", "y"] {
                                    ui.selectable_value(&mut d.axis, k.into(), mt(&format!("sw.axis.{k}"), &[]));
                                }
                            },
                        );
                        ui.end_row();
                        text_row(ui, &mt("sw.through.x", &[]), &mut d.px);
                        text_row(ui, &mt("sw.through.y", &[]), &mut d.py);
                        text_row(ui, &mt("sw.through.z", &[]), &mut d.pz);
                        if d.axis == "pts" {
                            text_row(ui, &mt("sw.through.x", &[]), &mut d.qx);
                            text_row(ui, &mt("sw.through.y", &[]), &mut d.qy);
                            text_row(ui, &mt("sw.through.z", &[]), &mut d.qz);
                        }
                        ui.label("");
                        if ui.add(crate::shell::Btn::new(mt("sw.pick.axis", &[]))).clicked() {
                            a = Some("swept-pick-axis".into());
                        }
                        ui.end_row();
                        text_row(ui, &mt("sw.angle", &[]), &mut d.angle);
                        text_row(ui, &mt("sw.gap", &[]), &mut d.gap);
                    } else {
                        text_row(ui, &mt("sw.along", &[("axis", "X")]), &mut d.dx);
                        text_row(ui, &mt("sw.along", &[("axis", "Y")]), &mut d.dy);
                        text_row(ui, &mt("sw.along", &[("axis", "Z")]), &mut d.dz);
                        ui.label("");
                        if ui.add(crate::shell::Btn::new(mt("sw.pick.slide", &[]))).clicked() {
                            a = Some("swept-pick-slide".into());
                        }
                        ui.end_row();
                    }
                });
                crate::mcpreview::draw(ui, "swept", &preview, egui::vec2(300.0, 150.0));
                match &result {
                    Some(r) => {
                        let fv = cc_m3d::units::format_volume(r.volume, &unit);
                        ui.label(mt("sw.line", &[("v", &fv)]));
                        if d.move_ == "turn" {
                            let g = cc_m3d::units::format_length(r.gap, &unit);
                            let out = cc_m3d::units::format_length(r.outside, &unit);
                            ui.label(egui::RichText::new(mt("sw.steps", &[("n", &r.steps.to_string()), ("g", &g), ("h", &out)])).small());
                        }
                    }
                    None => {
                        let key = if !parsed_ok {
                            if d.move_ == "turn" && d.angle.trim().parse::<f64>().err().is_some_and(|_| !d.angle.trim().is_empty()) {
                                "sw.err.number"
                            } else if d.move_ == "slide" && self.parse_len(&d.dx).is_none() {
                                "sw.err.number"
                            } else {
                                "sw.err.bad"
                            }
                        } else if d.move_ == "turn" && self.parse_len(&d.gap).is_some_and(|g| g < 1e-6) {
                            "sw.err.gap"
                        } else if d.move_ == "turn" && d.angle.trim().parse::<f64>().ok() == Some(0.0) {
                            "sw.err.zero-turn"
                        } else if d.move_ == "slide" && [&d.dx, &d.dy, &d.dz].iter().all(|s| self.parse_len(s).unwrap_or(0.0) == 0.0) {
                            "sw.err.zero-slide"
                        } else {
                            "sw.err.failed"
                        };
                        ui.colored_label(egui::Color32::from_rgb(0xd0, 0x22, 0x3e), mt(key, &[]));
                    }
                }
                ui.label(egui::RichText::new(mt("sw.note", &[])).small());
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::new(mt("app.btn.cancel", &[]))).clicked() {
                        a = Some("swept-cancel".into());
                    }
                    if ui.add_enabled(result.is_some(), crate::shell::Btn::primary(mt("sw.apply", &[]))).clicked() {
                        a = Some("swept-make".into());
                    }
                });
            });
        self.swept_dlg = Some(d);
        if a.is_some() {
            *act = a;
        }
    }
}
