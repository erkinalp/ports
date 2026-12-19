//! `mesh/subdiv.js` (0.7 MD.4) — Catmull-Clark subdivision surfaces for ModelCraft meshes: subdivide (levels, flat),
//! limitPositions and creaseOf (Sharpness from the `crease` layer, open edges infinite). Boundary/crease rules after
//! DeRose, Kass and Truong; limit positions after Stam's limit mask.

use crate::mesh_ws::{AttrType, Domain, FL_HIDE, FL_SHARP, Mesh};

pub const SHARP_SCALE: f64 = 4.0;

/// `creaseOf(m, h, crease)`: 1 on an open edge (Infinity here), else the `crease` layer times SHARP_SCALE (0 with none).
pub fn crease_of(m: &Mesh, h: i32) -> f64 {
    if m.half_edge_twin(h) < 0 {
        return f64::INFINITY;
    }
    match m.attr_array("crease") {
        Some(c) => c.get(h as usize).copied().unwrap_or(0.0) * SHARP_SCALE,
        None => 0.0,
    }
}

pub struct StepOut {
    pub mesh: Mesh,
    pub sharp: Vec<f32>,
}

/// One Catmull-Clark level. `sharp_in` is the incoming half-edge sharpness (or from the `crease` layer).
fn step(m: &Mesh, sharp_in: Option<&[f32]>, flat: bool) -> Result<StepOut, &'static str> {
    let (nv, nf, nh) = (m.nv, m.nf, m.nh);
    let s: Vec<f32> = match sharp_in {
        Some(list) => list.to_vec(),
        None => {
            let mut a = vec![0.0_f32; nh];
            for (h, x) in a.iter_mut().enumerate() {
                *x = crease_of(m, h as i32) as f32;
            }
            a
        }
    };
    // numbering: old vertices keep 0..nv-1, then one point per edge (canonical half-edge), then one per face
    let mut e_idx = vec![-1i32; nh];
    let mut ne = 0usize;
    for h in 0..nh {
        if m.he_dead(h as i32) {
            continue;
        }
        let k = m.edge_of(h as i32);
        if e_idx[k as usize] < 0 {
            e_idx[k as usize] = ne as i32;
            ne += 1;
        }
        e_idx[h] = e_idx[k as usize];
    }
    let mut f_idx = vec![-1i32; nf];
    let mut nfl = 0usize;
    for (f, slot) in f_idx.iter_mut().enumerate() {
        if !m.face_dead(f as i32) {
            *slot = nfl as i32;
            nfl += 1;
        }
    }
    let total = nv + ne + nfl;
    let mut out = vec![0.0_f64; total * 3];
    // face points
    let mut fp = vec![0.0_f64; nf * 3];
    for f in 0..nf {
        if f_idx[f] < 0 {
            continue;
        }
        let mut x = [0.0_f64; 3];
        let n = m.face_corners(f as i32).len();
        for h in m.face_corners(f as i32) {
            let p = m.pos(m.half_edge_vertex(h));
            x[0] += p[0];
            x[1] += p[1];
            x[2] += p[2];
        }
        let n = n.max(1) as f64;
        for k in 0..3 {
            fp[f * 3 + k] = x[k] / n;
        }
        let o = (nv + ne + f_idx[f] as usize) * 3;
        out[o..o + 3].copy_from_slice(&fp[f * 3..f * 3 + 3]);
    }
    // edge points
    for h in 0..nh {
        if m.he_dead(h as i32) || m.edge_of(h as i32) as usize != h {
            continue;
        }
        let a = m.half_edge_vertex(h as i32);
        let b = m.head(h as i32);
        let t = m.half_edge_twin(h as i32);
        let o = (nv + e_idx[h] as usize) * 3;
        let (pa, pb) = (m.pos(a), m.pos(b));
        let mid = [(pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0, (pa[2] + pb[2]) / 2.0];
        let sh = s[h];
        if flat || t < 0 || sh >= 1.0 {
            out[o..o + 3].copy_from_slice(&mid);
            continue;
        }
        let f1 = m.half_edge_face(h as i32);
        let f2 = m.half_edge_face(t);
        let (f1, f2) = (f1 as usize * 3, f2 as usize * 3);
        for k in 0..3 {
            let smooth = (pa[k] + pb[k] + fp[f1 + k] + fp[f2 + k]) / 4.0;
            out[o + k] = smooth + (mid[k] - smooth) * sh as f64;
        }
    }
    // vertex points
    for v in 0..nv {
        let o = v * 3;
        if m.vert_dead(v as i32) {
            continue;
        }
        let pv = m.pos(v as i32);
        out[o..o + 3].copy_from_slice(&pv);
        if flat {
            continue;
        }
        let ring = m.outgoing_ro(v as i32);
        if ring.is_empty() {
            continue;
        }
        let border = m.half_edge_twin(ring[ring.len() - 1]) < 0;
        let mut edges: Vec<(i32, i32, f32)> = ring.iter().map(|&h| (h, m.head(h), s[h as usize])).collect();
        if border {
            let p = m.half_edge_prev(ring[0]);
            edges.push((p, m.half_edge_vertex(p), s[p as usize]));
        }
        let sharp_e: Vec<(i32, i32, f32)> = edges.iter().copied().filter(|e| e.2 > 0.0).collect();
        let n = edges.len();
        let mut f = [0.0_f64; 3];
        for &h in &ring {
            let fi = m.half_edge_face(h) as usize * 3;
            for k in 0..3 {
                f[k] += fp[fi + k];
            }
        }
        for k in 0..3 {
            f[k] /= ring.len() as f64;
        }
        let mut r = [0.0_f64; 3];
        for &(_, w, _) in &edges {
            let pw = m.pos(w);
            for k in 0..3 {
                r[k] += (pv[k] + pw[k]) / 2.0;
            }
        }
        for k in 0..3 {
            r[k] /= n as f64;
        }
        let mut smooth = [0.0_f64; 3];
        for k in 0..3 {
            smooth[k] = (f[k] + 2.0 * r[k] + (n as f64 - 3.0) * pv[k]) / n as f64;
        }
        let hard = sharp_e.iter().filter(|e| e.2 >= 1.0).count();
        let soft = sharp_e.len();
        let mut res = smooth;
        if soft >= 3 || (border && n == 2) {
            res = pv;
        } else if soft == 2 {
            let (a, b) = (sharp_e[0], sharp_e[1]);
            let (pa, pb) = (m.pos(a.1), m.pos(b.1));
            let mut crease = [0.0_f64; 3];
            for k in 0..3 {
                crease[k] = (6.0 * pv[k] + pa[k] + pb[k]) / 8.0;
            }
            let k = (a.2.min(1e9) as f64 + b.2.min(1e9) as f64) / 2.0;
            let k = k.min(1.0);
            if hard == 2 || k >= 1.0 {
                res = crease;
            } else {
                for j in 0..3 {
                    res[j] = smooth[j] + (crease[j] - smooth[j]) * k;
                }
            }
        }
        out[o..o + 3].copy_from_slice(&res);
    }
    // topology: each face corner i -> quad (v_i, e_i, f, e_{i-1})
    let mut fc: Vec<i32> = Vec::new();
    let mut face_src: Vec<i32> = Vec::new();
    let mut corner_src: Vec<i32> = Vec::new();
    let mut fi: Vec<i32> = Vec::new();
    for f in 0..nf {
        if f_idx[f] < 0 {
            continue;
        }
        let cs = m.face_corners(f as i32);
        for &h in &cs {
            let p = m.half_edge_prev(h);
            fi.push(m.half_edge_vertex(h));
            fi.push((nv + e_idx[h as usize] as usize) as i32);
            fi.push((nv + ne + f_idx[f] as usize) as i32);
            fi.push((nv + e_idx[p as usize] as usize) as i32);
            corner_src.extend_from_slice(&[h, h, h, h]);
            fc.push(4);
            face_src.push(f as i32);
        }
    }
    let q = fc.len();
    let mut r = Mesh::new();
    let keep = r.bulk(&out, total, &fc, &fi)?;
    r.paints = m.paints.clone();
    let corner_l: Vec<usize> = (0..m.layers.len()).filter(|&i| m.layers[i].domain == Domain::Corner).collect();
    let vert_l: Vec<usize> = (0..m.layers.len()).filter(|&i| m.layers[i].domain == Domain::Vertex).collect();
    let face_l: Vec<usize> = (0..m.layers.len()).filter(|&i| m.layers[i].domain == Domain::Face).collect();
    for &li in corner_l.iter().chain(vert_l.iter()).chain(face_l.iter()) {
        let l = &m.layers[li];
        r.add_attr(&l.name, l.domain, l.size, l.ty, 0.0)?;
    }
    let own_crease = m.attr_array("crease").is_some();
    if own_crease {
        r.add_attr("crease", Domain::Edge, 1, AttrType::F32, 0.0)?;
    }
    let mut sharp_out = vec![0.0_f32; r.nh];
    for k in 0..q {
        let nf2 = keep.face_of[k];
        if nf2 < 0 {
            continue;
        }
        let f = face_src[k];
        let h = corner_src[k * 4];
        let p = m.half_edge_prev(h);
        let nxh = m.half_edge_next(h);
        r.set_face_mat(nf2, m.face_mat_index(f));
        if m.face_flag(f, FL_HIDE) {
            r.set_face_flag(nf2, FL_HIDE, true);
        }
        for &li in &face_l {
            let l = &m.layers[li];
            let vals: Vec<f64> = (0..l.size).map(|j| l.data[f as usize * l.size + j]).collect();
            r.set_attr(&l.name, nf2, &vals)?;
        }
        let cs = m.face_corners(f);
        for &li in &corner_l {
            let l = &m.layers[li];
            let size = l.size;
            let src = &l.data;
            let mut corner_vals: [[f64; 16]; 4] = [[0.0; 16]; 4];
            let sz = size.min(16);
            for j in 0..sz {
                let mut fm = 0.0;
                for &c in &cs {
                    fm += src[c as usize * size + j];
                }
                fm /= cs.len() as f64;
                let vals = [
                    src[h as usize * size + j],
                    (src[h as usize * size + j] + src[nxh as usize * size + j]) / 2.0,
                    fm,
                    (src[p as usize * size + j] + src[h as usize * size + j]) / 2.0,
                ];
                for c in 0..4 {
                    corner_vals[c][j] = vals[c];
                }
            }
            for c in 0..4 {
                let cidx = keep.corner_of[k * 4 + c];
                if cidx >= 0 {
                    r.set_attr(&l.name, cidx, &corner_vals[c][..size])?;
                }
            }
        }
        // the edges along old edges: v_i -> e_i lies on edge h, e_{i-1} -> v_i on edge p
        let c0 = keep.corner_of[k * 4];
        let c3 = keep.corner_of[k * 4 + 3];
        let sh = (s[h as usize] - 1.0).max(0.0);
        let sp = (s[p as usize] - 1.0).max(0.0);
        if c0 >= 0 {
            sharp_out[c0 as usize] = if r.half_edge_twin(c0) < 0 { f32::INFINITY } else { sh };
            if m.half_edge_flag(h) & FL_SHARP != 0 {
                r.set_edge_flag(c0, FL_SHARP, true);
            }
        }
        if c3 >= 0 {
            sharp_out[c3 as usize] = if r.half_edge_twin(c3) < 0 { f32::INFINITY } else { sp };
            if m.half_edge_flag(p) & FL_SHARP != 0 {
                r.set_edge_flag(c3, FL_SHARP, true);
            }
        }
    }
    // twins agree; the crease layer shows what is left
    for h in 0..r.nh {
        let t = r.half_edge_twin(h as i32);
        if t < 0 {
            continue;
        }
        let sm = sharp_out[h].max(sharp_out[t as usize]);
        sharp_out[h] = sm;
        sharp_out[t as usize] = sm;
        if r.half_edge_flag(h as i32) & FL_SHARP != 0 || r.half_edge_flag(t) & FL_SHARP != 0 {
            r.set_edge_flag(h as i32, FL_SHARP, true);
        }
        if own_crease {
            let val = (sm as f64 / SHARP_SCALE).min(1.0);
            r.set_attr("crease", h as i32, &[val])?;
        }
    }
    // vertex layers: old vertices keep theirs, edge points the mean of the ends, face points the mean of the face
    for &li in &vert_l {
        let l = &m.layers[li];
        let size = l.size;
        let src = &l.data;
        for v in 0..nv {
            let vals: Vec<f64> = (0..size).map(|j| src[v * size + j]).collect();
            r.set_attr(&l.name, v as i32, &vals)?;
        }
        for h in 0..nh {
            if m.he_dead(h as i32) || m.edge_of(h as i32) as usize != h {
                continue;
            }
            let a = m.half_edge_vertex(h as i32) as usize;
            let b = m.head(h as i32) as usize;
            let e = nv + e_idx[h] as usize;
            let vals: Vec<f64> = (0..size).map(|j| (src[a * size + j] + src[b * size + j]) / 2.0).collect();
            r.set_attr(&l.name, e as i32, &vals)?;
        }
        for f in 0..nf {
            if f_idx[f] < 0 {
                continue;
            }
            let vs = m.face_verts(f as i32);
            let e = nv + ne + f_idx[f] as usize;
            let vals: Vec<f64> = (0..size)
                .map(|j| {
                    let x: f64 = vs.iter().map(|&v| src[v as usize * size + j]).sum();
                    x / vs.len() as f64
                })
                .collect();
            r.set_attr(&l.name, e as i32, &vals)?;
        }
        for i in 0..keep.vert_from.len() {
            let from = keep.vert_from[i];
            if from < 0 {
                continue;
            }
            let vals: Vec<f64> = (0..size).map(|j| src[from as usize * size + j]).collect();
            r.set_attr(&l.name, (total + i) as i32, &vals)?;
        }
    }
    Ok(StepOut { mesh: r, sharp: sharp_out })
}

/// `subdivide(m, levels, {flat})`: Catmull-Clark `levels` times (0 = a copy); `flat` keeps the shape.
pub fn subdivide(m: &Mesh, levels: i32, flat: bool) -> Result<Mesh, &'static str> {
    let n = levels.clamp(0, 8);
    if n == 0 {
        return Ok(m.clone());
    }
    let mut cur = m.clone();
    let mut sharp: Option<Vec<f32>> = None;
    for _ in 0..n {
        let r = step(&cur, sharp.as_deref(), flat)?;
        cur = r.mesh;
        sharp = Some(r.sharp);
    }
    Ok(cur)
}

/// `limitPositions(m)`: where each vertex of a subdivided (all-quad) mesh lies on the limit surface.
pub fn limit_positions(m: &Mesh) -> Vec<f64> {
    let mut out = vec![0.0_f64; m.nv * 3];
    for v in 0..m.nv {
        let o = v * 3;
        let pv = m.pos(v as i32);
        out[o..o + 3].copy_from_slice(&pv);
        if m.vert_dead(v as i32) || m.vertex_half_edge(v as i32) < 0 {
            continue;
        }
        let ring = m.outgoing_ro(v as i32);
        let border = m.half_edge_twin(ring[ring.len() - 1]) < 0;
        let mut edges: Vec<(i32, f64)> = ring.iter().map(|&h| (m.head(h), crease_of(m, h))).collect();
        if border {
            let p = m.half_edge_prev(ring[0]);
            edges.push((m.half_edge_vertex(p), f64::INFINITY));
        }
        let sharp: Vec<(i32, f64)> = edges.iter().copied().filter(|e| e.1 >= 1.0).collect();
        if sharp.len() >= 3 || (border && edges.len() == 2) {
            continue;
        }
        if sharp.len() == 2 {
            let pa = m.pos(sharp[0].0);
            let pb = m.pos(sharp[1].0);
            for k in 0..3 {
                out[o + k] = (4.0 * pv[k] + pa[k] + pb[k]) / 6.0;
            }
            continue;
        }
        if ring.iter().any(|&h| m.face_size(m.half_edge_face(h)) != 4) {
            continue;
        }
        let n = ring.len();
        let mut e = [0.0_f64; 3];
        let mut f = [0.0_f64; 3];
        for &h in &ring {
            let w = m.pos(m.head(h));
            let far = m.pos(m.half_edge_vertex(m.half_edge_next(m.half_edge_next(h))));
            for k in 0..3 {
                e[k] += w[k];
                f[k] += far[k];
            }
        }
        let nf = n as f64;
        for k in 0..3 {
            out[o + k] = (nf * nf * pv[k] + 4.0 * e[k] + f[k]) / (nf * (nf + 5.0));
        }
    }
    out
}
