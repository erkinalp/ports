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

use serde_json::{Map, Value as J, json};

use crate::js::{num_str, round, str_num};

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
pub const KINDS: [&str; 15] = [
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
        _ => return None,
    })
}

fn category_of(kind: &str) -> &'static str {
    match kind {
        "heater" | "tank" | "gas_meter" => "plumbing/equipment",
        _ => "mechanical/equipment",
    }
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
        assert_eq!(KINDS.len(), 15);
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
}
