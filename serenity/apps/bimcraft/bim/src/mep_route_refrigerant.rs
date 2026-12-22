//! mep-route/refrigerant.js — split, multi-split and VRF refrigerant pipes on the MEP.1 router (0.10 MEP.4). DOM-free,
//! app-free. The liquid and gas lines are routed as ONE path (`route_network` with a bundle as wide as both tubes and
//! the gap between them), then drawn as two parallel pipes: each corner of the path turns the offset the same way the
//! path turns (parallel transport), so the pair never crosses. Where an indoor unit's branch leaves the trunk, each line
//! gets a BRANCH KIT (a refnet joint, not a tee): the trunk is CUT there (it ends on the kit's inlet and starts again on
//! its straight outlet, at the size for what it still carries), and the branch pair starts on the kit's side outlet,
//! `offset` mm out of the plane of the two lines, so it passes over (or beside) the other line. Every line ends exactly
//! on its own port: gas to gas, liquid to liquid. NO product data: tube sizes come from the person's own line-set table
//! (`rules.line_set`) or from the units' ports; the limits (length, height difference) and equivalent lengths are typed
//! by the person; a limit left out is not checked.
//!
//! `plan_refrigerant(opt)` → [`RefPlan`]: runs (trunk / branch, gas / liquid), kits (where, the branch, what it carries,
//! through and per line, its parts with the sizes before and after), checks against the limits, lengths (total,
//! longest, per unit — the gas line as drawn), the equivalent lengths when the typed values are given, heights against
//! the outdoor unit, failed ('no-terminal' → 'no-terminals', 'no-kit', 'limit-…' with the mm over), notes
//! ('port-offset', 'size-mismatch', 'pair-clash', 'clash', 'limits-not-set', 'equivalent-lengths'), the clash.
//! Errors: route.js's and network.js's, 'no-kit' (no straight length of the trunk takes the joint), 'limit-…'.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::indexing_slicing,
    clippy::too_many_arguments,
    clippy::type_complexity
)]

use crate::mep_route::{Box3, hits_obstacle, legs_of, length_of};
use crate::mep_route_gravity::arc_of;
use crate::mep_route_network::{NetworkOpts, NetworkSource, NetworkTee, NetworkTerminal, Section, route_network};

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
/// `norm(v)`: v / |v|, with |v| = 0 read as 1.
fn norm(v: [f64; 3]) -> [f64; 3] {
    let l = crate::js::hypot3(v[0], v[1], v[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    [v[0] / l, v[1] / l, v[2] / l]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn dirs(pts: &[[f64; 3]]) -> Vec<[f64; 3]> {
    (1..pts.len()).map(|i| norm(sub(pts[i], pts[i - 1]))).collect()
}

/// The side vector of a first leg: horizontal and across it (a vertical leg: along X).
pub fn lateral0(points: &[[f64; 3]]) -> [f64; 3] {
    let d = dirs(points);
    let Some(d) = d.first().copied() else { return [1.0, 0.0, 0.0] };
    if d[2].abs() > 0.9 { [1.0, 0.0, 0.0] } else { norm(cross(d, [0.0, 0.0, 1.0])) }
}

/// A pair's port points (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefPorts {
    pub liquid: [f64; 3],
    pub gas: [f64; 3],
}

/// `stackedLateral`: the side vector a pair needs to meet two ports that stand one above the other (the liquid port
/// higher: up; lower: down) when its first leg is level; None when the ports are side by side (or unknown).
pub fn stacked_lateral(points: &[[f64; 3]], ports: Option<&RefPorts>) -> Option<[f64; 3]> {
    let ports = ports?;
    let v = sub(ports.liquid, ports.gas);
    let h = crate::js::hypot3(v[0], v[1], 0.0);
    if !(v[2].abs() > 1.0 && v[2].abs() > 2.0 * h) {
        return None;
    }
    let d = dirs(points);
    let d = *d.first()?;
    if d[2].abs() > 0.1 {
        return None;
    }
    Some([0.0, 0.0, if v[2] > 0.0 { 1.0 } else { -1.0 }])
}

/// The side vector on every leg: carried round each corner by the same turn the path makes (so a pair stays a pair).
fn laterals(points: &[[f64; 3]], l0: [f64; 3]) -> Vec<[f64; 3]> {
    let d = dirs(points);
    let mut out = vec![l0];
    for i in 1..d.len() {
        let a = d[i - 1];
        let b = d[i];
        let n = cross(a, b);
        let l = out[i - 1];
        // rotation about n taking a to b (90°): a→b, b→−a, n→n
        let la = dot(l, a);
        let lb = dot(l, b);
        let nn = norm(n);
        let ln = dot(l, nn);
        out.push(norm([la * b[0] - lb * a[0] + ln * nn[0], la * b[1] - lb * a[1] + ln * nn[1], la * b[2] - lb * a[2] + ln * nn[2]]));
    }
    out
}

/// `offsetPath(points, lateral, off)`: the polyline moved `off` mm to the side, by parallel transport.
pub fn offset_path(points: &[[f64; 3]], l0: [f64; 3], off: f64) -> Vec<[f64; 3]> {
    let d = dirs(points);
    let ls = laterals(points, l0);
    let mut out: Vec<[f64; 3]> = Vec::new();
    out.push([points[0][0] + ls[0][0] * off, points[0][1] + ls[0][1] * off, points[0][2] + ls[0][2] * off]);
    // a corner of the offset line: both offset lines meet at p + off (L − (L·b) a)
    for i in 1..points.len().saturating_sub(1) {
        let a = d[i - 1];
        let b = d[i];
        let l = ls[i - 1];
        let lb = dot(l, b);
        out.push([
            points[i][0] + off * (l[0] - lb * a[0]),
            points[i][1] + off * (l[1] - lb * a[1]),
            points[i][2] + off * (l[2] - lb * a[2]),
        ]);
    }
    let last = ls[ls.len() - 1];
    let end = points[points.len() - 1];
    out.push([end[0] + last[0] * off, end[1] + last[1] * off, end[2] + last[2] * off]);
    out
}

/// `lateralAt(points, lateral, s)`: the side vector at arc s along the path.
pub fn lateral_at(points: &[[f64; 3]], l0: [f64; 3], s: f64) -> [f64; 3] {
    let ls = laterals(points, l0);
    let mut acc = 0.0;
    for i in 1..points.len() {
        let d = sub(points[i], points[i - 1]);
        acc += crate::js::hypot3(d[0], d[1], d[2]);
        if acc > s + 1e-6 {
            return ls[i - 1];
        }
    }
    ls[ls.len() - 1]
}

/// `portLateral(points, ports)`: the side vector the pair needs at the outdoor unit — from its gas port to its liquid
/// port, square to the first leg; None when they do not say.
pub fn port_lateral(points: &[[f64; 3]], ports: Option<&RefPorts>) -> Option<[f64; 3]> {
    let ports = ports?;
    let d = dirs(points);
    let d = *d.first()?;
    let v = sub(ports.liquid, ports.gas);
    let dv = dot(v, d);
    let w = [v[0] - dv * d[0], v[1] - dv * d[1], v[2] - dv * d[2]];
    let mut k = 0usize;
    for b in 1..3 {
        if w[b].abs() > w[k].abs() {
            k = b;
        }
    }
    let rest = (0..3).filter(|i| *i != k).map(|i| w[i]).collect::<Vec<_>>();
    let rest = crate::js::hypot3(rest[0], rest[1], 0.0);
    if !(w[k].abs() > 1.0 && w[k].abs() > 2.0 * rest) {
        return None;
    }
    let mut out = [0.0_f64; 3];
    out[k] = if w[k] > 0.0 {
        1.0
    } else if w[k] < 0.0 {
        -1.0
    } else {
        0.0
    };
    Some(out)
}

fn axis_of_leg(a: [f64; 3], b: [f64; 3]) -> usize {
    let mut m = 0usize;
    for k in 0..3 {
        if (b[k] - a[k]).abs() > (b[m] - a[m]).abs() {
            m = k;
        }
    }
    m
}

/// Same points and straight-through corners dropped.
fn tidy(pts: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = Vec::new();
    for p in pts {
        let d = sub(*p, *out.last().unwrap_or(p));
        if out.is_empty() || crate::js::hypot3(d[0], d[1], d[2]) > 0.05 {
            out.push(*p);
        }
    }
    let mut i = out.len() as i64 - 2;
    while i >= 1 {
        let iu = i as usize;
        if dot(norm(sub(out[iu], out[iu - 1])), norm(sub(out[iu + 1], out[iu]))) > 1.0 - 1e-9 {
            out.remove(iu);
        }
        i -= 1;
    }
    out
}

/// The head of a path moved by v: on each axis the points move up to the first leg along that axis, which takes it up
/// (longer or shorter). None: that leg gets too short.
fn shift_head(points: &[[f64; 3]], v: [f64; 3], min_leg: f64) -> Option<Vec<[f64; 3]>> {
    let mut out = points.to_vec();
    for k in 0..3 {
        if v[k].abs() < 1e-6 {
            continue;
        }
        for i in 0..out.len() {
            out[i][k] += v[k];
            if i + 1 < out.len() && axis_of_leg(points[i], points[i + 1]) == k {
                let was = points[i + 1][k] - points[i][k];
                let now = out[i + 1][k] - out[i][k];
                if was * now <= 0.0 || now.abs() < min_leg - 1e-9 {
                    return None;
                }
                break;
            }
        }
    }
    Some(out)
}

/// The end of a path carried to `target` (the first point stays): a leg along the axis takes it up, else a jog is put
/// into a long leg. None: no room.
fn snap_tail(points: &[[f64; 3]], target: [f64; 3], min_leg: f64, jog: &[usize]) -> Option<Vec<[f64; 3]>> {
    let mut pts = points.to_vec();
    for k in 0..3 {
        let d = target[k] - pts[pts.len() - 1][k];
        if d.abs() < 0.05 {
            continue;
        }
        let mut next = pts.clone();
        let mut done = false;
        if !jog.contains(&k) {
            for i in (1..next.len()).rev() {
                next[i][k] += d;
                if axis_of_leg(pts[i - 1], pts[i]) != k {
                    continue;
                }
                let was = pts[i][k] - pts[i - 1][k];
                let now = next[i][k] - next[i - 1][k];
                done = was * now > 0.0 && now.abs() >= min_leg - 1e-9;
                break;
            }
        }
        if done {
            pts = next;
            continue;
        }
        if d.abs() < min_leg - 1e-9 {
            return None;
        }
        let mut j: Option<usize> = None;
        for i in (1..pts.len()).rev() {
            let s = sub(pts[i], pts[i - 1]);
            if axis_of_leg(pts[i - 1], pts[i]) != k && crate::js::hypot3(s[0], s[1], s[2]) >= 2.0 * min_leg + 2.0 {
                j = Some(i);
                break;
            }
        }
        let j = j?;
        // near the far end of that leg (by the unit), clear of its corner
        let a = pts[j - 1];
        let b = pts[j];
        let s = sub(b, a);
        let l = crate::js::hypot3(s[0], s[1], s[2]);
        let back = crate::js::min(l / 2.0, crate::js::max(150.0, min_leg + 40.0));
        let m = [b[0] + (a[0] - b[0]) * back / l, b[1] + (a[1] - b[1]) * back / l, b[2] + (a[2] - b[2]) * back / l];
        let mut m2 = m;
        m2[k] += d;
        let mut np: Vec<[f64; 3]> = pts[..j].to_vec();
        np.push(m);
        np.push(m2);
        for p in &pts[j..] {
            let mut q = *p;
            q[k] += d;
            np.push(q);
        }
        pts = np;
    }
    let last = pts.len() - 1;
    pts[last] = target;
    Some(pts)
}

/// A pair of paths (gas, liquid), either may be missing.
#[derive(Debug, Clone, PartialEq, Default)]
struct PairPath {
    gas: Option<Vec<[f64; 3]>>,
    liquid: Option<Vec<[f64; 3]>>,
}

/// The leg minimum per line and their tube outside diameters (for the pair's boxes).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct MinLeg {
    gas: f64,
    liquid: f64,
    od_gas: f64,
    od_liquid: f64,
}

/// Both lines of a pair carried to their ports (`to` = gas/liquid, a missing one stays): where taking the difference
/// up in an earlier leg would lay one line on the other, it is taken up by a jog near the end instead.
fn snap_pair(pts: &PairPath, to: Option<&RefPorts>, ml: &MinLeg) -> PairPath {
    let mut first: Option<PairPath> = None;
    for jog in [&[][..], &[2][..], &[1][..], &[0][..], &[0, 1, 2][..]] {
        let gas = match to {
            Some(t) => snap_tail(pts.gas.as_deref().unwrap_or(&[]), t.gas, ml.gas, jog),
            None => pts.gas.clone(),
        };
        let liquid = match to {
            Some(t) => snap_tail(pts.liquid.as_deref().unwrap_or(&[]), t.liquid, ml.liquid, jog),
            None => pts.liquid.clone(),
        };
        let out = PairPath { gas, liquid };
        if out.gas.is_none() || out.liquid.is_none() {
            if first.is_none() {
                first = Some(out);
            }
            continue;
        }
        let touch =
            lines_touch(&[(out.gas.clone().unwrap_or_default(), ml.od_gas), (out.liquid.clone().unwrap_or_default(), ml.od_liquid)]);
        if !touch {
            return out;
        }
        if first.as_ref().is_none_or(|f| f.gas.is_none() || f.liquid.is_none()) {
            first = Some(out);
        }
    }
    let over = to.and_then(|t| hop(pts, t, ml));
    let taken = over
        .filter(|o| !lines_touch(&[(o.gas.clone().unwrap_or_default(), ml.od_gas), (o.liquid.clone().unwrap_or_default(), ml.od_liquid)]));
    taken.or(first).unwrap_or_default()
}

/// The pair arrives the wrong way round for the two ports: on the last leg the liquid line steps up, both move across
/// (the gas under it), the liquid steps down.
fn hop(pts: &PairPath, to: &RefPorts, ml: &MinLeg) -> Option<PairPath> {
    let gas_pts = pts.gas.as_ref()?;
    let liq_pts = pts.liquid.as_ref()?;
    let u = axis_of_leg(gas_pts[gas_pts.len() - 2], gas_pts[gas_pts.len() - 1]);
    if axis_of_leg(liq_pts[liq_pts.len() - 2], liq_pts[liq_pts.len() - 1]) != u {
        return None;
    }
    let diff = |line: &[[f64; 3]], end: [f64; 3]| -> [f64; 3] {
        let l = line[line.len() - 1];
        [end[0] - l[0], end[1] - l[1], end[2] - l[2]]
    };
    let dg = diff(gas_pts, to.gas);
    let dl = diff(liq_pts, to.liquid);
    let mut others: Vec<usize> = (0..3).filter(|k| *k != u).collect();
    others.sort_by(|a, b| dg[*b].abs().partial_cmp(&dg[*a].abs()).unwrap_or(std::cmp::Ordering::Equal));
    let s = others[0];
    let n = 3 - u - s;
    if dg[n].abs() > 0.05 || dl[n].abs() > 0.05 {
        return None;
    }
    let h = (ml.od_gas + ml.od_liquid) / 2.0 + 25.0;
    let step = crate::js::max(crate::js::max(ml.gas, ml.liquid), h) + 10.0;
    if dg[s].abs() < ml.gas || dl[s].abs() < ml.liquid {
        return None;
    }
    let build =
        |p: &[[f64; 3]], end: [f64; 3], hops: &dyn Fn(&dyn Fn(f64, bool, f64) -> [f64; 3]) -> Vec<[f64; 3]>| -> Option<Vec<[f64; 3]>> {
            let a = p[p.len() - 2];
            let dir = (end[u] - a[u]).signum();
            if dir == 0.0 || (end[u] - a[u]).abs() < 4.0 * step {
                return None;
            }
            // a point on the last leg, `back` short of the port, moved `up` and (across = true) over to the port's line
            let at = move |back: f64, across: bool, up: f64| -> [f64; 3] {
                let mut q = a;
                for k in 0..3 {
                    q[k] = if k == u {
                        end[u] - dir * back
                    } else if k == s {
                        if across { end[s] } else { a[k] }
                    } else if k == n {
                        a[k] + up
                    } else {
                        a[k]
                    };
                }
                q
            };
            let mut all: Vec<[f64; 3]> = p[..p.len() - 1].to_vec();
            all.extend(hops(&at));
            all.push(end);
            Some(tidy(&all))
        };
    let gas = build(gas_pts, to.gas, &|at| vec![at(2.0 * step, false, 0.0), at(2.0 * step, true, 0.0)]);
    let liquid = build(liq_pts, to.liquid, &|at| {
        vec![at(3.0 * step, false, 0.0), at(3.0 * step, false, h), at(3.0 * step, true, h), at(step, true, h), at(step, true, 0.0)]
    });
    match (gas, liquid) {
        (Some(g), Some(l)) => Some(PairPath { gas: Some(g), liquid: Some(l) }),
        _ => None,
    }
}

/// Do two drawn lines run into each other? (orthogonal legs as boxes of their tube)
fn lines_touch(runs: &[(Vec<[f64; 3]>, f64)]) -> bool {
    let boxes: Vec<Vec<[[f64; 2]; 3]>> = runs
        .iter()
        .map(|(pts, od)| {
            legs_of(pts)
                .iter()
                .map(|l| {
                    let k = axis_of_leg(l.a, l.b);
                    let mut out = [[0.0_f64; 2]; 3];
                    for (i, slot) in out.iter_mut().enumerate() {
                        let h = if i == k { 0.0 } else { od / 2.0 };
                        *slot = [crate::js::min(l.a[i], l.b[i]) - h, crate::js::max(l.a[i], l.b[i]) + h];
                    }
                    out
                })
                .collect()
        })
        .collect();
    for a in 0..runs.len() {
        for b in a + 1..runs.len() {
            for x in &boxes[a] {
                for y in &boxes[b] {
                    if (0..3).all(|i| crate::js::min(x[i][1], y[i][1]) - crate::js::max(x[i][0], y[i][0]) > 0.5) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// A pair of tube sizes: the key and the outside diameter (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefSize {
    pub key: String,
    pub od: f64,
}

/// What the person's line-set table says for a capacity: the liquid and gas tube sizes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefPair {
    pub liquid: RefSize,
    pub gas: RefSize,
}

/// The host's rules of the maker: line-set table by capacity, `gap` (25), `min_leg` (0) or `min_leg_of(od)`, `kit_length`
/// (200), `kit_offset` (80), `kit_lead` (150), and `equivalent(kind, line, size_key)` → mm (typed: none shipped).
pub struct RefRules<'a> {
    pub line_set: Option<&'a dyn Fn(f64) -> Option<RefPair>>,
    pub gap: Option<f64>,
    pub min_leg: Option<f64>,
    pub min_leg_of: Option<&'a dyn Fn(f64) -> f64>,
    pub kit_length: Option<f64>,
    pub kit_offset: Option<f64>,
    pub kit_lead: Option<f64>,
    pub equivalent: Option<&'a dyn Fn(&str, &str, &str) -> f64>,
}

/// The outdoor unit: its place, its facing, its own port sizes and real port points.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefOutdoor {
    pub p: [f64; 3],
    pub out: [f64; 3],
    pub liquid: Option<RefSize>,
    pub gas: Option<RefSize>,
    pub ports: Option<RefPorts>,
}

/// An indoor unit: its place, facing, capacity (default 1), its own port sizes and real port points.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefUnit {
    pub id: String,
    pub p: [f64; 3],
    pub out: [f64; 3],
    pub capacity: Option<f64>,
    pub liquid: Option<RefSize>,
    pub gas: Option<RefSize>,
    pub ports: Option<RefPorts>,
}

/// The person's limits (mm), any left out = not checked.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RefLimits {
    pub max_total: Option<f64>,
    pub max_longest: Option<f64>,
    pub max_outdoor_above: Option<f64>,
    pub max_outdoor_below: Option<f64>,
    pub max_indoor_indoor: Option<f64>,
}

/// `plan_refrigerant`'s input.
pub struct RefOpt<'a> {
    pub outdoor: RefOutdoor,
    pub indoors: Vec<RefUnit>,
    pub obstacles: Vec<Box3>,
    pub rules: &'a RefRules<'a>,
    pub limits: Option<RefLimits>,
    pub clearance: Option<f64>,
}

/// What an end stands on.
#[derive(Debug, Clone, PartialEq)]
pub enum RefEnd {
    Outdoor,
    Unit(String),
    Kit { index: usize, port: &'static str },
}

/// One run of a line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefRun {
    /// "trunk" | "branch"
    pub role: &'static str,
    /// "gas" | "liquid"
    pub line: &'static str,
    pub points: Vec<[f64; 3]>,
    pub size: String,
    pub od: f64,
    pub capacity: f64,
    pub terminal: Option<String>,
    pub from: Option<RefEnd>,
    pub to: Option<RefEnd>,
}

/// One line's part of a branch kit: where it sits on the kit, the size before, after the inlet and after the outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefPart {
    pub line: &'static str,
    pub at: [f64; 3],
    pub input: RefSize,
    pub a: RefSize,
    pub b: RefSize,
}

/// A branch kit: where, the branch unit, what it carries and through, its length and offset, its through vector `f` and
/// side outlet direction `o`, and its two parts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefKit {
    pub at: [f64; 3],
    pub branch: String,
    pub capacity: f64,
    pub through: f64,
    pub length: f64,
    pub offset: f64,
    pub f: [f64; 3],
    pub o: [f64; 3],
    pub parts: Vec<RefPart>,
}

/// One limit check.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefCheck {
    pub key: &'static str,
    pub id: Option<String>,
    pub value: f64,
    pub limit: f64,
    pub ok: bool,
}

/// Lengths: the total, the longest path, and per unit.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefLengths {
    pub total: f64,
    pub longest: f64,
    pub per_unit: Vec<(String, f64)>,
}

/// A failure: the unit (or 'limits'), the key, and the mm over.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefFailed {
    pub id: Option<String>,
    pub error: String,
    pub over: Option<f64>,
}

/// `plan_refrigerant`'s answer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RefPlan {
    pub ok: bool,
    pub runs: Vec<RefRun>,
    pub kits: Vec<RefKit>,
    pub checks: Vec<RefCheck>,
    pub lengths: Option<RefLengths>,
    pub equivalent: Option<RefLengths>,
    pub heights: Vec<(String, f64)>,
    pub failed: Vec<RefFailed>,
    pub notes: Vec<&'static str>,
    pub clash: bool,
    pub tees: Vec<NetworkTee>,
    pub net_ok: bool,
}

const GAS: usize = 0;
const LIQUID: usize = 1;
fn line_of(i: usize) -> &'static str {
    if i == GAS { "gas" } else { "liquid" }
}

#[derive(Debug, Clone, Default)]
struct PairRes {
    liquid: RefSize,
    gas: RefSize,
    w: f64,
}
impl PairRes {
    fn sz(&self, line: usize) -> RefSize {
        if line == GAS { self.gas.clone() } else { self.liquid.clone() }
    }
}

#[derive(Debug, Clone)]
struct Cut {
    i: usize,
    p: [f64; 3],
    off: f64,
}

struct Joint {
    s0: f64,
    s1: f64,
    length: f64,
    f: [f64; 3],
    o: [f64; 3],
    centre: Vec<[f64; 3]>,
    unit: usize,
    flow: f64,
}

/// `planRefrigerant(opt)`: the refrigerant lines of a split, multi-split or VRF system.
pub fn plan_refrigerant<'a>(opt: &RefOpt<'a>) -> RefPlan {
    let rules = opt.rules;
    let gap = rules.gap.unwrap_or(25.0);
    let mut failed: Vec<RefFailed> = Vec::new();
    let mut notes: Vec<&'static str> = Vec::new();
    let units: Vec<RefUnit> = opt.indoors.clone();
    let empty = |f: Vec<RefFailed>| -> RefPlan { RefPlan { ok: false, failed: f, notes: notes.clone(), ..RefPlan::default() } };
    if units.is_empty() {
        return empty(vec![RefFailed { id: None, error: "no-terminals".into(), over: None }]);
    }
    let pair = |cap: f64, u: Option<&RefUnit>| -> PairRes {
        let t = match rules.line_set {
            Some(ls) if cap > 0.0 => ls(cap),
            _ => None,
        };
        let liquid = t
            .as_ref()
            .map(|p| p.liquid.clone())
            .or_else(|| u.and_then(|u| u.liquid.clone()))
            .or_else(|| opt.outdoor.liquid.clone())
            .unwrap_or_default();
        let gas = t
            .as_ref()
            .map(|p| p.gas.clone())
            .or_else(|| u.and_then(|u| u.gas.clone()))
            .or_else(|| opt.outdoor.gas.clone())
            .unwrap_or_default();
        let w = liquid.od + gas.od + gap;
        PairRes { liquid, gas, w }
    };
    let sec_of = |cap: f64, u: Option<&RefUnit>| -> Section {
        let q = pair(cap, u);
        Section { shape: "round".into(), w: q.w, h: crate::js::max(q.liquid.od, q.gas.od) }
    };
    let total: f64 = units.iter().map(|u| u.capacity.unwrap_or(1.0)).sum();
    let terminals: Vec<NetworkTerminal> = units
        .iter()
        .map(|u| NetworkTerminal {
            id: u.id.clone(),
            p: u.p,
            out: u.out,
            flow: u.capacity.unwrap_or(1.0),
            section: Some(sec_of(u.capacity.unwrap_or(1.0), Some(u))),
        })
        .collect();
    let mut nopts = NetworkOpts::new(
        NetworkSource { p: opt.outdoor.p, out: opt.outdoor.out, section: Some(sec_of(total, None)) },
        terminals,
        opt.obstacles.clone(),
    );
    nopts.pipe = true;
    nopts.clearance = Some(opt.clearance.unwrap_or(25.0));
    let net = route_network(&nopts, &|c: f64| sec_of(c, None));
    if !net.ok {
        let f: Vec<RefFailed> = net.failed.iter().map(|x| RefFailed { id: x.id.clone(), error: x.error.clone(), over: None }).collect();
        return empty(f);
    }
    for f in &net.failed {
        failed.push(RefFailed { id: f.id.clone(), error: f.error.clone(), over: None });
    }
    let main = net.paths[0].clone();
    let op = opt.outdoor.ports.clone();
    let pl = port_lateral(&main.points, op.as_ref());
    let l0 = pl.unwrap_or_else(|| lateral0(&main.points));
    let big = pair(total, None);
    let od_max = crate::js::max(big.liquid.od, big.gas.od);
    // one spacing for the whole network, so a kit's three ends and the pair on both sides of it line up; the outdoor
    // unit's own port spacing when it is wider
    let port_gap = match (&pl, &op) {
        (Some(pl), Some(o)) => dot(sub(o.liquid, o.gas), *pl).abs(),
        _ => 0.0,
    };
    let sep = crate::js::max((big.liquid.od + big.gas.od) / 2.0 + gap, port_gap);
    let min_leg_of = |od: f64| -> f64 {
        match rules.min_leg_of {
            Some(f) => f(od),
            None => rules.min_leg.unwrap_or(0.0),
        }
    };
    let min_leg = min_leg_of(od_max);
    let legs = legs_of(&main.points);
    let mut start: Vec<f64> = Vec::new();
    {
        let mut a = 0.0;
        for l in &legs {
            start.push(a);
            a += l.len;
        }
    }
    let at = |s: f64| -> [f64; 3] {
        let mut i = 0usize;
        while i < legs.len() - 1 && s > start[i] + legs[i].len {
            i += 1;
        }
        let d = norm(sub(legs[i].b, legs[i].a));
        [legs[i].a[0] + d[0] * (s - start[i]), legs[i].a[1] + d[1] * (s - start[i]), legs[i].a[2] + d[2] * (s - start[i])]
    };
    // ---- the joints: where each one sits on a straight leg of the trunk, and the branch that leaves its side outlet ----
    let room = sep / 2.0 + 2.0 * od_max + 10.0;
    let offset = crate::js::max(rules.kit_offset.unwrap_or(80.0), 3.0 * big.gas.od);
    let lead = crate::js::max(rules.kit_lead.unwrap_or(150.0), sep / 2.0 + min_leg + 10.0);
    let mut joints: Vec<Joint> = Vec::new();
    let mut after = 0.0;
    let mut tee_list: Vec<(f64, NetworkTee)> = net.tees.iter().map(|t| (arc_of(&main.points, t.at), t.clone())).collect();
    tee_list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    for (ts, t) in &tee_list {
        let Some(br) = net.runs.iter().find(|x| x.role == "branch" && x.path == t.branch) else { continue };
        let Some(u_i) = units.iter().position(|x| Some(&x.id) == br.terminal.as_ref()) else { continue };
        let u = &units[u_i];
        let i = t.leg;
        let f = norm(sub(legs[i].b, legs[i].a));
        let lo = crate::js::max(start[i] + if i == 0 { 50.0 } else { room }, after + 50.0);
        let hi = start[i] + legs[i].len - if i == legs.len() - 1 { 50.0 } else { room };
        let length = [rules.kit_length.unwrap_or(200.0), 150.0, 120.0].into_iter().find(|x| lo + x <= hi + 1e-9);
        let mut made: Option<Joint> = None;
        if let Some(length) = length {
            let lat = lateral_at(&main.points, l0, ts - 1e-3);
            let c = norm(cross(f, lat));
            let c = [c[0].round(), c[1].round(), c[2].round()];
            let db = norm(sub(br.points[1], br.points[0]));
            let to = sub(u.p, t.at);
            let score = |o: [f64; 3]| -> f64 { 1e9 * dot(o, db) + dot(o, to) + 0.5 * o[2] };
            let so = crate::js::max(lo + length, crate::js::min(hi, ts - lead));
            let c2 = [-c[0], -c[1], -c[2]];
            let mut cand = vec![c, c2];
            cand.sort_by(|a, b| score(*b).partial_cmp(&score(*a)).unwrap_or(std::cmp::Ordering::Equal));
            for o in cand {
                if dot(o, db) < -0.5 {
                    continue;
                }
                let shift = [
                    f[0] * (so + lead - ts) + o[0] * offset,
                    f[1] * (so + lead - ts) + o[1] * offset,
                    f[2] * (so + lead - ts) + o[2] * offset,
                ];
                let Some(moved) = shift_head(&br.points, shift, min_leg) else { continue };
                let o0 = at(so);
                let mut centre_pts: Vec<[f64; 3]> = vec![[o0[0] + o[0] * offset, o0[1] + o[1] * offset, o0[2] + o[2] * offset]];
                centre_pts.extend(moved);
                let centre = tidy(&centre_pts);
                made = Some(Joint { s0: so - length, s1: so, length, f, o, centre, unit: u_i, flow: br.flow });
                break;
            }
        }
        let Some(made) = made else {
            failed.push(RefFailed { id: br.terminal.clone(), error: "no-kit".into(), over: None });
            continue;
        };
        after = made.s1;
        joints.push(made);
    }
    // ---- the trunk: each line drawn whole from the outdoor port to the farthest unit's port, then cut at the joints ----
    let last_i = units.iter().position(|x| Some(&x.id) == main.terminal.as_ref()).unwrap_or(units.len() - 1);
    let last = units[last_i].clone();
    let mut runs: Vec<RefRun> = Vec::new();
    let mut kits: Vec<RefKit> = Vec::new();
    let notes_ref = &mut notes;
    let mut short = || {
        if !notes_ref.contains(&"port-offset") {
            notes_ref.push("port-offset");
        }
    };
    let limits_of = |q: &PairRes| -> MinLeg {
        MinLeg { gas: min_leg_of(q.gas.od), liquid: min_leg_of(q.liquid.od), od_gas: q.gas.od, od_liquid: q.liquid.od }
    };
    let mut from: [Option<RefEnd>; 2] = [Some(RefEnd::Outdoor), Some(RefEnd::Outdoor)];
    let mut to_end: [Option<RefEnd>; 2] = [Some(RefEnd::Unit(last.id.clone())), Some(RefEnd::Unit(last.id.clone()))];
    let mut start0: [Vec<[f64; 3]>; 2] = [Vec::new(), Vec::new()];
    for (line, side) in [(GAS, -1.0_f64), (LIQUID, 1.0_f64)] {
        let mut pts = offset_path(&main.points, l0, side * sep / 2.0);
        let port = match (&op, line) {
            (Some(o), GAS) => Some(o.gas),
            (Some(o), _) => Some(o.liquid),
            _ => None,
        };
        if let Some(p) = port {
            let mut rev = pts.clone();
            rev.reverse();
            match snap_tail(&rev, p, min_leg_of(big.sz(line).od), &[]) {
                Some(q) => {
                    let mut r2 = q;
                    r2.reverse();
                    pts = r2;
                }
                None => {
                    from[line] = None;
                    short();
                }
            }
        }
        start0[line] = pts;
    }
    let whole = snap_pair(
        &PairPath { gas: Some(start0[GAS].clone()), liquid: Some(start0[LIQUID].clone()) },
        last.ports.as_ref(),
        &limits_of(&big),
    );
    let mut rest: [Vec<[f64; 3]>; 2] = [Vec::new(), Vec::new()];
    for line in [GAS, LIQUID] {
        let w = if line == GAS { whole.gas.clone() } else { whole.liquid.clone() };
        match w {
            Some(p) => rest[line] = p,
            None => {
                rest[line] = start0[line].clone();
                to_end[line] = None;
                short();
            }
        }
    }
    // where a station of the centre line lies on one of the lines: the leg that runs the same way and holds that
    // coordinate, nearest the centre
    let cut_at = |pts: &[[f64; 3]], st: f64, f: [f64; 3]| -> Option<Cut> {
        let c = at(st);
        let k = (0..3).find(|i| f[*i].abs() > 0.5)?;
        let mut best: Option<Cut> = None;
        for i in 1..pts.len() {
            let a = pts[i - 1];
            let b = pts[i];
            if axis_of_leg(a, b) != k
                || (b[k] - a[k]) * f[k] <= 0.0
                || c[k] < crate::js::min(a[k], b[k])
                || c[k] > crate::js::max(a[k], b[k])
            {
                continue;
            }
            let mut p = a;
            p[k] = c[k];
            let dd = sub(p, c);
            let off = crate::js::hypot3(dd[0], dd[1], dd[2]);
            if best.as_ref().is_none_or(|b0| off < b0.off) {
                best = Some(Cut { i, p, off });
            }
        }
        best
    };
    // a unit's own pipes take its connection sizes; between the joints the table sizes the trunk by what it still carries
    let own = |u: &RefUnit, cap: f64| -> PairRes {
        match (&u.liquid, &u.gas) {
            (Some(l), Some(g)) => PairRes { liquid: l.clone(), gas: g.clone(), w: l.od + g.od + gap },
            _ => pair(cap, Some(u)),
        }
    };
    let last_cap = last.capacity.unwrap_or(1.0);
    let mut carried: f64 = last_cap + joints.iter().map(|j| j.flow).sum::<f64>();
    for (ji, j) in joints.iter().enumerate() {
        let mut cuts: [Option<(Cut, Cut)>; 2] = [None, None];
        for line in [GAS, LIQUID] {
            let c0 = cut_at(&rest[line], j.s0, j.f);
            let c1 = cut_at(&rest[line], j.s1, j.f);
            if let (Some(c0), Some(c1)) = (c0, c1)
                && c0.i == c1.i
            {
                cuts[line] = Some((c0, c1));
            }
        }
        if cuts[GAS].is_none() || cuts[LIQUID].is_none() {
            failed.push(RefFailed { id: Some(units[j.unit].id.clone()), error: "no-kit".into(), over: None });
            continue;
        }
        let n = kits.len();
        let q = pair(carried, None);
        let through = carried - j.flow;
        let qa = if ji == joints.len() - 1 { own(&last, through) } else { pair(through, None) };
        let uj = &units[j.unit];
        let qb = own(uj, j.flow);
        let mut parts: Vec<RefPart> = Vec::new();
        let mut outlet: [[f64; 3]; 2] = [[0.0; 3]; 2];
        for line in [GAS, LIQUID] {
            let (c0, c1) = cuts[line].clone().unwrap_or((Cut { i: 0, p: [0.0; 3], off: 0.0 }, Cut { i: 0, p: [0.0; 3], off: 0.0 }));
            let mut trunk_pts: Vec<[f64; 3]> = rest[line][..c0.i].to_vec();
            trunk_pts.push(c0.p);
            let sz = q.sz(line);
            runs.push(RefRun {
                role: "trunk",
                line: line_of(line),
                points: tidy(&trunk_pts),
                size: sz.key.clone(),
                od: sz.od,
                capacity: carried,
                terminal: None,
                from: from[line].clone(),
                to: Some(RefEnd::Kit { index: n, port: "inlet" }),
            });
            let mut new_rest: Vec<[f64; 3]> = vec![c1.p];
            new_rest.extend(rest[line][c1.i..].iter().copied());
            rest[line] = new_rest;
            from[line] = Some(RefEnd::Kit { index: n, port: "branch-a" });
            let mid = [(c0.p[0] + c1.p[0]) / 2.0, (c0.p[1] + c1.p[1]) / 2.0, (c0.p[2] + c1.p[2]) / 2.0];
            parts.push(RefPart { line: line_of(line), at: mid, input: sz, a: qa.sz(line), b: qb.sz(line) });
            outlet[line] = [c1.p[0] + j.o[0] * offset, c1.p[1] + j.o[1] * offset, c1.p[2] + j.o[2] * offset];
        }
        let at0 =
            [(parts[0].at[0] + parts[1].at[0]) / 2.0, (parts[0].at[1] + parts[1].at[1]) / 2.0, (parts[0].at[2] + parts[1].at[2]) / 2.0];
        kits.push(RefKit { at: at0, branch: uj.id.clone(), capacity: j.flow, through, length: j.length, offset, f: j.f, o: j.o, parts });
        // the branch pair starts on the two side outlets, as far apart as the joints stand
        let apart = sub(outlet[LIQUID], outlet[GAS]);
        let width = crate::js::hypot3(apart[0], apart[1], apart[2]);
        let lat = [apart[0] / width, apart[1] / width, apart[2] / width];
        let first_mid = [
            (outlet[GAS][0] + outlet[LIQUID][0]) / 2.0,
            (outlet[GAS][1] + outlet[LIQUID][1]) / 2.0,
            (outlet[GAS][2] + outlet[LIQUID][2]) / 2.0,
        ];
        let mut centre: Vec<[f64; 3]> = vec![first_mid];
        centre.extend(j.centre.iter().skip(1).copied());
        // (the centre path was planned between the two lines as first drawn: its first corner is brought level)
        let level = [
            if j.f[0].abs() > 0.5 { 0.0 } else { centre[0][0] - j.centre[0][0] },
            if j.f[1].abs() > 0.5 { 0.0 } else { centre[0][1] - j.centre[0][1] },
            if j.f[2].abs() > 0.5 { 0.0 } else { centre[0][2] - j.centre[0][2] },
        ];
        let body = shift_head(&j.centre, level, 0.0).unwrap_or_else(|| j.centre.clone());
        let mut drawn: [Vec<[f64; 3]>; 2] = [Vec::new(), Vec::new()];
        let mut src_pts: Vec<[f64; 3]> = vec![centre[0]];
        src_pts.extend(body.iter().skip(1).copied());
        let src_tidy = tidy(&src_pts);
        for (line, side) in [(GAS, -1.0_f64), (LIQUID, 1.0_f64)] {
            let mut d = offset_path(&src_tidy, lat, side * width / 2.0);
            if !d.is_empty() {
                d[0] = outlet[line];
            }
            drawn[line] = d;
        }
        let snapped =
            snap_pair(&PairPath { gas: Some(drawn[GAS].clone()), liquid: Some(drawn[LIQUID].clone()) }, uj.ports.as_ref(), &limits_of(&qb));
        for line in [GAS, LIQUID] {
            let mut to = Some(RefEnd::Unit(uj.id.clone()));
            let s = if line == GAS { snapped.gas.clone() } else { snapped.liquid.clone() };
            let pts = match s {
                Some(p) => p,
                None => {
                    to = None;
                    short();
                    drawn[line].clone()
                }
            };
            let sz = qb.sz(line);
            runs.push(RefRun {
                role: "branch",
                line: line_of(line),
                points: tidy(&pts),
                size: sz.key,
                od: sz.od,
                capacity: j.flow,
                terminal: Some(uj.id.clone()),
                from: Some(RefEnd::Kit { index: n, port: "branch-b" }),
                to,
            });
        }
        carried = through;
    }
    let qe = own(&last, carried);
    for line in [GAS, LIQUID] {
        let sz = qe.sz(line);
        runs.push(RefRun {
            role: "trunk",
            line: line_of(line),
            points: tidy(&rest[line]),
            size: sz.key,
            od: sz.od,
            capacity: carried,
            terminal: Some(last.id.clone()),
            from: from[line].clone(),
            to: to_end[line].clone(),
        });
    }
    if op.is_some() {
        for r in runs.iter().filter(|r| r.from == Some(RefEnd::Outdoor)) {
            let o0 = if r.line == "gas" { &opt.outdoor.gas } else { &opt.outdoor.liquid };
            if let Some(o0) = o0
                && o0.key != r.size
                && !notes.contains(&"size-mismatch")
            {
                notes.push("size-mismatch");
            }
        }
    }
    // ---- lengths (the gas line as drawn) and heights against the person's limits ----
    let eq_fn: Option<Box<dyn Fn(&str, &str) -> f64 + 'a>> = rules.equivalent.map(|f| {
        let g: Box<dyn Fn(&str, &str) -> f64 + 'a> = Box::new(move |kind: &str, key: &str| {
            let v = f(kind, "gas", key);
            if v.is_finite() && v != 0.0 { v } else { 0.0 }
        });
        g
    });
    let eq = |kind: &str, key: &str| -> f64 {
        match &eq_fn {
            Some(f) => f(kind, key),
            None => 0.0,
        }
    };
    let gas_runs: Vec<usize> = runs.iter().enumerate().filter(|(_, r)| r.line == "gas").map(|(i, _)| i).collect();
    let trunk_idx: Vec<usize> = gas_runs.iter().copied().filter(|i| runs[*i].role == "trunk").collect();
    let bends =
        |r: &RefRun| -> f64 { runs_len_pts(&r.points).saturating_sub(2) as f64 * if eq_fn.is_some() { eq("bend", &r.size) } else { 0.0 } };
    let mut per: Vec<(String, f64)> = Vec::new();
    let mut eq_per: Vec<(String, f64)> = Vec::new();
    let mut heights: Vec<(String, f64)> = Vec::new();
    let mut checks: Vec<RefCheck> = Vec::new();
    let mut straight = 0.0;
    let mut extra = 0.0;
    let mut before = 0.0;
    let mut before_eq = 0.0;
    for (n, &ri) in trunk_idx.iter().enumerate() {
        let r = &runs[ri];
        let l = length_of(&r.points);
        before += l;
        before_eq += bends(r);
        straight += l;
        extra += bends(r);
        let Some(k) = kits.get(n) else {
            per.push((r.terminal.clone().unwrap_or_default(), before));
            eq_per.push((r.terminal.clone().unwrap_or_default(), before + before_eq));
            continue;
        };
        before += k.length;
        straight += k.length;
        let b_i = gas_runs.iter().copied().find(|i| runs[*i].role == "branch" && runs[*i].terminal.as_deref() == Some(k.branch.as_str()));
        let (bl, own_e) = match b_i {
            Some(bi) => {
                let b = &runs[bi];
                let bl = length_of(&b.points);
                let own_e = bends(b) + if eq_fn.is_some() { eq("kit", &b.size) } else { 0.0 };
                (bl, own_e)
            }
            None => (0.0, 0.0),
        };
        per.push((k.branch.clone(), before + bl));
        eq_per.push((k.branch.clone(), before + bl + before_eq + own_e));
        straight += bl;
        extra += own_e;
    }
    let reached: Vec<&RefUnit> = units.iter().filter(|u| per.iter().any(|(id, _)| *id == u.id)).collect();
    for u in &reached {
        heights.push((u.id.clone(), u.p[2] - opt.outdoor.p[2]));
    }
    if eq_fn.is_some() {
        notes.push("equivalent-lengths");
    }
    let total_len = straight + if eq_fn.is_some() { extra } else { 0.0 };
    let longest_of = |v: &[(String, f64)]| -> f64 { v.iter().map(|(_, x)| *x).fold(f64::NEG_INFINITY, crate::js::max) };
    let longest = longest_of(if eq_fn.is_some() { &eq_per } else { &per });
    let lim = opt.limits.unwrap_or_default();
    let chk =
        |key: &'static str, value: f64, limit: Option<f64>, id: Option<String>, checks: &mut Vec<RefCheck>, failed: &mut Vec<RefFailed>| {
            if let Some(l) = limit.filter(|x| x.is_finite()) {
                let row = RefCheck { key, id: id.clone(), value, limit: l, ok: value <= l + 1e-9 };
                let ok = row.ok;
                checks.push(row);
                if !ok {
                    failed.push(RefFailed {
                        id: id.or_else(|| Some("limits".into())),
                        error: format!("limit-{key}"),
                        over: Some(((value - l) * 10.0).round() / 10.0),
                    });
                }
            }
        };
    chk("maxTotal", total_len, lim.max_total, None, &mut checks, &mut failed);
    chk("maxLongest", longest, lim.max_longest, None, &mut checks, &mut failed);
    for u in &reached {
        let h = heights.iter().find(|(id, _)| *id == u.id).map(|(_, h)| *h).unwrap_or(0.0);
        chk("maxOutdoorAbove", -h, lim.max_outdoor_above, Some(u.id.clone()), &mut checks, &mut failed);
        chk("maxOutdoorBelow", h, lim.max_outdoor_below, Some(u.id.clone()), &mut checks, &mut failed);
    }
    let hs: Vec<f64> = heights.iter().map(|(_, h)| *h).collect();
    let span = hs.iter().copied().fold(f64::NEG_INFINITY, crate::js::max) - hs.iter().copied().fold(f64::INFINITY, crate::js::min);
    chk("maxIndoorIndoor", span, lim.max_indoor_indoor, None, &mut checks, &mut failed);
    if checks.is_empty() {
        notes.push("limits-not-set");
    }
    let pairs: Vec<(Vec<[f64; 3]>, f64)> = runs.iter().map(|r| (r.points.clone(), r.od)).collect();
    if lines_touch(&pairs) {
        notes.push("pair-clash");
    }
    // a box one of a line's own ends sits in (the unit it starts or ends on) is not a clash
    let clear = opt.clearance.unwrap_or(25.0);
    let clash = runs.iter().any(|r| {
        let c = r.od / 2.0 + clear - 1.0;
        let ends = [r.points[0], r.points[r.points.len() - 1]];
        let obs: Vec<Box3> = opt
            .obstacles
            .iter()
            .copied()
            .filter(|o| !ends.iter().any(|q| (0..3).all(|k| q[k] >= o.min[k] - 2.0 * c && q[k] <= o.max[k] + 2.0 * c)))
            .collect();
        hits_obstacle(&r.points, &obs, c)
    });
    if clash {
        notes.push("clash");
    }
    RefPlan {
        ok: failed.is_empty(),
        runs,
        kits,
        checks,
        lengths: Some(RefLengths { total: straight, longest: longest_of(&per), per_unit: per }),
        equivalent: if eq_fn.is_some() { Some(RefLengths { total: total_len, longest, per_unit: eq_per }) } else { None },
        heights,
        failed,
        notes,
        clash,
        tees: net.tees.clone(),
        net_ok: true,
    }
}

fn runs_len_pts(pts: &[[f64; 3]]) -> usize {
    pts.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    fn pts_close(a: &[[f64; 3]], b: &[[f64; 3]]) {
        assert_eq!(a.len(), b.len(), "{a:?} vs {b:?}");
        for (p, q) in a.iter().zip(b) {
            for k in 0..3 {
                assert!((p[k] - q[k]).abs() < 1e-6, "{a:?} vs {b:?}");
            }
        }
    }

    fn vec3_close(a: [f64; 3], b: [f64; 3]) {
        for k in 0..3 {
            assert!((a[k] - b[k]).abs() < 1e-6, "{a:?} vs {b:?}");
        }
    }

    fn sz(key: &str, od: f64) -> Option<RefSize> {
        Some(RefSize { key: key.into(), od })
    }

    #[test]
    fn refrigerant_lines_as_the_js_oracle() {
        // lateral0 / stacked_lateral / offsetPath / lateralAt / portLateral
        assert_eq!(lateral0(&[[0.0, 0.0, 0.0], [0.0, 0.0, 1000.0]]), [1.0, 0.0, 0.0]);
        assert_eq!(lateral0(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]), [0.0, -1.0, 0.0]);
        assert_eq!(
            stacked_lateral(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]], Some(&RefPorts { gas: [0.0, 0.0, 0.0], liquid: [0.0, 0.0, 100.0] })),
            Some([0.0, 0.0, 1.0])
        );
        assert_eq!(
            stacked_lateral(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]], Some(&RefPorts { gas: [0.0, 0.0, 0.0], liquid: [0.0, 100.0, 0.0] })),
            None
        );
        assert_eq!(stacked_lateral(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]], None), None);
        let l_path = vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]];
        assert_eq!(offset_path(&l_path, [0.0, -1.0, 0.0], 50.0), vec![[0.0, -50.0, 0.0], [1050.0, -50.0, 0.0], [1050.0, 1000.0, 0.0]]);
        assert_eq!(lateral_at(&l_path, [0.0, -1.0, 0.0], 1500.0), [1.0, 0.0, 0.0]);
        assert_eq!(lateral_at(&l_path, [0.0, -1.0, 0.0], 500.0), [0.0, -1.0, 0.0]);
        assert_eq!(
            port_lateral(&[[0.0, 0.0, 0.0], [0.0, 0.0, 1000.0]], Some(&RefPorts { gas: [0.0, -50.0, 0.0], liquid: [0.0, 50.0, 0.0] })),
            Some([0.0, 1.0, 0.0])
        );

        // an outdoor unit and two indoor ones (the Node oracle's numbers: app/mep-route/refrigerant.js)
        let line_set = |cap: f64| -> Option<RefPair> {
            Some(if cap >= 5.0 {
                RefPair { liquid: RefSize { key: "1/4".into(), od: 6.35 }, gas: RefSize { key: "1/2".into(), od: 12.7 } }
            } else {
                RefPair { liquid: RefSize { key: "1/4".into(), od: 6.35 }, gas: RefSize { key: "3/8".into(), od: 9.52 } }
            })
        };
        let rules = RefRules {
            line_set: Some(&line_set),
            gap: Some(25.0),
            min_leg: Some(100.0),
            min_leg_of: None,
            kit_length: Some(200.0),
            kit_offset: Some(80.0),
            kit_lead: Some(150.0),
            equivalent: None,
        };
        let opt = RefOpt {
            outdoor: RefOutdoor {
                p: [0.0, 0.0, 0.0],
                out: [0.0, 0.0, 1.0],
                liquid: sz("1/4", 6.35),
                gas: sz("1/2", 12.7),
                ports: Some(RefPorts { liquid: [0.0, 50.0, 0.0], gas: [0.0, -50.0, 0.0] }),
            },
            indoors: vec![
                RefUnit {
                    id: "U1".into(),
                    p: [2000.0, 0.0, 2500.0],
                    out: [0.0, 0.0, -1.0],
                    capacity: Some(3.0),
                    liquid: None,
                    gas: None,
                    ports: Some(RefPorts { liquid: [2000.0, 50.0, 2500.0], gas: [2000.0, -50.0, 2500.0] }),
                },
                RefUnit {
                    id: "U2".into(),
                    p: [4000.0, 1000.0, 2500.0],
                    out: [0.0, 0.0, -1.0],
                    capacity: Some(5.0),
                    liquid: None,
                    gas: None,
                    ports: Some(RefPorts { liquid: [4000.0, 1050.0, 2500.0], gas: [4000.0, 950.0, 2500.0] }),
                },
            ],
            obstacles: Vec::new(),
            rules: &rules,
            limits: Some(RefLimits {
                max_total: Some(20000.0),
                max_longest: Some(15000.0),
                max_outdoor_above: Some(3000.0),
                max_outdoor_below: Some(3000.0),
                max_indoor_indoor: Some(2000.0),
            }),
            clearance: Some(25.0),
        };
        let r = plan_refrigerant(&opt);
        assert!(r.ok, "{:?}", r.failed);
        assert!(r.failed.is_empty());
        assert_eq!(r.notes, vec!["pair-clash"]);
        assert!(!r.clash);
        assert_eq!(r.runs.len(), 6);
        let kit_in = RefEnd::Kit { index: 0, port: "inlet" };
        let kit_a = RefEnd::Kit { index: 0, port: "branch-a" };
        let kit_b = RefEnd::Kit { index: 0, port: "branch-b" };
        // 0: trunk gas, outdoor → kit 0 inlet
        let r0 = &r.runs[0];
        assert_eq!(
            (r0.role, r0.line, r0.size.as_str(), r0.od, r0.capacity, r0.terminal.is_none()),
            ("trunk", "gas", "1/2", 12.7, 8.0, true)
        );
        assert_eq!((r0.from.clone(), r0.to.clone()), (Some(RefEnd::Outdoor), Some(kit_in.clone())));
        pts_close(&r0.points, &[[0.0, -50.0, 0.0], [0.0, -50.0, 2386.45875], [0.0, 950.0, 2386.45875], [1640.0, 950.0, 2386.45875]]);
        // 1: trunk liquid
        let r1 = &r.runs[1];
        assert_eq!((r1.role, r1.line, r1.size.as_str(), r1.od, r1.capacity), ("trunk", "liquid", "1/4", 6.35, 8.0));
        pts_close(&r1.points, &[[0.0, 50.0, 0.0], [0.0, 50.0, 2286.45875], [0.0, 1050.0, 2286.45875], [1640.0, 1050.0, 2286.45875]]);
        // 2/3: branch pair to U1 (3/8 gas, 1/4 liquid), from the kit's side outlet to U1's ports
        let r2 = &r.runs[2];
        assert_eq!(
            (r2.role, r2.line, r2.size.as_str(), r2.od, r2.capacity, r2.terminal.as_deref()),
            ("branch", "gas", "3/8", 9.52, 3.0, Some("U1"))
        );
        assert_eq!((r2.from.clone(), r2.to.clone()), (Some(kit_b.clone()), Some(RefEnd::Unit("U1".into()))));
        pts_close(
            &r2.points,
            &[[1840.0, 870.0, 2386.45875], [2000.0, 870.0, 2386.45875], [2000.0, -50.0, 2386.45875], [2000.0, -50.0, 2500.0]],
        );
        let r3 = &r.runs[3];
        assert_eq!(
            (r3.role, r3.line, r3.size.as_str(), r3.od, r3.capacity, r3.terminal.as_deref()),
            ("branch", "liquid", "1/4", 6.35, 3.0, Some("U1"))
        );
        pts_close(
            &r3.points,
            &[[1840.0, 970.0, 2286.45875], [2000.0, 970.0, 2286.45875], [2000.0, 50.0, 2286.45875], [2000.0, 50.0, 2500.0]],
        );
        // 4/5: trunk pieces from the kit's straight outlet to U2 (1/2 gas, 1/4 liquid)
        let r4 = &r.runs[4];
        assert_eq!(
            (r4.role, r4.line, r4.size.as_str(), r4.od, r4.capacity, r4.terminal.as_deref()),
            ("trunk", "gas", "1/2", 12.7, 5.0, Some("U2"))
        );
        assert_eq!((r4.from.clone(), r4.to.clone()), (Some(kit_a), Some(RefEnd::Unit("U2".into()))));
        pts_close(&r4.points, &[[1840.0, 950.0, 2386.45875], [4000.0, 950.0, 2386.45875], [4000.0, 950.0, 2500.0]]);
        let r5 = &r.runs[5];
        assert_eq!(
            (r5.role, r5.line, r5.size.as_str(), r5.od, r5.capacity, r5.terminal.as_deref()),
            ("trunk", "liquid", "1/4", 6.35, 5.0, Some("U2"))
        );
        pts_close(&r5.points, &[[1840.0, 1050.0, 2286.45875], [4000.0, 1050.0, 2286.45875], [4000.0, 1050.0, 2500.0]]);
        // the kit
        assert_eq!(r.kits.len(), 1);
        let k = &r.kits[0];
        assert_eq!((k.branch.as_str(), k.capacity, k.through, k.length, k.offset), ("U1", 3.0, 5.0, 200.0, 80.0));
        vec3_close(k.at, [1740.0, 1000.0, 2336.45875]);
        assert_eq!((k.f, k.o), ([1.0, 0.0, 0.0], [0.0, -1.0, 0.0]));
        assert_eq!(k.parts.len(), 2);
        let pg = &k.parts[0];
        assert_eq!(
            (pg.line, pg.input.key.as_str(), pg.input.od, pg.a.key.as_str(), pg.a.od, pg.b.key.as_str(), pg.b.od),
            ("gas", "1/2", 12.7, "1/2", 12.7, "3/8", 9.52)
        );
        vec3_close(pg.at, [1740.0, 950.0, 2386.45875]);
        let pl = &k.parts[1];
        assert_eq!(
            (pl.line, pl.input.key.as_str(), pl.input.od, pl.a.key.as_str(), pl.a.od, pl.b.key.as_str(), pl.b.od),
            ("liquid", "1/4", 6.35, "1/4", 6.35, "1/4", 6.35)
        );
        vec3_close(pl.at, [1740.0, 1050.0, 2286.45875]);
        // the checks
        assert_eq!(r.checks.len(), 7);
        let c0 = &r.checks[0];
        assert_eq!((c0.key, c0.id.is_none(), c0.ok, c0.limit), ("maxTotal", true, true, 20000.0));
        close(c0.value, 8693.54125);
        let c1 = &r.checks[1];
        assert_eq!((c1.key, c1.limit), ("maxLongest", 15000.0));
        close(c1.value, 7500.0);
        let c2 = &r.checks[2];
        assert_eq!((c2.key, c2.id.as_deref(), c2.limit), ("maxOutdoorAbove", Some("U1"), 3000.0));
        close(c2.value, -2500.0);
        let c3 = &r.checks[3];
        assert_eq!((c3.key, c3.id.as_deref()), ("maxOutdoorBelow", Some("U1")));
        close(c3.value, 2500.0);
        assert_eq!((r.checks[4].key, r.checks[4].id.as_deref()), ("maxOutdoorAbove", Some("U2")));
        assert_eq!((r.checks[5].key, r.checks[5].id.as_deref()), ("maxOutdoorBelow", Some("U2")));
        let c6 = &r.checks[6];
        assert_eq!((c6.key, c6.id.is_none(), c6.limit), ("maxIndoorIndoor", true, 2000.0));
        close(c6.value, 0.0);
        // lengths and heights
        let l = r.lengths.as_ref().unwrap();
        close(l.total, 8693.54125);
        close(l.longest, 7500.0);
        assert_eq!(l.per_unit.len(), 2);
        assert_eq!(l.per_unit[0].0, "U1");
        close(l.per_unit[0].1, 6420.0);
        assert_eq!(l.per_unit[1].0, "U2");
        close(l.per_unit[1].1, 7500.0);
        assert!(r.equivalent.is_none());
        assert_eq!(r.heights.len(), 2);
        assert_eq!((r.heights[0].0.as_str(), r.heights[1].0.as_str()), ("U1", "U2"));
        close(r.heights[0].1, 2500.0);
        close(r.heights[1].1, 2500.0);
    }
}
