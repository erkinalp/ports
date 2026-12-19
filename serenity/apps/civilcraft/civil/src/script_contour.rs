//! The script ops of `contour-smooth.js` (`cs.*`).

use crate::contour_smooth as cs;
use crate::js::{J, num_to_string};
use crate::script::{Call, Registry};
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

pub fn handle(reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "cs.levels" => {
            let level = c.arg(0).and_then(Value::as_str).unwrap_or("none");
            Some(Ok(cs::level_of(level).map_or(Value::Null, |l| json!({ "handle": l.handle, "band": l.band }))))
        }
        "cs.smoothContours" => {
            let name = c.str(0);
            let Some(s) = reg.get::<crate::tin::Surface>(name) else { return Some(Err(format!("cs.smoothContours: no surface {name}"))) };
            let interval = c.num(1);
            let o = c.arg(2);
            let level = o.and_then(|o| o.get("level")).and_then(Value::as_str).unwrap_or("none");
            let base = o.and_then(|o| o.get("base")).and_then(Value::as_f64).unwrap_or(0.0);
            let max_levels = o.and_then(|o| o.get("maxLevels")).and_then(Value::as_f64).unwrap_or(2000.0);
            Some(Ok(cs::smooth_contours(s, interval, level, base, max_levels)
                .map_or(Value::Null, |lines| Value::Array(lines.iter().map(|l| l.j()).collect()))))
        }
        "cs.turn" => {
            let last = c.num(0);
            Some(Ok(Value::String(num_to_string(last))))
        }
        _ => None,
    }
}
