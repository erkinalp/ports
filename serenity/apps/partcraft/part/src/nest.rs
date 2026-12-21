//! nest.js — one nesting engine for sheet goods (0.6 LC.17; DOM-free, import-free).
//! Ported so far: the geometry helpers `flatten(loop, sag)`, `loopArea(loop)` and `regionArea(loops)` that the offcut
//! stock reader needs. The nesting, tracing, DXF and checking parts of nest.js are still open.

use crate::js;
use crate::jv;
use serde_json::Value;

fn g(p: &Value, k: &str) -> f64 {
    jv::as_num(p.get(k)).unwrap_or(f64::NAN)
}

/// `flatten(loop, sag = 0.05)`: a loop with bulges → points along it (arcs as chords whose sag is at most `sag`).
pub fn flatten(loop_: &Value, sag: f64) -> Value {
    let arr = jv::arr(Some(loop_));
    let n = arr.len();
    let mut out: Vec<Value> = Vec::new();
    for i in 0..n {
        let p = &arr[i];
        let q = &arr[(i + 1) % n];
        let (x, y) = (g(p, "x"), g(p, "y"));
        let b_raw = g(p, "b");
        let b = if b_raw.is_nan() { 0.0 } else { b_raw };
        out.push(jv::obj(vec![("x", jv::num(x)), ("y", jv::num(y))]));
        if b == 0.0 || n < 2 {
            continue;
        }
        let th = 4.0 * js::atan(b);
        let ch = js::hypot2(g(q, "x") - x, g(q, "y") - y);
        if ch < 1e-12 {
            continue;
        }
        let r = ch / (2.0 * js::sin(th.abs() / 2.0));
        let inside = 1.0 - js::min(sag, r) / r;
        let clamped = js::max(-1.0, js::min(1.0, inside));
        let steps_f = (th.abs() / (2.0 * js::acos(clamped))).ceil();
        let steps = if steps_f.is_nan() { 0i64 } else { js::max(1.0, steps_f) as i64 };
        let mx = (x + g(q, "x")) / 2.0;
        let my = (y + g(q, "y")) / 2.0;
        let ux = (g(q, "x") - x) / ch;
        let uy = (g(q, "y") - y) / ch;
        let d = r
            * js::cos(th / 2.0)
            * if th > 0.0 {
                1.0
            } else if th < 0.0 {
                -1.0
            } else {
                0.0
            };
        let cx = mx - uy * d;
        let cy = my + ux * d;
        let a0 = js::atan2(y - cy, x - cx);
        for k in 1..steps {
            let a = a0 + th * (k as f64) / (steps as f64);
            out.push(jv::obj(vec![("x", jv::num(cx + r * js::cos(a))), ("y", jv::num(cy + r * js::sin(a)))]));
        }
    }
    Value::Array(out)
}

/// `loopArea(loop)`: signed area of a loop (bulges included exactly).
pub fn loop_area(loop_: &Value) -> f64 {
    let arr = jv::arr(Some(loop_));
    let n = arr.len();
    let mut a = 0.0f64;
    for i in 0..n {
        let p = &arr[i];
        let q = &arr[(i + 1) % n];
        let (px, py) = (g(p, "x"), g(p, "y"));
        let (qx, qy) = (g(q, "x"), g(q, "y"));
        a += px * qy - qx * py;
        let b_raw = g(p, "b");
        let b = if b_raw.is_nan() { 0.0 } else { b_raw };
        if b != 0.0 {
            let th = 4.0 * js::atan(b);
            let ch = js::hypot2(qx - px, qy - py);
            if ch > 1e-12 {
                let r = ch / (2.0 * js::sin(th.abs() / 2.0));
                let sgn = if th > 0.0 {
                    1.0
                } else if th < 0.0 {
                    -1.0
                } else {
                    0.0
                };
                a += sgn * r * r * (th.abs() - js::sin(th.abs()));
            }
        }
    }
    a / 2.0
}

/// `regionArea(loops)`: a part's area — its outline less its holes.
pub fn region_area(loops: &Value) -> f64 {
    let mut s = 0.0f64;
    for (i, l) in jv::arr(Some(loops)).iter().enumerate() {
        let a = loop_area(l).abs();
        s += if i == 0 { a } else { -a };
    }
    s
}

/// The default flattening sag of `flatten(loop)`.
pub const DEFAULT_SAG: f64 = 0.05;
