//! plate.js — plates defined by their outline (FX.852). No DOM. Millimeters.
//!
//! A shaped plate is a plate member with `outline: { pts: [[x, y] | [x, y, b]], inner?: [loop, …] }`: x runs along the
//! member from its start (0 … L), y is across it from the center line, and `b` is the bulge of the edge from that point
//! to the next one, as in DXF (tan(included angle / 4), positive counter-clockwise). The outer loop runs
//! counter-clockwise and so do the stored inner loops.

use crate::js::{acos, atan2, cos, hypot, max, min, round, sign, sin, string_of, to_number};
use serde_json::{Map, Value, json};
use std::f64::consts::PI;

pub const MAX_POINTS: usize = 2000;
pub const MAX_INNER: usize = 100;
const EPS: f64 = 1e-6;

type Pt = [f64; 3]; // x, y, bulge (0 when straight)
type V2 = [f64; 2];

fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0 + 0.0
}
fn r9(v: f64) -> f64 {
    round(v * 1e9) / 1e9 + 0.0
}
fn pt(v: &Value) -> Option<Pt> {
    let a = v.as_array()?;
    let x = to_number(a.first()?);
    let y = to_number(a.get(1)?);
    let b = match a.get(2) {
        None | Some(Value::Null) => 0.0,
        Some(v) => to_number(v),
    };
    if ![x, y, b].iter().all(|v| v.is_finite()) {
        return None;
    }
    Some([x, y, b])
}
fn pj(p: Pt) -> Value {
    if p[2] == 0.0 { json!([p[0], p[1]]) } else { json!([p[0], p[1], p[2]]) }
}
fn loop_pts(loop_v: &Value) -> Vec<Pt> {
    loop_v.as_array().into_iter().flatten().filter_map(pt).collect()
}
fn loop_json(pts: &[Pt]) -> Value {
    Value::Array(pts.iter().map(|p| pj(*p)).collect())
}
fn each<F: FnMut(Pt, Pt, f64)>(pts: &[Pt], mut f: F) {
    let n = pts.len();
    if n == 0 {
        return;
    }
    for i in 0..n {
        let a = pts.get(i).copied().unwrap_or([0.0; 3]);
        let b = pts.get((i + 1) % n).copied().unwrap_or([0.0; 3]);
        f(a, b, if a[2] != 0.0 { a[2] } else { 0.0 });
    }
}

/// An arc of an edge a → b with bulge k.
#[derive(Clone, Copy, Debug)]
pub struct Arc {
    pub c: V2,
    pub r: f64,
    pub a0: f64,
    pub sweep: f64,
}
/// `arcOf(a, b, k)`.
pub fn arc_of(a: [f64; 2], b: [f64; 2], k: f64) -> Option<Arc> {
    if k == 0.0 {
        return None;
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let chord = hypot(dx, dy);
    if chord < EPS {
        return None;
    }
    let sweep = 4.0 * libm::atan(k);
    let r = chord / (2.0 * libm::sin(sweep / 2.0).abs());
    let h = (chord / 2.0) * (1.0 - k * k) / (2.0 * k);
    let c = [(a[0] + b[0]) / 2.0 - dy / chord * h, (a[1] + b[1]) / 2.0 + dx / chord * h];
    Some(Arc { c, r, a0: atan2(a[1] - c[1], a[0] - c[0]), sweep })
}
/// `bulgeFromRadius(a, b, R)`: None where the circle is too small to reach; Some(0) for a zero radius.
pub fn bulge_from_radius(a: V2, b: V2, radius: f64) -> Option<f64> {
    let chord = hypot(b[0] - a[0], b[1] - a[1]);
    let r = radius.abs();
    if !(r > 0.0) || chord < EPS {
        return Some(0.0);
    }
    if r < chord / 2.0 - 1e-3 {
        return None;
    }
    let half = libm::asin(f64::min(1.0, chord / (2.0 * r)));
    Some(sign(radius) * libm::tan(half / 2.0))
}
/// `radiusOf(a, b, k)`.
pub fn radius_of(a: V2, b: V2, k: f64) -> f64 {
    match arc_of(a, b, k) {
        Some(g) => sign(k) * g.r,
        None => 0.0,
    }
}
/// `bulgeThrough(a, m, b)`.
pub fn bulge_through(a: V2, m: V2, b: V2) -> f64 {
    let (ax, ay) = (a[0] - m[0], a[1] - m[1]);
    let (bx, by) = (b[0] - m[0], b[1] - m[1]);
    let cross_z = (b[0] - a[0]) * (m[1] - a[1]) - (b[1] - a[1]) * (m[0] - a[0]);
    if cross_z.abs() < EPS {
        return 0.0;
    }
    let ang = acos(((ax * bx + ay * by) / (hypot(ax, ay) * hypot(bx, by))).clamp(-1.0, 1.0));
    let s = if cross_z < 0.0 { 1.0 } else { -1.0 };
    s * libm::tan((PI - ang) / 2.0)
}
/// `loopArea(loop)`: signed area (counter-clockwise positive), arcs exact.
pub fn loop_area(pts: &[Pt]) -> f64 {
    let mut s = 0.0;
    each(pts, |a, b, k| {
        s += (a[0] * b[1] - b[0] * a[1]) / 2.0;
        if let Some(g) = arc_of([a[0], a[1]], [b[0], b[1]], k) {
            s += sign(g.sweep) * g.r * g.r * (g.sweep.abs() - libm::sin(g.sweep.abs())) / 2.0;
        }
    });
    s
}
/// `loopLength(loop)`.
pub fn loop_length(pts: &[Pt]) -> f64 {
    let mut s = 0.0;
    each(pts, |a, b, k| {
        s += match arc_of([a[0], a[1]], [b[0], b[1]], k) {
            Some(g) => g.r * g.sweep.abs(),
            None => hypot(b[0] - a[0], b[1] - a[1]),
        };
    });
    s
}
/// `outlineArea(o)`: outer loop less the cutouts (round holes are not taken off).
pub fn outline_area(o: &Value) -> f64 {
    let outer = loop_area(&loop_pts(o.get("pts").unwrap_or(&Value::Null)));
    let inner: f64 = o.get("inner").and_then(Value::as_array).into_iter().flatten().map(|l| loop_area(&loop_pts(l)).abs()).sum();
    outer.abs() - inner
}
/// `outlinePerimeter(o)`.
pub fn outline_perimeter(o: &Value) -> f64 {
    let outer = loop_length(&loop_pts(o.get("pts").unwrap_or(&Value::Null)));
    let inner: f64 = o.get("inner").and_then(Value::as_array).into_iter().flatten().map(|l| loop_length(&loop_pts(l))).sum();
    outer + inner
}
fn covers(g: &Arc, t: f64) -> bool {
    let d = ((t - g.a0) * sign(g.sweep)) % (2.0 * PI);
    let d = if d < 0.0 { d + 2.0 * PI } else { d };
    d <= g.sweep.abs() + 1e-12
}
/// Exact bounding box of a loop: `{x0,y0,x1,y1}`.
pub fn loop_box(pts: &[Pt]) -> [f64; 4] {
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    let mut take = |x: f64, y: f64| {
        x0 = f64::min(x0, x);
        y0 = f64::min(y0, y);
        x1 = f64::max(x1, x);
        y1 = f64::max(y1, y);
    };
    each(pts, |a, b, k| {
        take(a[0], a[1]);
        if let Some(g) = arc_of([a[0], a[1]], [b[0], b[1]], k) {
            for t in [0.0, PI / 2.0, PI, -PI / 2.0] {
                if covers(&g, t) {
                    take(g.c[0] + g.r * cos(t), g.c[1] + g.r * sin(t));
                }
            }
        }
    });
    [x0, y0, x1, y1]
}
/// The loop as a polygon; arcs in steps of at most `maxDeg` degrees.
pub fn tessellate(pts: &[Pt], max_deg: f64) -> Vec<V2> {
    let mut out = Vec::new();
    each(pts, |a, b, k| {
        out.push([a[0], a[1]]);
        if let Some(g) = arc_of([a[0], a[1]], [b[0], b[1]], k) {
            let n_f = max(1.0, (g.sweep.abs() / (max_deg * PI / 180.0) - 1e-9).ceil());
            let n = usize::try_from(cc_civil::js::i64_of(n_f).unwrap_or(1)).unwrap_or(1).max(1);
            for i in 1..n {
                let t = g.a0 + g.sweep * (i as f64) / (n as f64);
                out.push([g.c[0] + g.r * cos(t), g.c[1] + g.r * sin(t)]);
            }
        }
    });
    out
}
/// `reverseLoop(loop)`.
pub fn reverse_loop(pts: &[Pt]) -> Vec<Pt> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n);
    for j in 0..n {
        let p = pts.get((n - j) % n).copied().unwrap_or([0.0; 3]);
        let k = pts.get((n + n - j - 1) % n).map_or(0.0, |x| x[2]);
        out.push(if k != 0.0 { [p[0], p[1], -k] } else { [p[0], p[1], 0.0] });
    }
    out
}
/// `inPolygon(p, poly)`.
pub fn in_polygon(p: V2, poly: &[V2]) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let j = (i + n - 1) % n;
        let Some(pi) = poly.get(i) else { continue };
        let Some(pj) = poly.get(j) else { continue };
        if (pi[1] > p[1]) != (pj[1] > p[1]) && p[0] < ((pj[0] - pi[0]) * (p[1] - pi[1])) / (pj[1] - pi[1]) + pi[0] {
            c = !c;
        }
    }
    c
}
fn orient(a: Pt, b: Pt, c: Pt) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn segments_cross(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let (o1, o2, o3, o4) = (orient(a, b, c), orient(a, b, d), orient(c, d, a), orient(c, d, b));
    ((o1 > EPS && o2 < -EPS) || (o1 < -EPS && o2 > EPS)) && ((o3 > EPS && o4 < -EPS) || (o3 < -EPS && o4 > EPS))
}
fn crossing(polys: &[Vec<V2>]) -> bool {
    struct S {
        a: Pt,
        b: Pt,
        x0: f64,
        x1: f64,
        k: usize,
        i: usize,
        n: usize,
    }
    let mut segs: Vec<S> = Vec::new();
    for (k, p) in polys.iter().enumerate() {
        let n = p.len();
        for i in 0..n {
            let Some(a2) = p.get(i) else { continue };
            let Some(b2) = p.get((i + 1) % n) else { continue };
            let a = [a2[0], a2[1], 0.0];
            let b = [b2[0], b2[1], 0.0];
            segs.push(S { a, b, x0: min(a[0], b[0]), x1: max(a[0], b[0]), k, i, n });
        }
    }
    segs.sort_by(|s, t| s.x0.total_cmp(&t.x0));
    for i in 0..segs.len() {
        let Some(s) = segs.get(i) else { continue };
        for j in i + 1..segs.len() {
            let Some(t) = segs.get(j) else { continue };
            if t.x0 > s.x1 + EPS {
                break;
            }
            if s.k == t.k && (s.i.abs_diff(t.i) == 1 || s.i.abs_diff(t.i) == s.n.saturating_sub(1)) {
                continue;
            }
            if segments_cross(s.a, s.b, t.a, t.b) {
                return true;
            }
        }
    }
    false
}
fn tidy_loop(pts: Vec<Pt>, straight_too: bool) -> Vec<Pt> {
    let mut pts = pts;
    let mut again = true;
    while again && pts.len() > 2 {
        again = false;
        let n = pts.len();
        for i in 0..n {
            let Some(prev) = pts.get((i + n - 1) % n).copied() else { continue };
            let Some(p) = pts.get(i).copied() else { continue };
            let Some(next) = pts.get((i + 1) % n).copied() else { continue };
            let same = hypot(next[0] - p[0], next[1] - p[1]) < 0.002;
            let len = hypot(next[0] - prev[0], next[1] - prev[1]);
            let straight = straight_too
                && p[2] == 0.0
                && prev[2] == 0.0
                && len > EPS
                && orient(prev, next, p).abs() / len < 0.002
                && (p[0] - prev[0]) * (next[0] - p[0]) + (p[1] - prev[1]) * (next[1] - p[1]) > 0.0;
            if same || straight {
                pts.remove(i);
                again = true;
                break;
            }
        }
    }
    pts
}
/// `cleanLoop(raw)` → `{ loop }` or `{ error }`.
pub fn clean_loop(raw: &Value) -> Value {
    let Some(arr) = raw.as_array() else {
        return json!({ "error": "points" });
    };
    if arr.len() > MAX_POINTS + 1 {
        return json!({ "error": "points" });
    }
    let mut pts: Vec<Pt> = Vec::new();
    for p in arr {
        let Some(a) = p.as_array() else {
            return json!({ "error": "points" });
        };
        let x = a.first().map(to_number).unwrap_or(0.0);
        let y = a.get(1).map(to_number).unwrap_or(0.0);
        let k = match a.get(2) {
            None | Some(Value::Null) => 0.0,
            Some(v) => to_number(v),
        };
        if ![x, y, k].iter().all(|v| v.is_finite()) || x.abs() > 1e5 || y.abs() > 1e5 || k.abs() > 1.000001 {
            return json!({ "error": if k.abs() > 1.0 { "arc" } else { "points" } });
        }
        pts.push(if k.abs() > 1e-7 { [r3(x), r3(y), r9(k)] } else { [r3(x), r3(y), 0.0] });
    }
    if pts.len() > 2
        && let (Some(first), Some(last)) = (pts.first(), pts.last())
        && hypot(first[0] - last[0], first[1] - last[1]) < 0.002
    {
        pts.pop();
    }
    let mut pts = tidy_loop(pts, false);
    let has_bulge = pts.iter().any(|p| p[2] != 0.0);
    if pts.len() < 3 && !(pts.len() == 2 && has_bulge) {
        return json!({ "error": "few" });
    }
    let a = loop_area(&pts);
    if a.abs() < 1.0 {
        return json!({ "error": "area" });
    }
    if a < 0.0 {
        pts = reverse_loop(&pts);
    }
    json!({ "loop": loop_json(&pts) })
}
/// `cleanOutline(raw)` → `{ outline }` or `{ error }`.
pub fn clean_outline(raw: &Value) -> Value {
    if !raw.is_object() {
        return json!({ "error": "points" });
    }
    let outer = clean_loop(raw.get("pts").unwrap_or(&Value::Null));
    if let Some(e) = outer.get("error") {
        return json!({ "error": e });
    }
    let outer_pts = outer.get("loop").cloned().unwrap_or(json!([]));
    let mut inner: Vec<Value> = Vec::new();
    if let Some(a) = raw.get("inner").and_then(Value::as_array) {
        for l in a.iter().take(MAX_INNER + 1) {
            let c = clean_loop(l);
            if c.get("error").is_some() {
                return json!({ "error": "inner" });
            }
            inner.push(c.get("loop").cloned().unwrap_or(json!([])));
        }
    }
    let outer_len = outer_pts.as_array().map_or(0, Vec::len);
    let total = inner.iter().map(|l| l.as_array().map_or(0, Vec::len)).sum::<usize>() + outer_len;
    if inner.len() > MAX_INNER || total > MAX_POINTS {
        return json!({ "error": "points" });
    }
    let mut polys: Vec<Vec<V2>> = Vec::new();
    polys.push(tessellate(&loop_pts(&outer_pts), 7.5));
    for l in &inner {
        polys.push(tessellate(&loop_pts(l), 7.5));
    }
    if crossing(&polys) {
        return json!({ "error": "crossing" });
    }
    let outer_poly = polys.first().cloned().unwrap_or_default();
    for p in polys.iter().skip(1) {
        if p.iter().any(|q| !in_polygon(*q, &outer_poly)) {
            return json!({ "error": "inner" });
        }
    }
    if inner.is_empty() { json!({ "outline": { "pts": outer_pts } }) } else { json!({ "outline": { "pts": outer_pts, "inner": inner } }) }
}
fn shift_loop(pts: &[Pt], dx: f64, dy: f64) -> Vec<Pt> {
    pts.iter().map(|p| if p[2] != 0.0 { [r3(p[0] - dx), r3(p[1] - dy), p[2]] } else { [r3(p[0] - dx), r3(p[1] - dy), 0.0] }).collect()
}
fn outline_loops(o: &Value) -> (Vec<Pt>, Vec<Vec<Pt>>) {
    let outer = loop_pts(o.get("pts").unwrap_or(&Value::Null));
    let inner = o.get("inner").and_then(Value::as_array).into_iter().flatten().map(loop_pts).collect();
    (outer, inner)
}
fn outline_from_loops(outer: &[Pt], inner: &[Vec<Pt>]) -> Value {
    if inner.is_empty() {
        json!({ "pts": loop_json(outer) })
    } else {
        json!({ "pts": loop_json(outer), "inner": inner.iter().map(|l| loop_json(l)).collect::<Vec<_>>() })
    }
}
/// `fitOutline(o)` → `{ outline, dx, dy, L, w }`.
pub fn fit_outline(o: &Value) -> Value {
    let (outer, inner) = outline_loops(o);
    let b = loop_box(&outer);
    let dx = r3(b[0]);
    let dy = r3((b[1] + b[3]) / 2.0);
    let still = dx.abs() < 0.002 && dy.abs() < 0.002;
    let outline = if still {
        o.clone()
    } else {
        let oo = shift_loop(&outer, dx, dy);
        let ii: Vec<Vec<Pt>> = inner.iter().map(|l| shift_loop(l, dx, dy)).collect();
        outline_from_loops(&oo, &ii)
    };
    json!({
        "outline": outline,
        "dx": if still { 0.0 } else { dx },
        "dy": if still { 0.0 } else { dy },
        "L": r3(b[2] - b[0]),
        "w": round((b[3] - b[1]) * 100.0) / 100.0
    })
}
/// `rectOutline(L, w)`.
pub fn rect_outline(l: f64, w: f64) -> Value {
    json!({ "pts": [[0.0, r3(-w / 2.0)], [r3(l), r3(-w / 2.0)], [r3(l), r3(w / 2.0)], [0.0, r3(w / 2.0)]] })
}
/// `isRectangle(o, L, w)`.
pub fn is_rectangle(o: &Value, l: f64, w: f64) -> bool {
    if o.get("inner").is_some() {
        return false;
    }
    let pts = loop_pts(o.get("pts").unwrap_or(&Value::Null));
    if pts.len() != 4 || pts.iter().any(|p| p[2] != 0.0) {
        return false;
    }
    pts.iter().all(|p| (p[0].abs() < 0.01 || (p[0] - l).abs() < 0.01) && (p[1].abs() - w / 2.0).abs() < 0.01)
}
fn hull_of(pts: &[V2]) -> Vec<V2> {
    let mut p: Vec<V2> = pts.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then_with(|| a[1].total_cmp(&b[1])));
    if p.len() < 3 {
        return p;
    }
    let half = |list: &[V2]| -> Vec<V2> {
        let mut h: Vec<V2> = Vec::new();
        for q in list {
            let q3 = [q[0], q[1], 0.0];
            while h.len() >= 2 {
                let a = h.get(h.len().saturating_sub(2)).copied().unwrap_or([0.0; 2]);
                let b = h.last().copied().unwrap_or([0.0; 2]);
                if orient([a[0], a[1], 0.0], [b[0], b[1], 0.0], q3) <= 0.0 {
                    h.pop();
                } else {
                    break;
                }
            }
            h.push(*q);
        }
        h.pop();
        h
    };
    let mut lo = half(&p);
    p.reverse();
    lo.extend(half(&p));
    lo
}
/// `lengthAxis(loop)`: the direction of the longer side of the smallest rectangle around the loop.
pub fn length_axis(pts: &[Pt]) -> f64 {
    let poly = tessellate(pts, 2.0);
    let h = hull_of(&poly);
    let mut turns: Vec<f64> = Vec::new();
    let n = h.len();
    for i in 0..n {
        if let (Some(a), Some(b)) = (h.get(i), h.get((i + 1) % n))
            && hypot(b[0] - a[0], b[1] - a[1]) > 1e-6
        {
            turns.push(atan2(b[1] - a[1], b[0] - a[0]));
        }
    }
    turns.push(0.0);
    let mut best: Option<(f64, f64, f64)> = None;
    for t in turns {
        let c = cos(t);
        let s = sin(t);
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in &h {
            let x = p[0] * c + p[1] * s;
            let y = -p[0] * s + p[1] * c;
            x0 = min(x0, x);
            x1 = max(x1, x);
            y0 = min(y0, y);
            y1 = max(y1, y);
        }
        let w = x1 - x0;
        let ht = y1 - y0;
        let area = w * ht;
        let axis = if w >= ht - 1e-6 { t } else { t + PI / 2.0 };
        let mut along = 0.0;
        each(pts, |a, b, k| {
            if k == 0.0 {
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let len = hypot(dx, dy);
                if len > 0.0 && (dx * sin(axis) - dy * cos(axis)).abs() / len < 1e-5 {
                    along += len;
                }
            }
        });
        match best {
            None => best = Some((area, along, axis)),
            Some((ba, _bal, _)) if area < ba * (1.0 - 1e-6) => best = Some((area, along, axis)),
            Some((ba, bal, _)) if area < ba * (1.0 + 1e-6) && along > bal + 1e-3 => best = Some((area, along, axis)),
            _ => {}
        }
    }
    best.map_or(0.0, |b| b.2)
}
/// `outlineOf(part)`: the plate's own outline or the rectangle of its length and width.
pub fn outline_of(part: &Value) -> Value {
    if let Some(o) = part.get("outline").filter(|v| v.is_object()) {
        return o.clone();
    }
    let l = part.get("length").and_then(Value::as_f64).unwrap_or(0.0);
    let w = part.pointer("/profile/b").and_then(Value::as_f64).unwrap_or(0.0);
    rect_outline(l, w)
}
/// `centroid(o)`: centroid of the face in plate coordinates (cutouts taken off).
pub fn centroid(o: &Value) -> V2 {
    let mut a_tot = 0.0;
    let mut x_tot = 0.0;
    let mut y_tot = 0.0;
    let outer = loop_pts(o.get("pts").unwrap_or(&Value::Null));
    let mut loops: Vec<Vec<Pt>> = vec![outer];
    if let Some(inner) = o.get("inner").and_then(Value::as_array) {
        for l in inner {
            loops.push(loop_pts(l));
        }
    }
    for (k, lp) in loops.iter().enumerate() {
        let p = tessellate(lp, 2.0);
        let n = p.len();
        let mut a = 0.0;
        let mut cx = 0.0;
        let mut cy = 0.0;
        for i in 0..n {
            let Some(q0) = p.get(i) else { continue };
            let Some(q) = p.get((i + 1) % n) else { continue };
            let cr = q0[0] * q[1] - q[0] * q0[1];
            a += cr / 2.0;
            cx += (q0[0] + q[0]) * cr / 6.0;
            cy += (q0[1] + q[1]) * cr / 6.0;
        }
        let sg = if k > 0 { -1.0 } else { 1.0 } * sign(if a != 0.0 { a } else { 1.0 });
        a_tot += sg * a;
        x_tot += sg * cx;
        y_tot += sg * cy;
    }
    if a_tot != 0.0 { [x_tot / a_tot, y_tot / a_tot] } else { [0.0, 0.0] }
}
/// `mirrorOutline(o)`: the outline turned over across its center line (y → −y).
pub fn mirror_outline(o: &Value) -> Value {
    let m = |lp: &[Pt]| -> Vec<Pt> {
        let v: Vec<Pt> = lp.iter().map(|p| if p[2] != 0.0 { [p[0], r3(-p[1]), -p[2]] } else { [p[0], r3(-p[1]), 0.0] }).collect();
        reverse_loop(&v)
    };
    let (outer, inner) = outline_loops(o);
    outline_from_loops(&m(&outer), &inner.iter().map(|l| m(l)).collect::<Vec<_>>())
}
/// `canonicalPlate(outline, holes, tol)` → `{ sig }` (the maps are not JSON; the signature is what marks compare).
pub fn canonical_plate(outline: &Value, holes: &Value, tol: f64) -> Value {
    let tidy = |lp: &[Pt]| tidy_loop(lp.to_vec(), true);
    let (outer0, inner0) = outline_loops(outline);
    let outer0 = tidy(&outer0);
    let inner0: Vec<Vec<Pt>> = inner0.iter().map(|l| tidy(l)).collect();
    let holes_v: Vec<Value> = holes.as_array().cloned().unwrap_or_default();
    let q = |v: f64, g: f64| -> i64 { cc_civil::js::i64_of(round(v / g)).unwrap_or(0) };
    let mut longest = 0.0;
    each(&outer0, |a, b, _| {
        longest = f64::max(longest, hypot(b[0] - a[0], b[1] - a[1]));
    });
    let mut sig: Option<String> = None;
    for flip in [false, true] {
        let mir = |p: Pt| -> Pt { if flip { [p[0], -p[1], -p[2]] } else { p } };
        let lp = |l: &[Pt]| -> Vec<Pt> {
            let m: Vec<Pt> = l.iter().map(|p| mir(*p)).collect();
            if flip { reverse_loop(&m) } else { m }
        };
        let outer = lp(&outer0);
        let inner: Vec<Vec<Pt>> = inner0.iter().map(|l| lp(l)).collect();
        let n = outer.len();
        for i in 0..n {
            let Some(a) = outer.get(i).copied() else { continue };
            let Some(b) = outer.get((i + 1) % n).copied() else { continue };
            let len = hypot(b[0] - a[0], b[1] - a[1]);
            if len < longest - tol {
                continue;
            }
            let (c, s) = ((b[0] - a[0]) / len, (b[1] - a[1]) / len);
            let at = |x: f64, y: f64| -> V2 { [(x - a[0]) * c + (y - a[1]) * s, -(x - a[0]) * s + (y - a[1]) * c] };
            let pto = |p: Pt| -> String {
                let r = at(p[0], p[1]);
                format!("{},{},{}", q(r[0], tol), q(r[1], tol), q(p[2], 0.001))
            };
            let mut ins_list: Vec<String> = Vec::new();
            for l in &inner {
                let rows: Vec<String> = l.iter().map(|p| pto(*p)).collect();
                let mut m: Option<String> = None;
                for k in 0..rows.len() {
                    let t = (0..rows.len()).filter_map(|j| rows.get((k + j) % rows.len()).cloned()).collect::<Vec<_>>().join(";");
                    if m.as_ref().is_none_or(|old| t < *old) {
                        m = Some(t);
                    }
                }
                ins_list.push(m.unwrap_or_default());
            }
            ins_list.sort();
            let mut hs: Vec<String> = holes_v
                .iter()
                .map(|h| {
                    let x = to_number(h.get("x").unwrap_or(&Value::Null));
                    let y = to_number(h.get("y").unwrap_or(&Value::Null));
                    let d = to_number(h.get("d").unwrap_or(&Value::Null));
                    let m = mir([x, y, 0.0]);
                    let r = at(m[0], m[1]);
                    format!("{},{},{}", q(r[0], tol), q(r[1], tol), q(d, 0.1))
                })
                .collect();
            hs.sort();
            let text = format!(
                "{}#{}#{}",
                (0..n).filter_map(|k| outer.get((i + k) % n).map(|p| pto(*p))).collect::<Vec<_>>().join(";"),
                ins_list.join("|"),
                hs.join(";")
            );
            if sig.as_ref().is_none_or(|old| text < *old) {
                sig = Some(text);
            }
        }
    }
    json!({ "sig": sig.unwrap_or_default() })
}
/// A direction made to point the "positive" way (kept for `plateFromWorld` ports).
pub fn positive_dir(d: [f64; 3]) -> [f64; 3] {
    for i in [2usize, 0, 1] {
        if d.get(i).copied().unwrap_or(0.0) > 1e-6 {
            return d;
        }
        if d.get(i).copied().unwrap_or(0.0) < -1e-6 {
            return [-d[0], -d[1], -d[2]];
        }
    }
    d
}
/// The name of a profile's width and thickness from a part JSON (a small convenience).
pub fn part_profile_b(part: &Value) -> f64 {
    part.pointer("/profile/b").and_then(Value::as_f64).unwrap_or(0.0)
}
/// A part's material as text (for cut file names).
pub fn part_material(part: &Value) -> String {
    string_of(part.get("material"))
}
/// Build the JSON object `{ pts, inner }` from a loop list (used by tests and hosts).
pub fn outline_json(outer: &Value, inner: &Value) -> Value {
    let mut m = Map::new();
    m.insert("pts".into(), outer.clone());
    if inner.as_array().is_some_and(|a| !a.is_empty()) {
        m.insert("inner".into(), inner.clone());
    }
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn near(a: f64, b: f64, e: f64) -> bool {
        (a - b).abs() <= e
    }
    #[test]
    fn geometry_cleaning_and_canonical_plate() {
        let trap = json!({ "pts": [[0, -100], [1000, -100], [1000, 100], [0, 100]] });
        let tpts = loop_pts(trap.get("pts").unwrap_or(&Value::Null));
        assert!(near(loop_area(&tpts).abs(), 200000.0, 1e-6));
        let k = bulge_from_radius([0.0, 0.0], [100.0, 0.0], 80.0).unwrap_or(0.0);
        assert!(near(radius_of([0.0, 0.0], [100.0, 0.0], k), 80.0, 1e-9));
        assert!(bulge_from_radius([0.0, 0.0], [100.0, 0.0], 40.0).is_none());
        let g = arc_of([0.0, 0.0], [100.0, 0.0], k).expect("arc");
        assert!(g.c[1] > 0.0 && g.sweep > 0.0);
        assert!(near(bulge_through([0.0, 0.0], [50.0, -50.0], [100.0, 0.0]), 1.0, 1e-9));
        assert!(near(bulge_through([0.0, 0.0], [50.0, 50.0], [100.0, 0.0]), -1.0, 1e-9));
        assert!(clean_outline(&json!({ "pts": [[0, 0], [100, 100], [100, 0], [0, 100]] })).get("error").is_some());
        // a cutout outside the plate is refused
        let out = clean_outline(
            &json!({ "pts": [[0, -100], [1000, -100], [1000, 100], [0, 100]], "inner": [[[2000, 0], [2100, 0], [2100, 50]]] }),
        );
        assert_eq!(out["error"], json!("inner"));
        let cw = clean_outline(&json!({ "pts": [[0, 100], [1000, 100], [1000, -100], [0, -100]] }));
        let cwpts = loop_pts(cw.get("outline").and_then(|o| o.get("pts")).unwrap_or(&Value::Null));
        assert!(loop_area(&cwpts) > 0.0);
        let base = canonical_plate(&trap, &json!([]), 1.0)["sig"].clone();
        let move_it = |deg: f64, mirror: bool, shift: usize| -> Value {
            let a = deg * PI / 180.0;
            let (c, s) = (cos(a), sin(a));
            let p = trap.get("pts").and_then(Value::as_array).cloned().unwrap_or_default();
            let mut f: Vec<Value> = Vec::new();
            for q in p {
                let ar = q.as_array().cloned().unwrap_or_default();
                let x = ar.first().and_then(Value::as_f64).unwrap_or(0.0);
                let y = ar.get(1).and_then(Value::as_f64).unwrap_or(0.0);
                let yy = if mirror { -y } else { y };
                f.push(json!([x * c - yy * s + 37.0, x * s + yy * c - 12.0]));
            }
            let mut rotated = Vec::new();
            for k in 0..f.len() {
                rotated.push(f.get((k + shift) % f.len()).cloned().unwrap_or(Value::Null));
            }
            clean_outline(&json!({ "pts": rotated })).get("outline").cloned().unwrap_or(Value::Null)
        };
        for (deg, mirror, shift) in [(0.0, false, 1usize), (90.0, false, 2), (180.0, true, 3), (33.3, false, 0), (200.0, true, 1)] {
            let m = move_it(deg, mirror, shift);
            assert_eq!(canonical_plate(&m, &json!([]), 1.0)["sig"], base, "deg {deg} mirror {mirror} shift {shift}");
        }
        let other = clean_outline(&json!({ "pts": [[0, -100], [1000, -100], [1000, 100], [0, 10]] }))
            .get("outline")
            .cloned()
            .unwrap_or(Value::Null);
        assert_ne!(canonical_plate(&other, &json!([]), 1.0)["sig"], base);
        let fitted = fit_outline(&json!({ "pts": [[100, 20], [1100, 20], [1100, 220], [100, 220]] }));
        assert_eq!(fitted["L"].as_f64(), Some(1000.0));
        assert_eq!(fitted["w"].as_f64(), Some(200.0));
        assert_eq!(fitted["dx"].as_f64(), Some(100.0));
        let rect = rect_outline(1000.0, 200.0);
        assert!(is_rectangle(&rect, 1000.0, 200.0));
        let l = length_axis(&loop_pts(trap.get("pts").unwrap_or(&Value::Null)));
        assert!(l.is_finite());
        let area =
            outline_area(&json!({ "pts": [[0, 0], [100, 0], [100, 100], [0, 100]], "inner": [[[10, 10], [20, 10], [20, 20], [10, 20]]] }));
        assert!(near(area, 9900.0, 1e-6));
        let per = outline_perimeter(&json!({ "pts": [[0, 0], [100, 0], [100, 100], [0, 100]] }));
        assert!(near(per, 400.0, 1e-6));
        let mv = mirror_outline(&rect);
        assert!(outline_area(&mv).abs() > 0.0);
        let c = centroid(&json!({ "pts": [[0, 0], [100, 0], [100, 100], [0, 100]] }));
        assert!(near(c[0], 50.0, 1e-6) && near(c[1], 50.0, 1e-6));
        let _ = positive_dir([0.0, 0.0, 0.0]);
        let _ = outline_json(&rect.get("pts").cloned().unwrap_or(Value::Null), &json!([]));
    }
    #[test]
    fn cutting_files() {
        let part = json!({
            "type": "plate", "length": 1000, "profile": { "b": 200, "t": 12, "kind": "PL" }, "material": "S355",
            "outline": { "pts": [[0, -100], [1000, -100], [1000, 100], [0, 100]] },
            "holes": [{ "x": 500, "y": -20, "d": 22 }]
        });
        let dxf = super::super::cutfile::plate_dxf(&part);
        assert!(dxf.starts_with("  0\r\nSECTION\r\n  2\r\nHEADER\r\n"));
        assert!(dxf.contains("OUTLINE") && dxf.contains("CIRCLES") == false && dxf.contains("CIRCLE"));
        assert!(dxf.ends_with("  0\r\nEOF\r\n"));
        let built = json!({ "byId": { "p1": part } });
        let marks = json!({ "parts": [{ "mark": "p1", "count": 2, "ids": ["p1"] }] });
        let files = super::super::cutfile::cut_files(&built, &marks);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0]["name"], json!("p1 t12 S355 x2.dxf"));
    }
}

fn tidy_outline(o: &Value) -> Value {
    let (outer, inner) = outline_loops(o);
    let tidy = |l: &[Pt]| tidy_loop(l.to_vec(), true);
    let oo = tidy(&outer);
    let ii: Vec<Vec<Pt>> = inner.iter().map(|l| tidy(l)).collect();
    outline_from_loops(&oo, &ii)
}
fn from_lower_left(o: &Value) -> Value {
    let (outer, inner) = outline_loops(o);
    let mut at = 0usize;
    for (i, p) in outer.iter().enumerate() {
        if let Some(q) = outer.get(at)
            && (p[0] < q[0] - 0.01 || (p[0] < q[0] + 0.01 && p[1] < q[1]))
        {
            at = i;
        }
    }
    let mut pts: Vec<Pt> = outer.iter().skip(at).copied().collect();
    pts.extend(outer.iter().take(at).copied());
    outline_from_loops(&pts, &inner)
}
/// The rotation (deg) that turns the frame of start → end so its v lies along `want`.
pub fn rotation_for(start: [f64; 3], end: [f64; 3], want: [f64; 3]) -> f64 {
    let f0 = crate::geom::frame(start, end, 0.0);
    let d = atan2(-crate::geom::dot(want, f0.u), crate::geom::dot(want, f0.v)) * 180.0 / PI;
    round((((d % 360.0) + 360.0) % 360.0) * 1e6) / 1e6 % 360.0
}
fn frame_of_json(part: &Value) -> Option<crate::geom::Frame> {
    let f = part.get("frame")?;
    let v3 = |k: &str| -> Option<[f64; 3]> {
        let a = f.get(k)?.as_array()?;
        Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?, a.get(2)?.as_f64()?])
    };
    Some(crate::geom::Frame {
        o: v3("o")?,
        x: v3("x")?,
        u: v3("u")?,
        v: v3("v")?,
        len: f.get("len").and_then(Value::as_f64).unwrap_or(0.0),
    })
}
/// World points of a built plate's loops at height v from its middle plane: [outer, …inner].
pub fn world_loops(part: &Value, v: f64, max_deg: f64) -> Vec<Vec<[f64; 3]>> {
    let o = outline_of(part);
    let Some(f) = frame_of_json(part) else {
        return Vec::new();
    };
    let voff = part.get("voff").and_then(Value::as_f64).unwrap_or(0.0);
    let (outer, inner) = outline_loops(&o);
    let mut loops: Vec<Vec<Pt>> = vec![outer];
    loops.extend(inner);
    loops.iter().map(|l| tessellate(l, max_deg).into_iter().map(|[x, y]| crate::geom::to_world(&f, x, y, v, voff)).collect()).collect()
}
/// Every corner of the plate's solid, both faces (for views and extents).
pub fn world_corners(part: &Value) -> Vec<[f64; 3]> {
    let t = part.pointer("/profile/t").and_then(Value::as_f64).unwrap_or(0.0);
    let mut out = Vec::new();
    for v in [-t / 2.0, t / 2.0] {
        if let Some(outer) = world_loops(part, v, 7.5).into_iter().next() {
            out.extend(outer);
        }
    }
    out
}
fn parse_loops3(v: &Value) -> Option<Vec<Vec<[f64; 4]>>> {
    let mut loops = Vec::new();
    for l in v.as_array()? {
        let mut lp = Vec::new();
        for p in l.as_array()? {
            let a = p.as_array()?;
            let x = a.first()?.as_f64()?;
            let y = a.get(1)?.as_f64()?;
            let z = a.get(2)?.as_f64()?;
            let b = a.get(3).and_then(Value::as_f64).unwrap_or(0.0);
            lp.push([x, y, z, b]);
        }
        loops.push(lp);
    }
    Some(loops)
}
fn straight_along(pts: &[Pt], y: f64) -> f64 {
    let mut s = 0.0;
    each(pts, |a, b, k| {
        if k == 0.0 && (a[1] - y).abs() < 0.05 && (b[1] - y).abs() < 0.05 {
            s += (b[0] - a[0]).abs();
        }
    });
    s
}
/// A plate from points in space (loops3 = [outer, …inner], each [[X,Y,Z, bulge?]] on one plane, normal, thickness, holes).
/// → `{ start, end, rotation, t, L, w, outline|null, holes }` or `{ error }`.
pub fn plate_from_world(input: &Value) -> Value {
    let Some(loops3) = input.get("loops3").and_then(parse_loops3).filter(|l| !l.is_empty()) else {
        return json!({ "error": "points" });
    };
    let normal_v = input.get("normal").and_then(Value::as_array).cloned().unwrap_or_default();
    let normal = [
        normal_v.first().and_then(Value::as_f64).unwrap_or(0.0),
        normal_v.get(1).and_then(Value::as_f64).unwrap_or(0.0),
        normal_v.get(2).and_then(Value::as_f64).unwrap_or(0.0),
    ];
    let n0 = crate::geom::norm(normal);
    let n = positive_dir(n0);
    let flip = crate::geom::dot(n, n0) < 0.0;
    let o = loops3.first().and_then(|l| l.first()).map_or([0.0; 3], |p| [p[0], p[1], p[2]]);
    let zaxis = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let e1 = crate::geom::norm(crate::geom::cross(zaxis, n));
    let e2 = crate::geom::cross(n, e1);
    let flat = |p: [f64; 4]| -> [f64; 2] {
        let d = crate::geom::sub([p[0], p[1], p[2]], o);
        [crate::geom::dot(d, e1), crate::geom::dot(d, e2)]
    };
    let mut loops2: Vec<Vec<Value>> = Vec::new();
    for l in &loops3 {
        loops2.push(
            l.iter()
                .map(|p| {
                    let q = flat(*p);
                    if p[3] != 0.0 { json!([q[0], q[1], if flip { -p[3] } else { p[3] }]) } else { json!([q[0], q[1]]) }
                })
                .collect(),
        );
    }
    let first = clean_outline(
        &json!({ "pts": loops2.first().cloned().unwrap_or_default(), "inner": loops2.iter().skip(1).cloned().collect::<Vec<_>>() }),
    );
    if let Some(e) = first.get("error") {
        return json!({ "error": e });
    }
    let first_outline = tidy_outline(first.get("outline").unwrap_or(&Value::Null));
    let (outer0, inner0) = outline_loops(&first_outline);
    let mut axis = length_axis(&outer0);
    let c = cos(axis);
    let s = sin(axis);
    let mut x = crate::geom::add(crate::geom::mul(e1, c), crate::geom::mul(e2, s));
    if crate::geom::dot(positive_dir(x), x) < 0.0 {
        axis += PI;
        x = crate::geom::mul(x, -1.0);
    }
    let u = crate::geom::cross(n, x);
    let (c2, s2) = (cos(axis), sin(axis));
    let turn = |p: Pt| -> Value {
        if p[2] != 0.0 {
            json!([p[0] * c2 + p[1] * s2, -p[0] * s2 + p[1] * c2, p[2]])
        } else {
            json!([p[0] * c2 + p[1] * s2, -p[0] * s2 + p[1] * c2])
        }
    };
    let turned_outer: Vec<Value> = outer0.iter().map(|p| turn(*p)).collect();
    let turned_inner: Vec<Vec<Value>> = inner0.iter().map(|l| l.iter().map(|p| turn(*p)).collect()).collect();
    let clean_o = clean_outline(&json!({ "pts": turned_outer, "inner": turned_inner }));
    if let Some(e) = clean_o.get("error") {
        return json!({ "error": e });
    }
    let mut fit = fit_outline(clean_o.get("outline").unwrap_or(&Value::Null));
    let mut face = n;
    let mut u_axis = u;
    let w_fit = fit.get("w").and_then(Value::as_f64).unwrap_or(0.0);
    let fit_outline_v = fit.get("outline").cloned().unwrap_or(Value::Null);
    let fit_pts = loop_pts(fit_outline_v.get("pts").unwrap_or(&Value::Null));
    if straight_along(&fit_pts, w_fit / 2.0) > straight_along(&fit_pts, -w_fit / 2.0) + 1.0 {
        let dy = fit.get("dy").and_then(Value::as_f64).unwrap_or(0.0);
        let mirrored = mirror_outline(&fit_outline_v);
        if let Some(m) = fit.as_object_mut() {
            m.insert("outline".into(), mirrored);
            m.insert("dy".into(), json!(-dy));
        }
        u_axis = crate::geom::mul(u_axis, -1.0);
        face = crate::geom::mul(n, -1.0);
    }
    let fixed = from_lower_left(fit.get("outline").unwrap_or(&Value::Null));
    if let Some(m) = fit.as_object_mut() {
        m.insert("outline".into(), fixed);
    }
    let dx = fit.get("dx").and_then(Value::as_f64).unwrap_or(0.0);
    let dy = fit.get("dy").and_then(Value::as_f64).unwrap_or(0.0);
    let l = fit.get("L").and_then(Value::as_f64).unwrap_or(0.0);
    let w = fit.get("w").and_then(Value::as_f64).unwrap_or(0.0);
    let start_v = crate::geom::add(crate::geom::add(o, crate::geom::mul(x, dx)), crate::geom::mul(u_axis, dy));
    let start = [r3(start_v[0]), r3(start_v[1]), r3(start_v[2])];
    let end_v = crate::geom::add(start_v, crate::geom::mul(x, l));
    let end = [r3(end_v[0]), r3(end_v[1]), r3(end_v[2])];
    let thickness = input.get("thickness").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let outline_v = fit.get("outline").cloned().unwrap_or(Value::Null);
    let outline = if is_rectangle(&outline_v, l, w) { Value::Null } else { outline_v };
    let holes: Vec<Value> = input
        .get("holes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|h| {
            let at = h.get("at").and_then(Value::as_array).cloned().unwrap_or_default();
            let av = [
                at.first().and_then(Value::as_f64).unwrap_or(0.0),
                at.get(1).and_then(Value::as_f64).unwrap_or(0.0),
                at.get(2).and_then(Value::as_f64).unwrap_or(0.0),
            ];
            let d = crate::geom::sub(av, start);
            json!({ "face": "plate", "x": r3(crate::geom::dot(d, x)), "y": r3(crate::geom::dot(d, u_axis)), "d": h.get("d").cloned().unwrap_or(Value::Null) })
        })
        .collect();
    json!({
        "start": [start[0], start[1], start[2]], "end": [end[0], end[1], end[2]],
        "rotation": rotation_for(start, end, face), "t": round(thickness * 100.0) / 100.0, "L": l, "w": w,
        "outline": outline, "holes": holes
    })
}

#[cfg(test)]
mod world_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn plate_from_world_and_world_geometry() {
        let r = plate_from_world(&json!({
            "loops3": [[[0, -100, 0], [1000, -100, 0], [1000, 100, 0], [0, 100, 0]]],
            "normal": [0, 0, 1], "thickness": 12, "holes": [{ "at": [500, 0, 0], "d": 22 }]
        }));
        assert_eq!(r["start"], json!([0.0, 0.0, 0.0]));
        assert_eq!(r["end"], json!([1000.0, 0.0, 0.0]));
        assert_eq!(r["rotation"].as_f64(), Some(0.0));
        assert_eq!(r["t"].as_f64(), Some(12.0));
        assert_eq!(r["L"].as_f64(), Some(1000.0));
        assert_eq!(r["w"].as_f64(), Some(200.0));
        assert_eq!(r["outline"], Value::Null);
        assert_eq!(r["holes"][0], json!({ "face": "plate", "x": 500.0, "y": 0.0, "d": 22 }));
        assert_eq!(rotation_for([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [0.0, 1.0, 0.0]), 270.0);
        let part = json!({
            "length": 1000, "profile": { "b": 200, "t": 12 },
            "frame": { "o": [0, 0, 0], "x": [1, 0, 0], "u": [0, 1, 0], "v": [0, 0, 1], "len": 1000 }, "voff": 0
        });
        let loops = world_loops(&part, 0.0, 90.0);
        assert_eq!(loops.len(), 1);
        assert_eq!(loops[0][0], [0.0, -100.0, 0.0]);
        assert_eq!(loops[0][2], [1000.0, 100.0, 0.0]);
        let corners = world_corners(&part);
        assert_eq!(corners.len(), 8);
        assert_eq!(corners[0], [0.0, -100.0, -6.0]);
        assert_eq!(corners[4], [0.0, -100.0, 6.0]);
    }
}

#[cfg(test)]
mod model_tests {
    use super::*;
    use crate::build::build;
    use crate::model::{Model, read_model_json, starter_state};
    use serde_json::json;
    #[test]
    fn shaped_plate_in_the_model() {
        let trap = json!({ "pts": [[0, -100], [1000, -100], [1000, 100], [0, 0]] });
        let mut m = Model::new(starter_state("S"));
        let id = m
            .change("add", |tx| {
                tx.add_member(Some(&json!({
                    "type": "plate", "profile": "PL12x200", "material": "S355",
                    "start": [0, 0, 0], "end": [1000, 0, 0], "outline": trap.clone(), "position": "middle"
                })))
            })
            .map(|v| v.as_str().unwrap_or("").to_string())
            .expect("add");
        let mv: Value = m.state.to_value();
        let mem = mv["members"].as_array().and_then(|a| a.iter().find(|x| x["id"] == json!(id))).cloned().unwrap_or(Value::Null);
        assert_eq!(mem["profile"], json!("PL12x200"));
        assert!(mem.get("outline").is_some());
        assert!(m.to_json().contains("\"version\": 3"));
        let b = build(&m.state).expect("build");
        let part = b.parts.iter().find(|p| p.id == id).cloned().expect("part");
        let area = outline_area(part.outline.as_ref().unwrap_or(&Value::Null));
        assert!((area - 150000.0).abs() < 1e-6);
        assert!((part.weight - area * 12.0 * 7850.0 * 1e-9).abs() < 1e-9);
        let (back, _) = read_model_json(&m.to_json()).expect("read");
        assert_eq!(back.stringify(), m.state.stringify());
        m.undo();
        assert!(m.state.to_value()["members"].as_array().is_some_and(|a| a.is_empty()));
        m.redo();
        assert!(m.state.to_value()["members"].as_array().is_some_and(|a| a.len() == 1));
        // a rectangular outline is an ordinary plate and the file stays version 2
        m.change("hole", |tx| tx.add_hole(Some(&json!(id)), Some(&json!({ "face": "plate", "x": 500, "y": -20, "d": 22 })))).expect("hole");
        m.change("bad", |tx| tx.update_member(Some(&json!(id)), Some(&json!({ "outline": { "pts": [[0,0],[10,10],[10,0],[0,10]] } }))))
            .expect_err("crossing refused");
        let mv: Value = m.state.to_value();
        assert!(mv["members"][0].get("outline").is_some());
        let mut plain = Model::new(starter_state("S"));
        plain
            .change("add", |tx| {
                tx.add_member(Some(&json!({
                    "type": "plate", "profile": "PL12x200", "start": [0, 0, 0], "end": [1000, 0, 0],
                    "outline": rect_outline(1000.0, 200.0)
                })))
            })
            .expect("add plain");
        let pv: Value = plain.state.to_value();
        assert!(pv["members"][0].get("outline").is_none());
        assert!(!plain.to_json().contains("\"version\": 3"));
    }
}
