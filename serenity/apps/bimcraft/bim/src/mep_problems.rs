//! The results of the MEP calculations as shared Problems (`app/mep/problems-mep.js`). DOM-free.
//!
//! Each builder takes a result (the flow engine's pipe and duct analyses, the photometry grid) and returns problems in
//! the shape `problems-bimcraft` uses: `{ code, severity, part, msg: { key, vars }, text, about: [{ kind, id, label }],
//! source: { name }, req, found, fixes }`. Source names: `bimcraft.mep.pipes`, `.ducts`, `.lighting`, `.sprinklers`
//! (kind 'engine'). `about` names runs by GlobalId (kind 'run' — the model's CadCraft runs are IfcElementAssembly), so an
//! acceptance survives reopening the file. Words: `text` is English; the language files carry `msg.key` later. Every
//! engine result that rests on a labelled default says so as a `note` (the example demand curve, the 0.8 light loss
//! factor, the duct fitting defaults).

use std::collections::BTreeMap;

use crate::js::round;
use crate::mep_calc_units::{mark, show, value};
use crate::mep_flow::{DuctAnalysis, DuctOpts, PipeAnalysis, PipeOpts};
use crate::mep_photometry::{GridResult, TargetCheck};

fn num_str(x: f64) -> String {
    crate::js::num_str(x)
}

fn f1(x: f64) -> f64 {
    if x.is_finite() { round(x * 10.0) / 10.0 } else { x }
}

fn f2(x: f64) -> f64 {
    if x.is_finite() { round(x * 100.0) / 100.0 } else { x }
}

/// A variable of a problem's `msg.vars`: a number or a string.
#[derive(Debug, Clone, PartialEq)]
pub enum PVal {
    N(f64),
    S(String),
}

/// What a problem is about: a run (kind 'run'), named by its GlobalId so an acceptance survives reopening the file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct About {
    pub kind: &'static str,
    pub id: String,
    pub label: Option<String>,
}

/// The requirement a problem compares against (`{ op, value, unit }`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MepReq {
    pub op: &'static str,
    pub value: f64,
    pub unit: String,
}

/// What was found (`{ value, unit }`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MepFound {
    pub value: f64,
    pub unit: String,
}

/// A fix a problem offers (`{ id, text, action, args }`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fix {
    pub id: &'static str,
    pub text: String,
    pub action: &'static str,
    pub args: BTreeMap<String, String>,
}

/// One problem of `problems-bimcraft`'s shape, as the MEP builders make it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MepProblem {
    pub code: String,
    pub severity: &'static str,
    pub part: String,
    /// `msg.key`: `'eg.' + code`
    pub msg_key: String,
    pub msg_vars: BTreeMap<String, PVal>,
    pub text: String,
    pub about: Vec<About>,
    /// `source.name`: `'bimcraft.mep.' + source`
    pub source: String,
    pub req: Option<MepReq>,
    pub found: Option<MepFound>,
    pub fixes: Vec<Fix>,
}

/// The optional parts of a problem (`extra` in the JS `P`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Extra {
    pub part: String,
    pub vars: BTreeMap<String, PVal>,
    pub about: Vec<About>,
    pub req: Option<MepReq>,
    pub found: Option<MepFound>,
    pub fixes: Vec<Fix>,
}

fn p(source: &str, code: &str, severity: &'static str, text: &str, x: Extra) -> MepProblem {
    MepProblem {
        code: code.to_string(),
        severity,
        part: x.part,
        msg_key: format!("eg.{code}"),
        msg_vars: x.vars,
        text: text.to_string(),
        about: x.about,
        source: format!("bimcraft.mep.{source}"),
        req: x.req,
        found: x.found,
        fixes: x.fixes,
    }
}

fn about_run(id: &str, label: &str) -> About {
    About { kind: "run", id: id.to_string(), label: if label.is_empty() { None } else { Some(label.to_string()) } }
}

fn item_label(label: &str, key: &str) -> String {
    if label.is_empty() { key.to_string() } else { label.to_string() }
}

/// `networkProblems(source, res, labelOf, guidOf)`: network faults shared by pipes, ducts and trays - a loop, runs not
/// joined to the source.
pub fn network_problems(
    source: &str,
    cycles: &[String],
    unreached: &[String],
    label_of: Option<&dyn Fn(&str) -> String>,
    guid_of: Option<&dyn Fn(&str) -> String>,
) -> Vec<MepProblem> {
    let lab = |id: &str| label_of.map(|f| f(id)).unwrap_or_else(|| id.to_string());
    let guid = |id: &str| guid_of.map(|f| f(id)).unwrap_or_else(|| id.to_string());
    let mut out: Vec<MepProblem> = Vec::new();
    let runs_of = |ids: &[String]| -> Vec<About> {
        let mut seen: Vec<String> = Vec::new();
        for id in ids {
            let r = id.split(':').next().unwrap_or("").to_string();
            if !seen.contains(&r) {
                seen.push(r);
            }
        }
        seen.iter().take(50).map(|r| about_run(&guid(r), &lab(r))).collect()
    };
    if !cycles.is_empty() {
        let n = cycles.len();
        let text = format!(
            "The network has {n} closed loop{}; the sizing follows one path to each end and ignores the loop.",
            if n > 1 { "s" } else { "" }
        );
        out.push(p(source, "net.loop", "warning", &text, Extra { part: "loop".into(), about: runs_of(cycles), ..Extra::default() }));
    }
    if !unreached.is_empty() {
        let n = unreached.len();
        let text = format!(
            "{} piece{} not joined to the source, so nothing flows through {}.",
            n,
            if n > 1 { "s are" } else { " is" },
            if n > 1 { "them" } else { "it" }
        );
        out.push(p(
            source,
            "net.unreached",
            "warning",
            &text,
            Extra { part: "unreached".into(), about: runs_of(unreached), ..Extra::default() },
        ));
    }
    out
}

fn spec(kind: &str, si: f64, imperial: bool) -> MepFound {
    MepFound { value: f2(value(kind, si, imperial)), unit: mark(kind, imperial).to_string() }
}

fn req_of(op: &'static str, kind: &str, si: f64, imperial: bool) -> MepReq {
    MepReq { op, value: f2(value(kind, si, imperial)), unit: mark(kind, imperial).to_string() }
}

/// `pipeProblems(res, { labelOf, guidOf, imperial })`: the pipe analysis as problems - a loop, runs not joined, a segment
/// over its velocity (or friction) limit with the size it needs, a size nothing keeps under the limit, a segment past
/// the demand curve's last point, a fixture not joined to the source, a fixture short of pressure, the example curve's
/// note.
pub fn pipe_problems(
    res: &PipeAnalysis,
    opts: &PipeOpts,
    label_of: Option<&dyn Fn(&str) -> String>,
    guid_of: Option<&dyn Fn(&str) -> String>,
    imperial: bool,
) -> Vec<MepProblem> {
    let lab = |id: &str| label_of.map(|f| f(id)).unwrap_or_else(|| id.to_string());
    let guid = |id: &str| guid_of.map(|f| f(id)).unwrap_or_else(|| id.to_string());
    let mut out = network_problems("pipes", &res.cycles, &res.unreached, label_of, guid_of);
    let fl = |q: f64| format!("{} {}", show("waterflow", q * 1000.0, imperial), mark("waterflow", imperial));
    let vel = |v: f64| format!("{} {}", show("waterspeed", v, imperial), mark("waterspeed", imperial));
    let kpa = |pp: f64| format!("{} {}", show("pressure", pp, imperial), mark("pressure", imperial));
    for s in &res.segs {
        let about = vec![about_run(&guid(&s.run), &lab(&s.run))];
        let part = format!("{}#{}", s.run, s.id);
        if s.status == "small" {
            let need = s.need.clone().unwrap_or_default();
            let text = format!(
                "{} ({}) carries {} at {}; the velocity limit of {}{} needs {need}.",
                lab(&s.run),
                s.size,
                fl(s.flow),
                vel(s.v),
                vel(opts.vmax),
                if !opts.rate_max.is_nan() && opts.rate_max != 0.0 { " or the friction limit" } else { "" },
            );
            let mut vars: BTreeMap<String, PVal> = BTreeMap::new();
            vars.insert("run".to_string(), PVal::S(s.run.clone()));
            vars.insert("flow".to_string(), PVal::N(s.flow));
            vars.insert("need".to_string(), PVal::S(need.clone()));
            let fix = Fix {
                id: "size",
                text: format!("Set the size to {need}"),
                action: "run-size",
                args: [("run".to_string(), s.run.clone()), ("size".to_string(), need.clone())].into_iter().collect(),
            };
            out.push(p(
                "pipes",
                "pipe.small",
                "warning",
                &text,
                Extra {
                    part: part.clone(),
                    vars,
                    about: about.clone(),
                    req: Some(req_of("<=", "waterspeed", opts.vmax, imperial)),
                    found: Some(spec("waterspeed", s.v, imperial)),
                    fixes: vec![fix],
                },
            ));
        } else if s.status == "toobig" {
            let text =
                format!("{} carries {}: no size of its material keeps the velocity under {}.", lab(&s.run), fl(s.flow), vel(opts.vmax),);
            out.push(p(
                "pipes",
                "pipe.toobig",
                "error",
                &text,
                Extra {
                    part: part.clone(),
                    about: about.clone(),
                    req: Some(req_of("<=", "waterspeed", opts.vmax, imperial)),
                    found: Some(spec("waterspeed", s.v, imperial)),
                    ..Extra::default()
                },
            ));
        }
        if s.beyond {
            let text = format!(
                "{}: {} fixture units is beyond the last point of the demand curve; the curve's last slope was continued.",
                lab(&s.run),
                num_str(f1(s.fu))
            );
            out.push(p("pipes", "pipe.beyond", "note", &text, Extra { part, about, ..Extra::default() }));
        }
    }
    for l in &res.loads {
        let key = item_label(&l.label, &l.key);
        if !l.reached {
            let text = format!("{key} is not joined to the source by pipe.");
            out.push(p("pipes", "pipe.noroute", "warning", &text, Extra { part: format!("load:{}", l.key), ..Extra::default() }));
        } else if l.short {
            let left = l.left_kpa.unwrap_or(f64::NAN);
            let dp = l.dp_kpa.unwrap_or(f64::NAN);
            let min_kpa = opts.min_kpa.unwrap_or(f64::NAN);
            let text = format!("{key}: {} left at the fixture after {} of loss; {} is needed.", kpa(left), kpa(dp), kpa(min_kpa));
            let about: Vec<About> = l
                .path
                .iter()
                .take(50)
                .map(|id| match res.segs.iter().find(|s| &s.id == id) {
                    Some(seg) => about_run(&guid(&seg.run), &lab(&seg.run)),
                    None => About { kind: "run", id: "undefined".into(), label: None },
                })
                .collect();
            out.push(p(
                "pipes",
                "pipe.pressure",
                "warning",
                &text,
                Extra {
                    part: format!("load:{}", l.key),
                    about,
                    req: Some(req_of(">=", "pressure", min_kpa, imperial)),
                    found: Some(spec("pressure", left, imperial)),
                    ..Extra::default()
                },
            ));
        }
    }
    if res.curve.example {
        out.push(p(
            "pipes",
            "pipe.curve",
            "note",
            "The demand comes from the built-in example curve, not from a code table. Type the table of the code in force before relying on these sizes.",
            Extra { part: "curve".into(), ..Extra::default() },
        ));
    }
    out
}

/// `ductProblems(res, { labelOf, guidOf, imperial })`: the duct analysis as problems - a loop, runs not joined, a segment
/// over its limit (small by friction, fast by velocity) with the round equivalent it needs, a high aspect ratio, a
/// terminal not joined to the source, and the fitting-defaults note.
pub fn duct_problems(
    res: &DuctAnalysis,
    opts: &DuctOpts,
    label_of: Option<&dyn Fn(&str) -> String>,
    guid_of: Option<&dyn Fn(&str) -> String>,
    imperial: bool,
) -> Vec<MepProblem> {
    let lab = |id: &str| label_of.map(|f| f(id)).unwrap_or_else(|| id.to_string());
    let guid = |id: &str| guid_of.map(|f| f(id)).unwrap_or_else(|| id.to_string());
    let mut out = network_problems("ducts", &res.cycles, &res.unreached, label_of, guid_of);
    let vel = |v: f64| format!("{} {}", show("airspeed", v, imperial), mark("airspeed", imperial));
    let fl = |q: f64| format!("{} {}", show("airflow", q * 1000.0, imperial), mark("airflow", imperial));
    let dia = |mm: f64| -> String {
        let v = if imperial { show("size", mm, true) } else { num_str(round(mm)) };
        format!("{v} {}", mark("size", imperial))
    };
    for s in &res.segs {
        let about = vec![about_run(&guid(&s.run), &lab(&s.run))];
        let part = format!("{}#{}", s.run, s.id);
        if s.status == "small" || s.status == "fast" {
            let need = s.need_de_mm.unwrap_or(f64::NAN);
            let text = format!(
                "{} ({}) carries {} at {}; {} needs a round equivalent of at least {}.",
                lab(&s.run),
                s.size,
                fl(s.flow),
                vel(s.v),
                if opts.method == "velocity" { "the velocity limit" } else { "the friction rate" },
                dia(need),
            );
            let (req, found) = if opts.method == "velocity" {
                (req_of("<=", "airspeed", opts.vmax, imperial), spec("airspeed", s.v, imperial))
            } else {
                (req_of("<=", "friction", opts.rate, imperial), spec("friction", s.rate, imperial))
            };
            out.push(p(
                "ducts",
                &format!("duct.{}", s.status),
                "warning",
                &text,
                Extra { part: part.clone(), about: about.clone(), req: Some(req), found: Some(found), ..Extra::default() },
            ));
        }
        if s.aspect_high {
            let text =
                format!("{} ({}) is {}:1; {}:1 is the usual limit.", lab(&s.run), s.size, num_str(f1(s.aspect)), num_str(opts.max_aspect));
            out.push(p(
                "ducts",
                "duct.aspect",
                "note",
                &text,
                Extra {
                    part,
                    about,
                    req: Some(MepReq { op: "<=", value: opts.max_aspect, unit: ":1".into() }),
                    found: Some(MepFound { value: f1(s.aspect), unit: ":1".into() }),
                    ..Extra::default()
                },
            ));
        }
    }
    for t in &res.terminals {
        if !t.reached {
            let key = item_label(&t.label, &t.key);
            let text = format!("{key} is not joined to the source by duct.");
            out.push(p("ducts", "duct.noroute", "warning", &text, Extra { part: format!("term:{}", t.key), ..Extra::default() }));
        }
    }
    out.push(p(
        "ducts",
        "duct.defaults",
        "note",
        "Fitting losses use rounded default coefficients (elbows, tees, transitions), not a fitting database. Replace them with your project table for a final fan selection.",
        Extra { part: "defaults".into(), ..Extra::default() },
    ));
    out
}

/// `carrierProblems(fills, routes, { labelOf, guidOf })`: the cable fills that are over their limit (a conduit's fill,
/// the next size that holds the cables, the too-wide cable, a tray's area or single layer) and the cables with no
/// continuous route.
pub fn carrier_problems(
    fills: &[crate::mep_carrier::FillByRun],
    routes: &std::collections::BTreeMap<String, crate::mep_carrier::Route>,
    label_of: Option<&dyn Fn(&str) -> String>,
    guid_of: Option<&dyn Fn(&str) -> String>,
) -> Vec<MepProblem> {
    let lab = |id: &str| label_of.map(|f| f(id)).unwrap_or_else(|| id.to_string());
    let guid = |id: &str| guid_of.map(|f| f(id)).unwrap_or_else(|| id.to_string());
    let mut out: Vec<MepProblem> = Vec::new();
    for f in fills {
        let about = vec![about_run(&guid(&f.run), &lab(&f.run))];
        if f.fill.ok {
            continue;
        }
        let text = if f.kind == "conduit" {
            if f.fill.too_wide {
                format!("{}: a cable is wider than the conduit's inside diameter.", lab(&f.run))
            } else {
                format!(
                    "{} is {} % full with {} cable{}; the limit is {} %.",
                    lab(&f.run),
                    num_str(f1(f.fill.pct)),
                    num_str(f.fill.count),
                    if f.fill.count > 1.0 { "s" } else { "" },
                    num_str(f.fill.limit_pct)
                )
            }
        } else if f.fill.mode == "layer" {
            format!(
                "{}: the cables' diameters add up to {} mm in one layer; the tray is {} mm wide.",
                lab(&f.run),
                num_str(round(f.fill.sum_od_mm.unwrap_or(0.0))),
                num_str(round(f.fill.width_mm))
            )
        } else {
            format!("{} is {} % full; the limit is {} %.", lab(&f.run), num_str(f1(f.fill.pct)), num_str(f.fill.limit_pct))
        };
        let fixes: Vec<Fix> = if f.kind == "conduit"
            && let Some(b) = &f.bigger
        {
            vec![Fix {
                id: "size",
                text: format!("Use {} in. conduit", b.size),
                action: "run-size",
                args: [("run".to_string(), f.run.clone()), ("size".to_string(), b.size.to_string())].into_iter().collect(),
            }]
        } else {
            Vec::new()
        };
        out.push(p(
            "carriers",
            "carrier.fill",
            "warning",
            &text,
            Extra {
                part: f.run.clone(),
                about,
                vars: BTreeMap::new(),
                req: Some(MepReq { op: "<=", value: f.fill.limit_pct, unit: "pct".into() }),
                found: Some(MepFound { value: f1(f.fill.pct), unit: "pct".into() }),
                fixes,
            },
        ));
    }
    for (tag, r) in routes {
        if !r.found {
            let text = format!(
                "Cable {tag} has no continuous tray or conduit route between its ends{}.",
                if r.why == Some("ends") { " (an end is not on a carrier)" } else { "" }
            );
            out.push(p("carriers", "carrier.route", "warning", &text, Extra { part: format!("cable:{tag}"), ..Extra::default() }));
        }
    }
    out
}

/// `lightingProblems(name, res, checks, { id, about })`: a grid's failed targets and an empty grid as problems; a grid
/// over 40 000 points is one problem instead.
pub fn lighting_problems(name: &str, res: &GridResult, checks: &[TargetCheck], id: Option<&str>, about: Vec<About>) -> Vec<MepProblem> {
    let id = id.unwrap_or(name);
    let mut out: Vec<MepProblem> = Vec::new();
    if res.too_many {
        out.push(p(
            "lighting",
            "light.grid",
            "warning",
            &format!("{name}: the grid would have more than 40 000 points; use a larger spacing."),
            Extra { part: id.to_string(), about, ..Extra::default() },
        ));
        return out;
    }
    for c in checks {
        if c.ok {
            continue;
        }
        let unit = match c.key {
            "lpd" => "W/m2",
            "uniformity" => "ratio",
            _ => "lux",
        };
        let what = match c.key {
            "avg" => format!("average {} lux, needs {}", num_str(f1(c.found)), num_str(c.req)),
            "min" => format!("lowest point {} lux, needs {}", num_str(f1(c.found)), num_str(c.req)),
            "uniformity" => format!("uniformity (lowest ÷ average) {}, needs {}", num_str(f2(c.found)), num_str(c.req)),
            "lpd" => format!("{} W/m², limit {}", num_str(f2(c.found)), num_str(c.req)),
            _ => String::new(),
        };
        out.push(p(
            "lighting",
            &format!("light.{}", c.key),
            "warning",
            &format!("{name}: {what}."),
            Extra {
                part: format!("{id}#{}", c.key),
                about: about.clone(),
                req: Some(MepReq { op: c.op, value: c.req, unit: unit.to_string() }),
                found: Some(MepFound { value: f2(c.found), unit: unit.to_string() }),
                ..Extra::default()
            },
        ));
    }
    if res.stats.n == 0 {
        out.push(p(
            "lighting",
            "light.empty",
            "warning",
            &format!("{name}: no grid points fall inside the outline."),
            Extra { part: id.to_string(), about, ..Extra::default() },
        ));
    }
    out
}

/// `lightingNote()`: the note every lighting result carries — direct illuminance only.
pub fn lighting_note() -> MepProblem {
    p(
        "lighting",
        "light.direct",
        "note",
        "These are direct illuminance values: no inter-reflection from walls and ceiling and no blocking by furniture or walls. They are a lower bound for a room.",
        Extra { part: "direct".into(), ..Extra::default() },
    )
}

/// `sprinklerProblem(code, severity, text, extra)`: a problem from the sprinkler add-on, in the same shape.
pub fn sprinkler_problem(code: &str, severity: &'static str, text: &str, extra: Extra) -> MepProblem {
    p("sprinklers", code, severity, text, extra)
}

#[cfg(test)]
mod tests {
    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} vs {b}");
    }

    use super::*;
    use crate::mep_flow::{Curve, default_curve};
    use crate::mep_network::build_tree;
    use crate::mep_photometry::{GridResult, Stats, Targets, check_targets};

    #[test]
    fn mep_calculation_results_as_problems_as_the_js() {
        // ---- network problems: a loop and unreached pieces, runs named by their GlobalId
        let net = network_problems(
            "pipes",
            &["r1:0".to_string(), "r1:1".to_string(), "r2:0".to_string()],
            &["r3:0".to_string()],
            None,
            Some(&|id| format!("G-{id}")),
        );
        assert_eq!(net.len(), 2);
        assert_eq!(
            (net[0].code.as_str(), net[0].severity, net[0].msg_key.as_str(), net[0].source.as_str()),
            ("net.loop", "warning", "eg.net.loop", "bimcraft.mep.pipes")
        );
        assert_eq!(net[0].text, "The network has 3 closed loops; the sizing follows one path to each end and ignores the loop.");
        assert_eq!(net[0].about.len(), 2, "the runs by their first id, unique");
        assert_eq!((net[0].about[0].kind, net[0].about[0].id.as_str(), net[0].about[0].label.as_deref()), ("run", "G-r1", Some("r1")));
        assert_eq!(net[1].code, "net.unreached");
        assert_eq!(net[1].text, "1 piece is not joined to the source, so nothing flows through it.");
        let one = network_problems("ducts", &["r:0".to_string()], &[], None, None);
        assert_eq!(one[0].text, "The network has 1 closed loop; the sizing follows one path to each end and ignores the loop.");
        assert_eq!(one[0].about[0].id, "r");

        // ---- pipe problems: a small segment (needs a bigger size, a size fix), a too-big segment, a segment past the
        // curve's end, a fixture short of pressure, one not joined, the example curve note
        let tree = build_tree(&[], "");
        let seg = |id: &str, run: &str, status: &'static str, size: &str, need: Option<&str>, flow: f64, v: f64, fu: f64, beyond: bool| {
            crate::mep_flow::PipeSegOut {
                id: id.into(),
                run: run.into(),
                a: "n0".into(),
                b: "n1".into(),
                length: 10.0,
                dz: 0.0,
                fu,
                flow,
                v,
                rate: 12.3,
                c: 120.0,
                d: 50.0,
                method: "hazen",
                eps_mm: None,
                friction: 1.0,
                fittings: 1.0,
                static_p: 0.0,
                dp: 2.0,
                size: size.into(),
                need: need.map(|s| s.to_string()),
                need_mm: None,
                status,
                beyond,
            }
        };
        let load = |key: &str, label: &str, reached: bool, path: Vec<&str>, dp: Option<f64>, left: Option<f64>, short: bool| {
            crate::mep_flow::PipeLoadOut {
                key: key.into(),
                node: "n".into(),
                label: label.into(),
                reached,
                path: path.into_iter().map(|s| s.to_string()).collect(),
                dp_kpa: dp,
                left_kpa: left,
                short,
            }
        };
        let res = PipeAnalysis {
            tree,
            segs: vec![
                seg("s1", "r1", "small", "1\"", Some("1-1/4\""), 0.002, 3.1, 30.0, true),
                seg("s2", "r2", "toobig", "3\"", None, 0.05, 4.5, 100.0, true),
            ],
            loads: vec![
                load("k1", "Hose bib", true, vec!["s1", "s2"], Some(40.0), Some(80.0), true),
                load("k2", "Unjoined", false, vec![], None, None, false),
            ],
            worst: None,
            cycles: vec![],
            unreached: vec![],
            curve: Curve { example: true, ..default_curve() },
        };
        let opts = PipeOpts { vmax: 2.4, rate_max: 0.0, c: None, avail_kpa: None, min_kpa: Some(100.0) };
        let lab = |id: &str| format!("Run {id}");
        let ps = pipe_problems(&res, &opts, Some(&lab), None, false);
        let codes: Vec<&str> = ps.iter().map(|p| p.code.as_str()).collect();
        assert_eq!(
            codes,
            vec!["pipe.small", "pipe.beyond", "pipe.toobig", "pipe.beyond", "pipe.pressure", "pipe.noroute", "pipe.curve"],
            "{:?}",
            ps
        );
        let small = &ps[0];
        assert_eq!(small.text, "Run r1 (1\") carries 2 L/s at 3.1 m/s; the velocity limit of 2.4 m/s needs 1-1/4\".",);
        assert_eq!(small.part, "r1#s1");
        assert_eq!((small.msg_vars.get("run"), small.msg_vars.get("flow")), (Some(&PVal::S("r1".into())), Some(&PVal::N(0.002))));
        assert_eq!(small.req, Some(MepReq { op: "<=", value: 2.4, unit: "m/s".into() }));
        assert_eq!(small.found, Some(MepFound { value: 3.1, unit: "m/s".into() }));
        assert_eq!(small.fixes.len(), 1);
        assert_eq!(
            (small.fixes[0].id, small.fixes[0].text.as_str(), small.fixes[0].action),
            ("size", "Set the size to 1-1/4\"", "run-size")
        );
        assert_eq!(small.fixes[0].args.get("run").map(String::as_str), Some("r1"));
        assert_eq!(small.about[0].label.as_deref(), Some("Run r1"));
        assert_eq!(
            ps[1].text,
            "Run r1: 30 fixture units is beyond the last point of the demand curve; the curve's last slope was continued."
        );
        assert_eq!((ps[1].severity, ps[1].part.as_str()), ("note", "r1#s1"));
        assert_eq!(ps[2].code, "pipe.toobig");
        assert_eq!(ps[2].text, "Run r2 carries 50 L/s: no size of its material keeps the velocity under 2.4 m/s.");
        assert_eq!((ps[2].severity, ps[2].req.clone().unwrap().op), ("error", "<="));
        let press = &ps[4];
        assert_eq!(press.text, "Hose bib: 80 kPa left at the fixture after 40 kPa of loss; 100 kPa is needed.");
        assert_eq!(press.part, "load:k1");
        assert_eq!(press.req, Some(MepReq { op: ">=", value: 100.0, unit: "kPa".into() }));
        assert_eq!(press.found, Some(MepFound { value: 80.0, unit: "kPa".into() }));
        assert_eq!(press.about.len(), 2);
        assert_eq!(press.about[0].label.as_deref(), Some("Run r1"));
        assert_eq!(press.about[1].label.as_deref(), Some("Run r2"));
        assert_eq!(ps[5].text, "Unjoined is not joined to the source by pipe.");
        assert_eq!(
            ps[6].text,
            "The demand comes from the built-in example curve, not from a code table. Type the table of the code in force before relying on these sizes."
        );
        assert_eq!(ps[6].part, "curve");
        // in an inch project the words change units
        let imp = pipe_problems(&res, &opts, Some(&lab), None, true);
        assert!(imp[0].text.contains("at 10.17 ft/s; the velocity limit of 7.87 ft/s needs 1-1/4\"."), "{}", imp[0].text);
        assert!(imp[0].text.starts_with("Run r1 (1\") carries 31.7 gpm"), "{}", imp[0].text);
        assert_eq!(imp[0].req.as_ref().unwrap().unit, "ft/s");
        assert_eq!(imp[4].text, "Hose bib: 11.6 psi left at the fixture after 5.8 psi of loss; 14.5 psi is needed.");
        // a nonzero friction limit widens the velocity-limit clause
        let with_rate = PipeOpts { rate_max: 150.0, ..opts.clone() };
        let pr2 = pipe_problems(&res, &with_rate, Some(&lab), None, false);
        assert!(pr2[0].text.contains("the velocity limit of 2.4 m/s or the friction limit needs"), "{}", pr2[0].text);

        // ---- duct problems: a small segment by friction, an aspect ratio, a terminal not joined, the defaults note
        let dseg = |id: &str, run: &str, status: &'static str, size: &str, aspect: f64, aspect_high: bool| crate::mep_flow::DuctSegOut {
            id: id.into(),
            run: run.into(),
            a: "n".into(),
            b: "n".into(),
            length: 10.0,
            flow: 0.5,
            v: 5.2,
            rate: 1.3,
            de: 350.0,
            friction: 1.0,
            fittings: 1.0,
            dp: 8.0,
            size: size.into(),
            need_de_mm: Some(432.6),
            aspect,
            status,
            aspect_high,
        };
        let dterm = |key: &str, label: &str, reached: bool| crate::mep_flow::DuctTermOut {
            key: key.into(),
            node: "n".into(),
            label: label.into(),
            reached,
            path: vec![],
            dp: None,
            damper_pa: None,
        };
        let dres = DuctAnalysis {
            tree: build_tree(&[], ""),
            segs: vec![dseg("s1", "d1", "small", "400×200", 5.2, true)],
            terminals: vec![dterm("t1", "Diffuser 1", false)],
            critical: None,
            fan_pa: 0.0,
            cycles: vec![],
            unreached: vec![],
        };
        let dopts = DuctOpts::new();
        let ps = duct_problems(&dres, &dopts, None, None, false);
        let codes: Vec<&str> = ps.iter().map(|p| p.code.as_str()).collect();
        assert_eq!(codes, vec!["duct.small", "duct.aspect", "duct.noroute", "duct.defaults"], "{:?}", ps);
        assert_eq!(ps[0].text, "d1 (400×200) carries 500 L/s at 5.2 m/s; the friction rate needs a round equivalent of at least 433 mm.");
        assert_eq!(ps[0].req, Some(MepReq { op: "<=", value: 0.8, unit: "Pa/m".into() }));
        assert_eq!(ps[0].found, Some(MepFound { value: 1.3, unit: "Pa/m".into() }));
        assert_eq!(ps[1].text, "d1 (400×200) is 5.2:1; 4:1 is the usual limit.");
        assert_eq!(ps[1].req, Some(MepReq { op: "<=", value: 4.0, unit: ":1".into() }));
        assert_eq!(ps[1].found, Some(MepFound { value: 5.2, unit: ":1".into() }));
        assert_eq!(ps[2].text, "Diffuser 1 is not joined to the source by duct.");
        assert_eq!(ps[2].part, "term:t1");
        assert_eq!(
            ps[3].text,
            "Fitting losses use rounded default coefficients (elbows, tees, transitions), not a fitting database. Replace them with your project table for a final fan selection."
        );
        // by velocity the requirement and what was found are the airspeed at the limit
        let vopts = DuctOpts { method: "velocity".into(), vmax: 7.5, ..DuctOpts::new() };
        let pv = duct_problems(&dres, &vopts, None, None, false);
        assert_eq!(pv[0].text, "d1 (400×200) carries 500 L/s at 5.2 m/s; the velocity limit needs a round equivalent of at least 433 mm.");
        assert_eq!(pv[0].req, Some(MepReq { op: "<=", value: 7.5, unit: "m/s".into() }));
        assert_eq!(pv[0].found, Some(MepFound { value: 5.2, unit: "m/s".into() }));
        // in an inch project: the round equivalent to the inch mark, the airflow in cfm
        let pi = duct_problems(&dres, &dopts, None, None, true);
        assert_eq!(
            pi[0].text,
            "d1 (400×200) carries 1059 cfm at 1024 ft/min; the friction rate needs a round equivalent of at least 17 in."
        );
        assert_eq!(pi[0].found, Some(MepFound { value: 0.16, unit: "in. w.g./100 ft".into() }));

        // ---- lighting problems: the failed checks, the empty grid, the too-many-points grid, the note
        let gres = GridResult {
            stats: Stats { n: 4, min: 80.0, max: 400.0, avg: 200.0, min_avg: 0.4, min_max: 0.2 },
            area_m2: 3.0,
            lumens: 1000.0,
            watts: 300.0,
            lpd: 100.0,
            ..GridResult::default()
        };
        let targets = Targets { avg_lux: 500.0, min_lux: 50.0, uniformity: 0.6, lpd: 40.0 };
        let checks = check_targets(&gres, &targets);
        let lp = lighting_problems("Room 1", &gres, &checks, Some("r-1"), vec![]);
        let codes: Vec<&str> = lp.iter().map(|p| p.code.as_str()).collect();
        assert_eq!(codes, vec!["light.avg", "light.uniformity", "light.lpd"], "{:?}", lp);
        assert_eq!(lp[0].text, "Room 1: average 200 lux, needs 500.");
        assert_eq!(lp[0].part, "r-1#avg");
        assert_eq!(lp[0].req, Some(MepReq { op: ">=", value: 500.0, unit: "lux".into() }));
        assert_eq!(lp[0].found, Some(MepFound { value: 200.0, unit: "lux".into() }));
        assert_eq!(lp[1].text, "Room 1: uniformity (lowest ÷ average) 0.4, needs 0.6.");
        assert_eq!(lp[1].req.as_ref().unwrap().unit, "ratio");
        assert_eq!(lp[2].text, "Room 1: 100 W/m², limit 40.");
        assert_eq!(lp[2].req.as_ref().unwrap().unit, "W/m2");
        assert_eq!(lp[2].req.as_ref().unwrap().op, "<=");
        let empty = GridResult { stats: Stats::default(), ..GridResult::default() };
        let le = lighting_problems("Room 2", &empty, &[], None, vec![]);
        assert_eq!(le.len(), 1);
        assert_eq!((le[0].code.as_str(), le[0].part.as_str()), ("light.empty", "Room 2"));
        assert_eq!(le[0].text, "Room 2: no grid points fall inside the outline.");
        let too = GridResult { too_many: true, ..GridResult::default() };
        let lt = lighting_problems("Room 3", &too, &checks, None, vec![]);
        assert_eq!(lt.len(), 1);
        assert_eq!(
            (lt[0].code.as_str(), lt[0].text.as_str()),
            ("light.grid", "Room 3: the grid would have more than 40 000 points; use a larger spacing.")
        );
        let note = lighting_note();
        assert_eq!(
            (note.code.as_str(), note.severity, note.part.as_str(), note.msg_key.as_str()),
            ("light.direct", "note", "direct", "eg.light.direct")
        );
        assert_eq!(
            note.text,
            "These are direct illuminance values: no inter-reflection from walls and ceiling and no blocking by furniture or walls. They are a lower bound for a room."
        );
        // the sprinkler add-on's helper: the same shape, source bimcraft.mep.sprinklers
        let sp = sprinkler_problem(
            "spr.pressure",
            "warning",
            "Head 1: 12 kPa left.",
            Extra { part: "head-1".into(), vars: [("n".to_string(), PVal::N(1.0))].into_iter().collect(), ..Extra::default() },
        );
        assert_eq!(
            (sp.code.as_str(), sp.source.as_str(), sp.msg_key.as_str(), sp.part.as_str()),
            ("spr.pressure", "bimcraft.mep.sprinklers", "eg.spr.pressure", "head-1")
        );
        assert_eq!(sp.msg_vars.get("n"), Some(&PVal::N(1.0)));
    }
    #[test]
    fn fill_by_run_and_carrier_problems_as_the_js() {
        use crate::mep_carrier::{Cable, FILL_DEFAULTS, Route, RunInfo, RunLength, TRAY_DEFAULT_PCT, fill_by_run};
        let cable = |tag: &str, od: f64, n: f64| Cable {
            tag: tag.into(),
            circuit: String::new(),
            type_: "power".into(),
            size: String::new(),
            od_mm: od,
            n,
            from: String::new(),
            to: String::new(),
            fixed_runs: Vec::new(),
        };
        let cables =
            vec![cable("C1", 20.0, 1.0), cable("C2", 20.0, 1.0), cable("C3", 20.0, 1.0), cable("C4", 60.0, 2.0), cable("C5", 20.0, 1.0)];
        // C1..C3 run on r1 (a conduit); C4 on r2 (a tray in layer mode); C5 on r3 (a conduit too small for it)
        let route = |runs: &[(&str, f64)]| Route {
            found: true,
            length_mm: runs.iter().map(|(_, mm)| *mm).sum(),
            runs: runs.iter().map(|(r, mm)| RunLength { run: (*r).into(), mm: *mm }).collect(),
            segs: Vec::new(),
            why: None,
        };
        let mut routes: std::collections::BTreeMap<String, Route> = std::collections::BTreeMap::new();
        routes.insert("C1".into(), route(&[("r1", 5000.0)]));
        routes.insert("C2".into(), route(&[("r1", 5000.0)]));
        routes.insert("C3".into(), route(&[("r1", 5000.0)]));
        routes.insert("C4".into(), route(&[("r2", 8000.0)]));
        routes.insert("C5".into(), route(&[("r3", 3000.0)]));
        routes.insert("C6".into(), route(&[("r9", 1000.0)])); // a run with no runInfo: left out
        routes.insert("C7".into(), Route { found: false, length_mm: 0.0, runs: Vec::new(), segs: Vec::new(), why: Some("ends") });
        let mut run_info: std::collections::BTreeMap<String, RunInfo> = std::collections::BTreeMap::new();
        run_info.insert("r1".into(), RunInfo { kind: "conduit".into(), r#type: "emt".into(), size: "3/4".into(), ..RunInfo::default() });
        run_info.insert(
            "r2".into(),
            RunInfo {
                kind: "tray".into(),
                width_mm: 100.0,
                depth_mm: 50.0,
                label: "Tray A".into(),
                mode: Some("layer".into()),
                ..RunInfo::default()
            },
        );
        run_info.insert(
            "r3".into(),
            RunInfo { kind: "conduit".into(), r#type: "emt".into(), size: "1/2".into(), label: "Home run".into(), ..RunInfo::default() },
        );
        let fills = fill_by_run(&cables, &routes, &run_info, FILL_DEFAULTS, TRAY_DEFAULT_PCT);
        assert_eq!(fills.len(), 3, "{fills:?}");
        let f1r = &fills[0];
        assert_eq!((f1r.run.as_str(), f1r.kind, f1r.label.as_str()), ("r1", "conduit", "3/4"));
        assert_eq!(f1r.cables, vec!["C1", "C2", "C3"]);
        assert!(!f1r.fill.ok);
        assert_eq!(f1r.fill.count, 3.0);
        assert_eq!(f1r.fill.limit_pct, 40.0);
        close(f1r.fill.pct, 274.7, 0.05);
        assert_eq!(f1r.bigger.map(|b| b.size), Some("2-1/2"));
        let f2r = &fills[1];
        assert_eq!((f2r.run.as_str(), f2r.kind, f2r.label.as_str(), f2r.fill.mode.as_str()), ("r2", "tray", "Tray A", "layer"));
        assert_eq!(f2r.cables, vec!["C4"]);
        assert!(!f2r.fill.ok);
        assert_eq!(f2r.fill.sum_od_mm, Some(120.0));
        assert_eq!((f2r.fill.width_mm, f2r.fill.limit_pct), (100.0, 100.0));
        assert_eq!(f2r.fill.count, 2.0);
        let f3r = &fills[2];
        assert_eq!((f3r.run.as_str(), f3r.label.as_str()), ("r3", "Home run"));
        assert!(f3r.fill.too_wide);
        assert_eq!(f3r.bigger.map(|b| b.size), Some("1-1/4"));

        // carrierProblems: the over-limit fills with their fixes, the tray's layer text, the too-wide cable, the routes
        let ps = carrier_problems(&fills, &routes, None, None);
        let codes: Vec<&str> = ps.iter().map(|p| p.code.as_str()).collect();
        assert_eq!(codes, vec!["carrier.fill", "carrier.fill", "carrier.fill", "carrier.route"], "{:?}", ps);
        assert_eq!(ps[0].text, "r1 is 274.7 % full with 3 cables; the limit is 40 %.");
        assert_eq!(ps[0].source, "bimcraft.mep.carriers");
        assert_eq!(ps[0].part, "r1");
        assert_eq!(ps[0].about[0].kind, "run");
        assert_eq!(ps[0].req, Some(MepReq { op: "<=", value: 40.0, unit: "pct".into() }));
        assert_eq!(ps[0].found, Some(MepFound { value: 274.7, unit: "pct".into() }));
        assert_eq!(ps[0].fixes.len(), 1);
        assert_eq!((ps[0].fixes[0].id, ps[0].fixes[0].text.as_str(), ps[0].fixes[0].action), ("size", "Use 2-1/2 in. conduit", "run-size"));
        assert_eq!(ps[0].fixes[0].args.get("size").map(String::as_str), Some("2-1/2"));
        assert_eq!(ps[1].text, "r2: the cables' diameters add up to 120 mm in one layer; the tray is 100 mm wide.");
        assert_eq!(ps[1].found, Some(MepFound { value: 120.0, unit: "pct".into() }));
        assert!(ps[1].fixes.is_empty());
        assert_eq!(ps[2].text, "r3: a cable is wider than the conduit's inside diameter.");
        assert_eq!(ps[2].fixes.len(), 1);
        assert_eq!(ps[2].fixes[0].text, "Use 1-1/4 in. conduit");
        assert_eq!(ps[3].text, "Cable C7 has no continuous tray or conduit route between its ends (an end is not on a carrier).");
        assert_eq!((ps[3].part.as_str(), ps[3].severity), ("cable:C7", "warning"));
        // a gap route has no parenthetical; a filled tray (ok) has no problem
        let mut r2: std::collections::BTreeMap<String, Route> = std::collections::BTreeMap::new();
        r2.insert("C8".into(), Route { found: false, length_mm: 0.0, runs: Vec::new(), segs: Vec::new(), why: Some("gap") });
        let p2 = carrier_problems(&[], &r2, None, None);
        assert_eq!(p2.len(), 1);
        assert_eq!(p2[0].text, "Cable C8 has no continuous tray or conduit route between its ends.");
    }
}
