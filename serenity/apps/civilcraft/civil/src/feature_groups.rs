//! feature-groups.js — feature groups (0.13 FX.777, suggestion #2408 recommendation 1): a design object made of feature
//! lines (and survey points) that grades as ONE object, like a pad. A group IS a terrain made of design lines: its own
//! surface is built by the same `buildTerrain` and laid in by the same `terrainItem`.

use crate::i18n::t;
use crate::js::{arr, fin, slice16, string_of, strip_controls, trim};
use crate::re;
use crate::terrains;
use serde_json::{Value, json};

pub const MAX_GROUPS: usize = 200;
pub const KINDS: [&str; 3] = ["line", "point", "template"];
const MAX_MEMBERS: usize = 5000;

fn line_id(v: Option<&Value>) -> Option<String> {
    let s = string_of(v);
    crate::js::test(re!(r"^f\d{1,16}$"), &s).then_some(s)
}

/// `cleanGroup(obj)` (untrusted: the project file).
pub fn clean_group(o: Option<&Value>) -> Option<Value> {
    let o = o.filter(|o| o.is_object())?;
    let mut seen: Vec<String> = Vec::new();
    let mut members: Vec<Value> = Vec::new();
    for m in arr(o.get("members")).iter().take(MAX_MEMBERS * 2) {
        let Some(kind) = m.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k)) else { continue };
        let id = match kind {
            "line" => line_id(m.get("id")).unwrap_or_default(),
            "template" => {
                let s = string_of(m.get("id"));
                if crate::js::test(re!(r"^ft\d{1,16}$"), &s) { s } else { String::new() }
            }
            _ => match m.get("id") {
                Some(Value::String(s)) => slice16(trim(s), 60),
                Some(Value::Number(_)) => slice16(&string_of(m.get("id")), 60),
                _ => String::new(),
            },
        };
        if id.is_empty() || seen.contains(&format!("{kind}:{id}")) {
            continue;
        }
        seen.push(format!("{kind}:{id}"));
        members.push(json!({ "kind": kind, "id": id }));
        if members.len() >= MAX_MEMBERS {
            break;
        }
    }
    let id_s = string_of(o.get("id"));
    let id = if crate::js::test(re!(r"^fg\d{1,16}$"), &id_s) { Some(Value::String(id_s)) } else { None };
    let raw_name = string_of(o.get("name"));
    let name = slice16(trim(&strip_controls(&raw_name, " ")), 120);
    let name = if name.is_empty() { t("fg.name.default", &[]) } else { name };
    Some(json!({ "id": id.unwrap_or(Value::Null), "name": name, "on": o.get("on") != Some(&Value::Bool(false)),
        "members": members, "boundary": line_id(o.get("boundary")).map_or(Value::Null, Value::String) }))
}

/// `membersOf(g)` → `{ lines, points, templates }`.
pub fn members_of(g: &Value) -> Value {
    let mut lines: Vec<Value> = Vec::new();
    let mut points: Vec<Value> = Vec::new();
    let mut templates: Vec<Value> = Vec::new();
    for m in arr(g.get("members")) {
        let id = m.get("id").cloned().unwrap_or(Value::Null);
        match m.get("kind").and_then(Value::as_str) {
            Some("line") => lines.push(id),
            Some("point") => points.push(id),
            Some("template") => templates.push(id),
            _ => {}
        }
    }
    json!({ "lines": lines, "points": points, "templates": templates })
}

/// The group as the terrain-shaped record `terrains.js` builds and lays in.
pub fn group_as_terrain(g: &Value) -> Value {
    let m = members_of(g);
    json!({ "id": g.get("id").cloned().unwrap_or(Value::Null), "name": g.get("name").cloned().unwrap_or(Value::Null),
        "on": g.get("on") != Some(&Value::Bool(false)), "features": m.get("lines").cloned().unwrap_or(Value::Array(Vec::new())),
        "points": m.get("points").cloned().unwrap_or(Value::Array(Vec::new())), "boundary": g.get("boundary").cloned().unwrap_or(Value::Null), "holes": [] })
}

fn used(g: &Value) -> Vec<String> {
    let m = members_of(g);
    let mut out: Vec<String> = arr(m.get("lines")).iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    if let Some(b) = g.get("boundary").and_then(Value::as_str) {
        out.push(b.to_string());
    }
    out
}

/// `groupDeps(state, pointsVersion)`: what the groups depend on (for the project's memo keys).
pub fn group_deps(state: &Value, points_version: u64) -> String {
    let groups = arr(state.get("featureGroups"));
    if groups.is_empty() {
        return String::new();
    }
    let mut ids: Vec<String> = Vec::new();
    for g in groups {
        for id in used(g) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    let mut gl: Vec<Value> = Vec::new();
    for g in groups {
        let mut o = g.as_object().cloned().unwrap_or_default();
        o.shift_remove("name");
        gl.push(Value::Object(o));
    }
    let feats: Vec<Value> = arr(state.get("features"))
        .iter()
        .filter(|f| f.get("id").and_then(Value::as_str).is_some_and(|id| ids.iter().any(|x| x == id)))
        .map(|f| json!([f.get("id"), f.get("pts"), f.get("closed"), f.get("stroke")]))
        .collect();
    let any_pts = groups.iter().any(|g| !arr(members_of(g).get("points")).is_empty());
    let v = json!(["fg", gl, feats, state.get("units"), if any_pts { json!(points_version) } else { json!(0) }]);
    crate::project::js_stringify(&v)
}

/// `groupBuilt(g)`: a group's own surface and figures.
pub fn group_built(state: &Value, points: &[crate::points::Pt], units: &str, g: &Value) -> terrains::TerrainBuild {
    let tn = group_as_terrain(g);
    let feats = arr(state.get("features"));
    let pts: Vec<crate::points::Pt> = if arr(tn.get("points")).is_empty() { Vec::new() } else { points.to_vec() };
    terrains::build_terrain(&tn, feats, &pts, units)
}

/// `groupOutline(id)`: a group's outline in plan: its outer ring, or null when it has no surface.
pub fn group_outline(state: &Value, points: &[crate::points::Pt], units: &str, id: &str) -> Option<Vec<Value>> {
    let g = arr(state.get("featureGroups")).iter().find(|g| g.get("id").and_then(Value::as_str) == Some(id))?.clone();
    let b = group_built(state, points, units, &g);
    let outer = b.outer?;
    (outer.len() >= 3).then(|| outer.iter().map(|p| json!({ "x": p.x, "y": p.y })).collect())
}

#[allow(dead_code)]
fn _unused(v: Option<&Value>) -> bool {
    fin(v).is_some()
}
