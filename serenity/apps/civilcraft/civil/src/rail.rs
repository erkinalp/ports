//! rail.js (0.7.1 71.26, 0.8 CV.1): railway design on an alignment — the settings and their cleaning, the gauges and
//! rail sections, the converters, the equilibrium cant and the cant ramp shapes. Every limit is a PLACEHOLDER the
//! user sets from the railway's own standard (no national table ships). The cant plan, the track shape and the
//! quantities follow with the alignment.

use crate::alignment::Alignment;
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
    let gauge = rail.and_then(|r| r.get("gauge")).and_then(Value::as_f64).filter(|x| *x != 0.0 && !x.is_nan()).unwrap_or(1435.0);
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

// --------------------------------------------------------------------- the track's section, its quantities and its plan items
fn profile_h(rail: &Value) -> f64 {
    match rail.get("rail").and_then(Value::as_str) {
        Some("54E1") => 159.0,
        Some("49E1") => 149.0,
        Some("115RE") => 168.3,
        Some("136RE") => 185.7,
        _ => 172.0,
    }
}

fn shoelace(pts: &[(f64, f64)]) -> f64 {
    let mut s = 0.0f64;
    let n = pts.len();
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        s += a.0 * b.1 - b.0 * a.1;
    }
    s / 2.0
}

struct ShapeTrack {
    c: f64,
    slope: f64,
    below: f64,
    rails: [(f64, f64); 2],
    sleeper: [(f64, f64); 4],
    low_o: f64,
    under: f64,
}

fn pt(o: f64, z: f64) -> Value {
    json!({ "o": jnum(o), "z": jnum(z) })
}

fn code_pt(o: f64, z: f64, code: &str) -> Value {
    json!({ "o": jnum(o), "z": jnum(z), "code": code })
}

/// `trackShape(rail, { hL, hR }, units)`: the track's cross section square to the alignment — the rails' heads at hL /
/// hR over the profile ± base / 2 from each track's centre, the sleeper parallel below, the ballast bed to the crib
/// with its shoulder and slope down to the sub-ballast (whose top falls away from the centre at `sub.fall`, `ballast.depth`
/// under the sleeper at the lowest low rail), the sub-ballast `cess` past the ballast toe and `sub.depth` thick; the
/// ballast and sub-ballast polygons with their areas and z0, the sub-ballast's crown.
pub fn track_shape(rail: &Value, h_l: f64, h_r: f64, units: &str) -> Value {
    let mm = |v: f64| mm_to(v, units);
    let p_h = profile_h(rail);
    let base = mm(base_of(Some(rail)));
    let n = match rail.get("tracks").and_then(Value::as_f64) {
        Some(v) if v.is_finite() && v != 0.0 && v >= 1.0 => v,
        _ => 1.0,
    };
    let num = |v: Option<&Value>, d: f64| v.and_then(Value::as_f64).unwrap_or(d);
    let s_len = num(rail.get("sleeper").and_then(|s| s.get("length")), f64::NAN);
    let s_depth = num(rail.get("sleeper").and_then(|s| s.get("depth")), f64::NAN);
    let b_depth = num(rail.get("ballast").and_then(|b| b.get("depth")), f64::NAN);
    let b_shoulder = num(rail.get("ballast").and_then(|b| b.get("shoulder")), f64::NAN);
    let b_slope = num(rail.get("ballast").and_then(|b| b.get("slope")), f64::NAN);
    let b_crib = num(rail.get("ballast").and_then(|b| b.get("crib")), 0.0);
    let sb_depth = num(rail.get("sub").and_then(|s| s.get("depth")), f64::NAN);
    let sb_cess = num(rail.get("sub").and_then(|s| s.get("cess")), f64::NAN);
    let sb_fall = num(rail.get("sub").and_then(|s| s.get("fall")), f64::NAN);
    let centres = num(rail.get("centres"), f64::NAN);
    let below = mm(p_h + num(rail.get("pad"), 0.0));
    let slope = (mm(h_r) - mm(h_l)) / base;
    let mut tracks: Vec<ShapeTrack> = Vec::new();
    let mut k = 0.0f64;
    while k < n {
        let c = (k - (n - 1.0) / 2.0) * centres;
        let zl = mm(h_l);
        let plane = |o: f64| zl + (o - (c - base / 2.0)) * slope - below;
        let a = c - s_len / 2.0;
        let b = c + s_len / 2.0;
        let low_o = if h_l <= h_r { c - base / 2.0 } else { c + base / 2.0 };
        tracks.push(ShapeTrack {
            c,
            slope,
            below,
            rails: [(c - base / 2.0, mm(h_l)), (c + base / 2.0, mm(h_r))],
            sleeper: [(a, plane(a)), (b, plane(b)), (b, plane(b) - s_depth), (a, plane(a) - s_depth)],
            low_o,
            under: plane(low_o) - s_depth,
        });
        k += 1.0;
    }
    // the sub-ballast's top: z0 − |o|·fall, ballast.depth under the sleeper at each track's low rail (the deepest decides)
    let mut z0 = f64::INFINITY;
    for t in &tracks {
        z0 = crate::js::min(z0, t.under - b_depth + t.low_o.abs() * sb_fall);
    }
    let sb_top = |o: f64| z0 - o.abs() * sb_fall;
    let crib = if b_crib != 0.0 { b_crib } else { 0.0 };
    let mut ends: Vec<(f64, f64)> = Vec::new();
    for t in &tracks {
        ends.push((t.sleeper[0].0, t.sleeper[0].1 - crib));
        ends.push((t.sleeper[1].0, t.sleeper[1].1 - crib));
    }
    // the ballast's top at the centre: a sleeper over 0, else the line between the two nearest ends
    let mut tz = f64::NAN;
    let mut on0 = false;
    for t in &tracks {
        if t.sleeper[0].0 <= 1e-9 && t.sleeper[1].0 >= -1e-9 {
            // plane(0) from the sleeper's first point and the slope: plane(o) = zl + (o - (c - base/2)) * slope - below
            let zl = mm(h_l);
            tz = zl + (0.0 - (t.c - base / 2.0)) * slope - below - crib;
            on0 = true;
            break;
        }
    }
    if !on0 {
        let l = ends.iter().filter(|e| e.0 < 0.0).copied().max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let r = ends.iter().filter(|e| e.0 > 0.0).copied().min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        tz = match (l, r) {
            (Some(l), Some(r)) => l.1 + ((r.1 - l.1) * (0.0 - l.0)) / (r.0 - l.0),
            (Some(l), None) => l.1,
            (None, Some(r)) => r.1,
            (None, None) => f64::NAN,
        };
    }
    let mut top_l: Vec<(f64, f64, String)> = Vec::new();
    let mut top_r: Vec<(f64, f64, String)> = Vec::new();
    for (side, sx) in [("L", -1.0f64), ("R", 1.0)] {
        let mut out: Vec<(f64, f64, String)> = vec![(0.0, tz, "CL".to_string())];
        let mut mine: Vec<(f64, f64)> = ends.iter().filter(|e| e.0 * sx > 1e-9).copied().collect();
        mine.sort_by(|a, b| a.0.abs().partial_cmp(&b.0.abs()).unwrap_or(std::cmp::Ordering::Equal));
        for (i, e) in mine.iter().enumerate() {
            let code = if i > 0 { format!("SLP{}", i + 1) } else { "SLP".to_string() };
            out.push((e.0, e.1, code));
        }
        let last = mine.last().copied().unwrap_or((0.0, tz));
        let bsh = (last.0 + sx * b_shoulder, last.1);
        let d_raw = (bsh.1 - z0 + bsh.0.abs() * sb_fall) / crate::js::max(1.0 / b_slope - sb_fall, 1e-6);
        let d = crate::js::max(0.0, d_raw);
        let toe = (bsh.0 + sx * d, sb_top(bsh.0 + sx * d));
        let cess = (toe.0 + sx * sb_cess, sb_top(toe.0 + sx * sb_cess));
        out.push((bsh.0, bsh.1, "BSH".to_string()));
        out.push((toe.0, toe.1, "BTOE".to_string()));
        out.push((cess.0, cess.1, "CESS".to_string()));
        if side == "L" {
            top_l = out;
        } else {
            top_r = out;
        }
    }
    let top_to_json = |t: &[(f64, f64, String)]| -> Vec<Value> { t.iter().map(|(o, z, c)| code_pt(*o, *z, c)).collect() };
    // the ballast: its top (toe, shoulder, sleeper ends …, shoulder, toe) and its bottom along the sub-ballast's top
    let mut ballast: Vec<(f64, f64)> = Vec::new();
    for (o, z, c) in top_l.iter().rev() {
        if c != "CESS" {
            ballast.push((*o, *z));
        }
    }
    for (o, z, c) in &top_r {
        if c != "CESS" && c != "CL" {
            ballast.push((*o, *z));
        }
    }
    ballast.push((0.0, z0));
    let c_l = top_l.iter().find(|q| q.2 == "CESS").map(|q| (q.0, q.1)).unwrap_or((0.0, tz));
    let c_r = top_r.iter().find(|q| q.2 == "CESS").map(|q| (q.0, q.1)).unwrap_or((0.0, tz));
    let sub: Vec<(f64, f64)> =
        vec![(c_l.0, c_l.1), (0.0, z0), (c_r.0, c_r.1), (c_r.0, c_r.1 - sb_depth), (0.0, z0 - sb_depth), (c_l.0, c_l.1 - sb_depth)];
    let areas = json!({ "ballast": jnum(shoelace(&ballast).abs()), "sub": jnum(shoelace(&sub).abs()) });
    json!({
        "tracks": tracks.iter().map(|t| json!({
            "c": jnum(t.c), "slope": jnum(t.slope), "below": jnum(t.below),
            "rails": [pt(t.rails[0].0, t.rails[0].1), pt(t.rails[1].0, t.rails[1].1)],
            "sleeper": t.sleeper.iter().map(|s| pt(s.0, s.1)).collect::<Vec<_>>()
        })).collect::<Vec<_>>(),
        "top": { "L": top_to_json(&top_l), "R": top_to_json(&top_r) },
        "ballast": ballast.iter().map(|p| pt(p.0, p.1)).collect::<Vec<_>>(),
        "sub": sub.iter().map(|p| pt(p.0, p.1)).collect::<Vec<_>>(),
        "areas": areas,
        "z0": jnum(z0)
    })
}

fn num_of(v: Option<&Value>, d: f64) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(d)
}

/// `trackQuantities(sections, rail, units)`: from the corridor's sections (each with `track`: `sta`, and `track` with
/// the section `shape`, point `p` and right vector `r`) — the average end areas for the ballast and the sub-ballast,
/// each track's length and its two rails' lengths along its own line, the sleepers every `spacing` along each track,
/// their volume and the ballast the sleepers displace at the crib.
pub fn track_quantities(sections: Option<&Value>, rail: Option<&Value>, _units: &str) -> Value {
    let secs: Vec<&Value> = sections
        .and_then(Value::as_array)
        .map(|a| a.iter().filter(|s| s.get("track").is_some_and(|t| crate::js::truthy(Some(t)))).collect())
        .unwrap_or_default();
    let r = rail.unwrap_or(&Value::Null);
    let n = match r.get("tracks").and_then(Value::as_f64) {
        Some(v) if v.is_finite() && v != 0.0 => v,
        _ => 1.0,
    };
    let mut out = Map::new();
    out.insert("length".into(), json!(0.0));
    out.insert("tracks".into(), json!([]));
    out.insert("sleepers".into(), json!(0.0));
    out.insert("railLength".into(), json!(0.0));
    out.insert("sleeperVolume".into(), json!(0.0));
    out.insert("ballastGross".into(), json!(0.0));
    out.insert("ballast".into(), json!(0.0));
    out.insert("sub".into(), json!(0.0));
    if secs.len() < 2 {
        return Value::Object(out);
    }
    let sta = |s: &Value| s.get("sta").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let length = sta(secs[secs.len() - 1]) - sta(secs[0]);
    let mut ballast_gross = 0.0f64;
    let mut sub = 0.0f64;
    for i in 1..secs.len() {
        let a = &secs[i - 1]["track"];
        let b = &secs[i]["track"];
        let ds = sta(secs[i]) - sta(secs[i - 1]);
        ballast_gross += ((num_of(a.get("shape").and_then(|s| s.get("areas")).and_then(|x| x.get("ballast")), f64::NAN)
            + num_of(b.get("shape").and_then(|s| s.get("areas")).and_then(|x| x.get("ballast")), f64::NAN))
            / 2.0)
            * ds;
        sub += ((num_of(a.get("shape").and_then(|s| s.get("areas")).and_then(|x| x.get("sub")), f64::NAN)
            + num_of(b.get("shape").and_then(|s| s.get("areas")).and_then(|x| x.get("sub")), f64::NAN))
            / 2.0)
            * ds;
    }
    let s = r.get("sleeper");
    let spacing = num_of(s.and_then(|s| s.get("spacing")), f64::NAN);
    let s_len = num_of(s.and_then(|s| s.get("length")), f64::NAN);
    let s_width = num_of(s.and_then(|s| s.get("width")), f64::NAN);
    let s_depth = num_of(s.and_then(|s| s.get("depth")), f64::NAN);
    let crib = num_of(r.get("ballast").and_then(|b| b.get("crib")), 0.0);
    let world = |sec: &Value, o: f64| -> (f64, f64) {
        let tr = &sec["track"];
        let p = &tr["p"];
        let rr = &tr["r"];
        (num_of(p.get("x"), f64::NAN) + num_of(rr.get("x"), f64::NAN) * o, num_of(p.get("y"), f64::NAN) + num_of(rr.get("y"), f64::NAN) * o)
    };
    let mut tracks: Vec<Value> = Vec::new();
    let mut sleepers_total = 0.0f64;
    let mut rail_length = 0.0f64;
    let mut k = 0.0f64;
    while k < n {
        let ki = k as usize;
        let mut len = 0.0f64;
        let mut rl = 0.0f64;
        let mut shaped = true;
        for i in 1..secs.len() {
            let a = secs[i - 1]["track"]["shape"]["tracks"].get(ki);
            let b = secs[i]["track"]["shape"]["tracks"].get(ki);
            let (Some(a), Some(b)) = (a, b) else {
                shaped = false;
                break;
            };
            let p = world(secs[i - 1], num_of(a.get("c"), f64::NAN));
            let q = world(secs[i], num_of(b.get("c"), f64::NAN));
            len += crate::js::hypot(q.0 - p.0, q.1 - p.1);
            for j in 0..2usize {
                let u = world(secs[i - 1], num_of(a.get("rails").and_then(|r| r.get(j)).and_then(|x| x.get("o")), f64::NAN));
                let w = world(secs[i], num_of(b.get("rails").and_then(|r| r.get(j)).and_then(|x| x.get("o")), f64::NAN));
                rl += crate::js::hypot(w.0 - u.0, w.1 - u.1);
            }
        }
        if !shaped {
            break;
        }
        let sleepers = (len / spacing + 1e-9).floor() + 1.0;
        let c = num_of(secs[0]["track"]["shape"]["tracks"].get(ki).and_then(|t| t.get("c")), f64::NAN);
        tracks.push(json!({ "c": jnum(c), "length": jnum(len), "sleepers": jnum(sleepers), "rail": jnum(rl) }));
        sleepers_total += sleepers;
        rail_length += rl;
        k += 1.0;
    }
    let sleeper_volume = sleepers_total * s_len * s_width * s_depth;
    let ballast = crate::js::max(0.0, ballast_gross - sleepers_total * s_len * s_width * crate::js::max(0.0, s_depth - crib));
    out.insert("length".into(), jnum(length));
    out.insert("tracks".into(), Value::Array(tracks));
    out.insert("sleepers".into(), jnum(sleepers_total));
    out.insert("railLength".into(), jnum(rail_length));
    out.insert("sleeperVolume".into(), jnum(sleeper_volume));
    out.insert("ballastGross".into(), jnum(ballast_gross));
    out.insert("ballast".into(), jnum(ballast));
    out.insert("sub".into(), jnum(sub));
    Value::Object(out)
}

/// `railSceneItems(items)`: the plan items of the corridor items with a track — each rail (`C-RAIL-TRAK`, one polyline a
/// rail, through every section's track) and, with more than one track, each track's centre (`C-RAIL-CNTR`, dashed).
pub fn rail_scene_items(items: Option<&Value>) -> Value {
    let mut out: Vec<Value> = Vec::new();
    let items: &[Value] = items.and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for it in items {
        let secs: Vec<&Value> = it
            .get("sections")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter(|s| s.get("track").is_some_and(|t| crate::js::truthy(Some(t)))).collect())
            .unwrap_or_default();
        if secs.len() < 2 {
            continue;
        }
        let n_t = secs[0]["track"]["shape"]["tracks"].as_array().map(|a| a.len()).unwrap_or(0);
        let at = |sec: &Value, o: f64| -> Value {
            let tr = &sec["track"];
            let p = &tr["p"];
            let rr = &tr["r"];
            json!({ "x": jnum(num_of(p.get("x"), f64::NAN) + num_of(rr.get("x"), f64::NAN) * o), "y": jnum(num_of(p.get("y"), f64::NAN) + num_of(rr.get("y"), f64::NAN) * o) })
        };
        for k in 0..n_t {
            for j in 0..2usize {
                let pts: Vec<Value> = secs
                    .iter()
                    .map(|s| {
                        at(
                            s,
                            num_of(
                                s["track"]["shape"]["tracks"]
                                    .get(k)
                                    .and_then(|t| t.get("rails"))
                                    .and_then(|r| r.get(j))
                                    .and_then(|x| x.get("o")),
                                f64::NAN,
                            ),
                        )
                    })
                    .collect();
                out.push(json!({ "layer": "C-RAIL-TRAK", "kind": "poly", "pts": pts }));
            }
            if n_t > 1 {
                let pts: Vec<Value> =
                    secs.iter().map(|s| at(s, num_of(s["track"]["shape"]["tracks"].get(k).and_then(|t| t.get("c")), f64::NAN))).collect();
                out.push(json!({ "layer": "C-RAIL-CNTR", "kind": "poly", "dashed": true, "pts": pts }));
            }
        }
    }
    Value::Array(out)
}

// ------------------------------------------------------------------ the cant plan and the cant at a station
/// JS `String(Math.round(x * n) / n)` for n = 10 (1), 100 (2) or 1 (0): a mixed number as a string.
fn round_n(x: f64, n: f64) -> f64 {
    (x * n + 0.5).floor() / n
}
fn ns(x: f64, n: f64) -> String {
    crate::js::num_to_string(round_n(x, n))
}
pub(crate) fn n0s(x: f64) -> String {
    ns(x, 1.0)
}
pub(crate) fn n1s(x: f64) -> String {
    ns(x, 10.0)
}
pub(crate) fn n2s(x: f64) -> String {
    ns(x, 100.0)
}
/// `toProj(m, units)`: a length in metres to project units.
pub fn to_proj(m: f64, units: &str) -> f64 {
    if units == "m" { m } else { m / M_PER_FT }
}
/// A warning value as `String(v)` for the catalog fill.
fn js_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(x) => x.as_f64().map(crate::js::num_to_string).unwrap_or_default(),
        Value::Bool(b) => if *b { "true" } else { "false" }.to_string(),
        Value::Null => "null".to_string(),
        _ => "[object Object]".to_string(),
    }
}
/// The Problems shape of rail.js's `warn(code, severity, part, vars, extra)` (`name` the alignment's name, `ref` its id).
pub(crate) fn rail_warn(
    warnings: &mut Vec<Value>,
    code: &str,
    severity: &str,
    part: &str,
    id: &str,
    name: &str,
    vars: Vec<(&str, Value)>,
    extra: Option<Value>,
) {
    let mut mv = Map::new();
    mv.insert("name".into(), json!(name));
    for (k, v) in &vars {
        mv.insert((*k).into(), v.clone());
    }
    let fills: Vec<(&str, crate::i18n::F)> = std::iter::once(("name", crate::i18n::F::S(name.to_string())))
        .chain(vars.iter().map(|(k, v)| (*k, crate::i18n::F::S(js_text(v)))))
        .collect();
    let text = crate::i18n::t(code, &fills);
    let mut o = json!({
        "code": code, "severity": severity, "text": text, "hard": false,
        "msg": { "key": code, "vars": Value::Object(mv) },
        "ref": id, "about": { "kind": "alignment", "id": id }, "part": part
    });
    if let (Some(Value::Object(xm)), Some(om)) = (extra, o.as_object_mut()) {
        for (k, v) in xm {
            om.insert(k.clone(), v.clone());
        }
    }
    warnings.push(o);
}
/// Each rail's height (mm) over the profile for a signed cant c (+ = the right rail higher) on a curve whose outer side
/// is `high` (rail.js `heights`).
fn heights(e: f64, high: &str, pivot: &str) -> (f64, f64) {
    let c = if high == "R" { e } else { -e };
    match pivot {
        "centre" => (-c / 2.0, c / 2.0),
        "inner" => {
            if high == "R" {
                (0.0, e)
            } else {
                (e, 0.0)
            }
        }
        _ => ((0.0f64).max(-c), (0.0f64).max(c)),
    }
}
fn lim_num(l: &Value, k: &str, d: f64) -> f64 {
    l.get(k).and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(d)
}
/// The ramp of one cant end: `{ end, from, to, len, shape, onTransition, gradient, rate }`.
fn ramp_of(end: &str, on: bool, from: f64, to: f64, e: f64, kind: &str, units: &str, v: Option<f64>) -> Value {
    let len = to - from;
    let shape = if on { shape_of(kind).unwrap_or("linear") } else { "linear" };
    let peak = ramp_peak(shape).unwrap_or(1.0);
    let gradient = if len > 1e-9 { (e.abs() / to_m(len, units)) * peak } else { f64::INFINITY };
    let rate = v.map(|x| gradient * x);
    json!({
        "end": end, "from": from, "to": to, "len": len, "shape": shape, "onTransition": on,
        "gradient": gradient, "rate": rate.map_or(Value::Null, |r| json!(r))
    })
}
/// `cantPlan(al, rail, { speed, minSpeed, units, id, name })`: the curve records, the cant ramps (on the transition, or
/// on the straight where the curve has none — the 0.5 Rust alignment builds circular curves only), the IFC cant segments,
/// the stations, the warnings and the pivot.
pub fn cant_plan(al: &Alignment, rail: &Value, speed: Option<f64>, min_speed: Option<f64>, units: &str, id: &str, name: &str) -> Value {
    let empty = || json!({ "curves": [], "segments": [], "warnings": [], "stations": [] });
    if !al.ok() || rail.get("on") != Some(&Value::Bool(true)) {
        return empty();
    }
    let limits = rail.get("limits").filter(|l| l.is_object()).cloned().unwrap_or_else(|| rail_defaults(units)["limits"].clone());
    let base = base_of(Some(rail));
    let u = if units == "m" { "m" } else { "ft" };
    let v = speed.filter(|x| *x > 0.0).map(|x| x / 3.6);
    let v_min = min_speed.filter(|x| *x > 0.0);
    let mut curves: Vec<Value> = Vec::new();
    let mut warnings: Vec<Value> = Vec::new();
    let mut stations: Vec<f64> = Vec::new();
    let recs = al.curves();
    for (k, c) in recs.iter().enumerate() {
        let pi = al.pis.get(c.pi_index);
        let e = pi.map_or(0.0, |p| p.cant);
        let kind = c.tr;
        let dir = if c.ccw { "left" } else { "right" };
        let high = if c.ccw { "R" } else { "L" };
        let rm = to_m(c.r, units);
        let eq = speed.filter(|x| *x > 0.0).map(|sp| equilibrium_cant(sp, rm, base));
        let eq_min = v_min.map(|sp| equilibrium_cant(sp, rm, base));
        let deficiency = eq.map(|x| x - e);
        let excess = eq_min.map(|x| e - x);
        let part = format!("pi{}", c.pi_index + 1);
        let mut ramp_in = Value::Null;
        let mut ramp_out = Value::Null;
        if e != 0.0 {
            // the ramps: over the transition (shaped like its curvature), or, with none at that end, on the straight before / after
            let grad = lim_num(&limits, "gradient", 2.25);
            let rin = if c.ls1 > 0.0 {
                ramp_of("in", true, c.ts, c.sc, e, kind, units, v)
            } else {
                ramp_of("in", false, c.ts - to_proj(e.abs() / grad, units), c.ts, e, kind, units, v)
            };
            let rout = if c.ls2 > 0.0 {
                ramp_of("out", true, c.cs, c.st, e, kind, units, v)
            } else {
                ramp_of("out", false, c.st, c.st + to_proj(e.abs() / grad, units), e, kind, units, v)
            };
            let (rin, rout) = (rin, rout);
            ramp_in = rin;
            ramp_out = rout;
            for r in [&ramp_in, &ramp_out] {
                let from = r["from"].as_f64().unwrap_or(0.0);
                let to = r["to"].as_f64().unwrap_or(0.0);
                stations.push(from);
                stations.push(to);
                let end = r["end"].as_str().unwrap_or("in");
                let end_word = if end == "in" { "TS" } else { "ST" };
                let rpart = format!("{part}-{end}");
                if r.get("onTransition") != Some(&Value::Bool(true)) {
                    rail_warn(
                        &mut warnings,
                        "rail.cant.notransition",
                        "warning",
                        &rpart,
                        id,
                        name,
                        vec![
                            ("pi", json!(c.pi_index + 1)),
                            ("cant", json!(n1s(e))),
                            ("len", json!(n2s(r["len"].as_f64().unwrap_or(0.0)))),
                            ("u", json!(u)),
                            ("end", json!(end_word)),
                        ],
                        None,
                    );
                }
                let grad = r["gradient"].as_f64().unwrap_or(f64::INFINITY);
                let max_g = lim_num(&limits, "gradient", 2.25);
                if grad > max_g + 1e-9 {
                    rail_warn(
                        &mut warnings,
                        "rail.cant.gradient",
                        "warning",
                        &rpart,
                        id,
                        name,
                        vec![("pi", json!(c.pi_index + 1)), ("end", json!(end_word)), ("g", json!(n2s(grad))), ("max", json!(n2s(max_g)))],
                        Some(json!({ "limit": max_g, "value": grad, "unit": "mm/m" })),
                    );
                }
                if let Some(rate) = r["rate"].as_f64().filter(|x| x.is_finite()) {
                    let max_r = lim_num(&limits, "rate", 55.0);
                    if rate > max_r + 1e-9 {
                        rail_warn(
                            &mut warnings,
                            "rail.cant.rate",
                            "warning",
                            &rpart,
                            id,
                            name,
                            vec![
                                ("pi", json!(c.pi_index + 1)),
                                ("end", json!(end_word)),
                                ("r", json!(n1s(rate))),
                                ("max", json!(n1s(max_r))),
                            ],
                            Some(json!({ "limit": max_r, "value": rate, "unit": "mm/s" })),
                        );
                    }
                }
            }
        }
        let max_cant = lim_num(&limits, "cant", 160.0);
        if e.abs() > max_cant + 1e-9 {
            rail_warn(
                &mut warnings,
                "rail.cant.max",
                "warning",
                &part,
                id,
                name,
                vec![("pi", json!(c.pi_index + 1)), ("cant", json!(n1s(e))), ("max", json!(n1s(max_cant)))],
                Some(json!({ "limit": max_cant, "value": e.abs(), "unit": "mm" })),
            );
        }
        if let Some(d) = deficiency {
            let max_d = lim_num(&limits, "deficiency", 130.0);
            if d > max_d + 1e-9 {
                rail_warn(
                    &mut warnings,
                    "rail.cant.deficiency",
                    "warning",
                    &part,
                    id,
                    name,
                    vec![
                        ("pi", json!(c.pi_index + 1)),
                        ("d", json!(n1s(d))),
                        ("max", json!(n1s(max_d))),
                        ("eq", json!(n1s(eq.unwrap_or(f64::NAN)))),
                        ("cant", json!(n1s(e))),
                    ],
                    Some(json!({ "limit": max_d, "value": d, "unit": "mm" })),
                );
            }
        }
        if let Some(x) = excess {
            let max_x = lim_num(&limits, "excess", 110.0);
            if x > max_x + 1e-9 {
                rail_warn(
                    &mut warnings,
                    "rail.cant.excess",
                    "warning",
                    &part,
                    id,
                    name,
                    vec![
                        ("pi", json!(c.pi_index + 1)),
                        ("x", json!(n1s(x))),
                        ("max", json!(n1s(max_x))),
                        ("eq", json!(n1s(eq_min.unwrap_or(f64::NAN)))),
                        ("cant", json!(n1s(e))),
                    ],
                    Some(json!({ "limit": max_x, "value": x, "unit": "mm" })),
                );
            }
        }
        curves.push(json!({
            "i": k + 1, "piIndex": c.pi_index, "R": c.r, "dir": dir, "high": high, "cant": e,
            "eq": eq.map_or(Value::Null, |x| json!(x)),
            "deficiency": deficiency.map_or(Value::Null, |x| json!(x)),
            "excess": excess.map_or(Value::Null, |x| json!(x)),
            "tr": kind, "ts": c.ts, "sc": c.sc, "cs": c.cs, "st": c.st, "rampIn": ramp_in, "rampOut": ramp_out
        }));
    }
    if v.is_none() && !curves.is_empty() {
        rail_warn(&mut warnings, "rail.speed.none", "note", "", id, name, Vec::new(), None);
    }
    // neighbouring curves whose ramps overlap
    for k in 1..curves.len() {
        let a = &curves[k - 1];
        let b = &curves[k];
        let a_end = a
            .get("rampOut")
            .filter(|r| r.is_object())
            .and_then(|r| r.get("to"))
            .and_then(Value::as_f64)
            .unwrap_or_else(|| a["st"].as_f64().unwrap_or(0.0));
        let b_start = b
            .get("rampIn")
            .filter(|r| r.is_object())
            .and_then(|r| r.get("from"))
            .and_then(Value::as_f64)
            .unwrap_or_else(|| b["ts"].as_f64().unwrap_or(0.0));
        let a_cant = a["cant"].as_f64().unwrap_or(0.0);
        let b_cant = b["cant"].as_f64().unwrap_or(0.0);
        if (a_cant != 0.0 || b_cant != 0.0) && b_start < a_end - 1e-9 {
            let ap = a["piIndex"].as_f64().unwrap_or(0.0) as i64 + 1;
            let bp = b["piIndex"].as_f64().unwrap_or(0.0) as i64 + 1;
            rail_warn(
                &mut warnings,
                "rail.cant.overlap",
                "warning",
                &format!("pi{ap}-{bp}"),
                id,
                name,
                vec![("a", json!(ap)), ("b", json!(bp))],
                None,
            );
        }
    }
    let pivot = rail.get("pivot").and_then(Value::as_str).unwrap_or("low");
    // the segments, in order; where ramps overlap the later piece starts where the earlier ends
    let mut segments: Vec<Value> = Vec::new();
    let mut pieces: Vec<Value> = Vec::new();
    for c in &curves {
        if c["cant"].as_f64().unwrap_or(0.0) == 0.0 {
            continue;
        }
        let ri = &c["rampIn"];
        let ro = &c["rampOut"];
        let e = c["cant"].as_f64().unwrap_or(0.0);
        pieces.push(json!({ "from": ri["from"], "to": ri["to"], "shape": ri["shape"], "e0": 0.0, "e1": e, "c": c }));
        pieces.push(json!({ "from": ri["to"], "to": ro["from"], "shape": Value::Null, "e0": e, "e1": e, "c": c }));
        pieces.push(json!({ "from": ro["from"], "to": ro["to"], "shape": ro["shape"], "e0": e, "e1": 0.0, "c": c }));
    }
    let mut at = al.start;
    let seg = |from: f64, to: f64, ty: &str, e0: f64, e1: f64, high: &str, segments: &mut Vec<Value>| {
        let a = from.max(al.start);
        let b = to.min(al.end);
        if !(b - a > 1e-9) {
            return;
        }
        let h0 = heights(e0, high, pivot);
        let h1 = heights(e1, high, pivot);
        segments.push(json!({
            "start": a, "length": b - a, "type": ty, "startCant": e0, "endCant": e1,
            "startLeft": h0.0, "startRight": h0.1, "endLeft": h1.0, "endRight": h1.1, "high": high
        }));
    };
    for p in &pieces {
        let p_from = p["from"].as_f64().unwrap_or(0.0);
        let p_to = p["to"].as_f64().unwrap_or(0.0);
        let c = &p["c"];
        let high = c["high"].as_str().unwrap_or("L");
        let from = p_from.max(at);
        if from > at + 1e-9 {
            seg(at, from, "CONSTANTCANT", 0.0, 0.0, high, &mut segments);
        }
        if p_to - from > 1e-9 {
            let shape = p["shape"].as_str().filter(|s| !s.is_empty());
            let e0 = p["e0"].as_f64().unwrap_or(0.0);
            let e1 = p["e1"].as_f64().unwrap_or(0.0);
            let val = |s: f64| -> f64 {
                if let Some(sh) = shape {
                    let uu = ((s - p_from) / (p_to - p_from)).clamp(0.0, 1.0);
                    e0 + (e1 - e0) * ramp_shape(sh, uu)
                } else {
                    e0
                }
            };
            let ty = shape.and_then(cant_type).unwrap_or("CONSTANTCANT");
            seg(from, p_to, ty, val(from), val(p_to), high, &mut segments);
        }
        at = at.max(p_to);
    }
    if al.end > at + 1e-9 {
        let high = curves.last().map_or("L", |c| c["high"].as_str().unwrap_or("L"));
        seg(at, al.end, "CONSTANTCANT", 0.0, 0.0, high, &mut segments);
    }
    json!({
        "curves": curves, "segments": segments, "warnings": warnings, "stations": stations,
        "pivot": pivot, "start": al.start, "end": al.end
    })
}

/// The ramp shape key behind an IFC cant segment type (`CANT_TYPES`'s reverse lookup).
fn shape_for_cant_type(ty: &str) -> Option<&'static str> {
    match ty {
        "LINEARTRANSITION" => Some("linear"),
        "BLOSSCURVE" => Some("bloss"),
        "HELMERTCURVE" => Some("helmert"),
        "COSINECURVE" => Some("sinehalf"),
        "SINECURVE" => Some("sine"),
        _ => None,
    }
}
/// `cantAt(plan, sta)`: the applied cant and each rail's height at a station (`{E, L, R}`; 0 outside the segments).
pub fn cant_at(plan: &Value, sta: f64) -> Value {
    let zero = || json!({ "E": 0.0, "L": 0.0, "R": 0.0 });
    let pivot = plan.get("pivot").and_then(Value::as_str).unwrap_or("low");
    let curves = plan.get("curves").and_then(Value::as_array).cloned().unwrap_or_default();
    for s in plan.get("segments").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
        let start = s.get("start").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let len = s.get("length").and_then(Value::as_f64).unwrap_or(f64::NAN);
        if sta < start - 1e-9 || sta > start + len + 1e-9 {
            continue;
        }
        let ty = s.get("type").and_then(Value::as_str).unwrap_or("");
        if ty == "CONSTANTCANT" {
            return json!({
                "E": s.get("startCant").cloned().unwrap_or(json!(0.0)),
                "L": s.get("startLeft").cloned().unwrap_or(json!(0.0)),
                "R": s.get("startRight").cloned().unwrap_or(json!(0.0))
            });
        }
        let found = if let Some(sh) = shape_for_cant_type(ty) {
            curves
                .iter()
                .find(|x| {
                    x.get("rampIn").filter(|r| r.is_object()).is_some_and(|r| {
                        let f = r["from"].as_f64().unwrap_or(f64::NAN);
                        let t = r["to"].as_f64().unwrap_or(f64::NAN);
                        sta >= f - 1e-9 && sta <= t + 1e-9 && r["shape"].as_str().and_then(cant_type) == Some(ty)
                    })
                })
                .or_else(|| {
                    curves.iter().find(|x| {
                        x.get("rampOut").filter(|r| r.is_object()).is_some_and(|r| {
                            let f = r["from"].as_f64().unwrap_or(f64::NAN);
                            let t = r["to"].as_f64().unwrap_or(f64::NAN);
                            sta >= f - 1e-9 && sta <= t + 1e-9 && r["shape"].as_str().and_then(cant_type) == Some(ty)
                        })
                    })
                })
                .map(|c| (c.clone(), sh))
        } else {
            None
        };
        let e = if let Some((c, sh)) = found {
            let r_in = c.get("rampIn").filter(|r| r.is_object()).cloned();
            let inn = r_in.as_ref().is_some_and(|r| {
                let f = r["from"].as_f64().unwrap_or(f64::NAN);
                let t = r["to"].as_f64().unwrap_or(f64::NAN);
                sta >= f - 1e-9 && sta <= t + 1e-9
            });
            let r = if inn { r_in.unwrap_or(Value::Null) } else { c.get("rampOut").cloned().unwrap_or(Value::Null) };
            let from = r["from"].as_f64().unwrap_or(0.0);
            let len = r["len"].as_f64().unwrap_or(0.0).max(1e-12);
            let uu = (sta - from) / len;
            let g = ramp_shape(sh, uu);
            let cant = c["cant"].as_f64().unwrap_or(0.0);
            cant * if inn { g } else { 1.0 - g }
        } else {
            let sc = s["startCant"].as_f64().unwrap_or(0.0);
            let ec = s["endCant"].as_f64().unwrap_or(0.0);
            sc + ((ec - sc) * (sta - start)) / len.max(1e-12)
        };
        let h = heights(e, s.get("high").and_then(Value::as_str).unwrap_or("L"), pivot);
        return json!({ "E": e, "L": h.0, "R": h.1 });
    }
    zero()
}
