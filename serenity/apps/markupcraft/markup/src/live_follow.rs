//! `live-follow.js` (the pure view-body helpers) — checking a 2D/3D view body, fitting another person's 2D view, view
//! equality and the "edited …" key.

use serde_json::{Map, Value, json};

use crate::js::round;

fn fin(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}
fn r6(v: f64) -> f64 {
    round(v * 1e6) / 1e6
}
fn vec(v: Option<&Value>, n: usize) -> Option<Vec<f64>> {
    let a = v?.as_array()?;
    if a.len() != n || !a.iter().all(|x| fin(Some(x)).is_some()) {
        return None;
    }
    Some(a.iter().map(|x| r6(x.as_f64().unwrap_or(0.0))).collect())
}
fn pos(v: Option<&Value>) -> Option<f64> {
    fin(v).filter(|x| *x > 0.0).map(r6)
}

/// A view body, checked (ours before it goes out, someone else's as it came in): a clean copy or null.
pub fn view_body(v: &Value) -> Value {
    let Some(o) = v.as_object() else { return Value::Null };
    match o.get("k").and_then(Value::as_str) {
        Some("2d") => {
            let (Some(c), Some(u), Some(w), Some(h)) = (vec(o.get("c"), 2), pos(o.get("u")), pos(o.get("w")), pos(o.get("h"))) else {
                return Value::Null;
            };
            json!({"k":"2d","c":c,"u":u,"w":w,"h":h})
        }
        Some("3d") => {
            let (Some(e), Some(t)) = (vec(o.get("e"), 3), vec(o.get("t"), 3)) else { return Value::Null };
            if e == t {
                return Value::Null;
            }
            let mut out = Map::new();
            out.insert("k".into(), json!("3d"));
            out.insert("e".into(), json!(e));
            out.insert("t".into(), json!(t));
            if let Some(up) = vec(o.get("up"), 3) {
                out.insert("up".into(), json!(up));
            }
            if let Some(f) = pos(o.get("f")).filter(|f| *f < 180.0) {
                out.insert("f".into(), json!(f));
            }
            if o.get("o").is_some_and(|x| crate::js::truthy(Some(x))) {
                out.insert("o".into(), json!(1));
            }
            if let Some(z) = pos(o.get("z")) {
                out.insert("z".into(), json!(z));
            }
            Value::Object(out)
        }
        _ => Value::Null,
    }
}

/// Model units per CSS px that show all of someone's 2D view in a w × h window (a smaller window zooms out).
pub fn fit_units(their: &Value, w: f64, h: f64) -> Option<f64> {
    let o = their.as_object()?;
    let u = fin(o.get("u"))?;
    let tw = fin(o.get("w"))?;
    let th = fin(o.get("h"))?;
    if !(w > 0.0 && h > 0.0) {
        return None;
    }
    Some(u * (tw / w).max(th / h))
}

fn c_of(v: &Value) -> Option<[f64; 2]> {
    let a = v.get("c")?.as_array()?;
    (a.len() == 2)
        .then(|| [fin(a.first()).unwrap_or(f64::NAN), fin(a.get(1)).unwrap_or(f64::NAN)])
        .filter(|c| c[0].is_finite() && c[1].is_finite())
}

/// Two 2D views the same, to within `px` pixels of centre and 1 % of scale.
pub fn same2d(a: &Value, b: &Value, px: f64) -> bool {
    let (Some(ca), Some(cb)) = (c_of(a), c_of(b)) else { return false };
    let (Some(ua), Some(ub)) = (a.get("u").and_then(Value::as_f64), b.get("u").and_then(Value::as_f64)) else { return false };
    let u = ua.max(ub);
    (ca[0] - cb[0]).abs() <= u * px && (ca[1] - cb[1]).abs() <= u * px && (ua / ub).ln().abs() <= 0.01
}

fn v3(v: &Value, k: &str) -> Option<[f64; 3]> {
    let a = v.get(k)?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    Some([a.first().and_then(Value::as_f64)?, a.get(1).and_then(Value::as_f64)?, a.get(2).and_then(Value::as_f64)?])
}
fn hypot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// Two 3D views the same: eye and target within 0.5 % of the viewing distance, same projection.
pub fn same3d(a: &Value, b: &Value) -> bool {
    let (Some(ae), Some(at), Some(be), Some(bt)) = (v3(a, "e"), v3(a, "t"), v3(b, "e"), v3(b, "t")) else { return false };
    let d0 = hypot3(ae, at);
    let d = if d0 == 0.0 { 1.0 } else { d0 };
    let tol = d * 0.005;
    let oa = a.get("o").is_some_and(|x| crate::js::truthy(Some(x)));
    let ob = b.get("o").is_some_and(|x| crate::js::truthy(Some(x)));
    if !(hypot3(ae, be) <= tol && hypot3(at, bt) <= tol && oa == ob) {
        return false;
    }
    match (a.get("z").and_then(Value::as_f64), b.get("z").and_then(Value::as_f64)) {
        (Some(za), Some(zb)) if za > 0.0 && zb > 0.0 => (za / zb).ln().abs() <= 0.01,
        _ => true,
    }
}

/// "Edited …" for a time `ms` ago: (key, optional `n`).
pub fn ago_key(ms: f64) -> (String, Option<f64>) {
    if !ms.is_finite() || ms < 60000.0 {
        ("live.class.edited_now".into(), None)
    } else if ms < 3600000.0 {
        ("live.class.edited_min".into(), Some((ms / 60000.0).floor()))
    } else {
        ("live.class.edited_h".into(), Some((ms / 3600000.0).floor()))
    }
}

/// `people()`: the peers still present (gone/removed/left left out), this window first (added in front when the client
/// has not listed it), then the host, then by colour number.
pub fn people_order(peers: &[(f64, Value)], me: Option<(f64, &str, &str)>) -> Vec<(f64, Value)> {
    let gone = |p: &Value| p.is_null() || matches!(p.get("state").and_then(Value::as_str), Some("gone" | "removed" | "left"));
    let my = me.map(|(c, _, _)| c);
    let mut out: Vec<(f64, Value)> = peers.iter().filter(|(_, p)| !gone(p)).map(|(c, p)| (*c, p.clone())).collect();
    if let Some((c, role, name)) = me
        && !out.iter().any(|(x, _)| *x == c)
    {
        out.insert(0, (c, json!({"c": c, "role": role, "name": name})));
    }
    out.sort_by(|(a, ap), (b, bp)| {
        let key = |c: f64, p: &Value| -> (u8, f64) {
            if Some(c) == my {
                (0, 0.0)
            } else if p.get("role").and_then(Value::as_str) == Some("host") {
                (1, 0.0)
            } else {
                (2, c)
            }
        };
        let (ka, ca) = key(*a, ap);
        let (kb, cb) = key(*b, bp);
        ka.cmp(&kb).then(ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal))
    });
    out
}

fn v3_opt(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v.and_then(Value::as_array)?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?])
}

/// `threeFollow(...)`'s `snap`: the 3D view body for a camera position/target, the up vector when given, orthographic
/// `o`/`z` or perspective `f`, scaled into the page's units.
pub fn three_follow_snap(
    pos: Option<[f64; 3]>,
    target: Option<[f64; 3]>,
    up: Option<[f64; 3]>,
    ortho: bool,
    zoom: f64,
    fov: Option<f64>,
    scale: f64,
) -> Option<Value> {
    let (pos, target) = (pos?, target?);
    let s = if scale == 0.0 { 1.0 } else { scale };
    let mut o = serde_json::Map::new();
    o.insert("k".into(), json!("3d"));
    o.insert("e".into(), json!([pos[0] / s, pos[1] / s, pos[2] / s]));
    o.insert("t".into(), json!([target[0] / s, target[1] / s, target[2] / s]));
    if let Some(u) = up {
        o.insert("up".into(), json!([u[0], u[1], u[2]]));
    }
    if ortho {
        o.insert("o".into(), json!(1.0));
        o.insert("z".into(), json!(if zoom.is_finite() && zoom != 0.0 { zoom } else { 1.0 }));
    } else if let Some(f) = fov.filter(|f| f.is_finite()) {
        o.insert("f".into(), json!(f));
    }
    Some(Value::Object(o))
}

/// `threeFollow(...).apply(v)`: a 3D view body gives the camera's new eye/target (times `scale`), up when carried, and
/// an orthographic `zoom` (`o` and `z`) or a perspective `fov` (`f` without `o`).
pub fn three_follow_apply(vw: Option<&Value>, scale: f64, ortho: bool) -> Option<Value> {
    let v = vw?;
    if v.get("k").and_then(Value::as_str) != Some("3d") {
        return None;
    }
    let e = v3_opt(v.get("e"))?;
    let t = v3_opt(v.get("t"))?;
    let s = if scale == 0.0 { 1.0 } else { scale };
    let mut o = serde_json::Map::new();
    o.insert("e".into(), json!([e[0] * s, e[1] * s, e[2] * s]));
    o.insert("t".into(), json!([t[0] * s, t[1] * s, t[2] * s]));
    if let Some(u) = v3_opt(v.get("up")) {
        o.insert("up".into(), json!([u[0], u[1], u[2]]));
    }
    let has_o = v.get("o").is_some_and(|x| crate::js::truthy(Some(x)));
    if ortho && has_o {
        if let Some(z) = v.get("z").and_then(Value::as_f64).filter(|z| *z != 0.0) {
            o.insert("zoom".into(), json!(z));
        }
    } else if !ortho && !has_o {
        if let Some(f) = v.get("f").and_then(Value::as_f64).filter(|f| *f != 0.0) {
            o.insert("fov".into(), json!(f));
        }
    }
    Some(Value::Object(o))
}
