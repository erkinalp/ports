//! gis-analysis-run.js and gis-table-run.js — the GIS analysis / attribute table tools run on the project's own layers:
//! every tool that makes something adds ONE new layer in ONE undo step and never changes the layers it read; every table
//! edit is one undo step that replaces the layer's feature array and keeps the geometry objects.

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
use crate::gis_state::{Feature, Geom, Layer, Pos, engine_layer as state_engine_layer, feature_from_value};
use crate::gis_symbology as gs;
use crate::gis_table as gt;
use crate::i18n::t;
use crate::js::{arr, truthy};
use crate::project::Project;
use serde_json::{Value, json};
use std::sync::Arc;

/// `addLayers(project, layers, { label })`: layers `[{name, geom, hasZ, fields, features, source}]` added in one undo
/// step, ids `g<n>` taken from the sequence, the colour token from the layer count; returns the new ids.
pub fn add_layers(project: &mut Project, layers: &[Value], label: &str, crs: Option<Value>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    let mut rows: Vec<(String, Value)> = Vec::new();
    let base_k = arr(project.state.get("gis").and_then(|g| g.get("layers"))).len();
    for (k, l) in layers.iter().enumerate() {
        let existing: Vec<String> = arr(project.state.get("gis").and_then(|g| g.get("layers")))
            .iter()
            .filter_map(|x| x.get("id").and_then(Value::as_str).map(str::to_string))
            .chain(ids.iter().cloned())
            .collect();
        let mut id = project.next_id("g");
        let mut guard = 0;
        while existing.contains(&id) && guard < 10000 {
            id = project.next_id("g");
            guard += 1;
        }
        let name = crate::gis_state::clean_str(&crate::js::string_of(l.get("name")), 120);
        let color = crate::gis_state::LAYER_TOKENS.get((base_k + k) % crate::gis_state::LAYER_TOKENS.len()).copied().unwrap_or("blue");
        let layer = json!({
            "id": id, "name": if name.is_empty() { t("layers.default", &[]) } else { name },
            "geom": l.get("geom").cloned().unwrap_or(json!("pt")), "hasZ": l.get("hasZ") == Some(&Value::Bool(true)),
            "fields": l.get("fields").cloned().unwrap_or(json!([])), "visible": true, "color": color,
            "source": l.get("source").cloned().unwrap_or(json!({ "file": "", "format": "", "crs": null }))
        });
        ids.push(id.clone());
        rows.push((id, layer));
    }
    let crs2 = crs.clone();
    let ok = project.edit_gis(label, &mut |mut map, s| {
        let Some(st) = s.as_object_mut() else { return None };
        if let Some(c) = &crs2 {
            st.insert("crs".into(), c.clone());
        }
        let gis = st.entry("gis".to_string()).or_insert_with(|| json!({ "layers": [], "maps": [] }));
        let Some(go) = gis.as_object_mut() else { return None };
        let layers_a = go.entry("layers".to_string()).or_insert_with(|| json!([]));
        let Some(la) = layers_a.as_array_mut() else { return None };
        for (i, l) in layers.iter().enumerate() {
            if la.len() >= crate::gis_state::MAX_LAYERS {
                break;
            }
            let Some((id, layer)) = rows.get(i) else { continue };
            la.push(layer.clone());
            let fs: Vec<Feature> = arr(l.get("features")).iter().filter_map(feature_from_value).collect();
            let arc = Arc::new(fs);
            match map.iter_mut().find(|(kk, _)| kk == id) {
                Some(slot) => slot.1 = arc,
                None => map.push((id.clone(), arc)),
            }
        }
        Some(map)
    });
    if ok { ids } else { Vec::new() }
}
/// `removeLayer(project, id)` (one undo step).
pub fn remove_layer(project: &mut Project, id: &str) -> bool {
    let Some(l) = layer_json(project, id) else { return false };
    let name = crate::js::string_of(l.get("name"));
    let label = t("layers.undo.remove", &[("layer", crate::i18n::F::from(name))]);
    let id2 = id.to_string();
    project.edit_gis(&label, &mut |mut map, s| {
        if let Some(g) = s.get_mut("gis") {
            if let Some(a) = g.get_mut("layers").and_then(Value::as_array_mut) {
                a.retain(|x| x.get("id").and_then(Value::as_str) != Some(id2.as_str()));
            }
            if g.get("maps").is_none() {
                if let Some(o) = g.as_object_mut() {
                    o.insert("maps".into(), json!([]));
                }
            }
        }
        map.retain(|(k, _)| k != &id2);
        Some(map)
    })
}
/// `setLayer(project, id, patch)`: name / visible / color / label / symbology (one undo step; the layer's fields checked).
pub fn set_layer(project: &mut Project, id: &str, patch: &Value) -> bool {
    let Some(l) = layer_json(project, id) else { return false };
    let fields = l.get("fields").cloned().unwrap_or(json!([]));
    let field_names: Vec<String> =
        arr(Some(&fields)).iter().filter_map(|f| f.get("name").and_then(Value::as_str).map(str::to_string)).collect();
    if let Some(lb) = patch.get("label")
        && !lb.is_null()
        && !field_names.iter().any(|f| Some(f.as_str()) == lb.as_str())
    {
        return false;
    }
    let has_sym = patch.as_object().is_some_and(|o| o.contains_key("symbology"));
    let cleaned_sym = if has_sym {
        if patch.get("symbology").is_some_and(Value::is_null) {
            None
        } else {
            let c = gs::clean_symbology(patch.get("symbology"), &fields);
            if c.is_none() && patch.get("symbology").and_then(|s| s.get("mode")).and_then(Value::as_str).is_some_and(|m| m != "single") {
                return false;
            }
            c
        }
    } else {
        None
    };
    let name = crate::js::string_or_empty(l.get("name"));
    let what = if has_sym {
        t("gis.sym.undo", &[("layer", crate::i18n::F::from(name))])
    } else if patch.as_object().is_some_and(|o| o.contains_key("label")) {
        t("gis.label.undo", &[("layer", crate::i18n::F::from(name))])
    } else if patch.as_object().is_some_and(|o| o.contains_key("name")) {
        t("layers.undo.rename", &[])
    } else if patch.as_object().is_some_and(|o| o.contains_key("visible")) {
        let on = truthy(patch.get("visible"));
        t(if on { "layers.undo.show" } else { "layers.undo.hide" }, &[("layer", crate::i18n::F::from(name))])
    } else {
        t("layers.undo.color", &[])
    };
    let id2 = id.to_string();
    let patch = patch.clone();
    project.change(&what, &mut |s: &mut Value| {
        if let Some(x) = s
            .get_mut("gis")
            .and_then(|g| g.get_mut("layers"))
            .and_then(Value::as_array_mut)
            .and_then(|a| a.iter_mut().find(|q| q.get("id").and_then(Value::as_str) == Some(id2.as_str())))
            && let Some(o) = x.as_object_mut()
        {
            if let Some(n) = patch.get("name").and_then(Value::as_str) {
                let clean = crate::gis_state::clean_str(n, 120);
                if !clean.is_empty() {
                    o.insert("name".into(), Value::String(clean));
                }
            }
            if let Some(v) = patch.get("visible") {
                o.insert("visible".into(), Value::Bool(truthy(Some(v))));
            }
            if let Some(c) = patch.get("color").and_then(Value::as_str)
                && crate::gis_state::LAYER_TOKENS.contains(&c)
            {
                o.insert("color".into(), Value::String(c.into()));
            }
            if let Some(lb) = patch.get("label") {
                if lb.is_null() {
                    o.shift_remove("label");
                } else if let Some(f) = lb.as_str() {
                    o.insert("label".into(), json!({ "field": f }));
                }
            }
            if has_sym {
                match &cleaned_sym {
                    Some(c) => {
                        o.insert("symbology".into(), c.clone());
                    }
                    None => {
                        o.shift_remove("symbology");
                    }
                }
            }
        }
    })
}
/// `transformLayers(project, fn, label)`: every feature's coordinates moved by `fn(x, y)` in one undo step.
pub fn transform_layers(project: &mut Project, label: &str, f: &dyn Fn(f64, f64) -> (f64, f64)) -> bool {
    let map_pos = |p: &Pos| -> Pos {
        let x = p.first().copied().unwrap_or(0.0);
        let y = p.get(1).copied().unwrap_or(0.0);
        let (nx, ny) = f(x, y);
        let mut out = vec![nx, ny];
        if let Some(z) = p.get(2) {
            out.push(*z);
        }
        out
    };
    project.edit_gis(label, &mut |mut map, _s| {
        for (_, fs) in map.iter_mut() {
            let next: Vec<Feature> = fs
                .iter()
                .map(|ft| {
                    let g = ft.g.as_ref().map(|g| match g {
                        Geom::Pt(p) => Geom::Pt(map_pos(p)),
                        Geom::Ln(parts) => Geom::Ln(parts.iter().map(|r| r.iter().map(map_pos).collect()).collect()),
                        Geom::Pg(polys) => {
                            Geom::Pg(polys.iter().map(|poly| poly.iter().map(|r| r.iter().map(map_pos).collect()).collect()).collect())
                        }
                    });
                    Feature { g, p: ft.p.clone() }
                })
                .collect();
            *fs = Arc::new(next);
        }
        Some(map)
    })
}

fn layer_json(project: &Project, id: &str) -> Option<Value> {
    arr(project.state.get("gis").and_then(|g| g.get("layers"))).iter().find(|l| l.get("id").and_then(Value::as_str) == Some(id)).cloned()
}
fn features_slice(project: &Project, id: &str) -> Vec<Feature> {
    project.gis_features.iter().find(|(k, _)| k == id).map_or_else(Vec::new, |(_, f)| f.as_ref().clone())
}
/// `engineLayer(project, id)`.
pub fn engine_layer(project: &Project, id: &str) -> Option<Value> {
    let lv = layer_json(project, id)?;
    let layer = Layer {
        id: id.to_string(),
        name: crate::js::string_or_empty(lv.get("name")),
        geom: crate::js::string_of(lv.get("geom")),
        has_z: lv.get("hasZ") == Some(&Value::Bool(true)),
        fields: arr(lv.get("fields"))
            .iter()
            .map(|f| crate::gis_state::Field { name: crate::js::string_of(f.get("name")), ty: crate::js::string_or_empty(f.get("type")) })
            .collect(),
        visible: lv.get("visible") != Some(&Value::Bool(false)),
        color: crate::js::string_or_empty(lv.get("color")),
        source: Default::default(),
        label: None,
        symbology: lv.get("symbology").cloned(),
    };
    let feats = features_slice(project, id);
    Some(state_engine_layer(&layer, &feats))
}

fn add_layer(project: &mut Project, res: &Value, name: &str, label: &str, format: &str) -> Option<String> {
    let geom = res.get("geom").and_then(Value::as_str).unwrap_or("pg").to_string();
    let fields: Vec<Value> = arr(res.get("fields")).to_vec();
    let feats: Vec<Feature> = arr(res.get("features")).iter().filter_map(feature_from_value).collect();
    if feats.is_empty() {
        return None;
    }
    let mut id = project.next_id("g");
    let existing: Vec<String> = arr(project.state.get("gis").and_then(|g| g.get("layers")))
        .iter()
        .filter_map(|l| l.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    let mut guard = 0;
    while existing.contains(&id) && guard < 10000 {
        id = project.next_id("g");
        guard += 1;
    }
    let id2 = id.clone();
    let name2 = name.to_string();
    let name_l = crate::gis_state::clean_str(name, 120);
    let fmt = format.to_string();
    let k = arr(project.state.get("gis").and_then(|g| g.get("layers"))).len();
    let ok = project.edit_gis(label, &mut |mut map, s| {
        let Some(st) = s.as_object_mut() else { return None };
        let gis = st.entry("gis".to_string()).or_insert_with(|| json!({ "layers": [], "maps": [] }));
        let Some(go) = gis.as_object_mut() else { return None };
        let layers = go.entry("layers".to_string()).or_insert_with(|| json!([]));
        let Some(la) = layers.as_array_mut() else { return None };
        let color = crate::gis_state::LAYER_TOKENS.get(k % crate::gis_state::LAYER_TOKENS.len()).copied().unwrap_or("blue");
        la.push(json!({
            "id": id2, "name": if name_l.is_empty() { t("layers.default", &[]) } else { name_l.clone() },
            "geom": geom, "hasZ": false, "fields": fields, "visible": true, "color": color,
            "source": { "file": "", "format": fmt, "crs": null }
        }));
        let arc = Arc::new(feats.clone());
        match map.iter_mut().find(|(kk, _)| *kk == id2) {
            Some(slot) => slot.1 = arc,
            None => map.push((id2.clone(), arc)),
        }
        Some(map)
    });
    if !ok {
        return None;
    }
    let _ = name2;
    Some(id)
}

fn put_result(project: &mut Project, res: &Value, name: &str, label: &str) -> Value {
    if let Some(e) = res.get("error") {
        return json!({ "ok": false, "error": e.clone() });
    }
    let n = arr(res.get("features")).len();
    if n == 0 {
        return json!({ "ok": false, "error": { "code": "nothing" }, "notes": res.get("notes").cloned().unwrap_or(Value::Null) });
    }
    let format = t("gisa.source", &[]);
    match add_layer(project, res, name, label, &format) {
        Some(id) => json!({ "ok": true, "id": id, "notes": res.get("notes").cloned().unwrap_or(Value::Null), "count": n }),
        None => json!({ "ok": false, "error": { "code": "full" } }),
    }
}
fn pair(project: &Project, a: &str, b: &str) -> Option<(Value, Value)> {
    Some((engine_layer(project, a)?, engine_layer(project, b)?))
}
/// `buffer(project, id, {dist, field, dissolve, quarter, name})`.
pub fn buffer(project: &mut Project, id: &str, opts: &Value) -> Value {
    let Some(l) = engine_layer(project, id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let dist = opts.get("dist").and_then(Value::as_f64).unwrap_or(0.0);
    let field = opts.get("field").and_then(Value::as_str);
    let dissolve = truthy(opts.get("dissolve"));
    let quarter = opts.get("quarter").and_then(Value::as_u64).and_then(|q| usize::try_from(q).ok()).unwrap_or(8);
    let res = ga::buffer_layer(&l, dist, quarter, dissolve, field);
    let lname = l.get("name").and_then(Value::as_str).unwrap_or("");
    let dist_s = field.map(str::to_string).unwrap_or_else(|| crate::js::num_to_string(dist));
    let name = opts.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).map_or_else(
        || t("gisa.name.buffer", &[("layer", crate::i18n::F::from(lname)), ("dist", crate::i18n::F::from(dist_s.clone()))]),
        str::to_string,
    );
    put_result(project, &res, &name, &t("gisa.undo.buffer", &[("layer", crate::i18n::F::from(lname))]))
}
/// `overlay(project, aId, bId, op, {name})`.
pub fn overlay(project: &mut Project, a_id: &str, b_id: &str, op: &str, opts: &Value) -> Value {
    let Some((a, b)) = pair(project, a_id, b_id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let res = ga::overlay(&a, &b, op, true);
    let an = a.get("name").and_then(Value::as_str).unwrap_or("");
    let bn = b.get("name").and_then(Value::as_str).unwrap_or("");
    let name = opts
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map_or_else(|| t(&format!("gisa.name.{op}"), &[("a", crate::i18n::F::from(an)), ("b", crate::i18n::F::from(bn))]), str::to_string);
    put_result(project, &res, &name, &t(&format!("gisa.undo.{op}"), &[("a", crate::i18n::F::from(an)), ("b", crate::i18n::F::from(bn))]))
}
/// `dissolve(project, id, field, {name})`.
pub fn dissolve(project: &mut Project, id: &str, field: Option<&str>, opts: &Value) -> Value {
    let Some(l) = engine_layer(project, id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let res = ga::dissolve(&l, field);
    let lname = l.get("name").and_then(Value::as_str).unwrap_or("");
    let name = opts
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map_or_else(|| t("gisa.name.dissolve", &[("layer", crate::i18n::F::from(lname))]), str::to_string);
    put_result(project, &res, &name, &t("gisa.undo.dissolve", &[("layer", crate::i18n::F::from(lname))]))
}
/// `join(project, targetId, sourceId, opts)`.
pub fn join(project: &mut Project, target_id: &str, source_id: &str, opts: &Value) -> Value {
    let Some((a, b)) = pair(project, target_id, source_id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let relation = opts.get("relation").and_then(Value::as_str).unwrap_or("intersects");
    let distance = opts.get("distance").and_then(Value::as_f64).unwrap_or(0.0);
    let mode = opts.get("mode").and_then(Value::as_str).unwrap_or("first");
    let pick: Option<Vec<String>> =
        opts.get("fields").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect());
    let keep = opts.get("keep") != Some(&Value::Bool(false));
    let res = ga::spatial_join(&a, &b, relation, distance, mode, pick.as_deref(), keep);
    let an = a.get("name").and_then(Value::as_str).unwrap_or("");
    let bn = b.get("name").and_then(Value::as_str).unwrap_or("");
    let name = opts
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map_or_else(|| t("gisa.name.join", &[("a", crate::i18n::F::from(an)), ("b", crate::i18n::F::from(bn))]), str::to_string);
    put_result(project, &res, &name, &t("gisa.undo.join", &[("a", crate::i18n::F::from(an)), ("b", crate::i18n::F::from(bn))]))
}
/// `select(project, id, text)`.
pub fn select(project: &Project, id: &str, text: &str) -> Value {
    let Some(l) = engine_layer(project, id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let r = ga::select_where(&l, text);
    if let Some(e) = r.get("error") {
        return json!({ "ok": false, "error": e.clone() });
    }
    let indices = r.get("indices").cloned().unwrap_or(Value::Null);
    json!({ "ok": true, "indices": indices, "total": arr(l.get("features")).len() })
}
/// `fromSelection(project, id, indices, {name})`.
pub fn from_selection(project: &mut Project, id: &str, indices: &[usize], opts: &Value) -> Value {
    let Some(l) = engine_layer(project, id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let res = ga::subset(&l, indices, None);
    let lname = l.get("name").and_then(Value::as_str).unwrap_or("");
    let name = opts
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map_or_else(|| t("gisa.name.selection", &[("layer", crate::i18n::F::from(lname))]), str::to_string);
    put_result(project, &res, &name, &t("gisa.undo.selection", &[("layer", crate::i18n::F::from(lname))]))
}
/// `stats(project, id, field, by)`.
pub fn stats(project: &Project, id: &str, field: Option<&str>, by: Option<&str>) -> Value {
    let Some(l) = engine_layer(project, id) else { return json!({ "error": { "code": "nolayer" } }) };
    ga::statistics(&l, field, by)
}
/// `measureSelection(project, id, indices)`.
pub fn measure_selection(project: &Project, id: &str, indices: &[usize]) -> Value {
    let Some(l) = engine_layer(project, id) else { return Value::Null };
    let feats = arr(l.get("features"));
    let (mut area, mut perimeter, mut length) = (0.0, 0.0, 0.0);
    for i in indices {
        if let Some(g) = feats.get(*i).and_then(|f| f.get("g")) {
            let m = ga::measure_feature(g);
            area += m.get("area").and_then(Value::as_f64).unwrap_or(0.0);
            perimeter += m.get("perimeter").and_then(Value::as_f64).unwrap_or(0.0);
            length += m.get("length").and_then(Value::as_f64).unwrap_or(0.0);
        }
    }
    json!({ "count": indices.len(), "geom": l.get("geom"), "area": area, "perimeter": perimeter, "length": length })
}
/// `calcGeometry(project, id)`: AREA / PERIMETER / LENGTH / X, Y fields written into the layer (one undo step).
pub fn calc_geometry(project: &mut Project, id: &str) -> Value {
    let Some(lv) = layer_json(project, id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let Some(eng) = engine_layer(project, id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let res = ga::add_measure(&eng);
    let old_n = arr(eng.get("fields")).len();
    let added: Vec<String> =
        arr(res.get("fields")).iter().skip(old_n).filter_map(|f| f.get("name").and_then(Value::as_str).map(str::to_string)).collect();
    let fields: Vec<Value> = arr(res.get("fields")).iter().map(|f| json!({ "name": f.get("name"), "type": f.get("type") })).collect();
    let feats = arr(res.get("features")).to_vec();
    let label = t("gisa.undo.calc", &[("layer", crate::i18n::F::from(crate::js::string_of(lv.get("name"))))]);
    let ok = project.edit_gis(&label, &mut |mut map, s| {
        if let Some(x) = s
            .get_mut("gis")
            .and_then(|g| g.get_mut("layers"))
            .and_then(Value::as_array_mut)
            .and_then(|a| a.iter_mut().find(|q| q.get("id").and_then(Value::as_str) == Some(id)))
        {
            if let Some(o) = x.as_object_mut() {
                o.insert("fields".into(), Value::Array(fields.clone()));
            }
        }
        let fs: Vec<Feature> = feats.iter().filter_map(feature_from_value).collect();
        let arc = Arc::new(fs);
        match map.iter_mut().find(|(k, _)| k == id) {
            Some(slot) => slot.1 = arc,
            None => map.push((id.to_string(), arc)),
        }
        Some(map)
    });
    if ok { json!({ "ok": true, "fields": added }) } else { json!({ "ok": false, "error": { "code": "full" } }) }
}

// ---------------------------------------------------------------------------------------------------- the attribute table
fn apply_table(
    project: &mut Project,
    id: &str,
    label: &str,
    fields: Option<&[Value]>,
    feats: &[Value],
    fix: Option<&dyn Fn(&mut Value)>,
) -> bool {
    let fs: Vec<Feature> = feats.iter().filter_map(feature_from_value).collect();
    project.edit_gis(label, &mut |mut map, s| {
        if let Some(x) = s
            .get_mut("gis")
            .and_then(|g| g.get_mut("layers"))
            .and_then(Value::as_array_mut)
            .and_then(|a| a.iter_mut().find(|q| q.get("id").and_then(Value::as_str) == Some(id)))
        {
            if let (Some(fs), Some(o)) = (fields, x.as_object_mut()) {
                o.insert("fields".into(), Value::Array(fs.to_vec()));
            }
            if let Some(fix) = fix {
                fix(x);
            }
        }
        let arc = Arc::new(fs.clone());
        match map.iter_mut().find(|(k, _)| k == id) {
            Some(slot) => slot.1 = arc,
            None => map.push((id.to_string(), arc)),
        }
        Some(map)
    })
}
/// `editCell(project, id, i, field, raw)`.
pub fn edit_cell(project: &mut Project, id: &str, i: usize, field: &str, raw: &Value) -> Value {
    let Some(l) = engine_layer(project, id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let fields = arr(l.get("fields"));
    let Some(f) = fields.iter().find(|x| x.get("name").and_then(Value::as_str) == Some(field)) else {
        return json!({ "ok": false, "error": { "code": "nofield", "name": field } });
    };
    let feats = arr(l.get("features")).to_vec();
    let Some(old_f) = feats.get(i) else { return json!({ "ok": false, "error": { "code": "norow" } }) };
    let ty = f.get("type").and_then(Value::as_str).unwrap_or("text");
    let c = gt::coerce(raw, ty);
    if c.get("ok") != Some(&Value::Bool(true)) {
        return json!({ "ok": false, "error": { "code": "type", "type": ty } });
    }
    let value = c.get("value").cloned().unwrap_or(Value::Null);
    let old = old_f.get("p").and_then(|p| p.get(field)).cloned().unwrap_or(Value::Null);
    let is_n = |v: &Value| v.is_null() || v.as_str() == Some("");
    if value == old || (is_n(&value) && is_n(&old)) {
        return json!({ "ok": true, "same": true });
    }
    let next = gt::set_cell(&feats, i, field, value);
    let name = l.get("name").and_then(Value::as_str).unwrap_or("");
    let label = t("gist.undo.cell", &[("layer", crate::i18n::F::from(name)), ("field", crate::i18n::F::from(field))]);
    if apply_table(project, id, &label, None, &next, None) {
        json!({ "ok": true })
    } else {
        json!({ "ok": false, "error": { "code": "full" } })
    }
}
/// `addField(project, id, name, type)`.
pub fn table_add_field(project: &mut Project, id: &str, name: &str, ty: &str) -> Value {
    let Some(l) = engine_layer(project, id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let r = gt::add_field(&l, name, ty);
    if let Some(e) = r.get("error") {
        return json!({ "ok": false, "error": { "code": e } });
    }
    let fname = r.get("name").and_then(Value::as_str).unwrap_or(name).to_string();
    let fields = arr(r.get("fields")).to_vec();
    let feats = arr(r.get("features")).to_vec();
    let lname = l.get("name").and_then(Value::as_str).unwrap_or("");
    let label = t("gist.undo.add", &[("layer", crate::i18n::F::from(lname)), ("field", crate::i18n::F::from(fname.as_str()))]);
    apply_table(project, id, &label, Some(&fields), &feats, None);
    json!({ "ok": true, "name": fname })
}
/// `renameField(project, id, from, to)`.
pub fn table_rename_field(project: &mut Project, id: &str, from: &str, to: &str) -> Value {
    let Some(l) = engine_layer(project, id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let r = gt::rename_field(&l, from, to);
    if let Some(e) = r.get("error") {
        return json!({ "ok": false, "error": { "code": e } });
    }
    let nname = r.get("name").and_then(Value::as_str).unwrap_or(to).to_string();
    let fields = arr(r.get("fields")).to_vec();
    let feats = arr(r.get("features")).to_vec();
    let lname = l.get("name").and_then(Value::as_str).unwrap_or("");
    let label = t(
        "gist.undo.rename",
        &[("layer", crate::i18n::F::from(lname)), ("from", crate::i18n::F::from(from)), ("to", crate::i18n::F::from(nname.as_str()))],
    );
    let fix = |x: &mut Value| {
        if x.get("label").and_then(|b| b.get("field")).and_then(Value::as_str) == Some(from)
            && let Some(o) = x.as_object_mut()
        {
            o.insert("label".into(), json!({ "field": nname }));
        }
        if let Some(sym) = x.get("symbology").filter(|s| s.is_object()).cloned() {
            let mut s = sym.as_object().cloned().unwrap_or_default();
            if s.get("field").and_then(Value::as_str) == Some(from) {
                s.insert("field".into(), json!(nname));
            }
            if s.get("sizeField").and_then(Value::as_str) == Some(from) {
                s.insert("sizeField".into(), json!(nname));
            }
            if let Some(o) = x.as_object_mut() {
                o.insert("symbology".into(), Value::Object(s));
            }
        }
    };
    apply_table(project, id, &label, Some(&fields), &feats, Some(&fix));
    json!({ "ok": true, "name": nname })
}
/// `removeField(project, id, name)`.
pub fn table_remove_field(project: &mut Project, id: &str, name: &str) -> Value {
    let Some(l) = engine_layer(project, id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let r = gt::remove_field(&l, name);
    if let Some(e) = r.get("error") {
        return json!({ "ok": false, "error": { "code": e } });
    }
    let fields = arr(r.get("fields")).to_vec();
    let feats = arr(r.get("features")).to_vec();
    let lname = l.get("name").and_then(Value::as_str).unwrap_or("");
    let label = t("gist.undo.remove", &[("layer", crate::i18n::F::from(lname)), ("field", crate::i18n::F::from(name))]);
    let words = Value::Array(fields.clone());
    let fix = move |x: &mut Value| {
        if x.get("label").and_then(|b| b.get("field")).and_then(Value::as_str) == Some(name)
            && let Some(o) = x.as_object_mut()
        {
            o.shift_remove("label");
        }
        if let Some(sym) = x.get("symbology").cloned() {
            let cleaned = gs::clean_symbology(Some(&sym), &words);
            if let Some(o) = x.as_object_mut() {
                match cleaned {
                    Some(c) => {
                        o.insert("symbology".into(), c);
                    }
                    None => {
                        o.shift_remove("symbology");
                    }
                }
            }
        }
    };
    apply_table(project, id, &label, Some(&fields), &feats, Some(&fix));
    json!({ "ok": true })
}
/// `calc(project, id, target, expression, {indices, create})`.
pub fn table_calc(project: &mut Project, id: &str, target: &str, expression: &str, opts: &Value) -> Value {
    let Some(l) = engine_layer(project, id) else { return json!({ "ok": false, "error": { "code": "nolayer" } }) };
    let indices: Option<Vec<usize>> = opts
        .get("indices")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_u64).filter_map(|x| usize::try_from(x).ok()).collect());
    let mut eng = l.clone();
    let mut fields_opt: Option<Vec<Value>> = None;
    let mut target_name = target.to_string();
    if let Some(create) = opts.get("create").filter(|c| c.is_object()) {
        let cname = create.get("name").and_then(Value::as_str).unwrap_or("");
        let cty = create.get("type").and_then(Value::as_str).unwrap_or("text");
        let a = gt::add_field(&eng, cname, cty);
        if let Some(e) = a.get("error") {
            return json!({ "ok": false, "error": { "code": e } });
        }
        target_name = a.get("name").and_then(Value::as_str).unwrap_or(cname).to_string();
        fields_opt = Some(arr(a.get("fields")).to_vec());
        if let Some(o) = eng.as_object_mut() {
            o.insert("fields".into(), a.get("fields").cloned().unwrap_or(Value::Null));
            o.insert("features".into(), a.get("features").cloned().unwrap_or(Value::Null));
        }
    }
    let r = gt::calculate(&eng, &target_name, expression, indices.as_deref());
    if let Some(e) = r.get("error") {
        return json!({ "ok": false, "error": e.clone() });
    }
    let feats = arr(r.get("features")).to_vec();
    let lname = l.get("name").and_then(Value::as_str).unwrap_or("");
    let label = t("gist.undo.calc", &[("layer", crate::i18n::F::from(lname)), ("field", crate::i18n::F::from(target_name.as_str()))]);
    apply_table(project, id, &label, fields_opt.as_deref(), &feats, None);
    json!({ "ok": true, "changed": r.get("changed").cloned().unwrap_or(json!(0)), "nulls": r.get("nulls").cloned().unwrap_or(json!(0)), "target": target_name })
}
/// `csv(project, id, indices)`.
pub fn table_csv(project: &Project, id: &str, indices: Option<&[usize]>) -> String {
    engine_layer(project, id).map_or_else(String::new, |l| gt::to_csv(&l, indices))
}
/// `describe(error)` of the analysis tools.
pub fn describe_analysis(e: Option<&Value>) -> String {
    let Some(e) = e else { return String::new() };
    let code = e.get("code").and_then(Value::as_str).unwrap_or("syntax");
    t(
        &format!("gisa.err.{code}"),
        &[
            ("name", crate::i18n::F::from(crate::js::string_of(e.get("name")))),
            ("pos", crate::i18n::F::from(crate::js::num_to_string(crate::js::numf(e.get("pos"))))),
            ("which", crate::i18n::F::from(crate::js::string_of(e.get("which")))),
        ],
    )
}
/// `describe(error)` of the attribute table.
pub fn describe_table(e: Option<&Value>) -> String {
    let Some(e) = e else { return String::new() };
    let code = e.get("code").and_then(Value::as_str).unwrap_or("syntax");
    t(
        &format!("gist.err.{code}"),
        &[
            ("name", crate::i18n::F::from(crate::js::string_of(e.get("name")))),
            ("pos", crate::i18n::F::from(crate::js::num_to_string(crate::js::numf(e.get("pos"))))),
            ("type", crate::i18n::F::from(crate::js::string_of(e.get("type")))),
        ],
    )
}
#[allow(dead_code)]
fn _unused(_g: Option<Geom>, _p: Pos) -> bool {
    true
}
