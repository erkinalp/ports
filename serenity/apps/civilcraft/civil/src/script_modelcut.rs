//! The script ops of `model-cut.js` (`mc.*`): the pure helpers (template bands, band segments, line crossings, element
//! detail, CSV). `modelCut` itself awaits its project objects; see docs/gaps.md.

use crate::geo::P2;
use crate::js::arr;
use crate::model_cut as mc;
use crate::script::{Call, Registry};
use crate::sections::OZ;
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn pts(v: Option<&Value>) -> Vec<P2> {
    arr(v).iter().map(|p| P2 { x: crate::js::numf(p.get("x")), y: crate::js::numf(p.get("y")) }).collect()
}

pub fn handle(_reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "mc.lineCrossings" => {
            let line = pts(c.arg(0));
            let p = pts(c.arg(1));
            let closed = c.arg(2).and_then(Value::as_bool).unwrap_or(false);
            Some(Ok(Value::Array(mc::line_crossings(&line, &p, closed))))
        }
        "mc.templateBands" => {
            let runs: Vec<Vec<OZ>> = arr(c.arg(0))
                .iter()
                .map(|r| arr(Some(r)).iter().map(|p| OZ { o: crate::js::numf(p.get("o")), z: crate::js::numf(p.get("z")) }).collect())
                .collect();
            let spans: Vec<[f64; 2]> = arr(c.arg(1))
                .iter()
                .map(|s| [s.get(0).and_then(Value::as_f64).unwrap_or(f64::NAN), s.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN)])
                .collect();
            let layers = arr(c.arg(2)).to_vec();
            Some(Ok(Value::Array(mc::template_bands(&runs, &spans, &layers))))
        }
        "mc.bandSegments" => {
            let bands = arr(c.arg(0)).to_vec();
            let tag = c.arg(1).and_then(Value::as_str).unwrap_or("");
            Some(Ok(Value::Array(mc::band_segments(&bands, tag))))
        }
        "mc.elementDetail" => {
            let e = c.arg(0).cloned().unwrap_or(Value::Null);
            let units = c.arg(1).and_then(|o| o.get("units")).and_then(Value::as_str).unwrap_or("ft");
            Some(Ok(Value::String(mc::element_detail(&e, units))))
        }
        "mc.modelCutCsv" => {
            let sec = c.arg(0).cloned().unwrap_or(Value::Null);
            let units = c.arg(1).and_then(|o| o.get("units")).and_then(Value::as_str).unwrap_or("ft");
            Some(Ok(Value::String(mc::model_cut_csv(&sec, units))))
        }
        "mc.bandColors" => Some(Ok(json!(mc::BAND_COLORS))),
        _ => None,
    }
}
