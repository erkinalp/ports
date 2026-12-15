//! wood-joint.js (0.13 MW.106) — a tenon and its mortise, a housing or a rebate between two boards that meet. This
//! slice ports `findSeat`: each board's triangles, flat ends and flat sides, the seat frame and outlines, and the
//! refusal codes apart/not-flat/overlap/open/no-swap. `jointSolids` (the boolean tenon/housing/rebate) is left open.
//! Ported from `modelcraft-v0.14.0/app/wood-joint.js`.

use std::collections::{HashMap, HashSet};

use crate::error::Res;
use crate::gridbin::BoolOps;
use crate::vec::{P3, add, cross, dot, len, mul, norm, sub};

type Tri = [[f64; 3]; 3];
type P2 = [f64; 2];
const WELD: f64 = 1e-7;

/// What findSeat asks of the boolean kernel: the volume of the intersection of the two boards (0 when apart).
pub trait SeatOps {
    fn overlap_volume(&mut self, a: &[Tri], b: &[Tri]) -> Res<f64>;
}

#[derive(Clone, Debug, PartialEq)]
pub struct SeatPlane {
    pub n: P3,
    pub u: P3,
    pub v: P3,
    pub o: P3,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub u0: f64,
    pub u1: f64,
    pub v0: f64,
    pub v1: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub tongue: char,
    pub plane: SeatPlane,
    pub outline: Vec<P2>,
    pub host_outline: Vec<P2>,
    pub area: f64,
    pub rect: Option<Rect>,
    pub ambiguous: bool,
    pub eps: f64,
    pub size: f64,
    pub tongues_available: usize,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SeatOpts {
    pub eps: Option<f64>,
    pub swap: bool,
}

fn bounds(lists: &[&[Tri]]) -> (P3, P3, P3, f64) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for ts in lists {
        for tri in *ts {
            for p in tri {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
    }
    let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0, (lo[2] + hi[2]) / 2.0];
    let size = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2)).sqrt();
    (lo, hi, mid, size)
}

#[derive(Clone, Debug)]
struct Side {
    n: P3,
    d: f64,
    area: f64,
    loops: Vec<Vec<P3>>,
}
#[derive(Clone, Debug)]
struct Info {
    tri: Tri,
    n: P3,
    d: f64,
    area: f64,
}

fn vkey(p: P3) -> (i64, i64, i64) {
    ((p[0] / WELD).round() as i64, (p[1] / WELD).round() as i64, (p[2] / WELD).round() as i64)
}

fn flat_sides(tris: &[Tri], eps: f64) -> Vec<Side> {
    let mut infos: Vec<Info> = Vec::new();
    for tri in tris {
        let c = cross(sub(tri[1], tri[0]), sub(tri[2], tri[0]));
        let a2 = len(c);
        if a2 < 1e-18 {
            continue;
        }
        let n = [c[0] / a2, c[1] / a2, c[2] / a2];
        infos.push(Info { tri: *tri, n, d: dot(n, tri[0]), area: a2 / 2.0 });
    }
    struct Group {
        n: P3,
        d: f64,
        tris: Vec<Info>,
    }
    let mut groups: Vec<Group> = Vec::new();
    for t in infos {
        let gi = groups.iter().position(|q| dot(q.n, t.n) > 1.0 - 1e-9 && t.tri.iter().all(|p| (dot(q.n, *p) - q.d).abs() <= eps));
        match gi {
            Some(i) => {
                if let Some(g) = groups.get_mut(i) {
                    g.tris.push(t);
                }
            }
            None => groups.push(Group { n: t.n, d: t.d, tris: vec![t] }),
        }
    }
    let mut sides: Vec<Side> = Vec::new();
    for g in &groups {
        let mut parent: Vec<usize> = (0..g.tris.len()).collect();
        fn find(parent: &mut Vec<usize>, mut x: usize) -> usize {
            while parent.get(x).copied().unwrap_or(x) != x {
                let p = parent.get(x).copied().unwrap_or(x);
                let gp = parent.get(p).copied().unwrap_or(p);
                if let Some(slot) = parent.get_mut(x) {
                    *slot = gp;
                }
                x = gp;
            }
            x
        }
        let mut owner: HashMap<((i64, i64, i64), (i64, i64, i64)), usize> = HashMap::new();
        for (k, t) in g.tris.iter().enumerate() {
            for e in 0..3 {
                let a = vkey(t.tri[e]);
                let b = vkey(t.tri[(e + 1) % 3]);
                let key = if a < b { (a, b) } else { (b, a) };
                if let Some(&o) = owner.get(&key) {
                    let fa = find(&mut parent, k);
                    let fb = find(&mut parent, o);
                    if let Some(slot) = parent.get_mut(fa) {
                        *slot = fb;
                    }
                } else {
                    owner.insert(key, k);
                }
            }
        }
        let mut comps: HashMap<usize, Vec<usize>> = HashMap::new();
        for k in 0..g.tris.len() {
            let r = find(&mut parent, k);
            comps.entry(r).or_default().push(k);
        }
        for comp in comps.values() {
            let mut area = 0.0;
            let mut dir: HashMap<((i64, i64, i64), (i64, i64, i64)), ((i64, i64, i64), (i64, i64, i64))> = HashMap::new();
            let mut pt: HashMap<(i64, i64, i64), P3> = HashMap::new();
            for &k in comp {
                if let Some(t) = g.tris.get(k) {
                    area += t.area;
                    for e in 0..3 {
                        let p = t.tri[e];
                        let q = t.tri[(e + 1) % 3];
                        let a = vkey(p);
                        let b = vkey(q);
                        pt.insert(a, p);
                        pt.insert(b, q);
                        dir.insert((a, b), (a, b));
                    }
                }
            }
            let mut next: HashMap<(i64, i64, i64), Vec<(i64, i64, i64)>> = HashMap::new();
            for (a, b) in dir.values() {
                if !dir.contains_key(&(*b, *a)) {
                    next.entry(*a).or_default().push(*b);
                }
            }
            let mut used: HashSet<((i64, i64, i64), (i64, i64, i64))> = HashSet::new();
            let mut loops: Vec<Vec<P3>> = Vec::new();
            for (a0, bs) in &next {
                for b0 in bs {
                    if used.contains(&(*a0, *b0)) {
                        continue;
                    }
                    let mut lp: Vec<(i64, i64, i64)> = vec![*a0];
                    let (mut a, mut b) = (*a0, *b0);
                    let mut guard = 0;
                    while guard < 100_000 {
                        guard += 1;
                        used.insert((a, b));
                        if b == *a0 {
                            break;
                        }
                        lp.push(b);
                        let cand: Vec<(i64, i64, i64)> =
                            next.get(&b).cloned().unwrap_or_default().into_iter().filter(|c| !used.contains(&(b, *c))).collect();
                        if cand.is_empty() {
                            break;
                        }
                        a = b;
                        b = cand[0];
                    }
                    if b == *a0 && lp.len() >= 3 {
                        let pts: Vec<P3> = lp.iter().filter_map(|k| pt.get(k).copied()).collect();
                        loops.push(pts);
                    }
                }
            }
            sides.push(Side { n: g.n, d: g.d, area, loops });
        }
    }
    sides
}

fn poly_area(p: &[P2]) -> f64 {
    let mut s = 0.0;
    for i in 0..p.len() {
        let a = p[i];
        let b = p[(i + 1) % p.len()];
        s += a[0] * b[1] - b[0] * a[1];
    }
    s / 2.0
}
fn clean_poly(p_in: &[P2], eps: f64) -> Vec<P2> {
    let mut p = p_in.to_vec();
    let mut changed = true;
    while changed && p.len() > 3 {
        changed = false;
        for i in 0..p.len() {
            let a = p[(i + p.len() - 1) % p.len()];
            let b = p[i];
            let c = p[(i + 1) % p.len()];
            let l = (c[0] - a[0]).hypot(c[1] - a[1]);
            if l < eps || ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / l <= eps {
                p.remove(i);
                changed = true;
                break;
            }
        }
    }
    p
}
fn dist_seg(p: P2, a: P2, b: P2) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}
fn dist_boundary(p: P2, poly: &[P2]) -> f64 {
    let mut m = f64::INFINITY;
    for i in 0..poly.len() {
        m = m.min(dist_seg(p, poly[i], poly[(i + 1) % poly.len()]));
    }
    m
}
fn in_poly(p: P2, poly: &[P2]) -> bool {
    let mut c = false;
    let mut j = poly.len().saturating_sub(1);
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[j];
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            c = !c;
        }
        j = i;
    }
    c
}
fn inside_or_on(p: P2, poly: &[P2], eps: f64) -> bool {
    dist_boundary(p, poly) <= eps || in_poly(p, poly)
}
fn outline_inside(small: &[P2], big: &[P2], eps: f64) -> bool {
    for i in 0..small.len() {
        let a = small[i];
        let b = small[(i + 1) % small.len()];
        if !inside_or_on(a, big, eps) || !inside_or_on([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], big, eps) {
            return false;
        }
    }
    true
}
pub fn rect_of_public(poly: &[P2], eps: f64) -> Option<Rect> {
    rect_of(poly, eps)
}
fn rect_of(poly: &[P2], eps: f64) -> Option<Rect> {
    if poly.len() != 4 {
        return None;
    }
    let us: Vec<f64> = poly.iter().map(|p| p[0]).collect();
    let vs: Vec<f64> = poly.iter().map(|p| p[1]).collect();
    let u0 = us.iter().copied().fold(f64::INFINITY, f64::min);
    let u1 = us.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let v0 = vs.iter().copied().fold(f64::INFINITY, f64::min);
    let v1 = vs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let axis = poly
        .iter()
        .all(|p| ((p[0] - u0).abs() <= eps || (p[0] - u1).abs() <= eps) && ((p[1] - v0).abs() <= eps || (p[1] - v1).abs() <= eps));
    if axis { Some(Rect { u0, u1, v0, v1 }) } else { None }
}
fn frame_for(n: P3) -> (P3, P3) {
    let rf = if n[2].abs() > 0.9 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] };
    let dn = dot(n, rf);
    let v = norm([rf[0] - n[0] * dn, rf[1] - n[1] * dn, rf[2] - n[2] * dn]);
    let u = cross(v, n);
    (u, v)
}
fn to2(fr: &SeatPlane, p: P3) -> P2 {
    let d = sub(p, fr.o);
    [dot(d, fr.u), dot(d, fr.v)]
}

/// `findSeat(trisA, trisB, {eps, swap, M})` → the seat frame and outlines, or a refusal code.
pub fn find_seat(tris_a: &[Tri], tris_b: &[Tri], o: &SeatOpts, ops: Option<&mut dyn SeatOps>) -> Result<Seat, &'static str> {
    let (_, _, mid, size) = bounds(&[tris_a, tris_b]);
    let eps = o.eps.unwrap_or((1e-6_f64).max(1e-4 * size));
    if tris_a.is_empty() || tris_b.is_empty() {
        return Err("not-flat");
    }
    let sides_a = flat_sides(tris_a, eps);
    let sides_b = flat_sides(tris_b, eps);
    let side_ok = |s: &Side| !s.loops.is_empty();
    let sides_a: Vec<Side> = sides_a.into_iter().filter(side_ok).collect();
    let sides_b: Vec<Side> = sides_b.into_iter().filter(side_ok).collect();
    if let Some(ops) = ops {
        match ops.overlap_volume(tris_a, tris_b) {
            Ok(vol) => {
                if vol > eps * size * size * 0.02 {
                    return Err("overlap");
                }
            }
            Err(_) => return Err("open"),
        }
    }
    if sides_a.is_empty() || sides_b.is_empty() {
        return Err("not-flat");
    }
    let _ = mid;
    struct Cand {
        who: char,
        fr: SeatPlane,
        mine2: Vec<P2>,
        host2: Vec<P2>,
        area: f64,
    }
    let mut cands: Vec<Cand> = Vec::new();
    let mut touching = false;
    let pairs: [(&[Side], &[Side], char); 2] = [(&sides_a, &sides_b, 'a'), (&sides_b, &sides_a, 'b')];
    for (mine, other, who) in pairs {
        for s in mine {
            for h in other {
                if dot(s.n, h.n) > -(1.0 - 1e-9) {
                    continue;
                }
                let h0 = h.loops.first().and_then(|l| l.first()).copied().unwrap_or([0.0; 3]);
                if (dot(s.n, h0) - s.d).abs() > eps {
                    continue;
                }
                let (u, v) = frame_for(s.n);
                let fr = SeatPlane { n: s.n, u, v, o: s.loops.first().and_then(|l| l.first()).copied().unwrap_or([0.0; 3]) };
                let big = |loops: &Vec<Vec<P3>>| -> Option<Vec<P2>> {
                    let mut all: Vec<Vec<P2>> = loops
                        .iter()
                        .map(|l| clean_poly(&l.iter().map(|p| to2(&fr, *p)).collect::<Vec<_>>(), eps))
                        .filter(|l| l.len() >= 3)
                        .collect();
                    all.sort_by(|a, b| poly_area(b).abs().partial_cmp(&poly_area(a).abs()).unwrap_or(core::cmp::Ordering::Equal));
                    all.into_iter().next()
                };
                let (Some(mut mine2), Some(mut host2)) = (big(&s.loops), big(&h.loops)) else { continue };
                if poly_area(&mine2) < 0.0 {
                    mine2.reverse();
                }
                if poly_area(&host2) < 0.0 {
                    host2.reverse();
                }
                let near = mine2.iter().any(|p| inside_or_on(*p, &host2, eps)) || host2.iter().any(|p| inside_or_on(*p, &mine2, eps));
                if near {
                    touching = true;
                }
                if !outline_inside(&mine2, &host2, eps) {
                    continue;
                }
                cands.push(Cand { who, fr, mine2, host2, area: s.area });
            }
        }
    }
    if cands.is_empty() {
        return Err(if touching { "not-flat" } else { "apart" });
    }
    let mut order: Vec<usize> = (0..cands.len()).collect();
    order.sort_by(|&i, &j| cands[i].area.partial_cmp(&cands[j].area).unwrap_or(core::cmp::Ordering::Equal).then(i.cmp(&j)));
    let first = order[0];
    let mut ambiguous = order.len() > 1
        && (cands[order[1]].area - cands[first].area).abs() <= 1e-9 * cands[first].area
        && cands[order[1]].who == cands[first].who;
    let mut pick_idx = first;
    if order.len() > 1 && (cands[order[1]].area - cands[first].area).abs() <= 1e-9 * cands[first].area {
        ambiguous = true;
    }
    if o.swap {
        let other = order.iter().copied().find(|&i| cands[i].who != cands[first].who);
        match other {
            Some(i) => {
                pick_idx = i;
                ambiguous = false;
            }
            None => return Err("no-swap"),
        }
    }
    let pick = &cands[pick_idx];
    let mut frame = pick.fr.clone();
    let mut mine2 = pick.mine2.clone();
    let mut host2 = pick.host2.clone();
    let mut rect = rect_of(&mine2, eps);
    if rect.is_none() && mine2.len() == 4 {
        let e: Vec<P2> = (0..4)
            .map(|i| {
                let p = mine2[i];
                let q = mine2[(i + 1) % 4];
                [q[0] - p[0], q[1] - p[1]]
            })
            .collect();
        let mut sq = true;
        for i in 0..4 {
            let a = e[i];
            let b = e[(i + 1) % 4];
            if (a[0] * b[0] + a[1] * b[1]).abs() > eps * a[0].hypot(a[1]) * 4.0 {
                sq = false;
            }
        }
        if sq {
            let mut k = 0usize;
            for i in 1..4 {
                if e[i][0].hypot(e[i][1]) > e[k][0].hypot(e[k][1]) + eps {
                    k = i;
                }
            }
            let ux3 = {
                let l = e[k][0].hypot(e[k][1]);
                [e[k][0] / l, e[k][1] / l, 0.0]
            };
            let nu = [
                pick.fr.u[0] * ux3[0] + pick.fr.v[0] * ux3[1],
                pick.fr.u[1] * ux3[0] + pick.fr.v[1] * ux3[1],
                pick.fr.u[2] * ux3[0] + pick.fr.v[2] * ux3[1],
            ];
            frame = SeatPlane { n: pick.fr.n, u: nu, v: cross(pick.fr.n, nu), o: pick.fr.o };
            let re = |poly: &[P2]| -> Vec<P2> {
                poly.iter()
                    .map(|p| {
                        let w = [
                            pick.fr.o[0] + pick.fr.u[0] * p[0] + pick.fr.v[0] * p[1],
                            pick.fr.o[1] + pick.fr.u[1] * p[0] + pick.fr.v[1] * p[1],
                            pick.fr.o[2] + pick.fr.u[2] * p[0] + pick.fr.v[2] * p[1],
                        ];
                        to2(&frame, w)
                    })
                    .collect()
            };
            mine2 = re(&mine2);
            host2 = re(&host2);
            rect = rect_of(&mine2, eps);
        }
    }
    let tongues: HashSet<char> = cands.iter().map(|c| c.who).collect();
    Ok(Seat {
        tongue: pick.who,
        plane: frame,
        outline: mine2,
        host_outline: host2,
        area: pick.area,
        rect,
        ambiguous,
        eps,
        size,
        tongues_available: tongues.len(),
    })
}

// jointSolids is not here yet; keep the BoolOps import meaningful for the next slice
#[allow(dead_code)]
fn _later(_o: &mut dyn BoolOps, _a: P3, _b: P3) -> P3 {
    add(_a, mul(norm(sub(_b, _a)), 1.0))
}
