//! `modeltakeoff/pick.js`: which element a ray from the 3D view hits (0.11 MT.3). DOM-free, so the answer is tested with
//! shapes whose hits are known by hand.
//!
//!   pick_element(elements, origin [x, y, z], dir [x, y, z], { skip(e) → bool }) → { id, t, point: [x, y, z] } | null
//!     elements: read.js elements (bbox, mesh { v: x y z nx ny nz per vertex, i }); an element with no mesh is not hit;
//!     skip() leaves out what is hidden.
//!   ray_box(origin, dir, box) → distance | null       slab test, the quick reject before an element's triangles
//!   ray_triangle(origin, dir, a, b, c) → distance | null     Möller–Trumbore, both faces (a mirrored placement flips winding)

use serde_json::{Value, json};

/// Slab test: the distance along the ray to the box, or None.
pub fn ray_box(o: [f64; 3], d: [f64; 3], b: &[f64]) -> Option<f64> {
    let mut t0 = 0.0f64;
    let mut t1 = f64::INFINITY;
    for k in 0..3 {
        let lo = b.get(k).copied().unwrap_or(0.0);
        let hi = b.get(k + 3).copied().unwrap_or(0.0);
        if d[k].abs() < 1e-12 {
            if o[k] < lo || o[k] > hi {
                return None;
            }
            continue;
        }
        let mut a = (lo - o[k]) / d[k];
        let mut c = (hi - o[k]) / d[k];
        if a > c {
            let x = a;
            a = c;
            c = x;
        }
        if a > t0 {
            t0 = a;
        }
        if c < t1 {
            t1 = c;
        }
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

/// Möller–Trumbore, both faces; a hit closer than 1e-9 is no hit.
pub fn ray_triangle(o: [f64; 3], d: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> Option<f64> {
    let e1x = b[0] - a[0];
    let e1y = b[1] - a[1];
    let e1z = b[2] - a[2];
    let e2x = c[0] - a[0];
    let e2y = c[1] - a[1];
    let e2z = c[2] - a[2];
    let px = d[1] * e2z - d[2] * e2y;
    let py = d[2] * e2x - d[0] * e2z;
    let pz = d[0] * e2y - d[1] * e2x;
    let det = e1x * px + e1y * py + e1z * pz;
    if det.abs() < 1e-14 {
        return None;
    }
    let inv = 1.0 / det;
    let tx = o[0] - a[0];
    let ty = o[1] - a[1];
    let tz = o[2] - a[2];
    let u = (tx * px + ty * py + tz * pz) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let qx = ty * e1z - tz * e1y;
    let qy = tz * e1x - tx * e1z;
    let qz = tx * e1y - ty * e1x;
    let v = (d[0] * qx + d[1] * qy + d[2] * qz) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = (e2x * qx + e2y * qy + e2z * qz) * inv;
    if t > 1e-9 { Some(t) } else { None }
}

fn vec3(v: &Value) -> Option<[f64; 3]> {
    let a = v.as_array()?;
    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?])
}

fn nums(v: &Value) -> Vec<f64> {
    v.as_array().cloned().unwrap_or_default().iter().map(|x| x.as_f64().unwrap_or(0.0)).collect()
}

/// `pickElement(elements, o, d, { skip })`: the nearest element hit, or null.
pub fn pick_element(elements: &Value, o: [f64; 3], d: [f64; 3], skip: Option<&dyn Fn(&Value) -> bool>) -> Value {
    let mut best: Option<(Value, f64)> = None;
    for e in elements.as_array().cloned().unwrap_or_default() {
        let has_mesh = e.get("mesh").is_some_and(|m| m.is_object());
        let bbox_v = e.get("bbox").cloned().unwrap_or(Value::Null);
        if !has_mesh || !bbox_v.is_array() || skip.is_some_and(|f| f(&e)) {
            continue;
        }
        let bbox = nums(&bbox_v);
        let Some(tb) = ray_box(o, d, &bbox) else { continue };
        if best.as_ref().is_some_and(|(_, bt)| tb > *bt) {
            continue;
        }
        let mesh = e.get("mesh").cloned().unwrap_or(Value::Null);
        let vv = mesh.get("v").map(nums).unwrap_or_default();
        let ii = mesh.get("i").map(nums).unwrap_or_default();
        let mut k = 0usize;
        while k + 2 < ii.len() {
            let (a0, b0, c0) = (ii[k] as usize * 6, ii[k + 1] as usize * 6, ii[k + 2] as usize * 6);
            let get3 = |base: usize| -> [f64; 3] {
                [vv.get(base).copied().unwrap_or(0.0), vv.get(base + 1).copied().unwrap_or(0.0), vv.get(base + 2).copied().unwrap_or(0.0)]
            };
            let t = ray_triangle(o, d, get3(a0), get3(b0), get3(c0));
            if let Some(t) = t {
                if !best.as_ref().is_some_and(|(_, bt)| t >= *bt) {
                    best = Some((e.get("id").cloned().unwrap_or(Value::Null), t));
                }
            }
            k += 3;
        }
    }
    match best {
        None => Value::Null,
        Some((id, t)) => json!({ "id": id, "t": t, "point": [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t] }),
    }
}

#[allow(dead_code)]
fn _unused3(v: &Value) -> Option<[f64; 3]> {
    vec3(v)
}
