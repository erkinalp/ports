//! `mesh/pattern-skin.js` (0.14 MW.300) — the Pattern modifier: wireframe (struts and joints), perforated and honeycomb
//! skins (merged coplanar faces cut with a hole and given a thickness inward) and balls. Ported one-for-one from
//! `modelcraft-v0.14.0/app/mesh/pattern-skin.js`: PATTERN_KINDS, FACE_LIMIT, JOIN_LIMIT, facesOf, mergeFlat, dualOf,
//! estimate and pattern; the piece join goes through the app's mesh boolean (`gridbin::BoolOps`), as the JS calls
//! manifold-3d when the page has it loaded.

use std::collections::{HashMap, HashSet};

use crate::error::Res;
use crate::gridbin::BoolOps;
use crate::js;
use crate::jsmath::JsMath;
use crate::mesh_ws::{FL_SHARP, Mesh};
use serde_json::Value;

pub const PATTERN_KINDS: [&str; 4] = ["wireframe", "perforated", "honeycomb", "balls"];
pub const FACE_LIMIT: usize = 400_000;
pub const JOIN_LIMIT: usize = 3000;

type V3 = [f64; 3];
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn crs(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn nrm(a: V3) -> V3 {
    let l = js::hypot3(a[0], a[1], a[2]);
    if l > 0.0 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.0, 0.0, 0.0] }
}

/// A polygon soup: positions and live-face vertex lists.
#[derive(Clone, Debug, PartialEq)]
pub struct Polys {
    pub p: Vec<V3>,
    pub polys: Vec<Vec<i32>>,
}

/// `facesOf(mesh)`: the live faces as vertex-id lists, and its positions.
pub fn faces_of(mesh: &Mesh) -> Polys {
    let mut p = Vec::with_capacity(mesh.nv);
    for v in 0..mesh.nv {
        p.push(mesh.pos(v as i32));
    }
    let mut polys = Vec::new();
    for f in 0..mesh.nf {
        if mesh.face_dead(f as i32) {
            continue;
        }
        let cs = mesh.face_corners(f as i32);
        if cs.len() >= 3 {
            polys.push(cs.into_iter().map(|h| mesh.half_edge_vertex(h)).collect());
        }
    }
    Polys { p, polys }
}

/// A polygon's normal (Newell, not unit).
fn newell(p: &[V3], poly: &[i32]) -> V3 {
    let mut x = 0.0;
    let mut y = 0.0;
    let mut z = 0.0;
    for i in 0..poly.len() {
        let a = poly[i] as usize;
        let b = poly[(i + 1) % poly.len()] as usize;
        x += (p[a][1] - p[b][1]) * (p[a][2] + p[b][2]);
        y += (p[a][2] - p[b][2]) * (p[a][0] + p[b][0]);
        z += (p[a][0] - p[b][0]) * (p[a][1] + p[b][1]);
    }
    [x, y, z]
}

/// A directed edge's key (vertex ids below 2^30, as the JS `< 2^30` comment assumes).
fn dkey(a: i32, b: i32) -> i64 {
    i64::from(a) * 1_073_741_824 + i64::from(b)
}

/// `mergeFlat(P, faces, deg)`: coplanar neighbours merged into polygons when the region's border is one simple loop.
pub fn merge_flat(p: &[V3], faces: &[Vec<i32>], deg: f64) -> Vec<Vec<i32>> {
    let n = faces.len();
    let norms: Vec<V3> = faces.iter().map(|f| nrm(newell(p, f))).collect();
    let lim = (js::max(0.0, deg) * core::f64::consts::PI / 180.0).jcos();
    let mut at: HashMap<i64, usize> = HashMap::new();
    for (i, f) in faces.iter().enumerate() {
        for k in 0..f.len() {
            at.insert(dkey(f[k], f[(k + 1) % f.len()]), i);
        }
    }
    let mut reg = vec![-1i32; n];
    let mut out: Vec<Vec<usize>> = Vec::new();
    for s in 0..n {
        if reg[s] >= 0 {
            continue;
        }
        let mut members = vec![s];
        let r = out.len() as i32;
        reg[s] = r;
        let mut q = 0usize;
        while q < members.len() {
            let fi = members[q];
            q += 1;
            let f = &faces[fi];
            for k in 0..f.len() {
                let Some(&o) = at.get(&dkey(f[(k + 1) % f.len()], f[k])) else { continue };
                if reg[o] >= 0 {
                    continue;
                }
                if dot(norms[o], norms[s]) >= lim {
                    reg[o] = r;
                    members.push(o);
                }
            }
        }
        out.push(members);
    }
    let mut polys: Vec<Vec<i32>> = Vec::new();
    for members in &out {
        if members.len() > 1 {
            if let Some(loopv) = border_loop(faces, members, &at) {
                polys.push(loopv);
                continue;
            }
            for &m in members {
                polys.push(faces[m].clone());
            }
        } else {
            polys.push(faces[members[0]].clone());
        }
    }
    polys
}

fn border_loop(faces: &[Vec<i32>], members: &[usize], at: &HashMap<i64, usize>) -> Option<Vec<i32>> {
    let in_r: HashSet<usize> = members.iter().copied().collect();
    let mut next: HashMap<i32, i32> = HashMap::new();
    let mut order: Vec<i32> = Vec::new();
    let mut edges = 0usize;
    for &m in members {
        let f = &faces[m];
        for k in 0..f.len() {
            let a = f[k];
            let b = f[(k + 1) % f.len()];
            if let Some(&o) = at.get(&dkey(b, a))
                && in_r.contains(&o)
            {
                continue;
            }
            if next.contains_key(&a) {
                return None; // a pinch: two borders meet at a vertex
            }
            next.insert(a, b);
            order.push(a);
            edges += 1;
        }
    }
    if edges == 0 {
        return None;
    }
    let start = *order.first()?;
    let mut loopv = vec![start];
    let mut v = *next.get(&start)?;
    while v != start {
        if loopv.len() > edges {
            return None;
        }
        loopv.push(v);
        v = *next.get(&v)?;
    }
    if loopv.len() == edges { Some(loopv) } else { None }
}

/// `dualOf(P, polys)`: a point (the centre) per face and a cell round every vertex that has a full fan.
pub fn dual_of(p: &[V3], polys: &[Vec<i32>]) -> Polys {
    let mut at: HashMap<i64, usize> = HashMap::new();
    let mut fan: HashMap<i32, Vec<usize>> = HashMap::new();
    let mut fan_order: Vec<i32> = Vec::new();
    for (i, f) in polys.iter().enumerate() {
        for k in 0..f.len() {
            at.insert(dkey(f[k], f[(k + 1) % f.len()]), i);
            let v = f[k];
            if !fan.contains_key(&v) {
                fan.insert(v, Vec::new());
                fan_order.push(v);
            }
            if let Some(l) = fan.get_mut(&v) {
                l.push(i);
            }
        }
    }
    let mut q: Vec<V3> = vec![[0.0; 3]; polys.len()];
    for (i, f) in polys.iter().enumerate() {
        let n = f.len() as f64;
        for &v in f {
            q[i][0] += p[v as usize][0] / n;
            q[i][1] += p[v as usize][1] / n;
            q[i][2] += p[v as usize][2] / n;
        }
    }
    let mut cells: Vec<Vec<i32>> = Vec::new();
    for v in fan_order {
        let Some(list) = fan.get(&v) else { continue };
        let mut seq: Vec<usize> = Vec::new();
        let mut f = list[0];
        let mut returned = false;
        for _guard in 0..=list.len() {
            seq.push(f);
            let poly = &polys[f];
            let Some(k) = poly.iter().position(|x| *x == v) else {
                seq.clear();
                break;
            };
            let b = poly[(k + 1) % poly.len()];
            match at.get(&dkey(b, v)) {
                None => {
                    seq.clear();
                    break;
                }
                Some(&g) => {
                    f = g;
                    if f == list[0] {
                        returned = true;
                        break;
                    }
                }
            }
        }
        if !seq.is_empty() && seq.len() >= 3 && seq.len() == list.len() && returned {
            seq.reverse();
            cells.push(seq.into_iter().map(|x| x as i32).collect());
        }
    }
    Polys { p: q, polys: cells }
}

// ---- pieces: struts, joints, cubes ----

/// A triangle soup of closed pieces.
struct Soup {
    pos: Vec<f64>,
    tri: Vec<usize>,
    pieces: usize,
    starts: Vec<usize>,
}
impl Soup {
    fn new() -> Soup {
        Soup { pos: Vec::new(), tri: Vec::new(), pieces: 0, starts: Vec::new() }
    }
    fn begin(&mut self) {
        self.starts.push(self.tri.len());
    }
    fn add(&mut self, x: f64, y: f64, z: f64) -> usize {
        self.pos.push(x);
        self.pos.push(y);
        self.pos.push(z);
        self.pos.len() / 3 - 1
    }
    fn t(&mut self, a: usize, b: usize, c: usize) {
        self.tri.push(a);
        self.tri.push(b);
        self.tri.push(c);
    }
}

fn sphere_tris(seg: usize) -> usize {
    2 * seg * (seg.max(3).div_ceil(2) - 1)
}
fn prism_tris(sides: usize) -> usize {
    4 * sides - 4
}

fn sphere(s: &mut Soup, c: V3, r: f64, seg: usize) {
    s.begin();
    let rings = (seg as f64 / 2.0).ceil().max(3.0) as usize;
    let top = s.add(c[0], c[1], c[2] + r);
    let mut ids: Vec<Vec<usize>> = Vec::new();
    for i in 1..rings {
        let ph = core::f64::consts::PI * i as f64 / rings as f64;
        let z = ph.jcos() * r;
        let rr = ph.jsin() * r;
        let mut row = Vec::with_capacity(seg);
        for j in 0..seg {
            let th = 2.0 * core::f64::consts::PI * j as f64 / seg as f64;
            row.push(s.add(c[0] + rr * th.jcos(), c[1] + rr * th.jsin(), c[2] + z));
        }
        ids.push(row);
    }
    let bot = s.add(c[0], c[1], c[2] - r);
    for j in 0..seg {
        s.t(top, ids[0][j], ids[0][(j + 1) % seg]);
    }
    for i in 0..ids.len().saturating_sub(1) {
        for j in 0..seg {
            let a = ids[i][j];
            let b = ids[i][(j + 1) % seg];
            let c2 = ids[i + 1][(j + 1) % seg];
            let d = ids[i + 1][j];
            s.t(a, d, c2);
            s.t(a, c2, b);
        }
    }
    if let Some(last) = ids.last() {
        for j in 0..seg {
            s.t(bot, last[(j + 1) % seg], last[j]);
        }
    }
    s.pieces += 1;
}

fn cube(s: &mut Soup, c: V3, h: f64) {
    s.begin();
    let mut v = Vec::with_capacity(8);
    for i in 0..8 {
        let sx = if i & 1 != 0 { h } else { -h };
        let sy = if i & 2 != 0 { h } else { -h };
        let sz = if i & 4 != 0 { h } else { -h };
        v.push(s.add(c[0] + sx, c[1] + sy, c[2] + sz));
    }
    let mut q = |a: usize, b: usize, c2: usize, d: usize| {
        s.t(v[a], v[b], v[c2]);
        s.t(v[a], v[c2], v[d]);
    };
    q(0, 4, 6, 2);
    q(1, 3, 7, 5);
    q(0, 1, 5, 4);
    q(2, 6, 7, 3);
    q(0, 2, 3, 1);
    q(4, 5, 7, 6);
    s.pieces += 1;
}

fn strut(s: &mut Soup, a: V3, b: V3, r: f64, sides: usize, square: bool) {
    let d = nrm(sub(b, a));
    if !(d[0] != 0.0 || d[1] != 0.0 || d[2] != 0.0) {
        return;
    }
    s.begin();
    let rv = if d[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let u = nrm(crs(d, rv));
    let w = crs(d, u);
    let rr = if square { r * core::f64::consts::SQRT_2 } else { r };
    let off = if square { core::f64::consts::PI / 4.0 } else { 0.0 };
    let mut av = Vec::with_capacity(sides);
    let mut bv = Vec::with_capacity(sides);
    for i in 0..sides {
        let th = off + 2.0 * core::f64::consts::PI * i as f64 / sides as f64;
        let cx = th.jcos() * rr;
        let cy = th.jsin() * rr;
        let o = [u[0] * cx + w[0] * cy, u[1] * cx + w[1] * cy, u[2] * cx + w[2] * cy];
        av.push(s.add(a[0] + o[0], a[1] + o[1], a[2] + o[2]));
        bv.push(s.add(b[0] + o[0], b[1] + o[1], b[2] + o[2]));
    }
    for i in 0..sides {
        let j = (i + 1) % sides;
        s.t(av[i], av[j], bv[j]);
        s.t(av[i], bv[j], bv[i]);
    }
    for i in 1..sides.saturating_sub(1) {
        s.t(av[0], av[i + 1], av[i]);
        s.t(bv[0], bv[i], bv[i + 1]);
    }
    s.pieces += 1;
}

struct Edge {
    a: i32,
    b: i32,
    f: Vec<usize>,
}

/// The unique edges worth a strut: [a, b] pairs; with `outline` the edges between faces within `deg` of flat are left out.
fn edges_of(p: &[V3], faces: &[Vec<i32>], outline: bool, deg: f64) -> Vec<Edge> {
    let mut seen: Vec<Edge> = Vec::new();
    let mut seen_idx: HashMap<i64, usize> = HashMap::new();
    let norms: Vec<V3> = if outline { faces.iter().map(|f| nrm(newell(p, f))).collect() } else { Vec::new() };
    let lim = (deg * core::f64::consts::PI / 180.0).jcos();
    for (i, f) in faces.iter().enumerate() {
        for k in 0..f.len() {
            let a = f[k];
            let b = f[(k + 1) % f.len()];
            let key = if a < b { dkey(a, b) } else { dkey(b, a) };
            if let Some(&idx) = seen_idx.get(&key) {
                seen[idx].f.push(i);
            } else {
                seen_idx.insert(key, seen.len());
                seen.push(Edge { a: a.min(b), b: a.max(b), f: vec![i] });
            }
        }
    }
    let mut out = Vec::new();
    for e in seen {
        if outline && e.f.len() == 2 && dot(norms[e.f[0]], norms[e.f[1]]) >= lim {
            continue;
        }
        out.push(e);
    }
    out
}

struct Used {
    order: Vec<i32>,
    set: HashSet<i32>,
}
impl Used {
    fn new() -> Used {
        Used { order: Vec::new(), set: HashSet::new() }
    }
    fn add(&mut self, v: i32) {
        if self.set.insert(v) {
            self.order.push(v);
        }
    }
}

fn wire_soup(s: &mut Soup, p: &[V3], faces: &[Vec<i32>], pr: &PatternParams, with_balls: bool) {
    let sides = if pr.section == "square" { 4 } else { pr.detail as usize };
    let r = pr.thickness / 2.0;
    let edges = if pr.kind == "balls" && !pr.struts { Vec::new() } else { edges_of(p, faces, pr.outline, pr.coplanar) };
    let mut used = Used::new();
    for e in &edges {
        used.add(e.a);
        used.add(e.b);
    }
    if with_balls {
        for f in faces {
            for &v in f {
                used.add(v);
            }
        }
    }
    let at = |v: i32| -> V3 { p[v as usize] };
    for e in &edges {
        strut(s, at(e.a), at(e.b), r, sides, pr.section == "square");
    }
    for &v in &used.order {
        if with_balls {
            sphere(s, at(v), pr.ball / 2.0, pr.detail as usize);
        } else if pr.section == "square" {
            cube(s, at(v), r * 1.5);
        } else {
            sphere(s, at(v), r * 1.15, pr.detail as usize);
        }
    }
}

// ---- skins (perforated, honeycomb) ----

/// Inset a counter-clockwise 2D polygon by w (mitred). → points or None when it collapses.
fn inset2(q: &[[f64; 2]], w: f64) -> Option<Vec<[f64; 2]>> {
    let n = q.len();
    let mut nm: Vec<[f64; 2]> = Vec::with_capacity(n);
    for i in 0..n {
        let a = q[i];
        let b = q[(i + 1) % n];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let l = js::hypot2(dx, dy);
        if !(l > 1e-12) {
            return None;
        }
        nm.push([-dy / l, dx / l]);
    }
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let n1 = nm[(i + n - 1) % n];
        let n2 = nm[i];
        let c = 1.0 + n1[0] * n2[0] + n1[1] * n2[1];
        if c < 0.05 {
            return None; // a spike
        }
        out.push([q[i][0] + ((n1[0] + n2[0]) * w) / c, q[i][1] + ((n1[1] + n2[1]) * w) / c]);
    }
    for i in 0..n {
        let a = q[i];
        let b = q[(i + 1) % n];
        let c = out[i];
        let d = out[(i + 1) % n];
        if (b[0] - a[0]) * (d[0] - c[0]) + (b[1] - a[1]) * (d[1] - c[1]) <= 0.0 {
            return None;
        }
    }
    if area2(&out) > 0.0 { Some(out) } else { None }
}
fn area2(q: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    for i in 0..q.len() {
        let a = q[i];
        let b = q[(i + 1) % q.len()];
        s += a[0] * b[1] - b[0] * a[1];
    }
    s / 2.0
}
fn centroid2(q: &[[f64; 2]]) -> [f64; 2] {
    let mut a = 0.0;
    let mut x = 0.0;
    let mut y = 0.0;
    for i in 0..q.len() {
        let p0 = q[i];
        let p1 = q[(i + 1) % q.len()];
        let c = p0[0] * p1[1] - p1[0] * p0[1];
        a += c;
        x += (p0[0] + p1[0]) * c;
        y += (p0[1] + p1[1]) * c;
    }
    if a != 0.0 { [x / (3.0 * a), y / (3.0 * a)] } else { [q[0][0], q[0][1]] }
}
/// The largest distance from c to which a circle stays inside the polygon (≤ 0 when c is outside).
fn clearance2(q: &[[f64; 2]], c: [f64; 2]) -> f64 {
    let mut m = f64::INFINITY;
    for i in 0..q.len() {
        let a = q[i];
        let b = q[(i + 1) % q.len()];
        let dx = b[0] - a[0];
        let dy = b[1] - a[1];
        let l = js::hypot2(dx, dy);
        m = js::min(m, ((c[0] - a[0]) * -dy + (c[1] - a[1]) * dx) / l);
    }
    m
}

#[derive(Default)]
pub struct PatternInfo {
    pub estimate: usize,
    pub tris: usize,
    pub big: bool,
    pub slivers: usize,
    pub open: usize,
    pub pieces: usize,
    pub joined: bool,
    pub why: Option<String>,
}

fn skin_soup(s: &mut Soup, p: &[V3], polys: &[Vec<i32>], pr: &PatternParams, info: &mut PatternInfo) {
    let t = pr.thickness;
    let honey = pr.kind == "honeycomb";
    let circle = (pr.detail * 2).max(6) as usize;
    let w = pr.wall / 2.0;
    // vertex normals from the polygons (area weighted)
    let mut vn: HashMap<i32, V3> = HashMap::new();
    for poly in polys {
        let nn = newell(p, poly);
        for &v in poly {
            let e = vn.entry(v).or_insert([0.0, 0.0, 0.0]);
            e[0] += nn[0];
            e[1] += nn[1];
            e[2] += nn[2];
        }
    }
    let mut outer_id: HashMap<i32, usize> = HashMap::new();
    let mut inner_id: HashMap<i32, usize> = HashMap::new();
    for poly in polys {
        let k = poly.len();
        let nn = newell(p, poly);
        let n = nrm(nn);
        let mut ring = Vec::with_capacity(k);
        let mut ring2 = Vec::with_capacity(k);
        for &v in poly {
            let oi = match outer_id.get(&v) {
                Some(&i) => i,
                None => {
                    let i = s.add(p[v as usize][0], p[v as usize][1], p[v as usize][2]);
                    outer_id.insert(v, i);
                    i
                }
            };
            ring.push(oi);
        }
        for &v in poly {
            let ii = match inner_id.get(&v) {
                Some(&i) => i,
                None => {
                    let nv = nrm(vn.get(&v).copied().unwrap_or([0.0, 0.0, 0.0]));
                    let i = s.add(p[v as usize][0] - nv[0] * t, p[v as usize][1] - nv[1] * t, p[v as usize][2] - nv[2] * t);
                    inner_id.insert(v, i);
                    i
                }
            };
            ring2.push(ii);
        }
        let mut hole: Option<Vec<[f64; 2]>> = None;
        let mut c3 = [0.0_f64; 3];
        let mut u = [0.0_f64; 3];
        let mut vv = [0.0_f64; 3];
        let mut have_plane = false;
        if k >= 3 && (n[0] != 0.0 || n[1] != 0.0 || n[2] != 0.0) {
            let rv = if n[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
            u = nrm(crs(rv, n));
            vv = crs(n, u);
            have_plane = true;
            for &v in poly {
                c3[0] += p[v as usize][0] / k as f64;
                c3[1] += p[v as usize][1] / k as f64;
                c3[2] += p[v as usize][2] / k as f64;
            }
            let q: Vec<[f64; 2]> = poly
                .iter()
                .map(|&v| {
                    let d = sub(p[v as usize], c3);
                    [dot(d, u), dot(d, vv)]
                })
                .collect();
            if let Some(ins) = inset2(&q, w) {
                if honey {
                    hole = Some(ins);
                } else {
                    let c = centroid2(&ins);
                    let cl = clearance2(&ins, c);
                    let rr = js::min(pr.hole / 2.0, cl * 0.98);
                    if cl > 1e-9 && rr > 1e-9 {
                        let mut h = Vec::with_capacity(circle);
                        for j in 0..circle {
                            let th = 2.0 * core::f64::consts::PI * j as f64 / circle as f64;
                            h.push([c[0] + rr * th.jcos(), c[1] + rr * th.jsin()]);
                        }
                        hole = Some(h);
                    }
                }
            }
        }
        let Some(hole) = hole else {
            // a sliver, or no room: the face stays whole and is counted
            info.slivers += 1;
            let mut flat = Vec::new();
            let pu = if have_plane { u } else { [1.0, 0.0, 0.0] };
            let pv = if have_plane { vv } else { [0.0, 1.0, 0.0] };
            for &v in poly {
                let d = sub(p[v as usize], p[poly[0] as usize]);
                flat.push(dot(d, pu));
                flat.push(dot(d, pv));
            }
            for [a, b, c] in ear_tris(&flat, &[], k) {
                s.t(ring[a], ring[b], ring[c]);
                s.t(ring2[a], ring2[c], ring2[b]);
            }
            continue;
        };
        let hn = hole.len();
        let mut h1 = Vec::with_capacity(hn);
        let mut h2 = Vec::with_capacity(hn);
        for [x, y] in &hole {
            let x = *x;
            let y = *y;
            let xx = c3[0] + u[0] * x + vv[0] * y;
            let yy = c3[1] + u[1] * x + vv[1] * y;
            let zz = c3[2] + u[2] * x + vv[2] * y;
            h1.push(s.add(xx, yy, zz));
            h2.push(s.add(xx - n[0] * t, yy - n[1] * t, zz - n[2] * t));
        }
        let mut flat = Vec::new();
        for &v in poly {
            let d = sub(p[v as usize], c3);
            flat.push(dot(d, u));
            flat.push(dot(d, vv));
        }
        for [x, y] in &hole {
            flat.push(*x);
            flat.push(*y);
        }
        let mut top = ring.clone();
        top.extend_from_slice(&h1);
        let mut bot = ring2.clone();
        bot.extend_from_slice(&h2);
        for [a, b, c] in ear_tris(&flat, &[k], k + hn) {
            s.t(top[a], top[b], top[c]);
            s.t(bot[a], bot[c], bot[b]);
        }
        for j in 0..hn {
            let j2 = (j + 1) % hn;
            s.t(h1[j], h1[j2], h2[j2]);
            s.t(h1[j], h2[j2], h2[j]);
        }
    }
}

/// Triangles (indices) of a polygon with holes, each counter-clockwise in the plane.
fn ear_tris(flat: &[f64], holes: &[usize], _count: usize) -> Vec<[usize; 3]> {
    let idx = crate::earcut::earcut(flat, holes);
    let mut out = Vec::new();
    let mut i = 0usize;
    while i + 2 < idx.len() {
        let a = idx[i];
        let mut b = idx[i + 1];
        let mut c = idx[i + 2];
        let ar = (flat[b * 2] - flat[a * 2]) * (flat[c * 2 + 1] - flat[a * 2 + 1])
            - (flat[c * 2] - flat[a * 2]) * (flat[b * 2 + 1] - flat[a * 2 + 1]);
        if ar < 0.0 {
            std::mem::swap(&mut b, &mut c);
        }
        out.push([a, b, c]);
        i += 3;
    }
    out
}

// ---- the whole thing ----

/// The pattern's cleaned parameters (modifiers.js MODS.pattern defaults kept).
#[derive(Clone, Debug, PartialEq)]
pub struct PatternParams {
    pub kind: String,
    pub thickness: f64,
    pub section: String,
    pub detail: i32,
    pub join: bool,
    pub outline: bool,
    pub coplanar: f64,
    pub wall: f64,
    pub hole: f64,
    pub dual: bool,
    pub ball: f64,
    pub struts: bool,
    pub allow: bool,
}

/// `clampP(p)`: the fields pattern-skin reads, with the modifier defaults for missing ones.
pub fn pattern_params(p: &Value) -> PatternParams {
    let s = |k: &str, d: &str| p.get(k).and_then(|x| x.as_str()).unwrap_or(d).to_string();
    let n = |k: &str, d: f64| p.get(k).and_then(|x| x.as_f64()).unwrap_or(d);
    let b = |k: &str, d: bool| p.get(k).and_then(|x| x.as_bool()).unwrap_or(d);
    PatternParams {
        kind: s("kind", "wireframe"),
        thickness: n("thickness", 0.01),
        section: s("section", "round"),
        detail: n("detail", 8.0) as i32,
        join: b("join", true),
        outline: b("outline", false),
        coplanar: n("coplanar", 10.0),
        wall: n("wall", 0.01),
        hole: n("hole", 0.02),
        dual: b("dual", false),
        ball: n("ball", 0.03),
        struts: b("struts", false),
        allow: b("allow", false),
    }
}

fn skin_polys(src: &Polys, pr: &PatternParams) -> Polys {
    if pr.dual { dual_of(&src.p, &src.polys) } else { Polys { p: src.p.clone(), polys: merge_flat(&src.p, &src.polys, pr.coplanar) } }
}

pub struct PatternEstimate {
    pub tris: usize,
    pub pieces: usize,
    pub struts: usize,
}

/// `estimate(mesh, p)`: what pattern() will make, without making it.
pub fn estimate(mesh: &Mesh, pr: &PatternParams) -> PatternEstimate {
    let src = faces_of(mesh);
    let skin = pr.kind == "perforated" || pr.kind == "honeycomb";
    if skin {
        let sk = skin_polys(&src, pr);
        let circle = (pr.detail * 2).max(6) as usize;
        let mut tris = 0usize;
        for poly in &sk.polys {
            let h = if pr.kind == "honeycomb" { poly.len() } else { circle };
            tris += 2 * (poly.len() + h) + 2 * h;
        }
        return PatternEstimate { tris, pieces: 1, struts: 0 };
    }
    let sides = if pr.section == "square" { 4 } else { pr.detail as usize };
    let balls = pr.kind == "balls";
    let edges = if balls && !pr.struts { Vec::new() } else { edges_of(&src.p, &src.polys, pr.outline, pr.coplanar) };
    let mut used = Used::new();
    for e in &edges {
        used.add(e.a);
        used.add(e.b);
    }
    if balls {
        for f in &src.polys {
            for &v in f {
                used.add(v);
            }
        }
    }
    let joint = if balls {
        sphere_tris(pr.detail as usize)
    } else if pr.section == "square" {
        12
    } else {
        sphere_tris(pr.detail as usize)
    };
    PatternEstimate {
        tris: edges.len() * prism_tris(sides) + used.order.len() * joint,
        pieces: edges.len() + used.order.len(),
        struts: edges.len(),
    }
}

fn to_mesh(pos: &[f64], tri: &[usize], deg: f64) -> Result<Mesh, &'static str> {
    let mut pts: Vec<V3> = Vec::with_capacity(pos.len() / 3);
    let mut i = 0usize;
    while i + 2 < pos.len() {
        pts.push([pos[i], pos[i + 1], pos[i + 2]]);
        i += 3;
    }
    let mut faces: Vec<Vec<i32>> = Vec::with_capacity(tri.len() / 3);
    let mut j = 0usize;
    while j + 2 < tri.len() {
        faces.push(vec![tri[j] as i32, tri[j + 1] as i32, tri[j + 2] as i32]);
        j += 3;
    }
    let mut m = Mesh::from_lists(&pts, &faces)?;
    let lim = (deg * core::f64::consts::PI / 180.0).jcos();
    for h in 0..m.nh {
        let t = m.half_edge_twin(h as i32);
        if m.he_dead(h as i32) || t < h as i32 {
            continue;
        }
        let a = m.face_normal(m.half_edge_face(h as i32));
        let b = m.face_normal(m.half_edge_face(t));
        if dot(a, b) < lim {
            m.or_half_edge_flag(h as i32, FL_SHARP);
            m.or_half_edge_flag(t, FL_SHARP);
        }
    }
    Ok(m)
}

/// `openEdges(m)`: the half-edges without a twin.
pub fn open_edges(m: &Mesh) -> usize {
    let mut n = 0usize;
    for h in 0..m.nh {
        if !m.he_dead(h as i32) && m.half_edge_twin(h as i32) < 0 {
            n += 1;
        }
    }
    n
}

pub struct PatternOut {
    pub mesh: Mesh,
    pub notes: Vec<String>,
    pub info: PatternInfo,
}

/// `pattern(mesh, params, {manifold})`: the mesh turned into a wireframe, skin or balls.
pub fn pattern(mesh: &Mesh, params: &Value, manifold: Option<&mut dyn BoolOps>) -> Result<PatternOut, &'static str> {
    let pr = pattern_params(params);
    let mut notes: Vec<String> = Vec::new();
    let mut info = PatternInfo::default();
    let est = estimate(mesh, &pr);
    info.estimate = est.tris;
    info.pieces = est.pieces;
    if est.tris > FACE_LIMIT && !pr.allow {
        info.big = true;
        notes.push("pattern_big".to_string());
        return Ok(PatternOut { mesh: mesh.clone_mesh(), notes, info });
    }
    if est.tris == 0 {
        return Ok(PatternOut { mesh: mesh.clone_mesh(), notes, info });
    }
    let src = faces_of(mesh);
    let mut s = Soup::new();
    let skin = pr.kind == "perforated" || pr.kind == "honeycomb";
    if skin {
        let sk = skin_polys(&src, &pr);
        skin_soup(&mut s, &sk.p, &sk.polys, &pr, &mut info);
    } else {
        wire_soup(&mut s, &src.p, &src.polys, &pr, pr.kind == "balls");
    }
    let mut pos = s.pos.clone();
    let mut tri = s.tri.clone();
    if !skin && pr.join && s.pieces > 1 {
        if s.pieces > JOIN_LIMIT {
            notes.push("pattern_pieces".to_string());
        } else if let Some(ops) = manifold {
            match union_pieces(ops, &s) {
                Ok((p2, t2)) => {
                    pos = p2;
                    tri = t2;
                    info.joined = true;
                }
                Err(e) => {
                    notes.push("pattern_join_failed".to_string());
                    info.why = Some(e.to_string().chars().take(120).collect());
                }
            }
        }
    }
    let out = to_mesh(&pos, &tri, 30.0)?;
    info.tris = tri.len() / 3;
    info.open = open_edges(&out);
    Ok(PatternOut { mesh: out, notes, info })
}

/// The union of every closed piece of the soup, through the app's mesh boolean.
fn union_pieces(ops: &mut dyn BoolOps, s: &Soup) -> Res<(Vec<f64>, Vec<usize>)> {
    let mut parts: Vec<Vec<[[f64; 3]; 3]>> = Vec::with_capacity(s.starts.len());
    for k in 0..s.starts.len() {
        let st = s.starts[k];
        let end = if k + 1 < s.starts.len() { s.starts[k + 1] } else { s.tri.len() };
        let mut map: HashMap<usize, usize> = HashMap::new();
        let mut vp: Vec<V3> = Vec::new();
        let mut tv: Vec<usize> = Vec::new();
        let mut i = st;
        while i + 2 < end {
            for kk in 0..3 {
                let v = s.tri[i + kk];
                let idx = match map.get(&v) {
                    Some(&x) => x,
                    None => {
                        let x = vp.len();
                        map.insert(v, x);
                        vp.push([s.pos[v * 3], s.pos[v * 3 + 1], s.pos[v * 3 + 2]]);
                        x
                    }
                };
                tv.push(idx);
            }
            i += 3;
        }
        let mut tris: Vec<[[f64; 3]; 3]> = Vec::with_capacity(tv.len() / 3);
        let mut t = 0usize;
        while t + 2 < tv.len() {
            tris.push([vp[tv[t]], vp[tv[t + 1]], vp[tv[t + 2]]]);
            t += 3;
        }
        parts.push(tris);
    }
    let tris = ops.join(&parts)?;
    // rebuild positions/triangles with exact coordinate dedup (the boolean's shared vertices stay shared)
    let mut vmap: HashMap<(u64, u64, u64), usize> = HashMap::new();
    let mut pos: Vec<f64> = Vec::new();
    let mut tri: Vec<usize> = Vec::new();
    let key = |p: [f64; 3]| -> (u64, u64, u64) { (p[0].to_bits(), p[1].to_bits(), p[2].to_bits()) };
    for t in &tris {
        for p in t {
            let k = key(*p);
            let idx = match vmap.get(&k) {
                Some(&x) => x,
                None => {
                    let x = pos.len() / 3;
                    vmap.insert(k, x);
                    pos.push(p[0]);
                    pos.push(p[1]);
                    pos.push(p[2]);
                    x
                }
            };
            tri.push(idx);
        }
    }
    Ok((pos, tri))
}
