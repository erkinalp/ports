//! `stroke-clean.js` (`sketch.js`) — pen sketches become precise geometry (MarkupCraft 0.8 round 2, EG.55). Rules and
//! geometry only: no model, no network, no worker. A freehand stroke is a list of points; this file decides what it
//! was meant to be.
//!
//!   clean_stroke(points, opts)  → { kind, entity, score } | null      kind: line | circle | arc | rect | poly
//!   clean_sketch(strokes, targets, opts) → { adds[], report[], tol }   strokes joined to each other and to the
//!     drawing's own ends (the host passes the corners of the newest visible, editable objects as `targets`)
//!   fit_circle(points) → { cx, cy, r, rms } | null
//!
//! What it does, in order: a stroke that is nearly straight becomes a line (and a level or plumb one is made exactly
//! level or plumb when it is within `orthoDeg`); a closed stroke that is round becomes a circle, one with four
//! right-angled corners a rectangle, any other closed stroke a polygon; an open stroke that is part of a circle becomes
//! an arc; the rest are cut at their corners (Douglas–Peucker) into a polyline whose sides are squared the same way.
//! Then the ends of every stroke are pulled onto the nearest end of another stroke or of an object already in the
//! drawing when they are within `tol`.
//!
//! Open: `applySketch` (the one-undo-step `doc.add` loop — the app's model op).

use crate::js::{hypot, round as js_round};
use serde_json::{Value, json};

pub const TAU: f64 = std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone)]
pub struct Opt {
    pub ortho_deg: f64,
    pub right_deg: f64,
    pub tol_frac: f64,
    pub min_len_frac: f64,
    pub close_frac: f64,
    pub eps: Option<f64>,
    pub min_len: Option<f64>,
    pub tol: Option<f64>,
}

impl Default for Opt {
    fn default() -> Opt {
        Opt { ortho_deg: 8.0, right_deg: 12.0, tol_frac: 0.03, min_len_frac: 0.004, close_frac: 0.18, eps: None, min_len: None, tol: None }
    }
}

fn pts_of(v: &Value) -> Vec<Pt> {
    v.as_array()
        .map(|a| a.iter().filter_map(|p| Some(Pt { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()? })).collect())
        .unwrap_or_default()
}

fn dist(a: &Pt, b: &Pt) -> f64 {
    hypot(a.x - b.x, a.y - b.y)
}

fn len(pts: &[Pt]) -> f64 {
    let mut s = 0.0;
    for i in 1..pts.len() {
        s += dist(&pts[i - 1], &pts[i]);
    }
    s
}

/// The box's diagonal (the only measure the rules need).
fn box_d(pts: &[Pt]) -> f64 {
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for p in pts {
        if p.x < x0 {
            x0 = p.x;
        }
        if p.x > x1 {
            x1 = p.x;
        }
        if p.y < y0 {
            y0 = p.y;
        }
        if p.y > y1 {
            y1 = p.y;
        }
    }
    hypot(x1 - x0, y1 - y0)
}

/// Points closer than `eps` to the one before are dropped.
fn thin(pts: &[Pt], eps: f64) -> Vec<Pt> {
    let mut out: Vec<Pt> = Vec::new();
    for p in pts {
        if out.last().is_none_or(|l| dist(l, p) > eps) {
            out.push(*p);
        }
    }
    out
}

fn dist_to_seg(p: &Pt, a: &Pt, b: &Pt) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 != 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    hypot(p.x - (a.x + t * dx), p.y - (a.y + t * dy))
}

/// Douglas–Peucker: indexes of the kept points.
fn simplify(pts: &[Pt], eps: f64) -> Vec<usize> {
    let n = pts.len();
    let mut keep = vec![false; n];
    if n == 0 {
        return Vec::new();
    }
    keep[0] = true;
    if n > 1 {
        keep[n - 1] = true;
    }
    let mut stack: Vec<(usize, usize)> = vec![(0, n - 1)];
    while let Some((i, j)) = stack.pop() {
        let mut worst: Option<usize> = None;
        let mut wd = eps;
        for k in (i + 1)..j {
            if let (Some(p), Some(a), Some(b)) = (pts.get(k), pts.get(i), pts.get(j)) {
                let d = dist_to_seg(p, a, b);
                if d > wd {
                    wd = d;
                    worst = Some(k);
                }
            }
        }
        if let Some(w) = worst {
            keep[w] = true;
            stack.push((i, w));
            stack.push((w, j));
        }
    }
    let mut out: Vec<usize> = Vec::new();
    for (i, k) in keep.iter().enumerate() {
        if *k {
            out.push(i);
        }
    }
    out
}

pub struct Circle {
    pub cx: f64,
    pub cy: f64,
    pub r: f64,
    pub rms: f64,
}

/// Circle through the points by least squares (Kåsa): { cx, cy, r, rms }.
fn fit_circle_pts(pts: &[Pt]) -> Option<Circle> {
    let n = pts.len() as f64;
    if pts.is_empty() {
        return None;
    }
    let mut mx = 0.0;
    let mut my = 0.0;
    for p in pts {
        mx += p.x;
        my += p.y;
    }
    mx /= n;
    my /= n;
    let (mut suu, mut svv, mut suv, mut suuu, mut svvv, mut suvv, mut svuu) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for p in pts {
        let u = p.x - mx;
        let v = p.y - my;
        suu += u * u;
        svv += v * v;
        suv += u * v;
        suuu += u * u * u;
        svvv += v * v * v;
        suvv += u * v * v;
        svuu += v * u * u;
    }
    let det = suu * svv - suv * suv;
    if det.abs() < 1e-12 {
        return None;
    }
    let a = (suuu + suvv) / 2.0;
    let b = (svvv + svuu) / 2.0;
    let uc = (a * svv - b * suv) / det;
    let vc = (b * suu - a * suv) / det;
    let cx = mx + uc;
    let cy = my + vc;
    let r = (uc * uc + vc * vc + (suu + svv) / n).sqrt();
    let mut s = 0.0;
    for p in pts {
        let e = hypot(p.x - cx, p.y - cy) - r;
        s += e * e;
    }
    Some(Circle { cx, cy, r, rms: (s / n).sqrt() })
}

/// `fitCircle(points)` → { cx, cy, r, rms } | null.
pub fn fit_circle(points: &Value) -> Value {
    match fit_circle_pts(&pts_of(points)) {
        Some(c) => json!({ "cx": c.cx, "cy": c.cy, "r": c.r, "rms": c.rms }),
        None => Value::Null,
    }
}

/// Total turning of the stroke around the circle, radians (signed: + anticlockwise).
fn sweep_around(pts: &[Pt], c: &Circle) -> f64 {
    let mut s = 0.0;
    let mut prev = match pts.first() {
        Some(p) => (p.y - c.cy).atan2(p.x - c.cx),
        None => return 0.0,
    };
    for p in pts.iter().skip(1) {
        let a = (p.y - c.cy).atan2(p.x - c.cx);
        let mut d = a - prev;
        while d > std::f64::consts::PI {
            d -= TAU;
        }
        while d < -std::f64::consts::PI {
            d += TAU;
        }
        s += d;
        prev = a;
    }
    s
}

/// A direction (radians) squared to level / plumb when it is within `deg` of one.
fn square_angle(a: f64, deg: f64) -> f64 {
    let q = js_round(a / (std::f64::consts::PI / 2.0)) * (std::f64::consts::PI / 2.0);
    if (a - q).abs() <= deg * std::f64::consts::PI / 180.0 { q } else { a }
}

#[derive(Clone, Copy)]
struct Line {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
}

fn line_through(p: Pt, a: f64) -> Line {
    Line { x: p.x, y: p.y, dx: a.cos(), dy: a.sin() }
}

fn meet(l: &Line, m: &Line) -> Option<Pt> {
    let det = l.dx * m.dy - l.dy * m.dx;
    if det.abs() < 1e-9 {
        return None;
    }
    let t = ((m.x - l.x) * m.dy - (m.y - l.y) * m.dx) / det;
    Some(Pt { x: l.x + l.dx * t, y: l.y + l.dy * t })
}

fn project(p: &Pt, l: &Line) -> Pt {
    let t = (p.x - l.x) * l.dx + (p.y - l.y) * l.dy;
    Pt { x: l.x + l.dx * t, y: l.y + l.dy * t }
}

struct Sides {
    rect: bool,
    pts: Vec<Pt>,
}

/// Cut a stroke into straight sides and square them. `closed` joins the last side to the first.
fn sides(pts: &[Pt], eps: f64, o: &Opt, closed: bool) -> Option<Sides> {
    let idx = simplify(pts, eps);
    let mut v: Vec<Pt> = idx.iter().filter_map(|i| pts.get(*i).copied()).collect();
    if closed && v.len() > 2 {
        v.truncate(v.len() - 1);
    }
    let n = if closed { v.len() } else { v.len().saturating_sub(1) };
    if n < 1 {
        return None;
    }
    let mut lines: Vec<Line> = Vec::new();
    for i in 0..n {
        let a = v.get(i)?;
        let b = v.get((i + 1) % v.len())?;
        let ang = square_angle((b.y - a.y).atan2(b.x - a.x), o.ortho_deg);
        lines.push(line_through(Pt { x: (a.x + b.x) / 2.0, y: (a.y + b.y) / 2.0 }, ang));
    }
    // a rectangle drawn crooked keeps its tilt: right angles within rightDeg are made exact against the first side
    if closed && n == 4 {
        let a0 = match lines.first() {
            Some(l) => l.dy.atan2(l.dx),
            None => 0.0,
        };
        let right = (1..4).all(|k| {
            let l = lines.get(k).copied().unwrap_or(Line { x: 0.0, y: 0.0, dx: 1.0, dy: 0.0 });
            let d = l.dy.atan2(l.dx) - a0;
            let m = ((d % (std::f64::consts::PI / 2.0)) + std::f64::consts::PI / 2.0) % (std::f64::consts::PI / 2.0);
            m.min(std::f64::consts::PI / 2.0 - m) <= o.right_deg * std::f64::consts::PI / 180.0
        });
        if right {
            for k in 1..4 {
                let l = lines.get(k).copied().unwrap_or(Line { x: 0.0, y: 0.0, dx: 1.0, dy: 0.0 });
                let q = a0 + js_round((l.dy.atan2(l.dx) - a0) / (std::f64::consts::PI / 2.0)) * (std::f64::consts::PI / 2.0);
                if let Some(slot) = lines.get_mut(k) {
                    *slot = line_through(Pt { x: l.x, y: l.y }, q);
                }
            }
            let mut out: Vec<Pt> = Vec::new();
            for k in 0..4 {
                let a = lines.get((k + 3) % 4).copied();
                let b = lines.get(k).copied();
                let p = match (a, b) {
                    (Some(a), Some(b)) => meet(&a, &b).unwrap_or(v[k]),
                    _ => v[k],
                };
                out.push(p);
            }
            return Some(Sides { rect: true, pts: out });
        }
    }
    let mut out: Vec<Pt> = Vec::new();
    if closed {
        for i in 0..n {
            let a = lines.get((i + n - 1) % n).copied();
            let b = lines.get(i).copied();
            out.push(match (a, b) {
                (Some(a), Some(b)) => meet(&a, &b).unwrap_or(v[i]),
                _ => v[i],
            });
        }
    } else {
        out.push(project(v.first().unwrap_or(&Pt { x: 0.0, y: 0.0 }), lines.first().unwrap_or(&Line { x: 0.0, y: 0.0, dx: 1.0, dy: 0.0 })));
        for i in 1..n {
            let a = lines.get(i - 1).copied();
            let b = lines.get(i).copied();
            out.push(match (a, b) {
                (Some(a), Some(b)) => meet(&a, &b).unwrap_or(v[i]),
                _ => v[i],
            });
        }
        out.push(project(
            v.get(n).unwrap_or(&Pt { x: 0.0, y: 0.0 }),
            lines.get(n - 1).unwrap_or(&Line { x: 0.0, y: 0.0, dx: 1.0, dy: 0.0 }),
        ));
    }
    Some(Sides { rect: false, pts: out })
}

fn norm_angle(a: f64) -> f64 {
    let mut t = a % TAU;
    if t < 0.0 {
        t += TAU;
    }
    t
}

fn poly_json(closed: bool, pts: &[Pt]) -> Value {
    json!({ "type": "poly", "closed": closed, "pts": pts.iter().map(|p| json!({ "x": p.x, "y": p.y, "b": 0 })).collect::<Vec<_>>() })
}

/// What one stroke was meant to be. `pts` in drawing units.
fn clean_stroke_pts(points: &[Pt], o: &Opt) -> Option<Value> {
    if points.len() < 2 {
        return None;
    }
    let d = box_d(points);
    if !(d > 0.0) {
        return None;
    }
    let eps = o.eps.unwrap_or(0.0).max(d * o.tol_frac * 0.5);
    let pts = thin(points, d * 0.002);
    if pts.len() < 2 {
        return None;
    }
    let l = len(&pts);
    let first = *pts.first()?;
    let last = *pts.last()?;
    let gap = dist(&first, &last);
    if l < d * 0.5 || l < o.min_len.unwrap_or(0.0) {
        return None;
    }
    let closed = pts.len() > 3 && gap < l * o.close_frac;

    if !closed {
        // a straight line?
        let mut worst = 0.0f64;
        for p in &pts {
            worst = worst.max(dist_to_seg(p, &first, &last));
        }
        if worst <= eps.max(gap * 0.035) && gap > l * 0.9 {
            let ang = square_angle((last.y - first.y).atan2(last.x - first.x), o.ortho_deg);
            let sq = ang != (last.y - first.y).atan2(last.x - first.x);
            let mid = Pt { x: (first.x + last.x) / 2.0, y: (first.y + last.y) / 2.0 };
            let h = gap / 2.0;
            let (mut x1, mut y1, mut x2, mut y2) = if sq {
                (mid.x - ang.cos() * h, mid.y - ang.sin() * h, mid.x + ang.cos() * h, mid.y + ang.sin() * h)
            } else {
                (first.x, first.y, last.x, last.y)
            };
            if sq && ang.cos().abs() < 1e-9 {
                x1 = (first.x + last.x) / 2.0;
                x2 = x1;
                y1 = first.y;
                y2 = last.y;
            } else if sq && ang.sin().abs() < 1e-9 {
                y1 = (first.y + last.y) / 2.0;
                y2 = y1;
                x1 = first.x;
                x2 = last.x;
            }
            return Some(json!({
                "kind": "line",
                "entity": { "type": "line", "x1": x1, "y1": y1, "x2": x2, "y2": y2 },
                "score": 1.0 - worst / gap.max(1e-9),
            }));
        }
    }
    // a circle or part of one?
    let circ = if pts.len() >= 6 { fit_circle_pts(&pts) } else { None };
    if let Some(c) = &circ {
        if c.r > 0.0 && c.rms / c.r < 0.07 && c.r < d * 3.0 {
            let sweep = sweep_around(&pts, c);
            if closed && sweep.abs() > TAU * 0.85 {
                return Some(json!({
                    "kind": "circle",
                    "entity": { "type": "circle", "cx": c.cx, "cy": c.cy, "r": c.r },
                    "score": 1.0 - c.rms / c.r,
                }));
            }
            if !closed && sweep.abs() >= 0.45 && sweep.abs() < TAU * 0.85 {
                let a0 = (first.y - c.cy).atan2(first.x - c.cx);
                let a1 = (last.y - c.cy).atan2(last.x - c.cx);
                let ccw = sweep > 0.0;
                return Some(json!({
                    "kind": "arc",
                    "entity": {
                        "type": "arc", "cx": c.cx, "cy": c.cy, "r": c.r,
                        "a0": norm_angle(if ccw { a0 } else { a1 }),
                        "a1": norm_angle(if ccw { a1 } else { a0 }),
                    },
                    "score": 1.0 - c.rms / c.r,
                }));
            }
        }
    }
    // straight sides
    let mut stroke = pts.clone();
    if closed {
        stroke.push(first);
    }
    let s = sides(&stroke, eps, o, closed)?;
    if s.pts.len() < 2 {
        return None;
    }
    if s.rect {
        return Some(json!({ "kind": "rect", "entity": poly_json(true, &s.pts), "score": 0.9 }));
    }
    if !closed && s.pts.len() == 2 {
        let a = s.pts.first()?;
        let b = s.pts.get(1)?;
        return Some(json!({ "kind": "line", "entity": { "type": "line", "x1": a.x, "y1": a.y, "x2": b.x, "y2": b.y }, "score": 0.8 }));
    }
    Some(json!({ "kind": "poly", "entity": poly_json(closed, &s.pts), "score": 0.7 }))
}

/// `cleanStroke(points, opts)` → { kind, entity, score } | null.
pub fn clean_stroke(points: &Value, opts: &Opt) -> Value {
    clean_stroke_pts(&pts_of(points), opts).unwrap_or(Value::Null)
}

// ---- joining -----------------------------------------------------------------------------------------------

#[derive(Clone)]
enum Ent {
    Line { x1: f64, y1: f64, x2: f64, y2: f64 },
    Poly { closed: bool, pts: Vec<Pt> },
    Circle { cx: f64, cy: f64, r: f64 },
    Arc { cx: f64, cy: f64, r: f64, a0: f64, a1: f64 },
}

fn ent_of(v: &Value) -> Option<(Ent, String, f64)> {
    let kind = v.get("kind")?.as_str()?.to_string();
    let score = v.get("score")?.as_f64()?;
    let e = v.get("entity")?;
    let ent = match e.get("type")?.as_str()? {
        "line" => {
            Ent::Line { x1: e.get("x1")?.as_f64()?, y1: e.get("y1")?.as_f64()?, x2: e.get("x2")?.as_f64()?, y2: e.get("y2")?.as_f64()? }
        }
        "poly" => Ent::Poly {
            closed: e.get("closed").and_then(Value::as_bool).unwrap_or(false),
            pts: pts_of(e.get("pts").unwrap_or(&Value::Null)),
        },
        "circle" => Ent::Circle { cx: e.get("cx")?.as_f64()?, cy: e.get("cy")?.as_f64()?, r: e.get("r")?.as_f64()? },
        "arc" => Ent::Arc {
            cx: e.get("cx")?.as_f64()?,
            cy: e.get("cy")?.as_f64()?,
            r: e.get("r")?.as_f64()?,
            a0: e.get("a0")?.as_f64()?,
            a1: e.get("a1")?.as_f64()?,
        },
        _ => return None,
    };
    Some((ent, kind, score))
}

fn ent_json(e: &Ent) -> Value {
    match e {
        Ent::Line { x1, y1, x2, y2 } => json!({ "type": "line", "x1": x1, "y1": y1, "x2": x2, "y2": y2 }),
        Ent::Poly { closed, pts } => poly_json(*closed, pts),
        Ent::Circle { cx, cy, r } => json!({ "type": "circle", "cx": cx, "cy": cy, "r": r }),
        Ent::Arc { cx, cy, r, a0, a1 } => json!({ "type": "arc", "cx": cx, "cy": cy, "r": r, "a0": a0, "a1": a1 }),
    }
}

/// The free ends of an entity as (index, point).
fn ends_of(e: &Ent) -> Vec<(u8, Pt)> {
    match e {
        Ent::Line { x1, y1, x2, y2 } => vec![(0, Pt { x: *x1, y: *y1 }), (1, Pt { x: *x2, y: *y2 })],
        Ent::Poly { closed: false, pts } => {
            let mut out: Vec<(u8, Pt)> = Vec::new();
            if let Some(a) = pts.first() {
                out.push((0, *a));
            }
            if let Some(b) = pts.last() {
                out.push((1, *b));
            }
            out
        }
        _ => Vec::new(),
    }
}

fn set_end(e: &mut Ent, which: u8, p: Pt) {
    match e {
        Ent::Line { x1, y1, x2, y2 } => {
            if which == 0 {
                *x1 = p.x;
                *y1 = p.y;
            } else {
                *x2 = p.x;
                *y2 = p.y;
            }
        }
        Ent::Poly { closed: false, pts } => {
            if which == 0 {
                if let Some(a) = pts.first_mut() {
                    *a = p;
                }
            } else if let Some(b) = pts.last_mut() {
                *b = p;
            }
        }
        _ => {}
    }
}

/// Every corner of the entity (targets only).
fn corners_of(e: &Ent) -> Vec<Pt> {
    match e {
        Ent::Line { x1, y1, x2, y2 } => vec![Pt { x: *x1, y: *y1 }, Pt { x: *x2, y: *y2 }],
        Ent::Poly { pts, .. } => pts.clone(),
        Ent::Arc { cx, cy, r, a0, a1 } => {
            vec![Pt { x: cx + r * a0.cos(), y: cy + r * a0.sin() }, Pt { x: cx + r * a1.cos(), y: cy + r * a1.sin() }]
        }
        Ent::Circle { .. } => Vec::new(),
    }
}

/// Clean every stroke, then pull the loose ends together. `targets`: the drawing's own corners (the host passes the
/// corners of the newest visible, editable objects). → { adds: entities, report: [{ kind, score, joined }], tol }
pub fn clean_sketch(strokes: &Value, targets: &[Pt], opts: &Opt) -> Value {
    let list: Vec<Vec<Pt>> = strokes.as_array().map(|a| a.iter().map(pts_of).collect()).unwrap_or_default();
    let all: Vec<Pt> = list.iter().flatten().copied().collect();
    if all.is_empty() {
        return json!({ "adds": [], "report": [], "tol": 0 });
    }
    let tol = opts.tol.unwrap_or(box_d(&all) * 0.06);
    let mut made: Vec<(Ent, String, f64)> = Vec::new();
    for s in &list {
        let mut o2 = opts.clone();
        o2.eps = opts.eps;
        if let Some(v) = clean_stroke_pts(s, &o2) {
            if let Some(m) = ent_of(&v) {
                made.push(m);
            }
        }
    }
    let mut report: Vec<Value> =
        made.iter().map(|(_, kind, score)| json!({ "kind": kind, "score": js_round(score * 1000.0) / 1000.0, "joined": 0 })).collect();
    let mut joined: Vec<f64> = vec![0.0; made.len()];
    for i in 0..made.len() {
        let ends = ends_of(&made[i].0);
        for (which, end) in ends {
            let mut best: Option<Pt> = None;
            let mut bd = tol;
            for j in 0..made.len() {
                if j == i {
                    continue;
                }
                for c in corners_of(&made[j].0) {
                    let d = dist(&end, &c);
                    if d <= bd {
                        bd = d;
                        best = Some(c);
                    }
                }
            }
            for c in targets {
                let d = dist(&end, c);
                if d < bd {
                    bd = d;
                    best = Some(*c);
                }
            }
            if let Some(b) = best {
                set_end(&mut made[i].0, which, b);
                if let Some(j) = joined.get_mut(i) {
                    *j += 1.0;
                }
            }
        }
    }
    for (i, r) in report.iter_mut().enumerate() {
        if let Some(o) = r.as_object_mut() {
            o.insert("joined".into(), Value::from(joined.get(i).copied().unwrap_or(0.0)));
        }
    }
    let adds: Vec<Value> = made.iter().map(|(e, _, _)| ent_json(e)).collect();
    json!({ "adds": adds, "report": report, "tol": tol })
}
