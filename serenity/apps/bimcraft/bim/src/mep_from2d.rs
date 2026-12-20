//! mep/from2d.js — Build 3D from a CadCraft MEP drawing (sg-2461). No DOM: a drawing made with CadCraft's MEP drafting
//! add-on (`mepdraft`, library `lib/mep2d`) keeps a small record on each object, `e.mep`; this reads those records and
//! plans 3D equipment and runs on a level.
//!
//! Input: a list of NORMALISED 2D objects (JSON values), each with its record:
//!   { type: 'insert', x, y, rot (radians), mep: { role: 'equip', eq, p: { a, b }, … } }          equipment
//!   { type: 'poly', pts: [{ x, y }] | [[x, y]…], mep: { role: 'cl', r, k, mode, svc, size, … } }  a run drawn single-line or flexible
//!   { type: 'line', x1, y1, x2, y2, mep: { role: 'edge', o: ±1, w, r, k, mode: 'double', svc, size } }  a double-line run's edges
//!   { type: 'insert', x, y, mep: { role: 'sym', sym, r, gap, svc, size } }                        an in-line symbol on a run
//! (arcs and joints of a double-line run and flow arrows are not read: the run is rebuilt from its straight edges.)
//! Valve symbols BimCraft has a kind for (`SYM_VALVE`) become in-line components of their run, where they are drawn; one
//! that does not fit there is slid along the pipe to the nearest place that does. A run a symbol cut in two is joined
//! again first. `record_of(e)` reads the add-on's record (xdata under MEPDRAFT: its 1000 strings joined are the record's
//! JSON; also read when it already sits as `e.mep` or as `e.xd.mepdraft = { data }`), `entities_from_json(text)` from a
//! JSON list ({ entities: [...] } or a bare list).
//!
//! `plan_from2d(entities, { units_mm, z_duct, z_pipe, z_equip })` → { equipment: [spec], runs: [spec], skipped:
//! [{ what, why, n }], summary }:
//!   equipment spec = `mep_equipment`'s place values (kind, values, x, y, z, rot, tag) plus `guid` and `eq2d`;
//!   run spec = the run model's (kind, system, points, ends, joined, valves; pipes: mat, cls, size, slope; ducts:
//!   shape, flex, w, h, flow); z: the record's own `z` (mm) when it has one, else z_duct / z_pipe for runs and each
//!   kind's usual height for equipment (the equipment kind's z, else the 2D mount: wall-hung boiler 1200, radiator 150,
//!   manifold 1200, ceiling terminals 2700, grille / register 2100, fan coil 2400).
//!
//! `build_from2d(plan, storeyGuid)` (every piece in ONE undo step: `place_equipment` → `place_run`, `merge_journals`)
//! waits on the model-ops/journal layer and is not ported here. `entities_from_model` waits on a DXF model reader
//! (`dxf-model.js`, not in cc_bim).

use std::collections::BTreeMap;

use serde_json::{Value as J, json};

use crate::mep_equipment::{DUCT_SYSTEMS, KINDS, PIPE_SYSTEMS, PlacedPort, Port, equipment_defaults, ports_at};
use crate::mep_inline::inline_length;
use crate::mep_model::{Run, RunEnd, RunValve, read_runs, run_defaults, section_of};
use crate::mep_pipes::{pipe_size, sizes_for};
use crate::mep_route_systems::SpecEnd;
use crate::mep_write::{plan_layout, plan_run};

const IN: f64 = 25.4;
const R2D: f64 = 180.0 / std::f64::consts::PI;

/// CadCraft's service tags (`lib/mep2d/services.js`) → BimCraft systems.
pub fn service_system(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "HF" | "HR" => "hhw",
        "CHF" | "CHR" => "chw",
        "DCW" => "cw",
        "DHW" => "hw",
        "DHC" => "hwr",
        "W" | "S" => "san",
        "G" => "gas",
        "F" => "fire",
        "CD" => "cond",
        "SA" => "supply",
        "RA" => "return",
        "EA" => "exhaust",
        _ => return None,
    })
}

/// CadCraft's in-line symbol keys (`lib/mep2d/symbols.js`) → BimCraft's in-line components.
pub fn sym_valve(sym: &str) -> Option<&'static str> {
    Some(match sym {
        "trv" => "trv",
        "lockshield" => "lockshield",
        "gate" => "gate",
        "ball" => "ball",
        "globe" => "globe",
        "butterfly" => "butterfly",
        "check" => "check",
        "balancing" => "balancing",
        "control" => "control",
        "strainer" => "strainer",
        "damper" => "damper-volume",
        "firedamper" => "damper-fire",
        _ => return None,
    })
}

/// Height of the underside above the floor when the record has no z (`lib/mep2d/equipment.js` `equipMount`).
fn mount_z(eq: &str) -> Option<f64> {
    Some(match eq {
        "boiler_wall" => 1200.0,
        "radiator" => 150.0,
        "manifold" => 1200.0,
        "diffuser" => 2700.0,
        "diffuser_round" => 2700.0,
        "linear" => 2700.0,
        "register" => 2100.0,
        "grille" => 2100.0,
        "fancoil" => 2400.0,
        _ => return None,
    })
}

/// `EQUIPMENT[kind].z`: the equipment kinds whose table row gives a height (radiator 150, convector 0, diffuser_round
/// 2700, boiler_wall 1200, manifold 300, gas_meter 1000); the others have none.
fn equipment_z(kind: &str) -> Option<f64> {
    Some(match kind {
        "radiator" => 150.0,
        "convector" => 0.0,
        "diffuser_round" => 2700.0,
        "boiler_wall" => 1200.0,
        "manifold" => 300.0,
        "gas_meter" => 1000.0,
        _ => return None,
    })
}

/// `MAP_EQ`'s port table.
enum PortsMap {
    /// 2D port name → BimCraft port name (None when unknown)
    Named(fn(&str) -> Option<&'static str>),
    /// the 2D manifold's port names: 'flow in', 'return out', 'flow 3', 'return 3'
    Manifold,
}

struct EqMapInfo {
    kind: &'static str,
    values: fn(f64, f64) -> BTreeMap<String, J>,
    half: fn(f64, f64) -> [f64; 3],
    at: Option<fn(f64, f64) -> [f64; 2]>,
    turn: f64,
    ports: PortsMap,
}

fn jn(v: f64) -> J {
    match serde_json::Number::from_f64(v) {
        Some(n) => J::Number(n),
        None => J::Null,
    }
}

/// `manifoldPort(n)`: 'flow in' → main-flow, 'return out' → main-return, 'flow 3' → flow-3, 'return 3' → return-3.
pub fn manifold_port(n: &str) -> Option<String> {
    if n == "flow in" {
        return Some("main-flow".to_string());
    }
    if n == "return out" {
        return Some("main-return".to_string());
    }
    let rest = n.strip_prefix("flow ").or_else(|| n.strip_prefix("return "))?;
    let prefix = if n.starts_with("flow ") { "flow" } else { "return" };
    if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(format!("{prefix}-{rest}"))
}

/// `portName(map, n)`: the BimCraft port a 2D port name stands on.
pub fn port_name(eq: &str, n: &str) -> Option<String> {
    let info = map_eq(eq)?;
    match &info.ports {
        PortsMap::Manifold => manifold_port(n),
        PortsMap::Named(f) => f(n).map(|s| s.to_string()),
    }
}

/// `MAP_EQ[eq]`: the 2D key → BimCraft kind, its values from the 2D sizes, where the 3D origin sits against the 2D
/// insert point, the extra turn and the 2D → BimCraft port names.
pub fn map_eq(eq: &str) -> Option<EqMapInfo> {
    fn named(f: fn(&str) -> Option<&'static str>) -> PortsMap {
        PortsMap::Named(f)
    }
    let info = match eq {
        "radiator" => EqMapInfo {
            kind: "radiator",
            values: |a, b| [("length".to_string(), jn(a)), ("depth".to_string(), jn(b))].into_iter().collect(),
            half: |a, b| [a / 2.0, 0.0, b],
            at: None,
            turn: 0.0,
            ports: named(|n| match n {
                "flow" => Some("flow"),
                "return" => Some("return"),
                _ => None,
            }),
        },
        "boiler" => EqMapInfo {
            kind: "boiler",
            values: |a, b| [("length".to_string(), jn(a)), ("width".to_string(), jn(b))].into_iter().collect(),
            half: |a, b| [a / 2.0, -b / 2.0, b / 2.0],
            at: None,
            turn: 0.0,
            ports: named(|n| match n {
                "flow" => Some("supply"),
                "return" => Some("return"),
                _ => None,
            }),
        },
        "boiler_wall" => EqMapInfo {
            kind: "boiler_wall",
            values: |a, b| [("width".to_string(), jn(a)), ("depth".to_string(), jn(b))].into_iter().collect(),
            half: |a, b| [a / 2.0, -b / 2.0, b / 2.0],
            at: Some(|_a, b| [0.0, b / 2.0]),
            turn: 180.0,
            ports: named(|n| match n {
                "flow" => Some("flow"),
                "return" => Some("return"),
                "gas" => Some("gas"),
                "cold" => Some("dhw-cold"),
                "hot" => Some("dhw-hot"),
                _ => None,
            }),
        },
        "manifold" => EqMapInfo {
            kind: "manifold",
            values: |n, _| {
                let o = crate::js::max(2.0, crate::js::min(12.0, crate::js::round(n)));
                [("outlets".to_string(), J::String(format!("{}", crate::js::num_str(o)))), ("pitch".to_string(), jn(100.0))]
                    .into_iter()
                    .collect()
            },
            half: |n, _| [(n * 100.0 + 140.0) / 2.0, -80.0, 60.0],
            at: Some(|_a, _b| [0.0, -100.0]),
            turn: 0.0,
            ports: PortsMap::Manifold,
        },
        "fancoil" => EqMapInfo {
            kind: "fancoil",
            values: |a, b| [("length".to_string(), jn(a)), ("width".to_string(), jn(b))].into_iter().collect(),
            half: |a, b| [a / 2.0, -b / 2.0, b / 2.0],
            at: None,
            turn: 0.0,
            ports: named(|n| match n {
                "flow" => Some("coil-in"),
                "return" => Some("coil-out"),
                "air" => Some("supply"),
                _ => None,
            }),
        },
        "ahu" => EqMapInfo {
            kind: "ahu",
            values: |a, b| [("length".to_string(), jn(a)), ("width".to_string(), jn(b))].into_iter().collect(),
            half: |a, b| [a / 2.0, -b / 2.0, b / 2.0],
            at: None,
            turn: 0.0,
            ports: named(|n| match n {
                "air in" => Some("return"),
                "air out" => Some("supply"),
                "coil flow" => Some("coil-in"),
                "coil return" => Some("coil-out"),
                _ => None,
            }),
        },
        "chiller" => EqMapInfo {
            kind: "chiller-air",
            values: |a, b| [("length".to_string(), jn(a)), ("width".to_string(), jn(b))].into_iter().collect(),
            half: |a, b| [a / 2.0, -b / 2.0, b / 2.0],
            at: None,
            turn: 0.0,
            ports: named(|n| match n {
                "flow" => Some("chw-out"),
                "return" => Some("chw-in"),
                _ => None,
            }),
        },
        "tank" => EqMapInfo {
            kind: "tank",
            values: |a, _| [("diameter".to_string(), jn(a))].into_iter().collect(),
            half: |a, _| [a / 2.0, -a / 2.0, a / 2.0],
            at: None,
            turn: 0.0,
            ports: named(|n| match n {
                "a" => Some("inlet"),
                "b" => Some("outlet"),
                "c" => Some("inlet"),
                "d" => Some("outlet"),
                _ => None,
            }),
        },
        "diffuser" => EqMapInfo {
            kind: "diffuser",
            values: |a, _| {
                let neck = crate::js::max(100.0, crate::js::min(crate::js::round(a * 0.45), a - 60.0));
                [("face".to_string(), jn(a)), ("neck".to_string(), jn(neck))].into_iter().collect()
            },
            half: |a, _| [a / 2.0, -a / 2.0, a / 2.0],
            at: None,
            turn: 0.0,
            ports: named(|n| match n {
                "neck" => Some("neck"),
                "side" => Some("neck"),
                _ => None,
            }),
        },
        "diffuser_round" => EqMapInfo {
            kind: "diffuser_round",
            values: |a, _| {
                let neck = crate::js::max(100.0, crate::js::min(crate::js::round(a * 0.6), a - 60.0));
                [("diameter".to_string(), jn(a)), ("neck".to_string(), jn(neck))].into_iter().collect()
            },
            half: |a, _| [a / 2.0, -a / 2.0, a / 2.0],
            at: None,
            turn: 0.0,
            ports: named(|n| match n {
                "neck" => Some("neck"),
                "side" => Some("neck"),
                _ => None,
            }),
        },
        "linear" => EqMapInfo {
            kind: "grille",
            values: |a, b| {
                [
                    ("faceW".to_string(), jn(a)),
                    ("faceH".to_string(), jn(b)),
                    ("neckW".to_string(), jn(crate::js::max(50.0, a - 100.0))),
                    ("neckH".to_string(), jn(crate::js::max(50.0, b - 40.0))),
                ]
                .into_iter()
                .collect()
            },
            half: |a, b| [a / 2.0, -b / 2.0, b / 2.0],
            at: None,
            turn: 0.0,
            ports: named(|n| match n {
                "neck" => Some("neck"),
                "side" => Some("neck"),
                _ => None,
            }),
        },
        "grille" | "register" => EqMapInfo {
            kind: "grille",
            values: |a, b| {
                [
                    ("faceW".to_string(), jn(a)),
                    ("faceH".to_string(), jn(b)),
                    ("neckW".to_string(), jn(crate::js::max(50.0, a - 100.0))),
                    ("neckH".to_string(), jn(crate::js::max(50.0, b - 100.0))),
                ]
                .into_iter()
                .collect()
            },
            half: |a, b| [a / 2.0, -b / 2.0, b / 2.0],
            at: None,
            turn: 0.0,
            ports: named(|n| match n {
                "neck" => Some("neck"),
                "side" => Some("neck"),
                _ => None,
            }),
        },
        _ => return None,
    };
    Some(info)
}

// ---------------------------------------------------------------------------------------------------------------- reading
const ALPHA: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";

/// A fresh IFC GlobalId (22 characters). The engine has no source of randomness: a counter through a mixing hash
/// stands in (the plan's equipment ids only have to be distinct and valid GlobalIds; `place_equipment` takes them).
pub fn ifc_guid() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0x9E3779B97F4A7C15);
    let mut s = 0u128;
    for _ in 0..2 {
        let mut z = N.fetch_add(0x9E3779B97F4A7C15, Ordering::Relaxed);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^= z >> 31;
        s = (s << 64) | z as u128;
    }
    let mut chars: Vec<u8> = vec![ALPHA[0]; 22];
    for i in (0..22).rev() {
        chars[i] = ALPHA[(s & 63) as usize];
        s >>= 6;
    }
    let first = chars[0];
    let idx = ALPHA.iter().position(|c| *c == first).unwrap_or(0) as u8;
    if idx > 3 {
        chars[0] = ALPHA[(idx & 3) as usize];
    }
    String::from_utf8(chars).unwrap_or_default()
}

fn jnum_opt(v: &J) -> Option<f64> {
    match v {
        J::Number(n) => Some(n.as_f64().unwrap_or(f64::NAN)).filter(|x| x.is_finite()),
        J::String(s) => {
            let t = s.trim();
            if t.is_empty() { None } else { t.parse::<f64>().ok().filter(|x| x.is_finite()) }
        }
        _ => None,
    }
}

/// `num(v, d)`: a finite number or the default.
fn num(v: Option<&J>, d: f64) -> f64 {
    v.and_then(jnum_opt).unwrap_or(d)
}

fn jkey(v: &J) -> Option<String> {
    match v {
        J::String(s) => {
            if s.is_empty() {
                None
            } else {
                Some(s.clone())
            }
        }
        J::Number(n) => Some(crate::js::num_str(n.as_f64().unwrap_or(0.0))),
        _ => None,
    }
}

fn is_object(v: &J) -> bool {
    v.is_object()
}

fn get<'a>(v: &'a J, k: &str) -> Option<&'a J> {
    v.get(k)
}

fn s_of(v: Option<&J>) -> String {
    match v {
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => crate::js::num_str(n.as_f64().unwrap_or(0.0)),
        _ => String::new(),
    }
}

/// `recordOf(e)`: the add-on's record on a DXF object: xdata under MEPDRAFT (its 1000 strings joined are the record's
/// JSON), `xd.mepdraft.data`, or `mep` itself.
pub fn record_of(e: &J) -> Option<J> {
    if let Some(m) = get(e, "mep")
        && is_object(m)
    {
        return Some(m.clone());
    }
    // `app(o)`: the value under a key named (cc_)mepdraft, any case
    let app = |o: Option<&J>| -> Option<J> {
        let o = o?;
        let obj = o.as_object()?;
        obj.iter()
            .find(|(k, _)| {
                let l = k.to_ascii_lowercase();
                l == "mepdraft" || l == "cc_mepdraft"
            })
            .map(|(_, v)| v.clone())
    };
    let xd = app(get(e, "xd"));
    if let Some(J::Object(o)) = &xd {
        if let Some(d) = o.get("data")
            && is_object(d)
        {
            return Some(d.clone());
        }
        return None;
    }
    let items: Option<Vec<J>> = match &xd {
        Some(J::Array(a)) => Some(a.clone()),
        _ => match app(get(e, "xdata")) {
            Some(J::Array(a)) => Some(a),
            _ => None,
        },
    };
    let arr = items?;
    // what CadCraft writes: application CC_MEPDRAFT = 1000 "CCDATA", 1070 kind, 1070 data version, then the record's
    // JSON as 1000 strings (cut at 250 characters)
    let mut text = String::new();
    for it in &arr {
        if let J::Array(pair) = it
            && let Some(J::Number(code)) = pair.first()
            && code.as_f64() == Some(1000.0)
        {
            let v = pair.get(1);
            if let Some(J::String(s)) = v
                && s != "CCDATA"
            {
                text.push_str(s);
            }
        }
    }
    let d: J = serde_json::from_str(&text).ok()?;
    if is_object(&d) && d.get("role").is_some_and(|r| r.is_string()) { Some(d) } else { None }
}

/// `unitsMmOf(model)`: `$INSUNITS` (1 in, 2 ft, 4 mm, 5 cm, 6 m) → mm per drawing unit (default 1).
pub fn units_mm_of(insunits: Option<f64>) -> f64 {
    match insunits.map(|v| v as i64) {
        Some(1) => 25.4,
        Some(2) => 304.8,
        Some(4) => 1.0,
        Some(5) => 10.0,
        Some(6) => 1000.0,
        _ => 1.0,
    }
}

/// `entitiesFromJson(text)`: a JSON list ({ entities: [...] } or a bare list) of normalised 2D objects; each gets its
/// `mep` record from `record_of`, and those without one are left out.
pub fn entities_from_json(text: &str) -> Option<Vec<J>> {
    let v: J = serde_json::from_str(text).ok()?;
    let list: Vec<J> = match &v {
        J::Array(a) => a.clone(),
        _ => match v.get("entities") {
            Some(J::Array(a)) => a.clone(),
            _ => return None,
        },
    };
    let mut out: Vec<J> = Vec::new();
    for e in list {
        if !is_object(&e) {
            continue;
        }
        let Some(mep) = record_of(&e) else { continue };
        let mut o = e;
        if let J::Object(m) = &mut o {
            m.insert("mep".into(), mep);
        }
        out.push(o);
    }
    Some(out)
}

// ---------------------------------------------------------------------------------------------------------------- geometry
fn pts_of(pts: Option<&J>) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    let Some(J::Array(a)) = pts else { return out };
    for q in a {
        match q {
            J::Array(pair) => out.push([num(pair.first(), 0.0), num(pair.get(1), 0.0)]),
            J::Object(o) => out.push([num(o.get("x"), 0.0), num(o.get("y"), 0.0)]),
            _ => out.push([0.0, 0.0]),
        }
    }
    out
}

fn dedupe(p: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    for (i, q) in p.iter().enumerate() {
        if i == 0 || (q[0] - p[i - 1][0]).hypot(q[1] - p[i - 1][1]) > 1e-6 {
            out.push(*q);
        }
    }
    out
}

/// Drop vertices that lie on the line between their neighbours.
fn simplify(p: &[[f64; 2]], tol: f64) -> Vec<[f64; 2]> {
    if p.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<[f64; 2]> = vec![p[0]];
    for i in 1..p.len().saturating_sub(1) {
        let a = out[out.len() - 1];
        let b = p[i];
        let c = p[i + 1];
        let l = (c[0] - a[0]).hypot(c[1] - a[1]);
        let l = if l == 0.0 { 1.0 } else { l };
        if ((c[0] - a[0]) * (a[1] - b[1]) - (a[0] - b[0]) * (c[1] - a[1])).abs() / l > tol {
            out.push(b);
        }
    }
    if let Some(last) = p.last() {
        out.push(*last);
    }
    out
}

#[derive(Clone)]
struct Edge {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
}

/// The centre line of a double-line run from its straight edges on the +1 side, in drawing order.
fn centre_from_edges(lines: &[Edge], w: f64) -> Option<Vec<[f64; 2]>> {
    struct Seg {
        a: [f64; 2],
        b: [f64; 2],
        d: [f64; 2],
    }
    let mut segs: Vec<Seg> = Vec::new();
    for l in lines {
        let dx = l.x2 - l.x1;
        let dy = l.y2 - l.y1;
        let len = dx.hypot(dy);
        if !(len > 1e-9) {
            continue;
        }
        let d = [dx / len, dy / len];
        let n = [-d[1], d[0]]; // the edge was drawn at +w along the left normal: the centre is w to its right
        segs.push(Seg { a: [l.x1 - n[0] * w, l.y1 - n[1] * w], b: [l.x2 - n[0] * w, l.y2 - n[1] * w], d });
    }
    if segs.is_empty() {
        return None;
    }
    let mut pts: Vec<[f64; 2]> = vec![segs[0].a];
    for i in 0..segs.len().saturating_sub(1) {
        let s = &segs[i];
        let t = &segs[i + 1];
        let den = s.d[0] * t.d[1] - s.d[1] * t.d[0];
        if den.abs() < 1e-9 {
            // straight on, or doubled back: both ends stay
            pts.push(s.b);
            pts.push(t.a);
            continue;
        }
        let k = ((t.a[0] - s.a[0]) * t.d[1] - (t.a[1] - s.a[1]) * t.d[0]) / den;
        pts.push([s.a[0] + s.d[0] * k, s.a[1] + s.d[1] * k]);
    }
    pts.push(segs[segs.len() - 1].b);
    Some(pts)
}

/// The pieces of one run's centre line (cut apart by symbols) joined end to end; a piece farther than `gap` from the
/// rest is left out.
fn join_pieces(pieces: &[Vec<[f64; 2]>], gap: f64) -> Vec<[f64; 2]> {
    let mut line: Vec<[f64; 2]> = pieces.first().cloned().unwrap_or_default();
    let mut rest: Vec<Vec<[f64; 2]>> = pieces.iter().skip(1).cloned().collect();
    let d = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    while !rest.is_empty() {
        let mut best: Option<(f64, usize, Vec<[f64; 2]>)> = None;
        for (i, q) in rest.iter().enumerate() {
            if q.is_empty() {
                continue;
            }
            let last = line[line.len() - 1];
            let first = line[0];
            let qlast = q[q.len() - 1];
            let qfirst = q[0];
            let mut cands: Vec<(f64, Vec<[f64; 2]>)> = Vec::new();
            let mut a = line.clone();
            a.extend(q.iter().copied());
            cands.push((d(last, qfirst), a));
            let mut b = line.clone();
            b.extend(q.iter().rev().copied());
            cands.push((d(last, qlast), b));
            let mut c: Vec<[f64; 2]> = q.clone();
            c.extend(line.iter().copied());
            cands.push((d(first, qlast), c));
            let mut e: Vec<[f64; 2]> = q.iter().rev().copied().collect();
            e.extend(line.iter().copied());
            cands.push((d(first, qfirst), e));
            for (dist, join) in cands {
                if dist <= gap && best.as_ref().is_none_or(|b| dist < b.0) {
                    best = Some((dist, i, join));
                }
            }
        }
        match best {
            None => break,
            Some((_, i, join)) => {
                line = join;
                rest.remove(i);
            }
        }
    }
    line
}

/// A double-line run's edges in drawing order again. Directions are kept.
fn in_order(lines: &[Edge]) -> Vec<Edge> {
    let d = |a: &Edge, b: &Edge| (a.x2 - b.x1).hypot(a.y2 - b.y1);
    let lead = |i: usize| -> f64 {
        let mut m = f64::INFINITY;
        for (j, o) in lines.iter().enumerate() {
            if j != i {
                m = crate::js::min(m, d(o, &lines[i]));
            }
        }
        m
    };
    let mut rest: Vec<usize> = (0..lines.len()).collect();
    rest.sort_by(|a, b| lead(*b).partial_cmp(&lead(*a)).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<Edge> = Vec::new();
    if rest.is_empty() {
        return out;
    }
    out.push(lines[rest.remove(0)].clone());
    while !rest.is_empty() {
        let last = out[out.len() - 1].clone();
        let mut j = 0usize;
        for i in 1..rest.len() {
            if d(&last, &lines[rest[i]]) < d(&last, &lines[rest[j]]) {
                j = i;
            }
        }
        out.push(lines[rest.remove(j)].clone());
    }
    out
}

/// Distance along a run (mm) of the point of its non-upright legs nearest a plan point, or None.
fn along_run(points: &[[f64; 3]], at: [f64; 2]) -> Option<f64> {
    let mut best: Option<(f64, f64)> = None;
    let mut s = 0.0_f64;
    for i in 0..points.len().saturating_sub(1) {
        let a = points[i];
        let b = points[i + 1];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let l2 = dx * dx + dy * dy;
        let l = dx.hypot(dy).hypot(b[2] - a[2]);
        if l2 > 1.0 {
            let t = crate::js::max(0.0, crate::js::min(1.0, ((at[0] - a[0]) * dx + (at[1] - a[1]) * dy) / l2));
            let off = (a[0] + dx * t - at[0]).hypot(a[1] + dy * t - at[1]);
            if best.as_ref().is_none_or(|b0| off < b0.0) {
                best = Some((off, s + t * l));
            }
        }
        s += l;
    }
    best.map(|b| b.1)
}

// ---------------------------------------------------------------------------------------------------------------- sizes
struct PipePick {
    mat: String,
    cls: String,
    size: Option<String>,
    slope: f64,
}

fn pipe_size_for(label: &str, system: &str) -> PipePick {
    let d = run_defaults("pipe", system, "", "us", None);
    let mat = d.get("mat").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let cls = d.get("cls").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let slope = d.get("slope").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let sizes = sizes_for(&mat, &cls, None);
    let mut s = label.trim().to_string();
    s = s.replace(['”', '"'], "");
    let lower = s.to_ascii_lowercase();
    if lower.ends_with("in.") {
        s = s[..s.len() - 4].trim_end().to_string();
    } else if lower.ends_with("in") {
        s = s[..s.len() - 2].trim_end().to_string();
    }
    // ^(\d+)\s+(\d+\/\d+)$ → $1-$2
    if let Some((a, b)) = s.split_once(char::is_whitespace) {
        let (a, b) = (a.trim(), b.trim());
        if !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()) && b.contains('/') && b.chars().all(|c| c.is_ascii_digit() || c == '/') {
            s = format!("{a}-{b}");
        }
    }
    if sizes.contains(&s) {
        return PipePick { mat, cls, size: Some(s), slope };
    }
    let sl = s.to_ascii_lowercase();
    if let Some(rest) = sl.strip_prefix("dn")
        && !rest.is_empty()
        && rest.chars().all(|c| c.is_ascii_digit())
        && let Ok(dn) = rest.parse::<f64>()
    {
        if let Some(hit) = sizes.iter().find(|x| pipe_size(&mat, &cls, x, None).and_then(|p| p.dn) == Some(dn)) {
            return PipePick { mat, cls, size: Some(hit.clone()), slope };
        }
    }
    // ø/Ø/od N mm, or N mm
    let mut od_mm: Option<f64> = None;
    let t = s.trim();
    let tl = t.to_ascii_lowercase();
    let strip_prefixes = ["ø", "od"];
    for pre in strip_prefixes {
        if let Some(rest) = tl.strip_prefix(pre) {
            let rest = rest.trim_start();
            let rest = if let Some(r) = rest.strip_suffix("mm") { r.trim_end() } else { rest };
            if let Ok(v) = rest.parse::<f64>() {
                od_mm = Some(v);
            }
        }
    }
    if od_mm.is_none()
        && let Some(rest) = tl.strip_suffix("mm")
        && let Ok(v) = rest.trim_end().parse::<f64>()
    {
        od_mm = Some(v);
    }
    if let Some(want) = od_mm
        && !sizes.is_empty()
    {
        let od_of = |x: &str| -> f64 { pipe_size(&mat, &cls, x, None).map(|p| p.od).unwrap_or(0.0) * IN };
        let best = sizes.iter().fold(&sizes[0], |b, x| if (od_of(x) - want).abs() < (od_of(b) - want).abs() { x } else { b });
        if (od_of(best) - want).abs() <= 3.0 {
            return PipePick { mat, cls, size: Some(best.clone()), slope };
        }
    }
    PipePick { mat, cls, size: None, slope }
}

struct DuctPick {
    shape: &'static str,
    flex: bool,
    w: f64,
    h: f64,
}

fn duct_size_for(size: Option<&J>, kind_opt: Option<&str>, mode: Option<&str>) -> Option<DuctPick> {
    let raw = s_of(size);
    let mut s = raw.trim().to_string();
    let lower = s.to_ascii_lowercase();
    for suf in ["mm", "in", "\""] {
        if lower.ends_with(suf) {
            s = s[..s.len() - suf.len()].trim_end().to_string();
            break;
        }
    }
    // rect: N x M
    let rect: Option<(f64, f64)> = s
        .split_once(['x', 'X', '×', '*'])
        .and_then(|(a, b)| a.trim().parse::<f64>().ok().zip(b.trim().parse::<f64>().ok()).filter(|(a, b)| a.is_finite() && b.is_finite()));
    // round: [ø|Ø|d|dia.] N
    let mut r = s.trim();
    for pre in ["ø", "Ø", "dia.", "dia", "d"] {
        if let Some(rest) = r.strip_prefix(pre) {
            r = rest.trim_start();
            break;
        }
    }
    let round: Option<f64> = r.parse::<f64>().ok().filter(|v| v.is_finite());
    let kind: &str = match kind_opt.filter(|k| !k.is_empty()) {
        Some(k) => k,
        None => {
            if mode == Some("flex") {
                "flex"
            } else if rect.is_some() {
                "rect"
            } else {
                "round"
            }
        }
    };
    if kind == "rect" {
        let (w, h) = rect?;
        return Some(DuctPick { shape: "rect", flex: false, w, h });
    }
    let d = round?;
    Some(DuctPick { shape: "round", flex: kind == "flex", w: d, h: d })
}

// ---------------------------------------------------------------------------------------------------------------- the plan
/// One thing left out: what, the language key why, and how many.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Skipped {
    pub what: String,
    pub why: &'static str,
    pub n: usize,
}

/// An equipment spec for the run model (`place_equipment`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Eq2dSpec {
    pub kind: String,
    pub values: BTreeMap<String, J>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub rot: f64,
    pub tag: String,
    pub guid: String,
    pub eq2d: String,
}

/// One in-line valve of a run: where along it (mm) and its kind.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunValve2d {
    pub s: f64,
    pub kind: String,
}

/// A run spec for the run model: kind, system, points, ends, joined, valves; pipes carry mat/cls/size/slope, ducts
/// shape/flex/w/h/flow.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Run2dSpec {
    pub kind: &'static str,
    pub system: String,
    pub points: Vec<[f64; 3]>,
    pub ends: [Option<SpecEnd>; 2],
    pub joined: [bool; 2],
    pub mat: Option<String>,
    pub cls: Option<String>,
    pub size: Option<String>,
    pub slope: Option<f64>,
    pub shape: Option<String>,
    pub flex: Option<bool>,
    pub w: Option<f64>,
    pub h: Option<f64>,
    pub flow: Option<f64>,
    pub valves: Vec<RunValve2d>,
}

/// The plan's counts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Summary {
    pub equipment: usize,
    pub runs: usize,
    pub joined: usize,
    pub valves: usize,
    pub flex: usize,
    pub pipes: usize,
    pub ducts: usize,
    pub skipped: usize,
}

/// `planFrom2d`'s answer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan2d {
    pub equipment: Vec<Eq2dSpec>,
    pub runs: Vec<Run2dSpec>,
    pub skipped: Vec<Skipped>,
    pub summary: Summary,
}

/// `planFrom2d`'s options.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan2dOpt {
    pub units_mm: Option<f64>,
    pub z_duct: Option<f64>,
    pub z_pipe: Option<f64>,
    pub z_equip: Option<BTreeMap<String, f64>>,
}

#[derive(Clone)]
struct SymIn {
    sym: String,
    kind: String,
    at: [f64; 2],
    gap: f64,
}

struct EqIn {
    spec: Eq2dSpec,
    map_kind: &'static str,
    ports: Vec<PlacedPort>,
    c2d: [f64; 2],
    rot2d: f64,
    ab: [f64; 2],
    half: [f64; 3],
}

#[derive(Clone)]
struct RunIn {
    kind: &'static str,
    system: String,
    points: Vec<[f64; 3]>,
    ends: [Option<SpecEnd>; 2],
    joined: [bool; 2],
    mat: Option<String>,
    cls: Option<String>,
    size: Option<String>,
    slope: Option<f64>,
    shape: Option<String>,
    flex: Option<bool>,
    w: Option<f64>,
    h: Option<f64>,
    flow: Option<f64>,
    r2d: String,
    syms: Vec<SymIn>,
    port_at: [Option<[f64; 3]>; 2],
    valves: Vec<RunValve2d>,
}

fn run_for_layout(r: &RunIn) -> Run {
    Run {
        id: 0.0,
        guid: r.r2d.clone(),
        storey: None,
        kind: r.kind.to_string(),
        system: r.system.clone(),
        points: r.points.clone(),
        mat: r.mat.clone().unwrap_or_default(),
        cls: r.cls.clone().unwrap_or_default(),
        size: r.size.clone().unwrap_or_default(),
        shape: r.shape.clone().unwrap_or_else(|| "round".to_string()),
        flex: r.flex.unwrap_or(false),
        w: r.w.unwrap_or(0.0),
        h: r.h.unwrap_or(0.0),
        slope: r.slope.unwrap_or(0.0),
        flow: r.flow.unwrap_or(0.0),
        role: String::new(),
        junction: None,
        valves: r.valves.iter().map(|v| RunValve { s: v.s, kind: v.kind.clone(), fam: None, kpa: None }).collect(),
        ends: [
            r.ends[0].as_ref().map(|e| RunEnd { eq: e.eq.clone(), port: e.port.clone() }),
            r.ends[1].as_ref().map(|e| RunEnd { eq: e.eq.clone(), port: e.port.clone() }),
        ],
        instruments: Vec::new(),
        instruments_set: false,
        insulation: 0.0,
        spool_max: 0.0,
        line: String::new(),
        open_why: String::new(),
        open_why_set: false,
        field_welds: Vec::new(),
        parts: Vec::new(),
    }
}

/// `okAlone(r)`: the run lays out on its own (its valves included).
fn ok_alone(r: &RunIn) -> bool {
    let run = run_for_layout(r);
    let mut prs = vec![plan_run(&run, None)];
    plan_layout(&mut prs).is_ok()
}

/// Valves of one run must not lie in one another.
fn apart(valves: &[RunValve2d], r: &RunIn) -> bool {
    if r.kind != "pipe" {
        return true;
    }
    let run = run_for_layout(r);
    let od = section_of(&run, None).map(|s| s.od.unwrap_or(s.w)).unwrap_or(f64::NAN);
    for i in 0..valves.len() {
        if i == 0 {
            continue;
        }
        let a = inline_length(&valves[i].kind, od);
        let b = inline_length(&valves[i - 1].kind, od);
        if valves[i].s - valves[i - 1].s < (a + b) / 2.0 {
            return false;
        }
    }
    true
}

/// `planFrom2d(entities, o)`: the 3D plan from a CadCraft MEP drawing's normalised 2D objects.
pub fn plan_from2d(entities: &[J], o: &Plan2dOpt) -> Plan2d {
    let k = o.units_mm.filter(|v| v.is_finite() && *v != 0.0).unwrap_or(1.0);
    let z_duct = o.z_duct.filter(|v| v.is_finite()).unwrap_or(2700.0);
    let z_pipe = o.z_pipe.filter(|v| v.is_finite()).unwrap_or(300.0);
    let z_equip = o.z_equip.clone().unwrap_or_default();
    let mut skipped: Vec<Skipped> = Vec::new();
    let mut skip = |skipped: &mut Vec<Skipped>, what: &str, why: &'static str| {
        if let Some(s) = skipped.iter_mut().find(|s| s.what == what && s.why == why) {
            s.n += 1;
        } else {
            skipped.push(Skipped { what: what.to_string(), why, n: 1 });
        }
    };
    let mut equipment: Vec<EqIn> = Vec::new();
    let mut by_uid: BTreeMap<String, usize> = BTreeMap::new();
    // insertion order: a Vec of (id, rec, cls, edges)
    struct Group {
        rec: J,
        cls: Vec<J>,
        edges: Vec<Edge>,
    }
    let mut runs_in: Vec<(String, Group)> = Vec::new();
    let mut syms_in: BTreeMap<String, Vec<SymIn>> = BTreeMap::new();
    for e in entities {
        let Some(m) = get(e, "mep") else { continue };
        if !is_object(m) {
            continue;
        }
        let role = m.get("role").and_then(|v| v.as_str()).unwrap_or("");
        if role == "equip" {
            let eq = s_of(m.get("eq"));
            let Some(map) = map_eq(&eq) else {
                skip(&mut skipped, if eq.is_empty() { "?" } else { &eq }, "mep.f2d.why.nokind");
                continue;
            };
            let p = m.get("p");
            let params = m.get("params");
            let pick = |first: Option<&J>, param_keys: &[&str]| -> f64 {
                if let Some(v) = first.and_then(jnum_opt) {
                    return v;
                }
                for pk in param_keys {
                    if let Some(v) = params.and_then(|pr| pr.get(*pk)).and_then(jnum_opt) {
                        return v;
                    }
                }
                0.0
            };
            let a = pick(p.and_then(|p| p.get("a")), &["length", "width", "outlets", "diameter"]);
            let b = pick(p.and_then(|p| p.get("b")), &["depth", "width"]);
            let vals2d = (map.values)(a, b);
            let rot = num(get(e, "rot"), 0.0);
            let (c, s) = (rot.cos(), rot.sin());
            let at = map.at.map(|f| f(a, b)).unwrap_or([0.0, 0.0]);
            let x = num(get(e, "x"), 0.0) * k + (at[0] * c - at[1] * s);
            let y = num(get(e, "y"), 0.0) * k + (at[0] * s + at[1] * c);
            let mut values: BTreeMap<String, J> = equipment_defaults(map.kind).unwrap_or_default();
            for (kk, v) in vals2d {
                values.insert(kk, v);
            }
            let z_rec = m.get("z").and_then(jnum_opt);
            let z = z_rec.or_else(|| z_equip.get(&eq).copied()).or_else(|| equipment_z(map.kind)).or_else(|| mount_z(&eq)).unwrap_or(0.0);
            let tag_full = s_of(m.get("tag"));
            let tag: String = tag_full.chars().take(40).collect();
            let guid = ifc_guid();
            if !KINDS.contains(&map.kind) {
                skip(&mut skipped, &eq, "mep.f2d.why.nokind");
                continue;
            }
            let ports = match ports_at(map.kind, &values, x, y, z, rot * R2D + map.turn) {
                Ok(ps) => ps,
                Err(_) => {
                    skip(&mut skipped, &eq, "mep.f2d.why.size");
                    continue;
                }
            };
            let idx = equipment.len();
            equipment.push(EqIn {
                spec: Eq2dSpec { kind: map.kind.to_string(), values, x, y, z, rot: rot * R2D + map.turn, tag, guid, eq2d: eq.clone() },
                map_kind: map.kind,
                ports,
                c2d: [num(get(e, "x"), 0.0) * k, num(get(e, "y"), 0.0) * k],
                rot2d: rot,
                ab: [a, b],
                half: (map.half)(a, b),
            });
            for key in [m.get("uid"), m.get("id"), m.get("u"), get(e, "id"), get(e, "key"), get(e, "handle")] {
                if let Some(k) = key
                    && let Some(kstr) = jkey(k)
                {
                    by_uid.insert(kstr, idx);
                }
            }
        } else if role == "cl" || role == "edge" {
            let id = s_of(m.get("r"));
            if !runs_in.iter().any(|(i, _)| *i == id) {
                runs_in.push((id.clone(), Group { rec: m.clone(), cls: Vec::new(), edges: Vec::new() }));
            }
            let g = runs_in.iter_mut().find(|(i, _)| *i == id).map(|(_, g)| g);
            if let Some(g) = g {
                if role == "cl" {
                    g.cls.push(e.clone());
                } else if e.get("type").and_then(|v| v.as_str()) == Some("line") && num(m.get("o"), 0.0) > 0.0 {
                    g.edges.push(Edge {
                        x1: num(e.get("x1"), 0.0),
                        y1: num(e.get("y1"), 0.0),
                        x2: num(e.get("x2"), 0.0),
                        y2: num(e.get("y2"), 0.0),
                    });
                }
            }
        } else if role == "sym" {
            let sym = s_of(m.get("sym"));
            let id = s_of(m.get("r"));
            let Some(kind) = sym_valve(&sym) else {
                skip(&mut skipped, if sym.is_empty() { "symbol" } else { &sym }, "mep.f2d.why.sym");
                continue;
            };
            if id.is_empty() {
                skip(&mut skipped, &sym, "mep.f2d.why.symfree");
                continue;
            }
            syms_in.entry(id).or_default().push(SymIn {
                sym,
                kind: kind.to_string(),
                at: [num(get(e, "x"), 0.0) * k, num(get(e, "y"), 0.0) * k],
                gap: num(m.get("gap"), 0.0),
            });
        }
        // elbows, joints, run ends, flow arrows, tags: part of how a run is drawn, not read
    }

    // 2D footprint test: is a point (mm, drawing) on or beside this piece of equipment?
    let near = |q: [f64; 2], eq: &EqIn| -> bool {
        let dx = q[0] - eq.c2d[0];
        let dy = q[1] - eq.c2d[1];
        let (c, s) = ((-eq.rot2d).cos(), (-eq.rot2d).sin());
        let lx = dx * c - dy * s;
        let ly = dx * s + dy * c;
        let [hx, y0, y1] = eq.half;
        lx.abs() <= hx + 130.0 && ly >= crate::js::min(y0, y1) - 130.0 && ly <= crate::js::max(y0, y1) + 130.0
    };
    let mut taken: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut runs: Vec<RunIn> = Vec::new();
    for (id, g) in &runs_in {
        let m = &g.rec;
        let is_duct = m.get("k").and_then(|v| v.as_str()) == Some("duct");
        let label: &str = if is_duct { "duct" } else { "pipe" };
        let syms: Vec<SymIn> = syms_in.get(id).cloned().unwrap_or_default();
        let pieces: Vec<Vec<[f64; 2]>> = g
            .cls
            .iter()
            .map(|c| {
                if c.get("type").and_then(|v| v.as_str()) == Some("poly") {
                    pts_of(c.get("pts"))
                } else {
                    vec![[num(c.get("x1"), 0.0), num(c.get("y1"), 0.0)], [num(c.get("x2"), 0.0), num(c.get("y2"), 0.0)]]
                }
            })
            .filter(|q| q.len() >= 2)
            .collect();
        let mut p2: Option<Vec<[f64; 2]>> = None;
        if !pieces.is_empty() {
            let gap = if !syms.is_empty() { syms.iter().map(|s| s.gap).fold(f64::NEG_INFINITY, f64::max) * 1.5 + 2.0 } else { 2.0 };
            p2 = Some(join_pieces(&pieces, gap));
        } else if !g.edges.is_empty() {
            let edges: Vec<Edge> = if !syms.is_empty() { in_order(&g.edges) } else { g.edges.clone() };
            p2 = centre_from_edges(&edges, num(m.get("w"), 0.0));
        }
        let p2 = p2.map(dedupe);
        let Some(p2) = p2.filter(|p| p.len() >= 2) else {
            skip(&mut skipped, &format!("{label} {}", s_of(m.get("svc"))), "mep.f2d.why.geometry");
            continue;
        };
        let p2k: Vec<[f64; 2]> = simplify(&p2, 0.5).into_iter().map(|q| [q[0] * k, q[1] * k]).collect();
        let svc_raw = s_of(m.get("svc"));
        let svc_up = svc_raw.to_ascii_uppercase();
        let system = service_system(&svc_up);
        let good = match system {
            Some(sys) => {
                if is_duct {
                    DUCT_SYSTEMS.contains(&sys)
                } else {
                    PIPE_SYSTEMS.contains(&sys)
                }
            }
            None => false,
        };
        if !good {
            let what = format!("{label} {}", if svc_raw.is_empty() { "?" } else { &svc_raw });
            skip(&mut skipped, &what, "mep.f2d.why.service");
            continue;
        }
        let system = system.unwrap_or("supply");
        let z = m.get("z").and_then(jnum_opt).unwrap_or(if is_duct { z_duct } else { z_pipe });
        let mut r = RunIn {
            kind: if is_duct { "duct" } else { "pipe" },
            system: system.to_string(),
            points: p2k.iter().map(|q| [q[0], q[1], z]).collect(),
            ends: [None, None],
            joined: [false, false],
            mat: None,
            cls: None,
            size: None,
            slope: None,
            shape: None,
            flex: None,
            w: None,
            h: None,
            flow: None,
            r2d: id.clone(),
            syms: syms.clone(),
            port_at: [None, None],
            valves: Vec::new(),
        };
        if is_duct {
            let kind_opt = m.get("kind").and_then(|v| v.as_str());
            let mode_opt = m.get("mode").and_then(|v| v.as_str());
            let ds = duct_size_for(m.get("size"), kind_opt, mode_opt);
            match ds {
                Some(ds) if ds.w >= 50.0 && ds.h >= 50.0 => {
                    r.shape = Some(ds.shape.to_string());
                    r.flex = Some(ds.flex);
                    r.w = Some(ds.w);
                    r.h = Some(ds.h);
                    r.flow = Some(0.0);
                }
                _ => {
                    skip(&mut skipped, &format!("duct {}", s_of(m.get("size"))), "mep.f2d.why.size");
                    continue;
                }
            }
        } else {
            let d = pipe_size_for(&s_of(m.get("size")), system);
            match d.size {
                Some(sz) => {
                    r.mat = Some(d.mat);
                    r.cls = Some(d.cls);
                    r.size = Some(sz);
                    r.slope = Some(d.slope);
                }
                None => {
                    skip(&mut skipped, &format!("pipe {}", s_of(m.get("size"))), "mep.f2d.why.size");
                    continue;
                }
            }
        }
        // joined to the equipment port it ended on: the port the record names, else the nearest free one within the piece
        for ei in 0..2usize {
            let rec = m.get("ends").and_then(|v| v.as_array()).and_then(|a| a.get(ei)).filter(|v| v.is_object());
            let p = if ei == 0 { p2k[0] } else { p2k[p2k.len() - 1] };
            let mut eq_idx: Option<usize> = rec.and_then(|r| r.get("eq")).and_then(jkey).and_then(|uid| by_uid.get(&uid).copied());
            // the placed port (its at in the storey's plan mm), never the local one
            let mut port: Option<PlacedPort> = None;
            if let Some(i) = eq_idx
                && let Some(rp) = rec.and_then(|r| r.get("port"))
                && let Some(nm) = port_name(&equipment[i].spec.eq2d, &s_of(Some(rp)))
            {
                port = equipment[i].ports.iter().find(|q| q.port.name == nm).cloned();
            }
            if port.is_none() {
                eq_idx = equipment.iter().position(|x| {
                    near(p, x)
                        && x.ports.iter().any(|q| q.port.kind == r.kind && !taken.contains(&format!("{}#{}", x.spec.guid, q.port.name)))
                });
                if let Some(i) = eq_idx {
                    let eq = &equipment[i];
                    let prefer = |q: &PlacedPort| -> i32 { if q.port.system == system { 0 } else { 1 } };
                    let dist = |q: &PlacedPort| -> f64 { (q.at[0] - p[0]).hypot(q.at[1] - p[1]) };
                    let mut cand: Vec<&PlacedPort> = eq
                        .ports
                        .iter()
                        .filter(|q| q.port.kind == r.kind && !taken.contains(&format!("{}#{}", eq.spec.guid, q.port.name)))
                        .collect();
                    cand.sort_by(|a, b| prefer(a).cmp(&prefer(b)).then(dist(a).partial_cmp(&dist(b)).unwrap_or(std::cmp::Ordering::Equal)));
                    port = cand.first().map(|q| (*q).clone());
                }
            }
            if let (Some(i), Some(pt)) = (eq_idx, port)
                && pt.port.kind == r.kind
            {
                let eq = &equipment[i];
                r.ends[ei] = Some(SpecEnd { eq: eq.spec.guid.clone(), port: pt.port.name.clone() });
                r.joined[ei] = true;
                taken.insert(format!("{}#{}", eq.spec.guid, pt.port.name));
                r.port_at[ei] = Some(pt.at);
            }
        }
        runs.push(r);
    }
    // each run, with the jog to its ports, must lay out: else the jog goes and the run stays where it was drawn (not joined)
    let with_jog = |r: &RunIn| -> Vec<[f64; 3]> {
        let mut pts: Vec<[f64; 3]> = r.points.clone();
        if let Some(a) = r.port_at[0] {
            pts.insert(0, a);
        }
        if let Some(b) = r.port_at[1] {
            pts.push(b);
        }
        let mut out: Vec<[f64; 3]> = Vec::new();
        for (i, q) in pts.iter().enumerate() {
            if i == 0 || (q[0] - pts[i - 1][0]).hypot(q[1] - pts[i - 1][1]).hypot(q[2] - pts[i - 1][2]) > 2.0 {
                out.push(*q);
            }
        }
        out
    };
    // a run that starts or ends right under / over its port (a ceiling diffuser) takes the port as its end point instead
    let snap_ends = |r: &RunIn| -> Vec<[f64; 3]> {
        let mut pts = r.points.clone();
        if let Some(a) = r.port_at[0]
            && (pts[0][0] - a[0]).hypot(pts[0][1] - a[1]) < 5.0
        {
            pts[0] = a;
        }
        let n = pts.len() - 1;
        if let Some(b) = r.port_at[1]
            && (pts[n][0] - b[0]).hypot(pts[n][1] - b[1]) < 5.0
        {
            pts[n] = b;
        }
        pts
    };
    let mut final_runs: Vec<RunIn> = Vec::new();
    for r in &runs {
        let plain = r.clone();
        let mut jog = r.clone();
        jog.points = with_jog(r);
        let mut snap = r.clone();
        snap.points = snap_ends(r);
        let mut use_r: Option<RunIn> = None;
        let mut why: Option<(&'static str, &'static str)> = None;
        if jog.points.len() >= 2 && ok_alone(&jog) {
            use_r = Some(jog);
        } else if ok_alone(&snap) {
            use_r = Some(snap);
        } else if ok_alone(&plain) {
            why = Some((if r.kind == "duct" { "duct " } else { "pipe " }, "mep.f2d.why.notjoined"));
            let mut p = plain;
            p.ends = [None, None];
            p.joined = [false, false];
            use_r = Some(p);
        }
        let Some(mut use_r) = use_r else {
            let what = format!("{} {}", if r.kind == "duct" { "duct" } else { "pipe " }.trim_end(), r.system);
            let key = if r.kind == "duct" { "mep.f2d.why.layout" } else { "mep.f2d.why.layout" };
            skip(&mut skipped, &what, key);
            continue;
        };
        use_r.port_at = [None, None];
        if let Some((prefix, why_key)) = why {
            // the run stays where it was drawn, not joined
            let what = format!("{prefix}{}", r.system);
            skip(&mut skipped, &what, why_key);
        }
        // the run's valves, each where its symbol was drawn, else the nearest place along the pipe where it fits
        use_r.valves = Vec::new();
        for v in &use_r.syms {
            let s0 = along_run(&use_r.points, v.at);
            let mut placed: Option<f64> = None;
            let mut d = 0.0_f64;
            while d <= 1500.0 && placed.is_none() {
                if let Some(s0) = s0 {
                    let trials: Vec<f64> = if d > 0.0 { vec![s0 - d, s0 + d] } else { vec![s0] };
                    for s in trials {
                        if s <= 0.0 {
                            continue;
                        }
                        let mut trial: Vec<RunValve2d> = use_r.valves.clone();
                        trial.push(RunValve2d { s: crate::js::round(s * 1000.0) / 1000.0, kind: v.kind.clone() });
                        trial.sort_by(|a, b| a.s.partial_cmp(&b.s).unwrap_or(std::cmp::Ordering::Equal));
                        let mut cand = use_r.clone();
                        cand.valves = trial.clone();
                        if apart(&trial, &use_r) && ok_alone(&cand) {
                            use_r.valves = trial;
                            placed = Some(d);
                            break;
                        }
                    }
                } else {
                    break;
                }
                d += 25.0;
            }
            if placed.is_none() {
                skip(&mut skipped, &v.sym, "mep.f2d.why.valvefit");
            }
        }
        final_runs.push(use_r);
    }
    for (id, list) in &syms_in {
        if !final_runs.iter().any(|r| r.r2d == *id) {
            for v in list {
                skip(&mut skipped, &v.sym, "mep.f2d.why.valvefit");
            }
        }
    }
    // all together: a run that makes the whole fail goes (one at a time, at most the number of runs)
    let mut all: Vec<RunIn> = final_runs.clone();
    let mut i = 0usize;
    while i < final_runs.len() && !all.is_empty() {
        let prs: Vec<_> = all.iter().map(|r| plan_run(&run_for_layout(r), None)).collect();
        let mut prs = prs;
        match plan_layout(&mut prs) {
            Ok(_) => break,
            Err(refusal) => {
                let bad_guid = refusal.detail.as_ref().map(|d| d.run.clone());
                let bad_r2d = bad_guid.and_then(|g| all.iter().find(|r| r.r2d == g).map(|r| r.r2d.clone()));
                match bad_r2d {
                    Some(r2d) => {
                        let has_valves = all.iter().find(|r| r.r2d == r2d).map(|r| !r.valves.is_empty()).unwrap_or(false);
                        if has_valves {
                            // its valves go before the run does
                            if let Some(r) = all.iter_mut().find(|r| r.r2d == r2d) {
                                let kinds: Vec<String> = r.valves.iter().map(|v| v.kind.clone()).collect();
                                for kk in kinds {
                                    skip(&mut skipped, &kk, "mep.f2d.why.valvefit");
                                }
                                r.valves.clear();
                            }
                            continue;
                        }
                        if let Some(pos) = all.iter().position(|r| r.r2d == r2d) {
                            let bad = all.remove(pos);
                            let what = format!("{} {}", if bad.kind == "duct" { "duct" } else { "pipe" }, bad.system);
                            skip(&mut skipped, &what, "mep.f2d.why.layout");
                        }
                        i += 1;
                    }
                    None => {
                        skip(&mut skipped, "runs", "mep.f2d.why.layout");
                        all.clear();
                        break;
                    }
                }
            }
        }
    }
    // a terminal's round neck takes the size of the duct run that ends on it (the diffuser's neck follows the drawing's duct)
    for e in equipment.iter_mut() {
        if e.spec.kind != "diffuser_round" && e.spec.kind != "diffuser" {
            continue;
        }
        let r = all.iter().find(|x| {
            x.kind == "duct"
                && x.shape.as_deref() == Some("round")
                && x.ends.iter().flatten().any(|en| en.eq == e.spec.guid && en.port == "neck")
        });
        let lim = if e.spec.kind == "diffuser" {
            e.spec.values.get("face").and_then(|v| v.as_f64())
        } else {
            e.spec.values.get("diameter").and_then(|v| v.as_f64())
        };
        if let (Some(r), Some(lim)) = (r, lim)
            && r.w.unwrap_or(0.0) + 50.0 <= lim
        {
            e.spec.values.insert("neck".into(), jn(r.w.unwrap_or(0.0)));
        }
    }
    let joined_n: usize = all.iter().map(|r| r.joined.iter().filter(|b| **b).count()).sum();
    let valves_n: usize = all.iter().map(|r| r.valves.len()).sum();
    let flat = |mut r: RunIn| -> Run2dSpec {
        Run2dSpec {
            kind: r.kind,
            system: std::mem::take(&mut r.system),
            points: std::mem::take(&mut r.points),
            ends: [r.ends[0].clone(), r.ends[1].clone()],
            joined: r.joined,
            mat: r.mat.take(),
            cls: r.cls.take(),
            size: r.size.take(),
            slope: r.slope.take(),
            shape: r.shape.take(),
            flex: r.flex.take(),
            w: r.w.take(),
            h: r.h.take(),
            flow: r.flow.take(),
            valves: std::mem::take(&mut r.valves),
        }
    };
    let runs_out: Vec<Run2dSpec> = all.into_iter().map(flat).collect();
    let skipped_n: usize = skipped.iter().map(|s| s.n).sum();
    let summary = Summary {
        equipment: equipment.len(),
        runs: runs_out.len(),
        joined: joined_n,
        valves: valves_n,
        flex: runs_out.iter().filter(|r| r.flex == Some(true)).count(),
        pipes: runs_out.iter().filter(|r| r.kind == "pipe").count(),
        ducts: runs_out.iter().filter(|r| r.kind == "duct").count(),
        skipped: skipped_n,
    };
    Plan2d { equipment: equipment.into_iter().map(|e| e.spec).collect(), runs: runs_out, skipped, summary }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ent(v: J) -> J {
        v
    }

    /// JSON equality with numbers compared as f64 (serde_json tells 100 from 100.0).
    fn jv_eq(a: &J, b: &J) -> bool {
        match (a, b) {
            (J::Number(x), J::Number(y)) => x.as_f64() == y.as_f64(),
            (J::String(x), J::String(y)) => x == y,
            (J::Bool(x), J::Bool(y)) => x == y,
            (J::Null, J::Null) => true,
            (J::Array(x), J::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| jv_eq(p, q)),
            (J::Object(x), J::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| jv_eq(v, w))),
            _ => false,
        }
    }

    fn maps_eq(vals: &BTreeMap<String, J>, want: &J) -> bool {
        let mut g = serde_json::Map::new();
        for (k, v) in vals {
            g.insert(k.clone(), v.clone());
        }
        jv_eq(&J::Object(g), want)
    }

    #[test]
    fn from2d_plan_as_the_js_oracle() {
        // helpers
        assert_eq!(units_mm_of(Some(4.0)), 1.0);
        assert_eq!(units_mm_of(Some(1.0)), 25.4);
        assert_eq!(units_mm_of(Some(5.0)), 10.0);
        assert_eq!(units_mm_of(None), 1.0);
        assert_eq!(manifold_port("flow 3").as_deref(), Some("flow-3"));
        assert_eq!(manifold_port("return 12").as_deref(), Some("return-12"));
        assert_eq!(manifold_port("flow in").as_deref(), Some("main-flow"));
        assert_eq!(manifold_port("return out").as_deref(), Some("main-return"));
        assert_eq!(manifold_port("something").as_deref(), None);
        assert_eq!(port_name("manifold", "flow 1").as_deref(), Some("flow-1"));
        assert_eq!(port_name("radiator", "flow").as_deref(), Some("flow"));
        assert_eq!(port_name("boiler", "flow").as_deref(), Some("supply"));
        assert_eq!(port_name("radiator", "bogus"), None);
        assert_eq!(service_system("HF"), Some("hhw"));
        assert_eq!(service_system("SA"), Some("supply"));
        assert_eq!(service_system("XX"), None);
        assert_eq!(sym_valve("trv"), Some("trv"));
        assert_eq!(sym_valve("damper"), Some("damper-volume"));
        assert_eq!(sym_valve("nope"), None);
        let g = ifc_guid();
        let h = ifc_guid();
        assert_eq!(g.len(), 22);
        assert!(g != h);
        assert!("0123".contains(g.chars().next().unwrap()));
        // recordOf: an xdata record under CC_MEPDRAFT, its JSON cut into 1000 strings with the CCDATA head
        let e = ent(json!({
            "type": "insert", "x": 1, "y": 2, "xd": {"CC_MEPDRAFT": [[1000, "CCDATA"], [1070, 3], [1070, 1], [1000, "{\"role\":\"equip\",\"eq\":\"tank\","], [1000, "\"p\":{\"a\":500}}"]]}
        }));
        let r = record_of(&e).expect("a record");
        assert_eq!(r.get("role").and_then(|v| v.as_str()), Some("equip"));
        assert_eq!(r.get("eq").and_then(|v| v.as_str()), Some("tank"));
        assert_eq!(r.pointer("/p/a").and_then(|v| v.as_f64()), Some(500.0));
        // xd.mepdraft = { data } and the record sitting as e.mep
        assert_eq!(
            record_of(&json!({"xd": {"mepdraft": {"data": {"role": "sym"}}}}))
                .and_then(|r| r.get("role").and_then(|v| v.as_str()).map(String::from)),
            Some("sym".to_string())
        );
        assert_eq!(
            record_of(&json!({"mep": {"role": "cl"}})).and_then(|r| r.get("role").and_then(|v| v.as_str()).map(String::from)),
            Some("cl".to_string())
        );
        assert!(record_of(&json!({"type": "LINE"})).is_none());
        // entitiesFromJson: { entities: [...] }, records merged in, those without a record left out
        let text = r#"{"entities": [{"type": "insert", "x": 5, "y": 6, "mep": {"role": "equip", "eq": "radiator", "p": {"a": 1000, "b": 100}}}, {"type": "LINE"}]}"#;
        let ents = entities_from_json(text).expect("a list");
        assert_eq!(ents.len(), 1);
        assert_eq!(ents[0].get("x").and_then(|v| v.as_f64()), Some(5.0));
        assert!(entities_from_json("nope").is_none());

        // the JS oracle (node, app/mep/from2d.js planFrom2d on the same entities)
        let entities = vec![
            json!({"type": "insert", "x": 0, "y": 0, "rot": 0, "mep": {"role": "equip", "eq": "radiator", "p": {"a": 1000, "b": 100}, "uid": "R1"}}),
            json!({"type": "insert", "x": 3000, "y": 0, "rot": 0, "mep": {"role": "equip", "eq": "manifold", "p": {"a": 6}, "uid": "M1"}}),
            json!({"type": "insert", "x": 2000, "y": 4200, "rot": 0, "mep": {"role": "equip", "eq": "diffuser_round", "p": {"a": 400}, "uid": "DF1"}}),
            json!({"type": "poly", "pts": [{"x": 3000, "y": 0}, {"x": 2000, "y": 0}, {"x": 2000, "y": 200}], "mep": {"role": "cl", "r": "P1", "k": "pipe", "mode": "single", "svc": "HF", "size": "3/4\"", "ends": [{"eq": "M1", "port": "flow 3"}, {"eq": "R1", "port": "flow"}]}}),
            json!({"type": "poly", "pts": [{"x": -1000, "y": 500}, {"x": 0, "y": 500}, {"x": 0, "y": 1000}], "mep": {"role": "cl", "r": "P2", "k": "pipe", "mode": "single", "svc": "HF", "size": "22 mm"}}),
            json!({"type": "insert", "x": -500, "y": 500, "mep": {"role": "sym", "sym": "trv", "r": "P2", "gap": 20, "svc": "HF", "size": "22 mm"}}),
            json!({"type": "poly", "pts": [{"x": 0, "y": 3000}, {"x": 2000, "y": 3000}, {"x": 2000, "y": 4000}], "mep": {"role": "cl", "r": "D1", "k": "duct", "mode": "single", "svc": "SA", "size": "ø200"}}),
            json!({"type": "line", "x1": 0, "y1": -2000, "x2": 1000, "y2": -2000, "mep": {"role": "edge", "o": 1, "w": 200, "r": "D2", "k": "duct", "mode": "double", "svc": "SA", "size": "400x200"}}),
            json!({"type": "insert", "x": 9000, "y": 9000, "rot": 0, "mep": {"role": "equip", "eq": "no_such", "p": {"a": 10}, "uid": "X1"}}),
            json!({"type": "poly", "pts": [{"x": 0, "y": 0}, {"x": 100, "y": 0}], "mep": {"role": "cl", "r": "P9", "k": "pipe", "mode": "single", "svc": "XX", "size": "1\""}}),
            json!({"type": "insert", "x": 5000, "y": 5000, "mep": {"role": "sym", "sym": "nope", "r": "D1", "gap": 10}}),
        ];
        let plan = plan_from2d(&entities, &Plan2dOpt { units_mm: Some(1.0), ..Plan2dOpt::default() });
        assert_eq!(plan.equipment.len(), 3);
        let e0 = &plan.equipment[0];
        assert_eq!(
            (e0.kind.as_str(), e0.x, e0.y, e0.z, e0.rot, e0.tag.as_str(), e0.eq2d.as_str()),
            ("radiator", 0.0, 0.0, 150.0, 0.0, "", "radiator")
        );
        assert!(
            maps_eq(&e0.values, &json!({"length": 1000, "height": 600, "depth": 100, "size": "1/2", "system": "hhw"})),
            "{:?}",
            e0.values
        );
        let e1 = &plan.equipment[1];
        assert_eq!((e1.kind.as_str(), e1.x, e1.y, e1.z, e1.rot, e1.eq2d.as_str()), ("manifold", 3000.0, -100.0, 300.0, 0.0, "manifold"));
        assert!(
            maps_eq(&e1.values, &json!({"outlets": "6", "pitch": 100, "main": "1", "size": "1/2", "system": "hhw"})),
            "{:?}",
            e1.values
        );
        let e2 = &plan.equipment[2];
        assert_eq!(
            (e2.kind.as_str(), e2.x, e2.y, e2.z, e2.rot, e2.eq2d.as_str()),
            ("diffuser_round", 2000.0, 4200.0, 2700.0, 0.0, "diffuser_round")
        );
        // the round duct's 200 took the diffuser's neck (the map's own would be 240)
        assert!(
            maps_eq(
                &e2.values,
                &json!({"diameter": 400, "neck": 200, "system": "supply"})
            ),
            "{:?}",
            e2.values
        );
        assert_eq!(plan.runs.len(), 4);
        // P1: the manifold's flow-3 port to the radiator's flow port: the jog to the ports, the drawing, the port at the end
        let r0 = &plan.runs[0];
        assert_eq!(
            (r0.kind, r0.system.as_str(), r0.mat.as_deref(), r0.cls.as_deref(), r0.size.as_deref(), r0.slope),
            ("pipe", "hhw", Some("steel"), Some("40"), Some("3/4"), Some(0.0))
        );
        assert_eq!(
            r0.points,
            vec![[2950.0, -40.0, 240.0], [3000.0, 0.0, 300.0], [2000.0, 0.0, 300.0], [2000.0, 200.0, 300.0], [-540.0, 80.0, 710.0]]
        );
        assert_eq!((&r0.ends[0].as_ref().unwrap().eq, r0.ends[0].as_ref().unwrap().port.as_str()), (&e1.guid, "flow-3"));
        assert_eq!((&r0.ends[1].as_ref().unwrap().eq, r0.ends[1].as_ref().unwrap().port.as_str()), (&e0.guid, "flow"));
        assert_eq!(r0.joined, [true, true]);
        assert!(r0.valves.is_empty());
        // P2: the 22 mm pipe takes the steel 1/2; the trv stands at s = 500
        let r1 = &plan.runs[1];
        assert_eq!(
            (r1.kind, r1.size.as_deref(), r1.mat.as_deref(), r1.cls.as_deref(), r1.joined),
            ("pipe", Some("1/2"), Some("steel"), Some("40"), [false, false])
        );
        assert_eq!(r1.points, vec![[-1000.0, 500.0, 300.0], [0.0, 500.0, 300.0], [0.0, 1000.0, 300.0]]);
        assert_eq!(r1.valves, vec![RunValve2d { s: 500.0, kind: "trv".into() }]);
        assert!(r1.ends[0].is_none() && r1.ends[1].is_none());
        // D1: the round duct ends on the diffuser's neck (its port at z 2875), its 200 taking the neck's size
        let r2 = &plan.runs[2];
        assert_eq!(
            (r2.kind, r2.system.as_str(), r2.shape.as_deref(), r2.flex, r2.w, r2.h, r2.flow),
            ("duct", "supply", Some("round"), Some(false), Some(200.0), Some(200.0), Some(0.0))
        );
        assert_eq!(r2.points, vec![[0.0, 3000.0, 2700.0], [2000.0, 3000.0, 2700.0], [2000.0, 4000.0, 2700.0], [2000.0, 4200.0, 2875.0]]);
        assert!(r2.ends[0].is_none());
        assert_eq!((&r2.ends[1].as_ref().unwrap().eq, r2.ends[1].as_ref().unwrap().port.as_str()), (&e2.guid, "neck"));
        assert_eq!(r2.joined, [false, true]);
        // D2: the double-line duct's +1 edge shifted 200 to the right
        let r3 = &plan.runs[3];
        assert_eq!((r3.kind, r3.shape.as_deref(), r3.flex, r3.w, r3.h), ("duct", Some("rect"), Some(false), Some(400.0), Some(200.0)));
        assert_eq!(r3.points, vec![[0.0, -2200.0, 2700.0], [1000.0, -2200.0, 2700.0]]);
        assert_eq!(r3.joined, [false, false]);
        // what was left out, in order
        assert_eq!(
            plan.skipped,
            vec![
                Skipped { what: "no_such".into(), why: "mep.f2d.why.nokind", n: 1 },
                Skipped { what: "nope".into(), why: "mep.f2d.why.sym", n: 1 },
                Skipped { what: "pipe XX".into(), why: "mep.f2d.why.service", n: 1 },
            ]
        );
        assert_eq!(
            (
                plan.summary.equipment,
                plan.summary.runs,
                plan.summary.joined,
                plan.summary.valves,
                plan.summary.flex,
                plan.summary.pipes,
                plan.summary.ducts,
                plan.summary.skipped
            ),
            (3, 4, 3, 1, 0, 2, 2, 3)
        );
    }
}
