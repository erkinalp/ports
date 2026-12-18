//! The script ops of `surface-merge.js` (`sm.*`): the pure merge record, order, clip selection helpers, geometry and
//! ownership. `clipPatch` and the grading / project integration await their modules.

use crate::geo::{P2, PZ};
use crate::js::{arr, jnum, numf};
use crate::script::{Call, Registry};
use crate::surface_merge as sm;
use crate::tin::Surface;
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn p2(v: Option<&Value>) -> Vec<P2> {
    arr(v).iter().map(|p| P2 { x: numf(p.get("x")), y: numf(p.get("y")) }).collect()
}
fn p2s(v: Option<&Value>) -> Vec<Vec<P2>> {
    arr(v).iter().map(|r| p2(Some(r))).collect()
}
fn pz(v: Option<&Value>) -> Vec<PZ> {
    arr(v)
        .iter()
        .map(|p| PZ { x: numf(p.get("x")), y: numf(p.get("y")), z: p.get("z").and_then(Value::as_f64).filter(|z| z.is_finite()) })
        .collect()
}
fn pz_json(run: &[PZ]) -> Value {
    Value::Array(run.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect())
}

pub fn handle(reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "sm.cleanMerge" => Some(Ok(sm::clean_merge(c.raw(0)).unwrap_or(Value::Null))),
        "sm.cleanAreaGrid" => Some(Ok(sm::clean_area_grid(c.raw(0)).unwrap_or(Value::Null))),
        "sm.areaMethods" => Some(Ok(json!(sm::AREA_METHODS))),
        "sm.orderOf" => {
            let merge = c.arg(0).cloned().unwrap_or(Value::Null);
            Some(Ok(jnum(sm::order_of(&merge, c.str(1)))))
        }
        "sm.sortItems" => {
            let items = arr(c.arg(0)).to_vec();
            let merge = c.arg(1).cloned().unwrap_or(Value::Null);
            Some(Ok(Value::Array(sm::sort_items(&items, &merge))))
        }
        "sm.keyhole" => {
            let rings = p2s(c.arg(0));
            Some(Ok(Value::Array(sm::keyhole(&rings).iter().map(|p| json!({ "x": p.x, "y": p.y })).collect())))
        }
        "sm.edgesNoWalls" => {
            let name = c.str(0);
            let Some(s) = reg.get::<Surface>(name) else { return Some(Err(format!("sm.edgesNoWalls: no surface {name}"))) };
            let wall = c.arg(1).and_then(Value::as_f64).unwrap_or(0.03);
            Some(Ok(json!(sm::edges_no_walls(s, wall))))
        }
        "sm.visibleRuns" => {
            let pts = pz(c.arg(0));
            let closed = c.arg(1).and_then(Value::as_bool).unwrap_or(false);
            let o = c.arg(2);
            let own = o.and_then(|o| o.get("own")).and_then(Value::as_array).map(|a| p2s(Some(&Value::Array(a.clone()))));
            let later = p2s(o.and_then(|o| o.get("later")));
            let runs = sm::visible_runs(&pts, closed, own.as_deref(), &later);
            Some(Ok(Value::Array(runs.iter().map(|r| pz_json(r)).collect())))
        }
        "sm.clipBreaklines" => {
            let pt = c.arg(0).cloned().unwrap_or(Value::Null);
            let cl = c.arg(1);
            let clip = sm::Clips {
                keep: p2s(cl.and_then(|c| c.get("keep"))),
                out: p2s(cl.and_then(|c| c.get("out"))),
                ids: arr(cl.and_then(|c| c.get("ids"))).iter().map(|v| crate::js::string_of(Some(v))).collect(),
            };
            Some(Ok(sm::clip_breaklines(&pt, &clip)))
        }
        "sm.owned" => {
            let regions: Vec<Option<Vec<P2>>> = arr(c.arg(0)).iter().map(|r| if r.is_null() { None } else { Some(p2(Some(r))) }).collect();
            let owners: Vec<usize> = arr(c.arg(1))
                .iter()
                .map(|v| v.as_f64().filter(|x| *x >= 0.0).and_then(crate::js::usize_of).unwrap_or(usize::MAX))
                .collect();
            let i = c.arg(2).and_then(Value::as_f64).filter(|x| *x >= 0.0).and_then(crate::js::usize_of).unwrap_or(usize::MAX);
            let listed: Vec<bool> = arr(c.arg(3)).iter().map(|v| crate::js::truthy(Some(v))).collect();
            let o = sm::owned(&regions, &owners, i, &|k| listed.get(k).copied().unwrap_or(false));
            Some(Ok(o.j()))
        }
        _ => None,
    }
}
