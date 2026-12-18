//! The script ops of the C5 GIS modules: `ga.*` (gis-analysis.js and gis-analysis-run.js), `gs.*` (gis-symbology.js)
//! and `gt.*` (gis-table.js and gis-table-run.js). The project tools take the project as `this` (or as their first
//! argument); the pure functions take their layer / values directly.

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

use crate::gis_analysis as ga;
use crate::gis_run as run;
use crate::gis_symbology as gs;
use crate::gis_table as gt;
use crate::js::arr;
use crate::project::Project;
use crate::script::{Call, Registry};
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn with_project(r: R, reg: &mut Registry, c: &Call, f: impl FnOnce(&mut Project, &[Value]) -> Result<Value, String>) -> R {
    let Some(r) = r else { return None };
    let _ = r;
    let (name, args): (String, Vec<Value>) = match c.this.filter(|s| !s.is_empty()) {
        Some(t) => (t.to_string(), c.args.to_vec()),
        None => match c.args.first() {
            Some(Value::String(n)) => (n.clone(), c.args.iter().skip(1).cloned().collect()),
            _ => return Some(Err("gis op: no project this".into())),
        },
    };
    let Some(p) = reg.get_mut::<Project>(&name) else { return Some(Err(format!("no object {name}"))) };
    Some(f(p, &args))
}
fn a<'a>(args: &'a [Value], i: usize) -> &'a Value {
    args.get(i).unwrap_or(&Value::Null)
}
fn s<'a>(args: &'a [Value], i: usize) -> &'a str {
    args.get(i).and_then(Value::as_str).unwrap_or("")
}
fn idx(args: &[Value], i: usize) -> Vec<usize> {
    arr(args.get(i)).iter().filter_map(Value::as_u64).filter_map(|x| usize::try_from(x).ok()).collect()
}

pub fn handle(reg: &mut Registry, c: &Call) -> R {
    let rest = |r: R| -> R { r };
    match c.op {
        // ---- gis-analysis-run.js (project tools)
        "ga.engineLayer" => {
            with_project(Some(Ok(Value::Null)), reg, c, |p, args| Ok(run::engine_layer(p, s(args, 0)).unwrap_or(Value::Null)))
        }
        "ga.buffer" => with_project(Some(Ok(Value::Null)), reg, c, |p, args| Ok(run::buffer(p, s(args, 0), a(args, 1)))),
        "ga.overlay" => {
            with_project(Some(Ok(Value::Null)), reg, c, |p, args| Ok(run::overlay(p, s(args, 0), s(args, 1), s(args, 2), a(args, 3))))
        }
        "ga.dissolve" => with_project(Some(Ok(Value::Null)), reg, c, |p, args| {
            Ok(run::dissolve(p, s(args, 0), args.get(1).and_then(Value::as_str), a(args, 2)))
        }),
        "ga.join" => with_project(Some(Ok(Value::Null)), reg, c, |p, args| Ok(run::join(p, s(args, 0), s(args, 1), a(args, 2)))),
        "ga.select" => with_project(Some(Ok(Value::Null)), reg, c, |p, args| Ok(run::select(p, s(args, 0), s(args, 1)))),
        "ga.fromSelection" => with_project(Some(Ok(Value::Null)), reg, c, |p, args| {
            let ix = idx(args, 1);
            Ok(run::from_selection(p, s(args, 0), &ix, a(args, 2)))
        }),
        "ga.stats" => with_project(Some(Ok(Value::Null)), reg, c, |p, args| {
            Ok(run::stats(p, s(args, 0), args.get(1).and_then(Value::as_str), args.get(2).and_then(Value::as_str)))
        }),
        "ga.measureSelection" => with_project(Some(Ok(Value::Null)), reg, c, |p, args| {
            let ix = idx(args, 1);
            Ok(run::measure_selection(p, s(args, 0), &ix))
        }),
        "ga.calcGeometry" => with_project(Some(Ok(Value::Null)), reg, c, |p, args| Ok(run::calc_geometry(p, s(args, 0)))),
        // ---- gis-table-run.js (project tools)
        "gt.editCell" => with_project(Some(Ok(Value::Null)), reg, c, |p, args| {
            let i = args.get(2).and_then(Value::as_u64).and_then(|x| usize::try_from(x).ok()).unwrap_or(0);
            Ok(run::edit_cell(p, s(args, 0), i, s(args, 1), a(args, 3)))
        }),
        "gt.layerAddField" => {
            with_project(Some(Ok(Value::Null)), reg, c, |p, args| Ok(run::table_add_field(p, s(args, 0), s(args, 1), s(args, 2))))
        }
        "gt.layerRenameField" => {
            with_project(Some(Ok(Value::Null)), reg, c, |p, args| Ok(run::table_rename_field(p, s(args, 0), s(args, 1), s(args, 2))))
        }
        "gt.layerRemoveField" => {
            with_project(Some(Ok(Value::Null)), reg, c, |p, args| Ok(run::table_remove_field(p, s(args, 0), s(args, 1))))
        }
        "gt.layerCalc" => {
            with_project(Some(Ok(Value::Null)), reg, c, |p, args| Ok(run::table_calc(p, s(args, 0), s(args, 1), s(args, 2), a(args, 3))))
        }
        "gt.layerCsv" => with_project(Some(Ok(Value::Null)), reg, c, |p, args| {
            let ix: Option<Vec<usize>> = args.get(1).and_then(Value::as_array).map(|_| idx(args, 1));
            Ok(Value::String(run::table_csv(p, s(args, 0), ix.as_deref())))
        }),
        // ---- gis-analysis.js (pure)
        "ga.describe" => Some(Ok(Value::String(run::describe_analysis(c.arg(0))))),
        "gt.describe" => Some(Ok(Value::String(run::describe_table(c.arg(0))))),
        "ga.selectWhere" => {
            let layer = c.arg(0).cloned().unwrap_or(Value::Null);
            Some(Ok(ga::select_where(&layer, c.str(1))))
        }
        "ga.statistics" => {
            let layer = c.arg(0).cloned().unwrap_or(Value::Null);
            Some(Ok(ga::statistics(&layer, c.arg(1).and_then(Value::as_str), c.arg(2).and_then(Value::as_str))))
        }
        "ga.measureFeature" => Some(Ok(ga::measure_feature(c.arg(0).unwrap_or(&Value::Null)))),
        "ga.geomDistance" => {
            Some(Ok(crate::js::jnum(ga::geom_distance(c.arg(0).unwrap_or(&Value::Null), c.arg(1).unwrap_or(&Value::Null)))))
        }
        "ga.geomWithin" => Some(Ok(Value::Bool(ga::geom_within(c.arg(0).unwrap_or(&Value::Null), c.arg(1).unwrap_or(&Value::Null))))),
        "ga.geomIntersects" => {
            Some(Ok(Value::Bool(ga::geom_intersects(c.arg(0).unwrap_or(&Value::Null), c.arg(1).unwrap_or(&Value::Null)))))
        }
        "ga.addMeasure" => Some(Ok(ga::add_measure(c.arg(0).unwrap_or(&Value::Null)))),
        "ga.subset" => {
            let layer = c.arg(0).cloned().unwrap_or(Value::Null);
            let ix: Vec<usize> = c
                .arg(1)
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_u64).filter_map(|x| usize::try_from(x).ok()).collect())
                .unwrap_or_default();
            Some(Ok(ga::subset(&layer, &ix, c.arg(2).and_then(Value::as_str))))
        }
        "ga.bufferGeometry" => {
            let g = c.arg(0).cloned().unwrap_or(Value::Null);
            let dist = c.num(1);
            let q = c.arg(2).and_then(Value::as_u64).and_then(|x| usize::try_from(x).ok()).unwrap_or(8);
            Some(Ok(crate::gis_analysis::multi_json(&ga::buffer_geometry(&g, dist, q))))
        }
        "ga.bufferLayer" => {
            let layer = c.arg(0).cloned().unwrap_or(Value::Null);
            let dist = c.num(1);
            let o = c.arg(2).cloned().unwrap_or(Value::Null);
            let q = o.get("quarter").and_then(Value::as_u64).and_then(|x| usize::try_from(x).ok()).unwrap_or(8);
            let dis = o.get("dissolve").is_some_and(|x| crate::js::truthy(Some(x)));
            Some(Ok(ga::buffer_layer(&layer, dist, q, dis, o.get("field").and_then(Value::as_str))))
        }
        "ga.overlayLayers" => {
            let la = c.arg(0).cloned().unwrap_or(Value::Null);
            let lb = c.arg(1).cloned().unwrap_or(Value::Null);
            Some(Ok(ga::overlay(&la, &lb, c.str(2), true)))
        }
        "ga.dissolveLayer" => {
            let layer = c.arg(0).cloned().unwrap_or(Value::Null);
            Some(Ok(ga::dissolve(&layer, c.arg(1).and_then(Value::as_str))))
        }
        "ga.spatialJoin" => {
            let t = c.arg(0).cloned().unwrap_or(Value::Null);
            let src = c.arg(1).cloned().unwrap_or(Value::Null);
            let o = c.arg(2).cloned().unwrap_or(Value::Null);
            let relation = o.get("relation").and_then(Value::as_str).unwrap_or("intersects");
            let distance = o.get("distance").and_then(Value::as_f64).unwrap_or(0.0);
            let mode = o.get("mode").and_then(Value::as_str).unwrap_or("first");
            let pick: Option<Vec<String>> =
                o.get("fields").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
            let keep = o.get("keep") != Some(&Value::Bool(false));
            Some(Ok(ga::spatial_join(&t, &src, relation, distance, mode, pick.as_deref(), keep)))
        }
        // ---- gis-symbology.js (pure)
        "gs.rampColors" => {
            let n = usize::try_from(c.arg(1).and_then(Value::as_u64).unwrap_or(0)).unwrap_or(0);
            Some(Ok(json!(gs::ramp_colors(c.str(0), n, c.arg(2).and_then(Value::as_bool).unwrap_or(false)))))
        }
        "gs.classify" => {
            let values = arr(c.arg(0)).to_vec();
            let k = usize::try_from(c.arg(2).and_then(Value::as_u64).unwrap_or(5)).unwrap_or(5);
            let (breaks, approx) = gs::classify(&values, c.str(1), k);
            Some(Ok(json!({ "breaks": breaks, "approx": approx })))
        }
        "gs.luminance" => Some(Ok(crate::js::jnum(gs::luminance(c.str(0))))),
        "gs.lerpHex" => Some(Ok(Value::String(gs::lerp_hex(c.str(0), c.str(1), c.num(2))))),
        "gs.cvdSimulate" => Some(Ok(Value::String(gs::cvd_simulate(c.str(0), c.str(1))))),
        "gs.compile" => {
            let layer = c.arg(0).cloned().unwrap_or(Value::Null);
            let feats = c.arg(1).cloned().unwrap_or(Value::Array(Vec::new()));
            let base = c.arg(2).and_then(Value::as_str).unwrap_or("#1e48c8");
            Some(Ok(gs::compile(&layer, arr(Some(&feats)), base)))
        }
        "gs.cleanSymbology" => {
            let raw = c.arg(0).cloned().unwrap_or(Value::Null);
            let fields = c.arg(1).cloned().unwrap_or(Value::Array(Vec::new()));
            Some(Ok(gs::clean_symbology(Some(&raw), &fields).unwrap_or(Value::Null)))
        }
        // ---- gis-table.js (pure)
        "gt.coerce" => Some(Ok(gt::coerce(c.arg(0).unwrap_or(&Value::Null), c.str(1)))),
        "gt.sortIndices" => {
            let layer = c.arg(0).cloned().unwrap_or(Value::Null);
            let ix: Option<Vec<usize>> = c
                .arg(3)
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_u64).filter_map(|x| usize::try_from(x).ok()).collect());
            Some(Ok(json!(gt::sort_indices(&layer, c.str(1), c.arg(2).and_then(Value::as_str).unwrap_or("asc"), ix.as_deref()))))
        }
        "gt.filterIndices" => {
            let layer = c.arg(0).cloned().unwrap_or(Value::Null);
            Some(Ok(gt::filter_indices(&layer, c.str(1))))
        }
        "gt.fieldProblem" => {
            let fields = c.arg(0).cloned().unwrap_or(Value::Array(Vec::new()));
            let except = c.arg(2).and_then(Value::as_str);
            Some(Ok(gt::field_problem(&fields, c.str(1), except).map_or(Value::Null, |e| Value::String(e.into()))))
        }
        "gt.addField" | "gt.renameField" | "gt.removeField" => {
            let layer = c.arg(0).cloned().unwrap_or(Value::Null);
            let r = match c.op {
                "gt.addField" => gt::add_field(&layer, c.str(1), c.str(2)),
                "gt.renameField" => gt::rename_field(&layer, c.str(1), c.str(2)),
                _ => gt::remove_field(&layer, c.str(1)),
            };
            Some(Ok(json!({ "fields": r.get("fields"), "features": r.get("features"), "error": r.get("error") })))
        }
        "gt.calculate" => {
            let layer = c.arg(0).cloned().unwrap_or(Value::Null);
            let ix: Option<Vec<usize>> = c
                .arg(3)
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_u64).filter_map(|x| usize::try_from(x).ok()).collect());
            Some(Ok(gt::calculate(&layer, c.str(1), c.str(2), ix.as_deref())))
        }
        "gt.toCsv" => {
            let layer = c.arg(0).cloned().unwrap_or(Value::Null);
            let ix: Option<Vec<usize>> = c
                .arg(1)
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_u64).filter_map(|x| usize::try_from(x).ok()).collect());
            Some(Ok(Value::String(gt::to_csv(&layer, ix.as_deref()))))
        }
        _ => {
            let _ = rest;
            None
        }
    }
}
