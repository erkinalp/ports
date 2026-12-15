//! The GIS analysis and attribute table tools on the project's own layers (`gis-analysis-run.js`, `gis-table-run.js`),
//! as `civil.gis.analysis` and `civil.gis.table` commands; every tool that makes something or edits a cell is one undo
//! step of the project, and the result is said on the status line / report.

#![allow(
    clippy::question_mark,
    clippy::collapsible_if,
    clippy::needless_lifetimes,
    clippy::too_many_lines,
    clippy::too_many_arguments,
    clippy::needless_pass_by_ref_mut,
    clippy::ptr_arg,
    clippy::map_unwrap_or,
    clippy::unnecessary_lazy_evaluations,
    clippy::single_match_else,
    clippy::manual_map,
    clippy::option_map_unit_fn,
    clippy::redundant_closure,
    clippy::redundant_closure_for_method_calls,
    clippy::type_complexity,
    clippy::indexing_slicing,
    clippy::manual_contains,
    clippy::unnecessary_cast,
    clippy::redundant_pattern_matching
)]

use cc_civil::gis_run as run;
use cc_civil::gis_symbology as gs;
use cc_civil::js::arr;
use serde_json::{Map, Value, json};

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("gis: {e}"))
}

fn ids(v: Option<&Value>) -> Option<Vec<usize>> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).filter_map(|x| usize::try_from(x).ok()).collect())
}

/// `civil.gis.analysis`: JSON `{buffer | overlay | dissolve | join | select | fromSelection | stats | measureSelection | calcGeometry}`.
pub fn analysis_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    let result = if let Some(o) = v.get("buffer") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.analysis: buffer.id")?;
        run::buffer(&mut cv.project, id, o)
    } else if let Some(o) = v.get("overlay") {
        let (a, b, op) = (
            o.get("a").and_then(Value::as_str).ok_or("gis.analysis: overlay.a")?,
            o.get("b").and_then(Value::as_str).ok_or("gis.analysis: overlay.b")?,
            o.get("op").and_then(Value::as_str).ok_or("gis.analysis: overlay.op")?,
        );
        run::overlay(&mut cv.project, a, b, op, o)
    } else if let Some(o) = v.get("dissolve") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.analysis: dissolve.id")?;
        run::dissolve(&mut cv.project, id, o.get("field").and_then(Value::as_str), o)
    } else if let Some(o) = v.get("join") {
        let t = o.get("target").and_then(Value::as_str).ok_or("gis.analysis: join.target")?;
        let s = o.get("source").and_then(Value::as_str).ok_or("gis.analysis: join.source")?;
        run::join(&mut cv.project, t, s, o)
    } else if let Some(o) = v.get("select") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.analysis: select.id")?;
        run::select(&cv.project, id, o.get("text").and_then(Value::as_str).unwrap_or(""))
    } else if let Some(o) = v.get("fromSelection") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.analysis: fromSelection.id")?;
        let ix = ids(o.get("indices")).unwrap_or_default();
        run::from_selection(&mut cv.project, id, &ix, o)
    } else if let Some(o) = v.get("stats") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.analysis: stats.id")?;
        run::stats(&cv.project, id, o.get("field").and_then(Value::as_str), o.get("by").and_then(Value::as_str))
    } else if let Some(o) = v.get("measureSelection") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.analysis: measureSelection.id")?;
        run::measure_selection(&cv.project, id, &ids(o.get("indices")).unwrap_or_default())
    } else if let Some(o) = v.get("calcGeometry") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.analysis: calcGeometry.id")?;
        run::calc_geometry(&mut cv.project, id)
    } else {
        return Err("gis.analysis: buffer, overlay, dissolve, join, select, fromSelection, stats, measureSelection or calcGeometry".into());
    };
    let ok = result.get("ok").and_then(Value::as_bool);
    if ok == Some(false) {
        let e = result.get("error").cloned().unwrap_or(Value::Null);
        cv.message = token(&run::describe_analysis(Some(&e)), &e);
        return Err(cv.message.clone());
    }
    cv.message = say(&result);
    cv.report = result_lines(&result);
    Ok(())
}

fn token(desc: &str, e: &Value) -> String {
    if desc.is_empty() { format!("gis: {}", e.get("code").and_then(Value::as_str).unwrap_or("error")) } else { desc.to_string() }
}
fn say(r: &Value) -> String {
    if let Some(id) = r.get("id").and_then(Value::as_str) {
        format!("GIS layer {id} · {} feature(s)", r.get("count").and_then(Value::as_u64).unwrap_or(0))
    } else if let Some(ix) = r.get("indices") {
        format!("selected {} of {} feature(s)", ix.as_array().map_or(0, Vec::len), r.get("total").and_then(Value::as_u64).unwrap_or(0))
    } else if r.get("rows").is_some() {
        format!("statistics: {} group(s)", r.get("rows").and_then(Value::as_array).map_or(0, Vec::len))
    } else {
        "gis: done".into()
    }
}
fn result_lines(r: &Value) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(rows) = r.get("rows").and_then(Value::as_array) {
        for g in rows.iter().take(40) {
            out.push(format!(
                "{}: count {} · n {} · sum {} · mean {}",
                g.get("key").and_then(Value::as_str).unwrap_or(""),
                g.get("count").and_then(Value::as_u64).unwrap_or(0),
                g.get("n").and_then(Value::as_u64).unwrap_or(0),
                g.get("sum").cloned().unwrap_or(Value::Null),
                g.get("mean").cloned().unwrap_or(Value::Null)
            ));
        }
    }
    if !r.get("notes").map_or(true, Value::is_null) {
        out.push(format!("notes: {}", r.get("notes").cloned().unwrap_or(Value::Null)));
    }
    out
}

/// `civil.gis.table`: JSON `{editCell | addField | renameField | removeField | calc | csv | symbology}`.
pub fn table_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    let result = if let Some(o) = v.get("editCell") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.table: editCell.id")?;
        let i = o.get("i").and_then(Value::as_u64).and_then(|x| usize::try_from(x).ok()).ok_or("gis.table: editCell.i")?;
        let field = o.get("field").and_then(Value::as_str).ok_or("gis.table: editCell.field")?;
        run::edit_cell(&mut cv.project, id, i, field, o.get("raw").unwrap_or(&Value::Null))
    } else if let Some(o) = v.get("addField") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.table: addField.id")?;
        run::table_add_field(
            &mut cv.project,
            id,
            o.get("name").and_then(Value::as_str).unwrap_or(""),
            o.get("type").and_then(Value::as_str).unwrap_or("text"),
        )
    } else if let Some(o) = v.get("renameField") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.table: renameField.id")?;
        run::table_rename_field(
            &mut cv.project,
            id,
            o.get("from").and_then(Value::as_str).unwrap_or(""),
            o.get("to").and_then(Value::as_str).unwrap_or(""),
        )
    } else if let Some(o) = v.get("removeField") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.table: removeField.id")?;
        run::table_remove_field(&mut cv.project, id, o.get("name").and_then(Value::as_str).unwrap_or(""))
    } else if let Some(o) = v.get("calc") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.table: calc.id")?;
        run::table_calc(
            &mut cv.project,
            id,
            o.get("target").and_then(Value::as_str).unwrap_or(""),
            o.get("expression").and_then(Value::as_str).unwrap_or(""),
            o,
        )
    } else if let Some(o) = v.get("csv") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.table: csv.id")?;
        return csv_command(cv, id, ids(o.get("indices")).as_deref());
    } else if let Some(o) = v.get("symbology") {
        let id = o.get("id").and_then(Value::as_str).ok_or("gis.table: symbology.id")?;
        sym_command(cv, id, o.get("symbology").unwrap_or(&Value::Null))
    } else {
        return Err("gis.table: editCell, addField, renameField, removeField, calc, csv or symbology".into());
    };
    if result.get("ok").and_then(Value::as_bool) == Some(false) {
        let e = result.get("error").cloned().unwrap_or(Value::Null);
        cv.message = token(&run::describe_table(Some(&e)), &e);
        return Err(cv.message.clone());
    }
    cv.message = if let Some(target) = result.get("target").and_then(Value::as_str) {
        format!(
            "{target}: {} changed, {} empty",
            result.get("changed").and_then(Value::as_u64).unwrap_or(0),
            result.get("nulls").and_then(Value::as_u64).unwrap_or(0)
        )
    } else {
        "gis table: done".into()
    };
    Ok(())
}
fn csv_command(cv: &mut CivilView, id: &str, indices: Option<&[usize]>) -> Result<(), String> {
    let text = run::table_csv(&cv.project, id, indices);
    cv.message = format!("GIS layer {id}: {} CSV row(s)", text.lines().count());
    cv.report = text.lines().take(40).map(str::to_string).collect();
    Ok(())
}
fn sym_command(cv: &mut CivilView, id: &str, sym: &Value) -> Value {
    let layers = cv.project.state.get("gis").and_then(|g| g.get("layers")).and_then(Value::as_array).cloned().unwrap_or_default();
    let Some(l) = layers.iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id)).cloned() else {
        cv.message = "gis.table: no such layer".into();
        return json!({ "ok": false, "error": { "code": "nolayer" } });
    };
    let fields = l.get("fields").cloned().unwrap_or(Value::Array(Vec::new()));
    let cleaned = if sym.is_null() { None } else { gs::clean_symbology(Some(sym), &fields) };
    if !sym.is_null() && cleaned.is_none() && sym.get("mode").and_then(Value::as_str).is_some_and(|m| m != "single") {
        cv.message = "gis.table: symbology refused".into();
        return json!({ "ok": false, "error": { "code": "bad" } });
    }
    let id2 = id.to_string();
    let name = l.get("name").and_then(Value::as_str).unwrap_or("").to_string();
    let label = cc_civil::i18n::t("gis.sym.undo", &[("layer", cc_civil::i18n::F::from(name))]);
    cv.project.change(&label, &mut |s: &mut Value| {
        if let Some(x) = s
            .get_mut("gis")
            .and_then(|g| g.get_mut("layers"))
            .and_then(Value::as_array_mut)
            .and_then(|a| a.iter_mut().find(|q| q.get("id").and_then(Value::as_str) == Some(id2.as_str())))
            && let Some(o) = x.as_object_mut()
        {
            match cleaned.clone() {
                Some(c) => {
                    o.insert("symbology".into(), c);
                }
                None => {
                    o.shift_remove("symbology");
                }
            }
        }
    });
    cv.message = format!("layer {id}: symbology set");
    json!({ "ok": true })
}

/// `civil.gis.move`: JSON `{before, after}` — `moveLayers(project, before, after)`: every layer's coordinates moved from
/// the `before` CRS frame's grid into the `after` CRS frame's project frame, one undo step.
pub fn move_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    let before = v.get("before").cloned().unwrap_or(Value::Null);
    let after = v.get("after").cloned().unwrap_or(Value::Null);
    let fb = cc_io_civil::crs::frame(&before)?.ok_or("gis.move: the before CRS has no frame")?;
    let fa = cc_io_civil::crs::frame(&after)?.ok_or("gis.move: the after CRS has no frame")?;
    let label = cc_civil::i18n::t("layers.undo.moveto", &[("crs", cc_civil::i18n::F::from(cc_civil::js::string_of(after.get("name"))))]);
    let ok = cc_civil::gis_run::transform_layers(&mut cv.project, &label, &|x, y| {
        let g = cc_io_civil::crs::transform(&before, &after, x, y).unwrap_or([Some(x), Some(y)]);
        let _ = &fb;
        {
            let r = fa.from_grid(g[0].unwrap_or(x), g[1].unwrap_or(y));
            (r[0], r[1])
        }
    });
    if ok {
        cv.message = "gis: layers moved to the new CRS".into();
        Ok(())
    } else {
        Err("gis.move: nothing changed".into())
    }
}

/// The GIS tools dialog (gis-analysis-ui, gis-symbology-ui, gis-table-ui, the layer add/move tools): tabs for Analysis,
/// the attribute Table, Symbology and Layers; all edits go through the one-undo-step run tools.
#[derive(Clone, Debug, Default)]
pub struct GisToolsDlg {
    pub tab: u8,
    pub layer: String,
    pub other: String,
    pub field: String,
    pub text: String,
    pub dist: String,
    pub indices: String,
    pub row: String,
    pub cell: String,
    pub new_field: String,
    pub field_type: usize,
    pub rename_to: String,
    pub remove: String,
    pub target: String,
    pub expr: String,
    pub mode: usize,
    pub ramp: usize,
    pub classes: usize,
    pub method: usize,
    pub reverse: bool,
    pub cvd: usize,
    pub size_field: String,
    pub size_min: String,
    pub size_max: String,
    pub fill: bool,
    pub legend: bool,
    pub dx: String,
    pub dy: String,
    pub new_name: String,
}

fn layer_ids(cv: &CivilView) -> Vec<(String, String)> {
    arr(cv.project.state.get("gis").and_then(|g| g.get("layers")))
        .iter()
        .filter_map(|l| Some((l.get("id")?.as_str()?.to_string(), cc_civil::js::string_or_empty(l.get("name")))))
        .collect()
}

fn pick_layer(ui: &mut egui::Ui, id: &str, dlg: &mut GisToolsDlg, layers: &[(String, String)], label: &str) {
    let shown = layers.iter().find(|(i, _)| i == id).map_or(id.to_string(), |(i, n)| format!("{n} ({i})"));
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(200.0).show_ui(ui, |ui| {
        for (i, n) in layers {
            if ui.selectable_label(dlg.layer == *i, format!("{n} ({i})")).clicked() {
                dlg.layer = i.clone();
            }
        }
    });
    let _ = label;
}

fn pick_field(ui: &mut egui::Ui, cv: &CivilView, id: &str, dlg: &mut GisToolsDlg, label: &str) {
    let fields: Vec<String> = arr(cv.project.state.get("gis").and_then(|g| g.get("layers")))
        .iter()
        .find(|l| l.get("id").and_then(Value::as_str) == Some(id))
        .map(|l| arr(l.get("fields")).iter().filter_map(|f| f.get("name").and_then(Value::as_str).map(str::to_string)).collect())
        .unwrap_or_default();
    egui::ComboBox::from_id_salt(format!("{id}-{label}"))
        .selected_text(if dlg.field.is_empty() { "—".into() } else { dlg.field.clone() })
        .show_ui(ui, |ui| {
            for f in &fields {
                if ui.selectable_label(dlg.field == *f, f).clicked() {
                    dlg.field = f.clone();
                }
            }
        });
}

/// `tools_window`: the GIS tools dialog, opened by `civil.gis.tools`.
pub fn tools_window(cv: &mut CivilView, ctx: &egui::Context, tk: &crate::theme::Tokens, acts: &mut Vec<(&'static str, String)>) {
    let Some(mut dlg) = cv.gis_tools_dlg.take() else { return };
    let layers = layer_ids(cv);
    if dlg.layer.is_empty() {
        dlg.layer = layers.first().map(|(i, _)| i.clone()).unwrap_or_default();
    }
    let mut open = true;
    egui::Window::new("GIS tools").open(&mut open).default_width(620.0).show(ctx, |ui| {
        ui.horizontal(|ui| {
            for (tab, name) in ["Analysis", "Table", "Symbology", "Layers"].iter().enumerate() {
                let t = u8::try_from(tab).unwrap_or(0);
                if ui.selectable_label(dlg.tab == t, *name).clicked() {
                    dlg.tab = t;
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Layer").color(tk.text_dim));
            pick_layer(ui, "layer", &mut dlg, &layers, "layer");
            ui.label(egui::RichText::new("Second").color(tk.text_dim));
            let shown = layers.iter().find(|(i, _)| *i == dlg.other).map_or("—".to_string(), |(i, n)| format!("{n} ({i})"));
            egui::ComboBox::from_id_salt("other").selected_text(shown).width(180.0).show_ui(ui, |ui| {
                for (i, n) in &layers {
                    if ui.selectable_label(dlg.other == *i, format!("{n} ({i})")).clicked() {
                        dlg.other = i.clone();
                    }
                }
            });
        });
        ui.separator();
        match dlg.tab {
            0 => {
                ui.horizontal(|ui| {
                    ui.label("Buffer distance");
                    ui.text_edit_singleline(&mut dlg.dist);
                    if ui.button("Buffer").clicked() {
                        let dist = dlg.dist.trim().parse::<f64>().unwrap_or(10.0);
                        let r = run::buffer(&mut cv.project, &dlg.layer, &json!({ "dist": dist, "quarter": 8 }));
                        if r.get("ok") == Some(&Value::Bool(true)) {
                            cv.message = format!("GIS layer {} · {} feature(s)", cc_civil::js::string_of(r.get("id")), r.get("count").and_then(Value::as_u64).unwrap_or(0));
                        } else {
                            cv.message = token("", r.get("error").unwrap_or(&Value::Null));
                        }
                    }
                    if ui.button("Calculate geometry").clicked() {
                        let r = run::calc_geometry(&mut cv.project, &dlg.layer);
                        cv.message = if r.get("ok") == Some(&Value::Bool(true)) { "geometry fields written".into() } else { token("", r.get("error").unwrap_or(&Value::Null)) };
                    }
                });
                ui.horizontal(|ui| {
                    { let lid = dlg.layer.clone(); pick_field(ui, cv, &lid, &mut dlg, "dissolve"); };
                    if ui.button("Dissolve").clicked() {
                        let f = if dlg.field.is_empty() { None } else { Some(dlg.field.as_str()) };
                        let r = run::dissolve(&mut cv.project, &dlg.layer, f, &json!({}));
                        cv.message = if r.get("ok") == Some(&Value::Bool(true)) { format!("dissolved → {}", cc_civil::js::string_of(r.get("id"))) } else { token("", r.get("error").unwrap_or(&Value::Null)) };
                    }
                    if ui.button("Intersect").clicked() && !dlg.other.is_empty() {
                        let r = run::overlay(&mut cv.project, &dlg.layer, &dlg.other, "intersect", &json!({}));
                        cv.message = if r.get("ok") == Some(&Value::Bool(true)) { format!("intersect → {}", cc_civil::js::string_of(r.get("id"))) } else { token("", r.get("error").unwrap_or(&Value::Null)) };
                    }
                    if ui.button("Join").clicked() && !dlg.other.is_empty() {
                        let r = run::join(&mut cv.project, &dlg.layer, &dlg.other, &json!({}));
                        cv.message = if r.get("ok") == Some(&Value::Bool(true)) { format!("join → {}", cc_civil::js::string_of(r.get("id"))) } else { token("", r.get("error").unwrap_or(&Value::Null)) };
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Select");
                    ui.text_edit_singleline(&mut dlg.text);
                    if ui.button("Select").clicked() {
                        let r = run::select(&cv.project, &dlg.layer, &dlg.text);
                        if r.get("ok") == Some(&Value::Bool(true)) {
                            let sel: Vec<usize> = arr(r.get("indices")).iter().filter_map(Value::as_u64).filter_map(|x| usize::try_from(x).ok()).collect();
                            dlg.indices = sel.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
                            cv.message = format!("selected {} of {} feature(s)", sel.len(), r.get("total").and_then(Value::as_u64).unwrap_or(0));
                            cv.gis_selection = Some((dlg.layer.clone(), sel));
                        } else {
                            cv.message = token("", r.get("error").unwrap_or(&Value::Null));
                        }
                    }
                    ui.label("rows");
                    ui.text_edit_singleline(&mut dlg.indices);
                    if ui.button("From selection").clicked() {
                        let ix: Vec<usize> = dlg.indices.split(',').filter_map(|x| x.trim().parse::<usize>().ok()).collect();
                        let r = run::from_selection(&mut cv.project, &dlg.layer, &ix, &json!({}));
                        cv.message = if r.get("ok") == Some(&Value::Bool(true)) { format!("selection → {}", cc_civil::js::string_of(r.get("id"))) } else { token("", r.get("error").unwrap_or(&Value::Null)) };
                    }
                });
                ui.horizontal(|ui| {
                    { let lid = dlg.layer.clone(); pick_field(ui, cv, &lid, &mut dlg, "stats"); };
                    if ui.button("Statistics").clicked() {
                        let f = if dlg.field.is_empty() { None } else { Some(dlg.field.as_str()) };
                        let r = run::stats(&cv.project, &dlg.layer, f, None);
                        cv.message = format!("statistics: {} group(s)", arr(r.get("rows")).len());
                        cv.report = result_lines(&r);
                    }
                });
                if let Some((lid, ix)) = &cv.gis_selection {
                    ui.label(egui::RichText::new(format!("selected: {} feature(s) of {lid}", ix.len())).small().color(tk.text_dim));
                }
            }
            1 => {
                if let Some(eng) = run::engine_layer(&cv.project, &dlg.layer) {
                    let feats = arr(eng.get("features"));
                    let fields = arr(eng.get("fields"));
                    egui::Grid::new("cv_gis_table_head").striped(true).show(ui, |ui| {
                        ui.label("#");
                        for f in fields {
                            ui.label(egui::RichText::new(cc_civil::js::string_of(f.get("name"))).strong());
                        }
                        ui.end_row();
                    });
                    let row_h = ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y;
                    egui::ScrollArea::both().max_height(220.0).show_rows(ui, row_h, feats.len(), |ui, range| {
                        egui::Grid::new("cv_gis_table").striped(true).show(ui, |ui| {
                            for i in range {
                                let Some(row) = feats.get(i) else { continue };
                                ui.label(i.to_string());
                                for f in fields {
                                    let n = f.get("name").and_then(Value::as_str).unwrap_or("");
                                    let v = row.get("p").and_then(|p| p.get(n)).cloned().unwrap_or(Value::Null);
                                    ui.label(if v.is_null() { "—".to_string() } else { cc_civil::js::to_js_string(&v) });
                                }
                                ui.end_row();
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label("row");
                        ui.text_edit_singleline(&mut dlg.row);
                        { let lid = dlg.layer.clone(); pick_field(ui, cv, &lid, &mut dlg, "cell"); };
                        ui.label("value");
                        ui.text_edit_singleline(&mut dlg.cell);
                        if ui.button("Set cell").clicked() {
                            let i = dlg.row.trim().parse::<usize>().unwrap_or(0);
                            let r = run::edit_cell(&mut cv.project, &dlg.layer, i, &dlg.field, &Value::String(dlg.cell.clone()));
                            cv.message = if r.get("ok") == Some(&Value::Bool(true)) { "cell set".into() } else { token("", r.get("error").unwrap_or(&Value::Null)) };
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Add field");
                        ui.text_edit_singleline(&mut dlg.new_field);
                        egui::ComboBox::from_id_salt("gis_ftype").selected_text(["text", "number", "date", "bool"].get(dlg.field_type).copied().unwrap_or("text")).show_ui(ui, |ui| {
                            for (k, t) in ["text", "number", "date", "bool"].iter().enumerate() {
                                if ui.selectable_label(dlg.field_type == k, *t).clicked() {
                                    dlg.field_type = k;
                                }
                            }
                        });
                        if ui.button("Add").clicked() {
                            let ty = ["text", "number", "date", "bool"].get(dlg.field_type).copied().unwrap_or("text");
                            let r = run::table_add_field(&mut cv.project, &dlg.layer, &dlg.new_field, ty);
                            cv.message = if r.get("ok") == Some(&Value::Bool(true)) { "field added".into() } else { token("", r.get("error").unwrap_or(&Value::Null)) };
                        }
                        if ui.button("Remove").clicked() && !dlg.field.is_empty() {
                            let r = run::table_remove_field(&mut cv.project, &dlg.layer, &dlg.field);
                            cv.message = if r.get("ok") == Some(&Value::Bool(true)) { "field removed".into() } else { token("", r.get("error").unwrap_or(&Value::Null)) };
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Rename to");
                        ui.text_edit_singleline(&mut dlg.rename_to);
                        if ui.button("Rename").clicked() && !dlg.field.is_empty() {
                            let r = run::table_rename_field(&mut cv.project, &dlg.layer, &dlg.field, &dlg.rename_to);
                            cv.message = if r.get("ok") == Some(&Value::Bool(true)) { "field renamed".into() } else { token("", r.get("error").unwrap_or(&Value::Null)) };
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Calculate");
                        { let lid = dlg.layer.clone(); pick_field(ui, cv, &lid, &mut dlg, "calc"); };
                        ui.text_edit_singleline(&mut dlg.expr);
                        if ui.button("Calculate").clicked() {
                            let r = run::table_calc(&mut cv.project, &dlg.layer, &dlg.field, &dlg.expr, &json!({}));
                            cv.message = if r.get("ok") == Some(&Value::Bool(true)) { format!("{} changed, {} empty", r.get("changed").and_then(Value::as_u64).unwrap_or(0), r.get("nulls").and_then(Value::as_u64).unwrap_or(0)) } else { token("", r.get("error").unwrap_or(&Value::Null)) };
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("CSV in report").clicked() {
                            let text = run::table_csv(&cv.project, &dlg.layer, None);
                            cv.report = text.lines().take(40).map(str::to_string).collect();
                            cv.message = format!("GIS layer {}: {} row(s)", dlg.layer, text.lines().count());
                        }
                        if ui.button("Save CSV").clicked() {
                            acts.push(("civil.gis.csvsave", dlg.layer.clone()));
                        }
                        if ui.button("Save SVG").clicked() {
                            acts.push(("civil.gis.svgsave", dlg.layer.clone()));
                        }
                    });
                }
            }
            2 => {
                let modes = ["single", "categorized", "graduated"];
                let ramps = gs::ramp_ids();
                let methods = ["equal", "quantile", "natural"];
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("gis_sym_mode").selected_text(modes.get(dlg.mode).copied().unwrap_or("single")).show_ui(ui, |ui| {
                        for (k, m) in modes.iter().enumerate() {
                            if ui.selectable_label(dlg.mode == k, *m).clicked() {
                                dlg.mode = k;
                            }
                        }
                    });
                    { let lid = dlg.layer.clone(); pick_field(ui, cv, &lid, &mut dlg, "sym"); };
                    egui::ComboBox::from_id_salt("gis_sym_ramp").selected_text(ramps.get(dlg.ramp).copied().unwrap_or("viridis")).show_ui(ui, |ui| {
                        for (k, r) in ramps.iter().enumerate() {
                            if ui.selectable_label(dlg.ramp == k, *r).clicked() {
                                dlg.ramp = k;
                            }
                        }
                    });
                    if dlg.mode == 2 {
                        ui.label("method");
                        egui::ComboBox::from_id_salt("gis_sym_method").selected_text(methods.get(dlg.method).copied().unwrap_or("quantile")).show_ui(ui, |ui| {
                            for (k, m) in methods.iter().enumerate() {
                                if ui.selectable_label(dlg.method == k, *m).clicked() {
                                    dlg.method = k;
                                }
                            }
                        });
                        ui.label("classes");
                        ui.add(egui::Slider::new(&mut dlg.classes, 2..=9));
                    }
                    ui.checkbox(&mut dlg.reverse, "reverse");
                });
                // the ramp's colours, and the colour-blindness simulations
                let kcol = if dlg.mode == 1 { 8 } else { dlg.classes.max(2) };
                let cols = gs::ramp_colors(ramps.get(dlg.ramp).copied().unwrap_or("viridis"), kcol, dlg.reverse);
                ui.horizontal(|ui| {
                    ui.label("ramp");
                    for c in &cols {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 0.0, hex_color(c));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("CVD");
                    for (k, kind) in ["protan", "deutan", "tritan"].iter().enumerate() {
                        if ui.selectable_label(dlg.cvd == k + 1, *kind).clicked() {
                            dlg.cvd = if dlg.cvd == k + 1 { 0 } else { k + 1 };
                        }
                    }
                    if dlg.cvd > 0 {
                        let kind = ["protan", "deutan", "tritan"].get(dlg.cvd - 1).copied().unwrap_or("deutan");
                        for c in &cols {
                            let sim = gs::cvd_simulate(c, kind);
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                            ui.painter().rect_filled(rect, 0.0, hex_color(&sim));
                        }
                    }
                });
                // size (points) and fill / legend
                let geom = cv.gis_layers().into_iter().find(|l| l.id == dlg.layer).map(|l| l.geom).unwrap_or_default();
                if geom == "pt" {
                    let num_fields: Vec<String> = arr(cv.project.state.get("gis").and_then(|g| g.get("layers")))
                        .iter()
                        .find(|l| l.get("id").and_then(Value::as_str) == Some(dlg.layer.as_str()))
                        .map(|l| arr(l.get("fields")).iter().filter(|f| f.get("type").and_then(Value::as_str) == Some("number")).filter_map(|f| f.get("name").and_then(Value::as_str).map(str::to_string)).collect())
                        .unwrap_or_default();
                    ui.horizontal(|ui| {
                        ui.label("size field");
                        egui::ComboBox::from_id_salt("gis_sym_size").selected_text(if dlg.size_field.is_empty() { "—".into() } else { dlg.size_field.clone() }).show_ui(ui, |ui| {
                            if ui.selectable_label(dlg.size_field.is_empty(), "—").clicked() {
                                dlg.size_field.clear();
                            }
                            for f in &num_fields {
                                if ui.selectable_label(dlg.size_field == *f, f).clicked() {
                                    dlg.size_field = f.clone();
                                }
                            }
                        });
                        ui.label("min");
                        ui.add(egui::TextEdit::singleline(&mut dlg.size_min).desired_width(40.0));
                        ui.label("max");
                        ui.add(egui::TextEdit::singleline(&mut dlg.size_max).desired_width(40.0));
                    });
                }
                ui.horizontal(|ui| {
                    if geom == "pg" {
                        ui.checkbox(&mut dlg.fill, "fill polygons");
                    }
                    ui.checkbox(&mut dlg.legend, "legend");
                    if ui.button("Apply").clicked() {
                        let mode = modes.get(dlg.mode).copied().unwrap_or("single");
                        let ramp = ramps.get(dlg.ramp).copied().unwrap_or("viridis");
                        let method = methods.get(dlg.method).copied().unwrap_or("quantile");
                        let sizef = if dlg.size_field.is_empty() { 0.6 } else { dlg.size_min.trim().parse::<f64>().unwrap_or(0.6) };
                        let sizem = dlg.size_max.trim().parse::<f64>().unwrap_or(3.0);
                        let sym = json!({ "mode": mode, "field": dlg.field, "ramp": ramp, "method": method, "classes": dlg.classes.max(2),
                            "reverse": dlg.reverse, "sizeField": dlg.size_field, "sizeMin": sizef, "sizeMax": sizem, "fill": dlg.fill, "legend": dlg.legend });
                        if let Err(e) = table_command(cv, &json!({ "symbology": { "id": dlg.layer, "symbology": sym } }).to_string()) {
                            cv.message = e;
                        } else {
                            cv.message = format!("layer {}: symbology set", dlg.layer);
                        }
                    }
                    if ui.button("Clear").clicked() {
                        let _ = table_command(cv, &json!({ "symbology": { "id": dlg.layer, "symbology": Value::Null } }).to_string());
                    }
                });
                // the preview: the cleaned classes with swatches and counts
                let mode = modes.get(dlg.mode).copied().unwrap_or("single");
                let ramp = ramps.get(dlg.ramp).copied().unwrap_or("viridis");
                let method = methods.get(dlg.method).copied().unwrap_or("quantile");
                let raw = json!({ "mode": mode, "field": dlg.field, "ramp": ramp, "method": method, "classes": dlg.classes.max(2),
                    "reverse": dlg.reverse, "sizeField": dlg.size_field, "sizeMin": 0.6, "sizeMax": 3.0, "fill": dlg.fill, "legend": dlg.legend });
                if let Some(eng) = run::engine_layer(&cv.project, &dlg.layer) {
                    let fields = arr(eng.get("fields")).to_vec();
                    if let Some(clean) = gs::clean_symbology(Some(&raw), &Value::Array(fields)) {
                        let feats = arr(eng.get("features"));
                        let c = gs::compile(&json!({ "name": eng.get("name"), "geom": eng.get("geom"), "fields": eng.get("fields"), "symbology": clean }), feats, "#1e48c8");
                        let classes = arr(c.get("classes")).to_vec();
                        if !classes.is_empty() {
                            egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                                for k in &classes {
                                    ui.horizontal(|ui| {
                                        let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                                        ui.painter().rect_filled(rect, 0.0, hex_color(k.get("color").and_then(Value::as_str).unwrap_or("#000000")));
                                        let lab = match k.get("kind").and_then(Value::as_str) {
                                            Some("none") => "(no value)".to_string(),
                                            Some("other") => format!("(other {})", k.get("n").and_then(Value::as_u64).unwrap_or(0)),
                                            _ => {
                                                let s = cc_civil::js::string_of(k.get("label"));
                                                if s.is_empty() { "(blank)".to_string() } else { s }
                                            }
                                        };
                                        ui.label(format!("{lab}  ({})", k.get("count").and_then(Value::as_u64).unwrap_or(0)));
                                        if dlg.cvd > 0 {
                                            let kind = ["protan", "deutan", "tritan"].get(dlg.cvd - 1).copied().unwrap_or("deutan");
                                            let sim = gs::cvd_simulate(k.get("color").and_then(Value::as_str).unwrap_or("#000000"), kind);
                                            let (r2, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                                            ui.painter().rect_filled(r2, 0.0, hex_color(&sim));
                                        }
                                    });
                                }
                            });
                        }
                        let note = cc_civil::js::string_of(c.get("note"));
                        if !note.is_empty() {
                            ui.label(egui::RichText::new(note).small().color(tk.text_dim));
                        }
                        if feats.len() > 200_000 {
                            ui.label(egui::RichText::new("too many features to colour").small().color(tk.text_dim));
                        }
                    } else if mode == "single" {
                        ui.label(egui::RichText::new("no symbology: plain layer colour").small().color(tk.text_dim));
                    } else {
                        ui.label(egui::RichText::new("pick a field for this mode").small().color(tk.text_dim));
                    }
                }
                if let Some(l) = cv.gis_layers().into_iter().find(|l| l.id == dlg.layer) {
                    ui.label(egui::RichText::new(format!("layer: {} · geom {} · fields {}", l.name, l.geom, l.fields.len())).small().color(tk.text_dim));
                }
            }
            _ => {
                ui.horizontal(|ui| {
                    ui.label("New layer");
                    ui.text_edit_singleline(&mut dlg.new_name);
                    for g in ["pt", "ln", "pg"] {
                        if ui.button(format!("Add {g}")).clicked() {
                            let nm = if dlg.new_name.trim().is_empty() { "Layer".to_string() } else { dlg.new_name.clone() };
                            let ids = run::add_layers(&mut cv.project, &[json!({ "name": nm, "geom": g, "fields": [], "features": [] })], "add layer", None);
                            if let Some(id) = ids.first() {
                                dlg.layer = id.clone();
                                cv.message = format!("layer {id} added");
                            }
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Move dx");
                    ui.text_edit_singleline(&mut dlg.dx);
                    ui.label("dy");
                    ui.text_edit_singleline(&mut dlg.dy);
                    if ui.button("Move layer").clicked() {
                        let dx = dlg.dx.trim().parse::<f64>().unwrap_or(0.0);
                        let dy = dlg.dy.trim().parse::<f64>().unwrap_or(0.0);
                        let id = dlg.layer.clone();
                        let ok = transform_one(cv, &id, dx, dy);
                        cv.message = if ok { "layer moved".into() } else { "gis: nothing moved".into() };
                    }
                    if ui.button("Remove layer").clicked() && !dlg.layer.is_empty() {
                        if run::remove_layer(&mut cv.project, &dlg.layer) {
                            cv.message = format!("layer {} removed", dlg.layer);
                            dlg.layer.clear();
                        }
                    }
                });
            }
        }
        egui::ScrollArea::vertical().max_height(120.0).show(ui, |ui| {
            for l in &cv.report {
                ui.label(egui::RichText::new(l).small().color(tk.text_dim));
            }
        });
    });
    if open {
        cv.gis_tools_dlg = Some(dlg);
    }
}

/// Move just one layer by `dx`, `dy` (the Layers tab's "Move layer"), one undo step.
fn transform_one(cv: &mut CivilView, id: &str, dx: f64, dy: f64) -> bool {
    let before = cv.project.to_json();
    let _ = before;
    let was: Vec<(String, std::sync::Arc<Vec<cc_civil::gis_state::Feature>>)> = cv.project.gis_features.clone();
    let ok = cv.project.edit_gis("Move layer", &mut |mut map, _| {
        if let Some(slot) = map.iter_mut().find(|(k, _)| k == id) {
            let next: Vec<cc_civil::gis_state::Feature> = slot
                .1
                .iter()
                .map(|f| {
                    let map_pos = |p: &cc_civil::gis_state::Pos| -> cc_civil::gis_state::Pos {
                        let mut out = vec![p.first().copied().unwrap_or(0.0) + dx, p.get(1).copied().unwrap_or(0.0) + dy];
                        if let Some(z) = p.get(2) {
                            out.push(*z);
                        }
                        out
                    };
                    let g = f.g.as_ref().map(|g| match g {
                        cc_civil::gis_state::Geom::Pt(p) => cc_civil::gis_state::Geom::Pt(map_pos(p)),
                        cc_civil::gis_state::Geom::Ln(parts) => {
                            cc_civil::gis_state::Geom::Ln(parts.iter().map(|r| r.iter().map(map_pos).collect()).collect())
                        }
                        cc_civil::gis_state::Geom::Pg(polys) => cc_civil::gis_state::Geom::Pg(
                            polys.iter().map(|poly| poly.iter().map(|r| r.iter().map(map_pos).collect()).collect()).collect(),
                        ),
                    });
                    cc_civil::gis_state::Feature { g, p: f.p.clone() }
                })
                .collect();
            slot.1 = std::sync::Arc::new(next);
        }
        let _ = &was;
        Some(map)
    });
    ok
}

fn hex_color(h: &str) -> egui::Color32 {
    let s = h.trim_start_matches('#');
    if s.len() == 6
        && let Ok(n) = u32::from_str_radix(s, 16)
    {
        return egui::Color32::from_rgb(((n >> 16) & 255) as u8, ((n >> 8) & 255) as u8, (n & 255) as u8);
    }
    egui::Color32::GRAY
}

/// The SVG plan of one GIS layer (the plan export beyond the attribute CSV): its features' bounds fitted to 900 x 600,
/// polygons and lines stroked in the layer's colour token and points as circles, grouped in one `<g data-layer>`.
pub fn layer_svg(project: &cc_civil::project::Project, id: &str) -> String {
    let layers = arr(project.state.get("gis").and_then(|g| g.get("layers"))).to_vec();
    let Some(l) = layers.iter().find(|l| l.get("id").and_then(Value::as_str) == Some(id)) else { return String::new() };
    let feats = cc_io_civil::gis_layers::features_of(&project.gis_features, id);
    if feats.is_empty() {
        return String::new();
    }
    let Some(b) = cc_io_civil::gis_layers::layer_bounds(feats) else { return String::new() };
    let w = (b.max_x - b.min_x).max(1e-9);
    let h = (b.max_y - b.min_y).max(1e-9);
    let (vw, vh) = (900.0, 600.0);
    let k = (vw / w).min(vh / h) * 0.9;
    let ox = (vw - w * k) / 2.0;
    let oy = (vh - h * k) / 2.0;
    let x = |px: f64| ox + (px - b.min_x) * k;
    let y = |py: f64| vh - (oy + (py - b.min_y) * k);
    let color = match l.get("color").and_then(Value::as_str).unwrap_or("blue") {
        "red" => "#b3122e",
        "green" => "#17703a",
        "orange" => "#a84a00",
        "magenta" => "#9a1f86",
        "cyan" => "#00707e",
        "ochre" => "#8a6200",
        _ => "#1e48c8",
    };
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 900 600\" width=\"900\" height=\"600\" font-family=\"sans-serif\"><rect width=\"900\" height=\"600\" fill=\"#fff\"/><g data-layer=\"{}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"1.5\">",
        cc_civil::js::string_or_empty(l.get("name"))
    );
    for f in feats {
        let Some(g) = f.g.as_ref() else { continue };
        match g {
            cc_civil::gis_state::Geom::Pt(c) => {
                let px = x(c.first().copied().unwrap_or(0.0));
                let py = y(c.get(1).copied().unwrap_or(0.0));
                out.push_str(&format!(
                    "<circle cx=\"{}\" cy=\"{}\" r=\"3\" fill=\"{color}\"/>",
                    cc_civil::js::to_fixed(px, 2),
                    cc_civil::js::to_fixed(py, 2)
                ));
            }
            cc_civil::gis_state::Geom::Ln(parts) => {
                for part in parts {
                    let d: Vec<String> = part
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            format!(
                                "{}{} {}",
                                if i == 0 { "M" } else { "L" },
                                cc_civil::js::to_fixed(x(p.first().copied().unwrap_or(0.0)), 2),
                                cc_civil::js::to_fixed(y(p.get(1).copied().unwrap_or(0.0)), 2)
                            )
                        })
                        .collect();
                    out.push_str(&format!("<path d=\"{}\" fill=\"none\"/>", d.join("")));
                }
            }
            cc_civil::gis_state::Geom::Pg(polys) => {
                for ring in polys.iter().flatten() {
                    let d: Vec<String> = ring
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            format!(
                                "{}{} {}",
                                if i == 0 { "M" } else { "L" },
                                cc_civil::js::to_fixed(x(p.first().copied().unwrap_or(0.0)), 2),
                                cc_civil::js::to_fixed(y(p.get(1).copied().unwrap_or(0.0)), 2)
                            )
                        })
                        .collect();
                    out.push_str(&format!("<path d=\"{}Z\" fill-rule=\"evenodd\" fill-opacity=\"0.12\"/>", d.join("")));
                }
            }
        }
    }
    out.push_str("</g></svg>");
    out
}
