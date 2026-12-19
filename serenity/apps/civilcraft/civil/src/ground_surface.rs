//! ground-surface.js — one ground-surface builder for CivilCraft (0.8 SU.911 terrain from contour lines; shared with
//! SU.935 ground from a point cloud): levels from contour lines, the contour checks, Douglas–Peucker simplification,
//! two-point placement, flat-triangle fixing, the builder (with thinning) and `groundFromContours`.

use crate::geo::{P2, P3};
use crate::js::{J, JsMath, arr, fin, hypot, numf, round, string_of};
use crate::tin::{Breakline, Built, Surface, ZPt, build_surface};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

const EPS: f64 = 1e-9;
fn finite(v: Option<&Value>) -> Option<f64> {
    fin(v)
}

fn read_pts(line: &Value) -> Vec<P3> {
    arr(line.get("pts")).iter().map(crate::geo::read_p3).collect()
}

/// `levelOf(line)` → z | null: line.z, else the one elevation every vertex shares (0 everywhere = plan linework: none).
pub fn level_of(line: &Value) -> Option<f64> {
    if let Some(z) = finite(line.get("z")) {
        return Some(z);
    }
    let pts = arr(line.get("pts"));
    if pts.is_empty() {
        return None;
    }
    let mut zs: Vec<f64> = Vec::with_capacity(pts.len());
    for p in pts {
        zs.push(finite(p.get("z"))?);
    }
    let z = *zs.first()?;
    if !zs.iter().all(|q| (q - z).abs() < 1e-9) {
        return None;
    }
    if z == 0.0 { None } else { Some(z) }
}

/// `assignPick(lines, picks, start, interval)`: the k-th pick gets start + k·interval (a repeated index keeps its first level).
pub fn assign_pick(lines: &[Value], picks: &[Value], start: f64, interval: f64) -> Vec<Value> {
    let mut lv: HashMap<u64, f64> = HashMap::new();
    for p in picks {
        let Some(x) = p.as_f64() else { continue };
        if !x.is_finite() || x < 0.0 || x >= lines.len() as f64 {
            continue;
        }
        let key = x.to_bits();
        if !lv.contains_key(&key) {
            let k = lv.len() as f64;
            lv.insert(key, start + k * interval);
        }
    }
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let key = (i as f64).to_bits();
            match lv.get(&key) {
                Some(z) => {
                    let mut m = l.as_object().cloned().unwrap_or_default();
                    m.insert("z".into(), json!(z));
                    Value::Object(m)
                }
                None => l.clone(),
            }
        })
        .collect()
}

fn indexed(v: Option<&Value>, i: usize) -> Option<&Value> {
    let v = v?;
    if let Some(a) = v.as_array() {
        return a.get(i);
    }
    v.get(i.to_string())
}

/// `assignTyped(lines, { [index]: z })`.
pub fn assign_typed(lines: &[Value], by_index: Option<&Value>) -> Vec<Value> {
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| match indexed(by_index, i).and_then(Value::as_f64).filter(|z| z.is_finite()) {
            Some(z) => {
                let mut m = l.as_object().cloned().unwrap_or_default();
                m.insert("z".into(), json!(z));
                Value::Object(m)
            }
            None => l.clone(),
        })
        .collect()
}

fn seg_cross(p: P2, q: P2, r: P2, s: P2) -> Option<(f64, f64)> {
    let d = (q.x - p.x) * (s.y - r.y) - (q.y - p.y) * (s.x - r.x);
    if d.abs() < 1e-14 {
        return None;
    }
    let t = ((r.x - p.x) * (s.y - r.y) - (r.y - p.y) * (s.x - r.x)) / d;
    let u = ((r.x - p.x) * (q.y - p.y) - (r.y - p.y) * (q.x - p.x)) / d;
    if t <= 1e-9 || t >= 1.0 - 1e-9 || u <= 1e-9 || u >= 1.0 - 1e-9 {
        return None;
    }
    Some((p.x + t * (q.x - p.x), p.y + t * (q.y - p.y)))
}

fn closed_pts(line: &Value) -> Vec<P2> {
    let pts: Vec<P2> = read_pts(line).into_iter().map(|p| P2 { x: p.x, y: p.y }).collect();
    let closed = line.get("closed") == Some(&Value::Bool(true));
    if closed
        && pts.len() > 2
        && let (Some(a), Some(b)) = (pts.first(), pts.last())
        && (a.x != b.x || a.y != b.y)
    {
        let mut out = pts;
        out.push(*out.first().unwrap_or(&P2 { x: 0.0, y: 0.0 }));
        return out;
    }
    pts
}

/// `checkContours(lines, { interval, base, tol, maxIssues })` → the issues.
pub fn check_contours(lines: &[Value], interval: f64, base: f64, tol: f64, max_issues: usize) -> Vec<Value> {
    let mut issues: Vec<Value> = Vec::new();
    let push = |issues: &mut Vec<Value>, v: Value| {
        if issues.len() < max_issues {
            issues.push(v);
        }
    };
    let levels: Vec<Option<f64>> = lines.iter().map(level_of).collect();
    for (i, l) in lines.iter().enumerate() {
        if read_pts(l).len() < 2 {
            push(&mut issues, json!({ "code": "short", "a": i }));
        } else if let Some(z) = levels.get(i).copied().flatten() {
            if interval > 0.0 {
                let k = (z - base) / interval;
                if (k - round(k)).abs() > 1e-6 {
                    push(&mut issues, json!({ "code": "offgrid", "a": i, "z": z }));
                }
            }
        } else {
            push(&mut issues, json!({ "code": "noz", "a": i }));
        }
    }
    // duplicates: same vertex set (either direction)
    let mut sig: HashMap<String, usize> = HashMap::new();
    let scale = tol.max(1e-9);
    for (i, l) in lines.iter().enumerate() {
        let pts = read_pts(l);
        if pts.len() < 2 {
            continue;
        }
        let f: Vec<String> = pts.iter().map(|p| format!("{},{}", round(p.x / scale), round(p.y / scale))).collect();
        let mut b = f.clone();
        b.reverse();
        let fs = f.join(";");
        let bs = b.join(";");
        let key = if fs < bs { fs } else { bs };
        match sig.get(&key) {
            Some(first) => push(&mut issues, json!({ "code": "duplicate", "a": i, "b": first })),
            None => {
                sig.insert(key, i);
            }
        }
    }
    // crossings: segments hashed on a grid
    struct Seg {
        i: usize,
        k: usize,
        p: P2,
        q: P2,
    }
    let mut segs: Vec<Seg> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let pts = closed_pts(l);
        if pts.len() < 2 {
            continue;
        }
        for k in 0..(pts.len() - 1) {
            if let (Some(p), Some(q)) = (pts.get(k), pts.get(k + 1)) {
                segs.push(Seg { i, k, p: *p, q: *q });
            }
        }
    }
    if !segs.is_empty() {
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut len = 0.0;
        for s in &segs {
            min_x = min_x.min(s.p.x).min(s.q.x);
            min_y = min_y.min(s.p.y).min(s.q.y);
            max_x = max_x.max(s.p.x).max(s.q.x);
            max_y = max_y.max(s.p.y).max(s.q.y);
            len += hypot(s.q.x - s.p.x, s.q.y - s.p.y);
        }
        let span = (max_x - min_x).max(max_y - min_y);
        let span = if span == 0.0 { 1.0 } else { span };
        let cell = (len / segs.len() as f64 * 2.0).max(span / 2000.0).max(1e-9);
        let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (n, s) in segs.iter().enumerate() {
            let x0 = ((s.p.x.min(s.q.x) - min_x) / cell).floor();
            let x1 = ((s.p.x.max(s.q.x) - min_x) / cell).floor();
            let y0 = ((s.p.y.min(s.q.y) - min_y) / cell).floor();
            let y1 = ((s.p.y.max(s.q.y) - min_y) / cell).floor();
            let nx = x1 - x0 + 1.0;
            let ny = y1 - y0 + 1.0;
            if nx * ny > 4096.0 {
                continue; // 'big': the segment is left out of the grid, as JS
            }
            let (Some(ix0), Some(ix1), Some(iy0), Some(iy1)) = (to_i64(x0), to_i64(x1), to_i64(y0), to_i64(y1)) else {
                continue;
            };
            for x in ix0..=ix1 {
                for y in iy0..=iy1 {
                    grid.entry((x, y)).or_default().push(n);
                }
            }
        }
        let lists: Vec<Vec<usize>> = grid.into_values().collect();
        let mut seen: HashSet<(usize, usize)> = HashSet::new();
        let mut pair_seen: HashSet<(usize, usize)> = HashSet::new();
        for list in lists {
            for a in 0..list.len() {
                for b in (a + 1)..list.len() {
                    let (Some(&na), Some(&nb)) = (list.get(a), list.get(b)) else { continue };
                    let (Some(seg_a), Some(seg_b)) = (segs.get(na), segs.get(nb)) else { continue };
                    if seg_a.i == seg_b.i && seg_a.k.abs_diff(seg_b.k) < 2 {
                        continue;
                    }
                    let pk = (na, nb);
                    if seen.contains(&pk) {
                        continue;
                    }
                    seen.insert(pk);
                    let Some((x, y)) = seg_cross(seg_a.p, seg_a.q, seg_b.p, seg_b.q) else { continue };
                    let lo = seg_a.i.min(seg_b.i);
                    let hi = seg_a.i.max(seg_b.i);
                    let key = (lo, hi);
                    if pair_seen.contains(&key) {
                        continue;
                    }
                    pair_seen.insert(key);
                    let za = levels.get(seg_a.i).copied().flatten();
                    let zb = levels.get(seg_b.i).copied().flatten();
                    let same = za.is_some() && za == zb;
                    let code = if same && seg_a.i != seg_b.i { "samelevel" } else { "crossing" };
                    let zl = levels.get(lo).copied().flatten();
                    let zh = levels.get(hi).copied().flatten();
                    push(
                        &mut issues,
                        json!({ "code": code, "a": lo, "b": hi, "x": x, "y": y,
                        "z": zl.map_or(Value::Null, crate::js::jnum), "zb": zh.map_or(Value::Null, crate::js::jnum) }),
                    );
                }
            }
        }
    }
    issues
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn to_i64(x: f64) -> Option<i64> {
    if !x.is_finite() {
        return None;
    }
    // grid cells are bounded by the input extent; a value outside i64 is not a cell either
    if x < -9e15 || x > 9e15 {
        return None;
    }
    Some(x as i64)
}

/// `simplifyLine(pts, tol)`: Douglas–Peucker on x, y; the kept vertices keep their z.
pub fn simplify_line(pts: &[P3], tol: f64) -> Vec<P3> {
    if !(tol > 0.0) || pts.len() < 3 {
        return pts.to_vec();
    }
    let n = pts.len();
    let mut keep = vec![false; n];
    if let Some(k) = keep.first_mut() {
        *k = true;
    }
    if let Some(k) = keep.last_mut() {
        *k = true;
    }
    let mut stack: Vec<(usize, usize)> = vec![(0, n - 1)];
    while let Some((i, j)) = stack.pop() {
        let (Some(a), Some(b)) = (pts.get(i).copied(), pts.get(j).copied()) else { continue };
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let l = hypot(dx, dy);
        let mut best: Option<usize> = None;
        let mut bd = tol;
        for k in (i + 1)..j {
            let Some(p) = pts.get(k) else { continue };
            let d = if l > 0.0 { ((p.x - a.x) * dy - (p.y - a.y) * dx).abs() / l } else { hypot(p.x - a.x, p.y - a.y) };
            if d > bd {
                bd = d;
                best = Some(k);
            }
        }
        if let Some(k) = best {
            if let Some(slot) = keep.get_mut(k) {
                *slot = true;
            }
            stack.push((i, k));
            stack.push((k, j));
        }
    }
    pts.iter().enumerate().filter(|(k, _)| keep.get(*k).copied().unwrap_or(false)).map(|(_, p)| *p).collect()
}

/// A similarity transform from two picked points to their targets.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub k: f64,
    pub rot: f64,
    pub tx: f64,
    pub ty: f64,
    c: f64,
    s: f64,
}
impl Placement {
    /// `apply(p)`: x, y transformed; z kept.
    pub fn apply(&self, p: P3) -> P3 {
        P3 { x: self.c * p.x - self.s * p.y + self.tx, y: self.s * p.x + self.c * p.y + self.ty, z: p.z }
    }
}

/// `placeByTwoPoints(a, b, a2, b2)`.
pub fn place_by_two_points(a: P2, b: P2, a2: P2, b2: P2) -> Option<Placement> {
    let d1x = b.x - a.x;
    let d1y = b.y - a.y;
    let d2x = b2.x - a2.x;
    let d2y = b2.y - a2.y;
    let l1 = hypot(d1x, d1y);
    let l2 = hypot(d2x, d2y);
    if !(l1 > 0.0) || !(l2 > 0.0) {
        return None;
    }
    let k = l2 / l1;
    let rot = d2y.jatan2(d2x) - d1y.jatan2(d1x);
    let c = rot.jcos() * k;
    let s = rot.jsin() * k;
    Some(Placement { k, rot, tx: a2.x - (c * a.x - s * a.y), ty: a2.y - (s * a.x + c * a.y), c, s })
}

fn z_at(s: &Surface, i: u32) -> f64 {
    crate::js::at(s.z.as_vec(), usize::try_from(i).unwrap_or(usize::MAX), f64::NAN)
}
fn xy_at(s: &Surface, i: u32) -> (f64, f64) {
    (
        crate::js::at(s.x.as_vec(), usize::try_from(i).unwrap_or(usize::MAX), f64::NAN),
        crate::js::at(s.y.as_vec(), usize::try_from(i).unwrap_or(usize::MAX), f64::NAN),
    )
}

/// `fixFlatTriangles(surface, { interval, constrained })`: points to add at flat triangles' centroids.
pub fn fix_flat_triangles(surface: &Surface, interval: f64, constrained: Option<&[[u32; 2]]>) -> Vec<P3> {
    let n_t = surface.n_t;
    let key = |a: u32, b: u32| if a < b { (a, b) } else { (b, a) };
    let mut edge_tris: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    let tris = surface.tris.as_vec();
    for t in 0..n_t {
        for e in 0..3 {
            let Some(&a) = tris.get(3 * t + e) else { continue };
            let Some(&b) = tris.get(3 * t + (e + 1) % 3) else { continue };
            edge_tris.entry(key(a, b)).or_default().push(t);
        }
    }
    let con_list: Vec<[u32; 2]> = match constrained {
        Some(c) => c.to_vec(),
        None => surface.constrained_edges.clone(),
    };
    let con: HashSet<(u32, u32)> = con_list.iter().map(|e| key(e[0], e[1])).collect();
    let zt = |t: usize, k: usize| -> f64 { tris.get(3 * t + k).copied().map_or(f64::NAN, |i| z_at(surface, i)) };
    let flat = |t: usize| -> bool { (zt(t, 0) - zt(t, 1)).abs() < EPS && (zt(t, 1) - zt(t, 2)).abs() < EPS };
    let dist = |p: u32, a: u32, b: u32| -> f64 {
        let (px, py) = xy_at(surface, p);
        let (ax, ay) = xy_at(surface, a);
        let (bx, by) = xy_at(surface, b);
        let dx = bx - ax;
        let dy = by - ay;
        let l = hypot(dx, dy);
        ((px - ax) * dy - (py - ay) * dx).abs() / if l == 0.0 { 1.0 } else { l }
    };
    let mut out: Vec<P3> = Vec::new();
    for t in 0..n_t {
        if !flat(t) {
            continue;
        }
        let Some(v0) = tris.get(3 * t).copied() else { continue };
        let Some(v1) = tris.get(3 * t + 1).copied() else { continue };
        let Some(v2) = tris.get(3 * t + 2).copied() else { continue };
        let v = [v0, v1, v2];
        let z0 = z_at(surface, v0);
        let (x0, y0) = xy_at(surface, v0);
        let (x1, y1) = xy_at(surface, v1);
        let (x2, y2) = xy_at(surface, v2);
        let area2 = ((x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0)).abs();
        if area2 < 1e-12 {
            continue;
        }
        let mut ests: Vec<f64> = Vec::new();
        for e in 0..3 {
            let Some(&a) = v.get(e) else { continue };
            let Some(&b) = v.get((e + 1) % 3) else { continue };
            let Some(&c) = v.get((e + 2) % 3) else { continue };
            let k = key(a, b);
            if !con.contains(&k) {
                continue;
            }
            let Some(other) = edge_tris.get(&k).and_then(|l| l.iter().find(|u| **u != t)).copied() else { continue };
            if flat(other) {
                continue;
            }
            let mut apex: Option<u32> = None;
            for q in 0..3 {
                if let Some(&w) = tris.get(3 * other + q)
                    && w != a
                    && w != b
                {
                    apex = Some(w);
                    break;
                }
            }
            let Some(apex) = apex else { continue };
            let hn = dist(apex, a, b);
            if !(hn > 0.0) {
                continue;
            }
            ests.push(z0 - ((z_at(surface, apex) - z0) / hn) * (dist(c, a, b) / 3.0));
        }
        if ests.is_empty() {
            continue;
        }
        let mut z = ests.iter().sum::<f64>() / ests.len() as f64;
        if interval > 0.0 {
            z = z.min(z0 + interval / 2.0).max(z0 - interval / 2.0);
        }
        let ox = surface.ox;
        let oy = surface.oy;
        out.push(P3 { x: (x0 + x1 + x2) / 3.0 + ox, y: (y0 + y1 + y2) / 3.0 + oy, z });
    }
    out
}

pub fn read_zpt(v: &Value) -> Option<ZPt> {
    let x = fin(v.get("x"))?;
    let y = fin(v.get("y"))?;
    let z = match v.get("z") {
        None | Some(Value::Null) => None,
        w => Some(numf(w)),
    };
    Some(ZPt { x, y, z })
}

pub fn read_breakline(v: &Value) -> Breakline {
    Breakline {
        name: crate::js::string_or_empty(v.get("name")),
        pts: arr(v.get("pts")).iter().map(crate::geo::read_p3).collect(),
        from_group: v.get("fromGroup").and_then(Value::as_bool).unwrap_or(false),
    }
}

/// Thinning summary of `buildGround` (`thinned`).
#[derive(Clone, Debug)]
pub struct Thinned {
    pub seen: f64,
    pub kept: usize,
    pub capped: bool,
    pub points: Vec<ZPt>,
}
impl J for Thinned {
    fn j(&self) -> Value {
        json!({ "seen": self.seen, "kept": self.kept, "capped": self.capped })
    }
}

/// A minimal `Thinner` (thin.js) as `buildGround` uses it: origin [0, 0], no class or region filter.
struct Thin {
    cell: f64,
    mode: u8,
    max: f64,
    map: HashMap<(i64, i64), usize>,
    cells: Vec<(f64, f64, f64, f64)>,
    seen: f64,
    capped: bool,
}

impl Thin {
    fn new(cell: f64, mode: &str, max: f64) -> Result<Thin, String> {
        let m = match mode {
            "lowest" => 0,
            "nearest" => 1,
            "average" => 2,
            other => return Err(format!("Unknown thinning: {other}")),
        };
        if !(cell > 0.0) || !cell.is_finite() {
            return Err(crate::i18n::t("thin.spacing", &[]));
        }
        Ok(Thin { cell, mode: m, max, map: HashMap::new(), cells: Vec::new(), seen: 0.0, capped: false })
    }
    fn add(&mut self, x: f64, y: f64, z: f64) {
        self.seen += 1.0;
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return;
        }
        let fx = x / self.cell;
        let fy = y / self.cell;
        let ix = fx.floor();
        let iy = fy.floor();
        if ix.abs() >= 2097152.0 || iy.abs() >= 2147483647.0 {
            return;
        }
        let (Some(ix6), Some(iy6)) = (to_i64(ix), to_i64(iy)) else { return };
        let key = (ix6, iy6);
        if let Some(&k) = self.map.get(&key) {
            if let Some(c) = self.cells.get_mut(k) {
                match self.mode {
                    0 => {
                        if z < c.2 {
                            c.0 = x;
                            c.1 = y;
                            c.2 = z;
                        }
                    }
                    1 => {
                        let d = (fx - ix - 0.5) * (fx - ix - 0.5) + (fy - iy - 0.5) * (fy - iy - 0.5);
                        if d < c.3 {
                            c.0 = x;
                            c.1 = y;
                            c.2 = z;
                            c.3 = d;
                        }
                    }
                    _ => {
                        c.0 += x;
                        c.1 += y;
                        c.2 += z;
                        c.3 += 1.0;
                    }
                }
            }
            return;
        }
        if self.cells.len() as f64 >= self.max {
            self.capped = true;
            return;
        }
        let w = match self.mode {
            2 => 1.0,
            1 => (fx - ix - 0.5) * (fx - ix - 0.5) + (fy - iy - 0.5) * (fy - iy - 0.5),
            _ => 0.0,
        };
        let idx = self.cells.len();
        self.cells.push((x, y, z, w));
        self.map.insert(key, idx);
    }
    fn points(&self) -> Vec<ZPt> {
        self.cells
            .iter()
            .map(
                |c| {
                    if self.mode == 2 {
                        ZPt { x: c.0 / c.3, y: c.1 / c.3, z: Some(c.2 / c.3) }
                    } else {
                        ZPt { x: c.0, y: c.1, z: Some(c.2) }
                    }
                },
            )
            .collect()
    }
}

/// The result of `buildGround`.
pub struct GroundBuilt {
    pub built: Built,
    pub extra: Vec<P3>,
    pub thinned: Option<Thinned>,
    pub flat_points: usize,
}
impl GroundBuilt {
    /// `{surface, report, extra, thinned}` with `report.flatPoints`.
    pub fn j(&self) -> Value {
        let mut report = match self.built.report.j() {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        report.insert("flatPoints".into(), json!(self.flat_points));
        json!({
            "surface": self.built.surface.as_ref().map(crate::script_ops::surface_view),
            "report": Value::Object(report),
            "extra": self.extra.iter().map(|p| json!({ "x": p.x, "y": p.y, "z": p.z })).collect::<Vec<_>>(),
            "thinned": self.thinned.as_ref().map(J::j),
        })
    }
}

/// `buildGround({ points, breaklines, boundary, maxEdge, spacing, mode, fixFlat, interval, passes, maxPoints })`.
#[allow(clippy::too_many_arguments)]
pub fn build_ground(
    points: &[ZPt],
    breaklines: &[Breakline],
    boundary: Option<&[P2]>,
    max_edge: f64,
    spacing: f64,
    mode: &str,
    fix_flat: bool,
    interval: f64,
    passes: usize,
    max_points: f64,
) -> Result<GroundBuilt, String> {
    let mut pts: Vec<ZPt> = points.to_vec();
    let mut thinned: Option<Thinned> = None;
    if spacing > 0.0 && !points.is_empty() {
        let mut th = Thin::new(spacing, mode, max_points)?;
        for p in points {
            th.add(p.x, p.y, p.z.unwrap_or(f64::NAN));
        }
        let ps = th.points();
        thinned = Some(Thinned { seen: th.seen, kept: th.cells.len(), capped: th.capped, points: ps.clone() });
        pts = ps;
    }
    let mut r = build_surface(&pts, breaklines, boundary, max_edge);
    let mut extra: Vec<P3> = Vec::new();
    if fix_flat && r.surface.is_some() {
        for _ in 0..passes {
            let add = match r.surface.as_ref() {
                Some(s) => fix_flat_triangles(s, interval, None),
                None => Vec::new(),
            };
            if add.is_empty() {
                break;
            }
            extra.extend(add);
            let mut all: Vec<ZPt> = pts.clone();
            all.extend(extra.iter().map(|p| ZPt { x: p.x, y: p.y, z: Some(p.z) }));
            r = build_surface(&all, breaklines, boundary, max_edge);
            if r.surface.is_none() {
                break;
            }
        }
    }
    let flat_points = extra.len();
    Ok(GroundBuilt { built: r, extra, thinned, flat_points })
}

/// The result of `groundFromContours`.
pub struct ContourGround {
    pub ground: GroundBuilt,
    pub issues: Vec<Value>,
    pub breaklines: Vec<Value>,
    pub used: Vec<usize>,
    pub dropped: Vec<usize>,
}
impl ContourGround {
    pub fn j(&self) -> Value {
        let mut out = match self.ground.j() {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        out.insert("issues".into(), Value::Array(self.issues.clone()));
        out.insert("breaklines".into(), Value::Array(self.breaklines.clone()));
        out.insert("used".into(), json!(self.used));
        out.insert("dropped".into(), json!(self.dropped));
        out.shift_remove("thinned");
        Value::Object(out)
    }
}

/// Options of `groundFromContours`.
pub struct ContourOpts {
    pub interval: f64,
    pub base: f64,
    pub simplify: f64,
    pub drop_crossing: bool,
    pub fix_flat: bool,
    pub boundary: Option<Vec<P2>>,
    pub max_edge: f64,
    pub extra_points: Vec<ZPt>,
}

/// `groundFromContours(lines, opts)`.
pub fn ground_from_contours(lines: &[Value], o: &ContourOpts) -> Result<ContourGround, String> {
    let issues = check_contours(lines, o.interval, o.base, 1e-6, 500);
    let mut bad: HashSet<usize> = HashSet::new();
    for i in &issues {
        let code = i.get("code").and_then(Value::as_str).unwrap_or("");
        let a = i.get("a").and_then(Value::as_u64).and_then(|v| usize::try_from(v).ok());
        if (code == "short" || code == "noz")
            && let Some(a) = a
        {
            bad.insert(a);
        }
        if code == "duplicate"
            && let Some(a) = a
        {
            bad.insert(a);
        }
    }
    if o.drop_crossing {
        let pairs: Vec<(usize, usize)> = issues
            .iter()
            .filter_map(|i| {
                let code = i.get("code").and_then(Value::as_str).unwrap_or("");
                if code != "crossing" && code != "samelevel" {
                    return None;
                }
                let a = usize::try_from(i.get("a")?.as_u64()?).ok()?;
                let b = usize::try_from(i.get("b")?.as_u64()?).ok()?;
                if bad.contains(&a) || bad.contains(&b) { None } else { Some((a, b)) }
            })
            .collect();
        loop {
            let mut deg: HashMap<usize, usize> = HashMap::new();
            for &(a, b) in &pairs {
                if !bad.contains(&a) && !bad.contains(&b) {
                    *deg.entry(a).or_insert(0) += 1;
                    *deg.entry(b).or_insert(0) += 1;
                }
            }
            let mut worst: Option<usize> = None;
            let mut wd = 0usize;
            for (&k, &d) in &deg {
                if d > wd || (d == wd && worst.is_none_or(|w| k > w)) {
                    worst = Some(k);
                    wd = d;
                }
            }
            match worst {
                Some(k) if wd > 0 => {
                    bad.insert(k);
                }
                _ => break,
            }
        }
    }
    let mut breaklines: Vec<Breakline> = Vec::new();
    let mut break_json: Vec<Value> = Vec::new();
    let mut used: Vec<usize> = Vec::new();
    let mut dropped: Vec<usize> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if bad.contains(&i) {
            dropped.push(i);
            continue;
        }
        let z = level_of(l).unwrap_or(0.0);
        let pts: Vec<P3> = simplify_line(&closed_pts(l).into_iter().map(|p| P3 { x: p.x, y: p.y, z }).collect::<Vec<_>>(), o.simplify);
        let name = l
            .get("name")
            .filter(|v| crate::js::truthy(Some(v)))
            .map(|v| string_of(Some(v)))
            .unwrap_or_else(|| format!("contour {}", i + 1));
        break_json.push(json!({ "name": name, "pts": pts.j() }));
        breaklines.push(Breakline { name, pts, from_group: false });
        used.push(i);
    }
    let ground = build_ground(
        &o.extra_points,
        &breaklines,
        o.boundary.as_deref(),
        o.max_edge,
        0.0,
        "nearest",
        o.fix_flat,
        o.interval,
        3,
        f64::INFINITY,
    )?;
    Ok(ContourGround { ground, issues, breaklines: break_json, used, dropped })
}
