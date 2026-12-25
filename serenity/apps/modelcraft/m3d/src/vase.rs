//! vase-solid.js (0.13 MW.101) — the vase and pot's body profile (monotone cubic control points, held at wall + 1), the
//! cross-sections (round, polygon, star, wave, outline), plan ring offsets and the level limit. The mesh builder
//! (vaseSolid, holes, saucer, lid) is left for a later slice. Ported from `modelcraft-v0.14.0/app/vase-solid.js`.

use std::cell::Cell;

use serde_json::Value;

use crate::gridbin::BoolOps;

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
pub(crate) fn monotone(xs: &[f64], ys: &[f64]) -> Box<dyn Fn(f64) -> f64> {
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

pub(crate) fn controls(o: &BodyOpts) -> Res<Vec<[f64; 2]>> {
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

#[derive(Clone, Debug)]
pub struct VaseOpts {
    pub body: String,
    pub width: f64,
    pub height: f64,
    pub foot_w: Option<f64>,
    pub mouth_w: Option<f64>,
    pub wall: f64,
    pub floor: f64,
    pub rows: f64,
    pub n: f64,
    pub section: String,
    pub section_opt: Value,
    pub top: String,
    pub top_opt: Value,
    pub twist: f64,
    pub pattern: String,
    pub pat_count: f64,
    pub pat_depth: f64,
    pub foot_height: f64,
    pub foot_inset: f64,
    pub hollow: bool,
    pub points: Vec<[f64; 2]>,
    pub holes: Value,
    pub holes_plan_only: bool,
}
impl Default for VaseOpts {
    fn default() -> Self {
        VaseOpts {
            body: "belly".into(),
            width: 90.0,
            height: 120.0,
            foot_w: Some(60.0),
            mouth_w: Some(70.0),
            wall: 2.0,
            floor: 2.0,
            rows: 40.0,
            n: 96.0,
            section: "round".into(),
            section_opt: Value::Null,
            top: "same".into(),
            top_opt: Value::Null,
            twist: 0.0,
            pattern: "none".into(),
            pat_count: 12.0,
            pat_depth: 0.0,
            foot_height: 0.0,
            foot_inset: 0.0,
            hollow: true,
            points: Vec::new(),
            holes: Value::Null,
            holes_plan_only: false,
        }
    }
}
impl VaseOpts {
    fn body_opts(&self) -> BodyOpts {
        BodyOpts {
            body: self.body.clone(),
            width: self.width,
            foot_w: self.foot_w,
            mouth_w: self.mouth_w,
            wall: self.wall,
            rows: self.rows.max(0.0) as usize,
            points: self.points.clone(),
        }
    }
}

struct ProfileFn {
    g: Box<dyn Fn(f64) -> f64>,
    min_r: f64,
    held: Cell<bool>,
}
impl ProfileFn {
    fn r(&self, f: f64) -> f64 {
        let v = (self.g)(f);
        if v < self.min_r {
            self.held.set(true);
            self.min_r
        } else {
            v
        }
    }
}
fn profile_fn(o: &VaseOpts) -> Res<(ProfileFn, Vec<[f64; 2]>)> {
    let c = controls(&o.body_opts())?;
    let min_r = o.wall + 1.0;
    let g = monotone(&c.iter().map(|q| q[0]).collect::<Vec<_>>(), &c.iter().map(|q| q[1]).collect::<Vec<_>>());
    let held = c.iter().any(|q| q[1] < min_r);
    Ok((ProfileFn { g, min_r, held: Cell::new(held) }, c))
}
fn levels_of(o: &VaseOpts, rows: usize, c: &[[f64; 2]]) -> Vec<f64> {
    let mut fs: Vec<f64> = (0..=rows).map(|k| k as f64 / rows.max(1) as f64).collect();
    let mut top = [0.0, f64::NEG_INFINITY];
    for q in c {
        if q[1] > top[1] + 1e-9 {
            top = *q;
        }
    }
    if !fs.iter().any(|f| (f - top[0]).abs() < 1e-6) {
        fs.push(top[0]);
        fs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(core::cmp::Ordering::Equal));
    }
    let _ = o;
    fs
}
fn smooth(s: f64) -> f64 {
    s * s * (3.0 - 2.0 * s)
}

struct RingFn<'a> {
    o: &'a VaseOpts,
    n: usize,
    pf: &'a ProfileFn,
    sec_a: Vec<f64>,
    sec_b: Vec<f64>,
    held: Cell<bool>,
}
impl RingFn<'_> {
    fn ring(&self, f: f64, shrink: f64) -> Vec<[f64; 2]> {
        let twist = self.o.twist * core::f64::consts::PI / 180.0;
        let depth = self.o.pat_depth.max(0.0);
        let cnt = (self.o.pat_count.max(1.0)).round();
        let r = self.pf.r(f);
        let s = smooth(f.clamp(0.0, 1.0));
        let ta = twist * f;
        let (ca, sa) = (ta.cos(), ta.sin());
        let mut pts: Vec<[f64; 2]> = Vec::with_capacity(self.n);
        for j in 0..self.n {
            let th = TAU * j as f64 / self.n as f64;
            let p = match self.o.pattern.as_str() {
                "ribs" => (1.0 + (cnt * th).cos()) / 2.0,
                "rings" => (1.0 + (TAU * cnt * f).cos()) / 2.0,
                "diamond" => {
                    let ph = core::f64::consts::PI * cnt * f * 0.5;
                    ((1.0 + (cnt * th + ph).cos()) / 2.0) * ((1.0 + (cnt * th - ph).cos()) / 2.0)
                }
                _ => 0.0,
            };
            let a = self.sec_a.get(j).copied().unwrap_or(1.0);
            let b = self.sec_b.get(j).copied().unwrap_or(1.0);
            let mut rho = r * (a * (1.0 - s) + b * s) - depth * p - shrink;
            if rho < self.pf.min_r {
                rho = self.pf.min_r;
                self.held.set(true);
            }
            pts.push([rho * th.cos() * ca - rho * th.sin() * sa, rho * th.cos() * sa + rho * th.sin() * ca]);
        }
        pts
    }
}

pub(crate) struct VBuilder {
    pub(crate) v: Vec<[f64; 3]>,
    pub(crate) tris: Vec<[usize; 3]>,
}
impl VBuilder {
    pub(crate) fn new() -> VBuilder {
        VBuilder { v: Vec::new(), tris: Vec::new() }
    }
    pub(crate) fn add(&mut self, pts: &[[f64; 2]], z: f64) -> Vec<usize> {
        pts.iter()
            .map(|p| {
                self.v.push([p[0], p[1], z]);
                self.v.len() - 1
            })
            .collect()
    }
    pub(crate) fn t(&mut self, a: usize, b: usize, c: usize) {
        if a != b && b != c && a != c {
            self.tris.push([a, b, c]);
        }
    }
    pub(crate) fn strip(&mut self, a: &[usize], b: &[usize]) {
        let n = a.len();
        for j in 0..n {
            let j1 = (j + 1) % n;
            if let (Some(&a0), Some(&a1), Some(&b0), Some(&b1)) = (a.get(j), a.get(j1), b.get(j1), b.get(j)) {
                self.t(a0, a1, b0);
                self.t(a0, b0, b1);
            }
        }
    }
    pub(crate) fn fan(&mut self, c: usize, ring: &[usize], up: bool) {
        let n = ring.len();
        for j in 0..n {
            let j1 = (j + 1) % n;
            if let (Some(&r0), Some(&r1)) = (ring.get(j), ring.get(j1)) {
                if up {
                    self.t(c, r0, r1);
                } else {
                    self.t(c, r1, r0);
                }
            }
        }
    }
    pub(crate) fn centre(&mut self, ring: &[usize], z: f64) -> usize {
        let n = ring.len().max(1) as f64;
        let mut x = 0.0;
        let mut y = 0.0;
        for i in ring {
            if let Some(p) = self.v.get(*i) {
                x += p[0];
                y += p[1];
            }
        }
        self.v.push([x / n, y / n, z]);
        self.v.len() - 1
    }
    pub(crate) fn out(&self) -> Vec<[[f64; 3]; 3]> {
        let mut r: Vec<[[f64; 3]; 3]> =
            self.tris.iter().filter_map(|[a, b, c]| Some([*self.v.get(*a)?, *self.v.get(*b)?, *self.v.get(*c)?])).collect();
        if volume_tris(&r) < 0.0 {
            r = r.into_iter().map(|[a, b, c]| [a, c, b]).collect();
        }
        r
    }
}

pub fn volume_tris(tris: &[[[f64; 3]; 3]]) -> f64 {
    let mut v = 0.0;
    for [a, b, c] in tris {
        v += (a[0] * (b[1] * c[2] - b[2] * c[1]) + a[1] * (b[2] * c[0] - b[0] * c[2]) + a[2] * (b[0] * c[1] - b[1] * c[0])) / 6.0;
    }
    v
}
fn seg_dist(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let (abx, aby, abz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    let l = abx * abx + aby * aby + abz * abz;
    let t = if l > 0.0 { (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby + (p[2] - a[2]) * abz) / l).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * abx).hypot(p[1] - a[1] - t * aby).hypot(p[2] - a[2] - t * abz)
}

#[derive(Clone, Debug, PartialEq)]
pub struct VaseStats {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub triangles: usize,
    pub thinnest: Option<f64>,
    pub overhang: f64,
    pub volume: f64,
    pub held: bool,
    pub skin: usize,
    pub rows: usize,
    pub n: usize,
    pub mesh: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct VaseRings {
    pub top: Vec<[f64; 2]>,
    pub inner_top: Option<Vec<[f64; 2]>>,
    pub foot_wide: Vec<[f64; 2]>,
    pub foot: Option<(Vec<[f64; 2]>, Vec<[f64; 2]>)>,
    pub floor: Option<Vec<[f64; 2]>>,
    pub hollow: bool,
    pub foot_h: f64,
    pub floor_z: f64,
    pub max_r: f64,
    pub mouth_inner_r: f64,
}
#[derive(Clone, Debug)]
pub struct VaseSolid {
    pub tris: Vec<[[f64; 3]; 3]>,
    pub stats: VaseStats,
    pub rings: VaseRings,
    pub holes: Option<HolePlan>,
}

/// `vaseSolid(o)`: the vase (or pot) as one closed solid; the drain holes are planned and, unless holes_plan_only, cut
/// through the floor with the supplied boolean ops.
pub fn vase_solid(o: &VaseOpts, mut ops: Option<&mut dyn BoolOps>) -> Res<VaseSolid> {
    let hollow = o.hollow;
    let wall = o.wall;
    let floor = o.floor;
    let n = (((o.n / 4.0).round() * 4.0).max(24.0)) as usize;
    let h = o.height;
    if hollow && !(wall >= MIN_WALL) {
        return Err(refuse("wall", "the wall must be at least 0.4 mm"));
    }
    if o.twist.abs() > 720.0 {
        return Err(refuse("twist", "the twist must be 720 degrees or less"));
    }
    if !(h > 0.0) || !(o.width > 0.0) {
        return Err(refuse("profile", "the height and width must be above zero"));
    }
    let foot_h = o.foot_height.max(0.0);
    let inset = o.foot_inset.max(0.0);
    if foot_h >= h * 0.5 {
        return Err(refuse("foot", "the foot is too high for the vase"));
    }
    let body_h = h - foot_h;
    let rows = (((o.rows / 20.0).round() * 20.0) as usize).max(20).min(400).max(2);
    let cap = max_rows(n, hollow);
    if rows as i64 > cap {
        return Err(refuse("size", "this makes more than 100000 triangles"));
    }
    let (pf, c) = profile_fn(o)?;
    let lv = levels_of(o, rows, &c);
    if hollow && c.last().is_some_and(|q| q[1] < wall) {
        return Err(refuse("mouth", "the mouth is narrower than twice the wall"));
    }
    let sec_a = section(&o.section, n, if o.section_opt.is_null() { &Value::Null } else { &o.section_opt })?;
    let sec_b = if o.top.is_empty() || o.top == "same" {
        sec_a.clone()
    } else {
        section(&o.top, n, if o.top_opt.is_null() { &Value::Null } else { &o.top_opt })?
    };
    let ringf = RingFn { o, n, pf: &pf, sec_a, sec_b, held: Cell::new(false) };
    let z_of = |f: f64| foot_h + f * body_h;
    let mut b = VBuilder::new();
    let outer: Vec<Vec<usize>> = lv.iter().map(|f| b.add(&ringf.ring(*f, 0.0), z_of(*f))).collect();
    let plan: Vec<Vec<[f64; 2]>> = lv.iter().map(|f| ringf.ring(*f, 0.0)).collect();
    let r0 = pf.r(0.0);
    let mut foot_info: Option<(Vec<[f64; 2]>, Vec<[f64; 2]>)> = None;
    let bottom_ring;
    let bottom_z;
    if o.foot_height > 0.0 {
        let ring_w = wall.max(2.0);
        if r0 - inset - ring_w < 1.0 {
            return Err(refuse("foot", "the foot ring does not fit under the vase"));
        }
        let sa = ringf.ring(0.0, inset);
        let sb = ringf.ring(0.0, inset + ring_w);
        let a = b.add(&sa, 0.0);
        let bb = b.add(&sb, 0.0);
        let b_top = b.add(&sb, foot_h);
        if let Some(o0) = outer.first() {
            let a2: Vec<usize> = a.clone();
            b.strip(&a2, o0);
        }
        b.strip(&bb, &a);
        b.strip(&b_top, &bb);
        bottom_ring = b_top;
        bottom_z = foot_h;
        foot_info = Some((sa, sb));
    } else {
        bottom_ring = outer.first().cloned().unwrap_or_default();
        bottom_z = 0.0;
    }
    for k in 0..outer.len().saturating_sub(1) {
        let a = outer[k].clone();
        let bb = outer[k + 1].clone();
        b.strip(&a, &bb);
    }
    let c0 = b.centre(&bottom_ring, bottom_z);
    b.fan(c0, &bottom_ring, false);
    let top = outer.last().cloned().unwrap_or_default();
    let top_plan = plan.last().cloned().unwrap_or_default();
    let mut inner_top_plan: Option<Vec<[f64; 2]>> = None;
    let mut floor_plan: Option<Vec<[f64; 2]>> = None;
    let mut thinnest: Option<f64> = None;
    if hollow {
        let f_floor = floor / body_h;
        if floor < MIN_WALL {
            return Err(refuse("wall", "the floor must be at least 0.4 mm"));
        }
        if f_floor >= 0.9 {
            return Err(refuse("wall", "the floor is too thick for the vase"));
        }
        let rows_i = ((rows as f64 * (1.0 - f_floor)).round() as usize).max(2);
        let mut rings_i: Vec<(f64, Vec<[f64; 2]>)> = Vec::new();
        for m in 0..=rows_i {
            let f = f_floor + (1.0 - f_floor) * (m as f64 / rows_i as f64);
            let e = 1e-3;
            let fa = (f + e).min(1.0);
            let fb = (f - e).max(0.0);
            let den = fa - fb;
            let slope = if den > 0.0 {
                let d = (pf.r(fa) - pf.r(fb)) / den / body_h;
                1.0 / (1.0 + d * d).sqrt()
            } else {
                1.0
            };
            let pts = offset_ring(&ringf.ring(f, 0.0), -wall / slope.max(0.5));
            rings_i.push((f, pts));
        }
        let inner: Vec<Vec<usize>> = rings_i.iter().map(|(f, pts)| b.add(pts, z_of(*f))).collect();
        for m in 0..inner.len().saturating_sub(1) {
            let a = inner[m + 1].clone();
            let bb = inner[m].clone();
            b.strip(&a, &bb);
        }
        if let Some(last) = inner.last().cloned() {
            b.strip(&top, &last);
        }
        let f0 = inner.first().cloned().unwrap_or_default();
        let z0 = z_of(rings_i.first().map_or(f_floor, |q| q.0));
        let c1 = b.centre(&f0, z0);
        b.fan(c1, &f0, true);
        inner_top_plan = rings_i.last().map(|q| q.1.clone());
        floor_plan = rings_i.first().map(|q| q.1.clone());
        // the thinnest wall, measured: inner points against the outer rings and vertical edges near the same height
        let mut best = f64::INFINITY;
        let o3: Vec<Vec<[f64; 3]>> = outer.iter().map(|ids| ids.iter().filter_map(|i| b.v.get(*i).copied()).collect()).collect();
        for (f, pts) in &rings_i {
            let z = z_of(*f);
            let mut k0 = 0usize;
            while k0 + 1 < lv.len() && z_of(lv[k0 + 1]) < z {
                k0 += 1;
            }
            for p0 in pts {
                let p = [p0[0], p0[1], z];
                let k_from = k0.saturating_sub(2);
                let k_to = (lv.len().min(k0 + 3)).saturating_sub(1);
                for k in k_from..=k_to {
                    if let Some(ring) = o3.get(k) {
                        for j in 0..n {
                            let a = ring[j % ring.len().max(1)];
                            let bq = ring[(j + 1) % ring.len().max(1)];
                            best = best.min(seg_dist(p, a, bq));
                            if k + 1 < lv.len() {
                                let up = o3.get(k + 1).and_then(|r| r.get(j % r.len().max(1))).copied().unwrap_or(a);
                                best = best.min(seg_dist(p, a, up));
                            }
                        }
                    }
                }
            }
        }
        thinnest = Some(best);
    } else {
        let c1 = b.centre(&top, z_of(1.0));
        b.fan(c1, &top, true);
    }
    let mut tris = b.out();
    let skin_tris = tris.len();
    let sk = b.v.clone();
    let mut over = 0.0f64;
    {
        let mut lean = |p: [f64; 3], q: [f64; 3]| {
            let dz = q[2] - p[2];
            if dz <= 1e-9 {
                return;
            }
            let rad = p[0].hypot(p[1]);
            if rad == 0.0 {
                return;
            }
            let d = ((q[0] - p[0]) * p[0] + (q[1] - p[1]) * p[1]) / rad;
            if d > 0.0 {
                over = over.max(d.atan2(dz) * 180.0 / core::f64::consts::PI);
            }
        };
        for k in 0..outer.len().saturating_sub(1) {
            for j in 0..n {
                if let (Some(&a), Some(&bq)) = (outer[k].get(j), outer[k + 1].get(j)) {
                    if let (Some(pa), Some(pb)) = (sk.get(a), sk.get(bq)) {
                        lean(*pa, *pb);
                    }
                }
            }
        }
        if let Some((sa, _)) = &foot_info
            && let Some(o0) = outer.first()
        {
            for j in 0..n {
                if let (Some(pa), Some(&id)) = (sa.get(j), o0.get(j)) {
                    if let Some(pb) = sk.get(id) {
                        lean([pa[0], pa[1], 0.0], *pb);
                    }
                }
            }
        }
    }
    let holes = if hollow { plan_holes(&o.holes, floor_plan.as_deref().unwrap_or(&[]))? } else { None };
    if let Some(hp) = &holes {
        if hp.made.is_empty() {
            return Err(refuse("holes", "the holes do not fit the floor: use fewer or smaller ones"));
        }
        if !o.holes_plan_only {
            let Some(ops) = ops.as_deref_mut() else { return Err(refuse("cut", "the holes need the solid library")) };
            let mut cut: Vec<[[f64; 3]; 3]> = Vec::new();
            let seg = 24usize;
            let z0 = -1.0;
            let z1 = foot_h + floor + 0.5 * floor;
            for hole in &hp.made {
                let mut cb = VBuilder::new();
                let ring: Vec<[f64; 2]> = (0..seg)
                    .map(|j| {
                        let a = TAU * j as f64 / seg as f64;
                        [hole.x + (hole.dia / 2.0) * a.cos(), hole.y + (hole.dia / 2.0) * a.sin()]
                    })
                    .collect();
                let lo = cb.add(&ring, z0);
                let hi = cb.add(&ring, z1);
                cb.strip(&lo, &hi);
                let cl = cb.centre(&lo, z0);
                cb.fan(cl, &lo, false);
                let ch = cb.centre(&hi, z1);
                cb.fan(ch, &hi, true);
                cut.extend(cb.out());
            }
            tris = ops.cut(&tris, &cut)?;
        }
    }
    let tris = tris;
    if tris.len() > MAX_TRIS {
        return Err(refuse("size", "this makes more triangles than allowed"));
    }
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in &tris {
        for p in t {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    let mouth_inner_r = inner_top_plan.as_ref().map_or(0.0, |p| p.iter().map(|q| q[0].hypot(q[1])).fold(f64::INFINITY, f64::min));
    Ok(VaseSolid {
        stats: VaseStats {
            width: hi[0] - lo[0],
            depth: hi[1] - lo[1],
            height: hi[2] - lo[2],
            triangles: tris.len(),
            thinnest,
            overhang: over,
            volume: volume_tris(&tris) / 1000.0,
            held: pf.held.get() || ringf.held.get(),
            skin: skin_tris,
            rows,
            n,
            mesh: tris.len() > GROUP_MAX_TRIS,
        },
        rings: VaseRings {
            top: top_plan,
            inner_top: inner_top_plan,
            foot_wide: plan.first().cloned().unwrap_or_default(),
            foot: foot_info,
            floor: floor_plan,
            hollow,
            foot_h,
            floor_z: foot_h + floor,
            max_r: pf.r(0.0),
            mouth_inner_r,
        },
        holes,
        tris,
    })
}

#[derive(Clone, Debug)]
pub struct SaucerOpts {
    pub gap: f64,
    pub rim: f64,
    pub wall: f64,
    pub floor: f64,
    pub flare: Option<f64>,
}
impl Default for SaucerOpts {
    fn default() -> Self {
        SaucerOpts { gap: 3.0, rim: 12.0, wall: 2.0, floor: 2.0, flare: None }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct SaucerStats {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub triangles: usize,
    pub volume: f64,
    pub floor: f64,
    pub gap: f64,
}
#[derive(Clone, Debug)]
pub struct Saucer {
    pub tris: Vec<[[f64; 3]; 3]>,
    pub stats: SaucerStats,
    pub rings: (Vec<[f64; 2]>, Vec<[f64; 2]>),
}

/// `saucerSolid(vase, o)`: a saucer under the vase, its floor `gap` wider than the foot all round.
pub fn saucer_solid(vase: &VaseSolid, o: &SaucerOpts) -> Res<Saucer> {
    let (gap, rim, wall, floor) = (o.gap, o.rim, o.wall, o.floor);
    let flare = o.flare.unwrap_or(rim * 0.3);
    if !(gap >= 0.2) {
        return Err(refuse("wall", "the gap must be at least 0.2 mm"));
    }
    if !(wall >= MIN_WALL && floor >= MIN_WALL) {
        return Err(refuse("wall", "the saucer wall and floor must be at least 0.4 mm"));
    }
    if !(rim > 0.0) {
        return Err(refuse("wall", "the saucer rim must be above zero"));
    }
    let base = if vase.rings.foot.is_some() { offset_ring(&vase.rings.foot_wide, 0.0) } else { vase.rings.foot_wide.clone() };
    let i0 = offset_ring(&base, gap);
    let i1 = offset_ring(&base, gap + flare);
    let o0 = offset_ring(&i0, wall);
    let o1 = offset_ring(&i1, wall);
    let mut b = VBuilder::new();
    let z1 = floor + rim;
    let bo0 = b.add(&o0, 0.0);
    let bo1 = b.add(&o1, z1);
    let bi1 = b.add(&i1, z1);
    let bi0 = b.add(&i0, floor);
    let c0 = b.centre(&bo0, 0.0);
    b.fan(c0, &bo0, false);
    b.strip(&bo0, &bo1);
    b.strip(&bo1, &bi1);
    b.strip(&bi1, &bi0);
    let c1 = b.centre(&bi0, floor);
    b.fan(c1, &bi0, true);
    let tris = b.out();
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in &tris {
        for p in t {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    Ok(Saucer {
        stats: SaucerStats {
            width: hi[0] - lo[0],
            depth: hi[1] - lo[1],
            height: hi[2] - lo[2],
            triangles: tris.len(),
            volume: volume_tris(&tris) / 1000.0,
            floor,
            gap,
        },
        tris,
        rings: (i0, i1),
    })
}

#[derive(Clone, Debug)]
pub struct LidOpts {
    pub gap: f64,
    pub lip_depth: f64,
    pub cap: f64,
    pub knob: bool,
    pub knob_dia: f64,
    pub knob_height: f64,
}
impl Default for LidOpts {
    fn default() -> Self {
        LidOpts { gap: 0.4, lip_depth: 8.0, cap: 2.4, knob: false, knob_dia: 16.0, knob_height: 10.0 }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct LidStats {
    pub width: f64,
    pub depth: f64,
    pub height: f64,
    pub triangles: usize,
    pub volume: f64,
    pub gap: f64,
    pub lip_depth: f64,
}
#[derive(Clone, Debug)]
pub struct Lid {
    pub tris: Vec<[[f64; 3]; 3]>,
    pub stats: LidStats,
}

/// `lidSolid(vase, o)`: a lid for a hollow vase: the lip just inside the mouth, the plate on it, an optional knob.
pub fn lid_solid(vase: &VaseSolid, o: &LidOpts) -> Res<Lid> {
    if !vase.rings.hollow {
        return Err(refuse("lid", "a solid vase has no mouth: a lid needs a hollow vase"));
    }
    let (gap, lip_depth, cap) = (o.gap, o.lip_depth, o.cap);
    if !(gap >= 0.1) {
        return Err(refuse("lid", "the gap must be at least 0.1 mm"));
    }
    if !(lip_depth >= 1.0 && cap >= MIN_WALL) {
        return Err(refuse("lid", "the lip must be at least 1 mm deep and the cap at least 0.4 mm"));
    }
    let Some(inner_top) = vase.rings.inner_top.as_ref() else { return Err(refuse("lid", "this vase has no mouth")) };
    let lip = offset_ring(inner_top, -gap);
    let min_lip = lip.iter().map(|p| p[0].hypot(p[1])).fold(f64::INFINITY, f64::min);
    if !(min_lip > 1.0) {
        return Err(refuse("lid", "the mouth is too small for a lip"));
    }
    let plate = &vase.rings.top;
    let mut b = VBuilder::new();
    let n = lip.len();
    let l0 = b.add(&lip, 0.0);
    let l1 = b.add(&lip, lip_depth);
    let p1 = b.add(plate, lip_depth);
    let p2 = b.add(plate, lip_depth + cap);
    let c0 = b.centre(&l0, 0.0);
    b.fan(c0, &l0, false);
    b.strip(&l0, &l1);
    b.strip(&l1, &p1);
    b.strip(&p1, &p2);
    let top_z = lip_depth + cap;
    if o.knob {
        let (kd, kh) = (o.knob_dia, o.knob_height);
        let min_p = plate.iter().map(|p| p[0].hypot(p[1])).fold(f64::INFINITY, f64::min);
        if !(kd / 2.0 < min_p - 1.0) {
            return Err(refuse("lid", "the knob is wider than the lid allows"));
        }
        let kr: Vec<[f64; 2]> = (0..n)
            .map(|j| {
                let a = TAU * j as f64 / n as f64;
                [(kd / 2.0) * a.cos(), (kd / 2.0) * a.sin()]
            })
            .collect();
        let k1 = b.add(&kr, top_z);
        let k2 = b.add(&kr, top_z + kh);
        b.strip(&p2, &k1);
        b.strip(&k1, &k2);
        let c2 = b.centre(&k2, top_z + kh);
        b.fan(c2, &k2, true);
    } else {
        let c2 = b.centre(&p2, top_z);
        b.fan(c2, &p2, true);
    }
    let tris = b.out();
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for t in &tris {
        for p in t {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    Ok(Lid {
        stats: LidStats {
            width: hi[0] - lo[0],
            depth: hi[1] - lo[1],
            height: hi[2] - lo[2],
            triangles: tris.len(),
            volume: volume_tris(&tris) / 1000.0,
            gap,
            lip_depth,
        },
        tris,
    })
}
