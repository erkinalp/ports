//! drafting.js — drafting lines and hatch regions drawn in one view (0.6 DC.117 (d), session `bim-views_PART_2`):
//! a floor plan, a ceiling plan or a callout. No DOM (the JavaScript 0.16.0 `app/drafting.js`). Plan millimetres of the
//! view's level (the level's own X / Y).
//!
//! Kept in the IFC as what it is — an IfcAnnotation (ObjectType "Drafting") contained in the view's level:
//!   lines   Representation 'FootPrint' context, 'Annotation' / 'GeometricCurveSet': an IfcGeometricCurveSet of one 2D
//!           IfcPolyline (a closed one ends on its first point)
//!   hatch   'Annotation' / 'Annotation2D': an IfcAnnotationFillArea (outer IfcPolyline, inner ones for holes) with an
//!           IfcStyledItem naming an IfcFillAreaStyle — IfcFillAreaStyleHatching per line family of the pattern, or
//!           an IfcColourRgb for Solid. Styles are shared by name ("CadCraft drafting: <pattern> x<scale>").
//!   CadCraft_Drafting   View ('plan:<level GlobalId>' | 'rcp:<level GlobalId>' | 'callout:<id>'), Kind ('lines' |
//!           'hatch'), Pattern (a key of PATTERNS, hatch only), PatternScale (1 = the pattern's own spacing)
//! Other programs see the curves and the fill area (and its hatching); BimCraft shows each only in its own view.
//!
//! Ported in slice 1/2 (BIM-005): the 0.6 DC.117 core — the six `PATTERNS`, `isViewKey`, `cleanStyle`, the reading
//! (`readDrafting`), the writing (`addDraftingIn`, `fillStyle`, `writeShape`, `check`), the edits
//! (`changeDrafting`, `orderDrafting`, `moveDrafting`, `removeDrafting`, `removeDraftingInViews`), the hatching geometry
//! (`clipSegment`, `hatchSegments`, `inRings`) and the plan scene item for lines and hatches (`draftingItem`).
//!
//! Left for slice 2/2: the 0.14/0.16 kinds and their properties — masking regions (MW.236, `maskStyle`, `Edge`,
//! `outsideSegment` / `outsideMasks`), arcs and circles and bulge edges (MW.562), the paths `insul` / `repeat`
//! (MW.657, drafting-path.js), splines (MW.660, drafting-spline.js), pattern placement angle / origin (MW.706,
//! drafting-pattern.js), detail pieces (`pieceHook`, drafting-pieces.js), cut / transform / setLinePointsIn
//! (MW.717, MW.612), `putDrafting` / `TAG_PSET`, the project's own `.pat` patterns (MW.658, hatch-patterns.js) and the
//! upright elevation / section views (MW.689). Until then `kindOf` still names those kinds, `readDrafting` skips items
//! that are not lines or hatches, and `addDraftingIn` refuses them with `model.err.dr.kind` rather than writing a
//! different kind silently; project pattern keys (`pat:NAME`) are not known yet.
//!
//! Deviations: none in the ported behaviour; the JS `op(...)` wrapper is the caller's journal in Rust (the functions
//! take the writer `W` and are run inside its journal, as the other engine writers are).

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
use crate::draw::writer::{Row, W, key_err, round_d, row};
use crate::js;
use crate::wapi::{JV, P};

/// `DRAFT_PSET`
pub const DRAFT_PSET: &str = "CadCraft_Drafting";
/// `OBJECT_TYPE`
pub const OBJECT_TYPE: &str = "Drafting";
/// `MAX_STROKES`: a pattern far too fine for its region gets coarser rather than freezing the page.
pub const MAX_STROKES: f64 = 30000.0;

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
        m.insert("style".into(), self.style.as_ref().map_or(J::Null, |s| jstr(s)));
        J::Object(m)
    }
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

// ------------------------------------------------------------------------------------------------------------ reading
/// `readDrafting(w)`: the drafting items of the model, sorted by order (stable: equal orders stay as made). Items of
/// the kinds left for slice 2/2 are skipped.
pub fn read_drafting(w: &mut W<'_>) -> R<Vec<Drafting>> {
    let mut out: Vec<Drafting> = Vec::new();
    let list = w.ids("IFCANNOTATION");
    let so = w.storey_of()?;
    for id in list {
        let Some(ps) = w.read_pset(id, DRAFT_PSET)? else { continue };
        if w.line(id)?.is_none() {
            continue;
        }
        let kind = match ps.get("Kind") {
            Some(P::Str(s)) => kind_of(&s.lossy()),
            _ => "lines",
        };
        if kind != "lines" && kind != "hatch" {
            continue;
        }
        let guid = w.line(id)?.map(|l| l.a("GlobalId").val_str().unwrap_or_default()).unwrap_or_default();
        let view = match ps.get("View") {
            Some(v) if v.truthy() => v.string(),
            _ => String::new(),
        };
        let edge = match ps.get("Edge") {
            Some(P::Bool(false)) => false,
            Some(P::Str(s)) if s.lossy().as_ref() == "F" => false,
            _ => true,
        };
        let order = ps.get("Order").map_or(f64::NAN, P::number);
        let order = if order.is_nan() { 0.0 } else { order };
        let pattern = match ps.get("Pattern") {
            Some(P::Str(s)) => {
                let k: String = s.lossy().into_owned();
                if PATTERN_KEYS.contains(&k.as_str()) { k } else { "diagonal".into() }
            }
            _ => "diagonal".into(),
        };
        let scale = scale_of_p(ps.get("PatternScale"));
        let style = match ps.get("LineStyle") {
            Some(v) if v.truthy() => Some(clean_style(&v.string())),
            _ => None,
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
            pts: Vec::new(),
            closed: false,
            holes: Vec::new(),
            style,
        };
        let a = w.must(id)?;
        let sh = match a.a("Representation").href() {
            Some(r) => w.line(r)?,
            None => None,
        };
        if let Some(sh) = sh {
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
                            // MW.562: an arc (IfcTrimmedCurve on an IfcCircle) or a circle is slice 2/2.
                            if cv.a("BasisCurve").href().is_some() || cv.get("Radius").is_some() {
                                continue;
                            }
                            d.pts = read_curve(w, ch)?;
                        }
                    }
                }
            }
        }
        let mut pts = d.pts;
        if pts.len() > 2 && (pts[0][0] - pts[pts.len() - 1][0]).hypot(pts[0][1] - pts[pts.len() - 1][1]) < 0.01 {
            pts.pop();
            d.closed = true;
        }
        d.pts = pts;
        if d.kind == "hatch" {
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
        if d.pts.len() >= 2 {
            out.push(d);
        }
    }
    out.sort_by(|a, b| a.order.partial_cmp(&b.order).unwrap_or(std::cmp::Ordering::Equal));
    Ok(out)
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

/// The fill area style of a pattern at a scale, shared by name (found in the file, else made).
pub fn fill_style(w: &mut W<'_>, pattern: &str, scale: f64, turn: f64) -> R<Id> {
    let name = format!(
        "CadCraft drafting: {} x{}{}",
        pattern,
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
    let p = PATTERNS.iter().find(|p| p.key == pattern).unwrap_or(&PATTERNS[1]);
    let mut styles: Vec<JV> = Vec::new();
    if p.solid {
        let col = w.make("IFCCOLOURRGB", vec![JV::Null, JV::Num(0.35), JV::Num(0.35), JV::Num(0.35)])?;
        styles.push(JV::H(col));
    }
    let k = angle_k(w)?;
    for f in p.families {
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

/// `writeShape(w, id, d)`: the annotation's shape for a drafting item (replacing any it had).
fn write_shape(w: &mut W<'_>, id: Id, d: &Drafting) -> R<()> {
    if d.kind == "hatch" {
        let outer = w.polyline2(&d.pts, true)?;
        let mut inner: Vec<JV> = Vec::new();
        for h in &d.holes {
            inner.push(JV::H(w.polyline2(h, true)?));
        }
        let fa = w.make("IFCANNOTATIONFILLAREA", vec![JV::H(outer), if d.holes.is_empty() { JV::Null } else { JV::L(inner) }])?;
        let sty = fill_style(w, &d.pattern, d.scale, 0.0)?;
        w.style_item(fa, sty)?;
        let rep = w.rep("foot", "Annotation", "Annotation2D", &[fa])?;
        w.set_shape(id, &[rep])?;
    } else {
        let pl = w.polyline2(&d.pts, d.closed)?;
        let gs = w.make("IFCGEOMETRICCURVESET", vec![JV::L(vec![JV::H(pl)])])?;
        let rep = w.rep("foot", "Annotation", "GeometricCurveSet", &[gs])?;
        w.set_shape(id, &[rep])?;
    }
    Ok(())
}

// --------------------------------------------------------------------------------------------------------- the patterns
fn known_pattern(key: &str) -> bool {
    PATTERN_KEYS.contains(&key)
}

fn check(d: &Drafting, _w: &mut W<'_>) -> R<()> {
    let fine = d.view.starts_with("drafting:");
    if d.kind != "lines" {
        if d.pts.len() < 3 || ring_area(&d.pts).abs() < if fine { 1.0 } else { 100.0 } {
            return Err(fail("model.err.dr.area"));
        }
        if d.kind == "hatch" && !known_pattern(&d.pattern) {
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

/// The body of `addDrafting` inside a writer `w` (so several can share one undo step).
pub fn add_drafting_in(w: &mut W<'_>, spec: &J) -> R<Added> {
    let kind = kind_of(&string_of(spec.get("kind")));
    let mut d = Drafting {
        id: 0.0,
        guid: String::new(),
        storey: None,
        view: string_of(spec.get("view")),
        kind: kind.to_string(),
        edge: true,
        order: 0.0,
        pattern: match spec.get("pattern") {
            Some(v) if jtruthy(Some(v)) => string_of(Some(v)),
            _ => "diagonal".into(),
        },
        scale: scale_of(spec.get("scale")),
        pts: clean(spec.get("pts")),
        closed: false,
        holes: norm_rings(spec.get("holes")).iter().map(|h| clean_slice(h)).filter(|h| h.len() >= 3).collect(),
        style: None,
    };
    // 0.6 DC.117: the filling kinds are always closed; a polyline is closed only when asked.
    d.closed = kind != "lines" || jtruthy(spec.get("closed"));
    let mut guid: Option<String> = match spec.get("guid") {
        Some(v) if jtruthy(Some(v)) => Some(string_of(Some(v))),
        _ => None,
    };
    if !is_view_key(&d.view) {
        return Err(fail("model.err.dr.view"));
    }
    let level = match spec.get("level") {
        Some(J::String(s)) => s.clone(),
        _ => String::new(),
    };
    let Some(st) = w.by_guid(&level)? else { return Err(fail("model.err.nolevel")) };
    if kind != "lines" && kind != "hatch" {
        return Err(fail("model.err.dr.kind"));
    }
    if d.closed && d.pts.len() > 2 {
        let a = d.pts[0];
        let b = d.pts[d.pts.len() - 1];
        if (a[0] - b[0]).hypot(a[1] - b[1]) < 0.5 {
            d.pts.pop();
        }
    }
    check(&d, w)?;
    // Above whatever was brought to the front before: only a view that has an order of its own writes one.
    let order = match spec.get("order") {
        Some(v) => {
            let n = js_number(Some(v));
            if n.is_finite() { Some(js::round(n)) } else { None }
        }
        None => None,
    };
    d.order = match order {
        Some(o) => o,
        None => {
            let top = read_drafting(w)?.into_iter().filter(|x| x.view == d.view).map(|x| x.order).fold(0.0f64, f64::max);
            if top > 0.0 { top + 1.0 } else { 0.0 }
        }
    };
    if guid.is_none() {
        guid = Some(w.guid().val_str().unwrap_or_default());
    }
    let guid = guid.unwrap_or_default();
    let sl = w.must(st)?;
    let place = w.place_at(sl.a("ObjectPlacement").href(), 0.0, 0.0, 0.0, 0.0)?;
    let name = match kind {
        "hatch" => "Hatch region",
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
    let sty = clean_style_opt(spec.get("style"));
    if !sty.is_empty() {
        rows.push(row("LineStyle", "IFCLABEL", P::s(&sty)));
    }
    if d.order != 0.0 {
        rows.push(row("Order", "IFCINTEGER", P::Num(d.order)));
    }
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

/// `changeDrafting(guids, { pattern, scale, style, ... })`: a hatch region's pattern and scale, any item's line style.
/// The other edits (mask `edge`, paths, splines, pieces, pattern placement) are slice 2/2.
pub fn change_drafting(w: &mut W<'_>, guids: &[String], ch: &J) -> R<Vec<Id>> {
    let list = find_all(w, guids)?;
    if let Some(v) = ch.get("pattern")
        && !matches!(v, J::String(s) if known_pattern(s))
    {
        return Err(fail("model.err.dr.pattern"));
    }
    let mut ids = Vec::with_capacity(list.len());
    for d in list {
        ids.push(d.id);
        if let Some(sv) = ch.get("style") {
            let sty = clean_style_opt(Some(sv));
            w.upsert_pset(d.id, DRAFT_PSET, &[row("LineStyle", "IFCLABEL", P::s(&sty))])?;
        }
        if d.kind != "hatch" {
            continue;
        }
        let pattern = match ch.get("pattern") {
            None | Some(J::Null) => d.pattern.clone(),
            Some(J::String(s)) => s.clone(),
            Some(_) => d.pattern.clone(),
        };
        let scale = match ch.get("scale") {
            None => d.scale,
            Some(v) => scale_of(Some(v)),
        };
        let nd = Drafting { pattern, scale, ..d.clone() };
        write_shape(w, d.id, &nd)?;
        w.upsert_pset(
            d.id,
            DRAFT_PSET,
            &[row("Pattern", "IFCLABEL", P::s(&nd.pattern)), row("PatternScale", "IFCREAL", P::Num(round_d(nd.scale, 3)))],
        )?;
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
        let nd = Drafting { pts: mv(&d.pts), holes: d.holes.iter().map(|h| mv(h)).collect(), ..d.clone() };
        write_shape(w, d.id, &nd)?;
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
/// not one (dots, zigzags, solid; a damaged record or a project pattern, which is slice 2/2).
pub fn pattern_families(d: &Drafting) -> Option<Vec<PatternLine>> {
    let k = scale_of_num(d.scale);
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

/// The plan scene's item for one drafting item (lines and hatches; the other kinds' extras are slice 2/2).
pub fn drafting_item(d: &Drafting, key: J) -> J {
    let mut it = Map::new();
    it.insert("key".into(), key);
    it.insert("guid".into(), jstr(&d.guid));
    it.insert("kind".into(), jstr(&d.kind));
    it.insert("lines".into(), J::Array(vec![pts_json(&d.pts)]));
    it.insert("closed".into(), J::Bool(d.closed));
    it.insert("rings".into(), J::Null);
    it.insert("solid".into(), J::Bool(false));
    it.insert("segs".into(), J::Array(vec![]));
    if d.kind == "hatch" {
        let mut rings: Vec<Vec<[f64; 2]>> = Vec::with_capacity(1 + d.holes.len());
        rings.push(d.pts.clone());
        rings.extend(d.holes.iter().cloned());
        let solid = d.pattern == "solid";
        let segs = if solid { vec![] } else { hatch_segments(&d.pts, &d.holes, &d.pattern, d.scale) };
        it.insert("rings".into(), rings_json(&rings));
        it.insert("lines".into(), rings_json(&rings));
        it.insert("solid".into(), J::Bool(solid));
        it.insert("segs".into(), nums_json(&segs));
        if let Some(fams) = if solid { None } else { pattern_families(d) } {
            let list: Vec<J> = fams
                .iter()
                .map(|f| {
                    let mut m = Map::new();
                    m.insert("angle".into(), jnum(f.angle));
                    m.insert("x".into(), jnum(f.x));
                    m.insert("y".into(), jnum(f.y));
                    m.insert("dx".into(), jnum(f.dx));
                    m.insert("dy".into(), jnum(f.dy));
                    m.insert("dashes".into(), J::Array(f.dashes.iter().map(|v| jnum(*v)).collect()));
                    J::Object(m)
                })
                .collect();
            let mut plain = Map::new();
            plain.insert("origin".into(), J::Array(vec![jnum(0.0), jnum(0.0)]));
            plain.insert("angle".into(), jnum(0.0));
            plain.insert("scale".into(), jnum(scale_of_num(d.scale)));
            plain.insert("name".into(), jstr(&d.pattern));
            plain.insert("families".into(), J::Array(list));
            it.insert("plain".into(), J::Object(plain));
        }
    }
    J::Object(it)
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
}
