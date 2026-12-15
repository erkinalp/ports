//! thin-region.js — offsetting a sketch's outlines (0.14 MW.168; DOM-free).
//!
//! Ported here: [`chains_of`] (the sketch's non-construction curves as chains walked end to end),
//! [`reverse_chain`], [`chords`], [`chain_points`], [`signed_area`], [`point_in`], [`straight_corners`],
//! [`offset_chain`] (mitred offset; [`Refuse`] when it folds, vanishes or has a spline corner), [`polys_touch`],
//! [`offset_holds`], [`thin_sketch`] (the Thin wall sketch) and [`thin_feature`]. [`chains_of`] includes the letters of
//! `sk.texts` through [`crate::sketch_text::all_text_loops`] when `text` is true (FP14.partcraft.32); [`thin_sketch`]
//! refuses a sketch with text exactly as the JS does.

use std::collections::HashSet;

use serde_json::Value;

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use crate::sketch::{self as s, Ent};
use crate::sketch_intersect as si;
use crate::spline::{self as sp, P2};

const TAU: f64 = 2.0 * core::f64::consts::PI;
/// mm, the same as the sketch's Offset tool asks of its fitted spline.
const SPLINE_TOL: f64 = 1e-4;
const CHECK_SEGS: f64 = 64.0;

fn wrap(x: f64) -> f64 {
    x - TAU * (x / TAU).floor()
}
fn dist(p: P2, q: P2) -> f64 {
    js::hypot2(p[0] - q[0], p[1] - q[1])
}
/// `Math.sign` (0 and NaN stay; -0 → -0).
fn js_sign(x: f64) -> f64 {
    if x > 0.0 {
        1.0
    } else if x < 0.0 {
        -1.0
    } else {
        x
    }
}

/// Why an offset could not be made: it folds or vanishes (`Fold`), or a spline meets another curve at a sharp corner
/// (`SplineCorner`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refuse {
    Fold,
    SplineCorner,
}

/// One curve in the direction a chain is walked (`line` / `arc` / `circle` / `spline` / `poly`).
#[derive(Clone, Debug, Default)]
pub struct Seg {
    pub id: String,
    pub ty: String,
    pub a: P2,
    pub b: P2,
    pub c: Option<P2>,
    pub r: Option<f64>,
    pub ccw: bool,
    pub bs: Option<sp::Curve>,
    pub q: Vec<P2>,
    pub pts: Vec<P2>,
    pub closed: bool,
    pub looped: bool,
    pub a0: Option<f64>,
    pub a1: Option<f64>,
    pub keep: bool,
    /// The end nodes while a sketch's open curves are chained (`chainsOf`); not kept afterwards.
    pub n0: usize,
    pub n1: usize,
}

impl Seg {
    fn simple(id: String, ty: &str, a: P2, b: P2) -> Seg {
        Seg { id, ty: ty.to_string(), a, b, ..Seg::default() }
    }
    pub fn c(&self) -> P2 {
        self.c.unwrap_or([f64::NAN, f64::NAN])
    }
    pub fn r(&self) -> f64 {
        self.r.unwrap_or(f64::NAN)
    }
}

/// A curve or a chain of them: `closed` has no free ends.
#[derive(Clone, Debug)]
pub struct Chain {
    pub closed: bool,
    pub segs: Vec<Seg>,
}

/// A wall loop: its segments and its points at `CHECK_SEGS` chords per circle (the checks and the overlap test).
#[derive(Clone, Debug)]
pub struct WallLoop {
    pub closed: bool,
    pub segs: Vec<Seg>,
    pub pts: Vec<P2>,
}

fn reverse_seg(seg: &Seg) -> Seg {
    let mut o = seg.clone();
    if seg.ty == "circle" {
        o.ccw = !seg.ccw;
        return o;
    }
    o.a = seg.b;
    o.b = seg.a;
    if seg.ty == "arc" {
        o.ccw = !seg.ccw;
    }
    if let Some(bs) = &seg.bs {
        o.bs = Some(sp::reverse(bs));
    }
    o
}

/// `reverseChain(chain)`.
pub fn reverse_chain(chain: &Chain) -> Chain {
    Chain { closed: chain.closed, segs: chain.segs.iter().rev().map(reverse_seg).collect() }
}

struct Node {
    p: P2,
    ends: Vec<usize>,
}

/// `chainsOf(sk, { text })`: the sketch's non-construction curves as chains walked end to end; Err is its `{error}`.
pub fn chains_of(sk: &Value, text: bool) -> Result<Vec<Chain>, String> {
    let tol = 1e-6 * js::max(1.0, s::extent(sk));
    let mut chains: Vec<Chain> = Vec::new();
    let mut open: Vec<Seg> = Vec::new();
    for e in s::entities(sk) {
        let ent = Ent::E(e);
        if ent.construction() || ent.ty() == "point" {
            continue;
        }
        match ent.ty() {
            "circle" => {
                let r = ent.num("r");
                if !(r > tol) {
                    return Err(t("model.sketch.circle_no_size", &[]));
                }
                chains.push(Chain {
                    closed: true,
                    segs: vec![Seg {
                        id: ent.id().to_string(),
                        ty: "circle".into(),
                        a: [f64::NAN, f64::NAN],
                        b: [f64::NAN, f64::NAN],
                        c: Some(s::pxy(sk, ent.str("c"))),
                        r: Some(r),
                        ccw: true,
                        ..Seg::default()
                    }],
                });
            }
            "line" => {
                let a = s::pxy(sk, ent.str("p1"));
                let b = s::pxy(sk, ent.str("p2"));
                if dist(a, b) <= tol {
                    return Err(t("model.sketch.line_no_length", &[]));
                }
                open.push(Seg::simple(ent.id().to_string(), "line", a, b));
            }
            "arc" => {
                let (c, r, a0, sweep) = s::arc_angles(sk, &ent);
                let at = |x: f64| [c[0] + r * js::cos(x), c[1] + r * js::sin(x)];
                open.push(Seg {
                    id: ent.id().to_string(),
                    ty: "arc".into(),
                    a: at(a0),
                    b: at(a0 + sweep),
                    c: Some(c),
                    r: Some(r),
                    ccw: true,
                    ..Seg::default()
                });
            }
            "spline" | "ellipse" | "conic" => {
                let bs = s::spline_curve(sk, &ent)?;
                let pts = sp::tessellate(&bs, 4);
                let a = pts.first().copied().unwrap_or([f64::NAN, f64::NAN]);
                let b = pts.last().copied().unwrap_or(a);
                let closed_e = jv::truthy(ent.val("closed")) || bs.periodic || (ent.ty() == "ellipse" && !jv::truthy(ent.val("s")));
                let mut seg = Seg { id: ent.id().to_string(), ty: "spline".into(), a, b, bs: Some(bs), ..Seg::default() };
                if closed_e {
                    seg.looped = true;
                    chains.push(Chain { closed: true, segs: vec![seg] });
                } else {
                    open.push(seg);
                }
            }
            _ => {}
        }
    }
    if text {
        for tl in crate::sketch_text::all_text_loops(sk) {
            let mut ls: Vec<Seg> = Vec::new();
            let n = tl.points.len();
            for i in 0..n {
                let a = tl.points[i];
                let b = tl.points[(i + 1) % n];
                if dist(a, b) > tol {
                    ls.push(Seg::simple(format!("{}.{}.{}", tl.id, tl.n, i), "line", a, b));
                }
            }
            if ls.len() >= 3 {
                chains.push(Chain { closed: true, segs: ls });
            }
        }
    }
    let mut nodes: Vec<Node> = Vec::new();
    fn node_of(p: P2, nodes: &mut Vec<Node>, tol: f64) -> usize {
        for (i, n) in nodes.iter().enumerate() {
            if dist(n.p, p) <= tol * 10.0 {
                return i;
            }
        }
        nodes.push(Node { p, ends: Vec::new() });
        nodes.len() - 1
    }
    for i in 0..open.len() {
        let a = open[i].a;
        let b = open[i].b;
        open[i].n0 = node_of(a, &mut nodes, tol);
        open[i].n1 = node_of(b, &mut nodes, tol);
        let (n0, n1) = (open[i].n0, open[i].n1);
        if let Some(n) = nodes.get_mut(n0) {
            n.ends.push(i);
        }
        if let Some(n) = nodes.get_mut(n1) {
            n.ends.push(i);
        }
    }
    for n in &nodes {
        if n.ends.len() > 2 {
            let x = js::fixed_num(n.p[0], 3);
            let y = js::fixed_num(n.p[1], 3);
            return Err(t("model.sketch.profile_branches", &[("x", F::N(x)), ("y", F::N(y))]));
        }
    }
    let mut used: HashSet<usize> = HashSet::new();
    let walk = |s0: usize, from0: usize, open: &[Seg], nodes: &[Node], used: &mut HashSet<usize>| -> Chain {
        let mut segs: Vec<Seg> = Vec::new();
        let mut cur: Option<usize> = Some(s0);
        let mut from = from0;
        while let Some(si) = cur {
            if used.contains(&si) {
                break;
            }
            used.insert(si);
            let seg = &open[si];
            let fwd = seg.n0 == from;
            let to = if fwd { seg.n1 } else { seg.n0 };
            let mut out = if fwd { seg.clone() } else { reverse_seg(seg) };
            out.a = nodes[from].p;
            out.b = nodes[to].p;
            segs.push(out);
            cur = nodes[to].ends.iter().find(|&&q| q != si && !used.contains(&q)).copied();
            from = to;
        }
        Chain { closed: from == from0, segs }
    };
    for si in 0..open.len() {
        if used.contains(&si) {
            continue;
        }
        if nodes[open[si].n0].ends.len() == 1 {
            let n0 = open[si].n0;
            chains.push(walk(si, n0, &open, &nodes, &mut used));
        } else if nodes[open[si].n1].ends.len() == 1 {
            let n1 = open[si].n1;
            chains.push(walk(si, n1, &open, &nodes, &mut used));
        }
    }
    for si in 0..open.len() {
        if !used.contains(&si) {
            let n0 = open[si].n0;
            chains.push(walk(si, n0, &open, &nodes, &mut used));
        }
    }
    Ok(chains)
}

fn arc_sweep(seg: &Seg) -> f64 {
    let c = seg.c();
    let a0 = js::atan2(seg.a[1] - c[1], seg.a[0] - c[0]);
    let a1 = js::atan2(seg.b[1] - c[1], seg.b[0] - c[0]);
    let w = wrap(if seg.ccw { a1 - a0 } else { a0 - a1 });
    if w == 0.0 || w.is_nan() { TAU } else { w }
}

fn to_len(x: f64) -> usize {
    if !(x > 0.0) {
        0
    } else if x >= 1e15 {
        usize::MAX
    } else {
        x.floor() as usize
    }
}

/// How many chords a segment is drawn with at `seg_full` chords per full circle.
pub fn chords(seg: &Seg, seg_full: f64) -> usize {
    match seg.ty.as_str() {
        "line" => 1,
        "circle" => to_len(seg_full),
        "arc" => to_len(js::max(1.0, (arc_sweep(seg) / TAU * seg_full - 1e-9).ceil())),
        _ => to_len(js::max(4.0, (seg_full / 8.0).ceil())),
    }
}

fn fit_curve(seg: &Seg) -> sp::Curve {
    sp::interp_fit(&seg.q, seg.closed, seg.a0, seg.a1).unwrap_or_default()
}

fn seg_points(seg: &Seg, n: usize) -> Vec<P2> {
    match seg.ty.as_str() {
        "line" => vec![seg.a],
        "poly" => {
            let take = seg.pts.len().saturating_sub(1);
            seg.pts.iter().take(take).copied().collect()
        }
        "spline" => {
            let c = seg.bs.clone().unwrap_or_else(|| fit_curve(seg));
            let mut v = sp::tessellate(&c, n);
            v.pop();
            v
        }
        _ => {
            let sg = if seg.ccw { 1.0 } else { -1.0 };
            let c = seg.c();
            let r = seg.r();
            let a0 = if seg.ty == "circle" { 0.0 } else { js::atan2(seg.a[1] - c[1], seg.a[0] - c[0]) };
            let sweep = if seg.ty == "circle" { TAU } else { arc_sweep(seg) };
            let nf = js::f(n);
            (0..n)
                .map(|i| {
                    let x = a0 + sg * sweep * js::f(i) / nf;
                    [c[0] + r * js::cos(x), c[1] + r * js::sin(x)]
                })
                .collect()
        }
    }
}

/// A chain as points; `counts` (one per segment) keeps two offsets of one chain point for point. An open chain keeps
/// its last point.
pub fn chain_points(chain: &Chain, counts: &[usize]) -> Vec<P2> {
    let mut out: Vec<P2> = Vec::new();
    for (i, seg) in chain.segs.iter().enumerate() {
        out.extend(seg_points(seg, counts.get(i).copied().unwrap_or(0)));
    }
    if !chain.closed
        && let Some(last) = chain.segs.last()
    {
        out.push(last.b);
    }
    out
}

/// `chordsOf(chain, segFull)`.
pub fn chords_of(chain: &Chain, seg_full: f64) -> Vec<usize> {
    chain.segs.iter().map(|x| chords(x, seg_full)).collect()
}

/// A closed polyline's signed area (counter-clockwise positive).
pub fn signed_area(poly: &[P2]) -> f64 {
    let mut s = 0.0;
    let mut j = poly.len().saturating_sub(1);
    for i in 0..poly.len() {
        let a = poly.get(j).copied().unwrap_or([f64::NAN, f64::NAN]);
        let b = poly.get(i).copied().unwrap_or([f64::NAN, f64::NAN]);
        s += a[0] * b[1] - b[0] * a[1];
        j = i;
    }
    s / 2.0
}

/// `pointIn(poly, p)`: even-odd.
pub fn point_in(poly: &[P2], p: P2) -> bool {
    let mut c = false;
    let mut j = poly.len().saturating_sub(1);
    for i in 0..poly.len() {
        let a = poly.get(i).copied().unwrap_or([f64::NAN, f64::NAN]);
        let b = poly.get(j).copied().unwrap_or([f64::NAN, f64::NAN]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}

fn tangent(seg: &Seg, end: bool) -> P2 {
    match seg.ty.as_str() {
        "line" => {
            let l = dist(seg.a, seg.b);
            [(seg.b[0] - seg.a[0]) / l, (seg.b[1] - seg.a[1]) / l]
        }
        "arc" | "circle" => {
            let p = if end { seg.b } else { seg.a };
            let sg = if seg.ccw { 1.0 } else { -1.0 };
            let c = seg.c();
            let r = seg.r();
            [-sg * (p[1] - c[1]) / r, sg * (p[0] - c[0]) / r]
        }
        _ => {
            let bs = seg.bs.clone().unwrap_or_else(|| fit_curve(seg));
            let spans = sp::spans(&bs);
            let u = if end { spans.last().map(|x| x[1]).unwrap_or(f64::NAN) } else { spans.first().map(|x| x[0]).unwrap_or(f64::NAN) };
            let d = sp::derivs_at(&bs, u, 1).get(1).copied().unwrap_or([f64::NAN, f64::NAN]);
            let l = js::hypot2(d[0], d[1]);
            let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
            [d[0] / l, d[1] / l]
        }
    }
}

/// Does every corner of the chain offset along straight lines (line meets line, or the two pieces are tangent)?
pub fn straight_corners(chain: &Chain) -> bool {
    let n = chain.segs.len();
    let count = if chain.closed { n } else { n.saturating_sub(1) };
    for i in 0..count {
        let a = &chain.segs[i];
        let b = &chain.segs[(i + 1) % n];
        if n == 1 && (a.ty == "circle" || a.ty == "spline") {
            return true;
        }
        if a.ty == "line" && b.ty == "line" {
            continue;
        }
        let u = tangent(a, true);
        let v = tangent(b, false);
        if (u[0] * v[1] - u[1] * v[0]).abs() > 1e-7 || u[0] * v[0] + u[1] * v[1] < 0.0 {
            return false;
        }
    }
    true
}

fn offset_spline(seg: &Seg, d: f64, points: usize) -> Result<Seg, Refuse> {
    let bs = seg.bs.clone().unwrap_or_else(|| fit_curve(seg));
    if points > 0 {
        let spans = sp::spans(&bs);
        let mut out: Vec<P2> = Vec::new();
        let put = |u: f64, out: &mut Vec<P2>| -> Result<(), Refuse> {
            let dd = sp::derivs_at(&bs, u, 1);
            let p = dd.first().copied().unwrap_or([f64::NAN, f64::NAN]);
            let v = dd.get(1).copied().unwrap_or([f64::NAN, f64::NAN]);
            let l = js::hypot2(v[0], v[1]);
            if !(l > 0.0) {
                return Err(Refuse::Fold);
            }
            out.push([p[0] - d * v[1] / l, p[1] + d * v[0] / l]);
            Ok(())
        };
        for [u0, u1] in &spans {
            let denom = js::f(points);
            for i in 0..points {
                put(u0 + (u1 - u0) * js::f(i) / denom, &mut out)?;
            }
        }
        if let Some(last) = spans.last() {
            put(last[1], &mut out)?;
        }
        let a = out.first().copied().unwrap_or([f64::NAN, f64::NAN]);
        let b = out.last().copied().unwrap_or(a);
        return Ok(Seg { id: seg.id.clone(), ty: "poly".into(), a, b, pts: out, ..Seg::default() });
    }
    let f = sp::offset_fit(&bs, d, SPLINE_TOL).map_err(|_| Refuse::Fold)?;
    let n = f.q.len();
    let q: Vec<P2> = if seg.looped && n > 0 && dist(f.q[0], f.q[n - 1]) <= 1e-9 * js::max_of([1.0, f.q[0][0].abs(), f.q[0][1].abs()]) {
        f.q[..n - 1].to_vec()
    } else {
        f.q.clone()
    };
    let q0 = q.first().copied().unwrap_or([f64::NAN, f64::NAN]);
    let ql = q.last().copied().unwrap_or(q0);
    Ok(Seg {
        id: seg.id.clone(),
        ty: "spline".into(),
        q,
        closed: seg.looped,
        looped: seg.looped,
        a: q0,
        b: if seg.looped { q0 } else { ql },
        a0: if seg.looped { None } else { f.a0.filter(|x| x.is_finite()) },
        a1: if seg.looped { None } else { f.a1.filter(|x| x.is_finite()) },
        ..Seg::default()
    })
}

/// The chain offset by `d` to its left, corners carried on to meet (mitred). `spline_points`: chords per knot span
/// (spline pieces come back as polylines).
pub fn offset_chain(chain: &Chain, d: f64, spline_points: usize) -> Result<Chain, Refuse> {
    let size = chain.segs.iter().fold(1.0f64, |a, x| js::max(a, if x.c.is_some() { x.r() } else { dist(x.a, x.b) }));
    let tol = 1e-7 * size;
    let mut out: Vec<Seg> = Vec::new();
    for seg in &chain.segs {
        match seg.ty.as_str() {
            "line" => {
                let l = dist(seg.a, seg.b);
                let n = [-(seg.b[1] - seg.a[1]) / l, (seg.b[0] - seg.a[0]) / l];
                out.push(Seg {
                    id: seg.id.clone(),
                    ty: "line".into(),
                    a: [seg.a[0] + d * n[0], seg.a[1] + d * n[1]],
                    b: [seg.b[0] + d * n[0], seg.b[1] + d * n[1]],
                    ..Seg::default()
                });
            }
            "circle" | "arc" => {
                let r = if seg.ccw { seg.r() - d } else { seg.r() + d };
                if !(r > tol) {
                    return Err(Refuse::Fold);
                }
                if seg.ty == "circle" {
                    out.push(Seg { id: seg.id.clone(), ty: "circle".into(), c: seg.c, r: Some(r), ccw: seg.ccw, ..Seg::default() });
                } else {
                    let c = seg.c();
                    let to = |p: P2| [c[0] + (p[0] - c[0]) * r / seg.r(), c[1] + (p[1] - c[1]) * r / seg.r()];
                    out.push(Seg {
                        id: seg.id.clone(),
                        ty: "arc".into(),
                        c: seg.c,
                        r: Some(r),
                        ccw: seg.ccw,
                        a: to(seg.a),
                        b: to(seg.b),
                        ..Seg::default()
                    });
                }
            }
            _ => out.push(offset_spline(seg, d, spline_points)?),
        }
    }
    let n = out.len();
    let lone = n == 1 && (chain.segs[0].ty == "circle" || (chain.segs[0].ty == "spline" && chain.closed));
    let full = |x: &Seg| -> si::Curve {
        if x.ty == "line" {
            si::Curve::Line { id: String::new(), a: x.a, b: x.b }
        } else {
            si::Curve::Circle { id: String::new(), c: x.c(), r: x.r() }
        }
    };
    if !lone {
        let count = if chain.closed { n } else { n.saturating_sub(1) };
        for i in 0..count {
            let j = (i + 1) % n;
            let a_b = out[i].b;
            let b_a = out[j].a;
            let gap = dist(a_b, b_a);
            let curved = |x: &Seg| x.ty == "spline" || x.ty == "poly";
            let threshold = if curved(&out[i]) || curved(&out[j]) { 1e-3 * js::max(1.0, d.abs()) } else { tol };
            if gap <= threshold {
                out[j].a = a_b;
                if out[j].ty == "poly"
                    && let Some(first) = out[j].pts.first_mut()
                {
                    *first = a_b;
                }
                if let Some(first) = out[j].q.first_mut() {
                    *first = a_b;
                }
                continue;
            }
            if curved(&out[i]) || curved(&out[j]) {
                return Err(Refuse::SplineCorner);
            }
            let mid = [(a_b[0] + b_a[0]) / 2.0, (a_b[1] + b_a[1]) / 2.0];
            let xs = si::intersect(&full(&out[i]), &full(&out[j]), true, true);
            if xs.is_empty() {
                return Err(Refuse::Fold);
            }
            let mut best = xs[0].p;
            let mut bestd = dist(best, mid);
            for x in xs.iter().skip(1) {
                let dd = dist(x.p, mid);
                if dd < bestd {
                    best = x.p;
                    bestd = dd;
                }
            }
            out[i].b = best;
            out[j].a = best;
        }
    }
    for (i, x) in out.iter().enumerate() {
        let s = &chain.segs[i];
        if x.ty == "line" {
            let dot = (x.b[0] - x.a[0]) * (s.b[0] - s.a[0]) + (x.b[1] - x.a[1]) * (s.b[1] - s.a[1]);
            if !(dot > 0.0) {
                return Err(Refuse::Fold);
            }
        }
        if x.ty == "arc" {
            let sw = arc_sweep(x);
            if (sw - arc_sweep(s)).abs() > core::f64::consts::PI || sw < 1e-9 {
                return Err(Refuse::Fold);
            }
        }
    }
    Ok(Chain { closed: chain.closed, segs: out })
}

/// Distance from `p` to the segment `a`–`b`.
fn to_segment(p: P2, a: P2, b: P2) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l2 = dx * dx + dy * dy;
    let u = if l2 > 0.0 { js::max(0.0, js::min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2)) } else { 0.0 };
    js::hypot2(p[0] - a[0] - u * dx, p[1] - a[1] - u * dy)
}

struct Edge {
    a: P2,
    b: P2,
    k: usize,
    i: usize,
    n: usize,
    lo: f64,
    hi: f64,
    yl: f64,
    yh: f64,
}

fn side(a: P2, b: P2, p: P2) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}

/// Do two of the closed polylines' edges cross or touch (edges that share a corner excepted)?
pub fn polys_touch(polys: &[Vec<P2>]) -> bool {
    let mut edges: Vec<Edge> = Vec::new();
    let mut size = 1.0f64;
    for (k, p) in polys.iter().enumerate() {
        let len = p.len();
        for i in 0..len {
            let a = p[i];
            let b = p.get((i + 1) % len).copied().unwrap_or(a);
            size = js::max_of([size, a[0].abs(), a[1].abs()]);
            edges.push(Edge {
                a,
                b,
                k,
                i,
                n: len,
                lo: js::min(a[0], b[0]),
                hi: js::max(a[0], b[0]),
                yl: js::min(a[1], b[1]),
                yh: js::max(a[1], b[1]),
            });
        }
    }
    let eps = 1e-9 * size;
    edges.sort_by(|x, y| x.lo.partial_cmp(&y.lo).unwrap_or(std::cmp::Ordering::Equal));
    for m in 0..edges.len() {
        let x = &edges[m];
        for q in (m + 1)..edges.len() {
            let y = &edges[q];
            if y.lo > x.hi + eps {
                break;
            }
            if y.yl > x.yh + eps || y.yh < x.yl - eps {
                continue;
            }
            if x.k == y.k {
                let gap = (x.i as i64 - y.i as i64).abs();
                if gap == 1 || gap == x.n as i64 - 1 || gap == 0 {
                    continue;
                }
            }
            if side(x.a, x.b, y.a) * side(x.a, x.b, y.b) < 0.0 && side(y.a, y.b, x.a) * side(y.a, y.b, x.b) < 0.0 {
                return true;
            }
            if to_segment(y.a, x.a, x.b) <= eps
                || to_segment(y.b, x.a, x.b) <= eps
                || to_segment(x.a, y.a, y.b) <= eps
                || to_segment(x.b, y.a, y.b) <= eps
            {
                return true;
            }
        }
    }
    false
}

/// Every point of an offset by `d` lies at least `|d|` from the chain it came from; a fold brings one closer.
pub fn offset_holds(chain: &Chain, points: &[P2], d: f64, seg_full: f64) -> bool {
    let fine: Vec<usize> = chain.segs.iter().map(|x| if x.ty == "line" { 1 } else { 4usize.saturating_mul(chords(x, seg_full)) }).collect();
    let base = chain_points(chain, &fine);
    let edges = if chain.closed { base.len() } else { base.len().saturating_sub(1) };
    let mut slack = 1e-7 * js::max_of(core::iter::once(js::max(1.0, d.abs())).chain(base.iter().map(|p| js::max(p[0].abs(), p[1].abs()))));
    for (i, x) in chain.segs.iter().enumerate() {
        if x.c.is_some() {
            let fi = fine.get(i).copied().unwrap_or(0) as f64;
            let frac = if x.ty == "circle" { 1.0 } else { arc_sweep(x) / TAU };
            slack = js::max(slack, 2.0 * x.r() * (1.0 - js::cos(core::f64::consts::PI * frac / fi)));
        }
    }
    if chain.segs.iter().any(|x| x.ty == "spline") {
        slack = js::max(slack, 0.02 * d.abs() + 1e-3);
    }
    let need = d.abs() - slack;
    if !(need > 0.0) {
        return true;
    }
    for p in points {
        for i in 0..edges {
            let a = base.get(i).copied().unwrap_or([f64::NAN, f64::NAN]);
            let b = base.get((i + 1) % base.len().max(1)).copied().unwrap_or([f64::NAN, f64::NAN]);
            if to_segment(*p, a, b) < need {
                return false;
            }
        }
    }
    true
}

fn wall_of(chain: &Chain, thin: &Value) -> Result<Vec<WallLoop>, Refuse> {
    let t = jv::n(thin, "t");
    let side = jv::s(thin, "side");
    let counts = chords_of(chain, CHECK_SEGS);
    let base = chain_points(chain, &counts);
    let area = signed_area(&base);
    let size = base.iter().fold(1.0f64, |a, p| js::max(a, js::max(p[0].abs(), p[1].abs())));
    let left = if chain.closed {
        if area > 0.0 { 1.0 } else { -1.0 }
    } else if area < -1e-9 * size * size {
        -1.0
    } else {
        1.0
    };
    let offs: Vec<(f64, &str)> = if side == "mid" {
        vec![(left * t / 2.0, "_a"), (-left * t / 2.0, "_b")]
    } else {
        vec![((if side == "in" { left } else { -left }) * t, "_t")]
    };
    let mut sides: Vec<(bool, Vec<Seg>, Vec<P2>)> = Vec::new();
    for &(d, tag) in &offs {
        let off = offset_chain(chain, d, 0)?;
        let pts = chain_points(&off, &chords_of(&off, CHECK_SEGS));
        if chain.closed && js_sign(signed_area(&pts)) != js_sign(area) {
            return Err(Refuse::Fold);
        }
        if !offset_holds(chain, &pts, d, CHECK_SEGS) {
            return Err(Refuse::Fold);
        }
        let segs = off
            .segs
            .iter()
            .map(|x| {
                let mut c = x.clone();
                c.id = format!("{}{}", x.id, tag);
                c
            })
            .collect();
        sides.push((off.closed, segs, pts));
    }
    if side != "mid" {
        let kept = chain
            .segs
            .iter()
            .map(|x| {
                let mut c = x.clone();
                c.keep = true;
                c
            })
            .collect();
        sides.insert(0, (chain.closed, kept, base));
    }
    let (a_closed, a_segs, a_pts) = sides[0].clone();
    let (b_closed, b_segs, b_pts) = sides[1].clone();
    if chain.closed {
        if polys_touch(&[a_pts.clone(), b_pts.clone()]) {
            return Err(Refuse::Fold);
        }
        return Ok(vec![WallLoop { closed: a_closed, segs: a_segs, pts: a_pts }, WallLoop { closed: b_closed, segs: b_segs, pts: b_pts }]);
    }
    let first = chain.segs.first().map(|x| x.id.clone()).unwrap_or_default();
    let last = chain.segs.last().map(|x| x.id.clone()).unwrap_or_default();
    let a0 = a_segs.first().map(|x| x.a).unwrap_or([f64::NAN, f64::NAN]);
    let a1 = a_segs.last().map(|x| x.b).unwrap_or([f64::NAN, f64::NAN]);
    let b0 = b_segs.first().map(|x| x.a).unwrap_or([f64::NAN, f64::NAN]);
    let b1 = b_segs.last().map(|x| x.b).unwrap_or([f64::NAN, f64::NAN]);
    let back = reverse_chain(&Chain { closed: b_closed, segs: b_segs.clone() }).segs;
    let mut segs = a_segs;
    segs.push(Seg::simple(format!("{last}_c1"), "line", a1, b1));
    segs.extend(back);
    segs.push(Seg::simple(format!("{first}_c0"), "line", b0, a0));
    let mut pts = a_pts;
    let mut rev_b = b_pts;
    rev_b.reverse();
    pts.extend(rev_b);
    if polys_touch(&[pts.clone()]) {
        return Err(Refuse::Fold);
    }
    Ok(vec![WallLoop { closed: true, segs, pts }])
}

fn build(sk: &Value, walls: &[Vec<WallLoop>]) -> Value {
    let mut kept: HashSet<String> = HashSet::new();
    for wall in walls {
        for lp in wall {
            for seg in &lp.segs {
                if seg.keep {
                    kept.insert(seg.id.clone());
                }
            }
        }
    }
    let mut entities: Vec<Value> = s::entities(sk)
        .iter()
        .filter(|e| jv::is_str(e.get("type"), "point") || jv::truthy(e.get("construction")) || kept.contains(jv::s(e, "id")))
        .cloned()
        .collect();
    let mut n = 0usize;
    let point = |p: P2, entities: &mut Vec<Value>, n: &mut usize| -> String {
        *n += 1;
        let id = format!("tp{n}");
        entities.push(jv::obj(vec![("id", id.clone().into()), ("type", "point".into()), ("x", jv::num(p[0])), ("y", jv::num(p[1]))]));
        id
    };
    for wall in walls {
        for lp in wall {
            for seg in &lp.segs {
                if seg.keep {
                    continue;
                }
                match seg.ty.as_str() {
                    "line" => {
                        let p1 = point(seg.a, &mut entities, &mut n);
                        let p2 = point(seg.b, &mut entities, &mut n);
                        entities.push(jv::obj(vec![
                            ("id", seg.id.clone().into()),
                            ("type", "line".into()),
                            ("p1", p1.into()),
                            ("p2", p2.into()),
                        ]));
                    }
                    "circle" => {
                        let c = point(seg.c(), &mut entities, &mut n);
                        entities.push(jv::obj(vec![
                            ("id", seg.id.clone().into()),
                            ("type", "circle".into()),
                            ("c", c.into()),
                            ("r", jv::num(seg.r())),
                        ]));
                    }
                    "arc" => {
                        let c = point(seg.c(), &mut entities, &mut n);
                        let (sp, ep) = if seg.ccw { (seg.a, seg.b) } else { (seg.b, seg.a) };
                        let sid = point(sp, &mut entities, &mut n);
                        let eid = point(ep, &mut entities, &mut n);
                        entities.push(jv::obj(vec![
                            ("id", seg.id.clone().into()),
                            ("type", "arc".into()),
                            ("c", c.into()),
                            ("s", sid.into()),
                            ("e", eid.into()),
                        ]));
                    }
                    _ => {
                        let pts: Vec<Value> = seg.q.iter().map(|&q| point(q, &mut entities, &mut n).into()).collect();
                        let mut o = serde_json::Map::new();
                        o.insert("id".into(), seg.id.clone().into());
                        o.insert("type".into(), "spline".into());
                        o.insert("kind".into(), "fit".into());
                        o.insert("pts".into(), Value::Array(pts));
                        if seg.closed {
                            o.insert("closed".into(), true.into());
                        }
                        if let Some(a0) = seg.a0.filter(|x| x.is_finite()) {
                            o.insert("a0".into(), jv::num(a0));
                        }
                        if let Some(a1) = seg.a1.filter(|x| x.is_finite()) {
                            o.insert("a1".into(), jv::num(a1));
                        }
                        entities.push(Value::Object(o));
                    }
                }
            }
        }
    }
    jv::obj(vec![
        ("seq", sk.get("seq").cloned().unwrap_or(Value::from(1))),
        ("entities", Value::Array(entities)),
        ("constraints", Value::Array(Vec::new())),
    ])
}

/// `thinSketch(sk, { t, side })`: the Thin wall sketch from `sk`, or the message of why not.
pub fn thin_sketch(sk: &Value, thin: &Value) -> Result<Value, String> {
    if !jv::arr(sk.get("texts")).is_empty() {
        return Err(t("model.thin.text", &[]));
    }
    let chains = chains_of(sk, false)?;
    if chains.is_empty() {
        return Ok(build(sk, &[]));
    }
    let mut walls: Vec<Vec<WallLoop>> = Vec::new();
    for c in &chains {
        match wall_of(c, thin) {
            Ok(w) => walls.push(w),
            Err(Refuse::SplineCorner) => return Err(t("model.thin.spline_corner", &[])),
            Err(Refuse::Fold) => return Err(t("model.thin.too_thick", &[])),
        }
    }
    let inside = |w: &[Vec<P2>], p: P2| -> bool {
        let mut c = false;
        for poly in w {
            if point_in(poly, p) {
                c = !c;
            }
        }
        c
    };
    for i in 0..walls.len() {
        for j in (i + 1)..walls.len() {
            let a_pts: Vec<Vec<P2>> = walls[i].iter().map(|l| l.pts.clone()).collect();
            let b_pts: Vec<Vec<P2>> = walls[j].iter().map(|l| l.pts.clone()).collect();
            let mut all = a_pts.clone();
            all.extend(b_pts.clone());
            let b_in_a = b_pts.iter().any(|poly| inside(&a_pts, poly.first().copied().unwrap_or([f64::NAN, f64::NAN])));
            let a_in_b = a_pts.iter().any(|poly| inside(&b_pts, poly.first().copied().unwrap_or([f64::NAN, f64::NAN])));
            if polys_touch(&all) || b_in_a || a_in_b {
                return Err(t("model.thin.overlap", &[]));
            }
        }
    }
    Ok(build(sk, &walls))
}

/// For the builders: the sketch an extrude or revolve is made from, and the feature as it applies to it (a wall uses
/// every outline, so picked contours do not apply).
pub fn thin_feature(f: &Value, sk: &Value) -> Result<(Value, Value), String> {
    if !jv::truthy(f.get("thin")) {
        return Ok((f.clone(), sk.clone()));
    }
    let w = thin_sketch(sk, f.get("thin").unwrap_or(&Value::Null))?;
    let f2 = if jv::truthy(f.get("regions")) {
        let mut c = f.clone();
        jv::set(&mut c, "regions", Value::Null);
        c
    } else {
        f.clone()
    };
    Ok((f2, w))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn approx(a: &Value, b: &Value, tol: f64) -> bool {
        match (a, b) {
            (Value::Number(x), Value::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap_or(f64::NAN), y.as_f64().unwrap_or(f64::NAN));
                (x - y).abs() <= tol * js::max(1.0, js::max(x.abs(), y.abs())) || (x.is_nan() && y.is_nan())
            }
            (Value::String(x), Value::String(y)) => x == y,
            (Value::Bool(x), Value::Bool(y)) => x == y,
            (Value::Null, Value::Null) => true,
            (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y.iter()).all(|(a, b)| approx(a, b, tol)),
            (Value::Object(x), Value::Object(y)) => {
                x.len() == y.len() && x.iter().zip(y.iter()).all(|((ka, va), (kb, vb))| ka == kb && approx(va, vb, tol))
            }
            _ => false,
        }
    }

    fn point(id: &str, x: f64, y: f64) -> Value {
        json!({"id": id, "type": "point", "x": x, "y": y})
    }
    fn line(id: &str, p1: &str, p2: &str) -> Value {
        json!({"id": id, "type": "line", "p1": p1, "p2": p2})
    }
    fn tri() -> Value {
        json!({
            "seq": 1,
            "entities": [
                point("p1", 0.0, 0.0), point("p2", 4.0, 0.0), point("p3", 0.0, 3.0),
                line("l1", "p1", "p2"), line("l2", "p2", "p3"), line("l3", "p3", "p1")
            ],
            "constraints": []
        })
    }
    fn open_chain() -> Value {
        json!({
            "seq": 1,
            "entities": [
                point("p1", 0.0, 0.0), point("p2", 10.0, 0.0), point("p3", 10.0, 5.0),
                line("l1", "p1", "p2"), line("l2", "p2", "p3")
            ],
            "constraints": []
        })
    }

    #[test]
    fn chains_walk_lines_into_closed_and_open_chains() {
        let sk = tri();
        let chains = chains_of(&sk, true).unwrap_or_default();
        assert_eq!(chains.len(), 1);
        assert!(chains[0].closed);
        let ids: Vec<&str> = chains[0].segs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["l1", "l2", "l3"]);
        assert_eq!(chains[0].segs[0].a, [0.0, 0.0]);
        assert_eq!(chains[0].segs[0].b, [4.0, 0.0]);
        let open = open_chain();
        let chains = chains_of(&open, true).unwrap_or_default();
        assert_eq!(chains.len(), 1);
        assert!(!chains[0].closed);
        let ids: Vec<&str> = chains[0].segs.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["l1", "l2"]);
        // a circle is its own closed chain; a zero-length line is refused with its word
        let cir =
            json!({"seq": 1, "entities": [point("c0", 0.0, 0.0), {"id": "c1", "type": "circle", "c": "c0", "r": 3.0}], "constraints": []});
        let chains = chains_of(&cir, true).unwrap_or_default();
        assert_eq!((chains.len(), chains[0].closed, chains[0].segs[0].ty.as_str()), (1, true, "circle"));
        let bad =
            json!({"seq": 1, "entities": [point("p", 0.0, 0.0), {"id": "l", "type": "line", "p1": "p", "p2": "p"}], "constraints": []});
        assert_eq!(chains_of(&bad, true).err(), Some(t("model.sketch.line_no_length", &[])));
        let small =
            json!({"seq": 1, "entities": [point("c0", 0.0, 0.0), {"id": "c1", "type": "circle", "c": "c0", "r": 0.0}], "constraints": []});
        assert_eq!(chains_of(&small, true).err(), Some(t("model.sketch.circle_no_size", &[])));
    }

    #[test]
    fn a_thin_wall_triangle_offsets_in_out_and_mid() {
        let sk = tri();
        let expect_in: Value = serde_json::from_str(r##"{"sketch":{"seq":1,"entities":[{"id":"p1","type":"point","x":0,"y":0},{"id":"p2","type":"point","x":4,"y":0},{"id":"p3","type":"point","x":0,"y":3},{"id":"l1","type":"line","p1":"p1","p2":"p2"},{"id":"l2","type":"line","p1":"p2","p2":"p3"},{"id":"l3","type":"line","p1":"p3","p2":"p1"},{"id":"tp1","type":"point","x":0.5,"y":0.5},{"id":"tp2","type":"point","x":2.5000000000000004,"y":0.5},{"id":"l1_t","type":"line","p1":"tp1","p2":"tp2"},{"id":"tp3","type":"point","x":2.5000000000000004,"y":0.5},{"id":"tp4","type":"point","x":0.5,"y":2},{"id":"l2_t","type":"line","p1":"tp3","p2":"tp4"},{"id":"tp5","type":"point","x":0.5,"y":2},{"id":"tp6","type":"point","x":0.5,"y":0.5},{"id":"l3_t","type":"line","p1":"tp5","p2":"tp6"}],"constraints":[]}}"##).unwrap_or(Value::Null);
        let expect_in = expect_in.get("sketch").cloned().unwrap_or(Value::Null);
        let got = thin_sketch(&sk, &json!({"t": 0.5, "side": "in"})).unwrap_or(Value::Null);
        assert!(approx(&got, &expect_in, 1e-9), "{}", jv::stringify(&got));
        let expect_out: Value = serde_json::from_str(r##"{"sketch":{"seq":1,"entities":[{"id":"p1","type":"point","x":0,"y":0},{"id":"p2","type":"point","x":4,"y":0},{"id":"p3","type":"point","x":0,"y":3},{"id":"l1","type":"line","p1":"p1","p2":"p2"},{"id":"l2","type":"line","p1":"p2","p2":"p3"},{"id":"l3","type":"line","p1":"p3","p2":"p1"},{"id":"tp1","type":"point","x":-0.5,"y":-0.5},{"id":"tp2","type":"point","x":5.5,"y":-0.5},{"id":"l1_t","type":"line","p1":"tp1","p2":"tp2"},{"id":"tp3","type":"point","x":5.5,"y":-0.5},{"id":"tp4","type":"point","x":-0.5,"y":3.999999999999999},{"id":"l2_t","type":"line","p1":"tp3","p2":"tp4"},{"id":"tp5","type":"point","x":-0.5,"y":3.999999999999999},{"id":"tp6","type":"point","x":-0.5,"y":-0.5},{"id":"l3_t","type":"line","p1":"tp5","p2":"tp6"}],"constraints":[]}}"##).unwrap_or(Value::Null);
        let expect_out = expect_out.get("sketch").cloned().unwrap_or(Value::Null);
        let got = thin_sketch(&sk, &json!({"t": 0.5, "side": "out"})).unwrap_or(Value::Null);
        assert!(approx(&got, &expect_out, 1e-9));
        let mid = thin_sketch(&sk, &json!({"t": 0.5, "side": "mid"})).unwrap_or(Value::Null);
        let ents = jv::arr(mid.get("entities"));
        // mid: no original outline kept, two offset loops (l*_a and l*_b), 12 new points
        assert_eq!(ents.len(), 3 + 18);
        assert!(ents.iter().all(|e| !jv::is_str(e.get("id"), "l1")));
        let ids: Vec<&str> = ents.iter().map(|e| jv::s(e, "id")).collect();
        assert!(ids.contains(&"l1_a"));
        assert!(ids.contains(&"l2_a"));
        assert!(ids.contains(&"l3_a"));
        assert!(ids.contains(&"l1_b") && ids.contains(&"l3_b"));
        let tp1 = ents.iter().find(|e| jv::is_str(e.get("id"), "tp1")).cloned().unwrap_or(Value::Null);
        assert!(approx(&json!(jv::n(&tp1, "x")), &json!(0.25), 1e-9));
        // too thick, text and overlap say why
        assert_eq!(thin_sketch(&sk, &json!({"t": 10.0, "side": "in"})).err(), Some(t("model.thin.too_thick", &[])));
        let cir =
            json!({"seq": 1, "entities": [point("c0", 0.0, 0.0), {"id": "c1", "type": "circle", "c": "c0", "r": 0.4}], "constraints": []});
        assert_eq!(thin_sketch(&cir, &json!({"t": 1.0, "side": "in"})).err(), Some(t("model.thin.too_thick", &[])));
        let mut text_sk = sk.clone();
        jv::set(&mut text_sk, "texts", json!([{"id": "t1", "x": 0, "y": 0, "text": "A"}]));
        assert_eq!(thin_sketch(&text_sk, &json!({"t": 0.5, "side": "in"})).err(), Some(t("model.thin.text", &[])));
    }

    #[test]
    fn thin_walls_of_an_open_chain_and_a_circle_and_an_arc() {
        let sk = open_chain();
        let expect_in: Value = serde_json::from_str(r##"{"sketch":{"seq":1,"entities":[{"id":"p1","type":"point","x":0,"y":0},{"id":"p2","type":"point","x":10,"y":0},{"id":"p3","type":"point","x":10,"y":5},{"id":"l1","type":"line","p1":"p1","p2":"p2"},{"id":"l2","type":"line","p1":"p2","p2":"p3"},{"id":"tp1","type":"point","x":10,"y":5},{"id":"tp2","type":"point","x":9,"y":5},{"id":"l2_c1","type":"line","p1":"tp1","p2":"tp2"},{"id":"tp3","type":"point","x":9,"y":5},{"id":"tp4","type":"point","x":9,"y":1},{"id":"l2_t","type":"line","p1":"tp3","p2":"tp4"},{"id":"tp5","type":"point","x":9,"y":1},{"id":"tp6","type":"point","x":0,"y":1},{"id":"l1_t","type":"line","p1":"tp5","p2":"tp6"},{"id":"tp7","type":"point","x":0,"y":1},{"id":"tp8","type":"point","x":0,"y":0},{"id":"l1_c0","type":"line","p1":"tp7","p2":"tp8"}],"constraints":[]}}"##).unwrap_or(Value::Null);
        let expect_in = expect_in.get("sketch").cloned().unwrap_or(Value::Null);
        let got = thin_sketch(&sk, &json!({"t": 1.0, "side": "in"})).unwrap_or(Value::Null);
        assert!(approx(&got, &expect_in, 1e-9), "{}", jv::stringify(&got));
        let cir =
            json!({"seq": 1, "entities": [point("c0", 0.0, 0.0), {"id": "c1", "type": "circle", "c": "c0", "r": 3.0}], "constraints": []});
        let got = thin_sketch(&cir, &json!({"t": 1.0, "side": "in"})).unwrap_or(Value::Null);
        assert_eq!(
            jv::stringify(&got),
            r##"{"seq":1,"entities":[{"id":"c0","type":"point","x":0,"y":0},{"id":"c1","type":"circle","c":"c0","r":3},{"id":"tp1","type":"point","x":0,"y":0},{"id":"c1_t","type":"circle","c":"tp1","r":2}],"constraints":[]}"##
        );
        let arc = json!({"seq": 1, "entities": [point("p1", 5.0, 0.0), point("p2", 0.0, 5.0), point("c", 0.0, 0.0), {"id": "a1", "type": "arc", "c": "c", "s": "p1", "e": "p2"}], "constraints": []});
        let got = thin_sketch(&arc, &json!({"t": 0.5, "side": "in"})).unwrap_or(Value::Null);
        let ids: Vec<&str> = jv::arr(got.get("entities")).iter().map(|e| jv::s(e, "id")).collect();
        assert_eq!(ids, vec!["p1", "p2", "c", "a1", "tp1", "tp2", "a1_c1", "tp3", "tp4", "tp5", "a1_t", "tp6", "tp7", "a1_c0"]);
        let inner = jv::arr(got.get("entities")).iter().find(|e| jv::is_str(e.get("id"), "a1_t")).cloned().unwrap_or(Value::Null);
        assert_eq!((jv::s(&inner, "c"), jv::s(&inner, "s"), jv::s(&inner, "e")), ("tp3", "tp4", "tp5"));
        let p4 = jv::arr(got.get("entities")).iter().find(|e| jv::is_str(e.get("id"), "tp4")).cloned().unwrap_or(Value::Null);
        assert!(approx(&json!(jv::n(&p4, "x")), &json!(4.5), 1e-9));
    }

    #[test]
    fn offset_chains_mitre_and_checks_hold() {
        let chains = chains_of(&tri(), true).unwrap_or_default();
        let off = offset_chain(&chains[0], 0.5, 0).unwrap_or(Chain { closed: false, segs: Vec::new() });
        assert!(off.closed);
        assert_eq!(off.segs.len(), 3);
        assert!(approx(&json!(off.segs[0].a), &json!([0.5, 0.5]), 1e-9));
        assert!(approx(&json!(off.segs[0].b), &json!([2.5000000000000004, 0.5]), 1e-9));
        assert!(approx(&json!(off.segs[2].b), &json!([0.5, 0.5]), 1e-9));
        assert!(straight_corners(&chains[0]));
        let square = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        assert_eq!(signed_area(&square), 1.0);
        assert!(point_in(&square, [0.5, 0.5]));
        assert!(!point_in(&square, [2.0, 0.5]));
        assert!(!polys_touch(&[square.clone()]));
        assert!(polys_touch(&[vec![[0.0, 0.0], [1.0, 0.0]], vec![[0.5, -1.0], [0.5, 1.0]]]));
        // a fold refuses
        let tiny = Chain {
            closed: true,
            segs: vec![Seg { id: "c".into(), ty: "circle".into(), c: Some([0.0, 0.0]), r: Some(0.4), ccw: true, ..Seg::default() }],
        };
        assert_eq!(offset_chain(&tiny, 1.0, 0).err(), Some(Refuse::Fold));
        // thinFeature clears picked regions and uses the wall sketch
        let f = json!({"thin": {"t": 0.5, "side": "in"}, "regions": [[1, 2]], "op": "add"});
        let (f2, w) = thin_feature(&f, &tri()).unwrap_or((Value::Null, Value::Null));
        assert!(f2.get("regions").is_some_and(Value::is_null));
        assert!(w.get("entities").is_some_and(Value::is_array));
        let (f3, s3) = thin_feature(&json!({"op": "add"}), &tri()).unwrap_or((Value::Null, Value::Null));
        assert_eq!(jv::stringify(&f3), r#"{"op":"add"}"#);
        assert_eq!(jv::stringify(&s3), jv::stringify(&tri()));
    }
}
