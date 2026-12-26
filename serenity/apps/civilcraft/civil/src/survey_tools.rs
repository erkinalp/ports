//! survey-tools.js — the part of the surveyor's tools that measure-tools.js imports (0.15 s-2732): the direction text
//! (bearing / azimuth in the angle unit's format), the line label text and placement, the curve facts and their text
//! lines, the stacked-block placement and the label-field cleaner. The rest of survey-tools.js (`inverse`, `fitLine`,
//! `fitCircle`, `arcAlignment`, `PRESETS`) is not ported here yet: this is the subset `measure-tools.js` calls, ported
//! with it so the plan's measure and label tools have their exact arithmetic.
//!
//! Directions are radians the maths way (0 = east, counter-clockwise); an azimuth is degrees clockwise from north
//! (`az = 90° − direction`). The bearing text is units.js `bearing()`; this file adds the azimuth, the angle formats
//! the project's angle unit asks for, and the geometry.

use crate::i18n::t;
use crate::js::{JsMath, hypot, round};
use crate::units::{bearing, dms, fixed};
use serde_json::Value;
use std::f64::consts::PI;

const DEG: f64 = PI / 180.0;

/// `LINE_FIELDS`: the fields a straight label can show, in the order the editor lists them.
pub const LINE_FIELDS: [&str; 2] = ["dir", "dist"];
/// `CURVE_FIELDS`: the fields a curve label can show.
pub const CURVE_FIELDS: [&str; 9] = ["radius", "length", "delta", "tangent", "chordDir", "chord", "direction", "external", "mid"];
/// `DEFAULT_CURVE_FIELDS` (`PRESETS.curve.common`): radius, arc length, delta.
pub const DEFAULT_CURVE_FIELDS: [&str; 3] = ["radius", "length", "delta"];

fn fin_pt(p: &crate::geo::P2) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

/// `azimuthOf(dir)`: degrees [0, 360), clockwise from north.
pub fn azimuth_of(dir: f64) -> f64 {
    let mut az = (90.0 - (dir * 180.0) / PI) % 360.0;
    if az < 0.0 {
        az += 360.0;
    }
    if az >= 360.0 - 1e-12 { 0.0 } else { az }
}

/// `angleFormat(unitId)`: the starred angle unit reads as dms, deg, gon or rad; anything else reads as dms.
pub fn angle_format(unit_id: &str) -> &'static str {
    match unit_id {
        "deg" => "deg",
        "gon" => "gon",
        "rad" => "rad",
        _ => "dms",
    }
}

/// `dmsAz(az)`: degrees, minutes and seconds of an azimuth rounded to the second, so 359°59'59.7" reads 0°00'00".
fn dms_az(az: f64) -> String {
    let s = round(az * 3600.0) % 1296000.0;
    dms(s / 3600.0)
}

/// `directionText(dir, { mode, fmt, dec })`: "N 45°30'15\" E" | "Az 135°00'00\"" | the decimal / gon / rad forms.
pub fn direction_text(dir: f64, mode: &str, fmt: &str, dec: usize) -> String {
    if !dir.is_finite() {
        return String::new();
    }
    let az = azimuth_of(dir);
    let d = dec.min(6);
    if mode == "azimuth" {
        let w = t("sy.az", &[]);
        return match fmt {
            "deg" => format!("{} {}°", w, fixed(az, d)),
            "gon" => format!("{} {} gon", w, fixed((az * 400.0) / 360.0, d)),
            "rad" => format!("{} {} rad", w, fixed(az * DEG, d.max(4))),
            _ => format!("{} {}", w, dms_az(az)),
        };
    }
    if fmt == "dms" {
        return bearing(dir);
    }
    let (q, ang) = if az <= 90.0 {
        (("N", "E"), az)
    } else if az <= 180.0 {
        (("S", "E"), 180.0 - az)
    } else if az <= 270.0 {
        (("S", "W"), az - 180.0)
    } else {
        (("N", "W"), 360.0 - az)
    };
    match fmt {
        "gon" => format!("{} {} gon {}", q.0, fixed((ang * 400.0) / 360.0, d), q.1),
        "rad" => format!("{} {} rad {}", q.0, fixed(ang * DEG, d.max(4)), q.1),
        _ => format!("{} {}° {}", q.0, fixed(ang, d), q.1),
    }
}

/// `lineLabelText(a, b, { mode, dist, fmt, dec, units })`: "N 45°30'15\" E  125.50'" (distance only when asked).
pub fn line_label_text(a: &crate::geo::P2, b: &crate::geo::P2, mode: &str, dist: bool, fmt: &str, dec: usize, units: &str) -> String {
    if !fin_pt(a) || !fin_pt(b) {
        return String::new();
    }
    let dir = (b.y - a.y).jatan2(b.x - a.x);
    let h = hypot(b.x - a.x, b.y - a.y);
    let txt = direction_text(dir, mode, fmt, if fmt == "dms" { 0 } else { dec });
    if dist { format!("{}  {}{}", txt, fixed(h, dec), if units == "m" { " m" } else { "'" }) } else { txt }
}

/// `linePlacement(a, b, off)`: the middle of the label line moved `off` to its left, turned to read left to right (or
/// from below). Returns `(x, y, rot)`.
pub fn line_placement(a: &crate::geo::P2, b: &crate::geo::P2, off: f64) -> (f64, f64, f64) {
    let dir = (b.y - a.y).jatan2(b.x - a.x);
    let mut rot = dir;
    let c = rot.jcos();
    if c < -1e-9 || (c.abs() <= 1e-9 && rot.jsin() < 0.0) {
        rot += PI;
    }
    let n = rot + PI / 2.0; // above the text, never below
    ((a.x + b.x) / 2.0 + n.jcos() * off, (a.y + b.y) / 2.0 + n.jsin() * off, rot)
}

/// `cleanFields(v, kind)`: the ticked fields that exist, in the person's order, duplicates dropped; None when v is
/// not an array.
pub fn clean_fields(v: Option<&Value>, kind: &str) -> Option<Vec<String>> {
    let ok: &[&str] = if kind == "curve" { &CURVE_FIELDS } else { &LINE_FIELDS };
    let a = v?.as_array()?;
    let mut out: Vec<String> = Vec::new();
    for f in a {
        if let Some(s) = f.as_str() {
            if ok.contains(&s) && !out.iter().any(|x| x == s) {
                out.push(s.to_string());
            }
        }
    }
    Some(out)
}

/// `angleText(deg, fmt, dec)`: 79°58'32", 79.976°, 88.862 gon, 1.3958 rad.
pub fn angle_text(deg: f64, fmt: &str, dec: usize) -> String {
    if !deg.is_finite() {
        return String::new();
    }
    let d = dec.min(6);
    match fmt {
        "deg" => format!("{}°", fixed(deg, d)),
        "gon" => format!("{} gon", fixed((deg * 400.0) / 360.0, d)),
        "rad" => format!("{} rad", fixed(deg * DEG, d.max(4))),
        _ => dms(deg),
    }
}

/// `curveFacts({ a, b, c, r, turn, delta })`: R, L = R·Δ, T = R·tan(Δ/2), chord = 2R·sin(Δ/2),
/// E = R(sec(Δ/2) − 1), M = R(1 − cos(Δ/2)), the chord's direction and its middle. T and E are None from 180° up.
#[derive(Clone, Copy, Debug)]
pub struct CurveFacts {
    pub r: f64,
    pub delta: f64,
    pub delta_deg: f64,
    pub l: f64,
    pub turn: i32,
    pub t: Option<f64>,
    pub e: Option<f64>,
    pub m: f64,
    pub chord: f64,
    pub chord_dir: f64,
    pub am: f64,
    pub mid: crate::geo::P2,
    pub a: crate::geo::P2,
    pub b: crate::geo::P2,
    pub c: crate::geo::P2,
}

/// `curveFacts`: None when a point, the radius or the central angle is not usable.
pub fn curve_facts(a: crate::geo::P2, b: crate::geo::P2, c: crate::geo::P2, r: f64, turn: i32, delta: f64) -> Option<CurveFacts> {
    if !fin_pt(&a) || !fin_pt(&b) || !fin_pt(&c) || !r.is_finite() || !(r > 0.0) || !delta.is_finite() || !(delta > 0.0) {
        return None;
    }
    let half = delta / 2.0;
    let a0 = (a.y - c.y).jatan2(a.x - c.x);
    let am = a0 + if turn >= 0 { 1.0 } else { -1.0 } * half;
    let under_half = delta < PI - 1e-9;
    Some(CurveFacts {
        r,
        delta,
        delta_deg: delta / DEG,
        l: r * delta,
        turn: if turn >= 0 { 1 } else { -1 },
        t: if under_half { Some(r * half.jtan()) } else { None },
        e: if under_half { Some(r * (1.0 / half.jcos() - 1.0)) } else { None },
        m: r * (1.0 - half.jcos()),
        chord: 2.0 * r * half.jsin(),
        chord_dir: (b.y - a.y).jatan2(b.x - a.x),
        am,
        mid: crate::geo::P2 { x: c.x + r * am.jcos(), y: c.y + r * am.jsin() },
        a,
        b,
        c,
    })
}

/// `curveLines(f, { fields, mode, fmt, dec, units })`: the text lines of a curve label, one per field in the order
/// given (a field with no value, e.g. the tangent of a half circle, is left out).
pub fn curve_lines(f: &CurveFacts, fields: &[String], mode: &str, fmt: &str, dec: usize, units: &str) -> Vec<String> {
    let len = |v: f64| format!("{}{}", fixed(v, dec), if units == "m" { " m" } else { "'" });
    let mut out: Vec<String> = Vec::new();
    for k in fields {
        let s: Option<String> = match k.as_str() {
            "radius" => Some(t("mt.cf.t.radius", &[]) + &len(f.r)),
            "length" => Some(t("mt.cf.t.length", &[]) + &len(f.l)),
            "delta" => Some(t("mt.cf.t.delta", &[]) + &angle_text(f.delta_deg, fmt, dec)),
            "tangent" => f.t.map(|v| t("mt.cf.t.tangent", &[]) + &len(v)),
            "chordDir" => Some(t("mt.cf.t.chordDir", &[]) + &direction_text(f.chord_dir, mode, fmt, if fmt == "dms" { 0 } else { dec })),
            "chord" => Some(t("mt.cf.t.chord", &[]) + &len(f.chord)),
            "direction" => Some(t(if f.turn > 0 { "mt.cf.t.left" } else { "mt.cf.t.right" }, &[])),
            "external" => f.e.map(|v| t("mt.cf.t.external", &[]) + &len(v)),
            "mid" => Some(t("mt.cf.t.mid", &[]) + &len(f.m)),
            _ => None,
        };
        if let Some(s) = s {
            out.push(s);
        }
    }
    out
}

/// `lineLines(a, b, { fields, mode, fmt, dec, units })`: the text lines of a straight label from its fields.
pub fn line_lines(
    a: &crate::geo::P2,
    b: &crate::geo::P2,
    fields: &[String],
    mode: &str,
    fmt: &str,
    dec: usize,
    units: &str,
) -> Vec<String> {
    if !fin_pt(a) || !fin_pt(b) {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    for k in fields {
        match k.as_str() {
            "dir" => out.push(direction_text((b.y - a.y).jatan2(b.x - a.x), mode, fmt, if fmt == "dms" { 0 } else { dec })),
            "dist" => out.push(format!("{}{}", fixed(hypot(b.x - a.x, b.y - a.y), dec), if units == "m" { " m" } else { "'" })),
            _ => {}
        }
    }
    out
}

/// `stackPlacement(mid, dirAlong, out, n, { base, step, flip })`: where a stacked text block sits. `rot` = the
/// direction the text reads along (made upright), `out` = the direction away from the line or curve (flip turns it
/// round). Returns the rotation and one point per line, first line on top.
pub fn stack_placement(
    mid: crate::geo::P2,
    dir_along: f64,
    out: f64,
    n: usize,
    base: f64,
    step: f64,
    flip: bool,
) -> (f64, Vec<crate::geo::P2>) {
    let mut rot = dir_along;
    let c = rot.jcos();
    if c < -1e-9 || (c.abs() <= 1e-9 && rot.jsin() < 0.0) {
        rot += PI;
    }
    let o = if flip { out + PI } else { out };
    let ox = o.jcos();
    let oy = o.jsin();
    let ux = -rot.jsin();
    let uy = rot.jcos();
    let above = ox * ux + oy * uy >= 0.0;
    let px = mid.x + ox * base;
    let py = mid.y + oy * base;
    let mut pos: Vec<crate::geo::P2> = Vec::new();
    let nf = n as f64;
    for i in 0..n {
        let k = if above { nf - 1.0 - i as f64 } else { -(i as f64) };
        pos.push(crate::geo::P2 { x: px + ux * step * k, y: py + uy * step * k });
    }
    (rot, pos)
}
