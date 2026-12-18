//! TakeoffCraft's model takeoff panel in the Studio UI (0.14.0 forward-port, FP14.takeoffcraft.61).
//!
//! The DOM-free halves are `cc_takeoff::model_panel` (`panel.js`: rows, picks, file, messages), `cc_takeoff::model_view`
//! (`view3d.js`: the camera, rays and picking), `cc_takeoff::model_read` (`read.js` over the shared Rust IFC reader) and
//! `cc_takeoff::model_rows` (`rows.js`). This module is the window and the commands around them:
//!
//! - `takeoff.model.open` name = PATH (absent/empty: the host's file picker) reads the IFC through `cc_io_ifc` with
//!   meshes, opens the window: name, units, By, filter, the row table (pick boxes, colour chips, quantities with their
//!   notes, group headings), the summary and warning lines, the 3D preview, Fit / Reset, CSV / Openings / Add / Close.
//! - `takeoff.model.sample` opens the built-in IFC sample (bimcraft-house.ifc).
//! - `takeoff.model.close` closes the window.
//! - `takeoff.model.by` name = class|type|level|material|layer|size (regroups the rows).
//! - `takeoff.model.units` name = imperial|metric.
//! - `takeoff.model.name` / `takeoff.model.filter` name = text.
//! - `takeoff.model.pick` name = all | none | toggle:<row id> | <row id>=on|off.
//! - `takeoff.model.select` name = <row id> | none (focuses the 3D view on the row's elements).
//! - `takeoff.model.part` name = <element id> (the 3D click: cycles the element's picked rows, a layered wall's three).
//! - `takeoff.model.view3d` name = on | off (absent toggles).
//! - `takeoff.model.fit`, `takeoff.model.reset`.
//! - `takeoff.model.csv`, `takeoff.model.openings`: the CSV text through the host's save (or kept in `last_saved`).
//! - `takeoff.model.add`: the quantities file through `fixedqty::import_quantities` into the open PDF takeoff when there
//!   is one, else into the window's own takeoff (`local`); closes the window as the JS dialog does.
//!
//! The 3D preview is painted with egui's painter (wireframe boxes projected with `View::view_projection`, coloured by
//! the panel's `paint`, dimmed by the selected row, click-picked with `View::pick_at`): no WebGL or wgpu surface is
//! needed, and a model with nothing drawable says so. The words come from `cc_takeoff::i18n` (the panel's `mt.*` keys)
//! through [`words`]; the few buttons of the window chrome are plain English.

use egui::RichText;
use serde_json::Value;

use cc_takeoff::model_panel::{BodyRow, CellView, Host, Paint, PanelState, RenderView, color_of};
use cc_takeoff::model_rows::{BY, MAX_ITEMS};
use cc_takeoff::model_view::{Rect as VRect, Scene, View};

use crate::theme::Tokens;
use crate::{Params, UiApp};

/// The commands of [`run`] (id, label, shortcut, params doc).
pub const COMMANDS: &[(&str, &str, &str, &str)] = &[
    (
        "takeoff.model.open",
        "Model takeoff: open an IFC",
        "",
        "{name?: path} → reads the IFC through cc-io-ifc and opens the model takeoff window (no name: the file picker)",
    ),
    ("takeoff.model.sample", "Model takeoff: sample house", "", "{} → opens the built-in IFC sample"),
    ("takeoff.model.close", "Model takeoff: close", "", "{} → closes the model takeoff window"),
    ("takeoff.model.by", "Model takeoff: group by", "", "{name: class|type|level|material|layer|size} → regroups the rows"),
    ("takeoff.model.units", "Model takeoff: units", "", "{name: imperial|metric}"),
    ("takeoff.model.name", "Model takeoff: name", "", "{name: text} → the takeoff name (the quantities' project)"),
    ("takeoff.model.filter", "Model takeoff: filter", "", "{name: text} → keeps rows whose group, type or storey match"),
    ("takeoff.model.pick", "Model takeoff: pick rows", "", "{name: all | none | toggle:<row id> | <row id>=on|off}"),
    (
        "takeoff.model.select",
        "Model takeoff: select a row",
        "",
        "{name: <row id> | none} → selects the row and focuses its elements in the 3D view",
    ),
    ("takeoff.model.part", "Model takeoff: click a part", "", "{name: <element id>} → selects the next picked row the element belongs to"),
    ("takeoff.model.view3d", "Model takeoff: 3D view", "", "{name?: on|off} → shows or hides the 3D preview"),
    ("takeoff.model.fit", "Model takeoff: fit", "", "{} → the home distance and the model's middle"),
    ("takeoff.model.reset", "Model takeoff: reset view", "", "{} → the home camera"),
    ("takeoff.model.csv", "Model takeoff: CSV", "", "{} → the picked rows as CSV through the host's save"),
    ("takeoff.model.openings", "Model takeoff: openings CSV", "", "{} → the door and window schedule as CSV"),
    (
        "takeoff.model.add",
        "Model takeoff: add to the takeoff",
        "",
        "{} → the picked rows as a quantities file, imported into the open takeoff (one undo step)",
    ),
];

/// The model takeoff window's state (one per Studio window).
pub struct ModelTakeoff {
    /// the window is shown
    pub open: bool,
    /// the read model (`read_model` through cc-io-ifc), never mutated here
    pub model: Option<Value>,
    /// the IFC file's name
    pub file_name: String,
    /// the panel state (`panel.js`)
    pub panel: Option<PanelState>,
    /// the camera and picking math for the 3D preview (`view3d.js`); None when nothing is drawable
    pub view: Option<View>,
    /// the last status line of the window
    pub message: String,
    /// where the Add button imports when no PDF takeoff is open
    pub local: cc_takeoff::model::Takeoff,
    /// the last quantities file handed to Add
    pub last_file: Option<Value>,
    /// the last CSV the window produced (name, text)
    pub last_saved: Option<(String, String)>,
}

impl Default for ModelTakeoff {
    fn default() -> Self {
        ModelTakeoff {
            open: false,
            model: None,
            file_name: String::new(),
            panel: None,
            view: None,
            message: String::new(),
            local: cc_takeoff::model::Takeoff::default(),
            last_file: None,
            last_saved: None,
        }
    }
}

impl ModelTakeoff {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Show a read model in the window (`by` type, metric, a view when anything is drawable).
    pub fn open_model(&mut self, file_name: &str, model: Value) -> Result<(), String> {
        if model.get("elements").and_then(Value::as_array).is_none() {
            return Err("takeoff.model.open: the IFC reader returned no elements".into());
        }
        let panel = PanelState::new(&model, file_name, "metric", true);
        let view = model.get("elements").and_then(View::new);
        self.file_name = file_name.to_string();
        self.model = Some(model);
        self.panel = Some(panel);
        self.view = view;
        self.open = true;
        self.message.clear();
        Ok(())
    }

    /// Read IFC bytes and show the model.
    pub fn open_bytes(&mut self, file_name: &str, bytes: &[u8]) -> Result<(), String> {
        let model = cc_takeoff::model_read::read_model(bytes, true, cc_takeoff::model_read::MESH_BUDGET)?;
        self.open_model(file_name, model)
    }

    /// The panel's current view for the window (with no existing takeoff quantities).
    pub fn render_view(&self) -> Option<RenderView> {
        let model = self.model.as_ref()?;
        let panel = self.panel.as_ref()?;
        let made = iso_now();
        let host = Host {
            file_name: &self.file_name,
            source: None,
            booleans: model.get("booleans").and_then(Value::as_bool),
            existing: &[],
            names: &[],
            app: Some("Model"),
            made: &made,
        };
        Some(panel.render_view(model, &host, &|k, v| words(k, v)))
    }
}

/// `new Date(ms).toISOString()` (as takeofftools' stamp helper).
fn iso_now() -> String {
    let ms = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64);
    let s = cc_io_takeoff::xlsx::Stamp::from_ms(ms);
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z", s.year, s.month, s.day, s.hour, s.min, s.sec, s.ms)
}

/// `t(key, vars)` over the takeoff catalogs for the panel (which calls `t` with a JSON object of fills).
pub fn words(key: &str, vars: &Value) -> String {
    if vars.is_null() {
        return cc_takeoff::i18n::t(key);
    }
    let mut fills: Vec<(&str, cc_takeoff::i18n::F)> = Vec::new();
    if let Some(o) = vars.as_object() {
        for (k, v) in o {
            let f = match v {
                Value::Number(x) => cc_takeoff::i18n::F::N(x.as_f64().unwrap_or(0.0)),
                Value::String(s) => cc_takeoff::i18n::F::S(s.clone()),
                Value::Bool(b) => cc_takeoff::i18n::F::S(b.to_string()),
                Value::Null => cc_takeoff::i18n::F::S(String::new()),
                other => cc_takeoff::i18n::F::S(cc_takeoff::jv::to_string(Some(other))),
            };
            fills.push((k.as_str(), f));
        }
    }
    cc_takeoff::i18n::tf(key, &fills)
}

/// Save a text file through the host; without a saver the text stays in `last_saved` and the message says so.
fn save_text(app: &mut UiApp, name: String, text: String) -> Result<(), String> {
    app.model_takeoff.last_saved = Some((name.clone(), text.clone()));
    if let Some(save) = app.services.save.as_mut() {
        let to = save(&name, text.into_bytes())?;
        app.message = match to {
            Some(to) => cc_takeoff::i18n::tf("file.written", &[("file", cc_takeoff::i18n::F::S(to))]),
            None => name,
        };
    } else {
        app.model_takeoff.message = format!("{name}: {} bytes kept (saving is not available here)", text.len());
    }
    Ok(())
}

fn panel_mut<'a>(app: &'a mut UiApp, id: &str) -> Result<&'a mut PanelState, String> {
    app.model_takeoff.panel.as_mut().ok_or_else(|| format!("{id}: open an IFC model first (takeoff.model.open)"))
}

fn model_ref<'a>(app: &'a UiApp, id: &str) -> Result<&'a Value, String> {
    app.model_takeoff.model.as_ref().ok_or_else(|| format!("{id}: open an IFC model first (takeoff.model.open)"))
}

/// Run one of [`COMMANDS`].
pub fn run(app: &mut UiApp, id: &str, params: &Params) -> Result<(), String> {
    let name = params.name.clone().unwrap_or_default();
    let now = iso_now();
    match id {
        "takeoff.model.open" => {
            let file = if !name.is_empty() {
                let read = app.services.read_path.as_mut().ok_or("takeoff.model.open: reading files by path is not available here")?;
                read(&name)?
            } else if let Some(pick) = app.services.pick_open.as_mut() {
                match pick() {
                    Some(Ok(f)) => f,
                    Some(Err(e)) => return Err(e),
                    None => return Err("takeoff.model.open: no file picked".into()),
                }
            } else {
                return Err("takeoff.model.open: no file picker on this platform (name = path)".into());
            };
            let model = cc_takeoff::model_read::read_model(&file.bytes, true, cc_takeoff::model_read::MESH_BUDGET)?;
            app.model_takeoff.open_model(&file.name, model)?;
        }
        "takeoff.model.sample" => {
            let model = cc_takeoff::model_read::read_model(crate::SAMPLE_IFC, true, cc_takeoff::model_read::MESH_BUDGET)?;
            app.model_takeoff.open_model("bimcraft-house.ifc", model)?;
        }
        "takeoff.model.close" => {
            app.model_takeoff.open = false;
        }
        "takeoff.model.by" => {
            if !BY.contains(&name.as_str()) {
                return Err(format!("takeoff.model.by: unknown grouping {name} (class, type, level, material, layer, size)"));
            }
            let model = model_ref(app, id)?.clone();
            let panel = panel_mut(app, id)?;
            panel.by = name;
            panel.regroup(&model);
        }
        "takeoff.model.units" => {
            if name != "imperial" && name != "metric" {
                return Err(format!("takeoff.model.units: unknown units {name} (imperial, metric)"));
            }
            panel_mut(app, id)?.units = name;
        }
        "takeoff.model.name" => {
            panel_mut(app, id)?.name = name;
        }
        "takeoff.model.filter" => {
            panel_mut(app, id)?.filter = name;
        }
        "takeoff.model.pick" => {
            let model = model_ref(app, id)?.clone();
            let panel = panel_mut(app, id)?;
            let w = |k: &str, v: &Value| words(k, v);
            match name.as_str() {
                "all" => {
                    let shown = panel.shown_indices(&w);
                    panel.pick_all(true, &shown);
                }
                "none" => {
                    let shown = panel.shown_indices(&w);
                    panel.pick_all(false, &shown);
                }
                other => {
                    if let Some(rest) = other.strip_prefix("toggle:") {
                        let on = !panel.is_picked(rest);
                        panel.set_pick(rest, on);
                    } else if let Some((rid, val)) = other.rsplit_once('=') {
                        let on = match val {
                            "on" | "true" | "1" => true,
                            "off" | "false" | "0" => false,
                            _ => return Err("takeoff.model.pick: value is on|off".into()),
                        };
                        if !panel.rows.iter().any(|r| r.get("id").and_then(Value::as_str) == Some(rid)) {
                            return Err(format!("takeoff.model.pick: no row {rid}"));
                        }
                        panel.set_pick(rid, on);
                    } else {
                        return Err(format!("takeoff.model.pick: unknown pick {other} (all, none, toggle:<row id>, <row id>=on|off)"));
                    }
                }
            }
            let _ = model;
        }
        "takeoff.model.select" => {
            let w = |k: &str, v: &Value| words(k, v);
            let id_arg = if name.is_empty() || name == "none" { None } else { Some(name.as_str()) };
            let ids: Option<Vec<Value>> = {
                let panel = panel_mut(app, id)?;
                let focus = panel.select_row(id_arg, true, &w);
                if focus { panel.focus_ids() } else { None }
            };
            if let Some(ids) = ids {
                if let Some(v) = app.model_takeoff.view.as_mut() {
                    v.focus(&ids);
                }
            }
        }
        "takeoff.model.part" => {
            let w = |k: &str, v: &Value| words(k, v);
            let panel = panel_mut(app, id)?;
            if name.is_empty() {
                panel.picked_part(None, &w);
            } else {
                panel.picked_part(Some(&Value::String(name.clone())), &w);
            }
        }
        "takeoff.model.view3d" => {
            let panel = panel_mut(app, id)?;
            let on = match name.as_str() {
                "on" => true,
                "off" => false,
                _ => !panel.show3d,
            };
            panel.show3d = on;
        }
        "takeoff.model.fit" => {
            let view = app.model_takeoff.view.as_mut().ok_or("takeoff.model.fit: nothing drawable in the model")?;
            view.fit();
        }
        "takeoff.model.reset" => {
            let view = app.model_takeoff.view.as_mut().ok_or("takeoff.model.reset: nothing drawable in the model")?;
            view.reset();
        }
        "takeoff.model.csv" => {
            let w = |k: &str, v: &Value| words(k, v);
            let (file, text) = {
                let panel = app.model_takeoff.panel.as_ref().ok_or("takeoff.model.csv: open an IFC model first")?;
                (panel.csv_name(), panel.csv_text(&w))
            };
            if text.is_empty() {
                return Err("takeoff.model.csv: there are no rows".into());
            }
            save_text(app, file, text)?;
        }
        "takeoff.model.openings" => {
            let w = |k: &str, v: &Value| words(k, v);
            let model = model_ref(app, id)?.clone();
            let (file, text) = {
                let panel = app.model_takeoff.panel.as_ref().ok_or("takeoff.model.openings: open an IFC model first")?;
                let list = cc_takeoff::model_rows::openings_schedule(&model);
                (panel.openings_name(), cc_takeoff::model_rows::openings_csv(&list, &w, &panel.units))
            };
            if cc_takeoff::model_rows::openings_schedule(&model).is_empty() {
                return Err("takeoff.model.openings: the model has no doors or windows".into());
            }
            save_text(app, file, text)?;
        }
        "takeoff.model.add" => {
            let w = |k: &str, v: &Value| words(k, v);
            let file = {
                let panel = app.model_takeoff.panel.as_ref().ok_or("takeoff.model.add: open an IFC model first")?;
                panel
                    .add_file(&w, Some("Model"), &now)
                    .ok_or_else(|| format!("takeoff.model.add: nothing picked, or more than {} quantities", MAX_ITEMS as i64))?
            };
            let qf = cc_takeoff::fixedqty::read_quantities(&file);
            if qf.get("ok") != Some(&Value::Bool(true)) {
                return Err(format!(
                    "takeoff.model.add: {}",
                    qf.get("error").and_then(Value::as_str).unwrap_or("the quantities file was refused")
                ));
            }
            let res = if let Some(p) = app.pdf.as_mut() {
                p.sync_takeoff();
                cc_takeoff::fixedqty::import_quantities(&mut p.takeoff.tk, &qf, &now)?
            } else {
                cc_takeoff::fixedqty::import_quantities(&mut app.model_takeoff.local, &qf, &now)?
            };
            let num = |k: &str| res.get(k).and_then(Value::as_f64).unwrap_or(0.0);
            let (added, updated, same) = (num("added"), num("updated"), num("same"));
            app.model_takeoff.last_file = Some(file);
            app.model_takeoff.message = format!("Added {added:.0} quantities, updated {updated:.0}, unchanged {same:.0}.");
            app.model_takeoff.open = false;
        }
        other => return Err(format!("takeoffmodel: unknown command {other}")),
    }
    Ok(())
}

fn bbox6(e: &Value) -> Option<[f64; 6]> {
    let a = e.get("bbox")?.as_array()?;
    Some([a.get(0)?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?, a.get(3)?.as_f64()?, a.get(4)?.as_f64()?, a.get(5)?.as_f64()?])
}

fn chan(x: f64) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn rgb_color(c: [f64; 3]) -> egui::Color32 {
    egui::Color32::from_rgb(chan(c[0]), chan(c[1]), chan(c[2]))
}

fn clip_point(m: &[f64; 16], p: [f64; 3]) -> [f64; 4] {
    [
        m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12],
        m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13],
        m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14],
        m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15],
    ]
}

fn screen_of(c: [f64; 4], w: f64, h: f64) -> Option<(f64, f64)> {
    if c[3] <= 1e-6 {
        return None;
    }
    let x = c[0] / c[3] * 0.5 + 0.5;
    let y = 1.0 - (c[1] / c[3] * 0.5 + 0.5);
    Some((x * w, y * h))
}

/// Project a 3D segment through the view-projection matrix, clipping it at the near plane where w is positive.
fn project_line(m: &[f64; 16], w: f64, h: f64, a: [f64; 3], b: [f64; 3]) -> Option<((f64, f64), (f64, f64))> {
    let mut ca = clip_point(m, a);
    let mut cb = clip_point(m, b);
    let eps = 1e-6;
    if ca[3] <= eps && cb[3] <= eps {
        return None;
    }
    if ca[3] <= eps {
        let t = (eps - ca[3]) / (cb[3] - ca[3]);
        ca = [ca[0] + (cb[0] - ca[0]) * t, ca[1] + (cb[1] - ca[1]) * t, ca[2] + (cb[2] - ca[2]) * t, eps];
    } else if cb[3] <= eps {
        let t = (eps - cb[3]) / (ca[3] - cb[3]);
        cb = [cb[0] + (ca[0] - cb[0]) * t, cb[1] + (ca[1] - cb[1]) * t, cb[2] + (ca[2] - cb[2]) * t, eps];
    }
    Some((screen_of(ca, w, h)?, screen_of(cb, w, h)?))
}

struct Act {
    id: &'static str,
    name: Option<String>,
}

fn row_text(r: &cc_takeoff::model_panel::RowView) -> String {
    let mut s = r.label.clone();
    for extra in [&r.size, &r.storey, &r.boxes_text, &r.from_file] {
        if let Some(x) = extra {
            if !x.is_empty() {
                s.push_str(" · ");
                s.push_str(x);
            }
        }
    }
    s
}

/// The 3D preview: wireframe boxes in the row's colour, dimmed unless lit, projected with the view math; drag orbits,
/// Shift or right-drag pans, the wheel zooms, a click picks a part (through `view.pick_at`).
fn preview(ui: &mut egui::Ui, view: &mut View, paint: &Paint, tk: &Tokens, acts: &mut Vec<Act>) {
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("Fit").clicked() {
            view.fit();
        }
        if ui.small_button("Reset").clicked() {
            view.reset();
        }
        ui.label(
            RichText::new("3D preview (wireframe boxes, no WebGL): drag orbits · Shift/right-drag pans · wheel zooms · click a part")
                .small()
                .color(tk.text_dim),
        );
    });
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(80.0), 240.0), egui::Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, tk.canvas_bg);
    let w = f64::from(rect.width());
    let h = f64::from(rect.height());
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    if response.dragged() {
        let d = response.drag_delta();
        let pan = ui.input(|i| i.modifiers.shift)
            || response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle);
        if pan {
            view.pan(f64::from(d.x), f64::from(d.y), h);
        } else {
            view.orbit(f64::from(d.x), f64::from(d.y));
        }
    }
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll != 0.0 {
            view.zoom(f64::from(scroll));
        }
    }
    let m = view.view_projection(w, h);
    let edges: [(usize, usize); 12] = [(0, 1), (1, 3), (3, 2), (2, 0), (4, 5), (5, 7), (7, 6), (6, 4), (0, 4), (1, 5), (2, 6), (3, 7)];
    for e in view.drawable.clone() {
        let id = e.get("id").cloned().unwrap_or(Value::Null);
        if paint.hidden.iter().any(|h| *h == id) {
            continue;
        }
        let dim = paint.lit.as_ref().is_some_and(|l| !l.iter().any(|x| *x == id));
        let col = if dim {
            egui::Color32::from_rgba_unmultiplied(200, 204, 212, 70)
        } else {
            let c = paint.colors.iter().find(|(k, _)| *k == id).map_or([0.62, 0.66, 0.72], |(_, c)| *c);
            rgb_color(c)
        };
        let Some(b) = bbox6(&e) else { continue };
        let corners = [
            [b[0], b[1], b[2]],
            [b[3], b[1], b[2]],
            [b[3], b[4], b[2]],
            [b[0], b[4], b[2]],
            [b[0], b[1], b[5]],
            [b[3], b[1], b[5]],
            [b[3], b[4], b[5]],
            [b[0], b[4], b[5]],
        ];
        for &(ia, ib) in &edges {
            let (Some(pa), Some(pb)) = (corners.get(ia).copied(), corners.get(ib).copied()) else { continue };
            if let Some((a, c)) = project_line(&m, w, h, pa, pb) {
                painter.line_segment(
                    [rect.min + egui::vec2(a.0 as f32, a.1 as f32), rect.min + egui::vec2(c.0 as f32, c.1 as f32)],
                    egui::Stroke::new(1.0, col),
                );
            }
        }
    }
    if response.clicked_by(egui::PointerButton::Primary) {
        if let Some(p) = response.interact_pointer_pos() {
            let scene = Scene { colors: paint.colors.clone(), hidden: paint.hidden.clone(), lit: paint.lit.clone() };
            let vr = VRect { left: f64::from(rect.left()), top: f64::from(rect.top()), width: w, height: h };
            if let Value::String(id) = view.pick_at(f64::from(p.x), f64::from(p.y), vr, &scene) {
                acts.push(Act { id: "takeoff.model.part", name: Some(id) });
            }
        }
    }
}

/// The model takeoff window.
pub fn window(app: &mut UiApp, ctx: &egui::Context) {
    if !app.model_takeoff.open {
        return;
    }
    let tk = app.tokens;
    let mut open = true;
    let mut acts: Vec<Act> = Vec::new();
    egui::Window::new("Model takeoff")
        .id(egui::Id::unique("cc_model_takeoff"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(940.0)
        .default_height(680.0)
        .show(ctx, |ui| {
            let state = &mut app.model_takeoff;
            let Some(model) = state.model.as_ref() else {
                ui.label("No model open. Use takeoff.model.open or takeoff.model.sample.");
                return;
            };
            let made = iso_now();
            let render = {
                let Some(panel) = state.panel.as_ref() else { return };
                let host = Host {
                    file_name: &state.file_name,
                    source: None,
                    booleans: model.get("booleans").and_then(Value::as_bool),
                    existing: &[],
                    names: &[],
                    app: Some("Model"),
                    made: &made,
                };
                panel.render_view(model, &host, &|k, v| words(k, v))
            };
            ui.horizontal_wrapped(|ui| {
                if ui.button("Open IFC…").clicked() {
                    acts.push(Act { id: "takeoff.model.open", name: None });
                }
                if ui.button("Sample house").clicked() {
                    acts.push(Act { id: "takeoff.model.sample", name: None });
                }
                ui.label(RichText::new(&state.file_name).strong());
            });
            ui.label(RichText::new(&render.summary).small().color(tk.text_dim));
            for note in [&render.source_note, &render.boxes_note, &render.booleans_note] {
                if let Some(n) = note {
                    ui.label(RichText::new(n).color(egui::Color32::from_rgb(0xb2, 0x6a, 0x00)));
                }
            }
            if let Some(panel) = state.panel.as_mut() {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut panel.name).desired_width(220.0));
                    ui.label("By");
                    egui::ComboBox::from_id_salt("mt_by").selected_text(panel.by.clone()).show_ui(ui, |ui| {
                        for b in BY {
                            if ui.selectable_label(panel.by == b, b).clicked() && panel.by != b {
                                panel.by = b.to_string();
                                panel.regroup(model);
                            }
                        }
                    });
                    ui.label("Units");
                    for u in ["imperial", "metric"] {
                        if ui.selectable_label(panel.units == u, u).clicked() {
                            panel.units = u.to_string();
                        }
                    }
                    ui.label("Filter");
                    ui.add(egui::TextEdit::singleline(&mut panel.filter).desired_width(160.0));
                    if render.drawable_exists {
                        ui.checkbox(&mut panel.show3d, "3D view");
                    }
                });
            }
            if render.drawable_exists {
                if let Some(n) = &render.capped_note {
                    ui.label(RichText::new(n).small().color(tk.text_dim));
                }
                if let Some(n) = &render.lit_note {
                    ui.label(RichText::new(n).small().color(tk.text_dim));
                }
            }
            let show_preview = state.panel.as_ref().is_some_and(|p| p.show3d);
            if show_preview && render.drawable_exists {
                let paint = match (state.panel.as_ref(), state.model.as_ref()) {
                    (Some(p), Some(m)) => p.paint(m),
                    _ => return,
                };
                if let Some(view) = state.view.as_mut() {
                    preview(ui, view, &paint, &tk, &mut acts);
                }
            } else if !render.drawable_exists {
                ui.label(
                    RichText::new("No drawable meshes to preview (rooms and box-only elements are not drawn).").small().color(tk.text_dim),
                );
            }
            ui.separator();
            egui::ScrollArea::vertical().id_salt("mt_rows").max_height(280.0).show(ui, |ui| {
                egui::Grid::new("mt_grid").num_columns(8).striped(true).min_col_width(8.0).show(ui, |ui| {
                    ui.label("");
                    ui.label(RichText::new(&render.header_label).strong());
                    ui.label(RichText::new(&render.count_label).strong());
                    for l in &render.column_labels {
                        ui.label(RichText::new(l).strong());
                    }
                    ui.end_row();
                    let Some(panel) = state.panel.as_mut() else { return };
                    let w = |k: &str, v: &Value| words(k, v);
                    for b in &render.body {
                        match b {
                            BodyRow::Head { group, .. } => {
                                ui.label(RichText::new(group).strong());
                                for _ in 1..8 {
                                    ui.label("");
                                }
                                ui.end_row();
                            }
                            BodyRow::Row(row) => {
                                let mut checked = row.picked;
                                if ui.checkbox(&mut checked, "").on_hover_text(&row.aria_pick).changed() {
                                    panel.set_pick(&row.id, checked);
                                }
                                ui.horizontal(|ui| {
                                    let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                                    ui.painter().rect_filled(r, 2.0, rgb_color(color_of(row.index)));
                                    let resp = ui.selectable_label(row.selected, row_text(row));
                                    if resp.clicked() {
                                        let target = if row.selected { None } else { Some(row.id.as_str()) };
                                        let focus = panel.select_row(target, true, &w);
                                        if focus && let Some(ids) = panel.focus_ids() {
                                            if let Some(v) = state.view.as_mut() {
                                                v.focus(&ids);
                                            }
                                        }
                                    }
                                });
                                ui.label(&row.count);
                                for cell in &row.cells {
                                    match cell {
                                        CellView::Empty => {
                                            ui.label("");
                                        }
                                        CellView::None { title } => {
                                            ui.label("—").on_hover_text(title);
                                        }
                                        CellView::Value { shown, title, .. } => {
                                            let resp = ui.label(shown);
                                            if let Some(title) = title {
                                                resp.on_hover_text(title);
                                            }
                                        }
                                    }
                                }
                                ui.end_row();
                            }
                        }
                    }
                });
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let warn = egui::Color32::from_rgb(0xb2, 0x6a, 0x00);
                ui.label(RichText::new(&render.count_text).color(if render.count_warn { warn } else { tk.text_dim }));
                if ui.add_enabled(render.csv_enabled, egui::Button::new(&render.csv_label)).clicked() {
                    acts.push(Act { id: "takeoff.model.csv", name: None });
                }
                if render.openings_available {
                    if let Some(l) = &render.openings_label {
                        if ui.button(l).clicked() {
                            acts.push(Act { id: "takeoff.model.openings", name: None });
                        }
                    }
                }
                if ui.add_enabled(render.add_enabled, egui::Button::new(&render.add_label)).clicked() {
                    acts.push(Act { id: "takeoff.model.add", name: None });
                }
                if ui.button(&render.close_label).clicked() {
                    acts.push(Act { id: "takeoff.model.close", name: None });
                }
            });
            ui.label(RichText::new(&render.how).small().color(tk.text_dim));
            if !state.message.is_empty() {
                ui.label(RichText::new(&state.message).small().color(tk.text_dim));
            }
        });
    if !open {
        app.model_takeoff.open = false;
    }
    for a in acts {
        let p = Params { name: a.name, ..Default::default() };
        if let Err(e) = app.run(a.id, &p) {
            app.error = Some(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn run(app: &mut UiApp, id: &str, name: Option<&str>) -> Result<(), String> {
        app.run(id, &Params { name: name.map(str::to_string), ..Default::default() })
    }

    #[test]
    fn model_takeoff_commands_and_panel() {
        let mut app = UiApp::default();
        run(&mut app, "takeoff.model.sample", None).unwrap();
        assert!(app.model_takeoff.open);
        assert_eq!(app.model_takeoff.file_name, "bimcraft-house.ifc");
        {
            let panel = app.model_takeoff.panel.as_ref().unwrap();
            assert_eq!(panel.by, "type");
            assert_eq!(panel.units, "metric");
            assert!(panel.show3d);
            assert!(!panel.rows.is_empty());
            assert_eq!(panel.pick.len(), panel.rows.len());
        }
        assert!(app.model_takeoff.view.is_some());
        let view = app.model_takeoff.render_view().unwrap();
        assert!(view.elements > 0.0);
        assert_eq!(view.drawable, 48, "the sample's drawable elements (53 elements, 5 rooms)");
        assert_eq!(view.shown.len(), app.model_takeoff.panel.as_ref().map_or(0, |p| p.shown_indices(&|k, v| words(k, v)).len()));
        let rows = view.shown.len();

        // units, by, name, filter
        run(&mut app, "takeoff.model.units", Some("imperial")).unwrap();
        assert_eq!(app.model_takeoff.panel.as_ref().unwrap().units, "imperial");
        run(&mut app, "takeoff.model.by", Some("material")).unwrap();
        assert_eq!(app.model_takeoff.panel.as_ref().unwrap().by, "material");
        assert!(run(&mut app, "takeoff.model.by", Some("nonsense")).is_err());
        run(&mut app, "takeoff.model.by", Some("type")).unwrap();
        app.run("takeoff.model.name", &Params::default()).unwrap();
        assert_eq!(app.model_takeoff.panel.as_ref().unwrap().name, "");
        run(&mut app, "takeoff.model.name", Some("House")).unwrap();
        run(&mut app, "takeoff.model.filter", Some("DOOR")).unwrap();
        let w = |k: &str, v: &Value| words(k, v);
        let shown = app.model_takeoff.panel.as_ref().unwrap().shown_indices(&w);
        assert_eq!(shown.len(), 4, "the door rows (the sample house has four door rows by type)");
        run(&mut app, "takeoff.model.filter", Some("")).unwrap();

        // pick none/all, select, part
        run(&mut app, "takeoff.model.pick", Some("none")).unwrap();
        assert!(app.model_takeoff.panel.as_ref().unwrap().pick.is_empty());
        assert!(app.model_takeoff.panel.as_ref().unwrap().file(&w, Some("Model"), "2026-01-01T00:00:00Z").is_null());
        run(&mut app, "takeoff.model.pick", Some("all")).unwrap();
        assert_eq!(app.model_takeoff.panel.as_ref().unwrap().pick.len(), app.model_takeoff.panel.as_ref().unwrap().rows.len());
        let first = app.model_takeoff.panel.as_ref().unwrap().rows[0].get("id").and_then(Value::as_str).unwrap_or("").to_string();
        run(&mut app, "takeoff.model.select", Some(&first)).unwrap();
        assert_eq!(app.model_takeoff.panel.as_ref().unwrap().sel.as_deref(), Some(first.as_str()));
        run(&mut app, "takeoff.model.select", Some("none")).unwrap();
        assert_eq!(app.model_takeoff.panel.as_ref().unwrap().sel, None);
        // the wall element e1? use an element id from the first row's ids
        let elem = app.model_takeoff.panel.as_ref().unwrap().rows[0]
            .get("ids")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if !elem.is_empty() {
            run(&mut app, "takeoff.model.part", Some(&elem)).unwrap();
            assert!(app.model_takeoff.panel.as_ref().unwrap().sel.is_some());
        }

        // 3D toggles, fit, reset
        run(&mut app, "takeoff.model.view3d", Some("off")).unwrap();
        assert!(!app.model_takeoff.panel.as_ref().unwrap().show3d);
        run(&mut app, "takeoff.model.view3d", Some("on")).unwrap();
        run(&mut app, "takeoff.model.by", Some("type")).unwrap();
        let first_row = app.model_takeoff.panel.as_ref().unwrap().rows[0].get("id").and_then(Value::as_str).unwrap_or("").to_string();
        run(&mut app, "takeoff.model.pick", Some(&format!("{first_row}=off"))).unwrap();
        assert!(!app.model_takeoff.panel.as_ref().unwrap().is_picked(&first_row));
        run(&mut app, "takeoff.model.pick", Some(&format!("toggle:{first_row}"))).unwrap();
        assert!(app.model_takeoff.panel.as_ref().unwrap().is_picked(&first_row));
        run(&mut app, "takeoff.model.select", Some(&first_row)).unwrap();
        run(&mut app, "takeoff.model.fit", None).unwrap();
        {
            let v = app.model_takeoff.view.as_ref().unwrap();
            assert_eq!(v.cam.dist, v.home.dist);
            assert_eq!(v.cam.target, v.centre);
        }
        run(&mut app, "takeoff.model.reset", None).unwrap();

        // csv / openings through the host save
        let saved: Rc<RefCell<Vec<(String, usize)>>> = Rc::new(RefCell::new(Vec::new()));
        let s2 = saved.clone();
        app.services.save = Some(Box::new(move |name: &str, bytes: Vec<u8>| {
            s2.borrow_mut().push((name.to_string(), bytes.len()));
            Ok(Some(name.to_string()))
        }));
        run(&mut app, "takeoff.model.csv", None).unwrap();
        run(&mut app, "takeoff.model.openings", None).unwrap();
        assert_eq!(saved.borrow().len(), 2);
        assert!(saved.borrow()[0].0.ends_with("-takeoff.csv"));
        assert!(saved.borrow()[1].0.ends_with("-openings.csv"));
        assert!(saved.borrow()[0].1 > 100);
        assert!(saved.borrow()[1].1 > 50);
        assert!(app.model_takeoff.last_saved.as_ref().is_some_and(|(n, t)| n.ends_with("-openings.csv") && !t.is_empty()));

        // add: imports into the window's own takeoff (no PDF open) and closes
        run(&mut app, "takeoff.model.add", None).unwrap();
        assert!(app.model_takeoff.last_file.is_some());
        assert!(!app.model_takeoff.open);
        let items = app.model_takeoff.local.state.get("items").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
        assert!(items >= rows, "the picked rows became takeoff items");
        assert!(app.model_takeoff.message.contains("Added"));

        // close
        app.model_takeoff.open = true;
        run(&mut app, "takeoff.model.close", None).unwrap();
        assert!(!app.model_takeoff.open);
        // the panel stays usable while the window is closed; an unknown command is refused
        run(&mut app, "takeoff.model.by", Some("type")).unwrap();
        assert!(run(&mut app, "takeoff.model.nope", None).is_err());
    }

    #[test]
    fn model_takeoff_open_uses_the_path_service() {
        let mut app = UiApp::default();
        app.services.read_path = Some(Box::new(|path: &str| {
            Ok(crate::ImportedFile { name: "house.ifc".into(), bytes: crate::SAMPLE_IFC.to_vec(), dir: Some(path.to_string()) })
        }));
        run(&mut app, "takeoff.model.open", Some("/tmp/house.ifc")).unwrap();
        assert!(app.model_takeoff.open);
        assert_eq!(app.model_takeoff.file_name, "house.ifc");
        assert_eq!(app.model_takeoff.panel.as_ref().unwrap().name, "house");
        assert!(app.model_takeoff.panel.as_ref().unwrap().rows.len() > 0);
        assert!(app.model_takeoff.view.is_some());
        // no picker and no path
        let mut app2 = UiApp::default();
        assert!(run(&mut app2, "takeoff.model.open", None).is_err());
    }
}
