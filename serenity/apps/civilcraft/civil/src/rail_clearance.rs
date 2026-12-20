//! rail-clearance.js (CV.1, 2026-11-12): a railway's clearance envelope — the placeholder outlines, `cleanClearance`,
//! `outlineOf`, the tilted / widened envelope at one station (`envelopeOn`) and the envelope's two plan edges
//! (`envelopeEdges`). The sweep and the check against obstacles need the alignment and follow with it.

use crate::js::{jnum, max, min};
use serde_json::{Map, Value, json};

fn fin(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite())
}

fn n_or(v: Option<&Value>, d: f64, lo: f64, hi: f64) -> f64 {
    match fin(v.and_then(Value::as_f64)) {
        Some(x) if x >= lo && x <= hi => x,
        _ => d,
    }
}

/// `OUTLINES`: the placeholder section outlines in metres (`o` right of the track centre, `z` above the top of rail) —
/// a plain box and a box with a stepped foot and chamfered roof (not any railway's gauge).
pub fn outlines() -> Value {
    json!({
        "box": [{ "o": -1.7, "z": 0.2 }, { "o": 1.7, "z": 0.2 }, { "o": 1.7, "z": 4.3 }, { "o": -1.7, "z": 4.3 }],
        "shaped": [
            { "o": -1.25, "z": 0.13 }, { "o": 1.25, "z": 0.13 }, { "o": 1.25, "z": 0.4 }, { "o": 1.65, "z": 0.4 },
            { "o": 1.65, "z": 3.5 }, { "o": 1.1, "z": 4.35 }, { "o": -1.1, "z": 4.35 }, { "o": -1.65, "z": 3.5 },
            { "o": -1.65, "z": 0.4 }, { "o": -1.25, "z": 0.4 }
        ]
    })
}

fn outline_points(key: &str) -> Option<Value> {
    match key {
        "box" => Some(json!([{ "o": -1.7, "z": 0.2 }, { "o": 1.7, "z": 0.2 }, { "o": 1.7, "z": 4.3 }, { "o": -1.7, "z": 4.3 }])),
        "shaped" => Some(json!([
            { "o": -1.25, "z": 0.13 }, { "o": 1.25, "z": 0.13 }, { "o": 1.25, "z": 0.4 }, { "o": 1.65, "z": 0.4 },
            { "o": 1.65, "z": 3.5 }, { "o": 1.1, "z": 4.35 }, { "o": -1.1, "z": 4.35 }, { "o": -1.65, "z": 3.5 },
            { "o": -1.65, "z": 0.4 }, { "o": -1.25, "z": 0.4 }
        ])),
        _ => None,
    }
}

/// `cleanClearance(o)`: the clearance settings of an untrusted object — `{ on, outline ('box' | 'shaped' | 'custom'),
/// points [{o, z}] (custom, at most 60, |o| ≤ 10, -2 ≤ z ≤ 15), length (20), bogie (14), step (0), platform { side,
/// offset (1.75), height (0.76) } }`; null for a non-object.
pub fn clean_clearance(o: Option<&Value>) -> Value {
    let Some(o) = o.filter(|v| v.is_object()) else { return Value::Null };
    let pts: Vec<Value> = o
        .get("points")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .take(60)
                .filter_map(|p| {
                    let po = fin(p.get("o").and_then(Value::as_f64))?;
                    let pz = fin(p.get("z").and_then(Value::as_f64))?;
                    if po.abs() <= 10.0 && (-2.0..=15.0).contains(&pz) {
                        Some(json!({ "o": jnum(po), "z": jnum(pz) }))
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let pf = o.get("platform").filter(|v| v.is_object());
    let outline = match o.get("outline") {
        Some(Value::String(s)) if s == "custom" && pts.len() >= 3 => "custom",
        Some(Value::String(s)) if s == "box" || s == "shaped" => s.as_str(),
        _ => "box",
    };
    let side = match pf.and_then(|p| p.get("side")) {
        Some(Value::String(s)) if s == "L" || s == "R" => s.as_str(),
        _ => "",
    };
    json!({
        "on": o.get("on") == Some(&Value::Bool(true)),
        "outline": outline,
        "points": pts,
        "length": jnum(n_or(o.get("length"), 20.0, 0.0, 60.0)),
        "bogie": jnum(n_or(o.get("bogie"), 14.0, 0.0, 50.0)),
        "step": jnum(n_or(o.get("step"), 0.0, 0.0, 1000.0)),
        "platform": {
            "side": side,
            "offset": jnum(n_or(pf.and_then(|p| p.get("offset")), 1.75, 0.5, 6.0)),
            "height": jnum(n_or(pf.and_then(|p| p.get("height")), 0.76, 0.0, 2.0))
        }
    })
}

/// `outlineOf(cl)`: the custom points when there are three or more, else the named outline, else the box.
pub fn outline_of(cl: Option<&Value>) -> Value {
    let Some(cl) = cl.filter(|v| v.is_object()) else {
        return outline_points("box").unwrap_or(Value::Array(Vec::new()));
    };
    if cl.get("outline").and_then(Value::as_str) == Some("custom")
        && let Some(pts) = cl.get("points").and_then(Value::as_array)
        && pts.len() >= 3
    {
        return Value::Array(pts.clone());
    }
    let key = cl.get("outline").and_then(Value::as_str).unwrap_or("box");
    outline_points(key).or_else(|| outline_points("box")).unwrap_or(Value::Array(Vec::new()))
}

/// `envelopeOn({ outline, hL, hR, base, kappa, length, bogie })`: the section at one station — tilted with the cant
/// about the low rail (the cant `(hR - hL)` over the rail-centre distance `base`, both mm), on a curve of radius R
/// widened by the published throw (the middle inward by b² / 8R, the ends outward by (L² − b²) / 8R, b the bogie
/// centres capped at the length); returns `{ poly, left, right, top, inside, outside, tilt }`.
pub fn envelope_on(opts: &Value) -> Value {
    let outline: Vec<(f64, f64)> = opts
        .get("outline")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|p| (p.get("o").and_then(Value::as_f64).unwrap_or(f64::NAN), p.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN)))
                .collect()
        })
        .unwrap_or_default();
    let num = |k: &str, d: f64| opts.get(k).and_then(Value::as_f64).unwrap_or(d);
    let h_l = num("hL", 0.0);
    let h_r = num("hR", 0.0);
    let base = num("base", 1500.0);
    let kappa = num("kappa", 0.0);
    let length = num("length", 0.0);
    let bogie = num("bogie", 0.0);
    let b = base / 1000.0;
    let d = (h_r - h_l) / 1000.0;
    let a = max(-1.0, min(1.0, d / b)).asin();
    let pivot = if d >= 0.0 { -b / 2.0 } else { b / 2.0 };
    let (cos, sin) = (a.cos(), a.sin());
    let r = if kappa.abs() > 1e-12 { 1.0 / kappa.abs() } else { f64::INFINITY };
    let bb = min(bogie, length);
    let inside = if r.is_finite() && length > 0.0 { (bb * bb) / (8.0 * r) } else { 0.0 };
    let outside = if r.is_finite() && length > 0.0 { (length * length - bb * bb) / (8.0 * r) } else { 0.0 };
    let in_sign = if kappa > 0.0 { -1.0 } else { 1.0 };
    let mut poly: Vec<Value> = Vec::with_capacity(outline.len());
    let (mut left, mut right, mut top) = (0.0f64, 0.0f64, 0.0f64);
    for (po, pz) in outline {
        let dx = po - pivot;
        let o = pivot + dx * cos - pz * sin;
        let z = dx * sin + pz * cos;
        let shift = if !r.is_finite() || po == 0.0 {
            0.0
        } else if po.signum() == in_sign {
            in_sign * inside
        } else {
            -in_sign * outside
        };
        let (o, z) = (o + shift, z);
        if -o > left {
            left = -o;
        }
        if o > right {
            right = o;
        }
        if z > top {
            top = z;
        }
        poly.push(json!({ "o": jnum(o), "z": jnum(z) }));
    }
    json!({ "poly": poly, "left": jnum(left), "right": jnum(right), "top": jnum(top), "inside": jnum(inside), "outside": jnum(outside), "tilt": jnum(a) })
}

/// `envelopeEdges(rows)`: the envelope's two plan edges — each row `{ x, y, dir, left, right }`, offsets right of the
/// alignment's direction (left edge at −left, right edge at +right).
pub fn envelope_edges(rows: &Value) -> Value {
    let rows: &[Value] = rows.as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    let at = |r: &Value, o: f64| -> Value {
        let x = r.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let y = r.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let dir = r.get("dir").and_then(Value::as_f64).unwrap_or(f64::NAN);
        json!({ "x": jnum(x + dir.sin() * o), "y": jnum(y - dir.cos() * o) })
    };
    let mut left: Vec<Value> = Vec::new();
    let mut right: Vec<Value> = Vec::new();
    let mut map: Map<String, Value> = Map::new();
    for r in rows {
        let l = r.get("left").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let rt = r.get("right").and_then(Value::as_f64).unwrap_or(f64::NAN);
        left.push(at(r, -l));
        right.push(at(r, rt));
    }
    map.insert("left".into(), Value::Array(left));
    map.insert("right".into(), Value::Array(right));
    Value::Object(map)
}
