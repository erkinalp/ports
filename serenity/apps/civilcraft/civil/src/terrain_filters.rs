//! terrain-filters.js — tags and filters for terrains (0.12 CV.6). A feature line has a free-text `tag`; a FILTER picks
//! feature lines by what they are (tag, name, elevations, the area they lie in) and by design objects (0.13 FX.778).

use crate::i18n::{F, t};
use crate::js::{arr, fin, is_integer, number, slice16, strip_controls, trim, truthy};
use crate::re;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

pub const FILTER_FORMAT: &str = "cadcraft-terrain-filters";
pub const MAX_FILTERS: usize = 200;

fn js_str(v: Option<&Value>, n: usize) -> String {
    match v {
        Some(Value::String(s)) => slice16(trim(&strip_controls(s, " ")), n),
        _ => String::new(),
    }
}

/// `num(v)`: null / undefined / '' → null, else Number(v) finite with |v| < 1e9.
fn num(v: Option<&Value>) -> Value {
    match v {
        None | Some(Value::Null) => Value::Null,
        Some(Value::String(s)) if s.is_empty() => Value::Null,
        Some(x) => {
            let n = number(Some(x));
            if n.is_finite() && n.abs() < 1e9 { crate::js::jnum(n) } else { Value::Null }
        }
    }
}

fn num_ok(v: Option<&Value>) -> Option<f64> {
    match v {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.is_empty() => None,
        Some(x) => {
            let n = number(Some(x));
            (n.is_finite() && n.abs() < 1e9).then_some(n)
        }
    }
}

fn obj_key_ok(s: &str) -> bool {
    crate::js::test(re!(r"^(pad|corridor|feature|group):[A-Za-z]{1,8}\d{1,16}$"), s)
}

/// `cleanMatch(m)`.
pub fn clean_match(m: Option<&Value>) -> Value {
    let o = match m {
        Some(v) if v.is_object() => v,
        _ => &Value::Null,
    };
    let mut area = Value::Null;
    if let Some(a) = o.get("area").filter(|a| a.is_object()) {
        if a.get("kind").and_then(Value::as_str) == Some("box") {
            let vals = [a.get("x0"), a.get("y0"), a.get("x1"), a.get("y1")];
            if vals.iter().all(|v| num_ok(*v).is_some()) {
                let mut xs = [number(a.get("x0")), number(a.get("x1"))];
                let mut ys = [number(a.get("y0")), number(a.get("y1"))];
                xs.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
                ys.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
                area = json!({ "kind": "box", "x0": xs.first().copied().unwrap_or(0.0), "y0": ys.first().copied().unwrap_or(0.0),
                    "x1": xs.get(1).copied().unwrap_or(0.0), "y1": ys.get(1).copied().unwrap_or(0.0) });
            }
        } else if a.get("kind").and_then(Value::as_str) == Some("line") {
            let id = crate::js::string_of(a.get("id"));
            if crate::js::test(re!(r"^f\d{1,16}$"), &id) {
                area = json!({ "kind": "line", "id": id });
            }
        }
    }
    let mut object = Value::Null;
    if let Some(ob) = o.get("object").filter(|o| o.is_object()) {
        let kind = ob.get("kind").and_then(Value::as_str).filter(|k| ["pad", "corridor", "feature", "group"].contains(k)).unwrap_or("");
        let name = js_str(ob.get("name"), 120);
        let id_s = crate::js::string_of(ob.get("id"));
        let id = if crate::js::test(re!(r"^[A-Za-z]{1,8}\d{1,16}$"), &id_s) { Some(id_s) } else { None };
        let mut ids: Vec<String> = Vec::new();
        for x in arr(ob.get("ids")).iter().take(10_000) {
            let s = crate::js::string_of(Some(x));
            if obj_key_ok(&s) && !ids.contains(&s) {
                ids.push(s);
                if ids.len() >= 200 {
                    break;
                }
            }
        }
        if !kind.is_empty() || !name.is_empty() || id.is_some() || !ids.is_empty() {
            let mut m = Map::new();
            m.insert("kind".into(), Value::String(kind.into()));
            m.insert("name".into(), Value::String(name));
            m.insert("exact".into(), Value::Bool(ob.get("exact") == Some(&Value::Bool(true))));
            m.insert("id".into(), id.map_or(Value::Null, Value::String));
            if !ids.is_empty() {
                m.insert("ids".into(), Value::Array(ids.into_iter().map(Value::String).collect()));
            }
            object = Value::Object(m);
        }
    }
    let mut out = Map::new();
    out.insert("object".into(), object);
    out.insert("tag".into(), Value::String(js_str(o.get("tag"), 120)));
    out.insert("tagExact".into(), Value::Bool(o.get("tagExact") == Some(&Value::Bool(true))));
    out.insert("text".into(), Value::String(js_str(o.get("text"), 120)));
    out.insert("textExact".into(), Value::Bool(o.get("textExact") == Some(&Value::Bool(true))));
    out.insert("zMin".into(), num(o.get("zMin")));
    out.insert("zMax".into(), num(o.get("zMax")));
    out.insert("area".into(), area);
    Value::Object(out)
}

/// `cleanFilter(o)` → filter | null.
pub fn clean_filter(o: Option<&Value>) -> Option<Value> {
    let o = o.filter(|o| o.is_object())?;
    let id_s = crate::js::string_of(o.get("id"));
    let id = if crate::js::test(re!(r"^tf\d{1,16}$"), &id_s) { Some(Value::String(id_s)) } else { None };
    let name = js_str(o.get("name"), 120);
    Some(json!({
        "id": id.unwrap_or(Value::Null),
        "name": if name.is_empty() { "Filter".to_string() } else { name },
        "match": clean_match(o.get("match")),
    }))
}

/// `hasLineConditions(m)`.
pub fn has_line_conditions(m: &Value) -> bool {
    let s_nonempty = |k: &str| m.get(k).and_then(Value::as_str).is_some_and(|s| !s.is_empty());
    s_nonempty("tag") || s_nonempty("text") || fin(m.get("zMin")).is_some() || fin(m.get("zMax")).is_some() || truthy(m.get("area"))
}

/// `hasConditions(m)`.
pub fn has_conditions(m: &Value) -> bool {
    has_line_conditions(m) || truthy(m.get("object"))
}

fn text_ok(pat: &str, val: &str, exact: bool) -> bool {
    let p = crate::js::lower(pat);
    let v = crate::js::lower(val);
    if exact { v == p } else { v.contains(&p) }
}

fn feature_pts(f: &Value) -> Vec<(f64, f64, f64)> {
    arr(f.get("pts")).iter().map(|p| (crate::js::numf(p.get("x")), crate::js::numf(p.get("y")), crate::js::numf(p.get("z")))).collect()
}

/// `matchLine(m, f, byId)`.
pub fn match_line(m: &Value, f: &Value, by_id: &HashMap<String, Value>) -> bool {
    if !has_line_conditions(m) || !f.is_object() || arr(f.get("pts")).is_empty() || truthy(f.get("construction")) {
        return false;
    }
    if let Some(tag) = m.get("tag").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        let val = f.get("tag").and_then(Value::as_str).unwrap_or("");
        if !text_ok(tag, val, m.get("tagExact") == Some(&Value::Bool(true))) {
            return false;
        }
    }
    if let Some(txt) = m.get("text").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        let val = f.get("name").and_then(Value::as_str).unwrap_or("");
        if !text_ok(txt, val, m.get("textExact") == Some(&Value::Bool(true))) {
            return false;
        }
    }
    let pts = feature_pts(f);
    if let Some(z) = fin(m.get("zMin"))
        && pts.iter().any(|p| !(p.2 >= z - 1e-9))
    {
        return false;
    }
    if let Some(z) = fin(m.get("zMax"))
        && pts.iter().any(|p| !(p.2 <= z + 1e-9))
    {
        return false;
    }
    if let Some(area) = m.get("area").filter(|a| truthy(Some(a))) {
        if area.get("kind").and_then(Value::as_str) == Some("box") {
            let (x0, y0, x1, y1) = (
                fin(area.get("x0")).unwrap_or(f64::NAN),
                fin(area.get("y0")).unwrap_or(f64::NAN),
                fin(area.get("x1")).unwrap_or(f64::NAN),
                fin(area.get("y1")).unwrap_or(f64::NAN),
            );
            if pts.iter().any(|p| p.0 < x0 || p.0 > x1 || p.1 < y0 || p.1 > y1) {
                return false;
            }
        } else {
            let id = area.get("id").and_then(Value::as_str).unwrap_or("");
            let Some(r) = by_id.get(id) else { return false };
            if r.get("closed") != Some(&Value::Bool(true))
                || arr(r.get("pts")).len() < 3
                || r.get("id").and_then(Value::as_str) == f.get("id").and_then(Value::as_str)
            {
                return false;
            }
            let poly: Vec<crate::geo::P2> =
                arr(r.get("pts")).iter().filter_map(|p| Some(crate::geo::P2 { x: fin(p.get("x"))?, y: fin(p.get("y"))? })).collect();
            if pts.iter().any(|p| !crate::massing::in_poly(p.0, p.1, &poly)) {
                return false;
            }
        }
    }
    true
}

/// `matchingIds(m, features)` → feature line ids in drawing order.
pub fn matching_ids(m: &Value, features: &[Value]) -> Vec<String> {
    if !has_line_conditions(m) {
        return Vec::new();
    }
    let by_id: HashMap<String, Value> =
        features.iter().filter_map(|f| f.get("id").and_then(Value::as_str).map(|id| (id.to_string(), f.clone()))).collect();
    features.iter().filter(|f| match_line(m, f, &by_id)).filter_map(|f| f.get("id").and_then(Value::as_str).map(str::to_string)).collect()
}

/// `matchingObjects(m, objects)`: design objects a filter picks.
pub fn matching_objects(m: &Value, objects: &[Value]) -> Vec<Value> {
    let Some(o) = m.get("object").filter(|o| o.is_object()) else { return Vec::new() };
    let want = crate::js::lower(o.get("name").and_then(Value::as_str).unwrap_or(""));
    let ticked: HashSet<String> = arr(o.get("ids")).iter().filter_map(Value::as_str).map(str::to_string).collect();
    let by_name = truthy(o.get("kind")) || truthy(o.get("name")) || truthy(o.get("id"));
    objects
        .iter()
        .filter(|x| {
            let kind = x.get("kind").and_then(Value::as_str).unwrap_or("");
            let id = x.get("id").and_then(Value::as_str).unwrap_or("");
            if ticked.contains(&format!("{kind}:{id}")) {
                return true;
            }
            if !by_name {
                return false;
            }
            if let Some(k) = o.get("kind").and_then(Value::as_str).filter(|k| !k.is_empty())
                && k != kind
            {
                return false;
            }
            if let Some(oid) = o.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                return oid == id;
            }
            if want.is_empty() {
                return true;
            }
            let n = crate::js::lower(x.get("name").and_then(Value::as_str).unwrap_or(""));
            if o.get("exact") == Some(&Value::Bool(true)) { n == want } else { n.contains(&want) }
        })
        .cloned()
        .collect()
}

fn held(tn: &Value) -> HashSet<String> {
    let mut h: HashSet<String> = HashSet::new();
    for x in arr(tn.get("features")) {
        if let Some(s) = x.as_str() {
            h.insert(s.to_string());
        }
    }
    for x in arr(tn.get("holes")) {
        if let Some(s) = x.as_str() {
            h.insert(s.to_string());
        }
    }
    if let Some(b) = tn.get("boundary").filter(|b| truthy(Some(b))).and_then(Value::as_str) {
        h.insert(b.to_string());
    }
    h
}

/// `newMembers(tn, ids)`: ids the terrain does not hold yet.
pub fn new_members(tn: &Value, ids: &[String]) -> Vec<String> {
    let h = held(tn);
    ids.iter().filter(|id| !h.contains(*id)).cloned().collect()
}

/// `describeMatch(m, t, fmt, objects)` → words for a list row.
pub fn describe_match(m: &Value, fmt: &dyn Fn(f64) -> String, objects: Option<&[Value]>) -> String {
    let mut out: Vec<String> = Vec::new();
    if let Some(tag) = m.get("tag").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        let key = if m.get("tagExact") == Some(&Value::Bool(true)) { "tf.d.tag.is" } else { "tf.d.tag" };
        out.push(t(key, &[("v", F::from(tag))]));
    }
    if let Some(txt) = m.get("text").and_then(Value::as_str).filter(|s| !s.is_empty()) {
        let key = if m.get("textExact") == Some(&Value::Bool(true)) { "tf.d.name.is" } else { "tf.d.name" };
        out.push(t(key, &[("v", F::from(txt))]));
    }
    let zmin = fin(m.get("zMin"));
    let zmax = fin(m.get("zMax"));
    match (zmin, zmax) {
        (Some(a), Some(b)) => out.push(t("tf.d.z.both", &[("a", F::from(fmt(a))), ("b", F::from(fmt(b)))])),
        (Some(a), None) => out.push(t("tf.d.z.min", &[("a", F::from(fmt(a)))])),
        (None, Some(b)) => out.push(t("tf.d.z.max", &[("b", F::from(fmt(b)))])),
        _ => {}
    }
    if let Some(o) = m.get("object").filter(|o| o.is_object()) {
        let ids = arr(o.get("ids"));
        if !ids.is_empty() {
            let names: Vec<String> = ids
                .iter()
                .filter_map(Value::as_str)
                .filter_map(|k| {
                    objects.unwrap_or(&[]).iter().find(|x| {
                        format!(
                            "{}:{}",
                            x.get("kind").and_then(Value::as_str).unwrap_or(""),
                            x.get("id").and_then(Value::as_str).unwrap_or("")
                        ) == k
                    })
                })
                .filter_map(|x| x.get("name").and_then(Value::as_str).map(str::to_string))
                .collect();
            let shown = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
            let v = if names.len() > 3 { format!("{shown} +{}", names.len() - 3) } else { shown };
            out.push(t("tf.d.objs", &[("n", F::from(ids.len())), ("count", F::from(ids.len())), ("v", F::from(v))]));
        }
        if truthy(o.get("kind")) || truthy(o.get("name")) || truthy(o.get("id")) {
            let kind = o.get("kind").and_then(Value::as_str).unwrap_or("");
            let kind_word = if kind.is_empty() { t("tf.obj.kind.any", &[]) } else { t(&format!("tf.obj.kind.{kind}"), &[]) };
            let key = if o.get("exact") == Some(&Value::Bool(true)) || truthy(o.get("id")) { "tf.d.obj.is" } else { "tf.d.obj" };
            let v = o.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or("*");
            out.push(t(key, &[("v", F::from(v)), ("kind", F::from(kind_word))]));
        }
    }
    if let Some(area) = m.get("area").filter(|a| truthy(Some(a))) {
        if area.get("kind").and_then(Value::as_str) == Some("box") {
            out.push(t(
                "tf.d.box",
                &[
                    ("x0", F::from(fmt(fin(area.get("x0")).unwrap_or(f64::NAN)))),
                    ("y0", F::from(fmt(fin(area.get("y0")).unwrap_or(f64::NAN)))),
                    ("x1", F::from(fmt(fin(area.get("x1")).unwrap_or(f64::NAN)))),
                    ("y1", F::from(fmt(fin(area.get("y1")).unwrap_or(f64::NAN)))),
                ],
            ));
        } else {
            let id = area.get("id").and_then(Value::as_str).unwrap_or("");
            out.push(t("tf.d.line", &[("id", F::from(id))]));
        }
    }
    if out.is_empty() { t("tf.d.none", &[]) } else { out.join(" · ") }
}

fn tn_index(state: &Value, id: &str) -> Option<usize> {
    arr(state.get("terrains")).iter().position(|x| x.get("id").and_then(Value::as_str) == Some(id))
}

fn tn_mut<'a>(state: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    state
        .get_mut("terrains")
        .and_then(Value::as_array_mut)
        .and_then(|a| a.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(id)))
}

fn feat_use_off(state: &mut Value, id: &str) {
    if let Some(f) = state
        .get_mut("features")
        .and_then(Value::as_array_mut)
        .and_then(|a| a.iter_mut().find(|f| f.get("id").and_then(Value::as_str) == Some(id)))
        && f.get("use").and_then(Value::as_str) == Some("eg")
        && let Some(o) = f.as_object_mut()
    {
        o.insert("use".into(), Value::String("off".into()));
    }
}

#[allow(clippy::too_many_arguments)]
fn run(state: &mut Value, tn_id: &str, filter_ids: &[String], remember: bool, objects: &[Value]) -> Value {
    if tn_index(state, tn_id).is_none() {
        return json!({ "ok": false, "added": [], "matched": 0, "perFilter": [] });
    }
    let all: HashMap<String, Value> = arr(state.get("terrainFilters"))
        .iter()
        .filter_map(|f| f.get("id").and_then(Value::as_str).map(|id| (id.to_string(), f.clone())))
        .collect();
    let feats: Vec<Value> = arr(state.get("features")).to_vec();
    let by_id: HashMap<String, Value> =
        feats.iter().filter_map(|f| f.get("id").and_then(Value::as_str).map(|id| (id.to_string(), f.clone()))).collect();
    let tn0 =
        arr(state.get("terrains")).iter().find(|x| x.get("id").and_then(Value::as_str) == Some(tn_id)).cloned().unwrap_or(Value::Null);
    let mut have = held(&tn0);
    let mut added: Vec<String> = Vec::new();
    let mut added_objects: Vec<Value> = Vec::new();
    let mut per_filter: Vec<Value> = Vec::new();
    let mut matched_set: HashSet<String> = HashSet::new();
    let mut have_obj: HashSet<String> = arr(tn0.get("objects"))
        .iter()
        .map(|o| format!("{}:{}", o.get("kind").and_then(Value::as_str).unwrap_or(""), o.get("id").and_then(Value::as_str).unwrap_or("")))
        .collect();
    for id in filter_ids {
        let Some(flt) = all.get(id) else { continue };
        let m = flt.get("match").cloned().unwrap_or(Value::Null);
        let ids = matching_ids(&m, &feats);
        let mut total_ids = ids.len();
        let mut n = 0usize;
        for lid in ids {
            matched_set.insert(lid.clone());
            if have.contains(&lid) {
                continue;
            }
            have.insert(lid.clone());
            if let Some(tn) = tn_mut(state, tn_id) {
                if !tn.get("features").is_some_and(Value::is_array)
                    && let Some(o) = tn.as_object_mut()
                {
                    o.insert("features".into(), Value::Array(Vec::new()));
                }
                if let Some(a) = tn.get_mut("features").and_then(Value::as_array_mut) {
                    a.push(Value::String(lid.clone()));
                }
            }
            added.push(lid.clone());
            n += 1;
            if by_id.get(&lid).is_some_and(|f| f.get("use").and_then(Value::as_str) == Some("eg")) {
                feat_use_off(state, &lid);
            }
        }
        for o in matching_objects(&m, objects) {
            let key =
                format!("{}:{}", o.get("kind").and_then(Value::as_str).unwrap_or(""), o.get("id").and_then(Value::as_str).unwrap_or(""));
            matched_set.insert(key.clone());
            total_ids += 1;
            if have_obj.contains(&key) {
                continue;
            }
            have_obj.insert(key);
            if let Some(tn) = tn_mut(state, tn_id) {
                if !tn.get("objects").is_some_and(Value::is_array)
                    && let Some(o2) = tn.as_object_mut()
                {
                    o2.insert("objects".into(), Value::Array(Vec::new()));
                }
                if let Some(a) = tn.get_mut("objects").and_then(Value::as_array_mut) {
                    a.push(
                        json!({ "kind": o.get("kind").cloned().unwrap_or(Value::Null), "id": o.get("id").cloned().unwrap_or(Value::Null) }),
                    );
                }
            }
            added_objects.push(o);
            n += 1;
        }
        per_filter.push(json!({ "id": id, "matched": total_ids, "added": n }));
        if remember && let Some(tn) = tn_mut(state, tn_id) {
            if !tn.get("filters").is_some_and(Value::is_array)
                && let Some(o) = tn.as_object_mut()
            {
                o.insert("filters".into(), Value::Array(Vec::new()));
            }
            if let Some(a) = tn.get_mut("filters").and_then(Value::as_array_mut)
                && !a.iter().any(|x| x.as_str() == Some(id.as_str()))
            {
                a.push(Value::String(id.clone()));
            }
        }
    }
    let mut all_added: Vec<Value> = added.into_iter().map(Value::String).collect();
    for o in &added_objects {
        all_added.push(Value::String(format!(
            "{}:{}",
            o.get("kind").and_then(Value::as_str).unwrap_or(""),
            o.get("id").and_then(Value::as_str).unwrap_or("")
        )));
    }
    json!({ "ok": true, "added": all_added, "addedObjects": added_objects, "matched": matched_set.len(), "perFilter": per_filter })
}

/// `addByFilters(state, tnId, filterIds, objects)`.
pub fn add_by_filters(state: &mut Value, tn_id: &str, filter_ids: &[String], objects: &[Value]) -> Value {
    let mut unique: Vec<String> = Vec::new();
    for id in filter_ids {
        if !unique.contains(id) {
            unique.push(id.clone());
        }
    }
    run(state, tn_id, &unique, true, objects)
}

/// `updateTerrain(state, tnId, objects)`.
pub fn update_terrain(state: &mut Value, tn_id: &str, objects: &[Value]) -> Value {
    let filters: Vec<String> = arr(state.get("terrains"))
        .iter()
        .find(|x| x.get("id").and_then(Value::as_str) == Some(tn_id))
        .map(|tn| arr(tn.get("filters")).iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    run(state, tn_id, &filters, false, objects)
}

/// `exportFilters(filters)` → text.
pub fn export_filters(filters: &[Value]) -> String {
    let list: Vec<Value> = filters
        .iter()
        .map(|f| json!({ "name": f.get("name").cloned().unwrap_or(Value::Null), "match": f.get("match").cloned().unwrap_or(Value::Null) }))
        .collect();
    let v = json!({ "format": FILTER_FORMAT, "version": 1, "filters": list });
    // JS JSON.stringify(..., null, 1): one-space indentation
    let compact = serde_json::to_string_pretty(&v).unwrap_or_else(|_| "{}".into());
    indent_one(&compact)
}

fn indent_one(s: &str) -> String {
    let lines: Vec<String> = s
        .lines()
        .map(|l| {
            let spaces = l.len() - l.trim_start_matches(' ').len();
            let half = spaces / 2;
            format!("{}{}", " ".repeat(half), l.trim_start_matches(' '))
        })
        .collect();
    lines.join("\n")
}

/// `importFilters(text, existing)` → `{ filters, notes }`. `existing` is the list of names (lower-cased inside).
pub fn import_filters(text: &str, existing: &[String]) -> Value {
    let notes: Vec<Value> = Vec::new();
    let mut notes = notes;
    let parsed: Result<Value, _> = serde_json::from_str(text);
    let o = match parsed {
        Err(_) => return json!({ "filters": [], "notes": ["not-json"] }),
        Ok(v) => v,
    };
    let list: Option<Vec<Value>> = if o.is_array() {
        o.as_array().cloned()
    } else if o.get("format").and_then(Value::as_str) == Some(FILTER_FORMAT) {
        o.get("filters").and_then(Value::as_array).cloned()
    } else {
        None
    };
    let Some(list) = list else { return json!({ "filters": [], "notes": ["not-filters"] }) };
    let mut names: HashSet<String> = existing.iter().map(|s| crate::js::lower(s)).collect();
    let mut out: Vec<Value> = Vec::new();
    for raw in list.iter().take(MAX_FILTERS) {
        let Some(mut c) = clean_filter(Some(raw)) else {
            notes.push(Value::String("skipped".into()));
            continue;
        };
        if c.get("match").is_some_and(|m| truthy(m.get("object")))
            && let Some(m) = c.get_mut("match").and_then(Value::as_object_mut)
            && let Some(ob) = m.get_mut("object").and_then(Value::as_object_mut)
        {
            ob.insert("id".into(), Value::Null);
            ob.shift_remove("ids");
            let empty = !truthy(ob.get("kind")) && !truthy(ob.get("name"));
            if empty {
                m.insert("object".into(), Value::Null);
            }
        }
        if c.get("match").and_then(|m| m.get("area")).and_then(|a| a.get("kind")).and_then(Value::as_str) == Some("line") {
            if let Some(m) = c.get_mut("match").and_then(Value::as_object_mut) {
                m.insert("area".into(), Value::Null);
            }
            notes.push(Value::String("area-line-dropped".into()));
        }
        let match_ok = c.get("match").is_some_and(has_conditions);
        if !match_ok {
            notes.push(Value::String("skipped".into()));
            continue;
        }
        let base = c.get("name").and_then(Value::as_str).unwrap_or("Filter").to_string();
        let mut name = base.clone();
        let mut k = 2usize;
        while names.contains(&crate::js::lower(&name)) {
            name = format!("{base} {k}");
            k += 1;
        }
        names.insert(crate::js::lower(&name));
        if let Some(o) = c.as_object_mut() {
            o.insert("id".into(), Value::Null);
            o.insert("name".into(), Value::String(name));
        }
        out.push(json!({ "id": Value::Null, "name": c.get("name").cloned().unwrap_or(Value::Null), "match": c.get("match").cloned().unwrap_or(Value::Null) }));
    }
    json!({ "filters": out, "notes": notes })
}

#[allow(dead_code)]
fn _is_integer_used(x: f64) -> bool {
    is_integer(x)
}
