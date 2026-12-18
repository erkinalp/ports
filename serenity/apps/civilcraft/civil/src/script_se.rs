//! The script ops of `surface-edit.js` (`se.*`) for the call-script runner.

use crate::geo::{P2, read_p2s};
use crate::js::{J, arr};
use crate::script::{Call, Registry, keep};
use crate::surface_edit as se;
use crate::tin::{Breakline, ZPt};
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn pts(v: Option<&Value>) -> Vec<P2> {
    read_p2s(v)
}
fn pts_json(p: &[P2]) -> Value {
    Value::Array(p.iter().map(|q| q.j()).collect())
}

pub fn handle(reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "se.isSimple" => Some(Ok(Value::Bool(se::is_simple(&pts(c.arg(0)))))),
        "se.nearestSide" => Some(Ok(se::nearest_side(&pts(c.arg(0)), c.num(1), c.num(2)).unwrap_or(Value::Null))),
        "se.insertVertex" => {
            Some(Ok(pts_json(&se::insert_vertex(&pts(c.arg(0)), c.num(1), c.arg(2).and_then(Value::as_f64).unwrap_or(0.5)))))
        }
        "se.moveVertex" => {
            let i = c.arg(1).and_then(Value::as_f64).filter(|v| *v >= 0.0).and_then(crate::js::usize_of).unwrap_or(usize::MAX);
            Some(Ok(se::move_vertex(&pts(c.arg(0)), i, c.num(2), c.num(3)).map_or(Value::Null, |p| pts_json(&p))))
        }
        "se.removeVertex" => {
            let i = c.arg(1).and_then(Value::as_f64).filter(|v| *v >= 0.0).and_then(crate::js::usize_of).unwrap_or(usize::MAX);
            Some(Ok(se::remove_vertex(&pts(c.arg(0)), i).map_or(Value::Null, |p| pts_json(&p))))
        }
        "se.cleanEdits" => Some(Ok(Value::Array(se::clean_edits(c.arg(0))))),
        "se.triangleAt" => {
            let name = c.str(0);
            let Some(s) = reg.get::<crate::tin::Surface>(name) else { return Some(Err(format!("se.triangleAt: no surface {name}"))) };
            Some(Ok(se::triangle_at(s, c.num(1), c.num(2)).unwrap_or(Value::Null)))
        }
        "se.nearestVertex" => {
            let name = c.str(0);
            let Some(s) = reg.get::<crate::tin::Surface>(name) else { return Some(Err(format!("se.nearestVertex: no surface {name}"))) };
            Some(Ok(se::nearest_vertex(s, c.num(1), c.num(2), c.arg(3).and_then(Value::as_f64).unwrap_or(0.0)).unwrap_or(Value::Null)))
        }
        "se.flipAt" => {
            let name = c.str(0);
            let Some(s) = reg.get::<crate::tin::Surface>(name) else { return Some(Err(format!("se.flipAt: no surface {name}"))) };
            Some(Ok(se::flip_at(s, c.num(1), c.num(2))))
        }
        "se.crossedBy" => {
            let name = c.str(0);
            let Some(s) = reg.get::<crate::tin::Surface>(name) else { return Some(Err(format!("se.crossedBy: no surface {name}"))) };
            Some(Ok(json!(se::crossed_by(s, &pts(c.arg(1))))))
        }
        "se.buildEdited" => {
            let o = c.arg(0);
            let points: Vec<ZPt> = arr(o.and_then(|o| o.get("points"))).iter().filter_map(crate::ground_surface::read_zpt).collect();
            let breaklines: Vec<Breakline> =
                arr(o.and_then(|o| o.get("breaklines"))).iter().map(crate::ground_surface::read_breakline).collect();
            let boundary = o.and_then(|o| o.get("boundary")).filter(|b| b.is_array()).map(|b| read_p2s(Some(b)));
            let max_edge = o.and_then(|o| o.get("maxEdge")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0);
            let edits = se::clean_edits(c.arg(1));
            let b = se::build_edited(&points, &breaklines, boundary.as_deref(), max_edge, &edits);
            let j = crate::script_ops::built_json(&b);
            if let Some(s) = b.surface {
                keep(reg, c, s);
            }
            Some(Ok(j))
        }
        "se.editTin" => {
            let name = c.str(0);
            let Some(s) = reg.get::<crate::tin::Surface>(name).cloned() else { return Some(Err(format!("se.editTin: no surface {name}"))) };
            let edits = se::clean_edits(c.arg(1));
            let built = crate::tin::Built { surface: Some(s), report: Default::default() };
            let b = se::edit_tin(built, &edits);
            let j = crate::script_ops::built_json(&b);
            if let Some(s) = b.surface {
                keep(reg, c, s);
            }
            Some(Ok(j))
        }
        _ => None,
    }
}
