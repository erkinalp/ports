//! Wood joint dialog (0.13 MW.106; wood-joint-dialog.js): the two selected solids that meet, which board gets the
//! tongue (Swap), Kind (Mortise and tenon / Housing / Rebate), the figures for that kind, Fit (gap, bottom gap), a stats
//! line and the replacement of both boards' definitions in one undo step. Open: the SVG picture along the seat's v axis.

use serde_json::{Value, json};

use cc_io_m3d::woodjoint_solid::{JointOpts, joint_solids};

use crate::modelcraft::{ModelView, mt};

#[derive(Clone, Debug)]
pub struct WoodJointDlg {
    pub ids: [f64; 2],
    pub tris_a: Vec<[[f64; 3]; 3]>,
    pub tris_b: Vec<[[f64; 3]; 3]>,
    pub names: [String; 2],
    pub seat: cc_m3d::woodjoint::Seat,
    pub swapped: bool,
    pub kind: String,
    pub shoulders: String,
    pub length: String,
    pub depth: String,
    pub through: bool,
    pub gap: String,
    pub bottom_gap: String,
    pub error: Option<String>,
}

fn nice(v: f64) -> f64 {
    ((v * 1000.0).round() / 1000.0).max(0.001)
}

impl ModelView {
    fn wj_name_of(&self, id: f64) -> String {
        let c = self.tools.host.model.context(&self.tools.host.path);
        let model = &self.tools.host.model;
        let name = |d: &str, iid: f64| -> String {
            model
                .def(d)
                .and_then(|d| d.insts.get(iid))
                .and_then(|i| model.def(&i.def))
                .map(|dd| dd.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| mt("app.solid.a_solid", &[]))
        };
        name(&c.map(|c| c.def).unwrap_or_else(|| "root".into()), id)
    }
    fn wj_len(&self, s: &str) -> Option<f64> {
        self.parse_len(s.trim()).filter(|v| v.is_finite() && *v >= 0.0)
    }
    fn wj_shoulders(&self, s: &str) -> Option<[f64; 4]> {
        let text = s.trim();
        let sep = text.contains(';') || text.contains(',');
        let parts: Vec<&str> = if sep {
            text.split([';', ',']).map(str::trim).filter(|x| !x.is_empty()).collect()
        } else {
            match self.wj_len(text) {
                Some(v) => return Some([v; 4]),
                None => text.split_whitespace().collect(),
            }
        };
        if parts.len() != 4 {
            return None;
        }
        let vals: Vec<Option<f64>> = parts.iter().map(|p| self.wj_len(p)).collect();
        if vals.iter().any(Option::is_none) {
            return None;
        }
        Some([vals[0].unwrap_or(0.0), vals[1].unwrap_or(0.0), vals[2].unwrap_or(0.0), vals[3].unwrap_or(0.0)])
    }

    /// `model.edit=woodjoint` (and `wood-joint`): open the dialog for exactly two selected solid boards. false when the
    /// selection was not a pair or the boards make no seat (the reason has been printed).
    pub fn woodjoint_open(&mut self) -> bool {
        let items: Vec<f64> = self.tools.host.sel.iter().filter(|s| s.t == "i").map(|s| s.id).collect();
        if self.tools.host.sel.len() != 2 || items.len() != 2 || items[0] == items[1] {
            self.print(mt("wj.err.count", &[]));
            return false;
        }
        let path = self.tools.host.path.clone();
        let ctx = self.tools.host.model.context(&path);
        let Some(ctx) = ctx else {
            self.print(mt("wj.err.count", &[]));
            return false;
        };
        for &id in &items {
            if !cc_io_m3d::solids::is_solid(&self.tools.host.model, &ctx.def, id) {
                let name = self.wj_name_of(id);
                self.print(mt("wj.err.solid", &[("name", &name)]));
                return false;
            }
        }
        let (Some(a), Some(b)) = (
            cc_io_m3d::solids::placement_tris(&self.tools.host.model, &ctx.def, items[0]).ok(),
            cc_io_m3d::solids::placement_tris(&self.tools.host.model, &ctx.def, items[1]).ok(),
        ) else {
            self.print(mt("wj.err.count", &[]));
            return false;
        };
        let mut ops = cc_io_m3d::gridbin_bool::ManifoldBool;
        let seat = match cc_m3d::woodjoint::find_seat(&a, &b, &cc_m3d::woodjoint::SeatOpts::default(), Some(&mut ops)) {
            Ok(s) => s,
            Err(code) => {
                self.print(mt(&format!("wj.err.{code}"), &[]));
                return false;
            }
        };
        let s0 = if let Some(r) = seat.rect { (r.u1 - r.u0).min(r.v1 - r.v0) } else { seat.area.sqrt() };
        let th =
            joint_solids(&a, &b, &seat, &JointOpts { kind: "tenon".into(), shoulders: [0.0; 4], through: true, ..JointOpts::default() })
                .map(|j| j.stats.through)
                .unwrap_or(0.0);
        let figures =
            (nice(s0 / 4.0), nice(if th / 2.0 != 0.0 { th / 2.0 } else { s0 }), nice(if th != 0.0 { th / 3.0 } else { s0 / 3.0 }));
        let _ = figures;
        let mm = |v: f64| format!("{v} mm");
        self.woodjoint_dlg = Some(WoodJointDlg {
            ids: [items[0], items[1]],
            tris_a: a,
            tris_b: b,
            names: [self.wj_name_of(items[0]), self.wj_name_of(items[1])],
            seat,
            swapped: false,
            kind: "tenon".into(),
            shoulders: mm(figures.0),
            length: mm(figures.1),
            depth: mm(figures.2),
            through: false,
            gap: mm(0.0),
            bottom_gap: mm(0.0),
            error: None,
        });
        true
    }

    fn wj_opts(&self, d: &WoodJointDlg) -> Result<JointOpts, String> {
        let kind = d.kind.clone();
        let tenon = kind == "tenon";
        let through = tenon && d.through;
        let gap = self.wj_len(&d.gap).ok_or_else(|| "bad".to_string())?;
        let bgap = if through { 0.0 } else { self.wj_len(&d.bottom_gap).ok_or_else(|| "bad".to_string())? };
        let shoulders = if tenon { self.wj_shoulders(&d.shoulders).ok_or_else(|| "bad.shoulders".to_string())? } else { [0.0; 4] };
        let length = if through {
            None
        } else {
            Some(self.wj_len(if tenon { &d.length } else { &d.depth }).filter(|v| *v > 0.0).ok_or_else(|| "bad".to_string())?)
        };
        Ok(JointOpts { kind, shoulders, length, through, gap, bottom_gap: bgap })
    }

    /// The dialog's current joint result and options, or the refusal code/message.
    fn wj_now(&self, d: &WoodJointDlg) -> Result<(cc_io_m3d::woodjoint_solid::Joint, JointOpts), String> {
        let opts = self.wj_opts(d)?;
        joint_solids(&d.tris_a, &d.tris_b, &d.seat, &opts).map(|j| (j, opts)).map_err(|c| c.to_string())
    }

    pub fn woodjoint_act(&mut self, name: &str) -> Option<Result<(), String>> {
        match name {
            "woodjoint" | "wood-joint" => {
                if !self.woodjoint_open() {
                    // the reason was printed; make the failure visible as an action error only when truly unusable
                    return Some(Ok(()));
                }
                Some(Ok(()))
            }
            "woodjoint-cancel" => {
                self.woodjoint_dlg = None;
                Some(Ok(()))
            }
            "woodjoint-swap" => {
                let Some(d) = self.woodjoint_dlg.clone() else { return Some(Ok(())) };
                let mut ops = cc_io_m3d::gridbin_bool::ManifoldBool;
                let want = !d.swapped;
                match cc_m3d::woodjoint::find_seat(
                    &d.tris_a,
                    &d.tris_b,
                    &cc_m3d::woodjoint::SeatOpts { swap: want, eps: None },
                    Some(&mut ops),
                ) {
                    Ok(s) => {
                        if let Some(dd) = self.woodjoint_dlg.as_mut() {
                            dd.seat = s;
                            dd.swapped = want;
                            dd.error = None;
                        }
                    }
                    Err(code) => {
                        if let Some(dd) = self.woodjoint_dlg.as_mut() {
                            dd.error = Some(if code == "no-swap" { "no-swap".into() } else { code.into() });
                        }
                    }
                }
                Some(Ok(()))
            }
            "woodjoint-make" => {
                let Some(d) = self.woodjoint_dlg.clone() else { return Some(Ok(())) };
                let (j, opts) = match self.wj_now(&d) {
                    Ok(x) => x,
                    Err(e) => {
                        if let Some(dd) = self.woodjoint_dlg.as_mut() {
                            dd.error = Some(e);
                        }
                        return Some(Ok(()));
                    }
                };
                let path = self.tools.host.path.clone();
                let ids = d.ids;
                let label = mt("wj.undo", &[]);
                let mut repl_a: Vec<Value> = Vec::new();
                for t in &j.a {
                    repl_a.push(json!([t[0], t[1], t[2]]));
                }
                let mut repl_b: Vec<Value> = Vec::new();
                for t in &j.b {
                    repl_b.push(json!([t[0], t[1], t[2]]));
                }
                let r = self.tools.host.model.change(&label, |m| {
                    for (k, iid) in ids.iter().enumerate() {
                        let tris = if k == 0 { &repl_a } else { &repl_b };
                        let ctx = m.context(&path).ok_or(cc_m3d::Error::Type)?;
                        let base = {
                            let dd = m.def(&ctx.def).ok_or(cc_m3d::Error::Type)?;
                            let inst = dd.insts.get(*iid).ok_or(cc_m3d::Error::Type)?;
                            let nm = m.def(&inst.def).map(|x| x.name.clone()).unwrap_or_else(|| mt("app.solid.a_solid", &[]));
                            let digits = nm.chars().rev().take_while(char::is_ascii_digit).count();
                            let cut = nm.len().saturating_sub(digits);
                            nm.get(..cut).and_then(|s| s.strip_suffix('#')).map(|s| s.trim_end_matches(' ').to_string()).unwrap_or(nm)
                        };
                        let name = m.unique_name(&base);
                        let nd = cc_m3d::mesh::mesh_def(m, tris, Some(&name), "group", &[]);
                        let ctx = m.context(&path).ok_or(cc_m3d::Error::Type)?;
                        let dd = m.def_mut(&ctx.def).ok_or(cc_m3d::Error::Type)?;
                        let inst = dd.insts.get_mut(*iid).ok_or(cc_m3d::Error::Type)?;
                        inst.def = nd;
                        inst.m = cc_m3d::vec::IDENT;
                    }
                    Ok(())
                });
                match r {
                    Ok(()) => {
                        let names = d.names.clone();
                        let tongue_id = if d.seat.tongue == 'a' { ids[0] } else { ids[1] };
                        let host_id = if tongue_id == ids[0] { ids[1] } else { ids[0] };
                        let tongue = if tongue_id == ids[0] { names[0].clone() } else { names[1].clone() };
                        let host = if host_id == ids[0] { names[0].clone() } else { names[1].clone() };
                        let s = &j.stats;
                        let u = self.tools.host.model.units.clone();
                        let l = |v: f64| cc_m3d::units::format_length(v, &u);
                        let fv = |v: f64| {
                            cc_m3d::units::format_volume(
                                v,
                                if matches!(u.as_str(), "ft-in" | "ft" | "yd" | "mi" | "in" | "mil") { "in" } else { "cm" },
                            )
                        };
                        let msg = match opts.kind.as_str() {
                            "tenon" => mt(
                                "wj.done.tenon",
                                &[
                                    ("tongue", &tongue),
                                    ("host", &host),
                                    ("w", &l(s.tongue_width)),
                                    ("h", &l(s.tongue_height)),
                                    ("len", &l(s.length)),
                                ],
                            ),
                            "housing" => mt("wj.done.housing", &[("tongue", &tongue), ("host", &host), ("depth", &l(s.pocket_depth))]),
                            _ => mt("wj.done.rebate", &[("tongue", &tongue), ("host", &host), ("depth", &l(s.pocket_depth))]),
                        };
                        let _ = (fv, s);
                        self.woodjoint_dlg = None;
                        self.after_history();
                        self.tools.host.set_sel(ids.iter().map(|id| cc_m3d::ops::Sel::new("i", *id)).collect());
                        self.print(msg);
                    }
                    Err(_) => {
                        self.print(mt("wj.err.keep", &[]));
                    }
                }
                Some(Ok(()))
            }
            _ => None,
        }
    }

    fn wj_line(&self, d: &WoodJointDlg) -> Result<String, String> {
        let (j, opts) = self.wj_now(d)?;
        let u = self.tools.host.model.units.clone();
        let l = |v: f64| cc_m3d::units::format_length(v, &u);
        let fv = |v: f64| {
            cc_m3d::units::format_volume(v, if matches!(u.as_str(), "ft-in" | "ft" | "yd" | "mi" | "in" | "mil") { "in" } else { "cm" })
        };
        let s = &j.stats;
        let key = if opts.kind == "tenon" {
            "wj.line.tenon"
        } else if opts.kind == "housing" {
            "wj.line.housing"
        } else {
            "wj.line.rebate"
        };
        let mut line = mt(
            key,
            &[
                ("w", &l(s.tongue_width)),
                ("h", &l(s.tongue_height)),
                ("len", &l(s.length)),
                ("depth", &l(s.pocket_depth)),
                ("add", &fv(s.added)),
                ("cut", &fv(s.removed)),
            ],
        );
        if s.inset.is_some() {
            line.push(' ');
            line.push_str(&mt("wj.inset", &[]));
        }
        if d.seat.ambiguous {
            line.push(' ');
            line.push_str(&mt("wj.ambiguous", &[]));
        }
        Ok(line)
    }

    pub fn woodjoint_dialog_ui(&mut self, ctx: &egui::Context, act: &mut Option<String>) {
        let Some(mut d) = self.woodjoint_dlg.clone() else { return };
        let mut a: Option<String> = None;
        let line = self.wj_line(&d);
        crate::shell::Dialog::new(mt("wj.h", &[]))
            .modeless()
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                let tongue_id = if d.seat.tongue == 'a' { d.ids[0] } else { d.ids[1] };
                let tongue = if tongue_id == d.ids[0] { d.names[0].clone() } else { d.names[1].clone() };
                let host = if tongue_id == d.ids[0] { d.names[1].clone() } else { d.names[0].clone() };
                ui.horizontal(|ui| {
                    ui.label(mt("wj.tongue", &[]));
                    ui.label(mt("wj.who", &[("tongue", &tongue), ("host", &host)]));
                    if ui.add(crate::shell::Btn::new(mt("wj.swap", &[]))).clicked() {
                        a = Some("woodjoint-swap".into());
                    }
                });
                egui::Grid::new("mc-wj").num_columns(2).show(ui, |ui| {
                    ui.label(mt("wj.kind", &[]));
                    egui::ComboBox::from_id_salt("mc-wj-kind").selected_text(mt(&format!("wj.kind.{}", d.kind), &[])).show_ui(ui, |ui| {
                        for k in ["tenon", "housing", "rebate"] {
                            ui.selectable_value(&mut d.kind, k.to_string(), mt(&format!("wj.kind.{k}"), &[]));
                        }
                    });
                    ui.end_row();
                    let text_row = |ui: &mut egui::Ui, label: &str, s: &mut String| {
                        ui.label(label);
                        ui.add(crate::shell::field(s).desired_width(140.0));
                        ui.end_row();
                    };
                    text_row(ui, &mt("wj.shoulders", &[]), &mut d.shoulders);
                    text_row(ui, &mt("wj.length", &[]), &mut d.length);
                    text_row(ui, &mt("wj.depth", &[]), &mut d.depth);
                    ui.label("");
                    ui.checkbox(&mut d.through, mt("wj.through", &[]));
                    ui.end_row();
                    text_row(ui, &mt("wj.gap", &[]), &mut d.gap);
                    text_row(ui, &mt("wj.bottomgap", &[]), &mut d.bottom_gap);
                });
                // the two boards seen along the seat's v axis, with the tenon and the pocket when they make
                {
                    let pl = &d.seat.plane;
                    let proj = |tris: &Vec<[[f64; 3]; 3]>| -> (f64, f64, f64, f64) {
                        let (mut n0, mut n1, mut u0, mut u1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
                        for t in tris {
                            for p in t {
                                let q = [p[0] - pl.o[0], p[1] - pl.o[1], p[2] - pl.o[2]];
                                let a = q[0] * pl.n[0] + q[1] * pl.n[1] + q[2] * pl.n[2];
                                let b = q[0] * pl.u[0] + q[1] * pl.u[1] + q[2] * pl.u[2];
                                n0 = n0.min(a);
                                n1 = n1.max(a);
                                u0 = u0.min(b);
                                u1 = u1.max(b);
                            }
                        }
                        (n0, n1, u0, u1)
                    };
                    let (tb, hb) = if d.seat.tongue == 'a' { (&d.tris_a, &d.tris_b) } else { (&d.tris_b, &d.tris_a) };
                    let (tn0, tn1, tu0, tu1) = proj(tb);
                    let (hn0, hn1, hu0, hu1) = proj(hb);
                    let (nl, nh, ul, uh) = (tn0.min(hn0), tn1.max(hn1), tu0.min(hu0), tu1.max(hu1));
                    let sc = (280.0 / (nh - nl).max(1e-9)).min(130.0 / (uh - ul).max(1e-9));
                    let x = |a: f64| 10.0 + (a - nl) * sc;
                    let y = |b: f64| 140.0 - (b - ul) * sc;
                    let (resp, painter) = ui.allocate_painter(egui::vec2(300.0, 150.0), egui::Sense::hover());
                    let o = resp.rect.min;
                    let draw_rect = |painter: &egui::Painter,
                                     a0: f64,
                                     a1: f64,
                                     b0: f64,
                                     b1: f64,
                                     fill: Option<egui::Color32>,
                                     stroke: egui::Color32| {
                        let r = egui::Rect::from_min_max(
                            o + egui::vec2(x(a0) as f32, y(b1) as f32),
                            o + egui::vec2(x(a1) as f32, y(b0) as f32),
                        );
                        if let Some(f) = fill {
                            painter.rect_filled(r, 0.0, f);
                        }
                        painter.rect_stroke(r, 0.0, egui::Stroke::new(1.0, stroke), egui::StrokeKind::Inside);
                    };
                    draw_rect(
                        &painter,
                        hn0,
                        hn1,
                        hu0,
                        hu1,
                        Some(egui::Color32::from_rgb(0xc9, 0xb4, 0x8a)),
                        egui::Color32::from_rgb(0x6b, 0x5a, 0x3a),
                    );
                    draw_rect(
                        &painter,
                        tn0,
                        tn1,
                        tu0,
                        tu1,
                        Some(egui::Color32::from_rgb(0xb3, 0xcd, 0xe0)),
                        egui::Color32::from_rgb(0x2f, 0x5f, 0x80),
                    );
                    if let Ok((j, opts)) = self.wj_now(&d) {
                        let ub = if let Some(r) = d.seat.rect {
                            [r.u0, r.u1]
                        } else {
                            [
                                d.seat.outline.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
                                d.seat.outline.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max),
                            ]
                        };
                        let g = self.wj_len(&d.gap).unwrap_or(0.0);
                        let sh = if opts.kind == "tenon" { self.wj_shoulders(&d.shoulders).unwrap_or([0.0; 4]) } else { [0.0; 4] };
                        let (t0, t1) = if d.seat.rect.is_some() { (ub[0] + sh[3], ub[1] - sh[1]) } else { (ub[0], ub[1]) };
                        draw_rect(&painter, 0.0, j.stats.pocket_depth, t0 - g, t1 + g, None, egui::Color32::from_rgb(0xc0, 0x39, 0x2b));
                        draw_rect(
                            &painter,
                            0.0,
                            j.stats.length,
                            t0,
                            t1,
                            Some(egui::Color32::from_rgb(0x2f, 0x7f, 0xb0)),
                            egui::Color32::from_rgb(0x1b, 0x4d, 0x6b),
                        );
                    }
                }
                if let Some(e) = &d.error {
                    let key = if e == "bad.shoulders" {
                        "wj.bad.shoulders".to_string()
                    } else if e == "bad" {
                        "wj.bad".to_string()
                    } else {
                        format!("wj.err.{e}")
                    };
                    ui.colored_label(egui::Color32::from_rgb(0xd0, 0x22, 0x3e), mt(&key, &[]));
                }
                match &line {
                    Ok(l) => {
                        ui.label(l);
                    }
                    Err(e) => {
                        let key = if e == "bad.shoulders" {
                            "wj.bad.shoulders".to_string()
                        } else if e == "bad" {
                            "wj.bad".to_string()
                        } else if e.starts_with("too-long") {
                            "wj.err.too-long".to_string()
                        } else {
                            format!("wj.err.{e}")
                        };
                        ui.colored_label(egui::Color32::from_rgb(0xd0, 0x22, 0x3e), mt(&key, &[("through", "")]));
                    }
                }
                ui.label(egui::RichText::new(mt("wj.note", &[])).small());
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::new(mt("app.btn.cancel", &[]))).clicked() {
                        a = Some("woodjoint-cancel".into());
                    }
                    if ui.add_enabled(line.is_ok(), crate::shell::Btn::primary(mt("wj.apply", &[]))).clicked() {
                        a = Some("woodjoint-make".into());
                    }
                });
            });
        self.woodjoint_dlg = Some(d);
        if a.is_some() {
            *act = a;
        }
    }
}
