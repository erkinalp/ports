//! Underfloor heating loop geometry (`app/mep/ufh-geom.js`, FX.889). Pure: no IFC, no DOM; millimeters, in the
//! MANIFOLD'S OWN plan axes: u (x) along its bars, v (y) out from its wall, z above the level.
//!
//! This module is the geometry core the planner stands on:
//!
//! - [`in_poly`], [`seg_dist`] / [`edge_dist`], [`poly_area`], [`room_area`], [`box_of`], [`rect_seg_dist`],
//!   [`clip_band`] / [`band_area`]: the plane and the quick area test.
//! - [`tidy_path`]: drop repeated points and points in the middle of a straight line.
//! - [`bends_of`] / [`fillet_path`]: the corners of a path with their arcs (tangent points, centre, midpoint, angle) and
//!   the path with a straight leg joined by an arc of the bend radius — with what is wrong (a leg too short for its two
//!   tangents, a turn back on itself) so nothing is returned half made.
//! - [`path_clash`]: whether two tessellated paths come closer than a distance (a path against itself leaves its own
//!   neighbours along the pipe out).
//!
//! - [`plan_ufh`]: the planner, on top of them — the grid of free cells in front of the manifold, the flood from the
//!   manifold, the planar order of the leads' ends, the heap route search with a minimum straight run, the lead
//!   offsets, the feature lines and 2 × 2 blocks, the coil's tree (meander / spiral) and its closed walk, the lead
//!   turned into its coil, and the retry loop with the `mep.ufh.err.*` refusals.

/// mm between lead pipes
pub const LEAD: f64 = 50.0;
/// a supply / return pair takes one cell
pub const CELL: f64 = 2.0 * LEAD;
/// how far in front of a coil's edge a lead may turn into it
pub const JOIN: [f64; 2] = [60.0, 330.0];

/// A room (or a target area): its outline and holes (plan mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UfhArea {
    pub id: String,
    pub poly: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
}

/// `inPoly(x, y, p)`: whether the point is inside the polygon.
pub fn in_poly(x: f64, y: f64, p: &[[f64; 2]]) -> bool {
    let mut c = false;
    let n = p.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let a = p[i];
        let b = p[j];
        if ((a[1] > y) != (b[1] > y)) && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

/// Distance from (x, y) to the segment a–b.
pub fn seg_dist(x: f64, y: f64, a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l = dx * dx + dy * dy;
    let t = if l != 0.0 { crate::js::max(0.0, crate::js::min(1.0, ((x - a[0]) * dx + (y - a[1]) * dy) / l)) } else { 0.0 };
    (x - a[0] - dx * t).hypot(y - a[1] - dy * t)
}

/// Distance from (x, y) to the nearest edge of the polygon.
pub fn edge_dist(x: f64, y: f64, p: &[[f64; 2]]) -> f64 {
    let mut d = f64::INFINITY;
    let n = p.len();
    for i in 0..n {
        d = crate::js::min(d, seg_dist(x, y, p[i], p[(i + 1) % n]));
    }
    d
}

/// `polyArea(p)`: the signed area of a polygon ({x, y} pairs).
pub fn poly_area(p: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = p.len();
    for i in 0..n {
        let a = p[i];
        let b = p[(i + 1) % n];
        s += a[0] * b[1] - a[1] * b[0];
    }
    s / 2.0
}

/// `roomArea(r)`: the outline's area less its holes'.
pub fn room_area(r: &UfhArea) -> f64 {
    poly_area(&r.poly).abs() - r.holes.iter().map(|h| poly_area(h).abs()).sum::<f64>()
}

/// `boxOf(pts)`: [min x, min y, max x, max y].
pub fn box_of(pts: impl IntoIterator<Item = [f64; 2]>) -> [f64; 4] {
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for q in pts {
        b[0] = crate::js::min(b[0], q[0]);
        b[1] = crate::js::min(b[1], q[1]);
        b[2] = crate::js::max(b[2], q[0]);
        b[3] = crate::js::max(b[3], q[1]);
    }
    b
}

/// Distance from an axis rectangle [x0, y0, x1, y1] to the segment ab (0 when they meet).
pub fn rect_seg_dist(r: [f64; 4], a: [f64; 2], b: [f64; 2]) -> f64 {
    // clip the segment to the rectangle: any piece left = they meet
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    let mut out = false;
    let d = [b[0] - a[0], b[1] - a[1]];
    for (p, q) in [(-d[0], a[0] - r[0]), (d[0], r[2] - a[0]), (-d[1], a[1] - r[1]), (d[1], r[3] - a[1])] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                out = true;
            }
        } else {
            let t = q / p;
            if p < 0.0 {
                t0 = crate::js::max(t0, t);
            } else {
                t1 = crate::js::min(t1, t);
            }
        }
    }
    if !out && t0 <= t1 {
        return 0.0;
    }
    let pr = |x: f64, y: f64| crate::js::max(r[0] - x, 0.0).max(x - r[2]).hypot(crate::js::max(r[1] - y, 0.0).max(y - r[3]));
    crate::js::min(
        crate::js::min(pr(a[0], a[1]), pr(b[0], b[1])),
        crate::js::min(
            crate::js::min(seg_dist(r[0], r[1], a, b), seg_dist(r[2], r[1], a, b)),
            crate::js::min(seg_dist(r[2], r[3], a, b), seg_dist(r[0], r[3], a, b)),
        ),
    )
}

/// Clip a polygon to lo ≤ coordinate[axis] ≤ hi (for areas).
pub fn clip_band(p: &[[f64; 2]], axis: usize, lo: f64, hi: f64) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = p.to_vec();
    for (limit, sign) in [(lo, 1.0_f64), (hi, -1.0_f64)] {
        let mut next: Vec<[f64; 2]> = Vec::new();
        let n = out.len();
        for i in 0..n {
            let a = out[i];
            let b = out[(i + 1) % n];
            let ia = sign * (a[axis] - limit) >= 0.0;
            let ib = sign * (b[axis] - limit) >= 0.0;
            if ia {
                next.push(a);
            }
            if ia != ib {
                let t = (limit - a[axis]) / (b[axis] - a[axis]);
                next.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            }
        }
        out = next;
        if out.is_empty() {
            break;
        }
    }
    out
}

/// `bandArea(room, axis, lo, hi)`: the room's area within a band, holes taken off.
pub fn band_area(room: &UfhArea, axis: usize, lo: f64, hi: f64) -> f64 {
    poly_area(&clip_band(&room.poly, axis, lo, hi)).abs()
        - room.holes.iter().map(|h| poly_area(&clip_band(h, axis, lo, hi)).abs()).sum::<f64>()
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul3(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn len3(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
fn unit3(a: [f64; 3]) -> [f64; 3] {
    let l = len3(a);
    mul3(a, 1.0 / if l == 0.0 { 1.0 } else { l })
}

/// `tidyPath(points)`: drop repeated points and points in the middle of a straight line.
pub fn tidy_path(points: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = Vec::new();
    for &p in points {
        if let Some(&a) = out.last() {
            if len3(sub3(p, a)) < 0.5 {
                continue;
            }
            if let Some(&b) = out.get(out.len().wrapping_sub(2)) {
                let u = unit3(sub3(a, b));
                let v = unit3(sub3(p, a));
                if dot3(u, v) > 1.0 - 1e-9 {
                    out.pop();
                }
            }
        }
        out.push(p);
    }
    out
}

/// A corner of a path with its arc (the bend at points[i]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bend {
    pub i: usize,
    pub p0: [f64; 3],
    pub p1: [f64; 3],
    pub mid: [f64; 3],
    pub center: [f64; 3],
    pub n: [f64; 3],
    pub d1: [f64; 3],
    pub angle: f64,
    pub t: f64,
}

/// What is wrong with a path's bends: a turn back on itself (`back`), or a leg too short for its two tangents (`leg`,
/// `have`, `need`), and where.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Short {
    pub back: bool,
    pub leg: Option<usize>,
    pub at: Option<[f64; 3]>,
    pub have: f64,
    pub need: f64,
}

/// `bendsOf(points, radius)`: the corners of a path with their arcs and whether every leg holds its two tangents.
pub fn bends_of(points: &[[f64; 3]], radius: f64) -> (Vec<Bend>, Option<Short>) {
    let mut bends: Vec<Bend> = Vec::new();
    let mut short: Option<Short> = None;
    let mut t: Vec<f64> = vec![0.0; points.len()];
    for i in 1..points.len().saturating_sub(1) {
        let d1 = unit3(sub3(points[i], points[i - 1]));
        let d2 = unit3(sub3(points[i + 1], points[i]));
        let c = crate::js::max(-1.0, crate::js::min(1.0, dot3(d1, d2)));
        let th = c.acos();
        if th < 1e-4 {
            continue;
        }
        if th > std::f64::consts::PI * 0.97 {
            if short.is_none() {
                short = Some(Short { back: true, leg: None, at: Some(points[i]), have: 0.0, need: 0.0 });
            }
            continue;
        }
        let tt = radius * (th / 2.0).tan();
        let n = unit3(sub3(d2, mul3(d1, c)));
        t[i] = tt;
        let p0 = sub3(points[i], mul3(d1, tt));
        let p1 = add3(points[i], mul3(d2, tt));
        let center = add3(p0, mul3(n, radius));
        let mid = add3(add3(center, mul3(n, -radius * (th / 2.0).cos())), mul3(d1, radius * (th / 2.0).sin()));
        bends.push(Bend { i, p0, p1, mid, center, n, d1, angle: th, t: tt });
    }
    for i in 1..points.len() {
        let l = len3(sub3(points[i], points[i - 1]));
        if l + 0.05 < t[i - 1] + t[i] && short.is_none() {
            short = Some(Short { back: false, leg: Some(i - 1), at: Some(points[i]), have: l, need: t[i - 1] + t[i] });
        }
    }
    (bends, short)
}

/// One bend of a filleted path: its radius and angle.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FilletBend {
    pub radius: f64,
    pub angle: f64,
}

/// `filletPath`'s answer: the tessellated points, the path's length, the bends, whether every leg held its tangents, and
/// what was wrong when not.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FilletResult {
    pub pts: Vec<[f64; 3]>,
    pub length: f64,
    pub bends: Vec<FilletBend>,
    pub ok: bool,
    pub short: Option<Short>,
}

/// `filletPath(points, radius, step)`: straight legs joined by arcs of `radius`.
pub fn fillet_path(points: &[[f64; 3]], radius: f64, step: f64) -> FilletResult {
    let (bends, short) = bends_of(points, radius);
    let mut pts: Vec<[f64; 3]> = Vec::new();
    let mut length = 0.0_f64;
    let push = |pts: &mut Vec<[f64; 3]>, p: [f64; 3]| {
        if let Some(&l) = pts.last() {
            if len3(sub3(p, l)) > 0.05 {
                pts.push(p);
            }
        } else {
            pts.push(p);
        }
    };
    if let Some(&first) = points.first() {
        pts.push(first);
    }
    let mut from = points.first().copied().unwrap_or_default();
    for b in &bends {
        length += len3(sub3(b.p0, from));
        push(&mut pts, b.p0);
        let k = crate::js::max(2.0, (b.angle / step).ceil());
        let ki = k as usize;
        for j in 1..=ki {
            let a = b.angle * j as f64 / k;
            push(&mut pts, add3(add3(b.center, mul3(b.n, -radius * a.cos())), mul3(b.d1, radius * a.sin())));
        }
        length += radius * b.angle;
        from = b.p1;
    }
    let end = points.last().copied().unwrap_or_default();
    length += len3(sub3(end, from));
    push(&mut pts, end);
    FilletResult { pts, length, bends: bends.iter().map(|b| FilletBend { radius, angle: b.angle }).collect(), ok: short.is_none(), short }
}

fn clamp01(x: f64) -> f64 {
    crate::js::max(0.0, crate::js::min(1.0, x))
}

/// Shortest distance between two segments in space.
fn seg_seg(p1: [f64; 3], q1: [f64; 3], p2: [f64; 3], q2: [f64; 3]) -> f64 {
    let d1 = sub3(q1, p1);
    let d2 = sub3(q2, p2);
    let r = sub3(p1, p2);
    let (a, e) = (dot3(d1, d1), dot3(d2, d2));
    let f = dot3(d2, r);
    let c = dot3(d1, r);
    let b = dot3(d1, d2);
    let (mut s, mut t) = (0.0_f64, 0.0_f64);
    let den = a * e - b * b;
    if a > 1e-12 && e > 1e-12 {
        s = if den > 1e-9 { clamp01((b * f - c * e) / den) } else { 0.0 };
        t = (b * s + f) / e;
        if t < 0.0 {
            t = 0.0;
            s = clamp01(-c / a);
        } else if t > 1.0 {
            t = 1.0;
            s = clamp01((b - c) / a);
        }
    } else if a > 1e-12 {
        s = clamp01(-c / a);
    } else if e > 1e-12 {
        t = clamp01(f / e);
    }
    len3(sub3(add3(p1, mul3(d1, s)), add3(p2, mul3(d2, t))))
}

/// `pathClash(a, b, min)`: whether two tessellated paths come closer than `min` (b === a: itself — neighbours along the
/// pipe are left out, so only pieces far enough apart along it count).
pub fn path_clash(a: &[[f64; 3]], b: &[[f64; 3]], min: f64) -> bool {
    const G: f64 = 200.0;
    let same = a.as_ptr() == b.as_ptr() && a.len() == b.len();
    let mut along: Vec<f64> = vec![0.0; a.len()];
    for i in 1..a.len() {
        along[i] = along[i - 1] + len3(sub3(a[i], a[i - 1]));
    }
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = std::collections::HashMap::new();
    let keys = |p: [f64; 3], q: [f64; 3]| -> Vec<(i64, i64)> {
        let mut out = Vec::new();
        let x0 = ((crate::js::min(p[0], q[0]) - min) / G).floor() as i64;
        let x1 = ((crate::js::max(p[0], q[0]) + min) / G).floor() as i64;
        let y0 = ((crate::js::min(p[1], q[1]) - min) / G).floor() as i64;
        let y1 = ((crate::js::max(p[1], q[1]) + min) / G).floor() as i64;
        for x in x0..=x1 {
            for y in y0..=y1 {
                out.push((x, y));
            }
        }
        out
    };
    for i in 0..b.len().saturating_sub(1) {
        for k in keys(b[i], b[i + 1]) {
            grid.entry(k).or_default().push(i);
        }
    }
    for i in 0..a.len().saturating_sub(1) {
        for k in keys(a[i], a[i + 1]) {
            if let Some(list) = grid.get(&k) {
                for &j in list {
                    if same && (j <= i || along[j] - along[i + 1] < min * 2.0) {
                        continue;
                    }
                    if seg_seg(a[i], a[i + 1], b[j], b[j + 1]) < min {
                        return true;
                    }
                }
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------------------------------------------- the planner

use std::collections::{HashMap, HashSet};

/// A planner refusal: its language key and the numbers its message fills.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UfhErr {
    pub key: &'static str,
    pub fill: std::collections::BTreeMap<String, f64>,
}

fn fail(key: &'static str, fill: &[(&str, f64)]) -> UfhErr {
    UfhErr { key, fill: fill.iter().map(|(k, v)| ((*k).to_string(), *v)).collect() }
}

/// Where the pipes leave the manifold's drop and start to spread to their lanes (v).
pub fn fan_start(radius: f64, port: f64) -> f64 {
    port + 2.0 * radius + 10.0
}

/// One outlet's two port places (plan mm, the manifold's own axes, with z).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UfhPort {
    pub flow: [f64; 3],
    pub ret: [f64; 3],
}

/// The manifold the loops are planned from: its outlet count, its width, the outlets free, and where each free outlet's
/// flow and return ports are.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UfhManifold {
    pub count: usize,
    pub width: f64,
    pub free: Vec<usize>,
    pub ports: HashMap<usize, UfhPort>,
}

/// `planUfh(input)`: the whole input.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UfhInput {
    /// every enclosed area of the level (where lead pipes may run)
    pub rooms: Vec<UfhArea>,
    /// the areas to heat
    pub targets: Vec<UfhArea>,
    /// doorways and room separators: rectangles lead pipes may cross
    pub passages: Vec<Vec<[f64; 2]>>,
    /// columns, shafts, openings in the floor
    pub obstacles: Vec<Vec<[f64; 2]>>,
    /// wall outlines (used only with `open`)
    pub walls: Vec<Vec<[f64; 2]>>,
    /// the model has no enclosed area at all
    pub open: bool,
    /// pipes of loops already drawn
    pub blocked: Vec<Vec<[f64; 3]>>,
    pub manifold: UfhManifold,
    pub spacing: f64,
    pub clearance: f64,
    pub od: f64,
    pub radius: f64,
    pub max_length: f64,
    /// height above the level (None = 40)
    pub z: Option<f64>,
    /// "meander" | "spiral" (None = "meander")
    pub pattern: Option<String>,
    /// the JS time budget in milliseconds (None = 20000); see [`Budget`]
    pub budget: Option<f64>,
}

/// One planned loop.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UfhLoopOut {
    pub target: usize,
    pub outlet: usize,
    pub points: Vec<[f64; 3]>,
    pub length: f64,
    pub coil_length: f64,
    pub area: f64,
    pub gap: [f64; 2],
    pub covered: f64,
}

/// `planUfh`'s answer: the loops and the bend radius they were made with.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UfhPlan {
    pub loops: Vec<UfhLoopOut>,
    pub radius: f64,
}

/// The JS planner's `Date.now() + budget` wall-clock deadline, without a clock: one unit per attempt made and per
/// extra-loop search started, `budget / 5` units to begin with (20000 ms → 4000 units). The engine has no clock; in
/// practice a plan spends a handful of units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Budget {
    pub left: i64,
}

impl Budget {
    pub fn of(ms: Option<f64>) -> Budget {
        let ms = ms.unwrap_or(20000.0);
        let ms = if ms.is_finite() && ms > 0.0 { ms } else { 20000.0 };
        Budget { left: (ms / 5.0).floor() as i64 }
    }
    pub fn spend(&mut self) {
        self.left -= 1;
    }
    pub fn expired(&self) -> bool {
        self.left <= 0
    }
}

const DIRS: [[i64; 2]; 4] = [[0, 1], [1, 0], [0, -1], [-1, 0]]; // out, right, back, left

struct Grid {
    x0: f64,
    y0: f64,
    nx: i64,
    ny: i64,
    free: Vec<u8>,
}

impl Grid {
    fn center(&self, c: i64) -> [f64; 2] {
        let nx = self.nx as f64;
        let x = self.x0 + ((c as f64) % nx + 0.5) * CELL;
        let y = self.y0 + (((c as f64) / nx).floor() + 0.5) * CELL;
        [x, y]
    }
    fn at(&self, x: f64, y: f64) -> i64 {
        let i = ((x - self.x0) / CELL).floor() as i64;
        let j = ((y - self.y0) / CELL).floor() as i64;
        if i < 0 || j < 0 || i >= self.nx || j >= self.ny { -1 } else { j * self.nx + i }
    }
    fn ncells(&self) -> usize {
        (self.nx * self.ny) as usize
    }
    fn blocked(&self, free: &[u8], i: i64, j: i64) -> bool {
        i < 0 || j < 0 || i >= self.nx || j >= self.ny || free[(j * self.nx + i) as usize] == 0
    }
}

fn make_grid(inp: &UfhInput, start_shift: f64) -> Result<Grid, UfhErr> {
    let (manifold, clearance) = (&inp.manifold, inp.clearance);
    let mut all: Vec<[f64; 2]> = Vec::new();
    for r in &inp.rooms {
        all.extend(r.poly.iter().copied());
    }
    for r in &inp.targets {
        all.extend(r.poly.iter().copied());
    }
    for p in &inp.passages {
        all.extend(p.iter().copied());
    }
    all.push([-manifold.width / 2.0 - 1000.0, 0.0]);
    all.push([manifold.width / 2.0 + 1000.0, 1200.0]);
    let bb = box_of(all);
    let phase = (-(manifold.count as f64 * CELL) / 2.0) + start_shift * CELL;
    let x0 = phase + (((bb[0] - phase) / CELL) - 1.0).floor() * CELL;
    let y0 = (bb[1] / CELL - 1.0).floor() * CELL;
    let nx = ((bb[2] - x0) / CELL).ceil() as i64 + 2;
    let ny = ((bb[3] - y0) / CELL).ceil() as i64 + 2;
    if nx * ny > 400000 {
        return Err(fail("mep.ufh.err.big", &[]));
    }
    let ncells = (nx * ny) as usize;
    let mut g = Grid { x0, y0, nx, ny, free: vec![0u8; ncells] };
    let keep = clearance + LEAD / 2.0 - 1.0;
    let rooms_box: Vec<[f64; 4]> = inp.rooms.iter().map(|r| box_of(r.poly.iter().copied())).collect();
    let in_room = |x: f64, y: f64| -> bool {
        inp.rooms.iter().enumerate().any(|(i, r)| {
            let b = rooms_box[i];
            x > b[0]
                && x < b[2]
                && y > b[1]
                && y < b[3]
                && in_poly(x, y, &r.poly)
                && !r.holes.iter().any(|h| in_poly(x, y, h) || edge_dist(x, y, h) < keep)
                && edge_dist(x, y, &r.poly) >= keep
        })
    };
    // a model with no closed rooms at all (inp.open): a manifold outside the drawn outline may reach it anywhere not in
    // or against a wall. With rooms, never: a manifold turned to face outdoors must not send pipes round the outside of
    // the building.
    let open = inp.open && !in_room(0.0, 550.0);
    let wide: Option<[f64; 4]> = if open {
        let mut pts: Vec<[f64; 2]> = Vec::new();
        for r in &inp.targets {
            pts.extend(r.poly.iter().copied());
        }
        pts.push([-manifold.width, 0.0]);
        pts.push([manifold.width, 1200.0]);
        Some(box_of(pts))
    } else {
        None
    };
    for c in 0..nx * ny {
        let [x, y] = g.center(c);
        let mut ok = in_room(x, y) || inp.passages.iter().any(|p| in_poly(x, y, p));
        if !ok
            && open
            && let Some(w) = wide
            && x > w[0] - 1000.0
            && x < w[2] + 1000.0
            && y > w[1] - 1000.0
            && y < w[3] + 1000.0
        {
            ok = !inp.walls.iter().any(|p| in_poly(x, y, p) || edge_dist(x, y, p) < keep);
        }
        if ok && inp.obstacles.iter().any(|p| in_poly(x, y, p) || edge_dist(x, y, p) < keep) {
            ok = false;
        }
        g.free[c as usize] = if ok { 1 } else { 0 };
    }
    // pipes already there
    for path in &inp.blocked {
        for i in 1..path.len() {
            let a = path[i - 1];
            let b = path[i];
            let l = (b[0] - a[0]).hypot(b[1] - a[1]);
            let n = crate::js::max(1.0, (l / 25.0).ceil());
            let ni = n as i64;
            for k in 0..=ni {
                let x = a[0] + (b[0] - a[0]) * k as f64 / n;
                let y = a[1] + (b[1] - a[1]) * k as f64 / n;
                for dx in [1.0 - LEAD / 2.0, LEAD / 2.0 - 1.0] {
                    for dy in [1.0 - LEAD / 2.0, LEAD / 2.0 - 1.0] {
                        let c = g.at(x + dx, y + dy);
                        if c >= 0 {
                            g.free[c as usize] = 0;
                        }
                    }
                }
            }
        }
    }
    Ok(g)
}

/// Flood: breadth-first distances and parents from the cells in `from`.
fn flood(g: &Grid, free: &[u8], from: &[usize]) -> (Vec<i32>, Vec<i32>) {
    let n = g.ncells();
    let mut dist: Vec<i32> = vec![-1; n];
    let mut parent: Vec<i32> = vec![-1; n];
    let mut q: Vec<usize> = Vec::new();
    for &c in from {
        dist[c] = 0;
        q.push(c);
    }
    let mut h = 0usize;
    while h < q.len() {
        let c = q[h];
        h += 1;
        let ci = c as i64;
        for [dx, dy] in DIRS {
            let i = ci % g.nx + dx;
            let j = ci / g.nx + dy;
            let nidx = j * g.nx + i;
            if i < 0 || j < 0 || i >= g.nx || j >= g.ny || nidx < 0 || nidx >= n as i64 {
                continue;
            }
            let nu = nidx as usize;
            if dist[nu] >= 0 || free[nu] == 0 {
                continue;
            }
            dist[nu] = dist[c] + 1;
            parent[nu] = c as i32;
            q.push(nu);
        }
    }
    (dist, parent)
}

/// Left-to-right order, as seen going out from the manifold, of cells on the flood tree (so pairs need not cross).
fn planar_order(g: &Grid, parent: &[i32], root: usize, cells: &[usize]) -> Vec<usize> {
    let mut kids: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut want: HashSet<usize> = HashSet::new();
    let mut want_list: Vec<usize> = Vec::new();
    for &c in cells {
        if want.insert(c) {
            want_list.push(c);
        }
    }
    for &c in &want_list {
        let mut x = c as i64;
        while x >= 0 && x as usize != root {
            let p = parent[x as usize];
            if p < 0 {
                break;
            }
            let pu = p as usize;
            let xu = x as usize;
            let list = kids.entry(pu).or_default();
            if list.contains(&xu) {
                break;
            }
            list.push(xu);
            x = p as i64;
        }
    }
    let mut out: Vec<usize> = Vec::new();
    let dir_of = |a: usize, b: usize| -> i64 {
        DIRS.iter().position(|[dx, dy]| (b as i64 - a as i64) == *dy * g.nx + *dx).map(|d| d as i64).unwrap_or(-1)
    };
    let mut stack: Vec<(usize, i64)> = vec![(root, 0)];
    while let Some((c, head)) = stack.pop() {
        if want.contains(&c) {
            out.push(c);
        }
        let mut list: Vec<(usize, i64)> = kids.get(&c).map(|v| v.iter().map(|&k| (k, dir_of(c, k))).collect()).unwrap_or_default();
        list.sort_by(|a, b| ((b.1 - head + 5).rem_euclid(4)).cmp(&((a.1 - head + 5).rem_euclid(4))));
        for (k, d) in list {
            stack.push((k, d));
        }
    }
    out
}

struct Heap {
    a: Vec<(f64, u64)>,
}

impl Heap {
    fn new() -> Heap {
        Heap { a: Vec::new() }
    }
    fn push(&mut self, k: f64, v: u64) {
        self.a.push((k, v));
        let a = &mut self.a;
        let mut i = a.len() - 1;
        while i > 0 {
            let p = (i - 1) >> 1;
            if a[p].0 <= a[i].0 {
                break;
            }
            a.swap(p, i);
            i = p;
        }
    }
    fn pop(&mut self) -> Option<u64> {
        if self.a.is_empty() {
            return None;
        }
        let top = self.a[0];
        let last = self.a.pop()?;
        if !self.a.is_empty() {
            self.a[0] = last;
            let a = &mut self.a;
            let mut i = 0usize;
            loop {
                let l = 2 * i + 1;
                let mut m = i;
                if l < a.len() && a[l].0 < a[m].0 {
                    m = l;
                }
                if l + 1 < a.len() && a[l + 1].0 < a[m].0 {
                    m = l + 1;
                }
                if m == i {
                    break;
                }
                a.swap(m, i);
                i = m;
            }
        }
        Some(top.1)
    }
    fn size(&self) -> usize {
        self.a.len()
    }
}

/// A route found by [`route`]: the cells, the direction leaving each cell, the start's tag.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Way {
    pub cells: Vec<usize>,
    pub dirs: Vec<usize>,
    pub tag: u64,
}

struct Start {
    cell: usize,
    dir: i64,
    run: f64,
    cost: f64,
    tag: u64,
}

/// A lead route: cells joined square, at least `run` cells straight between turns, hugging walls and other pairs.
fn route(
    g: &Grid,
    free: &[u8],
    starts: &[Start],
    goal: &mut dyn FnMut(i64, i64, i64, &dyn Fn() -> Option<Way>) -> bool,
    run: usize,
) -> Option<Way> {
    let n = g.ncells() as i64;
    let m = run as i64;
    let key = |c: i64, d: i64, r: i64| -> u64 { ((c * 4 + d) * (m + 1) + r) as u64 };
    let mut best: HashMap<u64, f64> = HashMap::new();
    let mut from: HashMap<u64, u64> = HashMap::new();
    let mut tags: HashMap<u64, u64> = HashMap::new();
    let mut heap = Heap::new();
    for s in starts {
        let k = key(s.cell as i64, s.dir, crate::js::min(m as f64, s.run) as i64);
        let better = match best.get(&k) {
            None => true,
            Some(&b) => b > s.cost,
        };
        if better {
            best.insert(k, s.cost);
            tags.insert(k, s.tag);
            heap.push(s.cost, k);
        }
    }
    let mut steps = 0i64;
    while heap.size() > 0 {
        let k = heap.pop()?;
        let ki = k as i64;
        let r = ki % (m + 1);
        let cd = (ki - r) / (m + 1);
        let d = cd % 4;
        let c = (cd - d) / 4;
        let cost = *best.get(&k).unwrap_or(&0.0);
        let way = || -> Option<Way> {
            let mut cells: Vec<usize> = Vec::new();
            let mut dirs: Vec<usize> = Vec::new();
            let mut x = k;
            loop {
                let xi = x as i64;
                let rr = xi % (m + 1);
                let q = (xi - rr) / (m + 1);
                cells.push((q / 4) as usize);
                dirs.push((q % 4) as usize);
                match from.get(&x) {
                    Some(&f) => x = f,
                    None => break,
                }
            }
            cells.reverse();
            dirs.reverse();
            let uniq: HashSet<usize> = cells.iter().copied().collect();
            if uniq.len() == cells.len() { Some(Way { cells, dirs, tag: *tags.get(&x).unwrap_or(&0) }) } else { None }
        };
        let hit = goal(c, d, r, &way);
        if hit && let Some(found) = way() {
            return Some(found);
        }
        steps += 1;
        if steps > 600000 || steps > n * 40 {
            break;
        }
        for nd in 0..4i64 {
            if nd == (d + 2) % 4 || (nd != d && r < m) {
                continue;
            }
            let i = c % g.nx + DIRS[nd as usize][0];
            let j = c / g.nx + DIRS[nd as usize][1];
            if g.blocked(free, i, j) {
                continue;
            }
            let hug = if g.blocked(free, i + DIRS[((nd + 1) % 4) as usize][0], j + DIRS[((nd + 1) % 4) as usize][1])
                || g.blocked(free, i + DIRS[((nd + 3) % 4) as usize][0], j + DIRS[((nd + 3) % 4) as usize][1])
            {
                0.0
            } else {
                0.35
            };
            let nk = key(j * g.nx + i, nd, if nd == d { crate::js::min(m as f64, (r + 1) as f64) as i64 } else { 1 });
            let nc = cost + 1.0 + if nd == d { 0.0 } else { 0.6 } + hug;
            let better = match best.get(&nk) {
                None => true,
                Some(&b) => b > nc + 1e-9,
            };
            if better {
                best.insert(nk, nc);
                from.insert(nk, k);
                heap.push(nc, nk);
            }
        }
    }
    None
}

/// A feature line: its position and which side it is (0 = a pair starts here, 1 = one ends).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Mark {
    x: f64,
    side: u8,
}

/// Pipe line positions along one axis: pairs of lines, gaps between gmin and spacing, on the edges given.
fn feature_lines(marks: &[Mark], spacing: f64, gmin: f64) -> Vec<f64> {
    let mut list: Vec<Mark> = marks.to_vec();
    list.sort_by(|a, b| {
        if a.x != b.x {
            a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)
        } else if a.side == 1 {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Greater
        }
    });
    let first = match list.iter().position(|m| m.side == 0) {
        Some(i) => i,
        None => return Vec::new(),
    };
    let mut lines: Vec<f64> = vec![list[first].x];
    for m in &list[first + 1..] {
        let last = *lines.last().unwrap_or(&0.0);
        let d = m.x - last;
        let odd = if m.side == 1 { 1.0 } else { 0.0 };
        if d < gmin - 0.01 {
            continue;
        }
        let mut n = crate::js::max(1.0, (d / spacing - 1e-9).ceil());
        if ((lines.len() as f64 - 1.0 + n) % 2.0) != odd {
            n += 1.0;
        }
        if d / n < gmin - 0.01 {
            n -= 2.0;
            if n < 1.0 || d / n > spacing * 1.1 {
                continue;
            }
        }
        let x = last;
        let ni = n as i64;
        for i in 1..=ni {
            lines.push(x + d * i as f64 / n);
        }
    }
    if lines.len() % 2 == 1 {
        lines.pop();
    }
    lines
}

fn uniform_lines(lo: f64, hi: f64, spacing: f64) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    let mut x = lo;
    while x <= hi + 0.01 {
        out.push(x);
        x += spacing;
    }
    if out.len() % 2 == 1 {
        out.pop();
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Band {
    axis: usize,
    lo: f64,
    hi: f64,
}

struct RegionEdge {
    a: [f64; 2],
    b: [f64; 2],
    bx: [f64; 4],
}

struct Region {
    c: f64,
    poly: Vec<[f64; 2]>,
    holes: Vec<Vec<[f64; 2]>>,
    edges: Vec<RegionEdge>,
    bb: [f64; 4],
    band: Option<Band>,
    blocked: Vec<[f64; 4]>,
}

impl Region {
    fn test(&self, r: [f64; 4]) -> bool {
        if let Some(b) = self.band
            && (r[b.axis] < b.lo - 0.01 || r[b.axis + 2] > b.hi + 0.01)
        {
            return false;
        }
        let mx = (r[0] + r[2]) / 2.0;
        let my = (r[1] + r[3]) / 2.0;
        if !in_poly(mx, my, &self.poly) || self.holes.iter().any(|h| in_poly(mx, my, h)) {
            return false;
        }
        for e in &self.edges {
            if e.bx[0] > r[2] + self.c || e.bx[2] < r[0] - self.c || e.bx[1] > r[3] + self.c || e.bx[3] < r[1] - self.c {
                continue;
            }
            if rect_seg_dist(r, e.a, e.b) < self.c - 0.01 {
                return false;
            }
        }
        for q in &self.blocked {
            if r[0] < q[2] && r[2] > q[0] && r[1] < q[3] && r[3] > q[1] {
                return false;
            }
        }
        true
    }

    fn marks(&self, axis: usize, with_blocked: bool) -> (Vec<Mark>, f64, f64) {
        let mut out: Vec<Mark> = Vec::new();
        let c = self.c;
        let o = 1 - axis;
        let mut lo = self.bb[axis] + c;
        let mut hi = self.bb[axis + 2] - c;
        if let Some(b) = self.band
            && b.axis == axis
        {
            lo = crate::js::max(lo, b.lo);
            hi = crate::js::min(hi, b.hi);
        }
        out.push(Mark { x: lo, side: 0 });
        out.push(Mark { x: hi, side: 1 });
        // walls of the room and of holes that run across this axis: which side of them is free
        let polys: Vec<&Vec<[f64; 2]>> = std::iter::once(&self.poly).chain(self.holes.iter()).collect();
        for p in polys {
            let n = p.len();
            for i in 0..n {
                let a = p[i];
                let b = p[(i + 1) % n];
                if (a[axis] - b[axis]).abs() > 1.0 || (a[o] - b[o]).abs() < 200.0 {
                    continue;
                }
                let mut after = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                after[axis] += 5.0;
                let free = in_poly(after[0], after[1], &self.poly) && !self.holes.iter().any(|h| in_poly(after[0], after[1], h));
                let x = a[axis] + if free { c } else { -c };
                if x > lo + 1.0 && x < hi - 1.0 {
                    out.push(Mark { x, side: if free { 0 } else { 1 } });
                }
            }
        }
        if with_blocked {
            for q in &self.blocked {
                if q[o + 2] - q[o] < 250.0 {
                    continue;
                }
                if q[axis] > lo + 1.0 && q[axis] < hi - 1.0 {
                    out.push(Mark { x: q[axis], side: 1 });
                }
                if q[axis + 2] > lo + 1.0 && q[axis + 2] < hi - 1.0 {
                    out.push(Mark { x: q[axis + 2], side: 0 });
                }
            }
        }
        (out, lo, hi)
    }
}

fn coil_region(inp: &UfhInput, room: &UfhArea, band: Option<Band>, blocked: Vec<[f64; 4]>) -> Region {
    let c = inp.clearance;
    let mut holes: Vec<Vec<[f64; 2]>> = room.holes.clone();
    holes.extend(inp.obstacles.iter().cloned());
    let mut edges: Vec<RegionEdge> = Vec::new();
    for p in std::iter::once(&room.poly).chain(holes.iter()) {
        let n = p.len();
        for i in 0..n {
            let a = p[i];
            let b = p[(i + 1) % n];
            edges.push(RegionEdge { a, b, bx: box_of([a, b]) });
        }
    }
    let bb = box_of(room.poly.iter().copied());
    Region { c, poly: room.poly.clone(), holes, edges, bb, band, blocked }
}

/// The usable 2 × 2 blocks of a pair of line lists, and the largest joined group of them.
struct Blocks {
    i: usize,
    j: usize,
    x: Vec<f64>,
    y: Vec<f64>,
    on: Vec<u8>,
    east: Vec<u8>,
    north: Vec<u8>,
    group: Vec<usize>,
    area: f64,
}

impl Blocks {
    fn near(&self, k: usize) -> Vec<(usize, u8)> {
        let mut out: Vec<(usize, u8)> = Vec::new();
        let i = k % self.i;
        if self.east[k] != 0 {
            out.push((k + 1, 1));
        }
        if self.north[k] != 0 {
            out.push((k + self.i, 0));
        }
        if i > 0 && self.east[k - 1] != 0 {
            out.push((k - 1, 3));
        }
        if k >= self.i && self.north[k - self.i] != 0 {
            out.push((k - self.i, 2));
        }
        out
    }
}

fn blocks_of(x: &[f64], y: &[f64], test: &dyn Fn([f64; 4]) -> bool) -> Blocks {
    let ni = x.len() / 2;
    let nj = y.len() / 2;
    let n = ni * nj;
    let mut on = vec![0u8; n];
    let mut east = vec![0u8; n];
    let mut north = vec![0u8; n];
    for j in 0..nj {
        for i in 0..ni {
            on[j * ni + i] = if test([x[2 * i], y[2 * j], x[2 * i + 1], y[2 * j + 1]]) { 1 } else { 0 };
        }
    }
    for j in 0..nj {
        for i in 0..ni {
            let k = j * ni + i;
            if on[k] == 0 {
                continue;
            }
            if i + 1 < ni && on[k + 1] != 0 && test([x[2 * i], y[2 * j], x[2 * i + 3], y[2 * j + 1]]) {
                east[k] = 1;
            }
            if j + 1 < nj && on[k + ni] != 0 && test([x[2 * i], y[2 * j], x[2 * i + 1], y[2 * j + 3]]) {
                north[k] = 1;
            }
        }
    }
    let near = |k: usize| -> Vec<(usize, u8)> {
        let mut out: Vec<(usize, u8)> = Vec::new();
        let i = k % ni;
        if east[k] != 0 {
            out.push((k + 1, 1));
        }
        if north[k] != 0 {
            out.push((k + ni, 0));
        }
        if i > 0 && east[k - 1] != 0 {
            out.push((k - 1, 3));
        }
        if k >= ni && north[k - ni] != 0 {
            out.push((k - ni, 2));
        }
        out
    };
    let mut seen = vec![0u8; n];
    let mut best: Vec<usize> = Vec::new();
    for s in 0..n {
        if on[s] == 0 || seen[s] != 0 {
            continue;
        }
        let mut group: Vec<usize> = vec![s];
        seen[s] = 1;
        let mut h = 0usize;
        while h < group.len() {
            for (nn, _) in near(group[h]) {
                if seen[nn] == 0 {
                    seen[nn] = 1;
                    group.push(nn);
                }
            }
            h += 1;
        }
        if group.len() > best.len() {
            best = group;
        }
    }
    let mut area = 0.0;
    for &k in &best {
        let i = k % ni;
        let j = k / ni;
        let xe = x[std::cmp::min(x.len() - 1, 2 * i + 2)];
        let ye = y[std::cmp::min(y.len() - 1, 2 * j + 2)];
        area += (xe - x[2 * i]) * (ye - y[2 * j]);
    }
    Blocks { i: ni, j: nj, x: x.to_vec(), y: y.to_vec(), on, east, north, group: best, area }
}

/// The spanning tree of the blocks: a comb (meander) or a walk that keeps to the wall on its right (spiral).
fn tree_of(b: &Blocks, pattern: &str, entry: [f64; 2]) -> Vec<(usize, usize)> {
    let in_group: HashSet<usize> = b.group.iter().copied().collect();
    let mut edges: Vec<(usize, usize)> = Vec::new();
    if pattern == "spiral" {
        let mut start = *b.group.first().unwrap_or(&0);
        let mut bd = f64::INFINITY;
        for &k in &b.group {
            let d = (b.x[2 * (k % b.i)] - entry[0]).hypot(b.y[2 * (k / b.i)] - entry[1]);
            if d < bd {
                bd = d;
                start = k;
            }
        }
        let around = |k: usize| -> [Option<usize>; 4] {
            let mut m = [None; 4];
            for (n, d) in b.near(k) {
                m[d as usize] = Some(n);
            }
            m
        };
        let first = around(start);
        let head = [0usize, 1, 2, 3]
            .into_iter()
            .find(|&d| first[d].is_some() && first[(d + 1) % 4].is_none())
            .or_else(|| b.near(start).first().map(|(_, d)| *d as usize))
            .unwrap_or(0);
        let mut seen: HashSet<usize> = HashSet::new();
        seen.insert(start);
        let mut stack: Vec<(usize, usize)> = vec![(start, head)];
        while let Some(&(k, h)) = stack.last() {
            let n = around(k);
            let order = [(h + 1) % 4, h, (h + 3) % 4, (h + 2) % 4];
            let d = order.into_iter().find(|&d| n[d].is_some_and(|nn| !seen.contains(&nn)));
            match d {
                None => {
                    stack.pop();
                }
                Some(d) => {
                    let nn = n[d].unwrap_or(0);
                    seen.insert(nn);
                    edges.push((k, nn));
                    stack.push((nn, d));
                }
            }
        }
        return edges;
    }
    let xs: Vec<usize> = b.group.iter().map(|k| k % b.i).collect();
    let ys: Vec<usize> = b.group.iter().map(|k| k / b.i).collect();
    let xmax = xs.iter().copied().max().unwrap_or(0);
    let xmin = xs.iter().copied().min().unwrap_or(0);
    let ymax = ys.iter().copied().max().unwrap_or(0);
    let ymin = ys.iter().copied().min().unwrap_or(0);
    let tall = (b.y[2 * ymax + 1] - b.y[2 * ymin]) >= (b.x[2 * xmax + 1] - b.x[2 * xmin]);
    struct Edge {
        a: usize,
        b: usize,
        along: bool,
    }
    let mut all: Vec<Edge> = Vec::new();
    for &k in &b.group {
        for (n, d) in b.near(k) {
            if in_group.contains(&n) && (d == 0 || d == 1) {
                all.push(Edge { a: k, b: n, along: (d == 0) == tall });
            }
        }
    }
    let side = |e: &Edge| -> f64 {
        let k = e.a;
        if tall { (b.y[2 * (k / b.i)] - entry[1]).abs() } else { (b.x[2 * (k % b.i)] - entry[0]).abs() }
    };
    all.sort_by(|p, q| {
        (q.along as i8).cmp(&(p.along as i8)).then(side(p).partial_cmp(&side(q)).unwrap_or(std::cmp::Ordering::Equal)).then(p.a.cmp(&q.a))
    });
    let total = b.i * b.j;
    let mut up: Vec<usize> = (0..total).collect();
    fn root(up: &mut Vec<usize>, mut k: usize) -> usize {
        while up[k] != k {
            up[k] = up[up[k]];
            k = up[k];
        }
        k
    }
    for e in &all {
        let ra = root(&mut up, e.a);
        let rb = root(&mut up, e.b);
        if ra != rb {
            up[ra] = rb;
            edges.push((e.a, e.b));
        }
    }
    edges
}

#[derive(Debug, Clone, PartialEq)]
struct CycleEdge {
    a: usize,
    b: usize,
    normal: [f64; 2],
    pa: [f64; 2],
    pb: [f64; 2],
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Cycle {
    edges: Vec<CycleEdge>,
    order: Vec<usize>,
    pos: HashMap<usize, usize>,
    w: usize,
    x: Vec<f64>,
    y: Vec<f64>,
    length: f64,
    ok: bool,
}

impl Cycle {
    fn at(&self, n: usize) -> [f64; 2] {
        [self.x[n % self.w], self.y[n / self.w]]
    }
    /// The pipe from node a round to node b (a and b joined by the edge left out).
    fn walk(&self, a: usize, b: usize) -> Vec<[f64; 2]> {
        let n = self.order.len();
        if n == 0 {
            return Vec::new();
        }
        let i = *self.pos.get(&a).unwrap_or(&0);
        let step = if self.order[(i + 1) % n] == b { n - 1 } else { 1 };
        let mut out: Vec<[f64; 2]> = Vec::new();
        for k in 0..n {
            out.push(self.at(self.order[(i + k * step) % n]));
        }
        out
    }
}

/// The one closed walk round the tree: nodes [i, j] of pipe lines (a Hamiltonian cycle of the blocks' pipe nodes), and
/// its outer edges.
fn cycle_of(b: &Blocks, tree: &[(usize, usize)]) -> Cycle {
    let w = b.x.len();
    let id = |i: usize, j: usize| -> usize { j * w + i };
    let mut adj: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut edges: Vec<CycleEdge> = Vec::new(); // insertion order, as the JS Map's
    let ek = |a: usize, b: usize| -> (usize, usize) { if a < b { (a, b) } else { (b, a) } };
    let link = |adj: &mut HashMap<usize, Vec<usize>>, edges: &mut Vec<CycleEdge>, a: usize, bb: usize, normal: [f64; 2]| {
        adj.entry(a).or_default().push(bb);
        adj.entry(bb).or_default().push(a);
        edges.push(CycleEdge { a, b: bb, normal, pa: [0.0; 2], pb: [0.0; 2] });
    };
    let cut = |adj: &mut HashMap<usize, Vec<usize>>, edges: &mut Vec<CycleEdge>, a: usize, bb: usize| {
        if let Some(list) = adj.get_mut(&a) {
            list.retain(|x| *x != bb);
        }
        if let Some(list) = adj.get_mut(&bb) {
            list.retain(|x| *x != a);
        }
        let k = ek(a, bb);
        edges.retain(|e| !((e.a, e.b) == (k.0, k.1) || (e.b, e.a) == (k.0, k.1)));
    };
    let _ = ek;
    for &k in &b.group {
        let i = 2 * (k % b.i);
        let j = 2 * (k / b.i);
        link(&mut adj, &mut edges, id(i, j), id(i + 1, j), [0.0, -1.0]);
        link(&mut adj, &mut edges, id(i + 1, j), id(i + 1, j + 1), [1.0, 0.0]);
        link(&mut adj, &mut edges, id(i + 1, j + 1), id(i, j + 1), [0.0, 1.0]);
        link(&mut adj, &mut edges, id(i, j + 1), id(i, j), [-1.0, 0.0]);
    }
    for &(p, q) in tree {
        let a = std::cmp::min(p, q);
        let bb = std::cmp::max(p, q);
        let i = 2 * (a % b.i);
        let j = 2 * (a / b.i);
        if bb == a + 1 && a / b.i == bb / b.i {
            cut(&mut adj, &mut edges, id(i + 1, j), id(i + 1, j + 1));
            cut(&mut adj, &mut edges, id(i + 2, j), id(i + 2, j + 1));
            link(&mut adj, &mut edges, id(i + 1, j), id(i + 2, j), [0.0, -1.0]);
            link(&mut adj, &mut edges, id(i + 1, j + 1), id(i + 2, j + 1), [0.0, 1.0]);
        } else {
            cut(&mut adj, &mut edges, id(i, j + 1), id(i + 1, j + 1));
            cut(&mut adj, &mut edges, id(i, j + 2), id(i + 1, j + 2));
            link(&mut adj, &mut edges, id(i, j + 1), id(i, j + 2), [-1.0, 0.0]);
            link(&mut adj, &mut edges, id(i + 1, j + 1), id(i + 1, j + 2), [1.0, 0.0]);
        }
    }
    let at = |n: usize| -> [f64; 2] { [b.x[n % w], b.y[n / w]] };
    // the first node linked (the JS Map's first key): id(i, j) of the first group block
    let start_node = match adj.keys().next() {
        Some(&k) => k,
        None => {
            return Cycle::default();
        }
    };
    let mut order: Vec<usize> = vec![start_node];
    let mut prev: Option<usize> = None;
    let mut cur = start_node;
    for _ in 0..adj.len() {
        let next = adj.get(&cur).and_then(|l| l.iter().copied().find(|x| Some(*x) != prev));
        match next {
            None => break,
            Some(n) if n == start_node => break,
            Some(n) => {
                order.push(n);
                prev = Some(cur);
                cur = n;
            }
        }
    }
    let pos: HashMap<usize, usize> = order.iter().enumerate().map(|(k, &n)| (n, k)).collect();
    let mut gaps: Vec<f64> = Vec::new();
    for e in &edges {
        let pa = at(e.a);
        let pb = at(e.b);
        gaps.push((pa[0] - pb[0]).hypot(pa[1] - pb[1]));
    }
    let length: f64 = gaps.iter().sum();
    let edges: Vec<CycleEdge> = edges.iter().map(|e| CycleEdge { a: e.a, b: e.b, normal: e.normal, pa: at(e.a), pb: at(e.b) }).collect();
    Cycle { edges, order, pos, w, x: b.x.clone(), y: b.y.clone(), length, ok: false }.with_ok(adj.len())
}

impl Cycle {
    fn with_ok(mut self, adj_len: usize) -> Cycle {
        self.ok = self.order.len() == adj_len;
        self
    }
}

struct Coil {
    cycle: Cycle,
    rects: Vec<[f64; 4]>,
    gap: [f64; 2],
}

/// The best coil of a region: several line layouts tried, the one that covers most kept.
fn coil_for(inp: &UfhInput, region: &Region, entry: [f64; 2]) -> Option<Coil> {
    let s = inp.spacing;
    let gmin = 2.0 * inp.radius;
    let mut cands: Vec<Vec<Vec<f64>>> = Vec::new();
    for axis in [0usize, 1] {
        let (a_marks, _, _) = region.marks(axis, true);
        let (b_marks, lo, hi) = region.marks(axis, false);
        let list: Vec<Vec<f64>> = vec![
            feature_lines(&a_marks, s, gmin),
            feature_lines(&b_marks, s, gmin),
            uniform_lines(lo, hi, s),
            uniform_lines(lo + s / 2.0, hi, s),
        ];
        let mut seen: HashSet<String> = HashSet::new();
        let mut filtered: Vec<Vec<f64>> = Vec::new();
        for l in list {
            let k: String = l.iter().map(|x| crate::js::round(*x) as i64).map(|v| v.to_string()).collect::<Vec<_>>().join(",");
            if l.len() < 2 || seen.contains(&k) {
                continue;
            }
            seen.insert(k);
            filtered.push(l);
        }
        cands.push(filtered);
    }
    let mut best: Option<Blocks> = None;
    for x in &cands[0] {
        for y in &cands[1] {
            let bb = blocks_of(x, y, &|r| region.test(r));
            if !bb.group.is_empty() && (best.is_none() || bb.area > best.as_ref().map(|b| b.area).unwrap_or(0.0) + 1.0) {
                best = Some(bb);
            }
        }
    }
    let best = best?;
    let pattern = inp.pattern.clone().unwrap_or_else(|| "meander".to_string());
    let cyc = cycle_of(&best, &tree_of(&best, &pattern, entry));
    if !cyc.ok {
        return None;
    }
    let gap_list = |l: &[f64], used: &[usize]| -> Vec<f64> { used.iter().map(|&i| l[i + 1] - l[i]).filter(|g| *g > 0.0).collect() };
    let mut ix: Vec<usize> = Vec::new();
    let mut iy: Vec<usize> = Vec::new();
    for &k in &best.group {
        for i in [2 * (k % best.i), 2 * (k % best.i) + 1] {
            if !ix.contains(&i) && i + 1 < best.x.len() {
                ix.push(i);
            }
        }
        for i in [2 * (k / best.i), 2 * (k / best.i) + 1] {
            if !iy.contains(&i) && i + 1 < best.y.len() {
                iy.push(i);
            }
        }
    }
    let mut gaps: Vec<f64> = gap_list(&best.x, &ix);
    gaps.extend(gap_list(&best.y, &iy));
    let gaps: Vec<f64> = gaps.into_iter().filter(|g| *g <= s * 1.4).collect();
    let gap = [gaps.iter().copied().fold(f64::INFINITY, crate::js::min), gaps.iter().copied().fold(f64::NEG_INFINITY, crate::js::max)];
    // what the blocks occupy, so a lead does not run into the coil
    let mut rects: Vec<[f64; 4]> = Vec::new();
    for &k in &best.group {
        let i = 2 * (k % best.i);
        let j = 2 * (k / best.i);
        rects.push([best.x[i], best.y[j], best.x[i + 1], best.y[j + 1]]);
    }
    for &k in &best.group {
        let i = 2 * (k % best.i);
        let j = 2 * (k / best.i);
        for (n, _) in best.near(k) {
            if n > k {
                let i2 = 2 * (n % best.i);
                let j2 = 2 * (n / best.i);
                rects.push([best.x[i], best.y[j], best.x[i2 + 1], best.y[j2 + 1]]);
            }
        }
    }
    Some(Coil { cycle: cyc, rects, gap })
}

fn cell_rect(g: &Grid, c: usize, grow: f64) -> [f64; 4] {
    let [x, y] = g.center(c as i64);
    [x - CELL / 2.0 - grow, y - CELL / 2.0 - grow, x + CELL / 2.0 + grow, y + CELL / 2.0 + grow]
}

/// The two pipes of a lead, offset from its center line: flow (left) and ret (right) plan points.
fn offsets(g: &Grid, cells: &[usize], dirs: &[usize]) -> (Vec<[f64; 2]>, Vec<[f64; 2]>) {
    struct Corner {
        p: [f64; 2],
        din: usize,
        dout: usize,
    }
    let mut corners: Vec<Corner> = Vec::new();
    for i in 0..cells.len() {
        let d = dirs[i];
        let next = dirs.get(i + 1).copied();
        if i == 0 || i == cells.len() - 1 || next != Some(d) {
            corners.push(Corner { p: g.center(cells[i] as i64), din: d, dout: if i == cells.len() - 1 { d } else { next.unwrap_or(d) } });
        }
    }
    let left = |d: usize| -> [f64; 2] { [-DIRS[d][1] as f64, DIRS[d][0] as f64] };
    let side = |sg: f64| -> Vec<[f64; 2]> {
        corners
            .iter()
            .map(|c| {
                let a = left(c.din);
                let b = left(c.dout);
                let turn = c.din != c.dout;
                [
                    c.p[0] + sg * (a[0] + if turn { b[0] } else { 0.0 }) * LEAD / 2.0,
                    c.p[1] + sg * (a[1] + if turn { b[1] } else { 0.0 }) * LEAD / 2.0,
                ]
            })
            .collect()
    };
    (side(1.0), side(-1.0))
}

#[derive(Clone)]
struct Piece {
    ti: usize,
    band: Option<Band>,
    target: usize,
    goals: HashSet<usize>,
    place: f64,
    area: f64,
    outlet: usize,
    lane: usize,
}

fn pipe_of(
    inp: &UfhInput,
    g: &Grid,
    cells: &[usize],
    dirs: &[usize],
    coil: &Coil,
    e: &CycleEdge,
    outlet: usize,
    p: &Piece,
    z: f64,
) -> Result<Vec<[f64; 3]>, UfhErr> {
    let _ = p;
    let (flow2, ret2) = offsets(g, cells, dirs);
    let Some(port) = inp.manifold.ports.get(&outlet) else {
        return Err(fail("mep.ufh.err.front", &[]));
    };
    let d = DIRS[*dirs.last().unwrap_or(&0)];
    let left = [-d[1] as f64, d[0] as f64];
    let side = |q: [f64; 2]| -> f64 { q[0] * left[0] + q[1] * left[1] };
    let (a, b) = if side(e.pa) > side(e.pb) { (e.a, e.b) } else { (e.b, e.a) };
    let walk = coil.cycle.walk(a, b);
    let q = 12.5_f64;
    let v1 = fan_start(inp.radius, crate::js::max(port.flow[1], port.ret[1]));
    if crate::js::min(port.flow[2], port.ret[2]) - z < inp.radius + 20.0 {
        return Err(fail("mep.ufh.err.low", &[]));
    }
    let down =
        |pt: [f64; 3], sg: f64| -> Vec<[f64; 3]> { vec![[pt[0], pt[1], pt[2]], [pt[0] + sg * q, pt[1], z], [pt[0] + sg * q, v1, z]] };
    let flat = |list: &[[f64; 2]]| -> Vec<[f64; 3]> { list.iter().map(|p| [p[0], p[1], z]).collect() };
    let mut all: Vec<[f64; 3]> = Vec::new();
    all.extend(down(port.flow, -1.0));
    all.extend(flat(&flow2));
    all.extend(flat(&walk));
    let mut ret_flat = ret2.clone();
    ret_flat.reverse();
    all.extend(flat(&ret_flat));
    let mut down_ret = down(port.ret, 1.0);
    down_ret.reverse();
    all.extend(down_ret);
    Ok(tidy_path(&all))
}

struct Made {
    path: Vec<[f64; 3]>,
    f3: FilletResult,
    cells: Vec<usize>,
}

fn block_rects(f: &mut [u8], g: &Grid, rects: &[[f64; 4]]) {
    for q in rects {
        let mut x = q[0] - 60.0;
        while x < q[2] + 60.0 + CELL {
            let mut y = q[1] - 60.0;
            while y < q[3] + 60.0 + CELL {
                let c = g.at(crate::js::min(x, q[2] + 60.0), crate::js::min(y, q[3] + 60.0));
                if c >= 0 {
                    let r = cell_rect(g, c as usize, 0.0);
                    if r[0] < q[2] + LEAD / 2.0 && r[2] > q[0] - LEAD / 2.0 && r[1] < q[3] + LEAD / 2.0 && r[3] > q[1] - LEAD / 2.0 {
                        f[c as usize] = 0;
                    }
                }
                y += CELL;
            }
            x += CELL;
        }
    }
}

/// The lead turned into its coil: it may leave its own route anywhere inside its room (or near its end).
#[allow(clippy::too_many_arguments)]
fn join(
    inp: &UfhInput,
    g: &Grid,
    p: &Piece,
    r: &Way,
    coil: &Coil,
    taken: &[u8],
    coils_rects: &[Vec<[f64; 4]>],
    done: &[Vec<[f64; 3]>],
    run: usize,
    z: f64,
) -> Result<Option<Made>, UfhErr> {
    let mut f = taken.to_vec();
    for cr in coils_rects {
        block_rects(&mut f, g, cr);
    }
    block_rects(&mut f, g, &coil.rects);
    let mut starts: Vec<Start> = Vec::new();
    for k in 0..r.cells.len() {
        let [x, y] = g.center(r.cells[k] as i64);
        f[r.cells[k]] = 0;
        if k + 6 < r.cells.len() && !in_poly(x, y, &inp.targets[p.ti].poly) {
            continue;
        }
        let mut straight = 1usize;
        while k >= straight && r.dirs[k - straight] == r.dirs[k] && straight < run {
            straight += 1;
        }
        if k < straight {
            straight = straight.saturating_sub(1);
        }
        starts.push(Start {
            cell: r.cells[k],
            dir: r.dirs[k] as i64,
            run: if k == 0 { (run - 2) as f64 } else { straight as f64 },
            cost: k as f64,
            tag: k as u64,
        });
    }
    let mut tried = 0usize;
    let mut made: Option<Made> = None;
    let mut err: Option<UfhErr> = None;
    let mut hit = |c: i64, d: i64, straight: i64, way: &dyn Fn() -> Option<Way>| -> bool {
        if tried > 120 {
            return true;
        }
        if straight < 2 {
            return false;
        }
        let [x, y] = g.center(c);
        let dx = DIRS[d as usize][0] as f64;
        let dy = DIRS[d as usize][1] as f64;
        let mut w: Option<Way> = None;
        for e in &coil.cycle.edges {
            if e.normal[0] != -(DIRS[d as usize][0] as f64) || e.normal[1] != -(DIRS[d as usize][1] as f64) {
                continue;
            }
            let mx = (e.pa[0] + e.pb[0]) / 2.0;
            let my = (e.pa[1] + e.pb[1]) / 2.0;
            let ahead = (mx - x) * dx + (my - y) * dy;
            let off = ((mx - x) * dy - (my - y) * dx).abs();
            if ahead < JOIN[0] || ahead > JOIN[1] || off > crate::js::max(130.0, ahead * 0.8) {
                continue;
            }
            if w.is_none() {
                w = way();
            }
            let Some(w) = w.clone() else { return false };
            let tag = w.tag as usize;
            let mut cells: Vec<usize> = r.cells.iter().copied().take(std::cmp::min(tag, r.cells.len())).collect();
            cells.extend(w.cells.iter().copied());
            let mut dirs: Vec<usize> = r.dirs.iter().copied().take(std::cmp::min(tag, r.dirs.len())).collect();
            dirs.extend(w.dirs.iter().copied());
            let uniq: HashSet<usize> = cells.iter().copied().collect();
            if uniq.len() != cells.len() {
                return false;
            }
            tried += 1;
            let path = match pipe_of(inp, g, &cells, &dirs, coil, e, p.outlet, p, z) {
                Ok(path) => path,
                Err(e) => {
                    err = Some(e);
                    return true;
                }
            };
            let f3 = fillet_path(&path, inp.radius, std::f64::consts::PI / 12.0);
            if !f3.ok || path_clash(&f3.pts, &f3.pts, inp.od + 2.0) || done.iter().any(|o| path_clash(&f3.pts, o, inp.od + 2.0)) {
                continue;
            }
            made = Some(Made { path, f3, cells });
            return true;
        }
        false
    };
    route(g, &f, &starts, &mut hit, run);
    if let Some(e) = err {
        return Err(e);
    }
    Ok(made)
}

fn attempt(inp: &UfhInput, g: &Grid, counts: &mut Vec<usize>, shift: f64, radius: f64, z: f64) -> Result<Vec<UfhLoopOut>, UfhErr> {
    let manifold = &inp.manifold;
    let n: usize = counts.iter().sum();
    if n > manifold.free.len() {
        return Err(fail("mep.ufh.err.pairs", &[("need", n as f64), ("free", manifold.free.len() as f64)]));
    }
    let run = crate::js::max(2.0, ((2.0 * radius + LEAD) / CELL).ceil()) as usize;
    let mut free = g.free.clone();
    let start_v = crate::js::max(650.0, fan_start(radius, 140.0) + 340.0);
    let start_row = ((start_v - g.y0) / CELL).floor() as i64;
    let lane = |outlet: usize| -> i64 {
        let x = (outlet as f64 - (manifold.count as f64 + 1.0) / 2.0) * CELL + shift * CELL;
        g.at(x, g.y0 + (start_row as f64 + 0.5) * CELL)
    };
    let lanes: Vec<i64> = manifold.free.iter().map(|&o| lane(o)).collect();
    let fan_x = [
        lanes.iter().map(|&c| g.center(c)[0] - CELL / 2.0).fold(-manifold.width / 2.0, crate::js::min),
        lanes.iter().map(|&c| g.center(c)[0] + CELL / 2.0).fold(manifold.width / 2.0, crate::js::max),
    ];
    let fan = [fan_x[0], -50.0, fan_x[1], g.y0 + start_row as f64 * CELL];
    if lanes.iter().any(|&c| c < 0 || free[c as usize] == 0) {
        return Err(fail("mep.ufh.err.front", &[]));
    }
    for c in 0..free.len() {
        let [x, y] = g.center(c as i64);
        if x > fan[0] && x < fan[2] && y > fan[1] && y < fan[3] {
            free[c] = 0;
        }
    }
    let root = g.at(shift * CELL, g.y0 + (start_row as f64 + 0.5) * CELL);
    let root_cell = if root >= 0 && free[root as usize] != 0 { root as usize } else { lanes[0] as usize };
    let (dist, parent) = flood(g, &free, &[root_cell]);

    // ---- each room's pieces and where each piece's lead goes
    let mut pieces: Vec<Piece> = Vec::new();
    for (ti, t) in inp.targets.iter().enumerate() {
        let k = counts[ti];
        let bb = box_of(t.poly.iter().copied());
        let mut inside: Vec<usize> = Vec::new();
        for c in 0..free.len() {
            if free[c] == 0 || dist[c] < 0 {
                continue;
            }
            let [x, y] = g.center(c as i64);
            if in_poly(x, y, &t.poly) && !t.holes.iter().any(|h| in_poly(x, y, h)) {
                inside.push(c);
            }
        }
        if inside.is_empty() {
            return Err(fail("mep.ufh.err.reach", &[("room", ti as f64)]));
        }
        let entry = inside.iter().copied().min_by_key(|&c| dist[c]).unwrap_or(inside[0]);
        // a lead goes at least its first straight length (the manifold's own room)
        let out: Vec<usize> = inside
            .iter()
            .copied()
            .filter(|&c| (c as i64 / g.nx) >= start_row + 2 || g.center(c as i64)[0] < fan[0] || g.center(c as i64)[0] > fan[2])
            .collect();
        let goals: Vec<usize> = if !out.is_empty() { out } else { inside.clone() };
        let p = parent[entry];
        // strips run away from the wall the leads come in through
        let mut axis = if p >= 0 && ((entry as i64 - p as i64).abs() == 1) { 1usize } else { 0usize };
        let need = k as f64 * 5.0 * inp.spacing;
        if bb[axis + 2] - bb[axis] < need && bb[3 - axis] - bb[1 - axis] > bb[axis + 2] - bb[axis] {
            axis = 1 - axis;
        }
        let head = if p >= 0 {
            let e = g.center(entry as i64);
            let pc = g.center(p as i64);
            [((e[0] - pc[0]).signum()), ((e[1] - pc[1]).signum())]
        } else {
            [0.0, 1.0]
        };
        let lw = [-head[1], head[0]][axis];
        let leftward = if lw != 0.0 {
            lw
        } else if axis == 0 {
            -1.0
        } else {
            1.0
        };
        let total = room_area(t);
        let mut cuts: Vec<f64> = vec![bb[axis]];
        for i in 1..k {
            let mut lo = bb[axis];
            let mut hi = bb[axis + 2];
            for _ in 0..40 {
                let m = (lo + hi) / 2.0;
                if band_area(t, axis, bb[axis], m) < total * i as f64 / k as f64 {
                    lo = m;
                } else {
                    hi = m;
                }
            }
            cuts.push((lo + hi) / 2.0);
        }
        cuts.push(bb[axis + 2]);
        for i in 0..k {
            let band = if k == 1 {
                None
            } else {
                Some(Band {
                    axis,
                    lo: if i == 0 { bb[axis] } else { cuts[i] + inp.spacing / 2.0 },
                    hi: if i == k - 1 { bb[axis + 2] } else { cuts[i + 1] - inp.spacing / 2.0 },
                })
            };
            let here: Vec<usize> = if k == 1 {
                goals.clone()
            } else {
                let b = band.unwrap_or(Band { axis, lo: 0.0, hi: 0.0 });
                goals
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let v = g.center(c as i64)[axis];
                        v > b.lo + CELL / 2.0 && v < b.hi - CELL / 2.0
                    })
                    .collect()
            };
            if here.is_empty() {
                return Err(fail("mep.ufh.err.reach", &[("room", ti as f64)]));
            }
            let mid = (cuts[i] + cuts[i + 1]) / 2.0;
            let score = |c: usize| -> f64 { dist[c] as f64 + (g.center(c as i64)[axis] - mid).abs() / CELL * 0.2 };
            let target = here
                .iter()
                .copied()
                .min_by(|&a, &b| score(a).partial_cmp(&score(b)).unwrap_or(std::cmp::Ordering::Equal))
                .unwrap_or(here[0]);
            pieces.push(Piece {
                ti,
                band,
                target,
                goals: here.iter().copied().collect(),
                place: -leftward * i as f64,
                area: if k == 1 { total } else { band_area(t, axis, cuts[i], cuts[i + 1]) },
                outlet: 0,
                lane: 0,
            });
        }
    }

    // ---- outlets in left-to-right order, so that pairs need not cross
    let targs: Vec<usize> = pieces.iter().map(|p| p.target).collect();
    let order = planar_order(g, &parent, root_cell, &targs);
    let rank: HashMap<usize, usize> = order.iter().enumerate().map(|(i, &c)| (c, i)).collect();
    pieces.sort_by_key(|p| rank.get(&p.target).copied().unwrap_or(usize::MAX));
    // the strips of one room take that room's places in their own left-to-right order
    let mut tis: Vec<usize> = Vec::new();
    for p in &pieces {
        if !tis.contains(&p.ti) {
            tis.push(p.ti);
        }
    }
    for ti in tis {
        let at: Vec<usize> = pieces.iter().enumerate().filter(|(_, p)| p.ti == ti).map(|(i, _)| i).collect();
        let mut mine: Vec<Piece> = at.iter().map(|&i| pieces[i].clone()).collect();
        mine.sort_by(|a, b| a.place.partial_cmp(&b.place).unwrap_or(std::cmp::Ordering::Equal));
        for (idx, &i) in at.iter().enumerate() {
            if let Some(m) = mine.get(idx) {
                pieces[i] = m.clone();
            }
        }
    }
    let use_outlets: Vec<usize> = manifold.free.iter().copied().take(n).collect();
    for (i, p) in pieces.iter_mut().enumerate() {
        p.outlet = use_outlets[i];
        p.lane = lane(use_outlets[i]) as usize;
    }

    // ---- route every lead; a few orders are tried
    let idx: Vec<usize> = (0..pieces.len()).collect();
    let mut ends: Vec<usize> = Vec::new();
    {
        let (mut a, mut b) = (0i64, pieces.len() as i64 - 1);
        while a <= b {
            ends.push(a as usize);
            if a != b {
                ends.push(b as usize);
            }
            a += 1;
            b -= 1;
        }
    }
    let mut far = idx.clone();
    far.sort_by(|&a, &b| dist[pieces[b].target].cmp(&dist[pieces[a].target]));
    let mut rev_idx = idx.clone();
    rev_idx.reverse();
    let mut rev_far = far.clone();
    rev_far.reverse();
    let seqs: Vec<Vec<usize>> = vec![far.clone(), ends, idx.clone(), rev_idx, rev_far];
    let mut routed: Option<Vec<Way>> = None;
    let mut stuck = 0usize;
    for seq in &seqs {
        let mut f = free.clone();
        let mut out: Vec<Option<Way>> = vec![None; pieces.len()];
        for (li, &c) in lanes.iter().enumerate() {
            if c < 0 {
                continue;
            }
            f[c as usize] = 0;
            if use_outlets.contains(&manifold.free[li]) {
                let c2 = c + g.nx;
                if c2 >= 0 && (c2 as usize) < f.len() {
                    f[c2 as usize] = 0;
                }
            }
        }
        let mut ok = true;
        for &i in seq {
            let p = &pieces[i];
            f[p.lane] = 1;
            let l2 = p.lane + g.nx as usize;
            if l2 < f.len() {
                f[l2] = free[l2];
            }
            let goals = p.goals.clone();
            let r = route(
                g,
                &f,
                &[Start { cell: p.lane, dir: 0, run: (run as f64) - 2.0, cost: 0.0, tag: 0 }],
                &mut |c, _d, _r, _way| goals.contains(&(c as usize)),
                run,
            );
            match r {
                None => {
                    ok = false;
                    stuck = p.ti;
                    break;
                }
                Some(r) => {
                    for &c in &r.cells {
                        f[c] = 0;
                    }
                    out[i] = Some(r);
                }
            }
        }
        if ok {
            routed = Some(out.into_iter().map(|o| o.unwrap_or_default()).collect());
            break;
        }
    }
    let Some(routed) = routed else {
        return Err(fail("mep.ufh.err.route", &[("room", stuck as f64)]));
    };

    // ---- one piece at a time: a coil in what is left, then its lead turned into it
    let mut taken = free.clone();
    for r in &routed {
        for &c in &r.cells {
            taken[c] = 0;
        }
    }
    let mut lead_rects: Vec<[f64; 4]> = routed.iter().flat_map(|r| r.cells.iter().map(|&c| cell_rect(g, c, LEAD / 2.0))).collect();
    // pipes already drawn: a coil keeps off them, and no new loop may touch them
    let old: Vec<[f64; 4]> = inp
        .blocked
        .iter()
        .flat_map(|path| {
            let mut v: Vec<[f64; 4]> = Vec::new();
            for i in 1..path.len() {
                let a = path[i - 1];
                let b = path[i];
                v.push([
                    crate::js::min(a[0], b[0]) - LEAD,
                    crate::js::min(a[1], b[1]) - LEAD,
                    crate::js::max(a[0], b[0]) + LEAD,
                    crate::js::max(a[1], b[1]) + LEAD,
                ]);
            }
            v
        })
        .collect();
    let mut coils_rects: Vec<Vec<[f64; 4]>> = Vec::new();
    let mut done: Vec<Vec<[f64; 3]>> = inp.blocked.clone();
    let mut loops: Vec<UfhLoopOut> = Vec::new();
    for i in 0..pieces.len() {
        let p = &pieces[i];
        let r = &routed[i];
        let room = &inp.targets[p.ti];
        let bb = box_of(room.poly.iter().copied());
        let near: Vec<[f64; 4]> =
            old.iter().chain(lead_rects.iter()).copied().filter(|q| q[2] > bb[0] && q[0] < bb[2] && q[3] > bb[1] && q[1] < bb[3]).collect();
        let mut made: Option<Made> = None;
        let mut coil_opt: Option<Coil> = None;
        let mut any = false;
        for pocket in [0.0_f64, 150.0, 300.0, 450.0] {
            let mut blocked_rects: Vec<[f64; 4]> = near.clone();
            blocked_rects.push(fan);
            for cr in &coils_rects {
                blocked_rects.extend(cr.iter().copied());
            }
            if pocket != 0.0
                && let Some(&last) = r.cells.last()
            {
                blocked_rects.push(cell_rect(g, last, pocket));
            }
            let region = coil_region(inp, room, p.band, blocked_rects);
            let coil = coil_for(inp, &region, g.center(p.target as i64));
            let Some(coil) = coil else { continue };
            any = true;
            match join(inp, g, p, r, &coil, &taken, &coils_rects, &done, run, z)? {
                Some(m) => {
                    made = Some(m);
                    coil_opt = Some(coil);
                    break;
                }
                None => {
                    coil_opt = Some(coil);
                }
            }
        }
        if !any {
            return Err(fail("mep.ufh.err.nofit", &[("room", p.ti as f64)]));
        }
        let Some(made) = made else {
            return Err(fail("mep.ufh.err.join", &[("room", p.ti as f64)]));
        };
        let coil = coil_opt.unwrap_or(Coil { cycle: Cycle::default(), rects: Vec::new(), gap: [0.0, 0.0] });
        coils_rects.push(coil.rects.clone());
        for &c in &made.cells {
            taken[c] = 0;
            lead_rects.push(cell_rect(g, c, LEAD / 2.0));
        }
        done.push(made.f3.pts.clone());
        let points: Vec<[f64; 3]> = made
            .path
            .iter()
            .map(|q| {
                [
                    crate::js::round(q[0] * 1000.0) / 1000.0,
                    crate::js::round(q[1] * 1000.0) / 1000.0,
                    crate::js::round(q[2] * 1000.0) / 1000.0,
                ]
            })
            .collect();
        loops.push(UfhLoopOut {
            target: p.ti,
            outlet: p.outlet,
            points,
            length: made.f3.length,
            coil_length: coil.cycle.length,
            area: p.area,
            gap: coil.gap,
            covered: crate::js::min(1.0, coil.cycle.length * inp.spacing / crate::js::max(1.0, p.area)),
        });
    }
    // a later lead's turn may have gone where an earlier coil is not: all loops are looked at together once more
    for i in 1..done.len() {
        for j in 0..i {
            if i >= inp.blocked.len() && path_clash(&done[i], &done[j], inp.od + 2.0) {
                return Err(fail("mep.ufh.err.join", &[("room", 0.0)]));
            }
        }
    }
    Ok(loops)
}

/// The floor a set of loops heats in one room (their coils' own areas).
fn heated(inp: &UfhInput, loops: &[UfhLoopOut], t: usize) -> f64 {
    loops.iter().filter(|l| l.target == t).map(|l| l.covered * l.area).sum::<f64>() / crate::js::max(1.0, room_area(&inp.targets[t]))
}

/// A room the leads cut in two gets a loop for the other side too, while there are outlets: kept only when it clearly
/// heats more.
fn fuller(
    inp: &UfhInput,
    g: &Grid,
    counts: &mut Vec<usize>,
    shift: f64,
    loops: Vec<UfhLoopOut>,
    radius: f64,
    z: f64,
    budget: &mut Budget,
) -> Vec<UfhLoopOut> {
    let mut best = loops;
    let nt = inp.targets.len();
    for t in 0..nt {
        if heated(inp, &best, t) >= 0.7 || budget.expired() || counts.iter().sum::<usize>() >= inp.manifold.free.len() {
            continue;
        }
        let mut more = counts.clone();
        more[t] += 1;
        budget.spend();
        let next = match attempt(inp, g, &mut more, shift, radius, z) {
            Ok(n) => n,
            Err(_) => continue,
        };
        if next.iter().all(|l| l.length <= inp.max_length)
            && heated(inp, &next, t) > heated(inp, &best, t) + 0.15
            && (0..nt).all(|j| j == t || heated(inp, &next, j) > heated(inp, &best, j) - 0.05)
        {
            best = next;
            counts[t] += 1;
        }
    }
    best
}

/// `planUfh(input)`: the whole floor's loops (or the first refusal that says why not).
pub fn plan_ufh(input: &UfhInput) -> Result<UfhPlan, UfhErr> {
    let z = input.z.unwrap_or(40.0);
    let radius = input.radius;
    if !(input.od > 0.0) || !(radius >= input.od * 2.0) {
        return Err(fail("mep.ufh.err.size", &[]));
    }
    if !(input.spacing >= 2.0 * radius - 0.01) {
        return Err(fail("mep.ufh.err.radius", &[("spacing", input.spacing), ("need", 2.0 * radius)]));
    }
    if !(input.clearance >= input.od) || !(input.max_length > 5000.0) || !(input.spacing <= 600.0) {
        return Err(fail("mep.ufh.err.size", &[]));
    }
    if input.targets.is_empty() {
        return Err(fail("mep.ufh.err.norooms", &[]));
    }
    if input.manifold.free.is_empty() {
        return Err(fail("mep.ufh.err.pairs", &[("need", 1.0), ("free", 0.0)]));
    }
    let mut last_error: Option<UfhErr> = None;
    let mut budget = Budget::of(input.budget);
    let shifts = [0.0_f64, -1.0, 1.0, -2.0, 2.0, -4.0, 4.0, -6.0, 6.0];
    let mut combos: Vec<(f64, f64)> = Vec::new();
    for spare in [0.0_f64, 3.0] {
        for x in shifts {
            combos.push((spare, x));
        }
    }
    for (spare, shift) in combos {
        // the shifted tries look for room in front of the manifold; other troubles get a few of them only
        if let Some(le) = &last_error
            && (budget.expired() || (le.key != "mep.ufh.err.front" && shift.abs() > 2.0))
        {
            continue;
        }
        let g = make_grid(input, shift)?;
        // first guess of how many loops a room needs, by its area and its distance
        let mut counts: Vec<usize> = input
            .targets
            .iter()
            .map(|t| {
                let bb = box_of(t.poly.iter().copied());
                let dist = ((bb[0] + bb[2]) / 2.0).abs() + ((bb[1] + bb[3]) / 2.0).abs();
                let spare_len = input.max_length
                    - crate::js::min(
                        input.max_length * 0.6,
                        2.0 * crate::js::max(0.0, dist - crate::js::max(bb[2] - bb[0], bb[3] - bb[1]) / 2.0),
                    );
                crate::js::max(1.0, (room_area(t) * 0.9 / input.spacing / spare_len).ceil()) as usize
            })
            .collect();
        let outcome: Result<UfhPlan, UfhErr> = (|| -> Result<UfhPlan, UfhErr> {
            let mut extra = 0.0_f64;
            let mut first: Option<UfhErr> = None;
            for _tries in 0..24 {
                budget.spend();
                match attempt(input, &g, &mut counts, shift, radius, z) {
                    Err(e) => {
                        // a lead that cannot be turned into its coil: the same room cut into one more loop often can
                        if matches!(e.key, "mep.ufh.err.join" | "mep.ufh.err.route" | "mep.ufh.err.nofit")
                            && extra < spare
                            && !budget.expired()
                            && counts.iter().sum::<usize>() < input.manifold.free.len()
                        {
                            if first.is_none() {
                                first = Some(e.clone());
                            }
                            extra += 1.0;
                            let ri = e.fill.get("room").copied().unwrap_or(0.0) as usize;
                            if ri < counts.len() {
                                counts[ri] += 1;
                            }
                            continue;
                        }
                        return Err(first.unwrap_or(e));
                    }
                    Ok(loops) => {
                        let over: Vec<&UfhLoopOut> = loops.iter().filter(|l| l.length > input.max_length).collect();
                        if over.is_empty() {
                            return Ok(UfhPlan {
                                loops: fuller(input, &g, &mut counts, shift, loops, radius, z, &mut budget),
                                radius: input.radius,
                            });
                        }
                        let worst = over.iter().copied().fold(over[0], |a, l| if l.length > a.length { l } else { a });
                        if worst.length - worst.coil_length > input.max_length * 0.85 {
                            return Err(fail(
                                "mep.ufh.err.leads",
                                &[("room", worst.target as f64), ("length", worst.length - worst.coil_length)],
                            ));
                        }
                        let mut ts: Vec<usize> = Vec::new();
                        for l in &over {
                            if !ts.contains(&l.target) {
                                ts.push(l.target);
                            }
                        }
                        for t in ts {
                            if t < counts.len() {
                                counts[t] += 1;
                            }
                        }
                    }
                }
            }
            Err(fail("mep.ufh.err.leads", &[("room", 0.0), ("length", input.max_length)]))
        })();
        match outcome {
            Ok(p) => return Ok(p),
            Err(e) => {
                if matches!(e.key, "mep.ufh.err.pairs" | "mep.ufh.err.leads" | "mep.ufh.err.low") {
                    return Err(e);
                }
                // the first reason is the one said (the shifted tries only look for room in front of the manifold)
                if last_error.is_none() || last_error.as_ref().is_some_and(|l| l.key == "mep.ufh.err.front") {
                    last_error = Some(e);
                }
            }
        }
    }
    Err(last_error.unwrap_or_else(|| fail("mep.ufh.err.front", &[])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    #[test]
    fn ufh_geom_areas_bends_fillet_and_clash_as_the_js() {
        // the plane
        let sq = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        assert!(in_poly(5.0, 5.0, &sq));
        assert!(!in_poly(15.0, 5.0, &sq));
        assert!(in_poly(5.0, 5.0, &sq[..] as &[[f64; 2]]));
        close(seg_dist(5.0, 5.0, [0.0, 0.0], [10.0, 0.0]), 5.0);
        close(edge_dist(5.0, 5.0, &sq), 5.0);
        close(edge_dist(15.0, 5.0, &sq), 5.0);
        close(poly_area(&sq), 100.0);
        close(poly_area(&sq.iter().rev().copied().collect::<Vec<_>>()), -100.0);
        // a room with a hole
        let room = UfhArea {
            id: "r".into(),
            poly: vec![[0.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]],
            holes: vec![vec![[5.0, 5.0], [10.0, 5.0], [10.0, 10.0], [5.0, 10.0]]],
        };
        close(room_area(&room), 400.0 - 25.0);
        assert_eq!(box_of([[1.0, 2.0], [3.0, 0.0]]), [1.0, 0.0, 3.0, 2.0]);
        // rectSegDist: apart, meeting, crossing
        close(rect_seg_dist([0.0, 0.0, 10.0, 10.0], [12.0, 5.0], [15.0, 5.0]), 2.0);
        close(rect_seg_dist([0.0, 0.0, 10.0, 10.0], [5.0, -1.0], [5.0, 11.0]), 0.0);
        close(rect_seg_dist([0.0, 0.0, 10.0, 10.0], [20.0, 20.0], [30.0, 20.0]), (10.0_f64).hypot(10.0));
        // clipBand / bandArea: the room cut to x in [2, 8] is 6 × 10 thick (less the hole if it lies inside)
        let room2 = UfhArea { id: "r2".into(), poly: vec![[2.0, 2.0], [8.0, 2.0], [8.0, 12.0], [2.0, 12.0]], holes: Vec::new() };
        close(band_area(&room2, 0, 2.0, 8.0), 60.0);
        close(band_area(&room, 0, 0.0, 12.0), 240.0 - 25.0);
        assert_eq!(clip_band(&sq, 0, 2.0, 8.0).len(), 4);

        // tidyPath: repeated points and straight middles dropped
        let tidy = tidy_path(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0]]);
        assert_eq!(tidy, vec![[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0]]);
        assert_eq!(tidy_path(&[[0.0, 0.0, 0.0], [0.2, 0.0, 0.0]]).len(), 1);

        // bendsOf: a right-angle corner at 1 m, radius 80
        let l = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]];
        let (bends, short) = bends_of(&l, 80.0);
        assert!(short.is_none(), "{short:?}");
        assert_eq!(bends.len(), 1);
        let b = &bends[0];
        assert_eq!(b.i, 1);
        close(b.angle, std::f64::consts::FRAC_PI_2);
        close(b.t, 80.0);
        assert_eq!(b.p0, [920.0, 0.0, 0.0]);
        close(b.p1[0], 1000.0);
        close(b.p1[1], 80.0);
        close(b.n[1], 1.0);
        close(b.center[0], 920.0);
        close(b.center[1], 80.0);
        close(b.mid[0], 920.0 + 80.0 * (std::f64::consts::FRAC_PI_4).sin());
        close(b.mid[1], 80.0 - 80.0 * (std::f64::consts::FRAC_PI_4).cos());
        // a leg too short for its two tangents
        let (_, short) = bends_of(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 50.0, 0.0]], 80.0);
        let s = short.unwrap();
        assert!(!s.back);
        assert_eq!((s.leg, s.at), (Some(1), Some([1000.0, 50.0, 0.0])));
        close(s.have, 50.0);
        close(s.need, 80.0);
        // a turn back on itself
        let (bends, short) = bends_of(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [0.0, 0.0, 0.0]], 80.0);
        assert!(bends.is_empty());
        let s = short.unwrap();
        assert!(s.back);
        assert_eq!(s.at, Some([1000.0, 0.0, 0.0]));

        // filletPath on the right angle: the leg, six arc steps (π/12), the leg
        let f = fillet_path(&l, 80.0, std::f64::consts::PI / 12.0);
        assert!(f.ok, "{:?}", f.short);
        assert_eq!(f.bends.len(), 1);
        close(f.bends[0].angle, std::f64::consts::FRAC_PI_2);
        close(f.bends[0].radius, 80.0);
        assert_eq!(f.pts.first(), Some(&[0.0, 0.0, 0.0]));
        assert_eq!(f.pts.last(), Some(&[1000.0, 1000.0, 0.0]));
        assert_eq!(f.pts.len(), 9, "start, the corner, six arc points and the end");
        close(f.length, 920.0 + 80.0 * std::f64::consts::FRAC_PI_2 + 920.0);
        close(f.pts[1][0], 920.0);
        close(f.pts[7][0], 1000.0);
        close(f.pts[7][1], 80.0);
        // a short leg: not ok, with what was wrong
        let fs = fillet_path(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 50.0, 0.0]], 80.0, std::f64::consts::PI / 12.0);
        assert!(!fs.ok);
        assert_eq!(fs.short.unwrap().leg, Some(1));

        // pathClash: crossing paths clash, far ones do not; a path against itself leaves neighbours out; a U touching
        // itself clashes
        let pa = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1800.0, 0.0, 0.0]];
        let cross = vec![[700.0, -100.0, 0.0], [700.0, 100.0, 0.0]];
        assert!(path_clash(&pa, &cross, 18.0));
        let far = vec![[0.0, 500.0, 0.0], [1000.0, 500.0, 0.0]];
        assert!(!path_clash(&pa, &far, 18.0));
        assert!(!path_clash(&pa, &pa, 18.0), "a straight path never clashes with itself");
        let closed = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0], [0.0, 1000.0, 0.0], [0.0, 0.0, 0.0]];
        assert!(path_clash(&closed, &closed, 18.0), "a closed path comes back to its start");
    }
    #[test]
    fn plan_ufh_refusals_and_a_simple_room_as_the_js() {
        let room =
            UfhArea { id: "r".into(), poly: vec![[-1000.0, 0.0], [5000.0, 0.0], [5000.0, 4000.0], [-1000.0, 4000.0]], holes: Vec::new() };
        // the manifold at the origin: four outlets (pitch 50, main 1": width 370), ports at z = 240 (placed 300 less 60)
        let xs = [-75.0, -25.0, 25.0, 75.0];
        let mut ports: HashMap<usize, UfhPort> = HashMap::new();
        for n in 1..=4usize {
            ports.insert(n, UfhPort { flow: [xs[n - 1], 60.0, 240.0], ret: [xs[n - 1], 140.0, 240.0] });
        }
        let manifold = UfhManifold { count: 4, width: 370.0, free: vec![1, 2, 3, 4], ports: ports.clone() };
        let mk = |spacing: f64, radius: f64, od: f64, clearance: f64| UfhInput {
            rooms: vec![room.clone()],
            targets: vec![room.clone()],
            passages: Vec::new(),
            obstacles: Vec::new(),
            walls: Vec::new(),
            open: false,
            blocked: Vec::new(),
            manifold: manifold.clone(),
            spacing,
            clearance,
            od,
            radius,
            max_length: 100000.0,
            z: Some(40.0),
            pattern: Some("meander".into()),
            budget: None,
        };
        // the refusals
        assert_eq!(plan_ufh(&mk(200.0, 80.0, 0.0, 100.0)).unwrap_err(), fail("mep.ufh.err.size", &[]));
        assert_eq!(plan_ufh(&mk(200.0, 20.0, 16.0, 100.0)).unwrap_err().key, "mep.ufh.err.size"); // radius < 2·od = 32
        let e = plan_ufh(&mk(100.0, 80.0, 16.0, 100.0)).unwrap_err();
        assert_eq!(e.key, "mep.ufh.err.radius");
        assert_eq!(e.fill.get("spacing").copied(), Some(100.0));
        assert_eq!(e.fill.get("need").copied(), Some(160.0));
        assert_eq!(plan_ufh(&mk(200.0, 80.0, 16.0, 10.0)).unwrap_err().key, "mep.ufh.err.size"); // clearance < od
        let mut no_targets = mk(200.0, 80.0, 16.0, 100.0);
        no_targets.targets.clear();
        assert_eq!(plan_ufh(&no_targets).unwrap_err().key, "mep.ufh.err.norooms");
        let mut no_free = mk(200.0, 80.0, 16.0, 100.0);
        no_free.manifold.free.clear();
        let e = plan_ufh(&no_free).unwrap_err();
        assert_eq!((e.key, e.fill.get("need").copied(), e.fill.get("free").copied()), ("mep.ufh.err.pairs", Some(1.0), Some(0.0)));

        // a 6 m × 4 m room: loops, each on its own outlet, from that outlet's flow port to its return port
        let plan = plan_ufh(&mk(200.0, 80.0, 16.0, 100.0)).unwrap();
        assert_eq!(plan.radius, 80.0);
        assert!(!plan.loops.is_empty());
        let mut outlets: Vec<usize> = Vec::new();
        for l in &plan.loops {
            assert_eq!(l.target, 0);
            assert!(manifold.free.contains(&l.outlet), "outlet {}", l.outlet);
            assert!(!outlets.contains(&l.outlet), "each loop on its own outlet");
            outlets.push(l.outlet);
            let port = &ports[&l.outlet];
            assert_eq!(l.points[0], port.flow, "starts at the outlet's flow port");
            assert_eq!(l.points[l.points.len() - 1], port.ret, "ends at its return port");
            assert!(l.points.len() >= 4, "{} points", l.points.len());
            assert!(l.length > 0.0 && l.length <= 100000.0, "length {}", l.length);
            assert!(l.coil_length > 0.0, "coil {}", l.coil_length);
            assert!(l.area > 0.0);
            assert!(l.covered > 0.0 && l.covered <= 1.0, "covered {}", l.covered);
            assert!(l.gap[0] > 0.0 && l.gap[1] >= l.gap[0], "gap {:?}", l.gap);
            assert!(l.points.iter().all(|p| p.iter().all(|v| v.is_finite())));
        }
        // the Node oracle's numbers for this very input (app/mep/ufh-geom.js): two loops, bit for bit
        assert_eq!(plan.loops.len(), 2);
        let lp0 = &plan.loops[0];
        assert_eq!((lp0.outlet, lp0.points.len()), (1, 50));
        assert!((lp0.length - 50453.31284407502).abs() < 1e-6, "{}", lp0.length);
        assert!((lp0.coil_length - 49199.999999994514).abs() < 1e-6, "{}", lp0.coil_length);
        assert!((lp0.area - 11999999.999989085).abs() < 1e-3, "{}", lp0.area);
        assert!((lp0.covered - 0.8200000000006544).abs() < 1e-9, "{}", lp0.covered);
        assert!((lp0.gap[0] - 186.66666666648462).abs() < 1e-6 && (lp0.gap[1] - 200.0).abs() < 1e-9);
        let lp1 = &plan.loops[1];
        assert_eq!((lp1.outlet, lp1.points.len()), (2, 78));
        assert!((lp1.length - 67175.02768325686).abs() < 1e-6, "{}", lp1.length);
        assert!((lp1.coil_length - 62746.66666667281).abs() < 1e-6, "{}", lp1.coil_length);
        assert!((lp1.covered - 1.0).abs() < 1e-12);
        assert!((lp1.gap[0] - 186.66666666684796).abs() < 1e-6 && (lp1.gap[1] - 200.0).abs() < 1e-9);
        let mid = lp0.points[lp0.points.len() / 2];
        assert!((mid[0] - 220.0).abs() < 1e-9 && (mid[1] - 3900.0).abs() < 1e-9 && (mid[2] - 40.0).abs() < 1e-9, "{mid:?}");
        // the spiral pattern plans the same room too (the oracle's numbers again)
        let mut spiral = mk(200.0, 80.0, 16.0, 100.0);
        spiral.pattern = Some("spiral".into());
        let sp = plan_ufh(&spiral).unwrap();
        assert_eq!(sp.loops.len(), 2);
        assert_eq!((sp.loops[0].outlet, sp.loops[0].points.len()), (1, 49));
        assert!((sp.loops[0].length - 49213.96813338179).abs() < 1e-6, "{}", sp.loops[0].length);
        assert!((sp.loops[0].coil_length - 47919.99999997702).abs() < 1e-6, "{}", sp.loops[0].coil_length);
        assert!((sp.loops[0].covered - 0.7986666666670102).abs() < 1e-9, "{}", sp.loops[0].covered);
        assert_eq!((sp.loops[1].outlet, sp.loops[1].points.len()), (2, 59));
        assert!((sp.loops[1].length - 66442.36945828225).abs() < 1e-6, "{}", sp.loops[1].length);
        assert!((sp.loops[1].coil_length - 61306.666666692385).abs() < 1e-6, "{}", sp.loops[1].coil_length);
        assert!((sp.loops[1].covered - 1.0).abs() < 1e-12);
        let smid = sp.loops[0].points[sp.loops[0].points.len() / 2];
        assert!((smid[0] + 340.0).abs() < 1e-9 && (smid[1] - 3300.0).abs() < 1e-9 && (smid[2] - 40.0).abs() < 1e-9, "{smid:?}");
    }
}
