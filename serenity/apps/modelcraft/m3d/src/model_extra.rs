//! model.js 0.7–0.16 additions beyond the 0.5 kernel: the divide cluster (0.7 MC-DIVIDE: `dividePlan`,
//! `resegmentCurve`, `divideEdges`, `curveRun`), multi-face Follow me (0.14 MW.312: `followMeMany`), `invertHidden`
//! (0.15 MW.720) and the whole-object colour scope (`wholeScope`, `clearOwnColors`). One for one with the JS, with
//! the same order of floating-point operations; see `tests/model_extra.rs` for the Node-derived oracle cases.

#![allow(clippy::too_many_arguments)]

use crate::def::*;
use crate::edges::split_edge;
use crate::error::{Res, msg, msg_with};
use crate::js;
use crate::jsmath::JsMath;
use crate::model::Model;
use crate::omap::{IdMap, IdSet, kb};
use crate::ops::{CurveInfo, arc_pts, curve_edges, curve_info, edge_chain, reverse_faces};
use crate::paint::paint_faces;
use crate::vec::*;

// ---------------------------------------------------------------------------------------------------------------
// Divide into equal parts (0.7 MC-DIVIDE)

pub const DIVIDE_MAX: f64 = 1000.0;

/// What to divide: an edge (`{edge: id}`) or a curve (`{curve: id, edge?: picked}`).
#[derive(Clone, Debug, PartialEq)]
pub enum DivideWhat {
    Edge(f64),
    Curve { curve: String, edge: Option<f64> },
}

/// The connected run of curve `cid` that holds edge `eid`: {edges, verts (in order), closed, length, segs}.
#[derive(Clone, Debug, PartialEq)]
pub struct CurveRun {
    pub edges: Vec<f64>,
    pub verts: Vec<f64>,
    pub closed: bool,
    pub length: f64,
    pub segs: f64,
}

fn adjacency(def: &Def, eids: &[f64]) -> IdMap<Vec<f64>> {
    let mut adj: IdMap<Vec<f64>> = IdMap::new();
    for &id in eids {
        let Some(e) = def.edges.get(id) else { continue };
        for (x, y) in [(e.a, e.b), (e.b, e.a)] {
            match adj.get_mut(x) {
                Some(l) => l.push(y),
                None => adj.set(x, vec![y]),
            }
        }
    }
    adj
}

fn curve_run(def: &Def, cid: &str, eid: f64) -> CurveRun {
    let eids = curve_edges(def, cid);
    let eids_set = IdSet::from_iter_ids(eids.iter().copied());
    let adj = adjacency(def, &eids);
    let pick = if eids_set.has(eid) { eid } else { eids.first().copied().unwrap_or(f64::NAN) };
    let e0 = def.edges.get(pick).cloned().unwrap_or(Edge { a: f64::NAN, b: f64::NAN, soft: false, curve: None, hidden: false });
    let mut seen = IdSet::new();
    seen.add(e0.a);
    let mut todo = vec![e0.a];
    while let Some(v) = todo.pop() {
        if let Some(l) = adj.get(v) {
            for &w in l {
                if !seen.has(w) {
                    seen.add(w);
                    todo.push(w);
                }
            }
        }
    }
    let ends: Vec<f64> = seen.iter().filter(|&v| adj.get(v).is_some_and(|l| l.len() == 1)).collect();
    let closed = ends.is_empty();
    let mut verts: Vec<f64> = Vec::new();
    let mut cur = Some(ends.first().copied().unwrap_or(e0.a));
    let mut prev: Option<f64> = None;
    while let Some(c) = cur {
        if verts.len() > seen.len() {
            break;
        }
        verts.push(c);
        let nx = adj.get(c).and_then(|l| l.iter().copied().find(|&x| Some(x) != prev && !verts.contains(&x)));
        prev = Some(c);
        cur = nx;
    }
    let edges: Vec<f64> = eids.iter().copied().filter(|id| def.edges.get(*id).is_some_and(|e| seen.has(e.a))).collect();
    let mut length = 0.0;
    for &id in &edges {
        if let Some(e) = def.edges.get(id) {
            length += dist(def.v(e.a), def.v(e.b));
        }
    }
    let segs = edges.len() as f64;
    CurveRun { edges, verts, closed, length, segs }
}

/// The plan of `dividePlan(def, what, n)`: the new corners (or, for an arc or circle that is re-drawn, every corner of
/// the new curve), whether the curve is re-segmented, its length, and the curve it works on (curves only).
#[derive(Clone, Debug, PartialEq)]
pub struct DividePlan {
    pub points: Vec<P3>,
    pub resegment: bool,
    pub length: f64,
    pub curve: Option<CurveInfo>,
}

/// Where n equal parts of an edge or curve would meet, for previews and for the divide itself.
pub fn divide_plan(def: &Def, what: &DivideWhat, n: i64) -> Res<Option<DividePlan>> {
    if !(n >= 2 && n as f64 <= DIVIDE_MAX) {
        return Err(msg_with("m3d.model.divide_count", &[("max", &js::num_str(DIVIDE_MAX))]));
    }
    let nf = n as f64;
    if let DivideWhat::Edge(eid) = what {
        let Some(e) = def.edges.get(*eid) else { return Ok(None) };
        let a = def.v(e.a);
        let b = def.v(e.b);
        let points: Vec<P3> = (0..n - 1).map(|i| add(a, mul(sub(b, a), (i + 1) as f64 / nf))).collect();
        return Ok(Some(DividePlan { points, resegment: false, length: dist(a, b), curve: None }));
    }
    let DivideWhat::Curve { curve, edge } = what else { return Ok(None) };
    let Some(mut ci) = curve_info(def, curve) else { return Ok(None) };
    // one curve id can name several separate runs (push/pull gives a pulled circle's top the bottom's id): the run with
    // the edge picked (else the first) is divided, along its own length
    let picked = edge.unwrap_or_else(|| ci.edges.first().copied().unwrap_or(f64::NAN));
    let run = curve_run(def, curve, picked);
    if run.edges.len() != ci.edges.len() {
        ci = CurveInfo { edges: run.edges, verts: run.verts, closed: run.closed, length: run.length, segs: run.segs, round: false, ..ci };
    }
    // an arc or circle whose own corners nothing else uses, lying flat in its faces' planes: re-drawn with n segments
    if ci.round
        && ci.flat
        && (ci.kind == "arc" || ci.kind == "circle")
        && ci.verts.len() as f64 == ci.segs + if ci.closed { 0.0 } else { 1.0 }
    {
        let ve = vert_edges(def);
        let inner: Vec<f64> =
            if ci.closed { ci.verts.clone() } else { ci.verts.get(1..ci.verts.len().saturating_sub(1)).unwrap_or(&[]).to_vec() };
        if inner.iter().all(|&v| ve_get(&ve, v).len() == 2) {
            let p0 = def.v(ci.verts[0]);
            let p1 = def.v(ci.verts[1]);
            let center = ci.center.unwrap_or([f64::NAN; 3]);
            let nrm = ci.normal.unwrap_or([f64::NAN; 3]);
            let u = norm(sub(p0, center));
            // which way round the chain runs about the normal
            let sgn = if dot(cross(sub(p0, center), sub(p1, center)), nrm) >= 0.0 { 1.0 } else { -1.0 };
            let sweep = if ci.closed { 2.0 * core::f64::consts::PI } else { ci.sweep };
            let mut pts = arc_pts(center, mul(nrm, sgn), u, ci.radius, sweep, nf);
            if ci.closed {
                pts.pop();
            } else if let (Some(last), Some(&v)) = (pts.last_mut(), ci.verts.last()) {
                // the far end stays exactly where it was
                *last = def.v(v);
            }
            if let Some(first) = pts.first_mut() {
                *first = p0;
            }
            return Ok(Some(DividePlan { points: pts, resegment: true, length: ci.radius * sweep, curve: Some(ci) }));
        }
    }
    // any other curve: equal lengths along its segments
    let chain: Vec<f64> = if ci.closed {
        let mut v = ci.verts.clone();
        if let Some(&first) = ci.verts.first() {
            v.push(first);
        }
        v
    } else {
        ci.verts.clone()
    };
    let p: Vec<P3> = chain.iter().map(|&v| def.v(v)).collect();
    let l = ci.length;
    let mut out = Vec::new();
    let mut s0 = 0.0;
    let mut i = 0usize;
    for k in 1..n {
        let want = (k as f64 * l) / nf;
        while i + 2 < p.len() && s0 + dist(p[i], p[i + 1]) < want {
            s0 += dist(p[i], p[i + 1]);
            i += 1;
        }
        let seg = if i + 1 < p.len() { dist(p[i], p[i + 1]) } else { f64::NAN };
        let t = if js::truthy(seg) { js::min(1.0, (want - s0) / seg) } else { 0.0 };
        let q = if i + 1 < p.len() { add(p[i], mul(sub(p[i + 1], p[i]), t)) } else { [f64::NAN; 3] };
        out.push(q);
    }
    Ok(Some(DividePlan { points: out, resegment: false, length: l, curve: Some(ci) }))
}

/// What divideEdges made: the corners added and every piece, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct DivideResult {
    pub verts: Vec<f64>,
    pub edges: Vec<f64>,
}

fn on_segment(p: P3, a: P3, b: P3) -> bool {
    let u = sub(b, a);
    let l2 = dot(u, u);
    let s = if l2 != 0.0 { dot(sub(p, a), u) / l2 } else { -1.0 };
    s > 1e-12 && s < 1.0 - 1e-12 && dist(add(a, mul(u, s)), p) <= EPS
}

/// Replace a round curve's corners with `pts` (the first, and for an arc the last, are its ends), keeping its faces.
pub fn resegment_curve(def: &mut Def, ci: &CurveInfo, pts: &[P3]) -> DivideResult {
    let first = ci.edges.first().and_then(|id| def.edges.get(*id)).cloned();
    let flags = (first.as_ref().is_some_and(|e| e.soft), first.as_ref().is_some_and(|e| e.hidden));
    let keep0 = ci.verts[0];
    let keep_n = if ci.closed { keep0 } else { *ci.verts.last().unwrap() };
    let inner: IdSet = if ci.closed {
        IdSet::from_iter_ids(ci.verts.iter().copied().skip(1))
    } else {
        IdSet::from_iter_ids(ci.verts.iter().copied().skip(1).take(ci.verts.len().saturating_sub(2)))
    };
    let mut nv: Vec<f64> = vec![keep0];
    let stop = if ci.closed { pts.len() } else { pts.len().saturating_sub(1) };
    for p in pts.iter().skip(1).take(stop.saturating_sub(1)) {
        nv.push(v_add(def, *p));
    }
    if !ci.closed {
        nv.push(keep_n);
    }
    // face loops: the old run of curve corners → the new one, the same way round
    let pos: IdMap<usize> = {
        let mut m = IdMap::new();
        for (i, &v) in ci.verts.iter().enumerate() {
            m.set(v, i);
        }
        m
    };
    let fkeys: Vec<f64> = def.faces.keys().collect();
    for fid in fkeys {
        let Some(f) = def.faces.get(fid).cloned() else { continue };
        let mut changed = false;
        let mut loops = Vec::with_capacity(f.loops.len());
        for l in &f.loops {
            let touched = l.iter().any(|&v| inner.has(v) || (ci.closed && v == keep0));
            if !touched {
                loops.push(l.clone());
                continue;
            }
            let nl: Vec<f64> = if ci.closed {
                // the whole circle is this loop: start at keep0 and run the way the loop runs
                if !l.iter().all(|v| pos.has(*v)) || l.len() != ci.verts.len() {
                    l.clone()
                } else {
                    let at = l.iter().position(|&v| v == keep0).unwrap_or(0);
                    let next = l[(at + 1) % l.len()];
                    let fwd = pos.get(next) == Some(&1);
                    let mut r = nv.clone();
                    if !fwd {
                        r = vec![nv[0]];
                        r.extend(nv.iter().skip(1).rev().copied());
                    }
                    r
                }
            } else {
                let mut out: Vec<f64> = Vec::new();
                for i in 0..l.len() {
                    let v = l[i];
                    if inner.has(v) {
                        continue;
                    }
                    out.push(v);
                    let w = l[(i + 1) % l.len()];
                    if inner.has(w) {
                        // entering the arc at v: forward when v is its first corner
                        let mid: Vec<f64> = nv.iter().skip(1).take(nv.len().saturating_sub(2)).copied().collect();
                        if v == keep0 {
                            out.extend(mid);
                        } else {
                            out.extend(mid.into_iter().rev());
                        }
                    }
                }
                out
            };
            if nl != *l {
                changed = true;
            }
            loops.push(nl);
        }
        if changed && let Some(fm) = def.faces.get_mut(fid) {
            fm.loops = loops;
        }
    }
    for &id in &ci.edges {
        e_remove(def, id);
    }
    for v in inner.iter() {
        def.verts.delete(v);
    }
    let mut edges = Vec::new();
    let total = nv.len() + usize::from(ci.closed);
    for i in 0..total.saturating_sub(1) {
        let a = nv[i];
        let b = nv[(i + 1) % nv.len()];
        if let Some(id) = e_add(def, a, b, flags.0, Some(ci.id.clone()), flags.1) {
            edges.push(id);
        }
    }
    DivideResult { verts: nv.into_iter().filter(|&v| v != keep0 && v != keep_n).collect(), edges }
}

/// Divide an edge or a curve of `def` into n equal parts (0.7 MC-DIVIDE).
pub fn divide_edges(def: &mut Def, what: &DivideWhat, n: i64) -> Res<DivideResult> {
    let plan = divide_plan(def, what, n)?;
    let Some(plan) = plan else { return Err(msg("m3d.model.divide_gone")) };
    if plan.resegment {
        let ci = plan.curve.clone().unwrap_or(CurveInfo {
            id: String::new(),
            kind: String::new(),
            edges: Vec::new(),
            verts: Vec::new(),
            closed: false,
            length: 0.0,
            segs: 0.0,
            round: false,
            center: None,
            normal: None,
            radius: 0.0,
            flat: false,
            sweep: 0.0,
        });
        return Ok(resegment_curve(def, &ci, &plan.points));
    }
    let chain: Vec<f64> = match what {
        DivideWhat::Edge(eid) => match def.edges.get(*eid) {
            Some(e) => vec![e.a, e.b],
            None => return Ok(DivideResult { verts: Vec::new(), edges: Vec::new() }),
        },
        DivideWhat::Curve { .. } => {
            let ci = plan.curve.clone().unwrap_or(CurveInfo {
                id: String::new(),
                kind: String::new(),
                edges: Vec::new(),
                verts: Vec::new(),
                closed: false,
                length: 0.0,
                segs: 0.0,
                round: false,
                center: None,
                normal: None,
                radius: 0.0,
                flat: false,
                sweep: 0.0,
            });
            if ci.closed {
                let mut v = ci.verts.clone();
                if let Some(&first) = ci.verts.first() {
                    v.push(first);
                }
                v
            } else {
                ci.verts.clone()
            }
        }
    };
    if chain.is_empty() {
        return Ok(DivideResult { verts: Vec::new(), edges: Vec::new() });
    }
    // walk the chain, splitting the segment each new corner lands on (a corner already there is kept, not doubled)
    let mut made: Vec<f64> = Vec::new();
    let p: Vec<P3> = chain.iter().map(|&v| def.v(v)).collect();
    let mut seg = 0usize;
    let mut from = chain[0];
    let mut cum = vec![0.0];
    for k in 0..p.len().saturating_sub(1) {
        cum.push(cum[k] + dist(p[k], p[k + 1]));
    }
    let nf = n as f64;
    for k in 1..n {
        let want = (k as f64 * cum[cum.len() - 1]) / nf;
        while seg + 2 < p.len() && cum[seg + 1] < want - EPS {
            seg += 1;
            from = chain[seg];
        }
        if (cum[seg + 1] - want).abs() <= EPS {
            continue;
        }
        if (cum[seg] - want).abs() <= EPS {
            continue;
        }
        let span = cum[seg + 1] - cum[seg];
        let pt = add(p[seg], mul(sub(p[seg + 1], p[seg]), (want - cum[seg]) / span));
        let Some(eid) = edge_between(def, from, chain[seg + 1]) else { continue };
        let v = v_add(def, pt);
        split_edge(def, eid, v);
        made.push(v);
        from = v;
    }
    let mut all: Vec<f64> = Vec::new();
    for k in 0..chain.len().saturating_sub(1) {
        all.push(chain[k]);
        let a = def.v(chain[k]);
        let b = def.v(chain[k + 1]);
        let mut mids: Vec<f64> = made.iter().copied().filter(|&v| on_segment(def.v(v), a, b)).collect();
        js::sort_by(&mut mids, |x, y| dist(def.v(*x), a) - dist(def.v(*y), a));
        all.extend(mids);
    }
    all.push(chain[chain.len() - 1]);
    let mut edges = Vec::new();
    for k in 0..all.len().saturating_sub(1) {
        if let Some(id) = edge_between(def, all[k], all[k + 1]) {
            edges.push(id);
        }
    }
    Ok(DivideResult { verts: made, edges })
}

// ---------------------------------------------------------------------------------------------------------------
// Follow me with several faces (0.14 MW.312)

/// A face left out of `followMeMany`: its id and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Skipped {
    pub fid: f64,
    pub why: String,
}

/// What followMeMany made.
#[derive(Clone, Debug, PartialEq)]
pub struct FollowManyResult {
    pub faces: Vec<f64>,
    pub closed: bool,
    pub swept: Vec<f64>,
    pub skipped: Vec<Skipped>,
}

/// Follow me with several faces in one go: the faces are swept along the same path together, shared corners stay one
/// point on every ring, only the outline makes side walls, and each new face keeps its own face's paint.
pub fn follow_me_many(def: &mut Def, fids: &[f64], path_eids: &[f64]) -> Res<FollowManyResult> {
    let mut want: Vec<f64> = Vec::new();
    for &id in fids {
        if def.faces.has(id) && !want.contains(&id) {
            want.push(id);
        }
    }
    if want.is_empty() {
        return Err(msg("m3d.model.choose_the_face_to_sweep"));
    }
    let (verts, closed) = edge_chain(def, path_eids)?;
    let mut pp: Vec<P3> = verts.iter().map(|&v| def.v(v)).collect();
    let pts: Vec<P3> = want
        .iter()
        .flat_map(|&id| def.faces.get(id).map(|f| f.loops.iter().flatten().map(|&v| def.v(v)).collect::<Vec<_>>()).unwrap_or_default())
        .collect();
    let cen = {
        let s = pts.iter().fold([0.0, 0.0, 0.0], |acc, q| add(acc, *q));
        mul(s, 1.0 / pts.len() as f64)
    };
    if !closed {
        if let (Some(first), Some(last)) = (pp.first(), pp.last())
            && dist(*last, cen) < dist(*first, cen)
        {
            pp.reverse();
        }
    } else {
        let mut k = 0usize;
        for (i, q) in pp.iter().enumerate() {
            if dist(*q, cen) < dist(pp.get(k).copied().unwrap_or([f64::NAN; 3]), cen) {
                k = i;
            }
        }
        let kk = k.min(pp.len());
        pp.rotate_left(kk);
    }
    let pl = pp.len();
    let nseg = if closed { pl } else { pl.saturating_sub(1) };
    if nseg < 1 {
        return Err(msg("m3d.model.the_path_needs_at_least_one"));
    }
    let at = |i: usize| pp.get(i).copied().unwrap_or([f64::NAN; 3]);
    let mut dirs = Vec::new();
    for i in 0..nseg {
        let d = norm(sub(at((i + 1) % pl), at(i)));
        if !js::truthy(len(d)) {
            return Err(msg("m3d.model.the_path_has_an_edge_of"));
        }
        dirs.push(d);
    }
    let dir = |i: usize| dirs.get(i).copied().unwrap_or([f64::NAN; 3]);
    // the faces that can go: not along the path; on a closed path in the plane of the first
    let mut skipped: Vec<Skipped> = Vec::new();
    let mut ok: Vec<f64> = Vec::new();
    for &id in &want {
        let Some(f) = def.faces.get(id) else { continue };
        let np = face_normal(def, f);
        if dot(dir(0), np).abs() < 1e-3 {
            skipped.push(Skipped { fid: id, why: crate::i18n::t("m3d.model.the_face_lies_along_the_path", &[]) });
            continue;
        }
        if closed && !ok.is_empty() {
            let f0 = def.faces.get(ok[0]).cloned();
            let Some(f0) = f0 else { continue };
            let n0 = face_normal(def, &f0);
            let q0 = f0.loops.first().and_then(|l| l.first()).map_or([f64::NAN; 3], |&v| def.v(v));
            let scale = pts.iter().fold(1.0f64, |m, q| js::max(m, q[0].abs() + q[1].abs() + q[2].abs()));
            let q1 = f.loops.first().and_then(|l| l.first()).map_or([f64::NAN; 3], |&v| def.v(v));
            if dot(n0, np).abs() < 1.0 - 1e-7 || dot(n0, sub(q1, q0)).abs() > 1e-7 * scale {
                skipped.push(Skipped { fid: id, why: crate::i18n::t("fm.not_same_plane", &[]) });
                continue;
            }
        }
        ok.push(id);
    }
    if ok.is_empty() {
        return Err(match skipped.first() {
            Some(s) => crate::error::Error::Msg(s.why.clone()),
            None => msg("m3d.model.choose_the_face_to_sweep"),
        });
    }
    let f0 = def.faces.get(ok[0]).cloned();
    let Some(f0) = f0 else { return Err(msg("m3d.model.choose_the_face_to_sweep")) };
    let np = face_normal(def, &f0);
    let p0 = f0.loops.first().and_then(|l| l.first()).map_or([f64::NAN; 3], |&v| def.v(v));
    // the profile's points, once each; ring k: where each goes (ring 0 = where it is)
    let mut vids: Vec<f64> = Vec::new();
    for &id in &ok {
        if let Some(f) = def.faces.get(id) {
            for l in &f.loops {
                for &v in l {
                    if !vids.contains(&v) {
                        vids.push(v);
                    }
                }
            }
        }
    }
    let mut at_rings: Vec<IdMap<P3>> = Vec::new();
    let mut ids_rings: Vec<IdMap<f64>> = Vec::new();
    let mut at0: IdMap<P3> = IdMap::new();
    let mut id0: IdMap<f64> = IdMap::new();
    for &v in &vids {
        at0.set(v, def.v(v));
        id0.set(v, v);
    }
    at_rings.push(at0);
    ids_rings.push(id0);
    for k in 1..=nseg {
        let d = dir(k - 1);
        let (n, o);
        if closed && k == nseg {
            n = np;
            o = p0;
        } else if !closed && k == nseg {
            n = d;
            o = at(k);
        } else {
            let dn = dir(k % nseg);
            if dot(d, dn) < -0.999 {
                return Err(msg("m3d.model.the_path_turns_straight_back_on"));
            }
            n = norm(add(d, dn));
            o = at(k);
        }
        let nd = dot(n, d);
        if nd.abs() < 1e-9 {
            return Err(msg("m3d.model.the_path_turns_too_sharply_here"));
        }
        let mut here: IdMap<P3> = IdMap::new();
        let mut me: IdMap<f64> = IdMap::new();
        for &v in &vids {
            let q = at_rings[k - 1].get(v).copied().unwrap_or([f64::NAN; 3]);
            let moved = add(q, mul(d, dot(n, sub(o, q)) / nd));
            here.set(v, moved);
            let id = if closed && k == nseg { v } else { v_add(def, moved) };
            me.set(v, id);
        }
        at_rings.push(here);
        ids_rings.push(me);
    }
    // an edge two of the faces share is not on the outline: it gets no wall
    let mut uses: Vec<(EdgeKey, usize, f64, f64)> = Vec::new();
    let bump = |uses: &mut Vec<(EdgeKey, usize, f64, f64)>, a: f64, b: f64| {
        let k = key(a, b);
        match uses.iter_mut().find(|u| u.0 == k) {
            Some(u) => u.1 += 1,
            None => uses.push((k, 1, a, b)),
        }
    };
    for &id in &ok {
        if let Some(f) = def.faces.get(id) {
            for l in &f.loops {
                for j in 0..l.len() {
                    bump(&mut uses, l[j], l[(j + 1) % l.len()]);
                }
            }
        }
    }
    let count_of = |uses: &Vec<(EdgeKey, usize, f64, f64)>, a: f64, b: f64| -> usize {
        let k = key(a, b);
        uses.iter().find(|u| u.0 == k).map_or(0, |u| u.1)
    };
    let mut added: Vec<f64> = Vec::new();
    for &id in &ok {
        let Some(f) = def.faces.get(id).cloned() else { continue };
        for l in &f.loops {
            for j in 0..l.len() {
                let a = l[j];
                let b = l[(j + 1) % l.len()];
                if count_of(&uses, a, b) > 1 {
                    continue;
                }
                for k in 0..nseg {
                    let g = |ring: &IdMap<f64>, v: f64| ring.get(v).copied().unwrap_or(f64::NAN);
                    let q = [g(&ids_rings[k], a), g(&ids_rings[k], b), g(&ids_rings[k + 1], b), g(&ids_rings[k + 1], a)];
                    let mut uniq: Vec<f64> = Vec::new();
                    for x in q {
                        if !uniq.iter().any(|&y| kb(y) == kb(x)) {
                            uniq.push(x);
                        }
                    }
                    let lp = if uniq.len() == 4 { q.to_vec() } else { uniq };
                    added.push(f_add(def, vec![lp], f.color.clone(), None, false));
                }
            }
        }
    }
    let colors: Vec<Option<String>> = ok.iter().map(|&id| def.faces.get(id).and_then(|f| f.color.clone())).collect();
    if closed {
        for &id in &ok {
            def.faces.delete(id);
        }
        for (k, n, a, b) in uses.clone() {
            if n > 1 {
                let Some(e) = edge_between(def, a, b) else { continue };
                let has = added.iter().any(|fid| {
                    def.faces
                        .get(*fid)
                        .is_some_and(|f| f.loops.iter().any(|l| l.iter().enumerate().any(|(i, &v)| key(v, l[(i + 1) % l.len()]) == k)))
                });
                if !has {
                    e_remove(def, e);
                }
            }
        }
    } else {
        for (i, &id) in ok.iter().enumerate() {
            let Some(f) = def.faces.get(id).cloned() else { continue };
            let ring = &ids_rings[nseg];
            let loops: Vec<Vec<f64>> =
                f.loops.iter().map(|l| l.iter().map(|&v| ring.get(v).copied().unwrap_or(f64::NAN)).collect()).collect();
            added.push(f_add(def, loops, colors[i].clone(), None, false));
        }
    }
    let body: Vec<f64> = if closed { added.clone() } else { ok.iter().copied().chain(added.iter().copied()).collect() };
    let mut vol = 0.0;
    for &id in &body {
        let Some(bf) = def.faces.get(id) else { continue };
        for [a, b, c] in face_tris(def, bf) {
            vol += dot(def.v(a), cross(def.v(b), def.v(c))) / 6.0;
        }
    }
    if vol < 0.0 {
        reverse_faces(def, &body);
    }
    let ef = edge_faces(def);
    let mine = IdSet::from_iter_ids(added.iter().copied());
    let c25 = (25.0 * core::f64::consts::PI / 180.0).jcos();
    let mut soft = Vec::new();
    for (eid, e) in def.edges.iter() {
        let fs = ef_get(&ef, e.a, e.b);
        if let [f0, f1] = fs
            && mine.has(*f0)
            && mine.has(*f1)
            && let (Some(fa), Some(fb)) = (def.faces.get(*f0), def.faces.get(*f1))
            && dot(face_normal(def, fa), face_normal(def, fb)) > c25
        {
            soft.push(eid);
        }
    }
    for eid in soft {
        if let Some(e) = def.edges.get_mut(eid) {
            e.soft = true;
        }
    }
    Ok(FollowManyResult { faces: added, closed, swept: ok, skipped })
}

// ---------------------------------------------------------------------------------------------------------------
// Invert hidden (0.15 MW.720)

/// Counts of faces, placements and loose edges now shown / hidden.
#[derive(Clone, Debug, PartialEq)]
pub struct HideCounts {
    pub shown: f64,
    pub hidden: f64,
}

/// def's own edges, faces and placements swap shown and hidden (a group inside counts as one thing).
pub fn invert_hidden(def: &mut Def) -> Option<HideCounts> {
    if def.edges.is_empty() && def.faces.is_empty() && def.insts.is_empty() {
        return None;
    }
    let mut sides: IdMap<u8> = IdMap::new();
    let mut outline: IdSet = IdSet::new();
    let fids: Vec<f64> = def.faces.keys().collect();
    for fid in fids {
        let Some(f) = def.faces.get(fid).cloned() else { continue };
        let mut es: Vec<f64> = Vec::new();
        for l in &f.loops {
            for i in 0..l.len() {
                if let Some(id) = edge_between(def, l[i], l[(i + 1) % l.len()]) {
                    es.push(id);
                }
            }
        }
        if f.hidden && es.iter().all(|id| def.edges.get(*id).is_some_and(|e| !e.hidden)) {
            for id in &es {
                outline.add(*id);
            }
        }
        for &id in &es {
            let bit = if f.hidden { 2u8 } else { 1u8 };
            let old = sides.get(id).copied().unwrap_or(0);
            sides.set(id, old | bit);
        }
    }
    let mut n = HideCounts { shown: 0.0, hidden: 0.0 };
    let eids: Vec<f64> = def.edges.keys().collect();
    for id in eids {
        let (is_hidden, side3, in_outline) = {
            let e = match def.edges.get(id) {
                Some(e) => e,
                None => continue,
            };
            (e.hidden, sides.get(id) == Some(&3), outline.has(id))
        };
        if is_hidden || (!side3 && !in_outline) {
            if let Some(e) = def.edges.get_mut(id) {
                e.hidden = !e.hidden;
            }
        }
    }
    for (id, e) in def.edges.iter() {
        if !sides.has(id) {
            if e.hidden {
                n.hidden += 1.0;
            } else {
                n.shown += 1.0;
            }
        }
    }
    for fid in def.faces.keys().collect::<Vec<_>>() {
        if let Some(f) = def.faces.get_mut(fid) {
            f.hidden = !f.hidden;
            if f.hidden {
                n.hidden += 1.0;
            } else {
                n.shown += 1.0;
            }
        }
    }
    for iid in def.insts.keys().collect::<Vec<_>>() {
        if let Some(i) = def.insts.get_mut(iid) {
            i.hidden = !i.hidden;
            if i.hidden {
                n.hidden += 1.0;
            } else {
                n.shown += 1.0;
            }
        }
    }
    Some(n)
}

// ---------------------------------------------------------------------------------------------------------------
// Whole-object colour scope (owner 2026-12-12)

/// The definition ids that will change when placing `iids` in `def` with a whole-object colour.
pub fn whole_scope(model: &Model, def: &Def, iids: &[f64]) -> Vec<String> {
    let counts = model.instance_counts();
    let mut out: Vec<String> = Vec::new();
    for &iid in iids {
        let Some(inst) = def.insts.get(iid) else { continue };
        let Some(d) = model.defs.get(&inst.def) else { continue };
        if (counts.get(&d.id).copied().unwrap_or(0.0)) <= 1.0 && d.faces.values().any(|f| f.color.is_some()) && !out.contains(&d.id) {
            out.push(d.id.clone());
        }
    }
    out
}

/// Drop the faces' own colours in the definitions `whole_scope` named.
pub fn clear_own_colors(model: &mut Model, ids: &[String]) {
    for id in ids {
        if let Some(d) = model.defs.get_mut(id.as_str()) {
            let fids: Vec<f64> = d.faces.keys().collect();
            let _ = paint_faces(d, &fids, None);
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Definition fields from 0.14–0.16 (group mods, mesh maps; the page's hooks are not installed in the kernel)

use serde_json::Value;

/// `isStacked(d)`: a group or component carrying a modifier stack (`def.mods = {src, ops}`); a mesh's `mods` is an
/// array (not modelled here).
pub fn is_stacked(d: &Def) -> bool {
    d.mods.is_some()
}

/// `groupModsOf(m)`: the shape kept for `def.mods`, or None; `src` is `d<1..16 digits>`, `ops` at most 32.
pub fn group_mods_of(m: &Value) -> Option<GroupMods> {
    let o = m.as_object()?;
    let src = o.get("src").and_then(Value::as_str)?;
    let valid = src.strip_prefix('d').is_some_and(|n| (1..=16).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()));
    if !valid {
        return None;
    }
    let ops = o.get("ops")?.as_array()?;
    if ops.len() > 32 {
        return None;
    }
    Some(GroupMods { src: src.to_string(), ops: ops.clone() })
}

/// `modsOf(j)`: a mesh definition's modifier list. The page's `clean` hook vets it; the kernel has no hook, so this
/// is empty exactly as the JS is when no hook is installed.
pub fn mods_of(j: &Value) -> Vec<Value> {
    let _ = j.get("mods");
    Vec::new()
}

/// `growOf(j)`: a mesh's grow mark. The page's `cleanGrow` hook vets it; with no hook the JS returns null.
pub fn grow_of(j: &Value) -> Option<Value> {
    let _ = j.get("grow");
    None
}

/// 0.14 MW.596: the baked maps a mesh carries: {normal?, occlusion?, set: 'uv.1'} (the last when baked into the second
/// UV set and at least one map is kept).
#[derive(Clone, Debug, PartialEq)]
pub struct Maps {
    pub normal: Option<String>,
    pub occlusion: Option<String>,
    pub set: Option<String>,
}

/// `mapsOf(j)`: the baked maps of a mesh definition, keys checked; None when none is kept.
pub fn maps_of(j: &Value) -> Option<Maps> {
    let m = j.get("maps");
    let valid = |s: &str| (1..=24).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    let mut normal = None;
    let mut occlusion = None;
    if let Some(m) = m.filter(|m| m.is_object() || m.is_array()) {
        normal = m.get("normal").and_then(Value::as_str).filter(|s| valid(s)).map(str::to_string);
        occlusion = m.get("occlusion").and_then(Value::as_str).filter(|s| valid(s)).map(str::to_string);
    }
    let has = normal.is_some() || occlusion.is_some();
    let set = if has && m.and_then(|m| m.get("set")).and_then(Value::as_str) == Some("uv.1") { Some("uv.1".to_string()) } else { None };
    if has { Some(Maps { normal, occlusion, set }) } else { None }
}
