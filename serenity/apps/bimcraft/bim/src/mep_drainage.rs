//! Sanitary drains sized by the fixture units they carry (`app/mep/drainage.js`).
//!
//! Tables (fixture units a horizontal drain carries, by its size):
//!   NBR 8160 (Brazil, UHC, DN in mm): branches DN 40: 3, 50: 6, 75: 20, 100: 160; building drains and collectors by
//!     slope 0.5 / 1 / 2 / 4 %: DN 100: — / 180 / 216 / 250, DN 150: — / 700 / 840 / 1000, DN 200: 1400 / 1600 / 1920
//!     / 2300.
//!   International Plumbing Code 2021 (DFU, inches): horizontal branches 1-1/2: 3, 2: 6, 2-1/2: 12, 3: 20, 4: 160, 5: 360,
//!     6: 620, 8: 1400, 10: 2500, 12: 3900; building drains by slope 1/16 / 1/8 / 1/4 / 1/2 in. per foot (2: — / — / 21 /
//!     26 … 4: — / 180 / 216 / 250 … 8: 1400 / 1600 / 1920 / 2300).
//!   A size a branch table does not list is looked up in the building-drain table at the run's slope (and the other way
//!   round).

use std::collections::{HashMap, HashSet};

use cc_io_ifc::model::Id;

/// NBR 8160: the building drain's smallest DN.
pub const MAIN_MIN_DN: f64 = 100.0;

const NBR_BRANCH: &[(f64, f64)] = &[(40.0, 3.0), (50.0, 6.0), (75.0, 20.0), (100.0, 160.0)];
const NBR_MAIN_SLOPES: [f64; 4] = [0.005, 0.01, 0.02, 0.04];
const NBR_MAIN: &[(f64, [f64; 4])] =
    &[(100.0, [0.0, 180.0, 216.0, 250.0]), (150.0, [0.0, 700.0, 840.0, 1000.0]), (200.0, [1400.0, 1600.0, 1920.0, 2300.0])];
const IPC_BRANCH: &[(f64, f64)] = &[
    (1.5, 3.0),
    (2.0, 6.0),
    (2.5, 12.0),
    (3.0, 20.0),
    (4.0, 160.0),
    (5.0, 360.0),
    (6.0, 620.0),
    (8.0, 1400.0),
    (10.0, 2500.0),
    (12.0, 3900.0),
];
const IPC_MAIN_SLOPES: [f64; 4] = [1.0 / 16.0 / 12.0, 1.0 / 8.0 / 12.0, 1.0 / 4.0 / 12.0, 1.0 / 2.0 / 12.0];
const IPC_MAIN: &[(f64, [f64; 4])] = &[
    (1.25, [0.0, 0.0, 1.0, 1.0]),
    (1.5, [0.0, 0.0, 3.0, 3.0]),
    (2.0, [0.0, 0.0, 21.0, 26.0]),
    (2.5, [0.0, 0.0, 24.0, 31.0]),
    (3.0, [0.0, 36.0, 42.0, 50.0]),
    (4.0, [0.0, 180.0, 216.0, 250.0]),
    (5.0, [0.0, 390.0, 480.0, 575.0]),
    (6.0, [0.0, 700.0, 840.0, 1000.0]),
    (8.0, [1400.0, 1600.0, 1920.0, 2300.0]),
    (10.0, [2500.0, 2900.0, 3500.0, 4200.0]),
    (12.0, [3900.0, 4600.0, 5600.0, 6700.0]),
];

fn table_of(std: &str) -> Option<(&'static [(f64, f64)], &'static [(f64, [f64; 4])], [f64; 4])> {
    if std == "br" {
        Some((NBR_BRANCH, NBR_MAIN, NBR_MAIN_SLOPES))
    } else if std == "us" {
        Some((IPC_BRANCH, IPC_MAIN, IPC_MAIN_SLOPES))
    } else {
        None
    }
}

fn units_in(list: &[(f64, f64)], nominal: f64) -> f64 {
    list.iter().find(|(k, _)| *k == nominal).map_or(0.0, |(_, v)| *v)
}

/// `capacity(std, nominal, slope, role)`: the fixture units a size carries — a branch from the branch table (else the
/// building-drain table), a building drain the other way round; 0 when the size does not carry any at that slope.
pub fn capacity(std: &str, nominal: f64, slope: f64, role: &str) -> f64 {
    let Some((branch, main, slopes)) = table_of(std) else { return 0.0 };
    let mut col: i64 = -1;
    for (i, s) in slopes.iter().enumerate() {
        if slope + 1e-9 >= *s {
            col = i as i64;
        }
    }
    let main_u = if col >= 0 { main.iter().find(|(k, _)| *k == nominal).map_or(0.0, |(_, v)| v[col as usize]) } else { 0.0 };
    let branch_u = units_in(branch, nominal);
    if role == "main" {
        if main_u != 0.0 { main_u } else { branch_u }
    } else if branch_u != 0.0 {
        branch_u
    } else {
        main_u
    }
}

/// `smallestSize(std, sizes, units, { slope, role, floor })`: the index of the first of `sizes` (key, nominal; smallest
/// first) that carries `units` and is at least `floor`, or None.
pub fn smallest_size(std: &str, sizes: &[(String, f64)], units: f64, slope: f64, role: &str, floor: f64) -> Option<usize> {
    for (i, (_, nominal)) in sizes.iter().enumerate() {
        if nominal + 1e-9 >= floor && capacity(std, *nominal, slope, role) >= units {
            return Some(i);
        }
    }
    None
}

/// A run as the drain network reads it: its GlobalId, its corners in world mm (first point upstream) and its OD (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainRun {
    pub guid: String,
    pub verts: Vec<[f64; 3]>,
    pub od: f64,
}

/// A fixture's drain connector in world mm: its port id, its place, its connector size (mm) and its kind
/// (`mep/fixtures.js`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainFixture {
    pub id: Id,
    pub p: [f64; 3],
    pub size: f64,
    pub kind: String,
}

/// A run's place in the drain tree: its own and downstream totals, the runs flowing into it, the run it flows into, and
/// the fixtures that drain into it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainNode {
    pub uhc: f64,
    pub dfu: f64,
    pub min_dn: f64,
    pub min_in: f64,
    pub up: Vec<String>,
    pub down: Option<String>,
    pub fixtures: Vec<Id>,
}

/// `drainNetwork(runs, fixtures)`'s Map: the nodes by GlobalId, in run order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DrainNet {
    pub order: Vec<String>,
    pub nodes: HashMap<String, DrainNode>,
}

impl DrainNet {
    pub fn get(&self, guid: &str) -> Option<&DrainNode> {
        self.nodes.get(guid)
    }
    pub fn keys(&self) -> &[String] {
        &self.order
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Distance from p to a polyline.
fn off_line(verts: &[[f64; 3]], p: [f64; 3]) -> f64 {
    let mut best = f64::INFINITY;
    for i in 0..verts.len().saturating_sub(1) {
        let a = verts[i];
        let d = sub(verts[i + 1], a);
        let l2 = dot(d, d);
        let t = if l2 != 0.0 { crate::js::max(0.0, crate::js::min(1.0, dot(sub(p, a), d) / l2)) } else { 0.0 };
        best = crate::js::min(best, (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t).hypot(p[2] - a[2] - d[2] * t));
    }
    best
}

fn total(
    g: &str,
    net: &mut DrainNet,
    own: &HashMap<String, Vec<usize>>,
    fixtures: &[DrainFixture],
    done: &mut HashSet<String>,
    busy: &mut HashSet<String>,
) -> DrainNode {
    let none = DrainNode::default();
    if busy.contains(g) {
        return none; // back round a loop: already being counted
    }
    if done.contains(g) {
        return net.nodes.get(g).cloned().unwrap_or(none);
    }
    let mut n = net.nodes.remove(g).unwrap_or_default();
    busy.insert(g.to_string());
    for fi in own.get(g).cloned().unwrap_or_default() {
        let f = &fixtures[fi];
        let Some(k) = crate::mep_fixtures::fixture_of(&f.kind) else { continue };
        n.uhc += k.uhc;
        n.dfu += k.dfu;
        n.min_dn = crate::js::max(n.min_dn, k.dn_min);
        n.min_in = crate::js::max(n.min_in, k.trap_in);
        n.fixtures.push(f.id);
    }
    for u in n.up.clone() {
        let m = total(&u, net, own, fixtures, done, busy);
        n.uhc += m.uhc;
        n.dfu += m.dfu;
        n.min_dn = crate::js::max(n.min_dn, m.min_dn);
        n.min_in = crate::js::max(n.min_in, m.min_in);
    }
    busy.remove(g);
    done.insert(g.to_string());
    net.nodes.insert(g.to_string(), n.clone());
    n
}

/// `drainNetwork(runs, fixtures)`: where each run flows (the other run its last point lies on, the nearest), which
/// fixtures drain into which run (the run passing through their connector), and each run's fixture units, smallest
/// sizes and the fixtures it carries — its own and everything flowing into it (a loop is counted once).
pub fn drain_network(runs: &[DrainRun], fixtures: &[DrainFixture]) -> DrainNet {
    let tol = |r: &DrainRun| crate::js::max(5.0, r.od / 2.0);
    let mut net = DrainNet::default();
    for r in runs {
        if !net.nodes.contains_key(&r.guid) {
            net.order.push(r.guid.clone());
        }
        net.nodes.insert(r.guid.clone(), DrainNode::default());
    }
    // where each run flows: the other run its last point lies on (the nearest)
    for (i, r) in runs.iter().enumerate() {
        let Some(end) = r.verts.last().copied() else { continue };
        let mut best: Option<(usize, f64)> = None;
        for (j, o) in runs.iter().enumerate() {
            if i == j {
                continue;
            }
            let d = off_line(&o.verts, end);
            if d <= crate::js::max(tol(r), tol(o)) && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((j, d));
            }
        }
        if let Some((j, _)) = best {
            let o = &runs[j];
            if let Some(n) = net.nodes.get_mut(&r.guid) {
                n.down = Some(o.guid.clone());
            }
            if let Some(n) = net.nodes.get_mut(&o.guid) {
                n.up.push(r.guid.clone());
            }
        }
    }
    // each fixture drains into the run passing through its connector
    let mut own: HashMap<String, Vec<usize>> = HashMap::new();
    for (fi, f) in fixtures.iter().enumerate() {
        if crate::mep_fixtures::fixture_of(&f.kind).is_none() {
            continue;
        }
        let mut best: Option<(usize, f64)> = None;
        for (j, r) in runs.iter().enumerate() {
            let d = off_line(&r.verts, f.p);
            if d <= crate::js::max(tol(r), f.size / 2.0) && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((j, d));
            }
        }
        if let Some((j, _)) = best {
            own.entry(runs[j].guid.clone()).or_default().push(fi);
        }
    }
    // totals: a run's own fixtures and everything flowing into it
    let mut done: HashSet<String> = HashSet::new();
    let mut busy: HashSet<String> = HashSet::new();
    for r in runs {
        total(&r.guid, &mut net, &own, fixtures, &mut done, &mut busy);
    }
    net
}

/// `upstreamFirst(net)`: the runs' GlobalIds, each after the runs flowing into it.
pub fn upstream_first(net: &DrainNet) -> Vec<String> {
    fn visit(g: &str, net: &DrainNet, order: &mut Vec<String>, seen: &mut HashSet<String>) {
        if seen.contains(g) {
            return;
        }
        seen.insert(g.to_string());
        if let Some(n) = net.get(g) {
            for u in &n.up {
                visit(u, net, order, seen);
            }
        }
        order.push(g.to_string());
    }
    let mut order: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for g in net.keys() {
        visit(g, net, &mut order, &mut seen);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} vs {b}");
    }

    #[test]
    fn drain_capacity_sizes_and_network_as_the_js() {
        // NBR 8160 branches and building drains by slope
        close(capacity("br", 100.0, 0.0, "branch"), 160.0);
        close(capacity("br", 100.0, 0.0, "main"), 160.0); // no slope column: the branch table answers
        close(capacity("br", 100.0, 0.005, "main"), 160.0); // slope 0.5 %: DN 100 carries none as a building drain
        close(capacity("br", 100.0, 0.01, "main"), 180.0);
        close(capacity("br", 100.0, 0.04, "main"), 250.0);
        close(capacity("br", 150.0, 0.02, "main"), 840.0);
        close(capacity("br", 150.0, 0.02, "branch"), 840.0); // unlisted branch: the building-drain table
        close(capacity("br", 300.0, 0.02, "main"), 0.0);
        // IPC 2021
        close(capacity("us", 4.0, 0.0, "branch"), 160.0);
        close(capacity("us", 10.0, 0.0, "branch"), 2500.0);
        close(capacity("us", 3.0, 0.25 / 12.0, "main"), 42.0);
        close(capacity("us", 3.0, 1.0 / 16.0 / 12.0, "main"), 20.0); // main table has none there: the branch table
        close(capacity("us", 2.0, 0.125 / 12.0, "main"), 6.0); // the main table has none there: the branch table
        close(capacity("us", 2.0, 0.25 / 12.0, "main"), 21.0);
        close(capacity("zz", 100.0, 0.02, "main"), 0.0);

        // smallestSize: metric DN sizes sized by the units they carry and the floor
        let br = [("40", 40.0), ("50", 50.0), ("75", 75.0), ("100", 100.0), ("150", 150.0), ("200", 200.0)];
        let sizes: Vec<(String, f64)> = br.iter().map(|(k, n)| (k.to_string(), *n)).collect();
        assert_eq!(smallest_size("br", &sizes, 10.0, 0.02, "branch", 0.0), Some(2)); // DN 75 carries 20
        assert_eq!(smallest_size("br", &sizes, 10.0, 0.02, "branch", 100.0), Some(3)); // never under the floor
        assert_eq!(smallest_size("br", &sizes, 250.0, 0.02, "main", 100.0), Some(4)); // DN 100: 216 < 250, DN 150: 840
        assert_eq!(smallest_size("br", &sizes, 9999.0, 0.02, "main", 0.0), None);

        // drainNetwork: A flows into B, fixtures drain into the run through their connectors
        let a = DrainRun { guid: "A".into(), verts: vec![[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]], od: 40.0 };
        let b = DrainRun { guid: "B".into(), verts: vec![[1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]], od: 50.0 };
        let fixtures = vec![
            DrainFixture { id: 11.0, p: [500.0, 0.0, 0.0], size: 100.0, kind: "wc".into() },
            DrainFixture { id: 12.0, p: [1000.0, 500.0, 0.0], size: 50.0, kind: "lav".into() },
            DrainFixture { id: 13.0, p: [1000.0, 800.0, 0.0], size: 50.0, kind: "zzz".into() }, // unknown kind: ignored
        ];
        let net = drain_network(&[a.clone(), b.clone()], &fixtures);
        let na = net.get("A").unwrap();
        let nb = net.get("B").unwrap();
        assert_eq!(na.down.as_deref(), Some("B"));
        assert_eq!(nb.up, vec!["A"]);
        assert!(nb.down.is_none());
        assert_eq!(na.fixtures, vec![11.0]);
        assert_eq!(na.up, Vec::<String>::new());
        close(na.uhc, 6.0);
        close(na.dfu, 3.0);
        close(na.min_dn, 100.0);
        close(na.min_in, 3.0);
        assert_eq!(nb.fixtures, vec![12.0]);
        close(nb.uhc, 7.0); // the lav (1) plus the wc flowing in (6)
        close(nb.dfu, 4.0);
        close(nb.min_dn, 100.0);
        close(nb.min_in, 3.0);
        assert_eq!(upstream_first(&net), vec!["A".to_string(), "B".to_string()]);
    }
}
