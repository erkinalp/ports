//! templates.js — corridor templates (0.9 SU.1110 + WB.6): a small cross-section drawn in template coordinates (o, z),
//! its params, points and components; cleanTemplate, paramValue, evalTemplate, endKind, templateProblems, the examples,
//! the corridor regions and the terrain layers.

#![allow(clippy::too_many_arguments, clippy::collapsible_if)]

use crate::js::{arr, fin};
use serde_json::{Map, Value, json};

pub const TPL_KINDS: [&str; 3] = ["pavement", "end", "terrain"];
pub const POINT_KINDS: [&str; 6] = ["slope", "delta", "vertical", "daylight", "ground", "wall"];
pub const COMP_KINDS: [&str; 9] = ["surface", "binder", "base", "subbase", "concrete", "wall", "fill", "topsoil", "other"];
pub const PARAM_KINDS: [&str; 3] = ["len", "slope", "ratio"];
pub const TPL_FORMAT: &str = "cadcraft-corridor-templates";
pub const TPL_VERSION: i64 = 1;
pub const MAX_TEMPLATES: usize = 200;
pub const MAX_POINTS: usize = 40;
pub const MAX_COMPS: usize = 16;
pub const MAX_PARAMS: usize = 16;
pub const MAX_REGIONS: usize = 50;
pub const MAX_USES: usize = 8;
pub const MAX_NAMED: usize = 8;
pub const MAX_NAMED_ROWS: usize = 200;
pub const ORIGIN: &str = "0";

fn str_of(v: Option<&Value>, n: usize) -> String {
    let s = crate::js::string_of(v).chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect::<String>();
    s.trim().chars().take(n).collect()
}
fn code_ok(s: &str) -> bool {
    let mut it = s.chars();
    matches!(it.next(), Some(c) if c.is_ascii_uppercase())
        && s.len() <= 16
        && it.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}
fn key_ok(s: &str) -> bool {
    let mut it = s.chars();
    matches!(it.next(), Some(c) if c.is_ascii_lowercase())
        && s.len() <= 24
        && it.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}
fn id_ok(s: &str) -> bool {
    let lead = s.chars().take_while(char::is_ascii_lowercase).count();
    lead > 0 && s.len() <= 41 && s[lead..].chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}
fn fin_str(v: Option<&Value>) -> Option<f64> {
    fin(v)
}

/// A number field: a finite number within limits, or a param key that exists.
fn num_or_key(v: Option<&Value>, keys: &[String], lo: f64, hi: f64) -> Option<Value> {
    if let Some(x) = fin_str(v) {
        return (x >= lo && x <= hi).then(|| crate::js::jnum(x));
    }
    let s = v.and_then(Value::as_str)?;
    let k = s.strip_prefix('-').unwrap_or(s);
    if key_ok(k) && keys.iter().any(|x| x == k) { Some(Value::String(s.to_string())) } else { None }
}

/// `cleanTemplate(o, units)` → template | null (untrusted).
pub fn clean_template(o: Option<&Value>, units: &str) -> Option<Value> {
    let o = o.filter(|v| v.is_object())?;
    let big = if units == "m" { 300.0 } else { 1000.0 };
    let mut params: Vec<Value> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for p in arr(o.get("params")).iter().take(64) {
        if !p.is_object() {
            continue;
        }
        let Some(key) = p.get("key").and_then(Value::as_str).filter(|k| key_ok(k)) else { continue };
        let Some(val) = fin_str(p.get("value")) else { continue };
        if val.abs() > big || keys.iter().any(|k| k == key) {
            continue;
        }
        let kind = p.get("kind").and_then(Value::as_str).filter(|k| PARAM_KINDS.contains(k)).unwrap_or("len");
        keys.push(key.to_string());
        params.push(json!({ "key": key, "value": crate::js::jnum(val), "kind": kind }));
        if params.len() >= MAX_PARAMS {
            break;
        }
    }
    let mut codes: Vec<String> = vec![ORIGIN.to_string()];
    let mut points: Vec<Value> = Vec::new();
    for q in arr(o.get("points")).iter().take(200) {
        if !q.is_object() {
            continue;
        }
        let Some(code) = q.get("code").and_then(Value::as_str).filter(|c| code_ok(c)) else { continue };
        if codes.iter().any(|c| c == code) {
            continue;
        }
        let from_s = crate::js::string_of(q.get("from"));
        if !codes.contains(&from_s) {
            continue;
        }
        let Some(kind) = q.get("kind").and_then(Value::as_str).filter(|k| POINT_KINDS.contains(k)) else { continue };
        let mut pt = Map::new();
        pt.insert("code".into(), Value::String(code.to_string()));
        pt.insert("from".into(), Value::String(from_s));
        pt.insert("kind".into(), Value::String(kind.to_string()));
        let set = |pt: &mut Map<String, Value>, k: &str, lo: f64, hi: f64, need: Option<Value>| {
            if let Some(v) = num_or_key(q.get(k), &keys, lo, hi) {
                pt.insert(k.into(), v);
            } else if let Some(n) = need {
                pt.insert(k.into(), n);
            }
        };
        match kind {
            "slope" => {
                set(&mut pt, "dx", -big, big, Some(json!(0)));
                set(&mut pt, "slope", -10.0, 10.0, Some(json!(0)));
            }
            "delta" => {
                set(&mut pt, "dx", -big, big, Some(json!(0)));
                set(&mut pt, "dz", -big, big, Some(json!(0)));
            }
            "vertical" => set(&mut pt, "dz", -big, big, Some(json!(0))),
            "daylight" => {
                set(&mut pt, "cut", 0.05, 1000.0, Some(json!(2)));
                set(&mut pt, "fill", 0.05, 1000.0, Some(json!(3)));
            }
            "ground" => set(&mut pt, "dx", -big, big, Some(json!(0))),
            "wall" => {
                set(&mut pt, "dx", 0.0, big / 10.0, Some(json!(if units == "m" { 0.3 } else { 1.0 })));
                pt.insert("name".into(), Value::String(str_of(q.get("name"), 60)));
                pt.insert("material".into(), Value::String(str_of(q.get("material"), 60)));
            }
            _ => {}
        }
        let top = q.get("top") == Some(&Value::Bool(true)) || kind == "wall";
        pt.insert("top".into(), Value::Bool(top));
        if q.get("sup") == Some(&Value::Bool(true)) && ["slope", "delta", "vertical"].contains(&kind) {
            pt.insert("sup".into(), Value::Bool(true));
        }
        if let Some(tg) = q.get("target").and_then(Value::as_str).filter(|t| ["width", "elev"].contains(t))
            && (kind == "slope" || kind == "delta" || (tg == "elev" && kind == "vertical"))
        {
            pt.insert("target".into(), Value::String(tg.to_string()));
        }
        codes.push(code.to_string());
        points.push(Value::Object(pt));
        if points.len() >= MAX_POINTS {
            break;
        }
    }
    let mut comps: Vec<Value> = Vec::new();
    for c in arr(o.get("components")).iter().take(64) {
        if !c.is_object() {
            continue;
        }
        let pts: Vec<String> = arr(c.get("pts"))
            .iter()
            .take(64)
            .map(crate::js::to_js_string)
            .filter(|k| {
                codes.iter().any(|x| x == k)
                    || (k.ends_with("_I")
                        && points.iter().any(|p| {
                            p.get("kind").and_then(Value::as_str) == Some("wall")
                                && format!("{}_I", crate::js::string_of(p.get("code"))) == *k
                        }))
            })
            .collect();
        if pts.len() < 3 {
            continue;
        }
        comps.push(json!({
            "name": str_of(c.get("name"), 60),
            "material": str_of(c.get("material"), 60),
            "kind": c.get("kind").and_then(Value::as_str).filter(|k| COMP_KINDS.contains(k)).unwrap_or("other"),
            "pts": pts,
        }));
        if comps.len() >= MAX_COMPS {
            break;
        }
    }
    let name = str_of(o.get("name"), 80);
    if points.is_empty() {
        return None;
    }
    let mut out = Map::new();
    if let Some(id) = o.get("id").and_then(Value::as_str).filter(|s| id_ok(s)) {
        out.insert("id".into(), Value::String(id.to_string()));
    }
    out.insert("name".into(), Value::String(if name.is_empty() { "Template".into() } else { name }));
    out.insert(
        "kind".into(),
        Value::String(o.get("kind").and_then(Value::as_str).filter(|k| TPL_KINDS.contains(k)).unwrap_or("pavement").into()),
    );
    out.insert("note".into(), Value::String(str_of(o.get("note"), 500)));
    out.insert("check".into(), Value::Bool(o.get("check") == Some(&Value::Bool(true))));
    out.insert("params".into(), Value::Array(params));
    out.insert("points".into(), Value::Array(points));
    out.insert("components".into(), Value::Array(comps));
    if let Some(src) = o.get("source").and_then(Value::as_str).filter(|s| ["example", "mine", "file", "project"].contains(s)) {
        out.insert("source".into(), Value::String(src.to_string()));
    }
    Some(Value::Object(out))
}

/// `paramValue(tpl, v, overrides)`: the value of a number field: a number, or a param (the use's override first).
pub fn param_value(tpl: &Value, v: Option<&Value>, overrides: Option<&Value>) -> f64 {
    if let Some(x) = fin(v) {
        return x;
    }
    let Some(s) = v.and_then(Value::as_str) else { return f64::NAN };
    let (neg, k) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s),
    };
    let sg = if neg { -1.0 } else { 1.0 };
    if let Some(x) = overrides.and_then(|o| o.get(k)).and_then(Value::as_f64).filter(|x| x.is_finite()) {
        return sg * x;
    }
    if let Some(p) = arr(tpl.get("params")).iter().find(|p| p.get("key").and_then(Value::as_str) == Some(k))
        && let Some(x) = p.get("value").and_then(Value::as_f64)
    {
        return sg * x;
    }
    f64::NAN
}

/// The number fields of each point kind (`bindingCheck`).
fn fields_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "slope" => &["dx", "slope"],
        "delta" => &["dx", "dz"],
        "vertical" => &["dz"],
        "daylight" => &["cut", "fill"],
        "ground" => &["dx"],
        "wall" => &["dx"],
        _ => &[],
    }
}

/// The param kind a number field wants (`bindingCheck`).
fn kind_of_field(field: &str) -> &'static str {
    match field {
        "dx" | "dz" => "len",
        "slope" => "slope",
        "cut" | "fill" => "ratio",
        _ => "len",
    }
}

/// `bindingCheck(raw)`: the binding check of a template AS DRAWN (before `cleanTemplate`): which number of which
/// point is tied to which param, and what is not tied to anything it should be.
/// → `{ bound: [{ key, kind, value, uses: [{ code, field }] }], problems: [{ code, at, vars }] }`
/// problems: `badkey`, `dupkey`, `missing` (a field names a param the template does not have), `kind` (a param of
/// one kind in a field of another), `unused` (no point uses the param).
pub fn binding_check(raw: Option<&Value>) -> Value {
    let mut problems: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    // (key, kind, value)
    let mut params: Vec<(String, String, Option<Value>)> = Vec::new();
    for p in arr(raw.and_then(|r| r.get("params"))) {
        let key = crate::js::string_or_empty(p.get("key"));
        if !key_ok(&key) {
            problems.push(json!({ "code": "badkey", "at": key, "vars": { "key": key } }));
            continue;
        }
        if seen.iter().any(|x| x == &key) {
            problems.push(json!({ "code": "dupkey", "at": key, "vars": { "key": key } }));
            continue;
        }
        seen.push(key.clone());
        let kind = p.get("kind").and_then(Value::as_str).filter(|k| PARAM_KINDS.contains(k)).unwrap_or("len").to_string();
        params.push((key, kind, p.get("value").cloned()));
    }
    let mut uses: Vec<Vec<Value>> = vec![Vec::new(); params.len()];
    for q in arr(raw.and_then(|r| r.get("points"))) {
        let kind = q.get("kind").and_then(Value::as_str).unwrap_or("");
        let at = crate::js::string_of(q.get("code"));
        for f in fields_of(kind) {
            let Some(s) = q.get(*f).and_then(Value::as_str) else { continue };
            if s.trim().is_empty() {
                continue;
            }
            let key = s.strip_prefix('-').unwrap_or(s).trim();
            let Some(i) = params.iter().position(|(k, _, _)| k == key) else {
                problems.push(json!({ "code": "missing", "at": at, "vars": { "field": f, "key": s } }));
                continue;
            };
            uses[i].push(json!({ "code": at, "field": f }));
            let b_kind = params[i].1.as_str();
            let want = kind_of_field(f);
            if b_kind != want {
                problems.push(json!({ "code": "kind", "at": at, "vars": { "field": f, "key": key, "kind": b_kind, "want": want } }));
            }
        }
    }
    let mut bound: Vec<Value> = Vec::new();
    for (i, (key, kind, value)) in params.iter().enumerate() {
        if uses[i].is_empty() {
            problems.push(json!({ "code": "unused", "at": key, "vars": { "key": key } }));
        }
        let mut o = Map::new();
        o.insert("key".into(), Value::String(key.clone()));
        o.insert("kind".into(), Value::String(kind.clone()));
        if let Some(v) = value {
            o.insert("value".into(), v.clone());
        }
        o.insert("uses".into(), Value::Array(uses[i].clone()));
        bound.push(Value::Object(o));
    }
    json!({ "bound": bound, "problems": problems })
}

/// `cleanNamed(list)`: a corridor's named values (untrusted): `[{ key (a param key), rows: [{ sta0, sta1, v0, v1 }] }]`,
/// rows in station order, stop after start. `None` when nothing usable is left.
pub fn clean_named(list: Option<&Value>) -> Option<Value> {
    let mut out: Vec<Value> = Vec::new();
    let items = list.and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    for n in items.iter().take(64) {
        if !n.is_object() {
            continue;
        }
        let key = n.get("key").and_then(Value::as_str).unwrap_or("");
        if !key_ok(key) || out.iter().any(|x| x.get("key").and_then(Value::as_str) == Some(key)) {
            continue;
        }
        let mut rows: Vec<Value> = Vec::new();
        for r in arr(n.get("rows")).iter().take(MAX_NAMED_ROWS) {
            let (Some(sta0), Some(v0)) = (fin(r.get("sta0")), fin(r.get("v0"))) else { continue };
            if !(v0.abs() <= 1e5) {
                continue;
            }
            let sta1 = match fin(r.get("sta1")) {
                Some(x) if x >= sta0 => x,
                _ => sta0,
            };
            let v1 = match fin(r.get("v1")) {
                Some(x) if x.abs() <= 1e5 => x,
                _ => v0,
            };
            rows.push(json!({ "sta0": crate::js::jnum(sta0), "sta1": crate::js::jnum(sta1), "v0": crate::js::jnum(v0), "v1": crate::js::jnum(v1) }));
        }
        rows.sort_by(|a, b| {
            a.get("sta0")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .partial_cmp(&b.get("sta0").and_then(Value::as_f64).unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if !rows.is_empty() {
            out.push(json!({ "key": key, "rows": rows }));
        }
        if out.len() >= MAX_NAMED {
            break;
        }
    }
    if out.is_empty() { None } else { Some(Value::Array(out)) }
}

/// `namedValueAt(n, sta)`: the value of one named value at a station: inside a row it ramps linearly from v0 at sta0
/// to v1 at sta1; between rows it keeps the last row's stop value; before the first row, its start value. `None` when
/// there are no rows.
pub fn named_value_at(n: Option<&Value>, sta: f64) -> Option<f64> {
    let rows = arr(n.and_then(|x| x.get("rows")));
    let first = rows.first()?;
    let g = |r: &Value, k: &str| r.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let v0 = g(first, "v0");
    if sta <= g(first, "sta0") {
        return Some(v0);
    }
    let mut held = v0;
    for r in rows {
        let (r0, r1, rv0, rv1) = (g(r, "sta0"), g(r, "sta1"), g(r, "v0"), g(r, "v1"));
        if sta < r0 {
            return Some(held);
        }
        if sta <= r1 {
            return Some(if r1 > r0 { rv0 + ((rv1 - rv0) * (sta - r0)) / (r1 - r0) } else { rv1 });
        }
        held = rv1;
    }
    Some(held)
}

/// `namedAt(named, sta)`: every named value at a station → `{ key: value }` (what `evalTemplate` takes as `params`).
pub fn named_at(named: &[Value], sta: f64) -> Value {
    let mut out = Map::new();
    for n in named {
        if let Some(v) = named_value_at(Some(n), sta)
            && let Some(k) = n.get("key").and_then(Value::as_str)
        {
            out.insert(k.to_string(), crate::js::jnum(v));
        }
    }
    Value::Object(out)
}

/// The end kind of a template: its last top point's kind when that is a daylight, ground or wall point.
pub fn end_kind(tpl: &Value) -> Option<&'static str> {
    let tops: Vec<&Value> = arr(tpl.get("points")).iter().filter(|p| p.get("top") == Some(&Value::Bool(true))).collect();
    let last = tops.last()?;
    match last.get("kind").and_then(Value::as_str) {
        Some("daylight") => Some("daylight"),
        Some("ground") => Some("ground"),
        Some("wall") => Some("wall"),
        _ => None,
    }
}

/// What a template's evaluation produces.
#[derive(Clone, Debug)]
pub struct Eval {
    pub pts: Map<String, Value>,
    pub top: Vec<Value>,
    pub attach: Value,
    pub end: bool,
    pub comps: Vec<Value>,
    pub problems: Vec<String>,
    pub hits: i64,
}

/// `polyArea2(poly)`: the signed area in (o, z).
pub fn poly_area2(poly: &[Value]) -> f64 {
    let n = poly.len();
    let mut a = 0.0;
    for i in 0..n {
        let p = poly.get(i).unwrap_or(&Value::Null);
        let q = poly.get((i + 1) % n).unwrap_or(&Value::Null);
        let g = |v: &Value, k1: &str, k2: &str| v.get(k1).or_else(|| v.get(k2)).and_then(Value::as_f64).unwrap_or(0.0);
        a += g(p, "o", "x") * g(q, "z", "y") - g(q, "o", "x") * g(p, "z", "y");
    }
    a / 2.0
}

/// The cut/fill cast a template's daylight point makes: (o, z, kind) from the start point's o, z.
pub type Cast<'a> = &'a dyn Fn(f64, f64, f64, f64) -> (f64, f64, String);
/// The ground at offset o.
pub type Ground<'a> = &'a dyn Fn(f64) -> Option<f64>;
/// A target's line for a point: (o, z), each optional.
pub type Hit<'a> = &'a dyn Fn(&str, &str) -> Option<(Option<f64>, Option<f64>)>;

/// A point control (point-controls.js) on a template point: `(q, o, z, pts)` → the controlled `(o?, z?, mark)` or None.
pub type ControlHook<'a> = &'a dyn Fn(&Value, f64, f64, &Map<String, Value>) -> Option<(Option<f64>, Option<f64>, String)>;

/// `evalTemplate(tpl, { params, origin, ground, cast, hit })`.
pub fn eval_template(
    tpl: &Value,
    params: Option<&Value>,
    origin_o: f64,
    origin_z: f64,
    ground: Option<Ground<'_>>,
    cast: Option<Cast<'_>>,
    hit: Option<Hit<'_>>,
    control: Option<ControlHook<'_>>,
) -> Eval {
    let mut pts: Map<String, Value> = Map::new();
    pts.insert(ORIGIN.into(), json!({ "o": origin_o, "z": origin_z, "code": ORIGIN, "kind": "origin" }));
    let mut top: Vec<Value> = Vec::new();
    let mut problems: Vec<String> = Vec::new();
    let mut comps: Vec<Value> = Vec::new();
    let mut wall_comps: Vec<(Value, Value)> = Vec::new();
    let mut hits = 0i64;
    let vv = |v: Option<&Value>| param_value(tpl, v, params);
    for q in arr(tpl.get("points")) {
        let code = q.get("code").and_then(Value::as_str).unwrap_or("").to_string();
        let from = q.get("from").and_then(Value::as_str).unwrap_or("0");
        let Some(b) = pts.get(from).cloned() else {
            problems.push("from".into());
            continue;
        };
        let bo = b.get("o").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let bz = b.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN);
        if !bz.is_finite() {
            problems.push("from".into());
            continue;
        }
        let kind = q.get("kind").and_then(Value::as_str).unwrap_or("");
        let mut o = bo;
        let mut z = bz;
        let mut out_kind = kind.to_string();
        let target = q.get("target").and_then(Value::as_str).unwrap_or("");
        let h = if !target.is_empty() { hit.and_then(|f| f(&code, target)) } else { None };
        if h.is_some() {
            hits += 1;
        }
        match kind {
            "slope" | "delta" => {
                let dx = vv(q.get("dx"));
                o = if target == "width" { h.and_then(|x| x.0).filter(|x| x.is_finite()).unwrap_or(bo + dx) } else { bo + dx };
                z = if kind == "slope" { bz + (o - bo) * vv(q.get("slope")) } else { bz + vv(q.get("dz")) };
                if target == "elev"
                    && let Some(hz) = h.and_then(|x| x.1).filter(|x| x.is_finite())
                {
                    z = hz;
                }
            }
            "vertical" => {
                z = if target == "elev" {
                    h.and_then(|x| x.1).filter(|x| x.is_finite()).unwrap_or(bz + vv(q.get("dz")))
                } else {
                    bz + vv(q.get("dz"))
                };
            }
            "daylight" => {
                let cut = vv(q.get("cut"));
                let fill = vv(q.get("fill"));
                if let Some(c) = cast {
                    let r = c(bo, bz, cut, fill);
                    o = r.0;
                    z = r.1;
                    out_kind = if r.2 == "off" { "off".into() } else { "daylight".into() };
                } else {
                    o = bo + fill;
                    z = bz - 1.0;
                    out_kind = "preview".into();
                }
            }
            "ground" => {
                o = bo + vv(q.get("dx"));
                match ground {
                    None => {
                        z = bz - 1.0;
                        out_kind = "preview".into();
                    }
                    Some(g) => match g(o) {
                        Some(zz) => z = zz,
                        None => {
                            z = bz;
                            out_kind = "off".into();
                        }
                    },
                }
            }
            "wall" => {
                let tt = vv(q.get("dx")).max(0.0);
                let gio = match ground {
                    Some(g) => g(bo).unwrap_or(f64::NAN),
                    None => bz - 3.0,
                };
                let goo = match ground {
                    Some(g) => g(bo + tt).unwrap_or(f64::NAN),
                    None => bz - 3.0,
                };
                if !gio.is_finite() || !goo.is_finite() {
                    let off = json!({ "o": bo + tt, "z": bz, "code": code, "kind": "off" });
                    let ii = json!({ "o": bo + tt, "z": bz, "code": format!("{code}_I"), "kind": "wall" });
                    pts.insert(format!("{code}_I"), ii.clone());
                    pts.insert(code.clone(), off.clone());
                    if q.get("top") == Some(&Value::Bool(true)) {
                        top.push(ii);
                        top.push(off);
                    }
                    continue;
                }
                let cut = goo > bz;
                let inner = if cut { json!({ "o": bo, "z": gio }) } else { json!({ "o": bo + tt, "z": bz }) };
                let outer = json!({ "o": bo + tt, "z": goo });
                let mut ii = inner.clone();
                if let Some(m) = ii.as_object_mut() {
                    m.insert("code".into(), json!(format!("{code}_I")));
                    m.insert("kind".into(), json!("wall"));
                }
                let mut oo = outer.clone();
                if let Some(m) = oo.as_object_mut() {
                    m.insert("code".into(), json!(code));
                    m.insert("kind".into(), json!(if ground.is_some() { "wall" } else { "preview" }));
                }
                pts.insert(format!("{code}_I"), ii.clone());
                pts.insert(code.clone(), oo.clone());
                top.push(ii);
                top.push(oo);
                let poly = if cut {
                    vec![
                        json!({ "o": bo, "z": bz }),
                        json!({ "o": bo, "z": gio }),
                        json!({ "o": bo + tt, "z": goo }),
                        json!({ "o": bo + tt, "z": bz }),
                    ]
                } else {
                    vec![
                        json!({ "o": bo, "z": bz }),
                        json!({ "o": bo + tt, "z": bz }),
                        json!({ "o": bo + tt, "z": goo }),
                        json!({ "o": bo, "z": gio }),
                    ]
                };
                let w = json!({
                    "name": q.get("name").cloned().unwrap_or(Value::Null),
                    "material": q.get("material").cloned().unwrap_or(Value::Null),
                    "kind": "wall",
                    "poly": poly,
                    "wall": code,
                    "h": (goo - bz).abs(),
                });
                wall_comps.push((w, Value::String(code)));
                continue;
            }
            _ => {}
        }
        let mut ctl_mark = String::new();
        if let Some(ctl) = control.filter(|_| matches!(kind, "slope" | "delta" | "vertical")) {
            if let Some((co, cz, mark)) = ctl(q, o, z, &pts) {
                if let Some(co) = co.filter(|x| x.is_finite()) {
                    o = co;
                }
                if let Some(cz) = cz.filter(|x| x.is_finite()) {
                    z = cz;
                }
                ctl_mark = mark;
            }
        }
        if !o.is_finite() || !z.is_finite() {
            problems.push("number".into());
            continue;
        }
        let p = if ctl_mark.is_empty() {
            json!({ "o": o, "z": z, "code": code, "kind": out_kind })
        } else {
            json!({ "o": o, "z": z, "code": code, "kind": out_kind, "ctl": ctl_mark })
        };
        pts.insert(code, p.clone());
        if q.get("top") == Some(&Value::Bool(true)) {
            top.push(p);
        }
    }
    for (k, c) in arr(tpl.get("components")).iter().enumerate() {
        let codes = arr(c.get("pts"));
        let mut poly: Vec<Value> = Vec::new();
        let mut ok = true;
        for code in codes {
            let key = crate::js::string_of(Some(code));
            if let Some(p) = pts.get(&key) {
                poly.push(json!({ "o": p.get("o"), "z": p.get("z") }));
            } else {
                ok = false;
                break;
            }
        }
        if !ok || poly.len() < 3 {
            continue;
        }
        let area = poly_area2(&poly).abs();
        comps.push(json!({
            "k": k,
            "name": c.get("name").cloned().unwrap_or(Value::Null),
            "material": c.get("material").cloned().unwrap_or(Value::Null),
            "kind": c.get("kind").cloned().unwrap_or(Value::Null),
            "poly": poly,
            "area": area,
        }));
    }
    let base_k = arr(tpl.get("components")).len();
    for (i, (w, _)) in wall_comps.into_iter().enumerate() {
        let poly: Vec<Value> = w.get("poly").map(|p| arr(Some(p)).to_vec()).unwrap_or_default();
        let area = poly_area2(&poly).abs();
        let mut obj = w.as_object().cloned().unwrap_or_default();
        obj.insert("k".into(), json!(base_k + i));
        obj.insert("area".into(), crate::js::jnum(area));
        comps.push(Value::Object(obj));
    }
    let attach = top.last().cloned().or_else(|| pts.get(ORIGIN).cloned()).unwrap_or(Value::Null);
    let end = end_kind(tpl).is_some();
    Eval { pts, top, attach, end, comps, problems, hits }
}

/// `templateProblems(tpl)`: what is wrong with a template being drawn.
pub fn template_problems(tpl: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let Some(tpl) = tpl else { return vec![json!({ "code": "empty" })] };
    let pts = arr(tpl.get("points"));
    if pts.is_empty() {
        out.push(json!({ "code": "nopoints" }));
    }
    let tops: Vec<&Value> = pts.iter().filter(|p| p.get("top") == Some(&Value::Bool(true))).collect();
    if tpl.get("kind").and_then(Value::as_str) != Some("terrain") && tops.is_empty() {
        out.push(json!({ "code": "notop" }));
    }
    for (i, p) in tops.iter().enumerate() {
        let k = p.get("kind").and_then(Value::as_str).unwrap_or("");
        if ["daylight", "ground", "wall"].contains(&k) && i + 1 < tops.len() {
            out.push(json!({ "code": "endnotlast", "at": p.get("code") }));
        }
    }
    let kind = tpl.get("kind").and_then(Value::as_str).unwrap_or("");
    let ek = end_kind(tpl);
    if kind == "end" && ek.is_none() {
        out.push(json!({ "code": "endnoground" }));
    }
    if kind == "pavement" && ek.is_some() {
        out.push(json!({ "code": "pavementends" }));
    }
    if kind == "terrain" && arr(tpl.get("components")).is_empty() {
        out.push(json!({ "code": "terrainnocomp" }));
    }
    for p in pts {
        for k in ["dx", "dz", "slope", "cut", "fill"] {
            if let Some(skey) = p.get(k).and_then(Value::as_str) {
                let key = skey.trim_start_matches('-');
                if !arr(tpl.get("params")).iter().any(|x| x.get("key").and_then(Value::as_str) == Some(key)) {
                    out.push(json!({ "code": "noparam", "at": p.get("code"), "vars": { "key": skey } }));
                }
            }
        }
    }
    let r = eval_template(tpl, None, 0.0, 0.0, None, None, None, None);
    for c in &r.comps {
        if c.get("area").and_then(Value::as_f64).unwrap_or(0.0) < 1e-9 {
            let at = c
                .get("name")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty())
                .map_or_else(|| json!(c.get("k").and_then(Value::as_f64).unwrap_or(0.0) + 1.0), |n| json!(n));
            out.push(json!({ "code": "flatcomp", "at": at }));
        }
    }
    out
}

/// `terrainLayers(tpl, params)`: a terrain template's layers, top down.
pub fn terrain_layers(tpl: &Value, params: Option<&Value>) -> Vec<Value> {
    let r = eval_template(tpl, params, 0.0, 0.0, None, None, None, None);
    let mut out: Vec<Value> = Vec::new();
    for c in &r.comps {
        let poly = arr(c.get("poly"));
        let zs: Vec<f64> = poly.iter().filter_map(|p| p.get("z").and_then(Value::as_f64)).collect();
        let Some(top) = zs.iter().copied().reduce(f64::max) else { continue };
        let Some(bottom) = zs.iter().copied().reduce(f64::min) else { continue };
        let t = top - bottom;
        if t <= 1e-9 {
            continue;
        }
        out.push(json!({ "k": c.get("k"), "name": c.get("name"), "material": c.get("material"), "kind": c.get("kind"), "top": top, "bottom": bottom, "t": t }));
    }
    out.sort_by(|a, b| {
        b.get("top")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            .partial_cmp(&a.get("top").and_then(Value::as_f64).unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// `exampleTemplates(units)`: the example corridor / terrain templates.
pub fn example_templates(units: &str) -> Vec<Value> {
    let m = units == "m";
    let l = |ft: f64, mm: f64| if m { mm } else { ft };
    let p = |key: &str, value: f64, kind: &str| json!({ "key": key, "value": value, "kind": kind });
    let ex = |id: &str, kind: &str, params: Vec<Value>, points: Vec<Value>, components: Vec<Value>| {
        clean_template(
            Some(&json!({
                "id": format!("ex-{id}"), "name": format!("tpl.ex.{id}.name"), "note": format!("tpl.ex.{id}.note"),
                "kind": kind, "check": true, "source": "example", "params": params, "points": points, "components": components
            })),
            units,
        )
    };
    let mut out = Vec::new();
    out.push(ex("lanes", "pavement",
        vec![p("w", l(12.0, 3.6), "len"), p("s", -0.02, "slope"), p("t1", l(0.33, 0.1), "len"), p("t2", l(0.67, 0.2), "len")],
        vec![
            json!({ "code": "EOP", "from": "0", "kind": "slope", "dx": "w", "slope": "s", "top": true, "target": "width" }),
            json!({ "code": "SUR_C", "from": "0", "kind": "vertical", "dz": "-t1" }),
            json!({ "code": "SUR_E", "from": "EOP", "kind": "vertical", "dz": "-t1" }),
            json!({ "code": "BAS_C", "from": "SUR_C", "kind": "vertical", "dz": "-t2" }),
            json!({ "code": "BAS_E", "from": "SUR_E", "kind": "vertical", "dz": "-t2" }),
        ],
        vec![
            json!({ "name": "tpl.ex.lanes.surface", "material": "tpl.mat.asphalt", "kind": "surface", "pts": ["0", "EOP", "SUR_E", "SUR_C"] }),
            json!({ "name": "tpl.ex.lanes.base", "material": "tpl.mat.aggregate", "kind": "base", "pts": ["SUR_C", "SUR_E", "BAS_E", "BAS_C"] }),
        ]));
    out.push(ex("curb", "pavement",
        vec![p("gw", l(2.0, 0.6), "len"), p("gs", -0.08, "slope"), p("ch", l(0.5, 0.15), "len"), p("cw", l(0.5, 0.15), "len"), p("d", l(0.67, 0.2), "len")],
        vec![
            json!({ "code": "FL", "from": "0", "kind": "slope", "dx": "gw", "slope": "gs", "top": true }),
            json!({ "code": "TC", "from": "FL", "kind": "delta", "dx": l(0.01, 0.003), "dz": "ch", "top": true }),
            json!({ "code": "BC", "from": "TC", "kind": "slope", "dx": "cw", "slope": 0, "top": true }),
            json!({ "code": "GB", "from": "0", "kind": "vertical", "dz": "-d" }),
            json!({ "code": "BCB", "from": "BC", "kind": "vertical", "dz": if m { -0.35 } else { -1.17 } }),
        ],
        vec![json!({ "name": "tpl.ex.curb.body", "material": "tpl.mat.concrete", "kind": "concrete", "pts": ["0", "FL", "TC", "BC", "BCB", "GB"] })]));
    out.push(ex(
        "walk",
        "pavement",
        vec![p("w", l(5.0, 1.5), "len"), p("s", 0.02, "slope"), p("t", l(0.33, 0.1), "len")],
        vec![
            json!({ "code": "BW", "from": "0", "kind": "slope", "dx": "w", "slope": "s", "top": true, "target": "width" }),
            json!({ "code": "BWB", "from": "BW", "kind": "vertical", "dz": "-t" }),
            json!({ "code": "FWB", "from": "0", "kind": "vertical", "dz": "-t" }),
        ],
        vec![json!({ "name": "tpl.ex.walk.slab", "material": "tpl.mat.concrete", "kind": "concrete", "pts": ["0", "BW", "BWB", "FWB"] })],
    ));
    out.push(ex(
        "daylight",
        "end",
        vec![p("cut", 2.0, "ratio"), p("fill", 3.0, "ratio")],
        vec![json!({ "code": "DL", "from": "0", "kind": "daylight", "cut": "cut", "fill": "fill", "top": true })],
        vec![],
    ));
    out.push(ex(
        "ditch",
        "end",
        vec![p("fw", l(8.0, 2.4), "len"), p("fs", -0.25, "slope"), p("b", l(4.0, 1.2), "len"), p("back", 3.0, "ratio")],
        vec![
            json!({ "code": "DF", "from": "0", "kind": "slope", "dx": "fw", "slope": "fs", "top": true }),
            json!({ "code": "DB", "from": "DF", "kind": "slope", "dx": "b", "slope": 0, "top": true }),
            json!({ "code": "DL", "from": "DB", "kind": "daylight", "cut": "back", "fill": "back", "top": true }),
        ],
        vec![],
    ));
    out.push(ex(
        "wall",
        "end",
        vec![p("t", l(1.0, 0.3), "len")],
        vec![json!({ "code": "W", "from": "0", "kind": "wall", "dx": "t", "name": "tpl.ex.wall.body", "material": "tpl.mat.concrete" })],
        vec![],
    ));
    out.push(ex(
        "topsoil",
        "terrain",
        vec![p("t", l(0.5, 0.15), "len")],
        vec![
            json!({ "code": "A", "from": "0", "kind": "delta", "dx": 1, "dz": 0 }),
            json!({ "code": "B", "from": "A", "kind": "vertical", "dz": "-t" }),
            json!({ "code": "C", "from": "0", "kind": "vertical", "dz": "-t" }),
        ],
        vec![json!({ "name": "tpl.ex.topsoil.layer", "material": "tpl.mat.topsoil", "kind": "topsoil", "pts": ["0", "A", "B", "C"] })],
    ));
    out.push(ex(
        "gravel",
        "terrain",
        vec![p("t", l(0.5, 0.15), "len")],
        vec![
            json!({ "code": "A", "from": "0", "kind": "delta", "dx": 1, "dz": 0 }),
            json!({ "code": "B", "from": "A", "kind": "vertical", "dz": "-t" }),
            json!({ "code": "C", "from": "0", "kind": "vertical", "dz": "-t" }),
        ],
        vec![json!({ "name": "tpl.ex.gravel.layer", "material": "tpl.mat.gravel", "kind": "base", "pts": ["0", "A", "B", "C"] })],
    ));
    out.push(ex(
        "parking",
        "terrain",
        vec![p("base", l(1.0, 0.3), "len"), p("pave", l(5.0 / 12.0, 0.125), "len")],
        vec![
            json!({ "code": "A", "from": "0", "kind": "delta", "dx": 1, "dz": 0 }),
            json!({ "code": "B1", "from": "0", "kind": "vertical", "dz": "base" }),
            json!({ "code": "B2", "from": "A", "kind": "vertical", "dz": "base" }),
            json!({ "code": "S1", "from": "B1", "kind": "vertical", "dz": "pave" }),
            json!({ "code": "S2", "from": "B2", "kind": "vertical", "dz": "pave" }),
        ],
        vec![
            json!({ "name": "tpl.ex.parking.base", "material": "tpl.mat.aggregate", "kind": "base", "pts": ["0", "A", "B2", "B1"] }),
            json!({ "name": "tpl.ex.parking.surface", "material": "tpl.mat.asphalt", "kind": "surface", "pts": ["B1", "B2", "S2", "S1"] }),
        ],
    ));
    out.into_iter().flatten().collect()
}

/// `cleanUse(u, ids)`: one use of a template on one side (its params and targets cleaned).
pub fn clean_use(u: Option<&Value>, ids: &[String]) -> Option<Value> {
    let u = u.filter(|v| v.is_object())?;
    let tpl = u.get("tpl").and_then(Value::as_str).filter(|t| ids.iter().any(|x| x == t))?;
    let mut out = Map::new();
    out.insert("tpl".into(), Value::String(tpl.to_string()));
    if let Some(ps) = u.get("params").and_then(Value::as_object) {
        let mut m = Map::new();
        for (k, v) in ps.iter().take(MAX_PARAMS) {
            if key_ok(k)
                && let Some(x) = v.as_f64().filter(|x| x.is_finite() && x.abs() < 1e5)
            {
                m.insert(k.clone(), crate::js::jnum(x));
            }
        }
        if !m.is_empty() {
            out.insert("params".into(), Value::Object(m));
        }
    }
    if let Some(c) = crate::point_controls::clean_ctl(u.get("ctl")) {
        out.insert("ctl".into(), c);
    }
    if let Some(ts) = u.get("targets").and_then(Value::as_object) {
        let mut m = Map::new();
        for (k, f) in ts.iter().take(8) {
            if !code_ok(k) || !f.is_object() {
                continue;
            }
            let id = crate::js::string_of(f.get("id"));
            let kind = f.get("kind").and_then(Value::as_str).unwrap_or("");
            let ok = match kind {
                "feature" => {
                    id.len() <= 17
                        && id.starts_with('f')
                        && id.get(1..).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
                }
                "corridor" => id.starts_with('a') && id.get(1..).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit())),
                "alignment" => id.starts_with('a') && id.get(1..).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit())),
                "offset" => id.starts_with("oa") && id.get(2..).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit())),
                _ => false,
            };
            if ok {
                let mut o = Map::new();
                o.insert("kind".into(), Value::String(kind.into()));
                o.insert("id".into(), Value::String(id));
                if kind == "corridor"
                    && let Some(line) = f.get("line").cloned()
                {
                    o.insert("line".into(), line);
                }
                m.insert(k.clone(), Value::Object(o));
            }
        }
        if !m.is_empty() {
            out.insert("targets".into(), Value::Object(m));
        }
    }
    Some(Value::Object(out))
}

/// `cleanRegions(list, ids)`: a corridor's regions, sorted by station.
pub fn clean_regions(list: Option<&Value>, ids: &[String]) -> Option<Value> {
    let items = list?.as_array()?;
    let mut out: Vec<Value> = Vec::new();
    for r in items.iter().take(200) {
        if !r.is_object() {
            continue;
        }
        let Some(from) = r.get("from").and_then(Value::as_f64).filter(|x| x.is_finite()) else { continue };
        if out.iter().any(|x| (x.get("from").and_then(Value::as_f64).unwrap_or(0.0) - from).abs() < 1e-6) {
            continue;
        }
        let side = |s: Option<&Value>| -> Value {
            let uses: Vec<Value> =
                arr(s.and_then(|x| x.get("uses"))).iter().take(MAX_USES).filter_map(|u| clean_use(Some(u), ids)).collect();
            let end = clean_use(s.and_then(|x| x.get("end")), ids);
            let mut o = Map::new();
            o.insert("uses".into(), Value::Array(uses));
            o.insert("end".into(), end.unwrap_or(Value::Null));
            if s.and_then(|x| x.get("noEnd")) == Some(&Value::Bool(true)) && !o.get("end").is_some_and(|v| v.is_object()) {
                o.insert("noEnd".into(), Value::Bool(true));
            }
            Value::Object(o)
        };
        let l = side(r.get("L"));
        let rgt = side(r.get("R"));
        let empty = |s: &Value| arr(s.get("uses")).is_empty() && s.get("end").is_none_or(Value::is_null);
        if empty(&l) && empty(&rgt) {
            continue;
        }
        out.push(json!({ "from": from, "L": l, "R": rgt }));
        if out.len() >= MAX_REGIONS {
            break;
        }
    }
    out.sort_by(|a, b| {
        a.get("from")
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
            .partial_cmp(&b.get("from").and_then(Value::as_f64).unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    if out.is_empty() { None } else { Some(Value::Array(out)) }
}

/// `regionAt(regions, sta)`: the region a station falls in (-1 before the first).
pub fn region_at(regions: &[Value], sta: f64) -> i64 {
    let mut k = -1i64;
    for (i, r) in regions.iter().enumerate() {
        if r.get("from").and_then(Value::as_f64).unwrap_or(f64::INFINITY) <= sta + 1e-9 {
            k = i64::try_from(i).unwrap_or(k);
        }
    }
    k
}

/// `terrainQuantities(surface, clip, tpl, params, { cell })`: a terrain template draped on a surface inside a plan shape.
pub fn terrain_quantities(
    surface: Option<&crate::tin::Surface>,
    clip: Option<&Value>,
    tpl: &Value,
    params: Option<&Value>,
    cell: f64,
) -> Value {
    let layers = terrain_layers(tpl, params);
    let Some(surface) = surface else {
        return json!({ "ok": false, "why": "noground", "layers": [] });
    };
    let b = surface.bounds();
    let r = clip.filter(|c| c.get("inc").is_some());
    let poly: Option<Vec<Value>> = if r.is_none() { clip.and_then(|c| c.as_array()).filter(|a| a.len() >= 3).cloned() } else { None };
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let rb = r.and_then(|r| crate::terrain_regions::region_bounds(Some(r)));
    if let Some(poly) = &poly {
        for p in poly {
            let x = p.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let y = p.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    } else if let Some(rb) = &rb {
        x0 = rb.get("minX").and_then(Value::as_f64).unwrap_or(b.min_x);
        y0 = rb.get("minY").and_then(Value::as_f64).unwrap_or(b.min_y);
        x1 = rb.get("maxX").and_then(Value::as_f64).unwrap_or(b.max_x);
        y1 = rb.get("maxY").and_then(Value::as_f64).unwrap_or(b.max_y);
    } else {
        x0 = b.min_x;
        y0 = b.min_y;
        x1 = b.max_x;
        y1 = b.max_y;
    }
    let hole = |x: f64, y: f64| -> bool {
        if let Some(r) = r {
            !crate::terrain_regions::region_has(Some(r), x, y)
        } else if let Some(poly) = &poly {
            let ring: Vec<crate::geo::P2> =
                poly.iter().filter_map(|p| Some(crate::geo::P2 { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()? })).collect();
            ring.len() < 3 || !crate::tin::point_in_poly(x, y, &ring)
        } else {
            false
        }
    };
    let box_area = (x1 - x0) * (y1 - y0);
    let shape_area = if let Some(poly) = &poly { poly_area2(poly).abs() } else { box_area };
    if !(shape_area > 0.0) {
        return json!({ "ok": false, "why": "noshape", "layers": [] });
    }
    let c = if cell > 0.0 { cell } else { (shape_area / 20000.0).sqrt() };
    let h = c / 2.0;
    let (mut n, mut sloped, mut n_shape) = (0u64, 0.0f64, 0u64);
    let mut y = y0 + h;
    let mut guard = 0u64;
    while y < y1 && guard < 50_000_000 {
        let mut x = x0 + h;
        while x < x1 && guard < 50_000_000 {
            guard += 1;
            let px = x;
            x += c;
            if hole(px, y) {
                continue;
            }
            n_shape += 1;
            let Some(z) = surface.elevation_at(px, y, 1e-9) else { continue };
            if !z.is_finite() {
                continue;
            }
            n += 1;
            let zx1 = surface.elevation_at(px + h, y, 1e-9);
            let zx0 = surface.elevation_at(px - h, y, 1e-9);
            let zy1 = surface.elevation_at(px, y + h, 1e-9);
            let zy0 = surface.elevation_at(px, y - h, 1e-9);
            let gx = match (zx1, zx0) {
                (Some(a), Some(b)) if a.is_finite() && b.is_finite() => (a - b) / c,
                _ => 0.0,
            };
            let gy = match (zy1, zy0) {
                (Some(a), Some(b)) if a.is_finite() && b.is_finite() => (a - b) / c,
                _ => 0.0,
            };
            sloped += (1.0 + gx * gx + gy * gy).sqrt();
        }
        y += c;
    }
    let plan_area = n as f64 * c * c;
    let sloped_area = sloped * c * c;
    let shape_area_out = if r.is_some() { n_shape as f64 * c * c } else { shape_area };
    let out_layers: Vec<Value> = layers
        .iter()
        .map(|l| {
            let mut o = l.as_object().cloned().unwrap_or_default();
            let bottom = o.get("bottom").and_then(Value::as_f64).unwrap_or(0.0);
            let top = o.get("top").and_then(Value::as_f64).unwrap_or(0.0);
            let t = o.get("t").and_then(Value::as_f64).unwrap_or(0.0);
            o.insert("planArea".into(), crate::js::jnum(plan_area));
            o.insert("slopedArea".into(), crate::js::jnum(sloped_area));
            o.insert("volume".into(), crate::js::jnum(plan_area * t));
            o.insert(
                "where".into(),
                Value::String(
                    if bottom >= -1e-9 {
                        "on"
                    } else if top <= 1e-9 {
                        "below"
                    } else {
                        "both"
                    }
                    .into(),
                ),
            );
            Value::Object(o)
        })
        .collect();
    json!({
        "ok": n > 0, "why": if n > 0 { "" } else { "offground" }, "cells": n, "cell": crate::js::jnum(c),
        "planArea": crate::js::jnum(plan_area), "slopedArea": crate::js::jnum(sloped_area), "shapeArea": crate::js::jnum(shape_area_out),
        "layers": out_layers
    })
}

/// `templatesFile(list)`: the template library as a file `{format, version, templates}` (the `source` of each template
/// left out).
pub fn templates_file(list: &[Value]) -> Value {
    let templates: Vec<Value> = list
        .iter()
        .map(|t| {
            let mut o = t.as_object().cloned().unwrap_or_default();
            o.remove("source");
            Value::Object(o)
        })
        .collect();
    json!({ "format": TPL_FORMAT, "version": TPL_VERSION, "templates": templates })
}

/// `readTemplatesFile(obj, units)`: a template file (untrusted) → `{templates, notes}`; a bad format or a newer version
/// brings none (`notfile` / `newer`), the clean templates carry `source: "file"`, and the dropped count is noted.
pub fn read_templates_file(obj: Option<&Value>, units: &str) -> Value {
    let Some(obj) = obj.filter(|v| v.is_object()) else { return json!({ "templates": [], "notes": [{ "code": "notfile" }] }) };
    if obj.get("format").and_then(Value::as_str) != Some(TPL_FORMAT) {
        return json!({ "templates": [], "notes": [{ "code": "notfile" }] });
    }
    if obj.get("version").and_then(Value::as_i64) != Some(TPL_VERSION) {
        let v: String = crate::js::to_js_string(obj.get("version").unwrap_or(&Value::Null)).chars().take(10).collect();
        return json!({ "templates": [], "notes": [{ "code": "newer", "vars": { "v": v } }] });
    }
    let input = arr(obj.get("templates"));
    let mut templates: Vec<Value> = Vec::new();
    for x in input.iter().take(MAX_TEMPLATES) {
        if let Some(mut c) = clean_template(Some(x), units) {
            if let Some(o) = c.as_object_mut() {
                o.insert("source".into(), json!("file"));
            }
            templates.push(c);
        }
    }
    let dropped = input.len().saturating_sub(templates.len());
    let notes = if dropped > 0 { json!([{ "code": "dropped", "n": dropped }]) } else { json!([]) };
    json!({ "templates": templates, "notes": notes })
}

/// The project's templates as a file (`templatesFile(state.templates)`).
pub fn project_templates_file(state: &Value) -> Value {
    templates_file(arr(state.get("templates")))
}

/// `readTemplatesFile` then the project's templates updated in ONE undo step: a template whose id is already in the
/// project replaces it, the others are appended (up to MAX_TEMPLATES); the file's `source: "file"` is kept. Returns
/// `{ok, added, replaced, notes}` or `{ok: false, notes}` for a bad / newer file.
pub fn apply_templates_file(project: &mut crate::project::Project, obj: &Value, units: &str, label: &str) -> Value {
    let r = read_templates_file(Some(obj), units);
    let notes = r.get("notes").cloned().unwrap_or(json!([]));
    let ts = arr(r.get("templates"));
    if ts.is_empty() {
        return json!({ "ok": false, "added": 0, "replaced": 0, "notes": notes });
    }
    let (mut added, mut replaced) = (0usize, 0usize);
    let (mut a2, mut r2) = (0usize, 0usize);
    {
        let mut f = |st: &mut Value| {
            let mut list = arr(st.get("templates")).to_vec();
            for t in ts {
                let id = t.get("id").and_then(Value::as_str).unwrap_or("");
                if let Some(x) = list.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(id)) {
                    *x = t.clone();
                    r2 += 1;
                } else if list.len() < MAX_TEMPLATES {
                    list.push(t.clone());
                    a2 += 1;
                }
            }
            if let Some(o) = st.as_object_mut() {
                o.insert("templates".into(), Value::Array(list));
            }
        };
        project.change(label, &mut f);
    }
    std::mem::swap(&mut added, &mut a2);
    std::mem::swap(&mut replaced, &mut r2);
    json!({ "ok": true, "added": added, "replaced": replaced, "notes": notes })
}
