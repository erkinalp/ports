//! drafting.js — drafting lines and hatch regions drawn in one view (a floor plan, a ceiling plan or a callout), and
//! the items added later: masking regions, arcs / circles / bulge edges, insul / repeat paths, splines, pattern
//! placement, detail pieces, cut / transform, `putDrafting`, the project's `.pat` patterns and upright views (the
//! JavaScript 0.16.0 `app/drafting.js`). No DOM.
//!
//! Kept in the IFC as what it is — an IfcAnnotation (ObjectType "Drafting") contained in the view's level:
//!   lines   Representation 'FootPrint' context, 'Annotation' / 'GeometricCurveSet': an IfcGeometricCurveSet of one 2D
//!           IfcPolyline (a closed one ends on its first point); an arc is an IfcTrimmedCurve on an IfcCircle, a circle
//!           an IfcCircle; a spline is an IfcBSplineCurveWithKnots (IFC4) or its chords as an IfcPolyline (IFC2X3)
//!   hatch   'Annotation' / 'Annotation2D': an IfcAnnotationFillArea (outer IfcPolyline, inner ones for holes) with an
//!           IfcStyledItem naming an IfcFillAreaStyle — IfcFillAreaStyleHatching per line family of the pattern, or
//!           an IfcColourRgb for Solid; mask: a white fill style ("CadCraft drafting: mask")
//!   CadCraft_Drafting   View, Kind ('lines' | 'hatch' | 'mask' | 'arc' | 'circle' | 'piece' | 'insul' | 'repeat' |
//!           'spline'), Pattern, PatternScale, Edge (mask), Order, LineStyle, Path / Width / Ratio / Piece / Spacing /
//!           Fit / Angle / Mirror (paths), Spline (JSON), Corner / Bulges (JSON), PatternX / PatternY / PatternAngle
//! Other programs see the curves and the fill area (and its hatching); BimCraft shows each only in its own view.
//!
//! Ported in slice 1/2 (BIM-005): the 0.6 DC.117 core — the six `PATTERNS`, `isViewKey`, `cleanStyle`, the reading,
//! writing and edits of lines and hatch regions, the hatching geometry (`clipSegment`, `hatchSegments`, `inRings`) and
//! the plan scene item.
//!
//! Ported in slice 2/2 (BIM-006): masking regions (`maskStyle`, `Edge`, `outsideSegment` / `outsideMasks`, MW.236);
//! arcs, circles and bulge edges (`arcPoints`, `arcThrough`, `arcFromRadius`, `bulgeThrough`, `cleanBulges`,
//! `bulgePoints`, MW.562); the `insul` / `repeat` paths (MW.657, drafting-path.rs); splines and their cutting
//! (`splineToPolyline`, `cutDrafting`, MW.660 / MW.717, drafting-spline.rs); pattern origin / angle (MW.706,
//! drafting-pattern.rs); detail pieces (`pieceHook`, drafting-pieces.rs); `xformDraftingIn` / `setLinePointsIn`
//! (MW.612); `putDrafting` / `TAG_PSET`; the project's `.pat` patterns (MW.658, hatch-patterns.rs); upright elevation /
//! section views (MW.689) and the whole plan scene item.
//!
//! Deviations: none in the ported behaviour; the JS `op(...)` wrapper is the caller's journal in Rust (the functions
//! take the writer `W` and are run inside its journal, as the other engine writers are). The record-corrupt error of
//! the project pattern set is the key `contract.patterns`.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use cc_io_ifc::model::Id;
use serde_json::{Map, Value as J};

use crate::api::{JsErr, R};
use crate::drafting_path::{insulation_loops, path_length, repeat_places, set_length};
use crate::drafting_pattern::{FamilyLine, Place, clean_angle, clean_origin, in_frame, place_of, placed_families};
use crate::drafting_pieces;
use crate::drafting_spline::{
    self, Curve, MAX_EXACT_CTRL, MAX_SPLINE_POINTS, SPLINE_MODES, curve_pieces, exact_curve, sample_curve, spline_curve,
};
use crate::draw::writer::{Row, W, key_err, round_d, row};
use crate::hatch_patterns::{self, PatLine, PatPattern, is_pat_key, name_of_key, pat_segments};
use crate::js;
use crate::wapi::{JV, P};

/// `DRAFT_PSET`
pub const DRAFT_PSET: &str = "CadCraft_Drafting";
/// `OBJECT_TYPE`
pub const OBJECT_TYPE: &str = "Drafting";
/// `MAX_STROKES`: a pattern far too fine for its region gets coarser rather than freezing the page.
pub const MAX_STROKES: f64 = 30000.0;
/// `TAG_PSET`: the tag of a `putDrafting` item (an add-on's drawing).
pub const TAG_PSET: &str = "CadCraft_DraftTag";
/// `MAX_BULGE`: a sweep of about 340 degrees.
pub const MAX_BULGE: f64 = 10.0;
/// `MAX_PIECES`: the most pieces of a cut (`drafting-spline.js`).
pub const MAX_PIECES: f64 = 5000.0;
/// `MIN_WIDTH` / `MIN_RATIO` / `MAX_RATIO` of `drafting-path.js`.
const MIN_WIDTH: f64 = 1.0;
const MIN_RATIO: f64 = 0.2;
const MAX_RATIO: f64 = 1.5;
const D2R: f64 = std::f64::consts::PI / 180.0;

/// One line family of a pattern (`{ angle (degrees), gap (mm at scale 1), group?: [offsets] }`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Family {
    pub angle: f64,
    pub gap: f64,
    pub group: &'static [f64],
}
/// One of the six patterns: line families plus what BimCraft adds when it draws them (dots for concrete, zigzags for
/// insulation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pattern {
    pub key: &'static str,
    pub solid: bool,
    pub families: &'static [Family],
    pub dots: bool,
    pub zigzag: bool,
    /// `dots` / `zigzag` spacing in mm at scale 1 (0 where the pattern has none).
    pub spacing: f64,
}

/// `PATTERNS` (the JavaScript 0.16.0 `app/drafting.js` table, in order).
pub const PATTERNS: [Pattern; 6] = [
    Pattern { key: "solid", solid: true, families: &[], dots: false, zigzag: false, spacing: 0.0 },
    Pattern {
        key: "diagonal",
        solid: false,
        families: &[Family { angle: 45.0, gap: 150.0, group: &[] }],
        dots: false,
        zigzag: false,
        spacing: 0.0,
    },
    Pattern {
        key: "cross",
        solid: false,
        families: &[Family { angle: 45.0, gap: 150.0, group: &[] }, Family { angle: 135.0, gap: 150.0, group: &[] }],
        dots: false,
        zigzag: false,
        spacing: 0.0,
    },
    Pattern {
        key: "concrete",
        solid: false,
        families: &[Family { angle: 45.0, gap: 600.0, group: &[] }],
        dots: true,
        zigzag: false,
        spacing: 120.0,
    },
    Pattern { key: "insulation", solid: false, families: &[], dots: false, zigzag: true, spacing: 200.0 },
    Pattern {
        key: "earth",
        solid: false,
        families: &[Family { angle: 45.0, gap: 450.0, group: &[40.0, 80.0] }],
        dots: false,
        zigzag: false,
        spacing: 0.0,
    },
];

/// `PATTERN_KEYS`
pub const PATTERN_KEYS: [&str; 6] = ["solid", "diagonal", "cross", "concrete", "insulation", "earth"];

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 && !(x == 0.0 && x.is_sign_negative()) { J::from(x as i64) } else { js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn pts_json(pts: &[[f64; 2]]) -> J {
    J::Array(pts.iter().map(|p| J::Array(vec![jnum(p[0]), jnum(p[1])])).collect())
}
fn pt_json(p: [f64; 2]) -> J {
    J::Array(vec![jnum(p[0]), jnum(p[1])])
}
fn rings_json(rings: &[Vec<[f64; 2]>]) -> J {
    J::Array(rings.iter().map(|r| pts_json(r)).collect())
}
fn nums_json(v: &[f64]) -> J {
    J::Array(v.iter().map(|x| jnum(*x)).collect())
}

/// JS `Number(x)` over a JSON value (None = undefined → NaN).
pub fn js_number(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => js::str_num(s),
        Some(J::Bool(b)) => f64::from(u8::from(*b)),
        Some(J::Array(a)) => match a.as_slice() {
            [] => 0.0,
            [x] => js_number(Some(x)),
            _ => f64::NAN,
        },
        Some(J::Object(_)) => f64::NAN,
    }
}

/// JS truthiness of a JSON value (`!!x`).
fn jtruthy(v: Option<&J>) -> bool {
    match v {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Number(n)) => {
            let x = n.as_f64().unwrap_or(0.0);
            x != 0.0 && !x.is_nan()
        }
        Some(J::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

/// JS `String(x ?? '')`.
fn string_of(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => js::num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(J::Array(a)) => a.iter().map(|x| string_of(Some(x))).collect::<Vec<_>>().join(","),
        Some(J::Object(_)) => "[object Object]".into(),
    }
}

fn js_idx(v: Option<&J>, i: usize) -> Option<&J> {
    match v {
        Some(J::Array(a)) => a.get(i),
        Some(J::Object(o)) => o.get(&i.to_string()),
        _ => None,
    }
}

fn arr_point(v: Option<&J>) -> Option<[f64; 2]> {
    let x = js_number(js_idx(v, 0));
    let y = js_number(js_idx(v, 1));
    if x.is_finite() && y.is_finite() { Some([x, y]) } else { None }
}

/// `isViewKey(v)`: a floor plan / ceiling plan level GUID (22 chars), a callout, a drafting view, an elevation or a
/// section.
pub fn is_view_key(v: &str) -> bool {
    static RE: OnceLock<Option<regex::Regex>> = OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(
            r"^(?:(?:plan|rcp):[0-9A-Za-z_$]{22}|callout:callout-[0-9]+|drafting:drafting-[0-9]+|elevation:(?:north|east|south|west)|section:[0-9A-Za-z_$]{22})$",
        )
        .ok()
    });
    re.as_ref().is_some_and(|r| r.is_match(v))
}

/// `isUpright(v)` (MW.689): an elevation's or a section's own view (its points are the view's plane, not the plan).
pub fn is_upright(v: &str) -> bool {
    v.starts_with("elevation:") || v.starts_with("section:")
}

/// `kindOf(k)`: a known kind, else `lines`.
pub fn kind_of(k: &str) -> &'static str {
    match k {
        "hatch" => "hatch",
        "mask" => "mask",
        "arc" => "arc",
        "circle" => "circle",
        "piece" => "piece",
        "insul" => "insul",
        "repeat" => "repeat",
        "spline" => "spline",
        _ => "lines",
    }
}

fn on_path(k: &str) -> bool {
    k == "insul" || k == "repeat"
}

/// `cleanStyle(s)`: control characters to spaces, trimmed, 80 UTF-16 units at most.
pub fn clean_style(s: &str) -> String {
    let fixed: String = s.chars().map(|c| if (c as u32) <= 0x1f || c == '\u{7f}' { ' ' } else { c }).collect();
    js::slice16(fixed.trim(), 80)
}
fn clean_style_opt(v: Option<&J>) -> String {
    clean_style(&string_of(v))
}
/// `cleanStyle` of a pset value.
fn clean_style_p(v: Option<&P>) -> String {
    match v {
        None => String::new(),
        Some(P::Null) | Some(P::Undef) => String::new(),
        Some(p) => clean_style(&p.string()),
    }
}

/// `scaleOf(x)`: 0.1 … 1000, else 1.
pub fn scale_of(v: Option<&J>) -> f64 {
    scale_of_num(js_number(v))
}
fn scale_of_num(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 { v.clamp(0.1, 1000.0) } else { 1.0 }
}
fn scale_of_p(v: Option<&P>) -> f64 {
    scale_of_num(v.map_or(f64::NAN, P::number))
}

fn width_of(v: f64) -> f64 {
    if v.is_finite() && v >= MIN_WIDTH { js::min(2000.0, v) } else { 100.0 }
}
fn ratio_of(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 { js::min(MAX_RATIO, js::max(MIN_RATIO, v)) } else { 0.4 }
}
fn spacing_of(v: f64) -> f64 {
    if v.is_finite() && v >= 1.0 { js::min(1e6, v) } else { 225.0 }
}

/// `clean(pts)` over points: finite points, consecutive points closer than 0.5 mm dropped.
fn clean_slice(pts: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    for p in pts {
        if !p[0].is_finite() || !p[1].is_finite() {
            continue;
        }
        let push = match out.last() {
            None => true,
            Some(l) => (p[0] - l[0]).hypot(p[1] - l[1]) > 0.5,
        };
        if push {
            out.push(*p);
        }
    }
    out
}

/// `clean(pts)`: finite points, consecutive points closer than 0.5 mm dropped.
pub fn clean(pts: Option<&J>) -> Vec<[f64; 2]> {
    clean_slice(&norm_pts(pts.unwrap_or(&J::Array(vec![]))))
}

fn norm_pts(v: &J) -> Vec<[f64; 2]> {
    let J::Array(list) = v else { return Vec::new() };
    list.iter()
        .filter_map(|p| match p {
            J::Array(a) => Some([js_number(a.first()), js_number(a.get(1))]),
            _ => None,
        })
        .collect()
}
fn norm_rings(v: Option<&J>) -> Vec<Vec<[f64; 2]>> {
    let Some(J::Array(list)) = v else { return Vec::new() };
    list.iter().map(norm_pts).collect()
}

/// `ringArea(ring)` of geom2d.js: the shoelace sum taken from point 0 in order.
pub fn ring_area(ring: &[[f64; 2]]) -> f64 {
    let mut s = 0.0f64;
    for i in 0..ring.len() {
        let p = ring[i];
        let q = ring[(i + 1) % ring.len()];
        s += p[0] * q[1] - p[1] * q[0];
    }
    s / 2.0
}

/// A drafting item as `readDrafting` returns it.
#[derive(Clone, Debug, PartialEq)]
pub struct Drafting {
    pub id: Id,
    pub guid: String,
    pub storey: Option<Id>,
    pub view: String,
    pub kind: String,
    pub edge: bool,
    pub order: f64,
    pub pattern: String,
    pub scale: f64,
    pub pts: Vec<[f64; 2]>,
    pub closed: bool,
    pub holes: Vec<Vec<[f64; 2]>>,
    pub style: Option<String>,
    /// MW.706: a hatch region's pattern start point and angle (when placed at all).
    pub pattern_origin: Option<[f64; 2]>,
    pub pattern_angle: f64,
    /// MW.657: the path of an `insul` / `repeat` item and what goes along it.
    pub path: Option<Vec<[f64; 2]>>,
    pub path_closed: bool,
    pub width: f64,
    pub ratio: f64,
    pub piece: Option<String>,
    pub spacing: f64,
    pub fit: bool,
    pub angle: f64,
    pub mirror: bool,
    /// MW.562: a placed detail piece's place; MW.657: a repeating detail's turn and mirror.
    pub x: f64,
    pub y: f64,
    pub plen: Option<f64>,
    /// MW.562: an arc / circle's centre, radius and angles (degrees).
    pub center: Option<[f64; 2]>,
    pub radius: f64,
    pub a0: f64,
    pub a1: f64,
    /// MW.660: a spline's placed points (or exact control points), mode and knots.
    pub ctl: Option<Vec<[f64; 2]>>,
    pub mode: String,
    pub deg: Option<f64>,
    pub knots: Vec<f64>,
    pub curve: Option<Curve>,
    /// MW.562 (0.15): a hatch / mask's corners and bulge per edge.
    pub corners: Option<Vec<[f64; 2]>>,
    pub bulges: Option<Vec<f64>>,
    /// MW.658: a project pattern's line families.
    pub pat_lines: Option<Vec<PatLine>>,
}

impl Default for Drafting {
    fn default() -> Self {
        Drafting {
            id: 0.0,
            guid: String::new(),
            storey: None,
            view: String::new(),
            kind: "lines".into(),
            edge: true,
            order: 0.0,
            pattern: "diagonal".into(),
            scale: 1.0,
            pts: Vec::new(),
            closed: false,
            holes: Vec::new(),
            style: None,
            pattern_origin: None,
            pattern_angle: 0.0,
            path: None,
            path_closed: false,
            width: 100.0,
            ratio: 0.4,
            piece: None,
            spacing: 225.0,
            fit: false,
            angle: 0.0,
            mirror: false,
            x: 0.0,
            y: 0.0,
            plen: None,
            center: None,
            radius: 0.0,
            a0: 0.0,
            a1: 0.0,
            ctl: None,
            mode: "control".into(),
            deg: None,
            knots: Vec::new(),
            curve: None,
            corners: None,
            bulges: None,
            pat_lines: None,
        }
    }
}

fn curve_json(c: &Curve) -> J {
    let mut m = Map::new();
    m.insert("degree".into(), jnum(c.degree as f64));
    m.insert("ctrl".into(), pts_json(&c.ctrl));
    m.insert("knots".into(), nums_json(&c.knots));
    J::Object(m)
}

impl Drafting {
    /// The item as the JavaScript reader's object (internal `id` / `storey` left out; `inLevel` says whether the
    /// storey is the level asked about).
    pub fn to_json(&self, level: Option<Id>) -> J {
        let mut m = Map::new();
        m.insert("guid".into(), jstr(&self.guid));
        m.insert(
            "inLevel".into(),
            J::Bool(match (self.storey, level) {
                (Some(a), Some(b)) => a == b,
                _ => false,
            }),
        );
        m.insert("view".into(), jstr(&self.view));
        m.insert("kind".into(), jstr(&self.kind));
        m.insert("edge".into(), J::Bool(self.edge));
        m.insert("order".into(), jnum(self.order));
        m.insert("pattern".into(), jstr(&self.pattern));
        m.insert("scale".into(), jnum(self.scale));
        m.insert("pts".into(), pts_json(&self.pts));
        m.insert("closed".into(), J::Bool(self.closed));
        m.insert("holes".into(), rings_json(&self.holes));
        if self.kind == "hatch" && place_of(self.pattern_origin, self.pattern_angle).is_some() {
            m.insert("patternOrigin".into(), pt_json(self.pattern_origin.unwrap_or([0.0, 0.0])));
            m.insert("patternAngle".into(), jnum(self.pattern_angle));
        }
        if on_path(&self.kind) {
            m.insert("path".into(), pts_json(self.path.as_deref().unwrap_or(&[])));
            m.insert("pathClosed".into(), J::Bool(self.path_closed));
            if self.kind == "insul" {
                m.insert("width".into(), jnum(self.width));
                m.insert("ratio".into(), jnum(self.ratio));
            } else {
                m.insert("piece".into(), jstr(self.piece.as_deref().unwrap_or("")));
                m.insert("spacing".into(), jnum(self.spacing));
                m.insert("fit".into(), J::Bool(self.fit));
                m.insert("angle".into(), jnum(self.angle));
                m.insert("mirror".into(), J::Bool(self.mirror));
            }
        }
        if self.kind == "piece" {
            m.insert("piece".into(), jstr(self.piece.as_deref().unwrap_or("")));
            m.insert("x".into(), jnum(self.x));
            m.insert("y".into(), jnum(self.y));
            m.insert("angle".into(), jnum(self.angle));
            m.insert("mirror".into(), J::Bool(self.mirror));
            if let Some(plen) = self.plen {
                m.insert("plen".into(), jnum(plen));
            }
        }
        if self.kind == "spline" {
            m.insert("mode".into(), jstr(&self.mode));
            m.insert("ctl".into(), pts_json(self.ctl.as_deref().unwrap_or(&[])));
            if self.mode == "exact" {
                if let Some(d) = self.deg {
                    m.insert("deg".into(), jnum(d));
                }
                m.insert("knots".into(), nums_json(&self.knots));
            }
            if let Some(c) = &self.curve {
                m.insert("curve".into(), curve_json(c));
            }
        }
        if let Some(c) = self.center {
            m.insert("center".into(), pt_json(c));
            m.insert("radius".into(), jnum(self.radius));
            m.insert("a0".into(), jnum(self.a0));
            m.insert("a1".into(), jnum(self.a1));
        }
        if let Some(c) = &self.corners {
            m.insert("corners".into(), pts_json(c));
        }
        if let Some(b) = &self.bulges {
            m.insert("bulges".into(), nums_json(b));
        }
        if is_pat_key(&self.pattern) {
            m.insert(
                "patLines".into(),
                match &self.pat_lines {
                    Some(lines) => J::Array(lines.iter().map(pat_line_json).collect()),
                    None => J::Null,
                },
            );
        }
        m.insert("style".into(), self.style.as_ref().map_or(J::Null, |s| jstr(s)));
        J::Object(m)
    }
}

fn pat_line_json(f: &PatLine) -> J {
    let mut m = Map::new();
    m.insert("angle".into(), jnum(f.angle));
    m.insert("x".into(), jnum(f.x));
    m.insert("y".into(), jnum(f.y));
    m.insert("dx".into(), jnum(f.dx));
    m.insert("dy".into(), jnum(f.dy));
    m.insert("dashes".into(), nums_json(&f.dashes));
    J::Object(m)
}

/// The result of `addDraftingIn`: the new annotation's id and its GlobalId.
#[derive(Clone, Debug, PartialEq)]
pub struct Added {
    pub id: Id,
    pub guid: String,
}

fn fail(key: &str) -> JsErr {
    key_err(key)
}

/// `val(v) === false || val(v) === 'F'` of an IFC boolean / logical attribute (read back as a typed enum).
fn val_is_false(v: &P) -> bool {
    matches!(v, P::Bool(false)) || matches!(v, P::Str(s) if s.lossy().as_ref() == "F")
}

// ------------------------------------------------------------------------------------------------------- arcs, circles
/// `arcPoints(c, r, a0, a1)`: the arc cut into short chords (about 0.1 mm off the true curve at most).
pub fn arc_points(c: [f64; 2], r: f64, a0: f64, a1: f64) -> Vec<[f64; 2]> {
    let sweep = js::max(0.0, a1 - a0) * D2R;
    let inner = 2.0 * (1.0 - 0.1 / js::max(r, 0.2)).clamp(0.0, 1.0).acos();
    let step = js::min(std::f64::consts::PI / 12.0, if inner != 0.0 && !inner.is_nan() { inner } else { std::f64::consts::PI / 12.0 });
    let n = js::max(2.0, (sweep / js::max(step, 0.005)).ceil());
    let mut out = Vec::new();
    if !n.is_finite() || n < 0.0 {
        return out;
    }
    let n = n as usize;
    for i in 0..=n {
        let a = a0 * D2R + sweep * i as f64 / n as f64;
        out.push([c[0] + r * a.cos(), c[1] + r * a.sin()]);
    }
    out
}

/// An arc by centre, radius and angles (degrees, counter-clockwise start → end).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcSpec {
    pub c: [f64; 2],
    pub r: f64,
    pub a0: f64,
    pub a1: f64,
}

fn ccw(a: f64, from: f64) -> f64 {
    let mut v = (a - from) % 360.0;
    if v < 0.0 {
        v += 360.0;
    }
    v
}

/// `arcThrough(p, q, s)`: the arc through three points (start, a point on it, end); None for points in a line.
pub fn arc_through(p: [f64; 2], q: [f64; 2], s: [f64; 2]) -> Option<ArcSpec> {
    let d = 2.0 * (p[0] * (q[1] - s[1]) + q[0] * (s[1] - p[1]) + s[0] * (p[1] - q[1]));
    if d.abs() < 1e-9 {
        return None;
    }
    let f = |pt: [f64; 2]| pt[0] * pt[0] + pt[1] * pt[1];
    let c = [
        (f(p) * (q[1] - s[1]) + f(q) * (s[1] - p[1]) + f(s) * (p[1] - q[1])) / d,
        (f(p) * (s[0] - q[0]) + f(q) * (p[0] - s[0]) + f(s) * (q[0] - p[0])) / d,
    ];
    let r = (p[0] - c[0]).hypot(p[1] - c[1]);
    let ang = |pt: [f64; 2]| (pt[1] - c[1]).atan2(pt[0] - c[0]) / D2R;
    let ap = ang(p);
    let am = ang(q);
    let as_ = ang(s);
    if ccw(am, ap) < ccw(as_, ap) {
        let s_ = ccw(as_, ap);
        Some(ArcSpec { c, r, a0: ap, a1: ap + if s_ != 0.0 { s_ } else { 360.0 } })
    } else {
        let p_ = ccw(ap, as_);
        Some(ArcSpec { c, r, a0: as_, a1: as_ + if p_ != 0.0 { p_ } else { 360.0 } })
    }
}

/// `arcFromRadius(p, s, r, side)`: an arc by its start, its end and a radius; `side` says which of the two centres.
pub fn arc_from_radius(p: [f64; 2], s: [f64; 2], r: f64, side: [f64; 2]) -> Option<ArcSpec> {
    let dx = s[0] - p[0];
    let dy = s[1] - p[1];
    let l = dx.hypot(dy);
    let h2 = r * r - l * l / 4.0;
    if !(l > 0.0) || !(r > 0.0) || h2 < -1e-9 {
        return None;
    }
    let h = js::max(0.0, h2).sqrt();
    let m = [(p[0] + s[0]) / 2.0, (p[1] + s[1]) / 2.0];
    let nx = -dy / l;
    let ny = dx / l;
    let pos = (side[0] - m[0]) * nx + (side[1] - m[1]) * ny >= 0.0;
    let mid = [m[0] + if pos { nx } else { -nx } * (r - h), m[1] + if pos { ny } else { -ny } * (r - h)];
    arc_through(p, mid, s)
}

/// `bulgeThrough(p, q, s)`: the bulge of the arc that starts at p, passes through q and ends at s; None in a line.
pub fn bulge_through(p: [f64; 2], q: [f64; 2], s: [f64; 2]) -> Option<f64> {
    let a = arc_through(p, q, s)?;
    let turn = (q[0] - p[0]) * (s[1] - q[1]) - (q[1] - p[1]) * (s[0] - q[0]);
    let ap = (p[1] - a.c[1]).atan2(p[0] - a.c[0]);
    let as_ = (s[1] - a.c[1]).atan2(s[0] - a.c[0]);
    let two_pi = 2.0 * std::f64::consts::PI;
    let sweep = (((if turn > 0.0 { as_ - ap } else { ap - as_ }) % two_pi) + two_pi) % two_pi;
    if !(sweep > 1e-6) {
        return None;
    }
    let b = (sweep / 4.0).tan();
    Some(if turn > 0.0 { b } else { -b })
}

/// `cleanBulges(corners, bulges)`: a list as long as the corners, finite numbers within ±MAX_BULGE; None when no edge is
/// an arc (or it is not that list).
pub fn clean_bulges(corners: &[[f64; 2]], bulges: Option<&J>) -> Option<Vec<f64>> {
    let Some(J::Array(list)) = bulges else { return None };
    if corners.len() < 3 || list.len() != corners.len() {
        return None;
    }
    let out: Vec<f64> = list
        .iter()
        .map(|v| {
            let n = js_number(Some(v));
            if n.is_finite() && n.abs() <= MAX_BULGE && n.abs() > 1e-9 { n } else { 0.0 }
        })
        .collect();
    if out.iter().any(|v| *v != 0.0) { Some(out) } else { None }
}

/// `bulgePoints(corners, bulges)`: the ring of the corners with every edge that has a bulge cut into chords.
pub fn bulge_points(corners: &[[f64; 2]], bulges: &[f64]) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let n = corners.len();
    for i in 0..n {
        let p = corners[i];
        let e = corners[(i + 1) % n];
        let b = bulges.get(i).copied().unwrap_or(0.0);
        out.push([p[0], p[1]]);
        if b == 0.0 {
            continue;
        }
        let l = (e[0] - p[0]).hypot(e[1] - p[1]);
        if !(l > 0.0) {
            continue;
        }
        let th = 4.0 * b.abs().atan();
        let r = l / (2.0 * (th / 2.0).sin());
        let h = r * (th / 2.0).cos();
        let sg = if b > 0.0 { 1.0 } else { -1.0 };
        let nx = -(e[1] - p[1]) / l;
        let ny = (e[0] - p[0]) / l;
        let c = [(p[0] + e[0]) / 2.0 + sg * nx * h, (p[1] + e[1]) / 2.0 + sg * ny * h];
        let a0 = (p[1] - c[1]).atan2(p[0] - c[0]);
        let inner = 2.0 * (1.0 - 0.1 / js::max(r, 0.2)).clamp(0.0, 1.0).acos();
        let step = js::min(std::f64::consts::PI / 12.0, if inner != 0.0 && !inner.is_nan() { inner } else { std::f64::consts::PI / 12.0 });
        let kf = js::max(2.0, (th / js::max(step, 0.005)).ceil());
        if !kf.is_finite() || kf < 0.0 {
            continue;
        }
        let k = kf as usize;
        for j in 1..k {
            let a = a0 + sg * th * j as f64 / k as f64;
            out.push([c[0] + r * a.cos(), c[1] + r * a.sin()]);
        }
    }
    out
}

fn same_ring(a: &[[f64; 2]], b: &[[f64; 2]]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(q, r)| (q[0] - r[0]).hypot(q[1] - r[1]) < 0.2)
}

fn piece_id(s: &str) -> bool {
    s.strip_prefix("piece-").is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
}

// ------------------------------------------------------------------------------------------------------------ reading
/// `readDrafting(w)`: the drafting items of the model, sorted by order (stable: equal orders stay as made).
pub fn read_drafting(w: &mut W<'_>) -> R<Vec<Drafting>> {
    let mut out: Vec<Drafting> = Vec::new();
    let list = w.ids("IFCANNOTATION");
    let so = w.storey_of()?;
    for id in list {
        let Some(ps) = w.read_pset(id, DRAFT_PSET)? else { continue };
        let Some(a) = w.line(id)? else { continue };
        let guid = a.a("GlobalId").val_str().unwrap_or_default();
        let kind = match ps.get("Kind") {
            Some(P::Str(s)) => kind_of(&s.lossy()),
            _ => "lines",
        };
        let edge = match ps.get("Edge") {
            Some(P::Bool(false)) => false,
            Some(P::Str(s)) if s.lossy().as_ref() == "F" => false,
            _ => true,
        };
        let order = match ps.get("Order") {
            Some(v) => {
                let n = v.number();
                if n.is_finite() { n } else { 0.0 }
            }
            None => 0.0,
        };
        let pattern = match ps.get("Pattern") {
            Some(P::Str(s)) => {
                let k: String = s.lossy().into_owned();
                if PATTERN_KEYS.contains(&k.as_str()) || is_pat_key(&k) { k } else { "diagonal".into() }
            }
            _ => "diagonal".into(),
        };
        let scale = scale_of_p(ps.get("PatternScale"));
        let style = match ps.get("LineStyle") {
            Some(v) if v.truthy() => Some(clean_style(&v.string())),
            _ => None,
        };
        let view = match ps.get("View") {
            Some(v) if v.truthy() => v.string(),
            _ => String::new(),
        };
        let mut d = Drafting {
            id,
            guid,
            storey: so.get(&cc_io_ifc::model::id_key(id)).copied(),
            view,
            kind: kind.to_string(),
            edge,
            order,
            pattern,
            scale,
            style,
            ..Drafting::default()
        };
        if kind == "hatch" {
            let ox = ps.get("PatternX").map_or(f64::NAN, P::number);
            let oy = ps.get("PatternY").map_or(f64::NAN, P::number);
            let ang = ps.get("PatternAngle").map_or(f64::NAN, P::number);
            if let Some(at) = place_of(Some([ox, oy]), ang) {
                d.pattern_origin = Some(at.origin);
                d.pattern_angle = at.angle;
            }
        }
        if on_path(kind) {
            let raw = match ps.get("Path") {
                Some(v) => v.string(),
                None => String::new(),
            };
            let path = serde_json::from_str::<J>(&raw).unwrap_or(J::Null);
            let pts = clean(path.get("pts"));
            if pts.len() < 2 {
                continue;
            }
            d.path = Some(pts.clone());
            d.path_closed = jtruthy(path.get("closed")) && pts.len() > 2;
            if kind == "insul" {
                d.width = width_of(ps.get("Width").map_or(f64::NAN, P::number));
                d.ratio = ratio_of(ps.get("Ratio").map_or(f64::NAN, P::number));
            } else {
                d.piece = Some(match ps.get("Piece") {
                    Some(v) => v.string(),
                    None => String::new(),
                });
                d.spacing = spacing_of(ps.get("Spacing").map_or(f64::NAN, P::number));
                d.fit = match ps.get("Fit") {
                    Some(P::Bool(true)) => true,
                    Some(P::Str(s)) if s.lossy().as_ref() == "T" => true,
                    _ => false,
                };
                let ang = ps.get("Angle").map_or(f64::NAN, P::number);
                d.angle = if ang.is_finite() { ang } else { 0.0 };
                d.mirror = match ps.get("Mirror") {
                    Some(P::Bool(true)) => true,
                    Some(P::Str(s)) if s.lossy().as_ref() == "T" => true,
                    _ => false,
                };
            }
            draw_path(&mut d);
            if d.pts.len() >= 2 {
                out.push(d);
            }
            continue;
        }
        if kind == "piece" {
            d.piece = Some(match ps.get("Piece") {
                Some(v) => v.string(),
                None => String::new(),
            });
            let x = ps.get("X").map_or(f64::NAN, P::number);
            let y = ps.get("Y").map_or(f64::NAN, P::number);
            d.x = if x.is_finite() { x } else { 0.0 };
            d.y = if y.is_finite() { y } else { 0.0 };
            let ang = ps.get("Angle").map_or(f64::NAN, P::number);
            d.angle = if ang.is_finite() { ang } else { 0.0 };
            d.mirror = match ps.get("Mirror") {
                Some(P::Bool(true)) => true,
                Some(P::Str(s)) if s.lossy().as_ref() == "T" => true,
                _ => false,
            };
            d.pts = vec![[d.x, d.y], [d.x, d.y]];
            let plen = ps.get("Length").map_or(f64::NAN, P::number);
            if plen > 0.0 {
                d.plen = Some(plen);
            }
            out.push(d);
            continue;
        }
        if kind == "spline" {
            let raw = match ps.get("Spline") {
                Some(v) => v.string(),
                None => String::new(),
            };
            let s = serde_json::from_str::<J>(&raw).unwrap_or(J::Null);
            let spec = if string_of(s.get("mode")) == "exact" {
                spline_spec(
                    "exact",
                    s.get("ctrl")
                        .and_then(|v| match v {
                            J::Array(a) => Some(J::Array(a.iter().take(MAX_EXACT_CTRL + 1).cloned().collect())),
                            _ => None,
                        })
                        .as_ref(),
                    false,
                    Some(js_number(s.get("degree"))),
                    s.get("knots"),
                )
            } else {
                let pts: Option<J> = s.get("pts").and_then(|v| match v {
                    J::Array(a) => Some(J::Array(a.iter().take(MAX_SPLINE_POINTS).cloned().collect())),
                    _ => None,
                });
                spline_spec(&string_of(s.get("mode")), pts.as_ref(), jtruthy(s.get("closed")), None, None)
            };
            apply_spline_spec(&mut d, &spec);
            if d.ctl.as_ref().is_some_and(|c| c.len() >= 2) && draw_spline(&mut d) {
                out.push(d);
            }
            continue;
        }
        let a_line = a;
        if let Some(sh) = match a_line.a("Representation").href() {
            Some(r) => w.line(r)?,
            None => None,
        } {
            for rh in sh.a("Representations").hrefs() {
                let Some(r) = w.line(rh)? else { continue };
                for it in r.a("Items").hrefs() {
                    let Some(item) = w.line(it)? else { continue };
                    if let Some(outer) = item.a("OuterBoundary").href() {
                        d.pts = read_curve(w, outer)?;
                        d.holes = Vec::new();
                        for ih in item.a("InnerBoundaries").hrefs() {
                            d.holes.push(read_curve(w, ih)?);
                        }
                    } else {
                        for ch in item.a("Elements").hrefs() {
                            let Some(cv) = w.line(ch)? else { continue };
                            let is_round = cv.a("BasisCurve").href().is_some() || cv.get("Radius").is_some();
                            if !is_round {
                                d.pts = read_curve(w, ch)?;
                                continue;
                            }
                            let basis = cv.a("BasisCurve").href();
                            let circ_id = basis.unwrap_or(ch);
                            let Some(circ) = w.line(circ_id)? else { continue };
                            let pos = match circ.a("Position").href() {
                                Some(p) => w.line(p)?,
                                None => None,
                            };
                            let lc = match pos.as_ref().and_then(|p| p.a("Location").href()) {
                                Some(l) => w.line(l)?,
                                None => None,
                            };
                            let cc: Vec<f64> = match lc.as_ref().map(|l| l.a("Coordinates")) {
                                Some(JV::L(l)) => l.iter().map(|v| v.val().number()).collect(),
                                _ => Vec::new(),
                            };
                            if cc.len() >= 2 {
                                let c0 = cc[0] * w.unit_mm;
                                let c1 = cc[1] * w.unit_mm;
                                let r = circ.a("Radius").val().number() * w.unit_mm;
                                if r > 0.0 {
                                    d.center = Some([c0, c1]);
                                    d.radius = r;
                                    let trim_pt = |w: &W<'_>, t: Option<&JV>| -> R<Option<f64>> {
                                        let x = match t {
                                            Some(JV::L(l)) => l.first(),
                                            Some(x) => Some(x),
                                            None => None,
                                        };
                                        let Some(JV::H(pid)) = x else { return Ok(None) };
                                        let Some(pt) = w.line(*pid)? else { return Ok(None) };
                                        let q: Vec<f64> = match pt.a("Coordinates") {
                                            JV::L(l) => l.iter().map(|v| v.val().number()).collect(),
                                            _ => Vec::new(),
                                        };
                                        if q.len() >= 2 {
                                            Ok(Some((q[1] * w.unit_mm - c1).atan2(q[0] * w.unit_mm - c0) / D2R))
                                        } else {
                                            Ok(None)
                                        }
                                    };
                                    let t1 = if basis.is_some() { trim_pt(w, cv.get("Trim1"))? } else { None };
                                    let t2 = if basis.is_some() { trim_pt(w, cv.get("Trim2"))? } else { None };
                                    if basis.is_some() {
                                        if let (Some(t1), Some(t2)) = (t1, t2) {
                                            let agree = !val_is_false(&cv.a("SenseAgreement").val());
                                            let (a0, a1) = if agree { (t1, t2) } else { (t2, t1) };
                                            let mut a1 = a0 + ((((a1 - a0) % 360.0) + 360.0) % 360.0);
                                            if a1 == a0 {
                                                a1 = a0 + 360.0;
                                            }
                                            d.kind = "arc".into();
                                            d.a0 = a0;
                                            d.a1 = a1;
                                            d.pts = arc_points([c0, c1], r, a0, a1);
                                        }
                                    } else {
                                        d.kind = "circle".into();
                                        d.a0 = 0.0;
                                        d.a1 = 360.0;
                                        d.pts = arc_points([c0, c1], r, 0.0, 360.0);
                                        d.pts.pop();
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut pts = d.pts.clone();
        if d.kind == "circle" {
            d.closed = true;
        } else if d.kind != "arc" && pts.len() > 2 && (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) < 0.01 {
            pts.pop();
            d.closed = true;
        }
        d.pts = pts;
        if d.kind == "hatch" || d.kind == "mask" {
            d.closed = true;
            d.holes = d
                .holes
                .into_iter()
                .map(|mut h| {
                    if h.len() > 2 && (h[0][0] - h[h.len() - 1][0]).hypot(h[0][1] - h[h.len() - 1][1]) < 0.01 {
                        h.pop();
                    }
                    h
                })
                .collect();
        }
        if (d.kind == "hatch" || d.kind == "mask") && ps.get("Bulges").is_some_and(P::truthy) {
            let raw = ps.get("Bulges").map(|v| v.string()).unwrap_or_default();
            if let Ok(j) = serde_json::from_str::<J>(&raw) {
                let mut c: Vec<[f64; 2]> = Vec::new();
                if let Some(J::Array(list)) = j.get("c") {
                    for q in list {
                        c.push([js_number(js_idx(Some(q), 0)), js_number(js_idx(Some(q), 1))]);
                    }
                }
                let b = if c.iter().all(|q| q[0].is_finite() && q[1].is_finite()) { clean_bulges(&c, j.get("b")) } else { None };
                if let Some(b) = b
                    && same_ring(&bulge_points(&c, &b), &d.pts)
                {
                    d.corners = Some(c);
                    d.bulges = Some(b);
                }
            }
        }
        if d.pts.len() >= 2 {
            out.push(d);
        }
    }
    // MW.658: a hatch region in one of the project's patterns carries the pattern's lines
    if out.iter().any(|d| is_pat_key(&d.pattern)) {
        let lib = read_patterns_soft(w);
        for d in &mut out {
            if is_pat_key(&d.pattern) {
                let name = name_of_key(&d.pattern);
                d.pat_lines = lib.iter().find(|p| p.name == name).map(|p| p.lines.clone());
            }
        }
    }
    out.sort_by(|a, b| a.order.partial_cmp(&b.order).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out)
}

fn read_patterns_soft(w: &mut W<'_>) -> Vec<PatPattern> {
    hatch_patterns::read_patterns(w).unwrap_or_default()
}

/// `curve(h)`: the plan points of one polyline in mm.
fn read_curve(w: &W<'_>, h: Id) -> R<Vec<[f64; 2]>> {
    let mut pts = Vec::new();
    let Some(pl) = w.line(h)? else { return Ok(pts) };
    for ph in pl.a("Points").hrefs() {
        let p = w.line(ph)?;
        let coords: Vec<f64> = match p.as_ref().map(|l| l.a("Coordinates")) {
            Some(JV::L(l)) => l.iter().map(|v| v.val().number()).collect(),
            _ => Vec::new(),
        };
        let x = coords.first().copied().unwrap_or(f64::NAN);
        let y = coords.get(1).copied().unwrap_or(f64::NAN);
        pts.push([x * w.unit_mm, y * w.unit_mm]);
    }
    Ok(pts)
}

// ------------------------------------------------------------------------------------------------------- splines, paths
struct SplineSpec {
    mode: String,
    ctl: Vec<[f64; 2]>,
    closed: bool,
    deg: Option<f64>,
    knots: Vec<f64>,
}

/// `splineSpec(mode, ctl, closed, deg, knots)`: what a spline is kept as.
fn spline_spec(mode: &str, ctl: Option<&J>, closed: bool, deg: Option<f64>, knots: Option<&J>) -> SplineSpec {
    if mode == "exact" {
        let points: Vec<[f64; 2]> = match ctl {
            Some(J::Array(a)) => a.iter().map(|q| [js_number(js_idx(Some(q), 0)), js_number(js_idx(Some(q), 1))]).collect(),
            _ => Vec::new(),
        };
        let ks: Vec<f64> = match knots {
            Some(J::Array(a)) => a.iter().map(|k| js_number(Some(k))).collect(),
            _ => Vec::new(),
        };
        return SplineSpec { mode: "exact".into(), ctl: points, closed: false, deg, knots: ks };
    }
    let mut p = clean(ctl);
    if closed && p.len() > 3 && (p[0][0] - p[p.len() - 1][0]).hypot(p[0][1] - p[p.len() - 1][1]) < 0.5 {
        p.pop();
    }
    let mode_out = if SPLINE_MODES.contains(&mode) { mode.to_string() } else { "control".into() };
    let closed_out = closed && p.len() >= 3;
    SplineSpec { mode: mode_out, ctl: p, closed: closed_out, deg: None, knots: Vec::new() }
}

fn apply_spline_spec(d: &mut Drafting, s: &SplineSpec) {
    d.mode = s.mode.clone();
    d.ctl = Some(s.ctl.clone());
    d.closed = s.closed;
    if s.mode == "exact" {
        d.deg = s.deg;
        d.knots = s.knots.clone();
    } else {
        d.deg = None;
        d.knots = Vec::new();
    }
}

/// MW.660: the chords of a spline from its placed points (`d.pts`); false when they make no curve.
fn draw_spline(d: &mut Drafting) -> bool {
    let ctl = d.ctl.clone().unwrap_or_default();
    let c = spline_curve(&d.mode, &ctl, d.closed, d.deg, Some(&d.knots));
    let Some(c) = c else { return false };
    d.curve = Some(c.clone());
    d.pts = sample_curve(&c, 0.1).pts;
    if d.closed {
        d.pts.pop();
    }
    true
}

fn too_many(d: &Drafting) -> bool {
    let ctl = d.ctl.as_ref().map_or(0, Vec::len);
    if d.mode == "exact" { ctl > MAX_EXACT_CTRL } else { ctl > MAX_SPLINE_POINTS }
}

/// `splineRow(d)`: the Spline property row (JSON).
fn spline_row(d: &Drafting) -> Row {
    let ctl = d.ctl.as_ref().cloned().unwrap_or_default();
    let j = if d.mode == "exact" {
        let mut m = Map::new();
        m.insert("v".into(), J::from(2));
        m.insert("mode".into(), jstr("exact"));
        m.insert("closed".into(), J::Bool(false));
        m.insert("degree".into(), jnum(d.deg.unwrap_or(f64::NAN)));
        m.insert("ctrl".into(), J::Array(ctl.iter().map(|q| J::Array(vec![jnum(round_d(q[0], 6)), jnum(round_d(q[1], 6))])).collect()));
        m.insert("knots".into(), J::Array(d.knots.iter().map(|k| jnum(round_d(*k, 12))).collect()));
        J::Object(m)
    } else {
        let mut m = Map::new();
        m.insert("v".into(), J::from(1));
        m.insert("mode".into(), jstr(&d.mode));
        m.insert("closed".into(), J::Bool(d.closed));
        m.insert("pts".into(), J::Array(ctl.iter().map(|q| J::Array(vec![jnum(round_d(q[0], 3)), jnum(round_d(q[1], 3))])).collect()));
        J::Object(m)
    };
    row("Spline", "IFCTEXT", P::s(&j.to_string()))
}

/// `drawPath(d)`: the drawn curves from the path.
fn draw_path(d: &mut Drafting) {
    let path = d.path.clone().unwrap_or_default();
    if d.kind == "insul" {
        d.pts = insulation_loops(&path, d.path_closed, d.width, d.ratio);
    } else if d.path_closed {
        let mut v = path.clone();
        if let Some(first) = path.first().copied() {
            v.push(first);
        }
        d.pts = v;
    } else {
        d.pts = path;
    }
}

/// `pathProp(d)`: the Path row (JSON `{ pts, closed }`).
fn path_prop(d: &Drafting) -> Row {
    let pts: Vec<[f64; 2]> = d.path.as_ref().unwrap_or(&Vec::new()).iter().map(|q| [round_d(q[0], 3), round_d(q[1], 3)]).collect();
    let mut m = Map::new();
    m.insert("pts".into(), pts_json(&pts));
    m.insert("closed".into(), J::Bool(d.path_closed));
    row("Path", "IFCTEXT", P::s(&J::Object(m).to_string()))
}

/// `pathRows(d)`: the Path row and what goes along it (Width / Ratio for insul; Piece / Spacing / Fit / Angle / Mirror
/// for repeat).
fn path_rows(d: &Drafting) -> Vec<Row> {
    let mut rows = vec![path_prop(d)];
    if d.kind == "insul" {
        rows.push(row("Width", "IFCREAL", P::Num(round_d(d.width, 3))));
        rows.push(row("Ratio", "IFCREAL", P::Num(round_d(d.ratio, 3))));
    } else {
        rows.push(row("Piece", "IFCLABEL", P::s(d.piece.as_deref().unwrap_or(""))));
        rows.push(row("Spacing", "IFCREAL", P::Num(round_d(d.spacing, 3))));
        rows.push(row("Fit", "IFCBOOLEAN", P::Bool(d.fit)));
        rows.push(row("Angle", "IFCREAL", P::Num(round_d(d.angle, 4))));
        rows.push(row("Mirror", "IFCBOOLEAN", P::Bool(d.mirror)));
    }
    rows
}

/// `placeRows(d)` (MW.706): written only once a region's pattern has been placed; Reset writes zeros.
fn place_rows(d: &Drafting) -> Vec<Row> {
    let o = clean_origin(d.pattern_origin);
    vec![
        row("PatternX", "IFCREAL", P::Num(round_d(o[0], 6))),
        row("PatternY", "IFCREAL", P::Num(round_d(o[1], 6))),
        row("PatternAngle", "IFCREAL", P::Num(round_d(clean_angle(d.pattern_angle), 9))),
    ]
}

/// `bulgeRow(d)` (MW.562 (0.15)): the corners and bulges row.
fn bulge_row(d: &Drafting) -> Vec<Row> {
    match (&d.bulges, &d.corners) {
        (Some(b), Some(c)) => {
            let mut m = Map::new();
            m.insert("c".into(), J::Array(c.iter().map(|q| J::Array(vec![jnum(round_d(q[0], 4)), jnum(round_d(q[1], 4))])).collect()));
            m.insert("b".into(), J::Array(b.iter().map(|v| jnum(round_d(*v, 9))).collect()));
            vec![row("Bulges", "IFCTEXT", P::s(&J::Object(m).to_string()))]
        }
        _ => Vec::new(),
    }
}

// ------------------------------------------------------------------------------------------------------------ writing
/// `angleK(w)`: 180/π when the file's plane angle unit is degrees, else 1 (radians).
fn angle_k(w: &mut W<'_>) -> R<f64> {
    let mut k = 1.0;
    for id in w.ids("IFCCONVERSIONBASEDUNIT") {
        let Some(u) = w.line(id)? else { continue };
        if u.a("UnitType").val().string() == "PLANEANGLEUNIT" && u.a("Name").val().string().to_ascii_lowercase().contains("deg") {
            k = 180.0 / std::f64::consts::PI;
        }
    }
    Ok(k)
}

fn base36(mut n: u32) -> String {
    if n == 0 {
        return "0".into();
    }
    let mut s = String::new();
    while n > 0 {
        let d = n % 36;
        s.push(if d < 10 { (b'0' + d as u8) as char } else { (b'a' + (d - 10) as u8) as char });
        n /= 36;
    }
    s.chars().rev().collect()
}

fn style_stamp(own: &PatPattern) -> u32 {
    let lines: Vec<J> = own.lines.iter().map(pat_line_json).collect();
    let text = J::Array(lines).to_string();
    let mut stamp: u32 = 0;
    for c in text.chars() {
        stamp = (stamp as i32).wrapping_mul(31).wrapping_add(c as i32) as u32;
    }
    stamp
}

/// The fill area style of a pattern at a scale, shared by name (found in the file, else made). A project pattern
/// (MW.658) is one hatching per line family; its style name carries a stamp of its lines.
pub fn fill_style(w: &mut W<'_>, pattern: &str, scale: f64, turn: f64) -> R<Id> {
    let own: Option<PatPattern> = if is_pat_key(pattern) {
        let name = name_of_key(pattern);
        hatch_patterns::read_patterns(w)?.into_iter().find(|p| p.name == name)
    } else {
        None
    };
    let label = if let Some(own) = &own {
        let printable: String = own.name.chars().map(|c| if (' '..='~').contains(&c) { c } else { '?' }).collect();
        format!("pattern {} {}", printable, base36(style_stamp(own)))
    } else {
        pattern.to_string()
    };
    let name = format!(
        "CadCraft drafting: {} x{}{}",
        label,
        js::num_str(round_d(scale, 3)),
        if turn != 0.0 && !turn.is_nan() { format!(" a{}", js::num_str(round_d(turn, 4))) } else { String::new() }
    );
    for id in w.ids("IFCFILLAREASTYLE") {
        if let Some(l) = w.line(id)?
            && l.a("Name").val_str().as_deref() == Some(name.as_str())
        {
            return Ok(id);
        }
    }
    struct Fam {
        angle: f64,
        gap: f64,
    }
    let (solid, families): (bool, Vec<Fam>) = match &own {
        Some(own) => (false, own.lines.iter().map(|l| Fam { angle: l.angle, gap: l.dy.abs() }).collect()),
        None => {
            let p = PATTERNS.iter().find(|p| p.key == pattern).unwrap_or(&PATTERNS[1]);
            (p.solid, p.families.iter().map(|f| Fam { angle: f.angle, gap: f.gap }).collect())
        }
    };
    let mut styles: Vec<JV> = Vec::new();
    if solid {
        let col = w.make("IFCCOLOURRGB", vec![JV::Null, JV::Num(0.35), JV::Num(0.35), JV::Num(0.35)])?;
        styles.push(JV::H(col));
    }
    let k = angle_k(w)?;
    for f in &families {
        let black = w.make("IFCCOLOURRGB", vec![JV::Null, JV::Num(0.0), JV::Num(0.0), JV::Num(0.0)])?;
        let cs = if w.v4 {
            w.make("IFCCURVESTYLE", vec![JV::Null, JV::Null, JV::Null, JV::H(black), JV::Null])?
        } else {
            w.make("IFCCURVESTYLE", vec![JV::Null, JV::Null, JV::Null, JV::H(black)])?
        };
        let dist = w.t("IFCPOSITIVELENGTHMEASURE", P::Num(round_d(w.u(f.gap * scale), 6)));
        let ang = round_d((f.angle + turn) * std::f64::consts::PI / 180.0 * k, 9);
        let h = w.make("IFCFILLAREASTYLEHATCHING", vec![JV::H(cs), dist, JV::Null, JV::Null, JV::Num(ang)])?;
        styles.push(JV::H(h));
    }
    if styles.is_empty() {
        let black = w.make("IFCCOLOURRGB", vec![JV::Null, JV::Num(0.0), JV::Num(0.0), JV::Num(0.0)])?;
        styles.push(JV::H(black));
    }
    let nm = w.l(&name);
    if w.v4 { w.make("IFCFILLAREASTYLE", vec![nm, JV::L(styles), JV::Null]) } else { w.make("IFCFILLAREASTYLE", vec![nm, JV::L(styles)]) }
}

/// `maskStyle(w)` (MW.236): the white fill style of a masking region, shared by name.
fn mask_style(w: &mut W<'_>) -> R<Id> {
    let name = "CadCraft drafting: mask";
    for id in w.ids("IFCFILLAREASTYLE") {
        if let Some(l) = w.line(id)?
            && l.a("Name").val_str().as_deref() == Some(name)
        {
            return Ok(id);
        }
    }
    let white = w.make("IFCCOLOURRGB", vec![JV::Null, JV::Num(1.0), JV::Num(1.0), JV::Num(1.0)])?;
    let styles = vec![JV::H(white)];
    let nm = w.l(name);
    if w.v4 { w.make("IFCFILLAREASTYLE", vec![nm, JV::L(styles), JV::Null]) } else { w.make("IFCFILLAREASTYLE", vec![nm, JV::L(styles)]) }
}

/// `writeShape(w, id, d)`: the annotation's shape for a drafting item (replacing any it had).
fn write_shape(w: &mut W<'_>, id: Id, d: &Drafting) -> R<()> {
    if d.kind == "piece" || d.kind == "repeat" {
        let lines: Vec<Vec<[f64; 2]>> = drafting_pieces::piece_shape(w, d)?.into_iter().filter(|l| l.len() >= 2).take(4000).collect();
        if !lines.is_empty() {
            let mut els = Vec::with_capacity(lines.len());
            for l in &lines {
                els.push(JV::H(w.polyline2(l, false)?));
            }
            let gs = w.make("IFCGEOMETRICCURVESET", vec![JV::L(els)])?;
            let rep = w.rep("foot", "Annotation", "GeometricCurveSet", &[gs])?;
            w.set_shape(id, &[rep])?;
        }
        return Ok(());
    }
    if d.kind == "spline" {
        let Some(c) = &d.curve else { return Err(fail("model.err.dr.short")) };
        let cv = if w.v4 {
            let mut knots: Vec<f64> = Vec::new();
            let mut mults: Vec<f64> = Vec::new();
            for k in &c.knots {
                if let Some(last) = knots.last()
                    && last == k
                {
                    if let Some(m) = mults.last_mut() {
                        *m += 1.0;
                    }
                } else {
                    knots.push(*k);
                    mults.push(1.0);
                }
            }
            let mut handles = Vec::with_capacity(c.ctrl.len());
            for q in &c.ctrl {
                handles.push(JV::H(w.point2mm(q[0], q[1])?));
            }
            w.make(
                "IFCBSPLINECURVEWITHKNOTS",
                vec![
                    JV::Num(c.degree as f64),
                    JV::L(handles),
                    JV::e("UNSPECIFIED"),
                    JV::Bool(d.closed),
                    JV::Bool(false),
                    JV::L(mults.into_iter().map(JV::Num).collect()),
                    JV::L(knots.into_iter().map(JV::Num).collect()),
                    JV::e("UNSPECIFIED"),
                ],
            )?
        } else {
            w.polyline2(&d.pts, d.closed)?
        };
        let gs = w.make("IFCGEOMETRICCURVESET", vec![JV::L(vec![JV::H(cv)])])?;
        let rep = w.rep("foot", "Annotation", "GeometricCurveSet", &[gs])?;
        w.set_shape(id, &[rep])?;
        return Ok(());
    }
    if d.kind == "arc" || d.kind == "circle" {
        let center = d.center.unwrap_or([0.0, 0.0]);
        let r = d.radius;
        let pt = |w: &mut W<'_>, a: f64| -> R<JV> {
            let x = center[0] + r * (a * D2R).cos();
            let y = center[1] + r * (a * D2R).sin();
            Ok(JV::H(w.point2mm(x, y)?))
        };
        let loc = w.point2mm(center[0], center[1])?;
        let ax = w.make("IFCAXIS2PLACEMENT2D", vec![JV::H(loc), JV::Null])?;
        let circ = w.make("IFCCIRCLE", vec![JV::H(ax), JV::Num(round_d(w.u(r), 6))])?;
        let cv = if d.kind == "circle" {
            circ
        } else {
            let t1 = pt(w, d.a0)?;
            let t2 = pt(w, d.a1)?;
            w.make("IFCTRIMMEDCURVE", vec![JV::H(circ), JV::L(vec![t1]), JV::L(vec![t2]), JV::Bool(true), JV::e("CARTESIAN")])?
        };
        let gs = w.make("IFCGEOMETRICCURVESET", vec![JV::L(vec![JV::H(cv)])])?;
        let rep = w.rep("foot", "Annotation", "GeometricCurveSet", &[gs])?;
        w.set_shape(id, &[rep])?;
        return Ok(());
    }
    if d.kind != "lines" && d.kind != "insul" {
        let outer = w.polyline2(&d.pts, true)?;
        let mut inner: Vec<JV> = Vec::new();
        for h in &d.holes {
            inner.push(JV::H(w.polyline2(h, true)?));
        }
        let fa = w.make("IFCANNOTATIONFILLAREA", vec![JV::H(outer), if d.holes.is_empty() { JV::Null } else { JV::L(inner) }])?;
        let sty = if d.kind == "mask" { mask_style(w)? } else { fill_style(w, &d.pattern, d.scale, clean_angle(d.pattern_angle))? };
        w.style_item(fa, sty)?;
        let rep = w.rep("foot", "Annotation", "Annotation2D", &[fa])?;
        w.set_shape(id, &[rep])?;
    } else {
        let pl = w.polyline2(&d.pts, d.kind != "insul" && d.closed)?;
        let gs = w.make("IFCGEOMETRICCURVESET", vec![JV::L(vec![JV::H(pl)])])?;
        let rep = w.rep("foot", "Annotation", "GeometricCurveSet", &[gs])?;
        w.set_shape(id, &[rep])?;
    }
    Ok(())
}

/// `uprightPlace(w, relTo, frame)` (MW.689): where an upright view's item stands, in the view's plane (`frame`
/// `{ o, right }`, plan mm), so another program sees it upright.
fn upright_place(w: &mut W<'_>, rel_to: Option<Id>, frame: &J) -> R<Id> {
    let o = arr_point(frame.get("o")).unwrap_or([0.0, 0.0]);
    let right = arr_point(frame.get("right")).unwrap_or([1.0, 0.0]);
    let (rx, ry) = (right[0], right[1]);
    let k = -(o[0] * rx + o[1] * ry);
    let at = [o[0] + rx * k, o[1] + ry * k];
    let loc = w.point3(round_d(w.u(at[0]), 6), round_d(w.u(at[1]), 6), 0.0)?;
    let zd = w.dir3(round_d(ry, 12), round_d(-rx, 12), 0.0)?;
    let xd = w.dir3(round_d(rx, 12), round_d(ry, 12), 0.0)?;
    let axis = w.make("IFCAXIS2PLACEMENT3D", vec![JV::H(loc), JV::H(zd), JV::H(xd)])?;
    w.make("IFCLOCALPLACEMENT", vec![rel_to.map_or(JV::Null, JV::H), JV::H(axis)])
}

// --------------------------------------------------------------------------------------------------------- the patterns
fn known_pattern(w: &mut W<'_>, key: &str) -> R<bool> {
    if PATTERN_KEYS.contains(&key) {
        return Ok(true);
    }
    if !is_pat_key(key) {
        return Ok(false);
    }
    let name = name_of_key(key);
    Ok(hatch_patterns::read_patterns(w)?.iter().any(|p| p.name == name))
}

fn check(d: &Drafting, w: &mut W<'_>) -> R<()> {
    let fine = d.view.starts_with("drafting:");
    if d.kind == "piece" {
        return Ok(());
    }
    if d.kind == "spline" {
        let len = path_length(&d.pts, d.closed);
        if d.ctl.as_ref().map_or(0, Vec::len) < 2 || too_many(d) || d.curve.is_none() || len < if fine { 1.0 } else { 10.0 } {
            return Err(fail("model.err.dr.short"));
        }
        return Ok(());
    }
    if on_path(&d.kind) {
        let path = d.path.as_deref().unwrap_or(&[]);
        if path.len() < 2 || path_length(path, d.path_closed) < if fine { 1.0 } else { 10.0 } || d.pts.len() < 2 {
            return Err(fail("model.err.dr.short"));
        }
        return Ok(());
    }
    if d.kind == "arc" || d.kind == "circle" {
        if !(d.radius >= if fine { 0.1 } else { 1.0 }) || (d.kind == "arc" && !(d.a1 - d.a0 >= 1.0 && d.a1 - d.a0 <= 360.0 + 1e-9)) {
            return Err(fail("model.err.dr.short"));
        }
        return Ok(());
    }
    if d.kind != "lines" {
        if d.pts.len() < 3 || ring_area(&d.pts).abs() < if fine { 1.0 } else { 100.0 } {
            return Err(fail("model.err.dr.area"));
        }
        if d.kind == "hatch" && !known_pattern(w, &d.pattern)? {
            return Err(fail("model.err.dr.pattern"));
        }
    } else {
        let mut l = 0.0;
        for i in 1..d.pts.len() {
            l += (d.pts[i][0] - d.pts[i - 1][0]).hypot(d.pts[i][1] - d.pts[i - 1][1]);
        }
        if d.pts.len() < 2 || l < if fine { 1.0 } else { 10.0 } {
            return Err(fail("model.err.dr.short"));
        }
    }
    Ok(())
}

/// The body of `addDrafting` inside a writer `w` (so several can share one undo step: `putDrafting`).
pub fn add_drafting_in(w: &mut W<'_>, spec: &J) -> R<Added> {
    let kind = kind_of(&string_of(spec.get("kind")));
    let round_ = kind == "arc" || kind == "circle";
    let mut d = Drafting {
        kind: kind.to_string(),
        view: string_of(spec.get("view")),
        pattern: match spec.get("pattern") {
            Some(v) if jtruthy(Some(v)) => string_of(Some(v)),
            _ => "diagonal".into(),
        },
        scale: scale_of(spec.get("scale")),
        pts: if round_ { Vec::new() } else { clean(spec.get("pts")) },
        closed: (kind != "lines" && kind != "arc" && !on_path(kind)) || (kind == "lines" && jtruthy(spec.get("closed"))),
        holes: norm_rings(spec.get("holes")).iter().map(|h| clean_slice(h)).filter(|h| h.len() >= 3).collect(),
        ..Drafting::default()
    };
    if (kind == "hatch" || kind == "mask")
        && let Some(J::Array(_)) = spec.get("bulges")
        && let Some(J::Array(sp)) = spec.get("pts")
        && d.pts.len() == sp.len()
    {
        let corners = d.pts.clone();
        if let Some(b) = clean_bulges(&corners, spec.get("bulges")) {
            d.pts = bulge_points(&corners, &b);
            d.corners = Some(corners);
            d.bulges = Some(b);
        }
    }
    let mut guid: Option<String> = match spec.get("guid") {
        Some(v) if jtruthy(Some(v)) => Some(string_of(Some(v))),
        _ => None,
    };
    if !is_view_key(&d.view) {
        return Err(fail("model.err.dr.view"));
    }
    let level = string_of(spec.get("level"));
    let Some(st) = w.by_guid(&level)? else { return Err(fail("model.err.nolevel")) };
    if kind == "piece" {
        let x = js_number(spec.get("x"));
        let y = js_number(spec.get("y"));
        let pid = string_of(spec.get("piece"));
        if !piece_id(&pid) || !x.is_finite() || !y.is_finite() {
            return Err(fail("model.err.dr.piece"));
        }
        d.piece = Some(pid);
        d.x = x;
        d.y = y;
        let ang = js_number(spec.get("angle"));
        d.angle = if ang.is_finite() { ang } else { 0.0 };
        d.mirror = jtruthy(spec.get("mirror"));
        d.pts = vec![[x, y], [x, y]];
        if js_number(spec.get("plen")) > 0.0 {
            d.plen = Some(js_number(spec.get("plen")));
        }
    }
    if round_ {
        let c = arr_point(spec.get("center"));
        let r = js_number(spec.get("radius"));
        let a0 = js_number(spec.get("a0"));
        let a1 = if kind == "circle" { 360.0 } else { js_number(spec.get("a1")) };
        let Some(c) = c else { return Err(fail("model.err.dr.short")) };
        if !(r > 0.0) {
            return Err(fail("model.err.dr.short"));
        }
        d.center = Some(c);
        d.radius = r;
        d.a0 = if kind == "circle" {
            0.0
        } else if a0.is_finite() {
            a0
        } else {
            0.0
        };
        d.a1 = if kind == "circle" { 360.0 } else { a1 };
        d.pts = arc_points(c, r, d.a0, d.a1);
        d.closed = kind == "circle";
        if d.closed {
            d.pts.pop();
        }
    }
    if kind == "spline" {
        let asp = spline_spec(
            &string_of(spec.get("mode")),
            spec.get("ctl"),
            jtruthy(spec.get("closed")),
            Some(js_number(spec.get("deg"))),
            spec.get("knots"),
        );
        apply_spline_spec(&mut d, &asp);
        d.curve = None;
        d.pts = Vec::new();
        if d.ctl.as_ref().is_some_and(|c| c.len() >= 2) && !too_many(&d) {
            draw_spline(&mut d);
        }
    }
    if on_path(kind) {
        d.path = Some(clean(spec.get("path")));
        let path_closed = jtruthy(spec.get("pathClosed")) && d.path.as_ref().is_some_and(|p| p.len() > 2);
        d.path_closed = path_closed;
        if let Some(path) = &mut d.path
            && path_closed
            && path.len() > 3
            && (path[0][0] - path[path.len() - 1][0]).hypot(path[0][1] - path[path.len() - 1][1]) < 0.5
        {
            path.pop();
        }
        if kind == "insul" {
            d.width = width_of(js_number(spec.get("width")));
            d.ratio = ratio_of(js_number(spec.get("ratio")));
        } else {
            let pid = string_of(spec.get("piece"));
            if !piece_id(&pid) {
                return Err(fail("model.err.dr.piece"));
            }
            d.piece = Some(pid);
            d.spacing = spacing_of(js_number(spec.get("spacing")));
            d.fit = jtruthy(spec.get("fit"));
            let ang = js_number(spec.get("angle"));
            d.angle = if ang.is_finite() { ang } else { 0.0 };
            d.mirror = jtruthy(spec.get("mirror"));
        }
        if d.path.as_ref().is_some_and(|p| p.len() >= 2) {
            draw_path(&mut d);
        }
    }
    if !round_ && !on_path(kind) && kind != "spline" && d.bulges.is_none() && d.closed && d.pts.len() > 2 {
        let a = d.pts[0];
        let b = d.pts[d.pts.len() - 1];
        if (a[0] - b[0]).hypot(a[1] - b[1]) < 0.5 {
            d.pts.pop();
        }
    }
    if kind != "piece" {
        check(&d, w)?;
    }
    // Above whatever was brought to the front before: only a view that has an order of its own writes one.
    let order_arg = match spec.get("order") {
        Some(v) => {
            let n = js_number(Some(v));
            if n.is_finite() { Some(js::round(n)) } else { None }
        }
        None => None,
    };
    let order = match order_arg {
        Some(o) => o,
        None => {
            let top = read_drafting(w)?.into_iter().filter(|x| x.view == d.view).map(|x| x.order).fold(0.0f64, f64::max);
            if top > 0.0 { top + 1.0 } else { 0.0 }
        }
    };
    d.order = order;
    if kind == "hatch" {
        let ox = js_number(js_idx(spec.get("patternOrigin"), 0));
        let oy = js_number(js_idx(spec.get("patternOrigin"), 1));
        let ang = js_number(spec.get("patternAngle"));
        if let Some(at) = place_of(Some([ox, oy]), ang) {
            d.pattern_origin = Some(at.origin);
            d.pattern_angle = at.angle;
        }
    }
    if guid.is_none() {
        guid = Some(w.guid().val_str().unwrap_or_default());
    }
    let guid = guid.unwrap_or_default();
    let sl = w.must(st)?;
    let rel = sl.a("ObjectPlacement").href();
    let frame = spec.get("frame");
    let place = if is_upright(&d.view) && frame.is_some_and(|f| jtruthy(Some(f))) {
        upright_place(w, rel, frame.unwrap_or(&J::Null))?
    } else {
        w.place_at(rel, 0.0, 0.0, 0.0, 0.0)?
    };
    let name = match kind {
        "hatch" => "Hatch region",
        "mask" => "Masking region",
        "arc" => "Drafting arc",
        "circle" => "Drafting circle",
        "piece" => "Detail piece",
        "insul" => "Insulation line",
        "repeat" => "Repeating detail",
        "spline" => "Drafting spline",
        _ => "Drafting line",
    };
    let mut args = vec![JV::s(&guid), w.owner_history(), w.l(name), JV::Null, w.l(OBJECT_TYPE), JV::H(place), JV::Null];
    if w.x3 {
        args.push(JV::s("USERDEFINED"));
    }
    let id = w.make("IFCANNOTATION", args)?;
    w.note_guid(&guid, id);
    write_shape(w, id, &d)?;
    w.contain(id, st)?;
    let mut rows: Vec<Row> = vec![
        row("View", "IFCLABEL", P::s(&d.view)),
        row("Kind", "IFCLABEL", P::s(kind)),
        row("Pattern", "IFCLABEL", P::s(if kind == "hatch" { &d.pattern } else { "" })),
        row("PatternScale", "IFCREAL", P::Num(if kind == "hatch" { round_d(d.scale, 3) } else { 1.0 })),
    ];
    if kind == "mask" {
        let edge = !matches!(spec.get("edge"), Some(J::Bool(false)));
        rows.push(row("Edge", "IFCBOOLEAN", P::Bool(edge)));
    }
    if kind == "piece" {
        rows.push(row("Piece", "IFCLABEL", P::s(d.piece.as_deref().unwrap_or(""))));
        rows.push(row("X", "IFCREAL", P::Num(round_d(d.x, 3))));
        rows.push(row("Y", "IFCREAL", P::Num(round_d(d.y, 3))));
        rows.push(row("Angle", "IFCREAL", P::Num(round_d(d.angle, 4))));
        rows.push(row("Mirror", "IFCBOOLEAN", P::Bool(d.mirror)));
        if let Some(plen) = d.plen {
            if plen != 0.0 {
                rows.push(row("Length", "IFCREAL", P::Num(round_d(plen, 3))));
            }
        }
    }
    if on_path(kind) {
        rows.extend(path_rows(&d));
    }
    if kind == "spline" {
        rows.push(spline_row(&d));
    }
    let sty = clean_style_opt(spec.get("style"));
    if !sty.is_empty() {
        rows.push(row("LineStyle", "IFCLABEL", P::s(&sty)));
    }
    if order != 0.0 {
        rows.push(row("Order", "IFCINTEGER", P::Num(order)));
    }
    if d.pattern_origin.is_some() {
        rows.extend(place_rows(&d));
    }
    rows.extend(bulge_row(&d));
    w.upsert_pset(id, DRAFT_PSET, &rows)?;
    Ok(Added { id, guid })
}

fn find_all(w: &mut W<'_>, guids: &[String]) -> R<Vec<Drafting>> {
    let set: HashSet<&str> = guids.iter().map(String::as_str).collect();
    let list: Vec<Drafting> = read_drafting(w)?.into_iter().filter(|d| set.contains(d.guid.as_str())).collect();
    if list.is_empty() {
        return Err(fail("model.err.gone"));
    }
    Ok(list)
}

fn jstr_list(v: Option<&J>) -> Vec<String> {
    match v {
        Some(J::Array(a)) => a.iter().map(|x| string_of(Some(x))).collect(),
        _ => Vec::new(),
    }
}

/// `changeDrafting(guids, { pattern, scale, style, width, ratio, spacing, fit, length, end, ctl, closed, angle,
/// mirror, edge, patternOrigin, patternAngle })`: the item's edits, all the 0.14 / 0.16 kinds.
pub fn change_drafting(w: &mut W<'_>, guids: &[String], ch: &J) -> R<Vec<Id>> {
    let list = find_all(w, guids)?;
    if let Some(v) = ch.get("pattern") {
        let key = string_of(Some(v));
        if !known_pattern(w, &key)? {
            return Err(fail("model.err.dr.pattern"));
        }
    }
    let mut ids = Vec::with_capacity(list.len());
    for d in list {
        ids.push(d.id);
        if let Some(sv) = ch.get("style") {
            let sty = clean_style_opt(Some(sv));
            w.upsert_pset(d.id, DRAFT_PSET, &[row("LineStyle", "IFCLABEL", P::s(&sty))])?;
        }
        if on_path(&d.kind) {
            let mut nd = d.clone();
            let has = |k: &str| ch.get(k).is_some();
            if has("width") && d.kind == "insul" {
                nd.width = width_of(js_number(ch.get("width")));
            }
            if has("ratio") && d.kind == "insul" {
                nd.ratio = ratio_of(js_number(ch.get("ratio")));
            }
            if has("spacing") && d.kind == "repeat" {
                nd.spacing = spacing_of(js_number(ch.get("spacing")));
            }
            if has("fit") && d.kind == "repeat" {
                nd.fit = jtruthy(ch.get("fit"));
            }
            if has("angle") && d.kind == "repeat" {
                let v = js_number(ch.get("angle"));
                nd.angle = if v.is_finite() { v } else { 0.0 };
            }
            if has("mirror") && d.kind == "repeat" {
                nd.mirror = jtruthy(ch.get("mirror"));
            }
            if let Some(end) = ch.get("end")
                && matches!(end, J::Array(_))
                && !d.path_closed
            {
                let mut arr: Vec<J> = d.path.as_ref().unwrap_or(&Vec::new()).iter().map(|q| pt_json(*q)).collect();
                if arr.is_empty() {
                    arr.push(end.clone());
                } else {
                    let n = arr.len();
                    arr[n - 1] = end.clone();
                }
                nd.path = Some(clean(Some(&J::Array(arr))));
            }
            if let Some(lv) = ch.get("length")
                && !d.path_closed
            {
                let len = js_number(Some(lv));
                if !(len >= 1.0) {
                    return Err(fail("model.err.dr.short"));
                }
                nd.path = Some(set_length(d.path.as_ref().unwrap_or(&Vec::new()), len));
            }
            draw_path(&mut nd);
            check(&nd, w)?;
            write_shape(w, d.id, &nd)?;
            w.upsert_pset(d.id, DRAFT_PSET, &path_rows(&nd))?;
            continue;
        }
        if d.kind == "spline" {
            if ch.get("ctl").is_none() && (ch.get("closed").is_none() || d.mode == "exact") {
                continue;
            }
            let ctl_j = if let Some(c) = ch.get("ctl") { c.clone() } else { pts_json(d.ctl.as_deref().unwrap_or(&[])) };
            let closed = if let Some(c) = ch.get("closed") { jtruthy(Some(c)) } else { d.closed };
            let sspec = spline_spec(&d.mode, Some(&ctl_j), closed, d.deg, Some(&J::Array(d.knots.iter().map(|k| jnum(*k)).collect())));
            let mut nd = d.clone();
            apply_spline_spec(&mut nd, &sspec);
            nd.curve = None;
            nd.pts = Vec::new();
            if nd.ctl.as_ref().is_some_and(|c| c.len() >= 2) && !too_many(&nd) {
                draw_spline(&mut nd);
            }
            check(&nd, w)?;
            write_shape(w, d.id, &nd)?;
            w.upsert_pset(d.id, DRAFT_PSET, &[spline_row(&nd)])?;
            continue;
        }
        if d.kind == "piece" && (ch.get("angle").is_some() || ch.get("mirror").is_some()) {
            let mut nd = d.clone();
            if let Some(a) = ch.get("angle") {
                let v = js_number(Some(a));
                nd.angle = if v.is_finite() { v } else { d.angle };
            }
            if let Some(m) = ch.get("mirror") {
                nd.mirror = jtruthy(Some(m));
            }
            write_shape(w, d.id, &nd)?;
            w.upsert_pset(
                d.id,
                DRAFT_PSET,
                &[row("Angle", "IFCREAL", P::Num(round_d(nd.angle, 4))), row("Mirror", "IFCBOOLEAN", P::Bool(nd.mirror))],
            )?;
        }
        if d.kind == "mask"
            && let Some(e) = ch.get("edge")
        {
            w.upsert_pset(d.id, DRAFT_PSET, &[row("Edge", "IFCBOOLEAN", P::Bool(jtruthy(Some(e))))])?;
        }
        if d.kind != "hatch" {
            continue;
        }
        let pattern = match ch.get("pattern") {
            Some(v) if jtruthy(Some(v)) => string_of(Some(v)),
            Some(J::Null) | None => d.pattern.clone(),
            Some(v) => string_of(Some(v)),
        };
        let scale = if ch.get("scale").is_some() { scale_of(ch.get("scale")) } else { d.scale };
        let mut nd = Drafting { pattern, scale, ..d.clone() };
        // MW.706: the start point (either number alone too) and the angle of the pattern
        let moved = ch.get("patternOrigin").is_some() || ch.get("patternAngle").is_some();
        if moved {
            let was = clean_origin(d.pattern_origin);
            if let Some(to) = ch.get("patternOrigin") {
                let pick = |i: usize| -> f64 {
                    match js_idx(Some(to), i) {
                        None | Some(J::Null) => was[i],
                        Some(v) => js_number(Some(v)),
                    }
                };
                nd.pattern_origin = Some([pick(0), pick(1)]);
            }
            if let Some(a) = ch.get("patternAngle") {
                nd.pattern_angle = js_number(Some(a));
            }
            let origin = nd.pattern_origin.unwrap_or(was);
            let angle_ok = nd.pattern_angle.is_finite();
            if !origin[0].is_finite() || !origin[1].is_finite() || !angle_ok {
                return Err(fail("model.err.length"));
            }
            nd.pattern_origin = Some(clean_origin(Some(origin)));
            nd.pattern_angle = clean_angle(nd.pattern_angle);
        }
        write_shape(w, d.id, &nd)?;
        let mut rows = vec![row("Pattern", "IFCLABEL", P::s(&nd.pattern)), row("PatternScale", "IFCREAL", P::Num(round_d(nd.scale, 3)))];
        if moved {
            rows.extend(place_rows(&nd));
        }
        w.upsert_pset(d.id, DRAFT_PSET, &rows)?;
    }
    Ok(ids)
}

/// `orderDrafting(guids, 'front' | 'back')`: send drafting items to the back or bring them to the front of their own
/// view, keeping their order among themselves.
pub fn order_drafting(w: &mut W<'_>, guids: &[String], to: &str) -> R<Vec<Id>> {
    let list = find_all(w, guids)?;
    let all = read_drafting(w)?;
    let mut views: Vec<String> = Vec::new();
    for d in &list {
        if !views.iter().any(|v| v == &d.view) {
            views.push(d.view.clone());
        }
    }
    for view in views {
        let mine: Vec<&Drafting> = list.iter().filter(|d| d.view == view).collect();
        let others: Vec<&Drafting> = all.iter().filter(|d| d.view == view && !mine.iter().any(|m| m.id == d.id)).collect();
        let edge = others.iter().fold(0.0f64, |m, d| if to == "back" { m.min(d.order) } else { m.max(d.order) });
        let first = if to == "back" { edge - mine.len() as f64 } else { edge + 1.0 };
        for (i, d) in mine.iter().enumerate() {
            w.upsert_pset(d.id, DRAFT_PSET, &[row("Order", "IFCINTEGER", P::Num(first + i as f64))])?;
        }
    }
    Ok(list.iter().map(|d| d.id).collect())
}

/// `moveDrafting(guids, dx, dy)`: move the items by (dx, dy) in plan mm.
pub fn move_drafting(w: &mut W<'_>, guids: &[String], dx: f64, dy: f64) -> R<Vec<Id>> {
    if !dx.is_finite() || !dy.is_finite() {
        return Err(fail("model.err.length"));
    }
    let list = find_all(w, guids)?;
    let mv = |pts: &[[f64; 2]]| pts.iter().map(|[x, y]| [x + dx, y + dy]).collect::<Vec<_>>();
    for d in &list {
        if on_path(&d.kind) {
            let mut nd = d.clone();
            nd.path = Some(mv(d.path.as_ref().unwrap_or(&Vec::new())));
            draw_path(&mut nd);
            write_shape(w, d.id, &nd)?;
            w.upsert_pset(d.id, DRAFT_PSET, &[path_prop(&nd)])?;
        } else if d.kind == "spline" {
            let mut nd = d.clone();
            nd.ctl = Some(mv(d.ctl.as_ref().unwrap_or(&Vec::new())));
            draw_spline(&mut nd);
            write_shape(w, d.id, &nd)?;
            w.upsert_pset(d.id, DRAFT_PSET, &[spline_row(&nd)])?;
        } else if d.kind == "piece" {
            let mut nd = d.clone();
            nd.x = d.x + dx;
            nd.y = d.y + dy;
            nd.pts = mv(&d.pts);
            write_shape(w, d.id, &nd)?;
            w.upsert_pset(
                d.id,
                DRAFT_PSET,
                &[row("X", "IFCREAL", P::Num(round_d(nd.x, 3))), row("Y", "IFCREAL", P::Num(round_d(nd.y, 3)))],
            )?;
        } else {
            let mut nd = d.clone();
            nd.pts = mv(&d.pts);
            nd.holes = d.holes.iter().map(|h| mv(h)).collect();
            if let Some(c) = d.center {
                nd.center = Some([c[0] + dx, c[1] + dy]);
            }
            if let Some(c) = &d.corners {
                nd.corners = Some(mv(c));
            }
            write_shape(w, d.id, &nd)?;
            if d.bulges.is_some() {
                w.upsert_pset(d.id, DRAFT_PSET, &bulge_row(&nd))?;
            }
            if let Some(o) = d.pattern_origin {
                nd.pattern_origin = Some([o[0] + dx, o[1] + dy]);
                w.upsert_pset(d.id, DRAFT_PSET, &place_rows(&nd))?;
            }
        }
    }
    Ok(list.iter().map(|d| d.id).collect())
}

/// `removeDrafting(guids)`: delete the items (one undo step at the caller).
pub fn remove_drafting(w: &mut W<'_>, guids: &[String]) -> R<()> {
    let set: HashSet<&str> = guids.iter().map(String::as_str).collect();
    let list: Vec<Id> = read_drafting(w)?.into_iter().filter(|d| set.contains(d.guid.as_str())).map(|d| d.id).collect();
    if !list.is_empty() {
        w.drop_product(&list)?;
    }
    Ok(())
}

/// Inside another op: every drafting item drawn in one of these views goes (a callout deleted) → how many.
pub fn remove_drafting_in_views(w: &mut W<'_>, views: &HashSet<String>) -> R<usize> {
    let list: Vec<Id> = read_drafting(w)?.into_iter().filter(|d| views.contains(&d.view)).map(|d| d.id).collect();
    let n = list.len();
    if !list.is_empty() {
        w.drop_product(&list)?;
    }
    Ok(n)
}

// ---------------------------------------------------------------------------------------------------------- transforms
/// The copy target of `xformDraftingIn` (`copy = { guid, level }`).
#[derive(Clone, Debug)]
pub struct CopySpec {
    pub guid: String,
    pub level: String,
}

fn p_to_json(v: &P) -> J {
    match v {
        P::Undef => J::Null,
        P::Null => J::Null,
        P::Bool(b) => J::Bool(*b),
        P::Num(n) => jnum(*n),
        P::Str(s) => J::String(s.lossy().into_owned()),
        P::Arr(a) => J::Array(a.iter().map(p_to_json).collect()),
        P::Obj => J::Null,
    }
}

fn draft_spec(nd: &Drafting, d: &Drafting, copy: &CopySpec) -> J {
    let mut m = Map::new();
    m.insert("kind".into(), jstr(&nd.kind));
    m.insert("view".into(), jstr(&nd.view));
    m.insert("level".into(), jstr(&copy.level));
    m.insert("guid".into(), jstr(&copy.guid));
    if d.bulges.is_some() && nd.corners.is_some() {
        m.insert("pts".into(), pts_json(nd.corners.as_deref().unwrap_or(&[])));
        m.insert("bulges".into(), nums_json(d.bulges.as_deref().unwrap_or(&[])));
    } else {
        m.insert("pts".into(), pts_json(&nd.pts));
    }
    m.insert("closed".into(), J::Bool(nd.closed));
    m.insert("holes".into(), rings_json(&nd.holes));
    m.insert("pattern".into(), jstr(&nd.pattern));
    m.insert("scale".into(), jnum(nd.scale));
    m.insert("style".into(), nd.style.as_ref().map_or(J::Null, |s| jstr(s)));
    m.insert("edge".into(), J::Bool(nd.edge));
    m.insert("order".into(), jnum(nd.order));
    if let Some(c) = nd.center {
        m.insert("center".into(), pt_json(c));
        m.insert("radius".into(), jnum(nd.radius));
        m.insert("a0".into(), jnum(nd.a0));
        m.insert("a1".into(), jnum(nd.a1));
    }
    if let Some(ctl) = &nd.ctl {
        m.insert("ctl".into(), pts_json(ctl));
        m.insert("mode".into(), jstr(&nd.mode));
        if let Some(deg) = nd.deg {
            m.insert("deg".into(), jnum(deg));
        }
        if nd.mode == "exact" {
            m.insert("knots".into(), nums_json(&nd.knots));
        }
    }
    if let Some(path) = &nd.path {
        m.insert("path".into(), pts_json(path));
        m.insert("pathClosed".into(), J::Bool(nd.path_closed));
        if nd.kind == "insul" {
            m.insert("width".into(), jnum(nd.width));
            m.insert("ratio".into(), jnum(nd.ratio));
        } else {
            m.insert("piece".into(), jstr(nd.piece.as_deref().unwrap_or("")));
            m.insert("fit".into(), J::Bool(nd.fit));
            m.insert("angle".into(), jnum(nd.angle));
            m.insert("mirror".into(), J::Bool(nd.mirror));
        }
    }
    if nd.kind == "piece" {
        m.insert("piece".into(), jstr(nd.piece.as_deref().unwrap_or("")));
        m.insert("x".into(), jnum(nd.x));
        m.insert("y".into(), jnum(nd.y));
        m.insert("angle".into(), jnum(nd.angle));
        m.insert("mirror".into(), J::Bool(nd.mirror));
    }
    m.insert("spacing".into(), jnum(d.spacing));
    if let Some(plen) = d.plen {
        m.insert("plen".into(), jnum(plen));
    }
    if let Some(o) = nd.pattern_origin {
        m.insert("patternOrigin".into(), pt_json(o));
        m.insert("patternAngle".into(), jnum(nd.pattern_angle));
    }
    J::Object(m)
}

/// MW.612: inside the Scale op: item `d` (from readDrafting) where f (scaling about a point) puts it: outlines, holes,
/// centres, radii and paths scale; a detail piece moves and keeps its size; pattern, insulation width and repeat spacing
/// stay. `copy` makes a new item instead. → the id.
pub fn xform_drafting_in(w: &mut W<'_>, d: &Drafting, f: &dyn Fn([f64; 2]) -> [f64; 2], k: f64, copy: Option<CopySpec>) -> R<Id> {
    let map = |pts: &[[f64; 2]]| pts.iter().map(|q| f(*q)).collect::<Vec<_>>();
    let mut nd = d.clone();
    nd.pts = map(&d.pts);
    nd.holes = d.holes.iter().map(|h| map(h)).collect();
    if let Some(c) = d.center {
        nd.center = Some(f(c));
        nd.radius = d.radius * k;
    }
    if let Some(ctl) = &d.ctl {
        nd.ctl = Some(map(ctl));
    }
    if let Some(c) = &d.corners {
        let corners = map(c);
        nd.corners = Some(corners.clone());
        if d.bulges.is_some() && copy.is_none() {
            nd.pts = bulge_points(&corners, d.bulges.as_deref().unwrap_or(&[]));
        }
    }
    if let Some(path) = &d.path {
        nd.path = Some(map(path));
    }
    if let Some(o) = d.pattern_origin {
        nd.pattern_origin = Some(f(o));
    }
    if d.kind == "piece" {
        let q = f([d.x, d.y]);
        nd.x = q[0];
        nd.y = q[1];
        nd.pts = vec![q, q];
    }
    if let Some(cp) = copy {
        let spec = draft_spec(&nd, d, &cp);
        return Ok(add_drafting_in(w, &spec)?.id);
    }
    if let Some(c) = nd.center {
        nd.pts = if d.kind == "circle" {
            let mut p = arc_points(c, nd.radius, 0.0, 360.0);
            p.pop();
            p
        } else {
            arc_points(c, nd.radius, d.a0, d.a1)
        };
    }
    if on_path(&d.kind) {
        draw_path(&mut nd);
    }
    if d.kind == "spline" {
        nd.curve = None;
        draw_spline(&mut nd);
    }
    check(&nd, w)?;
    write_shape(w, d.id, &nd)?;
    if on_path(&d.kind) {
        w.upsert_pset(d.id, DRAFT_PSET, &[path_prop(&nd)])?;
    } else if d.kind == "spline" {
        w.upsert_pset(d.id, DRAFT_PSET, &[spline_row(&nd)])?;
    } else if d.kind == "piece" {
        w.upsert_pset(d.id, DRAFT_PSET, &[row("X", "IFCREAL", P::Num(round_d(nd.x, 3))), row("Y", "IFCREAL", P::Num(round_d(nd.y, 3)))])?;
    } else if d.bulges.is_some() {
        w.upsert_pset(d.id, DRAFT_PSET, &bulge_row(&nd))?;
    }
    Ok(d.id)
}

/// MW.660: inside another op: a drafting polyline `d` (from readDrafting) takes new points (Trim / extend). → its ids.
pub fn set_line_points_in(w: &mut W<'_>, d: &Drafting, pts: &J) -> R<Vec<Id>> {
    let mut nd = d.clone();
    nd.pts = clean(Some(pts));
    check(&nd, w)?;
    write_shape(w, d.id, &nd)?;
    Ok(vec![d.id])
}

// ------------------------------------------------------------------------------------------------------- cutting (MW.717)
/// MW.717: the property sets of `from` (all but the drafting one, which each piece writes itself) given to `to` as well.
fn copy_sets(w: &mut W<'_>, from: Id, to: Id) -> R<()> {
    fn jv_to_p(v: &JV) -> P {
        match v {
            JV::Null | JV::Derived | JV::H(_) => P::Null,
            JV::Bool(b) => P::Bool(*b),
            JV::Num(n) => P::Num(*n),
            JV::Str(s) => P::Str(s.clone()),
            JV::T(tv) => tv.v.clone(),
            JV::L(a) => P::Arr(a.iter().map(jv_to_p).collect()),
        }
    }
    let defs = w.defs(from)?;
    for (def, _rel) in defs {
        let Some(ps) = w.line(def)? else { continue };
        let name = ps.a("Name").val_str().unwrap_or_default();
        if name.is_empty() || name == DRAFT_PSET {
            continue;
        }
        if !ps.get("HasProperties").is_some_and(|v| v.truthy()) {
            continue;
        }
        let mut rows: Vec<Row> = Vec::new();
        for h in ps.a("HasProperties").hrefs() {
            let Some(x) = w.line(h)? else { continue };
            if !x.a("Name").truthy() || !x.get("NominalValue").is_some_and(|v| v.truthy()) {
                continue;
            }
            let n = x.a("Name").val().string();
            let nv = x.a("NominalValue");
            let ty = match &nv {
                JV::T(tv) => tv.name.as_deref().unwrap_or("IFCLABEL").to_uppercase(),
                _ => "IFCLABEL".into(),
            };
            let val = match &nv {
                JV::T(tv) => tv.v.clone(),
                JV::Bool(b) => P::Bool(*b),
                JV::Num(n) => P::Num(*n),
                JV::Str(s) => P::Str(s.clone()),
                _ => P::Null,
            };
            rows.push(row(&n, &ty, val));
        }
        if !rows.is_empty() {
            w.upsert_pset(to, &name, &rows)?;
        }
    }
    Ok(())
}

fn parse_piece_curve(pc: &J) -> Option<(Vec<[f64; 2]>, Option<f64>, Vec<f64>)> {
    let c = pc.get("curve")?;
    let ctrl: Vec<[f64; 2]> = match c.get("ctrl") {
        Some(J::Array(a)) => a.iter().map(|q| [js_number(js_idx(Some(q), 0)), js_number(js_idx(Some(q), 1))]).collect(),
        _ => return None,
    };
    let knots: Vec<f64> = match c.get("knots") {
        Some(J::Array(a)) => a.iter().map(|k| js_number(Some(k))).collect(),
        _ => Vec::new(),
    };
    Some((ctrl, Some(js_number(c.get("degree"))), knots))
}

/// MW.717: the drafting spline or polyline `guid` is cut into `pieces`, one undo step (Trim and Break; drafting-cut.js
/// makes the pieces). A piece is `{ curve }` (a spline, kept 'exact') or `{ pts }` (a polyline).
pub fn cut_drafting(w: &mut W<'_>, guid: &str, pieces: &J) -> R<Vec<Id>> {
    let d = find_all(w, &[guid.to_string()])?.into_iter().next().ok_or_else(|| fail("model.err.gone"))?;
    let is_array = matches!(pieces, J::Array(a) if !a.is_empty());
    if !(d.kind == "spline" || d.kind == "lines") || is_upright(&d.view) || !is_array {
        return Err(fail("model.err.gone"));
    }
    crate::pin_core::pin_guard(w, d.id).map_err(|e| key_err(&e.key))?;
    let Some(st) = d.storey else { return Err(fail("model.err.gone")) };
    let level = w.line(st)?.and_then(|l| l.a("GlobalId").val_str()).unwrap_or_default();
    let J::Array(piece_list) = pieces else { return Err(fail("model.err.gone")) };
    let mut nds: Vec<Drafting> = Vec::with_capacity(piece_list.len());
    for pc in piece_list {
        if d.kind == "lines" {
            let mut nd = d.clone();
            nd.pts = clean(pc.get("pts"));
            nd.closed = false;
            nds.push(nd);
        } else {
            let Some((ctrl, deg, knots)) = parse_piece_curve(pc) else { return Err(fail("model.err.dr.short")) };
            let mut nd = d.clone();
            nd.mode = "exact".into();
            nd.closed = false;
            nd.deg = deg;
            nd.ctl = Some(ctrl);
            nd.knots = knots;
            nd.curve = None;
            nd.pts = Vec::new();
            if !draw_spline(&mut nd) {
                return Err(fail("model.err.dr.short"));
            }
            nds.push(nd);
        }
    }
    if nds.iter().any(|nd| nd.pts.len() < 2) {
        return Err(fail("model.err.dr.short"));
    }
    let mut ids = vec![d.id];
    write_shape(w, d.id, &nds[0])?;
    if d.kind == "spline" {
        w.upsert_pset(d.id, DRAFT_PSET, &[spline_row(&nds[0])])?;
    }
    for nd in &nds[1..] {
        // the order is the original's, so a piece stays where the curve was drawn among the masking regions
        let mut sp = Map::new();
        sp.insert("kind".into(), jstr(&d.kind));
        sp.insert("view".into(), jstr(&d.view));
        sp.insert("level".into(), jstr(&level));
        if let Some(sty) = &d.style {
            sp.insert("style".into(), jstr(sty));
        }
        sp.insert("order".into(), jnum(d.order));
        if d.kind == "lines" {
            sp.insert("pts".into(), pts_json(&nd.pts));
        } else {
            sp.insert("mode".into(), jstr("exact"));
            sp.insert("ctl".into(), pts_json(nd.ctl.as_deref().unwrap_or(&[])));
            sp.insert("deg".into(), jnum(nd.deg.unwrap_or(f64::NAN)));
            sp.insert("knots".into(), nums_json(&nd.knots));
        }
        let r = add_drafting_in(w, &J::Object(sp))?;
        copy_sets(w, d.id, r.id)?;
        ids.push(r.id);
    }
    Ok(ids)
}

/// MW.660: each spline among `guids` becomes a polyline of straight pieces no longer than `spacing`, in its place.
pub fn spline_to_polyline(w: &mut W<'_>, guids: &[String], spacing: f64) -> R<Vec<Id>> {
    let list: Vec<Drafting> = find_all(w, guids)?.into_iter().filter(|d| d.kind == "spline").collect();
    if list.is_empty() {
        return Err(fail("model.err.gone"));
    }
    let mut out_ids: Vec<Id> = Vec::new();
    let so = w.storey_of()?;
    let mut drop_ids: Vec<Id> = Vec::new();
    for d in &list {
        let pts = if spacing >= 1.0 { d.curve.as_ref().and_then(|c| curve_pieces(c, spacing)) } else { None };
        let Some(pts) = pts else { return Err(fail("model.err.dr.pieces")) };
        let st = so.get(&cc_io_ifc::model::id_key(d.id)).copied();
        let level = match st {
            Some(st) => w.line(st)?.and_then(|l| l.a("GlobalId").val_str()).unwrap_or_default(),
            None => String::new(),
        };
        let mut sp = Map::new();
        sp.insert("kind".into(), jstr("lines"));
        sp.insert("pts".into(), pts_json(&pts));
        sp.insert("closed".into(), J::Bool(d.closed));
        sp.insert("view".into(), jstr(&d.view));
        sp.insert("level".into(), jstr(&level));
        if let Some(sty) = &d.style {
            sp.insert("style".into(), jstr(sty));
        }
        sp.insert("order".into(), jnum(d.order));
        let r = add_drafting_in(w, &J::Object(sp))?;
        out_ids.push(r.id);
        drop_ids.push(d.id);
    }
    w.drop_product(&drop_ids)?;
    Ok(out_ids)
}

// ---------------------------------------------------------------------------------------------------------- the hatching
fn in_rings(x: f64, y: f64, rings: &[Vec<[f64; 2]>]) -> bool {
    let mut inside = false;
    for p in rings {
        let n = p.len();
        if n == 0 {
            continue;
        }
        let mut j = n - 1;
        for i in 0..n {
            let (xi, yi) = (p[i][0], p[i][1]);
            let (xj, yj) = (p[j][0], p[j][1]);
            if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                inside = !inside;
            }
            j = i;
        }
    }
    inside
}

/// `clipSegment(rings, a, b)`: the pieces of a–b inside the rings (even-odd).
pub fn clip_segment(rings: &[Vec<[f64; 2]>], a: [f64; 2], b: [f64; 2]) -> Vec<[[f64; 2]; 2]> {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let mut ts: Vec<f64> = vec![0.0, 1.0];
    for p in rings {
        let n = p.len();
        if n == 0 {
            continue;
        }
        for i in 0..n {
            let c = p[i];
            let d = p[(i + 1) % n];
            let ex = d[0] - c[0];
            let ey = d[1] - c[1];
            let den = dx * ey - dy * ex;
            if den.abs() < 1e-12 {
                continue;
            }
            let t = ((c[0] - a[0]) * ey - (c[1] - a[1]) * ex) / den;
            let u = ((c[0] - a[0]) * dy - (c[1] - a[1]) * dx) / den;
            if t > 0.0 && t < 1.0 && u >= 0.0 && u <= 1.0 {
                ts.push(t);
            }
        }
    }
    ts.sort_by(|m, n| m.partial_cmp(n).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<[[f64; 2]; 2]> = Vec::new();
    for i in 0..ts.len().saturating_sub(1) {
        let t0 = ts[i];
        let t1 = ts[i + 1];
        if t1 - t0 < 1e-9 {
            continue;
        }
        let tm = (t0 + t1) / 2.0;
        if !in_rings(a[0] + dx * tm, a[1] + dy * tm, rings) {
            continue;
        }
        let p0 = [a[0] + dx * t0, a[1] + dy * t0];
        let p1 = [a[0] + dx * t1, a[1] + dy * t1];
        match out.last_mut() {
            Some(last) if (last[1][0] - p0[0]).hypot(last[1][1] - p0[1]) < 1e-6 => last[1] = p1,
            _ => out.push([p0, p1]),
        }
    }
    out
}

/// A pattern's strokes inside a region (flattened `[x1, y1, x2, y2, …]`), anchored at the plan's origin. `scale`
/// multiplies its spacing; a scale too fine for the region is made coarser.
pub fn hatch_segments(outer: &[[f64; 2]], holes: &[Vec<[f64; 2]>], pattern: &str, scale: f64) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    let Some(p) = PATTERNS.iter().find(|p| p.key == pattern) else { return out };
    if p.solid || outer.len() < 3 {
        return out;
    }
    let mut rings: Vec<Vec<[f64; 2]>> = Vec::with_capacity(1 + holes.len());
    rings.push(outer.to_vec());
    rings.extend(holes.iter().cloned());
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for [x, y] in outer {
        x0 = js::min(x0, *x);
        x1 = js::max(x1, *x);
        y0 = js::min(y0, *y);
        y1 = js::max(y1, *y);
    }
    let diag = (x1 - x0).hypot(y1 - y0);
    let diag = if diag != 0.0 && !diag.is_nan() { diag } else { 1.0 };
    let mut k = scale_of_num(scale);
    // How many strokes it would take; too many → coarser (the drawing stays readable and the page responsive).
    let est = |kk: f64| -> f64 {
        let mut n = 0.0;
        for f in p.families {
            n += diag / (f.gap * kk) * (1.0 + f.group.len() as f64);
        }
        if p.dots {
            let s = p.spacing * kk * 2.5;
            n += (x1 - x0) * (y1 - y0) / (s * s);
        }
        if p.zigzag {
            let s = p.spacing * kk;
            n += (x1 - x0) * (y1 - y0) / (s * s) * 2.0;
        }
        n
    };
    let mut guard = 0;
    while est(k) > MAX_STROKES && guard < 1000 {
        k *= 2.0;
        guard += 1;
    }
    let push = |out: &mut Vec<f64>, a: [f64; 2], b: [f64; 2]| {
        for [q, r] in clip_segment(&rings, a, b) {
            out.push(q[0]);
            out.push(q[1]);
            out.push(r[0]);
            out.push(r[1]);
        }
    };
    for f in p.families {
        let r = f.angle * std::f64::consts::PI / 180.0;
        let d = [r.cos(), r.sin()];
        let n = [-d[1], d[0]];
        let gap = f.gap * k;
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        let ns: Vec<f64> = corners.iter().map(|c| c[0] * n[0] + c[1] * n[1]).collect();
        let ds: Vec<f64> = corners.iter().map(|c| c[0] * d[0] + c[1] * d[1]).collect();
        let lo = |a: &[f64]| a.iter().fold(f64::INFINITY, |m, v| js::min(m, *v));
        let hi = |a: &[f64]| a.iter().fold(f64::NEG_INFINITY, |m, v| js::max(m, *v));
        let nmin = lo(&ns);
        let nmax = hi(&ns);
        let dmin = lo(&ds) - 1.0;
        let dmax = hi(&ds) + 1.0;
        let mut offs: Vec<f64> = vec![0.0];
        offs.extend(f.group.iter().map(|o| o * k));
        let last_off = offs.last().copied().unwrap_or(0.0);
        if !(gap > 0.0) {
            continue;
        }
        let mut c = ((nmin - last_off) / gap).floor() * gap;
        let mut g = 0;
        while c <= nmax && g < 1_000_000 {
            for o in &offs {
                let m = c + o;
                if m < nmin || m > nmax {
                    continue;
                }
                push(&mut out, [n[0] * m + d[0] * dmin, n[1] * m + d[1] * dmin], [n[0] * m + d[0] * dmax, n[1] * m + d[1] * dmax]);
            }
            c += gap;
            g += 1;
        }
    }
    if p.dots {
        // concrete: dots (very short strokes) on a staggered grid, nudged by a fixed hash so they do not read as a grid
        let s = p.spacing * k * 2.5;
        let dot = p.spacing * k * 0.08;
        if s > 0.0 && s.is_finite() {
            let mut gy = (y0 / s).floor();
            let mut gy_guard = 0;
            while gy * s <= y1 && gy_guard < 1_000_000 {
                let mut gx = (x0 / s).floor() - 1.0;
                let mut gx_guard = 0;
                while gx * s <= x1 && gx_guard < 1_000_000 {
                    let h = ((gx * 12.9898 + gy * 78.233).sin() * 43758.5453).abs() % 1.0;
                    let h2 = ((gx * 39.346 + gy * 11.135).sin() * 24634.6345).abs() % 1.0;
                    let x = gx * s + if gy % 2.0 != 0.0 { s / 2.0 } else { 0.0 } + (h - 0.5) * s * 0.6;
                    let y = gy * s + (h2 - 0.5) * s * 0.6;
                    if in_rings(x, y, &rings) {
                        out.push(x - dot / 2.0);
                        out.push(y);
                        out.push(x + dot / 2.0);
                        out.push(y);
                    }
                    gx += 1.0;
                    gx_guard += 1;
                }
                gy += 1.0;
                gy_guard += 1;
            }
        }
    }
    if p.zigzag {
        // insulation: rows of zigzag, each row as high as one zag
        let h = p.spacing * k;
        let step = h * 0.6;
        if h > 0.0 && step > 0.0 && h.is_finite() && step.is_finite() {
            let mut ry = (y0 / h).floor() * h;
            let mut ry_guard = 0;
            while ry < y1 && ry_guard < 1_000_000 {
                let mut x = (x0 / step).floor() * step;
                let mut x_guard = 0;
                while x < x1 && x_guard < 1_000_000 {
                    push(&mut out, [x, ry], [x + step / 2.0, ry + h]);
                    push(&mut out, [x + step / 2.0, ry + h], [x + step, ry]);
                    x += step;
                    x_guard += 1;
                }
                ry += h;
                ry_guard += 1;
            }
        }
    }
    out
}

/// `outsideSegment(rings, a, b)`: the pieces of a–b that are outside the rings (the other half of clipSegment).
pub fn outside_segment(rings: &[Vec<[f64; 2]>], a: [f64; 2], b: [f64; 2]) -> Vec<[[f64; 2]; 2]> {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len2 = dx * dx + dy * dy;
    if !(len2 > 0.0) {
        return Vec::new();
    }
    let t_of = |p: [f64; 2]| ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2;
    let at = |t: f64| [a[0] + dx * t, a[1] + dy * t];
    let mut out = Vec::new();
    let mut from = 0.0f64;
    for [p, q] in clip_segment(rings, a, b) {
        let t0 = t_of(p);
        if t0 - from > 1e-9 {
            out.push([at(from), at(t0)]);
        }
        from = js::max(from, t_of(q));
    }
    if 1.0 - from > 1e-9 {
        out.push([at(from), b]);
    }
    out
}

/// One line family of a pattern as a placed hatch writes it (DWG / DXF): `x`, `y` its base point, `dx` / `dy` along
/// and across the line.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternLine {
    pub angle: f64,
    pub x: f64,
    pub y: f64,
    pub dx: f64,
    pub dy: f64,
    pub dashes: Vec<f64>,
}

/// `patternFamilies(d)` (MW.706): a region's pattern as line families at its scale, not yet placed; None where it is
/// not one (dots, zigzags, solid; a damaged record).
pub fn pattern_families(d: &Drafting) -> Option<Vec<PatternLine>> {
    let k = scale_of_num(d.scale);
    if is_pat_key(&d.pattern) {
        return d.pat_lines.as_ref().map(|lines| {
            lines
                .iter()
                .map(|f| PatternLine {
                    angle: f.angle,
                    x: f.x * k,
                    y: f.y * k,
                    dx: f.dx * k,
                    dy: f.dy * k,
                    dashes: f.dashes.iter().map(|v| v * k).collect(),
                })
                .collect()
        });
    }
    let p = PATTERNS.iter().find(|p| p.key == d.pattern)?;
    if p.solid || p.dots || p.zigzag {
        return None;
    }
    let mut out = Vec::new();
    for f in p.families {
        let r = f.angle * std::f64::consts::PI / 180.0;
        let mut offs: Vec<f64> = vec![0.0];
        offs.extend(f.group.iter().copied());
        for o in offs {
            out.push(PatternLine { angle: f.angle, x: -r.sin() * o * k, y: r.cos() * o * k, dx: 0.0, dy: f.gap * k, dashes: Vec::new() });
        }
    }
    Some(out)
}

fn family_json(f: &FamilyLine) -> J {
    let mut m = Map::new();
    m.insert("angle".into(), jnum(f.angle));
    m.insert("x".into(), jnum(f.x));
    m.insert("y".into(), jnum(f.y));
    m.insert("dx".into(), jnum(f.dx));
    m.insert("dy".into(), jnum(f.dy));
    m.insert("dashes".into(), nums_json(&f.dashes));
    J::Object(m)
}

/// The plan scene's item for one drafting item (`draftingItem(d, key)`).
pub fn drafting_item(d: &Drafting, key: J) -> J {
    let mapped_kind =
        if d.kind == "arc" || d.kind == "circle" || d.kind == "spline" || on_path(&d.kind) { "lines" } else { d.kind.as_str() };
    let mut it = Map::new();
    it.insert("key".into(), key);
    it.insert("guid".into(), jstr(&d.guid));
    it.insert("kind".into(), jstr(mapped_kind));
    it.insert("lines".into(), J::Array(vec![pts_json(&d.pts)]));
    it.insert("closed".into(), J::Bool(d.closed));
    it.insert("rings".into(), J::Null);
    it.insert("solid".into(), J::Bool(false));
    it.insert("segs".into(), J::Array(vec![]));
    if let Some(c) = d.center {
        let mut arc = Map::new();
        arc.insert("c".into(), pt_json(c));
        arc.insert("r".into(), jnum(d.radius));
        arc.insert("a0".into(), jnum(d.a0 * D2R));
        arc.insert("a1".into(), jnum(d.a1 * D2R));
        it.insert("arc".into(), J::Object(arc));
    }
    if d.kind == "spline" {
        let ctl = d.ctl.clone().unwrap_or_default();
        let c = d.curve.clone().or_else(|| spline_curve(&d.mode, &ctl, d.closed, None, None));
        if let Some(c) = c {
            let fit: Vec<[f64; 2]> = if d.mode == "through" {
                if d.closed {
                    let mut v = ctl.clone();
                    if let Some(first) = ctl.first().copied() {
                        v.push(first);
                    }
                    v
                } else {
                    ctl.clone()
                }
            } else {
                Vec::new()
            };
            let mut sp = Map::new();
            sp.insert("degree".into(), jnum(c.degree as f64));
            sp.insert("knots".into(), nums_json(&c.knots));
            sp.insert("ctrl".into(), pts_json(&c.ctrl));
            sp.insert("closed".into(), J::Bool(d.closed));
            sp.insert("fit".into(), pts_json(&fit));
            it.insert("spline".into(), J::Object(sp));
        }
    }
    if d.kind == "mask" {
        let mut rings: Vec<Vec<[f64; 2]>> = Vec::with_capacity(1 + d.holes.len());
        rings.push(d.pts.clone());
        rings.extend(d.holes.iter().cloned());
        it.insert("mask".into(), J::Bool(true));
        it.insert("rings".into(), rings_json(&rings));
        it.insert("lines".into(), rings_json(&rings));
        it.insert("noEdge".into(), J::Bool(!d.edge));
        if let Some(b) = &d.bulges {
            let mut ae = Map::new();
            ae.insert("corners".into(), pts_json(d.corners.as_deref().unwrap_or(&[])));
            ae.insert("bulges".into(), nums_json(b));
            it.insert("arcEdge".into(), J::Object(ae));
        }
    }
    if d.kind == "hatch" {
        let mut rings: Vec<Vec<[f64; 2]>> = Vec::with_capacity(1 + d.holes.len());
        rings.push(d.pts.clone());
        rings.extend(d.holes.iter().cloned());
        let solid = d.pattern == "solid";
        let at = if solid { None } else { place_of(d.pattern_origin, d.pattern_angle) };
        let segs = if solid {
            Vec::new()
        } else {
            in_frame(&d.pts, &d.holes, at, |outer, holes| match &d.pat_lines {
                Some(lines) => pat_segments(outer, holes, lines, d.scale),
                None => {
                    let pat = if is_pat_key(&d.pattern) { "diagonal" } else { d.pattern.as_str() };
                    hatch_segments(outer, holes, pat, d.scale)
                }
            })
        };
        it.insert("rings".into(), rings_json(&rings));
        if let Some(b) = &d.bulges {
            let mut ae = Map::new();
            ae.insert("corners".into(), pts_json(d.corners.as_deref().unwrap_or(&[])));
            ae.insert("bulges".into(), nums_json(b));
            it.insert("arcEdge".into(), J::Object(ae));
        }
        it.insert("lines".into(), rings_json(&rings));
        it.insert("solid".into(), J::Bool(solid));
        it.insert("segs".into(), nums_json(&segs));
        if let Some(at) = at {
            let mut pm = Map::new();
            pm.insert("origin".into(), pt_json(at.origin));
            pm.insert("angle".into(), jnum(at.angle));
            it.insert("placed".into(), J::Object(pm));
        }
        if let Some(lines) = if solid { None } else { pattern_families(d) } {
            let fams: Vec<FamilyLine> =
                lines.iter().map(|f| FamilyLine { angle: f.angle, x: f.x, y: f.y, dx: f.dx, dy: f.dy, dashes: f.dashes.clone() }).collect();
            let (origin, angle, use_placed) = match at {
                Some(at) => (at.origin, at.angle, true),
                None => ([0.0, 0.0], 0.0, false),
            };
            let out_fams = if use_placed { placed_families(&fams, at) } else { fams };
            let mut pm = Map::new();
            pm.insert("origin".into(), pt_json(origin));
            pm.insert("angle".into(), jnum(angle));
            pm.insert("scale".into(), jnum(scale_of_num(d.scale)));
            let fam_name = if is_pat_key(&d.pattern) { name_of_key(&d.pattern) } else { d.pattern.clone() };
            pm.insert("name".into(), jstr(&fam_name));
            pm.insert("families".into(), J::Array(out_fams.iter().map(family_json).collect()));
            it.insert(if use_placed { "place" } else { "plain" }.into(), J::Object(pm));
        }
    }
    J::Object(it)
}

/// Item i of a view's items with what the masking regions after it cover cut away (the item itself when none do).
pub fn outside_masks(items: &[J], i: usize) -> J {
    let Some(d) = items.get(i) else { return J::Null };
    let mut masks: Vec<Vec<Vec<[f64; 2]>>> = Vec::new();
    for k in (i + 1)..items.len() {
        if jtruthy(items[k].get("mask"))
            && let Some(J::Array(rings)) = items[k].get("rings")
        {
            masks.push(rings.iter().map(norm_pts).collect());
        }
    }
    if masks.is_empty() {
        return d.clone();
    }
    let closed = jtruthy(d.get("closed"));
    let lines: Vec<Vec<[f64; 2]>> = match d.get("lines") {
        Some(J::Array(a)) => a.iter().map(norm_pts).collect(),
        _ => Vec::new(),
    };
    let mut segs: Vec<[[f64; 2]; 2]> = Vec::new();
    for l in &lines {
        if l.is_empty() {
            continue;
        }
        let count = l.len() + usize::from(closed);
        for j in 0..count.saturating_sub(1) {
            segs.push([l[j], l[(j + 1) % l.len()]]);
        }
    }
    let mut strokes: Vec<[[f64; 2]; 2]> = Vec::new();
    if let Some(J::Array(a)) = d.get("segs") {
        let mut j = 0usize;
        while j + 3 < a.len() {
            strokes.push([[js_number(a.get(j)), js_number(a.get(j + 1))], [js_number(a.get(j + 2)), js_number(a.get(j + 3))]]);
            j += 4;
        }
    }
    // MW.562: an arc or circle that no masking region touches stays whole (the DXF then gets its true ARC / CIRCLE)
    let is_arc = d.get("arc").is_some_and(|v| jtruthy(Some(v))) || d.get("spline").is_some_and(|v| jtruthy(Some(v)));
    if is_arc && !masks.iter().any(|rings| segs.iter().any(|[a, b]| !clip_segment(rings, *a, *b).is_empty())) {
        return d.clone();
    }
    for rings in &masks {
        segs = segs.iter().flat_map(|[a, b]| outside_segment(rings, *a, *b)).collect();
        strokes = strokes.iter().flat_map(|[a, b]| outside_segment(rings, *a, *b)).collect();
    }
    let mut out = match d {
        J::Object(m) => m.clone(),
        _ => return d.clone(),
    };
    out.insert(
        "lines".into(),
        J::Array(
            segs.iter()
                .map(|[a, b]| J::Array(vec![J::Array(vec![jnum(a[0]), jnum(a[1])]), J::Array(vec![jnum(b[0]), jnum(b[1])])]))
                .collect(),
        ),
    );
    out.insert("closed".into(), J::Bool(false));
    let mut flat = Vec::new();
    for [a, b] in &strokes {
        flat.push(a[0]);
        flat.push(a[1]);
        flat.push(b[0]);
        flat.push(b[1]);
    }
    out.insert("segs".into(), nums_json(&flat));
    J::Object(out)
}

// ------------------------------------------------------------------------------------------------------ putDrafting
/// The result of `putDrafting`: the ids made and how many of the tag's old items went.
#[derive(Clone, Debug, PartialEq)]
pub struct PutResult {
    pub id: Option<Id>,
    pub ids: Vec<Id>,
    pub removed: usize,
}

/// Drafting items put for an owner `tag` (an add-on's drawing): the items it put before go and these are drawn, one undo
/// step. `items = [{ level (GlobalId), view? ('plan:<level>' by default), kind, pts, closed, holes, pattern, scale, ... }]`.
pub fn put_drafting(w: &mut W<'_>, tag: &J, items: &J) -> R<PutResult> {
    let raw = string_of(Some(tag));
    let t: String = raw.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '_' || *c == '-').take(40).collect();
    if t.is_empty() {
        return Err(JsErr("putDrafting: a tag".into()));
    }
    let list: Vec<J> = match items {
        J::Array(a) => a.iter().take(4000).cloned().collect(),
        _ => Vec::new(),
    };
    let mut old = Vec::new();
    for d in read_drafting(w)? {
        let read = w.read_pset(d.id, TAG_PSET)?;
        let matches = match read.as_ref().and_then(|ps| ps.get("Tag")) {
            Some(P::Str(s)) => s.lossy().as_ref() == t.as_str(),
            _ => false,
        };
        if matches {
            old.push(d.id);
        }
    }
    if !old.is_empty() {
        w.drop_product(&old)?;
    }
    let mut ids: Vec<Id> = Vec::new();
    for spec in &list {
        let level = string_of(spec.get("level"));
        let view = match spec.get("view") {
            Some(v) if jtruthy(Some(v)) => string_of(Some(v)),
            _ => format!("plan:{level}"),
        };
        let mut sp = match spec {
            J::Object(m) => m.clone(),
            _ => Map::new(),
        };
        sp.insert("view".into(), jstr(&view));
        let r = add_drafting_in(w, &J::Object(sp))?;
        w.upsert_pset(r.id, TAG_PSET, &[row("Tag", "IFCLABEL", P::s(&t))])?;
        ids.push(r.id);
    }
    Ok(PutResult { id: ids.first().copied(), ids, removed: old.len() })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::draw::editor::Editor;

    fn oracle() -> J {
        serde_json::from_str(include_str!("drafting_oracle.json")).expect("oracle json")
    }

    fn house() -> Editor {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc"))
            .expect("sample house");
        Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).expect("open house")
    }

    /// `same` with a tolerance on every number (coordinates, rounded measures and trig results are compared with
    /// 1e-6; the JS and the Rust use the same arithmetic order).
    fn close(a: &J, b: &J, tol: f64) -> bool {
        match (a, b) {
            (J::Number(x), J::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap_or(f64::NAN), y.as_f64().unwrap_or(f64::NAN));
                (x - y).abs() <= tol || (x.is_nan() && y.is_nan())
            }
            (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(u, v)| close(u, v, tol)),
            (J::Object(x), J::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| close(v, w, tol))),
            _ => a == b,
        }
    }

    fn p_to_json(p: &P) -> J {
        match p {
            P::Bool(b) => J::Bool(*b),
            P::Num(n) => jnum(*n),
            P::Str(s) => J::String(s.lossy().into_owned()),
            P::Null | P::Undef | P::Obj => J::Null,
            P::Arr(a) => J::Array(a.iter().map(p_to_json).collect()),
        }
    }

    fn row_of(v: &J) -> Row {
        let a = v.as_array().expect("row");
        let name = a[0].as_str().unwrap_or_default().to_string();
        let ty = a[1].as_str().unwrap_or_default().to_string();
        let val = match &a[2] {
            J::Bool(b) => P::Bool(*b),
            J::Number(n) => P::Num(n.as_f64().unwrap_or(f64::NAN)),
            J::String(s) => P::s(s),
            _ => P::Null,
        };
        (name, ty, val)
    }

    fn poly_points(w: &W<'_>, id: Id) -> R<J> {
        let Some(pl) = w.line(id)? else { return Ok(J::Array(vec![])) };
        let mut out = Vec::new();
        for ph in pl.a("Points").hrefs() {
            let Some(p) = w.line(ph)? else { continue };
            let coords: Vec<f64> = match p.a("Coordinates") {
                JV::L(l) => l.iter().map(|v| v.val().number()).collect(),
                _ => Vec::new(),
            };
            out.push(J::Array(coords.iter().map(|x| jnum(*x)).collect()));
        }
        Ok(J::Array(out))
    }

    fn style_of(w: &mut W<'_>, item_id: Id) -> R<J> {
        for sid in w.ids("IFCSTYLEDITEM") {
            let Some(st) = w.line(sid)? else { continue };
            if st.a("Item").href() != Some(item_id) {
                continue;
            }
            let style_id = st.a("Styles").hrefs().into_iter().next();
            let Some(fs) = (match style_id {
                Some(x) => w.line(x)?,
                None => None,
            }) else {
                continue;
            };
            let mut names: Vec<J> = Vec::new();
            for h in fs.a("FillStyles").hrefs() {
                let Some(f) = w.line(h)? else { continue };
                if f.up.eq_ignore_ascii_case("IFCCOLOURRGB") {
                    names.push(json!({
                        "class": "IfcColourRgb",
                        "rgb": [f.a("Red").val().number(), f.a("Green").val().number(), f.a("Blue").val().number()],
                    }));
                } else if f.up.eq_ignore_ascii_case("IFCFILLAREASTYLEHATCHING") {
                    let cs = match f.a("HatchLineAppearance").href() {
                        Some(x) => w.line(x)?,
                        None => None,
                    };
                    let col = match cs.as_ref().and_then(|c| c.a("CurveColour").href()) {
                        Some(x) => w.line(x)?,
                        None => None,
                    };
                    names.push(json!({
                        "class": "IfcFillAreaStyleHatching",
                        "gap": f.a("StartOfNextHatchLine").val().number(),
                        "angle": f.a("HatchLineAngle").val().number(),
                        "curveStyle": cs.as_ref().map(|c| c.up.to_string()),
                        "colour": col.as_ref().map(|c| json!([c.a("Red").val().number(), c.a("Green").val().number(), c.a("Blue").val().number()])),
                    }));
                } else {
                    names.push(json!({ "class": f.up.to_string() }));
                }
            }
            return Ok(json!({
                "class": fs.up.to_string(),
                "name": fs.a("Name").val_str(),
                "fills": names,
            }));
        }
        Ok(J::Null)
    }

    /// The IFC structure of every annotation, in creation order, as plain data (what the Node mock's summary gives).
    fn summary(w: &mut W<'_>) -> R<J> {
        let mut anns: Vec<Id> = w.ids("IFCANNOTATION");
        anns.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut out = Vec::new();
        for id in anns {
            let Some(a) = w.line(id)? else { continue };
            let shape = match a.a("Representation").href() {
                Some(r) => w.line(r)?,
                None => None,
            };
            let mut reps = Vec::new();
            if let Some(shape) = shape {
                for rh in shape.a("Representations").hrefs() {
                    let Some(r) = w.line(rh)? else { continue };
                    let mut items = Vec::new();
                    for ih in r.a("Items").hrefs() {
                        let Some(it) = w.line(ih)? else { continue };
                        if it.up.eq_ignore_ascii_case("IFCANNOTATIONFILLAREA") {
                            let outer = match it.a("OuterBoundary").href() {
                                Some(x) => poly_points(w, x)?,
                                None => J::Array(vec![]),
                            };
                            let mut inner = Vec::new();
                            for h in it.a("InnerBoundaries").hrefs() {
                                inner.push(poly_points(w, h)?);
                            }
                            let style = style_of(w, ih)?;
                            items.push(json!({
                                "class": "IfcAnnotationFillArea",
                                "outer": outer,
                                "inner": inner,
                                "style": style,
                            }));
                        } else if it.up.eq_ignore_ascii_case("IFCGEOMETRICCURVESET") {
                            let mut els = Vec::new();
                            for eh in it.a("Elements").hrefs() {
                                let Some(el) = w.line(eh)? else { continue };
                                let poly = el.up.eq_ignore_ascii_case("IFCPOLYLINE");
                                els.push(json!({
                                    "class": el.up.to_string(),
                                    "pts": if poly { poly_points(w, eh)? } else { J::Null },
                                }));
                            }
                            items.push(json!({ "class": "IfcGeometricCurveSet", "elements": els }));
                        } else {
                            items.push(json!({ "class": it.up.to_string() }));
                        }
                    }
                    reps.push(json!({
                        "ident": r.a("RepresentationIdentifier").val_str().unwrap_or_default(),
                        "type": r.a("RepresentationType").val_str().unwrap_or_default(),
                        "items": items,
                    }));
                }
            }
            let mut psets = Map::new();
            if let Some(ps) = w.read_pset(id, DRAFT_PSET)? {
                let mut m = Map::new();
                for (k, v) in ps {
                    m.insert(k, p_to_json(&v));
                }
                psets.insert(DRAFT_PSET.into(), J::Object(m));
            }
            out.push(json!({
                "name": a.a("Name").val_str(),
                "objectType": a.a("ObjectType").val_str(),
                "reps": reps,
                "psets": J::Object(psets),
            }));
        }
        Ok(J::Array(out))
    }

    #[test]
    fn drafting_tables_and_geometry_match_the_js_oracle() {
        let o = oracle();
        // the six patterns and their keys
        let pats: Vec<J> = PATTERNS
            .iter()
            .map(|p| {
                let mut m = Map::new();
                m.insert("key".into(), jstr(p.key));
                if p.solid {
                    m.insert("solid".into(), J::Bool(true));
                }
                m.insert(
                    "families".into(),
                    J::Array(
                        p.families
                            .iter()
                            .map(|f| {
                                let mut fm = Map::new();
                                fm.insert("angle".into(), jnum(f.angle));
                                fm.insert("gap".into(), jnum(f.gap));
                                if !f.group.is_empty() {
                                    fm.insert("group".into(), J::Array(f.group.iter().map(|x| jnum(*x)).collect()));
                                }
                                J::Object(fm)
                            })
                            .collect(),
                    ),
                );
                if p.dots {
                    m.insert("dots".into(), jnum(p.spacing));
                }
                if p.zigzag {
                    m.insert("zigzag".into(), jnum(p.spacing));
                }
                J::Object(m)
            })
            .collect();
        assert_eq!(J::Array(pats), o["patterns"]);
        assert_eq!(J::Array(PATTERN_KEYS.iter().map(|k| jstr(k)).collect()), o["patternKeys"]);
        // view keys
        for k in [
            "plan:1bd_suKfXByuMVx9rEZsAP",
            "rcp:1bd_suKfXByuMVx9rEZsAP",
            "callout:callout-7",
            "drafting:drafting-2",
            "elevation:north",
            "elevation:east",
            "elevation:south",
            "elevation:west",
            "section:1bd_suKfXByuMVx9rEZsAP",
        ] {
            assert!(is_view_key(k), "valid view key {k}");
        }
        for k in ["plan:bad", "plan:1bd_suKfXByuMVx9rEZsA", "elevation:up", "drafting:drafting-x", "callout:7", ""] {
            assert!(!is_view_key(k), "invalid view key {k}");
        }
        // clipSegment
        for c in o["clip"].as_array().unwrap() {
            let rings: Vec<Vec<[f64; 2]>> = c["rings"].as_array().unwrap().iter().map(|r| norm_pts(r)).collect();
            let a = [c["a"][0].as_f64().unwrap(), c["a"][1].as_f64().unwrap()];
            let b = [c["b"][0].as_f64().unwrap(), c["b"][1].as_f64().unwrap()];
            let got: Vec<J> = clip_segment(&rings, a, b)
                .iter()
                .map(|[p, q]| J::Array(vec![J::Array(vec![jnum(p[0]), jnum(p[1])]), J::Array(vec![jnum(q[0]), jnum(q[1])])]))
                .collect();
            let got = J::Array(got);
            assert!(close(&got, &c["out"], 1e-9), "clipSegment {c}: got {got}");
        }
        // hatchSegments
        for c in o["hatch"].as_array().unwrap() {
            let outer = norm_pts(&c["outer"]);
            let holes: Vec<Vec<[f64; 2]>> = c["holes"].as_array().unwrap().iter().map(|h| norm_pts(h)).collect();
            let pattern = c["pattern"].as_str().unwrap();
            let scale = c["scale"].as_f64().unwrap();
            let got = J::Array(hatch_segments(&outer, &holes, pattern, scale).into_iter().map(jnum).collect());
            assert!(close(&got, &c["out"], 1e-6), "hatchSegments {c}: got {got}");
        }
    }

    #[test]
    fn drafting_operations_match_the_js_oracle_on_the_house() {
        let o = oracle();
        for case in o["ops"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let mut ed = house();
            let mut w = W::new(&mut ed.api).expect("writer");
            w.begin();
            let level = w.by_guid("1bd_suKfXByuMVx9rEZsAP").expect("by guid").expect("level");
            let steps = case["steps"].as_array().unwrap();
            // expected error per step
            let mut expected: HashMap<usize, String> = HashMap::new();
            for e in case["errors"].as_array().unwrap() {
                expected.insert(e["step"].as_u64().unwrap() as usize, e["error"].as_str().unwrap().to_string());
            }
            for (i, step) in steps.iter().enumerate() {
                let op = step["op"].as_str().unwrap();
                let r: R<Option<Id>> = match op {
                    "add" => add_drafting_in(&mut w, &step["spec"]).map(|a| Some(a.id)),
                    "change" => {
                        let guids = jstr_list(step.get("guids"));
                        change_drafting(&mut w, &guids, &step["ch"]).map(|ids| ids.first().copied())
                    }
                    "move" => {
                        let guids = jstr_list(step.get("guids"));
                        // Number.isFinite(x) does not coerce: only a finite JSON number passes.
                        let dx = match step.get("dx") {
                            Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
                            _ => f64::NAN,
                        };
                        let dy = match step.get("dy") {
                            Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
                            _ => f64::NAN,
                        };
                        // the JS arguments are numbers; null is Number(null) = 0, and a missing one is NaN.
                        move_drafting(&mut w, &guids, dx, dy).map(|ids| ids.first().copied())
                    }
                    "order" => {
                        let guids = jstr_list(step.get("guids"));
                        order_drafting(&mut w, &guids, step["to"].as_str().unwrap_or("front")).map(|ids| ids.first().copied())
                    }
                    "remove" => {
                        let guids = jstr_list(step.get("guids"));
                        remove_drafting(&mut w, &guids).map(|_| None)
                    }
                    "removeViews" => {
                        let views: HashSet<String> = jstr_list(step.get("views")).into_iter().collect();
                        remove_drafting_in_views(&mut w, &views).map(|_| None)
                    }
                    "pset" => {
                        let guid = step["guid"].as_str().unwrap();
                        let id = read_drafting(&mut w)
                            .expect("read")
                            .into_iter()
                            .find(|d| d.guid == guid)
                            .map(|d| d.id)
                            .expect("annotation by guid");
                        let rows: Vec<Row> = step["rows"].as_array().unwrap().iter().map(row_of).collect();
                        w.upsert_pset(id, DRAFT_PSET, &rows).map(|x| Some(x))
                    }
                    "unshape" => {
                        let guid = step["guid"].as_str().unwrap();
                        let id = read_drafting(&mut w)
                            .expect("read")
                            .into_iter()
                            .find(|d| d.guid == guid)
                            .map(|d| d.id)
                            .expect("annotation by guid");
                        let mut l = w.touch(id).expect("touch");
                        l.set("Representation", JV::Null);
                        w.write(&mut l).map(|_| None)
                    }
                    other => panic!("unknown op {other}"),
                };
                match (r, expected.get(&i)) {
                    (Ok(_), Some(want)) => panic!("{name} step {i} ({op}): expected refusal {want}, it succeeded"),
                    (Err(e), None) => panic!("{name} step {i} ({op}): unexpected refusal {}: {e:?}", e.0),
                    (Err(e), Some(want)) => assert_eq!(&e.0, want, "{name} step {i} ({op})"),
                    (Ok(_), None) => {}
                }
            }
            // read items
            let read = read_drafting(&mut w).unwrap_or_default();
            let read_json = J::Array(read.iter().map(|d| d.to_json(Some(level))).collect());
            assert!(close(&read_json, &case["read"], 1e-6), "{name}: readDrafting\n got {read_json}\nwant {}", case["read"]);
            // the written IFC structure
            let got_summary = summary(&mut w).unwrap_or(J::Null);
            assert!(close(&got_summary, &case["summary"], 1e-6), "{name}: IFC summary\n got {got_summary}\nwant {}", case["summary"]);
            assert_eq!(w.ids("IFCFILLAREASTYLE").len() as u64, case["styleCount"].as_u64().unwrap(), "{name}: fill style count");
            if let Some(items) = case.get("draftItems") {
                for (i, want) in items.as_array().unwrap().iter().enumerate() {
                    let got = drafting_item(&read[i], J::from(i as i64));
                    assert!(close(&got, want, 1e-6), "{name}: draftingItem {i}\n got {got}\nwant {want}");
                }
            }
        }
    }

    // ---- BIM-006: drafting 2/2 oracle (Node v26 from the 0.16.0 app) ----

    fn oracle2() -> J {
        serde_json::from_str(include_str!("drafting2_oracle.json")).expect("oracle2 json")
    }

    fn curve_opt_json(c: &Option<Curve>) -> J {
        match c {
            Some(c) => curve_json(c),
            None => J::Null,
        }
    }

    fn pat_json(p: &crate::hatch_patterns::PatPattern) -> J {
        let mut m = Map::new();
        m.insert("name".into(), jstr(&p.name));
        m.insert("description".into(), jstr(&p.description));
        m.insert("lines".into(), J::Array(p.lines.iter().map(pat_line_json).collect()));
        J::Object(m)
    }

    fn pat_lines_of(v: &J) -> Vec<crate::hatch_patterns::PatLine> {
        match v {
            J::Array(a) => a
                .iter()
                .map(|l| crate::hatch_patterns::PatLine {
                    angle: js_number(l.get("angle")),
                    x: js_number(l.get("x")),
                    y: js_number(l.get("y")),
                    dx: js_number(l.get("dx")),
                    dy: js_number(l.get("dy")),
                    dashes: match l.get("dashes") {
                        Some(J::Array(d)) => d.iter().map(|x| js_number(Some(x))).collect(),
                        _ => Vec::new(),
                    },
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn pt2(v: &J) -> [f64; 2] {
        [js_number(v.get(0)), js_number(v.get(1))]
    }

    fn place_of_json(v: Option<&J>) -> Option<Place> {
        let v = v?;
        if v.is_null() {
            return None;
        }
        let origin = arr_point(v.get("origin"))?;
        let angle = js_number(v.get("angle"));
        Some(Place { origin, angle })
    }

    fn arc_json(a: &Option<ArcSpec>) -> J {
        match a {
            Some(a) => {
                let mut m = Map::new();
                m.insert("c".into(), pt_json(a.c));
                m.insert("r".into(), jnum(a.r));
                m.insert("a0".into(), jnum(a.a0));
                m.insert("a1".into(), jnum(a.a1));
                J::Object(m)
            }
            None => J::Null,
        }
    }

    fn pure_piece() -> crate::drafting_pieces::Piece {
        use crate::drafting_pieces::{Piece, PieceItem, Stretch};
        let mut lines = PieceItem { kind: "lines".into(), ..Default::default() };
        lines.pts = Some(vec![[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]]);
        lines.closed = true;
        let mut arc = PieceItem { kind: "arc".into(), ..Default::default() };
        arc.center = Some([50.0, 25.0]);
        arc.radius = 20.0;
        arc.a0 = 0.0;
        arc.a1 = 180.0;
        let mut circle = PieceItem { kind: "circle".into(), ..Default::default() };
        circle.center = Some([20.0, 30.0]);
        circle.radius = 5.0;
        circle.a0 = 0.0;
        circle.a1 = 360.0;
        let mut spline = PieceItem { kind: "spline".into(), ..Default::default() };
        spline.mode = "control".into();
        spline.closed = false;
        spline.ctl = Some(vec![[0.0, 0.0], [50.0, 80.0], [100.0, 0.0]]);
        let mut hatch = PieceItem { kind: "hatch".into(), ..Default::default() };
        hatch.pts = Some(vec![[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [0.0, 20.0]]);
        hatch.pattern = "cross".into();
        hatch.scale = 1.5;
        let mut mask = PieceItem { kind: "mask".into(), ..Default::default() };
        mask.pts = Some(vec![[0.0, 0.0], [30.0, 0.0], [30.0, 30.0], [0.0, 30.0]]);
        mask.edge = false;
        Piece {
            id: "piece-1".into(),
            name: "P".into(),
            base: [10.0, 20.0],
            items: vec![lines, arc, circle, spline, hatch, mask],
            stretch: Some(Stretch { line: [[50.0, 0.0], [50.0, 100.0]] }),
        }
    }

    #[test]
    fn drafting2_geometry_matches_the_js_oracle() {
        use crate::drafting_pieces::{PieceItem, Place as PPlace, expand_piece, length_to, stretch_of};
        use crate::drafting_spline::span_mids;
        use crate::hatch_patterns::{
            clean_pattern, from_pat, is_pat_key, name_of_key, pat_key, pat_scale, pat_segments, swatch_svg, to_pat,
        };
        let o = oracle2();
        // paths
        for c in o["path"]["length"].as_array().unwrap() {
            let pts = norm_pts(&c["pts"]);
            assert!(close(&jnum(path_length(&pts, c["closed"].as_bool().unwrap())), &c["out"], 1e-9), "pathLength {c}");
        }
        for c in o["path"]["pointAt"].as_array().unwrap() {
            let pts = norm_pts(&c["pts"]);
            let (p, dir) = crate::drafting_path::point_at(&pts, c["s"].as_f64().unwrap(), c["closed"].as_bool().unwrap());
            let got = serde_json::json!({ "p": pt_json(p), "dir": pt_json(dir) });
            assert!(close(&got, &c["out"], 1e-9), "pointAt {c}: got {got}");
        }
        for c in o["path"]["roundCorners"].as_array().unwrap() {
            let pts = norm_pts(&c["pts"]);
            let got = pts_json(&crate::drafting_path::round_corners(&pts, c["closed"].as_bool().unwrap(), c["r"].as_f64().unwrap()));
            assert!(close(&got, &c["out"], 1e-9), "roundCorners {c}");
        }
        for c in o["path"]["insulationLoops"].as_array().unwrap() {
            let pts = norm_pts(&c["pts"]);
            let got = pts_json(&insulation_loops(
                &pts,
                c["closed"].as_bool().unwrap(),
                c["width"].as_f64().unwrap(),
                c["ratio"].as_f64().unwrap(),
            ));
            assert!(close(&got, &c["out"], 1e-9), "insulationLoops {c}");
        }
        for c in o["path"]["repeatPlaces"].as_array().unwrap() {
            let pts = norm_pts(&c["pts"]);
            let places = repeat_places(
                &pts,
                c["closed"].as_bool().unwrap(),
                c["spacing"].as_f64().unwrap(),
                c["fit"].as_bool().unwrap(),
                c["angle"].as_f64().unwrap(),
            );
            let got: Vec<J> = places.iter().map(|q| serde_json::json!({"x": jnum(q.x), "y": jnum(q.y), "angle": jnum(q.angle)})).collect();
            assert!(close(&J::Array(got), &c["out"], 1e-6), "repeatPlaces {c}");
        }
        for c in o["path"]["setLength"].as_array().unwrap() {
            let pts = norm_pts(&c["pts"]);
            let got = pts_json(&set_length(&pts, c["len"].as_f64().unwrap()));
            assert!(close(&got, &c["out"], 1e-9), "setLength {c}");
        }
        // splines
        for c in o["spline"]["splineCurve"].as_array().unwrap() {
            let pts = norm_pts(&c["pts"]);
            let closed = c["closed"].as_bool().unwrap();
            let curve = spline_curve(c["mode"].as_str().unwrap(), &pts, closed, None, None);
            assert!(close(&curve_opt_json(&curve), &c["curve"], 1e-9), "splineCurve {c}");
            let Some(curve) = curve else { continue };
            let (lo, hi) = (curve.knots[curve.degree], curve.knots[curve.ctrl.len()]);
            let evals: Vec<J> =
                [0.0, 0.25, 0.5, 0.75, 1.0].iter().map(|f| pt_json(drafting_spline::eval_curve(&curve, lo + (hi - lo) * f))).collect();
            assert!(close(&J::Array(evals), &c["evals"], 1e-6), "evalCurve {c}");
            let s = sample_curve(&curve, 0.1);
            let got = serde_json::json!({"pts": pts_json(&s.pts), "us": nums_json(&s.us)});
            assert!(close(&got, &c["sample"], 1e-9), "sampleCurve {c}");
            let s2 = sample_curve(&curve, 2.0);
            let got2 = serde_json::json!({"pts": pts_json(&s2.pts), "us": nums_json(&s2.us)});
            assert!(close(&got2, &c["sampleCoarse"], 1e-9), "sampleCurve coarse {c}");
            let pieces = curve_pieces(&curve, 50.0);
            let pj = match pieces {
                Some(p) => pts_json(&p),
                None => J::Null,
            };
            assert!(close(&pj, &c["pieces"], 1e-6), "curvePieces {c}");
            let mids: Vec<J> = span_mids(c["mode"].as_str().unwrap(), &pts, closed)
                .into_iter()
                .map(|(p, after)| serde_json::json!({"p": pt_json(p), "after": after}))
                .collect();
            assert!(close(&J::Array(mids), &c["mids"], 1e-6), "spanMids {c}");
        }
        for c in o["spline"]["exactCurve"].as_array().unwrap() {
            let ctrl: Vec<[f64; 2]> = match &c["ctrl"] {
                J::Array(a) => a
                    .iter()
                    .map(|q| {
                        let p = pt2(q);
                        if p[0].is_finite() && p[1].is_finite() { p } else { [f64::NAN, f64::NAN] }
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let knots: Vec<f64> = match &c["knots"] {
                J::Array(a) => a.iter().map(|x| js_number(Some(x))).collect(),
                _ => Vec::new(),
            };
            let got = curve_opt_json(&exact_curve(js_number(c.get("degree")), &ctrl, &knots));
            assert!(close(&got, &c["out"], 1e-9), "exactCurve {c}");
        }
        let cut_curve = spline_curve("control", &[[0.0, 0.0], [200.0, 150.0], [500.0, -50.0], [800.0, 200.0]], false, None, None).unwrap();
        let closed_curve = spline_curve("control", &[[0.0, 0.0], [200.0, 0.0], [200.0, 200.0], [0.0, 200.0]], true, None, None).unwrap();
        let (lo_a, hi_a) = (cut_curve.knots[cut_curve.degree], cut_curve.knots[cut_curve.ctrl.len()]);
        let (lo_b, hi_b) = (closed_curve.knots[closed_curve.degree], closed_curve.knots[closed_curve.ctrl.len()]);
        let cut = &o["spline"]["cut"];
        for c in cut["subCurve"].as_array().unwrap() {
            let a = c["a"].as_f64().unwrap();
            let b = c["b"].as_f64().unwrap();
            let got = curve_opt_json(&drafting_spline::sub_curve(&cut_curve, lo_a + (hi_a - lo_a) * a, lo_a + (hi_a - lo_a) * b));
            assert!(close(&got, &c["out"], 1e-6), "subCurve {c}");
        }
        for c in cut["splitAt"].as_array().unwrap() {
            let f = c["f"].as_f64().unwrap();
            let got = match drafting_spline::split_at(&cut_curve, lo_a + (hi_a - lo_a) * f) {
                Some((a, b)) => J::Array(vec![curve_json(&a), curve_json(&b)]),
                None => J::Null,
            };
            assert!(close(&got, &c["out"], 1e-6), "splitAt {c}");
        }
        for c in cut["between"].as_array().unwrap() {
            let a = c["a"].as_f64().unwrap();
            let b = c["b"].as_f64().unwrap();
            let got = curve_opt_json(&drafting_spline::between(&closed_curve, lo_b + (hi_b - lo_b) * a, lo_b + (hi_b - lo_b) * b));
            assert!(close(&got, &c["out"], 1e-6), "between {c}");
        }
        for c in cut["openAt"].as_array().unwrap() {
            let f = c["f"].as_f64().unwrap();
            let got = curve_json(&drafting_spline::open_at(&closed_curve, lo_b + (hi_b - lo_b) * f));
            assert!(close(&got, &c["out"], 1e-6), "openAt {c}");
        }
        for c in cut["curveLength"].as_array().unwrap() {
            let a = c["a"].as_f64().unwrap();
            let b = c["b"].as_f64().unwrap();
            let got = jnum(drafting_spline::curve_length(&cut_curve, lo_a + (hi_a - lo_a) * a, lo_a + (hi_a - lo_a) * b));
            assert!(close(&got, &c["out"], 1e-6), "curveLength {c}");
        }
        for c in cut["paramNear"].as_array().unwrap() {
            let p = [js_number(c["p"].get(0)), js_number(c["p"].get(1))];
            let got = jnum(drafting_spline::param_near(&cut_curve, p));
            assert!(close(&got, &c["out"], 1e-6), "paramNear {c}");
        }
        for c in cut["intersect"].as_array().unwrap() {
            let e = &c["edge"];
            let edge = if e.get("a").is_some() {
                drafting_spline::Edge::Line(pt2(&e["a"]), pt2(&e["b"]))
            } else {
                drafting_spline::Edge::Arc(pt2(&e["c"]), js_number(e.get("r")), js_number(e.get("a0")), js_number(e.get("a1")))
            };
            let hits: Vec<J> = drafting_spline::intersect_spline(&cut_curve, &edge)
                .iter()
                .map(|h| serde_json::json!({"u": jnum(h.u), "p": pt_json(h.p), "v": jnum(h.v)}))
                .collect();
            assert!(close(&J::Array(hits), &c["out"], 1e-5), "intersectSpline {c}");
        }
        // pattern placement
        for c in o["pattern"]["cleanAngle"].as_array().unwrap() {
            assert!(close(&jnum(clean_angle(js_number(Some(&c["v"])))), &c["out"], 1e-12), "cleanAngle {c}");
        }
        for c in o["pattern"]["cleanOrigin"].as_array().unwrap() {
            let v = match &c["v"] {
                J::Array(a) => Some([js_number(a.first()), js_number(a.get(1))]),
                _ => None,
            };
            assert!(close(&pt_json(clean_origin(v)), &c["out"], 1e-12), "cleanOrigin {c}");
        }
        for c in o["pattern"]["placeOf"].as_array().unwrap() {
            let origin = arr_point(c.get("patternOrigin"));
            let angle = js_number(c.get("patternAngle"));
            let got = match place_of(origin, angle) {
                Some(p) => serde_json::json!({"origin": pt_json(p.origin), "angle": jnum(p.angle)}),
                None => J::Null,
            };
            assert!(close(&got, &c["out"], 1e-12), "placeOf {c}");
        }
        for c in o["pattern"]["edgeAngle"].as_array().unwrap() {
            let got = jnum(crate::drafting_pattern::edge_angle(pt2(&c["a"]), pt2(&c["b"])));
            assert!(close(&got, &c["out"], 1e-12), "edgeAngle {c}");
        }
        for c in o["pattern"]["placedFamilies"].as_array().unwrap() {
            let fams: Vec<FamilyLine> = c["families"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| FamilyLine {
                    angle: js_number(f.get("angle")),
                    x: js_number(f.get("x")),
                    y: js_number(f.get("y")),
                    dx: js_number(f.get("dx")),
                    dy: js_number(f.get("dy")),
                    dashes: f["dashes"].as_array().unwrap().iter().map(|x| js_number(Some(x))).collect(),
                })
                .collect();
            let place = place_of_json(c.get("place"));
            let got: Vec<J> = placed_families(&fams, place).iter().map(family_json).collect();
            assert!(close(&J::Array(got), &c["out"], 1e-9), "placedFamilies {c}");
        }
        for c in o["pattern"]["inFrame"].as_array().unwrap() {
            let outer = norm_pts(&c["outer"]);
            let holes = norm_rings(c.get("holes"));
            let place = place_of_json(c.get("place"));
            let got = nums_json(&in_frame(&outer, &holes, place, |o2, h2| hatch_segments(o2, h2, "diagonal", 1.0)));
            assert!(close(&got, &c["out"], 1e-6), "inFrame {c}");
        }
        // arcs, circles, bulges
        for c in o["bulge"]["arcPoints"].as_array().unwrap() {
            let got = pts_json(&arc_points(pt2(&c["c"]), c["r"].as_f64().unwrap(), c["a0"].as_f64().unwrap(), c["a1"].as_f64().unwrap()));
            assert!(close(&got, &c["out"], 1e-9), "arcPoints {c}");
        }
        for c in o["bulge"]["arcThrough"].as_array().unwrap() {
            let got = arc_json(&arc_through(pt2(&c["p"]), pt2(&c["q"]), pt2(&c["s"])));
            assert!(close(&got, &c["out"], 1e-6), "arcThrough {c}");
        }
        for c in o["bulge"]["arcFromRadius"].as_array().unwrap() {
            let got = arc_json(&arc_from_radius(pt2(&c["p"]), pt2(&c["s"]), c["r"].as_f64().unwrap(), pt2(&c["side"])));
            assert!(close(&got, &c["out"], 1e-6), "arcFromRadius {c}");
        }
        for c in o["bulge"]["bulgeThrough"].as_array().unwrap() {
            let got = match bulge_through(pt2(&c["p"]), pt2(&c["q"]), pt2(&c["s"])) {
                Some(v) => jnum(v),
                None => J::Null,
            };
            assert!(close(&got, &c["out"], 1e-9), "bulgeThrough {c}");
        }
        for c in o["bulge"]["cleanBulges"].as_array().unwrap() {
            let corners = norm_pts(&c["corners"]);
            let got = match clean_bulges(&corners, c.get("bulges")) {
                Some(b) => nums_json(&b),
                None => J::Null,
            };
            assert!(close(&got, &c["out"], 1e-12), "cleanBulges {c}");
        }
        for c in o["bulge"]["bulgePoints"].as_array().unwrap() {
            let corners = norm_pts(&c["corners"]);
            let bulges: Vec<f64> = c["bulges"].as_array().unwrap().iter().map(|x| js_number(Some(x))).collect();
            let got = pts_json(&bulge_points(&corners, &bulges));
            assert!(close(&got, &c["out"], 1e-6), "bulgePoints {c}");
        }
        // .pat patterns
        for c in o["pat"]["parse"].as_array().unwrap() {
            let text = c["text"].as_str().unwrap();
            for (unit, key) in [("mm", "mm"), ("in", "in")] {
                let (p, skipped) = from_pat(text, unit);
                let got = serde_json::json!({"patterns": p.iter().map(pat_json).collect::<Vec<_>>(), "skipped": skipped});
                assert!(close(&got, &c[key], 1e-9), "fromPat {unit} {text:?}: got {got}");
            }
        }
        for c in o["pat"]["toPat"].as_array().unwrap() {
            let text = c["text"].as_str().unwrap();
            for (unit, key) in [("mm", "toMm"), ("in", "toIn")] {
                let (p, _) = from_pat(text, "mm");
                assert_eq!(J::String(to_pat(&p, unit)), c[key], "toPat {unit} {text:?}");
            }
        }
        for c in o["pat"]["segments"].as_array().unwrap() {
            let outer = norm_pts(&c["outer"]);
            let holes = norm_rings(c.get("holes"));
            let lines = pat_lines_of(&c["lines"]);
            let got = nums_json(&pat_segments(&outer, &holes, &lines, c["scale"].as_f64().unwrap()));
            assert!(close(&got, &c["out"], 1e-6), "patSegments {c}");
        }
        for c in o["pat"]["scale"].as_array().unwrap() {
            let lines = pat_lines_of(&c["lines"]);
            assert!(close(&jnum(pat_scale(&lines, 50.0)), &c["s50"], 1e-12), "patScale {c}");
            assert!(close(&jnum(pat_scale(&lines, 100.0)), &c["s100"], 1e-12), "patScale {c}");
        }
        for c in o["pat"]["svg"].as_array().unwrap() {
            let (pat, _) = from_pat(c["text"].as_str().unwrap(), "mm");
            let lines = pat.first().map(|p| p.lines.clone()).unwrap_or_default();
            assert_eq!(J::String(swatch_svg(&lines, 48.0, "#ff0000")), c["a"], "swatchSvg");
            assert_eq!(J::String(swatch_svg(&lines, 32.0, "red")), c["b"], "swatchSvg");
        }
        for c in o["pat"]["keys"].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let key = pat_key(name);
            assert_eq!(J::String(key.clone()), c["key"], "patKey");
            assert_eq!(J::Bool(is_pat_key(&key)), c["isPatKey"], "isPatKey");
        }
        for c in o["pat"]["nameOfKey"].as_array().unwrap() {
            assert_eq!(J::String(name_of_key(c["v"].as_str().unwrap())), c["out"], "nameOfKey");
        }
        for c in o["pat"]["clean"].as_array().unwrap() {
            let got = match clean_pattern(c) {
                Ok(p) => pat_json(&p),
                Err(e) => serde_json::json!({"error": e.0}),
            };
            assert!(close(&got, &c["out"], 1e-9), "cleanPattern {c}");
        }
        // pieces (pure)
        let piece = pure_piece();
        let info = stretch_of(&piece);
        let got = match info {
            Some(s) => {
                serde_json::json!({"n": pt_json(s.n), "off": jnum(s.off), "length": jnum(s.length), "min": jnum(s.min), "far": jnum(s.far)})
            }
            None => J::Null,
        };
        assert!(close(&got, &o["pieces"]["stretchOf"], 1e-9), "stretchOf");
        assert!(close(&J::Null, &o["pieces"]["stretchNone"], 1e-9), "stretchOf none");
        for c in o["pieces"]["lengthTo"].as_array().unwrap() {
            let at = &c["at"];
            let got = jnum(length_to(
                &piece,
                js_number(at.get("x")),
                js_number(at.get("y")),
                js_number(at.get("angle")),
                at["mirror"].as_bool().unwrap(),
                pt2(&c["p"]),
            ));
            assert!(close(&got, &c["out"], 1e-9), "lengthTo {c}");
        }
        for c in o["pieces"]["expand"].as_array().unwrap() {
            let at = &c["at"];
            let place = PPlace {
                x: js_number(at.get("x")),
                y: js_number(at.get("y")),
                angle: js_number(at.get("angle")),
                mirror: at["mirror"].as_bool().unwrap(),
                plen: at.get("plen").and_then(J::as_f64),
            };
            let items = expand_piece(&piece, &place, None);
            let got = J::Array(items.iter().map(PieceItem::to_json).collect());
            assert!(close(&got, &c["out"], 1e-6), "expandPiece {c}");
        }
    }

    // ---- summary with placement, arc / circle / spline elements and all psets (the mock's summary2) ----
    fn jv_num(v: &JV) -> f64 {
        match v {
            JV::Num(n) => *n,
            JV::Bool(b) => f64::from(u8::from(*b)),
            JV::Str(s) => js::str_num(&s.lossy()),
            JV::T(tv) => tv.v.number(),
            _ => f64::NAN,
        }
    }
    fn nums_of_jv(v: &JV) -> J {
        match v {
            JV::L(l) => J::Array(l.iter().map(|x| jnum(jv_num(x))).collect()),
            _ => J::Array(vec![]),
        }
    }
    fn dir_vals(w: &W<'_>, h: Option<f64>) -> R<J> {
        let Some(id) = h else { return Ok(J::Null) };
        let Some(l) = w.line(id)? else { return Ok(J::Null) };
        let a = l.a("DirectionRatios");
        Ok(match a {
            JV::L(_) => nums_of_jv(&a),
            _ => nums_of_jv(&l.a("Coordinates")),
        })
    }
    fn pt_coords(w: &W<'_>, h: Option<f64>) -> R<J> {
        let Some(id) = h else { return Ok(J::Array(vec![])) };
        let Some(l) = w.line(id)? else { return Ok(J::Array(vec![])) };
        Ok(nums_of_jv(&l.a("Coordinates")))
    }
    fn circle_info(w: &W<'_>, c: &crate::wapi::Line) -> R<J> {
        let ax = match c.a("Position").href() {
            Some(x) => w.line(x)?,
            None => None,
        };
        let loc = match ax.as_ref().and_then(|a| a.a("Location").href()) {
            Some(x) => w.line(x)?,
            None => None,
        };
        let center = match loc {
            Some(l) => nums_of_jv(&l.a("Coordinates")),
            None => J::Array(vec![]),
        };
        Ok(serde_json::json!({"class": "IFCCIRCLE", "center": center, "radius": jnum(c.a("Radius").val().number())}))
    }
    fn trim_pt(w: &W<'_>, t: Option<&JV>) -> R<J> {
        let x = match t {
            Some(JV::L(l)) => l.first(),
            Some(x) => Some(x),
            None => None,
        };
        let Some(JV::H(pid)) = x else { return Ok(J::Null) };
        let Some(pt) = w.line(*pid)? else { return Ok(J::Null) };
        Ok(nums_of_jv(&pt.a("Coordinates")))
    }
    fn summary2(w: &mut W<'_>) -> R<J> {
        let mut anns: Vec<Id> = w.ids("IFCANNOTATION");
        anns.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut out = Vec::new();
        for id in anns {
            let Some(a) = w.line(id)? else { continue };
            let lp = match a.a("ObjectPlacement").href() {
                Some(x) => w.line(x)?,
                None => None,
            };
            let rel = lp.as_ref().is_some_and(|l| l.a("PlacementRelTo").href().is_some());
            let ax = match lp.as_ref().and_then(|l| l.a("RelativePlacement").href()) {
                Some(x) => w.line(x)?,
                None => None,
            };
            let loc = match ax.as_ref().and_then(|x| x.a("Location").href()) {
                Some(x) => w.line(x)?,
                None => None,
            };
            let loc_j = match loc {
                Some(l) => nums_of_jv(&l.a("Coordinates")),
                None => J::Array(vec![]),
            };
            let axis = dir_vals(w, ax.as_ref().and_then(|x| x.a("Axis").href()))?;
            let refd = dir_vals(w, ax.as_ref().and_then(|x| x.a("RefDirection").href()))?;
            let place = serde_json::json!({"rel": rel, "loc": loc_j, "axis": axis, "ref": refd});
            let shape = match a.a("Representation").href() {
                Some(r) => w.line(r)?,
                None => None,
            };
            let mut reps = Vec::new();
            if let Some(shape) = shape {
                for rh in shape.a("Representations").hrefs() {
                    let Some(r) = w.line(rh)? else { continue };
                    let mut items = Vec::new();
                    for ih in r.a("Items").hrefs() {
                        let Some(it) = w.line(ih)? else { continue };
                        if it.up.eq_ignore_ascii_case("IFCANNOTATIONFILLAREA") {
                            let outer = match it.a("OuterBoundary").href() {
                                Some(x) => poly_points(w, x)?,
                                None => J::Array(vec![]),
                            };
                            let mut inner = Vec::new();
                            for h in it.a("InnerBoundaries").hrefs() {
                                inner.push(poly_points(w, h)?);
                            }
                            let style = style_of(w, ih)?;
                            items.push(
                                serde_json::json!({"class": "IfcAnnotationFillArea", "outer": outer, "inner": inner, "style": style}),
                            );
                        } else if it.up.eq_ignore_ascii_case("IFCGEOMETRICCURVESET") {
                            let mut els = Vec::new();
                            for eh in it.a("Elements").hrefs() {
                                let Some(el) = w.line(eh)? else { continue };
                                let up = el.up.to_ascii_uppercase();
                                if up == "IFCPOLYLINE" {
                                    els.push(serde_json::json!({"class": "IFCPOLYLINE", "pts": poly_points(w, eh)?}));
                                } else if up == "IFCCIRCLE" {
                                    els.push(circle_info(w, &el)?);
                                } else if up == "IFCTRIMMEDCURVE" {
                                    let basis = match el.a("BasisCurve").href() {
                                        Some(x) => w.line(x)?,
                                        None => None,
                                    };
                                    let bi = match basis {
                                        Some(b) => circle_info(w, &b)?,
                                        None => J::Null,
                                    };
                                    els.push(serde_json::json!({
                                        "class": "IFCTRIMMEDCURVE", "basis": bi,
                                        "t1": trim_pt(w, el.get("Trim1"))?, "t2": trim_pt(w, el.get("Trim2"))?,
                                        "sense": J::Bool(!val_is_false(&el.a("SenseAgreement").val())),
                                    }));
                                } else if up == "IFCBSPLINECURVEWITHKNOTS" {
                                    let mut ctrl = Vec::new();
                                    for ph in el.a("ControlPointsList").hrefs() {
                                        let Some(p) = w.line(ph)? else { continue };
                                        ctrl.push(nums_of_jv(&p.a("Coordinates")));
                                    }
                                    let form = el.a("CurveForm").val().string();
                                    let spec = el.a("KnotSpec").val().string();
                                    els.push(serde_json::json!({
                                        "class": "IFCBSPLINECURVEWITHKNOTS",
                                        "degree": jnum(el.a("Degree").val().number()),
                                        "ctrl": J::Array(ctrl),
                                        "closed": J::Bool(el.a("ClosedCurve").val().truthy()),
                                        "knots": nums_of_jv(&el.a("Knots")),
                                        "mults": nums_of_jv(&el.a("KnotMultiplicities")),
                                        "form": form, "spec": spec,
                                    }));
                                } else {
                                    els.push(serde_json::json!({"class": el.up}));
                                }
                            }
                            items.push(serde_json::json!({"class": "IfcGeometricCurveSet", "elements": els}));
                        } else {
                            items.push(serde_json::json!({"class": it.up}));
                        }
                    }
                    reps.push(serde_json::json!({
                        "ident": r.a("RepresentationIdentifier").val_str().unwrap_or_default(),
                        "type": r.a("RepresentationType").val_str().unwrap_or_default(),
                        "items": items,
                    }));
                }
            }
            let defs = w.defs(id)?;
            let mut psets = Map::new();
            for (def, _rel) in defs {
                let Some(l) = w.line(def)? else { continue };
                let name = l.a("Name").val_str().unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                if let Some(ps) = w.read_pset(id, &name)? {
                    let mut m = Map::new();
                    for (k, v) in ps {
                        m.insert(k, p_to_json(&v));
                    }
                    psets.insert(name, J::Object(m));
                }
            }
            out.push(serde_json::json!({
                "name": a.a("Name").val_str(),
                "objectType": a.a("ObjectType").val_str(),
                "place": place,
                "reps": reps,
                "psets": J::Object(psets),
            }));
        }
        Ok(J::Array(out))
    }

    fn fix_guid(v: &J, allowed: &HashSet<String>) -> J {
        match v {
            J::Array(a) => J::Array(a.iter().map(|x| fix_guid(x, allowed)).collect()),
            J::Object(o) => {
                let mut m = Map::new();
                for (k, x) in o {
                    if k == "guid"
                        && let J::String(s) = x
                        && !allowed.contains(s.as_str())
                    {
                        m.insert(k.clone(), jstr("<auto>"));
                        continue;
                    }
                    m.insert(k.clone(), fix_guid(x, allowed));
                }
                J::Object(m)
            }
            _ => v.clone(),
        }
    }

    #[test]
    fn drafting2_operations_match_the_js_oracle_on_the_house() {
        let o = oracle2();
        for case in o["ops"].as_array().unwrap() {
            let name = case["name"].as_str().unwrap();
            let mut ed = house();
            let mut w = W::new(&mut ed.api).expect("writer");
            w.begin();
            let level_guid = "1bd_suKfXByuMVx9rEZsAP";
            let level = w.by_guid(level_guid).expect("by guid").expect("level");
            let steps = case["steps"].as_array().unwrap();
            let mut allowed: HashSet<String> = HashSet::new();
            for s in steps {
                if let Some(g) = s.get("spec").and_then(|sp| sp.get("guid")).and_then(J::as_str) {
                    allowed.insert(g.to_string());
                }
                if let Some(g) = s.get("copy").and_then(|c| c.get("guid")).and_then(J::as_str) {
                    allowed.insert(g.to_string());
                }
            }
            let mut expected: HashMap<usize, String> = HashMap::new();
            for e in case["errors"].as_array().unwrap() {
                expected.insert(e["step"].as_u64().unwrap() as usize, e["error"].as_str().unwrap().to_string());
            }
            let mut results: Vec<J> = Vec::new();
            for (i, step) in steps.iter().enumerate() {
                let op = step["op"].as_str().unwrap();
                let r: R<J> = match op {
                    "add" => add_drafting_in(&mut w, &step["spec"]).map(|a| serde_json::json!({"guid": a.guid})),
                    "change" => {
                        let guids = jstr_list(step.get("guids"));
                        change_drafting(&mut w, &guids, &step["ch"]).map(|ids| serde_json::json!({"n": ids.len() as u64}))
                    }
                    "move" => {
                        let guids = jstr_list(step.get("guids"));
                        move_drafting(&mut w, &guids, js_number(step.get("dx")), js_number(step.get("dy"))).map(|_| J::Null)
                    }
                    "order" => {
                        let guids = jstr_list(step.get("guids"));
                        order_drafting(&mut w, &guids, step["to"].as_str().unwrap_or("front")).map(|_| J::Null)
                    }
                    "remove" => {
                        let guids = jstr_list(step.get("guids"));
                        remove_drafting(&mut w, &guids).map(|_| J::Null)
                    }
                    "removeViews" => {
                        let views: HashSet<String> = jstr_list(step.get("views")).into_iter().collect();
                        remove_drafting_in_views(&mut w, &views).map(|_| J::Null)
                    }
                    "savePiece" => drafting_pieces::save_piece(&mut w, &step["spec"])
                        .map(|r| serde_json::json!({"piece": r.piece, "replaced": r.replaced})),
                    "placePiece" => drafting_pieces::place_piece(&mut w, &step["spec"]).map(|_| serde_json::json!({"ok": true})),
                    "explodePiece" => {
                        let guids = jstr_list(step.get("guids"));
                        drafting_pieces::explode_piece(&mut w, &guids, jtruthy(step.get("copy")))
                            .map(|r| serde_json::json!({"n": r.ids.len() as u64}))
                    }
                    "setPieceLength" => {
                        let guids = jstr_list(step.get("guids"));
                        drafting_pieces::set_piece_length(&mut w, &guids, js_number(step.get("len")))
                            .map(|ids| serde_json::json!({"n": ids.len() as u64}))
                    }
                    "splineToPolyline" => {
                        let guids = jstr_list(step.get("guids"));
                        spline_to_polyline(&mut w, &guids, js_number(step.get("spacing")))
                            .map(|ids| serde_json::json!({"n": ids.len() as u64}))
                    }
                    "cut" => {
                        let guid = step["guid"].as_str().unwrap();
                        cut_drafting(&mut w, guid, &step["pieces"]).map(|ids| serde_json::json!({"n": ids.len() as u64}))
                    }
                    "xform" => (|| -> R<J> {
                        let guid = step["guid"].as_str().unwrap();
                        let k = js_number(step.get("k"));
                        let cx = js_number(step.get("cx"));
                        let cy = js_number(step.get("cy"));
                        let d = read_drafting(&mut w)?.into_iter().find(|d| d.guid == guid);
                        match d {
                            Some(d) => {
                                let f = |p: [f64; 2]| [cx + (p[0] - cx) * k, cy + (p[1] - cy) * k];
                                let copy = step.get("copy").map(|c| CopySpec {
                                    guid: c["guid"].as_str().unwrap_or_default().to_string(),
                                    level: level_guid.to_string(),
                                });
                                xform_drafting_in(&mut w, &d, &f, k, copy).map(|_| J::Null)
                            }
                            None => Err(fail("model.err.gone")),
                        }
                    })(),
                    "setLinePoints" => (|| -> R<J> {
                        let guid = step["guid"].as_str().unwrap();
                        let d = read_drafting(&mut w)?.into_iter().find(|d| d.guid == guid);
                        match d {
                            Some(d) => set_line_points_in(&mut w, &d, &step["pts"]).map(|_| J::Null),
                            None => Err(fail("model.err.gone")),
                        }
                    })(),
                    "putDrafting" => put_drafting(&mut w, &step["tag"], &step["items"])
                        .map(|r| serde_json::json!({"n": r.ids.len() as u64, "removed": r.removed})),
                    "writePatterns" => {
                        let list = step["list"].as_array().cloned().unwrap_or_default();
                        hatch_patterns::write_patterns(&mut w, &list).map(|_| J::Null)
                    }
                    other => panic!("unknown op {other}"),
                };
                match (r, expected.get(&i)) {
                    (Ok(v), Some(want)) => panic!("{name} step {i} ({op}): expected refusal {want}, it succeeded: {v}"),
                    (Err(e), None) => panic!("{name} step {i} ({op}): unexpected refusal {}: {:?}", e.0, e),
                    (Err(e), Some(want)) => {
                        assert_eq!(&e.0, want, "{name} step {i} ({op})");
                        results.push(J::Null);
                    }
                    (Ok(v), None) => results.push(v),
                }
            }
            let got_results = J::Array(results);
            assert!(close(&got_results, &case["results"], 1e-6), "{name}: results\n got {got_results}\nwant {}", case["results"]);
            let read = read_drafting(&mut w).unwrap_or_default();
            let read_json = fix_guid(&J::Array(read.iter().map(|d| d.to_json(Some(level))).collect()), &allowed);
            assert!(close(&read_json, &case["read"], 1e-6), "{name}: readDrafting\n got {read_json}\nwant {}", case["read"]);
            let sum = summary2(&mut w).unwrap_or(J::Null);
            assert!(close(&sum, &case["summary"], 1e-6), "{name}: IFC summary\n got {sum}\nwant {}", case["summary"]);
            assert_eq!(w.ids("IFCFILLAREASTYLE").len() as u64, case["styleCount"].as_u64().unwrap(), "{name}: fill style count");
            let pieces = drafting_pieces::read_pieces(&mut w).unwrap_or_default();
            let pj: Vec<J> = pieces.iter().map(crate::drafting_pieces::Piece::to_json).collect();
            assert!(close(&J::Array(pj), &case["pieces"], 1e-6), "{name}: readPieces");
            let pats = match hatch_patterns::read_patterns(&mut w) {
                Ok(p) => J::Array(p.iter().map(pat_json).collect()),
                Err(e) => serde_json::json!({"error": e.0}),
            };
            assert!(close(&pats, &case["patterns"], 1e-6), "{name}: readPatterns");
            let mut fixed_items: Vec<J> = Vec::new();
            if let Some(items) = case.get("draftItems") {
                for (i, want) in items.as_array().unwrap().iter().enumerate() {
                    let got = fix_guid(&drafting_item(&read[i], J::from(i as i64)), &allowed);
                    assert!(close(&got, want, 1e-6), "{name}: draftingItem {i}\n got {got}\nwant {want}");
                    fixed_items.push(got);
                }
            }
            if let Some(masks) = case.get("outsideMasks") {
                for (i, want) in masks.as_array().unwrap().iter().enumerate() {
                    let got = fix_guid(&outside_masks(&fixed_items, i), &allowed);
                    assert!(close(&got, want, 1e-6), "{name}: outsideMasks {i}\n got {got}\nwant {want}");
                }
            }
            if name == "paths_and_pieces" {
                let guids = vec!["PATHINSUL00000000000001".to_string(), "PATHREP0000000000000001".to_string()];
                let plain = drafting_pieces::plain_items(&mut w, &guids).unwrap_or_default();
                let pj = J::Array(plain.iter().map(crate::drafting_pieces::PieceItem::to_json).collect());
                let want = case.get("plainItems").cloned().unwrap_or(J::Array(vec![]));
                assert!(close(&pj, &want, 1e-6), "{name}: plainItems\n got {pj}\nwant {want}");
            }
        }
    }
}
