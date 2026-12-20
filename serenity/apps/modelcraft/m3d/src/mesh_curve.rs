//! mesh/curve.js (0.7 MD.6) — curve objects: Bézier, NURBS and poly splines that make a mesh by being given a thickness
//! (bevel), a width (extrude), a taper along them, or — closed and flat — filled. Curves are plain JSON data (the shape
//! cleanCurve makes, kept in undo and the file). Ported from `modelcraft-v0.14.0/app/mesh/curve.js`: cleanCurve,
//! newCurve, handles, sample (poly, Bézier, NURBS by de Boor), curveMesh (sweep with rotation-minimizing frames by double
//! reflection, taper, bevel/extrude profiles, caps, and filled outlines with holes by ear clipping), curveLines,
//! insertAfter, addPoint, fromPoints, reverse and toType.

use crate::jsmath::JsMath;
use crate::mesh_ws::Mesh;
use serde_json::{Value, json};

pub const TYPES: [&str; 3] = ["bezier", "nurbs", "poly"];
pub const HANDLES: [&str; 3] = ["auto", "vector", "free"];
pub const LIMITS: (usize, usize, f64) = (500, 20000, 64.0);

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}
fn fin(v: Option<&Value>, d: f64, lim: f64) -> f64 {
    match v.and_then(|x| x.as_f64()) {
        Some(x) if x.is_finite() && x.abs() <= lim => x,
        _ => d,
    }
}
fn v3(x: Option<&Value>, d: Option<[f64; 3]>) -> Option<[f64; 3]> {
    if let Some(a) = x.and_then(|v| v.as_array())
        && a.len() == 3
        && a.iter().all(|y| y.as_f64().is_some_and(|z| z.is_finite() && z.abs() <= 1e7))
    {
        return Some([a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0)]);
    }
    d
}

fn v_add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn v_sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn v_mul(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn v_dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn v_cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn v_len(a: [f64; 3]) -> f64 {
    crate::js::hypot3(a[0], a[1], a[2])
}
fn v_norm(a: [f64; 3]) -> [f64; 3] {
    let l = v_len(a);
    if l > 0.0 { v_mul(a, 1.0 / l) } else { [0.0, 0.0, 0.0] }
}
fn v_lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn pts_of(sp: &Value) -> Vec<Value> {
    sp.get("points").and_then(|v| v.as_array()).cloned().unwrap_or_default()
}
fn pp(pt: &Value, key: &str) -> [f64; 3] {
    v3(pt.get(key), None).unwrap_or([0.0; 3])
}
fn set_field(o: &mut Value, k: &str, v: Value) {
    if let Some(m) = o.as_object_mut() {
        m.insert(k.to_string(), v);
    }
}
fn set3(o: &mut Value, k: &str, v: [f64; 3]) {
    set_field(o, k, json!([v[0], v[1], v[2]]));
}
fn pt(p: [f64; 3]) -> Value {
    json!({"p": p, "hl": p, "hr": p, "h": "auto", "w": 1.0, "radius": 1.0, "tilt": 0.0})
}

/// `cleanCurve(x)`: a curve from a file or the clipboard (untrusted): bad points and splines left out; None when
/// nothing is left.
pub fn clean_curve(x: &Value) -> Option<Value> {
    let obj = x.as_object()?;
    let sin = obj.get("splines")?.as_array()?;
    let mut splines: Vec<Value> = Vec::new();
    let mut total = 0usize;
    for s in sin.iter().take(LIMITS.0) {
        let Some(so) = s.as_object() else { continue };
        let Some(ty) = so.get("type").and_then(|v| v.as_str()) else { continue };
        if !TYPES.contains(&ty) {
            continue;
        }
        let Some(spoints) = so.get("points").and_then(|v| v.as_array()) else { continue };
        let mut points: Vec<Value> = Vec::new();
        for q in spoints {
            if total >= LIMITS.1 {
                break;
            }
            let Some(p) = v3(q.get("p"), None) else { continue };
            let hl = v3(q.get("hl"), Some(p)).unwrap_or(p);
            let hr = v3(q.get("hr"), Some(p)).unwrap_or(p);
            let h = match q.get("h").and_then(|v| v.as_str()) {
                Some(h) if HANDLES.contains(&h) => h.to_string(),
                _ => "auto".to_string(),
            };
            let w = fin(q.get("w"), 1.0, 1e6).max(1e-6);
            let radius = fin(q.get("radius"), 1.0, 1e6).max(0.0);
            let tilt = fin(q.get("tilt"), 0.0, 1e4);
            points.push(json!({"p": p, "hl": hl, "hr": hr, "h": h, "w": w, "radius": radius, "tilt": tilt}));
            total += 1;
        }
        if points.len() < 2 {
            continue;
        }
        let resolution = fin(so.get("resolution"), 12.0, 1e7).clamp(1.0, LIMITS.2).round();
        let order = fin(so.get("order"), 4.0, 1e7).clamp(2.0, 6.0).round();
        splines.push(json!({
            "type": ty,
            "cyclic": truthy(so.get("cyclic")),
            "resolution": resolution,
            "order": order,
            "points": points,
        }));
    }
    if splines.is_empty() {
        return None;
    }
    let mut taper: Vec<f64> = match obj.get("taper").and_then(|v| v.as_array()) {
        Some(a) => a.iter().take(64).map(|t| fin(Some(t), 1.0, 1e4).max(0.0)).collect(),
        None => vec![1.0],
    };
    if taper.is_empty() {
        taper = vec![1.0];
    }
    let text = match obj.get("text").and_then(|v| v.as_object()) {
        Some(t) => match t.get("string").and_then(|v| v.as_str()) {
            Some(s) => {
                let cleaned: String = s
                    .chars()
                    .map(|c| {
                        let u = c as u32;
                        if u <= 0x09 || (0x0b..=0x1f).contains(&u) { ' ' } else { c }
                    })
                    .take(2000)
                    .collect();
                Some(json!({
                    "string": cleaned,
                    "height": fin(t.get("height"), 1.0, 1e7).max(1e-6),
                    "weight": fin(t.get("weight"), 0.14, 1e7).clamp(0.01, 0.5),
                }))
            }
            None => None,
        },
        None => None,
    };
    let bevel = obj.get("bevel");
    let extrude = fin(obj.get("extrude"), 0.0, 1e6).max(0.0);
    let mut out = json!({
        "dim": if obj.get("dim").and_then(|v| v.as_str()) == Some("2d") { "2d" } else { "3d" },
        "fill": truthy(obj.get("fill")),
        "extrude": extrude,
        "bevel": {
            "depth": fin(bevel.and_then(|b| b.get("depth")), 0.0, 1e6).max(0.0),
            "resolution": fin(bevel.and_then(|b| b.get("resolution")), 4.0, 1e7).clamp(0.0, 16.0).round(),
        },
        "caps": obj.get("caps").and_then(|v| v.as_bool()) != Some(false),
        "taper": taper,
        "splines": splines,
    });
    if let Some(t) = text {
        set_field(&mut out, "text", t);
    }
    if let Some(inf) = obj.get("inflate")
        && let Some(ci) = crate::mesh_inflate::clean_inflate(inf)
    {
        set_field(&mut out, "inflate", ci);
    }
    Some(out)
}

/// `newCurve(kind, size)`: a new curve of `size` (m): 'bezier' (an S), 'bezier-circle', 'nurbs' (an S), 'nurbs-circle',
/// 'path' (a straight NURBS).
pub fn new_curve(kind: &str, size: f64) -> Value {
    let s = size;
    let base =
        json!({"dim": "3d", "fill": false, "extrude": 0.0, "bevel": {"depth": s / 40.0, "resolution": 4.0}, "caps": true, "taper": [1.0]});
    let with = |spline: Value, dim: &str| -> Value {
        let mut c = base.clone();
        set_field(&mut c, "dim", json!(dim));
        set_field(&mut c, "splines", json!([spline]));
        c
    };
    if kind == "bezier-circle" || kind == "nurbs-circle" {
        let r = s / 2.0;
        if kind == "bezier-circle" {
            let k = r * 0.5522847498; // the cubic that best fits a quarter circle
            let p = [[r, 0.0, 0.0], [0.0, r, 0.0], [-r, 0.0, 0.0], [0.0, -r, 0.0]];
            let t = [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [1.0, 0.0, 0.0]];
            let points: Vec<Value> = (0..4)
                .map(|i| {
                    let q = p[i];
                    let ti = v_mul(t[i], k);
                    json!({"p": q, "hl": v_sub(q, ti), "hr": v_add(q, ti), "h": "free", "w": 1.0, "radius": 1.0, "tilt": 0.0})
                })
                .collect();
            return with(json!({"type": "bezier", "cyclic": true, "resolution": 12.0, "order": 4.0, "points": points}), "2d");
        }
        // eight points on a regular octagon, order 3, uniform knots: the octagon is made 1 / 0.9254 of the radius
        let rr = r / 0.9254;
        let points: Vec<Value> = (0..8)
            .map(|i| {
                let a = (i as f64 * core::f64::consts::PI) / 4.0;
                pt([rr * a.jcos(), rr * a.jsin(), 0.0])
            })
            .collect();
        return with(json!({"type": "nurbs", "cyclic": true, "resolution": 12.0, "order": 3.0, "points": points}), "2d");
    }
    if kind == "path" {
        let points: Vec<Value> = (0..5).map(|i| pt([((i as f64 - 2.0) * s) / 4.0, 0.0, 0.0])).collect();
        return with(json!({"type": "nurbs", "cyclic": false, "resolution": 12.0, "order": 4.0, "points": points}), "3d");
    }
    let p = [[-s / 2.0, 0.0, 0.0], [-s / 6.0, s / 4.0, 0.0], [s / 6.0, -s / 4.0, 0.0], [s / 2.0, 0.0, 0.0]];
    let points: Vec<Value> = p.iter().map(|q| pt(*q)).collect();
    let ty = if kind == "nurbs" { "nurbs" } else { "bezier" };
    with(json!({"type": ty, "cyclic": false, "resolution": 12.0, "order": 4.0, "points": points}), "3d")
}

/// `handles(sp)`: place auto and vector handles (free ones are kept), as a copy.
pub fn handles(sp: &Value) -> Value {
    let mut s = sp.clone();
    let mut points = pts_of(&s);
    let n = points.len();
    let cyclic = truthy(s.get("cyclic"));
    for i in 0..n {
        let h = points[i].get("h").and_then(|v| v.as_str()).unwrap_or("auto").to_string();
        if h == "free" {
            continue;
        }
        let p = pp(&points[i], "p");
        let prev = if i > 0 {
            Some(pp(&points[i - 1], "p"))
        } else if cyclic {
            Some(pp(&points[n - 1], "p"))
        } else {
            None
        };
        let next = if i < n - 1 {
            Some(pp(&points[i + 1], "p"))
        } else if cyclic {
            Some(pp(&points[0], "p"))
        } else {
            None
        };
        if h == "vector" {
            let hl = prev.map(|q| v_lerp(p, q, 1.0 / 3.0)).unwrap_or(p);
            let hr = next.map(|q| v_lerp(p, q, 1.0 / 3.0)).unwrap_or(p);
            set3(&mut points[i], "hl", hl);
            set3(&mut points[i], "hr", hr);
            continue;
        }
        // auto: along the line from the point before to the point after, a third of each side's length
        let d = v_norm(v_sub(next.unwrap_or(p), prev.unwrap_or(p)));
        let hl = match prev {
            Some(q) => v_sub(p, v_mul(d, v_len(v_sub(p, q)) / 3.0)),
            None => p,
        };
        let hr = match next {
            Some(q) => v_add(p, v_mul(d, v_len(v_sub(q, p)) / 3.0)),
            None => p,
        };
        set3(&mut points[i], "hl", hl);
        set3(&mut points[i], "hr", hr);
    }
    set_field(&mut s, "points", json!(points));
    s
}

fn bez(a: [f64; 3], b: [f64; 3], c: [f64; 3], d: [f64; 3], t: f64) -> [f64; 3] {
    let u = 1.0 - t;
    let mut r = [0.0; 3];
    for k in 0..3 {
        r[k] = u * u * u * a[k] + 3.0 * u * u * t * b[k] + 3.0 * u * t * t * c[k] + t * t * t * d[k];
    }
    r
}

/// The knots of a NURBS spline: clamped (open) or uniform periodic (cyclic, points wrapped).
fn knots(n: usize, k: usize, cyclic: bool) -> Vec<f64> {
    if cyclic {
        return (0..n + k).map(|i| i as f64).collect();
    }
    let m = n + k;
    let mut u = Vec::with_capacity(m);
    for i in 0..m {
        let v = if i < k {
            0.0
        } else if i >= n {
            (n as i64 - k as i64 + 1) as f64
        } else {
            (i as i64 - k as i64 + 1) as f64
        };
        u.push(v);
    }
    u
}

/// de Boor at u (homogeneous points [x w, y w, z w, w]).
fn de_boor(p: &[[f64; 4]], u: &[f64], k: usize, uval: f64) -> [f64; 3] {
    let deg = k - 1;
    let mut s = deg;
    while s < p.len().saturating_sub(1) && uval >= u.get(s + 1).copied().unwrap_or(f64::INFINITY) {
        s += 1;
    }
    let base = s.saturating_sub(deg);
    let mut d: Vec<[f64; 4]> = (0..=deg).map(|j| p.get(base + j).copied().unwrap_or([0.0; 4])).collect();
    for r in 1..=deg {
        for j in (r..=deg).rev() {
            let i = s - deg + j;
            let ui = u.get(i).copied().unwrap_or(0.0);
            let den = u.get(i + deg - r + 1).copied().unwrap_or(0.0) - ui;
            let a = if den > 0.0 { (uval - ui) / den } else { 0.0 };
            let prev = d[j - 1];
            let cur = d[j];
            for c in 0..4 {
                d[j][c] = (1.0 - a) * prev[c] + a * cur[c];
            }
        }
    }
    let q = d[deg];
    [q[0] / q[3], q[1] / q[3], q[2] / q[3]]
}

/// One sample of a spline: the point, tangent, arc length 0…1 and the radius and tilt between its control points.
#[derive(Clone, Debug, PartialEq)]
pub struct SamplePt {
    pub p: [f64; 3],
    pub t: [f64; 3],
    pub s: f64,
    pub radius: f64,
    pub tilt: f64,
}

#[derive(Clone, Debug, Default)]
pub struct SampleOut {
    pub pts: Vec<SamplePt>,
    pub closed: bool,
    pub length: f64,
}

struct RawPt {
    p: [f64; 3],
    radius: f64,
    tilt: f64,
}

/// Points along a spline with their tangents, arc length (s, 0…1) and the radius and tilt between its control points.
pub fn sample(sp: &Value) -> SampleOut {
    let points = pts_of(sp);
    let n = points.len();
    if n < 2 {
        return SampleOut::default();
    }
    let res = {
        let r = sp.get("resolution").and_then(|v| v.as_f64()).filter(|x| *x != 0.0 && x.is_finite()).unwrap_or(12.0);
        r.max(1.0)
    };
    let ty = sp.get("type").and_then(|v| v.as_str()).unwrap_or("");
    let cyclic = truthy(sp.get("cyclic"));
    let attr = |i: usize, j: usize, f: f64| -> (f64, f64) {
        let ri = points.get(i).map(|q| fin(q.get("radius"), 1.0, 1e7)).unwrap_or(1.0);
        let rj = points.get(j).map(|q| fin(q.get("radius"), 1.0, 1e7)).unwrap_or(1.0);
        let ti = points.get(i).map(|q| fin(q.get("tilt"), 0.0, 1e7)).unwrap_or(0.0);
        let tj = points.get(j).map(|q| fin(q.get("tilt"), 0.0, 1e7)).unwrap_or(0.0);
        (ri + (rj - ri) * f, ti + (tj - ti) * f)
    };
    let mut out: Vec<RawPt> = Vec::new();
    if ty == "poly" {
        let segs = if cyclic { n } else { n - 1 };
        for i in 0..segs {
            let (radius, tilt) = attr(i, i, 0.0);
            out.push(RawPt { p: pp(&points[i], "p"), radius, tilt });
        }
        if !cyclic {
            let (radius, tilt) = attr(n - 1, n - 1, 0.0);
            out.push(RawPt { p: pp(&points[n - 1], "p"), radius, tilt });
        }
    } else if ty == "bezier" {
        let s = handles(sp);
        let spoints = pts_of(&s);
        let segs = if cyclic { n } else { n - 1 };
        let isegs = res.ceil() as usize;
        for i in 0..segs {
            let a = &spoints[i];
            let b = &spoints[(i + 1) % n];
            let (ap, ahr, bhl, bp) = (pp(a, "p"), pp(a, "hr"), pp(b, "hl"), pp(b, "p"));
            for k in 0..isegs {
                let f = k as f64 / res;
                let (radius, tilt) = attr(i, (i + 1) % n, f);
                out.push(RawPt { p: bez(ap, ahr, bhl, bp, f), radius, tilt });
            }
        }
        if !cyclic {
            let (radius, tilt) = attr(n - 1, n - 1, 0.0);
            out.push(RawPt { p: pp(&spoints[n - 1], "p"), radius, tilt });
        }
    } else {
        let order = sp.get("order").and_then(|v| v.as_f64()).filter(|x| *x != 0.0 && x.is_finite()).unwrap_or(4.0);
        let k = order.min(n as f64) as usize;
        let h: Vec<[f64; 4]> = points
            .iter()
            .map(|q| {
                let p = pp(q, "p");
                let w = fin(q.get("w"), 1.0, 1e7);
                [p[0] * w, p[1] * w, p[2] * w, w]
            })
            .collect();
        let pmut: Vec<[f64; 4]> = if cyclic {
            let mut v = h.clone();
            let take = k.saturating_sub(1).min(h.len());
            v.extend_from_slice(&h[..take]);
            v
        } else {
            h
        };
        let kk = k.min(pmut.len()).max(1);
        let u = knots(pmut.len(), kk, cyclic);
        let u0 = u.get(kk - 1).copied().unwrap_or(0.0);
        let u1 = u.get(pmut.len()).copied().unwrap_or(0.0);
        let total_steps = res * if cyclic { n } else { n - 1 } as f64;
        let span = if u1 - u0 == 0.0 { 1.0 } else { u1 - u0 };
        let umax = u1 - 1e-12 * span;
        if !(total_steps >= 1.0) {
            return SampleOut::default();
        }
        let count = total_steps.floor() as usize;
        for i in 0..=count {
            if cyclic && i == count && (i as f64) == total_steps {
                break;
            }
            if cyclic && (i as f64) > total_steps {
                break;
            }
            let uu = u0 + ((u1 - u0) * i as f64) / total_steps;
            let f = (i as f64 / total_steps) * if cyclic { n as f64 } else { (n - 1) as f64 };
            let j = (n - 1).min(f.floor().max(0.0) as usize);
            let (radius, tilt) = attr(j % n, (j + 1) % n, f - j as f64);
            out.push(RawPt { p: de_boor(&pmut, &u, kk, uu.min(umax)), radius, tilt });
        }
        if !cyclic && let Some(last) = out.last_mut() {
            last.p = de_boor(&pmut, &u, kk, umax);
        }
    }
    // drop repeated points, then tangents and arc length
    let mut pts: Vec<RawPt> = Vec::new();
    for q in out {
        let dup = match pts.last() {
            Some(last) => v_len(v_sub(q.p, last.p)) <= 1e-12,
            None => false,
        };
        if !dup {
            pts.push(q);
        }
    }
    if cyclic && pts.len() > 1 && v_len(v_sub(pts[0].p, pts[pts.len() - 1].p)) <= 1e-12 {
        pts.pop();
    }
    let m = pts.len();
    let closed = cyclic && m > 2;
    let mut l = 0.0_f64;
    let mut acc = vec![0.0_f64; m];
    for i in 1..m {
        l += v_len(v_sub(pts[i].p, pts[i - 1].p));
        acc[i] = l;
    }
    if closed && m > 0 {
        l += v_len(v_sub(pts[0].p, pts[m - 1].p));
    }
    let mut res_pts: Vec<SamplePt> = Vec::with_capacity(m);
    for i in 0..m {
        let a = if i > 0 {
            pts[i - 1].p
        } else if closed && m > 0 {
            pts[m - 1].p
        } else {
            pts[i].p
        };
        let b = if i < m - 1 {
            pts[i + 1].p
        } else if closed && m > 0 {
            pts[0].p
        } else {
            pts[i].p
        };
        let t = v_norm(v_sub(b, a));
        let s = if l > 0.0 { acc[i] / l } else { 0.0 };
        res_pts.push(SamplePt { p: pts[i].p, t, s, radius: pts[i].radius, tilt: pts[i].tilt });
    }
    SampleOut { pts: res_pts, closed, length: l }
}

fn rotate(v: [f64; 3], axis: [f64; 3], a: f64) -> [f64; 3] {
    let c = a.jcos();
    let s = a.jsin();
    let k = v_dot(axis, v);
    let x = v_cross(axis, v);
    [
        v[0] * c + x[0] * s + axis[0] * k * (1.0 - c),
        v[1] * c + x[1] * s + axis[1] * k * (1.0 - c),
        v[2] * c + x[2] * s + axis[2] * k * (1.0 - c),
    ]
}

struct Frame {
    n: [f64; 3],
    b: [f64; 3],
}

/// Rotation-minimizing frames along the points (double reflection); a closed curve's left-over twist spread evenly.
fn frames(pts: &[SamplePt], closed: bool, up: Option<[f64; 3]>) -> Vec<Frame> {
    let m = pts.len();
    if m == 0 {
        return Vec::new();
    }
    let t0 = pts[0].t;
    let mut r = match up {
        Some(u) if v_dot(u, t0).abs() < 0.999 => v_norm(v_sub(u, v_mul(t0, v_dot(u, t0)))),
        _ => {
            let a = if t0[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
            v_norm(v_cross(v_cross(t0, a), t0))
        }
    };
    let mut rr: Vec<[f64; 3]> = vec![[0.0; 3]; m];
    rr[0] = r;
    for i in 0..m.saturating_sub(1) {
        let v1 = v_sub(pts[i + 1].p, pts[i].p);
        let c1 = v_dot(v1, v1);
        if !(c1 > 0.0) {
            rr[i + 1] = r;
            continue;
        }
        let rl = v_sub(r, v_mul(v1, (2.0 / c1) * v_dot(v1, r)));
        let tl = v_sub(pts[i].t, v_mul(v1, (2.0 / c1) * v_dot(v1, pts[i].t)));
        let v2 = v_sub(pts[i + 1].t, tl);
        let c2 = v_dot(v2, v2);
        r = if c2 > 0.0 { v_sub(rl, v_mul(v2, (2.0 / c2) * v_dot(v2, rl))) } else { rl };
        r = v_norm(v_sub(r, v_mul(pts[i + 1].t, v_dot(r, pts[i + 1].t))));
        rr[i + 1] = r;
    }
    if closed && m > 2 {
        // carry the last frame round to the start: the angle it misses by is undone a little at each point
        let v1 = v_sub(pts[0].p, pts[m - 1].p);
        let c1 = v_dot(v1, v1);
        let mut rlast = rr[m - 1];
        if c1 > 0.0 {
            let rl = v_sub(rlast, v_mul(v1, (2.0 / c1) * v_dot(v1, rlast)));
            let tl = v_sub(pts[m - 1].t, v_mul(v1, (2.0 / c1) * v_dot(v1, pts[m - 1].t)));
            let v2 = v_sub(pts[0].t, tl);
            let c2 = v_dot(v2, v2);
            rlast = if c2 > 0.0 { v_sub(rl, v_mul(v2, (2.0 / c2) * v_dot(v2, rl))) } else { rl };
        }
        let b0 = v_cross(pts[0].t, rr[0]);
        let miss = v_dot(rlast, b0).jatan2(v_dot(rlast, rr[0]));
        for i in 0..m {
            rr[i] = rotate(rr[i], pts[i].t, -miss * pts[i].s);
        }
    }
    rr.iter()
        .enumerate()
        .map(|(i, &x)| {
            let rt = rotate(x, pts[i].t, pts[i].tilt);
            Frame { n: rt, b: v_cross(pts[i].t, rt) }
        })
        .collect()
}

/// The taper's scale at s (0…1): its values evenly along, joined smoothly (Catmull-Rom).
fn taper_at(taper: &[f64], s: f64) -> f64 {
    let n = taper.len();
    if n == 0 {
        return 1.0;
    }
    if n == 1 {
        return taper[0];
    }
    let f = s.clamp(0.0, 1.0) * (n as f64 - 1.0);
    let i = ((n as i64 - 2).min(f.floor() as i64)).max(0) as usize;
    let t = f - i as f64;
    let p0 = taper[i.saturating_sub(1)];
    let p1 = taper[i];
    let p2 = taper[(i + 1).min(n - 1)];
    let p3 = taper[(i + 2).min(n - 1)];
    (0.5 * (2.0 * p1 + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t * t * t))
        .max(0.0)
}

struct Profile {
    pts: Vec<[f64; 2]>,
    closed: bool,
}

/// The cross-section: bevel round (a circle, or a stadium with extrude), or a ribbon (extrude only).
fn profile(depth: f64, res: f64, extrude: f64) -> Option<Profile> {
    let q = (res + 1.0).max(1.0) as i64; // segments per quarter
    if depth > 0.0 {
        let mut out: Vec<[f64; 2]> = Vec::new();
        if extrude > 0.0 {
            for i in 0..=2 * q {
                let a = -core::f64::consts::PI / 2.0 + (core::f64::consts::PI * i as f64) / (2.0 * q as f64);
                out.push([depth * a.jcos(), extrude + depth * a.jsin()]);
            }
            for i in 0..=2 * q {
                let a = core::f64::consts::PI / 2.0 + (core::f64::consts::PI * i as f64) / (2.0 * q as f64);
                out.push([depth * a.jcos(), -extrude + depth * a.jsin()]);
            }
        } else {
            for i in 0..4 * q {
                let a = (2.0 * core::f64::consts::PI * i as f64) / (4.0 * q as f64);
                out.push([depth * a.jcos(), depth * a.jsin()]);
            }
        }
        return Some(Profile { pts: out, closed: true });
    }
    if extrude > 0.0 {
        return Some(Profile { pts: vec![[0.0, -extrude], [0.0, extrude]], closed: false });
    }
    None
}

/// The mesh a curve makes (`curveMesh`): inflated curves go through `inflateCurve` (refusals give an empty mesh).
pub fn curve_mesh(curve: &Value) -> Result<Mesh, &'static str> {
    if let Some(inf) = curve.get("inflate")
        && truthy(Some(inf))
    {
        return Ok(match crate::mesh_inflate::inflate_curve(curve, inf) {
            Ok(m) => m,
            Err(_) => Mesh::new(),
        });
    }
    let mut p: Vec<[f64; 3]> = Vec::new();
    let mut f: Vec<Vec<i32>> = Vec::new();
    let dim2d = curve.get("dim").and_then(|v| v.as_str()) == Some("2d");
    let fill = dim2d && truthy(curve.get("fill"));
    let mut loops: Vec<Vec<[f64; 2]>> = Vec::new();
    if let Some(splines) = curve.get("splines").and_then(|v| v.as_array()) {
        for sp in splines {
            let s = sample(sp);
            if s.pts.len() < 2 {
                continue;
            }
            if fill && s.closed {
                loops.push(s.pts.iter().map(|q| [q.p[0], q.p[1]]).collect());
                continue;
            }
            sweep(&s, curve, &mut p, &mut f);
        }
    }
    if !loops.is_empty() {
        filled(&loops, curve, &mut p, &mut f);
    }
    Mesh::from_lists(&p, &f)
}

fn sweep(s: &SampleOut, curve: &Value, p: &mut Vec<[f64; 3]>, f: &mut Vec<Vec<i32>>) {
    let bevel = curve.get("bevel");
    let depth = fin(bevel.and_then(|b| b.get("depth")), 0.0, 1e7);
    let res = fin(bevel.and_then(|b| b.get("resolution")), 4.0, 1e7);
    let extrude = fin(curve.get("extrude"), 0.0, 1e7);
    let Some(pr) = profile(depth, res, extrude) else { return };
    let dim2d = curve.get("dim").and_then(|v| v.as_str()) == Some("2d");
    let fr = frames(&s.pts, s.closed, if dim2d { Some([0.0, 0.0, 1.0]) } else { None });
    let taper: Vec<f64> = curve
        .get("taper")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().map(|t| t.as_f64().unwrap_or(1.0)).collect())
        .unwrap_or_else(|| vec![1.0]);
    let base = p.len() as i32;
    let np = pr.pts.len();
    let m = s.pts.len();
    let f0 = f.len();
    for i in 0..m {
        let q = &s.pts[i];
        let k = q.radius * taper_at(&taper, q.s);
        let frame = &fr[i];
        // a flat curve: the profile's x along the curve's side in its plane (b), its y up (n = +z)
        for &[x, y] in &pr.pts {
            p.push(v_add(q.p, v_add(v_mul(frame.b, -x * k), v_mul(frame.n, y * k))));
        }
    }
    let ring = |i: usize| base + ((i % m) * np) as i32;
    let segs = if s.closed { m } else { m - 1 };
    let pe = if pr.closed { np } else { np - 1 };
    for i in 0..segs {
        for j in 0..pe {
            let a = ring(i) + j as i32;
            let b2 = ring(i) + ((j + 1) % np) as i32;
            let c = ring(i + 1) + ((j + 1) % np) as i32;
            let d = ring(i + 1) + j as i32;
            f.push(vec![a, d, c, b2]);
        }
    }
    let caps = curve.get("caps").and_then(|v| v.as_bool()) != Some(false);
    if !s.closed && pr.closed && caps {
        f.push((0..np).map(|j| ring(0) + j as i32).collect());
        f.push((0..np).map(|j| ring(m - 1) + (np - 1 - j) as i32).collect());
    }
    // facing out: the first side face's normal against the way from the curve to it
    if pr.closed && f0 < f.len() {
        let face = &f[f0];
        let (a, b2, c) = (face[0], face[1], face[2]);
        let nrm = v_cross(v_sub(p[b2 as usize], p[a as usize]), v_sub(p[c as usize], p[a as usize]));
        if v_dot(nrm, v_sub(p[a as usize], s.pts[0].p)) < 0.0 {
            for face in f.iter_mut().skip(f0) {
                face.reverse();
            }
        }
    }
}

fn ccw(f: &[f64], a: usize, b: usize, c: usize) -> f64 {
    (f[b * 2] - f[a * 2]) * (f[c * 2 + 1] - f[a * 2 + 1]) - (f[c * 2] - f[a * 2]) * (f[b * 2 + 1] - f[a * 2 + 1])
}

/// Even-odd point in loop test.
pub fn inside_loop(p: [f64; 2], l: &[[f64; 2]]) -> bool {
    let mut c = false;
    let n = l.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let a = l[i];
        let b = l[j];
        let cond = (a[1] > p[1]) != (b[1] > p[1]);
        if cond && p[0] < ((b[0] - a[0]) * (p[1] - a[1])) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

/// `ringArea` of a closed 2D loop (signed, /2).
fn ring_area(ring: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = ring.len();
    for i in 0..n {
        let p = ring[i];
        let q = ring[(i + 1) % n];
        s += p[0] * q[1] - p[1] * q[0];
    }
    s / 2.0
}

/// Each vertex of a loop moved d along its outward side (mitred, limited to 4 × d at sharp corners).
fn offset_loop(l: &[[f64; 2]], d: f64) -> Vec<[f64; 2]> {
    let n = l.len();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let a = l[(i + n - 1) % n];
        let p = l[i];
        let b = l[(i + 1) % n];
        let mut e1 = [p[0] - a[0], p[1] - a[1]];
        let mut e2 = [b[0] - p[0], b[1] - p[1]];
        let l1 = crate::js::hypot2(e1[0], e1[1]);
        let l1 = if l1 == 0.0 { 1.0 } else { l1 };
        let l2 = crate::js::hypot2(e2[0], e2[1]);
        let l2 = if l2 == 0.0 { 1.0 } else { l2 };
        e1 = [e1[0] / l1, e1[1] / l1];
        e2 = [e2[0] / l2, e2[1] / l2];
        // outward = to the right of a counter-clockwise outline
        let n1 = [e1[1], -e1[0]];
        let n2 = [e2[1], -e2[0]];
        let mut m = [n1[0] + n2[0], n1[1] + n2[1]];
        let ml = crate::js::hypot2(m[0], m[1]);
        m = if ml > 1e-9 { [m[0] / ml, m[1] / ml] } else { n1 };
        let c = 0.25_f64.max(m[0] * n1[0] + m[1] * n1[1]);
        out.push([p[0] + (m[0] * d) / c, p[1] + (m[1] * d) / c]);
    }
    out
}

struct LoopInfo {
    l: Vec<[f64; 2]>,
    depth: usize,
    area: f64,
}

/// Closed flat loops filled: outlines with their holes, given a thickness (extrude) and a rounded edge (bevel).
fn filled(loops: &[Vec<[f64; 2]>], curve: &Value, p: &mut Vec<[f64; 3]>, f: &mut Vec<Vec<i32>>) {
    // nesting: a loop inside an even number of others is an outline, else a hole of the smallest outline round it
    let mut info: Vec<LoopInfo> = loops
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let depth = loops.iter().enumerate().filter(|(j, m)| *j != i && !l.is_empty() && !m.is_empty() && inside_loop(l[0], m)).count();
            LoopInfo { l: l.clone(), depth, area: ring_area(l).abs() }
        })
        .collect();
    for x in info.iter_mut() {
        let pos = ring_area(&x.l) > 0.0;
        if !((x.depth % 2 == 0) == pos) {
            x.l.reverse();
        }
    }
    let outers: Vec<usize> = (0..info.len()).filter(|&i| info[i].depth % 2 == 0).collect();
    let e = fin(curve.get("extrude"), 0.0, 1e7);
    let bevel = curve.get("bevel");
    let d = fin(bevel.and_then(|b| b.get("depth")), 0.0, 1e7);
    let q = (fin(bevel.and_then(|b| b.get("resolution")), 4.0, 1e7) + 1.0).max(1.0) as i64;
    // the edge's profile, bottom to top: [outward offset, z]
    let mut prof: Vec<[f64; 2]> = Vec::new();
    if d > 0.0 {
        for i in 0..=q {
            let a = -core::f64::consts::PI / 2.0 + (core::f64::consts::PI / 2.0) * (i as f64 / q as f64);
            prof.push([d * a.jcos(), -e + d * a.jsin()]);
        }
        for i in 0..=q {
            let a = (core::f64::consts::PI / 2.0) * (i as f64 / q as f64);
            prof.push([d * a.jcos(), e + d * a.jsin()]);
        }
        if e == 0.0 && (q as usize + 1) < prof.len() {
            prof.remove(q as usize + 1); // the two middle rings are the same
        }
    } else if e > 0.0 {
        prof.push([0.0, -e]);
        prof.push([0.0, e]);
    }
    for &oi in &outers {
        let odepth = info[oi].depth;
        let holes: Vec<usize> = (0..info.len())
            .filter(|&h| {
                info[h].depth == odepth + 1
                    && !info[h].l.is_empty()
                    && !info[oi].l.is_empty()
                    && inside_loop(info[h].l[0], &info[oi].l)
                    && !info.iter().enumerate().any(|(x, xi)| {
                        x != oi
                            && xi.depth == odepth
                            && xi.area < info[oi].area
                            && !info[h].l.is_empty()
                            && !xi.l.is_empty()
                            && !info[oi].l.is_empty()
                            && inside_loop(info[h].l[0], &xi.l)
                            && inside_loop(xi.l[0], &info[oi].l)
                    })
            })
            .collect();
        let mut group: Vec<usize> = vec![oi];
        group.extend(holes);
        // side rings
        let mut rings_of: Vec<(Vec<i32>, usize)> = Vec::new();
        for &gi in &group {
            let x = &info[gi];
            let mut rings = Vec::new();
            for &[off, z] in &prof {
                let base = p.len() as i32;
                for &[px, py] in &offset_loop(&x.l, off) {
                    p.push([px, py, z]);
                }
                rings.push(base);
            }
            let n = x.l.len();
            for r in 0..rings.len().saturating_sub(1) {
                for i in 0..n {
                    f.push(vec![
                        rings[r] + i as i32,
                        rings[r] + ((i + 1) % n) as i32,
                        rings[r + 1] + ((i + 1) % n) as i32,
                        rings[r + 1] + i as i32,
                    ]);
                }
            }
            rings_of.push((rings, n));
        }
        // caps: the top and bottom rings (or one face at z = 0 when it has no thickness), with the holes cut by ear
        // clipping
        let mut flat: Vec<f64> = Vec::new();
        let mut hole_idx: Vec<usize> = Vec::new();
        let mut idx: Vec<(usize, usize)> = Vec::new();
        for (g, &gi) in group.iter().enumerate() {
            if g > 0 {
                hole_idx.push(flat.len() / 2);
            }
            for (i, &[px, py]) in info[gi].l.iter().enumerate() {
                flat.push(px);
                flat.push(py);
                idx.push((g, i));
            }
        }
        let tri = crate::earcut::earcut(&flat, &hole_idx);
        if prof.is_empty() {
            let base = p.len() as i32;
            for &gi in &group {
                for &[px, py] in &info[gi].l {
                    p.push([px, py, 0.0]);
                }
            }
            let mut i = 0usize;
            while i + 2 < tri.len() {
                let (ta, tb, tc) = (tri[i], tri[i + 1], tri[i + 2]);
                if ccw(&flat, ta, tb, tc) < 0.0 {
                    f.push(vec![base + ta as i32, base + tc as i32, base + tb as i32]);
                } else {
                    f.push(vec![base + ta as i32, base + tb as i32, base + tc as i32]);
                }
                i += 3;
            }
            continue;
        }
        let vat = |g: usize, ii: usize, which: bool| -> i32 {
            let (rings, _) = &rings_of[g];
            if rings.is_empty() {
                -1
            } else if which {
                rings[rings.len() - 1] + ii as i32
            } else {
                rings[0] + ii as i32
            }
        };
        let mut i = 0usize;
        while i + 2 < tri.len() {
            let (ta, tb, tc) = (tri[i], tri[i + 1], tri[i + 2]);
            let (a, mut b, mut c) = (idx[ta], idx[tb], idx[tc]);
            if ccw(&flat, ta, tb, tc) < 0.0 {
                std::mem::swap(&mut b, &mut c); // the top faces up, the bottom down
            }
            f.push(vec![vat(a.0, a.1, true), vat(b.0, b.1, true), vat(c.0, c.1, true)]);
            f.push(vec![vat(c.0, c.1, false), vat(b.0, b.1, false), vat(a.0, a.1, false)]);
            i += 3;
        }
    }
}

/// The curve itself as line segments (the splines as sampled), for the view when it makes no faces.
pub fn curve_lines(curve: &Value) -> Vec<f32> {
    let mut out: Vec<f32> = Vec::new();
    if let Some(splines) = curve.get("splines").and_then(|v| v.as_array()) {
        for sp in splines {
            let s = sample(sp);
            for i in 0..s.pts.len().saturating_sub(1) {
                for k in 0..3 {
                    out.push(s.pts[i].p[k] as f32);
                }
                for k in 0..3 {
                    out.push(s.pts[i + 1].p[k] as f32);
                }
            }
            if s.closed && s.pts.len() > 2 {
                let last = &s.pts[s.pts.len() - 1].p;
                let first = &s.pts[0].p;
                for k in 0..3 {
                    out.push(last[k] as f32);
                }
                for k in 0..3 {
                    out.push(first[k] as f32);
                }
            }
        }
    }
    out
}

/// A point added in the middle of segment i → i + 1: for Bézier by de Casteljau (the shape unchanged), else the midpoint.
pub fn insert_after(sp: &Value, i: usize) -> Value {
    let mut s = if sp.get("type").and_then(|v| v.as_str()) == Some("bezier") { handles(sp) } else { sp.clone() };
    let mut points = pts_of(&s);
    let n = points.len();
    if n == 0 {
        return sp.clone();
    }
    let j = (i + 1) % n;
    let cyclic = truthy(s.get("cyclic"));
    if !cyclic && i >= n - 1 {
        return sp.clone();
    }
    let a = points.get(i).cloned().unwrap_or_else(|| pt([0.0; 3]));
    let b = points.get(j).cloned().unwrap_or_else(|| pt([0.0; 3]));
    let bezier = s.get("type").and_then(|v| v.as_str()) == Some("bezier");
    let np;
    if bezier {
        let (ap, ahr, bhl, bp) = (pp(&a, "p"), pp(&a, "hr"), pp(&b, "hl"), pp(&b, "p"));
        let p01 = v_lerp(ap, ahr, 0.5);
        let p12 = v_lerp(ahr, bhl, 0.5);
        let p23 = v_lerp(bhl, bp, 0.5);
        let p012 = v_lerp(p01, p12, 0.5);
        let p123 = v_lerp(p12, p23, 0.5);
        let mid = v_lerp(p012, p123, 0.5);
        let mut an = a.clone();
        let mut bn = b.clone();
        set3(&mut an, "hr", p01);
        set3(&mut bn, "hl", p23);
        if an.get("h").and_then(|v| v.as_str()) == Some("auto") {
            set_field(&mut an, "h", json!("free"));
        }
        if bn.get("h").and_then(|v| v.as_str()) == Some("auto") {
            set_field(&mut bn, "h", json!("free"));
        }
        let ar = fin(a.get("radius"), 1.0, 1e7);
        let br = fin(b.get("radius"), 1.0, 1e7);
        let at = fin(a.get("tilt"), 0.0, 1e7);
        let bt = fin(b.get("tilt"), 0.0, 1e7);
        if i < points.len() {
            points[i] = an;
        }
        if j < points.len() {
            points[j] = bn;
        }
        np = json!({"p": mid, "hl": p012, "hr": p123, "h": "free", "w": 1.0, "radius": (ar + br) / 2.0, "tilt": (at + bt) / 2.0});
    } else {
        let ap = pp(&a, "p");
        let bp = pp(&b, "p");
        let aw = fin(a.get("w"), 1.0, 1e7);
        let bw = fin(b.get("w"), 1.0, 1e7);
        let ar = fin(a.get("radius"), 1.0, 1e7);
        let br = fin(b.get("radius"), 1.0, 1e7);
        let at = fin(a.get("tilt"), 0.0, 1e7);
        let bt = fin(b.get("tilt"), 0.0, 1e7);
        np = json!({"p": v_lerp(ap, bp, 0.5), "hl": v_lerp(ap, bp, 0.5), "hr": v_lerp(ap, bp, 0.5), "h": "auto", "w": (aw + bw) / 2.0, "radius": (ar + br) / 2.0, "tilt": (at + bt) / 2.0});
    }
    let at_i = i.min(points.len());
    points.insert(at_i + 1, np);
    set_field(&mut s, "points", json!(points));
    s
}

/// A point put into a spline at index `at` (0.14 MW.469). With `free` (Bézier only) it gets handle type free on both
/// sides: the handles start where the smooth point's would be at this moment, then the one at `drag` (local point;
/// outgoing, or the incoming one when `in_front`) follows it. Returns a new spline; `sp` is not changed.
pub fn add_point(sp: &Value, at: usize, np: &Value, free: bool, drag: Option<[f64; 3]>, in_front: bool) -> Value {
    let mut s = sp.clone();
    let mut points = pts_of(&s);
    let at_i = at.min(points.len());
    points.insert(at_i, np.clone());
    set_field(&mut s, "points", json!(points));
    if !free || s.get("type").and_then(|v| v.as_str()) != Some("bezier") {
        return s;
    }
    let placed = pts_of(&handles(&s));
    let Some(pl) = placed.get(at_i) else { return s };
    let (hl, hr) = (pp(pl, "hl"), pp(pl, "hr"));
    let mut points = pts_of(&s);
    if let Some(q) = points.get_mut(at_i) {
        set3(q, "hl", hl);
        set3(q, "hr", hr);
        set_field(q, "h", json!("free"));
        if let Some(d) = drag {
            if in_front {
                set3(q, "hl", d);
            } else {
                set3(q, "hr", d);
            }
        }
    }
    set_field(&mut s, "points", json!(points));
    s
}

/// A Bézier spline through points (auto handles).
pub fn from_points(pts: &[[f64; 3]], closed: bool) -> Value {
    let points: Vec<Value> = pts.iter().map(|p| pt(*p)).collect();
    json!({"type": "bezier", "cyclic": closed, "resolution": 12.0, "order": 4.0, "points": points})
}

/// The points the other way round (handles swapped).
pub fn reverse(sp: &Value) -> Value {
    let mut s = sp.clone();
    let mut points = pts_of(&s);
    points.reverse();
    for q in points.iter_mut() {
        let (hl, hr) = (pp(q, "hl"), pp(q, "hr"));
        set3(q, "hl", hr);
        set3(q, "hr", hl);
    }
    set_field(&mut s, "points", json!(points));
    s
}

/// A spline as another type (the control points kept; Bézier handles placed automatically).
pub fn to_type(sp: &Value, ty: &str) -> Value {
    let mut s = sp.clone();
    set_field(&mut s, "type", json!(ty));
    if ty == "bezier" {
        let mut points = pts_of(&s);
        for q in points.iter_mut() {
            if q.get("h").and_then(|v| v.as_str()) == Some("free") {
                set_field(q, "h", json!("auto"));
            }
        }
        set_field(&mut s, "points", json!(points));
    }
    s
}
