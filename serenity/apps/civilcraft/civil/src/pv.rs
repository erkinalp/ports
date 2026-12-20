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
