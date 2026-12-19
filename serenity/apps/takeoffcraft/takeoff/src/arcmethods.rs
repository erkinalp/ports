//! `arcmethods.js` — the ten AutoCAD-style ways to draw an arc segment in a run or an outline (TakeoffCraft 0.9
//! FX.137). The geometry is [`crate::arcs`] (lib/arcs); this file only adapts it to TakeoffCraft:
//! - the arc starts at the run's last point, so the "start" step is never asked; the answers so far are `got` — a
//!   point (sheet units) or a number (an angle, direction, length or radius);
//! - the result is the new end point and the bulge on the last point (geom::bulge_through), so the saved format does
//!   not change;
//! - everything is worked in the frame the person SEES: a mirrored sheet is reflected before solving and back after;
//! - typed lengths and radii are read like every typed length in TakeoffCraft (a bare number is feet) and divided by
//!   the sheet's feet-per-unit; angles are degrees.

use crate::arcs::{self, Arc, From, In};
use crate::geom::{P, bulge_through, dist, seg_length};
use crate::jsmath::{atan2, cos, sin};
use crate::typein::{screen_dir, signed_length};
use core::f64::consts::PI;

/// The ten methods in menu order (Continue is a CadCraft thing).
pub const METHOD_ORDER: [&str; 10] = ["3P", "SCE", "SCA", "SCL", "SEA", "SED", "SER", "CSE", "CSA", "CSL"];

/// The steps a click or typed number gives a value (not a point).
fn is_scalar(role: &str) -> bool {
    matches!(role, "angle" | "length" | "direction" | "radius")
}

/// +1 when counter-clockwise in sheet units looks counter-clockwise on screen, -1 when the sheet is mirrored.
pub fn handedness(linear: &[f64; 4]) -> f64 {
    if linear.get(0).copied().unwrap_or(0.0) * linear.get(3).copied().unwrap_or(0.0)
        - linear.get(1).copied().unwrap_or(0.0) * linear.get(2).copied().unwrap_or(0.0)
        < 0.0
    {
        1.0
    } else {
        -1.0
    }
}

fn flip(p: P, sg: f64) -> P {
    P::new(p.x, sg * p.y)
}

/// `asks(id)`: the steps after the start.
pub fn asks(id: &str) -> Vec<&'static str> {
    arcs::roles(id).map(|r| r.iter().copied().filter(|x| *x != "start").collect()).unwrap_or_default()
}

/// The step the arc waits for, or None once every input is in.
pub fn next_role(id: &str, got_len: usize) -> Option<&'static str> {
    asks(id).get(got_len).copied()
}

/// The inputs for arcs.js in ROLES order, in the seen frame, as far as `got` goes.
fn vector(id: &str, last: P, got: &[In], sg: f64) -> Vec<In> {
    let mut out: Vec<In> = Vec::new();
    let mut g = 0usize;
    for role in arcs::roles(id).unwrap_or(&[]) {
        if *role == "start" {
            out.push(In::P(flip(last, sg)));
        } else if let Some(v) = got.get(g) {
            g = g.saturating_add(1);
            out.push(match v {
                In::P(p) => In::P(flip(*p, sg)),
                In::N(n) => In::N(*n),
            });
        } else {
            break;
        }
    }
    out
}

/// The arc (seen frame) as the segment the run takes: its other end, a point on it between, and the bulge from `last`.
fn segment(arc: &Arc, last: P, sg: f64) -> Result<Seg, &'static str> {
    let [mut s, m, mut e] = arcs::three_points(arc);
    s = flip(s, sg);
    e = flip(e, sg);
    let m = flip(m, sg);
    if dist(&e, &last) < dist(&s, &last) {
        std::mem::swap(&mut s, &mut e);
    }
    let _ = s;
    if dist(&last, &e) < 1e-9 * (1.0 + arc.r) {
        return Err("same");
    }
    let b = bulge_through(&last, &m, &e);
    if b != 0.0 && !b.is_nan() { Ok(Seg { end: e, mid: m, b }) } else { Err("line") }
}

/// The result of a finished arc: its other end, a point on it between, and the bulge stored on `last`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seg {
    pub end: P,
    pub mid: P,
    pub b: f64,
}

impl Seg {
    /// The arc's length in sheet units (`segLength(last, end, b)`).
    pub fn length(&self, last: P) -> f64 {
        seg_length(&last, &self.end, self.b)
    }
}

/// All inputs are in: the arc as a segment, or the error word (`same`, `line`, `chord`, `angle`, `direction`,
/// `radius`, `incomplete`).
pub fn finish(id: &str, last: P, got: &[In], sg: f64) -> Result<Seg, &'static str> {
    if next_role(id, got.len()).is_some() {
        return Err("incomplete");
    }
    let v = vector(id, last, got, sg);
    let arc = arcs::solve(id, &v, None)?;
    segment(&arc, last, sg)
}

/// The arc while the last input follows the pointer at `cursor` (sheet units); None while earlier inputs are still
/// missing or it has none.
pub fn preview(id: &str, last: P, got: &[In], cursor: P, sg: f64) -> Option<Seg> {
    if next_role(id, got.len()).is_none() || got.len() != asks(id).len().saturating_sub(1) {
        return None;
    }
    let v = vector(id, last, got, sg);
    let arc = arcs::drag(id, &v, flip(cursor, sg), None)?;
    segment(&arc, last, sg).ok()
}

/// A click at `p` for the step `role`: a point as it is, otherwise the pointer's meaning for that step.
pub fn click_value(id: &str, last: P, got: &[In], p: P, sg: f64) -> In {
    let Some(role) = next_role(id, got.len()) else { return In::P(p) };
    if !is_scalar(role) {
        return In::P(p);
    }
    let v = vector(id, last, got, sg);
    arcs::pointer_value(id, &v, flip(p, sg), None)
}

/// The drawing context of a typed entry: the sheet scale (feet per unit) and the view's linear matrix.
#[derive(Debug, Clone, Copy)]
pub struct TypedCtx {
    pub ft_per_unit: f64,
    pub linear: [f64; 4],
}

/// The result of a typed scalar entry: the value in the solver's frame, or an error key.
pub fn typed_value(role: &str, text: &str, ctx: &TypedCtx) -> Result<f64, &'static str> {
    let s: String = cc_m3d::js::trim(text).chars().map(|c| if matches!(c, '−' | '–' | '—') { '-' } else { c }).collect();
    if role == "angle" || role == "direction" {
        let Some(num) = parse_angle(&s) else { return Err("arc.err.num") };
        let rad = num * PI / 180.0;
        if role == "angle" {
            return Ok(rad);
        }
        let Some(u) = screen_dir(&ctx.linear, cos(rad), sin(rad)) else { return Err("typein.err.read") };
        return Ok(atan2(handedness(&ctx.linear) * u.y, u.x));
    }
    if role == "length" || role == "radius" {
        if !(ctx.ft_per_unit > 0.0) {
            return Err("typein.err.noscale");
        }
        let Some(ft) = signed_length(&s) else { return Err("typein.err.read") };
        if ft == 0.0 {
            return Err("typein.err.read");
        }
        return Ok(ft / ctx.ft_per_unit);
    }
    Err("typein.err.read")
}

/// `/^([+-]?(?:\d+\.?\d*|\.\d+))\s*(?:°|deg|degrees?)?$/i` → the number, or None.
fn parse_angle(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    let mut i = 0usize;
    if matches!(b.first(), Some(b'+') | Some(b'-')) {
        i = i.saturating_add(1);
    }
    let mut digits = 0usize;
    while b.get(i).is_some_and(u8::is_ascii_digit) {
        i = i.saturating_add(1);
        digits = digits.saturating_add(1);
    }
    if b.get(i) == Some(&b'.') {
        i = i.saturating_add(1);
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i = i.saturating_add(1);
            digits = digits.saturating_add(1);
        }
    }
    if digits == 0 {
        return None;
    }
    let num = s.get(..i)?;
    let rest = s.get(i..)?;
    let mut r = rest;
    while r.starts_with(' ') || r.starts_with('\t') || r.starts_with('\u{00a0}') {
        r = r.get(1..)?;
    }
    if !r.is_empty() {
        let low = r.to_ascii_lowercase();
        let ok = low.starts_with('°') || low == "deg" || low == "degree" || low == "degrees";
        if !ok {
            return None;
        }
    }
    num.parse::<f64>().ok()
}
