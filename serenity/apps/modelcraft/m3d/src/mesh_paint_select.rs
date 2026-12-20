//! mesh/paint-select.js (0.14) — Paint select in a mesh being edited: which points, edges or faces lie under a circle
//! on screen. The same screen-space test the box and lasso use (a point, an edge's middle or a face's centre projected,
//! no ray per face); with `facing` on, what is turned away from the view or hidden behind a nearer face of the mesh is
//! skipped. Ported from `modelcraft-v0.14.0/app/mesh/paint-select.js`: brushPick, strokePick and applyPick.

use crate::js;
use crate::mesh_pick::{MeshPicker, ViewCamera, lift_point};
use crate::mesh_select::MeshSelection;
use crate::mesh_ws::Mesh;
use crate::vec::{apply, apply_dir, dot};

/// `brushPick(pk, cam, {x, y, r}, mode, {facing})`: element ids ('vert': vertex, 'edge': the edge's first half-edge,
/// 'face': face) inside a screen circle.
pub fn brush_pick(pk: &mut MeshPicker, mesh: &Mesh, cam: &dyn ViewCamera, c: (f64, f64, f64), mode: &str, facing: bool) -> Vec<i32> {
    let (cx, cy, r) = c;
    let m = pk.m;
    let vp = cam.view_proj();
    let r2 = r * r;
    let inside = |w: [f64; 3]| -> Option<[f64; 3]> {
        let s = cam.project_vp(w, &vp)?;
        if (s[0] - cx).powi(2) + (s[1] - cy).powi(2) <= r2 { Some(s) } else { None }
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
                    continue; // turned away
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

/// The same for a circle dragged from `from` to `to` ([x, y]), the circle taken every half radius along the way.
#[allow(clippy::too_many_arguments)]
pub fn stroke_pick(
    pk: &mut MeshPicker,
    mesh: &Mesh,
    cam: &dyn ViewCamera,
    from: [f64; 2],
    to: [f64; 2],
    r: f64,
    mode: &str,
    facing: bool,
) -> Vec<i32> {
    let l = js::hypot2(to[0] - from[0], to[1] - from[1]);
    let n = (l / (r / 2.0).max(1.0)).ceil().clamp(1.0, 64.0);
    let mut seen: Vec<i32> = Vec::new();
    let n = n as usize;
    for i in 1..=n {
        let k = i as f64 / n as f64;
        let cx = from[0] + (to[0] - from[0]) * k;
        let cy = from[1] + (to[1] - from[1]) * k;
        for e in brush_pick(pk, mesh, cam, (cx, cy, r), mode, facing) {
            if !seen.contains(&e) {
                seen.push(e);
            }
        }
    }
    seen
}

/// Put `ids` into the selection of the current mode: 'add', 'remove' or 'set' (replace); the other types follow.
pub fn apply_pick(sel: &mut MeshSelection, mesh: &Mesh, ids: &[i32], how: &str) {
    let mode = sel.mode.clone();
    if how == "set" {
        sel.clear();
    }
    for &x in ids {
        let xi = x.max(0) as usize;
        let on: u8 = if how == "remove" { 0 } else { 1 };
        if mode == "vert" {
            if let Some(slot) = sel.v.get_mut(xi) {
                *slot = on;
            }
        } else if mode == "edge" {
            if let Some(slot) = sel.e.get_mut(xi) {
                *slot = on;
            }
            let t = mesh.half_edge_twin(x);
            if t >= 0
                && let Some(slot) = sel.e.get_mut(t as usize)
            {
                *slot = on;
            }
        } else if let Some(slot) = sel.f.get_mut(xi) {
            *slot = on;
        }
    }
    sel.flush(mesh);
}
