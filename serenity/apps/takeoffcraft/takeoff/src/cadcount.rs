//! `cadcount.js` — exact counting from a CAD drawing (TakeoffCraft 0.7 TD.3, TD.5). DOM-free.
//!
//!   index_drawing(model, opts) → Index        every block reference (INSERT, MINSERT expanded, nested), every top-level
//!                                             shape with a point, every text — once, with its place in the drawing
//!   catalog(ix, refs)                         what a person can pick: blocks (dynamic variants apart), layer × type, texts
//!   count_blocks(ix, refs, query)             by block name (+ dynamic variant, layer, nested or top level)
//!   count_shapes(ix, refs, query)             by layer + entity type
//!   count_texts(ix, refs, query)              by text (TEXT, MTEXT, attribute values, multileader text)
//!   hidden_layers(ix, refs)                   layers that are off or frozen (not counted unless chosen)
//!   nearest_ref(refs, x, y, tol, kinds)       for "pick one on the sheet"
//!   drawing_units(model) · shape_point(e) · read_text(e) · walk_inside(model, ix, visit, limits)
//!
//! The drawing model is the plain JSON shape `cc-io-dwg`'s readDwg / read_dxf_model produce (blocks, layouts, tables,
//! header), i.e. the JavaScript `readDwg` model. A reference ("ref") is
//! `{ id, kind: 'insert'|'shape'|'text', type, name, key, variant, layer, x, y, space, depth, via, hidden, handle, rot,
//! attribs, text }` (the fields the kind carries).
//!
//! Layers (TD.5): a layer that is off or frozen in the file is "hidden"; the `override_map` (name → true shown | false
//! hidden, shared with the page's layer panel) overrides the file either way, and [`Index::is_hidden`] is the one
//! answer. Hidden layers are not counted unless the query says `hidden: 'include'`; the count says how many it left out.
//! Linked drawings (xrefs) count where they are inserted when their model is passed in; `ix.xrefs` lists each with
//! whether it was loaded. Objects that cannot be placed (proxy / unknown classes, no usable point) are listed by type in
//! `ix.unplaced_by` and `ix.unknown` — never dropped without a word.
//!
//! Counting is exact and honest: nothing is guessed, an object that cannot be placed is reported (`unplaced`), the walk
//! stops at its caps and says so (`truncated`), a block that is missing or too deeply nested is listed (`skipped`).
//! Drawing content is untrusted: every number is checked, nothing here evaluates anything.

#![allow(clippy::arithmetic_side_effects)]

use crate::jsmath::{atan2, cos, sin};
use crate::jv;
use cc_io_dwg::compile::{collate, collate_plain, mtext_lines, plain_text};
use cc_io_dwg::util::to_i32;
use cc_m3d::js::{hypot3, to_fixed};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

/// `LIMITS` (the JS object): recursion depth, refs and array cells.
pub const LIMIT_DEPTH: f64 = 20.0;
pub const LIMIT_REFS: f64 = 1_500_000.0;
pub const LIMIT_ARRAY: f64 = 1_000_000.0;

/// INSUNITS → feet per drawing unit (DXF reference, `$INSUNITS`). Codes with no entry have no usable length.
const FT: [(f64, f64); 17] = [
    (1.0, 1.0 / 12.0),
    (2.0, 1.0),
    (3.0, 5280.0),
    (4.0, 0.001 / 0.3048),
    (5.0, 0.01 / 0.3048),
    (6.0, 1.0 / 0.3048),
    (7.0, 1000.0 / 0.3048),
    (8.0, 1e-6 / 12.0),
    (9.0, 0.001 / 12.0),
    (10.0, 3.0),
    (14.0, 0.1 / 0.3048),
    (15.0, 10.0 / 0.3048),
    (16.0, 100.0 / 0.3048),
    (21.0, 1200.0 / 3937.0),
    (22.0, 100.0 / 3937.0 / 12.0),
    (23.0, 3600.0 / 3937.0),
    (24.0, 5280.0 * 1200.0 / 3937.0),
];
/// INSUNITS → the unit's key (the language file's `cad.unit.<key>`).
pub const UNIT_NAMES: [(&str, &str); 17] = [
    ("1", "inches"),
    ("2", "feet"),
    ("3", "miles"),
    ("4", "millimeters"),
    ("5", "centimeters"),
    ("6", "meters"),
    ("7", "kilometers"),
    ("8", "microinches"),
    ("9", "mils"),
    ("10", "yards"),
    ("14", "decimeters"),
    ("15", "decameters"),
    ("16", "hectometers"),
    ("21", "us_survey_feet"),
    ("22", "us_survey_inches"),
    ("23", "us_survey_yards"),
    ("24", "us_survey_miles"),
];

type M6 = [f64; 6];
const IDENT: M6 = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn get<'a>(v: Option<&'a Value>, k: &str) -> Option<&'a Value> {
    v.and_then(Value::as_object).and_then(|o| o.get(k))
}
fn arr<'a>(v: Option<&'a Value>, k: &str) -> &'a [Value] {
    get(v, k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}
fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}
/// `typeof v === 'number' && Number.isFinite(v)`.
fn fin(v: Option<&Value>) -> Option<f64> {
    jv::finite(v)
}
fn num_or(v: Option<&Value>, d: f64) -> f64 {
    fin(v).unwrap_or(d)
}
/// `num(e.field, d) || d` (a zero scale becomes 1).
fn positive_or(v: Option<&Value>, d: f64) -> f64 {
    let x = num_or(v, d);
    if x != 0.0 && !x.is_nan() { x } else { d }
}
fn is_pt(v: Option<&Value>) -> Option<(f64, f64)> {
    let o = v?.as_object()?;
    Some((fin(o.get("x"))?, fin(o.get("y"))?))
}
fn layer_str(e: Option<&Value>) -> String {
    match get(e, "layer") {
        Some(v) if truthy(Some(v)) => jv::to_string(Some(v)),
        _ => "0".to_string(),
    }
}
fn js_flag(v: Option<&Value>, mask: i32) -> bool {
    to_i32(jv::to_number(v)) & mask != 0
}
fn ff(v: f64) -> Value {
    jv::n(v)
}

/// `fold(s)`: `String(s ?? '').trim().toLowerCase()`.
fn fold(v: Option<&Value>) -> String {
    jv::to_string_or_empty(v).trim_matches(|c| jv::is_space(c)).to_lowercase()
}

// ---- affine matrices [a, b, c, d, e, f] as dwg-compile.js uses them
fn mul(a: &M6, b: &M6) -> M6 {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}
fn translate(x: f64, y: f64) -> M6 {
    [1.0, 0.0, 0.0, 1.0, x, y]
}
fn scale_m(sx: f64, sy: f64) -> M6 {
    [sx, 0.0, 0.0, sy, 0.0, 0.0]
}
fn rot_m(r: f64) -> M6 {
    let c = cos(r);
    let s = sin(r);
    [c, s, -s, c, 0.0, 0.0]
}
/// `ocs(m, ext)`: a -Z extrusion mirrors X (as dwg-compile.js).
fn ocs(m: &M6, ext: Option<&Value>) -> M6 {
    let z = get(ext, "z");
    if matches!(z, Some(Value::Number(n)) if n.as_f64().is_some_and(|z| z < -0.5)) { mul(m, &scale_m(-1.0, 1.0)) } else { *m }
}
fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit3(v: [f64; 3]) -> [f64; 3] {
    let k = hypot3(v[0], v[1], v[2]);
    [v[0] / k, v[1] / k, v[2] / k]
}
fn or_zero(v: Option<&Value>) -> f64 {
    if truthy(v) { jv::to_number(v) } else { 0.0 }
}
/// `planOcs(ext, z)`: a tilted extrusion → the object coordinate system seen from above, as an affine.
fn plan_ocs(ext: Option<&Value>, z: f64) -> Option<M6> {
    let e = ext?.as_object()?;
    let l = hypot3(or_zero(e.get("x")), or_zero(e.get("y")), or_zero(e.get("z")));
    if l < 1e-12 {
        return None;
    }
    let n = [or_zero(e.get("x")) / l, or_zero(e.get("y")) / l, or_zero(e.get("z")) / l];
    if n[0].abs() < 1e-9 && n[1].abs() < 1e-9 {
        return None;
    }
    let ax =
        unit3(if n[0].abs() < 1.0 / 64.0 && n[1].abs() < 1.0 / 64.0 { cross3([0.0, 1.0, 0.0], n) } else { cross3([0.0, 0.0, 1.0], n) });
    let ay = unit3(cross3(n, ax));
    Some([ax[0], ax[1], ay[0], ay[1], n[0] * z, n[1] * z])
}
/// `insertOcs(m, e)`: the tilted arbitrary-axis rule seen from above (or the plain -Z mirror).
fn insert_ocs(m: &M6, e: &Value) -> M6 {
    let iz = get(get(Some(e), "insert"), "z");
    let z = num_or(iz, 0.0);
    let tilt = plan_ocs(get(Some(e), "extrusion"), z);
    match tilt {
        Some(t) => mul(m, &t),
        None => ocs(m, get(Some(e), "extrusion")),
    }
}
fn at(m: &M6, x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

fn type_name(e: &Value) -> String {
    let ty = get(Some(e), "type");
    if ty.and_then(Value::as_str) == Some("UNKNOWN") {
        let dxf = get(Some(e), "dxfName");
        let cls = get(Some(e), "className");
        if truthy(dxf) {
            jv::to_string(dxf)
        } else if truthy(cls) {
            jv::to_string(cls)
        } else {
            "UNKNOWN".to_string()
        }
    } else {
        jv::to_string(ty)
    }
}
fn is_dim(t: &str) -> bool {
    t.starts_with("DIMENSION") || t == "ARC_DIMENSION" || t == "LARGE_RADIAL_DIMENSION"
}

/// `drawingUnits(model)`: the drawing's length unit: `{ code, name, feetPerUnit }`; feetPerUnit is null for "unitless"
/// and units that are not lengths we know.
pub fn drawing_units(model: &Value) -> Value {
    let header = get(Some(model), "header");
    let code = jv::to_number(header.and_then(|h| get(Some(h), "INSUNITS")));
    let int = code.is_finite() && code.trunc() == code;
    let name = if int {
        let key = cc_m3d::js::num_str(code);
        UNIT_NAMES.iter().find(|(k, _)| *k == key).map(|(_, n)| *n).unwrap_or("")
    } else {
        ""
    };
    let ft = if int { FT.iter().find(|(k, _)| *k == code).map(|(_, v)| *v) } else { None };
    let feet = match ft {
        Some(v) if v.is_finite() && v > 0.0 => ff(v),
        _ => Value::Null,
    };
    json!({ "code": ff(if int { code } else { 0.0 }), "name": name, "feetPerUnit": feet })
}

// ---- text

/// `textOf(s)`: `String(plainText(String(s ?? ''))).replace(/\s+/g, ' ').trim()`.
fn text_of(v: Option<&Value>) -> String {
    let raw = jv::to_string_or_empty(v);
    let flat = plain_text(&jv::utf16(&raw));
    collapse_ws(&jv::from16(&flat))
}
/// `mtextOf(s)`: `mtextLines(String(s ?? '')).join(' ').replace(/\s+/g, ' ').trim()`.
fn mtext_of(v: Option<&Value>) -> String {
    let raw = jv::to_string_or_empty(v);
    let lines = mtext_lines(&jv::utf16(&raw));
    let joined = lines.iter().map(|l| jv::from16(l)).collect::<Vec<_>>().join(" ");
    collapse_ws(&joined)
}
fn collapse_ws(s: &str) -> String {
    let mut out = String::new();
    let mut pending = false;
    for c in s.chars() {
        if jv::is_space(c) {
            pending = true;
        } else {
            if pending && !out.is_empty() {
                out.push(' ');
            }
            pending = false;
            out.push(c);
        }
    }
    out
}

/// What a text entity reads, with format codes dropped; '' when it reads nothing.
pub fn read_text(e: &Value) -> String {
    let ty = get(Some(e), "type").and_then(Value::as_str).unwrap_or("");
    match ty {
        "TEXT" | "ATTRIB" | "ATTDEF" => {
            if jv::to_number(get(Some(e), "attType")) > 1.0 && truthy(get(Some(e), "mtext")) {
                mtext_of(get(Some(e), "mtext").and_then(|m| get(Some(m), "value")))
            } else {
                text_of(get(Some(e), "value"))
            }
        }
        "MTEXT" => mtext_of(get(Some(e), "value")),
        "MULTILEADER" => {
            let label = get(Some(e), "context").and_then(|c| get(Some(c), "text")).and_then(|t| get(Some(t), "label"));
            mtext_of(label)
        }
        _ => String::new(),
    }
}

fn box_center<'a>(mut pts: impl Iterator<Item = &'a Value>) -> Option<(f64, f64)> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for v in pts.by_ref() {
        if let Some((x, y)) = is_pt(Some(v)) {
            if x < x0 {
                x0 = x;
            }
            if x > x1 {
                x1 = x;
            }
            if y < y0 {
                y0 = y;
            }
            if y > y1 {
                y1 = y;
            }
        }
    }
    if x0 <= x1 { Some(((x0 + x1) / 2.0, (y0 + y1) / 2.0)) } else { None }
}

/// A point that stands for a shape (centre, middle, centre of its box); None when it has none.
pub fn shape_point_xy(e: &Value) -> Option<(f64, f64)> {
    let ty = get(Some(e), "type").and_then(Value::as_str).unwrap_or("");
    match ty {
        "LINE" => {
            let (ax, ay) = is_pt(get(Some(e), "start"))?;
            let (bx, by) = is_pt(get(Some(e), "end"))?;
            Some(((ax + bx) / 2.0, (ay + by) / 2.0))
        }
        "CIRCLE" | "ARC" | "ELLIPSE" => is_pt(get(Some(e), "center")),
        "POINT" => is_pt(get(Some(e), "position")),
        "LWPOLYLINE" | "POLYLINE_2D" | "POLYLINE_3D" | "POLYLINE_PFACE" | "POLYLINE_MESH" => box_center(arr(Some(e), "vertices").iter()),
        "TEXT" | "MTEXT" => is_pt(get(Some(e), "insert")),
        "SOLID" | "TRACE" | "3DFACE" => box_center(arr(Some(e), "points").iter()),
        "SPLINE" => {
            let fit = get(Some(e), "fit");
            let use_fit = match fit {
                Some(Value::Array(a)) => !a.is_empty(),
                Some(Value::String(s)) => !s.is_empty(),
                _ => false,
            };
            if use_fit { box_center(arr(Some(e), "fit").iter()) } else { box_center(arr(Some(e), "control").iter()) }
        }
        "HATCH" => {
            let Some(l) = arr(Some(e), "loops").first() else { return None };
            if truthy(get(Some(l), "polyline")) {
                box_center(arr(get(Some(l), "polyline"), "vertices").iter())
            } else {
                let mut pts: Vec<&Value> = Vec::new();
                for d in arr(Some(l), "edges") {
                    for k in ["start", "end", "center"] {
                        if let Some(v) = get(Some(d), k) {
                            if truthy(Some(v)) {
                                pts.push(v);
                            }
                        }
                    }
                }
                box_center(pts.into_iter())
            }
        }
        "LEADER" => box_center(arr(Some(e), "vertices").iter()),
        "MULTILEADER" => {
            let ctx = get(Some(e), "context");
            let t = get(ctx, "text")
                .and_then(|t| get(Some(t), "location"))
                .filter(|v| truthy(Some(v)))
                .or_else(|| get(ctx, "block").and_then(|b| get(Some(b), "location")).filter(|v| truthy(Some(v))));
            is_pt(t)
        }
        _ => {
            if is_dim(ty) {
                return is_pt(get(Some(e), "textMid")).or_else(|| is_pt(get(Some(e), "defPoint")));
            }
            for k in ["insert", "position", "center", "start"] {
                if let Some(p) = is_pt(get(Some(e), k)) {
                    return Some(p);
                }
            }
            None
        }
    }
}

/// `shapePoint(e)` as JSON: `{ x, y }` or null.
pub fn shape_point(e: &Value) -> Value {
    match shape_point_xy(e) {
        Some((x, y)) => json!({ "x": ff(x), "y": ff(y) }),
        None => Value::Null,
    }
}

// ---- dynamic blocks (dwg-dynamic.js, read only)

#[derive(Clone, Debug)]
struct Vis {
    label: Option<String>,
    states: Vec<(String, HashSet<String>)>,
}

#[derive(Clone, Debug)]
struct DynDef<'a> {
    name: String,
    block: &'a Value,
    vis: Option<Vis>,
}

#[derive(Debug, Default)]
struct Defs<'a> {
    map: HashMap<String, DynDef<'a>>,
}

fn visibility_of(block: &Value) -> Option<Vis> {
    let params = arr(get(Some(block), "dynamic"), "params");
    let p = params.iter().find(|x| matches!(get(Some(x), "states"), Some(Value::Array(a)) if !a.is_empty()))?;
    let label = get(Some(p), "label").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string);
    let states = arr(Some(p), "states")
        .iter()
        .map(|s| {
            let name = jv::to_string_or_empty(get(Some(s), "name"));
            let handles: HashSet<String> = arr(Some(s), "entities").iter().map(|h| jv::to_string(Some(h))).collect();
            (name, handles)
        })
        .collect();
    Some(Vis { label, states })
}

fn build_defs(model: &Value) -> Defs<'_> {
    let mut map = HashMap::new();
    for b in arr(Some(model), "blocks") {
        if !truthy(get(Some(b), "dynamic")) || !truthy(get(Some(b), "record")) {
            continue;
        }
        let tn = get(Some(b), "trueName");
        let name = if truthy(tn) && !jv::to_string(tn).starts_with('*') { jv::to_string(tn) } else { jv::to_string(get(Some(b), "name")) };
        let key = jv::to_string(get(Some(b), "record"));
        map.insert(key, DynDef { name, block: b, vis: visibility_of(b) });
    }
    Defs { map }
}

#[derive(Clone, Debug, PartialEq)]
struct DynInfo {
    name: String,
    label: Option<String>,
    state: Option<String>,
    states: Vec<String>,
    others: Vec<String>,
}

fn state_for(vis: &Vis, shown: &HashSet<String>) -> Option<String> {
    vis.states.iter().find(|(_, hs)| hs.len() == shown.len() && shown.iter().all(|h| hs.contains(h))).map(|(n, _)| n.clone())
}

fn dynamic_of<'a>(model: &'a Value, insert: &Value, defs: &Defs<'a>) -> Option<DynInfo> {
    let ty = get(Some(insert), "type").and_then(Value::as_str).unwrap_or("");
    if ty != "INSERT" && ty != "MINSERT" {
        return None;
    }
    let blk = arr(Some(model), "blocks").iter().find(|b| get(Some(b), "name") == get(Some(insert), "block"));
    let dy = get(Some(insert), "dyn");
    let rec = get(dy, "def")
        .filter(|v| truthy(Some(v)))
        .or_else(|| blk.and_then(|b| get(Some(b), "dynamicOf")).filter(|v| truthy(Some(v))))
        .or_else(|| blk.filter(|b| truthy(get(Some(b), "dynamic"))).and_then(|b| get(Some(b), "record")));
    let def = rec.map(|r| jv::to_string(Some(r))).and_then(|k| defs.map.get(&k))?;
    let mut state = match get(dy, "state") {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        _ => None,
    };
    if state.is_none()
        && let (Some(vis), Some(b)) = (&def.vis, blk)
    {
        let d_ents = arr(Some(def.block), "entities");
        let same = core::ptr::eq(b, def.block);
        let mut shown: HashSet<String> = HashSet::new();
        if same {
            for e in d_ents {
                if !truthy(get(Some(e), "invisible")) {
                    let h = get(Some(e), "handle");
                    if truthy(h) {
                        shown.insert(jv::to_string(h));
                    }
                }
            }
        } else {
            for (i, e) in arr(Some(b), "entities").iter().enumerate() {
                if truthy(Some(e)) && !truthy(get(Some(e), "invisible")) {
                    if let Some(h) = d_ents.get(i).and_then(|d| get(Some(d), "handle")) {
                        if truthy(Some(h)) {
                            shown.insert(jv::to_string(Some(h)));
                        }
                    }
                }
            }
        }
        state = state_for(vis, &shown);
    }
    let states: Vec<String> = def.vis.as_ref().map(|v| v.states.iter().map(|(n, _)| n.clone()).collect()).unwrap_or_default();
    let others: Vec<String> = states.iter().filter(|s| Some(*s) != state.as_ref()).cloned().collect();
    Some(DynInfo { name: def.name.clone(), label: def.vis.as_ref().and_then(|v| v.label.clone()), state, states, others })
}

// ---- the drawing index

#[derive(Debug, Default)]
struct BlockSet<'a> {
    by_name: HashMap<String, &'a Value>,
    by_record: HashMap<String, &'a Value>,
    model_space: Option<&'a Value>,
}

impl<'a> BlockSet<'a> {
    fn build(model: &'a Value) -> Self {
        let mut out = BlockSet::default();
        for b in arr(Some(model), "blocks") {
            if !b.is_object() {
                continue;
            }
            let name = jv::to_string(get(Some(b), "name"));
            out.by_name.insert(name.clone(), b);
            if truthy(get(Some(b), "record")) {
                out.by_record.insert(jv::to_string(get(Some(b), "record")), b);
            }
            if out.model_space.is_none() && name.eq_ignore_ascii_case("*model_space") {
                out.model_space = Some(b);
            }
        }
        out
    }
}

fn entities_of<'a>(b: Option<&'a Value>) -> &'a [Value] {
    b.and_then(|b| b.get("entities")).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

fn base_of_block(blk: &Value) -> (f64, f64) {
    let base = get(Some(blk), "base");
    if truthy(base) { (jv::num(get(base, "x")).unwrap_or(f64::NAN), jv::num(get(base, "y")).unwrap_or(f64::NAN)) } else { (0.0, 0.0) }
}

struct XData<'a> {
    model: &'a Value,
    blocks: BlockSet<'a>,
    defs: Defs<'a>,
    entities: &'a [Value],
    base: (f64, f64),
    layers: HashMap<String, (bool, bool)>,
}

impl<'a> XData<'a> {
    fn build(xm: &'a Value) -> Self {
        let blocks = BlockSet::build(xm);
        let entities = entities_of(blocks.model_space);
        let defs = build_defs(xm);
        let ins = get(Some(xm), "header").and_then(|h| get(Some(h), "INSBASE"));
        let base =
            if truthy(ins) { (jv::num(get(ins, "x")).unwrap_or(f64::NAN), jv::num(get(ins, "y")).unwrap_or(f64::NAN)) } else { (0.0, 0.0) };
        let mut layers = HashMap::new();
        for l in arr(get(Some(xm), "tables"), "layers") {
            if let Some(name) = get(Some(l), "name").and_then(Value::as_str) {
                layers.insert(name.to_string(), (truthy(get(Some(l), "off")), truthy(get(Some(l), "frozen"))));
            }
        }
        XData { model: xm, blocks, defs, entities, base, layers }
    }
}

/// Options of [`index_drawing`]: the xref models (`key` = xref block name in lower case → a read model), caps, and the
/// layer panel's choices (`override_map`: layer name → true shown | false hidden).
#[derive(Default)]
pub struct IndexOpts<'a> {
    pub xrefs: Vec<(String, &'a Value)>,
    pub limits: Option<&'a Value>,
    pub override_map: Option<&'a Value>,
}

#[derive(Debug)]
pub struct Index {
    pub refs: Vec<Value>,
    pub units: Value,
    pub layers: Map<String, Value>,
    pub skipped: Map<String, Value>,
    pub truncated: bool,
    pub unplaced: f64,
    pub unplaced_by: Map<String, Value>,
    pub unknown: Map<String, Value>,
    pub spaces: Vec<Value>,
    pub xrefs: Vec<Value>,
    pub override_map: Map<String, Value>,
    /// FX.1124: the legend boxes found (the smallest rectangle round each LEGEND / KEY word); insert refs drawn
    /// inside one carry `legend: true` and counts leave them out unless the query says `legend: "include"`.
    pub legend: Vec<Value>,
    xref_layers: HashMap<String, HashMap<String, (bool, bool)>>,
}

impl Index {
    /// The one answer to "is this layer hidden": the page's override, else the file (off or frozen).
    pub fn is_hidden(&self, name: &str) -> bool {
        hidden_in_parts(name, &self.layers, &self.xref_layers, &self.override_map)
    }
    /// A layer's record `{ name, handle, on, frozen, off }` (a fresh one when the drawing has no such layer).
    pub fn layer_of(&self, name: &str) -> Value {
        if let Some(l) = self.layers.get(name) {
            return l.clone();
        }
        json!({ "name": name, "handle": "", "on": true, "frozen": false, "off": false })
    }
    pub fn all(&self) -> &[Value] {
        &self.refs
    }
    /// The serializable half of the index (what the oracle script compares).
    pub fn summary(&self) -> Value {
        json!({
            "refs": self.refs,
            "units": self.units,
            "layers": Value::Object(self.layers.clone()),
            "skipped": Value::Object(self.skipped.clone()),
            "truncated": self.truncated,
            "unplaced": ff(self.unplaced),
            "unplacedBy": Value::Object(self.unplaced_by.clone()),
            "unknown": Value::Object(self.unknown.clone()),
            "spaces": self.spaces,
            "xrefs": self.xrefs,
        })
    }
}

struct Caps {
    depth: f64,
    refs: f64,
    array: f64,
}

fn caps_of(limits: Option<&Value>) -> Caps {
    let at = |k: &str, d: f64| match limits.and_then(Value::as_object).and_then(|o| o.get(k)) {
        Some(v) => jv::to_number(Some(v)),
        None => d,
    };
    Caps { depth: at("depth", LIMIT_DEPTH), refs: at("refs", LIMIT_REFS), array: at("array", LIMIT_ARRAY) }
}

fn bump(map: &mut Map<String, Value>, k: &str, n: f64) {
    let cur = map.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    map.insert(k.to_string(), ff(cur + n));
}

struct Ctx<'a, 'b> {
    m: M6,
    layer: Option<String>,
    depth: usize,
    via: Vec<String>,
    space: String,
    blocks: &'b BlockSet<'a>,
    defs: &'b Defs<'a>,
    model: &'a Value,
    xp: String,
    deep_shapes: bool,
}

struct Walker {
    refs: Vec<Value>,
    skipped: Map<String, Value>,
    truncated: bool,
    unplaced: f64,
    unplaced_by: Map<String, Value>,
    unknown: Map<String, Value>,
    spaces: Vec<Value>,
    xrefs_out: Vec<Value>,
    layers: Map<String, Value>,
    xref_layers: HashMap<String, HashMap<String, (bool, bool)>>,
    override_map: Map<String, Value>,
    caps: Caps,
    seq: usize,
    /// FX.1124: the top-level words that head a legend and the top-level rectangles drawn round them
    legend_texts: Vec<(String, f64, f64)>,
    rects: Vec<Value>,
}

impl Walker {
    fn skip(&mut self, why: &str, n: f64) {
        bump(&mut self.skipped, why, n);
    }
    fn no_place(&mut self, e: &Value) {
        self.unplaced += 1.0;
        let k = type_name(e);
        bump(&mut self.unplaced_by, &k, 1.0);
    }
    fn hidden_layer(&self, name: &str) -> bool {
        if let Some(v) = self.override_map.get(name) {
            return !truthy(Some(v));
        }
        if let Some(l) = self.layers.get(name) {
            return truthy(l.get("off")) || truthy(l.get("frozen"));
        }
        if let Some(i) = name.find('|') {
            if i > 0 {
                let key = name.get(..i).unwrap_or("").to_lowercase();
                let lname = name.get(i + 1..).unwrap_or("");
                if let Some(x) = self.xref_layers.get(&key) {
                    if let Some((off, frozen)) = x.get(lname) {
                        return *off || *frozen;
                    }
                }
            }
        }
        false
    }
    fn hidden_name(&self, src: &str, ctx: &Ctx<'_, '_>) -> String {
        if src == "0" && ctx.layer.as_deref().is_some_and(|s| !s.is_empty()) {
            ctx.layer.clone().unwrap_or_default()
        } else {
            src.to_string()
        }
    }
    fn layer_name(&self, src: &str, ctx: &Ctx<'_, '_>) -> String {
        if src == "0" && ctx.layer.as_deref().is_some_and(|s| !s.is_empty()) {
            ctx.layer.clone().unwrap_or_default()
        } else if !ctx.xp.is_empty() {
            format!("{}{}", ctx.xp, src)
        } else {
            src.to_string()
        }
    }

    fn walk(&mut self, xdata: &HashMap<String, XData<'_>>, entities: &[Value], ctx: &Ctx<'_, '_>) {
        for e in entities {
            if self.refs.len() as f64 >= self.caps.refs {
                self.truncated = true;
                return;
            }
            if !truthy(Some(e)) || truthy(get(Some(e), "invisible")) {
                continue;
            }
            let src = layer_str(Some(e));
            let layer = self.layer_name(&src, ctx);
            let ty = get(Some(e), "type").and_then(Value::as_str).unwrap_or("");
            if ty == "INSERT" || ty == "MINSERT" {
                self.insert(xdata, e, ctx, layer);
                continue;
            }
            if SHAPE_SKIP.contains(&ty) {
                continue;
            }
            if ty == "UNKNOWN" {
                let k = type_name(e);
                bump(&mut self.unknown, &k, 1.0);
            }
            let m = ocs(&ctx.m, get(Some(e), "extrusion"));
            let txt = read_text(e);
            let Some((p0x, p0y)) = shape_point_xy(e) else {
                self.no_place(e);
                continue;
            };
            let (px, py) = at(&m, p0x, p0y);
            let hidden = self.hidden_layer(&self.hidden_name(&src, ctx));
            let handle: Value = get(Some(e), "handle").filter(|h| truthy(Some(h))).cloned().unwrap_or_else(|| Value::String(String::new()));
            // FX.1124: a legend is the smallest rectangle round the word LEGEND (or KEY, SYMBOL KEY ...); the block
            // references drawn inside it are samples of the symbols, not things in the building
            if ctx.depth == 0 && ctx.xp.is_empty() {
                if !txt.is_empty() && matches!(ty, "TEXT" | "MTEXT" | "MULTILEADER") && legend_word(&txt) {
                    self.legend_texts.push((ctx.space.clone(), px, py));
                }
                if let Some((x0, y0, x1, y1)) = rect_of(e, &m) {
                    self.rects.push(rect_json(x0, y0, x1, y1, &ctx.space));
                }
            }
            let base_id = self.seq;
            self.seq += 1;
            let base = |id: usize| -> Map<String, Value> {
                let mut o = Map::new();
                o.insert("id".into(), ff(id as f64));
                o.insert("layer".into(), Value::String(layer.clone()));
                o.insert("x".into(), ff(px));
                o.insert("y".into(), ff(py));
                o.insert("space".into(), Value::String(ctx.space.clone()));
                o.insert("depth".into(), ff(ctx.depth as f64));
                o.insert("via".into(), Value::Array(ctx.via.iter().map(|s| Value::String(s.clone())).collect()));
                o.insert("hidden".into(), Value::Bool(hidden));
                o.insert("handle".into(), handle.clone());
                o
            };
            if !txt.is_empty() && matches!(ty, "TEXT" | "MTEXT" | "MULTILEADER") {
                let mut o = base(base_id);
                o.insert("kind".into(), Value::String("text".into()));
                o.insert("type".into(), get(Some(e), "type").cloned().unwrap_or(Value::Null));
                o.insert("text".into(), Value::String(txt));
                self.refs.push(Value::Object(o));
            }
            if ctx.depth == 0 || ctx.deep_shapes {
                let id = self.seq;
                self.seq += 1;
                let mut o = base(id);
                o.insert("kind".into(), Value::String("shape".into()));
                o.insert("type".into(), Value::String(type_name(e)));
                self.refs.push(Value::Object(o));
            }
        }
    }

    fn insert(&mut self, xdata: &HashMap<String, XData<'_>>, e: &Value, ctx: &Ctx<'_, '_>, layer: String) {
        let block_name_val = get(Some(e), "block");
        let block_name = jv::to_string(block_name_val);
        let Some(blk) = ctx.blocks.by_name.get(&block_name).copied() else {
            self.skip(&format!("missing block {block_name}"), 1.0);
            return;
        };
        if ctx.depth as f64 >= self.caps.depth {
            self.skip("nested too deep", 1.0);
            return;
        }
        let is_x = js_flag(get(Some(blk), "flags"), 4);
        let x = if is_x { xdata.get(&block_name.to_lowercase()) } else { None };
        if is_x && x.is_none() {
            return;
        }
        let m = insert_ocs(&ctx.m, e);
        let sx = positive_or(get(Some(e), "scale").and_then(|s| get(Some(s), "x")), 1.0);
        let sy = positive_or(get(Some(e), "scale").and_then(|s| get(Some(s), "y")), 1.0);
        let cols = num_or(get(Some(e), "cols"), 1.0).floor().min(self.caps.array).max(1.0);
        let rows = num_or(get(Some(e), "rows"), 1.0).floor().min(self.caps.array).max(1.0);
        if cols * rows > self.caps.array {
            self.skip("array too large", 1.0);
            return;
        }
        let Some((ix, iy)) = is_pt(get(Some(e), "insert")) else {
            self.no_place(e);
            return;
        };
        let mut dyn_info = dynamic_of(ctx.model, e, ctx.defs);
        if dyn_info.is_none()
            && truthy(get(Some(blk), "dynamicOf"))
            && let Some(def) = ctx.blocks.by_record.get(&jv::to_string(get(Some(blk), "dynamicOf")))
            && !core::ptr::eq(*def, blk)
        {
            dyn_info = Some(DynInfo {
                name: jv::to_string(get(Some(def), "name")),
                label: None,
                state: None,
                states: Vec::new(),
                others: Vec::new(),
            });
        }
        let name = if let Some(d) = &dyn_info {
            d.name.clone()
        } else if is_x {
            block_name.clone()
        } else {
            let tn = get(Some(blk), "trueName");
            if truthy(tn) && !jv::to_string(tn).starts_with('*') { jv::to_string(tn) } else { block_name.clone() }
        };
        let mut attribs = Map::new();
        for a in arr(Some(e), "attribs") {
            if let Some(tag) = get(Some(a), "tag") {
                if truthy(Some(tag)) {
                    attribs.insert(jv::to_string(Some(tag)).to_uppercase(), Value::String(read_text(a)));
                }
            }
        }
        let rot = num_or(get(Some(e), "rotation"), 0.0);
        let rc = cos(rot);
        let rs = sin(rot);
        let content: &[Value] = match x {
            Some(xd) => xd.entities,
            None => entities_of(Some(blk)),
        };
        let bp = match x {
            Some(xd) => xd.base,
            None => base_of_block(blk),
        };
        let src = layer_str(Some(e));
        let hidden_self = self.hidden_layer(&self.hidden_name(&src, ctx));
        let m1m0 = {
            let a = m[1];
            let b = m[0];
            (a != 0.0 && !a.is_nan()) || (b != 0.0 && !b.is_nan())
        };
        let rot_out = rot + if m1m0 { atan2(m[1], m[0]) } else { 0.0 };
        let anon = if dyn_info.is_none() && block_name.starts_with('*') { block_name.clone() } else { String::new() };
        let key = name.to_lowercase();
        let cell_multi = cols * rows > 1.0;
        let mut r = 0.0f64;
        while r < rows {
            let mut c = 0.0f64;
            while c < cols {
                if self.refs.len() as f64 >= self.caps.refs {
                    self.truncated = true;
                    return;
                }
                let dx = c * num_or(get(Some(e), "colSpacing"), 0.0);
                let dy = r * num_or(get(Some(e), "rowSpacing"), 0.0);
                let (px, py) = at(&m, ix + rc * dx - rs * dy, iy + rs * dx + rc * dy);
                let mut o = Map::new();
                o.insert("id".into(), ff(self.seq as f64));
                self.seq += 1;
                o.insert("kind".into(), Value::String("insert".into()));
                o.insert("type".into(), Value::String("INSERT".into()));
                o.insert("name".into(), Value::String(name.clone()));
                o.insert("key".into(), Value::String(key.clone()));
                o.insert("anon".into(), Value::String(anon.clone()));
                o.insert(
                    "variant".into(),
                    match &dyn_info {
                        Some(d) => Value::String(d.state.clone().unwrap_or_default()),
                        None => Value::Null,
                    },
                );
                o.insert("dynamic".into(), Value::Bool(dyn_info.is_some()));
                o.insert("layer".into(), Value::String(layer.clone()));
                o.insert("x".into(), ff(px));
                o.insert("y".into(), ff(py));
                o.insert("space".into(), Value::String(ctx.space.clone()));
                o.insert("depth".into(), ff(ctx.depth as f64));
                o.insert("via".into(), Value::Array(ctx.via.iter().map(|s| Value::String(s.clone())).collect()));
                o.insert("hidden".into(), Value::Bool(hidden_self));
                o.insert(
                    "handle".into(),
                    get(Some(e), "handle").filter(|h| truthy(Some(h))).cloned().unwrap_or_else(|| Value::String(String::new())),
                );
                o.insert("rot".into(), ff(rot_out));
                o.insert("attribs".into(), Value::Object(attribs.clone()));
                o.insert("cell".into(), if cell_multi { json!([ff(r), ff(c)]) } else { Value::Null });
                self.refs.push(Value::Object(o));
                let local =
                    mul(&mul(&translate(ix, iy), &rot_m(rot)), &mul(&scale_m(sx, sy), &translate(-bp.0 + dx / sx, -bp.1 + dy / sy)));
                let mut via = ctx.via.clone();
                via.push(name.clone());
                let sub = Ctx {
                    m: mul(&m, &local),
                    layer: Some(layer.clone()),
                    depth: ctx.depth.saturating_add(1),
                    via,
                    space: ctx.space.clone(),
                    blocks: x.map(|xd| &xd.blocks).unwrap_or(ctx.blocks),
                    defs: x.map(|xd| &xd.defs).unwrap_or(ctx.defs),
                    model: x.map(|xd| xd.model).unwrap_or(ctx.model),
                    xp: if x.is_some() { format!("{}|", block_name) } else { ctx.xp.clone() },
                    deep_shapes: ctx.deep_shapes,
                };
                self.walk_inserts(xdata, content, &sub);
                c += 1.0;
            }
            r += 1.0;
        }
    }

    fn walk_inserts(&mut self, xdata: &HashMap<String, XData<'_>>, entities: &[Value], ctx: &Ctx<'_, '_>) {
        for e in entities {
            if self.refs.len() as f64 >= self.caps.refs {
                self.truncated = true;
                return;
            }
            if !truthy(Some(e)) || truthy(get(Some(e), "invisible")) {
                continue;
            }
            let ty = get(Some(e), "type").and_then(Value::as_str).unwrap_or("");
            if ty == "INSERT" || ty == "MINSERT" {
                let src = layer_str(Some(e));
                let layer = self.layer_name(&src, ctx);
                self.insert(xdata, e, ctx, layer);
            } else if ty == "TEXT" || ty == "MTEXT" {
                let t = read_text(e);
                if t.is_empty() {
                    continue;
                }
                let Some((tx, ty2)) = is_pt(get(Some(e), "insert")) else { continue };
                let m = ocs(&ctx.m, get(Some(e), "extrusion"));
                let (px, py) = at(&m, tx, ty2);
                let src = layer_str(Some(e));
                let layer = self.layer_name(&src, ctx);
                let hidden = self.hidden_layer(&layer);
                let mut o = Map::new();
                o.insert("id".into(), ff(self.seq as f64));
                self.seq += 1;
                o.insert("kind".into(), Value::String("text".into()));
                o.insert("type".into(), get(Some(e), "type").cloned().unwrap_or(Value::Null));
                o.insert("layer".into(), Value::String(layer));
                o.insert("x".into(), ff(px));
                o.insert("y".into(), ff(py));
                o.insert("space".into(), Value::String(ctx.space.clone()));
                o.insert("depth".into(), ff(ctx.depth as f64));
                o.insert("via".into(), Value::Array(ctx.via.iter().map(|s| Value::String(s.clone())).collect()));
                o.insert("hidden".into(), Value::Bool(hidden));
                o.insert(
                    "handle".into(),
                    get(Some(e), "handle").filter(|h| truthy(Some(h))).cloned().unwrap_or_else(|| Value::String(String::new())),
                );
                o.insert("text".into(), Value::String(t));
                self.refs.push(Value::Object(o));
            }
        }
    }
}

/// FX.1124: the words that head a legend. Whole text only: "LEGEND", "KEY", "SYMBOL LEGEND", "SYMBOLS", "SYMBOL KEY".
fn legend_word(txt: &str) -> bool {
    let lc = txt.trim().to_lowercase();
    let lc = lc.strip_suffix(':').map(str::trim_end).unwrap_or(lc.as_str());
    let w: Vec<&str> = lc.split_whitespace().collect();
    let base_ok = |x: &str| matches!(x, "legend" | "key" | "symbol" | "symbols");
    let rest_ok = |rest: &[&str]| rest.is_empty() || (rest.len() == 1 && matches!(rest[0], "key" | "legend"));
    let Some(first) = w.first().copied() else { return false };
    let prefix = matches!(first, "symbol" | "symbols" | "drawing" | "map" | "plan");
    if prefix && w.len() >= 2 && base_ok(w[1]) && rest_ok(&w[2..]) {
        return true;
    }
    base_ok(first) && rest_ok(&w[1..])
}

/// The box of a closed rectangle polyline (every corner on the box), in the drawing's own space; None for any other
/// shape (`rectOf` in cadcount.js).
fn rect_of(e: &Value, m: &M6) -> Option<(f64, f64, f64, f64)> {
    let ty = get(Some(e), "type").and_then(Value::as_str).unwrap_or("");
    if ty != "LWPOLYLINE" && ty != "POLYLINE_2D" {
        return None;
    }
    let closed = if ty == "LWPOLYLINE" {
        truthy(get(Some(e), "closed"))
    } else {
        js_flag(get(Some(e), "flags"), 1) || truthy(get(Some(e), "closed"))
    };
    let vs: Vec<(f64, f64)> = arr(Some(e), "vertices").iter().filter_map(|v| is_pt(Some(v))).collect();
    if !closed || !(4..=5).contains(&vs.len()) {
        return None;
    }
    let ps: Vec<(f64, f64)> = vs.iter().map(|(x, y)| at(m, *x, *y)).collect();
    let xs: Vec<f64> = ps.iter().map(|q| q.0).collect();
    let ys: Vec<f64> = ps.iter().map(|q| q.1).collect();
    let (x0, x1) = xs.iter().copied().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    let (y0, y1) = ys.iter().copied().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    let tol = 1e-6 * 1f64.max(x1 - x0).max(y1 - y0);
    if !(x1 > x0 && y1 > y0) {
        return None;
    }
    let on_box = |q: &(f64, f64)| (q.0 - x0).abs() < tol || (q.0 - x1).abs() < tol;
    let on_box_y = |q: &(f64, f64)| (q.1 - y0).abs() < tol || (q.1 - y1).abs() < tol;
    if !ps.iter().all(|q| on_box(q) && on_box_y(q)) {
        return None;
    }
    Some((x0, y0, x1, y1))
}

fn rect_json(x0: f64, y0: f64, x1: f64, y1: f64, space: &str) -> Value {
    let mut o = Map::new();
    o.insert("x0".into(), ff(x0));
    o.insert("y0".into(), ff(y0));
    o.insert("x1".into(), ff(x1));
    o.insert("y1".into(), ff(y1));
    o.insert("space".into(), Value::String(space.to_string()));
    Value::Object(o)
}

const SHAPE_SKIP: [&str; 7] = ["INSERT", "MINSERT", "VIEWPORT", "ATTDEF", "ATTRIB", "SEQEND", "POINT_CLOUD"];

/// `indexDrawing(model, { xrefs, limits, override })`: walk the drawing once and index what can be counted.
pub fn index_drawing(model: &Value, opts: Option<&IndexOpts<'_>>) -> Index {
    let (xref_list, limits, override_opt) = match opts {
        Some(o) => (o.xrefs.as_slice(), o.limits, o.override_map),
        None => (&[][..], None, None),
    };
    let caps = caps_of(limits);
    let main_blocks = BlockSet::build(model);
    let main_defs = build_defs(model);
    // xref blocks (flag 4) and the loaded xref models
    let mut xdata: HashMap<String, XData<'_>> = HashMap::new();
    for (key, xm) in xref_list {
        xdata.insert(key.clone(), XData::build(xm));
    }
    let mut xref_layers: HashMap<String, HashMap<String, (bool, bool)>> = HashMap::new();
    for (k, xd) in &xdata {
        xref_layers.insert(k.clone(), xd.layers.clone());
    }
    // layers (model.tables.layers): name → { name, handle, on, frozen, off }
    let mut layers: Map<String, Value> = Map::new();
    for l in arr(get(Some(model), "tables"), "layers") {
        let Some(name) = get(Some(l), "name").and_then(Value::as_str) else { continue };
        let off = truthy(get(Some(l), "off"));
        let frozen = truthy(get(Some(l), "frozen"));
        let handle = match get(Some(l), "handle") {
            Some(v) if truthy(Some(v)) => jv::to_string(Some(v)),
            _ => String::new(),
        };
        layers.insert(name.to_string(), json!({ "name": name, "handle": handle, "on": !off, "frozen": frozen, "off": off }));
    }
    let override_map = match override_opt.and_then(Value::as_object) {
        Some(m) => m.clone(),
        None => Map::new(),
    };
    let mut xrefs_out = Vec::new();
    let xref_keys: HashSet<String> = xdata.keys().cloned().collect();
    for b in arr(Some(model), "blocks") {
        if js_flag(get(Some(b), "flags"), 4) {
            let name_val = get(Some(b), "name").cloned().unwrap_or(Value::Null);
            let bname = jv::to_string(get(Some(b), "name"));
            xrefs_out.push(json!({ "name": name_val, "loaded": xd_has_ci(&xref_keys, &bname) }));
        }
    }
    let mut w = Walker {
        refs: Vec::new(),
        skipped: Map::new(),
        truncated: false,
        unplaced: 0.0,
        unplaced_by: Map::new(),
        unknown: Map::new(),
        spaces: Vec::new(),
        xrefs_out,
        layers: layers.clone(),
        xref_layers,
        override_map,
        caps,
        seq: 0,
        legend_texts: Vec::new(),
        rects: Vec::new(),
    };
    if let Some(ms) = main_blocks.model_space {
        w.spaces.push(json!({ "key": "model", "name": "Model" }));
        let c = Ctx {
            m: IDENT,
            layer: None,
            depth: 0,
            via: Vec::new(),
            space: "model".to_string(),
            blocks: &main_blocks,
            defs: &main_defs,
            model,
            xp: String::new(),
            deep_shapes: false,
        };
        w.walk(&xdata, entities_of(Some(ms)), &c);
    }
    // layouts in tab order
    let mut layouts: Vec<&Value> = arr(Some(model), "layouts")
        .iter()
        .filter(|l| !jv::to_string_or_empty(get(Some(l), "name")).eq_ignore_ascii_case("model"))
        .collect();
    let tab = |l: &Value| -> f64 {
        match get(Some(l), "tabOrder") {
            Some(Value::Null) | None => 0.0,
            Some(v) => jv::to_number(Some(v)),
        }
    };
    layouts.sort_by(|a, b| {
        let d = tab(a) - tab(b);
        if d.is_nan() {
            core::cmp::Ordering::Equal
        } else if d < 0.0 {
            core::cmp::Ordering::Less
        } else if d > 0.0 {
            core::cmp::Ordering::Greater
        } else {
            core::cmp::Ordering::Equal
        }
    });
    for l in layouts {
        let lb = jv::to_string(get(Some(l), "block"));
        let Some(rec) = main_blocks.by_record.get(&lb).copied() else { continue };
        if main_blocks.model_space.is_some_and(|ms| core::ptr::eq(rec, ms)) {
            continue;
        }
        let handle = jv::to_string(get(Some(l), "handle"));
        let key = format!("layout:{handle}");
        let name_val = get(Some(l), "name").cloned().unwrap_or(Value::Null);
        w.spaces.push(json!({ "key": key, "name": name_val }));
        let c = Ctx {
            m: IDENT,
            layer: None,
            depth: 0,
            via: Vec::new(),
            space: key,
            blocks: &main_blocks,
            defs: &main_defs,
            model,
            xp: String::new(),
            deep_shapes: false,
        };
        w.walk(&xdata, entities_of(Some(rec)), &c);
    }
    // FX.1124: a legend is the smallest rectangle round the word LEGEND (or KEY, SYMBOL KEY ...); the block references
    // drawn inside it are samples of the symbols, not things in the building, and are left out of a count (`legend:
    // "include"` counts them)
    let mut legend: Vec<Value> = Vec::new();
    for (space, lx, ly) in &w.legend_texts {
        let mut best: Option<(f64, Value)> = None;
        for r in &w.rects {
            if get(Some(r), "space").and_then(Value::as_str) != Some(space.as_str()) {
                continue;
            }
            let x0 = get(Some(r), "x0").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let y0 = get(Some(r), "y0").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let x1 = get(Some(r), "x1").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let y1 = get(Some(r), "y1").and_then(Value::as_f64).unwrap_or(f64::NAN);
            if *lx >= x0 && *lx <= x1 && *ly >= y0 && *ly <= y1 {
                let area = (x1 - x0) * (y1 - y0);
                if best.as_ref().is_none_or(|(a, _)| area < *a) {
                    best = Some((area, r.clone()));
                }
            }
        }
        if let Some((_, b)) = best
            && !legend.iter().any(|x| jv::stringify(x) == jv::stringify(&b))
        {
            legend.push(b);
        }
    }
    if !legend.is_empty() {
        for r in &mut w.refs {
            if get(Some(r), "kind").and_then(Value::as_str) != Some("insert") {
                continue;
            }
            let space = get(Some(r), "space").and_then(Value::as_str).unwrap_or("");
            let x = get(Some(r), "x").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let y = get(Some(r), "y").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let inside = legend.iter().any(|g| {
                get(Some(g), "space").and_then(Value::as_str) == Some(space)
                    && x >= get(Some(g), "x0").and_then(Value::as_f64).unwrap_or(f64::NAN)
                    && x <= get(Some(g), "x1").and_then(Value::as_f64).unwrap_or(f64::NAN)
                    && y >= get(Some(g), "y0").and_then(Value::as_f64).unwrap_or(f64::NAN)
                    && y <= get(Some(g), "y1").and_then(Value::as_f64).unwrap_or(f64::NAN)
            });
            if inside && let Some(o) = r.as_object_mut() {
                o.insert("legend".into(), Value::Bool(true));
            }
        }
    }
    Index {
        legend,
        refs: w.refs,
        units: drawing_units(model),
        layers,
        skipped: w.skipped,
        truncated: w.truncated,
        unplaced: w.unplaced,
        unplaced_by: w.unplaced_by,
        unknown: w.unknown,
        spaces: w.spaces,
        xrefs: w.xrefs_out,
        override_map: w.override_map,
        xref_layers: w.xref_layers,
    }
}

fn xd_has_ci(keys: &HashSet<String>, name: &str) -> bool {
    keys.contains(&name.to_lowercase())
}

// ---- walkInside (shapes and texts inside block references, on demand)

/// The context a `walk_inside` visit gets: the accumulated matrix, the inherited layer, depth and space; `insert` is
/// the block reference for an attribute visit.
#[derive(Debug, Clone)]
pub struct WalkCtx {
    pub m: M6,
    pub layer: Option<String>,
    pub depth: usize,
    pub space: String,
    pub insert: Option<Value>,
}

struct ICtx {
    m: M6,
    layer: Option<String>,
    depth: usize,
    space: String,
}

struct InsideState {
    caps: Caps,
    n: f64,
    truncated: bool,
}

fn walk_inner<'a>(
    blocks: &BlockSet<'a>,
    st: &mut InsideState,
    entities: &'a [Value],
    ctx: &ICtx,
    visit: &mut dyn FnMut(&str, &Value, &WalkCtx),
) {
    for e in entities {
        if !truthy(Some(e)) || truthy(get(Some(e), "invisible")) {
            continue;
        }
        let ty = get(Some(e), "type").and_then(Value::as_str).unwrap_or("");
        if ty == "INSERT" || ty == "MINSERT" {
            let block_name = jv::to_string(get(Some(e), "block"));
            let Some(blk) = blocks.by_name.get(&block_name).copied() else { continue };
            if js_flag(get(Some(blk), "flags"), 4) || ctx.depth as f64 >= st.caps.depth || is_pt(get(Some(e), "insert")).is_none() {
                continue;
            }
            let Some((ix, iy)) = is_pt(get(Some(e), "insert")) else { continue };
            let m = insert_ocs(&ctx.m, e);
            let sx = positive_or(get(Some(e), "scale").and_then(|s| get(Some(s), "x")), 1.0);
            let sy = positive_or(get(Some(e), "scale").and_then(|s| get(Some(s), "y")), 1.0);
            let rot = num_or(get(Some(e), "rotation"), 0.0);
            let cols = num_or(get(Some(e), "cols"), 1.0).floor().max(1.0).min(st.caps.array);
            let rows = num_or(get(Some(e), "rows"), 1.0).floor().max(1.0).min(st.caps.array);
            if cols * rows > st.caps.array {
                // Spec gap: the JS would walk millions of cells (one per array copy) until the refs cap stops it;
                // stopping at the array cap keeps a hostile MINSERT inside a block from hanging.
                st.truncated = true;
                return;
            }
            let src = layer_str(Some(e));
            let layer =
                if src == "0" && ctx.layer.as_deref().is_some_and(|s| !s.is_empty()) { ctx.layer.clone().unwrap_or_default() } else { src };
            let bp = base_of_block(blk);
            let mut r = 0.0f64;
            while r < rows {
                let mut c = 0.0f64;
                while c < cols {
                    let cur = st.n;
                    st.n += 1.0;
                    if cur > st.caps.refs {
                        st.truncated = true;
                        return;
                    }
                    let dx = c * num_or(get(Some(e), "colSpacing"), 0.0);
                    let dy = r * num_or(get(Some(e), "rowSpacing"), 0.0);
                    // the JS builds translate · rotM · (scaleM · translate)
                    let local = {
                        let a = mul(&translate(ix, iy), &rot_m(rot));
                        let b = mul(&scale_m(sx, sy), &translate(-bp.0 + dx / sx, -bp.1 + dy / sy));
                        mul(&a, &b)
                    };
                    let sub = ICtx {
                        m: mul(&m, &local),
                        layer: Some(layer.clone()),
                        depth: ctx.depth.saturating_add(1),
                        space: ctx.space.clone(),
                    };
                    walk_inner(blocks, st, entities_of(Some(blk)), &sub, visit);
                    if st.truncated {
                        return;
                    }
                    for a in arr(Some(e), "attribs") {
                        if !js_flag(get(Some(a), "flags"), 1) {
                            let wctx = WalkCtx {
                                m: ocs(&ctx.m, get(Some(e), "extrusion")),
                                layer: Some(layer.clone()),
                                depth: ctx.depth.saturating_add(1),
                                space: ctx.space.clone(),
                                insert: Some(e.clone()),
                            };
                            visit("attrib", a, &wctx);
                        }
                    }
                    c += 1.0;
                }
                r += 1.0;
            }
        } else if ctx.depth > 0 && !SHAPE_SKIP.contains(&ty) {
            let wctx = WalkCtx { m: ctx.m, layer: ctx.layer.clone(), depth: ctx.depth, space: ctx.space.clone(), insert: None };
            visit("shape", e, &wctx);
        }
    }
}

/// Shapes (and the text/attributes) inside blocks, on demand: every non-INSERT entity of every block reference, at the
/// place it is drawn. `visit(kind, e, info)` with kind 'shape' or 'attrib'. Sets `ix.truncated` at the refs cap.
pub fn walk_inside(model: &Value, ix: &mut Index, visit: &mut dyn FnMut(&str, &Value, &WalkCtx), limits: Option<&Value>) {
    let caps = caps_of(limits);
    let blocks = BlockSet::build(model);
    let mut st = InsideState { caps, n: 0.0, truncated: false };
    if let Some(ms) = blocks.model_space {
        let ctx = ICtx { m: IDENT, layer: None, depth: 0, space: "model".to_string() };
        walk_inner(&blocks, &mut st, entities_of(Some(ms)), &ctx, visit);
    }
    let layouts: Vec<&Value> = arr(Some(model), "layouts").iter().collect();
    for l in layouts {
        let lb = jv::to_string(get(Some(l), "block"));
        let Some(rec) = blocks.by_record.get(&lb).copied() else { continue };
        if blocks.model_space.is_some_and(|ms| core::ptr::eq(rec, ms))
            || jv::to_string_or_empty(get(Some(l), "name")).eq_ignore_ascii_case("model")
        {
            continue;
        }
        let space = format!("layout:{}", jv::to_string(get(Some(l), "handle")));
        let ctx = ICtx { m: IDENT, layer: None, depth: 0, space };
        walk_inner(&blocks, &mut st, entities_of(Some(rec)), &ctx, visit);
    }
    if st.truncated {
        ix.truncated = true;
    }
}

// ---- counting

fn hidden_in_parts(
    name: &str,
    layers: &Map<String, Value>,
    xref_layers: &HashMap<String, HashMap<String, (bool, bool)>>,
    override_map: &Map<String, Value>,
) -> bool {
    if let Some(v) = override_map.get(name) {
        return !truthy(Some(v));
    }
    if let Some(l) = layers.get(name) {
        return truthy(l.get("off")) || truthy(l.get("frozen"));
    }
    if let Some(i) = name.find('|') {
        if i > 0 {
            let key = name.get(..i).unwrap_or("").to_lowercase();
            let lname = name.get(i + 1..).unwrap_or("");
            if let Some(x) = xref_layers.get(&key) {
                if let Some((off, frozen)) = x.get(lname) {
                    return *off || *frozen;
                }
            }
        }
    }
    false
}

fn layer_ok(r: &Value, layers: Option<&[Value]>) -> bool {
    let Some(ls) = layers else { return true };
    if ls.is_empty() {
        return true;
    }
    let rl = get(Some(r), "layer");
    if let Some(v) = rl {
        if ls.iter().any(|l| l == v) {
            return true;
        }
    }
    let f = fold(rl);
    ls.iter().any(|l| l.as_str() == Some(f.as_str()))
}

fn hidden_ok(ix: &Index, r: &Value, query: &Value) -> bool {
    if get(Some(query), "hidden").and_then(Value::as_str) == Some("include") {
        return true;
    }
    let layer = get(Some(r), "layer").and_then(Value::as_str).unwrap_or("");
    !ix.is_hidden(layer)
}

/// FX.1124: a symbol drawn inside the drawing's legend box is a sample, not an object of the drawing; `legend:
/// "include"` counts it.
fn legend_ok(r: &Value, query: &Value) -> bool {
    get(Some(query), "legend").and_then(Value::as_str) == Some("include") || !truthy(get(Some(r), "legend"))
}

/// Pick the refs the query is about, counting the ones left out for being on hidden layers or in the legend box.
fn select(ix: &Index, refs: &[Value], query: &Value, layers: Option<&[Value]>, test: &dyn Fn(&Value) -> bool) -> (Vec<Value>, f64, f64) {
    let mut found = Vec::new();
    let mut hidden_skipped = 0.0f64;
    let mut legend_skipped = 0.0f64;
    for r in refs {
        if !test(r) {
            continue;
        }
        if !layer_ok(r, layers) {
            continue;
        }
        if !hidden_ok(ix, r, query) {
            hidden_skipped += 1.0;
            continue;
        }
        if !legend_ok(r, query) {
            legend_skipped += 1.0;
            continue;
        }
        found.push(r.clone());
    }
    (found, hidden_skipped, legend_skipped)
}

fn tally_sorted(map: &Map<String, Value>) -> Vec<Value> {
    let mut v: Vec<(String, f64)> = map.iter().map(|(k, c)| (k.clone(), c.as_f64().unwrap_or(0.0))).collect();
    v.sort_by(|a, b| match b.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal) {
        core::cmp::Ordering::Equal => collate_plain(&a.0, &b.0),
        o => o,
    });
    v.into_iter().map(|(k, c)| json!([k, ff(c)])).collect()
}

/// Count block references. query: `{ names, variant, nested, layers, hidden }`.
pub fn count_blocks(ix: &Index, refs: &[Value], query: &Value) -> Value {
    let mut names: HashSet<String> = HashSet::new();
    let names_src: Vec<&Value> = match get(Some(query), "names") {
        Some(v) if truthy(Some(v)) => v.as_array().map(|a| a.iter().collect()).unwrap_or_default(),
        _ => match get(Some(query), "name") {
            Some(v) if truthy(Some(v)) => vec![v],
            _ => Vec::new(),
        },
    };
    for v in names_src {
        names.insert(fold(Some(v)));
    }
    let nested = get(Some(query), "nested").filter(|v| truthy(Some(v))).cloned().unwrap_or_else(|| Value::String("all".into()));
    let layers: Option<&[Value]> =
        if truthy(get(Some(query), "layers")) { get(Some(query), "layers").and_then(Value::as_array).map(Vec::as_slice) } else { None };
    let variant = get(Some(query), "variant");
    let variant_given = variant.is_some_and(|v| !v.is_null());
    let test = |r: &Value| -> bool {
        if get(Some(r), "kind").and_then(Value::as_str) != Some("insert") {
            return false;
        }
        let key = get(Some(r), "key").and_then(Value::as_str).unwrap_or("");
        if !names.contains(key) {
            return false;
        }
        let depth = get(Some(r), "depth").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let nested_ok = if nested.as_str() == Some("all") {
            true
        } else if nested.as_str() == Some("top") {
            depth == 0.0
        } else {
            depth > 0.0
        };
        if !nested_ok {
            return false;
        }
        if variant_given {
            if !truthy(get(Some(r), "dynamic")) {
                return false;
            }
            let rv = match get(Some(r), "variant") {
                None | Some(Value::Null) => Value::String(String::new()),
                Some(v) => v.clone(),
            };
            if variant != Some(&rv) {
                return false;
            }
        }
        true
    };
    let (found, hidden_skipped, legend_skipped) = select(ix, refs, query, layers, &test);
    let mut by_variant: Map<String, Value> = Map::new();
    let mut by_layer: Map<String, Value> = Map::new();
    for r in &found {
        if truthy(get(Some(r), "dynamic")) {
            let vk = match get(Some(r), "variant") {
                None | Some(Value::Null) => String::new(),
                Some(v) => jv::to_string(Some(v)),
            };
            bump(&mut by_variant, &vk, 1.0);
        }
        bump(&mut by_layer, &jv::to_string(get(Some(r), "layer")), 1.0);
    }
    json!({
        "total": ff(found.len() as f64),
        "found": found,
        "byVariant": tally_sorted(&by_variant),
        "byLayer": tally_sorted(&by_layer),
        "hiddenSkipped": ff(hidden_skipped),
        "legendSkipped": ff(legend_skipped),
    })
}

/// Count shapes by layer + entity type. query: `{ layer, type, inside: { model }, hidden }`.
pub fn count_shapes(ix: &mut Index, refs: &[Value], query: &Value) -> Value {
    count_shapes_with(ix, refs, query, None)
}

/// `countShapes` with the optional `inside.accept(ref)` callback (the sheet's visible shapes).
pub fn count_shapes_with(ix: &mut Index, refs: &[Value], query: &Value, accept: Option<&dyn Fn(&Value) -> bool>) -> Value {
    let lay = match get(Some(query), "layer") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.is_empty() => None,
        Some(v) => Some(fold(Some(v))),
    };
    let typ = if truthy(get(Some(query), "type")) { Some(jv::to_string(get(Some(query), "type")).to_uppercase()) } else { None };
    let test = |r: &Value| -> bool {
        if get(Some(r), "kind").and_then(Value::as_str) != Some("shape") {
            return false;
        }
        if let Some(l) = &lay {
            if &fold(get(Some(r), "layer")) != l {
                return false;
            }
        }
        if let Some(t) = &typ {
            if get(Some(r), "type").and_then(Value::as_str) != Some(t.as_str()) {
                return false;
            }
        }
        true
    };
    let (mut found, mut hidden_skipped, _) = select(ix, refs, query, None, &test);
    let inside_model = get(Some(query), "inside").and_then(|i| get(Some(i), "model")).filter(|m| truthy(Some(m))).cloned();
    if let Some(model) = inside_model {
        let layers = ix.layers.clone();
        let xref_layers = ix.xref_layers.clone();
        let override_map = ix.override_map.clone();
        let mut seen: Vec<Value> = Vec::new();
        let mut visitor = |kind: &str, e: &Value, ctx: &WalkCtx| {
            if kind != "shape" {
                return;
            }
            let Some((p0x, p0y)) = shape_point_xy(e) else { return };
            let m = ocs(&ctx.m, get(Some(e), "extrusion"));
            let (px, py) = at(&m, p0x, p0y);
            let src = layer_str(Some(e));
            let layer =
                if src == "0" && ctx.layer.as_deref().is_some_and(|s| !s.is_empty()) { ctx.layer.clone().unwrap_or_default() } else { src };
            let hidden = hidden_in_parts(&layer, &layers, &xref_layers, &override_map);
            let handle: Value = get(Some(e), "handle").filter(|h| truthy(Some(h))).cloned().unwrap_or_else(|| Value::String(String::new()));
            let mut o = Map::new();
            o.insert("id".into(), json!(-1));
            o.insert("kind".into(), Value::String("shape".into()));
            o.insert("type".into(), Value::String(type_name(e)));
            o.insert("layer".into(), Value::String(layer));
            o.insert("x".into(), ff(px));
            o.insert("y".into(), ff(py));
            o.insert("space".into(), Value::String(ctx.space.clone()));
            o.insert("depth".into(), ff(ctx.depth as f64));
            o.insert("via".into(), Value::Array(Vec::new()));
            o.insert("hidden".into(), Value::Bool(hidden));
            o.insert("handle".into(), handle);
            let r = Value::Object(o);
            if !test(&r) || accept.is_some_and(|f| !f(&r)) {
                return;
            }
            seen.push(r);
        };
        walk_inside(&model, ix, &mut visitor, None);
        for r in seen {
            let layer = get(Some(&r), "layer").and_then(Value::as_str).unwrap_or("");
            if !hidden_ok(ix, &r, query) {
                let _ = layer;
                hidden_skipped += 1.0;
            } else {
                found.push(r);
            }
        }
    }
    json!({ "total": ff(found.len() as f64), "found": found, "hiddenSkipped": ff(hidden_skipped) })
}

fn word_match(s: &str, want: &str) -> bool {
    if want.is_empty() {
        return false;
    }
    let mut start = 0usize;
    while let Some(pos) = s.get(start..).and_then(|rest| rest.find(want)) {
        let idx = start + pos;
        let prev_ok = s.get(..idx).and_then(|pre| pre.chars().next_back()).is_none_or(|c| !c.is_alphanumeric());
        let end = idx + want.len();
        let next_ok = s.get(end..).and_then(|post| post.chars().next()).is_none_or(|c| !c.is_alphanumeric());
        if prev_ok && next_ok {
            return true;
        }
        let step = s.get(idx..).and_then(|r| r.chars().next()).map(char::len_utf8).unwrap_or(1);
        start = idx + step;
    }
    false
}

fn text_matches(s0: &str, want: &str, cs: bool, mode: &str) -> bool {
    let s = if cs { s0.to_string() } else { s0.to_lowercase() };
    match mode {
        "contains" => s.contains(want),
        "word" => word_match(&s, want),
        _ => s == want,
    }
}

fn take_text(ix: &Index, r: &Value, text: &str, layers: Option<&[Value]>, query: &Value, out: &mut Vec<Value>, hidden_skipped: &mut f64) {
    if !layer_ok(r, layers) {
        return;
    }
    if !hidden_ok(ix, r, query) {
        *hidden_skipped += 1.0;
        return;
    }
    let Some(mut o) = r.as_object().cloned() else { return };
    o.insert("text".into(), Value::String(text.to_string()));
    out.push(Value::Object(o));
}

/// Count texts. query: `{ text, mode, caseSensitive, attribute, layers, hidden }`.
pub fn count_texts(ix: &Index, refs: &[Value], query: &Value) -> Value {
    let want0 = text_of(get(Some(query), "text"));
    if want0.is_empty() {
        return json!({ "total": 0, "found": [], "hiddenSkipped": 0 });
    }
    let cs = truthy(get(Some(query), "caseSensitive"));
    let mode = get(Some(query), "mode").filter(|v| truthy(Some(v))).and_then(Value::as_str).unwrap_or("exact").to_string();
    let want = if cs { want0 } else { want0.to_lowercase() };
    let tag = get(Some(query), "attribute").filter(|v| truthy(Some(v))).map(|v| jv::to_string(Some(v)).to_uppercase());
    let layers: Option<&[Value]> =
        if truthy(get(Some(query), "layers")) { get(Some(query), "layers").and_then(Value::as_array).map(Vec::as_slice) } else { None };
    let mut out: Vec<Value> = Vec::new();
    let mut hidden_skipped = 0.0f64;
    for r in refs {
        let kind = get(Some(r), "kind").and_then(Value::as_str).unwrap_or("");
        if kind == "text" && tag.is_none() {
            let t = get(Some(r), "text").and_then(Value::as_str).unwrap_or("");
            if text_matches(t, &want, cs, &mode) {
                take_text(ix, r, t, layers, query, &mut out, &mut hidden_skipped);
            }
        } else if kind == "insert" {
            if let Some(att) = get(Some(r), "attribs").and_then(Value::as_object) {
                for (k, v) in att {
                    if (tag.is_none() || tag.as_deref() == Some(k.as_str())) && truthy(Some(v)) {
                        let vs = jv::to_string(Some(v));
                        if text_matches(&vs, &want, cs, &mode) {
                            take_text(ix, r, &vs, layers, query, &mut out, &mut hidden_skipped);
                        }
                    }
                }
            }
        }
    }
    json!({ "total": ff(out.len() as f64), "found": out, "hiddenSkipped": ff(hidden_skipped) })
}

// ---- what a person can pick

struct BlockAgg {
    name: Value,
    key: Value,
    count: f64,
    top: f64,
    nested: f64,
    dynamic: bool,
    variants: Map<String, Value>,
    layers: Map<String, Value>,
    anon: Value,
}

fn desc_key(o: &Map<String, Value>) -> String {
    for k in ["name", "text", "layer"] {
        if let Some(v) = o.get(k) {
            if !v.is_null() {
                return jv::to_string(Some(v));
            }
        }
    }
    jv::to_string(None)
}

fn sort_desc_numeric(rows: &mut Vec<Map<String, Value>>) {
    rows.sort_by(|a, b| {
        let ac = a.get("count").and_then(Value::as_f64).unwrap_or(0.0);
        let bc = b.get("count").and_then(Value::as_f64).unwrap_or(0.0);
        match bc.partial_cmp(&ac).unwrap_or(core::cmp::Ordering::Equal) {
            core::cmp::Ordering::Equal => collate(&desc_key(a), &desc_key(b)),
            o => o,
        }
    });
}

/// Blocks, layer × type and texts in `refs`, most numerous first.
pub fn catalog(ix: &Index, refs: &[Value]) -> Value {
    let mut blocks: Vec<BlockAgg> = Vec::new();
    let mut block_idx: HashMap<String, usize> = HashMap::new();
    let mut shapes: Map<String, Value> = Map::new();
    let mut layers: Map<String, Value> = Map::new();
    let mut texts: Map<String, Value> = Map::new();
    let mut attrs: Map<String, Value> = Map::new();
    for r in refs {
        let kind = get(Some(r), "kind").and_then(Value::as_str).unwrap_or("");
        if kind == "insert" {
            // FX.1124: a symbol drawn in the legend is a sample, not an object of the drawing
            if truthy(get(Some(r), "legend")) {
                continue;
            }
            let key_s = jv::to_string(get(Some(r), "key"));
            let i = match block_idx.get(&key_s) {
                Some(&i) => i,
                None => {
                    blocks.push(BlockAgg {
                        name: get(Some(r), "name").cloned().unwrap_or(Value::Null),
                        key: get(Some(r), "key").cloned().unwrap_or(Value::Null),
                        count: 0.0,
                        top: 0.0,
                        nested: 0.0,
                        dynamic: false,
                        variants: Map::new(),
                        layers: Map::new(),
                        anon: get(Some(r), "anon").filter(|v| truthy(Some(v))).cloned().unwrap_or_else(|| Value::String(String::new())),
                    });
                    block_idx.insert(key_s.clone(), blocks.len() - 1);
                    blocks.len() - 1
                }
            };
            if let Some(b) = blocks.get_mut(i) {
                b.count += 1.0;
                if get(Some(r), "depth").and_then(Value::as_f64) == Some(0.0) {
                    b.top += 1.0;
                } else {
                    b.nested += 1.0;
                }
                if truthy(get(Some(r), "dynamic")) {
                    b.dynamic = true;
                    let vk = match get(Some(r), "variant") {
                        None | Some(Value::Null) => String::new(),
                        Some(v) => jv::to_string(Some(v)),
                    };
                    bump(&mut b.variants, &vk, 1.0);
                }
                bump(&mut b.layers, &jv::to_string(get(Some(r), "layer")), 1.0);
                if let Some(att) = get(Some(r), "attribs").and_then(Value::as_object) {
                    for (tag, v) in att {
                        if truthy(Some(v)) {
                            let val = jv::to_string(Some(v));
                            let k = format!("{tag}\0{val}");
                            bump(&mut attrs, &k, 1.0);
                        }
                    }
                }
            }
        } else if kind == "shape" {
            let k = format!("{}\0{}", jv::to_string(get(Some(r), "layer")), jv::to_string(get(Some(r), "type")));
            bump(&mut shapes, &k, 1.0);
        } else if kind == "text" {
            let k = jv::to_string(get(Some(r), "text"));
            bump(&mut texts, &k, 1.0);
        }
        bump(&mut layers, &jv::to_string(get(Some(r), "layer")), 1.0);
    }
    // blocks
    let mut block_out: Vec<Map<String, Value>> = Vec::new();
    for b in &blocks {
        let mut vs: Vec<(String, f64)> = b.variants.iter().map(|(k, c)| (k.clone(), c.as_f64().unwrap_or(0.0))).collect();
        vs.sort_by(|a, c| match c.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal) {
            core::cmp::Ordering::Equal => collate_plain(&a.0, &c.0),
            o => o,
        });
        let variants: Vec<Value> = vs.into_iter().map(|(state, count)| json!({ "state": state, "count": ff(count) })).collect();
        let mut ls: Vec<(String, f64)> = b.layers.iter().map(|(k, c)| (k.clone(), c.as_f64().unwrap_or(0.0))).collect();
        ls.sort_by(|a, c| match c.1.partial_cmp(&a.1).unwrap_or(core::cmp::Ordering::Equal) {
            core::cmp::Ordering::Equal => collate(&a.0, &c.0),
            o => o,
        });
        let blayers: Vec<Value> = ls.into_iter().map(|(name, count)| json!({ "name": name, "count": ff(count) })).collect();
        let mut o = Map::new();
        o.insert("name".into(), b.name.clone());
        o.insert("key".into(), b.key.clone());
        o.insert("count".into(), ff(b.count));
        o.insert("top".into(), ff(b.top));
        o.insert("nested".into(), ff(b.nested));
        o.insert("dynamic".into(), Value::Bool(b.dynamic));
        o.insert("variants".into(), Value::Array(variants));
        o.insert("layers".into(), Value::Array(blayers));
        o.insert("anon".into(), b.anon.clone());
        block_out.push(o);
    }
    sort_desc_numeric(&mut block_out);
    // shapes
    let mut shape_out: Vec<Map<String, Value>> = Vec::new();
    for (k, c) in &shapes {
        let mut parts = k.split('\0');
        let layer = parts.next().unwrap_or("");
        let ty = parts.next().unwrap_or("");
        let mut o = Map::new();
        o.insert("layer".into(), Value::String(layer.to_string()));
        o.insert("type".into(), Value::String(ty.to_string()));
        o.insert("count".into(), ff(c.as_f64().unwrap_or(0.0)));
        shape_out.push(o);
    }
    sort_desc_numeric(&mut shape_out);
    // layers
    let mut layer_out: Vec<Map<String, Value>> = Vec::new();
    for (name, c) in &layers {
        let lo = ix.layer_of(name);
        let mut o = Map::new();
        o.insert("name".into(), lo.get("name").cloned().unwrap_or(Value::String(name.clone())));
        o.insert("count".into(), ff(c.as_f64().unwrap_or(0.0)));
        for k in ["handle", "on", "frozen", "off"] {
            o.insert(k.into(), lo.get(k).cloned().unwrap_or(Value::Null));
        }
        o.insert("hidden".into(), Value::Bool(ix.is_hidden(name)));
        layer_out.push(o);
    }
    sort_desc_numeric(&mut layer_out);
    // texts
    let mut text_out: Vec<Map<String, Value>> = Vec::new();
    for (text, c) in &texts {
        let mut o = Map::new();
        o.insert("text".into(), Value::String(text.clone()));
        o.insert("count".into(), ff(c.as_f64().unwrap_or(0.0)));
        text_out.push(o);
    }
    sort_desc_numeric(&mut text_out);
    // attributes
    let mut attr_out: Vec<Map<String, Value>> = Vec::new();
    for (k, c) in &attrs {
        let mut parts = k.split('\0');
        let tag = parts.next().unwrap_or("");
        let value = parts.next().unwrap_or("");
        let mut o = Map::new();
        o.insert("tag".into(), Value::String(tag.to_string()));
        o.insert("value".into(), Value::String(value.to_string()));
        o.insert("count".into(), ff(c.as_f64().unwrap_or(0.0)));
        attr_out.push(o);
    }
    attr_out.sort_by(|a, b| {
        let ac = a.get("count").and_then(Value::as_f64).unwrap_or(0.0);
        let bc = b.get("count").and_then(Value::as_f64).unwrap_or(0.0);
        match bc.partial_cmp(&ac).unwrap_or(core::cmp::Ordering::Equal) {
            core::cmp::Ordering::Equal => {
                let at = a.get("tag").and_then(Value::as_str).unwrap_or("");
                let bt = b.get("tag").and_then(Value::as_str).unwrap_or("");
                match collate_plain(at, bt) {
                    core::cmp::Ordering::Equal => {
                        let av = a.get("value").and_then(Value::as_str).unwrap_or("");
                        let bv = b.get("value").and_then(Value::as_str).unwrap_or("");
                        collate(av, bv)
                    }
                    o => o,
                }
            }
            o => o,
        }
    });
    json!({
        "blocks": Value::Array(block_out.into_iter().map(Value::Object).collect()),
        "shapes": Value::Array(shape_out.into_iter().map(Value::Object).collect()),
        "layers": Value::Array(layer_out.into_iter().map(Value::Object).collect()),
        "texts": Value::Array(text_out.into_iter().map(Value::Object).collect()),
        "attributes": Value::Array(attr_out.into_iter().map(Value::Object).collect()),
    })
}

/// Layers that are off or frozen, with how many indexed objects sit on them.
pub fn hidden_layers(ix: &Index, refs: Option<&[Value]>) -> Vec<Value> {
    let list = refs.unwrap_or(&ix.refs);
    let mut n: Map<String, Value> = Map::new();
    for r in list {
        let name = jv::to_string(get(Some(r), "layer"));
        if ix.is_hidden(&name) {
            bump(&mut n, &name, 1.0);
        }
    }
    let mut out: Vec<(Map<String, Value>, String, f64)> = Vec::new();
    for (name, c) in &n {
        let lo = ix.layer_of(name);
        let mut o = Map::new();
        o.insert("name".into(), lo.get("name").cloned().unwrap_or(Value::String(name.clone())));
        o.insert("count".into(), ff(c.as_f64().unwrap_or(0.0)));
        for k in ["handle", "on", "frozen", "off"] {
            o.insert(k.into(), lo.get(k).cloned().unwrap_or(Value::Null));
        }
        o.insert("hidden".into(), Value::Bool(true));
        out.push((o, name.clone(), c.as_f64().unwrap_or(0.0)));
    }
    out.sort_by(|a, b| match b.2.partial_cmp(&a.2).unwrap_or(core::cmp::Ordering::Equal) {
        core::cmp::Ordering::Equal => collate_plain(&a.1, &b.1),
        o => o,
    });
    out.into_iter().map(|(o, _, _)| Value::Object(o)).collect()
}

/// The nearest block reference (or shape) to a point within `tol` drawing units, for "pick one on the sheet".
pub fn nearest_ref(refs: &[Value], x: f64, y: f64, tol: f64, kinds: Option<&[&str]>) -> Value {
    let kinds = kinds.unwrap_or(&["insert"]);
    let mut best: Option<&Value> = None;
    let mut bd = tol * tol;
    for r in refs {
        let kind = get(Some(r), "kind").and_then(Value::as_str).unwrap_or("");
        if !kinds.contains(&kind) {
            continue;
        }
        let rx = jv::num(get(Some(r), "x")).unwrap_or(f64::NAN);
        let ry = jv::num(get(Some(r), "y")).unwrap_or(f64::NAN);
        let d = (rx - x) * (rx - x) + (ry - y) * (ry - y);
        if d <= bd {
            bd = d;
            best = Some(r);
        }
    }
    best.cloned().unwrap_or(Value::Null)
}

/// `to_fixed` re-exported for callers that format a drawing coordinate as `x.toFixed(3)`.
pub fn fixed3(x: f64) -> String {
    to_fixed(x, 3)
}
