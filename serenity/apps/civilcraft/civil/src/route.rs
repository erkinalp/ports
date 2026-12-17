//! route.js — the best route across the terrain (0.8 EG.71): A* over (cell, heading) states with a grade limit, a curve
//! radius limit, forbidden / avoided / preferred polygons, and the earthwork a roadway width needs across the slope.
//!
//! The ground is a closure `elevationAt(x, y) -> Option<f64>` (the project's graded surface or the callers' own); the
//! options are the JS object's keys (cell, maxGrade, minRadius, width, sideSlope, unitCost, earthCost, gradeWeight,
//! maxStates, bounds, forbid, avoid, prefer). The output fields are the JS names.

#![allow(
    clippy::too_many_arguments,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    clippy::similar_names,
    clippy::too_many_lines,
    clippy::needless_range_loop,
    clippy::manual_range_contains,
    clippy::map_unwrap_or
)]

use crate::gis_poly::{Multi, point_in};
use crate::js::arr;
use serde_json::{Value, json};
use std::cmp::Ordering;
use std::collections::BinaryHeap;

#[derive(Clone, Copy, Debug)]
pub struct Dir {
    pub dx: i32,
    pub dy: i32,
    pub a: f64,
    pub n: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

fn gcd(mut a: i32, mut b: i32) -> i32 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// `directions(K)`: the primitive directions within K, sorted by their angle.
pub fn directions(k: i32) -> Vec<Dir> {
    let mut out = Vec::new();
    for dy in -k..=k {
        for dx in -k..=k {
            if (dx != 0 || dy != 0) && gcd(dx, dy) == 1 {
                out.push(Dir { dx, dy, a: f64::from(dy).atan2(f64::from(dx)), n: f64::from(dx).hypot(f64::from(dy)) });
            }
        }
    }
    out.sort_by(|p, q| p.a.total_cmp(&q.a));
    out
}

fn fin(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite())
}
fn num(o: &Value, k: &str, d: f64) -> f64 {
    o.get(k).and_then(Value::as_f64).unwrap_or(d)
}

/// A polygon item `{poly, factor}` or a bare polygon; `factor` is optional.
fn poly_item(v: &Value, default_factor: f64) -> Option<(Multi, f64)> {
    let poly = v.get("poly").unwrap_or(v);
    let ring: Vec<Vec<f64>> = arr(Some(poly))
        .iter()
        .filter_map(|p| {
            if let Some(a) = p.as_array() {
                let xy: Vec<f64> = a.iter().filter_map(Value::as_f64).collect();
                return (xy.len() >= 2).then_some(xy);
            }
            let o = p.as_object()?;
            Some(vec![o.get("x")?.as_f64()?, o.get("y")?.as_f64()?])
        })
        .filter(|r| r.len() >= 2)
        .collect();
    if ring.len() < 3 {
        return None;
    }
    let mut ring = ring;
    if ring.first() != ring.last()
        && let (Some(a), Some(b)) = (ring.first().cloned(), ring.last().cloned())
    {
        let _ = (a, b);
        ring.push(ring[0].clone());
    }
    Some((vec![vec![ring]], v.get("factor").and_then(Value::as_f64).unwrap_or(default_factor)))
}

pub struct RouteOpts {
    pub cell: Option<f64>,
    pub max_grade: f64,
    pub min_radius: f64,
    pub width: f64,
    pub side_slope: f64,
    pub unit_cost: f64,
    pub earth_cost: f64,
    pub grade_weight: f64,
    pub max_states: f64,
    pub bounds: Option<[f64; 4]>,
    /// (polygon, factor), factor is `None` = ∞ for forbid.
    pub forbid: Vec<(Multi, Option<f64>)>,
    pub avoid: Vec<(Multi, f64)>,
    pub prefer: Vec<(Multi, f64)>,
}
impl Default for RouteOpts {
    fn default() -> Self {
        Self {
            cell: None,
            max_grade: 0.08,
            min_radius: 0.0,
            width: 0.0,
            side_slope: 3.0,
            unit_cost: 1.0,
            earth_cost: 0.0,
            grade_weight: 1.0,
            max_states: 8e6,
            bounds: None,
            forbid: Vec::new(),
            avoid: Vec::new(),
            prefer: Vec::new(),
        }
    }
}
impl RouteOpts {
    pub fn from_value(o: Option<&Value>) -> Self {
        let mut r = Self::default();
        let Some(o) = o else { return r };
        r.cell = o.get("cell").and_then(Value::as_f64).filter(|c| *c > 0.0);
        r.max_grade = num(o, "maxGrade", r.max_grade);
        r.min_radius = num(o, "minRadius", r.min_radius);
        r.width = num(o, "width", r.width);
        r.side_slope = num(o, "sideSlope", r.side_slope);
        r.unit_cost = num(o, "unitCost", r.unit_cost);
        r.earth_cost = num(o, "earthCost", r.earth_cost);
        r.grade_weight = num(o, "gradeWeight", r.grade_weight);
        r.max_states = num(o, "maxStates", r.max_states);
        if let Some(b) = o.get("bounds").and_then(Value::as_object) {
            let g = |k: &str| b.get(k).and_then(Value::as_f64);
            if let (Some(a), Some(b2), Some(c), Some(d)) = (g("minX"), g("minY"), g("maxX"), g("maxY")) {
                r.bounds = Some([a, b2, c, d]);
            }
        }
        if let Some(l) = o.get("forbid").and_then(Value::as_array) {
            r.forbid = l.iter().filter_map(|it| poly_item(it, f64::INFINITY).map(|(p, _)| (p, None))).collect();
        }
        if let Some(l) = o.get("avoid").and_then(Value::as_array) {
            r.avoid = l.iter().filter_map(|it| poly_item(it, 2.0)).collect();
        }
        if let Some(l) = o.get("prefer").and_then(Value::as_array) {
            r.prefer = l.iter().filter_map(|it| poly_item(it, 0.5)).collect();
        }
        r
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Node {
    f: u64,
    s: usize,
}
impl Ord for Node {
    fn cmp(&self, o: &Self) -> Ordering {
        o.f.cmp(&self.f).then(o.s.cmp(&self.s))
    }
}
impl PartialOrd for Node {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// A tiny f64-ordered heap (the JS one pops the smallest key; ties are not part of the contract).
struct Heap {
    h: BinaryHeap<Node>,
}
impl Heap {
    fn new() -> Self {
        Self { h: BinaryHeap::new() }
    }
    fn push(&mut self, key: f64, val: usize) {
        self.h.push(Node { f: key.to_bits(), s: val });
    }
    fn pop(&mut self) -> Option<usize> {
        self.h.pop().map(|n| n.s)
    }
}

/// `findRoute(ground, from, to, opts)`.
pub fn find_route(ground: &dyn Fn(f64, f64) -> Option<f64>, from: (f64, f64), to: (f64, f64), opts: &RouteOpts) -> Value {
    let dist = (to.0 - from.0).hypot(to.1 - from.1);
    if !(dist > 0.0) {
        return json!({ "found": false, "reason": "same" });
    }
    let mut c = opts.cell.filter(|c| *c > 0.0).unwrap_or(dist / 120.0);
    let k: i32 = if opts.min_radius > 0.0 { (((opts.min_radius / c).sqrt()).ceil() as i32).clamp(1, 6) } else { 2 };
    let dirs = directions(k);
    let h_n = dirs.len();
    let pad = (c * f64::from(k + 1)).max(dist * 0.5);
    let b = opts.bounds.unwrap_or([from.0.min(to.0) - pad, from.1.min(to.1) - pad, from.0.max(to.0) + pad, from.1.max(to.1) + pad]);
    let mut nx = ((b[2] - b[0]) / c).ceil() as usize;
    let mut ny = ((b[3] - b[1]) / c).ceil() as usize;
    while (nx * ny * h_n) as f64 > opts.max_states {
        c *= 1.25;
        nx = ((b[2] - b[0]) / c).ceil() as usize;
        ny = ((b[3] - b[1]) / c).ceil() as usize;
    }
    let n_cells = nx * ny;
    let mut z = vec![f64::NAN; n_cells];
    for j in 0..ny {
        for i in 0..nx {
            let x = b[0] + (i as f64 + 0.5) * c;
            let y = b[1] + (j as f64 + 0.5) * c;
            z[j * nx + i] = ground(x, y).filter(|v| v.is_finite()).unwrap_or(f64::NAN);
        }
    }
    let mut fac = vec![1.0; n_cells];
    let mark = |fac: &mut Vec<f64>, list: &[(Multi, f64)], forbid: bool| {
        for (poly, factor) in list {
            for j in 0..ny {
                for i in 0..nx {
                    let x = b[0] + (i as f64 + 0.5) * c;
                    let y = b[1] + (j as f64 + 0.5) * c;
                    if point_in(poly, x, y) {
                        let cell = j * nx + i;
                        if forbid {
                            fac[cell] = f64::INFINITY;
                        } else {
                            fac[cell] *= *factor;
                        }
                    }
                }
            }
        }
    };
    mark(&mut fac, &opts.avoid, false);
    mark(&mut fac, &opts.prefer, false);
    mark(&mut fac, &opts.forbid.iter().map(|(p, _)| (p.clone(), 0.0)).collect::<Vec<_>>(), true);
    let cell_of = |x: f64, y: f64| -> Option<usize> {
        let i = ((x - b[0]) / c).floor();
        let j = ((y - b[1]) / c).floor();
        if i >= 0.0 && j >= 0.0 && (i as usize) < nx && (j as usize) < ny { Some(j as usize * nx + i as usize) } else { None }
    };
    let (s0, t0) = (cell_of(from.0, from.1), cell_of(to.0, to.1));
    let (Some(s0), Some(t0)) = (s0, t0) else {
        return json!({ "found": false, "reason": "off-ground" });
    };
    if z[s0].is_nan() || z[t0].is_nan() {
        return json!({ "found": false, "reason": "off-ground" });
    }
    if !fac[s0].is_finite() || !fac[t0].is_finite() {
        return json!({ "found": false, "reason": "forbidden-end" });
    }
    let max_turn = |l1: f64, l2: f64| {
        if opts.min_radius > 0.0 { (l1 + l2) / (2.0 * opts.min_radius) + 1e-9 } else { std::f64::consts::FRAC_PI_2 + 1e-9 }
    };
    let mut turns: Vec<Vec<usize>> = Vec::with_capacity(h_n);
    for d1 in &dirs {
        let mut list = Vec::new();
        for (k2, d2) in dirs.iter().enumerate() {
            let mut da = (d2.a - d1.a).abs();
            if da > std::f64::consts::PI {
                da = 2.0 * std::f64::consts::PI - da;
            }
            if da <= max_turn(d1.n * c, d2.n * c) {
                list.push(k2);
            }
        }
        turns.push(list);
    }
    let min_fac = opts.prefer.iter().map(|(_, f)| *f).fold(1.0_f64, f64::min);
    let tx = b[0] + ((t0 % nx) as f64 + 0.5) * c;
    let ty = b[1] + ((t0 / nx) as f64 + 0.5) * c;
    let h_of = |cell: usize| -> f64 {
        let cx = b[0] + ((cell % nx) as f64 + 0.5) * c;
        let cy = b[1] + ((cell / nx) as f64 + 0.5) * c;
        opts.unit_cost * min_fac * (cx - tx).hypot(cy - ty)
    };
    let mut g = vec![f64::INFINITY; n_cells * h_n];
    let mut prev = vec![-1_i32; n_cells * h_n];
    let mut heap = Heap::new();
    for h in 0..h_n {
        g[s0 * h_n + h] = 0.0;
        heap.push(h_of(s0), s0 * h_n + h);
    }
    let z_at = |x: f64, y: f64| ground(x, y).unwrap_or(f64::NAN);
    let end_tol = f64::from(k) * c * 1.0001;
    let mut goal: Option<usize> = None;
    let mut expanded = 0usize;
    while let Some(s) = heap.pop() {
        let cell = s / h_n;
        let h = s - cell * h_n;
        let gs = g[s];
        let cx = b[0] + ((cell % nx) as f64 + 0.5) * c;
        let cy = b[1] + ((cell / nx) as f64 + 0.5) * c;
        if (cx - to.0).hypot(cy - to.1) <= (end_tol * 0.5).max(c * 0.75) && gs.is_finite() {
            goal = Some(s);
            break;
        }
        expanded += 1;
        let ci = cell % nx;
        let cj = (cell - ci) / nx;
        for &k2 in &turns[h] {
            let d = dirs[k2];
            let ni = i64::try_from(ci).unwrap_or(i64::MAX) + i64::from(d.dx);
            let nj = i64::try_from(cj).unwrap_or(i64::MAX) + i64::from(d.dy);
            if ni < 0 || nj < 0 || ni >= i64::try_from(nx).unwrap_or(i64::MAX) || nj >= i64::try_from(ny).unwrap_or(i64::MAX) {
                continue;
            }
            let nc = usize::try_from(nj).unwrap_or(0) * nx + usize::try_from(ni).unwrap_or(0);
            if z[nc].is_nan() || !fac[nc].is_finite() {
                continue;
            }
            let len = d.n * c;
            let grade = (z[nc] - z[cell]).abs() / len;
            if grade > opts.max_grade {
                continue;
            }
            let f = (fac[cell] + fac[nc]) / 2.0;
            let mut cost = len * opts.unit_cost * f * (1.0 + opts.grade_weight * (grade / opts.max_grade).powi(2));
            if opts.width > 0.0 && opts.earth_cost > 0.0 {
                let mx = (cx + b[0] + (ni as f64 + 0.5) * c) / 2.0;
                let my = (cy + b[1] + (nj as f64 + 0.5) * c) / 2.0;
                let ux = -f64::from(d.dy) / d.n;
                let uy = f64::from(d.dx) / d.n;
                let w = opts.width / 2.0;
                let zl = z_at(mx + ux * w, my + uy * w);
                let zr = z_at(mx - ux * w, my - uy * w);
                if zl.is_finite() && zr.is_finite() {
                    let s2 = (zl - zr).abs() / opts.width;
                    let den = 1.0 - opts.side_slope * s2;
                    let area =
                        if den > 0.05 { (opts.width * opts.width * s2) / 4.0 / den } else { (opts.width * opts.width * 0.05) / 4.0 / 0.05 };
                    cost += area * len * opts.earth_cost;
                }
            }
            let ns = nc * h_n + k2;
            let ng = gs + cost;
            if ng < g[ns] {
                g[ns] = ng;
                prev[ns] = i32::try_from(s).unwrap_or(i32::MAX);
                heap.push(ng + h_of(nc), ns);
            }
        }
    }
    let Some(goal) = goal else {
        let reason = if expanded as f64 >= (n_cells * h_n) as f64 * 0.98 {
            "unreachable"
        } else if opts.min_radius > 0.0 {
            "unreachable-curve"
        } else {
            "unreachable"
        };
        return json!({ "found": false, "reason": reason, "expanded": expanded, "cell": c, "K": k });
    };
    let mut cells = Vec::new();
    let mut s = i32::try_from(goal).unwrap_or(i32::MAX);
    while s >= 0 {
        let su = s as usize;
        cells.push(su / h_n);
        s = prev[su];
    }
    cells.reverse();
    let mut pts: Vec<(f64, f64)> = vec![from];
    for &cell in cells.iter().skip(1).take(cells.len().saturating_sub(2)) {
        pts.push((b[0] + ((cell % nx) as f64 + 0.5) * c, b[1] + ((cell / nx) as f64 + 0.5) * c));
    }
    let last = *pts.last().unwrap_or(&from);
    let snapped = (to.0 - last.0).hypot(to.1 - last.1);
    pts.push(to);
    let mut path: Vec<Pt3> = Vec::new();
    for p in pts {
        let zz = z_at(p.0, p.1);
        let q = Pt3 { x: p.0, y: p.1, z: if zz.is_finite() { zz } else { z[cell_of(p.0, p.1).unwrap_or(s0)] } };
        if path.len() >= 2 {
            let a = path[path.len() - 2];
            let m = path[path.len() - 1];
            if ((m.x - a.x) * (q.y - a.y) - (m.y - a.y) * (q.x - a.x)).abs() < 1e-9 * c * c {
                if let Some(last) = path.last_mut() {
                    *last = q;
                }
                continue;
            }
        }
        path.push(q);
    }
    let st = route_stats(&path, ground, opts);
    let mut out = json!({
        "found": true, "path": path.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>(),
        "cost": g[goal], "snapped": snapped, "cell": c, "K": k, "expanded": expanded,
        "length": st.length, "maxGrade": st.max_grade, "cut": st.cut, "fill": st.fill, "earthwork": st.cut + st.fill,
        "minRadius": if st.min_radius.is_finite() { json!(st.min_radius) } else { Value::Null },
    });
    if let Some(o) = out.as_object_mut() {
        o.insert("steps".into(), json!(path.len()));
    }
    out
}

#[derive(Clone, Copy, Debug)]
pub struct Curve {
    pub at: f64,
    pub x: f64,
    pub y: f64,
    pub turn: f64,
    pub radius: f64,
}
pub struct Stats {
    pub length: f64,
    pub max_grade: f64,
    pub cut: f64,
    pub fill: f64,
    pub min_radius: f64,
}

/// `routeStats(path, ground, o)`.
pub fn route_stats(path: &[Pt3], ground: &dyn Fn(f64, f64) -> Option<f64>, opts: &RouteOpts) -> Stats {
    let (mut length, mut max_grade, mut cut, mut fill): (f64, f64, f64, f64) = (0.0, 0.0, 0.0, 0.0);
    for i in 1..path.len() {
        let a = path[i - 1];
        let b = path[i];
        let l = (b.x - a.x).hypot(b.y - a.y);
        length += l;
        if l > 0.0 {
            max_grade = max_grade.max((b.z - a.z).abs() / l);
        }
        if opts.width > 0.0 && l > 0.0 {
            let n = (l / opts.width.max(l / 50.0)).ceil().max(1.0);
            let ux = -(b.y - a.y) / l;
            let uy = (b.x - a.x) / l;
            let w = opts.width / 2.0;
            let mut s = 0;
            while (s as f64) < n {
                let t = (s as f64 + 0.5) / n;
                let x = a.x + (b.x - a.x) * t;
                let y = a.y + (b.y - a.y) * t;
                let zl = ground(x + ux * w, y + uy * w);
                let zr = ground(x - ux * w, y - uy * w);
                let zc = ground(x, y);
                if let (Some(zl), Some(zr), Some(zc)) = (fin(zl), fin(zr), fin(zc)) {
                    let s2 = (zl - zr).abs() / opts.width;
                    let den = (1.0 - opts.side_slope * s2).max(0.05);
                    let area = (opts.width * opts.width * s2) / 4.0 / den;
                    if zc >= a.z + (b.z - a.z) * t {
                        cut += (area * l) / n;
                    } else {
                        fill += (area * l) / n;
                    }
                }
                s += 1;
            }
        }
    }
    Stats { length, max_grade, cut, fill, min_radius: min_radius_of(path) }
}

/// `routeCurves(path)`.
pub fn route_curves(path: &[Pt3]) -> Vec<Curve> {
    let mut out = Vec::new();
    let mut d = 0.0;
    for i in 1..path.len().saturating_sub(1) {
        let a = path[i - 1];
        let b = path[i];
        let c = path[i + 1];
        let l1 = (b.x - a.x).hypot(b.y - a.y);
        let l2 = (c.x - b.x).hypot(c.y - b.y);
        d += l1;
        let t1 = (b.y - a.y).atan2(b.x - a.x);
        let t2 = (c.y - b.y).atan2(c.x - b.x);
        let mut turn = t2 - t1;
        while turn > std::f64::consts::PI {
            turn -= 2.0 * std::f64::consts::PI;
        }
        while turn < -std::f64::consts::PI {
            turn += 2.0 * std::f64::consts::PI;
        }
        if turn.abs() < 1e-9 {
            continue;
        }
        out.push(Curve { at: d, x: b.x, y: b.y, turn, radius: (l1 + l2) / (2.0 * turn.abs()) });
    }
    out
}

/// `minRadiusOf(path)`.
pub fn min_radius_of(path: &[Pt3]) -> f64 {
    let cs = route_curves(path);
    cs.iter().map(|c| c.radius).fold(f64::INFINITY, f64::min)
}

/// `routeProfile(path)`: [{d, z}].
pub fn route_profile(path: &[Pt3]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut d = 0.0;
    for (i, p) in path.iter().enumerate() {
        if i > 0 {
            d += (p.x - path[i - 1].x).hypot(p.y - path[i - 1].y);
        }
        out.push((d, p.z));
    }
    out
}

/// A path from JSON `[{x,y,z}]`.
pub fn read_path(v: Option<&Value>) -> Vec<Pt3> {
    arr(v)
        .iter()
        .filter_map(|p| {
            Some(Pt3 { x: p.get("x")?.as_f64()?, y: p.get("y")?.as_f64()?, z: p.get("z").and_then(Value::as_f64).unwrap_or(0.0) })
        })
        .collect()
}

/// The Route dialog's remembered state (`eg-ui.js`: `saved('eg71', {fx:'', fy:'', tx:'', ty:'', grade:8, radius:0,
/// width:0, side:3, earth:0, cell:0})`): the defaults overlaid with a saved object (any saved key wins).
pub fn ui_state(saved: Option<&Value>) -> Value {
    let mut s = json!({ "fx": "", "fy": "", "tx": "", "ty": "", "grade": 8.0, "radius": 0.0, "width": 0.0, "side": 3.0, "earth": 0.0, "cell": 0.0 });
    if let (Some(o), Some(m)) = (saved.and_then(Value::as_object), s.as_object_mut()) {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    s
}

/// `Number(v)` over a state field: a number, a numeric string (empty = 0), a bool (1 / 0) or null (0); else NaN.
fn ui_number(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(n)) => n.as_f64().filter(|x| x.is_finite()),
        Some(Value::String(s)) => {
            let t = crate::js::trim(s);
            if t.is_empty() {
                Some(0.0)
            } else {
                crate::units::is_num_str(t).then(|| crate::js::str_to_number(t)).filter(|x| x.is_finite())
            }
        }
        Some(Value::Bool(b)) => Some(if *b { 1.0 } else { 0.0 }),
        Some(Value::Null) => Some(0.0),
        _ => None,
    }
}

/// The route dialog's start and end as the `go` handler reads them: all four numbers finite and the start x / end x
/// not the empty string the default state starts with (`eg-ui.js`).
pub fn ui_points(ui: &Value) -> Option<((f64, f64), (f64, f64))> {
    let s = ui_state(Some(ui));
    if s.get("fx").and_then(Value::as_str) == Some("") || s.get("tx").and_then(Value::as_str) == Some("") {
        return None;
    }
    let fx = ui_number(s.get("fx"))?;
    let fy = ui_number(s.get("fy"))?;
    let tx = ui_number(s.get("tx"))?;
    let ty = ui_number(s.get("ty"))?;
    Some(((fx, fy), (tx, ty)))
}

/// The route dialog's settings turned into the engine options (`eg-ui.js` `go`): the remembered state's `grade` in
/// percent is the `maxGrade` rise / run, `radius` the `minRadius`, `width` the roadway width, `side` the `sideSlope`,
/// `earth` the cost of one cubic project unit (divided by the unit's cubic-per-volume factor: 27 for feet, 1 for
/// metres) and a positive `cell` the search grid (else the engine's distance rule). The engine's other options keep
/// their defaults; the dialog passes the settings through as typed (no clamp), as the JS does.
pub fn ui_options(ui: &Value, vol_per: f64) -> RouteOpts {
    let s = ui_state(Some(ui));
    let n = |k: &str| ui_number(s.get(k));
    let vp = if vol_per > 0.0 { vol_per } else { 1.0 };
    RouteOpts {
        cell: n("cell").filter(|c| *c > 0.0),
        max_grade: n("grade").unwrap_or(8.0) / 100.0,
        min_radius: n("radius").unwrap_or(0.0),
        width: n("width").unwrap_or(0.0),
        side_slope: n("side").unwrap_or(3.0),
        earth_cost: n("earth").filter(|e| *e > 0.0).map_or(0.0, |e| e / vp),
        ..RouteOpts::default()
    }
}

/// The failure word suffix of the dialog's `eg.rt.fail.<reason>` status: the four reasons it names itself, else
/// `unreachable`.
pub fn ui_failure_key(reason: &str) -> &'static str {
    match reason {
        "off-ground" => "off-ground",
        "forbidden-end" => "forbidden-end",
        "unreachable-curve" => "unreachable-curve",
        "same" => "same",
        _ => "unreachable",
    }
}

/// `routeProfile` as the dialog's profile canvas and point table read it: `[d, z]` per point.
pub fn ui_profile(path: &[Pt3]) -> Vec<[f64; 2]> {
    route_profile(path).into_iter().map(|(d, z)| [d, z]).collect()
}

/// The route CSV the dialog downloads (`point,x,y,z,station`, three decimals, CRLF lines).
pub fn ui_csv(path: &[Pt3]) -> String {
    let prof = route_profile(path);
    let mut lines = vec!["point,x,y,z,station".to_string()];
    for (i, p) in path.iter().enumerate() {
        let d = prof.get(i).map_or(f64::NAN, |x| x.0);
        lines.push(format!(
            "{},{},{},{},{}",
            i.saturating_add(1),
            crate::units::fixed(p.x, 3),
            crate::units::fixed(p.y, 3),
            crate::units::fixed(p.z, 3),
            crate::units::fixed(d, 3)
        ));
    }
    lines.join("\r\n")
}

/// The route dialog's result (`eg-ui.js` `go`): the status word, the summary rows, the point table rows, the profile
/// and the CSV; a missing / non-numeric end is `needpts`, a failed search the `eg.rt.fail.<reason>` word. The ground is
/// the caller's closure (the graded surface or the existing one), `unit` is "m" or "ft".
pub fn ui_run(ground: &dyn Fn(f64, f64) -> Option<f64>, ui: &Value, unit: &str) -> Value {
    let s = ui_state(Some(ui));
    let Some((from, to)) = ui_points(ui) else {
        return json!({ "ok": false, "statusKey": "eg.rt.needpts", "status": crate::i18n::t0("eg.rt.needpts") });
    };
    let u = crate::units::unit_of(unit);
    let opts = ui_options(ui, u.vol_per);
    let r = find_route(ground, from, to, &opts);
    if r.get("found") != Some(&Value::Bool(true)) {
        let reason = r.get("reason").and_then(Value::as_str).unwrap_or("unreachable");
        let key = format!("eg.rt.fail.{}", ui_failure_key(reason));
        return json!({ "ok": false, "reason": reason, "statusKey": key, "status": crate::i18n::t(&key, &[]) });
    }
    let path = read_path(r.get("path"));
    let prof = route_profile(&path);
    let expanded = r.get("expanded").and_then(Value::as_f64).unwrap_or(0.0);
    let cell = r.get("cell").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let status = crate::i18n::t(
        "eg.rt.done",
        &[
            ("n", crate::i18n::F::N(expanded)),
            ("cell", crate::i18n::F::S(crate::units::fixed(cell, 1))),
            ("u", crate::i18n::F::from(u.short)),
        ],
    );
    // kv([...]): Length, steepest grade, tightest curve, then cut / fill only when the dialog's width is positive
    let length = r.get("length").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let snapped = r.get("snapped").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let max_grade = r.get("maxGrade").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let min_radius = r.get("minRadius").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let width = ui_number(s.get("width")).unwrap_or(0.0);
    let mut length_txt = format!("{} {}", crate::units::fixed(length, 0), u.short);
    if snapped > cell * 0.5 {
        let snap = crate::i18n::t(
            "eg.rt.snap",
            &[("d", crate::i18n::F::S(crate::units::fixed(snapped, 1))), ("u", crate::i18n::F::from(u.short))],
        );
        length_txt.push_str(&format!(" ({snap})"));
    }
    let min_radius_txt = if min_radius.is_finite() {
        format!("{} {}", crate::units::fixed(min_radius, 0), u.short)
    } else {
        crate::i18n::t0("eg.rt.straight")
    };
    let mut summary = vec![
        json!({ "key": "eg.rt.len", "label": crate::i18n::t0("eg.rt.len"), "value": length_txt }),
        json!({ "key": "eg.rt.maxg", "label": crate::i18n::t0("eg.rt.maxg"), "value": format!("{} %", crate::units::fixed(max_grade * 100.0, 1)) }),
        json!({ "key": "eg.rt.minr", "label": crate::i18n::t0("eg.rt.minr"), "value": min_radius_txt }),
    ];
    if width > 0.0 {
        let cut = r.get("cut").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let fill = r.get("fill").and_then(Value::as_f64).unwrap_or(f64::NAN);
        summary
            .push(json!({ "key": "eg.rt.cut", "label": crate::i18n::t0("eg.rt.cut"), "value": crate::units::volume_text(cut, unit, 0) }));
        summary.push(
            json!({ "key": "eg.rt.fill", "label": crate::i18n::t0("eg.rt.fill"), "value": crate::units::volume_text(fill, unit, 0) }),
        );
    }
    let rows: Vec<Value> = path
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let d = prof.get(i).map_or(f64::NAN, |x| x.0);
            json!([
                (i.saturating_add(1)).to_string(),
                crate::units::fixed(p.x, 1),
                crate::units::fixed(p.y, 1),
                crate::units::fixed(p.z, 2),
                crate::units::fixed(d, 0)
            ])
        })
        .collect();
    json!({
        "ok": true,
        "statusKey": "eg.rt.done",
        "status": status,
        "result": r,
        "profile": ui_profile(&path),
        "summary": summary,
        "points": rows,
        "csv": ui_csv(&path),
    })
}

/// The PIs of an alignment made from a route (`eg-ui.js` `makeAlignment`): every route point, with the radius at an
/// interior bend when `radius > 0` clamped to what the two legs allow (`min(R, min(l1, l2) / (2 tan(d / 2)))`, d the
/// deflection), rounded to two decimals as `Number(fixed(r, 2))`; the ends and a straight bend carry 0.
pub fn ui_alignment_pis(path: &[Pt3], radius: f64) -> Vec<Value> {
    path.iter()
        .enumerate()
        .map(|(i, q)| {
            let mut rad = 0.0;
            if i > 0 && i + 1 < path.len() && radius > 0.0 {
                let a = path[i - 1];
                let b = path[i + 1];
                let l1 = (q.x - a.x).hypot(q.y - a.y);
                let l2 = (b.x - q.x).hypot(b.y - q.y);
                let t1 = (q.y - a.y).atan2(q.x - a.x);
                let t2 = (b.y - q.y).atan2(b.x - q.x);
                let mut d = (t2 - t1).abs();
                if d > std::f64::consts::PI {
                    d = 2.0 * std::f64::consts::PI - d;
                }
                rad = if d > 1e-6 { radius.min(l1.min(l2) / (2.0 * (d / 2.0).tan())) } else { 0.0 };
            }
            json!({ "x": q.x, "y": q.y, "r": crate::js::str_to_number(&crate::units::fixed(rad, 2)) })
        })
        .collect()
}

/// The route tool's finish (`eg-ui.js` `finish` on `eg-route`): the first and last clicked points become the dialog's
/// start / end, each rounded to three decimals (`Number(fixed(v, 3))`); fewer than two points give `None`.
pub fn ui_ends_from_tool(pts: &[(f64, f64)]) -> Option<[f64; 4]> {
    let _ = pts.get(1)?;
    let first = pts.first()?;
    let last = pts.last()?;
    let f = |v: f64| crate::js::str_to_number(&crate::units::fixed(v, 3));
    Some([f(first.0), f(first.1), f(last.0), f(last.1)])
}
