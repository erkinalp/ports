//! convex-hull.js (0.13 MW.105): the convex hull of a cloud of points, and the box round it — the maths behind Wrap.
//! Ported from `modelcraft-v0.14.0/app/convex-hull.js`: weld equal points on a grid, start from a tetrahedron of
//! extreme points, add the furthest outside point of a face, remove the faces it sees and fill the hole; merge the
//! faces on one plane and fan each into a flat polygon, dropping points that only lie on an edge.

use std::collections::{HashMap, HashSet};

use crate::js;
use crate::vec::{P3, cross, dot, len, sub};

pub const MAX_POINTS: usize = 400_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HullStats {
    pub size: [f64; 3],
    pub volume: f64,
    pub triangles: usize,
    pub points_in: usize,
    pub points_welded: usize,
    pub points_on_hull: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HullResult {
    pub ok: bool,
    pub code: Option<&'static str>,
    pub tris: Vec<[P3; 3]>,
    pub stats: HullStats,
}

fn err(code: &'static str) -> HullResult {
    HullResult { ok: false, code: Some(code), tris: Vec::new(), stats: HullStats::default() }
}

fn read_points(points: &[f64]) -> Vec<P3> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i.saturating_add(2) < points.len() {
        let x = points.get(i).copied().unwrap_or(f64::NAN);
        let y = points.get(i.saturating_add(1)).copied().unwrap_or(f64::NAN);
        let z = points.get(i.saturating_add(2)).copied().unwrap_or(f64::NAN);
        if x.is_finite() && y.is_finite() && z.is_finite() {
            out.push([x, y, z]);
        }
        i = i.saturating_add(3);
    }
    out
}

fn box_of(p: &[P3]) -> (P3, P3) {
    let mut mn = [f64::INFINITY; 3];
    let mut mx = [f64::NEG_INFINITY; 3];
    for q in p {
        for k in 0..3 {
            if q[k] < mn[k] {
                mn[k] = q[k];
            }
            if q[k] > mx[k] {
                mx[k] = q[k];
            }
        }
    }
    (mn, mx)
}

fn volume_of(tris: &[[P3; 3]]) -> f64 {
    let mut v = 0.0;
    for t in tris {
        v += dot(t[0], cross(t[1], t[2]));
    }
    v / 6.0
}

fn weld(p: &[P3], eps: f64) -> Vec<P3> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for q in p {
        let k =
            format!("{},{},{}", js::num_str(js::round(q[0] / eps)), js::num_str(js::round(q[1] / eps)), js::num_str(js::round(q[2] / eps)));
        if seen.insert(k) {
            out.push(*q);
        }
    }
    out
}

fn pt(p: &[P3], i: usize) -> P3 {
    p.get(i).copied().unwrap_or([0.0; 3])
}

#[derive(Clone)]
struct F {
    v: [usize; 3],
    n: P3,
    d: f64,
    out: Vec<usize>,
    live: bool,
}

fn dist(f: &F, p: &[P3], i: usize) -> f64 {
    dot(f.n, pt(p, i)) - f.d
}

fn make_face(faces: &mut Vec<F>, p: &[P3], a: usize, b: usize, c: usize) -> usize {
    let pa = pt(p, a);
    let pb = pt(p, b);
    let pc = pt(p, c);
    let mut n = cross(sub(pb, pa), sub(pc, pa));
    let l = len(n);
    if l > 0.0 {
        n = [n[0] / l, n[1] / l, n[2] / l];
    }
    faces.push(F { v: [a, b, c], n, d: dot(n, pa), out: Vec::new(), live: true });
    faces.len().saturating_sub(1)
}

fn link(edges: &mut HashMap<(usize, usize), usize>, faces: &[F], fi: usize) {
    let Some(f) = faces.get(fi) else { return };
    let [a, b, c] = f.v;
    edges.insert((a, b), fi);
    edges.insert((b, c), fi);
    edges.insert((c, a), fi);
}

fn unlink(edges: &mut HashMap<(usize, usize), usize>, faces: &[F], fi: usize) {
    let Some(f) = faces.get(fi) else { return };
    let [a, b, c] = f.v;
    edges.remove(&(a, b));
    edges.remove(&(b, c));
    edges.remove(&(c, a));
}

fn root(par: &mut [usize], mut i: usize) -> usize {
    let mut guard = 0usize;
    while guard < 1_000_000 {
        let pi = par.get(i).copied().unwrap_or(i);
        if pi == i {
            return i;
        }
        let pp = par.get(pi).copied().unwrap_or(pi);
        if let Some(x) = par.get_mut(i) {
            *x = pp;
        }
        i = pp;
        guard += 1;
    }
    i
}

fn set_next(next: &mut Vec<(usize, usize)>, x: usize, y: usize) {
    if let Some(e) = next.iter_mut().find(|(k, _)| *k == x) {
        e.1 = y;
    } else {
        next.push((x, y));
    }
}

/// `hullTris(points, {eps})`.
pub fn hull_tris(points: &[f64], eps: Option<f64>) -> HullResult {
    let raw = read_points(points);
    if raw.is_empty() {
        return err("empty");
    }
    let (bmin, bmax) = box_of(&raw);
    let diag = len(sub(bmax, bmin));
    let e = match eps {
        Some(x) if x > 0.0 => x,
        _ => {
            if diag > 0.0 {
                1e-7 * diag
            } else {
                1e-12
            }
        }
    };
    let p = weld(&raw, e);
    if p.len() > MAX_POINTS {
        return err("too-many");
    }
    if p.len() < 2 {
        return err("point");
    }
    let mut i0 = 0usize;
    let mut i1 = 0usize;
    {
        let mut ext: Vec<usize> = Vec::new();
        for k in 0..3 {
            let mut lo = 0usize;
            let mut hi = 0usize;
            for i in 1..p.len() {
                let pi = pt(&p, i);
                if pi[k] < pt(&p, lo)[k] {
                    lo = i;
                }
                if pi[k] > pt(&p, hi)[k] {
                    hi = i;
                }
            }
            ext.push(lo);
            ext.push(hi);
        }
        let mut best = -1.0f64;
        for &a in &ext {
            for &b in &ext {
                let d = len(sub(pt(&p, a), pt(&p, b)));
                if d > best {
                    best = d;
                    i0 = a;
                    i1 = b;
                }
            }
        }
        if best <= e {
            return err("point");
        }
    }
    let ax = sub(pt(&p, i1), pt(&p, i0));
    let axl = len(ax);
    let mut i2: Option<usize> = None;
    let mut best_d = e;
    for i in 0..p.len() {
        let d = len(cross(ax, sub(pt(&p, i), pt(&p, i0)))) / axl;
        if d > best_d {
            best_d = d;
            i2 = Some(i);
        }
    }
    let Some(i2) = i2 else { return err("line") };
    let mut nrm = cross(ax, sub(pt(&p, i2), pt(&p, i0)));
    let nl = len(nrm);
    if nl > 0.0 {
        nrm = [nrm[0] / nl, nrm[1] / nl, nrm[2] / nl];
    }
    let mut i3: Option<usize> = None;
    best_d = e;
    for i in 0..p.len() {
        let d = dot(nrm, sub(pt(&p, i), pt(&p, i0))).abs();
        if d > best_d {
            best_d = d;
            i3 = Some(i);
        }
    }
    let Some(i3) = i3 else { return err("flat") };

    let mut faces: Vec<F> = Vec::new();
    let p0 = pt(&p, i0);
    let p1 = pt(&p, i1);
    let p2 = pt(&p, i2);
    let p3 = pt(&p, i3);
    let mid = [(p0[0] + p1[0] + p2[0] + p3[0]) / 4.0, (p0[1] + p1[1] + p2[1] + p3[1]) / 4.0, (p0[2] + p1[2] + p2[2] + p3[2]) / 4.0];
    let mut edges: HashMap<(usize, usize), usize> = HashMap::new();
    let mut first: Vec<usize> = Vec::new();
    for [a, b, c] in [[i0, i1, i2], [i0, i1, i3], [i1, i2, i3], [i0, i2, i3]] {
        let pa = pt(&p, a);
        let pb = pt(&p, b);
        let pc = pt(&p, c);
        let n = cross(sub(pb, pa), sub(pc, pa));
        let (a, b, c) = if dot(n, sub(mid, pa)) > 0.0 { (a, c, b) } else { (a, b, c) };
        let fi = make_face(&mut faces, &p, a, b, c);
        first.push(fi);
    }
    for &fi in &first {
        link(&mut edges, &faces, fi);
    }
    let mut used: HashSet<usize> = HashSet::new();
    for x in [i0, i1, i2, i3] {
        used.insert(x);
    }
    let assign = |faces: &mut Vec<F>, list: &[usize], i: usize| {
        for &fi in list {
            let Some(f) = faces.get_mut(fi) else { continue };
            if f.live && dist(f, &p, i) > e {
                f.out.push(i);
                return;
            }
        }
    };
    for i in 0..p.len() {
        if !used.contains(&i) {
            assign(&mut faces, &first, i);
        }
    }
    let mut queue: Vec<usize> = faces.iter().enumerate().filter(|(_, f)| !f.out.is_empty()).map(|(i, _)| i).collect();
    while let Some(f0) = queue.pop() {
        if !faces.get(f0).is_some_and(|f| f.live && !f.out.is_empty()) {
            continue;
        }
        let mut pi = faces.get(f0).and_then(|f| f.out.first().copied()).unwrap_or(0);
        let mut pd = faces.get(f0).map_or(f64::NEG_INFINITY, |f| dist(f, &p, pi));
        if let Some(f) = faces.get(f0) {
            for &i in &f.out {
                let d = dist(f, &p, i);
                if d > pd {
                    pd = d;
                    pi = i;
                }
            }
        }
        let mut seen: Vec<usize> = vec![f0];
        let mut seen_set: HashSet<usize> = HashSet::new();
        seen_set.insert(f0);
        let mut stack: Vec<usize> = vec![f0];
        while let Some(fi) = stack.pop() {
            let vs = faces.get(fi).map_or([0usize; 3], |f| f.v);
            for (a, b) in [(vs[0], vs[1]), (vs[1], vs[2]), (vs[2], vs[0])] {
                if let Some(&g) = edges.get(&(b, a))
                    && !seen_set.contains(&g)
                    && faces.get(g).is_some_and(|gf| dist(gf, &p, pi) > e)
                {
                    seen_set.insert(g);
                    seen.push(g);
                    stack.push(g);
                }
            }
        }
        let mut horizon: Vec<(usize, usize)> = Vec::new();
        for &fi in &seen {
            let vs = faces.get(fi).map_or([0usize; 3], |f| f.v);
            for (x, y) in [(vs[0], vs[1]), (vs[1], vs[2]), (vs[2], vs[0])] {
                let g = edges.get(&(y, x));
                if g.map_or(true, |g| !seen_set.contains(g)) {
                    horizon.push((x, y));
                }
            }
        }
        let mut orphans: Vec<usize> = Vec::new();
        for &fi in &seen {
            let out = faces.get(fi).map_or(Vec::new(), |f| f.out.clone());
            for i in out {
                if i != pi {
                    orphans.push(i);
                }
            }
            if let Some(f) = faces.get_mut(fi) {
                f.live = false;
            }
            unlink(&mut edges, &faces, fi);
        }
        let mut fresh: Vec<usize> = Vec::new();
        for &(x, y) in &horizon {
            fresh.push(make_face(&mut faces, &p, x, y, pi));
        }
        for &fi in &fresh {
            link(&mut edges, &faces, fi);
        }
        for &o in &orphans {
            assign(&mut faces, &fresh, o);
        }
        for &fi in &fresh {
            if faces.get(fi).is_some_and(|f| !f.out.is_empty()) {
                queue.push(fi);
            }
        }
    }
    let live: Vec<usize> = faces.iter().enumerate().filter(|(_, f)| f.live).map(|(i, _)| i).collect();
    for &fi in &live {
        let vs = faces.get(fi).map_or([0usize; 3], |f| f.v);
        for (x, y) in [(vs[0], vs[1]), (vs[1], vs[2]), (vs[2], vs[0])] {
            if !edges.contains_key(&(y, x)) {
                return err("degenerate");
            }
        }
    }
    let mut gid: HashMap<usize, usize> = HashMap::new();
    for (i, &fi) in live.iter().enumerate() {
        gid.insert(fi, i);
    }
    let mut par: Vec<usize> = (0..live.len()).collect();
    for &fi in &live {
        let vs = faces.get(fi).map_or([0usize; 3], |f| f.v);
        for (x, y) in [(vs[0], vs[1]), (vs[1], vs[2]), (vs[2], vs[0])] {
            if let Some(&g) = edges.get(&(y, x)) {
                let same_normal = match (faces.get(fi), faces.get(g)) {
                    (Some(a), Some(b)) => {
                        let dx = a.n[0] - b.n[0];
                        let dy = a.n[1] - b.n[1];
                        let dz = a.n[2] - b.n[2];
                        (dx * dx + dy * dy + dz * dz).sqrt() < 1e-9
                    }
                    _ => false,
                };
                if same_normal {
                    let fgi = gid.get(&fi).copied().unwrap_or(0);
                    let ggi = gid.get(&g).copied().unwrap_or(0);
                    let a = root(&mut par, fgi);
                    let b = root(&mut par, ggi);
                    if let Some(slot) = par.get_mut(a) {
                        *slot = b;
                    }
                }
            }
        }
    }
    let group = |par: &mut [usize], gid: &HashMap<usize, usize>, fi: usize| -> usize {
        let pos = gid.get(&fi).copied().unwrap_or(0);
        root(par, pos)
    };
    let mut touch: HashMap<usize, HashSet<usize>> = HashMap::new();
    for &fi in &live {
        let g = group(&mut par, &gid, fi);
        let vs = faces.get(fi).map_or([0usize; 3], |f| f.v);
        for v in vs {
            touch.entry(v).or_default().insert(g);
        }
    }
    let corner = |v: usize| touch.get(&v).is_some_and(|s| s.len() >= 3);
    let mut by_group: Vec<(usize, Vec<usize>)> = Vec::new();
    for &fi in &live {
        let g = group(&mut par, &gid, fi);
        if let Some(e) = by_group.iter_mut().find(|(k, _)| *k == g) {
            e.1.push(fi);
        } else {
            by_group.push((g, vec![fi]));
        }
    }
    let mut tris: Vec<[P3; 3]> = Vec::new();
    let mut hull_pts: HashSet<usize> = HashSet::new();
    for (g, fs) in &by_group {
        if fs.len() == 1
            && let Some(f) = fs.first().and_then(|fi| faces.get(*fi))
            && f.v.iter().all(|&v| corner(v))
        {
            tris.push([pt(&p, f.v[0]), pt(&p, f.v[1]), pt(&p, f.v[2])]);
            for &v in &f.v {
                hull_pts.insert(v);
            }
            continue;
        }
        let mut next: Vec<(usize, usize)> = Vec::new();
        for &fi in fs {
            let vs = faces.get(fi).map_or([0usize; 3], |f| f.v);
            for (x, y) in [(vs[0], vs[1]), (vs[1], vs[2]), (vs[2], vs[0])] {
                let boundary = match edges.get(&(y, x)) {
                    None => true,
                    Some(&t) => group(&mut par, &gid, t) != *g,
                };
                if boundary {
                    set_next(&mut next, x, y);
                }
            }
        }
        let Some(start) = next.first().map(|(x, _)| *x) else { return err("degenerate") };
        let mut loopv: Vec<usize> = Vec::new();
        let mut cur: Option<usize> = Some(start);
        loop {
            let Some(cv) = cur else { break };
            loopv.push(cv);
            let nxt = next.iter().find(|(x, _)| *x == cv).map(|(_, y)| *y);
            match nxt {
                None => break,
                Some(y) if y == start => break,
                Some(y) => {
                    if loopv.len() > next.len() {
                        break;
                    }
                    cur = Some(y);
                }
            }
        }
        let cs: Vec<usize> = loopv.into_iter().filter(|&v| corner(v)).collect();
        if cs.len() < 3 {
            return err("degenerate");
        }
        let mut k = 1usize;
        while k + 1 < cs.len() {
            tris.push([pt(&p, cs[0]), pt(&p, cs[k]), pt(&p, cs[k + 1])]);
            k += 1;
        }
        for &v in &cs {
            hull_pts.insert(v);
        }
    }
    let (wmin, wmax) = box_of(&p);
    let stats = HullStats {
        size: [wmax[0] - wmin[0], wmax[1] - wmin[1], wmax[2] - wmin[2]],
        volume: volume_of(&tris),
        triangles: tris.len(),
        points_in: raw.len(),
        points_welded: p.len(),
        points_on_hull: hull_pts.len(),
    };
    HullResult { ok: true, code: None, tris, stats }
}

/// `boxTris(points, margin)`: the 12 triangles of the axis-aligned box, grown by margin on every side.
pub fn box_tris(points: &[f64], margin: f64) -> HullResult {
    let raw = read_points(points);
    if raw.is_empty() {
        return err("empty");
    }
    let m = if margin.is_finite() && margin > 0.0 { margin } else { 0.0 };
    let (mn, mx) = box_of(&raw);
    let lo = [mn[0] - m, mn[1] - m, mn[2] - m];
    let hi = [mx[0] + m, mx[1] + m, mx[2] + m];
    let diag = len(sub(mx, mn));
    let e = if diag > 0.0 { 1e-7 * diag } else { 1e-12 };
    if m == 0.0 && (0..3).any(|k| hi[k] - lo[k] <= e) {
        return err("flat");
    }
    let c = |i: usize| -> P3 {
        [if i & 1 != 0 { hi[0] } else { lo[0] }, if i & 2 != 0 { hi[1] } else { lo[1] }, if i & 4 != 0 { hi[2] } else { lo[2] }]
    };
    let quads = [[0usize, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]];
    let mut tris: Vec<[P3; 3]> = Vec::with_capacity(12);
    for q in quads {
        tris.push([c(q[0]), c(q[1]), c(q[2])]);
        tris.push([c(q[0]), c(q[2]), c(q[3])]);
    }
    let stats = HullStats {
        size: [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]],
        volume: volume_of(&tris),
        triangles: 12,
        points_in: raw.len(),
        points_welded: raw.len(),
        points_on_hull: 8,
    };
    HullResult { ok: true, code: None, tris, stats }
}
