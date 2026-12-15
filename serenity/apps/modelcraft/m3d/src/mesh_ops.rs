//! mesh/ops.js (0.7 MD.2) — the edit-mode operators of ModelCraft meshes. This first part ports the helpers the modifier
//! stack needs now: newVert, vertexNormals, deleteElems, mergeVerts, mergeByDistance (with remap) and smoothVerts.
//! Open from ops.js: extrude*, insetFaces, dissolve*, borderLoops/fill, subdivide, loopCut, ringFrom, bridgeLoops,
//! bevel, flipFaces, spin, bisect/knife/gridFill, slideRails, shrinkFatten, creases and falloffWeights.

use std::collections::{HashMap, HashSet};

use crate::mesh_ws::{AddFace, CornerSource, Domain, FL_DEAD, Mesh};
use crate::vec::P3;
use crate::vec::{add, cross, dot, lerp, mul, norm, sub};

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

// ---- the next ops group: dissolve, fill, flip, slide, shrink/fatten, crease, falloff ----

pub fn live_faces(m: &Mesh, faces: &[i32]) -> Vec<i32> {
    let mut seen: HashSet<i32> = HashSet::new();
    faces.iter().copied().filter(|f| *f >= 0 && (*f as usize) < m.nf && !m.face_dead(*f) && seen.insert(*f)).collect()
}

/// `borderLoops(m, set)`: the border loops of a set of faces, each a list of half-edges (inside the set) in order.
pub fn border_loops(m: &Mesh, set: &HashSet<i32>) -> Vec<Vec<i32>> {
    let mut border: Vec<i32> = Vec::new();
    for &f in set {
        for h in m.face_corners(f) {
            let t = m.half_edge_twin(h);
            if t < 0 || !set.contains(&m.half_edge_face(t)) {
                border.push(h);
            }
        }
    }
    let mut from: HashMap<i32, i32> = HashMap::new();
    for &h in &border {
        let v = m.half_edge_vertex(h);
        if from.contains_key(&v) {
            return Vec::new();
        }
        from.insert(v, h);
    }
    let mut used: HashSet<i32> = HashSet::new();
    let mut loops: Vec<Vec<i32>> = Vec::new();
    for &h0 in &border {
        if used.contains(&h0) {
            continue;
        }
        let mut lp: Vec<i32> = Vec::new();
        let mut h = h0;
        for _ in 0..1_000_000 {
            used.insert(h);
            lp.push(h);
            let nx = from.get(&m.half_edge_next_v(h)).copied();
            match nx {
                Some(x) if x != h0 => h = x,
                _ => break,
            }
        }
        loops.push(lp);
    }
    loops
}

/// `dissolveFaces(m, faces)`: each connected piece with one border loop becomes one face.
pub fn dissolve_faces(m: &mut Mesh, faces: &[i32]) -> Vec<i32> {
    let r = live_faces(m, faces);
    let in_r: HashSet<i32> = r.iter().copied().collect();
    let mut done: HashSet<i32> = HashSet::new();
    let mut made: Vec<i32> = Vec::new();
    for &f0 in &r {
        if done.contains(&f0) {
            continue;
        }
        let mut piece = vec![f0];
        let mut seen: HashSet<i32> = HashSet::new();
        seen.insert(f0);
        let mut i = 0usize;
        while i < piece.len() {
            let f = piece[i];
            for h in m.face_corners(f) {
                let t = m.half_edge_twin(h);
                if t >= 0 {
                    let g = m.half_edge_face(t);
                    if in_r.contains(&g) && seen.insert(g) {
                        piece.push(g);
                    }
                }
            }
            i += 1;
        }
        for &f in &piece {
            done.insert(f);
        }
        let set: HashSet<i32> = piece.iter().copied().collect();
        let loops = border_loops(m, &set);
        if loops.len() != 1 {
            continue;
        }
        let lp = &loops[0];
        let add = AddFace {
            verts: lp.iter().map(|h| m.half_edge_vertex(*h)).collect(),
            mat: Some(m.face_mat_index(f0)),
            from: Some(f0),
            corners: Some(lp.iter().map(|h| Some(CornerSource::One(*h))).collect()),
        };
        match m.replace_faces(&piece, &[add], false) {
            Ok(res) => made.extend(res.faces),
            Err(_) => {}
        }
    }
    made
}

/// `dissolveEdges(m, edges)`: the two faces on each are joined (each group becomes one).
pub fn dissolve_edges(m: &mut Mesh, edges: &[i32]) -> Vec<i32> {
    let inner: Vec<i32> = edges.iter().copied().filter(|h| !m.he_dead(*h) && m.half_edge_twin(*h) >= 0).collect();
    let mut parent: HashMap<i32, i32> = HashMap::new();
    fn find(parent: &mut HashMap<i32, i32>, mut x: i32) -> i32 {
        while parent.get(&x).copied().unwrap_or(x) != x {
            let p = parent.get(&x).copied().unwrap_or(x);
            let pp = parent.get(&p).copied().unwrap_or(p);
            parent.insert(x, pp);
            x = pp;
        }
        x
    }
    for &h in &inner {
        for f in [m.half_edge_face(h), m.half_edge_face(m.half_edge_twin(h))] {
            parent.entry(f).or_insert(f);
        }
    }
    for &h in &inner {
        let a = find(&mut parent, m.half_edge_face(h));
        let b = find(&mut parent, m.half_edge_face(m.half_edge_twin(h)));
        if a != b {
            parent.insert(a, b);
        }
    }
    let keys: Vec<i32> = parent.keys().copied().collect();
    let mut groups: HashMap<i32, Vec<i32>> = HashMap::new();
    for f in keys {
        let r = find(&mut parent, f);
        groups.entry(r).or_default().push(f);
    }
    let mut made = Vec::new();
    for g in groups.values() {
        made.extend(dissolve_faces(m, g));
    }
    made
}

/// `dissolveVerts(m, verts)`: the faces round each become one face without it (a fan or a corner in a line).
pub fn dissolve_verts(m: &mut Mesh, verts: &[i32]) -> Vec<i32> {
    let mut made = Vec::new();
    for &v in verts {
        if m.vert_dead(v) || m.vertex_half_edge(v) < 0 {
            continue;
        }
        let ring = m.outgoing(v);
        let mut seen: HashSet<i32> = HashSet::new();
        let mut faces: Vec<i32> = Vec::new();
        for h in &ring {
            let f = m.half_edge_face(*h);
            if seen.insert(f) {
                faces.push(f);
            }
        }
        if faces.len() == 1 || (ring.len() == 2 && m.is_boundary_vert(v)) {
            let mut adds: Vec<AddFace> = Vec::new();
            for &f in &faces {
                let cs: Vec<i32> = m.face_corners(f).into_iter().filter(|h| m.half_edge_vertex(*h) != v).collect();
                if cs.len() >= 3 {
                    adds.push(AddFace {
                        verts: cs.iter().map(|h| m.half_edge_vertex(*h)).collect(),
                        mat: Some(m.face_mat_index(f)),
                        from: Some(f),
                        corners: Some(cs.iter().map(|h| Some(CornerSource::One(*h))).collect()),
                    });
                }
            }
            let _ = m.replace_faces(&faces, &adds, false);
            if !m.vert_dead(v) && m.vertex_half_edge(v) < 0 {
                m.set_vert_flag(v, FL_DEAD, true);
            }
            continue;
        }
        let set: HashSet<i32> = faces.iter().copied().collect();
        let loops = border_loops(m, &set);
        if loops.len() != 1 {
            continue;
        }
        let lp: Vec<i32> = loops[0].iter().copied().filter(|h| m.half_edge_vertex(*h) != v).collect();
        if lp.len() < 3 {
            continue;
        }
        let add = AddFace {
            verts: lp.iter().map(|h| m.half_edge_vertex(*h)).collect(),
            mat: Some(m.face_mat_index(faces[0])),
            from: Some(faces[0]),
            corners: Some(lp.iter().map(|h| Some(CornerSource::One(*h))).collect()),
        };
        match m.replace_faces(&faces, &[add], false) {
            Ok(r) => {
                if !m.vert_dead(v) && m.vertex_half_edge(v) < 0 {
                    m.set_vert_flag(v, FL_DEAD, true);
                }
                made.extend(r.faces);
            }
            Err(_) => continue,
        }
    }
    made
}

/// `fill(m, {verts, edges})`: close an open border loop with one face, or a quad between two facing open edges.
pub fn fill(m: &mut Mesh, verts: &[i32], edges: &[i32]) -> Result<i32, &'static str> {
    let mut vs: HashSet<i32> = verts.iter().copied().collect();
    for &h in edges {
        vs.insert(m.half_edge_vertex(h));
        vs.insert(m.half_edge_next_v(h));
    }
    let mut open: Vec<i32> = Vec::new();
    for h in 0..m.nh as i32 {
        if !m.he_dead(h) && m.half_edge_twin(h) < 0 && vs.contains(&m.half_edge_vertex(h)) && vs.contains(&m.half_edge_next_v(h)) {
            open.push(h);
        }
    }
    if open.is_empty() {
        return Err("need_border");
    }
    let mut from: HashMap<i32, i32> = HashMap::new();
    for &h in &open {
        from.insert(m.half_edge_vertex(h), h);
    }
    let mut lp: Vec<i32> = Vec::new();
    let mut in_loop: HashSet<i32> = HashSet::new();
    let mut h = open[0];
    let mut closed = false;
    for _ in 0..1_000_000 {
        lp.push(h);
        in_loop.insert(h);
        let nx = from.get(&m.half_edge_next_v(h)).copied();
        match nx {
            Some(x) if x != open[0] && !in_loop.contains(&x) => h = x,
            Some(x) if x == open[0] => {
                closed = true;
                break;
            }
            _ => break,
        }
    }
    if closed && lp.len() >= 3 {
        let rev: Vec<i32> = lp.iter().rev().copied().collect();
        let add = AddFace {
            verts: rev.iter().map(|h| m.half_edge_next_v(*h)).collect(),
            mat: Some(m.face_mat_index(m.half_edge_face(open[0]))),
            from: Some(m.half_edge_face(open[0])),
            corners: Some(rev.iter().map(|h| Some(CornerSource::One(m.half_edge_next(*h)))).collect()),
        };
        return Ok(m.replace_faces(&[], &[add], true)?.faces[0]);
    }
    if open.len() == 2
        && m.half_edge_next_v(open[0]) != m.half_edge_vertex(open[1])
        && m.half_edge_next_v(open[1]) != m.half_edge_vertex(open[0])
    {
        let (h1, h2) = (open[0], open[1]);
        let add = AddFace {
            verts: vec![m.half_edge_next_v(h1), m.half_edge_vertex(h1), m.half_edge_next_v(h2), m.half_edge_vertex(h2)],
            mat: Some(m.face_mat_index(m.half_edge_face(h1))),
            from: Some(m.half_edge_face(h1)),
            corners: Some(vec![
                Some(CornerSource::One(m.half_edge_next(h1))),
                Some(CornerSource::One(h1)),
                Some(CornerSource::One(m.half_edge_next(h2))),
                Some(CornerSource::One(h2)),
            ]),
        };
        return Ok(m.replace_faces(&[], &[add], true)?.faces[0]);
    }
    Err("need_border")
}

/// `flipFaces(m, faces)`: reverse the winding of those faces (keeping their corners' values).
pub fn flip_faces(m: &mut Mesh, faces: &[i32]) -> Result<Vec<i32>, &'static str> {
    let r = live_faces(m, faces);
    let mut adds: Vec<AddFace> = Vec::new();
    for &f in &r {
        let cs: Vec<i32> = m.face_corners(f).into_iter().rev().collect();
        adds.push(AddFace {
            verts: cs.iter().map(|h| m.half_edge_vertex(*h)).collect(),
            mat: Some(m.face_mat_index(f)),
            from: Some(f),
            corners: Some(cs.iter().map(|h| Some(CornerSource::One(*h))).collect()),
        });
    }
    Ok(m.replace_faces(&r, &adds, true)?.faces)
}

/// `slideRails(m, verts)`: each vertex's two rail neighbours (a, b) (b = -1 when both are the same).
pub fn slide_rails(m: &Mesh, verts: &[i32]) -> HashMap<i32, (i32, i32)> {
    let set: HashSet<i32> = verts.iter().copied().collect();
    let mut out: HashMap<i32, (i32, i32)> = HashMap::new();
    let mut open_in: HashMap<i32, Vec<i32>> = HashMap::new();
    let mut ref_dir: Option<[f64; 3]> = None;
    for &v in &set {
        let mut others: Vec<i32> = m.outgoing_ro(v).into_iter().map(|h| m.half_edge_next_v(h)).filter(|w| !set.contains(w)).collect();
        if open_in.is_empty() {
            for h in 0..m.nh as i32 {
                if !m.he_dead(h) && m.half_edge_twin(h) < 0 {
                    open_in.entry(m.half_edge_next_v(h)).or_default().push(m.half_edge_vertex(h));
                }
            }
        }
        if let Some(list) = open_in.get(&v) {
            for &w in list {
                if !set.contains(&w) && !others.contains(&w) {
                    others.push(w);
                }
            }
        }
        if others.is_empty() {
            continue;
        }
        let pv = p3(m, v);
        let mut dirs: Vec<(i32, [f64; 3])> = others
            .iter()
            .map(|&w| {
                let d = sub(p3(m, w), pv);
                let l = len(d);
                let d = if l > 0.0 { [d[0] / l, d[1] / l, d[2] / l] } else { [0.0; 3] };
                (w, d)
            })
            .collect();
        if ref_dir.is_none() {
            ref_dir = Some(dirs[0].1);
        }
        let rf = ref_dir.unwrap_or([0.0; 3]);
        dirs.sort_by(|x, y| {
            let dx = y.1[0] * rf[0] + y.1[1] * rf[1] + y.1[2] * rf[2];
            let dy = x.1[0] * rf[0] + x.1[1] * rf[1] + x.1[2] * rf[2];
            dx.partial_cmp(&dy).unwrap_or(core::cmp::Ordering::Equal)
        });
        let a = dirs[0].0;
        let b = if dirs[dirs.len() - 1].0 == dirs[0].0 { -1 } else { dirs[dirs.len() - 1].0 };
        out.insert(v, (a, b));
    }
    out
}

/// `applySlide(m, rails, t, base)`: put the slid vertices at t (−1…1) along their rails.
pub fn apply_slide(m: &mut Mesh, rails: &HashMap<i32, (i32, i32)>, t: f64, base: Option<&[f64]>) {
    for (&v, &(a, b)) in rails {
        let p = match base {
            Some(b) => [b[v as usize * 3], b[v as usize * 3 + 1], b[v as usize * 3 + 2]],
            None => p3(m, v),
        };
        let w = if t >= 0.0 { a } else { b };
        if w < 0 {
            continue;
        }
        let q = add(p, mul(sub(p3(m, w), p), t.abs()));
        m.set_pos(v, q[0], q[1], q[2]);
    }
}

/// `shrinkFatten(m, verts, d)`: every vertex along its normal by d.
pub fn shrink_fatten(m: &mut Mesh, verts: &[i32], d: f64) {
    let n = vertex_normals(m, None);
    for &v in verts {
        let p = p3(m, v);
        m.set_pos(v, p[0] + n[v as usize * 3] * d, p[1] + n[v as usize * 3 + 1] * d, p[2] + n[v as usize * 3 + 2] * d);
    }
}

/// `setCrease(m, edges, value)`: the 'crease' edge layer, 0..1.
pub fn set_crease(m: &mut Mesh, edges: &[i32], value: f64) -> usize {
    let v = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
    if !m.has_attr("crease") {
        if v == 0.0 {
            return 0;
        }
        let _ = m.add_attr("crease", Domain::Edge, 1, crate::mesh_ws::AttrType::F32, 0.0);
    }
    for &h in edges {
        let _ = m.set_attr("crease", h, &[v]);
    }
    edges.len()
}

/// `creaseOfEdges(m, edges)`: the shared crease, or None when they differ (or there are none).
pub fn crease_of_edges(m: &Mesh, edges: &[i32]) -> Option<f64> {
    let a = m.attr_array("crease");
    let mut v: Option<f64> = None;
    for &h in edges {
        let x = a.and_then(|d| d.get(h as usize).copied()).unwrap_or(0.0);
        match v {
            None => v = Some(x),
            Some(pv) => {
                if (x - pv).abs() > 1e-6 {
                    return None;
                }
            }
        }
    }
    v
}

/// `falloffWeights(m, sel, radius, {mode, connected})`: proportional-edit weights per vertex slot (1 selected, 0 outside).
pub fn falloff_weights(m: &Mesh, sel: &[i32], radius: f64, mode: &str, connected: bool) -> Vec<f64> {
    let nv = m.nv;
    let mut w = vec![0.0_f64; nv];
    let mut d = vec![f64::INFINITY; nv];
    let f = |t: f64| -> f64 {
        let x = 1.0 - t;
        match mode {
            "sphere" => (1.0 - t * t).max(0.0).sqrt(),
            "root" => x.sqrt(),
            "linear" => x,
            "sharp" => x * x,
            "constant" => 1.0,
            _ => x * x * (3.0 - 2.0 * x),
        }
    };
    let mut seen: HashSet<i32> = HashSet::new();
    let s: Vec<i32> = sel.iter().copied().filter(|v| *v >= 0 && (*v as usize) < nv && seen.insert(*v)).collect();
    for &v in &s {
        d[v as usize] = 0.0;
        w[v as usize] = 1.0;
    }
    if !(radius > 0.0) {
        return w;
    }
    if connected {
        let mut heap: Vec<(f64, i32)> = s.iter().map(|&v| (0.0, v)).collect();
        while !heap.is_empty() {
            let mut bi = 0usize;
            for i in 1..heap.len() {
                if heap[i].0 < heap[bi].0 {
                    bi = i;
                }
            }
            let (dd, v) = heap.remove(bi);
            if dd > d[v as usize] || dd > radius {
                continue;
            }
            for h in m.outgoing_ro(v) {
                let wv = m.half_edge_next_v(h);
                let nd = dd + len(sub(p3(m, wv), p3(m, v)));
                if nd < d[wv as usize] && nd <= radius {
                    d[wv as usize] = nd;
                    heap.push((nd, wv));
                }
            }
        }
    } else if radius > 0.0 {
        let cell = radius;
        let mut grid: HashMap<(i64, i64, i64), Vec<i32>> = HashMap::new();
        for &v in &s {
            let p = p3(m, v);
            let c = ((p[0] / cell).floor() as i64, (p[1] / cell).floor() as i64, (p[2] / cell).floor() as i64);
            grid.entry(c).or_default().push(v);
        }
        for v in 0..nv {
            if m.vert_dead(v as i32) || d[v] == 0.0 {
                continue;
            }
            let p = p3(m, v as i32);
            let c = ((p[0] / cell).floor() as i64, (p[1] / cell).floor() as i64, (p[2] / cell).floor() as i64);
            for dx in -1..=1i64 {
                for dy in -1..=1i64 {
                    for dz in -1..=1i64 {
                        if let Some(list) = grid.get(&(c.0 + dx, c.1 + dy, c.2 + dz)) {
                            for &sv in list {
                                let dd = len(sub(p3(m, sv), p));
                                if dd < d[v] {
                                    d[v] = dd;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    for v in 0..nv {
        if d[v] > 0.0 && d[v] <= radius {
            w[v] = f(d[v] / radius);
        }
    }
    w
}

// ---- bevel ----
#[derive(Clone)]
struct Slide {
    sum: f64,
    n: i32,
    h: i32,
    v: i32,
    vert: i32,
}
fn want_slide(slide: &mut HashMap<(i32, i32), Slide>, v: i32, edge: i32, h: i32, d: Option<f64>) {
    let s = slide.entry((v, edge)).or_insert(Slide { sum: 0.0, n: 0, h, v, vert: -1 });
    if let Some(dd) = d {
        s.sum += dd;
        s.n += 1;
    }
}
fn profile_pts(m: &mut Mesh, p0: P3, p1: P3, pc: P3, from: i32, segs: usize, profile: f64) -> Vec<i32> {
    let mut out = Vec::new();
    let mid = lerp(p0, p1, 0.5);
    let q = add(mid, mul(sub(pc, mid), 2.0 * profile));
    for k in 1..segs {
        let t = k as f64 / segs as f64;
        let a = (1.0 - t) * (1.0 - t);
        let b = 2.0 * t * (1.0 - t);
        let c = t * t;
        let p = add(add(mul(p0, a), mul(q, b)), mul(p1, c));
        out.push(new_vert(m, p, from));
    }
    out
}

pub struct BevelOut {
    pub faces: Vec<i32>,
    pub verts: Vec<i32>,
}

/// `bevel(m, {edges, verts, width, segments, profile})`: bevel the edges (and interior vertices); returns the faces
/// made and the new vertices.
pub fn bevel(m: &mut Mesh, edges: &[i32], verts: &[i32], width: f64, segments: usize, profile: f64) -> Result<BevelOut, &'static str> {
    let mut b_vec: Vec<i32> = Vec::new();
    let mut b_set: HashSet<i32> = HashSet::new();
    for &h in edges {
        if !m.he_dead(h) && m.half_edge_twin(h) >= 0 {
            let e = m.edge_of(h);
            if b_set.insert(e) {
                b_vec.push(e);
            }
        }
    }
    let is_b = |m: &Mesh, h: i32| b_set.contains(&m.edge_of(h));
    let mut v_order: Vec<i32> = Vec::new();
    let mut v_set: HashSet<i32> = HashSet::new();
    for &h in &b_vec {
        for v in [m.half_edge_vertex(h), m.half_edge_next_v(h)] {
            if v_set.insert(v) {
                v_order.push(v);
            }
        }
    }
    for &v in verts {
        let ring = m.outgoing_ro(v);
        let boundary = !ring.is_empty() && m.half_edge_twin(ring[ring.len() - 1]) < 0;
        if !m.vert_dead(v) && m.vertex_half_edge(v) >= 0 && !boundary && v_set.insert(v) {
            v_order.push(v);
        }
    }
    if v_set.is_empty() {
        return Err("need_edges");
    }
    let segs = if b_set.is_empty() { 1 } else { segments.clamp(1, 64) };
    let dir_of = |m: &Mesh, v: i32, w: i32| -> P3 {
        let d = sub(p3(m, w), p3(m, v));
        norm(d)
    };
    let elen = |m: &Mesh, h: i32| -> f64 { len(sub(p3(m, m.half_edge_next_v(h)), p3(m, m.half_edge_vertex(h)))) };
    let mut slide: HashMap<(i32, i32), Slide> = HashMap::new();
    let mut corners: Vec<(i32, Vec<i32>)> = Vec::new();
    for &v in &v_order {
        let cs = m.outgoing(v);
        corners.push((v, cs));
    }
    for (v, cs) in &corners {
        for &c in cs {
            let hin = m.half_edge_prev(c);
            let ein = is_b(m, hin);
            let eout = is_b(m, c);
            let u_out = dir_of(m, *v, m.half_edge_next_v(c));
            let u_in = dir_of(m, *v, m.half_edge_vertex(hin));
            let sn = len(cross(u_in, u_out));
            if ein && !eout {
                let d = if sn > 1e-6 { width / sn } else { width };
                want_slide(&mut slide, *v, m.edge_of(c), c, Some(d));
            } else if eout && !ein {
                let d = if sn > 1e-6 { width / sn } else { width };
                want_slide(&mut slide, *v, m.edge_of(hin), hin, Some(d));
            } else if !ein && !eout {
                want_slide(&mut slide, *v, m.edge_of(hin), hin, None);
                want_slide(&mut slide, *v, m.edge_of(c), c, None);
            }
        }
    }
    let keys: Vec<(i32, i32)> = slide.keys().copied().collect();
    for k in keys {
        let s = slide.get(&k).cloned().unwrap_or(Slide { sum: 0.0, n: 0, h: -1, v: -1, vert: -1 });
        let v = s.v;
        let h = s.h;
        let far = if m.half_edge_vertex(h) == v { m.half_edge_next_v(h) } else { m.half_edge_vertex(h) };
        let mut d = if s.n > 0 { s.sum / s.n as f64 } else { width };
        let l = elen(m, h);
        let cap = (if v_set.contains(&far) { 0.45 } else { 0.9 }) * l;
        if d > cap {
            d = cap;
        }
        let p = add(p3(m, v), mul(dir_of(m, v, far), d));
        let vert = new_vert(m, p, v);
        if let Some(q) = slide.get_mut(&k) {
            q.vert = vert;
        }
    }
    let s_at = |slide: &HashMap<(i32, i32), Slide>, m: &Mesh, v: i32, h: i32| -> i32 {
        slide.get(&(v, m.edge_of(h))).map(|s| s.vert).unwrap_or(-1)
    };
    let mut meets: HashMap<i32, i32> = HashMap::new();
    for (v, cs) in &corners {
        for &c in cs {
            let hin = m.half_edge_prev(c);
            if !(is_b(m, hin) && is_b(m, c)) {
                continue;
            }
            let u_out = dir_of(m, *v, m.half_edge_next_v(c));
            let u_in = dir_of(m, *v, m.half_edge_vertex(hin));
            let sn = len(cross(u_in, u_out));
            let mut k = if sn > 1e-6 { width / sn } else { width };
            let lu = len(add(u_in, u_out)) / 2.0;
            let cap = 0.45 * elen(m, c).min(elen(m, hin)) / (if lu == 0.0 { 1.0 } else { lu });
            if k > cap * 2.0 {
                k = cap * 2.0;
            }
            let p = add(p3(m, *v), mul(add(u_in, u_out), k));
            let id = new_vert(m, p, *v);
            meets.insert(c, id);
        }
    }
    let mut rep: HashMap<i32, Vec<i32>> = HashMap::new();
    for (v, cs) in &corners {
        for &c in cs {
            let hin = m.half_edge_prev(c);
            let ein = is_b(m, hin);
            let eout = is_b(m, c);
            let r = if ein && eout {
                vec![meets.get(&c).copied().unwrap_or(-1)]
            } else if ein {
                vec![s_at(&slide, m, *v, c)]
            } else if eout {
                vec![s_at(&slide, m, *v, hin)]
            } else {
                vec![s_at(&slide, m, *v, hin), s_at(&slide, m, *v, c)]
            };
            rep.insert(c, r);
        }
    }
    let mut faces: Vec<i32> = Vec::new();
    let mut fseen: HashSet<i32> = HashSet::new();
    for (_, cs) in &corners {
        for &c in cs {
            let f = m.half_edge_face(c);
            if fseen.insert(f) {
                faces.push(f);
            }
        }
    }
    let mut adds: Vec<AddFace> = Vec::new();
    for &f in &faces {
        let mut vs: Vec<i32> = Vec::new();
        let mut cc: Vec<i32> = Vec::new();
        for c in m.face_corners(f) {
            if let Some(repc) = rep.get(&c) {
                for &x in repc {
                    vs.push(x);
                    cc.push(c);
                }
            } else {
                vs.push(m.half_edge_vertex(c));
                cc.push(c);
            }
        }
        let uniq: HashSet<i32> = vs.iter().copied().collect();
        if vs.len() >= 3 && uniq.len() == vs.len() {
            adds.push(AddFace {
                verts: vs,
                mat: Some(m.face_mat_index(f)),
                from: Some(f),
                corners: Some(cc.into_iter().map(|c| Some(CornerSource::One(c))).collect()),
            });
        }
    }
    let mut prof: HashMap<i32, Vec<i32>> = HashMap::new();
    let mut made: Vec<i32> = Vec::new();
    for &h in &b_vec {
        let t = m.half_edge_twin(h);
        let a = m.half_edge_vertex(h);
        let b = m.half_edge_next_v(h);
        let ca1 = h;
        let ca2 = m.half_edge_next(t);
        let cb1 = m.half_edge_next(h);
        let cb2 = t;
        let a0 = rep.get(&ca1).and_then(|r| r.last()).copied().unwrap_or(-1);
        let av_s = rep.get(&ca2).and_then(|r| r.first()).copied().unwrap_or(-1);
        let b0 = rep.get(&cb1).and_then(|r| r.first()).copied().unwrap_or(-1);
        let bs = rep.get(&cb2).and_then(|r| r.last()).copied().unwrap_or(-1);
        let amid = profile_pts(m, p3(m, a0), p3(m, av_s), p3(m, a), a, segs, profile);
        let bmid = profile_pts(m, p3(m, b0), p3(m, bs), p3(m, b), b, segs, profile);
        prof.insert(ca1, amid.clone());
        let mut bm_rev = bmid.clone();
        bm_rev.reverse();
        prof.insert(cb2, bm_rev);
        let mut av = vec![a0];
        av.extend_from_slice(&amid);
        av.push(av_s);
        let mut bv = vec![b0];
        bv.extend_from_slice(&bmid);
        bv.push(bs);
        for k in 0..segs {
            let q = [bv[k], av[k], av[k + 1], bv[k + 1]];
            let uniq: HashSet<i32> = q.iter().copied().collect();
            if uniq.len() == 4 {
                adds.push(AddFace {
                    verts: q.to_vec(),
                    mat: Some(m.face_mat_index(m.half_edge_face(h))),
                    from: Some(m.half_edge_face(h)),
                    corners: Some(vec![
                        Some(CornerSource::One(cb1)),
                        Some(CornerSource::One(ca1)),
                        Some(CornerSource::One(ca2)),
                        Some(CornerSource::One(cb2)),
                    ]),
                });
            }
        }
        made.extend(amid);
        made.extend(bmid);
    }
    for (v, cs) in &corners {
        let mut ring: Vec<i32> = Vec::new();
        for &c in cs {
            if let Some(r) = rep.get(&c) {
                ring.extend(r);
            }
            if is_b(m, c) {
                if let Some(p) = prof.get(&c) {
                    ring.extend(p);
                }
            }
        }
        let mut out: Vec<i32> = Vec::new();
        for i in 0..ring.len() {
            let prev = ring[(i + ring.len() - 1) % ring.len()];
            if ring[i] != prev {
                out.push(ring[i]);
            }
        }
        let uniq: HashSet<i32> = out.iter().copied().collect();
        if out.len() >= 3 && uniq.len() == out.len() {
            let c0 = cs[0];
            let mut verts = out.clone();
            verts.reverse();
            adds.push(AddFace {
                verts,
                mat: Some(m.face_mat_index(m.half_edge_face(c0))),
                from: Some(m.half_edge_face(c0)),
                corners: Some(out.iter().map(|_| Some(CornerSource::One(c0))).collect()),
            });
        }
        let _ = v;
    }
    let r = m.replace_faces(&faces, &adds, false)?;
    for s in slide.values() {
        if s.vert >= 0 {
            made.push(s.vert);
        }
    }
    made.extend(meets.values());
    Ok(BevelOut { faces: r.faces, verts: made })
}

// ---- extrude and inset ----
fn same_face(m: &Mesh, f: i32, map: &HashMap<i32, i32>) -> AddFace {
    let cs = m.face_corners(f);
    AddFace {
        verts: cs.iter().map(|h| map.get(&m.half_edge_vertex(*h)).copied().unwrap_or(m.half_edge_vertex(*h))).collect(),
        mat: Some(m.face_mat_index(f)),
        from: Some(f),
        corners: Some(cs.iter().map(|h| Some(CornerSource::One(*h))).collect()),
    }
}

pub struct ExtrudeOut {
    pub verts: Vec<i32>,
    pub faces: Vec<i32>,
    pub sides: Vec<i32>,
    pub normal: P3,
}

/// `extrudeRegion(m, faces)`: double the region's vertices, move the faces onto the copies, band the border.
pub fn extrude_region(m: &mut Mesh, faces: &[i32]) -> Result<ExtrudeOut, &'static str> {
    let r = live_faces(m, faces);
    let in_r: HashSet<i32> = r.iter().copied().collect();
    if r.is_empty() {
        return Ok(ExtrudeOut { verts: Vec::new(), faces: Vec::new(), sides: Vec::new(), normal: [0.0, 0.0, 1.0] });
    }
    let mut map: HashMap<i32, i32> = HashMap::new();
    let mut n = [0.0; 3];
    for &f in &r {
        let t = m.face_normal_raw(f);
        n = add(n, t);
        for h in m.face_corners(f) {
            let v = m.half_edge_vertex(h);
            if !map.contains_key(&v) {
                let w = new_vert(m, p3(m, v), v);
                map.insert(v, w);
            }
        }
    }
    let mut adds: Vec<AddFace> = r.iter().map(|&f| same_face(m, f, &map)).collect();
    for &f in &r {
        for h in m.face_corners(f) {
            let tw = m.half_edge_twin(h);
            if tw >= 0 && in_r.contains(&m.half_edge_face(tw)) {
                continue;
            }
            let a = m.half_edge_vertex(h);
            let b = m.half_edge_next_v(h);
            let nx = m.half_edge_next(h);
            adds.push(AddFace {
                verts: vec![a, b, map.get(&b).copied().unwrap_or(-1), map.get(&a).copied().unwrap_or(-1)],
                mat: Some(m.face_mat_index(f)),
                from: Some(f),
                corners: Some(vec![h, nx, nx, h].into_iter().map(|c| Some(CornerSource::One(c))).collect()),
            });
        }
    }
    let res = m.replace_faces(&r, &adds, true)?;
    let faces = res.faces.iter().copied().take(r.len()).collect();
    let sides = res.faces.iter().copied().skip(r.len()).collect();
    Ok(ExtrudeOut { verts: map.values().copied().collect(), faces, sides, normal: norm(n) })
}

pub struct ExtrudeIndOut {
    pub verts: Vec<i32>,
    pub faces: Vec<i32>,
    pub dirs: HashMap<i32, P3>,
}
/// `extrudeIndividual(m, faces)`: each face on its own (its own copies and sides).
pub fn extrude_individual(m: &mut Mesh, faces: &[i32]) -> Result<ExtrudeIndOut, &'static str> {
    let r = live_faces(m, faces);
    let mut adds: Vec<AddFace> = Vec::new();
    let mut dirs: HashMap<i32, P3> = HashMap::new();
    let mut made: Vec<i32> = Vec::new();
    for &f in &r {
        let nrm = m.face_normal(f);
        let mut map: HashMap<i32, i32> = HashMap::new();
        for h in m.face_corners(f) {
            let v = m.half_edge_vertex(h);
            let w = new_vert(m, p3(m, v), v);
            map.insert(v, w);
            dirs.insert(w, nrm);
            made.push(w);
        }
        adds.push(same_face(m, f, &map));
        for h in m.face_corners(f) {
            let a = m.half_edge_vertex(h);
            let b = m.half_edge_next_v(h);
            let nx = m.half_edge_next(h);
            adds.push(AddFace {
                verts: vec![a, b, map.get(&b).copied().unwrap_or(-1), map.get(&a).copied().unwrap_or(-1)],
                mat: Some(m.face_mat_index(f)),
                from: Some(f),
                corners: Some(vec![h, nx, nx, h].into_iter().map(|c| Some(CornerSource::One(c))).collect()),
            });
        }
    }
    let res = m.replace_faces(&r, &adds, true)?;
    Ok(ExtrudeIndOut { verts: made, faces: res.faces, dirs })
}

pub struct ExtrudeEdgesOut {
    pub verts: Vec<i32>,
}
/// `extrudeEdges(m, edges)`: extrude open border edges into new faces (need_border when none).
pub fn extrude_edges(m: &mut Mesh, edges: &[i32]) -> Result<ExtrudeEdgesOut, &'static str> {
    let mut seen: HashSet<i32> = HashSet::new();
    let list: Vec<i32> = edges.iter().copied().filter(|h| seen.insert(*h) && !m.he_dead(*h) && m.half_edge_twin(*h) < 0).collect();
    if list.is_empty() {
        return Err("need_border");
    }
    let mut map: HashMap<i32, i32> = HashMap::new();
    let mut adds: Vec<AddFace> = Vec::new();
    for &h in &list {
        let a = m.half_edge_vertex(h);
        let b = m.half_edge_next_v(h);
        let dup = |m: &mut Mesh, map: &mut HashMap<i32, i32>, v: i32| -> i32 {
            if let Some(&w) = map.get(&v) {
                return w;
            }
            let w = new_vert(m, p3(m, v), v);
            map.insert(v, w);
            w
        };
        let da = dup(m, &mut map, a);
        let db = dup(m, &mut map, b);
        let nx = m.half_edge_next(h);
        adds.push(AddFace {
            verts: vec![b, a, da, db],
            mat: Some(m.face_mat_index(m.half_edge_face(h))),
            from: Some(m.half_edge_face(h)),
            corners: Some(vec![nx, h, h, nx].into_iter().map(|c| Some(CornerSource::One(c))).collect()),
        });
    }
    m.replace_faces(&[], &adds, true)?;
    Ok(ExtrudeEdgesOut { verts: map.values().copied().collect() })
}

/// Where corner p (between a before it and b after it, counter-clockwise about n) moves when its edges move in by d.
fn inset_corner(p: P3, a: P3, b: P3, n: P3, d: f64) -> P3 {
    let u1 = norm(sub(p, a));
    let u2 = norm(sub(b, p));
    let in1 = norm(cross(n, u1));
    let in2 = norm(cross(n, u2));
    let bis = norm(add(in1, in2));
    let c = dot(bis, in1);
    let mut k = if c > 1e-6 { d / c } else { d };
    let lp = len(sub(p, a));
    let lb = len(sub(b, p));
    let ln = len(bis);
    let _ = ln;
    let lim = 0.5 * lp.min(lb) / (if (1.0 - c * c).max(0.0).sqrt() == 0.0 { 1.0 } else { (1.0 - c * c).max(0.0).sqrt() });
    if k > lim * 4.0 {
        k = lim * 4.0;
    }
    add(p, mul(bis, k))
}

pub struct InsetOut {
    pub faces: Vec<i32>,
    pub band: Vec<i32>,
}
/// `insetFaces(m, faces, {thickness, depth, individual})`: inset as one region (a band round the border) or each face
/// on its own; inner faces rise by depth along their normals.
pub fn inset_faces(m: &mut Mesh, faces: &[i32], thickness: f64, depth: f64, individual: bool) -> Result<InsetOut, &'static str> {
    let r = live_faces(m, faces);
    if r.is_empty() {
        return Ok(InsetOut { faces: Vec::new(), band: Vec::new() });
    }
    if individual {
        let mut adds: Vec<AddFace> = Vec::new();
        let mut inner: Vec<usize> = Vec::new();
        for &f in &r {
            let vs = m.face_verts(f);
            let corners = m.face_corners(f);
            let nrm = m.face_normal(f);
            let n = vs.len();
            let p: Vec<P3> = vs.iter().map(|v| p3(m, *v)).collect();
            let mut map: HashMap<i32, i32> = HashMap::new();
            for i in 0..n {
                let pp = p[i];
                let a = p[(i + n - 1) % n];
                let b = p[(i + 1) % n];
                let q = inset_corner(pp, a, b, nrm, thickness);
                let w = new_vert(m, add(q, mul(nrm, depth)), vs[i]);
                map.insert(vs[i], w);
            }
            inner.push(adds.len());
            adds.push(AddFace {
                verts: vs.iter().map(|v| map.get(v).copied().unwrap_or(-1)).collect(),
                mat: Some(m.face_mat_index(f)),
                from: Some(f),
                corners: Some(corners.iter().map(|c| Some(CornerSource::One(*c))).collect()),
            });
            for i in 0..n {
                let v = vs[i];
                let wv = vs[(i + 1) % n];
                adds.push(AddFace {
                    verts: vec![v, wv, map.get(&wv).copied().unwrap_or(-1), map.get(&v).copied().unwrap_or(-1)],
                    mat: Some(m.face_mat_index(f)),
                    from: Some(f),
                    corners: Some(
                        vec![corners[i], corners[(i + 1) % n], corners[(i + 1) % n], corners[i]]
                            .into_iter()
                            .map(|c| Some(CornerSource::One(c)))
                            .collect(),
                    ),
                });
            }
        }
        let res = m.replace_faces(&r, &adds, true)?;
        let inner_set: HashSet<usize> = inner.iter().copied().collect();
        return Ok(InsetOut {
            faces: inner.iter().map(|&i| res.faces[i]).collect(),
            band: res.faces.iter().enumerate().filter(|(i, _)| !inner_set.contains(i)).map(|(_, f)| *f).collect(),
        });
    }
    let in_r: HashSet<i32> = r.iter().copied().collect();
    let mut border: Vec<i32> = Vec::new();
    for &f in &r {
        for h in m.face_corners(f) {
            let t = m.half_edge_twin(h);
            if t < 0 || !in_r.contains(&m.half_edge_face(t)) {
                border.push(h);
            }
        }
    }
    let mut out_edge: HashMap<i32, i32> = HashMap::new();
    let mut in_edge: HashMap<i32, i32> = HashMap::new();
    for &h in &border {
        out_edge.insert(m.half_edge_vertex(h), h);
        in_edge.insert(m.half_edge_next_v(h), h);
    }
    let mut map: HashMap<i32, i32> = HashMap::new();
    let keys: Vec<(i32, i32)> = out_edge.iter().map(|(&v, &h)| (v, h)).collect();
    for (v, h_out) in keys {
        let Some(&h_in) = in_edge.get(&v) else { continue };
        let pp = p3(m, v);
        let a = p3(m, m.half_edge_vertex(h_in));
        let b = p3(m, m.half_edge_next_v(h_out));
        let nrm = norm(add(m.face_normal(m.half_edge_face(h_in)), m.face_normal(m.half_edge_face(h_out))));
        let w = new_vert(m, add(inset_corner(pp, a, b, nrm, thickness), mul(nrm, depth)), v);
        map.insert(v, w);
    }
    let nrm_all = vertex_normals(m, Some(&r));
    let news: HashSet<i32> = map.values().copied().collect();
    let adds: Vec<AddFace> = r.iter().map(|&f| same_face(m, f, &map)).collect();
    let mut band: Vec<AddFace> = Vec::new();
    for &h in &border {
        let a = m.half_edge_vertex(h);
        let b = m.half_edge_next_v(h);
        if !map.contains_key(&a) || !map.contains_key(&b) {
            continue;
        }
        band.push(AddFace {
            verts: vec![a, b, map.get(&b).copied().unwrap_or(-1), map.get(&a).copied().unwrap_or(-1)],
            mat: Some(m.face_mat_index(m.half_edge_face(h))),
            from: Some(m.half_edge_face(h)),
            corners: Some(vec![h, m.half_edge_next(h), m.half_edge_next(h), h].into_iter().map(|c| Some(CornerSource::One(c))).collect()),
        });
    }
    let mut all = adds;
    all.extend(band);
    let res = m.replace_faces(&r, &all, true)?;
    let faces: Vec<i32> = res.faces.iter().copied().take(r.len()).collect();
    let band_faces: Vec<i32> = res.faces.iter().copied().skip(r.len()).collect();
    if depth != 0.0 {
        let mut lifted: HashSet<i32> = HashSet::new();
        for &f in &faces {
            for h in m.face_corners(f) {
                let v = m.half_edge_vertex(h);
                if news.contains(&v) || lifted.contains(&v) {
                    continue;
                }
                lifted.insert(v);
                let p = p3(m, v);
                m.set_pos(
                    v,
                    p[0] + nrm_all[v as usize * 3] * depth,
                    p[1] + nrm_all[v as usize * 3 + 1] * depth,
                    p[2] + nrm_all[v as usize * 3 + 2] * depth,
                );
            }
        }
    }
    Ok(InsetOut { faces, band: band_faces })
}
