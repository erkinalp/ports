//! `ground-classify.js` as the `civil.groundclassify` command:
//!
//! `civil.groundclassify` {name: JSON `{cell, maxObject?, slope?, initialHeight?, maxHeight?, lowNoise?, maxCells?}`} →
//! classifies the project's survey points as ground / objects / stray low points (the progressive morphological filter)
//! and reports the counts and windows.

use cc_civil::geo::P3;
use cc_civil::ground_classify as gc;
use serde_json::{Map, Value};

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.groundclassify: {e}"))
}

/// `civil.groundclassify`.
pub fn groundclassify_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    let cell = v.get("cell").and_then(Value::as_f64).ok_or("civil.groundclassify: cell is required")?;
    let f = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
    let opts = gc::GroundOpts {
        cell,
        max_object: f("maxObject"),
        slope: f("slope"),
        initial_height: f("initialHeight"),
        max_height: f("maxHeight"),
        low_noise: f("lowNoise"),
        max_cells: f("maxCells"),
    };
    let pts: Vec<P3> = cv.project.points.iter().map(|p| P3 { x: p.x, y: p.y, z: p.z.unwrap_or(f64::NAN) }).collect();
    let r = gc::classify_ground(&pts, &opts).map_err(|e| e.message())?;
    let c = r.counts;
    cv.message = format!(
        "ground {} of {} point(s) in {} cell(s) · objects {} · low noise {} · filled {} · windows {}",
        c.ground,
        c.points,
        c.cells,
        c.objects,
        c.low_noise,
        c.filled,
        r.windows.iter().map(|w| w.to_string()).collect::<Vec<_>>().join(", ")
    );
    cv.report = r.ground.iter().take(200).map(|p| format!("{},{},{}", p.x, p.y, p.z)).collect();
    Ok(())
}
