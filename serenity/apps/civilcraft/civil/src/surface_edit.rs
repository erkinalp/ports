//! surface-edit.js — editing the existing ground (0.13.1, s-2582): the outer boundary (a corner added, moved or taken
//! out; it stays simple) and the TIN's edits kept in the file (`state.surface.edits`: deleted triangles and lines, added
//! and removed points, flipped edges).

use crate::geo::{P2, P3};
use crate::i18n::t;
use crate::js::{J, arr, fin, hypot, is_integer, round, usize_of};
use crate::tin::{Breakline, Built, Surface, ZPt, build_surface};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

pub const MAX_EDITS: usize = 5000;
const TOL: f64 = 5e-4;

fn xy(v: &Value) -> Option<P2> {
    Some(P2 { x: fin(v.get("x"))?, y: fin(v.get("y"))? })
}
fn pts_of(v: Option<&Value>) -> Vec<P2> {
    arr(v).iter().filter_map(xy).collect()
}

fn cross_ax_ay_bx_by(ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    ax * by - ay * bx
}

fn seg_cross(p: P2, q: P2, r: P2, s: P2) -> bool {
    let o = |a: P2, b: P2, c: P2| cross_ax_ay_bx_by(b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y);
    let d1 = o(p, q, r);
    let d2 = o(p, q, s);
    let d3 = o(r, s, p);
    let d4 = o(r, s, q);
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return true;
    }
    let on = |a: P2, b: P2, c: P2| {
        a.x.min(b.x) - 1e-12 <= c.x && c.x <= a.x.max(b.x) + 1e-12 && a.y.min(b.y) - 1e-12 <= c.y && c.y <= a.y.max(b.y) + 1e-12
    };
    (d1 == 0.0 && on(p, q, r)) || (d2 == 0.0 && on(p, q, s)) || (d3 == 0.0 && on(r, s, p)) || (d4 == 0.0 && on(r, s, q))
}

/// `isSimple(b)`: no two sides cross, no corner on another side, and an area.
pub fn is_simple(b: &[P2]) -> bool {
    let n = b.len();
    if n < 3 || b.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return false;
    }
    let mut a = 0.0;
    for i in 0..n {
        let Some(p) = b.get(i) else { continue };
        let Some(q) = b.get((i + 1) % n) else { continue };
        a += p.x * q.y - q.x * p.y;
        if hypot(q.x - p.x, q.y - p.y) <= TOL {
            return false;
        }
    }
    if !((a / 2.0).abs() > 1e-9) {
        return false;
    }
    for i in 0..n {
        for j in (i + 1)..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            if let (Some(&pi), Some(&qi), Some(&pj), Some(&qj)) = (b.get(i), b.get((i + 1) % n), b.get(j), b.get((j + 1) % n))
                && seg_cross(pi, qi, pj, qj)
            {
                return false;
            }
        }
    }
    true
}

/// `nearestSide(b, x, y)` → `{ k, u, x, y, d }` | null.
pub fn nearest_side(b: &[P2], x: f64, y: f64) -> Option<Value> {
    let n = b.len();
    if n == 0 {
        return None;
    }
    let mut best: Option<(usize, f64, f64, f64, f64)> = None;
    for k in 0..n {
        let Some(p) = b.get(k) else { continue };
        let Some(q) = b.get((k + 1) % n) else { continue };
        let dx = q.x - p.x;
        let dy = q.y - p.y;
        let l = dx * dx + dy * dy;
        let u = if l != 0.0 { (((x - p.x) * dx + (y - p.y) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
        let px = p.x + dx * u;
        let py = p.y + dy * u;
        let d = hypot(x - px, y - py);
        if best.is_none_or(|(_, _, _, _, bd)| d < bd) {
            best = Some((k, u, px, py, d));
        }
    }
    best.map(|(k, u, px, py, d)| json!({ "k": k, "u": u, "x": px, "y": py, "d": d }))
}

/// `insertVertex(b, k, u = 0.5)` → b' | b.
pub fn insert_vertex(b: &[P2], k: f64, u: f64) -> Vec<P2> {
    let n = b.len();
    let Some(ki) = usize_of(k).filter(|_| is_integer(k) && k >= 0.0 && k < n as f64) else { return b.to_vec() };
    if !(u > 1e-9) || !(u < 1.0 - 1e-9) {
        return b.to_vec();
    }
    let (Some(p), Some(q)) = (b.get(ki), b.get((ki + 1) % n)) else { return b.to_vec() };
    let v = P2 { x: p.x + (q.x - p.x) * u, y: p.y + (q.y - p.y) * u };
    let mut out: Vec<P2> = b.to_vec();
    out.insert(ki + 1, v);
    out
}

/// `moveVertex(b, i, x, y)` → b' | null.
pub fn move_vertex(b: &[P2], i: usize, x: f64, y: f64) -> Option<Vec<P2>> {
    b.get(i)?;
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let out: Vec<P2> = b.iter().enumerate().map(|(k, p)| if k == i { P2 { x, y } } else { *p }).collect();
    is_simple(&out).then_some(out)
}

/// `removeVertex(b, i)` → b' | null.
pub fn remove_vertex(b: &[P2], i: usize) -> Option<Vec<P2>> {
    b.get(i)?;
    if b.len() <= 3 {
        return None;
    }
    let out: Vec<P2> = b.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, p)| *p).collect();
    is_simple(&out).then_some(out)
}

/// `cleanEdits(list)` (untrusted file data).
pub fn clean_edits(list: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for e in arr(list).iter().take(MAX_EDITS) {
        if !e.is_object() {
            continue;
        }
        let k = e.get("k").and_then(Value::as_str).unwrap_or("");
        match k {
            "tri" => {
                let pts = arr(e.get("pts"));
                if pts.len() == 3
                    && let Some(p) = pts.iter().map(xy).collect::<Option<Vec<P2>>>()
                    && let (Some(p0), Some(p1), Some(p2)) = (p.first(), p.get(1), p.get(2))
                    && cross_ax_ay_bx_by(p1.x - p0.x, p1.y - p0.y, p2.x - p0.x, p2.y - p0.y).abs() > 0.0
                {
                    out.push(json!({ "k": "tri", "pts": p.iter().map(|q| json!({ "x": q.x, "y": q.y })).collect::<Vec<_>>() }));
                }
            }
            "line" => {
                let pts = arr(e.get("pts"));
                if pts.len() >= 2
                    && pts.len() <= 1000
                    && let Some(p) = pts.iter().map(xy).collect::<Option<Vec<P2>>>()
                {
                    out.push(json!({ "k": "line", "pts": p.iter().map(|q| json!({ "x": q.x, "y": q.y })).collect::<Vec<_>>() }));
                }
            }
            "add" => {
                if let (Some(x), Some(y), Some(z)) = (fin(e.get("x")), fin(e.get("y")), fin(e.get("z"))) {
                    out.push(json!({ "k": "add", "x": x, "y": y, "z": z }));
                }
            }
            "rm" => {
                if let (Some(x), Some(y)) = (fin(e.get("x")), fin(e.get("y"))) {
                    out.push(json!({ "k": "rm", "x": x, "y": y }));
                }
            }
            "flip" => {
                let ps: Option<Vec<P2>> = ["a", "b", "c", "d"].iter().map(|key| e.get(*key).and_then(xy)).collect();
                if let Some(p) = ps
                    && let (Some(a), Some(b), Some(c), Some(d)) = (p.first(), p.get(1), p.get(2), p.get(3))
                {
                    out.push(json!({ "k": "flip", "a": a.j(), "b": b.j(), "c": c.j(), "d": d.j() }));
                }
            }
            _ => {}
        }
    }
    out
}

fn vkey(x: f64, y: f64) -> String {
    format!("{},{}", round(x * 1000.0), round(y * 1000.0))
}

/// The vertex lookup by plan place (within TOL), as surface-edit.js's `vertexIndex`.
fn vertex_index(s: &Surface) -> impl Fn(f64, f64) -> Option<usize> + '_ {
    let used = s.used_vertices();
    let mut map: HashMap<String, usize> = HashMap::new();
    let xv = s.x.as_vec();
    let yv = s.y.as_vec();
    for i in 0..xv.len() {
        if used.g(i) != 0 {
            map.insert(vkey(xv.get(i).copied().unwrap_or(f64::NAN) + s.ox, yv.get(i).copied().unwrap_or(f64::NAN) + s.oy), i);
        }
    }
    move |x: f64, y: f64| {
        let gx = round(x * 1000.0);
        let gy = round(y * 1000.0);
        for dx in -1..=1 {
            for dy in -1..=1 {
                let key = format!("{},{}", gx + f64::from(dx), gy + f64::from(dy));
                if let Some(&i) = map.get(&key) {
                    let vx = xv.get(i).copied().unwrap_or(f64::NAN) + s.ox;
                    let vy = yv.get(i).copied().unwrap_or(f64::NAN) + s.oy;
                    if hypot(vx - x, vy - y) <= TOL {
                        return Some(i);
                    }
                }
            }
        }
        None
    }
}

fn orient_l(s: &Surface, a: usize, b: usize, c: usize) -> f64 {
    let g = |v: &crate::js::TA<f64>, i: usize| v.g(i);
    let (ax, ay) = (g(&s.x, a), g(&s.y, a));
    let (bx, by) = (g(&s.x, b), g(&s.y, b));
    let (cx, cy) = (g(&s.x, c), g(&s.y, c));
    cross_ax_ay_bx_by(bx - ax, by - ay, cx - ax, cy - ay)
}

fn sharing(tris: &[u32], a: usize, b: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut t3 = 0usize;
    while t3 + 2 < tris.len() {
        let (x, y, z) = (
            tris.get(t3).copied().unwrap_or(0) as usize,
            tris.get(t3 + 1).copied().unwrap_or(0) as usize,
            tris.get(t3 + 2).copied().unwrap_or(0) as usize,
        );
        if (x == a || y == a || z == a) && (x == b || y == b || z == b) {
            out.push(t3 / 3);
        }
        t3 += 3;
    }
    out
}

struct FlipPlan {
    ts: Vec<usize>,
    c: usize,
    d: usize,
}

fn flip_plan(s: &Surface, tris: &[u32], a: usize, b: usize) -> Result<FlipPlan, &'static str> {
    let pair = if a < b { (a, b) } else { (b, a) };
    if s.constrained_edges.iter().any(|e| {
        let (p, q) = (e[0] as usize, e[1] as usize);
        if p < q { (p, q) == pair } else { (q, p) == pair }
    }) {
        return Err("fixed");
    }
    let ts = sharing(tris, a, b);
    if ts.len() < 2 {
        return Err("border");
    }
    if ts.len() > 2 {
        return Err("concave");
    }
    let mut opp: Vec<Option<usize>> = Vec::new();
    for &k in &ts {
        let tri = [tris.get(3 * k).copied(), tris.get(3 * k + 1).copied(), tris.get(3 * k + 2).copied()];
        opp.push(tri.into_iter().flatten().map(|v| v as usize).find(|v| *v != a && *v != b));
    }
    let (Some(c), Some(d)) = (opp.first().copied().flatten(), opp.get(1).copied().flatten()) else { return Err("concave") };
    if c == d {
        return Err("concave");
    }
    let s1 = orient_l(s, a, b, c);
    let s2 = orient_l(s, a, b, d);
    let s3 = orient_l(s, c, d, a);
    let s4 = orient_l(s, c, d, b);
    if !(s1 * s2 < 0.0) || !(s3 * s4 < 0.0) {
        return Err("concave");
    }
    Ok(FlipPlan { ts, c, d })
}

fn do_flip(s: &Surface, tris: &mut [u32], plan: &FlipPlan, a: usize, b: usize) {
    let mut n1 = [a, plan.d, plan.c];
    let mut n2 = [b, plan.c, plan.d];
    for n in [&mut n1, &mut n2] {
        if orient_l(s, n[0], n[1], n[2]) < 0.0 {
            n.swap(1, 2);
        }
    }
    if let (Some(&t0), Some(&t1)) = (plan.ts.first(), plan.ts.get(1))
        && 3 * t1 + 2 < tris.len()
    {
        for (k, v) in n1.iter().enumerate() {
            if let Some(slot) = tris.get_mut(3 * t0 + k) {
                *slot = u32::try_from(*v).unwrap_or(0);
            }
        }
        for (k, v) in n2.iter().enumerate() {
            if let Some(slot) = tris.get_mut(3 * t1 + k) {
                *slot = u32::try_from(*v).unwrap_or(0);
            }
        }
    }
}

fn tri_box(s: &Surface, tris: &[u32], k: usize) -> [f64; 4] {
    let get = |i: usize| -> (f64, f64) {
        let v = tris.get(i).copied().unwrap_or(0) as usize;
        (s.x.g(v) + s.ox, s.y.g(v) + s.oy)
    };
    let (ax, ay) = get(3 * k);
    let (bx, by) = get(3 * k + 1);
    let (cx, cy) = get(3 * k + 2);
    [ax.min(bx).min(cx), ay.min(by).min(cy), ax.max(bx).max(cx), ay.max(by).max(cy)]
}

fn seg_through(s: &Surface, tris: &[u32], k: usize, p: P2, q: P2) -> bool {
    let get = |i: usize| -> P2 {
        let v = tris.get(i).copied().unwrap_or(0) as usize;
        P2 { x: s.x.g(v) + s.ox, y: s.y.g(v) + s.oy }
    };
    let v = [get(3 * k), get(3 * k + 1), get(3 * k + 2)];
    let (v0, v1, v2) = (v[0], v[1], v[2]);
    let sgn = if cross_ax_ay_bx_by(v1.x - v0.x, v1.y - v0.y, v2.x - v0.x, v2.y - v0.y) >= 0.0 { 1.0 } else { -1.0 };
    let dx = q.x - p.x;
    let dy = q.y - p.y;
    let mut u0: f64 = 0.0;
    let mut u1: f64 = 1.0;
    for i in 0..3 {
        let a = *v.get(i).unwrap_or(&P2 { x: 0.0, y: 0.0 });
        let b = *v.get((i + 1) % 3).unwrap_or(&P2 { x: 0.0, y: 0.0 });
        let ex = b.x - a.x;
        let ey = b.y - a.y;
        let f0 = sgn * cross_ax_ay_bx_by(ex, ey, p.x - a.x, p.y - a.y);
        let fd = sgn * cross_ax_ay_bx_by(ex, ey, dx, dy);
        if fd == 0.0 {
            if f0 < 0.0 {
                return false;
            }
            continue;
        }
        let u = -f0 / fd;
        if fd > 0.0 {
            u0 = u0.max(u);
        } else {
            u1 = u1.min(u);
        }
        if u0 > u1 {
            return false;
        }
    }
    if !(u1 - u0 > 1e-9) {
        return false;
    }
    let um = (u0 + u1) / 2.0;
    let m = P2 { x: p.x + dx * um, y: p.y + dy * um };
    let mut min = f64::INFINITY;
    for i in 0..3 {
        let a = *v.get(i).unwrap_or(&P2 { x: 0.0, y: 0.0 });
        let b = *v.get((i + 1) % 3).unwrap_or(&P2 { x: 0.0, y: 0.0 });
        let ex = b.x - a.x;
        let ey = b.y - a.y;
        let len = hypot(ex, ey);
        let len = if len == 0.0 { 1.0 } else { len };
        min = min.min(sgn * cross_ax_ay_bx_by(ex, ey, m.x - a.x, m.y - a.y) / len);
    }
    min > 1e-9
}

fn crossed_set(s: &Surface, tris: &[u32], pts: &[P2], only: Option<&[bool]>) -> HashSet<usize> {
    let mut hit: HashSet<usize> = HashSet::new();
    let n = tris.len() / 3;
    for seg in 0..pts.len().saturating_sub(1) {
        let Some(&p) = pts.get(seg) else { continue };
        let Some(&q) = pts.get(seg + 1) else { continue };
        let (x0, x1) = (p.x.min(q.x), p.x.max(q.x));
        let (y0, y1) = (p.y.min(q.y), p.y.max(q.y));
        for k in 0..n {
            if hit.contains(&k) || only.is_some_and(|o| !o.get(k).copied().unwrap_or(false)) {
                continue;
            }
            let bx = tri_box(s, tris, k);
            if bx[2] < x0 || bx[0] > x1 || bx[3] < y0 || bx[1] > y1 {
                continue;
            }
            if seg_through(s, tris, k, p, q) {
                hit.insert(k);
            }
        }
    }
    hit
}

/// `crossedBy(S, pts)`: number of triangles a line passes through.
pub fn crossed_by(s: &Surface, pts: &[P2]) -> usize {
    crossed_set(s, s.tris.as_vec(), pts, None).len()
}

fn tri_at(s: &Surface, x: f64, y: f64) -> Option<(usize, Vec<P3>)> {
    let r = s.locate(x - s.ox, y - s.oy, 0.0)?;
    let mut pts = Vec::with_capacity(3);
    for i in 0..3 {
        let v = s.tris.g(3 * r.t + i) as usize;
        pts.push(P3 { x: s.x.g(v) + s.ox, y: s.y.g(v) + s.oy, z: s.z.g(v) });
    }
    Some((r.t, pts))
}

/// `triangleAt(S, x, y)` → `{ t, pts }` | null.
pub fn triangle_at(s: &Surface, x: f64, y: f64) -> Option<Value> {
    tri_at(s, x, y)
        .map(|(t, pts)| json!({ "t": t, "pts": pts.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>() }))
}

/// `nearestVertex(S, x, y, tol)` → `{ x, y, z }` | null.
pub fn nearest_vertex(s: &Surface, x: f64, y: f64, tol: f64) -> Option<Value> {
    let mut best: Option<P3> = None;
    let mut bd = tol;
    let look = |pts: &[P3], bd: &mut f64, best: &mut Option<P3>| {
        for p in pts {
            let d = hypot(p.x - x, p.y - y);
            if d <= *bd {
                *bd = d;
                *best = Some(*p);
            }
        }
    };
    if let Some((_, pts)) = tri_at(s, x, y) {
        look(&pts, &mut bd, &mut best);
    } else {
        for (dx, dy) in [(tol, 0.0), (-tol, 0.0), (0.0, tol), (0.0, -tol)] {
            if let Some((_, pts)) = tri_at(s, x + dx, y + dy) {
                look(&pts, &mut bd, &mut best);
            }
        }
    }
    best.map(|p| json!({ "x": p.x, "y": p.y, "z": p.z }))
}

/// `flipAt(S, x, y)`: the edge nearest the point, if it can be swapped.
pub fn flip_at(s: &Surface, x: f64, y: f64) -> Value {
    let Some((_, pts)) = tri_at(s, x, y) else { return json!({ "ok": false, "why": "none" }) };
    let mut best: Option<(f64, usize)> = None;
    for i in 0..3 {
        let Some(&p) = pts.get(i) else { continue };
        let Some(&q) = pts.get((i + 1) % 3) else { continue };
        let dx = q.x - p.x;
        let dy = q.y - p.y;
        let l = dx * dx + dy * dy;
        let u = if l != 0.0 { (((x - p.x) * dx + (y - p.y) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
        let d = hypot(x - p.x - dx * u, y - p.y - dy * u);
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, i));
        }
    }
    let Some((_, bi)) = best else { return json!({ "ok": false, "why": "none" }) };
    let vi = vertex_index(s);
    let (Some(&p), Some(&q)) = (pts.get(bi), pts.get((bi + 1) % 3)) else { return json!({ "ok": false, "why": "none" }) };
    let (Some(a), Some(b)) = (vi(p.x, p.y), vi(q.x, q.y)) else { return json!({ "ok": false, "why": "none" }) };
    match flip_plan(s, s.tris.as_vec(), a, b) {
        Ok(plan) => {
            let at = |i: usize| json!({ "x": s.x.g(i) + s.ox, "y": s.y.g(i) + s.oy });
            json!({ "ok": true, "a": at(a), "b": at(b), "c": at(plan.c), "d": at(plan.d) })
        }
        Err(why) => json!({ "ok": false, "why": why }),
    }
}

fn near(p: P2, q: P2) -> bool {
    hypot(p.x - q.x, p.y - q.y) <= TOL
}

fn edit_state(i: usize, state: &mut [Value], applied: bool, n: usize) {
    if let Some(slot) = state.get_mut(i) {
        *slot = json!({ "state": if applied { "applied" } else { "dormant" }, "n": n });
    }
}

/// `editTin(r, edits)`: a TIN that was read from a file (no points to take out or put in).
pub fn edit_tin(mut r: Built, edits: &[Value]) -> Built {
    let state = vec![json!({ "state": "dormant", "n": 0 }); edits.len()];
    r.report.edits = Some(state.clone());
    if r.surface.is_none() {
        return r;
    }
    edit_surface(r, edits, state)
}

/// `buildEdited(input, edits)`: buildSurface with the edits applied (points removed and added, triangulated, edges
/// flipped, triangles deleted).
pub fn build_edited(points: &[ZPt], breaklines: &[Breakline], boundary: Option<&[P2]>, max_edge: f64, edits: &[Value]) -> Built {
    let mut state = vec![json!({ "state": "dormant", "n": 0 }); edits.len()];
    let mut pts: Vec<ZPt> = points.to_vec();
    for (i, e) in edits.iter().enumerate() {
        if e.get("k").and_then(Value::as_str) != Some("rm") {
            continue;
        }
        let Some(x) = fin(e.get("x")) else { continue };
        let Some(y) = fin(e.get("y")) else { continue };
        let mut n = 0usize;
        let mut j = pts.len();
        while j > 0 {
            j -= 1;
            if let Some(p) = pts.get(j).copied()
                && near(P2 { x: p.x, y: p.y }, P2 { x, y })
            {
                pts.remove(j);
                n += 1;
            }
        }
        if n > 0 {
            edit_state(i, &mut state, true, n);
        }
    }
    for e in edits {
        if e.get("k").and_then(Value::as_str) == Some("add")
            && let (Some(x), Some(y), Some(z)) = (fin(e.get("x")), fin(e.get("y")), fin(e.get("z")))
        {
            pts.push(ZPt { x, y, z: Some(z) });
        }
    }
    let mut r = build_surface(&pts, breaklines, boundary, max_edge);
    r.report.edits = Some(state.clone());
    if r.surface.is_none() {
        return r;
    }
    edit_surface(r, edits, state)
}

fn edit_surface(mut r: Built, edits: &[Value], state: Vec<Value>) -> Built {
    let Some(s) = r.surface.take() else {
        return r;
    };
    let mut state = state;
    let (mut state, tris_edit): (Vec<Value>, Option<Vec<u32>>) = {
        let mut tris_edit: Option<Vec<u32>> = None;
        let mut vi: Option<Box<dyn Fn(f64, f64) -> Option<usize> + '_>> = None;
        // points added: applied when the surface now has that vertex
        for (i, e) in edits.iter().enumerate() {
            if e.get("k").and_then(Value::as_str) == Some("add")
                && let (Some(x), Some(y)) = (fin(e.get("x")), fin(e.get("y")))
            {
                let f = vi.get_or_insert_with(|| Box::new(vertex_index(&s)));
                if f(x, y).is_some() {
                    edit_state(i, &mut state, true, 1);
                }
            }
        }
        // edges flipped, in the order made
        for (i, e) in edits.iter().enumerate() {
            if e.get("k").and_then(Value::as_str) != Some("flip") {
                continue;
            }
            let (Some(ax), Some(ay)) = (e.get("a").and_then(|v| fin(v.get("x"))), e.get("a").and_then(|v| fin(v.get("y")))) else {
                continue;
            };
            let (Some(bx), Some(by)) = (e.get("b").and_then(|v| fin(v.get("x"))), e.get("b").and_then(|v| fin(v.get("y")))) else {
                continue;
            };
            let (Some(cx), Some(cy)) = (e.get("c").and_then(|v| fin(v.get("x"))), e.get("c").and_then(|v| fin(v.get("y")))) else {
                continue;
            };
            let (Some(dx), Some(dy)) = (e.get("d").and_then(|v| fin(v.get("x"))), e.get("d").and_then(|v| fin(v.get("y")))) else {
                continue;
            };
            let f = vi.get_or_insert_with(|| Box::new(vertex_index(&s)));
            let (Some(a), Some(b), Some(c), Some(d)) = (f(ax, ay), f(bx, by), f(cx, cy), f(dx, dy)) else { continue };
            let t = tris_edit.get_or_insert_with(|| s.tris.as_vec().clone());
            let Ok(plan) = flip_plan(&s, t, a, b) else { continue };
            if !((plan.c == c && plan.d == d) || (plan.c == d && plan.d == c)) {
                continue;
            }
            do_flip(&s, t, &plan, a, b);
            edit_state(i, &mut state, true, 1);
        }
        (state, tris_edit)
    };
    // deletions last: marks over the triangulation as it is now
    let cur: Vec<u32> = tris_edit.clone().unwrap_or_else(|| s.tris.as_vec().clone());
    let n_t = cur.len() / 3;
    let mut gone = vec![false; n_t];
    let mut centres: Vec<(usize, Value, [f64; 4])> = Vec::new();
    for (i, e) in edits.iter().enumerate() {
        match e.get("k").and_then(Value::as_str) {
            Some("tri") => {
                let ps = pts_of(e.get("pts"));
                if ps.len() != 3 {
                    continue;
                }
                let xs: Vec<f64> = ps.iter().map(|p| p.x).collect();
                let ys: Vec<f64> = ps.iter().map(|p| p.y).collect();
                let minx = xs.iter().cloned().fold(f64::INFINITY, f64::min);
                let miny = ys.iter().cloned().fold(f64::INFINITY, f64::min);
                let maxx = xs.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                let maxy = ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                centres.push((i, e.clone(), [minx, miny, maxx, maxy]));
            }
            Some("line") => {
                let ps = pts_of(e.get("pts"));
                let hit = crossed_set(&s, &cur, &ps, None);
                for &k in &hit {
                    if let Some(g) = gone.get_mut(k) {
                        *g = true;
                    }
                }
                if !hit.is_empty() {
                    edit_state(i, &mut state, true, hit.len());
                }
            }
            _ => {}
        }
    }
    if !centres.is_empty() {
        for k in 0..n_t {
            let (Some(&a), Some(&b), Some(&c)) = (cur.get(3 * k), cur.get(3 * k + 1), cur.get(3 * k + 2)) else { continue };
            let (a, b, c) = (a as usize, b as usize, c as usize);
            let cx = (s.x.g(a) + s.x.g(b) + s.x.g(c)) / 3.0 + s.ox;
            let cy = (s.y.g(a) + s.y.g(b) + s.y.g(c)) / 3.0 + s.oy;
            for (mi, e, bx) in &centres {
                if cx < bx[0] || cx > bx[2] || cy < bx[1] || cy > bx[3] {
                    continue;
                }
                let poly = pts_of(e.get("pts"));
                if !crate::massing::in_poly(cx, cy, &poly) {
                    continue;
                }
                if let Some(g) = gone.get_mut(k) {
                    *g = true;
                }
                let prev = usize::try_from(state.get(*mi).and_then(|v| v.get("n")).and_then(Value::as_u64).unwrap_or(0)).unwrap_or(0);
                edit_state(*mi, &mut state, true, prev + 1);
            }
        }
    }
    let dormant = state.iter().filter(|s| s.get("state").and_then(Value::as_str) == Some("dormant")).count();
    if dormant > 0 {
        r.report.notes.push(t("se.note.dormant", &[("n", dormant.into())]));
    }
    let left = gone.iter().filter(|g| !**g).count();
    if left == 0 {
        r.report.notes.push(t("se.note.none-left", &[]));
        r.surface = Some(s);
        r.report.edits = Some(state);
        return r;
    }
    if tris_edit.is_none() && left == n_t {
        r.surface = Some(s);
        r.report.edits = Some(state);
        return r;
    }
    let mut out: Vec<u32> = Vec::with_capacity(left * 3);
    for k in 0..n_t {
        if gone.get(k).copied().unwrap_or(false) {
            continue;
        }
        if let (Some(&a), Some(&b), Some(&c)) = (cur.get(3 * k), cur.get(3 * k + 1), cur.get(3 * k + 2)) {
            out.extend_from_slice(&[a, b, c]);
        }
    }
    let mut s2 = Surface::new(s.x.as_vec().clone(), s.y.as_vec().clone(), s.z.as_vec().clone(), out, s.ox, s.oy);
    s2.constrained_edges = s.constrained_edges.clone();
    r.surface = Some(s2);
    r.report.edits = Some(state);
    r
}
