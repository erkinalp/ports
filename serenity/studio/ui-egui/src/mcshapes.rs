//! Shapes shelf panel (0.14 MW.445 shapes-shelf-tool.js): the recipes in groups with a search box and their sizes;
//! choose one and Insert puts it in the middle of the view as a group (or mesh over the group cap), in one undo step.
//! Open: the click-on-the-view placement tool, the letters, the starter models and My shapes.

use serde_json::Value;

use crate::modelcraft::{ModelView, mt};

#[derive(Clone, Debug)]
pub struct ShapesDlg {
    pub group: String,
    pub query: String,
    pub id: String,
    pub sizes: Vec<(String, String)>,
    pub error: Option<String>,
}
impl Default for ShapesDlg {
    fn default() -> Self {
        ShapesDlg { group: "basic".into(), query: String::new(), id: "box".into(), sizes: Vec::new(), error: None }
    }
}

fn kebab(id: &str) -> String {
    let mut out = String::new();
    for (i, c) in id.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

impl ModelView {
    fn sh_name(&self, id: &str) -> String {
        let key = format!("sh.shape.{}", kebab(id));
        let n = mt(&key, &[]);
        if n == key { id.to_string() } else { n }
    }
    fn sh_fill_sizes(&mut self, id: &str) {
        let u = self.tools.host.model.units.clone();
        let sizes: Vec<(String, String)> = cc_m3d::shapeshelf::shape_sizes(id)
            .unwrap_or_default()
            .into_iter()
            .map(|p| {
                let s = if p.int {
                    format!("{}", p.def.round() as i64)
                } else if p.max <= 1.0 {
                    format!("{}", (p.def * 100.0).round() as i64)
                } else {
                    cc_m3d::units::format_length(p.def, &u)
                };
                (p.k.to_string(), s)
            })
            .collect();
        if let Some(d) = self.shapes_dlg.as_mut() {
            d.sizes = sizes;
            d.error = None;
        }
    }
    fn sh_pick(&mut self, id: &str) {
        if cc_m3d::shapeshelf::shape_sizes(id).is_none() {
            return;
        }
        if let Some(d) = self.shapes_dlg.as_mut() {
            d.id = id.to_string();
            d.error = None;
        }
        self.tools.set_shapes(id);
        self.sh_fill_sizes(id);
    }
    fn sh_sizes(&self, d: &ShapesDlg) -> Result<std::collections::HashMap<String, f64>, String> {
        let params = cc_m3d::shapeshelf::shape_sizes(&d.id).ok_or_else(|| "unknown shape".to_string())?;
        let mut out = std::collections::HashMap::new();
        let mut bad: Vec<String> = Vec::new();
        for p in &params {
            let text = d.sizes.iter().find(|(k, _)| k == p.k).map(|(_, v)| v.as_str()).unwrap_or("");
            let val = if p.int {
                text.trim().parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v.round())
            } else if p.max <= 1.0 {
                let t = text.trim().trim_end_matches('%').trim();
                t.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v / 100.0)
            } else {
                self.parse_len(text)
            };
            match val {
                Some(v) => {
                    out.insert(p.k.to_string(), v);
                }
                None => bad.push(mt(&format!("sh.size.{}", p.k), &[])),
            }
        }
        if !bad.is_empty() {
            return Err(mt("sh.size.bad", &[("names", &bad.join(", "))]));
        }
        Ok(out)
    }

    /// Place `id` with the typed sizes at p, standing along n: one change, one selection.
    pub fn shapes_place(
        &mut self,
        id: &str,
        sizes: &std::collections::HashMap<String, f64>,
        p: [f64; 3],
        n: [f64; 3],
    ) -> Result<f64, String> {
        let s = cc_m3d::shapeshelf::make_shape(id, Some(sizes)).ok_or_else(|| "unknown shape".to_string())?;
        let path = self.tools.host.path.clone();
        let name = self.sh_name(id);
        let hint = self.tools.axes().x;
        let m = cc_m3d::shapesplace::place_matrix(p, n, Some(hint));
        let ctx = self.tools.host.model.context(&path).unwrap_or_else(|| self.tools.host.model.context(&[]).unwrap());
        let local = cc_m3d::vec::mmul(&ctx.inv, &m);
        let label = mt("sh.undo", &[("name", &name)]);
        let polys: Vec<Value> = s
            .faces
            .iter()
            .map(|f| Value::Array(f.iter().filter_map(|i| s.pts.get(*i).map(|p| serde_json::json!([p[0], p[1], p[2]]))).collect()))
            .collect();
        let mut iid = f64::NAN;
        let r = self.tools.host.model.change(&label, |m| {
            let def_id = cc_m3d::mesh::mesh_def(m, &polys, Some(&name), "group", &[]);
            let c = m.context(&path).or_else(|| m.context(&[])).ok_or(cc_m3d::Error::Type)?;
            let d = m.def_mut(&c.def).ok_or(cc_m3d::Error::Type)?;
            iid = cc_m3d::model::place(d, &def_id, &local);
            Ok(())
        });
        r.map_err(|e| e.to_string())?;
        self.after_history();
        self.tools.host.set_sel(vec![cc_m3d::ops::Sel::new("i", iid)]);
        Ok(iid)
    }

    pub fn shapes_act(&mut self, name: &str, arg: &str) -> Option<Result<(), String>> {
        match name {
            "shapes" => {
                if self.shapes_dlg.is_none() {
                    self.shapes_dlg = Some(ShapesDlg::default());
                    self.sh_fill_sizes("box");
                }
                Some(Ok(()))
            }
            "shapes-cancel" => {
                self.shapes_dlg = None;
                Some(Ok(()))
            }
            "shapes-pick" => {
                self.sh_pick(arg);
                Some(Ok(()))
            }
            "shapes-insert" => {
                let Some(d) = self.shapes_dlg.clone() else { return Some(Ok(())) };
                let sizes = match self.sh_sizes(&d) {
                    Ok(s) => s,
                    Err(e) => {
                        if let Some(dd) = self.shapes_dlg.as_mut() {
                            dd.error = Some(e.clone());
                        }
                        self.print(e);
                        return Some(Ok(()));
                    }
                };
                self.tools.shapes_id = d.id.clone();
                self.tools.shapes_sizes = sizes.clone();
                let t = self.tools.host.cam.target;
                let ax = self.tools.axes();
                let p = [t[0], t[1], 0.0];
                let n = ax.z;
                match self.shapes_place(&d.id, &sizes, p, n) {
                    Ok(_) => {
                        self.print(mt("sh.placed", &[("name", &self.sh_name(&d.id))]));
                    }
                    Err(e) => self.print(mt("sh.failed", &[("error", &e)])),
                }
                Some(Ok(()))
            }
            _ => None,
        }
    }

    pub fn shapes_dialog_ui(&mut self, ctx: &egui::Context, act: &mut Option<String>) {
        let Some(mut d) = self.shapes_dlg.clone() else { return };
        let mut a: Option<String> = None;
        let groups: Vec<&str> = cc_m3d::shapeshelf::GROUPS.to_vec();
        let q = d.query.trim().to_lowercase();
        let names: Vec<(String, String)> = cc_m3d::shapeshelf::shape_ids().iter().map(|id| ((*id).to_string(), self.sh_name(id))).collect();
        crate::shell::Dialog::new(mt("sh.title", &[]))
            .modeless()
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.add(crate::shell::field(&mut d.query).hint_text(mt("sh.search", &[])).desired_width(180.0));
                });
                ui.horizontal_wrapped(|ui| {
                    for g in &groups {
                        if ui.selectable_label(d.group == *g, mt(&format!("sh.group.{g}"), &[])).clicked() {
                            d.group = (*g).to_string();
                            d.query.clear();
                        }
                    }
                });
                let list: Vec<(String, String)> = names
                    .iter()
                    .filter(|(id, label)| {
                        let ok_group = !q.is_empty() || cc_m3d::shapeshelf::SHAPES.iter().any(|(i, g)| i == id && *g == d.group);
                        ok_group && (q.is_empty() || label.to_lowercase().contains(&q) || id.to_lowercase().contains(&q))
                    })
                    .cloned()
                    .collect();
                egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (id, label) in &list {
                            if ui.selectable_label(d.id == *id, label).clicked() {
                                a = Some(format!("shapes-pick:{id}"));
                            }
                        }
                    });
                    if list.is_empty() {
                        ui.label(mt("sh.none", &[]));
                    }
                });
                ui.separator();
                ui.label(egui::RichText::new(mt("sh.sizes", &[("name", &self.sh_name(&d.id))])).strong());
                egui::Grid::new("mc-shapes-sizes").num_columns(2).show(ui, |ui| {
                    for (k, v) in d.sizes.iter_mut() {
                        ui.label(mt(&format!("sh.size.{k}"), &[]));
                        ui.add(crate::shell::field(v).desired_width(100.0));
                        ui.end_row();
                    }
                });
                if let Some(e) = &d.error {
                    ui.colored_label(egui::Color32::from_rgb(0xd0, 0x22, 0x3e), e);
                }
                ui.label(egui::RichText::new(mt("sh.note", &[])).small());
                crate::shell::foot(ui, |ui| {
                    if ui.add(crate::shell::Btn::new(mt("app.btn.cancel", &[]))).clicked() {
                        a = Some("shapes-cancel".into());
                    }
                    if ui.add(crate::shell::Btn::primary(mt("sh.insert", &[]))).clicked() {
                        a = Some("shapes-insert".into());
                    }
                });
            });
        self.shapes_dlg = Some(d);
        if a.is_some() {
            *act = a;
        }
    }
}
