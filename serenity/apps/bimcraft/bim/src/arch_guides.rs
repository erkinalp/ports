//! guides.js — guide lines, endless construction lines in the plan (MW.331; the JavaScript 0.14.0 `app/guides.js`).
//! No DOM, no IFC objects: the pure half used by `guides-model.js` (the pset on the project) and the view/plane
//! snapping. A guide is `{ id, scope, level, p, d }` in plan millimetres (or view/plane axes for those scopes),
//! `d` a unit vector. The model side (reading/writing `CadCraft_GuideLines` and the view/plane lists) waits on the
//! writer; this module is everything the plan, the view and the work plane compute from a guide list.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value as J;

use crate::js::{num_str, round, str_num};

pub const MAX: usize = 500;
/// Millimetres each way for the snap list: an endless line as far as any plan reaches.
pub const SPAN: f64 = 1e5;
pub const DASH: [(&str, &[f64]); 4] = [
    ("dash", &[5.0, 4.0]),
    ("dot", &[1.5, 3.5]),
    ("dashdot", &[9.0, 3.0, 1.5, 3.0]),
    ("solid", &[]),
];
pub const COLORS: [&str; 5] = ["#1f8fc4", "#2a9d6f", "#c2410c", "#a21caf", "#6b7280"];
pub const DEFAULT_COLOR: &str = COLORS[0];
pub const DEFAULT_DASH: &str = "dash";

/// A work-plane or view frame: origin and three unit axes (model mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Frame3 {
    pub o: [f64; 3],
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub n: [f64; 3],
}

/// A guide line. `view` is kept for scope `view`, `plane` for scope `plane`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Guide {
    pub id: String,
    pub scope: String,
    pub level: String,
    pub p: [f64; 2],
    pub d: [f64; 2],
    pub view: Option<String>,
    pub plane: Option<Frame3>,
}

/// A point-and-direction pair (a guide or a line in the plan) with a unit direction.
#[derive(Debug, Clone, PartialEq)]
pub struct PD {
    pub p: [f64; 2],
    pub d: [f64; 2],
}

/// A line with a thickness (a wall face) or a plain guide line.
#[derive(Debug, Clone, PartialEq)]
pub struct LineSpec {
    pub p: [f64; 2],
    pub d: [f64; 2],
    pub t: f64,
}

/// A guide style (colour and dash pattern name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Style {
    pub color: String,
    pub dash: String,
}

/// One entry of the plan's snap list: a very long segment of a shown guide.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapLine {
    pub a: [f64; 2],
    pub b: [f64; 2],
    pub guide: String,
}

/// The nearest shown guide to a point and its distance.
#[derive(Debug, Clone, PartialEq)]
pub struct Nearest {
    pub index: usize,
    pub d: f64,
}

/// A guide as a view shows it (`own` for the view's own guides, otherwise a plan guide standing upright).
#[derive(Debug, Clone, PartialEq)]
pub struct ViewGuide {
    pub id: String,
    pub p: [f64; 2],
    pub d: [f64; 2],
    pub own: bool,
    pub guide: Guide,
}

/// A guide on a work plane, in the plane's axes.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaneGuide {
    pub id: String,
    pub p: [f64; 2],
    pub d: [f64; 2],
    pub guide: Guide,
}

/// A snap result: an intersection of two guides or a point on one.
#[derive(Debug, Clone, PartialEq)]
pub struct Snap2d {
    pub p: [f64; 2],
    /// `int` or `on`
    pub kind: &'static str,
    pub ids: Vec<String>,
}

/// The upright x's and level y's of a snap list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Targets {
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
}

/// The two grips: the defining point and a turn point `reach` away.
#[derive(Debug, Clone, PartialEq)]
pub struct Grips {
    pub at: [f64; 2],
    pub turn: [f64; 2],
}

/// The line of the view a plan guide is projected into: its origin and right direction (3D).
#[derive(Debug, Clone, PartialEq)]
pub struct ViewFrame {
    pub o: [f64; 3],
    pub right: [f64; 3],
}

fn fin(v: f64) -> bool {
    v.is_finite()
}

fn norm(d: [f64; 2]) -> Option<[f64; 2]> {
    let l = d[0].hypot(d[1]);
    if l > 1e-12 { Some([d[0] / l, d[1] / l]) } else { None }
}

/// JS `Number(v)` for a JSON value (the guide fields come from untrusted saved data).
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
        Some(_) => f64::NAN,
    }
}

/// `String(v)` for the id / level / view fields (null/absent gives the empty string).
fn text_of(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Bool(b)) => b.to_string(),
        Some(J::Number(n)) => match n.as_f64() {
            Some(x) => num_str(x),
            None => n.to_string(),
        },
        Some(_) => String::new(),
    }
}

fn pt_of(v: Option<&J>) -> Option<[f64; 2]> {
    let Some(J::Array(a)) = v else { return None };
    if a.len() < 2 {
        return None;
    }
    let x = num_of(a.first());
    let y = num_of(a.get(1));
    if fin(x) && fin(y) { Some([x, y]) } else { None }
}

fn v3_of(v: Option<&J>) -> Option<[f64; 3]> {
    let Some(J::Array(a)) = v else { return None };
    if a.len() < 3 {
        return None;
    }
    let mut out = [0.0; 3];
    for (i, slot) in out.iter_mut().enumerate() {
        let x = num_of(a.get(i));
        if !fin(x) || x.abs() >= 1e9 {
            return None;
        }
        *slot = x;
    }
    Some(out)
}

fn clean_frame(f: Option<&J>) -> Option<Frame3> {
    let f = f?;
    if !f.is_object() {
        return None;
    }
    let o = v3_of(f.get("o"))?;
    let x = v3_of(f.get("x"))?;
    let y = v3_of(f.get("y"))?;
    let n = v3_of(f.get("n"))?;
    let u = |a: [f64; 3]| -> Option<[f64; 3]> {
        let l = a[0].hypot(a[1]).hypot(a[2]);
        if l > 1e-9 { Some([a[0] / l, a[1] / l, a[2] / l]) } else { None }
    };
    Some(Frame3 { o, x: u(x)?, y: u(y)?, n: u(n)? })
}

fn base36(mut n: u64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".to_string();
    }
    let mut out = Vec::new();
    while n > 0 {
        let r = (n % 36) as usize;
        out.push(DIGITS[r]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

fn fresh_id(next: &mut dyn FnMut() -> String) -> String {
    let id = next();
    id.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .take(24)
        .collect()
}

/// `newId()`: a fresh id `g` + base-36 counter. The JS stamps `Date.now()`; the port keeps the same shape and
/// uniqueness without a clock.
pub fn new_id() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("g{}", base36(n))
}

fn view_re_ok(v: &str) -> bool {
    let rest = v
        .strip_prefix("elevation:")
        .or_else(|| v.strip_prefix("section:"));
    let Some(r) = rest else { return false };
    let n = r.chars().count();
    (1..=60).contains(&n)
        && r.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '$' | '.' | '-'))
}

/// `cleanGuides(raw)`: untrusted data (a saved list, a JSON string, or `{ guides: [...] }`) → guides; bad rows are
/// dropped and at most [`MAX`] are kept.
pub fn clean_guides(raw: &J) -> Vec<Guide> {
    clean_guides_with(raw, &mut new_id)
}

/// As [`clean_guides`], with the caller's id source for missing or duplicate ids (tests and the model save).
pub fn clean_guides_with(raw: &J, next_id: &mut dyn FnMut() -> String) -> Vec<Guide> {
    let parsed;
    let mut list: &J = raw;
    if let J::String(s) = raw {
        match serde_json::from_str::<J>(s) {
            Ok(v) => {
                parsed = v;
                list = &parsed;
            }
            Err(_) => return Vec::new(),
        }
    }
    if let J::Object(o) = list {
        match o.get("guides") {
            Some(v @ J::Array(_)) => list = v,
            _ => return Vec::new(),
        }
    }
    let J::Array(items) = list else { return Vec::new() };
    let mut out = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for x in items.iter().take(MAX) {
        let Some(o) = x.as_object() else { continue };
        let Some(p) = pt_of(o.get("p")) else { continue };
        let Some(draw) = pt_of(o.get("d")) else { continue };
        let Some(d) = norm(draw) else { continue };
        if p[0].abs() > 1e9 || p[1].abs() > 1e9 {
            continue;
        }
        let raw_id: String = text_of(o.get("id"))
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .take(24)
            .collect();
        let mut id = raw_id;
        if id.is_empty() || seen.contains(&id) {
            id = fresh_id(next_id);
        }
        seen.push(id.clone());
        let scope = match o.get("scope").and_then(J::as_str) {
            Some(s @ ("model" | "view" | "plane")) => s.to_string(),
            _ => "level".to_string(),
        };
        let level = if scope == "level" {
            let lv = text_of(o.get("level"));
            crate::js::slice16(&lv, 80)
        } else {
            String::new()
        };
        if scope == "level" && level.is_empty() {
            continue;
        }
        let mut one = Guide {
            id,
            scope: scope.clone(),
            level,
            p,
            d,
            view: None,
            plane: None,
        };
        if scope == "view" {
            let v = text_of(o.get("view"));
            if !view_re_ok(&v) {
                continue;
            }
            one.view = Some(v);
        } else if scope == "plane" {
            let Some(f) = clean_frame(o.get("plane")) else { continue };
            one.plane = Some(f);
        }
        out.push(one);
    }
    out
}

impl Guide {
    fn pd(&self) -> PD {
        PD { p: self.p, d: self.d }
    }
}

/// `through(p, d)`.
pub fn through(p: [f64; 2], d: [f64; 2]) -> Option<PD> {
    let u = norm(d)?;
    if fin(p[0]) && fin(p[1]) { Some(PD { p, d: u }) } else { None }
}

/// `twoPoints(a, b)`.
pub fn two_points(a: [f64; 2], b: [f64; 2]) -> Option<PD> {
    if fin(a[0]) && fin(a[1]) && fin(b[0]) && fin(b[1]) {
        through(a, [b[0] - a[0], b[1] - a[1]])
    } else {
        None
    }
}

/// `level(p)`: a level guide through `p`.
pub fn level(p: [f64; 2]) -> Option<PD> {
    through(p, [1.0, 0.0])
}

/// `upright(p)`: an upright guide through `p`.
pub fn upright(p: [f64; 2]) -> Option<PD> {
    through(p, [0.0, 1.0])
}

/// `atAngle(p, deg)`.
pub fn at_angle(p: [f64; 2], deg: f64) -> Option<PD> {
    if !fin(deg) {
        return None;
    }
    through(p, [(deg * std::f64::consts::PI / 180.0).cos(), (deg * std::f64::consts::PI / 180.0).sin()])
}

/// `lineOf(line)`: a guide (or `{p, d}`) at thickness 0, or a wall segment with its thickness.
pub fn line_of_guide(g: &Guide) -> Option<LineSpec> {
    Some(LineSpec { p: g.p, d: norm(g.d)?, t: 0.0 })
}

/// `lineOf({a, b, t})`.
pub fn line_of_wall(a: [f64; 2], b: [f64; 2], t: f64) -> Option<LineSpec> {
    Some(LineSpec {
        p: a,
        d: norm([b[0] - a[0], b[1] - a[1]])?,
        t: if t > 0.0 { t } else { 0.0 },
    })
}

/// `parallel(line, distance, side)`: a line `distance` away on one side (+1 left of its direction, −1 right); from a
/// wall's face when it has a thickness.
pub fn parallel(line: &LineSpec, distance: f64, side: f64) -> Option<PD> {
    if !fin(distance) || distance < 0.0 {
        return None;
    }
    let s = if side < 0.0 { -1.0 } else { 1.0 };
    let n = [-line.d[1] * s, line.d[0] * s];
    let off = line.t / 2.0 + distance;
    through([line.p[0] + n[0] * off, line.p[1] + n[1] * off], line.d)
}

/// `side(g, p)`: +1 left of the guide's direction, −1 right, 0 on it.
pub fn side(g: &PD, p: [f64; 2]) -> i32 {
    let c = g.d[0] * (p[1] - g.p[1]) - g.d[1] * (p[0] - g.p[0]);
    if c.abs() < 1e-9 {
        0
    } else if c > 0.0 {
        1
    } else {
        -1
    }
}

/// `foot(g, p)`: the point of `g` nearest `p`.
pub fn foot(g: &PD, p: [f64; 2]) -> [f64; 2] {
    let s = (p[0] - g.p[0]) * g.d[0] + (p[1] - g.p[1]) * g.d[1];
    [g.p[0] + g.d[0] * s, g.p[1] + g.d[1] * s]
}

/// `clip(g, rect)`: the part of the endless line inside `[x0, y0, x1, y1]` (corners in any order).
pub fn clip(g: &PD, rect: [f64; 4]) -> Option<[[f64; 2]; 2]> {
    let x0 = rect[0].min(rect[2]);
    let y0 = rect[1].min(rect[3]);
    let x1 = rect[0].max(rect[2]);
    let y1 = rect[1].max(rect[3]);
    let mut t0 = f64::NEG_INFINITY;
    let mut t1 = f64::INFINITY;
    for (p, q) in [
        (-g.d[0], g.p[0] - x0),
        (g.d[0], x1 - g.p[0]),
        (-g.d[1], g.p[1] - y0),
        (g.d[1], y1 - g.p[1]),
    ] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            if r > t0 {
                t0 = r;
            }
        } else if r < t1 {
            t1 = r;
        }
    }
    if !(t0 <= t1) || !fin(t0) || !fin(t1) {
        return None;
    }
    Some([
        [g.p[0] + g.d[0] * t0, g.p[1] + g.d[1] * t0],
        [g.p[0] + g.d[0] * t1, g.p[1] + g.d[1] * t1],
    ])
}

/// `shown(g, levelGuid)`: a model guide shows on every level, a level guide on its own.
pub fn shown(g: &Guide, level_guid: &str) -> bool {
    g.scope == "model" || (g.scope == "level" && g.level == level_guid)
}

/// `snapLines(guides, levelGuid, span)`: very long segments of the shown guides for the plan's snap list.
pub fn snap_lines(guides: &[Guide], level_guid: &str, span: f64) -> Vec<SnapLine> {
    guides
        .iter()
        .filter(|g| shown(g, level_guid))
        .map(|g| SnapLine {
            a: [g.p[0] - g.d[0] * span, g.p[1] - g.d[1] * span],
            b: [g.p[0] + g.d[0] * span, g.p[1] + g.d[1] * span],
            guide: g.id.clone(),
        })
        .collect()
}

/// `nearest(p, guides, levelGuid, tol)`: the nearest shown guide within `tol`.
pub fn nearest(p: [f64; 2], guides: &[Guide], level_guid: &str, tol: f64) -> Option<Nearest> {
    let mut best: Option<Nearest> = None;
    for (index, g) in guides.iter().enumerate() {
        if !shown(g, level_guid) {
            continue;
        }
        let d = (g.d[0] * (p[1] - g.p[1]) - g.d[1] * (p[0] - g.p[0])).abs();
        if d <= tol && (best.is_none() || d < best.as_ref().map_or(f64::INFINITY, |b| b.d)) {
            best = Some(Nearest { index, d });
        }
    }
    best
}

/// `cross(a, b)`: the crossing of two endless lines, or `None` when parallel.
pub fn cross(a: &PD, b: &PD) -> Option<[f64; 2]> {
    let den = a.d[0] * b.d[1] - a.d[1] * b.d[0];
    if den.abs() < 1e-12 {
        return None;
    }
    let t = ((b.p[0] - a.p[0]) * b.d[1] - (b.p[1] - a.p[1]) * b.d[0]) / den;
    Some([a.p[0] + a.d[0] * t, a.p[1] + a.d[1] * t])
}

/// `moved(g, dx, dy)`.
pub fn moved(g: &Guide, dx: f64, dy: f64) -> Guide {
    let mut out = g.clone();
    out.p = [g.p[0] + dx, g.p[1] + dy];
    out
}

/// `turned(g, about, deg)`: the guide turned about `about`.
pub fn turned(g: &Guide, about: [f64; 2], deg: f64) -> Guide {
    let c = (deg * std::f64::consts::PI / 180.0).cos();
    let s = (deg * std::f64::consts::PI / 180.0).sin();
    let r = |v: [f64; 2]| [v[0] * c - v[1] * s, v[0] * s + v[1] * c];
    let q = r([g.p[0] - about[0], g.p[1] - about[1]]);
    let d = norm(r(g.d)).unwrap_or(g.d);
    let mut out = g.clone();
    out.p = [about[0] + q[0], about[1] + q[1]];
    out.d = d;
    out
}

/// `offsetCopy(g, distance, sd)`: a copy of `g` moved `distance` to one side with a fresh id.
pub fn offset_copy(g: &Guide, distance: f64, sd: f64) -> Option<Guide> {
    offset_copy_with(g, distance, sd, &mut new_id)
}

/// As [`offset_copy`] with the caller's id source.
pub fn offset_copy_with(g: &Guide, distance: f64, sd: f64, next_id: &mut dyn FnMut() -> String) -> Option<Guide> {
    let l = line_of_guide(g)?;
    let o = parallel(&l, distance, sd)?;
    let mut out = g.clone();
    out.id = fresh_id(next_id);
    out.p = o.p;
    out.d = o.d;
    Some(out)
}

/// `cleanStyle(raw)`: the colour and dash pattern of a guide, defaults for anything bad.
pub fn clean_style(raw: &J) -> Style {
    let parsed;
    let mut s = raw;
    if let J::String(text) = raw {
        match serde_json::from_str::<J>(text) {
            Ok(v) => {
                parsed = v;
                s = &parsed;
            }
            Err(_) => s = &J::Null,
        }
    }
    let color = match s.get("color").and_then(J::as_str) {
        Some(c)
            if c.len() == 7
                && c.starts_with('#')
                && c.get(1..).is_some_and(|r| r.chars().all(|ch| ch.is_ascii_hexdigit())) =>
        {
            c.to_ascii_lowercase()
        }
        _ => DEFAULT_COLOR.to_string(),
    };
    let dash = match s.get("dash").and_then(J::as_str) {
        Some(d) if DASH.iter().any(|(k, _)| *k == d) => d.to_string(),
        _ => DEFAULT_DASH.to_string(),
    };
    Style { color, dash }
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `modelInView(g, F)`: a plan model guide as an upright line in a view whose line is `{ o, right }`.
pub fn model_in_view(g: &Guide, f: &ViewFrame) -> Option<PD> {
    if g.scope != "model" {
        return None;
    }
    let q = cross(&g.pd(), &PD { p: [f.o[0], f.o[1]], d: [f.right[0], f.right[1]] })?;
    Some(PD {
        p: [q[0] * f.right[0] + q[1] * f.right[1], 0.0],
        d: [0.0, 1.0],
    })
}

/// `viewGuides(list, key, F)`: what the view `key` (frame `F`) shows, in the view's axes.
pub fn view_guides(list: &[Guide], key: &str, f: Option<&ViewFrame>) -> Vec<ViewGuide> {
    let mut out = Vec::new();
    for g in list {
        if g.scope == "view" && g.view.as_deref() == Some(key) {
            out.push(ViewGuide {
                id: g.id.clone(),
                p: g.p,
                d: g.d,
                own: true,
                guide: g.clone(),
            });
        } else if g.scope == "model" {
            if let Some(fr) = f {
                if let Some(m) = model_in_view(g, fr) {
                    out.push(ViewGuide {
                        id: g.id.clone(),
                        p: m.p,
                        d: m.d,
                        own: false,
                        guide: g.clone(),
                    });
                }
            }
        }
    }
    out
}

/// `planeWorld(F, p)`: a plane point as a model point.
pub fn plane_world(f: &Frame3, p: [f64; 2]) -> [f64; 3] {
    [
        f.o[0] + f.x[0] * p[0] + f.y[0] * p[1],
        f.o[1] + f.x[1] * p[0] + f.y[1] * p[1],
        f.o[2] + f.x[2] * p[0] + f.y[2] * p[1],
    ]
}

/// `samePlane(a, b)`: the same plane, either side.
pub fn same_plane(a: &Frame3, b: &Frame3) -> bool {
    (dot3(a.n, b.n).abs() - 1.0).abs() < 1e-6
        && dot3([b.o[0] - a.o[0], b.o[1] - a.o[1], b.o[2] - a.o[2]], a.n).abs() < 0.5
}

/// `planeGuides(list, F)`: the plane guides that lie on plane `F`, in `F`'s own axes.
pub fn plane_guides(list: &[Guide], f: &Frame3) -> Vec<PlaneGuide> {
    let mut out = Vec::new();
    for g in list {
        if g.scope != "plane" {
            continue;
        }
        let Some(gp) = g.plane.as_ref() else { continue };
        if !same_plane(gp, f) {
            continue;
        }
        let a = plane_world(gp, g.p);
        let b = plane_world(gp, [g.p[0] + g.d[0], g.p[1] + g.d[1]]);
        let loc = |w: [f64; 3]| {
            let r = [w[0] - f.o[0], w[1] - f.o[1], w[2] - f.o[2]];
            [dot3(r, f.x), dot3(r, f.y)]
        };
        let a2 = loc(a);
        let b2 = loc(b);
        if let Some(d) = norm([b2[0] - a2[0], b2[1] - a2[1]]) {
            out.push(PlaneGuide { id: g.id.clone(), p: a2, d, guide: g.clone() });
        }
    }
    out
}

/// `onPlane(F, g)`: a guide as the file keeps it, made on plane `F` from `{ p, d }` in `F`'s axes.
pub fn on_plane(f: &Frame3, g: &PD) -> Guide {
    Guide {
        id: String::new(),
        scope: "plane".to_string(),
        level: String::new(),
        p: g.p,
        d: g.d,
        view: None,
        plane: Some(Frame3 { o: f.o, x: f.x, y: f.y, n: f.n }),
    }
}

/// `snap2d(p, lines, tol)`: guide × guide first, then the nearest point on a guide.
pub fn snap2d(p: [f64; 2], lines: &[Guide], tol: f64) -> Option<Snap2d> {
    let near: Vec<&Guide> = lines
        .iter()
        .filter(|l| (l.d[0] * (p[1] - l.p[1]) - l.d[1] * (p[0] - l.p[0])).abs() <= tol * 4.0)
        .collect();
    let mut best: Option<(Snap2d, f64)> = None;
    for i in 0..near.len() {
        for j in (i + 1)..near.len() {
            let (Some(a), Some(b)) = (near.get(i), near.get(j)) else { continue };
            let Some(q) = cross(&a.pd(), &b.pd()) else { continue };
            let d = (q[0] - p[0]).hypot(q[1] - p[1]);
            if d <= tol && (best.is_none() || d < best.as_ref().map_or(f64::INFINITY, |x| x.1)) {
                best = Some((
                    Snap2d { p: q, kind: "int", ids: vec![a.id.clone(), b.id.clone()] },
                    d,
                ));
            }
        }
    }
    if let Some((s, _)) = best {
        return Some(s);
    }
    for l in &near {
        let d = (l.d[0] * (p[1] - l.p[1]) - l.d[1] * (p[0] - l.p[0])).abs();
        if d <= tol && (best.is_none() || d < best.as_ref().map_or(f64::INFINITY, |x| x.1)) {
            let lpd = l.pd();
            best = Some((
                Snap2d { p: foot(&lpd, p), kind: "on", ids: vec![l.id.clone()] },
                d,
            ));
        }
    }
    best.map(|(s, _)| s)
}

/// `targetsOf(lines)`: the upright guides' x and the level guides' y.
pub fn targets_of(lines: &[Guide]) -> Targets {
    let mut out = Targets::default();
    for l in lines {
        if l.d[0].abs() < 1e-9 {
            out.xs.push(l.p[0]);
        } else if l.d[1].abs() < 1e-9 {
            out.ys.push(l.p[1]);
        }
    }
    out
}

/// `gripsOf(g, reach)`: the two grips (move and turn).
pub fn grips_of(g: &Guide, reach: f64) -> Grips {
    Grips {
        at: g.p,
        turn: [g.p[0] + g.d[0] * reach, g.p[1] + g.d[1] * reach],
    }
}

/// `turnedTo(g, toward, snapDeg)`: the guide turned about its point to point at `toward`, snapped to a multiple of
/// `snapDeg` when within 2 degrees.
pub fn turned_to(g: &Guide, toward: [f64; 2], snap_deg: f64) -> Guide {
    let dx = toward[0] - g.p[0];
    let dy = toward[1] - g.p[1];
    if dx.hypot(dy) < 1e-9 {
        return g.clone();
    }
    let mut a = dy.atan2(dx) * 180.0 / std::f64::consts::PI;
    if snap_deg > 0.0 {
        let r = round(a / snap_deg) * snap_deg;
        if (r - a).abs() <= 2.0 {
            a = r;
        }
    }
    let mut out = g.clone();
    out.d = [
        (a * std::f64::consts::PI / 180.0).cos(),
        (a * std::f64::consts::PI / 180.0).sin(),
    ];
    out
}

/// `guideToJson(g)`: the stored shape of a guide.
pub fn guide_to_json(g: &Guide) -> J {
    let mut o = serde_json::Map::new();
    o.insert("id".into(), J::String(g.id.clone()));
    o.insert("scope".into(), J::String(g.scope.clone()));
    o.insert("level".into(), J::String(g.level.clone()));
    o.insert("p".into(), J::Array(vec![crate::js::jn(g.p[0]), crate::js::jn(g.p[1])]));
    o.insert("d".into(), J::Array(vec![crate::js::jn(g.d[0]), crate::js::jn(g.d[1])]));
    if let Some(v) = &g.view {
        o.insert("view".into(), J::String(v.clone()));
    }
    if let Some(f) = &g.plane {
        let arr = |a: [f64; 3]| J::Array(a.iter().map(|v| crate::js::jn(*v)).collect());
        let mut p = serde_json::Map::new();
        p.insert("o".into(), arr(f.o));
        p.insert("x".into(), arr(f.x));
        p.insert("y".into(), arr(f.y));
        p.insert("n".into(), arr(f.n));
        o.insert("plane".into(), J::Object(p));
    }
    J::Object(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn guides_clean_and_line_math() {
        // Node oracle values from app/guides.js (2026-12-20).
        assert_eq!(clean_guides(&J::String("bad".into())), Vec::new());
        let g = clean_guides(&json!("[{\"id\":\"a\",\"scope\":\"level\",\"level\":\"L\",\"p\":[10,20],\"d\":[0,2]}]"));
        assert_eq!(g.len(), 1);
        assert_eq!((g[0].id.as_str(), g[0].scope.as_str(), g[0].level.as_str()), ("a", "level", "L"));
        assert_eq!(g[0].d, [0.0, 1.0]);

        // id cleaned / duplicate replaced / scope defaults / plane + view frames.
        let mut n = 0;
        let raw = json!([
            {"id":"x","scope":"level","level":"L","p":[10,20],"d":[0,2]},
            {"id":"x","scope":"level","level":"L","p":[1,1],"d":[1,0]},
            {"scope":"model","p":[0,0],"d":[1,0]},
            {"p":[0,0],"d":[0,0]},
            {"id":"v1","scope":"view","view":"elevation:N","p":[1,2],"d":[0,1]},
            {"id":"p1","scope":"plane","plane":{"o":[0,0,0],"x":[1,0,0],"y":[0,1,0],"n":[0,0,1]},"p":[3,4],"d":[1,0]}
        ]);
        let gl = clean_guides_with(&raw, &mut || {
            n += 1;
            format!("gen{n}")
        });
        assert_eq!(gl.len(), 5);
        assert_eq!(gl[0].id, "x");
        assert_eq!(gl[1].id, "gen1");
        assert_eq!(gl[2].id, "gen2");
        assert_eq!(gl[2].scope, "model");
        assert_eq!(gl[2].level, "");
        assert_eq!(gl[3].view.as_deref(), Some("elevation:N"));
        assert_eq!(gl[3].level, "");
        assert!(gl[4].plane.is_some());
        // JSON round trip of the stored shape.
        assert_eq!(clean_guides(&J::Array(vec![guide_to_json(&gl[3])])), vec![gl[3].clone()]);

        // through / twoPoints / level / upright / atAngle.
        assert_eq!(two_points([1.0, 2.0], [4.0, 6.0]), Some(PD { p: [1.0, 2.0], d: [0.6, 0.8] }));
        assert_eq!(level([3.0, 4.0]), Some(PD { p: [3.0, 4.0], d: [1.0, 0.0] }));
        assert_eq!(upright([3.0, 4.0]), Some(PD { p: [3.0, 4.0], d: [0.0, 1.0] }));
        let a30 = at_angle([1.0, 1.0], 30.0).unwrap();
        assert!(approx(a30.d[0], 0.8660254037844387) && approx(a30.d[1], 0.49999999999999994));
        assert!(at_angle([1.0, 1.0], f64::NAN).is_none());
        assert!(two_points([0.0, 0.0], [0.0, 0.0]).is_none());

        // parallel (guide, wall face, side, bad distance, upright).
        let lg = line_of_guide(&Guide { id: "a".into(), scope: "level".into(), level: "L".into(), p: [0.0, 0.0], d: [1.0, 0.0], ..Default::default() }).unwrap();
        let p1 = parallel(&lg, 100.0, 1.0).unwrap();
        assert_eq!((p1.p, p1.d), ([0.0, 100.0], [1.0, 0.0]));
        let p2 = parallel(&lg, 100.0, -1.0).unwrap();
        assert_eq!((p2.p, p2.d), ([0.0, -100.0], [1.0, 0.0]));
        let w = line_of_wall([0.0, 0.0], [1000.0, 0.0], 200.0).unwrap();
        assert_eq!(parallel(&w, 50.0, 1.0).unwrap().p, [0.0, 150.0]);
        assert_eq!(parallel(&w, 50.0, -1.0).unwrap().p, [0.0, -150.0]);
        assert!(parallel(&lg, -1.0, 1.0).is_none());
        let up = line_of_guide(&Guide { id: "u".into(), scope: "level".into(), level: "L".into(), p: [5.0, 5.0], d: [0.0, 1.0], ..Default::default() }).unwrap();
        let pc = parallel(&up, 10.0, 1.0).unwrap();
        assert_eq!((pc.p, pc.d), ([-5.0, 5.0], [0.0, 1.0]));

        // clip / side / foot / cross.
        let dg = through([0.0, 0.0], [1.0, 1.0]).unwrap();
        assert_eq!(clip(&dg, [-10.0, -5.0, 30.0, 10.0]), Some([[-5.0, -5.0], [10.0, 10.0]]));
        assert_eq!(clip(&through([100.0, 100.0], [1.0, 0.0]).unwrap(), [0.0, 0.0, 50.0, 50.0]), None);
        let lgp = PD { p: lg.p, d: lg.d };
        assert_eq!(side(&lgp, [10.0, 5.0]), 1);
        assert_eq!(side(&lgp, [10.0, 0.0]), 0);
        assert_eq!(foot(&through([0.0, 10.0], [1.0, 0.0]).unwrap(), [7.0, 3.0]), [7.0, 10.0]);
        assert_eq!(cross(&lgp, &through([2.0, -1.0], [0.0, 1.0]).unwrap()), Some([2.0, 0.0]));
        assert_eq!(cross(&lgp, &through([2.0, -1.0], [1.0, 0.0]).unwrap()), None);
    }

    #[test]
    fn guides_show_snap_style_views_and_grips() {
        // Node oracle values from app/guides.js (2026-12-20).
        let list = clean_guides(&json!([
            {"id":"a","scope":"level","level":"L","p":[10,20],"d":[0,2]},
            {"id":"b","scope":"level","level":"L2","p":[5,5],"d":[1,0]},
            {"id":"m","scope":"model","p":[0,0],"d":[1,0]}
        ]));
        let shown_v: Vec<(String, bool)> = list.iter().map(|g| (g.id.clone(), shown(g, "L"))).collect();
        assert_eq!(shown_v, vec![("a".into(), true), ("b".into(), false), ("m".into(), true)]);
        let snaps = snap_lines(&list, "L", 10.0);
        assert_eq!(snaps.len(), 2);
        assert_eq!((snaps[0].a, snaps[0].b, snaps[0].guide.as_str()), ([10.0, 10.0], [10.0, 30.0], "a"));
        assert_eq!((snaps[1].a, snaps[1].b), ([-10.0, 0.0], [10.0, 0.0]));
        assert!(nearest([6.0, 6.0], &list, "L", 2.0).is_none());
        let nr = nearest([6.0, 6.0], &list, "L2", 2.0).unwrap();
        assert_eq!((nr.index, nr.d), (1, 1.0));

        // moved / turned / offsetCopy with a deterministic id.
        let lg = Guide { id: "a".into(), scope: "level".into(), level: "L".into(), p: [0.0, 0.0], d: [1.0, 0.0], ..Default::default() };
        let mv = moved(&lg, 3.0, 4.0);
        assert_eq!((mv.p, mv.d), ([3.0, 4.0], [1.0, 0.0]));
        let t = turned(&through([1.0, 0.0], [1.0, 0.0]).map(|t| Guide { p: t.p, d: t.d, ..lg.clone() }).unwrap(), [0.0, 0.0], 90.0);
        assert!(approx(t.p[0], 6.123233995736766e-17) && approx(t.p[1], 1.0));
        assert!(approx(t.d[0], 6.123233995736766e-17) && approx(t.d[1], 1.0));
        let tg = turned(&lg, [2.0, 2.0], 45.0);
        assert!(approx(tg.p[0], 1.9999999999999998) && approx(tg.p[1], -0.8284271247461898));
        assert!(approx(tg.d[0], 0.7071067811865476) && approx(tg.d[1], 0.7071067811865475));
        let oc = offset_copy_with(&lg, 25.0, 1.0, &mut || "gnew".into()).unwrap();
        assert_eq!((oc.id.as_str(), oc.p, oc.d), ("gnew", [0.0, 25.0], [1.0, 0.0]));

        // style.
        assert_eq!(clean_style(&J::Null), Style { color: "#1f8fc4".into(), dash: "dash".into() });
        assert_eq!(clean_style(&json!({"color":"#AABBCC","dash":"dot"})), Style { color: "#aabbcc".into(), dash: "dot".into() });
        assert_eq!(clean_style(&J::String("{\"color\":\"#123456\",\"dash\":\"solid\"}".into())), Style { color: "#123456".into(), dash: "solid".into() });
        assert_eq!(clean_style(&json!({"color":"red","dash":"nope"})), Style { color: "#1f8fc4".into(), dash: "dash".into() });

        // modelInView / viewGuides.
        let f = ViewFrame { o: [10.0, 10.0, 0.0], right: [0.0, 1.0, 0.0] };
        let mg = Guide { id: "m".into(), scope: "model".into(), level: String::new(), p: [5.0, 0.0], d: [1.0, 0.0], ..Default::default() };
        let m = model_in_view(&mg, &f).unwrap();
        assert_eq!((m.p, m.d), ([0.0, 0.0], [0.0, 1.0]));
        assert!(model_in_view(&lg, &f).is_none());
        let vg = view_guides(
            &[
                Guide { id: "v".into(), scope: "view".into(), level: String::new(), p: [1.0, 2.0], d: [0.0, 1.0], view: Some("elevation:N".into()), plane: None },
                mg.clone(),
            ],
            "elevation:N",
            Some(&f),
        );
        assert_eq!(vg.len(), 2);
        assert_eq!((vg[0].id.as_str(), vg[0].p, vg[0].d, vg[0].own), ("v", [1.0, 2.0], [0.0, 1.0], true));
        assert_eq!((vg[1].id.as_str(), vg[1].p, vg[1].d, vg[1].own), ("m", [0.0, 0.0], [0.0, 1.0], false));

        // plane world / same plane / plane guides / onPlane.
        let pl = Frame3 { o: [0.0, 0.0, 2.0], x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], n: [0.0, 0.0, 1.0] };
        assert_eq!(plane_world(&pl, [3.0, 4.0]), [3.0, 4.0, 2.0]);
        let flipped = Frame3 { o: [0.0, 0.0, 5.0], x: [-1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], n: [0.0, 0.0, 1.0] };
        let other = Frame3 { o: [0.0, 0.0, 5.0], x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], n: [0.0, 0.0, -1.0] };
        assert!(same_plane(&pl, &pl));
        assert!(!same_plane(&pl, &flipped));
        assert!(!same_plane(&pl, &other));
        let pg = clean_guides(&json!([
            {"id":"p","scope":"plane","plane":{"o":[0,0,2],"x":[1,0,0],"y":[0,1,0],"n":[0,0,1]},"p":[3,4],"d":[1,0]},
            {"id":"q","scope":"plane","plane":{"o":[0,0,5],"x":[-1,0,0],"y":[0,-1,0],"n":[0,0,-1]},"p":[1,0],"d":[0,1]}
        ]));
        let pgs = plane_guides(&pg, &pl);
        assert_eq!(pgs.len(), 1);
        assert_eq!((pgs[0].id.as_str(), pgs[0].p, pgs[0].d), ("p", [3.0, 4.0], [1.0, 0.0]));
        let onp = on_plane(&pl, &two_points([1.0, 2.0], [3.0, 4.0]).unwrap());
        assert_eq!(onp.scope, "plane");
        assert_eq!(onp.level, "");
        assert_eq!(onp.plane.as_ref().unwrap().o, [0.0, 0.0, 2.0]);
        assert!(approx(onp.d[0], 0.7071067811865475) && approx(onp.d[1], 0.7071067811865475));

        // snap2d / targetsOf / grips / turnedTo.
        let lines: Vec<Guide> = vec![
            Guide { id: "l0".into(), p: [0.0, 0.0], d: [1.0, 0.0], scope: "plane".into(), ..Default::default() },
            Guide { id: "l1".into(), p: [10.0, 0.0], d: [0.0, 1.0], scope: "plane".into(), ..Default::default() },
            Guide { id: "l2".into(), p: [5.0, 0.0], d: [0.7071067811865476, 0.7071067811865475], scope: "plane".into(), ..Default::default() },
        ];
        let s = snap2d([4.8, 0.1], &lines, 0.5).unwrap();
        assert_eq!((s.kind, s.ids), ("int", vec!["l0".to_string(), "l2".to_string()]));
        assert!(approx(s.p[0], 5.0) && approx(s.p[1], 0.0));
        let s2 = snap2d([4.8, 0.1], &lines[..2], 0.5).unwrap();
        assert_eq!((s2.kind, s2.ids), ("on", vec!["l0".to_string()]));
        assert!(approx(s2.p[0], 4.8) && approx(s2.p[1], 0.0));
        assert!(snap2d([20.0, 20.0], &lines, 0.5).is_none());
        let tgt = targets_of(&lines);
        assert_eq!((tgt.xs, tgt.ys), (vec![10.0], vec![0.0]));
        let gr = grips_of(&lg, 50.0);
        assert_eq!((gr.at, gr.turn), ([0.0, 0.0], [50.0, 0.0]));
        let tt = turned_to(&lg, [0.0, 1.0], 0.0);
        assert!(approx(tt.d[0], 6.123233995736766e-17) && approx(tt.d[1], 1.0));
        let tt2 = turned_to(&lg, [0.05, 1.0], 15.0);
        assert!(approx(tt2.d[0], 0.04993761694389225) && approx(tt2.d[1], 0.9987523388778446));
        let tt0 = turned_to(&lg, [0.0, 0.0], 0.0);
        assert_eq!(tt0, lg);
        // the public helpers against an empty guide list.
        assert_eq!(clean_guides(&json!({"guides": []})), Vec::new());
        assert_eq!(snap_lines(&[], "L", SPAN).len(), 0);
        let _ = MAX;
        let _ = (COLORS, DASH);
    }
}
