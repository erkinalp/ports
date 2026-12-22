//! mesh/lasso-select.js (0.14) — Lasso select in a mesh being edited: the loop geometry, its even-odd point test and
//! lassoPick (the elements inside the loop: verts, edges by their middle, faces by their centre, with the facing and
//! occlusion test). Ported from `modelcraft-v0.14.0/app/mesh/lasso-select.js`.

/// `thin(pts, step)`: the loop with points closer than `step` px to the last kept one dropped.
pub fn thin(pts: &[[f64; 2]], step: f64) -> Vec<[f64; 2]> {
    let s2 = step * step;
    let mut out: Vec<[f64; 2]> = Vec::new();
    for p in pts {
        let ok = match out.last() {
            None => true,
            Some(q) => (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) >= s2,
        };
        if ok {
            out.push([p[0], p[1]]);
        }
    }
    out
}

use crate::mesh_pick::{MeshPicker, ViewCamera, lift_point};
use crate::vec::{apply, apply_dir, dot};

#[derive(Clone, Debug, PartialEq)]
pub struct Loop2 {
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// `makeLoop(pts)`: None when fewer than 3 points.
pub fn make_loop(pts: &[[f64; 2]]) -> Option<Loop2> {
    if pts.len() < 3 {
        return None;
    }
    let mut xs = Vec::with_capacity(pts.len());
    let mut ys = Vec::with_capacity(pts.len());
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in pts {
        xs.push(p[0]);
        ys.push(p[1]);
        if p[0] < x0 {
            x0 = p[0];
        }
        if p[0] > x1 {
            x1 = p[0];
        }
        if p[1] < y0 {
            y0 = p[1];
        }
        if p[1] > y1 {
            y1 = p[1];
        }
    }
    Some(Loop2 { xs, ys, x0, y0, x1, y1 })
}

/// `inLoop(loop, x, y)`: bounding box first, then the scanline even-odd count.
pub fn in_loop(l: &Loop2, x: f64, y: f64) -> bool {
    if x < l.x0 || x > l.x1 || y < l.y0 || y > l.y1 {
        return false;
    }
    let n = l.xs.len();
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (yi, yj) = (l.ys[i], l.ys[j]);
        if (yi > y) != (yj > y) && x < ((l.xs[j] - l.xs[i]) * (y - yi)) / (yj - yi) + l.xs[i] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// `lassoPick(pk, cam, pts, mode, {facing})`: the elements inside the lasso loop ('vert': vertex, 'edge': the edge's
/// first half-edge, 'face': face). The screen-space test is the box/brush one; `facing` skips what is turned away or
/// hidden behind a nearer face of the mesh.
pub fn lasso_pick(
    pk: &mut MeshPicker,
    mesh: &crate::mesh_ws::Mesh,
    cam: &dyn ViewCamera,
    pts: &[[f64; 2]],
    mode: &str,
    facing: bool,
) -> Vec<i32> {
    let thinned = thin(pts, 2.0);
    let Some(l) = make_loop(&thinned) else { return Vec::new() };
    let m = pk.m;
    let vp = cam.view_proj();
    let inside = |w: [f64; 3]| -> Option<[f64; 3]> {
        let s = cam.project_vp(w, &vp)?;
        if in_loop(&l, s[0], s[1]) { Some(s) } else { None }
    };
    let mut out = Vec::new();
    if mode == "vert" {
        for v in 0..mesh.nv as i32 {
            if mesh.vert_dead(v) {
                continue;
            }
            let w = apply(&m, mesh.pos(v));
            if inside(w).is_some() && (!facing || pk.seen(mesh, cam, lift_point(cam, w))) {
                out.push(v);
            }
        }
    } else if mode == "edge" {
        for h in 0..mesh.nh as i32 {
            if mesh.he_dead(h) || mesh.edge_of(h) != h {
                continue;
            }
            let a = apply(&m, mesh.pos(mesh.half_edge_vertex(h)));
            let b = apply(&m, mesh.pos(mesh.head(h)));
            let w = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, (a[2] + b[2]) / 2.0];
            if inside(w).is_some() && (!facing || pk.seen(mesh, cam, lift_point(cam, w))) {
                out.push(h);
            }
        }
    } else {
        for f in 0..mesh.nf as i32 {
            if mesh.face_dead(f) {
                continue;
            }
            let w = apply(&m, mesh.face_center(f));
            let Some(s) = inside(w) else { continue };
            if facing {
                let n = apply_dir(&m, mesh.face_normal(f));
                let d = cam.ray(s[0], s[1]).d;
                if dot(n, d) > 0.0 {
                    continue;
                }
                if !pk.seen(mesh, cam, lift_point(cam, w)) {
                    continue;
                }
            }
            out.push(f);
        }
    }
    out
}
