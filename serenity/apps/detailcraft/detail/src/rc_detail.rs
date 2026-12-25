//! rc-detail.js (0.9 RC.1): the adapter helpers — `barOf` (bar table plus custom Ø sizes), `mergeInto` (deep merge),
//! `cleanMeshTypes`, `cleanRc` (the file's `rc`: settings, cleaned elements with ids/phases, loose bars, mesh types,
//! warnings), `rcLabels`, `mergeSchedule`, `meshTable`, `roleText`, `looseGroups`, `checkText`, `rcProblems`. `rcBuild`
//! and `rcAnchor` wait for `elementBars`/`checkElement` in rc/elements.js.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::needless_range_loop)]

use crate::i18n::{F, t};
use crate::js::round;
use crate::rc::mesh::clean_sheet_type;
use crate::rebar;
use serde_json::{Value, json};
use std::f64::consts::PI;

pub const MAX_ELEMENTS: usize = 5000;
pub const MAX_LOOSE: usize = 200_000;

fn bar_json(b: &rebar::Bar) -> Value {
    let mut o = serde_json::Map::new();
    o.insert("name".into(), json!(b.name));
    o.insert("num".into(), json!(b.num));
    o.insert("db".into(), json!(b.db));
    o.insert("mass".into(), json!(b.mass));
    o.insert("area".into(), json!(b.area));
    o.insert("bendD".into(), json!(b.bend_d));
    if let Some(p) = b.pub_ {
        o.insert("pub".into(), json!({ "d": p[0], "w": p[1], "a": p[2] }));
    }
    o.insert("set".into(), json!(b.set));
    o.insert("markPre".into(), json!(b.mark_pre));
    o.insert("metric".into(), json!(b.metric));
    Value::Object(o)
}
/// `barOf(name)`: a bar of the table, or one read from a file at a size the table does not have (`Ø<d>`), or null.
pub fn bar_of(name: &str) -> Value {
    if let Some(b) = rebar::bar(name) {
        return bar_json(b);
    }
    let Some(rest) = name.strip_prefix('Ø') else { return Value::Null };
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit() || c == '.') || rest.matches('.').count() > 1 {
        return Value::Null;
    }
    let db: f64 = match rest.parse() {
        Ok(v) => v,
        Err(_) => return Value::Null,
    };
    let area = PI * db * db / 4.0;
    json!({
        "name": name, "num": db, "db": db, "area": area, "mass": area * 7850.0 * 1e-6, "bendD": 4.0 * db,
        "set": "other", "markPre": format!("D{}", round(db)), "metric": name
    })
}
/// `mergeInto(obj, patch)`: a deep merge (objects only; arrays and values replace).
pub fn merge_into(obj: &Value, patch: &Value) -> Value {
    let mut out: serde_json::Map<String, Value> = match obj {
        Value::Object(o) => o.clone(),
        _ => serde_json::Map::new(),
    };
    if let Some(po) = patch.as_object() {
        for (k, v) in po {
            let both_objects = v.is_object() && obj.get(k).is_some_and(Value::is_object);
            out.insert(k.clone(), if both_objects { merge_into(obj.get(k).unwrap_or(&Value::Null), v) } else { v.clone() });
        }
    }
    Value::Object(out)
}
/// The saved sheet types of a file: named, each cleaned, no repeated name, at most 100.
pub fn clean_mesh_types(list: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let arr = list.and_then(Value::as_array).cloned().unwrap_or_default();
    for x in arr.iter().take(100) {
        let r = clean_sheet_type(x);
        if r.get("ok").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        let Some(t) = r.get("type") else { continue };
        let name = t.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        if name.is_empty() || seen.contains(&name) {
            continue;
        }
        seen.push(name);
        out.push(t.clone());
    }
    out
}
/// `rcLabels(rc)`: element labels — its name, else "Concrete beam 2" (numbered per kind in model order).
pub fn rc_labels(rc: &Value, t: &dyn Fn(&str, Option<&Value>) -> String) -> Vec<Value> {
    let mut n: Vec<(String, i64)> = Vec::new();
    let mut out: Vec<Value> = Vec::new();
    for el in rc.get("elements").and_then(Value::as_array).into_iter().flatten() {
        let kind = el.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
        let count = match n.iter_mut().find(|(k, _)| *k == kind) {
            Some(e) => {
                e.1 += 1;
                e.1
            }
            None => {
                n.push((kind.clone(), 1));
                1
            }
        };
        let id = el.get("id").cloned().unwrap_or(Value::Null);
        let name = el.get("name").and_then(Value::as_str).unwrap_or("");
        let label = if !name.is_empty() {
            name.to_string()
        } else {
            let kind_word = t(&format!("rc.kind.{kind}"), None);
            t("rc.label", Some(&json!({ "kind": kind_word, "n": count })))
        };
        out.push(json!([id, label]));
    }
    out
}
/// `mergeSchedule(foot, rcs)`: footing rows then the structure's rows (one table, one CSV, one total).
pub fn merge_schedule(foot: &Value, rcs: &Value) -> Value {
    let rows_of = |v: &Value| v.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    let foot_rows = rows_of(foot);
    let rc_rows = rcs.get("schedule").and_then(|s| s.get("rows")).and_then(Value::as_array).cloned().unwrap_or_default();
    let mut rows = foot_rows.clone();
    rows.extend(rc_rows.clone());
    json!({
        "rows": rows,
        "byFooting": foot.get("byFooting").cloned().unwrap_or(Value::Null),
        "byElement": rcs.get("schedule").and_then(|s| s.get("byElement")).cloned().unwrap_or(Value::Null),
        "footRows": foot_rows,
        "rcRows": rc_rows
    })
}
/// `meshTable(mesh)`: the mesh list as a table (header, rows, total): sizes in mm, areas in m², weight in kg.
pub fn mesh_table(mesh: &Value, t: &dyn Fn(&str, Option<&Value>) -> String) -> Value {
    let m2 = |v: f64| round(v / 1e4) / 100.0;
    let kg = |v: f64| round(v * 100.0) / 100.0;
    let head: Vec<Value> = [
        "rc.mesh.col.mark",
        "rc.mesh.col.kind",
        "rc.mesh.col.length",
        "rc.mesh.col.width",
        "rc.mesh.col.count",
        "rc.mesh.col.wl",
        "rc.mesh.col.wc",
        "rc.mesh.col.laid",
        "rc.mesh.col.bought",
        "rc.mesh.col.kg",
    ]
    .iter()
    .map(|k| json!(t(k, None)))
    .collect();
    let mut out: Vec<Value> = vec![Value::Array(head)];
    let rows = mesh.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    for r in &rows {
        let g = |k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let full = r.get("full").is_some_and(|v| v.as_bool().unwrap_or(false));
        out.push(json!([
            r.get("mark").cloned().unwrap_or(Value::Null),
            t(if full { "rc.mesh.kind.full" } else { "rc.mesh.kind.cut" }, None),
            json!(round(g("length"))),
            json!(round(g("width"))),
            r.get("count").cloned().unwrap_or(json!(0)),
            r.get("nL").cloned().unwrap_or(json!(0)),
            r.get("nC").cloned().unwrap_or(json!(0)),
            json!(m2(g("areaLaid"))),
            json!(m2(g("areaBought"))),
            json!(kg(g("weight")))
        ]));
    }
    let tot = mesh.get("totals").cloned().unwrap_or_else(|| json!({}));
    let g = |k: &str| tot.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    out.push(json!([
        t("rc.mesh.col.total", None),
        "",
        "",
        "",
        tot.get("count").cloned().unwrap_or(json!(0)),
        "",
        "",
        json!(m2(g("areaLaid"))),
        json!(m2(g("areaBought"))),
        json!(kg(g("weight")))
    ]));
    Value::Array(out)
}

/// `roleText(el, g)`: what a bar does, in words, for the schedule's "used for" column.
pub fn role_text(el: &Value, g: &Value, t: &dyn Fn(&str, Option<&Value>) -> String) -> String {
    let role = g.get("role").and_then(Value::as_str).unwrap_or("");
    let base = role.split(':').next().unwrap_or(role);
    let kind = el.get("kind").and_then(Value::as_str).unwrap_or("");
    if kind == "loose" {
        let host = g.get("hostName").and_then(Value::as_str).unwrap_or("");
        return if !host.is_empty() { t("rc.role.loose-in", Some(&json!({ "host": host }))) } else { t("rc.role.loose", None) };
    }
    let kind_word = t(&format!("rc.kind.{kind}"), None).to_lowercase();
    format!("{} ({kind_word})", t(&format!("rc.role.{base}"), None))
}
fn bar_struct(name: &str) -> Option<rebar::Bar> {
    if let Some(b) = rebar::bar(name) {
        return Some(b.clone());
    }
    let rest = name.strip_prefix('Ø')?;
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit() || c == '.') {
        return None;
    }
    let db: f64 = rest.parse().ok()?;
    let area = PI * db * db / 4.0;
    Some(rebar::Bar {
        name: name.to_string(),
        num: db,
        db,
        mass: area * 7850.0 * 1e-6,
        area,
        bend_d: 4.0 * db,
        set: "other",
        mark_pre: format!("D{}", round(db)),
        metric: name.to_string(),
        r: 0.0,
        pp: 0.0,
        pub_: None,
    })
}
fn pts3(v: &Value) -> Vec<[f64; 3]> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let a = p.as_array()?;
            Some([a.first().and_then(Value::as_f64)?, a.get(1).and_then(Value::as_f64)?, a.get(2).and_then(Value::as_f64)?])
        })
        .collect()
}
/// `looseGroups(list)`: loose bars as groups (identical bars of one host together).
pub fn loose_groups(list: &Value) -> Vec<Value> {
    let mut groups: Vec<Value> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let arr = list.as_array().cloned().unwrap_or_default();
    for b in &arr {
        let bar_name = b.get("bar").and_then(Value::as_str).unwrap_or("");
        if bar_struct(bar_name).is_none() {
            continue;
        }
        let bar = bar_struct(bar_name).unwrap_or_else(|| {
            rebar::bars().first().cloned().unwrap_or(rebar::Bar {
                name: String::new(),
                num: 0.0,
                db: 0.0,
                mass: 0.0,
                area: 0.0,
                bend_d: 0.0,
                set: "other",
                mark_pre: String::new(),
                metric: String::new(),
                r: 0.0,
                pp: 0.0,
                pub_: None,
            })
        });
        let pts = pts3(b.get("pts").unwrap_or(&Value::Null));
        let rc_v = b.get("rc").and_then(Value::as_f64).unwrap_or(0.0);
        let shape = crate::rc::loose::classify(&pts);
        let dim_shape = if matches!(shape, "T" | "K" | "S" | "L" | "U") { shape } else { "K" };
        let dims = crate::rc::bars::out_dims(dim_shape, &pts, &bar, rc_v);
        let length = crate::rc::bars::center_length(&pts, rc_v);
        let mark = b.get("mark").and_then(Value::as_str).unwrap_or("").to_string();
        let host = b.get("host").cloned().unwrap_or(Value::Null);
        let host_guid = host.get("guid").and_then(Value::as_str).unwrap_or("").to_string();
        let host_name = host.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let mut key_parts: Vec<String> = vec![bar_name.to_string(), shape.to_string(), mark.clone(), host_guid];
        if let Some(d) = dims.as_object() {
            for v in d.values() {
                key_parts.push(format!("{}", round(v.as_f64().unwrap_or(f64::NAN))));
            }
        }
        key_parts.push(format!("{}", round(length)));
        let key = key_parts.join("|");
        if let Some(idx) = keys.iter().position(|k| *k == key) {
            if let Some(g) = groups.get_mut(idx) {
                if let Some(polys) = g.get_mut("polys").and_then(Value::as_array_mut) {
                    polys.push(Value::Array(pts.iter().map(|p| json!(p)).collect()));
                }
                if let Some(ids) = g.get_mut("ids").and_then(Value::as_array_mut) {
                    ids.push(b.get("id").cloned().unwrap_or(Value::Null));
                }
                let count = g.get("count").and_then(Value::as_i64).unwrap_or(0) + 1;
                g["count"] = json!(count);
            }
        } else {
            keys.push(key);
            groups.push(json!({
                "role": "loose", "bar": bar_name, "shape": shape, "dims": dims, "length": length, "rc": rc_v,
                "polys": [pts.iter().map(|p| json!(p)).collect::<Vec<_>>()], "ids": [b.get("id").cloned().unwrap_or(Value::Null)],
                "count": 1, "mark": mark, "hostName": host_name, "host": host
            }));
        }
    }
    groups
}
/// A check in words (`rc.chk.<code>` with the vars the app's wording reads).
pub fn check_text(c: &Value, t: &dyn Fn(&str, Option<&Value>) -> String) -> String {
    let r1 = |v: Option<f64>| -> Value {
        match v {
            Some(x) if x.is_finite() => json!(round(x * 10.0) / 10.0),
            _ => Value::Null,
        }
    };
    let mut vars: serde_json::Map<String, Value> = c.get("vars").and_then(Value::as_object).cloned().unwrap_or_default();
    vars.insert("clause".into(), c.get("clause").cloned().unwrap_or(Value::Null));
    vars.insert("found".into(), r1(c.pointer("/found/value").and_then(Value::as_f64)));
    vars.insert("req".into(), r1(c.pointer("/req/value").and_then(Value::as_f64)));
    let unit = match c.pointer("/req/unit").and_then(Value::as_str) {
        Some("pct") => "%".to_string(),
        Some(u) => u.to_string(),
        None => String::new(),
    };
    vars.insert("unit".into(), json!(unit));
    if let Some(role) = vars.get("role").and_then(Value::as_str).map(ToString::to_string) {
        let base = role.split(':').next().unwrap_or(&role).to_string();
        vars.insert("role".into(), json!(t(&format!("rc.role.{base}"), None)));
    }
    if let Some(end) = vars.get("end").cloned() {
        let truthy = match &end {
            Value::Bool(b) => *b,
            Value::Null => false,
            Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
            Value::String(s) => !s.is_empty(),
            _ => true,
        };
        vars.insert("end".into(), json!(t(if truthy { "rc.end.end" } else { "rc.end.start" }, None)));
    }
    for (key, prefix) in [("zone", "rc.zone."), ("exposure", "rc.exposure."), ("from", "rc.from.")] {
        if let Some(v) = vars.get(key).and_then(Value::as_str).map(ToString::to_string) {
            vars.insert(key.into(), json!(t(&format!("{prefix}{v}"), None)));
        }
    }
    if let Some(d) = vars.get("dir").and_then(Value::as_str).map(ToString::to_string) {
        vars.insert("dir".into(), json!(d.to_uppercase()));
    }
    if let Some(k) = vars.get("kind").and_then(Value::as_str).map(ToString::to_string) {
        vars.insert("kind".into(), json!(t(&format!("rc.lapkind.{k}"), None)));
    }
    if let Some(layer) = vars.get("layer").and_then(Value::as_str).map(ToString::to_string) {
        if matches!(layer.as_str(), "bottom" | "top" | "near" | "far") {
            vars.insert("layer".into(), json!(t(&format!("rc.mesh.layer.{layer}"), None)));
        }
    }
    let code = c.get("code").and_then(Value::as_str).unwrap_or("");
    t(&format!("rc.chk.{code}"), Some(&Value::Object(vars)))
}
/// `t('rc.err.' + code, vars)`: the words of a refusal code with its numeric/string vars.
pub fn rc_err_text(code: &str, vars: Option<&Value>) -> String {
    let key = format!("rc.err.{code}");
    let vars: Vec<(String, F)> = vars
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(k, v)| {
            let f = match v {
                Value::Number(n) => F::N(n.as_f64().unwrap_or(f64::NAN)),
                Value::String(s) => F::S(s.clone()),
                _ => F::S(crate::js::string_of(Some(v))),
            };
            (k.clone(), f)
        })
        .collect();
    let pairs: Vec<(&str, F)> = vars.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
    t(&key, &pairs)
}

/// `errText(r)`: the words of an element's refusal (`rc.err.<code>`).
pub fn err_text(r: &Value) -> String {
    let code = r.get("code").and_then(Value::as_str).unwrap_or("");
    rc_err_text(code, r.get("vars"))
}

/// The default `uid(id, p)` = `id || p + '1'`.
fn uid_of(id: Option<&Value>, p: &str) -> String {
    match id {
        Some(v) if crate::js::truthy(Some(v)) => crate::js::string_of(Some(v)),
        _ => format!("{p}1"),
    }
}

/// `cleanRc(j, uid)`: the file's `rc` (untrusted) — settings, cleaned elements with ids and phases, loose bars (a bar
/// without a table size named `Ø<d>`), mesh sheet types, warnings; null when there is nothing to keep.
pub fn clean_rc(j: &Value) -> Value {
    clean_rc_uid(j, &mut |id, p| uid_of(Some(id), p))
}

/// [`clean_rc`] with the caller's id function (the model's `uid`).
pub fn clean_rc_uid(j: &Value, uid: &mut dyn FnMut(&Value, &str) -> String) -> Value {
    if !j.is_object() && !j.is_array() {
        return Value::Null;
    }
    let mut out = serde_json::Map::new();
    out.insert("settings".into(), crate::rc::elements::clean_settings(j.get("settings")));
    let mut warnings: Vec<Value> = Vec::new();
    let has_bar = |n: &str| !bar_of(n).is_null();
    let mut elements: Vec<Value> = Vec::new();
    for e in j.get("elements").and_then(Value::as_array).into_iter().flatten().take(MAX_ELEMENTS) {
        let r = crate::rc::elements::clean_element(e, &has_bar);
        if r.get("ok").and_then(Value::as_bool) != Some(true) {
            warnings.push(Value::from(err_text(&r)));
            continue;
        }
        let ph = crate::js::num(e.get("phase"));
        let phase = if ph.is_finite() && ph.fract() == 0.0 && (1.0..=999.0).contains(&ph) { ph } else { 1.0 };
        let mut rec = serde_json::Map::new();
        rec.insert("id".into(), Value::from(uid(e.get("id").unwrap_or(&Value::Null), "r")));
        rec.insert("phase".into(), json!(phase));
        if let Some(o) = r.get("element").and_then(Value::as_object) {
            for (k, v) in o {
                rec.insert(k.clone(), v.clone());
            }
        }
        elements.push(Value::Object(rec));
    }
    let sizes = crate::rc::loose::table_sizes();
    let mut loose: Vec<Value> = Vec::new();
    let mut dropped = 0usize;
    for b in j.get("loose").and_then(Value::as_array).into_iter().flatten().take(MAX_LOOSE) {
        let Some(mut c) = crate::rc::loose::clean_loose(b, &sizes) else {
            dropped += 1;
            continue;
        };
        if c.get("bar").is_none_or(Value::is_null) {
            let db = c.get("db").and_then(Value::as_f64).unwrap_or(0.0);
            c["bar"] = Value::from(format!("Ø{}", crate::js::num_to_string(round(db * 10.0) / 10.0)));
        }
        let mut rec = serde_json::Map::new();
        rec.insert("id".into(), Value::from(uid(b.get("id").unwrap_or(&Value::Null), "x")));
        if let Some(o) = c.as_object() {
            for (k, v) in o {
                rec.insert(k.clone(), v.clone());
            }
        }
        loose.push(Value::Object(rec));
    }
    if dropped > 0 {
        warnings.push(Value::from(t("rc.warn.loose-dropped", &[("n", F::N(dropped as f64))])));
    }
    let mt = clean_mesh_types(j.get("meshTypes"));
    let keep = !elements.is_empty() || !loose.is_empty() || crate::js::truthy(j.get("settings")) || !mt.is_empty();
    out.insert("elements".into(), Value::Array(elements));
    out.insert("loose".into(), Value::Array(loose));
    if !mt.is_empty() {
        out.insert("meshTypes".into(), Value::Array(mt));
    }
    out.insert("warnings".into(), Value::Array(warnings));
    if keep { Value::Object(out) } else { Value::Null }
}

/// `rcProblems(rb, labelOf)`: the checks the Problems panel shows (failures and anchor-unknown notes).
pub fn rc_problems(rb: &Value, label_of: Option<&dyn Fn(&str) -> String>, t: &dyn Fn(&str, Option<&Value>) -> String) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let default_label = |id: &str| -> String {
        if let Some(o) = rb.get("labels").and_then(Value::as_object) {
            if let Some(s) = o.get(id).and_then(Value::as_str) {
                return s.to_string();
            }
        }
        id.to_string()
    };
    for item in rb.get("items").and_then(Value::as_array).into_iter().flatten() {
        let el = item.get("el").cloned().unwrap_or_else(|| json!({}));
        let el_id = el.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let label = match label_of {
            Some(f) => f(&el_id),
            None => default_label(&el_id),
        };
        for c in item.get("checks").and_then(Value::as_array).into_iter().flatten() {
            let status = c.get("status").and_then(Value::as_str).unwrap_or("");
            let code = c.get("code").and_then(Value::as_str).unwrap_or("");
            if status == "ok" || (status == "note" && code != "anchor-unknown") {
                continue;
            }
            let mut vars: serde_json::Map<String, Value> = serde_json::Map::new();
            for (k, v) in c.get("vars").and_then(Value::as_object).into_iter().flatten() {
                let keep = v.is_number() || v.as_str().is_some_and(|s| s.chars().count() < 60);
                if keep {
                    vars.insert(k.clone(), v.clone());
                }
            }
            let c_id = c.get("id").and_then(Value::as_str).unwrap_or("");
            let severity =
                if status == "note" { "note".to_string() } else { c.get("severity").and_then(Value::as_str).unwrap_or("").to_string() };
            let clause = c.get("clause").and_then(Value::as_str).unwrap_or("").to_string();
            let mut text = format!("{label}: {}", check_text(c, t));
            if !clause.is_empty() {
                text.push_str(&format!(" ({clause})"));
            }
            let mut o = serde_json::Map::new();
            o.insert("id".into(), json!(format!("rc:{el_id}:{c_id}")));
            o.insert("code".into(), json!(format!("rc.{code}")));
            o.insert("severity".into(), json!(severity));
            o.insert("msg".into(), json!({ "key": format!("rc.chk.{code}"), "vars": Value::Object(vars) }));
            o.insert("text".into(), json!(text));
            o.insert("about".into(), json!([{ "kind": "rc", "id": el_id, "label": label }]));
            o.insert("source".into(), json!({ "kind": "check", "name": "detailcraft.rebar" }));
            o.insert("clause".into(), json!(clause));
            if let Some(req) = c.get("req").filter(|v| match v {
                Value::Null => false,
                Value::Bool(b) => *b,
                Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
                Value::String(s) => !s.is_empty(),
                _ => true,
            }) {
                o.insert("req".into(), req.clone());
            }
            if let Some(found) = c.get("found").filter(|v| match v {
                Value::Null => false,
                Value::Bool(b) => *b,
                Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
                Value::String(s) => !s.is_empty(),
                _ => true,
            }) {
                o.insert("found".into(), found.clone());
            }
            out.push(Value::Object(o));
        }
    }
    out
}

/// `rcAnchor(state, ref)`: [x, y, z] where a ⚠ marker sits — a loose bar's middle point, or the middle of an element
/// `rcBuild(state)`: the RC structure built — each element with its bars (`elementBars`) and its checks
/// (`checkElement`), the loose-bar groups, the schedule over the whole structure (loose bars when any), the mesh
/// sheets marked together, the settings, the by-id map and the labels. The JS `try/catch` around an element's bars and
/// checks protects against a bar of the table missing from a cleaned element; the port has no throw path there.
pub fn rc_build(state: &Value, t: &dyn Fn(&str, Option<&Value>) -> String) -> Value {
    let rc = state.get("rc").filter(|v| !v.is_null()).cloned().unwrap_or(Value::Null);
    let settings = match rc.get("settings") {
        Some(s) => s.clone(),
        None => crate::rc::elements::clean_settings(None),
    };
    let elements = rc.get("elements").and_then(Value::as_array).cloned().unwrap_or_default();
    let footings = state.get("footings").and_then(Value::as_array).cloned().unwrap_or_default();
    let ctx = crate::rc::elements::Ctx { settings: &settings, elements: &elements, footings: &footings };
    let mut items: Vec<Value> = Vec::new();
    let mut by_id = serde_json::Map::new();
    for el in &elements {
        let res = crate::rc::elements::element_bars(el, &ctx);
        let checks = crate::rc::elements::check_element(el, &res, &ctx);
        let it = json!({ "el": el, "res": res, "checks": checks });
        by_id.insert(el["id"].as_str().unwrap_or("").to_string(), it.clone());
        items.push(it);
    }
    let loose = loose_groups(&rc.get("loose").cloned().unwrap_or(json!([])));
    let mesh_laids: Vec<Value> = items.iter().flat_map(|i| i["res"]["info"]["mesh"].as_array().cloned().unwrap_or_default()).collect();
    let marked = crate::rc::mesh::assign_marks(Value::Array(mesh_laids));
    let mut mesh = crate::rc::mesh::mesh_list(&marked);
    if let Some(o) = mesh.as_object_mut() {
        o.insert("laids".into(), marked);
    }
    let mut sched_items: Vec<Value> = items.iter().map(|i| json!({ "el": i["el"], "groups": i["res"]["groups"] })).collect();
    if !loose.is_empty() {
        sched_items.push(json!({ "el": { "id": "loose", "kind": "loose" }, "groups": loose }));
    }
    let bar_of = |name: &str| -> Option<crate::rc::schedule::ScheduleBar> {
        let b = bar_of(name);
        if b.is_null() {
            return None;
        }
        Some(crate::rc::schedule::ScheduleBar {
            mark_pre: b["markPre"].as_str().unwrap_or("").to_string(),
            mass: b["mass"].as_f64().unwrap_or(0.0),
        })
    };
    let role_label = |el: &Value, g: &Value| -> String { role_text(el, g, t) };
    let schedule = crate::rc::schedule::rc_schedule(&Value::Array(sched_items), &bar_of, &role_label);
    let labels = rc_labels(&rc, t);
    json!({ "items": items, "loose": loose, "schedule": schedule, "byId": by_id, "settings": settings, "mesh": mesh, "labels": labels })
}

/// body's top face; null when the reference names nothing (or the model has no `rc`).
pub fn rc_anchor(state: &Value, r: Option<&Value>) -> Value {
    let Some(r) = r else { return Value::Null };
    let Some(rc) = state.get("rc").filter(|v| crate::js::truthy(Some(v))) else { return Value::Null };
    let kind = r.get("kind").and_then(Value::as_str).unwrap_or("");
    let id = r.get("id").and_then(Value::as_str).unwrap_or("");
    if kind == "rcbar" {
        let b = rc.get("loose").and_then(Value::as_array).and_then(|a| a.iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id)));
        let Some(b) = b else { return Value::Null };
        let pts = b.get("pts").and_then(Value::as_array).cloned().unwrap_or_default();
        return pts.get(pts.len() / 2).cloned().unwrap_or(Value::Null);
    }
    if kind != "rc" {
        return Value::Null;
    }
    let el = rc.get("elements").and_then(Value::as_array).and_then(|a| a.iter().find(|x| x.get("id").and_then(Value::as_str) == Some(id)));
    let Some(el) = el else { return Value::Null };
    let bd = crate::rc::elements::body_of(el);
    let g3 = |k: &str, i: usize| bd.get(k).and_then(|v| v.get(i)).and_then(Value::as_f64).unwrap_or(0.0);
    let (a, b, c) = (g3("size", 0), g3("size", 1), g3("size", 2));
    let pts: Vec<Value> = (0..3).map(|i| json!(g3("o", i) + g3("ex", i) * a / 2.0 + g3("ey", i) * b / 2.0 + g3("ez", i) * c)).collect();
    Value::Array(pts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rel(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }
    fn key_t(k: &str, _: Option<&Value>) -> String {
        k.to_string()
    }
    /// whole floats written as integers (JSON.stringify does), for comparing with the oracle
    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }

    #[test]
    fn rc_detail_helpers_oracle() {
        // oracle: node on app/rc-detail.js (i18n not loaded: t returns keys)
        let b = bar_of("Ø16");
        assert_eq!(b["name"], json!("Ø16"));
        assert_eq!(b["num"], json!(16.0));
        assert_eq!(b["db"], json!(16.0));
        rel(b["area"].as_f64().unwrap_or(0.0), 201.06192982974676, 1e-9);
        rel(b["mass"].as_f64().unwrap_or(0.0), 1.578336149163512, 1e-12);
        assert_eq!(b["bendD"], json!(64.0));
        assert_eq!(b["set"], json!("other"));
        assert_eq!(b["markPre"], json!("D16"));
        assert_eq!(b["metric"], json!("Ø16"));
        let b = bar_of("#6");
        assert_eq!(b["name"], json!("#6"));
        rel(b["db"].as_f64().unwrap_or(0.0), 19.049999999999997, 1e-12);
        rel(b["area"].as_f64().unwrap_or(0.0), 283.87039999999996, 1e-9);
        rel(b["mass"].as_f64().unwrap_or(0.0), 2.23522223788, 1e-12);
        assert_eq!(b["bendD"], json!(114.3));
        assert_eq!(b["set"], json!("astm"));
        assert_eq!(b["markPre"], json!("6"));
        assert_eq!(b["metric"], json!("#19"));
        assert_eq!(b["pub"], json!({ "d": 0.75, "w": 1.502, "a": 0.44 }));
        assert_eq!(bar_of("x"), Value::Null);
        assert_eq!(bar_of(""), Value::Null);
        let b4 = bar_of("Ø12.5");
        rel(b4["area"].as_f64().unwrap_or(0.0), 122.7184630308513, 1e-9);
        rel(b4["mass"].as_f64().unwrap_or(0.0), 0.9633399347921826, 1e-12);
        assert_eq!(b4["bendD"], json!(50.0));
        assert_eq!(b4["markPre"], json!("D13"));
        // mergeInto
        let m = merge_into(
            &json!({ "a": { "b": 1, "c": 2 }, "d": [1, 2], "e": 3 }),
            &json!({ "a": { "c": 9, "x": 1 }, "d": [3], "e": { "y": 2 }, "f": 4 }),
        );
        assert_eq!(m, json!({ "a": { "b": 1, "c": 9, "x": 1 }, "d": [3], "e": { "y": 2 }, "f": 4 }));
        assert_eq!(merge_into(&Value::Null, &json!({ "a": 1, "b": { "c": 2 } })), json!({ "a": 1, "b": { "c": 2 } }));
        // cleanMeshTypes
        let mt = clean_mesh_types(Some(&json!([
            { "name": "M1", "dL": 6, "dC": 6, "pL": 200, "pC": 200 },
            { "name": "M1", "dL": 5 },
            { "name": "" },
            { "dL": 1 },
            { "name": "M2" },
            null
        ])));
        assert_eq!(
            norm(&Value::Array(mt)),
            json!([
                { "name": "M1", "dL": 6, "dC": 6, "pL": 200, "pC": 200, "length": 4800, "width": 2400, "ohL0": 0, "ohL1": 0, "ohC0": 0, "ohC1": 0, "outer": "L" },
                { "name": "M2", "dL": 8, "dC": 8, "pL": 200, "pC": 200, "length": 4800, "width": 2400, "ohL0": 0, "ohL1": 0, "ohC0": 0, "ohC1": 0, "outer": "L" }
            ])
        );
        // rcLabels (key t)
        let labels = rc_labels(
            &json!({ "elements": [
            { "id": "e1", "kind": "beam", "name": "B-one" }, { "id": "e2", "kind": "beam" }, { "id": "e3", "kind": "column" }, { "id": "e4", "kind": "slab", "name": "" }
        ] }),
            &key_t,
        );
        assert_eq!(Value::Array(labels), json!([["e1", "B-one"], ["e2", "rc.label"], ["e3", "rc.label"], ["e4", "rc.label"]]));
        // mergeSchedule
        let ms = merge_schedule(
            &json!({ "rows": [{ "mark": "F1", "total": 10 }], "byFooting": [["f1", ["F1"]]] }),
            &json!({ "schedule": { "rows": [{ "mark": "R1", "total": 20 }], "byElement": [["e1", ["R1"]]] } }),
        );
        assert_eq!(
            ms,
            json!({
                "rows": [{ "mark": "F1", "total": 10 }, { "mark": "R1", "total": 20 }],
                "byFooting": [["f1", ["F1"]]], "byElement": [["e1", ["R1"]]],
                "footRows": [{ "mark": "F1", "total": 10 }], "rcRows": [{ "mark": "R1", "total": 20 }]
            })
        );
        // meshTable (key t)
        let table = mesh_table(
            &json!({
                "rows": [{ "mark": "M1", "full": true, "length": 4800.4, "width": 2400.2, "count": 2, "nL": 3, "nC": 2, "areaLaid": 123456, "areaBought": 200000, "weight": 333.336 }],
                "totals": { "count": 2, "areaLaid": 123456, "areaBought": 200000, "weight": 333.336 }
            }),
            &key_t,
        );
        assert_eq!(
            norm(&table),
            json!([
                [
                    "rc.mesh.col.mark",
                    "rc.mesh.col.kind",
                    "rc.mesh.col.length",
                    "rc.mesh.col.width",
                    "rc.mesh.col.count",
                    "rc.mesh.col.wl",
                    "rc.mesh.col.wc",
                    "rc.mesh.col.laid",
                    "rc.mesh.col.bought",
                    "rc.mesh.col.kg"
                ],
                ["M1", "rc.mesh.kind.full", 4800, 2400, 2, 3, 2, 0.12, 0.2, 333.34],
                ["rc.mesh.col.total", "", "", "", 2, "", "", 0.12, 0.2, 333.34]
            ])
        );
        assert_eq!((MAX_ELEMENTS, MAX_LOOSE), (5000, 200000));
    }

    #[test]
    fn rc_detail_adapter_tail_oracle() {
        // oracle: node on app/rc-detail.js roleText/looseGroups/checkText/rcProblems with a key-returning t
        assert_eq!(role_text(&json!({ "kind": "beam" }), &json!({ "role": "main" }), &key_t), "rc.role.main (rc.kind.beam)");
        assert_eq!(role_text(&json!({ "kind": "column" }), &json!({ "role": "links:main" }), &key_t), "rc.role.links (rc.kind.column)");
        assert_eq!(role_text(&json!({ "kind": "loose" }), &json!({ "role": "loose", "hostName": "B2" }), &key_t), "rc.role.loose-in");
        assert_eq!(role_text(&json!({ "kind": "loose" }), &json!({ "role": "loose" }), &key_t), "rc.role.loose");
        let groups = loose_groups(&json!([
            { "id": "x1", "bar": "#4", "pts": [[0, 0, 0], [1000, 0, 0]], "rc": 0, "mark": "1", "host": { "guid": "g1", "name": "H1" } },
            { "id": "x2", "bar": "#4", "pts": [[0, 0, 0], [1000, 0, 0]], "rc": 0, "mark": "1", "host": { "guid": "g1", "name": "H1" } },
            { "id": "x3", "bar": "Ø10", "pts": [[0, 0, 0], [0, 0, 500], [400, 0, 500]], "rc": 50, "mark": "", "host": null },
            { "id": "x4", "bar": "zz", "pts": [[0, 0, 0]], "rc": 0 }
        ]));
        assert_eq!(
            norm(&Value::Array(groups)),
            json!([
                { "role": "loose", "bar": "#4", "shape": "S", "dims": { "A": 1000 }, "length": 1000, "rc": 0,
                  "polys": [[[0, 0, 0], [1000, 0, 0]], [[0, 0, 0], [1000, 0, 0]]], "ids": ["x1", "x2"], "count": 2, "mark": "1", "hostName": "H1", "host": { "guid": "g1", "name": "H1" } },
                { "role": "loose", "bar": "Ø10", "shape": "L", "dims": { "A": 505, "B": 405 }, "length": 878.5398163397448, "rc": 50,
                  "polys": [[[0, 0, 0], [0, 0, 500], [400, 0, 500]]], "ids": ["x3"], "count": 1, "mark": "", "hostName": "", "host": null }
            ])
        );
        let c1 = json!({ "id": "c1", "code": "spacing", "clause": "9.7.3", "status": "fail", "severity": "error",
            "vars": { "spacing": 120, "req": 150, "role": "main", "layer": "bottom", "exposure": "interior", "end": true, "zone": "ends", "kind": "beam" },
            "found": { "value": 120.04, "unit": "mm" }, "req": { "value": 150, "unit": "mm" } });
        let c2 = json!({ "id": "c2", "code": "anchor-unknown", "clause": "", "status": "note", "severity": "info", "vars": { "why": "support missing" } });
        let c3 = json!({ "id": "c3", "code": "ok-code", "status": "ok", "severity": "info", "vars": {} });
        let c4 = json!({ "id": "c4", "code": "cover", "clause": "20.5", "status": "fail", "severity": "error",
            "vars": { "v": "a long string value that is over sixty characters long for the vars filter yes indeed", "n": 1, "role": "links:x", "layer": "top", "end": false } });
        assert_eq!(check_text(&c1, &key_t), "rc.chk.spacing");
        assert_eq!(check_text(&c4, &key_t), "rc.chk.cover");
        let probs = rc_problems(
            &json!({ "items": [{ "el": { "id": "e1" }, "checks": [c1, c2, c3, c4] }], "labels": { "e1": "Beam 1" } }),
            None,
            &key_t,
        );
        assert_eq!(
            Value::Array(probs),
            json!([
                { "id": "rc:e1:c1", "code": "rc.spacing", "severity": "error",
                  "msg": { "key": "rc.chk.spacing", "vars": { "spacing": 120, "req": 150, "role": "main", "layer": "bottom", "exposure": "interior", "zone": "ends", "kind": "beam" } },
                  "text": "Beam 1: rc.chk.spacing (9.7.3)", "about": [{ "kind": "rc", "id": "e1", "label": "Beam 1" }],
                  "source": { "kind": "check", "name": "detailcraft.rebar" }, "clause": "9.7.3", "req": { "value": 150, "unit": "mm" }, "found": { "value": 120.04, "unit": "mm" } },
                { "id": "rc:e1:c2", "code": "rc.anchor-unknown", "severity": "note",
                  "msg": { "key": "rc.chk.anchor-unknown", "vars": { "why": "support missing" } },
                  "text": "Beam 1: rc.chk.anchor-unknown", "about": [{ "kind": "rc", "id": "e1", "label": "Beam 1" }],
                  "source": { "kind": "check", "name": "detailcraft.rebar" }, "clause": "" },
                { "id": "rc:e1:c4", "code": "rc.cover", "severity": "error",
                  "msg": { "key": "rc.chk.cover", "vars": { "n": 1, "role": "links:x", "layer": "top" } },
                  "text": "Beam 1: rc.chk.cover (20.5)", "about": [{ "kind": "rc", "id": "e1", "label": "Beam 1" }],
                  "source": { "kind": "check", "name": "detailcraft.rebar" }, "clause": "20.5" }
            ])
        );
    }
}

#[cfg(test)]
mod clean_tests {
    use super::*;
    use serde_json::{Value, json};

    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }

    /// numbers compare to 1e-9 (relative): a different maths library (macOS) gives the last digit of a sine or a root differently
    fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
                (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0),
                _ => x == y,
            },
            (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
            _ => a == b,
        }
    }
    macro_rules! assert_same {
        ($a:expr, $b:expr) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "left: {a}\n right: {b}");
        }};
        ($a:expr, $b:expr, $($m:tt)+) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "{}\n left: {a}\n right: {b}", format!($($m)+));
        }};
    }

    #[test]
    fn clean_rc_oracle() {
        // oracle: node on app/rc-detail.js cleanRc (i18n not loaded there: the warnings are keys; here the catalog words)
        let o: Value = serde_json::from_str(include_str!("../tests/data/clean_rc_oracle.json")).unwrap_or(Value::Null);
        let j = json!({
            "settings": { "code": "ec2", "fc": 35, "stock": 9000 },
            "meshTypes": [{ "name": "M1", "dL": 6, "dC": 6, "pL": 200, "pC": 200 }, { "name": "M1", "dL": 8 }, { "name": "M2", "dL": 2 }, { "name": "", "dL": 6 }],
            "elements": [
                { "kind": "beam", "name": "B1", "a": [0, 0, 3000], "b": [4000, 0, 3000], "w": 300, "h": 600, "phase": 2, "id": "e1" },
                { "kind": "footnote", "name": "X" },
                { "kind": "beam", "a": [0, 0, 0], "b": [100, 0, 0] },
                { "kind": "wall", "name": "W1", "a": [0, 0], "b": [5000, 0], "z0": 0, "z1": 3000, "phase": 0, "id": "w1" },
                { "kind": "beam", "name": "B1", "a": [0, 0, 3000], "b": [4000, 0, 3000], "w": 300, "h": 600, "phase": 1000, "id": "" }
            ],
            "loose": [
                { "id": "x1", "pts": [[0, 0, 0], [1000, 0, 0]], "db": 12.7, "rc": 50 },
                { "id": "x2", "pts": [[0, 0, 0]] },
                { "pts": [[0, 0, 0], [0, 800, 0]], "db": 19, "rc": 40, "bar": "#6", "host": { "guid": "G1", "cls": "IfcBeam", "name": "B9" } }
            ]
        });
        let got = clean_rc(&j);
        // the three warnings in the catalog's words
        let w = got["warnings"].clone();
        assert_eq!(
            w,
            json!([t("rc.err.kind", &[]), t("rc.err.short", &[("min", F::N(300.0))]), t("rc.warn.loose-dropped", &[("n", F::N(1.0))])])
        );
        let mut rest = got.clone();
        rest["warnings"] = o["rc"]["warnings"].clone();
        assert_same!(norm(&rest), norm(&o["rc"]));
        // the cleaned element and loose records keep their ids and phases: e1 phase 2, w1 phase 1 (0 → 1), r1 (empty id)
        let ids: Vec<Value> = got["elements"].as_array().into_iter().flatten().map(|e| e["id"].clone()).collect();
        assert_eq!(ids, vec![json!("e1"), json!("w1"), json!("r1")]);
        assert_eq!(got["loose"][0]["id"], json!("x1"));
        assert_eq!(got["loose"][0]["bar"], json!("#4"));
        assert!(clean_rc(&Value::Null).is_null());

        assert_same!(norm(&clean_rc(&json!({}))), norm(&o["empty"]));
        assert_same!(norm(&clean_rc(&json!({ "settings": {} }))), norm(&o["onlySettings"]));
    }
}

#[cfg(test)]
mod body_tests {
    use super::*;
    use serde_json::{Value, json};

    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }

    /// numbers compare to 1e-9 (relative): a different maths library (macOS) gives the last digit of a sine or a root differently
    fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
                (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0),
                _ => x == y,
            },
            (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
            _ => a == b,
        }
    }
    macro_rules! assert_same {
        ($a:expr, $b:expr) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "left: {a}\n right: {b}");
        }};
        ($a:expr, $b:expr, $($m:tt)+) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "{}\n left: {a}\n right: {b}", format!($($m)+));
        }};
    }

    #[test]
    fn body_of_and_rc_anchor_oracle() {
        // oracle: node on app/rc/elements.js bodyOf + app/rc-detail.js rcAnchor with this rc state
        let o: Value = serde_json::from_str(include_str!("../tests/data/body_anchor_oracle.json")).unwrap_or(Value::Null);
        let j = json!({
            "settings": {},
            "elements": [
                { "id": "e1", "kind": "beam", "name": "B1", "a": [0, 0, 3000], "b": [6000, 0, 3000], "w": 300, "h": 600 },
                { "id": "c1", "kind": "column", "x": 100, "y": 200, "z0": 0, "z1": 3000, "w": 400, "d": 450, "rot": 30 },
                { "id": "s1", "kind": "slab", "x": 1000, "y": 2000, "z": 3200, "L": 6000, "B": 4500, "t": 200, "rot": 15, "open": [{ "x": 500, "y": -300, "w": 900, "h": 900 }] },
                { "id": "w1", "kind": "wall", "a": [0, 0], "b": [8000, 0], "z0": 0, "z1": 3000, "t": 250, "open": [{ "at": 1000, "sill": 900, "w": 1200, "h": 1500 }] },
                { "id": "w2", "kind": "wall", "a": [500, 500], "b": [500, 6500], "z0": 100, "z1": 3100, "t": 200 }
            ],
            "loose": [
                { "id": "x1", "pts": [[0, 0, 0], [1000, 0, 0], [2000, 100, 0]], "db": 12.7, "rc": 50 },
                { "id": "x2", "pts": [[5, 5, 5], [100, 5, 5], [200, 5, 5], [300, 5, 5]], "db": 19, "rc": 40 }
            ]
        });
        let state = json!({ "rc": clean_rc(&j) });
        let mut bodies = serde_json::Map::new();
        for el in state["rc"]["elements"].as_array().into_iter().flatten() {
            let id = el["id"].as_str().unwrap_or("").to_string();
            bodies.insert(id, crate::rc::elements::body_of(el));
        }
        assert_same!(norm(&Value::Object(bodies)), norm(&o["bodies"]));
        let refs = [
            Some(json!({ "kind": "rcbar", "id": "x1" })),
            Some(json!({ "kind": "rcbar", "id": "x2" })),
            Some(json!({ "kind": "rcbar", "id": "nope" })),
            Some(json!({ "kind": "rc", "id": "e1" })),
            Some(json!({ "kind": "rc", "id": "c1" })),
            Some(json!({ "kind": "rc", "id": "s1" })),
            Some(json!({ "kind": "rc", "id": "w1" })),
            Some(json!({ "kind": "rc", "id": "w2" })),
            Some(json!({ "kind": "rc", "id": "nope" })),
            Some(json!({ "kind": "member", "id": "e1" })),
            Some(Value::Null),
        ];
        let anchors: Vec<Value> = refs.iter().map(|r| rc_anchor(&state, r.as_ref())).collect();
        // the last oracle entries: a null ref, a state without rc, and no ref at all
        let no_rc = json!({});
        let mut got = anchors;
        got.push(rc_anchor(&no_rc, Some(&json!({ "kind": "rc", "id": "e1" }))));
        got.push(rc_anchor(&state, None));
        assert_same!(norm(&Value::Array(got)), norm(&o["anchors"]));
    }
}

#[cfg(test)]
mod build_tests {
    use super::*;
    use serde_json::{Value, json};

    fn norm(v: &Value) -> Value {
        match v {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => json!(f as i64),
                _ => v.clone(),
            },
            Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
            _ => v.clone(),
        }
    }

    /// numbers compare to 1e-9 (relative): a different maths library (macOS) gives the last digit of a sine or a root differently
    fn same(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
                (Some(x), Some(y)) => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()).max(1.0),
                _ => x == y,
            },
            (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q)),
            (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, p)| y.get(k).is_some_and(|q| same(p, q))),
            _ => a == b,
        }
    }
    macro_rules! assert_same {
        ($a:expr, $b:expr) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "left: {a}\n right: {b}");
        }};
        ($a:expr, $b:expr, $($m:tt)+) => {{
            let (a, b) = (&$a, &$b);
            assert!(same(a, b), "{}\n left: {a}\n right: {b}", format!($($m)+));
        }};
    }

    #[test]
    fn rc_build_oracle() {
        // oracle: node on app/rc-detail.js cleanRc + rcBuild (t returns keys there; the test closure does the same) for a
        // column on a footing's starters, a beam, a slab with a mesh layer and edge bars, a wall, and one loose bar
        let o: Value = serde_json::from_str(include_str!("../tests/data/rc_build_oracle.json")).unwrap_or(Value::Null);
        let raw = o["raw"].clone();
        let rc = clean_rc(&raw);
        let state = json!({ "rc": rc, "footings": [{ "id": "f1", "x": 0, "y": 0, "top": 0, "L": 300, "B": 300, "rotation": 0, "starters": { "on": true, "bar": "#8", "projection": 600 } }] });
        let t = |k: &str, _v: Option<&Value>| -> String { k.to_string() };
        let rb = rc_build(&state, &t);
        assert_same!(norm(&rb["items"]), norm(&o["items"]));
        assert_same!(norm(&rb["loose"]), norm(&o["loose"]));
        assert_same!(norm(&rb["schedule"]), norm(&o["schedule"]));
        assert_same!(norm(&rb["mesh"]), norm(&o["mesh"]));
        assert_same!(norm(&rb["settings"]), norm(&o["settings"]));
        assert_same!(norm(&rb["labels"]), norm(&o["labels"]));
        // the by-id map holds the same items under their element ids
        let keys: Vec<&str> = rb["byId"].as_object().into_iter().flatten().map(|(k, _)| k.as_str()).collect();
        assert_eq!(json!(keys), o["byIdKeys"]);
        for it in rb["items"].as_array().into_iter().flatten() {
            let id = it["el"]["id"].as_str().unwrap_or("");
            assert_eq!(rb["byId"][id], *it);
        }
        // shapes of the built structure: 4 items (column 2 bar groups/10 checks, beam 3/11, slab 9/14, wall 15/19)
        let counts: Vec<String> = rb["items"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|i| {
                format!(
                    "{}:{}:{}",
                    i["el"]["id"].as_str().unwrap_or(""),
                    i["res"]["groups"].as_array().map_or(0, Vec::len),
                    i["checks"].as_array().map_or(0, Vec::len)
                )
            })
            .collect();
        assert_eq!(counts, vec!["c1:2:10", "b1:3:11", "s1:9:14", "w1:15:19"]);
        // the schedule has the loose bar's row last, a mesh sheet marked over the structure and one loose group
        let rows = rb["schedule"]["rows"].as_array().cloned().unwrap_or_default();
        assert_eq!(rows.len(), 23);
        assert_eq!(rows.last().map(|r| r["mark"].clone()), Some(json!("4X1")));
        assert_eq!(rb["mesh"]["laids"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(rb["loose"].as_array().map_or(0, Vec::len), 1);
        // a state without rc: settings default, no items, no loose bars, the schedule empty and the mesh empty
        let empty = rc_build(&json!({}), &t);
        assert_eq!(empty["items"].as_array().map_or(0, Vec::len), 0);
        assert_eq!(empty["loose"].as_array().map_or(0, Vec::len), 0);
        assert_eq!(empty["settings"]["code"], json!("aci"));
        assert_eq!(empty["labels"].as_array().map_or(0, Vec::len), 0);
    }
}
