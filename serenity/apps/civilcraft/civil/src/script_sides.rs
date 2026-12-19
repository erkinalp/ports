//! The script ops of `sides.js` (`sd.*`).

use crate::js::{J, arr, jnum, to_fixed};
use crate::script::{Call, Registry};
use crate::sides as sd;
use serde_json::Value;

type R = Option<Result<Value, String>>;

pub fn handle(_reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "sd.sideDefaults" => {
            let units = c.arg(0).and_then(Value::as_str).unwrap_or("ft");
            Some(Ok(sd::side_defaults(units)))
        }
        "sd.cleanSides" => {
            let units = c.arg(1).and_then(Value::as_str).unwrap_or("ft");
            let n = c.arg(2).and_then(Value::as_f64).and_then(crate::js::usize_of).unwrap_or(10000);
            let o = c.arg(0);
            Some(Ok(sd::clean_sides(o, units, n).unwrap_or(Value::Null)))
        }
        "sd.setSide" => {
            let sides = c.arg(0);
            let k = c.arg(1).cloned().unwrap_or(Value::Null);
            let patch = c.arg(2).cloned().unwrap_or(Value::Null);
            let n = c.arg(3).and_then(Value::as_f64).and_then(crate::js::usize_of).unwrap_or(0);
            let units = c.arg(4).and_then(Value::as_str).unwrap_or("ft");
            Some(Ok(sd::set_side(sides, &k, &patch, n, units).unwrap_or(Value::Null)))
        }
        "sd.parseSlope" => {
            let s = c.arg(0).map(|v| crate::js::string_of(Some(v))).unwrap_or_default();
            Some(Ok(sd::parse_slope(&s).map_or(Value::Null, jnum)))
        }
        "sd.slopeLabel" => Some(Ok(Value::String(sd::slope_label(c.num(0))))),
        "sd.wallRuns" => {
            let rays = arr(c.arg(0)).to_vec();
            Some(Ok(Value::Array(sd::wall_runs(&rays))))
        }
        "sd.wallQuantities" => {
            let walls = arr(c.arg(0)).to_vec();
            Some(Ok(sd::wall_quantities(&walls)))
        }
        "sd.sideWarnings" => {
            let dl = c.arg(0).cloned().unwrap_or(Value::Null);
            let pad = c.arg(1).cloned().unwrap_or(Value::Null);
            Some(Ok(Value::Array(sd::side_warnings(&dl, &pad))))
        }
        "sd.wallSceneItems" => {
            let walls = arr(c.arg(0)).to_vec();
            let o = c.arg(1);
            let layer = o.and_then(|o| o.get("layer")).and_then(Value::as_str).unwrap_or("C-GRAD-WALL");
            let per_mm = o.and_then(|o| o.get("unitPerMm")).and_then(Value::as_f64).unwrap_or(1.0);
            let dec = o.and_then(|o| o.get("decimals")).and_then(Value::as_f64).and_then(crate::js::usize_of).unwrap_or(2usize);
            Some(Ok(Value::Array(sd::wall_scene_items(&walls, layer, per_mm, |h| to_fixed(h, dec)))))
        }
        "sd.wallSolids" => {
            let walls = arr(c.arg(0)).to_vec();
            Some(Ok(Value::Array(sd::wall_solids(&walls))))
        }
        _ => None,
    }
}

#[allow(dead_code)]
fn _unused(v: &Value) -> Value {
    v.j()
}
