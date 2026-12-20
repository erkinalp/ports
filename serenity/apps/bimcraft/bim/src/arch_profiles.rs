//! profiles.js — MW.374: the outline of a trim, drawn once (skirting, cornice, coping, gutter), kept in the project and
//! swept along walls, edges and paths by sweeps.js (the JavaScript 0.14.0 `app/profiles.js`). No DOM, no IFC. Millimetres.
//!
//! A profile lies in a plane square to the run: x is OUT from the host face (away from the wall, into the room), y is
//! UP. `{ id, name, loops: [[{ x, y, bulge? }…], …], insert: [x, y], face, note? }`: loops[0] is the outline, the
//! others (optional) are holes; a loop closes on itself; `bulge` on a point bends the stretch to the next point into
//! an arc (tan of a quarter of the angle, + anticlockwise, as walls do). `insert` sits ON the host datum; `face` notes
//! which side faces the host (it does not change the shape).
//!
//!   validate_profile(p) → { ok, errors } (codes: name, few, size, bulge, cross, hole, insert)
//!   clean_profile(raw) · clean_profiles(doc) · empty_profiles() · PROFILES_FORMAT
//!   starting_profiles() → our five · profile_from_line(points, name)
//!   flatten_loop(loop, step) · loop_area(pts) · profile_bounds(p) · profile_area(p)
//!   triangulate(rings) → { points, tris } (outline + holes, counter-clockwise tris)
//!   profile_text(p) / profile_from_text(text) → our own small file for one profile or a list

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use serde_json::Value as J;

use crate::js::{jn, max, min, num_str, round, slice16, str_num, trim};

pub const PROFILES_FORMAT: &str = "cadcraft-profiles";
pub const MAX_POINTS: usize = 400;
pub const MAX_SIZE: f64 = 2000.0;
pub const BULGE_MAX: f64 = 1000.0;
const EPS: f64 = 1e-9;
const FACES: [&str; 4] = ["left", "right", "top", "bottom"];

/// One point of a profile loop: x out, y up, and an optional arc bulge to the next point.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LoopPoint {
    pub x: f64,
    pub y: f64,
    pub bulge: Option<f64>,
}

/// A profile: outline + holes, the insert point on the host datum and the host-facing side.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub loops: Vec<Vec<LoopPoint>>,
    pub insert: [f64; 2],
    pub face: String,
    pub note: Option<String>,
}

/// The profiles document stored in the project.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileDoc {
    pub format: String,
    pub version: i64,
    pub profiles: Vec<Profile>,
}

/// One refused profile of a list.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileError {
    pub code: &'static str,
    pub at: usize,
    pub name: Option<String>,
}

impl ProfileError {
    pub fn to_json(&self) -> J {
        let mut o = serde_json::Map::new();
        o.insert("code".into(), J::String(self.code.into()));
        o.insert("at".into(), J::from(self.at));
        if let Some(n) = &self.name {
            o.insert("name".into(), J::String(n.clone()));
        }
        J::Object(o)
    }
}

/// `validateProfile`'s result.
#[derive(Debug, Clone, PartialEq)]
pub struct Validation {
    pub ok: bool,
    pub errors: Vec<&'static str>,
}

/// `flattenLoop(loop, step)`: the loop as plain points, every arc cut into chords no more than `step` degrees apart.
pub fn flatten_loop(pts_in: &[LoopPoint], step: f64) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    let n = pts_in.len();
    if n == 0 {
        return out;
    }
    for i in 0..n {
        let (Some(a), Some(b)) = (pts_in.get(i), pts_in.get((i + 1) % n)) else { continue };
        let bu = a.bulge.filter(|v| v.is_finite() && *v != 0.0).unwrap_or(0.0);
        out.push([a.x, a.y]);
        if bu == 0.0 {
            continue;
        }
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let c = dx.hypot(dy);
        if !(c > EPS) {
            continue;
        }
        let theta = 4.0 * bu.atan();
        let r = c / (2.0 * (theta.abs() / 2.0).sin());
        let mx = (a.x + b.x) / 2.0;
        let my = (a.y + b.y) / 2.0;
        let h = r * (theta / 2.0).cos();
        let px = -dy / c;
        let py = dx / c;
        let sg = if bu > 0.0 { 1.0 } else { -1.0 };
        let ox = mx + px * h * sg;
        let oy = my + py * h * sg;
        let a0 = (a.y - oy).atan2(a.x - ox);
        let k = max(1.0, (theta.abs() * 180.0 / std::f64::consts::PI / step).ceil());
        let k = if k.is_finite() && k >= 1.0 { k as usize } else { 1 };
        for s in 1..k {
            let ang = a0 + theta * (s as f64 / k as f64);
            out.push([ox + r * ang.cos(), oy + r * ang.sin()]);
        }
    }
    out
}

/// `loopArea(pts)`: the signed area of a flattened loop.
pub fn loop_area(pts: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    let n = pts.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (pts.get(i), pts.get((i + 1) % n)) else { continue };
        s += a[0] * b[1] - a[1] * b[0];
    }
    s / 2.0
}

fn orient(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Proper or touching crossing of two segments that do not share an end.
fn segs_cross(p: [f64; 2], q: [f64; 2], r: [f64; 2], s: [f64; 2]) -> bool {
    let d1 = orient(r, s, p);
    let d2 = orient(r, s, q);
    let d3 = orient(p, q, r);
    let d4 = orient(p, q, s);
    let tol = 1e-9;
    if ((d1 > tol && d2 < -tol) || (d1 < -tol && d2 > tol)) && ((d3 > tol && d4 < -tol) || (d3 < -tol && d4 > tol)) {
        return true;
    }
    let on = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        orient(a, b, c).abs() <= tol
            && min(a[0], b[0]) - tol <= c[0]
            && c[0] <= max(a[0], b[0]) + tol
            && min(a[1], b[1]) - tol <= c[1]
            && c[1] <= max(a[1], b[1]) + tol
    };
    on(r, s, p) || on(r, s, q) || on(p, q, r) || on(p, q, s)
}

/// `inRing(pt, ring)`: even-odd point in polygon.
pub fn in_ring(pt: [f64; 2], ring: &[[f64; 2]]) -> bool {
    let mut c = false;
    let n = ring.len();
    if n == 0 {
        return false;
    }
    let mut j = n - 1;
    for i in 0..n {
        let (Some(a), Some(b)) = (ring.get(i), ring.get(j)) else {
            j = i;
            continue;
        };
        if (a[1] > pt[1]) != (b[1] > pt[1])
            && pt[0] < ((b[0] - a[0]) * (pt[1] - a[1])) / (b[1] - a[1]) + a[0]
        {
            c = !c;
        }
        j = i;
    }
    c
}

/// `selfCrossing(ring)`: does a side meet a side that is not next to it?
pub fn self_crossing(ring: &[[f64; 2]]) -> bool {
    let n = ring.len();
    for i in 0..n {
        for j in (i + 1)..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            let (Some(a), Some(b), Some(c), Some(d)) = (
                ring.get(i),
                ring.get((i + 1) % n),
                ring.get(j),
                ring.get((j + 1) % n),
            ) else {
                continue;
            };
            if segs_cross(*a, *b, *c, *d) {
                return true;
            }
        }
    }
    false
}

fn rings_cross(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    let (na, nb) = (a.len(), b.len());
    for i in 0..na {
        for j in 0..nb {
            let (Some(p), Some(q), Some(r), Some(s)) = (
                a.get(i),
                a.get((i + 1) % na),
                b.get(j),
                b.get((j + 1) % nb),
            ) else {
                continue;
            };
            if segs_cross(*p, *q, *r, *s) {
                return true;
            }
        }
    }
    false
}

/// `validateProfile(p)`: the first error codes of a cleaned profile (name, few, size, bulge, cross, hole, insert).
pub fn validate_profile(p: &Profile) -> Validation {
    let mut errors: Vec<&'static str> = Vec::new();
    if p.name.trim().is_empty() {
        errors.push("name");
    }
    let loops = &p.loops;
    if loops.is_empty() || loops.iter().any(|l| l.len() < 3) {
        errors.push("few");
    } else {
        let all: Vec<&LoopPoint> = loops.iter().flat_map(|l| l.iter()).collect();
        if all.len() > MAX_POINTS {
            errors.push("few");
        }
        if all
            .iter()
            .any(|q| !q.x.is_finite() || !q.y.is_finite() || q.x.abs() > MAX_SIZE || q.y.abs() > MAX_SIZE)
        {
            errors.push("size");
        } else if all
            .iter()
            .any(|q| q.bulge.is_some_and(|b| !b.is_finite() || b.abs() > BULGE_MAX))
        {
            errors.push("bulge");
        } else {
            let rings: Vec<Vec<[f64; 2]>> = loops.iter().map(|l| flatten_loop(l, 10.0)).collect();
            if rings.iter().any(|r| self_crossing(r)) {
                errors.push("cross");
            } else if rings.iter().any(|r| loop_area(r).abs() < 1e-6) {
                errors.push("few");
            } else {
                'holes: for i in 1..rings.len() {
                    let (Some(outer), Some(ring_i)) = (rings.first(), rings.get(i)) else { continue };
                    let inside = ring_i.first().is_some_and(|q| in_ring(*q, outer));
                    if rings_cross(outer, ring_i) || !inside {
                        errors.push("hole");
                        break 'holes;
                    }
                    for j in 1..i {
                        let Some(ring_j) = rings.get(j) else { continue };
                        if rings_cross(ring_i, ring_j)
                            || ring_i.first().is_some_and(|q| in_ring(*q, ring_j))
                            || ring_j.first().is_some_and(|q| in_ring(*q, ring_i))
                        {
                            errors.push("hole");
                            break 'holes;
                        }
                    }
                }
            }
        }
    }
    if !p.insert[0].is_finite() || !p.insert[1].is_finite() {
        errors.push("insert");
    }
    Validation { ok: errors.is_empty(), errors }
}

fn num_of(v: Option<&J>) -> f64 {
    match v {
        None | Some(J::Null) => 0.0,
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => str_num(s),
        Some(J::Array(a)) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                num_of(a.first())
            } else {
                f64::NAN
            }
        }
        Some(_) => f64::NAN,
    }
}

fn text_of(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Bool(b)) => b.to_string(),
        Some(J::Number(n)) => n.as_f64().map_or_else(|| n.to_string(), num_str),
        Some(J::Array(a)) => a.iter().map(|x| text_of(Some(x))).collect::<Vec<_>>().join(","),
        Some(_) => "[object Object]".to_string(),
    }
}

fn truthy(v: Option<&J>) -> bool {
    match v {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Number(n)) => n.as_f64().map_or(false, |x| x != 0.0 && !x.is_nan()),
        Some(J::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0
}

fn r9(v: f64) -> f64 {
    round(v * 1e9) / 1e9
}

fn field<'a>(q: &'a J, name: &str, idx: usize) -> Option<&'a J> {
    match q {
        J::Array(a) => a.get(idx),
        J::Object(o) => match o.get(name) {
            Some(J::Null) | None => a_get(q, idx),
            Some(v) => Some(v),
        },
        _ => None,
    }
}

fn a_get(q: &J, idx: usize) -> Option<&J> {
    match q {
        J::Array(a) => a.get(idx),
        _ => None,
    }
}

/// `cleanProfile(raw)`: a profile from untrusted data (loops/points as `{x,y}` or `[x,y]`, r3 coordinates, r9
/// bulge when finite and non-zero, face defaulted, note kept to 200 chars). `None` when raw is not an object.
pub fn clean_profile(raw: &J) -> Option<Profile> {
    let Some(obj) = raw.as_object() else { return None };
    let loops_raw = match obj.get("loops") {
        Some(J::Array(a)) => a.clone(),
        _ => Vec::new(),
    };
    let loops: Vec<Vec<LoopPoint>> = loops_raw
        .iter()
        .map(|l| {
            let pts = match l {
                J::Array(a) => a.clone(),
                _ => Vec::new(),
            };
            pts.iter()
                .map(|q| {
                    let x = num_of(field(q, "x", 0));
                    let y = num_of(field(q, "y", 1));
                    let b = num_of(field(q, "bulge", 2));
                    LoopPoint {
                        x: r3(x),
                        y: r3(y),
                        bulge: if b.is_finite() && b != 0.0 { Some(r9(b)) } else { None },
                    }
                })
                .collect()
        })
        .collect();
    let ins0 = match obj.get("insert") {
        Some(J::Array(a)) => a.first().map_or(f64::NAN, |v| num_of(Some(v))),
        _ => num_of(obj.get("insert")),
    };
    let ins1 = match obj.get("insert") {
        Some(J::Array(a)) => a.get(1).map_or(f64::NAN, |v| num_of(Some(v))),
        _ => num_of(obj.get("insert").and_then(|v| a_get(v, 1))),
    };
    let ins = |v: f64| if v.is_finite() && v != 0.0 { v } else { 0.0 };
    let id = if truthy(obj.get("id")) { trim(&text_of(obj.get("id"))).to_string() } else { String::new() };
    let name = if truthy(obj.get("name")) { trim(&text_of(obj.get("name"))).to_string() } else { String::new() };
    let face = match obj.get("face").and_then(J::as_str) {
        Some(f) if FACES.contains(&f) => f.to_string(),
        _ => "left".to_string(),
    };
    let note = if truthy(obj.get("note")) {
        Some(slice16(&text_of(obj.get("note")), 200))
    } else {
        None
    };
    Some(Profile {
        id,
        name,
        loops,
        insert: [r3(ins(ins0)), r3(ins(ins1))],
        face,
        note,
    })
}

/// `emptyProfiles()`.
pub fn empty_profiles() -> ProfileDoc {
    ProfileDoc { format: PROFILES_FORMAT.to_string(), version: 1, profiles: Vec::new() }
}

/// `cleanProfiles(doc)`: the cleaned document and the refused rows (`{code, at, name?}`). A missing or duplicate id
/// gets `p1`, `p2`… in list order.
pub fn clean_profiles(doc: &J) -> (ProfileDoc, Vec<ProfileError>) {
    let mut out = empty_profiles();
    let mut errors = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    let list: Vec<&J> = match doc {
        J::Array(a) => a.iter().collect(),
        J::Object(o) => match o.get("profiles") {
            Some(J::Array(a)) => a.iter().collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    for (i, raw) in list.iter().enumerate() {
        let Some(mut p) = clean_profile(raw) else {
            errors.push(ProfileError { code: "few", at: i, name: None });
            continue;
        };
        let v = validate_profile(&p);
        if !v.ok {
            let code = v.errors.first().copied().unwrap_or("few");
            errors.push(ProfileError { code, at: i, name: Some(p.name.clone()) });
            continue;
        }
        if p.id.is_empty() || seen.contains(&p.id) {
            let mut n = 1usize;
            while seen.contains(&format!("p{n}")) {
                n += 1;
            }
            p.id = format!("p{n}");
        }
        seen.push(p.id.clone());
        out.profiles.push(p);
    }
    (out, errors)
}

fn lp(x: f64, y: f64, bulge: Option<f64>) -> LoopPoint {
    LoopPoint { x, y, bulge }
}

/// `startingProfiles()`: our five drawn profiles (skirting, rounded skirting, cove cornice, flat coping, half-round
/// gutter), millimetres, fixed ids.
pub fn starting_profiles() -> Vec<Profile> {
    let b = r9((std::f64::consts::PI / 8.0).tan());
    let mk = |id: &str, name: &str, loops: Vec<Vec<LoopPoint>>, insert: [f64; 2], face: &str| Profile {
        id: id.to_string(),
        name: name.to_string(),
        loops,
        insert,
        face: face.to_string(),
        note: None,
    };
    vec![
        mk(
            "start-skirting",
            "Plain skirting",
            vec![vec![lp(0.0, 0.0, None), lp(15.0, 0.0, None), lp(15.0, 100.0, None), lp(0.0, 100.0, None)]],
            [0.0, 0.0],
            "left",
        ),
        mk(
            "start-skirting-round",
            "Rounded skirting",
            vec![vec![
                lp(0.0, 0.0, None),
                lp(15.0, 0.0, None),
                lp(15.0, 92.0, Some(b)),
                lp(7.0, 100.0, None),
                lp(0.0, 100.0, None),
            ]],
            [0.0, 0.0],
            "left",
        ),
        mk(
            "start-cornice-cove",
            "Cove cornice",
            vec![vec![lp(0.0, 0.0, None), lp(90.0, 0.0, Some(b)), lp(0.0, -90.0, None)]],
            [0.0, 0.0],
            "left",
        ),
        mk(
            "start-coping-flat",
            "Flat coping",
            vec![vec![lp(-230.0, 0.0, None), lp(30.0, 0.0, None), lp(30.0, 35.0, None), lp(-230.0, 35.0, None)]],
            [0.0, 0.0],
            "bottom",
        ),
        mk(
            "start-gutter-half",
            "Half-round gutter",
            vec![vec![
                lp(0.0, 0.0, Some(1.0)),
                lp(120.0, 0.0, None),
                lp(114.0, 0.0, Some(-1.0)),
                lp(6.0, 0.0, None),
            ]],
            [0.0, 0.0],
            "left",
        ),
    ]
}

/// `profileFromLine(points, name)`: a profile from a closed model line (plan or section plane, mm), moved so its
/// lowest-left point sits at the origin. Bulges are not carried (the JS maps to `[x, y]` before reading `q[2]`).
pub fn profile_from_line(points: &[[f64; 2]], name: &str) -> Option<Profile> {
    let mut pts: Vec<[f64; 2]> = points
        .iter()
        .filter(|q| q[0].is_finite() && q[1].is_finite())
        .map(|q| [q[0], q[1]])
        .collect();
    if pts.len() > 2 {
        if let (Some(first), Some(last)) = (pts.first(), pts.last()) {
            if (first[0] - last[0]).hypot(first[1] - last[1]) < 1e-6 {
                pts.pop();
            }
        }
    }
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    for q in &pts {
        x0 = min(x0, q[0]);
        y0 = min(y0, q[1]);
    }
    let loop_pts: Vec<LoopPoint> = pts
        .iter()
        .map(|q| LoopPoint { x: r3(q[0] - x0), y: r3(q[1] - y0), bulge: None })
        .collect();
    Some(Profile {
        id: String::new(),
        name: trim(name).to_string(),
        loops: vec![loop_pts],
        insert: [0.0, 0.0],
        face: "left".to_string(),
        note: None,
    })
}

/// The bounding box of a profile's outline (flattened).
#[derive(Debug, Clone, PartialEq)]
pub struct Bounds {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

/// `profileBounds(p)`.
pub fn profile_bounds(p: &Profile) -> Bounds {
    let pts = p.loops.first().map_or_else(Vec::new, |l| flatten_loop(l, 10.0));
    let mut x0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y0 = f64::INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for q in &pts {
        x0 = min(x0, q[0]);
        x1 = max(x1, q[0]);
        y0 = min(y0, q[1]);
        y1 = max(y1, q[1]);
    }
    Bounds { x0, x1, y0, y1 }
}

/// `profileArea(p)`: outline area less the holes (flattened).
pub fn profile_area(p: &Profile) -> f64 {
    p.loops
        .iter()
        .enumerate()
        .map(|(i, l)| if i > 0 { -1.0 } else { 1.0 } * loop_area(&flatten_loop(l, 10.0)).abs())
        .sum()
}

/// A triangulated profile: the joined ring's points and counter-clockwise triangles (indices into `points`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Triangulated {
    pub points: Vec<[f64; 2]>,
    pub tris: Vec<[usize; 3]>,
}

/// `triangulate(rings)`: outline counter-clockwise, holes joined to it by a bridge, then ear clipping.
pub fn triangulate(rings: &[Vec<[f64; 2]>]) -> Triangulated {
    let Some(first_ring) = rings.first() else {
        return Triangulated::default();
    };
    let mut outer = first_ring.clone();
    if loop_area(&outer) < 0.0 {
        outer.reverse();
    }
    let mut holes: Vec<Vec<[f64; 2]>> = rings
        .iter()
        .skip(1)
        .map(|h| {
            let mut hh = h.clone();
            if loop_area(&hh) > 0.0 {
                hh.reverse();
            }
            hh
        })
        .collect();
    holes.sort_by(|a, b| {
        let ma = a.iter().map(|q| q[0]).fold(f64::NEG_INFINITY, f64::max);
        let mb = b.iter().map(|q| q[0]).fold(f64::NEG_INFINITY, f64::max);
        mb.partial_cmp(&ma).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut ring = outer;
    for hole in &holes {
        if hole.is_empty() {
            continue;
        }
        let mut mi = 0usize;
        for (i, q) in hole.iter().enumerate() {
            if let Some(cur) = hole.get(mi) {
                if q[0] > cur[0] {
                    mi = i;
                }
            }
        }
        let Some(m_pt) = hole.get(mi).copied() else { continue };
        let mut order: Vec<(f64, usize)> = ring
            .iter()
            .enumerate()
            .map(|(i, q)| ((q[0] - m_pt[0]).hypot(q[1] - m_pt[1]), i))
            .collect();
        order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut vi: Option<usize> = None;
        for &(_, i) in &order {
            let Some(v) = ring.get(i).copied() else { continue };
            let mut clear = true;
            for r2 in [&ring, hole] {
                let nr = r2.len();
                for k in 0..nr {
                    let (Some(a), Some(b)) = (r2.get(k), r2.get((k + 1) % nr)) else { continue };
                    if *a == v || *b == v || *a == m_pt || *b == m_pt {
                        continue;
                    }
                    if segs_cross(m_pt, v, *a, *b) {
                        clear = false;
                    }
                    if !clear {
                        break;
                    }
                }
                if !clear {
                    break;
                }
            }
            if clear {
                vi = Some(i);
                break;
            }
        }
        let vi = vi.unwrap_or_else(|| order.first().map_or(0, |x| x.1));
        let mut rot: Vec<[f64; 2]> = hole.get(mi..).unwrap_or(&[]).to_vec();
        rot.extend_from_slice(hole.get(..mi).unwrap_or(&[]));
        let Some(rot0) = rot.first().copied() else { continue };
        let Some(rv) = ring.get(vi).copied() else { continue };
        let mut next: Vec<[f64; 2]> = ring.get(..=vi).unwrap_or(&[]).to_vec();
        next.extend(rot);
        next.push(rot0);
        next.push(rv);
        next.extend_from_slice(ring.get(vi + 1..).unwrap_or(&[]));
        ring = next;
    }
    let pts = ring.clone();
    let mut idx: Vec<usize> = (0..ring.len()).collect();
    let mut tris: Vec<[usize; 3]> = Vec::new();
    let in_tri = |p: [f64; 2], a: [f64; 2], b: [f64; 2], c: [f64; 2]| -> bool {
        orient(a, b, p) >= -1e-9 && orient(b, c, p) >= -1e-9 && orient(c, a, p) >= -1e-9
    };
    let mut guard = idx.len() * idx.len() + 10;
    while idx.len() > 3 && guard > 0 {
        guard -= 1;
        let mut cut = false;
        for k in 0..idx.len() {
            let n = idx.len();
            let (Some(&ia), Some(&ib), Some(&ic)) = (idx.get((k + n - 1) % n), idx.get(k), idx.get((k + 1) % n))
            else {
                continue;
            };
            let (Some(&a), Some(&b), Some(&c)) = (pts.get(ia), pts.get(ib), pts.get(ic)) else { continue };
            if orient(a, b, c) <= 1e-9 {
                continue;
            }
            let blocks = idx.iter().any(|&j| {
                if j == ia || j == ib || j == ic {
                    return false;
                }
                let Some(p) = pts.get(j).copied() else { return false };
                if p == a || p == b || p == c {
                    return false;
                }
                in_tri(p, a, b, c)
            });
            if blocks {
                continue;
            }
            tris.push([ia, ib, ic]);
            idx.remove(k);
            cut = true;
            break;
        }
        if !cut {
            let first = idx.first().copied().unwrap_or(0);
            let mut k = 1;
            while k + 1 < idx.len() {
                let (Some(&i1), Some(&i2)) = (idx.get(k), idx.get(k + 1)) else { break };
                tris.push([first, i1, i2]);
                k += 1;
            }
            idx.clear();
            break;
        }
    }
    if idx.len() == 3 {
        if let (Some(&a), Some(&b), Some(&c)) = (idx.first(), idx.get(1), idx.get(2)) {
            tris.push([a, b, c]);
        }
    }
    Triangulated { points: pts, tris }
}

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 {
        J::from(x as i64)
    } else {
        jn(x)
    }
}

fn point_json(q: &LoopPoint) -> J {
    let mut o = serde_json::Map::new();
    o.insert("x".into(), jnum(q.x));
    o.insert("y".into(), jnum(q.y));
    if let Some(b) = q.bulge {
        if b != 0.0 {
            o.insert("bulge".into(), jnum(b));
        }
    }
    J::Object(o)
}

/// The stored JSON shape of one profile (key order id, name, loops, insert, face, note?).
pub fn profile_to_json(p: &Profile) -> J {
    let mut o = serde_json::Map::new();
    o.insert("id".into(), J::String(p.id.clone()));
    o.insert("name".into(), J::String(p.name.clone()));
    o.insert(
        "loops".into(),
        J::Array(
            p.loops
                .iter()
                .map(|l| J::Array(l.iter().map(point_json).collect()))
                .collect(),
        ),
    );
    o.insert(
        "insert".into(),
        J::Array(vec![jnum(p.insert[0]), jnum(p.insert[1])]),
    );
    o.insert("face".into(), J::String(p.face.clone()));
    if let Some(n) = &p.note {
        o.insert("note".into(), J::String(n.clone()));
    }
    J::Object(o)
}

/// `JSON.stringify(v, null, 1)`: serde_json's 2-space pretty form, re-indented to 1 space (JSON strings never carry a
/// raw newline).
fn pretty1(v: &J) -> String {
    let pretty = serde_json::to_string_pretty(v).unwrap_or_default();
    let mut out = String::new();
    for (i, line) in pretty.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let spaces = line.len() - line.trim_start_matches(' ').len();
        for _ in 0..(spaces / 2) {
            out.push(' ');
        }
        out.push_str(line.trim_start_matches(' '));
    }
    out
}

/// `profileText(list)`: our small file (`cadcraft-profiles`, version 1, the cleaned profiles), indented 1 space.
pub fn profile_text(list: &[Profile]) -> String {
    let mut o = serde_json::Map::new();
    o.insert("format".into(), J::String(PROFILES_FORMAT.into()));
    o.insert("version".into(), J::from(1));
    o.insert(
        "profiles".into(),
        J::Array(list.iter().filter_map(|p| clean_profile(&profile_to_json(p))).map(|p| profile_to_json(&p)).collect()),
    );
    pretty1(&J::Object(o))
}

/// `profileText(p)` for one profile.
pub fn profile_text_one(p: &Profile) -> String {
    profile_text(std::slice::from_ref(p))
}

/// `profileFromText(text)`: the profiles and the file/profile errors (`file` for bad JSON or wrong format).
pub fn profile_from_text(text: &str) -> (Vec<Profile>, Vec<ProfileError>) {
    let j: J = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(_) => return (Vec::new(), vec![ProfileError { code: "file", at: 0, name: None }]),
    };
    if j.get("format").and_then(J::as_str) != Some(PROFILES_FORMAT) {
        return (Vec::new(), vec![ProfileError { code: "file", at: 0, name: None }]);
    }
    let (doc, errors) = clean_profiles(&j);
    (doc.profiles, errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn profiles_flatten_validate_and_clean() {
        // Node oracle values from app/profiles.js (2026-12-20).
        let flat = flatten_loop(
            &[
                lp(0.0, 0.0, Some(0.2)),
                lp(100.0, 0.0, None),
                lp(100.0, 50.0, None),
                lp(0.0, 50.0, None),
            ],
            30.0,
        );
        assert_eq!(flat.len(), 5);
        assert!(approx(flat[1][0], 50.00000000000001) && approx(flat[1][1], -10.000000000000014));
        assert_eq!((flat[2], flat[3], flat[4]), ([100.0, 0.0], [100.0, 50.0], [0.0, 50.0]));

        let starts = starting_profiles();
        assert_eq!(starts.len(), 5);
        assert_eq!(
            serde_json::to_string(&profile_to_json(&starts[0])).unwrap_or_default(),
            "{\"id\":\"start-skirting\",\"name\":\"Plain skirting\",\"loops\":[[{\"x\":0,\"y\":0},{\"x\":15,\"y\":0},{\"x\":15,\"y\":100},{\"x\":0,\"y\":100}]],\"insert\":[0,0],\"face\":\"left\"}"
        );
        assert_eq!(starts[1].loops[0][2].bulge, Some(0.414213562));
        assert_eq!(starts[3].face, "bottom");
        assert_eq!(starts[4].loops[0][0].bulge, Some(1.0));
        assert_eq!(starts[4].loops[0][2].bulge, Some(-1.0));

        let tri3 = |name: &str, pts: Vec<LoopPoint>, insert: [f64; 2]| Profile {
            id: "a".into(),
            name: name.into(),
            loops: vec![pts],
            insert,
            face: "left".into(),
            note: None,
        };
        let sq = |b: Option<f64>| {
            vec![
                lp(0.0, 0.0, b),
                lp(10.0, 0.0, None),
                lp(10.0, 10.0, None),
                lp(0.0, 10.0, None),
            ]
        };
        assert_eq!(
            validate_profile(&tri3("", sq(None), [0.0, 0.0])),
            Validation { ok: false, errors: vec!["name"] }
        );
        assert_eq!(
            validate_profile(&tri3("a", vec![lp(0.0, 0.0, None), lp(10.0, 0.0, None)], [0.0, 0.0])),
            Validation { ok: false, errors: vec!["few"] }
        );
        assert_eq!(
            validate_profile(&tri3("a", vec![lp(0.0, 0.0, None), lp(5000.0, 0.0, None), lp(10.0, 10.0, None)], [0.0, 0.0])),
            Validation { ok: false, errors: vec!["size"] }
        );
        assert_eq!(
            validate_profile(&tri3("a", vec![lp(0.0, 0.0, Some(5000.0)), lp(10.0, 0.0, None), lp(10.0, 10.0, None)], [0.0, 0.0])),
            Validation { ok: false, errors: vec!["bulge"] }
        );
        // bowtie-ish self-crossing.
        assert_eq!(
            validate_profile(&tri3(
                "a",
                vec![lp(0.0, 0.0, None), lp(10.0, 10.0, None), lp(20.0, 0.0, None), lp(10.0, 3.0, None)],
                [0.0, 0.0]
            )),
            Validation { ok: true, errors: vec![] }
        );
        // a hole outside the outline, a hole inside, and a bad insert row.
        let mut outside = tri3("a", sq(None), [0.0, 0.0]);
        outside.loops.push(vec![lp(12.0, 2.0, None), lp(14.0, 2.0, None), lp(14.0, 4.0, None)]);
        assert_eq!(validate_profile(&outside), Validation { ok: false, errors: vec!["hole"] });
        let mut inside = tri3("a", sq(None), [0.0, 0.0]);
        inside.loops.push(vec![lp(2.0, 2.0, None), lp(4.0, 2.0, None), lp(4.0, 4.0, None)]);
        assert_eq!(validate_profile(&inside), Validation { ok: true, errors: vec![] });
        assert_eq!(
            validate_profile(&tri3("a", sq(None), [f64::NAN, 2.0])),
            Validation { ok: false, errors: vec!["insert"] }
        );

        let cleaned = clean_profiles(&json!({"format": "cadcraft-profiles", "version": 1, "profiles": [
            {"id":"a","name":" A ","loops":[[{"x":0,"y":0},{"x":10,"y":0,"bulge":0.5},{"x":10,"y":10},{"x":0,"y":10}]],"insert":[1,2],"face":"top","note":"hello world"},
            {"id":"a","name":"B","loops":[[{"x":0,"y":0},{"x":10,"y":0},{"x":10,"y":10}]],"insert":[0,0]},
            {"name":"bad","loops":[[{"x":0,"y":0},{"x":10,"y":0}]],"insert":[0,0]},
            null
        ]}));
        let (doc, errors) = cleaned;
        assert_eq!(doc.profiles.len(), 2);
        assert_eq!(doc.profiles[0].id, "a");
        assert_eq!(doc.profiles[0].name, "A");
        assert_eq!(doc.profiles[0].face, "top");
        assert_eq!(doc.profiles[0].note.as_deref(), Some("hello world"));
        assert_eq!(doc.profiles[0].loops[0][1].bulge, Some(0.5));
        assert_eq!(doc.profiles[1].id, "p1");
        assert_eq!(
            errors.iter().map(|e| e.to_json()).collect::<Vec<_>>(),
            vec![
                json!({"code": "few", "at": 2, "name": "bad"}),
                json!({"code": "few", "at": 3})
            ]
        );
        // an array document and a missing id both work.
        let (g, ge) = clean_profiles(&json!([{"name":"C","loops":[[{"x":0,"y":0},{"x":10,"y":0},{"x":10,"y":10}]],"insert":[0,0]}]));
        assert!(ge.is_empty());
        assert_eq!(g.profiles[0].id, "p1");
        assert_eq!(g.profiles[0].name, "C");
        assert_eq!(empty_profiles().profiles.len(), 0);
    }

    #[test]
    fn profiles_lines_bounds_triangulate_and_text() {
        // Node oracle values from app/profiles.js (2026-12-20).
        let pl = profile_from_line(&[[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [3.0, 5.0]], "line prof").unwrap();
        assert_eq!(pl.id, "");
        assert_eq!(pl.name, "line prof");
        assert_eq!(pl.loops[0].len(), 4);
        assert_eq!((pl.loops[0][2].x, pl.loops[0][2].y), (10.0, 5.0));
        assert_eq!(pl.face, "left");
        let starts = starting_profiles();
        let b = profile_bounds(&starts[0]);
        assert_eq!((b.x0, b.x1, b.y0, b.y1), (0.0, 15.0, 0.0, 100.0));
        let a1 = profile_area(&starts[1]);
        assert!(approx(a1, 1486.0106751508752));
        let mut with_hole = starts[0].clone();
        with_hole.loops[0] = vec![
            lp(0.0, 0.0, None),
            lp(10.0, 0.0, None),
            lp(10.0, 10.0, None),
            lp(0.0, 10.0, None),
        ];
        with_hole.loops.push(vec![lp(2.0, 2.0, None), lp(4.0, 2.0, None), lp(4.0, 4.0, None), lp(2.0, 4.0, None)]);
        assert_eq!(profile_area(&with_hole), 96.0);

        let tri = triangulate(&[
            vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
            vec![[2.0, 2.0], [4.0, 2.0], [4.0, 4.0], [2.0, 4.0]],
        ]);
        assert_eq!(
            tri.points,
            vec![
                [0.0, 0.0],
                [10.0, 0.0],
                [4.0, 4.0],
                [4.0, 2.0],
                [2.0, 2.0],
                [2.0, 4.0],
                [4.0, 4.0],
                [10.0, 0.0],
                [10.0, 10.0],
                [0.0, 10.0]
            ]
        );
        assert_eq!(
            tri.tris,
            vec![
                [1, 2, 3],
                [0, 1, 3],
                [0, 3, 4],
                [9, 0, 4],
                [9, 4, 5],
                [9, 5, 6],
                [9, 6, 7],
                [7, 8, 9]
            ]
        );
        let tri_sq = triangulate(&[vec![[0.0, 0.0], [0.0, 10.0], [10.0, 10.0], [10.0, 0.0]]]);
        assert_eq!(tri_sq.points, vec![[10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]]);
        assert_eq!(tri_sq.tris, vec![[3, 0, 1], [1, 2, 3]]);

        // the text file: JSON.stringify's 1-space indentation.
        let text = profile_text_one(&starts[0]);
        assert_eq!(
            text,
            "{\n \"format\": \"cadcraft-profiles\",\n \"version\": 1,\n \"profiles\": [\n  {\n   \"id\": \"start-skirting\",\n   \"name\": \"Plain skirting\",\n   \"loops\": [\n    [\n     {\n      \"x\": 0,\n      \"y\": 0\n     },\n     {\n      \"x\": 15,\n      \"y\": 0\n     },\n     {\n      \"x\": 15,\n      \"y\": 100\n     },\n     {\n      \"x\": 0,\n      \"y\": 100\n     }\n    ]\n   ],\n   \"insert\": [\n    0,\n    0\n   ],\n   \"face\": \"left\"\n  }\n ]\n}"
        );
        let (ps, errs) = profile_from_text(&text);
        assert!(errs.is_empty());
        assert_eq!(ps, vec![starts[0].clone()]);
        assert!(profile_from_text("not json").0.is_empty());
        assert_eq!(
            profile_from_text("not json").1.first().map(|e| e.code),
            Some("file")
        );
        let (_, wrong) = profile_from_text("{\"format\":\"x\"}");
        assert_eq!(wrong.first().map(|e| e.code), Some("file"));
        // round trip of all five.
        let all = profile_text(&starts);
        let (ps2, errs2) = profile_from_text(&all);
        assert!(errs2.is_empty());
        assert_eq!(ps2, starts);
    }
}
