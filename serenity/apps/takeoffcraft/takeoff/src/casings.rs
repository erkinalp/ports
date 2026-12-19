//! `quantities/casings.js` — door (and window) casings by length, the stock pieces to buy and the jamb extensions (0.14
//! MW.220). Host-free, no DOM, no imports; one length unit in and the same out (mm). Canonical in lib/quantities/.
//!
//!   settings { width (of the casing), stock (the length it is sold in), frame (the depth of a door or window frame),
//!   windows: bool } kept on the finishes document as `casings`, written only when casings are counted.
//!   clean_casings(raw) → settings | null
//!   casings_of(openings, settings) → { rows, length, cuts, pieces, jambLength }
//!     openings = [{ id, kind: 'door' | 'window', width, height, wall, exterior, frame? }] — windows are left out unless
//!     settings.windows; rows = [{ id, kind, sides, length, cuts, jamb: { length, width } | null }]
//!   stock_pieces(cuts, stock) → how many stock lengths the cuts come out of
//!
//! MEASURED: casing on one face of the wall = 2 × height + width + 2 × casing width (head and two legs, along the middle
//! of the casing, mitred); a wall that is not an outer wall is cased on both faces, an outer wall on the inside only.
//! Each face is cut as three pieces at the long point of the mitre (legs: height + casing width; head: width + 2 ×
//! casing width), fitted longest first into stock lengths; a piece longer than the stock is joined from whole lengths
//! and its rest is cut like any other piece; the saw's own width is not taken off. Jamb extension: where the wall is
//! thicker than the frame, 2 × height + width long and the difference wide (kept when above 0.5).

use crate::jv;
use serde_json::{Value, json};

pub const CASING_DEFAULTS_WIDTH: f64 = 60.0;
pub const CASING_DEFAULTS_STOCK: f64 = 2400.0;
pub const CASING_DEFAULTS_FRAME: f64 = 115.0;

fn num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}

fn in_range(v: f64, lo: f64, hi: f64) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

fn nullish(v: Option<&Value>) -> Option<f64> {
    match v {
        None | Some(Value::Null) => None,
        Some(x) => x.as_f64(),
    }
}

/// `CASING_DEFAULTS`: the start values (ours, not a standard or a maker's figure).
pub fn casing_defaults() -> Value {
    json!({ "width": CASING_DEFAULTS_WIDTH, "stock": CASING_DEFAULTS_STOCK, "frame": CASING_DEFAULTS_FRAME, "windows": false })
}

/// `cleanCasings(raw)` → settings | null.
pub fn clean_casings(raw: &Value) -> Value {
    if !raw.is_object() {
        return Value::Null;
    }
    let width = nullish(raw.get("width")).unwrap_or(CASING_DEFAULTS_WIDTH);
    let stock = nullish(raw.get("stock")).unwrap_or(CASING_DEFAULTS_STOCK);
    let frame = nullish(raw.get("frame")).unwrap_or(CASING_DEFAULTS_FRAME);
    if !in_range(width, 1.0, 1000.0) || !in_range(stock, 100.0, 30000.0) || !in_range(frame, 1.0, 2000.0) {
        return Value::Null;
    }
    json!({ "width": width, "stock": stock, "frame": frame, "windows": raw.get("windows") == Some(&Value::Bool(true)) })
}

/// `stockPieces(cuts, stock)`: how many stock lengths the cuts come out of (longest first, each into the first room that fits).
pub fn stock_pieces(cuts: &[f64], stock: f64) -> f64 {
    if !(stock > 0.0) {
        return 0.0;
    }
    let eps = 1e-6 * stock;
    let mut joined = 0.0f64;
    let mut list: Vec<f64> = Vec::new();
    for c in cuts {
        if !(*c > eps) {
            continue;
        }
        let mut rest = *c;
        while rest > stock + eps {
            joined += 1.0;
            rest -= stock;
        }
        list.push(rest);
    }
    list.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let mut room: Vec<f64> = Vec::new();
    for c in list {
        let i = room.iter().position(|r| *r + eps >= c);
        match i {
            Some(i) => room[i] -= c,
            None => room.push(stock - c),
        }
    }
    joined + room.len() as f64
}

/// `casingsOf(openings, settings)` → { rows, cuts, length, pieces, jambLength }.
pub fn casings_of(openings: &Value, settings: &Value) -> Value {
    let s = clean_casings(settings);
    let none = json!({ "rows": [], "length": 0, "cuts": [], "pieces": 0, "jambLength": 0 });
    if s.is_null() {
        return none;
    }
    let width = num(s.get("width"));
    let stock = num(s.get("stock"));
    let frame = num(s.get("frame"));
    let windows = s.get("windows") == Some(&Value::Bool(true));
    let mut rows: Vec<Value> = Vec::new();
    let mut cuts: Vec<f64> = Vec::new();
    let mut length_sum = 0.0f64;
    let mut jamb_sum = 0.0f64;
    for o in openings.as_array().cloned().unwrap_or_default() {
        let kind = o.get("kind").and_then(Value::as_str).unwrap_or("");
        let is_door = kind == "door";
        let is_window = kind == "window" && windows;
        if !(is_door || is_window) {
            continue;
        }
        let ow = num(o.get("width"));
        let oh = num(o.get("height"));
        if !(ow > 0.0) || !(oh > 0.0) {
            continue;
        }
        let sides = if truthy(o.get("exterior")) { 1.0 } else { 2.0 };
        let mut mine: Vec<f64> = Vec::new();
        for _ in 0..(sides as usize) {
            mine.push(oh + width);
            mine.push(oh + width);
            mine.push(ow + 2.0 * width);
        }
        let of = num(o.get("frame"));
        let depth = if of > 0.0 { of } else { frame };
        let wall = match o.get("wall") {
            Some(w) if truthy(Some(w)) => num(Some(w)),
            _ => 0.0,
        };
        let over = wall - depth;
        let row_len = sides * (2.0 * oh + ow + 2.0 * width);
        let jamb = if over > 0.5 { json!({ "length": 2.0 * oh + ow, "width": over }) } else { Value::Null };
        if over > 0.5 {
            jamb_sum += 2.0 * oh + ow;
        }
        length_sum += row_len;
        cuts.extend(mine.iter().copied());
        rows.push(json!({
            "id": o.get("id").cloned().unwrap_or(Value::Null),
            "kind": kind,
            "sides": sides,
            "length": row_len,
            "cuts": mine,
            "jamb": jamb,
        }));
    }
    let pieces = stock_pieces(&cuts, stock);
    json!({ "rows": rows, "cuts": cuts, "length": length_sum, "pieces": pieces, "jambLength": jamb_sum })
}
