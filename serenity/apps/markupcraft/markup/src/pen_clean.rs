//! `pen-clean.js` — pen markups become precise ones (MarkupCraft 0.8 EG.55). DOM-free; the geometry is
//! `stroke-clean.js` ([`crate::sketch`]). A freehand pen markup is a list of points; the cleaner says what it was
//! meant to be, and this file turns that into the markup type that says it: line, ellipse, rectangle, arc, polyline
//! or polygon. The strokes of one go are also pulled onto each other's loose ends.
//!
//!   fields_for(entity) → the markup fields ({type, pts | rect}) or null (keep the pen)
//!   clean_pens(markups, opts) → { changes: [{ id, add: fields, kind, joined }], skipped: n }
//!     the pen markups to clean (others, locked ones and one-point scribbles are skipped); the caller removes each
//!     pen markup and adds `add` (same sheet, layer, style, author, status) in one undo step.

use crate::sketch::{Opt, clean_sketch};
use serde_json::{Map, Value, json};

/// The fields of the markup that says what this cleaned entity is, or null (keep the pen).
pub fn fields_for(e: &Value) -> Value {
    let ty = e.get("type").and_then(Value::as_str).unwrap_or("");
    match ty {
        "line" => {
            let x1 = e.get("x1").and_then(Value::as_f64).unwrap_or(0.0);
            let y1 = e.get("y1").and_then(Value::as_f64).unwrap_or(0.0);
            let x2 = e.get("x2").and_then(Value::as_f64).unwrap_or(0.0);
            let y2 = e.get("y2").and_then(Value::as_f64).unwrap_or(0.0);
            return json!({ "type": "line", "pts": [[x1, y1], [x2, y2]] });
        }
        "circle" => {
            let (cx, cy, r) = (
                e.get("cx").and_then(Value::as_f64).unwrap_or(0.0),
                e.get("cy").and_then(Value::as_f64).unwrap_or(0.0),
                e.get("r").and_then(Value::as_f64).unwrap_or(0.0),
            );
            return json!({ "type": "ellipse", "rect": [cx - r, cy - r, cx + r, cy + r] });
        }
        "arc" => {
            let (cx, cy, r) = (
                e.get("cx").and_then(Value::as_f64).unwrap_or(0.0),
                e.get("cy").and_then(Value::as_f64).unwrap_or(0.0),
                e.get("r").and_then(Value::as_f64).unwrap_or(0.0),
            );
            let a0 = e.get("a0").and_then(Value::as_f64).unwrap_or(0.0);
            let mut sweep = e.get("a1").and_then(Value::as_f64).unwrap_or(0.0) - a0;
            if sweep <= 0.0 {
                sweep += std::f64::consts::PI * 2.0;
            }
            let at = |a: f64| -> Vec<f64> { vec![cx + r * a.cos(), cy + r * a.sin()] };
            return json!({ "type": "arc", "pts": [at(a0), at(a0 + sweep / 2.0), at(a0 + sweep)] });
        }
        "poly" => {
            let closed = e.get("closed").and_then(Value::as_bool).unwrap_or(false);
            let pts: Vec<(f64, f64)> = e
                .get("pts")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|p| Some((p.get("x")?.as_f64()?, p.get("y")?.as_f64()?))).collect())
                .unwrap_or_default();
            if closed && pts.len() == 4 {
                let x0 = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
                let x1 = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
                let y0 = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
                let y1 = pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
                let level = pts
                    .iter()
                    .all(|p| ((p.0 - x0).abs() < 1e-6 || (p.0 - x1).abs() < 1e-6) && ((p.1 - y0).abs() < 1e-6 || (p.1 - y1).abs() < 1e-6));
                if level {
                    return json!({ "type": "rect", "rect": [x0, y0, x1, y1] });
                }
            }
            if pts.len() >= if closed { 3 } else { 2 } {
                let arr: Vec<Value> = pts.iter().map(|p| json!([p.0, p.1])).collect();
                return json!({ "type": if closed { "polygon" } else { "polyline" }, "pts": arr });
            }
        }
        _ => {}
    }
    Value::Null
}

/// `cleanPens(markups, opts)`: clean the pen markups by sheet; → { changes, skipped }.
pub fn clean_pens(markups: &Value, opts: &Opt) -> Value {
    let list: Vec<Value> = markups.as_array().cloned().unwrap_or_default();
    let pens: Vec<&Value> = list
        .iter()
        .filter(|m| {
            m.get("type").and_then(Value::as_str) == Some("pen")
                && !m.get("locked").is_some_and(|v| crate::js::truthy(Some(v)))
                && m.get("pts").and_then(Value::as_array).is_some_and(|a| a.len() >= 2)
        })
        .collect();
    let mut skipped = list.len().saturating_sub(pens.len());
    let mut changes: Vec<Value> = Vec::new();
    let mut sheets: Vec<String> = Vec::new();
    let mut groups: Vec<Vec<&Value>> = Vec::new();
    for m in &pens {
        let s = match m.get("sheet") {
            None | Some(Value::Null) => String::new(),
            Some(v) => crate::js::to_js_string(v),
        };
        match sheets.iter().position(|x| *x == s) {
            Some(i) => groups[i].push(m),
            None => {
                sheets.push(s);
                groups.push(vec![m]);
            }
        }
    }
    for group in &groups {
        let strokes: Vec<Value> = group
            .iter()
            .map(|m| {
                Value::Array(
                    m.get("pts")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().filter_map(|p| Some(json!({ "x": p.get(0)?.as_f64()?, "y": p.get(1)?.as_f64()? }))).collect())
                        .unwrap_or_default(),
                )
            })
            .collect();
        let res = clean_sketch(&Value::Array(strokes), &[], opts);
        let adds = res.get("adds").and_then(Value::as_array).cloned().unwrap_or_default();
        let report = res.get("report").and_then(Value::as_array).cloned().unwrap_or_default();
        // cleanSketch drops a stroke it cannot read: match by order of the strokes it kept
        let mut k = 0usize;
        for m in group {
            let e = adds.get(k);
            let r = report.get(k);
            let (Some(e), Some(r)) = (e, r) else {
                skipped = skipped.saturating_add(1);
                continue;
            };
            k = k.saturating_add(1);
            let add = fields_for(e);
            if add.is_null() {
                skipped = skipped.saturating_add(1);
                continue;
            }
            let mut c = Map::new();
            c.insert("id".into(), m.get("id").cloned().unwrap_or(Value::Null));
            c.insert("add".into(), add);
            c.insert("kind".into(), r.get("kind").cloned().unwrap_or(Value::Null));
            c.insert("joined".into(), r.get("joined").cloned().unwrap_or(Value::Null));
            changes.push(Value::Object(c));
        }
    }
    json!({ "changes": changes, "skipped": skipped })
}
