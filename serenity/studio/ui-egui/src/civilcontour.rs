//! `contour-smooth.js` as the `civil.contoursmooth` command:
//!
//! `civil.contoursmooth` {name: JSON `{level: none|light|strong, interval?, source?: eg|fg}`} → the surface's contour
//! lines, smoothed (light / strong) or exactly as traced (none), and a report of their number and points.

use cc_civil::contour_smooth as cs;
use serde_json::{Map, Value};

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.contoursmooth: {e}"))
}

/// `civil.contoursmooth`.
pub fn contoursmooth_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    let level = v.get("level").and_then(Value::as_str).unwrap_or("none");
    let source = v.get("source").and_then(Value::as_str).unwrap_or("eg");
    let interval = v.get("interval").and_then(Value::as_f64).filter(|x| *x > 0.0).unwrap_or(1.0);
    let lines = if source == "fg" {
        let g = cv.project.graded();
        let Some(s) = g.surface.clone() else { return Err(format!("civil.contoursmooth: no {source} surface")) };
        cs::smooth_contours(&s, interval, level, 0.0, 2000.0)
    } else {
        let e = cv.project.eg();
        let Some(s) = e.surface.as_ref() else { return Err(format!("civil.contoursmooth: no {source} surface")) };
        cs::smooth_contours(s, interval, level, 0.0, 2000.0)
    }
    .ok_or("civil.contoursmooth: too many contour levels")?;
    let pts: usize = lines.iter().map(|l| l.pts.len()).sum();
    cv.message = format!("{} contour line(s) · {} point(s) · level {level} · interval {} · source {source}", lines.len(), pts, interval);
    cv.report =
        lines.iter().take(5).map(|l| format!("z {} · {} point(s){}", l.z, l.pts.len(), if l.closed { " closed" } else { "" })).collect();
    Ok(())
}
