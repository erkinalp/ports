//! sheet-form.js — formed shapes in a sheet metal wall (DOM-free; mesh kernel): the shape data and the reader's number
//! checks. Slice PAR-009 ports the top of the module that `sheetmetal.js` reads (`FORM_SHAPES`, `TURNS`, `OWN_POINTS`,
//! `DRAW`, `slitWidth`, `LEAN`, `FORM_MAX`, `formDefaults`, `ownLoopsOk`, `formNumbersOk`). Still open after PAR-011:
//! the shape geometry (`simpleLoop`, `prePunch`, `formFootprint`, `formSizeProblem`, `formTools`, `circleSegs`,
//! `slitRuns`, `leanSolid`) and the `sheetform` installer (see `docs/gaps.md`).

use crate::js;
use crate::jv;
use serde_json::Value;

/// `FORM_SHAPES` (0.16 adds knockout, lance, flange, own).
pub const FORM_SHAPES: [&str; 8] = ["dimple", "louver", "bridge", "emboss", "knockout", "lance", "flange", "own"];
/// `TURNS`: the shapes that turn about their middle by `angle`.
pub const TURNS: [&str; 4] = ["louver", "bridge", "lance", "own"];
/// `OWN_POINTS`: points in the outline of a shape of your own.
pub const OWN_POINTS: usize = 400;
/// `DRAW`: the rule for the pre-punch hole of a flanged hole.
pub const DRAW: f64 = 2.0;
/// `LEAN`: how far the leaning sides run in across the wall for each unit of height.
pub const LEAN: f64 = 0.7;
/// `FORM_MAX`: points in one feature.
pub const FORM_MAX: usize = 200;

/// `slitWidth(th)`.
pub fn slit_width(th: f64) -> f64 {
    js::max(0.02, 0.05 * th)
}

/// `formDefaults(shape, th)`: the defaults of a formed shape.
pub fn form_defaults(shape: &str, th: f64) -> Value {
    let mut o = jv::obj(vec![
        ("shape", shape.into()),
        ("diameter", jv::num(8.0)),
        ("depth", jv::num(1.5)),
        ("top", jv::num(4.0)),
        ("length", jv::num(20.0)),
        ("width", jv::num(4.0)),
        ("height", jv::num(3.0)),
        ("angle", jv::num(0.0)),
        ("flip", false.into()),
    ]);
    if shape == "louver" || shape == "bridge" {
        jv::set(&mut o, "height", jv::num(js::max(3.0, js::fixed_num(3.0 * th, 3))));
    }
    if shape == "knockout" {
        jv::set(&mut o, "diameter", jv::num(20.0));
        jv::set(&mut o, "tabs", jv::num(2.0));
        jv::set(&mut o, "tabWidth", jv::num(2.0));
        jv::set(&mut o, "offset", jv::num(js::fixed_num(0.5 * th, 4)));
    }
    if shape == "lance" {
        jv::set(&mut o, "length", jv::num(12.0));
        jv::set(&mut o, "width", jv::num(5.0));
        jv::set(&mut o, "height", jv::num(2.0));
    }
    if shape == "flange" {
        jv::set(&mut o, "diameter", jv::num(6.0));
        jv::set(&mut o, "height", jv::num(2.0));
    }
    if shape == "own" {
        jv::set(&mut o, "outline", Value::Null);
        jv::set(&mut o, "form", "".into());
        jv::set(&mut o, "loops", Value::Array(Vec::new()));
        jv::set(&mut o, "depth", jv::num(1.5));
        jv::set(&mut o, "lean", jv::num(30.0));
        jv::set(&mut o, "open", false.into());
    }
    o
}

fn finite(v: Option<&Value>, lo: f64, hi: f64) -> bool {
    v.and_then(Value::as_f64).is_some_and(|x| x.is_finite() && x >= lo && x <= hi)
}

/// `ownLoopsOk(loops)`: at most one loop of 3 to 400 finite points, or empty.
pub fn own_loops_ok(loops: Option<&Value>) -> bool {
    let Some(a) = loops.and_then(Value::as_array) else { return false };
    if a.len() > 1 {
        return false;
    }
    a.iter().all(|l| {
        let Some(pts) = l.as_array() else { return false };
        (3..=OWN_POINTS).contains(&pts.len())
            && pts.iter().all(|p| p.as_array().is_some_and(|q| q.len() == 2 && finite(q.first(), -1e5, 1e5) && finite(q.get(1), -1e5, 1e5)))
    })
}

/// `formNumbersOk(f)`: true when the numbers of a form read from a file are in range.
pub fn form_numbers_ok(f: &Value) -> bool {
    let shape = jv::s(f, "shape");
    if shape == "knockout" {
        let tabs = f.get("tabs").and_then(Value::as_f64);
        let ok = tabs.is_some_and(|x| x.is_finite() && x.fract() == 0.0 && (1.0..=6.0).contains(&x))
            && finite(f.get("tabWidth"), 0.1, 1000.0)
            && finite(f.get("offset"), 0.01, 1000.0);
        if !ok {
            return false;
        }
    }
    if shape == "own" {
        let outline_ok = match f.get("outline") {
            Some(Value::Null) | Some(Value::String(_)) => true,
            _ => false,
        };
        let form_ok = f.get("form").and_then(Value::as_str).is_some_and(|s| js::len16(s) <= 40);
        let ok = finite(f.get("lean"), 5.0, 60.0)
            && f.get("open").is_some_and(Value::is_boolean)
            && own_loops_ok(f.get("loops"))
            && outline_ok
            && form_ok;
        if !ok {
            return false;
        }
    }
    FORM_SHAPES.contains(&shape)
        && finite(f.get("diameter"), 0.1, 1000.0)
        && finite(f.get("depth"), 0.01, 1000.0)
        && finite(f.get("top"), 0.0, 1000.0)
        && finite(f.get("length"), 0.1, 1000.0)
        && finite(f.get("width"), 0.1, 1000.0)
        && finite(f.get("height"), 0.01, 1000.0)
        && finite(f.get("angle"), -360.0, 360.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_defaults_and_checks_match_the_shapes() {
        let d = form_defaults("dimple", 1.0);
        assert_eq!(d.get("diameter").and_then(Value::as_f64), Some(8.0));
        let l = form_defaults("louver", 2.0);
        assert_eq!(l.get("height").and_then(Value::as_f64), Some(6.0));
        let k = form_defaults("knockout", 2.0);
        assert_eq!(k.get("tabs").and_then(Value::as_f64), Some(2.0));
        assert_eq!(k.get("offset").and_then(Value::as_f64), Some(1.0));
        let own = form_defaults("own", 1.0);
        assert!(own.get("loops").and_then(Value::as_array).is_some_and(|a| a.is_empty()));
        assert!(!form_numbers_ok(&jv::obj(vec![("shape", "dimple".into())])));
        let mut f = form_defaults("dimple", 1.0);
        jv::set(&mut f, "diameter", jv::num(8.0));
        assert!(form_numbers_ok(&f));
    }
}
