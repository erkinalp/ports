//! The script ops of `terrains.js` (`tn.*`) and the terrain objects' cleaning (`to.*`).

use crate::geo::P3;
use crate::js::{arr, string_of};
use crate::points::Pt;
use crate::script::{Call, Registry, keep};
use crate::terrain_objects as to;
use crate::terrains as tn;
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn pts(v: Option<&Value>) -> Vec<Pt> {
    arr(v)
        .iter()
        .map(|p| Pt {
            n: string_of(p.get("n")),
            x: p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
            y: p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
            z: p.get("z").and_then(Value::as_f64),
            d: String::new(),
            blk: None,
        })
        .collect()
}
fn rings(v: Option<&Value>) -> Vec<Vec<P3>> {
    arr(v)
        .iter()
        .map(|r| {
            arr(Some(r))
                .iter()
                .map(|p| P3 { x: crate::js::numf(p.get("x")), y: crate::js::numf(p.get("y")), z: crate::js::numf(p.get("z")) })
                .collect()
        })
        .collect()
}

pub fn handle(_reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "tn.cleanTerrain" => Some(Ok(tn::clean_terrain(c.arg(0)).unwrap_or(Value::Null))),
        "tn.terrainData" => {
            let t = c.arg(0).cloned().unwrap_or(Value::Null);
            let feats = arr(c.arg(1)).to_vec();
            let p = pts(c.arg(2));
            let units = c.arg(3).and_then(Value::as_str).unwrap_or("ft");
            Some(Ok(tn::terrain_data(&t, &feats, &p, units)))
        }
        "tn.buildTerrain" => {
            let t = c.arg(0).cloned().unwrap_or(Value::Null);
            let feats = arr(c.arg(1)).to_vec();
            let p = pts(c.arg(2));
            let units = c.arg(3).and_then(Value::as_str).unwrap_or("ft");
            let b = tn::build_terrain(&t, &feats, &p, units);
            let j = b.j();
            if let Some(s) = b.surface {
                keep(_reg, c, s);
            }
            Some(Ok(j))
        }
        "tn.clipRuns" => {
            let pts: Vec<P3> = arr(c.arg(0))
                .iter()
                .map(|p| P3 { x: crate::js::numf(p.get("x")), y: crate::js::numf(p.get("y")), z: crate::js::numf(p.get("z")) })
                .collect();
            let rs = rings(c.arg(1));
            let keep_ring = c.arg(2).filter(|v| v.is_array()).map(|v| rings(Some(v)));
            let keep: Box<dyn Fn(f64, f64) -> bool> = match keep_ring {
                Some(kr) => {
                    let poly: Vec<crate::geo::P2> =
                        kr.first().map(|r| r.iter().map(|p| crate::geo::P2 { x: p.x, y: p.y }).collect()).unwrap_or_default();
                    Box::new(move |x, y| crate::massing::in_poly(x, y, &poly))
                }
                None => Box::new(|_, _| true),
            };
            let back = c.arg(3).and_then(Value::as_f64).unwrap_or(0.0);
            let out = tn::clip_runs(&pts, &rs, keep.as_ref(), back);
            Some(Ok(Value::Array(
                out.into_iter().map(|r| Value::Array(r.into_iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect())).collect(),
            )))
        }
        "tn.terrainDeps" => {
            let st = c.arg(0).cloned().unwrap_or(Value::Null);
            let pv = c.arg(1).and_then(Value::as_u64).unwrap_or(0);
            Some(Ok(Value::String(tn::terrain_deps(&st, pv))))
        }
        "tn.cleanObjects" => Some(Ok(Value::Array(to::clean_objects(c.arg(0), to::MAX_OBJECTS)))),
        _ => None,
    }
}
