//! mep-route/network.js — a duct (or pipe) network from one source to many terminals, found with the orthogonal
//! router: the farthest terminal is reached first and that route is the MAIN; every other terminal is routed back
//! onto the main at right angles, the main is cut into pieces as it carries less air, and a branch is one piece of
//! its terminal's size. Sizes, clearances and host rules are the caller's closures, as in the JS module.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments,
    clippy::type_complexity
)]

use crate::mep_route::{Box3, Clearance, Lead, RouteOpts, legs_of, length_of, route};

/// `{ shape: 'rect' | 'round' | 'oval', w, h }` in mm. `h` is 0/absent for a round section (its h falls back to w).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Section {
    pub shape: String,
    pub w: f64,
    pub h: f64,
}

impl Section {
    pub fn round(d: f64) -> Section {
        Section { shape: "round".into(), w: d, h: d }
    }
    pub fn rect(w: f64, h: f64) -> Section {
        Section { shape: "rect".into(), w, h }
    }
}

fn num_or(v: f64, fallback: f64) -> f64 {
    if v.is_finite() && v != 0.0 {
        v
    } else if fallback.is_finite() {
        fallback
    } else {
        0.0
    }
}

/// `h || w` of a section (the JS `Number(s.h) || Number(s.w)`).
fn h_or_w(s: &Section) -> f64 {
    num_or(s.h, num_or(s.w, 0.0))
}

/// `sectionMax(sec)`: its larger side.
pub fn section_max(s: &Section) -> f64 {
    num_or(s.w, 0.0).max(num_or(s.h, num_or(s.w, 0.0)))
}

/// `bendRadiusOf(sec)`: round 1.5 D, otherwise its larger side.
pub fn bend_radius_of(s: &Section) -> f64 {
    if s.shape == "round" { 1.5 * num_or(s.w, 0.0) } else { section_max(s) }
}

fn half_of(s: &Section) -> [f64; 3] {
    let sm = section_max(s);
    let z = if s.shape == "round" { num_or(s.w, 0.0) } else { h_or_w(s) };
    [sm / 2.0, sm / 2.0, z / 2.0]
}

fn same_sec(a: &Section, b: &Section) -> bool {
    a.shape == b.shape && (a.w - b.w).abs() < 0.5 && (h_or_w(a) - h_or_w(b)).abs() < 0.5
}

fn fits(small: &Section, big: &Section) -> bool {
    small.w <= big.w + 0.5 && h_or_w(small) <= h_or_w(big) + 0.5
}

/// the tee's half lengths as BimCraft's mepLayout makes them: `(m along the host, mb along the branch)`.
fn tee_half(host: &Section, br: &Section) -> (f64, f64) {
    ((0.5 * section_max(br) + 0.25 * section_max(host)).max(25.0), (0.5 * section_max(host) + 0.25 * section_max(br)).max(25.0))
}

/// a reducer's length (ducts: 15° a side, at least 150 mm; pipes: the bigger size, at least 38).
fn reducer_len(a: &Section, b: &Section, pipe: bool) -> f64 {
    if pipe {
        section_max(a).max(section_max(b)).max(38.0)
    } else {
        let d = (a.w - b.w).abs().max((h_or_w(a) - h_or_w(b)).abs());
        (d / 2.0 / 15.0_f64.to_radians().tan()).max(150.0)
    }
}

/// `lineLength(points)`.
pub fn line_length(points: &[[f64; 3]]) -> f64 {
    length_of(points)
}

/// `sliceLine(points, s0, s1)`: the polyline between two distances along it.
pub fn slice_line(points: &[[f64; 3]], s0: f64, s1: f64) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = Vec::new();
    let mut acc = 0.0;
    let at = |a: [f64; 3], b: [f64; 3], t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    for i in 1..points.len() {
        let a = points[i - 1];
        let b = points[i];
        let l = (b[0] - a[0]).hypot(b[1] - a[1]).hypot(b[2] - a[2]);
        let lo = acc;
        let hi = acc + l;
        if hi >= s0 - 1e-9 && lo <= s1 + 1e-9 && l > 0.0 {
            if out.is_empty() {
                out.push(at(a, b, ((s0 - lo) / l).max(0.0)));
            }
            if hi <= s1 + 1e-9 {
                out.push(b);
            } else {
                out.push(at(a, b, (s1 - lo) / l));
                break;
            }
        }
        acc = hi;
    }
    let mut dedup: Vec<[f64; 3]> = Vec::new();
    for q in out {
        let keep = match dedup.last() {
            None => true,
            Some(p) => (q[0] - p[0]).hypot(q[1] - p[1]).hypot(q[2] - p[2]) > 1e-6,
        };
        if keep {
            dedup.push(q);
        }
    }
    dedup
}

/// `boxOfLeg(a, b, half)`.
pub fn box_of_leg(a: [f64; 3], b: [f64; 3], half: [f64; 3]) -> Box3 {
    let mut min = [0.0; 3];
    let mut max = [0.0; 3];
    for k in 0..3 {
        min[k] = a[k].min(b[k]) - half[k];
        max[k] = a[k].max(b[k]) + half[k];
    }
    Box3 { min, max }
}

/// `selfOverlaps(points, tol)`: does an orthogonal polyline run over itself? Touching at a corner is fine.
pub fn self_overlaps(points: &[[f64; 3]], tol: f64) -> bool {
    let ls = legs_of(points);
    for i in 0..ls.len() {
        for j in (i + 2)..ls.len() {
            let a = &ls[i];
            let b = &ls[j];
            let mut hit = true;
            for k in 0..3 {
                let alo = a.a[k].min(a.b[k]);
                let ahi = a.a[k].max(a.b[k]);
                let blo = b.a[k].min(b.b[k]);
                let bhi = b.a[k].max(b.b[k]);
                if ahi.min(bhi) - alo.max(blo) < -tol {
                    hit = false;
                    break;
                }
            }
            if hit {
                return true;
            }
        }
    }
    false
}

fn manhattan(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
}

fn lead_of(p: [f64; 3], out: [f64; 3], l: f64) -> [f64; 3] {
    [p[0] + out[0] * l, p[1] + out[1] * l, p[2] + out[2] * l]
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetworkSource {
    pub p: [f64; 3],
    pub out: [f64; 3],
    pub section: Option<Section>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetworkTerminal {
    pub id: String,
    pub p: [f64; 3],
    pub out: [f64; 3],
    pub flow: f64,
    pub section: Option<Section>,
}

/// The `routeNetwork(opt)` input. `size_for` is the host's sizing rule (BimCraft: equal friction).
pub struct NetworkOpts {
    pub source: NetworkSource,
    pub terminals: Vec<NetworkTerminal>,
    pub obstacles: Vec<Box3>,
    pub clearance: Option<f64>,
    pub bend_radius: Option<Box<dyn Fn(&Section) -> f64>>,
    pub pipe: bool,
    pub flat: bool,
    pub levels: Vec<f64>,
    pub bend_cost: Option<f64>,
    pub climb_cost: Option<f64>,
    pub max_nodes: Option<usize>,
    pub tries: Option<usize>,
}

impl NetworkOpts {
    pub fn new(source: NetworkSource, terminals: Vec<NetworkTerminal>, obstacles: Vec<Box3>) -> NetworkOpts {
        NetworkOpts {
            source,
            terminals,
            obstacles,
            clearance: None,
            bend_radius: None,
            pipe: false,
            flat: false,
            levels: Vec::new(),
            bend_cost: None,
            climb_cost: None,
            max_nodes: None,
            tries: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FailedTerminal {
    pub id: Option<String>,
    pub error: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetworkRun {
    /// "main" | "branch"
    pub role: &'static str,
    /// path index of its centre line
    pub path: usize,
    pub points: Vec<[f64; 3]>,
    pub section: Section,
    pub flow: f64,
    /// "source" | "tee" | "joint"
    pub start: &'static str,
    /// "terminal" | "joint"
    pub end: &'static str,
    pub terminal: Option<String>,
    /// path index of the main, for a branch
    pub host: Option<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetworkPath {
    pub role: &'static str,
    pub points: Vec<[f64; 3]>,
    pub terminal: Option<String>,
    pub route_section: Section,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetworkTee {
    pub branch: usize,
    pub at: [f64; 3],
    pub leg: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NetworkResult {
    pub ok: bool,
    pub runs: Vec<NetworkRun>,
    pub paths: Vec<NetworkPath>,
    pub tees: Vec<NetworkTee>,
    pub length: f64,
    pub bends: usize,
    pub failed: Vec<FailedTerminal>,
    pub notes: Vec<String>,
    pub clash: bool,
}

struct MainPath<'a> {
    points: Vec<[f64; 3]>,
    terminal: &'a str,
    route_section: Section,
}

struct Tee {
    branch: usize,
    s: f64,
    leg: usize,
    at: [f64; 3],
    sec: Section,
    m: f64,
    flow: f64,
}

#[derive(Clone)]
struct Cand {
    li: usize,
    s: f64,
    p: [f64; 3],
    d: f64,
    ax: usize,
}

struct Best {
    cost: f64,
    pts: Vec<[f64; 3]>,
    c: Cand,
    length: f64,
    bends: usize,
}

/// `routeNetwork(opt)`: the network of runs from one source to its terminals.
pub fn route_network(opt: &NetworkOpts, size_for: &dyn Fn(f64) -> Section) -> NetworkResult {
    let clear = opt.clearance.filter(|v| v.is_finite()).unwrap_or(25.0);
    let radius = |s: &Section| -> f64 {
        match &opt.bend_radius {
            Some(f) => f(s),
            None => bend_radius_of(s),
        }
    };
    let pipe = opt.pipe;
    let obstacles: Vec<Box3> = opt.obstacles.clone();
    let terms: Vec<&NetworkTerminal> =
        opt.terminals.iter().filter(|t| t.flow.is_finite() && t.flow > 0.0 && t.out.iter().any(|v| *v != 0.0)).collect();
    let total: f64 = terms.iter().map(|t| t.flow).sum();
    let mut failed: Vec<FailedTerminal> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    let done = |failed: Vec<FailedTerminal>, notes: Vec<String>| NetworkResult {
        ok: false,
        runs: Vec::new(),
        paths: Vec::new(),
        tees: Vec::new(),
        length: 0.0,
        bends: 0,
        failed,
        notes,
        clash: false,
    };
    if terms.is_empty() {
        return done(vec![FailedTerminal { id: None, error: "no-terminals".into() }], notes);
    }
    let main_sec = opt.source.section.clone().unwrap_or_else(|| size_for(total));
    let term_sec = |t: &NetworkTerminal| t.section.clone().unwrap_or_else(|| size_for(t.flow));
    let flat = opt.flat;
    let max_nodes = opt.max_nodes.filter(|v| *v > 0).unwrap_or(3_000_000);
    let clear_of = |sec: &Section| half_of(sec).map(|v| v + clear);
    let leg_of = |sec: &Section| 2.0 * radius(sec) + 50.0;
    let bend_cost = |sec: &Section| match opt.bend_cost {
        Some(v) if v.is_finite() => v,
        _ => 4.0 * section_max(sec) + 200.0,
    };
    let apply_common = |ro: &mut RouteOpts| {
        ro.flat = flat;
        ro.levels = opt.levels.clone();
        ro.climb_cost = opt.climb_cost.filter(|v| v.is_finite());
        ro.max_nodes = Some(max_nodes);
    };

    // ---- 1. the main: to the terminal farthest from the source ----
    let src_lead = lead_of(opt.source.p, opt.source.out, 1.0);
    let mut order: Vec<(usize, &NetworkTerminal, f64)> = terms.iter().enumerate().map(|(i, t)| (i, *t, manhattan(src_lead, t.p))).collect();
    order.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
    let first = order[0].1;
    let mut reach: Vec<Box3> = Vec::new();
    for (_, t, _) in order.iter().skip(1) {
        let bs = term_sec(t);
        let l = tee_half(&main_sec, &bs).1 + radius(&bs) + 50.0;
        let end = lead_of(t.p, t.out, l);
        reach.push(box_of_leg(t.p, end, half_of(&bs)));
    }
    let mut ro = RouteOpts::new(opt.source.p, opt.source.out, first.p, first.out, section_max(&main_sec));
    ro.obstacles = obstacles.clone();
    ro.obstacles.extend(reach);
    ro.clearance = Some(Clearance::Xyz(clear_of(&main_sec)));
    ro.min_leg = Some(leg_of(&main_sec));
    ro.lead = Some(Lead::Scalar(radius(&main_sec) + 50.0));
    apply_common(&mut ro);
    ro.bend_cost = Some(bend_cost(&main_sec));
    let r_main = route(&ro);
    if !r_main.ok {
        return done(vec![FailedTerminal { id: Some(first.id.clone()), error: r_main.error.unwrap_or("no-route").to_string() }], notes);
    }
    let main = MainPath { points: r_main.points, terminal: &first.id, route_section: main_sec.clone() };
    let mut paths: Vec<NetworkPath> = vec![NetworkPath {
        role: "main",
        points: main.points.clone(),
        terminal: Some(main.terminal.to_string()),
        route_section: main.route_section.clone(),
    }];
    let mut tees: Vec<Tee> = Vec::new();
    let main_legs = legs_of(&main.points);
    let mut leg_start: Vec<f64> = Vec::new();
    {
        let mut acc = 0.0;
        for l in &main_legs {
            leg_start.push(acc);
            acc += l.len;
        }
    }

    // ---- 2. every other terminal onto the main ----
    let half = half_of(&main_sec);
    for (_, t, _) in order.iter().skip(1) {
        let bs = term_sec(t);
        let (m, mb) = tee_half(&main_sec, &bs);
        let lead = radius(&bs) + 50.0;
        let lead_tee = mb + radius(&bs) + 50.0;
        let tl = lead_of(t.p, t.out, lead);
        let mut cands: Vec<Cand> = Vec::new();
        for (li, l) in main_legs.iter().enumerate() {
            let ax = match l.axis {
                "x" => 0,
                "y" => 1,
                _ => 2,
            };
            let sgn = if l.b[ax] - l.a[ax] < 0.0 { -1.0 } else { 1.0 };
            let r_main = radius(&main_sec);
            let end_room = |end: bool| -> f64 {
                if end {
                    if li == main_legs.len() - 1 { 0.0 } else { r_main }
                } else if li == 0 {
                    0.0
                } else {
                    r_main
                }
            };
            let lo = end_room(false) + m + 50.0;
            let hi = l.len - end_room(true) - m - 50.0;
            if hi < lo {
                continue;
            }
            let want = lo.max(hi.min((tl[ax] - l.a[ax]) * sgn));
            let mut ss: Vec<f64> = Vec::new();
            for v in [want, lo, hi, (lo + hi) / 2.0] {
                let r = v.round();
                if !ss.contains(&r) {
                    ss.push(r);
                }
            }
            for s in ss {
                let big_s = leg_start[li] + s;
                if tees.iter().any(|x| (x.s - big_s).abs() < x.m + m + 50.0) {
                    continue;
                }
                let mut p = l.a;
                p[ax] = l.a[ax] + sgn * s;
                cands.push(Cand { li, s: big_s, p, d: manhattan(p, tl), ax });
            }
        }
        cands.sort_by(|a, b| a.d.partial_cmp(&b.d).unwrap_or(std::cmp::Ordering::Equal));
        let tries = opt.tries.filter(|v| *v > 0).unwrap_or(6);
        let mut best: Option<Best> = None;
        let mut last_err: String = if cands.is_empty() { "no-place".into() } else { "no-route".into() };
        for c in cands.iter().take(tries) {
            let mut own: Vec<Box3> = Vec::new();
            let clear_bs = clear_of(&bs);
            let win = half[c.ax] + clear_bs[c.ax] + 1.0;
            for (li, l) in main_legs.iter().enumerate() {
                if li != c.li {
                    own.push(box_of_leg(l.a, l.b, half));
                } else {
                    let dir = if l.b[c.ax] - l.a[c.ax] < 0.0 { -1.0 } else { 1.0 };
                    let mut p0 = c.p;
                    let mut p1 = c.p;
                    p0[c.ax] -= dir * win;
                    p1[c.ax] += dir * win;
                    own.push(box_of_leg(l.a, p0, half));
                    own.push(box_of_leg(p1, l.b, half));
                }
            }
            for p in paths.iter().skip(1) {
                let ph = half_of(&p.route_section);
                for l in legs_of(&p.points) {
                    own.push(box_of_leg(l.a, l.b, ph));
                }
            }
            let nk = if flat { 2 } else { 3 };
            for k in 0..nk {
                if k == c.ax {
                    continue;
                }
                for sgn in [1.0_f64, -1.0_f64] {
                    let mut out = [0.0; 3];
                    out[k] = sgn;
                    let mut ro = RouteOpts::new(t.p, t.out, c.p, out, section_max(&bs));
                    ro.obstacles = obstacles.clone();
                    ro.obstacles.extend(own.clone());
                    ro.clearance = Some(Clearance::Xyz(clear_bs));
                    ro.min_leg = Some(leg_of(&bs));
                    ro.lead = Some(Lead::Range(lead, lead_tee));
                    apply_common(&mut ro);
                    ro.bend_cost = Some(bend_cost(&bs));
                    let r = route(&ro);
                    if !r.ok {
                        last_err = r.error.unwrap_or("no-route").to_string();
                        continue;
                    }
                    let mut pts = r.points.clone();
                    pts.reverse();
                    let host_box = box_of_leg(main_legs[c.li].a, main_legs[c.li].b, half);
                    if pts.len() > 2
                        && crate::mep_route::hits_obstacle(
                            &pts[1..],
                            &[host_box],
                            clear_bs.iter().copied().fold(f64::INFINITY, f64::min) - 1.0,
                        )
                    {
                        last_err = "no-route".into();
                        continue;
                    }
                    if self_overlaps(&pts, 1.0) {
                        last_err = "no-route".into();
                        continue;
                    }
                    let cost = r.length + r.bends as f64 * bend_cost(&bs);
                    if best.as_ref().is_none_or(|b| cost < b.cost - 1e-6) {
                        best = Some(Best { cost, pts, c: c.clone(), length: r.length, bends: r.bends });
                    }
                }
            }
        }
        let Some(best) = best else {
            failed.push(FailedTerminal { id: Some(t.id.clone()), error: last_err });
            continue;
        };
        let branch_idx = paths.len();
        paths.push(NetworkPath { role: "branch", points: best.pts, terminal: Some(t.id.clone()), route_section: bs.clone() });
        tees.push(Tee { branch: branch_idx, s: best.c.s, leg: best.c.li, at: best.c.p, sec: bs, m, flow: t.flow });
        let _ = (best.length, best.bends);
    }

    // ---- 3. the main in pieces, sized by what it still carries ----
    tees.sort_by(|a, b| a.s.partial_cmp(&b.s).unwrap_or(std::cmp::Ordering::Equal));
    let reached: Vec<&NetworkTerminal> = paths
        .iter()
        .filter_map(|p| {
            let id = p.terminal.as_ref()?;
            terms.iter().find(|t| &t.id == id).copied()
        })
        .collect();
    let first_flow = reached.first().map(|t| t.flow).unwrap_or(0.0);
    let mut carried = first_flow + tees.iter().map(|x| x.flow).sum::<f64>();
    let mut runs: Vec<NetworkRun> = Vec::new();
    let main_len = length_of(&main.points);
    let mut piece_start = 0.0;
    let mut cur = main_sec.clone();
    let mut start_kind: &'static str = "source";
    for i in 0..tees.len() {
        let x = &tees[i];
        carried -= x.flow;
        let left = &tees[(i + 1)..];
        let want = if !left.is_empty() {
            size_for(carried)
        } else {
            reached.first().and_then(|t| t.section.clone()).unwrap_or_else(|| size_for(carried))
        };
        if same_sec(&want, &cur) || !fits(&want, &cur) {
            continue;
        }
        let lr = reducer_len(&cur, &want, pipe);
        let cut = x.s + x.m + lr + 50.0;
        let leg = &main_legs[x.leg];
        let leg_end = leg_start[x.leg] + leg.len - if x.leg == main_legs.len() - 1 { 0.0 } else { radius(&cur) };
        let next = left.first();
        let mut at: Option<f64> = Some(cut);
        if cut + 50.0 > leg_end || next.is_some_and(|n| cut + 50.0 + n.m > n.s) {
            at = None;
            if left.is_empty() {
                let mut acc = 0.0;
                for li in 0..main_legs.len() {
                    acc += main_legs[li].len;
                    if li < x.leg || acc < x.s + x.m + 50.0 {
                        continue;
                    }
                    if let Some(nl) = main_legs.get(li + 1) {
                        let extra = if li + 1 == main_legs.len() - 1 { 0.0 } else { radius(&want) };
                        if nl.len >= lr + 50.0 + extra {
                            at = Some(acc);
                            break;
                        }
                    }
                }
            }
            if at.is_none() {
                notes.push("reducer-skipped".into());
                continue;
            }
        }
        let at = at.unwrap_or(main_len);
        runs.push(NetworkRun {
            role: "main",
            path: 0,
            points: slice_line(&main.points, piece_start, at),
            section: cur.clone(),
            flow: 0.0,
            start: start_kind,
            end: "joint",
            terminal: None,
            host: None,
        });
        piece_start = at;
        cur = want;
        start_kind = "joint";
    }
    runs.push(NetworkRun {
        role: "main",
        path: 0,
        points: slice_line(&main.points, piece_start, main_len),
        section: cur.clone(),
        flow: 0.0,
        start: start_kind,
        end: "terminal",
        terminal: Some(main.terminal.to_string()),
        host: None,
    });
    {
        let mut f = first_flow + tees.iter().map(|x| x.flow).sum::<f64>();
        let mut si = 0.0;
        let tee_list: Vec<(f64, f64)> = tees.iter().map(|x| (x.s, x.flow)).collect();
        let n_main = runs.len();
        for r in runs.iter_mut().take(n_main) {
            r.flow = f;
            let end_s = si + length_of(&r.points);
            f -= tee_list.iter().filter(|(s, _)| *s >= si && *s < end_s).map(|(_, fl)| *fl).sum::<f64>();
            si = end_s;
        }
    }
    for x in &tees {
        let path = &paths[x.branch];
        runs.push(NetworkRun {
            role: "branch",
            path: x.branch,
            points: path.points.clone(),
            section: x.sec.clone(),
            flow: x.flow,
            start: "tee",
            end: "terminal",
            terminal: path.terminal.clone(),
            host: Some(0),
        });
    }

    // the promise, checked: no centre line comes within its half size + clearance of an obstacle (the boxes a route's
    // own ends sit in — the equipment it starts or ends on — are left out of that check)
    let in_box = |q: [f64; 3], o: Box3| -> bool { (0..3).all(|k| q[k] >= o.min[k] - 1e-6 && q[k] <= o.max[k] + 1e-6) };
    let mut clash = false;
    for p in &paths {
        let c = clear_of(&p.route_section).iter().copied().fold(f64::INFINITY, f64::min) - 1.0;
        let first = p.points.first().copied().unwrap_or([0.0; 3]);
        let last = p.points.last().copied().unwrap_or([0.0; 3]);
        let grown = |o: &Box3| Box3 { min: [o.min[0] - c, o.min[1] - c, o.min[2] - c], max: [o.max[0] + c, o.max[1] + c, o.max[2] + c] };
        let filtered: Vec<Box3> = obstacles
            .iter()
            .filter(|o| {
                let g = grown(o);
                !(in_box(first, g) || in_box(last, g))
            })
            .copied()
            .collect();
        if crate::mep_route::hits_obstacle(&p.points, &filtered, c) {
            clash = true;
            break;
        }
    }
    let all: Vec<Vec<crate::mep_route::Leg3>> = paths.iter().map(|p| legs_of(&p.points)).collect();
    let length: f64 = all.iter().flatten().map(|l| l.len).sum();
    let bends: usize = all.iter().map(|l| l.len().saturating_sub(1)).sum();
    let mut uniq_notes: Vec<String> = Vec::new();
    for n in notes {
        if !uniq_notes.contains(&n) {
            uniq_notes.push(n);
        }
    }
    NetworkResult {
        ok: true,
        runs,
        paths,
        tees: tees.iter().map(|x| NetworkTee { branch: x.branch, at: x.at, leg: x.leg }).collect(),
        length,
        bends,
        failed,
        notes: uniq_notes,
        clash,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box3(min: [f64; 3], max: [f64; 3]) -> Box3 {
        Box3 { min, max }
    }

    fn size_for(q: f64) -> Section {
        if q <= 150.0 { Section::round(250.0) } else { Section::rect((q / 25.0).round().mul_add(25.0, 0.0).max(250.0), 250.0) }
    }

    #[test]
    fn routes_a_three_diffuser_network_like_the_js_oracle() {
        // the oracle values come from node tests/lib/mep-route (routeNetwork on the 3-diffuser network)
        assert_eq!(section_max(&Section { shape: "oval".into(), w: 300.0, h: 150.0 }), 300.0);
        assert_eq!(bend_radius_of(&Section::round(250.0)), 375.0);
        assert_eq!(bend_radius_of(&Section::rect(300.0, 100.0)), 300.0);
        assert_eq!(box_of_leg([0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [50.0, 50.0, 50.0]), box3([-50.0, -50.0, -50.0], [150.0, 50.0, 50.0]));
        let p = [[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0]];
        assert_eq!(slice_line(&p, 400.0, 1200.0), vec![[400.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 200.0, 0.0]]);
        assert_eq!(line_length(&slice_line(&p, 0.0, 1500.0)), 1500.0);
        assert_eq!(slice_line(&p, 0.0, 1500.0).len(), 3);
        assert!(!self_overlaps(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0], [2000.0, 1000.0, 0.0]], 1.0));
        assert!(self_overlaps(
            &[[0.0, 0.0, 0.0], [0.0, 1000.0, 0.0], [-500.0, 1000.0, 0.0], [-500.0, 500.0, 0.0], [500.0, 500.0, 0.0]],
            1.0
        ));
        assert!(self_overlaps(
            &[[0.0, 0.0, 0.0], [0.0, 1000.0, 0.0], [500.0, 1000.0, 0.0], [500.0, 2000.0, 0.0], [0.0, 2000.0, 0.0], [0.0, 200.0, 0.0]],
            1.0
        ));

        let obstacles = vec![
            box3([0.0, 0.0, -200.0], [14000.0, 8000.0, 0.0]),
            box3([0.0, 0.0, 4000.0], [14000.0, 8000.0, 4200.0]),
            box3([-150.0, -150.0, 0.0], [0.0, 8150.0, 4200.0]),
            box3([14000.0, -150.0, 0.0], [14150.0, 8150.0, 4200.0]),
            box3([0.0, -150.0, 0.0], [14000.0, 0.0, 4200.0]),
            box3([0.0, 8000.0, 0.0], [14000.0, 8150.0, 4200.0]),
            box3([4950.0, 0.0, 0.0], [5050.0, 8000.0, 2600.0]),
            box3([5000.0, 3950.0, 0.0], [14000.0, 4050.0, 2600.0]),
            box3([9450.0, 0.0, 0.0], [9550.0, 4000.0, 2600.0]),
            box3([6000.0, 0.0, 3600.0], [6300.0, 8000.0, 4000.0]),
            box3([800.0, 3400.0, 0.0], [3250.0, 4600.0, 1500.0]),
        ];
        let round = Section::round(250.0);
        let terminals = vec![
            NetworkTerminal {
                id: "D1".into(),
                p: [7250.0, 2000.0, 2575.0],
                out: [0.0, 0.0, 1.0],
                flow: 150.0,
                section: Some(round.clone()),
            },
            NetworkTerminal {
                id: "D2".into(),
                p: [11750.0, 2000.0, 2575.0],
                out: [0.0, 0.0, 1.0],
                flow: 150.0,
                section: Some(round.clone()),
            },
            NetworkTerminal { id: "D3".into(), p: [9500.0, 6000.0, 2575.0], out: [0.0, 0.0, 1.0], flow: 150.0, section: Some(round) },
        ];
        let src = NetworkSource { p: [3250.0, 4000.0, 1325.0], out: [1.0, 0.0, 0.0], section: Some(Section::rect(450.0, 250.0)) };
        let opt = NetworkOpts::new(src.clone(), terminals.clone(), obstacles.clone());
        let n = route_network(&opt, &size_for);
        assert!(n.ok);
        assert!(n.failed.is_empty(), "{:?}", n.failed);
        assert!(n.notes.is_empty());
        assert!(!n.clash);
        assert_eq!((n.length, n.bends), (18500.0, 6));
        let mains: Vec<&NetworkRun> = n.runs.iter().filter(|r| r.role == "main").collect();
        let branches: Vec<&NetworkRun> = n.runs.iter().filter(|r| r.role == "branch").collect();
        assert_eq!(branches.len(), 2);
        assert!(mains.len() >= 2);
        assert_eq!(mains[0].start, "source");
        assert_eq!(mains[0].section, Section::rect(450.0, 250.0));
        assert_eq!(mains.last().unwrap().end, "terminal");
        let flows: Vec<f64> = mains.iter().map(|r| r.flow).collect();
        assert_eq!(flows, vec![450.0, 300.0, 150.0]);
        let secs: Vec<(String, f64)> = mains.iter().map(|r| (r.section.shape.clone(), r.section.w)).collect();
        assert_eq!(secs, vec![("rect".to_string(), 450.0), ("rect".to_string(), 300.0), ("round".to_string(), 250.0)]);
        // the oracle's first main piece and branch ends
        assert_eq!(
            mains[0].points,
            vec![[3250.0, 4000.0, 1325.0], [4700.0, 4000.0, 1325.0], [4700.0, 4000.0, 3262.5], [7817.4038105676655, 4000.0, 3262.5]]
        );
        for (i, r) in mains.iter().enumerate().skip(1) {
            let prev = mains[i - 1].points.last().unwrap();
            let first = r.points.first().unwrap();
            assert!((prev[0] - first[0]).abs() < 1e-6 && (prev[1] - first[1]).abs() < 1e-6 && (prev[2] - first[2]).abs() < 1e-6);
        }
        for b in &branches {
            let last = b.points.last().unwrap();
            let t = terminals.iter().find(|t| Some(&t.id) == b.terminal.as_ref()).unwrap();
            for (k, v) in last.iter().enumerate() {
                assert!((*v - t.p[k]).abs() < 1e-6);
            }
        }
        let ends: std::collections::BTreeSet<String> =
            n.runs.iter().filter(|r| r.end == "terminal").filter_map(|r| r.terminal.clone()).collect();
        assert_eq!(ends.len(), 3);
        // same input → same network
        let again = route_network(&opt, &size_for);
        assert_eq!(again.runs, n.runs);

        // a terminal inside the beam is listed as failed; the rest is still made
        let mut with_x = terminals.clone();
        with_x.push(NetworkTerminal { id: "X".into(), p: [6150.0, 4000.0, 3800.0], out: [0.0, 0.0, 1.0], flow: 100.0, section: None });
        let blocked = route_network(&NetworkOpts::new(src, with_x, obstacles), &size_for);
        assert!(blocked.ok);
        assert_eq!(blocked.failed.len(), 1);
        assert_eq!(blocked.failed[0].id.as_deref(), Some("X"));
        assert_eq!(blocked.runs.iter().filter(|r| r.end == "terminal").count(), 3);
    }

    #[test]
    fn empty_terminals_are_reported() {
        let opt = NetworkOpts::new(NetworkSource { p: [0.0; 3], out: [1.0, 0.0, 0.0], section: None }, Vec::new(), Vec::new());
        let r = route_network(&opt, &size_for);
        assert!(!r.ok);
        assert_eq!(r.failed, vec![FailedTerminal { id: None, error: "no-terminals".into() }]);
    }
}
