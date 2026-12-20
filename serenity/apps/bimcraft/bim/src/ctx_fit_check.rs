//! fit-check.js — does furniture fit a measured room? (0.13 MW.64; the JavaScript 0.14.0 `app/fit-check.js`). No DOM,
//! imports only furnish.js. Plan millimetres, angles in degrees, counter-clockwise from +x, like furnish.js.
//!
//!   check_fit(room { poly, holes? }, pieces [{ id, family, x, y, rot, w, d, h, kind? }], opts)
//!       → { rows: [{ id, check, need, got, ok, at, zone, door?, other?, window? }], ok, walk }
//!       checks per piece: inside (got = how far it sticks out), overlap (got = the depth of the overlap, `other` = the
//!       id), front (free depth in front against need), door (got = how far it stands in a door's swing zone, `door` =
//!       1-based), window (a tall piece in front of a window), way (the widest path from a door to the front of the
//!       piece, against `walk`). The frame of a piece is furnish.js's: x across (centred), y from the front (0) to the
//!       back (d); a family furnish.js does not know is centred on (x, y) with its front along rot.
//!   will_it_fit(room, existing, { w, d, h, family?, kind? }, opts) → { ok, place, rows, miss, passes_door, tried }
//!   passes_door({ w, d, h }, { w, h }) → { ok, how: 'upright' | 'on its side' | null, … }
//!   fit_problems(result, { id, label, t }) → [problem]  the shared Problems shape, severity note
//!
//! Open: `willItFitSteps` (the JS generator that yields before each place measured, so the page can show progress) —
//! `will_it_fit` runs the same search straight through.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::{HashMap, HashSet};

use serde_json::Value as J;

use std::collections::BTreeMap;

use crate::ctx_furnish::{
    Door, Footprint, Quad, Window, boxes_overlap, dist_to_segment, door_zones, footprint, inside, msg, piece_def, poly_area, rect_in_room,
    room_edges, window_zones,
};
use crate::js::{jn, num_str, round};

pub const GENERIC_CLEAR: f64 = 600.0;
pub const WALK: f64 = 800.0;

fn rad(d: f64) -> f64 {
    (d * std::f64::consts::PI) / 180.0
}
fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn r0(v: f64) -> f64 {
    round(v)
}
fn centre(rect: &Quad) -> [f64; 2] {
    let mut x = 0.0;
    let mut y = 0.0;
    for q in rect {
        x += q[0];
        y += q[1];
    }
    [x / rect.len() as f64, y / rect.len() as f64]
}

/// A room to fit furniture into: its inner faces (anticlockwise or not) and its holes.
#[derive(Debug, Clone, Default)]
pub struct FitRoom {
    pub poly: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
}

/// One piece of furniture in the room.
#[derive(Debug, Clone, Default)]
pub struct FitPiece {
    pub id: Option<String>,
    pub family: Option<String>,
    pub kind: Option<String>,
    pub x: f64,
    pub y: f64,
    pub rot: f64,
    pub w: f64,
    pub d: f64,
    pub h: f64,
}

impl FitPiece {
    fn family(&self) -> &str {
        self.family.as_deref().unwrap_or("")
    }
}

/// A door of the fit check (its swing zone and, for passing a piece, its height).
#[derive(Debug, Clone, Default)]
pub struct FitDoor {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: Option<f64>,
}

/// The fit options. `clearances` may give a depth by kind or family; `only` limits the checks/steps to one piece id.
#[derive(Debug, Clone)]
pub struct FitOpts {
    pub doors: Vec<FitDoor>,
    pub windows: Vec<Window>,
    pub walk: f64,
    pub clearances: HashMap<String, f64>,
    pub bisect: bool,
    pub only: Option<String>,
    pub no_way: bool,
    pub door_height: Option<f64>,
}

impl Default for FitOpts {
    fn default() -> Self {
        FitOpts {
            doors: Vec::new(),
            windows: Vec::new(),
            walk: WALK,
            clearances: HashMap::new(),
            bisect: true,
            only: None,
            no_way: false,
            door_height: None,
        }
    }
}

/// One check row of `check_fit`.
#[derive(Debug, Clone, PartialEq)]
pub struct FitRow {
    pub id: String,
    pub check: &'static str,
    pub need: f64,
    pub got: f64,
    pub ok: bool,
    pub at: [f64; 2],
    pub zone: Option<Quad>,
    pub other: Option<String>,
    pub door: Option<usize>,
    pub window: Option<usize>,
}

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { jn(x) }
}

fn quad_json(q: &Quad) -> J {
    J::Array(q.iter().map(|p| J::Array(vec![jnum(p[0]), jnum(p[1])])).collect())
}

impl FitRow {
    pub fn to_json(&self) -> J {
        let mut o = serde_json::Map::new();
        o.insert("id".into(), J::String(self.id.clone()));
        o.insert("check".into(), J::String(self.check.into()));
        o.insert("need".into(), jnum(self.need));
        o.insert("got".into(), jnum(self.got));
        o.insert("ok".into(), J::Bool(self.ok));
        o.insert("at".into(), J::Array(vec![jnum(self.at[0]), jnum(self.at[1])]));
        o.insert(
            "zone".into(),
            match &self.zone {
                Some(z) => quad_json(z),
                None => J::Null,
            },
        );
        if let Some(o2) = &self.other {
            o.insert("other".into(), J::String(o2.clone()));
        }
        if let Some(d) = self.door {
            o.insert("door".into(), J::from(d));
        }
        if let Some(w) = self.window {
            o.insert("window".into(), J::from(w));
        }
        J::Object(o)
    }
}

/// The result of `check_fit`.
#[derive(Debug, Clone, PartialEq)]
pub struct FitResult {
    pub rows: Vec<FitRow>,
    pub ok: bool,
    pub walk: f64,
    pub reason: Option<&'static str>,
}

impl FitResult {
    pub fn to_json(&self) -> J {
        let mut o = serde_json::Map::new();
        o.insert("rows".into(), J::Array(self.rows.iter().map(FitRow::to_json).collect()));
        o.insert("ok".into(), J::Bool(self.ok));
        o.insert("walk".into(), jnum(self.walk));
        if let Some(r) = self.reason {
            o.insert("reason".into(), J::String(r.into()));
        }
        J::Object(o)
    }
}

fn anticlockwise(room: &FitRoom) -> (Vec<[f64; 2]>, Vec<Vec<[f64; 2]>>) {
    let mut poly = room.poly.clone();
    if poly_area(&poly) < 0.0 {
        poly.reverse();
    }
    (poly, room.holes.clone())
}

fn centred_rect(p: &FitPiece) -> Quad {
    let c = rad(p.rot).cos();
    let s = rad(p.rot).sin();
    [[-p.w / 2.0, -p.d / 2.0], [p.w / 2.0, -p.d / 2.0], [p.w / 2.0, p.d / 2.0], [-p.w / 2.0, p.d / 2.0]]
        .map(|[u, v]| [p.x + u * c - v * s, p.y + u * s + v * c])
}

/// `pieceRect(p)`: the four plan corners of a piece (furnish.js's frame for the families it knows, else centred).
pub fn piece_rect(p: &FitPiece) -> Quad {
    if piece_def(p.family()).is_some() {
        footprint(&Footprint { family: p.family().to_string(), x: p.x, y: p.y, rot: p.rot, w: p.w, d: p.d })
    } else {
        centred_rect(p)
    }
}

/// The way a piece faces (unit vector) and its front-centre point.
fn front_of(p: &FitPiece, rect: &Quad) -> ([f64; 2], [f64; 2]) {
    let f = [rad(p.rot).sin(), -rad(p.rot).cos()];
    let mid = centre(rect);
    let mut best: Option<(f64, [f64; 2])> = None;
    for i in 0..4 {
        let a = rect[i];
        let b = rect[(i + 1) % 4];
        let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let v = (m[0] - mid[0]) * f[0] + (m[1] - mid[1]) * f[1];
        if best.as_ref().is_none_or(|x| v > x.0) {
            best = Some((v, m));
        }
    }
    (f, best.map_or(mid, |x| x.1))
}

/// The strip `depth` deep and the piece's width wide, in front of its front edge.
fn front_strip(p: &FitPiece, rect: &Quad, depth: f64) -> Quad {
    let (f, at) = front_of(p, rect);
    let n = [-f[1], f[0]];
    let hw = p.w / 2.0;
    [
        [at[0] - n[0] * hw, at[1] - n[1] * hw],
        [at[0] + n[0] * hw, at[1] + n[1] * hw],
        [at[0] + n[0] * hw + f[0] * depth, at[1] + n[1] * hw + f[1] * depth],
        [at[0] - n[0] * hw + f[0] * depth, at[1] - n[1] * hw + f[1] * depth],
    ]
}

/// Penetration depth of two convex rectangles (the least overlap over the separating axes); 0 when apart.
fn depth_of(a: &Quad, b: &Quad) -> f64 {
    let mut least = f64::INFINITY;
    for poly in [a, b] {
        for i in 0..2 {
            let e = sub(poly[i + 1], poly[i]);
            let l = e[0].hypot(e[1]);
            let l = if l != 0.0 { l } else { 1.0 };
            let ax = [-e[1] / l, e[0] / l];
            let pr = |q: &Quad| -> [f64; 2] {
                let mut lo = f64::INFINITY;
                let mut hi = f64::NEG_INFINITY;
                for x in q {
                    let v = x[0] * ax[0] + x[1] * ax[1];
                    if v < lo {
                        lo = v;
                    }
                    if v > hi {
                        hi = v;
                    }
                }
                [lo, hi]
            };
            let [a0, a1] = pr(a);
            let [b0, b1] = pr(b);
            let o = a1.min(b1) - a0.max(b0);
            if o <= 0.0 {
                return 0.0;
            }
            if o < least {
                least = o;
            }
        }
    }
    least
}

fn dist_to_poly(pt: [f64; 2], poly: &[[f64; 2]]) -> f64 {
    let mut m = f64::INFINITY;
    let n = poly.len();
    for i in 0..n {
        m = m.min(dist_to_segment(pt, poly[i], poly[(i + 1) % n]));
    }
    m
}

fn point_to_rect(pt: [f64; 2], rect: &Quad) -> f64 {
    if inside(rect, pt) { 0.0 } else { dist_to_poly(pt, rect) }
}

/// How far a rectangle sticks out of the room: the farthest corner outside, or into a hole.
fn stick_out(room: &FitRoom, poly: &[[f64; 2]], holes: &[Vec<[f64; 2]>], rect: &Quad) -> f64 {
    let m = centre(rect);
    let pull = |q: [f64; 2]| -> [f64; 2] {
        let dx = m[0] - q[0];
        let dy = m[1] - q[1];
        let l = dx.hypot(dy);
        let l = if l != 0.0 { l } else { 1.0 };
        [q[0] + (dx / l) * 2.0, q[1] + (dy / l) * 2.0]
    };
    let mut out = 0.0f64;
    for q in rect {
        let p = pull(*q);
        if !inside(poly, p) {
            out = out.max(dist_to_poly(p, poly) + 2.0);
        }
        for h in holes {
            if inside(h, p) {
                out = out.max(dist_to_poly(p, h) + 2.0);
            }
        }
    }
    if out == 0.0 && !rect_in_room(poly, holes, rect) {
        for i in 0..4 {
            let a = rect[i];
            let b = rect[(i + 1) % 4];
            let m2 = pull([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
            if !inside(poly, m2) {
                out = out.max(dist_to_poly(m2, poly));
            }
            for h in holes {
                if inside(h, m2) {
                    out = out.max(dist_to_poly(m2, h));
                }
            }
        }
        out = out.max(1.0);
    }
    let _ = room;
    out
}

fn strip_clear(poly: &[[f64; 2]], holes: &[Vec<[f64; 2]>], strip: &Quad, others: &[Quad]) -> bool {
    if !rect_in_room(poly, holes, strip) {
        return false;
    }
    !others.iter().any(|o| boxes_overlap(strip, o, 1.0))
}

fn free_depth(poly: &[[f64; 2]], holes: &[Vec<[f64; 2]>], p: &FitPiece, rect: &Quad, others: &[Quad], cap: f64) -> f64 {
    if !strip_clear(poly, holes, &front_strip(p, rect, 1.0), others) {
        return 0.0;
    }
    if strip_clear(poly, holes, &front_strip(p, rect, cap), others) {
        return cap;
    }
    let mut lo = 1.0f64;
    let mut hi = cap;
    while hi - lo > 1.0 {
        let mid = (lo + hi) / 2.0;
        if strip_clear(poly, holes, &front_strip(p, rect, mid), others) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo.floor()
}

fn need_of(p: &FitPiece, clearances: &HashMap<String, f64>) -> f64 {
    if let Some(k) = &p.kind {
        if let Some(v) = clearances.get(k) {
            if v.is_finite() {
                return *v;
            }
        }
    }
    if let Some(v) = clearances.get(p.family()) {
        if v.is_finite() {
            return *v;
        }
    }
    piece_def(p.family()).map_or(GENERIC_CLEAR, |d| d.clear)
}

fn is_tall(p: &FitPiece) -> bool {
    match piece_def(p.family()) {
        Some(d) => d.tall,
        None => p.h >= 1200.0,
    }
}

fn has_front(p: &FitPiece) -> bool {
    !matches!(piece_def(p.family()).map(|d| d.at), Some("free") | Some("tuck"))
}

// ---- the way check: room grid, distance fields, flood
struct WayGrid {
    x0: f64,
    y0: f64,
    cell: f64,
    nx: usize,
    ny: usize,
    in_room: Vec<u8>,
    d_wall: Vec<f64>,
    in_door: Vec<u8>,
}

struct Field {
    i0: isize,
    i1: isize,
    j0: isize,
    j1: isize,
    w: usize,
    data: Vec<f64>,
}

#[derive(Default)]
struct FitCache {
    grid: Option<WayGrid>,
    fields: HashMap<String, Field>,
    base: HashMap<String, Vec<f64>>,
    /// The pieces already in the room (for `will_it_fit`), by their rect key.
    stable: Option<HashSet<String>>,
    scratch: Option<Vec<f64>>,
    cap: f64,
}

/// Grid of the room for the way check: cell centres inside the room with their distance to the walls.
fn way_grid(poly: &[[f64; 2]], holes: &[Vec<[f64; 2]>], door_rects: &[Quad]) -> WayGrid {
    let xs: Vec<f64> = poly.iter().map(|q| q[0]).collect();
    let ys: Vec<f64> = poly.iter().map(|q| q[1]).collect();
    let minf = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
    let maxf = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let (x0, x1, y0, y1) = (minf(&xs), maxf(&xs), minf(&ys), maxf(&ys));
    let cell = 10.0f64.max(((((x1 - x0) * (y1 - y0)) / 110000.0).sqrt() / 5.0).ceil() * 5.0);
    let nx = (((x1 - x0) / cell).ceil()).max(0.0) as usize;
    let ny = (((y1 - y0) / cell).ceil()).max(0.0) as usize;
    let mut in_room = vec![0u8; nx * ny];
    let mut d_wall = vec![0.0f64; nx * ny];
    let mut in_door = vec![0u8; nx * ny];
    let mut rings: Vec<&[[f64; 2]]> = Vec::new();
    rings.push(poly);
    for h in holes {
        rings.push(h);
    }
    for j in 0..ny {
        for i in 0..nx {
            let p = [x0 + (i as f64 + 0.5) * cell, y0 + (j as f64 + 0.5) * cell];
            let k = j * nx + i;
            if !inside(poly, p) || holes.iter().any(|h| inside(h, p)) {
                continue;
            }
            in_room[k] = 1;
            let mut m = f64::INFINITY;
            for r in &rings {
                m = m.min(dist_to_poly(p, r));
            }
            d_wall[k] = m;
            if door_rects.iter().any(|dr| inside(dr, p)) {
                in_door[k] = 1;
            }
        }
    }
    WayGrid { x0, y0, cell, nx, ny, in_room, d_wall, in_door }
}

fn cell_of(g: &WayGrid, p: [f64; 2]) -> isize {
    let i = ((p[0] - g.x0) / g.cell).floor() as isize;
    let j = ((p[1] - g.y0) / g.cell).floor() as isize;
    if i < 0 || j < 0 || i >= g.nx as isize || j >= g.ny as isize { -1 } else { j * g.nx as isize + i }
}

/// Can a path `width` wide go from `start` to `goal` (4-connected flood; cells nearer than width / 2 to a wall or
/// to an obstacle are shut)?
fn can_pass(g: &WayGrid, d_obst: &[f64], start: [f64; 2], goal: [f64; 2], width: f64) -> bool {
    let half = width / 2.0 - g.cell / 2.0;
    let ok = |k: usize| g.in_room[k] != 0 && d_obst[k] >= half && (g.in_door[k] != 0 || g.d_wall[k] >= half);
    let s = cell_of(g, start);
    if s < 0 || g.in_room[s as usize] == 0 {
        return false;
    }
    let mut seen = vec![0u8; g.nx * g.ny];
    let mut queue: Vec<usize> = Vec::new();
    let push = |k: isize, seen: &mut Vec<u8>, queue: &mut Vec<usize>| {
        if k >= 0 && (k as usize) < seen.len() && seen[k as usize] == 0 && ok(k as usize) {
            seen[k as usize] = 1;
            queue.push(k as usize);
        }
    };
    push(s, &mut seen, &mut queue);
    let reach = (g.cell * 1.5).max(1.0).powi(2);
    while let Some(k) = queue.pop() {
        let i = k % g.nx;
        let j = (k - i) / g.nx;
        let cx = g.x0 + (i as f64 + 0.5) * g.cell - goal[0];
        let cy = g.y0 + (j as f64 + 0.5) * g.cell - goal[1];
        if cx * cx + cy * cy <= reach {
            return true;
        }
        if i > 0 {
            push(k as isize - 1, &mut seen, &mut queue);
        }
        if i < g.nx - 1 {
            push(k as isize + 1, &mut seen, &mut queue);
        }
        if j > 0 {
            push(k as isize - g.nx as isize, &mut seen, &mut queue);
        }
        if j < g.ny - 1 {
            push(k as isize + g.nx as isize, &mut seen, &mut queue);
        }
    }
    false
}

fn rect_key(rect: &Quad) -> String {
    rect.iter().map(|q| format!("{},{}", num_str(q[0]), num_str(q[1]))).collect::<Vec<_>>().join(";")
}

/// How far the room's cells are from one rectangle, only inside the rectangle's box grown by `cap`.
fn field_of(fields: &mut HashMap<String, Field>, cap: f64, g: &WayGrid, rect: &Quad, keep: bool) -> Field {
    let key = rect_key(rect);
    if let Some(f) = fields.get(&key) {
        return Field { i0: f.i0, i1: f.i1, j0: f.j0, j1: f.j1, w: f.w, data: f.data.clone() };
    }
    let xs: Vec<f64> = rect.iter().map(|q| q[0]).collect();
    let ys: Vec<f64> = rect.iter().map(|q| q[1]).collect();
    let minf = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
    let maxf = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let i0 = 0isize.max(((minf(&xs) - cap - g.x0) / g.cell).floor() as isize);
    let i1 = (g.nx as isize - 1).min(((maxf(&xs) + cap - g.x0) / g.cell).floor() as isize);
    let j0 = 0isize.max(((minf(&ys) - cap - g.y0) / g.cell).floor() as isize);
    let j1 = (g.ny as isize - 1).min(((maxf(&ys) + cap - g.y0) / g.cell).floor() as isize);
    let w = (i1 - i0 + 1).max(0) as usize;
    let h = (j1 - j0 + 1).max(0) as usize;
    let mut data = vec![f64::INFINITY; w * h];
    if w > 0 {
        for j in j0..=j1 {
            for i in i0..=i1 {
                let k = j as usize * g.nx + i as usize;
                if i < 0 || j < 0 || k >= g.in_room.len() || g.in_room[k] == 0 {
                    continue;
                }
                data[(j - j0) as usize * w + (i - i0) as usize] =
                    point_to_rect([g.x0 + (i as f64 + 0.5) * g.cell, g.y0 + (j as f64 + 0.5) * g.cell], rect);
            }
        }
    }
    let f = Field { i0, i1, j0, j1, w, data };
    if keep {
        fields.insert(key, Field { i0, i1, j0, j1, w, data: f.data.clone() });
    }
    f
}

/// `dObst[k] = min(dObst[k], field)` over the field's box.
fn merge_field(g: &WayGrid, d_obst: &mut [f64], f: &Field) {
    for j in f.j0..=f.j1 {
        for i in f.i0..=f.i1 {
            if i < 0 || j < 0 {
                continue;
            }
            let k = j as usize * g.nx + i as usize;
            let o = (j - f.j0) as usize * f.w + (i - f.i0) as usize;
            if k < d_obst.len() && o < f.data.len() && f.data[o] < d_obst[k] {
                d_obst[k] = f.data[o];
            }
        }
    }
}

fn tucked(p: &FitPiece, q: &FitPiece) -> bool {
    match piece_def(q.family()) {
        Some(d) => d.at == "tuck" && d.to == p.family.as_deref(),
        None => false,
    }
}

/// `checkFit(room, pieces, opts)`.
pub fn check_fit(room_in: &FitRoom, pieces_in: &[FitPiece], opts: &FitOpts, cache: Option<&mut FitCache>) -> FitResult {
    let mut rows: Vec<FitRow> = Vec::new();
    if room_in.poly.len() < 3 {
        return FitResult { rows, ok: false, walk: opts.walk, reason: Some("noroom") };
    }
    let (poly, holes) = anticlockwise(room_in);
    let room = FitRoom { poly: poly.clone(), holes: holes.clone() };
    let edges = room_edges(&poly);
    let norm: Vec<FitPiece> = pieces_in
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut q = p.clone();
            if q.id.is_none() {
                q.id = Some(format!("p{}", i + 1));
            }
            q
        })
        .collect();
    let rects: Vec<Quad> = norm.iter().map(piece_rect).collect();
    let doors: Vec<Door> = opts.doors.iter().map(|d| Door { x: d.x, y: d.y, w: d.w }).collect();
    let dz = door_zones(&edges, &doors);
    let wz = window_zones(&edges, &opts.windows);
    let want = |p: &FitPiece| opts.only.as_deref().is_none_or(|o| Some(o) == p.id.as_deref());
    let mut local_cache;
    let cache: &mut FitCache = match cache {
        Some(c) => c,
        None => {
            local_cache = FitCache::default();
            &mut local_cache
        }
    };
    cache.cap = cache.cap.max((if opts.bisect { 3000.0 } else { opts.walk }) / 2.0 + 100.0);
    let push = |rows: &mut Vec<FitRow>,
                p: &FitPiece,
                check: &'static str,
                need: f64,
                got: f64,
                ok: bool,
                zone: Option<Quad>,
                other: Option<String>,
                door: Option<usize>,
                window: Option<usize>| {
        let idx = norm.iter().position(|q| q.id == p.id).unwrap_or(0);
        let c = centre(&rects[idx]);
        rows.push(FitRow {
            id: p.id.clone().unwrap_or_default(),
            check,
            need,
            got,
            ok,
            at: [r0(c[0]), r0(c[1])],
            zone,
            other,
            door,
            window,
        });
    };
    for (pi, p) in norm.iter().enumerate() {
        if !want(p) {
            continue;
        }
        let rect = rects[pi];
        // inside
        let out = stick_out(&room, &poly, &holes, &rect);
        push(&mut rows, p, "inside", 0.0, r0(out), out == 0.0, Some(rect), None, None, None);
        // overlap
        for (qi, q) in norm.iter().enumerate() {
            if qi == pi || (opts.only.is_none() && qi < pi) {
                continue;
            }
            let dep = depth_of(&rect, &rects[qi]);
            if dep > 1.0 {
                push(&mut rows, p, "overlap", 0.0, r0(dep), false, Some(rect), Some(q.id.clone().unwrap_or_default()), None, None);
            }
        }
        // front
        let others: Vec<Quad> = norm.iter().enumerate().filter(|(qi, q)| *qi != pi && !tucked(p, q)).map(|(qi, _)| rects[qi]).collect();
        let need = if has_front(p) { need_of(p, &opts.clearances) } else { 0.0 };
        if need > 0.0 {
            let got = free_depth(&poly, &holes, p, &rect, &others, (need * 2.0).max(3000.0));
            push(&mut rows, p, "front", need, got, got >= need, Some(front_strip(p, &rect, need)), None, None, None);
        }
        // door swing
        if !dz.is_empty() {
            let mut worst = (0.0f64, -1isize);
            for (k, z) in dz.iter().enumerate() {
                let dep = depth_of(&rect, z);
                if dep > worst.0 {
                    worst = (dep, k as isize);
                }
            }
            let k = worst.1;
            let zone = Some(if k < 0 { dz[0] } else { dz[k as usize] });
            push(
                &mut rows,
                p,
                "door",
                0.0,
                if k < 0 { 0.0 } else { r0(worst.0) },
                k < 0,
                zone,
                None,
                Some(if k < 0 { 1 } else { k as usize + 1 }),
                None,
            );
        }
        // window
        if !wz.is_empty() && is_tall(p) {
            let mut worst = (0.0f64, -1isize);
            for (k, z) in wz.iter().enumerate() {
                if z.sill < p.h {
                    let dep = depth_of(&rect, &z.rect);
                    if dep > worst.0 {
                        worst = (dep, k as isize);
                    }
                }
            }
            let k = worst.1;
            let zone = Some(if k < 0 { wz[0].rect } else { wz[k as usize].rect });
            push(
                &mut rows,
                p,
                "window",
                0.0,
                if k < 0 { 0.0 } else { r0(worst.0) },
                k < 0,
                zone,
                None,
                None,
                Some(if k < 0 { 1 } else { k as usize + 1 }),
            );
        }
        // way from a door to the front of the piece
        if !doors.is_empty() && need > 0.0 && !opts.no_way {
            if cache.grid.is_none() {
                cache.grid = Some(way_grid(&poly, &holes, &dz));
            }
            let keep_idx: Vec<usize> = norm.iter().enumerate().filter(|(qi, q)| *qi != pi && !tucked(p, q)).map(|(qi, _)| qi).collect();
            let stable = cache.stable.clone();
            let key_of = |qi: usize| rect_key(&rects[qi]);
            let stay: Vec<usize> =
                keep_idx.iter().copied().filter(|qi| stable.as_ref().is_some_and(|s| s.contains(&key_of(*qi)))).collect();
            let moving: Vec<usize> = keep_idx.iter().copied().filter(|qi| !stay.contains(qi)).collect();
            let bkey = format!("{}#{}", stay.iter().map(|qi| key_of(*qi)).collect::<Vec<_>>().join("|"), num_str(cache.cap));
            let nx = cache.grid.as_ref().map_or(0, |g| g.nx);
            let ny = cache.grid.as_ref().map_or(0, |g| g.ny);
            let base: Vec<f64> = match cache.base.get(&bkey) {
                Some(b) => b.clone(),
                None => {
                    let mut base = vec![f64::INFINITY; nx * ny];
                    if cache.grid.is_some() {
                        for &qi in &stay {
                            let (f, g) = {
                                let g = cache.grid.as_ref();
                                match g {
                                    Some(g) => (field_of(&mut cache.fields, cache.cap, g, &rects[qi], true), Some(g)),
                                    None => (Field { i0: 0, i1: -1, j0: 0, j1: -1, w: 0, data: Vec::new() }, None),
                                }
                            };
                            if let Some(g) = g {
                                merge_field(g, &mut base, &f);
                            }
                        }
                        if let Some(g) = cache.grid.as_ref() {
                            for k in 0..base.len() {
                                if g.in_room[k] == 0 {
                                    base[k] = 0.0;
                                }
                            }
                        }
                    }
                    if stable.is_some() {
                        cache.base.insert(bkey.clone(), base.clone());
                    }
                    base
                }
            };
            let mut d_obst = base.clone();
            if !moving.is_empty() {
                for &qi in &moving {
                    let f = match cache.grid.as_ref() {
                        Some(g) => Some(field_of(&mut cache.fields, cache.cap, g, &rects[qi], false)),
                        None => None,
                    };
                    if let (Some(g), Some(f)) = (cache.grid.as_ref(), f) {
                        merge_field(g, &mut d_obst, &f);
                    }
                }
            }
            let (f, at) = front_of(p, &rect);
            let goal = [at[0] + f[0] * need.min(300.0) / 2.0, at[1] + f[1] * need.min(300.0) / 2.0];
            let Some(g) = cache.grid.as_ref() else {
                continue;
            };
            let mut best = (-1.0f64, 0usize);
            for k in 0..opts.doors.len() {
                if !opts.bisect && best.0 >= opts.walk {
                    break;
                }
                let d = &opts.doors[k];
                let e = edges.iter().find(|x| dist_to_segment([d.x, d.y], x.a, x.b) < 400.0).or_else(|| edges.first());
                let Some(e) = e else { continue };
                let mut start = [d.x, d.y];
                let steps = if g.cell > 0.0 { (600.0 / g.cell).ceil() as usize } else { 0 };
                for s in 1..=steps {
                    let q = [d.x + e.n[0] * g.cell * s as f64, d.y + e.n[1] * g.cell * s as f64];
                    let k0 = cell_of(g, q);
                    if k0 >= 0 && g.in_room[k0 as usize] != 0 {
                        start = q;
                        break;
                    }
                }
                let w = if can_pass(g, &d_obst, start, goal, opts.walk) {
                    if opts.bisect {
                        let mut lo = opts.walk;
                        let mut hi = 3000.0;
                        while hi - lo > 10.0 {
                            let m = (lo + hi) / 2.0;
                            if can_pass(g, &d_obst, start, goal, m) {
                                lo = m;
                            } else {
                                hi = m;
                            }
                        }
                        lo
                    } else {
                        opts.walk
                    }
                } else if !opts.bisect {
                    0.0
                } else {
                    let mut lo = 0.0;
                    let mut hi = opts.walk;
                    while hi - lo > 10.0 {
                        let m = (lo + hi) / 2.0;
                        if can_pass(g, &d_obst, start, goal, m) {
                            lo = m;
                        } else {
                            hi = m;
                        }
                    }
                    lo
                };
                if w > best.0 {
                    best = (w, k);
                }
            }
            let got_w = round(best.0 / 10.0) * 10.0;
            push(&mut rows, p, "way", opts.walk, got_w, best.0 >= opts.walk, None, None, Some(best.1 + 1), None);
        }
    }
    let ok = rows.iter().all(|r| r.ok);
    FitResult { rows, ok, walk: opts.walk, reason: None }
}

/// Door passing: the piece through an opening `door.w` wide and `door.h` high, carried upright (its height stays
/// vertical) or on its side.
#[derive(Debug, Clone, PartialEq)]
pub struct PassDoor {
    pub ok: bool,
    /// "upright" or "on its side" (None when no door was given or it does not pass).
    pub how: Option<&'static str>,
    pub w: Option<f64>,
    pub h: Option<f64>,
    pub none: bool,
    pub over: Option<f64>,
}

impl PassDoor {
    pub fn to_json(&self) -> J {
        let mut o = serde_json::Map::new();
        o.insert("ok".into(), J::Bool(self.ok));
        o.insert(
            "how".into(),
            match self.how {
                Some(h) => J::String(h.into()),
                None => J::Null,
            },
        );
        if let Some(w) = self.w {
            o.insert("w".into(), jnum(w));
        }
        if let Some(h) = self.h {
            o.insert("h".into(), jnum(h));
        }
        if self.none {
            o.insert("none".into(), J::Bool(true));
        }
        if let Some(over) = self.over {
            o.insert("over".into(), jnum(over));
        }
        J::Object(o)
    }
}

/// `passesDoor({ w, d, h }, door)`: given a door width (and optional height, default 2040).
pub fn passes_door(w: f64, d: f64, h: f64, door_w: Option<f64>, door_h: Option<f64>) -> PassDoor {
    let h_cap = door_h.unwrap_or(2040.0);
    let w_door = door_w.unwrap_or(f64::NAN);
    if !(w_door > 0.0) {
        return PassDoor { ok: true, how: None, w: door_w, h: Some(h_cap), none: true, over: None };
    }
    let fits2 = |a: f64, b: f64| (a <= w_door && b <= h_cap) || (b <= w_door && a <= h_cap);
    if h <= h_cap && w.min(d) <= w_door {
        return PassDoor { ok: true, how: Some("upright"), w: Some(w_door), h: Some(h_cap), none: false, over: None };
    }
    for (a, b) in [(w, d), (w, h), (d, h)] {
        if fits2(a, b) {
            return PassDoor { ok: true, how: Some("on its side"), w: Some(w_door), h: Some(h_cap), none: false, over: None };
        }
    }
    let least = [(w, d), (w, h), (d, h)]
        .iter()
        .map(|(a, b)| (a.min(*b) - w_door.min(h_cap)).max(0.0) + (a.max(*b) - w_door.max(h_cap)).max(0.0))
        .fold(f64::INFINITY, f64::min);
    PassDoor { ok: false, how: None, w: Some(w_door), h: Some(h_cap), none: false, over: Some(r0(least)) }
}

/// The piece `will_it_fit` tries.
#[derive(Debug, Clone, Default)]
pub struct PieceDims {
    pub w: f64,
    pub d: f64,
    pub h: f64,
    pub family: Option<String>,
    pub kind: Option<String>,
}

/// The answer of `will_it_fit` (the place's rect is in its JSON).
#[derive(Debug, Clone, PartialEq)]
pub struct WillFit {
    pub ok: bool,
    pub reason: Option<&'static str>,
    pub place: Option<J>,
    pub rows: Vec<FitRow>,
    pub miss: Option<FitRow>,
    pub passes_door: PassDoor,
    pub tried: usize,
}

impl WillFit {
    pub fn to_json(&self) -> J {
        let mut o = serde_json::Map::new();
        o.insert("ok".into(), J::Bool(self.ok));
        if let Some(r) = self.reason {
            o.insert("reason".into(), J::String(r.into()));
        }
        if self.reason.is_some() {
            return serde_json::json!({"ok": false, "reason": r_or(self.reason), "rows": [], "tried": 0});
        }
        o.insert(
            "place".into(),
            match &self.place {
                Some(p) => p.clone(),
                None => J::Null,
            },
        );
        o.insert("rows".into(), J::Array(self.rows.iter().map(FitRow::to_json).collect()));
        o.insert(
            "miss".into(),
            match &self.miss {
                Some(m) => m.to_json(),
                None => J::Null,
            },
        );
        o.insert("passesDoor".into(), self.passes_door.to_json());
        o.insert("tried".into(), J::from(self.tried));
        J::Object(o)
    }
}

fn r_or(r: Option<&'static str>) -> J {
    r.map_or(J::Null, |s| J::String(s.into()))
}

fn place_json(piece: &FitPiece, place: &PlaceSpec) -> J {
    let mut o = serde_json::Map::new();
    o.insert("x".into(), jnum(place.x));
    o.insert("y".into(), jnum(place.y));
    o.insert("rot".into(), jnum(place.rot));
    o.insert("w".into(), jnum(place.w));
    o.insert("d".into(), jnum(place.d));
    o.insert("h".into(), jnum(place.h));
    o.insert("family".into(), J::String(place.family.clone()));
    o.insert("rect".into(), quad_json(&piece_rect(piece)));
    o.insert("why".into(), J::String(place.why.clone()));
    J::Object(o)
}

#[derive(Clone)]
struct PlaceSpec {
    x: f64,
    y: f64,
    rot: f64,
    w: f64,
    d: f64,
    h: f64,
    family: String,
    why: String,
}

#[derive(Clone)]
struct Cand {
    idx: usize,
    piece: FitPiece,
    place: PlaceSpec,
    deferred: bool,
}

fn sum_score(rows: &[FitRow]) -> f64 {
    rows.iter().filter(|r| !r.ok).map(|r| if r.need > 0.0 { (r.need - r.got) / r.need } else { 1.0 + r.got / 1000.0 }).sum()
}

struct Measured {
    rows: Vec<FitRow>,
    failed: Vec<FitRow>,
    score: f64,
    place: PlaceSpec,
}

struct BestFit {
    score: f64,
    idx: usize,
    rows: Vec<FitRow>,
    failed: Vec<FitRow>,
    place: PlaceSpec,
}

/// `willItFit(room, existing, { w, d, h, family?, kind? }, opts)`: the first place along the walls that passes every
/// check (a cheap inside/front/door/window test first; failing candidates measured only when nothing fits), else the
/// place with the smallest miss.
pub fn will_it_fit(room_in: &FitRoom, existing: &[FitPiece], piece: &PieceDims, opts: &FitOpts) -> WillFit {
    let empty_pd = PassDoor { ok: true, how: None, w: None, h: None, none: true, over: None };
    if room_in.poly.len() < 3 {
        return WillFit { ok: false, reason: Some("noroom"), place: None, rows: Vec::new(), miss: None, passes_door: empty_pd, tried: 0 };
    }
    let (poly, holes) = anticlockwise(room_in);
    let room = FitRoom { poly, holes };
    let edges = room_edges(&room.poly);
    let fam = piece.family.clone().unwrap_or_else(|| "generic".to_string());
    let door = opts.doors.iter().fold(None::<&FitDoor>, |a, b| match a {
        Some(x) if b.w <= x.w => Some(x),
        _ => Some(b),
    });
    let pd = match door {
        Some(d) => passes_door(piece.w, piece.d, piece.h, Some(d.w), Some(d.h.unwrap_or(opts.door_height.unwrap_or(2040.0)))),
        None => empty_pd.clone(),
    };
    let probe = FitPiece {
        id: Some("new".into()),
        family: Some(fam.clone()),
        kind: piece.kind.clone(),
        w: piece.w,
        d: piece.d,
        h: piece.h,
        x: 0.0,
        y: 0.0,
        rot: 0.0,
    };
    let known = piece_def(&fam).is_some();
    let side = piece_def(&fam).map_or(0.0, |d| d.side);
    let step = 100.0f64;
    let mut cache = FitCache::default();
    cache.stable = Some(existing.iter().map(|q| rect_key(&piece_rect(q))).collect());
    let old_opts = FitOpts { bisect: false, ..opts.clone() };
    let old = check_fit(&room, existing, &old_opts, Some(&mut cache));
    let broken_before: HashSet<String> =
        old.rows.iter().filter(|r| !r.ok).map(|r| format!("{}:{}:{}", r.id, r.check, r.other.clone().unwrap_or_default())).collect();
    let mut cands: Vec<Cand> = Vec::new();
    let mut best: Option<BestFit> = None;
    let mut tried: usize = 0;
    let measure = |c: &Cand, cache: &mut FitCache| -> Measured {
        let mut pieces: Vec<FitPiece> = existing.to_vec();
        pieces.push(c.piece.clone());
        let mopts = FitOpts { bisect: false, ..opts.clone() };
        let res = check_fit(&room, &pieces, &mopts, Some(cache));
        let rows: Vec<FitRow> = res
            .rows
            .into_iter()
            .filter(|r| {
                r.id == "new"
                    || (!r.ok
                        && !broken_before.contains(&format!("{}:{}:{}", r.id, r.check, r.other.clone().unwrap_or_default()))
                        && r.other.as_deref() != Some("new")
                        && r.check != "overlap")
            })
            .collect();
        let failed: Vec<FitRow> = rows.iter().filter(|r| !r.ok).cloned().collect();
        let score = sum_score(&rows);
        Measured { rows, failed, score, place: c.place.clone() }
    };
    let consider = |best: &mut Option<BestFit>, c: &Cand, mut m: Measured| {
        let better = match best {
            None => true,
            Some(b) => m.score < b.score || (m.score == b.score && c.idx < b.idx),
        };
        if better {
            let sev = |r: &FitRow| if r.need > 0.0 { (r.need - r.got) / r.need } else { 1.0 };
            m.failed.sort_by(|a, b| sev(b).partial_cmp(&sev(a)).unwrap_or(std::cmp::Ordering::Equal));
            *best = Some(BestFit { score: m.score, idx: c.idx, rows: m.rows, failed: m.failed, place: m.place });
        }
    };
    for e in &edges {
        let rot = (e.n[0].atan2(-e.n[1]) * 180.0) / std::f64::consts::PI;
        if e.l < piece.w + 2.0 * side - 1.0 {
            continue;
        }
        let from = piece.w / 2.0 + side;
        let to = e.l - piece.w / 2.0 - side;
        let mut t = from;
        while t <= to + 0.5 {
            let (px, py) = (e.a[0] + e.dir[0] * t + e.n[0] * piece.d, e.a[1] + e.dir[1] * t + e.n[1] * piece.d);
            let new_piece = if known {
                FitPiece { x: px, y: py, rot, ..probe.clone() }
            } else {
                FitPiece {
                    x: e.a[0] + e.dir[0] * t + e.n[0] * piece.d / 2.0,
                    y: e.a[1] + e.dir[1] * t + e.n[1] * piece.d / 2.0,
                    rot,
                    ..probe.clone()
                }
            };
            tried += 1;
            let mut fills: BTreeMap<String, String> = BTreeMap::new();
            fills.insert("mm".to_string(), num_str(r0(e.l)));
            let why = msg("furnish.why.wall", &fills, None);
            let place = PlaceSpec {
                x: r0(new_piece.x),
                y: r0(new_piece.y),
                rot: round(new_piece.rot * 1000.0) / 1000.0,
                w: piece.w,
                d: piece.d,
                h: piece.h,
                family: fam.clone(),
                why,
            };
            let idx = cands.len();
            cands.push(Cand { idx, piece: new_piece.clone(), place: place.clone(), deferred: false });
            let mut pieces_near: Vec<FitPiece> = existing.to_vec();
            pieces_near.push(new_piece.clone());
            let near_opts = FitOpts { bisect: false, only: Some("new".into()), no_way: true, ..opts.clone() };
            let near = check_fit(&room, &pieces_near, &near_opts, Some(&mut cache));
            let near_failed = near.rows.iter().any(|r| r.check != "overlap" && !r.ok);
            if near_failed {
                if let Some(c) = cands.last_mut() {
                    c.deferred = true;
                }
                t += step;
                continue;
            }
            let c = cands.last().cloned().unwrap_or_else(|| Cand { idx, piece: new_piece.clone(), place: place.clone(), deferred: false });
            let m = measure(&c, &mut cache);
            if m.failed.is_empty() {
                let place_json_v = place_json(&c.piece, &place);
                return WillFit { ok: true, reason: None, place: Some(place_json_v), rows: m.rows, miss: None, passes_door: pd, tried };
            }
            consider(&mut best, &c, m);
            t += step;
        }
    }
    let deferred: Vec<Cand> = cands.iter().filter(|c| c.deferred).cloned().collect();
    for c in &deferred {
        let m = measure(c, &mut cache);
        consider(&mut best, c, m);
    }
    let Some(b) = best else {
        let longest = edges.first().map_or(0.0, |e| e.l);
        let miss = FitRow {
            id: "new".into(),
            check: "wall",
            need: r0(piece.w + 2.0 * side),
            got: r0(longest),
            ok: false,
            at: [0.0, 0.0],
            zone: None,
            other: None,
            door: None,
            window: None,
        };
        return WillFit { ok: false, reason: None, place: None, rows: Vec::new(), miss: Some(miss), passes_door: pd, tried };
    };
    // the winning candidate's piece (for the place rect)
    let winner = cands.iter().find(|c| c.idx == b.idx);
    let place_v = winner.map(|c| place_json(&c.piece, &b.place));
    let miss = b.failed.first().cloned();
    WillFit { ok: false, reason: None, place: place_v, rows: b.rows, miss, passes_door: pd, tried }
}

/// The failed rows as shared Problems (rule 29): notes, nothing blocks.
pub fn fit_problems(rows: &[FitRow], id: &str, label: &dyn Fn(&FitRow) -> String, t: Option<&dyn Fn(&str) -> String>) -> Vec<J> {
    rows.iter()
        .filter(|r| !r.ok)
        .map(|r| {
            let name = label(r);
            let key = format!("mw64.p.{}", r.check);
            let text = t.map_or_else(|| key.clone(), |f| f(&key));
            let mut pid = format!("fit:{id}:{}:{}", r.id, r.check);
            if let Some(o) = &r.other {
                pid.push_str(&format!(":{o}"));
            }
            let mut vars = serde_json::Map::new();
            vars.insert("piece".into(), J::String(name.clone()));
            vars.insert("need".into(), jnum(r.need));
            vars.insert("got".into(), jnum(r.got));
            vars.insert(
                "door".into(),
                match r.door {
                    Some(d) => J::from(d),
                    None => J::String(String::new()),
                },
            );
            vars.insert("other".into(), r.other.clone().map_or_else(|| J::String(String::new()), J::String));
            serde_json::json!({
                "id": pid,
                "code": format!("fit.{}", r.check),
                "severity": "note",
                "msg": {"key": key, "vars": vars},
                "text": text,
                "about": [{"kind": "element", "id": r.id, "label": name}],
                "source": {"name": "bimcraft.fitcheck"}
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room4() -> FitRoom {
        FitRoom { poly: vec![[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]], holes: Vec::new() }
    }

    #[test]
    fn fit_check_rows_and_piece_rects() {
        // Node oracle values from app/fit-check.js (2026-12-20).
        let room = room4();
        let pieces = vec![
            FitPiece {
                id: Some("sofa".into()),
                family: Some("fam-sofa".into()),
                x: 1000.0,
                y: 3000.0,
                rot: 0.0,
                w: 2000.0,
                d: 900.0,
                h: 850.0,
                ..Default::default()
            },
            FitPiece {
                id: Some("table".into()),
                family: Some("fam-table".into()),
                x: 1500.0,
                y: 1000.0,
                rot: 0.0,
                w: 1200.0,
                d: 600.0,
                h: 750.0,
                ..Default::default()
            },
        ];
        let opts = FitOpts {
            doors: vec![FitDoor { x: 500.0, y: 0.0, w: 1000.0, h: None }],
            windows: vec![Window { x: 3000.0, y: 3000.0, w: 1200.0, sill: Some(800.0) }],
            ..Default::default()
        };
        let res = check_fit(&room, &pieces, &opts, None);
        assert!(!res.ok);
        assert_eq!(res.walk, 800.0);
        assert_eq!(res.rows.len(), 6);
        let oracle: J = serde_json::from_str(r####"{"rows":[{"id":"sofa","check":"inside","need":0,"got":901,"ok":false,"at":[1000,3450],"zone":[[0,3000],[2000,3000],[2000,3900],[0,3900]]},{"id":"sofa","check":"front","need":900,"got":0,"ok":false,"at":[1000,3450],"zone":[[0,3000],[2000,3000],[2000,2100],[0,2100]]},{"id":"sofa","check":"door","need":0,"got":0,"ok":true,"at":[1000,3450],"zone":[[-150,-1000],[1150,-1000],[1150,1000],[-150,1000]],"door":1},{"id":"sofa","check":"way","need":800,"got":330,"ok":false,"at":[1000,3450],"zone":null,"door":1},{"id":"table","check":"inside","need":0,"got":0,"ok":true,"at":[1500,1000],"zone":[[900,700],[2100,700],[2100,1300],[900,1300]]},{"id":"table","check":"door","need":0,"got":250,"ok":false,"at":[1500,1000],"zone":[[-150,-1000],[1150,-1000],[1150,1000],[-150,1000]],"door":1}],"ok":false,"walk":800}"####).unwrap();
        assert_eq!(res.to_json(), oracle);

        // a room with a hole: the table over the hole sticks out by 412 mm.
        let holed = FitRoom {
            poly: vec![[0.0, 0.0], [4000.0, 0.0], [4000.0, 3000.0], [0.0, 3000.0]],
            holes: vec![vec![[100.0, 100.0], [400.0, 100.0], [400.0, 400.0], [100.0, 400.0]]],
        };
        let r2 = check_fit(
            &holed,
            &[FitPiece {
                id: Some("t".into()),
                family: Some("fam-table".into()),
                x: 200.0,
                y: 200.0,
                rot: 0.0,
                w: 1200.0,
                d: 600.0,
                h: 750.0,
                ..Default::default()
            }],
            &FitOpts::default(),
            None,
        );
        assert!(!r2.ok);
        assert_eq!((r2.rows[0].check, r2.rows[0].got), ("inside", 412.0));
        assert_eq!(r2.rows[0].at, [200.0, 200.0]);
        // no room
        let nr = check_fit(&FitRoom::default(), &pieces, &opts, None);
        assert_eq!(nr.to_json(), serde_json::json!({"rows": [], "ok": false, "walk": 800, "reason": "noroom"}));
        // piece rects (known family via furnish's frame, unknown centred).
        let sofa = FitPiece { family: Some("fam-sofa".into()), x: 1000.0, y: 200.0, rot: 0.0, w: 2000.0, d: 900.0, ..Default::default() };
        assert_eq!(piece_rect(&sofa), [[0.0, 200.0], [2000.0, 200.0], [2000.0, 1100.0], [0.0, 1100.0]]);
        let unk = FitPiece { family: Some("x".into()), x: 1000.0, y: 1000.0, rot: 90.0, w: 1000.0, d: 400.0, ..Default::default() };
        let ur = piece_rect(&unk);
        assert!((ur[0][0] - 1200.0).abs() < 1e-9 && (ur[0][1] - 500.0).abs() < 1e-9);
        assert!((ur[2][0] - 800.0).abs() < 1e-9 && (ur[2][1] - 1500.0).abs() < 1e-9);
    }

    #[test]
    fn fit_passes_door_search_and_problems() {
        // Node oracle values from app/fit-check.js (2026-12-20).
        let pd = passes_door(1600.0, 800.0, 2100.0, Some(900.0), Some(2040.0));
        assert_eq!(pd.to_json(), serde_json::json!({"ok": true, "how": "on its side", "w": 900, "h": 2040}));
        let pd2 = passes_door(2500.0, 1000.0, 2200.0, Some(900.0), Some(2040.0));
        assert_eq!(pd2.to_json(), serde_json::json!({"ok": false, "how": null, "w": 900, "h": 2040, "over": 260}));
        let pd3 = passes_door(1000.0, 500.0, 1000.0, None, None);
        assert_eq!(pd3.to_json(), serde_json::json!({"ok": true, "how": null, "h": 2040, "none": true}));
        let pd4 = passes_door(450.0, 500.0, 880.0, Some(400.0), Some(2000.0));
        assert_eq!(pd4.to_json(), serde_json::json!({"ok": false, "how": null, "w": 400, "h": 2000, "over": 50}));
        let pd5 = passes_door(1600.0, 800.0, 2100.0, Some(900.0), Some(1900.0));
        assert_eq!(pd5.to_json(), serde_json::json!({"ok": true, "how": "on its side", "w": 900, "h": 1900}));

        let room = room4();
        let doors = vec![FitDoor { x: 500.0, y: 0.0, w: 1000.0, h: None }];
        let windows = vec![Window { x: 3000.0, y: 3000.0, w: 1200.0, sill: Some(800.0) }];
        let sofa = FitPiece {
            id: Some("sofa".into()),
            family: Some("fam-sofa".into()),
            x: 1000.0,
            y: 3000.0,
            rot: 0.0,
            w: 2000.0,
            d: 900.0,
            h: 850.0,
            ..Default::default()
        };
        let opts = FitOpts { doors: doors.clone(), windows: windows.clone(), bisect: false, ..Default::default() };
        let wf = will_it_fit(
            &room,
            &[sofa.clone()],
            &PieceDims { w: 1200.0, d: 600.0, h: 750.0, family: Some("fam-table".into()), kind: None },
            &opts,
        );
        assert!(wf.ok);
        let place = wf.place.clone().unwrap_or(J::Null);
        assert_eq!((&place["x"], &place["y"], &place["rot"]), (&J::from(1800), &J::from(600), &J::from(-180)));
        assert_eq!(place["why"], "against the wall 4000 mm long");
        assert_eq!(
            (place["family"].as_str(), place["w"].as_f64(), place["d"].as_f64(), place["h"].as_f64()),
            (Some("fam-table"), Some(1200.0), Some(600.0), Some(750.0))
        );
        assert_eq!(wf.tried, 13);
        assert_eq!((wf.passes_door.ok, wf.passes_door.how), (true, Some("upright")));
        assert!(wf.miss.is_none());
        assert_eq!(wf.rows.len(), 2);
        assert!(wf.rows.iter().all(|r| r.ok));

        let wf2 = will_it_fit(&room, &[], &PieceDims { w: 2500.0, d: 1500.0, h: 2000.0, family: None, kind: None }, &FitOpts::default());
        assert!(wf2.ok);
        let p2 = wf2.place.clone().unwrap_or(J::Null);
        assert_eq!(
            (&p2["x"], &p2["y"], &p2["rot"], &p2["family"]),
            (&J::from(1250), &J::from(750), &J::from(-180), &J::String("generic".into()))
        );
        assert_eq!(wf2.tried, 1);
        assert!(wf2.passes_door.none);

        let table = FitPiece {
            id: Some("table".into()),
            family: Some("fam-table".into()),
            x: 1500.0,
            y: 1000.0,
            rot: 0.0,
            w: 1200.0,
            d: 600.0,
            h: 750.0,
            ..Default::default()
        };
        let wf3 = will_it_fit(
            &room,
            &[table.clone()],
            &PieceDims { w: 600.0, d: 600.0, h: 2000.0, family: Some("fam-wardrobe".into()), kind: None },
            &opts,
        );
        assert!(wf3.ok);
        let p3 = wf3.place.clone().unwrap_or(J::Null);
        assert_eq!(
            (&p3["x"], &p3["y"], &p3["rot"], &p3["family"]),
            (&J::from(2500), &J::from(600), &J::from(-180), &J::String("fam-wardrobe".into()))
        );
        assert_eq!(wf3.tried, 23);

        // the failed rows as problems (label callback; door filled on the way row).
        let res = check_fit(
            &room,
            &[sofa.clone(), table.clone()],
            &FitOpts { doors: doors.clone(), windows: windows.clone(), ..Default::default() },
            None,
        );
        let probs = fit_problems(&res.rows, "room-1", &|r| format!("P{}", r.id), None);
        assert_eq!(probs.len(), 4);
        assert_eq!(probs[0]["id"], "fit:room-1:sofa:inside");
        assert_eq!(probs[0]["code"], "fit.inside");
        assert_eq!(probs[0]["severity"], "note");
        assert_eq!(probs[0]["msg"]["key"], "mw64.p.inside");
        assert_eq!(probs[0]["msg"]["vars"], serde_json::json!({"piece":"Psofa","need":0,"got":901,"door":"","other":""}));
        assert_eq!(probs[0]["text"], "mw64.p.inside");
        assert_eq!(probs[0]["about"], serde_json::json!([{"kind":"element","id":"sofa","label":"Psofa"}]));
        assert_eq!(probs[0]["source"], serde_json::json!({"name":"bimcraft.fitcheck"}));
        assert_eq!(probs[2]["msg"]["vars"], serde_json::json!({"piece":"Psofa","need":800,"got":330,"door":1,"other":""}));
        let r_t = |r: &FitRow| format!("X{}", r.id);
        let probs2 = fit_problems(&res.rows, "room-1", &r_t, Some(&|k| format!("T:{k}")));
        assert_eq!(probs2[0]["text"], "T:mw64.p.inside");
        let nr =
            will_it_fit(&FitRoom::default(), &[], &PieceDims { w: 1000.0, d: 500.0, h: 800.0, ..Default::default() }, &FitOpts::default());
        assert!(nr.reason.is_some());
        assert!(!nr.ok);
        // a piece wider than any wall: the wall miss row names the shorter need.
        let big = will_it_fit(&room, &[], &PieceDims { w: 5000.0, d: 500.0, h: 800.0, ..Default::default() }, &FitOpts::default());
        assert!(!big.ok);
        let miss = big.miss.clone().unwrap_or(FitRow {
            id: String::new(),
            check: "",
            need: 0.0,
            got: 0.0,
            ok: false,
            at: [0.0, 0.0],
            zone: None,
            other: None,
            door: None,
            window: None,
        });
        assert_eq!((miss.check, miss.need, miss.got), ("wall", 5000.0, 4000.0));
    }
}
