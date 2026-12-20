//! floor-outline.js — 0.14 MW.490: the maths behind "Floor by outline" drawn from picked walls and the check on
//! finish. No UI (the JavaScript 0.14.0 `app/floor-outline.js`).
//!   wall_edge(walls, wall, face) → the edge line of one wall; face `left` | `right` | `centre` (the faces are the
//!     area-boundary Pick walls' own: room-bounds.js wallFaceLine). A curved wall is refused.
//!   resolve_face(choice, wall, mid) → `left` | `right` | `centre` (`inner` is the face toward `mid`, `outer` away)
//!   join_edges(edges, close) → points, errors (`parallel`, `far`), open
//!   outline_of(items, walls, mid) → points, errors, open, closed (items in order: `{ p }` a clicked corner |
//!     `{ wall, face }` a picked wall)
//!   check_outline(points, closed) → problems (kinds: open, crosses, overlap, small)
//! A floor made from picked walls is an ordinary floor by outline: it does not follow the walls afterwards.
//! The wall's joined outline (model-walls.js wallOutlines) rides on the wall record: the model walk fills it.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use serde_json::Value as J;

use crate::js::{jn, round};

const EPS: f64 = 0.5;

fn sub(p: [f64; 2], q: [f64; 2]) -> [f64; 2] {
    [p[0] - q[0], p[1] - q[1]]
}
fn cross2(u: [f64; 2], v: [f64; 2]) -> f64 {
    u[0] * v[1] - u[1] * v[0]
}
fn dist(p: [f64; 2], q: [f64; 2]) -> f64 {
    (p[0] - q[0]).hypot(p[1] - q[1])
}

/// A plan wall: centre line `a → b`, thickness `t`, bulge (0 = straight), and its joined outline from
/// `wallOutlines` (the polygon of the wall body; left/right faces follow its mitred corners).
#[derive(Debug, Clone, Default)]
pub struct Wall {
    pub guid: String,
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub t: f64,
    pub bulge: f64,
    pub outline: Option<Vec<[f64; 2]>>,
}

/// An edge line of a picked wall: its ends, thickness and wall guid.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub t: f64,
    pub wall: String,
}

/// `lineOnFace(wall, face)`: a wall's centre or offset face line.
pub fn line_on_face(wall: &Wall, face: &str) -> [[f64; 2]; 2] {
    let a = wall.a;
    let b = wall.b;
    if face != "left" && face != "right" {
        return [a, b];
    }
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    let l = if l != 0.0 { l } else { 1.0 };
    let k = (if face == "left" { 1.0 } else { -1.0 }) * wall.t / 2.0;
    let n = [-(b[1] - a[1]) / l * k, (b[0] - a[0]) / l * k];
    [[a[0] + n[0], a[1] + n[1]], [b[0] + n[0], b[1] + n[1]]]
}

/// `faceFromOutline(wall, outline, face)`: the face line from the wall's joined outline (mitred corners), else the
/// plain offset line.
pub fn face_from_outline(wall: &Wall, outline: Option<&[[f64; 2]]>, face: &str) -> [[f64; 2]; 2] {
    let Some(ol) = outline else { return line_on_face(wall, face) };
    if (face != "left" && face != "right") || ol.len() < 3 || wall.bulge != 0.0 {
        return line_on_face(wall, face);
    }
    let a = wall.a;
    let b = wall.b;
    let l = (b[0] - a[0]).hypot(b[1] - a[1]);
    let l = if l != 0.0 { l } else { 1.0 };
    let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
    let n = [-u[1], u[0]];
    let want = (if face == "left" { 1.0 } else { -1.0 }) * wall.t / 2.0;
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for q in ol {
        let d = [q[0] - a[0], q[1] - a[1]];
        let off = d[0] * n[0] + d[1] * n[1];
        if (off - want).abs() > 0.5 {
            continue;
        }
        let s = d[0] * u[0] + d[1] * u[1];
        lo = lo.min(s);
        hi = hi.max(s);
    }
    if !(hi - lo > 1.0) {
        return line_on_face(wall, face);
    }
    [
        [a[0] + u[0] * lo + n[0] * want, a[1] + u[1] * lo + n[1] * want],
        [a[0] + u[0] * hi + n[0] * want, a[1] + u[1] * hi + n[1] * want],
    ]
}

/// `resolveFace(choice, wall, mid)`: `inner` is the face toward `mid`, `outer` away; anything else is `centre`.
pub fn resolve_face(choice: &str, wall: &Wall, mid: [f64; 2]) -> &'static str {
    if choice == "left" || choice == "right" || choice == "centre" {
        return match choice {
            "left" => "left",
            "right" => "right",
            _ => "centre",
        };
    }
    if choice != "inner" && choice != "outer" {
        return "centre";
    }
    let left = cross2(sub(wall.b, wall.a), sub(mid, wall.a)) >= 0.0;
    if (choice == "inner") == left { "left" } else { "right" }
}

/// `wallEdge(walls, wall, face)`: the edge line of a picked wall's face, or its refusal key.
pub fn wall_edge(wall: &Wall, face: &str) -> Result<Edge, &'static str> {
    if wall.bulge != 0.0 {
        return Err("model.fl.pick.curved");
    }
    let [a, b] = face_from_outline(wall, wall.outline.as_deref(), face);
    if !(dist(a, b) >= 1.0) {
        return Err("model.fl.pick.short");
    }
    Ok(Edge { a, b, t: wall.t, wall: wall.guid.clone() })
}

/// The crossing of the infinite lines of two edges, or `None` when parallel.
fn line_cross(e: &Edge, f: &Edge) -> Option<[f64; 2]> {
    let d = sub(e.b, e.a);
    let g = sub(f.b, f.a);
    let den = cross2(d, g);
    let lens = d[0].hypot(d[1]) * g[0].hypot(g[1]);
    if !(den.abs() > 1e-6 * lens) {
        return None;
    }
    let s = cross2(sub(f.a, e.a), g) / den;
    Some([e.a[0] + d[0] * s, e.a[1] + d[1] * s])
}

/// How far past the ends of an edge a point on its line lies (0 when on the segment).
fn past_end(e: &Edge, x: [f64; 2]) -> f64 {
    let d = sub(e.b, e.a);
    let l = d[0].hypot(d[1]);
    let s = ((x[0] - e.a[0]) * d[0] + (x[1] - e.a[1]) * d[1]) / l;
    if s < 0.0 {
        -s
    } else if s > l {
        s - l
    } else {
        0.0
    }
}

/// A joint error of two edges: `parallel` or `far`, with the 1-based edge numbers and where.
#[derive(Debug, Clone, PartialEq)]
pub struct JoinError {
    pub kind: &'static str,
    pub edges: [usize; 2],
    pub at: [f64; 2],
}

impl JoinError {
    pub fn to_json(&self) -> J {
        serde_json::json!({
            "kind": self.kind,
            "edges": [self.edges[0], self.edges[1]],
            "at": [jn(self.at[0]), jn(self.at[1])],
        })
    }
}

enum Joint {
    X([f64; 2]),
    Err(JoinError),
}

fn joint(e: &Edge, f: &Edge, i: usize, j: usize) -> Joint {
    let Some(x) = line_cross(e, f) else {
        return Joint::Err(JoinError {
            kind: "parallel",
            edges: [i, j],
            at: [(e.b[0] + f.a[0]) / 2.0, (e.b[1] + f.a[1]) / 2.0],
        });
    };
    let far = e.t.max(f.t).max(1.0);
    if past_end(e, x) > far + EPS || past_end(f, x) > far + EPS {
        return Joint::Err(JoinError { kind: "far", edges: [i, j], at: x });
    }
    Joint::X(x)
}

fn flip(e: &Edge) -> Edge {
    Edge { a: e.b, b: e.a, t: e.t, wall: e.wall.clone() }
}

/// The result of `joinEdges`: the outline corners, the joint errors, and the two loose ends when open.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Joined {
    pub points: Vec<[f64; 2]>,
    pub errors: Vec<JoinError>,
    pub open: Option<[[f64; 2]; 2]>,
}

/// `joinEdges(edges, { close })`: edges in pick order joined at the crossings of neighbours (each extended or
/// trimmed to it).
pub fn join_edges(edges: &[Edge], close: bool) -> Joined {
    let n = edges.len();
    let mut errors = Vec::new();
    if n == 0 {
        return Joined { points: Vec::new(), errors, open: None };
    }
    if n == 1 {
        let a = edges[0].a;
        let b = edges[0].b;
        return Joined { points: vec![a, b], errors, open: Some([a, b]) };
    }
    let mut e: Vec<Edge> = edges.to_vec();
    for k in 0..n.saturating_sub(1) {
        let (Some(ek), Some(ek1)) = (e.get(k).cloned(), e.get(k + 1).cloned()) else { continue };
        let x = line_cross(&ek, &ek1);
        if let Some(x) = x {
            if dist(ek.a, x) < dist(ek.b, x) {
                if let Some(slot) = e.get_mut(k) {
                    *slot = flip(&ek);
                }
            }
        } else if k > 0 {
            if let Some(prev) = e.get(k.wrapping_sub(1)) {
                if dist(ek.a, prev.b) > dist(ek.b, prev.b) {
                    if let Some(slot) = e.get_mut(k) {
                        *slot = flip(&ek);
                    }
                }
            }
        }
        let (Some(ek2), Some(ek12)) = (e.get(k).cloned(), e.get(k + 1).cloned()) else { continue };
        let y = line_cross(&ek2, &ek12);
        if let Some(y) = y {
            if dist(ek12.b, y) < dist(ek12.a, y) {
                if let Some(slot) = e.get_mut(k + 1) {
                    *slot = flip(&ek12);
                }
            }
        }
    }
    if n >= 2 {
        let (Some(prev), Some(last)) = (e.get(n - 2).cloned(), e.get(n - 1).cloned()) else {
            return Joined { points: Vec::new(), errors, open: None };
        };
        if line_cross(&prev, &last).is_none() && dist(last.a, prev.b) > dist(last.b, prev.b) {
            if let Some(slot) = e.get_mut(n - 1) {
                *slot = flip(&last);
            }
        }
    }
    let mut pts: Vec<[f64; 2]> = Vec::new();
    if let Some(first) = e.first() {
        pts.push(first.a);
    }
    for k in 0..n.saturating_sub(1) {
        let (Some(ek), Some(ek1)) = (e.get(k), e.get(k + 1)) else { continue };
        match joint(ek, ek1, k + 1, k + 2) {
            Joint::Err(err) => {
                errors.push(err);
                pts.push(ek.b);
                pts.push(ek1.a);
            }
            Joint::X(x) => pts.push(x),
        }
    }
    if let Some(last) = e.get(n - 1) {
        pts.push(last.b);
    }
    let mut open: Option<[[f64; 2]; 2]> = None;
    if close && n >= 3 {
        if let (Some(last), Some(first)) = (e.get(n - 1), e.first()) {
            match joint(last, first, n, 1) {
                Joint::X(x) => {
                    if let Some(p0) = pts.first_mut() {
                        *p0 = x;
                    }
                    if let Some(pl) = pts.last_mut() {
                        *pl = x;
                    }
                    pts.pop();
                }
                Joint::Err(_) => {
                    open = Some([first.a, last.b]);
                }
            }
        }
    } else if let (Some(first), Some(last)) = (e.first(), e.get(n - 1)) {
        open = Some([first.a, last.b]);
    }
    Joined { points: pts, errors, open }
}

/// One picked item: a clicked corner or a picked wall face.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Point([f64; 2]),
    Wall { wall: String, face: Option<String> },
}

/// An error of `outline_of`: a join error or a refused wall.
#[derive(Debug, Clone, PartialEq)]
pub enum OutlineError {
    Join(JoinError),
    Wall { key: &'static str, wall: String },
}

impl OutlineError {
    pub fn to_json(&self) -> J {
        match self {
            OutlineError::Join(e) => e.to_json(),
            OutlineError::Wall { key, wall } => serde_json::json!({"kind": "wall", "key": key, "wall": wall}),
        }
    }
}

/// The result of `outline_of`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OutlineResult {
    pub points: Vec<[f64; 2]>,
    pub errors: Vec<OutlineError>,
    pub open: Option<[[f64; 2]; 2]>,
    pub closed: bool,
}

fn flush_run(run: &mut Vec<Edge>, pts: &mut Vec<[f64; 2]>, errors: &mut Vec<OutlineError>, close_run: bool) {
    if run.is_empty() {
        return;
    }
    let r = join_edges(run, close_run);
    errors.extend(r.errors.into_iter().map(OutlineError::Join));
    let mut rp = r.points;
    if let (Some(last), Some(first), Some(lastp)) = (pts.last(), rp.first(), rp.last()) {
        if dist(*last, *first) > dist(*last, *lastp) {
            rp.reverse();
        }
    }
    pts.extend(rp);
    run.clear();
}

/// `outlineOf(items, walls, mid)`: items in order → corners. Walls that follow each other join at their crossing; a
/// wall next to a corner keeps its own end.
pub fn outline_of(items: &[Item], walls: &[Wall], mid: Option<[f64; 2]>) -> OutlineResult {
    let mut errors: Vec<OutlineError> = Vec::new();
    let has_points = items.iter().any(|i| matches!(i, Item::Point(_)));
    let m = mid.unwrap_or_else(|| {
        let picked: Vec<&Wall> = items
            .iter()
            .filter_map(|i| match i {
                Item::Wall { wall, .. } => walls.iter().find(|x| &x.guid == wall),
                _ => None,
            })
            .collect();
        if picked.is_empty() {
            return [0.0, 0.0];
        }
        let n = picked.len() as f64;
        [
            picked.iter().map(|x| (x.a[0] + x.b[0]) / 2.0).sum::<f64>() / n,
            picked.iter().map(|x| (x.a[1] + x.b[1]) / 2.0).sum::<f64>() / n,
        ]
    });
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let mut run: Vec<Edge> = Vec::new();
    for it in items {
        match it {
            Item::Point(p) => {
                flush_run(&mut run, &mut pts, &mut errors, false);
                pts.push(*p);
            }
            Item::Wall { wall, face } => {
                let Some(w) = walls.iter().find(|x| &x.guid == wall) else { continue };
                let choice = face.as_deref().unwrap_or("inner");
                let rf = resolve_face(choice, w, m);
                match wall_edge(w, rf) {
                    Ok(ed) => run.push(ed),
                    Err(key) => errors.push(OutlineError::Wall { key, wall: w.guid.clone() }),
                }
            }
        }
    }
    if !has_points {
        let r = if run.is_empty() {
            Joined::default()
        } else {
            join_edges(&run, true)
        };
        errors.extend(r.errors.into_iter().map(OutlineError::Join));
        let closed = r.open.is_none() && errors.is_empty();
        return OutlineResult { points: r.points, errors, open: r.open, closed };
    }
    flush_run(&mut run, &mut pts, &mut errors, false);
    OutlineResult { points: pts, errors, open: None, closed: true }
}

/// One problem on the outline check.
#[derive(Debug, Clone, PartialEq)]
pub struct CheckProblem {
    /// `open`, `crosses`, `overlap` or `small`
    pub kind: &'static str,
    pub at: [f64; 2],
    pub edges: Option<Vec<usize>>,
    pub seg: Option<[[f64; 2]; 2]>,
}

impl CheckProblem {
    pub fn to_json(&self) -> J {
        let mut o = serde_json::Map::new();
        o.insert("kind".into(), J::String(self.kind.into()));
        o.insert("at".into(), J::Array(vec![jn(self.at[0]), jn(self.at[1])]));
        if let Some(e) = &self.edges {
            o.insert("edges".into(), J::Array(e.iter().map(|v| J::from(*v)).collect()));
        }
        if let Some(s) = self.seg {
            o.insert(
                "seg".into(),
                J::Array(vec![
                    J::Array(vec![jn(s[0][0]), jn(s[0][1])]),
                    J::Array(vec![jn(s[1][0]), jn(s[1][1])]),
                ]),
            );
        }
        J::Object(o)
    }
}

fn orient(p: [f64; 2], q: [f64; 2], r: [f64; 2]) -> f64 {
    let v = ((q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])) * 1e6;
    let m = round(v) / 1e6;
    if m > 0.0 {
        1.0
    } else if m < 0.0 {
        -1.0
    } else if m == 0.0 {
        0.0
    } else {
        f64::NAN
    }
}

fn proper_cross(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> bool {
    orient(a, b, c) * orient(a, b, d) < 0.0 && orient(c, d, a) * orient(c, d, b) < 0.0
}

fn cross_point(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> [f64; 2] {
    let ea = Edge { a, b, t: 0.0, wall: String::new() };
    let eb = Edge { a: c, b: d, t: 0.0, wall: String::new() };
    line_cross(&ea, &eb).unwrap_or(a)
}

fn on_seg(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> bool {
    let d = sub(b, a);
    let l = d[0].hypot(d[1]);
    if l == 0.0 {
        return false;
    }
    let off = cross2(d, sub(p, a)).abs() / l;
    let s = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l;
    off <= EPS && s > EPS && s < l - EPS
}

/// Collinear overlap of two segments: `[from, to]` or `None`.
fn overlap_of(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> Option<[[f64; 2]; 2]> {
    let u = sub(b, a);
    let l = u[0].hypot(u[1]);
    if l == 0.0 {
        return None;
    }
    if cross2(u, sub(c, a)).abs() / l > EPS || cross2(u, sub(d, a)).abs() / l > EPS {
        return None;
    }
    let s = |p: [f64; 2]| ((p[0] - a[0]) * u[0] + (p[1] - a[1]) * u[1]) / l;
    let lo = 0.0f64.max(s(c).min(s(d)));
    let hi = l.min(s(c).max(s(d)));
    if hi - lo <= EPS {
        return None;
    }
    Some([
        [a[0] + u[0] / l * lo, a[1] + u[1] / l * lo],
        [a[0] + u[0] / l * hi, a[1] + u[1] / l * hi],
    ])
}

/// `checkOutline(points, { closed })`: the problems on a finished outline (open ends, crossing or overlapping
/// edges, a ring under 0.01 m²).
pub fn check_outline(points: &[[f64; 2]], closed: bool) -> Vec<CheckProblem> {
    let mut out: Vec<CheckProblem> = Vec::new();
    let n = points.len();
    if !closed && n > 0 {
        if let (Some(first), Some(last)) = (points.first(), points.last()) {
            out.push(CheckProblem { kind: "open", at: *first, edges: None, seg: None });
            out.push(CheckProblem { kind: "open", at: *last, edges: None, seg: None });
        }
    }
    if n < 3 {
        let at = points.first().copied().unwrap_or([0.0, 0.0]);
        out.push(CheckProblem { kind: "small", at, edges: None, seg: None });
        return out;
    }
    let mut a2 = 0.0;
    let mut cx = 0.0;
    let mut cy = 0.0;
    for i in 0..n {
        let (Some(a), Some(b)) = (points.get(i), points.get((i + 1) % n)) else { continue };
        a2 += a[0] * b[1] - a[1] * b[0];
        cx += a[0];
        cy += a[1];
        if dist(*a, *b) < 1.0 {
            out.push(CheckProblem { kind: "small", at: *a, edges: Some(vec![i + 1]), seg: None });
        }
    }
    for i in 0..n {
        for j in (i + 1)..n {
            let adj = j == i + 1 || (i == 0 && j == n - 1);
            let (Some(a), Some(b), Some(c), Some(d)) = (
                points.get(i),
                points.get((i + 1) % n),
                points.get(j),
                points.get((j + 1) % n),
            ) else {
                continue;
            };
            if dist(*a, *b) < 1.0 || dist(*c, *d) < 1.0 {
                continue;
            }
            if let Some(ov) = overlap_of(*a, *b, *c, *d) {
                out.push(CheckProblem {
                    kind: "overlap",
                    edges: Some(vec![i + 1, j + 1]),
                    at: [(ov[0][0] + ov[1][0]) / 2.0, (ov[0][1] + ov[1][1]) / 2.0],
                    seg: Some(ov),
                });
                continue;
            }
            if adj {
                continue;
            }
            if proper_cross(*a, *b, *c, *d) {
                out.push(CheckProblem {
                    kind: "crosses",
                    edges: Some(vec![i + 1, j + 1]),
                    at: cross_point(*a, *b, *c, *d),
                    seg: None,
                });
            } else {
                for p in [*c, *d] {
                    if on_seg(p, *a, *b) {
                        out.push(CheckProblem {
                            kind: "crosses",
                            edges: Some(vec![i + 1, j + 1]),
                            at: p,
                            seg: None,
                        });
                        break;
                    }
                }
            }
        }
    }
    if !out.iter().any(|p| p.kind == "crosses" || p.kind == "overlap") && (a2 / 2.0).abs() < 10000.0 {
        out.push(CheckProblem { kind: "small", at: [cx / n as f64, cy / n as f64], edges: None, seg: None });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wall(guid: &str, a: [f64; 2], b: [f64; 2], t: f64, outline: Option<Vec<[f64; 2]>>) -> Wall {
        Wall { guid: guid.into(), a, b, t, bulge: 0.0, outline }
    }

    fn building() -> Vec<Wall> {
        // Mitred wall-strip outlines as model-walls.js wallOutlines gives them for this closed ring (inner corners
        // at (100,100)…(900,700), outer corners at (-100,-100)…(1100,900)).
        vec![
            wall("w1", [0.0, 0.0], [1000.0, 0.0], 200.0, Some(vec![[100.0, 100.0], [900.0, 100.0], [1100.0, -100.0], [-100.0, -100.0]])),
            wall("w2", [1000.0, 0.0], [1000.0, 800.0], 200.0, Some(vec![[900.0, 100.0], [900.0, 700.0], [1100.0, 900.0], [1100.0, -100.0]])),
            wall("w3", [1000.0, 800.0], [0.0, 800.0], 200.0, Some(vec![[900.0, 700.0], [100.0, 700.0], [-100.0, 900.0], [1100.0, 900.0]])),
            wall("w4", [0.0, 800.0], [0.0, 0.0], 200.0, Some(vec![[100.0, 700.0], [100.0, 100.0], [-100.0, -100.0], [-100.0, 900.0]])),
        ]
    }

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn floor_outline_faces_edges_and_join() {
        // Node oracle values from app/floor-outline.js (2026-12-20).
        let walls = building();
        let w1 = &walls[0];
        assert_eq!(resolve_face("inner", w1, [500.0, 400.0]), "left");
        assert_eq!(resolve_face("outer", w1, [500.0, 400.0]), "right");
        assert_eq!(resolve_face("left", w1, [500.0, 400.0]), "left");
        assert_eq!(resolve_face("x", w1, [500.0, 400.0]), "centre");
        assert_eq!(resolve_face("inner", w1, [500.0, -400.0]), "right");
        let inner = wall_edge(w1, "left").unwrap();
        assert_eq!((inner.a, inner.b, inner.t, inner.wall.as_str()), ([100.0, 100.0], [900.0, 100.0], 200.0, "w1"));
        let centre = wall_edge(w1, "centre").unwrap();
        assert_eq!((centre.a, centre.b), ([0.0, 0.0], [1000.0, 0.0]));
        let mut curved = w1.clone();
        curved.bulge = 0.1;
        assert_eq!(wall_edge(&curved, "left").err(), Some("model.fl.pick.curved"));

        let edges: Vec<Edge> = walls.iter().map(|w| wall_edge(w, resolve_face("inner", w, [500.0, 400.0])).unwrap()).collect();
        let j = join_edges(&edges, true);
        assert_eq!(j.points, vec![[100.0, 100.0], [900.0, 100.0], [900.0, 700.0], [100.0, 700.0]]);
        assert!(j.errors.is_empty() && j.open.is_none());
        let jo = join_edges(&edges[..3], false);
        assert_eq!(jo.points, vec![[100.0, 100.0], [900.0, 100.0], [900.0, 700.0], [100.0, 700.0]]);
        assert_eq!(jo.open, Some([[100.0, 100.0], [100.0, 700.0]]));
        let j1 = join_edges(&edges[..1], true);
        assert_eq!((j1.points, j1.open), (vec![[100.0, 100.0], [900.0, 100.0]], Some([[100.0, 100.0], [900.0, 100.0]])));
        let j0 = join_edges(&[], true);
        assert!(j0.points.is_empty() && j0.open.is_none());
        // parallel neighbours: the first two edges of a plain horizontal pair.
        let par = vec![
            Edge { a: [0.0, 0.0], b: [1000.0, 0.0], t: 200.0, wall: "a".into() },
            Edge { a: [0.0, 100.0], b: [1000.0, 100.0], t: 200.0, wall: "b".into() },
        ];
        let jp = join_edges(&par, true);
        assert_eq!(jp.points, vec![[0.0, 0.0], [1000.0, 0.0], [1000.0, 100.0], [0.0, 100.0]]);
        assert_eq!(jp.errors.len(), 1);
        assert_eq!((jp.errors[0].kind, jp.errors[0].edges, jp.errors[0].at), ("parallel", [1, 2], [1000.0, 50.0]));
        assert_eq!(jp.open, Some([[0.0, 0.0], [0.0, 100.0]]));

        let items = vec![
            Item::Point([100.0, 100.0]),
            Item::Wall { wall: "w1".into(), face: Some("inner".into()) },
            Item::Wall { wall: "w2".into(), face: Some("inner".into()) },
            Item::Wall { wall: "w3".into(), face: Some("inner".into()) },
            Item::Wall { wall: "w4".into(), face: Some("inner".into()) },
        ];
        let oo = outline_of(&items, &walls, None);
        assert_eq!(
            oo.points,
            vec![[100.0, 100.0], [100.0, 100.0], [900.0, 100.0], [900.0, 700.0], [100.0, 700.0], [100.0, 100.0]]
        );
        assert!(oo.errors.is_empty() && oo.open.is_none() && oo.closed);
        let items2 = items[1..].to_vec();
        let oo2 = outline_of(&items2, &walls, None);
        assert_eq!(oo2.points, vec![[100.0, 100.0], [900.0, 100.0], [900.0, 700.0], [100.0, 700.0]]);
        assert!(oo2.closed);
    }

    #[test]
    fn floor_outline_check() {
        // Node oracle values from app/floor-outline.js (2026-12-20).
        let sq = vec![[0.0, 0.0], [1000.0, 0.0], [1000.0, 800.0], [0.0, 800.0]];
        assert!(check_outline(&sq, true).is_empty());
        let bowtie = vec![[0.0, 0.0], [1000.0, 1000.0], [0.0, 1000.0], [1000.0, 0.0]];
        let c2 = check_outline(&bowtie, true);
        assert_eq!(c2.len(), 1);
        assert_eq!((c2[0].kind, c2[0].edges.clone()), ("crosses", Some(vec![1, 3])));
        assert!(approx(c2[0].at[0], 500.0) && approx(c2[0].at[1], 500.0));
        let tri = vec![[0.0, 0.0], [100.0, 0.0], [100.0, 100.0]];
        let c3 = check_outline(&tri, false);
        assert_eq!(c3.len(), 3);
        assert_eq!((c3[0].kind, c3[0].at), ("open", [0.0, 0.0]));
        assert_eq!((c3[1].kind, c3[1].at), ("open", [100.0, 100.0]));
        assert_eq!(c3[2].kind, "small");
        assert!(approx(c3[2].at[0], 66.66666666666667) && approx(c3[2].at[1], 33.333333333333336));
        let c4 = check_outline(&[[0.0, 0.0], [100.0, 0.0]], true);
        assert_eq!(c4.len(), 1);
        assert_eq!((c4[0].kind, c4[0].at), ("small", [0.0, 0.0]));
        let c5 = check_outline(&[[0.0, 0.0], [1000.0, 0.0], [1000.0, 800.0], [0.0, 800.0], [0.0, 0.0]], true);
        assert_eq!(c5.len(), 1);
        assert_eq!((c5[0].kind, c5[0].at, c5[0].edges.clone()), ("small", [0.0, 0.0], Some(vec![5])));
        let j = serde_json::to_string(&c2[0].to_json()).unwrap_or_default();
        assert!(j.contains("\"kind\":\"crosses\""));
        // a refused wall in the pick list becomes a wall error.
        let mut cur = walls_curved();
        let err = outline_of(&[Item::Wall { wall: "c".into(), face: None }], &cur, None);
        assert_eq!(err.errors.len(), 1);
        let jw = err.errors[0].to_json();
        assert_eq!(jw["kind"], "wall");
        assert_eq!(jw["key"], "model.fl.pick.curved");
        cur.clear();
    }

    fn walls_curved() -> Vec<Wall> {
        let mut w = building();
        w[0].bulge = 0.2;
        w[0].guid = "c".into();
        w
    }
}
