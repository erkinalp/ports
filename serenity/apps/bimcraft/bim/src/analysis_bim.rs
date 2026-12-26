//! analysis-bim.js (0.6 LC.4), the reading half — the beams, columns and members of an IFC model as the analytical
//! frame wants them, plus the concrete slabs and walls that become plates: `readFrameElements(W, api, mid)`.
//!
//! The frame's own section properties and its catalogue come from DetailCraft's engine (`cc-detail`: the same
//! `frame-model.js` `polySection` / `torsionJ` and the shared `shapes/sections.js` table), as BimCraft reused
//! DetailCraft's frame engine elsewhere. The rest of the module (`frameOfElements`, the solver call, the analysis
//! settings in the IFC) stays for the second slice; this file is the reading half only.
//!
//! Reading rules (the same ones DetailCraft's IFC import writes again in `ifc-import.js`): IfcBeam / IfcColumn /
//! IfcMember (and their IFC4 `…StandardCase` spellings) whose body is ONE IfcExtrudedAreaSolid — also through an
//! IfcMappedItem without scale, or as the first operand of a boolean clipping operation, which is left out — square to
//! its profile. Profiles: I (with root fillets), U, L, T, rectangle, rectangle tube, circle, round tube, and any closed
//! outline (IfcArbitraryClosedProfileDef / …WithVoids: polylines, indexed curves; arcs as chords) whose torsion
//! constant is then an estimate (`approxJ`). The axis is the extrusion through the section's centroid. Lengths in the
//! file's unit (SI prefixes, conversion factors such as feet and inches) → mm. Materials: the element's (or its
//! type's) material name: "concrete" / "beton" / "hormigón" → concrete (E 30 GPa, G 12.5 GPa, 2400 kg/m³), "wood" /
//! "timber" / "glulam" / "madera" → timber (E 11 GPa, G 0.69 GPa, 500 kg/m³), anything else steel (frame-model.js
//! STEEL: E 200 GPa, G 77 GPa, 7850 kg/m³). A hot-rolled I-shape is marked rolled when its name and size agree with
//! the shared section table (`rolledIShape`, 0.7 SU.878); anything else stays welded.
//!
//! `readFrameElements` → `FrameElements { elements, skipped: [{ id, gid, cls, why }], unit, slabs, walls }`
//!   element = { id, gid, cls, type: beam|column|brace, name, a, b (centroid line ends, model mm, Z up),
//!               U, V (the section's axes in the model), sec { name, A, Iy, Iz, J, roll, shape? }, size (largest
//!               section dimension, mm), mat { name, kind, E, G, rho }, approxJ }
//!   slab = { id, ref, outline, holes?, z, t } · wall = { id, ref, from, to, z0, z1, t }

#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap
)]

use std::collections::HashMap;
use std::f64::consts::PI;

use cc_detail::frame_model::{ShapeFields, poly_section, torsion_j};
use cc_detail::sections::section_rows;
use serde_json::{Map, Value as J, json};

use crate::api::R;
use crate::draw::writer::W;
use crate::wapi::{JV, Line, P};

pub const ANALYSIS_PSET: &str = "CadCraft_Analysis";
/// mm: points this close are one node (used by the second slice).
pub const MERGE_TOL: f64 = 10.0;
/// mm: an end this close to a member's axis splits it (used by the second slice).
pub const SPLIT_TOL: f64 = 10.0;

const TYPES: [(&str, &str); 6] = [
    ("IFCBEAM", "beam"),
    ("IFCBEAMSTANDARDCASE", "beam"),
    ("IFCCOLUMN", "column"),
    ("IFCCOLUMNSTANDARDCASE", "column"),
    ("IFCMEMBER", "brace"),
    ("IFCMEMBERSTANDARDCASE", "brace"),
];

/// `STEEL` of frame-model.js (E, G MPa; rho kg/m³).
pub const STEEL: Mat = Mat { name: String::new(), kind: String::new(), e: 200000.0, g: 77000.0, rho: 7850.0 };

/// A material as the analytical frame holds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mat {
    pub name: String,
    pub kind: String,
    pub e: f64,
    pub g: f64,
    pub rho: f64,
}

impl Mat {
    fn named(name: &str, kind: &str) -> Mat {
        match kind {
            "concrete" => Mat { name: name.into(), kind: "concrete".into(), e: 30000.0, g: 12500.0, rho: 2400.0 },
            "timber" => Mat { name: name.into(), kind: "timber".into(), e: 11000.0, g: 690.0, rho: 500.0 },
            _ => Mat { name: name.into(), kind: "steel".into(), e: STEEL.e, g: STEEL.g, rho: STEEL.rho },
        }
    }
    fn to_json(&self) -> J {
        json!({ "name": self.name, "kind": self.kind, "E": self.e, "G": self.g, "rho": self.rho })
    }
}

/// `materialKind(name)`.
pub fn material_kind(name: &str) -> &'static str {
    use regex::Regex;
    use std::sync::OnceLock;
    static CONCRETE: OnceLock<Regex> = OnceLock::new();
    static TIMBER: OnceLock<Regex> = OnceLock::new();
    let c = CONCRETE.get_or_init(|| Regex::new(r"(?i)concrete|beton|béton|hormig[oó]n|cement").expect("regex"));
    if c.is_match(name) {
        return "concrete";
    }
    let t = TIMBER.get_or_init(|| Regex::new(r"(?i)wood|timber|glulam|lumber|madera|holz|\bclt\b").expect("regex"));
    if t.is_match(name) {
        return "timber";
    }
    "steel"
}

/// The I-shape's section record for `rolledIShape` (all in mm).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IShapeDims {
    pub d: f64,
    pub bf: f64,
    pub tw: f64,
    pub tf: f64,
}

/// `rolledIShape(names, dims)`: the table row's name when one of `names` is a hot-rolled I-shape of the shared
/// section table (AISC W, S; EN 10365 IPE, HEA, HEB; UK UB, UC) AND the file's d, bf, tw and tf agree with that row
/// within 1 % (at least 0.5 mm); else None (welded).
pub fn rolled_i_shape(names: &[String], dims: &IShapeDims) -> Option<String> {
    for raw in names {
        if raw.trim().is_empty() {
            continue;
        }
        let squashed: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
        let mut key = squashed.to_uppercase();
        // "HE200A" (the older European way) → "HEA200"
        key = he_alias(&key);
        let row = section_rows().iter().find(|r| {
            r.name.to_uppercase() == key && r.kind == "I" && ["W", "S", "IPE", "HEA", "HEB", "UB", "UC"].contains(&r.family.as_str())
        })?;
        let near = |a: f64, b: f64| a.is_finite() && b.is_finite() && (a - b).abs() <= f64::max(0.5, 0.01 * b);
        if near(dims.d, row.d()) && near(dims.bf, row.bf()) && near(dims.tw, row.tw()) && near(dims.tf, row.tf()) {
            return Some(row.name.clone());
        }
    }
    None
}

/// `key.replace(/^HE(\d+)([AB])$/, 'HE$2$1')`.
fn he_alias(key: &str) -> String {
    let Some(rest) = key.strip_prefix("HE") else { return key.to_string() };
    if rest.len() < 2 {
        return key.to_string();
    }
    let (num, last) = rest.split_at(rest.len() - 1);
    if (last == "A" || last == "B") && !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
        return format!("HE{last}{num}");
    }
    key.to_string()
}

// ---- small 3-vector and matrix helpers (geom-vec.js, the same operations in the same order) ----

type V3 = [f64; 3];
fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn len(a: V3) -> f64 {
    crate::js::hypot3(a[0], a[1], a[2])
}
/// unit3: a / |a|; a zero (or NaN) vector is divided by 1, as geom-vec.js does.
fn norm(a: V3) -> V3 {
    let l = len(a);
    let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}

/// A 4×4 placement: X, Y, Z axes and the origin.
#[derive(Debug, Clone, Copy, PartialEq)]
struct M4 {
    x: V3,
    y: V3,
    z: V3,
    o: V3,
}
fn i4() -> M4 {
    M4 { x: [1.0, 0.0, 0.0], y: [0.0, 1.0, 0.0], z: [0.0, 0.0, 1.0], o: [0.0, 0.0, 0.0] }
}
fn apply(m: &M4, p: V3) -> V3 {
    add(add(add(m.o, mul(m.x, p[0])), mul(m.y, p[1])), mul(m.z, p[2]))
}
fn apply_dir(m: &M4, d: V3) -> V3 {
    add(add(mul(m.x, d[0]), mul(m.y, d[1])), mul(m.z, d[2]))
}
fn compose(a: &M4, b: &M4) -> M4 {
    M4 { x: apply_dir(a, b.x), y: apply_dir(a, b.y), z: apply_dir(a, b.z), o: apply(a, b.o) }
}

/// `txt(s, max)`: control characters to spaces, trimmed, cut at `max` UTF-16 units.
fn txt(s: &str, max: usize) -> String {
    let cleaned: String = s.chars().map(|c| if (c as u32) <= 0x1f || c as u32 == 0x7f { ' ' } else { c }).collect();
    crate::js::slice16(crate::js::trim(&cleaned), max)
}

fn cls_name(l: &Line) -> String {
    if l.class.starts_with("Ifc") { l.class.to_string() } else { "IfcEntity".to_string() }
}

fn s_of(v: &JV) -> String {
    v.text_or_empty()
}

/// A reference attribute's id; None = null / absent.
fn href_of(v: &JV) -> Option<f64> {
    v.href()
}

// ---- profiles ----

#[derive(Debug, Clone)]
enum Dims {
    I { d: f64, bf: f64, tw: f64, tf: f64, r: f64 },
    C { d: f64, bf: f64, tw: f64, tf: f64 },
    L { b: f64, h: f64, t: f64 },
    T { d: f64, bf: f64, tw: f64, tf: f64 },
    Pl { b: f64, t: f64 },
    Rhs { h: f64, b: f64, t: f64 },
    Chs { d: f64, t: f64 },
    Poly,
}
impl Dims {
    fn kind(&self) -> &'static str {
        match self {
            Dims::I { .. } => "I",
            Dims::C { .. } => "C",
            Dims::L { .. } => "L",
            Dims::T { .. } => "T",
            Dims::Pl { .. } => "PL",
            Dims::Rhs { .. } => "RHS",
            Dims::Chs { .. } => "CHS",
            Dims::Poly => "POLY",
        }
    }
    /// The shape fields `torsionJ` reads (unknown slots NaN).
    fn fields(&self) -> ShapeFields {
        let nan = f64::NAN;
        match self {
            Dims::I { d, bf, tw, tf, r } => {
                ShapeFields { kind: "I".into(), bf: *bf, tf: *tf, d: *d, tw: *tw, r: *r, b: nan, t: nan, h: nan, dd: nan }
            }
            Dims::C { d, bf, tw, tf } => {
                ShapeFields { kind: "C".into(), bf: *bf, tf: *tf, d: *d, tw: *tw, r: 0.0, b: nan, t: nan, h: nan, dd: nan }
            }
            Dims::L { b, h, t } => {
                ShapeFields { kind: "L".into(), bf: nan, tf: nan, d: nan, tw: nan, r: 0.0, b: *b, t: *t, h: *h, dd: nan }
            }
            Dims::T { d, bf, tw, tf } => {
                ShapeFields { kind: "T".into(), bf: *bf, tf: *tf, d: *d, tw: *tw, r: 0.0, b: nan, t: nan, h: nan, dd: nan }
            }
            Dims::Pl { b, t } => {
                ShapeFields { kind: "PL".into(), bf: nan, tf: nan, d: nan, tw: nan, r: 0.0, b: *b, t: *t, h: nan, dd: nan }
            }
            Dims::Rhs { h, b, t } => {
                ShapeFields { kind: "RHS".into(), bf: nan, tf: nan, d: nan, tw: nan, r: 0.0, b: *b, t: *t, h: *h, dd: nan }
            }
            Dims::Chs { d, t } => {
                ShapeFields { kind: "CHS".into(), bf: nan, tf: nan, d: nan, tw: nan, r: 0.0, b: nan, t: *t, h: nan, dd: *d }
            }
            Dims::Poly => ShapeFields { kind: "POLY".into(), bf: nan, tf: nan, d: nan, tw: nan, r: 0.0, b: nan, t: nan, h: nan, dd: nan },
        }
    }
}

/// `torsionJ(p)` for the catalogue kinds (cc-detail's frame-model port) and for POLY (an estimate).
fn torsion_of(dims: &Dims, loops: &[Vec<[f64; 2]>]) -> f64 {
    match dims {
        Dims::Poly => torsion_poly(loops),
        _ => torsion_j(&dims.fields()),
    }
}

/// `torsionJ({ kind: 'POLY', loops })`: J ≈ A⁴ / (40 Ip) for compact shapes; A t² / 3 (t = A / (perimeter / 2)) for
/// thin-walled ones (A / perimeter² under 0.02).
fn torsion_poly(loops: &[Vec<[f64; 2]>]) -> f64 {
    let s = poly_section(loops);
    let a = s["A"].as_f64().unwrap_or(f64::NAN);
    let iyy = s["Iyy"].as_f64().unwrap_or(f64::NAN);
    let izz = s["Izz"].as_f64().unwrap_or(f64::NAN);
    let mut per = 0.0f64;
    for l in loops {
        let n = l.len();
        for i in 0..n {
            let p = l[i];
            let q = l[(i + 1) % n];
            per += (q[0] - p[0]).hypot(q[1] - p[1]);
        }
    }
    if a / (per * per) < 0.02 {
        let t = a / (per / 2.0);
        a * t * t / 3.0
    } else {
        a.powi(4) / (40.0 * (iyy + izz))
    }
}

/// A centre w × h rectangle with its corners rounded to r (8 steps a corner).
fn rounded(w: f64, h: f64, r: f64) -> Vec<[f64; 2]> {
    let r = crate::js::max(0.0, crate::js::min(r, crate::js::min(w / 2.0, h / 2.0)));
    if r == 0.0 || r.is_nan() {
        return vec![[-w / 2.0, -h / 2.0], [w / 2.0, -h / 2.0], [w / 2.0, h / 2.0], [-w / 2.0, h / 2.0]];
    }
    let mut out = Vec::new();
    let corners = [
        (w / 2.0 - r, -h / 2.0 + r, -PI / 2.0),
        (w / 2.0 - r, h / 2.0 - r, 0.0),
        (-w / 2.0 + r, h / 2.0 - r, PI / 2.0),
        (-w / 2.0 + r, -h / 2.0 + r, PI),
    ];
    for (cx, cy, a0) in corners {
        for k in 0..=8 {
            let a = a0 + PI / 2.0 * (k as f64) / 8.0;
            out.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    out
}

fn circle_pts(r: f64, k: usize, cx: f64, cy: f64) -> Vec<[f64; 2]> {
    (0..k).map(|i| [cx + r * (2.0 * PI * (i as f64) / (k as f64)).cos(), cy + r * (2.0 * PI * (i as f64) / (k as f64)).sin()]).collect()
}

/// An I-shape's outline with its four root fillets (arcs in 6 steps), centred, web along Y.
fn i_loop(d: f64, bf: f64, tw: f64, tf: f64, r: f64) -> Vec<[f64; 2]> {
    let x = tw / 2.0;
    let y = d / 2.0 - tf;
    let mut pts: Vec<[f64; 2]> = Vec::new();
    let arc = |pts: &mut Vec<[f64; 2]>, cx: f64, cy: f64, a0: f64, a1: f64| {
        for k in 0..=6 {
            let t = a0 + (a1 - a0) * (k as f64) / 6.0;
            pts.push([cx + r * t.cos(), cy + r * t.sin()]);
        }
    };
    pts.push([-bf / 2.0, -d / 2.0]);
    pts.push([bf / 2.0, -d / 2.0]);
    pts.push([bf / 2.0, -y]);
    if r > 0.0 {
        arc(&mut pts, x + r, -y + r, -PI / 2.0, -PI);
    } else {
        pts.push([x, -y]);
    }
    if r > 0.0 {
        arc(&mut pts, x + r, y - r, PI, PI / 2.0);
    } else {
        pts.push([x, y]);
    }
    pts.push([bf / 2.0, y]);
    pts.push([bf / 2.0, d / 2.0]);
    pts.push([-bf / 2.0, d / 2.0]);
    pts.push([-bf / 2.0, y]);
    if r > 0.0 {
        arc(&mut pts, -x - r, y - r, PI / 2.0, 0.0);
    } else {
        pts.push([-x, y]);
    }
    if r > 0.0 {
        arc(&mut pts, -x - r, -y + r, 0.0, -PI / 2.0);
    } else {
        pts.push([-x, -y]);
    }
    pts.push([-bf / 2.0, -y]);
    pts
}

struct Profiled {
    dims: Dims,
    name: String,
    pos: M4,
    loops: Vec<Vec<[f64; 2]>>,
}

enum ProfileRes {
    Prof(Profiled),
    Why(&'static str),
}

/// The section computed from its outline: `sectionOf(rec, name)`.
struct SecProps {
    a: f64,
    iy: f64,
    iz: f64,
    j: f64,
    roll: f64,
}

fn section_of_loops(dims: &Dims, loops: &[Vec<[f64; 2]>]) -> SecProps {
    let s = poly_section(loops);
    let j0 = torsion_of(dims, loops);
    let a = s["A"].as_f64().unwrap_or(f64::NAN);
    let angle = s["angle"].as_f64().unwrap_or(0.0);
    let j = if dims.kind() == "POLY" || !j0.is_finite() { torsion_poly(loops) } else { j0 };
    if angle == 0.0 || angle.is_nan() {
        SecProps { a, iy: s["Iyy"].as_f64().unwrap_or(f64::NAN), iz: s["Izz"].as_f64().unwrap_or(f64::NAN), j, roll: 0.0 }
    } else {
        SecProps { a, iy: s["I1"].as_f64().unwrap_or(f64::NAN), iz: s["I2"].as_f64().unwrap_or(f64::NAN), j, roll: angle }
    }
}

// ---- results ----

#[derive(Debug, Clone, PartialEq)]
pub struct SecShape {
    pub kind: String,
    pub d: f64,
    pub bf: f64,
    pub tw: f64,
    pub tf: f64,
    pub r: f64,
    pub welded: bool,
}
impl SecShape {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("kind".into(), json!(self.kind));
        m.insert("d".into(), json!(self.d));
        m.insert("bf".into(), json!(self.bf));
        m.insert("tw".into(), json!(self.tw));
        m.insert("tf".into(), json!(self.tf));
        m.insert("r".into(), json!(self.r));
        if self.welded {
            m.insert("welded".into(), json!(true));
        }
        J::Object(m)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub name: String,
    pub a: f64,
    pub iy: f64,
    pub iz: f64,
    pub j: f64,
    pub roll: f64,
    pub shape: Option<SecShape>,
}
impl Section {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("name".into(), json!(self.name));
        m.insert("A".into(), json!(self.a));
        m.insert("Iy".into(), json!(self.iy));
        m.insert("Iz".into(), json!(self.iz));
        m.insert("J".into(), json!(self.j));
        m.insert("roll".into(), json!(self.roll));
        if let Some(sh) = &self.shape {
            m.insert("shape".into(), sh.to_json());
        }
        J::Object(m)
    }
}

/// One beam, column or brace ready for the analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct Element {
    pub id: f64,
    pub gid: String,
    pub cls: String,
    pub kind: String,
    pub name: String,
    pub a: V3,
    pub b: V3,
    pub u: V3,
    pub v: V3,
    pub sec: Section,
    pub size: f64,
    pub mat: Mat,
    pub approx_j: bool,
}
impl Element {
    fn to_json(&self) -> J {
        json!({
            "id": self.id, "gid": self.gid, "cls": self.cls, "type": self.kind, "name": self.name,
            "a": self.a, "b": self.b, "U": self.u, "V": self.v,
            "sec": self.sec.to_json(), "size": self.size, "mat": self.mat.to_json(), "approxJ": self.approx_j,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub id: f64,
    pub gid: String,
    pub cls: String,
    pub why: String,
}
impl Skipped {
    fn to_json(&self) -> J {
        json!({ "id": self.id, "gid": self.gid, "cls": self.cls, "why": self.why })
    }
}

/// A concrete slab read for the plates: its outline (and holes), thickness and mean level (mm).
#[derive(Debug, Clone, PartialEq)]
pub struct Slab {
    pub gid: String,
    pub reference: String,
    pub outline: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
    pub z: f64,
    pub t: f64,
}
impl Slab {
    fn to_json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), json!(self.gid));
        m.insert("ref".into(), json!(self.reference));
        m.insert("outline".into(), json!(self.outline));
        if !self.holes.is_empty() {
            m.insert("holes".into(), json!(self.holes));
        }
        m.insert("z".into(), json!(self.z));
        m.insert("t".into(), json!(self.t));
        J::Object(m)
    }
}

/// A concrete wall read for the plates: its centre line in plan (mm), thickness and height range.
#[derive(Debug, Clone, PartialEq)]
pub struct Wall {
    pub gid: String,
    pub reference: String,
    pub from: [f64; 2],
    pub to: [f64; 2],
    pub z0: f64,
    pub z1: f64,
    pub t: f64,
}
impl Wall {
    fn to_json(&self) -> J {
        json!({ "id": self.gid, "ref": self.reference, "from": self.from, "to": self.to, "z0": self.z0, "z1": self.z1, "t": self.t })
    }
}

/// `readFrameElements`' result.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameElements {
    pub elements: Vec<Element>,
    pub skipped: Vec<Skipped>,
    pub unit: String,
    pub slabs: Vec<Slab>,
    pub walls: Vec<Wall>,
}
impl FrameElements {
    /// The JavaScript result's JSON shape (for the Node oracle).
    pub fn to_json(&self) -> J {
        json!({
            "elements": self.elements.iter().map(Element::to_json).collect::<Vec<_>>(),
            "skipped": self.skipped.iter().map(Skipped::to_json).collect::<Vec<_>>(),
            "unit": self.unit,
            "slabs": self.slabs.iter().map(Slab::to_json).collect::<Vec<_>>(),
            "walls": self.walls.iter().map(Wall::to_json).collect::<Vec<_>>(),
        })
    }
}

struct BeamLine {
    from: f64,
    len: f64,
}
enum Full {
    Curved,
    Cut(BeamLine),
}
enum Body {
    Why(String),
    Solid { solid: f64, m: M4, full: Option<BeamLine> },
}
enum Found {
    Ext { id: f64, m: M4 },
    Bad(String),
}

struct Reader<'r, 'a> {
    w: &'r W<'a>,
    to_mm: f64,
    unit: String,
    place_cache: HashMap<u64, M4>,
    beam_sets: Option<HashMap<u64, Line>>,
}

impl<'r, 'a> Reader<'r, 'a> {
    fn line(&self, id: f64) -> R<Option<Line>> {
        self.w.line(id)
    }

    fn coords_line(&self, l: Option<&Line>) -> V3 {
        let get = |k: usize| -> f64 {
            let Some(l) = l else { return 0.0 };
            let Some(JV::L(list)) = l.get("Coordinates") else { return 0.0 };
            let v = list.get(k).map(|x| x.val().number()).unwrap_or(0.0);
            if v == 0.0 || v.is_nan() { 0.0 } else { v }
        };
        [get(0), get(1), get(2)]
    }
    fn dir_of(&self, id: Option<f64>) -> R<V3> {
        let l = match id {
            Some(i) => self.line(i)?,
            None => None,
        };
        let get = |k: usize| -> f64 {
            let Some(l) = l.as_ref() else { return 0.0 };
            let Some(JV::L(list)) = l.get("DirectionRatios") else { return 0.0 };
            let v = list.get(k).map(|x| x.val().number()).unwrap_or(0.0);
            if v == 0.0 || v.is_nan() { 0.0 } else { v }
        };
        Ok([get(0), get(1), get(2)])
    }
    fn coords(&self, id: Option<f64>) -> R<V3> {
        let l = match id {
            Some(i) => self.line(i)?,
            None => None,
        };
        Ok(self.coords_line(l.as_ref()))
    }

    /// `axis3(id)`: the placement's frame.
    fn axis3(&self, id: f64) -> R<M4> {
        let Some(a) = self.line(id)? else { return Ok(i4()) };
        let o = self.coords(href_of(a.a("Location")))?;
        let c = cls_name(&a);
        if c == "IfcAxis2Placement2D" {
            let x = if a.get("RefDirection").is_some_and(|v| v.truthy()) {
                let d = self.dir_of(href_of(a.a("RefDirection")))?;
                norm(d)
            } else {
                [1.0, 0.0, 0.0]
            };
            return Ok(M4 { x, y: [-x[1], x[0], 0.0], z: [0.0, 0.0, 1.0], o });
        }
        let z = if a.get("Axis").is_some_and(|v| v.truthy()) {
            let d = self.dir_of(href_of(a.a("Axis")))?;
            norm(d)
        } else {
            [0.0, 0.0, 1.0]
        };
        let mut x = if a.get("RefDirection").is_some_and(|v| v.truthy()) {
            self.dir_of(href_of(a.a("RefDirection")))?
        } else if z[0].abs() > 0.9 {
            [0.0, 0.0, 1.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        x = norm(sub(x, mul(z, dot(x, z))));
        if len(x) < 0.5 {
            let helper = if z[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
            x = norm(cross(helper, z));
        }
        Ok(M4 { x, y: cross(z, x), z, o })
    }

    /// `placement(id, depth)`: the composed world frame of a local placement chain.
    fn placement(&mut self, id: Option<f64>, depth: u32) -> R<M4> {
        let Some(id) = id else { return Ok(i4()) };
        if id == 0.0 || depth > 50 {
            return Ok(i4());
        }
        let key = id as u64;
        if let Some(m) = self.place_cache.get(&key) {
            return Ok(*m);
        }
        let lp = self.line(id)?;
        let mut m = i4();
        if let Some(lp) = lp {
            if cls_name(&lp) == "IfcLocalPlacement" {
                let local = if lp.get("RelativePlacement").is_some_and(|v| v.truthy()) {
                    match lp.a("RelativePlacement").href() {
                        Some(r) => self.axis3(r)?,
                        None => i4(),
                    }
                } else {
                    i4()
                };
                let parent = lp.a("PlacementRelTo").href();
                m = match parent {
                    Some(p) if p != 0.0 => compose(&self.placement(Some(p), depth + 1)?, &local),
                    _ => local,
                };
            }
        }
        self.place_cache.insert(key, m);
        Ok(m)
    }

    /// `cartOp(id)`.
    fn cart_op(&self, id: Option<f64>) -> R<(M4, f64)> {
        let Some(id) = id else { return Ok((i4(), 1.0)) };
        let Some(o) = self.line(id)? else { return Ok((i4(), 1.0)) };
        let scale = match o.get("Scale") {
            None | Some(JV::Null) => 1.0,
            Some(v) => v.val().number(),
        };
        let x = if o.get("Axis1").is_some_and(|v| v.truthy()) {
            let d = self.dir_of(href_of(o.a("Axis1")))?;
            norm(d)
        } else {
            [1.0, 0.0, 0.0]
        };
        let mut z = if o.get("Axis3").is_some_and(|v| v.truthy()) {
            let d = self.dir_of(href_of(o.a("Axis3")))?;
            norm(d)
        } else {
            [0.0, 0.0, 1.0]
        };
        let y = if o.get("Axis2").is_some_and(|v| v.truthy()) {
            let d = self.dir_of(href_of(o.a("Axis2")))?;
            norm(d)
        } else {
            norm(cross(z, x))
        };
        if !o.get("Axis3").is_some_and(|v| v.truthy()) {
            z = cross(x, y);
        }
        let origin = self.coords(href_of(o.a("LocalOrigin")))?;
        Ok((M4 { x, y, z, o: origin }, scale))
    }

    /// `beamLine(el)`: BimCraft's own cut beam: where the first piece starts along the beam, and the stored length.
    fn beam_line(&mut self, el: &Line) -> R<Option<Full>> {
        if self.beam_sets.is_none() {
            let mut sets: HashMap<u64, Line> = HashMap::new();
            for rid in self.w.ids("IFCRELDEFINESBYPROPERTIES") {
                let Some(rel) = self.line(rid)? else { continue };
                let ps = match rel.a("RelatingPropertyDefinition").href() {
                    Some(p) => self.line(p)?,
                    None => None,
                };
                let is_beam = ps.as_ref().is_some_and(|p| p.a("Name").val_str().as_deref() == Some("CadCraft_Beam"));
                if is_beam {
                    if let Some(ps) = ps {
                        for o in rel.a("RelatedObjects").hrefs() {
                            sets.insert(o as u64, ps.clone());
                        }
                    }
                }
            }
            self.beam_sets = Some(sets);
        }
        let Some(ps) = self.beam_sets.as_ref().and_then(|m| m.get(&(el.id as u64))).cloned() else {
            return Ok(None);
        };
        let mut p: HashMap<String, P> = HashMap::new();
        for h in ps.a("HasProperties").hrefs() {
            let Some(pr) = self.line(h)? else { continue };
            let name = pr.a("Name").val();
            let value = pr.a("NominalValue").val();
            p.insert(name.string(), value);
        }
        let num = |k: &str| -> f64 { p.get(k).map(|v| v.number()).unwrap_or(f64::NAN) };
        let bulge = num("Bulge");
        let bn = if bulge.is_finite() { bulge } else { 0.0 };
        if bn.abs() > 0.0 {
            return Ok(Some(Full::Curved));
        }
        let cp = p.get("CutPieces");
        let cp_truthy = cp.is_some_and(|v| v.truthy());
        let from_str = cp.filter(|v| v.truthy()).map(|v| v.string()).unwrap_or_default();
        let first = from_str.split(':').next().unwrap_or("");
        let from = crate::js::str_num(first);
        if !cp_truthy || !from.is_finite() {
            return Ok(None);
        }
        let len = crate::js::hypot3(num("BX") - num("AX"), num("BY") - num("AY"), 0.0);
        if len > 0.0 {
            return Ok(Some(Full::Cut(BeamLine { from: from * self.to_mm, len: len * self.to_mm })));
        }
        Ok(None)
    }

    fn walk(&self, id: f64, m: &M4, d: u32, found: &mut Vec<Found>) -> R<()> {
        let Some(it) = self.line(id)? else { return Ok(()) };
        if d > 10 {
            return Ok(());
        }
        let c = cls_name(&it);
        if c == "IfcExtrudedAreaSolid" {
            found.push(Found::Ext { id, m: *m });
        } else if c == "IfcBooleanClippingResult" || c == "IfcBooleanResult" {
            if let Some(f) = it.a("FirstOperand").href() {
                self.walk(f, m, d + 1, found)?;
            }
        } else if c == "IfcMappedItem" {
            let src = match it.a("MappingSource").href() {
                Some(x) => self.line(x)?,
                None => None,
            };
            let (target, scale) = self.cart_op(it.a("MappingTarget").href())?;
            if (scale - 1.0).abs() > 1e-9 {
                found.push(Found::Bad("scaled".into()));
                return Ok(());
            }
            let origin = match &src {
                Some(s) => match s.a("MappingOrigin").href() {
                    Some(x) => self.axis3(x)?,
                    None => i4(),
                },
                None => i4(),
            };
            let rp = match &src {
                Some(s) => match s.a("MappedRepresentation").href() {
                    Some(x) => self.line(x)?,
                    None => None,
                },
                None => None,
            };
            let items = rp.map(|r| r.a("Items").hrefs()).unwrap_or_default();
            for s2 in items {
                let m2 = compose(&compose(m, &target), &origin);
                self.walk(s2, &m2, d + 1, found)?;
            }
        } else {
            found.push(Found::Bad("not-extrusion".into()));
        }
        Ok(())
    }

    /// `bodySolid(el)`: the one extrusion square to the profile that makes the element, its placement inside the
    /// element, and the cut beam's line when the project cut it.
    fn body_solid(&mut self, el: &Line) -> R<Body> {
        let pds = match el.a("Representation").href() {
            Some(id) => self.line(id)?,
            None => None,
        };
        let mut reps: Vec<Line> = Vec::new();
        if let Some(p) = &pds {
            for h in p.a("Representations").hrefs() {
                if let Some(r) = self.line(h)? {
                    reps.push(r);
                }
            }
        }
        let is_body = |r: &Line| -> bool { s_of(r.a("RepresentationIdentifier")).eq_ignore_ascii_case("body") };
        let is_solid_rep = |r: &Line| -> bool {
            let t = s_of(r.a("RepresentationType")).to_lowercase();
            t.contains("swept") || t.contains("solid") || t.contains("clipping") || t.contains("csg") || t.contains("mapped")
        };
        let rep = reps.iter().find(|r| is_body(r)).or_else(|| reps.iter().find(|r| is_solid_rep(r)));
        let Some(rep) = rep else { return Ok(Body::Why("no-body".into())) };
        let mut found: Vec<Found> = Vec::new();
        for h in rep.a("Items").hrefs() {
            self.walk(h, &i4(), 0, &mut found)?;
        }
        if let Some(b) = found.iter().find_map(|f| match f {
            Found::Bad(s) => Some(s.clone()),
            _ => None,
        }) {
            return Ok(Body::Why(b));
        }
        let full = self.beam_line(el)?;
        if matches!(full, Some(Full::Curved)) {
            return Ok(Body::Why("curved".into()));
        }
        let cut = match full {
            Some(Full::Cut(c)) => Some(c),
            _ => None,
        };
        if cut.is_some() && !found.is_empty() {
            if let Some(Found::Ext { id, m }) = found.first() {
                return Ok(Body::Solid { solid: *id, m: *m, full: cut });
            }
        }
        if found.len() != 1 {
            return Ok(Body::Why(if found.is_empty() { "no-extrusion".into() } else { "solids".into() }));
        }
        match found.into_iter().next() {
            Some(Found::Ext { id, m }) => Ok(Body::Solid { solid: id, m, full: None }),
            _ => Ok(Body::Why("no-extrusion".into())),
        }
    }

    /// `curvePts(id)`: a profile outline's points in file units → mm, or None.
    fn curve_pts(&self, id: Option<f64>) -> R<Option<Vec<[f64; 2]>>> {
        let Some(id) = id else { return Ok(None) };
        let Some(cv) = self.line(id)? else { return Ok(None) };
        let c = cls_name(&cv);
        let mut pts: Option<Vec<[f64; 2]>> = None;
        if c == "IfcPolyline" {
            let mut v: Vec<[f64; 2]> = Vec::new();
            for h in cv.a("Points").hrefs() {
                let l = self.line(h)?;
                let p = self.coords_line(l.as_ref());
                v.push([p[0], p[1]]);
            }
            pts = Some(v);
        } else if c == "IfcIndexedPolyCurve" {
            let list = match cv.a("Points").href() {
                Some(x) => self.line(x)?,
                None => None,
            };
            let mut big: Vec<Vec<f64>> = Vec::new();
            if let Some(l) = &list {
                if let Some(JV::L(rows)) = l.get("CoordList") {
                    for row in rows {
                        if let JV::L(vals) = row {
                            big.push(vals.iter().map(|v| v.val().number()).collect());
                        }
                    }
                }
            }
            if !cv.get("Segments").is_some_and(|v| v.truthy()) {
                pts = Some(big.iter().map(|p| [p.first().copied().unwrap_or(f64::NAN), p.get(1).copied().unwrap_or(f64::NAN)]).collect());
            } else {
                let mut out: Vec<[f64; 2]> = Vec::new();
                if let Some(JV::L(segs)) = cv.get("Segments") {
                    for s in segs {
                        let vals: Vec<f64> = match s {
                            JV::L(l) => l.iter().map(|q| q.val().number()).collect(),
                            JV::T(t) => match &t.v {
                                P::Arr(a) => a.iter().map(|q| q.number()).collect(),
                                _ => Vec::new(),
                            },
                            _ => Vec::new(),
                        };
                        for q in vals {
                            let k = q - 1.0;
                            if !(k >= 0.0) || k.fract() != 0.0 {
                                continue;
                            }
                            if let Some(pt) = big.get(k as usize) {
                                let x = pt.first().copied().unwrap_or(f64::NAN);
                                let y = pt.get(1).copied().unwrap_or(f64::NAN);
                                let dup = out.last().is_some_and(|l| l[0] == x && l[1] == y);
                                if !dup {
                                    out.push([x, y]);
                                }
                            }
                        }
                    }
                }
                pts = Some(out);
            }
        } else if c == "IfcCircle" || c == "IfcEllipse" {
            return Ok(None);
        }
        let Some(mut pts) = pts else { return Ok(None) };
        if pts.len() < 3 {
            return Ok(None);
        }
        let first = pts[0];
        let last = pts[pts.len() - 1];
        if (first[0] - last[0]).hypot(first[1] - last[1]) < 1e-9 {
            pts.pop();
        }
        Ok(Some(pts.into_iter().map(|[x, y]| [x * self.to_mm, y * self.to_mm]).collect()))
    }

    fn n(&self, v: &JV) -> f64 {
        v.val().number() * self.to_mm
    }

    /// `profileOf(pd)`.
    fn profile_of(&self, pd: &Line) -> R<ProfileRes> {
        let c = cls_name(pd);
        let name = txt(&pd.a("ProfileName").text_or_empty(), 40);
        let pos = if pd.get("Position").is_some_and(|v| v.truthy()) {
            match pd.a("Position").href() {
                Some(id) => self.axis3(id)?,
                None => i4(),
            }
        } else {
            i4()
        };
        let a = |k: &str| pd.a(k);
        match c.as_str() {
            "IfcIShapeProfileDef" => {
                let d = self.n(a("OverallDepth"));
                let bf = self.n(a("OverallWidth"));
                let tw = self.n(a("WebThickness"));
                let tf = self.n(a("FlangeThickness"));
                let r = if pd.get("FilletRadius").is_some_and(|v| v.truthy()) { self.n(a("FilletRadius")) } else { 0.0 };
                Ok(ProfileRes::Prof(Profiled { dims: Dims::I { d, bf, tw, tf, r }, name, pos, loops: vec![i_loop(d, bf, tw, tf, r)] }))
            }
            "IfcUShapeProfileDef" => {
                let d = self.n(a("Depth"));
                let bf = self.n(a("FlangeWidth"));
                let tw = self.n(a("WebThickness"));
                let tf = self.n(a("FlangeThickness"));
                let x0 = -bf / 2.0;
                let x1 = bf / 2.0;
                let y0 = -d / 2.0;
                let y1 = d / 2.0;
                Ok(ProfileRes::Prof(Profiled {
                    dims: Dims::C { d, bf, tw, tf },
                    name,
                    pos,
                    loops: vec![vec![
                        [x0, y0],
                        [x1, y0],
                        [x1, y0 + tf],
                        [x0 + tw, y0 + tf],
                        [x0 + tw, y1 - tf],
                        [x1, y1 - tf],
                        [x1, y1],
                        [x0, y1],
                    ]],
                }))
            }
            "IfcLShapeProfileDef" => {
                let d = self.n(a("Depth"));
                let w = if pd.get("Width").is_some_and(|v| v.truthy()) { self.n(a("Width")) } else { d };
                let t = self.n(a("Thickness"));
                let x0 = -w / 2.0;
                let y0 = -d / 2.0;
                Ok(ProfileRes::Prof(Profiled {
                    dims: Dims::L { b: w, h: d, t },
                    name,
                    pos,
                    loops: vec![vec![[x0, y0], [x0 + w, y0], [x0 + w, y0 + t], [x0 + t, y0 + t], [x0 + t, y0 + d], [x0, y0 + d]]],
                }))
            }
            "IfcTShapeProfileDef" => {
                let d = self.n(a("Depth"));
                let bf = self.n(a("FlangeWidth"));
                let tw = self.n(a("WebThickness"));
                let tf = self.n(a("FlangeThickness"));
                Ok(ProfileRes::Prof(Profiled {
                    dims: Dims::T { d, bf, tw, tf },
                    name,
                    pos,
                    loops: vec![vec![
                        [-tw / 2.0, -d / 2.0],
                        [tw / 2.0, -d / 2.0],
                        [tw / 2.0, d / 2.0 - tf],
                        [bf / 2.0, d / 2.0 - tf],
                        [bf / 2.0, d / 2.0],
                        [-bf / 2.0, d / 2.0],
                        [-bf / 2.0, d / 2.0 - tf],
                        [-tw / 2.0, d / 2.0 - tf],
                    ]],
                }))
            }
            "IfcRectangleProfileDef" => {
                let x = self.n(a("XDim"));
                let y = self.n(a("YDim"));
                Ok(ProfileRes::Prof(Profiled {
                    dims: Dims::Pl { b: x, t: y },
                    name,
                    pos,
                    loops: vec![vec![[-x / 2.0, -y / 2.0], [x / 2.0, -y / 2.0], [x / 2.0, y / 2.0], [-x / 2.0, y / 2.0]]],
                }))
            }
            "IfcRectangleHollowProfileDef" => {
                let x = self.n(a("XDim"));
                let y = self.n(a("YDim"));
                let t = self.n(a("WallThickness"));
                let ro = if pd.get("OuterFilletRadius").is_some_and(|v| v.truthy()) { self.n(a("OuterFilletRadius")) } else { 0.0 };
                let ri = if pd.get("InnerFilletRadius").is_some_and(|v| v.truthy()) { self.n(a("InnerFilletRadius")) } else { 0.0 };
                let mut inner = rounded(x - 2.0 * t, y - 2.0 * t, ri);
                inner.reverse();
                Ok(ProfileRes::Prof(Profiled { dims: Dims::Rhs { h: y, b: x, t }, name, pos, loops: vec![rounded(x, y, ro), inner] }))
            }
            "IfcCircleProfileDef" => {
                let r = self.n(a("Radius"));
                Ok(ProfileRes::Prof(Profiled { dims: Dims::Chs { d: 2.0 * r, t: r }, name, pos, loops: vec![circle_pts(r, 64, 0.0, 0.0)] }))
            }
            "IfcCircleHollowProfileDef" => {
                let r = self.n(a("Radius"));
                let t = self.n(a("WallThickness"));
                let mut inner = circle_pts(r - t, 64, 0.0, 0.0);
                inner.reverse();
                Ok(ProfileRes::Prof(Profiled {
                    dims: Dims::Chs { d: 2.0 * r, t },
                    name,
                    pos,
                    loops: vec![circle_pts(r, 64, 0.0, 0.0), inner],
                }))
            }
            "IfcArbitraryClosedProfileDef" | "IfcArbitraryProfileDefWithVoids" => {
                let outer = match self.curve_pts(pd.a("OuterCurve").href())? {
                    Some(o) => o,
                    None => return Ok(ProfileRes::Why("curve")),
                };
                let mut loops = vec![outer];
                for h in pd.a("InnerCurves").hrefs() {
                    if let Some(q) = self.curve_pts(Some(h))? {
                        loops.push(q);
                    }
                }
                Ok(ProfileRes::Prof(Profiled { dims: Dims::Poly, name, pos: i4(), loops }))
            }
            _ => Ok(ProfileRes::Why("profile")),
        }
    }

    fn mat_name_of(&self, id: Option<f64>, d: u32) -> R<String> {
        let Some(id) = id else { return Ok(String::new()) };
        if d > 4 {
            return Ok(String::new());
        }
        let Some(m) = self.line(id)? else { return Ok(String::new()) };
        let c = cls_name(&m);
        if c == "IfcMaterial" {
            return Ok(s_of(m.a("Name")));
        }
        let first = |v: &JV| -> Option<f64> {
            let JV::L(l) = v else { return None };
            l.first().and_then(JV::href)
        };
        if c.starts_with("IfcMaterialProfileSetUsage") || c.starts_with("IfcMaterialLayerSetUsage") {
            let fid = href_of(m.a("ForProfileSet")).or_else(|| href_of(m.a("ForLayerSet")));
            return self.mat_name_of(fid, d + 1);
        }
        if c == "IfcMaterialProfileSet" {
            return self.mat_name_of(first(m.a("MaterialProfiles")), d + 1);
        }
        if c == "IfcMaterialLayerSet" {
            return self.mat_name_of(first(m.a("MaterialLayers")), d + 1);
        }
        if c == "IfcMaterialConstituentSet" {
            return self.mat_name_of(first(m.a("MaterialConstituents")), d + 1);
        }
        if matches!(c.as_str(), "IfcMaterialProfile" | "IfcMaterialLayer" | "IfcMaterialConstituent") {
            return self.mat_name_of(href_of(m.a("Material")), d + 1);
        }
        if c == "IfcMaterialList" {
            return self.mat_name_of(first(m.a("Materials")), d + 1);
        }
        Ok(String::new())
    }

    /// The concrete slabs and walls as plain shapes for the plates (`slabs`, `walls` part of `readFrameElements`).
    fn read_plates(
        &mut self,
        mat_name: &HashMap<u64, String>,
        type_of: &HashMap<u64, f64>,
        skipped: &mut Vec<Skipped>,
    ) -> R<(Vec<Slab>, Vec<Wall>)> {
        let mut slabs: Vec<Slab> = Vec::new();
        let mut walls: Vec<Wall> = Vec::new();
        let to_mm = self.to_mm;
        let world = |m: &M4, [x, y]: [f64; 2]| -> V3 { mul(apply(m, [x / to_mm, y / to_mm, 0.0]), to_mm) };
        let shoelace = |l: &[[f64; 2]]| -> f64 {
            let mut a = 0.0f64;
            for i in 0..l.len() {
                let q = l[i];
                let n2 = l[(i + 1) % l.len()];
                a += q[0] * n2[1] - n2[0] * q[1];
            }
            a / 2.0
        };
        let kinds = [("IFCSLAB", "slab"), ("IFCWALL", "wall"), ("IFCWALLSTANDARDCASE", "wall")];
        for (t, kind) in kinds {
            for id in self.w.ids(t) {
                let el = self.w.must(id)?;
                let mname = mat_name
                    .get(&(id as u64))
                    .cloned()
                    .or_else(|| type_of.get(&(id as u64)).and_then(|tid| mat_name.get(&(*tid as u64)).cloned()))
                    .unwrap_or_default();
                if material_kind(&mname) != "concrete" {
                    continue;
                }
                let gid = {
                    let gv = el.a("GlobalId").val();
                    if gv.truthy() { gv.string() } else { format!("#{}", crate::js::num_str(id)) }
                };
                let cls = cls_name(&el);
                let body = self.body_solid(&el)?;
                let (solid, bm, full) = match body {
                    Body::Why(why) => {
                        skipped.push(Skipped { id, gid, cls, why });
                        continue;
                    }
                    Body::Solid { solid, m, full } => (solid, m, full),
                };
                let _ = full;
                let Some(solid_line) = self.line(solid)? else {
                    skipped.push(Skipped { id, gid, cls, why: "no-extrusion".into() });
                    continue;
                };
                let pd = match solid_line.a("SweptArea").href() {
                    Some(x) => self.line(x)?,
                    None => None,
                };
                let prof = match pd {
                    Some(p) => match self.profile_of(&p)? {
                        ProfileRes::Prof(p) => p,
                        ProfileRes::Why(why) => {
                            skipped.push(Skipped { id, gid, cls, why: why.into() });
                            continue;
                        }
                    },
                    None => {
                        skipped.push(Skipped { id, gid, cls, why: "profile".into() });
                        continue;
                    }
                };
                let mel = if el.get("ObjectPlacement").is_some_and(|v| v.truthy()) {
                    self.placement(href_of(el.a("ObjectPlacement")), 0)?
                } else {
                    i4()
                };
                let m_solid = compose(
                    &compose(&mel, &bm),
                    &if solid_line.get("Position").is_some_and(|v| v.truthy()) {
                        match solid_line.a("Position").href() {
                            Some(x) => self.axis3(x)?,
                            None => i4(),
                        }
                    } else {
                        i4()
                    },
                );
                let m_prof = compose(&m_solid, &prof.pos);
                let ext_dir = self.dir_of(href_of(solid_line.a("ExtrudedDirection")))?;
                let ext = norm(apply_dir(&m_solid, ext_dir));
                let depth = self.n(solid_line.a("Depth"));
                if !(depth > 0.0) || ext[2].abs() < 0.95 {
                    skipped.push(Skipped { id, gid, cls, why: "not-vertical".into() });
                    continue;
                }
                let base = world(&m_prof, [0.0, 0.0]);
                let (za, zb) = (base[2], base[2] + ext[2] * depth);
                let name0 = el.a("Name").val();
                let tag0 = el.a("Tag").val();
                let raw0 = if name0.truthy() {
                    name0.string()
                } else if tag0.truthy() {
                    tag0.string()
                } else {
                    gid.clone()
                };
                let reference = txt(&raw0, 40);
                if kind == "slab" {
                    let mut outline: Vec<[f64; 2]> = prof.loops[0]
                        .iter()
                        .map(|&q| {
                            let w = world(&m_prof, q);
                            [w[0], w[1]]
                        })
                        .collect();
                    if shoelace(&outline) < 0.0 {
                        outline.reverse();
                    }
                    let holes: Vec<Vec<[f64; 2]>> = prof.loops[1..]
                        .iter()
                        .map(|l| {
                            l.iter()
                                .map(|&q| {
                                    let w = world(&m_prof, q);
                                    [w[0], w[1]]
                                })
                                .collect()
                        })
                        .collect();
                    slabs.push(Slab { gid, reference, outline, holes, z: (za + zb) / 2.0, t: depth });
                    continue;
                }
                let l0 = &prof.loops[0];
                let mut best: Option<(f64, f64)> = None;
                for i in 0..l0.len() {
                    let q = l0[i];
                    let n2 = l0[(i + 1) % l0.len()];
                    let d = (n2[0] - q[0]).hypot(n2[1] - q[1]);
                    if !best.is_some_and(|b| b.0 >= d) {
                        best = Some((d, (n2[1] - q[1]).atan2(n2[0] - q[0])));
                    }
                }
                let Some((_, th)) = best else {
                    skipped.push(Skipped { id, gid, cls, why: "plate-shape".into() });
                    continue;
                };
                let c = (-th).cos();
                let sn = (-th).sin();
                let r: Vec<[f64; 2]> = l0.iter().map(|&[x, y]| [x * c - y * sn, x * sn + y * c]).collect();
                let mut x0 = f64::INFINITY;
                let mut x1 = f64::NEG_INFINITY;
                let mut y0 = f64::INFINITY;
                let mut y1 = f64::NEG_INFINITY;
                for q in &r {
                    x0 = crate::js::min(x0, q[0]);
                    x1 = crate::js::max(x1, q[0]);
                    y0 = crate::js::min(y0, q[1]);
                    y1 = crate::js::max(y1, q[1]);
                }
                if shoelace(&r).abs() < 0.9 * (x1 - x0) * (y1 - y0) || prof.loops.len() > 1 {
                    skipped.push(Skipped { id, gid, cls, why: "plate-shape".into() });
                    continue;
                }
                let ct = th.cos();
                let st = th.sin();
                let back = |[x, y]: [f64; 2]| -> [f64; 2] { [x * ct - y * st, x * st + y * ct] };
                let ym = (y0 + y1) / 2.0;
                let a2 = world(&m_prof, back([x0, ym]));
                let b2 = world(&m_prof, back([x1, ym]));
                walls.push(Wall {
                    gid,
                    reference,
                    from: [a2[0], a2[1]],
                    to: [b2[0], b2[1]],
                    z0: crate::js::min(za, zb),
                    z1: crate::js::max(za, zb),
                    t: y1 - y0,
                });
            }
        }
        Ok((slabs, walls))
    }
}

/// `readFrameElements(W, api, mid)`: the beams, columns and members of the model, ready for the analysis, with the
/// elements that could not be read (`skipped`), the model's length unit, and the concrete slabs and walls.
pub fn read_frame_elements(w: &W<'_>) -> R<FrameElements> {
    let mut r = Reader { w, to_mm: 1000.0, unit: "metre".into(), place_cache: HashMap::new(), beam_sets: None };

    // units
    if let Some(&ua) = w.ids("IFCUNITASSIGNMENT").first() {
        if let Some(lu) = w.line(ua)? {
            for unit_id in lu.a("Units").hrefs() {
                let Some(u) = w.line(unit_id)? else { continue };
                if u.a("UnitType").val_str().as_deref() != Some("LENGTHUNIT") {
                    continue;
                }
                if let Some(s) = si_scale(&u) {
                    r.to_mm = s * 1000.0;
                    let pre = u.a("Prefix").val();
                    r.unit = format!("{}metre", if pre.truthy() { pre.string().to_lowercase() } else { String::new() });
                } else if u.get("ConversionFactor").is_some_and(|v| v.truthy()) {
                    let mwu = match u.a("ConversionFactor").href() {
                        Some(x) => w.line(x)?,
                        None => None,
                    };
                    let f = mwu.as_ref().map(|m| m.a("ValueComponent").val().number()).unwrap_or(f64::NAN);
                    let base = match mwu.as_ref().and_then(|m| m.a("UnitComponent").href()) {
                        Some(uc) => w.line(uc)?.and_then(|l| si_scale(&l)),
                        None => None,
                    };
                    if f.is_finite() && base.is_some() {
                        r.to_mm = f * base.unwrap_or(1.0) * 1000.0;
                        r.unit = s_of(u.a("Name")).to_lowercase();
                    }
                }
            }
        }
    }
    let to_mm = r.to_mm;

    // materials and types
    let mut mat_name: HashMap<u64, String> = HashMap::new();
    for id in w.ids("IFCRELASSOCIATESMATERIAL") {
        let Some(rel) = w.line(id)? else { continue };
        let nm = r.mat_name_of(href_of(rel.a("RelatingMaterial")), 0)?;
        if !nm.is_empty() {
            for o in rel.a("RelatedObjects").hrefs() {
                mat_name.insert(o as u64, nm.clone());
            }
        }
    }
    let mut type_of: HashMap<u64, f64> = HashMap::new();
    for id in w.ids("IFCRELDEFINESBYTYPE") {
        let Some(rel) = w.line(id)? else { continue };
        let ty = rel.a("RelatingType").href();
        if let Some(ty) = ty {
            for o in rel.a("RelatedObjects").hrefs() {
                type_of.insert(o as u64, ty);
            }
        }
    }

    let mut elements: Vec<Element> = Vec::new();
    let mut skipped: Vec<Skipped> = Vec::new();

    for (t, kind) in TYPES {
        for id in w.ids(t) {
            let el = w.must(id)?;
            let gid = {
                let gv = el.a("GlobalId").val();
                if gv.truthy() { gv.string() } else { format!("#{}", crate::js::num_str(id)) }
            };
            let cls = cls_name(&el);
            let body = r.body_solid(&el)?;
            let (solid, bm, full) = match body {
                Body::Why(why) => {
                    skipped.push(Skipped { id, gid, cls, why });
                    continue;
                }
                Body::Solid { solid, m, full } => (solid, m, full),
            };
            let Some(solid_line) = r.line(solid)? else {
                skipped.push(Skipped { id, gid, cls, why: "no-extrusion".into() });
                continue;
            };
            let pd = match solid_line.a("SweptArea").href() {
                Some(x) => r.line(x)?,
                None => None,
            };
            let prof = match pd {
                Some(p) => match r.profile_of(&p)? {
                    ProfileRes::Prof(p) => p,
                    ProfileRes::Why(why) => {
                        skipped.push(Skipped { id, gid, cls, why: why.into() });
                        continue;
                    }
                },
                None => {
                    skipped.push(Skipped { id, gid, cls, why: "profile".into() });
                    continue;
                }
            };
            let mel = if el.get("ObjectPlacement").is_some_and(|v| v.truthy()) {
                r.placement(href_of(el.a("ObjectPlacement")), 0)?
            } else {
                i4()
            };
            let m_solid = compose(
                &compose(&mel, &bm),
                &if solid_line.get("Position").is_some_and(|v| v.truthy()) {
                    match solid_line.a("Position").href() {
                        Some(x) => r.axis3(x)?,
                        None => i4(),
                    }
                } else {
                    i4()
                },
            );
            let m_prof = compose(&m_solid, &prof.pos);
            let ext_dir = r.dir_of(href_of(solid_line.a("ExtrudedDirection")))?;
            let ext = norm(apply_dir(&m_solid, ext_dir));
            let depth = r.n(solid_line.a("Depth"));
            let u = norm(m_prof.x);
            let v = norm(m_prof.y);
            if dot(ext, u).abs() > 1e-3 || dot(ext, v).abs() > 1e-3 {
                skipped.push(Skipped { id, gid, cls, why: "not-square".into() });
                continue;
            }
            if !(depth > 0.0) {
                skipped.push(Skipped { id, gid, cls, why: "zero-length".into() });
                continue;
            }
            // section about its centroid; the axis through the centroid
            let s = poly_section(&prof.loops);
            let cu = s["cu"].as_f64().unwrap_or(f64::NAN);
            let cv = s["cv"].as_f64().unwrap_or(f64::NAN);
            let c0 = mul(apply(&m_prof, [cu / to_mm, cv / to_mm, 0.0]), to_mm);
            let mut a = c0;
            let mut e = add(c0, mul(ext, depth));
            if let Some(c) = &full {
                a = add(c0, mul(ext, -c.from));
                e = add(a, mul(ext, c.len));
            }
            if dot(cross(u, v), ext) < 0.0 {
                std::mem::swap(&mut a, &mut e);
            }
            let loops: Vec<Vec<[f64; 2]>> = prof.loops.iter().map(|l| l.iter().map(|&[x, y]| [x - cu, y - cv]).collect()).collect();
            let sp = section_of_loops(&prof.dims, &loops);
            // the section's bounding box for its size
            let mut bb = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
            for &[x, y] in &loops[0] {
                bb[0] = crate::js::min(bb[0], x);
                bb[1] = crate::js::max(bb[1], x);
                bb[2] = crate::js::min(bb[2], y);
                bb[3] = crate::js::max(bb[3], y);
            }
            let size = crate::js::max(bb[1] - bb[0], bb[3] - bb[2]);
            let mname = mat_name
                .get(&(id as u64))
                .cloned()
                .or_else(|| type_of.get(&(id as u64)).and_then(|tid| mat_name.get(&(*tid as u64)).cloned()))
                .unwrap_or_default();
            let mkind = material_kind(&mname);
            let mat = Mat::named(if mname.is_empty() { mkind } else { &mname }, mkind);
            let mut sec_name = prof.name.clone();
            if sec_name.is_empty() {
                sec_name = txt(&s_of(el.a("ObjectType")), 40);
            }
            if sec_name.is_empty() {
                sec_name = prof.dims.kind().into();
            }
            let approx_j = prof.dims.kind() == "POLY";
            let shape = if prof.dims.kind() == "I" {
                if let Dims::I { d, bf, tw, tf, r } = &prof.dims {
                    let (d, bf, tw, tf, r) = (*d, *bf, *tw, *tf, *r);
                    if d > 0.0 && bf > 0.0 && tw > 0.0 && tf > 0.0 {
                        let mut names = vec![prof.name.clone()];
                        let ot = el.a("ObjectType").val();
                        if ot.truthy() {
                            names.push(ot.string());
                        }
                        let rolled = rolled_i_shape(&names, &IShapeDims { d, bf, tw, tf });
                        let rr = if r == 0.0 || !r.is_finite() { 0.0 } else { r };
                        Some(SecShape { kind: "I".into(), d, bf, tw, tf, r: rr, welded: rolled.is_none() })
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
            elements.push(Element {
                id,
                gid,
                cls,
                kind: kind.into(),
                name: txt(
                    &{
                        let n = el.a("Name").val();
                        let t = el.a("Tag").val();
                        if n.truthy() {
                            n.string()
                        } else if t.truthy() {
                            t.string()
                        } else {
                            String::new()
                        }
                    },
                    60,
                ),
                a,
                b: e,
                u,
                v,
                sec: Section { name: sec_name, a: sp.a, iy: sp.iy, iz: sp.iz, j: sp.j, roll: sp.roll, shape },
                size,
                mat,
                approx_j,
            });
        }
    }

    let (slabs, walls) = r.read_plates(&mat_name, &type_of, &mut skipped)?;
    Ok(FrameElements { elements, skipped, unit: r.unit, slabs, walls })
}

/// `siScale(u)`: the SI prefix scale when the unit is a metre (1 for no prefix, and for a prefix outside the table).
fn si_scale(u: &Line) -> Option<f64> {
    if u.a("Name").val_str().as_deref() != Some("METRE") {
        return None;
    }
    let pre = u.a("Prefix").val();
    if !pre.truthy() {
        return Some(1.0);
    }
    Some(match pre.string().as_str() {
        "KILO" => 1e3,
        "HECTO" => 100.0,
        "DECA" => 10.0,
        "DECI" => 0.1,
        "CENTI" => 0.01,
        "MILLI" => 1e-3,
        "MICRO" => 1e-6,
        _ => 1.0,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::Value as J;

    use super::*;
    use crate::wapi::Api;

    fn oracle() -> J {
        serde_json::from_str(include_str!("analysis_bim_oracle.json")).expect("oracle json")
    }

    /// Numbers are compared with a relative 1e-9 (plus 1e-6 for values at zero): the same operations in the same
    /// order, but the trigonometric functions of the C library and V8 can differ in the last bits.
    fn close(a: &J, b: &J) -> bool {
        match (a, b) {
            (J::Number(x), J::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap_or(f64::NAN), y.as_f64().unwrap_or(f64::NAN));
                (x - y).abs() <= 1e-9 * x.abs().max(y.abs()) + 1e-6
            }
            (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(u, v)| close(u, v)),
            (J::Object(x), J::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| close(v, w))),
            _ => a == b,
        }
    }

    fn read(ifc: &str) -> J {
        let mut api = Api::open(Arc::from(ifc.as_bytes().to_vec().into_boxed_slice()), 7).expect("open model");
        let w = W::new(&mut api).expect("writer");
        read_frame_elements(&w).expect("read").to_json()
    }

    #[test]
    fn material_kind_matches_the_js_oracle() {
        let o = oracle();
        for row in o["box"]["materialKind"].as_array().expect("rows") {
            let name = row[0].as_str().unwrap_or("");
            assert_eq!(material_kind(name), row[1].as_str().unwrap_or(""), "materialKind({name:?})");
        }
    }

    #[test]
    fn rolled_i_shape_matches_the_js_oracle() {
        let o = oracle();
        for row in o["box"]["rolledIShape"].as_array().expect("rows") {
            let names: Vec<String> =
                row["names"].as_array().map(|a| a.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default();
            let d = &row["dims"];
            let dims = IShapeDims {
                d: d["d"].as_f64().unwrap_or(f64::NAN),
                bf: d["bf"].as_f64().unwrap_or(f64::NAN),
                tw: d["tw"].as_f64().unwrap_or(f64::NAN),
                tf: d["tf"].as_f64().unwrap_or(f64::NAN),
            };
            let want = row["out"].as_str().map(str::to_string);
            assert_eq!(rolled_i_shape(&names, &dims), want, "rolledIShape({names:?})");
        }
    }

    #[test]
    fn read_frame_elements_matches_the_js_oracle() {
        let o = oracle();
        for key in ["mm", "feet"] {
            let ifc = o[key]["ifc"].as_str().unwrap_or("");
            let got = read(ifc);
            let want = &o[key]["out"];
            assert!(close(&got, want), "{key}: readFrameElements differs\n got: {got}\nwant: {want}");
        }
    }
}
