//! mesh/pick.js (0.7 MD.2) — what the pointer is over in a mesh being edited: a triangle tree finds the face under the
//! pointer; the vertex or edge nearest the pointer on screen is looked for among that face and the faces round its
//! corners (so a million-face mesh picks as quickly as a cube); with nothing under the pointer every vertex is tried,
//! up to 200 000 of them. Ported from `modelcraft-v0.14.0/app/mesh/pick.js`: MeshPicker (fresh/build/hit/world/at/
//! nearestFaceCenter/seen/inRect), the ViewCamera trait the page camera implements (the picker needs viewProj, project,
//! ray, eye, persp, far and pixelSize) and the small ray/triangle and segment-distance helpers.

use crate::bvh::BoxTree;
use crate::js;
use crate::vec::{M4, P3, add, apply, apply_dir, cross, dot, invert, mul, norm, sub};

/// A pick ray: origin and direction (mesh or world space).
#[derive(Clone, Debug, PartialEq)]
pub struct Ray {
    pub o: P3,
    pub d: P3,
}

/// The camera the mesh picker asks for screen points and pick rays (ModelCraft's `Camera`, camera.js).
pub trait ViewCamera {
    /// `cam.viewProj()`: world → clip, column-major.
    fn view_proj(&self) -> M4;
    /// `cam.project(p, vp)` → screen pixels [x, y] and depth, or None behind the eye.
    fn project_vp(&self, p: P3, vp: &M4) -> Option<[f64; 3]>;
    /// `cam.project(p)` with the camera's own view-projection.
    fn project(&self, p: P3) -> Option<[f64; 3]>;
    /// `cam.ray(x, y)` → o, d (d unit).
    fn ray(&self, sx: f64, sy: f64) -> Ray;
    fn eye(&self) -> P3;
    fn persp(&self) -> bool;
    fn far(&self) -> f64;
    fn pixel_size(&self, p: P3) -> f64;
}

#[derive(Clone, Debug, PartialEq)]
pub struct PickHit {
    pub f: i32,
    pub p: P3,
    pub t: f64,
}

/// What the pointer is over: the kind, the element id (vertex, edge's first half-edge, face), the world point and the
/// screen distance.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub kind: &'static str,
    pub el: i32,
    pub p: P3,
    pub dist: f64,
}

/// A screen rectangle (two corners, either order).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// Möller–Trumbore against triangle (a, b, c): t or None.
fn ray_tri(o: P3, d: P3, a: P3, b: P3, c: P3) -> Option<f64> {
    let e1 = sub(b, a);
    let e2 = sub(c, a);
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-18 {
        return None;
    }
    let inv = 1.0 / det;
    let s = sub(o, a);
    let u = dot(s, p) * inv;
    if !(-1e-9..=1.0 + 1e-9).contains(&u) {
        return None;
    }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < -1e-9 || u + v > 1.0 + 1e-9 {
        return None;
    }
    let t = dot(e2, q) * inv;
    if t > 1e-9 { Some(t) } else { None }
}

/// Distance from screen point (x, y) to the segment a–b.
fn seg_dist(x: f64, y: f64, a: [f64; 2], b: [f64; 2]) -> f64 {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let l2 = dx * dx + dy * dy;
    let t = if l2 != 0.0 { (((x - a[0]) * dx + (y - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    js::hypot2(x - a[0] - dx * t, y - a[1] - dy * t)
}

pub struct MeshPicker {
    /// the placement's world matrix
    pub m: M4,
    pub inv: M4,
    /// the mesh version and half-edge count the tree was built for
    pub v: i64,
    pub nh: usize,
    /// triangle corner half-edges and the face of each triangle
    pub tri: Vec<i32>,
    pub face: Vec<i32>,
    pub tree: BoxTree,
}

impl MeshPicker {
    /// `new MeshPicker(mesh, m)`: m = the placement's world matrix; rebuilt when the mesh changes (fresh()).
    pub fn new(mesh: &crate::mesh_ws::Mesh, m: &M4) -> MeshPicker {
        let mut pk =
            MeshPicker { m: *m, inv: invert(m), v: -1, nh: usize::MAX, tri: Vec::new(), face: Vec::new(), tree: BoxTree::new(&[]) };
        pk.build(mesh);
        pk
    }
    /// Is the tree still the mesh's?
    pub fn fresh(&self, mesh: &crate::mesh_ws::Mesh) -> bool {
        self.v == mesh.v && self.nh == mesh.nh
    }
    pub fn build(&mut self, mesh: &crate::mesh_ws::Mesh) {
        self.v = mesh.v;
        self.nh = mesh.nh;
        let t = mesh.triangulate(false);
        let want = t.n * 3;
        self.tri = t.tri.iter().take(want).copied().collect();
        self.face = t.face.iter().take(t.n).copied().collect();
        let mut boxes = vec![0.0; t.n * 6];
        for i in 0..t.n {
            for a in 0..3 {
                let mut lo = f64::INFINITY;
                let mut hi = f64::NEG_INFINITY;
                for k in 0..3 {
                    let h = self.tri.get(i * 3 + k).copied().unwrap_or(0);
                    let v = mesh.half_edge_vertex(h);
                    let x = mesh.pos(v)[a];
                    if x < lo {
                        lo = x;
                    }
                    if x > hi {
                        hi = x;
                    }
                }
                boxes[i * 6 + a] = lo;
                boxes[i * 6 + 3 + a] = hi;
            }
        }
        self.tree = BoxTree::new(&boxes);
    }
    /// The nearest face the world ray meets: {f, t (world), p}.
    pub fn hit(&mut self, mesh: &crate::mesh_ws::Mesh, ray: &Ray) -> Option<PickHit> {
        if !self.fresh(mesh) {
            self.build(mesh);
        }
        let o = apply(&self.inv, ray.o);
        let d = apply_dir(&self.inv, ray.d);
        let mut best: Option<(i32, f64)> = None;
        let tri = &self.tri;
        let face = &self.face;
        self.tree.ray(o, d, f64::INFINITY, |i| {
            let i = i as usize;
            let pa = mesh.pos(mesh.half_edge_vertex(tri.get(i * 3).copied().unwrap_or(0)));
            let pb = mesh.pos(mesh.half_edge_vertex(tri.get(i * 3 + 1).copied().unwrap_or(0)));
            let pc = mesh.pos(mesh.half_edge_vertex(tri.get(i * 3 + 2).copied().unwrap_or(0)));
            if let Some(t) = ray_tri(o, d, pa, pb, pc)
                && best.is_none_or(|b| t < b.1)
            {
                best = Some((face.get(i).copied().unwrap_or(-1), t));
            }
            false
        });
        let (f, tl) = best?;
        let pl = add(o, mul(d, tl));
        let p = apply(&self.m, pl);
        let dv = sub(p, ray.o);
        Some(PickHit { f, p, t: js::hypot3(dv[0], dv[1], dv[2]) })
    }
    /// A mesh vertex in world space.
    pub fn world(&self, mesh: &crate::mesh_ws::Mesh, v: i32) -> P3 {
        apply(&self.m, mesh.pos(v))
    }
    /// What is under screen point (x, y): the nearest vertex / edge on screen within `radius` px, or the face.
    pub fn at(&mut self, mesh: &crate::mesh_ws::Mesh, cam: &dyn ViewCamera, x: f64, y: f64, mode: &str, radius: f64) -> Option<Pick> {
        let vp = cam.view_proj();
        let m = self.m;
        let h = self.hit(mesh, &cam.ray(x, y));
        if mode == "face" {
            if let Some(h) = h {
                return Some(Pick { kind: "face", el: h.f, p: h.p, dist: 0.0 });
            }
            return self.nearest_face_center(mesh, cam, x, y, radius * 2.0, &vp);
        }
        // the candidates: the face hit and the faces round its corners
        let mut faces: Vec<i32> = Vec::new();
        if let Some(h) = &h {
            let addf = |f: i32, faces: &mut Vec<i32>| {
                if !faces.contains(&f) {
                    faces.push(f);
                }
            };
            addf(h.f, &mut faces);
            for c in mesh.face_corners(h.f) {
                let v = mesh.half_edge_vertex(c);
                for o in mesh.outgoing_ro(v) {
                    addf(mesh.half_edge_face(o), &mut faces);
                }
            }
        }
        if mode == "vert" {
            let mut best: Option<Pick> = None;
            let try_v = |v: i32, best: &mut Option<Pick>| {
                let w = apply(&m, mesh.pos(v));
                let Some(s) = cam.project_vp(w, &vp) else { return };
                let d = js::hypot2(s[0] - x, s[1] - y);
                if d <= radius && best.as_ref().is_none_or(|b| d < b.dist) {
                    *best = Some(Pick { kind: "vert", el: v, p: w, dist: d });
                }
            };
            if !faces.is_empty() {
                for f in &faces {
                    for c in mesh.face_corners(*f) {
                        try_v(mesh.half_edge_vertex(c), &mut best);
                    }
                }
            } else if mesh.nv <= 200000 {
                for v in 0..mesh.nv as i32 {
                    if !mesh.vert_dead(v) {
                        try_v(v, &mut best);
                    }
                }
            }
            return best;
        }
        let mut best: Option<Pick> = None;
        let try_e = |hh: i32, best: &mut Option<Pick>| {
            let va = mesh.half_edge_vertex(hh);
            let vb = mesh.head(hh);
            let wa = apply(&m, mesh.pos(va));
            let wb = apply(&m, mesh.pos(vb));
            let Some(a) = cam.project_vp(wa, &vp) else { return };
            let Some(b) = cam.project_vp(wb, &vp) else { return };
            let d = seg_dist(x, y, [a[0], a[1]], [b[0], b[1]]);
            if d <= radius && best.as_ref().is_none_or(|bb| d < bb.dist) {
                *best = Some(Pick { kind: "edge", el: mesh.edge_of(hh), p: add(mul(wa, 0.5), mul(wb, 0.5)), dist: d });
            }
        };
        if !faces.is_empty() {
            for f in &faces {
                for c in mesh.face_corners(*f) {
                    try_e(c, &mut best);
                }
            }
        } else if mesh.nh <= 400000 {
            for hh in 0..mesh.nh as i32 {
                if !mesh.he_dead(hh) {
                    try_e(hh, &mut best);
                }
            }
        }
        best
    }
    fn nearest_face_center(&self, mesh: &crate::mesh_ws::Mesh, cam: &dyn ViewCamera, x: f64, y: f64, radius: f64, vp: &M4) -> Option<Pick> {
        if mesh.nf > 200000 {
            return None;
        }
        let mut best: Option<Pick> = None;
        for f in 0..mesh.nf as i32 {
            if mesh.face_dead(f) {
                continue;
            }
            let w = apply(&self.m, mesh.face_center(f));
            let Some(s) = cam.project_vp(w, vp) else { continue };
            let d = js::hypot2(s[0] - x, s[1] - y);
            if d <= radius && best.as_ref().is_none_or(|b| d < b.dist) {
                best = Some(Pick { kind: "face", el: f, p: w, dist: d });
            }
        }
        best
    }
    /// Is world point p seen from the camera (no face of this mesh in front of it)?
    pub fn seen(&mut self, mesh: &crate::mesh_ws::Mesh, cam: &dyn ViewCamera, p: P3) -> bool {
        let o = if cam.persp() {
            cam.eye()
        } else {
            let Some(s) = cam.project(p) else { return true };
            let far = {
                let f = cam.far();
                if f == 0.0 { 1e4 } else { f }
            };
            let d = cam.ray(s[0], s[1]).d;
            sub(p, mul(d, far))
        };
        let dv = sub(p, o);
        let d = norm(dv);
        let l = js::hypot3(dv[0], dv[1], dv[2]);
        let h = self.hit(mesh, &Ray { o, d });
        match h {
            None => true,
            Some(h) => h.t >= l - (1e-6_f64).max(l * 1e-6),
        }
    }
    /// Elements whose point(s) project inside rect: vertices, edges with both ends in, faces with their centre in; with
    /// `seen` on, only those not hidden behind the mesh itself.
    pub fn in_rect(&mut self, mesh: &crate::mesh_ws::Mesh, cam: &dyn ViewCamera, rect: Rect, mode: &str, seen_only: bool) -> Vec<i32> {
        let vp = cam.view_proj();
        let x0 = rect.x0.min(rect.x1);
        let x1 = rect.x0.max(rect.x1);
        let y0 = rect.y0.min(rect.y1);
        let y1 = rect.y0.max(rect.y1);
        let m = self.m;
        let mut inside = vec![0u8; mesh.nv];
        for v in 0..mesh.nv as i32 {
            if mesh.vert_dead(v) {
                continue;
            }
            let w = apply(&m, mesh.pos(v));
            let Some(s) = cam.project_vp(w, &vp) else { continue };
            if s[0] < x0 || s[0] > x1 || s[1] < y0 || s[1] > y1 {
                continue;
            }
            if seen_only && mesh.nv <= 100000 && !self.seen(mesh, cam, lift_point(cam, w)) {
                continue;
            }
            inside[v as usize] = 1;
        }
        if mode == "vert" {
            return (0..mesh.nv as i32).filter(|&v| inside.get(v as usize).copied().unwrap_or(0) != 0).collect();
        }
        if mode == "edge" {
            let mut out = Vec::new();
            for h in 0..mesh.nh as i32 {
                if !mesh.he_dead(h)
                    && mesh.edge_of(h) == h
                    && inside.get(mesh.half_edge_vertex(h) as usize).copied().unwrap_or(0) != 0
                    && inside.get(mesh.head(h) as usize).copied().unwrap_or(0) != 0
                {
                    out.push(h);
                }
            }
            return out;
        }
        let mut out = Vec::new();
        for f in 0..mesh.nf as i32 {
            if mesh.face_dead(f) {
                continue;
            }
            let c = apply(&m, mesh.face_center(f));
            let Some(s) = cam.project_vp(c, &vp) else { continue };
            if s[0] < x0 || s[0] > x1 || s[1] < y0 || s[1] > y1 {
                continue;
            }
            if seen_only && mesh.nf <= 100000 && !self.seen(mesh, cam, lift_point(cam, c)) {
                continue;
            }
            out.push(f);
        }
        out
    }
}

/// Lift a world point a pixel and a half towards the eye (so a surface point is not hidden by its own face).
pub fn lift_point(cam: &dyn ViewCamera, p: P3) -> P3 {
    let n = sub(cam.eye(), p);
    let l = js::hypot3(n[0], n[1], n[2]);
    let l = if l == 0.0 { 1.0 } else { l };
    add(p, mul(n, (cam.pixel_size(p) * 1.5).max(1e-6) / l))
}
