//! view-schemes.js (MW.299) — schemes that group and sort the Project browser's views by the properties you choose,
//! saved by name on the project in `CadCraft_ViewSchemes` (one IfcText per scheme "scheme-<n>", a "props" row with
//! each view's discipline/tag/stage and an "offer" row): clean schemes and properties, the two ready-made schemes,
//! saving/deleting schemes, setting view properties, and the grouping tree with natural sort. No DOM
//! (the JavaScript 0.14.0 `app/view-schemes.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use cc_io_ifc::model::Id;
use serde_json::{Map, Value as J};

use crate::api::R;
use crate::draw::writer::{W, row};
use crate::js::{self, locale_cmp, num_str, str_num};
use crate::wapi::P;

pub const SCHEMES_PSET: &str = "CadCraft_ViewSchemes";
pub const VIEW_PROPS: [&str; 7] = ["kind", "level", "scale", "discipline", "stage", "sheet", "tag"];
pub const SHEET_PROPS: [&str; 4] = ["discipline", "tag", "stage", "prefix"];
pub const ALL_PROPS: [&str; 8] = ["kind", "level", "scale", "discipline", "stage", "sheet", "tag", "prefix"];
pub const SORT_BYS: [&str; 4] = ["name", "number", "scale", "level"];
pub const DISCIPLINES: [&str; 6] = ["Architecture", "Structure", "Mechanical", "Electrical", "Plumbing", "Site"];
pub const MAX_SCHEMES: usize = 50;
pub const MAX_NAME: usize = 60;
pub const MAX_TEXT: usize = 60;
pub const MAX_PROPS: usize = 5000;

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn jobj(pairs: Vec<(&str, J)>) -> J {
    let mut m = Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    J::Object(m)
}
fn sval(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}
fn truthy(v: Option<&J>) -> bool {
    match v {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(J::String(s)) => !s.is_empty(),
        _ => true,
    }
}
fn js_number(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => str_num(s),
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(_) => f64::NAN,
    }
}
/// `text(s, n)`: control characters to spaces, whitespace folded, trimmed, cut to n.
pub fn text(s: Option<&J>, n: usize) -> String {
    let raw = sval(s);
    let mut out = String::new();
    for c in raw.chars() {
        let u = c as u32;
        if u <= 0x1f || u == 0x7f {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect()
}

/// `cleanSchemeName(s)`.
pub fn clean_scheme_name(v: Option<&J>) -> String {
    text(v, MAX_NAME)
}

/// `naturalCompare(a, b)`: numbers inside text compare as numbers; case-blind.
pub fn natural_compare(a: &str, b: &str) -> Ordering {
    locale_cmp(&a.to_lowercase(), &b.to_lowercase())
}

fn is_scheme_id(id: &str) -> bool {
    match id.strip_prefix("scheme-") {
        Some(rest) => !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()),
        None => false,
    }
}
fn num_of(id: &str) -> f64 {
    let cs: Vec<char> = id.chars().collect();
    let mut i = cs.len();
    while i > 0 && cs[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i == cs.len() {
        return 0.0;
    }
    let s: String = cs[i..].iter().collect();
    str_num(&s)
}

/// `cleanScheme(raw)`: an untrusted scheme, or None when it has no scheme-<n> id or no name.
pub fn clean_scheme(raw: &J) -> Option<J> {
    let o = raw.as_object()?;
    let id = sval(o.get("id"));
    let name = clean_scheme_name(o.get("name"));
    if !is_scheme_id(&id) || name.is_empty() {
        return None;
    }
    let mut group_by: Vec<J> = Vec::new();
    let mut gb_s: Vec<String> = Vec::new();
    if let Some(arr) = o.get("groupBy").and_then(J::as_array) {
        for p in arr {
            if let Some(ps) = p.as_str() {
                if ALL_PROPS.contains(&ps) && !gb_s.iter().any(|x| x == ps) && gb_s.len() < 3 {
                    gb_s.push(ps.to_string());
                    group_by.push(jstr(ps));
                }
            }
        }
    }
    let sort_in = o.get("sort").and_then(J::as_object);
    let by = sort_in.and_then(|s| s.get("by")).and_then(J::as_str).filter(|b| SORT_BYS.contains(b)).unwrap_or("name").to_string();
    let dir = if sort_in.and_then(|s| s.get("dir")).and_then(J::as_str) == Some("desc") { "desc" } else { "asc" };
    let mut filter = jstr("all");
    match o.get("filter") {
        Some(J::String(f)) if f == "on-sheet" || f == "not-on-sheet" => filter = J::String(f.clone()),
        Some(J::Object(f)) => {
            if let Some(prop) = f.get("prop").and_then(J::as_str) {
                if ALL_PROPS.contains(&prop) {
                    filter = jobj(vec![("prop", jstr(prop)), ("equals", jstr(&text(f.get("equals"), MAX_TEXT)))]);
                }
            }
        }
        _ => {}
    }
    Some(jobj(vec![
        ("id", jstr(&id)),
        ("name", jstr(&name)),
        ("groupBy", J::Array(group_by)),
        ("sort", jobj(vec![("by", jstr(&by)), ("dir", jstr(dir))])),
        ("filter", filter),
    ]))
}

/// `cleanSchemes(raw)`: clean schemes with unique ids, at most 50.
pub fn clean_schemes(raw: &J) -> Vec<J> {
    let Some(arr) = raw.as_array() else { return Vec::new() };
    let mut seen: HashSet<String> = HashSet::new();
    let mut out: Vec<J> = Vec::new();
    for r in arr {
        if let Some(s) = clean_scheme(r) {
            let id = sval(s.get("id"));
            if seen.insert(id) {
                out.push(s);
                if out.len() >= MAX_SCHEMES {
                    break;
                }
            }
        }
    }
    out
}

/// `KEY_OK`: plan/rcp/section/sheet/callout/elevation/drafting keys.
pub fn key_ok(k: &str) -> bool {
    let rest = match k.split_once(':') {
        Some((p, r)) => {
            if !["plan", "rcp", "section", "sheet", "callout", "elevation", "drafting"].contains(&p) {
                return false;
            }
            r
        }
        None => return false,
    };
    let cs: Vec<char> = rest.chars().collect();
    !cs.is_empty() && cs.len() <= 64 && cs.iter().all(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$' || *c == '-')
}

/// `cleanProps(raw)`: `{ key: { discipline, tag, stage } }` with empty fields left out, at most 5000 keys.
pub fn clean_props(raw: &J) -> J {
    let mut out = Map::new();
    let Some(o) = raw.as_object() else { return J::Object(out) };
    for (k, v) in o {
        if !key_ok(k) || !v.is_object() {
            continue;
        }
        let mut e = Map::new();
        for f in ["discipline", "tag", "stage"] {
            let x = text(v.get(f), MAX_TEXT);
            if !x.is_empty() {
                e.insert(f.to_string(), jstr(&x));
            }
        }
        if !e.is_empty() {
            out.insert(k.clone(), J::Object(e));
            if out.len() >= MAX_PROPS {
                break;
            }
        }
    }
    J::Object(out)
}

/// `readyMade()`: the two schemes a project is offered.
pub fn ready_made() -> Vec<J> {
    vec![
        jobj(vec![
            ("name", jstr("By level")),
            ("groupBy", J::Array(vec![jstr("level")])),
            ("sort", jobj(vec![("by", jstr("name")), ("dir", jstr("asc"))])),
            ("filter", jstr("all")),
        ]),
        jobj(vec![
            ("name", jstr("By discipline, then kind")),
            ("groupBy", J::Array(vec![jstr("discipline"), jstr("kind")])),
            ("sort", jobj(vec![("by", jstr("name")), ("dir", jstr("asc"))])),
            ("filter", jstr("all")),
        ]),
    ]
}

fn project_id(w: &W<'_>) -> Option<Id> {
    w.api.ids("IFCPROJECT", false).into_iter().next()
}

fn parse_obj(p: &P) -> Option<Map<String, J>> {
    match serde_json::from_str::<J>(&p.string()) {
        Ok(J::Object(o)) => Some(o),
        _ => None,
    }
}

/// `readSchemes(w)`: `{ schemes, props, offered }` from the project's `CadCraft_ViewSchemes` psets.
pub fn read_schemes(w: &mut W<'_>) -> R<J> {
    let mut raw: Vec<J> = Vec::new();
    let mut props = J::Object(Map::new());
    let mut offered = false;
    if let Some(pj) = project_id(w) {
        if let Some(ps) = w.read_pset(pj, SCHEMES_PSET)? {
            let mut entries: Vec<(String, P)> = ps.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            for (id, v) in entries {
                if id == "props" {
                    if let Some(o) = parse_obj(&v) {
                        props = clean_props(&J::Object(o));
                    }
                    continue;
                }
                if id == "offer" {
                    offered = v.string() == "done";
                    continue;
                }
                if let Some(mut o) = parse_obj(&v) {
                    o.insert("id".into(), jstr(&id));
                    raw.push(J::Object(o));
                }
            }
        }
    }
    raw.sort_by(|a, b| js::num_cmp(num_of(&sval(a.get("id"))), num_of(&sval(b.get("id")))));
    Ok(jobj(vec![("schemes", J::Array(clean_schemes(&J::Array(raw)))), ("props", props), ("offered", J::Bool(offered))]))
}

fn next_id(schemes: &[J]) -> String {
    let used: HashSet<i64> = schemes.iter().map(|s| num_of(&sval(s.get("id"))) as i64).collect();
    let mut n = 1i64;
    while used.contains(&n) {
        n += 1;
    }
    format!("scheme-{n}")
}

fn form(s: &J) -> String {
    let o = jobj(vec![
        ("name", s.get("name").cloned().unwrap_or(J::Null)),
        ("groupBy", s.get("groupBy").cloned().unwrap_or(J::Array(vec![]))),
        ("sort", s.get("sort").cloned().unwrap_or(J::Null)),
        ("filter", s.get("filter").cloned().unwrap_or(J::Null)),
    ]);
    serde_json::to_string(&o).unwrap_or_default()
}

fn op_result(w: &W<'_>, scheme: J) -> J {
    jobj(vec![("id", project_id(w).map(jnum).unwrap_or(J::Null)), ("ids", J::Array(vec![])), ("scheme", scheme)])
}

/// `saveScheme(spec)`: a scheme saved by name (a new one when it has no matching id); name/dup/max refusals.
pub fn save_scheme(w: &mut W<'_>, spec: &J) -> Result<J, String> {
    let cur = read_schemes(w).map_err(|e| e.0)?;
    let schemes = cur.get("schemes").and_then(J::as_array).cloned().unwrap_or_default();
    let name = clean_scheme_name(spec.get("name"));
    if name.is_empty() {
        return Err("model.err.vs.name".into());
    }
    let spec_id = sval(spec.get("id"));
    let id = if !spec_id.is_empty() && schemes.iter().any(|s| sval(s.get("id")) == spec_id) { Some(spec_id) } else { None };
    if id.is_none() && schemes.len() >= MAX_SCHEMES {
        return Err("model.err.vs.max".into());
    }
    if schemes
        .iter()
        .any(|s| sval(s.get("id")) != id.clone().unwrap_or_default() && sval(s.get("name")).to_lowercase() == name.to_lowercase())
    {
        return Err("model.err.vs.dup".into());
    }
    let use_id = id.unwrap_or_else(|| next_id(&schemes));
    let merged = {
        let mut m = match spec {
            J::Object(o) => o.clone(),
            _ => Map::new(),
        };
        m.insert("id".into(), jstr(&use_id));
        m.insert("name".into(), jstr(&name));
        J::Object(m)
    };
    let Some(s) = clean_scheme(&merged) else {
        return Err("model.err.vs.name".into());
    };
    let Some(pj) = project_id(w) else { return Err("model.err.noproject".into()) };
    w.upsert_pset(pj, SCHEMES_PSET, &[row(&use_id, "IFCTEXT", P::s(&form(&s)))]).map_err(|e| e.0)?;
    Ok(op_result(w, jstr(&use_id)))
}

/// `deleteScheme(id)`: its pset row cleared.
pub fn delete_scheme(w: &mut W<'_>, id: &str) -> Result<J, String> {
    let cur = read_schemes(w).map_err(|e| e.0)?;
    if !cur.get("schemes").and_then(J::as_array).is_some_and(|a| a.iter().any(|s| sval(s.get("id")) == id)) {
        return Err("model.err.vs.gone".into());
    }
    let Some(pj) = project_id(w) else { return Err("model.err.noproject".into()) };
    w.upsert_pset(pj, SCHEMES_PSET, &[row(id, "IFCTEXT", P::s(""))]).map_err(|e| e.0)?;
    Ok(op_result(w, J::Null))
}

/// `setViewProps(keys, fields)`: discipline, tag and/or stage on views or sheets; '' clears.
pub fn set_view_props(w: &mut W<'_>, keys: &[String], fields: &J) -> Result<J, String> {
    let cur = read_schemes(w).map_err(|e| e.0)?;
    let mut props = cur.get("props").and_then(J::as_object).cloned().unwrap_or_default();
    for k in keys {
        if !key_ok(k) {
            return Err("model.err.vs.view".into());
        }
        let mut e = props.get(k).and_then(J::as_object).cloned().unwrap_or_default();
        if let Some(fo) = fields.as_object() {
            for f in ["discipline", "tag", "stage"] {
                if let Some(v) = fo.get(f) {
                    let x = text(Some(v), MAX_TEXT);
                    if !x.is_empty() {
                        e.insert(f.to_string(), jstr(&x));
                    } else {
                        e.remove(f);
                    }
                }
            }
        }
        if !e.is_empty() {
            props.insert(k.clone(), J::Object(e));
        } else {
            props.remove(k);
        }
    }
    let cleaned = clean_props(&J::Object(props));
    let Some(pj) = project_id(w) else { return Err("model.err.noproject".into()) };
    w.upsert_pset(pj, SCHEMES_PSET, &[row("props", "IFCTEXT", P::s(&serde_json::to_string(&cleaned).unwrap_or_default()))])
        .map_err(|e| e.0)?;
    Ok(op_result(w, J::Null))
}

/// `addReadyMade()`: adds the two offered schemes whose names are free and marks the offer done.
pub fn add_ready_made(w: &mut W<'_>) -> Result<J, String> {
    let cur = read_schemes(w).map_err(|e| e.0)?;
    let mut all: Vec<J> = cur.get("schemes").and_then(J::as_array).cloned().unwrap_or_default();
    let mut rows = Vec::new();
    for r in ready_made() {
        let rname = sval(r.get("name"));
        if all.iter().any(|s| sval(s.get("name")).to_lowercase() == rname.to_lowercase()) {
            continue;
        }
        let id = next_id(&all);
        let mut m = match &r {
            J::Object(o) => o.clone(),
            _ => Map::new(),
        };
        m.insert("id".into(), jstr(&id));
        let Some(s) = clean_scheme(&J::Object(m)) else { continue };
        let sid = sval(s.get("id"));
        all.push(s.clone());
        rows.push(row(&sid, "IFCTEXT", P::s(&form(&s))));
    }
    rows.push(row("offer", "IFCTEXT", P::s("done")));
    let Some(pj) = project_id(w) else { return Err("model.err.noproject".into()) };
    w.upsert_pset(pj, SCHEMES_PSET, &rows).map_err(|e| e.0)?;
    Ok(op_result(w, J::Null))
}

/// `declineReadyMade()`: marks the offer done with no schemes added.
pub fn decline_ready_made(w: &mut W<'_>) -> Result<J, String> {
    let Some(pj) = project_id(w) else { return Err("model.err.noproject".into()) };
    w.upsert_pset(pj, SCHEMES_PSET, &[row("offer", "IFCTEXT", P::s("done"))]).map_err(|e| e.0)?;
    Ok(op_result(w, J::Null))
}

// ------------------------------------------------------------------------------------------------ grouping
fn has_prop(r: &J, prop: &str) -> bool {
    let list: &[&str] = if truthy(r.get("isSheet")) { &SHEET_PROPS } else { &VIEW_PROPS };
    list.contains(&prop)
}

fn value_of(r: &J, prop: &str) -> String {
    match prop {
        "scale" => {
            let s = js_number(r.get("scale"));
            if s > 0.0 { num_str(js::round(s)) } else { String::new() }
        }
        "level" => {
            if truthy(r.get("level")) {
                sval(r.get("level"))
            } else {
                String::new()
            }
        }
        _ => match r.get(prop) {
            None | Some(J::Null) => String::new(),
            Some(v) => sval(Some(v)),
        },
    }
}

/// `passes(r, scheme)`: does the record pass the scheme's filter?
pub fn passes(r: &J, scheme: &J) -> bool {
    let f = scheme.get("filter");
    match f {
        None | Some(J::Null) => true,
        Some(J::String(s)) if s == "all" => true,
        Some(J::String(s)) if s == "on-sheet" => truthy(r.get("sheet")),
        Some(J::String(s)) if s == "not-on-sheet" => !truthy(r.get("sheet")),
        Some(J::Object(f)) => {
            let Some(prop) = f.get("prop").and_then(J::as_str) else { return false };
            if !has_prop(r, prop) {
                return false;
            }
            value_of(r, prop).to_lowercase() == sval(f.get("equals")).to_lowercase()
        }
        _ => true,
    }
}

/// `countMatching(records, scheme)`.
pub fn count_matching(records: &[J], scheme: &J) -> usize {
    records.iter().filter(|r| passes(r, scheme)).count()
}

fn label_of(prop: &str, value: &str, sample: &J) -> J {
    if value.is_empty() {
        return J::Null;
    }
    match prop {
        "scale" => jstr(&format!("1:{value}")),
        "level" => {
            let ln = sval(sample.get("levelName"));
            if ln.is_empty() { jstr(value) } else { jstr(&ln) }
        }
        "kind" => {
            let kn = sval(sample.get("kindName"));
            if kn.is_empty() { jstr(value) } else { jstr(&kn) }
        }
        _ => jstr(value),
    }
}

#[derive(Clone)]
enum SortKey {
    Num(f64),
    Str(String),
}

fn sort_key(r: &J, by: &str) -> SortKey {
    match by {
        "number" => SortKey::Str(if truthy(r.get("number")) { sval(r.get("number")) } else { String::new() }),
        "level" => SortKey::Num(match r.get("elevation") {
            Some(J::Number(n)) => n.as_f64().filter(|x| x.is_finite()).unwrap_or(f64::INFINITY),
            _ => f64::INFINITY,
        }),
        "scale" => {
            let s = js_number(r.get("scale"));
            SortKey::Num(if s > 0.0 { s } else { f64::INFINITY })
        }
        _ => SortKey::Str(if truthy(r.get("name")) { sval(r.get("name")) } else { String::new() }),
    }
}

fn sort_views(list: &[J], sort: Option<&J>) -> Vec<J> {
    let by = sort.and_then(|s| s.get("by")).and_then(J::as_str).filter(|b| !b.is_empty()).unwrap_or("name").to_string();
    let dir: i32 = if sort.and_then(|s| s.get("dir")).and_then(J::as_str) == Some("desc") { -1 } else { 1 };
    let mut out = list.to_vec();
    out.sort_by(|a, b| {
        let x = sort_key(a, &by);
        let y = sort_key(b, &by);
        let c = match (&x, &y) {
            (SortKey::Num(x), SortKey::Num(y)) => {
                if x == y {
                    Ordering::Equal
                } else if x < y {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            _ => {
                let sx = match &x {
                    SortKey::Num(n) => num_str(*n),
                    SortKey::Str(s) => s.clone(),
                };
                let sy = match &y {
                    SortKey::Num(n) => num_str(*n),
                    SortKey::Str(s) => s.clone(),
                };
                natural_compare(&sx, &sy)
            }
        };
        let mut r = if c != Ordering::Equal { if dir < 0 { c.reverse() } else { c } } else { Ordering::Equal };
        if r == Ordering::Equal {
            r = natural_compare(&sval(a.get("name")), &sval(b.get("name")));
        }
        if r == Ordering::Equal {
            r = natural_compare(&sval(a.get("key")), &sval(b.get("key")));
        }
        r
    });
    out
}

fn elev_of(n: &J) -> f64 {
    match n.get("elevation") {
        Some(J::Number(x)) => x.as_f64().filter(|v| v.is_finite()).unwrap_or(f64::INFINITY),
        _ => f64::INFINITY,
    }
}

/// `groupViews(records, scheme)`: `{ total, nodes, views }`; leaf nodes hold views, a flat list has views and no nodes.
pub fn group_views(records: &[J], scheme: &J) -> J {
    let list: Vec<J> = records.iter().filter(|r| passes(r, scheme)).cloned().collect();
    let group_by: Vec<String> = scheme
        .get("groupBy")
        .and_then(J::as_array)
        .map(|a| a.iter().filter_map(J::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    let by: Vec<String> = group_by.iter().filter(|p| list.is_empty() || list.iter().any(|r| has_prop(r, p))).cloned().collect();
    fn build(rows: &[J], depth: usize, by: &[String], scheme: &J) -> (Vec<J>, Vec<J>) {
        if depth >= by.len() {
            return (Vec::new(), sort_views(rows, scheme.get("sort")));
        }
        let prop = by[depth].as_str();
        let mut keys: Vec<String> = Vec::new();
        let mut groups: Vec<Vec<J>> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for r in rows {
            let v = if has_prop(r, prop) { value_of(r, prop) } else { String::new() };
            let idx = match at.get(&v) {
                Some(i) => *i,
                None => {
                    at.insert(v.clone(), keys.len());
                    keys.push(v.clone());
                    groups.push(Vec::new());
                    keys.len() - 1
                }
            };
            groups[idx].push(r.clone());
        }
        let mut nodes: Vec<J> = Vec::new();
        for (i, value) in keys.iter().enumerate() {
            let rs = &groups[i];
            let (children, views) = build(rs, depth + 1, by, scheme);
            let sample = rs.first().cloned().unwrap_or(J::Null);
            let elevation = match sample.get("elevation") {
                Some(v) if !v.is_null() => v.clone(),
                _ => J::Null,
            };
            nodes.push(jobj(vec![
                ("prop", jstr(prop)),
                ("value", jstr(value)),
                ("label", label_of(prop, value, &sample)),
                ("count", jnum(rs.len() as f64)),
                ("elevation", elevation),
                ("children", J::Array(children)),
                ("views", J::Array(views)),
            ]));
        }
        nodes.sort_by(|a, b| {
            let av = sval(a.get("value"));
            let bv = sval(b.get("value"));
            if av.is_empty() || bv.is_empty() {
                return if av.is_empty() == bv.is_empty() {
                    Ordering::Equal
                } else if av.is_empty() {
                    Ordering::Greater
                } else {
                    Ordering::Less
                };
            }
            match prop {
                "level" => js::num_cmp(elev_of(a), elev_of(b)).then_with(|| natural_compare(&sval(a.get("label")), &sval(b.get("label")))),
                "scale" => js::num_cmp(str_num(&av), str_num(&bv)),
                _ => natural_compare(&sval(a.get("label")), &sval(b.get("label"))),
            }
        });
        (nodes, Vec::new())
    }
    let (nodes, views) = build(&list, 0, &by, scheme);
    jobj(vec![("total", jnum(list.len() as f64)), ("nodes", J::Array(nodes)), ("views", J::Array(views))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }

    fn strip_node(n: &J) -> J {
        let children: Vec<J> = n.get("children").and_then(J::as_array).map(|a| a.iter().map(strip_node).collect()).unwrap_or_default();
        let views: Vec<J> = n
            .get("views")
            .and_then(J::as_array)
            .map(|a| a.iter().map(|v| v.get("key").cloned().unwrap_or(J::Null)).collect())
            .unwrap_or_default();
        let elevation = match n.get("elevation") {
            Some(J::Number(x)) => x.as_f64().filter(|v| v.is_finite()).map(jnum).unwrap_or(J::Null),
            _ => J::Null,
        };
        jobj(vec![
            ("prop", n.get("prop").cloned().unwrap_or(J::Null)),
            ("value", n.get("value").cloned().unwrap_or(J::Null)),
            ("label", n.get("label").cloned().unwrap_or(J::Null)),
            ("count", n.get("count").cloned().unwrap_or(J::Null)),
            ("elevation", elevation),
            ("children", J::Array(children)),
            ("views", J::Array(views)),
        ])
    }
    fn strip_group(g: &J) -> J {
        let nodes: Vec<J> = g.get("nodes").and_then(J::as_array).map(|a| a.iter().map(strip_node).collect()).unwrap_or_default();
        let views: Vec<J> = g
            .get("views")
            .and_then(J::as_array)
            .map(|a| a.iter().map(|v| v.get("key").cloned().unwrap_or(J::Null)).collect())
            .unwrap_or_default();
        jobj(vec![("total", g.get("total").cloned().unwrap_or(J::Null)), ("nodes", J::Array(nodes)), ("views", J::Array(views))])
    }

    #[test]
    fn view_schemes_clean_passes_and_grouping_match_the_js_oracle() {
        let o = j(include_str!("doc_view_schemes_oracle.json"));
        assert_eq!(
            json!({
                "pset": SCHEMES_PSET,
                "viewProps": VIEW_PROPS,
                "sheetProps": SHEET_PROPS,
                "allProps": ALL_PROPS,
                "sortBys": SORT_BYS,
                "disciplines": DISCIPLINES,
                "maxSchemes": MAX_SCHEMES,
                "maxName": MAX_NAME,
                "maxText": MAX_TEXT,
                "maxProps": MAX_PROPS
            }),
            o["consts"]
        );
        assert_eq!(
            json!([
                natural_compare("Plan 2", "Plan 10") == Ordering::Less,
                natural_compare("plan 10", "Plan 2") == Ordering::Greater,
                natural_compare("a", "A") == Ordering::Equal,
                natural_compare("", "x") == Ordering::Less
            ]),
            json!([
                o["natural"][0].as_f64().map(|x| x < 0.0),
                o["natural"][1].as_f64().map(|x| x > 0.0),
                o["natural"][2].as_f64().map(|x| x == 0.0),
                o["natural"][3].as_f64().map(|x| x < 0.0)
            ])
        );
        assert_eq!(
            J::Array(
                ["  My   scheme ", "a\u{1}b\tc", "", &"x".repeat(80)].iter().map(|s| jstr(&clean_scheme_name(Some(&jstr(s))))).collect()
            ),
            o["cleanName"]
        );
        let cs = |v: J| -> J { clean_scheme(&v).unwrap_or(J::Null) };
        assert_eq!(
            json!([
                cs(J::Null),
                cs(json!({})),
                cs(json!({"id": "bad", "name": "X"})),
                cs(
                    json!({"id": "scheme-1", "name": " By level ", "groupBy": ["level", "level", "kind", "prefix", "nope", "discipline", "tag"], "sort": {"by": "scale", "dir": "desc"}, "filter": "on-sheet"})
                ),
                cs(
                    json!({"id": "scheme-2", "name": "Custom", "groupBy": "no", "sort": {"by": "evil", "dir": "asc"}, "filter": {"prop": "tag", "equals": " fire  wall "}})
                ),
                cs(json!({"id": "scheme-3", "name": "BadFilter", "filter": {"prop": "nope", "equals": "x"}})),
                cs(json!({"id": "scheme-4", "name": "NotOn", "filter": "not-on-sheet"})),
                cs(json!({"id": "scheme-5", "name": "BadDir", "sort": {"by": "number", "dir": "up"}, "filter": "evil"}))
            ]),
            o["cleanScheme"]
        );
        let cschemes = json!([{"id": "scheme-2", "name": "Two"}, {"id": "scheme-1", "name": "One"}, {"id": "scheme-2", "name": "Dup"}, null, {"id": "scheme-3", "name": ""}]);
        assert_eq!(J::Array(clean_schemes(&cschemes)), o["cleanSchemes"]);
        let cp = clean_props(
            &json!({"plan:0aBcDeFgHiJkLmNoPqRsTu": {"discipline": " Fire ", "tag": "A\u{1}B", "stage": ""}, "bad key": {"tag": "x"}, "sheet:sheet-3": {"prefix": "A", "tag": "  T  ", "stage": "IFC"}, "elevation:north": {"discipline": "Arch", "tag": "", "stage": ""}, "drafting:drafting-1": {}}),
        );
        assert_eq!(json!([clean_props(&J::Null), cp]), o["cleanProps"]);
        assert_eq!(J::Array(ready_made()), o["readyMade"]);

        let records = json!([
            {"key": "plan:0aBcDeFgHiJkLmNoPqRsTu", "name": "Plan 10", "kind": "plan", "kindName": "Floor plan", "level": "lvl1", "levelName": "Level 1", "elevation": 0, "scale": 100, "discipline": "Architecture", "stage": "DD", "tag": "fire", "sheet": "A-101", "number": "A-101"},
            {"key": "plan:1aBcDeFgHiJkLmNoPqRsTu", "name": "Plan 2", "kind": "plan", "level": "lvl1", "levelName": "Level 1", "elevation": 0, "scale": 50, "discipline": "Structure", "stage": "", "tag": "", "sheet": "", "number": ""},
            {"key": "section:0aBcDeFgHiJkLmNoPqRsTu", "name": "Section A", "kind": "section", "level": "lvl2", "levelName": "Level 2", "elevation": 3000, "scale": 100, "discipline": "Architecture", "stage": "DD", "tag": "", "sheet": "A-102", "number": "A-102"},
            {"key": "sheet:sheet-3", "name": "Sheet 3", "isSheet": true, "discipline": "Architecture", "tag": "fire", "stage": "DD", "prefix": "A"},
            {"key": "plan:2aBcDeFgHiJkLmNoPqRsTu", "name": "Plan unplaced", "kind": "plan", "level": "", "levelName": "", "elevation": null, "scale": 0, "sheet": ""},
            {"key": "elevation:east", "name": "East", "kind": "elevation", "level": "", "scale": 100, "sheet": ""}
        ]);
        let recs = records.as_array().cloned().unwrap_or_default();
        let scheme_level = clean_scheme(
            &json!({"id": "scheme-1", "name": "By level", "groupBy": ["level"], "sort": {"by": "name", "dir": "asc"}, "filter": "all"}),
        )
        .unwrap_or(J::Null);
        let scheme_disc = clean_scheme(&json!({"id": "scheme-2", "name": "By discipline, then kind", "groupBy": ["discipline", "kind"], "sort": {"by": "scale", "dir": "desc"}, "filter": "all"})).unwrap_or(J::Null);
        let scheme_tag = clean_scheme(&json!({"id": "scheme-3", "name": "Tagged", "groupBy": ["tag"], "sort": {"by": "number", "dir": "asc"}, "filter": {"prop": "tag", "equals": "fire"}})).unwrap_or(J::Null);
        let bools = |scheme: J| -> J { J::Array(recs.iter().map(|r| J::Bool(passes(r, &scheme))).collect()) };
        assert_eq!(
            json!([
                bools(scheme_tag.clone()),
                bools(json!({"filter": "on-sheet"})),
                bools(json!({"filter": "not-on-sheet"})),
                bools(json!({"filter": {"prop": "level", "equals": "LVL1"}}))
            ]),
            o["passes"]
        );
        assert_eq!(
            json!([
                jnum(count_matching(&recs, &scheme_level) as f64),
                jnum(count_matching(&recs, &scheme_tag) as f64),
                jnum(count_matching(&recs, &json!({"filter": "on-sheet"})) as f64)
            ]),
            o["counts"]
        );
        assert_eq!(strip_group(&group_views(&recs, &scheme_level)), o["groupLevel"]);
        assert_eq!(strip_group(&group_views(&recs, &scheme_disc)), o["groupDisc"]);
        assert_eq!(strip_group(&group_views(&recs, &json!({"groupBy": [], "sort": {"by": "number", "dir": "desc"}}))), o["groupNone"]);
        assert_eq!(strip_group(&group_views(&[], &scheme_level)), o["groupEmpty"]);
        let gl = group_views(&recs, &json!({"groupBy": ["level"], "sort": {"by": "level", "dir": "desc"}}));
        let heads: Vec<J> = gl
            .get("nodes")
            .and_then(J::as_array)
            .map(|a| {
                a.iter()
                    .map(|n| {
                        json!([
                            n.get("value").cloned().unwrap_or(J::Null),
                            n.get("label").cloned().unwrap_or(J::Null),
                            n.get("count").cloned().unwrap_or(J::Null)
                        ])
                    })
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(J::Array(heads), o["groupLevelSort"]);
    }

    #[test]
    fn view_schemes_pset_round_trip() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = crate::draw::editor::Editor::open(std::sync::Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            let cur = read_schemes(&mut w).unwrap();
            assert_eq!((cur["schemes"].as_array().map(Vec::len), cur["offered"].clone()), (Some(0), json!(false)));
            w.begin();
            let saved = save_scheme(
                &mut w,
                &json!({"name": " By level ", "groupBy": ["level"], "sort": {"by": "name", "dir": "asc"}, "filter": "all"}),
            )
            .unwrap();
            assert_eq!(saved["scheme"], json!("scheme-1"));
            assert_eq!(save_scheme(&mut w, &json!({"name": "  "})).unwrap_err(), "model.err.vs.name");
            assert_eq!(save_scheme(&mut w, &json!({"name": "by level"})).unwrap_err(), "model.err.vs.dup");
            let saved2 = save_scheme(
                &mut w,
                &json!({"name": "Custom", "groupBy": ["discipline", "kind"], "filter": {"prop": "tag", "equals": "fire"}}),
            )
            .unwrap();
            assert_eq!(saved2["scheme"], json!("scheme-2"));
            assert_eq!(delete_scheme(&mut w, "scheme-99").unwrap_err(), "model.err.vs.gone");
            assert_eq!(set_view_props(&mut w, &["bad key".to_string()], &json!({"tag": "x"})).unwrap_err(), "model.err.vs.view");
            set_view_props(
                &mut w,
                &["plan:0aBcDeFgHiJkLmNoPqRsTu".to_string(), "sheet:sheet-3".to_string()],
                &json!({"discipline": " Fire ", "tag": "A B"}),
            )
            .unwrap();
            set_view_props(&mut w, &["sheet:sheet-3".to_string()], &json!({"tag": ""})).unwrap();
            let cur = read_schemes(&mut w).unwrap();
            assert_eq!(cur["props"]["plan:0aBcDeFgHiJkLmNoPqRsTu"], json!({"discipline": "Fire", "tag": "A B"}));
            assert_eq!(cur["props"]["sheet:sheet-3"], json!({"discipline": "Fire"}));
            // addReadyMade: adds By discipline, then kind (By level exists) and marks the offer done
            add_ready_made(&mut w).unwrap();
            let cur = read_schemes(&mut w).unwrap();
            assert_eq!(cur["offered"], json!(true));
            assert_eq!(cur["schemes"].as_array().map(Vec::len), Some(3));
            // addReadyMade again is a no-op on schemes
            add_ready_made(&mut w).unwrap();
            let cur = read_schemes(&mut w).unwrap();
            assert_eq!(cur["schemes"].as_array().map(Vec::len), Some(3));
            delete_scheme(&mut w, "scheme-1").unwrap();
            let cur = read_schemes(&mut w).unwrap();
            assert_eq!(cur["schemes"][0]["id"], json!("scheme-2"));
            decline_ready_made(&mut w).unwrap();
            assert_eq!(read_schemes(&mut w).unwrap()["offered"], json!(true));
        }
    }
}
