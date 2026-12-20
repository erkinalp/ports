//! model-rooms.js — rooms and the building's outline found from the walls (0.5 part 3, BM.6; the JavaScript 0.14.0
//! `app/model-rooms.js`). Plan millimetres. The pure geometry half: no DOM, no IFC.
//!
//!   plan_loops(polys, snap, lines) → PlanLoops { rooms: [{poly, holes, area, perimeter, centroid}],
//!                                                  outlines: [{poly, area, perimeter}] }
//!     polys = the walls' joined outlines (model-walls.js wallOutlines). Rooms are the closed spaces the walls enclose
//!     (their inner faces, anticlockwise; free-standing walls inside a room are its holes); outlines are the building's
//!     outer faces (anticlockwise), one per separate building on the level.
//!   loop_at(loops, p) → the room (or outline) containing p (the smallest), or None
//!   lines = boundaries with no thickness (room separators, area boundaries): a line bounds on both sides; the part
//!     inside a wall is ignored; an end that reaches nothing bounds nothing.
//!   ceiling_loop(c, L) · area(p) · perim(p) · centroid(p) · label_point(p) · in_poly(x, y, p)
//!
//! How: every edge of every outline, split where edges cross or overlap; a piece is on the boundary of the walls when
//! one side is inside a wall and the other is not; turned so the free side is on its left, the pieces are walked into
//! closed loops (at a point where several meet, the next piece is the first clockwise from the way back). A loop
//! going anticlockwise is a room; clockwise, the outside round a building (its outline, turned round) or round an
//! island inside a room (a hole).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]

use std::collections::{HashMap, HashSet};

const EPS: f64 = 1e-6;

fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn hypot2(a: [f64; 2]) -> f64 {
    a[0].hypot(a[1])
}

/// One room: its outline (anticlockwise), its holes (islands or free-standing walls, anticlockwise), area (holes
/// subtracted), perimeter (holes added) and centroid.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Room {
    pub poly: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
    pub area: f64,
    pub perimeter: f64,
    pub centroid: [f64; 2],
}

/// A building outline: the outer faces of one separate building on the level.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outline {
    pub poly: Vec<[f64; 2]>,
    pub area: f64,
    pub perimeter: f64,
}

/// The rooms and outlines of a level.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlanLoops {
    pub rooms: Vec<Room>,
    pub outlines: Vec<Outline>,
}

/// A ceiling's loop choice: mode `room` / `building` / `outline`, the seed point, and the outline's own points.
#[derive(Debug, Clone, Default)]
pub struct CeilingSpec {
    pub mode: String,
    pub seed: [f64; 2],
    pub points: Vec<[f64; 2]>,
}

/// `area(p)`: the signed area of a polygon (anticlockwise positive).
pub fn area(p: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = p.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % n)) else { continue };
        s += a[0] * b[1] - a[1] * b[0];
    }
    s / 2.0
}

/// `perim(p)`: the polygon's perimeter.
pub fn perim(p: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = p.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % n)) else { continue };
        s += (b[0] - a[0]).hypot(b[1] - a[1]);
    }
    s
}

/// `centroid(p)`.
pub fn centroid(p: &[[f64; 2]]) -> [f64; 2] {
    let mut a = 0.0;
    let mut x = 0.0;
    let mut y = 0.0;
    let n = p.len();
    for i in 0..n {
        let (Some(pa), Some(pb)) = (p.get(i), p.get((i + 1) % n)) else { continue };
        let c = pa[0] * pb[1] - pb[0] * pa[1];
        a += c;
        x += (pa[0] + pb[0]) * c;
        y += (pa[1] + pb[1]) * c;
    }
    if a.abs() < 1e-9 {
        p.first().copied().unwrap_or([0.0, 0.0])
    } else {
        [x / (3.0 * a), y / (3.0 * a)]
    }
}

/// `inPoly(x, y, p)`: is the point inside the polygon (even-odd)?
pub fn in_poly(x: f64, y: f64, p: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let n = p.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (Some(pi), Some(pj)) = (p.get(i), p.get(j)) else {
            j = i;
            continue;
        };
        let (xi, yi) = (pi[0], pi[1]);
        let (xj, yj) = (pj[0], pj[1]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// `labelPoint(p)`: a point well inside a polygon (the centroid when it is inside, else the middle of the widest span
/// through it).
pub fn label_point(p: &[[f64; 2]]) -> [f64; 2] {
    let c = centroid(p);
    if in_poly(c[0], c[1], p) {
        return c;
    }
    let mut xs: Vec<f64> = Vec::new();
    let n = p.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % n)) else { continue };
        if (a[1] > c[1]) != (b[1] > c[1]) {
            xs.push(a[0] + (c[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
        }
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut best: Option<[f64; 2]> = None;
    let mut i = 0;
    while i + 1 < xs.len() {
        let (Some(a), Some(b)) = (xs.get(i), xs.get(i + 1)) else { break };
        if best.is_none() || b - a > best.map_or(0.0, |x| x[1] - x[0]) {
            best = Some([*a, *b]);
        }
        i += 2;
    }
    match best {
        Some(b) => [(b[0] + b[1]) / 2.0, c[1]],
        None => c,
    }
}

/// The pairs `[i, j]` (i < j, each once) of segments whose boxes, grown by 1e-5 of their length + 1e-6, meet: a
/// uniform grid (#1995: the set of pairs the O(n²) loop tested).
fn edge_pairs(edges: &[([f64; 2], [f64; 2])]) -> Vec<(usize, usize)> {
    let n = edges.len();
    let mut bx: Vec<[f64; 4]> = Vec::with_capacity(n);
    let mut sum = 0.0;
    for (a, b) in edges {
        let l = (b[0] - a[0]).hypot(b[1] - a[1]);
        let m = 1e-5 * l + 1e-6;
        bx.push([
            a[0].min(b[0]) - m,
            a[1].min(b[1]) - m,
            a[0].max(b[0]) + m,
            a[1].max(b[1]) + m,
        ]);
        sum += l;
    }
    let mut out = Vec::new();
    if n < 2 {
        return out;
    }
    if !(sum > 0.0) || bx.iter().any(|b| b.iter().any(|v| !v.is_finite())) {
        for i in 0..n {
            for j in (i + 1)..n {
                out.push((i, j));
            }
        }
        return out;
    }
    let cell = (sum / n as f64).max(1e-3);
    let cx = |v: f64| -> i64 { (v / cell).floor() as i64 };
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let mut big: Vec<usize> = Vec::new();
    for i in 0..n {
        let b = bx[i];
        let (x0, y0, x1, y1) = (cx(b[0]), cx(b[1]), cx(b[2]), cx(b[3]));
        let w = (x1 - x0).saturating_add(1);
        let h = (y1 - y0).saturating_add(1);
        if w.saturating_mul(h) > 4096 {
            big.push(i);
            continue;
        }
        for x in x0..=x1 {
            for y in y0..=y1 {
                grid.entry((x, y)).or_default().push(i);
            }
        }
    }
    let mut seen: Vec<i64> = vec![-1; n];
    let meet = |i: usize, j: usize| -> bool {
        bx[i][0] <= bx[j][2] && bx[j][0] <= bx[i][2] && bx[i][1] <= bx[j][3] && bx[j][1] <= bx[i][3]
    };
    for i in 0..n {
        let mut js: Vec<usize> = Vec::new();
        let b = bx[i];
        let (x0, y0, x1, y1) = (cx(b[0]), cx(b[1]), cx(b[2]), cx(b[3]));
        let huge = (x1 - x0).saturating_add(1).saturating_mul((y1 - y0).saturating_add(1)) > 4096;
        if huge {
            for j in (i + 1)..n {
                if seen[j] != i as i64 {
                    seen[j] = i as i64;
                    if meet(i, j) {
                        js.push(j);
                    }
                }
            }
        } else {
            for x in x0..=x1 {
                for y in y0..=y1 {
                    if let Some(list) = grid.get(&(x, y)) {
                        for &j in list {
                            if j > i && seen[j] != i as i64 {
                                seen[j] = i as i64;
                                if meet(i, j) {
                                    js.push(j);
                                }
                            }
                        }
                    }
                }
            }
            for &j in &big {
                if j > i && seen[j] != i as i64 {
                    seen[j] = i as i64;
                    if meet(i, j) {
                        js.push(j);
                    }
                }
            }
        }
        js.sort_unstable();
        for j in js {
            out.push((i, j));
        }
    }
    out
}

/// `unspur(q)`: a loop that ran out along a line that ends in the open and back again — the way out and back is
/// taken off.
fn unspur(mut q: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let mut again = true;
    while again && q.len() >= 3 {
        again = false;
        for i in 0..q.len() {
            let n = q.len();
            let a = q[(i + n - 1) % n];
            let c = q[(i + 1) % n];
            if (a[0] - c[0]).hypot(a[1] - c[1]) > 1e-6 {
                continue;
            }
            if i + 1 < n {
                if i + 1 < q.len() {
                    q.remove(i + 1);
                }
                if i < q.len() {
                    q.remove(i);
                }
            } else {
                q.remove(i);
                if !q.is_empty() {
                    q.remove(0);
                }
            }
            again = true;
            break;
        }
    }
    q
}

/// `clean(p)`: drop repeated and collinear points of a loop.
fn clean(p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let mut q: Vec<[f64; 2]> = Vec::new();
    for (i, v) in p.iter().enumerate() {
        if i == 0 {
            q.push(*v);
        } else if let Some(prev) = p.get(i - 1) {
            if (v[0] - prev[0]).hypot(v[1] - prev[1]) > 1e-6 {
                q.push(*v);
            }
        }
    }
    if q.len() > 1 {
        let (first, last) = (q[0], q[q.len() - 1]);
        if (first[0] - last[0]).hypot(first[1] - last[1]) <= 1e-6 {
            q.pop();
        }
    }
    let mut changed = true;
    while changed && q.len() > 3 {
        changed = false;
        let n = q.len();
        for i in 0..n {
            let a = q[(i + n - 1) % n];
            let b = q[i];
            let c = q[(i + 1) % n];
            let ab = sub(b, a);
            let bc = sub(c, b);
            if cross(ab, bc).abs() <= 1e-7 * (hypot2(ab) * hypot2(bc) + 1e-12) && dot(ab, bc) > 0.0 {
                if i < q.len() {
                    q.remove(i);
                }
                changed = true;
                break;
            }
        }
    }
    q
}

/// `planLoops(polys, { snap, lines })`.
pub fn plan_loops(polys: &[Vec<[f64; 2]>], snap: f64, lines: &[[[f64; 2]; 2]]) -> PlanLoops {
    let mut edges: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for p in polys {
        let n = p.len();
        for i in 0..n {
            let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % n)) else { continue };
            if (b[0] - a[0]).hypot(b[1] - a[1]) > EPS {
                edges.push((*a, *b));
            }
        }
    }
    let wall_edges = edges.len();
    for l in lines {
        let (a, b) = (l[0], l[1]);
        if (b[0] - a[0]).hypot(b[1] - a[1]) > EPS {
            edges.push(([a[0], a[1]], [b[0], b[1]]));
        }
    }
    let mut cuts: Vec<Vec<f64>> = vec![vec![0.0, 1.0]; edges.len()];
    for (i, j) in edge_pairs(&edges) {
        let (Some(&(a, b)), Some(&(c, d))) = (edges.get(i), edges.get(j)) else { continue };
        let r = sub(b, a);
        let s = sub(d, c);
        let den = cross(r, s);
        let ca = sub(c, a);
        if den.abs() < 1e-12 * hypot2(r) * hypot2(s) {
            if cross(ca, r).abs() > 1e-6 * hypot2(r) {
                continue;
            }
            let rr = dot(r, r);
            let ss = dot(s, s);
            for q in [c, d] {
                let t = dot(sub(q, a), r) / rr;
                if t > EPS && t < 1.0 - EPS {
                    if let Some(list) = cuts.get_mut(i) {
                        list.push(t);
                    }
                }
            }
            for q in [a, b] {
                let t = dot(sub(q, c), s) / ss;
                if t > EPS && t < 1.0 - EPS {
                    if let Some(list) = cuts.get_mut(j) {
                        list.push(t);
                    }
                }
            }
            continue;
        }
        let t = cross(ca, s) / den;
        let u = cross(ca, r) / den;
        if t < -EPS || t > 1.0 + EPS || u < -EPS || u > 1.0 + EPS {
            continue;
        }
        if t > EPS && t < 1.0 - EPS {
            if let Some(list) = cuts.get_mut(i) {
                list.push(t);
            }
        }
        if u > EPS && u < 1.0 - EPS {
            if let Some(list) = cuts.get_mut(j) {
                list.push(u);
            }
        }
    }
    // nodes merge by distance (snap), in a cell grid.
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let mut cells: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    let node = |p: [f64; 2], pts: &mut Vec<[f64; 2]>, cells: &mut HashMap<(i64, i64), Vec<usize>>| -> usize {
        let cx = (p[0] / snap).floor() as i64;
        let cy = (p[1] / snap).floor() as i64;
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(list) = cells.get(&(cx + dx, cy + dy)) {
                    for &k in list {
                        if let Some(q) = pts.get(k) {
                            if (q[0] - p[0]).abs() <= snap && (q[1] - p[1]).abs() <= snap {
                                return k;
                            }
                        }
                    }
                }
            }
        }
        let k = pts.len();
        pts.push([p[0], p[1]]);
        cells.entry((cx, cy)).or_default().push(k);
        k
    };
    let mut pieces: Vec<(usize, usize, bool)> = Vec::new();
    let mut seen_pieces: HashSet<(usize, usize)> = HashSet::new();
    let nk = |k: usize| format!("n{k}");
    for (i, &(a, b)) in edges.iter().enumerate() {
        let mut ts: Vec<f64> = cuts
            .get(i)
            .map(|c| c.iter().map(|x| (x * 1e9).round() / 1e9).collect())
            .unwrap_or_default();
        ts.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
        ts.dedup();
        for k in 0..ts.len().saturating_sub(1) {
            let (Some(&t1), Some(&t2)) = (ts.get(k), ts.get(k + 1)) else { continue };
            let p = [a[0] + (b[0] - a[0]) * t1, a[1] + (b[1] - a[1]) * t1];
            let q = [a[0] + (b[0] - a[0]) * t2, a[1] + (b[1] - a[1]) * t2];
            let kp = node(p, &mut pts, &mut cells);
            let kq = node(q, &mut pts, &mut cells);
            if kp == kq {
                continue;
            }
            let key = if nk(kp) < nk(kq) { (kp, kq) } else { (kq, kp) };
            if seen_pieces.insert(key) {
                pieces.push((kp, kq, i >= wall_edges));
            }
        }
    }
    let inside = |x: f64, y: f64| -> bool { polys.iter().any(|p| in_poly(x, y, p)) };
    struct EdgeOut {
        to: usize,
        ang: f64,
        used: bool,
    }
    let mut out: Vec<Vec<EdgeOut>> = Vec::new();
    let mut order: Vec<usize> = Vec::new();
    let push = |from: usize, to: usize, pts: &[[f64; 2]], out: &mut Vec<Vec<EdgeOut>>, order: &mut Vec<usize>| {
        if from >= out.len() {
            out.resize_with(from + 1, Vec::new);
        }
        if out[from].is_empty() {
            order.push(from);
        }
        let (Some(a), Some(b)) = (pts.get(from), pts.get(to)) else { return };
        let ang = (b[1] - a[1]).atan2(b[0] - a[0]);
        out[from].push(EdgeOut { to, ang, used: false });
    };
    for &(kp, kq, line) in &pieces {
        let (Some(&p), Some(&q)) = (pts.get(kp), pts.get(kq)) else { continue };
        let d = sub(q, p);
        let l = hypot2(d);
        let m = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
        let n = [-d[1] / l, d[0] / l];
        let h = 0.5f64.min(l / 4.0);
        let left = inside(m[0] + n[0] * h, m[1] + n[1] * h);
        let right = inside(m[0] - n[0] * h, m[1] - n[1] * h);
        if line {
            if !left {
                push(kp, kq, &pts, &mut out, &mut order);
            }
            if !right {
                push(kq, kp, &pts, &mut out, &mut order);
            }
            continue;
        }
        if left == right {
            continue;
        }
        if left {
            push(kq, kp, &pts, &mut out, &mut order);
        } else {
            push(kp, kq, &pts, &mut out, &mut order);
        }
    }
    let mut loops: Vec<Vec<[f64; 2]>> = Vec::new();
    for start in order {
        let count = out.get(start).map_or(0, Vec::len);
        for e0 in 0..count {
            if out.get(start).and_then(|l| l.get(e0)).map_or(true, |e| e.used) {
                continue;
            }
            let mut loop_nodes: Vec<usize> = vec![start];
            let mut cur = start;
            let mut e: Option<(usize, usize)> = Some((start, e0));
            let mut guard: u32 = 0;
            let mut closed = false;
            loop {
                let Some((from, idx)) = e else { break };
                let Some((at, edge_used)) = out.get(from).and_then(|l| l.get(idx)).map(|e| (e.to, e.used)) else { break };
                if edge_used {
                    break;
                }
                if guard >= 100000 {
                    break;
                }
                guard += 1;
                if let Some(edge_mut) = out.get_mut(from).and_then(|l| l.get_mut(idx)) {
                    edge_mut.used = true;
                }
                if at == start {
                    closed = true;
                    break;
                }
                loop_nodes.push(at);
                let pcur = pts.get(cur).copied().unwrap_or([0.0, 0.0]);
                let pat = pts.get(at).copied().unwrap_or([0.0, 0.0]);
                let back = (pcur[1] - pat[1]).atan2(pcur[0] - pat[0]);
                let mut best: Option<usize> = None;
                let mut best_a = f64::INFINITY;
                if let Some(list) = out.get(at) {
                    for (ci, c) in list.iter().enumerate() {
                        if c.used {
                            continue;
                        }
                        let mut a = back - c.ang;
                        while a <= 1e-9 {
                            a += 2.0 * std::f64::consts::PI;
                        }
                        while a > 2.0 * std::f64::consts::PI + 1e-9 {
                            a -= 2.0 * std::f64::consts::PI;
                        }
                        if a < best_a {
                            best_a = a;
                            best = Some(ci);
                        }
                    }
                }
                cur = at;
                e = best.map(|ci| (at, ci));
            }
            if loop_nodes.len() >= 3 && closed {
                let mut pts_loop: Vec<[f64; 2]> = loop_nodes.iter().filter_map(|k| pts.get(*k).copied()).collect();
                if edges.len() > wall_edges {
                    pts_loop = unspur(pts_loop);
                }
                loops.push(clean(pts_loop));
            }
        }
    }
    let mut rooms: Vec<Room> = Vec::new();
    let mut islands: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut outlines: Vec<Outline> = Vec::new();
    for l in loops {
        if l.len() < 3 {
            continue;
        }
        let a = area(&l);
        if a > 1.0 {
            rooms.push(Room {
                centroid: centroid(&l),
                perimeter: perim(&l),
                poly: l,
                holes: Vec::new(),
                area: a,
            });
        } else if a < -1.0 {
            islands.push(l);
        }
    }
    for l in islands {
        let mut hosts: Vec<usize> = Vec::new();
        if let (Some(first), Some(r0)) = (l.first(), rooms.first()) {
            let _ = r0;
            for (ri, r) in rooms.iter().enumerate() {
                if in_poly(first[0], first[1], &r.poly) {
                    hosts.push(ri);
                }
            }
        }
        hosts.sort_by(|a, b| {
            rooms
                .get(*a)
                .map_or(0.0, |r| r.area)
                .partial_cmp(&rooms.get(*b).map_or(0.0, |r| r.area))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let host = hosts.first().copied();
        let mut rev = l.clone();
        rev.reverse();
        if let Some(hi) = host {
            if area(&l).abs() < rooms.get(hi).map_or(0.0, |r| r.area) {
                if let Some(r) = rooms.get_mut(hi) {
                    r.holes.push(rev);
                }
                continue;
            }
        }
        outlines.push(Outline {
            area: area(&rev),
            perimeter: perim(&rev),
            poly: rev,
        });
    }
    for r in &mut rooms {
        if r.holes.is_empty() {
            continue;
        }
        let ha: f64 = r.holes.iter().map(|h| area(h)).sum();
        let hp: f64 = r.holes.iter().map(|h| perim(h)).sum();
        r.area -= ha;
        r.perimeter += hp;
    }
    rooms.sort_by(|a, b| {
        let dy = a.centroid[1].partial_cmp(&b.centroid[1]).unwrap_or(std::cmp::Ordering::Equal);
        if dy == std::cmp::Ordering::Equal {
            a.centroid[0].partial_cmp(&b.centroid[0]).unwrap_or(std::cmp::Ordering::Equal)
        } else {
            dy
        }
    });
    PlanLoops { rooms, outlines }
}

/// `loopAt(loops, p)`: the smallest room containing `p` (not inside one of its holes).
pub fn loop_at(loops: &[Room], p: [f64; 2]) -> Option<&Room> {
    let mut cands: Vec<&Room> = loops
        .iter()
        .filter(|l| in_poly(p[0], p[1], &l.poly) && !l.holes.iter().any(|h| in_poly(p[0], p[1], h)))
        .collect();
    cands.sort_by(|a, b| a.area.abs().partial_cmp(&b.area.abs()).unwrap_or(std::cmp::Ordering::Equal));
    cands.first().copied()
}

/// `loopAt(outlines, p)`: the smallest outline containing `p`.
pub fn outline_at(outlines: &[Outline], p: [f64; 2]) -> Option<&Outline> {
    let mut cands: Vec<&Outline> = outlines.iter().filter(|l| in_poly(p[0], p[1], &l.poly)).collect();
    cands.sort_by(|a, b| a.area.abs().partial_cmp(&b.area.abs()).unwrap_or(std::cmp::Ordering::Equal));
    cands.first().copied()
}

/// `ceilingLoop(c, L)`: the loop a ceiling covers (by room, by building, or by its own outline).
pub fn ceiling_loop(c: &CeilingSpec, l: &PlanLoops) -> Option<Room> {
    if c.mode == "outline" {
        if c.points.len() < 3 {
            return None;
        }
        return Some(Room {
            area: area(&c.points).abs(),
            perimeter: perim(&c.points),
            centroid: centroid(&c.points),
            poly: c.points.clone(),
            holes: Vec::new(),
        });
    }
    if c.mode == "building" {
        return outline_at(&l.outlines, c.seed).map(|o| Room {
            poly: o.poly.clone(),
            holes: Vec::new(),
            area: o.area,
            perimeter: o.perimeter,
            centroid: centroid(&o.poly),
        });
    }
    loop_at(&l.rooms, c.seed).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<[f64; 2]> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    fn test_building() -> Vec<Vec<[f64; 2]>> {
        vec![
            rect(0.0, 0.0, 10000.0, 200.0),
            rect(0.0, 7800.0, 10000.0, 8000.0),
            rect(0.0, 0.0, 200.0, 8000.0),
            rect(9800.0, 0.0, 10000.0, 8000.0),
            rect(5000.0, 200.0, 5200.0, 7800.0),
            rect(1000.0, 1000.0, 1400.0, 1400.0),
        ]
    }

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn rooms_plan_loops_rooms_holes_outlines() {
        // Node oracle values from app/model-rooms.js (2026-12-20).
        let p = plan_loops(&test_building(), 1e-3, &[]);
        assert_eq!(p.rooms.len(), 2);
        assert_eq!(p.outlines.len(), 1);
        let r0 = &p.rooms[0];
        assert_eq!(r0.poly, vec![[200.0, 200.0], [5000.0, 200.0], [5000.0, 7800.0], [200.0, 7800.0]]);
        assert_eq!((r0.area, r0.perimeter, r0.centroid), (36320000.0, 26400.0, [2600.0, 4000.0]));
        assert_eq!(r0.holes.len(), 1);
        assert_eq!(r0.holes[0], vec![[1400.0, 1400.0], [1000.0, 1400.0], [1000.0, 1000.0], [1400.0, 1000.0]]);
        let r1 = &p.rooms[1];
        assert_eq!(r1.poly, vec![[5200.0, 200.0], [9800.0, 200.0], [9800.0, 7800.0], [5200.0, 7800.0]]);
        assert_eq!((r1.area, r1.perimeter, r1.centroid), (34960000.0, 24400.0, [7500.0, 4000.0]));
        assert!(r1.holes.is_empty());
        let o = &p.outlines[0];
        assert_eq!(o.poly, vec![[10000.0, 0.0], [10000.0, 8000.0], [0.0, 8000.0], [0.0, 0.0]]);
        assert_eq!((o.area, o.perimeter), (80000000.0, 36000.0));

        // loopAt (holes excluded), outline lookup.
        assert_eq!(loop_at(&p.rooms, [3000.0, 3000.0]).map(|r| r.area), Some(36320000.0));
        assert!(loop_at(&p.rooms, [1100.0, 1100.0]).is_none());
        assert_eq!(loop_at(&p.rooms, [7000.0, 3000.0]).map(|r| r.area), Some(34960000.0));
        assert_eq!(outline_at(&p.outlines, [100.0, 100.0]).map(|r| r.area), Some(80000000.0));

        // area / perim / centroid / labelPoint / inPoly.
        let sq = rect(0.0, 0.0, 10.0, 10.0);
        assert_eq!(area(&sq), 100.0);
        assert_eq!(perim(&sq), 40.0);
        assert_eq!(centroid(&sq), [5.0, 5.0]);
        assert_eq!(centroid(&rect(0.0, 0.0, 5.0, 5.0)), [2.5, 2.5]);
        assert_eq!(label_point(&sq), [5.0, 5.0]);
        let u = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [7.0, 10.0], [7.0, 3.0], [3.0, 3.0], [3.0, 10.0], [0.0, 10.0]];
        assert!(approx(label_point(&u)[0], 1.5) && approx(label_point(&u)[1], 4.416666666666667));
        assert_eq!(centroid(&u), [5.0, 4.416666666666667]);
        assert!(in_poly(5.0, 2.0, &u));
        let l = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [4.0, 4.0], [4.0, 10.0], [0.0, 10.0]];
        assert_eq!(label_point(&l), [3.875, 3.875]);
        assert_eq!(centroid(&l), [3.875, 3.875]);

        // ceilingLoop (room, building, outline, empty outline).
        let spec = |mode: &str, seed: [f64; 2], points: Vec<[f64; 2]>| CeilingSpec { mode: mode.into(), seed, points };
        assert_eq!(ceiling_loop(&spec("room", [3000.0, 7000.0], vec![]), &p).map(|r| r.area), Some(36320000.0));
        assert_eq!(ceiling_loop(&spec("building", [100.0, 100.0], vec![]), &p).map(|r| r.area), Some(80000000.0));
        assert_eq!(ceiling_loop(&spec("outline", [0.0, 0.0], rect(0.0, 0.0, 5.0, 5.0)), &p).map(|r| r.area), Some(25.0));
        assert!(ceiling_loop(&spec("outline", [0.0, 0.0], vec![]), &p).is_none());
    }

    #[test]
    fn rooms_separators_and_line_loops() {
        // Node oracle values from app/model-rooms.js (2026-12-20).
        let wall_only = vec![
            rect(0.0, 0.0, 10000.0, 200.0),
            rect(0.0, 7800.0, 10000.0, 8000.0),
            rect(0.0, 0.0, 200.0, 8000.0),
            rect(9800.0, 0.0, 10000.0, 8000.0),
        ];
        let p2 = plan_loops(&wall_only, 1e-3, &[[[5000.0, 200.0], [5000.0, 7800.0]], [[5000.0, 200.0], [5000.0, 100.0]]]);
        assert_eq!(p2.rooms.len(), 2);
        assert_eq!(p2.outlines.len(), 1);
        assert_eq!(p2.rooms[0].area, 36480000.0);
        assert_eq!(p2.rooms[0].centroid, [2600.0, 4000.0]);
        assert_eq!(p2.rooms[0].poly, vec![[5000.0, 200.0], [5000.0, 7800.0], [200.0, 7800.0], [200.0, 200.0]]);
        assert_eq!(p2.rooms[1].area, 36480000.0);
        assert_eq!(p2.rooms[1].centroid, [7400.0, 4000.0]);
        assert_eq!(p2.rooms[1].poly, vec![[5000.0, 200.0], [9800.0, 200.0], [9800.0, 7800.0], [5000.0, 7800.0]]);

        let p3 = plan_loops(
            &[],
            1e-3,
            &[
                [[0.0, 0.0], [10.0, 0.0]],
                [[10.0, 0.0], [10.0, 10.0]],
                [[10.0, 10.0], [0.0, 10.0]],
                [[0.0, 10.0], [0.0, 0.0]],
                [[20.0, 20.0], [30.0, 20.0]],
            ],
        );
        assert_eq!(p3.rooms.len(), 1);
        assert_eq!(p3.rooms[0].area, 100.0);
        assert_eq!(p3.rooms[0].poly, vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
        assert_eq!(p3.outlines.len(), 1);
    }
}
