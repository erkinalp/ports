//! mep-route/gravity.js — sanitary drainage by gravity on the MEP.1 router (0.10 MEP.2). DOM-free, app-free, no tables of
//! its own: the host gives it the rules of the code in force (sizes, the smallest slope per size, how many fixture units
//! a size carries), so the numbers stay where they are cited (BimCraft: `mep_drainage`, `mep_pipes`). No second router:
//! the plan of the drains is `mep_route_network` (`route_network`) with `flat: true`, which keeps the search in one
//! horizontal plane; the fall is worked out afterwards.
//!
//! 1. The fixtures' drains are routed in plan, flat, to the outlet (or to a stack's tap): a main to the farthest fixture,
//!    the others teed onto it at right angles. Sizes come from the fixture units each piece carries, never smaller than
//!    the fixture drains it serves nor than a drain flowing into it.
//! 2. The fall: every piece falls by its size's smallest slope along its length, towards the outlet. Going back from the
//!    outlet, the invert at every tee and every fixture follows; a fixture drain leaves its connector straight down (the
//!    tail) to the level its branch reaches. The outlet's invert is the HIGHEST one that leaves every tail at least
//!    `min_tail` long, unless the host gives it (then a fixture the fall cannot reach is listed as 'no-fall').
//! 3. Stacks: each fixture goes to the nearest stack (or the one it names); the laterals of one stack meet it at their own
//!    level; the stack is one vertical run from above its highest tap to its foot, sized by the units of everything above
//!    it; from the foot a building drain is routed to the outlet the same way (the foot is its farthest "fixture").
//! 4. Vent stubs: a short vertical pipe up from each fixture's drain just past its trap arm, and the stack's top, are
//!    marked (positions; the distance a code allows between trap and vent is the person's to check).
//!
//! `plan_drainage(opt)` → [`DrainPlan`]: runs (main / branch / stack), vents, vent checks, stacks, drops (id → mm),
//! z_out, failed (route errors, 'no-fall' with the mm it is short, 'too-big', 'no-place', 'no-stack', 'no-fixtures',
//! 'vent-distance' with the mm over), notes ('junction-wye'), the junctions (a branch meets a drain at a wye, never
//! square), the clash of the real sloped centre lines with the obstacles.

use std::collections::BTreeMap;

use crate::mep_route::{Box3, hits_obstacle, length_of};
use crate::mep_route_network::{NetworkOpts, NetworkSource, NetworkTee, NetworkTerminal, Section, route_network};

const EPS: f64 = 1e-6;

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

fn plen(pts: &[[f64; 3]]) -> f64 {
    (1..pts.len()).map(|i| dist(pts[i - 1], pts[i])).sum()
}

/// `arcOf(points, q)`: distance along an orthogonal polyline to a point q lying on it (the nearest leg).
pub fn arc_of(points: &[[f64; 3]], q: [f64; 3]) -> f64 {
    let mut acc = 0.0;
    let mut best_d = f64::INFINITY;
    let mut best_s = 0.0;
    for i in 1..points.len() {
        let a = points[i - 1];
        let b = points[i];
        let l = dist(a, b);
        if l > 0.0 {
            let t = crate::js::max(
                0.0,
                crate::js::min(
                    1.0,
                    ((q[0] - a[0]) * (b[0] - a[0]) + (q[1] - a[1]) * (b[1] - a[1]) + (q[2] - a[2]) * (b[2] - a[2])) / (l * l),
                ),
            );
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
            let d = dist(p, q);
            if d < best_d {
                best_d = d;
                best_s = acc + l * t;
            }
        }
        acc += l;
    }
    best_s
}

/// A piece of the main for [`slope_rise`]: where it starts (`a`), its length and its slope.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SlopePiece {
    pub a: f64,
    pub len: f64,
    pub slope: f64,
}

/// `slopeRise(pieces, s)`: the rise over the first s mm along the pieces.
pub fn slope_rise(pieces: &[SlopePiece], s: f64) -> f64 {
    pieces.iter().map(|k| k.slope * crate::js::max(0.0, crate::js::min(k.len, s - k.a))).sum()
}

/// A drain size offered by the host: its key, its nominal size (mm) and its outside diameter (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainSize {
    pub key: String,
    pub nominal: f64,
    pub od: f64,
}

/// The host's rules of the code in force: the sizes (smallest first), the smallest slope of a nominal size (None → 0.01),
/// the fixture units a size carries at a slope in a role ('branch' | 'main'), and optionally the trap-to-vent limit (mm).
pub struct DrainRules<'a> {
    pub sizes: Vec<DrainSize>,
    pub slope_of: &'a dyn Fn(f64) -> Option<f64>,
    pub capacity: &'a dyn Fn(f64, f64, &str) -> f64,
    pub vent_limit: Option<&'a dyn Fn(Option<f64>, Option<f64>) -> Option<f64>>,
}

impl DrainRules<'_> {
    /// `pick(units, floor, role)`: the first size that carries the units at its slope and is not under the floor.
    fn pick(&self, units: f64, floor: f64, role: &str) -> Option<DrainSize> {
        self.sizes
            .iter()
            .find(|s| s.nominal + 1e-9 >= floor && (self.capacity)(s.nominal, (self.slope_of)(s.nominal).unwrap_or(0.01), role) >= units)
            .cloned()
    }
    fn slope(&self, nominal: f64) -> f64 {
        (self.slope_of)(nominal).unwrap_or(0.01)
    }
    fn last(&self) -> DrainSize {
        self.sizes.last().cloned().unwrap_or_default()
    }
}

/// Where the drains leave: the place (plan mm), the direction it faces (out of the building) and its invert, if given.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainOutlet {
    pub p: [f64; 3],
    pub out: [f64; 3],
    pub z: Option<f64>,
}

/// A terminal of a gravity tree: a fixture's drain connector (or a stack's foot).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainTerminal {
    pub id: String,
    /// the drain connector, mm
    pub p: [f64; 3],
    pub dir: Option<[f64; 3]>,
    pub units: f64,
    /// the smallest drain (the host's nominal)
    pub dn: Option<f64>,
    /// it is a stack (the run is drawn from a stack, not from a fixture)
    pub is_stack: bool,
    pub no_tail: bool,
}

/// A fixture `plan_drainage` takes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainFixture {
    pub id: String,
    pub p: [f64; 3],
    pub dir: Option<[f64; 3]>,
    pub units: f64,
    pub dn: Option<f64>,
    /// the stack it goes to, by id (None: the nearest)
    pub stack: Option<String>,
    /// the storey key (None: '')
    pub storey: Option<String>,
}

/// A stack the host gives: its id and its plan place.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainStackIn {
    pub id: String,
    pub p: [f64; 2],
}

/// One run of a gravity tree or a drainage plan.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainRun {
    /// "main" | "branch" | "stack"
    pub role: &'static str,
    pub points: Vec<[f64; 3]>,
    pub size: String,
    pub nominal: f64,
    pub od: f64,
    pub slope: f64,
    pub units: f64,
    pub terminal: Option<String>,
    /// "fixture" | "tee" | "joint" | "stack"
    pub from: &'static str,
    pub wye: bool,
    /// [start, end]
    pub inverts: [f64; 2],
    pub storey: Option<String>,
}

/// A vent stub: where it rises, how high, and the trap-to-vent distance it was measured at.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainVent {
    pub id: String,
    pub at: [f64; 3],
    pub up: f64,
    pub trap_to_vent: f64,
    pub storey: Option<String>,
}

/// A failure: the fixture (or stack) id, the key and the millimetres (`short` for no-fall, `over` for a vent distance).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainFailed {
    pub id: Option<String>,
    pub error: String,
    pub short: Option<f64>,
    pub over: Option<f64>,
}

/// A junction where a branch meets a drain: a wye (45°), leaned when the branch was trimmed to meet it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainJunction {
    pub kind: &'static str,
    pub angle: f64,
    pub leaned: bool,
    pub at: [f64; 3],
    pub branch: String,
    pub size: String,
    pub nominal: f64,
}

/// `gravityTree`'s answer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GravityTreeOut {
    pub ok: bool,
    pub runs: Vec<DrainRun>,
    pub vents: Vec<DrainVent>,
    pub failed: Vec<DrainFailed>,
    pub notes: Vec<&'static str>,
    pub z_out: Option<f64>,
    pub drops: BTreeMap<String, f64>,
    pub to_outlet: BTreeMap<String, f64>,
    pub junctions: Vec<DrainJunction>,
    pub clash: bool,
    pub tees: Vec<NetworkTee>,
    /// the network's own verdict (`net.ok`)
    pub net_ok: bool,
}

fn dir_out(from: [f64; 3], to: [f64; 3]) -> [f64; 3] {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let sgn = |v: f64| -> f64 {
        if v > 0.0 {
            1.0
        } else if v < 0.0 {
            -1.0
        } else {
            0.0
        }
    };
    let one = |v: f64| if v == 0.0 { 1.0 } else { v };
    if dx.abs() >= dy.abs() { [one(sgn(dx)), 0.0, 0.0] } else { [0.0, one(sgn(dy)), 0.0] }
}

fn horizontal(d: Option<[f64; 3]>) -> bool {
    d.is_some_and(|d| d[2].abs() < 0.1 && (d[0].abs() > 0.9 || d[1].abs() > 0.9))
}

struct Term {
    t: DrainTerminal,
    size: DrainSize,
}

/// `gravityTree(opt)`: the drains of one level (or one stack's laterals) in plan flattened, with the fall worked out.
#[allow(clippy::too_many_arguments)]
pub fn gravity_tree(
    outlet: &DrainOutlet,
    terminals: &[DrainTerminal],
    obstacles: &[Box3],
    clearance: Option<f64>,
    min_tail_opt: Option<f64>,
    vent_length: Option<f64>,
    z_ref_opt: Option<f64>,
    wye: Option<bool>,
    rules: &DrainRules,
) -> GravityTreeOut {
    let min_tail = min_tail_opt.filter(|v| v.is_finite()).unwrap_or(0.0);
    let clear = clearance.unwrap_or(25.0);
    let vent_len = vent_length.unwrap_or(300.0);
    let mut failed: Vec<DrainFailed> = Vec::new();
    let mut notes: Vec<&'static str> = Vec::new();
    let mut terms: Vec<Term> = Vec::new();
    for t in terminals {
        match rules.pick(t.units, t.dn.unwrap_or(0.0), "branch") {
            None => failed.push(DrainFailed { id: Some(t.id.clone()), error: "too-big".into(), ..DrainFailed::default() }),
            Some(s) => terms.push(Term { t: t.clone(), size: s }),
        }
    }
    if terms.is_empty() {
        return GravityTreeOut { ok: false, failed, notes, ..GravityTreeOut::default() };
    }
    let main_floor = terms.iter().map(|t| crate::js::max(t.t.dn.unwrap_or(0.0), t.size.nominal)).fold(0.0_f64, crate::js::max);
    let z_ref = match z_ref_opt.filter(|v| v.is_finite()) {
        Some(z) => z,
        None => match outlet.z.filter(|v| v.is_finite()) {
            Some(z) => z + 150.0,
            None => terms.iter().map(|t| t.t.p[2]).fold(f64::INFINITY, crate::js::min) - min_tail - 150.0,
        },
    };
    let size_for = |flow: f64| -> Section {
        let s = rules.pick(flow, main_floor, "main").unwrap_or_else(|| rules.last());
        Section::round(s.od)
    };
    let net_terms: Vec<NetworkTerminal> = terms
        .iter()
        .map(|t| NetworkTerminal {
            id: t.t.id.clone(),
            p: [t.t.p[0], t.t.p[1], z_ref],
            out: if horizontal(t.t.dir) {
                let d = t.t.dir.unwrap_or([1.0, 0.0, 0.0]);
                [d[0], d[1], 0.0]
            } else {
                dir_out(t.t.p, outlet.p)
            },
            flow: crate::js::max(t.t.units, 1e-6),
            section: Some(Section::round(t.size.od)),
        })
        .collect();
    let mut opts = NetworkOpts::new(
        NetworkSource { p: [outlet.p[0], outlet.p[1], z_ref], out: outlet.out, section: None },
        net_terms,
        obstacles.to_vec(),
    );
    opts.pipe = true;
    opts.flat = true;
    opts.clearance = Some(clear);
    let net = route_network(&opts, &size_for);
    if !net.ok {
        for f in &net.failed {
            failed.push(DrainFailed { id: f.id.clone(), error: f.error.clone(), ..DrainFailed::default() });
        }
        return GravityTreeOut { ok: false, failed, notes, net_ok: false, tees: net.tees.clone(), ..GravityTreeOut::default() };
    }
    for f in &net.failed {
        failed.push(DrainFailed { id: f.id.clone(), error: f.error.clone(), ..DrainFailed::default() });
    }
    let by_id = |id: &str| -> Option<usize> { terms.iter().position(|t| t.t.id == id) };
    let main = net.paths[0].clone();
    let main_len = length_of(&main.points);
    let main_runs: Vec<&crate::mep_route_network::NetworkRun> = net.runs.iter().filter(|r| r.role == "main").collect();
    let branch_runs: Vec<&crate::mep_route_network::NetworkRun> = net.runs.iter().filter(|r| r.role == "branch").collect();
    // tees: the branch runs' start points on the main
    struct Tee {
        run: usize,
        points: Vec<[f64; 3]>,
        s: f64,
        t: usize,
        wye: bool,
    }
    let mut tees: Vec<Tee> = Vec::new();
    for r in &branch_runs {
        let run_idx = net.runs.iter().position(|x| std::ptr::eq(x, *r)).unwrap_or(0);
        let t_idx = match r.terminal.as_deref().and_then(&by_id) {
            Some(i) => i,
            None => continue,
        };
        let s = arc_of(&main.points, r.points[0]);
        tees.push(Tee { run: run_idx, points: r.points.clone(), s, t: t_idx, wye: false });
    }
    // the pieces of the main in order from the outlet, their true floors and sizes
    struct Piece {
        run: usize,
        a: f64,
        len: f64,
        size: DrainSize,
        slope: f64,
    }
    let mut pieces: Vec<Piece> = Vec::new();
    {
        let mut a = 0.0;
        for r in &main_runs {
            let l = length_of(&r.points);
            let run_idx = net.runs.iter().position(|x| std::ptr::eq(x, *r)).unwrap_or(0);
            pieces.push(Piece { run: run_idx, a, len: l, size: DrainSize::default(), slope: 0.01 });
            a += l;
        }
    }
    let last_main_term = main_runs.last().and_then(|r| r.terminal.as_deref()).and_then(&by_id);
    for k in (0..pieces.len()).rev() {
        let mut floor = last_main_term.map(|i| crate::js::max(terms[i].t.dn.unwrap_or(0.0), terms[i].size.nominal)).unwrap_or(0.0);
        let pa = pieces[k].a;
        for x in &tees {
            if x.s >= pa - 1e-6 {
                floor = crate::js::max(crate::js::max(floor, terms[x.t].t.dn.unwrap_or(0.0)), terms[x.t].size.nominal);
            }
        }
        if k + 1 < pieces.len() {
            floor = crate::js::max(floor, pieces[k + 1].size.nominal);
        }
        let flow = net.runs[pieces[k].run].flow;
        let picked = rules.pick(flow, floor, "main");
        let size = match picked.clone() {
            Some(s) => s,
            None => rules.last(),
        };
        pieces[k].size = size.clone();
        pieces[k].slope = rules.slope(size.nominal);
        if picked.is_none() {
            let term = net.runs[pieces[k].run].terminal.clone();
            failed.push(DrainFailed { id: term, error: "too-big".into(), ..DrainFailed::default() });
        }
    }
    // a branch never meets a drain square: where the main runs straight past the branch, the branch leans downstream at 45°
    if wye != Some(false) {
        let room = 150.0;
        let mut taken: Vec<f64> = Vec::new();
        let mut leg_starts: Vec<f64> = Vec::new();
        {
            let mut a = 0.0;
            for i in 1..main.points.len() {
                leg_starts.push(a);
                a += dist(main.points[i - 1], main.points[i]);
            }
        }
        let mut order: Vec<usize> = (0..tees.len()).collect();
        order.sort_by(|&a, &b| tees[a].s.partial_cmp(&tees[b].s).unwrap_or(std::cmp::Ordering::Equal));
        for xi in order {
            let (p, sp) = {
                let x = &tees[xi];
                (x.points[0], x.s)
            };
            let p1 = match tees[xi].points.get(1) {
                Some(q) => *q,
                None => continue,
            };
            let p0 = p;
            let l0 = dist(p0, p1);
            let od0 = terms[tees[xi].t].size.od;
            let od = if od0 != 0.0 { od0 } else { 50.0 };
            let mut li: Option<usize> = None;
            let mut bd = f64::INFINITY;
            for i in 1..main.points.len() {
                let a = main.points[i - 1];
                let b = main.points[i];
                let l = dist(a, b);
                let t = if l != 0.0 {
                    crate::js::max(0.0, crate::js::min(1.0, ((p0[0] - a[0]) * (b[0] - a[0]) + (p0[1] - a[1]) * (b[1] - a[1])) / (l * l)))
                } else {
                    0.0
                };
                let qp = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, 0.0];
                let q = dist(qp, [p0[0], p0[1], 0.0]);
                if q < bd {
                    bd = q;
                    li = Some(i - 1);
                }
            }
            let Some(li) = li else { continue };
            if bd > 1e-3 {
                continue;
            }
            let a = main.points[li];
            let b = main.points[li + 1];
            let lm = dist(a, b);
            if !(lm > 0.0) {
                continue;
            }
            let dm = [(b[0] - a[0]) / lm, (b[1] - a[1]) / lm];
            let u = [-dm[0], -dm[1]];
            let v = [(p1[0] - p0[0]) / l0, (p1[1] - p0[1]) / l0];
            if (v[0] * dm[0] + v[1] * dm[1]).abs() > 1e-6 || l0 < 100.0 {
                continue;
            }
            let h = crate::js::min(l0, crate::js::max(150.0, 2.0 * od));
            let to_a = sp - leg_starts[li];
            if to_a < h + room {
                continue;
            }
            if pieces.iter().any(|k| k.a > 1e-6 && k.a > sp - h - room && k.a < sp + room) {
                continue;
            }
            if tees.iter().enumerate().any(|(j, y)| j != xi && y.s > sp - h - 2.0 * room && y.s < sp + room)
                || taken.iter().any(|s| *s > sp - h - 2.0 * room && *s < sp + room)
            {
                continue;
            }
            let pp = [p0[0] + u[0] * h, p0[1] + u[1] * h, p0[2]];
            let aa = [p0[0] + v[0] * h, p0[1] + v[1] * h, p0[2]];
            // the branch's last stretch: back h mm from the tee, then across to the main's side and on into it
            let mut raw: Vec<[f64; 3]> = vec![pp, aa];
            if h < l0 - 1e-6 {
                raw.push(p1);
            }
            raw.extend(tees[xi].points.iter().skip(2).copied());
            let mut np2: Vec<[f64; 3]> = Vec::new();
            for q in raw {
                if let Some(last) = np2.last() {
                    if dist(q, *last) <= 1e-6 {
                        continue;
                    }
                }
                np2.push(q);
            }
            let c = od / 2.0 + clear - 1.0;
            if hits_obstacle(&np2, obstacles, c) && !hits_obstacle(&tees[xi].points, obstacles, c) {
                continue;
            }
            tees[xi].points = np2;
            tees[xi].s = sp - h;
            tees[xi].wye = true;
            taken.push(tees[xi].s);
        }
    }
    let spieces: Vec<SlopePiece> = pieces.iter().map(|p| SlopePiece { a: p.a, len: p.len, slope: p.slope }).collect();
    let rise = |s: f64| slope_rise(&spieces, s);
    let end_t = last_main_term.unwrap_or(0);
    // attach: the main's end and every branch, with their rises
    struct Attach {
        t_idx: usize,
        rise: f64,
        branch: Option<usize>,
        s: f64,
        slope: f64,
    }
    let mut attach: Vec<Attach> = vec![Attach { t_idx: end_t, rise: rise(main_len), branch: None, s: 0.0, slope: 0.0 }];
    for (xi, x) in tees.iter().enumerate() {
        let sl = rules.slope(terms[x.t].size.nominal);
        attach.push(Attach { t_idx: x.t, rise: rise(x.s) + sl * plen(&x.points), branch: Some(xi), s: x.s, slope: sl });
    }
    let given = outlet.z.is_some_and(|v| v.is_finite());
    let z_out = match outlet.z.filter(|v| v.is_finite()) {
        Some(z) if given => z,
        _ => attach.iter().map(|a| terms[a.t_idx].t.p[2] - min_tail - a.rise).fold(f64::INFINITY, crate::js::min).floor(),
    };
    let mut drops: BTreeMap<String, f64> = BTreeMap::new();
    for a in &attach {
        let t = &terms[a.t_idx];
        let drop = t.t.p[2] - (z_out + a.rise);
        drops.insert(t.t.id.clone(), (drop * 10.0).round() / 10.0);
        if drop < min_tail - 1e-6 {
            failed.push(DrainFailed {
                id: Some(t.t.id.clone()),
                error: "no-fall".into(),
                short: Some(((min_tail - drop) * 10.0).round() / 10.0),
                over: None,
            });
        }
    }
    let mut runs: Vec<DrainRun> = Vec::new();
    let mut vents: Vec<DrainVent> = Vec::new();
    let tail = |t: &Term, z_start: f64, pts: &[[f64; 3]]| -> Vec<[f64; 3]> {
        let mut out: Vec<[f64; 3]> = pts.iter().map(|q| [q[0], q[1], z_start]).collect();
        if t.t.p[2] - z_start > 0.5 && !t.t.no_tail {
            out.insert(0, t.t.p);
        }
        out
    };
    let vent_at = |t: &Term, pts: &[[f64; 3]], z_start: f64, slope: f64, vents: &mut Vec<DrainVent>| {
        if pts.len() < 2 {
            return;
        }
        let a = pts[0];
        let b = pts[1];
        let l = dist(a, b);
        let od = if t.size.od != 0.0 { t.size.od } else { 50.0 };
        let d = crate::js::min(l * 0.5, crate::js::max(150.0, od * 2.0));
        let q = [a[0] + (b[0] - a[0]) * d / l, a[1] + (b[1] - a[1]) * d / l, z_start - slope * d];
        vents.push(DrainVent {
            id: t.t.id.clone(),
            at: q,
            up: vent_len,
            trap_to_vent: (crate::js::max(0.0, t.t.p[2] - z_start) + d) * 10.0 / 10.0,
            storey: None,
        });
    };
    for (k, r) in main_runs.iter().enumerate() {
        let p = &pieces[k];
        let z_start = z_out + rise(p.a + p.len);
        let mut flat = r.points.clone();
        flat.reverse();
        let last = k == main_runs.len() - 1;
        let end = &terms[end_t];
        let pts = if last { tail(end, z_start, &flat) } else { flat.iter().map(|q| [q[0], q[1], z_start]).collect() };
        if last {
            vent_at(end, &flat, z_start, p.slope, &mut vents);
        }
        runs.push(DrainRun {
            role: "main",
            points: pts,
            size: p.size.key.clone(),
            nominal: p.size.nominal,
            od: p.size.od,
            slope: p.slope,
            units: r.flow,
            terminal: if last { Some(end.t.id.clone()) } else { None },
            from: if last { if end.t.is_stack { "stack" } else { "fixture" } } else { "joint" },
            wye: false,
            inverts: [z_start, z_start - p.slope * p.len],
            storey: None,
        });
    }
    for x in &tees {
        let t = &terms[x.t];
        let sl = rules.slope(t.size.nominal);
        let lb = plen(&x.points);
        let z_start = z_out + rise(x.s) + sl * lb;
        let mut flat = x.points.clone();
        flat.reverse();
        runs.push(DrainRun {
            role: "branch",
            points: tail(t, z_start, &flat),
            size: t.size.key.clone(),
            nominal: t.size.nominal,
            od: t.size.od,
            slope: sl,
            units: t.t.units,
            terminal: Some(t.t.id.clone()),
            from: if t.t.is_stack { "stack" } else { "fixture" },
            wye: x.wye,
            inverts: [z_start, z_start - sl * lb],
            storey: None,
        });
        vent_at(t, &flat, z_start, sl, &mut vents);
    }
    if !tees.is_empty() {
        notes.push("junction-wye");
    }
    let mut to_outlet: BTreeMap<String, f64> = BTreeMap::new();
    let dro = |id: &str| drops.get(id).copied().unwrap_or(0.0);
    to_outlet.insert(terms[end_t].t.id.clone(), ((crate::js::max(0.0, dro(&terms[end_t].t.id)) + main_len) * 10.0).round() / 10.0);
    for x in &tees {
        let t = &terms[x.t];
        to_outlet.insert(t.t.id.clone(), ((crate::js::max(0.0, dro(&t.t.id)) + plen(&x.points) + x.s) * 10.0).round() / 10.0);
    }
    let junctions: Vec<DrainJunction> = tees
        .iter()
        .map(|x| DrainJunction {
            kind: "wye",
            angle: 45.0,
            leaned: x.wye,
            at: x.points[0],
            branch: terms[x.t].t.id.clone(),
            size: terms[x.t].size.key.clone(),
            nominal: terms[x.t].size.nominal,
        })
        .collect();
    // the promise, checked on the real (sloped) centre lines
    let real: Vec<Vec<[f64; 3]>> = runs
        .iter()
        .map(|r| {
            let mut out: Vec<[f64; 3]> = Vec::new();
            let mut z: Option<f64> = None;
            for i in 0..r.points.len() {
                let p = r.points[i];
                match z {
                    None => z = Some(p[2]),
                    Some(zz) => {
                        let prev = r.points[i - 1];
                        if (p[0] - prev[0]).abs() + (p[1] - prev[1]).abs() > EPS {
                            z = Some(zz - r.slope * dist([p[0], p[1], 0.0], [prev[0], prev[1], 0.0]));
                        } else {
                            z = Some(p[2]);
                        }
                    }
                }
                out.push([p[0], p[1], z.unwrap_or(0.0)]);
            }
            out
        })
        .collect();
    let clash = real.iter().enumerate().any(|(i, pts)| {
        let od = if runs[i].od != 0.0 { runs[i].od } else { 50.0 };
        let c = od / 2.0 + clear - 1.0;
        pts.len() > 1 && hits_obstacle(pts, obstacles, c)
    });
    GravityTreeOut {
        ok: failed.is_empty(),
        runs,
        vents,
        failed,
        notes,
        z_out: Some(z_out),
        drops,
        to_outlet,
        junctions,
        clash,
        tees: net.tees.clone(),
        net_ok: true,
    }
}

/// One trap-to-vent distance check.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VentCheck {
    pub id: String,
    /// "own" | "stack"
    pub mode: &'static str,
    pub distance: f64,
    pub limit: Option<f64>,
    pub ok: bool,
}

/// A stack's tap: the invert the laterals of one storey meet it at, with the units of that storey.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StackTap {
    pub z: f64,
    pub units: f64,
    pub storey: Option<String>,
}

/// One stack of the plan: its units, size, top, taps and foot.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainStack {
    pub id: String,
    pub units: f64,
    pub size: String,
    pub nominal: f64,
    pub od: f64,
    pub top: f64,
    pub taps: Vec<StackTap>,
    pub storeys: usize,
    pub foot: Option<f64>,
}

/// `planDrainage(opt)`'s input.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainOpt {
    pub fixtures: Vec<DrainFixture>,
    pub outlet: DrainOutlet,
    pub stacks: Vec<DrainStackIn>,
    pub obstacles: Vec<Box3>,
    pub min_tail: Option<f64>,
    pub foot_below: Option<f64>,
    pub clearance: Option<f64>,
    pub vent_length: Option<f64>,
    pub wye: Option<bool>,
    pub stack_above: Option<f64>,
    /// "own" (default) | "stack"
    pub vent: Option<String>,
    /// one number (mm) or the rules' own limit
    pub vent_limit: Option<f64>,
    pub z_ref: Option<f64>,
}

/// `planDrainage(opt)`'s answer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainPlan {
    pub ok: bool,
    pub runs: Vec<DrainRun>,
    pub vents: Vec<DrainVent>,
    pub vent_checks: Vec<VentCheck>,
    pub stacks: Vec<DrainStack>,
    pub failed: Vec<DrainFailed>,
    pub notes: Vec<&'static str>,
    pub drops: BTreeMap<String, f64>,
    pub z_out: Option<f64>,
    pub clash: bool,
    pub junctions: Vec<DrainJunction>,
    pub tees: Vec<NetworkTee>,
    pub net_ok: bool,
}

#[allow(clippy::too_many_arguments)]
fn vent_checks(
    opt: &DrainOpt,
    fixtures: &[DrainFixture],
    vents: &[DrainVent],
    to_outlet: &BTreeMap<String, f64>,
    runs: &[DrainRun],
    failed: &mut Vec<DrainFailed>,
    rules: &DrainRules,
) -> (Vec<VentCheck>, Vec<DrainVent>) {
    let mode: &'static str = if opt.vent.as_deref() == Some("stack") && !opt.stacks.is_empty() { "stack" } else { "own" };
    let mut rows: Vec<VentCheck> = Vec::new();
    for f in fixtures {
        let own = vents.iter().find(|v| v.id == f.id);
        let d = if mode == "stack" { to_outlet.get(&f.id).copied() } else { own.map(|v| v.trap_to_vent) };
        let Some(d) = d.filter(|x| x.is_finite()) else { continue };
        let run = runs.iter().find(|r| r.terminal.as_deref() == Some(f.id.as_str()));
        let lim: Option<f64> = match opt.vent_limit.filter(|v| v.is_finite()) {
            Some(v) => Some(v),
            None => match rules.vent_limit {
                Some(vl) => vl(f.dn, run.map(|r| r.slope)),
                None => None,
            },
        };
        let lim = lim.filter(|v| v.is_finite());
        let ok = match lim {
            None => true,
            Some(l) => d <= l + 1e-9,
        };
        rows.push(VentCheck { id: f.id.clone(), mode, distance: d, limit: lim, ok });
        if !ok {
            failed.push(DrainFailed {
                id: Some(f.id.clone()),
                error: "vent-distance".into(),
                short: None,
                over: Some(((d - lim.unwrap_or(0.0)) * 10.0).round() / 10.0),
            });
        }
    }
    (rows, if mode == "stack" { Vec::new() } else { vents.to_vec() })
}

/// `planDrainage(opt)`: the whole drainage: laterals (flat), the fall, the stacks and the building drain, the vent
/// stubs and their distances.
pub fn plan_drainage(opt: &DrainOpt, rules: &DrainRules) -> DrainPlan {
    let min_tail = opt.min_tail.filter(|v| v.is_finite()).unwrap_or(0.0);
    let foot_below = opt.foot_below.filter(|v| v.is_finite()).unwrap_or(300.0);
    let fixtures: Vec<DrainFixture> = opt.fixtures.iter().filter(|f| f.units >= 0.0).cloned().collect();
    let stacks = &opt.stacks;
    if fixtures.is_empty() {
        return DrainPlan {
            ok: false,
            failed: vec![DrainFailed { id: None, error: "no-fixtures".into(), ..DrainFailed::default() }],
            ..DrainPlan::default()
        };
    }
    let term_of = |f: &DrainFixture, is_stack: bool| -> DrainTerminal {
        DrainTerminal { id: f.id.clone(), p: f.p, dir: f.dir, units: f.units, dn: f.dn, is_stack, no_tail: false }
    };
    if stacks.is_empty() {
        let terms: Vec<DrainTerminal> = fixtures.iter().map(|f| term_of(f, f.stack.is_some())).collect();
        let mut r =
            gravity_tree(&opt.outlet, &terms, &opt.obstacles, opt.clearance, Some(min_tail), opt.vent_length, opt.z_ref, opt.wye, rules);
        let mut failed = r.failed.clone();
        let (rows, vs) = vent_checks(opt, &fixtures, &r.vents, &r.to_outlet, &r.runs, &mut failed, rules);
        r.failed = failed;
        r.ok = r.ok && r.failed.is_empty();
        return DrainPlan {
            ok: r.ok,
            runs: r.runs,
            vents: vs,
            vent_checks: rows,
            stacks: Vec::new(),
            failed: r.failed,
            notes: r.notes,
            drops: r.drops,
            z_out: r.z_out,
            clash: r.clash,
            junctions: r.junctions,
            tees: r.tees,
            net_ok: r.net_ok,
        };
    }
    // fixtures to stacks
    let mut groups: Vec<(String, Vec<DrainFixture>)> = stacks.iter().map(|s| (s.id.clone(), Vec::new())).collect();
    let mut failed: Vec<DrainFailed> = Vec::new();
    for f in &fixtures {
        let sidx: Option<usize> = match &f.stack {
            Some(name) => stacks.iter().position(|x| &x.id == name),
            None => {
                let mut order: Vec<usize> = (0..stacks.len()).collect();
                order.sort_by(|&a, &b| {
                    let da = (stacks[a].p[0] - f.p[0]).hypot(stacks[a].p[1] - f.p[1]);
                    let db = (stacks[b].p[0] - f.p[0]).hypot(stacks[b].p[1] - f.p[1]);
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                });
                order.first().copied()
            }
        };
        match sidx {
            None => failed.push(DrainFailed { id: Some(f.id.clone()), error: "no-stack".into(), ..DrainFailed::default() }),
            Some(i) => groups[i].1.push(f.clone()),
        }
    }
    let mut runs: Vec<DrainRun> = Vec::new();
    let mut vents: Vec<DrainVent> = Vec::new();
    let mut notes: Vec<&'static str> = Vec::new();
    let add_note = |n: &'static str, notes: &mut Vec<&'static str>| {
        if !notes.contains(&n) {
            notes.push(n);
        }
    };
    struct StackOut {
        id: String,
        units: f64,
        size: DrainSize,
        top: f64,
        taps: Vec<StackTap>,
        storeys: usize,
        p: [f64; 2],
        tap: f64,
        foot: Option<f64>,
    }
    let mut stack_out: Vec<StackOut> = Vec::new();
    let mut feet: Vec<DrainTerminal> = Vec::new();
    let mut drops: BTreeMap<String, f64> = BTreeMap::new();
    let mut to_outlet: BTreeMap<String, f64> = BTreeMap::new();
    let mut junctions: Vec<DrainJunction> = Vec::new();
    let mut clash = false;
    let stack_box = |s: &DrainStackIn, od: f64| -> Box3 {
        Box3 { min: [s.p[0] - od / 2.0, s.p[1] - od / 2.0, -1e7], max: [s.p[0] + od / 2.0, s.p[1] + od / 2.0, 1e7] }
    };
    for (si, s) in stacks.iter().enumerate() {
        let g = &groups[si].1;
        if g.is_empty() {
            continue;
        }
        // the fixtures of one stack split by their storey, in first-seen order
        let mut by_storey: Vec<(String, Vec<DrainFixture>)> = Vec::new();
        for f in g {
            let k = f.storey.clone().unwrap_or_default();
            match by_storey.iter_mut().find(|(kk, _)| *kk == k) {
                Some((_, v)) => v.push(f.clone()),
                None => by_storey.push((k, vec![f.clone()])),
            }
        }
        let others: Vec<Box3> = stacks.iter().filter(|x| x.id != s.id).map(|x| stack_box(x, 150.0)).collect();
        let mut taps: Vec<StackTap> = Vec::new();
        for (key, gs) in &by_storey {
            let cx: f64 = gs.iter().map(|f| f.p[0]).sum::<f64>() / gs.len() as f64;
            let cy: f64 = gs.iter().map(|f| f.p[1]).sum::<f64>() / gs.len() as f64;
            let mut obs = opt.obstacles.clone();
            obs.extend(others.iter().copied());
            let terms: Vec<DrainTerminal> = gs.iter().map(|f| term_of(f, false)).collect();
            let outlet = DrainOutlet { p: [s.p[0], s.p[1], 0.0], out: dir_out([s.p[0], s.p[1], 0.0], [cx, cy, 0.0]), z: None };
            let mut tree = gravity_tree(&outlet, &terms, &obs, opt.clearance, Some(min_tail), opt.vent_length, None, opt.wye, rules);
            for f in &tree.failed {
                failed.push(f.clone());
            }
            if tree.runs.is_empty() {
                continue;
            }
            for (k, v) in &tree.drops {
                drops.insert(k.clone(), *v);
            }
            for (k, v) in &tree.to_outlet {
                to_outlet.insert(k.clone(), *v);
            }
            for n in &tree.notes {
                add_note(n, &mut notes);
            }
            junctions.extend(tree.junctions.clone());
            clash = clash || tree.clash;
            for r in &mut tree.runs {
                r.storey = Some(key.clone());
            }
            for v in &mut tree.vents {
                v.storey = Some(key.clone());
            }
            let m_inv = tree.runs.iter().find(|r| r.role == "main").map(|m| m.inverts[1]);
            runs.extend(tree.runs.clone());
            vents.extend(tree.vents.clone());
            if let Some(z) = m_inv {
                taps.push(StackTap { z, units: gs.iter().map(|f| f.units).sum(), storey: Some(key.clone()) });
            }
        }
        if taps.is_empty() {
            continue;
        }
        let units: f64 = g.iter().map(|f| f.units).sum();
        let lateral = runs
            .iter()
            .filter(|r| r.role == "main" && r.terminal.as_ref().is_some_and(|t| g.iter().any(|f| &f.id == t)))
            .map(|r| r.nominal)
            .fold(0.0_f64, crate::js::max)
            .max(g.iter().map(|f| f.dn.unwrap_or(0.0)).fold(0.0_f64, crate::js::max));
        let size = rules.sizes.iter().find(|z| {
            z.nominal + 1e-9 >= lateral && (rules.capacity)(z.nominal, (rules.slope_of)(z.nominal).unwrap_or(0.01), "branch") >= units
        });
        let Some(size) = size.cloned() else {
            failed.push(DrainFailed { id: Some(format!("stack:{}", s.id)), error: "too-big".into(), ..DrainFailed::default() });
            continue;
        };
        let tap_z = taps.iter().map(|x| x.z).fold(f64::INFINITY, crate::js::min);
        let top_z = taps.iter().map(|x| x.z).fold(f64::NEG_INFINITY, crate::js::max);
        stack_out.push(StackOut {
            id: s.id.clone(),
            units,
            size: size.clone(),
            top: top_z,
            taps,
            storeys: by_storey.len(),
            p: s.p,
            tap: tap_z,
            foot: None,
        });
        feet.push(DrainTerminal {
            id: format!("stack:{}", s.id),
            p: [s.p[0], s.p[1], tap_z - foot_below],
            dir: None,
            units,
            dn: Some(size.nominal),
            is_stack: true,
            no_tail: true,
        });
    }
    // the building drain: from each stack's foot to the outlet
    let bd = gravity_tree(&opt.outlet, &feet, &opt.obstacles, opt.clearance, Some(min_tail), opt.vent_length, None, opt.wye, rules);
    for f in &bd.failed {
        failed.push(f.clone());
    }
    for n in &bd.notes {
        add_note(n, &mut notes);
    }
    clash = clash || bd.clash;
    let low_key = |st: &StackOut| -> Option<String> {
        st.taps.iter().min_by(|a, b| a.z.partial_cmp(&b.z).unwrap_or(std::cmp::Ordering::Equal)).and_then(|t| t.storey.clone())
    };
    for r in &bd.runs {
        let mut r = r.clone();
        let st = stack_out.iter().find(|x| r.terminal.as_deref() == Some(format!("stack:{}", x.id).as_str()));
        r.storey = match st {
            Some(st) => low_key(st),
            None => stack_out.first().and_then(low_key),
        };
        runs.push(r);
    }
    for st in &mut stack_out {
        let fr = bd.runs.iter().find(|r| r.terminal.as_deref() == Some(format!("stack:{}", st.id).as_str()));
        let foot = match fr {
            Some(f) => f.inverts[0],
            None => st.tap - foot_below,
        };
        st.foot = Some(foot);
        runs.push(DrainRun {
            role: "stack",
            points: vec![[st.p[0], st.p[1], st.top + opt.stack_above.unwrap_or(300.0)], [st.p[0], st.p[1], foot]],
            size: st.size.key.clone(),
            nominal: st.size.nominal,
            od: st.size.od,
            slope: 0.0,
            units: st.units,
            terminal: None,
            from: "stack",
            wye: false,
            inverts: [st.top, foot],
            storey: low_key(st),
        });
    }
    junctions.extend(bd.junctions.clone());
    let (rows, vs) = vent_checks(opt, &fixtures, &vents, &to_outlet, &runs, &mut failed, rules);
    let mut all_drops = drops;
    for (k, v) in &bd.drops {
        all_drops.insert(k.clone(), *v);
    }
    let stacks_out: Vec<DrainStack> = stack_out
        .iter()
        .map(|s| DrainStack {
            id: s.id.clone(),
            units: s.units,
            size: s.size.key.clone(),
            nominal: s.size.nominal,
            od: s.size.od,
            top: s.top,
            taps: s.taps.clone(),
            storeys: s.storeys,
            foot: s.foot,
        })
        .collect();
    DrainPlan {
        ok: failed.is_empty() && bd.ok,
        runs,
        vents: vs,
        vent_checks: rows,
        stacks: stacks_out,
        failed,
        notes,
        drops: all_drops,
        z_out: bd.z_out,
        clash,
        junctions,
        tees: bd.tees.clone(),
        net_ok: bd.net_ok,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    #[test]
    fn gravity_drainage_as_the_js_oracle() {
        let sizes = vec![
            DrainSize { key: "dn50".into(), nominal: 50.0, od: 50.0 },
            DrainSize { key: "dn75".into(), nominal: 75.0, od: 75.0 },
            DrainSize { key: "dn100".into(), nominal: 100.0, od: 110.0 },
            DrainSize { key: "dn150".into(), nominal: 150.0, od: 160.0 },
        ];
        let slope_of = |n: f64| -> Option<f64> {
            Some(match n as i64 {
                50 => 0.02,
                75 => 0.015,
                100 => 0.01,
                150 => 0.01,
                _ => return None,
            })
        };
        let capacity = |n: f64, _s: f64, _role: &str| -> f64 {
            match n as i64 {
                50 => 8.0,
                75 => 24.0,
                100 => 60.0,
                150 => 160.0,
                _ => 0.0,
            }
        };
        let rules = DrainRules { sizes: sizes.clone(), slope_of: &slope_of, capacity: &capacity, vent_limit: None };

        // arcOf and slopeRise
        let pts = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0]];
        close(arc_of(&pts, [400.0, 0.0, 0.0]), 400.0);
        close(arc_of(&pts, [1000.0, 200.0, 0.0]), 1200.0);
        let pieces = [SlopePiece { a: 0.0, len: 1000.0, slope: 0.02 }, SlopePiece { a: 1000.0, len: 500.0, slope: 0.01 }];
        close(slope_rise(&pieces, 500.0), 10.0);
        close(slope_rise(&pieces, 1200.0), 20.0 + 2.0);

        // two fixtures to an outlet: the Node oracle's numbers (app/mep-route/gravity.js)
        let opt = DrainOpt {
            fixtures: vec![
                DrainFixture { id: "F1".into(), p: [0.0, 0.0, -100.0], units: 1.0, dn: Some(50.0), ..DrainFixture::default() },
                DrainFixture { id: "F2".into(), p: [3000.0, 1000.0, -100.0], units: 2.0, dn: Some(50.0), ..DrainFixture::default() },
            ],
            outlet: DrainOutlet { p: [0.0, 0.0, 0.0], out: [-1.0, 0.0, 0.0], z: None },
            min_tail: Some(300.0),
            clearance: Some(25.0),
            vent_length: Some(300.0),
            ..DrainOpt::default()
        };
        let r = plan_drainage(&opt, &rules);
        assert!(r.ok, "{:?}", r.failed);
        assert!(r.failed.is_empty());
        assert_eq!(r.notes, vec!["junction-wye"]);
        close(r.z_out.unwrap(), -485.0);
        assert_eq!(r.drops.get("F2").copied(), Some(300.0));
        assert_eq!(r.drops.get("F1").copied(), Some(335.0));
        assert_eq!(r.runs.len(), 2);
        let m = &r.runs[0];
        assert_eq!((m.role, m.size.as_str(), m.nominal, m.od, m.slope, m.units), ("main", "dn50", 50.0, 50.0, 0.02, 3.0));
        assert_eq!((m.terminal.as_deref(), m.from, m.wye), (Some("F2"), "fixture", false));
        assert_eq!(
            m.points,
            vec![[3000.0, 1000.0, -100.0], [3000.0, 1000.0, -400.0], [-125.0, 1000.0, -400.0], [-125.0, 0.0, -400.0], [0.0, 0.0, -400.0]]
        );
        close(m.inverts[0], -400.0);
        close(m.inverts[1], -485.0);
        let b = &r.runs[1];
        assert_eq!((b.role, b.size.as_str(), b.nominal, b.od, b.slope, b.units), ("branch", "dn50", 50.0, 50.0, 0.02, 1.0));
        assert_eq!((b.terminal.as_deref(), b.from, b.wye), (Some("F1"), "fixture", false));
        assert_eq!(b.points, vec![[0.0, 0.0, -100.0], [0.0, 0.0, -435.0], [125.0, 0.0, -435.0], [125.0, 1000.0, -435.0]]);
        close(b.inverts[0], -435.0);
        close(b.inverts[1], -457.5);
        assert_eq!(r.vents.len(), 2);
        assert_eq!((r.vents[0].id.as_str(), r.vents[0].up), ("F2", 300.0));
        assert_eq!(r.vents[0].at, [2850.0, 1000.0, -403.0]);
        close(r.vents[0].trap_to_vent, 450.0);
        assert_eq!((r.vents[1].id.as_str(), r.vents[1].at), ("F1", [62.5, 0.0, -436.25]));
        close(r.vents[1].trap_to_vent, 397.5);
        assert_eq!(r.junctions.len(), 1);
        let j = &r.junctions[0];
        assert_eq!(
            (j.kind, j.angle, j.leaned, j.at, j.branch.as_str(), j.size.as_str(), j.nominal),
            ("wye", 45.0, false, [125.0, 1000.0, -550.0], "F1", "dn50", 50.0)
        );
        assert!(!r.clash);
        assert_eq!(r.vent_checks.len(), 2);
        assert_eq!(
            (r.vent_checks[0].id.as_str(), r.vent_checks[0].mode, r.vent_checks[0].limit, r.vent_checks[0].ok),
            ("F1", "own", None, true)
        );
        close(r.vent_checks[0].distance, 397.5);
        close(r.vent_checks[1].distance, 450.0);
        assert!(r.stacks.is_empty());

        // two storeys on one stack: the oracle's numbers again
        let opt2 = DrainOpt {
            fixtures: vec![
                DrainFixture {
                    id: "A".into(),
                    p: [0.0, 0.0, -100.0],
                    units: 1.0,
                    dn: Some(50.0),
                    stack: Some("S1".into()),
                    storey: Some("L1".into()),
                    ..DrainFixture::default()
                },
                DrainFixture {
                    id: "B".into(),
                    p: [500.0, 0.0, 2900.0],
                    units: 2.0,
                    dn: Some(50.0),
                    stack: None,
                    storey: Some("L2".into()),
                    ..DrainFixture::default()
                },
            ],
            outlet: DrainOutlet { p: [0.0, 0.0, 0.0], out: [-1.0, 0.0, 0.0], z: None },
            stacks: vec![DrainStackIn { id: "S1".into(), p: [0.0, 0.0] }],
            min_tail: Some(300.0),
            foot_below: Some(500.0),
            vent_length: Some(300.0),
            ..DrainOpt::default()
        };
        let r2 = plan_drainage(&opt2, &rules);
        assert!(r2.ok, "{:?}", r2.failed);
        assert!(r2.notes.is_empty());
        close(r2.z_out.unwrap(), -1247.0);
        assert_eq!(r2.stacks.len(), 1);
        let s = &r2.stacks[0];
        assert_eq!(
            (s.id.as_str(), s.units, s.size.as_str(), s.nominal, s.od, s.top, s.storeys),
            ("S1", 3.0, "dn50", 50.0, 50.0, 2590.0, 2)
        );
        assert_eq!(s.taps.len(), 2);
        assert_eq!((s.taps[0].storey.as_deref(), s.taps[1].storey.as_deref()), (Some("L1"), Some("L2")));
        close(s.taps[0].z, -421.0);
        close(s.taps[0].units, 1.0);
        close(s.taps[1].z, 2590.0);
        close(s.taps[1].units, 2.0);
        close(s.foot.unwrap(), -1221.0);
        let roles: Vec<&str> = r2.runs.iter().map(|r| r.role).collect();
        assert_eq!(roles, vec!["main", "main", "main", "stack"], "{roles:?}");
        let a = &r2.runs[0];
        assert_eq!((a.terminal.as_deref(), a.from, a.size.as_str(), a.units), (Some("A"), "fixture", "dn50", 1.0));
        assert_eq!((a.storey.as_deref(), a.inverts[0], a.inverts[1]), (Some("L1"), -400.0, -421.0));
        assert_eq!(
            a.points,
            vec![
                [0.0, 0.0, -100.0],
                [0.0, 0.0, -400.0],
                [325.0, 0.0, -400.0],
                [325.0, 200.0, -400.0],
                [125.0, 200.0, -400.0],
                [125.0, 0.0, -400.0],
                [0.0, 0.0, -400.0]
            ]
        );
        let b2 = &r2.runs[1];
        assert_eq!((b2.terminal.as_deref(), b2.storey.as_deref(), b2.inverts[0], b2.inverts[1]), (Some("B"), Some("L2"), 2600.0, 2590.0));
        assert_eq!(b2.points, vec![[500.0, 0.0, 2900.0], [500.0, 0.0, 2600.0], [0.0, 0.0, 2600.0]]);
        let bd = &r2.runs[2];
        assert_eq!(
            (bd.role, bd.terminal.as_deref(), bd.from, bd.storey.as_deref(), bd.size.as_str()),
            ("main", Some("stack:S1"), "stack", Some("L1"), "dn50")
        );
        assert_eq!(
            bd.points,
            vec![
                [0.0, 0.0, -1221.0],
                [325.0, 0.0, -1221.0],
                [325.0, 200.0, -1221.0],
                [-125.0, 200.0, -1221.0],
                [-125.0, 0.0, -1221.0],
                [0.0, 0.0, -1221.0]
            ]
        );
        close(bd.inverts[0], -1221.0);
        close(bd.inverts[1], -1247.0);
        let st = &r2.runs[3];
        assert_eq!(
            (st.role, st.from, st.size.as_str(), st.units, st.storey.as_deref(), st.slope),
            ("stack", "stack", "dn50", 3.0, Some("L1"), 0.0)
        );
        assert_eq!(st.points, vec![[0.0, 0.0, 2890.0], [0.0, 0.0, -1221.0]]);
        close(st.inverts[0], 2590.0);
        close(st.inverts[1], -1221.0);
        assert_eq!(r2.vents.len(), 2);
        assert_eq!((r2.vents[0].id.as_str(), r2.vents[0].at, r2.vents[0].storey.as_deref()), ("A", [150.0, 0.0, -403.0], Some("L1")));
        assert_eq!((r2.vents[1].id.as_str(), r2.vents[1].at, r2.vents[1].storey.as_deref()), ("B", [350.0, 0.0, 2597.0], Some("L2")));
        assert_eq!(r2.vent_checks.len(), 2);
        assert!(r2.vent_checks.iter().all(|c| c.ok && c.limit.is_none()));
        close(r2.vent_checks[0].distance, 450.0);
        close(r2.vent_checks[1].distance, 450.0);
    }
}
