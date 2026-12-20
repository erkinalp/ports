//! code-template.js — the template form behind "Part from a code" (0.14 MW.454; DOM-free; errors are codes).
//! Ported so far: `KIND`, `TARGETS`, the limits, `checkTemplate(raw)` → `{ ok, template }` / `{ ok: false, error }`, and
//! `readTemplates(raw)` (up to `MAX_TEMPLATES` 40, names unique). `readCode` / `writeCode` / `readCodePart` wait on the
//! code reader; `flatFields` is still open.

use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::HashSet;

pub const KIND: &str = "part-code-template";
pub const TARGETS: [&str; 3] = ["standard", "generator", "partfile"];
pub const MAX_TEMPLATE: usize = 200000;
pub const MAX_FIELDS: usize = 60;
pub const MAX_OPTIONS: usize = 2000;
pub const MAX_CODE: usize = 200;
pub const MAX_DEPTH: usize = 3;
pub const MAX_TEMPLATES: usize = 40;
pub const MAX_JSON_PART: usize = 150000;
pub const MAX_SCRIPT: usize = 100000;

fn finite(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

fn is_str(v: Option<&Value>, max: usize) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| js::len16(s) <= max)
}

fn err_obj(code: &str, extra: Vec<(&str, Value)>) -> Value {
    let mut e = jv::Obj::new();
    e.insert("code".into(), code.into());
    for (k, v) in extra {
        e.insert(k.into(), v);
    }
    Value::Object(e)
}

fn fail(err: Value) -> Value {
    jv::obj(vec![("ok", false.into()), ("error", err)])
}

/// `/^[A-Za-z_][A-Za-z0-9_.-]{0,39}$/`.
fn sets_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 40
        && (b[0].is_ascii_alphabetic() || b[0] == b'_')
        && b[1..].iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

/// `/^[a-z0-9-]+$/`.
fn slug_ok(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

struct State {
    n: usize,
}

fn field_at(code: &str, index: usize) -> Value {
    err_obj(code, vec![("field", jv::unum(index))])
}

fn clean_field(raw: &Value, depth: usize, state: &mut State) -> Result<Value, Value> {
    if !raw.is_object() {
        return Err(err_obj("field_shape", vec![("field", jv::unum(state.n))]));
    }
    state.n += 1;
    if state.n > MAX_FIELDS {
        return Err(err_obj("too_many_fields", vec![("max", jv::unum(MAX_FIELDS))]));
    }
    let index = state.n - 1;
    match raw.get("kind").and_then(Value::as_str) {
        Some("text") => {
            let ok = raw.get("text").and_then(Value::as_str).is_some_and(|s| js::len16(s) <= 80 && !s.is_empty());
            if !ok {
                return Err(field_at("bad_text", index));
            }
            Ok(jv::obj(vec![("kind", "text".into()), ("text", raw.get("text").cloned().unwrap_or(Value::Null))]))
        }
        Some("number") => {
            let Some(sets) = raw.get("sets").and_then(Value::as_str).filter(|s| sets_ok(s)) else {
                return Err(field_at("bad_sets", index));
            };
            let mut f = jv::obj(vec![("kind", "number".into()), ("sets", sets.into())]);
            for k in ["min", "max", "step", "scale"] {
                let Some(v) = raw.get(k) else { continue };
                let Some(x) = finite(Some(v)) else {
                    return Err(err_obj("bad_number_option", vec![("option", k.into()), ("field", jv::unum(index))]));
                };
                if (k == "step" || k == "scale") && x <= 0.0 {
                    return Err(err_obj("bad_number_option", vec![("option", k.into()), ("field", jv::unum(index))]));
                }
                jv::set(&mut f, k, v.clone());
            }
            let (mn, mx) = (finite(raw.get("min")), finite(raw.get("max")));
            if let (Some(a), Some(b)) = (mn, mx)
                && a > b
            {
                return Err(err_obj("bad_number_option", vec![("option", "min".into()), ("field", jv::unum(index))]));
            }
            for k in ["decimals", "digits"] {
                let Some(v) = raw.get(k) else { continue };
                let n = finite(Some(v));
                if !n.is_some_and(|x| x.fract() == 0.0 && (0.0..=12.0).contains(&x)) {
                    return Err(err_obj("bad_number_option", vec![("option", k.into()), ("field", jv::unum(index))]));
                }
                jv::set(&mut f, k, v.clone());
            }
            if let Some(u) = raw.get("unit") {
                if !is_str(Some(u), 12) {
                    return Err(err_obj("bad_number_option", vec![("option", "unit".into()), ("field", jv::unum(index))]));
                }
                jv::set(&mut f, "unit", u.clone());
            }
            Ok(f)
        }
        Some("choice") => {
            let Some(sets) = raw.get("sets").and_then(Value::as_str).filter(|s| sets_ok(s)) else {
                return Err(field_at("bad_sets", index));
            };
            let Some(opts) = raw.get("options").and_then(Value::as_array).filter(|a| !a.is_empty() && a.len() <= MAX_OPTIONS) else {
                return Err(field_at("bad_options", index));
            };
            let mut options: Vec<Value> = Vec::new();
            let mut seen: HashSet<String> = HashSet::new();
            for o in opts {
                let code_ok = o.get("code").and_then(Value::as_str).is_some_and(|c| js::len16(c) <= 40 && !c.is_empty());
                let val_ok = o.get("value").is_some_and(|v| v.is_string() || finite(Some(v)).is_some());
                if !code_ok || !val_ok {
                    return Err(field_at("bad_options", index));
                }
                let code = o.get("code").and_then(Value::as_str).unwrap_or("");
                if !seen.insert(code.to_string()) {
                    return Err(err_obj("dup_code", vec![("code_text", code.into()), ("field", jv::unum(index))]));
                }
                options.push(jv::obj(vec![
                    ("code", o.get("code").cloned().unwrap_or(Value::Null)),
                    ("value", o.get("value").cloned().unwrap_or(Value::Null)),
                ]));
            }
            Ok(jv::obj(vec![("kind", "choice".into()), ("sets", sets.into()), ("options", Value::Array(options))]))
        }
        Some("group") => {
            let Some(list) = raw.get("fields").and_then(Value::as_array).filter(|a| !a.is_empty()) else {
                return Err(field_at("bad_group", index));
            };
            if depth >= MAX_DEPTH {
                return Err(field_at("bad_group", index));
            }
            let mut fields: Vec<Value> = Vec::new();
            for r in list {
                fields.push(clean_field(r, depth + 1, state)?);
            }
            let optional = !matches!(raw.get("optional"), Some(Value::Bool(false)));
            Ok(jv::obj(vec![("kind", "group".into()), ("optional", optional.into()), ("fields", Value::Array(fields))]))
        }
        _ => Err(field_at("bad_kind", index)),
    }
}

/// `checkTemplate(raw)`: a template from untrusted text or an object, cleaned; or the first thing wrong as a code.
pub fn check_template(raw: &Value) -> Value {
    let j: Value;
    if let Value::String(s) = raw {
        if js::len16(s) > MAX_TEMPLATE {
            return fail(err_obj("too_big", vec![]));
        }
        match serde_json::from_str::<Value>(s) {
            Ok(v) => j = v,
            Err(_) => return fail(err_obj("not_json", vec![])),
        }
    } else {
        j = raw.clone();
    }
    if !j.is_object() {
        return fail(err_obj("shape", vec![]));
    }
    if let Some(c) = j.get("cadcraft")
        && c.as_str() != Some(KIND)
    {
        return fail(err_obj("not_template", vec![]));
    }
    if let Some(v) = j.get("v")
        && !(v.is_number() && v.as_f64() == Some(1.0))
    {
        return fail(err_obj("version", vec![]));
    }
    let name = match j.get("name").and_then(Value::as_str).filter(|s| js::len16(s) <= 60 && !js::trim(s).is_empty()) {
        Some(n) => js::trim(n),
        None => return fail(err_obj("no_name", vec![])),
    };
    let Some(tg) = j.get("target").filter(|t| t.is_object()) else {
        return fail(err_obj("bad_target", vec![]));
    };
    let Some(kind) = tg.get("kind").and_then(Value::as_str).filter(|k| TARGETS.contains(k)) else {
        return fail(err_obj("bad_target", vec![]));
    };
    let mut target = jv::obj(vec![("kind", kind.into())]);
    match kind {
        "standard" => {
            let Ok(family) =
                tg.get("family").and_then(Value::as_str).filter(|f| js::len16(f) <= 30 && slug_ok(f)).map(str::to_string).ok_or(())
            else {
                return fail(err_obj("bad_target", vec![]));
            };
            jv::set(&mut target, "family", family.into());
        }
        "generator" => {
            let mut has = false;
            if let Some(g) = tg.get("generator") {
                let ok = g.as_str().is_some_and(|s| js::len16(s) <= 40 && slug_ok(s));
                if !ok {
                    return fail(err_obj("bad_target", vec![]));
                }
                jv::set(&mut target, "generator", g.clone());
                has = true;
            }
            if let Some(sc) = tg.get("script") {
                let text_ok = sc.is_object() && is_str(sc.get("text"), MAX_SCRIPT);
                let lang_ok = match sc.get("lang") {
                    Some(l) => l.as_str() == Some("craft"),
                    None => true,
                };
                if !text_ok || !lang_ok {
                    return fail(err_obj("bad_target", vec![]));
                }
                jv::set(
                    &mut target,
                    "script",
                    jv::obj(vec![("lang", "craft".into()), ("text", sc.get("text").cloned().unwrap_or(Value::Null))]),
                );
                has = true;
            }
            if !has {
                return fail(err_obj("bad_target", vec![]));
            }
        }
        "partfile" => {
            if let Some(f) = tg.get("file") {
                if !is_str(Some(f), 200) {
                    return fail(err_obj("bad_target", vec![]));
                }
                jv::set(&mut target, "file", f.clone());
            }
            if let Some(p) = tg.get("part") {
                let pt: Option<String> = if let Some(s) = p.as_str() {
                    Some(s.to_string())
                } else if jv::truthy(Some(p)) && (p.is_object() || p.is_array()) {
                    Some(jv::stringify(p))
                } else {
                    None
                };
                let Some(pt) = pt.filter(|s| js::len16(s) <= MAX_JSON_PART) else {
                    return fail(err_obj("bad_target", vec![]));
                };
                jv::set(&mut target, "part", pt.into());
            }
        }
        _ => return fail(err_obj("bad_target", vec![])),
    }
    let Some(list) = j.get("fields").and_then(Value::as_array).filter(|a| !a.is_empty()) else {
        return fail(err_obj("no_fields", vec![]));
    };
    let mut state = State { n: 0 };
    let mut fields: Vec<Value> = Vec::new();
    for r in list {
        match clean_field(r, 0, &mut state) {
            Ok(f) => fields.push(f),
            Err(e) => return fail(e),
        }
    }
    let template = jv::obj(vec![
        ("cadcraft", KIND.into()),
        ("v", jv::unum(1)),
        ("name", name.into()),
        ("target", target),
        ("spaces", if j.get("spaces").and_then(Value::as_str) == Some("strict") { "strict".into() } else { "flex".into() }),
        ("caseSensitive", matches!(j.get("caseSensitive"), Some(Value::Bool(true))).into()),
        ("fields", Value::Array(fields)),
    ]);
    jv::obj(vec![("ok", true.into()), ("template", template)])
}

/// `readTemplates(raw)`: the templates of an untrusted list (up to 40, names unique), each cleaned.
pub fn read_templates(raw: Option<&Value>) -> Vec<Value> {
    let Some(arr) = raw.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for r in arr.iter().take(MAX_TEMPLATES) {
        let c = check_template(r);
        if matches!(c.get("ok"), Some(Value::Bool(true)))
            && let Some(t) = c.get("template")
            && let Some(name) = t.get("name").and_then(Value::as_str)
            && seen.insert(name.to_string())
        {
            out.push(t.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }

    fn base(extra: Value) -> Value {
        let mut m = json!({"name": "T", "target": {"kind": "standard", "family": "bolt"}, "fields": [{"kind": "text", "text": "M"}]})
            .as_object()
            .unwrap()
            .clone();
        if let Some(e) = extra.as_object() {
            for (k, v) in e {
                m.insert(k.clone(), v.clone());
            }
        }
        Value::Object(m)
    }
    fn b(extra: Value) -> Value {
        base(extra)
    }
    fn chk(v: &Value) -> Value {
        check_template(v)
    }

    #[test]
    fn code_templates_match_the_js_under_node() {
        // the hashes of `node tests/asm_code_template_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        check(
            "consts",
            &jv::obj(vec![
                ("KIND", KIND.into()),
                ("TARGETS", Value::Array(TARGETS.iter().map(|s| (*s).into()).collect())),
                ("MAX_TEMPLATE", jv::unum(MAX_TEMPLATE)),
                ("MAX_FIELDS", jv::unum(MAX_FIELDS)),
                ("MAX_OPTIONS", jv::unum(MAX_OPTIONS)),
                ("MAX_CODE", jv::unum(MAX_CODE)),
                ("MAX_DEPTH", jv::unum(MAX_DEPTH)),
                ("MAX_TEMPLATES", jv::unum(MAX_TEMPLATES)),
            ]),
            "8914eb0019907e6d",
        );
        let top = Value::Array(vec![
            chk(&json!("x")),
            chk(&json!(" ".repeat(200001))),
            chk(&json!("not json")),
            chk(&json!("null")),
            chk(&json!("[]")),
            chk(&json!("\"x\"")),
            chk(&json!("123")),
            chk(&Value::Null),
            chk(&Value::Null),
            chk(&json!([])),
            chk(&json!("x")),
            chk(&json!(0)),
            chk(&json!({})),
            chk(&base(json!({}))),
            chk(&base(json!({"cadcraft": "other"}))),
            chk(&base(json!({"cadcraft": "part-code-template", "v": 2}))),
            chk(&base(json!({"v": 1}))),
            chk(&base(json!({"name": null}))),
            chk(&base(json!({"name": ""}))),
            chk(&base(json!({"name": "   "}))),
            chk(&base(json!({"name": "x".repeat(61)}))),
            chk(&base(json!({"target": null}))),
            chk(&base(json!({"target": {}}))),
            chk(&base(json!({"target": {"kind": "other"}}))),
            chk(&base(json!({"target": []}))),
            chk(&base(json!({"target": {"kind": "standard"}}))),
            chk(&base(json!({"target": {"kind": "standard", "family": "Bolt"}}))),
            chk(&base(json!({"target": {"kind": "standard", "family": ""}}))),
            chk(&base(json!({"target": {"kind": "standard", "family": "x".repeat(31)}}))),
            chk(&base(json!({"target": {"kind": "generator"}}))),
            chk(&base(json!({"target": {"kind": "generator", "generator": "bad_x"}}))),
            chk(&base(json!({"target": {"kind": "generator", "generator": "gear-gen"}}))),
            chk(&base(json!({"target": {"kind": "generator", "script": null}}))),
            chk(&base(json!({"target": {"kind": "generator", "script": {"text": 5}}}))),
            chk(&base(json!({"target": {"kind": "generator", "script": {"text": "x", "lang": "js"}}}))),
            chk(&base(json!({"target": {"kind": "generator", "script": {"text": "x"}}}))),
            chk(&base(json!({"target": {"kind": "generator", "script": {"text": "x", "lang": "craft"}, "generator": "g"}}))),
            chk(&base(json!({"target": {"kind": "generator", "script": {"text": "x".repeat(100001)}}}))),
            chk(&base(json!({"target": {"kind": "partfile"}}))),
            chk(&base(json!({"target": {"kind": "partfile", "file": "x".repeat(201)}}))),
            chk(&base(json!({"target": {"kind": "partfile", "file": "a.cadpart"}}))),
            chk(&base(json!({"target": {"kind": "partfile", "part": {"a": 1, "b": [2, 3]}}}))),
            chk(&base(json!({"target": {"kind": "partfile", "part": "part text"}}))),
            chk(&base(json!({"target": {"kind": "partfile", "part": 5}}))),
            chk(&base(json!({"target": {"kind": "partfile", "part": "x".repeat(150001)}}))),
            chk(&base(json!({"fields": null}))),
            chk(&base(json!({"fields": []}))),
            chk(&base(json!({"fields": {}}))),
            chk(&json!(
                "{\"name\":\"T\",\"target\":{\"kind\":\"standard\",\"family\":\"bolt\"},\"fields\":[{\"kind\":\"text\",\"text\":\"M\"}]}"
            )),
        ]);
        check("top", &top, "faf3b4887ce11694");

        let fld = |f: Value| chk(&base(json!({"fields": [f]})));
        let fields = jv::obj(vec![
            (
                "shape",
                Value::Array(vec![
                    fld(json!(null)),
                    fld(json!([])),
                    fld(json!(5)),
                    fld(json!("x")),
                    fld(json!({})),
                    fld(json!({"kind": "other"})),
                    fld(json!({"kind": "text"})),
                    fld(json!({"kind": "text", "text": ""})),
                    fld(json!({"kind": "text", "text": "x".repeat(81)})),
                    fld(json!({"kind": "text", "text": "ok"})),
                ]),
            ),
            (
                "number",
                Value::Array(vec![
                    fld(json!({"kind": "number", "sets": "1bad"})),
                    fld(json!({"kind": "number", "sets": "x".repeat(41)})),
                    fld(json!({"kind": "number", "sets": "a"})),
                    fld(json!({"kind": "number", "sets": "a", "min": "x"})),
                    fld(json!({"kind": "number", "sets": "a", "max": true})),
                    fld(json!({"kind": "number", "sets": "a", "step": 0})),
                    fld(json!({"kind": "number", "sets": "a", "scale": -1})),
                    fld(json!({"kind": "number", "sets": "a", "min": 5, "max": 2})),
                    fld(json!({"kind": "number", "sets": "a", "decimals": 13})),
                    fld(json!({"kind": "number", "sets": "a", "digits": -1})),
                    fld(json!({"kind": "number", "sets": "a", "decimals": 1.5})),
                    fld(json!({"kind": "number", "sets": "a", "unit": "x".repeat(13)})),
                    fld(json!({"kind": "number", "sets": "a", "unit": null})),
                    fld(json!({"kind": "number", "sets": "a", "unit": ""})),
                    fld(
                        json!({"kind": "number", "sets": "a", "min": 0, "max": 10, "step": 0.5, "scale": 2, "decimals": 3, "digits": 4, "unit": "mm"}),
                    ),
                    fld(json!({"kind": "number", "sets": "_A.b-9", "min": -1, "max": 0})),
                    fld(json!({"kind": "number", "sets": "a", "decimals": 0, "digits": 12})),
                ]),
            ),
            (
                "choice",
                Value::Array(vec![
                    fld(json!({"kind": "choice", "sets": "a"})),
                    fld(json!({"kind": "choice", "sets": "a", "options": []})),
                    fld(json!({"kind": "choice", "sets": "a", "options": {}})),
                    fld(json!({"kind": "choice", "sets": "a", "options": [{"code": "M", "value": 6}]})),
                    fld(json!({"kind": "choice", "sets": "a", "options": [{"code": "", "value": 6}]})),
                    fld(json!({"kind": "choice", "sets": "a", "options": [{"code": "M", "value": true}]})),
                    fld(json!({"kind": "choice", "sets": "a", "options": [{"code": "M", "value": null}]})),
                    fld(json!({"kind": "choice", "sets": "a", "options": [{"code": "M", "value": 6}, {"code": "M", "value": 8}]})),
                    fld(json!({"kind": "choice", "sets": "a", "options": [null]})),
                    fld(
                        json!({"kind": "choice", "sets": "a", "options": [{"code": "M", "value": 6}, {"code": "MF", "value": "f"}, {"code": "X", "value": 0}]}),
                    ),
                ]),
            ),
            (
                "group",
                Value::Array(vec![
                    fld(json!({"kind": "group"})),
                    fld(json!({"kind": "group", "fields": []})),
                    fld(json!({"kind": "group", "fields": [{"kind": "text", "text": "a"}]})),
                    fld(
                        json!({"kind": "group", "optional": false, "fields": [{"kind": "text", "text": "a"}, {"kind": "number", "sets": "n"}]}),
                    ),
                    fld(
                        json!({"kind": "group", "fields": [{"kind": "group", "fields": [{"kind": "group", "fields": [{"kind": "group", "fields": [{"kind": "text", "text": "deep"}]}]}]}]}),
                    ),
                    fld(
                        json!({"kind": "group", "fields": [{"kind": "group", "fields": [{"kind": "text", "text": "b"}]}, {"kind": "group", "fields": [{"kind": "group", "fields": [{"kind": "text", "text": "c"}]}]}]}),
                    ),
                ]),
            ),
            ("tooMany", chk(&base(json!({"fields": (0..61).map(|_| json!({"kind": "text", "text": "x"})).collect::<Vec<_>>()})))),
            (
                "text60",
                chk(&base(json!({"fields": (0..60).map(|_| json!({"kind": "text", "text": "x"})).collect::<Vec<_>>()})))
                    .get("ok")
                    .cloned()
                    .unwrap_or(Value::Null),
            ),
            ("nestedShape", fld(json!({"kind": "group", "fields": [{"kind": "number", "sets": "a"}, null]}))),
        ]);
        check("fields", &fields, "298b76e3d4928009");

        let t1 = base(json!({"name": "  Bolt M  ", "spaces": "strict", "caseSensitive": true,
            "target": {"kind": "generator", "generator": "g", "script": {"text": "x", "lang": "craft"}},
            "fields": [{"kind": "group", "optional": true, "fields": [{"kind": "text", "text": "M"}, {"kind": "number", "sets": "d", "min": 1, "max": 10}]}]}));
        let read = Value::Array(vec![
            Value::Array(read_templates(None)),
            Value::Array(read_templates(Some(&json!({})))),
            Value::Array(read_templates(Some(&json!([])))),
            Value::Array(read_templates(Some(&json!([t1.clone(), base(json!({"name": "T"})), {"name": "Bad"}, t1.clone(),
                {"name": "T", "target": {"kind": "standard", "family": "nut"}, "fields": [{"kind": "text", "text": "M"}]}])))),
            Value::Array(read_templates(Some(&json!((0..45).map(|n| base(json!({"name": format!("N{n}")}))).collect::<Vec<_>>())))),
            Value::Array(read_templates(Some(&json!([
                "x",
                5,
                null,
                "{\"name\":\"S\",\"target\":{\"kind\":\"partfile\"},\"fields\":[{\"kind\":\"text\",\"text\":\"q\"}]}"
            ])))),
        ]);
        check("readTemplates", &read, "20b7d43df33d95d3");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
