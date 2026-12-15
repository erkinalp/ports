//! `match.js` (the pure parts) — template matching of symbols on rendered sheets (TakeoffCraft 0.8 EG.67). Ink images:
//! `toInk` (RGBA → darkness), `crop`, `rotate`, `blur`, `trim`, `templateProblem`, `integrals`, `findSymbol` (the
//! sliding correlation at the right angles or every 15°); `suppress` (overlapping finds of one symbol at a threshold)
//! and `workScale` (px per PDF unit so the template's longer side is about `target` px).
//!
//! Landed: `iou`, `suppress`, `work_scale`. Open: the image parts (to_ink, crop, rotate, blur, trim, template_problem,
//! integrals, find_symbol) and `legend::read_legend`/`legend::search_sheet`.

use serde_json::Value;

fn num(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn sheet_of(v: &Value) -> String {
    match v.get("sheet") {
        None | Some(Value::Null) => String::new(),
        Some(x) => cc_takeoff_jv_string(x),
    }
}

fn cc_takeoff_jv_string(v: &Value) -> String {
    crate::jv::to_string(Some(v))
}

/// `iou(a, b)` of two boxes { x, y, w, h } (match.js's form: a zero union gives NaN).
pub fn iou(a: &Value, b: &Value) -> f64 {
    let ix = (num(a, "x") + num(a, "w")).min(num(b, "x") + num(b, "w")) - num(a, "x").max(num(b, "x"));
    let iy = (num(a, "y") + num(a, "h")).min(num(b, "y") + num(b, "h")) - num(a, "y").max(num(b, "y"));
    let i = ix.max(0.0) * iy.max(0.0);
    i / (num(a, "w") * num(a, "h") + num(b, "w") * num(b, "h") - i)
}

/// `suppress(cands, threshold, maxOverlap)`: the finds at the threshold, best score first, none overlapping one kept
/// (on the same sheet, IoU above `maxOverlap`).
pub fn suppress(cands: &[Value], threshold: f64, max_overlap: f64) -> Vec<Value> {
    let mut list: Vec<Value> = cands.iter().filter(|c| num(c, "score") >= threshold).cloned().collect();
    list.sort_by(|a, b| num(b, "score").partial_cmp(&num(a, "score")).unwrap_or(std::cmp::Ordering::Equal));
    let mut keep: Vec<Value> = Vec::new();
    for c in list {
        let cs = sheet_of(&c);
        let clash = keep.iter().any(|k| sheet_of(k) == cs && iou(k, &c) > max_overlap);
        if !clash {
            keep.push(c);
        }
    }
    keep
}

/// `workScale(boxW, boxH, target = 40)`: px per PDF unit so the template's longer side is about `target` px.
pub fn work_scale(box_w: f64, box_h: f64, target: f64) -> f64 {
    (target / box_w.max(box_h)).max(0.2).min(4.0)
}
