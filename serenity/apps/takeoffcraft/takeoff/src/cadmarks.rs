//! `cadmarks.js` — from objects counted in a drawing (`cadcount.js`) to the count marks the takeoff takes
//! (TakeoffCraft 0.7 TD.3). DOM-free.
//!
//!   plan_marks({ set, sheetIndex, scope, found, existing, tol, key }) → { list, already, stacked, unplaced }
//!
//! scope 'sheet'   the objects are the ones sheet `sheetIndex` shows; each mark sits at the point the sheet shows it at
//! scope 'drawing' every object once: a model-space object's mark goes on the Model sheet, a paper-space object's on its own
//!                 layout
//! `list` = [{ sheet: '<hash>:<index>', pts: [[x, y]] }] in page user space, ready for model.addCounted.
//! `existing` = the item's marks already on those sheets ([{ sheet, pts }]): each one stands for one counted object
//! (matched once, by place), so counting again adds only what is new — and two objects drawn on top of each other are two
//! objects, never merged. `stacked` is how many objects sit exactly on another of the same block (a drafting slip worth
//! a look), reported, not hidden.
//!
//! The plain JSON `set` shape is the one cadgeom.rs documents; `place_ref` reads the sheet's viewport fields exactly as
//! cadset.js's `placeRef` does (it is also the CAD set's placement helper for the later `cadset.rs`).

#![allow(clippy::arithmetic_side_effects)]

use crate::jsmath::{cos, sin};
use crate::jv;
use cc_m3d::js::to_fixed;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

fn get<'a>(v: Option<&'a Value>, k: &str) -> Option<&'a Value> {
    v.and_then(Value::as_object).and_then(|o| o.get(k))
}
fn arr<'a>(v: Option<&'a Value>, k: &str) -> &'a [Value] {
    get(v, k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}
fn num(v: Option<&Value>) -> f64 {
    jv::num(v).unwrap_or(f64::NAN)
}
fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}
fn mat6(v: Option<&Value>) -> [f64; 6] {
    let a = v.and_then(Value::as_array);
    let at = |i: usize| a.and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(f64::NAN);
    [at(0), at(1), at(2), at(3), at(4), at(5)]
}

/// A viewport's model → paper transform: about the view centre, scaled to the viewport, twisted, moved to its centre
/// (as dwg-view.js). `vpMatrix(vp)`.
pub fn vp_matrix(v: &Value) -> [f64; 6] {
    let h = num(get(Some(v), "h"));
    let view_height = num(get(Some(v), "viewHeight"));
    let k = h / view_height;
    let twist = if truthy(get(Some(v), "twist")) { jv::to_number(get(Some(v), "twist")) } else { 0.0 };
    let c = cos(twist);
    let sn = sin(twist);
    let cx = num(get(Some(v), "cx"));
    let cy = num(get(Some(v), "cy"));
    let vx = num(get(Some(v), "vx"));
    let vy = num(get(Some(v), "vy"));
    [k * c, k * sn, -k * sn, k * c, cx - k * (c * vx - sn * vy), cy - k * (sn * vx + c * vy)]
}

/// Where a drawing object (in its own space) sits on a sheet, as a page point; Hidden when a viewport freezes its layer
/// (`{ hidden: true }`), None when the sheet does not show it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Point { x: f64, y: f64 },
    Hidden,
    None,
}

/// `placeRef(sheet, ref, ix)`: the page point of one object on a sheet, or hidden / not shown.
/// `layer_handles`: layer name → handle (the `ix.layers` lookup placeRef makes).
pub fn place_ref(sheet: &Value, r: &Value, layer_handles: &HashMap<String, String>) -> Place {
    let m = mat6(get(Some(sheet), "toPage"));
    let rx = num(get(Some(r), "x"));
    let ry = num(get(Some(r), "y"));
    let kind = get(Some(sheet), "kind").and_then(Value::as_str).unwrap_or("");
    let space = get(Some(r), "space");
    let is_model = space.and_then(Value::as_str) == Some("model");
    if kind == "model" {
        return if is_model { Place::Point { x: m[0] * rx + m[4], y: m[3] * ry + m[5] } } else { Place::None };
    }
    if let (Some(sk), Some(sp)) = (get(Some(sheet), "key"), space) {
        if sk == sp {
            return Place::Point { x: m[0] * rx + m[4], y: m[3] * ry + m[5] };
        }
    }
    if !is_model {
        return Place::None;
    }
    let handle = get(Some(r), "layer").and_then(Value::as_str).and_then(|l| layer_handles.get(l));
    for v in arr(Some(sheet), "viewports") {
        let vm = vp_matrix(v);
        let px = vm[0] * rx + vm[2] * ry + vm[4];
        let py = vm[1] * rx + vm[3] * ry + vm[5];
        let rect = get(Some(v), "rect");
        let x0 = num(get(rect, "x0"));
        let x1 = num(get(rect, "x1"));
        let y0 = num(get(rect, "y0"));
        let y1 = num(get(rect, "y1"));
        if px < x0 || px > x1 || py < y0 || py > y1 {
            continue;
        }
        if let Some(h) = handle {
            if !h.is_empty() && arr(Some(v), "frozen").iter().any(|f| jv::to_string(Some(f)) == *h) {
                return Place::Hidden;
            }
        }
        return Place::Point { x: m[0] * px + m[4], y: m[3] * py + m[5] };
    }
    Place::None
}

/// Layer name → handle from the model's layer table (what `ix.layers.get(name)?.handle` gives).
fn layer_handles_of(set: &Value) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let model = get(Some(set), "cad").and_then(|c| get(Some(c), "model"));
    for l in arr(model.and_then(|m| get(Some(m), "tables")), "layers") {
        if let Some(name) = get(Some(l), "name").and_then(Value::as_str) {
            let h = match get(Some(l), "handle") {
                Some(v) if truthy(Some(v)) => jv::to_string(Some(v)),
                _ => String::new(),
            };
            out.insert(name.to_string(), h);
        }
    }
    out
}

/// `planMarks({ set, sheetIndex, scope, found, existing, tol, key })`.
pub fn plan_marks(set: &Value, sheet_index: usize, scope: &str, found: &[Value], existing: &[Value], tol: f64) -> Value {
    let hash = jv::to_string(get(Some(set), "hash"));
    plan_marks_with_key(set, sheet_index, scope, found, existing, tol, &|i| format!("{hash}:{}", jv::to_string(Some(i))))
}

/// `planMarks` with an explicit `key(index)` callback (the JS `key` option; default `<hash>:<index>`).
pub fn plan_marks_with_key(
    set: &Value,
    sheet_index: usize,
    scope: &str,
    found: &[Value],
    existing: &[Value],
    tol: f64,
    key: &dyn Fn(&Value) -> String,
) -> Value {
    let cad = get(Some(set), "cad").cloned().unwrap_or(Value::Null);
    let sheets = arr(Some(&cad), "sheets");
    let handles = layer_handles_of(set);
    let here = sheets.get(sheet_index);
    let mut sheet_of: HashMap<String, &Value> = HashMap::new();
    for s in sheets {
        if let Some(k) = get(Some(s), "key").and_then(Value::as_str) {
            sheet_of.insert(k.to_string(), s);
        }
    }
    // existing marks by sheet, each used once
    struct Mark {
        x: f64,
        y: f64,
        used: bool,
    }
    let mut left: HashMap<String, Vec<Mark>> = HashMap::new();
    for m in existing {
        let p = m.get("pts").and_then(Value::as_array).and_then(|a| a.first());
        let Some(p) = p else { continue };
        let (x, y) = match p {
            Value::Array(a) => (num(a.first()), num(a.get(1))),
            _ => (num(get(Some(p), "x")), num(get(Some(p), "y"))),
        };
        let Some(sheet_key) = m.get("sheet").and_then(Value::as_str) else { continue };
        left.entry(sheet_key.to_string()).or_default().push(Mark { x, y, used: false });
    }
    let mut list: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let (mut already, mut stacked, mut unplaced) = (0.0f64, 0.0f64, 0.0f64);
    for r in found {
        let (sheet, x, y) = if scope == "sheet" {
            let Some(sh) = here else {
                unplaced += 1.0;
                continue;
            };
            match place_ref(sh, r, &handles) {
                Place::Point { x, y } => (sh, x, y),
                _ => {
                    unplaced += 1.0;
                    continue;
                }
            }
        } else {
            let space = get(Some(r), "space");
            let sheet = if space.and_then(Value::as_str) == Some("model") {
                sheets.iter().find(|s| get(Some(s), "kind").and_then(Value::as_str) == Some("model"))
            } else {
                space.and_then(Value::as_str).and_then(|k| sheet_of.get(k).copied())
            };
            let Some(sh) = sheet else {
                unplaced += 1.0;
                continue;
            };
            match place_ref(sh, r, &handles) {
                Place::Point { x, y } => (sh, x, y),
                _ => {
                    unplaced += 1.0;
                    continue;
                }
            }
        };
        let idx = get(Some(sheet), "index").cloned().unwrap_or(Value::Null);
        let skey = key(&idx);
        if let Some(mine) = left.get_mut(&skey) {
            if let Some(hit) = mine.iter_mut().find(|m| !m.used && (m.x - x).abs() <= tol && (m.y - y).abs() <= tol) {
                hit.used = true;
                already += 1.0;
                continue;
            }
        }
        let base = if truthy(get(Some(r), "key")) {
            jv::to_string(get(Some(r), "key"))
        } else {
            jv::to_string(get(Some(r), "type"))
        };
        let k = format!("{base}|{skey}|{}|{}", to_fixed(x, 3), to_fixed(y, 3));
        if seen.contains(&k) {
            stacked += 1.0;
        } else {
            seen.insert(k);
        }
        let mut m = Map::new();
        m.insert("sheet".into(), Value::String(skey));
        m.insert("pts".into(), json!([[jv::n(x), jv::n(y)]]));
        list.push(Value::Object(m));
    }
    json!({ "list": list, "already": jv::n(already), "stacked": jv::n(stacked), "unplaced": jv::n(unplaced) })
}
