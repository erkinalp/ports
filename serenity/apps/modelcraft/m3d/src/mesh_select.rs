//! mesh/select.js (0.7 MD.2) — what is selected in a mesh being edited, kept beside the mesh (not an undo step): three
//! modes (vert, edge, face) each with a Uint8Array indexed like the mesh's slots; `flush` makes the other two types
//! follow the mode's; linked/grow/shrink, edge loops and rings, face loops, angle-delimited selection and sharp edges.
//! Ported from `modelcraft-v0.14.0/app/mesh/select.js`.

use crate::jsmath::JsMath;
use crate::mesh_ws::{FL_HIDE, Mesh};

pub const MODES: [&str; 3] = ["vert", "edge", "face"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub verts: usize,
    pub edges: usize,
    pub faces: usize,
}

#[derive(Clone, Debug)]
pub struct MeshSelection {
    pub mode: String,
    pub v: Vec<u8>,
    pub e: Vec<u8>,
    pub f: Vec<u8>,
}

fn local_boundary_vert(mesh: &Mesh, v: i32) -> bool {
    let ring = mesh.outgoing_ro(v);
    ring.last().is_some_and(|&h| mesh.half_edge_twin(h) < 0)
}

fn mode_index(m: &str) -> Option<usize> {
    MODES.iter().position(|x| *x == m)
}

impl MeshSelection {
    pub fn new(mesh: &Mesh, mode: &str) -> MeshSelection {
        let mode = if MODES.contains(&mode) { mode } else { "vert" };
        let mut s = MeshSelection { mode: mode.to_string(), v: Vec::new(), e: Vec::new(), f: Vec::new() };
        s.fit(mesh);
        s
    }
    fn grow_arr(a: &mut Vec<u8>, n: usize) {
        if a.len() >= n {
            return;
        }
        let mut b = vec![0u8; n.max(a.len() * 2)];
        b[..a.len()].copy_from_slice(a);
        *a = b;
    }
    /// Make room for elements the mesh gained (new ones start unselected; elements now dead are dropped).
    pub fn fit(&mut self, mesh: &Mesh) {
        Self::grow_arr(&mut self.v, mesh.nv);
        Self::grow_arr(&mut self.e, mesh.nh);
        Self::grow_arr(&mut self.f, mesh.nf);
        for i in 0..mesh.nv.min(self.v.len()) {
            if self.v[i] != 0 && mesh.vert_dead(i as i32) {
                self.v[i] = 0;
            }
        }
        for i in 0..mesh.nh.min(self.e.len()) {
            if self.e[i] != 0 && mesh.he_dead(i as i32) {
                self.e[i] = 0;
            }
        }
        for i in 0..mesh.nf.min(self.f.len()) {
            if self.f[i] != 0 && mesh.face_dead(i as i32) {
                self.f[i] = 0;
            }
        }
    }
    pub fn clear(&mut self) {
        self.v.fill(0);
        self.e.fill(0);
        self.f.fill(0);
    }
    fn hidden_or_dead(&self, mesh: &Mesh, v: i32) -> bool {
        mesh.vert_dead(v) || mesh.vert_flag(v, FL_HIDE)
    }
    /// Everything that shows (hidden faces and what only they use stay out).
    pub fn all(&mut self, mesh: &Mesh) {
        self.clear();
        for f in 0..mesh.nf {
            if self.live(mesh, f as i32) {
                self.f[f] = 1;
            }
        }
        self.flush_from(mesh, "face");
        if self.mode == "vert" {
            for v in 0..mesh.nv {
                if !self.hidden_or_dead(mesh, v as i32) && mesh.vertex_half_edge(v as i32) < 0 {
                    self.v[v] = 1; // loose points too
                }
            }
        }
    }
    pub fn invert(&mut self, mesh: &Mesh) {
        if self.mode == "face" {
            for f in 0..mesh.nf {
                self.f[f] = if self.live(mesh, f as i32) && self.f[f] == 0 { 1 } else { 0 };
            }
            self.flush_from(mesh, "face");
        } else if self.mode == "edge" {
            for h in 0..mesh.nh {
                self.e[h] = if self.live_he(mesh, h as i32) && self.e[h] == 0 { 1 } else { 0 };
            }
            self.flush_from(mesh, "edge");
        } else {
            for v in 0..mesh.nv {
                self.v[v] = if !self.hidden_or_dead(mesh, v as i32) && self.v[v] == 0 { 1 } else { 0 };
            }
            self.flush_from(mesh, "vert");
        }
    }
    pub fn live(&self, mesh: &Mesh, f: i32) -> bool {
        !(mesh.face_dead(f) || mesh.face_flag(f, FL_HIDE))
    }
    pub fn live_he(&self, mesh: &Mesh, h: i32) -> bool {
        !mesh.he_dead(h) && !mesh.face_flag(mesh.half_edge_face(h), FL_HIDE)
    }
    pub fn set_mode(&mut self, mesh: &Mesh, mode: &str) {
        let Some(new_i) = mode_index(mode) else { return };
        if mode == self.mode {
            return;
        }
        let from = self.mode.clone();
        self.mode = mode.to_string();
        // going to a coarser mode keeps only what is wholly selected; to a finer one keeps what the old one held
        let Some(from_i) = mode_index(&from) else { return };
        if new_i > from_i {
            self.flush_from(mesh, &from);
        } else {
            self.flush_from(mesh, mode);
        }
    }
    /// Make the other element types follow `src` (the mode's type, by default).
    pub fn flush_from(&mut self, mesh: &Mesh, src: &str) {
        if src == "vert" {
            self.e.fill(0);
            self.f.fill(0);
            for h in 0..mesh.nh {
                let a = mesh.half_edge_vertex(h as i32);
                let b = mesh.head(h as i32);
                if self.live_he(mesh, h as i32)
                    && self.v.get(a as usize).copied().unwrap_or(0) != 0
                    && self.v.get(b as usize).copied().unwrap_or(0) != 0
                {
                    self.e[h] = 1;
                }
            }
            for f in 0..mesh.nf {
                if !self.live(mesh, f as i32) {
                    continue;
                }
                let cs = mesh.face_corners(f as i32);
                if cs.iter().all(|h| self.v.get(mesh.half_edge_vertex(*h) as usize).copied().unwrap_or(0) != 0) {
                    self.f[f] = 1;
                }
            }
        } else if src == "edge" {
            self.v.fill(0);
            self.f.fill(0);
            for h in 0..mesh.nh {
                if self.e.get(h).copied().unwrap_or(0) != 0 {
                    let a = mesh.half_edge_vertex(h as i32);
                    let b = mesh.head(h as i32);
                    if (a as usize) < self.v.len() {
                        self.v[a as usize] = 1;
                    }
                    if (b as usize) < self.v.len() {
                        self.v[b as usize] = 1;
                    }
                    let t = mesh.half_edge_twin(h as i32);
                    if t >= 0 && (t as usize) < self.e.len() {
                        self.e[t as usize] = 1;
                    }
                }
            }
            for f in 0..mesh.nf {
                if !self.live(mesh, f as i32) {
                    continue;
                }
                let cs = mesh.face_corners(f as i32);
                if cs.iter().all(|h| self.e.get(*h as usize).copied().unwrap_or(0) != 0) {
                    self.f[f] = 1;
                }
            }
        } else {
            self.v.fill(0);
            self.e.fill(0);
            for f in 0..mesh.nf {
                if self.f.get(f).copied().unwrap_or(0) == 0 {
                    continue;
                }
                for h in mesh.face_corners(f as i32) {
                    if (h as usize) < self.e.len() {
                        self.e[h as usize] = 1;
                    }
                    let t = mesh.half_edge_twin(h);
                    if t >= 0 && (t as usize) < self.e.len() {
                        self.e[t as usize] = 1;
                    }
                    let v = mesh.half_edge_vertex(h);
                    if (v as usize) < self.v.len() {
                        self.v[v as usize] = 1;
                    }
                }
            }
        }
    }
    pub fn flush(&mut self, mesh: &Mesh) {
        let mode = self.mode.clone();
        self.flush_from(mesh, &mode);
    }
    fn set_one(&mut self, which: u8, i: i32, how: &str) {
        if how == "set" {
            self.clear();
        }
        let arr = match which {
            0 => &mut self.v,
            1 => &mut self.e,
            _ => &mut self.f,
        };
        let Some(slot) = arr.get_mut(i.max(0) as usize) else { return };
        if how == "set" || how == "add" {
            *slot = 1;
        } else if how == "remove" {
            *slot = 0;
        } else {
            *slot = if *slot != 0 { 0 } else { 1 };
        }
    }
    pub fn pick_vert(&mut self, mesh: &Mesh, v: i32, how: &str) {
        self.set_one(0, v, how);
        self.flush_from(mesh, "vert");
    }
    pub fn pick_edge(&mut self, mesh: &Mesh, h: i32, how: &str) {
        let t = mesh.half_edge_twin(h);
        let was = self.e.get(h.max(0) as usize).copied().unwrap_or(0);
        self.set_one(1, h, how);
        let now = self.e.get(h.max(0) as usize).copied().unwrap_or(0);
        if t >= 0 && (t as usize) < self.e.len() {
            self.e[t as usize] = now;
        }
        if how == "set" || was != now {
            self.flush_from(mesh, "edge");
        }
    }
    pub fn pick_face(&mut self, mesh: &Mesh, f: i32, how: &str) {
        self.set_one(2, f, how);
        self.flush_from(mesh, "face");
    }
    pub fn verts(&self, mesh: &Mesh) -> Vec<i32> {
        (0..mesh.nv).filter(|&v| self.v.get(v).copied().unwrap_or(0) != 0).map(|v| v as i32).collect()
    }
    pub fn edges(&self, mesh: &Mesh) -> Vec<i32> {
        (0..mesh.nh).filter(|&h| self.e.get(h).copied().unwrap_or(0) != 0 && mesh.edge_of(h as i32) == h as i32).map(|h| h as i32).collect()
    }
    pub fn faces(&self, mesh: &Mesh) -> Vec<i32> {
        (0..mesh.nf).filter(|&f| self.f.get(f).copied().unwrap_or(0) != 0).map(|f| f as i32).collect()
    }
    pub fn counts(&self, mesh: &Mesh) -> Counts {
        Counts { verts: self.verts(mesh).len(), edges: self.edges(mesh).len(), faces: self.faces(mesh).len() }
    }
    pub fn empty(&self) -> bool {
        !self.v.iter().any(|x| *x != 0)
    }
    fn flood_faces(&mut self, mesh: &Mesh, todo: &mut Vec<i32>, seen: &mut [u8], cross: &mut dyn FnMut(i32) -> bool) {
        while let Some(f) = todo.pop() {
            for h in mesh.face_corners(f) {
                let t = mesh.half_edge_twin(h);
                if t < 0 || !cross(h) {
                    continue;
                }
                let g = mesh.half_edge_face(t);
                if g >= 0 && (g as usize) < seen.len() && seen[g as usize] == 0 && self.live(mesh, g) {
                    seen[g as usize] = 1;
                    todo.push(g);
                }
            }
        }
    }
    /// Everything joined to what is selected, through faces.
    pub fn linked(&mut self, mesh: &Mesh) {
        let mut seen = vec![0u8; mesh.nf];
        let mut todo: Vec<i32> = Vec::new();
        for h in 0..mesh.nh {
            let hh = h as i32;
            if self.live_he(mesh, hh) && self.v.get(mesh.half_edge_vertex(hh) as usize).copied().unwrap_or(0) != 0 {
                let f = mesh.half_edge_face(hh);
                if f >= 0 && (f as usize) < seen.len() && seen[f as usize] == 0 {
                    seen[f as usize] = 1;
                    todo.push(f);
                }
            }
        }
        self.flood_faces(mesh, &mut todo, &mut seen, &mut |_| true);
        for f in 0..mesh.nf {
            if seen[f] != 0 {
                self.f[f] = 1;
            }
        }
        self.flush_from(mesh, "face");
    }
    /// The connected piece of one face (or of the face of a half-edge / vertex), optionally stopping at edges `stop(h)`.
    pub fn linked_from(&mut self, mesh: &Mesh, el: i32, kind: &str, how: &str, mut stop: impl FnMut(i32) -> bool) {
        let f0 = if kind == "face" {
            el
        } else if kind == "edge" {
            mesh.half_edge_face(el)
        } else {
            let h = mesh.vertex_half_edge(el);
            if h >= 0 { mesh.half_edge_face(h) } else { -1 }
        };
        if f0 < 0 {
            return;
        }
        if how == "set" {
            self.clear();
        }
        let mut seen = vec![0u8; mesh.nf];
        if (f0 as usize) < seen.len() {
            seen[f0 as usize] = 1;
        }
        let mut todo = vec![f0];
        let mut cross = |h: i32| !stop(h);
        self.flood_faces(mesh, &mut todo, &mut seen, &mut cross);
        for f in 0..mesh.nf {
            if seen[f] != 0 {
                self.f[f] = if how == "remove" { 0 } else { 1 };
            }
        }
        self.flush_from(mesh, "face");
    }
    /// Add the elements next to the selection (through faces).
    pub fn grow(&mut self, mesh: &Mesh) {
        let mut add = vec![0u8; mesh.nv];
        for f in 0..mesh.nf {
            if !self.live(mesh, f as i32) {
                continue;
            }
            let cs = mesh.face_corners(f as i32);
            if cs.iter().any(|h| self.v.get(mesh.half_edge_vertex(*h) as usize).copied().unwrap_or(0) != 0) {
                for h in &cs {
                    let vb = mesh.half_edge_vertex(*h);
                    if (vb as usize) < add.len() {
                        add[vb as usize] = 1;
                    }
                }
            }
        }
        if self.mode == "face" {
            for f in 0..mesh.nf {
                if !self.live(mesh, f as i32) {
                    continue;
                }
                let cs = mesh.face_corners(f as i32);
                if cs.iter().any(|h| self.v.get(mesh.half_edge_vertex(*h) as usize).copied().unwrap_or(0) != 0) {
                    self.f[f] = 1;
                }
            }
            self.flush_from(mesh, "face");
            return;
        }
        for v in 0..mesh.nv {
            if add[v] != 0 {
                self.v[v] = 1;
            }
        }
        self.flush_from(mesh, "vert");
    }
    /// Drop the elements on the edge of the selection.
    pub fn shrink(&mut self, mesh: &Mesh) {
        if self.mode == "face" {
            let mut keep = vec![0u8; mesh.nf];
            for f in 0..mesh.nf {
                if self.f.get(f).copied().unwrap_or(0) == 0 {
                    continue;
                }
                let cs = mesh.face_corners(f as i32);
                keep[f] = if cs.iter().all(|h| {
                    let t = mesh.half_edge_twin(*h);
                    t >= 0 && self.f.get(mesh.half_edge_face(t) as usize).copied().unwrap_or(0) != 0
                }) {
                    1
                } else {
                    0
                };
            }
            self.f = keep;
            self.flush_from(mesh, "face");
            return;
        }
        let mut drop = vec![0u8; mesh.nv];
        for f in 0..mesh.nf {
            if !self.live(mesh, f as i32) {
                continue;
            }
            let cs = mesh.face_corners(f as i32);
            if cs.iter().any(|h| self.v.get(mesh.half_edge_vertex(*h) as usize).copied().unwrap_or(0) == 0) {
                for h in &cs {
                    let vb = mesh.half_edge_vertex(*h);
                    if (vb as usize) < drop.len() {
                        drop[vb as usize] = 1;
                    }
                }
            }
        }
        for v in 0..mesh.nv {
            if mesh.vertex_half_edge(v as i32) >= 0 && local_boundary_vert(mesh, v as i32) {
                drop[v] = 1;
            }
        }
        for v in 0..mesh.nv {
            if drop[v] != 0 {
                self.v[v] = 0;
            }
        }
        self.flush_from(mesh, "vert");
    }
    /// The edge loop through half-edge h: across each vertex with four edges to the edge opposite, along an open border
    /// to the next border edge; it stops at a vertex of another valence or where it comes back. → half-edges.
    pub fn loop_edges(&self, mesh: &Mesh, h: i32) -> Vec<i32> {
        if mesh.half_edge_twin(h) < 0 {
            // an open border: the whole border it is on
            let mut out = Vec::new();
            let mut seen: Vec<i32> = Vec::new();
            let mut g = h;
            let mut i = 0usize;
            while g >= 0 && !seen.contains(&g) && i < 1_000_000 {
                seen.push(g);
                out.push(mesh.edge_of(g));
                g = self.next_border(mesh, g);
                i += 1;
            }
            return out;
        }
        let mut out = vec![mesh.edge_of(h)];
        let mut seen = out.clone();
        for start in [h, mesh.half_edge_twin(h)] {
            let mut cur = start;
            for _ in 0..1_000_000 {
                let nx = self.next_loop(mesh, cur);
                if nx < 0 {
                    break;
                }
                let k = mesh.edge_of(nx);
                if seen.contains(&k) {
                    break;
                }
                seen.push(k);
                out.push(k);
                cur = nx;
            }
        }
        out
    }
    /// After half-edge h (a → b), the edge leaving b on the far side of a four-edge vertex, as a half-edge from b; -1 if
    /// none.
    pub fn next_loop(&self, mesh: &Mesh, h: i32) -> i32 {
        let b = mesh.head(h);
        let ring = mesh.outgoing_ro(b);
        if ring.len() != 4 || local_boundary_vert(mesh, b) {
            return -1;
        }
        let back = mesh.half_edge_twin(h); // b → a
        let Some(i) = ring.iter().position(|x| *x == back) else { return -1 };
        ring.get((i + 2) % 4).copied().unwrap_or(-1)
    }
    /// Along an open border: the next border half-edge after h (both have their face on the same side).
    pub fn next_border(&self, mesh: &Mesh, h: i32) -> i32 {
        let mut g = mesh.half_edge_next(h);
        for _ in 0..1_000_000 {
            if g < 0 {
                return -1;
            }
            if mesh.half_edge_twin(g) < 0 {
                return g;
            }
            g = mesh.half_edge_next(mesh.half_edge_twin(g));
            if g == h {
                return -1;
            }
        }
        -1
    }
    /// The edge ring through h: across quads to the opposite edge, both ways. → half-edges (one per edge).
    pub fn ring_edges(&self, mesh: &Mesh, h: i32) -> Vec<i32> {
        let mut out = vec![mesh.edge_of(h)];
        let mut seen = out.clone();
        for start in [h, mesh.half_edge_twin(h)] {
            let mut cur = start;
            for _ in 0..1_000_000 {
                if cur < 0 {
                    break;
                }
                let f = mesh.half_edge_face(cur);
                if mesh.face_size(f) != 4 || !self.live(mesh, f) {
                    break;
                }
                let opp = mesh.half_edge_next(mesh.half_edge_next(cur));
                let k = mesh.edge_of(opp);
                if seen.contains(&k) {
                    break;
                }
                seen.push(k);
                out.push(k);
                cur = mesh.half_edge_twin(opp);
            }
        }
        out
    }
    pub fn loop_edge(&mut self, mesh: &Mesh, h: i32, how: &str) {
        let list = self.loop_edges(mesh, h);
        self.pick_edges(mesh, &list, how);
    }
    pub fn ring_edge(&mut self, mesh: &Mesh, h: i32, how: &str) {
        let list = self.ring_edges(mesh, h);
        self.pick_edges(mesh, &list, how);
    }
    /// The faces of the ring through h (a face loop).
    pub fn face_loop(&mut self, mesh: &Mesh, h: i32, how: &str) {
        let mut faces: Vec<i32> = Vec::new();
        for e in self.ring_edges(mesh, h) {
            for x in [e, mesh.half_edge_twin(e)] {
                if x >= 0 && mesh.face_size(mesh.half_edge_face(x)) == 4 {
                    let f = mesh.half_edge_face(x);
                    if !faces.contains(&f) {
                        faces.push(f);
                    }
                }
            }
        }
        if how == "set" {
            self.clear();
        }
        for f in faces {
            if (f as usize) < self.f.len() {
                self.f[f as usize] = if how == "remove" { 0 } else { 1 };
            }
        }
        self.flush_from(mesh, "face");
    }
    pub fn pick_edges(&mut self, mesh: &Mesh, list: &[i32], how: &str) {
        if how == "set" {
            self.clear();
        }
        for &h in list {
            let on = if how == "remove" { 0 } else { 1 };
            if (h as usize) < self.e.len() {
                self.e[h as usize] = on;
            }
            let t = mesh.half_edge_twin(h);
            if t >= 0 && (t as usize) < self.e.len() {
                self.e[t as usize] = on;
            }
        }
        self.flush_from(mesh, "edge");
    }
    /// Faces joined to the selection whose normals turn less than `deg` across each edge.
    pub fn by_angle(&mut self, mesh: &Mesh, deg: f64) {
        let lim = (deg * core::f64::consts::PI / 180.0).jcos();
        let mut n = vec![0.0_f64; mesh.nf * 3];
        for f in 0..mesh.nf {
            if self.live(mesh, f as i32) {
                let nn = mesh.face_normal(f as i32);
                n[f * 3] = nn[0];
                n[f * 3 + 1] = nn[1];
                n[f * 3 + 2] = nn[2];
            }
        }
        let mut seen = vec![0u8; mesh.nf];
        let mut todo: Vec<i32> = Vec::new();
        for f in 0..mesh.nf {
            let seeded = self.f.get(f).copied().unwrap_or(0) != 0 || (self.mode != "face" && self.faces_touch_sel(mesh, f as i32));
            if seeded {
                seen[f] = 1;
                todo.push(f as i32);
            }
        }
        let mode_face = self.mode == "face";
        let _ = mode_face;
        {
            let mut cross = |h: i32| -> bool {
                let t = mesh.half_edge_twin(h);
                if t < 0 {
                    return false;
                }
                let a = mesh.half_edge_face(h) as usize * 3;
                let b = mesh.half_edge_face(t) as usize * 3;
                n.get(a).copied().unwrap_or(0.0) * n.get(b).copied().unwrap_or(0.0)
                    + n.get(a + 1).copied().unwrap_or(0.0) * n.get(b + 1).copied().unwrap_or(0.0)
                    + n.get(a + 2).copied().unwrap_or(0.0) * n.get(b + 2).copied().unwrap_or(0.0)
                    >= lim
            };
            self.flood_faces(mesh, &mut todo, &mut seen, &mut cross);
        }
        for f in 0..mesh.nf {
            if seen[f] != 0 {
                self.f[f] = 1;
            }
        }
        self.flush_from(mesh, "face");
    }
    pub fn faces_touch_sel(&self, mesh: &Mesh, f: i32) -> bool {
        let cs = mesh.face_corners(f);
        cs.iter().any(|h| self.v.get(mesh.half_edge_vertex(*h) as usize).copied().unwrap_or(0) != 0)
    }
    /// Edges where the faces turn more than `deg` (select sharp edges).
    pub fn sharp(&mut self, mesh: &Mesh, deg: f64) {
        let lim = (deg * core::f64::consts::PI / 180.0).jcos();
        self.clear();
        for h in 0..mesh.nh as i32 {
            let t = mesh.half_edge_twin(h);
            if !self.live_he(mesh, h) || t < 0 || t < h {
                continue;
            }
            let a = mesh.face_normal(mesh.half_edge_face(h));
            let b = mesh.face_normal(mesh.half_edge_face(t));
            if a[0] * b[0] + a[1] * b[1] + a[2] * b[2] < lim {
                self.e[h as usize] = 1;
                self.e[t as usize] = 1;
            }
        }
        self.flush_from(mesh, "edge");
    }
}
