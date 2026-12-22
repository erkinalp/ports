//! solar-run.js's `crsSite`: the array's place on Earth from the project's CRS at the region's middle (the part of
//! `solar-run.js` that needs the CRS frame; the rest is in `cc_civil::solar_run`).

use cc_civil::js::{jnum, round, truthy};
use cc_civil::project::Project;
use serde_json::{Value, json};

/// `crsSite(project, poly)` (solar-run.js): the polygon's mean point through the project CRS's frame to lon / lat
/// (5 decimals), or null when there is no CRS, no polygon, the CRS cannot be framed or the conversion gives no
/// finite place.
pub fn crs_site(project: &Project, poly: Option<&Value>) -> Value {
    let crs = project.state.get("crs");
    let Some(crs) = crs.filter(|v| truthy(Some(v))) else { return Value::Null };
    let Some(pts) = poly.and_then(Value::as_array) else { return Value::Null };
    if pts.is_empty() {
        return Value::Null;
    }
    let n = pts.len() as f64;
    let (mut x, mut y) = (0.0, 0.0);
    for p in pts {
        x += p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN) / n;
        y += p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN) / n;
    }
    let Ok(Some(f)) = crate::crs::frame(crs) else { return Value::Null };
    let Ok([lon, lat]) = f.to_lon_lat(x, y) else { return Value::Null };
    match (lon, lat) {
        (Some(lon), Some(lat)) if lon.is_finite() && lat.is_finite() => json!({
            "lat": jnum(round(lat * 1e5) / 1e5),
            "lon": jnum(round(lon * 1e5) / 1e5)
        }),
        _ => Value::Null,
    }
}
