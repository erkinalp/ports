//! solar.js (0.8 EG.15): the ground PV array layout — the options model (`DEFAULTS`, `cleanOptions`). The layout
//! planner, the horizon profile, the yield and the tables follow in later slices.

use crate::js::{jnum, to_number};
use serde_json::{Map, Value, json};

/// `cleanOptions(o)`: one number within `lo..hi` else the default (JS Number(v), rejecting null / empty text).
fn num_of(o: &Map<String, Value>, key: &str, def: f64, lo: f64, hi: f64) -> f64 {
    match o.get(key) {
        None | Some(Value::Null) => def,
        Some(Value::String(s)) if s.is_empty() => def,
        Some(v) => {
            let n = to_number(v);
            if n.is_finite() && n >= lo && n <= hi { n } else { def }
        }
    }
}

/// `DEFAULTS`: the PV options' defaults.
pub fn defaults() -> Value {
    json!({ "tilt": jnum(25.0), "azimuth": null, "perRow": jnum(12.0), "stack": jnum(2.0), "orient": "portrait", "gap": jnum(0.02),
        "colGap": jnum(0.5), "clearance": jnum(0.6), "setback": jnum(3.0), "maxSlope": jnum(15.0), "maxPile": jnum(2.0),
        "step": jnum(0.1), "hours": jnum(0.0), "maxTables": jnum(4000.0), "keepOutMargin": jnum(1.0) })
}

/// `cleanOptions(o)`: the untrusted PV options, every number bounded and every unknown field dropped.
pub fn clean_options(o: Option<&Value>) -> Value {
    let empty = Map::new();
    let o = o.and_then(Value::as_object).unwrap_or(&empty);
    let azimuth = match o.get("azimuth") {
        None | Some(Value::Null) => Value::Null,
        Some(Value::String(s)) if s.is_empty() => Value::Null,
        Some(v) => {
            let n = to_number(v);
            if n.is_finite() && (0.0..=360.0).contains(&n) { jnum(n) } else { Value::Null }
        }
    };
    let orient = if o.get("orient").and_then(Value::as_str) == Some("landscape") { "landscape" } else { "portrait" };
    json!({
        "tilt": jnum(num_of(o, "tilt", 25.0, 0.0, 60.0)),
        "azimuth": azimuth,
        "perRow": jnum(num_of(o, "perRow", 12.0, 1.0, 60.0).round()),
        "stack": jnum(num_of(o, "stack", 2.0, 1.0, 6.0).round()),
        "orient": orient,
        "gap": jnum(num_of(o, "gap", 0.02, 0.0, 0.2)),
        "colGap": jnum(num_of(o, "colGap", 0.5, 0.0, 5.0)),
        "clearance": jnum(num_of(o, "clearance", 0.6, 0.1, 3.0)),
        "setback": jnum(num_of(o, "setback", 3.0, 0.0, 100.0)),
        "maxSlope": jnum(num_of(o, "maxSlope", 15.0, 1.0, 45.0)),
        "maxPile": jnum(num_of(o, "maxPile", 2.0, 0.3, 10.0)),
        "step": jnum(num_of(o, "step", 0.1, 0.02, 1.0)),
        "hours": jnum(num_of(o, "hours", 0.0, 0.0, 4.0)),
        "maxTables": jnum(num_of(o, "maxTables", 4000.0, 1.0, 20000.0).round()),
        "keepOutMargin": jnum(num_of(o, "keepOutMargin", 1.0, 0.0, 20.0))
    })
}
