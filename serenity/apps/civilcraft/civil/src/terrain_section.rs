//! terrain-section.js — a section cut from a TIN along any polyline (0.8 SU.957 river sections; shared with SU.914 free
//! sections). Exact: a vertex wherever the line crosses a triangle edge, at the line's own vertices and its ends.

use crate::geo::P2;
use crate::js::{J, JsMath, hypot};
use crate::sections::OZ;
use crate::tin::Surface;
use serde_json::{Value, json};

const EPS: f64 = 1e-12;

/// `lineLength(line)`.
pub fn line_length(line: &[P2]) -> f64 {
    let mut l = 0.0;
    for w in line.windows(2) {
        if let [a, b] = w {
            l += hypot(b.x - a.x, b.y - a.y);
        }
    }
    l
}

/// `pointAt(line, d)` → `{ x, y, dir }`.
pub fn point_at(line: &[P2], d: f64) -> Value {
    let mut acc = 0.0;
    for i in 1..line.len() {
        let (Some(p), Some(q)) = (line.get(i - 1), line.get(i)) else { continue };
        let l = hypot(q.x - p.x, q.y - p.y);
        if l <= 0.0 {
            continue;
        }
        if d <= acc + l || i == line.len() - 1 {
            let u = ((d - acc) / l).clamp(0.0, 1.0);
            return json!({ "x": p.x + (q.x - p.x) * u, "y": p.y + (q.y - p.y) * u, "dir": (q.y - p.y).jatan2(q.x - p.x) });
        }
        acc += l;
    }
    let p = line.first().copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
    json!({ "x": p.x, "y": p.y, "dir": 0.0 })
}

/// `locateOn(line, p)` → `{ d, off, x, y, dir }` | null.
pub fn locate_on(line: &[P2], p: P2) -> Option<Value> {
    let mut best: Option<(f64, f64, f64, f64, f64, f64)> = None;
    let mut acc = 0.0;
    for i in 1..line.len() {
        let (Some(a), Some(b)) = (line.get(i - 1), line.get(i)) else { continue };
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let l2 = dx * dx + dy * dy;
        let l = l2.sqrt();
        if l2 <= 0.0 {
            continue;
        }
        let u = (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0);
        let x = a.x + dx * u;
        let y = a.y + dy * u;
        let dist = hypot(p.x - x, p.y - y);
        if best.is_none_or(|(_, _, _, _, _, bd)| dist < bd - 1e-12) {
            let cross = dx * (p.y - a.y) - dy * (p.x - a.x);
            best = Some((acc + u * l, if cross > 0.0 { -dist } else { dist }, x, y, dy.atan2(dx), dist));
        }
        acc += l;
    }
    best.map(|(d, off, x, y, dir, _)| json!({ "d": d, "off": off, "x": x, "y": y, "dir": dir }))
}

#[allow(clippy::too_many_arguments)]
fn seg_cross(px: f64, py: f64, rx: f64, ry: f64, qx: f64, qy: f64, sx: f64, sy: f64) -> Option<[f64; 2]> {
    let den = rx * sy - ry * sx;
    if den.abs() < 1e-15 {
        return None;
    }
    let t = ((qx - px) * sy - (qy - py) * sx) / den;
    let u = ((qx - px) * ry - (qy - py) * rx) / den;
    if (-EPS..=1.0 + EPS).contains(&t) && (-EPS..=1.0 + EPS).contains(&u) { Some([t.clamp(0.0, 1.0), u.clamp(0.0, 1.0)]) } else { None }
}

/// `crossing(a, b)` → `{ da, db, x, y }` | null: the first place polyline a crosses polyline b.
pub fn crossing(a: &[P2], b: &[P2]) -> Option<Value> {
    let mut acc_a = 0.0;
    for i in 1..a.len() {
        let (Some(p), Some(q)) = (a.get(i - 1), a.get(i)) else { continue };
        let la = hypot(q.x - p.x, q.y - p.y);
        let mut acc_b = 0.0;
        let mut hit: Option<(f64, f64, f64, f64, f64)> = None;
        for j in 1..b.len() {
            let (Some(r), Some(s)) = (b.get(j - 1), b.get(j)) else { continue };
            let lb = hypot(s.x - r.x, s.y - r.y);
            if let Some(c) = seg_cross(p.x, p.y, q.x - p.x, q.y - p.y, r.x, r.y, s.x - r.x, s.y - r.y)
                && hit.is_none_or(|(t, _, _, _, _)| c[0] < t)
            {
                hit = Some((c[0], acc_a + c[0] * la, acc_b + c[1] * lb, p.x + (q.x - p.x) * c[0], p.y + (q.y - p.y) * c[0]));
            }
            acc_b += lb;
        }
        if let Some((_, da, db, x, y)) = hit {
            return Some(json!({ "da": da, "db": db, "x": x, "y": y }));
        }
        acc_a += la;
    }
    None
}

/// `squareAcross(line, d, left, right)` → [p, q].
pub fn square_across(line: &[P2], d: f64, left: f64, right: f64) -> [P2; 2] {
    let p = point_at(line, d);
    let dir = p.get("dir").and_then(Value::as_f64).unwrap_or(0.0);
    let (px, py) = (p.get("x").and_then(Value::as_f64).unwrap_or(0.0), p.get("y").and_then(Value::as_f64).unwrap_or(0.0));
    let rx = dir.jsin();
    let ry = -dir.jcos();
    [P2 { x: px - rx * left, y: py - ry * left }, P2 { x: px + rx * right, y: py + ry * right }]
}

#[allow(clippy::too_many_arguments)]
fn seg_hits_box(ax: f64, ay: f64, bx: f64, by: f64, x0: f64, y0: f64, x1: f64, y1: f64) -> bool {
    let mut t0 = 0.0;
    let mut t1 = 1.0;
    let dx = bx - ax;
    let dy = by - ay;
    for [p, q] in [[-dx, ax - x0], [dx, x1 - ax], [-dy, ay - y0], [dy, y1 - ay]] {
        if p == 0.0 {
            if q < 0.0 {
                return false;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            if r > t1 {
                return false;
            }
            if r > t0 {
                t0 = r;
            }
        } else {
            if r < t0 {
                return false;
            }
            if r < t1 {
                t1 = r;
            }
        }
    }
    true
}

/// Local-coordinate parameters t where the segment a→b crosses triangle edges.
fn edge_params(s: &Surface, ax: f64, ay: f64, bx: f64, by: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let g = s.grid();
    let clamp_i = |v: f64, n: usize| -> f64 { v.floor().clamp(0.0, (n.saturating_sub(1)) as f64) };
    let (x0, x1) = (ax.min(bx), ax.max(bx));
    let (y0, y1) = (ay.min(by), ay.max(by));
    if x1 < g.b.min_x || x0 > g.b.max_x || y1 < g.b.min_y || y0 > g.b.max_y {
        return out;
    }
    let i0 = crate::js::usize_of(clamp_i((x0 - g.b.min_x) / g.cw, g.nx)).unwrap_or(0);
    let i1 = crate::js::usize_of(clamp_i((x1 - g.b.min_x) / g.cw, g.nx)).unwrap_or(0);
    let j0 = crate::js::usize_of(clamp_i((y0 - g.b.min_y) / g.ch, g.ny)).unwrap_or(0);
    let j1 = crate::js::usize_of(clamp_i((y1 - g.b.min_y) / g.ch, g.ny)).unwrap_or(0);
    let dx = bx - ax;
    let dy = by - ay;
    let mut seen: std::collections::HashSet<u32> = std::collections::HashSet::new();
    for j in j0..=j1 {
        for i in i0..=i1 {
            let cx0 = g.b.min_x + i as f64 * g.cw;
            let cy0 = g.b.min_y + j as f64 * g.ch;
            if !seg_hits_box(ax, ay, bx, by, cx0, cy0, cx0 + g.cw, cy0 + g.ch) {
                continue;
            }
            let k = j * g.nx + i;
            let (Some(&s0), Some(&s1)) = (g.start.get(k), g.start.get(k + 1)) else { continue };
            for slot in s0..s1 {
                let Some(&tri) = g.items.get(slot as usize) else { continue };
                if !seen.insert(tri) {
                    continue;
                }
                for e in 0..3 {
                    let Some(&p) = s.tris.as_vec().get(3 * tri as usize + e) else { continue };
                    let Some(&q) = s.tris.as_vec().get(3 * tri as usize + (e + 1) % 3) else { continue };
                    let (px, py) = (s.x.g(p as usize), s.y.g(p as usize));
                    let (qx, qy) = (s.x.g(q as usize), s.y.g(q as usize));
                    if let Some(c) = seg_cross(ax, ay, dx, dy, px, py, qx - px, qy - py) {
                        out.push(c[0]);
                    }
                }
            }
        }
    }
    out
}

/// A point of a section cut: `{ d, o, x, y, z, k }`.
#[derive(Clone, Copy, Debug)]
pub struct SecPt {
    pub d: f64,
    pub o: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub k: &'static str,
}
impl J for SecPt {
    fn j(&self) -> Value {
        json!({ "d": self.d, "o": self.o, "x": self.x, "y": self.y, "z": self.z, "k": self.k })
    }
}

/// The result of `cutSection`.
#[derive(Clone, Debug)]
pub struct CutSection {
    pub length: f64,
    pub origin: f64,
    pub runs: Vec<Vec<SecPt>>,
    pub breaks: usize,
}
impl J for CutSection {
    fn j(&self) -> Value {
        json!({ "length": self.length, "origin": self.origin,
            "runs": self.runs.iter().map(|r| r.iter().map(|p| p.j()).collect::<Vec<_>>()).collect::<Vec<_>>(), "breaks": self.breaks })
    }
}

/// `cutSection(surface, line, { origin })`.
pub fn cut_section(s: &Surface, line: &[P2], origin: f64) -> CutSection {
    let length = line_length(line);
    let mut res = CutSection { length, origin, runs: Vec::new(), breaks: 0 };
    if line.len() < 2 || !(length > 0.0) {
        return res;
    }
    let (ox, oy) = (s.ox, s.oy);
    struct Cand {
        d: f64,
        x: f64,
        y: f64,
        k: &'static str,
    }
    let mut cand: Vec<Cand> = Vec::new();
    let mut acc = 0.0;
    for i in 1..line.len() {
        let (Some(a), Some(b)) = (line.get(i - 1), line.get(i)) else { continue };
        let l = hypot(b.x - a.x, b.y - a.y);
        if !(l > 0.0) {
            continue;
        }
        cand.push(Cand { d: acc, x: a.x, y: a.y, k: if i == 1 { "end" } else { "vertex" } });
        for t in edge_params(s, a.x - ox, a.y - oy, b.x - ox, b.y - oy) {
            if t <= EPS || t >= 1.0 - EPS {
                continue;
            }
            cand.push(Cand { d: acc + t * l, x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, k: "edge" });
        }
        acc += l;
    }
    let last = line.last().copied().unwrap_or(P2 { x: 0.0, y: 0.0 });
    cand.push(Cand { d: length, x: last.x, y: last.y, k: "end" });
    cand.sort_by(|u, v| u.d.partial_cmp(&v.d).unwrap_or(std::cmp::Ordering::Equal));
    let tol = (1e-9 * length).max(1e-12);
    let mut run: Option<usize> = None;
    let mut prev = f64::NEG_INFINITY;
    for c in cand {
        if c.d - prev < tol {
            if let Some(ri) = run
                && let Some(r) = res.runs.get_mut(ri)
                && let Some(last) = r.last_mut()
                && c.k != "edge"
            {
                last.k = if last.k == "end" || c.k == "end" { "end" } else { "vertex" };
            }
            continue;
        }
        prev = c.d;
        match s.elevation_at(c.x, c.y, 1e-7) {
            None => {
                run = None;
                continue;
            }
            Some(z) => {
                let ri = match run {
                    Some(ri) => ri,
                    None => {
                        res.runs.push(Vec::new());
                        run = Some(res.runs.len() - 1);
                        res.runs.len() - 1
                    }
                };
                if let Some(r) = res.runs.get_mut(ri) {
                    r.push(SecPt { d: c.d, o: c.d - origin, x: c.x, y: c.y, z, k: c.k });
                }
                if c.k == "edge" {
                    res.breaks += 1;
                }
            }
        }
    }
    res.runs.retain(|r| r.len() >= 2);
    res
}

/// `zAt(runs, o)`: linear between the section's points (runs of `{o, z}`).
pub fn z_at(runs: &[Vec<OZ>], o: f64) -> Option<f64> {
    for r in runs {
        let (Some(first), Some(last)) = (r.first(), r.last()) else { continue };
        if o < first.o - 1e-9 || o > last.o + 1e-9 {
            continue;
        }
        for w in r.windows(2) {
            let [p, q] = w else { continue };
            if o <= q.o + 1e-9 {
                let d = q.o - p.o;
                return Some(if d > 0.0 { p.z + ((q.z - p.z) * (o - p.o)) / d } else { q.z });
            }
        }
    }
    None
}

/// `lowest(runs)` → `{ o, z }` | null.
pub fn lowest(runs: &[Vec<OZ>]) -> Option<Value> {
    let mut best: Option<(f64, f64)> = None;
    for r in runs {
        for p in r {
            if best.is_none_or(|(_, z)| p.z < z) {
                best = Some((p.o, p.z));
            }
        }
    }
    best.map(|(o, z)| json!({ "o": o, "z": z }))
}

/// `flatten(runs)`.
pub fn flatten(runs: &[Vec<OZ>]) -> Vec<OZ> {
    runs.iter().flatten().copied().collect()
}
