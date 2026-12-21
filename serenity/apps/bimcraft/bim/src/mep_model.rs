//! mep-model.js, the run definition half: a pipe or duct run's `CadCraft_MepRun` definition read from the open model
//! (`readRuns`) and written back (`writeDef`, `relabel`, `setRunIn`), the run section (`sectionOf`), carrier/duct-type
//! helpers, the in-line fit check, the instruments/ends/points cleaning (untrusted JSON from the file), the run
//! defaults and drain minimum, and the model's pipe-spec/family sync (`syncMepData`). The part geometry writer
//! (`mepLayout`, `regenMep`) and the run operations (`placeRun`, `changeRun`, `removeRuns`, valves) follow.
//!
//! Registries (`SpecRegistry`, `OemRegistry`) are passed in where the JS reads its in-force globals.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments,
    clippy::collapsible_if
)]

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use cc_io_ifc::model::Id;
use serde_json::{Map, Value as J};

use crate::api::R;
use crate::draw::writer::{W, key_err, round_d};
use crate::mep_equipment::{DUCT_SYSTEMS, PIPE_SYSTEMS};
use crate::mep_inline::inline_of;
use crate::mep_oem::{OemRegistry, inline_frame};
use crate::mep_pipes::{bend_radius, default_class, drain_slope, pipe_size, sizes_for, system_material};
use crate::pipe_specs::SpecRegistry;
use crate::wapi::P;

pub const RUN_PSET: &str = "CadCraft_MepRun";
pub const SPEC_PSET: &str = "CadCraft_MepPipeSpecs";
pub const OEM_KIND: &str = "oem";
pub const DUCT_SHAPES: [&str; 3] = ["round", "rect", "oval"];
pub const DUCT_TYPES: [&str; 4] = ["round", "rect", "oval", "flex"];
pub const INST_LOCS: [&str; 3] = ["field", "panel", "aux"];
const IN: f64 = 25.4;

/// A run fixing: `{ eq, port }` (equipment GlobalId and port name) or nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct RunEnd {
    pub eq: String,
    pub port: String,
}

/// One instrument a pipe run carries (the P&ID's balloons, stored in the model): mm along the run, tag, ISA letters, location.
#[derive(Debug, Clone, PartialEq)]
pub struct Instrument {
    pub s: f64,
    pub tag: String,
    pub kind: String,
    pub loc: String,
}

/// An in-line component on a run, mm along it: a built-in kind, a manufacturer's family, or a gas regulator's outlet pressure.
#[derive(Debug, Clone, PartialEq)]
pub struct RunValve {
    pub s: f64,
    pub kind: String,
    pub fam: Option<String>,
    pub kpa: Option<f64>,
}

/// `readRuns(w)`'s run: the definition from `CadCraft_MepRun`, the element's GlobalId, storey and aggregated parts.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub id: Id,
    pub guid: String,
    pub storey: Option<Id>,
    pub kind: String,
    pub system: String,
    pub points: Vec<[f64; 3]>,
    pub mat: String,
    pub cls: String,
    pub size: String,
    pub shape: String,
    pub flex: bool,
    pub w: f64,
    pub h: f64,
    pub slope: f64,
    pub flow: f64,
    pub role: String,
    pub junction: Option<String>,
    pub valves: Vec<RunValve>,
    pub ends: [Option<RunEnd>; 2],
    pub instruments: Vec<Instrument>,
    pub instruments_set: bool,
    pub insulation: f64,
    pub spool_max: f64,
    pub line: String,
    pub open_why: String,
    pub open_why_set: bool,
    pub field_welds: Vec<f64>,
    pub parts: Vec<Id>,
}

/// The section a run is drawn with (mm): `sectionOf(r)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub kind: &'static str,
    pub round: bool,
    pub shape: &'static str,
    pub flex: bool,
    pub od: Option<f64>,
    pub wall: Option<f64>,
    pub id: Option<f64>,
    pub nps: Option<f64>,
    pub w: f64,
    pub h: f64,
    pub r_bend: Option<f64>,
    pub label: String,
}

// ---- JS value helpers (String(v), Number(v), JSON) ----
fn js_str(v: &J) -> String {
    match v {
        J::Null => "null".into(),
        J::Bool(b) => b.to_string(),
        J::Number(n) => crate::js::num_str(n.as_f64().unwrap_or(0.0)),
        J::String(s) => s.clone(),
        J::Array(a) => a.iter().map(|x| if matches!(x, J::Null) { String::new() } else { js_str(x) }).collect::<Vec<_>>().join(","),
        J::Object(_) => "[object Object]".into(),
    }
}
fn js_num(v: &J) -> f64 {
    match v {
        J::Null => 0.0,
        J::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        J::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        J::String(s) => crate::js::str_num(s),
        J::Array(a) => match a.as_slice() {
            [] => 0.0,
            [x] => js_num(&J::String(js_str(x))),
            _ => f64::NAN,
        },
        J::Object(_) => f64::NAN,
    }
}
/// `v || 0` of a number (NaN / 0 → 0).
fn or0(v: f64) -> f64 {
    if v.is_finite() && v != 0.0 { v } else { 0.0 }
}
/// A number as the JS `JSON.stringify` prints it (integral values without `.0`, −0 → 0, non-finite → null).
fn jnum(x: f64) -> J {
    if !x.is_finite() {
        return J::Null;
    }
    let r = if x == 0.0 { 0.0 } else { x };
    if r.fract() == 0.0 && r.abs() < 9e15 { J::from(r as i64) } else { serde_json::Number::from_f64(r).map(J::Number).unwrap_or(J::Null) }
}
fn json_text(v: &J) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "null".into())
}
/// `parse(s, d)`: JSON text → value (None when broken or null).
fn parse_json(s: &str, fallback: J) -> J {
    match serde_json::from_str::<J>(s) {
        Ok(J::Null) | Err(_) => fallback,
        Ok(v) => v,
    }
}
/// `readJson(s, fallback)`: `JSON.parse(String(s || ''))` with the fallback when absent, broken or null.
fn read_json(v: Option<&P>, fallback: J) -> J {
    let Some(p) = v else { return fallback };
    if !p.truthy() {
        return fallback;
    }
    parse_json(&p.string(), fallback)
}

// ---- carriers, duct types, in-line fit ----
/// `carrierOf(r)`: `'tray'` | `'conduit'` for a run of a cable-carrier system, else None.
pub fn carrier_of(r: &Run) -> Option<&'static str> {
    if r.kind != "duct" {
        return None;
    }
    match r.system.as_str() {
        "tray" => Some("tray"),
        "conduit" => Some("conduit"),
        _ => None,
    }
}

/// `ductTypeOf(r)`: 'flex' for a flexible round duct, else the shape.
pub fn duct_type_of(r: &Run) -> String {
    if r.flex && r.shape == "round" {
        "flex".into()
    } else if r.shape.is_empty() {
        "rect".into()
    } else {
        r.shape.clone()
    }
}

/// `ductTypeFields(v)`: the stored `{ shape, flex }` a drawn duct type (round/rect/oval/flex) makes.
pub fn duct_type_fields(v: &str) -> (String, bool) {
    if v == "flex" { ("round".into(), true) } else { (v.to_string(), false) }
}

/// `inlineFits(r, v)`: whether a run of this kind can carry this component (built-in kind made for it, or a family whose
/// two ports are of it). `reg` is the in-force family registry (None: no family fits).
pub fn inline_fits(r: &Run, kind: &str, fam: Option<&str>, reg: Option<&OemRegistry>) -> bool {
    if carrier_of(r).is_some() {
        return false;
    }
    if kind == OEM_KIND {
        let Some(fid) = fam else { return false };
        let Some(f) = reg.and_then(|g| g.family_by_id(fid)) else { return false };
        return inline_frame(f).is_ok() && f.ports.first().is_some_and(|p| p.kind == r.kind);
    }
    inline_of(kind).is_some_and(|i| i.on == r.kind)
}

// ---- section ----
/// `sectionOf(r)`: the section a run is drawn with (mm), or None when that size is not made.
pub fn section_of(r: &Run, reg: Option<&SpecRegistry>) -> Option<Section> {
    if r.kind == "pipe" {
        let p = pipe_size(&r.mat, &r.cls, &r.size, reg)?;
        let od = p.od * IN;
        let bend = bend_radius(&p, reg) * IN;
        let label = if p.label.is_empty() { format!("{}\"", p.size) } else { p.label.clone() };
        return Some(Section {
            kind: "pipe",
            round: true,
            shape: "round",
            flex: false,
            od: Some(od),
            wall: Some(p.wall * IN),
            id: Some(p.id * IN),
            nps: Some(p.nps),
            w: od,
            h: od,
            r_bend: Some(bend),
            label,
        });
    }
    let w = r.w;
    let h = if r.shape == "round" { w } else { r.h };
    let min_dim = if carrier_of(r).is_some() { 10.0 } else { 50.0 };
    if !(w >= min_dim) || !(h >= min_dim) || !DUCT_SHAPES.contains(&r.shape.as_str()) {
        return None;
    }
    if r.shape == "oval" && !(w > h) {
        return None;
    }
    let flex = r.flex && r.shape == "round" && carrier_of(r).is_none();
    let round = r.shape == "round";
    let shape: &'static str = match r.shape.as_str() {
        "round" => "round",
        "rect" => "rect",
        "oval" => "oval",
        _ => return None,
    };
    let label = if round {
        format!("Ø{}{}", crate::js::num_str(crate::js::round(w)), if flex { " flex" } else { "" })
    } else {
        format!("{}×{}", crate::js::num_str(crate::js::round(w)), crate::js::num_str(crate::js::round(h)))
    };
    Some(Section {
        kind: "duct",
        round,
        shape,
        flex,
        od: if round { Some(w) } else { None },
        wall: None,
        id: None,
        nps: None,
        w,
        h,
        r_bend: None,
        label,
    })
}

// ---- cleaning untrusted JSON ----
/// `okEnds(e)`: `[start, end]` fixings, `{ eq, port }` (short text) or null each.
pub fn ok_ends(e: &J) -> [Option<RunEnd>; 2] {
    let J::Array(items) = e else { return [None, None] };
    if items.len() != 2 {
        return [None, None];
    }
    let one = |x: &J| -> Option<RunEnd> {
        let J::Object(o) = x else { return None };
        let eq = o.get("eq").and_then(J::as_str)?;
        let port = o.get("port").and_then(J::as_str)?;
        if crate::js::len16(eq) > 64 || crate::js::len16(port) > 60 {
            return None;
        }
        Some(RunEnd { eq: eq.to_string(), port: port.to_string() })
    };
    [one(&items[0]), one(&items[1])]
}

/// `okInstruments(list)`: the instruments a pipe run carries, untrusted JSON checked: tag ≤ 24 (no control characters),
/// ISA letters A–Z ≤ 8, s 0..1e8 (rounded to mm), location field/panel/aux, first of a tag wins, sorted by s.
pub fn ok_instruments(list: &J) -> Vec<Instrument> {
    let J::Array(items) = list else { return Vec::new() };
    let mut out: Vec<Instrument> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for x in items.iter().take(200) {
        let J::Object(o) = x else { continue };
        let tag_raw = match o.get("tag") {
            None | Some(J::Null) => String::new(),
            Some(v) => js_str(v),
        };
        let tag_clean: String = tag_raw.chars().filter(|c| !((*c as u32) <= 0x1f || *c as u32 == 0x7f)).collect();
        let tag = crate::js::slice16(crate::js::trim(&tag_clean), 24);
        let kind_up = match o.get("kind") {
            None | Some(J::Null) => String::new(),
            Some(v) => js_str(v),
        }
        .to_uppercase();
        let kind: String = kind_up.chars().filter(|c| c.is_ascii_uppercase()).take(8).collect();
        let s = o.get("s").map(js_num).unwrap_or(f64::NAN);
        if tag.is_empty() || kind.is_empty() || seen.contains(&tag) || !s.is_finite() || s < 0.0 || s > 1e8 {
            continue;
        }
        seen.insert(tag.clone());
        let loc = match o.get("loc").and_then(J::as_str) {
            Some(l) if INST_LOCS.contains(&l) => l.to_string(),
            _ => "field".into(),
        };
        out.push(Instrument { s: round_d(s, 3), tag, kind, loc });
    }
    out.sort_by(|a, b| a.s.partial_cmp(&b.s).unwrap_or(Ordering::Equal));
    out
}

/// `okPoints(p)`: 2..=500 points, each at least [x, y], the first three coordinates finite and under 1e8.
fn ok_points(p: &J) -> bool {
    let J::Array(qs) = p else { return false };
    if qs.len() < 2 || qs.len() > 500 {
        return false;
    }
    qs.iter().all(|q| {
        let J::Array(xs) = q else { return false };
        if xs.len() < 2 {
            return false;
        }
        xs.iter().take(3).all(|x| matches!(x, J::Number(n) if n.as_f64().is_some_and(|v| v.is_finite() && v.abs() < 1e8)))
    })
}

/// `okPoints` over a typed run's points (what the writer checks before storing a run).
fn ok_points_typed(points: &[[f64; 3]]) -> bool {
    points.len() >= 2 && points.len() <= 500 && points.iter().all(|q| q.iter().all(|x| x.is_finite() && x.abs() < 1e8))
}

fn end_json(e: &Option<RunEnd>) -> J {
    match e {
        None => J::Null,
        Some(e) => {
            let mut m = Map::new();
            m.insert("eq".into(), J::String(e.eq.clone()));
            m.insert("port".into(), J::String(e.port.clone()));
            J::Object(m)
        }
    }
}

fn instrument_json(i: &Instrument) -> J {
    let mut m = Map::new();
    m.insert("s".into(), jnum(i.s));
    m.insert("tag".into(), J::String(i.tag.clone()));
    m.insert("kind".into(), J::String(i.kind.clone()));
    m.insert("loc".into(), J::String(i.loc.clone()));
    J::Object(m)
}

/// `instText(r)`: a pipe's instruments as JSON text; a run that never had instruments gets none (None: no property);
/// one that had them keeps `[]` when they are all gone.
pub fn inst_text(r: &Run) -> Option<String> {
    let list: Vec<Instrument> = if r.kind == "pipe" {
        let raw = J::Array(r.instruments.iter().map(instrument_json).collect());
        ok_instruments(&raw)
    } else {
        Vec::new()
    };
    if !list.is_empty() {
        Some(json_text(&J::Array(list.iter().map(instrument_json).collect())))
    } else if r.instruments_set {
        Some("[]".into())
    } else {
        None
    }
}

// ---- readRuns ----
fn mm_of(w: &W, v: Option<&P>) -> f64 {
    or0(v.map(P::number).unwrap_or(f64::NAN)) * w.unit_mm
}
fn pstr(v: Option<&P>) -> Option<String> {
    v.filter(|p| p.truthy()).map(|p| p.string())
}

/// `aggKids(w, id)`: the children of the IfcRelAggregates whose RelatingObject is this element (first relation wins).
fn agg_kids_map(w: &mut W) -> R<HashMap<u64, Vec<Id>>> {
    let mut out: HashMap<u64, Vec<Id>> = HashMap::new();
    for rid in w.ids("IFCRELAGGREGATES") {
        if let Some(r) = w.line(rid)?
            && let Some(a) = r.a("RelatingObject").href()
        {
            out.entry(a as u64).or_insert_with(|| r.a("RelatedObjects").hrefs());
        }
    }
    Ok(out)
}

/// `readRuns(w)`: every IfcElementAssembly carrying a valid `CadCraft_MepRun` definition, untrusted JSON checked.
/// (The JS `syncMepData(w)` refresh of the in-force specs/families is [`sync_mep_data`], called by the caller with its
/// registries.)
pub fn read_runs(w: &mut W) -> R<Vec<Run>> {
    let mut out: Vec<Run> = Vec::new();
    let list = w.ids("IFCELEMENTASSEMBLY");
    let so = w.storey_of()?;
    let agg = agg_kids_map(w)?;
    for id in list {
        let Some(ps) = w.read_pset(id, RUN_PSET)? else { continue };
        let points_j = read_json(ps.get("PointsMm"), J::Null);
        if !ok_points(&points_j) {
            continue;
        }
        let J::Array(qs) = &points_j else { continue };
        let points: Vec<[f64; 3]> = qs
            .iter()
            .filter_map(|q| {
                let J::Array(xs) = q else { return None };
                let x = xs.first().and_then(J::as_f64)?;
                let y = xs.get(1).and_then(J::as_f64)?;
                let z = xs.get(2).and_then(J::as_f64).unwrap_or(0.0);
                Some([x, y, if z == 0.0 { 0.0 } else { z }])
            })
            .collect();
        let kind = if ps.get("Kind").and_then(P::as_str).is_some_and(|s| s == "duct") { "duct" } else { "pipe" };
        let system = match pstr(ps.get("System")) {
            Some(s) => s,
            None => if kind == "pipe" { "cw" } else { "supply" }.to_string(),
        };
        let shape = match ps.get("Shape").and_then(P::as_str) {
            Some(s) if DUCT_SHAPES.contains(&s.as_ref()) => s.to_string(),
            _ => "rect".into(),
        };
        let flex = ps.get("Flex").and_then(P::as_str).as_deref() == Some("1") && shape == "round";
        let ww = mm_of(w, ps.get("Width"));
        let hh = mm_of(w, ps.get("Height"));
        let slope = or0(ps.get("Slope").map(P::number).unwrap_or(f64::NAN));
        let flow = or0(ps.get("Flow").map(P::number).unwrap_or(f64::NAN));
        let role = if ps.get("DrainRole").and_then(P::as_str).as_deref() == Some("main") { "main" } else { "branch" };
        let junction = if ps.get("Junction").and_then(P::as_str).as_deref() == Some("wye") { Some("wye".to_string()) } else { None };
        // valves: a built-in kind, or a family (oem) whose fam is text; untrusted
        let mut valves: Vec<RunValve> = Vec::new();
        let valves_j = read_json(ps.get("Valves"), J::Array(Vec::new()));
        if let J::Array(vlist) = &valves_j {
            for v in vlist {
                let J::Object(o) = v else { continue };
                let Some(s) = o.get("s").and_then(J::as_f64).filter(|x| x.is_finite()) else { continue };
                let Some(vkind) = o.get("kind").and_then(J::as_str) else { continue };
                let keep = if vkind == OEM_KIND { matches!(o.get("fam"), Some(J::String(_))) } else { inline_of(vkind).is_some() };
                if !keep {
                    continue;
                }
                if vkind == OEM_KIND {
                    let fam = o.get("fam").and_then(J::as_str).unwrap_or("");
                    valves.push(RunValve { s, kind: vkind.to_string(), fam: Some(crate::js::slice16(fam, 40)), kpa: None });
                } else if vkind == "regulator" {
                    let kpa = o.get("kpa").map(js_num).filter(|k| *k > 0.0);
                    valves.push(RunValve { s, kind: vkind.to_string(), fam: None, kpa });
                } else {
                    valves.push(RunValve { s, kind: vkind.to_string(), fam: None, kpa: None });
                }
            }
        }
        let ends = ok_ends(&read_json(ps.get("Ends"), J::Null));
        let instruments_set = ps.contains_key("Instruments");
        let instruments = if kind == "pipe" { ok_instruments(&read_json(ps.get("Instruments"), J::Array(Vec::new()))) } else { Vec::new() };
        let insulation = mm_of(w, ps.get("Insulation")).max(0.0);
        let spool_max = or0(ps.get("SpoolMaxMm").map(P::number).unwrap_or(f64::NAN)).max(0.0);
        let line = pstr(ps.get("Line")).unwrap_or_default();
        let open_why = pstr(ps.get("OpenWhy")).unwrap_or_default();
        let open_why_set = ps.contains_key("OpenWhy");
        let field_welds: Vec<f64> = match read_json(ps.get("FieldWelds"), J::Array(Vec::new())) {
            J::Array(list) => list.iter().filter_map(|s| s.as_f64().filter(|x| x.is_finite() && *x >= 0.0 && *x < 1e8)).take(500).collect(),
            _ => Vec::new(),
        };
        let guid = w.line(id)?.map(|l| l.a("GlobalId").val().string()).unwrap_or_default();
        out.push(Run {
            id,
            guid,
            storey: so.get(&cc_io_ifc::model::id_key(id)).copied(),
            kind: kind.to_string(),
            system,
            points,
            mat: pstr(ps.get("Material")).unwrap_or_default(),
            cls: pstr(ps.get("Class")).unwrap_or_default(),
            size: pstr(ps.get("Size")).unwrap_or_default(),
            shape,
            flex,
            w: ww,
            h: hh,
            slope,
            flow,
            role: role.to_string(),
            junction,
            valves,
            ends,
            instruments,
            instruments_set,
            insulation,
            spool_max,
            line,
            open_why,
            open_why_set,
            field_welds,
            parts: agg.get(&(id as u64)).cloned().unwrap_or_default(),
        });
    }
    Ok(out)
}

// ---- writing ----
/// `writeDef(w, id, r)`: the run's definition into its `CadCraft_MepRun` (mm in the points; lengths in file units).
/// Refuses `mep.err.points` and `mep.err.size`.
pub fn write_def(w: &mut W, id: Id, r: &Run, reg: Option<&SpecRegistry>) -> R<()> {
    if !ok_points_typed(&r.points) {
        return Err(key_err("mep.err.points"));
    }
    if section_of(r, reg).is_none() {
        return Err(key_err("mep.err.size"));
    }
    let unit = w.unit_mm;
    let lm = |mm: f64| P::Num(round_d(or0(mm) / unit, 6));
    let points = J::Array(r.points.iter().map(|q| J::Array(q.iter().map(|x| jnum(round_d(*x, 3))).collect())).collect());
    let valves = J::Array(
        r.valves
            .iter()
            .map(|v| {
                let mut m = Map::new();
                m.insert("s".into(), jnum(round_d(v.s, 3)));
                m.insert("kind".into(), J::String(v.kind.clone()));
                if let Some(fam) = &v.fam
                    && !fam.is_empty()
                {
                    m.insert("fam".into(), J::String(fam.clone()));
                } else if v.kind == "regulator"
                    && let Some(kpa) = v.kpa
                    && kpa > 0.0
                {
                    m.insert("kpa".into(), jnum(round_d(kpa, 6)));
                }
                J::Object(m)
            })
            .collect(),
    );
    let ends = J::Array(vec![end_json(&r.ends[0]), end_json(&r.ends[1])]);
    let welds = J::Array(r.field_welds.iter().map(|s| jnum(round_d(*s, 3))).collect());
    let is_duct = r.kind == "duct";
    let shape = if is_duct { r.shape.clone() } else { String::new() };
    let width_mm = if is_duct { r.w } else { 0.0 };
    let height_mm = if is_duct { r.h } else { 0.0 };
    let ins_mm = or0(r.insulation).max(0.0);
    let spool = or0(r.spool_max).max(0.0);
    let line = crate::js::slice16(&r.line, 20);
    let instruments: P = match inst_text(r) {
        Some(t) => P::s(&t),
        None => P::Null,
    };
    let mut rows: Vec<(String, String, P)> = Vec::new();
    let mut push = |n: &str, ty: &str, v: P| rows.push((n.to_string(), ty.to_string(), v));
    push("Kind", "IFCLABEL", P::s(&r.kind));
    push("System", "IFCLABEL", P::s(&r.system));
    push("PointsMm", "IFCTEXT", P::s(&json_text(&points)));
    push("Material", "IFCLABEL", P::s(&r.mat));
    push("Class", "IFCLABEL", P::s(&r.cls));
    push("Size", "IFCLABEL", P::s(&r.size));
    push("Shape", "IFCLABEL", P::s(&shape));
    push("Width", "IFCLENGTHMEASURE", lm(width_mm));
    push("Height", "IFCLENGTHMEASURE", lm(height_mm));
    push("Slope", "IFCREAL", P::Num(round_d(or0(r.slope), 9)));
    push("Flow", "IFCREAL", P::Num(round_d(or0(r.flow), 6)));
    push("Valves", "IFCTEXT", P::s(&json_text(&valves)));
    push("Ends", "IFCTEXT", P::s(&json_text(&ends)));
    push("Insulation", "IFCLENGTHMEASURE", lm(ins_mm));
    push("SpoolMaxMm", "IFCREAL", P::Num(round_d(spool, 3)));
    push("FieldWelds", "IFCTEXT", P::s(&json_text(&welds)));
    push("Line", "IFCLABEL", P::s(&line));
    push("DrainRole", "IFCLABEL", P::s(if r.role == "main" { "main" } else { "branch" }));
    if !r.open_why.is_empty() || r.open_why_set {
        push("OpenWhy", "IFCLABEL", P::s(&r.open_why));
    }
    push("Instruments", "IFCTEXT", instruments);
    if r.junction.as_deref() == Some("wye") {
        push("Junction", "IFCLABEL", P::s("wye"));
    }
    if is_duct && r.flex && r.shape == "round" {
        push("Flex", "IFCLABEL", P::s("1"));
    }
    w.upsert_pset(id, RUN_PSET, &rows)?;
    Ok(())
}

/// `systemLabel(kind, key)`: the catalog text of a system key (falling back to the kind's usual system).
pub fn system_label(kind: &str, system: &str) -> String {
    let key = if kind == "pipe" {
        if PIPE_SYSTEMS.contains(&system) { system } else { "cw" }
    } else if DUCT_SYSTEMS.contains(&system) {
        system
    } else {
        "supply"
    };
    crate::draw::tr::t0(&format!("mep.sys.{key}"))
}

/// `relabel(w, id, r)`: a run's name follows its size and system.
pub fn relabel(w: &mut W, id: Id, r: &Run, reg: Option<&SpecRegistry>) -> R<()> {
    let label = section_of(r, reg).map(|s| s.label).unwrap_or_default();
    let base = crate::draw::tr::t0(if r.kind == "duct" { "mep.run.duct" } else { "mep.run.pipe" });
    let name = format!("{} {} {}", base, label, system_label(&r.kind, &r.system));
    let mut line = w.touch(id)?;
    line.set("Name", w.l(&name));
    w.write(&mut line)
}

/// `setRunIn(w, r)`: a run's definition changed inside a running writer: write the definition and relabel it; the
/// caller runs `regenMep` for its level.
pub fn set_run_in(w: &mut W, r: &Run, reg: Option<&SpecRegistry>) -> R<Id> {
    write_def(w, r.id, r, reg)?;
    relabel(w, r.id, r, reg)?;
    Ok(r.id)
}

// ---- run defaults and drain minimum ----
fn system_mat(system: &str) -> &'static str {
    match system {
        "cw" | "hw" | "hwr" => "copper",
        "san" | "vent" | "storm" | "cond" => "pvc",
        "chw" | "hhw" | "gas" | "fire" | "cdw" => "steel",
        "refl" | "refg" => "acr",
        _ => "copper",
    }
}
pub fn system_drain(system: &str) -> bool {
    matches!(system, "san" | "storm" | "cond")
}

/// `runDefaults(kind, system, size, std)`: a new run's usual choices as the JS object; `reg` is the in-force spec
/// registry (a service given a pipe spec starts its runs in it).
pub fn run_defaults(kind: &str, system: &str, size: &str, std: &str, reg: Option<&SpecRegistry>) -> J {
    if kind == "duct" {
        let key = if DUCT_SYSTEMS.contains(&system) { system } else { "supply" };
        let mut m = Map::new();
        m.insert("kind".into(), J::String(kind.to_string()));
        m.insert("system".into(), J::String(key.to_string()));
        m.insert("shape".into(), J::String("rect".into()));
        m.insert("w".into(), jnum(300.0));
        m.insert("h".into(), jnum(200.0));
        m.insert("slope".into(), jnum(0.0));
        return J::Object(m);
    }
    let key = if PIPE_SYSTEMS.contains(&system) { system } else { "cw" };
    if let Some(sp) = reg.and_then(|r| r.system_spec(key)) {
        let names: Vec<&str> = sp.sizes.iter().map(|z| z.name.as_str()).collect();
        let pick = if names.contains(&size) {
            size.to_string()
        } else {
            let first20 = sp.sizes.iter().find(|z| z.od >= 20.0).or_else(|| sp.sizes.first());
            first20.map(|z| z.name.clone()).unwrap_or_default()
        };
        let mut m = Map::new();
        m.insert("kind".into(), J::String(kind.to_string()));
        m.insert("system".into(), J::String(key.to_string()));
        m.insert("mat".into(), J::String(SpecRegistry::spec_material(&sp.id)));
        m.insert("cls".into(), J::String(String::new()));
        m.insert("size".into(), J::String(pick));
        m.insert("slope".into(), jnum(0.0));
        return J::Object(m);
    }
    let table_std = if std == "br" { "br" } else { "us" };
    let mat = system_material(table_std, key).unwrap_or_else(|| system_mat(key));
    let cls = default_class(mat).unwrap_or("");
    let usual = if mat == "pvc-esg" {
        "100"
    } else if mat == "pvc-sold" {
        "25"
    } else if system_drain(key) {
        "3"
    } else {
        "3/4"
    };
    let sizes = sizes_for(mat, cls, reg);
    let sz = if sizes.iter().any(|s| s == size) {
        size.to_string()
    } else if sizes.iter().any(|s| s == usual) {
        usual.to_string()
    } else {
        sizes.first().cloned().unwrap_or_default()
    };
    let p = pipe_size(mat, cls, &sz, reg);
    let slope = if system_drain(key) {
        match p.as_ref().and_then(drain_slope) {
            Some(v) => jnum(v),
            None => J::Null,
        }
    } else {
        jnum(0.0)
    };
    let mut m = Map::new();
    m.insert("kind".into(), J::String(kind.to_string()));
    m.insert("system".into(), J::String(key.to_string()));
    m.insert("mat".into(), J::String(mat.to_string()));
    m.insert("cls".into(), J::String(cls.to_string()));
    m.insert("size".into(), J::String(sz));
    m.insert("slope".into(), slope);
    J::Object(m)
}

/// `drainMinimum(r)`: the smallest drain slope the run's code allows it (None when it is not a drain).
pub fn drain_minimum(r: &Run, reg: Option<&SpecRegistry>) -> Option<f64> {
    if r.kind != "pipe" || !system_drain(&r.system) {
        return None;
    }
    drain_slope(&pipe_size(&r.mat, &r.cls, &r.size, reg)?)
}

// ---- the model's specs and families in force ----
fn json_string_of(v: Option<&P>) -> String {
    match v {
        None => String::new(),
        Some(p) => {
            if !p.truthy() {
                String::new()
            } else {
                p.string()
            }
        }
    }
}

/// `syncMepData(w)`: the model's pipe specs (`CadCraft_MepPipeSpecs.Specs` / `BySystem` on the project) and
/// manufacturers' families (`CadCraft_MepFamilyIndex` / `CadCraft_MepFamilies`) made the ones in force in `specs` and
/// `oems`. The JS remembers what it last read; this always re-reads (same registry state).
pub fn sync_mep_data(w: &mut W, specs: &mut SpecRegistry, oems: &mut OemRegistry) -> R<()> {
    let pid = w.ids("IFCPROJECT").first().copied();
    let ps = match pid {
        Some(id) => w.read_pset(id, SPEC_PSET).ok().flatten(),
        None => None,
    };
    let specs_txt = json_string_of(ps.as_ref().and_then(|m| m.get("Specs")));
    let list = parse_json(&specs_txt, J::Array(Vec::new()));
    let raw: Vec<J> = match list {
        J::Array(a) => a,
        _ => Vec::new(),
    };
    specs.set_model_specs(&raw);
    let by_txt = json_string_of(ps.as_ref().and_then(|m| m.get("BySystem")));
    let by = parse_json(&by_txt, J::Object(Map::new()));
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    if let J::Object(o) = by {
        for (k, v) in o {
            if let Some(s) = v.as_str() {
                map.insert(k, s.to_string());
            }
        }
    }
    specs.set_system_specs(&map);
    crate::mep_oem::sync_families(w, oems)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::editor::Editor;
    use serde_json::json;
    use std::sync::Arc;

    const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc");

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    fn open() -> Editor {
        let text = std::fs::read_to_string(SAMPLE).unwrap();
        Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap()
    }

    fn base_run(id: Id, guid: &str, storey: Option<Id>) -> Run {
        Run {
            id,
            guid: guid.to_string(),
            storey,
            kind: "pipe".into(),
            system: "cw".into(),
            points: vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 2000.0, 0.0]],
            mat: "copper".into(),
            cls: "L".into(),
            size: "3/4".into(),
            shape: "round".into(),
            flex: false,
            w: 0.0,
            h: 0.0,
            slope: 0.02,
            flow: 12.5,
            role: "main".into(),
            junction: None,
            valves: vec![
                RunValve { s: 500.0, kind: "gate".into(), fam: None, kpa: None },
                RunValve { s: 800.0, kind: "regulator".into(), fam: None, kpa: Some(1.75) },
            ],
            ends: [Some(RunEnd { eq: "EQ-GUID-1".into(), port: "in".into() }), None],
            instruments: vec![
                Instrument { s: 250.5, tag: "PI-1".into(), kind: "PRESSURE".into(), loc: "field".into() },
                Instrument { s: 100.0, tag: "TI-2".into(), kind: "TEMP".into(), loc: "panel".into() },
            ],
            instruments_set: true,
            insulation: 25.0,
            spool_max: 6000.0,
            line: "L-01".into(),
            open_why: String::new(),
            open_why_set: false,
            field_welds: vec![1500.0, 3000.5],
            parts: Vec::new(),
        }
    }

    fn pv(m: &HashMap<String, P>, k: &str) -> String {
        m.get(k).map(P::string).unwrap_or_default()
    }

    #[test]
    fn run_write_read_and_relabel_as_the_js() {
        // A rich pipe run: writeDef rows, relabel and readRuns, from the Node oracle over app/mep-model.js.
        let mut ed = open();
        let asm = ed.api.ids("IFCELEMENTASSEMBLY", false)[0];
        let mut wr = W::new(&mut ed.api).unwrap();
        wr.begin();
        let storey = wr.storey_of().unwrap().get(&cc_io_ifc::model::id_key(asm)).copied();
        let guid = wr.line(asm).unwrap().unwrap().a("GlobalId").val().string();
        let run = base_run(asm, &guid, storey);
        assert_eq!(set_run_in(&mut wr, &run, None).unwrap(), asm);
        let ps = wr.read_pset(asm, RUN_PSET).unwrap().unwrap();
        assert_eq!(pv(&ps, "Kind"), "pipe");
        assert_eq!(pv(&ps, "System"), "cw");
        assert_eq!(pv(&ps, "PointsMm"), "[[0,0,0],[1000,0,0],[1000,2000,0]]");
        assert_eq!(pv(&ps, "Material"), "copper");
        assert_eq!(pv(&ps, "Class"), "L");
        assert_eq!(pv(&ps, "Size"), "3/4");
        assert_eq!(pv(&ps, "Shape"), "");
        assert_eq!(ps.get("Width").map(P::number), Some(0.0));
        assert_eq!(ps.get("Height").map(P::number), Some(0.0));
        close(ps.get("Slope").unwrap().number(), 0.02);
        close(ps.get("Flow").unwrap().number(), 12.5);
        assert_eq!(pv(&ps, "Valves"), "[{\"s\":500,\"kind\":\"gate\"},{\"s\":800,\"kind\":\"regulator\",\"kpa\":1.75}]");
        assert_eq!(pv(&ps, "Ends"), "[{\"eq\":\"EQ-GUID-1\",\"port\":\"in\"},null]");
        assert_eq!(ps.get("Insulation").map(P::number), Some(25.0));
        assert_eq!(pv(&ps, "SpoolMaxMm"), "6000");
        assert_eq!(pv(&ps, "FieldWelds"), "[1500,3000.5]");
        assert_eq!(pv(&ps, "Line"), "L-01");
        assert_eq!(pv(&ps, "DrainRole"), "main");
        assert_eq!(
            pv(&ps, "Instruments"),
            "[{\"s\":100,\"tag\":\"TI-2\",\"kind\":\"TEMP\",\"loc\":\"panel\"},{\"s\":250.5,\"tag\":\"PI-1\",\"kind\":\"PRESSURE\",\"loc\":\"field\"}]"
        );
        assert!(!ps.contains_key("OpenWhy") && !ps.contains_key("Junction") && !ps.contains_key("Flex"));
        // relabel: the assembly's Name follows the size and the system
        assert_eq!(wr.line(asm).unwrap().unwrap().a("Name").val().string(), "Pipe run 3/4\" Domestic cold water");
        // readRuns reads back the same definition
        let rs = read_runs(&mut wr).unwrap();
        assert_eq!(rs.len(), 1);
        let got = &rs[0];
        assert_eq!(got.id, asm);
        assert_eq!(got.guid, guid);
        assert_eq!(got.storey, storey);
        assert_eq!(
            (got.kind.as_str(), got.system.as_str(), got.mat.as_str(), got.cls.as_str(), got.size.as_str()),
            ("pipe", "cw", "copper", "L", "3/4")
        );
        assert_eq!(got.points, vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 2000.0, 0.0]]);
        assert_eq!((got.shape.as_str(), got.flex, got.w, got.h), ("rect", false, 0.0, 0.0));
        close(got.slope, 0.02);
        close(got.flow, 12.5);
        assert_eq!((got.role.as_str(), got.junction.clone()), ("main", None));
        assert_eq!(got.valves, run.valves);
        assert_eq!(got.ends, run.ends);
        assert_eq!(
            got.instruments,
            vec![
                Instrument { s: 100.0, tag: "TI-2".into(), kind: "TEMP".into(), loc: "panel".into() },
                Instrument { s: 250.5, tag: "PI-1".into(), kind: "PRESSURE".into(), loc: "field".into() },
            ]
        );
        assert!(got.instruments_set);
        assert_eq!((got.insulation, got.spool_max, got.line.as_str()), (25.0, 6000.0, "L-01"));
        assert_eq!((got.open_why.as_str(), got.open_why_set), ("", false));
        assert_eq!(got.field_welds, vec![1500.0, 3000.5]);
        // the sample's assembly #3583 aggregates two slab parts (#4455, #4489)
        assert_eq!(got.parts, vec![4455.0, 4489.0]);
        // the oracle's exact JSON shape of the run
        assert_eq!(got.valves[1], RunValve { s: 800.0, kind: "regulator".into(), fam: None, kpa: Some(1.75) });

        // refusals: points first, then size; a 20x20 supply duct is not made (50 mm minimum)
        let mut ed = open();
        let asm = ed.api.ids("IFCELEMENTASSEMBLY", false)[0];
        let mut wr = W::new(&mut ed.api).unwrap();
        wr.begin();
        let mut bad = base_run(asm, "", None);
        bad.points = vec![[0.0, 0.0, 0.0]];
        assert_eq!(write_def(&mut wr, asm, &bad, None).unwrap_err().0, "mep.err.points");
        let mut bad = base_run(asm, "", None);
        bad.size = "nope".into();
        assert_eq!(write_def(&mut wr, asm, &bad, None).unwrap_err().0, "mep.err.size");
        let mut bad = base_run(asm, "", None);
        bad.kind = "duct".into();
        bad.shape = "rect".into();
        bad.mat = String::new();
        bad.cls = String::new();
        bad.size = String::new();
        bad.w = 20.0;
        bad.h = 20.0;
        assert_eq!(write_def(&mut wr, asm, &bad, None).unwrap_err().0, "mep.err.size");

        // a duct run: shape/width/height, oem and built-in valves kept, open why, empty instruments set, junction, flex
        let duct_rows = |run: &mut Run| -> (HashMap<String, P>, String) {
            let mut ed = open();
            let asm = ed.api.ids("IFCELEMENTASSEMBLY", false)[0];
            let mut wr = W::new(&mut ed.api).unwrap();
            wr.begin();
            run.id = asm;
            run.guid = wr.line(asm).unwrap().unwrap().a("GlobalId").val().string();
            set_run_in(&mut wr, run, None).unwrap();
            let ps = wr.read_pset(asm, RUN_PSET).unwrap().unwrap();
            let name = wr.line(asm).unwrap().unwrap().a("Name").val().string();
            (ps, name)
        };
        let mut drun = base_run(0.0, "", None);
        drun.kind = "duct".into();
        drun.system = "supply".into();
        drun.points = vec![[0.0, 0.0, 100.0], [2000.12345, 0.0, 100.0]];
        drun.mat = String::new();
        drun.cls = String::new();
        drun.size = String::new();
        drun.shape = "rect".into();
        drun.w = 400.0;
        drun.h = 200.0;
        drun.slope = 0.0;
        drun.flow = 0.0;
        drun.role = "branch".into();
        drun.junction = Some("wye".into());
        drun.valves = vec![
            RunValve { s: 300.0, kind: "damper".into(), fam: None, kpa: None },
            RunValve { s: 400.0, kind: "oem".into(), fam: Some("fam-1".into()), kpa: None },
            RunValve { s: 500.0, kind: "gate".into(), fam: None, kpa: None },
        ];
        drun.ends = [None, Some(RunEnd { eq: "EQ-2".into(), port: "out".into() })];
        drun.instruments = vec![Instrument { s: 100.0, tag: "x".into(), kind: "y".into(), loc: "field".into() }];
        drun.instruments_set = true;
        drun.insulation = 0.0;
        drun.spool_max = 0.0;
        drun.line = String::new();
        drun.open_why = "blocked by beam".into();
        drun.open_why_set = false;
        drun.field_welds = Vec::new();
        let (ps, name) = duct_rows(&mut drun);
        assert_eq!(pv(&ps, "Kind"), "duct");
        assert_eq!(pv(&ps, "PointsMm"), "[[0,0,100],[2000.123,0,100]]");
        assert_eq!(pv(&ps, "Shape"), "rect");
        assert_eq!(ps.get("Width").map(P::number), Some(400.0));
        assert_eq!(ps.get("Height").map(P::number), Some(200.0));
        assert_eq!(
            pv(&ps, "Valves"),
            "[{\"s\":300,\"kind\":\"damper\"},{\"s\":400,\"kind\":\"oem\",\"fam\":\"fam-1\"},{\"s\":500,\"kind\":\"gate\"}]"
        );
        assert_eq!(pv(&ps, "Ends"), "[null,{\"eq\":\"EQ-2\",\"port\":\"out\"}]");
        assert_eq!(pv(&ps, "Line"), "");
        assert_eq!(pv(&ps, "DrainRole"), "branch");
        assert_eq!(pv(&ps, "OpenWhy"), "blocked by beam");
        assert_eq!(pv(&ps, "Instruments"), "[]");
        assert_eq!(pv(&ps, "Junction"), "wye");
        assert!(!ps.contains_key("Flex"));
        assert_eq!(name, "Duct run 400×200 Supply air");
        // no instruments set, no open why: both rows skipped (null)
        let mut d2 = drun.clone();
        d2.instruments = Vec::new();
        d2.instruments_set = false;
        d2.open_why = String::new();
        d2.open_why_set = false;
        d2.junction = None;
        d2.valves = Vec::new();
        d2.ends = [None, None];
        let (ps2, _) = duct_rows(&mut d2);
        assert!(!ps2.contains_key("Instruments") && !ps2.contains_key("OpenWhy") && !ps2.contains_key("Junction"));
        assert_eq!(pv(&ps2, "Valves"), "[]");
        assert_eq!(pv(&ps2, "Ends"), "[null,null]");
        // a flexible round duct: Shape round, Flex 1, label says flex
        let mut d3 = drun.clone();
        d3.shape = "round".into();
        d3.flex = true;
        d3.w = 250.0;
        d3.h = 250.0;
        d3.junction = None;
        let (ps3, name3) = duct_rows(&mut d3);
        assert_eq!(pv(&ps3, "Shape"), "round");
        assert_eq!(ps3.get("Width").map(P::number), Some(250.0));
        assert_eq!(ps3.get("Height").map(P::number), Some(250.0));
        assert_eq!(pv(&ps3, "Flex"), "1");
        assert_eq!(name3, "Duct run Ø250 flex Supply air");
        // the instrument rows come back through readRuns
        let mut ed = open();
        let asm = ed.api.ids("IFCELEMENTASSEMBLY", false)[0];
        let mut wr = W::new(&mut ed.api).unwrap();
        wr.begin();
        let mut flex = d3.clone();
        flex.id = asm;
        flex.guid = wr.line(asm).unwrap().unwrap().a("GlobalId").val().string();
        set_run_in(&mut wr, &flex, None).unwrap();
        let rs = read_runs(&mut wr).unwrap();
        assert_eq!(rs.len(), 1);
        assert_eq!((rs[0].kind.as_str(), rs[0].shape.as_str(), rs[0].flex, rs[0].w, rs[0].h), ("duct", "round", true, 250.0, 250.0));
        assert!(rs[0].instruments.is_empty() && rs[0].instruments_set);
        assert_eq!(rs[0].open_why, "blocked by beam");
        assert!(rs[0].open_why_set);
        assert_eq!(rs[0].valves.len(), 2); // the gate valve is not a duct component: dropped on read
        assert_eq!(rs[0].valves[0], RunValve { s: 400.0, kind: "oem".into(), fam: Some("fam-1".into()), kpa: None });
    }

    #[test]
    fn run_read_cleans_untrusted_psets_as_the_js() {
        // The oracle's dirty pset (bad kinds, shapes, numbers, valves, ends, welds) read by readRuns.
        let mut ed = open();
        let asm = ed.api.ids("IFCELEMENTASSEMBLY", false)[0];
        let mut wr = W::new(&mut ed.api).unwrap();
        wr.begin();
        let rows: Vec<(String, String, P)> = vec![
            ("Kind".into(), "IFCLABEL".into(), P::s("weird")),
            ("System".into(), "IFCLABEL".into(), P::s("zz")),
            ("PointsMm".into(), "IFCTEXT".into(), P::s("[[1,2,3],[4,5]]")),
            ("Shape".into(), "IFCLABEL".into(), P::s("evil")),
            ("Width".into(), "IFCLENGTHMEASURE".into(), P::Num(300.0)),
            ("Height".into(), "IFCLENGTHMEASURE".into(), P::s("bad")),
            ("Slope".into(), "IFCREAL".into(), P::s("")),
            ("Flow".into(), "IFCREAL".into(), P::s("oops")),
            (
                "Valves".into(),
                "IFCTEXT".into(),
                P::s(
                    "[{\"s\":10,\"kind\":\"gate\"},{\"s\":\"x\",\"kind\":\"gate\"},{\"s\":20,\"kind\":\"oem\",\"fam\":\"f\"},{\"s\":30,\"kind\":\"nope\"},{\"s\":40,\"kind\":\"regulator\",\"kpa\":0}]",
                ),
            ),
            ("Ends".into(), "IFCTEXT".into(), P::s("[{\"eq\":\"e\",\"port\":\"p\"},{\"eq\":5,\"port\":\"p\"}]")),
            ("Insulation".into(), "IFCLENGTHMEASURE".into(), P::Num(-5.0)),
            ("SpoolMaxMm".into(), "IFCREAL".into(), P::s("12.5")),
            ("Line".into(), "IFCLABEL".into(), P::s("L1")),
            ("FieldWelds".into(), "IFCTEXT".into(), P::s("[1,-2,\"x\",1000000000,3]")),
            ("DrainRole".into(), "IFCLABEL".into(), P::s("main")),
        ];
        wr.upsert_pset(asm, RUN_PSET, &rows).unwrap();
        let rs = read_runs(&mut wr).unwrap();
        assert_eq!(rs.len(), 1);
        let r = &rs[0];
        assert_eq!((r.kind.as_str(), r.system.as_str(), r.shape.as_str()), ("pipe", "zz", "rect"));
        assert_eq!(r.points, vec![[1.0, 2.0, 3.0], [4.0, 5.0, 0.0]]);
        assert_eq!((r.w, r.h, r.slope, r.flow), (300.0, 0.0, 0.0, 0.0));
        assert_eq!(r.role, "main");
        assert_eq!(
            r.valves,
            vec![
                RunValve { s: 10.0, kind: "gate".into(), fam: None, kpa: None },
                RunValve { s: 20.0, kind: "oem".into(), fam: Some("f".into()), kpa: None },
                RunValve { s: 40.0, kind: "regulator".into(), fam: None, kpa: None },
            ]
        );
        assert_eq!(r.ends, [Some(RunEnd { eq: "e".into(), port: "p".into() }), None]);
        assert!(!r.instruments_set && r.instruments.is_empty());
        assert_eq!((r.insulation, r.spool_max, r.line.as_str()), (0.0, 12.5, "L1"));
        assert_eq!(r.field_welds, vec![1.0, 3.0]);
        assert_eq!(r.parts, vec![4455.0, 4489.0]);

        // bad JSON or no set at all: skipped
        let mut ed = open();
        let asm = ed.api.ids("IFCELEMENTASSEMBLY", false)[0];
        let mut wr = W::new(&mut ed.api).unwrap();
        wr.begin();
        wr.upsert_pset(asm, RUN_PSET, &[("PointsMm".into(), "IFCTEXT".into(), P::s("not json"))]).unwrap();
        assert!(read_runs(&mut wr).unwrap().is_empty());

        // okInstruments: untrusted instrument list (dedupe, control chars, kind letters, coerced s, locs, sorted)
        let inst = json!([
            {"s": 100, "tag": " PI-1 ", "kind": "pressure", "loc": "panel"},
            {"s": 50, "tag": "PI-1", "kind": "PRESS", "loc": "field"},
            {"s": 25.12345, "tag": "TI\u{0001}-2", "kind": "te*m p", "loc": "bogus"},
            {"s": "300", "tag": "LT", "kind": "level", "loc": "aux"},
            {"s": "x", "tag": "BAD", "kind": "level"},
            {"s": 10, "tag": "", "kind": "level"},
            {"s": 10, "tag": "NO", "kind": "!!!"},
            {"s": 1e9, "tag": "FAR", "kind": "level"},
            {"s": 5.5, "tag": 123, "kind": "temperature"},
            J::Null,
        ]);
        let got = ok_instruments(&inst);
        assert_eq!(
            got,
            vec![
                Instrument { s: 5.5, tag: "123".into(), kind: "TEMPERAT".into(), loc: "field".into() },
                Instrument { s: 25.123, tag: "TI-2".into(), kind: "TEMP".into(), loc: "field".into() },
                Instrument { s: 100.0, tag: "PI-1".into(), kind: "PRESSURE".into(), loc: "panel".into() },
                Instrument { s: 300.0, tag: "LT".into(), kind: "LEVEL".into(), loc: "aux".into() },
            ]
        );
        assert!(ok_instruments(&json!("x")).is_empty());
    }

    #[test]
    fn run_section_inline_fits_defaults_and_sync() {
        let mk = |kind: &str, system: &str, mat: &str, cls: &str, size: &str, shape: &str, w: f64, h: f64, flex: bool| Run {
            id: 0.0,
            guid: String::new(),
            storey: None,
            kind: kind.into(),
            system: system.into(),
            points: Vec::new(),
            mat: mat.into(),
            cls: cls.into(),
            size: size.into(),
            shape: shape.into(),
            flex,
            w,
            h,
            slope: 0.0,
            flow: 0.0,
            role: "branch".into(),
            junction: None,
            valves: Vec::new(),
            ends: [None, None],
            instruments: Vec::new(),
            instruments_set: false,
            insulation: 0.0,
            spool_max: 0.0,
            line: String::new(),
            open_why: String::new(),
            open_why_set: false,
            field_welds: Vec::new(),
            parts: Vec::new(),
        };
        // sectionOf: pipes (copper L 3/4, steel 40 2", unknown size), ducts (rect, round, flex, carrier, oval, evil shape)
        let s = section_of(&mk("pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, false), None).unwrap();
        assert_eq!((s.kind, s.round, s.shape, s.label.as_str()), ("pipe", true, "round", "3/4\""));
        close(s.od.unwrap(), 22.224999999999998);
        close(s.wall.unwrap(), 1.1429999999999998);
        close(s.id.unwrap(), 19.939);
        close(s.nps.unwrap(), 0.75);
        close(s.r_bend.unwrap(), 22.224999999999998);
        let s = section_of(&mk("pipe", "chw", "steel", "40", "2", "round", 0.0, 0.0, false), None).unwrap();
        close(s.od.unwrap(), 60.324999999999996);
        close(s.r_bend.unwrap(), 76.19999999999999);
        assert_eq!(s.label, "2\"");
        assert!(section_of(&mk("pipe", "cw", "copper", "L", "nope", "round", 0.0, 0.0, false), None).is_none());
        let s = section_of(&mk("duct", "supply", "", "", "", "rect", 400.0, 200.0, false), None).unwrap();
        assert_eq!(
            (s.kind, s.round, s.shape, s.flex, s.od, s.w, s.h, s.label.as_str()),
            ("duct", false, "rect", false, None, 400.0, 200.0, "400×200")
        );
        let s = section_of(&mk("duct", "supply", "", "", "", "round", 300.0, 300.0, false), None).unwrap();
        assert_eq!((s.round, s.od, s.h, s.label.as_str()), (true, Some(300.0), 300.0, "Ø300"));
        let s = section_of(&mk("duct", "supply", "", "", "", "round", 250.0, 250.0, true), None).unwrap();
        assert_eq!((s.flex, s.label.as_str()), (true, "Ø250 flex"));
        let s = section_of(&mk("duct", "tray", "", "", "", "round", 250.0, 250.0, true), None).unwrap();
        assert_eq!((s.flex, s.label.as_str()), (false, "Ø250"));
        assert!(section_of(&mk("duct", "supply", "", "", "", "rect", 20.0, 20.0, false), None).is_none());
        let s = section_of(&mk("duct", "tray", "", "", "", "rect", 20.0, 20.0, false), None).unwrap();
        assert_eq!(s.label, "20×20");
        assert!(section_of(&mk("duct", "supply", "", "", "", "oval", 300.0, 300.0, false), None).is_none());
        let s = section_of(&mk("duct", "supply", "", "", "", "oval", 400.0, 300.0, false), None).unwrap();
        assert_eq!((s.shape, s.label.as_str()), ("oval", "400×300"));
        assert!(section_of(&mk("duct", "supply", "", "", "", "evil", 400.0, 300.0, false), None).is_none());

        // inlineFits and the carrier/duct-type helpers
        let pipe = mk("pipe", "cw", "copper", "L", "3/4", "round", 0.0, 0.0, false);
        let duct = mk("duct", "supply", "", "", "", "rect", 400.0, 200.0, false);
        let tray = mk("duct", "tray", "", "", "", "rect", 400.0, 200.0, false);
        assert!(inline_fits(&pipe, "gate", None, None));
        assert!(!inline_fits(&pipe, "damper", None, None));
        assert!(!inline_fits(&duct, "damper", None, None));
        assert!(!inline_fits(&duct, "gate", None, None));
        assert!(!inline_fits(&tray, "damper", None, None));
        assert!(!inline_fits(&pipe, "oem", Some("nope"), None));
        assert!(inline_fits(&pipe, "regulator", None, None));
        assert!(!inline_fits(&duct, "strainer", None, None));
        assert!(inline_fits(&duct, "damper-volume", None, None));
        assert_eq!(carrier_of(&tray), Some("tray"));
        assert_eq!(carrier_of(&mk("duct", "conduit", "", "", "", "rect", 100.0, 100.0, false)), Some("conduit"));
        assert_eq!(carrier_of(&duct), None);
        assert_eq!(carrier_of(&mk("pipe", "tray", "steel", "40", "1", "round", 0.0, 0.0, false)), None);
        let flex = mk("duct", "supply", "", "", "", "round", 250.0, 250.0, true);
        assert_eq!(duct_type_of(&flex), "flex");
        assert_eq!(duct_type_of(&duct), "rect");
        assert_eq!(duct_type_fields("flex"), ("round".into(), true));
        assert_eq!(duct_type_fields("oval"), ("oval".into(), false));

        // drainMinimum
        let san = mk("pipe", "san", "pvc", "40", "3", "round", 0.0, 0.0, false);
        close(drain_minimum(&san, None).unwrap(), 0.010416666666666666);
        assert!(drain_minimum(&pipe, None).is_none());
        assert!(drain_minimum(&duct, None).is_none());

        // runDefaults: duct, pipe in the plumbing tables, a drain's slope, and a service given a spec
        let d = run_defaults("duct", "exhaust", "", "us", None);
        assert_eq!((d["kind"].clone(), d["system"].clone(), d["shape"].clone()), (json!("duct"), json!("exhaust"), json!("rect")));
        assert_eq!((d["w"].clone(), d["h"].clone(), d["slope"].clone()), (json!(300), json!(200), json!(0)));
        let p = run_defaults("pipe", "cw", "3/4", "us", None);
        assert_eq!(
            (p["kind"].clone(), p["system"].clone(), p["mat"].clone(), p["cls"].clone(), p["size"].clone()),
            (json!("pipe"), json!("cw"), json!("copper"), json!("L"), json!("3/4"))
        );
        assert_eq!(p["slope"], json!(0));
        let p = run_defaults("pipe", "san", "3", "us", None);
        assert_eq!((p["mat"].clone(), p["cls"].clone(), p["size"].clone()), (json!("pvc"), json!("40"), json!("3")));
        close(p["slope"].as_f64().unwrap(), 0.010416666666666666);
        // a size not in the table falls back to the usual one, and an unknown system to the kind's usual system
        let p = run_defaults("pipe", "zz", "nope", "us", None);
        assert_eq!((p["system"].clone(), p["mat"].clone(), p["size"].clone()), (json!("cw"), json!("copper"), json!("3/4")));
        // with a spec in force for the service: its material, first size >= 20 mm OD when the size asked is not in it
        let mut reg = SpecRegistry::new();
        let spec = crate::pipe_specs::starter_spec("asme-bpe-tube").unwrap();
        let made = reg.set_model_specs(&[spec.clone()]);
        let mut sys = BTreeMap::new();
        sys.insert("chw".to_string(), made[0].id.clone());
        reg.set_system_specs(&sys);
        let p = run_defaults("pipe", "chw", "DN50", "us", Some(&reg));
        assert_eq!(p["mat"].clone(), json!(format!("spec:{}", made[0].id)));
        assert_eq!(p["cls"].clone(), json!(""));
        assert_eq!(p["slope"], json!(0));
        assert_eq!(p["size"].clone(), json!("1\""));

        // syncMepData: the project's specs and families psets become the registries
        let mut ed = open();
        let pid = ed.api.ids("IFCPROJECT", false)[0];
        let mut wr = W::new(&mut ed.api).unwrap();
        wr.begin();
        let mut specs = SpecRegistry::new();
        let mut oems = OemRegistry::default();
        sync_mep_data(&mut wr, &mut specs, &mut oems).unwrap();
        assert!(specs.list.is_empty() && specs.system_spec.is_empty());
        let mut sys = Map::new();
        sys.insert("chw".into(), J::String(made[0].id.clone()));
        let arr = serde_json::to_string(&made.iter().map(crate::pipe_specs::spec_value).collect::<Vec<_>>()).unwrap();
        let spec_row = (String::from("Specs"), String::from("IFCTEXT"), P::s(&arr));
        let by_row = (String::from("BySystem"), String::from("IFCTEXT"), P::s(&J::Object(sys).to_string()));
        let ix_row = (String::from("Index"), String::from("IFCTEXT"), P::s("[]"));
        wr.upsert_pset(pid, SPEC_PSET, &[spec_row, by_row]).unwrap();
        wr.upsert_pset(pid, crate::mep_oem::FAM_INDEX_PSET, &[ix_row]).unwrap();
        sync_mep_data(&mut wr, &mut specs, &mut oems).unwrap();
        assert_eq!(specs.list.len(), 1);
        assert_eq!(specs.system_spec("chw").map(|s| s.id.as_str()), Some(made[0].id.as_str()));
        // a spec material's section comes from the registry
        let spec_run = mk("pipe", "chw", &format!("spec:{}", made[0].id), "", "1\"", "round", 0.0, 0.0, false);
        let sec = section_of(&spec_run, Some(&specs)).unwrap();
        assert_eq!(sec.kind, "pipe");
        close(sec.od.unwrap(), 25.4);
    }
}
