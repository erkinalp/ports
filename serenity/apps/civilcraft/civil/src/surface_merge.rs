//! surface-merge.js — how overlapping design objects become ONE proposed surface (0.12 #2167). The pure part here:
//! the merge record and its cleaning (`state.merge`), the grading order (`orderOf`, `sortItems`), the clip shapes that
//! apply to an item (`clipsFor`), the point and line geometry (dedupe, crossings, `splitRuns`, `keyhole`), the cut edge
//! without step slivers (`edgesNoWalls`), ownership (`owned`) and what of a line is still drawn (`visibleRuns`,
//! `clipBreaklines`). The patch clipping itself (`clipPatch`, needs the polygon boolean ops and `sections.js`) and the
//! grading / project integration await those modules; see docs/gaps.md.

use crate::geo::{P2, PZ};
use crate::js::{J, arr, fin, hypot, jnum, numf, round, slice16, strip_controls, trim, truthy};
use crate::re;
use crate::tin::Surface;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

pub const STEP: f64 = 0.02;
pub const GAP: f64 = 0.05;
const MAX_CLIPS: usize = 200;

/// The area methods that give a height (not a count, not the kriging error) — `AREA_METHODS` of `gridding.js`.
pub const AREA_METHODS: [&str; 12] =
    ["idw", "nearest", "movavg", "shepard", "natural", "polyreg", "localpoly", "rbf", "mincurv", "kriging", "cokriging", "abos"];

fn ok_id(v: &str) -> bool {
    crate::js::test(re!("^[A-Za-z][A-Za-z0-9_.:-]{0,39}$"), v)
}

/// `cleanAreaGrid(g)` (untrusted): a clip's own way of building the existing ground inside its shape.
pub fn clean_area_grid(g: Option<&Value>) -> Option<Value> {
    let g = g?.as_object()?;
    let method = g.get("method").and_then(Value::as_str)?;
    if !AREA_METHODS.contains(&method) {
        return None;
    }
    let mut m = Map::new();
    m.insert("method".into(), Value::String(method.to_string()));
    if let Some(v) = fin(g.get("power")).filter(|v| *v > 0.0) {
        m.insert("power".into(), jnum(v.min(10.0)));
    }
    if let Some(v) = fin(g.get("q")).filter(|v| *v > 0.0) {
        m.insert("q".into(), jnum(v.min(100.0)));
    }
    if let Some(v) = fin(g.get("acc")).filter(|v| *v >= 0.0) {
        m.insert("acc".into(), jnum(v.min(100.0)));
    }
    Some(Value::Object(m))
}

/// `cleanMerge(obj)` → `{ order, clips }` | null (untrusted: the project file).
pub fn clean_merge(obj: Option<&Value>) -> Option<Value> {
    let obj = obj?.as_object()?;
    let mut order = Map::new();
    if let Some(ord) = obj.get("order").and_then(Value::as_object) {
        for (k, v) in ord.iter().take(5000) {
            if let Some(x) = fin(Some(v))
                && ok_id(k)
                && x.abs() <= 1e6
                && x != 0.0
            {
                order.insert(k.clone(), jnum(round(x * 1000.0) / 1000.0));
            }
        }
    }
    let mut clips: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let raw: Vec<Value> = arr(obj.get("clips")).iter().take(MAX_CLIPS).cloned().collect();
    for c in &raw {
        let Some(c) = c.as_object() else { continue };
        let id = crate::js::string_of(c.get("id"));
        if !crate::js::test(re!("^cl\\d+$"), &id) || seen.contains(&id) {
            continue;
        }
        let Some(shape) = c.get("shape").and_then(Value::as_object) else { continue };
        let kind = shape.get("kind").and_then(Value::as_str).unwrap_or("");
        if !["feature", "parcel", "pad", "group"].contains(&kind) {
            continue;
        }
        let sid = shape.get("id").and_then(Value::as_str).unwrap_or("");
        if !ok_id(sid) {
            continue;
        }
        seen.insert(id.clone());
        let targets: Option<Vec<Value>> = match c.get("targets") {
            Some(Value::Array(a)) => {
                let mut tids: Vec<Value> = Vec::new();
                let mut tseen: HashSet<String> = HashSet::new();
                for t in a {
                    if let Some(s) = t.as_str()
                        && ok_id(s)
                        && tseen.insert(s.to_string())
                    {
                        tids.push(Value::String(s.to_string()));
                        if tids.len() >= 200 {
                            break;
                        }
                    }
                }
                if tids.is_empty() { None } else { Some(tids) }
            }
            _ => None,
        };
        let name = slice16(trim(&strip_controls(&crate::js::string_or_empty(c.get("name")), " ")), 80);
        let mode = match c.get("mode").and_then(Value::as_str) {
            Some("in") => "in",
            Some("ground") => "ground",
            _ => "out",
        };
        let mut m = Map::new();
        m.insert("id".into(), Value::String(id.clone()));
        m.insert("name".into(), Value::String(if name.is_empty() { id.clone() } else { name }));
        let mut sh = Map::new();
        sh.insert("kind".into(), Value::String(kind.to_string()));
        sh.insert("id".into(), Value::String(sid.to_string()));
        m.insert("shape".into(), Value::Object(sh));
        m.insert("mode".into(), Value::String(mode.to_string()));
        m.insert(
            "targets".into(),
            match targets {
                Some(t) => Value::Array(t),
                None => Value::Null,
            },
        );
        if let Some(g) = clean_area_grid(c.get("grid")) {
            m.insert("grid".into(), g);
        }
        clips.push(Value::Object(m));
    }
    if order.is_empty() && clips.is_empty() {
        return None;
    }
    Some(json!({ "order": Value::Object(order), "clips": clips }))
}

/// `orderOf(merge, id)`.
pub fn order_of(merge: &Value, id: &str) -> f64 {
    merge.get("order").and_then(|o| o.get(id)).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(0.0)
}

/// `sortItems(items, merge)`: lowest order first, stable; open breaklines (overlays) stay last.
pub fn sort_items(items: &[Value], merge: &Value) -> Vec<Value> {
    let has_order = merge.get("order").and_then(Value::as_object).is_some_and(|o| !o.is_empty());
    if !has_order {
        return items.to_vec();
    }
    let mut body: Vec<(usize, Value)> = Vec::new();
    let mut tail: Vec<Value> = Vec::new();
    for (i, x) in items.iter().enumerate() {
        if x.get("kind").and_then(Value::as_str) == Some("breakline") {
            tail.push(x.clone());
        } else {
            body.push((i, x.clone()));
        }
    }
    body.sort_by(|a, b| {
        let ida = crate::js::string_of(a.1.get("id"));
        let idb = crate::js::string_of(b.1.get("id"));
        let d = order_of(merge, &ida) - order_of(merge, &idb);
        if d != 0.0 && !d.is_nan() { crate::js::ord(d) } else { a.0.cmp(&b.0) }
    });
    let mut out: Vec<Value> = body.into_iter().map(|(_, v)| v).collect();
    out.extend(tail);
    out
}

/// The clip shapes that apply to an item: `keep` (mode `in`), `out` and the clip ids.
#[derive(Clone, Debug, Default)]
pub struct Clips {
    pub keep: Vec<Vec<P2>>,
    pub out: Vec<Vec<P2>>,
    pub ids: Vec<String>,
}
impl Clips {
    pub fn j(&self) -> Value {
        let ring = |r: &Vec<P2>| Value::Array(r.iter().map(|p| json!({ "x": p.x, "y": p.y })).collect());
        json!({
            "keep": Value::Array(self.keep.iter().map(ring).collect()),
            "out": Value::Array(self.out.iter().map(ring).collect()),
            "ids": self.ids.iter().map(|s| Value::String(s.clone())).collect::<Vec<_>>(),
        })
    }
}
fn dedupe_p2(pts: &[P2]) -> Vec<P2> {
    let mut out: Vec<P2> = Vec::new();
    for p in pts {
        if p.x.is_finite()
            && p.y.is_finite()
            && (out.is_empty() || hypot(p.x - out.last().map_or(0.0, |q| q.x), p.y - out.last().map_or(0.0, |q| q.y)) > 1e-9)
        {
            out.push(*p);
        }
    }
    if out.len() > 1 {
        let first = out.first().copied().unwrap_or_default();
        let last = out.last().copied().unwrap_or_default();
        if hypot(first.x - last.x, first.y - last.y) <= 1e-9 {
            out.pop();
        }
    }
    out
}

/// `clipsFor(merge, id, shapeOf, alsoIds)`: the keep and out shapes that apply to `id` (never its own outline).
pub fn clips_for(merge: &Value, id: &str, shape_of: &dyn Fn(&Value) -> Option<Vec<P2>>, also_ids: &[String]) -> Option<Clips> {
    let mut keep: Vec<Vec<P2>> = Vec::new();
    let mut out: Vec<Vec<P2>> = Vec::new();
    let mut ids: Vec<String> = Vec::new();
    let mut mine: Vec<String> = vec![id.to_string()];
    mine.extend(also_ids.iter().cloned());
    for c in arr(merge.get("clips")) {
        if c.get("mode").and_then(Value::as_str) == Some("ground") {
            continue;
        }
        if let Some(targets) = c.get("targets").filter(|t| truthy(Some(t))) {
            let tarr = arr(Some(targets));
            if !mine.iter().any(|x| tarr.iter().any(|t| t.as_str() == Some(x.as_str()))) {
                continue;
            }
        }
        let shape = c.get("shape").cloned().unwrap_or(Value::Null);
        let skind = shape.get("kind").and_then(Value::as_str).unwrap_or("");
        let sid = shape.get("id").and_then(Value::as_str).unwrap_or("");
        if skind != "parcel" && sid == id {
            continue;
        }
        let s = dedupe_p2(&shape_of(&shape).unwrap_or_default());
        if s.len() < 3 || !(poly_area_p2(&s).abs() > 1e-9) {
            continue;
        }
        if c.get("mode").and_then(Value::as_str) == Some("in") {
            keep.push(s);
        } else {
            out.push(s);
        }
        ids.push(crate::js::string_of(c.get("id")));
    }
    if ids.is_empty() { None } else { Some(Clips { keep, out, ids }) }
}

fn poly_area_p2(s: &[P2]) -> f64 {
    let mut a = 0.0;
    let n = s.len();
    for i in 0..n {
        let p = s.get(i).copied().unwrap_or_default();
        let q = s.get((i + 1) % n).copied().unwrap_or_default();
        a += p.x * q.y - q.x * p.y;
    }
    a / 2.0
}

// ------------------------------------------------------------------------------------------------------------ geometry

fn seg_dist(p: P2, a: P2, b: P2) -> f64 {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let l = dx * dx + dy * dy;
    let u = if l != 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    hypot(p.x - a.x - dx * u, p.y - a.y - dy * u)
}
fn near_ring(p: P2, ring: &[P2], tol: f64) -> bool {
    let n = ring.len();
    for i in 0..n {
        let a = ring.get(i).copied().unwrap_or_default();
        let b = ring.get((i + 1) % n).copied().unwrap_or_default();
        if seg_dist(p, a, b) <= tol {
            return true;
        }
    }
    false
}
#[allow(dead_code)]
fn near_rings(p: P2, rings: &[Vec<P2>], tol: f64) -> bool {
    rings.iter().any(|r| near_ring(p, r, tol))
}
fn bbox_of(rings: &[Vec<P2>]) -> [f64; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for r in rings {
        for p in r {
            x0 = x0.min(p.x);
            x1 = x1.max(p.x);
            y0 = y0.min(p.y);
            y1 = y1.max(p.y);
        }
    }
    [x0, y0, x1, y1]
}
fn boxes_meet(a: [f64; 4], b: [f64; 4], pad: f64) -> bool {
    a[0] <= b[2] + pad && b[0] <= a[2] + pad && a[1] <= b[3] + pad && b[1] <= a[3] + pad
}

/// Where a→b crosses the rings' edges: u along a→b (0..1 exclusive), ring, edge and v along the edge, sorted by u.
#[derive(Clone, Copy, Debug)]
pub struct Cross {
    pub u: f64,
    pub r: usize,
    pub e: usize,
    pub v: f64,
}

fn crossings(a: PZ, b: PZ, rings: &[Vec<P2>]) -> Vec<Cross> {
    let mut out: Vec<Cross> = Vec::new();
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    for (r, ring) in rings.iter().enumerate() {
        let n = ring.len();
        for e in 0..n {
            let c = ring.get(e).copied().unwrap_or_default();
            let d = ring.get((e + 1) % n).copied().unwrap_or_default();
            let ex = d.x - c.x;
            let ey = d.y - c.y;
            let den = dx * ey - dy * ex;
            if den.abs() < 1e-15 {
                continue;
            }
            let u = ((c.x - a.x) * ey - (c.y - a.y) * ex) / den;
            let v = ((c.x - a.x) * dy - (c.y - a.y) * dx) / den;
            if u > 1e-12 && u < 1.0 - 1e-12 && (-1e-12..=1.0 + 1e-12).contains(&v) {
                out.push(Cross { u, r, e, v: v.clamp(0.0, 1.0) });
            }
        }
    }
    out.sort_by(|m, n| m.u.partial_cmp(&n.u).unwrap_or(std::cmp::Ordering::Equal));
    out
}

fn lerp(a: PZ, b: PZ, u: f64) -> PZ {
    let z = match (a.z.filter(|z| z.is_finite()), b.z.filter(|z| z.is_finite())) {
        (Some(az), Some(bz)) => Some(az + (bz - az) * u),
        _ => None,
    };
    PZ { x: a.x + (b.x - a.x) * u, y: a.y + (b.y - a.y) * u, z }
}

/// Options of [`split_runs`]: a trim distance and a listener for cuts at a kept piece's edge (with no trim).
pub struct SplitOpts<'a> {
    pub trim: f64,
    pub hit: Option<&'a mut dyn FnMut(&Cross, &PZ)>,
}
impl Default for SplitOpts<'_> {
    fn default() -> Self {
        SplitOpts { trim: 0.0, hit: None }
    }
}

/// A polyline cut at the rings' edges; the pieces whose middle passes `keep(x, y)` come back as runs.
pub fn split_runs(pts: &[PZ], rings: &[Vec<P2>], keep: &dyn Fn(f64, f64) -> bool, opts: SplitOpts<'_>) -> Vec<Vec<PZ>> {
    let SplitOpts { trim, mut hit } = opts;
    let mut out: Vec<Vec<PZ>> = Vec::new();
    let mut run: Vec<PZ> = Vec::new();
    let flush = |run: &mut Vec<PZ>, out: &mut Vec<Vec<PZ>>| {
        if run.len() >= 2 {
            out.push(std::mem::take(run));
        } else {
            run.clear();
        }
    };
    for i in 1..pts.len() {
        let a = pts.get(i - 1).copied().unwrap_or_default();
        let b = pts.get(i).copied().unwrap_or_default();
        let l = hypot(b.x - a.x, b.y - a.y);
        if !(l > 0.0) {
            continue;
        }
        let cs = crossings(a, b, rings);
        let mut us: Vec<f64> = vec![0.0];
        us.extend(cs.iter().map(|c| c.u));
        us.push(1.0);
        for k in 1..us.len() {
            let u0 = us.get(k - 1).copied().unwrap_or(f64::NAN);
            let u1 = us.get(k).copied().unwrap_or(f64::NAN);
            if u1 - u0 < 1e-12 {
                continue;
            }
            let um = (u0 + u1) / 2.0;
            if !keep(a.x + (b.x - a.x) * um, a.y + (b.y - a.y) * um) {
                flush(&mut run, &mut out);
                continue;
            }
            let cut0 = k > 1;
            let cut1 = k < us.len() - 1;
            let g = trim / l;
            let s0 = if cut0 { u0 + g } else { u0 };
            let s1 = if cut1 { u1 - g } else { u1 };
            if !(s1 - s0 > 1e-12) {
                flush(&mut run, &mut out);
                continue;
            }
            let p0 = if cut0 { lerp(a, b, s0) } else { a };
            let p1 = if cut1 { lerp(a, b, s1) } else { b };
            if cut0 || run.is_empty() {
                flush(&mut run, &mut out);
                run.push(p0);
                if cut0
                    && trim == 0.0
                    && let Some(h) = hit.as_mut()
                    && let Some(c) = cs.get(k - 2)
                {
                    h(c, &p0);
                }
            }
            run.push(p1);
            if cut1 {
                if trim == 0.0
                    && let Some(h) = hit.as_mut()
                    && let Some(c) = cs.get(k - 1)
                {
                    h(c, &p1);
                }
                flush(&mut run, &mut out);
            }
        }
    }
    flush(&mut run, &mut out);
    out
}

/// Holes joined to the outer ring by a two-way bridge: one outline an even-odd point-in-polygon test reads correctly.
pub fn keyhole(rings: &[Vec<P2>]) -> Vec<P2> {
    let Some(first) = rings.first() else { return Vec::new() };
    let mut outer: Vec<P2> = first.clone();
    let mut holes: Vec<(Vec<P2>, usize)> = rings
        .iter()
        .skip(1)
        .map(|h| {
            let mut k = 0usize;
            for i in 1..h.len() {
                if h.get(i).map(|p| p.x).unwrap_or(f64::NAN) > h.get(k).map(|p| p.x).unwrap_or(f64::NAN) {
                    k = i;
                }
            }
            (h.clone(), k)
        })
        .collect();
    holes.sort_by(|a, b| {
        let ax = a.0.get(a.1).map(|p| p.x).unwrap_or(f64::NAN);
        let bx = b.0.get(b.1).map(|p| p.x).unwrap_or(f64::NAN);
        bx.partial_cmp(&ax).unwrap_or(std::cmp::Ordering::Equal)
    });
    for (h, k) in holes {
        let Some(hp) = h.get(k).copied() else { continue };
        let mut best: Option<(usize, f64)> = None;
        let n = outer.len();
        for e in 0..n {
            let c = outer.get(e).copied().unwrap_or_default();
            let d = outer.get((e + 1) % n).copied().unwrap_or_default();
            if (c.y > hp.y) == (d.y > hp.y) {
                continue;
            }
            let x = c.x + ((hp.y - c.y) / (d.y - c.y)) * (d.x - c.x);
            if x >= hp.x - 1e-12 && best.is_none_or(|(_, bx)| x < bx) {
                best = Some((e, x));
            }
        }
        let Some((e, bx)) = best else { continue };
        let i_pt = P2 { x: bx, y: hp.y };
        let mut lp: Vec<P2> = h.iter().skip(k).cloned().collect();
        lp.extend(h.iter().take(k).cloned());
        lp.push(P2 { x: hp.x, y: hp.y });
        let mut next: Vec<P2> = Vec::new();
        next.extend(outer.iter().take(e + 1).cloned());
        next.push(i_pt);
        next.extend(lp);
        next.push(i_pt);
        next.extend(outer.iter().skip(e + 1).cloned());
        outer = next;
    }
    outer
}

/// The triangle edges of a surface WITHOUT the step at a clip edge: an edge is dropped when every triangle on it is
/// a step triangle (its shortest height is under `wall`). Pairs of vertex numbers.
pub fn edges_no_walls(s: &Surface, wall: f64) -> Vec<u32> {
    let nn = s.x.len() as u64;
    let mut order: Vec<(u64, bool)> = Vec::new();
    let mut at: HashMap<u64, usize> = HashMap::new();
    let mut k = 0usize;
    while k + 2 < s.tris.len() {
        let a = s.tris.get(k).copied().unwrap_or(0);
        let b = s.tris.get(k + 1).copied().unwrap_or(0);
        let c = s.tris.get(k + 2).copied().unwrap_or(0);
        let (ai, bi, ci) = (a as usize, b as usize, c as usize);
        let xa = s.x.g(ai);
        let ya = s.y.g(ai);
        let xb = s.x.g(bi);
        let yb = s.y.g(bi);
        let xc = s.x.g(ci);
        let yc = s.y.g(ci);
        let l0 = hypot(xa - xb, ya - yb);
        let l1 = hypot(xb - xc, yb - yc);
        let l2 = hypot(xc - xa, yc - ya);
        let a2 = ((xb - xa) * (yc - ya) - (xc - xa) * (yb - ya)).abs();
        let lmax = l0.max(l1).max(l2);
        let solid = !(lmax > 0.0) || a2 / lmax >= wall;
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let (uk, vk) = if u < v { (u64::from(u), u64::from(v)) } else { (u64::from(v), u64::from(u)) };
            let key = uk * nn + vk;
            if let Some(&idx) = at.get(&key) {
                if let Some(e) = order.get_mut(idx) {
                    e.1 = e.1 || solid;
                }
            } else {
                at.insert(key, order.len());
                order.push((key, solid));
            }
        }
        k += 3;
    }
    let mut out: Vec<u32> = Vec::new();
    for (key, ok) in order {
        if ok {
            let u = key / nn;
            let v = key % nn;
            out.push(u32::try_from(u).unwrap_or(0));
            out.push(u32::try_from(v).unwrap_or(0));
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------- who owns what

/// The outlines of item i that are its own and of the listed items graded after it.
#[derive(Clone, Debug, Default)]
pub struct Owned {
    pub mine: Vec<Vec<P2>>,
    pub later: Vec<Vec<P2>>,
}
impl Owned {
    pub fn j(&self) -> Value {
        let ring = |r: &Vec<P2>| Value::Array(r.iter().map(|p| json!({ "x": p.x, "y": p.y })).collect());
        json!({ "mine": Value::Array(self.mine.iter().map(ring).collect()), "later": Value::Array(self.later.iter().map(ring).collect()) })
    }
}

/// `owned(regions, owners, i, listed)`: a cell belongs to the LAST item whose outline holds it.
pub fn owned(regions: &[Option<Vec<P2>>], owners: &[usize], i: usize, listed: &dyn Fn(usize) -> bool) -> Owned {
    let mut out = Owned::default();
    for (k, r) in regions.iter().enumerate() {
        let Some(r) = r else { continue };
        let Some(&o) = owners.get(k) else { continue };
        if o == i {
            out.mine.push(r.clone());
        } else if o > i && listed(o) {
            out.later.push(r.clone());
        }
    }
    out
}

/// `visibleRuns(pts, closed, { own, later })`: what is left of a drawn line once the parts under later items (and,
/// with `own`, outside the item's own clipped outline) are taken away.
pub fn visible_runs(pts: &[PZ], closed: bool, own: Option<&[Vec<P2>]>, later: &[Vec<P2>]) -> Vec<Vec<PZ>> {
    let line: Vec<PZ> = if closed && pts.len() > 2 {
        let mut l = pts.to_vec();
        l.extend(pts.first().copied());
        l
    } else {
        pts.to_vec()
    };
    if line.len() < 2 {
        return Vec::new();
    }
    let lb: [f64; 4] = {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in &line {
            x0 = x0.min(p.x);
            x1 = x1.max(p.x);
            y0 = y0.min(p.y);
            y1 = y1.max(p.y);
        }
        [x0, y0, x1, y1]
    };
    let lat: Vec<Vec<P2>> = later.iter().filter(|r| boxes_meet(bbox_of(std::slice::from_ref(r)), lb, 0.0)).cloned().collect();
    if lat.is_empty() && own.is_none() {
        return vec![line];
    }
    let mut rings: Vec<Vec<P2>> = lat.clone();
    if let Some(own) = own {
        rings.extend(own.iter().cloned());
    }
    let keep = |x: f64, y: f64| -> bool {
        let p = P2 { x, y };
        if let Some(own) = own
            && !own.iter().any(|r| crate::tin::point_in_poly(x, y, r) || near_ring(p, r, 1e-4))
        {
            return false;
        }
        !lat.iter().any(|r| crate::tin::point_in_poly(x, y, r) && !near_ring(p, r, 1e-6))
    };
    split_runs(&line, &rings, &keep, SplitOpts::default())
}

fn pts_of(v: Option<&Value>) -> Vec<PZ> {
    arr(v)
        .iter()
        .map(|p| PZ { x: numf(p.get("x")), y: numf(p.get("y")), z: p.get("z").and_then(Value::as_f64).filter(|z| z.is_finite()) })
        .collect()
}
fn pts_json(run: &[PZ]) -> Value {
    Value::Array(run.iter().map(|p| p.j()).collect())
}

/// `clipBreaklines(pt, clip)`: the open design lines cut by a clip (runs inside every keep shape and outside every cut shape stay).
pub fn clip_breaklines(pt: &Value, clip: &Clips) -> Value {
    let mut bl: Vec<Value> = Vec::new();
    for b in arr(pt.get("breaklines")) {
        let mut runs: Vec<Vec<PZ>> = vec![pts_of(b.get("pts"))];
        for r in &clip.keep {
            runs = runs.into_iter().flat_map(|rn| visible_runs(&rn, false, Some(std::slice::from_ref(r)), &[])).collect();
        }
        let out_all: Vec<Vec<P2>> = clip.out.clone();
        runs = runs.into_iter().flat_map(|rn| visible_runs(&rn, false, None, &out_all)).collect();
        for rn in runs {
            if rn.len() >= 2 {
                let mut m = b.as_object().cloned().unwrap_or_default();
                m.insert("pts".into(), pts_json(&rn));
                bl.push(Value::Object(m));
            }
        }
    }
    let mut info = pt.get("info").and_then(Value::as_object).cloned().unwrap_or_default();
    info.insert("clip".into(), json!({ "by": clip.ids.iter().map(|s| Value::String(s.clone())).collect::<Vec<_>>() }));
    json!({ "breaklines": Value::Array(bl), "info": Value::Object(info) })
}

// ---------------------------------------------------------------------------------------------------------------- clipPatch

use crate::geo::P3;
use crate::gis_poly;
use crate::grading::Patch;
use crate::sections;
use crate::tin::{Breakline, ZPt};

fn bbox_p2(ring: &[P2]) -> [f64; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in ring {
        x0 = x0.min(p.x);
        x1 = x1.max(p.x);
        y0 = y0.min(p.y);
        y1 = y1.max(p.y);
    }
    [x0, y0, x1, y1]
}
fn in_box_p2(x: f64, y: f64, b: [f64; 4], pad: f64) -> bool {
    x >= b[0] - pad && x <= b[2] + pad && y >= b[1] - pad && y <= b[3] + pad
}
fn in_k(outer: &[P2], holes: &[Vec<P2>], x: f64, y: f64) -> bool {
    crate::tin::point_in_poly(x, y, outer) && !holes.iter().any(|h| crate::tin::point_in_poly(x, y, h))
}
fn dedupe_finite_p2(pts: &[P2]) -> Vec<P2> {
    let mut out: Vec<P2> = Vec::new();
    for p in pts {
        if p.x.is_finite()
            && p.y.is_finite()
            && (out.is_empty() || hypot(p.x - out.last().map_or(0.0, |q| q.x), p.y - out.last().map_or(0.0, |q| q.y)) > 1e-9)
        {
            out.push(*p);
        }
    }
    if out.len() > 1 {
        let (f, l) = (out.first().copied().unwrap_or_default(), out.last().copied().unwrap_or_default());
        if hypot(f.x - l.x, f.y - l.y) <= 1e-9 {
            out.pop();
        }
    }
    out
}
fn to_ring(pts: &[P2]) -> gis_poly::Ring {
    let mut r: gis_poly::Ring = pts.iter().map(|p| vec![p.x, p.y]).collect();
    if let Some(f) = r.first().cloned() {
        r.push(f);
    }
    r
}
fn ring_to_p2(r: &gis_poly::Ring) -> Vec<P2> {
    let pts: Vec<P2> =
        r.iter().map(|p| P2 { x: p.first().copied().unwrap_or(f64::NAN), y: p.get(1).copied().unwrap_or(f64::NAN) }).collect();
    dedupe_finite_p2(&pts)
}
fn p3_ring_to_p2(r: &[P3]) -> Vec<P2> {
    dedupe_finite_p2(&r.iter().map(|p| P2 { x: p.x, y: p.y }).collect::<Vec<_>>())
}
fn p2_ring_to_p3(r: &[P2]) -> Vec<P3> {
    r.iter().map(|p| P3 { x: p.x, y: p.y, z: 0.0 }).collect()
}
fn p2s_to_p3s(rings: &[Vec<P2>]) -> Vec<Vec<P3>> {
    rings.iter().map(|r| p2_ring_to_p3(r)).collect()
}

/// The `inside(p)` of a clipped piece: inside the outer ring, not in a hole, or within GAP of a ring.
pub fn clip_inside(rings: &[Vec<P3>], x: f64, y: f64) -> bool {
    let Some(first) = rings.first() else { return false };
    let outer = p3_ring_to_p2(first);
    let holes: Vec<Vec<P2>> = rings.iter().skip(1).map(|r| p3_ring_to_p2(r)).collect();
    let b = bbox_p2(&outer);
    let p = P2 { x, y };
    let all_rings: Vec<Vec<P2>> = std::iter::once(outer.clone()).chain(holes.iter().cloned()).collect();
    in_box_p2(x, y, b, GAP) && (in_box_p2(x, y, b, 0.0) && in_k(&outer, &holes, x, y) || near_rings(p, &all_rings, GAP))
}

/// `baseRuns(b)` of a clipped piece: the old ground's line cut to what is outside the clipped rings, stopping GAP short.
pub fn clip_base_runs(b: &Breakline, rings: &[Vec<P3>]) -> Vec<Breakline> {
    let Some(first) = rings.first() else { return vec![b.clone()] };
    let outer = p3_ring_to_p2(first);
    let holes: Vec<Vec<P2>> = rings.iter().skip(1).map(|r| p3_ring_to_p2(r)).collect();
    let b_ring: Vec<P2> = b.pts.iter().map(|p| P2 { x: p.x, y: p.y }).collect();
    let bb = bbox_p2(&b_ring);
    let box_o = bbox_p2(&outer);
    if !boxes_meet(bb, box_o, GAP) {
        return vec![b.clone()];
    }
    let ring_p2s: Vec<Vec<P2>> = std::iter::once(outer.clone()).chain(holes.iter().cloned()).collect();
    let out = |x: f64, y: f64| -> bool {
        let p = P2 { x, y };
        !in_box_p2(x, y, box_o, 1e-9) || (!(in_box_p2(x, y, box_o, 0.0) && in_k(&outer, &holes, x, y)) && !near_rings(p, &ring_p2s, 1e-9))
    };
    let pts: Vec<PZ> = b.pts.iter().map(|p| PZ { x: p.x, y: p.y, z: Some(p.z) }).collect();
    split_runs(&pts, &ring_p2s, &out, SplitOpts { trim: GAP, hit: None })
        .into_iter()
        .filter(|r| r.len() >= 2)
        .map(|r| Breakline {
            name: b.name.clone(),
            pts: r.iter().map(|p| P3 { x: p.x, y: p.y, z: p.z.unwrap_or(f64::NAN) }).collect(),
            from_group: b.from_group,
        })
        .collect()
}

#[derive(Clone, Debug)]
struct Hit {
    v: f64,
    x: f64,
    y: f64,
    z: f64,
}
#[derive(Clone, Debug)]
struct LineV {
    x: f64,
    y: f64,
    z: Option<f64>,
    nx: f64,
    ny: f64,
    n2: Option<(f64, f64)>,
}

/// `clipPatch(surf, pt, clip)`: the item's patch cut to `region ∩ keep − out`, with the clip edge's step.
pub fn clip_patch(surf: &Surface, pt: Patch, clip: &Clips) -> Patch {
    let Some(pt_region) = pt.region.clone() else { return pt };
    let region_p2 = p3_ring_to_p2(&pt_region);
    if region_p2.len() < 3 || (clip.keep.is_empty() && clip.out.is_empty()) || !pt.more.is_empty() {
        return pt;
    }
    let before = poly_area_p2(&region_p2).abs();
    let mut k: gis_poly::Multi = vec![vec![to_ring(&region_p2)]];
    for s in &clip.keep {
        if !k.is_empty() {
            k = gis_poly::intersect(&k, &vec![vec![to_ring(s)]]);
        }
    }
    for s in &clip.out {
        if !k.is_empty() {
            k = gis_poly::difference(&k, &vec![vec![to_ring(s)]]);
        }
    }
    let polys: Vec<Vec<Vec<P2>>> = k
        .iter()
        .map(|poly| poly.iter().map(ring_to_p2).filter(|r| r.len() >= 3).collect::<Vec<_>>())
        .filter(|p| !p.is_empty() && p.first().is_some_and(|r| poly_area_p2(r).abs() > 1e-9))
        .collect();
    let after = if polys.is_empty() { 0.0 } else { gis_poly::area(&k) };
    let mut info_obj = pt.info.as_object().cloned().unwrap_or_default();
    info_obj.insert(
        "clip".into(),
        json!({ "before": jnum(before), "after": jnum(after), "parts": polys.len(), "holes": polys.iter().map(|p| p.len() - 1).sum::<usize>(), "by": clip.ids.iter().map(|s| Value::String(s.clone())).collect::<Vec<_>>() }),
    );
    if polys.is_empty() || !(after > 1e-9) {
        let mut out = pt;
        out.region = None;
        out.points = Vec::new();
        out.breaklines = Vec::new();
        out.more = Vec::new();
        out.clip_rings = None;
        out.info = Value::Object(info_obj);
        return out;
    }
    if (before - after).abs() <= 1e-9 * before.max(1.0) && polys.len() == 1 && polys.first().is_some_and(|p| p.len() == 1) {
        return pt;
    }
    // the item's own surface: what the design's elevation is anywhere inside its outline
    let zpts: Vec<ZPt> = pt.points.iter().map(|p| ZPt { x: p.x, y: p.y, z: Some(p.z) }).collect();
    let local = crate::tin::build_surface(&zpts, &pt.breaklines, None, 0.0).surface;
    let zd = |x: f64, y: f64| -> Option<f64> { local.as_ref().and_then(|s| s.elevation_at(x, y, 1e-6)).filter(|z| z.is_finite()) };
    let zg = |x: f64, y: f64| -> Option<f64> { surf.elevation_at(x, y, 1e-6).filter(|z| z.is_finite()) };
    let mut pieces: Vec<Patch> = Vec::new();
    for rings in &polys {
        let outer = rings.first().cloned().unwrap_or_default();
        let holes: Vec<Vec<P2>> = rings.iter().skip(1).cloned().collect();
        let b = bbox_p2(&outer);
        let in_box = |x: f64, y: f64, pad: f64| in_box_p2(x, y, b, pad);
        let in_k_pt = |x: f64, y: f64| in_k(&outer, &holes, x, y);
        let keep_in = |x: f64, y: f64| -> bool {
            let p = P2 { x, y };
            in_box(x, y, 1e-6) && (in_box(x, y, 0.0) && in_k_pt(x, y) || near_rings(p, rings, 1e-6))
        };
        let mut hits: Vec<Vec<Vec<Hit>>> = rings.iter().map(|r| r.iter().map(|_| Vec::new()).collect()).collect();
        let mut bl: Vec<Breakline> = Vec::new();
        for br in &pt.breaklines {
            let pz: Vec<PZ> = br.pts.iter().map(|p| PZ { x: p.x, y: p.y, z: Some(p.z) }).collect();
            let mut hit = |c: &Cross, p: &PZ| {
                if let Some(z) = p.z.filter(|z| z.is_finite())
                    && let Some(rr) = hits.get_mut(c.r)
                    && let Some(ee) = rr.get_mut(c.e)
                {
                    ee.push(Hit { v: c.v, x: p.x, y: p.y, z });
                }
            };
            for run in split_runs(&pz, rings, &keep_in, SplitOpts { trim: 0.0, hit: Some(&mut hit) }) {
                bl.push(Breakline {
                    name: br.name.clone(),
                    pts: run.iter().map(|p| P3 { x: p.x, y: p.y, z: p.z.unwrap_or(f64::NAN) }).collect(),
                    from_group: br.from_group,
                });
            }
        }
        for (r_idx, ring) in rings.iter().enumerate() {
            let n = ring.len();
            if n < 3 {
                continue;
            }
            let is_clip: Vec<bool> = (0..n)
                .map(|e| {
                    let a = ring.get(e).copied().unwrap_or_default();
                    let bb = ring.get((e + 1) % n).copied().unwrap_or_default();
                    !near_ring(P2 { x: (a.x + bb.x) / 2.0, y: (a.y + bb.y) / 2.0 }, &region_p2, 1e-6)
                })
                .collect();
            if !is_clip.iter().any(|x| *x) {
                continue;
            }
            struct Chain {
                from: usize,
                count: usize,
                end: usize,
                closed: bool,
            }
            let mut chains: Vec<Chain> = Vec::new();
            if is_clip.iter().all(|x| *x) {
                chains.push(Chain { from: 0, count: n, end: 0, closed: true });
            } else {
                let mut s = 0usize;
                while s < n && is_clip.get(s).copied().unwrap_or(false) {
                    s += 1;
                }
                for k in 0..n {
                    let e = (s + k) % n;
                    if !is_clip.get(e).copied().unwrap_or(false) {
                        continue;
                    }
                    let extend = chains.last().is_some_and(|last| !last.closed && (last.from + last.count) % n == e && last.end == k);
                    if extend {
                        if let Some(last) = chains.last_mut() {
                            last.count += 1;
                            last.end = k + 1;
                        }
                    } else {
                        chains.push(Chain { from: e, count: 1, end: k + 1, closed: false });
                    }
                }
            }
            for ch in chains {
                let mut line: Vec<LineV> = Vec::new();
                for k in 0..ch.count {
                    let e = (ch.from + k) % n;
                    let a = ring.get(e).copied().unwrap_or_default();
                    let bb = ring.get((e + 1) % n).copied().unwrap_or_default();
                    let l = hypot(bb.x - a.x, bb.y - a.y);
                    if !(l > 0.0) {
                        continue;
                    }
                    let nx = (bb.y - a.y) / l;
                    let ny = -(bb.x - a.x) / l;
                    let mut vs: Vec<(f64, Option<Hit>)> = vec![(0.0, None), (1.0, None)];
                    let set_v = |vs: &mut Vec<(f64, Option<Hit>)>, key: f64, val: Option<Hit>| {
                        if let Some(slot) = vs.iter_mut().find(|(v, _)| *v == key) {
                            slot.1 = val;
                        } else {
                            vs.push((key, val));
                        }
                    };
                    for sf in [local.as_ref(), Some(surf)] {
                        let Some(sf) = sf else { continue };
                        for run in sections::surface_section(Some(sf), P2 { x: a.x, y: a.y }, P2 { x: bb.x, y: bb.y }, 0.0, 1.0) {
                            for q in run {
                                if q.o > 1e-9 && q.o < 1.0 - 1e-9 {
                                    set_v(&mut vs, q.o, None);
                                }
                            }
                        }
                    }
                    if let Some(hs) = hits.get(r_idx).and_then(|rr| rr.get(e)) {
                        for h in hs {
                            let mut dup = false;
                            for (v, slot) in vs.iter_mut() {
                                if ((*v - h.v) * l).abs() < 1e-4 {
                                    if slot.is_none() {
                                        *slot = Some(h.clone());
                                    }
                                    dup = true;
                                    break;
                                }
                            }
                            if !dup {
                                set_v(&mut vs, h.v, Some(h.clone()));
                            }
                        }
                    }
                    let mut keys: Vec<f64> = vs.iter().map(|(v, _)| *v).collect();
                    keys.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
                    let firm = |x: f64, vs: &Vec<(f64, Option<Hit>)>| -> bool {
                        x == 0.0 || x == 1.0 || vs.iter().find(|(v, _)| *v == x).is_some_and(|(_, h)| h.is_some())
                    };
                    let mut kept: Vec<f64> = Vec::new();
                    for v in keys {
                        if let Some(&prev) = kept.last()
                            && (v - prev) * l < 1e-3
                        {
                            if firm(v, &vs)
                                && !firm(prev, &vs)
                                && let Some(last) = kept.last_mut()
                            {
                                *last = v;
                            }
                            continue;
                        }
                        kept.push(v);
                    }
                    for v in kept {
                        if v == 0.0 && !line.is_empty() && k != 0 {
                            if let Some(last) = line.last_mut() {
                                last.n2 = Some((nx, ny));
                            }
                            continue;
                        }
                        let h = vs.iter().find(|(key, _)| *key == v).and_then(|(_, h)| h.clone());
                        let (x, y, z) = match &h {
                            Some(h) => (h.x, h.y, Some(h.z)),
                            None => (a.x + (bb.x - a.x) * v, a.y + (bb.y - a.y) * v, None),
                        };
                        line.push(LineV { x, y, z, nx, ny, n2: None });
                    }
                }
                if ch.closed && line.len() > 2 {
                    let last = line.pop();
                    if let (Some(f), Some(l)) = (line.first_mut(), last) {
                        f.n2 = Some((l.nx, l.ny));
                    }
                }
                let mut inner: Vec<P3> = Vec::new();
                let mut outer_l: Vec<P3> = Vec::new();
                for q in &line {
                    let mut z = q.z;
                    if z.is_none() {
                        z = zd(q.x, q.y);
                    }
                    if z.is_none() {
                        let mx = q.x - q.nx * STEP;
                        let my = q.y - q.ny * STEP;
                        z = zd(mx, my);
                    }
                    let Some(z) = z else { continue };
                    inner.push(P3 { x: q.x, y: q.y, z });
                    let (mut ox, mut oy) = (q.nx, q.ny);
                    if let Some((n2x, n2y)) = q.n2 {
                        let sx = q.nx + n2x;
                        let sy = q.ny + n2y;
                        let sl = hypot(sx, sy);
                        if sl > 1e-6 {
                            let c = ((q.nx * sx + q.ny * sy) / sl).max(0.5);
                            ox = sx / sl / c;
                            oy = sy / sl / c;
                        }
                    }
                    let px = q.x + ox * STEP;
                    let py = q.y + oy * STEP;
                    if in_k_pt(px, py) {
                        continue;
                    }
                    let g = zg(px, py);
                    if let Some(g) = g {
                        outer_l.push(P3 { x: px, y: py, z: g });
                    }
                }
                if ch.closed
                    && inner.len() > 2
                    && let Some(f) = inner.first().copied()
                {
                    inner.push(f);
                }
                if ch.closed
                    && outer_l.len() > 2
                    && let Some(f) = outer_l.first().copied()
                {
                    outer_l.push(f);
                }
                if inner.len() >= 2 {
                    bl.push(Breakline { name: "clip".into(), pts: inner, from_group: false });
                }
                if outer_l.len() >= 2 {
                    bl.push(Breakline { name: "clip-ground".into(), pts: outer_l, from_group: false });
                }
            }
        }
        let region_ring: Vec<P2> = if rings.len() > 1 { keyhole(rings) } else { outer.clone() };
        let pts_kept: Vec<P3> = pt.points.iter().copied().filter(|p| keep_in(p.x, p.y)).collect();
        pieces.push(Patch {
            problems: Vec::new(),
            region: Some(p2_ring_to_p3(&region_ring)),
            points: pts_kept,
            breaklines: bl,
            info: Value::Null,
            holes: Vec::new(),
            base_gap: 0.0,
            more: Vec::new(),
            clip_rings: Some(p2s_to_p3s(rings)),
        });
    }
    let mut it = pieces.into_iter();
    let mut first = it.next().unwrap_or_default();
    let rest: Vec<Patch> = it.collect();
    first.problems = pt.problems.clone();
    first.info = Value::Object(info_obj);
    let mut out = first;
    out.more = rest;
    out
}
