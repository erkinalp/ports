//! corridor.js's parts model (0.7 D7.35) and targets (0.6 WL.25): the side parts of the assembly (lane / shoulder /
//! gutter / curb / strip / walk / daylight), the pavement courses under a part (0.7.1 71.24), the presets, the
//! normal-crown and lane-run helpers, the cleaned targets and the section-line crossing (`sectionHit`).

use crate::js::{arr, fin, max, min};
use serde_json::{Map, Value, json};

pub const PART_TYPES: [&str; 7] = ["lane", "shoulder", "gutter", "curb", "strip", "walk", "daylight"];
pub const MAX_PARTS: usize = 12;
pub const COURSE_KINDS: [&str; 6] = ["surface", "binder", "base", "subbase", "capping", "other"];
pub const MAX_LAYERS: usize = 8;
pub const TARGET_SIDES: [&str; 2] = ["L", "R"];
pub const TARGET_WHAT: [&str; 2] = ["width", "elev"];
pub const TARGET_PARTS: [&str; 2] = ["eop", "sh"];
pub const CORRIDOR_LINES: [&str; 7] = ["CL", "EOP_L", "SH_L", "DL_L", "EOP_R", "SH_R", "DL_R"];
pub const MAX_TARGETS: usize = 8;

/// `PART_CODES`: the plan / line code of each part type (a curb and the daylight have their own).
pub fn part_code(part_type: &str) -> Option<&'static str> {
    match part_type {
        "lane" => Some("LANE"),
        "shoulder" => Some("SH"),
        "gutter" => Some("FL"),
        "strip" => Some("STRIP"),
        "walk" => Some("WALK"),
        _ => None,
    }
}

/// JS `num(v, d, lo, hi)`: a finite number within limits, else the default.
fn num_in(v: Option<&Value>, d: f64, lo: f64, hi: f64) -> f64 {
    fin(v).filter(|x| *x >= lo && *x <= hi).unwrap_or(d)
}

fn clip(v: Option<&Value>, n: usize) -> String {
    crate::js::strip_controls(&crate::js::string_or_empty(v), " ").trim().chars().take(n).collect()
}

/// `defaultPart(type, units)`: the default part of a type, in the project's units (`None` for an unknown type).
pub fn default_part(part_type: &str, units: &str) -> Option<Value> {
    let m = units == "m";
    let l = |ft: f64, mm: f64| if m { mm } else { ft };
    match part_type {
        "lane" => Some(json!({ "type": "lane", "w": l(12.0, 3.6), "slope": 0.02 })),
        "shoulder" => Some(json!({ "type": "shoulder", "w": l(4.0, 1.2), "slope": 0.04 })),
        "gutter" => Some(json!({ "type": "gutter", "w": l(2.0, 0.6), "slope": 0.08 })),
        "curb" => Some(json!({ "type": "curb", "h": l(0.5, 0.15), "w": l(0.5, 0.15), "drop": 0 })),
        "strip" => Some(json!({ "type": "strip", "w": l(5.0, 1.5), "slope": -0.02 })),
        "walk" => Some(json!({ "type": "walk", "w": l(5.0, 1.8), "slope": -0.02 })),
        "daylight" => Some(json!({ "type": "daylight", "cut": 2, "fill": 3 })),
        _ => None,
    }
}

/// `presetParts(name, units)`: 'urban' = lanes, gutter, curb, planting strip, walk, daylight; anything else = rural
/// (lane, shoulder, daylight).
pub fn preset_parts(name: &str, units: &str) -> Vec<Value> {
    let p = |t: &str| default_part(t, units).unwrap_or(Value::Null);
    if name == "urban" {
        vec![p("lane"), p("lane"), p("gutter"), p("curb"), p("strip"), p("walk"), p("daylight")]
    } else {
        vec![p("lane"), p("shoulder"), p("daylight")]
    }
}

/// `cleanLayers(list, units)`: pavement courses under a part (top down): a positive thickness within 5 m / 16 ft, the
/// names cut to 60, an unknown course kind = `other`.
pub fn clean_layers(list: Option<&Value>, units: &str) -> Vec<Value> {
    let Some(list) = list.and_then(Value::as_array) else { return Vec::new() };
    let max_t = if units == "m" { 5.0 } else { 16.0 };
    let mut out = Vec::new();
    for q in list.iter().take(MAX_LAYERS) {
        if !crate::js::is_object(Some(q)) {
            continue;
        }
        let Some(t) = fin(q.get("t")).filter(|t| *t > 0.0 && *t <= max_t) else { continue };
        let course = q.get("course").and_then(Value::as_str).filter(|c| COURSE_KINDS.contains(c)).unwrap_or("other");
        out.push(json!({
            "name": clip(q.get("name"), 60),
            "material": clip(q.get("material"), 60),
            "t": crate::js::jnum(t),
            "course": course
        }));
    }
    out
}

/// `defaultLayer(units)`: a new course to edit (a placeholder thickness, not a standard).
pub fn default_layer(units: &str) -> Value {
    json!({ "name": "", "material": "", "t": if units == "m" { 0.1 } else { 0.33 }, "course": "base" })
}

/// `cleanParts(list, units)`: an untrusted list of parts: known types, finite numbers within sane limits, one daylight
/// and it last. `None` when the value is not a list.
pub fn clean_parts(list: Option<&Value>, units: &str) -> Option<Vec<Value>> {
    let items = list?.as_array()?;
    let mut out: Vec<Value> = Vec::new();
    for q in items.iter().take(64) {
        if !q.is_object() {
            continue;
        }
        let Some(ty) = q.get("type").and_then(Value::as_str).filter(|t| PART_TYPES.contains(t)) else { continue };
        let Some(d) = default_part(ty, units) else { continue };
        let df = |k: &str| d.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        if ty == "daylight" {
            if !out.iter().any(|x| x.get("type").and_then(Value::as_str) == Some("daylight")) {
                let cut = num_in(q.get("cut"), df("cut"), 0.05, 1000.0);
                let fill = num_in(q.get("fill"), df("fill"), 0.05, 1000.0);
                out.push(json!({ "type": "daylight", "cut": crate::js::jnum(cut), "fill": crate::js::jnum(fill) }));
            }
            continue;
        }
        if ty == "curb" {
            out.push(json!({
                "type": "curb",
                "h": crate::js::jnum(num_in(q.get("h"), df("h"), 0.0, 5.0)),
                "w": crate::js::jnum(num_in(q.get("w"), df("w"), 0.0, 10.0)),
                "drop": crate::js::jnum(num_in(q.get("drop"), 0.0, 0.0, 5.0))
            }));
        } else {
            let ly = clean_layers(q.get("layers"), units);
            let mut o = Map::new();
            o.insert("type".into(), Value::String(ty.to_string()));
            o.insert("w".into(), crate::js::jnum(num_in(q.get("w"), df("w"), 0.0, 100.0)));
            o.insert("slope".into(), crate::js::jnum(num_in(q.get("slope"), df("slope"), -0.5, 0.5)));
            if !ly.is_empty() {
                o.insert("layers".into(), Value::Array(ly));
            }
            out.push(Value::Object(o));
        }
        if out.len() >= MAX_PARTS {
            break;
        }
    }
    if let Some(di) = out.iter().position(|x| x.get("type").and_then(Value::as_str) == Some("daylight"))
        && di + 1 < out.len()
    {
        let d = out.remove(di);
        out.push(d);
    }
    Some(out)
}

/// `cleanSides(o, units)`: the cleaned `{ L, R }` of an untrusted object, or `None` when neither side has a part.
pub fn clean_sides(o: Option<&Value>, units: &str) -> Option<Value> {
    let o = o.filter(|x| x.is_object())?;
    let l = clean_parts(o.get("L"), units).unwrap_or_default();
    let r = clean_parts(o.get("R"), units).unwrap_or_default();
    if l.is_empty() && r.is_empty() { None } else { Some(json!({ "L": l, "R": r })) }
}

/// `ncOf(asm)`: the normal-crown slope a corridor starts from: the first lane's on L then R, else the simple
/// assembly's lane slope.
pub fn nc_of(asm: Option<&Value>) -> f64 {
    let q = asm.and_then(|a| a.get("parts")).and_then(|p| {
        ["L", "R"].iter().find_map(|k| arr(p.get(*k)).iter().find(|x| x.get("type").and_then(Value::as_str) == Some("lane")))
    });
    match q {
        Some(q) => q.get("slope").and_then(Value::as_f64).unwrap_or(f64::NAN),
        None => asm.and_then(|a| a.get("laneSlope")).and_then(Value::as_f64).unwrap_or(0.02),
    }
}

/// `laneRunWidth(asm)`: the width of the lanes in a row from the centreline (the widest side's lane run).
pub fn lane_run_width(asm: Option<&Value>) -> f64 {
    let parts = asm.and_then(|a| a.get("parts")).filter(|p| crate::js::truthy(Some(p)));
    let fallback = || asm.and_then(|a| a.get("lane")).and_then(Value::as_f64).unwrap_or(12.0);
    let Some(parts) = parts else { return fallback() };
    let run = |side: &str| -> f64 {
        let mut w = 0.0f64;
        for q in arr(parts.get(side)) {
            if q.get("type").and_then(Value::as_str) != Some("lane") {
                break;
            }
            w += q.get("w").and_then(Value::as_f64).unwrap_or(f64::NAN);
        }
        w
    };
    let (a, b) = (run("L"), run("R"));
    let m = if a.is_nan() || b.is_nan() { f64::NAN } else { max(a, b) };
    if m == 0.0 || m.is_nan() { fallback() } else { m }
}

fn digits_ok(id: &str, prefix: &str) -> bool {
    let Some(rest) = id.strip_prefix(prefix) else { return false };
    !rest.is_empty() && rest.len() <= 16 && rest.bytes().all(|b| b.is_ascii_digit())
}

/// `cleanTargets(list)`: the corridor's WL.25 targets: one per side / kind / point, from a feature, corridor line,
/// alignment or offset alignment.
pub fn clean_targets(list: Option<&Value>) -> Vec<Value> {
    let Some(items) = list.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for g in items.iter().take(64) {
        if !g.is_object() {
            continue;
        }
        let Some(side) = g.get("side").and_then(Value::as_str).filter(|s| TARGET_SIDES.contains(s)) else { continue };
        let Some(what) = g.get("what").and_then(Value::as_str).filter(|s| TARGET_WHAT.contains(s)) else { continue };
        let Some(part) = g.get("part").and_then(Value::as_str).filter(|s| TARGET_PARTS.contains(s)) else { continue };
        let f = g.get("from");
        let id = crate::js::string_or_empty(f.and_then(|x| x.get("id")));
        let kind = f.and_then(|x| x.get("kind")).and_then(Value::as_str).unwrap_or("");
        let mut from = Map::new();
        match kind {
            "feature" if digits_ok(&id, "f") => {
                from.insert("kind".into(), Value::String("feature".into()));
                from.insert("id".into(), Value::String(id));
            }
            "corridor" if digits_ok(&id, "a") => {
                let Some(line) = f.and_then(|x| x.get("line")).and_then(Value::as_str).filter(|l| CORRIDOR_LINES.contains(l)) else {
                    continue;
                };
                from.insert("kind".into(), Value::String("corridor".into()));
                from.insert("id".into(), Value::String(id));
                from.insert("line".into(), Value::String(line.to_string()));
            }
            "alignment" if digits_ok(&id, "a") => {
                from.insert("kind".into(), Value::String("alignment".into()));
                from.insert("id".into(), Value::String(id));
            }
            "offset" if digits_ok(&id, "oa") => {
                from.insert("kind".into(), Value::String("offset".into()));
                from.insert("id".into(), Value::String(id));
            }
            _ => continue,
        }
        let key = format!("{side}{what}{part}");
        if seen.iter().any(|k| k == &key) {
            continue;
        }
        seen.push(key);
        out.push(json!({ "side": side, "what": what, "part": part, "from": Value::Object(from) }));
        if out.len() >= MAX_TARGETS {
            break;
        }
    }
    out
}

/// `sectionHit(p, ux, uy, line)`: where the ray from p along (ux, uy) first crosses the 3D polyline `line` (t > 0, the
/// distance out), with the line's z there (by length along the crossed segment). `(t, z)` or `None`.
pub fn section_hit(px: f64, py: f64, ux: f64, uy: f64, line: &[Value]) -> Option<(f64, f64)> {
    let mut best: Option<(f64, f64)> = None;
    let g = |q: &Value, k: &str| q.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    for i in 1..line.len() {
        let (Some(a), Some(b)) = (line.get(i - 1), line.get(i)) else { continue };
        let (dx, dy) = (g(b, "x") - g(a, "x"), g(b, "y") - g(a, "y"));
        let den = ux * dy - uy * dx;
        if den.abs() < 1e-15 {
            continue;
        }
        let (wx, wy) = (g(a, "x") - px, g(a, "y") - py);
        let t = (wx * dy - wy * dx) / den;
        let u = (wx * uy - wy * ux) / den;
        if t <= 1e-9 || u < -1e-12 || u > 1.0 + 1e-12 {
            continue;
        }
        if best.is_none_or(|(bt, _)| t < bt) {
            let uu = min(1.0, max(0.0, u));
            let z = g(a, "z") + uu * (g(b, "z") - g(a, "z"));
            best = Some((t, z));
        }
    }
    best
}

/// `courseQuantities(info)` (0.7.1 71.24): the plan area and volume of every course under every part with courses —
/// the part's plan width between neighbouring sections (averaged) × the station step, × the course thickness, with the
/// first / last station as its length.
pub fn course_quantities(info: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let g = |q: &Value, k: &str| q.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    for c in arr(info.and_then(|i| i.get("courses"))) {
        let edges = arr(c.get("edges"));
        let mut area = 0.0f64;
        for k in 1..edges.len() {
            let (Some(a), Some(b)) = (edges.get(k - 1), edges.get(k)) else { continue };
            let w = |e: &Value| -> f64 {
                let (Some(ii), Some(oo)) = (e.get("i"), e.get("o")) else { return f64::NAN };
                (g(oo, "x") - g(ii, "x")).hypot(g(oo, "y") - g(ii, "y"))
            };
            area += ((w(a) + w(b)) / 2.0) * (g(b, "sta") - g(a, "sta"));
        }
        let length = match (edges.first(), edges.last()) {
            (Some(a), Some(b)) => g(b, "sta") - g(a, "sta"),
            _ => f64::NAN,
        };
        for (k, l) in arr(c.get("layers")).iter().enumerate() {
            let t = g(l, "t");
            out.push(json!({
                "side": c.get("side"),
                "code": c.get("code"),
                "part": c.get("part"),
                "k": k,
                "name": l.get("name"),
                "material": l.get("material"),
                "course": l.get("course"),
                "t": l.get("t"),
                "area": crate::js::jnum(area),
                "volume": crate::js::jnum(area * t),
                "length": crate::js::jnum(length)
            }));
        }
    }
    out
}
