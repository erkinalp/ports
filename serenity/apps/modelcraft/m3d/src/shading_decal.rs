//! shading/decal.js (0.7 MT.6) — decals: a picture projected onto the surfaces under it, wearing a material of its own. No
//! DOM, no three.js. Ported from `modelcraft-v0.14.0/app/shading/decal.js`: LIMIT (256 decals per file), LIFT (0.5 mm),
//! new_decal_id, make_decal (upright on walls, along X on level faces, turned by rot), clean_decal (the only way a decal from
//! a file gets in), decal_at (a point's [s, t] place on the decal, or none), decal_geometry (triangles clamped to the
//! decal's box by six axis clips, facing the projector, lifted a hair off the surface, UVs in metres) and decal_graph
//! (Picture → base colour and opacity, rough 0.6, UV mapping, one tile = the decal).

use serde_json::{Value, json};

use crate::js;
use crate::jsmath::JsMath;
use crate::shading_graph::{new_graph, output_node};
use crate::shading_nodes::{default_params, default_values};

pub const LIMIT: i64 = 256;
pub const LIFT: f64 = 0.0005;
const ALPHABET: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

fn is_decal_id(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 9 && b[0] == b'd' && b[1..].iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}
fn is_mat_id(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 9 && b[0] == b'm' && b[1..].iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
/// `unit(a)`: the vector made one long, or none when shorter than 1e-12.
fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let l = js::hypot3(a[0], a[1], a[2]);
    if l > 1e-12 { Some([a[0] / l, a[1] / l, a[2] / l]) } else { None }
}
/// `Number(x)` for a JSON value.
fn js_number(x: Option<&Value>) -> f64 {
    match x {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() { 0.0 } else { t.parse::<f64>().unwrap_or(f64::NAN) }
        }
        Some(Value::Array(a)) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                js_number(a.first())
            } else {
                f64::NAN
            }
        }
        Some(Value::Object(_)) => f64::NAN,
    }
}
fn num(x: Option<&Value>, lo: f64, hi: f64, d: f64) -> f64 {
    let v = js_number(x);
    if v.is_finite() { v.max(lo).min(hi) } else { d }
}
/// `vec(x)`: three finite numbers each under 1e7 in magnitude, or none.
fn vec3(x: Option<&Value>) -> Option<[f64; 3]> {
    let a = x?.as_array()?;
    if a.len() != 3 {
        return None;
    }
    let mut o = [0.0; 3];
    for (i, k) in a.iter().enumerate() {
        let v = k.as_f64()?;
        if !v.is_finite() || v.abs() >= 1e7 {
            return None;
        }
        o[i] = v;
    }
    Some(o)
}
fn arr3(x: Option<&Value>, def: [f64; 3]) -> [f64; 3] {
    match x.and_then(|v| v.as_array()) {
        Some(a) if a.len() == 3 => {
            let g = |i: usize| a.get(i).and_then(|k| k.as_f64()).unwrap_or(0.0);
            [g(0), g(1), g(2)]
        }
        _ => def,
    }
}
fn js_str(x: Option<&Value>) -> String {
    match x {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::Bool(b)) => if *b { "true" } else { "false" }.to_string(),
        Some(Value::Number(n)) => {
            let v = n.as_f64().unwrap_or(0.0);
            if v.is_finite() && v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") }
        }
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => a
            .iter()
            .map(|e| match e {
                Value::Null => String::new(),
                _ => js_str(Some(e)),
            })
            .collect::<Vec<_>>()
            .join(","),
        Some(Value::Object(_)) => "[object Object]".to_string(),
    }
}

/// `newDecalId(taken)`: 'd' and 8 base-36 digits from the random source, retried while `taken`.
pub fn new_decal_id(rng: &mut dyn FnMut() -> f64, taken: &dyn Fn(&str) -> bool) -> String {
    loop {
        let mut s = String::from("d");
        for _ in 0..8 {
            let idx = ((rng() * 36.0).floor() as i64).rem_euclid(36) as usize;
            s.push(ALPHABET[idx] as char);
        }
        if !taken(&s) {
            return s;
        }
    }
}

/// The decal's across direction: level along a wall (as planarUV), along X on a level face; turned by rot degrees about n.
pub fn across(n: [f64; 3], rot: f64, up: [f64; 3]) -> Option<[f64; 3]> {
    let mut u = if dot(n, up).abs() > 0.999 { [1.0, 0.0, 0.0] } else { unit(cross(up, n)).unwrap_or([0.0, 0.0, 0.0]) };
    if let Some(x) = unit(u) {
        u = x;
    } else {
        u = [1.0, 0.0, 0.0];
    }
    let v = cross(n, u);
    let a = (rot * core::f64::consts::PI) / 180.0;
    let (c, s) = (a.jcos(), a.jsin());
    unit([u[0] * c + v[0] * s, u[1] * c + v[1] * s, u[2] * c + v[2] * s])
}

/// `makeDecal({p, n, size, rot, path, material, name, up, id})`: the decal with the given id (a new one comes from
/// `new_decal_id`).
pub fn make_decal(o: &Value, id: &str) -> Value {
    let n_raw = arr3(o.get("n"), [0.0, 0.0, 1.0]);
    let nn = unit(n_raw).unwrap_or([0.0, 0.0, 1.0]);
    let size = o.get("size").and_then(|v| v.as_array());
    let w = num(size.and_then(|a| a.first()), 0.001, 1000.0, 1.0);
    let h = num(size.and_then(|a| a.get(1)), 0.001, 1000.0, 1.0);
    let rot = match o.get("rot") {
        Some(v) => js_number(Some(v)),
        None => 0.0,
    };
    let up = arr3(o.get("up"), [0.0, 0.0, 1.0]);
    let p = arr3(o.get("p"), [0.0, 0.0, 0.0]);
    let path: Value = match o.get("path") {
        Some(Value::Array(a)) => Value::Array(a.clone()),
        _ => json!([]),
    };
    let material = match o.get("material") {
        Some(Value::String(s)) => s.clone(),
        None => String::new(),
        Some(v) => js_str(Some(v)),
    };
    let name = match o.get("name") {
        Some(Value::String(s)) => s.clone(),
        None => String::new(),
        Some(v) => js_str(Some(v)),
    };
    let u = across(nn, rot, up).map(|a| json!([a[0], a[1], a[2]])).unwrap_or(Value::Null);
    json!({
        "id": id,
        "name": name.chars().take(80).collect::<String>(),
        "material": material,
        "path": path,
        "o": p,
        "n": nn,
        "u": u,
        "size": [w, h],
        "depth": (w.min(h) / 2.0).max(0.01),
        "angle": 70,
    })
}

/// `cleanDecal(untrusted)` → decal | None: the only way a decal from a file gets in.
pub fn clean_decal(x: Option<&Value>) -> Option<Value> {
    let o = x?.as_object()?;
    let id = o.get("id")?.as_str().filter(|s| is_decal_id(s))?.to_string();
    let material = o.get("material")?.as_str().filter(|s| is_mat_id(s))?.to_string();
    let oo = vec3(o.get("o"))?;
    let n = unit(vec3(o.get("n"))?)?;
    let u0 = unit(vec3(o.get("u"))?)?;
    // u made square to n (a file may carry them slightly off)
    let d = dot(u0, n);
    let u = unit([u0[0] - n[0] * d, u0[1] - n[1] * d, u0[2] - n[2] * d])?;
    let mut path: Vec<Value> = Vec::new();
    match o.get("path") {
        Some(Value::Array(a)) if a.len() <= 32 => {
            for k in a {
                match k {
                    Value::String(s) => path.push(json!(s.chars().take(64).collect::<String>())),
                    Value::Number(n) if n.as_f64().is_some_and(|v| v.is_finite() && v.fract() == 0.0) => path.push(k.clone()),
                    _ => return None,
                }
            }
        }
        _ => return None,
    }
    let size = match o.get("size") {
        Some(Value::Array(a)) if a.len() == 2 => [num(a.first(), 0.001, 1000.0, 1.0), num(a.get(1), 0.001, 1000.0, 1.0)],
        _ => [1.0, 1.0],
    };
    let name = match o.get("name") {
        Some(Value::String(s)) => s.chars().take(80).collect::<String>(),
        _ => String::new(),
    };
    let depth = num(o.get("depth"), 0.001, 100.0, size[0].min(size[1]) / 2.0);
    let angle = num(o.get("angle"), 1.0, 89.0, 70.0);
    Some(json!({
        "id": id, "name": name, "material": material, "path": path, "o": oo, "n": n, "u": u, "size": size,
        "depth": depth, "angle": angle,
    }))
}

/// `decalAt(decal, p)`: a point's place on the decal (0–1 each way), None outside its box.
pub fn decal_at(d: &Value, p: [f64; 3]) -> Option<[f64; 2]> {
    let n = arr3(d.get("n"), [0.0, 0.0, 1.0]);
    let u = arr3(d.get("u"), [1.0, 0.0, 0.0]);
    let o = arr3(d.get("o"), [0.0; 3]);
    let sz = d.get("size").and_then(|v| v.as_array());
    let w = sz.and_then(|a| a.first()).and_then(|v| v.as_f64()).unwrap_or(1.0);
    let h = sz.and_then(|a| a.get(1)).and_then(|v| v.as_f64()).unwrap_or(1.0);
    let depth = d.get("depth").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let v = cross(n, u);
    let q = [p[0] - o[0], p[1] - o[1], p[2] - o[2]];
    let x = dot(q, u) / w + 0.5;
    let y = dot(q, v) / h + 0.5;
    let z = dot(q, n);
    if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) && z.abs() <= depth { Some([x, y]) } else { None }
}

const MAXP: usize = 12;
/// Keep the part of polygon src (k corners) with s·(coordinate axis) ≤ lim. → corners in dst.
fn clip_axis(src: &[f64; MAXP * 3], k: usize, dst: &mut [f64; MAXP * 3], axis: usize, s: f64, lim: f64) -> usize {
    let mut m = 0usize;
    for i in 0..k {
        let j = (i + 1) % k;
        let a = s * src[i * 3 + axis] - lim;
        let b = s * src[j * 3 + axis] - lim;
        if a <= 0.0 {
            for c in 0..3 {
                dst[m * 3 + c] = src[i * 3 + c];
            }
            m += 1;
        }
        if (a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0) {
            let t = a / (a - b);
            for c in 0..3 {
                dst[m * 3 + c] = src[i * 3 + c] + (src[j * 3 + c] - src[i * 3 + c]) * t;
            }
            m += 1;
        }
        if m >= MAXP - 1 {
            break;
        }
    }
    m
}

/// The clipped decal geometry: positions, normals and UVs (f32) and the triangle count.
#[derive(Clone, Debug, Default)]
pub struct DecalGeom {
    pub pos: Vec<f32>,
    pub nor: Vec<f32>,
    pub uv: Vec<f32>,
    pub n: usize,
}

/// `decalGeometry(decal, tris)`: the triangles inside the decal's box that face the projector, clipped to the box and
/// lifted `LIFT` off the surface; tris = flat [ax, ay, az, bx, …] in the decal's definition's coordinates.
pub fn decal_geometry(d: &Value, tris: &[f64]) -> DecalGeom {
    let n = arr3(d.get("n"), [0.0, 0.0, 1.0]);
    let u = arr3(d.get("u"), [1.0, 0.0, 0.0]);
    let o = arr3(d.get("o"), [0.0; 3]);
    let sz = d.get("size").and_then(|v| v.as_array());
    let w = sz.and_then(|a| a.first()).and_then(|v| v.as_f64()).unwrap_or(1.0);
    let h = sz.and_then(|a| a.get(1)).and_then(|v| v.as_f64()).unwrap_or(1.0);
    let depth = d.get("depth").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let angle = d.get("angle").and_then(|v| v.as_f64()).unwrap_or(70.0);
    let v = cross(n, u);
    let hw = w / 2.0;
    let hh = h / 2.0;
    let cos_max = ((angle * core::f64::consts::PI) / 180.0).jcos();
    let mut out = DecalGeom::default();
    let mut a_buf = [0.0f64; MAXP * 3];
    let mut b_buf = [0.0f64; MAXP * 3];
    let nt = tris.len() / 9;
    let tri = |t: &[f64], i: usize| -> [f64; 3] {
        let b = i * 9;
        [t.get(b).copied().unwrap_or(0.0), t.get(b + 1).copied().unwrap_or(0.0), t.get(b + 2).copied().unwrap_or(0.0)]
    };
    for i in 0..nt {
        let p0 = tri(tris, i);
        let e1 = [
            tris.get(i * 9 + 3).copied().unwrap_or(0.0) - p0[0],
            tris.get(i * 9 + 4).copied().unwrap_or(0.0) - p0[1],
            tris.get(i * 9 + 5).copied().unwrap_or(0.0) - p0[2],
        ];
        let e2 = [
            tris.get(i * 9 + 6).copied().unwrap_or(0.0) - p0[0],
            tris.get(i * 9 + 7).copied().unwrap_or(0.0) - p0[1],
            tris.get(i * 9 + 8).copied().unwrap_or(0.0) - p0[2],
        ];
        let Some(fn_) = unit(cross(e1, e2)) else { continue };
        if dot(fn_, n) < cos_max {
            continue;
        }
        // into decal space; a quick box reject before clipping
        for c in 0..3 {
            let b = i * 9 + c * 3;
            let q = [
                tris.get(b).copied().unwrap_or(0.0) - o[0],
                tris.get(b + 1).copied().unwrap_or(0.0) - o[1],
                tris.get(b + 2).copied().unwrap_or(0.0) - o[2],
            ];
            a_buf[c * 3] = dot(q, u);
            a_buf[c * 3 + 1] = dot(q, v);
            a_buf[c * 3 + 2] = dot(q, n);
        }
        let mut rejected = false;
        for ax in 0..3 {
            let lim = if ax == 0 {
                hw
            } else if ax == 1 {
                hh
            } else {
                depth
            };
            if a_buf[ax] > lim && a_buf[3 + ax] > lim && a_buf[6 + ax] > lim {
                rejected = true;
                break;
            }
            if a_buf[ax] < -lim && a_buf[3 + ax] < -lim && a_buf[6 + ax] < -lim {
                rejected = true;
                break;
            }
        }
        if rejected {
            continue;
        }
        let mut k = 3usize;
        k = clip_axis(&a_buf, k, &mut b_buf, 0, 1.0, hw);
        if k < 3 {
            continue;
        }
        k = clip_axis(&b_buf, k, &mut a_buf, 0, -1.0, hw);
        if k < 3 {
            continue;
        }
        k = clip_axis(&a_buf, k, &mut b_buf, 1, 1.0, hh);
        if k < 3 {
            continue;
        }
        k = clip_axis(&b_buf, k, &mut a_buf, 1, -1.0, hh);
        if k < 3 {
            continue;
        }
        k = clip_axis(&a_buf, k, &mut b_buf, 2, 1.0, depth);
        if k < 3 {
            continue;
        }
        k = clip_axis(&b_buf, k, &mut a_buf, 2, -1.0, depth);
        if k < 3 {
            continue;
        }
        // a fan, back in the definition's coordinates, lifted along the face's normal
        for j in 1..k - 1 {
            for c in [0usize, j, j + 1] {
                let x = a_buf[c * 3];
                let y = a_buf[c * 3 + 1];
                let z = a_buf[c * 3 + 2];
                for a in 0..3 {
                    out.pos.push((o[a] + u[a] * x + v[a] * y + n[a] * z + fn_[a] * LIFT) as f32);
                }
                out.nor.push(fn_[0] as f32);
                out.nor.push(fn_[1] as f32);
                out.nor.push(fn_[2] as f32);
                out.uv.push((x + hw) as f32);
                out.uv.push((y + hh) as f32);
            }
        }
    }
    out.n = out.pos.len() / 9;
    out
}

/// `decalGraph(name, imageKey, size)`: the decal's own material — its picture as the base colour and the cut-out, a
/// satin finish, one tile = the decal.
pub fn decal_graph(name: &str, image_key: &str, size: [f64; 2]) -> Value {
    let mut g = new_graph(name);
    if let Some(out) = output_node(&g).cloned() {
        let _ = out;
        if let Some(nodes) = g.get_mut("nodes").and_then(|v| v.as_array_mut()) {
            if let Some(o) = nodes.first_mut().and_then(|n| n.as_object_mut()) {
                o.insert("x".to_string(), json!(360));
                if let Some(params) = o.get_mut("params").and_then(|p| p.as_object_mut()) {
                    params.insert("width".to_string(), json!(size[0]));
                    params.insert("height".to_string(), json!(size[1]));
                    params.insert("mapping".to_string(), json!("uv"));
                }
                if let Some(vals) = o.get_mut("values").and_then(|p| p.as_object_mut()) {
                    vals.insert("specular_roughness".to_string(), json!(0.6));
                }
            }
        }
    }
    let mut params = default_params("image");
    if let Some(m) = params.as_object_mut() {
        m.insert("image".to_string(), json!(image_key));
    }
    if let Some(nodes) = g.get_mut("nodes").and_then(|v| v.as_array_mut()) {
        nodes.push(json!({"id": 2, "type": "image", "x": 40, "y": 40, "values": default_values("image"), "params": params}));
    }
    if let Some(links) = g.get_mut("links").and_then(|v| v.as_array_mut()) {
        links.push(json!({"from": [2, "color"], "to": [1, "base_color"]}));
        links.push(json!({"from": [2, "alpha"], "to": [1, "geometry_opacity"]}));
    }
    g
}
