//! Picture frame dialog (0.14 MW.463; picture-frame-dialog.js): the picture (a paper size or typed sizes), the outline,
//! the moulding profile and outer edge, the rabbet, the overhang limit, turn tabs, a hanging slot and a split into four
//! pieces; a line of sizes and a warning line. OK places the frame (or its four pieces, laid apart) as groups in one
//! undo step. Lengths typed in the app's units and built in millimetres. Open: the turnable preview canvas and the
//! saved settings (localStorage).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::modelcraft::{ModelView, mt};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PFrameDlg {
    pub paper: String,
    pub pic_w: String,
    pub pic_h: String,
    pub outline: String,
    pub corner_r: String,
    pub profile: String,
    pub mould_w: String,
    pub mould_h: String,
    pub edge: String,
    pub glass_t: String,
    pub mat_t: String,
    pub back_t: String,
    pub lip: String,
    pub clear: String,
    pub max_overhang: String,
    pub tabs: String,
    pub hang: bool,
    pub split: bool,
    pub error: Option<String>,
}
impl Default for PFrameDlg {
    fn default() -> Self {
        let mm = |v: f64| format!("{} mm", v);
        PFrameDlg {
            paper: "custom".into(),
            pic_w: mm(100.0),
            pic_h: mm(150.0),
            outline: "rect".into(),
            corner_r: mm(15.0),
            profile: "ogee".into(),
            mould_w: mm(20.0),
            mould_h: mm(12.0),
            edge: "round".into(),
            glass_t: mm(2.0),
            mat_t: mm(0.0),
            back_t: mm(3.0),
            lip: mm(5.0),
            clear: mm(0.5),
            max_overhang: "45".into(),
            tabs: "0".into(),
            hang: false,
            split: false,
            error: None,
        }
    }
}

pub struct PFramePart {
    pub tris: Vec<[[f64; 3]; 3]>,
    pub name: String,
    pub mesh: bool,
    pub dx: f64,
    pub dy: f64,
}

impl ModelView {
    fn pf_len(&self, s: &str) -> Result<f64, String> {
        self.parse_len(s.trim()).map(|v| v * 1000.0).filter(|v| v.is_finite() && *v >= 0.0).ok_or_else(|| "num".to_string())
    }
    fn pf_num(&self, s: &str) -> Result<f64, String> {
        s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| "num".to_string())
    }
    fn pf_opts(&self, d: &PFrameDlg) -> Result<cc_m3d::pictureframe::FrameOpts, String> {
        Ok(cc_m3d::pictureframe::FrameOpts {
            pic_w: self.pf_len(&d.pic_w)?,
            pic_h: self.pf_len(&d.pic_h)?,
            mould_w: self.pf_len(&d.mould_w)?,
            mould_h: self.pf_len(&d.mould_h)?,
            glass_t: self.pf_len(&d.glass_t)?,
            mat_t: self.pf_len(&d.mat_t)?,
            back_t: self.pf_len(&d.back_t)?,
            lip: self.pf_len(&d.lip)?,
            clear: self.pf_len(&d.clear)?,
            max_overhang: self.pf_num(&d.max_overhang)?,
            profile: d.profile.clone(),
            edge: d.edge.clone(),
            outline: d.outline.clone(),
            corner_r: self.pf_len(&d.corner_r)?,
            n: 16,
            tabs: self.pf_num(&d.tabs)?.round().clamp(0.0, 6.0),
            hang: d.hang,
        })
    }
    fn pf_build(&self, d: &PFrameDlg) -> Result<(cc_m3d::pictureframe::Frame, Vec<PFramePart>), String> {
        let o = self.pf_opts(d)?;
        let mut ops = cc_io_m3d::gridbin_bool::ManifoldBool;
        let frame = cc_m3d::pictureframe::frame_solid_ops(&o, Some(&mut ops)).map_err(|e| e.to_string())?;
        let mut parts: Vec<PFramePart> = Vec::new();
        if d.split {
            let pcs = cc_m3d::pictureframe::split_frame(&frame, &mut ops, None).map_err(|e| e.to_string())?;
            let n = pcs.len();
            for (i, p) in pcs.iter().enumerate() {
                parts.push(PFramePart {
                    tris: p.tris.clone(),
                    name: mt("frame.name.piece", &[("n", &(i + 1).to_string())]),
                    mesh: p.tris.len() > cc_m3d::pictureframe::GROUP_MAX_TRIS,
                    dx: p.dx,
                    dy: p.dy,
                });
            }
            let _ = n;
        } else {
            parts.push(PFramePart {
                tris: frame.tris.clone(),
                name: mt("frame.name", &[]),
                mesh: frame.stats.triangles > cc_m3d::pictureframe::GROUP_MAX_TRIS,
                dx: 0.0,
                dy: 0.0,
            });
        }
        Ok((frame, parts))
    }

    pub fn pframe_act(&mut self, name: &str) -> Option<Result<(), String>> {
        match name {
            "pframe" => {
                let d = self.ui_prefs.get("pframe").and_then(|v| serde_json::from_value::<PFrameDlg>(v.clone()).ok()).unwrap_or_default();
                self.pframe_dlg = Some(d);
                Some(Ok(()))
            }
            "pframe-cancel" => {
                self.pframe_dlg = None;
                Some(Ok(()))
            }
            "pframe-make" => {
                let Some(d) = self.pframe_dlg.clone() else { return Some(Ok(())) };
                let (frame, parts) = match self.pf_build(&d) {
                    Ok(x) => x,
                    Err(e) => {
                        self.print(pf_error(&e));
                        return Some(Ok(()));
                    }
                };
                let path = self.tools.host.path.clone();
                let mut placed: Vec<f64> = Vec::new();
                let label = mt("frame.undo", &[]);
                let r = self.tools.host.model.change(&label, |m| {
                    for part in &parts {
                        let polys: Vec<Value> = part
                            .tris
                            .iter()
                            .map(|t| {
                                json!([
                                    [t[0][0] + part.dx, t[0][1] + part.dy, t[0][2]],
                                    [t[1][0] + part.dx, t[1][1] + part.dy, t[1][2]],
                                    [t[2][0] + part.dx, t[2][1] + part.dy, t[2][2]]
                                ])
                            })
                            .collect();
                        let kind = if part.mesh { "mesh" } else { "group" };
                        let id = cc_m3d::mesh::mesh_def(m, &polys, Some(&part.name), kind, &[]);
                        let ctx = m.context(&path).ok_or(cc_m3d::Error::Type)?;
                        let def = m.def_mut(&ctx.def).ok_or(cc_m3d::Error::Type)?;
                        placed.push(cc_m3d::model::place(def, &id, &cc_m3d::vec::IDENT));
                    }
                    Ok(())
                });
                match r {
                    Ok(()) => {
                        self.pframe_dlg = None;
                        self.after_history();
                        self.tools.host.set_sel(placed.iter().map(|id| cc_m3d::ops::Sel::new("i", *id)).collect());
                        self.print(mt("frame.done", &[("n", &parts.len().to_string())]));
                        let _ = frame.stats.volume;
                    }
                    Err(e) => self.print(mt("frame.err.place", &[("error", &e.to_string())])),
                }
                Some(Ok(()))
            }
            _ => None,
        }
    }

    fn pf_line(&self, d: &PFrameDlg) -> Result<(String, String), String> {
        let (frame, _) = self.pf_build(d)?;
        let s = &frame.stats;
        let u = self.tools.host.model.units.clone();
        let l = |v: f64| cc_m3d::units::format_length(v / 1000.0, &u);
        let line = format!(
            "{} {}",
            mt(
                "frame.size",
                &[
                    ("w", &l(s.width)),
                    ("d", &l(s.depth)),
                    ("h", &l(s.height)),
                    ("v", &format!("{:.1}", s.volume)),
                    ("rd", &l(s.rabbet_depth)),
                    ("rw", &l(s.rabbet_w)),
                    ("rh", &l(s.rabbet_h))
                ]
            ),
            mt(if s.triangles > cc_m3d::pictureframe::GROUP_MAX_TRIS { "frame.mesh" } else { "frame.group" }, &[])
        );
        let mut w = Vec::new();
        let maxo = self.pf_num(&d.max_overhang).unwrap_or(45.0);
        if s.flattened {
            w.push(mt("frame.warn.flat", &[("a", &maxo.round().to_string())]));
        }
        w.push(mt("frame.note.bridge", &[("b", &l(s.bridge))]));
        Ok((line, w.join(" ")))
    }

    pub fn pframe_dialog_ui(&mut self, ctx: &egui::Context, act: &mut Option<String>) {
        let Some(mut d) = self.pframe_dlg.clone() else { return };
        let mut a: Option<String> = None;
        let line = self.pf_line(&d);
        let preview: Vec<[[f64; 3]; 3]> = self
            .pf_build(&d)
            .map(|(_, ps)| {
                ps.iter().flat_map(|p| p.tris.iter().map(|t| t.map(|q| [q[0] + p.dx, q[1] + p.dy, q[2]])).collect::<Vec<_>>()).collect()
            })
            .unwrap_or_default();
        crate::shell::Dialog::new(mt("frame.h", &[]))
            .modeless()
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                    egui::Grid::new("mc-pframe").num_columns(2).show(ui, |ui| {
                        let row = |ui: &mut egui::Ui, label: &str, s: &mut String| {
                            ui.label(label);
                            ui.add(crate::shell::field(s).desired_width(120.0));
                            ui.end_row();
                        };
                        ui.label(mt("frame.paper", &[]));
                        egui::ComboBox::from_id_salt("mc-pf-paper")
                            .selected_text(mt(&format!("frame.paper.{}", d.paper.to_lowercase()), &[]))
                            .show_ui(ui, |ui| {
                                for k in ["custom", "A6", "A5", "A4", "A3", "4x6", "5x7", "8x10"] {
                                    if ui
                                        .selectable_value(
                                            &mut d.paper,
                                            k.to_string(),
                                            mt(&format!("frame.paper.{}", k.to_lowercase()), &[]),
                                        )
                                        .clicked()
                                        && k != "custom"
                                        && let Some(sz) = cc_m3d::pictureframe::paper_size(k)
                                    {
                                        d.pic_w = format!("{} mm", sz[0]);
                                        d.pic_h = format!("{} mm", sz[1]);
                                    }
                                }
                            });
                        ui.end_row();
                        row(ui, &mt("frame.picw", &[]), &mut d.pic_w);
                        row(ui, &mt("frame.pich", &[]), &mut d.pic_h);
                        ui.label(mt("frame.outline", &[]));
                        egui::ComboBox::from_id_salt("mc-pf-outline")
                            .selected_text(mt(&format!("frame.outline.{}", d.outline), &[]))
                            .show_ui(ui, |ui| {
                                for k in cc_m3d::pictureframe::OUTLINES {
                                    ui.selectable_value(&mut d.outline, k.to_string(), mt(&format!("frame.outline.{k}"), &[]));
                                }
                            });
                        ui.end_row();
                        row(ui, &mt("frame.cornerr", &[]), &mut d.corner_r);
                        ui.label(mt("frame.profile", &[]));
                        egui::ComboBox::from_id_salt("mc-pf-profile")
                            .selected_text(mt(&format!("frame.profile.{}", d.profile), &[]))
                            .show_ui(ui, |ui| {
                                for k in cc_m3d::pictureframe::PROFILES {
                                    ui.selectable_value(&mut d.profile, k.to_string(), mt(&format!("frame.profile.{k}"), &[]));
                                }
                            });
                        ui.end_row();
                        row(ui, &mt("frame.mouldw", &[]), &mut d.mould_w);
                        row(ui, &mt("frame.mouldh", &[]), &mut d.mould_h);
                        ui.label(mt("frame.edge", &[]));
                        egui::ComboBox::from_id_salt("mc-pf-edge").selected_text(mt(&format!("frame.edge.{}", d.edge), &[])).show_ui(
                            ui,
                            |ui| {
                                for k in cc_m3d::pictureframe::EDGES {
                                    ui.selectable_value(&mut d.edge, k.to_string(), mt(&format!("frame.edge.{k}"), &[]));
                                }
                            },
                        );
                        ui.end_row();
                        row(ui, &mt("frame.glasst", &[]), &mut d.glass_t);
                        row(ui, &mt("frame.matt", &[]), &mut d.mat_t);
                        row(ui, &mt("frame.backt", &[]), &mut d.back_t);
                        row(ui, &mt("frame.lip", &[]), &mut d.lip);
                        row(ui, &mt("frame.clear", &[]), &mut d.clear);
                        row(ui, &mt("frame.maxover", &[]), &mut d.max_overhang);
                        row(ui, &mt("frame.tabs", &[]), &mut d.tabs);
                        ui.label("");
                        ui.checkbox(&mut d.hang, mt("frame.hang", &[]));
                        ui.end_row();
                        ui.label("");
                        ui.checkbox(&mut d.split, mt("frame.split", &[]));
                        ui.end_row();
                    });
                    crate::mcpreview::draw(ui, "frame", &preview, egui::vec2(300.0, 150.0));
                    match &line {
                        Ok((l, w)) => {
                            ui.label(l);
                            if !w.is_empty() {
                                ui.label(egui::RichText::new(w).small());
                            }
                        }
                        Err(e) => {
                            ui.colored_label(egui::Color32::from_rgb(0xd0, 0x22, 0x3e), pf_error(e));
                        }
                    }
                    ui.label(egui::RichText::new(mt("frame.note", &[])).small());
                });
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::new(mt("app.btn.cancel", &[]))).clicked() {
                        a = Some("pframe-cancel".into());
                    }
                    let ok = line.is_ok();
                    if ui.add_enabled(ok, crate::shell::Btn::primary(mt("frame.apply", &[]))).clicked() {
                        a = Some("pframe-make".into());
                    }
                });
            });
        self.pframe_dlg = Some(d);
        if let Ok(v) = serde_json::to_value(self.pframe_dlg.as_ref()) {
            if !self.ui_prefs.is_object() {
                self.ui_prefs = serde_json::json!({});
            }
            self.ui_prefs["pframe"] = v;
        }
        if a.is_some() {
            *act = a;
        }
    }
}

fn pf_error(e: &str) -> String {
    if e == "num" {
        return mt("frame.err.num", &[("what", &mt("frame.f.picw", &[]))]);
    }
    let code = e.split(':').next().unwrap_or("x").trim();
    let key = format!("frame.err.{code}");
    let msg = mt(&key, &[("error", e)]);
    if msg == key { mt("frame.err.x", &[("error", e)]) } else { msg }
}
