//! mesh/sculpt.js (0.7 MD.7; MW.287 added Drag, Spike, Attract, Shrink, Bubble, Color, mirror on X, Y, Z and Reduce) —
//! sculpting a mesh: brushes that push, pull, smooth and pinch the surface under a round brush, a mask that protects
//! vertices, X/Y/Z symmetry and dynamic detail (long edges under the brush are split as you sculpt, on a triangle mesh).
//! Ported from `modelcraft-v0.14.0/app/mesh/sculpt.js`: BRUSHES, mirrorCenters, falloff, Target (nearest surface point for
//! Attract), the Sculptor (hit, near, grabStart, dab for every brush, detail/splitEdge, reduce/collapsePlan, maskAll,
//! maskInvert) and splitEdge. The mesh is passed alongside the Sculptor's caches so the Color brush can share the same
//! state with `mesh_paint`.

use std::collections::{HashMap, HashSet};

use crate::bvh::BoxTree;
use crate::js;
use crate::mesh_ws::{AddFace, AttrType, CornerSource, Domain, Mesh, Triangulated};

pub const BRUSHES: [&str; 15] = [
    "draw", "clay", "smooth", "grab", "inflate", "crease", "pinch", "flatten", "mask", "drag", "spike", "attract", "shrink", "bubble",
    "color",
];

#[derive(Clone, Debug, PartialEq)]
pub struct MirrorCenter {
    pub p: [f64; 3],
    pub flip: [f64; 3],
}

/// `mirrorCenters(p, sym, r)`: the brush centres for a mirror setting (`sym` is "" or any of x, y, z; "xz"; a mirror
/// plane within 5% of the radius does one dab both sides). The dab itself first; up to 8.
pub fn mirror_centers(p: [f64; 3], sym: &str, r: f64) -> Vec<MirrorCenter> {
    let s = sym.to_ascii_lowercase();
    let mut out = vec![MirrorCenter { p, flip: [1.0, 1.0, 1.0] }];
    for (a, k) in [('x', 0usize), ('y', 1), ('z', 2)] {
        if !s.contains(a) || p[k].abs() <= r * 0.05 {
            continue;
        }
        let extra: Vec<MirrorCenter> = out
            .iter()
            .map(|c| {
                let mut q = c.p;
                let mut f = c.flip;
                q[k] = -q[k];
                f[k] = -f[k];
                MirrorCenter { p: q, flip: f }
            })
            .collect();
        out.extend(extra);
    }
    out
}

/// `falloff(x)`: smooth 1 − 3x² + 2x³ from 1 at the centre to 0 at the rim.
pub fn falloff(x: f64) -> f64 {
    if x >= 1.0 {
        0.0
    } else if x <= 0.0 {
        1.0
    } else {
        1.0 - 3.0 * x * x + 2.0 * x * x * x
    }
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul3(a: [f64; 3], s: f64) -> [f64; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn add_s(a: [f64; 3], d: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] + d[0] * k, a[1] + d[1] * k, a[2] + d[2] * k]
}
fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// The nearest point of triangle (a, b, c) to p (the usual region walk; Ericson 5.1.5).
fn closest_on_tri(p: [f64; 3], a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let ab = sub3(b, a);
    let ac = sub3(c, a);
    let ap = sub3(p, a);
    let d1 = dot3(ab, ap);
    let d2 = dot3(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = sub3(p, b);
    let d3 = dot3(ab, bp);
    let d4 = dot3(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return add_s(a, ab, d1 / (d1 - d3));
    }
    let cp = sub3(p, c);
    let d5 = dot3(ab, cp);
    let d6 = dot3(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return add_s(a, ac, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return add_s(b, sub3(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let dn = 1.0 / (va + vb + vc);
    add_s(add_s(a, ab, vb * dn), ac, vc * dn)
}

/// A surface to pull towards (Attract): triangles from `pos` (xyz, in the sculpted mesh's space) and `tri` (vertex
/// triples).
pub struct Target {
    pub pos: Vec<f64>,
    pub tri: Vec<i32>,
    pub n: usize,
    tree: BoxTree,
}

impl Target {
    pub fn new(pos: Vec<f64>, tri: Vec<i32>) -> Target {
        let n = tri.len() / 3;
        let mut boxes = vec![0.0; n * 6];
        for i in 0..n {
            for k in 0..3 {
                let mut lo = f64::INFINITY;
                let mut hi = f64::NEG_INFINITY;
                for q in 0..3 {
                    let v = tri.get(i * 3 + q).copied().unwrap_or(0).max(0) as usize;
                    let x = pos.get(v * 3 + k).copied().unwrap_or(0.0);
                    if x < lo {
                        lo = x;
                    }
                    if x > hi {
                        hi = x;
                    }
                }
                boxes[i * 6 + k] = lo;
                boxes[i * 6 + 3 + k] = hi;
            }
        }
        let tree = BoxTree::new(&boxes);
        Target { pos, tri, n, tree }
    }
    fn vert(&self, i: usize, q: usize) -> [f64; 3] {
        let v = self.tri.get(i * 3 + q).copied().unwrap_or(0).max(0) as usize * 3;
        [self.pos.get(v).copied().unwrap_or(0.0), self.pos.get(v + 1).copied().unwrap_or(0.0), self.pos.get(v + 2).copied().unwrap_or(0.0)]
    }
    /// The nearest surface point to p (the box around p grows until a triangle is in it, then once more to the best
    /// distance).
    pub fn nearest(&self, p: [f64; 3], mut h: f64) -> Option<[f64; 3]> {
        let mut best: Option<[f64; 3]> = None;
        let mut bd = f64::INFINITY;
        for _ in 0..40 {
            let mut bi: Option<[f64; 3]> = None;
            let mut bdi = bd;
            self.tree.box_query([p[0] - h, p[1] - h, p[2] - h], [p[0] + h, p[1] + h, p[2] + h], |i| {
                let i = i as usize;
                let q = closest_on_tri(p, self.vert(i, 0), self.vert(i, 1), self.vert(i, 2));
                let d = js::hypot3(q[0] - p[0], q[1] - p[1], q[2] - p[2]);
                if d < bdi {
                    bdi = d;
                    bi = Some(q);
                }
                false
            });
            if let Some(q) = bi {
                bd = bdi;
                best = Some(q);
            }
            if best.is_some() && bd <= h {
                return best;
            }
            h = if best.is_some() { bd * 1.0001 } else { h * 2.0 };
        }
        best
    }
}

/// A sculpt brush's hit on the surface (mesh space).
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub t: f64,
    pub p: [f64; 3],
    pub n: [f64; 3],
    pub f: i32,
}

struct GrabSet {
    list: Vec<(i32, f64, [f64; 3])>,
    flip: [f64; 3],
}
struct Grab {
    sets: Vec<GrabSet>,
}

/// One dab's settings: `p` and `r` (radius, mesh units); strength 0…1 (0.5 when unset) and pressure 0…1 (1 when unset),
/// `invert`, `sym` ("" or any of x, y, z), `reduce` (edge length to collapse under, 0 = off), `detail` (edge length to
/// split down to, 0 = off), `delta` (grab/drag move), `color` (Color brush RGBA), and the Attract target (passed to
/// [`Sculptor::dab`]).
#[derive(Clone, Debug)]
pub struct Dab {
    pub p: [f64; 3],
    pub r: f64,
    pub strength: f64,
    pub pressure: f64,
    pub invert: bool,
    pub sym: String,
    pub reduce: f64,
    pub detail: f64,
    pub delta: Option<[f64; 3]>,
    pub color: Option<[f64; 4]>,
}
impl Default for Dab {
    fn default() -> Dab {
        Dab {
            p: [0.0; 3],
            r: 0.0,
            strength: 0.5,
            pressure: 1.0,
            invert: false,
            sym: String::new(),
            reduce: 0.0,
            detail: 0.0,
            delta: None,
            color: None,
        }
    }
}

/// The Sculptor's caches: neighbours, the triangle tree, vertex normals, the grab set, the stamp counter for vertex
/// dedup, the tree's slack and the Color brush's cover map. Every method takes the mesh it works on.
pub struct Sculptor {
    pub topo: i64,
    pub live_topo: i64,
    pub nb: Vec<Vec<i32>>,
    pub tri: Triangulated,
    pub boxes: Vec<f64>,
    pub tree: BoxTree,
    pub normals: Vec<f64>,
    pub stamp: Vec<u32>,
    pub tick: u32,
    pub slack: f64,
    grab: Option<Grab>,
    size_cache: Option<f64>,
    pub painter_cover: HashMap<i32, crate::mesh_paint::Cover>,
}

impl Sculptor {
    /// `new Sculptor(mesh)`: caches built from the mesh's present shape and topology.
    pub fn new(mesh: &Mesh) -> Sculptor {
        let tri = mesh.triangulate(false);
        let mut s = Sculptor {
            topo: 0,
            live_topo: 0,
            nb: Vec::new(),
            tri,
            boxes: Vec::new(),
            tree: BoxTree::new(&[]),
            normals: Vec::new(),
            stamp: Vec::new(),
            tick: 0,
            slack: 0.0,
            grab: None,
            size_cache: None,
            painter_cover: HashMap::new(),
        };
        s.refresh(mesh);
        s
    }
    /// Rebuild what depends on the mesh's shape and topology (after a split, or when the mesh changed outside a stroke).
    pub fn refresh(&mut self, mesh: &Mesh) {
        self.topo = mesh.topo;
        self.live_topo = mesh.live_topo;
        let mut nb: Vec<Vec<i32>> = vec![Vec::new(); mesh.nv];
        for h in 0..mesh.nh as i32 {
            if mesh.he_dead(h) {
                continue;
            }
            let a = mesh.half_edge_vertex(h) as usize;
            let b = mesh.head(h) as usize;
            if a >= nb.len() || b >= nb.len() {
                continue;
            }
            if !nb[a].contains(&(b as i32)) {
                nb[a].push(b as i32);
            }
            if !nb[b].contains(&(a as i32)) {
                nb[b].push(a as i32);
            }
        }
        self.nb = nb;
        self.tri = mesh.triangulate(false);
        self.build(mesh);
        self.normals(mesh);
        self.stamp = vec![0; mesh.nv];
        self.tick = 0;
        self.slack = 0.0;
    }
    /// The triangle tree (boxes widened by `slack` as a stroke moves the surface, so a stale tree still finds it).
    pub fn build(&mut self, mesh: &Mesh) {
        let t = &self.tri;
        let mut boxes = vec![0.0; t.n * 6];
        for i in 0..t.n {
            for k in 0..3 {
                boxes[i * 6 + k] = f64::INFINITY;
                boxes[i * 6 + 3 + k] = f64::NEG_INFINITY;
            }
            for q in 0..3 {
                let h = t.tri.get(i * 3 + q).copied().unwrap_or(0);
                let v = mesh.half_edge_vertex(h);
                let p = mesh.pos(v);
                for k in 0..3 {
                    if p[k] < boxes[i * 6 + k] {
                        boxes[i * 6 + k] = p[k];
                    }
                    if p[k] > boxes[i * 6 + 3 + k] {
                        boxes[i * 6 + 3 + k] = p[k];
                    }
                }
            }
        }
        self.tree = BoxTree::new(&boxes);
        self.boxes = boxes;
        self.slack = 0.0;
    }
    pub fn normals(&mut self, mesh: &Mesh) {
        let mut n = vec![0.0; mesh.nv * 3];
        let t = &self.tri;
        for i in 0..t.n {
            let va = mesh.half_edge_vertex(t.tri[i * 3]);
            let vb = mesh.half_edge_vertex(t.tri[i * 3 + 1]);
            let vc = mesh.half_edge_vertex(t.tri[i * 3 + 2]);
            let (a, b, c) = (va as usize * 3, vb as usize * 3, vc as usize * 3);
            let u = sub3(mesh.pos(vb), mesh.pos(va));
            let v = sub3(mesh.pos(vc), mesh.pos(va));
            let nn = cross3(u, v);
            for o in [a, b, c] {
                n[o] += nn[0];
                n[o + 1] += nn[1];
                n[o + 2] += nn[2];
            }
        }
        for v in 0..mesh.nv {
            let l = js::hypot3(n[v * 3], n[v * 3 + 1], n[v * 3 + 2]);
            let l = if l == 0.0 { 1.0 } else { l };
            n[v * 3] /= l;
            n[v * 3 + 1] /= l;
            n[v * 3 + 2] /= l;
        }
        self.normals = n;
    }
    /// Ray o + t·d (mesh space) → the nearest hit, or None (Möller–Trumbore on each triangle the tree offers).
    pub fn hit(&self, mesh: &Mesh, o: [f64; 3], d: [f64; 3]) -> Option<Hit> {
        let t = &self.tri;
        let s = self.slack;
        let mut best: Option<Hit> = None;
        let mut test = |i: u32| -> bool {
            let i = i as usize;
            let a = mesh.half_edge_vertex(t.tri.get(i * 3).copied().unwrap_or(0));
            let b = mesh.half_edge_vertex(t.tri.get(i * 3 + 1).copied().unwrap_or(0));
            let c = mesh.half_edge_vertex(t.tri.get(i * 3 + 2).copied().unwrap_or(0));
            let pa = mesh.pos(a);
            let pb = mesh.pos(b);
            let pc = mesh.pos(c);
            let e1 = sub3(pb, pa);
            let e2 = sub3(pc, pa);
            let pv = cross3(d, e2);
            let det = dot3(e1, pv);
            if det.abs() < 1e-18 {
                return false;
            }
            let inv = 1.0 / det;
            let tv = sub3(o, pa);
            let u = dot3(tv, pv) * inv;
            if !(0.0..=1.0).contains(&u) {
                return false;
            }
            let qv = cross3(tv, e1);
            let v = dot3(d, qv) * inv;
            if v < 0.0 || u + v > 1.0 {
                return false;
            }
            let tt = dot3(e2, qv) * inv;
            if tt <= 0.0 || best.as_ref().is_some_and(|h| tt >= h.t) {
                return false;
            }
            let n = cross3(e1, e2);
            let l = js::hypot3(n[0], n[1], n[2]);
            let l = if l == 0.0 { 1.0 } else { l };
            best = Some(Hit { t: tt, p: add_s(o, d, tt), n: [n[0] / l, n[1] / l, n[2] / l], f: t.face.get(i).copied().unwrap_or(-1) });
            false
        };
        if s > 0.0 {
            self.tree.walk(|lo, hi| ray_box(o, d, lo, hi, s), &mut test);
        } else {
            self.tree.ray(o, d, f64::INFINITY, &mut test);
        }
        best
    }
    /// Vertices within r of p → [(v, falloff weight)].
    pub fn near(&mut self, mesh: &Mesh, p: [f64; 3], r: f64) -> Vec<(i32, f64)> {
        let r2 = r * r;
        let s = self.slack;
        self.tick = self.tick.wrapping_add(1);
        if self.tick == 0 {
            self.tick = 1;
        }
        let tk = self.tick;
        let mut stamp = std::mem::take(&mut self.stamp);
        let mut out: Vec<(i32, f64)> = Vec::new();
        let tree = &self.tree;
        let tri_h = &self.tri.tri;
        tree.box_query([p[0] - r - s, p[1] - r - s, p[2] - r - s], [p[0] + r + s, p[1] + r + s, p[2] + r + s], |i| {
            let i = i as usize;
            for q in 0..3 {
                let h = tri_h.get(i * 3 + q).copied().unwrap_or(0);
                let v = mesh.half_edge_vertex(h);
                let vu = v as usize;
                if vu >= stamp.len() {
                    continue;
                }
                if stamp[vu] == tk {
                    continue;
                }
                stamp[vu] = tk;
                let pv = mesh.pos(v);
                let dx = pv[0] - p[0];
                let dy = pv[1] - p[1];
                let dz = pv[2] - p[2];
                let d2 = dx * dx + dy * dy + dz * dz;
                if d2 <= r2 {
                    out.push((v, falloff(d2.sqrt() / r)));
                }
            }
            false
        });
        self.stamp = stamp;
        out
    }
    /// Grab: the vertices under the brush and their weights at the stroke's start (they follow the pointer from there).
    pub fn grab_start(&mut self, mesh: &Mesh, p: [f64; 3], r: f64, sym: &str) {
        let mut sets = Vec::new();
        for c in mirror_centers(p, sym, r) {
            let list = self.near(mesh, c.p, r).into_iter().map(|(v, w)| (v, w, mesh.pos(v))).collect();
            sets.push(GrabSet { list, flip: c.flip });
        }
        self.grab = Some(Grab { sets });
    }
    /// One dab of a brush → the number of vertices it moved (or masked; the number of corners for Color).
    pub fn dab(&mut self, mesh: &mut Mesh, brush: &str, at: &Dab, target: Option<&Target>) -> usize {
        let mask: Option<Vec<f64>> = if brush == "mask" { None } else { mesh.attr_array("mask").map(|a| a.to_vec()) };
        let k = at.strength.clamp(0.0, 1.0) * at.pressure.clamp(0.0, 1.0);
        let sign = if at.invert { -1.0 } else { 1.0 };
        let r = at.r;
        let mut n = 0usize;
        let maskf = |v: i32| -> f64 {
            match &mask {
                Some(mk) => 1.0 - mk.get(v as usize).copied().unwrap_or(0.0),
                None => 1.0,
            }
        };
        if brush == "grab" {
            if self.grab.is_none() {
                return 0;
            }
            let delta = at.delta.unwrap_or([0.0; 3]);
            if let Some(grab) = &self.grab {
                for set in &grab.sets {
                    let d = [delta[0] * set.flip[0], delta[1] * set.flip[1], delta[2] * set.flip[2]];
                    for &(v, w, p0) in &set.list {
                        if mesh.vert_dead(v) {
                            continue;
                        }
                        let ww = w * maskf(v);
                        mesh.set_pos(v, p0[0] + d[0] * ww, p0[1] + d[1] * ww, p0[2] + d[2] * ww);
                        n += 1;
                    }
                }
            }
            self.moved(mesh, js::hypot3(delta[0], delta[1], delta[2]));
            return n;
        }
        let centers = mirror_centers(at.p, &at.sym, r);
        let mut max_move = 0.0_f64;
        for c in &centers {
            if brush == "color" {
                let color = at.color.unwrap_or([1.0, 0.0, 0.0, 1.0]);
                let mut cover = std::mem::take(&mut self.painter_cover);
                let pn = crate::mesh_paint::paint_core(
                    self,
                    &mut cover,
                    mesh,
                    &crate::mesh_paint::PaintDab {
                        p: c.p,
                        r,
                        strength: k,
                        mode: if at.invert { "erase".to_string() } else { "paint".to_string() },
                        color: Some(color),
                        edge: "soft".to_string(),
                        sym: String::new(),
                        face: None,
                        n: None,
                    },
                );
                self.painter_cover = cover;
                n += pn;
                continue;
            }
            let list = self.near(mesh, c.p, r);
            if list.is_empty() {
                continue;
            }
            if brush == "mask" {
                if !mesh.has_attr("mask") {
                    let _ = mesh.add_attr("mask", Domain::Vertex, 1, AttrType::F32, 0.0);
                }
                for &(v, w) in &list {
                    let cur = mesh.attr_array("mask").and_then(|m| m.get(v as usize).copied()).unwrap_or(0.0);
                    let x = (cur + sign * w * k).clamp(0.0, 1.0);
                    if x != cur {
                        let _ = mesh.set_attr("mask", v, &[x]);
                        n += 1;
                    }
                }
                continue;
            }
            if brush == "drag" {
                let Some(delta) = at.delta else { continue };
                let d = [delta[0] * c.flip[0], delta[1] * c.flip[1], delta[2] * c.flip[2]];
                for &(v, w) in &list {
                    let ww = w * maskf(v);
                    if ww > 0.0 {
                        let p = mesh.pos(v);
                        mesh.set_pos(v, p[0] + d[0] * ww, p[1] + d[1] * ww, p[2] + d[2] * ww);
                        n += 1;
                    }
                }
                max_move = max_move.max(js::hypot3(d[0], d[1], d[2]));
                continue;
            }
            // the area under the brush: its normal and centre
            let mut an = [0.0_f64; 3];
            let mut ac = [0.0_f64; 3];
            let mut ws = 0.0_f64;
            for &(v, w) in &list {
                let vu = v as usize * 3;
                let pv = mesh.pos(v);
                for q in 0..3 {
                    an[q] += self.normals.get(vu + q).copied().unwrap_or(0.0) * w;
                    ac[q] += pv[q] * w;
                }
                ws += w;
            }
            let al = js::hypot3(an[0], an[1], an[2]);
            let al = if al == 0.0 { 1.0 } else { al };
            for q in 0..3 {
                an[q] /= al;
                ac[q] /= if ws == 0.0 { 1.0 } else { ws };
            }
            let step = r * 0.1 * k;
            let mut moves: Vec<(i32, [f64; 3])> = Vec::new();
            let mut bub: Vec<(usize, [f64; 3], f64, f64)> = Vec::new();
            for &(v, w) in &list {
                let f = w * maskf(v);
                if f <= 0.0 {
                    continue;
                }
                let p = mesh.pos(v);
                let vu = v as usize * 3;
                let nv = [
                    self.normals.get(vu).copied().unwrap_or(0.0),
                    self.normals.get(vu + 1).copied().unwrap_or(0.0),
                    self.normals.get(vu + 2).copied().unwrap_or(0.0),
                ];
                let q;
                if brush == "draw" {
                    q = add_s(p, an, sign * step * f);
                } else if brush == "inflate" {
                    q = add_s(p, nv, sign * step * f);
                } else if brush == "flatten" || brush == "clay" {
                    // toward the area's plane (clay: a plane raised by a step, and only up to it)
                    let plane = if brush == "clay" { add_s(ac, an, sign * step) } else { ac };
                    let dd = dot3(sub3(p, plane), an);
                    if brush == "clay" && sign * dd >= 0.0 {
                        continue;
                    }
                    q = add_s(p, an, -dd * (f * k.max(0.1)).min(1.0));
                } else if brush == "spike" {
                    q = add_s(p, nv, sign * step * f * f * 2.0);
                } else if brush == "attract" {
                    let to = match target {
                        Some(t) => t.nearest(p, r),
                        None => Some(c.p),
                    };
                    let Some(to) = to else { continue };
                    q = lerp3(p, to, (sign * f * k.max(0.1)).clamp(-1.0, 1.0));
                } else if brush == "smooth" || brush == "shrink" || brush == "bubble" {
                    let nbs = self.nb.get(v as usize);
                    let Some(nbs) = nbs else { continue };
                    if nbs.is_empty() {
                        continue;
                    }
                    let mut avg = [0.0_f64; 3];
                    for u in nbs {
                        let pu = mesh.pos(*u);
                        for i in 0..3 {
                            avg[i] += pu[i];
                        }
                    }
                    let av = [avg[0] / nbs.len() as f64, avg[1] / nbs.len() as f64, avg[2] / nbs.len() as f64];
                    q = lerp3(p, av, (f * k.max(0.1)).min(1.0));
                    if brush == "bubble" {
                        bub.push((moves.len(), nv, dot3(sub3(q, p), nv), f));
                    }
                } else if brush == "pinch" || brush == "crease" {
                    // toward the brush's middle, along the surface; crease also cuts in (out, inverted)
                    let to = sub3(c.p, p);
                    let tan = sub3(to, mul3(an, dot3(to, an)));
                    let mut qq = add_s(p, tan, f * k * 0.3 * if brush == "pinch" { sign } else { 1.0 });
                    if brush == "crease" {
                        qq = add_s(qq, an, -sign * step * f * 0.6);
                    }
                    q = qq;
                } else {
                    q = p;
                }
                moves.push((v, q));
            }
            if !bub.is_empty() {
                // Bubble: smoothed, then back along the normals by the mean push, so the volume stays
                let mut sum = 0.0;
                let mut fs = 0.0;
                for b in &bub {
                    sum += b.2;
                    fs += b.3;
                }
                let mean = if fs > 0.0 { sum / fs } else { 0.0 };
                for b in &bub {
                    let old = moves[b.0].1;
                    moves[b.0].1 = add_s(old, b.1, -mean * b.3);
                }
            }
            for (v, q) in moves {
                let p = mesh.pos(v);
                let d = js::hypot3(q[0] - p[0], q[1] - p[1], q[2] - p[2]);
                max_move = max_move.max(d);
                mesh.set_pos(v, q[0], q[1], q[2]);
                n += 1;
            }
        }
        if brush != "mask" {
            self.moved(mesh, max_move);
        }
        let cs: Vec<[f64; 3]> = centers.iter().map(|c| c.p).collect();
        if at.detail > 0.0 && !["mask", "smooth", "shrink", "bubble", "color"].contains(&brush) {
            n += self.detail(mesh, &cs, r, at.detail);
        }
        if at.reduce > 0.0 && brush != "mask" && brush != "color" {
            n += self.reduce(mesh, &cs, r, at.reduce);
        }
        n
    }
    /// After moving: the normals under the brush again, and the tree's slack grows by how far anything moved.
    pub fn moved(&mut self, mesh: &Mesh, d: f64) {
        self.slack += d;
        if self.slack > 0.0 {
            self.normals(mesh);
        }
        if self.slack > self.size() * 0.05 {
            self.build(mesh);
        }
    }
    fn size(&mut self) -> f64 {
        if let Some(s) = self.size_cache {
            return s;
        }
        let s = match (self.tree.min, self.tree.max) {
            (Some(a), Some(b)) => {
                let l = js::hypot3(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
                if l == 0.0 { 1.0 } else { l }
            }
            _ => 1.0,
        };
        self.size_cache = Some(s);
        s
    }
    /// Dynamic detail: split triangle edges under the brush longer than `len` (longest first, at most 400 a dab).
    pub fn detail(&mut self, mesh: &mut Mesh, centres: &[[f64; 3]], r: f64, len: f64) -> usize {
        let l2 = len * len;
        let mut cand: Vec<(f64, i32)> = Vec::new();
        for c in centres {
            let near = self.near(mesh, *c, r);
            for (v, _) in near {
                if mesh.vertex_half_edge(v) < 0 {
                    continue;
                }
                let gs = mesh.outgoing(v);
                for g in gs {
                    let b = mesh.head(g);
                    let pv = mesh.pos(v);
                    let pb = mesh.pos(b);
                    let dx = pb[0] - pv[0];
                    let dy = pb[1] - pv[1];
                    let dz = pb[2] - pv[2];
                    let d2 = dx * dx + dy * dy + dz * dz;
                    if d2 > l2 && mesh.edge_of(g) == g {
                        cand.push((d2, g));
                    }
                }
            }
        }
        if cand.is_empty() {
            return 0;
        }
        cand.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut n = 0usize;
        let mut done: HashSet<i32> = HashSet::new();
        for (_, h) in cand {
            if n >= 400 {
                break;
            }
            if mesh.he_dead(h) || done.contains(&h) {
                continue;
            }
            let t = mesh.half_edge_twin(h);
            let f1 = mesh.half_edge_face(h);
            let f2 = if t >= 0 { mesh.half_edge_face(t) } else { -1 };
            if mesh.face_size(f1) != 3 || (f2 >= 0 && mesh.face_size(f2) != 3) {
                continue;
            }
            done.insert(h);
            if t >= 0 {
                done.insert(t);
            }
            split_edge(mesh, h);
            n += 1;
        }
        if n > 0 {
            mesh.live_topo += 1;
            self.refresh(mesh);
        }
        n
    }
    /// Reduce: collapse edges under the brush shorter than `len` (shortest first, at most 400 a dab) to their middle;
    /// never a border edge, a masked vertex, a pinch, a turned triangle or a length past S2 (infinite). → collapses.
    pub fn reduce(&mut self, mesh: &mut Mesh, centres: &[[f64; 3]], r: f64, len: f64) -> usize {
        let l2 = len * len;
        let mask: Option<Vec<f64>> = mesh.attr_array("mask").map(|a| a.to_vec());
        if mesh.face_count() <= 8 {
            return 0;
        }
        let mut cand: Vec<(f64, i32)> = Vec::new();
        let mut seen: HashSet<i32> = HashSet::new();
        for c in centres {
            let near = self.near(mesh, *c, r);
            for (v, _) in near {
                if mesh.vertex_half_edge(v) < 0 {
                    continue;
                }
                let gs = mesh.outgoing(v);
                for g in gs {
                    let b = mesh.head(g);
                    let pv = mesh.pos(v);
                    let pb = mesh.pos(b);
                    let dx = pb[0] - pv[0];
                    let dy = pb[1] - pv[1];
                    let dz = pb[2] - pv[2];
                    let d2 = dx * dx + dy * dy + dz * dz;
                    let e = mesh.edge_of(g);
                    if d2 < l2 && !seen.contains(&e) {
                        seen.insert(e);
                        cand.push((d2, g));
                    }
                }
            }
        }
        if cand.is_empty() {
            return 0;
        }
        cand.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut used: HashSet<i32> = HashSet::new();
        let mut n = 0usize;
        for (_, h) in cand {
            if n >= 400 {
                break;
            }
            if mesh.he_dead(h) {
                continue;
            }
            let a = mesh.half_edge_vertex(h);
            let b = mesh.head(h);
            if used.contains(&a)
                || used.contains(&b)
                || mesh.vert_dead(a)
                || mesh.vert_dead(b)
                || mask
                    .as_ref()
                    .is_some_and(|mk| mk.get(a as usize).copied().unwrap_or(0.0) > 0.0 || mk.get(b as usize).copied().unwrap_or(0.0) > 0.0)
            {
                continue;
            }
            let Some(plan) = self.collapse_plan(mesh, a, b, f64::INFINITY) else { continue };
            for v in &plan.touch {
                used.insert(*v);
            }
            if mesh.replace_faces(&plan.remove, &plan.add, false).is_ok() {
                mesh.set_pos(a, plan.mid[0], plan.mid[1], plan.mid[2]);
                n += 1;
            }
        }
        if n > 0 {
            mesh.live_topo += 1;
            self.refresh(mesh);
        }
        n
    }
    fn collapse_plan(&mut self, mesh: &mut Mesh, a: i32, b: i32, s2: f64) -> Option<CollapsePlan> {
        if mesh.is_boundary_vert(a) || mesh.is_boundary_vert(b) {
            return None;
        }
        let ra = mesh.outgoing(a);
        let rb = mesh.outgoing(b);
        let mut na: Vec<i32> = Vec::new();
        for g in &ra {
            let h = mesh.head(*g);
            if !na.contains(&h) {
                na.push(h);
            }
        }
        let mut nb: Vec<i32> = Vec::new();
        for g in &rb {
            let h = mesh.head(*g);
            if !nb.contains(&h) {
                nb.push(h);
            }
        }
        let common: Vec<i32> = na.iter().copied().filter(|v| nb.contains(v)).collect();
        if common.len() != 2 || na.len() < 4 || nb.len() < 4 {
            return None;
        }
        for c in &common {
            if mesh.outgoing(*c).len() <= 3 {
                return None;
            }
        }
        let pa = mesh.pos(a);
        let pb = mesh.pos(b);
        let mid = [(pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0, (pa[2] + pb[2]) / 2.0];
        let pos = |mesh: &Mesh, v: i32| -> [f64; 3] { if v == a || v == b { mid } else { mesh.pos(v) } };
        let mut remove: Vec<i32> = Vec::new();
        let mut add: Vec<AddFace> = Vec::new();
        let mut seen_f: HashSet<i32> = HashSet::new();
        for g in ra.iter().chain(rb.iter()) {
            let f = mesh.half_edge_face(*g);
            if seen_f.contains(&f) {
                continue;
            }
            seen_f.insert(f);
            if mesh.face_size(f) != 3 {
                return None;
            }
            let cs = mesh.face_corners(f);
            let vs: Vec<i32> = cs.iter().map(|h| mesh.half_edge_vertex(*h)).collect();
            let has_a = vs.contains(&a);
            let has_b = vs.contains(&b);
            if has_a && has_b {
                remove.push(f);
                continue;
            }
            let old = cross3(sub3(mesh.pos(vs[1]), mesh.pos(vs[0])), sub3(mesh.pos(vs[2]), mesh.pos(vs[0])));
            let nw = cross3(sub3(pos(mesh, vs[1]), pos(mesh, vs[0])), sub3(pos(mesh, vs[2]), pos(mesh, vs[0])));
            let lo = js::hypot3(old[0], old[1], old[2]);
            let ln = js::hypot3(nw[0], nw[1], nw[2]);
            if !(ln > 1e-12) || dot3(old, nw) <= 0.1 * lo * ln {
                return None;
            }
            if s2 < f64::INFINITY {
                for i in 0..3 {
                    let q = pos(mesh, vs[i]);
                    let w = pos(mesh, vs[(i + 1) % 3]);
                    let d = sub3(q, w);
                    if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > s2 {
                        return None;
                    }
                }
            }
            if has_b {
                remove.push(f);
                add.push(AddFace {
                    verts: vs.iter().map(|v| if *v == b { a } else { *v }).collect(),
                    mat: Some(mesh.face_mat_index(f)),
                    from: Some(f),
                    corners: Some(cs.iter().map(|h| Some(CornerSource::One(*h))).collect()),
                });
            }
        }
        if remove.len() < 3 {
            return None;
        }
        let mut touch: Vec<i32> = Vec::new();
        touch.extend(na);
        touch.extend(nb);
        touch.push(a);
        touch.push(b);
        Some(CollapsePlan { remove, add, mid, touch })
    }
    /// Mask: every vertex to v (0 clears).
    pub fn mask_all(&mut self, mesh: &mut Mesh, v: f64) -> usize {
        if !mesh.has_attr("mask") {
            if v == 0.0 {
                return 0;
            }
            let _ = mesh.add_attr("mask", Domain::Vertex, 1, AttrType::F32, 0.0);
        }
        for i in 0..mesh.nv as i32 {
            if !mesh.vert_dead(i) {
                let _ = mesh.set_attr("mask", i, &[v]);
            }
        }
        mesh.nv
    }
    /// Mask: each vertex turned over (1 − v).
    pub fn mask_invert(&mut self, mesh: &mut Mesh) -> usize {
        if !mesh.has_attr("mask") {
            let _ = mesh.add_attr("mask", Domain::Vertex, 1, AttrType::F32, 0.0);
        }
        let vals: Vec<f64> = mesh.attr_array("mask").map(|a| a.to_vec()).unwrap_or_default();
        for i in 0..mesh.nv as i32 {
            if !mesh.vert_dead(i) {
                let cur = vals.get(i as usize).copied().unwrap_or(0.0);
                let _ = mesh.set_attr("mask", i, &[1.0 - cur]);
            }
        }
        mesh.nv
    }
}

struct CollapsePlan {
    remove: Vec<i32>,
    add: Vec<AddFace>,
    mid: [f64; 3],
    touch: Vec<i32>,
}

/// Does the ray pass within s of the box [lo, hi]? (slab test on the box grown by s)
fn ray_box(o: [f64; 3], d: [f64; 3], lo: [f64; 3], hi: [f64; 3], s: f64) -> bool {
    let mut t0 = 0.0_f64;
    let mut t1 = f64::INFINITY;
    for k in 0..3 {
        let a = lo[k] - s;
        let b = hi[k] + s;
        if d[k].abs() < 1e-18 {
            if o[k] < a || o[k] > b {
                return false;
            }
            continue;
        }
        let mut u = (a - o[k]) / d[k];
        let mut v = (b - o[k]) / d[k];
        if u > v {
            std::mem::swap(&mut u, &mut v);
        }
        t0 = t0.max(u);
        t1 = t1.min(v);
        if t0 > t1 {
            return false;
        }
    }
    true
}

/// Split triangle edge h (and its twin's triangle) at the middle: two triangles become four, corner layers kept.
pub fn split_edge(mesh: &mut Mesh, h: i32) -> i32 {
    let t = mesh.half_edge_twin(h);
    let a = mesh.half_edge_vertex(h);
    let b = mesh.head(h);
    let pa = mesh.pos(a);
    let pb = mesh.pos(b);
    let mid = mesh.add_vertex((pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0, (pa[2] + pb[2]) / 2.0);
    let f1 = mesh.half_edge_face(h);
    let mut remove = vec![f1];
    let mut add: Vec<AddFace> = Vec::new();
    // triangle (a, b, c): corners h (a), next (b), prev (c)
    let c1 = mesh.half_edge_prev(h);
    let hb = mesh.half_edge_next(h);
    let c = mesh.half_edge_vertex(c1);
    add.push(AddFace {
        verts: vec![a, mid, c],
        mat: Some(mesh.face_mat_index(f1)),
        from: Some(f1),
        corners: Some(vec![Some(CornerSource::One(h)), Some(CornerSource::Blend(vec![(h, 0.5), (hb, 0.5)])), Some(CornerSource::One(c1))]),
    });
    add.push(AddFace {
        verts: vec![mid, b, c],
        mat: Some(mesh.face_mat_index(f1)),
        from: Some(f1),
        corners: Some(vec![Some(CornerSource::Blend(vec![(h, 0.5), (hb, 0.5)])), Some(CornerSource::One(hb)), Some(CornerSource::One(c1))]),
    });
    if t >= 0 {
        // the twin's triangle (b, a, d): corners t (b), next (a), prev (d)
        let f2 = mesh.half_edge_face(t);
        remove.push(f2);
        let ta = mesh.half_edge_next(t);
        let d1 = mesh.half_edge_prev(t);
        let d = mesh.half_edge_vertex(d1);
        add.push(AddFace {
            verts: vec![b, mid, d],
            mat: Some(mesh.face_mat_index(f2)),
            from: Some(f2),
            corners: Some(vec![
                Some(CornerSource::One(t)),
                Some(CornerSource::Blend(vec![(t, 0.5), (ta, 0.5)])),
                Some(CornerSource::One(d1)),
            ]),
        });
        add.push(AddFace {
            verts: vec![mid, a, d],
            mat: Some(mesh.face_mat_index(f2)),
            from: Some(f2),
            corners: Some(vec![
                Some(CornerSource::Blend(vec![(t, 0.5), (ta, 0.5)])),
                Some(CornerSource::One(ta)),
                Some(CornerSource::One(d1)),
            ]),
        });
    }
    let _ = mesh.replace_faces(&remove, &add, true);
    mid
}
