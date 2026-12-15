//! sides-ui.js — the parts of the "Sides and retaining walls" block that are pure: the mode of each side, the change to
//! make for a mode (the pad's own slopes, a side's own slopes, a retaining wall), the slope input's reading, the
//! quantities and the warnings. The widget itself is studio/ui-egui `civilpanel`'s pad block; the maths is sides.rs.

use crate::js::{arr, fin};
use crate::sides::{self, MAX_SLOPE_H};
use serde_json::{Map, Value, json};

/// What a slope box took: a number (H:1), a blank (none), or a refusal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SlopeInput {
    H(f64),
    Blank,
    Invalid,
}

/// `slopeInput`'s reading of typed text (3, 3:1, 33%, 18.4°).
pub fn slope_input(text: &str, blank: bool) -> SlopeInput {
    if text.trim().is_empty() {
        return if blank { SlopeInput::Blank } else { SlopeInput::Invalid };
    }
    match sides::parse_slope(text) {
        Some(h) if h > 0.0 && h <= MAX_SLOPE_H => SlopeInput::H(h),
        _ => SlopeInput::Invalid,
    }
}

/// The block's state for a pad (or platform): each side's mode, the all-sides mode, the numbers and quantities.
#[derive(Clone, Debug)]
pub struct Block {
    pub n: usize,
    pub modes: Vec<&'static str>,
    pub all_mode: &'static str,
    pub wall_t: f64,
    pub wall_limit: f64,
    pub max_slope: Option<f64>,
    pub q: Value,
    pub warnings: Vec<String>,
}

/// `edgeMode(k)`: a wall, a side with its own slopes, or the pad's slopes.
pub fn edge_mode(edge: Option<&Value>) -> &'static str {
    match edge {
        Some(e) if crate::js::truthy(e.get("wall")) => "wall",
        Some(e) if e.get("cut").and_then(Value::as_f64).is_some() || e.get("fill").and_then(Value::as_f64).is_some() => "own",
        _ => "pad",
    }
}

/// The sides block's state (`sidesBlock`'s inputs) and what it shows of the graded result.
pub fn block(sides: Option<&Value>, units: &str, n: usize, cut: f64, fill: f64, info: Option<&Value>) -> Block {
    let d = sides::side_defaults(units);
    let get = |k: &str| sides.and_then(|s| s.get(k)).cloned().unwrap_or(Value::Null);
    let wall_t = fin(Some(&get("wallT"))).or_else(|| fin(d.get("wallT"))).unwrap_or(1.0);
    let wall_limit = fin(Some(&get("wallLimit"))).or_else(|| fin(d.get("wallLimit"))).unwrap_or(3.3);
    let max_slope = fin(Some(&get("maxSlope"))).filter(|x| *x > 0.0 && *x <= MAX_SLOPE_H);
    let edges = arr(sides.and_then(|s| s.get("edges")));
    let modes: Vec<&'static str> = (0..n).map(|k| edge_mode(edges.get(k))).collect();
    let all_except_none = modes.iter().all(|m| *m == "wall");
    let all_pad = modes.iter().all(|m| *m == "pad");
    let all_mode = if n > 0 && all_except_none {
        "wall"
    } else if n == 0 || all_pad {
        "slope"
    } else {
        "mixed"
    };
    let walls = arr(info.and_then(|i| i.get("walls"))).to_vec();
    let q = sides::wall_quantities(&walls);
    let warnings = arr(info.and_then(|i| i.get("warnings")))
        .iter()
        .filter_map(|w| w.get("text").and_then(Value::as_str).map(str::to_string))
        .collect();
    let _ = (cut, fill);
    Block { n, modes, all_mode, wall_t, wall_limit, max_slope, q, warnings }
}

/// The patch a mode change makes: `{wall:true}` for a wall, null for the pad's own slopes, the side's own slopes
/// (its old cut / fill, else the pad's).
pub fn mode_patch(mode: &str, edge: Option<&Value>, cut: f64, fill: f64) -> Value {
    match mode {
        "wall" => json!({ "wall": true }),
        "pad" => Value::Null,
        _ => {
            let c = edge.and_then(|e| e.get("cut")).and_then(Value::as_f64).filter(|c| *c > 0.0).unwrap_or(cut);
            let f = edge.and_then(|e| e.get("fill")).and_then(Value::as_f64).filter(|f| *f > 0.0).unwrap_or(fill);
            json!({ "cut": c, "fill": f })
        }
    }
}

/// The patch for the all-sides select: walls everywhere or the pad's slopes everywhere (null).
pub fn all_patch(all: &str) -> Value {
    if all == "wall" { json!({ "wall": true }) } else { Value::Null }
}

/// The settings as stored (`cleanCopy` in sides-ui.js), for a change of one of the envelope numbers.
pub fn clean_copy(sides: Option<&Value>, units: &str, n: usize) -> Value {
    let d = sides::side_defaults(units);
    let get = |k: &str| sides.and_then(|s| s.get(k)).cloned().filter(|v| !v.is_null());
    let mut m = Map::new();
    let edges: Vec<Value> = arr(sides.and_then(|s| s.get("edges"))).iter().take(n).cloned().collect();
    m.insert("edges".into(), Value::Array(edges));
    m.insert("wallT".into(), get("wallT").or_else(|| d.get("wallT").cloned()).unwrap_or(json!(1.0)));
    m.insert("wallLimit".into(), get("wallLimit").or_else(|| d.get("wallLimit").cloned()).unwrap_or(json!(3.3)));
    m.insert("maxSlope".into(), get("maxSlope").unwrap_or(Value::Null));
    Value::Object(m)
}

/// The wall quantities as the block's lines show them: length, face area, tallest and average height.
pub fn quantities_text(q: &Value, unit: &str) -> Vec<(String, String)> {
    let n = q.get("n").and_then(Value::as_f64).unwrap_or(0.0);
    if n <= 0.0 {
        return Vec::new();
    }
    let f = |k: &str| crate::js::to_fixed(q.get(k).and_then(Value::as_f64).unwrap_or(0.0), 2);
    vec![
        ("sides.q.length".into(), format!("{} {unit}", f("length"))),
        ("sides.q.face".into(), format!("{} {unit}²", f("faceArea"))),
        ("sides.q.maxh".into(), format!("{} {unit}", f("maxH"))),
        ("sides.q.avgh".into(), format!("{} {unit}", f("avgH"))),
    ]
}
