//! mep/equipment.js + mep/equip-more.js — the generic MEP equipment catalogue, typed values, build outlines and ports
//! (the JavaScript 0.14.0 modules). No maker data: bodies and ports are sized by the person's typed values. This pure
//! catalog/build half covers the 15 generic kinds (the `oem` family kind and the LibraryCraft item/mesh/shape writing
//! wait on the family registry and libitem writer).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::too_many_arguments,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

use serde_json::Value as J;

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
}
