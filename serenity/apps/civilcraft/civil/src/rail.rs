//! rail.js (0.7.1 71.26, 0.8 CV.1): railway design on an alignment — the settings and their cleaning, the gauges and
//! rail sections, the converters, the equilibrium cant and the cant ramp shapes. Every limit is a PLACEHOLDER the
//! user sets from the railway's own standard (no national table ships). The cant plan, the track shape and the
//! quantities follow with the alignment.

use crate::js::{is_integer, jnum};
use crate::rail_clearance::clean_clearance;
use crate::rail_standard::{clean_cites, clean_std};
use serde_json::{Map, Value, json};

const G: f64 = 9.81;
const KMH_PER_MPH: f64 = 1.609344;
const M_PER_FT: f64 = 1200.0 / 3937.0;
/// `MAX_TRACKS`.
pub const MAX_TRACKS: usize = 6;

/// `GAUGES`: the gauge presets (mm).
pub fn gauges() -> Value {
    json!([
        { "key": "standard", "mm": 1435 }, { "key": "broad1520", "mm": 1520 }, { "key": "broad1600", "mm": 1600 },
        { "key": "broad1668", "mm": 1668 }, { "key": "broad1676", "mm": 1676 }, { "key": "metre", "mm": 1000 },
        { "key": "cape", "mm": 1067 }, { "key": "narrow762", "mm": 762 }
    ])
}

/// `RAIL_PROFILES`: rail sections by name — overall height h, head width, foot width, web thickness (mm), mass (kg/m).
pub fn rail_profiles() -> Value {
    json!({
        "60E1": { "h": 172, "head": 72, "foot": 150, "web": 16.5, "kg": 60.21 },
        "54E1": { "h": 159, "head": 70, "foot": 140, "web": 16, "kg": 54.77 },
        "49E1": { "h": 149, "head": 67, "foot": 125, "web": 14, "kg": 49.39 },
        "115RE": { "h": 168.3, "head": 69.1, "foot": 139.7, "web": 15.9, "kg": 56.9 },
        "136RE": { "h": 185.7, "head": 74.6, "foot": 152.4, "web": 17.5, "kg": 67.6 }
    })
}

/// `SLEEPERS`: the sleeper materials.
pub fn sleepers() -> [&'static str; 4] {
    ["concrete", "timber", "steel", "composite"]
}

/// `PIVOTS`: where the cant keeps the profile — the low rail, the inner rail, or the centre.
pub fn pivots() -> [&'static str; 3] {
    ["low", "inner", "centre"]
}

/// `MORE_LIMITS`: the track geometry checks' limits, placeholders like the rest.
pub fn more_limits() -> Value {
    json!({
        "m": { "grade": 12.5, "vRadius": 0.35, "vLength": 20, "radius": 0, "elementTime": 1.8, "defRate": 55 },
        "ft": { "grade": 10, "vRadius": 0.35, "vLength": 100, "radius": 0, "elementTime": 1.8, "defRate": 55 }
    })
}

fn head_of(rail: &str) -> f64 {
    match rail {
        "60E1" => 72.0,
        "54E1" => 70.0,
        "49E1" => 67.0,
        "115RE" => 69.1,
        "136RE" => 74.6,
        _ => 0.0,
    }
}

/// `railDefaults(units)`: the placeholders to start from, in the project's units.
pub fn rail_defaults(units: &str) -> Value {
    let m = units == "m";
    let more = more_limits();
    let l = if m { more["m"].clone() } else { more["ft"].clone() };
    json!({
        "on": true, "gauge": 1435, "base": null, "tracks": 1, "centres": if m { 4.0 } else { 14.0 },
        "pivot": "low", "rail": if m { "60E1" } else { "115RE" }, "pad": 10,
        "sleeper": if m {
            json!({ "material": "concrete", "length": 2.6, "width": 0.28, "depth": 0.22, "spacing": 0.6 })
        } else {
            json!({ "material": "timber", "length": 8.5, "width": 0.75, "depth": 0.583, "spacing": 1.625 })
        },
        "ballast": if m {
            json!({ "depth": 0.3, "shoulder": 0.4, "slope": 1.5, "crib": 0.03 })
        } else {
            json!({ "depth": 1, "shoulder": 1, "slope": 1.5, "crib": 0.1 })
        },
        "sub": if m {
            json!({ "depth": 0.2, "cess": 0.6, "fall": 0.03 })
        } else {
            json!({ "depth": 0.5, "cess": 2, "fall": 0.03 })
        },
        "limits": if m {
            merge_limits(json!({ "cant": 160, "deficiency": 130, "excess": 110, "gradient": 2.25, "rate": 55 }), &l)
        } else {
            merge_limits(json!({ "cant": 152, "deficiency": 76, "excess": 76, "gradient": 2.1, "rate": 50 }), &l)
        },
        "minSpeed": null, "std": "none", "cites": {}
    })
}

fn merge_limits(base: Value, more: &Value) -> Value {
    let mut m = base.as_object().cloned().unwrap_or_default();
    if let Some(o) = more.as_object() {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    Value::Object(m)
}

fn num(v: Option<&Value>, d: f64, lo: f64, hi: f64) -> f64 {
    match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x >= lo && x <= hi => x,
        _ => d,
    }
}

fn obj<'a>(v: Option<&'a Value>) -> Option<&'a Map<String, Value>> {
    v.filter(|x| x.is_object()).and_then(Value::as_object)
}

/// `cleanRail(o, units)`: the rail settings of an untrusted object (the project file), or null.
pub fn clean_rail(o: Option<&Value>, units: &str) -> Value {
    let Some(o) = o.filter(|v| v.is_object()) else { return Value::Null };
    let d = rail_defaults(units);
    let big = if units == "m" { 1.0 } else { 3.28084 };
    let sl = obj(o.get("sleeper"));
    let bl = obj(o.get("ballast"));
    let sb = obj(o.get("sub"));
    let li = obj(o.get("limits"));
    let g = |m: Option<&Map<String, Value>>, k: &str| -> Option<Value> { m.and_then(|m| m.get(k)).cloned() };
    let sleep_mat = match g(sl, "material") {
        Some(Value::String(x)) if sleepers().contains(&x.as_str()) => x,
        _ => d["sleeper"]["material"].as_str().unwrap_or("timber").to_string(),
    };
    let pivot = match o.get("pivot") {
        Some(Value::String(x)) if pivots().contains(&x.as_str()) => x.clone(),
        _ => "low".to_string(),
    };
    let rail_name = match o.get("rail") {
        Some(Value::String(x)) if matches!(x.as_str(), "60E1" | "54E1" | "49E1" | "115RE" | "136RE") => x.clone(),
        _ => d["rail"].as_str().unwrap_or("115RE").to_string(),
    };
    let tracks = match o.get("tracks") {
        Some(v) => match v.as_f64() {
            Some(x) if is_integer(x) && x >= 1.0 && x <= MAX_TRACKS as f64 => x,
            _ => 1.0,
        },
        None => 1.0,
    };
    let base = match o.get("base") {
        Some(v) => match v.as_f64() {
            Some(x) if x.is_finite() && (500.0..=2200.0).contains(&x) => json!(x),
            _ => Value::Null,
        },
        None => Value::Null,
    };
    let mut out = Map::new();
    out.insert("on".into(), json!(o.get("on") == Some(&Value::Bool(true))));
    out.insert("gauge".into(), json!(num(o.get("gauge"), d["gauge"].as_f64().unwrap_or(1435.0), 500.0, 2000.0)));
    out.insert("base".into(), base);
    out.insert("tracks".into(), json!(tracks));
    out.insert("centres".into(), json!(num(o.get("centres"), d["centres"].as_f64().unwrap_or(14.0), 2.0 * big, 20.0 * big)));
    out.insert("pivot".into(), json!(pivot));
    out.insert("rail".into(), json!(rail_name));
    out.insert("pad".into(), json!(num(o.get("pad"), d["pad"].as_f64().unwrap_or(10.0), 0.0, 100.0)));
    let sd = &d["sleeper"];
    out.insert(
        "sleeper".into(),
        json!({
            "material": sleep_mat,
            "length": num(g(sl, "length").as_ref(), sd["length"].as_f64().unwrap_or(8.5), 0.5 * big, 6.0 * big),
            "width": num(g(sl, "width").as_ref(), sd["width"].as_f64().unwrap_or(0.75), 0.05 * big, 1.0 * big),
            "depth": num(g(sl, "depth").as_ref(), sd["depth"].as_f64().unwrap_or(0.583), 0.05 * big, 1.0 * big),
            "spacing": num(g(sl, "spacing").as_ref(), sd["spacing"].as_f64().unwrap_or(1.625), 0.2 * big, 3.0 * big)
        }),
    );
    let bd = &d["ballast"];
    out.insert(
        "ballast".into(),
        json!({
            "depth": num(g(bl, "depth").as_ref(), bd["depth"].as_f64().unwrap_or(1.0), 0.0, 2.0 * big),
            "shoulder": num(g(bl, "shoulder").as_ref(), bd["shoulder"].as_f64().unwrap_or(1.0), 0.0, 3.0 * big),
            "slope": num(g(bl, "slope").as_ref(), bd["slope"].as_f64().unwrap_or(1.5), 0.5, 10.0),
            "crib": num(g(bl, "crib").as_ref(), bd["crib"].as_f64().unwrap_or(0.1), 0.0, 0.2 * big)
        }),
    );
    let sbd = &d["sub"];
    out.insert(
        "sub".into(),
        json!({
            "depth": num(g(sb, "depth").as_ref(), sbd["depth"].as_f64().unwrap_or(0.5), 0.0, 2.0 * big),
            "cess": num(g(sb, "cess").as_ref(), sbd["cess"].as_f64().unwrap_or(2.0), 0.0, 10.0 * big),
            "fall": num(g(sb, "fall").as_ref(), sbd["fall"].as_f64().unwrap_or(0.03), 0.0, 0.2)
        }),
    );
    let ld = &d["limits"];
    out.insert(
        "limits".into(),
        json!({
            "cant": num(g(li, "cant").as_ref(), ld["cant"].as_f64().unwrap_or(152.0), 0.0, 300.0),
            "deficiency": num(g(li, "deficiency").as_ref(), ld["deficiency"].as_f64().unwrap_or(76.0), 0.0, 400.0),
            "excess": num(g(li, "excess").as_ref(), ld["excess"].as_f64().unwrap_or(76.0), 0.0, 400.0),
            "gradient": num(g(li, "gradient").as_ref(), ld["gradient"].as_f64().unwrap_or(2.1), 0.1, 20.0),
            "rate": num(g(li, "rate").as_ref(), ld["rate"].as_f64().unwrap_or(50.0), 1.0, 500.0),
            "grade": num(g(li, "grade").as_ref(), ld["grade"].as_f64().unwrap_or(10.0), 0.1, 100.0),
            "vRadius": num(g(li, "vRadius").as_ref(), ld["vRadius"].as_f64().unwrap_or(0.35), 0.0, 5.0),
            "vLength": num(g(li, "vLength").as_ref(), ld["vLength"].as_f64().unwrap_or(100.0), 0.0, 2000.0),
            "radius": num(g(li, "radius").as_ref(), ld["radius"].as_f64().unwrap_or(0.0), 0.0, 100000.0),
            "elementTime": num(g(li, "elementTime").as_ref(), ld["elementTime"].as_f64().unwrap_or(1.8), 0.0, 30.0),
            "defRate": num(g(li, "defRate").as_ref(), ld["defRate"].as_f64().unwrap_or(55.0), 1.0, 500.0)
        }),
    );
    let cl = clean_clearance(o.get("clearance"));
    if cl.is_object() {
        out.insert("clearance".into(), cl);
    }
    out.insert(
        "minSpeed".into(),
        match o.get("minSpeed").and_then(Value::as_f64) {
            Some(x) if x.is_finite() && x > 0.0 && x < 1000.0 => json!(x),
            _ => Value::Null,
        },
    );
    out.insert("std".into(), json!(clean_std(o.get("std"))));
    out.insert("cites".into(), clean_cites(o.get("cites")));
    Value::Object(out)
}

/// `baseOf(rail)`: the distance between the rails' centres (mm) — set, or the gauge + the rail's head width.
pub fn base_of(rail: Option<&Value>) -> f64 {
    if let Some(b) = rail.and_then(|r| r.get("base")).and_then(Value::as_f64).filter(|x| x.is_finite()) {
        return b;
    }
    let gauge = rail
        .and_then(|r| r.get("gauge"))
        .and_then(Value::as_f64)
        .filter(|x| *x != 0.0 && !x.is_nan())
        .unwrap_or(1435.0);
    let head = rail.and_then(|r| r.get("rail")).and_then(Value::as_str).map(head_of).filter(|h| *h != 0.0).unwrap_or(72.0);
    gauge + head
}

/// `kmh(v, unit)`: a speed in the alignment's unit → km/h; null when not a positive number.
pub fn kmh(v: Option<&Value>, unit: &str) -> Value {
    match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() && x > 0.0 => jnum(if unit == "mph" { x * KMH_PER_MPH } else { x }),
        _ => Value::Null,
    }
}

/// `toM(v, units)`: project length → metres (US survey feet for ft projects).
pub fn to_m(v: f64, units: &str) -> f64 {
    if units == "m" { v } else { v * M_PER_FT }
}

/// `mmTo(v, units)`: millimetres → project units.
pub fn mm_to(v: f64, units: &str) -> f64 {
    if units == "m" { v / 1000.0 } else { v / 1000.0 / M_PER_FT }
}

/// `equilibriumCant(vKmh, Rm, base)`: E = G·v² / (g·R) in mm (0 when the speed or radius is not positive).
pub fn equilibrium_cant(v_kmh: f64, r_m: f64, base: f64) -> f64 {
    if !(v_kmh > 0.0) || !(r_m > 0.0) {
        return 0.0;
    }
    let v = v_kmh / 3.6;
    (base * v * v) / (G * r_m)
}

/// `rampShape(kind)`: the cant ramp's shape g(u) (0 → 1) for a transition kind — the cant follows the curvature.
pub fn ramp_shape(kind: &str, u: f64) -> f64 {
    match kind {
        "bloss" => u * u * (3.0 - 2.0 * u),
        "helmert" => {
            if u <= 0.5 {
                2.0 * u * u
            } else {
                1.0 - 2.0 * (1.0 - u) * (1.0 - u)
            }
        }
        "sinehalf" => (1.0 - (std::f64::consts::PI * u).cos()) / 2.0,
        "sine" => u - (2.0 * std::f64::consts::PI * u).sin() / (2.0 * std::f64::consts::PI),
        _ => u,
    }
}

/// `RAMP_PEAK`: the steepest slope of each shape over a ramp of length 1.
pub fn ramp_peak(key: &str) -> Option<f64> {
    Some(match key {
        "linear" => 1.0,
        "bloss" => 1.5,
        "helmert" => 2.0,
        "sinehalf" => std::f64::consts::FRAC_PI_2,
        "sine" => 2.0,
        _ => return None,
    })
}

/// `SHAPE_OF`: the ramp shape of an alignment transition kind.
pub fn shape_of(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "clothoid" | "cubic" => "linear",
        "bloss" => "bloss",
        "helmert" => "helmert",
        "sinehalf" => "sinehalf",
        "sine" => "sine",
        _ => return None,
    })
}

/// `CANT_TYPES`: IFC 4.3 IfcAlignmentCantSegmentTypeEnum per ramp shape.
pub fn cant_type(key: &str) -> Option<&'static str> {
    Some(match key {
        "linear" => "LINEARTRANSITION",
        "bloss" => "BLOSSCURVE",
        "helmert" => "HELMERTCURVE",
        "sinehalf" => "COSINECURVE",
        "sine" => "SINECURVE",
        _ => return None,
    })
}

