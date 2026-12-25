//! river.js — the river model for 1D steady-flow water surface profiles (0.8 SU.957). No DOM, no strings: problems
//! come back as codes the UI words (`river.issue.<code>`).
//!
//! Conventions (those of the usual 1D river programs, so a student's hand notes carry over):
//!   - The CENTRELINE is drawn in the direction of flow (upstream → downstream).
//!   - RIVER STATION rs = distance along the centreline measured from its DOWNSTREAM end, so rs grows upstream.
//!   - A cross-section's points are `{ o, z }`: o = offset along the section's cut line, increasing LEFT TO RIGHT
//!     LOOKING DOWNSTREAM, 0 where it crosses the centreline. Offsets never go back (equal offsets = a vertical wall).
//!   - BANKS [oL, oR] split the section into left overbank (LOB, o < oL), main channel and right overbank (ROB, o > oR).
//!   - line / lineAt0: the plan cut line (left to right looking downstream) and the distance along it where o = 0.
//!   - REACH LENGTHS { lob, ch, rob } are from this section to the NEXT ONE DOWNSTREAM (0 at the most downstream section).
//!   - MANNING n zones [{ o, n }]: each n holds from its o to the next zone's o (the first from the section's left end).
//!   - INEFF [{ o0, o1, trigger }]: ineffective flow areas: the part of the section between o0 and o1 holds water but
//!     does not carry flow — its area, wetted perimeter, top width and conveyance are left out — while the water
//!     surface is below `trigger` (null = always). LEVEES { left: { o, z } | null, right: { o, z } | null }: ground
//!     beyond a levee is cut off from the river while the water surface is below the crest z — the same as an
//!     ineffective area from the section's end to the levee with the crest as its trigger.
//!   - cc / ce: contraction / expansion coefficients for the reach from this section to the next one downstream
//!     (defaults 0.1 / 0.3: gradual transitions).
//!   - alpha: null = computed from the conveyance split (the normal case); a number fixes the velocity-head
//!     coefficient (only for checks against hand methods that assume one, e.g. Chow's α = 1.10).
//!   - PROFILES [{ name, q, changes: [{ rs, q }], down, up }]: q enters at the upstream end; a change at rs holds
//!     from that section downstream. Boundaries: { type: 'normal', slope } | { type: 'ws', wse } | { type: 'critical' }.
//!   - settings { spacing, left, right, bank, n, nOver }: how the sections were cut from the ground (kept for Cut again).
//!   - units 'm' (SI: Manning constant 1, g 9.80665 m/s²) or 'ft' (US: 1.486, g 32.174 ft/s²).
//!
//!   RIVER_DEFAULTS(units) → { spacing, left, right, bank, n, nOver, cc, ce }
//!   UNIT_CONST[units] → { k, g }
//!   cleanRiver(obj) → model | null           (untrusted: the project file) every number checked, lists capped
//!   newRiver({ name, units, centreline }) → model
//!   riverStation(centreline, p) → { rs, off }
//!   sectionFromLine(surface, centreline, line, opts) → section | null
//!   sectionsAlong(surface, centreline, { spacing, left, right, bank, n, nOver }) → [section]
//!   setReachLengths(model) → model
//!   ordered(model) → sections sorted downstream first (rs ascending)
//!   flowAt(profile, rs) → q
//!   nZonesFor(section) → [{ o0, o1, n }]
//!   ineffectiveOf(section) → [{ o0, o1, trigger }]
//!   check(model) → [{ code, id?, rs?, profile? }]

use crate::geo::P2;
use crate::js::{J, Obj, fin, hypot, int32, max, min, number, round_fixed, slice16, sort_by, to_js_string, truthy};
use crate::sections::OZ;
use crate::terrain_section::{crossing, cut_section, line_length, locate_on, lowest, point_at, square_across};
use crate::tin::Surface;
use serde_json::{Map, Value};
use std::collections::HashSet;

/// The most sections one river holds.
pub const MAX_SECTIONS: usize = 500;
/// The most points one cross-section holds.
pub const MAX_POINTS: usize = 1000;
/// The most flow profiles one river holds.
pub const MAX_PROFILES: usize = 20;
/// The most flow changes one profile holds.
pub const MAX_CHANGES: usize = 100;
/// The boundary kinds a profile may name.
pub const BOUNDARY_TYPES: [&str; 3] = ["normal", "ws", "critical"];

/// `{ k, g }`: the Manning constant and gravity of the units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitConst {
    pub k: f64,
    pub g: f64,
}
impl J for UnitConst {
    fn j(&self) -> Value {
        crate::jo! { "k" => self.k, "g" => self.g }
    }
}

/// `UNIT_CONST[units]` → `{ k, g }` (unknown units read as 'm').
pub fn unit_const(units: &str) -> UnitConst {
    if units == "ft" { UnitConst { k: 1.486, g: 32.174 } } else { UnitConst { k: 1.0, g: 9.80665 } }
}

/// `RIVER_DEFAULTS(units)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverDefaults {
    pub spacing: f64,
    pub left: f64,
    pub right: f64,
    pub bank: f64,
    pub n: f64,
    pub n_over: f64,
    pub cc: f64,
    pub ce: f64,
}
impl J for RiverDefaults {
    fn j(&self) -> Value {
        crate::jo! { "spacing" => self.spacing, "left" => self.left, "right" => self.right, "bank" => self.bank,
        "n" => self.n, "nOver" => self.n_over, "cc" => self.cc, "ce" => self.ce }
    }
}

/// `RIVER_DEFAULTS(units)`: the placeholders to start from (SI or US).
pub fn river_defaults(units: &str) -> RiverDefaults {
    if units == "ft" {
        RiverDefaults { spacing: 200.0, left: 300.0, right: 300.0, bank: 30.0, n: 0.035, n_over: 0.08, cc: 0.1, ce: 0.3 }
    } else {
        RiverDefaults { spacing: 50.0, left: 100.0, right: 100.0, bank: 10.0, n: 0.035, n_over: 0.08, cc: 0.1, ce: 0.3 }
    }
}

/// A Manning n zone `{ o, n }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NZ {
    pub o: f64,
    pub n: f64,
}
impl J for NZ {
    fn j(&self) -> Value {
        crate::jo! { "o" => self.o, "n" => self.n }
    }
}

/// A zone clipped to the section `{ o0, o1, n }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub o0: f64,
    pub o1: f64,
    pub n: f64,
}
impl J for Zone {
    fn j(&self) -> Value {
        crate::jo! { "o0" => self.o0, "o1" => self.o1, "n" => self.n }
    }
}

/// An ineffective flow area `{ o0, o1, trigger }` (trigger null = always).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ineff {
    pub o0: f64,
    pub o1: f64,
    pub trigger: Option<f64>,
}
impl J for Ineff {
    fn j(&self) -> Value {
        crate::jo! { "o0" => self.o0, "o1" => self.o1, "trigger" => self.trigger }
    }
}

/// A levee `{ o, z }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levee {
    pub o: f64,
    pub z: f64,
}
impl J for Levee {
    fn j(&self) -> Value {
        crate::jo! { "o" => self.o, "z" => self.z }
    }
}
/// The section's two levees `{ left, right }` (either null).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levees {
    pub left: Option<Levee>,
    pub right: Option<Levee>,
}
impl J for Levees {
    fn j(&self) -> Value {
        crate::jo! { "left" => self.left, "right" => self.right }
    }
}

/// The reach lengths from a section to the next one downstream `{ lob, ch, rob }` (null = not set).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub lob: Option<f64>,
    pub ch: Option<f64>,
    pub rob: Option<f64>,
}
impl J for Reach {
    fn j(&self) -> Value {
        crate::jo! { "lob" => self.lob, "ch" => self.ch, "rob" => self.rob }
    }
}

/// A cross-section.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub id: String,
    pub rs: f64,
    pub name: String,
    pub line: Vec<P2>,
    pub line_at0: Option<f64>,
    pub pts: Vec<OZ>,
    pub banks: [f64; 2],
    pub n: Vec<NZ>,
    pub reach: Reach,
    pub cc: f64,
    pub ce: f64,
    pub alpha: Option<f64>,
    pub gaps: bool,
    pub ineff: Vec<Ineff>,
    pub levees: Option<Levees>,
    /// true for a cleaned section (cleanRiver: the `ineff` and `levees` keys are written); false for a section cut
    /// from the plan (sectionFromLine / sectionsAlong: those two keys are absent).
    pub cleaned: bool,
}
impl J for Section {
    fn j(&self) -> Value {
        let mut o = Obj::new()
            .set("id", self.id.as_str())
            .set("rs", self.rs)
            .set("name", self.name.as_str())
            .set("line", &self.line)
            .set("lineAt0", self.line_at0)
            .set("pts", &self.pts)
            .set("banks", self.banks)
            .set("n", &self.n)
            .set("reach", &self.reach)
            .set("cc", self.cc)
            .set("ce", self.ce)
            .set("alpha", self.alpha)
            .set("gaps", self.gaps);
        if self.cleaned {
            o.put("ineff", &self.ineff);
            o.put("levees", &self.levees);
        }
        o.done()
    }
}

/// A flow change `{ rs, q }`: q holds from rs downstream.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub rs: f64,
    pub q: f64,
}
impl J for Change {
    fn j(&self) -> Value {
        crate::jo! { "rs" => self.rs, "q" => self.q }
    }
}

/// A profile boundary.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Boundary {
    Normal { slope: f64 },
    Ws { wse: f64 },
    Critical,
}
impl J for Boundary {
    fn j(&self) -> Value {
        match self {
            Boundary::Normal { slope } => Obj::new().set("type", "normal").set("slope", *slope).done(),
            Boundary::Ws { wse } => Obj::new().set("type", "ws").set("wse", *wse).done(),
            Boundary::Critical => Obj::new().set("type", "critical").done(),
        }
    }
}

/// A flow profile `{ name, q, changes, down, up }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub q: f64,
    pub changes: Vec<Change>,
    pub down: Option<Boundary>,
    pub up: Option<Boundary>,
}
impl J for Profile {
    fn j(&self) -> Value {
        crate::jo! { "name" => self.name.as_str(), "q" => self.q, "changes" => &self.changes,
        "down" => self.down, "up" => self.up }
    }
}

/// How the sections were cut `{ spacing, left, right, bank, n, nOver }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub spacing: f64,
    pub left: f64,
    pub right: f64,
    pub bank: f64,
    pub n: f64,
    pub n_over: f64,
}
impl J for Settings {
    fn j(&self) -> Value {
        crate::jo! { "spacing" => self.spacing, "left" => self.left, "right" => self.right, "bank" => self.bank,
        "n" => self.n, "nOver" => self.n_over }
    }
}

/// A culvert structure (see river-structures.js for what each field means).
#[derive(Clone, Debug, PartialEq)]
pub struct Culvert {
    pub id: String,
    pub rs: f64,
    pub name: String,
    pub shape: &'static str,
    pub rise: f64,
    pub span: f64,
    pub barrels: i32,
    pub length: f64,
    pub inv_up: f64,
    pub inv_down: f64,
    pub n: f64,
    pub ke: f64,
    pub cd: f64,
    pub cw: f64,
    pub road_crest: Option<f64>,
    pub road_length: f64,
    pub road_cw: f64,
}
impl J for Culvert {
    fn j(&self) -> Value {
        crate::jo! { "id" => self.id.as_str(), "rs" => self.rs, "name" => self.name.as_str(), "kind" => "culvert",
        "shape" => self.shape, "rise" => self.rise, "span" => self.span, "barrels" => self.barrels,
        "length" => self.length, "invUp" => self.inv_up, "invDown" => self.inv_down, "n" => self.n,
        "ke" => self.ke, "cd" => self.cd, "cw" => self.cw, "roadCrest" => self.road_crest,
        "roadLength" => self.road_length, "roadCw" => self.road_cw }
    }
}

/// A bridge pier `{ o, w }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pier {
    pub o: f64,
    pub w: f64,
}
impl J for Pier {
    fn j(&self) -> Value {
        crate::jo! { "o" => self.o, "w" => self.w }
    }
}

/// A bridge structure.
#[derive(Clone, Debug, PartialEq)]
pub struct Bridge {
    pub id: String,
    pub rs: f64,
    pub name: String,
    pub abut_l: f64,
    pub abut_r: f64,
    pub low_chord: f64,
    pub deck_top: f64,
    pub deck_width: f64,
    pub piers: Vec<Pier>,
    pub cd: f64,
    pub cw: f64,
    pub cc: f64,
    pub ce: f64,
    pub weir_length: Option<f64>,
}
impl J for Bridge {
    fn j(&self) -> Value {
        crate::jo! { "id" => self.id.as_str(), "rs" => self.rs, "name" => self.name.as_str(), "kind" => "bridge",
        "abutL" => self.abut_l, "abutR" => self.abut_r, "lowChord" => self.low_chord, "deckTop" => self.deck_top,
        "deckWidth" => self.deck_width, "piers" => &self.piers, "cd" => self.cd, "cw" => self.cw,
        "cc" => self.cc, "ce" => self.ce, "weirLength" => self.weir_length }
    }
}

/// A culvert or bridge.
#[derive(Clone, Debug, PartialEq)]
pub enum Structure {
    Culvert(Culvert),
    Bridge(Bridge),
}
impl J for Structure {
    fn j(&self) -> Value {
        match self {
            Structure::Culvert(c) => c.j(),
            Structure::Bridge(b) => b.j(),
        }
    }
}

/// A river model.
#[derive(Clone, Debug, PartialEq)]
pub struct River {
    pub format: &'static str,
    pub v: u32,
    pub id: String,
    pub name: String,
    pub units: &'static str,
    pub centreline: Vec<P2>,
    pub sections: Vec<Section>,
    pub profiles: Vec<Profile>,
    pub regime: &'static str,
    pub settings: Settings,
    pub joins_to: Option<String>,
    pub structures: Vec<Structure>,
}
impl J for River {
    fn j(&self) -> Value {
        let mut o = Obj::new()
            .set("format", self.format)
            .set("v", self.v)
            .set("id", self.id.as_str())
            .set("name", self.name.as_str())
            .set("units", self.units)
            .set("centreline", &self.centreline)
            .set("sections", &self.sections)
            .set("profiles", &self.profiles)
            .set("regime", self.regime)
            .set("settings", &self.settings);
        if let Some(j) = &self.joins_to {
            o.put("joinsTo", j.as_str());
        }
        if !self.structures.is_empty() {
            o.put("structures", &self.structures);
        }
        o.done()
    }
}

/// The station/offset of a point on the centreline `{ rs, off }` (off > 0 = right looking downstream).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverStation {
    pub rs: f64,
    pub off: f64,
}
impl J for RiverStation {
    fn j(&self) -> Value {
        crate::jo! { "rs" => self.rs, "off" => self.off }
    }
}

/// A problem found by `check`: `{ code, id?, rs?, profile? }`.
#[derive(Clone, Debug, PartialEq)]
pub struct Issue {
    pub code: &'static str,
    pub id: Option<String>,
    pub rs: Option<f64>,
    pub profile: Option<String>,
}
impl J for Issue {
    fn j(&self) -> Value {
        let mut o = Obj::new().set("code", self.code);
        if let Some(id) = &self.id {
            o.put("id", id.as_str());
        }
        if let Some(rs) = self.rs {
            o.put("rs", rs);
        }
        if let Some(p) = &self.profile {
            o.put("profile", p.as_str());
        }
        o.done()
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Reading untrusted project data

/// `typeof v === 'object' && v !== null` (JS arrays count as objects).
fn as_obj(v: Option<&Value>) -> Option<&Value> {
    v.filter(|v| v.is_object() || v.is_array())
}

/// `big(v)`: finite and |v| < 1e9.
fn big(v: Option<&Value>) -> Option<f64> {
    fin(v).filter(|x| x.abs() < 1e9)
}

/// `posn(v, max)`: positive and below max.
fn posn(v: Option<&Value>, max: f64) -> Option<f64> {
    fin(v).filter(|x| *x > 0.0 && *x < max)
}

/// `xy(p)` → `{ x, y }` | null.
fn xy(p: &Value) -> Option<P2> {
    let p = as_obj(Some(p))?;
    let x = big(p.get("x"))?;
    let y = big(p.get("y"))?;
    Some(P2 { x, y })
}

/// `line(a, max)`.
fn clean_line(a: Option<&Value>, max: usize) -> Vec<P2> {
    let Some(arr) = a.and_then(Value::as_array) else { return Vec::new() };
    arr.iter().take(max).filter_map(xy).collect()
}

/// `cleanBoundary(b)`.
fn clean_boundary(b: Option<&Value>) -> Option<Boundary> {
    let b = as_obj(b)?;
    match b.get("type").and_then(Value::as_str) {
        Some("normal") => {
            let slope = fin(b.get("slope")).filter(|s| *s > 0.0 && *s < 1.0)?;
            Some(Boundary::Normal { slope })
        }
        Some("ws") => big(b.get("wse")).map(|wse| Boundary::Ws { wse }),
        Some("critical") => Some(Boundary::Critical),
        _ => None,
    }
}

fn clean_ineff(a: Option<&Value>, lo: f64, hi: f64) -> Vec<Ineff> {
    let Some(arr) = a.and_then(Value::as_array) else { return Vec::new() };
    arr.iter()
        .take(20)
        .filter_map(|r| {
            let r = as_obj(Some(r))?;
            let o0 = big(r.get("o0"))?;
            let o1 = big(r.get("o1"))?;
            Some(Ineff { o0: max(lo, min(o0, o1)), o1: min(hi, max(o0, o1)), trigger: big(r.get("trigger")) })
        })
        .filter(|r| r.o1 > r.o0)
        .collect()
}

fn clean_levees(l: Option<&Value>, lo: f64, hi: f64) -> Option<Levees> {
    let one = |v: Option<&Value>| -> Option<Levee> {
        let v = as_obj(v)?;
        let o = big(v.get("o"))?;
        let z = big(v.get("z"))?;
        (o >= lo && o <= hi).then_some(Levee { o, z })
    };
    let l = as_obj(l)?;
    let left = one(l.get("left"));
    let right = one(l.get("right"));
    if left.is_some() || right.is_some() { Some(Levees { left, right }) } else { None }
}

fn clean_section(s: Option<&Value>, i: usize, units: &str) -> Option<Section> {
    let s = as_obj(s)?;
    let rs = big(s.get("rs"))?;
    let d = river_defaults(units);
    let pts_in = s.get("pts").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let pts: Vec<OZ> = pts_in
        .iter()
        .take(MAX_POINTS)
        .filter_map(|p| {
            let p = as_obj(Some(p))?;
            Some(OZ { o: big(p.get("o"))?, z: big(p.get("z"))? })
        })
        .collect();
    for k in 1..pts.len() {
        if pts[k].o < pts[k - 1].o {
            return None; // offsets never go back
        }
    }
    if pts.len() < 2 {
        return None;
    }
    let lo = pts.first()?.o;
    let hi = pts.last()?.o;
    let mut banks = match s.get("banks").and_then(Value::as_array) {
        Some(b) => match (b.first().and_then(|v| big(Some(v))), b.get(1).and_then(|v| big(Some(v)))) {
            (Some(a), Some(c)) => [a, c],
            _ => [lo, hi],
        },
        None => [lo, hi],
    };
    banks = [max(lo, min(hi, banks[0])), max(lo, min(hi, banks[1]))];
    if banks[1] <= banks[0] {
        banks = [lo, hi];
    }
    let n_in = s.get("n").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let mut n: Vec<NZ> = n_in
        .iter()
        .take(50)
        .filter_map(|z| {
            let z = as_obj(Some(z))?;
            let o = big(z.get("o"))?;
            let n = fin(z.get("n")).filter(|n| *n > 0.0 && *n < 1.0)?;
            Some(NZ { o, n })
        })
        .collect();
    sort_by(&mut n, |a, b| a.o - b.o);
    if n.is_empty() {
        n = vec![NZ { o: lo, n: d.n_over }, NZ { o: banks[0], n: d.n }, NZ { o: banks[1], n: d.n_over }];
    }
    let reach_v = s.get("reach").filter(|v| v.is_object() || v.is_array());
    let len = |k: &str| -> Option<f64> {
        let v = reach_v.and_then(|r| r.get(k));
        fin(v).filter(|x| *x >= 0.0 && *x < 1e7)
    };
    let reach = Reach { lob: len("lob"), ch: len("ch"), rob: len("rob") };
    let id = match s.get("id") {
        Some(Value::String(x)) if !x.is_empty() => slice16(x, 40),
        _ => format!("xs{}", i + 1),
    };
    let name = match s.get("name") {
        Some(Value::String(x)) => slice16(x, 80),
        _ => String::new(),
    };
    Some(Section {
        id,
        rs,
        name,
        line: clean_line(s.get("line"), 50),
        line_at0: big(s.get("lineAt0")),
        pts,
        banks,
        n,
        reach,
        cc: fin(s.get("cc")).filter(|x| (0.0..=1.0).contains(x)).unwrap_or(d.cc),
        ce: fin(s.get("ce")).filter(|x| (0.0..=1.0).contains(x)).unwrap_or(d.ce),
        alpha: fin(s.get("alpha")).filter(|x| (1.0..=5.0).contains(x)),
        gaps: matches!(s.get("gaps"), Some(Value::Bool(true))),
        ineff: clean_ineff(s.get("ineff"), lo, hi),
        levees: clean_levees(s.get("levees"), lo, hi),
        cleaned: true,
    })
}

fn clean_settings(v: Option<&Value>, units: &str) -> Settings {
    let d = river_defaults(units);
    let v = as_obj(v);
    let pos = |k: &str, dv: f64| -> f64 {
        let x = v.and_then(|o| o.get(k)).and_then(|x| fin(Some(x)));
        x.filter(|x| *x > 0.0 && *x < 1e5).unwrap_or(dv)
    };
    let frac = |k: &str, dv: f64| -> f64 {
        let x = v.and_then(|o| o.get(k)).and_then(|x| fin(Some(x)));
        x.filter(|x| *x > 0.0 && *x < 1.0).unwrap_or(dv)
    };
    Settings {
        spacing: pos("spacing", d.spacing),
        left: pos("left", d.left),
        right: pos("right", d.right),
        bank: pos("bank", d.bank),
        n: frac("n", d.n),
        n_over: frac("nOver", d.n_over),
    }
}

/// Culverts and bridges (untrusted): every number checked, a bad one dropped. See river-structures.js for what each
/// field means.
pub fn clean_structures(a: Option<&Value>, units: &str) -> Vec<Structure> {
    let mut out: Vec<Structure> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let ft = units == "ft";
    let cd_ke = 0.5;
    let cd_cd_c = 0.6;
    let cd_cw = if ft { 3.1 } else { 1.7 };
    let Some(arr) = a.and_then(Value::as_array) else { return out };
    for s in arr.iter().take(50) {
        let Some(s) = as_obj(Some(s)) else { continue };
        let Some(rs) = big(s.get("rs")) else { continue };
        let mut id = match s.get("id") {
            Some(Value::String(x)) if !x.is_empty() => slice16(x, 40),
            _ => format!("st{}", out.len() + 1),
        };
        if seen.contains(&id) {
            id = format!("{}-{}", id, seen.len());
        }
        seen.insert(id.clone());
        let name = match s.get("name") {
            Some(Value::String(x)) => slice16(x, 80),
            _ => String::new(),
        };
        match s.get("kind").and_then(Value::as_str) {
            Some("culvert") => {
                let (Some(rise), Some(length)) = (posn(s.get("rise"), 100.0), posn(s.get("length"), 1e4)) else { continue };
                let (Some(inv_up), Some(inv_down)) = (big(s.get("invUp")), big(s.get("invDown"))) else { continue };
                let shape = if s.get("shape").and_then(Value::as_str) == Some("circle") { "circle" } else { "box" };
                let span = if shape == "box" { posn(s.get("span"), 1000.0) } else { Some(rise) };
                let Some(span) = span else { continue };
                let barrels_raw = int32(number(s.get("barrels")));
                let barrels_raw = if barrels_raw == 0.0 { 1.0 } else { barrels_raw };
                let barrels = max(1.0, min(20.0, barrels_raw)) as i32;
                out.push(Structure::Culvert(Culvert {
                    id,
                    rs,
                    name,
                    shape,
                    rise,
                    span,
                    barrels,
                    length,
                    inv_up,
                    inv_down,
                    n: fin(s.get("n")).filter(|x| *x > 0.0 && *x < 0.2).unwrap_or(0.013),
                    ke: fin(s.get("ke")).filter(|x| (0.0..=2.0).contains(x)).unwrap_or(cd_ke),
                    cd: fin(s.get("cd")).filter(|x| *x > 0.0 && *x <= 1.0).unwrap_or(cd_cd_c),
                    cw: posn(s.get("cw"), 10.0).unwrap_or(cd_cw),
                    road_crest: big(s.get("roadCrest")),
                    road_length: posn(s.get("roadLength"), 1e5).unwrap_or(if ft { 100.0 } else { 30.0 }),
                    road_cw: posn(s.get("roadCw"), 10.0).unwrap_or(cd_cw),
                }));
            }
            Some("bridge") => {
                let (Some(abut_l), Some(abut_r), Some(low_chord), Some(deck_top)) =
                    (big(s.get("abutL")), big(s.get("abutR")), big(s.get("lowChord")), big(s.get("deckTop")))
                else {
                    continue;
                };
                if !(abut_r > abut_l) || !(deck_top >= low_chord) {
                    continue;
                }
                let piers_in = s.get("piers").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
                let piers: Vec<Pier> = piers_in
                    .iter()
                    .take(30)
                    .filter_map(|p| {
                        let p = as_obj(Some(p))?;
                        let o = big(p.get("o"))?;
                        let w = posn(p.get("w"), 1000.0)?;
                        Some(Pier { o, w })
                    })
                    .collect();
                out.push(Structure::Bridge(Bridge {
                    id,
                    rs,
                    name,
                    abut_l,
                    abut_r,
                    low_chord,
                    deck_top,
                    deck_width: posn(s.get("deckWidth"), 1e4).unwrap_or(if ft { 30.0 } else { 9.0 }),
                    piers,
                    cd: fin(s.get("cd")).filter(|x| *x > 0.0 && *x <= 1.0).unwrap_or(0.8),
                    cw: posn(s.get("cw"), 10.0).unwrap_or(cd_cw),
                    cc: fin(s.get("cc")).filter(|x| (0.0..=1.0).contains(x)).unwrap_or(0.3),
                    ce: fin(s.get("ce")).filter(|x| (0.0..=1.0).contains(x)).unwrap_or(0.5),
                    weir_length: posn(s.get("weirLength"), 1e5),
                }));
            }
            _ => {}
        }
    }
    out
}

/// `cleanRiver(o)` → model | null: every number checked, lists capped.
pub fn clean_river(o: Option<&Value>) -> Option<River> {
    let o = as_obj(o)?;
    let units = if o.get("units").and_then(Value::as_str) == Some("ft") { "ft" } else { "m" };
    let seen_seen = &mut HashSet::new();
    let secs_in = o.get("sections").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let mut sections: Vec<Section> = Vec::new();
    for (i, s) in secs_in.iter().take(MAX_SECTIONS).enumerate() {
        if let Some(mut sec) = clean_section(Some(s), i, units) {
            if seen_seen.contains(&sec.id) {
                sec.id = format!("{}-{}", sec.id, seen_seen.len());
            }
            seen_seen.insert(sec.id.clone());
            sections.push(sec);
        }
    }
    let profs_in = o.get("profiles").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let mut profiles: Vec<Profile> = Vec::new();
    for p in profs_in.iter().take(MAX_PROFILES) {
        let Some(p) = as_obj(Some(p)) else { continue };
        let Some(q) = fin(p.get("q")).filter(|q| *q > 0.0 && *q < 1e8) else { continue };
        let name = match p.get("name") {
            Some(Value::String(x)) if !x.is_empty() => slice16(x, 40),
            _ => format!("PF {}", profiles.len() + 1),
        };
        let ch_in = p.get("changes").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
        let changes: Vec<Change> = ch_in
            .iter()
            .take(MAX_CHANGES)
            .filter_map(|c| {
                let c = as_obj(Some(c))?;
                let rs = big(c.get("rs"))?;
                let q = fin(c.get("q")).filter(|q| *q > 0.0 && *q < 1e8)?;
                Some(Change { rs, q })
            })
            .collect();
        profiles.push(Profile { name, q, changes, down: clean_boundary(p.get("down")), up: clean_boundary(p.get("up")) });
    }
    let structures = clean_structures(o.get("structures"), units);
    let id = match o.get("id") {
        Some(Value::String(x)) if !x.is_empty() => slice16(x, 40),
        _ => "r1".to_string(),
    };
    let name = match o.get("name") {
        Some(Value::String(x)) => slice16(x, 80),
        _ => String::new(),
    };
    let regime = match o.get("regime").and_then(Value::as_str) {
        Some("super") => "super",
        Some("mixed") => "mixed",
        _ => "sub",
    };
    let joins_to = match o.get("joinsTo") {
        Some(Value::String(j)) if !j.is_empty() => {
            if o.get("id").and_then(Value::as_str) == Some(j.as_str()) {
                None
            } else {
                Some(slice16(j, 40))
            }
        }
        _ => None,
    };
    Some(River {
        format: "cc-river",
        v: 1,
        id,
        name,
        units,
        centreline: clean_line(o.get("centreline"), 5000),
        sections,
        profiles,
        regime,
        settings: clean_settings(o.get("settings"), units),
        joins_to,
        structures,
    })
}

/// `newRiver({ id, name, units, centreline })`.
pub fn new_river(id: Option<&str>, name: Option<&str>, units: Option<&str>, centreline: &[P2]) -> River {
    let units = if units == Some("ft") { "ft" } else { "m" };
    let d = river_defaults(units);
    let id = match id {
        Some(s) if !s.is_empty() => slice16(s, 40),
        _ => "r1".to_string(),
    };
    let name = match name {
        Some(s) => slice16(s, 80),
        None => String::new(),
    };
    let cl: Vec<P2> = centreline
        .iter()
        .take(5000)
        .filter(|p| big(Some(&Value::from(p.x))).is_some() && big(Some(&Value::from(p.y))).is_some())
        .map(|p| P2 { x: p.x, y: p.y })
        .collect();
    River {
        format: "cc-river",
        v: 1,
        id,
        name,
        units,
        centreline: cl,
        sections: Vec::new(),
        profiles: Vec::new(),
        regime: "sub",
        settings: Settings { spacing: d.spacing, left: d.left, right: d.right, bank: d.bank, n: d.n, n_over: d.n_over },
        joins_to: None,
        structures: Vec::new(),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// The plan: stations, sections, reach lengths

/// `riverStation(centreline, p)` → `{ rs, off }` | null.
pub fn river_station(centreline: &[P2], p: P2) -> Option<RiverStation> {
    let l = line_length(centreline);
    let at = locate_on(centreline, p)?;
    let d = at.get("d")?.as_f64()?;
    let off = at.get("off")?.as_f64()?;
    Some(RiverStation { rs: l - d, off })
}

/// The units an opts object names: `opts.units === 'ft' ? 'ft' : 'm'`.
fn opt_units(opts: Option<&Value>) -> &'static str {
    if opts.and_then(|o| o.get("units")).and_then(Value::as_str) == Some("ft") { "ft" } else { "m" }
}

/// An opts number: a key present in opts is read as JS `Number(v)`, else the default.
fn opt_f(opts: Option<&Value>, key: &str, default: f64) -> f64 {
    match opts.and_then(|o| o.get(key)) {
        Some(v) => number(Some(v)),
        None => default,
    }
}

/// `opts.id || 'xs'`.
fn opt_id(opts: Option<&Value>) -> String {
    match opts.and_then(|o| o.get("id")) {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        Some(v) if truthy(Some(v)) => to_js_string(v),
        _ => "xs".to_string(),
    }
}

/// `sectionFromLine(surface, centreline, line, opts)` → section | null: a cut line across the centreline turned to run
/// left to right looking downstream; o = 0 at the crossing; banks guessed ±bank around the lowest point; n from
/// opts.n / opts.nOver.
pub fn section_from_line(surface: &Surface, centreline: &[P2], cut: &[P2], opts: Option<&Value>) -> Option<Section> {
    if cut.len() < 2 {
        return None;
    }
    let units = opt_units(opts);
    let d = river_defaults(units);
    let bank = opt_f(opts, "bank", d.bank);
    let n_val = opt_f(opts, "n", d.n);
    let n_over = opt_f(opts, "nOver", d.n_over);
    let cc = opt_f(opts, "cc", d.cc);
    let ce = opt_f(opts, "ce", d.ce);
    let l = line_length(centreline);
    let mut ln: Vec<P2> = cut.iter().map(|p| P2 { x: p.x, y: p.y }).collect();
    let mut hit = crossing(&ln, centreline)?;
    // left to right looking downstream: the first point must be to the LEFT of the centreline
    let first = locate_on(centreline, ln[0]);
    if let Some(f) = &first {
        if f.get("off").and_then(Value::as_f64).is_some_and(|off| off > 0.0) {
            ln.reverse();
            hit = crossing(&ln, centreline)?;
        }
    }
    let da = hit.get("da")?.as_f64()?;
    let db = hit.get("db")?.as_f64()?;
    let sec = cut_section(surface, &ln, da);
    if sec.runs.is_empty() {
        return None;
    }
    let pts: Vec<OZ> = if sec.runs.len() > 1 {
        let mut best = &sec.runs[0];
        for r in &sec.runs[1..] {
            if r.len() > best.len() {
                best = r;
            }
        }
        best.iter().map(|p| OZ { o: p.o, z: p.z }).collect()
    } else {
        sec.runs.iter().flatten().map(|p| OZ { o: p.o, z: p.z }).collect()
    };
    let lo = pts.first()?.o;
    let hi = pts.last()?.o;
    let low = lowest(std::slice::from_ref(&pts))?;
    let low_o = low.get("o")?.as_f64()?;
    let banks = [max(lo, low_o - bank), min(hi, low_o + bank)];
    Some(Section {
        id: opt_id(opts),
        rs: round_fixed(l - db, 6),
        name: String::new(),
        line: ln,
        line_at0: Some(da),
        pts: pts.iter().map(|p| OZ { o: round_fixed(p.o, 6), z: p.z }).collect(),
        banks,
        n: vec![NZ { o: lo, n: n_over }, NZ { o: banks[0], n: n_val }, NZ { o: banks[1], n: n_over }],
        reach: Reach { lob: None, ch: None, rob: None },
        cc,
        ce,
        alpha: None,
        gaps: sec.runs.len() > 1,
        ineff: Vec::new(),
        levees: None,
        cleaned: false,
    })
}

/// The merged options of `sectionsAlong`: `{ ...RIVER_DEFAULTS(units), ...opts }` (plus opts' own units key when given).
fn merged_opts(d: &RiverDefaults, opts: Option<&Value>) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("spacing".into(), Value::from(d.spacing));
    m.insert("left".into(), Value::from(d.left));
    m.insert("right".into(), Value::from(d.right));
    m.insert("bank".into(), Value::from(d.bank));
    m.insert("n".into(), Value::from(d.n));
    m.insert("nOver".into(), Value::from(d.n_over));
    m.insert("cc".into(), Value::from(d.cc));
    m.insert("ce".into(), Value::from(d.ce));
    if let Some(Value::Object(o)) = opts {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    m
}

/// `sectionsAlong(surface, centreline, { spacing, left, right, bank, n, nOver })` → [section]: square cut lines every
/// spacing (and both ends).
pub fn sections_along(surface: &Surface, centreline: &[P2], opts: Option<&Value>) -> Vec<Section> {
    let units = opt_units(opts);
    let d = river_defaults(units);
    let merged = merged_opts(&d, opts);
    let mref = Value::Object(merged);
    let spacing = opt_f(Some(&mref), "spacing", d.spacing);
    let left = opt_f(Some(&mref), "left", d.left);
    let right = opt_f(Some(&mref), "right", d.right);
    let l = line_length(centreline);
    if !(l > 0.0) || !(spacing > 0.0) {
        return Vec::new();
    }
    let mut ds: Vec<f64> = Vec::new();
    let mut k = 0.0;
    while k * spacing < l - 1e-9 && ds.len() < MAX_SECTIONS - 1 {
        ds.push(k * spacing);
        k += 1.0;
    }
    ds.push(l);
    let mut out: Vec<Section> = Vec::new();
    for at in ds {
        let cut = square_across(centreline, at, left, right);
        let mut o = match &mref {
            Value::Object(m) => m.clone(),
            _ => Map::new(),
        };
        o.insert("id".into(), Value::from(format!("xs{}", out.len() + 1)));
        if let Some(mut s) = section_from_line(surface, centreline, &cut, Some(&Value::Object(o))) {
            s.rs = round_fixed(l - at, 6);
            out.push(s);
        }
    }
    out
}

/// `ordered(model)`: the sections sorted downstream first (rs ascending), keeping the model's order on ties.
pub fn ordered(model: &River) -> Vec<&Section> {
    let mut s: Vec<&Section> = model.sections.iter().collect();
    sort_by(&mut s, |a, b| a.rs - b.rs);
    s
}

/// `overbankMid(sec, side)` → `{ x, y }` | null.
fn overbank_mid(sec: &Section, side: &str) -> Option<P2> {
    if sec.line.len() < 2 {
        return None;
    }
    let at0 = sec.line_at0?;
    let lo = sec.pts.first()?.o;
    let hi = sec.pts.last()?.o;
    let o = if side == "lob" { (lo + sec.banks[0]) / 2.0 } else { (sec.banks[1] + hi) / 2.0 };
    let p = point_at(&sec.line, o + at0); // offset o lies at distance o + lineAt0 along the cut line
    Some(P2 { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()? })
}

/// `setReachLengths(model)`: lengths from the plan: channel = rs difference; overbanks = the plan distance between
/// the middles of the two sections' overbank parts of their cut lines (rs difference when there are no lines).
pub fn set_reach_lengths(model: &mut River) -> &mut River {
    let n = model.sections.len();
    let mut idx: Vec<usize> = (0..n).collect();
    {
        let secs = &model.sections;
        sort_by(&mut idx, |&a, &b| secs[a].rs - secs[b].rs);
    }
    let mut updates: Vec<(usize, Reach)> = Vec::with_capacity(n);
    for (i, &mi) in idx.iter().enumerate() {
        if i == 0 {
            updates.push((mi, Reach { lob: Some(0.0), ch: Some(0.0), rob: Some(0.0) }));
            continue;
        }
        let di = idx[i - 1];
        let me = &model.sections[mi];
        let dn = &model.sections[di];
        let ch = me.rs - dn.rs;
        let side = |k: &str| -> f64 {
            match (overbank_mid(me, k), overbank_mid(dn, k)) {
                (Some(a), Some(b)) => hypot(a.x - b.x, a.y - b.y),
                _ => ch,
            }
        };
        let lob = side("lob");
        let rob = side("rob");
        updates.push((mi, Reach { lob: Some(lob), ch: Some(ch), rob: Some(rob) }));
    }
    for (i, r) in updates {
        model.sections[i].reach = r;
    }
    model
}

// ---------------------------------------------------------------------------------------------------------------
// Reading a model

/// `flowAt(profile, rs)` → q: the nearest change at or upstream of rs holds.
pub fn flow_at(profile: &Profile, rs: f64) -> f64 {
    let mut q = profile.q;
    let mut best = f64::INFINITY;
    for c in &profile.changes {
        if c.rs >= rs - 1e-9 && c.rs < best {
            best = c.rs;
            q = c.q;
        }
    }
    q
}

/// `nZonesFor(section)`: the Manning n zones clipped to the section.
pub fn n_zones_for(sec: &Section) -> Vec<Zone> {
    let (Some(first), Some(last)) = (sec.pts.first(), sec.pts.last()) else { return Vec::new() };
    let lo = first.o;
    let hi = last.o;
    let mut z = sec.n.clone();
    sort_by(&mut z, |a, b| a.o - b.o);
    let mut out: Vec<Zone> = Vec::new();
    for i in 0..z.len() {
        let o0 = if i == 0 { lo } else { max(lo, z[i].o) };
        let o1 = if i + 1 < z.len() { min(hi, z[i + 1].o) } else { hi };
        if o1 > o0 {
            out.push(Zone { o0, o1, n: z[i].n });
        }
    }
    if out.is_empty() { vec![Zone { o0: lo, o1: hi, n: river_defaults("m").n }] } else { out }
}

/// `ineffectiveOf(section)`: the section's ineffective areas plus its levees' cut-off ground.
pub fn ineffective_of(sec: &Section) -> Vec<Ineff> {
    let (Some(first), Some(last)) = (sec.pts.first(), sec.pts.last()) else { return Vec::new() };
    let lo = first.o;
    let hi = last.o;
    let mut out: Vec<Ineff> = sec.ineff.clone();
    if let Some(lv) = &sec.levees {
        if let Some(l) = &lv.left {
            out.push(Ineff { o0: lo, o1: l.o, trigger: Some(l.z) });
        }
        if let Some(r) = &lv.right {
            out.push(Ineff { o0: r.o, o1: hi, trigger: Some(r.z) });
        }
    }
    out.retain(|r| r.o1 > r.o0);
    out
}

fn fkey(x: f64) -> u64 {
    if x == 0.0 {
        0
    } else if x.is_nan() {
        f64::NAN.to_bits()
    } else {
        x.to_bits()
    }
}

fn issue(code: &'static str) -> Issue {
    Issue { code, id: None, rs: None, profile: None }
}

fn sec_issue(code: &'static str, s: &Section) -> Issue {
    Issue { code, id: Some(s.id.clone()), rs: Some(s.rs), profile: None }
}

/// `check(model)` → problems before solving (an empty list = ready).
pub fn check(model: Option<&River>) -> Vec<Issue> {
    let mut out: Vec<Issue> = Vec::new();
    let Some(model) = model else { return vec![issue("nomodel")] };
    if model.sections.len() < 2 {
        out.push(issue("fewsections"));
    }
    if model.profiles.is_empty() {
        out.push(issue("noprofile"));
    }
    let mut seen: HashSet<u64> = HashSet::new();
    for s in &model.sections {
        if !seen.insert(fkey(s.rs)) {
            out.push(sec_issue("samers", s));
        }
        if !(s.banks[1] > s.banks[0]) {
            out.push(sec_issue("banks", s));
        }
        let zb = s.pts.iter().fold(f64::INFINITY, |a, p| min(a, p.z));
        let some_in = s.pts.iter().any(|p| p.o > s.banks[0] && p.o < s.banks[1]);
        let some_low = s.pts.iter().any(|p| p.o >= s.banks[0] && p.o <= s.banks[1] && p.z == zb);
        if !(some_in || some_low) {
            out.push(sec_issue("emptychannel", s));
        }
        if s.gaps {
            out.push(sec_issue("gaps", s));
        }
        if let Some(lv) = &s.levees {
            if lv.left.as_ref().is_some_and(|l| l.o > s.banks[0]) || lv.right.as_ref().is_some_and(|r| r.o < s.banks[1]) {
                out.push(sec_issue("levee", s));
            }
        }
        if s.ineff.iter().any(|r| r.o0 < s.banks[1] && r.o1 > s.banks[0]) {
            out.push(sec_issue("ineffchannel", s));
        }
    }
    let s = ordered(model);
    for i in 1..s.len() {
        let r = &s[i].reach;
        if !r.ch.is_some_and(|x| x > 0.0) || r.lob.is_none() || r.rob.is_none() {
            out.push(sec_issue("reach", s[i]));
        }
    }
    for p in &model.profiles {
        if model.regime != "super" && p.down.is_none() {
            out.push(Issue { code: "nodown", id: None, rs: None, profile: Some(p.name.clone()) });
        }
        if model.regime != "sub" && p.up.is_none() {
            out.push(Issue { code: "noup", id: None, rs: None, profile: Some(p.name.clone()) });
        }
    }
    out
}
