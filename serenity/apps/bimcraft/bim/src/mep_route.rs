//! mep-route/route.js — the orthogonal pipe and duct router (0.7 LC.5 step 2, moved to lib/mep-route for 0.10 MEP.1): a grid
//! A* between two nozzles (nozzle lines, inflated obstacle faces, preferred levels, midpoints) over (node, direction, run),
//! with minimum legs, few bends and climbs, rectangular clearance and lead lengths. Same input → same route.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments,
    clippy::type_complexity
)]

use std::collections::HashMap;

const EPS: f64 = 1e-6;
const DIRS: [[f64; 3]; 6] = [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Box3 {
    pub min: [f64; 3],
    pub max: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Clearance {
    Scalar(f64),
    Xyz([f64; 3]),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lead {
    Scalar(f64),
    Range(f64, f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteOpts {
    pub from_p: [f64; 3],
    pub from_out: [f64; 3],
    pub to_p: [f64; 3],
    pub to_out: [f64; 3],
    pub obstacles: Vec<Box3>,
    pub od: f64,
    pub clearance: Option<Clearance>,
    pub min_leg: Option<f64>,
    pub levels: Vec<f64>,
    pub bend_cost: Option<f64>,
    pub climb_cost: Option<f64>,
    pub max_nodes: Option<usize>,
    pub flat: bool,
    pub lead: Option<Lead>,
}

impl RouteOpts {
    pub fn new(from_p: [f64; 3], from_out: [f64; 3], to_p: [f64; 3], to_out: [f64; 3], od: f64) -> RouteOpts {
        RouteOpts {
            from_p,
            from_out,
            to_p,
            to_out,
            obstacles: Vec::new(),
            od,
            clearance: None,
            min_leg: None,
            levels: Vec::new(),
            bend_cost: None,
            climb_cost: None,
            max_nodes: None,
            flat: false,
            lead: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Leg3 {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub axis: &'static str,
    pub len: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteResult {
    pub ok: bool,
    pub error: Option<&'static str>,
    pub points: Vec<[f64; 3]>,
    pub length: f64,
    pub bends: usize,
    pub climbs: usize,
}

impl RouteResult {
    fn err(e: &'static str) -> RouteResult {
        RouteResult { ok: false, error: Some(e), points: Vec::new(), length: 0.0, bends: 0, climbs: 0 }
    }
}

fn inside(p: [f64; 3], b: Box3) -> bool {
    p[0] > b.min[0] + EPS
        && p[0] < b.max[0] - EPS
        && p[1] > b.min[1] + EPS
        && p[1] < b.max[1] - EPS
        && p[2] > b.min[2] + EPS
        && p[2] < b.max[2] - EPS
}

fn grow(b: Box3, c: Clearance) -> Box3 {
    let g = match c {
        Clearance::Scalar(c) => [c, c, c],
        Clearance::Xyz(c) => c,
    };
    Box3 { min: [b.min[0] - g[0], b.min[1] - g[1], b.min[2] - g[2]], max: [b.max[0] + g[0], b.max[1] + g[1], b.max[2] + g[2]] }
}

fn axis_of(d: [f64; 3]) -> usize {
    if d[0] != 0.0 {
        0
    } else if d[1] != 0.0 {
        1
    } else {
        2
    }
}

fn dir_index(v: [f64; 3]) -> Option<usize> {
    DIRS.iter().position(|d| (d[0] - v[0]).abs() < 1e-6 && (d[1] - v[1]).abs() < 1e-6 && (d[2] - v[2]).abs() < 1e-6)
}

/// `legsOf(points)`: each consecutive pair with its axis letter and length.
pub fn legs_of(points: &[[f64; 3]]) -> Vec<Leg3> {
    let mut out = Vec::new();
    for i in 1..points.len() {
        let a = points[i - 1];
        let b = points[i];
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let ax = if d[0].abs() > EPS {
            0
        } else if d[1].abs() > EPS {
            1
        } else {
            2
        };
        out.push(Leg3 { a, b, axis: ["x", "y", "z"][ax], len: d[ax].abs() });
    }
    out
}

/// `lengthOf(points)`.
pub fn length_of(points: &[[f64; 3]]) -> f64 {
    legs_of(points).iter().map(|l| l.len).sum()
}

/// `hitsObstacle(points, obstacles, clear)`: does the centre line come within `clear` of (inside the grown) obstacles?
pub fn hits_obstacle(points: &[[f64; 3]], obstacles: &[Box3], clear: f64) -> bool {
    let grown: Vec<Box3> = obstacles.iter().map(|o| grow(*o, Clearance::Scalar(clear))).collect();
    for l in legs_of(points) {
        for o in &grown {
            for k in 0..=20 {
                let t = k as f64 / 20.0;
                let p = [l.a[0] + (l.b[0] - l.a[0]) * t, l.a[1] + (l.b[1] - l.a[1]) * t, l.a[2] + (l.b[2] - l.a[2]) * t];
                if inside(p, *o) {
                    return true;
                }
            }
        }
    }
    false
}

#[derive(Clone, Debug)]
struct Node {
    i: usize,
    j: usize,
    k: usize,
    d: usize,
    run: f64,
    g: f64,
    key: usize,
}

fn heap_push(h: &mut Vec<(f64, Node)>, f: f64, v: Node) {
    h.push((f, v));
    let mut i = h.len() - 1;
    while i > 0 {
        let p = (i - 1) >> 1;
        if h[p].0 <= h[i].0 {
            break;
        }
        h.swap(p, i);
        i = p;
    }
}
fn heap_pop(h: &mut Vec<(f64, Node)>) -> Option<(f64, Node)> {
    if h.is_empty() {
        return None;
    }
    let last = h.pop()?;
    let top = if h.is_empty() {
        last
    } else {
        let top = std::mem::replace(&mut h[0], last);
        let mut i = 0usize;
        loop {
            let l = 2 * i + 1;
            let r = l + 1;
            let mut m = i;
            if l < h.len() && h[l].0 < h[m].0 {
                m = l;
            }
            if r < h.len() && h[r].0 < h[m].0 {
                m = r;
            }
            if m == i {
                break;
            }
            h.swap(m, i);
            i = m;
        }
        top
    };
    Some(top)
}

fn uniq_sorted(v: &mut Vec<f64>) {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v.dedup_by(|a, b| (*a - *b).abs() < 1e-12);
}

/// `route(opt)`: the orthogonal route between two nozzles (Points mm, outputs mm), clearing obstacles, keeping minimum legs.
pub fn route(opt: &RouteOpts) -> RouteResult {
    let od = if opt.od > 0.0 { opt.od } else { 60.0 };
    let clr = match opt.clearance {
        Some(Clearance::Xyz(c)) if c.iter().all(|v| v.is_finite()) => Clearance::Xyz(c),
        Some(Clearance::Scalar(c)) if c.is_finite() => Clearance::Scalar(c),
        _ => Clearance::Scalar(od / 2.0 + 25.0),
    };
    let min_leg = opt.min_leg.filter(|v| v.is_finite()).unwrap_or((2.0 * od).max(150.0));
    let bend_cost = opt.bend_cost.filter(|v| v.is_finite()).unwrap_or(4.0 * od + 200.0);
    let climb_cost = opt.climb_cost.filter(|v| v.is_finite()).unwrap_or(0.3);
    let max_nodes = opt.max_nodes.filter(|v| *v > 0).unwrap_or(400000);
    let obst: Vec<Box3> = opt.obstacles.iter().map(|o| grow(*o, clr)).collect();
    let (Some(d0), Some(d1)) = (dir_index(opt.from_out), dir_index(opt.to_out)) else { return RouteResult::err("axis") };
    if opt.flat && (d0 > 3 || d1 > 3 || (opt.from_p[2] - opt.to_p[2]).abs() > 1e-6) {
        return RouteResult::err("axis");
    }
    let (la, lb) = match opt.lead {
        Some(Lead::Scalar(v)) => (v, v),
        Some(Lead::Range(a, b)) => (a, b),
        None => (f64::NAN, f64::NAN),
    };
    let lv = |v: f64| if v.is_finite() && v > 0.0 { v } else { min_leg };
    let lead = |n: [f64; 3], out: [f64; 3], l: f64| [n[0] + out[0] * l, n[1] + out[1] * l, n[2] + out[2] * l];
    let s = lead(opt.from_p, opt.from_out, lv(la));
    let g = lead(opt.to_p, opt.to_out, lv(lb));
    if obst.iter().any(|b| inside(s, *b)) {
        return RouteResult::err("blocked-start");
    }
    if obst.iter().any(|b| inside(g, *b)) {
        return RouteResult::err("blocked-end");
    }
    // grid lines
    let mut lines: Vec<Vec<f64>> = Vec::new();
    for k in 0..3 {
        let mut set: Vec<f64> = vec![s[k], g[k], opt.from_p[k], opt.to_p[k]];
        for b in &obst {
            set.push(b.min[k]);
            set.push(b.max[k]);
        }
        if k == 2 {
            set.extend(opt.levels.iter().copied());
        }
        uniq_sorted(&mut set);
        let lo = set[0] - min_leg * 2.0;
        let hi = set[set.len() - 1] + min_leg * 2.0;
        let mut all = set.clone();
        all.push(lo);
        all.push(hi);
        uniq_sorted(&mut all);
        let s2 = all.clone();
        for i in 1..s2.len() {
            all.push((s2[i - 1] + s2[i]) / 2.0);
        }
        uniq_sorted(&mut all);
        lines.push(all);
    }
    let dims = [lines[0].len(), lines[1].len(), lines[2].len()];
    if (dims[0] as u128) * (dims[1] as u128) * (dims[2] as u128) > max_nodes as u128 {
        return RouteResult::err("too-big");
    }
    let idx = |i: usize, j: usize, k: usize| (i * dims[1] + j) * dims[2] + k;
    let at = |i: usize, j: usize, k: usize| [lines[0][i], lines[1][j], lines[2][k]];
    let find = |arr: &[f64], v: f64| -> usize {
        let mut lo = 0usize;
        let mut hi = arr.len().saturating_sub(1);
        while lo < hi {
            let m = (lo + hi) >> 1;
            if arr[m] < v - 1e-9 {
                lo = m + 1;
            } else {
                hi = m;
            }
        }
        lo
    };
    let si = [find(&lines[0], s[0]), find(&lines[1], s[1]), find(&lines[2], s[2])];
    let gi = [find(&lines[0], g[0]), find(&lines[1], g[1]), find(&lines[2], g[2])];
    let mut blocked: HashMap<usize, bool> = HashMap::new();
    let node_blocked = |i: usize, j: usize, k: usize, blocked: &mut HashMap<usize, bool>| -> bool {
        let key = idx(i, j, k);
        if let Some(v) = blocked.get(&key) {
            return *v;
        }
        let p = at(i, j, k);
        let v = obst.iter().any(|b| inside(p, *b));
        blocked.insert(key, v);
        v
    };
    let edge_blocked = |a: [f64; 3], b: [f64; 3]| -> bool {
        let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
        obst.iter().any(|o| inside(m, *o))
    };
    let cap = (min_leg - 1e-9).ceil() as usize;
    let key = |i: usize, j: usize, k: usize, d: usize, run: f64| -> usize {
        let rr = (run.round().max(0.0) as usize).min(cap);
        ((idx(i, j, k) * 6 + d) * (cap + 1)) + rr
    };
    let mut best: HashMap<usize, f64> = HashMap::new();
    let mut parent: HashMap<usize, usize> = HashMap::new();
    let mut heap: Vec<(f64, Node)> = Vec::new();
    let goal_dir = DIRS
        .iter()
        .position(|d| (d[0] + opt.to_out[0]).abs() < 1e-6 && (d[1] + opt.to_out[1]).abs() < 1e-6 && (d[2] + opt.to_out[2]).abs() < 1e-6)
        .unwrap_or(0);
    let h = |i: usize, j: usize, k: usize| -> f64 {
        let p = at(i, j, k);
        (p[0] - g[0]).abs() + (p[1] - g[1]).abs() + (p[2] - g[2]).abs()
    };
    let k0 = key(si[0], si[1], si[2], d0, min_leg);
    best.insert(k0, 0.0);
    heap_push(&mut heap, h(si[0], si[1], si[2]), Node { i: si[0], j: si[1], k: si[2], d: d0, run: min_leg, g: 0.0, key: k0 });
    let mut found: Option<Node> = None;
    let ndir = if opt.flat { 4 } else { 6 };
    while let Some((_, n)) = heap_pop(&mut heap) {
        if n.g > best.get(&n.key).copied().unwrap_or(f64::INFINITY) + 1e-9 {
            continue;
        }
        if n.i == gi[0] && n.j == gi[1] && n.k == gi[2] && n.d == goal_dir {
            found = Some(n);
            break;
        }
        for (d, dd) in DIRS.iter().enumerate().take(ndir) {
            let dd = *dd;
            let back = DIRS[n.d];
            if (dd[0] + back[0]).abs() < 1e-12 && (dd[1] + back[1]).abs() < 1e-12 && (dd[2] + back[2]).abs() < 1e-12 {
                continue;
            }
            let turn = d != n.d;
            if turn && n.run < min_leg - 1e-9 {
                continue;
            }
            let step_ix = |v: usize, dd: f64, dim: usize| -> Option<usize> {
                if dd < 0.0 {
                    v.checked_sub(1)
                } else if dd > 0.0 {
                    v.checked_add(1).filter(|w| *w < dim)
                } else {
                    Some(v)
                }
            };
            let (Some(ni), Some(nj), Some(nk)) = (step_ix(n.i, dd[0], dims[0]), step_ix(n.j, dd[1], dims[1]), step_ix(n.k, dd[2], dims[2]))
            else {
                continue;
            };
            if node_blocked(ni, nj, nk, &mut blocked) {
                continue;
            }
            let a = at(n.i, n.j, n.k);
            let b = at(ni, nj, nk);
            if edge_blocked(a, b) {
                continue;
            }
            let step = (b[0] - a[0]).abs() + (b[1] - a[1]).abs() + (b[2] - a[2]).abs();
            let cost = n.g + step * if axis_of(dd) == 2 { 1.0 + climb_cost } else { 1.0 } + if turn { bend_cost } else { 0.0 };
            let run = if turn { step } else { n.run + step };
            let kk = key(ni, nj, nk, d, run);
            if cost < best.get(&kk).copied().unwrap_or(f64::INFINITY) - 1e-9 {
                best.insert(kk, cost);
                parent.insert(kk, n.key);
                let run_c = if run > cap as f64 { cap as f64 } else { run };
                heap_push(&mut heap, cost + h(ni, nj, nk), Node { i: ni, j: nj, k: nk, d, run: run_c, g: cost, key: kk });
            }
        }
    }
    let Some(found) = found else { return RouteResult::err("no-route") };
    // walk back through the parents
    let decode = |kk: usize| -> (usize, usize, usize, usize) {
        let run = kk % (cap + 1);
        let mut r = (kk - run) / (cap + 1);
        let d = r % 6;
        r = (r - d) / 6;
        let k = r % dims[2];
        r = (r - k) / dims[2];
        let j = r % dims[1];
        let i = (r - j) / dims[1];
        (i, j, k, d)
    };
    let mut chain: Vec<[f64; 3]> = Vec::new();
    let mut kcur = Some(found.key);
    while let Some(kk) = kcur {
        let (i, j, k, _d) = decode(kk);
        chain.push(at(i, j, k));
        kcur = parent.get(&kk).copied();
    }
    chain.reverse();
    let mut raw: Vec<[f64; 3]> = vec![opt.from_p];
    raw.extend(chain);
    raw.push(opt.to_p);
    let mut pts: Vec<[f64; 3]> = Vec::new();
    for p in raw {
        if let Some(q) = pts.last().copied()
            && (p[0] - q[0]).hypot(p[1] - q[1]).hypot(p[2] - q[2]) < EPS
        {
            continue;
        }
        pts.push(p);
        while pts.len() >= 3 {
            let a = pts[pts.len() - 3];
            let b = pts[pts.len() - 2];
            let c = pts[pts.len() - 1];
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - b[0], c[1] - b[1], c[2] - b[2]];
            let cr = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            if cr[0].hypot(cr[1]).hypot(cr[2]) < 1e-6 && u[0] * v[0] + u[1] * v[1] + u[2] * v[2] > 0.0 {
                pts.remove(pts.len() - 2);
            } else {
                break;
            }
        }
    }
    let legs = legs_of(&pts);
    RouteResult {
        ok: true,
        error: None,
        length: legs.iter().map(|l| l.len).sum(),
        bends: legs.len().saturating_sub(1),
        climbs: legs.iter().filter(|l| l.axis == "z").count(),
        points: pts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_straight_obstacle_and_refusals() {
        let mut o = RouteOpts::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 60.0);
        let r = route(&o);
        assert!(r.ok);
        assert_eq!(r.points, vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);
        assert_eq!((r.length, r.bends, r.climbs), (1000.0, 0, 0));

        o.obstacles.push(Box3 { min: [400.0, -200.0, -200.0], max: [600.0, 200.0, 200.0] });
        let r = route(&o);
        assert!(r.ok);
        let expected =
            [[0.0, 0.0, 0.0], [345.0, 0.0, 0.0], [345.0, 255.0, 0.0], [752.5, 255.0, 0.0], [752.5, 0.0, 0.0], [1000.0, 0.0, 0.0]];
        assert_eq!(r.points.len(), expected.len());
        for (a, b) in r.points.iter().zip(expected.iter()) {
            assert!((a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6 && (a[2] - b[2]).abs() < 1e-6, "{a:?} vs {b:?}");
        }
        assert!((r.length - 1510.0).abs() < 1e-6);
        assert_eq!((r.bends, r.climbs), (4, 0));

        let mut b = RouteOpts::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 60.0);
        b.obstacles.push(Box3 { min: [-10.0, -100.0, -100.0], max: [300.0, 100.0, 100.0] });
        b.clearance = Some(Clearance::Scalar(0.0));
        b.min_leg = Some(100.0);
        assert_eq!(route(&b).error, Some("blocked-start"));
        let mut a = RouteOpts::new([0.0, 0.0, 0.0], [1.0, 1.0, 0.0], [1000.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 60.0);
        assert_eq!(route(&a).error, Some("axis"));
        a.from_out = [1.0, 0.0, 0.0];
        assert!(route(&a).ok);
        let mut t = RouteOpts::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [-1.0, 0.0, 0.0], 60.0);
        t.max_nodes = Some(1);
        assert_eq!(route(&t).error, Some("too-big"));
        let mut f = RouteOpts::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1000.0, 0.0, 200.0], [-1.0, 0.0, 0.0], 60.0);
        f.flat = true;
        assert_eq!(route(&f).error, Some("axis"));

        assert_eq!(legs_of(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0]]).len(), 3);
        assert_eq!(length_of(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 500.0, 0.0]]), 1500.0);
        let ob = Box3 { min: [400.0, -100.0, -100.0], max: [600.0, 100.0, 100.0] };
        assert!(hits_obstacle(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]], &[ob], 0.0));
        assert!(hits_obstacle(&[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]], &[ob], 200.0));
        assert!(!hits_obstacle(&[[0.0, 500.0, 0.0], [1000.0, 500.0, 0.0]], &[ob], 50.0));
    }
}
