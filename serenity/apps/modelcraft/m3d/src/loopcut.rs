//! loopcut.js (0.12 DC.118): loop cut for the push/pull modeler. A ring of four-sided faces is cut at the same ratio
//! on every ring edge; every ring face becomes strips between the matching corners. Ported from
//! `modelcraft-v0.14.0/app/loopcut.js`: ringOf, fractionsFor, loopPlan, loopCut, freshFace and ratioAtRay.

use std::collections::{HashMap, HashSet};

use crate::def::{Def, face_normal, v_add};
use crate::edges::split_edge;
use crate::vec::{P3, add, cross, dot, mul, sub};

pub const LOOP_MAX: i64 = 50;
const TOO_CLOSE: f64 = 1e-6;

fn ekey(a: f64, b: f64) -> (u64, u64) {
    let (x, y) = (a.to_bits(), b.to_bits());
    if x < y { (x, y) } else { (y, x) }
}
fn vert(def: &Def, id: f64) -> P3 {
    def.verts.get(id).copied().unwrap_or([0.0; 3])
}
fn dist(a: P3, b: P3) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn faces_by_edge(def: &Def) -> HashMap<(u64, u64), Vec<f64>> {
    let mut m: HashMap<(u64, u64), Vec<f64>> = HashMap::new();
    for (fid, f) in def.faces.iter() {
        for l in &f.loops {
            for i in 0..l.len() {
                let k = ekey(l[i], l[(i + 1) % l.len()]);
                m.entry(k).or_default().push(fid);
            }
        }
    }
    m
}

fn is_quad(def: &Def, fid: f64) -> bool {
    let Some(f) = def.faces.get(fid) else { return false };
    if f.loops.len() != 1 || f.loops[0].len() != 4 {
        return false;
    }
    let l = &f.loops[0];
    let pts = [vert(def, l[0]), vert(def, l[1]), vert(def, l[2]), vert(def, l[3])];
    let n = face_normal(def, f);
    for i in 0..4 {
        let a = sub(pts[(i + 1) % 4], pts[i]);
        let b = sub(pts[(i + 2) % 4], pts[(i + 1) % 4]);
        if dot(cross(a, b), n) <= 0.0 {
            return false;
        }
    }
    true
}

struct Across {
    s: f64,
    r: f64,
    fwd: bool,
}
fn across(def: &Def, fid: f64, p: f64, q: f64) -> Option<Across> {
    let f = def.faces.get(fid)?;
    let l = &f.loops[0];
    let ip = l.iter().position(|&x| x == p)?;
    let iq = l.iter().position(|&x| x == q)?;
    if (ip + 1) % 4 == iq {
        return Some(Across { s: l[(ip + 3) % 4], r: l[(iq + 1) % 4], fwd: true });
    }
    if (iq + 1) % 4 == ip {
        return Some(Across { s: l[(ip + 1) % 4], r: l[(iq + 3) % 4], fwd: false });
    }
    None
}

#[derive(Clone, Debug)]
pub struct RingEdge {
    pub p: f64,
    pub q: f64,
}
#[derive(Clone, Debug)]
pub struct Step {
    pub face: f64,
    pub p: f64,
    pub q: f64,
    pub s: f64,
    pub r: f64,
    pub fwd: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Ring {
    pub edges: Vec<RingEdge>,
    pub faces: Vec<f64>,
    pub steps: Vec<Step>,
    pub closed: bool,
    pub start: usize,
}

/// `ringOf(def, eid)`: the ring through edge eid (empty faces when no quad lies beside it).
pub fn ring_of(def: &Def, eid: f64) -> Ring {
    let mut out = Ring::default();
    let Some(e) = def.edges.get(eid) else { return out };
    if def.kind == "mesh" {
        return out;
    }
    out.edges.push(RingEdge { p: e.a, q: e.b });
    let by_edge = faces_by_edge(def);
    let mut here: Vec<f64> = by_edge.get(&ekey(e.a, e.b)).cloned().unwrap_or_default();
    here.retain(|fid| is_quad(def, *fid));
    here.dedup();
    here.truncate(2);
    if here.is_empty() {
        return out;
    }
    struct Walk {
        edges: Vec<RingEdge>,
        steps: Vec<Step>,
        closed: bool,
    }
    let walk = |face0: f64, p0: f64, q0: f64| -> Walk {
        let mut edges = Vec::new();
        let mut steps = Vec::new();
        let mut face = face0;
        let (mut p, mut q) = (p0, q0);
        let mut seen: HashSet<u64> = HashSet::new();
        for _ in 0..1_000_000 {
            if seen.contains(&face.to_bits()) {
                return Walk { edges, steps, closed: false };
            }
            let Some(x) = across(def, face, p, q) else { break };
            seen.insert(face.to_bits());
            steps.push(Step { face, p, q, s: x.s, r: x.r, fwd: x.fwd });
            let k = ekey(x.s, x.r);
            if k == ekey(e.a, e.b) {
                return Walk { edges, steps, closed: true };
            }
            edges.push(RingEdge { p: x.s, q: x.r });
            let mut next: Vec<f64> = by_edge.get(&k).cloned().unwrap_or_default();
            next.retain(|f| *f != face && is_quad(def, *f));
            next.dedup();
            if next.len() != 1 {
                break;
            }
            face = next[0];
            p = x.s;
            q = x.r;
        }
        Walk { edges, steps, closed: false }
    };
    let fwd = walk(here[0], e.a, e.b);
    let back = if here.len() > 1 { walk(here[1], e.a, e.b) } else { Walk { edges: Vec::new(), steps: Vec::new(), closed: false } };
    if fwd.closed || back.closed {
        let (w, use_fwd) = if fwd.closed { (fwd, true) } else { (back, false) };
        let _ = use_fwd;
        out.edges = vec![RingEdge { p: e.a, q: e.b }];
        out.edges.extend(w.edges);
        out.steps = w.steps;
        out.closed = true;
    } else {
        let mut edges: Vec<RingEdge> = back.edges.clone();
        edges.reverse();
        edges.push(RingEdge { p: e.a, q: e.b });
        edges.extend(fwd.edges);
        out.start = back.edges.len();
        out.edges = edges;
        let mut steps: Vec<Step> = back.steps.clone();
        steps.reverse();
        steps.extend(fwd.steps);
        out.steps = steps;
    }
    out.faces = out.steps.iter().map(|s| s.face).collect();
    out
}

/// `fractionsFor(cuts, t)`: one cut at t (0.5 default), or cuts equal parts of the edge.
pub fn fractions_for(cuts: f64, t: Option<f64>) -> Vec<f64> {
    let n = if cuts.round() == 0.0 { 1.0 } else { cuts.round() }.max(1.0).min(LOOP_MAX as f64) as i64;
    if n == 1 {
        return vec![t.unwrap_or(0.5)];
    }
    (1..=n).map(|i| i as f64 / (n + 1) as f64).collect()
}

fn check(def: &Def, ring: &Ring, ts: &[f64]) -> Result<(), &'static str> {
    if def.kind == "mesh" {
        return Err("loop_mesh");
    }
    if ring.faces.is_empty() {
        return Err("loop_none");
    }
    if ts.is_empty() || ts.iter().any(|x| !(*x > 0.0 && *x < 1.0) || !x.is_finite()) {
        return Err("loop_place");
    }
    for s in &ring.edges {
        let l = dist(vert(def, s.p), vert(def, s.q));
        if !(ts[0] * l > TOO_CLOSE && (1.0 - ts[ts.len() - 1]) * l > TOO_CLOSE) {
            return Err("loop_place");
        }
    }
    Ok(())
}

pub struct Plan {
    pub lines: Vec<(P3, P3)>,
    pub ring: Ring,
    pub ts: Vec<f64>,
}

fn at(a: P3, b: P3, x: f64) -> P3 {
    add(a, mul(sub(b, a), x))
}

/// `loopPlan(def, eid, {cuts, t})`: where the cut would go, without changing anything.
pub fn loop_plan(def: &Def, eid: f64, cuts: f64, t: Option<f64>) -> Result<Plan, &'static str> {
    let ring = ring_of(def, eid);
    let ts = fractions_for(cuts, t);
    check(def, &ring, &ts)?;
    let mut lines = Vec::new();
    for st in &ring.steps {
        let (p, q, s, r) = (vert(def, st.p), vert(def, st.q), vert(def, st.s), vert(def, st.r));
        for &x in &ts {
            lines.push((at(p, q, x), at(s, r, x)));
        }
    }
    Ok(Plan { lines, ring, ts })
}

pub struct Cut {
    pub verts: Vec<f64>,
    pub edges: Vec<f64>,
    pub faces: Vec<f64>,
}

fn fresh_face(def: &mut Def, f: &crate::def::Face, loop_: Vec<f64>) -> f64 {
    let id = crate::def::f_add(def, vec![loop_.clone()], f.color.clone(), None, f.hidden);
    if let Some(q) = def.faces.get_mut(id) {
        q.loops = vec![loop_];
    }
    id
}

/// `loopCut(def, eid, {cuts, t})`: one definition change; returns the added corners, cross edges and ring faces.
pub fn loop_cut(def: &mut Def, eid: f64, cuts: f64, t: Option<f64>) -> Result<Cut, &'static str> {
    let ring = ring_of(def, eid);
    let ts = fractions_for(cuts, t);
    check(def, &ring, &ts)?;
    let mut chain: HashMap<(u64, u64), Vec<f64>> = HashMap::new();
    let mut made: Vec<f64> = Vec::new();
    for s in &ring.edges {
        let (a, b) = (vert(def, s.p), vert(def, s.q));
        let mut vs = vec![s.p];
        let mut cur = s.p;
        for &x in &ts {
            let v = v_add(def, at(a, b, x));
            let Some(id) = crate::def::edge_between(def, cur, s.q) else { return Err("loop_gone") };
            split_edge(def, id, v);
            vs.push(v);
            made.push(v);
            cur = v;
        }
        vs.push(s.q);
        chain.insert(ekey(s.p, s.q), vs);
    }
    let mut faces: Vec<f64> = Vec::new();
    let mut edges: Vec<f64> = Vec::new();
    for st in &ring.steps {
        let cin = chain.get(&ekey(st.p, st.q)).cloned().unwrap_or_default();
        let cout = chain.get(&ekey(st.s, st.r)).cloned().unwrap_or_default();
        let Some(f) = def.faces.get(st.face).cloned() else { continue };
        let mut strips: Vec<Vec<f64>> = Vec::new();
        for k in 0..cin.len().saturating_sub(1) {
            if st.fwd {
                strips.push(vec![cin[k], cin[k + 1], cout[k + 1], cout[k]]);
            } else {
                strips.push(vec![cin[k], cout[k], cout[k + 1], cin[k + 1]]);
            }
        }
        if strips.is_empty() {
            continue;
        }
        if let Some(q) = def.faces.get_mut(st.face) {
            q.loops = vec![strips[0].clone()];
        }
        faces.push(st.face);
        for s in strips.iter().skip(1) {
            let nid = fresh_face(def, &f, s.clone());
            faces.push(nid);
        }
        for k in 1..cin.len().saturating_sub(1) {
            let id = crate::def::e_add0(def, cin[k], cout[k]);
            if let Some(id) = id
                && !edges.contains(&id)
            {
                edges.push(id);
            }
        }
    }
    Ok(Cut { verts: made, edges, faces })
}

/// The ratio along edge A→B nearest to a view ray (the pointer), 0…1 clamped.
pub fn ratio_at_ray(a: P3, b: P3, ray_o: P3, ray_d: P3) -> f64 {
    let u = sub(b, a);
    let w = sub(a, ray_o);
    let d = ray_d;
    let aa = dot(u, u);
    let bb = dot(u, d);
    let cc = dot(d, d);
    let dd = dot(u, w);
    let e = dot(d, w);
    let den = aa * cc - bb * bb;
    if den.abs() < 1e-18 {
        return 0.5;
    }
    let s = (bb * e - cc * dd) / den;
    s.clamp(0.0, 1.0)
}
