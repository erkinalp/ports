//! mep/equipment.js + mep/equip-more.js — the generic MEP equipment catalogue, typed values, build outlines and ports
//! (the JavaScript 0.14.0 modules). No maker data: bodies and ports are sized by the person's typed values. This pure
//! catalog/build half covers the 15 generic kinds, their LibraryCraft item/mesh/plan builder and ports (the `oem`
//! family kind waits on the family registry).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_arguments,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

use std::collections::{BTreeSet, HashMap};

use cc_io_ifc::model::Id;
use serde_json::{Map, Value as J, json};

use crate::api::R;
use crate::draw::writer::W;
use crate::js::{locale_cmp, num_str, round, str_num};
use crate::wapi::{JV, P};

const IN: f64 = 25.4;

/// ASME B36.10M steel pipe outside diameters (inches) by NPS label.
pub const STEEL_NPS: [(&str, f64); 22] = [
    ("1/8", 0.405),
    ("1/4", 0.54),
    ("3/8", 0.675),
    ("1/2", 0.84),
    ("3/4", 1.05),
    ("1", 1.315),
    ("1-1/4", 1.66),
    ("1-1/2", 1.9),
    ("2", 2.375),
    ("2-1/2", 2.875),
    ("3", 3.5),
    ("3-1/2", 4.0),
    ("4", 4.5),
    ("5", 5.563),
    ("6", 6.625),
    ("8", 8.625),
    ("10", 10.75),
    ("12", 12.75),
    ("14", 14.0),
    ("16", 16.0),
    ("18", 18.0),
    ("20", 20.0),
];

/// `npsOd(nps)`: the steel pipe's outside diameter in mm, or None for a size not in the table.
pub fn nps_od(nps: &str) -> Option<f64> {
    STEEL_NPS.iter().find(|(k, _)| *k == nps).map(|(_, od)| od * IN)
}

pub fn nps_sizes() -> Vec<&'static str> {
    STEEL_NPS.iter().map(|(k, _)| *k).collect()
}

pub const PIPE_SYSTEMS: [&str; 14] =
    ["cw", "hw", "hwr", "san", "vent", "storm", "chw", "hhw", "gas", "fire", "refl", "refg", "cond", "cdw"];
pub const DUCT_SYSTEMS: [&str; 6] = ["supply", "return", "exhaust", "outside", "tray", "conduit"];
pub const MANIFOLD_OUTLETS: [&str; 11] = ["2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"];
pub const KINDS: [&str; 25] = [
    "ahu",
    "fan",
    "pump",
    "boiler",
    "heater",
    "terminal",
    "diffuser",
    "grille",
    "tank",
    "radiator",
    "convector",
    "diffuser_round",
    "boiler_wall",
    "manifold",
    "gas_meter",
    "split-wall",
    "split-cassette",
    "split-ducted",
    "split-outdoor",
    "vrf-outdoor",
    "refnet",
    "fancoil",
    "chiller-air",
    "chiller-water",
    "heatpump-aw",
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    pub name: &'static str,
    /// "len" | "nps" | "sys:pipe" | "sys:duct" | "choice:..."
    pub ty: &'static str,
    pub default: &'static str,
}

fn fields_of(kind: &str) -> Option<&'static [Field]> {
    Some(match kind {
        "ahu" => &[
            Field { name: "length", ty: "len", default: "2400" },
            Field { name: "width", ty: "len", default: "1200" },
            Field { name: "height", ty: "len", default: "1500" },
            Field { name: "supplyW", ty: "len", default: "600" },
            Field { name: "supplyH", ty: "len", default: "400" },
            Field { name: "returnW", ty: "len", default: "600" },
            Field { name: "returnH", ty: "len", default: "400" },
            Field { name: "coil", ty: "nps", default: "1-1/2" },
            Field { name: "coilSys", ty: "sys:pipe", default: "chw" },
            Field { name: "drain", ty: "nps", default: "1" },
        ],
        "fan" => &[
            Field { name: "diameter", ty: "len", default: "400" },
            Field { name: "length", ty: "len", default: "600" },
            Field { name: "system", ty: "sys:duct", default: "exhaust" },
        ],
        "pump" => &[Field { name: "size", ty: "nps", default: "2" }, Field { name: "system", ty: "sys:pipe", default: "chw" }],
        "boiler" => &[
            Field { name: "length", ty: "len", default: "900" },
            Field { name: "width", ty: "len", default: "600" },
            Field { name: "height", ty: "len", default: "1500" },
            Field { name: "size", ty: "nps", default: "1-1/2" },
            Field { name: "gas", ty: "nps", default: "3/4" },
            Field { name: "flue", ty: "len", default: "150" },
        ],
        "heater" => &[
            Field { name: "diameter", ty: "len", default: "560" },
            Field { name: "height", ty: "len", default: "1500" },
            Field { name: "size", ty: "nps", default: "3/4" },
            Field { name: "fuel", ty: "choice:gas,electric", default: "gas" },
        ],
        "terminal" => &[
            Field { name: "length", ty: "len", default: "900" },
            Field { name: "width", ty: "len", default: "500" },
            Field { name: "height", ty: "len", default: "350" },
            Field { name: "inlet", ty: "len", default: "200" },
            Field { name: "outW", ty: "len", default: "400" },
            Field { name: "outH", ty: "len", default: "300" },
        ],
        "diffuser" => &[
            Field { name: "face", ty: "len", default: "600" },
            Field { name: "neck", ty: "len", default: "250" },
            Field { name: "system", ty: "sys:duct", default: "supply" },
        ],
        "grille" => &[
            Field { name: "faceW", ty: "len", default: "600" },
            Field { name: "faceH", ty: "len", default: "600" },
            Field { name: "neckW", ty: "len", default: "400" },
            Field { name: "neckH", ty: "len", default: "400" },
            Field { name: "system", ty: "sys:duct", default: "return" },
        ],
        "tank" => &[
            Field { name: "diameter", ty: "len", default: "1000" },
            Field { name: "height", ty: "len", default: "1800" },
            Field { name: "size", ty: "nps", default: "2" },
            Field { name: "system", ty: "sys:pipe", default: "cw" },
        ],
        "radiator" => &[
            Field { name: "length", ty: "len", default: "1000" },
            Field { name: "height", ty: "len", default: "600" },
            Field { name: "depth", ty: "len", default: "100" },
            Field { name: "size", ty: "nps", default: "1/2" },
            Field { name: "system", ty: "sys:pipe", default: "hhw" },
        ],
        "convector" => &[
            Field { name: "length", ty: "len", default: "1200" },
            Field { name: "height", ty: "len", default: "300" },
            Field { name: "depth", ty: "len", default: "150" },
            Field { name: "size", ty: "nps", default: "1/2" },
            Field { name: "system", ty: "sys:pipe", default: "hhw" },
        ],
        "diffuser_round" => &[
            Field { name: "diameter", ty: "len", default: "300" },
            Field { name: "neck", ty: "len", default: "160" },
            Field { name: "system", ty: "sys:duct", default: "supply" },
        ],
        "boiler_wall" => &[
            Field { name: "width", ty: "len", default: "400" },
            Field { name: "height", ty: "len", default: "700" },
            Field { name: "depth", ty: "len", default: "330" },
            Field { name: "size", ty: "nps", default: "3/4" },
            Field { name: "gas", ty: "nps", default: "1/2" },
            Field { name: "dhw", ty: "nps", default: "1/2" },
            Field { name: "flue", ty: "len", default: "100" },
        ],
        "manifold" => &[
            Field { name: "outlets", ty: "choice:2,3,4,5,6,7,8,9,10,11,12", default: "4" },
            Field { name: "pitch", ty: "len", default: "50" },
            Field { name: "main", ty: "nps", default: "1" },
            Field { name: "size", ty: "nps", default: "1/2" },
            Field { name: "system", ty: "sys:pipe", default: "hhw" },
        ],
        "gas_meter" => &[
            Field { name: "width", ty: "len", default: "250" },
            Field { name: "height", ty: "len", default: "300" },
            Field { name: "depth", ty: "len", default: "180" },
            Field { name: "size", ty: "nps", default: "3/4" },
        ],
        "split-wall" => &[
            Field { name: "capacity", ty: "choice:2.0,2.5,3.5,5.0,7.1", default: "3.5" },
            Field { name: "liquidline", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "gasline", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "length", ty: "len", default: "900" },
            Field { name: "depth", ty: "len", default: "230" },
            Field { name: "height", ty: "len", default: "300" },
            Field { name: "drain", ty: "nps", default: "1/2" },
        ],
        "split-cassette" => &[
            Field { name: "capacity", ty: "choice:2.5,3.5,5.0,7.1,10.0,12.5,14.0", default: "5.0" },
            Field { name: "liquidline", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "gasline", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "panel", ty: "len", default: "950" },
            Field { name: "body", ty: "len", default: "840" },
            Field { name: "height", ty: "len", default: "250" },
            Field { name: "drain", ty: "nps", default: "3/4" },
        ],
        "split-ducted" => &[
            Field { name: "capacity", ty: "choice:2.5,3.5,5.0,7.1,10.0,12.5,14.0,16.0,22.4,28.0", default: "7.1" },
            Field { name: "liquidline", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "gasline", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "length", ty: "len", default: "1000" },
            Field { name: "width", ty: "len", default: "700" },
            Field { name: "height", ty: "len", default: "270" },
            Field { name: "supplyW", ty: "len", default: "800" },
            Field { name: "supplyH", ty: "len", default: "180" },
            Field { name: "returnW", ty: "len", default: "800" },
            Field { name: "returnH", ty: "len", default: "200" },
            Field { name: "drain", ty: "nps", default: "3/4" },
        ],
        "split-outdoor" => &[
            Field { name: "capacity", ty: "choice:2.5,3.5,5.0,7.1,10.0,12.5,14.0,16.0", default: "3.5" },
            Field { name: "liquidline", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "gasline", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "width", ty: "len", default: "800" },
            Field { name: "depth", ty: "len", default: "300" },
            Field { name: "height", ty: "len", default: "550" },
        ],
        "vrf-outdoor" => &[
            Field { name: "capacity", ty: "choice:22.4,28.0,33.5,40.0,45.0,50.0,56.0,61.5,68.0", default: "28.0" },
            Field { name: "liquidline", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "gasline", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "width", ty: "len", default: "930" },
            Field { name: "depth", ty: "len", default: "765" },
            Field { name: "height", ty: "len", default: "1690" },
            Field { name: "mode", ty: "choice:cooling,heatpump,heatrecovery", default: "heatpump" },
        ],
        "refnet" => &[
            Field { name: "line", ty: "choice:liquid,gasline", default: "gasline" },
            Field {
                name: "loada",
                ty: "choice:2.0,2.5,3.5,5.0,7.1,10.0,12.5,14.0,16.0,22.4,28.0,33.5,40.0,45.0,50.0,56.0,61.5,68.0",
                default: "7.1",
            },
            Field {
                name: "loadb",
                ty: "choice:2.0,2.5,3.5,5.0,7.1,10.0,12.5,14.0,16.0,22.4,28.0,33.5,40.0,45.0,50.0,56.0,61.5,68.0",
                default: "5.0",
            },
            Field { name: "insize", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "asize", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "bsize", ty: "choice:auto,6.35,9.52,12.7,15.88,19.05,22.22,28.58,34.92,41.28", default: "auto" },
            Field { name: "length", ty: "len", default: "300" },
            Field { name: "flow", ty: "choice:level,rising,falling", default: "level" },
            Field { name: "branch", ty: "choice:left,right,over,under", default: "left" },
            Field { name: "offset", ty: "len", default: "80" },
        ],
        "fancoil" => &[
            Field { name: "pipes", ty: "choice:2-pipe,4-pipe", default: "2-pipe" },
            Field { name: "length", ty: "len", default: "1000" },
            Field { name: "width", ty: "len", default: "600" },
            Field { name: "height", ty: "len", default: "270" },
            Field { name: "supplyW", ty: "len", default: "700" },
            Field { name: "supplyH", ty: "len", default: "150" },
            Field { name: "returnW", ty: "len", default: "700" },
            Field { name: "returnH", ty: "len", default: "200" },
            Field { name: "coil", ty: "nps", default: "3/4" },
            Field { name: "coilSys", ty: "sys:pipe", default: "chw" },
            Field { name: "heat", ty: "nps", default: "1/2" },
            Field { name: "drain", ty: "nps", default: "3/4" },
        ],
        "chiller-air" => &[
            Field { name: "capacity", ty: "choice:100,150,200,300,400,500,700,1000", default: "300" },
            Field { name: "length", ty: "len", default: "4000" },
            Field { name: "width", ty: "len", default: "2200" },
            Field { name: "height", ty: "len", default: "2400" },
            Field { name: "size", ty: "choice:auto,2,3,4,5,6,8,10,12", default: "auto" },
            Field { name: "supply", ty: "choice:v400,v460,v575", default: "v400" },
        ],
        "chiller-water" => &[
            Field { name: "capacity", ty: "choice:100,150,200,300,400,500,700,1000", default: "300" },
            Field { name: "length", ty: "len", default: "3200" },
            Field { name: "width", ty: "len", default: "1200" },
            Field { name: "height", ty: "len", default: "1900" },
            Field { name: "size", ty: "choice:auto,2,3,4,5,6,8,10,12", default: "auto" },
            Field { name: "supply", ty: "choice:v400,v460,v575", default: "v400" },
        ],
        "heatpump-aw" => &[
            Field { name: "capacity", ty: "choice:16,25,40,60,80,120,160,250", default: "40" },
            Field { name: "length", ty: "len", default: "2000" },
            Field { name: "width", ty: "len", default: "950" },
            Field { name: "height", ty: "len", default: "1500" },
            Field { name: "size", ty: "choice:auto,2,3,4,5,6,8,10,12", default: "auto" },
            Field { name: "system", ty: "sys:pipe", default: "hhw" },
            Field { name: "drain", ty: "nps", default: "1" },
            Field { name: "supply", ty: "choice:v230,v400,v460", default: "v400" },
        ],
        _ => return None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipError {
    pub key: &'static str,
    pub what: Option<&'static str>,
}

impl EquipError {
    fn kind() -> EquipError {
        EquipError { key: "mep.eq.err.kind", what: None }
    }
    fn value(what: &'static str) -> EquipError {
        EquipError { key: "mep.eq.err.value", what: Some(what) }
    }
    fn fit() -> EquipError {
        EquipError { key: "mep.eq.err.fit", what: None }
    }
}

/// `equipmentDefaults(kind)`: the kind's default typed values (numbers for lengths, strings otherwise).
pub fn equipment_defaults(kind: &str) -> Option<BTreeMap<String, J>> {
    let fs = fields_of(kind)?;
    let mut out = BTreeMap::new();
    for f in fs {
        out.insert(
            f.name.to_string(),
            if f.ty == "len" { serde_json::json!(str_num(f.default)) } else { J::String(f.default.to_string()) },
        );
    }
    Some(out)
}

fn num_of(v: &J) -> f64 {
    match v {
        J::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        J::String(s) => str_num(s),
        J::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        J::Null => 0.0,
        _ => f64::NAN,
    }
}

fn string_of(v: &J) -> String {
    match v {
        J::String(s) => s.clone(),
        J::Number(n) => num_str(n.as_f64().unwrap_or(0.0)),
        J::Bool(b) => b.to_string(),
        J::Null => "null".into(),
        _ => String::new(),
    }
}

/// `equipmentValues(kind, values)`: the kind's defaults with what was given, checked (lengths 10 mm … 20 m, pipe sizes
/// from the steel table, pipe/duct system keys, choice lists).
pub fn equipment_values(kind: &str, given: &BTreeMap<String, J>) -> Result<BTreeMap<String, J>, EquipError> {
    let fs = fields_of(kind).ok_or_else(EquipError::kind)?;
    let mut out = BTreeMap::new();
    for f in fs {
        let base = if f.ty == "len" { serde_json::json!(str_num(f.default)) } else { J::String(f.default.to_string()) };
        let v = given.get(f.name).filter(|v| !v.is_null()).unwrap_or(&base).clone();
        if f.ty == "len" {
            let n = num_of(&v);
            if !(10.0..=20000.0).contains(&n) {
                return Err(EquipError::value(f.name));
            }
            out.insert(f.name.to_string(), serde_json::json!(round(n * 1000.0) / 1000.0));
        } else if f.ty == "nps" {
            let s = string_of(&v);
            if nps_od(&s).is_none() {
                return Err(EquipError::value(f.name));
            }
            out.insert(f.name.to_string(), J::String(s));
        } else if f.ty == "sys:pipe" {
            let s = string_of(&v);
            if !PIPE_SYSTEMS.contains(&s.as_str()) {
                return Err(EquipError::value(f.name));
            }
            out.insert(f.name.to_string(), J::String(s));
        } else if f.ty == "sys:duct" {
            let s = string_of(&v);
            if !DUCT_SYSTEMS.contains(&s.as_str()) {
                return Err(EquipError::value(f.name));
            }
            out.insert(f.name.to_string(), J::String(s));
        } else if let Some(rest) = f.ty.strip_prefix("choice:") {
            let s = string_of(&v);
            if !rest.split(',').any(|x| x == s) {
                return Err(EquipError::value(f.name));
            }
            out.insert(f.name.to_string(), J::String(s));
        } else {
            return Err(EquipError::value(f.name));
        }
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Port {
    pub name: String,
    /// "pipe" | "duct"
    pub kind: &'static str,
    pub system: String,
    /// "in" | "out"
    pub direction: &'static str,
    pub shape: &'static str,
    pub size: f64,
    pub h: Option<f64>,
    pub nominal: Option<String>,
    pub at: [f64; 3],
    pub axis: [f64; 3],
}

fn pipe(name: &str, system: &str, direction: &'static str, nps: &str, at: [f64; 3], axis: [f64; 3]) -> Port {
    Port {
        name: name.into(),
        kind: "pipe",
        system: system.into(),
        direction,
        shape: "round",
        size: nps_od(nps).unwrap_or(0.0),
        h: None,
        nominal: Some(nps.into()),
        at,
        axis,
    }
}

fn duct(name: &str, system: &str, direction: &'static str, shape: &'static str, w: f64, h: f64, at: [f64; 3], axis: [f64; 3]) -> Port {
    Port {
        name: name.into(),
        kind: "duct",
        system: system.into(),
        direction,
        shape,
        size: w,
        h: if shape == "round" { None } else { Some(h) },
        nominal: None,
        at,
        axis,
    }
}

fn fv(v: &BTreeMap<String, J>, k: &str) -> f64 {
    v.get(k).map(num_of).unwrap_or(0.0)
}
fn sv<'a>(v: &'a BTreeMap<String, J>, k: &str) -> &'a str {
    v.get(k).and_then(J::as_str).unwrap_or("")
}

/// The built outline of one piece: overall w/d/h (mm) and its ports (local coordinates, origin bottom centre).
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    pub w: f64,
    pub d: f64,
    pub h: f64,
    pub ports: Vec<Port>,
}

/// The ACR tube OD name → OD in mm (`acrOd(name)` of mep/hvac.js).
fn acr_od_mm(name: &str) -> f64 {
    crate::mep_pipes::ACR.iter().find(|(k, ..)| *k == name).map(|(_, od, ..)| od * 25.4).unwrap_or(0.0)
}

/// `tube(v, kw, line)`: an `auto` (or empty) field takes the line-set table's tube for the capacity and line; a metric
/// mark is looked up in the ACR table.
fn acr_tube(v: &BTreeMap<String, J>, field: &str, kw: f64, line: &str) -> String {
    crate::mep_hvac::tube(sv(v, field), kw, line).unwrap_or_default()
}

/// `ref(name, which, size, at, axis)`: a refrigerant port (ACR tube, direction both, refl for liquid, refg for gas).
fn ref_port(name: &str, which: &str, tube: &str, at: [f64; 3], axis: [f64; 3]) -> Port {
    Port {
        name: name.into(),
        kind: "pipe",
        system: if which == "liquid" { "refl" } else { "refg" }.into(),
        direction: "both",
        shape: "round",
        size: acr_od_mm(tube),
        h: None,
        nominal: Some(tube.into()),
        at,
        axis,
    }
}

/// `indoorPorts(v, at, step, axis, drainAt)`: refrigerant ports + condensate for an indoor unit: liquid and gas side by
/// side, condensate beside them, all facing `axis`.
fn indoor_ports(v: &BTreeMap<String, J>, at: [f64; 3], step: [f64; 3], axis: [f64; 3], drain_at: Option<[f64; 3]>) -> Vec<Port> {
    let kw = fv(v, "capacity");
    let l = acr_tube(v, "liquidline", kw, "liquid");
    let g = acr_tube(v, "gasline", kw, "gas");
    let mut p = vec![
        ref_port("ref-liquid", "liquid", &l, at, axis),
        ref_port("ref-gas", "gas", &g, [at[0] + step[0], at[1] + step[1], at[2] + step[2]], axis),
    ];
    if let Some(da) = drain_at {
        p.push(pipe("drain", "cond", "out", sv(v, "drain"), da, axis));
    }
    p
}

/// `stub(p, back)`: a stub from a face out to its port, so the port is where the pipe starts.
fn stub(p: &Port, back: f64) -> Solid {
    cy([p.at[0] - p.axis[0] * back, p.at[1] - p.axis[1] * back, p.at[2] - p.axis[2] * back], p.at, p.size / 2.0)
}

fn line_entity(pts: &[[f64; 2]]) -> J {
    serde_json::json!({"type":"poly","layer":"0","color":null,"pts":pts,"closed":false})
}

/// A refnet joint's geometry: its line (liquid or gas), its flow direction `f`, its side direction `o`, its offset `s`,
/// the three tube radii and the tubes' names.
struct Refnet {
    l: f64,
    level: bool,
    f: [f64; 3],
    o: [f64; 3],
    s: f64,
    r_in: f64,
    r_a: f64,
    r_b: f64,
    which: &'static str,
    s_in: String,
    s_a: String,
    s_b: String,
}

impl Refnet {
    fn of(v: &BTreeMap<String, J>) -> Refnet {
        let l = fv(v, "length");
        let which = if sv(v, "line") == "liquid" { "liquid" } else { "gas" };
        let a = fv(v, "loada");
        let b = fv(v, "loadb");
        let s_in = acr_tube(v, "insize", a + b, which);
        let s_a = acr_tube(v, "asize", a, which);
        let s_b = acr_tube(v, "bsize", b, which);
        let level = sv(v, "flow") == "level";
        let f = if level { [1.0, 0.0, 0.0] } else { [0.0, 0.0, if sv(v, "flow") == "rising" { 1.0 } else { -1.0 }] };
        let o = if !level {
            if sv(v, "branch") == "right" { [0.0, -1.0, 0.0] } else { [0.0, 1.0, 0.0] }
        } else {
            match sv(v, "branch") {
                "left" => [0.0, 1.0, 0.0],
                "right" => [0.0, -1.0, 0.0],
                "over" => [0.0, 0.0, 1.0],
                _ => [0.0, 0.0, -1.0],
            }
        };
        let od = acr_od_mm(&s_in);
        let s = fv(v, "offset").max(3.0 * od);
        Refnet { l, level, f, o, s, r_in: od / 2.0, r_a: acr_od_mm(&s_a) / 2.0, r_b: acr_od_mm(&s_b) / 2.0, which, s_in, s_a, s_b }
    }
    /// `P(along, side)`: a point along the joint's flow direction and out along its side direction.
    fn p(&self, along: f64, side: f64) -> [f64; 3] {
        [self.f[0] * along + self.o[0] * side, self.f[1] * along + self.o[1] * side, self.f[2] * along + self.o[2] * side]
    }
}

fn build(kind: &str, v: &BTreeMap<String, J>) -> Result<Built, EquipError> {
    Ok(match kind {
        "ahu" => {
            let (l, w, h) = (fv(v, "length"), fv(v, "width"), fv(v, "height"));
            let (sw, sh, rw, rh) = (fv(v, "supplyW"), fv(v, "supplyH"), fv(v, "returnW"), fv(v, "returnH"));
            if sh.max(rh) + 100.0 > h || sw.max(rw) + 100.0 > w {
                return Err(EquipError::fit());
            }
            let c = nps_od(sv(v, "coil")).unwrap_or(0.0);
            let cs = sv(v, "coilSys").to_string();
            let dr = sv(v, "drain").to_string();
            Built {
                w: l,
                d: w,
                h,
                ports: vec![
                    duct("supply", "supply", "out", "rect", sw, sh, [l / 2.0 + 50.0, 0.0, h - 50.0 - sh / 2.0], [1.0, 0.0, 0.0]),
                    duct("return", "return", "in", "rect", rw, rh, [-l / 2.0 - 50.0, 0.0, h - 50.0 - rh / 2.0], [-1.0, 0.0, 0.0]),
                    pipe("coil-in", &cs, "in", sv(v, "coil"), [l / 4.0, -w / 2.0 - 75.0, 300.0], [0.0, -1.0, 0.0]),
                    pipe("coil-out", &cs, "out", sv(v, "coil"), [l / 4.0 + 3.0 * c, -w / 2.0 - 75.0, 300.0], [0.0, -1.0, 0.0]),
                    pipe("drain", "san", "out", &dr, [-l / 4.0, -w / 2.0 - 75.0, 120.0], [0.0, -1.0, 0.0]),
                ],
            }
        }
        "fan" => {
            let (d, l) = (fv(v, "diameter"), fv(v, "length"));
            let r = d * 0.62;
            let sys = sv(v, "system");
            Built {
                w: l,
                d: 2.0 * r,
                h: 2.0 * r,
                ports: vec![
                    duct("in", sys, "in", "round", d, d, [-l / 2.0 - 50.0, 0.0, r], [-1.0, 0.0, 0.0]),
                    duct("out", sys, "out", "round", d, d, [l / 2.0 + 50.0, 0.0, r], [1.0, 0.0, 0.0]),
                ],
            }
        }
        "pump" => {
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let l = (6.0 * od).max(300.0);
            let zc = (1.6 * od).max(150.0);
            let rc = od.max(80.0);
            let sys = sv(v, "system");
            Built {
                w: l + 100.0,
                d: 2.0 * rc,
                h: zc + rc + 2.5 * rc,
                ports: vec![
                    pipe("in", sys, "in", sv(v, "size"), [-l / 2.0 - 50.0, 0.0, zc], [-1.0, 0.0, 0.0]),
                    pipe("out", sys, "out", sv(v, "size"), [l / 2.0 + 50.0, 0.0, zc], [1.0, 0.0, 0.0]),
                ],
            }
        }
        "boiler" => {
            let (l, w, h) = (fv(v, "length"), fv(v, "width"), fv(v, "height"));
            if fv(v, "flue") + 100.0 > l.min(w) {
                return Err(EquipError::fit());
            }
            Built {
                w: l,
                d: w,
                h: h + 150.0,
                ports: vec![
                    pipe("supply", "hhw", "out", sv(v, "size"), [l / 4.0, w / 2.0 + 75.0, h - 200.0], [0.0, 1.0, 0.0]),
                    pipe("return", "hhw", "in", sv(v, "size"), [l / 4.0, w / 2.0 + 75.0, 300.0], [0.0, 1.0, 0.0]),
                    pipe("gas", "gas", "in", sv(v, "gas"), [-l / 4.0, w / 2.0 + 75.0, 200.0], [0.0, 1.0, 0.0]),
                    duct("flue", "exhaust", "out", "round", fv(v, "flue"), fv(v, "flue"), [0.0, 0.0, h + 150.0], [0.0, 0.0, 1.0]),
                ],
            }
        }
        "heater" => {
            let (d, h) = (fv(v, "diameter"), fv(v, "height"));
            let gas = sv(v, "fuel") == "gas";
            let mut ports = vec![
                pipe("cold-in", "cw", "in", sv(v, "size"), [-d / 4.0, 0.0, h + 75.0], [0.0, 0.0, 1.0]),
                pipe("hot-out", "hw", "out", sv(v, "size"), [d / 4.0, 0.0, h + 75.0], [0.0, 0.0, 1.0]),
                pipe("hot-return", "hwr", "in", "1/2", [0.0, d / 2.0 + 75.0, 400.0], [0.0, 1.0, 0.0]),
            ];
            if gas {
                ports.push(duct("flue", "exhaust", "out", "round", 100.0, 100.0, [0.0, 0.0, h + 150.0], [0.0, 0.0, 1.0]));
                ports.push(pipe("gas", "gas", "in", "1/2", [0.0, -d / 2.0 - 75.0, 250.0], [0.0, -1.0, 0.0]));
            }
            Built { w: d, d, h: h + if gas { 150.0 } else { 75.0 }, ports }
        }
        "terminal" => {
            let (l, w, h) = (fv(v, "length"), fv(v, "width"), fv(v, "height"));
            let (inlet, ow, oh) = (fv(v, "inlet"), fv(v, "outW"), fv(v, "outH"));
            if inlet + 50.0 > w.min(h) || ow > w || oh > h {
                return Err(EquipError::fit());
            }
            let zc = h / 2.0;
            Built {
                w: l + 250.0,
                d: w,
                h,
                ports: vec![
                    duct("inlet", "supply", "in", "round", inlet, inlet, [-l / 2.0 - 200.0, 0.0, zc], [-1.0, 0.0, 0.0]),
                    duct("outlet", "supply", "out", "rect", ow, oh, [l / 2.0 + 50.0, 0.0, zc], [1.0, 0.0, 0.0]),
                ],
            }
        }
        "diffuser" => {
            let (f, n) = (fv(v, "face"), fv(v, "neck"));
            if n + 50.0 > f {
                return Err(EquipError::fit());
            }
            Built {
                w: f,
                d: f,
                h: 175.0,
                ports: vec![duct("neck", sv(v, "system"), "in", "round", n, n, [0.0, 0.0, 175.0], [0.0, 0.0, 1.0])],
            }
        }
        "grille" => {
            let (fw, fh, nw, nh) = (fv(v, "faceW"), fv(v, "faceH"), fv(v, "neckW"), fv(v, "neckH"));
            if nw + 50.0 > fw || nh + 50.0 > fh {
                return Err(EquipError::fit());
            }
            let sys = sv(v, "system");
            let dir = if sys == "supply" { "in" } else { "out" };
            Built { w: fw, d: fh, h: 175.0, ports: vec![duct("neck", sys, dir, "rect", nw, nh, [0.0, 0.0, 175.0], [0.0, 0.0, 1.0])] }
        }
        "tank" => {
            let (d, h) = (fv(v, "diameter"), fv(v, "height"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            if od * 3.0 > d {
                return Err(EquipError::fit());
            }
            Built {
                w: d,
                d,
                h: h + 75.0,
                ports: vec![
                    pipe("inlet", sv(v, "system"), "in", sv(v, "size"), [0.0, 0.0, h + 75.0], [0.0, 0.0, 1.0]),
                    pipe("outlet", sv(v, "system"), "out", sv(v, "size"), [0.0, -d / 2.0 - 75.0, 2.0 * od], [0.0, -1.0, 0.0]),
                ],
            }
        }
        "radiator" => {
            let (l, h, depth) = (fv(v, "length"), fv(v, "height"), fv(v, "depth"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            if od * 2.0 > h || od > depth {
                return Err(EquipError::fit());
            }
            let (y0, yc, zt, zb) = (30.0, 30.0 + depth / 2.0, h - (40.0_f64).max(od), (40.0_f64).max(od));
            Built {
                w: l + 80.0,
                d: depth + y0,
                h,
                ports: vec![
                    pipe("flow", sv(v, "system"), "in", sv(v, "size"), [-l / 2.0 - 40.0, yc, zt], [-1.0, 0.0, 0.0]),
                    pipe("return", sv(v, "system"), "out", sv(v, "size"), [l / 2.0 + 40.0, yc, zb], [1.0, 0.0, 0.0]),
                ],
            }
        }
        "convector" => {
            let (l, h, depth) = (fv(v, "length"), fv(v, "height"), fv(v, "depth"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            if od * 2.0 > h || od > depth {
                return Err(EquipError::fit());
            }
            let (yc, zc) = (depth / 2.0, (od * 1.5).max(50.0));
            Built {
                w: l + 80.0,
                d: depth,
                h,
                ports: vec![
                    pipe("flow", sv(v, "system"), "in", sv(v, "size"), [-l / 2.0 - 40.0, yc, zc], [-1.0, 0.0, 0.0]),
                    pipe("return", sv(v, "system"), "out", sv(v, "size"), [l / 2.0 + 40.0, yc, zc], [1.0, 0.0, 0.0]),
                ],
            }
        }
        "diffuser_round" => {
            let (d, n) = (fv(v, "diameter"), fv(v, "neck"));
            if n + 50.0 > d {
                return Err(EquipError::fit());
            }
            Built { w: d, d, h: 175.0, ports: vec![duct("neck", sv(v, "system"), "in", "round", n, n, [0.0, 0.0, 175.0], [0.0, 0.0, 1.0])] }
        }
        "boiler_wall" => {
            let (w, h, d) = (fv(v, "width"), fv(v, "height"), fv(v, "depth"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let fl = fv(v, "flue");
            if fl + 40.0 > w.min(d) || od * 4.0 > w - 40.0 {
                return Err(EquipError::fit());
            }
            let n = 5usize;
            let pitch = (w - 80.0) / (n as f64 - 1.0);
            let xs: Vec<f64> = (0..n).map(|i| -w / 2.0 + 40.0 + i as f64 * pitch).collect();
            let yc = (d - 40.0).min(90.0);
            let st = 75.0;
            let down = [0.0, 0.0, -1.0];
            let ports = vec![
                pipe("flow", "hhw", "out", sv(v, "size"), [xs[0], yc, -st], down),
                pipe("return", "hhw", "in", sv(v, "size"), [xs[1], yc, -st], down),
                pipe("gas", "gas", "in", sv(v, "gas"), [xs[2], yc, -st], down),
                pipe("dhw-cold", "cw", "in", sv(v, "dhw"), [xs[3], yc, -st], down),
                pipe("dhw-hot", "hw", "out", sv(v, "dhw"), [xs[4], yc, -st], down),
                duct("flue", "exhaust", "out", "round", fl, fl, [0.0, (fl / 2.0 + 20.0).max(d / 2.0), h + 150.0], [0.0, 0.0, 1.0]),
            ];
            Built { w, d, h: h + 150.0 + st, ports }
        }
        "manifold" => {
            let n = sv(v, "outlets").parse::<usize>().unwrap_or(0);
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let md = nps_od(sv(v, "main")).unwrap_or(0.0);
            let pitch = fv(v, "pitch");
            if pitch < od + 10.0 || md > 70.0 || od + 20.0 > 80.0 || n < 2 {
                return Err(EquipError::fit());
            }
            let l = (n as f64 - 1.0) * pitch + 160.0;
            let (yf, yr, zb, st, rb) = (60.0, 140.0, 90.0, 60.0, 22.0);
            let xs: Vec<f64> = (0..n).map(|i| -((n as f64 - 1.0) * pitch) / 2.0 + i as f64 * pitch).collect();
            let mut ports = vec![
                pipe("main-flow", sv(v, "system"), "in", sv(v, "main"), [-l / 2.0 - st, yf, zb], [-1.0, 0.0, 0.0]),
                pipe("main-return", sv(v, "system"), "out", sv(v, "main"), [-l / 2.0 - st, yr, zb], [-1.0, 0.0, 0.0]),
            ];
            for (i, &x) in xs.iter().enumerate() {
                ports.push(pipe(&format!("flow-{}", i + 1), sv(v, "system"), "out", sv(v, "size"), [x, yf, -st], [0.0, 0.0, -1.0]));
            }
            for (i, &x) in xs.iter().enumerate() {
                ports.push(pipe(&format!("return-{}", i + 1), sv(v, "system"), "in", sv(v, "size"), [x, yr, -st], [0.0, 0.0, -1.0]));
            }
            Built { w: l + st, d: yr + 40.0, h: zb + rb + st, ports }
        }
        "gas_meter" => {
            let (w, h, d) = (fv(v, "width"), fv(v, "height"), fv(v, "depth"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            if od + 40.0 > w.min(d) {
                return Err(EquipError::fit());
            }
            let st = 75.0;
            Built { w, d, h: h + st, ports: vec![pipe("outlet", "gas", "out", sv(v, "size"), [0.0, d / 2.0, h + st], [0.0, 0.0, 1.0])] }
        }
        "split-wall" => {
            let (l, d, h) = (fv(v, "length"), fv(v, "depth"), fv(v, "height"));
            if d < 180.0 || h < 150.0 || l < 400.0 {
                return Err(EquipError::fit());
            }
            let ports = indoor_ports(
                v,
                [l / 2.0 + 75.0, -d / 2.0 + 40.0, 60.0],
                [0.0, 50.0, 0.0],
                [1.0, 0.0, 0.0],
                Some([l / 2.0 + 75.0, -d / 2.0 + 140.0, 35.0]),
            );
            Built { w: l + 75.0, d, h, ports }
        }
        "split-cassette" => {
            let (panel, body, h) = (fv(v, "panel"), fv(v, "body"), fv(v, "height"));
            if body > panel || h < 150.0 || body < 500.0 {
                return Err(EquipError::fit());
            }
            let ports = indoor_ports(
                v,
                [body / 2.0 + 75.0, -body / 4.0, h - 70.0],
                [0.0, 60.0, 0.0],
                [1.0, 0.0, 0.0],
                Some([body / 2.0 + 75.0, body / 4.0, h - 50.0]),
            );
            Built { w: panel, d: panel, h, ports }
        }
        "split-ducted" => {
            let (l, w, h) = (fv(v, "length"), fv(v, "width"), fv(v, "height"));
            let (sw, sh, rw, rh) = (fv(v, "supplyW"), fv(v, "supplyH"), fv(v, "returnW"), fv(v, "returnH"));
            if sw.max(rw) > w + 200.0 || sh.max(rh) + 40.0 > h || l < 500.0 {
                return Err(EquipError::fit());
            }
            let zs = h / 2.0;
            let mut ports = vec![
                duct("supply", "supply", "out", "rect", sw, sh, [l / 2.0 + 50.0, 0.0, zs], [1.0, 0.0, 0.0]),
                duct("return", "return", "in", "rect", rw, rh, [-l / 2.0 - 50.0, 0.0, zs], [-1.0, 0.0, 0.0]),
            ];
            ports.extend(indoor_ports(
                v,
                [l / 4.0, -w / 2.0 - 75.0, 80.0],
                [70.0, 0.0, 0.0],
                [0.0, -1.0, 0.0],
                Some([-l / 4.0, -w / 2.0 - 75.0, 40.0]),
            ));
            Built { w: l + 100.0, d: w, h, ports }
        }
        "split-outdoor" => {
            let (w, d, h) = (fv(v, "width"), fv(v, "depth"), fv(v, "height"));
            if w < 400.0 || d < 200.0 || h < 300.0 {
                return Err(EquipError::fit());
            }
            let kw = fv(v, "capacity");
            let l = acr_tube(v, "liquidline", kw, "liquid");
            let g = acr_tube(v, "gasline", kw, "gas");
            let ports = vec![
                ref_port("ref-liquid", "liquid", &l, [w / 2.0 + 75.0, d / 4.0, 100.0], [1.0, 0.0, 0.0]),
                ref_port("ref-gas", "gas", &g, [w / 2.0 + 75.0, d / 4.0, 180.0], [1.0, 0.0, 0.0]),
            ];
            Built { w: w + 75.0, d: d + 20.0, h, ports }
        }
        "vrf-outdoor" => {
            let (w, d, h) = (fv(v, "width"), fv(v, "depth"), fv(v, "height"));
            if w < 600.0 || d < 400.0 || h < 800.0 {
                return Err(EquipError::fit());
            }
            let kw = fv(v, "capacity");
            let l = acr_tube(v, "liquidline", kw, "liquid");
            let g = acr_tube(v, "gasline", kw, "gas");
            let mut ports = vec![
                ref_port("ref-liquid", "liquid", &l, [w / 4.0, -d / 2.0 - 75.0, 200.0], [0.0, -1.0, 0.0]),
                ref_port("ref-gas", "gas", &g, [w / 4.0 + 120.0, -d / 2.0 - 75.0, 200.0], [0.0, -1.0, 0.0]),
            ];
            if sv(v, "mode") == "heatrecovery" {
                ports.push(ref_port("ref-hpgas", "gas", &g, [w / 4.0 - 120.0, -d / 2.0 - 75.0, 200.0], [0.0, -1.0, 0.0]));
            }
            Built { w, d: d + 75.0, h: h + 80.0, ports }
        }
        "refnet" => {
            let rn = Refnet::of(v);
            if rn.l < 120.0 {
                return Err(EquipError::fit());
            }
            let l = rn.l;
            let ports = vec![
                ref_port("inlet", rn.which, &rn.s_in, rn.p(-l / 2.0, 0.0), rn.p(-1.0, 0.0)),
                ref_port("branch-a", rn.which, &rn.s_a, rn.p(l / 2.0, 0.0), rn.f),
                ref_port("branch-b", rn.which, &rn.s_b, rn.p(l / 2.0, rn.s), rn.f),
            ];
            let pts = [rn.p(-l / 2.0, 0.0), rn.p(l / 2.0, 0.0), rn.p(l / 4.0, rn.s), rn.p(l / 2.0, rn.s)];
            let span = |i: usize| -> f64 {
                let mx = pts.iter().map(|p| p[i]).fold(f64::NEG_INFINITY, f64::max);
                let mn = pts.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min);
                mx - mn + 2.0 * rn.r_in
            };
            Built { w: span(0), d: span(1), h: span(2), ports }
        }
        "fancoil" => {
            let (l, w, h) = (fv(v, "length"), fv(v, "width"), fv(v, "height"));
            let four = sv(v, "pipes") == "4-pipe";
            let zs = h / 2.0;
            let c = nps_od(sv(v, "coil")).unwrap_or(0.0);
            let hz = nps_od(sv(v, "heat")).unwrap_or(0.0);
            let s = (80.0_f64).max(3.0 * c.max(hz));
            let (sw, sh, rw, rh) = (fv(v, "supplyW"), fv(v, "supplyH"), fv(v, "returnW"), fv(v, "returnH"));
            if sw.max(rw) > w + 200.0 || sh.max(rh) + 40.0 > h || (if four { 3.0 } else { 1.0 }) * s > l / 2.0 - 20.0 || s > l / 4.0 {
                return Err(EquipError::fit());
            }
            let mut ports = vec![
                duct("supply", "supply", "out", "rect", sw, sh, [l / 2.0 + 50.0, 0.0, zs], [1.0, 0.0, 0.0]),
                duct("return", "return", "in", "rect", rw, rh, [-l / 2.0 - 50.0, 0.0, zs], [-1.0, 0.0, 0.0]),
                pipe("coil-in", sv(v, "coilSys"), "in", sv(v, "coil"), [0.0, -w / 2.0 - 75.0, 90.0], [0.0, -1.0, 0.0]),
                pipe("coil-out", sv(v, "coilSys"), "out", sv(v, "coil"), [s, -w / 2.0 - 75.0, 90.0], [0.0, -1.0, 0.0]),
            ];
            if four {
                ports.push(pipe("heat-in", "hhw", "in", sv(v, "heat"), [2.0 * s, -w / 2.0 - 75.0, 170.0], [0.0, -1.0, 0.0]));
                ports.push(pipe("heat-out", "hhw", "out", sv(v, "heat"), [3.0 * s, -w / 2.0 - 75.0, 170.0], [0.0, -1.0, 0.0]));
            }
            ports.push(pipe("drain", "cond", "out", sv(v, "drain"), [-l / 4.0, -w / 2.0 - 75.0, 30.0], [0.0, -1.0, 0.0]));
            Built { w: l + 100.0, d: w + 75.0, h, ports }
        }
        "chiller-air" => {
            let (l, w, h) = (fv(v, "length"), fv(v, "width"), fv(v, "height"));
            if l < 1500.0 || w < 1000.0 || h < 1200.0 {
                return Err(EquipError::fit());
            }
            let nps = crate::mep_plant::water_size(sv(v, "size"), "chiller-air", fv(v, "capacity"), "chw");
            let od = nps_od(&nps).unwrap_or(0.0);
            if 2.6 * od > w || 2.6 * od > h - 300.0 {
                return Err(EquipError::fit());
            }
            // water connections on the +x end: supply above return, low on the frame
            let g = (2.4 * od).max(150.0);
            let at = [l / 2.0 + 75.0, 0.0, 350.0];
            let ports = vec![
                pipe("chw-out", "chw", "out", &nps, [at[0], g / 2.0, at[2]], [1.0, 0.0, 0.0]),
                pipe("chw-in", "chw", "in", &nps, [at[0], -g / 2.0, at[2]], [1.0, 0.0, 0.0]),
            ];
            Built { w: l + 75.0, d: w, h: h + 60.0, ports }
        }
        "chiller-water" => {
            let (l, w, h) = (fv(v, "length"), fv(v, "width"), fv(v, "height"));
            if l < 1500.0 || w < 700.0 || h < 1000.0 {
                return Err(EquipError::fit());
            }
            let n_e = crate::mep_plant::water_size(sv(v, "size"), "chiller-water", fv(v, "capacity"), "chw");
            let n_c = crate::mep_plant::water_size(sv(v, "size"), "chiller-water", fv(v, "capacity"), "cdw");
            let o_e = nps_od(&n_e).unwrap_or(0.0);
            let o_c = nps_od(&n_c).unwrap_or(0.0);
            if 2.6 * o_e.max(o_c) > w || 2.6 * o_e.max(o_c) > h - 200.0 {
                return Err(EquipError::fit());
            }
            // evaporator (chilled water) on the +x end, condenser water on the -x end; supply above return on each
            let g_e = (2.4 * o_e).max(150.0);
            let g_c = (2.4 * o_c).max(150.0);
            let z_e = h * 0.35;
            let z_c = h * 0.35;
            let ports = vec![
                pipe("chw-out", "chw", "out", &n_e, [l / 2.0 + 75.0, g_e / 2.0, z_e], [1.0, 0.0, 0.0]),
                pipe("chw-in", "chw", "in", &n_e, [l / 2.0 + 75.0, -g_e / 2.0, z_e], [1.0, 0.0, 0.0]),
                pipe("cdw-in", "cdw", "in", &n_c, [-l / 2.0 - 75.0, g_c / 2.0, z_c], [-1.0, 0.0, 0.0]),
                pipe("cdw-out", "cdw", "out", &n_c, [-l / 2.0 - 75.0, -g_c / 2.0, z_c], [-1.0, 0.0, 0.0]),
            ];
            Built { w: l + 150.0, d: w, h, ports }
        }
        "heatpump-aw" => {
            let (l, w, h) = (fv(v, "length"), fv(v, "width"), fv(v, "height"));
            if l < 900.0 || w < 500.0 || h < 800.0 {
                return Err(EquipError::fit());
            }
            let nps = crate::mep_plant::water_size(sv(v, "size"), "heatpump-aw", fv(v, "capacity"), "hw");
            let od = nps_od(&nps).unwrap_or(0.0);
            let dr = nps_od(sv(v, "drain")).unwrap_or(0.0);
            if 2.6 * od > w || 2.6 * od > h - 200.0 {
                return Err(EquipError::fit());
            }
            // monobloc: only water and condensate leave it
            let g = (2.4 * od).max(120.0);
            let ports = vec![
                pipe("hw-out", sv(v, "system"), "out", &nps, [l / 2.0 + 75.0, g / 2.0, 300.0], [1.0, 0.0, 0.0]),
                pipe("hw-in", sv(v, "system"), "in", &nps, [l / 2.0 + 75.0, -g / 2.0, 300.0], [1.0, 0.0, 0.0]),
                pipe("drain", "cond", "out", sv(v, "drain"), [l / 2.0 + 75.0, 0.0, dr.max(80.0)], [1.0, 0.0, 0.0]),
            ];
            Built { w: l + 75.0, d: w, h: h + 50.0, ports }
        }
        _ => return Err(EquipError::kind()),
    })
}

/// `buildEquipment(kind, values)`: the checked values and the built outline/ports (or the refusal key).
pub fn build_equipment(kind: &str, values: &BTreeMap<String, J>) -> Result<(BTreeMap<String, J>, Built), EquipError> {
    let v = equipment_values(kind, values)?;
    let b = build(kind, &v)?;
    Ok((v, b))
}

/// Where a port of a placed piece sits, in its storey's plan mm, and the way it faces.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedPort {
    pub port: Port,
    pub at: [f64; 3],
    pub axis: [f64; 3],
}

/// `portsAt(eq)`: every port's at/axis after a rotation about Z by `rot` degrees and the placement at x, y, z (mm).
pub fn ports_at(kind: &str, values: &BTreeMap<String, J>, x: f64, y: f64, z: f64, rot: f64) -> Result<Vec<PlacedPort>, EquipError> {
    let (_, b) = build_equipment(kind, values)?;
    let a = rot * std::f64::consts::PI / 180.0;
    let (c, s) = (a.cos(), a.sin());
    let r = |q: [f64; 3]| [q[0] * c - q[1] * s, q[0] * s + q[1] * c, q[2]];
    Ok(b.ports
        .into_iter()
        .map(|p| {
            let q = r(p.at);
            let ax = r(p.axis);
            PlacedPort { port: p, at: [x + q[0], y + q[1], z + q[2]], axis: ax }
        })
        .collect())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Solid {
    Box { a: [f64; 3], b: [f64; 3] },
    Cyl { p0: [f64; 3], p1: [f64; 3], r: f64 },
}

fn bx(x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64) -> Solid {
    Solid::Box { a: [x0.min(x1), y0.min(y1), z0.min(z1)], b: [x0.max(x1), y0.max(y1), z0.max(z1)] }
}
fn cy(p0: [f64; 3], p1: [f64; 3], r: f64) -> Solid {
    Solid::Cyl { p0, p1, r }
}

fn vsub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn vadd(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn vmul(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn vcross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn vlen(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
fn vnorm(a: [f64; 3]) -> [f64; 3] {
    let l = vlen(a);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}

/// The closed solids of a kind (boxes and cylinders, mm), as `equipment.js`/`equip-more.js` draw them.
fn solids_of(kind: &str, v: &BTreeMap<String, J>) -> Vec<Solid> {
    let f = |k: &str| fv(v, k);
    match kind {
        "ahu" => {
            let (l, w, h) = (f("length"), f("width"), f("height"));
            let (sw, sh, rw, rh) = (f("supplyW"), f("supplyH"), f("returnW"), f("returnH"));
            let c = nps_od(sv(v, "coil")).unwrap_or(0.0);
            let dr = nps_od(sv(v, "drain")).unwrap_or(0.0);
            vec![
                bx(-l / 2.0, -w / 2.0, 0.0, l / 2.0, w / 2.0, h),
                bx(l / 2.0, -sw / 2.0, h - 50.0 - sh, l / 2.0 + 50.0, sw / 2.0, h - 50.0),
                bx(-l / 2.0 - 50.0, -rw / 2.0, h - 50.0 - rh, -l / 2.0, rw / 2.0, h - 50.0),
                cy([l / 4.0, -w / 2.0, 300.0], [l / 4.0, -w / 2.0 - 75.0, 300.0], c / 2.0),
                cy([l / 4.0 + 3.0 * c, -w / 2.0, 300.0], [l / 4.0 + 3.0 * c, -w / 2.0 - 75.0, 300.0], c / 2.0),
                cy([-l / 4.0, -w / 2.0, 120.0], [-l / 4.0, -w / 2.0 - 75.0, 120.0], dr / 2.0),
            ]
        }
        "fan" => {
            let (d, l) = (f("diameter"), f("length"));
            let r = d * 0.62;
            let zc = r;
            vec![
                cy([-l / 2.0, 0.0, zc], [l / 2.0, 0.0, zc], r),
                cy([-l / 2.0 - 50.0, 0.0, zc], [-l / 2.0, 0.0, zc], d / 2.0),
                cy([l / 2.0, 0.0, zc], [l / 2.0 + 50.0, 0.0, zc], d / 2.0),
                bx(-l / 6.0, r * 0.6, zc - r * 0.3, l / 6.0, r * 1.15, zc + r * 0.3),
            ]
        }
        "pump" => {
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let l = (6.0 * od).max(300.0);
            let zc = (1.6 * od).max(150.0);
            let rc = od.max(80.0);
            vec![
                bx(-l / 2.0, -rc, 0.0, l / 2.0, rc, zc - rc * 0.9),
                cy([0.0, 0.0, zc - rc * 0.9], [0.0, 0.0, zc + rc], rc),
                cy([0.0, 0.0, zc + rc], [0.0, 0.0, zc + rc + 2.5 * rc], rc * 0.7),
                cy([-l / 2.0 - 50.0, 0.0, zc], [0.0, 0.0, zc], od / 2.0),
                cy([0.0, 0.0, zc], [l / 2.0 + 50.0, 0.0, zc], od / 2.0),
            ]
        }
        "boiler" => {
            let (l, w, h) = (f("length"), f("width"), f("height"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let g = nps_od(sv(v, "gas")).unwrap_or(0.0);
            let fl = f("flue");
            vec![
                bx(-l / 2.0, -w / 2.0, 0.0, l / 2.0, w / 2.0, h),
                cy([0.0, 0.0, h], [0.0, 0.0, h + 150.0], fl / 2.0),
                cy([l / 4.0, w / 2.0, h - 200.0], [l / 4.0, w / 2.0 + 75.0, h - 200.0], od / 2.0),
                cy([l / 4.0, w / 2.0, 300.0], [l / 4.0, w / 2.0 + 75.0, 300.0], od / 2.0),
                cy([-l / 4.0, w / 2.0, 200.0], [-l / 4.0, w / 2.0 + 75.0, 200.0], g / 2.0),
            ]
        }
        "heater" => {
            let (d, h) = (f("diameter"), f("height"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let gas = sv(v, "fuel") == "gas";
            let mut out = vec![
                cy([0.0, 0.0, 0.0], [0.0, 0.0, h], d / 2.0),
                cy([-d / 4.0, 0.0, h], [-d / 4.0, 0.0, h + 75.0], od / 2.0),
                cy([d / 4.0, 0.0, h], [d / 4.0, 0.0, h + 75.0], od / 2.0),
                cy([0.0, d / 2.0, 400.0], [0.0, d / 2.0 + 75.0, 400.0], nps_od("1/2").unwrap_or(0.0) / 2.0),
            ];
            if gas {
                let g = nps_od("1/2").unwrap_or(0.0);
                out.push(cy([0.0, 0.0, h], [0.0, 0.0, h + 150.0], 50.0));
                out.push(cy([0.0, -d / 2.0, 250.0], [0.0, -d / 2.0 - 75.0, 250.0], g / 2.0));
            }
            out
        }
        "terminal" => {
            let (l, w, h) = (f("length"), f("width"), f("height"));
            let (inlet, ow, oh) = (f("inlet"), f("outW"), f("outH"));
            let zc = h / 2.0;
            vec![
                bx(-l / 2.0, -w / 2.0, 0.0, l / 2.0, w / 2.0, h),
                cy([-l / 2.0 - 200.0, 0.0, zc], [-l / 2.0, 0.0, zc], inlet / 2.0),
                bx(l / 2.0, -ow / 2.0, zc - oh / 2.0, l / 2.0 + 50.0, ow / 2.0, zc + oh / 2.0),
            ]
        }
        "diffuser" => {
            let (ff, n) = (f("face"), f("neck"));
            vec![
                bx(-ff / 2.0, -ff / 2.0, 0.0, ff / 2.0, ff / 2.0, 25.0),
                bx(-ff * 0.35, -ff * 0.35, 25.0, ff * 0.35, ff * 0.35, 60.0),
                cy([0.0, 0.0, 60.0], [0.0, 0.0, 175.0], n / 2.0),
            ]
        }
        "grille" => {
            let (fw, fh, nw, nh) = (f("faceW"), f("faceH"), f("neckW"), f("neckH"));
            vec![bx(-fw / 2.0, -fh / 2.0, 0.0, fw / 2.0, fh / 2.0, 25.0), bx(-nw / 2.0, -nh / 2.0, 25.0, nw / 2.0, nh / 2.0, 175.0)]
        }
        "tank" => {
            let (d, h) = (f("diameter"), f("height"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            vec![
                cy([0.0, 0.0, 0.0], [0.0, 0.0, h], d / 2.0),
                cy([0.0, 0.0, h], [0.0, 0.0, h + 75.0], od / 2.0),
                cy([0.0, -d / 2.0, 2.0 * od], [0.0, -d / 2.0 - 75.0, 2.0 * od], od / 2.0),
            ]
        }
        "radiator" => {
            let (l, h, depth) = (f("length"), f("height"), f("depth"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let y0 = 30.0;
            let yc = y0 + depth / 2.0;
            let zt = h - (40.0_f64).max(od);
            let zb = (40.0_f64).max(od);
            vec![
                bx(-l / 2.0, y0, 0.0, l / 2.0, y0 + depth, h),
                cy([-l / 2.0, yc, zt], [-l / 2.0 - 40.0, yc, zt], od / 2.0),
                cy([l / 2.0, yc, zb], [l / 2.0 + 40.0, yc, zb], od / 2.0),
            ]
        }
        "convector" => {
            let (l, h, depth) = (f("length"), f("height"), f("depth"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let yc = depth / 2.0;
            let zc = (od * 1.5).max(50.0);
            vec![
                bx(-l / 2.0, 0.0, 0.0, l / 2.0, depth, h),
                bx(-l / 2.0 + 40.0, depth * 0.2, h, l / 2.0 - 40.0, depth * 0.8, h + 8.0),
                cy([-l / 2.0, yc, zc], [-l / 2.0 - 40.0, yc, zc], od / 2.0),
                cy([l / 2.0, yc, zc], [l / 2.0 + 40.0, yc, zc], od / 2.0),
            ]
        }
        "diffuser_round" => {
            let (d, n) = (f("diameter"), f("neck"));
            vec![
                cy([0.0, 0.0, 0.0], [0.0, 0.0, 25.0], d / 2.0),
                cy([0.0, 0.0, 25.0], [0.0, 0.0, 60.0], d * 0.35),
                cy([0.0, 0.0, 60.0], [0.0, 0.0, 175.0], n / 2.0),
            ]
        }
        "boiler_wall" => {
            let (w, h, d) = (f("width"), f("height"), f("depth"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let g = nps_od(sv(v, "gas")).unwrap_or(0.0);
            let dw = nps_od(sv(v, "dhw")).unwrap_or(0.0);
            let fl = f("flue");
            let n = 5usize;
            let pitch = (w - 80.0) / (n as f64 - 1.0);
            let yc = (d - 40.0).min(90.0);
            let st = 75.0;
            let rr = [od, od, g, dw, dw];
            let mut out = vec![
                bx(-w / 2.0, 0.0, 0.0, w / 2.0, d, h),
                cy([0.0, (fl / 2.0 + 20.0).max(d / 2.0), h], [0.0, (fl / 2.0 + 20.0).max(d / 2.0), h + 150.0], fl / 2.0),
            ];
            for (i, &r) in rr.iter().enumerate().take(n) {
                let x = -w / 2.0 + 40.0 + i as f64 * pitch;
                out.push(cy([x, yc, 0.0], [x, yc, -st], r / 2.0));
            }
            out
        }
        "manifold" => {
            let n = sv(v, "outlets").parse::<usize>().unwrap_or(0);
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let md = nps_od(sv(v, "main")).unwrap_or(0.0);
            let pitch = f("pitch");
            let l = (n as f64 - 1.0) * pitch + 160.0;
            let (yf, yr, zb, st, rb) = (60.0, 140.0, 90.0, 60.0, 22.0);
            let mut out = vec![
                cy([-l / 2.0, yf, zb], [l / 2.0, yf, zb], rb),
                cy([-l / 2.0, yr, zb], [l / 2.0, yr, zb], rb),
                cy([-l / 2.0 - st, yf, zb], [-l / 2.0, yf, zb], md / 2.0),
                cy([-l / 2.0 - st, yr, zb], [-l / 2.0, yr, zb], md / 2.0),
            ];
            for i in 0..n {
                let x = -((n as f64 - 1.0) * pitch) / 2.0 + i as f64 * pitch;
                out.push(cy([x, yf, zb], [x, yf, -st], od / 2.0));
                out.push(cy([x, yr, zb], [x, yr, -st], od / 2.0));
            }
            out
        }
        "gas_meter" => {
            let (w, h, d) = (f("width"), f("height"), f("depth"));
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let st = 75.0;
            vec![bx(-w / 2.0, 0.0, 0.0, w / 2.0, d, h), cy([0.0, d / 2.0, h], [0.0, d / 2.0, h + st], od / 2.0)]
        }
        "split-wall" => {
            let (l, d, h) = (f("length"), f("depth"), f("height"));
            let ports = build(kind, v).map(|b| b.ports).unwrap_or_default();
            let mut out = vec![
                bx(-l / 2.0, -d / 2.0, 0.0, l / 2.0, d / 2.0, h),
                bx(-l / 2.0 + 20.0, d / 2.0 - 10.0, 20.0, l / 2.0 - 20.0, d / 2.0, 90.0),
            ];
            out.extend(ports.iter().map(|p| stub(p, 75.0)));
            out
        }
        "split-cassette" => {
            let (panel, body, h) = (f("panel"), f("body"), f("height"));
            let ports = build(kind, v).map(|b| b.ports).unwrap_or_default();
            let mut out = vec![
                bx(-panel / 2.0, -panel / 2.0, 0.0, panel / 2.0, panel / 2.0, 30.0),
                bx(-body / 2.0, -body / 2.0, 30.0, body / 2.0, body / 2.0, h),
            ];
            out.extend(ports.iter().map(|p| stub(p, 75.0)));
            out
        }
        "split-ducted" => {
            let (l, w, h) = (f("length"), f("width"), f("height"));
            let (sw, sh, rw, rh) = (f("supplyW"), f("supplyH"), f("returnW"), f("returnH"));
            let zs = h / 2.0;
            let ports = build(kind, v).map(|b| b.ports).unwrap_or_default();
            let mut out = vec![
                bx(-l / 2.0, -w / 2.0, 0.0, l / 2.0, w / 2.0, h),
                bx(l / 2.0, -sw / 2.0, zs - sh / 2.0, l / 2.0 + 50.0, sw / 2.0, zs + sh / 2.0),
                bx(-l / 2.0 - 50.0, -rw / 2.0, zs - rh / 2.0, -l / 2.0, rw / 2.0, zs + rh / 2.0),
            ];
            out.extend(ports.iter().filter(|p| p.kind == "pipe").map(|p| stub(p, 75.0)));
            out
        }
        "split-outdoor" => {
            let (w, d, h) = (f("width"), f("depth"), f("height"));
            let r = h.min(w) * 0.35;
            let ports = build(kind, v).map(|b| b.ports).unwrap_or_default();
            let mut out = vec![
                bx(-w / 2.0, -d / 2.0, 0.0, w / 2.0, d / 2.0, h),
                cy([-w / 6.0, -d / 2.0, h / 2.0], [-w / 6.0, -d / 2.0 - 20.0, h / 2.0], r),
            ];
            out.extend(ports.iter().map(|p| stub(p, 75.0)));
            out
        }
        "vrf-outdoor" => {
            let (w, d, h) = (f("width"), f("depth"), f("height"));
            let r = w.min(d) * 0.4;
            let ports = build(kind, v).map(|b| b.ports).unwrap_or_default();
            let mut out = vec![bx(-w / 2.0, -d / 2.0, 0.0, w / 2.0, d / 2.0, h), cy([0.0, 0.0, h], [0.0, 0.0, h + 80.0], r)];
            out.extend(ports.iter().map(|p| stub(p, 75.0)));
            out
        }
        "refnet" => {
            let rn = Refnet::of(v);
            let l = rn.l;
            let s = rn.s;
            vec![
                cy(rn.p(-l / 2.0, 0.0), [0.0, 0.0, 0.0], rn.r_in),
                cy([0.0, 0.0, 0.0], rn.p(l / 2.0, 0.0), rn.r_a),
                cy([0.0, 0.0, 0.0], rn.p(l / 4.0, s), rn.r_b),
                cy(rn.p(l / 4.0, s), rn.p(l / 2.0, s), rn.r_b),
            ]
        }
        "fancoil" => {
            let (l, w, h) = (f("length"), f("width"), f("height"));
            let (sw, sh, rw, rh) = (f("supplyW"), f("supplyH"), f("returnW"), f("returnH"));
            let zs = h / 2.0;
            let ports = build(kind, v).map(|b| b.ports).unwrap_or_default();
            let mut out = vec![
                bx(-l / 2.0, -w / 2.0, 0.0, l / 2.0, w / 2.0, h),
                bx(l / 2.0, -sw / 2.0, zs - sh / 2.0, l / 2.0 + 50.0, sw / 2.0, zs + sh / 2.0),
                bx(-l / 2.0 - 50.0, -rw / 2.0, zs - rh / 2.0, -l / 2.0, rw / 2.0, zs + rh / 2.0),
            ];
            out.extend(ports.iter().filter(|p| p.kind == "pipe").map(|p| stub(p, 75.0)));
            out
        }
        "chiller-air" => {
            let (l, w, h) = (f("length"), f("width"), f("height"));
            let n = (round(l / 1100.0) as usize).max(2);
            let r = (w * 0.42).min(l / n as f64 * 0.4);
            let ports = build(kind, v).map(|b| b.ports).unwrap_or_default();
            let mut out = vec![bx(-l / 2.0, -w / 2.0, 0.0, l / 2.0, w / 2.0, h)];
            for i in 0..n {
                let x = -l / 2.0 + l / n as f64 * (i as f64 + 0.5);
                out.push(cy([x, 0.0, h], [x, 0.0, h + 60.0], r));
            }
            out.extend(ports.iter().map(|p| stub(p, 75.0)));
            out
        }
        "chiller-water" => {
            let (l, w, h) = (f("length"), f("width"), f("height"));
            let ports = build(kind, v).map(|b| b.ports).unwrap_or_default();
            let mut out = vec![
                bx(-l / 2.0, -w / 2.0, 0.0, l / 2.0, w / 2.0, h * 0.55),
                bx(-l / 2.0 + 100.0, -w / 2.0 + 50.0, h * 0.55, l / 2.0 - 100.0, w / 2.0 - 50.0, h),
            ];
            out.extend(ports.iter().map(|p| stub(p, 75.0)));
            out
        }
        "heatpump-aw" => {
            let (l, w, h) = (f("length"), f("width"), f("height"));
            let r = w.min(h) * 0.4;
            let ports = build(kind, v).map(|b| b.ports).unwrap_or_default();
            let mut out = vec![bx(-l / 2.0, -w / 2.0, 0.0, l / 2.0, w / 2.0, h), cy([-l / 4.0, 0.0, h], [-l / 4.0, 0.0, h + 50.0], r)];
            out.extend(ports.iter().map(|p| stub(p, 75.0)));
            out
        }
        _ => Vec::new(),
    }
}

/// `meshOf(solids)`: closed solids to one mesh (16-sided cylinders, outward faces), positions rounded to 0.001 mm.
pub fn mesh_of(solids: &[Solid]) -> (Vec<f64>, Vec<f64>) {
    let mut p: Vec<f64> = Vec::new();
    let mut idx: Vec<f64> = Vec::new();
    let vert = |q: [f64; 3], p: &mut Vec<f64>| -> f64 {
        p.push(round(q[0] * 1000.0) / 1000.0);
        p.push(round(q[1] * 1000.0) / 1000.0);
        p.push(round(q[2] * 1000.0) / 1000.0);
        p.len() as f64 / 3.0 - 1.0
    };
    for s in solids {
        match s {
            Solid::Box { a, b } => {
                let c: Vec<f64> = [
                    [a[0], a[1], a[2]],
                    [b[0], a[1], a[2]],
                    [b[0], b[1], a[2]],
                    [a[0], b[1], a[2]],
                    [a[0], a[1], b[2]],
                    [b[0], a[1], b[2]],
                    [b[0], b[1], b[2]],
                    [a[0], b[1], b[2]],
                ]
                .iter()
                .map(|q| vert(*q, &mut p))
                .collect();
                for [x, y, z, w] in [[0, 3, 2, 1], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]] {
                    idx.extend([c[x], c[y], c[z], c[x], c[z], c[w]]);
                }
            }
            Solid::Cyl { p0, p1, r } => {
                let ax = vsub(*p1, *p0);
                let l = vlen(ax);
                let l = if l == 0.0 { 1.0 } else { l };
                let d = vmul(ax, 1.0 / l);
                let u = vnorm(if d[2].abs() < 0.9 { vcross([0.0, 0.0, 1.0], d) } else { vcross([1.0, 0.0, 0.0], d) });
                let w = vcross(d, u);
                let ring = |o: [f64; 3], p: &mut Vec<f64>| -> Vec<f64> {
                    (0..16)
                        .map(|i| {
                            let a = 2.0 * std::f64::consts::PI * i as f64 / 16.0;
                            vert(vadd(o, vadd(vmul(u, r * a.cos()), vmul(w, r * a.sin()))), p)
                        })
                        .collect()
                };
                let a_ring = ring(*p0, &mut p);
                let b_ring = ring(*p1, &mut p);
                let ca = vert(*p0, &mut p);
                let cb = vert(*p1, &mut p);
                for i in 0..16 {
                    let j = (i + 1) % 16;
                    idx.extend([
                        a_ring[i], a_ring[j], b_ring[j], a_ring[i], b_ring[j], b_ring[i], ca, a_ring[j], a_ring[i], cb, b_ring[i],
                        b_ring[j],
                    ]);
                }
            }
        }
    }
    (p, idx)
}

fn rect_entity(x0: f64, y0: f64, x1: f64, y1: f64) -> J {
    serde_json::json!({"type":"poly","layer":"0","color":null,"pts":[[x0,y0],[x1,y0],[x1,y1],[x0,y1]],"closed":true})
}
fn circle_entity(x: f64, y: f64, r: f64) -> J {
    serde_json::json!({"type":"circle","layer":"0","color":null,"x":x,"y":y,"r":r})
}

fn plan_of(kind: &str, v: &BTreeMap<String, J>) -> Vec<J> {
    let f = |k: &str| fv(v, k);
    match kind {
        "ahu" => vec![rect_entity(-f("length") / 2.0, -f("width") / 2.0, f("length") / 2.0, f("width") / 2.0)],
        "fan" => {
            let r = f("diameter") * 0.62;
            vec![rect_entity(-f("length") / 2.0 - 50.0, -r, f("length") / 2.0 + 50.0, r)]
        }
        "pump" => {
            let od = nps_od(sv(v, "size")).unwrap_or(0.0);
            let l = (6.0 * od).max(300.0);
            let rc = od.max(80.0);
            vec![rect_entity(-l / 2.0 - 50.0, -rc, l / 2.0 + 50.0, rc)]
        }
        "boiler" => vec![rect_entity(-f("length") / 2.0, -f("width") / 2.0, f("length") / 2.0, f("width") / 2.0)],
        "heater" | "tank" => vec![circle_entity(0.0, 0.0, f("diameter") / 2.0)],
        "terminal" => {
            let (l, w) = (f("length"), f("width"));
            vec![rect_entity(-l / 2.0 - 200.0, -w / 2.0, l / 2.0 + 50.0, w / 2.0)]
        }
        "diffuser" => {
            let ff = f("face");
            vec![rect_entity(-ff / 2.0, -ff / 2.0, ff / 2.0, ff / 2.0), rect_entity(-ff * 0.35, -ff * 0.35, ff * 0.35, ff * 0.35)]
        }
        "grille" => vec![
            rect_entity(-f("faceW") / 2.0, -f("faceH") / 2.0, f("faceW") / 2.0, f("faceH") / 2.0),
            rect_entity(-f("neckW") / 2.0, -f("neckH") / 2.0, f("neckW") / 2.0, f("neckH") / 2.0),
        ],
        "radiator" => vec![rect_entity(-f("length") / 2.0, 30.0, f("length") / 2.0, 30.0 + f("depth"))],
        "convector" => vec![rect_entity(-f("length") / 2.0, 0.0, f("length") / 2.0, f("depth"))],
        "diffuser_round" => vec![circle_entity(0.0, 0.0, f("diameter") / 2.0), circle_entity(0.0, 0.0, f("diameter") * 0.35)],
        "boiler_wall" | "gas_meter" => vec![rect_entity(-f("width") / 2.0, 0.0, f("width") / 2.0, f("depth"))],
        "manifold" => {
            let n = sv(v, "outlets").parse::<usize>().unwrap_or(0);
            let l = (n as f64 - 1.0) * f("pitch") + 160.0;
            vec![rect_entity(-l / 2.0 - 60.0, 0.0, l / 2.0, 180.0)]
        }
        "split-wall" => {
            let (l, d) = (f("length"), f("depth"));
            vec![
                rect_entity(-l / 2.0, -d / 2.0, l / 2.0, d / 2.0),
                line_entity(&[[-l / 2.0 + 20.0, d / 2.0 - 30.0], [l / 2.0 - 20.0, d / 2.0 - 30.0]]),
            ]
        }
        "split-cassette" => {
            let p = f("panel");
            vec![rect_entity(-p / 2.0, -p / 2.0, p / 2.0, p / 2.0), rect_entity(-p * 0.3, -p * 0.3, p * 0.3, p * 0.3)]
        }
        "split-ducted" => {
            let (l, w) = (f("length"), f("width"));
            vec![rect_entity(-l / 2.0, -w / 2.0, l / 2.0, w / 2.0)]
        }
        "split-outdoor" => {
            let (w, d, h) = (f("width"), f("depth"), f("height"));
            let r = h.min(w) * 0.35;
            vec![
                rect_entity(-w / 2.0, -d / 2.0, w / 2.0, d / 2.0),
                line_entity(&[[-w / 6.0 - r, -d / 2.0 - 20.0], [-w / 6.0 + r, -d / 2.0 - 20.0]]),
            ]
        }
        "vrf-outdoor" => {
            let (w, d) = (f("width"), f("depth"));
            let r = w.min(d) * 0.4;
            vec![rect_entity(-w / 2.0, -d / 2.0, w / 2.0, d / 2.0), circle_entity(0.0, 0.0, r)]
        }
        "refnet" => {
            let rn = Refnet::of(v);
            let l = rn.l;
            let s = rn.s;
            let r_in = rn.r_in;
            let flat = |p: [f64; 3]| [p[0], p[1]];
            let p0 = rn.p(-l / 2.0, 0.0);
            let p1 = rn.p(l / 2.0, 0.0);
            let p2 = rn.p(l / 4.0, s);
            let p3 = rn.p(l / 2.0, s);
            if rn.level && rn.o[2] == 0.0 {
                vec![line_entity(&[flat(p0), flat(p1)]), line_entity(&[[0.0, 0.0], flat(p2), flat(p3)])]
            } else if rn.level {
                vec![line_entity(&[[-l / 2.0, 0.0], [l / 2.0, 0.0]]), circle_entity(l / 4.0, 0.0, 2.0 * r_in)]
            } else {
                vec![circle_entity(0.0, 0.0, 2.0 * r_in), line_entity(&[[0.0, 0.0], flat(rn.p(0.0, s))])]
            }
        }
        "fancoil" => {
            let (l, w) = (f("length"), f("width"));
            vec![rect_entity(-l / 2.0, -w / 2.0, l / 2.0, w / 2.0), line_entity(&[[-l / 2.0, -w / 2.0], [l / 2.0, w / 2.0]])]
        }
        "chiller-air" => {
            let (l, w) = (f("length"), f("width"));
            let n = (round(l / 1100.0) as usize).max(2);
            let r = (w * 0.42).min(l / n as f64 * 0.4);
            let mut out = vec![rect_entity(-l / 2.0, -w / 2.0, l / 2.0, w / 2.0)];
            for i in 0..n {
                let x = -l / 2.0 + l / n as f64 * (i as f64 + 0.5);
                out.push(circle_entity(x, 0.0, r));
            }
            out
        }
        "chiller-water" => {
            let (l, w) = (f("length"), f("width"));
            vec![rect_entity(-l / 2.0, -w / 2.0, l / 2.0, w / 2.0), line_entity(&[[-l / 2.0, -w / 2.0], [l / 2.0, w / 2.0]])]
        }
        "heatpump-aw" => {
            let (l, w, h) = (f("length"), f("width"), f("height"));
            let r = w.min(h) * 0.4;
            vec![rect_entity(-l / 2.0, -w / 2.0, l / 2.0, w / 2.0), circle_entity(-l / 4.0, 0.0, r)]
        }
        _ => Vec::new(),
    }
}

fn ifc_name(cls: &str) -> Option<&'static str> {
    Some(match cls {
        "IFCUNITARYEQUIPMENT" => "IfcUnitaryEquipment",
        "IFCFAN" => "IfcFan",
        "IFCPUMP" => "IfcPump",
        "IFCBOILER" => "IfcBoiler",
        "IFCCHILLER" => "IfcChiller",
        "IFCAIRTERMINALBOX" => "IfcAirTerminalBox",
        "IFCAIRTERMINAL" => "IfcAirTerminal",
        "IFCTANK" => "IfcTank",
        "IFCPIPEFITTING" => "IfcPipeFitting",
        "IFCSPACEHEATER" => "IfcSpaceHeater",
        "IFCVALVE" => "IfcValve",
        _ => return None,
    })
}

fn cls_of(kind: &str) -> Option<[&'static str; 6]> {
    Some(match kind {
        "ahu" => [
            "IFCUNITARYEQUIPMENT",
            "IFCUNITARYEQUIPMENTTYPE",
            "AIRHANDLER",
            "IFCENERGYCONVERSIONDEVICE",
            "IFCUNITARYEQUIPMENTTYPE",
            "AIRHANDLER",
        ],
        "fan" => ["IFCFAN", "IFCFANTYPE", "NOTDEFINED", "IFCFLOWMOVINGDEVICE", "IFCFANTYPE", "NOTDEFINED"],
        "pump" => ["IFCPUMP", "IFCPUMPTYPE", "CIRCULATOR", "IFCFLOWMOVINGDEVICE", "IFCPUMPTYPE", "CIRCULATOR"],
        "boiler" => ["IFCBOILER", "IFCBOILERTYPE", "WATER", "IFCENERGYCONVERSIONDEVICE", "IFCBOILERTYPE", "WATER"],
        "heater" => ["IFCBOILER", "IFCBOILERTYPE", "WATER", "IFCENERGYCONVERSIONDEVICE", "IFCBOILERTYPE", "WATER"],
        "terminal" => [
            "IFCAIRTERMINALBOX",
            "IFCAIRTERMINALBOXTYPE",
            "VARIABLEFLOWPRESSUREDEPENDANT",
            "IFCFLOWCONTROLLER",
            "IFCAIRTERMINALBOXTYPE",
            "VARIABLEFLOWPRESSUREDEPENDANT",
        ],
        "diffuser" | "diffuser_round" => {
            ["IFCAIRTERMINAL", "IFCAIRTERMINALTYPE", "DIFFUSER", "IFCFLOWTERMINAL", "IFCAIRTERMINALTYPE", "DIFFUSER"]
        }
        "grille" => ["IFCAIRTERMINAL", "IFCAIRTERMINALTYPE", "GRILLE", "IFCFLOWTERMINAL", "IFCAIRTERMINALTYPE", "GRILLE"],
        "tank" => ["IFCTANK", "IFCTANKTYPE", "STORAGE", "IFCFLOWSTORAGEDEVICE", "IFCTANKTYPE", "NOTDEFINED"],
        "radiator" => {
            ["IFCSPACEHEATER", "IFCSPACEHEATERTYPE", "RADIATOR", "IFCENERGYCONVERSIONDEVICE", "IFCSPACEHEATERTYPE", "PANELRADIATOR"]
        }
        "convector" => {
            ["IFCSPACEHEATER", "IFCSPACEHEATERTYPE", "CONVECTOR", "IFCENERGYCONVERSIONDEVICE", "IFCSPACEHEATERTYPE", "CONVECTOR"]
        }
        "boiler_wall" => ["IFCBOILER", "IFCBOILERTYPE", "WATER", "IFCENERGYCONVERSIONDEVICE", "IFCBOILERTYPE", "WATER"],
        "manifold" => ["IFCPIPEFITTING", "IFCPIPEFITTINGTYPE", "JUNCTION", "IFCFLOWFITTING", "IFCPIPEFITTINGTYPE", "JUNCTION"],
        "gas_meter" => ["IFCFLOWMETER", "IFCFLOWMETERTYPE", "GASMETER", "IFCFLOWCONTROLLER", "IFCFLOWMETERTYPE", "GASMETER"],
        "split-wall" | "split-cassette" | "split-ducted" | "split-outdoor" | "vrf-outdoor" => [
            "IFCUNITARYEQUIPMENT",
            "IFCUNITARYEQUIPMENTTYPE",
            "SPLITSYSTEM",
            "IFCENERGYCONVERSIONDEVICE",
            "IFCUNITARYEQUIPMENTTYPE",
            "SPLITSYSTEM",
        ],
        "refnet" => ["IFCPIPEFITTING", "IFCPIPEFITTINGTYPE", "JUNCTION", "IFCFLOWFITTING", "IFCPIPEFITTINGTYPE", "JUNCTION"],
        "fancoil" => [
            "IFCUNITARYEQUIPMENT",
            "IFCUNITARYEQUIPMENTTYPE",
            "AIRHANDLER",
            "IFCENERGYCONVERSIONDEVICE",
            "IFCUNITARYEQUIPMENTTYPE",
            "AIRHANDLER",
        ],
        "chiller-air" => ["IFCCHILLER", "IFCCHILLERTYPE", "AIRCOOLED", "IFCENERGYCONVERSIONDEVICE", "IFCCHILLERTYPE", "AIRCOOLED"],
        "chiller-water" => ["IFCCHILLER", "IFCCHILLERTYPE", "WATERCOOLED", "IFCENERGYCONVERSIONDEVICE", "IFCCHILLERTYPE", "WATERCOOLED"],
        "heatpump-aw" => ["IFCCHILLER", "IFCCHILLERTYPE", "AIRCOOLED", "IFCENERGYCONVERSIONDEVICE", "IFCCHILLERTYPE", "AIRCOOLED"],
        _ => return None,
    })
}

fn category_of(kind: &str) -> &'static str {
    match kind {
        "heater" | "tank" | "gas_meter" => "plumbing/equipment",
        _ => "mechanical/equipment",
    }
}

/// A kind's IFC ObjectType override (`objectType` of equipment.js: a water heater, round diffuser, wall-hung boiler,
/// manifold, gas meter).
pub fn equipment_object_type(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "heater" => "Water heater",
        "diffuser_round" => "Round diffuser",
        "boiler_wall" => "Wall-hung boiler",
        "manifold" => "Manifold",
        "gas_meter" => "Gas meter",
        "split-wall" => "Split indoor unit, wall-mounted",
        "split-cassette" => "Split indoor unit, ceiling cassette",
        "split-ducted" => "Split indoor unit, ducted",
        "split-outdoor" => "Split outdoor unit",
        "vrf-outdoor" => "VRF outdoor unit",
        "refnet" => "Refnet joint",
        "fancoil" => "Fan coil unit",
        "chiller-air" => "Air-cooled chiller",
        "chiller-water" => "Water-cooled chiller",
        "heatpump-aw" => "Air-to-water heat pump",
        _ => return None,
    })
}

/// `equipmentItem(kind, values, { name })`: the LibraryCraft item (format 1, partial) with mesh body, plan entities,
/// params, source attrs and ports. `name` empty falls back to the kind.
pub fn equipment_item(kind: &str, values: &BTreeMap<String, J>, name: &str) -> Result<J, EquipError> {
    let (v, b) = build_equipment(kind, values)?;
    let cls = cls_of(kind).ok_or_else(EquipError::kind)?;
    let solids = solids_of(kind, &v);
    let (positions, indices) = mesh_of(&solids);
    let plan: Vec<J> = plan_of(kind, &v);
    let ports: Vec<J> = b
        .ports
        .iter()
        .map(|p| {
            let mut o = Map::new();
            o.insert("name".into(), J::String(p.name.clone()));
            o.insert("system".into(), J::String(p.system.clone()));
            o.insert("direction".into(), J::String(p.direction.to_string()));
            o.insert("shape".into(), J::String(p.shape.to_string()));
            o.insert("size".into(), json!(round(p.size * 1000.0) / 1000.0));
            o.insert("x".into(), json!(round(p.at[0] * 1000.0) / 1000.0));
            o.insert("y".into(), json!(round(p.at[1] * 1000.0) / 1000.0));
            o.insert("z".into(), json!(round(p.at[2] * 1000.0) / 1000.0));
            o.insert("axis".into(), json!(p.axis));
            if let Some(h) = p.h {
                o.insert("h".into(), json!(round(h * 1000.0) / 1000.0));
            }
            J::Object(o)
        })
        .collect();
    let ifc = match ifc_name(cls[0]) {
        Some(n) => json!({ "class": n, "predefined": cls[2] }),
        None => json!({ "predefined": cls[2] }),
    };
    let values_json = serde_json::to_string(&v).unwrap_or_default();
    let mut root = Map::new();
    root.insert("format".into(), J::String("cadcraft-library-item".into()));
    root.insert("format_version".into(), json!(1));
    root.insert("name".into(), J::String(if name.is_empty() { kind.to_string() } else { name.to_string() }));
    root.insert("kind".into(), J::String("equipment".into()));
    root.insert("category".into(), J::String(category_of(kind).into()));
    root.insert("description".into(), J::String(format!("Generic {kind} (CadCraft, sized by typed values; not a maker's product).")));
    root.insert("ifc".into(), ifc);
    root.insert("plan".into(), json!({ "layers": [{"name":"0"}], "entities": plan }));
    root.insert("body".into(), json!({ "type":"mesh", "positions": positions, "indices": indices }));
    root.insert("clearances".into(), J::Array(Vec::new()));
    root.insert(
        "params".into(),
        json!({
            "width": round(b.w * 1000.0) / 1000.0, "depth": round(b.d * 1000.0) / 1000.0, "height": round(b.h * 1000.0) / 1000.0
        }),
    );
    root.insert("source_attrs".into(), json!({ "CC-MEP-KIND": kind, "CC-MEP-VALUES": values_json }));
    root.insert("ports".into(), J::Array(ports));
    Ok(J::Object(root))
}

pub const EQ_PSET: &str = "CadCraft_MepEquipment";
pub const PORT_PSET: &str = "CadCraft_Port";
pub const EQ_CLASSES: [&str; 18] = [
    "IFCUNITARYEQUIPMENT",
    "IFCFAN",
    "IFCPUMP",
    "IFCBOILER",
    "IFCCHILLER",
    "IFCAIRTERMINALBOX",
    "IFCAIRTERMINAL",
    "IFCTANK",
    "IFCENERGYCONVERSIONDEVICE",
    "IFCFLOWMOVINGDEVICE",
    "IFCFLOWCONTROLLER",
    "IFCFLOWTERMINAL",
    "IFCFLOWSTORAGEDEVICE",
    "IFCPIPEFITTING",
    "IFCFLOWFITTING",
    "IFCSPACEHEATER",
    "IFCVALVE",
    "IFCFLOWMETER",
];

/// One placed equipment piece as `readEquipment` gives it (the model psets; values checked against its kind).
#[derive(Debug, Clone, PartialEq)]
pub struct ReadEquipment {
    pub id: Id,
    pub guid: String,
    pub storey: Option<Id>,
    pub kind: String,
    pub values: BTreeMap<String, J>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub rot: f64,
    pub tag: String,
}

fn ps_strp(ps: &HashMap<String, P>, key: &str) -> String {
    ps.get(key).filter(|p| p.truthy()).map(|p| p.string()).unwrap_or_default()
}

/// The pset half of `readEquipment`: one element's `CadCraft_MepEquipment` map → ReadEquipment (None when the kind is
/// unknown or its Values do not check).
pub fn equipment_from_pset(id: Id, guid: &str, storey: Option<Id>, ps: &HashMap<String, P>) -> Option<ReadEquipment> {
    let kind = ps_strp(ps, "Kind");
    if !KINDS.contains(&kind.as_str()) {
        return None;
    }
    let vals_txt = ps_strp(ps, "Values");
    let given: BTreeMap<String, J> =
        serde_json::from_str::<J>(&vals_txt).ok().and_then(|v| v.as_object().cloned()).map(|o| o.into_iter().collect()).unwrap_or_default();
    let values = equipment_values(&kind, &given).ok()?;
    let mm = |k: &str| ps.get(k).map(|p| p.number()).filter(|v| v.is_finite()).unwrap_or(0.0);
    let _ = str_num;
    Some(ReadEquipment {
        id,
        guid: guid.to_string(),
        storey,
        kind,
        values,
        x: mm("X"),
        y: mm("Y"),
        z: mm("Z"),
        rot: mm("Rotation"),
        tag: ps_strp(ps, "Tag"),
    })
}

/// `readEquipment(w)`: every equipment element with a known `CadCraft_MepEquipment.Kind` (classes in table order).
pub fn read_equipment_ifc(w: &mut W) -> R<Vec<ReadEquipment>> {
    let so = w.storey_of()?;
    let mut seen: BTreeSet<u64> = BTreeSet::new();
    let mut out: Vec<ReadEquipment> = Vec::new();
    for cls in EQ_CLASSES {
        for id in w.api.ids(cls, false) {
            if !seen.insert(id as u64) {
                continue;
            }
            let Some(ps) = w.read_pset(id, EQ_PSET)? else { continue };
            let Some(l) = w.line(id)? else { continue };
            let guid = if l.a("GlobalId").truthy() { l.a("GlobalId").val().string() } else { String::new() };
            let storey = so.get(&cc_io_ifc::model::id_key(id)).copied();
            if let Some(e) = equipment_from_pset(id, &guid, storey, &ps) {
                out.push(e);
            }
        }
    }
    Ok(out)
}

/// One `equipmentSchedule` row: placed pieces grouped by kind + values, with the built outline/port count and ids.
#[derive(Debug, Clone, PartialEq)]
pub struct EquipmentScheduleRow {
    pub kind: String,
    pub values: BTreeMap<String, J>,
    pub w: f64,
    pub d: f64,
    pub h: f64,
    pub ports: usize,
    pub n: usize,
    pub ids: Vec<Id>,
}

/// `equipmentSchedule(w)`: group placed equipment by kind and values JSON; sort by kind then values JSON (locale order).
pub fn equipment_schedule(equipment: &[ReadEquipment]) -> Vec<EquipmentScheduleRow> {
    let mut rows: Vec<(String, EquipmentScheduleRow)> = Vec::new();
    for e in equipment {
        let key = format!("{}|{}", e.kind, serde_json::to_string(&e.values).unwrap_or_default());
        if let Some((_, r)) = rows.iter_mut().find(|(k, _)| *k == key) {
            r.n += 1;
            r.ids.push(e.id);
            continue;
        }
        let built = build_equipment(&e.kind, &e.values).map(|(_, b)| b).ok();
        let (w, d, h, ports) = built.map(|b| (b.w, b.d, b.h, b.ports.len())).unwrap_or((0.0, 0.0, 0.0, 0));
        rows.push((key, EquipmentScheduleRow { kind: e.kind.clone(), values: e.values.clone(), w, d, h, ports, n: 1, ids: vec![e.id] }));
    }
    let mut out: Vec<EquipmentScheduleRow> = rows.into_iter().map(|(_, r)| r).collect();
    out.sort_by(|a, b| {
        locale_cmp(&a.kind, &b.kind).then_with(|| {
            locale_cmp(&serde_json::to_string(&a.values).unwrap_or_default(), &serde_json::to_string(&b.values).unwrap_or_default())
        })
    });
    out
}

/// `equipmentSchedule(w)` on the model writer.
pub fn equipment_schedule_ifc(w: &mut W) -> R<Vec<EquipmentScheduleRow>> {
    let eq = read_equipment_ifc(w)?;
    Ok(equipment_schedule(&eq))
}

pub fn kind_of_system(system: &str) -> Option<&'static str> {
    if DUCT_SYSTEMS.contains(&system) {
        Some("duct")
    } else if PIPE_SYSTEMS.contains(&system) {
        Some("pipe")
    } else {
        None
    }
}

/// The IFC system enumeration for a kind + our system key (`sysType` of equipment.js).
pub fn system_type(kind: &str, system: &str) -> &'static str {
    if kind == "duct" {
        match system {
            "supply" => "AIRCONDITIONING",
            "return" | "outside" => "VENTILATION",
            "exhaust" => "EXHAUST",
            "tray" | "conduit" => "ELECTRICAL",
            _ => "NOTDEFINED",
        }
    } else {
        match system {
            "cw" => "DOMESTICCOLDWATER",
            "hw" | "hwr" => "DOMESTICHOTWATER",
            "san" => "SEWAGE",
            "vent" => "VENT",
            "storm" => "STORMWATER",
            "chw" => "CHILLEDWATER",
            "hhw" => "HEATING",
            "gas" => "GAS",
            "fire" => "FIREPROTECTION",
            "refl" | "refg" => "REFRIGERATION",
            "cond" => "DRAINAGE",
            "cdw" => "CONDENSERWATER",
            _ => "NOTDEFINED",
        }
    }
}

/// A port to write on an element (the LibraryCraft/ports shape): at/x/y/z mm, axis, optional label.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PortWrite {
    pub name: String,
    /// "pipe" | "duct" | "" (inferred from the system)
    pub kind: Option<String>,
    pub system: String,
    /// "in" | "out" | "both" | ""
    pub direction: String,
    /// "round" | "rect" | "oval" | ""
    pub shape: String,
    pub size: f64,
    pub h: Option<f64>,
    pub nominal: Option<String>,
    pub at: Option<[f64; 3]>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub axis: Option<[f64; 3]>,
    pub label: Option<String>,
}

fn vnorm3(a: [f64; 3]) -> [f64; 3] {
    let l = a[0].hypot(a[1]).hypot(a[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    [a[0] / l, a[1] / l, a[2] / l]
}
fn vcross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `writePorts(w, elementId, ports, { label })`: each port becomes an IfcDistributionPort under the element's own
/// placement (nested in IFC4; IfcRelConnectsPortToElement in IFC2X3) with its `CadCraft_Port` set. Returns (id, name).
pub fn write_ports(w: &mut W, element_id: Id, ports: &[PortWrite], label: &str) -> Result<Vec<(Id, String)>, String> {
    let Some(el) = w.line(element_id).map_err(|e| e.0)? else { return Err("mep.eq.err.noplace".into()) };
    let Some(lp) = el.a("ObjectPlacement").href() else { return Err("mep.eq.err.noplace".into()) };
    let mut made: Vec<(Id, String)> = Vec::new();
    for p in ports {
        let at = p.at.unwrap_or([p.x, p.y, p.z]);
        if at.iter().any(|v| !v.is_finite()) {
            return Err("mep.eq.err.port".into());
        }
        let ax = vnorm3(p.axis.unwrap_or([1.0, 0.0, 0.0]));
        let kind = p.kind.clone().filter(|k| !k.is_empty()).or_else(|| kind_of_system(&p.system).map(str::to_string));
        let xdir = if ax[2].abs() < 0.9 { vnorm3(vcross3([0.0, 0.0, 1.0], ax)) } else { [1.0, 0.0, 0.0] };
        let frame = w.axis_frame(at, ax, xdir).map_err(|e| e.0)?;
        let plp = w.make("IFCLOCALPLACEMENT", vec![JV::H(lp), JV::H(frame)]).map_err(|e| e.0)?;
        let flow = match p.direction.as_str() {
            "in" => "SINK",
            "out" => "SOURCE",
            "both" => "SOURCEANDSINK",
            _ => "NOTDEFINED",
        };
        let name = if p.label.as_deref().is_some_and(|s| !s.is_empty()) {
            p.label.clone().unwrap_or_default()
        } else if !p.name.is_empty() {
            p.name.clone()
        } else {
            label.to_string()
        };
        let name_l = w.l(&name);
        let g = w.guid();
        let oh = w.owner_history();
        let kind_enum = if kind.as_deref() == Some("duct") {
            "DUCT"
        } else if kind.as_deref() == Some("pipe") {
            "PIPE"
        } else {
            "NOTDEFINED"
        };
        let sys_enum = match &kind {
            Some(k) => system_type(k, &p.system),
            None => "NOTDEFINED",
        };
        let pid = if w.v4 {
            w.make(
                "IFCDISTRIBUTIONPORT",
                vec![g, oh, name_l, JV::Null, JV::Null, JV::H(plp), JV::Null, JV::e(flow), JV::e(kind_enum), JV::e(sys_enum)],
            )
            .map_err(|e| e.0)?
        } else {
            w.make("IFCDISTRIBUTIONPORT", vec![g, oh, name_l, JV::Null, JV::Null, JV::H(plp), JV::Null, JV::e(flow)]).map_err(|e| e.0)?
        };
        if !w.v4 {
            let g2 = w.guid();
            let oh2 = w.owner_history();
            w.make("IFCRELCONNECTSPORTTOELEMENT", vec![g2, oh2, JV::Null, JV::Null, JV::H(pid), JV::H(element_id)]).map_err(|e| e.0)?;
        }
        let shape = if p.shape.is_empty() { "round" } else { p.shape.as_str() };
        let lenm = |v: f64| round(w.u(v) * 1e6) / 1e6;
        let height = if shape == "round" { p.size } else { p.h.unwrap_or(0.0) };
        let rows: Vec<(String, String, P)> = vec![
            ("PortName".into(), "IFCLABEL".into(), P::s(&p.name)),
            ("Kind".into(), "IFCLABEL".into(), P::s(kind.as_deref().unwrap_or(""))),
            ("System".into(), "IFCLABEL".into(), P::s(&p.system)),
            ("Shape".into(), "IFCLABEL".into(), P::s(shape)),
            ("Width".into(), "IFCLENGTHMEASURE".into(), P::Num(lenm(p.size))),
            ("Height".into(), "IFCLENGTHMEASURE".into(), P::Num(lenm(height))),
            ("NominalSize".into(), "IFCLABEL".into(), P::s(p.nominal.as_deref().unwrap_or(""))),
            ("Direction".into(), "IFCLABEL".into(), P::s(&p.direction)),
        ];
        w.upsert_pset(pid, PORT_PSET, &rows).map_err(|e| e.0)?;
        made.push((pid, p.name.clone()));
    }
    if w.v4 && !made.is_empty() {
        let g = w.guid();
        let oh = w.owner_history();
        w.make("IFCRELNESTS", vec![g, oh, JV::Null, JV::Null, JV::H(element_id), JV::L(made.iter().map(|(id, _)| JV::H(*id)).collect())])
            .map_err(|e| e.0)?;
    }
    Ok(made)
}

/// `portsOfElement(w, id)`: the ports nested in (IFC4) or connected to (IFC2X3) the element.
pub fn ports_of_element(w: &mut W, id: Id) -> R<Vec<Id>> {
    let mut out: Vec<Id> = Vec::new();
    for rid in w.api.ids("IFCRELNESTS", false) {
        if let Some(r) = w.line(rid)?
            && r.a("RelatingObject").href() == Some(id)
        {
            out.extend(r.a("RelatedObjects").hrefs());
        }
    }
    for rid in w.api.ids("IFCRELCONNECTSPORTTOELEMENT", false) {
        if let Some(r) = w.line(rid)?
            && r.a("RelatedElement").href() == Some(id)
            && let Some(pid) = r.a("RelatingPort").href()
        {
            out.push(pid);
        }
    }
    Ok(out)
}

/// The type class pair (occurrence/type class names) for a kind: [IFC4 occurrence, IFC4 type, pre, IFC2X3 occurrence, IFC2X3 type, pre].
pub fn equipment_classes(kind: &str) -> Option<[&'static str; 6]> {
    cls_of(kind)
}

/// `typeFor`'s shared key: kind + ':' + values JSON.
pub fn equipment_type_key(kind: &str, values: &BTreeMap<String, J>) -> String {
    format!("{kind}:{}", serde_json::to_string(values).unwrap_or_default())
}

/// `typeFor`: the type for a kind + values (shared by every placement of the same values, found by the pset's Key);
/// made with the type class, a generic name/description, `PredefinedType` and the `CadCraft_MepEquipment` Key/Kind set.
pub fn ensure_equipment_type(w: &mut W, kind: &str, values: &BTreeMap<String, J>, name: &str) -> R<Option<Id>> {
    let Some(cls) = cls_of(kind) else { return Ok(None) };
    let key = equipment_type_key(kind, values);
    let tcls = if w.v4 { cls[1] } else { cls[4] };
    let pre = if w.v4 { cls[2] } else { cls[5] };
    for x in w.api.ids(tcls, false) {
        if let Some(ps) = w.read_pset(x, EQ_PSET)?
            && ps.get("Key").map(|p| p.string()).as_deref() == Some(key.as_str())
        {
            return Ok(Some(x));
        }
    }
    let g = w.guid();
    let oh = w.owner_history();
    let nm = w.l(name);
    let desc = w.x("Generic equipment, sized by typed values (CadCraft).");
    let id = w.make(tcls, vec![g, oh, nm, desc, JV::Null, JV::Null, JV::Null, JV::Null, JV::Null, JV::e(pre)])?;
    w.upsert_pset(id, EQ_PSET, &[("Key".into(), "IFCTEXT".into(), P::s(&key)), ("Kind".into(), "IFCLABEL".into(), P::s(kind))])?;
    Ok(Some(id))
}

/// `dropUnusedTypes`: our equipment types nothing uses any more are dropped (application of IfcRelDefinesByType).
pub fn drop_unused_types(w: &mut W) -> R<Vec<Id>> {
    let mut used: BTreeSet<u64> = BTreeSet::new();
    for rid in w.api.ids("IFCRELDEFINESBYTYPE", false) {
        if let Some(r) = w.line(rid)?
            && !r.a("RelatedObjects").hrefs().is_empty()
            && let Some(t) = r.a("RelatingType").href()
        {
            used.insert(t as u64);
        }
    }
    let mut gone: Vec<Id> = Vec::new();
    for kind in KINDS {
        let Some(cls) = cls_of(kind) else { continue };
        for tcls in [cls[1], cls[4]] {
            for x in w.api.ids(tcls, false) {
                if !used.contains(&(x as u64)) && !gone.contains(&x) && w.read_pset(x, EQ_PSET)?.is_some() {
                    gone.push(x);
                }
            }
        }
    }
    if !gone.is_empty() {
        w.drop_product(&gone)?;
    }
    Ok(gone)
}

/// `EQUIPMENT[kind].psets?.(values, w)`: the pack's own property sets (plant units and the VRF unit's), in the
/// shape `plant_sets` returns. `u_mm` = millimetres in one file unit, as `w.unit_mm`.
pub fn equipment_pack_sets(kind: &str, values: &BTreeMap<String, J>, u_mm: f64) -> Vec<(&'static str, Vec<crate::mep_plant::PsetRow>)> {
    match kind {
        "chiller-air" | "chiller-water" | "heatpump-aw" => match crate::mep_plant::plant_info(kind, values) {
            Some(info) => crate::mep_plant::plant_sets(&info.to_sets_info(), u_mm, true),
            None => Vec::new(),
        },
        "vrf-outdoor" => {
            let mode = match sv(values, "mode") {
                "cooling" => "Cooling only",
                "heatrecovery" => "Heat recovery",
                _ => "Heat pump",
            };
            let info = crate::mep_plant::PlantSetsInfo {
                mode: mode.to_string(),
                kw: fv(values, "capacity"),
                basis: "Cooling".to_string(),
                supply: None,
                input_kw: None,
                flows: None,
                clear: None,
            };
            crate::mep_plant::plant_sets(&info, u_mm, false)
        }
        _ => Vec::new(),
    }
}

/// `EQUIPMENT[kind].info?.(values)`: what a plant piece says about itself (None for any other kind).
pub fn equipment_info(kind: &str, values: &BTreeMap<String, J>) -> Option<crate::mep_plant::PlantInfo> {
    crate::mep_plant::plant_info(kind, values)
}

/// `writeSets`'s `CadCraft_MepEquipment` rows: Kind, Values JSON, X/Y/Z (mm), Rotation, Tag, Generic.
pub fn write_equipment_pset(w: &mut W, id: Id, e: &ReadEquipment, generic: bool) -> R<Id> {
    let values = serde_json::to_string(&e.values).unwrap_or_default();
    let r = |v: f64| round(v * 1000.0) / 1000.0;
    let rows: Vec<(String, String, P)> = vec![
        ("Kind".into(), "IFCLABEL".into(), P::s(&e.kind)),
        ("Values".into(), "IFCTEXT".into(), P::s(&values)),
        ("X".into(), "IFCLENGTHMEASURE".into(), P::Num(r(e.x))),
        ("Y".into(), "IFCLENGTHMEASURE".into(), P::Num(r(e.y))),
        ("Z".into(), "IFCLENGTHMEASURE".into(), P::Num(r(e.z))),
        ("Rotation".into(), "IFCPLANEANGLEMEASURE".into(), P::Num(round(e.rot * 1e6) / 1e6)),
        ("Tag".into(), "IFCLABEL".into(), P::s(&e.tag)),
        ("Generic".into(), "IFCBOOLEAN".into(), P::Bool(generic)),
    ];
    let rid = w.upsert_pset(id, EQ_PSET, &rows)?;
    // the pack's own sets (plant units: CadCraft_HvacPlant and Pset_ChillerTypeCommon; the VRF unit: CadCraft_HvacPlant)
    for (set, prows) in equipment_pack_sets(&e.kind, &e.values, w.unit_mm) {
        let rr: Vec<(String, String, P)> = prows
            .into_iter()
            .map(|r| {
                (
                    r.name.to_string(),
                    r.ty.to_string(),
                    match r.value {
                        crate::mep_plant::PlantVal::S(s) => P::s(&s),
                        crate::mep_plant::PlantVal::N(n) => P::Num(n),
                    },
                )
            })
            .collect();
        w.upsert_pset(id, set, &rr)?;
    }
    Ok(rid)
}

/// `removeEquipment(guids)`: drops the matching equipment elements and their ports, then unused equipment types.
/// (The caller's regenMep on the affected storeys is the model-side half.) Returns the dropped element ids.
pub fn remove_equipment(w: &mut W, guids: &[String]) -> R<Vec<Id>> {
    let eqs = read_equipment_ifc(w)?;
    let mut removed: Vec<Id> = Vec::new();
    for e in eqs {
        if !guids.contains(&e.guid) {
            continue;
        }
        let mut port_ids = ports_of_element(w, e.id)?;
        port_ids.insert(0, e.id);
        w.drop_product(&port_ids)?;
        removed.push(e.id);
    }
    drop_unused_types(w)?;
    Ok(removed)
}

/// A CSV-safe summary of a built piece's ports (name, kind, system, direction, shape, size, h, at, axis) for tests/schedules.
pub fn port_json(p: &Port) -> J {
    serde_json::json!({
        "name": p.name, "kind": p.kind, "system": p.system, "direction": p.direction, "shape": p.shape,
        "size": p.size, "h": p.h, "nominal": p.nominal, "at": p.at, "axis": p.axis
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(kind: &str, pairs: &[(&str, J)]) -> BTreeMap<String, J> {
        let mut m = equipment_defaults(kind).unwrap();
        for (k, v) in pairs {
            m.insert((*k).to_string(), v.clone());
        }
        m
    }

    #[test]
    fn catalogue_values_build_and_ports() {
        assert_eq!(KINDS.len(), 25);
        assert_eq!(nps_od("2"), Some(2.375 * IN));
        assert_eq!(nps_od("nope"), None);
        assert_eq!(equipment_defaults("nope"), None);
        let d = equipment_defaults("ahu").unwrap();
        assert_eq!(d.get("length").and_then(J::as_f64), Some(2400.0));
        assert_eq!(d.get("coil").and_then(J::as_str), Some("1-1/2"));
        let e = equipment_values("nope", &BTreeMap::new()).unwrap_err();
        assert_eq!(e, EquipError { key: "mep.eq.err.kind", what: None });
        let mut bad = with("pump", &[]);
        bad.insert("size".into(), J::String("99".into()));
        assert_eq!(equipment_values("pump", &bad).unwrap_err(), EquipError { key: "mep.eq.err.value", what: Some("size") });
        let mut bad = with("pump", &[]);
        bad.insert("system".into(), J::String("duct".into()));
        assert_eq!(equipment_values("pump", &bad).unwrap_err().what, Some("system"));
        let mut bad = with("manifold", &[]);
        bad.insert("outlets".into(), J::String("13".into()));
        assert_eq!(equipment_values("manifold", &bad).unwrap_err().what, Some("outlets"));
        let mut fit = with("ahu", &[]);
        fit.insert("supplyH".into(), serde_json::json!(1500));
        assert_eq!(build_equipment("ahu", &fit).unwrap_err(), EquipError { key: "mep.eq.err.fit", what: None });

        let (_, ahu) = build_equipment("ahu", &equipment_defaults("ahu").unwrap()).unwrap();
        assert_eq!((ahu.w, ahu.d, ahu.h, ahu.ports.len()), (2400.0, 1200.0, 1500.0, 5));
        assert_eq!(ahu.ports[0].name, "supply");
        assert_eq!((ahu.ports[0].shape, ahu.ports[0].size, ahu.ports[0].h), ("rect", 600.0, Some(400.0)));
        assert_eq!(ahu.ports[2].nominal.as_deref(), Some("1-1/2"));
        let (_, rad) = build_equipment("radiator", &equipment_defaults("radiator").unwrap()).unwrap();
        assert_eq!((rad.w, rad.d, rad.h, rad.ports.len()), (1080.0, 130.0, 600.0, 2));
        let (_, man) = build_equipment("manifold", &equipment_defaults("manifold").unwrap()).unwrap();
        assert_eq!(man.ports.len(), 2 + 4 + 4);
        assert_eq!(man.ports[2].name, "flow-1");
        assert_eq!(man.ports[6].name, "return-1");

        let vals = equipment_defaults("fan").unwrap();
        let p = ports_at("fan", &vals, 1000.0, 2000.0, 300.0, 90.0).unwrap();
        assert_eq!(p.len(), 2);
        assert!((p[0].at[0] - 1000.0).abs() < 1e-9 && (p[0].at[1] - (2000.0 - 350.0)).abs() < 1e-9);
        assert!((p[0].axis[0] - 0.0).abs() < 1e-9 && (p[0].axis[1] + 1.0).abs() < 1e-9);
        let j = port_json(&p[0].port);
        assert_eq!(j.get("name").and_then(J::as_str), Some("in"));
    }
    #[test]
    fn equipment_item_mesh_and_ports() {
        let ahu = equipment_item("ahu", &equipment_defaults("ahu").unwrap(), "").unwrap();
        assert_eq!(ahu.get("format").and_then(J::as_str), Some("cadcraft-library-item"));
        assert_eq!(ahu.get("kind").and_then(J::as_str), Some("equipment"));
        assert_eq!(ahu.get("category").and_then(J::as_str), Some("mechanical/equipment"));
        assert_eq!(ahu.get("ifc").and_then(|v| v.get("class")).and_then(J::as_str), Some("IfcUnitaryEquipment"));
        assert_eq!(ahu.get("ifc").and_then(|v| v.get("predefined")).and_then(J::as_str), Some("AIRHANDLER"));
        assert_eq!(ahu.get("params").and_then(|v| v.get("width")).and_then(J::as_f64), Some(2400.0));
        assert_eq!(ahu.get("plan").and_then(|v| v.get("entities")).and_then(J::as_array).map(Vec::len), Some(1));
        let body = ahu.get("body").unwrap();
        assert_eq!(body.get("positions").and_then(J::as_array).map(Vec::len), Some(126 * 3));
        assert_eq!(body.get("indices").and_then(J::as_array).map(Vec::len), Some(684));
        assert_eq!(ahu.get("ports").and_then(J::as_array).map(Vec::len), Some(5));
        assert_eq!(ahu.get("ports").and_then(|v| v.get(0)).and_then(|p| p.get("name")).and_then(J::as_str), Some("supply"));
        let vals: J =
            serde_json::from_str(ahu.get("source_attrs").and_then(|v| v.get("CC-MEP-VALUES")).and_then(J::as_str).unwrap()).unwrap();
        assert_eq!(vals.get("length").and_then(J::as_f64), Some(2400.0));
        let fan = equipment_item("fan", &equipment_defaults("fan").unwrap(), "Fan 1").unwrap();
        assert_eq!(fan.get("name").and_then(J::as_str), Some("Fan 1"));
        let fbody = fan.get("body").unwrap();
        assert_eq!(fbody.get("positions").and_then(J::as_array).map(Vec::len), Some(110 * 3));
        assert_eq!(fbody.get("indices").and_then(J::as_array).map(Vec::len), Some(612));
        let rad = equipment_item("radiator", &equipment_defaults("radiator").unwrap(), "").unwrap();
        assert_eq!(rad.get("ifc").and_then(|v| v.get("class")).and_then(J::as_str), Some("IfcSpaceHeater"));
        assert_eq!(rad.get("ports").and_then(|v| v.get(0)).and_then(|p| p.get("name")).and_then(J::as_str), Some("flow"));
        let man = equipment_item("manifold", &equipment_defaults("manifold").unwrap(), "").unwrap();
        assert_eq!(man.get("ifc").and_then(|v| v.get("class")).and_then(J::as_str), Some("IfcPipeFitting"));
    }
    #[test]
    fn equipment_pset_read_and_schedule() {
        use crate::draw::editor::Editor;
        use crate::wapi::Api;
        use std::sync::Arc;
        let mut ps: HashMap<String, P> = HashMap::new();
        ps.insert("Kind".into(), P::s("pump"));
        ps.insert("Values".into(), P::s("{\"size\":\"2\",\"system\":\"chw\"}"));
        ps.insert("X".into(), P::Num(1000.0));
        ps.insert("Y".into(), P::Num(2000.0));
        ps.insert("Z".into(), P::Num(0.0));
        ps.insert("Rotation".into(), P::Num(90.0));
        ps.insert("Tag".into(), P::s("P1"));
        let e = equipment_from_pset(5.0, "g1", Some(2.0), &ps).unwrap();
        assert_eq!((e.kind.as_str(), e.x, e.y, e.rot, e.tag.as_str()), ("pump", 1000.0, 2000.0, 90.0, "P1"));
        assert_eq!(e.values.get("size").and_then(J::as_str), Some("2"));
        ps.insert("Kind".into(), P::s("unknown"));
        assert!(equipment_from_pset(5.0, "g", None, &ps).is_none());
        ps.insert("Kind".into(), P::s("pump"));
        ps.insert("Values".into(), P::s("{\"size\":\"99\"}"));
        assert!(equipment_from_pset(5.0, "g", None, &ps).is_none());

        let mk = |id: f64, kind: &str, vals: J| ReadEquipment {
            id,
            guid: format!("g{id}"),
            storey: Some(2.0),
            kind: kind.into(),
            values: serde_json::from_value::<J>(vals).unwrap().as_object().unwrap().clone().into_iter().collect(),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            rot: 0.0,
            tag: String::new(),
        };
        let eqs = vec![
            mk(1.0, "pump", json!({"size":"2","system":"chw"})),
            mk(2.0, "fan", json!({"diameter":400,"length":600,"system":"exhaust"})),
            mk(3.0, "pump", json!({"size":"2","system":"chw"})),
        ];
        let sch = equipment_schedule(&eqs);
        assert_eq!(sch.len(), 2);
        assert_eq!((sch[0].kind.as_str(), sch[0].n, sch[0].ports), ("fan", 1, 2));
        assert_eq!((sch[1].kind.as_str(), sch[1].n, sch[1].ports), ("pump", 2, 2));
        assert!((sch[1].w - ((nps_od("2").unwrap() * 6.0).max(300.0) + 100.0)).abs() < 1e-9);
        assert_eq!(sch[1].ids, vec![1.0, 3.0]);
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            assert!(read_equipment_ifc(&mut w).unwrap().is_empty());
            assert!(equipment_schedule_ifc(&mut w).unwrap().is_empty());
        }
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
    #[test]
    fn write_ports_and_read_back_on_the_house() {
        use crate::draw::editor::Editor;
        use crate::wapi::Api;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        let wall = w.api.ids("IFCWALL", false)[0];
        let ports = vec![
            PortWrite {
                name: "supply".into(),
                kind: None,
                system: "supply".into(),
                direction: "out".into(),
                shape: "rect".into(),
                size: 400.0,
                h: Some(300.0),
                nominal: None,
                at: Some([100.0, 200.0, 300.0]),
                x: 0.0,
                y: 0.0,
                z: 0.0,
                axis: Some([1.0, 0.0, 0.0]),
                label: None,
            },
            PortWrite {
                name: "coil".into(),
                kind: Some("pipe".into()),
                system: "chw".into(),
                direction: "in".into(),
                shape: "round".into(),
                size: 48.26,
                h: None,
                nominal: Some("1-1/2".into()),
                at: None,
                x: 500.0,
                y: 0.0,
                z: 300.0,
                axis: Some([0.0, -1.0, 0.0]),
                label: None,
            },
        ];
        w.begin();
        let made = write_ports(&mut w, wall, &ports, "Port").unwrap();
        assert_eq!(made.len(), 2);
        assert_eq!(made[0].1, "supply");
        let nested = ports_of_element(&mut w, wall).unwrap();
        assert_eq!(nested.len(), 2);
        assert!(nested.contains(&made[0].0) && nested.contains(&made[1].0));
        let ps = w.read_pset(made[0].0, PORT_PSET).unwrap().unwrap();
        assert_eq!(ps.get("Kind").map(|p| p.string()).as_deref(), Some("duct"));
        assert_eq!(ps.get("System").map(|p| p.string()).as_deref(), Some("supply"));
        assert_eq!(ps.get("Shape").map(|p| p.string()).as_deref(), Some("rect"));
        let hv = ps.get("Height").map(|p| p.number()).unwrap_or(0.0);
        assert!((hv - 300.0).abs() < 1e-9, "height {hv}");
        let ps2 = w.read_pset(made[1].0, PORT_PSET).unwrap().unwrap();
        assert_eq!(ps2.get("NominalSize").map(|p| p.string()).as_deref(), Some("1-1/2"));
        let line = w.line(made[0].0).unwrap().unwrap();
        assert_eq!(line.a("FlowDirection").val().string(), "SOURCE");
        assert_eq!(line.a("PredefinedType").val().string(), "DUCT");
        assert_eq!(line.a("SystemType").val().string(), "AIRCONDITIONING");
        assert_eq!(system_type("pipe", "chw"), "CHILLEDWATER");
        assert_eq!(system_type("duct", "exhaust"), "EXHAUST");
        assert_eq!(system_type("pipe", "other"), "NOTDEFINED");
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
    #[test]
    fn type_sharing_sets_and_remove_equipment() {
        use crate::draw::editor::Editor;
        use crate::wapi::Api;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let vals = equipment_defaults("pump").unwrap();
        let t1 = ensure_equipment_type(&mut w, "pump", &vals, "Pump").unwrap().unwrap();
        let t2 = ensure_equipment_type(&mut w, "pump", &vals, "Pump").unwrap().unwrap();
        assert_eq!(t1, t2, "same kind+values shares a type");
        let cls = equipment_classes("pump").unwrap();
        assert_eq!(cls[0], "IFCPUMP");
        assert_eq!(cls[2], "CIRCULATOR");
        let key = equipment_type_key("pump", &vals);
        let ps = w.read_pset(t1, EQ_PSET).unwrap().unwrap();
        assert_eq!(ps.get("Key").map(|p| p.string()), Some(key));
        let wall = w.api.ids("IFCWALL", false)[0];
        let e = ReadEquipment {
            id: wall,
            guid: "g".into(),
            storey: Some(2.0),
            kind: "pump".into(),
            values: vals.clone(),
            x: 1000.0,
            y: 2000.0,
            z: 0.0,
            rot: 90.0,
            tag: "P1".into(),
        };
        write_equipment_pset(&mut w, wall, &e, true).unwrap();
        let ps = w.read_pset(wall, EQ_PSET).unwrap().unwrap();
        assert_eq!(ps.get("Values").map(|p| p.string()), Some(serde_json::to_string(&vals).unwrap()));
        let read = equipment_from_pset(wall, "g", Some(2.0), &ps).unwrap();
        assert_eq!((read.kind.as_str(), read.tag.as_str(), read.rot), ("pump", "P1", 90.0));
        assert!((read.x - 1000.0).abs() < 1e-6, "x {}", read.x);
        let gone = drop_unused_types(&mut w).unwrap();
        assert!(gone.contains(&t1));
        assert!(w.line(t1).unwrap().is_none());
        assert!(remove_equipment(&mut w, &[]).unwrap().is_empty());
        let _ = Api::open(Arc::from(vec![].into_boxed_slice()), 1);
    }
    #[test]
    fn place_equipment_writes_occurrence_body_sets_and_ports() {
        use crate::draw::editor::Editor;
        use crate::draw::place::Placer;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let storey = ed.api.ids("IFCBUILDINGSTOREY", false)[0];
        let storey_guid = ed.api.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let spec = serde_json::json!({
            "kind": "ahu", "storey": storey_guid, "x": 1000, "y": 2000, "z": 0, "rot": 0, "tag": "AHU-1",
            "values": {"length": 2400, "width": 1200, "height": 1500, "supplyW": 600, "supplyH": 400, "returnW": 600, "returnH": 400, "coil": "1-1/2", "coilSys": "chw", "drain": "1"}
        });
        let mut pl = Placer::new(&mut ed.api).unwrap();
        let placed = pl.place_equipment_item(&spec).unwrap();
        assert!(placed.id > 0.0 && placed.type_id > 0.0);
        let mut w = W::new(&mut ed.api).unwrap();
        let line = w.line(placed.id).unwrap().unwrap();
        assert_eq!(line.class.to_uppercase(), "IFCUNITARYEQUIPMENT");
        assert_eq!(line.a("PredefinedType").val().string(), "AIRHANDLER");
        assert_eq!(line.a("Tag").val().string(), "AHU-1");
        assert!(line.a("Representation").truthy());
        let ps = w.read_pset(placed.id, EQ_PSET).unwrap().unwrap();
        assert_eq!(ps.get("Kind").map(|p| p.string()).as_deref(), Some("ahu"));
        assert_eq!(ps.get("Generic").map(|p| p.string()).as_deref(), Some("true"));
        let lib = w.read_pset(placed.id, "CadCraft_LibraryItem").unwrap().unwrap();
        assert_eq!(lib.get("Library").map(|p| p.string()).as_deref(), Some("cadcraft-generic"));
        let eqp = w.read_pset(placed.id, "CadCraft_Equipment").unwrap().unwrap();
        assert_eq!(eqp.get("Name").map(|p| p.string()).as_deref(), Some("ahu"));
        let ports = ports_of_element(&mut w, placed.id).unwrap();
        assert_eq!(ports.len(), 5);
        let first = w.line(ports[0]).unwrap().unwrap();
        assert_eq!(first.a("PredefinedType").val().string(), "DUCT");
        assert_eq!(first.a("FlowDirection").val().string(), "SOURCE");
    }
    #[test]
    fn change_equipment_moves_resizes_retags_and_remakes_ports() {
        use crate::draw::editor::Editor;
        use crate::draw::place::Placer;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let storey = ed.api.ids("IFCBUILDINGSTOREY", false)[0];
        let storey_guid = ed.api.line(storey).unwrap().unwrap().a("GlobalId").val().string();
        let spec = serde_json::json!({
            "kind": "ahu", "guid": "g-ahu-change", "storey": storey_guid, "x": 1000, "y": 2000, "z": 0, "rot": 0, "tag": "AHU-1",
            "values": {"length": 2400, "width": 1200, "height": 1500, "supplyW": 600, "supplyH": 400, "returnW": 600, "returnH": 400, "coil": "1-1/2", "coilSys": "chw", "drain": "1"}
        });
        let mut pl = Placer::new(&mut ed.api).unwrap();
        let placed = pl.place_equipment_item(&spec).unwrap();
        let old_type = placed.type_id;
        let old_ports = {
            let mut w = W::new(&mut ed.api).unwrap();
            ports_of_element(&mut w, placed.id).unwrap()
        };
        let ch = serde_json::json!({"x": 1500, "y": 2500, "z": 0, "rot": 90, "tag": "AHU-2", "values": {"length": 2000}});
        let mut pl = Placer::new(&mut ed.api).unwrap();
        let changed = pl.change_equipment_item("g-ahu-change", &ch).unwrap();
        assert_eq!(changed.id, placed.id);
        assert_ne!(changed.type_id, old_type, "the type follows the values");
        let mut w = W::new(&mut ed.api).unwrap();
        let ps = w.read_pset(placed.id, EQ_PSET).unwrap().unwrap();
        assert_eq!(ps.get("Tag").map(|p| p.string()).as_deref(), Some("AHU-2"));
        let vals: J = serde_json::from_str(&ps.get("Values").map(|p| p.string()).unwrap()).unwrap();
        assert_eq!(vals.get("length").and_then(J::as_f64), Some(2000.0));
        assert_eq!(vals.get("width").and_then(J::as_f64), Some(1200.0));
        let ports = ports_of_element(&mut w, placed.id).unwrap();
        assert_eq!(ports.len(), 5);
        assert!(old_ports.iter().all(|p| !ports.contains(p)), "ports are made again");
        let line = w.line(placed.id).unwrap().unwrap();
        assert_eq!(line.class.to_uppercase(), "IFCUNITARYEQUIPMENT");
        assert_eq!(line.a("Tag").val().string(), "AHU-2");
        let mut pl = Placer::new(&mut ed.api).unwrap();
        let miss = pl.change_equipment_item("nope", &ch).unwrap_err();
        assert_eq!(miss.0, "mep.err.none");
        // Replace: another kind — occurrence class and ports follow
        let kindch = serde_json::json!({"kind": "pump", "values": {"size": "2", "system": "chw"}});
        let mut pl = Placer::new(&mut ed.api).unwrap();
        let replaced = pl.change_equipment_item("g-ahu-change", &kindch).unwrap();
        assert_eq!(replaced.id, placed.id);
        let mut w = W::new(&mut ed.api).unwrap();
        let line = w.line(placed.id).unwrap().unwrap();
        assert_eq!(line.class.to_uppercase(), "IFCPUMP");
        assert_eq!(line.a("PredefinedType").val().string(), "CIRCULATOR");
        let ps = w.read_pset(placed.id, EQ_PSET).unwrap().unwrap();
        assert_eq!(ps.get("Kind").map(|p| p.string()).as_deref(), Some("pump"));
        let ports = ports_of_element(&mut w, placed.id).unwrap();
        assert_eq!(ports.len(), 2, "the pump's two ports");
        let mut pl = Placer::new(&mut ed.api).unwrap();
        let badkind = pl.change_equipment_item("g-ahu-change", &serde_json::json!({"kind": "nope"})).unwrap_err();
        assert_eq!(badkind.0, "mep.eq.err.kind");
    }
    #[test]
    fn hvac_pack_kinds_fields_build_plan_and_classes_as_the_js() {
        // the seven kinds join the catalogue
        for k in ["split-wall", "split-cassette", "split-ducted", "split-outdoor", "vrf-outdoor", "refnet", "fancoil"] {
            assert!(KINDS.contains(&k), "{k}");
            assert!(equipment_defaults(k).is_some(), "{k}");
        }
        // defaults: capacities and tube fields are choice values; the tube field takes `auto`
        let d = equipment_defaults("split-wall").unwrap();
        assert_eq!(d.get("capacity").and_then(J::as_str), Some("3.5")); // a choice field holds its text
        assert_eq!(d.get("liquidline").and_then(J::as_str), Some("auto"));
        assert_eq!(d.get("drain").and_then(J::as_str), Some("1/2"));
        assert_eq!(d.get("depth").and_then(J::as_f64), Some(230.0));
        let mut bad = with("split-wall", &[]);
        bad.insert("capacity".into(), J::String("9.99".into()));
        assert_eq!(equipment_values("split-wall", &bad).unwrap_err(), EquipError { key: "mep.eq.err.value", what: Some("capacity") });
        let mut bad = with("vrf-outdoor", &[]);
        bad.insert("mode".into(), J::String("foo".into()));
        assert_eq!(equipment_values("vrf-outdoor", &bad).unwrap_err().what, Some("mode"));
        let mut bad = with("split-wall", &[]);
        bad.insert("liquidline".into(), J::String("1/4".into())); // an inch name is not a choice value here: the metric mark is
        assert_eq!(equipment_values("split-wall", &bad).unwrap_err().what, Some("liquidline"));

        // split-wall: the refrigerant ports off the right end (liquid, gas) and the drain beside them
        let (_, b) = build_equipment("split-wall", &with("split-wall", &[])).unwrap();
        assert_eq!((b.w, b.d, b.h), (975.0, 230.0, 300.0));
        let names: Vec<&str> = b.ports.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["ref-liquid", "ref-gas", "drain"]);
        let p0 = &b.ports[0];
        assert_eq!(
            (p0.system.as_str(), p0.direction, p0.at, p0.axis, p0.nominal.as_deref()),
            ("refl", "both", [525.0, -75.0, 60.0], [1.0, 0.0, 0.0], Some("1/4"))
        );
        assert!((p0.size - 6.35).abs() < 1e-9, "the 1/4 in ACR tube is 6.35 mm");
        let p1 = &b.ports[1];
        assert_eq!((p1.system.as_str(), p1.at, p1.nominal.as_deref()), ("refg", [525.0, -25.0, 60.0], Some("1/2")));
        assert!((p1.size - 12.7).abs() < 1e-9);
        let dr = &b.ports[2];
        assert_eq!((dr.system.as_str(), dr.direction, dr.at), ("cond", "out", [525.0, 25.0, 35.0]));
        assert!((dr.size - nps_od("1/2").unwrap()).abs() < 1e-9);
        // a typed tube size wins over the table; the table follows the capacity
        let v = with("split-wall", &[("capacity", serde_json::json!(7.1)), ("gasline", J::String("22.22".into()))]);
        let (_, b) = build_equipment("split-wall", &v).unwrap();
        assert_eq!(b.ports[0].nominal.as_deref(), Some("3/8")); // 7.1 kW liquid from the table (up to 16 kW)
        assert_eq!(b.ports[1].nominal.as_deref(), Some("7/8"));
        assert!((b.ports[1].size - 22.225).abs() < 1e-9);
        // fit refusals
        let mut fit = with("split-wall", &[]);
        fit.insert("depth".into(), serde_json::json!(100));
        assert_eq!(build_equipment("split-wall", &fit).unwrap_err(), EquipError { key: "mep.eq.err.fit", what: None });
        let mut fit = with("split-cassette", &[]);
        fit.insert("body".into(), serde_json::json!(1000));
        assert_eq!(build_equipment("split-cassette", &fit).unwrap_err().key, "mep.eq.err.fit");
        let mut fit = with("fancoil", &[]);
        fit.insert("pipes".into(), J::String("4-pipe".into()));
        fit.insert("length".into(), serde_json::json!(300));
        assert_eq!(build_equipment("fancoil", &fit).unwrap_err().key, "mep.eq.err.fit");

        // split-cassette: the panel is the face, the body above it
        let (_, b) = build_equipment("split-cassette", &with("split-cassette", &[])).unwrap();
        assert_eq!((b.w, b.d, b.h), (950.0, 950.0, 250.0));
        assert_eq!(b.ports[0].at, [495.0, -210.0, 180.0]); // body 840: 420+75, -840/4, 250-70
        // split-ducted: ducts on ±x, refrigerant ports low on -y
        let (_, b) = build_equipment("split-ducted", &with("split-ducted", &[])).unwrap();
        assert_eq!((b.w, b.d, b.h), (1100.0, 700.0, 270.0));
        let names: Vec<&str> = b.ports.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["supply", "return", "ref-liquid", "ref-gas", "drain"]);
        assert_eq!(
            (b.ports[0].kind, b.ports[0].shape, b.ports[0].system.as_str(), b.ports[0].at, b.ports[0].size, b.ports[0].h),
            ("duct", "rect", "supply", [550.0, 0.0, 135.0], 800.0, Some(180.0))
        );
        // split-outdoor and vrf-outdoor: service valves; heat recovery adds the high-pressure gas port
        let (_, b) = build_equipment("split-outdoor", &with("split-outdoor", &[])).unwrap();
        assert_eq!((b.w, b.d, b.h), (875.0, 320.0, 550.0));
        assert_eq!(b.ports.len(), 2);
        let (_, b) = build_equipment("vrf-outdoor", &with("vrf-outdoor", &[])).unwrap();
        assert_eq!((b.w, b.d, b.h), (930.0, 840.0, 1770.0));
        assert_eq!(b.ports.len(), 2);
        let mut hr = with("vrf-outdoor", &[]);
        hr.insert("mode".into(), J::String("heatrecovery".into()));
        let (_, b) = build_equipment("vrf-outdoor", &hr).unwrap();
        assert_eq!(b.ports.len(), 3);
        assert_eq!(b.ports[2].name, "ref-hpgas");
        assert_eq!(b.ports[2].at, [112.5, -457.5, 200.0]); // W/4 - 120, -D/2 - 75
        // refnet: the joint's three ports along its flow and side directions; the sizes follow the loads
        let (_, b) = build_equipment("refnet", &with("refnet", &[])).unwrap();
        assert!((b.w - 315.875).abs() < 1e-6 && (b.d - 95.875).abs() < 1e-6 && (b.h - 15.875).abs() < 1e-6, "{} {} {}", b.w, b.d, b.h);
        let names: Vec<&str> = b.ports.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["inlet", "branch-a", "branch-b"]);
        assert_eq!((b.ports[0].at, b.ports[0].axis, b.ports[0].nominal.as_deref()), ([-150.0, 0.0, 0.0], [-1.0, 0.0, 0.0], Some("5/8")));
        assert_eq!((b.ports[1].at, b.ports[1].axis), ([150.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
        assert_eq!((b.ports[2].at, b.ports[2].nominal.as_deref()), ([150.0, 80.0, 0.0], Some("1/2")));
        // a joint on a riser: flow rising, branch over, on the liquid line
        let riser = with(
            "refnet",
            &[("flow", J::String("rising".into())), ("branch", J::String("over".into())), ("line", J::String("liquid".into()))],
        );
        let (_, b) = build_equipment("refnet", &riser).unwrap();
        assert_eq!((b.ports[0].at, b.ports[0].axis), ([0.0, 0.0, -150.0], [0.0, 0.0, -1.0]));
        assert_eq!(b.ports[2].at, [0.0, 80.0, 150.0]);
        assert_eq!(b.ports[0].nominal.as_deref(), Some("3/8")); // 12.1 kW liquid: the table's row up to 16 kW
        // fancoil: 2-pipe has the coil pair and drain; 4-pipe adds the heating pair on hhw
        let (_, b) = build_equipment("fancoil", &with("fancoil", &[])).unwrap();
        assert_eq!((b.w, b.d, b.h), (1100.0, 675.0, 270.0));
        let names: Vec<&str> = b.ports.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["supply", "return", "coil-in", "coil-out", "drain"]);
        assert_eq!((b.ports[2].system.as_str(), b.ports[2].direction, b.ports[2].nominal.as_deref()), ("chw", "in", Some("3/4")));
        assert_eq!(b.ports[2].at, [0.0, -375.0, 90.0]);
        assert!((b.ports[3].at[0] - 3.0 * nps_od("3/4").unwrap()).abs() < 1e-9);
        let four = with("fancoil", &[("pipes", J::String("4-pipe".into()))]);
        let (_, b) = build_equipment("fancoil", &four).unwrap();
        let names: Vec<&str> = b.ports.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["supply", "return", "coil-in", "coil-out", "heat-in", "heat-out", "drain"]);
        assert_eq!((b.ports[4].system.as_str(), b.ports[4].direction, b.ports[4].nominal.as_deref()), ("hhw", "in", Some("1/2")));
        // the classes and the ObjectType
        assert_eq!(
            equipment_classes("split-wall").unwrap(),
            [
                "IFCUNITARYEQUIPMENT",
                "IFCUNITARYEQUIPMENTTYPE",
                "SPLITSYSTEM",
                "IFCENERGYCONVERSIONDEVICE",
                "IFCUNITARYEQUIPMENTTYPE",
                "SPLITSYSTEM"
            ]
        );
        assert_eq!(equipment_classes("vrf-outdoor").unwrap()[2], "SPLITSYSTEM");
        assert_eq!(
            equipment_classes("refnet").unwrap(),
            ["IFCPIPEFITTING", "IFCPIPEFITTINGTYPE", "JUNCTION", "IFCFLOWFITTING", "IFCPIPEFITTINGTYPE", "JUNCTION"]
        );
        assert_eq!(equipment_classes("fancoil").unwrap()[2], "AIRHANDLER");
        assert_eq!(equipment_object_type("split-wall"), Some("Split indoor unit, wall-mounted"));
        assert_eq!(equipment_object_type("vrf-outdoor"), Some("VRF outdoor unit"));
        assert_eq!(equipment_object_type("refnet"), Some("Refnet joint"));
        assert_eq!(equipment_object_type("fancoil"), Some("Fan coil unit"));
        // the item: mesh, plan entities and ports
        let it = equipment_item("vrf-outdoor", &with("vrf-outdoor", &[]), "").unwrap();
        assert_eq!(it.get("ifc").and_then(|v| v.get("class")).and_then(J::as_str), Some("IfcUnitaryEquipment"));
        assert_eq!(it.get("ifc").and_then(|v| v.get("predefined")).and_then(J::as_str), Some("SPLITSYSTEM"));
        let plan = it.get("plan").and_then(|p| p.get("entities")).and_then(|e| e.as_array()).map(|a| a.len()).unwrap_or(0);
        assert_eq!(plan, 2, "the rectangle and the fan circle");
        let ports = it.get("ports").and_then(|p| p.as_array()).map(|a| a.len()).unwrap_or(0);
        assert_eq!(ports, 2);
        let pos = it.get("body").and_then(|b| b.get("positions")).and_then(|e| e.as_array()).map(|a| a.len()).unwrap_or(0);
        assert!(pos > 0);
        let refnet_it = equipment_item("refnet", &with("refnet", &[]), "").unwrap();
        assert_eq!(refnet_it.get("ifc").and_then(|v| v.get("class")).and_then(J::as_str), Some("IfcPipeFitting"));
        assert_eq!(refnet_it.get("ifc").and_then(|v| v.get("predefined")).and_then(J::as_str), Some("JUNCTION"));
        let fan_it = equipment_item("fancoil", &with("fancoil", &[]), "").unwrap();
        assert_eq!(fan_it.get("ifc").and_then(|v| v.get("class")).and_then(J::as_str), Some("IfcUnitaryEquipment"));
        assert_eq!(fan_it.get("ifc").and_then(|v| v.get("predefined")).and_then(J::as_str), Some("AIRHANDLER"));
    }
    #[test]
    fn plant_pack_kinds_build_sets_and_psets_as_the_js() {
        for k in ["chiller-air", "chiller-water", "heatpump-aw"] {
            assert!(KINDS.contains(&k), "{k}");
            assert!(equipment_defaults(k).is_some(), "{k}");
        }
        // defaults: capacities as choice text, size auto, the electrical supply
        let d = equipment_defaults("chiller-air").unwrap();
        assert_eq!(d.get("capacity").and_then(J::as_str), Some("300"));
        assert_eq!(d.get("size").and_then(J::as_str), Some("auto"));
        assert_eq!(d.get("supply").and_then(J::as_str), Some("v400"));
        assert_eq!(d.get("length").and_then(J::as_f64), Some(4000.0));
        assert_eq!(equipment_defaults("chiller-water").unwrap().get("length").and_then(J::as_f64), Some(3200.0));
        let h = equipment_defaults("heatpump-aw").unwrap();
        assert_eq!(
            (h.get("capacity").and_then(J::as_str), h.get("system").and_then(J::as_str), h.get("drain").and_then(J::as_str)),
            (Some("40"), Some("hhw"), Some("1"))
        );
        let mut bad = with("chiller-air", &[]);
        bad.insert("capacity".into(), J::String("250".into()));
        assert_eq!(equipment_values("chiller-air", &bad).unwrap_err(), EquipError { key: "mep.eq.err.value", what: Some("capacity") });
        let mut bad = with("heatpump-aw", &[]);
        bad.insert("supply".into(), J::String("v575".into()));
        assert_eq!(equipment_values("heatpump-aw", &bad).unwrap_err().what, Some("supply"));

        // chiller-air: water on the +x end, supply above return, the pipe the flow needs (300 kW → 4 in)
        let (_, b) = build_equipment("chiller-air", &with("chiller-air", &[])).unwrap();
        assert_eq!((b.w, b.d, b.h), (4075.0, 2200.0, 2460.0));
        let names: Vec<&str> = b.ports.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["chw-out", "chw-in"]);
        let p0 = &b.ports[0];
        assert_eq!(
            (p0.system.as_str(), p0.direction, p0.at, p0.axis, p0.nominal.as_deref()),
            ("chw", "out", [2075.0, 2.4 * 114.3 / 2.0, 350.0], [1.0, 0.0, 0.0], Some("4"))
        );
        assert!((p0.size - 114.3).abs() < 1e-9);
        let p1 = &b.ports[1];
        assert_eq!((p1.direction, p1.at), ("in", [2075.0, -2.4 * 114.3 / 2.0, 350.0]));
        // a picked size stands; a size too big for the box is a fit refusal
        let sized = with("chiller-air", &[("size", J::String("6".into()))]);
        let (_, b) = build_equipment("chiller-air", &sized).unwrap();
        assert_eq!(b.ports[0].nominal.as_deref(), Some("6"));
        let fit = with("chiller-air", &[("length", serde_json::json!(1000))]);
        assert_eq!(build_equipment("chiller-air", &fit).unwrap_err(), EquipError { key: "mep.eq.err.fit", what: None });
        // chiller-water: chilled on +x, condenser on -x
        let (_, b) = build_equipment("chiller-water", &with("chiller-water", &[])).unwrap();
        assert_eq!((b.w, b.d, b.h), (3350.0, 1200.0, 1900.0));
        let names: Vec<&str> = b.ports.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["chw-out", "chw-in", "cdw-in", "cdw-out"]);
        assert_eq!(
            (b.ports[2].system.as_str(), b.ports[2].direction, b.ports[2].axis, b.ports[2].nominal.as_deref()),
            ("cdw", "in", [-1.0, 0.0, 0.0], Some("4"))
        );
        assert_eq!(b.ports[2].at[0], -1675.0);
        assert_eq!(b.ports[0].at[2], 1900.0 * 0.35);
        // heatpump-aw: water and condensate only
        let (_, b) = build_equipment("heatpump-aw", &with("heatpump-aw", &[])).unwrap();
        assert_eq!((b.w, b.d, b.h), (2075.0, 950.0, 1550.0));
        let names: Vec<&str> = b.ports.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["hw-out", "hw-in", "drain"]);
        assert_eq!((b.ports[0].system.as_str(), b.ports[0].nominal.as_deref()), ("hhw", Some("2")));
        assert_eq!(
            (b.ports[2].system.as_str(), b.ports[2].direction, b.ports[2].nominal.as_deref(), b.ports[2].at[2]),
            ("cond", "out", Some("1"), 80.0)
        );
        // the classes and the ObjectType
        assert_eq!(
            equipment_classes("chiller-air").unwrap(),
            ["IFCCHILLER", "IFCCHILLERTYPE", "AIRCOOLED", "IFCENERGYCONVERSIONDEVICE", "IFCCHILLERTYPE", "AIRCOOLED"]
        );
        assert_eq!(equipment_classes("chiller-water").unwrap()[2], "WATERCOOLED");
        assert_eq!(equipment_classes("heatpump-aw").unwrap()[2], "AIRCOOLED");
        assert_eq!(equipment_object_type("chiller-air"), Some("Air-cooled chiller"));
        assert_eq!(equipment_object_type("chiller-water"), Some("Water-cooled chiller"));
        assert_eq!(equipment_object_type("heatpump-aw"), Some("Air-to-water heat pump"));
        // the library item: the fans as circles, the item's IFC class and predefined type
        let it = equipment_item("chiller-air", &with("chiller-air", &[]), "").unwrap();
        let plan = it.get("plan").and_then(|p| p.get("entities")).and_then(|e| e.as_array()).map(|a| a.len()).unwrap_or(0);
        assert_eq!(plan, 5, "the rectangle and four fan circles");
        assert_eq!(it.get("ifc").and_then(|v| v.get("class")).and_then(J::as_str), Some("IfcChiller"));
        assert_eq!(it.get("params").and_then(|v| v.get("height")).and_then(J::as_f64), Some(2460.0));

        // the pack's sets: the chiller's two sets and the VRF unit's one
        let sets = equipment_pack_sets("chiller-air", &with("chiller-air", &[]), 1.0);
        assert_eq!(sets.len(), 2);
        assert_eq!((sets[0].0, sets[1].0), ("CadCraft_HvacPlant", "Pset_ChillerTypeCommon"));
        let rows = &sets[0].1;
        let names: Vec<&str> = rows.iter().map(|r| r.name).collect();
        assert_eq!(
            names,
            vec![
                "Mode",
                "NominalCapacity",
                "CapacityBasis",
                "ElectricalSupply",
                "ElectricalInputTypical",
                "ChilledWaterFlow",
                "ClearanceSides",
                "ClearanceEnds",
                "ClearanceAbove",
                "Basis"
            ]
        );
        assert_eq!(rows[0].value, crate::mep_plant::PlantVal::S("Cooling only".into()));
        assert_eq!(rows[1].value, crate::mep_plant::PlantVal::N(300000.0));
        assert_eq!(sets[1].1[0].value, crate::mep_plant::PlantVal::N(300000.0));
        // the VRF unit's own set: Mode from its mode field, Cooling, four rows
        let vsets = equipment_pack_sets("vrf-outdoor", &with("vrf-outdoor", &[]), 1.0);
        assert_eq!(vsets.len(), 1);
        let vn: Vec<&str> = vsets[0].1.iter().map(|r| r.name).collect();
        assert_eq!(vn, vec!["Mode", "NominalCapacity", "CapacityBasis", "Basis"]);
        assert_eq!(vsets[0].1[0].value, crate::mep_plant::PlantVal::S("Heat pump".into()));
        assert_eq!(vsets[0].1[1].value, crate::mep_plant::PlantVal::N(28000.0));
        let cool = equipment_pack_sets("vrf-outdoor", &with("vrf-outdoor", &[("mode", J::String("cooling".into()))]), 1.0);
        assert_eq!(cool[0].1[0].value, crate::mep_plant::PlantVal::S("Cooling only".into()));
        let hr = equipment_pack_sets("vrf-outdoor", &with("vrf-outdoor", &[("mode", J::String("heatrecovery".into()))]), 1.0);
        assert_eq!(hr[0].1[0].value, crate::mep_plant::PlantVal::S("Heat recovery".into()));
        assert!(equipment_pack_sets("pump", &with("pump", &[]), 1.0).is_empty());
        // the info hook
        let info = equipment_info("chiller-air", &with("chiller-air", &[])).unwrap();
        assert_eq!((info.mode, info.basis, info.input_kw), ("Cooling only", "Cooling", 100.0));
        assert!(equipment_info("pump", &with("pump", &[])).is_none());
        // the write path: write_equipment_pset writes the pack's sets on the piece
        use crate::draw::editor::Editor;
        use std::sync::Arc;
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = Editor::open(Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let mut w = W::new(&mut ed.api).unwrap();
        w.begin();
        let wall = w.api.ids("IFCWALL", false)[0];
        let e = ReadEquipment {
            id: wall,
            guid: "g".into(),
            storey: Some(2.0),
            kind: "chiller-air".into(),
            values: with("chiller-air", &[]),
            x: 0.0,
            y: 0.0,
            z: 0.0,
            rot: 0.0,
            tag: "CH-1".into(),
        };
        write_equipment_pset(&mut w, wall, &e, true).unwrap();
        let ps = w.read_pset(wall, "CadCraft_HvacPlant").unwrap().unwrap();
        assert_eq!(ps.get("Mode").map(|p| p.string()).as_deref(), Some("Cooling only"));
        assert_eq!(ps.get("NominalCapacity").map(|p| p.number()), Some(300000.0));
        let ct = w.read_pset(wall, "Pset_ChillerTypeCommon").unwrap().unwrap();
        assert_eq!(ct.get("NominalCapacity").map(|p| p.number()), Some(300000.0));
        // the VRF unit's set through the same writer
        let e = ReadEquipment { id: wall, kind: "vrf-outdoor".into(), values: with("vrf-outdoor", &[]), tag: "VRF-1".into(), ..e };
        write_equipment_pset(&mut w, wall, &e, true).unwrap();
        let ps = w.read_pset(wall, "CadCraft_HvacPlant").unwrap().unwrap();
        assert_eq!(ps.get("Mode").map(|p| p.string()).as_deref(), Some("Heat pump"));
    }
}
