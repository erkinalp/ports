//! mesh/ops.js (0.7 MD.2) — the edit-mode operators of ModelCraft meshes. This first part ports the helpers the modifier
//! stack needs now: newVert, vertexNormals, deleteElems, mergeVerts, mergeByDistance (with remap) and smoothVerts.
//! Open from ops.js: extrude*, insetFaces, dissolve*, borderLoops/fill, subdivide, loopCut, ringFrom, bridgeLoops,
//! bevel, flipFaces, spin, bisect/knife/gridFill, slideRails, shrinkFatten, creases and falloffWeights.

use std::collections::{HashMap, HashSet};

use crate::mesh_ws::{AddFace, CornerSource, Domain, FL_DEAD, Mesh};
use crate::vec::P3;
use crate::vec::{add, mul, sub};

fn p3(m: &Mesh, v: i32) -> P3 {
    m.pos(v)
}
fn len(a: P3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// `newVert(m, p, from)`: a new vertex at p with the vertex layers of `from` (or zeros).
pub fn new_vert(m: &mut Mesh, p: P3, from: i32) -> i32 {
    let v = m.add_vertex(p[0], p[1], p[2]);
    if from >= 0 {
        let names: Vec<String> = m.layers.iter().filter(|l| l.domain == Domain::Vertex).map(|l| l.name.clone()).collect();
        for name in names {
            if let Some(vals) = m.get_attr(&name, from as usize)
                && vals.iter().any(|x| *x != 0.0)
            {
                let _ = m.set_attr(&name, v, &vals);
            }
        }
    }
    v
}

/// `vertexNormals(m, faces)`: each vertex's unit normal, its faces' raw normals summed by area (only `faces` when given).
pub fn vertex_normals(m: &Mesh, faces: Option<&[i32]>) -> Vec<f64> {
    let mut n = vec![0.0_f64; m.nv * 3];
    let list: Vec<i32> = match faces {
        Some(fs) => {
            let mut seen: HashSet<i32> = HashSet::new();
            fs.iter().copied().filter(|f| *f >= 0 && (*f as usize) < m.nf && !m.face_dead(*f) && seen.insert(*f)).collect()
        }
        None => (0..m.nf as i32).filter(|f| !m.face_dead(*f)).collect(),
    };
    for f in list {
        let t = m.face_normal_raw(f);
        for h in m.face_corners(f) {
            let v = m.half_edge_vertex(h) as usize;
            n[v * 3] += t[0];
            n[v * 3 + 1] += t[1];
            n[v * 3 + 2] += t[2];
        }
    }
    for v in 0..m.nv {
        let l = (n[v * 3] * n[v * 3] + n[v * 3 + 1] * n[v * 3 + 1] + n[v * 3 + 2] * n[v * 3 + 2]).sqrt();
        if l > 0.0 {
            n[v * 3] /= l;
            n[v * 3 + 1] /= l;
            n[v * 3 + 2] /= l;
        }
    }
    n
}

/// `deleteElems(m, {verts, edges, faces})`: delete those elements (faces on them too). Returns the faces removed.
pub fn delete_elems(m: &mut Mesh, verts: &[i32], edges: &[i32], faces: &[i32]) -> Vec<i32> {
    let mut gone: HashSet<i32> = HashSet::new();
    for &f in faces {
        if f >= 0 && (f as usize) < m.nf && !m.face_dead(f) {
            gone.insert(f);
        }
    }
    let vs: HashSet<i32> = verts.iter().copied().collect();
    for &h in edges {
        if !m.he_dead(h) {
            gone.insert(m.half_edge_face(h));
            let t = m.half_edge_twin(h);
            if t >= 0 {
                gone.insert(m.half_edge_face(t));
            }
        }
    }
    if !vs.is_empty() {
        for f in 0..m.nf as i32 {
            if !m.face_dead(f) && m.face_corners(f).iter().any(|h| vs.contains(&m.half_edge_vertex(*h))) {
                gone.insert(f);
            }
        }
    }
    let mut list: Vec<i32> = gone.iter().copied().collect();
    list.sort_unstable();
    m.remove_faces(&list, false);
    for v in vs {
        if !m.vert_dead(v) && m.vertex_half_edge(v) < 0 {
            m.set_vert_flag(v, FL_DEAD, true);
        }
    }
    list
}

fn remap(m: &mut Mesh, map: &HashMap<i32, i32>) {
    let mut touched: Vec<i32> = Vec::new();
    for f in 0..m.nf as i32 {
        if !m.face_dead(f) && m.face_corners(f).iter().any(|h| map.contains_key(&m.half_edge_vertex(*h))) {
            touched.push(f);
        }
    }
    let mut adds: Vec<AddFace> = Vec::new();
    for &f in &touched {
        let corners = m.face_corners(f);
        let vs: Vec<i32> = corners.iter().map(|h| map.get(&m.half_edge_vertex(*h)).copied().unwrap_or(m.half_edge_vertex(*h))).collect();
        let mut out: Vec<i32> = Vec::new();
        let mut oc: Vec<i32> = Vec::new();
        for i in 0..vs.len() {
            let prev = vs[(i + vs.len() - 1) % vs.len()];
            if vs[i] != prev {
                out.push(vs[i]);
                oc.push(corners[i]);
            }
        }
        let uniq: HashSet<i32> = out.iter().copied().collect();
        if out.len() < 3 || uniq.len() != out.len() {
            continue;
        }
        adds.push(AddFace {
            verts: out,
            mat: Some(m.face_mat_index(f)),
            from: Some(f),
            corners: Some(oc.into_iter().map(|c| Some(CornerSource::One(c))).collect()),
        });
    }
    let _ = m.replace_faces(&touched, &adds, false);
    let keys: Vec<i32> = map.keys().copied().collect();
    for v in keys {
        if !m.vert_dead(v) && m.vertex_half_edge(v) < 0 {
            m.set_vert_flag(v, FL_DEAD, true);
        }
    }
}

#[derive(Clone, Debug)]
pub enum MergeAt {
    Center,
    First,
    Last,
    Point([f64; 3]),
}

/// `mergeVerts(m, verts, at)`: merge the vertices, at their centre (default), the first/last, or a point.
pub fn merge_verts(m: &mut Mesh, verts: &[i32], at: MergeAt) -> i32 {
    let mut seen: HashSet<i32> = HashSet::new();
    let vs: Vec<i32> = verts.iter().copied().filter(|v| !m.vert_dead(*v) && seen.insert(*v)).collect();
    if vs.len() < 2 {
        return vs.first().copied().unwrap_or(-1);
    }
    let keep = match at {
        MergeAt::Last => vs[vs.len() - 1],
        _ => vs[0],
    };
    let p = match at {
        MergeAt::Point(p) => p,
        MergeAt::Center => {
            let mut p = [0.0; 3];
            for &v in &vs {
                p = add(p, p3(m, v));
            }
            mul(p, 1.0 / vs.len() as f64)
        }
        _ => p3(m, keep),
    };
    let map: HashMap<i32, i32> = vs.iter().map(|&v| (v, keep)).collect();
    remap(m, &map);
    m.set_pos(keep, p[0], p[1], p[2]);
    keep
}

/// `mergeByDistance(m, dist, verts)`: merge vertices closer than dist (among verts, else all) → how many merged away.
pub fn merge_by_distance(m: &mut Mesh, dist: f64, verts: Option<&[i32]>) -> usize {
    let mut seen: HashSet<i32> = HashSet::new();
    let vs: Vec<i32> = match verts {
        Some(list) => list.iter().copied().filter(|v| seen.insert(*v)).collect(),
        None => {
            let mut v = Vec::new();
            for i in 0..m.nv as i32 {
                if !seen.contains(&i) {
                    seen.insert(i);
                    v.push(i);
                }
            }
            v
        }
    };
    let live: Vec<i32> = vs.into_iter().filter(|v| !m.vert_dead(*v) && (*v as usize) < m.nv).collect();
    let cell = dist.max(1e-9);
    let mut grid: HashMap<(i64, i64, i64), Vec<i32>> = HashMap::new();
    let mut map: HashMap<i32, i32> = HashMap::new();
    for v in live {
        let p = p3(m, v);
        let c = ((p[0] / cell).floor() as i64, (p[1] / cell).floor() as i64, (p[2] / cell).floor() as i64);
        let mut hit = -1i32;
        'outer: for dx in -1..=1i64 {
            for dy in -1..=1i64 {
                for dz in -1..=1i64 {
                    if let Some(list) = grid.get(&(c.0 + dx, c.1 + dy, c.2 + dz)) {
                        for &w in list {
                            if len(sub(p3(m, w), p)) <= dist {
                                hit = w;
                                break 'outer;
                            }
                        }
                    }
                }
            }
        }
        if hit >= 0 {
            map.insert(v, hit);
            continue;
        }
        grid.entry(c).or_default().push(v);
    }
    let n = map.len();
    if n > 0 {
        remap(m, &map);
    }
    n
}

/// `smoothVerts(m, verts, {factor, repeat})`: Laplacian smoothing of the vertices (their neighbours' average), border
/// vertices using the two border neighbours.
pub fn smooth_verts(m: &mut Mesh, verts: &[i32], factor: f64, repeat: usize) {
    let mut seen: HashSet<i32> = HashSet::new();
    let vs: Vec<i32> = verts.iter().copied().filter(|v| !m.vert_dead(*v) && m.vertex_half_edge(*v) >= 0 && seen.insert(*v)).collect();
    for _ in 0..repeat {
        let mut next: Vec<P3> = Vec::with_capacity(vs.len());
        for &v in &vs {
            let border = m.is_boundary_vert(v);
            let ring = m.outgoing(v);
            let mut nb: Vec<i32> = if border {
                let a = m.half_edge_vertex(m.half_edge_prev(ring[0]));
                let b = m.half_edge_vertex(m.half_edge_next(ring[ring.len() - 1]));
                let _ = b;
                // JS: nb = [head(ring[last]), hV[hPv[ring[0]]]]
                vec![m.half_edge_next_v(ring[ring.len() - 1]), m.half_edge_vertex(m.half_edge_prev(ring[0]))]
            } else {
                ring.iter().map(|h| m.half_edge_next_v(*h)).collect()
            };
            if nb.is_empty() {
                nb.push(v);
            }
            let mut c = [0.0; 3];
            for w in &nb {
                c = add(c, p3(m, *w));
            }
            c = mul(c, 1.0 / nb.len() as f64);
            let p = p3(m, v);
            next.push([p[0] + (c[0] - p[0]) * factor, p[1] + (c[1] - p[1]) * factor, p[2] + (c[2] - p[2]) * factor]);
        }
        for (i, &v) in vs.iter().enumerate() {
            m.set_pos(v, next[i][0], next[i][1], next[i][2]);
        }
    }
}
