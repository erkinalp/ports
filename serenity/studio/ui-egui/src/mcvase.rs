//! Vase and pot dialog (0.13 MW.101; vase-dialog.js): body, cross-section and top section, twist, pattern, wall, drain
//! holes, foot, saucer and lid; a line of sizes and warnings. OK places the vase (lifted on the saucer), the saucer
//! under it and the lid beside it as groups/meshes in one undo step. Lengths typed in app units, built in millimetres.
//! Open: the drawn-profile editor, outline picking, the turnable preview canvas and localStorage settings.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::modelcraft::{ModelView, mt};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VaseDlg {
    pub body: String,
    pub height: String,
    pub width: String,
    pub foot_w: String,
    pub mouth_w: String,
    pub section: String,
    pub top: String,
    pub sides: String,
    pub rounding: String,
    pub star_pts: String,
    pub star_depth: String,
    pub wave_n: String,
    pub wave_depth: String,
    pub twist: String,
    pub pattern: String,
    pub pat_count: String,
    pub pat_depth: String,
    pub wall_kind: String,
    pub wall_t: String,
    pub floor: String,
    pub hole_mid: bool,
    pub mid_dia: String,
    pub holes: String,
    pub hole_dia: String,
    pub circle: String,
    pub start: String,
    pub foot: bool,
    pub foot_h: String,
    pub inset: String,
    pub saucer: bool,
    pub s_gap: String,
    pub s_rim: String,
    pub lid: bool,
    pub l_gap: String,
    pub l_lip: String,
    pub knob: bool,
    pub points: String,
    pub outline: Option<Vec<[f64; 2]>>,
}
impl Default for VaseDlg {
    fn default() -> Self {
        let mm = |v: f64| format!("{v} mm");
        VaseDlg {
            body: "belly".into(),
            height: mm(120.0),
            width: mm(90.0),
            foot_w: mm(60.0),
            mouth_w: mm(70.0),
            section: "round".into(),
            top: "same".into(),
            sides: "8".into(),
            rounding: "0".into(),
            star_pts: "5".into(),
            star_depth: "0.3".into(),
            wave_n: "6".into(),
            wave_depth: "0.15".into(),
            twist: "0".into(),
            pattern: "none".into(),
            pat_count: "12".into(),
            pat_depth: mm(2.0),
            wall_kind: "hollow".into(),
            wall_t: mm(2.0),
            floor: mm(2.0),
            hole_mid: false,
            mid_dia: mm(12.0),
            holes: "0".into(),
            hole_dia: mm(8.0),
            circle: String::new(),
            start: "0".into(),
            foot: false,
            foot_h: mm(5.0),
            inset: mm(3.0),
            saucer: false,
            s_gap: mm(3.0),
            s_rim: mm(12.0),
            lid: false,
            l_gap: mm(0.4),
            l_lip: mm(8.0),
            knob: false,
            points: "0:0.65 0.35:1 0.75:0.8 1:0.75".into(),
            outline: None,
        }
    }
}

pub struct VasePart {
    pub tris: Vec<[[f64; 3]; 3]>,
    pub name: String,
    pub mesh: bool,
    pub dx: f64,
    pub dz: f64,
}

fn fmt_len(v: f64, u: &str) -> String {
    cc_m3d::units::format_length(v / 1000.0, u)
}

impl ModelView {
    fn vs_len(&self, s: &str) -> Result<f64, String> {
        self.parse_len(s.trim()).map(|v| v * 1000.0).filter(|v| v.is_finite() && *v >= 0.0).ok_or_else(|| "num".to_string())
    }
    fn vs_num(&self, s: &str) -> Result<f64, String> {
        s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| "num".to_string())
    }
    fn vs_so(&self, kind: &str, d: &VaseDlg) -> Result<Value, String> {
        Ok(match kind {
            "polygon" => json!({"sides": self.vs_num(&d.sides)?, "rounding": self.vs_num(&d.rounding)?.clamp(0.0, 1.0)}),
            "star" => json!({"points": self.vs_num(&d.star_pts)?, "depth": self.vs_num(&d.star_depth)?}),
            "wave" => json!({"count": self.vs_num(&d.wave_n)?, "depth": self.vs_num(&d.wave_depth)?.min(0.9)}),
            "outline" => {
                let pts = d.outline.as_ref().ok_or_else(|| "nooutline".to_string())?;
                json!({"points": pts})
            }
            _ => json!({}),
        })
    }
    fn vs_opts(&self, d: &VaseDlg) -> Result<cc_m3d::vase::VaseOpts, String> {
        let body = d.body.clone();
        let section = d.section.clone();
        let top = if d.top == "same" { section.clone() } else { d.top.clone() };
        let mut o = cc_m3d::vase::VaseOpts {
            body: body.clone(),
            width: self.vs_len(&d.width)?,
            height: self.vs_len(&d.height)?,
            foot_w: Some(self.vs_len(&d.foot_w)?),
            mouth_w: Some(self.vs_len(&d.mouth_w)?),
            wall: if d.wall_kind == "solid" { 2.0 } else { self.vs_len(&d.wall_t)? },
            floor: self.vs_len(&d.floor)?,
            rows: 40.0,
            n: 96.0,
            section: section.clone(),
            section_opt: self.vs_so(&section, d)?,
            top: top.clone(),
            top_opt: self.vs_so(&top, d)?,
            twist: self.vs_num(&d.twist)?,
            pattern: d.pattern.clone(),
            pat_count: self.vs_num(&d.pat_count)?,
            pat_depth: self.vs_len(&d.pat_depth)?,
            foot_height: if d.foot { self.vs_len(&d.foot_h)? } else { 0.0 },
            foot_inset: if d.foot { self.vs_len(&d.inset)? } else { 0.0 },
            hollow: d.wall_kind != "solid",
            points: if body == "drawn" {
                d.points
                    .split_whitespace()
                    .map(|q| {
                        let (f, r) = q.split_once(':').unwrap_or(("", ""));
                        Some([f.parse::<f64>().ok()?, r.parse::<f64>().ok()?])
                    })
                    .collect::<Option<Vec<_>>>()
                    .ok_or_else(|| "profile".to_string())?
            } else {
                Vec::new()
            },
            holes: Value::Null,
            holes_plan_only: false,
        };
        let h = o.height;
        o.rows = (h / 3.0 / 20.0).round().max(1.0) * 20.0;
        o.rows = o.rows.max(20.0).min(80.0);
        if o.hollow {
            let cnt = self.vs_num(&d.holes)?.round();
            if cnt > 25.0 || cnt < 0.0 {
                return Err("holes25".into());
            }
            if d.hole_mid || cnt > 0.0 {
                let circle = if d.circle.trim().is_empty() { 0.0 } else { self.vs_len(&d.circle)? };
                o.holes = json!({
                    "mid": d.hole_mid,
                    "midDia": if d.hole_mid { self.vs_len(&d.mid_dia)? } else { 0.0 },
                    "count": cnt,
                    "dia": if cnt > 0.0 { self.vs_len(&d.hole_dia)? } else { 0.0 },
                    "circle": circle,
                    "start": self.vs_num(&d.start)?,
                });
            }
        }
        Ok(o)
    }

    /// The vase, its saucer (under it) and its lid (beside it) as the dialog would place them.
    pub fn vase_build(&self, d: &VaseDlg) -> Result<(Vec<VasePart>, cc_m3d::vase::VaseStats), String> {
        let o = self.vs_opts(d)?;
        let mut ops = cc_io_m3d::gridbin_bool::ManifoldBool;
        let vase = cc_m3d::vase::vase_solid(&o, Some(&mut ops)).map_err(|e| e.to_string())?;
        let thick = if o.wall >= 0.4 { o.wall } else { 2.0 };
        let mut parts: Vec<VasePart> = Vec::new();
        let lift = if d.saucer {
            let s = cc_m3d::vase::saucer_solid(
                &vase,
                &cc_m3d::vase::SaucerOpts {
                    gap: self.vs_len(&d.s_gap)?,
                    rim: self.vs_len(&d.s_rim)?,
                    wall: thick,
                    floor: o.floor,
                    flare: None,
                },
            )
            .map_err(|e| e.to_string())?;
            let floor = s.stats.floor;
            let mesh = s.stats.triangles > cc_m3d::vase::GROUP_MAX_TRIS;
            parts.push(VasePart { tris: s.tris, name: mt("vase.name.saucer", &[]), mesh, dx: 0.0, dz: 0.0 });
            floor
        } else {
            0.0
        };
        let w_max = if d.saucer {
            vase.stats.width.max(parts.first().map_or(0.0, |p| {
                p.tris.iter().flatten().map(|q| q[0]).fold(f64::NEG_INFINITY, f64::max)
                    - p.tris.iter().flatten().map(|q| q[0]).fold(f64::INFINITY, f64::min)
            }))
        } else {
            vase.stats.width
        };
        parts.push(VasePart {
            tris: vase.tris.clone(),
            name: mt("vase.name", &[]),
            mesh: vase.stats.triangles > cc_m3d::vase::GROUP_MAX_TRIS,
            dx: 0.0,
            dz: lift,
        });
        if d.lid && vase.rings.hollow {
            let lid = cc_m3d::vase::lid_solid(
                &vase,
                &cc_m3d::vase::LidOpts {
                    gap: self.vs_len(&d.l_gap)?,
                    lip_depth: self.vs_len(&d.l_lip)?,
                    cap: thick.max(2.0),
                    knob: d.knob,
                    knob_dia: 16.0f64.min(self.vs_len(&d.mouth_w)? * 0.5),
                    knob_height: 10.0,
                },
            )
            .map_err(|e| e.to_string())?;
            parts.push(VasePart {
                tris: lid.tris,
                name: mt("vase.name.lid", &[]),
                mesh: lid.stats.triangles > cc_m3d::vase::GROUP_MAX_TRIS,
                dx: w_max / 2.0 + lid.stats.width / 2.0 + 15.0,
                dz: 0.0,
            });
        }
        Ok((parts, vase.stats.clone()))
    }

    pub fn vase_act(&mut self, name: &str) -> Option<Result<(), String>> {
        match name {
            "vase" => {
                let d = self.ui_prefs.get("vase").and_then(|v| serde_json::from_value::<VaseDlg>(v.clone()).ok()).unwrap_or_default();
                self.vase_dlg = Some(d);
                Some(Ok(()))
            }
            "vase-cancel" => {
                self.vase_dlg = None;
                Some(Ok(()))
            }
            "vase-pick-outline" => {
                let Some(d) = self.vase_dlg.as_mut() else { return Some(Ok(())) };
                let path = self.tools.host.path.clone();
                let ctx = self.tools.host.model.context(&path);
                let faces: Vec<f64> = self.tools.host.sel.iter().filter(|s| s.t == "f").map(|s| s.id).collect();
                let mut pts: Option<Vec<[f64; 2]>> = None;
                if faces.len() == 1
                    && let Some(c) = &ctx
                    && let Some(dd) = self.tools.host.model.def(&c.def)
                    && let Some(f) = dd.faces.get(faces[0])
                    && let Some(l) = f.loops.first()
                {
                    let p: Vec<[f64; 2]> = l
                        .iter()
                        .map(|v| {
                            let q = dd.v(*v);
                            [q[0] * 1000.0, q[1] * 1000.0]
                        })
                        .collect();
                    if p.len() >= 3 {
                        pts = Some(p);
                    }
                }
                match pts {
                    Some(p) => {
                        d.outline = Some(p);
                        d.section = "outline".into();
                    }
                    None => {
                        self.print(mt("vase.err.pickfail", &[]));
                        return Some(Ok(()));
                    }
                }
                Some(Ok(()))
            }
            "vase-make" => {
                let Some(d) = self.vase_dlg.clone() else { return Some(Ok(())) };
                let (parts, _) = match self.vase_build(&d) {
                    Ok(x) => x,
                    Err(e) => {
                        self.print(vase_error(&e));
                        return Some(Ok(()));
                    }
                };
                let path = self.tools.host.path.clone();
                let mut placed: Vec<f64> = Vec::new();
                let label = mt("vase.undo", &[]);
                let r = self.tools.host.model.change(&label, |m| {
                    for part in &parts {
                        let polys: Vec<Value> = part
                            .tris
                            .iter()
                            .map(|t| {
                                json!([
                                    [t[0][0] + part.dx, t[0][1], t[0][2] + part.dz],
                                    [t[1][0] + part.dx, t[1][1], t[1][2] + part.dz],
                                    [t[2][0] + part.dx, t[2][1], t[2][2] + part.dz]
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
                        self.vase_dlg = None;
                        self.after_history();
                        self.tools.host.set_sel(placed.iter().map(|id| cc_m3d::ops::Sel::new("i", *id)).collect());
                        self.print(mt("vase.done", &[("n", &parts.len().to_string())]));
                    }
                    Err(e) => self.print(mt("vase.err.place", &[("error", &e.to_string())])),
                }
                Some(Ok(()))
            }
            _ => None,
        }
    }

    fn vase_line(&self, d: &VaseDlg) -> Result<(String, String), String> {
        let (parts, s) = self.vase_build(d)?;
        let u = self.tools.host.model.units.clone();
        let l = |v: f64| fmt_len(v, &u);
        let mut line = format!(
            "{} {} {}",
            mt(
                "vase.size",
                &[
                    ("w", &l(s.width)),
                    ("d", &l(s.depth)),
                    ("h", &l(s.height)),
                    ("n", &s.triangles.to_string()),
                    ("v", &format!("{:.1}", s.volume))
                ]
            ),
            match s.thinnest {
                Some(t) => mt("vase.thin", &[("t", &format!("{t:.2}"))]),
                None => mt("vase.solidtop", &[]),
            },
            mt("vase.over", &[("a", &s.overhang.round().to_string())]),
        );
        line.push(' ');
        line.push_str(&mt(if s.triangles > cc_m3d::vase::GROUP_MAX_TRIS { "vase.mesh" } else { "vase.group" }, &[]));
        let mut w: Vec<String> = Vec::new();
        if let Some(t) = s.thinnest {
            if t < 0.8 {
                w.push(mt("vase.warn.thin", &[("t", &format!("{t:.2}"))]));
            }
        }
        if s.overhang > 50.0 {
            w.push(mt("vase.warn.over", &[("a", &s.overhang.round().to_string())]));
        }
        if s.held {
            w.push(mt("vase.warn.held", &[]));
        }
        let _ = parts;
        Ok((line, w.join(" ")))
    }

    pub fn vase_dialog_ui(&mut self, ctx: &egui::Context, act: &mut Option<String>) {
        let Some(mut d) = self.vase_dlg.clone() else { return };
        let mut a: Option<String> = None;
        let line = self.vase_line(&d);
        let preview: Vec<[[f64; 3]; 3]> = self
            .vase_build(&d)
            .map(|(ps, _)| {
                ps.iter().flat_map(|p| p.tris.iter().map(|t| t.map(|q| [q[0] + p.dx, q[1], q[2] + p.dz])).collect::<Vec<_>>()).collect()
            })
            .unwrap_or_default();
        crate::shell::Dialog::new(mt("vase.h", &[]))
            .modeless()
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                    egui::Grid::new("mc-vase").num_columns(2).show(ui, |ui| {
                        let text_row = |ui: &mut egui::Ui, label: &str, s: &mut String| {
                            ui.label(label);
                            ui.add(crate::shell::field(s).desired_width(120.0));
                            ui.end_row();
                        };
                        let combo = |ui: &mut egui::Ui, label: &str, id: &str, val: &mut String, keys: &[&str], pre: &str| {
                            ui.label(mt(label, &[]));
                            egui::ComboBox::from_id_salt(id).selected_text(mt(&format!("{pre}{}", val), &[])).show_ui(ui, |ui| {
                                for k in keys {
                                    ui.selectable_value(val, k.to_string(), mt(&format!("{pre}{k}"), &[]));
                                }
                            });
                            ui.end_row();
                        };
                        combo(ui, "vase.body", "mc-v-body", &mut d.body, cc_m3d::vase::BODIES, "vase.body.");
                        if d.body == "drawn" {
                            let mut pts = parse_points(&d.points);
                            draw_profile_canvas(ui, &mut pts);
                            ui.end_row();
                            d.points = fmt_points(&pts);
                            ui.label(mt("vase.draw.note", &[]));
                            ui.end_row();
                        }
                        text_row(ui, &mt("vase.height", &[]), &mut d.height);
                        text_row(ui, &mt("vase.width", &[]), &mut d.width);
                        text_row(ui, &mt("vase.footw", &[]), &mut d.foot_w);
                        text_row(ui, &mt("vase.mouthw", &[]), &mut d.mouth_w);
                        if d.body == "drawn" {
                            text_row(ui, &mt("vase.draw", &[]), &mut d.points);
                        }
                        ui.label(mt("vase.outline", &[]));
                        ui.horizontal(|ui| {
                            if ui.add(crate::shell::Btn::new(mt("vase.pick", &[]))).clicked() {
                                a = Some("vase-pick-outline".into());
                            }
                            let have = d
                                .outline
                                .as_ref()
                                .map_or_else(|| mt("vase.outline.none", &[]), |p| mt("vase.outline.have", &[("n", &p.len().to_string())]));
                            ui.label(egui::RichText::new(have).small());
                        });
                        ui.end_row();
                        combo(ui, "vase.section", "mc-v-sec", &mut d.section, cc_m3d::vase::SECTIONS, "vase.sec.");
                        combo(ui, "vase.top", "mc-v-top", &mut d.top, &["same", "round", "polygon", "star", "wave"], "vase.top.");
                        text_row(ui, &mt("vase.sides", &[]), &mut d.sides);
                        text_row(ui, &mt("vase.rounding", &[]), &mut d.rounding);
                        text_row(ui, &mt("vase.starpts", &[]), &mut d.star_pts);
                        text_row(ui, &mt("vase.stardepth", &[]), &mut d.star_depth);
                        text_row(ui, &mt("vase.waven", &[]), &mut d.wave_n);
                        text_row(ui, &mt("vase.wavedepth", &[]), &mut d.wave_depth);
                        text_row(ui, &mt("vase.twist", &[]), &mut d.twist);
                        combo(ui, "vase.pattern", "mc-v-pat", &mut d.pattern, cc_m3d::vase::PATTERNS, "vase.pat.");
                        text_row(ui, &mt("vase.patcount", &[]), &mut d.pat_count);
                        text_row(ui, &mt("vase.patdepth", &[]), &mut d.pat_depth);
                        combo(ui, "vase.wallkind", "mc-v-wall", &mut d.wall_kind, &["hollow", "solid"], "vase.wall.");
                        text_row(ui, &mt("vase.wallt", &[]), &mut d.wall_t);
                        text_row(ui, &mt("vase.floor", &[]), &mut d.floor);
                        ui.label("");
                        ui.checkbox(&mut d.hole_mid, mt("vase.holemid", &[]));
                        ui.end_row();
                        text_row(ui, &mt("vase.middia", &[]), &mut d.mid_dia);
                        text_row(ui, &mt("vase.holes", &[]), &mut d.holes);
                        text_row(ui, &mt("vase.holedia", &[]), &mut d.hole_dia);
                        text_row(ui, &mt("vase.circle", &[]), &mut d.circle);
                        text_row(ui, &mt("vase.start", &[]), &mut d.start);
                        ui.label("");
                        ui.checkbox(&mut d.foot, mt("vase.foot", &[]));
                        ui.end_row();
                        text_row(ui, &mt("vase.footh", &[]), &mut d.foot_h);
                        text_row(ui, &mt("vase.inset", &[]), &mut d.inset);
                        ui.label("");
                        ui.checkbox(&mut d.saucer, mt("vase.saucer", &[]));
                        ui.end_row();
                        text_row(ui, &mt("vase.sgap", &[]), &mut d.s_gap);
                        text_row(ui, &mt("vase.srim", &[]), &mut d.s_rim);
                        ui.label("");
                        ui.checkbox(&mut d.lid, mt("vase.lid", &[]));
                        ui.end_row();
                        text_row(ui, &mt("vase.lgap", &[]), &mut d.l_gap);
                        text_row(ui, &mt("vase.llip", &[]), &mut d.l_lip);
                        ui.label("");
                        ui.checkbox(&mut d.knob, mt("vase.knob", &[]));
                        ui.end_row();
                    });
                    crate::mcpreview::draw(ui, "vase", &preview, egui::vec2(300.0, 150.0));
                    match &line {
                        Ok((l, w)) => {
                            ui.label(l);
                            if !w.is_empty() {
                                ui.label(egui::RichText::new(w).small());
                            }
                        }
                        Err(e) => {
                            ui.colored_label(egui::Color32::from_rgb(0xd0, 0x22, 0x3e), vase_error(e));
                        }
                    }
                    ui.label(egui::RichText::new(mt("vase.note", &[])).small());
                });
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::new(mt("app.btn.cancel", &[]))).clicked() {
                        a = Some("vase-cancel".into());
                    }
                    if ui.add_enabled(line.is_ok(), crate::shell::Btn::primary(mt("vase.apply", &[]))).clicked() {
                        a = Some("vase-make".into());
                    }
                });
            });
        self.vase_dlg = Some(d);
        if let Ok(v) = serde_json::to_value(self.vase_dlg.as_ref()) {
            if !self.ui_prefs.is_object() {
                self.ui_prefs = serde_json::json!({});
            }
            self.ui_prefs["vase"] = v;
        }
        if a.is_some() {
            *act = a;
        }
    }
}

fn vase_error(e: &str) -> String {
    if e == "num" {
        return mt("vase.err.num", &[("what", &mt("vase.f.height", &[]))]);
    }
    let first = e.split(':').next().unwrap_or("x").trim();
    let key = format!("vase.err.{}", first.replace('-', ""));
    let msg = mt(&key, &[("error", e)]);
    if msg == key { mt("vase.err.x", &[("error", e)]) } else { msg }
}

fn parse_points(s: &str) -> Vec<[f64; 2]> {
    s.split_whitespace()
        .filter_map(|q| {
            let (f, r) = q.split_once(':')?;
            Some([f.parse::<f64>().ok()?, r.parse::<f64>().ok()?])
        })
        .collect()
}
fn fmt_points(p: &[[f64; 2]]) -> String {
    p.iter()
        .map(|q| {
            let f = format!("{:.3}", q[0]);
            let r = format!("{:.3}", q[1]);
            format!("{}:{}", f.trim_end_matches('0').trim_end_matches('.'), r.trim_end_matches('0').trim_end_matches('.'))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn nearest_point(points: &[[f64; 2]], p: egui::Pos2, x: &dyn Fn(f64) -> f32, y: &dyn Fn(f64) -> f32) -> Option<usize> {
    let mut best: Option<usize> = None;
    let mut bd = 10.0_f32;
    for (i, q) in points.iter().enumerate() {
        let d = (x(q[1]) - p.x).hypot(y(q[0]) - p.y);
        if d < bd {
            bd = d;
            best = Some(i);
        }
    }
    best
}

/// The drawn-profile canvas: drag a point, double-click a point to remove it (never under 3 points).
fn draw_profile_canvas(ui: &mut egui::Ui, points: &mut Vec<[f64; 2]>) {
    let (resp, painter) = ui.allocate_painter(egui::vec2(220.0, 200.0), egui::Sense::click_and_drag());
    let r = resp.rect;
    painter.rect_filled(r, 2.0, egui::Color32::from_rgb(0xf4, 0xf4, 0xf4));
    painter.rect_stroke(r, 2.0, egui::Stroke::new(1.0, egui::Color32::from_rgb(0x88, 0x88, 0x88)), egui::StrokeKind::Inside);
    let pad = 8.0_f32;
    let w = r.width() - 2.0 * pad;
    let h = r.height() - 2.0 * pad;
    let x = |rr: f64| r.min.x + pad + rr as f32 * w;
    let y = |f: f64| r.max.y - pad - f as f32 * h;
    painter.line_segment(
        [egui::Pos2::new(r.min.x + pad, r.max.y - pad), egui::Pos2::new(r.max.x - pad, r.max.y - pad)],
        egui::Stroke::new(1.0, egui::Color32::from_rgb(0xaa, 0xaa, 0xaa)),
    );
    painter.line_segment(
        [egui::Pos2::new(r.min.x + pad, r.min.y + pad), egui::Pos2::new(r.min.x + pad, r.max.y - pad)],
        egui::Stroke::new(1.0, egui::Color32::from_rgb(0xaa, 0xaa, 0xaa)),
    );
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(core::cmp::Ordering::Equal));
    for i in 1..sorted.len() {
        let a = sorted[i - 1];
        let b = sorted[i];
        painter.line_segment(
            [egui::Pos2::new(x(a[1]), y(a[0])), egui::Pos2::new(x(b[1]), y(b[0]))],
            egui::Stroke::new(1.5, egui::Color32::from_rgb(0x2f, 0x7f, 0xb0)),
        );
    }
    for p in points.iter() {
        painter.circle_filled(egui::Pos2::new(x(p[1]), y(p[0])), 4.0, egui::Color32::from_rgb(0x1b, 0x4d, 0x6b));
    }
    let _ = sorted;
    let pointer = resp.interact_pointer_pos();
    let state_id = egui::Id::unique("mc-vase-draw-drag");
    let mut drag: Option<usize> = ui.data(|d| d.get_temp::<i64>(state_id)).map(|i| i as usize);
    if resp.drag_started()
        && let Some(p) = pointer
    {
        drag = nearest_point(points, p, &x, &y);
    }
    if resp.dragged()
        && let (Some(i), Some(p)) = (drag, pointer)
    {
        let n = points.len();
        let is_end = i == 0 || i + 1 == n;
        let f = ((r.max.y - pad - p.y) / h).clamp(0.0, 1.0) as f64;
        let rr = ((p.x - (r.min.x + pad)) / w).clamp(0.0, 1.0) as f64;
        if let Some(q) = points.get_mut(i) {
            q[1] = rr;
            if !is_end {
                q[0] = f;
            }
        }
    }
    if resp.drag_stopped() {
        drag = None;
    }
    if resp.double_clicked() {
        if let Some(p) = pointer
            && points.len() > 3
            && let Some(i) = nearest_point(points, p, &x, &y)
        {
            points.remove(i);
        }
        drag = None;
    } else if resp.clicked()
        && let Some(p) = pointer
        && points.len() < 12
        && nearest_point(points, p, &x, &y).is_none()
    {
        // a click on the line adds a point there (between its two sorted neighbours)
        let f = ((r.max.y - pad - p.y) / h).clamp(0.0, 1.0) as f64;
        let mut sp = points.clone();
        sp.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(core::cmp::Ordering::Equal));
        for k in 0..sp.len().saturating_sub(1) {
            let (a, b) = (sp[k], sp[k + 1]);
            if f >= a[0] && f <= b[0] {
                let w0 = (f - a[0]) / ((b[0] - a[0]).max(1e-9));
                let rr = a[1] + w0 * (b[1] - a[1]);
                if (x(rr) - p.x).abs() < 12.0 {
                    points.push([f, rr]);
                }
                break;
            }
        }
    }
    ui.data_mut(|d| d.insert_temp(state_id, drag.map_or(-1i64, |i| i as i64)));
}
