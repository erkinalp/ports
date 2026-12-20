//! pinned-sizes.js (0.14 MW.466) — a size of a group, component or mesh placement kept drawn in the view. A pin is a note
//! about the object, never geometry: stored on the placement as `pins: ['x','y','z']` (only the pinned ones, absent when
//! none). Pure functions. Ported from `modelcraft-v0.14.0/app/pinned-sizes.js`: PIN_AXES, pins_of, toggle_pin, clean_pins
//! and pin_lines (the drawn lines in the coordinates of the context that holds the placement).

use serde_json::{Value, json};

use crate::js;
use crate::vec::{M4, apply, mmul};

pub const PIN_AXES: [&str; 3] = ["x", "y", "z"];

/// The pins of a placement as a clean list in x, y, z order.
pub fn pins_of(inst: Option<&Value>) -> Vec<&'static str> {
    let arr = inst.and_then(|i| i.get("pins")).and_then(|v| v.as_array());
    let Some(arr) = arr else { return Vec::new() };
    PIN_AXES.iter().copied().filter(|a| arr.iter().any(|x| x.as_str() == Some(*a))).collect()
}

/// Pin or unpin one axis on a placement; the key is dropped when none is left. True when pinned now.
pub fn toggle_pin(inst: &mut Value, axis: &str) -> bool {
    if !PIN_AXES.contains(&axis) {
        return false;
    }
    let mut now: Vec<&'static str> = pins_of(Some(inst));
    let on = !now.contains(&axis);
    if on {
        now.push(PIN_AXES.iter().copied().find(|a| *a == axis).unwrap_or("x"));
    } else {
        now.retain(|a| *a != axis);
    }
    let list: Vec<&str> = PIN_AXES.iter().copied().filter(|a| now.contains(a)).collect();
    if let Some(o) = inst.as_object_mut() {
        if list.is_empty() {
            o.remove("pins");
        } else {
            o.insert("pins".to_string(), json!(list));
        }
    }
    on
}

/// Clean `pins` read from a file (untrusted): the list, or None when there is nothing valid.
pub fn clean_pins(v: Option<&Value>) -> Option<Vec<&'static str>> {
    let arr = v?.as_array()?;
    let list: Vec<&'static str> = PIN_AXES.iter().copied().filter(|a| arr.iter().any(|x| x.as_str() == Some(*a))).collect();
    if list.is_empty() { None } else { Some(list) }
}

fn m4_of(v: Option<&Value>) -> Option<M4> {
    let a = v?.as_array()?;
    if a.len() != 16 {
        return None;
    }
    let mut m = [0.0f64; 16];
    for (i, x) in a.iter().enumerate() {
        m[i] = x.as_f64()?;
    }
    Some(m)
}
fn arr3(v: Option<&Value>) -> [f64; 3] {
    match v.and_then(|x| x.as_array()) {
        Some(a) if a.len() == 3 => {
            let g = |i: usize| a.get(i).and_then(|x| x.as_f64()).unwrap_or(0.0);
            [g(0), g(1), g(2)]
        }
        _ => [0.0; 3],
    }
}
fn sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        0.0
    }
}
fn v3j(a: [f64; 3]) -> Value {
    json!([a[0], a[1], a[2]])
}

/// The drawn lines of a placement's pinned sizes, in the coordinates of the context that holds it (apply ctxM for
/// world). bb = {min, max} the definition's own box; inst.m its placement. Each line: {axis, a, b, value, out}.
pub fn pin_lines(inst: &Value, bb: Option<&Value>, ctx_m: Option<&M4>) -> Vec<Value> {
    let pins = pins_of(Some(inst));
    let Some(bb) = bb else { return Vec::new() };
    if pins.is_empty() {
        return Vec::new();
    }
    let inst_m = match m4_of(inst.get("m")) {
        Some(m) => m,
        None => return Vec::new(),
    };
    let m: M4 = match ctx_m {
        Some(ctx) => mmul(ctx, &inst_m),
        None => inst_m,
    };
    let bmin = arr3(bb.get("min"));
    let bmax = arr3(bb.get("max"));
    let mut out: Vec<Value> = Vec::new();
    for axis in pins {
        let q = PIN_AXES.iter().position(|a| *a == axis).unwrap_or(0);
        let o1 = (q + 1) % 3;
        let o2 = (q + 2) % 3;
        let mut a = [0.0; 3];
        let mut b = [0.0; 3];
        for k in 0..3 {
            a[k] = bmin[k];
            b[k] = bmin[k];
        }
        b[q] = bmax[q];
        a[o1] = bmin[o1];
        b[o1] = bmin[o1];
        a[o2] = bmax[o2];
        b[o2] = bmax[o2];
        let sc = js::hypot3(inst_m[q * 4], inst_m[q * 4 + 1], inst_m[q * 4 + 2]);
        let value = (bmax[q] - bmin[q]) * sc;
        let cen = [(bmin[0] + bmax[0]) / 2.0, (bmin[1] + bmax[1]) / 2.0, (bmin[2] + bmax[2]) / 2.0];
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
        let mut dir = [0.0; 3];
        let s1 = sign(mid[o1] - cen[o1]);
        let s2 = sign(mid[o2] - cen[o2]);
        dir[o1] = if s1 == 0.0 { -1.0 } else { s1 };
        dir[o2] = if s2 == 0.0 { 1.0 } else { s2 };
        let pa = apply(&m, a);
        let pb = apply(&m, b);
        let pp = apply(&m, [mid[0] + dir[0], mid[1] + dir[1], mid[2] + dir[2]]);
        let pm = apply(&m, mid);
        let d = [pp[0] - pm[0], pp[1] - pm[1], pp[2] - pm[2]];
        let l0 = js::hypot3(d[0], d[1], d[2]);
        let l = if l0 == 0.0 { 1.0 } else { l0 };
        out.push(json!({"axis": axis, "a": v3j(pa), "b": v3j(pb), "value": value, "out": [d[0] / l, d[1] / l, d[2] / l]}));
    }
    out
}
