//! steelstair/steelstair.js — the steel stair generator's rule sets, checked record, defaults and riser/going solve (the
//! pure-shape half of the 0.10 SU.1814c module). Millimetres, z up; the part builder/cut list/BIM element stay open.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::collections::BTreeMap;

use serde_json::Value as J;

const INCH: f64 = 25.4;
const R: f64 = std::f64::consts::PI / 180.0;
pub const DEFAULT_RULE: &str = "us-ibc-2021";
pub const COMFORT_MIN: f64 = 600.0;
pub const COMFORT_MAX: f64 = 650.0;
pub const TREAD_TYPES: [&str; 3] = ["chequer", "grating", "folded"];

#[derive(Debug, Clone, PartialEq)]
pub struct Range {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub id: &'static str,
    pub region: &'static str,
    pub name: &'static str,
    pub riser: Range,
    pub going: Range,
    pub blondel: Option<Range>,
    pub pitch: Option<Range>,
    pub min_width: Option<f64>,
    pub max_flight_rise: Option<f64>,
    pub landing_min: f64,
    pub landing_as_wide: bool,
    pub handrail: Option<Range>,
    pub top_rail_as_handrail: Option<Range>,
    pub guard: Option<f64>,
    pub opening: Option<f64>,
}

fn range(a: Option<f64>, b: Option<f64>) -> Range {
    Range { min: a, max: b }
}

/// The four rule sets (every number mm or degrees; inches converted at 25.4).
pub fn rules() -> Vec<Rule> {
    vec![
        Rule {
            id: "us-ibc-2021",
            region: "US",
            name: "International Building Code 2021 (buildings)",
            riser: range(Some(4.0 * INCH), Some(7.0 * INCH)),
            going: range(Some(11.0 * INCH), None),
            blondel: None,
            pitch: None,
            min_width: None,
            max_flight_rise: Some(144.0 * INCH),
            landing_min: 0.0,
            landing_as_wide: true,
            handrail: Some(range(Some(34.0 * INCH), Some(38.0 * INCH))),
            top_rail_as_handrail: None,
            guard: Some(42.0 * INCH),
            opening: Some(4.0 * INCH),
        },
        Rule {
            id: "us-osha-1910",
            region: "US",
            name: "OSHA 29 CFR 1910.25 and 1910.29 (industrial stairs, standard stairs)",
            riser: range(None, Some(9.5 * INCH)),
            going: range(Some(9.5 * INCH), None),
            blondel: None,
            pitch: Some(range(Some(30.0), Some(50.0))),
            min_width: Some(22.0 * INCH),
            max_flight_rise: None,
            landing_min: 30.0 * INCH,
            landing_as_wide: true,
            handrail: Some(range(Some(30.0 * INCH), Some(38.0 * INCH))),
            top_rail_as_handrail: Some(range(Some(36.0 * INCH), Some(38.0 * INCH))),
            guard: Some(42.0 * INCH),
            opening: Some(19.0 * INCH),
        },
        Rule {
            id: "uk-adk-2013-general",
            region: "UK",
            name: "Approved Document K (England, 2013 edition), general access stairs",
            riser: range(Some(150.0), Some(170.0)),
            going: range(Some(250.0), Some(400.0)),
            blondel: Some(range(Some(550.0), Some(700.0))),
            pitch: None,
            min_width: None,
            max_flight_rise: None,
            landing_min: 0.0,
            landing_as_wide: true,
            handrail: None,
            top_rail_as_handrail: None,
            guard: None,
            opening: Some(100.0),
        },
        Rule {
            id: "uk-adk-2013-utility",
            region: "UK",
            name: "Approved Document K (England, 2013 edition), utility stairs",
            riser: range(Some(150.0), Some(190.0)),
            going: range(Some(250.0), Some(400.0)),
            blondel: Some(range(Some(550.0), Some(700.0))),
            pitch: None,
            min_width: None,
            max_flight_rise: None,
            landing_min: 0.0,
            landing_as_wide: true,
            handrail: None,
            top_rail_as_handrail: None,
            guard: None,
            opening: Some(100.0),
        },
    ]
}

/// `rule(id)`: one by id, or the default when the id is unknown.
pub fn rule(id: &str) -> Rule {
    let all = rules();
    all.iter().find(|r| r.id == id).cloned().unwrap_or_else(|| all[0].clone())
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tread {
    pub t: f64,
    pub nosing: f64,
    pub fold: f64,
    pub bolt: f64,
    pub bar_depth: f64,
    pub bar_t: f64,
    pub bar_pitch: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StairRec {
    pub generation: f64,
    pub rule: String,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub dir: f64,
    pub rise: f64,
    pub run: f64,
    pub width: f64,
    pub tread_type: String,
    pub stringer: String,
    pub material: String,
    pub tread: Tread,
    pub fix: String,
    pub landings: f64,
    pub landing_depth: f64,
    pub end_cuts: String,
    pub post_base: bool,
    pub base_t: f64,
    pub anchor: f64,
    pub landing_posts: bool,
    pub post_section: String,
    pub cross_section: String,
    pub rails: String,
    pub rail_top: f64,
    pub rail_section: String,
    pub post_section2: String,
    pub post_spacing: f64,
    pub infill: String,
    pub baluster_bar: String,
    pub baluster_gap: f64,
}

fn num_of(v: Option<&J>, lo: f64, hi: f64, d: f64) -> Option<f64> {
    let n = match v {
        None | Some(J::Null) => d,
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => s.trim().parse::<f64>().unwrap_or(f64::NAN),
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        _ => f64::NAN,
    };
    if n.is_finite() && n >= lo && n <= hi { Some(n) } else { None }
}

fn str_of(v: Option<&J>, d: &str, n: usize) -> String {
    let s = match v {
        None | Some(J::Null) => d.to_string(),
        Some(J::String(s)) => s.clone(),
        Some(other) => other.to_string(),
    };
    let cleaned: String = s.chars().filter(|c| !((*c as u32) <= 0x1f)).collect();
    let t = cleaned.trim();
    let cut: String = t.chars().take(n).collect();
    if cut.is_empty() { d.to_string() } else { cut }
}

fn truthy(v: &J) -> bool {
    match v {
        J::Null => false,
        J::Bool(b) => *b,
        J::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        J::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `defaults(ruleId)`: the usual choices for a rule set.
pub fn defaults(rule_id: &str) -> StairRec {
    let ru = rule(rule_id);
    let hr = if let Some(t) = &ru.top_rail_as_handrail {
        (t.min.unwrap_or(0.0) + t.max.unwrap_or(0.0)) / 2.0
    } else if let Some(h) = &ru.handrail {
        (h.min.unwrap_or(0.0) + h.max.unwrap_or(0.0)) / 2.0
    } else {
        900.0
    };
    StairRec {
        generation: 1.0,
        rule: ru.id.to_string(),
        x: 0.0,
        y: 0.0,
        z: 0.0,
        dir: 0.0,
        rise: 3000.0,
        run: 0.0,
        width: 1000.0,
        tread_type: "folded".into(),
        stringer: "C10x15.3".into(),
        material: "A36".into(),
        tread: Tread { t: 4.0, nosing: 25.0, fold: 40.0, bolt: 12.0, bar_depth: 25.0, bar_t: 5.0, bar_pitch: 30.0 },
        fix: "auto".into(),
        end_cuts: "floor".into(),
        post_base: true,
        base_t: 12.0,
        anchor: 16.0,
        landings: -1.0,
        landing_depth: 0.0,
        landing_posts: true,
        post_section: "HSS4x4x1/4".into(),
        cross_section: "L3x3x1/4".into(),
        rails: "both".into(),
        rail_top: hr.round(),
        rail_section: "Pipe1-1/2STD".into(),
        post_section2: "PL25x25".into(),
        post_spacing: 1200.0,
        infill: "balusters".into(),
        baluster_bar: "PL16x16".into(),
        baluster_gap: ru.opening.map(|o| o.min(100.0)).unwrap_or(100.0),
    }
}

/// `clean(rec)`: a stored/pasted stair, every field checked, missing ones from the defaults; None when a number is out of
/// range (untrusted input).
pub fn clean(rec: &J) -> Option<StairRec> {
    if !rec.is_object() {
        return None;
    }
    let rule_in = rec.get("rule").and_then(J::as_str).unwrap_or(DEFAULT_RULE);
    let rule_id = if rules().iter().any(|r| r.id == rule_in) { rule_in } else { DEFAULT_RULE };
    let d = defaults(rule_id);
    let tr = rec.get("tread");
    let dt = d.tread;
    let tget = |k: &str| tr.and_then(|o| o.get(k));
    let out = StairRec {
        generation: 1.0,
        rule: d.rule.clone(),
        x: num_of(rec.get("x"), -1e7, 1e7, 0.0)?,
        y: num_of(rec.get("y"), -1e7, 1e7, 0.0)?,
        z: num_of(rec.get("z"), -1e7, 1e7, 0.0)?,
        dir: num_of(rec.get("dir"), -3600.0, 3600.0, d.dir)?,
        rise: num_of(rec.get("rise"), 600.0, 12000.0, d.rise)?,
        run: num_of(rec.get("run"), 0.0, 40000.0, d.run)?,
        width: num_of(rec.get("width"), 400.0, 5000.0, d.width)?,
        tread_type: rec.get("treadType").and_then(J::as_str).filter(|s| TREAD_TYPES.contains(s)).unwrap_or(&d.tread_type).to_string(),
        stringer: str_of(rec.get("stringer"), &d.stringer, 40),
        material: str_of(rec.get("material"), &d.material, 30),
        tread: Tread {
            t: num_of(tget("t"), 2.0, 25.0, dt.t)?,
            nosing: num_of(tget("nosing"), 0.0, 100.0, dt.nosing)?,
            fold: num_of(tget("fold"), 20.0, 100.0, dt.fold)?,
            bolt: num_of(tget("bolt"), 6.0, 24.0, dt.bolt)?,
            bar_depth: num_of(tget("barDepth"), 15.0, 80.0, dt.bar_depth)?,
            bar_t: num_of(tget("barT"), 2.0, 12.0, dt.bar_t)?,
            bar_pitch: num_of(tget("barPitch"), 15.0, 80.0, dt.bar_pitch)?,
        },
        fix: rec.get("fix").and_then(J::as_str).filter(|s| ["auto", "weld", "bolt"].contains(s)).unwrap_or(&d.fix).to_string(),
        landings: num_of(rec.get("landings"), -1.0, 4.0, d.landings)?,
        landing_depth: num_of(rec.get("landingDepth"), 0.0, 5000.0, d.landing_depth)?,
        end_cuts: if rec.get("endCuts").and_then(J::as_str) == Some("floor") { "floor".into() } else { "square".into() },
        post_base: match rec.get("postBase") {
            None => false,
            Some(v) => truthy(v),
        },
        base_t: num_of(rec.get("baseT"), 6.0, 40.0, d.base_t)?,
        anchor: num_of(rec.get("anchor"), 8.0, 36.0, d.anchor)?,
        landing_posts: match rec.get("landingPosts") {
            None => d.landing_posts,
            Some(v) => truthy(v),
        },
        post_section: str_of(rec.get("postSection"), &d.post_section, 40),
        cross_section: str_of(rec.get("crossSection"), &d.cross_section, 40),
        rails: rec
            .get("rails")
            .and_then(J::as_str)
            .filter(|s| ["both", "left", "right", "none"].contains(s))
            .unwrap_or(&d.rails)
            .to_string(),
        rail_top: {
            let dr = if rec.get("rule").and_then(J::as_str).is_some_and(|r| rules().iter().any(|x| x.id == r)) {
                defaults(rule_id).rail_top
            } else {
                d.rail_top
            };
            num_of(rec.get("railTop"), 500.0, 1500.0, dr)?
        },
        rail_section: str_of(rec.get("railSection"), &d.rail_section, 40),
        post_section2: str_of(rec.get("postSection2"), &d.post_section2, 40),
        post_spacing: num_of(rec.get("postSpacing"), 400.0, 3000.0, d.post_spacing)?,
        infill: rec.get("infill").and_then(J::as_str).filter(|s| ["balusters", "none"].contains(s)).unwrap_or(&d.infill).to_string(),
        baluster_bar: str_of(rec.get("balusterBar"), &d.baluster_bar, 40),
        baluster_gap: num_of(rec.get("balusterGap"), 20.0, 600.0, d.baluster_gap)?,
    };
    let mut out = out;
    out.dir = ((out.dir % 360.0) + 360.0) % 360.0;
    Some(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Flight {
    pub risers: usize,
    pub treads: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StairProblem {
    pub code: &'static str,
    pub fills: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StairSolve {
    pub n: usize,
    pub flights: Vec<Flight>,
    pub riser: f64,
    pub going: f64,
    pub run: f64,
    pub pitch: f64,
    pub blondel: f64,
    pub landing_depth: f64,
    pub rule: String,
    pub problems: Vec<StairProblem>,
}

fn r1(v: f64) -> f64 {
    crate::js::round(v * 10.0) / 10.0
}
fn clampd(v: f64, lo: f64, hi: f64) -> f64 {
    hi.min(lo.max(v))
}

fn between(v: f64, rg: &Option<Range>) -> bool {
    match rg {
        None => true,
        Some(r) => r.min.map(|m| v >= m - 1e-6).unwrap_or(true) && r.max.map(|m| v <= m + 1e-6).unwrap_or(true),
    }
}
fn miss(v: f64, rg: &Option<Range>) -> f64 {
    match rg {
        None => 0.0,
        Some(r) => {
            if let Some(m) = r.min
                && v < m
            {
                return m - v;
            }
            if let Some(m) = r.max
                && v > m
            {
                return v - m;
            }
            0.0
        }
    }
}
fn miss_direct(v: f64, rg: &Range) -> f64 {
    miss(v, &Some(rg.clone()))
}

fn jnum(v: f64) -> J {
    if v.fract() == 0.0 && v.abs() < 9e15 {
        J::Number((v as i64).into())
    } else {
        J::Number(serde_json::Number::from_f64(v).unwrap_or_else(|| 0.into()))
    }
}
fn jopt(v: Option<f64>) -> J {
    v.map(jnum).unwrap_or(J::Null)
}

/// `solve(rec)`: the riser count/flights and going by the rule's shape limits (pure arithmetic).
pub fn solve(rec0: &J) -> StairSolve {
    let rec = clean(rec0).unwrap_or_else(|| defaults(DEFAULT_RULE));
    solve_rec(&rec)
}

/// The solver on a cleaned record (the builder calls it without a second clean round trip).
fn solve_rec(rec: &StairRec) -> StairSolve {
    let rec = rec.clone();
    let ru = rule(&rec.rule);
    let h = rec.rise;
    let w = rec.width;
    let mut problems: Vec<StairProblem> = Vec::new();
    let f = (if let Some(m) = ru.max_flight_rise { (h / m - 1e-9).ceil().max(1.0) } else { 1.0 }).max(if rec.landings >= 0.0 {
        rec.landings + 1.0
    } else {
        1.0
    }) as usize;
    let land_d = w.max(ru.landing_min).max(rec.landing_depth);
    let rmin = ru.riser.min.unwrap_or(100.0);
    let rmax = ru.riser.max.unwrap_or(300.0);
    let gmin = ru.going.min.unwrap_or(150.0);
    let gmax = ru.going.max.unwrap_or(600.0);
    let bl_lo = ru.blondel.as_ref().and_then(|b| b.min).unwrap_or(COMFORT_MIN);
    let bl_hi = ru.blondel.as_ref().and_then(|b| b.max).unwrap_or(COMFORT_MAX);
    let mut best: Option<(usize, f64, f64, f64, f64, f64, f64)> = None;
    let lo = ((2 * f) as f64).max((h / rmax - 1e-9).ceil());
    let hi = lo.max((h / rmin + 1e-9).floor());
    let mut n = lo as usize;
    while (n as f64) <= hi + 2.0 {
        let riser = h / n as f64;
        let treads = n - f;
        if treads >= 1 && n >= 1 {
            let going = if rec.run > 0.0 {
                (rec.run - (f as f64 - 1.0) * land_d) / treads as f64
            } else {
                clampd((bl_lo + bl_hi) / 2.0 - 2.0 * riser, gmin, gmax)
            };
            let pitch = riser.atan2(going) / R;
            let bl = 2.0 * riser + going;
            let pen = miss_direct(riser, &ru.riser) * 10.0
                + miss_direct(going, &ru.going) * 10.0
                + miss(bl, &ru.blondel.clone().or(Some(range(Some(COMFORT_MIN), Some(COMFORT_MAX)))))
                    * if ru.blondel.is_some() { 10.0 } else { 1.0 }
                + miss(pitch, &ru.pitch) * 20.0
                + (bl - (bl_lo + bl_hi) / 2.0).abs() * 0.01;
            if best.is_none() || pen < best.map(|b| b.5).unwrap_or(f64::INFINITY) - 1e-9 {
                best = Some((n, riser, going, pitch, bl, pen, treads as f64));
            }
        }
        n += 1;
    }
    let (nn, riser, going, pitch) = best.map(|b| (b.0, b.1, b.2, b.3)).unwrap_or((f * 2, h / (f * 2) as f64, gmin, 45.0));
    let mut flights: Vec<Flight> = Vec::new();
    for k in 0..f {
        let risers = nn / f + if k < nn % f { 1 } else { 0 };
        flights.push(Flight { risers, treads: risers.saturating_sub(1) });
    }
    let run = (nn - f) as f64 * going + (f as f64 - 1.0) * land_d;
    let bl = 2.0 * riser + going;
    let fills = |pairs: &[(&str, J)]| -> BTreeMap<String, J> { pairs.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect() };
    if !between(riser, &Some(ru.riser.clone())) {
        problems.push(StairProblem {
            code: "riser",
            fills: fills(&[("v", jnum(r1(riser))), ("min", jopt(ru.riser.min.map(r1))), ("max", jopt(ru.riser.max.map(r1)))]),
        });
    }
    if !between(going, &Some(ru.going.clone())) {
        problems.push(StairProblem {
            code: "going",
            fills: fills(&[("v", jnum(r1(going))), ("min", jopt(ru.going.min.map(r1))), ("max", jopt(ru.going.max.map(r1)))]),
        });
    }
    if let Some(b) = &ru.blondel {
        if !between(bl, &Some(b.clone())) {
            problems.push(StairProblem {
                code: "blondel",
                fills: fills(&[("v", jnum(r1(bl))), ("min", jopt(b.min.map(r1))), ("max", jopt(b.max.map(r1)))]),
            });
        }
    } else if !(COMFORT_MIN - 1e-6..=COMFORT_MAX + 1e-6).contains(&bl) {
        problems.push(StairProblem {
            code: "comfort",
            fills: fills(&[("v", jnum(r1(bl))), ("min", jnum(COMFORT_MIN)), ("max", jnum(COMFORT_MAX))]),
        });
    }
    if let Some(p) = &ru.pitch
        && !between(pitch, &Some(p.clone()))
    {
        problems.push(StairProblem {
            code: "pitch",
            fills: fills(&[("v", jnum(r1(pitch))), ("min", jopt(p.min.map(r1))), ("max", jopt(p.max.map(r1)))]),
        });
    }
    if let Some(mw) = ru.min_width
        && w < mw - 1e-6
    {
        problems.push(StairProblem { code: "width", fills: fills(&[("v", jnum(w)), ("min", jnum(r1(mw)))]) });
    }
    if let Some(mf) = ru.max_flight_rise
        && flights.iter().any(|fl| fl.risers as f64 * riser > mf + 1e-6)
    {
        problems.push(StairProblem { code: "flight", fills: fills(&[("max", jnum(r1(mf)))]) });
    }
    if rec.run > 0.0 && going <= 0.0 {
        problems.push(StairProblem { code: "run", fills: fills(&[("run", jnum(rec.run))]) });
    }
    StairSolve { n: nn, flights, riser, going, run, pitch, blondel: bl, landing_depth: land_d, rule: ru.id.to_string(), problems }
}

/// A host section table row: `profileOf(name)` of the steel stair generator. Millimetres, kilograms per metre.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Profile {
    pub kind: Option<String>,
    pub mass: Option<f64>,
    pub width: Option<f64>,
    pub depth: Option<f64>,
    pub t: Option<f64>,
    pub b: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hole {
    pub face: String,
    pub x: f64,
    pub y: f64,
    pub d: f64,
    pub tread: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    pub n: [f64; 3],
    pub p: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Planes {
    pub start: Plane,
    pub end: Plane,
}

/// One part of the stair as `build` emits it: linear steel (`stringer`), posts (`column`), plates (`plate`).
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub key: String,
    pub kind: String,
    pub group: String,
    pub role: String,
    pub profile_name: String,
    pub material: String,
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub rotation: f64,
    pub position: String,
    pub attach_to: Option<String>,
    pub holes: Vec<Hole>,
    pub planes: Option<Planes>,
    pub length: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Weld {
    pub between: [String; 2],
    pub size: f64,
    pub length: f64,
    pub r#where: String,
    pub bolted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AlongUp {
    pub along: f64,
    pub up: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StairFlightOut {
    pub n: usize,
    pub risers: usize,
    pub treads: usize,
    pub start: AlongUp,
    pub end: AlongUp,
    pub stringer: String,
    pub group: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StairLanding {
    pub n: usize,
    pub along: [f64; 2],
    pub up: f64,
    pub depth: f64,
    pub width: f64,
    pub group: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StairRail {
    pub key: String,
    pub side: String,
    pub flight: usize,
    pub posts: usize,
    pub balusters: usize,
    pub group: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StairStep {
    pub flight: usize,
    pub n: usize,
    pub front: f64,
    pub back: f64,
    pub top: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StairStats {
    pub risers: usize,
    pub tread_count: usize,
    pub flights: usize,
    pub landings: usize,
    pub riser: f64,
    pub going: f64,
    pub run: f64,
    pub pitch: f64,
    pub height: f64,
    pub width: f64,
    pub top_along: f64,
}

/// `build(rec, { profileOf })`: the solved stair as parts, welds, flights, landings, rails, steps and stats.
#[derive(Debug, Clone, PartialEq)]
pub struct StairBuild {
    pub n: usize,
    pub riser: f64,
    pub going: f64,
    pub run: f64,
    pub pitch: f64,
    pub blondel: f64,
    pub landing_depth: f64,
    pub rule: String,
    pub problems: Vec<StairProblem>,
    pub parts: Vec<Part>,
    pub welds: Vec<Weld>,
    pub flights: Vec<StairFlightOut>,
    pub landings: Vec<StairLanding>,
    pub rails: Vec<StairRail>,
    pub steps: Vec<StairStep>,
    pub stats: StairStats,
    pub rec: StairRec,
}

fn mk_part(key: &str, kind: &str, group: &str, role: &str, profile_name: &str, material: &str, start: [f64; 3], end: [f64; 3]) -> Part {
    Part {
        key: key.to_string(),
        kind: kind.to_string(),
        group: group.to_string(),
        role: role.to_string(),
        profile_name: profile_name.to_string(),
        material: material.to_string(),
        start,
        end,
        rotation: 0.0,
        position: "middle".into(),
        attach_to: None,
        holes: Vec::new(),
        planes: None,
        length: f64::NAN,
    }
}

fn p3(x0: f64, y0: f64, z0: f64, c: f64, sn: f64) -> impl Fn(f64, f64, f64) -> [f64; 3] {
    move |along: f64, across: f64, up: f64| [x0 + c * along - sn * across, y0 + sn * along + c * across, z0 + up]
}

fn num_fill(v: f64) -> J {
    jnum(v)
}

#[allow(clippy::too_many_lines)]
fn build_rec(rec0: &StairRec, profile_of: &dyn Fn(&str) -> Option<Profile>) -> StairBuild {
    let rec = rec0.clone();
    let so = solve_rec(&rec);
    let ru = rule(&rec.rule);
    let r = so.riser;
    let g = so.going;
    let tr = rec.tread;
    let mut problems: Vec<StairProblem> = so.problems.clone();
    let c = (rec.dir * R).cos();
    let sn = (rec.dir * R).sin();
    let x0 = rec.x;
    let y0 = rec.y;
    let z0 = rec.z;
    let p = p3(x0, y0, z0, c, sn);
    let sp = profile_of(&rec.stringer);
    if sp.is_none() {
        let mut fills = BTreeMap::new();
        fills.insert("name".to_string(), J::String(rec.stringer.clone()));
        problems.push(StairProblem { code: "stringer", fills });
    }
    let is_pl = sp.as_ref().and_then(|s| s.kind.as_deref()) == Some("PL");
    let sp_kind_c = sp.as_ref().and_then(|s| s.kind.as_deref()) == Some("C");
    let sw = match &sp {
        Some(s) => {
            if is_pl {
                s.t.unwrap_or(f64::NAN)
            } else {
                s.width.unwrap_or(f64::NAN)
            }
        }
        None => 100.0,
    };
    let sd = match &sp {
        Some(s) => {
            if is_pl {
                s.b.unwrap_or(f64::NAN)
            } else {
                s.depth.unwrap_or(f64::NAN)
            }
        }
        None => 250.0,
    };
    let k = r / g;
    let ang = k.atan();
    let cos_a = ang.cos();
    let sin_a = ang.sin();
    let drop = (sd / 2.0 - 50.0) / cos_a;
    if sd / 2.0 - 50.0 < tr.t + 10.0 {
        let mut fills = BTreeMap::new();
        fills.insert("name".to_string(), J::String(rec.stringer.clone()));
        problems.push(StairProblem { code: "shallow", fills });
    }
    let half = rec.width / 2.0 + sw / 2.0;
    let fix_bolt = rec.fix == "bolt" || (rec.fix == "auto" && rec.tread_type != "chequer");
    let depth = g + tr.nosing;
    let t_eff = if rec.tread_type == "grating" { crate::js::round((tr.bar_depth * tr.bar_t / tr.bar_pitch) * 100.0) / 100.0 } else { tr.t };
    let mut parts: Vec<Part> = Vec::new();
    let mut welds: Vec<Weld> = Vec::new();
    let mut steps: Vec<StairStep> = Vec::new();
    let role_tread = if rec.tread_type == "grating" {
        "Grating tread"
    } else if rec.tread_type == "folded" {
        "Folded tread"
    } else {
        "Chequer tread"
    };
    let mut s = 0.0;
    let mut z = 0.0;
    let mut flights_out: Vec<StairFlightOut> = Vec::new();
    let mut landings_out: Vec<StairLanding> = Vec::new();
    let nflights = so.flights.len();
    for (fi, fl) in so.flights.iter().enumerate() {
        let fk = format!("f{}", fi + 1);
        let asm = format!("flight{}", fi + 1);
        let nk = fl.risers as f64;
        let axis_z = |a: f64, s: f64, z: f64| z + k * (a - s + g) - drop;
        let a0 = s + drop / k - g;
        let a1 = s + (nk * r + drop) / k - g;
        let main_key = format!("{fk}stringerL");
        let mut str_idx: Vec<usize> = Vec::new();
        for (sk, sign, role) in [("stringerL", 1.0, "Stringer, left"), ("stringerR", -1.0, "Stringer, right")] {
            let cut_length = ((s + (nk - 1.0) * g) - a0) / cos_a + (sd / 2.0) * k + (sd / 2.0) / k;
            let planes = if rec.end_cuts == "floor" {
                Some(Planes {
                    start: Plane { n: [0.0, 0.0, -1.0], p: p(a0, sign * half, z) },
                    end: Plane { n: [c, sn, 0.0], p: p(s + (nk - 1.0) * g, sign * half, z + nk * r) },
                })
            } else {
                None
            };
            let rotation = if sp_kind_c {
                if sign > 0.0 { 180.0 } else { 0.0 }
            } else if is_pl {
                90.0
            } else {
                0.0
            };
            let st = p(a0, sign * half, axis_z(a0, s, z));
            let en = p(a1, sign * half, axis_z(a1, s, z));
            let len_v = if planes.is_some() { cut_length } else { crate::js::hypot3(a1 - a0, axis_z(a1, s, z) - axis_z(a0, s, z), 0.0) };
            let mut part = mk_part(&format!("{fk}{sk}"), "stringer", &asm, role, &rec.stringer, &rec.material, st, en);
            part.rotation = rotation;
            part.attach_to = if sk == "stringerL" { None } else { Some(main_key.clone()) };
            part.planes = planes;
            part.length = len_v;
            str_idx.push(parts.len());
            parts.push(part);
        }
        let li = str_idx[0];
        let ri = str_idx[1];
        for j in 1..=fl.treads {
            let jf = j as f64;
            let top = z + jf * r;
            let front = s + (jf - 1.0) * g - tr.nosing;
            let back = s + jf * g;
            let mid = front + depth / 2.0;
            steps.push(StairStep { flight: fi + 1, n: j, front, back, top });
            let key = format!("{fk}tread{j}");
            let mut tread = mk_part(
                &key,
                "plate",
                &asm,
                role_tread,
                &format!("PL{}x{}", crate::js::num_str(t_eff), crate::js::num_str(r1(depth))),
                &rec.material,
                p(mid, rec.width / 2.0, top - t_eff / 2.0),
                p(mid, -rec.width / 2.0, top - t_eff / 2.0),
            );
            tread.attach_to = Some(main_key.clone());
            parts.push(tread);
            if rec.tread_type == "folded" {
                let mut nosing = mk_part(
                    &format!("{key}n"),
                    "plate",
                    &asm,
                    "Tread nosing return",
                    &format!("PL{}x{}", crate::js::num_str(t_eff), crate::js::num_str(tr.fold)),
                    &rec.material,
                    p(front + t_eff / 2.0, rec.width / 2.0, top - t_eff - tr.fold / 2.0),
                    p(front + t_eff / 2.0, -rec.width / 2.0, top - t_eff - tr.fold / 2.0),
                );
                nosing.rotation = 90.0;
                nosing.attach_to = Some(key.clone());
                parts.push(nosing);
            }
            for sg in [format!("{fk}stringerL"), format!("{fk}stringerR")] {
                welds.push(Weld {
                    between: [sg, key.clone()],
                    size: 6.0_f64.min(tr.t),
                    length: if fix_bolt { 0.0 } else { 2.0 * depth },
                    r#where: "treads to stringers".into(),
                    bolted: fix_bolt,
                });
            }
            if fix_bolt {
                for f in [0.3, 0.7] {
                    let af = front + f * depth;
                    let zf = top - t_eff - tr.fold / 2.0;
                    for (idx, sign) in [(li, 1.0_f64), (ri, -1.0_f64)] {
                        let _ = sign;
                        let dx = af - a0;
                        let dz = zf - axis_z(a0, s, z);
                        let xloc = dx * cos_a + dz * sin_a;
                        let v = -dx * sin_a + dz * cos_a;
                        let y = if parts[idx].rotation == 180.0 { -v } else { v };
                        if y.abs() > sd / 2.0 - 15.0 {
                            let mut fills = BTreeMap::new();
                            fills.insert("part".to_string(), J::String(parts[idx].key.clone()));
                            fills.insert("tread".to_string(), jnum(j as f64));
                            problems.push(StairProblem { code: "hole-edge", fills });
                        }
                        parts[idx].holes.push(Hole { face: "web".into(), x: r1(xloc), y: r1(y), d: tr.bolt + 2.0, tread: Some(j) });
                    }
                }
            }
        }
        flights_out.push(StairFlightOut {
            n: fi + 1,
            risers: fl.risers,
            treads: fl.treads,
            start: AlongUp { along: s, up: z },
            end: AlongUp { along: s + (nk - 1.0) * g, up: z + nk * r },
            stringer: main_key,
            group: asm,
        });
        s += (nk - 1.0) * g;
        z += nk * r;
        if fi < nflights - 1 {
            let lk = format!("l{}", fi + 1);
            let lasm = format!("landing{}", fi + 1);
            let d_land = so.landing_depth;
            let top = z;
            let beam_z = top - t_eff - sd / 2.0;
            let w2 = rec.width / 2.0 + sw / 2.0;
            let lm = format!("{lk}beamL");
            for (bk, sign, role) in [("beamL", 1.0, "Landing beam, left"), ("beamR", -1.0, "Landing beam, right")] {
                let rotation = if sp_kind_c {
                    if sign > 0.0 { 180.0 } else { 0.0 }
                } else if is_pl {
                    90.0
                } else {
                    0.0
                };
                let mut part = mk_part(
                    &format!("{lk}{bk}"),
                    "stringer",
                    &lasm,
                    role,
                    &rec.stringer,
                    &rec.material,
                    p(s, sign * w2, beam_z),
                    p(s + d_land, sign * w2, beam_z),
                );
                part.rotation = rotation;
                part.attach_to = if bk == "beamL" { None } else { Some(lm.clone()) };
                parts.push(part);
            }
            let cs = profile_of(&rec.cross_section);
            let ch = match &cs {
                Some(x) => x.depth.filter(|d| *d != 0.0).unwrap_or(76.0),
                None => 76.0,
            };
            for (ck, along, role) in
                [("crossA", s + ch / 2.0, "Landing cross angle, near"), ("crossB", s + d_land - ch / 2.0, "Landing cross angle, far")]
            {
                let mut part = mk_part(
                    &format!("{lk}{ck}"),
                    "stringer",
                    &lasm,
                    role,
                    &rec.cross_section,
                    &rec.material,
                    p(along, rec.width / 2.0, top - t_eff - ch / 2.0),
                    p(along, -rec.width / 2.0, top - t_eff - ch / 2.0),
                );
                part.attach_to = Some(lm.clone());
                parts.push(part);
            }
            let mut cover = mk_part(
                &format!("{lk}cover"),
                "plate",
                &lasm,
                if rec.tread_type == "grating" { "Grating landing panel" } else { "Landing plate" },
                &format!("PL{}x{}", crate::js::num_str(t_eff), crate::js::num_str(r1(d_land))),
                &rec.material,
                p(s + d_land / 2.0, rec.width / 2.0, top - t_eff / 2.0),
                p(s + d_land / 2.0, -rec.width / 2.0, top - t_eff / 2.0),
            );
            cover.attach_to = Some(lm.clone());
            parts.push(cover);
            if rec.landing_posts {
                let ps = profile_of(&rec.post_section);
                let pw = match &ps {
                    Some(x) => x.width.filter(|d| *d != 0.0).unwrap_or(100.0),
                    None => 100.0,
                };
                for (pk, sign) in [("postL", 1.0_f64), ("postR", -1.0_f64)] {
                    let px = s + d_land - pw / 2.0 - 5.0;
                    let top2 = beam_z - sd / 2.0;
                    let bt = if rec.post_base { rec.base_t } else { 0.0 };
                    if top2 > bt + 100.0 {
                        let pkey = format!("{lk}{pk}");
                        let mut post = mk_part(
                            &pkey,
                            "column",
                            &lasm,
                            "Landing post",
                            &rec.post_section,
                            &rec.material,
                            p(px, sign * w2, bt),
                            p(px, sign * w2, top2),
                        );
                        post.attach_to = Some(lm.clone());
                        parts.push(post);
                        if rec.post_base {
                            let b_width = ((pw + 100.0) / 10.0).ceil() * 10.0;
                            let e = 30.0;
                            let hd = rec.anchor + 2.0;
                            let bkey = format!("{pkey}base");
                            let mut base = mk_part(
                                &bkey,
                                "plate",
                                &lasm,
                                "Post base plate",
                                &format!("PL{}x{}", crate::js::num_str(bt), crate::js::num_str(b_width)),
                                &rec.material,
                                p(px, sign * w2 + b_width / 2.0, bt / 2.0),
                                p(px, sign * w2 - b_width / 2.0, bt / 2.0),
                            );
                            base.attach_to = Some(pkey.clone());
                            for (hx, hy) in [(e, e), (e, b_width - e), (b_width - e, e), (b_width - e, b_width - e)] {
                                base.holes.push(Hole { face: "plate".into(), x: hx, y: hy - b_width / 2.0, d: hd, tread: None });
                            }
                            parts.push(base);
                            welds.push(Weld {
                                between: [pkey.clone(), bkey],
                                size: 6.0_f64.min(bt),
                                length: 4.0 * pw,
                                r#where: "post to base plate".into(),
                                bolted: false,
                            });
                        }
                    }
                }
            }
            landings_out.push(StairLanding { n: fi + 1, along: [s, s + d_land], up: top, depth: d_land, width: rec.width, group: lasm });
            s += d_land;
        }
    }
    let top_along = s;
    let mut rails: Vec<StairRail> = Vec::new();
    let sides: Vec<(&str, f64)> = match rec.rails.as_str() {
        "both" => vec![("L", 1.0), ("R", -1.0)],
        "left" => vec![("L", 1.0)],
        "right" => vec![("R", -1.0)],
        _ => Vec::new(),
    };
    let rp = profile_of(&rec.rail_section);
    let rod = match &rp {
        Some(x) => x.width.filter(|d| *d != 0.0).unwrap_or(48.3),
        None => 48.3,
    };
    if !sides.is_empty() {
        if rp.is_none() {
            let mut fills = BTreeMap::new();
            fills.insert("name".to_string(), J::String(rec.rail_section.clone()));
            problems.push(StairProblem { code: "rail-section", fills });
        }
        let bp = profile_of(&rec.baluster_bar);
        let bw = match &bp {
            Some(x) => x.width.filter(|d| *d != 0.0).unwrap_or(16.0),
            None => 16.0,
        };
        let pp = profile_of(&rec.post_section2);
        let _ppw = match &pp {
            Some(x) => x.width.filter(|d| *d != 0.0).unwrap_or(25.0),
            None => 25.0,
        };
        let hr = ru.top_rail_as_handrail.clone().or(ru.handrail.clone());
        match &hr {
            Some(h) => {
                let mn = h.min.unwrap_or(f64::NAN);
                let mx = h.max.unwrap_or(f64::NAN);
                if rec.rail_top < mn - 1e-6 || rec.rail_top > mx + 1e-6 {
                    let mut fills = BTreeMap::new();
                    fills.insert("v".to_string(), num_fill(rec.rail_top));
                    fills.insert("min".to_string(), num_fill(r1(mn)));
                    fills.insert("max".to_string(), num_fill(r1(mx)));
                    problems.push(StairProblem { code: "rail-height", fills });
                }
            }
            None => {
                let mut fills = BTreeMap::new();
                fills.insert("v".to_string(), num_fill(rec.rail_top));
                problems.push(StairProblem { code: "rail-unruled", fills });
            }
        }
        let across = rec.width / 2.0 + sw;
        for fl in &flights_out {
            for (side, sign) in &sides {
                let rk = format!("r{}{side}", fl.n);
                let asm = format!("rail{}{side}", fl.n);
                let a_start = fl.start.along;
                let z0f = fl.start.up;
                let a0f = a_start;
                let a_end = fl.end.along;
                let line_z = |a: f64| z0f + k * (a - a0f + g) + rec.rail_top - rod / 2.0;
                let edge_z = |a: f64| z0f + k * (a - a0f + g) + 50.0 / cos_a;
                let n_post = (((a_end - a_start) / cos_a) / rec.post_spacing).ceil() + 1.0;
                let n_post = (if n_post > 2.0 { n_post } else { 2.0 }) as usize;
                let rail_key = format!("{rk}rail");
                let mut rail = mk_part(
                    &rail_key,
                    "stringer",
                    &asm,
                    "Top rail",
                    &rec.rail_section,
                    &rec.material,
                    p(a_start, sign * across, line_z(a_start)),
                    p(a_end, sign * across, line_z(a_end)),
                );
                rail.rotation = 0.0;
                parts.push(rail);
                let mut posts = 0usize;
                for i in 0..n_post {
                    let a = a_start + (a_end - a_start) * (i as f64 / (n_post as f64 - 1.0));
                    let top = line_z(a) - rod / 2.0;
                    let bottom = edge_z(a);
                    let mut post = mk_part(
                        &format!("{rk}post{}", i + 1),
                        "column",
                        &asm,
                        "Rail post",
                        &rec.post_section2,
                        &rec.material,
                        p(a, sign * across, bottom),
                        p(a, sign * across, top),
                    );
                    post.attach_to = Some(rail_key.clone());
                    parts.push(post);
                    posts += 1;
                }
                let mut n_bal = 0usize;
                if rec.infill == "balusters" {
                    let total = a_end - a_start;
                    let per_along = rec.baluster_gap + bw;
                    let nb = ((total / per_along).ceil() - 1.0).max(0.0) as usize;
                    for i in 1..=nb {
                        let a = a_start + (total * i as f64) / (nb as f64 + 1.0);
                        let bottom = edge_z(a);
                        let top = line_z(a) - rod / 2.0;
                        let mut bal = mk_part(
                            &format!("{rk}bal{i}"),
                            "stringer",
                            &asm,
                            "Baluster",
                            &rec.baluster_bar,
                            &rec.material,
                            p(a, sign * across, bottom),
                            p(a, sign * across, top),
                        );
                        bal.attach_to = Some(rail_key.clone());
                        parts.push(bal);
                        n_bal += 1;
                    }
                    if let Some(opening) = ru.opening
                        && total / (nb as f64 + 1.0) - bw > opening + 1e-6
                    {
                        let mut fills = BTreeMap::new();
                        fills.insert("v".to_string(), num_fill(r1(total / (nb as f64 + 1.0) - bw)));
                        fills.insert("max".to_string(), num_fill(r1(opening)));
                        problems.push(StairProblem { code: "opening", fills });
                    }
                }
                rails.push(StairRail { key: rk, side: (*side).into(), flight: fl.n, posts, balusters: n_bal, group: asm });
            }
        }
        for ld in &landings_out {
            for (side, sign) in &sides {
                let rk = format!("rl{}{side}", ld.n);
                let asm = format!("rail-landing{}{side}", ld.n);
                let a0l = ld.along[0];
                let a1l = ld.along[1];
                let zt = ld.up + rec.rail_top - rod / 2.0;
                let rail_key = format!("{rk}rail");
                let mut rail = mk_part(
                    &rail_key,
                    "stringer",
                    &asm,
                    "Landing rail",
                    &rec.rail_section,
                    &rec.material,
                    p(a0l, sign * across, zt),
                    p(a1l, sign * across, zt),
                );
                rail.rotation = 0.0;
                parts.push(rail);
                let n_post = ((a1l - a0l) / rec.post_spacing).ceil() + 1.0;
                let n_post = (if n_post > 2.0 { n_post } else { 2.0 }) as usize;
                for i in 0..n_post {
                    let a = a0l + (a1l - a0l) * (i as f64 / (n_post as f64 - 1.0));
                    let mut post = mk_part(
                        &format!("{rk}post{}", i + 1),
                        "column",
                        &asm,
                        "Rail post",
                        &rec.post_section2,
                        &rec.material,
                        p(a, sign * across, ld.up),
                        p(a, sign * across, zt - rod / 2.0),
                    );
                    post.attach_to = Some(rail_key.clone());
                    parts.push(post);
                }
                if rec.infill == "balusters" {
                    let nb = (((a1l - a0l) / (rec.baluster_gap + bw)).ceil() - 1.0).max(0.0) as usize;
                    for i in 1..=nb {
                        let a = a0l + ((a1l - a0l) * i as f64) / (nb as f64 + 1.0);
                        let mut bal = mk_part(
                            &format!("{rk}bal{i}"),
                            "stringer",
                            &asm,
                            "Baluster",
                            &rec.baluster_bar,
                            &rec.material,
                            p(a, sign * across, ld.up),
                            p(a, sign * across, zt - rod / 2.0),
                        );
                        bal.attach_to = Some(rail_key.clone());
                        parts.push(bal);
                    }
                }
            }
        }
    }
    let stats = StairStats {
        risers: so.n,
        tread_count: so.n - so.flights.len(),
        flights: so.flights.len(),
        landings: landings_out.len(),
        riser: r,
        going: g,
        run: so.run,
        pitch: so.pitch,
        height: rec.rise,
        width: rec.width,
        top_along,
    };
    for part in &mut parts {
        if part.length.is_nan() {
            part.length = crate::js::hypot3(part.end[0] - part.start[0], part.end[1] - part.start[1], part.end[2] - part.start[2]);
        }
    }
    StairBuild {
        n: so.n,
        riser: r,
        going: g,
        run: so.run,
        pitch: so.pitch,
        blondel: so.blondel,
        landing_depth: so.landing_depth,
        rule: so.rule,
        problems,
        parts,
        welds,
        flights: flights_out,
        landings: landings_out,
        rails,
        steps,
        stats,
        rec,
    }
}

/// `build(rec, { profileOf })`: clean the record (or default it), then make the parts.
pub fn build(rec0: &J, profile_of: &dyn Fn(&str) -> Option<Profile>) -> StairBuild {
    let rec = clean(rec0).unwrap_or_else(|| defaults(DEFAULT_RULE));
    build_rec(&rec, profile_of)
}

/// `build` on an already checked record (the host's steelRecord gives one).
pub fn build_clean(rec: &StairRec, profile_of: &dyn Fn(&str) -> Option<Profile>) -> StairBuild {
    build_rec(rec, profile_of)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CutRow {
    pub item: usize,
    pub group: String,
    pub role: String,
    pub section: String,
    pub length: f64,
    pub qty: usize,
    pub unit_kg: f64,
    pub total_kg: f64,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CutList {
    pub rows: Vec<CutRow>,
    pub total_kg: f64,
    pub count: usize,
}

fn strip_group(g: &str) -> String {
    let chars: Vec<char> = g.chars().collect();
    let mut end = chars.len();
    let digit = |c: char| c.is_ascii_digit();
    if end > 0 && (chars[end - 1] == 'L' || chars[end - 1] == 'R') && end > 1 && digit(chars[end - 2]) {
        end -= 1;
    }
    let before = end;
    while end > 0 && digit(chars[end - 1]) {
        end -= 1;
    }
    if end == before { g.to_string() } else { chars[..end].iter().collect() }
}

fn mass_of(profile_of: &dyn Fn(&str) -> Option<Profile>, name: &str, length: f64) -> f64 {
    match profile_of(name).and_then(|p| p.mass) {
        Some(m) if m.is_finite() => (m * length) / 1000.0,
        _ => 0.0,
    }
}

/// `cutList(layout, { profileOf })`: one row per section and length with quantity and mass. Grating's mass is the
/// equal-weight plate, said in the note.
pub fn cut_list(layout: &StairBuild, profile_of: &dyn Fn(&str) -> Option<Profile>) -> CutList {
    let mut rows: Vec<CutRow> = Vec::new();
    let mut at: BTreeMap<String, usize> = BTreeMap::new();
    for p in &layout.parts {
        let length = r1(p.length);
        let g = strip_group(&p.group);
        let key = format!("{}|{}|{}|{}", p.profile_name, crate::js::num_str(length), g, p.role);
        let idx = match at.get(&key) {
            Some(i) => *i,
            None => {
                at.insert(key, rows.len());
                rows.push(CutRow {
                    item: 0,
                    group: g,
                    role: p.role.clone(),
                    section: p.profile_name.clone(),
                    length,
                    qty: 0,
                    unit_kg: 0.0,
                    total_kg: 0.0,
                    note: String::new(),
                });
                rows.len() - 1
            }
        };
        let row = &mut rows[idx];
        row.qty += 1;
        row.unit_kg = crate::js::round(mass_of(profile_of, &p.profile_name, length) * 100.0) / 100.0;
        if p.role.starts_with("Grating") {
            row.note =
                "equivalent solid plate of the bars (bearing bar depth x thickness / pitch); cross bars and banding not counted".into();
        }
    }
    rows.sort_by(|a, b| {
        crate::js::locale_cmp_plain(&a.group, &b.group)
            .then_with(|| crate::js::locale_cmp_plain(&a.role, &b.role))
            .then_with(|| crate::js::num_cmp(b.length, a.length))
    });
    for (i, r) in rows.iter_mut().enumerate() {
        r.item = i + 1;
        r.total_kg = crate::js::round(r.unit_kg * r.qty as f64 * 100.0) / 100.0;
    }
    let sum: f64 = rows.iter().map(|r| r.total_kg).sum();
    let count: usize = rows.iter().map(|r| r.qty).sum();
    CutList { rows, total_kg: crate::js::round(sum * 10.0) / 10.0, count }
}

fn csv_cell(v: &str) -> String {
    let safe = match v.chars().next() {
        Some(c) if matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r') => format!("'{v}"),
        _ => v.to_string(),
    };
    if safe.contains('"') || safe.contains(',') || safe.contains('\r') || safe.contains('\n') {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

/// `cutListCsv(list)`: the cut list as CSV text (head, a row each, a total line), cells formula-guarded.
pub fn cut_list_csv(list: &CutList) -> String {
    let head = ["Item", "Assembly", "Part", "Section", "Length mm", "Qty", "Each kg", "Total kg", "Note"];
    let mut lines: Vec<String> = Vec::new();
    lines.push(head.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
    for r in &list.rows {
        let cells = [
            crate::js::num_str(r.item as f64),
            r.group.clone(),
            r.role.clone(),
            r.section.clone(),
            crate::js::num_str(r.length),
            crate::js::num_str(r.qty as f64),
            crate::js::num_str(r.unit_kg),
            crate::js::num_str(r.total_kg),
            r.note.clone(),
        ];
        lines.push(cells.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
    }
    let total = ["", "", "", "", "", "", "Total", &crate::js::num_str(list.total_kg), ""];
    lines.push(total.iter().map(|c| csv_cell(c)).collect::<Vec<_>>().join(","));
    format!("{}\n", lines.join("\n"))
}

#[derive(Debug, Clone, PartialEq)]
pub struct GratingBar {
    pub depth: f64,
    pub t: f64,
    pub pitch: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TreadDetail {
    pub r#type: String,
    pub width: f64,
    pub depth: f64,
    pub t: f64,
    pub nosing: f64,
    pub fold: f64,
    pub bolted: bool,
    pub hole_d: f64,
    pub hole_at: [f64; 2],
    pub bar: Option<GratingBar>,
    pub count: usize,
}

/// `treadDetail(layout)`: what the tread's shop sheet draws (the treads are uniform).
pub fn tread_detail(layout: &StairBuild) -> TreadDetail {
    let rec = &layout.rec;
    let tr = rec.tread;
    let bolted = rec.fix == "bolt" || (rec.fix == "auto" && rec.tread_type != "chequer");
    let depth = layout.going + tr.nosing;
    let t = if rec.tread_type == "grating" { crate::js::round((tr.bar_depth * tr.bar_t / tr.bar_pitch) * 100.0) / 100.0 } else { tr.t };
    TreadDetail {
        r#type: rec.tread_type.clone(),
        width: rec.width,
        depth: r1(depth),
        t,
        nosing: tr.nosing,
        fold: if rec.tread_type == "folded" { tr.fold } else { 0.0 },
        bolted,
        hole_d: tr.bolt + 2.0,
        hole_at: [0.3, 0.7].map(|f| r1(f * depth)),
        bar: if rec.tread_type == "grating" { Some(GratingBar { depth: tr.bar_depth, t: tr.bar_t, pitch: tr.bar_pitch }) } else { None },
        count: layout.stats.tread_count,
    }
}

fn jnum2(v: f64) -> J {
    jnum(v)
}
fn jobj(pairs: Vec<(&str, J)>) -> J {
    let mut m = serde_json::Map::new();
    for (k, v) in pairs {
        m.insert(k.to_string(), v);
    }
    J::Object(m)
}
fn jarr(v: [f64; 3]) -> J {
    J::Array(vec![jnum2(v[0]), jnum2(v[1]), jnum2(v[2])])
}

/// `bimElement(layout)`: one stair element for a host (flights, landings, railings with their placement).
pub fn bim_element(layout: &StairBuild) -> J {
    let rec = &layout.rec;
    let c = (rec.dir * R).cos();
    let sn = (rec.dir * R).sin();
    let p = p3(rec.x, rec.y, rec.z, c, sn);
    let flights: Vec<J> = layout
        .flights
        .iter()
        .map(|f| {
            jobj(vec![
                ("n", jnum(f.n as f64)),
                ("risers", jnum(f.risers as f64)),
                ("treads", jnum(f.treads as f64)),
                ("from", jarr(p(f.start.along, 0.0, f.start.up))),
                ("to", jarr(p(f.end.along, 0.0, f.end.up))),
                ("width", jnum(rec.width)),
                ("riser", jnum(layout.riser)),
                ("going", jnum(layout.going)),
            ])
        })
        .collect();
    let landings: Vec<J> = layout
        .landings
        .iter()
        .map(|l| {
            jobj(vec![
                ("n", jnum(l.n as f64)),
                ("from", jarr(p(l.along[0], 0.0, l.up))),
                ("to", jarr(p(l.along[1], 0.0, l.up))),
                ("width", jnum(l.width)),
                ("depth", jnum(l.depth)),
            ])
        })
        .collect();
    let railings: Vec<J> = layout
        .rails
        .iter()
        .map(|r| {
            jobj(vec![
                ("key", J::String(r.key.clone())),
                ("side", J::String(r.side.clone())),
                ("flight", jnum(r.flight as f64)),
                ("height", jnum(rec.rail_top)),
                ("posts", jnum(r.posts as f64)),
                ("balusters", jnum(r.balusters as f64)),
            ])
        })
        .collect();
    jobj(vec![
        ("kind", J::String("stair".into())),
        ("material", J::String(rec.material.clone())),
        ("predefined", J::String("STRAIGHT_RUN_STAIR".into())),
        ("origin", jarr([rec.x, rec.y, rec.z])),
        ("dir", jnum(rec.dir)),
        ("height", jnum(rec.rise)),
        ("width", jnum(rec.width)),
        ("riser", jnum(layout.riser)),
        ("going", jnum(layout.going)),
        ("rule", J::String(layout.rule.clone())),
        ("flights", J::Array(flights)),
        ("landings", J::Array(landings)),
        ("railings", J::Array(railings)),
        ("mass", J::Null),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    #[test]
    fn steel_stair_defaults_clean_and_solve() {
        let d = defaults(DEFAULT_RULE);
        assert_eq!(
            (d.generation, d.rule.as_str(), d.rise, d.width, d.rail_top, d.baluster_gap),
            (1.0, "us-ibc-2021", 3000.0, 1000.0, 914.0, 100.0)
        );
        assert_eq!((d.tread.t, d.tread.nosing, d.tread.fold, d.tread.bolt), (4.0, 25.0, 40.0, 12.0));
        assert_eq!(
            (d.post_section.as_str(), d.cross_section.as_str(), d.rail_section.as_str(), d.infill.as_str()),
            ("HSS4x4x1/4", "L3x3x1/4", "Pipe1-1/2STD", "balusters")
        );
        let dosha = defaults("us-osha-1910");
        assert_eq!((dosha.rail_top, dosha.baluster_gap, dosha.rule.as_str()), (940.0, 100.0, "us-osha-1910"));
        assert_eq!(rule("nope").id, "us-ibc-2021");
        assert_eq!(rule("uk-adk-2013-utility").riser.max, Some(190.0));
        assert_eq!(TREAD_TYPES, ["chequer", "grating", "folded"]);

        let c = clean(&json!({"rule":"uk-adk-2013-general","rise":3000,"width":1000,"dir":370})).unwrap();
        assert_eq!(
            (c.rule.as_str(), c.dir, c.end_cuts.as_str(), c.post_base, c.rail_top, c.baluster_gap),
            ("uk-adk-2013-general", 10.0, "square", false, 900.0, 100.0)
        );
        assert_eq!((c.x, c.y, c.z, c.rise, c.width), (0.0, 0.0, 0.0, 3000.0, 1000.0));
        assert!(clean(&json!({"rise":100})).is_none());
        assert!(clean(&json!(null)).is_none());
        assert_eq!(clean(&json!({})).unwrap().rule, "us-ibc-2021");

        let s = solve(&json!({"rise":3000,"width":1000}));
        assert_eq!((s.n, s.flights.len(), s.flights[0].risers, s.flights[0].treads), (18, 1, 18, 17));
        close(s.riser, 166.66666666666666);
        close(s.going, 291.6666666666667);
        close(s.run, 4958.333333333334);
        close(s.pitch, 29.74488129694222);
        close(s.blondel, 625.0);
        close(s.landing_depth, 1000.0);
        assert!(s.problems.is_empty());
        let s = solve(&json!({"rule":"us-osha-1910","rise":3000,"width":1000}));
        assert_eq!((s.n, s.flights[0].risers), (16, 16));
        close(s.riser, 187.5);
        close(s.going, 250.0);
        close(s.run, 3750.0);
        close(s.pitch, 36.86989764584402);
        assert!(s.problems.is_empty());
        let s = solve(&json!({"rule":"uk-adk-2013-general","rise":3000,"width":1000,"run":4200}));
        assert_eq!(s.n, 18);
        close(s.going, 247.05882352941177);
        close(s.run, 4200.0);
        close(s.blondel, 580.3921568627451);
        assert_eq!(s.problems[0].code, "going");
        assert_eq!(s.problems[0].fills.get("v"), Some(&jnum(247.1)));
        assert_eq!(s.problems[0].fills.get("min"), Some(&jnum(250.0)));
        let s = solve(&json!({"rule":"us-osha-1910","rise":3000,"width":400}));
        assert_eq!(s.n, 16);
        close(s.landing_depth, 762.0);
        assert_eq!(s.problems[0].code, "width");
        assert_eq!(s.problems[0].fills.get("v"), Some(&jnum(400.0)));
    }

    /// The JS test's section table stand-in: AISC / DetailCraft mass per metre, millimetres; `PL<A>x<B>` plates.
    fn test_profile(name: &str) -> Option<Profile> {
        let fixed = |kind: &str, mass: f64, width: f64, depth: f64| Profile {
            kind: Some(kind.into()),
            mass: Some(mass),
            width: Some(width),
            depth: Some(depth),
            t: None,
            b: None,
        };
        match name {
            "C10x15.3" => Some(fixed("C", 22.768908282, 66.04, 254.0)),
            "L3x3x1/4" => Some(fixed("L", 7.292003306, 76.2, 76.2)),
            "HSS4x4x1/4" => Some(fixed("RHS", 18.1704817074, 101.6, 101.6)),
            "Pipe1-1/2STD" => Some(fixed("CHS", 4.0478059168, 48.26, 48.26)),
            "PL25x25" => Some(Profile {
                kind: Some("PL".into()),
                mass: Some(0.025 * 0.025 * 7850.0),
                width: Some(25.0),
                depth: Some(25.0),
                t: Some(25.0),
                b: Some(25.0),
            }),
            "PL16x16" => Some(Profile {
                kind: Some("PL".into()),
                mass: Some(0.016 * 0.016 * 7850.0),
                width: Some(16.0),
                depth: Some(16.0),
                t: Some(16.0),
                b: Some(16.0),
            }),
            _ => {
                let rest = name.strip_prefix("PL")?;
                let (t, b) = rest.split_once('x')?;
                let t: f64 = t.parse().ok()?;
                let b: f64 = b.parse().ok()?;
                Some(Profile {
                    kind: Some("PL".into()),
                    mass: Some((t / 1000.0) * (b / 1000.0) * 7850.0),
                    width: Some(b),
                    depth: Some(t),
                    t: Some(t),
                    b: Some(b),
                })
            }
        }
    }

    fn part<'a>(b: &'a StairBuild, key: &str) -> &'a Part {
        b.parts.iter().find(|p| p.key == key).unwrap_or_else(|| panic!("no part {key}"))
    }

    fn problem_code<'a>(b: &'a StairBuild, code: &str) -> Option<&'a StairProblem> {
        b.problems.iter().find(|p| p.code == code)
    }

    /// A record as the JS tests build it: `{ ...defaults(rule), ...over }` with a shallow tread merge.
    fn rec_of(rule_id: &str, over: J) -> J {
        let d = defaults(rule_id);
        let tread = serde_json::json!({
            "t": d.tread.t, "nosing": d.tread.nosing, "fold": d.tread.fold, "bolt": d.tread.bolt,
            "barDepth": d.tread.bar_depth, "barT": d.tread.bar_t, "barPitch": d.tread.bar_pitch,
        });
        let mut base = serde_json::json!({
            "gen": 1, "rule": d.rule, "dir": d.dir, "rise": d.rise, "run": d.run, "width": d.width,
            "treadType": d.tread_type, "stringer": d.stringer, "material": d.material, "tread": tread,
            "fix": d.fix, "endCuts": d.end_cuts, "postBase": d.post_base, "baseT": d.base_t, "anchor": d.anchor,
            "landings": d.landings, "landingDepth": d.landing_depth, "landingPosts": d.landing_posts,
            "postSection": d.post_section, "crossSection": d.cross_section, "rails": d.rails, "railTop": d.rail_top,
            "railSection": d.rail_section, "postSection2": d.post_section2, "postSpacing": d.post_spacing,
            "infill": d.infill, "balusterBar": d.baluster_bar, "balusterGap": d.baluster_gap,
        });
        if let (Some(b), Some(o)) = (base.as_object_mut(), over.as_object()) {
            for (k, v) in o {
                if k == "tread"
                    && let (Some(bt), Some(ot)) = (b.get_mut("tread").and_then(J::as_object_mut), v.as_object())
                {
                    for (tk, tv) in ot {
                        bt.insert(tk.clone(), tv.clone());
                    }
                    continue;
                }
                b.insert(k.clone(), v.clone());
            }
        }
        base
    }

    #[test]
    fn steel_stair_build_and_cut_list() {
        let prof = test_profile;
        // IBC 3000, folded treads, rails both sides, dir 90 at (100, 200, 50): the JS test's main case.
        let b = build(&rec_of("us-ibc-2021", json!({"rise":3000,"run":0,"width":1000,"x":100,"y":200,"z":50,"dir":90})), &prof);
        assert_eq!((b.n, b.flights.len(), b.landings.len(), b.rails.len()), (18, 1, 0, 2));
        close(b.riser, 166.66666666666666);
        close(b.going, 291.6666666666667);
        close(b.run, 4958.333333333334);
        close(b.pitch, 29.74488129694222);
        close(b.blondel, 625.0);
        close(b.landing_depth, 1000.0);
        assert_eq!(b.rule, "us-ibc-2021");
        assert_eq!((b.parts.len(), b.welds.len(), b.steps.len()), (134, 34, 17));
        assert!(b.problems.is_empty());
        // stringers: 18 pitch-line steps long, axis 50 mm below the nosing line; left rotated 180 deg (C channel)
        let sl = part(&b, "f1stringerL");
        close(sl.start[0], -433.02);
        close(sl.start[1], 63.53179498808044);
        close(sl.start[2], 50.0);
        close(sl.end[1], 5313.53179498808);
        close(sl.end[2], 3050.0);
        close(sl.length, 6162.7647397953415);
        assert_eq!(
            (sl.kind.as_str(), sl.role.as_str(), sl.group.as_str(), sl.profile_name.as_str(), sl.material.as_str()),
            ("stringer", "Stringer, left", "flight1", "C10x15.3", "A36")
        );
        assert_eq!((sl.rotation, sl.attach_to.clone()), (180.0, None));
        let sr = part(&b, "f1stringerR");
        close(sr.start[0], 633.02);
        close(sr.end[0], 633.02);
        assert_eq!((sr.rotation, sr.attach_to.as_deref()), (0.0, Some("f1stringerL")));
        // bolted folded treads: two holes per tread on each stringer web, 0.3 and 0.7 of the depth, bolt + 2
        assert_eq!((sl.holes.len(), sr.holes.len()), (34, 34));
        let h0 = &sl.holes[0];
        assert_eq!((h0.face.as_str(), h0.x, h0.y, h0.d, h0.tread), ("web", 250.0, -21.4, 14.0, Some(1)));
        let h2 = &sl.holes[2];
        assert_eq!((h2.x, h2.y, h2.tread), (586.0, -21.4, Some(2)));
        let hl = &sl.holes[33];
        assert_eq!((hl.x, hl.y, hl.tread), (5734.9, 41.4, Some(17)));
        // treads: a folded pan plus its nosing return, 17 of each; PL4x316.7 (going + nosing)
        assert_eq!(b.parts.iter().filter(|p| p.key.starts_with("f1tread") && !p.key.ends_with('n')).count(), 17);
        assert_eq!(b.parts.iter().filter(|p| p.key.starts_with("f1tread") && p.key.ends_with('n')).count(), 17);
        let t1 = part(&b, "f1tread1");
        assert_eq!(
            (t1.kind.as_str(), t1.role.as_str(), t1.profile_name.as_str(), t1.attach_to.as_deref()),
            ("plate", "Folded tread", "PL4x316.7", Some("f1stringerL"))
        );
        close(t1.start[0], -400.0);
        close(t1.start[1], 333.3333333333334);
        close(t1.start[2], 214.66666666666666);
        close(t1.length, 1000.0);
        let n1 = part(&b, "f1tread1n");
        assert_eq!(
            (n1.role.as_str(), n1.profile_name.as_str(), n1.rotation, n1.attach_to.as_deref()),
            ("Tread nosing return", "PL4x40", 90.0, Some("f1tread1"))
        );
        close(n1.start[1], 177.0);
        close(n1.start[2], 192.66666666666666);
        close(part(&b, "f1tread17").start[1], 5000.0);
        close(part(&b, "f1tread17").start[2], 2881.333333333333);
        // welds: bolted folded treads, size min(6, t) = 4, no weld length
        let w0 = &b.welds[0];
        assert_eq!(w0.between, ["f1stringerL".to_string(), "f1tread1".to_string()]);
        assert_eq!((w0.size, w0.length, w0.r#where.as_str(), w0.bolted), (4.0, 0.0, "treads to stringers", true));
        assert_eq!(b.welds.iter().filter(|w| w.bolted).count(), 34);
        // rail: nosing line + 914 - half the pipe; 6 posts and 42 balusters each side
        let rl = part(&b, "r1Lrail");
        assert_eq!((rl.role.as_str(), rl.profile_name.as_str()), ("Top rail", "Pipe1-1/2STD"));
        close(rl.start[0], -466.04);
        close(rl.start[2], 1106.5366666666666);
        close(rl.end[1], 5158.333333333334);
        close(rl.end[2], 3939.8700000000003);
        close(rl.length, 5710.7659050448065);
        assert_eq!(
            (
                b.rails[0].key.as_str(),
                b.rails[0].side.as_str(),
                b.rails[0].flight,
                b.rails[0].posts,
                b.rails[0].balusters,
                b.rails[0].group.as_str()
            ),
            ("r1L", "L", 1, 6, 42, "rail1L")
        );
        assert_eq!((b.rails[1].key.as_str(), b.rails[1].posts, b.rails[1].balusters), ("r1R", 6, 42));
        let p1 = part(&b, "r1Lpost1");
        assert_eq!((p1.kind.as_str(), p1.role.as_str(), p1.attach_to.as_deref()), ("column", "Rail post", Some("r1Lrail")));
        close(p1.start[2], 274.2542220116563);
        close(p1.end[2], 1082.4066666666665);
        let bal1 = part(&b, "r1Lbal1");
        assert_eq!((bal1.role.as_str(), bal1.profile_name.as_str(), bal1.attach_to.as_deref()), ("Baluster", "PL16x16", Some("r1Lrail")));
        close(bal1.length, 808.15244465501);
        // steps, flights, stats
        assert_eq!((b.steps[0].flight, b.steps[0].n), (1, 1));
        close(b.steps[0].front, -25.0);
        close(b.steps[0].back, 291.6666666666667);
        close(b.steps[0].top, 166.66666666666666);
        close(b.steps[16].front, 4641.666666666667);
        assert_eq!(b.steps[16].n, 17);
        assert_eq!((b.flights[0].n, b.flights[0].risers, b.flights[0].treads), (1, 18, 17));
        close(b.flights[0].start.along, 0.0);
        close(b.flights[0].end.along, 4958.333333333334);
        close(b.flights[0].end.up, 3000.0);
        assert_eq!((b.flights[0].stringer.as_str(), b.flights[0].group.as_str()), ("f1stringerL", "flight1"));
        assert_eq!((b.stats.risers, b.stats.tread_count, b.stats.flights, b.stats.landings), (18, 17, 1, 0));
        close(b.stats.top_along, 4958.333333333334);
        close(b.stats.height, 3000.0);
        close(b.stats.width, 1000.0);
        // cut list: 7 rows, every part counted, masses from the section table
        let cl = cut_list(&b, &prof);
        assert_eq!((cl.rows.len(), cl.count), (7, 134));
        close(cl.total_kg, 701.0);
        let row = &cl.rows[0];
        assert_eq!(
            (row.item, row.group.as_str(), row.role.as_str(), row.section.as_str(), row.qty),
            (1, "flight", "Folded tread", "PL4x316.7", 17)
        );
        close(row.length, 1000.0);
        close(row.unit_kg, 9.94);
        close(row.total_kg, 168.98);
        let srow = cl.rows.iter().find(|r| r.section == "C10x15.3" && r.role == "Stringer, left").unwrap();
        assert_eq!((srow.item, srow.qty, srow.group.as_str()), (2, 1, "flight"));
        close(srow.length, 6162.8);
        close(srow.unit_kg, 140.32);
        close(srow.total_kg, 140.32);
        assert_eq!((cl.rows[4].role.as_str(), cl.rows[4].group.as_str(), cl.rows[4].qty), ("Baluster", "rail", 84));
        close(cl.rows[4].unit_kg, 1.62);
        assert_eq!((cl.rows[6].role.as_str(), cl.rows[6].section.as_str(), cl.rows[6].qty), ("Top rail", "Pipe1-1/2STD", 2));
        close(cl.rows[6].length, 5710.8);
        // CSV: head, a row each, a total, cells quoted and formula-guarded
        let csv = cut_list_csv(&cl);
        assert!(csv.starts_with("Item,Assembly,Part,Section,Length mm,Qty,Each kg,Total kg,Note\n"));
        assert_eq!(csv.lines().count(), 9);
        assert_eq!(csv.split('\n').nth(1), Some("1,flight,Folded tread,PL4x316.7,1000,17,9.94,168.98,"));
        assert_eq!(csv.split('\n').nth(2), Some("2,flight,\"Stringer, left\",C10x15.3,6162.8,1,140.32,140.32,"));
        assert_eq!(csv.split('\n').nth(8), Some(",,,,,,Total,701,"));
        assert_eq!(csv.split('\n').nth(9), Some(""));
        assert_eq!(csv_cell("=SUM(1)"), "'=SUM(1)");
        assert_eq!(csv_cell("-5"), "'-5");
        assert_eq!(csv_cell("a\"b,c"), "\"a\"\"b,c\"");
        // tread detail and the BIM element
        let td = tread_detail(&b);
        assert_eq!(
            (td.r#type.as_str(), td.width, td.nosing, td.fold, td.bolted, td.hole_d, td.count),
            ("folded", 1000.0, 25.0, 40.0, true, 14.0, 17)
        );
        close(td.depth, 316.7);
        close(td.t, 4.0);
        assert_eq!(td.hole_at, [95.0, 221.7]);
        assert!(td.bar.is_none());
        let el = bim_element(&b);
        assert_eq!(el["kind"], "stair");
        assert_eq!(el["material"], "A36");
        assert_eq!(el["predefined"], "STRAIGHT_RUN_STAIR");
        assert_eq!(el["origin"], json!([100, 200, 50]));
        assert_eq!((el["dir"].clone(), el["height"].clone(), el["width"].clone()), (json!(90), json!(3000), json!(1000)));
        assert_eq!(el["rule"], "us-ibc-2021");
        assert_eq!(el["mass"], J::Null);
        assert_eq!(el["flights"].as_array().unwrap().len(), 1);
        assert_eq!(el["flights"][0]["n"], json!(1));
        assert_eq!(el["flights"][0]["risers"], json!(18));
        assert_eq!(el["flights"][0]["treads"], json!(17));
        assert_eq!(el["flights"][0]["from"], json!([100, 200, 50]));
        close(el["flights"][0]["to"][1].as_f64().unwrap(), 5158.333333333334);
        close(el["flights"][0]["to"][2].as_f64().unwrap(), 3050.0);
        assert_eq!(el["flights"][0]["width"], json!(1000));
        assert_eq!(el["landings"], json!([]));
        assert_eq!(el["railings"].as_array().unwrap().len(), 2);
        assert_eq!(el["railings"][0], json!({"key":"r1L","side":"L","flight":1,"height":914,"posts":6,"balusters":42}));
    }

    #[test]
    fn steel_stair_landing_rails_and_end_cuts() {
        let prof = test_profile;
        // IBC 4000 > 12 ft flight limit: two flights and a landing, landing posts on base plates (the JS test's 0.11 case).
        let b = build(&rec_of("us-ibc-2021", json!({"rise":4000,"width":1100})), &prof);
        assert_eq!((b.flights.len(), b.landings.len(), b.rails.len()), (2, 1, 4));
        close(b.landing_depth, 1100.0);
        assert_eq!((b.stats.risers, b.stats.tread_count, b.stats.flights, b.stats.landings), (24, 22, 2, 1));
        close(b.stats.top_along, 7516.666666666668);
        let f1 = &b.flights[0];
        assert_eq!((f1.n, f1.risers, f1.treads), (1, 12, 11));
        close(f1.end.along, 3208.3333333333335);
        close(f1.end.up, 2000.0);
        let f2 = &b.flights[1];
        assert_eq!((f2.n, f2.risers, f2.treads), (2, 12, 11));
        close(f2.start.along, 4308.333333333334);
        close(f2.start.up, 2000.0);
        close(f2.end.along, 7516.666666666668);
        close(f2.end.up, 4000.0);
        assert_eq!((f2.stringer.as_str(), f2.group.as_str()), ("f2stringerL", "flight2"));
        let ld = &b.landings[0];
        assert_eq!((ld.n, ld.depth, ld.width, ld.group.as_str()), (1, 1100.0, 1100.0, "landing1"));
        close(ld.up, 2000.0);
        close(ld.along[0], 3208.3333333333335);
        close(ld.along[1], 4308.333333333334);
        for key in ["l1beamL", "l1beamR", "l1crossA", "l1crossB", "l1cover", "l1postL", "l1postR", "l1postLbase", "l1postRbase"] {
            assert!(b.parts.iter().any(|p| p.key == key), "missing {key}");
        }
        // landing frame: side beams, cross angles under a cover as deep as the stair is wide
        let beam = part(&b, "l1beamL");
        assert_eq!((beam.role.as_str(), beam.profile_name.as_str(), beam.rotation), ("Landing beam, left", "C10x15.3", 180.0));
        close(beam.start[2], 1869.0);
        close(beam.length, 1100.0);
        assert_eq!(beam.attach_to, None);
        assert_eq!(part(&b, "l1beamR").attach_to.as_deref(), Some("l1beamL"));
        let ca = part(&b, "l1crossA");
        assert_eq!(
            (ca.role.as_str(), ca.profile_name.as_str(), ca.attach_to.as_deref()),
            ("Landing cross angle, near", "L3x3x1/4", Some("l1beamL"))
        );
        close(ca.start[0], 3246.4333333333334);
        close(ca.start[2], 1957.9);
        let cover = part(&b, "l1cover");
        assert_eq!((cover.role.as_str(), cover.profile_name.as_str(), cover.kind.as_str()), ("Landing plate", "PL4x1100", "plate"));
        close(cover.start[0], 3758.3333333333335);
        close(cover.start[2], 1998.0);
        // post and its base plate: PL12x210 (101.6 + 100 rounded up to 10), four anchor holes 30 from the edges, 18 mm for a 16 anchor
        let post = part(&b, "l1postL");
        assert_eq!(
            (post.kind.as_str(), post.role.as_str(), post.profile_name.as_str(), post.attach_to.as_deref()),
            ("column", "Landing post", "HSS4x4x1/4", Some("l1beamL"))
        );
        close(post.start[0], 4252.533333333334);
        close(post.start[2], 12.0);
        close(post.end[2], 1742.0);
        close(post.length, 1730.0);
        let base = part(&b, "l1postLbase");
        assert_eq!(
            (base.kind.as_str(), base.role.as_str(), base.profile_name.as_str(), base.attach_to.as_deref()),
            ("plate", "Post base plate", "PL12x210", Some("l1postL"))
        );
        close(base.start[1], 688.02);
        close(base.end[1], 478.02);
        close(base.start[2], 6.0);
        let hs: Vec<(f64, f64, f64)> = base.holes.iter().map(|h| (h.x, h.y, h.d)).collect();
        assert_eq!(hs, vec![(30.0, -75.0, 18.0), (30.0, 75.0, 18.0), (180.0, -75.0, 18.0), (180.0, 75.0, 18.0)]);
        assert!(base.holes.iter().all(|h| h.face == "plate" && h.tread.is_none()));
        let bw: Vec<&Weld> = b.welds.iter().filter(|w| w.r#where == "post to base plate").collect();
        assert_eq!(bw.len(), 2);
        assert_eq!(bw[0].between, ["l1postL".to_string(), "l1postLbase".to_string()]);
        assert_eq!((bw[0].size, bw[0].bolted), (6.0, false));
        close(bw[0].length, 406.4);
        // end cuts: level at the floor (outward normal down) and plumb at the upper edge (normal along the climb)
        let st = part(&b, "f1stringerL");
        let pl = st.planes.as_ref().expect("floor end cuts");
        assert_eq!((pl.start.n, pl.end.n), ([0.0, 0.0, -1.0], [1.0, 0.0, 0.0]));
        close(pl.start.p[2], 0.0);
        close(pl.end.p[0], 3208.3333333333335);
        close(pl.end.p[2], 2000.0);
        close(st.length, 4147.200302720703);
        let f2s = part(&b, "f2stringerL");
        let pl2 = f2s.planes.as_ref().expect("floor end cuts");
        close(pl2.start.p[2], 2000.0);
        close(pl2.end.p[0], 7516.666666666668);
        close(pl2.end.p[2], 4000.0);
        close(f2s.length, 4147.200302720705);
        // endCuts square: no planes and the plain axis length
        let sq = build(&rec_of("us-ibc-2021", json!({"rise":4000,"width":1100,"endCuts":"square"})), &prof);
        let sqs = part(&sq, "f1stringerL");
        assert!(sqs.planes.is_none());
        close(sqs.length, 4031.1288741492754);
        // landing posts can be left off
        let off = build(&rec_of("us-ibc-2021", json!({"rise":4000,"width":1100,"landingPosts":false})), &prof);
        assert!(!off.parts.iter().any(|p| p.key.starts_with("l1post")));
        // a stair stored before 0.11 (no endCuts, no postBase): square ends, no base plates
        let old = build(&rec_of("us-ibc-2021", json!({"rise":4000,"width":1100,"endCuts":null,"postBase":null})), &prof);
        assert!(part(&old, "f1stringerL").planes.is_none());
        assert!(!old.parts.iter().any(|p| p.key.ends_with("base")));
        assert!(old.parts.iter().any(|p| p.key == "l1postL"));
        // rails on both flights, both sides, and round the landing
        let keys: Vec<&str> = b.rails.iter().map(|r| r.key.as_str()).collect();
        assert_eq!(keys, ["r1L", "r1R", "r2L", "r2R"]);
        assert!(b.rails.iter().all(|r| r.posts == 5 && r.balusters == 27));
        let rl = part(&b, "rl1Lrail");
        assert_eq!((rl.role.as_str(), rl.group.as_str()), ("Landing rail", "rail-landing1L"));
        assert!(b.parts.iter().any(|p| p.key.starts_with("rl1Lpost")));
        assert!(b.parts.iter().any(|p| p.key.starts_with("rl1Lbal")));
        // tread detail follows the whole stair
        let td = tread_detail(&b);
        assert_eq!((td.width, td.t, td.bolted, td.count), (1100.0, 4.0, true, 22));
        close(td.depth, 316.7);
    }

    #[test]
    fn steel_stair_build_rule_checks_and_tread_types() {
        let prof = test_profile;
        // chequer: welded plates, no returns, no holes, welds listed with their length
        let bc = build(&rec_of("us-ibc-2021", json!({"treadType":"chequer","rise":3000,"tread":{"t":6}})), &prof);
        assert_eq!(bc.parts.len(), 117);
        assert_eq!(bc.parts.iter().filter(|p| p.key.starts_with("f1tread") && !p.key.ends_with('n')).count(), 17);
        assert!(!bc.parts.iter().any(|p| p.key.ends_with('n')));
        assert_eq!(part(&bc, "f1stringerL").holes.len(), 0);
        assert_eq!(bc.welds.len(), 34);
        assert!(bc.welds.iter().all(|w| !w.bolted && w.length > 0.0));
        let w0 = &bc.welds[0];
        assert_eq!((w0.between[0].as_str(), w0.size, w0.r#where.as_str()), ("f1stringerL", 6.0, "treads to stringers"));
        close(w0.length, 633.3333333333334);
        let cl = cut_list(&bc, &prof);
        let row = cl.rows.iter().find(|r| r.role == "Chequer tread").unwrap();
        assert_eq!((row.qty, row.section.as_str()), (17, "PL6x316.7"));
        close(row.unit_kg, 14.92);
        close(row.total_kg, 253.64);
        let tdc = tread_detail(&bc);
        assert_eq!((tdc.r#type.as_str(), tdc.t, tdc.fold, tdc.bolted), ("chequer", 6.0, 0.0, false));
        // grating: the equal-weight plate 25 x 5 / 30 = 4.17 mm, said in the cut list note
        let bg = build(&rec_of("us-ibc-2021", json!({"treadType":"grating","rise":3000})), &prof);
        let tp = part(&bg, "f1tread1");
        assert_eq!((tp.profile_name.as_str(), tp.role.as_str()), ("PL4.17x316.7", "Grating tread"));
        let clg = cut_list(&bg, &prof);
        let row = clg.rows.iter().find(|r| r.section == "PL4.17x316.7").unwrap();
        assert_eq!(
            row.note,
            "equivalent solid plate of the bars (bearing bar depth x thickness / pitch); cross bars and banding not counted"
        );
        let tdg = tread_detail(&bg);
        assert_eq!((tdg.r#type.as_str(), tdg.t, tdg.fold), ("grating", 4.17, 0.0));
        let bar = tdg.bar.clone().unwrap();
        assert_eq!((bar.depth, bar.t, bar.pitch), (25.0, 5.0, 30.0));
        // rail rules: OSHA top rail as handrail at 1000 outside 36..38 in; the UK general rule has no value and says so
        let osha = build(&rec_of("us-osha-1910", json!({"rise":3000,"railTop":1000})), &prof);
        let p = problem_code(&osha, "rail-height").expect("rail-height");
        assert_eq!(p.fills.get("v"), Some(&json!(1000)));
        assert_eq!(p.fills.get("min"), Some(&json!(914.4)));
        assert_eq!(p.fills.get("max"), Some(&json!(965.2)));
        let uk = build(&rec_of("uk-adk-2013-general", json!({"rise":3000})), &prof);
        let p = problem_code(&uk, "rail-unruled").expect("rail-unruled");
        assert_eq!(p.fills.get("v"), Some(&json!(900)));
        // rails none: nothing rail-like built
        let none = build(&rec_of("us-ibc-2021", json!({"rails":"none"})), &prof);
        assert_eq!(none.rails.len(), 0);
        assert!(!none.parts.iter().any(|p| p.key.contains("rail") || p.key.contains("bal")));
        // an unknown stringer section is a problem; the stair still builds with the fallback size
        let missing = build(&rec_of("us-ibc-2021", json!({"stringer":"XYZ"})), &prof);
        let p = problem_code(&missing, "stringer").expect("stringer");
        assert_eq!(p.fills.get("name"), Some(&json!("XYZ")));
        assert_eq!(missing.parts.len(), 134);
        let ms = part(&missing, "f1stringerL");
        close(ms.start[0], -140.49933388606885);
        close(ms.end[2], 3000.0);
        close(ms.length, 6162.7647397953415);
    }
}
