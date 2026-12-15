//! Grid bin and baseplate dialog (0.13 MW.102; grid-bin-dialog.js): what to make (Bin, Open box, Baseplate), the fields
//! of that kind, a Fit page, the size line and Make. Each solid is placed as its own group (or mesh over the group
//! triangle cap) in one undo step; lengths are typed in the app's units and built in millimetres. Open: the turnable
//! preview/plan canvases and the saved settings (the JS keeps them in localStorage).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::modelcraft::{ModelView, mt};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GridBinDlg {
    pub kind: String,
    pub u: String,
    pub v: String,
    pub n: String,
    pub open_h: String,
    pub lip: bool,
    pub nx: String,
    pub ny: String,
    pub wall: String,
    pub divider: String,
    pub floor: String,
    pub scoop: bool,
    pub shelf: bool,
    pub holes: String,
    pub plate_mode: String,
    pub plate_floor: String,
    pub margin: String,
    pub split: bool,
    /// 0.14 MW.474 (plate-pieces-mc.js pref): one piece in the middle of a print plate of its own
    #[serde(default)]
    pub per_plate: bool,
    pub bed_w: String,
    pub bed_d: String,
    pub tabs: bool,
    pub tab_gap: String,
    pub clearance: String,
    pub magnet_d: String,
    pub magnet_h: String,
    pub screw_d: String,
    pub screw_h: String,
    pub page: String,
}
impl Default for GridBinDlg {
    fn default() -> Self {
        let g = cc_m3d::gridbin::GRID;
        let mm = |v: f64| mm_txt(v);
        GridBinDlg {
            kind: "bin".into(),
            u: "2".into(),
            v: "1".into(),
            n: "3".into(),
            open_h: mm(30.0),
            lip: true,
            nx: "1".into(),
            ny: "1".into(),
            wall: mm(g.wall),
            divider: mm(g.divider),
            floor: mm(g.floor),
            scoop: false,
            shelf: false,
            holes: "none".into(),
            plate_mode: "plain".into(),
            plate_floor: mm(g.plate_floor),
            margin: mm(g.margin),
            split: false,
            per_plate: false,
            bed_w: mm(220.0),
            bed_d: mm(220.0),
            tabs: true,
            tab_gap: mm(g.tab_gap),
            clearance: mm(g.clearance),
            magnet_d: mm(g.magnet_d),
            magnet_h: mm(g.magnet_h),
            screw_d: mm(g.screw_d),
            screw_h: mm(g.screw_h),
            page: "make".into(),
        }
    }
}

fn mm_txt(v: f64) -> String {
    let s = format!("{:.4}", v);
    let t = s.trim_end_matches('0').trim_end_matches('.');
    format!("{} mm", if t.is_empty() { "0" } else { t })
}

/// One solid to place: its triangles (already shifted apart for a baseplate's pieces), name, and whether it is a mesh.
#[derive(Clone)]
pub struct GridPart {
    pub tris: Vec<[[f64; 3]; 3]>,
    pub name: String,
    pub mesh: bool,
}

impl ModelView {
    fn gb_len(&self, s: &str) -> Option<f64> {
        // the JS types a length in the app's units and builds in mm
        self.parse_len(s.trim()).map(|v| v * 1000.0).filter(|v| v.is_finite() && *v >= 0.0)
    }
    fn gb_num(&self, s: &str) -> Option<f64> {
        s.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite())
    }
    fn gb_int(&self, s: &str) -> Option<i64> {
        self.gb_num(s).map(|v| v.round() as i64)
    }
    fn gb_opts(&self, d: &GridBinDlg) -> Result<(String, Value), String> {
        let fit = json!({
            "clearance": self.gb_len(&d.clearance).ok_or("clearance")?,
            "magnetD": self.gb_len(&d.magnet_d).ok_or("magnetD")?,
            "magnetH": self.gb_len(&d.magnet_h).ok_or("magnetH")?,
            "screwD": self.gb_len(&d.screw_d).ok_or("screwD")?,
            "screwH": self.gb_len(&d.screw_h).ok_or("screwH")?,
        });
        let u = self.gb_int(&d.u).ok_or("u")?;
        let v = self.gb_int(&d.v).ok_or("v")?;
        if d.kind == "plate" {
            let mut o = json!({"u": u, "v": v, "margin": self.gb_len(&d.margin).ok_or("margin")?, "fit": fit, "tabs": d.tabs, "tabGap": self.gb_len(&d.tab_gap).ok_or("tabGap")?});
            let mode = d.plate_mode.as_str();
            if mode != "plain" {
                o["floor"] = json!(self.gb_len(&d.plate_floor).ok_or("plateFloor")?);
                o["holes"] = json!(mode);
            }
            if d.split {
                o["bed"] = json!({"w": self.gb_len(&d.bed_w).ok_or("bedW")?, "d": self.gb_len(&d.bed_d).ok_or("bedD")?});
            }
            return Ok(("plate".into(), o));
        }
        let mut o = json!({"kind": d.kind, "u": u, "v": v, "wall": self.gb_len(&d.wall).ok_or("wall")?, "floor": self.gb_len(&d.floor).ok_or("floor")?, "holes": d.holes, "fit": fit});
        if d.kind == "bin" {
            o["n"] = json!(self.gb_int(&d.n).ok_or("n")?);
            o["lip"] = json!(d.lip);
            o["nx"] = json!(self.gb_int(&d.nx).ok_or("nx")?);
            o["ny"] = json!(self.gb_int(&d.ny).ok_or("ny")?);
            o["divider"] = json!(self.gb_len(&d.divider).ok_or("divider")?);
            o["scoop"] = json!(d.scoop);
            o["shelf"] = json!(d.shelf);
        } else {
            o["height"] = json!(self.gb_len(&d.open_h).ok_or("openH")?);
        }
        Ok((d.kind.clone(), o))
    }

    /// The solids the dialog would place: one bin/open box or the baseplate pieces laid 15 mm apart.
    /// The plates already holding something (ps-plates.js usedPlates): placements in the open context whose centre
    /// falls on a bed-sized plate, counted from the left. Boxes are model metres, the bed mm.
    fn gb_used_plates(&self, bed_w: f64, bed_d: f64) -> usize {
        let Some(ctx) = self.tools.host.model.context(&self.tools.host.path) else { return 0 };
        let Some(dd) = self.tools.host.model.def(&ctx.def) else { return 0 };
        let step = bed_w + (bed_w * 0.2).round().max(30.0);
        let mut n = 0usize;
        for inst in dd.insts.values() {
            if inst.hidden {
                continue;
            }
            let Some(bb) = self.tools.host.model.bbox(&inst.def, &inst.m) else { continue };
            let cx = (bb.min[0] + bb.max[0]) / 2.0 * 1000.0;
            let cy = (bb.min[1] + bb.max[1]) / 2.0 * 1000.0;
            if cy < -0.01 || cy > bed_d + 0.01 {
                continue;
            }
            let i = ((cx + 0.01) / step).floor();
            if i >= 0.0 && i < 100.0 && cx - i * step <= bed_w + 0.01 {
                n = n.max(i as usize + 1);
            }
        }
        n
    }

    /// `stageBed(docData, fallback)` of plate-pieces-mc.js: the kept print3d plates bed when the model has one within
    /// 10–5000 mm, else the dialog's bed. The live print stage itself is not ported.
    fn gb_stage_bed(&self, fbw: f64, fbd: f64) -> (f64, f64) {
        if let Some(b) = self.tools.host.model.addons.get("print3d").and_then(|p| p.get("plates")).and_then(|p| p.get("bed"))
            && let Some(a) = b.as_array()
            && a.len() >= 2
            && let (Some(w), Some(d)) = (a[0].as_f64(), a[1].as_f64())
            && (10.0..=5000.0).contains(&w)
            && (10.0..=5000.0).contains(&d)
        {
            return (w, d);
        }
        (fbw, fbd)
    }

    pub fn gridbin_build(&self, d: &GridBinDlg) -> Result<Vec<GridPart>, String> {
        let (kind, o) = self.gb_opts(d)?;
        let mut ops = cc_io_m3d::gridbin_bool::ManifoldBool;
        if kind == "plate" {
            let pcs = cc_m3d::gridbin::baseplate_solids(&o, Some(&mut ops)).map_err(|e| e.to_string())?;
            let n = pcs.len();
            let mut out = Vec::new();
            for (i, p) in pcs.iter().enumerate() {
                let (dx, dy) = (p.index[0] as f64 * 15.0, p.index[1] as f64 * 15.0);
                let tris = p.tris.iter().map(|t| t.map(|q| [q[0] + dx, q[1] + dy, q[2]])).collect();
                let name = if n == 1 {
                    mt("gridbin.name.plate", &[])
                } else {
                    mt("gridbin.name.piece", &[("i", &(i + 1).to_string()), ("n", &n.to_string())])
                };
                out.push(GridPart { tris, name, mesh: p.stats.triangles > cc_m3d::gridbin::GROUP_MAX_TRIS });
            }
            Ok(out)
        } else {
            let r = cc_m3d::gridbin::bin_solid(&o, Some(&mut ops)).map_err(|e| e.to_string())?;
            let name = mt(if kind == "open" { "gridbin.name.open" } else { "gridbin.name.bin" }, &[]);
            Ok(vec![GridPart { tris: r.tris.clone(), name, mesh: r.stats.triangles > cc_m3d::gridbin::GROUP_MAX_TRIS }])
        }
    }

    /// `model.edit=gridbin` and its actions: gridbin (open), gridbin-cancel, gridbin-make.
    pub fn gridbin_act(&mut self, name: &str) -> Option<Result<(), String>> {
        match name {
            "gridbin" => {
                let d = self.ui_prefs.get("gridbin").and_then(|v| serde_json::from_value::<GridBinDlg>(v.clone()).ok()).unwrap_or_default();
                self.grid_bin_dlg = Some(d);
                Some(Ok(()))
            }
            "gridbin-cancel" => {
                self.grid_bin_dlg = None;
                Some(Ok(()))
            }
            "gridbin-make" => {
                let Some(d) = self.grid_bin_dlg.clone() else { return Some(Ok(())) };
                let mut parts = match self.gridbin_build(&d) {
                    Ok(p) => p,
                    Err(e) => {
                        self.print(e);
                        return Some(Ok(()));
                    }
                };
                let mut plate_keep: Option<(f64, f64, f64)> = None;
                if d.per_plate && d.split {
                    let Some(fbw) = self.gb_len(&d.bed_w) else {
                        self.print(mt("gridbin.err.bedw", &[]));
                        return Some(Ok(()));
                    };
                    let Some(fbd) = self.gb_len(&d.bed_d) else {
                        self.print(mt("gridbin.err.bedd", &[]));
                        return Some(Ok(()));
                    };
                    let (bw, bd) = self.gb_stage_bed(fbw, fbd);
                    let first = self.gb_used_plates(bw, bd);
                    let count = per_plate_layout(&mut parts, bw, bd, first);
                    plate_keep = Some((count as f64, bw, bd));
                }
                let path = self.tools.host.path.clone();
                let mut placed: Vec<f64> = Vec::new();
                let label = mt("gridbin.undo", &[]);
                let r = self.tools.host.model.change(&label, |m| {
                    for part in &parts {
                        let polys: Vec<Value> = part
                            .tris
                            .iter()
                            .map(|t| {
                                let m = |q: [f64; 3]| json!([q[0] / 1000.0, q[1] / 1000.0, q[2] / 1000.0]);
                                json!([m(t[0]), m(t[1]), m(t[2])])
                            })
                            .collect();
                        let kind = if part.mesh { "mesh" } else { "group" };
                        let id = cc_m3d::mesh::mesh_def(m, &polys, Some(&part.name), kind, &[]);
                        let ctx = m.context(&path).ok_or(cc_m3d::Error::Type)?;
                        let d = m.def_mut(&ctx.def).ok_or(cc_m3d::Error::Type)?;
                        placed.push(cc_m3d::model::place(d, &id, &cc_m3d::vec::IDENT));
                    }
                    if let Some((count, bw, bd)) = plate_keep {
                        gb_keep_plates(m, count, bw, bd);
                    }
                    Ok(())
                });
                match r {
                    Ok(()) => {
                        self.grid_bin_dlg = None;
                        self.after_history();
                        self.tools.host.set_sel(placed.iter().map(|id| cc_m3d::ops::Sel::new("i", *id)).collect());
                        self.print(mt("gridbin.done", &[("n", &parts.len().to_string())]));
                    }
                    Err(e) => self.print(mt("gridbin.err.place", &[("error", &e.to_string())])),
                }
                Some(Ok(()))
            }
            _ => None,
        }
    }

    fn gb_line(&self, d: &GridBinDlg) -> Result<(String, String), String> {
        let (kind, o) = self.gb_opts(d)?;
        let mut ops = cc_io_m3d::gridbin_bool::ManifoldBool;
        if kind == "plate" {
            let pcs = cc_m3d::gridbin::baseplate_solids(&o, Some(&mut ops)).map_err(|e| e.to_string())?;
            let all = &pcs;
            let tri: usize = all.iter().map(|p| p.stats.triangles).sum();
            let vol: f64 = all.iter().map(|p| p.stats.volume).sum();
            let w = all.iter().map(|p| p.stats.width).fold(0.0, f64::max);
            let dd = all.iter().map(|p| p.stats.depth).fold(0.0, f64::max);
            let hh = all.iter().map(|p| p.stats.height).fold(0.0, f64::max);
            let line = format!(
                "{} {}",
                mt(
                    "gridbin.size.plate",
                    &[("w", &mm_txt(w)), ("d", &mm_txt(dd)), ("h", &mm_txt(hh)), ("n", &tri.to_string()), ("v", &format!("{vol:.1}"))]
                ),
                mt(
                    if all.iter().any(|p| p.stats.triangles > cc_m3d::gridbin::GROUP_MAX_TRIS) { "gridbin.mesh" } else { "gridbin.group" },
                    &[]
                )
            );
            let cells: Vec<String> = all.iter().map(|p| p.cells.iter().map(|c| c.to_string()).collect::<Vec<_>>().join("×")).collect();
            let pieces = mt("gridbin.pieces", &[("n", &all.len().to_string()), ("w", &cells.join(", "))]);
            Ok((line, pieces))
        } else {
            let r = cc_m3d::gridbin::bin_solid(&o, Some(&mut ops)).map_err(|e| e.to_string())?;
            let s = &r.stats;
            let line = format!(
                "{} {}",
                mt(
                    "gridbin.size",
                    &[
                        ("w", &mm_txt(s.width)),
                        ("d", &mm_txt(s.depth)),
                        ("h", &mm_txt(s.height)),
                        ("n", &s.triangles.to_string()),
                        ("v", &format!("{:.1}", s.volume))
                    ]
                ),
                mt(if s.triangles > cc_m3d::gridbin::GROUP_MAX_TRIS { "gridbin.mesh" } else { "gridbin.group" }, &[])
            );
            Ok((line, String::new()))
        }
    }

    /// The Grid bin and baseplate dialog.
    pub fn gridbin_dialog_ui(&mut self, ctx: &egui::Context, act: &mut Option<String>) {
        let Some(mut d) = self.grid_bin_dlg.clone() else { return };
        let mut a: Option<String> = None;
        let line = self.gb_line(&d);
        let mut built = self.gridbin_build(&d);
        if d.per_plate
            && d.split
            && let (Some(fbw), Some(fbd)) = (self.gb_len(&d.bed_w), self.gb_len(&d.bed_d))
            && let Ok(ps) = built.as_mut()
        {
            let (bw, bd) = self.gb_stage_bed(fbw, fbd);
            let first = self.gb_used_plates(bw, bd);
            let _ = per_plate_layout(ps, bw, bd, first);
        }
        let preview: Vec<[[f64; 3]; 3]> =
            built.as_ref().map(|ps| ps.iter().flat_map(|p| p.tris.iter().copied()).collect()).unwrap_or_default();
        // the plan of a baseplate's pieces: their boxes in the xy plane, numbered
        let plan: Vec<(f64, f64, f64, f64)> = if d.kind == "plate" {
            built
                .as_ref()
                .map(|ps| {
                    ps.iter()
                        .map(|p| {
                            let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
                            for t in &p.tris {
                                for q in t {
                                    x0 = x0.min(q[0]);
                                    x1 = x1.max(q[0]);
                                    y0 = y0.min(q[1]);
                                    y1 = y1.max(q[1]);
                                }
                            }
                            (x0, x1, y0, y1)
                        })
                        .collect()
                })
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        crate::shell::Dialog::new(mt("gridbin.h", &[]))
            .modeless()
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.selectable_label(d.page == "make", mt("gridbin.page.make", &[])).clicked() {
                        d.page = "make".into();
                    }
                    if ui.selectable_label(d.page == "fit", mt("gridbin.page.fit", &[])).clicked() {
                        d.page = "fit".into();
                    }
                });
                if d.page == "make" {
                    egui::Grid::new("mc-gridbin").num_columns(2).show(ui, |ui| {
                        ui.label(mt("gridbin.kind", &[]));
                        egui::ComboBox::from_id_salt("mc-gb-kind").selected_text(mt(&format!("gridbin.kind.{}", d.kind), &[])).show_ui(
                            ui,
                            |ui| {
                                for k in ["bin", "open", "plate"] {
                                    ui.selectable_value(&mut d.kind, k.to_string(), mt(&format!("gridbin.kind.{k}"), &[]));
                                }
                            },
                        );
                        ui.end_row();
                        let row = |ui: &mut egui::Ui, label: &str, s: &mut String| {
                            ui.label(label);
                            ui.add(crate::shell::field(s).desired_width(110.0));
                            ui.end_row();
                        };
                        row(ui, &mt("gridbin.u", &[("max", &cc_m3d::gridbin::MAX_BIN_UNITS.to_string())]), &mut d.u);
                        row(ui, &mt("gridbin.v", &[("max", &cc_m3d::gridbin::MAX_BIN_UNITS.to_string())]), &mut d.v);
                        if d.kind == "bin" {
                            row(ui, &mt("gridbin.n", &[]), &mut d.n);
                            row(ui, &mt("gridbin.nx", &[]), &mut d.nx);
                            row(ui, &mt("gridbin.ny", &[]), &mut d.ny);
                            row(ui, &mt("gridbin.wall", &[]), &mut d.wall);
                            row(ui, &mt("gridbin.divider", &[]), &mut d.divider);
                            row(ui, &mt("gridbin.floor", &[]), &mut d.floor);
                            ui.label(mt("gridbin.holes", &[]));
                            egui::ComboBox::from_id_salt("mc-gb-holes")
                                .selected_text(mt(&format!("gridbin.holes.{}", d.holes), &[]))
                                .show_ui(ui, |ui| {
                                    for k in ["none", "magnet", "screw", "both"] {
                                        ui.selectable_value(&mut d.holes, k.to_string(), mt(&format!("gridbin.holes.{k}"), &[]));
                                    }
                                });
                            ui.end_row();
                            ui.label("");
                            ui.checkbox(&mut d.lip, mt("gridbin.lip", &[]));
                            ui.end_row();
                            ui.label("");
                            ui.checkbox(&mut d.scoop, mt("gridbin.scoop", &[]));
                            ui.end_row();
                            ui.label("");
                            ui.checkbox(&mut d.shelf, mt("gridbin.shelf", &[]));
                            ui.end_row();
                        } else if d.kind == "open" {
                            row(ui, &mt("gridbin.openh", &[]), &mut d.open_h);
                            row(ui, &mt("gridbin.wall", &[]), &mut d.wall);
                            row(ui, &mt("gridbin.floor", &[]), &mut d.floor);
                            ui.label(mt("gridbin.holes", &[]));
                            egui::ComboBox::from_id_salt("mc-gb-holes")
                                .selected_text(mt(&format!("gridbin.holes.{}", d.holes), &[]))
                                .show_ui(ui, |ui| {
                                    for k in ["none", "magnet", "screw", "both"] {
                                        ui.selectable_value(&mut d.holes, k.to_string(), mt(&format!("gridbin.holes.{k}"), &[]));
                                    }
                                });
                            ui.end_row();
                        } else {
                            ui.label(mt("gridbin.platemode", &[]));
                            egui::ComboBox::from_id_salt("mc-gb-pm")
                                .selected_text(mt(&format!("gridbin.plate.{}", d.plate_mode), &[]))
                                .show_ui(ui, |ui| {
                                    for k in ["plain", "magnet", "screw", "both"] {
                                        ui.selectable_value(&mut d.plate_mode, k.to_string(), mt(&format!("gridbin.plate.{k}"), &[]));
                                    }
                                });
                            ui.end_row();
                            if d.plate_mode != "plain" {
                                row(ui, &mt("gridbin.platefloor", &[]), &mut d.plate_floor);
                            }
                            row(ui, &mt("gridbin.margin", &[]), &mut d.margin);
                            ui.label("");
                            ui.checkbox(&mut d.split, mt("gridbin.split", &[]));
                            ui.end_row();
                            if d.split {
                                row(ui, &mt("gridbin.bedw", &[]), &mut d.bed_w);
                                row(ui, &mt("gridbin.bedd", &[]), &mut d.bed_d);
                                ui.label("");
                                ui.checkbox(&mut d.per_plate, mt("ppp.label", &[]));
                                ui.end_row();
                            }
                            ui.label("");
                            ui.checkbox(&mut d.tabs, mt("gridbin.tabs", &[]));
                            ui.end_row();
                            if d.tabs {
                                row(ui, &mt("gridbin.tabgap", &[]), &mut d.tab_gap);
                            }
                        }
                    });
                } else {
                    egui::Grid::new("mc-gridbin-fit").num_columns(2).show(ui, |ui| {
                        let row = |ui: &mut egui::Ui, label: &str, s: &mut String| {
                            ui.label(label);
                            ui.add(crate::shell::field(s).desired_width(110.0));
                            ui.end_row();
                        };
                        row(ui, &mt("gridbin.clearance", &[]), &mut d.clearance);
                        row(ui, &mt("gridbin.magnetd", &[]), &mut d.magnet_d);
                        row(ui, &mt("gridbin.magneth", &[]), &mut d.magnet_h);
                        row(ui, &mt("gridbin.screwd", &[]), &mut d.screw_d);
                        row(ui, &mt("gridbin.screwh", &[]), &mut d.screw_h);
                    });
                    if ui.add(crate::shell::Btn::new(mt("gridbin.fit.reset", &[]))).clicked() {
                        let g = cc_m3d::gridbin::GRID;
                        d.clearance = mm_txt(g.clearance);
                        d.magnet_d = mm_txt(g.magnet_d);
                        d.magnet_h = mm_txt(g.magnet_h);
                        d.screw_d = mm_txt(g.screw_d);
                        d.screw_h = mm_txt(g.screw_h);
                    }
                }
                crate::mcpreview::draw(ui, "gridbin", &preview, egui::vec2(300.0, 150.0));
                if !plan.is_empty() {
                    let (resp, painter) = ui.allocate_painter(egui::vec2(300.0, 120.0), egui::Sense::hover());
                    let r = resp.rect;
                    painter.rect_filled(r, 2.0, egui::Color32::WHITE);
                    painter.rect_stroke(
                        r,
                        2.0,
                        egui::Stroke::new(1.0, egui::Color32::from_rgb(0x88, 0x88, 0x88)),
                        egui::StrokeKind::Inside,
                    );
                    let (mut x1, mut y1) = (0.0f64, 0.0f64);
                    for (_, hx, _, hy) in &plan {
                        x1 = x1.max(*hx);
                        y1 = y1.max(*hy);
                    }
                    let rw = f64::from(r.width()) - 10.0;
                    let rh = f64::from(r.height()) - 10.0;
                    let k = (rw / x1.max(1e-9)).min(rh / y1.max(1e-9));
                    for (i, (x0, xh, y0, yh)) in plan.iter().enumerate() {
                        let a = egui::Pos2::new(r.min.x + 5.0 + (*x0 * k) as f32, r.max.y - 5.0 - (*yh * k) as f32);
                        let b = egui::Pos2::new(r.min.x + 5.0 + (*xh * k) as f32, r.max.y - 5.0 - (*y0 * k) as f32);
                        let rect = egui::Rect::from_min_max(a, b);
                        let fill =
                            if i % 2 == 0 { egui::Color32::from_rgb(0xee, 0xdd, 0xdd) } else { egui::Color32::from_rgb(0xdd, 0xdd, 0xee) };
                        painter.rect_filled(rect, 0.0, fill);
                        painter.rect_stroke(
                            rect,
                            0.0,
                            egui::Stroke::new(1.0, egui::Color32::from_rgb(0x33, 0x33, 0x33)),
                            egui::StrokeKind::Inside,
                        );
                        painter.text(
                            rect.min + egui::vec2(4.0, 2.0),
                            egui::Align2::LEFT_TOP,
                            (i + 1).to_string(),
                            egui::FontId::monospace(11.0),
                            egui::Color32::from_rgb(0x33, 0x33, 0x33),
                        );
                    }
                }
                match &line {
                    Ok((l, p)) => {
                        ui.label(l);
                        if !p.is_empty() {
                            ui.label(p);
                        }
                    }
                    Err(e) => {
                        let bad = self.gb_opts(&d);
                        let msg = match bad {
                            Err(what) => mt("gridbin.err.num", &[("what", &mt(&format!("gridbin.f.{}", what.to_lowercase()), &[]))]),
                            Ok(_) => mt("gridbin.err.x", &[("error", e)]),
                        };
                        ui.colored_label(egui::Color32::from_rgb(0xd0, 0x22, 0x3e), msg);
                    }
                }
                ui.label(egui::RichText::new(mt("gridbin.note", &[])).small());
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::new(mt("app.btn.cancel", &[]))).clicked() {
                        a = Some("gridbin-cancel".into());
                    }
                    if ui.add_enabled(line.is_ok(), crate::shell::Btn::primary(mt("gridbin.apply", &[]))).clicked() {
                        a = Some("gridbin-make".into());
                    }
                });
            });
        self.grid_bin_dlg = Some(d);
        if let Ok(v) = serde_json::to_value(self.grid_bin_dlg.as_ref()) {
            if !self.ui_prefs.is_object() {
                self.ui_prefs = serde_json::json!({});
            }
            self.ui_prefs["gridbin"] = v;
        }
        if a.is_some() {
            *act = a;
        }
    }
}

/// 0.14 MW.474 (plate-pieces-mc.js layout + ps-plates.js piecePlates): every piece square in the middle of a print plate
/// of its own, plates in a row to the right; an oversize piece goes beside the plates. The bed is the dialog's.
fn per_plate_layout(parts: &mut [GridPart], bed_w: f64, bed_d: f64, first: usize) -> usize {
    const MAX_PLATES: usize = 100;
    const E: f64 = 0.01;
    let step = bed_w + (bed_w * 0.2).round().max(30.0);
    let boxes: Vec<Option<([f64; 4], [f64; 4])>> = parts
        .iter()
        .map(|p| {
            let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
            for t in &p.tris {
                for q in t {
                    for k in 0..3 {
                        lo[k] = lo[k].min(q[k]);
                        hi[k] = hi[k].max(q[k]);
                    }
                }
            }
            if lo[0].is_finite() { Some(([lo[0], lo[1], lo[2], 0.0], [hi[0], hi[1], hi[2], 0.0])) } else { None }
        })
        .collect();
    let mut n = first;
    let mut shifts: Vec<Option<[f64; 3]>> = vec![None; parts.len()];
    let mut over: Vec<usize> = Vec::new();
    for (i, b) in boxes.iter().enumerate() {
        let Some((lo, hi)) = b else { continue };
        let (w, dep, h) = (hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]);
        if w <= bed_w + E && dep <= bed_d + E && h <= f64::INFINITY && n < MAX_PLATES {
            let atx = (bed_w - w) / 2.0;
            let aty = (bed_d - dep) / 2.0;
            shifts[i] = Some([n as f64 * step + atx - lo[0], aty - lo[1], -lo[2]]);
            n += 1;
        } else {
            over.push(i);
        }
    }
    for i in over {
        if let Some(Some((lo, _))) = boxes.get(i) {
            shifts[i] = Some([(bed_w + 60.0) * (n + 1) as f64 + 15.0 - lo[0], -lo[1], 0.0]);
        }
    }
    for (p, sh) in parts.iter_mut().zip(shifts) {
        if let Some(sh) = sh {
            for t in &mut p.tris {
                for q in t {
                    q[0] += sh[0];
                    q[1] += sh[1];
                    q[2] += sh[2];
                }
            }
        }
    }
    n
}

/// `keep(docData, layout)` of plate-pieces-mc.js: the model's plate count is set (never lowered), current kept or 0,
/// and the bed kept in mm.
fn gb_keep_plates(m: &mut cc_m3d::model::Model, count: f64, bw: f64, bd: f64) {
    if !m.addons.is_object() {
        m.addons = serde_json::json!({});
    }
    let Some(root) = m.addons.as_object_mut() else { return };
    let p3 = root.entry("print3d").or_insert_with(|| serde_json::json!({}));
    if !p3.is_object() {
        *p3 = serde_json::json!({});
    }
    let p3o = p3.as_object_mut().unwrap();
    let pl = p3o.entry("plates").or_insert_with(|| serde_json::json!({}));
    if !pl.is_object() {
        *pl = serde_json::json!({});
    }
    let o = pl.as_object_mut().unwrap();
    let was = o.get("count").and_then(|v| v.as_f64()).unwrap_or(1.0);
    o.insert("count".into(), serde_json::json!(was.max(count).max(1.0)));
    let current = o.get("current").and_then(|v| v.as_f64()).unwrap_or(0.0);
    o.insert("current".into(), serde_json::json!(current));
    o.insert("bed".into(), serde_json::json!([bw, bd]));
}
