//! The script ops of `gridding.js` (`grid.*`): the methods list, `gridSurface` and the hand-worked `estCokriging`.

use crate::geo::{P2, P3};
use crate::gridding as g;
use crate::js::arr;
use crate::script::{Call, Registry};
use crate::tin::{Bounds, Surface};
use serde_json::{Value, json};

type R = Option<Result<Value, String>>;

fn points(v: Option<&Value>) -> Vec<g::GridPoint> {
    arr(v)
        .iter()
        .map(|p| g::GridPoint {
            x: p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
            y: p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
            z: p.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN),
            v: p.get("v").and_then(Value::as_f64).filter(|v| v.is_finite()),
        })
        .collect()
}

fn opt_f(o: Option<&Value>, k: &str) -> f64 {
    o.and_then(|o| o.get(k)).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(f64::NAN)
}

fn line_pts(v: Option<&Value>) -> Vec<Vec<P3>> {
    arr(v)
        .iter()
        .map(|l| {
            arr(Some(l))
                .iter()
                .map(|p| P3 {
                    x: p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
                    y: p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
                    z: p.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN),
                })
                .collect()
        })
        .collect()
}

pub fn handle(reg: &mut Registry, c: &Call) -> R {
    match c.op {
        "grid.methods" => {
            let list: Vec<Value> = g::METHODS
                .iter()
                .map(|m| {
                    let mut o = serde_json::Map::new();
                    o.insert("key".into(), Value::String(m.key.into()));
                    o.insert("exact".into(), Value::Bool(m.exact));
                    o.insert("local".into(), Value::Bool(m.local));
                    if let Some(k) = m.metric {
                        o.insert("metric".into(), Value::String(k.into()));
                    }
                    Value::Object(o)
                })
                .collect();
            Some(Ok(Value::Array(list)))
        }
        "grid.gridSurface" => {
            let pts = points(c.arg(0));
            let o = c.arg(1);
            let areas: Vec<g::GridArea> = arr(o.and_then(|o| o.get("areas"))).iter().filter_map(g::area_of).collect();
            let boundary: Option<Vec<P2>> = o.and_then(|o| o.get("boundary")).and_then(Value::as_array).map(|b| {
                b.iter()
                    .filter_map(|q| {
                        let x = q.get("x").and_then(Value::as_f64)?;
                        let y = q.get("y").and_then(Value::as_f64)?;
                        Some(P2 { x, y })
                    })
                    .collect()
            });
            let base_name = o.and_then(|o| o.get("baseSurface")).and_then(Value::as_str).unwrap_or("");
            let base: Option<&Surface> = if base_name.is_empty() { None } else { reg.get::<Surface>(base_name) };
            let fixed = o.and_then(|o| o.get("fixedGrid")).and_then(Value::as_object).map(|fg| g::FixedGrid {
                nx: fg.get("nx").and_then(Value::as_f64).and_then(crate::js::usize_of).unwrap_or(2).max(2),
                ny: fg.get("ny").and_then(Value::as_f64).and_then(crate::js::usize_of).unwrap_or(2).max(2),
                x0: fg.get("x0").and_then(Value::as_f64).unwrap_or(f64::NAN),
                y0: fg.get("y0").and_then(Value::as_f64).unwrap_or(f64::NAN),
                step: fg.get("step").and_then(Value::as_f64).unwrap_or(f64::NAN),
            });
            let opts = g::GridOpts {
                method: o.and_then(|o| o.get("method")).and_then(Value::as_str).unwrap_or("").to_string(),
                step: opt_f(o, "step"),
                power: opt_f(o, "power"),
                order: opt_f(o, "order"),
                radius: opt_f(o, "radius"),
                neighbours: opt_f(o, "neighbours"),
                max_nodes: opt_f(o, "maxNodes"),
                abos_q: opt_f(o, "abosQ"),
                abos_accuracy: opt_f(o, "abosAccuracy"),
                abos_les: o.and_then(|o| o.get("abosLes")).and_then(Value::as_bool).unwrap_or(false),
                lines: line_pts(o.and_then(|o| o.get("lines"))),
                boundary,
                areas,
                base_surface: base,
                fixed_grid: fixed,
                raw_only: o.and_then(|o| o.get("rawOnly")).and_then(Value::as_bool).unwrap_or(false),
                mask: None,
            };
            let r = g::grid_surface(&pts, &opts);
            Some(Ok(r.to_value()))
        }
        "grid.estCokriging" => {
            let p = points(c.arg(0));
            let o = c.arg(1);
            let second: Vec<g::SecondPt> = arr(o.and_then(|o| o.get("second")))
                .iter()
                .map(|q| g::SecondPt {
                    x: q.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
                    y: q.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
                    v: q.get("v").and_then(Value::as_f64).unwrap_or(f64::NAN),
                })
                .collect();
            let both: Vec<g::BothPt> = arr(o.and_then(|o| o.get("both")))
                .iter()
                .map(|q| g::BothPt {
                    x: q.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN),
                    y: q.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN),
                    z: q.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN),
                    v: q.get("v").and_then(Value::as_f64).unwrap_or(f64::NAN),
                })
                .collect();
            let model = o.and_then(|o| o.get("model")).and_then(|m| {
                Some(g::CokModel {
                    range: m.get("range")?.as_f64()?,
                    b11: m.get("b11")?.as_f64()?,
                    b22: m.get("b22")?.as_f64()?,
                    rho: m.get("rho")?.as_f64()?,
                })
            });
            let b = o.and_then(|o| o.get("bounds"));
            let bounds = Bounds {
                min_x: b.and_then(|b| b.get("minX")).and_then(Value::as_f64).unwrap_or(f64::NAN),
                min_y: b.and_then(|b| b.get("minY")).and_then(Value::as_f64).unwrap_or(f64::NAN),
                max_x: b.and_then(|b| b.get("maxX")).and_then(Value::as_f64).unwrap_or(f64::NAN),
                max_y: b.and_then(|b| b.get("maxY")).and_then(Value::as_f64).unwrap_or(f64::NAN),
            };
            let pxy: Vec<P2> = p.iter().map(|q| P2 { x: q.x, y: q.y }).collect();
            let ix = g::make_index(&pxy, bounds);
            let co = g::CokOpts { second, both, model, neighbours: opt_f(o, "neighbours") };
            let mut notes: Vec<Value> = Vec::new();
            let Some(f) = g::est_cokriging(&p, &ix, &co, opt_f(o, "spacing"), &mut notes, bounds) else {
                return Some(Ok(Value::Null));
            };
            let (z, sigma) = f(c.num(2), c.num(3));
            Some(Ok(json!({ "z": crate::js::jnum(z), "sigma": crate::js::jnum(sigma), "notes": notes })))
        }
        _ => None,
    }
}
