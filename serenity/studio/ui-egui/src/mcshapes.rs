//! Shapes shelf panel (0.14 MW.445 shapes-shelf-tool.js): the recipes in groups with a search box and their sizes;
//! choose one and Insert puts it in the middle of the view as a group (or mesh over the group cap), in one undo step.
//! Open: the click-on-the-view placement tool, the letters, the starter models and My shapes.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::modelcraft::{ModelView, mt};

/// My shapes kept for this visit (the JS keeps them in the browser store; no localStorage here yet).
#[derive(Clone, Debug, Default)]
pub struct SessionMine {
    pub d: std::collections::HashMap<String, String>,
}
impl cc_m3d::shapesextra::MineStorage for SessionMine {
    fn get_item(&self, key: &str) -> Option<String> {
        self.d.get(key).cloned()
    }
    fn set_item(&mut self, key: &str, value: &str) -> bool {
        self.d.insert(key.to_string(), value.to_string());
        true
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShapesDlg {
    pub group: String,
    pub query: String,
    pub id: String,
    pub sizes: Vec<(String, String)>,
    pub kind: String,
    pub letter: String,
    pub start: String,
    pub letter_sizes: Vec<(String, String)>,
    pub mine_id: String,
    pub mine_name: String,
    pub error: Option<String>,
}
impl Default for ShapesDlg {
    fn default() -> Self {
        ShapesDlg {
            group: "basic".into(),
            query: String::new(),
            id: "box".into(),
            sizes: Vec::new(),
            kind: "shape".into(),
            letter: "A".into(),
            start: "nameTag".into(),
            letter_sizes: Vec::new(),
            mine_id: String::new(),
            mine_name: String::new(),
            error: None,
        }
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
    fn sh_fill_letter_sizes(&mut self) {
        let u = self.tools.host.model.units.clone();
        let sizes: Vec<(String, String)> =
            cc_m3d::shapesextra::letter_sizes().into_iter().map(|p| (p.k.to_string(), cc_m3d::units::format_length(p.def, &u))).collect();
        if let Some(d) = self.shapes_dlg.as_mut() {
            d.letter_sizes = sizes;
            d.error = None;
        }
    }
    fn sh_letter_size(&self, d: &ShapesDlg) -> Result<(f64, f64), String> {
        let get = |k: &str| d.letter_sizes.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).unwrap_or("");
        let h = self.parse_len(get("height")).ok_or_else(|| mt("sh.size.bad", &[("names", &mt("sh.size.height", &[]))]))?;
        let dep = self.parse_len(get("depth")).ok_or_else(|| mt("sh.size.bad", &[("names", &mt("sh.size.depth", &[]))]))?;
        let params = cc_m3d::shapesextra::letter_sizes();
        let clamp = |k: &str, v: f64| -> f64 { params.iter().find(|p| p.k == k).map_or(v, |p| v.clamp(p.min, p.max)) };
        Ok((clamp("height", h), clamp("depth", dep)))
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
        if let Some(d) = self.shapes_dlg.as_mut() {
            d.kind = "shape".into();
        }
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
                    let d =
                        self.ui_prefs.get("shapes").and_then(|v| serde_json::from_value::<ShapesDlg>(v.clone()).ok()).unwrap_or_default();
                    self.shapes_dlg = Some(d);
                    if self.mine.d.is_empty()
                        && let Some(s) = self.ui_prefs.get("shapesMine").and_then(|v| v.as_str())
                    {
                        self.mine.d.insert(cc_m3d::shapesextra::MINE_KEY.to_string(), s.to_string());
                    }
                    if self.shapes_dlg.as_ref().is_some_and(|d| d.sizes.is_empty()) {
                        let id = self.shapes_dlg.as_ref().map(|d| d.id.clone()).unwrap_or_else(|| "box".into());
                        self.sh_fill_sizes(&id);
                    }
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
            "shapes-letter" => {
                if cc_m3d::shapesextra::LETTERS.contains(arg) {
                    if let Some(d) = self.shapes_dlg.as_mut() {
                        d.kind = "letter".into();
                        d.letter = arg.to_string();
                        d.error = None;
                    }
                    self.sh_fill_letter_sizes();
                    let params = cc_m3d::shapesextra::letter_sizes();
                    let def = |k: &str| params.iter().find(|p| p.k == k).map_or(0.0, |p| p.def);
                    self.tools.set_shape_letter(arg, def("height"), def("depth"));
                }
                Some(Ok(()))
            }
            "shapes-start" => {
                if cc_m3d::shapesextra::STARTERS.contains(&arg) {
                    if let Some(d) = self.shapes_dlg.as_mut() {
                        d.kind = "starter".into();
                        d.start = arg.to_string();
                        d.error = None;
                    }
                    self.tools.set_shape_start(arg);
                }
                Some(Ok(()))
            }
            "shapes-drag" => {
                let mut it = arg.splitn(2, ':');
                let what = it.next().unwrap_or("");
                let id = it.next().unwrap_or("");
                match what {
                    "shape" => {
                        let mut sizes = cc_m3d::shapeshelf::default_sizes(id).unwrap_or_default();
                        if let Some(d) = self.shapes_dlg.clone()
                            && d.kind == "shape"
                            && d.id == id
                            && let Ok(parsed) = self.sh_sizes(&d)
                        {
                            sizes = parsed;
                        }
                        if !sizes.is_empty() {
                            self.tools.shapes_kind = "shape".into();
                            self.tools.shapes_id = id.to_string();
                            self.tools.shapes_sizes = sizes;
                        }
                    }
                    "start" => self.tools.set_shape_start(id),
                    "letter" => {
                        let h;
                        let dep;
                        if let Some(d) = self.shapes_dlg.clone()
                            && d.kind == "letter"
                            && d.letter == id
                            && let Ok((hh, dd)) = self.sh_letter_size(&d)
                        {
                            h = hh;
                            dep = dd;
                        } else {
                            let params = cc_m3d::shapesextra::letter_sizes();
                            let get = |k: &str| params.iter().find(|p| p.k == k).map_or(0.0, |p| p.def);
                            h = get("height");
                            dep = get("depth");
                        }
                        self.tools.set_shape_letter(id, h, dep);
                    }
                    "mine" => {
                        if let Some(e) = cc_m3d::shapesextra::load_mine(&self.mine).into_iter().find(|e| e.id == id) {
                            self.tools.set_shapes_mine(e.clip, &e.name);
                        } else {
                            return Some(Ok(()));
                        }
                    }
                    _ => {}
                }
                if self.tools.shapes_kind != "shape" || self.tools.shapes_id == id {
                    self.shape_drag = Some(arg.to_string());
                    self.shape_drag_tool = self.tools.name.clone();
                    self.set_tool("shapes");
                }
                Some(Ok(()))
            }
            "shapes-mine-pick" => {
                if let Some(d) = self.shapes_dlg.as_mut() {
                    d.kind = "mine".into();
                    d.mine_id = arg.to_string();
                    d.error = None;
                }
                if let Some(e) = cc_m3d::shapesextra::load_mine(&self.mine).into_iter().find(|e| e.id == arg) {
                    self.tools.set_shapes_mine(e.clip, &e.name);
                }
                Some(Ok(()))
            }
            "shapes-mine-rename" => {
                let Some(d) = self.shapes_dlg.clone() else { return Some(Ok(())) };
                let r = cc_m3d::shapesextra::rename_mine(&mut self.mine, arg, &d.mine_name);
                if r.ok {
                    if let Some(dd) = self.shapes_dlg.as_mut() {
                        dd.mine_name.clear();
                        dd.error = None;
                    }
                    if let Some(e) = r.list.iter().find(|e| e.id == arg) {
                        let (clip, name) = (e.clip.clone(), e.name.clone());
                        self.tools.set_shapes_mine(clip, &name);
                    }
                    self.print(mt("sh.mine.renamed", &[]));
                } else {
                    let code = r.error.unwrap_or("x");
                    let msg = mt(&format!("sh.mine.err.{}", code.replace('_', "-")), &[]);
                    if let Some(dd) = self.shapes_dlg.as_mut() {
                        dd.error = Some(msg.clone());
                    }
                    self.print(msg);
                }
                Some(Ok(()))
            }
            "shapes-mine-keep" => {
                let Some(d) = self.shapes_dlg.clone() else { return Some(Ok(())) };
                let ids: Vec<f64> = self.tools.host.sel.iter().filter(|s| s.t == "i").map(|s| s.id).collect();
                if ids.is_empty() {
                    self.print(mt("sh.mine.nosel", &[]));
                    return Some(Ok(()));
                }
                let sel: Vec<cc_m3d::ops::Sel> = ids.iter().map(|id| cc_m3d::ops::Sel::new("i", *id)).collect();
                let path = self.tools.host.path.clone();
                let clip = match self.tools.host.model.copy_clip(&path, &sel) {
                    Ok(Some(c)) => c,
                    _ => {
                        if let Some(dd) = self.shapes_dlg.as_mut() {
                            dd.error = Some(mt("sh.mine.err.no-clip", &[]));
                        }
                        return Some(Ok(()));
                    }
                };
                let r = cc_m3d::shapesextra::keep_mine(&mut self.mine, &d.mine_name, &clip, &[]);
                if r.ok {
                    let name = r.list.last().map(|e| e.name.clone()).unwrap_or_default();
                    if let Some(dd) = self.shapes_dlg.as_mut() {
                        dd.mine_name.clear();
                        dd.mine_id = r.id.clone().unwrap_or_default();
                        dd.kind = "mine".into();
                        dd.group = "mine".into();
                        dd.error = None;
                    }
                    if let Some(e) = r.list.iter().find(|e| Some(&e.id) == r.id.as_ref()) {
                        let (clip, n) = (e.clip.clone(), e.name.clone());
                        self.tools.set_shapes_mine(clip, &n);
                    }
                    self.print(mt("sh.mine.kept", &[("name", &name)]));
                } else {
                    let code = r.error.unwrap_or("x");
                    let msg = mt(&format!("sh.mine.err.{}", code.replace('_', "-")), &[]);
                    if let Some(dd) = self.shapes_dlg.as_mut() {
                        dd.error = Some(msg.clone());
                    }
                    self.print(msg);
                }
                Some(Ok(()))
            }
            "shapes-mine-delete" => {
                let r = cc_m3d::shapesextra::delete_mine(&mut self.mine, arg);
                if r.ok {
                    if let Some(dd) = self.shapes_dlg.as_mut()
                        && dd.mine_id == arg
                    {
                        dd.mine_id.clear();
                    }
                    if self.tools.shapes_mine_name == arg || self.tools.shapes_kind == "mine" {
                        self.tools.shapes_mine = None;
                    }
                }
                Some(Ok(()))
            }
            "shapes-insert" => {
                let Some(d) = self.shapes_dlg.clone() else { return Some(Ok(())) };
                let t = self.tools.host.cam.target;
                let ax = self.tools.axes();
                let p = [t[0], t[1], 0.0];
                let n = ax.z;
                if d.kind == "letter" {
                    let (h, dep) = match self.sh_letter_size(&d) {
                        Ok(x) => x,
                        Err(e) => {
                            if let Some(dd) = self.shapes_dlg.as_mut() {
                                dd.error = Some(e);
                            }
                            return Some(Ok(()));
                        }
                    };
                    let ch = d.letter.clone();
                    let path = self.tools.host.path.clone();
                    let label = mt("sh.undo", &[("name", &ch)]);
                    let mut iid = f64::NAN;
                    let r = self.tools.host.model.change(&label, |m| {
                        let def_id = cc_io_m3d::text3d::text_def(m, &ch, h, dep, 0.14, &ch)?;
                        let c = m.context(&path).or_else(|| m.context(&[])).ok_or(cc_m3d::Error::Type)?;
                        let dd = m.def_mut(&c.def).ok_or(cc_m3d::Error::Type)?;
                        iid = cc_m3d::model::place(dd, &def_id, &cc_m3d::vec::IDENT);
                        Ok(())
                    });
                    match r {
                        Ok(()) => {
                            self.tools.set_shape_letter(&d.letter, h, dep);
                            self.after_history();
                            self.tools.host.set_sel(vec![cc_m3d::ops::Sel::new("i", iid)]);
                            self.print(mt("sh.placed", &[("name", &ch)]));
                        }
                        Err(e) => self.print(mt("sh.failed", &[("error", &e.to_string())])),
                    }
                } else if d.kind == "starter" {
                    let Some(parts) = cc_m3d::shapesextra::start_parts(&d.start) else { return Some(Ok(())) };
                    let name_key = format!("sh.start.{}", kebab(&d.start));
                    let name = mt(&name_key, &[]);
                    let name = if name == name_key { d.start.clone() } else { name };
                    let path = self.tools.host.path.clone();
                    let label = mt("sh.undo", &[("name", &name)]);
                    let mut iid = f64::NAN;
                    let r = self.tools.host.model.change(&label, |m| {
                        let group = m.new_def("group", Some(&name));
                        for q in &parts {
                            let polys: Vec<Value> = q
                                .solid
                                .faces
                                .iter()
                                .map(|f| {
                                    Value::Array(
                                        f.iter()
                                            .filter_map(|i| q.solid.pts.get(*i).map(|p| serde_json::json!([p[0], p[1], p[2]])))
                                            .collect(),
                                    )
                                })
                                .collect();
                            let nd = cc_m3d::mesh::mesh_def(m, &polys, Some(&shape_label(&q.shape)), "group", &[]);
                            let gd = m.def_mut(&group).ok_or(cc_m3d::Error::Type)?;
                            cc_m3d::model::place(gd, &nd, &q.m);
                        }
                        let c = m.context(&path).or_else(|| m.context(&[])).ok_or(cc_m3d::Error::Type)?;
                        let d2 = m.def_mut(&c.def).ok_or(cc_m3d::Error::Type)?;
                        iid = cc_m3d::model::place(d2, &group, &cc_m3d::vec::IDENT);
                        Ok(())
                    });
                    match r {
                        Ok(()) => {
                            self.tools.set_shape_start(&d.start);
                            self.after_history();
                            self.tools.host.set_sel(vec![cc_m3d::ops::Sel::new("i", iid)]);
                            self.print(mt("sh.placed", &[("name", &name)]));
                        }
                        Err(e) => self.print(mt("sh.failed", &[("error", &e.to_string())])),
                    }
                } else if d.kind == "mine" {
                    let mine = cc_m3d::shapesextra::load_mine(&self.mine);
                    let Some(entry) = mine.into_iter().find(|e| e.id == d.mine_id) else {
                        self.print(mt("sh.mine.gone", &[]));
                        return Some(Ok(()));
                    };
                    let path = self.tools.host.path.clone();
                    let hint = self.tools.axes().x;
                    let place = cc_m3d::shapesplace::place_matrix(p, n, Some(hint));
                    let mut shift = cc_m3d::vec::IDENT;
                    if let Some(b) = entry.clip.get("box")
                        && let (Some(mn), Some(mx)) = (b.get("min").and_then(Value::as_array), b.get("max").and_then(Value::as_array))
                        && mn.len() >= 3
                        && mx.len() >= 3
                        && let (Some(x0), Some(y0), Some(z0), Some(x1), Some(y1)) =
                            (mn[0].as_f64(), mn[1].as_f64(), mn[2].as_f64(), mx[0].as_f64(), mx[1].as_f64())
                    {
                        let _ = y1;
                        shift = cc_m3d::vec::translation([-(x0 + x1) / 2.0, -(y0 + y1) / 2.0, -z0]);
                    }
                    let m = cc_m3d::vec::mmul(&place, &shift);
                    let mv: Value = Value::Array(m.iter().map(|v| serde_json::json!(v)).collect());
                    let label = mt("sh.undo", &[("name", &entry.name)]);
                    let clip = entry.clip.clone();
                    let mut sel: Vec<cc_m3d::ops::Sel> = Vec::new();
                    let r = self.tools.host.model.change(&label, |m| {
                        sel = m.paste_clip(&path, &clip, &mv)?;
                        Ok(())
                    });
                    match r {
                        Ok(()) => {
                            self.after_history();
                            self.tools.host.set_sel(sel);
                            self.print(mt("sh.placed", &[("name", &entry.name)]));
                        }
                        Err(e) => self.print(mt("sh.failed", &[("error", &e.to_string())])),
                    }
                } else {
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
                    match self.shapes_place(&d.id, &sizes, p, n) {
                        Ok(_) => {
                            self.print(mt("sh.placed", &[("name", &self.sh_name(&d.id))]));
                        }
                        Err(e) => self.print(mt("sh.failed", &[("error", &e)])),
                    }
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
                    for (g, key) in [("letters", "sh.group.letters"), ("starters", "sh.group.starters"), ("mine", "sh.group.mine")] {
                        if ui.selectable_label(d.group == g, mt(key, &[])).clicked() {
                            d.group = g.to_string();
                            d.query.clear();
                        }
                    }
                });
                if d.group == "letters" {
                    let chars: Vec<char> = cc_m3d::shapesextra::LETTERS.chars().collect();
                    ui.horizontal_wrapped(|ui| {
                        for ch in chars {
                            let sel = d.kind == "letter" && d.letter == ch.to_string();
                            let (clicked, dragged) = letter_tile(ui, ch, sel);
                            if clicked {
                                a = Some(format!("shapes-letter:{ch}"));
                            }
                            if dragged {
                                a = Some(format!("shapes-drag:letter:{ch}"));
                            }
                        }
                    });
                } else if d.group == "mine" {
                    let mine = cc_m3d::shapesextra::load_mine(&self.mine);
                    ui.horizontal(|ui| {
                        ui.add(crate::shell::field(&mut d.mine_name).hint_text(mt("sh.mine.name", &[])).desired_width(140.0));
                        if ui.add(crate::shell::Btn::new(mt("sh.mine.keep", &[]))).clicked() {
                            a = Some("shapes-mine-keep".into());
                        }
                    });
                    egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for e in &mine {
                                ui.vertical(|ui| {
                                    let drag = ui.add(egui::Label::new("⠿").sense(egui::Sense::click_and_drag())).drag_started();
                                    if drag {
                                        a = Some(format!("shapes-drag:mine:{}", e.id));
                                    }
                                    if ui.selectable_label(d.kind == "mine" && d.mine_id == e.id, &e.name).clicked() {
                                        a = Some(format!("shapes-mine-pick:{}", e.id));
                                    }
                                    ui.horizontal(|ui| {
                                        if ui.small_button("×").on_hover_text(mt("sh.mine.delete", &[])).clicked() {
                                            a = Some(format!("shapes-mine-delete:{}", e.id));
                                        }
                                        if ui.small_button("✎").on_hover_text(mt("sh.mine.rename", &[])).clicked() {
                                            a = Some(format!("shapes-mine-rename:{}", e.id));
                                        }
                                    });
                                });
                            }
                        });
                        if mine.is_empty() {
                            ui.label(mt("sh.mine.empty", &[]));
                        }
                    });
                } else if d.group == "starters" {
                    ui.horizontal_wrapped(|ui| {
                        for id in cc_m3d::shapesextra::STARTERS {
                            let key = format!("sh.start.{}", kebab(id));
                            let label = mt(&key, &[]);
                            let label = if label == key { (*id).to_string() } else { label };
                            let (clicked, dragged) = starter_tile(ui, id, &label, d.kind == "starter" && d.start == *id);
                            if clicked {
                                a = Some(format!("shapes-start:{id}"));
                            }
                            if dragged {
                                a = Some(format!("shapes-drag:start:{id}"));
                            }
                        }
                    });
                } else {
                    let list: Vec<(String, String)> = names
                        .iter()
                        .filter(|(id, label)| {
                            let ok_group = !q.is_empty() || cc_m3d::shapeshelf::SHAPES.iter().any(|(i, g)| i == id && *g == d.group);
                            ok_group && (q.is_empty() || label.to_lowercase().contains(&q) || id.to_lowercase().contains(&q))
                        })
                        .cloned()
                        .collect();
                    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (id, label) in &list {
                                let (clicked, dragged) = shape_tile(ui, id, label, d.kind == "shape" && d.id == *id);
                                if clicked {
                                    a = Some(format!("shapes-pick:{id}"));
                                }
                                if dragged {
                                    a = Some(format!("shapes-drag:shape:{id}"));
                                }
                            }
                        });
                        if list.is_empty() {
                            ui.label(mt("sh.none", &[]));
                        }
                    });
                }
                ui.separator();
                if d.kind == "letter" {
                    ui.label(egui::RichText::new(mt("sh.sizes", &[("name", &d.letter)])).strong());
                    egui::Grid::new("mc-shapes-lsizes").num_columns(2).show(ui, |ui| {
                        for (k, v) in d.letter_sizes.iter_mut() {
                            ui.label(mt(&format!("sh.size.{k}"), &[]));
                            ui.add(crate::shell::field(v).desired_width(100.0));
                            ui.end_row();
                        }
                    });
                } else if d.kind == "shape" {
                    ui.label(egui::RichText::new(mt("sh.sizes", &[("name", &self.sh_name(&d.id))])).strong());
                    egui::Grid::new("mc-shapes-sizes").num_columns(2).show(ui, |ui| {
                        for (k, v) in d.sizes.iter_mut() {
                            ui.label(mt(&format!("sh.size.{k}"), &[]));
                            ui.add(crate::shell::field(v).desired_width(100.0));
                            ui.end_row();
                        }
                    });
                } else if d.kind == "mine" {
                    ui.label(egui::RichText::new(mt("sh.mine.note", &[])).small());
                } else {
                    ui.label(egui::RichText::new(mt("sh.start.note", &[])).small());
                }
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
        if let Ok(v) = serde_json::to_value(self.shapes_dlg.as_ref()) {
            if !self.ui_prefs.is_object() {
                self.ui_prefs = serde_json::json!({});
            }
            self.ui_prefs["shapes"] = v;
        }
        if let Some(s) = self.mine.d.get(cc_m3d::shapesextra::MINE_KEY) {
            if !self.ui_prefs.is_object() {
                self.ui_prefs = serde_json::json!({});
            }
            self.ui_prefs["shapesMine"] = serde_json::Value::String(s.clone());
        }
        if a.is_some() {
            *act = a;
        }
    }
}

fn shape_label(id: &str) -> String {
    let key = format!("sh.shape.{}", kebab(id));
    let n = mt(&key, &[]);
    if n == key { id.to_string() } else { n }
}

/// A clickable/draggable letter tile: the glyph centered in a 36 px box.
fn letter_tile(ui: &mut egui::Ui, ch: char, selected: bool) -> (bool, bool) {
    let (resp, painter) = ui.allocate_painter(egui::vec2(36.0, 36.0), egui::Sense::click_and_drag());
    let r = resp.rect;
    painter.rect_filled(r, 2.0, egui::Color32::from_rgb(0xf4, 0xf4, 0xf4));
    if selected {
        painter.rect_stroke(r, 2.0, egui::Stroke::new(1.5, egui::Color32::from_rgb(0x2f, 0x7f, 0xb0)), egui::StrokeKind::Inside);
    }
    painter.text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        ch.to_string(),
        egui::FontId::proportional(20.0),
        egui::Color32::from_rgb(0x22, 0x22, 0x22),
    );
    (resp.clicked(), resp.drag_started())
}

/// Draw the recipe's small picture (its icon faces) inside a clickable 52 px tile.
fn shape_tile(ui: &mut egui::Ui, id: &str, label: &str, selected: bool) -> (bool, bool) {
    let mut clicked = false;
    let mut dragged = false;
    ui.vertical(|ui| {
        let (resp, painter) = ui.allocate_painter(egui::vec2(52.0, 52.0), egui::Sense::click());
        let r = resp.rect;
        painter.rect_filled(r, 2.0, egui::Color32::from_rgb(0xf4, 0xf4, 0xf4));
        if selected {
            painter.rect_stroke(r, 2.0, egui::Stroke::new(1.5, egui::Color32::from_rgb(0x2f, 0x7f, 0xb0)), egui::StrokeKind::Inside);
        }
        if let Some(sh) = cc_m3d::shapeshelf::make_shape(id, cc_m3d::shapeshelf::default_sizes(id).as_ref()) {
            draw_icon(&painter, r, &sh);
        }
        if resp.clicked() {
            clicked = true;
        }
        if resp.drag_started() {
            dragged = true;
        }
        ui.label(egui::RichText::new(label).small());
    });
    (clicked, dragged)
}

fn starter_tile(ui: &mut egui::Ui, id: &str, label: &str, selected: bool) -> (bool, bool) {
    let mut clicked = false;
    let mut dragged = false;
    ui.vertical(|ui| {
        let (resp, painter) = ui.allocate_painter(egui::vec2(52.0, 52.0), egui::Sense::click());
        let r = resp.rect;
        painter.rect_filled(r, 2.0, egui::Color32::from_rgb(0xf4, 0xf4, 0xf4));
        if selected {
            painter.rect_stroke(r, 2.0, egui::Stroke::new(1.5, egui::Color32::from_rgb(0x2f, 0x7f, 0xb0)), egui::StrokeKind::Inside);
        }
        if let Some(solid) = cc_m3d::shapesextra::start_solid(id) {
            draw_icon(&painter, r, &solid);
        }
        if resp.clicked() {
            clicked = true;
        }
        if resp.drag_started() {
            dragged = true;
        }
        ui.label(egui::RichText::new(label).small());
    });
    (clicked, dragged)
}

fn draw_icon(painter: &egui::Painter, r: egui::Rect, solid: &cc_m3d::shapeshelf::Shape) {
    let side = r.width().min(r.height()) * 0.92;
    let ox = r.min.x + (r.width() - side) / 2.0;
    let oy = r.min.y + (r.height() - side) / 2.0;
    for f in cc_m3d::shapesplace::icon_faces(solid) {
        if f.loop_.len() < 3 {
            continue;
        }
        let g = (70.0 + 150.0 * f.shade).round() as i32;
        let fill = egui::Color32::from_rgb((g - 20).clamp(0, 255) as u8, g.clamp(0, 255) as u8, (g + 25).clamp(0, 255) as u8);
        let stroke =
            egui::Color32::from_rgb((g as f32 * 0.45).round() as u8, (g as f32 * 0.5).round() as u8, (g as f32 * 0.6).round() as u8);
        let pts: Vec<egui::Pos2> = f.loop_.iter().map(|p| egui::Pos2::new(ox + p[0] as f32 * side, oy + p[1] as f32 * side)).collect();
        painter.add(egui::Shape::convex_polygon(pts, fill, egui::Stroke::new(0.6, stroke)));
    }
}
