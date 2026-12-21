//! lib/steelstair/steelstair.js (0.10 SU.1814c, 0.11 SU.1814c): the steel stair generator — the four rule sets with
//! citations, defaults, untrusted-record cleaning, riser/going solver with rule problems, the stair as parts
//! (stringers with end cuts and holes, folded/chequer/grating treads, landings with beams/cross angles/cover/posts/base
//! plates, rails with posts/balusters), welds, steps, cut list + CSV, tread shop detail and the BIM element.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]

use serde_json::{Map, Value, json};
use std::sync::OnceLock;

const R: f64 = std::f64::consts::PI / 180.0;
const DENSITY: f64 = 7850.0;
const INCH: f64 = 25.4;
const DATA: &str = include_str!("steelstair_rules.json");

fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(DATA).unwrap_or_else(|_| json!({})))
}
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}
fn r1(v: f64) -> f64 {
    js_round(v * 10.0) / 10.0
}
fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    hi.min(lo.max(v))
}
fn num_text(f: f64) -> String {
    if f == 0.0 {
        return "0".to_string();
    }
    if f.fract() == 0.0 && f.abs() < 1e15 { format!("{}", f as i64) } else { format!("{f}") }
}
fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                num_text(n.as_f64().unwrap_or(0.0))
            }
        }
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        Value::Array(a) => a.iter().map(js_str_short).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".to_string(),
    }
}
fn js_str_short(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        other => js_str(other),
    }
}
fn js_number(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() { 0.0 } else { t.parse::<f64>().unwrap_or(f64::NAN) }
        }
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::Null => 0.0,
        Value::Array(a) => {
            if a.is_empty() {
                0.0
            } else if a.len() == 1 {
                js_number(&a[0])
            } else {
                f64::NAN
            }
        }
        _ => f64::NAN,
    }
}
fn numf(v: Option<&Value>, lo: f64, hi: f64, d: f64) -> Option<f64> {
    let n = match v {
        None | Some(Value::Null) => d,
        Some(x) => js_number(x),
    };
    if n.is_finite() && n >= lo && n <= hi { Some(n) } else { None }
}
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(s)) => !s.is_empty(),
        _ => true,
    }
}
fn gf(v: &Value, k: &str, d: f64) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(d)
}
fn gs(v: &Value, k: &str) -> String {
    v.get(k).map(js_str).unwrap_or_default()
}

/// `rule(id)`: one rule set (unknown id → the default).
pub fn rule(id: &str) -> Value {
    let rules = data().get("RULES").cloned().unwrap_or(json!({}));
    rules.get(id).or_else(|| rules.get("us-ibc-2021")).cloned().unwrap_or(json!({}))
}
/// `RULES` as JSON.
pub fn rules() -> Value {
    data().get("RULES").cloned().unwrap_or(json!({}))
}
pub const DEFAULT_RULE: &str = "us-ibc-2021";
/// `COMFORT`.
pub fn comfort() -> Value {
    data().get("COMFORT").cloned().unwrap_or(json!({ "min": 600.0, "max": 650.0 }))
}
/// `TREAD_TYPES`.
pub fn tread_types() -> Value {
    data().get("TREAD_TYPES").cloned().unwrap_or(json!(["chequer", "grating", "folded"]))
}
fn rule_known(id: &str) -> bool {
    data().get("RULES").and_then(|r| r.get(id)).is_some()
}

/// `defaults(ruleId)`.
pub fn defaults(rule_id: Option<&str>) -> Value {
    let ru = rule(rule_id.unwrap_or(DEFAULT_RULE));
    let top = ru.get("topRailAsHandrail").filter(|v| truthy(Some(v)));
    let hand = ru.get("handrail").filter(|v| truthy(Some(v)));
    let hr = if let Some(t) = top {
        (gf(t, "min", 0.0) + gf(t, "max", 0.0)) / 2.0
    } else if let Some(h) = hand {
        (gf(h, "min", 0.0) + gf(h, "max", 0.0)) / 2.0
    } else {
        900.0
    };
    let opening = ru.get("opening").filter(|v| truthy(Some(v)));
    let gap = opening.map(|o| js_number(o).min(100.0)).unwrap_or(100.0);
    json!({
        "gen": 1, "rule": ru.get("id"), "dir": 0, "rise": 3000, "run": 0, "width": 1000,
        "treadType": "folded", "stringer": "C10x15.3", "material": "A36",
        "tread": { "t": 4, "nosing": 25, "fold": 40, "bolt": 12, "barDepth": 25, "barT": 5, "barPitch": 30 },
        "fix": "auto", "endCuts": "floor", "postBase": true, "baseT": 12, "anchor": 16,
        "landings": -1, "landingDepth": 0, "landingPosts": true, "postSection": "HSS4x4x1/4", "crossSection": "L3x3x1/4",
        "rails": "both", "railTop": js_round(hr), "railSection": "Pipe1-1/2STD", "postSection2": "PL25x25",
        "postSpacing": 1200, "infill": "balusters", "balusterBar": "PL16x16", "balusterGap": gap
    })
}
fn clean_field(v: Option<&Value>, dv: &str, n: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => dv.to_string(),
        Some(x) => js_str(x),
    };
    let cleaned: String = s.chars().filter(|c| (*c as u32) > 0x1f).collect();
    let t: String = cleaned.trim().chars().take(n).collect();
    if t.is_empty() { dv.to_string() } else { t }
}
/// `clean(rec)`: every field checked, missing from the defaults; null when a number is out of range.
pub fn clean(rec: &Value) -> Option<Value> {
    if !rec.is_object() {
        return None;
    }
    let rule_id = rec.get("rule").and_then(Value::as_str).filter(|r| rule_known(r)).unwrap_or(DEFAULT_RULE);
    let d = defaults(Some(rule_id));
    let tr = rec.get("tread").cloned().unwrap_or_else(|| json!({}));
    let dt = d.get("tread").cloned().unwrap_or_else(|| json!({}));
    let tstr = |k: &str| tr.get(k);
    let pick_str = |v: Option<&Value>, allowed: &[&str], dv: &str| -> String {
        match v.and_then(Value::as_str) {
            Some(s) if allowed.contains(&s) => s.to_string(),
            _ => dv.to_string(),
        }
    };
    let x = numf(rec.get("x"), -1e7, 1e7, 0.0)?;
    let y = numf(rec.get("y"), -1e7, 1e7, 0.0)?;
    let z = numf(rec.get("z"), -1e7, 1e7, 0.0)?;
    let dir = numf(rec.get("dir"), -3600.0, 3600.0, gf(&d, "dir", 0.0))?;
    let rise = numf(rec.get("rise"), 600.0, 12000.0, gf(&d, "rise", 3000.0))?;
    let run = numf(rec.get("run"), 0.0, 40000.0, gf(&d, "run", 0.0))?;
    let width = numf(rec.get("width"), 400.0, 5000.0, gf(&d, "width", 1000.0))?;
    let tread_type = pick_str(rec.get("treadType"), &["chequer", "grating", "folded"], &gs(&d, "treadType"));
    let tt = numf(tstr("t"), 2.0, 25.0, gf(&dt, "t", 4.0))?;
    let tn = numf(tstr("nosing"), 0.0, 100.0, gf(&dt, "nosing", 25.0))?;
    let tf = numf(tstr("fold"), 20.0, 100.0, gf(&dt, "fold", 40.0))?;
    let tb = numf(tstr("bolt"), 6.0, 24.0, gf(&dt, "bolt", 12.0))?;
    let tbd = numf(tstr("barDepth"), 15.0, 80.0, gf(&dt, "barDepth", 25.0))?;
    let tbt = numf(tstr("barT"), 2.0, 12.0, gf(&dt, "barT", 5.0))?;
    let tbp = numf(tstr("barPitch"), 15.0, 80.0, gf(&dt, "barPitch", 30.0))?;
    let fix = pick_str(rec.get("fix"), &["auto", "weld", "bolt"], &gs(&d, "fix"));
    let landings = numf(rec.get("landings"), -1.0, 4.0, gf(&d, "landings", -1.0))?;
    let landing_depth = numf(rec.get("landingDepth"), 0.0, 5000.0, gf(&d, "landingDepth", 0.0))?;
    let end_cuts = if rec.get("endCuts").and_then(Value::as_str) == Some("floor") { "floor" } else { "square" };
    let post_base = match rec.get("postBase") {
        None => false,
        Some(v) => truthy(Some(v)),
    };
    let base_t = numf(rec.get("baseT"), 6.0, 40.0, gf(&d, "baseT", 12.0))?;
    let anchor = numf(rec.get("anchor"), 8.0, 36.0, gf(&d, "anchor", 16.0))?;
    let landing_posts = match rec.get("landingPosts") {
        None => truthy(d.get("landingPosts")),
        Some(v) => truthy(Some(v)),
    };
    let rails = pick_str(rec.get("rails"), &["both", "left", "right", "none"], &gs(&d, "rails"));
    let rail_default = if rec.get("rule").and_then(Value::as_str).is_some_and(rule_known) {
        gf(&defaults(Some(rule_id)), "railTop", 914.0)
    } else {
        gf(&d, "railTop", 914.0)
    };
    let rail_top = numf(rec.get("railTop"), 500.0, 1500.0, rail_default)?;
    let post_spacing = numf(rec.get("postSpacing"), 400.0, 3000.0, gf(&d, "postSpacing", 1200.0))?;
    let infill = pick_str(rec.get("infill"), &["balusters", "none"], &gs(&d, "infill"));
    let gap = numf(rec.get("balusterGap"), 20.0, 600.0, gf(&d, "balusterGap", 100.0))?;
    let dirn = ((dir % 360.0) + 360.0) % 360.0;
    Some(json!({
        "gen": 1, "rule": rule_id, "x": x, "y": y, "z": z, "dir": dirn, "rise": rise, "run": run, "width": width,
        "treadType": tread_type,
        "stringer": clean_field(rec.get("stringer"), &gs(&d, "stringer"), 40),
        "material": clean_field(rec.get("material"), &gs(&d, "material"), 30),
        "tread": { "t": tt, "nosing": tn, "fold": tf, "bolt": tb, "barDepth": tbd, "barT": tbt, "barPitch": tbp },
        "fix": fix, "landings": landings, "landingDepth": landing_depth,
        "endCuts": end_cuts, "postBase": post_base, "baseT": base_t, "anchor": anchor,
        "landingPosts": landing_posts,
        "postSection": clean_field(rec.get("postSection"), &gs(&d, "postSection"), 40),
        "crossSection": clean_field(rec.get("crossSection"), &gs(&d, "crossSection"), 40),
        "rails": rails, "railTop": rail_top,
        "railSection": clean_field(rec.get("railSection"), &gs(&d, "railSection"), 40),
        "postSection2": clean_field(rec.get("postSection2"), &gs(&d, "postSection2"), 40),
        "postSpacing": post_spacing, "infill": infill,
        "balusterBar": clean_field(rec.get("balusterBar"), &gs(&d, "balusterBar"), 40), "balusterGap": gap
    }))
}

fn between(v: f64, rg: Option<&Value>) -> bool {
    let Some(r) = rg else { return true };
    let ok_min = r.get("min").and_then(Value::as_f64).is_none_or(|m| v >= m - 1e-6);
    let ok_max = r.get("max").and_then(Value::as_f64).is_none_or(|m| v <= m + 1e-6);
    ok_min && ok_max
}
fn miss(v: f64, rg: Option<&Value>) -> f64 {
    let Some(r) = rg else { return 0.0 };
    if let Some(m) = r.get("min").and_then(Value::as_f64) {
        if v < m {
            return m - v;
        }
    }
    if let Some(m) = r.get("max").and_then(Value::as_f64) {
        if v > m {
            return v - m;
        }
    }
    0.0
}
fn round_opt(v: Option<f64>) -> Value {
    match v {
        Some(x) => json!(r1(x)),
        None => Value::Null,
    }
}

/// `solve(rec)`: risers/going/flights, run, pitch, Blondel and rule problems.
pub fn solve(rec0: &Value) -> Value {
    let rec = clean(rec0).unwrap_or_else(|| defaults(None));
    let ru = rule(&gs(&rec, "rule"));
    let h = gf(&rec, "rise", 3000.0);
    let w = gf(&rec, "width", 1000.0);
    let landings = gf(&rec, "landings", -1.0);
    let max_fr = ru.get("maxFlightRise").and_then(Value::as_f64).filter(|x| *x != 0.0);
    let f_from_rule = match max_fr {
        Some(m) => (h / m - 1e-9).ceil(),
        None => 1.0,
    };
    let f = f_from_rule.max(if landings >= 0.0 { landings + 1.0 } else { 1.0 });
    let land_min = match ru.pointer("/landing/min").and_then(Value::as_f64) {
        Some(x) if x != 0.0 => x,
        _ => 0.0,
    };
    let ld_in = gf(&rec, "landingDepth", 0.0);
    let land_d = w.max(land_min).max(if ld_in != 0.0 { ld_in } else { 0.0 });
    let rmin = ru.pointer("/riser/min").and_then(Value::as_f64).unwrap_or(100.0);
    let rmax = ru.pointer("/riser/max").and_then(Value::as_f64).unwrap_or(300.0);
    let gmin = ru.pointer("/going/min").and_then(Value::as_f64).unwrap_or(150.0);
    let gmax = ru.pointer("/going/max").and_then(Value::as_f64).unwrap_or(600.0);
    let comfort = comfort();
    let cmin = gf(&comfort, "min", 600.0);
    let cmax = gf(&comfort, "max", 650.0);
    let lo = (2.0 * f).max((h / rmax - 1e-9).ceil());
    let hi = lo.max((h / rmin + 1e-9).floor());
    struct Best {
        n: f64,
        riser: f64,
        going: f64,
        pitch: f64,
        pen: f64,
    }
    let mut best: Option<Best> = None;
    let blondel = ru.get("blondel").filter(|v| truthy(Some(v)));
    let run_in = gf(&rec, "run", 0.0);
    let mut nv = lo;
    while nv <= hi + 2.0 {
        let riser = h / nv;
        let treads = nv - f;
        if treads >= 1.0 {
            let bl_lo = blondel.and_then(|b| b.get("min")).and_then(Value::as_f64).unwrap_or(cmin);
            let bl_hi = blondel.and_then(|b| b.get("max")).and_then(Value::as_f64).unwrap_or(cmax);
            let going =
                if run_in > 0.0 { (run_in - (f - 1.0) * land_d) / treads } else { clamp((bl_lo + bl_hi) / 2.0 - 2.0 * riser, gmin, gmax) };
            let pitch = riser.atan2(going) / R;
            let bl = 2.0 * riser + going;
            let pen = miss(riser, ru.get("riser")) * 10.0
                + miss(going, ru.get("going")) * 10.0
                + miss(bl, blondel) * (if blondel.is_some() { 10.0 } else { 1.0 })
                + miss(pitch, ru.get("pitch")) * 20.0
                + (bl - (bl_lo + bl_hi) / 2.0).abs() * 0.01;
            if best.as_ref().is_none_or(|b| pen < b.pen - 1e-9) {
                best = Some(Best { n: nv, riser, going, pitch, pen });
            }
        }
        nv += 1.0;
    }
    let best = match best {
        Some(b) => b,
        None => Best { n: lo, riser: h / lo, going: 0.0, pitch: 0.0, pen: 0.0 },
    };
    let n = best.n;
    let riser = best.riser;
    let going = best.going;
    let pitch = best.pitch;
    let mut flights: Vec<Value> = Vec::new();
    let mut k = 0.0f64;
    while k < f {
        let risers = (n / f).floor() + if k < (n % f) { 1.0 } else { 0.0 };
        flights.push(json!({ "risers": risers, "treads": risers - 1.0 }));
        k += 1.0;
    }
    let run = (n - f) * going + (f - 1.0) * land_d;
    let bl = 2.0 * riser + going;
    let mut problems: Vec<Value> = Vec::new();
    if !between(riser, ru.get("riser")) {
        problems.push(json!({ "code": "riser", "fills": { "v": r1(riser), "min": round_opt(ru.pointer("/riser/min").and_then(Value::as_f64)), "max": round_opt(ru.pointer("/riser/max").and_then(Value::as_f64)) } }));
    }
    if !between(going, ru.get("going")) {
        problems.push(json!({ "code": "going", "fills": { "v": r1(going), "min": round_opt(ru.pointer("/going/min").and_then(Value::as_f64)), "max": round_opt(ru.pointer("/going/max").and_then(Value::as_f64)) } }));
    }
    if let Some(b) = blondel {
        if !between(bl, Some(b)) {
            problems.push(json!({ "code": "blondel", "fills": { "v": r1(bl), "min": b.get("min"), "max": b.get("max") } }));
        }
    } else if !between(bl, Some(&comfort)) {
        problems.push(json!({ "code": "comfort", "fills": { "v": r1(bl), "min": cmin, "max": cmax } }));
    }
    if let Some(p) = ru.get("pitch").filter(|v| truthy(Some(v))) {
        if !between(pitch, Some(p)) {
            problems.push(json!({ "code": "pitch", "fills": { "v": r1(pitch), "min": p.get("min"), "max": p.get("max") } }));
        }
    }
    if let Some(mw) = ru.get("minWidth").and_then(Value::as_f64).filter(|v| *v != 0.0) {
        if w < mw - 1e-6 {
            problems.push(json!({ "code": "width", "fills": { "v": w, "min": r1(mw) } }));
        }
    }
    if let Some(mfr) = max_fr {
        if flights.iter().any(|f2| f2.get("risers").and_then(Value::as_f64).unwrap_or(0.0) * riser > mfr + 1e-6) {
            problems.push(json!({ "code": "flight", "fills": { "max": r1(mfr) } }));
        }
    }
    if run_in > 0.0 && going <= 0.0 {
        problems.push(json!({ "code": "run", "fills": { "run": run_in } }));
    }
    json!({
        "n": n, "flights": flights, "riser": riser, "going": going, "run": run, "pitch": pitch,
        "blondel": bl, "landingDepth": land_d, "rule": ru.get("id"), "problems": problems
    })
}

fn hypot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let dz = b[2] - a[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}
fn arr3(v: Option<&Value>) -> [f64; 3] {
    let a = v.and_then(Value::as_array);
    [
        a.and_then(|q| q.first()).and_then(Value::as_f64).unwrap_or(0.0),
        a.and_then(|q| q.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
        a.and_then(|q| q.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
    ]
}
fn p3(v: [f64; 3]) -> Value {
    json!(v)
}
fn index_of_key(parts: &[Value], key: &str) -> Option<usize> {
    parts.iter().position(|p| p.get("key").and_then(Value::as_str) == Some(key))
}

/// `build(rec, { profileOf })`: the stair as parts, welds, flights, landings, rails, steps, stats and problems.
pub fn build(rec0: &Value, profile_of: &dyn Fn(&str) -> Option<Value>) -> Value {
    let rec = clean(rec0).unwrap_or_else(|| defaults(None));
    let so = solve(&rec);
    let ru = rule(&gs(&rec, "rule"));
    let r = gf(&so, "riser", 0.0);
    let g = gf(&so, "going", 0.0);
    let tr = rec.get("tread").cloned().unwrap_or_else(|| json!({}));
    let mut problems: Vec<Value> = so.get("problems").and_then(Value::as_array).cloned().unwrap_or_default();
    let dir = gf(&rec, "dir", 0.0);
    let c = (dir * R).cos();
    let sn = (dir * R).sin();
    let x0 = gf(&rec, "x", 0.0);
    let y0 = gf(&rec, "y", 0.0);
    let z0 = gf(&rec, "z", 0.0);
    let pp = move |along: f64, across: f64, up: f64| -> [f64; 3] { [x0 + c * along - sn * across, y0 + sn * along + c * across, z0 + up] };
    let stringer_name = gs(&rec, "stringer");
    let sp = profile_of(&stringer_name);
    if sp.is_none() {
        problems.push(json!({ "code": "stringer", "fills": { "name": stringer_name } }));
    }
    let is_pl = sp.as_ref().map(|p| p.get("kind").and_then(Value::as_str) == Some("PL")).unwrap_or(false);
    let sw = match &sp {
        Some(p) => {
            if is_pl {
                gf(p, "t", 0.0)
            } else {
                gf(p, "width", 0.0)
            }
        }
        None => 100.0,
    };
    let sd = match &sp {
        Some(p) => {
            if is_pl {
                gf(p, "b", 0.0)
            } else {
                gf(p, "depth", 0.0)
            }
        }
        None => 250.0,
    };
    let k = r / g;
    let ang = k.atan();
    let cos_a = ang.cos();
    let sin_a = ang.sin();
    let drop = (sd / 2.0 - 50.0) / cos_a;
    let tr_t = gf(&tr, "t", 0.0);
    if sd / 2.0 - 50.0 < tr_t + 10.0 {
        problems.push(json!({ "code": "shallow", "fills": { "name": stringer_name } }));
    }
    let width = gf(&rec, "width", 1000.0);
    let half = width / 2.0 + sw / 2.0;
    let fix = gs(&rec, "fix");
    let tread_type = gs(&rec, "treadType");
    let fix_bolt = fix == "bolt" || (fix == "auto" && tread_type != "chequer");
    let nosing = gf(&tr, "nosing", 0.0);
    let fold = gf(&tr, "fold", 0.0);
    let bolt = gf(&tr, "bolt", 0.0);
    let depth = g + nosing;
    let t_eff = if tread_type == "grating" {
        js_round((gf(&tr, "barDepth", 0.0) * gf(&tr, "barT", 0.0) / gf(&tr, "barPitch", 0.0)) * 100.0) / 100.0
    } else {
        tr_t
    };
    let material = gs(&rec, "material");
    let mut parts: Vec<Value> = Vec::new();
    let mut welds: Vec<Value> = Vec::new();
    let mut steps: Vec<Value> = Vec::new();
    let add = |parts: &mut Vec<Value>, p: Value| -> String {
        let key = p.get("key").and_then(Value::as_str).unwrap_or("").to_string();
        let mut base = Map::new();
        base.insert("position".into(), json!("middle"));
        base.insert("rotation".into(), json!(0));
        base.insert("attachTo".into(), Value::Null);
        base.insert("holes".into(), json!([]));
        for (kk, vv) in p.as_object().into_iter().flatten() {
            base.insert(kk.clone(), vv.clone());
        }
        parts.push(Value::Object(base));
        key
    };
    let role_stringer_l = "Stringer, left";
    let role_stringer_r = "Stringer, right";
    let role_tread = if tread_type == "grating" {
        "Grating tread"
    } else if tread_type == "folded" {
        "Folded tread"
    } else {
        "Chequer tread"
    };
    let role_nosing = "Tread nosing return";
    let end_cuts = gs(&rec, "endCuts");
    let c_rot = |sign: f64| -> f64 {
        if sp.as_ref().is_some_and(|p| p.get("kind").and_then(Value::as_str) == Some("C")) {
            if sign > 0.0 { 180.0 } else { 0.0 }
        } else if is_pl {
            90.0
        } else {
            0.0
        }
    };
    let landing_posts = truthy(rec.get("landingPosts"));
    let post_base = truthy(rec.get("postBase"));
    let base_t = gf(&rec, "baseT", 12.0);
    let anchor = gf(&rec, "anchor", 16.0);
    let landing_posts_section = gs(&rec, "postSection");
    let cross_section = gs(&rec, "crossSection");
    let landings_depth = gf(&so, "landingDepth", 0.0);
    let flights_in = so.get("flights").and_then(Value::as_array).cloned().unwrap_or_default();
    let flight_count = flights_in.len();
    let mut s = 0.0f64;
    let mut z = 0.0f64;
    let mut flights_out: Vec<Value> = Vec::new();
    let mut landings: Vec<Value> = Vec::new();
    for (fi, fl) in flights_in.iter().enumerate() {
        let fk = format!("f{}", fi + 1);
        let asm = format!("flight{}", fi + 1);
        let nk = fl.get("risers").and_then(Value::as_f64).unwrap_or(0.0);
        let axis_z = |a: f64| z + k * (a - s + g) - drop;
        let a0 = s + drop / k - g;
        let a1 = s + (nk * r + drop) / k - g;
        let main_key = format!("{fk}stringerL");
        for (sk, sign, role) in [("stringerL", 1.0f64, role_stringer_l), ("stringerR", -1.0, role_stringer_r)] {
            let cut_length = ((s + (nk - 1.0) * g) - a0) / cos_a + (sd / 2.0) * k + (sd / 2.0) / k;
            let planes = if end_cuts == "floor" {
                json!({
                    "start": { "n": [0.0, 0.0, -1.0], "p": pp(a0, sign * half, z) },
                    "end": { "n": [c, sn, 0.0], "p": pp(s + (nk - 1.0) * g, sign * half, z + nk * r) }
                })
            } else {
                Value::Null
            };
            let start = pp(a0, sign * half, axis_z(a0));
            let end = pp(a1, sign * half, axis_z(a1));
            let l_val = if !planes.is_null() { cut_length } else { hypot3(start, end) };
            add(
                &mut parts,
                json!({
                    "key": format!("{fk}{sk}"), "type": "stringer", "group": asm, "role": role,
                    "profileName": stringer_name, "material": material,
                    "start": p3(start), "end": p3(end), "rotation": c_rot(sign),
                    "attachTo": if sk == "stringerL" { Value::Null } else { json!(main_key) },
                    "holes": [], "planes": planes, "_L": l_val
                }),
            );
        }
        let li = index_of_key(&parts, &main_key).unwrap_or(0);
        let ri = index_of_key(&parts, &format!("{fk}stringerR")).unwrap_or(li);
        for j in 1..=(fl.get("treads").and_then(Value::as_f64).unwrap_or(0.0) as i64) {
            let jf = j as f64;
            let top = z + jf * r;
            let front = s + (jf - 1.0) * g - nosing;
            let back = s + jf * g;
            let mid = front + depth / 2.0;
            steps.push(json!({ "flight": fi + 1, "n": j, "front": front, "back": back, "top": top }));
            let key = format!("{fk}tread{j}");
            add(
                &mut parts,
                json!({
                    "key": key, "type": "plate", "group": asm, "role": role_tread,
                    "profileName": format!("PL{}x{}", num_text(t_eff), num_text(r1(depth))),
                    "material": material,
                    "start": p3(pp(mid, width / 2.0, top - t_eff / 2.0)), "end": p3(pp(mid, -width / 2.0, top - t_eff / 2.0)),
                    "attachTo": main_key
                }),
            );
            if tread_type == "folded" {
                add(
                    &mut parts,
                    json!({
                        "key": format!("{key}n"), "type": "plate", "group": asm, "role": role_nosing,
                        "profileName": format!("PL{}x{}", num_text(t_eff), num_text(fold)),
                        "material": material,
                        "start": p3(pp(front + t_eff / 2.0, width / 2.0, top - t_eff - fold / 2.0)),
                        "end": p3(pp(front + t_eff / 2.0, -width / 2.0, top - t_eff - fold / 2.0)),
                        "rotation": 90.0, "attachTo": key
                    }),
                );
            }
            for sg in [format!("{fk}stringerL"), format!("{fk}stringerR")] {
                welds.push(json!({
                    "between": [sg, key], "size": 6.0f64.min(tr_t),
                    "length": if fix_bolt { 0.0 } else { 2.0 * depth }, "where": "treads to stringers", "bolted": fix_bolt
                }));
            }
            if fix_bolt {
                for f in [0.3f64, 0.7] {
                    let af = front + f * depth;
                    let zf = top - t_eff - fold / 2.0;
                    for (idx, _sign) in [(li, 1.0f64), (ri, -1.0f64)] {
                        let dx = af - a0;
                        let dz = zf - axis_z(a0);
                        let xloc = dx * cos_a + dz * sin_a;
                        let v = -dx * sin_a + dz * cos_a;
                        let rot = parts.get(idx).map(|p| gf(p, "rotation", 0.0)).unwrap_or(0.0);
                        let y = if rot == 180.0 { -v } else { v };
                        if y.abs() > sd / 2.0 - 15.0 {
                            let pkey = parts.get(idx).and_then(|p| p.get("key")).cloned().unwrap_or(Value::Null);
                            problems.push(json!({ "code": "hole-edge", "fills": { "part": pkey, "tread": j } }));
                        }
                        let hole = json!({ "face": "web", "x": r1(xloc), "y": r1(y), "d": bolt + 2.0, "tread": j });
                        if let Some(pl) = parts.get_mut(idx).and_then(|p| p.get_mut("holes")).and_then(Value::as_array_mut) {
                            pl.push(hole);
                        }
                    }
                }
            }
        }
        flights_out.push(json!({
            "n": fi + 1, "risers": nk, "treads": fl.get("treads"), "start": { "along": s, "up": z },
            "end": { "along": s + (nk - 1.0) * g, "up": z + nk * r }, "stringer": main_key, "group": asm
        }));
        s += (nk - 1.0) * g;
        z += nk * r;
        if fi < flight_count - 1 {
            let lk = format!("l{}", fi + 1);
            let lasm = format!("landing{}", fi + 1);
            let d_land = landings_depth;
            let top = z;
            let beam_z = top - t_eff - sd / 2.0;
            let w2 = width / 2.0 + sw / 2.0;
            let lm = format!("{lk}beamL");
            for (bk, sign, role) in [("beamL", 1.0f64, "Landing beam, left"), ("beamR", -1.0, "Landing beam, right")] {
                add(
                    &mut parts,
                    json!({
                        "key": format!("{lk}{bk}"), "type": "stringer", "group": lasm, "role": role,
                        "profileName": stringer_name, "material": material,
                        "start": p3(pp(s, sign * w2, beam_z)), "end": p3(pp(s + d_land, sign * w2, beam_z)),
                        "rotation": c_rot(sign), "attachTo": if bk == "beamL" { Value::Null } else { json!(lm) }
                    }),
                );
            }
            let cs = profile_of(&cross_section);
            let ch = cs
                .as_ref()
                .map(|p| {
                    let d = gf(p, "depth", 0.0);
                    if d != 0.0 { d } else { 76.0 }
                })
                .unwrap_or(76.0);
            for (ck, along, role) in
                [("crossA", s + ch / 2.0, "Landing cross angle, near"), ("crossB", s + d_land - ch / 2.0, "Landing cross angle, far")]
            {
                add(
                    &mut parts,
                    json!({
                        "key": format!("{lk}{ck}"), "type": "stringer", "group": lasm, "role": role,
                        "profileName": cross_section, "material": material,
                        "start": p3(pp(along, width / 2.0, top - t_eff - ch / 2.0)),
                        "end": p3(pp(along, -width / 2.0, top - t_eff - ch / 2.0)), "attachTo": lm
                    }),
                );
            }
            let cover_role = if tread_type == "grating" { "Grating landing panel" } else { "Landing plate" };
            add(
                &mut parts,
                json!({
                    "key": format!("{lk}cover"), "type": "plate", "group": lasm, "role": cover_role,
                    "profileName": format!("PL{}x{}", num_text(t_eff), num_text(r1(d_land))),
                    "material": material,
                    "start": p3(pp(s + d_land / 2.0, width / 2.0, top - t_eff / 2.0)),
                    "end": p3(pp(s + d_land / 2.0, -width / 2.0, top - t_eff / 2.0)), "attachTo": lm
                }),
            );
            if landing_posts {
                let ps = profile_of(&landing_posts_section);
                let pw = ps
                    .as_ref()
                    .map(|p| {
                        let w = gf(p, "width", 0.0);
                        if w != 0.0 { w } else { 100.0 }
                    })
                    .unwrap_or(100.0);
                for (pk, sign) in [("postL", 1.0f64), ("postR", -1.0)] {
                    let px = s + d_land - pw / 2.0 - 5.0;
                    let top2 = beam_z - sd / 2.0;
                    let bt = if post_base { base_t } else { 0.0 };
                    if top2 > bt + 100.0 {
                        let pkey = format!("{lk}{pk}");
                        add(
                            &mut parts,
                            json!({
                                "key": pkey, "type": "column", "group": lasm, "role": "Landing post",
                                "profileName": landing_posts_section, "material": material,
                                "start": p3(pp(px, sign * w2, bt)), "end": p3(pp(px, sign * w2, top2)), "attachTo": lm
                            }),
                        );
                        if post_base {
                            let b_big = ((pw + 100.0) / 10.0).ceil() * 10.0;
                            let e = 30.0;
                            let hd = anchor + 2.0;
                            let bkey = format!("{pkey}base");
                            let holes: Vec<Value> = [[e, e], [e, b_big - e], [b_big - e, e], [b_big - e, b_big - e]]
                                .iter()
                                .map(|&[x, y]| json!({ "face": "plate", "x": x, "y": y - b_big / 2.0, "d": hd }))
                                .collect();
                            add(
                                &mut parts,
                                json!({
                                    "key": bkey, "type": "plate", "group": lasm, "role": "Post base plate",
                                    "profileName": format!("PL{}x{}", num_text(bt), num_text(b_big)),
                                    "material": material,
                                    "start": p3(pp(px, sign * w2 + b_big / 2.0, bt / 2.0)),
                                    "end": p3(pp(px, sign * w2 - b_big / 2.0, bt / 2.0)),
                                    "attachTo": pkey, "holes": holes
                                }),
                            );
                            welds.push(json!({
                                "between": [pkey, bkey], "size": 6.0f64.min(bt), "length": 4.0 * pw,
                                "where": "post to base plate", "bolted": false
                            }));
                        }
                    }
                }
            }
            landings.push(json!({
                "n": fi + 1, "along": [s, s + d_land], "up": top, "depth": d_land, "width": width, "group": lasm
            }));
            s += d_land;
        }
    }
    let top_along = s;
    // rails
    let mut rails: Vec<Value> = Vec::new();
    let rails_mode = gs(&rec, "rails");
    let sides: Vec<(&str, f64)> = match rails_mode.as_str() {
        "both" => vec![("L", 1.0), ("R", -1.0)],
        "left" => vec![("L", 1.0)],
        "right" => vec![("R", -1.0)],
        _ => Vec::new(),
    };
    let rail_section = gs(&rec, "railSection");
    let rp = profile_of(&rail_section);
    let rod = rp
        .as_ref()
        .map(|p| {
            let w = gf(p, "width", 0.0);
            if w != 0.0 { w } else { 48.3 }
        })
        .unwrap_or(48.3);
    let rail_top = gf(&rec, "railTop", 914.0);
    let post_spacing = gf(&rec, "postSpacing", 1200.0);
    let infill = gs(&rec, "infill");
    let baluster_gap = gf(&rec, "balusterGap", 100.0);
    let baluster_bar = gs(&rec, "balusterBar");
    let post_section2 = gs(&rec, "postSection2");
    if !sides.is_empty() {
        if rp.is_none() {
            problems.push(json!({ "code": "rail-section", "fills": { "name": rail_section } }));
        }
        let bp = profile_of(&baluster_bar);
        let bw = bp
            .as_ref()
            .map(|p| {
                let w = gf(p, "width", 0.0);
                if w != 0.0 { w } else { 16.0 }
            })
            .unwrap_or(16.0);
        let ppost = profile_of(&post_section2);
        let _ppw = ppost
            .as_ref()
            .map(|p| {
                let w = gf(p, "width", 0.0);
                if w != 0.0 { w } else { 25.0 }
            })
            .unwrap_or(25.0);
        let hr = ru.get("topRailAsHandrail").filter(|v| truthy(Some(v))).or_else(|| ru.get("handrail").filter(|v| truthy(Some(v))));
        if let Some(h) = hr {
            let hmin = h.get("min").and_then(Value::as_f64).unwrap_or(0.0);
            let hmax = h.get("max").and_then(Value::as_f64).unwrap_or(0.0);
            if rail_top < hmin - 1e-6 || rail_top > hmax + 1e-6 {
                problems.push(json!({ "code": "rail-height", "fills": { "v": rail_top, "min": r1(hmin), "max": r1(hmax) } }));
            }
        } else {
            problems.push(json!({ "code": "rail-unruled", "fills": { "v": rail_top } }));
        }
        let across = width / 2.0 + sw;
        for fl in &flights_out {
            let fl_n = fl.get("n").and_then(Value::as_i64).unwrap_or(0);
            let a0 = fl.pointer("/start/along").and_then(Value::as_f64).unwrap_or(0.0);
            let z0f = fl.pointer("/start/up").and_then(Value::as_f64).unwrap_or(0.0);
            let a_end = fl.pointer("/end/along").and_then(Value::as_f64).unwrap_or(0.0);
            for (side, sign) in &sides {
                let rk = format!("r{fl_n}{side}");
                let asm = format!("rail{fl_n}{side}");
                let line_z = |a: f64| z0f + k * (a - a0 + g) + rail_top - rod / 2.0;
                let edge_z = |a: f64| z0f + k * (a - a0 + g) + 50.0 / cos_a;
                let n_post = (2.0f64).max((((a_end - a0) / cos_a) / post_spacing).ceil() + 1.0) as i64;
                let rail = add(
                    &mut parts,
                    json!({
                        "key": format!("{rk}rail"), "type": "stringer", "group": asm, "role": "Top rail",
                        "profileName": rail_section, "material": material,
                        "start": p3(pp(a0, *sign * across, line_z(a0))), "end": p3(pp(a_end, *sign * across, line_z(a_end)))
                    }),
                );
                for i in 0..n_post {
                    let a = a0 + (a_end - a0) * (i as f64 / (n_post - 1) as f64);
                    let top = line_z(a) - rod / 2.0;
                    let bottom = edge_z(a);
                    add(
                        &mut parts,
                        json!({
                            "key": format!("{rk}post{}", i + 1), "type": "column", "group": asm, "role": "Rail post",
                            "profileName": post_section2, "material": material,
                            "start": p3(pp(a, *sign * across, bottom)), "end": p3(pp(a, *sign * across, top)), "attachTo": rail
                        }),
                    );
                }
                let mut n_bal = 0i64;
                if infill == "balusters" {
                    let total = a_end - a0;
                    let per_along = baluster_gap + bw;
                    let nb = (total / per_along).ceil().max(0.0) as i64 - 1;
                    let nb = nb.max(0);
                    for i in 1..=nb {
                        let a = a0 + (total * i as f64) / (nb + 1) as f64;
                        let bottom = edge_z(a);
                        let top = line_z(a) - rod / 2.0;
                        add(
                            &mut parts,
                            json!({
                                "key": format!("{rk}bal{i}"), "type": "stringer", "group": asm, "role": "Baluster",
                                "profileName": baluster_bar, "material": material,
                                "start": p3(pp(a, *sign * across, bottom)), "end": p3(pp(a, *sign * across, top)),
                                "rotation": 0, "attachTo": rail
                            }),
                        );
                        n_bal += 1;
                    }
                    if let Some(op) = ru.get("opening").filter(|v| truthy(Some(v))).and_then(Value::as_f64) {
                        let gap_v = total / (nb + 1) as f64 - bw;
                        if gap_v > op + 1e-6 {
                            problems.push(json!({ "code": "opening", "fills": { "v": r1(gap_v), "max": r1(op) } }));
                        }
                    }
                }
                rails.push(json!({ "key": rk, "side": side, "flight": fl_n, "posts": n_post, "balusters": n_bal, "group": asm }));
            }
        }
        for ld in &landings {
            let ld_n = ld.get("n").and_then(Value::as_i64).unwrap_or(0);
            let along = ld.get("along").and_then(Value::as_array).cloned().unwrap_or_default();
            let a0 = along.first().and_then(Value::as_f64).unwrap_or(0.0);
            let a1 = along.get(1).and_then(Value::as_f64).unwrap_or(0.0);
            let up = gf(ld, "up", 0.0);
            let zt = up + rail_top - rod / 2.0;
            for (side, sign) in &sides {
                let rk = format!("rl{ld_n}{side}");
                let asm = format!("rail-landing{ld_n}{side}");
                let rail = add(
                    &mut parts,
                    json!({
                        "key": format!("{rk}rail"), "type": "stringer", "group": asm, "role": "Landing rail",
                        "profileName": rail_section, "material": material,
                        "start": p3(pp(a0, *sign * across, zt)), "end": p3(pp(a1, *sign * across, zt))
                    }),
                );
                let n_post = (2.0f64).max(((a1 - a0) / post_spacing).ceil() + 1.0) as i64;
                for i in 0..n_post {
                    let a = a0 + (a1 - a0) * (i as f64 / (n_post - 1) as f64);
                    add(
                        &mut parts,
                        json!({
                            "key": format!("{rk}post{}", i + 1), "type": "column", "group": asm, "role": "Rail post",
                            "profileName": post_section2, "material": material,
                            "start": p3(pp(a, *sign * across, up)), "end": p3(pp(a, *sign * across, zt - rod / 2.0)), "attachTo": rail
                        }),
                    );
                }
                if infill == "balusters" {
                    let nb = ((a1 - a0) / (baluster_gap + bw)).ceil().max(0.0) as i64 - 1;
                    let nb = nb.max(0);
                    for i in 1..=nb {
                        let a = a0 + ((a1 - a0) * i as f64) / (nb + 1) as f64;
                        add(
                            &mut parts,
                            json!({
                                "key": format!("{rk}bal{i}"), "type": "stringer", "group": asm, "role": "Baluster",
                                "profileName": baluster_bar, "material": material,
                                "start": p3(pp(a, *sign * across, up)), "end": p3(pp(a, *sign * across, zt - rod / 2.0)), "attachTo": rail
                            }),
                        );
                    }
                }
            }
        }
    }
    let n_risers = gf(&so, "n", 0.0);
    let stats = json!({
        "risers": n_risers, "treadCount": n_risers - flight_count as f64, "flights": flight_count,
        "landings": landings.len(), "riser": r, "going": g, "run": so.get("run"), "pitch": so.get("pitch"),
        "height": gf(&rec, "rise", 0.0), "width": width, "topAlong": top_along
    });
    for p in &mut parts {
        let l = if let Some(l) = p.get("_L").and_then(Value::as_f64) { l } else { hypot3(arr3(p.get("start")), arr3(p.get("end"))) };
        if let Some(o) = p.as_object_mut() {
            o.insert("length".into(), json!(l));
            o.remove("_L");
        }
    }
    let mut out = so.as_object().cloned().unwrap_or_default();
    out.insert("parts".into(), json!(parts));
    out.insert("welds".into(), json!(welds));
    out.insert("flights".into(), json!(flights_out));
    out.insert("landings".into(), json!(landings));
    out.insert("rails".into(), json!(rails));
    out.insert("steps".into(), json!(steps));
    out.insert("stats".into(), stats);
    out.insert("problems".into(), json!(problems));
    out.insert("rec".into(), rec);
    let _ = (DENSITY, INCH, sin_a);
    Value::Object(out)
}
fn length_of(p: &Value) -> f64 {
    match p.get("length").and_then(Value::as_f64) {
        Some(l) => l,
        None => hypot3(arr3(p.get("start")), arr3(p.get("end"))),
    }
}

fn mass_of(profile_of: &dyn Fn(&str) -> Option<Value>, name: &str, length: f64) -> f64 {
    match profile_of(name) {
        Some(p) => {
            let m = p.get("mass").and_then(Value::as_f64).unwrap_or(f64::NAN);
            if m.is_finite() { m * length / 1000.0 } else { 0.0 }
        }
        None => 0.0,
    }
}
fn strip_group(group: &str) -> String {
    // group.replace(/\d+[LR]?$/, '')
    let b = group.as_bytes();
    let mut end = b.len();
    if end > 0 && (b[end - 1] == b'L' || b[end - 1] == b'R') {
        end -= 1;
    }
    let d_end = end;
    while end > 0 && b[end - 1].is_ascii_digit() {
        end -= 1;
    }
    if end < d_end { group[..end].to_string() } else { group.to_string() }
}
/// `cutList(layout, { profileOf })`: one row per section/length/assembly/role with quantities and kg.
pub fn cut_list(layout: &Value, profile_of: &dyn Fn(&str) -> Option<Value>) -> Value {
    let mut rows: Vec<Value> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let parts = layout.get("parts").and_then(Value::as_array).cloned().unwrap_or_default();
    for p in &parts {
        let length = r1(length_of(p));
        let profile_name = gs(p, "profileName");
        let group = strip_group(&gs(p, "group"));
        let role = gs(p, "role");
        let key = format!("{profile_name}|{}|{group}|{role}", num_text(length));
        let idx = match keys.iter().position(|k| *k == key) {
            Some(i) => i,
            None => {
                keys.push(key);
                rows.push(json!({
                    "item": 0, "group": group, "role": role, "section": profile_name, "length": length,
                    "qty": 0, "unitKg": 0.0, "totalKg": 0.0, "note": ""
                }));
                rows.len() - 1
            }
        };
        let qty = rows[idx].get("qty").and_then(Value::as_u64).unwrap_or(0) + 1;
        let unit_kg = js_round(mass_of(profile_of, &profile_name, length) * 100.0) / 100.0;
        if let Some(o) = rows[idx].as_object_mut() {
            o.insert("qty".into(), json!(qty));
            o.insert("unitKg".into(), json!(unit_kg));
            if role.starts_with("Grating") {
                o.insert(
                    "note".into(),
                    json!("equivalent solid plate of the bars (bearing bar depth x thickness / pitch); cross bars and banding not counted"),
                );
            }
        }
    }
    rows.sort_by(|a, b| {
        let ga = gs(a, "group");
        let gb = gs(b, "group");
        let ra = gs(a, "role");
        let rb = gs(b, "role");
        let la = gf(a, "length", 0.0);
        let lb = gf(b, "length", 0.0);
        ga.cmp(&gb).then_with(|| ra.cmp(&rb)).then_with(|| lb.partial_cmp(&la).unwrap_or(std::cmp::Ordering::Equal))
    });
    let mut total = 0.0f64;
    let mut count = 0u64;
    for (i, row) in rows.iter_mut().enumerate() {
        let unit = gf(row, "unitKg", 0.0);
        let qty = row.get("qty").and_then(Value::as_u64).unwrap_or(0);
        let tot = js_round(unit * qty as f64 * 100.0) / 100.0;
        if let Some(o) = row.as_object_mut() {
            o.insert("item".into(), json!(i + 1));
            o.insert("totalKg".into(), json!(tot));
        }
        total += tot;
        count += qty;
    }
    json!({ "rows": rows, "totalKg": js_round(total * 10.0) / 10.0, "count": count })
}
fn csv_cell(v: &Value) -> String {
    let s = match v {
        Value::Null => String::new(),
        Value::String(x) => x.clone(),
        other => js_str(other),
    };
    let b = s.as_bytes();
    let safe = if !b.is_empty() && matches!(b[0], b'=' | b'+' | b'-' | b'@' | b'\t' | b'\r') { format!("'{s}") } else { s };
    if safe.contains(',') || safe.contains('"') || safe.contains('\r') || safe.contains('\n') {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}
/// `cutListCsv(list)`: CSV text with head, rows and a total line.
pub fn cut_list_csv(list: &Value) -> String {
    let head = ["Item", "Assembly", "Part", "Section", "Length mm", "Qty", "Each kg", "Total kg", "Note"];
    let mut lines: Vec<String> = Vec::new();
    lines.push(head.iter().map(|h| csv_cell(&json!(h))).collect::<Vec<_>>().join(","));
    for r in list.get("rows").and_then(Value::as_array).into_iter().flatten() {
        let cells = [
            r.get("item").cloned().unwrap_or(Value::Null),
            r.get("group").cloned().unwrap_or(Value::Null),
            r.get("role").cloned().unwrap_or(Value::Null),
            r.get("section").cloned().unwrap_or(Value::Null),
            r.get("length").cloned().unwrap_or(Value::Null),
            r.get("qty").cloned().unwrap_or(Value::Null),
            r.get("unitKg").cloned().unwrap_or(Value::Null),
            r.get("totalKg").cloned().unwrap_or(Value::Null),
            r.get("note").cloned().unwrap_or(Value::Null),
        ];
        lines.push(cells.iter().map(csv_cell).collect::<Vec<_>>().join(","));
    }
    let total_row = ["", "", "", "", "", "", "Total", &json!(list.get("totalKg").cloned().unwrap_or(json!(0))).to_string(), ""];
    lines.push(total_row.iter().map(|x| csv_cell(&json!(x))).collect::<Vec<_>>().join(","));
    format!("{}\n", lines.join("\n"))
}

/// `treadDetail(layout)`: what the tread shop sheet draws.
pub fn tread_detail(layout: &Value) -> Value {
    let rec = layout.get("rec").cloned().unwrap_or_else(|| json!({}));
    let tr = rec.get("tread").cloned().unwrap_or_else(|| json!({}));
    let fix = gs(&rec, "fix");
    let tt = gs(&rec, "treadType");
    let bolted = fix == "bolt" || (fix == "auto" && tt != "chequer");
    let going = gf(layout, "going", 0.0);
    let nosing = gf(&tr, "nosing", 0.0);
    let depth = going + nosing;
    let t = if tt == "grating" {
        js_round((gf(&tr, "barDepth", 0.0) * gf(&tr, "barT", 0.0) / gf(&tr, "barPitch", 0.0)) * 100.0) / 100.0
    } else {
        gf(&tr, "t", 0.0)
    };
    let count = layout.pointer("/stats/treadCount").cloned().unwrap_or(json!(0));
    let hole_at: Vec<f64> = [0.3f64, 0.7].iter().map(|f| r1(f * depth)).collect();
    let fold_v = if tt == "folded" { gf(&tr, "fold", 0.0) } else { 0.0 };
    let bar_v = if tt == "grating" {
        json!({ "depth": gf(&tr, "barDepth", 0.0), "t": gf(&tr, "barT", 0.0), "pitch": gf(&tr, "barPitch", 0.0) })
    } else {
        Value::Null
    };
    json!({
        "type": tt, "width": gf(&rec, "width", 0.0), "depth": r1(depth), "t": t, "nosing": nosing,
        "fold": fold_v, "bolted": bolted, "holeD": gf(&tr, "bolt", 0.0) + 2.0,
        "holeAt": hole_at, "bar": bar_v, "count": count
    })
}

/// `bimElement(layout)`: one stair element for a host's BIM writer.
pub fn bim_element(layout: &Value) -> Value {
    let rec = layout.get("rec").cloned().unwrap_or_else(|| json!({}));
    let dir = gf(&rec, "dir", 0.0);
    let c = (dir * R).cos();
    let sn = (dir * R).sin();
    let x0 = gf(&rec, "x", 0.0);
    let y0 = gf(&rec, "y", 0.0);
    let z0 = gf(&rec, "z", 0.0);
    let pp = move |along: f64, across: f64, up: f64| -> [f64; 3] { [x0 + c * along - sn * across, y0 + sn * along + c * across, z0 + up] };
    let riser = gf(layout, "riser", 0.0);
    let going = gf(layout, "going", 0.0);
    let width = gf(&rec, "width", 0.0);
    let flights: Vec<Value> = layout
        .get("flights")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|f| {
            json!({
                "n": f.get("n"), "risers": f.get("risers"), "treads": f.get("treads"),
                "from": p3(pp(f.pointer("/start/along").and_then(Value::as_f64).unwrap_or(0.0), 0.0, f.pointer("/start/up").and_then(Value::as_f64).unwrap_or(0.0))),
                "to": p3(pp(f.pointer("/end/along").and_then(Value::as_f64).unwrap_or(0.0), 0.0, f.pointer("/end/up").and_then(Value::as_f64).unwrap_or(0.0))),
                "width": width, "riser": riser, "going": going
            })
        })
        .collect();
    let landings: Vec<Value> = layout
        .get("landings")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|l| {
            let a = l.get("along").and_then(Value::as_array).cloned().unwrap_or_default();
            let a0 = a.first().and_then(Value::as_f64).unwrap_or(0.0);
            let a1 = a.get(1).and_then(Value::as_f64).unwrap_or(0.0);
            let up = gf(l, "up", 0.0);
            json!({
                "n": l.get("n"), "from": p3(pp(a0, 0.0, up)), "to": p3(pp(a1, 0.0, up)),
                "width": l.get("width"), "depth": l.get("depth")
            })
        })
        .collect();
    let railings: Vec<Value> = layout
        .get("rails")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|r| {
            json!({
                "key": r.get("key"), "side": r.get("side"), "flight": r.get("flight"),
                "height": gf(&rec, "railTop", 0.0), "posts": r.get("posts"), "balusters": r.get("balusters")
            })
        })
        .collect();
    json!({
        "kind": "stair", "material": rec.get("material"), "predefined": "STRAIGHT_RUN_STAIR",
        "origin": [x0, y0, z0], "dir": dir, "height": gf(&rec, "rise", 0.0), "width": width,
        "riser": riser, "going": going, "rule": layout.get("rule"),
        "flights": flights, "landings": landings, "railings": railings, "mass": Value::Null
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sec() -> impl Fn(&str) -> Option<Value> {
        move |n: &str| {
            let sec = match n {
                "C10x15.3" => Some(json!({ "kind": "C", "mass": 22.768908282, "width": 66.04, "depth": 254 })),
                "L3x3x1/4" => Some(json!({ "kind": "L", "mass": 7.292003306, "width": 76.2, "depth": 76.2 })),
                "HSS4x4x1/4" => Some(json!({ "kind": "RHS", "mass": 18.1704817074, "width": 101.6, "depth": 101.6 })),
                "Pipe1-1/2STD" => Some(json!({ "kind": "CHS", "mass": 4.0478059168, "width": 48.26, "depth": 48.26 })),
                "PL25x25" => Some(json!({ "kind": "PL", "t": 25, "b": 25, "mass": 0.025 * 0.025 * 7850.0, "width": 25, "depth": 25 })),
                "PL16x16" => Some(json!({ "kind": "PL", "t": 16, "b": 16, "mass": 0.016 * 0.016 * 7850.0, "width": 16, "depth": 16 })),
                _ => None,
            };
            if sec.is_some() {
                return sec;
            }
            // /^PL([\d.]+)x([\d.]+)$/
            if let Some(rest) = n.strip_prefix("PL") {
                if let Some((a, b)) = rest.split_once('x') {
                    if !a.is_empty()
                        && !b.is_empty()
                        && a.chars().all(|c| c.is_ascii_digit() || c == '.')
                        && b.chars().all(|c| c.is_ascii_digit() || c == '.')
                    {
                        let t: f64 = a.parse().ok()?;
                        let bb: f64 = b.parse().ok()?;
                        return Some(
                            json!({ "kind": "PL", "t": t, "b": bb, "mass": (t / 1000.0) * (bb / 1000.0) * 7850.0, "width": bb, "depth": t }),
                        );
                    }
                }
            }
            None
        }
    }
    fn rel(a: f64, b: f64, t: f64) {
        assert!((a - b).abs() <= t, "{a} vs {b}");
    }
    fn with_defaults(rule: &str, over: Value) -> Value {
        let mut b = defaults(Some(rule));
        if let Some(o) = over.as_object() {
            for (k, v) in o {
                if k == "tread" {
                    if let (Some(t), Some(ov)) = (b.get_mut("tread").and_then(Value::as_object_mut), v.as_object()) {
                        for (kk, vv) in ov {
                            t.insert(kk.clone(), vv.clone());
                        }
                    }
                } else if let Some(bo) = b.as_object_mut() {
                    bo.insert(k.clone(), v.clone());
                }
            }
        }
        b
    }

    #[test]
    fn steel_stair_oracle() {
        // oracle: app/steelstair/steelstair.js + tests/lib/steelstair/test/steelstair.test.mjs
        let rules_v = rules();
        let obj = rules_v.as_object().cloned().unwrap_or_default();
        for r in obj.values() {
            let cites = r.get("cite").and_then(Value::as_array).cloned().unwrap_or_default();
            assert!(!cites.is_empty());
            for c in &cites {
                assert!(c.get("ref").is_some() && c.get("says").is_some());
                assert!(["primary", "secondary", "unverified"].contains(&c.get("checked").and_then(Value::as_str).unwrap_or("")));
            }
        }
        for c in rules_v["us-osha-1910"]["cite"].as_array().into_iter().flatten() {
            assert_eq!(c["checked"], json!("primary"));
        }
        assert!(rules_v["us-ibc-2021"]["cite"].as_array().into_iter().flatten().any(|c| c["checked"] == json!("unverified")));
        rel(rules_v["us-ibc-2021"]["riser"]["max"].as_f64().unwrap_or(0.0), 177.8, 1e-9);
        rel(rules_v["us-ibc-2021"]["going"]["min"].as_f64().unwrap_or(0.0), 279.4, 1e-9);
        rel(rules_v["us-osha-1910"]["going"]["min"].as_f64().unwrap_or(0.0), 241.3, 1e-9);
        rel(rules_v["us-osha-1910"]["landing"]["min"].as_f64().unwrap_or(0.0), 762.0, 1e-9);
        assert_eq!(rule("nope")["id"], json!("us-ibc-2021"));
        assert_eq!(defaults(None)["railTop"], json!(914.0));
        assert_eq!(defaults(Some("us-osha-1910"))["railTop"], json!(940.0));
        assert_eq!(defaults(Some("uk-adk-2013-general"))["railTop"], json!(900.0));
        // solve cases
        let s = solve(&json!({ "rule": "us-ibc-2021", "rise": 3000 }));
        assert_eq!(s["n"], json!(18.0));
        rel(s["riser"].as_f64().unwrap_or(0.0), 166.6667, 1e-3);
        rel(s["going"].as_f64().unwrap_or(0.0), 291.6667, 1e-3);
        rel(s["run"].as_f64().unwrap_or(0.0), 17.0 * 291.6667, 1e-2);
        rel(s["pitch"].as_f64().unwrap_or(0.0), (166.6667f64 / 291.6667).atan() * 180.0 / std::f64::consts::PI, 1e-4);
        assert_eq!(s["flights"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(s["flights"][0]["treads"], json!(17.0));
        assert_eq!(s["problems"].as_array().map_or(0, Vec::len), 0);
        let s = solve(&json!({ "rule": "us-osha-1910", "rise": 3000 }));
        assert_eq!(s["n"], json!(16.0));
        rel(s["riser"].as_f64().unwrap_or(0.0), 187.5, 1e-9);
        rel(s["going"].as_f64().unwrap_or(0.0), 250.0, 1e-9);
        rel(s["pitch"].as_f64().unwrap_or(0.0), 36.8699, 1e-3);
        let s = solve(&json!({ "rule": "uk-adk-2013-general", "rise": 3000 }));
        assert_eq!(s["n"], json!(18.0));
        rel(s["going"].as_f64().unwrap_or(0.0), 291.6667, 1e-3);
        assert_eq!(s["problems"].as_array().map_or(0, Vec::len), 0);
        let u = solve(&json!({ "rule": "uk-adk-2013-utility", "rise": 3000 }));
        assert!([16.0, 17.0, 18.0].contains(&u["n"].as_f64().unwrap_or(0.0)));
        let s = solve(&json!({ "rule": "us-ibc-2021", "rise": 4000, "width": 1100 }));
        assert_eq!(s["flights"].as_array().map_or(0, Vec::len), 2);
        assert_eq!(s["flights"][0]["risers"], json!(12.0));
        assert_eq!(s["flights"][1]["risers"], json!(12.0));
        rel(s["landingDepth"].as_f64().unwrap_or(0.0), 1100.0, 1e-9);
        rel(s["run"].as_f64().unwrap_or(0.0), (s["n"].as_f64().unwrap_or(0.0) - 2.0) * s["going"].as_f64().unwrap_or(0.0) + 1100.0, 1e-6);
        let o = solve(&json!({ "rule": "us-osha-1910", "rise": 2000, "width": 600 }));
        rel(o["landingDepth"].as_f64().unwrap_or(0.0), 762.0, 1e-9);
        assert_eq!(o["flights"].as_array().map_or(0, Vec::len), 1);
        let forced = solve(&json!({ "rule": "us-osha-1910", "rise": 3000, "landings": 1 }));
        assert_eq!(forced["flights"].as_array().map_or(0, Vec::len), 2);
        let sp = solve(&json!({ "rule": "uk-adk-2013-general", "rise": 3000, "run": 4800 }));
        rel(sp["run"].as_f64().unwrap_or(0.0), 4800.0, 1e-6);
        assert_eq!(sp["problems"].as_array().map_or(0, Vec::len), 0);
        rel(sp["going"].as_f64().unwrap_or(0.0), 4800.0 / (sp["n"].as_f64().unwrap_or(0.0) - 1.0), 1e-9);
        let tight = solve(&json!({ "rule": "us-ibc-2021", "rise": 3000, "run": 2000 }));
        assert!(
            tight["problems"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|p| ["going", "pitch", "comfort"].contains(&p["code"].as_str().unwrap_or("")))
        );
        let wbad = solve(&json!({ "rule": "us-osha-1910", "width": 500 }));
        assert!(wbad["problems"].as_array().into_iter().flatten().any(|p| p["code"] == json!("width")));
        // clean
        assert_eq!(clean(&json!(null)), None);
        assert_eq!(clean(&json!({ "rise": -5 })), None);
        assert_eq!(clean(&json!({ "width": "x" })), None);
        assert_eq!(clean(&json!({ "rule": "zz" })).unwrap_or(Value::Null)["rule"], json!("us-ibc-2021"));
        assert_eq!(clean(&json!({ "treadType": "evil" })).unwrap_or(Value::Null)["treadType"], json!("folded"));
        assert_eq!(clean(&json!({ "stringer": "C10x15.3\u{0}x" })).unwrap_or(Value::Null)["stringer"], json!("C10x15.3x"));

        let pf = sec();
        // build folded
        let b = build(
            &with_defaults("us-ibc-2021", json!({ "rise": 3000, "run": 0, "width": 1000, "x": 100, "y": 200, "z": 50, "dir": 90 })),
            &pf,
        );
        let parts = b["parts"].as_array().cloned().unwrap_or_default();
        let stringers: Vec<&Value> = parts
            .iter()
            .filter(|p| p.get("key").and_then(Value::as_str).is_some_and(|k| k == "f1stringerL" || k == "f1stringerR"))
            .collect();
        assert_eq!(stringers.len(), 2);
        let len = hypot3(arr3(stringers[0].get("start")), arr3(stringers[0].get("end")));
        rel(len, 18.0 * 166.6667f64.hypot(291.6667), 0.05);
        rel(stringers[0]["start"][0].as_f64().unwrap_or(0.0), 100.0 - 533.02, 0.01);
        rel(stringers[1]["start"][0].as_f64().unwrap_or(0.0), 100.0 + 533.02, 0.01);
        assert!(stringers[0]["end"][1].as_f64().unwrap_or(0.0) > stringers[0]["start"][1].as_f64().unwrap_or(0.0));
        rel(stringers[0]["end"][2].as_f64().unwrap_or(0.0) - stringers[0]["start"][2].as_f64().unwrap_or(0.0), 3000.0, 0.01);
        let treads: Vec<&Value> = parts
            .iter()
            .filter(|p| p.get("key").and_then(Value::as_str).is_some_and(|k| k.starts_with("f1tread") && !k.ends_with('n')))
            .collect();
        let returns: Vec<&Value> = parts
            .iter()
            .filter(|p| p.get("key").and_then(Value::as_str).is_some_and(|k| k.starts_with("f1tread") && k.ends_with('n')))
            .collect();
        assert_eq!(treads.len(), 17);
        assert_eq!(returns.len(), 17);
        rel(treads[0]["end"][2].as_f64().unwrap_or(0.0) - 50.0 + 4.0 / 2.0, 166.6667, 1e-3);
        rel(treads[16]["start"][2].as_f64().unwrap_or(0.0) - 50.0 + 2.0, 17.0 * 166.6667, 1e-2);
        for s in &stringers {
            assert_eq!(s["holes"].as_array().map_or(0, Vec::len), 34);
            let l = hypot3(arr3(s.get("start")), arr3(s.get("end")));
            for h in s["holes"].as_array().into_iter().flatten() {
                let hx = h["x"].as_f64().unwrap_or(0.0);
                let hy = h["y"].as_f64().unwrap_or(0.0);
                assert!(hx > 0.0 && hx < l && hy.abs() < 127.0 - 15.0 + 1e-6 && h["d"].as_f64().unwrap_or(0.0) == 14.0);
            }
        }
        let xs: Vec<f64> = stringers[0]["holes"].as_array().into_iter().flatten().map(|h| h["x"].as_f64().unwrap_or(0.0)).collect();
        for i in (4..xs.len()).step_by(2) {
            assert!(((xs[i] - xs[i - 2]) - (xs[2] - xs[0])).abs() <= 0.11);
        }
        assert!(b["problems"].as_array().into_iter().flatten().all(|p| p["code"] != json!("stringer")));
        let rail = parts.iter().find(|p| p["key"] == json!("r1Lrail")).cloned().unwrap_or(Value::Null);
        assert!(parts.iter().any(|p| p["key"] == json!("r1Rrail")));
        rel(rail["end"][2].as_f64().unwrap_or(0.0) - rail["start"][2].as_f64().unwrap_or(0.0), 17.0 * 166.6667, 0.01);
        assert_eq!(b["rails"].as_array().map_or(0, Vec::len), 2);
        for r in b["rails"].as_array().into_iter().flatten() {
            assert!(r["balusters"].as_i64().unwrap_or(0) > 0 && r["posts"].as_i64().unwrap_or(0) >= 2);
        }
        let bal: Vec<&Value> =
            parts.iter().filter(|p| p.get("key").and_then(Value::as_str).is_some_and(|k| k.starts_with("r1Lbal"))).collect();
        assert!(bal.len() >= 10);
        assert!(b["problems"].as_array().into_iter().flatten().all(|p| p["code"] != json!("opening") && p["code"] != json!("rail-height")));
        // weights and cut list
        let cl = cut_list(&b, &pf);
        let mut want = 0.0f64;
        for p in &parts {
            let plen = p.get("length").and_then(Value::as_f64).unwrap_or_else(|| hypot3(arr3(p.get("start")), arr3(p.get("end"))));
            want +=
                pf(p.get("profileName").and_then(Value::as_str).unwrap_or("")).map(|x| x["mass"].as_f64().unwrap_or(0.0)).unwrap_or(0.0)
                    * plen
                    / 1000.0;
        }
        rel(cl["totalKg"].as_f64().unwrap_or(0.0), want, 0.6 + cl["rows"].as_array().map_or(0, Vec::len) as f64 * 0.01);
        assert_eq!(cl["count"].as_u64().unwrap_or(0) as usize, parts.len());
        let srow = cl["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r["section"] == json!("C10x15.3") && r["role"].as_str().unwrap_or("").starts_with("Stringer"))
            .cloned()
            .unwrap_or(Value::Null);
        assert!(srow != Value::Null);
        rel(srow["unitKg"].as_f64().unwrap_or(0.0), (6.0469 + 0.05 * (0.571429 + 1.75)) * 22.768908, 0.1);
        let csv = cut_list_csv(&cl);
        assert!(csv.starts_with("Item,Assembly,Part,Section,Length mm,Qty,Each kg,Total kg,Note"));
        assert_eq!(csv.split('\n').count(), cl["rows"].as_array().map_or(0, Vec::len) + 3);
        let td = tread_detail(&b);
        assert_eq!(td["type"], json!("folded"));
        assert_eq!(td["bolted"], json!(true));
        assert_eq!(td["holeD"], json!(14.0));
        assert_eq!(td["fold"], json!(40.0));
        assert_eq!(td["count"], json!(17.0));
        rel(td["depth"].as_f64().unwrap_or(0.0), 291.6667 + 25.0, 0.06);
        let el = bim_element(&b);
        assert_eq!(el["kind"], json!("stair"));
        assert_eq!(el["flights"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(el["flights"][0]["treads"], json!(17.0));
        assert_eq!(el["railings"].as_array().map_or(0, Vec::len), 2);

        // chequer
        let bq = build(&with_defaults("us-ibc-2021", json!({ "treadType": "chequer", "rise": 3000, "tread": { "t": 6 } })), &pf);
        let qparts = bq["parts"].as_array().cloned().unwrap_or_default();
        assert_eq!(
            qparts
                .iter()
                .filter(|p| p.get("key").and_then(Value::as_str).is_some_and(|k| k.starts_with("f1tread") && !k.ends_with('n')))
                .count(),
            17
        );
        assert!(
            !qparts.iter().any(|p| p["key"].as_str().unwrap_or("").ends_with('n') && p["key"].as_str().unwrap_or("").contains("tread"))
        );
        assert_eq!(
            qparts.iter().find(|p| p["key"] == json!("f1stringerL")).map(|p| p["holes"].as_array().map_or(0, Vec::len)).unwrap_or(1),
            0
        );
        assert!(
            bq["welds"].as_array().into_iter().flatten().all(|w| w["bolted"] == json!(false) && w["length"].as_f64().unwrap_or(0.0) > 0.0)
        );
        let clq = cut_list(&bq, &pf);
        assert!(clq["rows"].as_array().into_iter().flatten().any(|r| r["role"] == json!("Chequer tread") && r["qty"] == json!(17)));
        // grating
        let bg = build(&with_defaults("us-ibc-2021", json!({ "treadType": "grating", "rise": 3000 })), &pf);
        let tp = bg["parts"].as_array().into_iter().flatten().find(|p| p["key"] == json!("f1tread1")).cloned().unwrap_or(Value::Null);
        assert!(tp["profileName"].as_str().unwrap_or("").starts_with("PL4.17x"), "{}", tp["profileName"]);
        assert!(
            cut_list(&bg, &pf)["rows"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|r| r["note"].as_str().unwrap_or("").contains("equivalent solid plate"))
        );
        // two flights and a landing
        let bl2 = build(&with_defaults("us-ibc-2021", json!({ "rise": 4000, "width": 1100 })), &pf);
        assert_eq!(bl2["flights"].as_array().map_or(0, Vec::len), 2);
        assert_eq!(bl2["landings"].as_array().map_or(0, Vec::len), 1);
        let lparts = bl2["parts"].as_array().cloned().unwrap_or_default();
        assert!(lparts.iter().any(|p| p["key"] == json!("l1beamL")));
        assert!(lparts.iter().any(|p| p["key"] == json!("l1cover")));
        assert!(lparts.iter().any(|p| p["key"] == json!("l1crossA")));
        assert_eq!(lparts.iter().filter(|p| p["key"] == json!("l1postL") || p["key"] == json!("l1postR")).count(), 2);
        let cover = lparts.iter().find(|p| p["key"] == json!("l1cover")).cloned().unwrap_or(Value::Null);
        assert!(cover["profileName"].as_str().unwrap_or("").starts_with("PL4x1100"), "{}", cover["profileName"]);
        assert_eq!(bl2["stats"]["landings"], json!(1));
        let off = build(&with_defaults("us-ibc-2021", json!({ "rise": 4000, "width": 1100, "landingPosts": false })), &pf);
        assert!(!off["parts"].as_array().into_iter().flatten().any(|p| p["key"].as_str().unwrap_or("").starts_with("l1post")));
        assert!(bl2["rails"].as_array().into_iter().flatten().any(|r| r["key"].as_str().unwrap_or("").starts_with("r2")));
        // rail rule checks
        let br = build(&with_defaults("us-osha-1910", json!({ "rise": 3000, "railTop": 1000 })), &pf);
        assert!(br["problems"].as_array().into_iter().flatten().any(|p| p["code"] == json!("rail-height")));
        let uk = build(&with_defaults("uk-adk-2013-general", json!({ "rise": 3000 })), &pf);
        assert!(uk["problems"].as_array().into_iter().flatten().any(|p| p["code"] == json!("rail-unruled")));
        let norail = build(&with_defaults("us-ibc-2021", json!({ "rails": "none" })), &pf);
        assert_eq!(norail["rails"].as_array().map_or(0, Vec::len), 0);
        assert!(
            !norail["parts"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|p| p["key"].as_str().unwrap_or("").contains("rail") || p["key"].as_str().unwrap_or("").contains("bal"))
        );
        let miss = build(&with_defaults("us-ibc-2021", json!({ "stringer": "XYZ" })), &pf);
        assert!(miss["problems"].as_array().into_iter().flatten().any(|p| p["code"] == json!("stringer")));
        // end cuts and base plates
        let b4000 = build(&with_defaults("us-ibc-2021", json!({ "rise": 4000, "width": 1100 })), &pf);
        let p4000 = b4000["parts"].as_array().cloned().unwrap_or_default();
        let st = p4000.iter().find(|p| p["key"] == json!("f1stringerL")).cloned().unwrap_or(Value::Null);
        assert_eq!(st["planes"]["start"]["n"], json!([0.0, 0.0, -1.0]));
        assert_eq!(st["planes"]["end"]["n"], json!([1.0, 0.0, 0.0]));
        rel(st["planes"]["start"]["p"][2].as_f64().unwrap_or(1.0), 0.0, 1e-9);
        let f1r = b4000["flights"][0]["risers"].as_f64().unwrap_or(0.0);
        let going = b4000["going"].as_f64().unwrap_or(0.0);
        rel(st["planes"]["end"]["p"][0].as_f64().unwrap_or(0.0), (f1r - 1.0) * going, 1e-6);
        rel(st["planes"]["end"]["p"][2].as_f64().unwrap_or(0.0), f1r * b4000["riser"].as_f64().unwrap_or(0.0), 1e-6);
        let f2 = p4000.iter().find(|p| p["key"] == json!("f2stringerL")).cloned().unwrap_or(Value::Null);
        rel(f2["planes"]["start"]["p"][2].as_f64().unwrap_or(0.0), f1r * b4000["riser"].as_f64().unwrap_or(0.0), 1e-6);
        let sq = build(&with_defaults("us-ibc-2021", json!({ "rise": 4000, "width": 1100, "endCuts": "square" })), &pf);
        assert_eq!(
            sq["parts"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|p| p["key"] == json!("f1stringerL"))
                .map(|p| p["planes"].clone())
                .unwrap_or(Value::Null),
            Value::Null
        );
        let old = build(&with_defaults("us-ibc-2021", json!({ "rise": 4000, "width": 1100, "endCuts": "square", "postBase": false })), &pf);
        assert!(!old["parts"].as_array().into_iter().flatten().any(|p| p["key"].as_str().unwrap_or("").ends_with("base")));
        let bases: Vec<&Value> = p4000.iter().filter(|p| p["key"] == json!("l1postLbase") || p["key"] == json!("l1postRbase")).collect();
        assert_eq!(bases.len(), 2);
        for bse in &bases {
            assert_eq!(bse["holes"].as_array().map_or(0, Vec::len), 4);
            assert_eq!(bse["profileName"], json!("PL12x210"));
        }
        let post = p4000.iter().find(|p| p["key"] == json!("l1postL")).cloned().unwrap_or(Value::Null);
        rel(post["start"][2].as_f64().unwrap_or(0.0), 12.0, 1e-9);
        let mut hstrs: Vec<String> = bases[0]["holes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|q| {
                format!(
                    "{}:{}:{}",
                    num_text(q["x"].as_f64().unwrap_or(0.0)),
                    num_text(q["y"].as_f64().unwrap_or(0.0)),
                    num_text(q["d"].as_f64().unwrap_or(0.0))
                )
            })
            .collect();
        hstrs.sort();
        assert_eq!(hstrs.join(" "), "180:-75:18 180:75:18 30:-75:18 30:75:18");
        assert!(b4000["welds"].as_array().into_iter().flatten().any(|w| w["where"] == json!("post to base plate")));
    }
}
