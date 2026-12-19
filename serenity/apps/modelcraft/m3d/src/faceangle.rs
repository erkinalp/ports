//! face-angle.js (0.14 MW.505) — Set face angle for the push/pull modeler: a flat face turns about one of its own
//! edges (the hinge); every face next to it keeps its own plane, so its corners move to where the turned plane meets
//! the planes of the faces at that corner. Refusals carry the JS reasons: not flat, curved edge, no corner, would
//! vanish / turn inside out / lose an edge / cross itself / cross the solid, angle outside 0..90 from level.

use std::collections::{HashMap, HashSet};

use crate::def::{Def, face_normal, face_tris};
use crate::error::{Res, msg_with};
use crate::i18n::t;
use crate::js;
use crate::omap::kb;
use crate::vec::{EPS, P3, add, apply, cross, dist, dot, len, mul, newell, norm, poly_area3, rotation, sub};

const TOL: f64 = EPS * 10.0;
const INDEP: f64 = 1e-4;
const Z: P3 = [0.0, 0.0, 1.0];
const DEG: f64 = core::f64::consts::PI / 180.0;

/// A typed angle: absolute from level, or a signed change (relative), or a direct turn in radians.
#[derive(Clone, Debug, PartialEq)]
pub struct AngleSpec {
    /// "abs" | "rel"
    pub mode: &'static str,
    pub deg: f64,
    pub ratio: bool,
    pub percent: bool,
    /// when set, the turn in radians about the hinge a→b (the tool's own plan); overrides mode/deg
    pub turn: Option<f64>,
}

impl AngleSpec {
    pub fn abs(deg: f64) -> AngleSpec {
        AngleSpec { mode: "abs", deg, ratio: false, percent: false, turn: None }
    }
    pub fn rel(deg: f64) -> AngleSpec {
        AngleSpec { mode: "rel", deg, ratio: false, percent: false, turn: None }
    }
}

fn parse_num(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let mut dot = false;
    let mut digits = 0usize;
    for c in s.chars() {
        if c.is_ascii_digit() {
            digits += 1;
        } else if c == '.' && !dot {
            dot = true;
        } else {
            return None;
        }
    }
    if digits == 0 { None } else { s.parse::<f64>().ok().filter(|v| v.is_finite()) }
}

/// Read a typed angle or pitch: "45", "45°", "30 deg", "6 in 12", "6:12", "25%", "+5", "-5°".
pub fn parse_angle(text: &str) -> Option<AngleSpec> {
    let s = text.trim().replace(',', ".").to_lowercase();
    if s.is_empty() {
        return None;
    }
    if let Some((a, b)) = s.split_once(':') {
        let rise = parse_num(a)?;
        let run = parse_num(b)?;
        return if run > 0.0 {
            Some(AngleSpec { mode: "abs", deg: rise.atan2(run) / DEG, ratio: true, percent: false, turn: None })
        } else {
            None
        };
    }
    if let Some(pos) = s.find("in") {
        let left = s.get(..pos).unwrap_or("").trim();
        let right = s.get(pos + 2..).unwrap_or("").trim();
        if let (Some(rise), Some(run)) = (parse_num(left), parse_num(right)) {
            return if run > 0.0 {
                Some(AngleSpec { mode: "abs", deg: rise.atan2(run) / DEG, ratio: true, percent: false, turn: None })
            } else {
                None
            };
        }
    }
    if let Some(p) = s.strip_suffix('%')
        && let Some(v) = parse_num(p)
    {
        return Some(AngleSpec { mode: "abs", deg: (v / 100.0).atan() / DEG, ratio: false, percent: true, turn: None });
    }
    let (sign, rest) = match s.chars().next() {
        Some('+') => (1.0, s.get(1..).unwrap_or("").trim().to_string()),
        Some('-') => (-1.0, s.get(1..).unwrap_or("").trim().to_string()),
        _ => (0.0, s.clone()),
    };
    let rest = rest
        .strip_suffix('°')
        .or_else(|| rest.strip_suffix("degrees"))
        .or_else(|| rest.strip_suffix("degree"))
        .or_else(|| rest.strip_suffix("deg"))
        .unwrap_or(&rest)
        .trim()
        .to_string();
    if let Some(v) = parse_num(&rest) {
        if sign != 0.0 {
            return Some(AngleSpec { mode: "rel", deg: sign * v, ratio: false, percent: false, turn: None });
        }
        return Some(AngleSpec { mode: "abs", deg: v, ratio: false, percent: false, turn: None });
    }
    None
}

fn edge_of(def: &Def, a: f64, b: f64) -> Option<f64> {
    let k = crate::def::key(a, b);
    def.edges.iter().find(|(_, e)| crate::def::key(e.a, e.b) == k).map(|(id, _)| id)
}

/// The angle between the face's plane and level, in degrees (0 = level, 90 = upright).
pub fn angle_from_level(def: &Def, fid: f64) -> f64 {
    let Some(f) = def.faces.get(fid) else { return f64::NAN };
    let n = face_normal(def, f);
    n[2].abs().min(1.0).acos() / DEG
}

/// The hinge offered first: the lowest edge of the face (lowest middle; the longest of equals).
pub fn hinge_offer(def: &Def, fid: f64) -> Option<f64> {
    let f = def.faces.get(fid)?;
    let l = f.loops.first()?;
    let n = l.len();
    let mut best: Option<f64> = None;
    let mut bz = f64::INFINITY;
    let mut bl = -1.0;
    for i in 0..n {
        let a = def.v(l.get(i).copied().unwrap_or(f64::NAN));
        let b = def.v(l.get((i + 1) % n.max(1)).copied().unwrap_or(f64::NAN));
        let Some(eid) = edge_of(def, l.get(i).copied().unwrap_or(f64::NAN), l.get((i + 1) % n.max(1)).copied().unwrap_or(f64::NAN)) else {
            continue;
        };
        let z = (a[2] + b[2]) / 2.0;
        let l2 = dist(a, b);
        if z < bz - TOL || ((z - bz).abs() <= TOL && l2 > bl) {
            best = Some(eid);
            bz = z;
            bl = l2;
        }
    }
    best
}

/// The hinge in the face's own loop: (a, b) in loop order (face to the left), or None.
pub fn hinge_in(def: &Def, f: &crate::def::Face, hinge: f64) -> Option<(f64, f64)> {
    let e = def.edges.get(hinge)?;
    let l = f.loops.first()?;
    let n = l.len();
    for i in 0..n {
        let p = l.get(i).copied()?;
        let q = l.get((i + 1) % n.max(1)).copied()?;
        if (p == e.a && q == e.b) || (p == e.b && q == e.a) {
            return Some((p, q));
        }
    }
    None
}

fn solve(a_in: &[Vec<f64>], b: &[f64]) -> Option<Vec<f64>> {
    let k = b.len();
    let mut m: Vec<Vec<f64>> = Vec::with_capacity(k);
    for (i, row) in a_in.iter().enumerate() {
        let mut r = row.clone();
        r.push(b.get(i).copied().unwrap_or(f64::NAN));
        m.push(r);
    }
    for c in 0..k {
        let mut p = c;
        for r in (c + 1)..k {
            let mr = m.get(r).and_then(|row| row.get(c)).copied().unwrap_or(0.0).abs();
            let mp = m.get(p).and_then(|row| row.get(c)).copied().unwrap_or(0.0).abs();
            if mr > mp {
                p = r;
            }
        }
        let pv = m.get(p).and_then(|row| row.get(c)).copied().unwrap_or(0.0);
        if pv.abs() < 1e-14 {
            return None;
        }
        m.swap(c, p);
        let pivot = m.get(c).and_then(|row| row.get(c)).copied().unwrap_or(0.0);
        for r in 0..k {
            if r == c {
                continue;
            }
            let q = m.get(r).and_then(|row| row.get(c)).copied().unwrap_or(0.0) / pivot;
            let mc = m.get(c).cloned().unwrap_or_default();
            if let Some(row) = m.get_mut(r) {
                for j in c..=k {
                    if let (Some(slot), Some(&v)) = (row.get_mut(j), mc.get(j)) {
                        *slot -= q * v;
                    }
                }
            }
        }
    }
    let mut out = Vec::with_capacity(k);
    for i in 0..k {
        let row = m.get(i)?;
        let diag = row.get(i).copied()?;
        out.push(row.get(k).copied()? / diag);
    }
    Some(out)
}

fn turn_for(spec: &AngleSpec, u: P3, h: P3, n: P3) -> Res<f64> {
    if let Some(t) = spec.turn {
        return Ok(t);
    }
    if spec.mode == "rel" {
        return Ok(spec.deg * DEG);
    }
    let a = spec.deg;
    if !(0.0..=90.0).contains(&a) || !a.is_finite() {
        return Err(msg_with("m3d.model.fa_range", &[]));
    }
    let hz = dot(h, Z).abs();
    if hz > (INDEP * 1.0).sin() {
        return Err(msg_with("m3d.model.fa_hinge_slope", &[]));
    }
    let zp = norm(sub(Z, mul(h, dot(Z, h))));
    let hh = norm(cross(h, zp));
    let uz = dot(u, zp);
    let uh = dot(u, hh);
    let s = if uh.abs() > 1e-9 {
        if uh > 0.0 { 1.0 } else { -1.0 }
    } else {
        let d = dot(n, hh);
        if d == 0.0 { 1.0 } else { -d.signum() }
    };
    let sg = if uz.abs() > 1e-9 { if uz > 0.0 { 1.0 } else { -1.0 } } else { 1.0 };
    let tg = add(mul(hh, s * (a * DEG).cos()), mul(zp, sg * (a * DEG).sin()));
    Ok(dot(cross(u, tg), h).atan2(dot(u, tg)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Plane {
    n: P3,
    d: f64,
}

fn corner(x0: P3, planes: &[Plane], name: &str) -> Res<P3> {
    let mut extra: Vec<Plane> = Vec::new();
    // the planes that are independent, in order
    let mut kept: Vec<Plane> = Vec::new();
    let mut rows2: Vec<(P3, f64)> = Vec::new();
    for pl in planes {
        let mut r = pl.n;
        for q in &rows2 {
            r = sub(r, mul(q.0, dot(r, q.0)));
        }
        if len(r) > INDEP {
            rows2.push((norm(r), 1.0));
            kept.push(*pl);
        } else {
            extra.push(*pl);
        }
    }
    let k = kept.len();
    let mut a = vec![vec![0.0; k]; k];
    let mut rhs = vec![0.0; k];
    for i in 0..k {
        let pi = kept.get(i).copied().unwrap_or(Plane { n: [0.0; 3], d: 0.0 });
        rhs[i] = dot(pi.n, x0) - pi.d;
        for j in 0..k {
            let pj = kept.get(j).copied().unwrap_or(Plane { n: [0.0; 3], d: 0.0 });
            if let Some(slot) = a.get_mut(i).and_then(|row| row.get_mut(j)) {
                *slot = dot(pi.n, pj.n);
            }
        }
    }
    let Some(lam) = solve(&a, &rhs) else {
        return Err(msg_with("m3d.model.fa_no_meet", &[("face", name)]));
    };
    let mut x = x0;
    for i in 0..k {
        let pi = kept.get(i).copied().unwrap_or(Plane { n: [0.0; 3], d: 0.0 });
        x = sub(x, mul(pi.n, lam.get(i).copied().unwrap_or(0.0)));
    }
    for pl in &extra {
        if (dot(pl.n, x) - pl.d).abs() > TOL {
            let par = kept.iter().any(|q| len(cross(q.n, pl.n)) <= INDEP);
            return Err(msg_with(if par { "m3d.model.fa_parallel" } else { "m3d.model.fa_no_meet" }, &[("face", name)]));
        }
    }
    Ok(x)
}

fn vert_faces(def: &Def) -> HashMap<u64, Vec<f64>> {
    let mut m: HashMap<u64, Vec<f64>> = HashMap::new();
    for (fid, f) in def.faces.iter() {
        for l in &f.loops {
            for &v in l {
                let e = m.entry(kb(v)).or_default();
                if !e.contains(&fid) {
                    e.push(fid);
                }
            }
        }
    }
    m
}

fn face_name(def: &Def, id: f64) -> String {
    let z = def.faces.get(id).map_or(0.0, |g| face_normal(def, g)[2]);
    let key = if z > 0.99 {
        "m3d.model.fa_face_top"
    } else if z < -0.99 {
        "m3d.model.fa_face_bottom"
    } else if z.abs() < 0.01 {
        "m3d.model.fa_face_side"
    } else {
        "m3d.model.fa_face_slope"
    };
    t(key, &[("n", &js::num_str(id))])
}

/// The plan: where every corner of the turned face goes. Nothing in `def` changes.
#[derive(Clone, Debug, PartialEq)]
pub struct FacePlan {
    pub moves: Vec<(f64, P3)>,
    pub turn: f64,
    pub angle: f64,
    pub from: f64,
    pub hinge_level: bool,
}

pub fn face_angle_plan(def: &Def, fid: f64, hinge: f64, spec: &AngleSpec) -> Res<FacePlan> {
    let Some(f) = def.faces.get(fid) else { return Err(msg_with("m3d.model.fa_gone", &[])) };
    let Some((ha, hb)) = hinge_in(def, f, hinge) else { return Err(msg_with("m3d.model.fa_hinge", &[])) };
    let n0 = face_normal(def, f);
    if len(n0) == 0.0 {
        return Err(msg_with("m3d.model.fa_flat", &[]));
    }
    let first = f.loops.first().and_then(|l| l.first()).copied().unwrap_or(f64::NAN);
    let p_first = def.v(first);
    for l in &f.loops {
        for &v in l {
            if dot(n0, sub(def.v(v), p_first)).abs() > TOL {
                return Err(msg_with("m3d.model.fa_flat", &[]));
            }
        }
    }
    let a = def.v(ha);
    let b = def.v(hb);
    let h = norm(sub(b, a));
    if len(h) == 0.0 {
        return Err(msg_with("m3d.model.fa_hinge", &[]));
    }
    let u = norm(cross(n0, h));
    let phi = turn_for(spec, u, h, n0)?;
    let from = angle_from_level(def, fid);
    if !phi.is_finite() {
        return Err(msg_with("m3d.model.fa_range", &[]));
    }
    let r = rotation(h, phi, a);
    let n1 = norm(sub(apply(&r, add(a, n0)), a));
    let turned = Plane { n: n1, d: dot(n1, a) };
    let vf = vert_faces(def);
    let mut mover: Vec<f64> = Vec::new();
    let mut mover_set: HashSet<u64> = HashSet::new();
    for l in &f.loops {
        for &v in l {
            if v != ha && v != hb && mover_set.insert(kb(v)) {
                mover.push(v);
            }
        }
    }
    for l in &f.loops {
        let n = l.len();
        for i in 0..n {
            let p = l.get(i).copied().unwrap_or(f64::NAN);
            let q = l.get((i + 1) % n.max(1)).copied().unwrap_or(f64::NAN);
            if let Some(eid) = edge_of(def, p, q)
                && def.edges.get(eid).is_some_and(|e| e.soft)
            {
                return Err(msg_with("m3d.model.fa_curved", &[]));
            }
        }
    }
    let mut plane_of: Vec<(f64, Plane)> = Vec::new();
    for &v in &mover {
        let Some(gids) = vf.get(&kb(v)) else { continue };
        for &gid in gids {
            if gid == fid || plane_of.iter().any(|(id, _)| *id == gid) {
                continue;
            }
            let Some(g) = def.faces.get(gid) else { continue };
            let ng = face_normal(def, g);
            if len(ng) == 0.0 {
                return Err(msg_with("m3d.model.fa_neighbor_flat", &[("face", &face_name(def, gid))]));
            }
            let p0 = g.loops.first().and_then(|l| l.first()).map(|v| def.v(*v)).unwrap_or([0.0; 3]);
            for l in &g.loops {
                for &w in l {
                    if dot(ng, sub(def.v(w), p0)).abs() > TOL {
                        return Err(msg_with("m3d.model.fa_neighbor_flat", &[("face", &face_name(def, gid))]));
                    }
                }
            }
            for l in &g.loops {
                let n = l.len();
                for i in 0..n {
                    let p = l.get(i).copied().unwrap_or(f64::NAN);
                    let q = l.get((i + 1) % n.max(1)).copied().unwrap_or(f64::NAN);
                    if let Some(eid) = edge_of(def, p, q)
                        && def.edges.get(eid).is_some_and(|e| e.soft)
                        && (mover_set.contains(&kb(p)) || mover_set.contains(&kb(q)))
                    {
                        return Err(msg_with("m3d.model.fa_curved", &[]));
                    }
                }
            }
            plane_of.push((gid, Plane { n: ng, d: dot(ng, p0) }));
        }
    }
    for (gid, pl) in &plane_of {
        let s = dot(pl.n, n0).signum();
        if dot(pl.n, n0).abs() > 1.0 - 1e-9 && (pl.d * s - dot(n0, a)).abs() <= TOL {
            return Err(msg_with("m3d.model.fa_coplanar", &[("face", &face_name(def, *gid))]));
        }
    }
    let mut moves: Vec<(f64, P3)> = Vec::new();
    if phi.abs() > 1e-12 {
        for &v in &mover {
            let x0 = apply(&r, def.v(v));
            let mut planes = vec![turned];
            let mut seen: Vec<Plane> = Vec::new();
            if let Some(gids) = vf.get(&kb(v)) {
                for &gid in gids {
                    if gid == fid {
                        continue;
                    }
                    let Some((_, pl)) = plane_of.iter().find(|(id, _)| *id == gid) else { continue };
                    let pl = *pl;
                    let dup = seen.iter().any(|q| {
                        let s = dot(q.n, pl.n).signum();
                        dot(q.n, pl.n).abs() > 1.0 - 1e-9 && (q.d * s - pl.d).abs() <= EPS
                    });
                    if !dup {
                        seen.push(pl);
                        planes.push(pl);
                    }
                }
            }
            let x = corner(x0, &planes, "")?;
            if !x.iter().all(|v| v.is_finite()) {
                return Err(msg_with("m3d.model.fa_no_meet", &[("face", "")]));
            }
            moves.push((v, x));
        }
        check(def, fid, &moves, &plane_of, n1, &vf)?;
    }
    Ok(FacePlan { moves, turn: phi, angle: n1[2].abs().min(1.0).acos() / DEG, from, hinge_level: dot(h, Z).abs() <= INDEP.sin() })
}

fn at(v: f64, moves: &[(f64, P3)], def: &Def) -> P3 {
    moves.iter().find(|(id, _)| *id == v).map_or_else(|| def.v(v), |(_, p)| *p)
}

fn self_crossing(p: &[P3], n: P3) -> bool {
    if p.len() < 4 {
        return false;
    }
    let k = if n[0].abs() >= n[1].abs() && n[0].abs() >= n[2].abs() {
        0
    } else if n[1].abs() >= n[2].abs() {
        1
    } else {
        2
    };
    let ax = if k == 0 { 1 } else { 0 };
    let ay = if k == 2 { 1 } else { 2 };
    let q: Vec<[f64; 2]> = p.iter().map(|pt| [pt[ax], pt[ay]]).collect();
    let o = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let nn = q.len();
    for i in 0..nn {
        for j in (i + 1)..nn {
            if j == i + 1 || (i == 0 && j + 1 == nn) {
                continue;
            }
            let p1 = q[i];
            let p2 = q[(i + 1) % nn];
            let p3 = q[j];
            let p4 = q[(j + 1) % nn];
            let d1 = o(p3, p4, p1);
            let d2 = o(p3, p4, p2);
            let d3 = o(p1, p2, p3);
            let d4 = o(p1, p2, p4);
            if ((d1 > 0.0) != (d2 > 0.0))
                && ((d3 > 0.0) != (d4 > 0.0))
                && d1.abs() > 1e-12
                && d2.abs() > 1e-12
                && d3.abs() > 1e-12
                && d4.abs() > 1e-12
            {
                return true;
            }
        }
    }
    false
}

fn holes_inside(def: &Def, g: &crate::def::Face, moves: &[(f64, P3)], n: P3) -> bool {
    let Some(outer_l) = g.loops.first() else { return true };
    let outer: Vec<P3> = outer_l.iter().map(|v| at(*v, moves, def)).collect();
    let k = if n[0].abs() >= n[1].abs() && n[0].abs() >= n[2].abs() {
        0
    } else if n[1].abs() >= n[2].abs() {
        1
    } else {
        2
    };
    let ax = if k == 0 { 1 } else { 0 };
    let ay = if k == 2 { 1 } else { 2 };
    let poly: Vec<[f64; 2]> = outer.iter().map(|p| [p[ax], p[ay]]).collect();
    let inside = |x: f64, y: f64| -> bool {
        let mut c = false;
        let n = poly.len();
        let mut j = n.saturating_sub(1);
        for i in 0..n {
            let pi = poly[i];
            let pj = poly[j];
            if (pi[1] > y) != (pj[1] > y) && x < ((pj[0] - pi[0]) * (y - pi[1])) / (pj[1] - pi[1]) + pi[0] {
                c = !c;
            }
            j = i;
        }
        c
    };
    for l in g.loops.iter().skip(1) {
        for &v in l {
            let p = at(v, moves, def);
            if !inside(p[ax], p[ay]) {
                return false;
            }
        }
    }
    true
}

fn seg_tri(p: P3, q: P3, a: P3, b: P3, c: P3) -> bool {
    let nn = cross(sub(b, a), sub(c, a));
    let l = len(nn);
    if l < 1e-18 {
        return false;
    }
    let n = mul(nn, 1.0 / l);
    let sp = dot(n, sub(p, a));
    let sq = dot(n, sub(q, a));
    if !((sp > TOL && sq < -TOL) || (sp < -TOL && sq > TOL)) {
        return false;
    }
    let x = add(p, mul(sub(q, p), sp / (sp - sq)));
    let s0 = dot(cross(sub(b, a), sub(x, a)), n);
    let s1 = dot(cross(sub(c, b), sub(x, b)), n);
    let s2 = dot(cross(sub(a, c), sub(x, c)), n);
    let e = -1e-9 * l;
    s0 >= e && s1 >= e && s2 >= e
}

fn check(def: &Def, fid: f64, moves: &[(f64, P3)], plane_of: &[(f64, Plane)], n1: P3, vf: &HashMap<u64, Vec<f64>>) -> Res<()> {
    let mut changed: Vec<f64> = vec![fid];
    for &(v, _) in moves {
        if let Some(gs) = vf.get(&kb(v)) {
            for &g in gs {
                if !changed.contains(&g) {
                    changed.push(g);
                }
            }
        }
    }
    for &gid in &changed {
        let Some(g) = def.faces.get(gid) else { continue };
        let name = face_name(def, gid);
        let outer: Vec<P3> = g.loops.first().map(|l| l.iter().map(|v| at(*v, moves, def)).collect()).unwrap_or_default();
        let nn = newell(&outer);
        let want = if gid == fid { n1 } else { face_normal(def, g) };
        if len(nn) == 0.0 || poly_area3(&outer) < TOL * TOL {
            return Err(msg_with("m3d.model.fa_vanish", &[("face", &name)]));
        }
        if dot(nn, want) < 1.0 - 1e-9 {
            return Err(msg_with("m3d.model.fa_inside_out", &[("face", &name)]));
        }
        let base = outer.first().copied().unwrap_or([0.0; 3]);
        for l in &g.loops {
            for &v in l {
                let p = at(v, moves, def);
                if dot(want, sub(p, base)).abs() > TOL {
                    return Err(msg_with("m3d.model.fa_neighbor_flat", &[("face", &name)]));
                }
            }
        }
        for l in &g.loops {
            let p: Vec<P3> = l.iter().map(|v| at(*v, moves, def)).collect();
            let n = p.len();
            for i in 0..n {
                if dist(p[i], p[(i + 1) % n.max(1)]) <= TOL {
                    return Err(msg_with("m3d.model.fa_edge_lost", &[("face", &name)]));
                }
            }
            if self_crossing(&p, want) {
                return Err(msg_with("m3d.model.fa_crosses_self", &[("face", &name)]));
            }
        }
        if g.loops.len() > 1 && !holes_inside(def, g, moves, want) {
            return Err(msg_with("m3d.model.fa_inside_out", &[("face", &name)]));
        }
    }
    let _ = plane_of;
    // the solid must not pass through itself: triangles of every face with the moved corners
    let mut tmp = def.clone();
    for &(v, p) in moves {
        tmp.verts.set(v, p);
    }
    let mut tris_cache: HashMap<u64, Vec<[P3; 3]>> = HashMap::new();
    let mut tris_of = |gid: f64| -> Vec<[P3; 3]> {
        if let Some(t) = tris_cache.get(&kb(gid)) {
            return t.clone();
        }
        let mut out: Vec<[P3; 3]> = Vec::new();
        if let Some(g) = tmp.faces.get(gid) {
            for t in face_tris(&tmp, g) {
                out.push([tmp.v(t[0]), tmp.v(t[1]), tmp.v(t[2])]);
            }
        }
        tris_cache.insert(kb(gid), out.clone());
        out
    };
    let segs_of = |gid: f64| -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        if let Some(g) = def.faces.get(gid) {
            for l in &g.loops {
                let n = l.len();
                for i in 0..n {
                    if let (Some(&a), Some(&b)) = (l.get(i), l.get((i + 1) % n.max(1))) {
                        out.push((a, b));
                    }
                }
            }
        }
        out
    };
    let crosses_face = |a: f64, b: f64, gid: f64, tris_of: &mut dyn FnMut(f64) -> Vec<[P3; 3]>| -> bool {
        let Some(g) = def.faces.get(gid) else { return false };
        if g.loops.iter().any(|l| l.contains(&a) || l.contains(&b)) {
            return false;
        }
        let p = at(a, moves, def);
        let q = at(b, moves, def);
        for tr in tris_of(gid) {
            if seg_tri(p, q, tr[0], tr[1], tr[2]) {
                return true;
            }
        }
        false
    };
    for &cid in &changed {
        for (a, b) in segs_of(cid) {
            if moves.iter().any(|(v, _)| *v == a) || moves.iter().any(|(v, _)| *v == b) {
                for gid in def.faces.keys() {
                    if gid != cid && crosses_face(a, b, gid, &mut tris_of) {
                        return Err(msg_with("m3d.model.fa_crosses_solid", &[("face", &face_name(def, gid))]));
                    }
                }
            }
        }
        for gid in def.faces.keys() {
            if changed.contains(&gid) {
                continue;
            }
            for (a, b) in segs_of(gid) {
                if crosses_face(a, b, cid, &mut tris_of) {
                    return Err(msg_with("m3d.model.fa_crosses_solid", &[("face", &face_name(def, gid))]));
                }
            }
        }
    }
    Ok(())
}

/// Turn the face: move its corners as planned. Nothing changes when refused.
pub fn set_face_angle(def: &mut Def, fid: f64, hinge: f64, spec: &AngleSpec) -> Res<FacePlan> {
    let plan = face_angle_plan(def, fid, hinge, spec)?;
    for &(v, p) in &plan.moves {
        def.verts.set(v, p);
    }
    Ok(plan)
}
