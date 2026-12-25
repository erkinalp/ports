//! libitem.js 0.16.0 — the kind-record validators of `validateItem`: the `data` block (0.12 EC.23), a component
//! record (0.8 IND.7), a document template (0.8 SU.889), a plant record (0.8 LD.1), a barrier type (0.11), a type
//! block (BK.21), a parametric block (0.12 PB.1), a kit (BK.98) and the ports list. The rules, their order and their
//! words follow `app/libitem.js`; [`check_data_block`] is the one the JS exports. Nothing here panics: every value is
//! read through `.get()` and every count is bounded.

use std::collections::HashSet;

use serde_json::{Map, Value as J};

use super::{
    BARRIER_INFILL, BARRIER_SUBTYPES, COMPONENT_CLASSES, COMPONENT_RATE_UNITS, COMPONENT_REVIEW_STATES, COMPONENT_SOURCE_KINDS,
    COMPONENT_SUPPLIED_BY, DYNAMIC_BYTES, DYNAMIC_FORMAT, DYNAMIC_TEXT_HA, DYNAMIC_TEXT_VA, KIT_TYPES, LIMIT_COORD, LOD_SCALE,
    LOD_SCALE_TEXT, MAX_KIT_BYTES, PLANT_FOLIAGE, PLANT_FORMS, PLANT_GROWTH, PLANT_LIGHT, PLANT_REGIONS, PLANT_SOILS, PLANT_SYMBOLS,
    PLANT_TYPES, PLANT_WATER, PORT_DIRECTIONS, PORT_SHAPES, PORT_SYSTEMS, TEMPLATE_MAX_TEXT, TEMPLATE_TAG_KINDS, TYPE_ELEMENTS,
    TYPE_IFC_CLASSES, V, VARIANT_PORTS, holds_markup, is_app, is_data_id, is_locale_tag, is_lower_id, is_lower_key, is_source_key, is_uuid,
    js_str, js_stringify_map, msg, own_keys,
};
use crate::js::{len16, num_str, str_num, to_fixed};

// ---------------------------------------------------------------------------------------------------------- helpers

/// `typeof v === 'number' && Number.isFinite(v)`
fn is_num(x: Option<&J>) -> bool {
    x.and_then(J::as_f64).is_some_and(f64::is_finite)
}
/// A plain object (`v && typeof v === 'object' && !Array.isArray(v)`).
fn plain(x: Option<&J>) -> bool {
    matches!(x, Some(J::Object(_)))
}
fn arr_len(x: Option<&J>) -> Option<usize> {
    match x {
        Some(J::Array(a)) => Some(a.len()),
        _ => None,
    }
}
fn in_list(x: Option<&J>, list: &[&str]) -> bool {
    x.and_then(J::as_str).is_some_and(|s| list.contains(&s))
}
/// A message whose `{what}` is the reason, for the record validators' `bad(p, what)`.
fn bad(v: &mut V, key: &str, p: &str, what: String) {
    v.fail(p, msg(key, &[("what", what)]));
}
/// `text(p, v, required)`: a record's short text (at most 500 characters).
fn text_of(v: &mut V, key: &str, p: &str, x: Option<&J>, required: bool) {
    let Some(J::String(t)) = x else {
        return bad(v, key, p, msg("libitem.w.must_be_text", &[]));
    };
    if t.chars().count() > 500 {
        return bad(v, key, p, msg("libitem.w.longer_than_500_characters", &[]));
    }
    if required && crate::js::trim(t).is_empty() {
        bad(v, key, p, msg("libitem.w.is_empty", &[]));
    }
}
/// `allowed(p, o, names)`: keys outside the list are errors.
fn allowed_keys(v: &mut V, key: &str, p: &str, o: &Map<String, J>, names: &[&str]) {
    for k in own_keys(o) {
        if !names.contains(&k.as_str()) {
            bad(v, key, &format!("{p}.{k}"), msg("libitem.w.is_not_part_of_the", &[]));
        }
    }
}

// ---------------------------------------------------------------------------------------------------------- data block

fn data_walk(v: &J, d: u32) -> Option<String> {
    match v {
        J::Array(a) => {
            if d.saturating_add(1) > 12 {
                return Some(msg("libitem.d.nested_too_deep", &[]));
            }
            for x in a {
                if let Some(w) = data_walk(x, d.saturating_add(1)) {
                    return Some(w);
                }
            }
            None
        }
        J::Object(o) => {
            if d.saturating_add(1) > 12 {
                return Some(msg("libitem.d.nested_too_deep", &[]));
            }
            for k in own_keys(o) {
                if let Some(x) = o.get(k)
                    && let Some(w) = data_walk(x, d.saturating_add(1))
                {
                    return Some(w);
                }
            }
            None
        }
        J::Null | J::Bool(_) | J::String(_) => None,
        J::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if !x.is_finite() {
                return Some(msg("libitem.d.number_not_finite", &[]));
            }
            // `Number.isInteger(v) && !Number.isSafeInteger(v) && Math.abs(v) > 9007199254740992`
            if x.fract() == 0.0 && x.abs() > 9_007_199_254_740_992.0 {
                return Some(msg("libitem.d.whole_number_too_big", &[]));
            }
            None
        }
    }
}

/// `checkDataBlock(b)`: the problems of a "Your data" block (strict), in the reference's order.
pub fn check_data_block(b: &J) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let J::Object(b) = b else {
        return vec![msg("libitem.d.must_be_an_object", &[])];
    };
    for k in own_keys(b) {
        if !["format", "version", "addon", "source", "text", "value"].contains(&k.as_str()) {
            out.push(msg("libitem.d.not_part_of_block", &[("name", k.clone())]));
        }
    }
    if !b.get("format").and_then(J::as_str).is_some_and(is_data_id) {
        out.push(msg("libitem.d.format_rule", &[]));
    }
    if !b.get("version").and_then(J::as_f64).is_some_and(|x| x.is_finite() && x.fract() == 0.0 && (1.0..=2_147_483_647.0).contains(&x)) {
        out.push(msg("libitem.d.version_rule", &[]));
    }
    if let Some(addon) = b.get("addon")
        && !addon.as_str().is_some_and(|s| s.is_empty() || is_data_id(s))
    {
        out.push(msg("libitem.d.addon_rule", &[]));
    }
    if let Some(src) = b.get("source") {
        match src {
            J::Object(o) => {
                for k in own_keys(o) {
                    let Some(v) = o.get(k) else { continue };
                    let max = match k.as_str() {
                        "title" => 300usize,
                        "edition" => 200,
                        "note" => 400,
                        _ => {
                            out.push(msg("libitem.d.not_part_of_block", &[("name", format!("source.{k}"))]));
                            continue;
                        }
                    };
                    let Some(s) = v.as_str() else {
                        out.push(msg("libitem.d.field_must_be_text", &[("name", format!("source.{k}"))]));
                        continue;
                    };
                    if s.chars().count() > max {
                        out.push(msg("libitem.d.field_too_long", &[("name", format!("source.{k}")), ("max", max.to_string())]));
                    }
                }
            }
            _ => out.push(msg("libitem.d.source_must_be_object", &[])),
        }
    }
    let has_text = b.contains_key("text");
    let has_value = b.contains_key("value");
    if has_text == has_value {
        out.push(msg(if has_text { "libitem.d.text_or_value_both" } else { "libitem.d.text_or_value_neither" }, &[]));
    } else if has_text {
        if !b.get("text").is_some_and(J::is_string) {
            out.push(msg("libitem.d.field_must_be_text", &[("name", "text".to_string())]));
        }
    } else {
        match b.get("value") {
            Some(v @ J::Object(_)) | Some(v @ J::Array(_)) => {
                if let Some(w) = data_walk(v, 0) {
                    out.push(msg("libitem.d.value_problem", &[("reason", w)]));
                }
            }
            _ => out.push(msg("libitem.d.value_must_be_json", &[])),
        }
    }
    if out.is_empty() && js_stringify_map(b).len() > 2_097_152 {
        out.push(msg("libitem.d.larger_than_2mb", &[]));
    }
    out
}

// ---------------------------------------------------------------------------------------------------------- component

const COMP_BAD: &str = "libitem.v.component_bad";

/// 0.8 IND.7: the shape of a component record (format cadcraft-component, version 1).
pub(super) fn check_component(c: &Map<String, J>, v: &mut V) {
    allowed_keys(
        v,
        COMP_BAD,
        "component",
        c,
        &["format", "version", "id", "class", "formula", "sources", "properties", "failure_data", "review"],
    );
    if c.get("format").and_then(J::as_str) != Some("cadcraft-component") {
        bad(v, COMP_BAD, "component.format", msg("libitem.w.must_be_cadcraft_component", &[]));
    }
    if c.get("version").and_then(J::as_f64) != Some(1.0) {
        bad(v, COMP_BAD, "component.version", msg("libitem.w.must_be_1", &[]));
    }
    if !c.get("id").and_then(J::as_str).is_some_and(is_lower_id) {
        bad(v, COMP_BAD, "component.id", msg("libitem.w.must_be_a_lower_case", &[]));
    }
    if !in_list(c.get("class"), &COMPONENT_CLASSES) {
        bad(v, COMP_BAD, "component.class", msg("libitem.w.must_be_one_of", &[("list", COMPONENT_CLASSES.join(", "))]));
    }
    if c.contains_key("formula") {
        text_of(v, COMP_BAD, "component.formula", c.get("formula"), false);
    }
    let mut keys: HashSet<String> = HashSet::new();
    match c.get("sources") {
        Some(J::Array(sources)) => {
            if sources.len() > 40 {
                bad(v, COMP_BAD, "component.sources", msg("libitem.w.at_most_40_sources", &[]));
            } else {
                for (i, s) in sources.iter().enumerate() {
                    let p = format!("component.sources[{i}]");
                    let Some(s) = s.as_object() else {
                        bad(v, COMP_BAD, &p, msg("libitem.w.must_be_an_object", &[]));
                        continue;
                    };
                    allowed_keys(v, COMP_BAD, &p, s, &["key", "kind", "title", "url", "date", "note"]);
                    if !s.get("key").and_then(J::as_str).is_some_and(is_source_key) {
                        bad(v, COMP_BAD, &format!("{p}.key"), msg("libitem.w.must_be_1_32_letters", &[]));
                    } else if let Some(key) = s.get("key").and_then(J::as_str) {
                        if keys.contains(key) {
                            bad(v, COMP_BAD, &format!("{p}.key"), msg("libitem.w.is_used_twice", &[]));
                        } else {
                            keys.insert(key.to_string());
                        }
                    }
                    if !in_list(s.get("kind"), &COMPONENT_SOURCE_KINDS) {
                        bad(
                            v,
                            COMP_BAD,
                            &format!("{p}.kind"),
                            msg("libitem.w.must_be_one_of", &[("list", COMPONENT_SOURCE_KINDS.join(", "))]),
                        );
                    }
                    text_of(v, COMP_BAD, &format!("{p}.title"), s.get("title"), true);
                    if s.contains_key("url") && !s.get("url").and_then(J::as_str).is_some_and(|u| u.starts_with("https://")) {
                        bad(v, COMP_BAD, &format!("{p}.url"), msg("libitem.w.must_be_an_https_link", &[]));
                    }
                    for k in ["date", "note"] {
                        if s.contains_key(k) {
                            text_of(v, COMP_BAD, &format!("{p}.{k}"), s.get(k), false);
                        }
                    }
                }
            }
        }
        _ => bad(v, COMP_BAD, "component.sources", msg("libitem.w.must_be_a_list", &[])),
    }
    match c.get("properties") {
        Some(J::Array(props)) => {
            if props.len() > 120 {
                bad(v, COMP_BAD, "component.properties", msg("libitem.w.at_most_120_properties", &[]));
            } else {
                for (i, pr) in props.iter().enumerate() {
                    let p = format!("component.properties[{i}]");
                    let Some(pr) = pr.as_object() else {
                        bad(v, COMP_BAD, &p, msg("libitem.w.must_be_an_object", &[]));
                        continue;
                    };
                    allowed_keys(v, COMP_BAD, &p, pr, &["key", "value", "unit", "src", "table"]);
                    text_of(v, COMP_BAD, &format!("{p}.key"), pr.get("key"), true);
                    let value_ok = match pr.get("value") {
                        Some(J::String(_)) => true,
                        Some(x) => is_num(Some(x)),
                        None => false,
                    };
                    if !value_ok {
                        bad(v, COMP_BAD, &format!("{p}.value"), msg("libitem.w.must_be_a_number_or", &[]));
                    }
                    if pr.contains_key("unit") {
                        text_of(v, COMP_BAD, &format!("{p}.unit"), pr.get("unit"), false);
                    }
                    if !pr.get("src").and_then(J::as_str).is_some_and(|s| keys.contains(s)) {
                        bad(v, COMP_BAD, &format!("{p}.src"), msg("libitem.w.must_name_a_source_key", &[]));
                    }
                    if pr.contains_key("table") {
                        text_of(v, COMP_BAD, &format!("{p}.table"), pr.get("table"), false);
                    }
                }
            }
        }
        _ => bad(v, COMP_BAD, "component.properties", msg("libitem.w.must_be_a_list", &[])),
    }
    // `c.failure_data ?? []`: missing or null is an empty list
    let empty: Vec<J> = Vec::new();
    let fd: &[J] = match c.get("failure_data") {
        None | Some(J::Null) => &empty,
        Some(J::Array(a)) => a,
        Some(_) => {
            bad(v, COMP_BAD, "component.failure_data", msg("libitem.w.must_be_a_list", &[]));
            &empty
        }
    };
    if fd.len() > 200 {
        bad(v, COMP_BAD, "component.failure_data", msg("libitem.w.at_most_200_failure_rates", &[]));
    } else {
        for (i, f) in fd.iter().enumerate() {
            let p = format!("component.failure_data[{i}]");
            let Some(f) = f.as_object() else {
                bad(v, COMP_BAD, &p, msg("libitem.w.must_be_an_object", &[]));
                continue;
            };
            allowed_keys(v, COMP_BAD, &p, f, &["mode", "rate", "unit", "basis", "source", "supplied_by"]);
            text_of(v, COMP_BAD, &format!("{p}.mode"), f.get("mode"), true);
            let rate_ok = f.get("rate").and_then(J::as_f64).is_some_and(|r| r.is_finite() && r >= 0.0);
            if !rate_ok {
                bad(v, COMP_BAD, &format!("{p}.rate"), msg("libitem.w.must_be_a_number_0", &[]));
            }
            if !in_list(f.get("unit"), &COMPONENT_RATE_UNITS) {
                bad(v, COMP_BAD, &format!("{p}.unit"), msg("libitem.w.must_be_one_of", &[("list", COMPONENT_RATE_UNITS.join(", "))]));
            }
            if f.contains_key("basis") {
                text_of(v, COMP_BAD, &format!("{p}.basis"), f.get("basis"), false);
            }
            if !f.get("source").and_then(J::as_str).is_some_and(|s| keys.contains(s)) {
                bad(v, COMP_BAD, &format!("{p}.source"), msg("libitem.w.must_name_a_source_key", &[]));
            }
            if !in_list(f.get("supplied_by"), &COMPONENT_SUPPLIED_BY) {
                bad(v, COMP_BAD, &format!("{p}.supplied_by"), msg("libitem.w.must_be_user_or_community", &[]));
            }
        }
    }
    let state_ok = c.get("review").and_then(|r| r.get("state")).and_then(J::as_str).is_some_and(|s| COMPONENT_REVIEW_STATES.contains(&s));
    if !plain(c.get("review")) || !state_ok {
        bad(v, COMP_BAD, "component.review", msg("libitem.w.needs_a_state_unchecked_draft", &[]));
    } else if let Some(r) = c.get("review").and_then(J::as_object) {
        allowed_keys(v, COMP_BAD, "component.review", r, &["state", "note", "checked_by"]);
        if r.get("state").and_then(J::as_str) == Some("reviewed") {
            let checked_by = r.get("checked_by").filter(|v| !v.is_null()).map(|v| js_str(Some(v))).unwrap_or_default();
            if crate::js::trim(&checked_by).is_empty() {
                bad(v, COMP_BAD, "component.review.checked_by", msg("libitem.w.is_required_when_reviewed", &[]));
            }
        }
        if r.contains_key("note") {
            text_of(v, COMP_BAD, "component.review.note", r.get("note"), false);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------- template

const TPL_BAD: &str = "libitem.v.template_bad";

/// 0.8 SU.889: the shape of a document template (format cadcraft-doc-template, version 1).
pub(super) fn check_template(c: &Map<String, J>, v: &mut V) {
    for k in own_keys(c) {
        if !["format", "version", "key", "trade", "title", "tags", "text"].contains(&k.as_str()) {
            bad(v, TPL_BAD, &format!("template.{k}"), msg("libitem.w.is_not_part_of_the", &[]));
        }
    }
    if c.get("format").and_then(J::as_str) != Some("cadcraft-doc-template") {
        bad(v, TPL_BAD, "template.format", msg("libitem.w.must_be_cadcraft_doc_template", &[]));
    }
    if c.get("version").and_then(J::as_f64) != Some(1.0) {
        bad(v, TPL_BAD, "template.version", msg("libitem.w.must_be_1", &[]));
    }
    if !c.get("key").and_then(J::as_str).is_some_and(is_lower_key) {
        bad(v, TPL_BAD, "template.key", msg("libitem.w.must_be_a_lower_case2", &[]));
    }
    for f in ["trade", "title"] {
        let ok = c.get(f).and_then(J::as_str).is_some_and(|s| !crate::js::trim(s).is_empty() && s.chars().count() <= 120);
        if !ok {
            bad(v, TPL_BAD, &format!("template.{f}"), msg("libitem.w.must_be_text_of_1", &[]));
        }
    }
    let text = c.get("text").and_then(J::as_str);
    if !text.is_some_and(|t| !crate::js::trim(t).is_empty()) {
        bad(v, TPL_BAD, "template.text", msg("libitem.w.is_empty", &[]));
    } else if let Some(t) = text {
        if t.len() > TEMPLATE_MAX_TEXT {
            bad(v, TPL_BAD, "template.text", msg("libitem.w.is_longer_than_bytes", &[("n", TEMPLATE_MAX_TEXT.to_string())]));
        } else if holds_markup(t) {
            bad(v, TPL_BAD, "template.text", msg("libitem.w.holds_markup_that_a_document", &[]));
        }
    }
    let Some(J::Array(tags)) = c.get("tags") else {
        bad(v, TPL_BAD, "template.tags", msg("libitem.w.must_be_a_list", &[]));
        return;
    };
    if tags.len() > 40 {
        bad(v, TPL_BAD, "template.tags", msg("libitem.w.at_most_40_tag_definitions", &[]));
    }
    for (i, d) in tags.iter().enumerate() {
        let p = format!("template.tags.{i}");
        let Some(d) = d.as_object() else {
            bad(v, TPL_BAD, &p, msg("libitem.w.must_be_an_object", &[]));
            continue;
        };
        allowed_keys(v, TPL_BAD, &p, d, &["name", "kind", "values", "classes", "note"]);
        let name_ok = d.get("name").and_then(J::as_str).is_some_and(|s| !crate::js::trim(s).is_empty() && s.chars().count() <= 80);
        if !name_ok {
            bad(v, TPL_BAD, &format!("{p}.name"), msg("libitem.w.must_be_text_of_12", &[]));
        }
        if !in_list(d.get("kind"), &TEMPLATE_TAG_KINDS) {
            bad(v, TPL_BAD, &format!("{p}.kind"), msg("libitem.w.must_be_one_of", &[("list", TEMPLATE_TAG_KINDS.join(", "))]));
        }
        for f in ["values", "classes"] {
            let Some(x) = d.get(f) else { continue };
            let Some(a) = x.as_array() else {
                bad(v, TPL_BAD, &format!("{p}.{f}"), msg("libitem.w.must_be_a_list_of", &[]));
                continue;
            };
            if a.len() > 60 {
                bad(v, TPL_BAD, &format!("{p}.{f}"), msg("libitem.w.must_be_a_list_of", &[]));
                continue;
            }
            let some_bad = a.iter().any(|e| match e {
                J::String(s) => len16(s) > 80,
                J::Number(n) => n.as_f64().is_some_and(|x| num_str(x).encode_utf16().count() > 80),
                _ => true,
            });
            if some_bad {
                bad(v, TPL_BAD, &format!("{p}.{f}"), msg("libitem.w.has_a_value_that_is", &[]));
            }
        }
        if d.contains_key("note") && !matches!(d.get("note"), Some(J::String(_))) {
            bad(v, TPL_BAD, &format!("{p}.note"), msg("libitem.w.must_be_text", &[]));
        }
    }
}

// ---------------------------------------------------------------------------------------------------------- plant

const PLANT_BAD: &str = "libitem.v.plant_bad";

fn plant_len(v: &mut V, p: &str, x: Option<&J>, max: f64) {
    if !x.and_then(J::as_f64).is_some_and(|n| n.is_finite() && n > 0.0 && n <= max) {
        bad(v, PLANT_BAD, p, msg("libitem.w.must_be_a_number_above", &[("max", num_str(max))]));
    }
}
fn plant_one(v: &mut V, c: &Map<String, J>, f: &str, allowed: &[&str]) {
    if !in_list(c.get(f), allowed) {
        bad(v, PLANT_BAD, &format!("plant.{f}"), msg("libitem.w.must_be_one_of", &[("list", allowed.join(", "))]));
    }
}

/// 0.8 LD.1: the shape of a plant record (format cadcraft-plant, version 1); lengths in metres.
pub(super) fn check_plant(c: &Map<String, J>, v: &mut V) {
    for k in own_keys(c) {
        if ![
            "format",
            "version",
            "key",
            "botanical",
            "names",
            "type",
            "form",
            "foliage",
            "size",
            "growth",
            "light",
            "water",
            "soil",
            "zone",
            "spacing",
            "container",
            "region",
            "notes",
            "symbol",
            "model",
            "source",
        ]
        .contains(&k.as_str())
        {
            bad(v, PLANT_BAD, &format!("plant.{k}"), msg("libitem.w.is_not_part_of_the", &[]));
        }
    }
    if c.get("format").and_then(J::as_str) != Some("cadcraft-plant") {
        bad(v, PLANT_BAD, "plant.format", msg("libitem.w.must_be_cadcraft_plant", &[]));
    }
    if c.get("version").and_then(J::as_f64) != Some(1.0) {
        bad(v, PLANT_BAD, "plant.version", msg("libitem.w.must_be_1", &[]));
    }
    if !c.get("key").and_then(J::as_str).is_some_and(is_lower_key) {
        bad(v, PLANT_BAD, "plant.key", msg("libitem.w.must_be_a_lower_case2", &[]));
    }
    text_of(v, PLANT_BAD, "plant.botanical", c.get("botanical"), true);
    match c.get("names") {
        Some(J::Object(names)) => {
            if names.len() > 40 {
                bad(v, PLANT_BAD, "plant.names", msg("libitem.w.at_most_40_languages", &[]));
            }
            for l in own_keys(names) {
                let Some(n) = names.get(l) else { continue };
                if !is_locale_tag(l) {
                    bad(v, PLANT_BAD, "plant.names", msg("libitem.w.is_not_a_language_tag", &[]));
                } else {
                    text_of(v, PLANT_BAD, &format!("plant.names.{l}"), Some(n), false);
                }
            }
        }
        _ => bad(v, PLANT_BAD, "plant.names", msg("libitem.w.must_be_an_object", &[])),
    }
    plant_one(v, c, "type", &PLANT_TYPES);
    plant_one(v, c, "form", &PLANT_FORMS);
    plant_one(v, c, "foliage", &PLANT_FOLIAGE);
    plant_one(v, c, "growth", &PLANT_GROWTH);
    plant_one(v, c, "water", &PLANT_WATER);
    for (f, allowed) in [("light", &PLANT_LIGHT[..]), ("soil", &PLANT_SOILS[..]), ("region", &PLANT_REGIONS[..])] {
        match c.get(f) {
            Some(J::Array(a)) => {
                if a.iter().any(|x| !in_list(Some(x), allowed)) {
                    bad(v, PLANT_BAD, &format!("plant.{f}"), msg("libitem.w.has_a_value_that_is2", &[("list", allowed.join(", "))]));
                }
            }
            _ => bad(v, PLANT_BAD, &format!("plant.{f}"), msg("libitem.w.must_be_a_list", &[])),
        }
    }
    match c.get("size") {
        Some(J::Object(size)) => {
            for k in own_keys(size) {
                if !["plant", "mature"].contains(&k.as_str()) {
                    bad(v, PLANT_BAD, &format!("plant.size.{k}"), msg("libitem.w.is_not_part_of_the", &[]));
                }
            }
            match size.get("mature") {
                Some(J::Object(m)) => {
                    plant_len(v, "plant.size.mature.h", m.get("h"), 150.0);
                    plant_len(v, "plant.size.mature.s", m.get("s"), 60.0);
                }
                _ => bad(v, PLANT_BAD, "plant.size.mature", msg("libitem.w.must_be_an_object", &[])),
            }
            if let Some(p) = size.get("plant").filter(|p| !p.is_null()) {
                match p {
                    J::Object(pl) => {
                        plant_len(v, "plant.size.plant.h", pl.get("h"), 150.0);
                        plant_len(v, "plant.size.plant.s", pl.get("s"), 60.0);
                    }
                    _ => bad(v, PLANT_BAD, "plant.size.plant", msg("libitem.w.must_be_an_object", &[])),
                }
            }
        }
        _ => bad(v, PLANT_BAD, "plant.size", msg("libitem.w.must_be_an_object", &[])),
    }
    if let Some(zone) = c.get("zone").filter(|z| !z.is_null()) {
        match zone {
            J::Object(z) => {
                let imin = z.get("min").and_then(J::as_f64).filter(|x| x.is_finite() && x.fract() == 0.0);
                let imax = z.get("max").and_then(J::as_f64).filter(|x| x.is_finite() && x.fract() == 0.0);
                let ok = matches!((imin, imax), (Some(lo), Some(hi)) if lo >= 1.0 && hi <= 13.0 && lo <= hi);
                if !ok {
                    bad(v, PLANT_BAD, "plant.zone", msg("libitem.w.needs_whole_usda_zones_1", &[]));
                }
            }
            _ => bad(v, PLANT_BAD, "plant.zone", msg("libitem.w.must_be_an_object", &[])),
        }
    }
    if let Some(spacing) = c.get("spacing").filter(|x| !x.is_null()) {
        let ok = spacing.as_f64().is_some_and(|s| s.is_finite() && s >= 0.0 && s <= 50.0);
        if !ok {
            bad(v, PLANT_BAD, "plant.spacing", msg("libitem.w.must_be_a_number_from", &[]));
        }
    }
    for f in ["container", "notes", "model", "source"] {
        if c.contains_key(f) {
            text_of(v, PLANT_BAD, &format!("plant.{f}"), c.get(f), false);
        }
    }
    if let Some(sym) = c.get("symbol")
        && sym.as_str() != Some("")
        && !in_list(Some(sym), &PLANT_SYMBOLS)
    {
        bad(v, PLANT_BAD, "plant.symbol", msg("libitem.w.must_be_empty_or_one", &[("list", PLANT_SYMBOLS.join(", "))]));
    }
}

// ---------------------------------------------------------------------------------------------------------- barriers / type block

#[derive(Clone, Copy)]
enum BarrierKind {
    OneOf(&'static [&'static str]),
    Millimetre,
    Whole,
}
static FENCE_STYLE: [&str; 3] = ["panel", "rails", "pickets"];
static FENCE_TERRAIN: [&str; 2] = ["raked", "stepped"];
static HANDRAIL_PROFILE: [&str; 2] = ["round", "rect"];
static GUARDRAIL_BEAM: [&str; 4] = ["w-beam", "thrie-beam", "box-beam", "cable"];
static FENCE_FIELDS: [(&str, BarrierKind); 12] = [
    ("style", BarrierKind::OneOf(&FENCE_STYLE)),
    ("terrain", BarrierKind::OneOf(&FENCE_TERRAIN)),
    ("postSize", BarrierKind::Millimetre),
    ("postSpacing", BarrierKind::Millimetre),
    ("rails", BarrierKind::Whole),
    ("railSize", BarrierKind::Millimetre),
    ("picketW", BarrierKind::Millimetre),
    ("picketGap", BarrierKind::Millimetre),
    ("panelThk", BarrierKind::Millimetre),
    ("gap", BarrierKind::Millimetre),
    ("maxGap", BarrierKind::Millimetre),
    ("embed", BarrierKind::Millimetre),
];
static INFILL_FIELDS: [(&str, BarrierKind); 5] = [
    ("infill", BarrierKind::OneOf(&BARRIER_INFILL)),
    ("postSize", BarrierKind::Millimetre),
    ("postSpacing", BarrierKind::Millimetre),
    ("railSize", BarrierKind::Millimetre),
    ("infillSize", BarrierKind::Millimetre),
];
static BALUSTRADE_FIELDS: [(&str, BarrierKind); 6] = [
    ("infill", BarrierKind::OneOf(&BARRIER_INFILL)),
    ("postSize", BarrierKind::Millimetre),
    ("postSpacing", BarrierKind::Millimetre),
    ("railSize", BarrierKind::Millimetre),
    ("infillSize", BarrierKind::Millimetre),
    ("infillGap", BarrierKind::Millimetre),
];
static HANDRAIL_FIELDS: [(&str, BarrierKind); 4] = [
    ("profile", BarrierKind::OneOf(&HANDRAIL_PROFILE)),
    ("railSize", BarrierKind::Millimetre),
    ("wallGap", BarrierKind::Millimetre),
    ("bracketSpacing", BarrierKind::Millimetre),
];
static GUARDRAIL_FIELDS: [(&str, BarrierKind); 4] = [
    ("beam", BarrierKind::OneOf(&GUARDRAIL_BEAM)),
    ("postSize", BarrierKind::Millimetre),
    ("postSpacing", BarrierKind::Millimetre),
    ("beamDepth", BarrierKind::Millimetre),
];
static GUARD_FIELDS: [(&str, BarrierKind); 6] = [
    ("infill", BarrierKind::OneOf(&BARRIER_INFILL)),
    ("postSize", BarrierKind::Millimetre),
    ("postSpacing", BarrierKind::Millimetre),
    ("railSize", BarrierKind::Millimetre),
    ("infillSize", BarrierKind::Millimetre),
    ("infillGap", BarrierKind::Millimetre),
];

/// `BARRIER_FIELDS[subtype]`: the settings of a barrier subtype, in the reference's order.
fn barrier_fields(sub: &str) -> Option<&'static [(&'static str, BarrierKind)]> {
    Some(match sub {
        "fence" => &FENCE_FIELDS,
        "guard" => &GUARD_FIELDS,
        "balustrade" => &BALUSTRADE_FIELDS,
        "handrail" => &HANDRAIL_FIELDS,
        "guardrail" => &GUARDRAIL_FIELDS,
        _ => return None,
    })
}
/// `BARRIER_SUBTYPES[subtype]`: the IfcRailingTypeEnum value.
fn barrier_predefined(sub: &str) -> Option<&'static str> {
    BARRIER_SUBTYPES.iter().find(|(k, _)| *k == sub).map(|(_, v)| *v)
}
fn barrier_subtype_list() -> String {
    BARRIER_SUBTYPES.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(", ")
}

/// 0.11 su-finish-11: `item.type.barrier = { subtype, height (mm > 0), ...the settings BARRIER_FIELDS lists }`.
fn check_barrier(t: &Map<String, J>, item: &Map<String, J>, v: &mut V) {
    let Some(b) = t.get("barrier") else {
        return v.fail("type.barrier", msg("libitem.v.barrier_req", &[]));
    };
    let Some(b) = v.obj("type.barrier", Some(b)) else { return };
    let Some(sub) = b.get("subtype").and_then(J::as_str) else {
        return v.fail("type.barrier.subtype", msg("libitem.v.one_of", &[("list", barrier_subtype_list())]));
    };
    let Some(fields) = barrier_fields(sub) else {
        return v.fail("type.barrier.subtype", msg("libitem.v.one_of", &[("list", barrier_subtype_list())]));
    };
    let mut allowed: Vec<&str> = vec!["subtype", "height"];
    allowed.extend(fields.iter().map(|(k, _)| *k));
    v.keys("type.barrier", b, &allowed);
    if !b.contains_key("height") {
        v.fail("type.barrier.height", msg("libitem.v.barrier_height_req", &[]));
    } else {
        v.num("type.barrier.height", b.get("height"), 0.0, 10_000.0, true, false);
    }
    for (k, kind) in fields {
        let Some(x) = b.get(*k) else { continue };
        let p = format!("type.barrier.{k}");
        match kind {
            BarrierKind::OneOf(list) => {
                if !in_list(Some(x), list) {
                    v.fail(&p, msg("libitem.v.one_of", &[("list", list.join(", "))]));
                }
            }
            BarrierKind::Whole => v.num(&p, Some(x), 1.0, 8.0, false, true),
            BarrierKind::Millimetre => v.num(&p, Some(x), 0.0, 10_000.0, false, false),
        }
    }
    let want = barrier_predefined(sub).unwrap_or("");
    let pre = item.get("ifc").and_then(|i| i.as_object()).and_then(|i| i.get("predefined"));
    if pre.and_then(J::as_str) != Some(want) {
        v.fail("ifc.predefined", msg("libitem.v.barrier_predefined", &[("value", want.to_string()), ("sub", sub.to_string())]));
    }
}

/// `String(Number(sum.toFixed(4)))` for the thickness-sum message.
fn fix4(sum: f64) -> String {
    let s = to_fixed(sum, 4);
    num_str(str_num(&s))
}

/// BK.21: `item.type = { element, lod?, thickness (mm, the layers' sum), layers (how many), pack }`; a barrier has
/// its own block instead of layers.
pub(super) fn check_type_block(t: &Map<String, J>, item: &Map<String, J>, v: &mut V) {
    let is_barrier = t.get("element").and_then(J::as_str) == Some("barrier");
    let allowed: &[&str] = if is_barrier { &["element", "lod", "barrier"] } else { &["element", "lod", "thickness", "layers", "pack"] };
    v.keys("type", t, allowed);
    if !in_list(t.get("element"), &TYPE_ELEMENTS) {
        v.fail("type.element", msg("libitem.v.one_of", &[("list", TYPE_ELEMENTS.join(", "))]));
    }
    if t.contains_key("lod") && !t.get("lod").and_then(J::as_f64).is_some_and(|l| LOD_SCALE.contains(&l)) {
        v.fail("type.lod", msg("libitem.v.lod", &[("list", LOD_SCALE_TEXT.to_string())]));
    }
    if t.contains_key("lod") && item.contains_key("lod") {
        let same = match (t.get("lod"), item.get("lod")) {
            (Some(J::Number(a)), Some(J::Number(b))) => a == b,
            (Some(J::String(a)), Some(J::String(b))) => a == b,
            (Some(J::Bool(a)), Some(J::Bool(b))) => a == b,
            (Some(J::Null), Some(J::Null)) => true,
            _ => false,
        };
        if !same {
            v.fail("type.lod", msg("libitem.v.type_lod_twice", &[]));
        }
    }
    if is_barrier {
        check_barrier(t, item, v);
        return;
    }
    if !t.contains_key("thickness") {
        v.fail("type.thickness", msg("libitem.v.type_thickness_req", &[]));
    } else {
        v.num("type.thickness", t.get("thickness"), 0.0, 20_000.0, false, false);
    }
    if is_num(t.get("thickness")) && !(t.get("thickness").and_then(J::as_f64).unwrap_or(0.0) > 0.0) {
        v.fail("type.thickness", msg("libitem.v.type_gt0", &[]));
    }
    if !t.contains_key("layers") {
        v.fail("type.layers", msg("libitem.v.type_layers_req", &[]));
    } else {
        v.num("type.layers", t.get("layers"), 1.0, 60.0, false, true);
    }
    let Some(pk_v) = t.get("pack") else {
        v.fail("type.pack", msg("libitem.v.type_pack_req", &[]));
        return;
    };
    let Some(pk) = v.obj("type.pack", Some(pk_v)) else { return };
    if js_stringify_map(pk).encode_utf16().count() > 1_048_576 {
        v.fail("type.pack", msg("libitem.v.type_pack_big", &[]));
        return;
    }
    if pk.get("format").and_then(J::as_str) != Some("cadcraft-type-pack") {
        v.fail("type.pack.format", msg("libitem.v.must_be", &[("value", "cadcraft-type-pack".to_string())]));
    }
    if pk.get("version").and_then(J::as_f64) != Some(1.0) {
        v.fail("type.pack.version", msg("libitem.v.must_be_1", &[]));
    }
    let Some(types) = pk.get("types").and_then(J::as_array) else {
        v.fail("type.pack.types", msg("libitem.v.type_pack_one", &[]));
        return;
    };
    if types.len() != 1 {
        v.fail("type.pack.types", msg("libitem.v.type_pack_one", &[]));
        return;
    }
    if !pk.get("materials").is_some_and(J::is_array) {
        v.fail("type.pack.materials", msg("libitem.v.type_pack_list", &[]));
    }
    let Some(ty) = types.first().and_then(J::as_object) else {
        v.fail("type.pack.types[0]", msg("libitem.v.type_pack_object", &[]));
        return;
    };
    let same_kind = match (t.get("element"), ty.get("kind")) {
        (None | Some(J::Null), Some(J::String(k))) => k.is_empty(),
        (Some(J::String(e)), Some(J::String(k))) => e == k,
        (Some(J::Number(e)), Some(J::Number(k))) => e == k,
        (Some(J::Bool(e)), Some(J::Bool(k))) => e == k,
        _ => false,
    };
    if !same_kind {
        v.fail("type.pack.types[0].kind", msg("libitem.v.type_pack_same", &[]));
    }
    let layers = ty.get("recipe").and_then(|r| r.get("layers"));
    if let Some(J::Array(ls)) = layers {
        if let Some(tl) = t.get("layers").and_then(J::as_f64).filter(|x| x.is_finite())
            && ls.len() as f64 != tl
        {
            v.fail("type.layers", msg("libitem.v.type_layers_n", &[("n", ls.len().to_string())]));
        }
        if let Some(th) = t.get("thickness").and_then(J::as_f64).filter(|x| x.is_finite()) {
            let mut sum = 0.0f64;
            for l in ls {
                if let Some(lt) = l.get("t").and_then(J::as_f64).filter(|x| x.is_finite()) {
                    sum += lt;
                }
            }
            if (sum - th).abs() > 0.01 {
                v.fail("type.thickness", msg("libitem.v.type_thickness_sum", &[("n", fix4(sum))]));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------- dynamic

/// `bad(k)` of `dynamic`: not an index of the plan's entities.
fn dyn_bad(k: &J, n: usize) -> bool {
    match k.as_f64() {
        Some(x) => !x.is_finite() || x.fract() != 0.0 || x < 0.0 || x >= n as f64,
        None => true,
    }
}
fn key_index(k: &J, n: usize) -> Option<usize> {
    if dyn_bad(k, n) {
        return None;
    }
    k.as_f64().filter(|x| *x >= 0.0).map(|x| x as usize)
}

/// 0.12 PB.1: `item.dynamic`, a parametric block (only its shape; the app that places it checks every formula).
pub(super) fn check_dynamic(d: &Map<String, J>, item: &Map<String, J>, v: &mut V) {
    v.keys("dynamic", d, &["format", "version", "params", "vis", "acts", "grips", "tables", "text", "connectors"]);
    if d.get("format").and_then(J::as_str) != Some(DYNAMIC_FORMAT) || d.get("version").and_then(J::as_f64) != Some(1.0) {
        v.fail("dynamic.format", msg("libitem.v.dyn_format", &[]));
    }
    for (f, limit) in [("params", 200usize), ("vis", 20), ("acts", 400), ("grips", 40), ("tables", 12), ("text", 2000)] {
        let Some(x) = d.get(f) else { continue };
        let ok = matches!(x, J::Array(a) if a.len() <= limit && a.iter().all(|e| e.is_object()));
        if !ok {
            v.fail(&format!("dynamic.{f}"), msg("libitem.v.dyn_list", &[("n", limit.to_string())]));
        }
    }
    if !d.get("params").is_some_and(|p| p.as_array().is_some_and(|a| !a.is_empty())) {
        v.fail("dynamic.params", msg("libitem.v.dyn_params", &[]));
    }
    if js_stringify_map(d).encode_utf16().count() > DYNAMIC_BYTES {
        v.fail("dynamic", msg("libitem.v.dyn_size", &[("n", DYNAMIC_BYTES.to_string())]));
    }
    let plan_entities: &[J] = item.get("plan").and_then(|p| p.get("entities")).and_then(J::as_array).map_or(&[][..], Vec::as_slice);
    let n = plan_entities.len();
    let mut lists: Vec<Vec<&J>> = Vec::new();
    if let Some(acts) = d.get("acts").and_then(J::as_array) {
        for a in acts {
            let J::Object(a) = a else { continue };
            if let Some(J::Array(keys)) = a.get("keys") {
                lists.push(keys.iter().collect());
            }
            if let Some(k) = a.get("key") {
                lists.push(vec![k]);
            }
        }
    }
    if let Some(vis) = d.get("vis").and_then(J::as_array) {
        for x in vis {
            if let J::Object(o) = x
                && let Some(J::Array(objects)) = o.get("objects")
            {
                lists.push(objects.iter().collect());
            }
        }
    }
    'outer: for l in &lists {
        for k in l {
            if dyn_bad(k, n) {
                v.fail("dynamic", msg("libitem.v.dyn_key", &[("i", js_str(Some(k))), ("n", n.to_string())]));
                break 'outer;
            }
        }
    }
    let Some(J::Array(text)) = d.get("text") else { return };
    let mut seen: HashSet<usize> = HashSet::new();
    for (i, x) in text.iter().enumerate() {
        let p = format!("dynamic.text[{i}]");
        let Some(x) = x.as_object() else { continue };
        v.keys(&p, x, &["key", "x", "y", "ha", "va", "wf", "ww", "ls", "text", "more"]);
        let ki = x.get("key").and_then(|k| key_index(k, n));
        let ent_type = ki.and_then(|idx| plan_entities.get(idx)).and_then(|e| e.get("type")).and_then(J::as_str);
        if ki.is_none() || ki.is_some_and(|idx| seen.contains(&idx)) || ent_type != Some("text") {
            v.fail(&format!("{p}.key"), msg("libitem.v.dyn_key", &[("i", js_str(x.get("key"))), ("n", n.to_string())]));
            continue;
        }
        let Some(idx) = ki else { continue };
        seen.insert(idx);
        if let Some(tx) = x.get("text") {
            let ok = match tx {
                J::String(s) => len16(s) <= 4000 && !s.chars().any(|c| c <= '\u{9}' || ('\u{b}'..='\u{1f}').contains(&c) || c == '\u{7f}'),
                _ => false,
            };
            if !ok {
                v.fail(&format!("{p}.text"), msg("libitem.v.dyn_text", &[]));
            }
        }
        if let Some(ww) = x.get("ww")
            && !ww.as_f64().is_some_and(|w| w.is_finite() && w > 0.0 && w <= LIMIT_COORD)
        {
            v.fail(&format!("{p}.ww"), msg("libitem.v.bad_coord", &[]));
        }
        if let Some(ls) = x.get("ls")
            && !ls.as_f64().is_some_and(|l| l.is_finite() && (0.25..=4.0).contains(&l))
        {
            v.fail(&format!("{p}.ls"), msg("libitem.v.dyn_ls", &[]));
        }
        if let Some(more) = x.get("more") {
            match more.as_array().filter(|a| a.len() <= 500) {
                None => v.fail(&format!("{p}.more"), msg("libitem.v.dyn_more", &[])),
                Some(ms) => {
                    let mut bad_more = false;
                    for k in ms {
                        let ki2 = key_index(k, n);
                        let ok = ki2.is_some_and(|idx| {
                            !seen.contains(&idx) && plan_entities.get(idx).and_then(|e| e.get("type")).and_then(J::as_str) == Some("text")
                        });
                        if !ok {
                            bad_more = true;
                            break;
                        }
                        if let Some(idx) = ki2 {
                            seen.insert(idx);
                        }
                    }
                    if bad_more {
                        v.fail(&format!("{p}.more"), msg("libitem.v.dyn_more", &[]));
                    }
                }
            }
        }
        for f in ["x", "y"] {
            dyn_xy(v, &p, x, f);
        }
        dyn_text_rest(v, &p, x);
    }
}

fn dyn_xy(v: &mut V, p: &str, x: &Map<String, J>, f: &str) {
    if !x.get(f).and_then(J::as_f64).is_some_and(|n| n.is_finite() && n.abs() <= LIMIT_COORD) {
        v.fail(&format!("{p}.{f}"), msg("libitem.v.bad_coord", &[]));
    }
}
fn dyn_text_rest(v: &mut V, p: &str, x: &Map<String, J>) {
    if x.contains_key("ha") && !in_list(x.get("ha"), &DYNAMIC_TEXT_HA) {
        v.fail(&format!("{p}.ha"), msg("libitem.v.one_of", &[("list", DYNAMIC_TEXT_HA.join(", "))]));
    }
    if x.contains_key("va") && !in_list(x.get("va"), &DYNAMIC_TEXT_VA) {
        v.fail(&format!("{p}.va"), msg("libitem.v.one_of", &[("list", DYNAMIC_TEXT_VA.join(", "))]));
    }
    if let Some(wf) = x.get("wf")
        && !wf.as_f64().is_some_and(|w| w.is_finite() && (0.01..=100.0).contains(&w))
    {
        v.fail(&format!("{p}.wf"), msg("libitem.v.dyn_wf", &[]));
    }
}

// ---------------------------------------------------------------------------------------------------------- kit

/// BK.98: `item.kit` (a project template or a Quick Kit). The version, adopted and changelog go through
/// [`super::packver::validate_pack_version`], the one rule for packs and documents.
pub(super) fn check_kit(k: &Map<String, J>, v: &mut V) {
    v.keys("kit", k, &["type", "app", "apps", "summary", "file", "members", "version", "adopted", "changelog"]);
    let ktype = k.get("type").and_then(J::as_str);
    if !ktype.is_some_and(|t| KIT_TYPES.contains(&t)) {
        v.fail("kit.type", msg("libitem.v.one_of", &[("list", KIT_TYPES.join(", "))]));
    }
    if let Some(app) = k.get("app")
        && !app.as_str().is_some_and(is_app)
    {
        v.fail("kit.app", msg("libitem.v.kit_app", &[]));
    }
    if let Some(apps) = k.get("apps") {
        match apps {
            J::Array(a) if a.len() <= 8 => {
                for (i, x) in a.iter().enumerate() {
                    if !x.as_str().is_some_and(is_app) {
                        v.fail(&format!("kit.apps[{i}]"), msg("libitem.v.kit_app_name", &[]));
                    }
                }
            }
            _ => v.fail("kit.apps", msg("libitem.v.kit_apps", &[])),
        }
    }
    if let Some(x) = k.get("summary") {
        v.str("kit.summary", Some(x), false);
    }
    if ktype == Some("project-template") {
        if !k.contains_key("app") {
            v.fail("kit.app", msg("libitem.v.kit_app_req", &[]));
        }
        match k.get("file") {
            None => v.fail("kit.file", msg("libitem.v.kit_file_req", &[])),
            Some(f) => {
                if let Some(f) = v.obj("kit.file", Some(f)) {
                    v.keys("kit.file", f, &["format", "data"]);
                    let d = f.get("data");
                    if f.get("format").and_then(J::as_str) != Some("ifc-step") {
                        v.fail("kit.file.format", msg("libitem.v.kit_file_format", &[]));
                    }
                    let text = d.and_then(J::as_str);
                    if !text.is_some_and(|t| cc_cad::js::trim_start(t).starts_with("ISO-10303-21;")) {
                        v.fail("kit.file.data", msg("libitem.v.kit_file_data", &[]));
                    } else if let Some(t) = text
                        && t.len() > MAX_KIT_BYTES
                    {
                        v.fail("kit.file.data", msg("libitem.v.kit_file_big", &[]));
                    }
                }
            }
        }
        if k.contains_key("members") {
            v.fail("kit.members", msg("libitem.v.kit_members_tpl", &[]));
        }
    } else if ktype == Some("quick-kit") {
        if k.contains_key("file") {
            v.fail("kit.file", msg("libitem.v.kit_file_qk", &[]));
        }
        match k.get("members") {
            None => v.fail("kit.members", msg("libitem.v.kit_members_req", &[])),
            Some(m) => match m {
                J::Array(a) if !a.is_empty() && a.len() <= 200 => {
                    for (i, mem) in a.iter().enumerate() {
                        let p = format!("kit.members[{i}]");
                        let Some(mem) = v.obj(&p, Some(mem)) else { continue };
                        v.keys(&p, mem, &["uuid", "name"]);
                        if !mem.get("uuid").and_then(J::as_str).is_some_and(is_uuid) {
                            v.fail(&format!("{p}.uuid"), msg("libitem.v.kit_member_uuid", &[]));
                        }
                        if let Some(n) = mem.get("name") {
                            v.str(&format!("{p}.name"), Some(n), false);
                        }
                    }
                }
                _ => v.fail("kit.members", msg("libitem.v.kit_members_list", &[])),
            },
        }
    }
    let mut sub = Map::new();
    for f in ["version", "adopted", "changelog"] {
        if let Some(x) = k.get(f) {
            sub.insert(f.to_string(), x.clone());
        }
    }
    let (_, errors) = super::packver::validate_pack_version(&J::Object(sub), "kit");
    for e in errors {
        if let Some((path, text)) = e.split_once(": ") {
            v.fail(path, text.to_string());
        }
    }
}

// ---------------------------------------------------------------------------------------------------------- ports

/// 0.7 W3.19: `[{ name, system, direction, shape, size, h?, x, y, z, axis? }]` — the ports of an item or a variant.
pub(super) fn check_ports(p: &str, list: &J, v: &mut V) {
    let J::Array(list) = list else {
        return v.fail(p, msg("libitem.v.list", &[]));
    };
    if list.len() > VARIANT_PORTS {
        v.fail(p, msg("libitem.v.too_many_items", &[("n", VARIANT_PORTS.to_string())]));
    }
    let mut seen: HashSet<String> = HashSet::new();
    for (i, o) in list.iter().take(VARIANT_PORTS).enumerate() {
        let q = format!("{p}[{i}]");
        let Some(o) = v.obj(&q, Some(o)) else { continue };
        v.keys(&q, o, &["name", "system", "direction", "shape", "size", "h", "nominal", "x", "y", "z", "axis"]);
        for k in ["name", "system", "direction", "shape", "size"] {
            if !o.contains_key(k) {
                v.fail(&format!("{q}.{k}"), msg("libitem.v.required", &[]));
            }
        }
        if let Some(name) = o.get("name") {
            v.str(&format!("{q}.name"), Some(name), true);
            if let Some(s) = name.as_str() {
                if seen.contains(s) {
                    v.fail(&format!("{q}.name"), msg("libitem.v.duplicate", &[]));
                }
                seen.insert(s.to_string());
            }
        }
        if let Some(nom) = o.get("nominal")
            && !nom.as_str().is_some_and(|s| !crate::js::trim(s).is_empty() && len16(s) <= 20)
        {
            v.fail(&format!("{q}.nominal"), msg("libitem.v.port_nominal", &[]));
        }
        if o.contains_key("system") && !in_list(o.get("system"), &PORT_SYSTEMS) {
            v.fail(&format!("{q}.system"), msg("libitem.v.port_system", &[("list", PORT_SYSTEMS.join(", "))]));
        }
        if o.contains_key("direction") && !in_list(o.get("direction"), &PORT_DIRECTIONS) {
            v.fail(&format!("{q}.direction"), msg("libitem.v.port_direction", &[]));
        }
        if o.contains_key("shape") && !in_list(o.get("shape"), &PORT_SHAPES) {
            v.fail(&format!("{q}.shape"), msg("libitem.v.port_shape", &[]));
        }
        if o.contains_key("size") {
            v.num(&format!("{q}.size"), o.get("size"), -LIMIT_COORD, LIMIT_COORD, true, false);
        }
        if o.contains_key("h") {
            v.num(&format!("{q}.h"), o.get("h"), -LIMIT_COORD, LIMIT_COORD, true, false);
        } else if let Some(shape) = o.get("shape").and_then(J::as_str)
            && (shape == "rect" || shape == "oval")
        {
            v.fail(&format!("{q}.h"), msg("libitem.v.required", &[]));
        }
        for k in ["x", "y", "z"] {
            if !o.contains_key(k) {
                v.fail(&format!("{q}.{k}"), msg("libitem.v.required", &[]));
            } else {
                v.num(&format!("{q}.{k}"), o.get(k), -LIMIT_COORD, LIMIT_COORD, false, false);
            }
        }
        if let Some(axis) = o.get("axis") {
            let ok = match axis {
                J::Array(a) if a.len() == 3 => {
                    let c: Vec<f64> = a
                        .iter()
                        .map(|x| x.as_f64().filter(|v| v.is_finite() && v.abs() <= LIMIT_COORD))
                        .collect::<Option<Vec<f64>>>()
                        .unwrap_or_default();
                    c.len() == 3
                        && (c.first().copied().unwrap_or(0.0).powi(2)
                            + c.get(1).copied().unwrap_or(0.0).powi(2)
                            + c.get(2).copied().unwrap_or(0.0).powi(2))
                            > 0.0
                }
                _ => false,
            };
            if !ok {
                v.fail(&format!("{q}.axis"), msg("libitem.v.port_axis", &[]));
            }
        }
    }
}
