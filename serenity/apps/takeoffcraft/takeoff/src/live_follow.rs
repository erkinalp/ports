//! `live-follow.js` (0.9 ED.1 / ED.2, shared by the apps): the pure parts of following someone's view — the view body
//! a window sends and reads, the fit of someone's 2D view into a window, the same-view checks that stop following when
//! the person moves their own view, and the "Edited …" time words. The page's people list, the DOM and the timers are
//! the UI's.

use serde_json::{Value, json};

use crate::jv;

/// ms between samples of this window's view.
pub const VIEW_EVERY: f64 = 120.0;
/// ms between refreshes of an open people list.
pub const LIST_EVERY: f64 = 1000.0;

fn round6(v: f64) -> f64 {
    cc_m3d::js::round(v * 1e6) / 1e6
}

/// `fin`: a finite number in the JSON.
fn fin(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// `vec(a, n)`: an array of n finite numbers, each to 6 decimals.
fn vec_n(v: Option<&Value>, n: usize) -> Option<Vec<Value>> {
    let a = v?.as_array()?;
    if a.len() != n || !a.iter().all(|x| x.as_f64().is_some_and(f64::is_finite)) {
        return None;
    }
    Some(a.iter().filter_map(|x| x.as_f64()).map(|x| jv::n(round6(x))).collect())
}

/// `pos`: a finite number above zero, to 6 decimals.
fn pos(v: Option<&Value>) -> Option<f64> {
    let x = fin(v)?;
    (x > 0.0).then(|| round6(x))
}

/// `viewBody(v)`: a checked copy of a view (`2d` centre/scale/size or `3d` eye/target), or None.
pub fn view_body(v: Option<&Value>) -> Option<Value> {
    let v = v?;
    match jv::str(v.get("k"))? {
        "2d" => {
            let c = vec_n(v.get("c"), 2)?;
            let u = pos(v.get("u"))?;
            let w = pos(v.get("w"))?;
            let h = pos(v.get("h"))?;
            Some(json!({ "k": "2d", "c": c, "u": jv::n(u), "w": jv::n(w), "h": jv::n(h) }))
        }
        "3d" => {
            let e = vec_n(v.get("e"), 3)?;
            let t = vec_n(v.get("t"), 3)?;
            if e == t {
                return None;
            }
            let mut out = serde_json::Map::new();
            out.insert("k".into(), Value::from("3d"));
            out.insert("e".into(), Value::Array(e));
            out.insert("t".into(), Value::Array(t));
            if let Some(up) = vec_n(v.get("up"), 3) {
                out.insert("up".into(), Value::Array(up));
            }
            if let Some(f) = pos(v.get("f"))
                && f < 180.0
            {
                out.insert("f".into(), jv::n(f));
            }
            if jv::truthy(v.get("o")) {
                out.insert("o".into(), Value::from(1));
            }
            if let Some(z) = pos(v.get("z")) {
                out.insert("z".into(), jv::n(z));
            }
            Some(Value::Object(out))
        }
        _ => None,
    }
}

/// `fitUnits(their, w, h)`: model units per CSS px that show all of someone's 2D view in a w × h window.
pub fn fit_units(their: Option<&Value>, w: f64, h: f64) -> Option<f64> {
    let t = their?;
    if t.get("u").is_none() || !(w > 0.0) || !(h > 0.0) {
        return None;
    }
    let u = jv::num(t.get("u")).unwrap_or(f64::NAN);
    let tw = jv::num(t.get("w")).unwrap_or(f64::NAN);
    let th = jv::num(t.get("h")).unwrap_or(f64::NAN);
    let (a, b) = (tw / w, th / h);
    let m = if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) };
    Some(u * m)
}

fn c_at(v: Option<&Value>, i: usize) -> f64 {
    v.and_then(Value::as_array).and_then(|a| a.get(i)).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

/// `same2d(a, b, px)`: two 2D views the same, to within `px` pixels of centre and 1 % of scale.
pub fn same_2d(a: Option<&Value>, b: Option<&Value>, px: f64) -> bool {
    let (Some(a), Some(b)) = (a.filter(|x| !x.is_null()), b.filter(|x| !x.is_null())) else { return false };
    let (au, bu) = (jv::num(a.get("u")).unwrap_or(f64::NAN), jv::num(b.get("u")).unwrap_or(f64::NAN));
    let u = if au.is_nan() || bu.is_nan() { f64::NAN } else { au.max(bu) };
    let (ac, bc) = (a.get("c"), b.get("c"));
    (c_at(ac, 0) - c_at(bc, 0)).abs() <= u * px && (c_at(ac, 1) - c_at(bc, 1)).abs() <= u * px && (au / bu).ln().abs() <= 0.01
}

/// A truthy number in the JSON (`if (v.o)`), None for zero, NaN or nothing.
fn truthy_num(v: Option<&Value>) -> Option<f64> {
    jv::num(v).filter(|x| x.is_finite() && *x != 0.0)
}

/// `same3d(a, b)`: eye and target within 0.5 % of the viewing distance, same projection.
pub fn same_3d(a: Option<&Value>, b: Option<&Value>) -> bool {
    let (Some(a), Some(b)) = (a.filter(|x| !x.is_null()), b.filter(|x| !x.is_null())) else { return false };
    let d = cc_m3d::js::hypot3(
        c_at(a.get("e"), 0) - c_at(a.get("t"), 0),
        c_at(a.get("e"), 1) - c_at(a.get("t"), 1),
        c_at(a.get("e"), 2) - c_at(a.get("t"), 2),
    );
    let d = if d == 0.0 || d.is_nan() { 1.0 } else { d };
    let tol = d * 0.005;
    let near = |p: Option<&Value>, q: Option<&Value>| {
        cc_m3d::js::hypot3(c_at(p, 0) - c_at(q, 0), c_at(p, 1) - c_at(q, 1), c_at(p, 2) - c_at(q, 2)) <= tol
    };
    if !near(a.get("e"), b.get("e")) || !near(a.get("t"), b.get("t")) {
        return false;
    }
    if jv::truthy(a.get("o")) != jv::truthy(b.get("o")) {
        return false;
    }
    let (za, zb) = (truthy_num(a.get("z")), truthy_num(b.get("z")));
    match (za, zb) {
        (Some(za), Some(zb)) => (za / zb).ln().abs() <= 0.01,
        _ => true,
    }
}

/// `agoKey(ms)`: the "Edited …" words as `[key, n]` (n = 0 when "just now").
pub fn ago_key(ms: f64) -> (&'static str, f64) {
    if !ms.is_finite() || ms < 60000.0 {
        ("live.class.edited_now", 0.0)
    } else if ms < 3600000.0 {
        ("live.class.edited_min", (ms / 60000.0).floor())
    } else {
        ("live.class.edited_h", (ms / 3600000.0).floor())
    }
}
