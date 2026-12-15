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
