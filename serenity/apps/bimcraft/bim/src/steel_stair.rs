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
    pub fills: BTreeMap<String, String>,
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
    (v * 10.0).round() / 10.0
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

/// `solve(rec)`: the riser count/flights and going by the rule's shape limits (pure arithmetic).
pub fn solve(rec0: &J) -> StairSolve {
    let rec = clean(rec0).unwrap_or_else(|| defaults(DEFAULT_RULE));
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
    let fill = |pairs: &[(&str, f64)]| -> BTreeMap<String, String> {
        pairs.iter().map(|(k, v)| ((*k).to_string(), if (*v).fract() == 0.0 { format!("{}", *v) } else { format!("{}", r1(*v)) })).collect()
    };
    if !between(riser, &Some(ru.riser.clone())) {
        let mut fl = BTreeMap::new();
        fl.insert("v".into(), format!("{}", r1(riser)));
        if let Some(m) = ru.riser.min {
            fl.insert("min".into(), format!("{}", r1(m)));
        }
        if let Some(m) = ru.riser.max {
            fl.insert("max".into(), format!("{}", r1(m)));
        }
        problems.push(StairProblem { code: "riser", fills: fl });
    }
    if !between(going, &Some(ru.going.clone())) {
        let mut fl = BTreeMap::new();
        fl.insert("v".into(), format!("{}", r1(going)));
        if let Some(m) = ru.going.min {
            fl.insert("min".into(), format!("{}", r1(m)));
        }
        if let Some(m) = ru.going.max {
            fl.insert("max".into(), format!("{}", r1(m)));
        }
        problems.push(StairProblem { code: "going", fills: fl });
    }
    if let Some(b) = &ru.blondel {
        if !between(bl, &Some(b.clone())) {
            let mut fl = BTreeMap::new();
            fl.insert("v".into(), format!("{}", r1(bl)));
            if let Some(m) = b.min {
                fl.insert("min".into(), format!("{}", r1(m)));
            }
            if let Some(m) = b.max {
                fl.insert("max".into(), format!("{}", r1(m)));
            }
            problems.push(StairProblem { code: "blondel", fills: fl });
        }
    } else if !(COMFORT_MIN - 1e-6..=COMFORT_MAX + 1e-6).contains(&bl) {
        problems.push(StairProblem { code: "comfort", fills: fill(&[("v", r1(bl)), ("min", COMFORT_MIN), ("max", COMFORT_MAX)]) });
    }
    if let Some(p) = &ru.pitch
        && !between(pitch, &Some(p.clone()))
    {
        let mut fl = BTreeMap::new();
        fl.insert("v".into(), format!("{}", r1(pitch)));
        if let Some(m) = p.min {
            fl.insert("min".into(), format!("{}", r1(m)));
        }
        if let Some(m) = p.max {
            fl.insert("max".into(), format!("{}", r1(m)));
        }
        problems.push(StairProblem { code: "pitch", fills: fl });
    }
    if let Some(mw) = ru.min_width
        && w < mw - 1e-6
    {
        problems.push(StairProblem { code: "width", fills: fill(&[("v", w), ("min", r1(mw))]) });
    }
    if let Some(mf) = ru.max_flight_rise
        && flights.iter().any(|fl| fl.risers as f64 * riser > mf + 1e-6)
    {
        problems.push(StairProblem { code: "flight", fills: fill(&[("max", r1(mf))]) });
    }
    if rec.run > 0.0 && going <= 0.0 {
        problems.push(StairProblem { code: "run", fills: fill(&[("run", rec.run)]) });
    }
    StairSolve { n: nn, flights, riser, going, run, pitch, blondel: bl, landing_depth: land_d, rule: ru.id.to_string(), problems }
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
        assert_eq!(s.problems[0].fills.get("v").map(String::as_str), Some("247.1"));
        assert_eq!(s.problems[0].fills.get("min").map(String::as_str), Some("250"));
        let s = solve(&json!({"rule":"us-osha-1910","rise":3000,"width":400}));
        assert_eq!(s.n, 16);
        close(s.landing_depth, 762.0);
        assert_eq!(s.problems[0].code, "width");
        assert_eq!(s.problems[0].fills.get("v").map(String::as_str), Some("400"));
    }
}
