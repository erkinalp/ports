//! ids/check.js (cc-ids): checks an IFC model against an IDS (IDS 1.0 semantics; facetMatch, candidates, checkIds) —
//! entity (class + predefined type, IFC2X3 type-derived class), attribute (prohibited/optional/required, present/empty),
//! classification (system/value, own over type), material (set names), partOf chain, property (psets merged, types,
//! units to SI, bounded/list/table rules), and the specification result shape with failures, `more`, `spec.none`,
//! `spec.prohibited`, cardinality and versionMismatch.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::needless_range_loop,
    clippy::collapsible_if,
    clippy::cast_possible_truncation
)]

use crate::ids_access::{IfcSource, Model, Prop};
use crate::ids_ids::facet_text;
use crate::ids_values::{match_name, match_value, restriction_has_bounds, value_text};
use serde_json::{Map, Value, json};

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}
fn ok() -> Value {
    json!({ "ok": true })
}
fn bad(code: &str, found: Vec<Value>) -> Value {
    json!({ "ok": false, "code": code, "found": found })
}
fn kind_of(v: &Value) -> &str {
    v.get("kind").and_then(Value::as_str).unwrap_or("")
}
fn is_numeric(v: &Value) -> bool {
    matches!(kind_of(v), "real" | "integer")
}
fn gs(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn gstrs(v: &Value, k: &str) -> Vec<String> {
    v.get(k).and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(ToString::to_string).collect()
}

fn entity_match(m: &Model<'_>, id: i64, f: &Value) -> Value {
    let Some(ty) = m.type_of(id) else { return bad("entity", vec![]) };
    let mut name_ok = match_name(f.get("name"), Some(&ty));
    let mut shown = ty.clone();
    if !name_ok && m.schema_name == "IFC2X3" {
        if let Some(d) = m.occurrence_class_from_type(id) {
            if d != ty && match_name(f.get("name"), Some(&d)) {
                name_ok = true;
                shown = d;
            }
        }
    }
    if !name_ok {
        return bad("entity", vec![json!(ty)]);
    }
    if !truthy(f.get("predefinedType")) {
        return ok();
    }
    let p = m.predefined(id);
    if p.is_null() {
        return bad("predefined", vec![json!(shown)]);
    }
    let value = gs(&p, "value");
    let user = p.get("user").and_then(Value::as_str).unwrap_or("").to_string();
    let mut cands: Vec<String> = vec![value.clone()];
    if value == "USERDEFINED" && !user.is_empty() {
        cands.push(user.clone());
    }
    if cands.iter().any(|c| match_name(f.get("predefinedType"), Some(c))) {
        return ok();
    }
    let label = if user.is_empty() { value } else { user };
    bad("predefined", vec![json!(format!("{shown} [{label}]"))])
}

fn attribute_match(m: &Model<'_>, id: i64, f: &Value) -> Value {
    let names: Vec<String> = m.attr_names(id).into_iter().filter(|n| match_name(f.get("name"), Some(n))).collect();
    let card = gs(f, "cardinality");
    if names.is_empty() {
        if card == "prohibited" || card == "optional" {
            return ok();
        }
        return bad("invalid", vec![]);
    }
    let vals: Vec<Option<Value>> = names.iter().map(|n| m.attr_value(id, n)).collect();
    let set: Vec<&Value> = vals.iter().filter_map(|v| v.as_ref()).filter(|v| !v.is_null()).collect();
    let present: Vec<&Value> = vals.iter().filter_map(|v| v.as_ref()).filter(|v| Model::present(v)).collect();
    let found: Vec<Value> = set.iter().map(|v| json!(value_text(v))).collect();
    let hit = |v: &Value| Model::present(v) && (!truthy(f.get("value")) || match_value(f.get("value"), v));
    match card.as_str() {
        "prohibited" => {
            if !truthy(f.get("value")) {
                if set.iter().any(|v| kind_of(v) != "derived") {
                    return bad("prohibited", found);
                }
                ok()
            } else if present.iter().any(|v| hit(v)) {
                bad("prohibited", found)
            } else {
                ok()
            }
        }
        "optional" => {
            if set.is_empty() {
                return ok();
            }
            if set.iter().any(|v| hit(v)) { ok() } else { bad(if present.is_empty() { "novalue" } else { "value" }, found) }
        }
        _ => {
            if present.is_empty() {
                return bad("novalue", found);
            }
            if present.iter().any(|v| hit(v)) { ok() } else { bad("value", found) }
        }
    }
}

fn classification_match(m: &Model<'_>, id: i64, f: &Value) -> Value {
    let refs = m.classifications(id);
    let hit = |r: &Value| -> bool {
        let sys_ok = !truthy(f.get("system")) || match_name(f.get("system"), r.get("system").and_then(Value::as_str));
        let val_ok = !truthy(f.get("value"))
            || r.get("values").and_then(Value::as_array).into_iter().flatten().any(|v| match_name(f.get("value"), v.as_str()));
        sys_ok && val_ok
    };
    let found: Vec<Value> = refs
        .iter()
        .map(|r| {
            let mut parts: Vec<String> = Vec::new();
            parts.push(r.get("system").and_then(Value::as_str).unwrap_or("?").to_string());
            if let Some(v) = r.get("values").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_str) {
                parts.push(v.to_string());
            }
            json!(parts.join(" "))
        })
        .collect();
    let card = gs(f, "cardinality");
    if card == "prohibited" {
        return if refs.iter().any(hit) { bad("prohibited", found) } else { ok() };
    }
    if refs.is_empty() {
        return if card == "optional" { ok() } else { bad("novalue", found) };
    }
    if refs.iter().any(hit) { ok() } else { bad("value", found) }
}

fn material_match(m: &Model<'_>, id: i64, f: &Value) -> Value {
    let mat = m.materials(id);
    let has = mat.get("has").and_then(Value::as_bool).unwrap_or(false);
    let names: Vec<Value> = mat.get("names").and_then(Value::as_array).cloned().unwrap_or_default();
    let hit = || -> bool {
        if !truthy(f.get("value")) { has } else { names.iter().filter_map(Value::as_str).any(|n| match_name(f.get("value"), Some(n))) }
    };
    let card = gs(f, "cardinality");
    if card == "prohibited" {
        return if hit() { bad("prohibited", names) } else { ok() };
    }
    if !has {
        return if card == "optional" { ok() } else { bad("novalue", vec![]) };
    }
    if hit() { ok() } else { bad("value", names) }
}

fn part_of_match(m: &Model<'_>, id: i64, f: &Value) -> Value {
    let relation = gs(f, "relation");
    let mut seen = vec![id];
    let mut chain: Vec<Value> = Vec::new();
    let mut x = m.parent(id, &relation);
    let mut matched = false;
    while let Some(cur) = x {
        if seen.contains(&cur) || seen.len() >= 256 {
            break;
        }
        seen.push(cur);
        chain.push(match m.type_of(cur) {
            Some(t) => json!(t),
            None => Value::Null,
        });
        let ent_ok = match f.get("entity").filter(|v| truthy(Some(v))) {
            Some(e) => entity_match(m, cur, e).get("ok").and_then(Value::as_bool).unwrap_or(false),
            None => true,
        };
        if ent_ok {
            matched = true;
            break;
        }
        x = m.parent(cur, &relation);
    }
    let card = gs(f, "cardinality");
    if card == "prohibited" {
        return if matched { bad("prohibited", chain) } else { ok() };
    }
    if chain.is_empty() {
        return if card == "optional" { ok() } else { bad("novalue", vec![]) };
    }
    if matched { ok() } else { bad("entity", chain) }
}

/// One property value at its SI size (for numeric kinds); other values unchanged.
fn si(m: &Model<'_>, v: &Value, prop_unit: Option<i64>) -> Value {
    if !is_numeric(v) {
        return v.clone();
    }
    let unit = v.get("unitRef").and_then(Value::as_i64).or(prop_unit);
    let x = v.get("v").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let ty = v.get("type").and_then(Value::as_str);
    let y = m.to_si(x, ty, unit);
    let mut o = v.as_object().cloned().unwrap_or_default();
    if y.is_finite() {
        let num = if y.fract() == 0.0 && y.abs() < 1e15 { json!(y as i64) } else { json!(y) };
        o.insert("v".into(), num);
    } else {
        o.insert("v".into(), Value::Null);
    }
    Value::Object(o)
}

/// One property against the facet's dataType and value.
fn property_check(m: &Model<'_>, p: &Prop, f: &Value) -> Value {
    if matches!(p.kind.as_str(), "complex" | "reference" | "other") {
        return bad("unsupported", vec![json!(p.kind)]);
    }
    let mut vals: Vec<Value> = p.values.iter().filter(|v| Model::present(v)).cloned().collect();
    if vals.is_empty() {
        return bad("novalue", vec![]);
    }
    let dt = gs(f, "dataType");
    if !dt.is_empty() {
        let want = dt.to_uppercase();
        let typed: Vec<Value> = vals.iter().filter(|v| v.get("type").and_then(Value::as_str).unwrap_or("") == want).cloned().collect();
        if typed.is_empty() {
            let mut found: Vec<String> = Vec::new();
            for v in &vals {
                let s = v
                    .get("type")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| kind_of(v).to_string());
                if !found.contains(&s) {
                    found.push(s);
                }
            }
            return bad("datatype", found.into_iter().map(|s| json!(s)).collect());
        }
        vals = typed;
    }
    if !truthy(f.get("value")) {
        return ok();
    }
    let conv: Vec<Value> = vals.iter().map(|v| si(m, v, p.unit_ref)).collect();
    let fv = f.get("value").unwrap_or(&Value::Null);
    let is_ok: bool;
    if p.kind == "bounded" && restriction_has_bounds(f.get("value")) {
        let bounds = p.bounds.as_ref().and_then(|b| b.as_object());
        let up = si(m, bounds.and_then(|b| b.get("upper")).unwrap_or(&Value::Null), p.unit_ref);
        let lo = si(m, bounds.and_then(|b| b.get("lower")).unwrap_or(&Value::Null), p.unit_ref);
        is_ok = Model::present(&up) && Model::present(&lo) && match_value(Some(fv), &up) && match_value(Some(fv), &lo);
    } else if matches!(p.kind.as_str(), "list" | "table" | "enumerated") && restriction_has_bounds(f.get("value")) {
        is_ok = conv.iter().all(|v| match_value(Some(fv), v));
    } else {
        is_ok = conv.iter().any(|v| match_value(Some(fv), v));
    }
    if is_ok {
        ok()
    } else {
        let found: Vec<Value> = conv.iter().map(|v| json!(value_text(v))).collect();
        bad("value", found)
    }
}

fn property_match(m: &Model<'_>, id: i64, f: &Value) -> Value {
    let psets = m.psets(id);
    let sets: Vec<&crate::ids_access::Pset> =
        psets.iter().filter(|(name, _)| match_name(f.get("propertySet"), Some(name))).map(|(_, p)| p).collect();
    let mut props: Vec<Vec<&Prop>> = Vec::new();
    for s in &sets {
        let list: Vec<&Prop> = s.props.iter().filter(|(_, p)| match_name(f.get("baseName"), Some(&p.name))).map(|(_, p)| p).collect();
        props.push(list);
    }
    let all: Vec<&Prop> = props.iter().flatten().copied().collect();
    let card = gs(f, "cardinality");
    if card == "prohibited" {
        if !truthy(f.get("value")) && !truthy(f.get("dataType")) {
            return if all.is_empty() { ok() } else { bad("prohibited", all.iter().map(|p| json!(p.name)).collect()) };
        }
        if all.iter().any(|p| property_check(m, p, f).get("ok").and_then(Value::as_bool).unwrap_or(false)) {
            return bad("prohibited", all.iter().map(|p| json!(p.name)).collect());
        }
        return ok();
    }
    if card == "optional" {
        for p in &all {
            if !p.values.iter().any(|v| !v.is_null()) && !matches!(p.kind.as_str(), "complex" | "reference") {
                continue;
            }
            let r = property_check(m, p, f);
            if r.get("ok").and_then(Value::as_bool) != Some(true) {
                return r;
            }
        }
        return ok();
    }
    if sets.is_empty() {
        return bad("novalue", vec![]);
    }
    for list in &props {
        if list.is_empty() {
            return bad("novalue", vec![]);
        }
    }
    for p in &all {
        let r = property_check(m, p, f);
        if r.get("ok").and_then(Value::as_bool) != Some(true) {
            return r;
        }
    }
    ok()
}

/// `facetMatch(model, id, facet)`: one facet on one object.
pub fn facet_match(m: &Model<'_>, id: i64, f: &Value) -> Value {
    match f.get("kind").and_then(Value::as_str).unwrap_or("") {
        "entity" => entity_match(m, id, f),
        "attribute" => attribute_match(m, id, f),
        "classification" => classification_match(m, id, f),
        "material" => material_match(m, id, f),
        "partOf" => part_of_match(m, id, f),
        "property" => property_match(m, id, f),
        _ => bad("invalid", vec![]),
    }
}

fn as_applicability(f: &Value) -> Value {
    if gs(f, "cardinality") == "required" {
        f.clone()
    } else {
        let mut o = f.as_object().cloned().unwrap_or_default();
        o.insert("cardinality".into(), json!("required"));
        Value::Object(o)
    }
}
fn raw_ref_ids(v: &Value) -> Vec<i64> {
    if let Some(a) = v.as_array() {
        return a.iter().flat_map(raw_ref_ids).collect();
    }
    if let Some(r) = v.as_object().and_then(|o| o.get("ref")).and_then(|r| r.as_i64()) {
        return vec![r];
    }
    Vec::new()
}
fn typed_2x3(m: &Model<'_>, out: &mut Vec<i64>, keep: &dyn Fn(&str) -> bool) {
    if m.schema_name != "IFC2X3" || !m.has("IFCRELDEFINESBYTYPE") {
        return;
    }
    for r in m.f.of_type("IFCRELDEFINESBYTYPE", true) {
        let t = m.f.attr_raw(r, "RelatingType");
        let tn = if let Some(tr) = t.as_object().and_then(|o| o.get("ref")).and_then(|x| x.as_i64()) {
            let raw = m.f.ty(tr).unwrap_or_default();
            let a = raw.strip_suffix("TYPE").unwrap_or(&raw).to_string();
            a.strip_suffix("STYLE").unwrap_or(&a).to_string()
        } else {
            String::new()
        };
        if !tn.is_empty() && keep(&tn) {
            for o in raw_ref_ids(&m.f.attr_raw(r, "RelatedObjects")) {
                if !out.contains(&o) {
                    out.push(o);
                }
            }
        }
    }
}
/// The objects a specification could apply to: by class when it names one, else every rooted object and resource.
fn candidates(m: &Model<'_>, spec: &Value) -> Vec<i64> {
    let applicability: Vec<Value> = spec.get("applicability").and_then(Value::as_array).cloned().unwrap_or_default();
    let ent = applicability.iter().find(|x| x.get("kind").and_then(Value::as_str) == Some("entity") && truthy(x.get("name")));
    let mut out: Vec<i64> = Vec::new();
    let add = |id: i64, out: &mut Vec<i64>| {
        if !out.contains(&id) {
            out.push(id);
        }
    };
    if let Some(ent) = ent {
        let name = ent.get("name").cloned().unwrap_or(Value::Null);
        if let Some(Value::String(n)) = name.get("simple") {
            if m.has(n) {
                for id in m.f.of_type(n, false) {
                    add(id, &mut out);
                }
            }
            typed_2x3(m, &mut out, &|tn| tn == n);
        } else {
            let present = m.f.types_present().unwrap_or_default();
            for t in present {
                if match_name(Some(&name), Some(&t)) {
                    for id in m.f.of_type(&t, false) {
                        add(id, &mut out);
                    }
                }
            }
            typed_2x3(m, &mut out, &|tn| match_name(Some(&name), Some(tn)));
        }
    } else {
        for root in ["IFCROOT", "IFCMATERIALDEFINITION", "IFCMATERIAL", "IFCPROFILEDEF"] {
            if m.has(root) {
                for id in m.f.of_type(root, true) {
                    add(id, &mut out);
                }
            }
        }
    }
    out.sort_unstable();
    out
}

/// `checkIds(ids, file, { maxFailures, now })`: checks the model against every specification of the IDS.
pub fn check_ids(ids: &Value, file: &dyn IfcSource, max_failures: usize, now: &dyn Fn() -> f64) -> Value {
    let t0 = now();
    let m = Model::new(file);
    let schema = m.schema_name.clone();
    let mut specs_out: Vec<Value> = Vec::new();
    let mut failed_elements = 0i64;
    let mut applicable_all = 0i64;
    let empty: Vec<Value> = Vec::new();
    let ids_specs = ids.get("specs").and_then(Value::as_array).cloned().unwrap_or_default();
    let all_issues = ids.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
    for spec in &ids_specs {
        let versions = gstrs(spec, "ifcVersion");
        let version_mismatch =
            !versions.is_empty() && !versions.iter().any(|v| *v == schema || (schema == "IFC4X3" && v.starts_with("IFC4X3")));
        let appl: Vec<Value> =
            spec.get("applicability").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(as_applicability).collect();
        let applicable: Vec<i64> = candidates(&m, spec)
            .into_iter()
            .filter(|id| appl.iter().all(|f| facet_match(&m, *id, f).get("ok").and_then(Value::as_bool) == Some(true)))
            .collect();
        let mut failures: Vec<Value> = Vec::new();
        let mut failed = 0i64;
        let card = gs(spec, "cardinality");
        if card == "prohibited" {
            let text =
                spec.get("applicability").and_then(Value::as_array).into_iter().flatten().map(facet_text).collect::<Vec<_>>().join(" + ");
            for id in &applicable {
                failed += 1;
                if failures.len() < max_failures {
                    let l = m.label(*id);
                    let mut o = Map::new();
                    o.insert("id".into(), json!(id));
                    for (k, v) in l.as_object().into_iter().flatten() {
                        o.insert(k.clone(), v.clone());
                    }
                    let ty = l.get("type").cloned().unwrap_or(json!(""));
                    o.insert(
                        "facets".into(),
                        json!([{ "index": -1, "kind": "specification", "cardinality": "prohibited", "text": text, "code": "spec.prohibited", "found": [ty] }]),
                    );
                    failures.push(Value::Object(o));
                }
            }
        } else {
            let reqs = spec.get("requirements").and_then(Value::as_array).cloned().unwrap_or_default();
            for id in &applicable {
                let mut bad_facets: Vec<Value> = Vec::new();
                for (index, f) in reqs.iter().enumerate() {
                    let r = facet_match(&m, *id, f);
                    if r.get("ok").and_then(Value::as_bool) != Some(true) {
                        let found: Vec<Value> =
                            r.get("found").and_then(Value::as_array).cloned().unwrap_or_default().into_iter().take(12).collect();
                        bad_facets.push(json!({
                            "index": index, "kind": f.get("kind"), "cardinality": f.get("cardinality"),
                            "text": facet_text(f), "code": r.get("code"), "found": found
                        }));
                    }
                }
                if !bad_facets.is_empty() {
                    failed += 1;
                    if failures.len() < max_failures {
                        let l = m.label(*id);
                        let mut o = Map::new();
                        o.insert("id".into(), json!(id));
                        for (k, v) in l.as_object().into_iter().flatten() {
                            o.insert(k.clone(), v.clone());
                        }
                        o.insert("facets".into(), json!(bad_facets));
                        failures.push(Value::Object(o));
                    }
                }
            }
        }
        let spec_failure = if card == "required" && applicable.is_empty() { json!({ "code": "spec.none" }) } else { Value::Null };
        let status = if !spec_failure.is_null() || failed > 0 { "fail" } else { "pass" };
        applicable_all += applicable.len() as i64;
        failed_elements += failed;
        let index = spec.get("index").and_then(Value::as_i64).unwrap_or(0);
        let issues: Vec<Value> = all_issues.iter().filter(|x| x.get("spec").and_then(Value::as_i64) == Some(index)).cloned().collect();
        let passed = if card == "prohibited" { 0 } else { applicable.len() as i64 - failed };
        let applicability_text =
            spec.get("applicability").and_then(Value::as_array).into_iter().flatten().map(facet_text).collect::<Vec<_>>().join(" + ");
        let mut o = Map::new();
        o.insert("index".into(), spec.get("index").cloned().unwrap_or(json!(0)));
        o.insert("name".into(), spec.get("name").cloned().unwrap_or(json!("")));
        o.insert("identifier".into(), spec.get("identifier").cloned().unwrap_or(json!("")));
        o.insert("description".into(), spec.get("description").cloned().unwrap_or(json!("")));
        o.insert("instructions".into(), spec.get("instructions").cloned().unwrap_or(json!("")));
        o.insert("cardinality".into(), spec.get("cardinality").cloned().unwrap_or(json!("required")));
        o.insert("ifcVersion".into(), json!(versions));
        o.insert("versionMismatch".into(), json!(version_mismatch));
        o.insert("status".into(), json!(status));
        o.insert("applicabilityText".into(), json!(applicability_text));
        o.insert("applicable".into(), json!(applicable.len()));
        o.insert("passed".into(), json!(passed));
        o.insert("failed".into(), json!(failed));
        o.insert("issues".into(), json!(issues));
        o.insert("specFailure".into(), spec_failure);
        o.insert("more".into(), json!(failed - failures.len() as i64));
        o.insert("failures".into(), json!(failures));
        specs_out.push(Value::Object(o));
    }
    let _ = empty;
    let pass = specs_out.iter().filter(|s| s.get("status").and_then(Value::as_str) == Some("pass")).count();
    let fail = specs_out.len() - pass;
    json!({
        "schema": schema, "info": ids.get("info").cloned().unwrap_or(Value::Null), "ms": now() - t0,
        "counts": { "specs": specs_out.len(), "pass": pass, "fail": fail, "applicable": applicable_all, "failedElements": failed_elements },
        "specs": specs_out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids_access::Model;
    use crate::ids_ids::read_ids;
    use crate::ifc_schema::{Schema, schema_for};
    use serde_json::json;
    use std::collections::BTreeMap;

    struct Fake {
        schema: Schema,
        inst: BTreeMap<i64, (String, Vec<(String, Value)>)>,
    }
    impl Fake {
        fn new() -> Self {
            Fake { schema: schema_for("IFC4"), inst: BTreeMap::new() }
        }
        fn add(&mut self, id: i64, ty: &str, attrs: Value) {
            let v: Vec<(String, Value)> = attrs.as_object().into_iter().flatten().map(|(k, x)| (k.clone(), x.clone())).collect();
            self.inst.insert(id, (ty.to_string(), v));
        }
        fn attr(&self, id: i64, name: &str) -> Option<&Value> {
            self.inst.get(&id).and_then(|(_, a)| a.iter().find(|(k, _)| k == name).map(|(_, v)| v))
        }
        fn raw_refs(v: &Value) -> Vec<i64> {
            if let Some(a) = v.as_array() {
                return a.iter().flat_map(Self::raw_refs).collect();
            }
            if let Some(r) = v.as_object().and_then(|o| o.get("ref")).and_then(|r| r.as_i64()) {
                return vec![r];
            }
            if let Some(o) = v.as_object() {
                if o.get("typed").is_some() {
                    return Self::raw_refs(o.get("value").unwrap_or(&Value::Null));
                }
            }
            Vec::new()
        }
    }
    impl IfcSource for Fake {
        fn schema(&self) -> Schema {
            self.schema.clone()
        }
        fn ty(&self, id: i64) -> Option<String> {
            self.inst.get(&id).map(|(t, _)| t.clone())
        }
        fn params(&self, id: i64) -> Vec<Value> {
            let Some((ty, attrs)) = self.inst.get(&id) else { return vec![] };
            let Some(e) = self.schema.entity(ty) else { return vec![] };
            e.attrs.iter().map(|a| attrs.iter().find(|(k, _)| *k == a.name).map(|(_, v)| v.clone()).unwrap_or(Value::Null)).collect()
        }
        fn attr_raw(&self, id: i64, name: &str) -> Value {
            self.inst
                .get(&id)
                .map(|(_, a)| a.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()).unwrap_or(Value::Null))
                .unwrap_or(Value::Null)
        }
        fn of_type(&self, up: &str, inherited: bool) -> Vec<i64> {
            self.inst.iter().filter(|(_, (t, _))| (inherited && self.schema.is_a(t, up)) || t == up).map(|(id, _)| *id).collect()
        }
        fn inverse(&self, up: &str, attr: &str, id: i64) -> Vec<i64> {
            let mut out = Vec::new();
            for (rid, (t, _)) in &self.inst {
                if self.schema.is_a(t, up) {
                    if let Some(v) = self.attr(*rid, attr) {
                        if Self::raw_refs(v).contains(&id) {
                            out.push(*rid);
                        }
                    }
                }
            }
            out
        }
        fn types_present(&self) -> Option<Vec<String>> {
            let mut v: Vec<String> = self.inst.values().map(|(t, _)| t.clone()).collect();
            v.sort();
            v.dedup();
            Some(v)
        }
    }
    fn r(id: i64) -> Value {
        json!({ "ref": id })
    }
    fn ev(e: &str) -> Value {
        json!({ "enum": e })
    }
    fn typed(t: &str, v: Value) -> Value {
        json!({ "typed": t, "value": v })
    }
    fn lbl(s: &str) -> Value {
        typed("IFCLABEL", json!(s))
    }
    fn fake() -> Fake {
        let mut f = Fake::new();
        f.add(1, "IFCWALL", json!({ "GlobalId": "g1", "Name": lbl("W1"), "PredefinedType": ev("SOLIDWALL"), "ObjectPlacement": r(10), "Representation": r(11) }));
        f.add(2, "IFCPROPERTYSINGLEVALUE", json!({ "Name": lbl("FireRating"), "NominalValue": lbl("2HR") }));
        f.add(3, "IFCPROPERTYSET", json!({ "GlobalId": "g3", "Name": "Pset_Common", "HasProperties": [r(2)] }));
        f.add(4, "IFCRELDEFINESBYPROPERTIES", json!({ "GlobalId": "g4", "RelatedObjects": [r(1)], "RelatingPropertyDefinition": r(3) }));
        f.add(5, "IFCWALLTYPE", json!({ "GlobalId": "g5", "Name": "WT", "PredefinedType": ev("USERDEFINED"), "ElementType": lbl("LOADBEARING"), "HasPropertySets": [r(7), r(12), r(10)] }));
        f.add(6, "IFCRELDEFINESBYTYPE", json!({ "GlobalId": "g6", "RelatedObjects": [r(1)], "RelatingType": r(5) }));
        f.add(8, "IFCPROPERTYSINGLEVALUE", json!({ "Name": lbl("LoadBearing"), "NominalValue": lbl("T") }));
        f.add(7, "IFCPROPERTYSET", json!({ "GlobalId": "g7", "Name": "Pset_Type", "HasProperties": [r(8)] }));
        f.add(9, "IFCPROPERTYSINGLEVALUE", json!({ "Name": lbl("FireRating"), "NominalValue": lbl("1HR") }));
        f.add(10, "IFCPROPERTYSET", json!({ "GlobalId": "g10", "Name": "Pset_Common", "HasProperties": [r(9)] }));
        f.add(11, "IFCPROPERTYSINGLEVALUE", json!({ "Name": lbl("TypeOnly"), "NominalValue": lbl("x") }));
        f.add(12, "IFCPROPERTYSET", json!({ "GlobalId": "g12", "Name": "Pset_TypeCommon", "HasProperties": [r(11)] }));
        f.add(17, "IFCELEMENTQUANTITY", json!({ "GlobalId": "g17", "Name": "Qto_WallBaseQuantities", "Quantities": [r(18), r(19)] }));
        f.add(18, "IFCQUANTITYLENGTH", json!({ "Name": "Length", "LengthValue": 2500 }));
        f.add(19, "IFCQUANTITYAREA", json!({ "Name": "NetSideArea", "AreaValue": 3000000 }));
        f.add(20, "IFCRELDEFINESBYPROPERTIES", json!({ "GlobalId": "g20", "RelatedObjects": [r(1)], "RelatingPropertyDefinition": r(17) }));
        f.add(21, "IFCPROPERTYBOUNDEDVALUE", json!({ "Name": lbl("Range"), "UpperBoundValue": typed("IFCLENGTHMEASURE", json!(3000)), "LowerBoundValue": typed("IFCLENGTHMEASURE", json!(1000)), "SetPointValue": typed("IFCLENGTHMEASURE", json!(2000)) }));
        f.add(22, "IFCPROPERTYSET", json!({ "GlobalId": "g22", "Name": "Pset_Range", "HasProperties": [r(21)] }));
        f.add(23, "IFCRELDEFINESBYPROPERTIES", json!({ "GlobalId": "g23", "RelatedObjects": [r(1)], "RelatingPropertyDefinition": r(22) }));
        f.add(30, "IFCRELASSOCIATESMATERIAL", json!({ "GlobalId": "g30", "RelatedObjects": [r(1)], "RelatingMaterial": r(31) }));
        f.add(31, "IFCMATERIAL", json!({ "Name": "Concrete", "Category": "concrete" }));
        f.add(
            32,
            "IFCRELASSOCIATESCLASSIFICATION",
            json!({ "GlobalId": "g32", "RelatedObjects": [r(1)], "RelatingClassification": r(33) }),
        );
        f.add(33, "IFCCLASSIFICATIONREFERENCE", json!({ "Identification": lbl("EF_25"), "ReferencedSource": r(34) }));
        f.add(34, "IFCCLASSIFICATIONREFERENCE", json!({ "Identification": lbl("EF"), "ReferencedSource": r(35) }));
        f.add(35, "IFCCLASSIFICATION", json!({ "Name": "Uniclass" }));
        f.add(40, "IFCRELCONTAINEDINSPATIALSTRUCTURE", json!({ "GlobalId": "g40", "RelatedElements": [r(1)], "RelatingStructure": r(41) }));
        f.add(41, "IFCBUILDINGSTOREY", json!({ "GlobalId": "g41", "Name": lbl("L1") }));
        f.add(42, "IFCRELAGGREGATES", json!({ "GlobalId": "g42", "RelatedObjects": [r(41)], "RelatingObject": r(43) }));
        f.add(43, "IFCBUILDING", json!({ "GlobalId": "g43", "Name": lbl("B1") }));
        f.add(44, "IFCRELAGGREGATES", json!({ "GlobalId": "g44", "RelatedObjects": [r(43)], "RelatingObject": r(45) }));
        f.add(45, "IFCPROJECT", json!({ "GlobalId": "g45", "Name": lbl("P1"), "UnitsInContext": r(46) }));
        f.add(46, "IFCUNITASSIGNMENT", json!({ "Units": [r(47), r(48), r(49)] }));
        f.add(47, "IFCSIUNIT", json!({ "UnitType": ev("LENGTHUNIT"), "Prefix": ev("MILLI"), "Name": ev("METRE") }));
        f.add(48, "IFCSIUNIT", json!({ "UnitType": ev("AREAUNIT"), "Prefix": ev("MILLI"), "Name": ev("SQUARE_METRE") }));
        f.add(49, "IFCSIUNIT", json!({ "UnitType": ev("THERMODYNAMICTEMPERATUREUNIT"), "Name": ev("KELVIN") }));
        f.add(
            16,
            "IFCWALL",
            json!({ "GlobalId": "g16", "Name": lbl("W2"), "PredefinedType": ev("USERDEFINED"), "ObjectType": lbl("WALLOBJ") }),
        );
        f.add(60, "IFCWALL", json!({ "GlobalId": "g60", "Name": lbl("W3"), "PredefinedType": ev("NOTDEFINED") }));
        f.add(61, "IFCWALLTYPE", json!({ "GlobalId": "g61", "Name": "WT2", "PredefinedType": ev("SOLIDWALL") }));
        f.add(62, "IFCRELDEFINESBYTYPE", json!({ "GlobalId": "g62", "RelatedObjects": [r(60)], "RelatingType": r(61) }));
        f.add(70, "IFCWALL", json!({ "GlobalId": "g70", "Name": lbl("W4"), "PredefinedType": ev("SOLIDWALL") }));
        f.add(72, "IFCPROPERTYSINGLEVALUE", json!({ "Name": lbl("FireRating"), "NominalValue": lbl("2HR") }));
        f.add(71, "IFCPROPERTYSET", json!({ "GlobalId": "g71", "Name": "Pset_Common", "HasProperties": [r(72)] }));
        f.add(
            73,
            "IFCRELDEFINESBYPROPERTIES",
            json!({ "GlobalId": "g73", "RelatedObjects": [r(70)], "RelatingPropertyDefinition": r(71) }),
        );
        f
    }
    const IDS: &str = r#"<ids><info><title>Check</title></info><specifications>
<specification name="Walls" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements>
<property dataType="IFCLABEL"><propertySet><simpleValue>Pset_Common</simpleValue></propertySet><baseName><simpleValue>FireRating</simpleValue></baseName><value><xs:restriction base="xs:string"><xs:enumeration value="2HR"/></xs:restriction></value></property>
<attribute><name><simpleValue>Name</simpleValue></name><value><xs:restriction base="xs:string"><xs:pattern value="[A-Z][0-9]"/></xs:restriction></value></attribute>
<entity><name><simpleValue>IFCWALL</simpleValue></name><predefinedType><simpleValue>SOLIDWALL</simpleValue></predefinedType></entity>
</requirements></specification>
<specification name="NoSlab" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCSLAB</simpleValue></name></entity></applicability><requirements><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></requirements></specification>
<specification name="Prohibited" ifcVersion="IFC4"><applicability minOccurs="0" maxOccurs="0"><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements/></specification>
<specification name="ClassOpt" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements><classification cardinality="optional"><system><simpleValue>Uniclass</simpleValue></system><value><simpleValue>ZZZ</simpleValue></value></classification></requirements></specification>
<specification name="Material" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements><material><value><simpleValue>Concrete</simpleValue></value></material></requirements></specification>
<specification name="PartOf" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements><partOf relation="IFCRELCONTAINEDINSPATIALSTRUCTURE"><entity><name><simpleValue>IFCBUILDINGSTOREY</simpleValue></name></entity></partOf></requirements></specification>
<specification name="Bounded" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements><property dataType="IFCLENGTHMEASURE"><propertySet><simpleValue>Pset_Range</simpleValue></propertySet><baseName><simpleValue>Range</simpleValue></baseName><value><xs:restriction base="xs:double"><xs:minInclusive value="0.5"/><xs:maxInclusive value="1.5"/></xs:restriction></value></property></requirements></specification>
<specification name="ProhibitedAttr" ifcVersion="IFC4"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements><attribute cardinality="prohibited"><name><simpleValue>Name</simpleValue></name></attribute></requirements></specification>
<specification name="OldVersion" ifcVersion="IFC2X3"><applicability><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></applicability><requirements><entity><name><simpleValue>IFCWALL</simpleValue></name></entity></requirements></specification>
</specifications></ids>"#;

    fn facet_failure(code: &str, found: Value) -> Value {
        json!({ "ok": false, "code": code, "found": found })
    }

    #[test]
    fn ids_check_oracle() {
        // oracle: node on app/ids/check.js with the fake file and IDS above
        let f = fake();
        let ids = read_ids(IDS).expect("ids");
        let res = check_ids(&ids, &f, 20000, &|| 1234.0);
        assert_eq!(res["schema"], json!("IFC4"));
        assert_eq!(res["ms"].as_f64(), Some(0.0));
        assert_eq!(res["counts"], json!({ "specs": 9, "pass": 1, "fail": 8, "applicable": 32, "failedElements": 22 }));
        let specs = res["specs"].as_array().cloned().unwrap_or_default();
        let summary = |i: usize| {
            let s = &specs[i];
            json!({
                "status": s["status"], "applicable": s["applicable"], "passed": s["passed"], "failed": s["failed"],
                "versionMismatch": s["versionMismatch"], "specFailure": s["specFailure"], "more": s["more"], "applicabilityText": s["applicabilityText"]
            })
        };
        assert_eq!(
            summary(0),
            json!({ "status": "fail", "applicable": 4, "passed": 1, "failed": 3, "versionMismatch": false, "specFailure": null, "more": 0, "applicabilityText": "IFCWALL" })
        );
        assert_eq!(
            specs[0]["failures"],
            json!([
                { "id": 1, "guid": "g1", "name": "W1", "type": "IFCWALL", "cls": "IfcWall", "facets": [{ "index": 2, "kind": "entity", "cardinality": "required", "text": "IFCWALL [SOLIDWALL]", "code": "predefined", "found": ["IFCWALL [LOADBEARING]"] }] },
                { "id": 16, "guid": "g16", "name": "W2", "type": "IFCWALL", "cls": "IfcWall", "facets": [
                    { "index": 0, "kind": "property", "cardinality": "required", "text": "Pset_Common.FireRating (IFCLABEL) = 2HR", "code": "novalue", "found": [] },
                    { "index": 2, "kind": "entity", "cardinality": "required", "text": "IFCWALL [SOLIDWALL]", "code": "predefined", "found": ["IFCWALL [WALLOBJ]"] }
                ] },
                { "id": 60, "guid": "g60", "name": "W3", "type": "IFCWALL", "cls": "IfcWall", "facets": [{ "index": 0, "kind": "property", "cardinality": "required", "text": "Pset_Common.FireRating (IFCLABEL) = 2HR", "code": "novalue", "found": [] }] }
            ])
        );
        assert_eq!(
            summary(1),
            json!({ "status": "fail", "applicable": 0, "passed": 0, "failed": 0, "versionMismatch": false, "specFailure": { "code": "spec.none" }, "more": 0, "applicabilityText": "IFCSLAB" })
        );
        assert_eq!(specs[1]["failures"], json!([]));
        assert_eq!(
            summary(2),
            json!({ "status": "fail", "applicable": 4, "passed": 0, "failed": 4, "versionMismatch": false, "specFailure": null, "more": 0, "applicabilityText": "IFCWALL" })
        );
        for (k, fid) in [1, 16, 60, 70].iter().enumerate() {
            assert_eq!(specs[2]["failures"][k]["id"], json!(fid));
            assert_eq!(
                specs[2]["failures"][k]["facets"],
                json!([{ "index": -1, "kind": "specification", "cardinality": "prohibited", "text": "IFCWALL", "code": "spec.prohibited", "found": ["IFCWALL"] }])
            );
        }
        assert_eq!(
            summary(3),
            json!({ "status": "fail", "applicable": 4, "passed": 3, "failed": 1, "versionMismatch": false, "specFailure": null, "more": 0, "applicabilityText": "IFCWALL" })
        );
        assert_eq!(
            specs[3]["failures"],
            json!([{ "id": 1, "guid": "g1", "name": "W1", "type": "IFCWALL", "cls": "IfcWall", "facets": [{ "index": 0, "kind": "classification", "cardinality": "optional", "text": "Uniclass ZZZ", "code": "value", "found": ["Uniclass EF_25"] }] }])
        );
        assert_eq!(
            summary(4),
            json!({ "status": "fail", "applicable": 4, "passed": 1, "failed": 3, "versionMismatch": false, "specFailure": null, "more": 0, "applicabilityText": "IFCWALL" })
        );
        assert_eq!(
            specs[4]["failures"][0],
            json!({ "id": 16, "guid": "g16", "name": "W2", "type": "IFCWALL", "cls": "IfcWall", "facets": [{ "index": 0, "kind": "material", "cardinality": "required", "text": "Concrete", "code": "novalue", "found": [] }] })
        );
        assert_eq!(
            summary(5),
            json!({ "status": "fail", "applicable": 4, "passed": 1, "failed": 3, "versionMismatch": false, "specFailure": null, "more": 0, "applicabilityText": "IFCWALL" })
        );
        assert_eq!(specs[5]["failures"][0]["facets"][0]["text"], json!("IFCRELCONTAINEDINSPATIALSTRUCTURE IFCBUILDINGSTOREY"));
        assert_eq!(specs[5]["failures"][0]["facets"][0]["code"], json!("novalue"));
        assert_eq!(
            summary(6),
            json!({ "status": "fail", "applicable": 4, "passed": 0, "failed": 4, "versionMismatch": false, "specFailure": null, "more": 0, "applicabilityText": "IFCWALL" })
        );
        assert_eq!(
            specs[6]["failures"][0],
            json!({ "id": 1, "guid": "g1", "name": "W1", "type": "IFCWALL", "cls": "IfcWall", "facets": [{ "index": 0, "kind": "property", "cardinality": "required", "text": "Pset_Range.Range (IFCLENGTHMEASURE) = ≥ 0.5, ≤ 1.5", "code": "value", "found": ["3", "1", "2"] }] })
        );
        assert_eq!(
            summary(7),
            json!({ "status": "fail", "applicable": 4, "passed": 0, "failed": 4, "versionMismatch": false, "specFailure": null, "more": 0, "applicabilityText": "IFCWALL" })
        );
        assert_eq!(
            specs[7]["failures"][0]["facets"][0],
            json!({ "index": 0, "kind": "attribute", "cardinality": "prohibited", "text": "Name", "code": "prohibited", "found": ["W1"] })
        );
        assert_eq!(
            summary(8),
            json!({ "status": "pass", "applicable": 4, "passed": 4, "failed": 0, "versionMismatch": true, "specFailure": null, "more": 0, "applicabilityText": "IFCWALL" })
        );
        assert_eq!(specs[8]["failures"], json!([]));
        // facetMatch directly (object 1)
        let m = Model::new(&f);
        let simple = |s: &str| json!({ "simple": s });
        let fm = |f: Value| {
            let mut o = f.as_object().cloned().unwrap_or_default();
            if !o.contains_key("cardinality") {
                o.insert("cardinality".into(), json!("required"));
            }
            facet_match(&m, 1, &Value::Object(o))
        };
        assert_eq!(fm(json!({ "kind": "entity", "name": simple("IFCWALL") })), json!({ "ok": true }));
        assert_eq!(fm(json!({ "kind": "entity", "name": simple("IFCSLAB") })), facet_failure("entity", json!(["IFCWALL"])));
        assert_eq!(
            fm(json!({ "kind": "entity", "name": simple("IFCWALL"), "predefinedType": simple("SOLIDWALL") })),
            facet_failure("predefined", json!(["IFCWALL [LOADBEARING]"]))
        );
        assert_eq!(fm(json!({ "kind": "attribute", "cardinality": "optional", "name": simple("Description") })), json!({ "ok": true }));
        assert_eq!(fm(json!({ "kind": "attribute", "name": simple("Description") })), facet_failure("novalue", json!([])));
        assert_eq!(
            fm(json!({ "kind": "attribute", "cardinality": "prohibited", "name": simple("Name") })),
            facet_failure("prohibited", json!(["W1"]))
        );
        assert_eq!(fm(json!({ "kind": "attribute", "name": simple("Nope") })), facet_failure("invalid", json!([])));
        assert_eq!(
            fm(
                json!({ "kind": "property", "propertySet": simple("Pset_Common"), "baseName": simple("FireRating"), "dataType": "IFCINTEGER" })
            ),
            facet_failure("datatype", json!(["IFCLABEL"]))
        );
        assert_eq!(
            fm(
                json!({ "kind": "property", "propertySet": simple("Pset_Common"), "baseName": simple("FireRating"), "dataType": "IFCLABEL", "value": simple("1HR") })
            ),
            facet_failure("value", json!(["2HR"]))
        );
        assert_eq!(fm(json!({ "kind": "material", "value": simple("Concrete") })), json!({ "ok": true }));
        assert_eq!(fm(json!({ "kind": "material", "value": simple("Steel") })), facet_failure("value", json!(["Concrete", "concrete"])));
        assert_eq!(
            fm(json!({ "kind": "classification", "system": simple("Uniclass"), "value": simple("ZZZ") })),
            facet_failure("value", json!(["Uniclass EF_25"]))
        );
        assert_eq!(
            fm(
                json!({ "kind": "partOf", "relation": "IFCRELCONTAINEDINSPATIALSTRUCTURE", "entity": { "name": simple("IFCBUILDINGSTOREY") } })
            ),
            json!({ "ok": true })
        );
        assert_eq!(
            fm(json!({ "kind": "partOf", "relation": "IFCRELCONTAINEDINSPATIALSTRUCTURE", "entity": { "name": simple("IFCBUILDING") } })),
            facet_failure("entity", json!(["IFCBUILDINGSTOREY"]))
        );
    }
}
