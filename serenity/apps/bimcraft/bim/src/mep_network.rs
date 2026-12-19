//! mep/network.js — the pipe / duct / tray network behind the sizing calculations (0.8 round 2; the JavaScript 0.14.0
//! `app/mep/network.js`). DOM-free, no IFC. Runs come in as world-mm polylines; out come nodes, segments between them, a
//! tree rooted at the source, and sums of what hangs below each segment. Lengths out are metres.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ValveIn {
    /// mm along the run
    pub s: f64,
    pub kind: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunIn {
    pub id: String,
    pub verts: Vec<[f64; 3]>,
    pub valves: Vec<ValveIn>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PointIn {
    pub key: String,
    pub p: [f64; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Node {
    pub id: String,
    pub p: [f64; 3],
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Seg {
    pub id: String,
    pub run: String,
    pub a: String,
    pub b: String,
    pub verts: Vec<[f64; 3]>,
    /// metres
    pub length: f64,
    /// metres, b − a
    pub dz: f64,
    /// degrees turned at each inner corner
    pub bends: Vec<f64>,
    pub valves: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub segs: Vec<Seg>,
    pub node_of: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tree {
    pub root: String,
    pub order: Vec<String>,
    pub seg_of: BTreeMap<String, Seg>,
    pub parent: BTreeMap<String, String>,
    pub children: BTreeMap<String, Vec<String>>,
    pub cycles: Vec<String>,
    pub unreached: Vec<String>,
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2])
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn project(verts: &[[f64; 3]], p: [f64; 3]) -> (f64, f64) {
    let mut best = (0.0, f64::INFINITY);
    let mut acc = 0.0;
    for i in 0..verts.len().saturating_sub(1) {
        let Some(&a) = verts.get(i) else { continue };
        let Some(&bb) = verts.get(i + 1) else { continue };
        let v = sub(bb, a);
        let l2 = dot(v, v);
        let l = l2.sqrt();
        let mut u = if l2 > 0.0 { dot(sub(p, a), v) / l2 } else { 0.0 };
        u = u.clamp(0.0, 1.0);
        let q = [a[0] + v[0] * u, a[1] + v[1] * u, a[2] + v[2] * u];
        let d = dist(p, q);
        if d < best.1 {
            best = (acc + l * u, d);
        }
        acc += l;
    }
    best
}

fn at(verts: &[[f64; 3]], s: f64) -> [f64; 3] {
    let mut acc = 0.0;
    for i in 0..verts.len().saturating_sub(1) {
        let Some(&a) = verts.get(i) else { continue };
        let Some(&b) = verts.get(i + 1) else { continue };
        let l = dist(a, b);
        if s <= acc + l || i + 2 == verts.len() {
            let u = if l > 0.0 { ((s - acc) / l).clamp(0.0, 1.0) } else { 0.0 };
            return [a[0] + (b[0] - a[0]) * u, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u];
        }
        acc += l;
    }
    verts.first().copied().unwrap_or([0.0, 0.0, 0.0])
}

fn turn(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let u = sub(b, a);
    let v = sub(c, b);
    let lu = dot(u, u).sqrt();
    let lv = dot(v, v).sqrt();
    if lu == 0.0 || lv == 0.0 {
        return 0.0;
    }
    (dot(u, v) / (lu * lv)).clamp(-1.0, 1.0).acos() * 180.0 / std::f64::consts::PI
}

#[derive(Clone)]
struct Cut {
    s: f64,
    p: [f64; 3],
    tag: Option<String>,
}

#[derive(Clone)]
struct Entry {
    xi: usize,
    s: f64,
    p: [f64; 3],
    tag: Option<String>,
    node: String,
}

/// `graphFromRuns(runs, points, { tol })`
pub fn graph_from_runs(runs: &[RunIn], points: &[PointIn], tol: f64) -> Graph {
    let info: Vec<(Vec<[f64; 3]>, f64)> = runs
        .iter()
        .map(|r| {
            let verts: Vec<[f64; 3]> = r.verts.clone();
            let mut l = 0.0;
            for i in 1..verts.len() {
                if let (Some(&a), Some(&b)) = (verts.get(i - 1), verts.get(i)) {
                    l += dist(a, b);
                }
            }
            (verts, l)
        })
        .collect();
    let mut cuts: Vec<Vec<Cut>> = Vec::new();
    for (verts, l) in &info {
        let first = verts.first().copied().unwrap_or([0.0, 0.0, 0.0]);
        let last = verts.last().copied().unwrap_or([0.0, 0.0, 0.0]);
        cuts.push(vec![Cut { s: 0.0, p: first, tag: None }, Cut { s: *l, p: last, tag: None }]);
    }
    let hit = |xi: usize, p: [f64; 3], tag: Option<String>, cuts: &mut Vec<Vec<Cut>>| -> bool {
        let Some((verts, _)) = info.get(xi) else { return false };
        let (s, d) = project(verts, p);
        if d <= tol {
            if let Some(c) = cuts.get_mut(xi) {
                c.push(Cut { s, p: at(verts, s), tag });
            }
            return true;
        }
        false
    };
    for (i, (verts, _)) in info.iter().enumerate() {
        for e in [verts.first(), verts.last()].into_iter().flatten() {
            for j in 0..info.len() {
                if i != j {
                    hit(j, *e, None, &mut cuts);
                }
            }
        }
    }
    for pt in points {
        for i in 0..info.len() {
            hit(i, pt.p, Some(pt.key.clone()), &mut cuts);
        }
    }
    let mut all: Vec<Entry> = Vec::new();
    for (xi, c) in cuts.iter().enumerate() {
        for k in c {
            all.push(Entry { xi, s: k.s, p: k.p, tag: k.tag.clone(), node: String::new() });
        }
    }
    let n = all.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent.get(i).copied().unwrap_or(0) != i {
            let pi = parent.get(i).copied().unwrap_or(0);
            let pp = parent.get(pi).copied().unwrap_or(0);
            if let Some(slot) = parent.get_mut(i) {
                *slot = pp;
            }
            i = parent.get(i).copied().unwrap_or(0);
        }
        i
    }
    for i in 0..n {
        for j in (i + 1)..n {
            let (Some(a), Some(b)) = (all.get(i), all.get(j)) else { continue };
            if dist(a.p, b.p) <= tol {
                let ri = find(&mut parent, i);
                let rj = find(&mut parent, j);
                if let Some(slot) = parent.get_mut(rj) {
                    *slot = ri;
                }
            }
        }
    }
    let mut nodes: Vec<Node> = Vec::new();
    let mut root_to_node: BTreeMap<usize, String> = BTreeMap::new();
    for i in 0..n {
        let root = find(&mut parent, i);
        let id = if let Some(id) = root_to_node.get(&root) {
            id.clone()
        } else {
            let id = format!("n{}", nodes.len());
            nodes.push(Node { id: id.clone(), p: all.get(root).map_or([0.0, 0.0, 0.0], |e| e.p) });
            root_to_node.insert(root, id.clone());
            id
        };
        if let Some(e) = all.get_mut(i) {
            e.node = id;
        }
    }
    let mut node_of: BTreeMap<String, String> = BTreeMap::new();
    for e in &all {
        if let Some(tag) = &e.tag {
            node_of.insert(tag.clone(), e.node.clone());
        }
    }
    let mut segs: Vec<Seg> = Vec::new();
    for (xi, (verts, _)) in info.iter().enumerate() {
        let mut mine: Vec<Entry> = all.iter().filter(|a| a.xi == xi).cloned().collect();
        mine.sort_by(|p, q| p.s.partial_cmp(&q.s).unwrap_or(std::cmp::Ordering::Equal));
        let mut uniq: Vec<Entry> = Vec::new();
        for m in mine {
            if let Some(last) = uniq.last()
                && last.node == m.node
                && (last.s - m.s).abs() <= tol
            {
                continue;
            }
            uniq.push(m);
        }
        struct Corner {
            s: f64,
            a: [f64; 3],
            b: [f64; 3],
            c: [f64; 3],
        }
        let mut corners: Vec<Corner> = Vec::new();
        let mut acc = 0.0;
        for i in 1..verts.len().saturating_sub(1) {
            let (Some(&a), Some(&b), Some(&c)) = (verts.get(i - 1), verts.get(i), verts.get(i + 1)) else { continue };
            acc += dist(a, b);
            corners.push(Corner { s: acc, a, b, c });
        }
        for k in 0..uniq.len().saturating_sub(1) {
            let (Some(a), Some(b)) = (uniq.get(k), uniq.get(k + 1)) else { continue };
            if a.node == b.node {
                continue;
            }
            let mut sv: Vec<[f64; 3]> = vec![a.p];
            let mut bends = Vec::new();
            for cr in &corners {
                if cr.s > a.s + tol * 0.5 && cr.s < b.s - tol * 0.5 {
                    sv.push(cr.b);
                    bends.push(turn(cr.a, cr.b, cr.c));
                }
            }
            sv.push(b.p);
            let mut len = 0.0;
            for i in 1..sv.len() {
                let (Some(&p0), Some(&p1)) = (sv.get(i - 1), sv.get(i)) else { continue };
                len += dist(p0, p1);
            }
            let id = format!("{}:{}", runs.get(xi).map_or("", |r| r.id.as_str()), k);
            let run_id = runs.get(xi).map_or("", |r| r.id.as_str()).to_string();
            let valves: Vec<String> = runs
                .get(xi)
                .map(|r| r.valves.iter().filter(|v| v.s >= a.s && v.s < b.s).map(|v| v.kind.clone()).collect())
                .unwrap_or_default();
            segs.push(Seg {
                id,
                run: run_id,
                a: a.node.clone(),
                b: b.node.clone(),
                verts: sv,
                length: len / 1000.0,
                dz: (b.p[2] - a.p[2]) / 1000.0,
                bends,
                valves,
            });
        }
    }
    Graph { nodes, segs, node_of }
}

/// `buildTree(segs, root)`: breadth-first from the root; cycles and unreached segments are listed.
pub fn build_tree(segs: &[Seg], root: &str) -> Tree {
    let mut adj: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, s) in segs.iter().enumerate() {
        adj.entry(s.a.clone()).or_default().push(i);
        adj.entry(s.b.clone()).or_default().push(i);
    }
    let mut tree = Tree { root: root.to_string(), ..Tree::default() };
    let mut seen: HashSet<String> = HashSet::new();
    let mut used: HashSet<String> = HashSet::new();
    seen.insert(root.to_string());
    let mut queue: Vec<String> = vec![root.to_string()];
    let mut qi = 0usize;
    while qi < queue.len() {
        let n = queue.get(qi).cloned().unwrap_or_default();
        qi += 1;
        for &si in adj.get(&n).into_iter().flatten() {
            let Some(s) = segs.get(si) else { continue };
            if used.contains(&s.id) {
                continue;
            }
            used.insert(s.id.clone());
            let far = if s.a == n { s.b.clone() } else { s.a.clone() };
            if seen.contains(&far) {
                tree.cycles.push(s.id.clone());
                continue;
            }
            seen.insert(far.clone());
            let o = if s.a == n {
                s.clone()
            } else {
                Seg {
                    id: s.id.clone(),
                    run: s.run.clone(),
                    a: s.b.clone(),
                    b: s.a.clone(),
                    verts: s.verts.iter().rev().copied().collect(),
                    length: s.length,
                    dz: -s.dz,
                    bends: s.bends.iter().rev().copied().collect(),
                    valves: s.valves.clone(),
                }
            };
            tree.seg_of.insert(o.id.clone(), o.clone());
            tree.parent.insert(far.clone(), o.id.clone());
            tree.order.push(o.id.clone());
            tree.children.entry(n.clone()).or_default().push(o.id);
            queue.push(far);
        }
    }
    for s in segs {
        if !used.contains(&s.id) {
            tree.unreached.push(s.id.clone());
        }
    }
    tree
}

/// `accumulate(tree, loadAt)`: the sum of the loads at and below each segment's far node.
pub fn accumulate(tree: &Tree, load_at: &BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    let mut sum: BTreeMap<String, f64> = BTreeMap::new();
    for id in tree.order.iter().rev() {
        let Some(s) = tree.seg_of.get(id) else { continue };
        let mut v = load_at.get(&s.b).copied().unwrap_or(0.0);
        for c in tree.children.get(&s.b).into_iter().flatten() {
            v += sum.get(c).copied().unwrap_or(0.0);
        }
        sum.insert(s.id.clone(), v);
    }
    sum
}

/// `pathTo(tree, node)`: the segment ids from the root down to the node.
pub fn path_to(tree: &Tree, node: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut n = node.to_string();
    while let Some(id) = tree.parent.get(&n) {
        out.push(id.clone());
        if let Some(s) = tree.seg_of.get(id) {
            n = s.a.clone();
        } else {
            break;
        }
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lin(run: &str, verts: Vec<[f64; 3]>) -> RunIn {
        RunIn { id: run.into(), verts, valves: Vec::new() }
    }

    #[test]
    fn graph_tree_and_loads_as_the_js() {
        // main line with a branch off it, as in the eg-mep network test
        let runs = vec![lin("M", vec![[0.0, 0.0, 0.0], [10000.0, 0.0, 0.0]]), lin("B", vec![[4000.0, 0.0, 0.0], [4000.0, 3000.0, 0.0]])];
        let points = vec![
            PointIn { key: "src".into(), p: [0.0, 0.0, 0.0] },
            PointIn { key: "branch".into(), p: [4000.0, 0.0, 0.0] },
            PointIn { key: "f1".into(), p: [10000.0, 0.0, 0.0] },
            PointIn { key: "f2".into(), p: [4000.0, 3000.0, 0.0] },
        ];
        let g = graph_from_runs(&runs, &points, 40.0);
        assert_eq!(g.segs.len(), 3);
        let total: f64 = g.segs.iter().map(|s| s.length).sum();
        assert!((total - 13.0).abs() < 1e-9);
        let root = g.node_of.get("src").cloned().unwrap();
        let tree = build_tree(&g.segs, &root);
        assert_eq!(tree.order.len(), 3);
        assert!(tree.cycles.is_empty() && tree.unreached.is_empty());
        let mut loads = BTreeMap::new();
        loads.insert(g.node_of.get("f1").cloned().unwrap(), 6.0);
        loads.insert(g.node_of.get("f2").cloned().unwrap(), 3.0);
        let sum = accumulate(&tree, &loads);
        let seg = |run: &str| g.segs.iter().find(|s| s.run == run).unwrap();
        assert_eq!(sum.get(&seg("M").id), Some(&9.0));
        assert_eq!(sum.get(&seg("B").id), Some(&3.0));
        let path = path_to(&tree, g.node_of.get("f2").unwrap());
        assert_eq!(path.len(), 2);
        assert!(path.contains(&seg("M").id) && path.contains(&seg("B").id));
        // a loop is a cycle; a lone branch is unreached
        let loop_runs = vec![
            lin("L", vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]),
            lin("L2", vec![[1000.0, 0.0, 0.0], [500.0, 1000.0, 0.0]]),
            lin("L3", vec![[500.0, 1000.0, 0.0], [0.0, 0.0, 0.0]]),
        ];
        let gl = graph_from_runs(&loop_runs, &[PointIn { key: "r".into(), p: [0.0, 0.0, 0.0] }], 40.0);
        let tl = build_tree(&gl.segs, &gl.node_of["r"]);
        assert_eq!(tl.cycles.len(), 1);
        let tl2 = build_tree(&gl.segs, &gl.node_of["r"]);
        assert!(tl2.order.len() >= 2);
        let lone = vec![lin("X", vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]])];
        let gl2 = graph_from_runs(&lone, &[], 40.0);
        let tl3 = build_tree(&gl2.segs, "nope");
        assert_eq!(tl3.unreached.len(), 1);
    }
}
