//! looks.js + view-looks.js (MW.63) — the two ready looks for the Color tab (White model, Pastel by kind) as the
//! shape `colorBy` returns, their colour schemes read and applied, the colour a plan fills an element with, elevation
//! and section faces painted far to near, and the look a view shows kept in the project's `CadCraft_ViewLooks` pset
//! (one IfcText per view key: `{ format: 'cadcraft-viewlook', version: 1, look, keepGlass, scheme? }`). No DOM
//! (the JavaScript 0.14.0 `app/looks.js` and `app/view-looks.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use cc_io_ifc::model::Id;
use serde_json::{Map, Value as J};

use crate::api::R;
use crate::draw::writer::{W, row};
use crate::js::{self, num_str, str_num};
use crate::props::Index;
use crate::wapi::P;

pub const KINDS: [&str; 11] = ["wall", "floor", "roof", "door", "window", "stair", "furniture", "structure", "services", "site", "other"];
pub const LOOKS: [&str; 2] = ["white", "pastel"];
pub const FACE_CAP: usize = 40000;

const GROUPS: [(&str, &[&str]); 10] = [
    ("wall", &["IfcWall", "IfcCurtainWall"]),
    ("floor", &["IfcSlab", "IfcCovering", "IfcPlate"]),
    ("roof", &["IfcRoof"]),
    ("door", &["IfcDoor"]),
    ("window", &["IfcWindow"]),
    ("stair", &["IfcStair", "IfcRamp", "IfcRailing"]),
    ("furniture", &["IfcFurniture", "IfcFurnishing", "IfcSystemFurniture"]),
    ("structure", &["IfcColumn", "IfcBeam", "IfcMember", "IfcFooting", "IfcPile"]),
    (
        "services",
        &[
            "IfcPipe",
            "IfcDuct",
            "IfcCable",
            "IfcFlow",
            "IfcDistribution",
            "IfcAirTerminal",
            "IfcSanitaryTerminal",
            "IfcLightFixture",
            "IfcOutlet",
            "IfcAlarm",
            "IfcFireSuppression",
            "IfcElectric",
            "IfcPump",
            "IfcBoiler",
            "IfcValve",
            "IfcFan",
            "IfcTank",
            "IfcSwitchingDevice",
            "IfcSensor",
            "IfcActuator",
        ],
    ),
    ("site", &["IfcGeographicElement", "IfcSite", "IfcSign", "IfcTransportElement"]),
];

const PASTEL_LIGHT: [(&str, &str); 11] = [
    ("wall", "#F5A58F"),
    ("floor", "#E6D9A0"),
    ("roof", "#C9A6D9"),
    ("door", "#F7C070"),
    ("window", "#A0D8F0"),
    ("stair", "#B2E08C"),
    ("furniture", "#F2A6C6"),
    ("structure", "#9FAEEE"),
    ("services", "#86E3CC"),
    ("site", "#E4EA78"),
    ("other", "#D9D9D9"),
];
const PASTEL_DARK: [(&str, &str); 11] = [
    ("wall", "#E39A86"),
    ("floor", "#C4B38A"),
    ("roof", "#AE87BF"),
    ("door", "#E0A04E"),
    ("window", "#6FBCE0"),
    ("stair", "#8CCB66"),
    ("furniture", "#D88CB0"),
    ("structure", "#8294DC"),
    ("services", "#5FC9B0"),
    ("site", "#C9CE5A"),
    ("other", "#A9AEB4"),
];
const WHITE_LIGHT: &str = "#ffffff";
const WHITE_DARK: &str = "#d8dde3";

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

fn pastel(theme: &str, kind: &str) -> &'static str {
    let table: &[(&str, &str); 11] = if theme == "dark" { &PASTEL_DARK } else { &PASTEL_LIGHT };
    table.iter().find(|(k, _)| *k == kind).map(|(_, v)| *v).unwrap_or("#D9D9D9")
}

/// The looks' constants as JSON (`{ kinds, looks, pastel, white }`).
pub fn looks_consts_json() -> J {
    let mut pl = Map::new();
    let mut pd = Map::new();
    for k in KINDS {
        pl.insert(k.to_string(), jstr(pastel("light", k)));
        pd.insert(k.to_string(), jstr(pastel("dark", k)));
    }
    jobj(vec![
        ("kinds", J::Array(KINDS.iter().map(|k| jstr(k)).collect())),
        ("looks", J::Array(LOOKS.iter().map(|k| jstr(k)).collect())),
        ("pastel", jobj(vec![("light", J::Object(pl)), ("dark", J::Object(pd))])),
        ("white", jobj(vec![("light", jstr(WHITE_LIGHT)), ("dark", jstr(WHITE_DARK))])),
    ])
}

/// `kindOf(cls)`: the first kind whose class prefix `cls` starts with, else 'other'.
pub fn kind_of(cls: &str) -> &'static str {
    for (k, ps) in GROUPS {
        if ps.iter().any(|p| cls.starts_with(p)) {
            return k;
        }
    }
    "other"
}

fn glass_of(cls: &str) -> bool {
    cls.starts_with("IfcWindow") || cls.starts_with("IfcCurtainWall")
}

fn build(ix: &Index, rows: &[J], glass: bool) -> (Vec<J>, J) {
    let mut legend: Vec<J> = rows
        .iter()
        .map(|r| {
            let mut m = match r {
                J::Object(o) => o.clone(),
                _ => Map::new(),
            };
            m.insert("keys".into(), J::Array(vec![]));
            J::Object(m)
        })
        .collect();
    let mut at: HashMap<String, usize> = HashMap::new();
    for (i, l) in legend.iter().enumerate() {
        at.insert(sval(l.get("value")), i);
    }
    for id in &ix.ids {
        let cls = ix.value("cls", *id).map(|p| p.text()).unwrap_or_default();
        if glass && glass_of(&cls) {
            continue;
        }
        let key = if rows.len() == 1 { "all".to_string() } else { kind_of(&cls).to_string() };
        if let Some(idx) = at.get(&key).copied() {
            if let Some(l) = legend.get_mut(idx).and_then(J::as_object_mut) {
                let k = ix.key_base + id;
                if let Some(J::Array(keys)) = l.get_mut("keys") {
                    keys.push(jnum(k));
                }
            }
        }
    }
    let mut color_of = Map::new();
    for l in legend.iter_mut() {
        let keys = l.get("keys").and_then(J::as_array).cloned().unwrap_or_default();
        let color = sval(l.get("color"));
        if let Some(o) = l.as_object_mut() {
            o.insert("count".into(), jnum(keys.len() as f64));
        }
        for k in &keys {
            color_of.insert(num_str(js_number(Some(k))), jstr(&color));
        }
    }
    if rows.len() != 1 {
        legend.retain(|l| l.get("count").and_then(J::as_f64).unwrap_or(0.0) > 0.0);
    }
    (legend, J::Object(color_of))
}

/// `lookBy(ix, look, { theme, keepGlass })`: the look as the shape `colorBy` returns (`colorOf` an object keyed
/// by the key number as text).
pub fn look_by(ix: &Index, look: &str, theme: &str, keep_glass: bool) -> J {
    let th = if theme == "dark" { "dark" } else { "light" };
    if look == "white" {
        let white = if th == "dark" { WHITE_DARK } else { WHITE_LIGHT };
        let rows = vec![jobj(vec![("label", jstr("white")), ("value", jstr("all")), ("color", jstr(white))])];
        let (legend, color_of) = build(ix, &rows, keep_glass);
        return jobj(vec![
            ("kind", jstr("category")),
            ("look", jstr("white")),
            ("keepGlass", J::Bool(keep_glass)),
            ("legend", J::Array(legend)),
            ("colorOf", color_of),
        ]);
    }
    let rows: Vec<J> = KINDS
        .iter()
        .map(|k| jobj(vec![("label", jstr(k)), ("value", jstr(k)), ("kind", jstr(k)), ("color", jstr(pastel(th, k)))]))
        .collect();
    let (legend, color_of) = build(ix, &rows, false);
    jobj(vec![
        ("kind", jstr("category")),
        ("look", jstr("pastel")),
        ("keepGlass", J::Bool(false)),
        ("legend", J::Array(legend)),
        ("colorOf", color_of),
    ])
}

/// `lookSchemeOf(c)`: the look's colours as a colour scheme.
pub fn look_scheme_of(c: &J) -> J {
    let look = sval(c.get("look"));
    let mut m = Map::new();
    m.insert("format".into(), jstr("bimcraft-color-scheme"));
    m.insert("version".into(), jnum(1.0));
    m.insert("look".into(), jstr(&look));
    m.insert("keepGlass".into(), J::Bool(truthy(c.get("keepGlass"))));
    if look == "white" {
        let white = c
            .get("legend")
            .and_then(J::as_array)
            .and_then(|a| a.first())
            .map(|l| l.get("color").cloned().unwrap_or(J::Null))
            .unwrap_or(J::Null);
        m.insert("white".into(), white);
    } else {
        let legend = c.get("legend").and_then(J::as_array).cloned().unwrap_or_default();
        let kinds: Vec<J> = KINDS
            .iter()
            .map(|k| {
                let color = legend
                    .iter()
                    .find(|l| sval(l.get("kind")) == *k)
                    .map(|l| {
                        let col = sval(l.get("color"));
                        if col.is_empty() { pastel("light", k).to_string() } else { col }
                    })
                    .unwrap_or_else(|| pastel("light", k).to_string());
                jobj(vec![("kind", jstr(k)), ("color", jstr(&color))])
            })
            .collect();
        m.insert("kinds".into(), J::Array(kinds));
    }
    J::Object(m)
}

fn hex_color(v: Option<&J>) -> Option<String> {
    match v {
        Some(J::String(s)) => {
            let cs: Vec<char> = s.chars().collect();
            if cs.len() == 7 && cs[0] == '#' && cs[1..].iter().all(|c| c.is_ascii_hexdigit()) { Some(s.to_lowercase()) } else { None }
        }
        _ => None,
    }
}

/// `readLookScheme(o)`: `{ ok, scheme }` or `{ ok: false, error: look | rows }`.
pub fn read_look_scheme(o: &J) -> J {
    let look = sval(o.get("look"));
    if !LOOKS.contains(&look.as_str()) {
        return jobj(vec![("ok", J::Bool(false)), ("error", jstr("look"))]);
    }
    let mut m = Map::new();
    if let Some(f) = o.get("format") {
        if !f.is_null() {
            m.insert("format".into(), f.clone());
        }
    }
    m.insert("version".into(), jnum(1.0));
    m.insert("look".into(), jstr(&look));
    m.insert("keepGlass".into(), J::Bool(o.get("keepGlass").and_then(J::as_bool) != Some(false)));
    if look == "white" {
        match hex_color(o.get("white")) {
            Some(w) => {
                m.insert("white".into(), jstr(&w));
            }
            None => return jobj(vec![("ok", J::Bool(false)), ("error", jstr("rows"))]),
        }
    } else {
        let Some(arr) = o.get("kinds").and_then(J::as_array) else {
            return jobj(vec![("ok", J::Bool(false)), ("error", jstr("rows"))]);
        };
        let kinds: Vec<J> = KINDS
            .iter()
            .map(|k| {
                let found = arr.iter().find(|x| x.is_object() && sval(x.get("kind")) == *k);
                let color = found.and_then(|x| hex_color(x.get("color"))).unwrap_or_else(|| pastel("light", k).to_string());
                jobj(vec![("kind", jstr(k)), ("color", jstr(&color))])
            })
            .collect();
        m.insert("kinds".into(), J::Array(kinds));
    }
    jobj(vec![("ok", J::Bool(true)), ("scheme", J::Object(m))])
}

/// `applyLookScheme(ix, s)`: the look's shape with the scheme's colours.
pub fn apply_look_scheme(ix: &Index, s: &J) -> J {
    let look = sval(s.get("look"));
    let is_white = look == "white";
    let rows: Vec<J> = if is_white {
        vec![jobj(vec![
            ("label", jstr("white")),
            ("value", jstr("all")),
            ("color", s.get("color_white").cloned().unwrap_or_else(|| s.get("white").cloned().unwrap_or(J::Null))),
        ])]
    } else {
        s.get("kinds")
            .and_then(J::as_array)
            .map(|a| {
                a.iter()
                    .map(|x| {
                        let k = sval(x.get("kind"));
                        jobj(vec![
                            ("label", jstr(&k)),
                            ("value", jstr(&k)),
                            ("kind", jstr(&k)),
                            ("color", x.get("color").cloned().unwrap_or(J::Null)),
                        ])
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let keep = is_white && truthy(s.get("keepGlass"));
    let (legend, color_of) = build(ix, &rows, keep);
    jobj(vec![
        ("kind", jstr("category")),
        ("look", jstr(&look)),
        ("keepGlass", J::Bool(keep)),
        ("legend", J::Array(legend)),
        ("colorOf", color_of),
        ("missing", J::Bool(false)),
        ("unmatched", jnum(0.0)),
        ("scheme", J::Bool(true)),
    ])
}

/// `lookFill(legend, key)`: the colour a plan fills an element with while a look is on, or None.
pub fn look_fill(legend: Option<&J>, key: f64) -> Option<String> {
    let legend = legend?;
    if !truthy(legend.get("look")) {
        return None;
    }
    let co = legend.get("colorOf")?.as_object()?;
    match co.get(&num_str(key)) {
        Some(J::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(J::Number(n)) => Some(num_str(n.as_f64().unwrap_or(f64::NAN))),
        _ => None,
    }
}

type Resolver = Arc<dyn Fn(&str) -> Option<J> + Send + Sync>;

fn resolver_store() -> &'static Mutex<Option<Resolver>> {
    static STORE: OnceLock<Mutex<Option<Resolver>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(None))
}

/// `setLookResolver(f)`: the page says how a view key becomes a legend (`None` clears it).
pub fn set_look_resolver(f: Option<Resolver>) {
    let mut g = resolver_store().lock().unwrap_or_else(PoisonError::into_inner);
    *g = f;
}

/// `lookFor(key)`: the legend a view key resolves to, or None.
pub fn look_for(key: &str) -> Option<J> {
    if key.is_empty() {
        return None;
    }
    let f = {
        let g = resolver_store().lock().unwrap_or_else(PoisonError::into_inner);
        g.clone()
    };
    let f = f?;
    match f(key) {
        Some(v) if truthy(Some(&v)) => Some(v),
        _ => None,
    }
}

/// `lookFaces(view, legend)`: elevation and section faces far to near as fill runs `[{ key, color, polys }]`.
pub fn look_faces(view: &J, legend: Option<&J>) -> Vec<J> {
    let Some(legend) = legend else { return Vec::new() };
    if !truthy(legend.get("look")) {
        return Vec::new();
    }
    let Some(faces) = view.get("faces").and_then(J::as_array) else { return Vec::new() };
    if faces.is_empty() {
        return Vec::new();
    }
    let mut all: Vec<(J, String, J, f64)> = Vec::new();
    for f in faces {
        let key = js_number(f.get("key"));
        let Some(c) = look_fill(Some(legend), key) else { continue };
        if let Some(tris) = f.get("tri").and_then(J::as_array) {
            for t in tris {
                let d = (js_number(t.get(2)) + js_number(t.get(5)) + js_number(t.get(8))) / 3.0;
                all.push((f.get("key").cloned().unwrap_or(J::Null), c.clone(), t.clone(), d));
            }
        }
    }
    all.sort_by(|a, b| js::num_cmp(b.3, a.3));
    let mut out: Vec<J> = Vec::new();
    for (key, c, t, _) in all {
        let poly = J::Array(vec![
            J::Array(vec![t.get(0).cloned().unwrap_or(J::Null), t.get(1).cloned().unwrap_or(J::Null)]),
            J::Array(vec![t.get(3).cloned().unwrap_or(J::Null), t.get(4).cloned().unwrap_or(J::Null)]),
            J::Array(vec![t.get(6).cloned().unwrap_or(J::Null), t.get(7).cloned().unwrap_or(J::Null)]),
        ]);
        let same = out.last().is_some_and(|l| sval(l.get("color")) == c);
        if same {
            if let Some(l) = out.last_mut().and_then(J::as_object_mut) {
                if let Some(J::Array(polys)) = l.get_mut("polys") {
                    polys.push(poly);
                }
            }
        } else {
            out.push(jobj(vec![("key", key), ("color", jstr(&c)), ("polys", J::Array(vec![poly]))]));
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------ view-looks.js
pub const LOOKS_PSET: &str = "CadCraft_ViewLooks";
pub const VIEW_LOOK_VALUES: [&str; 3] = ["off", "white", "pastel"];

fn valid_guid22(s: &str) -> bool {
    let cs: Vec<char> = s.chars().collect();
    cs.len() == 22 && cs.iter().all(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$')
}

/// `isLookViewKey(k)`: `3d`, plan/rcp/section GUIDs, callout/callout-n, elevation north|east|south|west.
pub fn is_look_view_key(k: &str) -> bool {
    if k == "3d" {
        return true;
    }
    if let Some(rest) = k.strip_prefix("plan:").or_else(|| k.strip_prefix("rcp:")).or_else(|| k.strip_prefix("section:")) {
        return valid_guid22(rest);
    }
    if let Some(rest) = k.strip_prefix("callout:callout-") {
        return !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit());
    }
    if let Some(rest) = k.strip_prefix("elevation:") {
        return matches!(rest, "north" | "east" | "south" | "west");
    }
    false
}

/// `cleanSpec(o)`: a view look spec (look, keepGlass, scheme when the look matches), or None.
pub fn clean_spec(o: Option<&J>) -> Option<J> {
    let o = o?;
    if !o.is_object() {
        return None;
    }
    let look = sval(o.get("look"));
    if !VIEW_LOOK_VALUES.contains(&look.as_str()) {
        return None;
    }
    let keep_glass = if look == "white" { o.get("keepGlass").and_then(J::as_bool) != Some(false) } else { false };
    let mut m = Map::new();
    m.insert("look".into(), jstr(&look));
    m.insert("keepGlass".into(), J::Bool(keep_glass));
    if look != "off" {
        if let Some(scheme) = o.get("scheme") {
            if scheme.is_object() && sval(scheme.get("look")) == look {
                let r = read_look_scheme(scheme);
                if r.get("ok").and_then(J::as_bool) == Some(true) {
                    if let Some(s) = r.get("scheme") {
                        m.insert("scheme".into(), s.clone());
                    }
                }
            }
        }
    }
    Some(J::Object(m))
}

fn spec_text(s: &J) -> String {
    let mut m = Map::new();
    m.insert("format".into(), jstr("cadcraft-viewlook"));
    m.insert("version".into(), jnum(1.0));
    m.insert("look".into(), s.get("look").cloned().unwrap_or(J::Null));
    m.insert("keepGlass".into(), s.get("keepGlass").cloned().unwrap_or(J::Bool(false)));
    if let Some(sc) = s.get("scheme") {
        if !sc.is_null() {
            m.insert("scheme".into(), sc.clone());
        }
    }
    serde_json::to_string(&J::Object(m)).unwrap_or_default()
}

fn project_id(w: &W<'_>) -> Option<Id> {
    w.api.ids("IFCPROJECT", false).into_iter().next()
}

/// `readViewLooks(w)`: view key → spec from the project's `CadCraft_ViewLooks` psets.
pub fn read_view_looks(w: &mut W<'_>) -> R<J> {
    let mut out = Map::new();
    if let Some(pj) = project_id(w) {
        if let Some(ps) = w.read_pset(pj, LOOKS_PSET)? {
            let mut entries: Vec<(String, P)> = ps.into_iter().collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            for (k, v) in entries {
                if !is_look_view_key(&k) || !v.truthy() {
                    continue;
                }
                let Ok(J::Object(o)) = serde_json::from_str::<J>(&v.string()) else { continue };
                if o.get("format").and_then(J::as_str) != Some("cadcraft-viewlook") {
                    continue;
                }
                if let Some(s) = clean_spec(Some(&J::Object(o))) {
                    out.insert(k, s);
                }
            }
        }
    }
    Ok(J::Object(out))
}

/// `setLookIn(w, key, spec)`: the view's look written (None removes the entry); view/value refusals.
pub fn set_look_in(w: &mut W<'_>, key: &str, spec: Option<&J>) -> Result<(), String> {
    if !is_look_view_key(key) {
        return Err("model.err.look.view".into());
    }
    let s = match spec {
        Some(sp) => match clean_spec(Some(sp)) {
            Some(c) => Some(c),
            None => return Err("model.err.look.value".into()),
        },
        None => None,
    };
    let Some(pj) = project_id(w) else { return Err("model.err.noproject".into()) };
    let text = match &s {
        Some(c) => spec_text(c),
        None => String::new(),
    };
    w.upsert_pset(pj, LOOKS_PSET, &[row(key, "IFCTEXT", P::s(&text))]).map_err(|e| e.0)?;
    Ok(())
}

/// `setViewLook(key, spec)`: the view look set (one undo step in the caller's transaction).
pub fn set_view_look(w: &mut W<'_>, key: &str, spec: Option<&J>) -> Result<J, String> {
    set_look_in(w, key, spec)?;
    Ok(jobj(vec![("id", project_id(w).map(jnum).unwrap_or(J::Null)), ("ids", J::Array(vec![]))]))
}

/// `copyViewLookIn(w, from, to)`: a duplicated view takes the look along → 1 when copied, else 0.
pub fn copy_view_look_in(w: &mut W<'_>, from: &str, to: &str) -> R<usize> {
    let looks = read_view_looks(w)?;
    let Some(s) = looks.get(from).cloned() else { return Ok(0) };
    if !is_look_view_key(to) {
        return Ok(0);
    }
    let Some(pj) = project_id(w) else { return Ok(0) };
    w.upsert_pset(pj, LOOKS_PSET, &[row(to, "IFCTEXT", P::s(&spec_text(&s)))]).map_err(|e| crate::draw::writer::key_err(&e.0))?;
    Ok(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }
    fn index() -> Index {
        Index::from_json(&j(
            r#"{"keyBase":100,"ids":[1,2,3,4,5,6,7],"fields":[{"id":"cls"}],"values":{"cls":[[1,"IfcWall"],[2,"IfcDoor"],[3,"IfcWindow"],[4,"IfcCurtainWall"],[5,"IfcSlab"],[6,"IfcSpace"],[7,"IfcPump"]]}}"#,
        ))
    }
    fn plain(c: &J) -> J {
        let co: Vec<J> = c
            .get("colorOf")
            .and_then(J::as_object)
            .map(|o| o.iter().map(|(k, v)| J::Array(vec![jnum(str_num(k)), v.clone()])).collect())
            .unwrap_or_default();
        jobj(vec![
            ("kind", c.get("kind").cloned().unwrap_or(J::Null)),
            ("look", c.get("look").cloned().unwrap_or(J::Null)),
            ("keepGlass", c.get("keepGlass").cloned().unwrap_or(J::Null)),
            ("legend", c.get("legend").cloned().unwrap_or(J::Null)),
            ("colorOf", J::Array(co)),
        ])
    }

    #[test]
    fn looks_pure_functions_match_the_js_oracle() {
        let o = j(include_str!("doc_view_looks_oracle.json"));
        assert_eq!(looks_consts_json(), o["looks"]);
        let kid: Vec<J> = o["kindOf"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|p| {
                let inp = p.get(0).cloned().unwrap_or(J::Null);
                let s = match &inp {
                    J::Null => String::new(),
                    J::String(x) => x.clone(),
                    J::Number(n) => num_str(n.as_f64().unwrap_or(f64::NAN)),
                    _ => sval(Some(&inp)),
                };
                json!([inp, kind_of(&s)])
            })
            .collect();
        assert_eq!(J::Array(kid), o["kindOf"]);
        let ix = index();
        assert_eq!(
            json!({
                "whiteLight": plain(&look_by(&ix, "white", "light", true)),
                "whiteDark": plain(&look_by(&ix, "white", "dark", false)),
                "whiteNoGlass": plain(&look_by(&ix, "white", "light", false)),
                "pastel": plain(&look_by(&ix, "pastel", "light", true)),
                "pastelDark": plain(&look_by(&ix, "pastel", "dark", true)),
                "unknown": plain(&look_by(&ix, "evil", "evil", true)),
            }),
            o["lookBy"]
        );
        let cw = look_by(&ix, "white", "light", true);
        let cp = look_by(&ix, "pastel", "light", true);
        assert_eq!(json!([look_scheme_of(&cw), look_scheme_of(&cp)]), o["schemeOf"]);
        let mut cp2 = cp.clone();
        if let Some(legend) = cp2.get_mut("legend").and_then(J::as_array_mut) {
            for l in legend.iter_mut() {
                if sval(l.get("kind")) == "wall" {
                    if let Some(m) = l.as_object_mut() {
                        m.insert("color".into(), jstr("#112233"));
                    }
                }
            }
        }
        assert_eq!(look_scheme_of(&cp2), o["schemeCustom"]);
        assert_eq!(
            json!([
                read_look_scheme(&json!({"look": "white", "white": "#AABBCC"})),
                read_look_scheme(&json!({"look": "white", "white": "bad"})),
                read_look_scheme(&json!({"look": "white"})),
                read_look_scheme(
                    &json!({"look": "pastel", "kinds": [{"kind": "wall", "color": "#112233"}, {"kind": "door", "color": "BAD"}, null], "keepGlass": false})
                ),
                read_look_scheme(&json!({"look": "pastel", "kinds": "no"})),
                read_look_scheme(&json!({"look": "evil"})),
                read_look_scheme(&json!({"look": "pastel", "kinds": []})),
                read_look_scheme(&json!({"look": "white", "white": "#AABBCC", "keepGlass": false}))
            ]),
            o["readScheme"]
        );
        let sw = read_look_scheme(&json!({"look": "white", "white": "#AABBCC"}))["scheme"].clone();
        let sp = read_look_scheme(&json!({"look": "pastel", "kinds": [{"kind": "wall", "color": "#112233"}]}))["scheme"].clone();
        assert_eq!(json!([plain(&apply_look_scheme(&ix, &sw)), plain(&apply_look_scheme(&ix, &sp))]), o["apply"]);
        let l1 = json!({"look": "white", "colorOf": {"101": "#fff"}});
        let l2 = json!({"colorOf": {"101": "#fff"}});
        assert_eq!(
            json!([
                look_fill(Some(&l1), 101.0).map(J::String).unwrap_or(J::Null),
                look_fill(Some(&json!({"look": "white", "colorOf": {}})), 101.0).map(J::String).unwrap_or(J::Null),
                look_fill(None, 101.0).map(J::String).unwrap_or(J::Null),
                look_fill(Some(&l2), 101.0).map(J::String).unwrap_or(J::Null)
            ]),
            o["fill"]
        );
        let view = json!({"faces": [
            {"key": 101, "tri": [[0, 0, 0, 10, 0, 0, 0, 10, 0], [0, 0, 5, 5, 5, 5, 0, 0, 1]]},
            {"key": 102, "tri": [[0, 0, 9, 2, 0, 9, 0, 2, 9]]},
            {"key": 201, "tri": [[0, 0, 2, 1, 0, 2, 0, 1, 2]]}
        ]});
        assert_eq!(
            json!([
                J::Array(look_faces(&view, Some(&cp))),
                J::Array(look_faces(&json!({"faces": []}), Some(&cp))),
                J::Array(look_faces(&view, None))
            ]),
            o["faces"]
        );
        set_look_resolver(Some(Arc::new(|k: &str| if k == "plan:x" { Some(json!({"look": "white", "colorOf": {}})) } else { None })));
        assert_eq!(
            json!([look_for("plan:x").unwrap_or(J::Null), look_for("other").unwrap_or(J::Null), look_for("").unwrap_or(J::Null)]),
            o["lookFor"]
        );
        set_look_resolver(None);
        assert_eq!(look_for("plan:x").unwrap_or(J::Null), o["lookForNone"]);

        // view-looks
        let vl_keys: Vec<J> = [
            "3d",
            "plan:0aBcDeFgHiJkLmNoPqRsTu",
            "rcp:0aBcDeFgHiJkLmNoPqRsTu",
            "section:0aBcDeFgHiJkLmNoPqRsTu",
            "callout:callout-2",
            "elevation:north",
            "elevation:up",
            "drafting:drafting-1",
            "bad",
            "",
        ]
        .iter()
        .map(|k| json!([k, is_look_view_key(k)]))
        .collect();
        assert_eq!(json!({"pset": LOOKS_PSET, "values": VIEW_LOOK_VALUES, "keys": J::Array(vl_keys)}), o["vl"]);
        let cs = |v: J| -> J { clean_spec(Some(&v)).unwrap_or(J::Null) };
        assert_eq!(
            json!([
                cs(J::Null),
                cs(json!({})),
                cs(json!({"look": "evil"})),
                cs(json!({"look": "off", "keepGlass": true, "scheme": {"look": "white", "white": "#fff"}})),
                cs(json!({"look": "white"})),
                cs(json!({"look": "white", "keepGlass": false, "scheme": {"look": "white", "white": "#AABBCC"}})),
                cs(
                    json!({"look": "pastel", "keepGlass": true, "scheme": {"look": "pastel", "kinds": [{"kind": "wall", "color": "#112233"}]}})
                ),
                cs(json!({"look": "pastel", "scheme": {"look": "white", "white": "#fff"}})),
                cs(json!({"look": "pastel", "scheme": {"look": "pastel", "kinds": []}})),
                cs(json!({"look": "white", "scheme": {"look": "white", "white": "bad"}})),
                cs(json!("string"))
            ]),
            o["cleanSpec"]
        );
    }

    #[test]
    fn view_looks_pset_round_trip() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = crate::draw::editor::Editor::open(std::sync::Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            assert_eq!(read_view_looks(&mut w).unwrap(), json!({}));
            w.begin();
            assert_eq!(set_view_look(&mut w, "bad", Some(&json!({"look": "white"}))).unwrap_err(), "model.err.look.view");
            assert_eq!(set_view_look(&mut w, "3d", Some(&json!({"look": "evil"}))).unwrap_err(), "model.err.look.value");
            set_view_look(
                &mut w,
                "3d",
                Some(&json!({"look": "white", "keepGlass": false, "scheme": {"look": "white", "white": "#AABBCC"}})),
            )
            .unwrap();
            set_view_look(&mut w, &format!("plan:{}", "0aBcDeFgHiJkLmNoPqRsTu"), Some(&json!({"look": "pastel"}))).unwrap();
            let looks = read_view_looks(&mut w).unwrap();
            assert_eq!(
                looks["3d"],
                json!({"look": "white", "keepGlass": false, "scheme": {"version": 1, "look": "white", "keepGlass": true, "white": "#aabbcc"}})
            );
            assert_eq!(looks[format!("plan:{}", "0aBcDeFgHiJkLmNoPqRsTu")], json!({"look": "pastel", "keepGlass": false}));
            assert_eq!(copy_view_look_in(&mut w, "3d", "elevation:north").unwrap(), 1);
            assert_eq!(read_view_looks(&mut w).unwrap()["elevation:north"]["look"], json!("white"));
            assert_eq!(copy_view_look_in(&mut w, "missing", "elevation:south").unwrap(), 0);
            assert_eq!(copy_view_look_in(&mut w, "3d", "bad").unwrap(), 0);
            set_view_look(&mut w, "3d", None).unwrap();
            let looks = read_view_looks(&mut w).unwrap();
            assert!(!looks.as_object().map(|o| o.contains_key("3d")).unwrap_or(false));
            assert!(looks.as_object().map(|o| o.contains_key("elevation:north")).unwrap_or(false));
        }
    }
}
