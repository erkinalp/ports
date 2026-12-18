//! plantsteel/plantsteel.js — the plant steel generator (0.13 FX.745): pipe racks, platforms, guard rails and fixed
//! ladders. Host-free: no DOM, no imports. Millimetres, kilograms, z up.
//!
//! Starting values, not design. Nothing here checks a member, a rail or a rung for strength: the rule sets limit the
//! SHAPE of guards and ladders, and each rule number says where it came from (`checked`: primary / secondary /
//! unverified). The host passes its own `profileOf` (mass, width, depth by section name) and a `Lookup` for a guard or
//! ladder's host platform; a record is plain JSON in the model file and nothing derived is stored.
//!
//!   `RULES`, `rule(id)`, `DEFAULT_RULE`   rule sets by id (`us-osha-1910`, `iso-14122`)
//!   `KINDS`                               `rack`, `platform`, `guard`, `ladder`
//!   `defaults(kind, code)`                a record with the usual choices (`EN` sections and S355, or `AISC` and A992)
//!   `clean(rec)`                          a checked record or None (untrusted: a saved model)
//!   `build(rec, ctx)`                     members, parts, problems, stats, rec
//!   `cut_list(layout, profileOf)`, `cut_list_csv(list)`
//!   `platform_edges(rec)`, `count_members(rec)`

use crate::js::{cos, max, min, num_to_string, round, sin, to_number};
use serde_json::{Map, Value, json};
use std::f64::consts::PI;
use std::sync::OnceLock;

const R: f64 = PI / 180.0;
const INCH: f64 = 25.4;
const FOOT: f64 = 304.8;

fn r1(v: f64) -> f64 {
    round(v * 10.0) / 10.0
}
fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0
}
fn num(v: Option<&Value>, lo: f64, hi: f64, d: f64) -> Option<f64> {
    let x = match v {
        None | Some(Value::Null) => d,
        Some(v) => to_number(v),
    };
    (x.is_finite() && x >= lo && x <= hi).then_some(x)
}
fn text(v: Option<&Value>, dv: &str, n: usize) -> String {
    let s = match v {
        None | Some(Value::Null) => dv.to_string(),
        Some(v) => crate::js::to_js_string(v),
    };
    let cleaned: String = s.chars().filter(|c| !(*c <= '\u{1f}' || *c == '\u{7f}')).collect();
    let t = crate::js::slice16(cleaned.trim(), n);
    if t.is_empty() { dv.to_string() } else { t }
}
fn num_list(v: Option<&Value>, lo: f64, hi: f64, max_n: usize, d: &Value) -> Option<Vec<f64>> {
    let arr: Vec<Value> = match v {
        Some(Value::Array(a)) => a.clone(),
        _ => d.as_array().cloned().unwrap_or_default(),
    };
    if arr.is_empty() || arr.len() > max_n {
        return None;
    }
    let mut out = Vec::with_capacity(arr.len());
    for x in arr {
        let n = if x.is_null() { return None } else { to_number(&x) };
        if !n.is_finite() || n < lo || n > hi {
            return None;
        }
        out.push(n);
    }
    Some(out)
}
fn pt(v: Option<&Value>, d: &Value) -> Option<[f64; 3]> {
    let a: Vec<Value> = match v {
        Some(Value::Array(a)) if a.len() == 3 => a.clone(),
        _ => d.as_array().cloned().unwrap_or_default(),
    };
    if a.len() != 3 {
        return None;
    }
    let mut out = [0.0; 3];
    for (i, x) in a.iter().enumerate() {
        let n = if x.is_null() { f64::NAN } else { to_number(x) };
        if !n.is_finite() || n.abs() > 1e7 {
            return None;
        }
        if let Some(slot) = out.get_mut(i) {
            *slot = n;
        }
    }
    Some(out)
}
fn json_pt(p: [f64; 3]) -> Value {
    json!([p[0], p[1], p[2]])
}

/// A citation for a rule number.
#[derive(Clone, Copy, Debug)]
pub struct Cite {
    pub r#ref: &'static str,
    pub says: &'static str,
    pub checked: &'static str,
    pub note: &'static str,
}
/// Guardrail shape limits (mm).
#[derive(Clone, Copy, Debug)]
pub struct GuardRule {
    pub top: f64,
    pub top_tol: f64,
    pub top_min: Option<f64>,
    pub opening: f64,
    pub toe_min: f64,
    pub toe_gap: f64,
    pub post_spacing_max: Option<f64>,
}
/// Fixed ladder shape limits (mm).
#[derive(Clone, Copy, Debug)]
pub struct LadderRule {
    pub pitch_min: f64,
    pub pitch_max: f64,
    pub clear_width: f64,
    pub extension: f64,
    pub behind: f64,
    pub step_across_min: f64,
    pub step_across_max: f64,
    pub fall_protection_over: f64,
    pub cage_alone: bool,
    pub cage_default_on: bool,
}
/// A rule set.
#[derive(Clone, Copy, Debug)]
pub struct RuleSet {
    pub id: &'static str,
    pub region: &'static str,
    pub name: &'static str,
    pub guard: GuardRule,
    pub ladder: LadderRule,
    pub cite: &'static [Cite],
}

pub const DEFAULT_RULE: &str = "us-osha-1910";
pub const KINDS: [&str; 4] = ["rack", "platform", "guard", "ladder"];

const OSHA_CITE: &[Cite] = &[
    Cite {
        r#ref: "29 CFR 1910.29(b)(1)",
        says: "guardrail top rail 42 in plus or minus 3 in above the walking-working surface",
        checked: "primary",
        note: "read at osha.gov 2026-12-02 (page fetch of the regulation text)",
    },
    Cite {
        r#ref: "29 CFR 1910.29(b)(2)",
        says: "intermediate vertical members no more than 19 in apart; other equivalent members leave openings not more than 19 in wide",
        checked: "primary",
        note: "same page",
    },
    Cite {
        r#ref: "29 CFR 1910.29(k)(1)(ii) to (iv)",
        says: "toeboard 3.5 in high at least, not more than 0.25 in clear of the surface, no opening over 1 in",
        checked: "primary",
        note: "same page; this generator draws a solid toe plate, so the 1 in opening limit is met by it",
    },
    Cite {
        r#ref: "29 CFR 1910.23(b)(2) and (b)(4)",
        says: "fixed ladder rungs 10 to 14 in apart center to center; 16 in minimum clear width of the rungs",
        checked: "primary",
        note: "read at osha.gov 2026-12-02",
    },
    Cite {
        r#ref: "29 CFR 1910.23(d)(2), (d)(4) and (d)(12)(i)",
        says: "clearance behind the rungs 7 in minimum; side rails 42 in above the access level; step-across distance 7 to 12 in for a through ladder",
        checked: "primary",
        note: "same page",
    },
    Cite {
        r#ref: "29 CFR 1910.28(b)(9)(i) and (iii)",
        says: "a fixed ladder of more than 24 ft needs a personal fall arrest or ladder safety system (a cage or well alone is not enough on a ladder installed on or after 19 Nov 2018); caged sections have landings at most 50 ft apart",
        checked: "primary",
        note: "read at osha.gov 2026-12-02; the systems themselves are not modeled here",
    },
];
const ISO_CITE: &[Cite] = &[
    Cite {
        r#ref: "EN ISO 14122-3 guard rails (height, openings, toe plate, post spacing)",
        says: "guard 1100 mm minimum; clear openings up to 500 mm; toe plate 100 mm; posts up to 1500 mm apart",
        checked: "unverified",
        note: "remembered, not read: the standard is sold and the repo does not hold it. Confirm before relying on it",
    },
    Cite {
        r#ref: "EN ISO 14122-4 fixed ladders (rungs, width, cage, rests)",
        says: "rungs 225 to 300 mm apart; 400 mm minimum clear width; cage when the ladder is over 3 m; 200 mm behind the rungs",
        checked: "unverified",
        note: "remembered, not read: same as above",
    },
];

fn rules() -> &'static [RuleSet] {
    static RULES: OnceLock<Vec<RuleSet>> = OnceLock::new();
    RULES.get_or_init(|| {
        vec![
            RuleSet {
                id: "us-osha-1910",
                region: "US",
                name: "OSHA 29 CFR 1910.23, 1910.28 and 1910.29 (guardrails, toeboards, fixed ladders)",
                guard: GuardRule {
                    top: 42.0 * INCH,
                    top_tol: 3.0 * INCH,
                    top_min: None,
                    opening: 19.0 * INCH,
                    toe_min: 3.5 * INCH,
                    toe_gap: 0.25 * INCH,
                    post_spacing_max: None,
                },
                ladder: LadderRule {
                    pitch_min: 10.0 * INCH,
                    pitch_max: 14.0 * INCH,
                    clear_width: 16.0 * INCH,
                    extension: 42.0 * INCH,
                    behind: 7.0 * INCH,
                    step_across_min: 7.0 * INCH,
                    step_across_max: 12.0 * INCH,
                    fall_protection_over: 24.0 * FOOT,
                    cage_alone: false,
                    cage_default_on: false,
                },
                cite: OSHA_CITE,
            },
            RuleSet {
                id: "iso-14122",
                region: "EU",
                name: "EN ISO 14122-3 (guard rails) and -4 (fixed ladders)",
                guard: GuardRule {
                    top: 1100.0,
                    top_tol: 0.0,
                    top_min: Some(1100.0),
                    opening: 500.0,
                    toe_min: 100.0,
                    toe_gap: 10.0,
                    post_spacing_max: Some(1500.0),
                },
                ladder: LadderRule {
                    pitch_min: 225.0,
                    pitch_max: 300.0,
                    clear_width: 400.0,
                    extension: 1100.0,
                    behind: 200.0,
                    step_across_min: 150.0,
                    step_across_max: 300.0,
                    fall_protection_over: 3000.0,
                    cage_alone: true,
                    cage_default_on: true,
                },
                cite: ISO_CITE,
            },
        ]
    })
}

/// `rule(id)` (an unknown id falls back to the default).
const EMPTY_RULE_SET: RuleSet = RuleSet {
    id: DEFAULT_RULE,
    region: "US",
    name: "",
    guard: GuardRule { top: 1066.8, top_tol: 76.2, top_min: None, opening: 482.6, toe_min: 88.9, toe_gap: 6.35, post_spacing_max: None },
    ladder: LadderRule {
        pitch_min: 254.0,
        pitch_max: 355.6,
        clear_width: 406.4,
        extension: 1066.8,
        behind: 177.8,
        step_across_min: 177.8,
        step_across_max: 304.8,
        fall_protection_over: 7315.2,
        cage_alone: false,
        cage_default_on: false,
    },
    cite: &[],
};
/// `rule(id)` (an unknown id falls back to the default).
pub fn rule(id: &str) -> &'static RuleSet {
    if let Some(r) = rules().iter().find(|r| r.id == id) {
        r
    } else if let Some(r) = rules().first() {
        r
    } else {
        &EMPTY_RULE_SET
    }
}

fn sections(code: &str) -> (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str, &'static str) {
    if code == "AISC" {
        ("W10x33", "W12x26", "W8x18", "HSS4X4X1/4", "W10x22", "W6x15", "A992")
    } else {
        ("HEA200", "IPE300", "IPE200", "SHS80x80x5.0", "IPE240", "IPE160", "S355")
    }
}

/// `defaults(kind, { code })`.
pub fn defaults(kind: &str, code: &str) -> Value {
    let (column, beam, longit, brace, main_s, sec, material) = sections(code);
    match kind {
        "platform" => json!({
            "kind": "platform", "origin": [0, 0, 0], "angle": 0, "spansX": [3000, 3000], "spansY": [3000], "z": 3000, "baseZ": 0,
            "mainSection": main_s, "secSection": sec, "joist": "y", "columns": "corners", "columnSection": column,
            "material": material, "deck": { "kind": "grating", "t": 6, "barDepth": 30, "barT": 3, "barPitch": 30 }, "openings": [], "rule": DEFAULT_RULE
        }),
        "guard" => json!({
            "kind": "guard", "host": { "plant": "", "edges": [0, 1, 2, 3] }, "path": [], "rule": DEFAULT_RULE, "top": 0,
            "postSection": "SHS40x40x4.0", "railSection": "CHS42.4x3.2", "kneeRail": true, "toePlate": "PL5x100",
            "postSpacingMax": 1500, "gaps": [], "material": material
        }),
        "ladder" => json!({
            "kind": "ladder", "host": { "plant": "", "edge": 0, "at": 1500 }, "top": { "p": [0, 0, 3000], "n": [0, -1] }, "bottomZ": 0,
            "rule": DEFAULT_RULE, "stileSection": "PL10x65", "rungSection": "PL20x20", "rungPitch": 300, "clearWidth": 450,
            "stepAcross": 230, "cage": "auto", "material": material
        }),
        _ => json!({
            "kind": "rack", "origin": [0, 0, 0], "angle": 0, "bays": [6000, 6000, 6000, 6000], "width": 3000, "baseZ": 0,
            "tiers": [{ "z": 4000, "beamSection": beam, "load": 0 }, { "z": 6000, "beamSection": beam, "load": 0 }],
            "columnSection": column, "longit": { "section": longit, "tiers": "all" }, "braced": [1],
            "brace": { "section": brace, "pattern": "X" }, "braceSides": "both", "portal": "braced", "cantilever": null,
            "base": "pinned", "material": material
        }),
    }
}

fn get<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    v.get(k)
}
fn num_or_nan(v: Option<&Value>, lo: f64, hi: f64) -> Option<f64> {
    num(v, lo, hi, f64::NAN)
}
fn uniq_ints(v: &Value, len: usize) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    if let Some(a) = v.as_array() {
        for x in a {
            let n = to_number(x);
            if n.is_finite() && n == n.trunc() && n >= 0.0 && n < len as f64 && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out.sort_by(|a, b| a.total_cmp(b));
    out
}
fn tiers_val(v: &Value, ts: &[Value]) -> Value {
    match v {
        Value::String(s) if s == "all" => Value::from("all"),
        Value::Array(_) => Value::Array(uniq_ints(v, ts.len()).into_iter().map(Value::from).collect()),
        _ => Value::from("all"),
    }
}
fn plant_name(h: Option<&Value>) -> String {
    match h.and_then(|x| x.get("plant")) {
        Some(Value::String(s)) if !s.is_empty() => crate::js::slice16(s, 20),
        Some(Value::Bool(true)) => "true".into(),
        Some(Value::Number(n)) if n.as_f64().is_some_and(|x| x != 0.0) => crate::js::slice16(&num_to_string(n.as_f64().unwrap_or(0.0)), 20),
        _ => String::new(),
    }
}

/// `clean(rec)`: every field checked, missing ones from the defaults; None when a number is out of range.
pub fn clean(rec: &Value) -> Option<Value> {
    let kind = rec.get("kind").and_then(Value::as_str)?;
    if !KINDS.contains(&kind) {
        return None;
    }
    let d = defaults(kind, "EN");
    let rule_id = match rec.get("rule") {
        Some(Value::String(s)) if rules().iter().any(|r| r.id == s) => s.as_str(),
        _ => DEFAULT_RULE,
    };
    match kind {
        "rack" => {
            let bays = num_list(rec.get("bays"), 1000.0, 20000.0, 40, d.get("bays").unwrap_or(&Value::Null))?;
            let width = num(rec.get("width"), 1000.0, 12000.0, d.get("width").and_then(Value::as_f64).unwrap_or(f64::NAN))?;
            let tiers_in = rec.get("tiers").and_then(Value::as_array)?;
            if tiers_in.is_empty() || tiers_in.len() > 8 {
                return None;
            }
            let mut ts: Vec<Value> = Vec::new();
            let def_beam = d.pointer("/tiers/0/beamSection").and_then(Value::as_str).unwrap_or("IPE300");
            for t in tiers_in {
                let z = num_or_nan(get(t, "z"), 500.0, 40000.0)?;
                let beam_section = text(get(t, "beamSection"), def_beam, 40);
                let load = num(get(t, "load"), 0.0, 1000.0, 0.0)?;
                ts.push(json!({ "z": z, "beamSection": beam_section, "load": load }));
            }
            ts.sort_by(|a, b| {
                let za = a.get("z").and_then(Value::as_f64).unwrap_or(0.0);
                let zb = b.get("z").and_then(Value::as_f64).unwrap_or(0.0);
                za.total_cmp(&zb)
            });
            let lg = match rec.get("longit") {
                Some(x) if x.is_object() => x.clone(),
                _ => d.get("longit").cloned().unwrap_or(json!({})),
            };
            let lt = tiers_val(lg.get("tiers").unwrap_or(&Value::Null), &ts);
            let def_longit = d.pointer("/longit/section").and_then(Value::as_str).unwrap_or("IPE200");
            let braced: Vec<Value> = match rec.get("braced") {
                Some(x) if x.is_array() => uniq_ints(x, bays.len()).into_iter().map(Value::from).collect(),
                _ => d
                    .get("braced")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_f64).filter(|i| *i >= 0.0 && *i < bays.len() as f64).map(Value::from).collect())
                    .unwrap_or_default(),
            };
            let br = match rec.get("brace") {
                Some(x) if x.is_object() => x.clone(),
                _ => d.get("brace").cloned().unwrap_or(json!({})),
            };
            let def_brace = d.pointer("/brace/section").and_then(Value::as_str).unwrap_or("SHS80x80x5.0");
            let pattern = match br.get("pattern").and_then(Value::as_str) {
                Some("X") => "X",
                Some("K") => "K",
                Some("diag") => "diag",
                _ => "X",
            };
            let cant = match rec.get("cantilever") {
                Some(c) if c.is_object() => {
                    let len = num(c.get("length"), 300.0, 6000.0, 0.0)?;
                    if len > 0.0 {
                        let side = if c.get("side").and_then(Value::as_str) == Some("B") { "B" } else { "A" };
                        let tiers = match c.get("tiers") {
                            Some(Value::String(s)) if s == "all" => Value::from("all"),
                            Some(x) if x.is_array() => Value::Array(uniq_ints(x, ts.len()).into_iter().map(Value::from).collect()),
                            _ => Value::from("all"),
                        };
                        Some(json!({ "side": side, "length": len, "tiers": tiers }))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            let origin = pt(rec.get("origin"), d.get("origin").unwrap_or(&Value::Null))?;
            let angle = num(rec.get("angle"), -3600.0, 3600.0, 0.0)?;
            let base_z = num(rec.get("baseZ"), -1e6, 1e6, 0.0)?;
            let def_col = d.get("columnSection").and_then(Value::as_str).unwrap_or("HEA200");
            let column_section = text(rec.get("columnSection"), def_col, 40);
            let longit_section = text(lg.get("section"), def_longit, 40);
            let brace_section = text(br.get("section"), def_brace, 40);
            let brace_sides = match rec.get("braceSides").and_then(Value::as_str) {
                Some("both") => "both",
                Some("A") => "A",
                Some("B") => "B",
                _ => "both",
            };
            let portal = if rec.get("portal").and_then(Value::as_str) == Some("moment") { "moment" } else { "braced" };
            let base = if rec.get("base").and_then(Value::as_str) == Some("fixed") { "fixed" } else { "pinned" };
            let material = text(rec.get("material"), d.get("material").and_then(Value::as_str).unwrap_or("S355"), 30);
            if ts.first().and_then(|t| t.get("z")).and_then(Value::as_f64).unwrap_or(0.0) <= base_z + 300.0 {
                return None;
            }
            Some(json!({
                "kind": "rack", "origin": json_pt(origin), "angle": angle, "bays": bays, "width": width, "baseZ": base_z,
                "tiers": ts, "columnSection": column_section, "longit": { "section": longit_section, "tiers": lt },
                "braced": braced, "brace": { "section": brace_section, "pattern": pattern }, "braceSides": brace_sides,
                "portal": portal, "cantilever": cant, "base": base, "material": material, "rule": rule_id
            }))
        }
        "platform" => {
            let dk = match rec.get("deck") {
                Some(x) if x.is_object() => x.clone(),
                _ => d.get("deck").cloned().unwrap_or(json!({})),
            };
            let mut ops = Vec::new();
            if let Some(a) = rec.get("openings").and_then(Value::as_array) {
                for o in a.iter().take(50) {
                    let x = num_or_nan(get(o, "x"), -1e7, 1e7)?;
                    let y = num_or_nan(get(o, "y"), -1e7, 1e7)?;
                    let w = num_or_nan(get(o, "w"), 50.0, 1e5)?;
                    let h = num_or_nan(get(o, "h"), 50.0, 1e5)?;
                    ops.push(json!({ "x": x, "y": y, "w": w, "h": h }));
                }
            }
            let origin = pt(rec.get("origin"), d.get("origin").unwrap_or(&Value::Null))?;
            let angle = num(rec.get("angle"), -3600.0, 3600.0, 0.0)?;
            let spans_x = num_list(rec.get("spansX"), 500.0, 20000.0, 40, d.get("spansX").unwrap_or(&Value::Null))?;
            let spans_y = num_list(rec.get("spansY"), 500.0, 20000.0, 40, d.get("spansY").unwrap_or(&Value::Null))?;
            let z = num(rec.get("z"), 300.0, 40000.0, d.get("z").and_then(Value::as_f64).unwrap_or(3000.0))?;
            let base_z = num(rec.get("baseZ"), -1e6, 1e6, 0.0)?;
            let main_section = text(rec.get("mainSection"), d.get("mainSection").and_then(Value::as_str).unwrap_or("IPE240"), 40);
            let sec_section = text(rec.get("secSection"), d.get("secSection").and_then(Value::as_str).unwrap_or("IPE160"), 40);
            let joist = if rec.get("joist").and_then(Value::as_str) == Some("x") { "x" } else { "y" };
            let columns = match rec.get("columns").and_then(Value::as_str) {
                Some("corners") => "corners",
                Some("grid") => "grid",
                Some("none") => "none",
                _ => "corners",
            };
            let column_section = text(rec.get("columnSection"), d.get("columnSection").and_then(Value::as_str).unwrap_or("HEA200"), 40);
            let material = text(rec.get("material"), d.get("material").and_then(Value::as_str).unwrap_or("S355"), 30);
            let deck = json!({
                "kind": if dk.get("kind").and_then(Value::as_str) == Some("chequer") { "chequer" } else { "grating" },
                "t": num(dk.get("t"), 2.0, 25.0, 6.0)?,
                "barDepth": num(dk.get("barDepth"), 15.0, 80.0, 30.0)?,
                "barT": num(dk.get("barT"), 2.0, 12.0, 3.0)?,
                "barPitch": num(dk.get("barPitch"), 15.0, 80.0, 30.0)?
            });
            Some(json!({
                "kind": "platform", "origin": json_pt(origin), "angle": angle, "spansX": spans_x, "spansY": spans_y, "z": z, "baseZ": base_z,
                "mainSection": main_section, "secSection": sec_section, "joist": joist, "columns": columns,
                "columnSection": column_section, "material": material, "deck": deck, "openings": ops, "rule": rule_id
            }))
        }
        "guard" => {
            let h = match rec.get("host") {
                Some(x) if x.is_object() => x.clone(),
                _ => d.get("host").cloned().unwrap_or(json!({})),
            };
            let edges: Vec<Value> = match h.get("edges") {
                Some(Value::Array(a)) => {
                    let mut v: Vec<f64> = Vec::new();
                    for x in a {
                        let n = to_number(x);
                        if n.is_finite() && n == n.trunc() && (0.0..=3.0).contains(&n) && !v.contains(&n) {
                            v.push(n);
                        }
                    }
                    v.sort_by(|a, b| a.total_cmp(b));
                    v.into_iter().map(Value::from).collect()
                }
                _ => vec![json!(0), json!(1), json!(2), json!(3)],
            };
            let mut path = Vec::new();
            if let Some(a) = rec.get("path").and_then(Value::as_array) {
                for p in a.iter().take(200) {
                    let q = pt(Some(p), &json!([null, 0, 0]))?;
                    path.push(json_pt(q));
                }
            }
            let mut gaps = Vec::new();
            if let Some(a) = rec.get("gaps").and_then(Value::as_array) {
                for g in a.iter().take(40) {
                    let edge = num(get(g, "edge"), 0.0, 3.0, 0.0)?;
                    let at = num_or_nan(get(g, "at"), 0.0, 1e5)?;
                    let width = num_or_nan(get(g, "width"), 100.0, 5000.0)?;
                    gaps.push(json!({ "edge": edge, "at": at, "width": width }));
                }
            }
            let top = num(rec.get("top"), 0.0, 2000.0, 0.0)?;
            let post_section = text(rec.get("postSection"), d.get("postSection").and_then(Value::as_str).unwrap_or("SHS40x40x4.0"), 40);
            let rail_section = text(rec.get("railSection"), d.get("railSection").and_then(Value::as_str).unwrap_or("CHS42.4x3.2"), 40);
            let knee_rail = match rec.get("kneeRail") {
                None | Some(Value::Null) => true,
                Some(v) => crate::js::truthy(Some(v)),
            };
            let toe_plate = text(rec.get("toePlate"), d.get("toePlate").and_then(Value::as_str).unwrap_or("PL5x100"), 40);
            let post_spacing_max =
                num(rec.get("postSpacingMax"), 400.0, 4000.0, d.get("postSpacingMax").and_then(Value::as_f64).unwrap_or(1500.0))?;
            let material = text(rec.get("material"), d.get("material").and_then(Value::as_str).unwrap_or("S355"), 30);
            Some(json!({
                "kind": "guard", "host": { "plant": plant_name(Some(&h)), "edges": edges }, "path": path, "rule": rule_id,
                "top": top, "postSection": post_section, "railSection": rail_section, "kneeRail": knee_rail,
                "toePlate": toe_plate, "postSpacingMax": post_spacing_max, "gaps": gaps, "material": material
            }))
        }
        _ => {
            let tp = match rec.get("top") {
                Some(x) if x.is_object() => x.clone(),
                _ => d.get("top").cloned().unwrap_or(json!({})),
            };
            let h = match rec.get("host") {
                Some(x) if x.is_object() => x.clone(),
                _ => d.get("host").cloned().unwrap_or(json!({})),
            };
            let n = match tp.get("n").and_then(Value::as_array) {
                Some(a) if a.len() >= 2 => {
                    let x = num(a.first(), -1.0, 1.0, f64::NAN)?;
                    let y = num(a.get(1), -1.0, 1.0, f64::NAN)?;
                    Some([x, y])
                }
                _ => None,
            }?;
            let p = pt(tp.get("p"), d.pointer("/top/p").unwrap_or(&Value::Null))?;
            let plant = plant_name(Some(&h));
            let edge = num(h.get("edge"), 0.0, 3.0, 0.0)?;
            let at = num(h.get("at"), 0.0, 1e5, d.pointer("/host/at").and_then(Value::as_f64).unwrap_or(1500.0))?;
            let bottom_z = num(rec.get("bottomZ"), -1e6, 1e6, 0.0)?;
            let stile_section = text(rec.get("stileSection"), d.get("stileSection").and_then(Value::as_str).unwrap_or("PL10x65"), 40);
            let rung_section = text(rec.get("rungSection"), d.get("rungSection").and_then(Value::as_str).unwrap_or("PL20x20"), 40);
            let rung_pitch = num(rec.get("rungPitch"), 150.0, 500.0, 300.0)?;
            let clear_width = num(rec.get("clearWidth"), 300.0, 1000.0, 450.0)?;
            let step_across = num(rec.get("stepAcross"), 50.0, 600.0, 230.0)?;
            let cage = match rec.get("cage").and_then(Value::as_str) {
                Some("auto") => "auto",
                Some("on") => "on",
                Some("off") => "off",
                _ => "auto",
            };
            let material = text(rec.get("material"), d.get("material").and_then(Value::as_str).unwrap_or("S355"), 30);
            if (n[0] * n[0] + n[1] * n[1]).sqrt() < 0.5 {
                return None;
            }
            Some(json!({
                "kind": "ladder", "host": { "plant": plant, "edge": edge, "at": at },
                "top": { "p": json_pt(p), "n": [n[0], n[1]] }, "bottomZ": bottom_z, "rule": rule_id,
                "stileSection": stile_section, "rungSection": rung_section, "rungPitch": rung_pitch, "clearWidth": clear_width,
                "stepAcross": step_across, "cage": cage, "material": material
            }))
        }
    }
}

/// A section's mass (kg/m), width and depth, from the host's catalogue.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProfileInfo {
    pub mass: Option<f64>,
    pub width: Option<f64>,
    pub depth: Option<f64>,
}
/// Another plant record a guard or ladder names as its host.
#[derive(Clone, Debug)]
pub struct HostRec {
    pub id: String,
    pub kind: String,
    pub rec: Value,
}
/// The host's lookup of other plant records (`lookup(id)` / `lookup.all()`).
pub trait Lookup {
    fn get(&self, id: &str) -> Option<HostRec>;
    fn all(&self) -> Vec<HostRec>;
}
/// A context with no lookup (only a record's own path or top).
pub struct NoLookup;
impl Lookup for NoLookup {
    fn get(&self, _id: &str) -> Option<HostRec> {
        None
    }
    fn all(&self) -> Vec<HostRec> {
        Vec::new()
    }
}
/// The build context: the host's section table and its plant-record lookup.
pub struct Ctx<'a> {
    pub profile_of: &'a dyn Fn(&str) -> Option<ProfileInfo>,
    pub lookup: Option<&'a dyn Lookup>,
}
fn default_profile(_name: &str) -> Option<ProfileInfo> {
    Some(ProfileInfo { mass: None, width: Some(100.0), depth: Some(100.0) })
}

fn place(rec: &Value, origin: [f64; 3], a: f64, t: f64, z: f64) -> [f64; 3] {
    let angle = rec.get("angle").and_then(Value::as_f64).unwrap_or(0.0) * R;
    let (c, s) = (cos(angle), sin(angle));
    [r3(origin[0] + c * a - s * t), r3(origin[1] + s * a + c * t), r3(z)]
}
fn origin_of(rec: &Value) -> [f64; 3] {
    let a = rec.get("origin").and_then(Value::as_array);
    [
        a.and_then(|v| v.first()).and_then(Value::as_f64).unwrap_or(0.0),
        a.and_then(|v| v.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
        a.and_then(|v| v.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
    ]
}
fn cum(spans: &[f64]) -> Vec<f64> {
    let mut o = vec![0.0];
    for v in spans {
        o.push(o.last().copied().unwrap_or(0.0) + v);
    }
    o
}
fn depth_of(profile_of: &dyn Fn(&str) -> Option<ProfileInfo>, name: &str, d0: f64) -> f64 {
    match profile_of(name) {
        Some(p) => p.depth.or(p.width).unwrap_or(d0),
        None => d0,
    }
}
fn sec_problems(names: &[&str], profile_of: &dyn Fn(&str) -> Option<ProfileInfo>, out: &mut Vec<Value>) {
    let mut seen: Vec<&str> = Vec::new();
    for n in names {
        if seen.contains(n) {
            continue;
        }
        seen.push(n);
        let mut exists = profile_of(n).is_some();
        if !exists && *n == "PL6x50" || *n == "PL6x30" {
            exists = profile_of(n).is_some();
        }
        if !exists {
            out.push(json!({ "code": "section", "fills": { "name": n } }));
        }
    }
}

fn add_member(members: &mut Vec<Value>, material: &str, mut m: Map<String, Value>) {
    m.entry("position".to_string()).or_insert_with(|| json!("top"));
    m.entry("rotation".to_string()).or_insert_with(|| json!(0));
    m.entry("material".to_string()).or_insert_with(|| json!(material));
    members.push(Value::Object(m));
}
fn member_obj(
    key: &str,
    ty: &str,
    group: &str,
    role: &str,
    profile: &str,
    start: [f64; 3],
    end: [f64; 3],
    rotation: f64,
    position: &str,
) -> Map<String, Value> {
    let mut o = Map::new();
    o.insert("key".into(), json!(key));
    o.insert("type".into(), json!(ty));
    o.insert("group".into(), json!(group));
    o.insert("role".into(), json!(role));
    o.insert("profile".into(), json!(profile));
    o.insert("start".into(), json_pt(start));
    o.insert("end".into(), json_pt(end));
    o.insert("rotation".into(), json!(rotation));
    o.insert("position".into(), json!(position));
    o
}
fn build_rack(rec: &Value, ctx: &Ctx) -> (Vec<Value>, Vec<Value>, Vec<Value>, Option<Value>) {
    let origin = origin_of(rec);
    let xs: Vec<f64> = rec.get("bays").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).collect()).unwrap_or_default();
    let mut xc = vec![0.0];
    for v in &xs {
        xc.push(xc.last().copied().unwrap_or(0.0) + *v);
    }
    let frames = xc.len();
    let z0 = rec.get("baseZ").and_then(Value::as_f64).unwrap_or(0.0);
    let tiers: Vec<Value> = rec.get("tiers").and_then(Value::as_array).cloned().unwrap_or_default();
    let tz: Vec<f64> = tiers.iter().map(|t| z0 + t.get("z").and_then(Value::as_f64).unwrap_or(0.0)).collect();
    let top = tz.last().copied().unwrap_or(z0);
    let angle = rec.get("angle").and_then(Value::as_f64).unwrap_or(0.0);
    let col_rot = ((angle + 90.0) % 360.0 + 360.0) % 360.0;
    let material = rec.get("material").and_then(Value::as_str).unwrap_or("S355").to_string();
    let column_section = rec.get("columnSection").and_then(Value::as_str).unwrap_or("HEA200");
    let longit_section = rec.pointer("/longit/section").and_then(Value::as_str).unwrap_or("IPE200");
    let brace_section = rec.pointer("/brace/section").and_then(Value::as_str).unwrap_or("SHS80x80x5.0");
    let width = rec.get("width").and_then(Value::as_f64).unwrap_or(0.0);
    let mut members = Vec::new();
    let mut problems = Vec::new();
    let mut names: Vec<&str> = vec![column_section, longit_section, brace_section];
    let tier_sections: Vec<String> =
        tiers.iter().filter_map(|t| t.get("beamSection").and_then(Value::as_str).map(str::to_string)).collect();
    for s in &tier_sections {
        names.push(s.as_str());
    }
    sec_problems(&names, ctx.profile_of, &mut problems);
    for i in 0..frames {
        for (side, t) in [("A", 0.0), ("B", width)] {
            add_member(
                &mut members,
                &material,
                member_obj(
                    &format!("C-{}-{}", i + 1, side),
                    "column",
                    &format!("frame{}", i + 1),
                    "Column",
                    column_section,
                    place(rec, origin, xc.get(i).copied().unwrap_or(0.0), t, z0),
                    place(rec, origin, xc.get(i).copied().unwrap_or(0.0), t, top),
                    col_rot,
                    "middle",
                ),
            );
        }
    }
    for (k, tr) in tiers.iter().enumerate() {
        let zk = tz.get(k).copied().unwrap_or(0.0);
        let beam_section = tr.get("beamSection").and_then(Value::as_str).unwrap_or("IPE300");
        for i in 0..frames {
            add_member(
                &mut members,
                &material,
                member_obj(
                    &format!("B-T{}-{}", k + 1, i + 1),
                    "beam",
                    &format!("frame{}", i + 1),
                    "Tier beam",
                    beam_section,
                    place(rec, origin, xc.get(i).copied().unwrap_or(0.0), 0.0, zk),
                    place(rec, origin, xc.get(i).copied().unwrap_or(0.0), width, zk),
                    0.0,
                    "top",
                ),
            );
        }
        let lt = rec.pointer("/longit/tiers").unwrap_or(&Value::Null);
        let has_tier = lt.as_str() == Some("all") || lt.as_array().is_some_and(|a| a.iter().any(|v| v.as_f64() == Some(k as f64)));
        if has_tier {
            for (side, t) in [("A", 0.0), ("B", width)] {
                for b in 0..xs.len() {
                    add_member(
                        &mut members,
                        &material,
                        member_obj(
                            &format!("S-T{}-{}-{}", k + 1, side, b + 1),
                            "beam",
                            &format!("long{}", side),
                            "Longitudinal strut",
                            longit_section,
                            place(rec, origin, xc.get(b).copied().unwrap_or(0.0), t, zk),
                            place(rec, origin, xc.get(b + 1).copied().unwrap_or(0.0), t, zk),
                            0.0,
                            "top",
                        ),
                    );
                }
            }
        }
        if let Some(c) = rec.get("cantilever").filter(|c| c.is_object()) {
            let ct = c.get("tiers").unwrap_or(&Value::Null);
            let on = ct.as_str() == Some("all") || ct.as_array().is_some_and(|a| a.iter().any(|v| v.as_f64() == Some(k as f64)));
            if on {
                let side = if c.get("side").and_then(Value::as_str) == Some("B") { "B" } else { "A" };
                let a = side == "A";
                let len = c.get("length").and_then(Value::as_f64).unwrap_or(0.0);
                for i in 0..frames {
                    add_member(
                        &mut members,
                        &material,
                        member_obj(
                            &format!("K-T{}-{}-{}", k + 1, i + 1, side),
                            "beam",
                            &format!("frame{}", i + 1),
                            "Cantilever beam",
                            beam_section,
                            place(rec, origin, xc.get(i).copied().unwrap_or(0.0), if a { 0.0 } else { width }, zk),
                            place(rec, origin, xc.get(i).copied().unwrap_or(0.0), if a { -len } else { width + len }, zk),
                            0.0,
                            "top",
                        ),
                    );
                }
            }
        }
    }
    let mut levels = vec![z0];
    levels.extend(tz.iter().copied());
    let sides: Vec<(&str, f64)> = match rec.get("braceSides").and_then(Value::as_str) {
        Some("both") => vec![("A", 0.0), ("B", width)],
        Some("A") => vec![("A", 0.0)],
        _ => vec![("B", width)],
    };
    let braced: Vec<usize> = match rec.get("braced").and_then(Value::as_array) {
        Some(a) => a.iter().filter_map(Value::as_f64).filter_map(cc_civil::js::i64_of).filter_map(|v| usize::try_from(v).ok()).collect(),
        None => Vec::new(),
    };
    for b in braced {
        for (side, t) in &sides {
            for l in 0..levels.len().saturating_sub(1) {
                let za = levels.get(l).copied().unwrap_or(0.0);
                let zb = levels.get(l + 1).copied().unwrap_or(0.0);
                let mid = (za + zb) / 2.0;
                let pat = rec.pointer("/brace/pattern").and_then(Value::as_str).unwrap_or("X");
                let a0 = xc.get(b).copied().unwrap_or(0.0);
                let a1 = xc.get(b + 1).copied().unwrap_or(0.0);
                let suffix = if l > 0 { format!("-L{}", l + 1) } else { String::new() };
                let mk = |n: usize, xa: f64, za_: f64, xb: f64, zb_: f64, members: &mut Vec<Value>| {
                    add_member(
                        members,
                        &material,
                        member_obj(
                            &format!("BR-{}-{}{}-{}", b + 1, side, suffix, n),
                            "brace",
                            &format!("bracing{}{}", b + 1, side),
                            "Brace",
                            brace_section,
                            place(rec, origin, xa, *t, za_),
                            place(rec, origin, xb, *t, zb_),
                            0.0,
                            "middle",
                        ),
                    );
                };
                if pat == "X" {
                    mk(1, a0, za, a1, zb, &mut members);
                    mk(2, a0, zb, a1, za, &mut members);
                } else if pat == "diag" {
                    mk(1, a0, za, a1, zb, &mut members);
                } else {
                    mk(1, a0, za, a1, mid, &mut members);
                    mk(2, a0, zb, a1, mid, &mut members);
                }
            }
        }
    }
    if rec.get("portal").and_then(Value::as_str) == Some("moment") && !tiers.is_empty() {
        problems.push(json!({ "code": "moment", "fills": {} }));
    }
    if rec.get("base").and_then(Value::as_str) == Some("fixed") {
        problems.push(json!({ "code": "fixed-base", "fills": {} }));
    }
    (members, Vec::new(), problems, None)
}

/// `platformEdges(rec)`: the four edges of a platform's deck (a to b along the edge, n outward, z = walking surface).
pub fn platform_edges(rec: &Value) -> Vec<Value> {
    let angle = rec.get("angle").and_then(Value::as_f64).unwrap_or(0.0);
    let origin = origin_of(rec);
    let lx: f64 = rec.get("spansX").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).sum()).unwrap_or(0.0);
    let ly: f64 = rec.get("spansY").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_f64).sum()).unwrap_or(0.0);
    let zt = rec.get("z").and_then(Value::as_f64).unwrap_or(0.0) + rec.pointer("/deck/t").and_then(Value::as_f64).unwrap_or(0.0);
    let rad = angle * R;
    let (c, s) = (cos(rad), sin(rad));
    let mk = |a: [f64; 2], b: [f64; 2], n: [f64; 2]| -> Value {
        let pa = place(rec, origin, a[0], a[1], zt);
        let pb = place(rec, origin, b[0], b[1], zt);
        let nr = [r3(n[0] * c - n[1] * s), r3(n[0] * s + n[1] * c)];
        json!({ "a": json_pt(pa), "b": json_pt(pb), "n": [nr[0], nr[1]], "len": if n[0] != 0.0 { ly } else { lx } })
    };
    vec![
        mk([0.0, 0.0], [lx, 0.0], [0.0, -1.0]),
        mk([lx, 0.0], [lx, ly], [1.0, 0.0]),
        mk([lx, ly], [0.0, ly], [0.0, 1.0]),
        mk([0.0, ly], [0.0, 0.0], [-1.0, 0.0]),
    ]
}
fn t_equiv(dk: &Value) -> f64 {
    if dk.get("kind").and_then(Value::as_str) == Some("grating") {
        let bd = dk.get("barDepth").and_then(Value::as_f64).unwrap_or(0.0);
        let bt = dk.get("barT").and_then(Value::as_f64).unwrap_or(0.0);
        let bp = dk.get("barPitch").and_then(Value::as_f64).unwrap_or(1.0);
        round((bd * bt / bp) * 100.0) / 100.0
    } else {
        dk.get("t").and_then(Value::as_f64).unwrap_or(0.0)
    }
}
fn build_platform(rec: &Value, ctx: &Ctx) -> (Vec<Value>, Vec<Value>, Vec<Value>, Option<Value>) {
    let swap = rec.get("joist").and_then(Value::as_str) == Some("x");
    let sp: Vec<f64> = rec
        .get(if swap { "spansY" } else { "spansX" })
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let sq: Vec<f64> = rec
        .get(if swap { "spansX" } else { "spansY" })
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let ps = cum(&sp);
    let qs = cum(&sq);
    let z = rec.get("z").and_then(Value::as_f64).unwrap_or(0.0);
    let origin = origin_of(rec);
    let angle = rec.get("angle").and_then(Value::as_f64).unwrap_or(0.0);
    let material = rec.get("material").and_then(Value::as_str).unwrap_or("S355").to_string();
    let p = |a: f64, b: f64, zz: f64| -> [f64; 3] { if swap { place(rec, origin, b, a, zz) } else { place(rec, origin, a, b, zz) } };
    let main_section = rec.get("mainSection").and_then(Value::as_str).unwrap_or("IPE240");
    let sec_section = rec.get("secSection").and_then(Value::as_str).unwrap_or("IPE160");
    let column_section = rec.get("columnSection").and_then(Value::as_str).unwrap_or("HEA200");
    let mut members = Vec::new();
    let mut parts = Vec::new();
    let mut problems = Vec::new();
    sec_problems(&[main_section, sec_section, column_section], ctx.profile_of, &mut problems);
    for j in 0..qs.len() {
        for i in 0..sp.len() {
            add_member(
                &mut members,
                &material,
                member_obj(
                    &format!("PM-{}-{}", j + 1, i + 1),
                    "beam",
                    "platform",
                    "Main beam",
                    main_section,
                    p(ps.get(i).copied().unwrap_or(0.0), qs.get(j).copied().unwrap_or(0.0), z),
                    p(ps.get(i + 1).copied().unwrap_or(0.0), qs.get(j).copied().unwrap_or(0.0), z),
                    0.0,
                    "top",
                ),
            );
        }
    }
    for i in 0..ps.len() {
        for j in 0..sq.len() {
            add_member(
                &mut members,
                &material,
                member_obj(
                    &format!("PJ-{}-{}", i + 1, j + 1),
                    "beam",
                    "platform",
                    "Joist",
                    sec_section,
                    p(ps.get(i).copied().unwrap_or(0.0), qs.get(j).copied().unwrap_or(0.0), z),
                    p(ps.get(i).copied().unwrap_or(0.0), qs.get(j + 1).copied().unwrap_or(0.0), z),
                    0.0,
                    "top",
                ),
            );
        }
    }
    let columns = rec.get("columns").and_then(Value::as_str).unwrap_or("corners");
    if columns != "none" {
        let mut pts: Vec<(usize, usize)> = Vec::new();
        if columns == "grid" {
            for i in 0..ps.len() {
                for j in 0..qs.len() {
                    pts.push((i, j));
                }
            }
        } else {
            for i in [0usize, ps.len().saturating_sub(1)] {
                for j in [0usize, qs.len().saturating_sub(1)] {
                    if !pts.contains(&(i, j)) {
                        pts.push((i, j));
                    }
                }
            }
        }
        let rot = ((angle + if swap { 0.0 } else { 90.0 }) % 360.0 + 360.0) % 360.0;
        let base_z = rec.get("baseZ").and_then(Value::as_f64).unwrap_or(0.0);
        for (i, j) in pts {
            add_member(
                &mut members,
                &material,
                member_obj(
                    &format!("PC-{}-{}", i + 1, j + 1),
                    "column",
                    "platform",
                    "Column",
                    column_section,
                    p(ps.get(i).copied().unwrap_or(0.0), qs.get(j).copied().unwrap_or(0.0), base_z),
                    p(ps.get(i).copied().unwrap_or(0.0), qs.get(j).copied().unwrap_or(0.0), z),
                    rot,
                    "middle",
                ),
            );
        }
    } else {
        problems.push(json!({ "code": "no-columns", "fills": {} }));
    }
    let dk = rec.get("deck").cloned().unwrap_or(json!({}));
    let te = t_equiv(&dk);
    let role = if dk.get("kind").and_then(Value::as_str) == Some("grating") { "Grating panel" } else { "Chequer plate" };
    let openings: Vec<Value> = rec.get("openings").and_then(Value::as_array).cloned().unwrap_or_default();
    let in_op = |x0: f64, y0: f64, x1: f64, y1: f64| -> Option<&'static str> {
        for o in &openings {
            let ox0 = o.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let oy0 = o.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            let ox1 = ox0 + o.get("w").and_then(Value::as_f64).unwrap_or(0.0);
            let oy1 = oy0 + o.get("h").and_then(Value::as_f64).unwrap_or(0.0);
            if x0 >= ox0 - 1.0 && x1 <= ox1 + 1.0 && y0 >= oy0 - 1.0 && y1 <= oy1 + 1.0 {
                return Some("full");
            }
            if x0 < ox1 && x1 > ox0 && y0 < oy1 && y1 > oy0 {
                return Some("part");
            }
        }
        None
    };
    let mut partial = 0usize;
    let mut cut = 0usize;
    let dt = dk.get("t").and_then(Value::as_f64).unwrap_or(0.0);
    for i in 0..sp.len() {
        for j in 0..sq.len() {
            let [x0, x1, y0, y1] = if swap {
                [
                    qs.get(j).copied().unwrap_or(0.0),
                    qs.get(j + 1).copied().unwrap_or(0.0),
                    ps.get(i).copied().unwrap_or(0.0),
                    ps.get(i + 1).copied().unwrap_or(0.0),
                ]
            } else {
                [
                    ps.get(i).copied().unwrap_or(0.0),
                    ps.get(i + 1).copied().unwrap_or(0.0),
                    qs.get(j).copied().unwrap_or(0.0),
                    qs.get(j + 1).copied().unwrap_or(0.0),
                ]
            };
            match in_op(x0, y0, x1, y1) {
                Some("full") => {
                    cut += 1;
                    continue;
                }
                Some("part") => partial += 1,
                _ => {}
            }
            let w = sq.get(j).copied().unwrap_or(0.0) - 20.0;
            let len = sp.get(i).copied().unwrap_or(0.0) - 20.0;
            let pm = (ps.get(i).copied().unwrap_or(0.0) + ps.get(i + 1).copied().unwrap_or(0.0)) / 2.0;
            let qm = (qs.get(j).copied().unwrap_or(0.0) + qs.get(j + 1).copied().unwrap_or(0.0)) / 2.0;
            let mut o = Map::new();
            o.insert("key".into(), json!(format!("D-{}-{}", i + 1, j + 1)));
            o.insert("type".into(), json!("plate"));
            o.insert("group".into(), json!("deck"));
            o.insert("role".into(), json!(role));
            o.insert("profileName".into(), json!(format!("PL{}x{}", num_to_string(te), num_to_string(r1(w)))));
            o.insert("material".into(), json!(material));
            o.insert("start".into(), json_pt(p(pm - len / 2.0, qm, z + dt / 2.0)));
            o.insert("end".into(), json_pt(p(pm + len / 2.0, qm, z + dt / 2.0)));
            o.insert("rotation".into(), json!(0));
            o.insert("position".into(), json!("middle"));
            o.insert("attachTo".into(), Value::Null);
            o.insert("holes".into(), json!([]));
            o.insert("markAs".into(), json!("p"));
            o.insert("_L".into(), json!(len));
            parts.push(Value::Object(o));
        }
    }
    if partial > 0 {
        problems.push(json!({ "code": "opening-partial", "fills": { "n": partial } }));
    }
    if cut > 0 {
        problems.push(json!({ "code": "opening-cut", "fills": { "n": cut }, "note": true }));
    }
    (members, parts, problems, None)
}

fn gaps_of(rec: &Value, lookup: Option<&dyn Lookup>) -> Vec<Value> {
    let mut gaps: Vec<Value> = rec.get("gaps").and_then(Value::as_array).cloned().unwrap_or_default();
    let plant = rec.pointer("/host/plant").and_then(Value::as_str).unwrap_or("");
    if let Some(lk) = lookup
        && !plant.is_empty()
    {
        for o in lk.all() {
            if o.kind != "ladder" {
                continue;
            }
            if o.rec.pointer("/host/plant").and_then(Value::as_str) != Some(plant) {
                continue;
            }
            let w = o.rec.get("clearWidth").and_then(Value::as_f64).unwrap_or(0.0) + 200.0;
            let edge = o.rec.pointer("/host/edge").and_then(Value::as_f64).unwrap_or(0.0);
            let at = o.rec.pointer("/host/at").and_then(Value::as_f64).unwrap_or(0.0);
            gaps.push(json!({ "edge": edge, "at": max(0.0, at - w / 2.0), "width": w }));
        }
    }
    gaps
}

fn build_guard(rec: &Value, ctx: &Ctx) -> (Vec<Value>, Vec<Value>, Vec<Value>, Option<Value>) {
    let mut problems = Vec::new();
    let mut parts = Vec::new();
    let rule_id = rec.get("rule").and_then(Value::as_str).unwrap_or(DEFAULT_RULE);
    let ru = rule(rule_id);
    let g = ru.guard;
    let mut edges: Vec<Value> = Vec::new();
    let plant = rec.pointer("/host/plant").and_then(Value::as_str).unwrap_or("");
    if !plant.is_empty()
        && let Some(lk) = ctx.lookup
    {
        match lk.get(plant) {
            Some(h) if h.kind == "platform" => {
                let all = platform_edges(&h.rec);
                if let Some(es) = rec.pointer("/host/edges").and_then(Value::as_array) {
                    for e in es {
                        let idx = e.as_f64().and_then(cc_civil::js::i64_of).and_then(|v| usize::try_from(v).ok()).unwrap_or(0);
                        if let Some(ed) = all.get(idx) {
                            let mut o = ed.as_object().cloned().unwrap_or_default();
                            o.insert("edge".into(), json!(idx));
                            edges.push(Value::Object(o));
                        }
                    }
                }
            }
            _ => {
                problems.push(json!({ "code": "host-gone", "fills": { "id": plant } }));
                return (Vec::new(), parts, problems, None);
            }
        }
    } else if let Some(path) = rec.get("path").and_then(Value::as_array).filter(|a| a.len() >= 2) {
        for i in 0..path.len().saturating_sub(1) {
            let a = path.get(i).and_then(Value::as_array).cloned().unwrap_or_default();
            let b = path.get(i + 1).and_then(Value::as_array).cloned().unwrap_or_default();
            let av = [
                a.first().and_then(Value::as_f64).unwrap_or(0.0),
                a.get(1).and_then(Value::as_f64).unwrap_or(0.0),
                a.get(2).and_then(Value::as_f64).unwrap_or(0.0),
            ];
            let bv = [
                b.first().and_then(Value::as_f64).unwrap_or(0.0),
                b.get(1).and_then(Value::as_f64).unwrap_or(0.0),
                b.get(2).and_then(Value::as_f64).unwrap_or(0.0),
            ];
            let len = crate::js::hypot3(bv[0] - av[0], bv[1] - av[1], bv[2] - av[2]);
            edges.push(json!({ "edge": i, "a": json_pt(av), "b": json_pt(bv), "len": len }));
        }
    } else {
        problems.push(json!({ "code": "no-path", "fills": {} }));
        return (Vec::new(), parts, problems, None);
    }
    let post_section = rec.get("postSection").and_then(Value::as_str).unwrap_or("SHS40x40x4.0");
    let rail_section = rec.get("railSection").and_then(Value::as_str).unwrap_or("CHS42.4x3.2");
    let toe_plate = rec.get("toePlate").and_then(Value::as_str).unwrap_or("PL5x100");
    sec_problems(&[post_section, rail_section, toe_plate], ctx.profile_of, &mut problems);
    let gaps = gaps_of(rec, ctx.lookup);
    let d_rail = depth_of(ctx.profile_of, rail_section, 42.4);
    let d_post = depth_of(ctx.profile_of, post_section, 40.0);
    let top_override = rec.get("top").and_then(Value::as_f64).unwrap_or(0.0);
    let rail_top = if top_override != 0.0 { top_override } else { r1(g.top) };
    let toe_p = (ctx.profile_of)(toe_plate);
    let toe_h = toe_p.and_then(|p| p.width).unwrap_or(100.0);
    let toe_t = toe_p.and_then(|p| p.depth).unwrap_or(5.0);
    let lo = g.top_min.unwrap_or(g.top - g.top_tol);
    let hi = g.top + g.top_tol;
    if rail_top < lo - 1e-6 || rail_top > hi + 1e-6 {
        problems.push(json!({ "code": "rail-height", "fills": { "v": r1(rail_top), "min": r1(lo), "max": r1(hi) } }));
    }
    if toe_h < g.toe_min - 1e-6 {
        problems.push(json!({ "code": "toe-height", "fills": { "v": r1(toe_h), "min": r1(g.toe_min) } }));
    }
    let knee = rec.get("kneeRail").and_then(Value::as_bool).unwrap_or(true);
    let n_inter = if knee { 2 } else { 1 };
    let z_toe = toe_h;
    let z_under = rail_top - d_rail;
    let opening = (z_under - z_toe - (n_inter as f64) * d_rail) / ((n_inter + 1) as f64);
    if opening > g.opening + 1e-6 {
        problems.push(json!({ "code": "opening", "fills": { "v": r1(opening), "max": r1(g.opening) } }));
    }
    let rec_sp = rec.get("postSpacingMax").and_then(Value::as_f64).unwrap_or(1500.0);
    let sp_max = if let Some(m) = g.post_spacing_max { min(rec_sp, m) } else { rec_sp };
    let material = rec.get("material").and_then(Value::as_str).unwrap_or("S355").to_string();
    let mut seen: Vec<String> = Vec::new();
    for e in &edges {
        let len = e.get("len").and_then(Value::as_f64).unwrap_or(0.0);
        let ea = e.get("a").and_then(Value::as_array).cloned().unwrap_or_default();
        let eb = e.get("b").and_then(Value::as_array).cloned().unwrap_or_default();
        let av = [
            ea.first().and_then(Value::as_f64).unwrap_or(0.0),
            ea.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            ea.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ];
        let bv = [
            eb.first().and_then(Value::as_f64).unwrap_or(0.0),
            eb.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            eb.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ];
        if len == 0.0 {
            continue;
        }
        let (dx, dy, dz) = ((bv[0] - av[0]) / len, (bv[1] - av[1]) / len, (bv[2] - av[2]) / len);
        let q = |s: f64, up: f64| -> [f64; 3] { [r3(av[0] + dx * s), r3(av[1] + dy * s), r3(av[2] + dz * s + up)] };
        let edge_idx = e.get("edge").and_then(Value::as_f64).unwrap_or(0.0);
        let mut cuts: Vec<[f64; 2]> = gaps
            .iter()
            .filter(|g| g.get("edge").and_then(Value::as_f64) == Some(edge_idx))
            .map(|g| {
                let at = g.get("at").and_then(Value::as_f64).unwrap_or(0.0);
                let w = g.get("width").and_then(Value::as_f64).unwrap_or(0.0);
                [at, min(len, at + w)]
            })
            .collect();
        cuts.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut segs: Vec<[f64; 2]> = Vec::new();
        let mut cur = 0.0;
        for [a, b] in cuts {
            if a > cur + 100.0 {
                segs.push([cur, a]);
            }
            cur = max(cur, b);
        }
        if len > cur + 100.0 {
            segs.push([cur, len]);
        }
        for (si, [s0, s1]) in segs.iter().enumerate() {
            let gk = format!("g{}s{}", edge_idx + 1.0, si + 1);
            let n = max(1.0, ((s1 - s0) / sp_max - 1e-9).ceil());
            let n_i = usize::try_from(cc_civil::js::i64_of(n).unwrap_or(1)).unwrap_or(1).max(1);
            let rk = format!("{gk}rail");
            let zc = rail_top - d_rail / 2.0;
            let mut base = Map::new();
            base.insert("group".into(), json!(gk));
            base.insert("material".into(), json!(material));
            base.insert("markAs".into(), json!("hr"));
            base.insert("holes".into(), json!([]));
            let mut part = |key: String, ty: &str, role: &str, prof: &str, start: [f64; 3], end: [f64; 3], rot: f64, attach: Value| {
                let mut o = base.clone();
                o.insert("key".into(), json!(key));
                o.insert("type".into(), json!(ty));
                o.insert("role".into(), json!(role));
                o.insert("profileName".into(), json!(prof));
                o.insert("start".into(), json_pt(start));
                o.insert("end".into(), json_pt(end));
                o.insert("rotation".into(), json!(rot));
                o.insert("position".into(), json!("middle"));
                o.insert("attachTo".into(), attach);
                parts.push(Value::Object(o));
            };
            part(rk.clone(), "stringer", "Top rail", rail_section, q(*s0, zc), q(*s1, zc), 0.0, Value::Null);
            for i in 0..=n_i {
                let s = s0 + (s1 - s0) * ((i as f64) / (n_i as f64));
                let p0 = q(s, 0.0);
                let pk = format!("{},{},{}", num_to_string(round(p0[0])), num_to_string(round(p0[1])), num_to_string(round(p0[2])));
                if seen.contains(&pk) {
                    continue;
                }
                seen.push(pk);
                part(format!("{gk}post{}", i + 1), "column", "Rail post", post_section, p0, q(s, zc - d_rail / 2.0), 0.0, json!(rk));
            }
            for m in 1..=n_inter {
                let zz = z_toe + (z_under - z_toe) * ((m as f64) / ((n_inter + 1) as f64));
                let role = if m == 1 && n_inter == 2 { "Knee rail" } else { "Midrail" };
                part(format!("{gk}mid{m}"), "stringer", role, rail_section, q(*s0, zz), q(*s1, zz), 0.0, json!(rk));
            }
            part(format!("{gk}toe"), "plate", "Toe plate", toe_plate, q(*s0, toe_h / 2.0), q(*s1, toe_h / 2.0), 90.0, json!(rk));
        }
    }
    (Vec::new(), parts, problems, Some(json!({ "dPost": d_post, "toeT": toe_t, "opening": r1(opening) })))
}

fn build_ladder(rec: &Value, ctx: &Ctx) -> (Vec<Value>, Vec<Value>, Vec<Value>, Option<Value>) {
    let mut problems = Vec::new();
    let mut parts = Vec::new();
    let rule_id = rec.get("rule").and_then(Value::as_str).unwrap_or(DEFAULT_RULE);
    let ru = rule(rule_id);
    let lr = ru.ladder;
    let mut top_p = {
        let p = rec.pointer("/top/p").and_then(Value::as_array).cloned().unwrap_or_default();
        [
            p.first().and_then(Value::as_f64).unwrap_or(0.0),
            p.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            p.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ]
    };
    let mut top_n = {
        let n = rec.pointer("/top/n").and_then(Value::as_array).cloned().unwrap_or_default();
        [n.first().and_then(Value::as_f64).unwrap_or(0.0), n.get(1).and_then(Value::as_f64).unwrap_or(0.0)]
    };
    let plant = rec.pointer("/host/plant").and_then(Value::as_str).unwrap_or("");
    if !plant.is_empty()
        && let Some(lk) = ctx.lookup
    {
        match lk.get(plant) {
            Some(h) if h.kind == "platform" => {
                let all = platform_edges(&h.rec);
                let idx = rec
                    .pointer("/host/edge")
                    .and_then(Value::as_f64)
                    .and_then(cc_civil::js::i64_of)
                    .and_then(|v| usize::try_from(v).ok())
                    .unwrap_or(0);
                if let Some(e) = all.get(idx) {
                    let a = e.get("a").and_then(Value::as_array).cloned().unwrap_or_default();
                    let b = e.get("b").and_then(Value::as_array).cloned().unwrap_or_default();
                    let av = [
                        a.first().and_then(Value::as_f64).unwrap_or(0.0),
                        a.get(1).and_then(Value::as_f64).unwrap_or(0.0),
                        a.get(2).and_then(Value::as_f64).unwrap_or(0.0),
                    ];
                    let bv = [
                        b.first().and_then(Value::as_f64).unwrap_or(0.0),
                        b.get(1).and_then(Value::as_f64).unwrap_or(0.0),
                        b.get(2).and_then(Value::as_f64).unwrap_or(0.0),
                    ];
                    let len = e.get("len").and_then(Value::as_f64).unwrap_or(0.0);
                    let at = rec.pointer("/host/at").and_then(Value::as_f64).unwrap_or(0.0);
                    let s = min(len, max(0.0, at));
                    let k = if len != 0.0 { s / len } else { 0.0 };
                    top_p = [r3(av[0] + (bv[0] - av[0]) * k), r3(av[1] + (bv[1] - av[1]) * k), av[2]];
                    let nn = e.get("n").and_then(Value::as_array).cloned().unwrap_or_default();
                    top_n = [nn.first().and_then(Value::as_f64).unwrap_or(0.0), nn.get(1).and_then(Value::as_f64).unwrap_or(0.0)];
                }
            }
            _ => {
                problems.push(json!({ "code": "host-gone", "fills": { "id": plant } }));
                return (Vec::new(), parts, problems, None);
            }
        }
    }
    let stile_section = rec.get("stileSection").and_then(Value::as_str).unwrap_or("PL10x65");
    let rung_section = rec.get("rungSection").and_then(Value::as_str).unwrap_or("PL20x20");
    sec_problems(&[stile_section, rung_section], ctx.profile_of, &mut problems);
    let nl = (top_n[0] * top_n[0] + top_n[1] * top_n[1]).sqrt();
    let (nx, ny) = (top_n[0] / nl, top_n[1] / nl);
    let (lx, ly) = (-ny, nx);
    let bottom_z = rec.get("bottomZ").and_then(Value::as_f64).unwrap_or(0.0);
    let h = top_p[2] - bottom_z;
    if h < 500.0 {
        problems.push(json!({ "code": "short", "fills": { "v": r1(h) } }));
        return (Vec::new(), parts, problems, None);
    }
    let stile = (ctx.profile_of)(stile_section);
    let sw = stile.and_then(|s| s.depth).unwrap_or(10.0);
    let clear_width = rec.get("clearWidth").and_then(Value::as_f64).unwrap_or(450.0);
    let half = clear_width / 2.0 + sw / 2.0;
    let off = rec.get("stepAcross").and_then(Value::as_f64).unwrap_or(230.0);
    let q =
        |l: f64, up: f64, out: f64| -> [f64; 3] { [r3(top_p[0] + nx * out + lx * l), r3(top_p[1] + ny * out + ly * l), r3(top_p[2] + up)] };
    let z_top_stile = top_p[2] + lr.extension;
    let rung_pitch = rec.get("rungPitch").and_then(Value::as_f64).unwrap_or(300.0);
    let nr_f = max(1.0, (h / min(rung_pitch * 1.02, lr.pitch_max) - 1e-9).ceil());
    let nr = usize::try_from(cc_civil::js::i64_of(nr_f).unwrap_or(1)).unwrap_or(1).max(1);
    let pitch = h / (nr as f64);
    if pitch < lr.pitch_min - 1e-6 || pitch > lr.pitch_max + 1e-6 {
        problems.push(json!({ "code": "pitch", "fills": { "v": r1(pitch), "min": r1(lr.pitch_min), "max": r1(lr.pitch_max) } }));
    }
    if clear_width < lr.clear_width - 1e-6 {
        problems.push(json!({ "code": "clear-width", "fills": { "v": r1(clear_width), "min": r1(lr.clear_width) } }));
    }
    if off < lr.step_across_min - 1e-6 || off > lr.step_across_max + 1e-6 {
        problems.push(
            json!({ "code": "step-across", "fills": { "v": r1(off), "min": r1(lr.step_across_min), "max": r1(lr.step_across_max) } }),
        );
    }
    let high = h > lr.fall_protection_over;
    let cage = match rec.get("cage").and_then(Value::as_str) {
        Some("auto") => lr.cage_default_on,
        Some("on") => true,
        _ => false,
    };
    if high && !(cage && lr.cage_alone) {
        problems.push(json!({ "code": "fall-protection", "fills": { "v": round(h / FOOT * 10.0) / 10.0, "limit": round(lr.fall_protection_over / FOOT) }, "note": true }));
    }
    if cage && !lr.cage_alone && high {
        problems.push(json!({ "code": "cage-alone", "fills": {}, "note": true }));
    }
    let material = rec.get("material").and_then(Value::as_str).unwrap_or("S355").to_string();
    let mut base = Map::new();
    base.insert("group".into(), json!("ladder"));
    base.insert("material".into(), json!(material));
    base.insert("markAs".into(), json!("ld"));
    base.insert("holes".into(), json!([]));
    let part =
        |key: String, ty: &str, role: &str, prof: &str, start: [f64; 3], end: [f64; 3], rot: f64, attach: Value, parts: &mut Vec<Value>| {
            let mut o = base.clone();
            o.insert("key".into(), json!(key));
            o.insert("type".into(), json!(ty));
            o.insert("role".into(), json!(role));
            o.insert("profileName".into(), json!(prof));
            o.insert("start".into(), json_pt(start));
            o.insert("end".into(), json_pt(end));
            o.insert("rotation".into(), json!(rot));
            o.insert("position".into(), json!("middle"));
            o.insert("attachTo".into(), attach);
            parts.push(Value::Object(o));
        };
    part(
        "stileL".into(),
        "stringer",
        "Ladder stile",
        stile_section,
        q(half, bottom_z - top_p[2], off),
        q(half, z_top_stile - top_p[2], off),
        90.0,
        Value::Null,
        &mut parts,
    );
    part(
        "stileR".into(),
        "stringer",
        "Ladder stile",
        stile_section,
        q(-half, bottom_z - top_p[2], off),
        q(-half, z_top_stile - top_p[2], off),
        90.0,
        json!("stileL"),
        &mut parts,
    );
    for k in 1..=nr {
        let z = bottom_z + pitch * (k as f64) - top_p[2];
        part(
            format!("rung{k}"),
            "stringer",
            "Ladder rung",
            rung_section,
            q(clear_width / 2.0, z, off),
            q(-clear_width / 2.0, z, off),
            0.0,
            json!("stileL"),
            &mut parts,
        );
    }
    if cage {
        let rad = 380.0;
        let cen = off + lr.behind / 2.0 + 100.0;
        let cpt = |a: f64, z: f64| -> [f64; 3] { q(cos(a) * rad, z - top_p[2], cen + sin(a) * rad) };
        let mut zs: Vec<f64> = Vec::new();
        let mut z = bottom_z + 2200.0;
        while z < top_p[2] + 1.0 {
            zs.push(z);
            z += 1200.0;
        }
        for (hi, zz) in zs.iter().enumerate() {
            for s in 0..6 {
                let a0 = PI * (s as f64) / 6.0;
                let a1 = PI * ((s + 1) as f64) / 6.0;
                part(
                    format!("hoop{}-{}", hi + 1, s + 1),
                    "stringer",
                    "Cage hoop",
                    "PL6x50",
                    cpt(a0, *zz),
                    cpt(a1, *zz),
                    0.0,
                    json!("stileL"),
                    &mut parts,
                );
            }
        }
        if let Some(&first_z) = zs.first() {
            let mut s = 0.0;
            while s <= 6.0 + 1e-9 {
                let k = round(s * 2.0) / 2.0;
                let a = PI * k / 6.0;
                let key = format!("cagebar{}", parts.len() + 1);
                part(key, "stringer", "Cage bar", "PL6x30", cpt(a, first_z), cpt(a, z_top_stile), 0.0, json!("stileL"), &mut parts);
                s += 1.5;
            }
        }
    }
    let meta = json!({ "rungs": nr, "pitch": r1(pitch), "height": r1(h), "cage": cage });
    (Vec::new(), parts, problems, Some(meta))
}

/// `build(rec, ctx)` → `{ members, parts, welds, problems, stats, rec }` as JSON.
pub fn build(rec0: &Value, ctx0: Option<&Ctx>) -> Value {
    let default_prof = &default_profile as &dyn Fn(&str) -> Option<ProfileInfo>;
    let empty_ctx = Ctx { profile_of: default_prof, lookup: None };
    let ctx = ctx0.unwrap_or(&empty_ctx);
    let Some(rec) = clean(rec0) else {
        return json!({
            "members": [], "parts": [], "welds": [], "problems": [{ "code": "record", "fills": {} }],
            "stats": { "members": 0, "parts": 0, "kg": 0 }, "rec": null
        });
    };
    let kind = rec.get("kind").and_then(Value::as_str).unwrap_or("rack");
    let (members, mut parts, problems, meta) = match kind {
        "rack" => build_rack(&rec, ctx),
        "platform" => build_platform(&rec, ctx),
        "guard" => build_guard(&rec, ctx),
        _ => build_ladder(&rec, ctx),
    };
    for p in parts.iter_mut() {
        let len = match p.get("_L").and_then(Value::as_f64) {
            Some(l) => l,
            None => {
                let s = p.get("start").and_then(Value::as_array).cloned().unwrap_or_default();
                let e = p.get("end").and_then(Value::as_array).cloned().unwrap_or_default();
                let f = |a: &[Value], i: usize| a.get(i).and_then(Value::as_f64).unwrap_or(0.0);
                crate::js::hypot3(f(&e, 0) - f(&s, 0), f(&e, 1) - f(&s, 1), f(&e, 2) - f(&s, 2))
            }
        };
        if let Some(o) = p.as_object_mut() {
            o.remove("_L");
            o.insert("length".into(), json!(len));
        }
    }
    let mass_of = |name: &str, len: f64| -> f64 {
        match (ctx0, (ctx.profile_of)(name)) {
            (Some(c), Some(p)) => {
                let _ = c;
                if let Some(m) = p.mass
                    && m != 0.0
                {
                    m * len / 1000.0
                } else {
                    0.0
                }
            }
            _ => match (ctx.profile_of)(name) {
                Some(p) => match p.mass {
                    Some(m) if m != 0.0 => m * len / 1000.0,
                    _ => 0.0,
                },
                None => 0.0,
            },
        }
    };
    let mut kg = 0.0f64;
    let dist = |s: &Value, e: &Value| -> f64 {
        let f = |v: &Value, i: usize| v.get(i).and_then(Value::as_f64).unwrap_or(0.0);
        crate::js::hypot3(f(e, 0) - f(s, 0), f(e, 1) - f(s, 1), f(e, 2) - f(s, 2))
    };
    for m in &members {
        let prof = m.get("profile").and_then(Value::as_str).unwrap_or("");
        let len = dist(m.get("start").unwrap_or(&Value::Null), m.get("end").unwrap_or(&Value::Null));
        kg += mass_of(prof, len);
    }
    for p in &parts {
        let prof = p.get("profileName").and_then(Value::as_str).unwrap_or("");
        kg += mass_of(prof, p.get("length").and_then(Value::as_f64).unwrap_or(0.0));
    }
    let mut stats = Map::new();
    stats.insert("members".into(), json!(members.len()));
    stats.insert("parts".into(), json!(parts.len()));
    stats.insert("kg".into(), json!(round(kg * 10.0) / 10.0));
    if let Some(Value::Object(m)) = meta {
        for (k, v) in m {
            stats.insert(k, v);
        }
    }
    json!({ "members": members, "parts": parts, "welds": [], "problems": problems, "stats": Value::Object(stats), "rec": rec })
}

/// How many members a rack or platform makes, from the record alone.
pub fn count_members(rec0: &Value) -> usize {
    if clean(rec0).is_none() {
        return 0;
    }
    build(rec0, None).get("members").and_then(Value::as_array).map_or(0, Vec::len)
}

fn trim_trailing_digits(s: &str) -> String {
    s.trim_end_matches(|c: char| c.is_ascii_digit()).to_string()
}
fn is_guard_group(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('g') else { return false };
    let Some((a, b)) = rest.split_once('s') else { return false };
    !a.is_empty() && !b.is_empty() && a.bytes().all(|c| c.is_ascii_digit()) && b.bytes().all(|c| c.is_ascii_digit())
}

/// `cutList(layout, { profileOf })`: one row per section and length with quantity and mass.
pub fn cut_list(layout: &Value, profile_of: &dyn Fn(&str) -> Option<ProfileInfo>) -> Value {
    let mut rows: Vec<Map<String, Value>> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    let put = |rows: &mut Vec<Map<String, Value>>,
               keys: &mut Vec<String>,
               group: String,
               role: String,
               section: String,
               length: f64,
               note: String| {
        let l = round(length * 10.0) / 10.0;
        let key = format!("{}|{}|{}|{}", section, num_to_string(l), group, role);
        if let Some(idx) = keys.iter().position(|k| *k == key) {
            if let Some(r) = rows.get_mut(idx) {
                let q = r.get("qty").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
                r.insert("qty".into(), json!(q));
            }
            return;
        }
        let pr = profile_of(&section);
        let unit_kg = match pr.and_then(|p| p.mass) {
            Some(m) if m != 0.0 => round(m * l / 1000.0 * 100.0) / 100.0,
            _ => 0.0,
        };
        let mut r = Map::new();
        r.insert("item".into(), json!(0));
        r.insert("group".into(), json!(group));
        r.insert("role".into(), json!(role));
        r.insert("section".into(), json!(section));
        r.insert("length".into(), json!(l));
        r.insert("qty".into(), json!(1));
        r.insert("unitKg".into(), json!(unit_kg));
        r.insert("totalKg".into(), json!(0));
        r.insert("note".into(), json!(note));
        keys.push(key);
        rows.push(r);
    };
    let dist = |s: &Value, e: &Value| -> f64 {
        let f = |v: &Value, i: usize| v.get(i).and_then(Value::as_f64).unwrap_or(0.0);
        crate::js::hypot3(f(e, 0) - f(s, 0), f(e, 1) - f(s, 1), f(e, 2) - f(s, 2))
    };
    for m in layout.get("members").and_then(Value::as_array).into_iter().flatten() {
        let group = trim_trailing_digits(m.get("group").and_then(Value::as_str).unwrap_or(""));
        let role = m.get("role").and_then(Value::as_str).unwrap_or("").to_string();
        let section = m.get("profile").and_then(Value::as_str).unwrap_or("").to_string();
        let len = dist(m.get("start").unwrap_or(&Value::Null), m.get("end").unwrap_or(&Value::Null));
        put(&mut rows, &mut keys, group, role, section, len, String::new());
    }
    for p in layout.get("parts").and_then(Value::as_array).into_iter().flatten() {
        let g0 = p.get("group").and_then(Value::as_str).unwrap_or("");
        let group = if is_guard_group(g0) { "guard".to_string() } else { trim_trailing_digits(g0) };
        let role = p.get("role").and_then(Value::as_str).unwrap_or("").to_string();
        let section = p.get("profileName").and_then(Value::as_str).unwrap_or("").to_string();
        let len = p.get("length").and_then(Value::as_f64).unwrap_or(0.0);
        let note = if role.starts_with("Grating") {
            "equivalent solid plate of the bars (bearing bar depth x thickness / pitch); cross bars and banding not counted".to_string()
        } else {
            String::new()
        };
        put(&mut rows, &mut keys, group, role, section, len, note);
    }
    rows.sort_by(|a, b| {
        let g = |r: &Map<String, Value>, k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let c1 = crate::js::locale_compare(&g(a, "group"), &g(b, "group"));
        if c1 != 0.0 {
            return c1.total_cmp(&0.0);
        }
        let c2 = crate::js::locale_compare(&g(a, "role"), &g(b, "role"));
        if c2 != 0.0 {
            return c2.total_cmp(&0.0);
        }
        let la = a.get("length").and_then(Value::as_f64).unwrap_or(0.0);
        let lb = b.get("length").and_then(Value::as_f64).unwrap_or(0.0);
        lb.total_cmp(&la)
    });
    let mut total = 0.0f64;
    let mut count = 0.0f64;
    for (i, r) in rows.iter_mut().enumerate() {
        let unit = r.get("unitKg").and_then(Value::as_f64).unwrap_or(0.0);
        let qty = r.get("qty").and_then(Value::as_f64).unwrap_or(0.0);
        let total_kg = round(unit * qty * 100.0) / 100.0;
        r.insert("item".into(), json!(i + 1));
        r.insert("totalKg".into(), json!(total_kg));
        total += total_kg;
        count += qty;
    }
    json!({
        "rows": rows.into_iter().map(Value::Object).collect::<Vec<_>>(),
        "totalKg": round(total * 10.0) / 10.0,
        "count": count
    })
}
fn csv_cell(v: &Value) -> String {
    let s = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => num_to_string(n.as_f64().unwrap_or(0.0)),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    };
    let safe = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{s}") } else { s };
    if safe.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", safe.replace('"', "\"\"")) } else { safe }
}

/// `cutListCsv(list)`.
pub fn cut_list_csv(list: &Value) -> String {
    let head = ["Item", "Assembly", "Part", "Section", "Length mm", "Qty", "Each kg", "Total kg", "Note"];
    let mut lines: Vec<String> = Vec::new();
    lines.push(head.iter().map(|s| csv_cell(&json!(s))).collect::<Vec<_>>().join(","));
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
    let total = list.get("totalKg").cloned().unwrap_or(Value::Null);
    let tail = [Value::Null, Value::Null, Value::Null, Value::Null, Value::Null, Value::Null, json!("Total"), total, Value::Null];
    lines.push(tail.iter().map(csv_cell).collect::<Vec<_>>().join(","));
    format!("{}\n", lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plate(name: &str) -> Option<ProfileInfo> {
        let rest = name.strip_prefix("PL")?;
        let (t, b) = rest.split_once('x')?;
        let t: f64 = t.parse().ok()?;
        let b: f64 = b.parse().ok()?;
        Some(ProfileInfo { mass: Some((t / 1000.0) * (b / 1000.0) * 7850.0), width: Some(b), depth: Some(t) })
    }
    fn profile_of(n: &str) -> Option<ProfileInfo> {
        let sec = |mass: f64, width: f64, depth: f64| Some(ProfileInfo { mass: Some(mass), width: Some(width), depth: Some(depth) });
        match n {
            "HEA200" => sec(42.3, 200.0, 190.0),
            "IPE300" => sec(42.2, 150.0, 300.0),
            "IPE200" => sec(22.4, 100.0, 200.0),
            "SHS80x80x5.0" => sec(11.6, 80.0, 80.0),
            "IPE240" => sec(30.7, 120.0, 240.0),
            "IPE160" => sec(15.8, 82.0, 160.0),
            "CHS42.4x3.2" => sec(3.09, 42.4, 42.4),
            "SHS40x40x4.0" => sec(4.39, 40.0, 40.0),
            _ => plate(n),
        }
    }
    fn ctx() -> Ctx<'static> {
        Ctx { profile_of: &(profile_of as fn(&str) -> Option<ProfileInfo>), lookup: None }
    }
    struct Lk(Vec<HostRec>);
    impl Lookup for Lk {
        fn get(&self, id: &str) -> Option<HostRec> {
            self.0.iter().find(|h| h.id == id).cloned()
        }
        fn all(&self) -> Vec<HostRec> {
            self.0.clone()
        }
    }
    fn keys(r: &Value) -> Vec<String> {
        let mut out = Vec::new();
        for k in ["members", "parts"] {
            for x in r.get(k).and_then(Value::as_array).into_iter().flatten() {
                if let Some(s) = x.get("key").and_then(Value::as_str) {
                    out.push(s.to_string());
                }
            }
        }
        out
    }
    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }
    fn code_in(r: &Value, code: &str) -> bool {
        r.get("problems").and_then(Value::as_array).is_some_and(|a| a.iter().any(|p| p.get("code").and_then(Value::as_str) == Some(code)))
    }

    #[test]
    fn rules_defaults_and_clean() {
        for r in rules() {
            assert!(!r.cite.is_empty());
            assert!(
                r.cite
                    .iter()
                    .all(|c| !c.r#ref.is_empty() && !c.says.is_empty() && ["primary", "secondary", "unverified"].contains(&c.checked))
            );
        }
        assert!(rule("us-osha-1910").cite.iter().all(|c| c.checked == "primary"));
        assert!(rule("iso-14122").cite.iter().all(|c| c.checked == "unverified"));
        assert!(near(rule("us-osha-1910").guard.top, 1066.8, 1e-9));
        assert!(near(rule("us-osha-1910").guard.opening, 482.6, 1e-9));
        assert!(near(rule("us-osha-1910").ladder.fall_protection_over, 7315.2, 1e-9));
        assert!(near(rule("us-osha-1910").ladder.clear_width, 406.4, 1e-9));
        assert_eq!(rule("nope").id, "us-osha-1910");
        for k in KINDS {
            assert!(clean(&defaults(k, "EN")).is_some(), "{k} defaults clean");
        }
        let mut r = defaults("rack", "EN");
        r["width"] = json!(50);
        assert!(clean(&r).is_none());
        let mut r = defaults("rack", "EN");
        r["bays"] = json!([]);
        assert!(clean(&r).is_none());
        assert!(clean(&json!({ "kind": "nope" })).is_none());
        assert!(clean(&Value::Null).is_none());
        let mut r = defaults("rack", "EN");
        r["tiers"] = json!([{ "z": 100 }]);
        assert!(clean(&r).is_none());
    }

    #[test]
    fn rack_counts_and_keys() {
        let rec = defaults("rack", "EN");
        let r = build(&rec, Some(&ctx()));
        assert_eq!(r["members"].as_array().map_or(0, Vec::len), 44);
        assert_eq!(count_members(&rec), 44);
        let by = |t: &str| r["members"].as_array().into_iter().flatten().filter(|m| m["type"] == json!(t)).count();
        assert_eq!((by("column"), by("beam"), by("brace")), (10, 26, 8));
        assert_eq!(keys(&r).iter().collect::<std::collections::HashSet<_>>().len(), 44);
        let find = |k: &str| r["members"].as_array().and_then(|a| a.iter().find(|m| m["key"] == json!(k))).cloned().unwrap_or(Value::Null);
        let c = find("C-3-B");
        assert!(near(c["start"][0].as_f64().unwrap_or(0.0), 12000.0, 1e-6));
        assert!(near(c["start"][1].as_f64().unwrap_or(0.0), 3000.0, 1e-6));
        assert!(near(c["end"][2].as_f64().unwrap_or(0.0), 6000.0, 1e-6));
        let b = find("B-T2-3");
        assert!(near(b["start"][2].as_f64().unwrap_or(0.0), 6000.0, 1e-6));
        let col_kg: f64 = r["members"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|m| m["type"] == json!("column"))
            .map(|m| 42.3 * (m["end"][2].as_f64().unwrap_or(0.0) - m["start"][2].as_f64().unwrap_or(0.0)) / 1000.0)
            .sum();
        assert!(near(col_kg, 2538.0, 1e-6));
        let mut rec2 = rec.clone();
        rec2["bays"] = json!([5000, 5000, 5000, 5000]);
        let r2 = build(&rec2, Some(&ctx()));
        assert_eq!(keys(&r2), keys(&r));
        let s = r2["members"].as_array().and_then(|a| a.iter().find(|m| m["key"] == json!("S-T1-A-2"))).cloned().unwrap_or(Value::Null);
        assert!(near(s["end"][0].as_f64().unwrap_or(0.0) - s["start"][0].as_f64().unwrap_or(0.0), 5000.0, 1e-6));
        let mut rec3 = rec.clone();
        rec3["bays"] = json!([6000, 6000, 6000]);
        let r3 = build(&rec3, Some(&ctx()));
        assert_eq!(r3["members"].as_array().map_or(0, Vec::len), 36);
        let mut recq = rec.clone();
        recq["angle"] = json!(90);
        let q = build(&recq, Some(&ctx()));
        let c2 = q["members"].as_array().and_then(|a| a.iter().find(|m| m["key"] == json!("C-2-A"))).cloned().unwrap_or(Value::Null);
        assert!(near(c2["start"][1].as_f64().unwrap_or(0.0), 6000.0, 1e-6));
        let mut recm = rec.clone();
        recm["portal"] = json!("moment");
        recm["base"] = json!("fixed");
        let rm = build(&recm, Some(&ctx()));
        let mut pc: Vec<String> =
            rm["problems"].as_array().into_iter().flatten().filter_map(|p| p["code"].as_str().map(str::to_string)).collect();
        pc.sort();
        assert_eq!(pc.join(","), "fixed-base,moment");
        let nb = |pat: &str| {
            let mut rr = rec.clone();
            rr["brace"] = json!({ "section": "SHS80x80x5.0", "pattern": pat });
            rr["braceSides"] = json!("A");
            build(&rr, Some(&ctx()))["members"].as_array().into_iter().flatten().filter(|m| m["type"] == json!("brace")).count()
        };
        assert_eq!((nb("diag"), nb("K"), nb("X")), (2, 4, 4));
        let mut reck = rec.clone();
        reck["cantilever"] = json!({ "side": "A", "length": 1500, "tiers": [0] });
        let rk = build(&reck, Some(&ctx()));
        assert_eq!(rk["members"].as_array().map_or(0, Vec::len), 49);
        let kf = rk["members"].as_array().and_then(|a| a.iter().find(|m| m["key"] == json!("K-T1-3-A"))).cloned().unwrap_or(Value::Null);
        assert!(near(kf["end"][1].as_f64().unwrap_or(0.0), -1500.0, 1e-9));
        let badprof = |n: &str| if n == "XYZ" { None } else { profile_of(n) };
        let bctx = Ctx { profile_of: &badprof, lookup: None };
        let mut recs = rec.clone();
        recs["columnSection"] = json!("XYZ");
        assert!(code_in(&build(&recs, Some(&bctx)), "section"));
        let l = cut_list(&r, &(profile_of as fn(&str) -> Option<ProfileInfo>));
        assert_eq!(l["count"].as_f64(), Some(44.0));
        let csv = cut_list_csv(&l);
        assert_eq!(csv.split('\n').count(), l["rows"].as_array().map_or(0, Vec::len) + 3);
    }

    #[test]
    fn platform_edges_guard_and_ladder() {
        let rec = defaults("platform", "EN");
        let r = build(&rec, Some(&ctx()));
        assert_eq!(r["members"].as_array().map_or(0, Vec::len), 11);
        assert_eq!(r["parts"].as_array().map_or(0, Vec::len), 2);
        let mut g = rec.clone();
        g["columns"] = json!("grid");
        assert_eq!(build(&g, Some(&ctx()))["members"].as_array().map_or(0, Vec::len), 13);
        let mut n = rec.clone();
        n["columns"] = json!("none");
        assert!(code_in(&build(&n, Some(&ctx())), "no-columns"));
        assert_eq!(r["parts"][0]["profileName"], json!("PL3x2980"));
        let mut ch = rec.clone();
        ch["deck"] = json!({ "kind": "chequer", "t": 6, "barDepth": 30, "barT": 3, "barPitch": 30 });
        let rch = build(&ch, Some(&ctx()));
        assert_eq!(rch["parts"][0]["profileName"], json!("PL6x2980"));
        assert_eq!(rch["parts"][0]["role"], json!("Chequer plate"));
        assert!(near(rch["parts"][0]["start"][2].as_f64().unwrap_or(0.0), 3003.0, 1e-9));
        let mut o1 = rec.clone();
        o1["openings"] = json!([{ "x": 0, "y": 0, "w": 3000, "h": 3000 }]);
        assert_eq!(build(&o1, Some(&ctx()))["parts"].as_array().map_or(0, Vec::len), 1);
        let mut o2 = rec.clone();
        o2["openings"] = json!([{ "x": 1000, "y": 1000, "w": 500, "h": 500 }]);
        let r2 = build(&o2, Some(&ctx()));
        assert_eq!(r2["parts"].as_array().map_or(0, Vec::len), 2);
        assert!(code_in(&r2, "opening-partial"));
        let mut sw = rec.clone();
        sw["joist"] = json!("x");
        let rsw = build(&sw, Some(&ctx()));
        assert_eq!(rsw["members"].as_array().map_or(0, Vec::len), 11);
        assert!(rsw["members"].as_array().is_some_and(|a| {
            a.iter().any(|m| {
                m["key"] == json!("PM-1-1") && (m["end"][1].as_f64().unwrap_or(0.0) - m["start"][1].as_f64().unwrap_or(0.0)).abs() > 100.0
            })
        }));
        let e = platform_edges(&rec);
        assert!(near(e[0]["len"].as_f64().unwrap_or(0.0), 6000.0, 1e-9));
        assert!(near(e[1]["len"].as_f64().unwrap_or(0.0), 3000.0, 1e-9));
        assert!(near(e[0]["a"][2].as_f64().unwrap_or(0.0), 3006.0, 1e-9));
        assert_eq!(e[0]["n"], json!([0.0, -1.0]));
        assert_eq!(e[1]["n"], json!([1.0, 0.0]));
        let mut rec90 = rec.clone();
        rec90["angle"] = json!(90);
        assert!(near(platform_edges(&rec90)[0]["b"][1].as_f64().unwrap_or(0.0), 6000.0, 1e-6));

        let plat = clean(&defaults("platform", "EN")).expect("platform");
        let lk = Lk(vec![HostRec { id: "w1".into(), kind: "platform".into(), rec: plat }]);
        let gctx = Ctx { profile_of: &(profile_of as fn(&str) -> Option<ProfileInfo>), lookup: Some(&lk) };
        let mut guard = defaults("guard", "EN");
        guard["host"] = json!({ "plant": "w1", "edges": [0, 1, 2, 3] });
        let gr = build(&guard, Some(&gctx));
        assert_eq!(gr["parts"].as_array().map_or(0, Vec::len), 28);
        assert_eq!(gr["parts"].as_array().into_iter().flatten().filter(|p| p["role"] == json!("Rail post")).count(), 12);
        assert!(gr["parts"].as_array().is_some_and(|a| a.iter().all(|p| p["markAs"] == json!("hr"))));
        let top = gr["parts"].as_array().and_then(|a| a.iter().find(|p| p["key"] == json!("g1s1rail"))).cloned().unwrap_or(Value::Null);
        assert!(near(top["start"][2].as_f64().unwrap_or(0.0), 3006.0 + 1066.8 - 21.2, 1e-6));
        assert!(near(gr["stats"]["opening"].as_f64().unwrap_or(0.0), 279.9, 0.05));
        assert!(!code_in(&gr, "opening"));
        let mut nk = guard.clone();
        nk["kneeRail"] = json!(false);
        let rnk = build(&nk, Some(&gctx));
        assert!(near(rnk["stats"]["opening"].as_f64().unwrap_or(0.0), 441.0, 0.05));
        assert_eq!(rnk["parts"].as_array().map_or(0, Vec::len), 24);
        let mut rh = guard.clone();
        rh["top"] = json!(1200);
        assert!(code_in(&build(&rh, Some(&gctx)), "rail-height"));
        let mut th = guard.clone();
        th["toePlate"] = json!("PL5x60");
        assert!(code_in(&build(&th, Some(&gctx)), "toe-height"));
        let lad = defaults("ladder", "EN");
        let lad_clean = clean(&json!({ "kind": "ladder", "host": { "plant": "w1", "edge": 0, "at": 1500 }, "top": { "p": [0, 0, 3000], "n": [0, -1] }, "bottomZ": 0 })).expect("lad");
        let lk2 = Lk(vec![
            HostRec { id: "w1".into(), kind: "platform".into(), rec: clean(&defaults("platform", "EN")).expect("p") },
            HostRec { id: "w2".into(), kind: "ladder".into(), rec: lad_clean },
        ]);
        let g2ctx = Ctx { profile_of: &(profile_of as fn(&str) -> Option<ProfileInfo>), lookup: Some(&lk2) };
        let g2 = build(&guard, Some(&g2ctx));
        assert!(g2["parts"].as_array().is_some_and(|a| a.iter().any(|p| p["key"] == json!("g1s2rail"))));
        let s1 = g2["parts"].as_array().and_then(|a| a.iter().find(|p| p["key"] == json!("g1s1rail"))).cloned().unwrap_or(Value::Null);
        assert!(near(s1["end"][0].as_f64().unwrap_or(0.0), 1175.0, 1e-6));
        let mut gone = guard.clone();
        gone["host"] = json!({ "plant": "zz", "edges": [0] });
        assert_eq!(build(&gone, Some(&gctx))["parts"].as_array().map_or(0, Vec::len), 0);
        let mut iso = guard.clone();
        iso["rule"] = json!("iso-14122");
        iso["postSpacingMax"] = json!(3000);
        let ri = build(&iso, Some(&gctx));
        assert_eq!(ri["parts"].as_array().into_iter().flatten().filter(|p| p["role"] == json!("Rail post")).count(), 12);

        let mut l = defaults("ladder", "EN");
        l["top"] = json!({ "p": [0, 0, 3000], "n": [0, -1] });
        l["bottomZ"] = json!(0);
        let lc = ctx();
        let lr = build(&l, Some(&lc));
        assert_eq!(lr["parts"].as_array().map_or(0, Vec::len), 12);
        assert_eq!(lr["stats"]["rungs"], json!(10));
        assert!(near(lr["stats"]["pitch"].as_f64().unwrap_or(0.0), 300.0, 1e-9));
        assert_eq!(lr["problems"], json!([]));
        let stile = lr["parts"].as_array().and_then(|a| a.iter().find(|p| p["key"] == json!("stileL"))).cloned().unwrap_or(Value::Null);
        assert!(near(stile["end"][2].as_f64().unwrap_or(0.0) - stile["start"][2].as_f64().unwrap_or(0.0), 3000.0 + 1066.8, 1e-6));
        assert!(near(stile["start"][1].as_f64().unwrap_or(0.0), -230.0, 1e-6));
        assert!(near(
            lr["parts"].as_array().and_then(|a| a.iter().find(|p| p["key"] == json!("rung10"))).cloned().unwrap_or(Value::Null)["start"][2]
                .as_f64()
                .unwrap_or(0.0),
            3000.0,
            1e-6
        ));
        let mut lp = l.clone();
        lp["rungPitch"] = json!(450);
        let lrp = build(&lp, Some(&lc));
        assert!(!code_in(&lrp, "pitch"));
        assert!(near(lrp["stats"]["pitch"].as_f64().unwrap_or(0.0), 333.3, 0.05));
        lp["rule"] = json!("iso-14122");
        assert_eq!(build(&lp, Some(&lc))["stats"]["rungs"], json!(10));
        let mut ld = l.clone();
        ld["top"] = json!({ "p": [0, 0, 3006], "n": [0, -1] });
        let lrd = build(&ld, Some(&lc));
        assert_eq!(lrd["stats"]["rungs"], json!(10));
        assert!(near(lrd["stats"]["pitch"].as_f64().unwrap_or(0.0), 300.6, 1e-9));
        let mut lw = l.clone();
        lw["rungPitch"] = json!(150);
        lw["clearWidth"] = json!(450);
        assert_eq!(build(&lw, Some(&lc))["stats"]["rungs"], json!(20));
        let mut lc2 = l.clone();
        lc2["clearWidth"] = json!(380);
        assert!(code_in(&build(&lc2, Some(&lc)), "clear-width"));
        let mut lsa = l.clone();
        lsa["stepAcross"] = json!(100);
        assert!(code_in(&build(&lsa, Some(&lc)), "step-across"));
        lsa["stepAcross"] = json!(400);
        assert!(code_in(&build(&lsa, Some(&lc)), "step-across"));
        let mut tall = l.clone();
        tall["top"] = json!({ "p": [0, 0, 8000], "n": [0, -1] });
        tall["cage"] = json!("on");
        let rt = build(&tall, Some(&lc));
        assert!(code_in(&rt, "fall-protection") && code_in(&rt, "cage-alone"));
        let mut short = l.clone();
        short["top"] = json!({ "p": [0, 0, 7000], "n": [0, -1] });
        assert!(!code_in(&build(&short, Some(&lc)), "fall-protection"));
        assert!(lr["parts"].as_array().is_some_and(|a| a.iter().all(|p| p["markAs"] == json!("ld"))));
        let mut cg = l.clone();
        cg["cage"] = json!("on");
        let rcg = build(&cg, Some(&lc));
        assert_eq!(rcg["stats"]["cage"], json!(true));
        assert!(
            rcg["parts"]
                .as_array()
                .is_some_and(|a| a.iter().any(|p| p["role"] == json!("Cage hoop")) && a.iter().any(|p| p["role"] == json!("Cage bar")))
        );
        let mut li = l.clone();
        li["rule"] = json!("iso-14122");
        let rli = build(&li, Some(&lc));
        assert_eq!(rli["stats"]["rungs"], json!(10));
        assert!(rli["parts"].as_array().is_some_and(|a| a.iter().any(|p| p["role"] == json!("Cage hoop"))));
        let mut li2 = li.clone();
        li2["rungPitch"] = json!(320);
        let rli2 = build(&li2, Some(&lc));
        assert!(!code_in(&rli2, "pitch"));
        assert_eq!(rli2["stats"]["rungs"], json!(10));
        let mut dl = l.clone();
        dl["top"] = json!({ "p": [0, 0, 3000], "n": [0, -1] });
        let a = keys(&build(&defaults("platform", "EN"), Some(&lc)));
        let b = keys(&build(&clean(&defaults("platform", "EN")).unwrap_or(Value::Null), Some(&lc)));
        assert_eq!(a, b);
        let _ = lad;
    }
}
