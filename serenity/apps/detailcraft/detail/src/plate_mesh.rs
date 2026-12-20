//! plate-mesh.js — a slab or wall outline to four-node plates (0.8 SU.1056 step 1). Every mesh is conforming.
//!
//! Three ways, picked from the outline:
//!   'grid'        every edge runs along two square directions; grid lines through corners and `points`, each gap cut
//!                 into equal parts no longer than `size`; cells inside the outline and outside the openings;
//!   'transfinite' four corners, convex, no openings, not square-cornered;
//!   'split'       any other simple outline, no openings: ear clipping, each triangle into three quads, every quad k×k.
//!
//! `mesh_outline`, `inside`, `ear_clip`, `slab_plates`, `wall_plates`, `MESH_LIMIT`. Millimetres.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines
)]

use crate::js::{atan2, cos, hypot, max, min, num_to_string, round, sin, to_number};
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

pub const MESH_LIMIT: usize = 40000;

fn jn(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(x) => to_number(x),
    }
}

fn opt(v: &Value, k: &str) -> Value {
    v.get(k).cloned().unwrap_or(Value::Null)
}

fn num(v: &Value, k: &str, d: f64) -> f64 {
    match v.get(k) {
        None => d,
        Some(x) => {
            let n = to_number(x);
            if n.is_nan() {
                d
            } else {
                n
            }
        }
    }
}

fn num_req(v: &Value, k: &str) -> f64 {
    match v.get(k) {
        None => f64::NAN,
        Some(x) => to_number(x),
    }
}

fn area2(poly: &[[f64; 2]]) -> f64 {
    let mut a = 0.0;
    for i in 0..poly.len() {
        let p = poly[i];
        let q = poly[(i + 1) % poly.len()];
        a += p[0] * q[1] - q[0] * p[1];
    }
    a
}

fn ccw(poly: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    if area2(&poly) < 0.0 {
        let mut r = poly;
        r.reverse();
        r
    } else {
        poly
    }
}

/// `inside(pt, poly)`: even-odd point in polygon.
pub fn inside(pt: [f64; 2], poly: &[[f64; 2]]) -> bool {
    let mut c = false;
    let n = poly.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[i];
        let b = poly[j];
        if ((a[1] > pt[1]) != (b[1] > pt[1])) && pt[0] < (b[0] - a[0]) * (pt[1] - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

fn pair(v: Option<&Value>) -> [f64; 2] {
    match v {
        Some(Value::Array(a)) => [jn(a.first()), jn(a.get(1))],
        Some(Value::Object(o)) => [jn(o.get("x")), jn(o.get("y"))],
        _ => [f64::NAN, f64::NAN],
    }
}

fn clean_loop(loop_in: &Value) -> Option<Vec<[f64; 2]>> {
    let Some(arr) = loop_in.as_array() else { return None };
    let pts: Vec<[f64; 2]> = arr.iter().map(|p| pair(Some(p))).filter(|p| p[0].is_finite() && p[1].is_finite()).collect();
    let mut out: Vec<[f64; 2]> = Vec::new();
    for p in pts {
        if let Some(q) = out.last() {
            if hypot(p[0] - q[0], p[1] - q[1]) <= 1e-6 {
                continue;
            }
        }
        out.push(p);
    }
    if out.len() > 2 {
        let f = out[0];
        let l = out[out.len() - 1];
        if hypot(f[0] - l[0], f[1] - l[1]) <= 1e-6 {
            out.pop();
        }
    }
    if out.is_empty() {
        return None;
    }
    let n = out.len();
    let mut s: Vec<[f64; 2]> = Vec::new();
    for i in 0..n {
        let p = out[i];
        let a = out[(i + n - 1) % n];
        let b = out[(i + 1) % n];
        let cross = (p[0] - a[0]) * (b[1] - a[1]) - (p[1] - a[1]) * (b[0] - a[0]);
        let h = hypot(b[0] - a[0], b[1] - a[1]);
        if cross.abs() > 1e-9 * h * h {
            s.push(p);
        }
    }
    if s.len() >= 3 && area2(&s).abs() > 1e-6 {
        Some(ccw(s))
    } else {
        None
    }
}

/// The turn (radians) that makes every edge run along u or v, or None.
fn square_turn(loops: &[Vec<[f64; 2]>]) -> Option<f64> {
    let mut best: Option<f64> = None;
    let mut len = 0.0;
    for l in loops {
        for i in 0..l.len() {
            let p = l[i];
            let q = l[(i + 1) % l.len()];
            let d = hypot(q[0] - p[0], q[1] - p[1]);
            if d > len {
                len = d;
                best = Some(atan2(q[1] - p[1], q[0] - p[0]));
            }
        }
    }
    let best = best?;
    let c = cos(-best);
    let s = sin(-best);
    for l in loops {
        for i in 0..l.len() {
            let p = l[i];
            let q = l[(i + 1) % l.len()];
            let dx = c * (q[0] - p[0]) - s * (q[1] - p[1]);
            let dy = s * (q[0] - p[0]) + c * (q[1] - p[1]);
            if min(dx.abs(), dy.abs()) > 1e-6 * max(1.0, hypot(dx, dy)) {
                return None;
            }
        }
    }
    Some(best)
}

fn mesh_points(v: &Value) -> Vec<[f64; 2]> {
    v.as_array().into_iter().flatten().map(|p| pair(Some(p))).collect()
}

/// `meshOutline(outline, { holes, size, points })`.
pub fn mesh_outline(outline_in: &Value, opts: &Value) -> Result<Value, Value> {
    let Some(outline) = clean_loop(outline_in) else {
        return Err(json!({ "code": "mesh-outline" }));
    };
    let holes_v = opt(opts, "holes");
    let size = num_req(opts, "size");
    if !(size > 0.0) {
        return Err(json!({ "code": "mesh-size" }));
    }
    let holes_arr = holes_v.as_array().cloned().unwrap_or_default();
    let mut holes: Vec<Vec<[f64; 2]>> = Vec::new();
    for h in &holes_arr {
        match clean_loop(h) {
            Some(c) => holes.push(c),
            None => return Err(json!({ "code": "mesh-holes" })),
        }
    }
    let points = mesh_points(&opts.get("points").cloned().unwrap_or(Value::Null));
    let mut warnings: Vec<Value> = Vec::new();
    let mut loops: Vec<Vec<[f64; 2]>> = vec![outline.clone()];
    loops.extend(holes.iter().cloned());
    let turn = square_turn(&loops);
    let out;
    if let Some(t) = turn {
        out = grid_mesh(&outline, &holes, size, &points, t)?;
    } else if !holes.is_empty() {
        return Err(json!({ "code": "mesh-holes" }));
    } else if outline.len() == 4 && points.is_empty() {
        out = transfinite(&outline, size);
    } else {
        out = split_mesh(&outline, size)?;
        warnings.push(json!({ "code": "mesh-irregular" }));
    }
    let quads = out.get("quads").and_then(Value::as_array).map_or(0, Vec::len);
    if quads > MESH_LIMIT {
        return Err(json!({ "code": "mesh-too-many", "n": quads }));
    }
    let quality = quality(&out);
    let mut o = out;
    if let Some(m) = o.as_object_mut() {
        m.insert("warnings".to_string(), json!(warnings));
        m.insert("quality".to_string(), quality);
    }
    Ok(o)
}

fn grid_mesh(outline: &[[f64; 2]], holes: &[Vec<[f64; 2]>], size: f64, points: &[[f64; 2]], turn_in: f64) -> Result<Value, Value> {
    let q = std::f64::consts::FRAC_PI_2;
    let mut turn = turn_in - round(turn_in / q) * q;
    if turn.abs() < 1e-12 {
        turn = 0.0;
    }
    let c = if turn != 0.0 { cos(turn) } else { 1.0 };
    let s = if turn != 0.0 { sin(turn) } else { 0.0 };
    let to_g = |p: [f64; 2]| -> [f64; 2] { [c * p[0] + s * p[1], -s * p[0] + c * p[1]] };
    let to_w = |p: [f64; 2]| -> [f64; 2] { [c * p[0] - s * p[1], s * p[0] + c * p[1]] };
    let o: Vec<[f64; 2]> = outline.iter().map(|&p| to_g(p)).collect();
    let h: Vec<Vec<[f64; 2]>> = holes.iter().map(|hl| hl.iter().map(|&p| to_g(p)).collect()).collect();
    let pt: Vec<[f64; 2]> = points.iter().map(|&p| to_g(p)).collect();
    let lines = |k: usize| -> Vec<f64> {
        let mut v: Vec<f64> = Vec::new();
        for p in &o {
            v.push(p[k]);
        }
        for hl in &h {
            for p in hl {
                v.push(p[k]);
            }
        }
        for p in &pt {
            v.push(p[k]);
        }
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
        let mut u: Vec<f64> = Vec::new();
        for x in v {
            if let Some(last) = u.last() {
                if x - last <= 1e-6 {
                    continue;
                }
            }
            u.push(x);
        }
        let mut fine: Vec<f64> = Vec::new();
        if let Some(&first) = u.first() {
            fine.push(first);
        }
        for i in 1..u.len() {
            let gap = (u[i] - u[i - 1]) / size - 1e-9;
            let n = max(1.0, gap.ceil());
            let nu = n as usize;
            for j in 1..=nu {
                fine.push(u[i - 1] + (u[i] - u[i - 1]) * j as f64 / nu as f64);
            }
        }
        fine
    };
    let xs = lines(0);
    let ys = lines(1);
    if xs.len().saturating_sub(1) * ys.len().saturating_sub(1) > 4 * MESH_LIMIT {
        return Err(json!({ "code": "mesh-too-many", "n": (xs.len() - 1) * (ys.len() - 1) }));
    }
    let mut id: HashMap<usize, usize> = HashMap::new();
    let mut nodes: Vec<[f64; 2]> = Vec::new();
    let mut quads: Vec<Value> = Vec::new();
    let mut node = |i: usize, j: usize| -> usize {
        let k = i * ys.len() + j;
        if let Some(&v) = id.get(&k) {
            return v;
        }
        let idx = nodes.len();
        id.insert(k, idx);
        nodes.push(to_w([xs[i], ys[j]]));
        idx
    };
    for i in 0..xs.len().saturating_sub(1) {
        for j in 0..ys.len().saturating_sub(1) {
            let m = [(xs[i] + xs[i + 1]) / 2.0, (ys[j] + ys[j + 1]) / 2.0];
            if !inside(m, &o) || h.iter().any(|hl| inside(m, hl)) {
                continue;
            }
            let a = node(i, j);
            let b = node(i + 1, j);
            let c2 = node(i + 1, j + 1);
            let d = node(i, j + 1);
            quads.push(json!([a, b, c2, d]));
        }
    }
    Ok(json!({ "kind": "grid", "nodes": nodes, "quads": quads }))
}

fn transfinite(o: &[[f64; 2]], size: f64) -> Value {
    let d = |a: [f64; 2], b: [f64; 2]| hypot(b[0] - a[0], b[1] - a[1]);
    let n = max(1.0, (max(d(o[0], o[1]), d(o[3], o[2])) / size - 1e-9).ceil());
    let m = max(1.0, (max(d(o[1], o[2]), d(o[0], o[3])) / size - 1e-9).ceil());
    let nu = n as usize;
    let mu = m as usize;
    let mut nodes: Vec<[f64; 2]> = Vec::new();
    let mut quads: Vec<Value> = Vec::new();
    for i in 0..=nu {
        for j in 0..=mu {
            let s = i as f64 / n;
            let t = j as f64 / m;
            nodes.push([
                (1.0 - s) * (1.0 - t) * o[0][0] + s * (1.0 - t) * o[1][0] + s * t * o[2][0] + (1.0 - s) * t * o[3][0],
                (1.0 - s) * (1.0 - t) * o[0][1] + s * (1.0 - t) * o[1][1] + s * t * o[2][1] + (1.0 - s) * t * o[3][1],
            ]);
        }
    }
    for i in 0..nu {
        for j in 0..mu {
            quads.push(json!([i * (mu + 1) + j, (i + 1) * (mu + 1) + j, (i + 1) * (mu + 1) + j + 1, i * (mu + 1) + j + 1]));
        }
    }
    json!({ "kind": "transfinite", "nodes": nodes, "quads": quads })
}

fn cross(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Ear clipping of a simple counter-clockwise polygon to triangles (index triples).
pub fn ear_clip(poly: &[[f64; 2]]) -> Result<Vec<[usize; 3]>, Value> {
    let mut idx: Vec<usize> = (0..poly.len()).collect();
    let mut tris: Vec<[usize; 3]> = Vec::new();
    let mut guard = 0u32;
    while idx.len() > 3 && guard < 10000 {
        guard += 1;
        let mut cut = false;
        for k in 0..idx.len() {
            let i0 = idx[(k + idx.len() - 1) % idx.len()];
            let i1 = idx[k];
            let i2 = idx[(k + 1) % idx.len()];
            let (a, b, c) = (poly[i0], poly[i1], poly[i2]);
            if cross(a, b, c) <= 1e-12 {
                continue;
            }
            let mut ok = true;
            for &j in &idx {
                if j == i0 || j == i1 || j == i2 {
                    continue;
                }
                let p = poly[j];
                if cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0 {
                    ok = false;
                    break;
                }
            }
            if !ok {
                continue;
            }
            tris.push([i0, i1, i2]);
            idx.remove(k);
            cut = true;
            break;
        }
        if !cut {
            return Err(json!({ "code": "mesh-outline" }));
        }
    }
    if idx.len() < 3 {
        return Err(json!({ "code": "mesh-outline" }));
    }
    tris.push([idx[0], idx[1], idx[2]]);
    Ok(tris)
}

fn split_mesh(outline: &[[f64; 2]], size: f64) -> Result<Value, Value> {
    let tris = ear_clip(outline)?;
    let mut longest = 0.0f64;
    for t in &tris {
        for e in 0..3 {
            let a = outline[t[e]];
            let b = outline[t[(e + 1) % 3]];
            longest = max(longest, hypot(b[0] - a[0], b[1] - a[1]));
        }
    }
    let k = max(1.0, (longest / 2.0 / size - 1e-9).ceil()) as usize;
    let mut key: HashMap<String, usize> = HashMap::new();
    let mut nodes: Vec<[f64; 2]> = Vec::new();
    let mut quads: Vec<Value> = Vec::new();
    let mut put = |p: [f64; 2]| -> usize {
        let s = format!("{},{}", num_to_string(round(p[0] * 1e4)), num_to_string(round(p[1] * 1e4)));
        if let Some(&v) = key.get(&s) {
            return v;
        }
        let idx = nodes.len();
        key.insert(s, idx);
        nodes.push(p);
        idx
    };
    let mid = |a: [f64; 2], b: [f64; 2]| -> [f64; 2] { [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0] };
    for [i, j, l] in tris {
        let a = outline[i];
        let b = outline[j];
        let c = outline[l];
        let g = [(a[0] + b[0] + c[0]) / 3.0, (a[1] + b[1] + c[1]) / 3.0];
        let quads4 = [[a, mid(a, b), g, mid(c, a)], [b, mid(b, c), g, mid(a, b)], [c, mid(c, a), g, mid(b, c)]];
        for q in quads4 {
            for ai in 0..k {
                for bi in 0..k {
                    let at = |s: f64, t: f64| -> [f64; 2] {
                        [
                            (1.0 - s) * (1.0 - t) * q[0][0] + s * (1.0 - t) * q[1][0] + s * t * q[2][0] + (1.0 - s) * t * q[3][0],
                            (1.0 - s) * (1.0 - t) * q[0][1] + s * (1.0 - t) * q[1][1] + s * t * q[2][1] + (1.0 - s) * t * q[3][1],
                        ]
                    };
                    let p0 = put(at(ai as f64 / k as f64, bi as f64 / k as f64));
                    let p1 = put(at((ai + 1) as f64 / k as f64, bi as f64 / k as f64));
                    let p2 = put(at((ai + 1) as f64 / k as f64, (bi + 1) as f64 / k as f64));
                    let p3 = put(at(ai as f64 / k as f64, (bi + 1) as f64 / k as f64));
                    quads.push(json!([p0, p1, p2, p3]));
                }
            }
        }
    }
    Ok(json!({ "kind": "split", "nodes": nodes, "quads": quads }))
}

fn quality(out: &Value) -> Value {
    let nodes: Vec<[f64; 2]> = out.get("nodes").and_then(Value::as_array).into_iter().flatten().map(|p| pair(Some(p))).collect();
    let quads = out.get("quads").and_then(Value::as_array).cloned().unwrap_or_default();
    let mut max_aspect = 1.0f64;
    let mut min_angle = 180.0f64;
    for q in &quads {
        let idx: Vec<usize> = q.as_array().into_iter().flatten().filter_map(Value::as_u64).map(|v| v as usize).collect();
        if idx.len() < 4 {
            continue;
        }
        let p: Vec<[f64; 2]> = idx.iter().map(|&i| nodes.get(i).copied().unwrap_or([0.0, 0.0])).collect();
        let mut lens = [0.0f64; 4];
        for i in 0..4 {
            let a = p[i];
            let b = p[(i + 1) % 4];
            lens[i] = hypot(b[0] - a[0], b[1] - a[1]);
        }
        let mut mx = lens[0];
        let mut mn = lens[0];
        for l in lens.iter().skip(1) {
            mx = max(mx, *l);
            mn = min(mn, *l);
        }
        max_aspect = max(max_aspect, mx / mn);
        for i in 0..4 {
            let a = p[(i + 3) % 4];
            let b = p[i];
            let c = p[(i + 1) % 4];
            let u = [a[0] - b[0], a[1] - b[1]];
            let v = [c[0] - b[0], c[1] - b[1]];
            let h = hypot(u[0], u[1]) * hypot(v[0], v[1]);
            let cs = max(-1.0, min(1.0, (u[0] * v[0] + u[1] * v[1]) / h));
            min_angle = min(min_angle, crate::js::acos(cs) * 180.0 / std::f64::consts::PI);
        }
    }
    json!({ "maxAspect": max_aspect, "minAngle": min_angle })
}

struct NodeFinder<'a> {
    json: &'a mut Value,
    grid: HashMap<String, Vec<usize>>,
    ids: HashSet<String>,
    cell: f64,
    tol: f64,
    added: usize,
}

fn cell_key(x: f64, y: f64, z: f64) -> [f64; 3] {
    [x, y, z]
}

impl<'a> NodeFinder<'a> {
    fn new(json: &'a mut Value, tol: f64) -> Self {
        if json.get("nodes").and_then(Value::as_array).is_none() {
            if let Some(o) = json.as_object_mut() {
                o.insert("nodes".to_string(), json!([]));
            }
        }
        let cell = max(tol, 1e-6) * 4.0;
        let mut grid: HashMap<String, Vec<usize>> = HashMap::new();
        let mut ids: HashSet<String> = HashSet::new();
        let nodes = json.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
        for (idx, n) in nodes.iter().enumerate() {
            let c = coords(n);
            let key = key_of(cell_key(c[0] / cell, c[1] / cell, c[2] / cell));
            grid.entry(key).or_default().push(idx);
            if let Some(id) = n.get("id") {
                ids.insert(crate::js::string_of(Some(id)));
            }
        }
        NodeFinder { json, grid, ids, cell, tol, added: 0 }
    }
    fn add_idx(&mut self, idx: usize) {
        let n = self.json.get("nodes").and_then(Value::as_array).and_then(|a| a.get(idx)).cloned().unwrap_or(Value::Null);
        let c = coords(&n);
        let key = key_of(cell_key(c[0] / self.cell, c[1] / self.cell, c[2] / self.cell));
        self.grid.entry(key).or_default().push(idx);
    }
    fn find(&mut self, x: f64, y: f64, z: f64, prefix: &str) -> String {
        let a = (x / self.cell).floor();
        let b = (y / self.cell).floor();
        let c = (z / self.cell).floor();
        for i in -1..=1 {
            for j in -1..=1 {
                for l in -1..=1 {
                    let key = key_of([a + i as f64, b + j as f64, c + l as f64]);
                    if let Some(list) = self.grid.get(&key).cloned() {
                        for n_idx in list {
                            let n = self
                                .json
                                .get("nodes")
                                .and_then(Value::as_array)
                                .and_then(|ar| ar.get(n_idx))
                                .cloned()
                                .unwrap_or(Value::Null);
                            let nc = coords(&n);
                            if hypot(hypot(nc[0] - x, nc[1] - y), nc[2] - z) <= self.tol {
                                return n.get("id").map(|v| crate::js::string_of(Some(v))).unwrap_or_default();
                            }
                        }
                    }
                }
            }
        }
        self.added += 1;
        let mut id = format!("{prefix}.{}", self.added);
        while self.ids.contains(&id) {
            self.added += 1;
            id = format!("{prefix}.{}", self.added);
        }
        self.ids.insert(id.clone());
        let node = json!({ "id": id.clone(), "x": x, "y": y, "z": z });
        let idx = if let Some(o) = self.json.as_object_mut() {
            if !o.get("nodes").is_some_and(Value::is_array) {
                o.insert("nodes".to_string(), json!([]));
            }
            match o.get_mut("nodes") {
                Some(Value::Array(nodes)) => {
                    nodes.push(node);
                    Some(nodes.len() - 1)
                }
                _ => None,
            }
        } else {
            None
        };
        if let Some(idx) = idx {
            self.add_idx(idx);
        }
        id
    }
}

fn coords(n: &Value) -> [f64; 3] {
    [
        n.get("x").map(|v| to_number(v)).unwrap_or(f64::NAN),
        n.get("y").map(|v| to_number(v)).unwrap_or(f64::NAN),
        n.get("z").map(|v| to_number(v)).unwrap_or(f64::NAN),
    ]
}

fn key_of(a: [f64; 3]) -> String {
    format!("{},{},{}", num_to_string(a[0]), num_to_string(a[1]), num_to_string(a[2]))
}

fn push_json_array(json: &mut Value, key: &str, item: Value) {
    if let Some(o) = json.as_object_mut() {
        if !o.get(key).is_some_and(Value::is_array) {
            o.insert(key.to_string(), json!([]));
        }
        if let Some(Value::Array(a)) = o.get_mut(key) {
            a.push(item);
        }
    }
}

fn mesh_node_ids(m: &Value) -> Vec<[f64; 2]> {
    m.get("nodes").and_then(Value::as_array).into_iter().flatten().map(|p| pair(Some(p))).collect()
}

fn add_plates(json: &mut Value, id: &str, quads: &Value, ids: &[String], opts: &Value) -> Vec<String> {
    let mut out = Vec::new();
    for (k, q) in quads.as_array().into_iter().flatten().enumerate() {
        let ns: Vec<String> = q
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .map(|i| ids.get(i as usize).cloned().unwrap_or_default())
            .collect();
        let pid = format!("{id}.p{}", k + 1);
        let mut plate = serde_json::Map::new();
        plate.insert("id".to_string(), json!(pid));
        plate.insert("nodes".to_string(), json!(ns));
        if let Some(t) = opts.get("t") {
            plate.insert("t".to_string(), t.clone());
        }
        if let Some(m) = opts.get("material") {
            plate.insert("material".to_string(), m.clone());
        }
        push_json_array(json, "plates", Value::Object(plate));
        out.push(pid);
    }
    out
}

/// `slabPlates(json, { id, outline, holes, z, t, material, size, points, tol })`.
pub fn slab_plates(json: &mut Value, opts: &Value) -> Result<Value, Value> {
    let id = opts.get("id").and_then(Value::as_str).unwrap_or("slab").to_string();
    let outline = opt(opts, "outline");
    let holes = opt(opts, "holes");
    let z = num(opts, "z", 0.0);
    let size = num_req(opts, "size");
    let points = opt(opts, "points");
    let tol = num(opts, "tol", 1.0);
    let m = mesh_outline(&outline, &json!({ "holes": holes, "size": size, "points": points }))?;
    let mut f = NodeFinder::new(json, tol);
    let node_ids: Vec<String> = mesh_node_ids(&m).iter().map(|p| f.find(p[0], p[1], z, &id)).collect();
    let added = f.added;
    drop(f);
    let quads = m.get("quads").cloned().unwrap_or(json!([]));
    let plates = add_plates(json, &id, &quads, &node_ids, opts);
    Ok(json!({ "nodes": added, "plates": plates, "kind": m.get("kind"), "warnings": m.get("warnings"),
        "quality": m.get("quality"), "nodeIds": node_ids }))
}

/// `wallPlates(json, { id, from, to, z0, z1, t, material, size, openings, points, tol })`.
pub fn wall_plates(json: &mut Value, opts: &Value) -> Result<Value, Value> {
    let id = opts.get("id").and_then(Value::as_str).unwrap_or("wall").to_string();
    let from = pair(opts.get("from"));
    let to = pair(opts.get("to"));
    let z0 = num(opts, "z0", 0.0);
    let z1 = num_req(opts, "z1");
    let size = num_req(opts, "size");
    let tol = num(opts, "tol", 1.0);
    let l = hypot(to[0] - from[0], to[1] - from[1]);
    let h = z1 - z0;
    if !(l > 0.0) || !(h > 0.0) {
        return Err(json!({ "code": "mesh-outline" }));
    }
    let outline = json!([[0.0, 0.0], [l, 0.0], [l, h], [0.0, h]]);
    let openings = opts.get("openings").and_then(Value::as_array).cloned().unwrap_or_default();
    let holes: Vec<Value> = openings
        .iter()
        .map(|o| {
            let n = |k: &str| o.get(k).map(|v| to_number(v)).unwrap_or(f64::NAN);
            json!([[n("u0"), n("v0")], [n("u1"), n("v0")], [n("u1"), n("v1")], [n("u0"), n("v1")]])
        })
        .collect();
    let points = opt(opts, "points");
    let m = mesh_outline(&outline, &json!({ "holes": holes, "size": size, "points": points }))?;
    let ex = [(to[0] - from[0]) / l, (to[1] - from[1]) / l];
    let mut f = NodeFinder::new(json, tol);
    let node_ids: Vec<String> =
        mesh_node_ids(&m).iter().map(|p| f.find(from[0] + ex[0] * p[0], from[1] + ex[1] * p[0], z0 + p[1], &id)).collect();
    let added = f.added;
    drop(f);
    let quads = m.get("quads").cloned().unwrap_or(json!([]));
    let plates = add_plates(json, &id, &quads, &node_ids, opts);
    Ok(json!({ "nodes": added, "plates": plates, "kind": m.get("kind"), "warnings": m.get("warnings"),
        "quality": m.get("quality"), "nodeIds": node_ids }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn near(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }

    #[test]
    fn mesh_oracle() {
        assert_eq!(MESH_LIMIT, 40000);
        let sq = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]];
        assert!(inside([1.0, 1.0], &sq));
        assert!(!inside([3.0, 1.0], &sq));
        // rectangle grid
        let m = mesh_outline(&json!([[0, 0], [4000, 0], [4000, 3000], [0, 3000]]), &json!({ "size": 1000 })).expect("rect");
        assert_eq!(m["kind"], json!("grid"));
        assert_eq!(m["nodes"].as_array().map_or(0, Vec::len), 20);
        assert_eq!(m["quads"].as_array().map_or(0, Vec::len), 12);
        assert_eq!(m["nodes"][5], json!([0.0, 2000.0]));
        assert_eq!(m["quads"][0], json!([0, 1, 2, 3]));
        assert_eq!(m["quads"][11], json!([14, 18, 19, 15]));
        assert_eq!(m["warnings"], json!([]));
        near(m["quality"]["maxAspect"].as_f64().unwrap_or(0.0), 1.0, 1e-12);
        near(m["quality"]["minAngle"].as_f64().unwrap_or(0.0), 90.0, 1e-12);
        // L-shape with column point
        let m = mesh_outline(
            &json!([[0, 0], [4000, 0], [4000, 2000], [2000, 2000], [2000, 4000], [0, 4000]]),
            &json!({ "size": 1500, "points": [[1500, 2500]] }),
        )
        .expect("L");
        assert_eq!(m["kind"], json!("grid"));
        assert_eq!(m["nodes"].as_array().map_or(0, Vec::len), 21);
        assert_eq!(m["quads"].as_array().map_or(0, Vec::len), 12);
        assert_eq!(m["nodes"][6], json!([1500.0, 2500.0]));
        assert_eq!(m["quads"][3], json!([7, 6, 8, 9]));
        near(m["quality"]["maxAspect"].as_f64().unwrap_or(0.0), 3.0, 1e-12);
        // rotated rectangle (grid turned)
        let a = 30.0f64 * std::f64::consts::PI / 180.0;
        let rot = |p: &[f64; 2]| -> Value { json!([cos(a) * p[0] - sin(a) * p[1], sin(a) * p[0] + cos(a) * p[1]]) };
        let rot_pts = json!([rot(&[0.0, 0.0]), rot(&[4000.0, 0.0]), rot(&[4000.0, 3000.0]), rot(&[0.0, 3000.0])]);
        let m = mesh_outline(&rot_pts, &json!({ "size": 1000 })).expect("rot");
        assert_eq!(m["kind"], json!("grid"));
        assert_eq!(m["nodes"].as_array().map_or(0, Vec::len), 20);
        assert_eq!(m["quads"].as_array().map_or(0, Vec::len), 12);
        near(m["nodes"][1][0].as_f64().unwrap_or(0.0), 866.0254037844384, 1e-9);
        near(m["nodes"][1][1].as_f64().unwrap_or(0.0), 499.9999999999996, 1e-9);
        near(m["nodes"][19][0].as_f64().unwrap_or(0.0), 1964.1016151377546, 1e-9);
        near(m["nodes"][19][1].as_f64().unwrap_or(0.0), 4598.076211353315, 1e-9);
        near(m["quality"]["maxAspect"].as_f64().unwrap_or(0.0), 1.0000000000000009, 1e-9);
        near(m["quality"]["minAngle"].as_f64().unwrap_or(0.0), 89.99999999999997, 1e-9);
        // convex trapezoid (transfinite)
        let m = mesh_outline(&json!([[0, 0], [3000, 0], [2500, 2000], [500, 2000]]), &json!({ "size": 1000 })).expect("trap");
        assert_eq!(m["kind"], json!("transfinite"));
        assert_eq!(m["nodes"].as_array().map_or(0, Vec::len), 16);
        assert_eq!(m["quads"].as_array().map_or(0, Vec::len), 9);
        near(m["nodes"][1][0].as_f64().unwrap_or(0.0), 166.66666666666666, 1e-12);
        near(m["nodes"][1][1].as_f64().unwrap_or(0.0), 666.6666666666666, 1e-12);
        near(m["nodes"][5][0].as_f64().unwrap_or(0.0), 1055.5555555555557, 1e-12);
        assert_eq!(m["quads"][0], json!([0, 4, 5, 1]));
        near(m["quality"]["maxAspect"].as_f64().unwrap_or(0.0), 1.4948186373673196, 1e-9);
        near(m["quality"]["minAngle"].as_f64().unwrap_or(0.0), 75.96375653207349, 1e-9);
        // grid with a rectangular hole and a point
        let m = mesh_outline(
            &json!([[0, 0], [3000, 0], [3000, 3000], [0, 3000]]),
            &json!({ "holes": [[[1000, 1000], [2000, 1000], [2000, 2000], [1000, 2000]]], "size": 1000, "points": [[500, 500]] }),
        )
        .expect("hole");
        assert_eq!(m["kind"], json!("grid"));
        assert_eq!(m["nodes"].as_array().map_or(0, Vec::len), 25);
        assert_eq!(m["quads"].as_array().map_or(0, Vec::len), 15);
        assert_eq!(m["quads"][4], json!([1, 10, 11, 2]));
        near(m["quality"]["maxAspect"].as_f64().unwrap_or(0.0), 2.0, 1e-12);
        // triangle: split mesh
        let m = mesh_outline(&json!([[0, 0], [3000, 1000], [500, 2500]]), &json!({ "size": 1000 })).expect("tri");
        assert_eq!(m["kind"], json!("split"));
        assert_eq!(m["warnings"], json!([{ "code": "mesh-irregular" }]));
        assert_eq!(m["nodes"].as_array().map_or(0, Vec::len), 19);
        assert_eq!(m["quads"].as_array().map_or(0, Vec::len), 12);
        near(m["nodes"][1][0].as_f64().unwrap_or(0.0), 750.0, 1e-12);
        near(m["nodes"][17][0].as_f64().unwrap_or(0.0), 916.6666666666667, 1e-12);
        assert_eq!(m["quads"][1], json!([3, 2, 4, 5]));
        assert_eq!(m["quads"][11], json!([17, 4, 8, 14]));
        near(m["quality"]["maxAspect"].as_f64().unwrap_or(0.0), 2.121320343559643, 1e-9);
        near(m["quality"]["minAngle"].as_f64().unwrap_or(0.0), 49.39870535499552, 1e-9);
        // ear clipping
        let poly = [[0.0, 0.0], [3.0, 0.0], [3.0, 1.0], [1.0, 1.0], [1.0, 3.0], [0.0, 3.0]];
        let tris = ear_clip(&poly).expect("ear");
        assert_eq!(tris, vec![[0, 1, 2], [0, 2, 3], [5, 0, 3], [3, 4, 5]]);
        // errors
        assert_eq!(mesh_outline(&json!([[0, 0], [1, 0]]), &json!({ "size": 1 })).err(), Some(json!({ "code": "mesh-outline" })));
        assert_eq!(mesh_outline(&json!([[0, 0], [1, 0], [1, 1]]), &json!({ "size": 0 })).err(), Some(json!({ "code": "mesh-size" })));
        assert_eq!(
            mesh_outline(&json!([[0, 0], [3000, 0], [500, 2500]]), &json!({ "holes": [[[1, 1], [2, 1], [2, 2]]], "size": 1000 })).err(),
            Some(json!({ "code": "mesh-holes" }))
        );
        assert_eq!(
            mesh_outline(&json!([[0, 0], [3000, 0], [500, 2500]]), &json!({ "holes": [[[1, 1], [2, 1]]], "size": 1000 })).err(),
            Some(json!({ "code": "mesh-holes" }))
        );
    }

    #[test]
    fn slab_wall_oracle() {
        let near = |a: f64, b: f64, t: f64| assert!((a - b).abs() <= t, "{a} vs {b}");
        let mut j = json!({ "nodes": [{ "id": "n0", "x": 0, "y": 0, "z": 0 }], "plates": [] });
        let sp = slab_plates(
            &mut j,
            &json!({ "id": "S1", "outline": [[0, 0], [2000, 0], [2000, 1000], [0, 1000]], "z": 0, "t": 150, "material": "co", "size": 1000 }),
        )
        .expect("slab");
        assert_eq!(sp["nodes"], json!(5));
        assert_eq!(sp["plates"], json!(["S1.p1", "S1.p2"]));
        assert_eq!(sp["kind"], json!("grid"));
        assert_eq!(sp["nodeIds"], json!(["n0", "S1.1", "S1.2", "S1.3", "S1.4", "S1.5"]));
        assert_eq!(j["nodes"].as_array().map_or(0, Vec::len), 6);
        assert_eq!(j["nodes"][1], json!({ "id": "S1.1", "x": 1000.0, "y": 0.0, "z": 0.0 }));
        assert_eq!(j["plates"][1], json!({ "id": "S1.p2", "nodes": ["S1.1", "S1.4", "S1.5", "S1.2"], "t": 150, "material": "co" }));
        let mut j2 = json!({ "nodes": [], "plates": [] });
        let wp = wall_plates(
            &mut j2,
            &json!({ "id": "W1", "from": [0, 0], "to": [4000, 0], "z0": 0, "z1": 3000, "t": 200, "material": "co",
                "size": 1500, "openings": [{ "u0": 1000, "u1": 2000, "v0": 900, "v1": 2100 }] }),
        )
        .expect("wall");
        assert_eq!(wp["nodes"], json!(20));
        assert_eq!(wp["plates"].as_array().map_or(0, Vec::len), 11);
        assert_eq!(wp["quality"]["maxAspect"].as_f64().unwrap_or(0.0), 1.2);
        assert_eq!(j2["nodes"][7], json!({ "id": "W1.8", "x": 0.0, "y": 0.0, "z": 3000.0 }));
        assert_eq!(j2["plates"][1]["nodes"], json!(["W1.4", "W1.3", "W1.5", "W1.6"]));
        near(wp["quality"]["minAngle"].as_f64().unwrap_or(0.0), 90.0, 1e-9);
    }
}
