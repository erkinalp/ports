//! prep.js — weld edge preparation on a plate edge and a hole with a cone (countersink) for welding an inserted
//! rod (FX.1153 / FX.1154). No DOM. Millimeters, degrees.
//!
//! Stored in the model (all optional; an older build drops both keys, same file version):
//!   `member.preps = [{ id 'g<n>', edge, type, angle, land, gap, side }]` on a PLATE member (free plate, shaped
//!       plate, a plate of a built-up beam): `edge` indexes the plate's outline (`outlineOf`: `pts[edge]` to
//!       `pts[edge + 1]`); a rectangle's four edges are the corners of `(0,-w/2) (L,-w/2) (L,w/2) (0,w/2)` in that
//!       order: 0 = the −u long edge, 1 = the far end, 2 = the +u long edge, 3 = the start end. `type` is `'v'`
//!       single V, `'double-v'`, `'bevel'` single bevel, `'double-bevel'`. On ONE plate's edge a single V and a
//!       single bevel are cut the same way (one sloping face); the word tells the shop whether the other plate is
//!       cut too (V) or square (bevel). `angle` is the bevel angle of THIS plate's edge from the plate face's
//!       normal; `land` is the root face, the square part of the edge (mm; 0 = a knife edge; for a double type it
//!       sits in the middle); `gap` is the root gap to the other plate (mm), a note for the weld and not a change
//!       to the plate; `side` is `'near'` | `'far'`, which face is cut away (single types; near = the face the
//!       shop drawing and the NC file look at).
//!   `hole.cone = { D, angle, side }` on a hole of any member: the large diameter of the countersink, its included
//!       angle and the side it opens to; its depth is not stored: `(D - d) / 2 / tan(angle / 2)`, shown wherever
//!       the hole is listed.
//!
//! Weights stay as they are: DetailCraft counts a part's weight gross (holes, copes and now bevels are not taken
//! off).
//!
//! - the stored records: [`clean_prep`], [`clean_cone`], [`cone_depth`], [`cone_wall`], [`cone_problem`],
//!   [`prep_problem`];
//! - the numbers and geometry: [`prep_geo`], [`edges_of`], [`part_preps`], [`prep_mark`], [`cone_mark`],
//!   [`part_cones`], [`mirror_preps`];
//! - the words: [`side_text`], [`type_text`], [`prep_text`], [`cone_text`];
//! - the list: [`COLUMNS`], [`prep_rows`], [`cell_text`], [`prep_csv`], [`prep_json`];
//! - DSTV NC (standard p. 14): [`nc_prep_values`], [`nc_note_lines`]; DXF notes: [`dxf_notes`].
//!
//! Expected values in the tests are a Node run of the reference (`tests/data/prep_oracle.json`; prep.js + plate.js
//! + csv.js + profiles.js at detailcraft-v0.16.0, with the 0.16.0 English catalog).
//!
//! Open: the Prep UI (`prep-ui.js`, deferred UI slice), the drawings' preparation block (`prep-draw.js`) and the
//! NC/DXF callers (`nc1.js` VK/ST rows, `cutfile.js` layer PREP) are not wired to this module yet; the model's read
//! cleaning (`cleanMemberPreps`, `hole.cone`) and its edits (`addPrep`, `removePrep`, `setHoleCone`) are in
//! `model.rs` (DET-022); no machine has read the NC preparation values.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::manual_let_else,
    clippy::similar_names,
    clippy::too_many_lines
)]

use crate::csv::cell;
use crate::i18n::{F, t, t0};
use crate::js::{hypot, max, min, num_to_string, round, slice16, to_js_string, to_number, truthy};
use crate::plate_shape::outline_of;
use serde_json::{Map, Value, json};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::f64::consts::PI;

/// `PREP_TYPES`: the four preparation words.
pub const PREP_TYPES: [&str; 4] = ["v", "double-v", "bevel", "double-bevel"];
/// `SIDES`.
pub const SIDES: [&str; 2] = ["near", "far"];
/// `MAX_PREPS`: the most preparations a plate may carry (the model's cap).
pub const MAX_PREPS: usize = 400;
/// `ANGLE_RANGE`: the bevel angle range, degrees.
pub const ANGLE_RANGE: [f64; 2] = [5.0, 75.0];
/// `CONE_RANGE`: the countersink's included angle range, degrees.
pub const CONE_RANGE: [f64; 2] = [10.0, 170.0];
/// `GAP_MAX`: the root gap limit, mm.
pub const GAP_MAX: f64 = 40.0;
/// `CONE_D_MAX`: the countersink's large diameter limit, mm.
pub const CONE_D_MAX: f64 = 500.0;
/// `COLUMNS`: the prep list's columns in table and CSV order.
pub const COLUMNS: [&str; 15] =
    ["mark", "assembly", "item", "number", "type", "angle", "land", "gap", "depth", "side", "length", "hole", "cone", "x", "y"];
/// The columns `NUMERIC` holds: written as numbers (null when empty) in the JSON list.
const NUMERIC: [&str; 10] = ["angle", "land", "gap", "depth", "length", "hole", "cone", "x", "y", "number"];

/// `PREP_DEFAULT`.
pub fn prep_default() -> Value {
    json!({ "type": "v", "angle": 30, "land": 2, "gap": 2, "side": "near" })
}
/// `CONE_DEFAULT`.
pub fn cone_default() -> Value {
    json!({ "angle": 90, "side": "near" })
}

/// `r3(v) = Math.round(v * 1000) / 1000`.
fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0
}
/// A JSON number as JavaScript's `JSON.stringify` writes it (non-finite → null, whole values as integers).
fn njson(x: f64) -> Value {
    if !x.is_finite() {
        Value::Null
    } else if x.fract() == 0.0 && x.abs() < 9.0e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}
/// `Number(m[k])` of an object field (absent → NaN).
fn fnum(m: &Map<String, Value>, k: &str) -> f64 {
    m.get(k).map_or(f64::NAN, to_number)
}
/// `Number(v)` of an optional value (absent → NaN).
fn vnum(v: Option<&Value>) -> f64 {
    v.map_or(f64::NAN, to_number)
}
/// `m[k] ?? d` as a number.
fn fnum_nullish(m: &Map<String, Value>, k: &str, d: f64) -> f64 {
    match m.get(k) {
        None | Some(Value::Null) => d,
        Some(v) => to_number(v),
    }
}
/// `f(v) = String(r3(v))` of a number.
fn f_num(v: f64) -> String {
    num_to_string(r3(v))
}
/// `f(v) = String(r3(v))` of a raw value (`undefined` → "NaN", as `String(NaN)`).
fn f_val(v: Option<&Value>) -> String {
    match v {
        None => "NaN".to_string(),
        Some(x) => num_to_string(r3(to_number(x))),
    }
}
/// `String(v)` with `undefined` as "undefined" (for string concatenation).
fn cat(v: Option<&Value>) -> String {
    match v {
        None => "undefined".to_string(),
        Some(x) => to_js_string(x),
    }
}
/// An element of `Array.prototype.join`: `null` and `undefined` are empty.
fn join_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    }
}
/// `v + 1` as a JSON value (`'1' + 1 = '11'`, `undefined + 1 = NaN`, …).
fn plus_one(v: Option<&Value>) -> Value {
    match v {
        None => Value::Null,
        Some(Value::String(s)) => Value::String(format!("{s}1")),
        Some(Value::Number(n)) => njson(n.as_f64().unwrap_or(f64::NAN) + 1.0),
        Some(Value::Null) => json!(1),
        Some(Value::Bool(b)) => json!(if *b { 2 } else { 1 }),
        Some(other) => Value::String(format!("{}1", to_js_string(other))),
    }
}
/// `String(v + 1)` (`undefined + 1` is "NaN").
fn plus_one_text(v: Option<&Value>) -> String {
    match v {
        None => "NaN".to_string(),
        Some(_) => to_js_string(&plus_one(v)),
    }
}

/// `isDouble(type)`.
pub fn is_double(ty: &str) -> bool {
    ty == "double-v" || ty == "double-bevel"
}

/// One stored edge preparation from an untrusted value (without its id); null when it is not one.
pub fn clean_prep(g: Option<&Value>) -> Option<Value> {
    let o = g.and_then(Value::as_object)?;
    let edge = fnum(o, "edge");
    let angle = fnum(o, "angle");
    let land = fnum_nullish(o, "land", 0.0);
    let gap = fnum_nullish(o, "gap", 0.0);
    let ty = o.get("type").and_then(Value::as_str).filter(|t| PREP_TYPES.contains(t))?;
    if !(edge.is_finite() && edge.fract() == 0.0 && (0.0..2000.0).contains(&edge)) {
        return None;
    }
    if !(angle >= ANGLE_RANGE[0] && angle <= ANGLE_RANGE[1]) || !(land >= 0.0 && land <= 1000.0) || !(gap >= 0.0 && gap <= GAP_MAX) {
        return None;
    }
    let side = if o.get("side").and_then(Value::as_str) == Some("far") { "far" } else { "near" };
    Some(json!({
        "edge": njson(edge),
        "type": ty,
        "angle": njson(r3(angle)),
        "land": njson(r3(land)),
        "gap": njson(r3(gap)),
        "side": side
    }))
}

/// One stored cone from an untrusted value; null when it is not one (or the value is absent).
pub fn clean_cone(c: Option<&Value>) -> Option<Value> {
    let o = c.and_then(Value::as_object)?;
    let d = fnum(o, "D");
    let angle = fnum_nullish(o, "angle", 90.0);
    if !(d > 0.0 && d <= CONE_D_MAX) || !(angle >= CONE_RANGE[0] && angle <= CONE_RANGE[1]) {
        return None;
    }
    let side = if o.get("side").and_then(Value::as_str) == Some("far") { "far" } else { "near" };
    Some(json!({ "D": njson(r3(d)), "angle": njson(r3(angle)), "side": side }))
}

/// The depth of a cone for a hole of diameter `d`: `(D - d) / 2 / tan(angle / 2)`, 0 when the cone is not wider.
pub fn cone_depth(d: f64, cone: &Value) -> f64 {
    let o = cone.as_object();
    let big = o.and_then(|m| m.get("D")).map_or(f64::NAN, to_number);
    if big > d {
        let angle = o.and_then(|m| m.get("angle")).map_or(f64::NAN, to_number);
        r3((big - d) / 2.0 / (angle / 2.0 * PI / 180.0).tan())
    } else {
        0.0
    }
}

/// `faceThickness(profile, face)` over the part's profile object.
fn face_thickness_value(profile: &Value, face: &str) -> f64 {
    let o = profile.as_object();
    let kind = o.and_then(|m| m.get("kind")).and_then(Value::as_str);
    let get = |k: &str| o.and_then(|m| m.get(k)).map_or(f64::NAN, to_number);
    if kind == Some("PL") || kind == Some("L") {
        return get("t");
    }
    if face == "web" {
        return if kind == Some("RHS") { get("b") } else { get("tw") };
    }
    if kind == Some("RHS") {
        return get("t");
    }
    get("tf")
}
/// The thickness a cone is cut into: the wall the hole goes through (one wall of a tube).
pub fn cone_wall(profile: &Value, face: &str) -> f64 {
    let kind = profile.as_object().and_then(|m| m.get("kind")).and_then(Value::as_str);
    if kind == Some("RHS") {
        return profile.as_object().and_then(|m| m.get("t")).map_or(f64::NAN, to_number);
    }
    face_thickness_value(profile, face)
}

/// Why a cone cannot be made on this hole: a message key (`prep.err.*`) or none.
pub fn cone_problem(d: f64, cone: &Value, wall: f64) -> Option<&'static str> {
    let big = cone.as_object().and_then(|m| m.get("D")).map_or(f64::NAN, to_number);
    if !(big > d) {
        return Some("prep.err.cone-wide");
    }
    if !(cone_depth(d, cone) < wall - 0.01) {
        return Some("prep.err.cone-deep");
    }
    None
}

/// Why an edge preparation does not fit a plate of this thickness with this many edges: a message key or none.
pub fn prep_problem(g: &Value, tk: f64, edges: f64) -> Option<&'static str> {
    let o = g.as_object();
    let edge = o.and_then(|m| m.get("edge")).map_or(f64::NAN, to_number);
    if edge >= edges {
        return Some("prep.err.edge-gone");
    }
    let land = o.and_then(|m| m.get("land")).map_or(f64::NAN, to_number);
    if !(land < tk - 0.01) {
        return Some("prep.err.land");
    }
    None
}

/// The numbers of a preparation on a plate of thickness `tk`: bevel depth of each cut face, how far it runs in,
/// the land; `{ two, land, depth, run, y }`.
pub fn prep_geo(g: &Value, tk: f64) -> Value {
    let o = g.as_object();
    let two = o.and_then(|m| m.get("type")).and_then(Value::as_str).is_some_and(is_double);
    let raw_land = o.and_then(|m| m.get("land")).map_or(f64::NAN, to_number);
    let land = min(max(raw_land, 0.0), tk);
    let depth = if two { (tk - land) / 2.0 } else { tk - land };
    let angle = o.and_then(|m| m.get("angle")).map_or(f64::NAN, to_number);
    json!({
        "two": two,
        "land": njson(r3(land)),
        "depth": njson(r3(depth)),
        "run": njson(r3(depth * (angle * PI / 180.0).tan())),
        "y": njson(r3(tk - depth))
    })
}

/// A component of a point value (`Number(p[i])`, absent → NaN).
fn point_num(p: &Value, i: usize) -> f64 {
    p.as_array().and_then(|a| a.get(i)).map_or(f64::NAN, to_number)
}

/// The edges of a plate part: `[{ i, a, b, len }]` along its outer contour (`a`, `b` are `[x, y]` from the
/// plate's own origin, y from its middle).
pub fn edges_of(part: &Value) -> Vec<Value> {
    let o = outline_of(part);
    let pts = o.get("pts").and_then(Value::as_array).cloned().unwrap_or_default();
    let n = pts.len();
    (0..n)
        .filter_map(|i| {
            let a = pts.get(i)?;
            let b = pts.get((i + 1) % n)?;
            let len = hypot(point_num(b, 0) - point_num(a, 0), point_num(b, 1) - point_num(a, 1));
            Some(json!({ "i": i, "a": a.clone(), "b": b.clone(), "len": njson(r3(len)) }))
        })
        .collect()
}

/// `edges[g.edge]`: only an integer index from 0 to n − 1 names an edge in JavaScript (anything else is undefined,
/// and the reference would throw on its `.a`).
fn edge_index(edge: f64, n: usize) -> Option<usize> {
    if edge.is_finite() && edge.fract() == 0.0 && edge >= 0.0 && (edge as usize) < n { Some(edge as usize) } else { None }
}

/// The preparations of a part that still name an edge, sorted by edge, each with its edge and mark number:
/// `[{ ...g, n, a, b, len, tk, geo }]`.
pub fn part_preps(part: &Value) -> Vec<Value> {
    let Some(prof) = part.get("profile").and_then(Value::as_object) else {
        return Vec::new();
    };
    if prof.get("kind").and_then(Value::as_str) != Some("PL") {
        return Vec::new();
    }
    let Some(preps) = part.get("preps").and_then(Value::as_array) else {
        return Vec::new();
    };
    if preps.is_empty() {
        return Vec::new();
    }
    let edges = edges_of(part);
    let n_edges = edges.len();
    let tk_raw = prof.get("t").cloned();
    let tk = tk_raw.as_ref().map_or(f64::NAN, to_number);
    let mut list: Vec<&Value> =
        preps.iter().filter(|g| g.as_object().and_then(|m| m.get("edge")).map_or(f64::NAN, to_number) < n_edges as f64).collect();
    list.sort_by(|x, y| {
        let d = x.as_object().and_then(|m| m.get("edge")).map_or(f64::NAN, to_number)
            - y.as_object().and_then(|m| m.get("edge")).map_or(f64::NAN, to_number);
        if d.is_nan() || d == 0.0 {
            Ordering::Equal
        } else if d > 0.0 {
            Ordering::Greater
        } else {
            Ordering::Less
        }
    });
    let mut out = Vec::new();
    for (k, g) in list.into_iter().enumerate() {
        let edge = g.as_object().and_then(|m| m.get("edge")).map_or(f64::NAN, to_number);
        let Some(idx) = edge_index(edge, n_edges) else { continue };
        let Some(e) = edges.get(idx) else { continue };
        let mut m = g.as_object().cloned().unwrap_or_default();
        m.insert("n".into(), json!(k + 1));
        for key in ["a", "b", "len"] {
            m.insert(key.into(), e.get(key).cloned().unwrap_or(Value::Null));
        }
        match &tk_raw {
            Some(v) => {
                m.insert("tk".into(), v.clone());
            }
            None => {
                m.remove("tk");
            }
        }
        m.insert("geo".into(), prep_geo(g, tk));
        out.push(Value::Object(m));
    }
    out
}

/// `(partMark || '') + '-G' + n`.
pub fn prep_mark(part_mark: Option<&Value>, n: f64) -> String {
    let prefix = match part_mark {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    format!("{prefix}-G{}", num_to_string(n))
}
/// `(partMark || '') + '-C' + n`.
pub fn cone_mark(part_mark: Option<&Value>, n: f64) -> String {
    let prefix = match part_mark {
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => String::new(),
    };
    format!("{prefix}-C{}", num_to_string(n))
}

/// Holes of a part that carry a cone: `[{ ...hole, n, depth }]`.
pub fn part_cones(part: &Value) -> Vec<Value> {
    let Some(holes) = part.get("holes").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for h in holes {
        let Some(cone) = h.get("cone").filter(|c| truthy(Some(*c))) else { continue };
        let mut m = h.as_object().cloned().unwrap_or_default();
        let n = out.len() + 1;
        let d = h.as_object().and_then(|x| x.get("d")).map_or(f64::NAN, to_number);
        m.insert("n".into(), json!(n));
        m.insert("depth".into(), njson(cone_depth(d, cone)));
        out.push(Value::Object(m));
    }
    out
}

/// `t('prep.side.' + (s === 'far' ? 'far' : 'near'))`.
pub fn side_text(side: &str) -> String {
    t0(&format!("prep.side.{}", if side == "far" { "far" } else { "near" }))
}
/// `t('prep.type.' + ty)`.
pub fn type_text(ty: &str) -> String {
    t0(&format!("prep.type.{ty}"))
}
/// `t('prep.type.' + raw)` where the raw value may be absent (`undefined`).
fn type_text_value(v: Option<&Value>) -> String {
    match v {
        None => t0("prep.type.undefined"),
        Some(x) => type_text(&to_js_string(x)),
    }
}
/// One preparation in words, as the panel, the drawing notes and the lists say it.
pub fn prep_text(g: &Value) -> String {
    let two = g.get("type").and_then(Value::as_str).is_some_and(is_double);
    let key = if two { "prep.text.double" } else { "prep.text" };
    let ty = type_text_value(g.get("type"));
    let side = side_text(g.get("side").and_then(Value::as_str).unwrap_or(""));
    t(
        key,
        &[
            ("type", F::S(ty)),
            ("angle", F::S(f_val(g.get("angle")))),
            ("land", F::S(f_val(g.get("land")))),
            ("gap", F::S(f_val(g.get("gap")))),
            ("side", F::S(side)),
        ],
    )
}
/// `coneText(d, c)`.
pub fn cone_text(d: f64, cone: &Value) -> String {
    let side = side_text(cone.get("side").and_then(Value::as_str).unwrap_or(""));
    let depth = cone_depth(d, cone);
    t(
        "cone.text",
        &[
            ("d", F::S(f_num(d))),
            ("D", F::S(f_val(cone.get("D")))),
            ("angle", F::S(f_val(cone.get("angle")))),
            ("depth", F::S(f_num(depth))),
            ("side", F::S(side)),
        ],
    )
}

/// The same edge preparations on the same edges after a plate is mirrored across its middle line (y becomes −y).
/// A plate with an outline has its points walked the other way, the first point staying first: edge i becomes
/// n − 1 − i. A rectangle keeps its four edges in place, only the two long ones trade: edge i becomes n − 2 − i.
pub fn mirror_preps(list: Option<&Value>, n: f64, has_outline: bool) -> Vec<Value> {
    let k = if has_outline { 1.0 } else { 2.0 };
    let items: &[Value] = list.and_then(Value::as_array).map_or(&[], Vec::as_slice);
    items
        .iter()
        .map(|g| {
            let mut m = g.as_object().cloned().unwrap_or_default();
            let e = g.as_object().and_then(|o| o.get("edge")).map_or(f64::NAN, to_number);
            let edge = (((n - k - e) % n) + n) % n;
            m.insert("edge".into(), njson(edge));
            Value::Object(m)
        })
        .collect()
}

/// `built.byId.get(row.ids[0])` over the JSON form (a `byId` object) and the assembly label.
fn part_of<'a>(built: &'a Value, row: &Value) -> Option<&'a Value> {
    let id = row.get("ids").and_then(Value::as_array).and_then(|a| a.first()).and_then(Value::as_str)?;
    built.get("byId").and_then(|m| m.get(id))
}
/// `marks.asmMark.get(marks.asmOf.get(part.id)) || ''` over the JSON form.
fn assembly_of(marks: &Value, part: &Value) -> Value {
    let asm = part
        .get("id")
        .and_then(Value::as_str)
        .and_then(|id| marks.get("asmOf").and_then(|m| m.get(id)))
        .and_then(Value::as_str)
        .and_then(|aid| marks.get("asmMark").and_then(|m| m.get(aid)));
    match asm {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => json!(""),
    }
}
/// The half width of a plate part (`profile.b / 2` on a plate, 0 otherwise).
fn part_half(part: &Value) -> f64 {
    if part.pointer("/profile/kind").and_then(Value::as_str) == Some("PL") {
        part.pointer("/profile/b").map_or(f64::NAN, to_number) / 2.0
    } else {
        0.0
    }
}
/// Put a key only when the reference's property is not `undefined` (JSON drops it).
fn put_opt(m: &mut Map<String, Value>, key: &str, v: Option<Value>) {
    if let Some(x) = v {
        m.insert(key.to_string(), x);
    }
}

/// The prep list of a model: edge preparations then cone holes, in part mark order. Coordinates are from the
/// plate's lower left corner (as in its NC and DXF).
pub fn prep_rows(built: &Value, marks: &Value) -> Vec<Value> {
    let mut rows: Vec<Value> = Vec::new();
    let Some(parts) = marks.get("parts").and_then(Value::as_array) else {
        return rows;
    };
    for row in parts {
        let Some(part) = part_of(built, row) else { continue };
        let mark = row.get("mark");
        let assembly = assembly_of(marks, part);
        let half = part_half(part);
        for g in part_preps(part) {
            let n = g.get("n").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let edge = g.get("edge");
            let two = g.get("type").and_then(Value::as_str).is_some_and(is_double);
            let a = g.get("a").cloned().unwrap_or(Value::Null);
            let b = g.get("b").cloned().unwrap_or(Value::Null);
            let mut m = Map::new();
            m.insert("mark".into(), Value::String(prep_mark(mark, n)));
            m.insert("assembly".into(), assembly.clone());
            m.insert("item".into(), json!("edge"));
            m.insert("number".into(), plus_one(edge));
            put_opt(&mut m, "type", g.get("type").cloned());
            put_opt(&mut m, "angle", g.get("angle").cloned());
            put_opt(&mut m, "land", g.get("land").cloned());
            put_opt(&mut m, "gap", g.get("gap").cloned());
            put_opt(&mut m, "depth", g.pointer("/geo/depth").cloned());
            if two {
                m.insert("side".into(), json!("both"));
            } else {
                put_opt(&mut m, "side", g.get("side").cloned());
            }
            put_opt(&mut m, "length", g.get("len").cloned());
            m.insert("hole".into(), json!(""));
            m.insert("cone".into(), json!(""));
            m.insert("x".into(), njson(r3((point_num(&a, 0) + point_num(&b, 0)) / 2.0)));
            m.insert("y".into(), njson(r3((point_num(&a, 1) + point_num(&b, 1)) / 2.0 + half)));
            rows.push(Value::Object(m));
        }
        for h in part_cones(part) {
            let cone = h.get("cone").cloned().unwrap_or(Value::Null);
            let mut m = Map::new();
            put_opt(&mut m, "mark", mark.cloned());
            m.insert("assembly".into(), assembly.clone());
            m.insert("item".into(), json!("hole"));
            put_opt(&mut m, "number", h.get("n").cloned());
            m.insert("type".into(), json!("cone"));
            put_opt(&mut m, "angle", cone.get("angle").cloned());
            m.insert("land".into(), json!(""));
            m.insert("gap".into(), json!(""));
            put_opt(&mut m, "depth", h.get("depth").cloned());
            put_opt(&mut m, "side", cone.get("side").cloned());
            m.insert("length".into(), json!(""));
            put_opt(&mut m, "hole", h.get("d").cloned());
            put_opt(&mut m, "cone", cone.get("D").cloned());
            m.insert("x".into(), njson(r3(vnum(h.get("x")))));
            m.insert("y".into(), njson(r3(vnum(h.get("y")) + half)));
            rows.push(Value::Object(m));
        }
    }
    rows
}

/// `cellText(r, c)`: one cell of the list in words.
pub fn cell_text(r: &Value, c: &str) -> String {
    match c {
        "item" => {
            let key = match r.get("item") {
                None => "undefined".to_string(),
                Some(v) => to_js_string(v),
            };
            t0(&format!("prep.item.{key}"))
        }
        "type" => {
            if r.get("type").and_then(Value::as_str) == Some("cone") {
                t0("prep.type.cone")
            } else {
                type_text_value(r.get("type"))
            }
        }
        "side" => {
            if r.get("side").and_then(Value::as_str) == Some("both") {
                t0("prep.side.both")
            } else {
                side_text(r.get("side").and_then(Value::as_str).unwrap_or(""))
            }
        }
        _ => match r.get(c) {
            None | Some(Value::Null) => String::new(),
            Some(Value::Number(n)) => f_num(n.as_f64().unwrap_or(f64::NAN)),
            Some(v) => to_js_string(v),
        },
    }
}

/// The prep list as CSV text (header row, CRLF, RFC 4180 quoting).
pub fn prep_csv(rows: &[Value]) -> String {
    let head: Vec<String> = COLUMNS.iter().map(|c| t0(&format!("prep.col.{c}"))).collect();
    let mut lines: Vec<String> = vec![head.iter().map(|c| cell(c)).collect::<Vec<_>>().join(",")];
    for r in rows {
        lines.push(COLUMNS.iter().map(|c| cell(&cell_text(r, c))).collect::<Vec<_>>().join(","));
    }
    format!("{}\r\n", lines.join("\r\n"))
}

/// JSON with fixed English keys; item is edge | hole, type the code, side near | far | both, numbers as numbers.
pub fn prep_json(rows: &[Value], model: Option<&Value>) -> String {
    let items: Vec<Value> = rows
        .iter()
        .map(|r| {
            let mut m = Map::new();
            for c in COLUMNS {
                let Some(v) = r.get(c) else { continue };
                let val = if NUMERIC.contains(&c) && v.as_str() == Some("") { Value::Null } else { v.clone() };
                m.insert(c.to_string(), val);
            }
            Value::Object(m)
        })
        .collect();
    let mut top = Map::new();
    top.insert("format".into(), json!("detailcraft-preparation-list"));
    if let Some(m) = model {
        top.insert("model".into(), m.clone());
    }
    top.insert("units".into(), json!("mm"));
    top.insert("degrees".into(), json!("angles"));
    top.insert("items".into(), Value::Array(items));
    format!("{}\n", crate::js::stringify_indent(&Value::Object(top), 1))
}

/// Welding preparation values of the AK rows (standard p. 14: after the point's radius the flame cutting angle
/// Phi to the vertical and the distance Y, a second couple for the other side). From the standard's sketch: +Phi
/// cuts the face the contour is seen from (near), −Phi the other; Y is the vertical size left on the side that is
/// not cut. The values go on the first point of the edge, in contour order. Written from the standard's text and
/// sketch: no machine has read them.
pub fn nc_prep_values(part: &Value) -> BTreeMap<usize, Value> {
    let mut out = BTreeMap::new();
    for g in part_preps(part) {
        let edge = g.as_object().and_then(|m| m.get("edge")).map_or(f64::NAN, to_number);
        let Some(key) = edge_index_loose(edge) else { continue };
        let two = g.pointer("/geo/two").and_then(Value::as_bool).unwrap_or(false);
        let y = g.pointer("/geo/y").cloned().unwrap_or(Value::Null);
        let angle = g.get("angle").cloned().unwrap_or(Value::Null);
        let val = if two {
            Value::Array(vec![angle.clone(), y.clone(), njson(-vnum(Some(&angle))), y])
        } else {
            let far = g.get("side").and_then(Value::as_str) == Some("far");
            let a = if far { njson(-vnum(Some(&angle))) } else { angle };
            Value::Array(vec![a, y])
        };
        out.insert(key, val);
    }
    out
}
/// The map key of a preparation's edge: a non-negative integer edge (the reference's Map accepts any key; only
/// integer indices survive [`part_preps`]).
fn edge_index_loose(edge: f64) -> Option<usize> {
    if edge.is_finite() && edge.fract() == 0.0 && edge >= 0.0 { Some(edge as usize) } else { None }
}

/// The free text lines (the ST block has four, 50 characters each, ASCII): what DSTV cannot hold as numbers
/// (cones), and a plain statement of each preparation.
pub fn nc_note_lines(part: &Value, mark: Option<&Value>) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let asc = |s: &str| s.replace('°', "deg").replace('Ø', "D");
    for g in part_preps(part) {
        let n = g.get("n").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let two = g.get("type").and_then(Value::as_str).is_some_and(is_double);
        let last = if two { "BOTH".to_string() } else { g.get("side").map_or("undefined".to_string(), to_js_string).to_uppercase() };
        let line = [
            "PREP".to_string(),
            prep_mark(mark, n),
            format!("E{}", plus_one_text(g.get("edge"))),
            join_text(g.get("type")),
            format!("{}deg", cat(g.get("angle"))),
            format!("RF{}", f_val(g.get("land"))),
            format!("GAP{}", f_val(g.get("gap"))),
            last,
        ]
        .join(" ");
        lines.push(asc(&line));
    }
    let cones = part_cones(part);
    if !cones.is_empty() {
        let list: Vec<String> = cones
            .iter()
            .take(3)
            .map(|h| {
                let cone = h.get("cone").cloned().unwrap_or(Value::Null);
                let side = if cone.get("side").and_then(Value::as_str) == Some("far") { "F" } else { "N" };
                format!(
                    "D{}/{}x{}{} @{},{}",
                    f_val(h.get("d")),
                    f_val(cone.get("D")),
                    f_val(cone.get("angle")),
                    side,
                    f_val(h.get("x")),
                    f_val(h.get("y"))
                )
            })
            .collect();
        let mut line = format!("CSK (BO plain): {}", list.join("; "));
        if cones.len() > 3 {
            line.push_str(&format!("+{}", cones.len() - 3));
        }
        lines.push(asc(&line));
    }
    lines.into_iter().take(4).map(|s| slice16(&s, 50)).collect()
}

/// Text notes for a plate's cutting DXF (layer PREP): `[{ x, y, text }]` at the edge middles and the cone holes,
/// y from the plate's lower edge.
pub fn dxf_notes(part: &Value, mark: Option<&Value>) -> Vec<Value> {
    let half = part.pointer("/profile/b").map_or(f64::NAN, to_number) / 2.0;
    let mut out = Vec::new();
    for g in part_preps(part) {
        let n = g.get("n").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let a = g.get("a").cloned().unwrap_or(Value::Null);
        let b = g.get("b").cloned().unwrap_or(Value::Null);
        let x = (point_num(&a, 0) + point_num(&b, 0)) / 2.0;
        let y = (point_num(&a, 1) + point_num(&b, 1)) / 2.0 + half;
        let text = format!("{} {}", prep_mark(mark, n), prep_text(&g).replace('°', " deg"));
        out.push(json!({ "x": njson(x), "y": njson(y), "text": text }));
    }
    for h in part_cones(part) {
        let cone = h.get("cone").cloned().unwrap_or(Value::Null);
        let x = h.get("x").cloned().unwrap_or(Value::Null);
        let y = njson(vnum(h.get("y")) + half);
        let text = format!("CSK {}", cone_text(vnum(h.get("d")), &cone).replace('°', " deg").replace('Ø', "D"));
        out.push(json!({ "x": x, "y": y, "text": text }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn oracle() -> Value {
        serde_json::from_str(include_str!("../tests/data/prep_oracle.json")).unwrap_or(Value::Null)
    }
    /// Numbers compare by value (JavaScript's JSON writes whole numbers without `.0`), objects by key set and order
    /// like the reference's own insertion order.
    fn close(a: &Value, b: &Value, path: &str) {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap_or(0.0), y.as_f64().unwrap_or(0.0));
                assert!((x - y).abs() <= 1e-9 + 1e-9 * x.abs().max(y.abs()), "{path}: {x} vs {y}");
            }
            (Value::Array(x), Value::Array(y)) => {
                assert_eq!(x.len(), y.len(), "{path}: length {} vs {}", x.len(), y.len());
                for (i, (u, v)) in x.iter().zip(y).enumerate() {
                    close(u, v, &format!("{path}[{i}]"));
                }
            }
            (Value::Object(x), Value::Object(y)) => {
                assert_eq!(
                    x.keys().collect::<Vec<_>>(),
                    y.keys().collect::<Vec<_>>(),
                    "{path}: keys {:?} vs {:?}",
                    x.keys().collect::<Vec<_>>(),
                    y.keys().collect::<Vec<_>>()
                );
                for (k, u) in x {
                    close(u, &y[k], &format!("{path}.{k}"));
                }
            }
            _ => assert_eq!(a, b, "{path}"),
        }
    }
    fn opt_str(v: Option<&'static str>) -> Value {
        v.map_or(Value::Null, Value::from)
    }
    fn num_of(v: &Value) -> f64 {
        v.as_f64().unwrap_or(f64::NAN)
    }

    /// Expected values are a Node run of the reference (`tests/data/prep_oracle.json`; prep.js + plate.js + csv.js
    /// + profiles.js at detailcraft-v0.16.0, with the 0.16.0 English catalog).
    #[test]
    fn prep_016_oracle() {
        let o = oracle();
        let c = &o["constants"];
        assert_eq!(Value::Array(PREP_TYPES.iter().map(|x| Value::from(*x)).collect()), c["prep_types"]);
        assert_eq!(Value::Array(SIDES.iter().map(|x| Value::from(*x)).collect()), c["sides"]);
        assert_eq!(json!(MAX_PREPS), c["max_preps"]);
        close(&json!([ANGLE_RANGE[0], ANGLE_RANGE[1]]), &c["angle_range"], "angle_range");
        close(&json!([CONE_RANGE[0], CONE_RANGE[1]]), &c["cone_range"], "cone_range");
        close(&json!(GAP_MAX), &c["gap_max"], "gap_max");
        close(&json!(CONE_D_MAX), &c["cone_d_max"], "cone_d_max");
        close(&prep_default(), &c["prep_default"], "prep_default");
        close(&cone_default(), &c["cone_default"], "cone_default");
        assert_eq!(Value::Array(COLUMNS.iter().map(|x| Value::from(*x)).collect()), c["columns"]);
        for (k, v) in o["is_double"].as_object().into_iter().flatten() {
            assert_eq!(v.as_bool(), Some(is_double(k)), "is_double/{k}");
        }

        // cleanPrep: Number coercions, integer edge 0..2000, type words, angle 5..75, land 0..1000, gap 0..40, r3
        for c in o["clean_prep"].as_array().into_iter().flatten() {
            let got = if c.get("undefinedInput").and_then(Value::as_bool) == Some(true) {
                clean_prep(None)
            } else {
                clean_prep(Some(&c["input"]))
            };
            match got {
                Some(g) => close(&g, &c["out"], &format!("clean_prep/{}", c["name"])),
                None => assert!(c["out"].is_null(), "clean_prep/{}: expected {}", c["name"], c["out"]),
            }
        }
        assert!(clean_prep(None).is_none());
        assert!(o["clean_prep_undefined"].is_null());

        // cleanCone: D 0..500, angle 10..170 (default 90), side far|near, r3
        for c in o["clean_cone"].as_array().into_iter().flatten() {
            let got = if c.get("undefinedInput").and_then(Value::as_bool) == Some(true) {
                clean_cone(None)
            } else {
                clean_cone(Some(&c["input"]))
            };
            match got {
                Some(g) => close(&g, &c["out"], &format!("clean_cone/{}", c["name"])),
                None => assert!(c["out"].is_null(), "clean_cone/{}: expected {}", c["name"], c["out"]),
            }
        }
        assert!(clean_cone(None).is_none());
        assert!(o["clean_cone_undefined"].is_null());

        // coneDepth: (D - d) / 2 / tan(angle / 2), 0 when the cone is not wider (NaN on a cone without its angle)
        for c in o["cone_depth"].as_array().into_iter().flatten() {
            let got = njson(cone_depth(num_of(&c["d"]), &c["cone"]));
            close(&got, &c["out"], &format!("cone_depth/{}", c["name"]));
        }

        // coneWall: a tube's wall is its thickness, anything else faceThickness over the part's profile
        for c in o["cone_wall"].as_array().into_iter().flatten() {
            let got = njson(cone_wall(&c["profile"], c["face"].as_str().unwrap_or("")));
            close(&got, &c["out"], &format!("cone_wall/{}", c["name"]));
        }

        // coneProblem / prepProblem: the message keys
        for c in o["cone_problem"].as_array().into_iter().flatten() {
            let got = opt_str(cone_problem(num_of(&c["d"]), &c["cone"], num_of(&c["wall"])));
            assert_eq!(got, c["out"], "cone_problem/{}", c["name"]);
        }
        for c in o["prep_problem"].as_array().into_iter().flatten() {
            let got = opt_str(prep_problem(&c["g"], num_of(&c["tk"]), num_of(&c["edges"])));
            assert_eq!(got, c["out"], "prep_problem/{}", c["name"]);
        }

        // prepGeo: land clamp, single / double depth, run, Y
        for c in o["prep_geo"].as_array().into_iter().flatten() {
            let got = prep_geo(&c["g"], num_of(&c["tk"]));
            close(&got, &c["out"], &format!("prep_geo/{}", c["name"]));
        }

        // edgesOf: rectangle from length and width, a plate's own outline, arcs and zero-length edges
        for c in o["edges_of"].as_array().into_iter().flatten() {
            close(&Value::Array(edges_of(&c["part"])), &c["out"], &format!("edges_of/{}", c["name"]));
        }

        // partPreps: plate only, edges still there, sorted, n / a / b / len / tk / geo
        for c in o["part_preps"].as_array().into_iter().flatten() {
            close(&Value::Array(part_preps(&c["part"])), &c["out"], &format!("part_preps/{}", c["name"]));
        }

        // partCones: holes with a truthy cone, n among the cone holes, depth
        for c in o["part_cones"].as_array().into_iter().flatten() {
            close(&Value::Array(part_cones(&c["part"])), &c["out"], &format!("part_cones/{}", c["name"]));
        }

        // prepMark / coneMark: (partMark || '') + suffix + n
        for c in o["prep_mark"].as_array().into_iter().flatten() {
            assert_eq!(prep_mark(Some(&c["mark"]), num_of(&c["n"])), c["out"], "prep_mark/{:?}", c["mark"]);
        }
        assert_eq!(prep_mark(None, 4.0), o["prep_mark_undefined"]);
        for c in o["cone_mark"].as_array().into_iter().flatten() {
            assert_eq!(cone_mark(Some(&c["mark"]), num_of(&c["n"])), c["out"], "cone_mark/{:?}", c["mark"]);
        }
        assert_eq!(cone_mark(None, 4.0), o["cone_mark_undefined"]);

        // the words, from the 0.16.0 catalog
        for c in o["side_text"].as_array().into_iter().flatten() {
            assert_eq!(side_text(c["s"].as_str().unwrap_or("")), c["out"], "side_text/{:?}", c["s"]);
        }
        for c in o["type_text"].as_array().into_iter().flatten() {
            assert_eq!(type_text(c["t"].as_str().unwrap_or("")), c["out"], "type_text/{:?}", c["t"]);
        }
        for c in o["prep_text"].as_array().into_iter().flatten() {
            assert_eq!(prep_text(&c["g"]), c["out"], "prep_text/{}", c["name"]);
        }
        for c in o["cone_text"].as_array().into_iter().flatten() {
            assert_eq!(cone_text(to_number(&c["d"]), &c["cone"]), c["out"], "cone_text/{}", c["name"]);
        }

        // mirrorPreps: edge i -> n - 1 - i with an outline, n - 2 - i for a rectangle
        for c in o["mirror_preps"].as_array().into_iter().flatten() {
            let got = mirror_preps(Some(&c["list"]), num_of(&c["n"]), c["hasOutline"].as_bool().unwrap_or(false));
            close(&Value::Array(got), &c["out"], &format!("mirror_preps/{}", c["name"]));
        }
        assert_eq!(mirror_preps(None, 4.0, false), Vec::<Value>::new());
        assert_eq!(Value::Array(mirror_preps(None, 4.0, false)), o["mirror_preps_undefined"]);

        // the list: prepRows over the JSON form of built (byId) and marks (parts, asmMark, asmOf)
        let pr = &o["prep_rows"];
        let rows = prep_rows(&pr["built"], &pr["marks"]);
        close(&Value::Array(rows.clone()), &pr["out"], "prep_rows");

        // cellText: every column of every row, plus missing / null / raw fields
        let grid = &o["cell_grid"];
        let gcols = grid["cols"].as_array().cloned().unwrap_or_default();
        let grows = grid["rows"].as_array().cloned().unwrap_or_default();
        let gout = grid["out"].as_array().cloned().unwrap_or_default();
        for (i, r) in grows.iter().enumerate() {
            for (j, col) in gcols.iter().enumerate() {
                let c = col.as_str().unwrap_or("");
                let want = gout.get(i).and_then(|x| x.get(j)).cloned().unwrap_or(Value::Null);
                assert_eq!(cell_text(r, c), want.as_str().unwrap_or(""), "cell_text[{i}].{c}");
            }
        }

        // prepCsv: quoted cells, guarded formulas, CRLF rows
        for c in o["prep_csv"].as_array().into_iter().flatten() {
            let rs = c["rows"].as_array().cloned().unwrap_or_default();
            assert_eq!(prep_csv(&rs), c["out"].as_str().unwrap_or(""), "prep_csv/{}", c["name"]);
        }

        // prepJson: fixed keys, numeric columns, '' as null, model kept or absent
        for c in o["prep_json"].as_array().into_iter().flatten() {
            let rs = c["rows"].as_array().cloned().unwrap_or_default();
            let model = if c.get("hasModel").and_then(Value::as_bool) == Some(false) { None } else { Some(&c["model"]) };
            assert_eq!(prep_json(&rs, model), c["out"].as_str().unwrap_or(""), "prep_json/{}", c["name"]);
        }

        // ncPrepValues: edge -> [phi, y] (or [phi, y, -phi, y] for a double type), on the edge's first point
        for c in o["nc_prep_values"].as_array().into_iter().flatten() {
            let got: Vec<Value> = nc_prep_values(&c["part"]).into_iter().map(|(k, v)| json!([k, v])).collect();
            close(&Value::Array(got), &c["out"], &format!("nc_prep_values/{}", c["name"]));
        }

        // ncNoteLines: 'PREP' lines, the CSK summary (three holes then +n), four lines of 50 characters
        for c in o["nc_note_lines"].as_array().into_iter().flatten() {
            let got: Vec<Value> = nc_note_lines(&c["part"], Some(&c["mark"])).into_iter().map(Value::from).collect();
            close(&Value::Array(got), &c["out"], &format!("nc_note_lines/{}", c["name"]));
        }
        let m4 = &pr["built"]["byId"]["m4"];
        let got: Vec<Value> = nc_note_lines(m4, None).into_iter().map(Value::from).collect();
        close(&Value::Array(got), &o["nc_note_lines_undefined_mark"], "nc_note_lines/undefined");

        // dxfNotes: edge middles and cone holes, y from the plate's lower edge, degree and diameter symbols spelled
        for c in o["dxf_notes"].as_array().into_iter().flatten() {
            close(&Value::Array(dxf_notes(&c["part"], Some(&c["mark"]))), &c["out"], &format!("dxf_notes/{}", c["name"]));
        }
        close(&Value::Array(dxf_notes(m4, None)), &o["dxf_notes_undefined_mark"], "dxf_notes/undefined");
    }
}
