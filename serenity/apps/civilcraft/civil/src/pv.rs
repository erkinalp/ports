//! pv/pv.js (0.8 EG.15): the PV module table — `STARTER_MODULE` (labelled generic values, not a maker's datasheet) and
//! `cleanModule` (a module row made safe: positive numbers, Vmp < Voc, Imp < Isc, coefficients in a sane range).

use crate::js::{jnum, string_or_empty, to_number, truthy};
use serde_json::{Map, Value, json};

pub const POS: [&str; 8] = ["wp", "voc", "vmp", "isc", "imp", "noct", "lengthMm", "widthMm"];

/// `STARTER_MODULE`: a generic ~400 Wp module (typical values, not from any maker's datasheet).
pub fn starter_module() -> Value {
    json!({
        "id": "starter-400",
        "name": "Generic 400 Wp (starter values, not a maker's datasheet)",
        "starter": true,
        "wp": 400, "voc": 49.5, "vmp": 41.0, "isc": 10.3, "imp": 9.76,
        "betaVoc": -0.0028, "betaVmp": -0.003, "gammaPmax": -0.0035, "alphaIsc": 0.0005,
        "noct": 45, "lengthMm": 1722, "widthMm": 1134, "thicknessMm": 30, "iamB0": 0.05
    })
}

/// `STARTER_INVERTER`: a generic 5 kW string inverter (starter values, not a maker's datasheet).
pub fn starter_inverter() -> Value {
    json!({
        "id": "starter-5k",
        "name": "Generic 5 kW inverter (starter values, not a maker's datasheet)",
        "starter": true,
        "pacKw": 5, "vdcMax": 600, "mpptMin": 120, "mpptMax": 500, "mppts": 2, "idcMax": 13, "iscMax": 18, "eta": 0.97, "vac": 240, "phases": 1
    })
}

fn clip(s: &str, n: usize) -> String {
    s.trim().chars().take(n).collect()
}

/// `cleanModule(m)` → `{ ok, module, errors: [key] }`.
pub fn clean_module(m: Option<&Value>) -> Value {
    let mut errors: Vec<String> = Vec::new();
    let empty = Map::new();
    let m = m.and_then(Value::as_object).unwrap_or(&empty);
    let id = clip(&string_or_empty(m.get("id")), 60);
    let name_raw = match m.get("name") {
        None | Some(Value::Null) => m.get("id"),
        Some(_) => m.get("name"),
    };
    let name = clip(&string_or_empty(name_raw), 120);
    let starter = truthy(m.get("starter"));
    let mut o = Map::new();
    o.insert("id".into(), Value::String(id.clone()));
    o.insert("name".into(), Value::String(name));
    o.insert("starter".into(), Value::Bool(starter));
    for k in POS {
        let v = to_number(m.get(k).unwrap_or(&Value::Null));
        if !(v > 0.0) || !v.is_finite() {
            errors.push(k.to_string());
        }
        o.insert(k.into(), jnum(v));
    }
    let th = to_number(m.get("thicknessMm").unwrap_or(&Value::Null));
    o.insert("thicknessMm".into(), jnum(if th > 0.0 { th } else { 30.0 }));
    let coef = |k: &str, lo: f64, hi: f64, d: f64, errors: &mut Vec<String>, o: &mut Map<String, Value>| {
        let raw = m.get(k);
        let v = match raw {
            None | Some(Value::Null) => d,
            Some(Value::String(s)) if s.is_empty() => d,
            Some(x) => to_number(x),
        };
        if !v.is_finite() || v < lo || v > hi {
            errors.push(k.to_string());
        }
        o.insert(k.into(), jnum(v));
    };
    coef("betaVoc", -0.01, 0.0, -0.0028, &mut errors, &mut o);
    coef("gammaPmax", -0.01, 0.0, -0.0035, &mut errors, &mut o);
    coef("alphaIsc", 0.0, 0.01, 0.0005, &mut errors, &mut o);
    let bv_default = match m.get("betaVoc") {
        None | Some(Value::Null) => -0.0028,
        Some(Value::String(s)) if s.is_empty() => -0.0028,
        Some(x) => {
            let n = to_number(x);
            if n.is_finite() { n } else { -0.0028 }
        }
    };
    coef("betaVmp", -0.01, 0.0, bv_default, &mut errors, &mut o);
    coef("iamB0", 0.0, 0.3, 0.05, &mut errors, &mut o);
    if id.is_empty() {
        errors.push("id".into());
    }
    let f = |k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    if f("vmp") >= f("voc") {
        errors.push("vmp".into());
    }
    if f("imp") >= f("isc") {
        errors.push("imp".into());
    }
    json!({ "ok": errors.is_empty(), "module": Value::Object(o), "errors": errors })
}

/// `cleanModules(list)` → `{ modules, errors: [{ index, id, keys }] }`: rows that fail are left out and listed, and a
/// duplicate id is a `duplicate` error.
pub fn clean_modules(list: Option<&Value>) -> Value {
    let mut modules: Vec<Value> = Vec::new();
    let mut errors: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for (index, m) in crate::js::arr(list).iter().enumerate() {
        let c = clean_module(Some(m));
        let id = c["module"]["id"].as_str().unwrap_or("").to_string();
        if c["ok"] == json!(true) {
            if seen.iter().any(|x| x == &id) {
                errors.push(json!({ "index": index, "id": id, "keys": ["duplicate"] }));
                continue;
            }
            seen.push(id);
            modules.push(c["module"].clone());
        } else {
            errors.push(json!({ "index": index, "id": id, "keys": c["errors"] }));
        }
    }
    json!({ "modules": modules, "errors": errors })
}

/// A site's plan frame: the north unit vector (the site's own `north`, else plan north) and east (north turned right).
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub north: [f64; 2],
    pub east: [f64; 2],
}

/// `frameOf(site)`.
pub fn frame_of(site: Option<&Value>) -> Frame {
    let n = site
        .and_then(|s| s.get("north"))
        .and_then(Value::as_array)
        .map(|a| [a.first().and_then(Value::as_f64).unwrap_or(f64::NAN), a.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN)])
        .filter(|n| n[0].hypot(n[1]) > 1e-9)
        .unwrap_or([0.0, 1.0]);
    let l = n[0].hypot(n[1]);
    let north = [n[0] / l, n[1] / l];
    Frame { north, east: [north[1], -north[0]] }
}

/// `bearing(az, site)`: the horizontal unit vector of compass bearing `az` degrees.
pub fn bearing(az: f64, site: Option<&Value>) -> [f64; 3] {
    let f = frame_of(site);
    let a = az * std::f64::consts::PI / 180.0;
    [f.north[0] * a.cos() + f.east[0] * a.sin(), f.north[1] * a.cos() + f.east[1] * a.sin(), 0.0]
}

/// `planeNormal(tilt, az, site)`: the unit normal out of a plane tilted `tilt` degrees from horizontal facing `az`.
pub fn plane_normal(tilt: f64, az: f64, site: Option<&Value>) -> [f64; 3] {
    let h = bearing(az, site);
    let t = tilt * std::f64::consts::PI / 180.0;
    let s = t.sin();
    [h[0] * s, h[1] * s, t.cos()]
}

/// `tiltAzimuthOf(n, site)` → `{ tilt, azimuth (0..360, null for a flat plane), flat }`.
pub fn tilt_azimuth_of(n: [f64; 3], site: Option<&Value>) -> Value {
    let f = frame_of(site);
    let tilt = (crate::js::max(-1.0, crate::js::min(1.0, n[2]))).acos() * 180.0 / std::f64::consts::PI;
    if tilt < 0.5 {
        return json!({ "tilt": jnum(tilt), "azimuth": null, "flat": true });
    }
    let east = n[0] * f.east[0] + n[1] * f.east[1];
    let north = n[0] * f.north[0] + n[1] * f.north[1];
    let az = (east.atan2(north) * 180.0 / std::f64::consts::PI + 360.0) % 360.0;
    json!({ "tilt": jnum(tilt), "azimuth": jnum(az), "flat": false })
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// `basisOf(tilt, az, site)`: `{ n, u, v }` — out of the plane, along its horizontal edge, up the slope (flat: u east,
/// v north).
pub fn basis_of(tilt: f64, az: f64, site: Option<&Value>) -> Value {
    let f = frame_of(site);
    if tilt < 0.5 {
        return json!({ "n": [0.0, 0.0, 1.0], "u": [f.east[0], f.east[1], 0.0], "v": [f.north[0], f.north[1], 0.0] });
    }
    let h = bearing(az, site);
    let b = tilt * std::f64::consts::PI / 180.0;
    json!({
        "n": [jnum(h[0] * b.sin()), jnum(h[1] * b.sin()), jnum(b.cos())],
        "u": [jnum(-h[1]), jnum(h[0]), jnum(0.0)],
        "v": [jnum(-h[0] * b.cos()), jnum(-h[1] * b.cos()), jnum(b.sin())]
    })
}

/// `basisOfNormal(n, site)`: the basis from an exact unit normal (a nearly flat normal gives the flat basis).
pub fn basis_of_normal(n: [f64; 3], site: Option<&Value>) -> Value {
    let f = frame_of(site);
    let h = n[0].hypot(n[1]);
    if h < 0.0087 {
        return json!({ "n": [0.0, 0.0, 1.0], "u": [f.east[0], f.east[1], 0.0], "v": [f.north[0], f.north[1], 0.0] });
    }
    let u = [-n[1] / h, n[0] / h, 0.0];
    let v = cross3(n, u);
    json!({ "n": [jnum(n[0]), jnum(n[1]), jnum(n[2])], "u": [jnum(u[0]), jnum(u[1]), jnum(u[2])], "v": [jnum(v[0]), jnum(v[1]), jnum(v[2])] })
}
