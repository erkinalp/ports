//! erosion.js — erosion and sediment control measures (0.14 MW.139): the kinds, the records in a project, their
//! quantities and how they are drawn. The panel is erosion-ui.js (replaced by egui).
//!
//! `state.erosion` = `[{ id 'ec<n>', kind, name, note, phase 'before' | 'during' | 'after', on, geom }]`
//!   geom (line and area kinds) `{ line: object id, of: 'feature' | 'alignment' | 'parcel' | 'pad' }` or
//!   `{ pts: [[x, y]…], closed? }`; geom (point kinds) `{ at: [x, y], angle }`; `on` false = neither drawn nor counted.
//! `state.erosionKinds` = `[{ id 'ek<n>', name, type 'line' | 'point' | 'area', color '#rrggbb', pattern }]`;
//! `state.erosionPlace` = `{ legend?: {x, y}, schedule?: {x, y} }`.

use crate::alignment;
use crate::alignment::{Alignment, Pi};
use crate::featureline;
use crate::geo::P3;
use crate::js::{
    J, arr, fin, hypot, len16, max, min, round, slice16, string_or_empty, strip_controls, test, to_fixed, to_js_string, trim, truthy,
};
use crate::re;
use serde_json::{Map, Value, json};
use std::cmp::Ordering;
use std::collections::HashSet;
use std::f64::consts::PI;

/// The phases a measure is built or kept.
pub const PHASES: [&str; 3] = ["before", "during", "after"];
/// The kinds of measure: along a line, at a point, over an area.
pub const TYPES: [&str; 3] = ["line", "point", "area"];
/// The most measures one project holds.
pub const MAX_MEASURES: usize = 5000;
/// The most own kinds one project holds.
pub const MAX_KINDS: usize = 100;
/// The most points one drawn measure keeps.
pub const MAX_PTS: usize = 2000;
/// Decimals of every length and area: the panel, the plan and the CSV show the same numbers.
pub const NUM: usize = 2;

const BIG: f64 = 1e9;
const OF: [&str; 4] = ["feature", "alignment", "parcel", "pad"];
const MAX_SAMPLES: f64 = 200000.0;
const MAX_MARKS: f64 = 4000.0;
const CH: f64 = 0.85;

/// `PATTERNS[type]`: the looks a kind of that type may have.
pub fn patterns(type_: &str) -> &'static [&'static str] {
    match type_ {
        "line" => &["solid", "dash", "ticks", "circles", "thick", "longdash"],
        "point" => &["circle", "box"],
        "area" => &["dots", "dashes", "lines", "cross"],
        _ => &[],
    }
}

/// A measure kind: a built-in one (no `name`, with its `aci`, `letters` / `long`) or the person's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Kind {
    pub id: String,
    pub name: Option<String>,
    pub type_: String,
    pub color: String,
    /// the DXF colour number of a built-in kind (own kinds carry none)
    pub aci: Option<u32>,
    pub pattern: String,
    /// built-in kinds carry two or three letter tags along the line (silt fence, limit of disturbance)
    pub letters: bool,
    /// the entrance is a long box
    pub long: bool,
}
impl J for Kind {
    fn j(&self) -> Value {
        let mut o = Map::new();
        o.insert("id".into(), self.id.j());
        if let Some(n) = &self.name {
            o.insert("name".into(), n.j());
        }
        o.insert("type".into(), self.type_.j());
        o.insert("color".into(), self.color.j());
        if let Some(a) = self.aci {
            o.insert("aci".into(), a.j());
        }
        o.insert("pattern".into(), self.pattern.j());
        if self.letters {
            o.insert("letters".into(), true.j());
        }
        if self.long {
            o.insert("long".into(), true.j());
        }
        Value::Object(o)
    }
}

fn k(id: &str, type_: &str, color: &str, aci: u32, pattern: &str, letters: bool, long: bool) -> Kind {
    Kind {
        id: id.to_string(),
        name: None,
        type_: type_.to_string(),
        color: color.to_string(),
        aci: Some(aci),
        pattern: pattern.to_string(),
        letters,
        long,
    }
}

/// The built-in kinds (`KINDS`); their names and tags are the language keys `ec.k.<id>` and `ec.tag.<id>`.
pub fn kinds() -> Vec<Kind> {
    vec![
        k("silt-fence", "line", "#d9540a", 30, "ticks", true, false),
        k("fibre-roll", "line", "#8a6d1d", 34, "circles", false, false),
        k("berm", "line", "#9a3fb0", 6, "thick", false, false),
        k("limit", "line", "#c4213a", 1, "longdash", true, false),
        k("inlet", "point", "#1668c7", 5, "box", false, false),
        k("entrance", "point", "#6b6f76", 8, "box", false, true),
        k("check-dam", "point", "#0b7f88", 4, "circle", false, false),
        k("trap", "point", "#1668c7", 5, "circle", false, false),
        k("washout", "point", "#6b6f76", 8, "box", false, false),
        k("matting", "area", "#8a6d1d", 34, "cross", false, false),
        k("seeding", "area", "#2e8b3e", 3, "dots", false, false),
        k("mulch", "area", "#a5622a", 34, "dashes", false, false),
        k("stockpile", "area", "#6b6f76", 8, "lines", false, false),
    ]
}

/// `fin(v)`.
fn is_fin(v: Option<&Value>) -> Option<f64> {
    fin(v)
}
/// `coord(v)`: a finite number within ±BIG.
fn coord(v: Option<&Value>) -> bool {
    is_fin(v).is_some_and(|x| x.abs() <= BIG)
}
/// `text(v, n)`: controls to spaces, trimmed, at most n UTF-16 units.
fn text(v: Option<&Value>, n: usize) -> String {
    slice16(trim(&strip_controls(&string_or_empty(v), " ")), n)
}
/// `refId(v)`: an object id a geom may point at.
fn ref_id(v: Option<&Value>) -> bool {
    v.and_then(Value::as_str).is_some_and(|s| test(re!(r"^[A-Za-z0-9_.:-]{1,64}$"), s))
}

/// One measure's geometry.
#[derive(Clone, Debug, PartialEq)]
pub enum Geom {
    /// along a feature line, alignment, parcel or pad
    Line { line: String, of: String },
    /// drawn points (a line, or a closed outline)
    Pts { pts: Vec<(f64, f64)>, closed: bool },
    /// a point and its turn in degrees
    At { at: (f64, f64), angle: f64 },
}
impl J for Geom {
    fn j(&self) -> Value {
        match self {
            Geom::Line { line, of } => json!({ "line": line, "of": of }),
            Geom::Pts { pts, closed } => {
                let pts_v: Vec<Value> = pts.iter().map(|(x, y)| json!([crate::js::jnum(*x), crate::js::jnum(*y)])).collect();
                let mut o = Map::new();
                o.insert("pts".into(), Value::Array(pts_v));
                if *closed {
                    o.insert("closed".into(), true.j());
                }
                Value::Object(o)
            }
            Geom::At { at, angle } => json!({ "at": [crate::js::jnum(at.0), crate::js::jnum(at.1)], "angle": crate::js::jnum(*angle) }),
        }
    }
}

/// One erosion and sediment control measure in a project.
#[derive(Clone, Debug, PartialEq)]
pub struct Erosion {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub note: String,
    pub phase: String,
    pub on: bool,
    pub geom: Geom,
}
impl J for Erosion {
    fn j(&self) -> Value {
        json!({
            "id": self.id, "kind": self.kind, "name": self.name, "note": self.note, "phase": self.phase,
            "on": self.on, "geom": self.geom.j(),
        })
    }
}

/// Where the legend and the schedule tables sit on the plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub legend: Option<(f64, f64)>,
    pub schedule: Option<(f64, f64)>,
}
impl J for Place {
    fn j(&self) -> Value {
        let mut o = Map::new();
        if let Some((x, y)) = self.legend {
            o.insert("legend".into(), json!({ "x": crate::js::jnum(x), "y": crate::js::jnum(y) }));
        }
        if let Some((x, y)) = self.schedule {
            o.insert("schedule".into(), json!({ "x": crate::js::jnum(x), "y": crate::js::jnum(y) }));
        }
        Value::Object(o)
    }
}

fn geom_of(g: &Value) -> Option<Geom> {
    let line_ok = g.get("line").is_some_and(|l| ref_id(Some(l)));
    let of_val = g.get("of").and_then(Value::as_str);
    if line_ok
        && of_val.is_some_and(|o| OF.contains(&o))
        && let (Some(line), Some(of)) = (g.get("line").and_then(Value::as_str), of_val)
    {
        return Some(Geom::Line { line: line.to_string(), of: of.to_string() });
    }
    if let Some(pts_v) = g.get("pts").and_then(Value::as_array) {
        let mut pts: Vec<(f64, f64)> = Vec::new();
        for q in pts_v.iter().take(MAX_PTS) {
            let Some(qa) = q.as_array() else { continue };
            let (Some(x), Some(y)) = (qa.first(), qa.get(1)) else { continue };
            if coord(Some(x))
                && coord(Some(y))
                && let (Some(x), Some(y)) = (is_fin(Some(x)), is_fin(Some(y)))
            {
                pts.push((x, y));
            }
        }
        if pts.len() >= 2 {
            let closed = g.get("closed") == Some(&Value::Bool(true)) && pts.len() >= 3;
            return Some(Geom::Pts { pts, closed });
        }
        return None;
    }
    if let Some(at) = g.get("at").and_then(Value::as_array) {
        let (Some(x), Some(y)) = (at.first(), at.get(1)) else { return None };
        if coord(Some(x))
            && coord(Some(y))
            && let (Some(x), Some(y)) = (is_fin(Some(x)), is_fin(Some(y)))
        {
            let angle = is_fin(g.get("angle")).map_or(0.0, |a| ((a % 360.0) + 360.0) % 360.0);
            return Some(Geom::At { at: (x, y), angle });
        }
    }
    None
}

/// `cleanErosion(o)` (untrusted: the project file).
pub fn clean_erosion(o: &Value) -> Option<Erosion> {
    if !o.is_object() {
        return None;
    }
    let kind = o.get("kind").and_then(Value::as_str).filter(|s| test(re!(r"^([a-z-]{2,20}|ek\d{1,16})$"), s))?;
    let g = o.get("geom")?;
    if !matches!(g, Value::Object(_) | Value::Array(_)) {
        return None;
    }
    let geom = geom_of(g)?;
    let id = crate::js::string_of(o.get("id"));
    let id = if test(re!(r"^ec\d{1,16}$"), &id) { id } else { String::new() };
    let phase = o.get("phase").and_then(Value::as_str).filter(|p| PHASES.contains(p)).unwrap_or("during").to_string();
    Some(Erosion {
        id,
        kind: kind.to_string(),
        name: text(o.get("name"), 80),
        note: text(o.get("note"), 400),
        phase,
        on: o.get("on") != Some(&Value::Bool(false)),
        geom,
    })
}

/// `cleanErosionKind(o)` (untrusted): the person's own kinds.
pub fn clean_erosion_kind(o: &Value) -> Option<Kind> {
    if !o.is_object() {
        return None;
    }
    let type_ = o.get("type").and_then(Value::as_str).filter(|t| TYPES.contains(t))?;
    let name = text(o.get("name"), 60);
    if name.is_empty() {
        return None;
    }
    let raw_color = crate::js::string_of(o.get("color"));
    let color = if test(re!(r"^#[0-9a-f]{6}$", i), &raw_color) { raw_color.to_ascii_lowercase() } else { "#6b6f76".to_string() };
    let pats = patterns(type_);
    let pattern = o
        .get("pattern")
        .and_then(Value::as_str)
        .filter(|p| pats.contains(p))
        .unwrap_or(pats.first().copied().unwrap_or("solid"))
        .to_string();
    let id = crate::js::string_of(o.get("id"));
    let id = if test(re!(r"^ek\d{1,16}$"), &id) { id } else { String::new() };
    Some(Kind { id, name: Some(name), type_: type_.to_string(), color, aci: None, pattern, letters: false, long: false })
}

/// `cleanErosionPlace(o)` (untrusted): the legend and schedule anchors.
pub fn clean_erosion_place(o: &Value) -> Option<Place> {
    if !o.is_object() {
        return None;
    }
    let at = |key: &str| -> Option<(f64, f64)> {
        let v = o.get(key)?;
        let x = v.get("x")?;
        let y = v.get("y")?;
        if coord(Some(x)) && coord(Some(y)) { Some((is_fin(Some(x))?, is_fin(Some(y))?)) } else { None }
    };
    let legend = at("legend");
    let schedule = at("schedule");
    if legend.is_none() && schedule.is_none() { None } else { Some(Place { legend, schedule }) }
}

/// `readKind`: a kind as stored in the state (trusted).
fn read_kind(o: &Value) -> Kind {
    Kind {
        id: string_or_empty(o.get("id")),
        name: o.get("name").and_then(Value::as_str).map(str::to_string),
        type_: string_or_empty(o.get("type")),
        color: string_or_empty(o.get("color")),
        aci: o.get("aci").and_then(Value::as_f64).filter(|v| v.is_finite()).map(|v| v as u32),
        pattern: string_or_empty(o.get("pattern")),
        letters: o.get("letters") == Some(&Value::Bool(true)),
        long: o.get("long") == Some(&Value::Bool(true)),
    }
}

/// `kindsOf(state)`: the built-in kinds, then the person's own.
pub fn kinds_of(state: &Value) -> Vec<Kind> {
    let mut out = kinds();
    out.extend(arr(state.get("erosionKinds")).iter().map(read_kind));
    out
}

/// `kindById(state, id)`: a built-in kind first, then an own one.
pub fn kind_by_id(state: &Value, id: &str) -> Option<Kind> {
    kinds().into_iter().find(|k| k.id == id).or_else(|| arr(state.get("erosionKinds")).iter().map(read_kind).find(|k| k.id == id))
}

fn kind_has_name(kind: &Kind) -> bool {
    kind.name.as_deref().is_some_and(|n| !n.is_empty())
}

/// `kindName(kind, words)`: the language's for a built-in kind, the person's own words for theirs.
pub fn kind_name(kind: &Kind, words: &Words) -> String {
    match &kind.name {
        Some(n) if !n.is_empty() => n.clone(),
        _ => words.kind(&kind.id),
    }
}

/// `kindTag(kind, words)`: two or three letters in capitals for the plan.
pub fn kind_tag(kind: &Kind, words: &Words) -> String {
    let Some(name) = kind.name.as_deref().filter(|n| !n.is_empty()) else { return words.tag(&kind.id) };
    let parts: Vec<&str> = name.split_whitespace().collect();
    let s = if parts.len() > 1 {
        let a = parts.first().and_then(|p| p.chars().next()).unwrap_or(' ');
        let b = parts.get(1).and_then(|p| p.chars().next()).unwrap_or(' ');
        format!("{a}{b}")
    } else {
        parts.first().map(|p| p.chars().take(2).collect::<String>()).unwrap_or_default()
    };
    s.to_uppercase()
}

fn clean_layer(s: &str) -> String {
    let up = s.to_uppercase();
    let mut rep = String::with_capacity(up.len());
    let mut in_run = false;
    for c in up.chars() {
        if c.is_ascii_uppercase() || c.is_ascii_digit() {
            rep.push(c);
            in_run = false;
        } else if !in_run {
            rep.push('-');
            in_run = true;
        }
    }
    let trimmed = rep.trim_matches('-');
    slice16(&format!("EC-{trimmed}"), 31)
}

/// `layerOf(state, kind)`: the DXF / DWG layer of a kind, `EC-<KIND>`; an own kind uses its name when it can be
/// written in A–Z 0–9, else its id.
pub fn layer_of(state: &Value, kind: &Kind) -> String {
    if !kind_has_name(kind) {
        return clean_layer(&kind.id);
    }
    let name = kind.name.clone().unwrap_or_default();
    let cleaned = clean_layer(&name);
    let mut taken: Vec<String> = kinds().iter().map(|k| clean_layer(&k.id)).collect();
    taken.push("EC-LEGEND".to_string());
    taken.push("EC-SCHEDULE".to_string());
    let own: Vec<Kind> = arr(state.get("erosionKinds")).iter().map(read_kind).collect();
    let idx = own.iter().position(|k| k.id == kind.id);
    let before = match idx {
        Some(i) => own.iter().take(i),
        None => own.iter().take(own.len().saturating_sub(1)),
    };
    for k in before {
        taken.push(clean_layer(k.name.as_deref().unwrap_or("")));
    }
    let non_printable = name.chars().any(|c| !('\u{20}'..='\u{7e}').contains(&c));
    if cleaned == "EC-" || non_printable || taken.contains(&cleaned) { clean_layer(&kind.id) } else { cleaned }
}

/// `aciOf(color)`: the nearest of a few DXF colour numbers to a #rrggbb.
pub fn aci_of(color: &str) -> u32 {
    const T: [(u32, f64, f64, f64); 9] = [
        (1, 255.0, 0.0, 0.0),
        (2, 255.0, 255.0, 0.0),
        (3, 0.0, 200.0, 0.0),
        (4, 0.0, 200.0, 200.0),
        (5, 0.0, 0.0, 255.0),
        (6, 255.0, 0.0, 255.0),
        (30, 255.0, 127.0, 0.0),
        (34, 150.0, 100.0, 30.0),
        (8, 128.0, 128.0, 128.0),
    ];
    let hex = color.strip_prefix('#').unwrap_or(color);
    let n = u32::from_str_radix(hex, 16).unwrap_or(0);
    let (r, g, b) = (((n >> 16) & 255) as f64, ((n >> 8) & 255) as f64, (n & 255) as f64);
    let mut best = 7u32;
    let mut d = f64::INFINITY;
    for (i, rr, gg, bb) in T {
        let e = (r - rr) * (r - rr) + (g - gg) * (g - gg) + (b - bb) * (b - bb);
        if e < d {
            d = e;
            best = i;
        }
    }
    best
}

// ------------------------------------------------------------------ geometry

fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    hypot(b.0 - a.0, b.1 - a.1)
}

/// `planLength(pts, closed)`.
pub fn plan_length(pts: &[(f64, f64)], closed: bool) -> f64 {
    let mut l = 0.0;
    for pair in pts.windows(2) {
        if let [a, b] = pair {
            l += dist(*a, *b);
        }
    }
    if closed
        && pts.len() > 2
        && let (Some(a), Some(b)) = (pts.first(), pts.last())
    {
        l += dist(*b, *a);
    }
    l
}

/// `planArea(pts)`: the plan area of the closed shape (relative to its first point).
pub fn plan_area(pts: &[(f64, f64)]) -> f64 {
    if pts.len() < 3 {
        return 0.0;
    }
    let Some(&o) = pts.first() else { return 0.0 };
    let mut a = 0.0;
    let n = pts.len();
    for i in 0..n {
        let Some(&p) = pts.get(i) else { continue };
        let Some(&q) = pts.get((i + 1) % n) else { continue };
        a += (p.0 - o.0) * (q.1 - o.1) - (q.0 - o.0) * (p.1 - o.1);
    }
    a.abs() / 2.0
}

/// `curvedArea`: the area of a closed outline whose vertices may carry a bulge (shoelace plus each arc's segment).
fn curved_area(pts: &[P3], bulges: &[f64]) -> f64 {
    let Some(&o) = pts.first() else { return 0.0 };
    let n = pts.len();
    let mut a = 0.0;
    for i in 0..n {
        let Some(&p) = pts.get(i) else { continue };
        let Some(&q) = pts.get((i + 1) % n) else { continue };
        let arc = featureline::arc_of(p, q, bulges.get(i).copied().unwrap_or(0.0));
        a += ((p.x - o.x) * (q.y - o.y) - (q.x - o.x) * (p.y - o.y)) / 2.0;
        if let Some(ar) = arc {
            a += (ar.r * ar.r * (ar.sweep - ar.sweep.sin())) / 2.0;
        }
    }
    a.abs()
}

/// A resolved point of a measure's geometry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rpt {
    pub x: f64,
    pub y: f64,
    pub z: Option<f64>,
}
impl J for Rpt {
    fn j(&self) -> Value {
        let mut o = Map::new();
        o.insert("x".into(), crate::js::jnum(self.x));
        o.insert("y".into(), crate::js::jnum(self.y));
        if let Some(z) = self.z {
            o.insert("z".into(), crate::js::jnum(z));
        }
        Value::Object(o)
    }
}

/// `resolveGeom(project, rec)`: the measure's points and its own lengths / areas, or None when the line it follows is
/// gone.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub pts: Vec<Rpt>,
    pub closed: bool,
    pub own_plan: Option<f64>,
    pub name: String,
    pub own_area: Option<f64>,
    pub own_3d: Option<f64>,
}
impl J for Resolved {
    fn j(&self) -> Value {
        let mut o = Map::new();
        o.insert("pts".into(), self.pts.j());
        o.insert("closed".into(), self.closed.j());
        if let Some(v) = self.own_plan {
            o.insert("ownPlan".into(), crate::js::jnum(v));
        }
        o.insert("name".into(), self.name.j());
        if let Some(v) = self.own_area {
            o.insert("ownArea".into(), crate::js::jnum(v));
        }
        if let Some(v) = self.own_3d {
            o.insert("own3d".into(), crate::js::jnum(v));
        }
        Value::Object(o)
    }
}

fn list_of<'a>(state: &'a Value, of: &str) -> Option<&'a [Value]> {
    let key = match of {
        "feature" => "features",
        "alignment" => "alignments",
        "parcel" => "parcels",
        "pad" => "pads",
        _ => return None,
    };
    Some(arr(state.get(key)))
}

fn alignment_of(src: &Value) -> Option<Alignment> {
    let pis: Vec<Pi> = arr(src.get("pis")).iter().map(alignment::read_pi).collect();
    let start = crate::js::number_or0(src.get("start"));
    let al = alignment::build_alignment(&pis, start);
    if al.ok() { Some(al) } else { None }
}

/// `resolveGeom(project, rec)`.
pub fn resolve_geom(state: &Value, rec: &Erosion) -> Option<Resolved> {
    match &rec.geom {
        Geom::At { at, .. } => Some(Resolved {
            pts: vec![Rpt { x: at.0, y: at.1, z: None }],
            closed: false,
            own_plan: None,
            name: String::new(),
            own_area: None,
            own_3d: None,
        }),
        Geom::Pts { pts, closed } => Some(Resolved {
            pts: pts.iter().map(|(x, y)| Rpt { x: *x, y: *y, z: None }).collect(),
            closed: *closed,
            own_plan: None,
            name: String::new(),
            own_area: None,
            own_3d: None,
        }),
        Geom::Line { line, of } => {
            let src = list_of(state, of)?.iter().find(|q| q.get("id").and_then(Value::as_str) == Some(line.as_str()))?;
            let name = src.get("name").filter(|v| truthy(Some(*v))).map(to_js_string).unwrap_or_default();
            if of == "alignment" {
                let al = alignment_of(src)?;
                let unit = if state.get("units").and_then(Value::as_str) == Some("m") { 1.0 } else { 3.0 };
                let poly = al.polyline(max(al.length / 2000.0, unit), PI / 360.0);
                return Some(Resolved {
                    pts: poly.iter().map(|(x, y, _)| Rpt { x: *x, y: *y, z: None }).collect(),
                    closed: false,
                    own_plan: Some(al.length),
                    name,
                    own_area: None,
                    own_3d: None,
                });
            }
            let src_pts = src.get("pts").and_then(Value::as_array)?;
            if src_pts.len() < 2 {
                return None;
            }
            let closed = of == "parcel" || of == "pad" || src.get("closed") == Some(&Value::Bool(true));
            let mut line_pts: Vec<P3> = Vec::with_capacity(src_pts.len());
            let mut bulges: Vec<f64> = Vec::with_capacity(src_pts.len());
            let mut has_b = false;
            let mut all_z = true;
            for p in src_pts {
                let x = crate::js::numf(p.get("x"));
                let y = crate::js::numf(p.get("y"));
                let zf = fin(p.get("z"));
                if zf.is_none() {
                    all_z = false;
                }
                line_pts.push(P3 { x, y, z: zf.unwrap_or(0.0) });
                let bv = p.get("b").filter(|v| truthy(Some(*v)));
                if bv.is_some() {
                    has_b = true;
                }
                bulges.push(featureline::ok_bulge(bv.and_then(Value::as_f64)));
            }
            let line_closed = closed && (src_pts.len() >= 3 || has_b);
            let mut flat = featureline::flatten_bulged(&line_pts, &bulges, line_closed);
            if line_closed {
                flat.pop();
            }
            let n = line_pts.len();
            let m = if line_closed { n } else { n.saturating_sub(1) };
            let mut own_plan = 0.0;
            let mut own_3d = 0.0;
            for i in 0..m {
                let Some(&a) = line_pts.get(i) else { continue };
                let Some(&b) = line_pts.get((i + 1) % n) else { continue };
                let chord = hypot(b.x - a.x, b.y - a.y);
                let len = featureline::arc_of(a, b, bulges.get(i).copied().unwrap_or(0.0)).map_or(chord, |ar| ar.l);
                own_plan += len;
                own_3d += hypot(len, b.z - a.z);
            }
            let pts: Vec<Rpt> = flat.iter().map(|p| Rpt { x: p.x, y: p.y, z: if of == "feature" { Some(p.z) } else { None } }).collect();
            Some(Resolved {
                pts,
                closed: line_closed,
                own_plan: Some(own_plan),
                name,
                own_area: if line_closed { Some(curved_area(&line_pts, &bulges)) } else { None },
                own_3d: if of == "feature" && all_z { Some(own_3d) } else { None },
            })
        }
    }
}

/// `drapedLength(pts, closed, zAt, step)`: the length along the ground of a polyline, sampled every `step`; None when
/// any sample is off the surface.
pub fn draped_length(pts: &[(f64, f64)], closed: bool, z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>, step: f64) -> Option<f64> {
    let z_at = z_at?;
    if pts.len() < 2 {
        return None;
    }
    let mut p: Vec<(f64, f64)> = pts.to_vec();
    if closed && let Some(&first) = pts.first() {
        p.push(first);
    }
    let s = max(step, plan_length(pts, closed) / MAX_SAMPLES);
    let first = *p.first()?;
    let z0 = z_at(first.0, first.1);
    if !z0.is_some_and(f64::is_finite) {
        return None;
    }
    let mut z0 = z0.unwrap_or(f64::NAN);
    let mut total = 0.0;
    for i in 1..p.len() {
        let Some(&a) = p.get(i.saturating_sub(1)) else { continue };
        let Some(&b) = p.get(i) else { continue };
        let l = dist(a, b);
        let n = max(1.0, (l / s).ceil());
        let ni = crate::js::usize_of(n).unwrap_or(1);
        for k in 1..=ni {
            let kf = k as f64;
            let x = a.0 + ((b.0 - a.0) * kf) / n;
            let y = a.1 + ((b.1 - a.1) * kf) / n;
            let Some(z) = z_at(x, y).filter(|z| z.is_finite()) else { return None };
            total += hypot(l / n, z - z0);
            z0 = z;
        }
    }
    Some(total)
}

/// `Measure`: one measure's quantity.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Measure {
    pub length: Option<f64>,
    pub basis: Option<String>,
    pub area: Option<f64>,
    pub closed: bool,
    pub problem: Option<String>,
}
impl J for Measure {
    fn j(&self) -> Value {
        let mut o = Map::new();
        o.insert("length".into(), self.length.map_or(Value::Null, |v| crate::js::jnum(v)));
        o.insert("basis".into(), self.basis.as_deref().map_or(Value::Null, |s| Value::String(s.to_string())));
        o.insert("area".into(), self.area.map_or(Value::Null, |v| crate::js::jnum(v)));
        o.insert("closed".into(), self.closed.j());
        o.insert("problem".into(), self.problem.as_deref().map_or(Value::Null, |s| Value::String(s.to_string())));
        Value::Object(o)
    }
}

/// `measureErosion(project, rec, kind, { zAt })`: the measure's quantity; `zAt` is the ground (None = no surface).
pub fn measure_erosion(state: &Value, rec: &Erosion, kind: &Kind, z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>) -> Measure {
    let mut out = Measure::default();
    if kind.type_ == "point" {
        return out;
    }
    let Some(g) = resolve_geom(state, rec) else {
        out.problem = Some("gone".to_string());
        return out;
    };
    if kind.type_ == "area" {
        out.closed = g.closed || (matches!(&rec.geom, Geom::Pts { .. }) && g.pts.len() >= 3);
        if !out.closed {
            out.problem = Some("open".to_string());
            return out;
        }
        out.area = Some(g.own_area.unwrap_or_else(|| plan_area(&xy_of(&g.pts))));
        return out;
    }
    let p = xy_of(&g.pts);
    let shut = g.closed
        || (p.len() > 3
            && match (p.first(), p.last()) {
                (Some(a), Some(b)) => dist(*a, *b) < 1e-6,
                _ => false,
            });
    out.closed = shut;
    if let Some(own3d) = g.own_3d.filter(|v| v.is_finite()) {
        out.length = Some(own3d);
        out.basis = Some("line".to_string());
    } else {
        let step = if state.get("units").and_then(Value::as_str) == Some("m") { 0.25 } else { 1.0 };
        match draped_length(&p, g.closed, z_at, step) {
            Some(d) => {
                out.length = Some(d);
                out.basis = Some("ground".to_string());
            }
            None => {
                out.length = Some(g.own_plan.unwrap_or_else(|| plan_length(&p, g.closed)));
                out.basis = Some("plan".to_string());
            }
        }
    }
    if shut {
        out.area = Some(g.own_area.unwrap_or_else(|| plan_area(&p)));
    }
    out
}

fn xy_of(pts: &[Rpt]) -> Vec<(f64, f64)> {
    pts.iter().map(|p| (p.x, p.y)).collect()
}

/// One schedule row: a phase and a kind, its count, length / area and problems.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub phase: String,
    pub kind: String,
    pub name: String,
    pub type_: String,
    pub count: usize,
    pub length: Option<f64>,
    pub area: Option<f64>,
    pub basis: Option<String>,
    pub problems: usize,
}
impl J for Row {
    fn j(&self) -> Value {
        let mut o = Map::new();
        o.insert("phase".into(), self.phase.j());
        o.insert("kind".into(), self.kind.j());
        o.insert("name".into(), self.name.j());
        o.insert("type".into(), self.type_.j());
        o.insert("count".into(), self.count.j());
        o.insert("length".into(), self.length.map_or(Value::Null, |v| crate::js::jnum(v)));
        o.insert("area".into(), self.area.map_or(Value::Null, |v| crate::js::jnum(v)));
        o.insert("basis".into(), self.basis.as_deref().map_or(Value::Null, |s| Value::String(s.to_string())));
        o.insert("problems".into(), self.problems.j());
        Value::Object(o)
    }
}

/// The total disturbed area (the limit of disturbance outlines).
#[derive(Clone, Debug, PartialEq)]
pub struct Disturbed {
    pub state: &'static str,
    pub area: Option<f64>,
    pub open: usize,
}
impl J for Disturbed {
    fn j(&self) -> Value {
        let mut o = Map::new();
        o.insert("state".into(), self.state.j());
        o.insert("area".into(), self.area.map_or(Value::Null, |v| crate::js::jnum(v)));
        o.insert("open".into(), self.open.j());
        Value::Object(o)
    }
}

/// `erosionSchedule`: the schedule's rows, the disturbed area and every measure's quantity by id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Schedule {
    pub rows: Vec<Row>,
    pub disturbed: Disturbed,
    pub items: Vec<(String, Measure)>,
}
impl Schedule {
    /// `sched.items.get(id)`.
    pub fn item(&self, id: &str) -> Option<&Measure> {
        self.items.iter().find(|(k, _)| k.as_str() == id).map(|(_, m)| m)
    }
    fn set_item(&mut self, id: &str, m: Measure) {
        if let Some(pair) = self.items.iter_mut().find(|(k, _)| k == id) {
            pair.1 = m;
        } else {
            self.items.push((id.to_string(), m));
        }
    }
}
impl J for Schedule {
    fn j(&self) -> Value {
        let mut items = Map::new();
        for (id, m) in &self.items {
            items.insert(id.clone(), m.j());
        }
        let mut o = Map::new();
        o.insert("rows".into(), self.rows.j());
        o.insert("disturbed".into(), self.disturbed.j());
        o.insert("items".into(), Value::Object(items));
        Value::Object(o)
    }
}
impl Default for Disturbed {
    fn default() -> Self {
        Disturbed { state: "none", area: None, open: 0 }
    }
}

/// `erosionSchedule(project, { zAt })`.
pub fn erosion_schedule(state: &Value, z_at: Option<&dyn Fn(f64, f64) -> Option<f64>>) -> Schedule {
    let kinds = kinds_of(state);
    let mut sched = Schedule::default();
    let mut rows: Vec<(String, Row)> = Vec::new();
    let mut area = 0.0;
    let mut closed = 0usize;
    let mut open = 0usize;
    for rv in arr(state.get("erosion")) {
        let Some(rec) = clean_erosion(rv) else { continue };
        let Some(kind) = kind_by_id(state, &rec.kind) else { continue };
        let m = measure_erosion(state, &rec, &kind, z_at);
        sched.set_item(&rec.id, m.clone());
        if !rec.on {
            continue;
        }
        let key = format!("{}|{}", rec.phase, rec.kind);
        let idx = rows.iter().position(|(k, _)| *k == key);
        let pos = match idx {
            Some(i) => i,
            None => {
                rows.push((
                    key,
                    Row {
                        phase: rec.phase.clone(),
                        kind: rec.kind.clone(),
                        name: kind.name.clone().unwrap_or_default(),
                        type_: kind.type_.clone(),
                        count: 0,
                        length: if kind.type_ == "line" { Some(0.0) } else { None },
                        area: if kind.type_ == "area" { Some(0.0) } else { None },
                        basis: None,
                        problems: 0,
                    },
                ));
                rows.len().saturating_sub(1)
            }
        };
        let Some((_, row)) = rows.get_mut(pos) else { continue };
        if m.problem.is_some() {
            row.problems += 1;
            continue;
        }
        row.count += 1;
        if kind.type_ == "line" {
            row.length = Some(row.length.unwrap_or(0.0) + m.length.unwrap_or(0.0));
            row.basis = if row.basis.is_none() || row.basis == m.basis { m.basis.clone() } else { Some("mixed".to_string()) };
        }
        if kind.type_ == "area" {
            row.area = Some(row.area.unwrap_or(0.0) + m.area.unwrap_or(0.0));
        }
        if rec.kind == "limit" {
            if m.closed {
                closed += 1;
                area += m.area.unwrap_or(0.0);
            } else {
                open += 1;
            }
        }
    }
    let at = |r: &Row| -> f64 {
        let pi = PHASES.iter().position(|p| *p == r.phase).map_or(-1, |i| i as i64);
        let ki = kinds.iter().position(|k| k.id == r.kind).map_or(-1, |i| i as i64);
        (pi * 1000 + ki) as f64
    };
    let mut out_rows: Vec<Row> = rows.into_iter().map(|(_, r)| r).collect();
    out_rows.sort_by(|a, b| at(a).partial_cmp(&at(b)).unwrap_or(Ordering::Equal));
    sched.rows = out_rows;
    sched.disturbed = if open > 0 {
        Disturbed { state: "open", area: None, open }
    } else if closed > 0 {
        Disturbed { state: "closed", area: Some(area), open: 0 }
    } else {
        Disturbed { state: "none", area: None, open: 0 }
    };
    sched
}

// ------------------------------------------------------------------ the schedule as text

fn n2(v: Option<f64>) -> String {
    v.filter(|x| x.is_finite()).map_or_else(String::new, |x| to_fixed(x, NUM))
}

/// `scheduleRows(sched, words)`: six text cells per row (phase, measure, count, length, area, basis).
pub fn schedule_rows(sched: &Schedule, words: &Words) -> Vec<[String; 6]> {
    sched
        .rows
        .iter()
        .map(|r| {
            [
                words.phase(&r.phase),
                if !r.name.is_empty() { r.name.clone() } else { words.kind(&r.kind) },
                r.count.to_string(),
                n2(r.length),
                n2(r.area),
                r.basis.as_deref().map_or_else(String::new, |b| words.basis(b)),
            ]
        })
        .collect()
}

/// `disturbedText(sched, words)`.
pub fn disturbed_text(sched: &Schedule, words: &Words) -> String {
    match sched.disturbed.state {
        "closed" => n2(sched.disturbed.area),
        "open" => words.not_closed(),
        _ => String::new(),
    }
}

/// `csvCell(v)` (util.js): a formula guard, then RFC 4180 quoting.
fn csv_cell(v: &str) -> String {
    let mut s = v.to_string();
    if s.chars().next().is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r')) {
        s = format!("'{s}");
    }
    if s.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

fn plain_number(s: &str) -> bool {
    let mut parts = s.splitn(2, '.');
    let a = parts.next().unwrap_or("");
    if a.is_empty() || !a.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    match parts.next() {
        None => true,
        Some(b) => !b.is_empty() && b.bytes().all(|d| d.is_ascii_digit()),
    }
}

/// `scheduleCsv(sched, words)`.
pub fn schedule_csv(sched: &Schedule, words: &Words) -> String {
    let mut lines: Vec<Vec<String>> = vec![words.head.to_vec()];
    for r in schedule_rows(sched, words) {
        lines.push(r.to_vec());
    }
    if sched.disturbed.state != "none" {
        lines.push(vec![String::new(), words.disturbed(), String::new(), String::new(), disturbed_text(sched, words), String::new()]);
    }
    let body = lines
        .iter()
        .map(|r| r.iter().map(|c| if plain_number(c) { c.clone() } else { csv_cell(c) }).collect::<Vec<_>>().join(","))
        .collect::<Vec<_>>()
        .join("\r\n");
    format!("{body}\r\n")
}

// ------------------------------------------------------------------ drawing: plain lines and text

fn poly(layer: &str, pts: &[(f64, f64)], closed: bool) -> Value {
    let pts_v: Vec<Value> = pts.iter().map(|(x, y)| json!({ "x": crate::js::jnum(*x), "y": crate::js::jnum(*y) })).collect();
    let mut o = Map::new();
    o.insert("layer".into(), layer.j());
    o.insert("kind".into(), "poly".j());
    o.insert("pts".into(), Value::Array(pts_v));
    if closed {
        o.insert("closed".into(), true.j());
    }
    Value::Object(o)
}

fn word(layer: &str, x: f64, y: f64, mm: f64, text: &str, align: &str, rot: f64, mask: bool) -> Value {
    let mut o = Map::new();
    o.insert("layer".into(), layer.j());
    o.insert("kind".into(), "text".j());
    o.insert("x".into(), crate::js::jnum(x));
    o.insert("y".into(), crate::js::jnum(y));
    o.insert("mm".into(), crate::js::jnum(mm));
    o.insert("rot".into(), crate::js::jnum(rot));
    o.insert("text".into(), text.j());
    o.insert("align".into(), align.j());
    o.insert("middle".into(), true.j());
    if mask {
        o.insert("mask".into(), true.j());
    }
    Value::Object(o)
}

fn ring(layer: &str, c: (f64, f64), r: f64, n: usize) -> Value {
    let pts: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let a = (2.0 * PI * (i as f64)) / (n as f64);
            (c.0 + r * a.cos(), c.1 + r * a.sin())
        })
        .collect();
    poly(layer, &pts, true)
}

#[derive(Clone, Copy)]
struct WalkAt {
    x: f64,
    y: f64,
    dx: f64,
    dy: f64,
    i: usize,
}

/// `walker(P)`: a walker along a polyline; `at(s)` gives the point and direction, `part(s0, s1)` the piece.
struct Walker {
    p: Vec<(f64, f64)>,
    s: Vec<f64>,
}
impl Walker {
    fn new(p: &[(f64, f64)]) -> Walker {
        let mut s = vec![0.0];
        for i in 1..p.len() {
            let prev = s.get(i.saturating_sub(1)).copied().unwrap_or(0.0);
            let add = match (p.get(i.saturating_sub(1)), p.get(i)) {
                (Some(a), Some(b)) => dist(*a, *b),
                _ => 0.0,
            };
            s.push(prev + add);
        }
        Walker { p: p.to_vec(), s }
    }
    fn length(&self) -> f64 {
        self.s.last().copied().unwrap_or(0.0)
    }
    fn at(&self, s: f64) -> WalkAt {
        let n = self.p.len();
        if n == 0 {
            return WalkAt { x: f64::NAN, y: f64::NAN, dx: 1.0, dy: 0.0, i: 0 };
        }
        if n == 1 {
            let a = self.p.first().copied().unwrap_or((f64::NAN, f64::NAN));
            return WalkAt { x: a.0, y: a.1, dx: 1.0, dy: 0.0, i: 0 };
        }
        let mut lo = 0usize;
        let mut hi = n - 1;
        while hi.saturating_sub(lo) > 1 {
            let mid = (lo + hi) / 2;
            if self.s.get(mid).copied().unwrap_or(0.0) <= s {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let a = self.p.get(lo).copied().unwrap_or((f64::NAN, f64::NAN));
        let b = self.p.get(hi).copied().unwrap_or((f64::NAN, f64::NAN));
        let slo = self.s.get(lo).copied().unwrap_or(0.0);
        let shi = self.s.get(hi).copied().unwrap_or(0.0);
        let l = shi - slo;
        let t = if l > 0.0 { (s - slo) / l } else { 0.0 };
        WalkAt {
            x: a.0 + (b.0 - a.0) * t,
            y: a.1 + (b.1 - a.1) * t,
            dx: if l > 0.0 { (b.0 - a.0) / l } else { 1.0 },
            dy: if l > 0.0 { (b.1 - a.1) / l } else { 0.0 },
            i: hi,
        }
    }
    fn part(&self, s0: f64, s1: f64) -> Vec<(f64, f64)> {
        let a = self.at(s0);
        let b = self.at(min(s1, self.length()));
        let mut out = vec![(a.x, a.y)];
        for i in a.i..b.i {
            if let Some(p) = self.p.get(i) {
                out.push(*p);
            }
        }
        out.push((b.x, b.y));
        out
    }
}

fn upright(dx: f64, dy: f64) -> f64 {
    let mut r = dy.atan2(dx);
    if r > PI / 2.0 {
        r -= PI;
    } else if r < -PI / 2.0 {
        r += PI;
    }
    r
}

/// `linePattern`: a line measure's look along `pts`; `u` = model units for one paper millimetre.
pub fn line_pattern(layer: &str, pts: &[(f64, f64)], closed: bool, pattern: &str, tag: &str, u: f64) -> Vec<Value> {
    let mut p: Vec<(f64, f64)> = pts.to_vec();
    if closed && let Some(&first) = pts.first() {
        p.push(first);
    }
    let w = Walker::new(&p);
    let wl = w.length();
    let mut out: Vec<Value> = Vec::new();
    if !(wl > 0.0) {
        return out;
    }
    let every = |step: f64| max(step * u, wl / MAX_MARKS);
    let letters = |out: &mut Vec<Value>, spacing: f64, half: f64| {
        if tag.is_empty() {
            return;
        }
        let n = max(1.0, min(200.0, round(wl / (spacing * u))));
        let ni = crate::js::usize_of(n).unwrap_or(1);
        for i in 0..ni {
            let q = w.at(((i as f64 + 0.5) * wl) / (ni as f64));
            out.push(word(layer, q.x - q.dy * half * u, q.y + q.dx * half * u, 1.8, tag, "center", upright(q.dx, q.dy), true));
        }
    };
    if pattern == "ticks" {
        out.push(poly(layer, &p, false));
        let step = every(2.5);
        let mut s = step / 2.0;
        while s < wl {
            let q = w.at(s);
            out.push(poly(layer, &[(q.x, q.y), (q.x + q.dy * 1.2 * u, q.y - q.dx * 1.2 * u)], false));
            s += step;
        }
        letters(&mut out, 30.0, 2.0);
    } else if pattern == "circles" {
        let step = every(2.0);
        let mut s = min(step / 2.0, wl / 2.0);
        while s < wl {
            let q = w.at(s);
            out.push(ring(layer, (q.x, q.y), 0.9 * u, 8));
            s += step;
        }
        out.push(poly(layer, &p, false));
    } else if pattern == "thick" || pattern == "dash" || pattern == "longdash" {
        let (on, off) = if pattern == "longdash" { (7.0, 2.5) } else { (3.0, 1.5) };
        let cycle = every(on + off);
        let len = (cycle * on) / (on + off);
        let mut s = 0.0;
        while s < wl - 1e-9 {
            let piece = w.part(s, s + len);
            if pattern != "thick" {
                out.push(poly(layer, &piece, false));
                s += cycle;
                continue;
            }
            for i in 1..piece.len() {
                let Some(&a) = piece.get(i.saturating_sub(1)) else { continue };
                let Some(&b) = piece.get(i) else { continue };
                let l = dist(a, b);
                if !(l > 0.0) {
                    continue;
                }
                let nx = (-(b.1 - a.1) / l) * 0.45 * u;
                let ny = ((b.0 - a.0) / l) * 0.45 * u;
                out.push(poly(layer, &[(a.0 + nx, a.1 + ny), (b.0 + nx, b.1 + ny), (b.0 - nx, b.1 - ny), (a.0 - nx, a.1 - ny)], true));
                out.push(poly(layer, &[a, b], false));
            }
            s += cycle;
        }
        if pattern == "longdash" {
            letters(&mut out, 45.0, 0.0);
        }
    } else {
        out.push(poly(layer, &p, false));
    }
    out
}

/// `pointSymbol`: a circle or box (the entrance: a long box) turned by `angle` degrees, with its tag upright in the
/// middle.
pub fn point_symbol(layer: &str, at: (f64, f64), angle: f64, kind: &Kind, tag: &str, u: f64) -> Vec<Value> {
    let a = (angle * PI) / 180.0;
    let (c, s) = (a.cos(), a.sin());
    let r = 2.6 * u;
    let t = |x: f64, y: f64| (at.0 + x * c - y * s, at.1 + x * s + y * c);
    let mut out = Vec::new();
    if kind.pattern == "circle" {
        out.push(ring(layer, at, r, 24));
    } else {
        let w = if kind.long { r * 2.4 } else { r };
        out.push(poly(layer, &[t(-w, -r), t(w, -r), t(w, r), t(-w, r)], true));
    }
    out.push(word(layer, at.0, at.1, 1.8, tag, "center", 0.0, false));
    out
}

/// The pieces of the line y' = k (in a frame turned by `a`) inside the polygon.
fn scan(p: &[(f64, f64)], k: f64) -> Vec<f64> {
    let mut xs: Vec<f64> = Vec::new();
    let n = p.len();
    for i in 0..n {
        let Some(&a) = p.get(i) else { continue };
        let Some(&b) = p.get((i + 1) % n) else { continue };
        if (a.1 <= k && b.1 > k) || (b.1 <= k && a.1 > k) {
            xs.push(a.0 + ((k - a.1) / (b.1 - a.1)) * (b.0 - a.0));
        }
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    xs
}

/// `areaFill`: an area's fill as short plain lines: dots, staggered dashes, slanted lines or a cross hatch.
pub fn area_fill(layer: &str, pts: &[(f64, f64)], pattern: &str, u: f64) -> Vec<Value> {
    if pts.len() < 3 {
        return Vec::new();
    }
    let Some(&o) = pts.first() else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    let families: &[f64] = if pattern == "cross" {
        &[45.0, -45.0]
    } else if pattern == "lines" {
        &[45.0]
    } else {
        &[0.0]
    };
    let mut spacing = (if pattern == "dots" {
        3.0
    } else if pattern == "dashes" {
        3.5
    } else {
        4.0
    }) * u;
    let a_area = plan_area(pts);
    let step = if pattern == "dots" {
        3.0
    } else if pattern == "dashes" {
        5.0
    } else {
        0.0
    };
    let marks = if step != 0.0 { a_area / (spacing * step * u) } else { (a_area.sqrt() / spacing) * (families.len() as f64) * 2.0 };
    let wider = if marks > MAX_MARKS { if step != 0.0 { (marks / MAX_MARKS).sqrt() } else { marks / MAX_MARKS } } else { 1.0 };
    spacing *= wider;
    for &deg in families {
        let a = (deg * PI) / 180.0;
        let (c, s) = (a.cos(), a.sin());
        let pp: Vec<(f64, f64)> = pts
            .iter()
            .map(|p| {
                let px = p.0 - o.0;
                let py = p.1 - o.1;
                (px * c + py * s, -(px * s) + py * c)
            })
            .collect();
        let back = |x: f64, y: f64| (o.0 + x * c - y * s, o.1 + x * s + y * c);
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for p in &pp {
            if p.1 < lo {
                lo = p.1;
            }
            if p.1 > hi {
                hi = p.1;
            }
        }
        let mut k = (lo / spacing).floor() + 0.5;
        let mut row = 0.0;
        while k * spacing < hi && row < MAX_MARKS {
            let y = k * spacing;
            let xs = scan(&pp, y);
            let mut i = 0usize;
            while i + 1 < xs.len() {
                let (Some(&x0), Some(&x1)) = (xs.get(i), xs.get(i + 1)) else { break };
                if step == 0.0 {
                    out.push(poly(layer, &[back(x0, y), back(x1, y)], false));
                    i += 2;
                    continue;
                }
                let cyc = step * u * wider;
                let len = (if pattern == "dots" { 0.35 } else { 2.0 }) * u;
                let shift = if (round(k).abs() as i64) % 2 != 0 { cyc / 2.0 } else { 0.0 };
                let mut x = ((x0 - shift) / cyc).ceil() * cyc + shift;
                while x + len <= x1 && (out.len() as f64) < MAX_MARKS * 2.0 {
                    out.push(poly(layer, &[back(x, y), back(x + len, y)], false));
                    x += cyc;
                }
                i += 2;
            }
            k += 1.0;
            row += 1.0;
        }
    }
    out
}

fn centroid_of(pts: &[(f64, f64)]) -> (f64, f64) {
    let Some(&o) = pts.first() else { return (0.0, 0.0) };
    let (mut a, mut x, mut y) = (0.0, 0.0, 0.0);
    let n = pts.len();
    for i in 0..n {
        let Some(&p) = pts.get(i) else { continue };
        let Some(&q) = pts.get((i + 1) % n) else { continue };
        let (px, py) = (p.0 - o.0, p.1 - o.1);
        let (qx, qy) = (q.0 - o.0, q.1 - o.1);
        let f = px * qy - qx * py;
        a += f;
        x += (px + qx) * f;
        y += (py + qy) * f;
    }
    if a.abs() > 1e-12 { (o.0 + x / (3.0 * a), o.1 + y / (3.0 * a)) } else { o }
}

/// `drawMeasure`: one measure on the plan; `g` is `resolveGeom`'s answer.
pub fn draw_measure(layer: &str, rec: &Erosion, kind: &Kind, g: &Resolved, tag: &str, u: f64) -> Vec<Value> {
    if kind.type_ == "point" {
        let at = g.pts.first().map_or((f64::NAN, f64::NAN), |p| (p.x, p.y));
        let angle = match &rec.geom {
            Geom::At { angle, .. } if angle.is_finite() && *angle != 0.0 => *angle,
            _ => 0.0,
        };
        return point_symbol(layer, at, angle, kind, tag, u);
    }
    let pts = xy_of(&g.pts);
    if kind.type_ == "line" {
        let tag_arg = if kind.letters || kind_has_name(kind) { tag } else { "" };
        return line_pattern(layer, &pts, g.closed, &kind.pattern, tag_arg, u);
    }
    if pts.len() < 3 || !(g.closed || matches!(&rec.geom, Geom::Pts { .. })) {
        return Vec::new();
    }
    let c = centroid_of(&pts);
    let mut out = vec![poly(layer, &pts, true)];
    out.extend(area_fill(layer, &pts, &kind.pattern, u));
    out.push(word(layer, c.0, c.1, 2.0, tag, "center", 0.0, true));
    out
}

/// `erosionItems(project, { mm, phase, words })`: the plan scene items (plain lines and text).
pub fn erosion_items(state: &Value, mm: f64, phase: &str, words: &Words) -> Vec<Value> {
    let u = 1.0 / mm;
    let mut out: Vec<Value> = Vec::new();
    for rv in arr(state.get("erosion")) {
        let Some(rec) = clean_erosion(rv) else { continue };
        if !rec.on || (!phase.is_empty() && rec.phase != phase) {
            continue;
        }
        let Some(kind) = kind_by_id(state, &rec.kind) else { continue };
        let Some(g) = resolve_geom(state, &rec) else { continue };
        let tag = kind_tag(&kind, words);
        out.extend(draw_measure(&layer_of(state, &kind), &rec, &kind, &g, &tag, u));
    }
    out
}

// ------------------------------------------------------------------ the legend and the schedule on the plan

fn box_json(items: Vec<Value>, min_x: f64, max_x: f64, min_y: f64, max_y: f64) -> Value {
    json!({
        "items": items,
        "box": {
            "minX": crate::js::jnum(min_x), "maxX": crate::js::jnum(max_x),
            "minY": crate::js::jnum(min_y), "maxY": crate::js::jnum(max_y),
        },
    })
}

/// `legendItems(state, ids, at, { mm, words })`: a sample of each kind in `ids` with its name; → `{ items, box }`.
pub fn legend_items(state: &Value, ids: &HashSet<String>, at: (f64, f64), mm: f64, words: &Words) -> Value {
    let u = 1.0 / mm;
    let layer = "EC-LEGEND";
    let row_h = 8.0 * u;
    let sample = 20.0 * u;
    let h = 2.0;
    let mut items: Vec<Value> = Vec::new();
    let selected: Vec<Kind> = kinds_of(state).into_iter().filter(|k| ids.contains(&k.id)).collect();
    let mut mx = (len16(&words.legend()) as f64) * 2.5;
    for k in &selected {
        let l = (len16(&kind_name(k, words)) as f64) * h;
        if l > mx {
            mx = l;
        }
    }
    let width = sample + 6.0 * u + mx * CH * u;
    items.push(word(layer, at.0 + 2.0 * u, at.1 - 4.0 * u, 2.5, &words.legend(), "left", 0.0, false));
    for (i, k) in selected.iter().enumerate() {
        let y = at.1 - row_h * (i as f64 + 1.5);
        let lay = layer_of(state, k);
        let tag = kind_tag(k, words);
        let x0 = at.0 + 2.0 * u;
        let x1 = x0 + sample;
        if k.type_ == "line" {
            let tag_arg = if k.letters || kind_has_name(k) { tag.as_str() } else { "" };
            items.extend(line_pattern(&lay, &[(x0, y), (x1, y)], false, &k.pattern, tag_arg, u));
        } else if k.type_ == "point" {
            items.extend(point_symbol(&lay, ((x0 + x1) / 2.0, y), 0.0, k, &tag, u));
        } else {
            let box_pts = [(x0, y - 3.0 * u), (x1, y - 3.0 * u), (x1, y + 3.0 * u), (x0, y + 3.0 * u)];
            items.push(poly(&lay, &box_pts, true));
            items.extend(area_fill(&lay, &box_pts, &k.pattern, u));
        }
        items.push(word(layer, x1 + 3.0 * u, y, h, &kind_name(k, words), "left", 0.0, false));
    }
    let height = row_h * (selected.len() as f64 + 1.5);
    items.push(poly(layer, &[(at.0, at.1), (at.0 + width, at.1), (at.0 + width, at.1 - height), (at.0, at.1 - height)], true));
    box_json(items, at.0, at.0 + width, at.1 - height, at.1)
}

/// `scheduleItems(sched, at, { mm, words })`: the schedule at `at` (its top left) as a ruled table; → `{ items, box }`.
pub fn schedule_items(sched: &Schedule, at: (f64, f64), mm: f64, words: &Words) -> Value {
    let u = 1.0 / mm;
    let layer = "EC-SCHEDULE";
    let h = 2.0;
    let row_h = 5.0 * u;
    let pad = 1.5 * u;
    let mut items: Vec<Value> = Vec::new();
    let mut rows: Vec<[String; 6]> = Vec::new();
    rows.push(words.head.clone());
    rows.extend(schedule_rows(sched, words));
    let foot = if sched.disturbed.state == "none" {
        String::new()
    } else {
        let unit = if sched.disturbed.state == "closed" { format!(" {}", words.area_unit) } else { String::new() };
        format!("{}: {}{unit}", words.disturbed(), disturbed_text(sched, words))
    };
    let w: Vec<f64> = (0..6)
        .map(|c| {
            let mut m = 0usize;
            for r in &rows {
                let l = len16(r.get(c).map_or("", String::as_str));
                if l > m {
                    m = l;
                }
            }
            (m as f64) * h * CH * u + 2.0 * pad
        })
        .collect();
    let sum_w: f64 = w.iter().sum();
    let foot_len = (len16(&foot) as f64) * h * CH * u + 2.0 * pad;
    let title_len = (len16(&words.schedule()) as f64) * 2.5 * CH * u + 2.0 * pad;
    let width = max(max(sum_w, foot_len), title_len);
    let top = at.1 - row_h * 1.4;
    let height = row_h * (1.4 + rows.len() as f64 + if foot.is_empty() { 0.0 } else { 1.0 });
    let rule = |items: &mut Vec<Value>, x0: f64, y0: f64, x1: f64, y1: f64| items.push(poly(layer, &[(x0, y0), (x1, y1)], false));
    items.push(word(layer, at.0 + pad, at.1 - row_h * 0.7, 2.5, &words.schedule(), "left", 0.0, false));
    for (i, r) in rows.iter().enumerate() {
        let y = top - row_h * (i as f64 + 0.5);
        let mut x = at.0;
        for (k, c) in r.iter().enumerate() {
            let right = i > 0 && (2..=4).contains(&k);
            if !c.is_empty() {
                let wx = if right { x + w.get(k).copied().unwrap_or(0.0) - pad } else { x + pad };
                items.push(word(layer, wx, y, h, c, if right { "right" } else { "left" }, 0.0, false));
            }
            x += w.get(k).copied().unwrap_or(0.0);
        }
        rule(&mut items, at.0, top - row_h * (i as f64), at.0 + width, top - row_h * (i as f64));
    }
    let bottom = top - row_h * (rows.len() as f64);
    rule(&mut items, at.0, bottom, at.0 + width, bottom);
    let mut x = at.0;
    for k in 0..w.len().saturating_sub(1) {
        x += w.get(k).copied().unwrap_or(0.0);
        rule(&mut items, x, top, x, bottom);
    }
    if !foot.is_empty() {
        items.push(word(layer, at.0 + pad, top - row_h * (rows.len() as f64 + 0.5), h, &foot, "left", 0.0, false));
    }
    items.push(poly(layer, &[(at.0, at.1), (at.0 + width, at.1), (at.0 + width, at.1 - height), (at.0, at.1 - height)], true));
    box_json(items, at.0, at.0 + width, at.1 - height, at.1)
}

// ------------------------------------------------------------------ the words
/*
 * The reference passes a `words` object: kind(id), tag(id), phase(p), basis(b), head, disturbed, notClosed,
 * legend, schedule and areaUnit. Here the same words are a translation function plus the head and the units.
 */

fn i18n_key(key: &str) -> String {
    crate::i18n::t(key, &[])
}
const I18N_KEY: fn(&str) -> String = i18n_key;

/// The words the schedule and the plan use.
#[derive(Clone)]
pub struct Words<'a> {
    /// looks a key up (usually the language's `t()`)
    pub trans: &'a dyn Fn(&str) -> String,
    /// the six schedule column titles (phase, measure, count, length, area, basis)
    pub head: [String; 6],
    pub len_unit: String,
    pub area_unit: String,
}
impl Words<'static> {
    /// The language's own words for the project's `units` ("ft" or "m").
    pub fn from_i18n(units: &str) -> Words<'static> {
        let lu = crate::i18n::t(if units == "m" { "ec.u.m" } else { "ec.u.ft" }, &[]);
        let au = crate::i18n::t(if units == "m" { "ec.u.m2" } else { "ec.u.ft2" }, &[]);
        let head = [
            crate::i18n::t("ec.col.phase", &[]),
            crate::i18n::t("ec.col.measure", &[]),
            crate::i18n::t("ec.col.count", &[]),
            crate::i18n::t("ec.col.length", &[("u", crate::i18n::F::from(lu.as_str()))]),
            crate::i18n::t("ec.col.area", &[("u", crate::i18n::F::from(au.as_str()))]),
            crate::i18n::t("ec.col.basis", &[]),
        ];
        Words { trans: &I18N_KEY, head, len_unit: lu, area_unit: au }
    }
}
impl Words<'_> {
    pub fn kind(&self, id: &str) -> String {
        (self.trans)(&format!("ec.k.{id}"))
    }
    pub fn tag(&self, id: &str) -> String {
        (self.trans)(&format!("ec.tag.{id}"))
    }
    pub fn phase(&self, p: &str) -> String {
        (self.trans)(&format!("ec.phase.{p}"))
    }
    pub fn basis(&self, b: &str) -> String {
        (self.trans)(&format!("ec.basis.{b}"))
    }
    pub fn disturbed(&self) -> String {
        (self.trans)("ec.disturbed")
    }
    pub fn not_closed(&self) -> String {
        (self.trans)("ec.notclosed")
    }
    pub fn legend(&self) -> String {
        (self.trans)("ec.legend")
    }
    pub fn schedule(&self) -> String {
        (self.trans)("ec.schedule")
    }
}
