//! `sides.js` (pad side settings: per-side cut/fill slopes, vertical retaining walls) as the `civil.sides` command:
//!
//! `civil.sides` {name: JSON `{parse?: text}` | `{label?: H}` | `{clean?: sides, units?}` | `{set?: {sides, k, patch, n}, units?}`
//!   | `{walls?: {rays}}` | `{warnings?: {dl, pad}}`} → parses a slope, labels one, cleans or sets the sides of a pad, or
//!   reports a wall run's quantities / warnings. The pad's grading with its sides (daylightPad walls) awaits the sides
//!   integration of grading.js.

use cc_civil::js::arr;
use cc_civil::sides as sd;
use serde_json::{Map, Value};

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.sides: {e}"))
}

/// `civil.sides`.
pub fn sides_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(p) = v.get("parse") {
        let text = p.as_str().unwrap_or("");
        cv.message = match sd::parse_slope(text) {
            Some(h) if h == 0.0 => format!("{text}: vertical (a retaining wall)"),
            Some(h) => format!("{text}: {h:.4} H per 1 V"),
            None => format!("{text}: not a slope"),
        };
        return Ok(());
    }
    if let Some(h) = v.get("label").and_then(Value::as_f64) {
        cv.message = sd::slope_label(h);
        return Ok(());
    }
    let units = v.get("units").and_then(Value::as_str).unwrap_or("ft");
    if let Some(c) = v.get("clean") {
        let n = v.get("n").and_then(Value::as_u64).and_then(|x| usize::try_from(x).ok()).unwrap_or(10000);
        cv.message = match sd::clean_sides(Some(c), units, n) {
            Some(s) => format!(
                "sides: {} edge(s) · wallT {} · wallLimit {} · maxSlope {}",
                arr(s.get("edges")).len(),
                s.get("wallT").and_then(Value::as_f64).unwrap_or(f64::NAN),
                s.get("wallLimit").and_then(Value::as_f64).unwrap_or(f64::NAN),
                s.get("maxSlope").and_then(Value::as_f64).map_or("none".to_string(), |x| x.to_string())
            ),
            None => "sides: plain pad (no walls, own slopes or checks)".to_string(),
        };
        return Ok(());
    }
    if let Some(s) = v.get("set") {
        let sides = s.get("sides");
        let k = s.get("k").cloned().unwrap_or(Value::Null);
        let patch = s.get("patch").cloned().unwrap_or(Value::Null);
        let n = s.get("n").and_then(Value::as_u64).and_then(|x| usize::try_from(x).ok()).unwrap_or(0);
        cv.message = match sd::set_side(sides, &k, &patch, n, units) {
            Some(out) => format!(
                "sides set: {} edge(s) · wallT {}",
                arr(out.get("edges")).len(),
                out.get("wallT").and_then(Value::as_f64).unwrap_or(f64::NAN)
            ),
            None => "sides set: plain pad again".to_string(),
        };
        return Ok(());
    }
    if let Some(w) = v.get("walls") {
        let rays = arr(w.get("rays")).to_vec();
        let runs = sd::wall_runs(&rays);
        let q = sd::wall_quantities(&runs);
        cv.message = format!(
            "walls: {} run(s) · length {} · face area {} · tallest {} · average {}",
            q.get("n").and_then(Value::as_u64).unwrap_or(0),
            q.get("length").and_then(Value::as_f64).unwrap_or(0.0),
            q.get("faceArea").and_then(Value::as_f64).unwrap_or(0.0),
            q.get("maxH").and_then(Value::as_f64).unwrap_or(0.0),
            q.get("avgH").and_then(Value::as_f64).unwrap_or(0.0)
        );
        return Ok(());
    }
    if let Some(w) = v.get("warnings") {
        let dl = w.get("dl").cloned().unwrap_or(Value::Null);
        let pad = w.get("pad").cloned().unwrap_or(Value::Null);
        let warn = sd::side_warnings(&dl, &pad);
        cv.message = if warn.is_empty() { "no side warnings".to_string() } else { format!("{} side warning(s)", warn.len()) };
        cv.report = warn.iter().filter_map(|x| x.get("text").and_then(Value::as_str).map(str::to_string)).collect();
        return Ok(());
    }
    cv.message = "civil.sides: {parse, label, clean, set, walls, warnings}".to_string();
    Ok(())
}
