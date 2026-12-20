//! code-template.js — the template form behind "Part from a code" (0.14 MW.454; DOM-free; errors are codes).
//! Ported: `KIND`, `TARGETS`, the limits, `checkTemplate(raw)` → `{ ok, template }` / `{ ok: false, error }`,
//! `readTemplates(raw)` (up to `MAX_TEMPLATES` 40, names unique), `flatFields`, `readCode(template, code)`,
//! `writeCode(template, values)`, `matchCode(templates, code)` and `readCodePart(raw)`.

use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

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

// ---------------------------------------------------------------- reading and writing a code

/// `/^[\\s\\u{feff}]/`-style whitespace for the template's fixed text and the WS rule.
fn is_ws(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

fn split_ws_pieces(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_ws: Option<bool> = None;
    for c in s.chars() {
        let w = is_ws(c);
        match cur_ws {
            Some(w0) if w0 == w => cur.push(c),
            Some(_) => {
                out.push(std::mem::take(&mut cur));
                cur.push(c);
                cur_ws = Some(w);
            }
            None => {
                cur.push(c);
                cur_ws = Some(w);
            }
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn same_text(a: &str, b: &str, cs: bool) -> bool {
    if cs { a == b } else { js::lower(a) == js::lower(b) }
}

fn fix(v: f64) -> f64 {
    if v == 0.0 {
        return v;
    }
    format!("{v:.11e}").parse::<f64>().unwrap_or(v)
}

/// `flatFields(tpl)`: every field in reading order (a group, then its fields).
pub fn flat_fields(tpl: &Value) -> Vec<Value> {
    fn walk(list: &[Value], out: &mut Vec<Value>) {
        for f in list {
            out.push(f.clone());
            if f.get("kind").and_then(Value::as_str) == Some("group")
                && let Some(sub) = f.get("fields").and_then(Value::as_array)
            {
                walk(sub, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Some(list) = tpl.get("fields").and_then(Value::as_array) {
        walk(list, &mut out);
    }
    out
}

fn flat_index(tpl: &Value) -> HashMap<Vec<usize>, usize> {
    fn walk(list: &[Value], prefix: &mut Vec<usize>, m: &mut HashMap<Vec<usize>, usize>, n: &mut usize) {
        for (i, f) in list.iter().enumerate() {
            prefix.push(i);
            m.insert(prefix.clone(), *n);
            *n += 1;
            if f.get("kind").and_then(Value::as_str) == Some("group")
                && let Some(sub) = f.get("fields").and_then(Value::as_array)
            {
                walk(sub, prefix, m, n);
            }
            prefix.pop();
        }
    }
    let mut m = HashMap::new();
    if let Some(list) = tpl.get("fields").and_then(Value::as_array) {
        let mut n = 0;
        walk(list, &mut Vec::new(), &mut m, &mut n);
    }
    m
}

fn select_tpl(template: &Value) -> Value {
    if template.get("cadcraft").and_then(Value::as_str) == Some(KIND) {
        return template.clone();
    }
    let c = check_template(template);
    if matches!(c.get("ok"), Some(Value::Bool(true))) {
        c.get("template").cloned().unwrap_or_else(|| template.clone())
    } else {
        template.clone()
    }
}

struct RCtx {
    chars: Vec<char>,
    u16_at: Vec<usize>,
    idx: HashMap<Vec<usize>, usize>,
    cs: bool,
    flex: bool,
    fail_at: i64,
    fail_err: Option<Value>,
}

impl RCtx {
    fn u16(&self, pos: usize) -> usize {
        let p = pos.min(self.u16_at.len().saturating_sub(1));
        self.u16_at.get(p).copied().unwrap_or(0)
    }
    fn slice(&self, a: usize, b: usize) -> String {
        let a = a.min(self.chars.len());
        let b = b.min(self.chars.len());
        if b <= a { String::new() } else { self.chars[a..b].iter().collect() }
    }
    fn note(&mut self, pos: usize, mut err: Value) {
        let at = self.u16(pos);
        if at as i64 >= self.fail_at {
            jv::set(&mut err, "at", jv::unum(at));
            self.fail_at = at as i64;
            self.fail_err = Some(err);
        }
    }
}

#[derive(Clone)]
struct Frame<'a> {
    fields: &'a [Value],
    i: usize,
    path: Vec<usize>,
}

type SeqRes = (usize, Value, Vec<Value>);

fn num_prefix(chars: &[char]) -> Option<(String, usize)> {
    let mut i = 0usize;
    if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
        i += 1;
    }
    let db = {
        let mut n = 0usize;
        while i + n < chars.len() && chars[i + n].is_ascii_digit() {
            n += 1;
        }
        n
    };
    if db > 0 {
        let mut j = i + db;
        let mut end = j;
        if j < chars.len() && chars[j] == '.' {
            let mut da = 0usize;
            while j + 1 + da < chars.len() && chars[j + 1 + da].is_ascii_digit() {
                da += 1;
            }
            if da > 0 {
                end = j + 1 + da;
            }
        }
        j = end;
        let s: String = chars[..j].iter().collect();
        Some((s, j))
    } else if i < chars.len() && chars[i] == '.' {
        let mut da = 0usize;
        while i + 1 + da < chars.len() && chars[i + 1 + da].is_ascii_digit() {
            da += 1;
        }
        if da > 0 {
            let j = i + 1 + da;
            let s: String = chars[..j].iter().collect();
            Some((s, j))
        } else {
            None
        }
    } else {
        None
    }
}

fn seq<'a>(ctx: &mut RCtx, frames: &mut Vec<Frame<'a>>, pos: usize, vals: Value, parts: Vec<Value>) -> Option<SeqRes> {
    loop {
        let (fields_slice, fi, path) = {
            let Some(top) = frames.last_mut() else {
                if pos != ctx.chars.len() {
                    ctx.note(pos, err_obj("extra_text", vec![("field", jv::num(-1.0))]));
                    return None;
                }
                return Some((pos, vals, parts));
            };
            if top.i >= top.fields.len() {
                frames.pop();
                continue;
            }
            let fi = top.i;
            top.i += 1;
            let mut p = top.path.clone();
            p.push(fi);
            (top.fields, fi, p)
        };
        let f: &'a Value = &fields_slice[fi];
        let index = *ctx.idx.get(&path)?;
        let kind = f.get("kind").and_then(Value::as_str).unwrap_or("");
        match kind {
            "text" => {
                let expected = f.get("text").cloned().unwrap_or(Value::Null);
                let expected_s = expected.as_str().unwrap_or("").to_string();
                let mut p = pos;
                for piece in split_ws_pieces(&expected_s) {
                    if piece.chars().all(is_ws) && ctx.flex {
                        let n = ctx.chars[p.min(ctx.chars.len())..].iter().take_while(|c| is_ws(**c)).count();
                        if n == 0 {
                            ctx.note(p, err_obj("expect_text", vec![("field", jv::unum(index)), ("expected", expected.clone())]));
                            return None;
                        }
                        p += n;
                    } else {
                        let plen = piece.chars().count();
                        let got = ctx.slice(p, p + plen);
                        if got.chars().count() != plen || !same_text(&got, &piece, ctx.cs) {
                            ctx.note(p, err_obj("expect_text", vec![("field", jv::unum(index)), ("expected", expected.clone())]));
                            return None;
                        }
                        p += plen;
                    }
                }
                let text_slice = ctx.slice(pos, p);
                let mut parts2 = parts;
                parts2.push(jv::obj(vec![("index", jv::unum(index)), ("kind", "text".into()), ("text", text_slice.into())]));
                return seq(ctx, frames, p, vals, parts2);
            }
            "number" => {
                let slice: Vec<char> = ctx.chars[pos.min(ctx.chars.len())..].to_vec();
                let Some((m, mlen)) = num_prefix(&slice) else {
                    ctx.note(
                        pos,
                        err_obj("bad_number", vec![("field", jv::unum(index)), ("sets", f.get("sets").cloned().unwrap_or(Value::Null))]),
                    );
                    return None;
                };
                let scale = jv::as_num(f.get("scale")).unwrap_or(1.0);
                let parsed: f64 = m.parse::<f64>().unwrap_or(f64::NAN);
                let value = fix(parsed * scale);
                let min = f.get("min").and_then(Value::as_f64);
                let max = f.get("max").and_then(Value::as_f64);
                if (min.is_some_and(|mn| value < mn)) || (max.is_some_and(|mx| value > mx)) {
                    ctx.note(
                        pos,
                        err_obj(
                            "out_of_range",
                            vec![
                                ("field", jv::unum(index)),
                                ("sets", f.get("sets").cloned().unwrap_or(Value::Null)),
                                ("min", f.get("min").cloned().unwrap_or(Value::Null)),
                                ("max", f.get("max").cloned().unwrap_or(Value::Null)),
                                ("value", jv::num(value)),
                            ],
                        ),
                    );
                    return None;
                }
                if let Some(step) = f.get("step").and_then(Value::as_f64) {
                    let mn = min.unwrap_or(0.0);
                    let q = (value - mn) / step;
                    if (q - js::round(q)).abs() > 1e-9 {
                        ctx.note(
                            pos,
                            err_obj(
                                "bad_step",
                                vec![
                                    ("field", jv::unum(index)),
                                    ("sets", f.get("sets").cloned().unwrap_or(Value::Null)),
                                    ("min", min.map_or(jv::num(0.0), jv::num)),
                                    ("step", jv::num(step)),
                                    ("value", jv::num(value)),
                                ],
                            ),
                        );
                        return None;
                    }
                }
                let sets = f.get("sets").and_then(Value::as_str).unwrap_or("").to_string();
                let mut vals2 = vals;
                jv::set(&mut vals2, &sets, jv::num(value));
                let mut parts2 = parts;
                parts2.push(jv::obj(vec![
                    ("index", jv::unum(index)),
                    ("kind", "number".into()),
                    ("sets", f.get("sets").cloned().unwrap_or(Value::Null)),
                    ("text", m.into()),
                    ("value", jv::num(value)),
                ]));
                return seq(ctx, frames, pos + mlen, vals2, parts2);
            }
            "choice" => {
                let options = jv::arr(f.get("options"));
                let mut fits: Vec<&Value> = options
                    .iter()
                    .filter(|o| {
                        let code = o.get("code").and_then(Value::as_str).unwrap_or("");
                        let clen = code.chars().count();
                        let got = ctx.slice(pos, pos + clen);
                        got.chars().count() == clen && same_text(&got, code, ctx.cs)
                    })
                    .collect();
                fits.sort_by(|a, b| {
                    let la = js::len16(a.get("code").and_then(Value::as_str).unwrap_or(""));
                    let lb = js::len16(b.get("code").and_then(Value::as_str).unwrap_or(""));
                    lb.cmp(&la)
                });
                if fits.is_empty() {
                    let allowed: Vec<Value> = options.iter().map(|o| o.get("code").cloned().unwrap_or(Value::Null)).collect();
                    ctx.note(
                        pos,
                        err_obj(
                            "bad_choice",
                            vec![
                                ("field", jv::unum(index)),
                                ("sets", f.get("sets").cloned().unwrap_or(Value::Null)),
                                ("allowed", Value::Array(allowed)),
                            ],
                        ),
                    );
                    return None;
                }
                for o in fits {
                    let code = o.get("code").and_then(Value::as_str).unwrap_or("").to_string();
                    let clen = code.chars().count();
                    let sets = f.get("sets").and_then(Value::as_str).unwrap_or("").to_string();
                    let mut vals2 = vals.clone();
                    jv::set(&mut vals2, &sets, o.get("value").cloned().unwrap_or(Value::Null));
                    let mut parts2 = parts.clone();
                    let text_slice = ctx.slice(pos, pos + clen);
                    parts2.push(jv::obj(vec![
                        ("index", jv::unum(index)),
                        ("kind", "choice".into()),
                        ("sets", f.get("sets").cloned().unwrap_or(Value::Null)),
                        ("text", text_slice.into()),
                        ("value", o.get("value").cloned().unwrap_or(Value::Null)),
                    ]));
                    let mut trial = frames.clone();
                    if let Some(r) = seq(ctx, &mut trial, pos + clen, vals2, parts2) {
                        return Some(r);
                    }
                }
                return None;
            }
            "group" => {
                let child: &'a [Value] = f.get("fields").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
                let mut trial = frames.clone();
                trial.push(Frame { fields: child, i: 0, path: path.clone() });
                let mut parts_w = parts.clone();
                parts_w.push(jv::obj(vec![("index", jv::unum(index)), ("kind", "group".into()), ("present", true.into())]));
                if let Some(r) = seq(ctx, &mut trial, pos, vals.clone(), parts_w) {
                    return Some(r);
                }
                if jv::truthy(f.get("optional")) {
                    let mut parts_wo = parts;
                    parts_wo.push(jv::obj(vec![("index", jv::unum(index)), ("kind", "group".into()), ("present", false.into())]));
                    return seq(ctx, frames, pos, vals, parts_wo);
                }
                return None;
            }
            _ => return None,
        }
    }
}

fn bad_extra(field: f64, at: usize) -> Value {
    jv::obj(vec![
        ("ok", false.into()),
        ("error", jv::obj(vec![("code", "extra_text".into()), ("field", jv::num(field)), ("at", jv::unum(at))])),
    ])
}

/// `readCode(template, code)` → `{ ok: true, values, fields }` or `{ ok: false, error }`.
pub fn read_code(template: &Value, code: &Value) -> Value {
    let tpl = select_tpl(template);
    let text0 = js::str_of(Some(code));
    if js::len16(&text0) > MAX_CODE * 4 {
        return bad_extra(-1.0, MAX_CODE);
    }
    let text = if tpl.get("spaces").and_then(Value::as_str) == Some("strict") { text0 } else { js::trim(&text0).to_string() };
    if text.is_empty() {
        return jv::obj(vec![
            ("ok", false.into()),
            ("error", jv::obj(vec![("code", "empty".into()), ("field", jv::unum(0)), ("at", jv::unum(0))])),
        ]);
    }
    let chars: Vec<char> = text.chars().collect();
    let mut u16_at: Vec<usize> = Vec::with_capacity(chars.len() + 1);
    let mut acc = 0usize;
    u16_at.push(0);
    for c in &chars {
        acc += c.len_utf16();
        u16_at.push(acc);
    }
    let flex = tpl.get("spaces").and_then(Value::as_str) != Some("strict");
    let cs = matches!(tpl.get("caseSensitive"), Some(Value::Bool(true)));
    let idx = flat_index(&tpl);
    let mut ctx = RCtx { chars, u16_at, idx, cs, flex, fail_at: -1, fail_err: None };
    let mut frames =
        vec![Frame { fields: tpl.get("fields").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]), i: 0, path: Vec::new() }];
    let vals = Value::Object(jv::Obj::new());
    match seq(&mut ctx, &mut frames, 0, vals, Vec::new()) {
        Some((_, v, p)) => jv::obj(vec![("ok", true.into()), ("values", v), ("fields", Value::Array(p))]),
        None => {
            let err = ctx.fail_err.unwrap_or_else(|| jv::obj(vec![("code", "empty".into()), ("field", jv::unum(0)), ("at", jv::unum(0))]));
            jv::obj(vec![("ok", false.into()), ("error", err)])
        }
    }
}

fn js_strict_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(Value::Number(x)), Some(Value::Number(y))) => x.as_f64() == y.as_f64(),
        (Some(Value::String(x)), Some(Value::String(y))) => x == y,
        (Some(Value::Bool(x)), Some(Value::Bool(y))) => x == y,
        (Some(Value::Null), Some(Value::Null)) => true,
        _ => false,
    }
}

fn number_text(f: &Value, value: f64) -> String {
    let scale = jv::as_num(f.get("scale")).unwrap_or(1.0);
    let raw = fix(value / scale);
    let mut s = match f.get("decimals").and_then(Value::as_f64) {
        Some(d) => format!("{:.*}", d.max(0.0) as usize, raw),
        None => js::string_of(Some(&jv::num(raw))),
    };
    if let Some(digits) = f.get("digits").and_then(Value::as_f64).filter(|d| *d != 0.0) {
        let digits = digits.max(0.0) as usize;
        let neg = s.starts_with('-');
        let body = if neg { &s[1..] } else { s.as_str() };
        let (ip, dp) = match body.split_once('.') {
            Some((i, d)) => (i, Some(d)),
            None => (body, None),
        };
        let padded = format!("{}{}", "0".repeat(digits.saturating_sub(ip.len())), ip);
        s = format!("{}{}{}", if neg { "-" } else { "" }, padded, dp.map(|d| format!(".{d}")).unwrap_or_default());
    }
    s
}

fn has_value(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}

fn collect_sets(fields: &[Value], out: &mut Vec<String>) {
    for f in fields {
        if f.get("kind").and_then(Value::as_str) == Some("group") {
            if let Some(sub) = f.get("fields").and_then(Value::as_array) {
                collect_sets(sub, out);
            }
        } else if let Some(s) = f.get("sets").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            out.push(s.to_string());
        }
    }
}

struct WCtx<'a> {
    idx: &'a HashMap<Vec<usize>, usize>,
    values: &'a Value,
    err: Option<Value>,
}

fn emit(w: &mut WCtx, fields: &[Value], prefix: &mut Vec<usize>) -> String {
    let mut out = String::new();
    for (fi, f) in fields.iter().enumerate() {
        if w.err.is_some() {
            return String::new();
        }
        prefix.push(fi);
        let path = prefix.clone();
        let index = w.idx.get(&path).copied().unwrap_or(0);
        let kind = f.get("kind").and_then(Value::as_str).unwrap_or("");
        if kind == "text" {
            out.push_str(f.get("text").and_then(Value::as_str).unwrap_or(""));
        } else if kind == "group" {
            let mut need: Vec<String> = Vec::new();
            collect_sets(f.get("fields").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]), &mut need);
            let present = need.iter().all(|s| has_value(w.values.get(s)));
            if !present && jv::truthy(f.get("optional")) {
                prefix.pop();
                continue;
            }
            let sub = emit(w, f.get("fields").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]), prefix);
            out.push_str(&sub);
        } else {
            let sets = f.get("sets").and_then(Value::as_str).unwrap_or("").to_string();
            let sets_v = f.get("sets").cloned().unwrap_or(Value::Null);
            let val = w.values.get(&sets);
            if !has_value(val) {
                w.err = Some(err_obj("missing_value", vec![("field", jv::unum(index)), ("sets", sets_v)]));
                prefix.pop();
                return String::new();
            }
            if kind == "number" {
                let v = val.and_then(Value::as_f64).filter(|x| x.is_finite());
                let Some(v) = v else {
                    w.err = Some(err_obj("missing_value", vec![("field", jv::unum(index)), ("sets", sets_v)]));
                    prefix.pop();
                    return String::new();
                };
                let min = f.get("min").and_then(Value::as_f64);
                let max = f.get("max").and_then(Value::as_f64);
                if (min.is_some_and(|mn| v < mn)) || (max.is_some_and(|mx| v > mx)) {
                    w.err = Some(err_obj(
                        "out_of_range",
                        vec![
                            ("field", jv::unum(index)),
                            ("sets", sets_v),
                            ("min", f.get("min").cloned().unwrap_or(Value::Null)),
                            ("max", f.get("max").cloned().unwrap_or(Value::Null)),
                        ],
                    ));
                    prefix.pop();
                    return String::new();
                }
                if let Some(step) = f.get("step").and_then(Value::as_f64) {
                    let q = (v - min.unwrap_or(0.0)) / step;
                    if (q - js::round(q)).abs() > 1e-9 {
                        w.err = Some(err_obj("bad_step", vec![("field", jv::unum(index)), ("sets", sets_v)]));
                        prefix.pop();
                        return String::new();
                    }
                }
                out.push_str(&number_text(f, v));
            } else {
                let options = jv::arr(f.get("options"));
                let found = options.iter().find(|x| js_strict_eq(x.get("value"), val));
                match found.and_then(|x| x.get("code").and_then(Value::as_str)) {
                    Some(code) => out.push_str(code),
                    None => {
                        w.err = Some(err_obj("no_code", vec![("field", jv::unum(index)), ("sets", sets_v)]));
                        prefix.pop();
                        return String::new();
                    }
                }
            }
        }
        prefix.pop();
    }
    out
}

/// `writeCode(template, values)` → `{ ok: true, code }` or `{ ok: false, error }`.
pub fn write_code(template: &Value, values: &Value) -> Value {
    let tpl = select_tpl(template);
    let idx = flat_index(&tpl);
    let mut w = WCtx { idx: &idx, values, err: None };
    let mut prefix = Vec::new();
    let code = emit(&mut w, tpl.get("fields").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]), &mut prefix);
    match w.err {
        Some(e) => jv::obj(vec![("ok", false.into()), ("error", e)]),
        None => jv::obj(vec![("ok", true.into()), ("code", code.into())]),
    }
}

/// `matchCode(templates, code)`: which of several templates read a code, in the given order.
pub fn match_code(templates: &[Value], code: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for t in templates {
        let r = read_code(t, code);
        if matches!(r.get("ok"), Some(Value::Bool(true))) {
            out.push(jv::obj(vec![
                ("template", t.clone()),
                ("values", r.get("values").cloned().unwrap_or(Value::Null)),
                ("fields", r.get("fields").cloned().unwrap_or(Value::Null)),
            ]));
        }
    }
    out
}

/// `readCodePart(raw)`: `part.codePart` from a file (`{ template, code, values }`) or null.
pub fn read_code_part(raw: Option<&Value>) -> Value {
    let Some(raw) = raw.filter(|r| r.is_object()) else { return Value::Null };
    let Some(code) = raw.get("code").and_then(Value::as_str).filter(|s| js::len16(s) <= MAX_CODE) else { return Value::Null };
    let c = check_template(raw.get("template").unwrap_or(&Value::Null));
    if !matches!(c.get("ok"), Some(Value::Bool(true))) {
        return Value::Null;
    }
    let mut values = jv::Obj::new();
    if let Some(o) = raw.get("values").filter(|v| v.is_object() || v.is_array()).and_then(Value::as_object) {
        for (k, v) in o {
            if sets_ok(k) && (v.as_str().is_some_and(|s| js::len16(s) <= 200) || jv::finite(Some(v)).is_some()) {
                values.insert(k.clone(), v.clone());
            }
        }
    }
    jv::obj(vec![("template", c.get("template").cloned().unwrap_or(Value::Null)), ("code", code.into()), ("values", Value::Object(values))])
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
    fn t_base(fields: Value, extra: Value) -> Value {
        let mut m = json!({"name": "T", "target": {"kind": "standard", "family": "bolt"}, "fields": fields}).as_object().unwrap().clone();
        if let Some(e) = extra.as_object() {
            for (k, v) in e {
                m.insert(k.clone(), v.clone());
            }
        }
        Value::Object(m)
    }
    fn t1() -> Value {
        t_base(
            json!([
                {"kind": "text", "text": "M"},
                {"kind": "number", "sets": "d", "min": 1, "max": 20, "scale": 0.1, "decimals": 2, "digits": 2},
                {"kind": "text", "text": " "},
                {"kind": "choice", "sets": "len", "options": [{"code": "L", "value": 10}, {"code": "LL", "value": 20}, {"code": "s", "value": "short"}]},
                {"kind": "group", "optional": true, "fields": [{"kind": "text", "text": "-"}, {"kind": "number", "sets": "w", "min": 0, "max": 100, "step": 0.5}]}
            ]),
            json!({}),
        )
    }
    fn t2() -> Value {
        t_base(
            json!([
                {"kind": "text", "text": "H"},
                {"kind": "choice", "sets": "x", "options": [{"code": "A", "value": 1}, {"code": "AB", "value": 2}]},
                {"kind": "text", "text": "B"}
            ]),
            json!({}),
        )
    }
    fn t3() -> Value {
        t_base(
            json!([{"kind": "number", "sets": "n", "scale": 0.5}, {"kind": "text", "text": "!"}]),
            json!({"spaces": "strict", "caseSensitive": true}),
        )
    }
    fn t4() -> Value {
        t_base(
            json!([
                {"kind": "group", "optional": false, "fields": [{"kind": "text", "text": "+"}, {"kind": "number", "sets": "k"}]},
                {"kind": "choice", "sets": "c", "options": [{"code": "on", "value": true}]}
            ]),
            json!({}),
        )
    }

    #[test]
    fn code_template_code_matches_the_js_under_node() {
        // the hashes of `node tests/asm_code_template_code_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let flat = Value::Array(vec![
            Value::Array(
                flat_fields(&t1())
                    .iter()
                    .map(|f| {
                        Value::Array(vec![
                            f.get("kind").cloned().unwrap_or(Value::Null),
                            f.get("sets").or_else(|| f.get("text")).cloned().unwrap_or(Value::Null),
                        ])
                    })
                    .collect(),
            ),
            Value::Array(
                flat_fields(&t2())
                    .iter()
                    .map(|f| {
                        Value::Array(vec![
                            f.get("kind").cloned().unwrap_or(Value::Null),
                            f.get("sets").or_else(|| f.get("text")).cloned().unwrap_or(Value::Null),
                        ])
                    })
                    .collect(),
            ),
        ]);
        check("flat", &flat, "f9af3a7b61265464");

        let rc = |tpl: &Value, code: &Value| read_code(tpl, code);
        let t1j = t1();
        let read = Value::Array(vec![
            rc(&t1j, &json!("M10 LL")),
            rc(&t1j, &json!("M10 LL-25.5")),
            rc(&t1j, &json!("M10 LL-w")),
            rc(&t1j, &json!("M10 s")),
            rc(&t1j, &json!("M10 L")),
            rc(&t1j, &json!("M10 L-0")),
            rc(&t1j, &json!("m10 ll-0")),
            rc(&t1j, &json!("M10  LL")),
            rc(&t1j, &json!("M10LL")),
            rc(&t1j, &json!(" M10 LL ")),
            rc(&t1j, &json!("M10 LL-x")),
            rc(&t1j, &json!("M10 LL-101")),
            rc(&t1j, &json!("M10 LL-1.2")),
            rc(&t2(), &json!("HAB")),
            rc(&t2(), &json!("HAB")),
            rc(&t2(), &json!("HAA")),
            rc(&t2(), &json!("HX")),
            rc(&t3(), &json!("6!")),
            rc(&t3(), &json!(" 6!")),
            rc(&t3(), &json!("6!")),
            rc(&t3(), &json!("x!")),
            rc(&t4(), &json!("+4on")),
            rc(&t4(), &json!("+4off")),
            rc(&t4(), &json!("on")),
            rc(&t1j, &json!("")),
            rc(&t1j, &Value::Null),
            rc(&t1j, &json!("x".repeat(801))),
            rc(&Value::String(jv::stringify(&t1j)), &json!("M10 LL")),
            rc(&t1j, &json!("M10 LL ")),
            rc(&t1j, &json!("M1.5 s")),
            rc(&t1j, &json!("M0 s")),
            rc(&t1j, &json!("M20.1 s")),
        ]);
        check("read", &read, "1136465fff1a5a9f");

        let wc = |tpl: &Value, values: Value| write_code(tpl, &values);
        let write = Value::Array(vec![
            wc(&t1j, json!({"d": 12, "len": 10})),
            wc(&t1j, json!({"d": 12.34, "len": "short", "w": 25.5})),
            wc(&t1j, json!({"d": 5, "len": 20, "w": 0})),
            wc(&t1j, json!({"d": 99, "len": 10})),
            wc(&t1j, json!({"d": 0.5, "len": 10})),
            wc(&t1j, json!({"d": 12.3, "len": 10})),
            wc(&t1j, json!({"d": 12, "len": 15})),
            wc(&t1j, json!({"len": 10})),
            wc(&t1j, json!({"d": 12, "len": 10, "w": "x"})),
            wc(&t1j, json!({"d": 7, "len": 20, "w": 5.5})),
            wc(&t2(), json!({"x": 1})),
            wc(&t2(), json!({"x": 3})),
            wc(&t3(), json!({"n": 6})),
            wc(&t3(), json!({"n": "6"})),
            wc(&t4(), json!({"k": 5, "c": true})),
            wc(&t4(), json!({"c": true})),
            wc(&t4(), json!({"k": 5, "c": "no"})),
            wc(&Value::String(jv::stringify(&t1j)), json!({"d": 12, "len": 10})),
            wc(&t1j, json!({"d": -3, "len": 10})),
            wc(&t1j, json!({"d": 12.3456, "len": 20})),
        ]);
        check("write", &write, "226a1a8ff9c7fe97");

        let match_out = Value::Array(vec![
            Value::Array(match_code(&[t1j.clone(), t2(), t3(), t4()], &json!("M10 LL"))),
            Value::Array(match_code(&[t1j.clone(), t2(), t3()], &json!("HAB"))),
            Value::Array(match_code(&[t1j.clone(), t2()], &json!("zz"))),
            Value::Array(match_code(&[t3(), t1j.clone()], &json!("6!"))),
            Value::Array(match_code(&[t1j.clone(), t4()], &json!("+4on"))),
        ]);
        check("match", &match_out, "ced625042670f8ba");
        let part = Value::Array(vec![
            read_code_part(None),
            read_code_part(Some(&json!([]))),
            read_code_part(Some(&json!({}))),
            read_code_part(Some(&json!({"code": "M10 LL"}))),
            read_code_part(Some(&json!({"code": "x".repeat(201), "template": t1j.clone()}))),
            read_code_part(Some(&json!({"code": "M10 LL", "template": {"name": "bad"}}))),
            read_code_part(Some(&json!({"code": "M10 LL", "template": t1j.clone()}))),
            read_code_part(Some(
                &json!({"code": "M10 LL", "template": t1j.clone(), "values": {"d": 1, "len": "10", "bad": 1, "1x": 2, "x": true, "y": null, "z": "x".repeat(201), "ok": "yes"}}),
            )),
        ]);
        check("part", &part, "4e953573364743dd");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
