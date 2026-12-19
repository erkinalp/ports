//! `quantities/junctions.js` — where walls meet, for measurement methods that do not measure every wall along its full
//! centre line (booklet row BK.42). Host-free, no DOM, no imports; one length unit in, the same unit out.
//!
//! The three ways a method can measure wall junctions (methods.js JUNCTION_MODES):
//!   'centre'   every wall along its centre line as drawn; nothing is taken off where walls meet. (The default.)
//!   'overlap'  the part of a wall that lies inside another wall is counted once: a wall that ends against the run of
//!              another wall (a T) is measured to the face of that wall; at a corner nothing is taken off; two walls
//!              that cross: the thinner one (the same thickness: the later one) loses the other's thickness.
//!   'face'     every wall end that meets another wall (a T or a corner) is measured to the near face of that wall, and
//!              each of two crossing walls loses the other's thickness.
//!
//!   junction_cuts(walls, tol) → { id → { face: {length, area}, overlap: {length, area}, ends: [{with, kind, length}] } }
//!   cut_for(cuts, id, mode) → { length, area }   what `mode` takes off this wall (zeros for 'centre' or an unknown wall)
//!
//! What is assumed: both walls stand on the same base; the lower height is used; curved walls are not looked at;
//! walls nearer than 12 degrees to parallel are not a junction; where several walls meet one wall end, the largest
//! single cut counts, not the sum.

use crate::jv;
use serde_json::{Map, Value, json};

const MIN_SIN: f64 = 0.2; // about 12 degrees

fn pos(v: Option<&Value>) -> f64 {
    match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x > 0.0 => x,
        _ => 0.0,
    }
}

fn truthy(v: Option<&Value>) -> bool {
    jv::truthy(v)
}

fn pair(v: Option<&Value>) -> Option<[f64; 2]> {
    let a = v?.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
}

fn sub(p: [f64; 2], q: [f64; 2]) -> [f64; 2] {
    [p[0] - q[0], p[1] - q[1]]
}
fn dot(u: [f64; 2], v: [f64; 2]) -> f64 {
    u[0] * v[0] + u[1] * v[1]
}
fn cross(u: [f64; 2], v: [f64; 2]) -> f64 {
    u[0] * v[1] - u[1] * v[0]
}

fn id_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => jv::to_string(Some(x)),
    }
}

#[derive(Default, Clone)]
struct Out {
    face_len: f64,
    face_area: f64,
    over_len: f64,
    over_area: f64,
    ends: Vec<Value>,
}

struct W {
    id: Value,
    a: [f64; 2],
    b: [f64; 2],
    t: f64,
    h: f64,
    len: f64,
    u: [f64; 2],
}

/// `junctionCuts(walls, { tol = 1 })`.
pub fn junction_cuts(walls: &Value, tol: f64) -> Value {
    let all: Vec<Value> = walls.as_array().cloned().unwrap_or_default();
    let mut keys: Vec<String> = Vec::new();
    let mut out: Vec<Out> = Vec::new();
    for w in &all {
        if truthy(Some(w)) {
            let k = id_text(w.get("id"));
            match keys.iter().position(|x| *x == k) {
                Some(i) => out[i] = Out::default(),
                None => {
                    keys.push(k);
                    out.push(Out::default());
                }
            }
        }
    }
    let mut list: Vec<W> = Vec::new();
    for w in &all {
        if !w.is_object() {
            continue;
        }
        let (Some(a), Some(b)) = (pair(w.get("a")), pair(w.get("b"))) else {
            continue;
        };
        if truthy(w.get("curved")) {
            continue;
        }
        let d = sub(b, a);
        let len = cc_m3d::js::hypot2(d[0], d[1]);
        if !(len > 0.0) {
            continue;
        }
        list.push(W {
            id: w.get("id").cloned().unwrap_or(Value::Null),
            a,
            b,
            t: pos(w.get("t")),
            h: pos(w.get("height")),
            len,
            u: [d[0] / len, d[1] / len],
        });
    }
    let add = |out: &mut Vec<Out>, keys: &[String], wi: usize, xi: usize, kind: &str, len: f64| {
        let k = id_text(list.get(wi).map(|w| &w.id));
        let Some(oi) = keys.iter().position(|x| *x == k) else { return };
        let h = list.get(wi).map(|w| w.h).unwrap_or(0.0).min(list.get(xi).map(|w| w.h).unwrap_or(0.0));
        let l = len.min(list.get(wi).map(|w| w.len).unwrap_or(0.0));
        let with = list.get(xi).map(|x| x.id.clone()).unwrap_or(Value::Null);
        if let Some(o) = out.get_mut(oi) {
            o.ends.push(json!({ "with": with, "kind": kind, "length": l }));
            if kind != "corner" {
                o.over_len += l;
                o.over_area += l * h;
            }
            o.face_len += l;
            o.face_area += l * h;
        }
    };
    // each end of W against the other walls
    for wi in 0..list.len() {
        let w = &list[wi];
        for end in [w.a, w.b] {
            struct Hit {
                xi: usize,
                corner: bool,
                len: f64,
                u: [f64; 2],
            }
            let mut hits: Vec<Hit> = Vec::new();
            for xi in 0..list.len() {
                if xi == wi {
                    continue;
                }
                let x = &list[xi];
                let s = cross(w.u, x.u).abs();
                if s < MIN_SIN {
                    continue;
                }
                let r = sub(end, x.a);
                let along = dot(r, x.u);
                let d = cross(x.u, r).abs();
                if d > x.t / 2.0 + tol {
                    continue;
                }
                if along < -(w.t / 2.0 + tol) || along > x.len + w.t / 2.0 + tol {
                    continue;
                }
                let near_end = along < w.t.max(x.t) / 2.0 + tol || along > x.len - w.t.max(x.t) / 2.0 - tol;
                hits.push(Hit { xi, corner: near_end, len: ((x.t / 2.0 - d) / s).max(0.0), u: x.u });
            }
            if hits.is_empty() {
                continue;
            }
            // two walls in one line that both end here are one wall running through: a T, not a corner
            let through =
                hits.iter().enumerate().any(|(i, h1)| hits.iter().enumerate().any(|(j, h2)| j != i && cross(h1.u, h2.u).abs() < 0.05));
            let mut best = 0usize;
            for i in 1..hits.len() {
                if hits[i].len > hits[best].len {
                    best = i;
                }
            }
            let b = &hits[best];
            if b.len > 0.0 {
                let kind = if b.corner && !through { "corner" } else { "tee" };
                add(&mut out, &keys, wi, b.xi, kind, b.len);
            }
        }
    }
    // walls that cross (neither ends on the other)
    for i in 0..list.len() {
        for j in (i + 1)..list.len() {
            let (a, b) = (&list[i], &list[j]);
            let s = cross(a.u, b.u);
            if s.abs() < MIN_SIN {
                continue;
            }
            let r = sub(b.a, a.a);
            let ta = cross(r, b.u) / s;
            let tb = cross(r, a.u) / s;
            let in_a = ta > b.t / 2.0 + tol && ta < a.len - b.t / 2.0 - tol;
            let in_b = tb > a.t / 2.0 + tol && tb < b.len - a.t / 2.0 - tol;
            if !(in_a && in_b) {
                continue;
            }
            let len_a = b.t / s.abs();
            let len_b = a.t / s.abs();
            let loser = if a.t < b.t { i } else { j };
            for (wi, xi, len) in [(i, j, len_a), (j, i, len_b)] {
                let w = &list[wi];
                let k = id_text(Some(&w.id));
                if let Some(oi) = keys.iter().position(|x| *x == k) {
                    let x = &list[xi];
                    let h = w.h.min(x.h);
                    let l = len.min(w.len);
                    if let Some(o) = out.get_mut(oi) {
                        o.ends.push(json!({ "with": x.id, "kind": "cross", "length": l }));
                        o.face_len += l;
                        o.face_area += l * h;
                        if wi == loser {
                            o.over_len += l;
                            o.over_area += l * h;
                        }
                    }
                }
            }
        }
    }
    let mut m = Map::new();
    for (i, k) in keys.iter().enumerate() {
        let o = out.get(i).cloned().unwrap_or_default();
        m.insert(
            k.clone(),
            json!({
                "face": { "length": o.face_len, "area": o.face_area },
                "overlap": { "length": o.over_len, "area": o.over_area },
                "ends": o.ends,
            }),
        );
    }
    Value::Object(m)
}

/// `cutFor(cuts, id, mode)`: what `mode` takes off this wall (zeros for 'centre' or an unknown wall).
pub fn cut_for(cuts: &Value, id: &str, mode: &str) -> Value {
    let zero = json!({ "length": 0, "area": 0 });
    let Some(c) = cuts.as_object().and_then(|m| m.get(id)) else {
        return zero;
    };
    if mode != "face" && mode != "overlap" {
        return zero;
    }
    match c.get(mode) {
        Some(v) => v.clone(),
        None => zero,
    }
}
