//! Mesh-definition interop (model.js `geometryFromMesh`, `meshFromGeometry`, `meshGeometry`): the bridge between a
//! `Mesh` (mesh.js: half-edge n-gons with UVs and other attributes) and the push/pull geometry of a plain `Def`.
//! A mesh definition itself (`MeshDef` in the JS model, with its serialised mesh in the file) is not modelled here;
//! these functions work on any `Mesh` and `Def` (see docs/gaps.md).

use crate::def::*;
use crate::error::{Error, Res};
use crate::mesh_ws::{AttrType, Domain, FL_HIDE, FL_SHARP, Mesh};
use crate::omap::{FxMap, IdMap, kb};
use crate::paint::{image_uv, is_image_paint};
use crate::vec::*;

/// What `geometryFromMesh` made: how many faces and how many of them were split into triangles.
#[derive(Clone, Debug, PartialEq)]
pub struct GeometryFromMesh {
    pub faces: usize,
    pub split: usize,
}

/// Write a mesh's faces and edges into an empty Def `d` as push/pull geometry. Hard edges (sharp or open) stay hard;
/// soft edges inside a face made of triangles stay soft.
pub fn geometry_from_mesh(mesh: &Mesh, d: &mut Def) -> Res<GeometryFromMesh> {
    let mut vid = vec![f64::NAN; mesh.nv];
    for v in 0..mesh.nv as i32 {
        if !mesh.vert_dead(v) {
            vid[v as usize] = v_add(d, mesh.pos(v));
        }
    }
    let t = mesh.triangulate(true);
    let mut by_face: Vec<Vec<usize>> = vec![Vec::new(); mesh.nf];
    for i in 0..t.n {
        let f = t.face[i];
        if let Some(a) = by_face.get_mut(f as usize) {
            a.push(i);
        }
    }
    let mut split = 0usize;
    let mut faces = 0usize;
    for f in 0..mesh.nf as i32 {
        if mesh.face_dead(f) {
            continue;
        }
        let paint = mesh.face_paint(f).filter(|c| !c.is_empty());
        let hid = mesh.face_flag(f, FL_HIDE);
        let mut vs = mesh.face_verts(f);
        if vs.len() == 3 || mesh.face_planar(f, EPS) {
            let lp: Vec<f64> = vs.iter().map(|&v| vid[v as usize]).collect();
            f_add(d, vec![lp], paint, None, hid);
            faces += 1;
            continue;
        }
        split += 1;
        vs.clear();
        for &i in by_face.get(f as usize).map(|v| v.as_slice()).unwrap_or(&[]) {
            let mut tri = [0.0f64; 3];
            for k in 0..3 {
                let hv = t.tri[i * 3 + k];
                let mh = mesh.half_edge_vertex(hv);
                tri[k] = *vid.get(mh as usize).unwrap_or(&f64::NAN);
            }
            let mut uniq: Vec<u64> = Vec::new();
            for x in tri {
                if !uniq.contains(&kb(x)) {
                    uniq.push(kb(x));
                }
            }
            if uniq.len() == 3 {
                f_add(d, vec![tri.to_vec()], paint.clone(), None, hid);
                faces += 1;
            }
        }
    }
    // edges: hard where the mesh's edge is sharp or open, soft elsewhere (and inside a face made of triangles)
    for e in d.edges.values_mut() {
        e.soft = true;
    }
    for h in 0..mesh.nh as i32 {
        if mesh.he_dead(h) {
            continue;
        }
        let tw = mesh.half_edge_twin(h);
        if tw >= 0 && tw < h {
            continue;
        }
        if tw >= 0 && mesh.half_edge_flag(h) & FL_SHARP == 0 {
            continue;
        }
        let a = *vid.get(mesh.half_edge_vertex(h) as usize).unwrap_or(&f64::NAN);
        let b = *vid.get(mesh.head(h) as usize).unwrap_or(&f64::NAN);
        if let Some(id) = edge_between(d, a, b)
            && let Some(e) = d.edges.get_mut(id)
        {
            e.soft = false;
        }
    }
    Ok(GeometryFromMesh { faces, split })
}

/// A Mesh made from a definition's own push/pull geometry, with the loose-edge and dropped-face counts.
pub struct MeshFromGeometry {
    pub mesh: Mesh,
    pub loose: usize,
    pub dropped: usize,
}

/// A Mesh from a definition's own push/pull geometry (`def` may be any Def; `m` a matrix applied to its points). Faces
/// without holes become n-gons, faces with holes triangles; hard edges become sharp; paint per face; an image paint's
/// placement becomes the corner UVs of layer 'uv'. Loose edges are counted, not kept.
pub fn mesh_from_geometry(def: &Def, m: Option<&M4>) -> Res<MeshFromGeometry> {
    let mut ids: IdMap<usize> = IdMap::new();
    let mut pts: Vec<P3> = Vec::new();
    let mirror = m.is_some_and(|mm| det3(mm) < 0.0);
    let mut faces: Vec<Vec<usize>> = Vec::new();
    let mut paints: Vec<Option<String>> = Vec::new();
    let mut uvs: Vec<Option<Vec<[f64; 2]>>> = Vec::new();
    let mut any_uv = false;
    for f in def.faces.values() {
        let loops: Vec<Vec<f64>> =
            if f.loops.len() == 1 { vec![f.loops[0].clone()] } else { face_tris(def, f).into_iter().map(|t| t.to_vec()).collect() };
        for l in loops {
            let mut ring: Vec<usize> = Vec::with_capacity(l.len());
            for &v in &l {
                let i = match ids.get(v) {
                    Some(&i) => i,
                    None => {
                        let i = pts.len();
                        ids.set(v, i);
                        let p = def.v(v);
                        pts.push(match m {
                            Some(mm) => apply(mm, p),
                            None => p,
                        });
                        i
                    }
                };
                ring.push(i);
            }
            if mirror {
                ring.reverse();
            }
            let color = f.color.clone();
            if let Some(c) = &color
                && is_image_paint(c)
            {
                any_uv = true;
                let mut uv = Vec::with_capacity(ring.len());
                for &i in &ring {
                    uv.push(image_uv(c, pts[i])?);
                }
                uvs.push(Some(uv));
            } else {
                uvs.push(None);
            }
            faces.push(ring);
            paints.push(color);
        }
    }
    let mut p: Vec<f64> = Vec::with_capacity(pts.len() * 3);
    for q in &pts {
        p.extend_from_slice(q);
    }
    let fc: Vec<i32> = faces.iter().map(|r| r.len() as i32).collect();
    let fi: Vec<i32> = faces.iter().flatten().map(|&i| i as i32).collect();
    let mut mesh = Mesh::new();
    let keep = mesh.bulk(&p, pts.len(), &fc, &fi).map_err(|e| Error::Msg(e.to_string()))?;
    if any_uv {
        mesh.add_attr("uv", Domain::Corner, 2, AttrType::F32, 0.0).map_err(|e| Error::Msg(e.to_string()))?;
    }
    let mut dropped = 0usize;
    for (i, _) in faces.iter().enumerate() {
        let f = keep.face_of.get(i).copied().unwrap_or(-1);
        if f < 0 {
            dropped += 1;
            continue;
        }
        if let Some(pl) = paints.get(i).and_then(|x| x.as_deref()) {
            let pi = mesh.paint_index(pl).map_err(|e| Error::Msg(e.to_string()))?;
            mesh.set_face_mat(f, pi);
        }
        if let Some(uv) = uvs.get(i).and_then(|x| x.as_ref()) {
            let corners = mesh.face_corners(f);
            for (q, &c) in corners.iter().enumerate() {
                let uvq = uv.get(q).copied().unwrap_or([f64::NAN; 2]);
                mesh.set_attr("uv", c, &[uvq[0], uvq[1]]).map_err(|e| Error::Msg(e.to_string()))?;
            }
        }
    }
    // hard edges → sharp (on both halves); a vertex split into fans still maps back to its kernel vertex
    let mut back: Vec<Option<f64>> = vec![None; pts.len() + keep.vert_from.len()];
    for (v, &i) in ids.iter() {
        if let Some(slot) = back.get_mut(i) {
            *slot = Some(v);
        }
    }
    for (k, &src) in keep.vert_from.iter().enumerate() {
        let v = back.get(src as usize).copied().flatten();
        if let Some(slot) = back.get_mut(pts.len() + k) {
            *slot = v;
        }
    }
    let mut emap: FxMap<EdgeKey, f64> = FxMap::default();
    for (id, e) in def.edges.iter() {
        emap.insert(key(e.a, e.b), id);
    }
    for h in 0..mesh.nh as i32 {
        let t = mesh.half_edge_twin(h);
        if t < 0 || t < h {
            continue;
        }
        let ea = back.get(mesh.half_edge_vertex(h) as usize).copied().flatten();
        let eb = back.get(mesh.head(h) as usize).copied().flatten();
        let id = match (ea, eb) {
            (Some(a), Some(b)) => emap.get(&key(a, b)).copied(),
            _ => None,
        };
        let e = id.and_then(|id| def.edges.get(id));
        if e.is_some_and(|e| !e.soft) {
            mesh.or_half_edge_flag(h, FL_SHARP);
            mesh.or_half_edge_flag(t, FL_SHARP);
        }
    }
    let mut loose = 0usize;
    let ef = edge_faces(def);
    for e in def.edges.values() {
        if ef_get(&ef, e.a, e.b).is_empty() {
            loose += 1;
        }
    }
    Ok(MeshFromGeometry { mesh, loose, dropped })
}

/// `meshGeometry(mesh)`: the push/pull geometry of a mesh as a plain Def. The JS caches it per mesh state (a WeakMap);
/// the kernel has no WeakMap over its mesh values, so it builds it fresh.
pub fn mesh_geometry(mesh: &Mesh) -> Res<Def> {
    let mut d = Def::new("mesh", "group", "");
    geometry_from_mesh(mesh, &mut d)?;
    Ok(d)
}
