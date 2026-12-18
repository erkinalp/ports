//! mep/reroute.js — when equipment moves and mep/follow.js cannot keep the duct network joined by stretching legs
//! (FX.813), the network between its FIXED ends (the air handler's port and the diffusers') is routed again with the
//! shared router. Sizes, system, insulation and every other property of a run stay: a new run takes them from the old
//! run it replaces (the one that ended on the same diffuser; the main's pieces in order), and only its points, ends,
//! flow and section are written again.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments,
    clippy::type_complexity
)]

use std::collections::{BTreeMap, BTreeSet};

use cc_io_ifc::model::Id;
use serde_json::Value;

use crate::mep_route::Box3;
use crate::mep_route_network::{NetworkOpts, NetworkSource, NetworkTerminal, Section, route_network};

/// `{ eq, port }` — a run end fixed to an equipment port.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct PortRef {
    pub eq: String,
    pub port: String,
}

/// A port of the equipment as it is NOW: `portsAt(e)` in the model plus the port's identity.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReroutePort {
    pub at: [f64; 3],
    pub axis: [f64; 3],
    /// "out" | "in" | "both"
    pub direction: String,
    pub shape: String,
    pub size: f64,
    pub h: Option<f64>,
    pub kind: String,
}

/// The fields of a run the re-router reads and carries.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RerouteRun {
    pub guid: String,
    pub id: Option<Id>,
    pub kind: String,
    pub points: Vec<[f64; 3]>,
    pub ends: [Option<PortRef>; 2],
    pub flow: f64,
    pub shape: String,
    pub w: f64,
    pub h: f64,
    pub valves: Vec<Value>,
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

fn seg_dist(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let v = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let w = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let l2 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    let t = if l2 != 0.0 { ((w[0] * v[0] + w[1] * v[1] + w[2] * v[2]) / l2).clamp(0.0, 1.0) } else { 0.0 };
    dist(p, [a[0] + v[0] * t, a[1] + v[1] * t, a[2] + v[2] * t])
}

fn on_run(q: [f64; 3], r: &RerouteRun, tol: f64) -> bool {
    (1..r.points.len()).any(|i| seg_dist(q, r.points[i - 1], r.points[i]) <= tol)
}

fn end_at(r: &RerouteRun, k: usize) -> [f64; 3] {
    if k != 0 { r.points.last().copied().unwrap_or([0.0; 3]) } else { r.points.first().copied().unwrap_or([0.0; 3]) }
}

fn length_of(pts: &[[f64; 3]]) -> f64 {
    let mut n = 0.0;
    for i in 1..pts.len() {
        n += dist(pts[i], pts[i - 1]);
    }
    n
}

/// `networkOf(runs, seeds, tol)`: the seed runs and every run joined to them (an end on another run's line or end).
/// Both the seeds and the result are indices into `runs`.
pub fn network_of(runs: &[RerouteRun], seeds: &[usize], tol: f64) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut queue: Vec<usize> = Vec::new();
    for s in seeds {
        if !out.contains(s) {
            out.push(*s);
            queue.push(*s);
        }
    }
    while let Some(ri) = queue.pop() {
        let r = &runs[ri];
        for (oi, o) in runs.iter().enumerate() {
            if out.contains(&oi) || o.kind != r.kind {
                continue;
            }
            let joined = (0..2).any(|k| r.ends[k].is_none() && on_run(end_at(r, k), o, tol))
                || (0..2).any(|k| o.ends[k].is_none() && on_run(end_at(o, k), r, tol));
            if joined {
                out.push(oi);
                queue.push(oi);
            }
        }
    }
    out
}

/// `openEnds(set, runs, tol)`: free ends (not fixed to a port) that lie on no other run of the same kind.
pub fn open_ends(set: &[usize], runs: &[RerouteRun], tol: f64) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for ri in set {
        let r = &runs[*ri];
        for k in 0..2 {
            if r.ends[k].is_some() {
                continue;
            }
            let q = end_at(r, k);
            if !runs.iter().enumerate().any(|(oi, o)| oi != *ri && o.kind == r.kind && on_run(q, o, tol)) {
                out.insert(format!("{}:{}", r.guid, k));
            }
        }
    }
    out
}

fn sec_of_port(p: &ReroutePort) -> Section {
    if p.shape == "round" {
        Section { shape: "round".into(), w: p.size, h: p.size }
    } else {
        Section { shape: if p.shape.is_empty() { "rect".into() } else { p.shape.clone() }, w: p.size, h: p.h.unwrap_or(0.0) }
    }
}

fn sec_of_run(r: &RerouteRun) -> Section {
    if r.shape == "round" { Section { shape: "round".into(), w: r.w, h: r.w } } else { Section { shape: r.shape.clone(), w: r.w, h: r.h } }
}

fn why_of(err: &str) -> &'static str {
    match err {
        "blocked-start" | "blocked-end" => "blocked",
        "no-route" => "no-route",
        "no-place" => "no-place",
        "too-big" => "too-big",
        "axis" => "axis",
        _ => "no-route",
    }
}

struct Variant {
    clearance: Option<f64>,
    bend_cost: Option<f64>,
    tries: Option<usize>,
}

const VARIANTS: [Variant; 13] = [
    Variant { clearance: None, bend_cost: None, tries: None },
    Variant { clearance: Some(150.0), bend_cost: None, tries: None },
    Variant { clearance: Some(400.0), bend_cost: None, tries: None },
    Variant { clearance: None, bend_cost: Some(100.0), tries: None },
    Variant { clearance: None, bend_cost: Some(4000.0), tries: None },
    Variant { clearance: Some(150.0), bend_cost: Some(100.0), tries: None },
    Variant { clearance: Some(800.0), bend_cost: Some(100.0), tries: None },
    Variant { clearance: None, bend_cost: None, tries: Some(24) },
    Variant { clearance: Some(150.0), bend_cost: None, tries: Some(24) },
    Variant { clearance: Some(400.0), bend_cost: Some(100.0), tries: Some(24) },
    Variant { clearance: Some(800.0), bend_cost: None, tries: Some(24) },
    Variant { clearance: None, bend_cost: Some(100.0), tries: Some(24) },
    Variant { clearance: Some(150.0), bend_cost: Some(4000.0), tries: Some(24) },
];

/// One new run the plan writes: the old run it replaces (template), and the points, ends, flow and section written again.
#[derive(Debug, Clone, PartialEq)]
pub struct RerouteItem {
    /// the old run this item takes its other properties from
    pub run: RerouteRun,
    /// true = the old run is kept (written again); false = a new run is made
    pub reuse: bool,
    pub points: Vec<[f64; 3]>,
    pub ends: [Option<PortRef>; 2],
    pub flow: f64,
    pub section: Section,
    /// "main" | "branch"
    pub role: String,
    pub valves: Vec<Value>,
}

/// `planReroute`'s answer: on success `items` and `drop`; on failure `why` and `terminal`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReroutePlan {
    pub ok: bool,
    pub why: String,
    pub terminal: Option<String>,
    pub items: Vec<RerouteItem>,
    pub drop: Vec<RerouteRun>,
}

fn fail(why: &str, terminal: Option<String>) -> ReroutePlan {
    ReroutePlan { ok: false, why: why.to_string(), terminal, items: Vec::new(), drop: Vec::new() }
}

struct Fixed<'a> {
    run: usize,
    k: usize,
    port_ref: PortRef,
    key: String,
    p: &'a ReroutePort,
}

/// `planReroute({net, runs, ports, ok, obstacles, tol})` with the clearance/bend-cost retries.
pub fn plan_reroute(
    net: &[usize],
    runs: &[RerouteRun],
    ports: &BTreeMap<String, ReroutePort>,
    ok: Option<&dyn Fn(&[RerouteRun]) -> Option<String>>,
    obstacles: &[Box3],
    tol: f64,
) -> ReroutePlan {
    let mut first: Option<ReroutePlan> = None;
    for v in &VARIANTS {
        let r = plan_once(net, runs, ports, ok, obstacles, tol, v);
        if r.ok {
            return r;
        }
        if first.is_none() {
            first = Some(r.clone());
        }
        if r.why != "layout" {
            break;
        }
    }
    first.unwrap_or_else(|| fail("no-route", None))
}

fn plan_once(
    net: &[usize],
    runs: &[RerouteRun],
    ports: &BTreeMap<String, ReroutePort>,
    ok: Option<&dyn Fn(&[RerouteRun]) -> Option<String>>,
    obstacles: &[Box3],
    tol: f64,
    variant: &Variant,
) -> ReroutePlan {
    if net.is_empty() || net.iter().any(|i| runs[*i].kind != "duct") {
        return fail("unsupported", None);
    }
    let ref_of = |f: &PortRef| format!("{}#{}", f.eq, f.port);
    let mut fixed: Vec<Fixed<'_>> = Vec::new();
    for ri in net {
        let r = &runs[*ri];
        for k in 0..2 {
            if let Some(f) = &r.ends[k] {
                let key = ref_of(f);
                if let Some(p) = ports.get(&key) {
                    fixed.push(Fixed { run: *ri, k, port_ref: f.clone(), key, p });
                }
            }
        }
    }
    let srcs: Vec<usize> =
        fixed.iter().enumerate().filter(|(_, x)| x.p.direction == "out" || x.p.direction == "both").map(|(i, _)| i).collect();
    let terms: Vec<usize> = fixed.iter().enumerate().filter(|(_, x)| x.p.direction == "in").map(|(i, _)| i).collect();
    if srcs.len() != 1 || terms.is_empty() || srcs.len() + terms.len() != fixed.len() {
        return fail("unsupported", None);
    }
    let src = &fixed[srcs[0]];
    let flow_of = |x: &Fixed<'_>| -> f64 {
        let fl = runs[x.run].flow;
        if fl > 0.0 { fl } else { 1.0 }
    };
    let carrying: Vec<usize> = net.iter().copied().filter(|i| runs[*i].flow > 0.0).collect();
    let area = |s: &Section| s.w * if s.h != 0.0 { s.h } else { s.w };
    let size_for = |q: f64| -> Section {
        let mut best: Option<(f64, Section)> = None;
        for ri in &carrying {
            let r = &runs[*ri];
            let d = (r.flow - q).abs();
            let s = sec_of_run(r);
            let take = match &best {
                None => true,
                Some((bd, bs)) => d < *bd - 1e-9 || ((d - *bd).abs() <= 1e-9 && area(&s) > area(bs)),
            };
            if take {
                best = Some((d, s));
            }
        }
        match best {
            Some((_, s)) => s,
            None => sec_of_run(&runs[src.run]),
        }
    };
    let source = NetworkSource { p: src.p.at, out: src.p.axis, section: Some(sec_of_run(&runs[src.run])) };
    let terminals: Vec<NetworkTerminal> = terms
        .iter()
        .map(|ti| {
            let x = &fixed[*ti];
            NetworkTerminal { id: x.key.clone(), p: x.p.at, out: x.p.axis, flow: flow_of(x), section: Some(sec_of_port(x.p)) }
        })
        .collect();
    let mut opt = NetworkOpts::new(source, terminals, obstacles.to_vec());
    opt.clearance = Some(variant.clearance.unwrap_or(25.0));
    opt.bend_cost = variant.bend_cost;
    opt.tries = variant.tries;
    let res = route_network(&opt, &size_for);
    if !res.ok {
        let (why, term) = match res.failed.first() {
            Some(f) => (why_of(&f.error), f.id.clone()),
            None => ("no-route", None),
        };
        return fail(why, term);
    }
    if let Some(f) = res.failed.first() {
        return fail(why_of(&f.error), f.id.clone());
    }
    // which old run each new one replaces
    let mut by_term: BTreeMap<String, usize> = BTreeMap::new();
    for ti in &terms {
        let x = &fixed[*ti];
        by_term.insert(x.key.clone(), x.run);
    }
    let mut chain: Vec<usize> = vec![src.run];
    let mut far_of: BTreeMap<usize, usize> = BTreeMap::new();
    loop {
        let cur = *chain.last().unwrap_or(&src.run);
        let cur_run = &runs[cur];
        let far_k = if cur == src.run { if src.k == 0 { 0 } else { 1 } } else { far_of.get(&cur).copied().unwrap_or(1) };
        let far = end_at(cur_run, far_k);
        let mut next: Option<usize> = None;
        for oi in net {
            if chain.contains(oi) {
                continue;
            }
            let o = &runs[*oi];
            let mut matched = false;
            for k in 0..2 {
                if o.ends[k].is_none() && dist(end_at(o, k), far) <= tol {
                    far_of.insert(*oi, if k == 1 { 0 } else { 1 });
                    matched = true;
                    break;
                }
            }
            if matched {
                let first_end = o.ends[0].as_ref().map(ref_of).unwrap_or_default();
                if !by_term.contains_key(&first_end) {
                    next = Some(*oi);
                    break;
                }
            }
        }
        let Some(n) = next else { break };
        chain.push(n);
    }
    let mut used: BTreeSet<usize> = BTreeSet::new();
    let mut items: Vec<RerouteItem> = Vec::new();
    let mains: Vec<usize> = res.runs.iter().enumerate().filter(|(_, r)| r.role == "main").map(|(i, _)| i).collect();
    let take = |items: &mut Vec<RerouteItem>, r: &crate::mep_route_network::NetworkRun, tpl: &RerouteRun, reuse: bool| {
        let len = length_of(&r.points);
        let sec = Section {
            shape: r.section.shape.clone(),
            w: r.section.w,
            h: if r.section.shape == "round" { r.section.w } else { r.section.h },
        };
        let end0 = if r.start == "source" { Some(src.port_ref.clone()) } else { None };
        let end1 = match &r.terminal {
            None => None,
            Some(id) => fixed.iter().find(|x| x.key == *id).map(|x| x.port_ref.clone()),
        };
        let valves: Vec<Value> = tpl
            .valves
            .iter()
            .filter(|v| {
                let s = v.get("s").and_then(Value::as_f64).unwrap_or(0.0);
                s > 50.0 && s < len - 50.0
            })
            .cloned()
            .collect();
        items.push(RerouteItem {
            run: tpl.clone(),
            reuse,
            points: r.points.clone(),
            ends: [end0, end1],
            flow: r.flow,
            section: sec,
            role: r.role.to_string(),
            valves,
        });
    };
    let mut pending: Vec<usize> = Vec::new();
    for (ri, r) in res.runs.iter().enumerate() {
        let tpl = r.terminal.as_ref().and_then(|id| by_term.get(id).copied());
        if let Some(tpl) = tpl
            && !used.contains(&tpl)
        {
            used.insert(tpl);
            take(&mut items, r, &runs[tpl], true);
        } else {
            pending.push(ri);
        }
    }
    for ri in pending {
        let r = &res.runs[ri];
        let i = if r.role == "main" { mains.iter().position(|m| *m == ri) } else { None };
        let own = i.and_then(|i| chain.get(i).copied());
        if let Some(own) = own
            && !used.contains(&own)
        {
            used.insert(own);
            take(&mut items, r, &runs[own], true);
            continue;
        }
        let tpl = match i {
            Some(i) => chain.get(i.min(chain.len().saturating_sub(1))).copied(),
            None => None,
        }
        .or_else(|| {
            net.iter().copied().find(|oi| {
                let ends1 = runs[*oi].ends[1].as_ref().map(ref_of).unwrap_or_default();
                !by_term.contains_key(&ends1)
            })
        })
        .unwrap_or(src.run);
        take(&mut items, r, &runs[tpl], false);
    }
    let drop: Vec<RerouteRun> = net.iter().filter(|i| !used.contains(i)).map(|i| runs[*i].clone()).collect();
    if let Some(ok) = ok {
        let mut cand: Vec<RerouteRun> = Vec::new();
        for (ri, r) in runs.iter().enumerate() {
            if !net.contains(&ri) {
                cand.push(r.clone());
            }
        }
        for (i, it) in items.iter().enumerate() {
            let mut c = it.run.clone();
            if it.reuse {
                c.guid = it.run.guid.clone();
                c.id = it.run.id;
            } else {
                c.guid = format!("__new{i}");
                c.id = None;
            }
            c.points = it.points.clone();
            c.ends = it.ends.clone();
            c.flow = it.flow;
            c.shape = it.section.shape.clone();
            c.w = it.section.w;
            c.h = it.section.h;
            c.valves = it.valves.clone();
            cand.push(c);
        }
        if ok(&cand).is_some() {
            return fail("layout", None);
        }
    }
    ReroutePlan { ok: true, why: String::new(), terminal: None, items, drop }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn port_ref(eq: &str, port: &str) -> PortRef {
        PortRef { eq: eq.into(), port: port.into() }
    }

    fn near(a: [f64; 3], b: [f64; 3]) -> bool {
        (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6 && (a[2] - b[2]).abs() < 1e-6
    }

    fn fixture() -> (Vec<RerouteRun>, BTreeMap<String, ReroutePort>) {
        let runs = vec![
            RerouteRun {
                guid: "m1".into(),
                id: Some(101.0),
                kind: "duct".into(),
                points: vec![[0.0, 0.0, 0.0], [6000.0, 0.0, 0.0]],
                ends: [Some(port_ref("AHU", "S")), Some(port_ref("D2", "In"))],
                flow: 600.0,
                shape: "rect".into(),
                w: 450.0,
                h: 250.0,
                valves: vec![
                    json!({"s": 20, "kind": "damper"}),
                    json!({"s": 1000, "kind": "damper"}),
                    json!({"s": 5900, "kind": "damper"}),
                ],
            },
            RerouteRun {
                guid: "b1".into(),
                id: Some(102.0),
                kind: "duct".into(),
                points: vec![[3000.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]],
                ends: [None, Some(port_ref("D1", "In"))],
                flow: 250.0,
                shape: "round".into(),
                w: 250.0,
                h: 250.0,
                valves: vec![json!({"s": 300, "kind": "damper"})],
            },
            RerouteRun {
                guid: "x1".into(),
                id: Some(103.0),
                kind: "duct".into(),
                points: vec![[9000.0, 0.0, 0.0], [9000.0, 1000.0, 0.0]],
                ends: [None, None],
                flow: 0.0,
                shape: "round".into(),
                w: 250.0,
                h: 250.0,
                valves: Vec::new(),
            },
        ];
        let mut ports = BTreeMap::new();
        ports.insert(
            "AHU#S".into(),
            ReroutePort {
                at: [0.0, 0.0, 0.0],
                axis: [1.0, 0.0, 0.0],
                direction: "out".into(),
                shape: "rect".into(),
                size: 450.0,
                h: Some(250.0),
                kind: "duct".into(),
            },
        );
        ports.insert(
            "D1#In".into(),
            ReroutePort {
                at: [3000.0, 3000.0, 0.0],
                axis: [0.0, -1.0, 0.0],
                direction: "in".into(),
                shape: "round".into(),
                size: 250.0,
                h: None,
                kind: "duct".into(),
            },
        );
        ports.insert(
            "D2#In".into(),
            ReroutePort {
                at: [6000.0, 0.0, 0.0],
                axis: [-1.0, 0.0, 0.0],
                direction: "in".into(),
                shape: "round".into(),
                size: 250.0,
                h: None,
                kind: "duct".into(),
            },
        );
        (runs, ports)
    }

    #[test]
    fn network_of_and_open_ends() {
        let (runs, _) = fixture();
        assert_eq!(network_of(&runs, &[0, 1], 2.0), vec![0, 1]);
        assert_eq!(network_of(&runs, &[0], 2.0), vec![0, 1]);
        assert!(open_ends(&[0, 1], &runs, 2.0).is_empty());
        let loose: BTreeSet<String> = open_ends(&[2], &runs, 2.0);
        assert_eq!(loose.into_iter().collect::<Vec<_>>(), vec!["x1:0".to_string(), "x1:1".to_string()]);
    }

    #[test]
    fn reroutes_a_two_terminal_duct_network_like_the_js_oracle() {
        let (runs, ports) = fixture();
        let obstacles = vec![Box3 { min: [4000.0, -1000.0, -100.0], max: [4200.0, 1000.0, 100.0] }];
        let plan = plan_reroute(&[0, 1], &runs, &ports, None, &obstacles, 2.0);
        assert!(plan.ok, "{} {:?}", plan.why, plan.terminal);
        assert_eq!(plan.items.len(), 3);
        assert!(plan.drop.is_empty());

        // the last main piece ends on D2 and reuses the old main run m1
        let it = &plan.items[0];
        assert_eq!(it.run.guid, "m1");
        assert!(it.reuse);
        assert_eq!(it.role, "main");
        let expect = [[3750.0, 0.0, 0.0], [3750.0, 1250.0, 0.0], [4975.0, 1250.0, 0.0], [4975.0, 0.0, 0.0], [6000.0, 0.0, 0.0]];
        assert_eq!(it.points.len(), expect.len());
        for (a, b) in it.points.iter().zip(expect.iter()) {
            assert!(near(*a, *b), "{a:?} vs {b:?}");
        }
        assert_eq!(it.ends, [None, Some(port_ref("D2", "In"))]);
        assert_eq!(it.flow, 600.0);
        assert_eq!(it.section, Section::round(250.0));
        assert_eq!(it.valves, vec![json!({"s": 1000, "kind": "damper"})]);

        // the branch reuses b1, straight onto D1, its valve kept
        let it = &plan.items[1];
        assert_eq!(it.run.guid, "b1");
        assert!(it.reuse);
        assert_eq!(it.role, "branch");
        assert_eq!(it.points, vec![[3000.0, 0.0, 0.0], [3000.0, 3000.0, 0.0]]);
        assert_eq!(it.ends, [None, Some(port_ref("D1", "In"))]);
        assert_eq!(it.flow, 250.0);
        assert_eq!(it.section, Section::round(250.0));
        assert_eq!(it.valves, vec![json!({"s": 300, "kind": "damper"})]);

        // the upstream main piece starts the source, new run from the template, 450 × 250 carrying 850
        let it = &plan.items[2];
        assert_eq!(it.run.guid, "m1");
        assert!(!it.reuse);
        assert_eq!(it.role, "main");
        assert_eq!(it.points, vec![[0.0, 0.0, 0.0], [3750.0, 0.0, 0.0]]);
        assert_eq!(it.ends, [Some(port_ref("AHU", "S")), None]);
        assert_eq!(it.flow, 850.0);
        assert_eq!(it.section, Section::rect(450.0, 250.0));
        assert_eq!(it.valves, vec![json!({"s": 1000, "kind": "damper"})]);
    }

    #[test]
    fn refusals_and_layout_retries() {
        let (runs, ports) = fixture();
        // the source lead is inside the obstacle: blocked, naming the terminal first reached
        let blocked =
            plan_reroute(&[0, 1], &runs, &ports, None, &[Box3 { min: [-100.0, -100.0, -100.0], max: [1000.0, 1000.0, 1000.0] }], 2.0);
        assert!(!blocked.ok);
        assert_eq!(blocked.why, "blocked");
        assert_eq!(blocked.terminal.as_deref(), Some("D2#In"));
        assert!(blocked.items.is_empty());

        // a pipe network is not the duct re-router's work
        let mut pipe_runs = runs.clone();
        pipe_runs[0].kind = "pipe".into();
        let unsup = plan_reroute(&[0], &pipe_runs, &ports, None, &[], 2.0);
        assert!(!unsup.ok);
        assert_eq!(unsup.why, "unsupported");

        // the layout refuses once (the first variant): another clearance/bend cost is tried
        let calls = std::cell::Cell::new(0usize);
        let ok = |_: &[RerouteRun]| -> Option<String> {
            calls.set(calls.get() + 1);
            if calls.get() == 1 { Some("m1".into()) } else { None }
        };
        let layout = plan_reroute(&[0, 1], &runs, &ports, Some(&ok), &[], 2.0);
        assert!(layout.ok, "{}", layout.why);
        assert_eq!(calls.get(), 2);

        // always refused: layout, no terminal
        let no = |_: &[RerouteRun]| -> Option<String> { Some("bad".into()) };
        let always = plan_reroute(&[0, 1], &runs, &ports, Some(&no), &[], 2.0);
        assert!(!always.ok);
        assert_eq!(always.why, "layout");
        assert_eq!(always.terminal, None);
    }
}
