//! soften-weld.js (0.14 MW.237): Weld edges and Explode curve — join edges that meet end to end into one curve per
//! chain (a ring is one too), or take the curve tag off every edge of each curve touched.

use std::collections::{HashMap, HashSet};

use crate::def::{Def, nid};
use crate::edges::prune_splines;
use crate::omap::kb;
use crate::vec::P3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeldResult {
    pub curves: usize,
    pub branches: usize,
    pub branch_points: Vec<P3>,
    pub already: usize,
    pub single: usize,
    pub edges: Vec<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExplodeResult {
    pub curves: usize,
    pub edges: Vec<f64>,
}

/// The edges of `eids` and, for an edge of a curve, the whole curve.
fn with_curves(def: &Def, eids: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    let mut curves: Vec<String> = Vec::new();
    for &id in eids {
        let Some(e) = def.edges.get(id) else { continue };
        if !out.contains(&id) {
            out.push(id);
        }
        if let Some(c) = &e.curve
            && !curves.contains(c)
        {
            curves.push(c.clone());
        }
    }
    if !curves.is_empty() {
        for (id, e) in def.edges.iter() {
            if e.curve.as_ref().is_some_and(|c| curves.contains(c)) && !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

/// `weldEdges(def, eids)`.
pub fn weld_edges(def: &mut Def, eids: &[f64]) -> WeldResult {
    let all = with_curves(def, eids);
    let mut at: HashMap<u64, Vec<f64>> = HashMap::new();
    for &id in &all {
        let Some(e) = def.edges.get(id) else { continue };
        for v in [e.a, e.b] {
            at.entry(kb(v)).or_default().push(id);
        }
    }
    let at_get = |at: &HashMap<u64, Vec<f64>>, v: f64| -> Vec<f64> { at.get(&kb(v)).cloned().unwrap_or_default() };
    let mut seen: HashSet<u64> = HashSet::new();
    let mut made: Vec<f64> = Vec::new();
    let mut branch_points: Vec<P3> = Vec::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for e in def.edges.values() {
        if let Some(c) = &e.curve {
            *counts.entry(c.clone()).or_insert(0) += 1;
        }
    }
    let mut curves = 0usize;
    let mut already = 0usize;
    let mut single = 0usize;
    for &start in &all {
        if !seen.insert(kb(start)) {
            continue;
        }
        let mut group: Vec<f64> = vec![start];
        let mut points_order: Vec<f64> = Vec::new();
        let mut points: HashSet<u64> = HashSet::new();
        let mut i = 0usize;
        while i < group.len() {
            if let Some(e) = def.edges.get(group[i]) {
                for v in [e.a, e.b] {
                    if !points.insert(kb(v)) {
                        continue;
                    }
                    points_order.push(v);
                    for next in at_get(&at, v) {
                        if seen.insert(kb(next)) {
                            group.push(next);
                        }
                    }
                }
            }
            i += 1;
        }
        let forks: Vec<f64> = points_order.iter().copied().filter(|v| at_get(&at, *v).len() > 2).collect();
        if !forks.is_empty() {
            for v in forks {
                branch_points.push(def.v(v));
            }
            continue;
        }
        if group.len() < 2 {
            single += 1;
            continue;
        }
        let first = def.edges.get(group[0]).and_then(|e| e.curve.clone());
        if let Some(f) = &first
            && counts.get(f).copied() == Some(group.len())
            && group.iter().all(|id| def.edges.get(*id).and_then(|e| e.curve.as_deref()) == Some(f.as_str()))
        {
            already += 1;
            made.extend(group);
            continue;
        }
        let cid = format!("curve:{}", crate::js::num_str(nid(def)));
        for &id in &group {
            if let Some(e) = def.edges.get_mut(id) {
                e.curve = Some(cid.clone());
            }
        }
        made.extend(group);
        curves += 1;
    }
    prune_splines(def);
    WeldResult { curves, branches: branch_points.len(), branch_points, already, single, edges: made }
}

/// `explodeCurves(def, eids)`.
pub fn explode_curves(def: &mut Def, eids: &[f64]) -> ExplodeResult {
    let all = with_curves(def, eids);
    let mut curves: HashSet<String> = HashSet::new();
    let mut out: Vec<f64> = Vec::new();
    for id in all {
        if let Some(e) = def.edges.get_mut(id)
            && let Some(c) = e.curve.take()
        {
            curves.insert(c);
            out.push(id);
        }
    }
    prune_splines(def);
    ExplodeResult { curves: curves.len(), edges: out }
}
