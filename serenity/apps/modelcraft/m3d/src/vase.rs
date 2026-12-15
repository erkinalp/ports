//! vase-solid.js (0.13 MW.101) — the vase and pot's body profile (monotone cubic control points, held at wall + 1), the
//! cross-sections (round, polygon, star, wave, outline), plan ring offsets and the level limit. The mesh builder
//! (vaseSolid, holes, saucer, lid) is left for a later slice. Ported from `modelcraft-v0.14.0/app/vase-solid.js`.

use serde_json::Value;

use crate::error::{Error, Res};

pub const MAX_TRIS: usize = 100_000;
pub const GROUP_MAX_TRIS: usize = 8000;
pub const MIN_WALL: f64 = 0.4;
pub const BODIES: &[&str] = &["straight", "cone", "barrel", "belly", "tulip", "bottle", "drawn"];
pub const SECTIONS: &[&str] = &["round", "polygon", "star", "wave", "outline"];
pub const PATTERNS: &[&str] = &["none", "ribs", "rings", "diamond"];
const TAU: f64 = core::f64::consts::TAU;

fn refuse(code: &str, msg: &str) -> Error {
    Error::Msg(format!("{code}: {msg}"))
}

/// How many rows a vase at n points may have within the triangle limit.
pub fn max_rows(n: usize, hollow: bool) -> i64 {
    let fixed = if hollow { 12.0 * n as f64 } else { 3.0 * n as f64 };
    (((MAX_TRIS as f64) * 0.95 - fixed) / ((if hollow { 4.0 } else { 2.0 }) * n as f64)).floor().max(2.0) as i64
}

/// Monotone cubic through (x, y) points (Fritsch–Carlson): never overshoots between the points.
fn monotone(xs: &[f64], ys: &[f64]) -> Box<dyn Fn(f64) -> f64> {
    let n = xs.len();
    let mut d = vec![0.0; n.saturating_sub(1)];
    let mut m = vec![0.0; n];
    for i in 0..n.saturating_sub(1) {
        let dx = xs[i + 1] - xs[i];
        d[i] = if dx != 0.0 { (ys[i + 1] - ys[i]) / dx } else { 0.0 };
    }
    if n >= 1 {
        m[0] = d[0];
        m[n - 1] = d[n - 2];
    }
    for i in 1..n.saturating_sub(1) {
        m[i] = if d[i - 1] * d[i] <= 0.0 { 0.0 } else { (d[i - 1] + d[i]) / 2.0 };
    }
    for i in 0..n.saturating_sub(1) {
        if d[i] == 0.0 {
            m[i] = 0.0;
            m[i + 1] = 0.0;
            continue;
        }
        let a = m[i] / d[i];
        let b = m[i + 1] / d[i];
        let s = a * a + b * b;
        if s > 9.0 {
            let k = 3.0 / s.sqrt();
            m[i] = k * a * d[i];
            m[i + 1] = k * b * d[i];
        }
    }
    let xs = xs.to_vec();
    let ys = ys.to_vec();
    Box::new(move |x: f64| {
        if x <= xs[0] {
            return ys[0];
        }
        if x >= xs[n - 1] {
            return ys[n - 1];
        }
        let mut i = 0usize;
        while i + 1 < n && x > xs[i + 1] {
            i += 1;
        }
        let h = xs[i + 1] - xs[i];
        let t = (x - xs[i]) / h;
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * ys[i] + (t3 - 2.0 * t2 + t) * h * m[i] + (-2.0 * t3 + 3.0 * t2) * ys[i + 1] + (t3 - t2) * h * m[i + 1]
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct BodyOpts {
    pub body: String,
    pub width: f64,
    pub foot_w: Option<f64>,
    pub mouth_w: Option<f64>,
    pub wall: f64,
    pub rows: usize,
    pub points: Vec<[f64; 2]>,
}
impl Default for BodyOpts {
    fn default() -> Self {
        BodyOpts { body: "belly".into(), width: 90.0, foot_w: None, mouth_w: None, wall: 2.0, rows: 40, points: Vec::new() }
    }
}

fn controls(o: &BodyOpts) -> Res<Vec<[f64; 2]>> {
    let r_w = o.width / 2.0;
    let r_f = o.foot_w.unwrap_or(o.width * 0.6) / 2.0;
    let r_m = o.mouth_w.unwrap_or(o.width * 0.6) / 2.0;
    Ok(match o.body.as_str() {
        "" | "belly" => vec![[0.0, r_f], [0.35, r_w], [0.75, (r_w + r_m) / 2.0], [1.0, r_m]],
        "straight" => vec![[0.0, r_w], [1.0, r_w]],
        "cone" => vec![[0.0, r_f], [1.0, r_w]],
        "barrel" => vec![[0.0, r_f], [0.5, r_w], [1.0, r_m]],
        "tulip" => vec![[0.0, r_f], [0.4, r_w * 0.8], [0.7, r_w], [1.0, r_m]],
        "bottle" => vec![[0.0, r_f], [0.2, r_w], [0.55, r_w * 0.9], [0.75, r_m * 1.05], [1.0, r_m]],
        "drawn" => {
            let mut p: Vec<[f64; 2]> = o.points.iter().map(|[f, r]| [f.clamp(0.0, 1.0), *r]).collect();
            p.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(core::cmp::Ordering::Equal));
            if p.len() < 3 || p.len() > 12 {
                return Err(refuse("profile", "the drawn profile needs 3 to 12 points"));
            }
            for i in 1..p.len() {
                if p[i][0] - p[i - 1][0] < 1e-6 {
                    p[i][0] = (p[i - 1][0] + 1e-4).min(1.0);
                }
            }
            if let Some(first) = p.first_mut() {
                first[0] = 0.0;
            }
            if let Some(last) = p.last_mut() {
                last[0] = 1.0;
            }
            let big = p.iter().map(|q| q[1]).fold(f64::NEG_INFINITY, f64::max);
            if !(big > 0.0) {
                return Err(refuse("profile", "the drawn profile has no width"));
            }
            p.iter().map(|[f, r]| [*f, r.max(0.0) / big * r_w]).collect()
        }
        _ => return Err(refuse("profile", &format!("unknown body {}", o.body))),
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct BodyProfile {
    pub f: Vec<f64>,
    pub r: Vec<f64>,
    pub held: bool,
}

/// The body at the rows and the widest control point; radii never under wall + 1 (held and said so).
pub fn body_profile(o: &BodyOpts) -> Res<BodyProfile> {
    let c = controls(o)?;
    let min_r = o.wall + 1.0;
    let g = monotone(&c.iter().map(|q| q[0]).collect::<Vec<_>>(), &c.iter().map(|q| q[1]).collect::<Vec<_>>());
    let mut held = c.iter().any(|q| q[1] < min_r);
    let mut fs: Vec<f64> = (0..=o.rows).map(|k| k as f64 / o.rows.max(1) as f64).collect();
    let mut top = [0.0, f64::NEG_INFINITY];
    for q in &c {
        if q[1] > top[1] + 1e-9 {
            top = *q;
        }
    }
    if !fs.iter().any(|f| (f - top[0]).abs() < 1e-6) {
        fs.push(top[0]);
        fs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    }
    let r: Vec<f64> = fs
        .iter()
        .map(|f| {
            let v = g(*f);
            if v < min_r {
                held = true;
                min_r
            } else {
                v
            }
        })
        .collect();
    Ok(BodyProfile { f: fs, r, held })
}

/// The cross-section radii at n angles (largest 1): round, polygon, star, wave or an outline turned round its middle.
pub fn section(kind: &str, n: usize, o: &Value) -> Res<Vec<f64>> {
    let mut out = vec![1.0f64; n];
    if kind == "round" {
        return Ok(out);
    }
    let num = |k: &str, d: f64| o.get(k).and_then(Value::as_f64).unwrap_or(d);
    if kind == "polygon" {
        let m = num("sides", 6.0).round();
        let c = num("rounding", 0.0).clamp(0.0, 1.0);
        if !(3.0..=12.0).contains(&m) {
            return Err(refuse("section", "a polygon has 3 to 12 sides"));
        }
        let a = TAU / m;
        for j in 0..n {
            let th = TAU * j as f64 / n as f64;
            let u = th - (th / a + 1e-9).floor() * a;
            let rp = (core::f64::consts::PI / m).cos() / (u - core::f64::consts::PI / m).cos();
            out[j] = (1.0 - c) * rp + c;
        }
    } else if kind == "star" {
        let p = num("points", 5.0).round();
        let d = num("depth", 0.3).clamp(0.0, 0.9);
        if !(2.0..=24.0).contains(&p) {
            return Err(refuse("section", "a star has 2 to 24 points"));
        }
        for j in 0..n {
            let u = p * j as f64 / n as f64;
            let fr = u - u.floor();
            out[j] = 1.0 - d * if fr < 0.5 { 2.0 * fr } else { 2.0 - 2.0 * fr };
        }
    } else if kind == "wave" {
        let p = num("count", 6.0).round();
        let d = num("depth", 0.15).clamp(0.0, 0.9);
        for j in 0..n {
            out[j] = 1.0 - d * (1.0 - (TAU * p * j as f64 / n as f64).cos()) / 2.0;
        }
    } else if kind == "outline" {
        let pts: Vec<[f64; 2]> = o
            .get("points")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?])).collect())
            .unwrap_or_default();
        return outline_section(&pts, n);
    } else {
        return Err(refuse("section", &format!("unknown cross-section {kind}")));
    }
    let mx = out.iter().copied().fold(0.0, f64::max);
    if mx > 0.0 {
        for v in out.iter_mut() {
            *v /= mx;
        }
    }
    Ok(out)
}

fn outline_section(pts: &[[f64; 2]], n: usize) -> Res<Vec<f64>> {
    if pts.len() < 3 {
        return Err(refuse("outline", "the outline needs at least 3 points"));
    }
    let mut a2 = 0.0;
    let mut cx = 0.0;
    let mut cy = 0.0;
    for i in 0..pts.len() {
        let (x0, y0) = (pts[i][0], pts[i][1]);
        let (x1, y1) = (pts[(i + 1) % pts.len()][0], pts[(i + 1) % pts.len()][1]);
        let w = x0 * y1 - x1 * y0;
        a2 += w;
        cx += (x0 + x1) * w;
        cy += (y0 + y1) * w;
    }
    if a2.abs() < 1e-12 {
        return Err(refuse("outline", "the outline has no area"));
    }
    cx /= 3.0 * a2;
    cy /= 3.0 * a2;
    let p: Vec<[f64; 2]> = pts.iter().map(|[x, y]| [x - cx, y - cy]).collect();
    let mut out = vec![0.0; n];
    for j in 0..n {
        let dx = (TAU * j as f64 / n as f64).cos();
        let dy = (TAU * j as f64 / n as f64).sin();
        let mut hits = 0;
        let mut rr = 0.0;
        for i in 0..p.len() {
            let a = p[i];
            let b = p[(i + 1) % p.len()];
            let s1 = dx * a[1] - dy * a[0];
            let s2 = dx * b[1] - dy * b[0];
            if (s1 <= 0.0 && s2 > 0.0) || (s1 > 0.0 && s2 <= 0.0) {
                let t = s1 / (s1 - s2);
                let px = a[0] + t * (b[0] - a[0]);
                let py = a[1] + t * (b[1] - a[1]);
                let d = px * dx + py * dy;
                if d > 1e-12 {
                    hits += 1;
                    rr = d;
                }
            }
        }
        if hits != 1 {
            return Err(refuse("outline", "the outline is crossed more than once by a line from its middle"));
        }
        out[j] = rr;
    }
    let mx = out.iter().copied().fold(0.0, f64::max);
    if mx > 0.0 {
        for v in out.iter_mut() {
            *v /= mx;
        }
    }
    Ok(out)
}

/// Offset a ring of points (counter-clockwise) outwards by d (inwards when negative): mitre joints, capped at 3.
pub fn offset_ring(p: &[[f64; 2]], d: f64) -> Vec<[f64; 2]> {
    let n = p.len();
    let mut out = Vec::with_capacity(n);
    for j in 0..n {
        let a = p[(j + n - 1) % n];
        let b = p[j];
        let c = p[(j + 1) % n];
        let mut e1x = b[0] - a[0];
        let mut e1y = b[1] - a[1];
        let mut e2x = c[0] - b[0];
        let mut e2y = c[1] - b[1];
        let l1 = e1x.hypot(e1y);
        let l2 = e2x.hypot(e2y);
        let l1 = if l1 == 0.0 { 1.0 } else { l1 };
        let l2 = if l2 == 0.0 { 1.0 } else { l2 };
        e1x /= l1;
        e1y /= l1;
        e2x /= l2;
        e2y /= l2;
        let (n1x, n1y, n2x, n2y) = (e1y, -e1x, e2y, -e2x);
        let (mut bx, mut by) = (n1x + n2x, n1y + n2y);
        let bl = bx.hypot(by);
        if bl < 1e-9 {
            bx = n1x;
            by = n1y;
        } else {
            bx /= bl;
            by /= bl;
        }
        let k = 3.0f64.min(1.0 / (bx * n1x + by * n1y).max(0.05));
        out.push([b[0] + bx * d * k, b[1] + by * d * k]);
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct HoleSettings {
    pub mid: bool,
    pub mid_dia: f64,
    pub count: i64,
    pub dia: f64,
    pub circle: f64,
    pub start: f64,
}

fn hole_num(o: &serde_json::Map<String, Value>, k: &str, d: f64) -> f64 {
    o.get(k).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(d)
}

/// The hole settings in the current form {mid, midDia, count, dia, circle, start}; the old form {count, dia} is read as
/// before: count 1 = the middle hole only, count n > 1 = n on the automatic circle and no middle hole. None when
/// nothing is asked.
pub fn normalize_holes(h: &Value) -> Res<Option<HoleSettings>> {
    let Some(o) = h.as_object() else { return Ok(None) };
    let new_form = o.contains_key("mid") || o.contains_key("circle") || o.contains_key("start") || o.contains_key("midDia");
    let dia = hole_num(o, "dia", f64::NAN);
    let r = if new_form {
        HoleSettings {
            mid: o.get("mid").and_then(Value::as_bool).unwrap_or(false),
            mid_dia: hole_num(o, "midDia", dia),
            count: hole_num(o, "count", 0.0).round() as i64,
            dia,
            circle: hole_num(o, "circle", 0.0),
            start: hole_num(o, "start", 0.0),
        }
    } else {
        let n = hole_num(o, "count", 0.0).round() as i64;
        if n == 1 {
            HoleSettings { mid: true, mid_dia: dia, count: 0, dia, circle: 0.0, start: 0.0 }
        } else {
            HoleSettings { mid: false, mid_dia: dia, count: n, dia, circle: 0.0, start: 0.0 }
        }
    };
    if r.count > 25 {
        return Err(refuse("holes", "at most 25 holes on the circle"));
    }
    if r.count < 0 || !(r.mid || r.count > 0) {
        return Ok(None);
    }
    if r.mid && !(r.mid_dia >= 1.0) {
        return Err(refuse("holes", "the middle hole must be at least 1 mm"));
    }
    if r.count > 0 && !(r.dia >= 1.0) {
        return Err(refuse("holes", "the holes must be at least 1 mm"));
    }
    Ok(Some(r))
}

#[derive(Clone, Debug, PartialEq)]
pub struct MadeHole {
    pub x: f64,
    pub y: f64,
    pub dia: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct LeftHole {
    pub n: i64,
    pub why: &'static str,
}
#[derive(Clone, Debug, PartialEq)]
pub struct HolePlan {
    pub made: Vec<MadeHole>,
    pub left: Vec<LeftHole>,
    pub asked: i64,
    pub min_r: f64,
    pub circle: f64,
}

fn seg_dist2(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (abx, aby) = (b[0] - a[0], b[1] - a[1]);
    let l = abx * abx + aby * aby;
    let t = if l > 0.0 { (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / l).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * abx).hypot(p[1] - a[1] - t * aby)
}

/// Fit the holes on a floor outline (plan points about the origin). The middle hole first, then the ring in order from
/// the start angle. A ring hole is left out when under 1 mm would stay to the floor edge ('edge'), the middle hole
/// ('middle') or a hole made before it ('neighbour').
pub fn plan_holes(holes: &Value, floor_plan: &[[f64; 2]]) -> Res<Option<HolePlan>> {
    let Some(h) = normalize_holes(holes)? else { return Ok(None) };
    let min_r = floor_plan.iter().map(|p| p[0].hypot(p[1])).fold(f64::INFINITY, f64::min);
    let m = floor_plan.len();
    let inside = |x: f64, y: f64| -> bool {
        let mut c = false;
        let mut j = m.saturating_sub(1);
        for i in 0..m {
            let (xi, yi) = (floor_plan[i][0], floor_plan[i][1]);
            let (xj, yj) = (floor_plan[j][0], floor_plan[j][1]);
            if (yi > y) != (yj > y) && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi {
                c = !c;
            }
            j = i;
        }
        c
    };
    let room = |x: f64, y: f64| -> f64 {
        if !inside(x, y) {
            return -1.0;
        }
        let mut d = f64::INFINITY;
        for i in 0..m {
            d = d.min(seg_dist2([x, y], floor_plan[i], floor_plan[(i + 1) % m]));
        }
        d
    };
    let mut made: Vec<MadeHole> = Vec::new();
    let mut left: Vec<LeftHole> = Vec::new();
    let mut asked = 0i64;
    let min_gap = 1.0;
    if h.mid {
        asked += 1;
        if room(0.0, 0.0) >= h.mid_dia / 2.0 + min_gap {
            made.push(MadeHole { x: 0.0, y: 0.0, dia: h.mid_dia });
        } else {
            left.push(LeftHole { n: 0, why: "edge" });
        }
    }
    let rc = if h.circle > 0.0 { h.circle / 2.0 } else { ((min_r - h.dia / 2.0 - 1.0) * 0.55).max(0.0) };
    let mut ring: Vec<MadeHole> = Vec::new();
    for i in 0..h.count {
        asked += 1;
        let a = (h.start + 360.0 * i as f64 / h.count as f64) * core::f64::consts::PI / 180.0;
        let (x, y) = (rc * a.cos(), rc * a.sin());
        let n = i + 1;
        let mut why: Option<&'static str> = None;
        if room(x, y) < h.dia / 2.0 + min_gap {
            why = Some("edge");
        } else if h.mid && made.first().is_some_and(|q| q.x == 0.0 && q.y == 0.0) && x.hypot(y) - h.dia / 2.0 - h.mid_dia / 2.0 < min_gap {
            why = Some("middle");
        } else if ring.iter().any(|q: &MadeHole| (x - q.x).hypot(y - q.y) - h.dia < min_gap) {
            why = Some("neighbour");
        }
        if let Some(w) = why {
            left.push(LeftHole { n, why: w });
        } else {
            let q = MadeHole { x, y, dia: h.dia };
            ring.push(q.clone());
            made.push(q);
        }
    }
    Ok(Some(HolePlan { made, left, asked, min_r, circle: 2.0 * rc }))
}
