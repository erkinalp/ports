//! sketch-text.js and sketch-text-stencil.js — text in a sketch and its stencil bridges (0.13 MW.7 / MW.37; DOM-free).
//!
//! A sketch keeps its text records in `sk.texts` with their outlines already baked (`loops`, flat polylines in the
//! text's own frame). Ported here: the placement of those loops ([`text_loops`]), [`text_box`], [`text_hit`],
//! [`text_by_id`], [`remove_texts`], [`all_text_loops`] and the stencil bridges of `sketch-text-stencil.js` —
//! [`stencil_loops`] (within [`self_crossing`], the candidate strip search, the loop cutting and reassembly, the bars)
//! and [`stencil_of`]. The stencil cache (`WeakMap` by record) is not kept: the loops are pure, so they are recomputed.
//! Not ported here: `readTexts` (the sketch file reader) and `usesTextSpacing`.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::i18n::t;
use crate::js;
use crate::jv;
use crate::spline::P2;
use crate::thin_region::{point_in, signed_area};

/// Text families (`FAMILIES`).
pub const FAMILIES: [&str; 3] = ["sans", "serif", "mono"];
/// Alignments (`ALIGNS`).
pub const ALIGNS: [&str; 3] = ["left", "center", "right"];
/// Letter spacing bounds, percent of the size (`TRACKING_MIN` / `TRACKING_MAX`).
pub const TRACKING_MIN: f64 = -20.0;
pub const TRACKING_MAX: f64 = 200.0;
pub const MAX_TEXTS: usize = 200;
pub const MAX_CHARS: usize = 2000;
pub const MAX_POINTS: usize = 400_000;

const SAMPLES: usize = 41;
const TRIES: usize = 8;

fn r4(v: f64) -> f64 {
    js::round(v * 1e4) / 1e4
}

fn area(p: &[P2]) -> f64 {
    signed_area(p)
}
fn inside(p: P2, poly: &[P2]) -> bool {
    point_in(poly, p)
}

#[derive(Clone, Copy, Debug)]
struct Cross {
    seg: usize,
    t: f64,
    v: f64,
}

#[derive(Clone, Copy, Debug)]
struct Cand {
    s: f64,
    cost: f64,
    u1: f64,
    u2: f64,
    sg: f64,
}

#[derive(Clone, Copy, Debug)]
struct Strip {
    u1: f64,
    u2: f64,
    sg: f64,
    h1: Cross,
    h2: Cross,
    o1: Cross,
    o2: Cross,
}

#[derive(Clone, Debug)]
struct Cut {
    seg: usize,
    t: f64,
    u: f64,
    v: f64,
    tag: String,
}

#[derive(Clone, Debug)]
struct Piece {
    from: String,
    to: String,
    pts: Vec<P2>,
    gone: bool,
    strip: usize,
}

/// Does the closed loop cross itself (proper crossings; touching ends are not counted)?
pub fn self_crossing(p: &[P2]) -> bool {
    let n = p.len();
    let o = |a: P2, b: P2, c: P2| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    for i in 0..n {
        let a = p[i];
        let b = p[(i + 1) % n];
        for j in (i + 2)..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let c = p[j];
            let d = p[(j + 1) % n];
            let o1 = o(a, b, c);
            let o2 = o(a, b, d);
            let o3 = o(c, d, a);
            let o4 = o(c, d, b);
            let first = (o1 > 1e-9 && o2 < -1e-9) || (o1 < -1e-9 && o2 > 1e-9);
            let second = (o3 > 1e-9 && o4 < -1e-9) || (o3 < -1e-9 && o4 > 1e-9);
            if first && second {
                return true;
            }
        }
    }
    false
}

/// Crossings of the line u = u0 with a loop: `[{ seg, t, v }]` (half-open rule, so a vertex counts once).
fn cross_loop(loop_: &[P2], u0: f64) -> Vec<Cross> {
    let mut out = Vec::new();
    let n = loop_.len();
    for i in 0..n {
        let a = loop_[i];
        let b = loop_[(i + 1) % n];
        if (a[0] < u0) == (b[0] < u0) {
            continue;
        }
        let t = (u0 - a[0]) / (b[0] - a[0]);
        out.push(Cross { seg: i, t, v: a[1] + t * (b[1] - a[1]) });
    }
    out
}

fn candidates(hole: &[P2], fam: &[&Vec<P2>], sg: f64, w: f64) -> Option<Vec<Cand>> {
    let mut u0 = f64::INFINITY;
    let mut u1 = f64::NEG_INFINITY;
    for q in hole {
        u0 = js::min(u0, q[0]);
        u1 = js::max(u1, q[0]);
    }
    if !(u1 - u0 > w) {
        return None;
    }
    let probe = |u: f64| -> Option<(Cross, Cross, f64)> {
        let mut hs = cross_loop(hole, u);
        hs.sort_by(|a, b| (sg * b.v).partial_cmp(&(sg * a.v)).unwrap_or(std::cmp::Ordering::Equal));
        let h = *hs.first()?;
        let mut best: Option<(Cross, usize)> = None;
        for (k, loop_) in fam.iter().enumerate() {
            for c in cross_loop(loop_, u) {
                if sg * c.v > sg * h.v + 1e-9 && (best.is_none() || sg * c.v < sg * best.map_or(f64::INFINITY, |b| b.0.v)) {
                    best = Some((c, k));
                }
            }
        }
        let (bc, k) = best?;
        if k != 0 {
            return None;
        }
        Some((h, bc, sg * (bc.v - h.v)))
    };
    let mut list: Vec<Cand> = Vec::new();
    for i in 0..SAMPLES {
        let s = u0 + w / 2.0 + (u1 - u0 - w) * (i as f64 + 0.5) / SAMPLES as f64;
        let (Some(a), Some(m), Some(b)) = (probe(s - w / 2.0), probe(s), probe(s + w / 2.0)) else { continue };
        list.push(Cand { s, cost: js::max_of([a.2, m.2, b.2]) + 1e-4 * (s - (u0 + u1) / 2.0).abs(), u1: s - w / 2.0, u2: s + w / 2.0, sg });
    }
    list.sort_by(|x, y| x.cost.partial_cmp(&y.cost).unwrap_or(std::cmp::Ordering::Equal));
    Some(list)
}

/// Insert the strip's crossing points into a loop; returns `(pts, at)` with `at` in insertion order.
fn with_cuts(loop_: &[P2], cuts: &[Cut]) -> (Vec<P2>, Vec<(String, usize)>) {
    let mut sorted = cuts.to_vec();
    sorted.sort_by(|a, b| a.seg.cmp(&b.seg).then_with(|| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal)));
    let mut pts: Vec<P2> = Vec::new();
    let mut at: Vec<(String, usize)> = Vec::new();
    let mut k = 0usize;
    for (i, q) in loop_.iter().enumerate() {
        pts.push(*q);
        while k < sorted.len() && sorted[k].seg == i {
            at.push((sorted[k].tag.clone(), pts.len()));
            pts.push([sorted[k].u, sorted[k].v]);
            k += 1;
        }
    }
    (pts, at)
}

/// The arc of a loop from index i to index j (going forward, both included).
fn arc(pts: &[P2], i: usize, j: usize) -> Vec<P2> {
    let mut out = Vec::new();
    if pts.is_empty() {
        return out;
    }
    let mut k = i % pts.len();
    for _ in 0..=pts.len() {
        out.push(pts[k]);
        if k == j % pts.len() {
            break;
        }
        k = (k + 1) % pts.len();
    }
    out
}

fn pieces(L: &(Vec<P2>, Vec<(String, usize)>), strips: &[Strip]) -> Vec<Piece> {
    let mut idx: Vec<(String, usize)> = L.1.clone();
    idx.sort_by_key(|(_, i)| *i);
    let mut res = Vec::new();
    let n = idx.len();
    for k in 0..n {
        let a = idx[k].clone();
        let b = idx[(k + 1) % n].clone();
        let pts = arc(&L.0, a.1, b.1);
        let sa = a.0.split(':').next().unwrap_or("").to_string();
        let sb = b.0.split(':').next().unwrap_or("").to_string();
        let strip_n = sa.parse::<usize>().unwrap_or(0);
        let strip = strips.get(strip_n).copied();
        let gone = sa == sb
            && pts.len() > 1
            && strip.is_some_and(|st| pts[1..pts.len() - 1].iter().all(|q| q[0] >= st.u1 - 1e-9 && q[0] <= st.u2 + 1e-9));
        res.push(Piece { from: a.0, to: b.0, pts, gone, strip: strip_n });
    }
    res
}

/// Cut the strips through outer O and hole H; returns `(loops, bars)` or None when the pieces do not close.
fn build(O: &[P2], H: &[P2], strips: &[Strip]) -> Option<(Vec<Vec<P2>>, Vec<Vec<P2>>)> {
    let mut oc: Vec<Cut> = Vec::new();
    let mut hc: Vec<Cut> = Vec::new();
    for (n, st) in strips.iter().enumerate() {
        for (e, u, o, h) in [(1usize, st.u1, st.o1, st.h1), (2usize, st.u2, st.o2, st.h2)] {
            let tag = format!("{n}:{e}");
            oc.push(Cut { seg: o.seg, t: o.t, u, v: o.v, tag: tag.clone() });
            hc.push(Cut { seg: h.seg, t: h.t, u, v: h.v, tag });
        }
    }
    let A = with_cuts(O, &oc);
    let B = with_cuts(H, &hc);
    let po = pieces(&A, strips);
    let ph = pieces(&B, strips);
    for pp in [&po, &ph] {
        if pp.iter().filter(|x| x.gone).count() != strips.len() || pp.len() != strips.len() * 2 {
            return None;
        }
    }
    let kept_o: Vec<&Piece> = po.iter().filter(|x| !x.gone).collect();
    let kept_h: Vec<&Piece> = ph.iter().filter(|x| !x.gone).collect();
    let mut loops: Vec<Vec<P2>> = Vec::new();
    let mut used: HashSet<usize> = HashSet::new();
    for start in 0..kept_o.len() {
        if used.contains(&start) {
            continue;
        }
        let mut cur = start;
        let mut pts: Vec<P2> = Vec::new();
        let mut closed = false;
        for _ in 0..8 {
            used.insert(cur);
            pts.extend(kept_o.get(cur)?.pts.iter().copied());
            let next_h = kept_h.iter().position(|x| x.from == kept_o[cur].to)?;
            pts.extend(kept_h.get(next_h)?.pts.iter().copied());
            let next_o = kept_o.iter().position(|x| x.from == kept_h[next_h].to)?;
            cur = next_o;
            if cur == start {
                closed = true;
                break;
            }
        }
        if !closed {
            return None;
        }
        // drop repeated neighbours
        let orig = pts.clone();
        let ln = orig.len();
        let filtered: Vec<P2> = orig
            .iter()
            .enumerate()
            .filter(|(i, q)| {
                let p = orig[(i + ln - 1) % ln];
                (q[0] - p[0]).abs() > 1e-9 || (q[1] - p[1]).abs() > 1e-9
            })
            .map(|(_, q)| *q)
            .collect();
        if filtered.len() < 3 || area(&filtered) <= 0.0 || self_crossing(&filtered) {
            return None;
        }
        loops.push(filtered);
    }
    if used.len() != kept_o.len() {
        return None;
    }
    let mut bars: Vec<Vec<P2>> = Vec::new();
    for n in 0..strips.len() {
        let ro = po.iter().find(|x| x.gone && x.strip == n)?;
        let rh = ph.iter().find(|x| x.gone && x.strip == n)?;
        let mut bar = ro.pts.clone();
        if ro.to == rh.from {
            bar.extend(rh.pts.iter().copied());
        } else {
            bar.extend(rh.pts.iter().rev().copied());
        }
        bars.push(bar);
    }
    Some((loops, bars))
}

struct Made {
    from: usize,
    loops: Vec<Vec<P2>>,
    bars: Vec<Vec<P2>>,
}

enum BridgeOne {
    Made(Made),
    Wide,
    None,
}

fn bridge_one(L: &[Vec<P2>], h: usize, loops: &[Vec<P2>], fam: &[&Vec<P2>], w: f64, count: i32) -> BridgeOne {
    let mut sides: Vec<Vec<Cand>> = Vec::new();
    for sg in [1.0, -1.0] {
        let Some(c) = candidates(&L[h], fam, sg, w) else { return BridgeOne::Wide };
        if !c.is_empty() {
            sides.push(c);
        }
    }
    if sides.is_empty() {
        return BridgeOne::None;
    }
    let mut plans: Vec<Vec<&Vec<Cand>>> = Vec::new();
    if count == 2 && sides.len() == 2 {
        plans.push(vec![&sides[0], &sides[1]]);
    }
    let mut order: Vec<usize> = (0..sides.len()).collect();
    order.sort_by(|&a, &b| {
        sides[a]
            .first()
            .map_or(f64::INFINITY, |c| c.cost)
            .partial_cmp(&sides[b].first().map_or(f64::INFINITY, |c| c.cost))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for i in order {
        if let Some(side) = sides.get(i) {
            plans.push(vec![side]);
        }
    }
    for plan in plans {
        for t in 0..TRIES {
            let mut strips: Vec<Strip> = Vec::new();
            let mut lp: Option<usize> = None;
            let mut consistent = true;
            for side in &plan {
                let Some(c) = side.get(t.min(side.len().saturating_sub(1))).or_else(|| side.first()) else {
                    consistent = false;
                    break;
                };
                let hh = |u: f64| -> Option<Cross> {
                    let mut hs = cross_loop(&L[h], u);
                    hs.sort_by(|p, q| (c.sg * q.v).partial_cmp(&(c.sg * p.v)).unwrap_or(std::cmp::Ordering::Equal));
                    hs.first().copied()
                };
                let oo = |u: f64| -> Option<(Cross, usize)> {
                    let hv = hh(u)?.v;
                    let mut list: Vec<(Cross, usize)> = Vec::new();
                    for (li, lpx) in loops.iter().enumerate() {
                        for x in cross_loop(lpx, u) {
                            if c.sg * x.v > c.sg * hv + 1e-9 {
                                list.push((x, li));
                            }
                        }
                    }
                    list.sort_by(|p, q| (c.sg * p.0.v).partial_cmp(&(c.sg * q.0.v)).unwrap_or(std::cmp::Ordering::Equal));
                    list.first().copied()
                };
                let (Some(h1), Some(h2), Some((o1, l1)), Some((o2, l2))) = (hh(c.u1), hh(c.u2), oo(c.u1), oo(c.u2)) else {
                    consistent = false;
                    break;
                };
                if l1 != l2 || lp.is_some_and(|p| p != l1) {
                    consistent = false;
                    break;
                }
                lp = Some(l1);
                strips.push(Strip { u1: c.u1, u2: c.u2, sg: c.sg, h1, h2, o1, o2 });
            }
            if !consistent {
                continue;
            }
            let Some(lp) = lp else { continue };
            if let Some((new_loops, new_bars)) = build(&loops[lp], &L[h], &strips) {
                return BridgeOne::Made(Made { from: lp, loops: new_loops, bars: new_bars });
            }
        }
    }
    BridgeOne::None
}

/// The result of `stencilLoops`: the bridged loops, the bars, and what was bridged / skipped.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StencilResult {
    pub loops: Vec<Vec<f64>>,
    pub bars: Vec<Vec<f64>>,
    pub bridged: usize,
    pub skipped: usize,
    pub reasons: Vec<String>,
}

impl StencilResult {
    pub fn to_json(&self) -> Value {
        jv::obj(vec![
            ("loops", Value::Array(self.loops.iter().map(|l| jv::nums(l)).collect())),
            ("bars", Value::Array(self.bars.iter().map(|l| jv::nums(l)).collect())),
            ("bridged", jv::unum(self.bridged)),
            ("skipped", jv::unum(self.skipped)),
            ("reasons", jv::strs(&self.reasons)),
        ])
    }
}

/// Bridge every inside of the loops. `flat` loops are flat (outer counter-clockwise, holes clockwise).
pub fn stencil_loops(flat: &[Vec<f64>], width: f64, count: i32, angle_deg: f64) -> StencilResult {
    let w = width;
    let count = if count == 2 { 2 } else { 1 };
    let a_deg = if angle_deg == 0.0 || angle_deg.is_nan() { 0.0 } else { angle_deg };
    let a = a_deg * core::f64::consts::PI / 180.0;
    let mut res = StencilResult::default();
    let raw: Vec<Vec<P2>> = flat
        .iter()
        .map(|l| {
            let mut p: Vec<P2> = Vec::new();
            let mut i = 0usize;
            while i + 1 < l.len() {
                p.push([l[i], l[i + 1]]);
                i += 2;
            }
            p
        })
        .collect();
    let out = |L: &[Vec<P2>]| -> Vec<Vec<f64>> {
        L.iter()
            .map(|p| {
                let mut o: Vec<f64> = Vec::new();
                for q in p {
                    o.push(r4(q[0] * js::cos(a) - q[1] * js::sin(a)));
                    o.push(r4(q[0] * js::sin(a) + q[1] * js::cos(a)));
                }
                o
            })
            .collect()
    };
    if !(w > 0.0) || !w.is_finite() {
        res.loops = flat.to_vec();
        res.reasons.push("width".into());
        return res;
    }
    let cs = js::cos(a);
    let sn = js::sin(a);
    let L: Vec<Vec<P2>> = raw.iter().map(|p| p.iter().map(|q| [q[0] * cs + q[1] * sn, -q[0] * sn + q[1] * cs]).collect()).collect();
    let ar: Vec<f64> = L.iter().map(|p| area(p)).collect();
    let outers: Vec<usize> = (0..L.len()).filter(|&i| ar.get(i).copied().unwrap_or(0.0) > 0.0).collect();
    let holes: Vec<usize> = (0..L.len()).filter(|&i| ar.get(i).copied().unwrap_or(0.0) < 0.0).collect();
    let mut parent: HashMap<usize, usize> = HashMap::new();
    for &h in &holes {
        let mut best: Option<usize> = None;
        for &o in &outers {
            let first = L.get(h).and_then(|x| x.first()).copied().unwrap_or([f64::NAN, f64::NAN]);
            if inside(first, L.get(o).map_or(&[][..], Vec::as_slice))
                && best.is_none_or(|b| ar.get(o).copied().unwrap_or(0.0) < ar.get(b).copied().unwrap_or(0.0))
            {
                best = Some(o);
            }
        }
        if let Some(b) = best {
            parent.insert(h, b);
        }
    }
    let mut final_loops: Vec<Vec<P2>> = Vec::new();
    let mut bars: Vec<Vec<P2>> = Vec::new();
    let mut handled: HashSet<usize> = HashSet::new();
    let skip = |res: &mut StencilResult, reason: &str| {
        res.skipped += 1;
        res.reasons.push(reason.to_string());
    };
    for &h in &holes {
        if !parent.contains_key(&h) {
            skip(&mut res, "free");
            handled.insert(h);
        }
    }
    for &o in &outers {
        let mine: Vec<usize> = holes.iter().copied().filter(|h| parent.get(h) == Some(&o)).collect();
        let fam: Vec<&Vec<P2>> = core::iter::once(&L[o]).chain(mine.iter().map(|&h| &L[h])).collect();
        let mut loops: Vec<Vec<P2>> = vec![L[o].clone()];
        for &h in &mine {
            handled.insert(h);
            let first_o = L.get(o).and_then(|x| x.first()).copied().unwrap_or([f64::NAN, f64::NAN]);
            let island = holes.iter().any(|&g| g != h && L.get(g).is_some_and(|lg| inside(first_o, lg)));
            if island {
                skip(&mut res, "island");
                final_loops.push(L[h].clone());
                continue;
            }
            match bridge_one(&L, h, &loops, &fam, w, count) {
                BridgeOne::Wide => {
                    skip(&mut res, "wide");
                    final_loops.push(L[h].clone());
                }
                BridgeOne::None => {
                    skip(&mut res, "nothing");
                    final_loops.push(L[h].clone());
                }
                BridgeOne::Made(made) => {
                    loops.remove(made.from);
                    loops.extend(made.loops);
                    bars.extend(made.bars);
                    res.bridged += 1;
                }
            }
        }
        final_loops.extend(loops);
    }
    res.loops = out(&final_loops);
    res.bars = out(&bars);
    res
}

/// `stencilOf(rec)`: the record's outlines bridged when its `stencil` is on, else None.
pub fn stencil_of(rec: &Value) -> Option<StencilResult> {
    let st = rec.get("stencil").filter(|v| jv::truthy(Some(v)))?;
    let flat: Vec<Vec<f64>> = jv::arr(rec.get("loops"))
        .iter()
        .map(|l| jv::arr(Some(l)).iter().map(|x| jv::as_num(Some(x)).unwrap_or(f64::NAN)).collect())
        .collect();
    let width = jv::n(st, "width");
    let count = if jv::n(st, "count") == 2.0 { 2 } else { 1 };
    let angle = jv::n(st, "angle");
    Some(stencil_loops(&flat, width, count, angle))
}

/// The loops of a text record placed in the sketch: `[[[x, y] …] …]` (angle then position applied; bridged with stencil).
pub fn text_loops(rec: &Value) -> Vec<Vec<P2>> {
    let mut a_deg = jv::n(rec, "angle");
    if a_deg == 0.0 || a_deg.is_nan() {
        a_deg = 0.0;
    }
    let a = a_deg * core::f64::consts::PI / 180.0;
    let c = js::cos(a);
    let s = js::sin(a);
    let placed = stencil_of(rec).map_or_else(|| jv::arr(rec.get("loops")).to_vec(), |sr| sr.loops.iter().map(|l| jv::nums(l)).collect());
    let x = jv::n(rec, "x");
    let y = jv::n(rec, "y");
    placed
        .iter()
        .map(|flat| {
            let arr = jv::arr(Some(flat));
            let mut out: Vec<P2> = Vec::new();
            let mut i = 0usize;
            while i + 1 < arr.len() {
                let u = jv::as_num(arr.get(i)).unwrap_or(f64::NAN);
                let v = jv::as_num(arr.get(i + 1)).unwrap_or(f64::NAN);
                out.push([x + u * c - v * s, y + u * s + v * c]);
                i += 2;
            }
            out
        })
        .collect()
}

/// Bounding box `[x0, y0, x1, y1]` of a record as placed, or None when it has no outlines.
pub fn text_box(rec: &Value) -> Option<[f64; 4]> {
    let mut x0 = f64::INFINITY;
    let mut y0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut y1 = f64::NEG_INFINITY;
    for l in text_loops(rec) {
        for p in l {
            x0 = js::min(x0, p[0]);
            y0 = js::min(y0, p[1]);
            x1 = js::max(x1, p[0]);
            y1 = js::max(y1, p[1]);
        }
    }
    (x0 <= x1).then_some([x0, y0, x1, y1])
}

/// Is the sketch point `p` on a text's letters (inside an outline, even-odd) or within `tol` of its outlines?
pub fn text_hit(rec: &Value, p: P2, tol: f64) -> bool {
    let loops = text_loops(rec);
    let mut inside_any = false;
    let mut best = f64::INFINITY;
    for loop_ in &loops {
        let n = loop_.len();
        let mut j = n.saturating_sub(1);
        for i in 0..n {
            let a = loop_[i];
            let b = loop_[j];
            if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
                inside_any = !inside_any;
            }
            if tol > 0.0 {
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                let l2 = dx * dx + dy * dy;
                let u = if l2 != 0.0 { js::max(0.0, js::min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2)) } else { 0.0 };
                best = js::min(best, js::hypot2(p[0] - a[0] - u * dx, p[1] - a[1] - u * dy));
            }
            j = i;
        }
    }
    inside_any || best <= tol
}

/// `textById(sk, id)`: the text record, or None.
pub fn text_by_id<'a>(sk: &'a Value, id: &str) -> Option<&'a Value> {
    jv::arr(sk.get("texts")).iter().find(|x| jv::is_str(x.get("id"), id))
}

/// Remove text records by id (the rest of the sketch is untouched). Returns how many went.
pub fn remove_texts(sk: &mut Value, ids: &[String]) -> usize {
    let Some(texts) = sk.get("texts").and_then(Value::as_array) else { return 0 };
    let gone: HashSet<&str> = ids.iter().map(String::as_str).collect();
    let n = texts.len();
    let kept: Vec<Value> = texts.iter().filter(|x| !gone.contains(jv::s(x, "id"))).cloned().collect();
    let new_len = kept.len();
    if kept.is_empty() {
        jv::del(sk, "texts");
    } else {
        jv::set(sk, "texts", Value::Array(kept));
    }
    n - new_len
}

/// One text loop of a sketch: its record id, the loop's number in that record, and its points.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLoop {
    pub id: String,
    pub n: usize,
    pub points: Vec<P2>,
}

fn num_ok(v: Option<&Value>) -> Option<f64> {
    jv::as_num(v).filter(|x| x.is_finite() && x.abs() < 1e9)
}

/// `readTexts(sk, raw, take)`: the texts of untrusted sketch JSON → clean records (set on `sk`), or the message.
#[allow(clippy::too_many_lines)]
pub fn read_texts(
    sk: &mut Value,
    raw: Option<&Value>,
    take: &mut dyn FnMut(Option<&Value>) -> Result<String, String>,
) -> Result<(), String> {
    let Some(raw) = raw else { return Ok(()) };
    let bad = |k: &str| t(k, &[]);
    let Some(list) = jv::as_arr(Some(raw)) else { return Err(bad("model.sketch.text.bad")) };
    if list.len() > MAX_TEXTS {
        return Err(bad("model.sketch.text.bad"));
    }
    let mut out: Vec<Value> = Vec::new();
    for r in list {
        if !jv::is_obj_like(Some(r)) {
            return Err(bad("model.sketch.text.bad"));
        }
        let Some(text) = r.get("text").and_then(Value::as_str) else { return Err(bad("model.sketch.text.bad_words")) };
        if js::len16(text) > MAX_CHARS {
            return Err(bad("model.sketch.text.bad_words"));
        }
        let font = r.get("font").and_then(Value::as_str).unwrap_or("");
        if !FAMILIES.contains(&font) {
            return Err(bad("model.sketch.text.bad_font"));
        }
        let Some(size) = num_ok(r.get("size")).filter(|x| *x > 0.0) else { return Err(bad("model.sketch.text.bad_size")) };
        let angle_v = match r.get("angle") {
            None | Some(Value::Null) => Some(0.0),
            other => num_ok(other),
        };
        let (Some(x), Some(y), Some(angle)) = (num_ok(r.get("x")), num_ok(r.get("y")), angle_v) else {
            return Err(bad("model.sketch.text.bad_place"));
        };
        let align = r.get("align").and_then(Value::as_str).unwrap_or("");
        if !ALIGNS.contains(&align) {
            return Err(bad("model.sketch.text.bad_align"));
        }
        let id = take(r.get("id"))?;
        let mut o = serde_json::Map::new();
        o.insert("id".into(), id.into());
        o.insert("text".into(), text.into());
        o.insert("font".into(), font.into());
        if jv::is_true(r.get("bold")) {
            o.insert("bold".into(), true.into());
        }
        if jv::is_true(r.get("italic")) {
            o.insert("italic".into(), true.into());
        }
        for key in ["kern", "tabular"] {
            if let Some(v) = r.get(key)
                && !matches!(v, Value::Bool(_))
            {
                return Err(bad("model.sketch.text.bad"));
            }
        }
        if let Some(v) = r.get("tracking")
            && !(num_ok(Some(v)).is_some_and(|x| (TRACKING_MIN..=TRACKING_MAX).contains(&x)))
        {
            return Err(bad("model.sketch.text.bad"));
        }
        if jv::truthy(r.get("kern")) {
            o.insert("kern".into(), true.into());
        }
        if let Some(v) = r.get("tracking")
            && jv::truthy(Some(v))
            && let Some(n) = num_ok(Some(v))
        {
            o.insert("tracking".into(), jv::num(n));
        }
        if jv::truthy(r.get("tabular")) {
            o.insert("tabular".into(), true.into());
        }
        o.insert("size".into(), jv::num(size));
        o.insert("x".into(), jv::num(x));
        o.insert("y".into(), jv::num(y));
        let angle = if angle == 0.0 || angle.is_nan() { 0.0 } else { angle };
        o.insert("angle".into(), jv::num(angle));
        o.insert("align".into(), align.into());
        if let Some(k) = r.get("stencil") {
            if !jv::is_obj_like(Some(k)) {
                return Err(bad("model.sketch.text.bad_stencil"));
            }
            let kw = num_ok(k.get("width"));
            if !(kw.is_some_and(|w| w > 0.0)) {
                return Err(bad("model.sketch.text.bad_stencil"));
            }
            let kc = match k.get("count") {
                None | Some(Value::Null) => Some(1.0),
                other => num_ok(other),
            };
            if !kc.is_some_and(|c| c == 1.0 || c == 2.0) {
                return Err(bad("model.sketch.text.bad_stencil"));
            }
            let ka = match k.get("angle") {
                None | Some(Value::Null) => Some(0.0),
                other => num_ok(other),
            };
            if ka.is_none() {
                return Err(bad("model.sketch.text.bad_stencil"));
            }
            if let Some(h) = k.get("height")
                && !(num_ok(Some(h)).is_some_and(|x| x > 0.0))
            {
                return Err(bad("model.sketch.text.bad_stencil"));
            }
            let mut st = serde_json::Map::new();
            st.insert("width".into(), jv::num(kw.unwrap_or(0.0)));
            st.insert("count".into(), jv::num(kc.unwrap_or(1.0)));
            st.insert("angle".into(), jv::num(ka.unwrap_or(0.0)));
            if let Some(h) = k.get("height")
                && let Some(n) = num_ok(Some(h))
            {
                st.insert("height".into(), jv::num(n));
            }
            o.insert("stencil".into(), Value::Object(st));
        }
        let Some(loops) = r.get("loops").and_then(Value::as_array) else { return Err(bad("model.sketch.text.bad_outlines")) };
        if loops.len() > 20000 {
            return Err(bad("model.sketch.text.bad_outlines"));
        }
        let mut out_loops: Vec<Value> = Vec::new();
        for l in loops {
            let Some(fl) = jv::as_arr(Some(l)) else { return Err(bad("model.sketch.text.bad_outlines")) };
            if fl.len() % 2 != 0 || fl.len() < 6 || fl.len() > 200_000 || fl.iter().any(|v| num_ok(Some(v)).is_none()) {
                return Err(bad("model.sketch.text.bad_outlines"));
            }
            out_loops.push(Value::Array(fl.clone()));
        }
        o.insert("loops".into(), Value::Array(out_loops));
        out.push(Value::Object(o));
    }
    let total_points: usize = out.iter().map(|r| jv::arr(r.get("loops")).iter().map(|l| jv::arr(Some(l)).len() / 2).sum::<usize>()).sum();
    if total_points > MAX_POINTS {
        return Err(bad("model.sketch.text.too_big"));
    }
    if !out.is_empty() {
        jv::set(sk, "texts", Value::Array(out));
    }
    Ok(())
}

/// The loops of every text of a sketch, as `profile()` wants them.
pub fn all_text_loops(sk: &Value) -> Vec<TextLoop> {
    let mut out: Vec<TextLoop> = Vec::new();
    for rec in jv::arr(sk.get("texts")) {
        let id = js::str_of(rec.get("id"));
        for (i, lp) in text_loops(rec).into_iter().enumerate() {
            out.push(TextLoop { id: id.clone(), n: i, points: lp });
        }
    }
    out
}

/// 0.14 MW.550: does a sketch text carry kerning, letter spacing or equal-width figures?
pub fn uses_text_spacing(part: &Value) -> bool {
    jv::arr(part.get("features")).iter().any(|f| {
        jv::is_str(f.get("type"), "sketch")
            && jv::arr(f.get("sketch").and_then(|s| s.get("texts")))
                .iter()
                .any(|r| jv::truthy(r.get("kern")) || jv::truthy(r.get("tracking")) || jv::truthy(r.get("tabular")))
    })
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

    fn outer_hole() -> Vec<Vec<f64>> {
        vec![vec![0.0, 0.0, 10.0, 0.0, 10.0, 10.0, 0.0, 10.0], vec![4.0, 4.0, 4.0, 6.0, 6.0, 6.0, 6.0, 4.0]]
    }

    #[test]
    fn stencil_loops_bridge_a_hole_and_keep_the_bars() {
        let flat = outer_hole();
        let one = stencil_loops(&flat, 1.5, 1, 0.0);
        let want: Value = serde_json::from_str(
            r#"{"loops":[[4.25,10,0,10,0,0,10,0,10,10,5.75,10,5.75,6,6,6,6,4,4,4,4,6,4.25,6]],"bars":[[5.75,10,4.25,10,4.25,6,5.75,6]],"bridged":1,"skipped":0,"reasons":[]}"#,
        )
        .unwrap_or(Value::Null);
        assert!(approx(&one.to_json(), &want, 1e-9), "{}", jv::stringify(&one.to_json()));
        let two = stencil_loops(&flat, 1.5, 2, 90.0);
        let want_two: Value = serde_json::from_str(
            r#"{"loops":[[10,5.75,10,10,0,10,0,5.75,4,5.75,4,6,6,6,6,5.75],[0,4.25,0,0,10,0,10,4.25,6,4.25,6,4,4,4,4,4.25]],"bars":[[0,5.75,0,4.25,4,4.25,4,5.75],[10,4.25,10,5.75,6,5.75,6,4.25]],"bridged":1,"skipped":0,"reasons":[]}"#,
        )
        .unwrap_or(Value::Null);
        assert!(approx(&two.to_json(), &want_two, 1e-9), "{}", jv::stringify(&two.to_json()));
        // no width: the loops come back as they were, with the reason
        let bad = stencil_loops(&flat, 0.0, 1, 0.0);
        assert_eq!((bad.bridged, bad.loops.clone(), bad.reasons.clone()), (0, flat.clone(), vec!["width".to_string()]));
        assert!(self_crossing(&[[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]]));
        assert!(!self_crossing(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]));
    }

    #[test]
    fn text_loops_place_and_bridge_the_record() {
        let rec = json!({
            "id": "t1", "text": "O", "font": "sans", "size": 10, "x": 20, "y": 5, "angle": 30, "align": "left",
            "loops": [[0, 0, 10, 0, 10, 10, 0, 10], [4, 4, 4, 6, 6, 6, 6, 4]],
            "stencil": {"width": 1.5, "count": 1, "angle": 0}
        });
        let loops = text_loops(&rec);
        assert_eq!(loops.len(), 1);
        let want: Value = serde_json::from_str(
            r#"[[[18.680607966083866,15.785254037844387],[15,13.660254037844387],[20,5],[28.66025403784439,10],[23.66025403784439,18.66025403784439],[19.979646071760524,16.53525403784439],[21.979646071760524,13.071152422706632],[22.196152422706632,13.196152422706632],[23.196152422706632,11.464101615137755],[21.464101615137753,10.464101615137755],[20.464101615137753,12.196152422706632],[20.680607966083866,12.321152422706632]]]"#,
        )
        .unwrap_or(Value::Null);
        let got: Value = Value::Array(loops.iter().map(|l| Value::Array(l.iter().map(|p| jv::pt2(*p)).collect())).collect());
        assert!(approx(&got, &want, 1e-9), "{}", jv::stringify(&got));
        let box_ = text_box(&rec).unwrap_or([f64::NAN; 4]);
        assert!((box_[0] - 15.0).abs() < 1e-9 && (box_[1] - 5.0).abs() < 1e-9);
        assert!((box_[2] - 28.66025403784439).abs() < 1e-9 && (box_[3] - 18.66025403784439).abs() < 1e-9);
        assert!(!text_hit(&rec, [20.0, 5.0], 0.0));
        assert!(!text_hit(&rec, [100.0, 100.0], 0.0));
        // a point on the outline is a hit within a tolerance
        assert!(text_hit(&rec, [15.0, 13.660254037844387], 0.1));
        let all = all_text_loops(&json!({"texts": [rec]}));
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].id.as_str(), all[0].n, all[0].points.len()), ("t1", 0, 12));
        assert!(stencil_of(&rec).is_some());
        let plain = json!({"id": "t2", "text": "A", "loops": [[0, 0, 1, 0, 1, 1]]});
        assert!(stencil_of(&plain).is_none());
        assert!(text_by_id(&json!({"texts": [rec]}), "t1").is_some());
        assert!(text_by_id(&json!({"texts": [rec]}), "zz").is_none());
        let mut sk = json!({"texts": [rec]});
        assert_eq!(remove_texts(&mut sk, &["t1".to_string()]), 1);
        assert!(sk.get("texts").is_none());
        assert!(!uses_text_spacing(&json!({"features": [{"type": "sketch", "sketch": {"texts": [{"x": 1}]}}]})));
        assert!(uses_text_spacing(&json!({"features": [{"type": "sketch", "sketch": {"texts": [{"kern": true}]}}]})));
    }

    #[test]
    fn text_loops_are_profile_loops_bounds_and_chains() {
        let rec = json!({
            "id": "t1", "text": "O", "font": "sans", "size": 10, "x": 0, "y": 0, "angle": 0, "align": "left",
            "loops": [[0, 0, 10, 0, 10, 10, 0, 10], [4, 4, 4, 6, 6, 6, 6, 4]]
        });
        let sk = json!({"seq": 1, "entities": [], "constraints": [], "texts": [rec]});
        let pr = crate::sketch::profile(&sk, 64.0).unwrap_or_default();
        assert_eq!(pr.loops.len(), 2);
        assert_eq!(pr.curves, vec![("t1".to_string(), 0), ("t1".to_string(), 1)]);
        assert_eq!(crate::sketch::bounds(&sk), Some([0.0, 0.0, 10.0, 10.0]));
        assert!((crate::sketch::extent(&sk) - 10.0).abs() < 1e-12);
        let chains = crate::thin_region::chains_of(&sk, true).unwrap_or_default();
        assert_eq!(chains.len(), 2);
        assert!(chains.iter().all(|c| c.closed));
        assert_eq!(chains[0].segs.first().map(|s| s.id.as_str()), Some("t1.0.0"));
        assert_eq!(chains[1].segs.first().map(|s| s.id.as_str()), Some("t1.1.0"));
        assert!(crate::thin_region::chains_of(&sk, false).unwrap_or_default().is_empty());
    }

    #[test]
    fn read_texts_cleans_the_records_and_refuses_bad_ones() {
        let raw = json!({
            "seq": 3, "entities": [], "constraints": [],
            "texts": [
                {"id": "t1", "text": "Hi", "font": "sans", "bold": true, "italic": true, "size": 10, "x": 5, "y": 6,
                 "angle": 30, "align": "center", "kern": true, "tracking": 12, "tabular": true,
                 "stencil": {"width": 1.2, "count": 2, "angle": 45, "height": 3}, "loops": [[0, 0, 1, 0, 1, 1]]},
                {"id": "t2", "text": "x", "font": "mono", "size": 2, "x": 0, "y": 0, "align": "left", "loops": [[0, 0, 2, 0, 2, 2]]}
            ]
        });
        let sk = crate::sketch::read_sketch(Some(&raw)).unwrap_or(Value::Null);
        assert_eq!(
            jv::stringify(&sk),
            r##"{"seq":3,"entities":[],"constraints":[],"texts":[{"id":"t1","text":"Hi","font":"sans","bold":true,"italic":true,"kern":true,"tracking":12,"tabular":true,"size":10,"x":5,"y":6,"angle":30,"align":"center","stencil":{"width":1.2,"count":2,"angle":45,"height":3},"loops":[[0,0,1,0,1,1]]},{"id":"t2","text":"x","font":"mono","size":2,"x":0,"y":0,"angle":0,"align":"left","loops":[[0,0,2,0,2,2]]}]}"##
        );
        let err = |texts: Value| -> Option<String> {
            crate::sketch::read_sketch(Some(&json!({"seq": 1, "entities": [], "constraints": [], "texts": texts}))).err()
        };
        let bad = |k: &str| Some(t(k, &[]));
        assert_eq!(
            err(json!([{"id": "t1", "text": 5, "font": "sans", "size": 1, "x": 0, "y": 0, "align": "left", "loops": []}])),
            bad("model.sketch.text.bad_words")
        );
        assert_eq!(
            err(json!([{"id": "t1", "text": "a", "font": "comic", "size": 1, "x": 0, "y": 0, "align": "left", "loops": []}])),
            bad("model.sketch.text.bad_font")
        );
        assert_eq!(
            err(json!([{"id": "t1", "text": "a", "font": "sans", "size": 0, "x": 0, "y": 0, "align": "left", "loops": []}])),
            bad("model.sketch.text.bad_size")
        );
        assert_eq!(
            err(json!([{"id": "t1", "text": "a", "font": "sans", "size": 1, "x": 0, "y": "q", "align": "left", "loops": []}])),
            bad("model.sketch.text.bad_place")
        );
        assert_eq!(
            err(json!([{"id": "t1", "text": "a", "font": "sans", "size": 1, "x": 0, "y": 0, "align": "top", "loops": []}])),
            bad("model.sketch.text.bad_align")
        );
        assert_eq!(
            err(json!([{"id": "t1", "text": "a", "font": "sans", "size": 1, "x": 0, "y": 0, "align": "left", "kern": "yes", "loops": []}])),
            bad("model.sketch.text.bad")
        );
        assert_eq!(
            err(
                json!([{"id": "t1", "text": "a", "font": "sans", "size": 1, "x": 0, "y": 0, "align": "left", "tracking": 300, "loops": []}])
            ),
            bad("model.sketch.text.bad")
        );
        assert_eq!(
            err(
                json!([{"id": "t1", "text": "a", "font": "sans", "size": 1, "x": 0, "y": 0, "align": "left", "stencil": {"width": 1, "count": 3}, "loops": []}])
            ),
            bad("model.sketch.text.bad_stencil")
        );
        assert_eq!(
            err(json!([{"id": "t1", "text": "a", "font": "sans", "size": 1, "x": 0, "y": 0, "align": "left", "loops": [[0, 0, 1]]}])),
            bad("model.sketch.text.bad_outlines")
        );
        assert_eq!(err(json!({})), bad("model.sketch.text.bad"));
        // no texts key and an empty list leave the sketch without texts
        let sk =
            crate::sketch::read_sketch(Some(&json!({"seq": 1, "entities": [], "constraints": [], "texts": []}))).unwrap_or(Value::Null);
        assert!(sk.get("texts").is_none());
        // a text id is claimed in the sketch's id space: it may not repeat an entity's id
        let dup = json!({"seq": 1, "entities": [{"id": "p1", "type": "point", "x": 0, "y": 0}], "constraints": [],
            "texts": [{"id": "p1", "text": "a", "font": "sans", "size": 1, "x": 0, "y": 0, "align": "left", "loops": []}]});
        assert_eq!(crate::sketch::read_sketch(Some(&dup)).err(), Some(t("model.sketch.file.bad_id", &[])));
    }
}
