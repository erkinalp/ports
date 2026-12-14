//! terrain-regions.js — the plan area of a terrain template made of several shapes (0.13 FX.779). A terrain template may
//! carry several shapes, each EXTERIOR (the template lies inside it) or INTERIOR (a hole). One shape is a region
//! `{ ext: [polygon], holes: [polygon] }`.

use crate::js::{arr, fin, truthy};
use serde_json::{Value, json};

pub const SHAPE_MAX: usize = 12;

/// `ttShapes(x)` → [{ clip, hole }] (the shapes of a template, old or new).
pub fn tt_shapes(x: &Value) -> Vec<Value> {
    if let Some(list) = x.get("shapes").and_then(Value::as_array).filter(|a| !a.is_empty()) {
        return list.iter().map(|s| json!({ "clip": if truthy(s.get("clip")) { s.get("clip").cloned().unwrap_or(Value::Null) } else { Value::Null }, "hole": s.get("hole") == Some(&Value::Bool(true)) })).collect();
    }
    match x.get("clip") {
        Some(c) if truthy(Some(c)) => vec![json!({ "clip": c, "hole": false })],
        _ => Vec::new(),
    }
}

/// `cleanShapes(list, ok)` — untrusted file data (`ok(clip)` judges one clip).
pub fn clean_shapes(list: Option<&Value>, mut ok: impl FnMut(&Value) -> Option<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for s in arr(list).iter().take(SHAPE_MAX * 2) {
        if !s.is_object() {
            continue;
        }
        let Some(clip) = s.get("clip").and_then(&mut ok) else { continue };
        out.push(json!({ "clip": clip, "hole": s.get("hole") == Some(&Value::Bool(true)) }));
        if out.len() >= SHAPE_MAX {
            break;
        }
    }
    out
}

/// `makeRegion(inc, exc)` → `{ inc, exc }` or null (the whole surface).
pub fn make_region(inc: &[Value], exc: &[Value]) -> Value {
    if inc.is_empty() && exc.is_empty() { Value::Null } else { json!({ "inc": inc, "exc": exc }) }
}

fn poly_has(poly: &Value, x: f64, y: f64) -> bool {
    let pts: Vec<crate::geo::P2> =
        arr(Some(poly)).iter().filter_map(|p| Some(crate::geo::P2 { x: fin(p.get("x"))?, y: fin(p.get("y"))? })).collect();
    crate::massing::in_poly(x, y, &pts)
}
fn region_one(r: &Value, x: f64, y: f64) -> bool {
    let ext = arr(r.get("ext"));
    if !ext.iter().any(|p| poly_has(p, x, y)) {
        return false;
    }
    let holes = arr(r.get("holes"));
    !holes.iter().any(|p| poly_has(p, x, y))
}

/// `regionHas(R, x, y)`.
pub fn region_has(r: Option<&Value>, x: f64, y: f64) -> bool {
    let Some(r) = r.filter(|r| r.is_object()) else { return true };
    let inc = arr(r.get("inc"));
    if !inc.is_empty() && !inc.iter().any(|q| region_one(q, x, y)) {
        return false;
    }
    let exc = arr(r.get("exc"));
    !exc.iter().any(|q| region_one(q, x, y))
}

/// `regionBounds(R)` → `{ minX, minY, maxX, maxY }` or null.
pub fn region_bounds(r: Option<&Value>) -> Option<Value> {
    let r = r.filter(|r| r.is_object())?;
    let inc = arr(r.get("inc"));
    if inc.is_empty() {
        return None;
    }
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for reg in inc {
        for poly in arr(reg.get("ext")) {
            for p in arr(Some(poly)) {
                if let (Some(x), Some(y)) = (fin(p.get("x")), fin(p.get("y"))) {
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
    }
    Some(json!({ "minX": min_x, "minY": min_y, "maxX": max_x, "maxY": max_y }))
}

/// `regionOutlines(R)` → every outline to draw, an interior shape's outline is a hole outline.
pub fn region_outlines(r: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let Some(r) = r.filter(|r| r.is_object()) else { return out };
    for reg in arr(r.get("inc")) {
        for p in arr(reg.get("ext")) {
            out.push(json!({ "pts": p, "hole": false }));
        }
        for p in arr(reg.get("holes")) {
            out.push(json!({ "pts": p, "hole": true }));
        }
    }
    for reg in arr(r.get("exc")) {
        for p in arr(reg.get("ext")) {
            out.push(json!({ "pts": p, "hole": true }));
        }
        for p in arr(reg.get("holes")) {
            out.push(json!({ "pts": p, "hole": false }));
        }
    }
    out
}

fn merge_spans(spans: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut s: Vec<[f64; 2]> = spans.iter().copied().filter(|a| a[1] - a[0] > 1e-12).collect();
    s.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<[f64; 2]> = Vec::new();
    for a in s {
        match out.last_mut() {
            Some(l) if a[0] <= l[1] + 1e-9 => l[1] = l[1].max(a[1]),
            _ => out.push([a[0], a[1]]),
        }
    }
    out
}

/// `minus(a, b)`: spans a without spans b.
pub fn minus(a: &[[f64; 2]], b: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut cur = merge_spans(a);
    for h in merge_spans(b) {
        let mut next: Vec<[f64; 2]> = Vec::new();
        for s in cur {
            if h[1] <= s[0] || h[0] >= s[1] {
                next.push(s);
                continue;
            }
            if h[0] > s[0] {
                next.push([s[0], h[0]]);
            }
            if h[1] < s[1] {
                next.push([h[1], s[1]]);
            }
        }
        cur = next;
    }
    cur
}

fn region_sp(r: &Value, spans_of: &dyn Fn(&[Value]) -> Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let ext = spans_of(arr(r.get("ext")));
    let holes = arr(r.get("holes"));
    if holes.is_empty() { ext } else { minus(&ext, &spans_of(holes)) }
}

/// `regionSpans(R, whole, spansOf)`: the distances along a line inside the region.
pub fn region_spans(r: Option<&Value>, whole: Vec<[f64; 2]>, spans_of: &dyn Fn(&[Value]) -> Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let Some(r) = r.filter(|r| r.is_object()) else { return whole };
    let inc_list = arr(r.get("inc"));
    let mut inc: Vec<[f64; 2]> = if inc_list.is_empty() {
        whole
    } else {
        let all: Vec<[f64; 2]> = inc_list.iter().flat_map(|reg| region_sp(reg, spans_of)).collect();
        merge_spans(&all)
    };
    for reg in arr(r.get("exc")) {
        inc = minus(&inc, &region_sp(reg, spans_of));
    }
    inc
}
