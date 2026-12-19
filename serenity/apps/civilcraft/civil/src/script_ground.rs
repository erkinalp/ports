//! The script ops of `ground-surface.js` (`ground.*`) for the call-script runner and tests.

use crate::geo::{P2, P3, read_p2, read_p2s, read_p3};
use crate::ground_surface::{self as gs, ContourOpts};
use crate::js::{J, arr, usize_of};
use crate::script::{Call, Registry, keep};
use crate::tin::{Breakline, ZPt};
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn opt_f(o: Option<&Value>, k: &str, d: f64) -> f64 {
    o.and_then(|o| o.get(k)).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}
fn read_pts(v: Option<&Value>) -> Vec<P3> {
    arr(v).iter().map(read_p3).collect()
}

fn opts_of(
    c: &Call,
    o: Option<&Value>,
) -> Result<(Vec<ZPt>, Vec<Breakline>, Option<Vec<P2>>, f64, f64, String, bool, f64, usize, f64), String> {
    let _ = c;
    let points: Vec<ZPt> = arr(o.and_then(|o| o.get("points"))).iter().filter_map(gs::read_zpt).collect();
    let breaklines: Vec<Breakline> = arr(o.and_then(|o| o.get("breaklines"))).iter().map(gs::read_breakline).collect();
    let boundary = o.and_then(|o| o.get("boundary")).filter(|b| b.is_array()).map(|b| read_p2s(Some(b)));
    let max_edge = opt_f(o, "maxEdge", 0.0);
    let spacing = opt_f(o, "spacing", 0.0);
    let mode = o.and_then(|o| o.get("mode")).and_then(Value::as_str).unwrap_or("nearest").to_string();
    let fix_flat = o.and_then(|o| o.get("fixFlat")).and_then(Value::as_bool).unwrap_or(false);
    let interval = opt_f(o, "interval", 0.0);
    let passes =
        o.and_then(|o| o.get("passes")).and_then(Value::as_f64).filter(|v| v.is_finite() && *v >= 0.0).and_then(usize_of).unwrap_or(3);
    let max_points = o.and_then(|o| o.get("maxPoints")).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(f64::INFINITY);
    Ok((points, breaklines, boundary, max_edge, spacing, mode, fix_flat, interval, passes, max_points))
}

pub fn handle(reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "ground.levelOf" => Some(Ok(gs::level_of(c.arg(0).unwrap_or(&Value::Null)).map_or(Value::Null, crate::js::jnum))),
        "ground.assignPick" => {
            let lines = arr(c.arg(0));
            let out = gs::assign_pick(lines, arr(c.arg(1)), c.num(2), c.num(3));
            Some(Ok(Value::Array(out)))
        }
        "ground.assignTyped" => {
            let lines = arr(c.arg(0));
            Some(Ok(Value::Array(gs::assign_typed(lines, c.arg(1)))))
        }
        "ground.checkContours" => {
            let lines = arr(c.arg(0)).to_vec();
            let o = c.arg(1);
            let interval = opt_f(o, "interval", 0.0);
            let base = opt_f(o, "base", 0.0);
            let tol = opt_f(o, "tol", 1e-6);
            let max_issues = o
                .and_then(|o| o.get("maxIssues"))
                .and_then(Value::as_f64)
                .filter(|v| v.is_finite() && *v >= 0.0)
                .and_then(usize_of)
                .unwrap_or(500);
            Some(Ok(Value::Array(gs::check_contours(&lines, interval, base, tol, max_issues))))
        }
        "ground.simplifyLine" => {
            let pts = read_pts(c.arg(0));
            Some(Ok(Value::Array(gs::simplify_line(&pts, c.num(1)).into_iter().map(|p| p.j()).collect())))
        }
        "ground.placeByTwoPoints" => {
            let a = read_p2(c.arg(0).unwrap_or(&Value::Null));
            let b = read_p2(c.arg(1).unwrap_or(&Value::Null));
            let a2 = read_p2(c.arg(2).unwrap_or(&Value::Null));
            let b2 = read_p2(c.arg(3).unwrap_or(&Value::Null));
            Some(Ok(match gs::place_by_two_points(a, b, a2, b2) {
                None => Value::Null,
                Some(pl) => {
                    let mut o = json!({ "k": pl.k, "rot": pl.rot, "tx": pl.tx, "ty": pl.ty });
                    if let Some(p) = c.arg(4) {
                        let q = pl.apply(read_p3(p));
                        if let Some(m) = o.as_object_mut() {
                            m.insert("apply".into(), q.j());
                        }
                    }
                    o
                }
            }))
        }
        "ground.fixFlatTriangles" => {
            let name = c.str(0);
            let Some(s) = reg.get::<crate::tin::Surface>(name) else {
                return Some(Err(format!("ground.fixFlatTriangles: no surface {name}")));
            };
            let o = c.arg(1);
            let interval = opt_f(o, "interval", 0.0);
            let constrained: Option<Vec<[u32; 2]>> = o.and_then(|o| o.get("constrained")).map(|v| {
                arr(Some(v))
                    .iter()
                    .filter_map(|e| {
                        let a = usize::try_from(e.get(0)?.as_u64()?).ok()?;
                        let b = usize::try_from(e.get(1)?.as_u64()?).ok()?;
                        Some([u32::try_from(a).ok()?, u32::try_from(b).ok()?])
                    })
                    .collect()
            });
            let out = gs::fix_flat_triangles(s, interval, constrained.as_deref());
            Some(Ok(Value::Array(out.into_iter().map(|p| p.j()).collect())))
        }
        "ground.buildGround" => {
            let o = c.arg(0);
            let args = match opts_of(c, o) {
                Ok(a) => a,
                Err(e) => return Some(Err(e)),
            };
            let (points, breaklines, boundary, max_edge, spacing, mode, fix_flat, interval, passes, max_points) = args;
            match gs::build_ground(
                &points,
                &breaklines,
                boundary.as_deref(),
                max_edge,
                spacing,
                &mode,
                fix_flat,
                interval,
                passes,
                max_points,
            ) {
                Ok(g) => {
                    let j = g.j();
                    if let Some(s) = g.built.surface {
                        keep(reg, c, s);
                    }
                    Some(Ok(j))
                }
                Err(e) => Some(Err(e)),
            }
        }
        "ground.groundFromContours" => {
            let lines = arr(c.arg(0)).to_vec();
            let o = c.arg(1);
            let interval = opt_f(o, "interval", 0.0);
            let base = opt_f(o, "base", 0.0);
            let simplify = opt_f(o, "simplify", 0.0);
            let drop_crossing = o.and_then(|o| o.get("dropCrossing")).and_then(Value::as_bool).unwrap_or(false);
            let fix_flat = o.and_then(|o| o.get("fixFlat")).and_then(Value::as_bool).unwrap_or(interval > 0.0);
            let boundary = o.and_then(|o| o.get("boundary")).filter(|b| b.is_array()).map(|b| read_p2s(Some(b)));
            let max_edge = opt_f(o, "maxEdge", 0.0);
            let extra_points: Vec<ZPt> = arr(o.and_then(|o| o.get("extraPoints"))).iter().filter_map(gs::read_zpt).collect();
            let opts = ContourOpts { interval, base, simplify, drop_crossing, fix_flat, boundary, max_edge, extra_points };
            match gs::ground_from_contours(&lines, &opts) {
                Ok(g) => {
                    let j = g.j();
                    if let Some(s) = g.ground.built.surface {
                        keep(reg, c, s);
                    }
                    Some(Ok(j))
                }
                Err(e) => Some(Err(e)),
            }
        }
        _ => None,
    }
}
