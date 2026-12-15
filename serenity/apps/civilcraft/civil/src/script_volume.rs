//! The script ops of `surface-volume.js` (`vs.*`): the pure comparison, depth bands, CSV and cleaning; the project's
//! volume surfaces are driven through `project.vol*`.

use crate::geo::P2;
use crate::js::{arr, jnum, numf};
use crate::script::{Call, Registry};
use crate::surface_volume as sv;
use crate::tin::Surface;
use serde_json::Value;

type R = Option<Result<Value, String>>;

fn opt_f(o: Option<&Value>, k: &str, d: f64) -> f64 {
    o.and_then(|o| o.get(k)).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

pub fn handle(reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "vs.compareSurfaces" => {
            let an = c.str(0);
            let Some(a) = reg.get::<Surface>(an) else { return Some(Err(format!("vs.compareSurfaces: no surface {an}"))) };
            let bn = c.str(1);
            let Some(b) = reg.get::<Surface>(bn) else { return Some(Err(format!("vs.compareSurfaces: no surface {bn}"))) };
            let o = c.arg(2);
            let region: Option<Vec<Vec<P2>>> = o.and_then(|o| o.get("region")).and_then(Value::as_array).map(|rs| {
                rs.iter().map(|r| arr(Some(r)).iter().map(|p| P2 { x: numf(p.get("x")), y: numf(p.get("y")) }).collect()).collect()
            });
            let opts = sv::CompareOpts {
                method: o.and_then(|o| o.get("method")).and_then(Value::as_str).unwrap_or("prism").to_string(),
                cell: opt_f(o, "cell", 0.0),
                region,
                shrink: opt_f(o, "shrink", 0.0),
                swell: opt_f(o, "swell", 0.0),
                keep: o.and_then(|o| o.get("keep")).and_then(Value::as_bool).unwrap_or(true),
            };
            Some(Ok(sv::compare_surfaces(Some(a), Some(b), &opts)))
        }
        "vs.bands" => Some(Ok(sv::bands(c.num(0), c.num(1)))),
        "vs.bandOf" => Some(Ok(jnum(sv::band_of(c.arg(0).unwrap_or(&Value::Null), c.num(1))))),
        "vs.volumeCsv" => {
            let res = c.arg(0).cloned().unwrap_or(Value::Null);
            let info = c.arg(1).cloned().unwrap_or(Value::Null);
            Some(Ok(Value::String(sv::volume_csv(&res, &info))))
        }
        "vs.parseCsv" => {
            let text = c.arg(0).map(|v| crate::js::string_of(Some(v))).unwrap_or_default();
            let rows: Vec<Value> =
                sv::parse_csv(&text).into_iter().map(|r| Value::Array(r.into_iter().map(Value::String).collect())).collect();
            Some(Ok(Value::Array(rows)))
        }
        "vs.cleanVolSurface" => Some(Ok(sv::clean_vol_surface(c.raw(0)).unwrap_or(Value::Null))),
        "vs.cleanVolList" => Some(Ok(Value::Array(sv::clean_vol_list(c.raw(0))))),
        "vs.csvWords" => Some(Ok(Value::Object(sv::csv_words()))),
        "vs.triangulateOutline" => {
            let pts: Vec<P2> = arr(c.arg(0)).iter().map(|p| P2 { x: numf(p.get("x")), y: numf(p.get("y")) }).collect();
            let scale = c.arg(1).and_then(Value::as_f64).unwrap_or(1.0);
            Some(Ok(match sv::triangulate_outline(&pts, scale) {
                None => Value::Null,
                Some(ts) => Value::Array(ts.iter().map(|t| Value::Array(t.iter().map(|v| jnum(*v)).collect())).collect()),
            }))
        }
        _ => None,
    }
}
