//! wrap-dialog.js + print-solid.js's placement part for Wrap (0.13 MW.105): the corner points of the selected objects
//! in the open group's coordinates, and placing the hull or box as a new solid group (one undo step in the caller's
//! `Model::change`). `solidFromTris` is the kernel's mesh-def + coplanar merge + closed/volume check + soften.

use serde_json::Value;

use crate::def::{Def, face_tris};
use crate::edges::{merge_coplanar, soften_edges};
use crate::error::{Error, Res};
use crate::js;
use crate::model::Model;
use crate::omap::kb;
use crate::ops::{Sel, erase_sel};
use crate::solids::solid_info;
use crate::vec::{IDENT, M4, P3, apply, cross, dot, mmul};

pub const SOLID_MAX_TRIS: usize = 100_000;
pub const SOLID_MAX_FACES: usize = 20_000;

/// The corner points of everything selected where it stands, in the coordinates of the group being edited.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Collected {
    pub pts: Vec<f64>,
    pub iids: Vec<f64>,
    pub fids: Vec<f64>,
    pub eids: Vec<f64>,
    pub solids: usize,
    pub curves: usize,
}

/// `placementTris(model, ctxDef, iid)`: every triangle of placement iid of ctxDef and what is inside it, in ctxDef's
/// coordinates (metres).
pub fn placement_tris(model: &Model, def: &Def, iid: f64) -> Vec<[P3; 3]> {
    let Some(inst) = def.insts.get(iid) else { return Vec::new() };
    let mut out: Vec<[P3; 3]> = Vec::new();
    fn visit(model: &Model, def_id: &str, m: &M4, depth: u32, out: &mut Vec<[P3; 3]>) {
        if depth > 32 {
            return;
        }
        let Some(d) = model.defs.get(def_id) else { return };
        for f in d.faces.values() {
            for t in face_tris(d, f) {
                let p = |v: f64| apply(m, d.v(v));
                out.push([p(t[0]), p(t[1]), p(t[2])]);
            }
        }
        for sub in d.insts.values() {
            visit(model, &sub.def, &mmul(m, &sub.m), depth + 1, out);
        }
    }
    visit(model, &inst.def, &inst.m, 0, &mut out);
    out
}

/// `partTris(model, ctxDef, iid)` of swept-solid-dialog.js: one list of triangles for each definition in the placement
/// that has faces, in ctxDef's coordinates.
pub fn placement_parts_tris(model: &Model, def: &Def, iid: f64) -> Vec<Vec<[P3; 3]>> {
    let Some(inst) = def.insts.get(iid) else { return Vec::new() };
    let mut parts: Vec<Vec<[P3; 3]>> = Vec::new();
    fn visit(model: &Model, def_id: &str, m: &M4, depth: u32, parts: &mut Vec<Vec<[P3; 3]>>) {
        if depth > 32 {
            return;
        }
        let Some(d) = model.defs.get(def_id) else { return };
        if !d.faces.is_empty() {
            let mut tris: Vec<[P3; 3]> = Vec::new();
            for f in d.faces.values() {
                for t in face_tris(d, f) {
                    let p = |v: f64| apply(m, d.v(v));
                    tris.push([p(t[0]), p(t[1]), p(t[2])]);
                }
            }
            parts.push(tris);
        }
        for sub in d.insts.values() {
            visit(model, &sub.def, &mmul(m, &sub.m), depth + 1, parts);
        }
    }
    visit(model, &inst.def, &inst.m, 0, &mut parts);
    parts
}

/// `collectPoints(model, path, sel)`.
pub fn collect_points(model: &Model, path: &[f64], sel: &[Sel]) -> Collected {
    let def_id = model.context(path).map(|c| c.def).unwrap_or_else(|| "root".into());
    let Some(d) = model.defs.get(&def_id) else { return Collected::default() };
    let mut got = Collected::default();
    for s in sel {
        match s.t.as_str() {
            "i" => {
                let Some(inst) = d.insts.get(s.id) else { continue };
                if inst.hidden {
                    continue;
                }
                let tris = placement_tris(model, d, s.id);
                if tris.is_empty() {
                    got.curves += 1;
                    continue;
                }
                for tr in &tris {
                    for p in tr {
                        got.pts.extend_from_slice(p);
                    }
                }
                got.iids.push(s.id);
                got.solids += 1;
            }
            "f" => {
                let Some(f) = d.faces.get(s.id) else { continue };
                for t in face_tris(d, f) {
                    for v in t {
                        got.pts.extend_from_slice(&d.v(v));
                    }
                }
                got.fids.push(s.id);
                got.solids += 1;
            }
            "e" => {
                if d.edges.get(s.id).is_some() {
                    got.eids.push(s.id);
                    got.curves += 1;
                }
            }
            _ => {}
        }
    }
    got
}

fn volume_of(tris: &[[P3; 3]]) -> f64 {
    let mut v = 0.0;
    for t in tris {
        v += dot(t[0], cross(t[1], t[2]));
    }
    v / 6.0
}

/// `solidFromTris(model, tris, name)`: a new group definition of faces, closed with the triangles' volume, softened at
/// 30°; None when it cannot be kept as faces (too big, open, or the wrong volume).
fn solid_from_tris(model: &mut Model, tris: &[[P3; 3]], name: &str) -> Option<String> {
    if tris.is_empty() || tris.len() > SOLID_MAX_TRIS {
        return None;
    }
    let g = |x: f64| js::round(x * 1e6) / 1e6;
    let mut polys: Vec<Value> = Vec::with_capacity(tris.len());
    for t in tris {
        polys.push(Value::Array(
            t.iter().map(|p| Value::Array(vec![Value::from(g(p[0])), Value::from(g(p[1])), Value::from(g(p[2]))])).collect(),
        ));
    }
    let id = crate::mesh::mesh_def(model, &polys, Some(name), "group", &[]);
    let soft: Vec<f64> = model.defs.get(&id).map(|d| d.edges.iter().filter(|(_, e)| e.soft).map(|(k, _)| k).collect()).unwrap_or_default();
    let want = volume_of(tris);
    let ok = {
        let Some(d) = model.defs.get_mut(&id) else { return None };
        merge_coplanar(d, &soft);
        if d.faces.len() > SOLID_MAX_FACES {
            false
        } else {
            let info = solid_info(d);
            info.closed && info.volume.is_some_and(|v| (v - want).abs() <= want.abs() * 1e-4 + 1e-15)
        }
    };
    if !ok {
        model.defs.delete(&id);
        return None;
    }
    if let Some(d) = model.defs.get_mut(&id) {
        let eids: Vec<f64> = d.edges.keys().collect();
        soften_edges(d, &eids, 30.0);
    }
    Some(id)
}

/// `keepSolid(model, tris, name)` of swept-solid.js: a new group definition of faces from the swept triangles — the
/// kernel's `solidFromTris` first, else the triangles kept as a mesh group, both only when the faces read closed and
/// their volume is the triangles' volume within 0.1 %. None when neither can be kept.
pub fn keep_solid(model: &mut Model, tris: &[[P3; 3]], name: &str) -> Option<String> {
    if tris.is_empty() {
        return None;
    }
    let want = volume_of(tris);
    let good = |model: &Model, id: &str| -> bool {
        let Some(d) = model.defs.get(id) else { return false };
        let info = solid_info(d);
        if !info.closed || !info.volume.is_some_and(|v| (v - want).abs() <= want.abs() * 1e-3 + 1e-15) {
            return false;
        }
        let mut tris_out: Vec<[P3; 3]> = Vec::new();
        for f in d.faces.values() {
            for t in face_tris(d, f) {
                let p: Vec<P3> = t.iter().filter_map(|&v| d.verts.get(v).copied()).collect();
                if let (Some(a), Some(b), Some(c)) = (p.first(), p.get(1), p.get(2)) {
                    tris_out.push([*a, *b, *c]);
                }
            }
        }
        // closed as the next tool will read it (every edge shared once each way)
        use std::collections::{HashMap, HashSet};
        let mut seen: HashMap<(i64, i64, i64), u32> = HashMap::new();
        let key = |q: P3| -> (i64, i64, i64) { (js::round(q[0] * 1e6) as i64, js::round(q[1] * 1e6) as i64, js::round(q[2] * 1e6) as i64) };
        let mut vid = |q: P3| -> u32 {
            let n = seen.len() as u32;
            *seen.entry(key(q)).or_insert(n)
        };
        let mut edges: HashSet<(u32, u32)> = HashSet::new();
        for t in &tris_out {
            let v = [vid(t[0]), vid(t[1]), vid(t[2])];
            for i in 0..3 {
                let (a, b) = (v[i], v[(i + 1) % 3]);
                if a == b || !edges.insert((a, b)) {
                    return false;
                }
            }
        }
        !tris_out.is_empty() && edges.iter().all(|&(a, b)| edges.contains(&(b, a)))
    };
    if let Some(id) = solid_from_tris(model, tris, name) {
        if good(model, &id) {
            return Some(id);
        }
        model.defs.delete(&id);
    }
    if tris.len() > SOLID_MAX_FACES {
        return None;
    }
    let g = |x: f64| js::round(x * 1e6) / 1e6;
    let mut polys: Vec<Value> = Vec::with_capacity(tris.len());
    for t in tris {
        polys.push(Value::Array(
            t.iter().map(|p| Value::Array(vec![Value::from(g(p[0])), Value::from(g(p[1])), Value::from(g(p[2]))])).collect(),
        ));
    }
    let id = crate::mesh::mesh_def(model, &polys, Some(name), "group", &[]);
    if !good(model, &id) {
        model.defs.delete(&id);
        return None;
    }
    if let Some(d) = model.defs.get_mut(&id) {
        let eids: Vec<f64> = d.edges.keys().collect();
        soften_edges(d, &eids, 30.0);
    }
    Some(id)
}

/// `place(tris, {keep, iids, fids, eids})` of Wrap: one new group of faces placed in the open group (call inside
/// `Model::change`); `keep` false replaces the selected originals. → the new placement's id.
#[allow(clippy::too_many_arguments)]
pub fn place_wrapped(
    model: &mut Model,
    path: &[f64],
    tris: &[[P3; 3]],
    keep: bool,
    iids: &[f64],
    fids: &[f64],
    eids: &[f64],
    name: &str,
) -> Res<f64> {
    let Some(nd) = solid_from_tris(model, tris, name) else { return Err(Error::Type) };
    let ctx_def = model.context(path).map(|c| c.def).unwrap_or_else(|| "root".into());
    if !keep {
        let Some(d) = model.defs.get_mut(&ctx_def) else {
            model.defs.delete(&nd);
            return Err(Error::Type);
        };
        let mut pairs: Vec<(f64, f64)> = Vec::new();
        for &fid in fids {
            if let Some(f) = d.faces.get(fid) {
                for l in &f.loops {
                    for (i, &v) in l.iter().enumerate() {
                        if let Some(&w) = l.get((i + 1) % l.len().max(1)) {
                            pairs.push((v, w));
                        }
                    }
                }
            }
        }
        let mut sel: Vec<Sel> = Vec::new();
        sel.extend(iids.iter().map(|&id| Sel::new("i", id)));
        sel.extend(fids.iter().map(|&id| Sel::new("f", id)));
        sel.extend(eids.iter().map(|&id| Sel::new("e", id)));
        erase_sel(d, &sel);
        let mut used: std::collections::HashSet<(u64, u64)> = std::collections::HashSet::new();
        for f in d.faces.values() {
            for l in &f.loops {
                for (i, &v) in l.iter().enumerate() {
                    if let Some(&w) = l.get((i + 1) % l.len().max(1)) {
                        used.insert((kb(v), kb(w)));
                        used.insert((kb(w), kb(v)));
                    }
                }
            }
        }
        let dead: Vec<f64> = d
            .edges
            .iter()
            .filter(|(_, e)| {
                !used.contains(&(kb(e.a), kb(e.b))) && pairs.iter().any(|&(a, b)| (a == e.a && b == e.b) || (a == e.b && b == e.a))
            })
            .map(|(id, _)| id)
            .collect();
        if !dead.is_empty() {
            erase_sel(d, &dead.iter().map(|&id| Sel::new("e", id)).collect::<Vec<_>>());
        }
    }
    let iid = {
        let Some(d) = model.defs.get_mut(&ctx_def) else {
            model.defs.delete(&nd);
            return Err(Error::Type);
        };
        crate::model::place(d, &nd, &IDENT)
    };
    model.purge();
    Ok(iid)
}
