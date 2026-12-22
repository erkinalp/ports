//! mep-route/water.js — domestic cold and hot water on the MEP.1 router (0.10 MEP.3). DOM-free, app-free. No second
//! router (`route_network` with `pipe: true`) and no second hydraulics: demand, friction and fitting losses are the
//! host's functions (BimCraft: `mep_flow` demandFor, hazenWilliams, PIPE_K), so the numbers stay where they are
//! labelled. A branched supply from one source is series arithmetic along each path, which is what is done here (a
//! loop is a fixed-flow return line, sized by the person's own size).
//!
//! `plan_water(opt)`:
//!   - the fixtures' supply units are added up along the network; `size_by(units)` is the first size whose velocity
//!     `Q / (π id²/4)` does not exceed `vmax` (else none: 'too-big');
//!   - `route_network` (`pipe: true`) routes the runs from the source to the terminals;
//!   - each path: friction along the main up to the branch's arc + the branch's own, bends (elbows) and reducers
//!     (size changes along the main), the tee's branch loss, the static head, and — with `pressure` — the pressure at
//!     the fixture (`'low-pressure'` with the kPa it is short); the `worst` path is the lowest pressure;
//!   - `loop` (hot water recirculation): a return line teed off the hot pipe just short of the furthest connector
//!     (take-offs tried on the furthest path first, each a straight leg's ends and the two directions across it,
//!     at most 24 tries), routed back to `loop.to` avoiding the supply pipes (the host leg opened at the tee), the
//!     person's `loop.check` accepted;
//!   - `schedule`: length per size; `clash`: the runs against the obstacles (an obstacle a connector sits in or
//!     beside, 1e-6, is left out);
//!   - `relax`: another system's pipes (hot beside cold) leave out the boxes a connector of this one sits in or
//!     beside (150 mm).
//! `boxes_of_runs(runs, extra, snap)`: the boxes of runs' straight legs as obstacles (snap rounds every face outwards
//! to a multiple of it). `hot_from(p, offset)`: a hot connector next to a cold one, offset mm along X (default 100).

use crate::mep_route::{Box3, Clearance, Lead, RouteOpts, hits_obstacle, legs_of, length_of, route};
use crate::mep_route_gravity::arc_of;
use crate::mep_route_network::{NetworkOpts, NetworkSource, NetworkTerminal, Section, route_network};

const G: f64 = 9.80665;

/// A water size the host offers: its key, its outside diameter (mm) and its inside diameter (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterSize {
    pub key: String,
    pub od: f64,
    pub id: f64,
}

/// The fitting loss coefficients the host gives (`K`: elbow, tee_run, tee_branch, reducer).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WaterK {
    pub elbow: f64,
    pub tee_run: f64,
    pub tee_branch: f64,
    pub reducer: f64,
}

/// The host's rules: sizes (smallest first), demand(units) → m³/s, friction(Q, D, C) → Pa/m, C (default 130),
/// K (default 0), vmax (m/s) and ρ (default 998.2 kg/m³).
pub struct WaterRules<'a> {
    pub sizes: Vec<WaterSize>,
    pub demand: &'a dyn Fn(f64) -> f64,
    pub friction: &'a dyn Fn(f64, f64, f64) -> f64,
    pub c: Option<f64>,
    pub k: Option<WaterK>,
    pub vmax: f64,
    pub rho: Option<f64>,
}

impl WaterRules<'_> {
    fn rho(&self) -> f64 {
        self.rho.unwrap_or(998.2)
    }
    fn last(&self) -> WaterSize {
        self.sizes.last().cloned().unwrap_or_default()
    }
    fn size_by(&self, units: f64) -> Option<WaterSize> {
        let q = (self.demand)(units);
        self.sizes.iter().find(|s| q / (std::f64::consts::PI * (s.id / 1000.0).powi(2) / 4.0) <= self.vmax + 1e-9).cloned()
    }
    /// The size of a run at the flow the network sized it with (the `sizeFor` rule).
    fn size_of_run(&self, flow: f64) -> WaterSize {
        self.size_by(flow).unwrap_or_else(|| self.last())
    }
}

/// The supply's place and the direction it faces (with an optional section).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterSource {
    pub p: [f64; 3],
    pub out: [f64; 3],
    pub section: Option<Section>,
}

/// A fixture to supply: its connector, the direction it faces and its supply units.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterFixture {
    pub id: String,
    pub p: [f64; 3],
    pub out: [f64; 3],
    pub units: f64,
}

/// The pressure check: kPa at the source, kPa required at a fixture (default 0).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterPressure {
    pub source: f64,
    pub required: Option<f64>,
}

/// Where a recirculation line ends (the heater's return port).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterLoopTo {
    pub p: [f64; 3],
    pub out: [f64; 3],
}

/// The recirculation line's options: its end, its size key and the host's fitting-layout check.
pub struct WaterLoopOpt<'a> {
    pub to: WaterLoopTo,
    pub size: String,
    pub check: Option<&'a dyn Fn(&[WaterRun]) -> bool>,
}

/// `plan_water`'s input.
pub struct WaterOpt<'a> {
    pub source: WaterSource,
    pub fixtures: Vec<WaterFixture>,
    pub obstacles: Vec<Box3>,
    pub pressure: Option<WaterPressure>,
    /// leave out another system's pipes near this system's connectors (150 mm)
    pub relax: Option<bool>,
    pub loop_opt: Option<WaterLoopOpt<'a>>,
    pub system: Option<String>,
    pub clearance: Option<f64>,
    pub levels: Vec<f64>,
    pub snap: Option<f64>,
    pub loop_system: Option<String>,
    pub rules: &'a WaterRules<'a>,
}

/// One run of the supply (or the return line): points, size, units and volumetric flow (m³/s).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterRun {
    /// "main" | "branch" | "loop"
    pub role: &'static str,
    pub points: Vec<[f64; 3]>,
    pub size: String,
    pub od: f64,
    pub id: f64,
    pub units: f64,
    pub flow: f64,
    pub terminal: Option<String>,
    pub system: String,
}

/// One path's numbers: length, bends, rise, friction (kPa), fittings (kPa), static (kPa), pressure (kPa) and velocity.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterPath {
    pub id: String,
    pub length: f64,
    pub bends: usize,
    pub rise: f64,
    pub friction: f64,
    pub fittings: f64,
    pub static_p: f64,
    pub pressure: Option<f64>,
    pub velocity: f64,
    pub ok: bool,
}

/// A failure: the fixture (or 'loop') id, the key, and the kPa short for 'low-pressure'.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterFailed {
    pub id: Option<String>,
    pub error: String,
    pub short: Option<f64>,
}

/// The recirculation line taken: the run and where it left the hot pipe.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterLoopOut {
    pub run: WaterRun,
    pub takeoff: [f64; 3],
}

/// One size's length in the schedule.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScheduleRow {
    pub size: String,
    pub length: f64,
}

/// `plan_water(opt)`'s answer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterPlan {
    pub ok: bool,
    pub runs: Vec<WaterRun>,
    pub paths: Vec<WaterPath>,
    pub worst: Option<WaterPath>,
    pub failed: Vec<WaterFailed>,
    pub notes: Vec<String>,
    pub clash: bool,
    pub loop_out: Option<WaterLoopOut>,
    pub schedule: Vec<ScheduleRow>,
    pub net_ok: bool,
}

/// `boxesOfRuns(runs, extra, snap)`: the boxes of the runs' straight legs as obstacles (snap rounds every face outwards).
pub fn boxes_of_runs(runs: &[(&[[f64; 3]], f64)], extra: f64, snap: f64) -> Vec<Box3> {
    let lo = |v: f64| if snap != 0.0 { (v / snap).floor() * snap } else { v };
    let hi = |v: f64| if snap != 0.0 { (v / snap).ceil() * snap } else { v };
    let mut out: Vec<Box3> = Vec::new();
    for (points, od) in runs {
        let h = (if *od != 0.0 { *od } else { 20.0 }) / 2.0 + extra;
        for l in legs_of(points) {
            out.push(Box3 {
                min: [
                    lo(crate::js::min(l.a[0], l.b[0]) - h),
                    lo(crate::js::min(l.a[1], l.b[1]) - h),
                    lo(crate::js::min(l.a[2], l.b[2]) - h),
                ],
                max: [
                    hi(crate::js::max(l.a[0], l.b[0]) + h),
                    hi(crate::js::max(l.a[1], l.b[1]) + h),
                    hi(crate::js::max(l.a[2], l.b[2]) + h),
                ],
            });
        }
    }
    out
}

/// `hotFrom(p, offset)`: a hot connector next to a cold one, offset mm along X (default 100).
pub fn hot_from(p: [f64; 3], offset: Option<f64>) -> [f64; 3] {
    [p[0] + offset.unwrap_or(100.0), p[1], p[2]]
}

fn dot(d: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    d[0] * (a[0] - b[0]) + d[1] * (a[1] - b[1]) + d[2] * (a[2] - b[2])
}

fn near(b: &Box3, q: [f64; 3]) -> bool {
    (0..3).all(|k| q[k] >= b.min[k] - 200.0 && q[k] <= b.max[k] + 200.0)
}

struct Entry {
    id: String,
    s: f64,
    run: Option<usize>,
}

struct LoopResult {
    ok: bool,
    run: WaterRun,
    error: &'static str,
}

/// `returnLine`: the recirculation line teed off the hot pipe a little short of the furthest connector.
fn return_line(opt: &WaterOpt, runs: &[WaterRun], obstacles: &[Box3], entries: &[Entry]) -> LoopResult {
    let rules = opt.rules;
    let Some(lp) = &opt.loop_opt else {
        return LoopResult { ok: false, run: WaterRun::default(), error: "no-route" };
    };
    let sz = rules.sizes.iter().find(|s| s.key == lp.size).cloned().unwrap_or_else(|| rules.sizes[0].clone());
    let to = &lp.to;
    let clear = sz.od / 2.0 + 25.0;
    let main_last = runs.iter().rposition(|r| r.role == "main");
    // hosts: the furthest path's run first, then the rest of the runs
    let mut ordered: Vec<&Entry> = entries.iter().collect();
    ordered.sort_by(|a, b| b.s.partial_cmp(&a.s).unwrap_or(std::cmp::Ordering::Equal));
    let mut hosts: Vec<usize> = Vec::new();
    for e in &ordered {
        let h = e.run.or(main_last).unwrap_or(0);
        if !hosts.contains(&h) {
            hosts.push(h);
        }
    }
    for i in 0..runs.len() {
        if !hosts.contains(&i) {
            hosts.push(i);
        }
    }
    let mut tries = 0usize;
    let mut error: &'static str = "no-route";
    for &hi in &hosts {
        let host = &runs[hi];
        let legs = legs_of(&host.points);
        for li in (0..legs.len()).rev() {
            let l = &legs[li];
            let ax = match l.axis {
                "x" => 0usize,
                "y" => 1,
                _ => 2,
            };
            let margin = crate::js::max(75.0, 3.0 * crate::js::max(host.od, sz.od));
            if l.len < 2.0 * margin {
                continue;
            }
            for back in [margin, l.len / 2.0] {
                let p = [
                    l.b[0] - (l.b[0] - l.a[0]) / l.len * back,
                    l.b[1] - (l.b[1] - l.a[1]) / l.len * back,
                    l.b[2] - (l.b[2] - l.a[2]) / l.len * back,
                ];
                // across the leg, toward the heater first
                let mut dirs: Vec<[f64; 3]> = Vec::new();
                for k in 0..3usize {
                    if k == ax {
                        continue;
                    }
                    for s in [1.0_f64, -1.0] {
                        let mut d = [0.0_f64; 3];
                        d[k] = s;
                        dirs.push(d);
                    }
                }
                dirs.sort_by(|a, b| dot(*b, to.p, p).partial_cmp(&dot(*a, to.p, p)).unwrap_or(std::cmp::Ordering::Equal));
                for out in dirs {
                    tries += 1;
                    if tries > 24 {
                        return LoopResult { ok: false, run: WaterRun::default(), error };
                    }
                    // the supply pipes, the host leg opened at the tee
                    let mut supply: Vec<([f64; 3], [f64; 3], f64)> = Vec::new();
                    for (ri, r) in runs.iter().enumerate() {
                        for x in legs_of(&r.points) {
                            if ri != hi || x.a != host.points[li] {
                                supply.push((x.a, x.b, r.od));
                            } else {
                                let u = [(x.b[0] - x.a[0]) / x.len, (x.b[1] - x.a[1]) / x.len, (x.b[2] - x.a[2]) / x.len];
                                let gap = clear + host.od;
                                let cut = x.len - back;
                                for (m, n) in [(0.0_f64, cut - gap), (cut + gap, x.len)] {
                                    if n > m {
                                        supply.push((
                                            [x.a[0] + u[0] * m, x.a[1] + u[1] * m, x.a[2] + u[2] * m],
                                            [x.a[0] + u[0] * n, x.a[1] + u[1] * n, x.a[2] + u[2] * n],
                                            r.od,
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    let mut boxes: Vec<Box3> = Vec::new();
                    for (a, b, od) in &supply {
                        let pts = [*a, *b];
                        boxes.extend(boxes_of_runs(&[(&pts[..], *od)], 0.0, 0.0));
                    }
                    let coarse: Vec<Box3> =
                        boxes_of_runs(&runs.iter().map(|r| (&r.points[..], r.od)).collect::<Vec<_>>(), 0.0, opt.snap.unwrap_or(0.0))
                            .into_iter()
                            .filter(|b| !near(b, p) && !near(b, to.p))
                            .collect();
                    let close: Vec<Box3> = boxes
                        .iter()
                        .filter(|b| {
                            (near(b, p) || near(b, to.p)) && !(0..3).all(|k| to.p[k] >= b.min[k] - clear && to.p[k] <= b.max[k] + clear)
                        })
                        .copied()
                        .collect();
                    let mut obs: Vec<Box3> = obstacles.to_vec();
                    obs.extend(coarse.iter().copied());
                    obs.extend(close.iter().copied());
                    let mut ro = RouteOpts::new(p, out, to.p, to.out, sz.od);
                    ro.obstacles = obs;
                    ro.clearance = Some(Clearance::Scalar(clear));
                    ro.lead = Some(Lead::Scalar(100.0));
                    ro.max_nodes = Some(3_000_000);
                    let found = route(&ro);
                    if !found.ok {
                        error = found.error.unwrap_or("no-route");
                        continue;
                    }
                    let run = WaterRun {
                        role: "loop",
                        points: found.points.clone(),
                        size: sz.key.clone(),
                        od: sz.od,
                        id: sz.id,
                        units: 0.0,
                        flow: 0.0,
                        terminal: None,
                        system: opt.loop_system.clone().unwrap_or_else(|| "hwr".to_string()),
                    };
                    if let Some(check) = lp.check {
                        let mut all: Vec<WaterRun> = runs.to_vec();
                        all.push(run.clone());
                        if !check(&all) {
                            error = "no-route";
                            continue;
                        }
                    }
                    return LoopResult { ok: true, run, error };
                }
            }
        }
    }
    LoopResult { ok: false, run: WaterRun::default(), error }
}

/// `planWater(opt)`: the whole supply of the cold (or hot) water: runs, paths with their hydraulics, the pressure
/// check, the recirculation line, the schedule and the clash.
pub fn plan_water(opt: &WaterOpt) -> WaterPlan {
    let rules = opt.rules;
    let rho = rules.rho();
    let mut failed: Vec<WaterFailed> = Vec::new();
    let fixtures: Vec<WaterFixture> = opt.fixtures.iter().filter(|f| f.units > 0.0).cloned().collect();
    if fixtures.is_empty() {
        return WaterPlan {
            ok: false,
            failed: vec![WaterFailed { id: None, error: "no-fixtures".into(), short: None }],
            ..WaterPlan::default()
        };
    }
    // `relax`: another system's pipes (hot beside cold) leave out the boxes a connector of this one sits in or beside
    let relax = opt.relax.unwrap_or(false);
    let mut pts: Vec<[f64; 3]> = vec![opt.source.p];
    pts.extend(fixtures.iter().map(|f| f.p));
    let obstacles: Vec<Box3> = opt
        .obstacles
        .iter()
        .copied()
        .filter(|o| !relax || !pts.iter().any(|q| (0..3).all(|k| q[k] >= o.min[k] - 150.0 && q[k] <= o.max[k] + 150.0)))
        .collect();
    let size_for = |units: f64| -> Section { Section::round(rules.size_of_run(units).od) };
    let terminals: Vec<NetworkTerminal> = fixtures
        .iter()
        .map(|f| NetworkTerminal {
            id: f.id.clone(),
            p: f.p,
            out: f.out,
            flow: f.units,
            section: Some(Section::round(rules.size_of_run(f.units).od)),
        })
        .collect();
    let mut nopts = NetworkOpts::new(
        NetworkSource { p: opt.source.p, out: opt.source.out, section: opt.source.section.clone() },
        terminals,
        obstacles.clone(),
    );
    nopts.pipe = true;
    nopts.clearance = Some(opt.clearance.unwrap_or(25.0));
    nopts.levels = opt.levels.clone();
    let net = route_network(&nopts, &size_for);
    if !net.ok {
        let failed: Vec<WaterFailed> =
            net.failed.iter().map(|f| WaterFailed { id: f.id.clone(), error: f.error.clone(), short: None }).collect();
        return WaterPlan { ok: false, failed, notes: net.notes.clone(), net_ok: false, ..WaterPlan::default() };
    }
    for f in &net.failed {
        failed.push(WaterFailed { id: f.id.clone(), error: f.error.clone(), short: None });
    }
    for f in &fixtures {
        if rules.size_by(f.units).is_none() {
            failed.push(WaterFailed { id: Some(f.id.clone()), error: "too-big".into(), short: None });
        }
    }
    let system = opt.system.clone().unwrap_or_else(|| "cw".to_string());
    let runs: Vec<WaterRun> = net
        .runs
        .iter()
        .map(|r| {
            let sz = rules.size_of_run(r.flow);
            WaterRun {
                role: r.role,
                points: r.points.clone(),
                size: sz.key,
                od: sz.od,
                id: sz.id,
                units: r.flow,
                flow: (rules.demand)(r.flow),
                terminal: r.terminal.clone(),
                system: system.clone(),
            }
        })
        .collect();
    // series arithmetic along each path: the main's pieces up to the tee, then the branch
    let main = &net.paths[0];
    let main_idx: Vec<usize> = runs.iter().enumerate().filter(|(_, r)| r.role == "main").map(|(i, _)| i).collect();
    let k = rules.k.unwrap_or_default();
    let c = rules.c.unwrap_or(130.0);
    let loss = |r: &WaterRun, len: f64| -> f64 { (rules.friction)(r.flow, r.id / 1000.0, c) * len / 1000.0 };
    let mut piece_start: Vec<f64> = Vec::new();
    {
        let mut a = 0.0;
        for &i in &main_idx {
            piece_start.push(a);
            a += length_of(&runs[i].points);
        }
    }
    // friction, bends and reducers along the main up to arc s
    let up_to = |s: f64| -> (f64, usize, usize, f64) {
        let mut fr = 0.0;
        let mut bends = 0usize;
        let mut red = 0usize;
        let mut len = 0.0;
        for (kk, &i) in main_idx.iter().enumerate() {
            let r = &runs[i];
            let l = length_of(&r.points);
            let take = crate::js::max(0.0, crate::js::min(l, s - piece_start[kk]));
            if take > 0.0 {
                fr += loss(r, take);
                len += take;
            }
            if kk > 0 && s > piece_start[kk] {
                red += 1;
            }
        }
        let cut = &main.points;
        let mut acc = 0.0;
        for i in 1..cut.len().saturating_sub(1) {
            acc += (cut[i][0] - cut[i - 1][0]).hypot(cut[i][1] - cut[i - 1][1]).hypot(cut[i][2] - cut[i - 1][2]);
            if acc < s {
                bends += 1;
            }
        }
        (fr, bends, red, len)
    };
    let z_at_main_arc = |s: f64| -> f64 {
        let mut acc = 0.0;
        let p = &main.points;
        for i in 1..p.len() {
            let l = (p[i][0] - p[i - 1][0]).hypot(p[i][1] - p[i - 1][1]).hypot(p[i][2] - p[i - 1][2]);
            if acc + l >= s - 1e-9 {
                return p[i - 1][2] + (p[i][2] - p[i - 1][2]) * if l != 0.0 { (s - acc) / l } else { 0.0 };
            }
            acc += l;
        }
        p.last().map(|q| q[2]).unwrap_or(0.0)
    };
    let z_src = opt.source.p[2];
    let main_end_i = main_idx.last().copied().unwrap_or(0);
    let main_end = &runs[main_end_i];
    let mut entries: Vec<Entry> = vec![Entry { id: main_end.terminal.clone().unwrap_or_default(), s: length_of(&main.points), run: None }];
    for (i, r) in runs.iter().enumerate() {
        if r.role == "branch" {
            entries.push(Entry { id: r.terminal.clone().unwrap_or_default(), s: arc_of(&main.points, r.points[0]), run: Some(i) });
        }
    }
    let bend_count = |pts: &[[f64; 3]]| -> usize { legs_of(pts).len().saturating_sub(1) };
    let dyn_of = |r: &WaterRun| -> f64 { (r.flow / (std::f64::consts::PI * (r.id / 1000.0).powi(2) / 4.0)).powi(2) * rho / 2.0 };
    let mut paths: Vec<WaterPath> = Vec::new();
    for e in &entries {
        let (mut fr, mut bends, red, mut len) = up_to(e.s);
        let mut fit = 0.0;
        let mut z = z_at_main_arc(e.s);
        if let Some(ri) = e.run {
            let r = &runs[ri];
            let l = length_of(&r.points);
            fr += loss(r, l);
            bends += bend_count(&r.points);
            len += l;
            z = r.points.last().map(|q| q[2]).unwrap_or(z);
            fit += k.tee_branch;
        } else {
            z = main.points.last().map(|q| q[2]).unwrap_or(z);
        }
        let rr = match e.run {
            Some(ri) => &runs[ri],
            None => main_end,
        };
        fit = (fit + bends as f64 * k.elbow + red as f64 * k.reducer) * dyn_of(rr);
        let stat = (z - z_src) / 1000.0 * rho * G;
        let p = opt.pressure.as_ref().map(|pr| pr.source - (fr + fit + stat) / 1000.0);
        let need = opt.pressure.as_ref().and_then(|pr| pr.required).unwrap_or(0.0);
        let v = rr.flow / (std::f64::consts::PI * (rr.id / 1000.0).powi(2) / 4.0);
        let ok = match p {
            None => true,
            Some(pp) => pp >= need - 1e-9,
        };
        if !ok {
            failed.push(WaterFailed {
                id: Some(e.id.clone()),
                error: "low-pressure".into(),
                short: Some(((need - p.unwrap_or(0.0)) * 10.0).round() / 10.0),
            });
        }
        paths.push(WaterPath {
            id: e.id.clone(),
            length: len,
            bends,
            rise: z - z_src,
            friction: fr / 1000.0,
            fittings: fit / 1000.0,
            static_p: stat / 1000.0,
            pressure: p,
            velocity: v,
            ok,
        });
    }
    let worst: Option<WaterPath> = if opt.pressure.is_some() {
        paths.iter().cloned().reduce(|a, b| match (a.pressure, b.pressure) {
            (Some(pa), Some(pb)) if pb < pa => b,
            (None, Some(_)) => b,
            _ => a,
        })
    } else {
        None
    };
    let mut loop_out: Option<WaterLoopOut> = None;
    if opt.loop_opt.is_some() {
        let lr = return_line(opt, &runs, &obstacles, &entries);
        if lr.ok {
            let takeoff = lr.run.points.first().copied().unwrap_or_default();
            loop_out = Some(WaterLoopOut { run: lr.run, takeoff });
        } else {
            failed.push(WaterFailed { id: Some("loop".into()), error: lr.error.into(), short: None });
        }
    }
    // the schedule: length per size, in the order the sizes first appear
    let mut sched: Vec<(String, f64)> = Vec::new();
    let all: Vec<&WaterRun> = runs.iter().chain(loop_out.iter().map(|l| &l.run)).collect();
    for r in &all {
        let l = length_of(&r.points);
        match sched.iter_mut().find(|(sz, _)| *sz == r.size) {
            Some((_, acc)) => *acc += l,
            None => sched.push((r.size.clone(), l)),
        }
    }
    let schedule: Vec<ScheduleRow> = sched.into_iter().map(|(size, length)| ScheduleRow { size, length }).collect();
    let clear = opt.clearance.unwrap_or(25.0);
    let clash = all.iter().any(|r| {
        let obs: Vec<Box3> = obstacles
            .iter()
            .copied()
            .filter(|o| !r.points.iter().any(|q| (0..3).all(|k| q[k] >= o.min[k] - 1e-6 && q[k] <= o.max[k] + 1e-6)))
            .collect();
        let od = if r.od != 0.0 { r.od } else { 20.0 };
        hits_obstacle(&r.points, &obs, od / 2.0 + clear - 1.0)
    });
    // notes: the network's, deduplicated (the JS merges the local list, which stays empty)
    let mut notes: Vec<String> = Vec::new();
    for n in &net.notes {
        if !notes.contains(n) {
            notes.push(n.clone());
        }
    }
    WaterPlan {
        ok: failed.is_empty(),
        runs: runs
            .iter()
            .map(|r| WaterRun {
                role: r.role,
                points: r.points.clone(),
                size: r.size.clone(),
                od: r.od,
                id: r.id,
                units: r.units,
                flow: r.flow,
                terminal: r.terminal.clone(),
                system: r.system.clone(),
            })
            .collect(),
        paths,
        worst,
        failed,
        notes,
        clash,
        loop_out,
        schedule,
        net_ok: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    #[test]
    fn water_supply_as_the_js_oracle() {
        let sizes = vec![
            WaterSize { key: "dn15".into(), od: 15.0, id: 15.0 },
            WaterSize { key: "dn22".into(), od: 22.0, id: 20.0 },
            WaterSize { key: "dn28".into(), od: 28.0, id: 25.0 },
            WaterSize { key: "dn35".into(), od: 35.0, id: 32.0 },
            WaterSize { key: "dn42".into(), od: 42.0, id: 40.0 },
            WaterSize { key: "dn54".into(), od: 54.0, id: 50.0 },
        ];
        let demand = |u: f64| -> f64 { u * 0.0001 };
        let friction = |q: f64, d: f64, c: f64| -> f64 { 10.67 * crate::js::max(q, 1e-12).powf(1.852) / (c.powf(1.852) * d.powf(4.87)) };
        let rules = WaterRules {
            sizes,
            demand: &demand,
            friction: &friction,
            c: Some(130.0),
            k: Some(WaterK { elbow: 0.9, tee_run: 0.3, tee_branch: 1.5, reducer: 0.2 }),
            vmax: 2.0,
            rho: Some(998.2),
        };
        // boxesOfRuns and hotFrom (the oracle's numbers)
        let legs: Vec<[f64; 3]> = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]];
        let b = boxes_of_runs(&[(&legs[..], 22.0)], 0.0, 0.0);
        assert_eq!(b.len(), 1);
        assert_eq!((b[0].min, b[0].max), ([-11.0, -11.0, -11.0], [1011.0, 11.0, 11.0]));
        let b = boxes_of_runs(&[(&legs[..], 22.0)], 5.0, 100.0);
        assert_eq!((b[0].min, b[0].max), ([-100.0, -100.0, -100.0], [1100.0, 100.0, 100.0]));
        assert_eq!(hot_from([10.0, 20.0, 30.0], None), [110.0, 20.0, 30.0]);
        assert_eq!(hot_from([10.0, 20.0, 30.0], Some(50.0)), [60.0, 20.0, 30.0]);

        // the two-fixture supply: the Node oracle's numbers (app/mep-route/water.js)
        let base = || WaterOpt {
            source: WaterSource { p: [0.0, 0.0, 0.0], out: [0.0, 0.0, 1.0], section: None },
            fixtures: vec![
                WaterFixture { id: "F1".into(), p: [0.0, 0.0, 2500.0], out: [0.0, 0.0, -1.0], units: 2.0 },
                WaterFixture { id: "F2".into(), p: [3000.0, 1000.0, 2500.0], out: [0.0, 0.0, -1.0], units: 4.0 },
            ],
            obstacles: Vec::new(),
            pressure: Some(WaterPressure { source: 300.0, required: Some(100.0) }),
            relax: None,
            loop_opt: None,
            system: Some("cw".into()),
            clearance: Some(25.0),
            levels: Vec::new(),
            snap: None,
            loop_system: None,
            rules: &rules,
        };
        let r = plan_water(&base());
        assert!(r.ok, "{:?}", r.failed);
        assert!(r.failed.is_empty());
        assert!(r.notes.is_empty());
        assert!(!r.clash);
        assert!(r.loop_out.is_none());
        assert_eq!(r.runs.len(), 2);
        let m = &r.runs[0];
        assert_eq!(
            (m.role, m.size.as_str(), m.od, m.id, m.units, m.terminal.as_deref(), m.system.as_str()),
            ("main", "dn22", 22.0, 20.0, 6.0, Some("F2"), "cw")
        );
        close(m.flow, 0.0006);
        assert_eq!(
            m.points,
            vec![[0.0, 0.0, 0.0], [0.0, 0.0, 1221.0], [3000.0, 0.0, 1221.0], [3000.0, 1000.0, 1221.0], [3000.0, 1000.0, 2500.0]]
        );
        let br = &r.runs[1];
        assert_eq!(
            (br.role, br.size.as_str(), br.od, br.id, br.units, br.terminal.as_deref()),
            ("branch", "dn15", 15.0, 15.0, 2.0, Some("F1"))
        );
        close(br.flow, 0.0002);
        assert_eq!(br.points, vec![[108.0, 0.0, 1221.0], [108.0, 0.0, 1873.0], [0.0, 0.0, 1873.0], [0.0, 0.0, 2500.0]]);
        assert_eq!(r.paths.len(), 2);
        let p2 = &r.paths[0];
        assert_eq!((p2.id.as_str(), p2.bends, p2.ok), ("F2", 3, true));
        close(p2.length, 6500.0);
        close(p2.rise, 2500.0);
        close(p2.friction, 0.001711);
        close(p2.fittings, 4.915346);
        close(p2.static_p, 24.472495);
        close(p2.pressure.unwrap(), 270.610448);
        close(p2.velocity, 1.909859);
        let p1 = &r.paths[1];
        assert_eq!((p1.id.as_str(), p1.bends, p1.ok), ("F1", 3, true));
        close(p1.length, 2716.0);
        close(p1.friction, 0.000543);
        close(p1.fittings, 2.685048);
        close(p1.static_p, 24.472495);
        close(p1.pressure.unwrap(), 272.841913);
        close(p1.velocity, 1.131768);
        let w = r.worst.as_ref().unwrap();
        assert_eq!(w.id, "F2");
        close(w.pressure.unwrap(), 270.610448);
        assert_eq!(r.schedule.len(), 2);
        assert_eq!((r.schedule[0].size.as_str(), r.schedule[1].size.as_str()), ("dn22", "dn15"));
        close(r.schedule[0].length, 6500.0);
        close(r.schedule[1].length, 1387.0);

        // the recirculation line back to the heater at the source (the oracle's numbers)
        let check = |_runs: &[WaterRun]| true;
        let mut o2 = base();
        o2.loop_opt =
            Some(WaterLoopOpt { to: WaterLoopTo { p: [0.0, 0.0, 0.0], out: [0.0, 0.0, 1.0] }, size: "dn15".into(), check: Some(&check) });
        let r2 = plan_water(&o2);
        assert!(r2.ok, "{:?}", r2.failed);
        let lp = r2.loop_out.as_ref().expect("the loop is taken");
        assert_eq!(lp.takeoff, [3000.0, 1000.0, 2425.0]);
        assert_eq!(
            (lp.run.role, lp.run.size.as_str(), lp.run.od, lp.run.id, lp.run.units, lp.run.flow, lp.run.system.as_str()),
            ("loop", "dn15", 15.0, 15.0, 0.0, 0.0, "hwr")
        );
        assert!(lp.run.terminal.is_none());
        assert_eq!(
            lp.run.points,
            vec![[3000.0, 1000.0, 2425.0], [0.0, 1000.0, 2425.0], [0.0, 1000.0, 638.75], [0.0, 0.0, 638.75], [0.0, 0.0, 0.0]]
        );
        assert_eq!(r2.schedule.len(), 2);
        close(r2.schedule[1].length, 7812.0);
        assert!(!r2.clash);
        assert!(r2.failed.is_empty());
    }
}
