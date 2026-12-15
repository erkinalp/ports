//! `quantities/masonry.js` — bricks or blocks and mortar, counted from the unit size and joint a wall type carries (booklet
//! row BK.42; the data is typedata.js, BK.40). Host-free: no imports, no DOM. Lengths in mm, areas in mm², volumes in mm³.
//!
//! The formulas, exactly as computed:
//!   units per area of one leaf   = 1 / ((unit length + joint) × (unit height + joint))          one unit thick, laid lengthways
//!   unit widths across a leaf    = (leaf thickness + joint) / (unit width + joint), rounded to a whole number, at least 1
//!   units in a leaf              = units per area × unit widths across × net area of the wall face
//!   units to order               = units × (1 + waste % / 100), rounded UP to a whole unit
//!   mortar in a leaf             = net area × leaf thickness − units × (unit length × unit height × unit width), never below
//!                                  zero, then × (1 + extra % / 100), then × (1 + allowance % / 100) (only when the
//!                                  measurement method states one)
//!   a wall type's count and mortar = the sum over its masonry leaves
//!
//!   masonry_leaves(layers) → [{ index, t, mat, assumed? }] · units_per_area(unit, joint) · widths_across(leaf_t, unit, joint)
//!   masonry_of(data, layers, net_area, waste, allowance) → null (no unit size) or { perArea, perM2, perFt2, leaves,
//!     unitsNet, wastePct, wasteFrom, units, unitsOrder, mortar, extraPct, allowancePct, assumedLeaves }
//! Open: the other quantities/* modules (methods, typedata, casings, junctions, rolls, curtains, finishes, rules, method-packs)
//! and the schedules UI.

use crate::jv;
use serde_json::{Map, Value, json};

pub const PER_M2: f64 = 1e6;
pub const PER_FT2: f64 = 304.8 * 304.8;

fn num(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// `pos(v)`: a finite number above zero, else 0.
fn pos(v: Option<&Value>) -> f64 {
    match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x > 0.0 => x,
        _ => 0.0,
    }
}

fn pos_n(x: f64) -> f64 {
    if x.is_finite() && x > 0.0 { x } else { 0.0 }
}

fn truthy(v: &Value) -> bool {
    jv::truthy(Some(v))
}

/// `masonryLeaves(layers)`: the layers flagged `masonry` (a material with a thickness); none flagged: the core's material
/// layers, with `assumed: true` on each.
pub fn masonry_leaves(layers: &Value) -> Vec<Value> {
    let list: Vec<Value> = layers.as_array().cloned().unwrap_or_default();
    let real = |l: &Value| l.get("kind").and_then(Value::as_str) != Some("cavity") && num(l.get("t")).is_finite() && num(l.get("t")) > 0.0;
    let mat_of = |l: &Value| match l.get("mat") {
        None | Some(Value::Null) => String::new(),
        Some(m) => jv::to_string(Some(m)),
    };
    let mut flagged: Vec<Value> = Vec::new();
    for (index, l) in list.iter().enumerate() {
        if real(l) && l.get("masonry").and_then(Value::as_bool) == Some(true) {
            flagged.push(json!({ "index": index, "t": num(l.get("t")), "mat": mat_of(l) }));
        }
    }
    if !flagged.is_empty() {
        return flagged;
    }
    let mut out: Vec<Value> = Vec::new();
    for (index, l) in list.iter().enumerate() {
        if real(l) && l.get("core").is_some_and(truthy) {
            out.push(json!({ "index": index, "t": num(l.get("t")), "mat": mat_of(l), "assumed": true }));
        }
    }
    out
}

/// `unitsPerArea(unit, joint)`: units per mm² of one leaf (0 without a length and a height).
pub fn units_per_area(unit: &Value, joint: f64) -> f64 {
    let l = pos(unit.get("length"));
    let h = pos(unit.get("height"));
    let j = pos_n(joint);
    if l > 0.0 && h > 0.0 { 1.0 / ((l + j) * (h + j)) } else { 0.0 }
}

/// `widthsAcross(leafT, unit, joint)`: whole number ≥ 1.
pub fn widths_across(leaf_t: f64, unit: &Value, joint: f64) -> f64 {
    let w = pos(unit.get("width"));
    let j = pos_n(joint);
    if w <= 0.0 {
        return 1.0;
    }
    cc_m3d::js::round((pos_n(leaf_t) + j) / (w + j)).max(1.0)
}

/// `masonryOf(data, layers, netArea, waste, allowance)`: null when the unit has no length/height.
pub fn masonry_of(data: &Value, layers: &Value, net_area: f64, waste: Option<&Value>, allowance: f64) -> Value {
    let unit = data.get("unit").cloned().unwrap_or(Value::Null);
    let joint = pos(data.get("mortar").and_then(|m| m.get("joint")));
    let per_area = units_per_area(&unit, joint);
    if per_area == 0.0 {
        return Value::Null;
    }
    let a = pos_n(net_area);
    let w = pos(unit.get("width"));
    let own = match unit.get("waste").and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x >= 0.0 => Some(x),
        _ => None,
    };
    let waste_pct = own.unwrap_or_else(|| pos(waste.and_then(|w| w.get("pct"))));
    let extra_pct = pos(data.get("mortar").and_then(|m| m.get("extra")));
    let allowance_pct = pos_n(allowance);
    let unit_vol = pos(unit.get("length")) * pos(unit.get("height")) * w;
    let mut leaves: Vec<Value> = Vec::new();
    let mut units_net = 0.0;
    let mut mortar_sum = 0.0;
    let mut any_assumed = false;
    for lf in masonry_leaves(layers) {
        let t = num(lf.get("t"));
        let across = widths_across(t, &unit, joint);
        let units = per_area * across * a;
        let mortar = if w > 0.0 {
            Some((a * t - units * unit_vol).max(0.0) * (1.0 + extra_pct / 100.0) * (1.0 + allowance_pct / 100.0))
        } else {
            None
        };
        if let Some(m) = mortar {
            mortar_sum += m;
        }
        units_net += units;
        let assumed = lf.get("assumed").and_then(Value::as_bool) == Some(true);
        if assumed {
            any_assumed = true;
        }
        let mut m = Map::new();
        m.insert("index".into(), lf.get("index").cloned().unwrap_or(Value::Null));
        m.insert("t".into(), lf.get("t").cloned().unwrap_or(Value::Null));
        m.insert("mat".into(), lf.get("mat").cloned().unwrap_or(Value::Null));
        m.insert("across".into(), Value::from(across));
        m.insert("units".into(), Value::from(units));
        m.insert("mortar".into(), mortar.map_or(Value::Null, Value::from));
        if assumed {
            m.insert("assumed".into(), Value::Bool(true));
        }
        leaves.push(Value::Object(m));
    }
    let units = units_net * (1.0 + waste_pct / 100.0);
    let waste_from = if own.is_some() {
        "type"
    } else if waste_pct > 0.0 {
        "method"
    } else {
        "none"
    };
    let mortar = if w > 0.0 && !leaves.is_empty() { Value::from(mortar_sum) } else { Value::Null };
    json!({
        "perArea": per_area,
        "perM2": per_area * PER_M2,
        "perFt2": per_area * PER_FT2,
        "leaves": leaves,
        "unitsNet": units_net,
        "wastePct": waste_pct,
        "wasteFrom": waste_from,
        "units": units,
        "unitsOrder": (units - 1e-9).ceil(),
        "mortar": mortar,
        "extraPct": extra_pct,
        "allowancePct": allowance_pct,
        "assumedLeaves": any_assumed,
    })
}
