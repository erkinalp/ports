//! soften-weld.js (0.14 MW.237) — the Soften edges panel's geometry: which edges are candidates, what each edge
//! between two faces turns by, the plan for an angle (soft/hidden flags), the preview copies and writing the plan into
//! the model. Ported from `modelcraft-v0.14.0/app/soften-weld.js` for face definitions (this kernel has no mesh object).

use std::collections::{HashMap, HashSet};

use crate::def::{Def, Edge, edge_faces, ef_get, face_normal, key};
use crate::model::Model;
use crate::omap::kb;
use crate::ops::Sel;
use crate::vec::{P3, dot};

/// Faces that turn by less than this are in one plane (degrees).
pub const FLAT_DEG: f64 = 0.01;
fn flat_cos() -> f64 {
    (FLAT_DEG * std::f64::consts::PI / 180.0).cos()
}
/// Above this many candidate edges the panel redraws when the slider stops instead of while it moves.
pub const LIVE_LIMIT: usize = 50_000;

/// `softenTargets`: a definition's every edge (None) or a set of its edges (Some).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Targets {
    pub targets: Vec<(String, Option<Vec<f64>>)>,
    pub skipped: usize,
    pub components: usize,
}

pub fn set_target(t: &mut Targets, id: &str, only: Option<Vec<f64>>) {
    if let Some(e) = t.targets.iter_mut().find(|(k, _)| k == id) {
        e.1 = only;
    } else {
        t.targets.push((id.to_string(), only));
    }
}

/// `softenTargets(model, path, sel)`.
pub fn soften_targets(model: &Model, path: &[f64], sel: &[Sel]) -> Targets {
    let mut out = Targets::default();
    let Some(ctx) = model.context(path) else { return out };
    let Some(ctx_def) = model.defs.get(&ctx.def) else { return out };
    let mut seen: HashSet<String> = HashSet::new();
    fn whole(model: &Model, def_id: &str, depth: u32, seen: &mut HashSet<String>, out: &mut Targets) {
        if depth > 32 || !seen.insert(def_id.to_string()) {
            return;
        }
        let Some(def) = model.defs.get(def_id) else { return };
        if def.kind == "component" {
            out.components += 1;
        }
        set_target(out, def_id, None);
        for i in def.insts.values() {
            whole(model, &i.def, depth + 1, seen, out);
        }
    }
    let mut own: Vec<f64> = Vec::new();
    let mut want: HashSet<(u64, u64)> = HashSet::new();
    for s in sel {
        match s.t.as_str() {
            "i" => {
                if let Some(inst) = ctx_def.insts.get(s.id) {
                    whole(model, &inst.def.clone(), 0, &mut seen, &mut out);
                }
            }
            "e" => {
                if ctx_def.edges.has(s.id) && !own.contains(&s.id) {
                    own.push(s.id);
                }
            }
            "f" => {
                if let Some(f) = ctx_def.faces.get(s.id) {
                    for l in &f.loops {
                        let n = l.len();
                        for (i, &a) in l.iter().enumerate() {
                            if let Some(&b) = l.get((i + 1) % n.max(1)) {
                                want.insert(key(a, b));
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    if !want.is_empty() {
        for (id, e) in ctx_def.edges.iter() {
            if want.contains(&key(e.a, e.b)) && !own.contains(&id) {
                own.push(id);
            }
        }
    }
    if !own.is_empty() {
        set_target(&mut out, &ctx.def, Some(own));
    }
    if !sel.iter().any(|s| matches!(s.t.as_str(), "i" | "e" | "f")) && !path.is_empty() {
        whole(model, &ctx.def, 0, &mut seen, &mut out);
    }
    out
}

/// One definition's candidate edges and their turning cosines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrepItem {
    pub def_id: String,
    pub ids: Vec<f64>,
    pub cos: Vec<f64>,
}

/// `softenPrep(model, targets)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prep {
    pub defs: Vec<PrepItem>,
    pub edges: usize,
    pub meshes: usize,
}

pub fn soften_prep(model: &Model, targets: &Targets) -> Prep {
    let mut out = Prep::default();
    for (def_id, only) in &targets.targets {
        let Some(def) = model.defs.get(def_id) else { continue };
        let ef = edge_faces(def);
        let mut ids: Vec<f64> = Vec::new();
        let mut cos: Vec<f64> = Vec::new();
        let mut normals: HashMap<u64, P3> = HashMap::new();
        let candidate: Vec<f64> = match only {
            Some(v) => v.clone(),
            None => def.edges.keys().collect(),
        };
        for eid in candidate {
            let Some(e) = def.edges.get(eid) else { continue };
            let fs = ef_get(&ef, e.a, e.b);
            if fs.len() != 2 {
                continue;
            }
            let [f0, f1] = [fs[0], fs[1]];
            let normal = |fid: f64, normals: &mut HashMap<u64, P3>| -> P3 {
                if let Some(n) = normals.get(&kb(fid)) {
                    return *n;
                }
                let n = def.faces.get(fid).map_or([f64::NAN; 3], |f| face_normal(def, f));
                normals.insert(kb(fid), n);
                n
            };
            let a = normal(f0, &mut normals);
            let b = normal(f1, &mut normals);
            ids.push(eid);
            cos.push(dot(a, b));
        }
        if ids.is_empty() {
            continue;
        }
        out.edges += ids.len();
        out.defs.push(PrepItem { def_id: def_id.clone(), ids, cos });
    }
    out
}

/// What one edge's flags become: `soft` (drawn hidden, shaded smooth) and `hidden` (drawn hidden, shaded flat).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flags {
    pub soft: bool,
    pub hidden: bool,
}

/// `softenPlan(model, prep, deg, {smooth, coplanar})`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub by_def: Vec<(String, Vec<(f64, Flags)>)>,
    pub changed: usize,
    pub soft: usize,
    pub hidden: usize,
}

pub fn soften_plan(model: &Model, prep: &Prep, deg: f64, smooth: bool, coplanar: bool) -> Plan {
    let d = if deg.is_finite() { deg.clamp(0.0, 180.0) } else { 0.0 };
    let limit = (d * std::f64::consts::PI / 180.0).cos() - 1e-12;
    let mut out = Plan::default();
    let flat_cos = flat_cos();
    for p in &prep.defs {
        let Some(def) = model.defs.get(&p.def_id) else { continue };
        let mut changes: Vec<(f64, Flags)> = Vec::new();
        for i in 0..p.ids.len() {
            let Some(&id) = p.ids.get(i) else { continue };
            let c = p.cos.get(i).copied().unwrap_or(1.0);
            let in_plane = c >= flat_cos;
            if in_plane && !coplanar {
                continue;
            }
            let want = in_plane || (d > 0.0 && c >= limit);
            if want {
                out.soft += 1;
            }
            let Some(e) = def.edges.get(id) else { continue };
            let to = if want {
                Flags { soft: smooth, hidden: !smooth }
            } else {
                Flags { soft: false, hidden: if smooth { e.hidden } else { false } }
            };
            if e.soft != to.soft || e.hidden != to.hidden {
                changes.push((id, to));
                if e.hidden != to.hidden {
                    out.hidden += 1;
                }
            }
        }
        if !changes.is_empty() {
            out.changed += changes.len();
            out.by_def.push((p.def_id.clone(), changes));
        }
    }
    out
}

fn flagged(e: &Edge, to: Flags) -> Edge {
    let mut n = e.clone();
    n.soft = to.soft;
    n.hidden = to.hidden;
    n
}

/// `shadowDefs(model, plan)`: copies of the definitions the plan changes, for the view to draw (the model untouched).
pub fn shadow_defs(model: &Model, plan: &Plan) -> Vec<(String, Def)> {
    let mut out: Vec<(String, Def)> = Vec::new();
    for (def_id, changes) in &plan.by_def {
        let Some(def) = model.defs.get(def_id) else { continue };
        let mut copy = def.clone();
        for &(id, to) in changes {
            if let Some(e) = copy.edges.get(id).cloned() {
                copy.edges.set(id, flagged(&e, to));
            }
        }
        out.push((def_id.clone(), copy));
    }
    out
}

/// `writeSoften(model, plan)`: write the plan into the model (call inside `model.change`). → the changed count.
pub fn write_soften(model: &mut Model, plan: &Plan) -> usize {
    for (def_id, changes) in &plan.by_def {
        let Some(def) = model.defs.get_mut(def_id) else { continue };
        for &(id, to) in changes {
            if let Some(e) = def.edges.get_mut(id) {
                e.soft = to.soft;
                e.hidden = to.hidden;
            }
        }
    }
    plan.changed
}
