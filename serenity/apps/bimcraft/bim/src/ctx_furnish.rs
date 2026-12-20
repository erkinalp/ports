//! furnish.js — furnish rooms for renderings (0.8 EG.60, session bim_PART_2; the JavaScript 0.14.0 `app/furnish.js`).
//! No DOM. Plan millimetres, angles in degrees, counter-clockwise from +x.
//!
//! A rule-based layout, not a model of taste: each room kind has a short list of pieces (the starter families of
//! family-starters.js), each with a place to stand (against a wall, or free in the middle), clearance it needs in
//! front, and whether it blocks windows. Pieces go against the walls from the longest wall round; a door's swing zone
//! and a window's width in front of tall pieces stay free; nothing overlaps; a piece that does not fit is skipped and
//! said (`furnish_problems` → the shared Problems shape, severity note). The result is the same for the same room: no
//! randomness. Defaults are labelled "furnish.defaults" for the person to review.
//!
//!   KINDS · PIECES · PRESETS
//!   plan_furnish(room, { kind, doors, windows, pieces }) → { placements, skipped, kind, defaults }
//!   furnish_problems(room, result, { id, label, t }) → [problem]
//!   footprint(p) · boxes_overlap(a, b, eps) · room_edges(poly) · door_zones · window_zones
//!   rect_in_room (= fits) · rects_corners (= corners) · poly_area · point_in_poly · dist_to_segment
//!
//! Frame of a piece: x across (centred), y from the front (0) to the back (d); a wall piece stands with its back to the
//! wall, so rot turns +y to face the wall.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::BTreeMap;

use serde_json::Value as J;

use crate::js::{jn, num_str, round};

/// The English source of the three keys this module says (translated by the caller's `say` when given).
pub const MESSAGES: [(&str, &str); 3] = [
    ("furnish.why.desk", "in front of the desk"),
    ("furnish.why.wall", "against the wall {mm} mm long"),
    ("furnish.why.middle", "in the middle of the room"),
];

/// `msg(key, fills)`: the caller's translation, else the English table (fills `{name}`; unknown key = key).
pub fn msg(key: &str, fills: &BTreeMap<String, String>, say: Option<&dyn Fn(&str, &BTreeMap<String, String>) -> String>) -> String {
    if let Some(f) = say {
        return f(key, fills);
    }
    let Some((_, tpl)) = MESSAGES.iter().find(|(k, _)| *k == key) else { return key.to_string() };
    let cs: Vec<char> = tpl.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '{' {
            let mut j = i + 1;
            let mut name = String::new();
            while j < cs.len() && cs[j] != '}' {
                name.push(cs[j]);
                j += 1;
            }
            if j < cs.len() && !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                match fills.get(&name) {
                    Some(v) => out.push_str(v),
                    None => {
                        for ch in &cs[i..=j] {
                            out.push(*ch);
                        }
                    }
                }
                i = j + 1;
                continue;
            }
        }
        out.push(cs[i]);
        i += 1;
    }
    out
}

pub const KINDS: [&str; 6] = ["bedroom", "living", "dining", "kitchen", "bath", "office"];
pub const DEFAULTS_NOTE: &str = "furnish.defaults";

/// One piece definition: footprint (w across, d front to back, h high), where it stands, clearance wanted in front,
/// side room, whether it blocks a window, and the piece it tucks in front of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PieceDef {
    pub key: &'static str,
    pub w: f64,
    pub d: f64,
    pub h: f64,
    /// "wall", "free" or "tuck"
    pub at: &'static str,
    pub clear: f64,
    pub side: f64,
    pub tall: bool,
    pub to: Option<&'static str>,
}

/// `PIECES`: family key → its footprint and placement rules (sizes match the starter recipes).
pub fn piece_def(family: &str) -> Option<PieceDef> {
    let d = |key: &'static str, w: f64, d: f64, h: f64, at: &'static str, clear: f64, side: f64, tall: bool| PieceDef {
        key,
        w,
        d,
        h,
        at,
        clear,
        side,
        tall,
        to: None,
    };
    Some(match family {
        "fam-bed" => d("fam-bed", 1600.0, 2000.0, 500.0, "wall", 600.0, 500.0, false),
        "fam-sofa" => d("fam-sofa", 2000.0, 900.0, 850.0, "wall", 900.0, 0.0, false),
        "fam-wardrobe" => d("fam-wardrobe", 1200.0, 600.0, 2100.0, "wall", 700.0, 0.0, true),
        "fam-desk" => d("fam-desk", 1400.0, 700.0, 740.0, "wall", 900.0, 0.0, false),
        "fam-chair" => PieceDef {
            key: "fam-chair",
            w: 450.0,
            d: 500.0,
            h: 880.0,
            at: "tuck",
            clear: 0.0,
            side: 0.0,
            tall: false,
            to: Some("fam-desk"),
        },
        "fam-bathtub" => d("fam-bathtub", 1700.0, 750.0, 550.0, "wall", 600.0, 0.0, false),
        "fam-shelf" => d("fam-shelf", 900.0, 350.0, 1800.0, "wall", 600.0, 0.0, true),
        "fam-cabinet" => d("fam-cabinet", 600.0, 600.0, 870.0, "wall", 900.0, 0.0, false),
        "fam-table" => d("fam-table", 1500.0, 900.0, 750.0, "free", 800.0, 0.0, false),
        "fam-kitchensink" => d("fam-kitchensink", 1200.0, 600.0, 900.0, "wall", 900.0, 0.0, false),
        "fam-wc" => d("fam-wc", 380.0, 680.0, 780.0, "wall", 600.0, 200.0, false),
        "fam-lavatory" => d("fam-lavatory", 500.0, 450.0, 850.0, "wall", 600.0, 100.0, false),
        "fam-shower" => d("fam-shower", 900.0, 900.0, 2100.0, "wall", 600.0, 0.0, false),
        _ => return None,
    })
}

/// `PRESETS`: pieces per kind, in the order they are placed (the biggest need first).
pub fn preset(kind: &str) -> &'static [&'static str] {
    match kind {
        "bedroom" => &["fam-bed", "fam-wardrobe", "fam-table"],
        "living" => &["fam-sofa", "fam-shelf", "fam-table"],
        "dining" => &["fam-table", "fam-cabinet", "fam-cabinet"],
        "kitchen" => &["fam-kitchensink", "fam-cabinet", "fam-cabinet", "fam-cabinet", "fam-cabinet"],
        "bath" => &["fam-shower", "fam-wc", "fam-lavatory"],
        "office" => &["fam-desk", "fam-chair", "fam-shelf", "fam-shelf"],
        _ => &[],
    }
}

/// A table in a bedroom or office is a desk: smaller (the `SIZE` map's overrides).
fn size_override(kind: &str, family: &str) -> Option<(f64, f64)> {
    match (kind, family) {
        ("bedroom", "fam-table") => Some((1200.0, 600.0)),
        ("office", "fam-table") => Some((1500.0, 750.0)),
        ("living", "fam-table") => Some((1000.0, 600.0)),
        ("dining", "fam-table") => Some((1800.0, 900.0)),
        _ => None,
    }
}

fn rad(d: f64) -> f64 {
    (d * std::f64::consts::PI) / 180.0
}
fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}
fn len(a: [f64; 2]) -> f64 {
    a[0].hypot(a[1])
}

/// A rectangle in plan: its four corners.
pub type Quad = [[f64; 2]; 4];

/// The four corners of a rectangle centred at (x, y), `w` across and `d` deep, turned `rot`; extra margins
/// front/back/sides widen the box (used as the reserved zone).
pub fn corners(x: f64, y: f64, w: f64, d: f64, rot: f64, front: f64, side: f64) -> Quad {
    let c = rad(rot).cos();
    let s = rad(rot).sin();
    let u0 = -w / 2.0 - side;
    let u1 = w / 2.0 + side;
    let v0 = -front;
    let v1 = d;
    [[u0, v0], [u1, v0], [u1, v1], [u0, v1]].map(|[u, v]| [x + u * c - v * s, y + u * s + v * c])
}

fn axes(p: &Quad) -> [[f64; 2]; 2] {
    let mut out = [[0.0; 2]; 2];
    for i in 0..2 {
        let e = sub(p[i + 1], p[i]);
        let l = len(e);
        out[i] = [-e[1] / l, e[0] / l];
    }
    out
}

fn range(p: &Quad, ax: [f64; 2]) -> [f64; 2] {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for q in p {
        let v = q[0] * ax[0] + q[1] * ax[1];
        if v < lo {
            lo = v;
        }
        if v > hi {
            hi = v;
        }
    }
    [lo, hi]
}

/// Do two convex rectangles overlap by more than a hair (separating axis)?
pub fn boxes_overlap(a: &Quad, b: &Quad, eps: f64) -> bool {
    let aa = axes(a);
    let ba = axes(b);
    for ax in aa.iter().chain(ba.iter()) {
        let [a0, a1] = range(a, *ax);
        let [b0, b1] = range(b, *ax);
        if a1 <= b0 + eps || b1 <= a0 + eps {
            return false;
        }
    }
    true
}

/// `pointInPoly`: even-odd point in polygon.
pub fn inside(poly: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut c = false;
    let n = poly.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (Some(a), Some(b)) = (poly.get(i), poly.get(j)) else {
            j = i;
            continue;
        };
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < ((b[0] - a[0]) * (p[1] - a[1])) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

/// `distToSegment(p, a, b)`.
pub fn dist_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let ab = sub(b, a);
    let l2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if l2 != 0.0 { (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / l2).clamp(0.0, 1.0) } else { f64::NAN };
    len([p[0] - (a[0] + ab[0] * t), p[1] - (a[1] + ab[1] * t)])
}

/// Does the rectangle sit inside the room (corners and edge midpoints in, none in a hole)? A piece stands against the
/// wall, so the test points are pulled 2 mm toward the middle.
pub fn rect_in_room(poly: &[[f64; 2]], holes: &[Vec<[f64; 2]>], rect: &Quad) -> bool {
    let mut mx = 0.0;
    let mut my = 0.0;
    for q in rect {
        mx += q[0];
        my += q[1];
    }
    mx /= 4.0;
    my /= 4.0;
    let pull = |q: [f64; 2]| -> [f64; 2] {
        let dx = mx - q[0];
        let dy = my - q[1];
        let l = dx.hypot(dy);
        let l = if l != 0.0 { l } else { 1.0 };
        [q[0] + (dx / l) * 2.0, q[1] + (dy / l) * 2.0]
    };
    let mut pts: Vec<[f64; 2]> = Vec::with_capacity(8);
    for i in 0..4 {
        let q = rect[i];
        let b = rect[(i + 1) % 4];
        pts.push(q);
        pts.push([(q[0] + b[0]) / 2.0, (q[1] + b[1]) / 2.0]);
    }
    let pts: Vec<[f64; 2]> = pts.into_iter().map(pull).collect();
    if !pts.iter().all(|p| inside(poly, *p)) {
        return false;
    }
    for h in holes {
        if pts.iter().any(|p| inside(h, *p)) {
            return false;
        }
    }
    true
}

/// `polyArea`: the signed area of a polygon.
pub fn poly_area(poly: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = poly.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (poly.get(i), poly.get((i + 1) % n)) else { continue };
        s += a[0] * b[1] - b[0] * a[1];
    }
    s / 2.0
}

/// A placement as `footprint` needs it.
#[derive(Debug, Clone, Default)]
pub struct Footprint {
    pub family: String,
    pub x: f64,
    pub y: f64,
    pub rot: f64,
    pub w: f64,
    pub d: f64,
}

/// A placement's four plan corners (the box of the piece itself, no clearance).
pub fn footprint(p: &Footprint) -> Quad {
    let free = piece_def(&p.family).is_some_and(|d| d.at == "free");
    if free {
        corners(p.x + rad(p.rot).sin() * (p.d / 2.0), p.y - rad(p.rot).cos() * (p.d / 2.0), p.w, p.d, p.rot, 0.0, 0.0)
    } else {
        corners(p.x, p.y, p.w, p.d, p.rot, 0.0, 0.0)
    }
}

/// One room edge with its length, direction and inward normal.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub l: f64,
    pub dir: [f64; 2],
    pub n: [f64; 2],
}

/// The room's walls (inner faces, anticlockwise poly) longest first, each with its unit direction and inward normal.
pub fn room_edges(poly: &[[f64; 2]]) -> Vec<Edge> {
    let n = poly.len();
    let mut out: Vec<Edge> = Vec::new();
    for i in 0..n {
        let (Some(a), Some(b)) = (poly.get(i), poly.get((i + 1) % n)) else { continue };
        let l = len(sub(*b, *a));
        let dir = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
        out.push(Edge { a: *a, b: *b, l, dir, n: [-dir[1], dir[0]] });
    }
    out.retain(|e| e.l > 300.0);
    out.sort_by(|p, q| q.l.partial_cmp(&p.l).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// A door in the wall: its centre and width.
#[derive(Debug, Clone, Default)]
pub struct Door {
    pub x: f64,
    pub y: f64,
    pub w: f64,
}

/// A window in the wall: its centre, width and sill height (default 900).
#[derive(Debug, Clone, Default)]
pub struct Window {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub sill: Option<f64>,
}

/// Door swing zones: the opening's width + a margin each side, a door's width deep on both sides of the wall.
pub fn door_zones(edges: &[Edge], doors: &[Door]) -> Vec<Quad> {
    let mut out = Vec::new();
    for d in doors {
        let e = edges.iter().find(|x| dist_to_segment([d.x, d.y], x.a, x.b) < 400.0).or_else(|| edges.first());
        let Some(e) = e else { continue };
        let ang = (e.dir[1].atan2(e.dir[0]) * 180.0) / std::f64::consts::PI;
        out.push(corners(d.x, d.y, d.w + 300.0, d.w, ang, d.w, 0.0));
    }
    out
}

/// A window's reserved zone and its sill height.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowZone {
    pub rect: Quad,
    pub sill: f64,
}

/// The 400 mm in front of each window and the sill: a tall piece (taller than the sill) may not stand in it.
pub fn window_zones(edges: &[Edge], windows: &[Window]) -> Vec<WindowZone> {
    let mut out = Vec::new();
    for wd in windows {
        let e = edges.iter().find(|x| dist_to_segment([wd.x, wd.y], x.a, x.b) < 400.0).or_else(|| edges.first());
        let Some(e) = e else { continue };
        let ang = (e.dir[1].atan2(e.dir[0]) * 180.0) / std::f64::consts::PI;
        out.push(WindowZone { rect: corners(wd.x, wd.y, wd.w, 400.0, ang, 400.0, 0.0), sill: wd.sill.unwrap_or(900.0) });
    }
    out
}

pub const PLAN_FRAME_STEP: f64 = 100.0;

/// The room the planner furnishes.
#[derive(Debug, Clone, Default)]
pub struct FurnishRoom {
    pub poly: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
}

/// The options of `plan_furnish`.
pub struct FurnishOpts<'a> {
    pub kind: &'a str,
    pub doors: Vec<Door>,
    pub windows: Vec<Window>,
    pub pieces: Option<Vec<&'a str>>,
    pub say: Option<&'a dyn Fn(&str, &BTreeMap<String, String>) -> String>,
}

impl Default for FurnishOpts<'_> {
    fn default() -> Self {
        FurnishOpts { kind: "living", doors: Vec::new(), windows: Vec::new(), pieces: None, say: None }
    }
}

/// One placed piece (its front-centre origin, rotation and why it was put there).
#[derive(Debug, Clone, PartialEq)]
pub struct Placement {
    pub family: String,
    pub x: f64,
    pub y: f64,
    pub rot: f64,
    pub w: f64,
    pub d: f64,
    pub why: String,
}

impl Placement {
    pub fn to_json(&self) -> J {
        serde_json::json!({
            "family": self.family, "x": jnum(self.x), "y": jnum(self.y), "rot": jnum(self.rot),
            "w": jnum(self.w), "d": jnum(self.d), "why": self.why
        })
    }
}

/// A skipped piece and why (`unknown` or `nofit`).
#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub family: String,
    pub why: String,
}

impl Skipped {
    pub fn to_json(&self) -> J {
        serde_json::json!({"family": self.family, "why": self.why})
    }
}

/// The result of `plan_furnish`.
#[derive(Debug, Clone, PartialEq)]
pub struct FurnishResult {
    pub placements: Vec<Placement>,
    pub skipped: Vec<Skipped>,
    pub kind: String,
    pub defaults: &'static str,
    pub reason: Option<&'static str>,
}

impl FurnishResult {
    pub fn to_json(&self) -> J {
        let mut o = serde_json::Map::new();
        o.insert("placements".into(), J::Array(self.placements.iter().map(Placement::to_json).collect()));
        o.insert("skipped".into(), J::Array(self.skipped.iter().map(Skipped::to_json).collect()));
        if self.reason.is_none() {
            o.insert("kind".into(), J::String(self.kind.clone()));
            o.insert("defaults".into(), J::String(self.defaults.into()));
        }
        if let Some(r) = self.reason {
            o.insert("reason".into(), J::String(r.into()));
        }
        J::Object(o)
    }
}

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { jn(x) }
}

fn round_rot(rot: f64) -> f64 {
    round(rot * 1000.0) / 1000.0
}

fn sayv(say: Option<&dyn Fn(&str, &BTreeMap<String, String>) -> String>, key: &str, pairs: &[(&str, String)]) -> String {
    let fills: BTreeMap<String, String> = pairs.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect();
    msg(key, &fills, say)
}

#[derive(Clone)]
struct Placed {
    family: String,
    x: f64,
    y: f64,
    rot: f64,
    w: f64,
    d: f64,
    rect: Quad,
    zone: Quad,
    why: String,
}

/// `planFurnish(room, { kind, doors, windows, pieces })`.
pub fn plan_furnish(room: &FurnishRoom, opts: &FurnishOpts<'_>) -> FurnishResult {
    let empty = |reason: Option<&'static str>| FurnishResult {
        placements: Vec::new(),
        skipped: Vec::new(),
        kind: opts.kind.to_string(),
        defaults: DEFAULTS_NOTE,
        reason,
    };
    if room.poly.len() < 3 {
        return empty(Some("noroom"));
    }
    let mut poly = room.poly.clone();
    if poly_area(&poly) < 0.0 {
        poly.reverse();
    }
    let list: Vec<String> = match &opts.pieces {
        Some(p) => p.iter().map(|s| (*s).to_string()).collect(),
        None => preset(opts.kind).iter().map(|s| (*s).to_string()).collect(),
    };
    let edges = room_edges(&poly);
    let door_rects = door_zones(&edges, &opts.doors);
    let win_rects = window_zones(&edges, &opts.windows);
    let mut placed: Vec<Placed> = Vec::new();
    let mut placements: Vec<Placement> = Vec::new();
    let mut skipped: Vec<Skipped> = Vec::new();
    let step = 100.0f64;
    for family in &list {
        let Some(base) = piece_def(family) else {
            skipped.push(Skipped { family: family.clone(), why: "unknown".to_string() });
            continue;
        };
        let mut p = base;
        if let Some((w, d)) = size_override(opts.kind, family) {
            p.w = w;
            p.d = d;
        }
        let mut done: Option<Placed> = None;
        let fits = |rect: &Quad| rect_in_room(&poly, &room.holes, rect);
        let free_rect = |rect: &Quad, zone: &Quad, p: &PieceDef, placed: &[Placed]| -> bool {
            if !fits(rect) {
                return false;
            }
            if door_rects.iter().any(|dr| boxes_overlap(zone, dr, 1.0)) {
                return false;
            }
            if p.tall && win_rects.iter().any(|wr| wr.sill < p.h && boxes_overlap(rect, &wr.rect, 1.0)) {
                return false;
            }
            if placed.iter().any(|q| boxes_overlap(zone, &q.rect, 1.0) || boxes_overlap(rect, &q.zone, 1.0)) {
                return false;
            }
            true
        };
        if p.at == "tuck" {
            let desk_idx = p.to.and_then(|to| placed.iter().position(|q| q.family == to));
            if let Some(di) = desk_idx {
                if let Some(desk) = placed.get(di).cloned() {
                    let rot = desk.rot + 180.0;
                    let fx = rad(desk.rot).sin();
                    let fy = -rad(desk.rot).cos();
                    for gap in [40.0, 140.0, 240.0] {
                        let x = desk.x + fx * gap;
                        let y = desk.y + fy * gap;
                        let rect = corners(x, y, p.w, p.d, rot, 0.0, 0.0);
                        let door_hit = door_rects.iter().any(|dr| boxes_overlap(&rect, dr, 1.0));
                        let others_hit = placed.iter().enumerate().any(|(qi, q)| {
                            if qi == di {
                                boxes_overlap(&rect, &q.rect, 1.0)
                            } else {
                                boxes_overlap(&rect, &q.rect, 1.0) || boxes_overlap(&rect, &q.zone, 1.0)
                            }
                        });
                        if fits(&rect) && !door_hit && !others_hit {
                            done = Some(Placed {
                                family: family.clone(),
                                x: round(x),
                                y: round(y),
                                rot: round_rot(rot),
                                w: p.w,
                                d: p.d,
                                h: p.h,
                                tall: p.tall,
                                rect,
                                zone: rect,
                                why: sayv(opts.say, "furnish.why.desk", &[]),
                            });
                            break;
                        }
                    }
                }
            }
        } else if p.at == "wall" {
            for e in &edges {
                let rot = (e.n[0].atan2(-e.n[1]) * 180.0) / std::f64::consts::PI;
                if e.l < p.w + 2.0 * p.side - 1.0 {
                    continue;
                }
                let from = p.w / 2.0 + p.side;
                let to = e.l - p.w / 2.0 - p.side;
                let mut t = from;
                while t <= to + 0.5 {
                    let wx = e.a[0] + e.dir[0] * t;
                    let wy = e.a[1] + e.dir[1] * t;
                    let x = wx + e.n[0] * p.d;
                    let y = wy + e.n[1] * p.d;
                    let rect = corners(x, y, p.w, p.d, rot, 0.0, 0.0);
                    let zr = corners(x, y, p.w, p.d, rot, p.clear, p.side);
                    if free_rect(&rect, &zr, &p, &placed) {
                        done = Some(Placed {
                            family: family.clone(),
                            x: round(x),
                            y: round(y),
                            rot: round_rot(rot),
                            w: p.w,
                            d: p.d,
                            rect,
                            zone: zr,
                            why: sayv(opts.say, "furnish.why.wall", &[("mm", num_str(round(e.l)))]),
                        });
                        break;
                    }
                    t += step;
                }
                if done.is_some() {
                    break;
                }
            }
        } else {
            // free in the middle: try the room's middle, then a ring of offsets, each turn; the piece is centred on (x, y)
            let xs: Vec<f64> = poly.iter().map(|q| q[0]).collect();
            let ys: Vec<f64> = poly.iter().map(|q| q[1]).collect();
            let minx = xs.iter().copied().fold(f64::INFINITY, f64::min);
            let maxx = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let miny = ys.iter().copied().fold(f64::INFINITY, f64::min);
            let maxy = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let mid = [(minx + maxx) / 2.0, (miny + maxy) / 2.0];
            let along = edges.first().map_or(0.0, |e| (e.dir[1].atan2(e.dir[0]) * 180.0) / std::f64::consts::PI);
            let mut spots: Vec<[f64; 2]> = vec![[0.0, 0.0]];
            for k in 1..=20 {
                for [ux, uy] in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]] {
                    spots.push([ux * k as f64 * 150.0, uy * k as f64 * 150.0]);
                }
            }
            for rot in [along, along + 90.0] {
                for [dx, dy] in &spots {
                    let cx = mid[0] + dx;
                    let cy = mid[1] + dy;
                    let ox = cx + rad(rot).sin() * (p.d / 2.0);
                    let oy = cy - rad(rot).cos() * (p.d / 2.0);
                    let rect = corners(ox, oy, p.w, p.d, rot, 0.0, 0.0);
                    let zr = corners(ox, oy, p.w, p.d, rot, p.clear / 2.0, p.clear / 2.0);
                    if free_rect(&rect, &zr, &p, &placed) {
                        done = Some(Placed {
                            family: family.clone(),
                            x: round(cx),
                            y: round(cy),
                            rot: round_rot(rot),
                            w: p.w,
                            d: p.d,
                            rect,
                            zone: zr,
                            why: sayv(opts.say, "furnish.why.middle", &[]),
                        });
                        break;
                    }
                }
                if done.is_some() {
                    break;
                }
            }
        }
        if let Some(d) = done {
            placements.push(Placement { family: d.family.clone(), x: d.x, y: d.y, rot: d.rot, w: d.w, d: d.d, why: d.why.clone() });
            placed.push(d);
        } else {
            skipped.push(Skipped { family: family.clone(), why: "nofit".to_string() });
        }
    }
    FurnishResult { placements, skipped, kind: opts.kind.to_string(), defaults: DEFAULTS_NOTE, reason: None }
}

/// The pieces that did not fit as shared Problems (rule 29): a note about the room, with the piece named.
pub fn furnish_problems(result: &FurnishResult, id: &str, label: &str, t: Option<&dyn Fn(&str) -> String>) -> Vec<J> {
    result
        .skipped
        .iter()
        .map(|s| {
            let key = format!("eg60.p.{}", s.why);
            let text = t.map_or_else(|| key.clone(), |f| f(&key));
            serde_json::json!({
                "id": format!("furnish:{id}:{}", s.family),
                "code": format!("furnish.{}", s.why),
                "severity": "note",
                "msg": {"key": key, "vars": {"room": label, "piece": s.family}},
                "text": text,
                "about": [{"kind": "element", "id": id, "label": label}],
                "source": {"name": "bimcraft.furnish"}
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad_rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<[f64; 2]> {
        vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
    }

    #[test]
    fn furnish_geometry_and_plans() {
        // Node oracle values from app/furnish.js (2026-12-20).
        let room = FurnishRoom { poly: quad_rect(0.0, 0.0, 4000.0, 3000.0), holes: Vec::new() };
        let edges = room_edges(&room.poly);
        assert_eq!(edges.len(), 4);
        assert_eq!(
            (edges[0].a, edges[0].b, edges[0].l, edges[0].dir, edges[0].n),
            ([0.0, 0.0], [4000.0, 0.0], 4000.0, [1.0, 0.0], [0.0, 1.0])
        );
        assert_eq!(edges[1].a, [4000.0, 3000.0]);
        let doors = vec![Door { x: 1000.0, y: 0.0, w: 900.0 }];
        let windows = vec![
            Window { x: 3000.0, y: 0.0, w: 1200.0, sill: Some(900.0) },
            Window { x: 4000.0, y: 1500.0, w: 1000.0, sill: Some(1000.0) },
        ];
        let dz = door_zones(&edges, &doors);
        assert_eq!(dz[0], [[400.0, -900.0], [1600.0, -900.0], [1600.0, 900.0], [400.0, 900.0]]);
        let wz = window_zones(&edges, &windows);
        assert_eq!(wz[0].sill, 900.0);
        assert_eq!(wz[0].rect, [[2400.0, -400.0], [3600.0, -400.0], [3600.0, 400.0], [2400.0, 400.0]]);
        assert_eq!((wz[1].sill, wz[1].rect[0]), (1000.0, [4400.0, 1000.0]));

        let res =
            plan_furnish(&room, &FurnishOpts { kind: "bedroom", doors: doors.clone(), windows: windows.clone(), ..Default::default() });
        assert_eq!(
            res.to_json(),
            serde_json::json!({"placements":[
                {"family":"fam-wardrobe","x":3400,"y":2400,"rot":0,"w":1200,"d":600,"why":"against the wall 4000 mm long"},
                {"family":"fam-table","x":2000,"y":1650,"rot":0,"w":1200,"d":600,"why":"in the middle of the room"}],
                "skipped":[{"family":"fam-bed","why":"nofit"}],"kind":"bedroom","defaults":"furnish.defaults"})
        );
        let liv = plan_furnish(&room, &FurnishOpts { kind: "living", ..Default::default() });
        assert_eq!(
            liv.to_json(),
            serde_json::json!({"placements":[
                {"family":"fam-sofa","x":1000,"y":900,"rot":-180,"w":2000,"d":900,"why":"against the wall 4000 mm long"},
                {"family":"fam-shelf","x":2450,"y":350,"rot":-180,"w":900,"d":350,"why":"against the wall 4000 mm long"},
                {"family":"fam-table","x":2000,"y":2100,"rot":0,"w":1000,"d":600,"why":"in the middle of the room"}],
                "skipped":[],"kind":"living","defaults":"furnish.defaults"})
        );
        let office_room = FurnishRoom { poly: quad_rect(0.0, 0.0, 3500.0, 3000.0), holes: Vec::new() };
        let office = plan_furnish(&office_room, &FurnishOpts { kind: "office", ..Default::default() });
        assert_eq!(
            office.placements[1].to_json(),
            serde_json::json!({"family":"fam-chair","x":700,"y":740,"rot":0,"w":450,"d":500,"why":"in front of the desk"})
        );
        assert_eq!(office.placements.len(), 4);
        assert!(office.skipped.is_empty());
        let kitchen_room = FurnishRoom { poly: quad_rect(0.0, 0.0, 5000.0, 3000.0), holes: Vec::new() };
        let kitchen = plan_furnish(&kitchen_room, &FurnishOpts { kind: "kitchen", ..Default::default() });
        assert_eq!(kitchen.placements.len(), 5);
        assert_eq!(
            kitchen.placements[0].to_json(),
            serde_json::json!({"family":"fam-kitchensink","x":600,"y":600,"rot":-180,"w":1200,"d":600,"why":"against the wall 5000 mm long"})
        );
        assert_eq!(kitchen.placements[4].x, 3300.0);

        let tiny = FurnishRoom { poly: quad_rect(0.0, 0.0, 100.0, 100.0), holes: Vec::new() };
        let none = plan_furnish(&tiny, &FurnishOpts { kind: "bath", pieces: Some(vec!["fam-bathtub"]), ..Default::default() });
        assert!(none.placements.is_empty());
        assert_eq!(none.skipped, vec![Skipped { family: "fam-bathtub".into(), why: "nofit".into() }]);
        let noroom = plan_furnish(&FurnishRoom::default(), &FurnishOpts { kind: "living", ..Default::default() });
        assert_eq!(noroom.to_json(), serde_json::json!({"placements":[],"skipped":[],"reason":"noroom"}));

        // footprint and overlap helpers.
        let fp = footprint(&Footprint { family: "fam-sofa".into(), x: 1000.0, y: 200.0, rot: 0.0, w: 2000.0, d: 900.0 });
        assert_eq!(fp, [[0.0, 200.0], [2000.0, 200.0], [2000.0, 1100.0], [0.0, 1100.0]]);
        let fp2 = footprint(&Footprint { family: "fam-table".into(), x: 1000.0, y: 1000.0, rot: 90.0, w: 1200.0, d: 600.0 });
        assert!((fp2[0][0] - 1300.0).abs() < 1e-9 && (fp2[0][1] - 400.0).abs() < 1e-9);
        assert!((fp2[3][1] - 400.00000000000006).abs() < 1e-9);
        let a = [[0.0, 0.0], [100.0, 0.0], [100.0, 100.0], [0.0, 100.0]];
        let b = [[50.0, 50.0], [150.0, 50.0], [150.0, 150.0], [50.0, 150.0]];
        let c = [[100.0, 0.0], [200.0, 0.0], [200.0, 100.0], [100.0, 100.0]];
        assert!(boxes_overlap(&a, &b, 1.0));
        assert!(!boxes_overlap(&a, &c, 1.0));
    }

    #[test]
    fn furnish_problems_and_messages() {
        // Node oracle values from app/furnish.js (2026-12-20).
        let tiny = FurnishRoom { poly: quad_rect(0.0, 0.0, 100.0, 100.0), holes: Vec::new() };
        let res = plan_furnish(&tiny, &FurnishOpts { kind: "bath", pieces: Some(vec!["fam-bathtub"]), ..Default::default() });
        let probs = furnish_problems(&res, "room-1", "Bath", None);
        assert_eq!(
            J::Array(probs),
            serde_json::json!([{"id":"furnish:room-1:fam-bathtub","code":"furnish.nofit","severity":"note","msg":{"key":"eg60.p.nofit","vars":{"room":"Bath","piece":"fam-bathtub"}},"text":"eg60.p.nofit","about":[{"kind":"element","id":"room-1","label":"Bath"}],"source":{"name":"bimcraft.furnish"}}])
        );
        let say = |k: &str| format!("T:{k}");
        assert_eq!(furnish_problems(&res, "r", "R", Some(&say))[0]["text"], "T:eg60.p.nofit");
        let mut f = BTreeMap::new();
        f.insert("mm".to_string(), "4000".to_string());
        assert_eq!(msg("furnish.why.wall", &f, None), "against the wall 4000 mm long");
        assert_eq!(msg("furnish.why.middle", &BTreeMap::new(), None), "in the middle of the room");
        assert_eq!(msg("furnish.why.desk", &BTreeMap::new(), None), "in front of the desk");
        assert_eq!(msg("nope", &BTreeMap::new(), None), "nope");
        let tr = |k: &str, _f: &BTreeMap<String, String>| format!("tr:{k}");
        assert_eq!(msg("furnish.why.middle", &BTreeMap::new(), Some(&tr)), "tr:furnish.why.middle");
        // the unknown-family skip and a hole (not inside the hole).
        let hole = quad_rect(1800.0, 1200.0, 2200.0, 1800.0);
        let holed = FurnishRoom { poly: quad_rect(0.0, 0.0, 4000.0, 3000.0), holes: vec![hole] };
        let r2 = plan_furnish(&holed, &FurnishOpts { kind: "living", pieces: Some(vec!["fam-nope", "fam-table"]), ..Default::default() });
        assert_eq!(r2.skipped[0], Skipped { family: "fam-nope".into(), why: "unknown".into() });
        assert_eq!(r2.placements.len(), 1);
        assert_ne!(r2.placements[0].y, 1500.0);
        assert_eq!(poly_area(&quad_rect(0.0, 0.0, 10.0, 10.0)), 100.0);
        assert!(inside(&quad_rect(0.0, 0.0, 10.0, 10.0), [5.0, 5.0]));
        assert_eq!(PLAN_FRAME_STEP, 100.0);
        assert_eq!(KINDS.len(), 6);
        assert_eq!(DEFAULTS_NOTE, "furnish.defaults");
    }
}
