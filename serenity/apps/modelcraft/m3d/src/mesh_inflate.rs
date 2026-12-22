//! mesh/inflate.js (0.13 MW.84) — Inflate: a closed flat outline (or outlines with holes) becomes a soft, closed solid.
//! The outline is cut into pieces no longer than `detail`; an even grid at spacing `detail` fills the inside; the points
//! are triangulated by Bowyer–Watson Delaunay insertion (points moved a hair so grid points on one circle do not tie),
//! triangles outside the shape dropped and any missing outline piece split at its middle (conforming Delaunay); each
//! inner point gets a height from its distance to the nearest outline piece (round/flat/pointed), relaxed three passes;
//! the rim is shared by top and bottom. Ported from `modelcraft-v0.14.0/app/mesh/inflate.js`: PROFILES,
//! INFLATE_DEFAULTS, cleanInflate, outlineProblem, inflateOutline, curveOutlines, effectiveCurve and inflateCurve.

use std::collections::HashSet;

use crate::js;
use crate::mesh_ws::Mesh;
use serde_json::{Value, json};

pub const PROFILES: [&str; 3] = ["round", "flat", "pointed"];
const MAX_POINTS: usize = 60_000;

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}

/// `cleanInflate(x)`: settings from a file (untrusted): clamped; None when not an object.
pub fn clean_inflate(x: &Value) -> Option<Value> {
    let o = x.as_object()?;
    let n = |k: &str, d: f64, lo: f64, hi: f64| -> f64 {
        match o.get(k).and_then(|v| v.as_f64()) {
            Some(v) if v.is_finite() => v.clamp(lo, hi),
            _ => d,
        }
    };
    let mode = if o.get("heightMode").and_then(|v| v.as_str()) == Some("share") { "share" } else { "length" };
    let profile = match o.get("profile").and_then(|v| v.as_str()) {
        Some(p) if PROFILES.contains(&p) => p.to_string(),
        _ => "round".to_string(),
    };
    let sides = if o.get("sides").and_then(|v| v.as_str()) == Some("one") { "one" } else { "both" };
    let src = match o.get("src").and_then(|v| v.as_str()) {
        Some(s) if s.chars().count() <= 64 => json!(s),
        _ => Value::Null,
    };
    Some(json!({
        "height": n("height", 0.25, 1e-9, 1e6),
        "heightMode": mode,
        "profile": profile,
        "sides": sides,
        "detail": n("detail", 0.05, 1e-6, 1e6),
        "follow": o.get("follow").and_then(|v| v.as_bool()) != Some(false),
        "src": src,
    }))
}

fn seg_dist2(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let dx = bx - ax;
    let dy = by - ay;
    let l = dx * dx + dy * dy;
    let mut t = if l > 0.0 { ((px - ax) * dx + (py - ay) * dy) / l } else { 0.0 };
    t = if t < 0.0 {
        0.0
    } else if t > 1.0 {
        1.0
    } else {
        t
    };
    let x = ax + t * dx - px;
    let y = ay + t * dy - py;
    x * x + y * y
}

fn inside_loops(loops: &[Vec<[f64; 2]>], x: f64, y: f64) -> bool {
    let mut c = false;
    for l in loops {
        let n = l.len();
        if n == 0 {
            continue;
        }
        let mut j = n - 1;
        for i in 0..n {
            let a = l[i];
            let b = l[j];
            if (a[1] > y) != (b[1] > y) && x < ((b[0] - a[0]) * (y - a[1])) / (b[1] - a[1]) + a[0] {
                c = !c;
            }
            j = i;
        }
    }
    c
}

/// Two segments cross properly (sharing an end does not count).
fn cross_seg(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    let o = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| -> f64 { (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]) };
    let (d1, d2, d3, d4) = (o(a, b, c), o(a, b, d), o(c, d, a), o(c, d, b));
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

/// `outlineProblem(loops)`: 'empty' (fewer than 3 points or no area), 'crossing' (an outline crosses itself or
/// another), or None.
pub fn outline_problem(loops: &[Vec<[f64; 2]>]) -> Option<&'static str> {
    if loops.is_empty() || loops.iter().any(|l| l.len() < 3) {
        return Some("empty");
    }
    let mut segs: Vec<([f64; 2], [f64; 2], f64, f64, f64, f64)> = Vec::new();
    for l in loops {
        let n = l.len();
        for i in 0..n {
            let a = l[i];
            let b = l[(i + 1) % n];
            segs.push((a, b, a[0].min(b[0]), a[0].max(b[0]), a[1].min(b[1]), a[1].max(b[1])));
        }
    }
    segs.sort_by(|p, q| p.2.partial_cmp(&q.2).unwrap_or(std::cmp::Ordering::Equal));
    for i in 0..segs.len() {
        let p = segs[i];
        for j in (i + 1)..segs.len() {
            let q = segs[j];
            if q.2 > p.3 {
                break;
            }
            if q.4 > p.5 || q.5 < p.4 {
                continue;
            }
            if cross_seg(p.0, p.1, q.0, q.1) {
                return Some("crossing");
            }
        }
    }
    let mut area = 0.0_f64;
    for l in loops {
        let n = l.len();
        for i in 0..n {
            let a = l[i];
            let b = l[(i + 1) % n];
            area += a[0] * b[1] - b[0] * a[1];
        }
    }
    if area.abs() < 1e-18 { Some("empty") } else { None }
}

/// Cut each loop so no piece is longer than `h`; drop repeated points.
fn resample(loops: &[Vec<[f64; 2]>], h: f64) -> Vec<Vec<[f64; 2]>> {
    loops
        .iter()
        .map(|l| {
            let n = l.len();
            let mut p: Vec<[f64; 2]> = Vec::new();
            for (i, q) in l.iter().enumerate() {
                let prev = l[(i + n - 1) % n];
                if js::hypot2(q[0] - prev[0], q[1] - prev[1]) > 1e-12 {
                    p.push(*q);
                }
            }
            let mut out: Vec<[f64; 2]> = Vec::new();
            let m = p.len();
            for i in 0..m {
                let a = p[i];
                let b = p[(i + 1) % m];
                let segs = (js::hypot2(b[0] - a[0], b[1] - a[1]) / h).ceil().max(1.0);
                let cnt = segs as usize;
                for k in 0..cnt {
                    out.push([a[0] + ((b[0] - a[0]) * k as f64) / segs, a[1] + ((b[1] - a[1]) * k as f64) / segs]);
                }
            }
            out
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Tri {
    a: usize,
    b: usize,
    c: usize,
    x: f64,
    y: f64,
    r2: f64,
}

/// Bowyer–Watson on points (jittered copies are passed in). → triangles [a, b, c] over the real points only.
fn delaunay(p: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let n = p.len();
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for q in p {
        x0 = x0.min(q[0]);
        x1 = x1.max(q[0]);
        y0 = y0.min(q[1]);
        y1 = y1.max(q[1]);
    }
    let s = (x1 - x0).max(y1 - y0).max(1e-9) * 40.0;
    let cx = (x0 + x1) / 2.0;
    let cy = (y0 + y1) / 2.0;
    let mut v = p.to_vec();
    v.push([cx - s, cy - s]);
    v.push([cx + s, cy - s]);
    v.push([cx, cy + s]);
    let mk = |a: usize, b: usize, c: usize| -> Tri {
        let ax = v[a][0];
        let ay = v[a][1];
        let bx = v[b][0] - ax;
        let by = v[b][1] - ay;
        let qx = v[c][0] - ax;
        let qy = v[c][1] - ay;
        let d = 2.0 * (bx * qy - by * qx);
        let ux = (qy * (bx * bx + by * by) - by * (qx * qx + qy * qy)) / d;
        let uy = (bx * (qx * qx + qy * qy) - qx * (bx * bx + by * by)) / d;
        Tri { a, b, c, x: ax + ux, y: ay + uy, r2: ux * ux + uy * uy }
    };
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| {
        p[i][0]
            .partial_cmp(&p[j][0])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(p[i][1].partial_cmp(&p[j][1]).unwrap_or(std::cmp::Ordering::Equal))
    });
    let mut live: Vec<Tri> = vec![mk(n, n + 1, n + 2)];
    for i in order {
        let (px, py) = (v[i][0], v[i][1]);
        let mut bad: Vec<Tri> = Vec::new();
        let mut keep: Vec<Tri> = Vec::new();
        for t in live {
            let dx = px - t.x;
            let dy = py - t.y;
            if dx * dx + dy * dy < t.r2 {
                bad.push(t);
            } else {
                keep.push(t);
            }
        }
        // an ordered map of the cavity's boundary edges (JS Map: a second sight of an edge removes it)
        let mut edges: Vec<((usize, usize), (usize, usize))> = Vec::new();
        for t in &bad {
            for (u, w) in [(t.a, t.b), (t.b, t.c), (t.c, t.a)] {
                let k = if u < w { (u, w) } else { (w, u) };
                if let Some(pos) = edges.iter().position(|(kk, _)| *kk == k) {
                    edges.remove(pos);
                } else {
                    edges.push((k, (u, w)));
                }
            }
        }
        for (_, (u, w)) in edges {
            keep.push(mk(u, w, i));
        }
        live = keep;
    }
    live.into_iter().filter(|t| t.a < n && t.b < n && t.c < n).map(|t| [t.a, t.b, t.c]).collect()
}

struct FlatTri {
    pts: Vec<[f64; 2]>,
    rim: usize,
    tris: Vec<[usize; 3]>,
    segs: Vec<[f64; 4]>,
}

/// The flat triangulated shape: points, the rim count (the first `rim` points are the outline's), and the triangles.
/// Err("toomany") when the work would pass the limit, Err("failed") after ten conforming passes.
fn triangulate(loops0: &[Vec<[f64; 2]>], detail: f64) -> Result<FlatTri, &'static str> {
    let mut loops = resample(loops0, detail);
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for l in &loops {
        for q in l {
            x0 = x0.min(q[0]);
            x1 = x1.max(q[0]);
            y0 = y0.min(q[1]);
            y1 = y1.max(q[1]);
        }
    }
    let cx = (x0 + x1) / 2.0;
    let cy = (y0 + y1) / 2.0;
    if ((x1 - x0) / detail + 1.0) * ((y1 - y0) / detail + 1.0) > MAX_POINTS as f64 * 3.0 {
        return Err("toomany");
    }
    let mut segs: Vec<[f64; 4]> = Vec::new();
    for l in &loops {
        let n = l.len();
        for i in 0..n {
            let a = l[i];
            let b = l[(i + 1) % n];
            segs.push([a[0], a[1], b[0], b[1]]);
        }
    }
    let near2 = |x: f64, y: f64| -> f64 {
        let mut m = f64::INFINITY;
        for s in &segs {
            let d = seg_dist2(x, y, s[0], s[1], s[2], s[3]);
            if d < m {
                m = d;
            }
        }
        m
    };
    let mut grid: Vec<[f64; 2]> = Vec::new();
    let kx = ((cx - x0) / detail).ceil() as i64;
    let ky = ((cy - y0) / detail).ceil() as i64;
    let lim2 = (0.5 * detail) * (0.5 * detail);
    for i in -kx..=kx {
        for j in -ky..=ky {
            let x = cx + i as f64 * detail;
            let y = cy + j as f64 * detail;
            if inside_loops(&loops, x, y) && near2(x, y) >= lim2 {
                grid.push([x, y]);
            }
        }
    }
    let flat_len0: usize = loops.iter().map(|l| l.len()).sum();
    if flat_len0 + grid.len() > MAX_POINTS {
        return Err("toomany");
    }
    for _pass in 0..10 {
        let rim_n: usize = loops.iter().map(|l| l.len()).sum();
        let mut pts: Vec<[f64; 2]> = Vec::new();
        for l in &loops {
            pts.extend_from_slice(l);
        }
        pts.extend_from_slice(&grid);
        let jitter: Vec<[f64; 2]> = pts
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let ii = i as i64;
                let jx = detail * 1e-4 * ((((ii * 2654435761_i64) % 1000) as f64) / 1000.0 - 0.5);
                let jy = detail * 1e-4 * ((((ii * 40503_i64 + 17) % 997) as f64) / 997.0 - 0.5);
                [p[0] + jx, p[1] + jy]
            })
            .collect();
        let all = delaunay(&jitter);
        let keep_t: Vec<[usize; 3]> = all
            .into_iter()
            .filter(|&[a, b, c]| {
                let gx = (pts[a][0] + pts[b][0] + pts[c][0]) / 3.0;
                let gy = (pts[a][1] + pts[b][1] + pts[c][1]) / 3.0;
                inside_loops(&loops, gx, gy)
            })
            .collect();
        let mut have: HashSet<(usize, usize)> = HashSet::new();
        for &[a, b, c] in &keep_t {
            for (u, w) in [(a, b), (b, c), (c, a)] {
                have.insert((u, w));
            }
        }
        // every outline piece must be an edge of a kept triangle (either direction), else it is split at its middle
        let mut base = 0usize;
        let mut missing = 0usize;
        let mut next: Vec<Vec<[f64; 2]>> = Vec::new();
        for l in &loops {
            let n = l.len();
            let ids: Vec<usize> = (0..n).map(|i| base + i).collect();
            let mut out: Vec<[f64; 2]> = Vec::new();
            for i in 0..n {
                let u = ids[i];
                let w = ids[(i + 1) % n];
                out.push(l[i]);
                if !have.contains(&(u, w)) && !have.contains(&(w, u)) {
                    missing += 1;
                    let a = l[i];
                    let b = l[(i + 1) % n];
                    out.push([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
                }
            }
            next.push(out);
            base += n;
        }
        if missing == 0 {
            return Ok(FlatTri { pts, rim: rim_n, tris: keep_t, segs });
        }
        loops = next;
        let l: usize = loops.iter().map(|x| x.len()).sum();
        if l + grid.len() > MAX_POINTS {
            return Err("toomany");
        }
    }
    Err("failed")
}

/// `inflateOutline(loops, opt)`: loops = closed flat outlines ([[x, y]…], not repeating the first point); even-odd.
/// Returns a closed Mesh, or the JS error code ('empty', 'crossing', 'thin', 'toomany', 'failed').
pub fn inflate_outline(loops0: &[Vec<[f64; 2]>], opt: &Value) -> Result<Mesh, &'static str> {
    let oget = |k: &str| opt.get(k);
    let height0 = oget("height").and_then(|v| v.as_f64()).filter(|x| x.is_finite()).unwrap_or(0.25);
    let height_mode = if oget("heightMode").and_then(|v| v.as_str()) == Some("share") { "share" } else { "length" };
    let profile = oget("profile").and_then(|v| v.as_str()).unwrap_or("round");
    let sides = oget("sides").and_then(|v| v.as_str()).unwrap_or("both");
    let detail0 = oget("detail").and_then(|v| v.as_f64()).filter(|x| x.is_finite()).unwrap_or(0.05);
    let bad = outline_problem(loops0);
    if let Some(b) = bad {
        return Err(b);
    }
    let detail = detail0.max(1e-6);
    let t = triangulate(loops0, detail)?;
    let FlatTri { pts, rim, tris, segs } = t;
    let n = pts.len();
    // distances and D
    let mut d = vec![0.0_f64; n];
    let mut long = 0.0_f64;
    for i in rim..n {
        let mut m = f64::INFINITY;
        for g in &segs {
            let q = seg_dist2(pts[i][0], pts[i][1], g[0], g[1], g[2], g[3]);
            if q < m {
                m = q;
            }
        }
        d[i] = m.sqrt();
        if d[i] > long {
            long = d[i];
        }
    }
    if !(long > 0.0) {
        return Err("thin");
    }
    let height = if height_mode == "share" { height0 * 2.0 * long } else { height0 };
    let prof = |dd: f64| -> f64 {
        let u = dd / long;
        if profile == "pointed" {
            return u;
        }
        let v = if profile == "flat" { (u / 0.4).min(1.0) } else { u };
        (1.0 - (1.0 - v) * (1.0 - v)).max(0.0).sqrt()
    };
    let mut h = vec![0.0_f64; n];
    for i in rim..n {
        h[i] = prof(d[i]);
    }
    // relax: neighbours from the triangles
    let mut nb: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &[a, b, c] in &tris {
        for (i, j, k) in [(a, b, c), (b, a, c), (c, a, b)] {
            if !nb[i].contains(&j) {
                nb[i].push(j);
            }
            if !nb[i].contains(&k) {
                nb[i].push(k);
            }
        }
    }
    for _pass in 0..3 {
        let mut g = h.clone();
        for i in rim..n {
            let mut m = 0.0;
            for &j in &nb[i] {
                m += h[j];
            }
            if !nb[i].is_empty() {
                g[i] = 0.5 * h[i] + 0.5 * (m / nb[i].len() as f64);
            }
        }
        h = g;
    }
    let z0 = oget("z").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let both = sides != "one";
    let mut p: Vec<[f64; 3]> = Vec::with_capacity(n * 2);
    for i in 0..n {
        p.push([pts[i][0], pts[i][1], z0 + if i < rim { 0.0 } else { h[i] * height }]);
    }
    // bottom: the rim is shared; inner points are their own (mirrored for both sides, flat for one)
    let mut bot: Vec<usize> = vec![0; n];
    for i in 0..n {
        if i < rim {
            bot[i] = i;
        } else {
            bot[i] = p.len();
            p.push([pts[i][0], pts[i][1], z0 - if both { h[i] * height } else { 0.0 }]);
        }
    }
    let mut f: Vec<Vec<i32>> = Vec::with_capacity(tris.len() * 2);
    for &[a, b, c] in &tris {
        f.push(vec![a as i32, b as i32, c as i32]);
        f.push(vec![bot[a] as i32, bot[c] as i32, bot[b] as i32]);
    }
    Mesh::from_lists(&p, &f)
}

/// The outlines of a curve's splines (closed, flat, `mesh_curve::sample`) → (loops, z); Err 'open' | 'notflat' |
/// 'empty'.
pub fn curve_outlines(curve: &Value) -> Result<(Vec<Vec<[f64; 2]>>, f64), &'static str> {
    let mut loops: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut z: Option<f64> = None;
    let mut scale = 0.0_f64;
    let splines = curve.get("splines").and_then(|v| v.as_array());
    let mut any = false;
    if let Some(splines) = splines {
        for sp in splines {
            let s = crate::mesh_curve::sample(sp);
            if s.pts.len() < 2 {
                continue;
            }
            if !s.closed {
                return Err("open");
            }
            for q in &s.pts {
                if z.is_none() {
                    z = Some(q.p[2]);
                }
                scale = scale.max(q.p[0].abs()).max(q.p[1].abs());
                if (q.p[2] - z.unwrap_or(0.0)).abs() > 1e-6 * 1.0_f64.max(scale) {
                    return Err("notflat");
                }
            }
            let mut pts: Vec<[f64; 2]> = s.pts.iter().map(|q| [q.p[0], q.p[1]]).collect();
            if pts.len() > 2 {
                let a = pts[0];
                let b = pts[pts.len() - 1];
                if js::hypot2(a[0] - b[0], a[1] - b[1]) < 1e-12 {
                    pts.pop();
                }
            }
            loops.push(pts);
            any = true;
        }
    }
    let _ = any;
    if loops.is_empty() {
        return Err("empty");
    }
    Ok((loops, z.unwrap_or(0.0)))
}

/// The curve an inflated object is made from: following its source (a curve object in `defs`), the source's splines.
/// `defs` is the definition map (each value the def document carrying its `curve`).
pub fn effective_curve(defs: &std::collections::HashMap<String, Value>, curve: &Value) -> Value {
    let Some(inf) = curve.get("inflate") else { return curve.clone() };
    if !truthy(Some(inf)) {
        return curve.clone();
    }
    let follow = inf.get("follow").and_then(|v| v.as_bool()) == Some(true);
    let Some(src_id) = inf.get("src").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else { return curve.clone() };
    if !follow {
        return curve.clone();
    }
    let Some(src_curve) = defs.get(src_id).and_then(|d| d.get("curve")) else { return curve.clone() };
    if truthy(src_curve.get("inflate")) {
        return curve.clone();
    }
    let Some(splines) = src_curve.get("splines") else { return curve.clone() };
    let mut c = curve.clone();
    if let Some(o) = c.as_object_mut() {
        o.insert("splines".to_string(), splines.clone());
    }
    c
}

/// `inflateCurve(curve, settings)`: the outlines of a curve's closed flat splines, inflated.
pub fn inflate_curve(curve: &Value, settings: &Value) -> Result<Mesh, &'static str> {
    let (loops, z) = curve_outlines(curve)?;
    let mut opt = if settings.is_object() { settings.clone() } else { json!({}) };
    if let Some(o) = opt.as_object_mut() {
        o.insert("z".to_string(), json!(z));
    }
    inflate_outline(&loops, &opt)
}
