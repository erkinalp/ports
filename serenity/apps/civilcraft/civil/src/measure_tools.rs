//! measure-tools.js — the arithmetic of the plan's measure and label tools (0.12 SU.2032): a two-point 3D measure,
//! station / offset / elevation along any line, and the plan labels kept in the project file. No DOM: the page's
//! measure-tools-ui.js is the window and the clicks. Lengths in the project's unit (ft or m).
//!
//!   twoPoint(a, b) → { h, dx, dy, dz | null, slope | null (straight-line), grade | null (%), ratio | null (H:1,
//!                      horizontal per 1 vertical; Infinity when flat), dir (radians from east, counter-clockwise), a, b }
//!   twoPointText(m, { units, dec }) → plain text lines (the Copy button)
//!   linearElements(state, alOf) → [{ kind, ref, name, pts, closed, al? }]   every line a station can be measured along:
//!                      alignments (their own stations), feature lines, breaklines, pads, parcels, masses, saved
//!                      section lines (station 0 at the first vertex)
//!   nearestElement(elements, p, tol) → { el, d } | null
//!   stationOffset(el, x, y) → { sta, off (right = +), x, y (the foot), outside, dist } | null
//!   cleanLabels(list, id) → labels (untrusted: the project file)
//!   labelLines(label, env) → [text, …]          env = { units, resolve(ref), zAt(x, y), segment, curve, angleFmt }
//!   labelItems(labels, env, mmPerUnit) → plan scene items on layer C-ANNO-LABL (screen, PDF, DXF and DWG draw them)
//!
//! label = { id 'lb<n>', kind 'soe' | 'point' | 'slope' | 'bearing' | 'curve', x, y, z? (an elevation it snapped to),
//!           show: { n, e, z }, dec (0-4), mm (paper height), soe: ref { kind, id | i, name }, sta, off (as placed: kept
//!           when the line is gone); slope: x2, y2, z2? }
//!   bearing: the direction of ONE straight piece of a line, ref + seg (the piece's number: the vertex it starts at; an
//!           alignment's own straight elements count from 0), x y x2 y2 = the piece as placed (kept when the line is
//!           gone), mode 'bearing' | 'azimuth', dist (true = with the length). `segment_of` finds the piece now, so a
//!           moved or edited line moves its label.
//!   curve: the same for ONE circular piece (a drawn arc, a parcel / pad / mass / feature-line curve, an alignment
//!           curve; a spiral is left out), ref + seg, cx cy r turn (+1 left, -1 right) and the ends as placed,
//!           `curve_of` finds it now. `fields` (bearing and curve labels): the ticked fields in the person's order, one
//!           to a line; `flip` puts the text on the other side of the line or curve.
//! The station, offset and elevation of a label are worked out again whenever the plan is drawn, so a label follows its
//! line and the surface; an elevation it snapped to (a survey point, a feature line) stays.
//!
//! The survey-tools.js helpers the label text and placement use (direction text, line label text / placement, curve
//! facts / lines, line lines, stacked placement, the label-field cleaner) are in [`crate::survey_tools`].

use crate::alignment::{Alignment, Element, StaOff, build_alignment, read_pi};
use crate::featureline::{arc_of, flatten_feature, read_feature};
use crate::geo::{P2, P3};
use crate::i18n::{F, t};
use crate::js::{JsMath, arr, fin, hypot, max, min, number_or0, round, string_of, truthy, usize_of};
use crate::survey_tools::{
    DEFAULT_CURVE_FIELDS, angle_text, clean_fields, curve_facts, curve_lines, direction_text, line_label_text, line_lines, line_placement,
    stack_placement,
};
use crate::units::{fixed, format_station};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::f64::consts::{PI, TAU};

/// The plan layer of the labels.
pub const LAYER: &str = "C-ANNO-LABL";
/// The label kinds (`KINDS`).
pub const KINDS: [&str; 5] = ["soe", "point", "slope", "bearing", "curve"];
/// The most labels kept from an untrusted project file.
pub const MAX_LABELS: usize = 5000;
/// The line kinds a label may reference (`REF_KINDS`).
pub const REF_KINDS: [&str; 7] = ["alignment", "feature", "breakline", "pad", "parcel", "mass", "sectionLine"];

/// `{x, y, z?}` as the measure tools read it: z present only when finite.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
    pub z: Option<f64>,
}
impl Pt {
    /// `fin(v.x) && fin(v.y) ? { x, y, z: fin(v.z) ? v.z : null } : null`.
    pub fn read(v: &Value) -> Option<Pt> {
        Some(Pt { x: fin(v.get("x"))?, y: fin(v.get("y"))?, z: fin(v.get("z")) })
    }
    pub fn xy(&self) -> P2 {
        P2 { x: self.x, y: self.y }
    }
    /// `{ x, y, z }` with z null when absent (twoPoint's endpoints).
    fn j_full(&self) -> Value {
        json!({ "x": self.x, "y": self.y, "z": self.z })
    }
    /// `{ x, y }` plus z only when finite (ptsOf).
    fn j_pts(&self) -> Value {
        match self.z {
            Some(z) => json!({ "x": self.x, "y": self.y, "z": z }),
            None => json!({ "x": self.x, "y": self.y }),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Two-point 3D measure

/// `twoPoint(a, b)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwoPoint {
    pub a: Pt,
    pub b: Pt,
    pub h: f64,
    pub dx: f64,
    pub dy: f64,
    pub dz: Option<f64>,
    pub slope: Option<f64>,
    pub grade: Option<f64>,
    /// horizontal per 1 vertical; `Some(f64::INFINITY)` when flat
    pub ratio: Option<f64>,
    pub dir: f64,
}
impl crate::js::J for TwoPoint {
    fn j(&self) -> Value {
        crate::jo! {
            "a" => self.a.j_full(),
            "b" => self.b.j_full(),
            "h" => self.h,
            "dx" => self.dx,
            "dy" => self.dy,
            "dz" => self.dz,
            "slope" => self.slope,
            "grade" => self.grade,
            "ratio" => self.ratio,
            "dir" => self.dir
        }
    }
}

/// `twoPoint(a, b)`: the horizontal distance, the differences, the slope distance / grade / ratio (when both ends carry
/// a finite elevation) and the direction (radians from east, counter-clockwise). None when either end is unusable.
pub fn two_point(a: Option<&Pt>, b: Option<&Pt>) -> Option<TwoPoint> {
    let (a, b) = (a?, b?);
    if !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
        return None;
    }
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let h = hypot(dx, dy);
    let (az, bz) = (a.z.filter(|v| v.is_finite()), b.z.filter(|v| v.is_finite()));
    let dz = match (az, bz) {
        (Some(az), Some(bz)) => Some(bz - az),
        _ => None,
    };
    Some(TwoPoint {
        a: Pt { x: a.x, y: a.y, z: az },
        b: Pt { x: b.x, y: b.y, z: bz },
        h,
        dx,
        dy,
        dz,
        slope: dz.map(|dz| hypot(h, dz)),
        grade: dz.and_then(|dz| if h < 1e-12 { None } else { Some(dz / h * 100.0) }),
        ratio: dz.and_then(|dz| {
            if h < 1e-12 {
                None
            } else if dz.abs() < 1e-12 {
                Some(f64::INFINITY)
            } else {
                Some(h / dz.abs())
            }
        }),
        dir: dy.jatan2(dx),
    })
}

/// `ratioText(r, dec)`: "40.00:1", or the word for flat.
pub fn ratio_text(r: Option<f64>, dec: usize) -> String {
    match r {
        None => String::new(),
        Some(v) if v == f64::INFINITY => t("mt.flat", &[]),
        Some(v) => format!("{}:1", fixed(v, dec)),
    }
}

/// `gradeText(g, dec)`: "+2.00%" (a sign only when positive).
pub fn grade_text(g: Option<f64>, dec: usize) -> String {
    match g {
        None => String::new(),
        Some(v) => format!("{}{}%", if v > 0.0 { "+" } else { "" }, fixed(v, dec)),
    }
}

/// `twoPointText(m, { units, dec })`: the two-point result as text a person pastes into a text editor, one value per
/// line, a tab between the name and the value.
pub fn two_point_text(m: Option<&TwoPoint>, units: &str, dec: usize) -> String {
    let Some(m) = m else {
        return String::new();
    };
    let u = if units == "m" { "m" } else { "ft" };
    let none = t("mt.none", &[]);
    let z = |v: Option<f64>| match v {
        None => none.clone(),
        Some(v) => fixed(v, dec),
    };
    let rows: [(String, String); 8] = [
        (t("mt.r.h", &[]), format!("{} {}", fixed(m.h, dec), u)),
        (
            t("mt.r.slope", &[]),
            match m.slope {
                None => none.clone(),
                Some(v) => format!("{} {}", fixed(v, dec), u),
            },
        ),
        (
            t("mt.r.ratio", &[]),
            match m.ratio {
                None => none.clone(),
                Some(v) => ratio_text(Some(v), dec),
            },
        ),
        (
            t("mt.r.grade", &[]),
            match m.grade {
                None => none.clone(),
                Some(v) => grade_text(Some(v), dec),
            },
        ),
        (
            t("mt.r.dz", &[]),
            match m.dz {
                None => none.clone(),
                Some(v) => format!("{} {}", fixed(v, dec), u),
            },
        ),
        (t("mt.r.bearing", &[]), crate::units::bearing(m.dir)),
        (
            t("mt.r.start", &[]),
            t("mt.r.nez", &[("n", F::from(fixed(m.a.y, dec))), ("e", F::from(fixed(m.a.x, dec))), ("z", F::from(z(m.a.z)))]),
        ),
        (
            t("mt.r.end", &[]),
            t("mt.r.nez", &[("n", F::from(fixed(m.b.y, dec))), ("e", F::from(fixed(m.b.x, dec))), ("z", F::from(z(m.b.z)))]),
        ),
    ];
    let mut lines: Vec<String> = vec![t("mt.copy.head", &[("u", F::from(u))])];
    for (k, v) in rows {
        lines.push(format!("{k}\t{v}"));
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------------------------------------------
// Lines to measure along

/// A reference to a line: an id for most kinds, the place and name for a breakline (`{ kind, id }` / `{ kind, i, name }`).
#[derive(Clone, Debug, PartialEq)]
pub struct RefKey {
    pub kind: &'static str,
    /// the id value (id-kind refs)
    pub id: Value,
    /// the breakline's place (breakline refs)
    pub i: usize,
    /// the breakline's name (breakline refs)
    pub name: String,
}
impl RefKey {
    pub fn id(kind: &'static str, id: Value) -> RefKey {
        RefKey { kind, id, i: 0, name: String::new() }
    }
    pub fn breakline(i: usize, name: impl Into<String>) -> RefKey {
        RefKey { kind: "breakline", id: Value::Null, i, name: name.into() }
    }
    /// `ref` as the JS object `{ kind, id }` or `{ kind, i, name }`.
    pub fn j(&self) -> Value {
        if self.kind == "breakline" {
            json!({ "kind": self.kind, "i": self.i, "name": self.name })
        } else {
            json!({ "kind": self.kind, "id": self.id })
        }
    }
    /// A ref read from JSON (untrusted or a caller's): the valid kinds only; a breakline's i is a whole number in
    /// 0..1e6.
    pub fn read(v: &Value) -> Option<RefKey> {
        let o = v.as_object()?;
        let kind = kind_of(o.get("kind")?.as_str()?)?;
        if kind == "breakline" {
            let i = usize_of(max(0.0, num(o.get("i"), 0.0, 1e6, 0.0).floor()))?;
            Some(RefKey::breakline(i, o.get("name").map(|v| string_of(Some(v))).unwrap_or_default()))
        } else {
            Some(RefKey::id(kind, o.get("id").cloned().unwrap_or(Value::Null)))
        }
    }
}

fn kind_of(s: &str) -> Option<&'static str> {
    REF_KINDS.iter().find(|k| **k == s).copied()
}

fn label_kind_of(s: &str) -> Option<&'static str> {
    KINDS.iter().find(|k| **k == s).copied()
}

fn id_of(v: &Value) -> Value {
    v.get("id").cloned().unwrap_or(Value::Null)
}

/// `String(v || '')`.
fn name_of(v: Option<&Value>) -> String {
    if truthy(v) { string_of(v) } else { String::new() }
}

fn coord_val(v: f64) -> bool {
    v.is_finite() && v.abs() < 1e10
}

fn coord(v: Option<&Value>) -> Option<f64> {
    let x = fin(v)?;
    if x.abs() < 1e10 { Some(x) } else { None }
}

fn num(v: Option<&Value>, lo: f64, hi: f64, d: f64) -> f64 {
    match fin(v) {
        Some(x) if x >= lo && x <= hi => x,
        _ => d,
    }
}

/// `cleanName(v)`: controls to spaces, trimmed, at most 80 UTF-16 units.
fn clean_name(v: Option<&Value>) -> String {
    let raw = crate::js::string_or_empty(v);
    let s = crate::js::strip_controls(&raw, " ");
    crate::js::slice16(crate::js::trim(&s), 80)
}

/// A line a station can be measured along: its kind, its ref, its name, its plan points and whether it is closed. An
/// alignment carries its solved [`Alignment`] (`al`), which gives its own stations and offsets.
#[derive(Clone, Debug)]
pub struct LinearElement {
    pub kind: &'static str,
    pub r#ref: RefKey,
    pub name: String,
    pub pts: Vec<Pt>,
    pub closed: bool,
    pub al: Option<Alignment>,
}

/// `ptsOf(P)`: the points with finite x and y, z kept only when finite.
fn pts_of(v: Option<&Value>) -> Vec<Pt> {
    arr(v).iter().filter_map(|p| Some(Pt { x: fin(p.get("x"))?, y: fin(p.get("y"))?, z: fin(p.get("z")) })).collect()
}

fn add_el(out: &mut Vec<LinearElement>, kind: &'static str, r: RefKey, name: String, pts: Vec<Pt>, closed: bool, al: Option<Alignment>) {
    if al.is_some() || pts.len() >= 2 {
        out.push(LinearElement { kind, r#ref: r, name, pts, closed, al });
    }
}

/// `linearElements(state, alOf)`: every line a station can be measured along, in the order the UI lists them
/// (alignments, features, breaklines, pads, parcels, masses, section lines).
pub fn linear_elements(state: &Value, al_of: Option<&dyn Fn(&Value) -> Option<Alignment>>) -> Vec<LinearElement> {
    let mut out: Vec<LinearElement> = Vec::new();
    for a in arr(state.get("alignments")) {
        if !a.is_object() {
            continue;
        }
        let al = al_of.and_then(|f| f(a));
        if let Some(al) = al {
            if al.ok() {
                add_el(&mut out, "alignment", RefKey::id("alignment", id_of(a)), name_of(a.get("name")), Vec::new(), false, Some(al));
            }
        }
    }
    for f in arr(state.get("features")) {
        if !f.is_object() {
            continue;
        }
        let feat = read_feature(f);
        let flat = flatten_feature(&feat);
        let pts: Vec<Pt> = flat
            .iter()
            .filter(|p| p.x.is_finite() && p.y.is_finite())
            .map(|p| Pt { x: p.x, y: p.y, z: if p.z.is_finite() { Some(p.z) } else { None } })
            .collect();
        add_el(&mut out, "feature", RefKey::id("feature", id_of(f)), name_of(f.get("name")), pts, false, None);
    }
    for (i, b) in arr(state.get("surface").and_then(|s| s.get("breaklines"))).iter().enumerate() {
        if !b.is_object() {
            continue;
        }
        let name = name_of(b.get("name"));
        add_el(&mut out, "breakline", RefKey::breakline(i, name.clone()), name, pts_of(b.get("pts")), false, None);
    }
    for d in arr(state.get("pads")) {
        if !d.is_object() {
            continue;
        }
        add_el(&mut out, "pad", RefKey::id("pad", id_of(d)), name_of(d.get("name")), pts_of(d.get("pts")), true, None);
    }
    for c in arr(state.get("parcels")) {
        if !c.is_object() {
            continue;
        }
        add_el(&mut out, "parcel", RefKey::id("parcel", id_of(c)), name_of(c.get("name")), pts_of(c.get("pts")), true, None);
    }
    for m in arr(state.get("masses")) {
        if !m.is_object() {
            continue;
        }
        add_el(&mut out, "mass", RefKey::id("mass", id_of(m)), name_of(m.get("name")), pts_of(m.get("pts")), true, None);
    }
    for s in arr(state.get("sectionLines")) {
        if !s.is_object() {
            continue;
        }
        add_el(&mut out, "sectionLine", RefKey::id("sectionLine", id_of(s)), name_of(s.get("name")), pts_of(s.get("line")), false, None);
    }
    out
}

/// `findElement(elements, ref)`: the element a ref names in this list (a breakline by its place and name), or None.
pub fn find_element<'a>(elements: &'a [LinearElement], r: Option<&RefKey>) -> Option<&'a LinearElement> {
    let r = r?;
    elements.iter().find(|e| {
        e.r#ref.kind == r.kind && if r.kind == "breakline" { e.r#ref.i == r.i && e.r#ref.name == r.name } else { e.r#ref.id == r.id }
    })
}

/// `polySO(pts, closed, x, y)`: station along the polyline (from its first vertex) and signed offset (right = +).
fn poly_so(pts: &[Pt], closed: bool, x: f64, y: f64) -> Option<StaOff> {
    let n = pts.len();
    if n < 2 {
        return None;
    }
    let segs = if closed { n } else { n - 1 };
    let mut best: Option<StaOff> = None;
    let mut run = 0.0f64;
    for i in 0..segs {
        let a = *pts.get(i)?;
        let b = *pts.get((i + 1) % n)?;
        let l = hypot(b.x - a.x, b.y - a.y);
        if l < 1e-12 {
            continue;
        }
        let ux = (b.x - a.x) / l;
        let uy = (b.y - a.y) / l;
        let raw = (x - a.x) * ux + (y - a.y) * uy;
        let s = max(0.0, min(l, raw));
        let px = a.x + ux * s;
        let py = a.y + uy * s;
        let d = hypot(x - px, y - py);
        if best.as_ref().is_none_or(|b| d < b.dist - 1e-12) {
            let outside = !closed && ((i == 0 && raw < -1e-9) || (i + 1 == segs && raw > l + 1e-9));
            best = Some(StaOff { sta: run + s, off: (x - px) * uy - (y - py) * ux, x: px, y: py, outside, dist: d });
        }
        run += l;
    }
    best
}

/// `stationOffset(el, x, y)`: station, offset (right = +), the foot and whether the point is beyond an open line's end.
pub fn station_offset(el: &LinearElement, x: f64, y: f64) -> Option<StaOff> {
    if !(x.is_finite() && y.is_finite()) {
        return None;
    }
    if let Some(al) = &el.al {
        return al.station_offset(x, y);
    }
    if el.pts.len() >= 2 { poly_so(&el.pts, el.closed, x, y) } else { None }
}

/// `nearestElement(elements, p, tol)`: the line nearest the point within tol (strictly nearer wins).
pub fn nearest_element<'a>(elements: &'a [LinearElement], p: &Pt, tol: f64) -> Option<(&'a LinearElement, f64)> {
    let mut best: Option<(&LinearElement, f64)> = None;
    for el in elements {
        let Some(so) = station_offset(el, p.x, p.y) else { continue };
        if so.dist <= tol && best.as_ref().is_none_or(|(_, d)| so.dist < *d) {
            best = Some((el, so.dist));
        }
    }
    best
}

// ---------------------------------------------------------------------------------------------------------------
// Labels

/// The values a label shows (`show`); each is true unless the project file said `false`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Show {
    pub n: bool,
    pub e: bool,
    pub z: bool,
}

/// A cleaned label record (`cleanLabels` output).
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub id: String,
    pub kind: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: Option<f64>,
    pub show: Show,
    pub dec: usize,
    pub mm: f64,
    pub x2: Option<f64>,
    pub y2: Option<f64>,
    pub z2: Option<f64>,
    pub cx: Option<f64>,
    pub cy: Option<f64>,
    pub r: Option<f64>,
    pub turn: i32,
    pub mode: &'static str,
    pub fields: Option<Vec<String>>,
    pub flip: bool,
    pub dist: bool,
    pub r#ref: Option<RefKey>,
    pub seg: Option<usize>,
    pub sta: Option<f64>,
    pub off: Option<f64>,
}
impl crate::js::J for Label {
    fn j(&self) -> Value {
        let mut o = crate::js::Obj::new().set("id", self.id.clone()).set("kind", self.kind).set("x", self.x).set("y", self.y);
        if let Some(z) = self.z {
            o = o.set("z", z);
        }
        o = o.set("show", json!({ "n": self.show.n, "e": self.show.e, "z": self.show.z })).set("dec", self.dec).set("mm", self.mm);
        match self.kind {
            "slope" => {
                if let (Some(x2), Some(y2)) = (self.x2, self.y2) {
                    o = o.set("x2", x2).set("y2", y2);
                }
                if let Some(z2) = self.z2 {
                    o = o.set("z2", z2);
                }
            }
            "curve" => {
                if let (Some(x2), Some(y2), Some(cx), Some(cy), Some(r)) = (self.x2, self.y2, self.cx, self.cy, self.r) {
                    o = o.set("x2", x2).set("y2", y2).set("cx", cx).set("cy", cy).set("r", r).set("turn", self.turn).set("mode", self.mode);
                    if let Some(fields) = &self.fields {
                        o = o.set("fields", Value::Array(fields.iter().map(|f| Value::String(f.clone())).collect()));
                    }
                    if self.flip {
                        o = o.set("flip", true);
                    }
                    if let Some(rk) = &self.r#ref {
                        o = o.set("ref", rk.j());
                    }
                    if let Some(seg) = self.seg {
                        o = o.set("seg", seg);
                    }
                }
            }
            "bearing" => {
                if let (Some(x2), Some(y2)) = (self.x2, self.y2) {
                    o = o.set("x2", x2).set("y2", y2).set("mode", self.mode).set("dist", self.dist);
                    if let Some(fields) = &self.fields {
                        if !fields.is_empty() {
                            o = o.set("fields", Value::Array(fields.iter().map(|f| Value::String(f.clone())).collect()));
                        }
                    }
                    if self.flip {
                        o = o.set("flip", true);
                    }
                    if let Some(rk) = &self.r#ref {
                        o = o.set("ref", rk.j());
                    }
                    if let Some(seg) = self.seg {
                        o = o.set("seg", seg);
                    }
                }
            }
            "soe" => {
                if let Some(rk) = &self.r#ref {
                    o = o.set("ref", rk.j());
                }
                if let Some(sta) = self.sta {
                    o = o.set("sta", sta);
                }
                if let Some(off) = self.off {
                    o = o.set("off", off);
                }
            }
            _ => {}
        }
        o.done()
    }
}

/// The default label id rule: `[a-z]+\d+` kept, anything else gets `<pre>0`.
pub fn default_label_id(v: Option<&Value>, pre: &str) -> String {
    let s = string_of(v);
    let b = s.as_bytes();
    let mut i = 0usize;
    while b.get(i).is_some_and(u8::is_ascii_lowercase) {
        i = i.saturating_add(1);
    }
    let letters = i;
    while b.get(i).is_some_and(u8::is_ascii_digit) {
        i = i.saturating_add(1);
    }
    if letters > 0 && i > letters && i == b.len() { s } else { format!("{pre}0") }
}

fn clean_ref(r: &Value) -> Option<RefKey> {
    let kind = kind_of(r.get("kind")?.as_str()?)?;
    if kind == "breakline" {
        let i = usize_of(max(0.0, num(r.get("i"), 0.0, 1e6, 0.0).floor())).unwrap_or(0);
        Some(RefKey::breakline(i, clean_name(r.get("name"))))
    } else {
        Some(RefKey::id(kind, Value::String(clean_name(r.get("id")))))
    }
}

/// `cleanLabels(raw, id)`: labels from an untrusted project file: valid kinds, finite coordinates under 1e10, the show
/// flags, decimals 0-4, paper height 1-6, the kind's geometry, the ref (cleaned) and its piece, duplicate ids dropped
/// (the first wins), at most 5000 read.
pub fn clean_labels(raw: Option<&Value>, id_cb: Option<&dyn Fn(Option<&Value>, &str) -> String>) -> Vec<Label> {
    let mut out: Vec<Label> = Vec::new();
    for l in arr(raw).iter().take(MAX_LABELS) {
        let Some(o) = l.as_object() else { continue };
        let Some(kind) = o.get("kind").and_then(Value::as_str).and_then(label_kind_of) else { continue };
        let (Some(x), Some(y)) = (coord(o.get("x")), coord(o.get("y"))) else { continue };
        let show_v = o.get("show").filter(|v| v.is_object() || v.is_array());
        let show_n = show_v.and_then(|v| v.get("n")) != Some(&Value::Bool(false));
        let show_e = show_v.and_then(|v| v.get("e")) != Some(&Value::Bool(false));
        let show_z = show_v.and_then(|v| v.get("z")) != Some(&Value::Bool(false));
        let id = match id_cb {
            Some(f) => f(o.get("id"), "lb"),
            None => default_label_id(o.get("id"), "lb"),
        };
        let dec = usize_of(round(num(o.get("dec"), 0.0, 4.0, 2.0))).unwrap_or(2);
        let mut c = Label {
            id,
            kind,
            x,
            y,
            z: coord(o.get("z")),
            show: Show { n: show_n, e: show_e, z: show_z },
            dec,
            mm: num(o.get("mm"), 1.0, 6.0, 2.0),
            x2: None,
            y2: None,
            z2: None,
            cx: None,
            cy: None,
            r: None,
            turn: 1,
            mode: "bearing",
            fields: None,
            flip: false,
            dist: true,
            r#ref: None,
            seg: None,
            sta: None,
            off: None,
        };
        match kind {
            "slope" => {
                let (Some(x2), Some(y2)) = (coord(o.get("x2")), coord(o.get("y2"))) else { continue };
                if hypot(x2 - x, y2 - y) < 1e-9 {
                    continue;
                }
                c.x2 = Some(x2);
                c.y2 = Some(y2);
                c.z2 = coord(o.get("z2"));
            }
            "curve" => {
                let (Some(x2), Some(y2), Some(cx), Some(cy)) =
                    (coord(o.get("x2")), coord(o.get("y2")), coord(o.get("cx")), coord(o.get("cy")))
                else {
                    continue;
                };
                let Some(r) = fin(o.get("r")) else { continue };
                if !(r > 0.0) || r > 1e9 {
                    continue;
                }
                c.x2 = Some(x2);
                c.y2 = Some(y2);
                c.cx = Some(cx);
                c.cy = Some(cy);
                c.r = Some(r);
                c.turn = if o.get("turn").and_then(Value::as_f64).is_some_and(|v| v < 0.0) { -1 } else { 1 };
                c.mode = if o.get("mode").and_then(Value::as_str) == Some("azimuth") { "azimuth" } else { "bearing" };
                c.fields = Some(
                    clean_fields(o.get("fields"), "curve")
                        .unwrap_or_else(|| DEFAULT_CURVE_FIELDS.iter().map(|s| (*s).to_string()).collect()),
                );
                if o.get("flip") == Some(&Value::Bool(true)) {
                    c.flip = true;
                }
                if let Some(rv) = o.get("ref").filter(|v| v.is_object()) {
                    if let Some(rk) = clean_ref(rv) {
                        c.r#ref = Some(rk);
                        c.seg = Some(usize_of(max(0.0, num(o.get("seg"), 0.0, 1e6, 0.0).floor())).unwrap_or(0));
                    }
                }
            }
            "bearing" => {
                if let Some(fl) = clean_fields(o.get("fields"), "line") {
                    if !fl.is_empty() {
                        c.fields = Some(fl);
                    }
                }
                if o.get("flip") == Some(&Value::Bool(true)) {
                    c.flip = true;
                }
                let (Some(x2), Some(y2)) = (coord(o.get("x2")), coord(o.get("y2"))) else { continue };
                if hypot(x2 - x, y2 - y) < 1e-9 {
                    continue;
                }
                c.x2 = Some(x2);
                c.y2 = Some(y2);
                c.mode = if o.get("mode").and_then(Value::as_str) == Some("azimuth") { "azimuth" } else { "bearing" };
                c.dist = o.get("dist") != Some(&Value::Bool(false));
                if let Some(rv) = o.get("ref").filter(|v| v.is_object()) {
                    if let Some(rk) = clean_ref(rv) {
                        c.r#ref = Some(rk);
                        c.seg = Some(usize_of(max(0.0, num(o.get("seg"), 0.0, 1e6, 0.0).floor())).unwrap_or(0));
                    }
                }
            }
            "soe" => {
                if let Some(rv) = o.get("ref").filter(|v| v.is_object()) {
                    if let Some(rk) = clean_ref(rv) {
                        c.r#ref = Some(rk);
                    }
                }
                if let Some(sta) = fin(o.get("sta")) {
                    c.sta = Some(sta);
                }
                if let Some(off) = fin(o.get("off")) {
                    c.off = Some(off);
                }
            }
            _ => {}
        }
        out.push(c);
    }
    let mut seen: HashSet<String> = HashSet::new();
    out.into_iter().filter(|l| seen.insert(l.id.clone())).collect()
}

// ---------------------------------------------------------------------------------------------------------------
// The straight and circular pieces of a line (bearing / curve labels)

/// A straight piece `{ a, b }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub a: P2,
    pub b: P2,
}
impl crate::js::J for Segment {
    fn j(&self) -> Value {
        crate::jo! { "a" => self.a, "b" => self.b }
    }
}

/// A raw line point: x / y only when finite, the bulge for an arc and whether the raw `b` is truthy.
#[derive(Clone, Copy, Debug)]
struct RawPt {
    x: Option<f64>,
    y: Option<f64>,
    bulge: Option<f64>,
    b_truthy: bool,
}

/// `rawPts(state, ref)` over the raw point lists: feature, pad, parcel, mass, section line or breakline.
fn raw_line(state: &Value, r: &RefKey) -> Option<(Vec<RawPt>, bool)> {
    let by_id = |list: &[Value], id: &Value| list.iter().find(|o| o.is_object() && o.get("id") == Some(id)).cloned();
    let raw_pts = |v: Option<&Value>| -> Vec<RawPt> {
        arr(v)
            .iter()
            .map(|p| RawPt {
                x: fin(p.get("x")),
                y: fin(p.get("y")),
                bulge: p.get("b").and_then(Value::as_f64),
                b_truthy: truthy(p.get("b")),
            })
            .collect()
    };
    match r.kind {
        "feature" => {
            let f = by_id(arr(state.get("features")), &r.id)?;
            Some((raw_pts(f.get("pts")), truthy(f.get("closed"))))
        }
        "pad" => {
            let f = by_id(arr(state.get("pads")), &r.id)?;
            Some((raw_pts(f.get("pts")), true))
        }
        "parcel" => {
            let f = by_id(arr(state.get("parcels")), &r.id)?;
            Some((raw_pts(f.get("pts")), true))
        }
        "mass" => {
            let f = by_id(arr(state.get("masses")), &r.id)?;
            Some((raw_pts(f.get("pts")), true))
        }
        "sectionLine" => {
            let s = by_id(arr(state.get("sectionLines")), &r.id)?;
            Some((raw_pts(s.get("line")), false))
        }
        "breakline" => {
            let b = arr(state.get("surface").and_then(|s| s.get("breaklines"))).get(r.i)?;
            if name_of(b.get("name")) != r.name {
                return None;
            }
            Some((raw_pts(b.get("pts")), false))
        }
        _ => None,
    }
}

fn find_alignment<'a>(state: &'a Value, r: &RefKey) -> Option<&'a Value> {
    arr(state.get("alignments")).iter().find(|o| o.is_object() && o.get("id") == Some(&r.id))
}

fn alignment_of_elem(a: &Value, al_of: Option<&dyn Fn(&Value) -> Option<Alignment>>) -> Option<Alignment> {
    al_of.and_then(|f| f(a))
}

/// `P().alignment(a)` / `alOf(a)`: build the alignment from its PIs and start station.
pub fn alignment_of(a: &Value) -> Option<Alignment> {
    if !a.is_object() {
        return None;
    }
    let start = number_or0(a.get("start"));
    let pis = arr(a.get("pis")).iter().map(read_pi).collect::<Vec<_>>();
    Some(build_alignment(&pis, start))
}

/// `segmentOf(state, ref, seg, alOf)`: the straight piece `seg` of a line as `{ a, b }` now, or None (the line or
/// piece is gone, or the piece is a curve).
pub fn segment_of(state: &Value, r: Option<&RefKey>, seg: i64, al_of: Option<&dyn Fn(&Value) -> Option<Alignment>>) -> Option<Segment> {
    let r = r?;
    if seg < 0 {
        return None;
    }
    let seg = usize::try_from(seg).ok()?;
    if r.kind == "alignment" {
        let a = find_alignment(state, r)?;
        let al = alignment_of_elem(a, al_of)?;
        if !al.ok() {
            return None;
        }
        let lines: Vec<&Element> = al.elements.iter().filter(|e| matches!(e, Element::Line { .. })).collect();
        let e = lines.get(seg)?;
        if let Element::Line { p0, p1, .. } = e {
            if coord_val(p0.x) && coord_val(p1.x) {
                return Some(Segment { a: *p0, b: *p1 });
            }
        }
        return None;
    }
    let (raw, closed) = raw_line(state, r)?;
    let n = raw.len();
    if n == 0 {
        return None;
    }
    let m = if closed { n } else { n - 1 };
    if seg >= m {
        return None;
    }
    let p = raw.get(seg)?;
    let q = raw.get((seg + 1) % n)?;
    let (Some(px), Some(py), Some(qx), Some(qy)) = (p.x, p.y, q.x, q.y) else { return None };
    if !(coord_val(px) && coord_val(py) && coord_val(qx) && coord_val(qy)) || p.b_truthy {
        return None;
    }
    if hypot(qx - px, qy - py) < 1e-9 {
        return None;
    }
    Some(Segment { a: P2 { x: px, y: py }, b: P2 { x: qx, y: qy } })
}

/// A straight piece of a line, for picking: its ref, its kind and name, its piece number and its ends.
#[derive(Clone, Debug)]
pub struct Piece {
    pub r#ref: RefKey,
    pub kind: &'static str,
    pub name: String,
    pub seg: usize,
    pub a: P2,
    pub b: P2,
}
impl crate::js::J for Piece {
    fn j(&self) -> Value {
        crate::jo! {
            "ref" => self.r#ref.j(),
            "kind" => self.kind,
            "name" => self.name.clone(),
            "seg" => self.seg,
            "a" => self.a,
            "b" => self.b
        }
    }
}

/// `straightPieces(state, alOf)`: every straight piece of every line, for picking.
pub fn straight_pieces(state: &Value, al_of: Option<&dyn Fn(&Value) -> Option<Alignment>>) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut add = |kind: &'static str, r: RefKey, name: String, count: usize| {
        for i in 0..count {
            if let Some(s) = segment_of(state, Some(&r), i as i64, al_of) {
                out.push(Piece { r#ref: r.clone(), kind, name: name.clone(), seg: i, a: s.a, b: s.b });
            }
        }
    };
    for a in arr(state.get("alignments")) {
        if !a.is_object() {
            continue;
        }
        let Some(al) = al_of.and_then(|f| f(a)) else { continue };
        if al.ok() {
            let count = al.elements.iter().filter(|e| matches!(e, Element::Line { .. })).count();
            add("alignment", RefKey::id("alignment", id_of(a)), name_of(a.get("name")), count);
        }
    }
    for f in arr(state.get("features")) {
        if !f.is_object() {
            continue;
        }
        add("feature", RefKey::id("feature", id_of(f)), name_of(f.get("name")), arr(f.get("pts")).len());
    }
    for (i, b) in arr(state.get("surface").and_then(|s| s.get("breaklines"))).iter().enumerate() {
        if !b.is_object() {
            continue;
        }
        let name = name_of(b.get("name"));
        add("breakline", RefKey::breakline(i, name.clone()), name, arr(b.get("pts")).len());
    }
    for d in arr(state.get("pads")) {
        if !d.is_object() {
            continue;
        }
        add("pad", RefKey::id("pad", id_of(d)), name_of(d.get("name")), arr(d.get("pts")).len());
    }
    for c in arr(state.get("parcels")) {
        if !c.is_object() {
            continue;
        }
        add("parcel", RefKey::id("parcel", id_of(c)), name_of(c.get("name")), arr(c.get("pts")).len());
    }
    for m in arr(state.get("masses")) {
        if !m.is_object() {
            continue;
        }
        add("mass", RefKey::id("mass", id_of(m)), name_of(m.get("name")), arr(m.get("pts")).len());
    }
    for s in arr(state.get("sectionLines")) {
        if !s.is_object() {
            continue;
        }
        add("sectionLine", RefKey::id("sectionLine", id_of(s)), name_of(s.get("name")), arr(s.get("line")).len());
    }
    out
}

/// `nearestPiece(pieces, p, tol)`: the piece the point is nearest to (within tol), or None.
pub fn nearest_piece<'a>(pieces: &'a [Piece], p: &P2, tol: f64) -> Option<(&'a Piece, f64)> {
    let mut best: Option<(&Piece, f64)> = None;
    for s in pieces {
        let dx = s.b.x - s.a.x;
        let dy = s.b.y - s.a.y;
        let l2 = dx * dx + dy * dy;
        let raw = ((p.x - s.a.x) * dx + (p.y - s.a.y) * dy) / l2;
        let u = max(0.0, min(1.0, raw));
        let d = hypot(p.x - s.a.x - dx * u, p.y - s.a.y - dy * u);
        if d <= tol && best.as_ref().is_none_or(|(_, bd)| d < *bd - 1e-12) {
            best = Some((s, d));
        }
    }
    best
}

/// A circular piece `{ a, b, c, r, turn, delta }`; `live` is true when it came from the line now (labelCurve).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub a: P2,
    pub b: P2,
    pub c: P2,
    pub r: f64,
    pub turn: i32,
    pub delta: f64,
    pub live: bool,
}
impl crate::js::J for Curve {
    fn j(&self) -> Value {
        crate::jo! {
            "a" => self.a,
            "b" => self.b,
            "c" => self.c,
            "r" => self.r,
            "turn" => self.turn,
            "delta" => self.delta
        }
    }
}

/// `curveOf(state, ref, seg, alOf)`: the circular piece `seg` of a line as `{ a, b, c, r, turn, delta }` now, or None.
/// Alignment: the seg-th ARC element (a spiral is not one).
pub fn curve_of(state: &Value, r: Option<&RefKey>, seg: i64, al_of: Option<&dyn Fn(&Value) -> Option<Alignment>>) -> Option<Curve> {
    let r = r?;
    if seg < 0 {
        return None;
    }
    let seg = usize::try_from(seg).ok()?;
    if r.kind == "alignment" {
        let a = find_alignment(state, r)?;
        let al = alignment_of_elem(a, al_of)?;
        if !al.ok() {
            return None;
        }
        let arcs: Vec<&Element> = al.elements.iter().filter(|e| matches!(e, Element::Arc(_))).collect();
        let e = arcs.get(seg)?;
        if let Element::Arc(arc) = e {
            if coord_val(arc.p0.x) && coord_val(arc.p1.x) && coord_val(arc.c.x) && arc.r > 0.0 && arc.delta > 0.0 {
                return Some(Curve {
                    a: arc.p0,
                    b: arc.p1,
                    c: arc.c,
                    r: arc.r,
                    turn: if arc.ccw { 1 } else { -1 },
                    delta: arc.delta,
                    live: false,
                });
            }
        }
        return None;
    }
    let (raw, closed) = raw_line(state, r)?;
    let n = raw.len();
    if n == 0 {
        return None;
    }
    let m = if closed { n } else { n - 1 };
    if seg >= m {
        return None;
    }
    let p = raw.get(seg)?;
    let q = raw.get((seg + 1) % n)?;
    let (Some(px), Some(py), Some(qx), Some(qy)) = (p.x, p.y, q.x, q.y) else { return None };
    if !(coord_val(px) && coord_val(py) && coord_val(qx) && coord_val(qy)) {
        return None;
    }
    let arc = arc_of(P3 { x: px, y: py, z: 0.0 }, P3 { x: qx, y: qy, z: 0.0 }, p.bulge.unwrap_or(0.0))?;
    Some(Curve {
        a: P2 { x: px, y: py },
        b: P2 { x: qx, y: qy },
        c: P2 { x: arc.cx, y: arc.cy },
        r: arc.r,
        turn: if arc.sweep >= 0.0 { 1 } else { -1 },
        delta: arc.sweep.abs(),
        live: false,
    })
}

/// A circular piece of a line, for picking.
#[derive(Clone, Debug)]
pub struct CurvePiece {
    pub r#ref: RefKey,
    pub kind: &'static str,
    pub name: String,
    pub seg: usize,
    pub a: P2,
    pub b: P2,
    pub c: P2,
    pub r: f64,
    pub turn: i32,
    pub delta: f64,
}
impl crate::js::J for CurvePiece {
    fn j(&self) -> Value {
        crate::jo! {
            "ref" => self.r#ref.j(),
            "kind" => self.kind,
            "name" => self.name.clone(),
            "seg" => self.seg,
            "a" => self.a,
            "b" => self.b,
            "c" => self.c,
            "r" => self.r,
            "turn" => self.turn,
            "delta" => self.delta
        }
    }
}

fn add_curve(
    out: &mut Vec<CurvePiece>,
    kind: &'static str,
    r: RefKey,
    name: String,
    state: &Value,
    count: usize,
    al_of: Option<&dyn Fn(&Value) -> Option<Alignment>>,
) {
    for i in 0..count {
        if let Some(c) = curve_of(state, Some(&r), i as i64, al_of) {
            out.push(CurvePiece {
                r#ref: r.clone(),
                kind,
                name: name.clone(),
                seg: i,
                a: c.a,
                b: c.b,
                c: c.c,
                r: c.r,
                turn: c.turn,
                delta: c.delta,
            });
        }
    }
}

/// `curvePieces(state, alOf)`: every circular piece of every line, for picking (alignments, features, pads, parcels,
/// masses; breaklines and section lines are not offered for curve labels).
pub fn curve_pieces(state: &Value, al_of: Option<&dyn Fn(&Value) -> Option<Alignment>>) -> Vec<CurvePiece> {
    let mut out: Vec<CurvePiece> = Vec::new();
    for a in arr(state.get("alignments")) {
        if !a.is_object() {
            continue;
        }
        let Some(al) = al_of.and_then(|f| f(a)) else { continue };
        if al.ok() {
            let count = al.elements.iter().filter(|e| matches!(e, Element::Arc(_))).count();
            add_curve(&mut out, "alignment", RefKey::id("alignment", id_of(a)), name_of(a.get("name")), state, count, al_of);
        }
    }
    for f in arr(state.get("features")) {
        if !f.is_object() {
            continue;
        }
        add_curve(&mut out, "feature", RefKey::id("feature", id_of(f)), name_of(f.get("name")), state, arr(f.get("pts")).len(), al_of);
    }
    for d in arr(state.get("pads")) {
        if !d.is_object() {
            continue;
        }
        add_curve(&mut out, "pad", RefKey::id("pad", id_of(d)), name_of(d.get("name")), state, arr(d.get("pts")).len(), al_of);
    }
    for c in arr(state.get("parcels")) {
        if !c.is_object() {
            continue;
        }
        add_curve(&mut out, "parcel", RefKey::id("parcel", id_of(c)), name_of(c.get("name")), state, arr(c.get("pts")).len(), al_of);
    }
    for m in arr(state.get("masses")) {
        if !m.is_object() {
            continue;
        }
        add_curve(&mut out, "mass", RefKey::id("mass", id_of(m)), name_of(m.get("name")), state, arr(m.get("pts")).len(), al_of);
    }
    out
}

fn wrap(a: f64) -> f64 {
    let mut a = a % TAU;
    if a < 0.0 {
        a += TAU;
    }
    a
}

/// `nearestCurve(pieces, p, tol)`: the curve nearest to a point (within tol): the distance to the arc itself, or to its
/// ends when the point lies past them.
pub fn nearest_curve<'a>(pieces: &'a [CurvePiece], p: &P2, tol: f64) -> Option<(&'a CurvePiece, f64)> {
    let mut best: Option<(&CurvePiece, f64)> = None;
    for s in pieces {
        let a0 = (s.a.y - s.c.y).jatan2(s.a.x - s.c.x);
        let ang = (p.y - s.c.y).jatan2(p.x - s.c.x);
        let rel = if s.turn > 0 { wrap(ang - a0) } else { wrap(a0 - ang) };
        let d = if rel <= s.delta {
            (hypot(p.x - s.c.x, p.y - s.c.y) - s.r).abs()
        } else {
            min(hypot(p.x - s.a.x, p.y - s.a.y), hypot(p.x - s.b.x, p.y - s.b.y))
        };
        if d <= tol && best.as_ref().is_none_or(|(_, bd)| d < *bd - 1e-12) {
            best = Some((s, d));
        }
    }
    best
}

fn wrap_pos(a: f64) -> f64 {
    let mut a = a % TAU;
    if a <= 1e-12 {
        a += TAU;
    }
    a
}

// ---------------------------------------------------------------------------------------------------------------
// Label text and plan items

/// The environment a label's text and position are worked out in: the project's units and angle format, the line
/// resolver, the surface elevation and the piece re-finders.
pub type ResolveFn<'a> = &'a dyn Fn(&RefKey) -> Option<LinearElement>;
pub type ZAtFn<'a> = &'a dyn Fn(f64, f64) -> Option<f64>;
pub type SegmentFn<'a> = &'a dyn Fn(&RefKey, i64) -> Option<Segment>;
pub type CurveFn<'a> = &'a dyn Fn(&RefKey, i64) -> Option<Curve>;

#[derive(Clone, Copy)]
pub struct Env<'a> {
    pub units: &'a str,
    pub angle_fmt: &'a str,
    pub resolve: Option<ResolveFn<'a>>,
    pub z_at: Option<ZAtFn<'a>>,
    pub segment: Option<SegmentFn<'a>>,
    pub curve: Option<CurveFn<'a>>,
}
impl Default for Env<'static> {
    fn default() -> Env<'static> {
        Env { units: "ft", angle_fmt: "dms", resolve: None, z_at: None, segment: None, curve: None }
    }
}

fn env_units(env: &Env) -> &'static str {
    if env.units == "m" { "m" } else { "ft" }
}

fn env_fmt<'a>(env: &Env<'a>) -> &'a str {
    if env.angle_fmt.is_empty() { "dms" } else { env.angle_fmt }
}

/// A bearing label's piece now (live) or as placed, with the `live` flag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelSegment {
    pub a: P2,
    pub b: P2,
    pub live: bool,
}

/// `labelCurve(l, env)`: a curve label's curve now (live), or as placed.
pub fn label_curve(l: &Label, env: &Env) -> Curve {
    if let (Some(r), Some(seg), Some(f)) = (l.r#ref.as_ref(), l.seg, env.curve) {
        if let Some(mut c) = f(r, seg as i64) {
            c.live = true;
            return c;
        }
    }
    let a = P2 { x: l.x, y: l.y };
    let b = P2 { x: l.x2.unwrap_or(f64::NAN), y: l.y2.unwrap_or(f64::NAN) };
    let c = P2 { x: l.cx.unwrap_or(f64::NAN), y: l.cy.unwrap_or(f64::NAN) };
    let turn = if l.turn < 0 { -1 } else { 1 };
    let a0 = (a.y - c.y).jatan2(a.x - c.x);
    let a1 = (b.y - c.y).jatan2(b.x - c.x);
    Curve { a, b, c, r: l.r.unwrap_or(0.0), turn, delta: wrap_pos(if turn > 0 { a1 - a0 } else { a0 - a1 }), live: false }
}

/// `labelSegment(l, env)`: a bearing label's piece now (the line's own when it can be found), else as placed.
pub fn label_segment(l: &Label, env: &Env) -> LabelSegment {
    if let (Some(r), Some(seg), Some(f)) = (l.r#ref.as_ref(), l.seg, env.segment) {
        if let Some(s) = f(r, seg as i64) {
            return LabelSegment { a: s.a, b: s.b, live: true };
        }
    }
    LabelSegment { a: P2 { x: l.x, y: l.y }, b: P2 { x: l.x2.unwrap_or(f64::NAN), y: l.y2.unwrap_or(f64::NAN) }, live: false }
}

/// `labelStation(l, env)`: a label's station and offset now (its line as it is), or as placed when the line is gone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LabelStation {
    pub sta: f64,
    pub off: f64,
    pub live: bool,
}
impl crate::js::J for LabelStation {
    fn j(&self) -> Value {
        crate::jo! { "sta" => self.sta, "off" => self.off, "live" => self.live }
    }
}

/// `labelStation(l, env)`.
pub fn label_station(l: &Label, env: &Env) -> Option<LabelStation> {
    let el = match (l.r#ref.as_ref(), env.resolve) {
        (Some(r), Some(f)) => f(r),
        _ => None,
    };
    if let Some(el) = el {
        if let Some(so) = station_offset(&el, l.x, l.y) {
            return Some(LabelStation { sta: so.sta, off: so.off, live: true });
        }
    }
    let sta = l.sta.filter(|v| v.is_finite())?;
    Some(LabelStation { sta, off: l.off.filter(|v| v.is_finite()).unwrap_or(0.0), live: false })
}

/// `zHere(l, env, x, y, own)`: the snapped elevation, or the surface's when it has none.
fn z_here(_l: &Label, env: &Env, x: f64, y: f64, own: Option<f64>) -> Option<f64> {
    if let Some(v) = own.filter(|v| v.is_finite()) {
        return Some(v);
    }
    if let Some(f) = env.z_at {
        if let Some(v) = f(x, y) {
            if v.is_finite() {
                return Some(v);
            }
        }
    }
    None
}

/// `labelLines(l, env)`: the text lines of a label (point / soe / slope / bearing / curve), one per line.
pub fn label_lines(l: &Label, env: &Env) -> Vec<String> {
    let u = env_units(env);
    let d = l.dec;
    let fmt = env_fmt(env);
    let mode = if l.mode == "azimuth" { "azimuth" } else { "bearing" };
    match l.kind {
        "curve" => {
            let g = label_curve(l, env);
            let Some(f) = curve_facts(g.a, g.b, g.c, g.r, g.turn, g.delta) else {
                return Vec::new();
            };
            let fields: Vec<String> = match &l.fields {
                Some(fields) => fields.clone(),
                None => DEFAULT_CURVE_FIELDS.iter().map(|s| (*s).to_string()).collect(),
            };
            curve_lines(&f, &fields, mode, fmt, d, u)
        }
        "bearing" => {
            let g = label_segment(l, env);
            if let Some(fields) = &l.fields {
                return line_lines(&g.a, &g.b, fields, mode, fmt, d, u);
            }
            vec![line_label_text(&g.a, &g.b, mode, l.dist, fmt, d, u)]
        }
        "point" => {
            let z = z_here(l, env, l.x, l.y, l.z);
            let mut out: Vec<String> = Vec::new();
            if l.show.n {
                out.push(t("mt.lb.n", &[("v", F::from(fixed(l.y, d)))]));
            }
            if l.show.e {
                out.push(t("mt.lb.e", &[("v", F::from(fixed(l.x, d)))]));
            }
            if l.show.z {
                out.push(match z {
                    Some(v) => t("mt.lb.z", &[("v", F::from(fixed(v, d)))]),
                    None => t("mt.lb.z.none", &[]),
                });
            }
            out
        }
        "soe" => {
            let Some(so) = label_station(l, env) else {
                return vec![t("mt.lb.noline", &[])];
            };
            let mut out: Vec<String> = vec![
                t("mt.lb.sta", &[("v", F::from(format_station(so.sta, u, Some(d))))]),
                t(if so.off >= 0.0 { "mt.lb.off.r" } else { "mt.lb.off.l" }, &[("v", F::from(fixed(so.off.abs(), d)))]),
            ];
            if l.show.z {
                let z = z_here(l, env, l.x, l.y, l.z);
                out.push(match z {
                    Some(v) => t("mt.lb.z", &[("v", F::from(fixed(v, d)))]),
                    None => t("mt.lb.z.none", &[]),
                });
            }
            out
        }
        _ => {
            // slope
            let x2 = l.x2.unwrap_or(f64::NAN);
            let y2 = l.y2.unwrap_or(f64::NAN);
            let za = z_here(l, env, l.x, l.y, l.z);
            let zb = z_here(l, env, x2, y2, l.z2);
            let m = two_point(Some(&Pt { x: l.x, y: l.y, z: za }), Some(&Pt { x: x2, y: y2, z: zb }));
            let Some(grade) = m.and_then(|m| m.grade.map(|g| (g, m.ratio))) else {
                return vec![t("mt.lb.slope.none", &[])];
            };
            vec![t("mt.lb.slope", &[("g", F::from(fixed(grade.0.abs(), d))), ("r", F::from(ratio_text(grade.1, d.min(1))))])]
        }
    }
}

fn cross(items: &mut Vec<Value>, x: f64, y: f64, s: f64) {
    let p1 = P2 { x: x - s, y: y - s };
    let p2 = P2 { x: x + s, y: y + s };
    let p3 = P2 { x: x - s, y: y + s };
    let p4 = P2 { x: x + s, y: y - s };
    items.push(crate::jo! { "layer" => LAYER, "kind" => "poly", "pts" => vec![p1, p2], "closed" => false });
    items.push(crate::jo! { "layer" => LAYER, "kind" => "poly", "pts" => vec![p3, p4], "closed" => false });
}

/// `labelItems(labels, env, mmPerUnit)`: the labels as plan items on layer C-ANNO-LABL: a small cross at each labelled
/// point, the text beside it; a slope label's arrow points downhill; bearing and curve labels sit on the line or
/// curve (a stacked block when fields are ticked).
pub fn label_items(labels: &[Label], env: &Env, mm_per_unit: f64) -> Vec<Value> {
    let u = 1.0 / if mm_per_unit > 0.0 { mm_per_unit } else { 1.0 };
    let mut items: Vec<Value> = Vec::new();
    for l in labels {
        let mm = if l.mm == 0.0 || l.mm.is_nan() { 2.0 } else { l.mm };
        let lines = label_lines(l, env);
        if l.kind == "slope" {
            let x2 = l.x2.unwrap_or(f64::NAN);
            let y2 = l.y2.unwrap_or(f64::NAN);
            let za = z_here(l, env, l.x, l.y, l.z);
            let zb = z_here(l, env, x2, y2, l.z2);
            let Some(m) = two_point(Some(&Pt { x: l.x, y: l.y, z: za }), Some(&Pt { x: x2, y: y2, z: zb })) else {
                continue;
            };
            cross(&mut items, l.x, l.y, 0.8 * u);
            cross(&mut items, x2, y2, 0.8 * u);
            items.push(crate::jo! {
                "layer" => LAYER,
                "kind" => "poly",
                "pts" => vec![P2 { x: l.x, y: l.y }, P2 { x: x2, y: y2 }],
                "closed" => false
            });
            let down = if m.dz.is_some_and(|dz| dz > 0.0) { m.dir + PI } else { m.dir };
            let cx = (l.x + x2) / 2.0;
            let cy = (l.y + y2) / 2.0;
            let ux = down.jcos();
            let uy = down.jsin();
            let half = 4.0 * u;
            if m.dz.is_some_and(|dz| dz.abs() > 1e-12) {
                let tip = P2 { x: cx + ux * half, y: cy + uy * half };
                let hx = (down + PI * 0.85).jcos() * 1.6 * u;
                let hy = (down + PI * 0.85).jsin() * 1.6 * u;
                let kx = (down - PI * 0.85).jcos() * 1.6 * u;
                let ky = (down - PI * 0.85).jsin() * 1.6 * u;
                items.push(crate::jo! {
                    "layer" => LAYER,
                    "kind" => "poly",
                    "pts" => vec![P2 { x: tip.x + hx, y: tip.y + hy }, tip, P2 { x: tip.x + kx, y: tip.y + ky }],
                    "closed" => false
                });
            }
            let mut rot = m.dir;
            if rot > PI / 2.0 {
                rot -= PI;
            }
            if rot < -PI / 2.0 {
                rot += PI;
            }
            let nx = -rot.jsin();
            let ny = rot.jcos();
            let text = lines.first().cloned().unwrap_or_default();
            items.push(crate::jo! {
                "layer" => LAYER,
                "kind" => "text",
                "x" => cx + nx * 1.2 * u,
                "y" => cy + ny * 1.2 * u,
                "rot" => rot,
                "mm" => mm,
                "align" => "center",
                "text" => text,
                "mask" => true
            });
            continue;
        }
        let stacked = l.kind == "curve" || (l.kind == "bearing" && l.fields.is_some());
        if stacked {
            let (mid, along, out) = if l.kind == "curve" {
                let g = label_curve(l, env);
                let Some(f) = curve_facts(g.a, g.b, g.c, g.r, g.turn, g.delta) else {
                    continue;
                };
                (f.mid, f.am + f64::from(g.turn) * PI / 2.0, f.am)
            } else {
                let g = label_segment(l, env);
                let along = (g.b.y - g.a.y).jatan2(g.b.x - g.a.x);
                (P2 { x: (g.a.x + g.b.x) / 2.0, y: (g.a.y + g.b.y) / 2.0 }, along, along + PI / 2.0)
            };
            let base = (mm * 0.7 + 0.5) * u;
            let step = mm * 1.5 * u;
            let (rot, pos) = stack_placement(mid, along, out, lines.len(), base, step, l.flip);
            for (i, text) in lines.iter().enumerate() {
                let p = pos.get(i).copied().unwrap_or(mid);
                items.push(crate::jo! {
                    "layer" => LAYER,
                    "kind" => "text",
                    "x" => p.x,
                    "y" => p.y,
                    "rot" => rot,
                    "mm" => mm,
                    "align" => "center",
                    "middle" => true,
                    "text" => text.clone(),
                    "mask" => false
                });
            }
            continue;
        }
        if l.kind == "bearing" {
            let g = label_segment(l, env);
            let (x, y, rot) = line_placement(&g.a, &g.b, (mm * 0.7 + 0.5) * u * if l.flip { -1.0 } else { 1.0 });
            let text = lines.first().cloned().unwrap_or_default();
            items.push(crate::jo! {
                "layer" => LAYER,
                "kind" => "text",
                "x" => x,
                "y" => y,
                "rot" => rot,
                "mm" => mm,
                "align" => "center",
                "middle" => true,
                "text" => text,
                "mask" => false
            });
            continue;
        }
        if lines.is_empty() {
            continue;
        }
        cross(&mut items, l.x, l.y, 0.8 * u);
        let step = mm * 1.6 * u;
        let x = l.x + 1.6 * u;
        let top = l.y + 1.2 * u + ((lines.len() as f64) - 1.0) * step;
        for (i, text) in lines.iter().enumerate() {
            items.push(crate::jo! {
                "layer" => LAYER,
                "kind" => "text",
                "x" => x,
                "y" => top - (i as f64) * step,
                "rot" => 0.0,
                "mm" => mm,
                "align" => "left",
                "text" => text.clone(),
                "mask" => true
            });
        }
    }
    items
}

// keep the survey-tools helpers that are re-exported for callers / tests used
#[allow(dead_code)]
pub fn label_angle_text(deg: f64, fmt: &str, dec: usize) -> String {
    angle_text(deg, fmt, dec)
}
#[allow(dead_code)]
pub fn label_direction_text(dir: f64, mode: &str, fmt: &str, dec: usize) -> String {
    direction_text(dir, mode, fmt, dec)
}
