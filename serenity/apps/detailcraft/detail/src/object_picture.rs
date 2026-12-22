//! object-picture.js (0.12 PO.3, My objects): the engine part — a Library object's plan entities (line, circle, arc in
//! degrees, poly with bulges) sampled to strokes and their plan bounds. The canvas drawing (`objectPicture`) needs a
//! document and waits for the host.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::needless_range_loop)]

use serde_json::{Value, json};
use std::f64::consts::PI;

fn fin(v: Option<&Value>) -> Option<f64> {
    let x = v.and_then(Value::as_f64)?;
    if x.is_finite() { Some(x) } else { None }
}
fn arc(cx: f64, cy: f64, r: f64, a0: f64, a1: f64) -> Vec<[f64; 2]> {
    let n = 4.0f64.max((a1 - a0).abs() / (PI / 36.0));
    let n = n.ceil() as i64;
    let n = if n < 4 { 4 } else { n };
    let mut p = Vec::with_capacity((n + 1) as usize);
    for i in 0..=n {
        let a = a0 + (a1 - a0) * i as f64 / n as f64;
        p.push([cx + r * a.cos(), cy + r * a.sin()]);
    }
    p
}
/// One entity as polylines of [x, y] points (arcs sampled every few degrees).
pub fn strokes(e: &Value) -> Vec<Vec<[f64; 2]>> {
    let mut out: Vec<Vec<[f64; 2]>> = Vec::new();
    let Some(o) = e.as_object() else { return out };
    let ty = e.get("type").and_then(Value::as_str).unwrap_or("");
    match ty {
        "line" => {
            if let (Some(x1), Some(y1), Some(x2), Some(y2)) = (fin(o.get("x1")), fin(o.get("y1")), fin(o.get("x2")), fin(o.get("y2"))) {
                out.push(vec![[x1, y1], [x2, y2]]);
            }
        }
        "circle" => {
            if let (Some(x), Some(y), Some(r)) = (fin(o.get("x")), fin(o.get("y")), fin(o.get("r"))) {
                if r > 0.0 {
                    out.push(arc(x, y, r, 0.0, 2.0 * PI));
                }
            }
        }
        "arc" => {
            if let (Some(x), Some(y), Some(r), Some(a0), Some(a1)) =
                (fin(o.get("x")), fin(o.get("y")), fin(o.get("r")), fin(o.get("a0")), fin(o.get("a1")))
            {
                if r > 0.0 {
                    let mut a1r = a1 * PI / 180.0;
                    let a0r = a0 * PI / 180.0;
                    while a1r <= a0r {
                        a1r += 2.0 * PI;
                    }
                    out.push(arc(x, y, r, a0r, a1r));
                }
            }
        }
        "poly" => {
            if let Some(arr) = e.get("pts").and_then(Value::as_array) {
                let pts: Vec<([f64; 2], f64)> = arr
                    .iter()
                    .filter_map(|p| {
                        let a = p.as_array()?;
                        let x = fin(a.first())?;
                        let y = fin(a.get(1))?;
                        let b = fin(a.get(2)).unwrap_or(0.0);
                        Some(([x, y], b))
                    })
                    .collect();
                let closed = e.get("closed").is_some_and(|v| match v {
                    Value::Bool(b) => *b,
                    Value::Null => false,
                    Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
                    Value::String(s) => !s.is_empty(),
                    _ => true,
                });
                let n = if closed { pts.len() } else { pts.len().saturating_sub(1) };
                let mut run: Vec<[f64; 2]> = Vec::new();
                if !pts.is_empty() {
                    run.push(pts[0].0);
                }
                for i in 0..n {
                    let (p, b) = pts[i];
                    let q = pts[(i + 1) % pts.len()].0;
                    // a bulge b = tan(angle / 4) on the segment's start point
                    if b != 0.0 {
                        let ang = 4.0 * b.atan();
                        let ch = (q[0] - p[0]).hypot(q[1] - p[1]);
                        if ch > 0.0 && ang.abs() > 1e-9 {
                            let r = ch / (2.0 * (ang.abs() / 2.0).sin());
                            let (mx, my) = ((p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0);
                            let h = r * (ang / 2.0).cos();
                            let nx = -(q[1] - p[1]) / ch;
                            let ny = (q[0] - p[0]) / ch;
                            let sg = if ang >= 0.0 { 1.0 } else { -1.0 };
                            let (cx, cy) = (mx + nx * h * sg, my + ny * h * sg);
                            let a0 = (p[1] - cy).atan2(p[0] - cx);
                            let n2 = (4.0f64).max((ang.abs() / (PI / 36.0)).ceil()) as i64;
                            let n2 = if n2 < 4 { 4 } else { n2 };
                            for k in 1..=n2 {
                                let a = a0 + ang * k as f64 / n2 as f64;
                                run.push([cx + r * a.cos(), cy + r * a.sin()]);
                            }
                            continue;
                        }
                    }
                    run.push(q);
                }
                if run.len() > 1 {
                    out.push(run);
                }
            }
        }
        _ => {}
    }
    out
}
/// `itemPlanBounds(item)`: `{ minX, minY, maxX, maxY }` of the plan's strokes, or null when there is no extent.
pub fn item_plan_bounds(item: &Value) -> Value {
    let ents: Vec<Value> = item
        .get("plan")
        .and_then(|p| p.get("entities"))
        .and_then(Value::as_array)
        .map(|a| a.iter().take(20_000).cloned().collect())
        .unwrap_or_default();
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for e in &ents {
        for s in strokes(e) {
            for [x, y] in s {
                if x < min_x {
                    min_x = x;
                }
                if x > max_x {
                    max_x = x;
                }
                if y < min_y {
                    min_y = y;
                }
                if y > max_y {
                    max_y = y;
                }
            }
        }
    }
    if min_x.is_finite() && max_x - min_x + (max_y - min_y) > 0.0 {
        json!({ "minX": min_x, "minY": min_y, "maxX": max_x, "maxY": max_y })
    } else {
        Value::Null
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }

    #[test]
    fn object_picture_oracle() {
        // oracle: node on app/object-picture.js itemPlanBounds
        let item = json!({ "plan": { "entities": [
            { "type": "line", "x1": 0, "y1": 0, "x2": 100, "y2": 50 },
            { "type": "circle", "x": 50, "y": 20, "r": 10 },
            { "type": "arc", "x": 0, "y": 0, "r": 20, "a0": 0, "a1": 90 },
            { "type": "arc", "x": 10, "y": 10, "r": 5, "a0": 350, "a1": 10 },
            { "type": "poly", "closed": true, "pts": [[-30, -10], [40, -20, 0.5], [60, 30], [-5, 25, -0.3]] },
            { "type": "poly", "closed": false, "pts": [[200, 100], [220, 130]] },
            { "type": "poly", "closed": false, "pts": [[1, 1]] },
            { "type": "line", "x1": 0, "y1": 0, "x2": null, "y2": 5 },
            { "type": "text", "x": 500, "y": 500 },
            null, 5
        ] } });
        assert_eq!(item_plan_bounds(&item), json!({ "minX": -30.0, "minY": -20.0, "maxX": 220.0, "maxY": 130.0 }));
        assert_eq!(item_plan_bounds(&json!({ "plan": { "entities": [] } })), Value::Null);
        assert_eq!(item_plan_bounds(&Value::Null), Value::Null);
        assert_eq!(
            item_plan_bounds(&json!({ "plan": { "entities": [{ "type": "poly", "closed": false, "pts": [[5, 5]] }] } })),
            Value::Null
        );
        let b3 =
            item_plan_bounds(&json!({ "plan": { "entities": [{ "type": "poly", "closed": true, "pts": [[0, 0], [10, 0, 0.0000001]] }] } }));
        rel(b3["minX"].as_f64().unwrap_or(0.0), -1.3885435024008075e-9, 1e-14);
        rel(b3["minY"].as_f64().unwrap_or(0.0), 0.0, 1e-14);
        rel(b3["maxX"].as_f64().unwrap_or(0.0), 10.0, 1e-12);
        rel(b3["maxY"].as_f64().unwrap_or(0.0), 4.991888999938965e-7, 1e-13);
        // stroke sampling counts and endpoints
        let c = strokes(&json!({ "type": "circle", "x": 0, "y": 0, "r": 10 }));
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].len(), 73);
        rel(c[0][0][0], 10.0, 1e-12);
        rel(c[0][0][1], 0.0, 1e-12);
        let a = strokes(&json!({ "type": "arc", "x": 0, "y": 0, "r": 20, "a0": 0, "a1": 90 }));
        assert_eq!(a[0].len(), 19);
        rel(a[0][0][0], 20.0, 1e-12);
        rel(a[0][18][0], 0.0, 1e-11);
        rel(a[0][18][1], 20.0, 1e-11);
        let wrapped = strokes(&json!({ "type": "arc", "x": 0, "y": 0, "r": 5, "a0": 350, "a1": 10 }));
        assert_eq!(wrapped[0].len(), 6);
        assert_eq!(strokes(&json!({ "type": "line", "x1": 0, "y1": 0, "x2": 1, "y2": 2 })).len(), 1);
        assert_eq!(strokes(&json!({ "type": "line", "x1": 0, "y1": 0, "x2": "x", "y2": 2 })).len(), 0);
        assert_eq!(strokes(&json!({ "type": "circle", "x": 0, "y": 0, "r": 0 })).len(), 0);
        assert_eq!(strokes(&Value::Null).len(), 0);
        // the two-point open poly is one stroke; the one-point one none
        assert_eq!(strokes(&json!({ "type": "poly", "closed": false, "pts": [[200, 100], [220, 130]] })).len(), 1);
        assert_eq!(strokes(&json!({ "type": "poly", "closed": false, "pts": [[1, 1]] })).len(), 0);
    }
}
