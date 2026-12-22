//! refpic.js (lib/refpic) — reference pictures placed on the part's faces (0.14 MW.206). Ported so far: `MAX_PICS`,
//! `MAX_PIC_BYTES`, `MAX_TOTAL_BYTES`, `MAX_SIDE`, `planeFrame` and `cleanPics`. The rest (picToWorld, worldToPic,
//! corners, moveBy, the edit helpers) is still open.

use crate::js;
use crate::jv;
use serde_json::Value;

pub const MAX_PICS: usize = 24;
pub const MAX_PIC_BYTES: usize = 3 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: usize = 7 * 1024 * 1024;
pub const MAX_SIDE: usize = 8192;

const PLANE_ERR: &str = "refpic.err.plane";

fn arr3(v: Option<&Value>) -> Option<[f64; 3]> {
    let a = v.and_then(Value::as_array)?;
    if a.len() != 3 {
        return None;
    }
    let f = |i: usize| a[i].as_f64().filter(|x| x.is_finite());
    Some([f(0)?, f(1)?, f(2)?])
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn mul(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn len3(a: [f64; 3]) -> f64 {
    js::hypot3(a[0], a[1], a[2])
}

fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let l = len3(a);
    if !(l > 0.0) {
        return None;
    }
    Some(mul(a, 1.0 / l))
}

/// `planeFrame(origin, normal, xHint)`: the orthonormal frame of a plane on the part.
pub fn plane_frame(origin: Option<&Value>, normal: Option<&Value>, x_hint: Option<&Value>) -> Result<Value, String> {
    let o = arr3(origin).ok_or_else(|| PLANE_ERR.to_string())?;
    let n0 = arr3(normal).ok_or_else(|| PLANE_ERR.to_string())?;
    let n = unit(n0).ok_or_else(|| PLANE_ERR.to_string())?;
    let hint = x_hint.and_then(|h| arr3(Some(h)));
    let (x, y) = if hint.is_none() && n[2].abs() < 0.999999 {
        let y = unit(sub([0.0, 0.0, 1.0], mul(n, n[2]))).ok_or_else(|| PLANE_ERR.to_string())?;
        (cross(y, n), y)
    } else {
        let h = hint.unwrap_or([1.0, 0.0, 0.0]);
        let mut x = sub(h, mul(n, dot(h, n)));
        if !(len3(x) > 1e-12) {
            let alt = if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
            x = sub(alt, mul(n, dot(alt, n)));
        }
        let xu = unit(x).ok_or_else(|| PLANE_ERR.to_string())?;
        (xu, cross(n, xu))
    };
    Ok(jv::obj(vec![("o", jv::nums(&o)), ("x", jv::nums(&x)), ("y", jv::nums(&y)), ("n", jv::nums(&n))]))
}

fn img_id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    (1..=32).contains(&b.len()) && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(*c, b'_' | b'-'))
}

fn data_url_ok(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("data:image/") else { return false };
    let Some((kind, body)) = rest.split_once(";base64,") else { return false };
    if !matches!(kind, "png" | "jpeg" | "webp") {
        return false;
    }
    !body.is_empty() && body.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'='))
}

fn int_in(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && x.fract() == 0.0 && *x >= lo && *x <= hi)
}

/// `cleanPics(raw)`: `{ pics, dropped }` — pictures cleaned, the rest left out with a reason.
pub fn clean_pics(raw: Option<&Value>) -> Value {
    let mut pics: Vec<Value> = Vec::new();
    let mut dropped: Vec<Value> = Vec::new();
    let Some(arr) = raw.and_then(Value::as_array) else {
        return jv::obj(vec![("pics", Value::Array(pics)), ("dropped", Value::Array(dropped))]);
    };
    let mut total = 0usize;
    for r in arr {
        let id: Option<String> = r.get("id").and_then(Value::as_str).filter(|s| img_id_ok(s)).map(str::to_string);
        let why_id = id.clone().unwrap_or_else(|| "?".to_string());
        let mut why = |w: &str| {
            dropped.push(jv::obj(vec![("id", why_id.clone().into()), ("why", w.into())]));
        };
        if !r.is_object() || id.is_none() {
            why("shape");
            continue;
        }
        if pics.len() >= MAX_PICS {
            why("count");
            continue;
        }
        let data = r.get("data").and_then(Value::as_str).filter(|s| data_url_ok(s));
        let Some(data) = data else {
            why("data");
            continue;
        };
        let dlen = js::len16(data);
        if dlen > MAX_PIC_BYTES || total + dlen > MAX_TOTAL_BYTES {
            why("size");
            continue;
        }
        if int_in(r.get("iw"), 1.0, MAX_SIDE as f64).is_none() || int_in(r.get("ih"), 1.0, MAX_SIDE as f64).is_none() {
            why("pixels");
            continue;
        }
        let Some(pl) = r.get("plane").filter(|p| p.is_object()) else {
            why("plane");
            continue;
        };
        if arr3(pl.get("o")).is_none() || arr3(pl.get("n")).is_none() || arr3(pl.get("x")).is_none() {
            why("plane");
            continue;
        }
        let plane = match plane_frame(pl.get("o"), pl.get("n"), pl.get("x")) {
            Ok(p) => p,
            Err(_) => {
                why("plane");
                continue;
            }
        };
        let cx = r.get("cx").and_then(Value::as_f64).filter(|x| x.is_finite());
        let cy = r.get("cy").and_then(Value::as_f64).filter(|x| x.is_finite());
        let width = r.get("width").and_then(Value::as_f64).filter(|x| x.is_finite());
        let angle = r.get("angle").and_then(Value::as_f64).filter(|x| x.is_finite());
        let (Some(_cx), Some(_cy), Some(width), Some(_angle)) = (cx, cy, width, angle) else {
            why("numbers");
            continue;
        };
        if !(width > 0.0) || width > 1e7 {
            why("numbers");
            continue;
        }
        total += dlen;
        let opacity = r.get("opacity").and_then(Value::as_f64).filter(|x| x.is_finite()).map_or(0.6, |o| js::max(0.05, js::min(1.0, o)));
        let name = match r.get("name").and_then(Value::as_str) {
            Some(s) => js::slice16(s, 80),
            None => String::new(),
        };
        pics.push(jv::obj(vec![
            ("id", id.unwrap_or_default().into()),
            ("name", name.into()),
            ("data", data.into()),
            ("iw", r.get("iw").cloned().unwrap_or(Value::Null)),
            ("ih", r.get("ih").cloned().unwrap_or(Value::Null)),
            ("plane", plane),
            ("cx", r.get("cx").cloned().unwrap_or(Value::Null)),
            ("cy", r.get("cy").cloned().unwrap_or(Value::Null)),
            ("width", r.get("width").cloned().unwrap_or(Value::Null)),
            ("angle", r.get("angle").cloned().unwrap_or(Value::Null)),
            ("flipH", (r.get("flipH") == Some(&Value::Bool(true))).into()),
            ("flipV", (r.get("flipV") == Some(&Value::Bool(true))).into()),
            ("opacity", jv::num(opacity)),
            ("locked", (r.get("locked") == Some(&Value::Bool(true))).into()),
            ("hidden", (r.get("hidden") == Some(&Value::Bool(true))).into()),
        ]));
    }
    jv::obj(vec![("pics", Value::Array(pics)), ("dropped", Value::Array(dropped))])
}
