//! A fall on any run (pipe, duct, cable tray) and "Slope again from the outlet" (`app/mep/slope.js`). DOM-free, no
//! model: plain points.
//!
//! A run falls by `slope` (rise per run) along its horizontal length from its FIRST point (`runVertices`); the heights
//! here are the heights of the corners as they are drawn, i.e. with that fall applied.

use std::collections::{HashMap, HashSet};

use crate::mep_drainage::{DrainRun, drain_network};

/// mm: heights closer than this are the same height.
pub const EPS: f64 = 0.5;

fn or0(v: f64) -> f64 {
    if v.is_finite() && v != 0.0 { v } else { 0.0 }
}

fn hyp(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// `horizLen(points)`: the run's horizontal length (mm).
pub fn horiz_len(points: &[[f64; 3]]) -> f64 {
    let mut l = 0.0;
    for i in 1..points.len() {
        l += hyp(points[i], points[i - 1]);
    }
    l
}

/// `vertexHeights(points, slope)`: each corner's height with the fall applied from the first corner.
pub fn vertex_heights(points: &[[f64; 3]], slope: f64) -> Vec<f64> {
    let mut fall = 0.0;
    let mut out: Vec<f64> = Vec::with_capacity(points.len());
    for (i, q) in points.iter().enumerate() {
        if i > 0 {
            fall += or0(slope) * hyp(*q, points[i - 1]);
        }
        out.push(or0(q[2]) - fall);
    }
    out
}

/// `endHeights(points, slope)`: the first and last corners' heights.
pub fn end_heights(points: &[[f64; 3]], slope: f64) -> (f64, f64) {
    let h = vertex_heights(points, slope);
    match (h.first(), h.last()) {
        (Some(a), Some(b)) => (*a, *b),
        _ => (f64::NAN, f64::NAN),
    }
}

/// `slopeOfEnds(points, first, last)`: the slope the two heights leave over the horizontal length — None when the run
/// would rise, or has no horizontal length.
pub fn slope_of_ends(points: &[[f64; 3]], first: f64, last: f64) -> Option<f64> {
    let h = horiz_len(points);
    if !(h > 1e-6) {
        return None;
    }
    let s = (first - last) / h;
    if s < -1e-9 { None } else { Some(crate::js::max(0.0, s)) }
}

/// Height of the corner or place at horizontal distance `at` along the run, with `slope` (for the anchor of a change).
fn height_at_distance(points: &[[f64; 3]], slope: f64, at: f64) -> f64 {
    let h = vertex_heights(points, slope);
    let mut s = 0.0;
    for i in 1..points.len() {
        let l = hyp(points[i], points[i - 1]);
        if at <= s + l + 1e-9 {
            return if l != 0.0 { h[i - 1] + (h[i] - h[i - 1]) * crate::js::max(0.0, at - s) / l } else { h[i] };
        }
        s += l;
    }
    h.last().copied().unwrap_or(f64::NAN)
}

/// `withSlope(points, slope, from, old)`: points whose corner at `from` (`"first"` | `"last"` | `"middle"`) keeps its
/// height — the same shift at every corner.
pub fn with_slope(points: &[[f64; 3]], slope: f64, from: &str, old: f64) -> Vec<[f64; 3]> {
    let h = horiz_len(points);
    let at = match from {
        "last" => h,
        "middle" => h / 2.0,
        _ => 0.0,
    };
    let keep = height_at_distance(points, old, at);
    let now = height_at_distance(points, slope, at);
    let d = keep - now;
    points.iter().map(|q| [q[0], q[1], or0(q[2]) + d]).collect()
}

/// `withEndHeights(points, first, last)`: the points and the slope the two end heights leave over the horizontal length
/// (the run's own risers stay; the first corner carries no fall), or None when the run would rise.
pub fn with_end_heights(points: &[[f64; 3]], first: f64, last: f64) -> Option<(Vec<[f64; 3]>, f64)> {
    let h = horiz_len(points);
    if !(h > 1e-6) {
        return None;
    }
    let p: Vec<[f64; 3]> = points.iter().map(|q| [q[0], q[1], or0(q[2])]).collect();
    let d = first - p[0][2];
    let last_z = p[p.len() - 1][2];
    let s = (last_z + d - last) / h;
    if s < -1e-9 {
        return None;
    }
    Some((p.iter().map(|q| [q[0], q[1], q[2] + d]).collect(), crate::js::max(0.0, s)))
}

/// `heightAlong(points, slope, [x, y])`: the run's height at the point of it nearest in plan.
pub fn height_along(points: &[[f64; 3]], slope: f64, p: [f64; 2]) -> f64 {
    let h = vertex_heights(points, slope);
    let mut best: Option<(f64, f64)> = None;
    for i in 1..points.len() {
        let (a, b) = (points[i - 1], points[i]);
        let l = hyp(a, b);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = if l != 0.0 { crate::js::max(0.0, crate::js::min(1.0, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (l * l))) } else { 0.0 };
        let off = (p[0] - a[0] - dx * t).hypot(p[1] - a[1] - dy * t);
        if best.is_none_or(|(bo, _)| off < bo) {
            best = Some((off, h[i - 1] + (h[i] - h[i - 1]) * t));
        }
    }
    best.map(|(_, z)| z).unwrap_or_else(|| h.first().copied().unwrap_or(f64::NAN))
}

fn plan_of(points: &[[f64; 3]]) -> Vec<[f64; 3]> {
    points.iter().map(|q| [q[0], q[1], 0.0]).collect()
}

/// A run for `reslope`: its definition, its corners, its slope, the code minimum for its size (mm/m, 0 when none) and
/// its OD (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SlopeRun {
    pub guid: String,
    pub points: Vec<[f64; 3]>,
    pub slope: f64,
    pub min: f64,
    pub od: f64,
}

/// A fixture draining into the network: its connector point and size (mm).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SlopeFixture {
    pub p: [f64; 3],
    pub size: f64,
}

/// A ceiling above a run: its height (mm) and what it is (`"floor"` when unnamed).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Ceiling {
    pub z: f64,
    pub what: String,
}

/// A run as resloped: its definition, its new slope and its new corners.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReslopedRun {
    pub guid: String,
    pub slope: f64,
    pub points: Vec<[f64; 3]>,
}

/// Something the resloped run passes that it may not: a fixture it would flood or a ceiling it would cross.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReslopeProblem {
    pub guid: String,
    pub what: String,
    pub need: f64,
    pub have: f64,
}

/// `reslope`'s answer when the outlet is not one run.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReslopeAsk {
    pub outlets: Vec<String>,
}

/// `reslope`'s answer: the resloped runs, which changed, how many runs moved (their end heights changed), how many runs
/// there are and the problems found; `ok` when there are none.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReslopePlan {
    pub ok: bool,
    pub runs: Vec<ReslopedRun>,
    pub changed: Vec<String>,
    pub moved: usize,
    pub count: usize,
    pub problems: Vec<ReslopeProblem>,
}

/// `reslope(...)`'s answer: either `{ ask, outlets }` (the outlet is not one run and none was chosen) or the plan.
#[derive(Debug, Clone, PartialEq)]
pub enum ReslopeResult {
    Ask(ReslopeAsk),
    Plan(ReslopePlan),
}

/// `reslope({ runs, fixtures, outlet, useMin, ceilings })`: every run falls at its own slope (or, with `useMin`, its
/// code minimum) toward the outlet's height: the tree is read from the plan alone, the outlet keeps its last corner's
/// height, and each run hangs from its parent run's height at its down end. Nothing is written: the caller applies
/// `runs`. Problems: a fixture the resloped run passes above (`fixture`), a ceiling (`floor`) its highest corner would
/// pass.
pub fn reslope(
    runs: &[SlopeRun],
    fixtures: &[SlopeFixture],
    outlet: Option<&str>,
    use_min: bool,
    ceilings: &[(String, Ceiling)],
) -> ReslopeResult {
    let by: HashMap<&str, &SlopeRun> = runs.iter().map(|r| (r.guid.as_str(), r)).collect();
    // the tree is read from the plan alone: an end moved by hand is off its main in height, that must not break the walk
    let plan_runs: Vec<DrainRun> =
        runs.iter().map(|r| DrainRun { guid: r.guid.clone(), od: or0(r.od), verts: plan_of(&r.points) }).collect();
    let net = drain_network(&plan_runs, &[]);
    let outlets: Vec<String> =
        runs.iter().filter(|r| net.get(&r.guid).and_then(|n| n.down.as_ref()).is_none()).map(|r| r.guid.clone()).collect();
    let mut root: Option<String> = outlet.filter(|o| by.contains_key(o)).map(str::to_string);
    if root.is_none() {
        if outlets.len() != 1 {
            return ReslopeResult::Ask(ReslopeAsk { outlets });
        }
        root = outlets.first().cloned();
    }
    let Some(root) = root else { return ReslopeResult::Ask(ReslopeAsk { outlets }) };
    let mut out: Vec<(String, ReslopedRun)> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut order: Vec<String> = vec![root.clone()];
    let mut oi = 0usize;
    while oi < order.len() {
        let g = order[oi].clone();
        oi += 1;
        let Some(r) = by.get(g.as_str()) else { continue };
        let n = net.get(&g).cloned();
        seen.insert(g.clone());
        let hd = if g == root {
            end_heights(&r.points, r.slope).1
        } else {
            let parent = n.as_ref().and_then(|x| x.down.as_ref()).and_then(|pg| out.iter().find(|(k, _)| k == pg).map(|(_, q)| q.clone()));
            match parent {
                Some(p) => {
                    let last = r.points.last().copied().unwrap_or([0.0; 3]);
                    height_along(&p.points, p.slope, [last[0], last[1]])
                }
                None => end_heights(&r.points, r.slope).1,
            }
        };
        let min = or0(r.min);
        let s = if use_min { min } else { crate::js::max(or0(r.slope), min) };
        let h = horiz_len(&r.points);
        let slope = if h > 1e-6 { s } else { or0(r.slope) };
        let zl = r.points.last().map_or(0.0, |q| or0(q[2]));
        let d = hd + slope * h - zl;
        let pts: Vec<[f64; 3]> = r.points.iter().map(|q| [q[0], q[1], or0(q[2]) + d]).collect();
        out.push((g.clone(), ReslopedRun { guid: g.clone(), slope, points: pts }));
        if let Some(n) = &n {
            for u in &n.up {
                if !seen.contains(u) && !order.contains(u) {
                    order.push(u.clone());
                }
            }
        }
    }
    // the run's down end of a loop or a run the walk did not reach stays as it is
    let mut problems: Vec<ReslopeProblem> = Vec::new();
    let plan_of_run = |guid: &str| -> Option<ReslopedRun> {
        if let Some((_, q)) = out.iter().find(|(k, _)| k == guid) {
            return Some(q.clone());
        }
        by.get(guid).map(|r| ReslopedRun { guid: r.guid.clone(), slope: r.slope, points: r.points.clone() })
    };
    for f in fixtures {
        let mut best: Option<(&SlopeRun, f64)> = None;
        for r in runs {
            if !out.iter().any(|(g, _)| *g == r.guid) {
                continue;
            }
            let mut dmin = f64::INFINITY;
            for i in 1..r.points.len() {
                let a = r.points[i - 1];
                let b = r.points[i];
                let l2 = (b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]);
                let t = if l2 != 0.0 {
                    crate::js::max(0.0, crate::js::min(1.0, ((f.p[0] - a[0]) * (b[0] - a[0]) + (f.p[1] - a[1]) * (b[1] - a[1])) / l2))
                } else {
                    0.0
                };
                let d = (f.p[0] - a[0] - (b[0] - a[0]) * t).hypot(f.p[1] - a[1] - (b[1] - a[1]) * t);
                dmin = crate::js::min(dmin, d);
            }
            if dmin <= crate::js::max(5.0, crate::js::max(or0(r.od) / 2.0, or0(f.size) / 2.0)) && best.is_none_or(|(_, bd)| dmin < bd) {
                best = Some((r, dmin));
            }
        }
        let Some((r, _)) = best else { continue };
        let Some(q) = plan_of_run(&r.guid) else { continue };
        let z = height_along(&q.points, q.slope, [f.p[0], f.p[1]]);
        let have = or0(f.p[2]);
        if z > have + EPS {
            problems.push(ReslopeProblem {
                guid: r.guid.clone(),
                what: "fixture".into(),
                need: crate::js::round(z * 10.0) / 10.0,
                have: crate::js::round(have * 10.0) / 10.0,
            });
        }
    }
    for (g, c) in ceilings {
        let Some((_, q)) = out.iter().find(|(k, _)| k == g) else { continue };
        let top = vertex_heights(&q.points, q.slope).into_iter().fold(f64::NEG_INFINITY, |a, b| crate::js::max(a, b));
        if top > c.z + EPS {
            problems.push(ReslopeProblem {
                guid: g.clone(),
                what: if c.what.is_empty() { "floor".into() } else { c.what.clone() },
                need: crate::js::round(top * 10.0) / 10.0,
                have: crate::js::round(c.z * 10.0) / 10.0,
            });
        }
    }
    let result: Vec<ReslopedRun> = out.iter().map(|(_, q)| q.clone()).collect();
    let changed: Vec<ReslopedRun> = result
        .iter()
        .filter(|q| {
            let Some(r) = by.get(q.guid.as_str()) else { return false };
            (q.slope - or0(r.slope)).abs() > 1e-9
                || q.points.iter().enumerate().any(|(i, p)| (p[2] - or0(r.points.get(i).map_or(0.0, |x| x[2]))).abs() > EPS)
        })
        .cloned()
        .collect();
    let moved = changed
        .iter()
        .filter(|q| {
            let Some(r) = by.get(q.guid.as_str()) else { return false };
            let a = end_heights(&r.points, r.slope);
            let b = end_heights(&q.points, q.slope);
            (a.0 - b.0).abs() > EPS || (a.1 - b.1).abs() > EPS
        })
        .count();
    ReslopeResult::Plan(ReslopePlan {
        ok: problems.is_empty(),
        runs: result,
        changed: changed.iter().map(|q| q.guid.clone()).collect(),
        moved,
        count: out.len(),
        problems,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    fn pts(list: &[[f64; 3]]) -> Vec<[f64; 3]> {
        list.to_vec()
    }

    #[test]
    fn slope_heights_slopes_and_reslope_as_the_js() {
        let p = pts(&[[0.0, 0.0, 100.0], [3000.0, 0.0, 50.0], [3000.0, 4000.0, 0.0]]);
        close(horiz_len(&p), 7000.0);
        let h = vertex_heights(&p, 0.02);
        close(h[0], 100.0);
        close(h[1], -10.0);
        close(h[2], -140.0);
        let (first, last) = end_heights(&p, 0.02);
        close(first, 100.0);
        close(last, -140.0);
        let two = pts(&[[0.0, 0.0, 100.0], [3000.0, 0.0, 50.0]]);
        close(slope_of_ends(&two, 100.0, 50.0).unwrap(), 50.0 / 3000.0);
        assert_eq!(slope_of_ends(&two, 50.0, 100.0), None); // would rise
        assert_eq!(slope_of_ends(&pts(&[[0.0, 0.0, 0.0]]), 10.0, 0.0), None); // no horizontal length
        // withSlope keeps the anchor corner: anchored at the first it shifts nothing (the first corner is the same
        // height under either fall); anchored at the last it lifts the points by what the fall gave up there
        let w = with_slope(&two, 0.01, "first", 0.02);
        close(w[0][2], 100.0);
        close(w[1][2], 50.0);
        let w = with_slope(&two, 0.01, "last", 0.02);
        close(w[0][2], 70.0);
        close(w[1][2], 20.0);
        // withEndHeights: the shift moves both corners, the fall is what the ends leave over
        let (q, s) = with_end_heights(&two, 100.0, 50.0).unwrap();
        close(s, 0.0);
        close(q[0][2], 100.0);
        close(q[1][2], 50.0);
        let (q, s) = with_end_heights(&two, 90.0, 40.0).unwrap();
        close(s, 0.0);
        close(q[0][2], 90.0);
        close(q[1][2], 40.0);
        assert!(with_end_heights(&pts(&[[0.0, 0.0, 0.0], [3000.0, 0.0, 0.0]]), 10.0, 100.0).is_none());
        close(height_along(&two, 0.02, [1500.0, 100.0]), 45.0);

        // reslope: one run, no outlet chosen: its last corner keeps its height and the run falls to it
        let run = SlopeRun { guid: "A".into(), points: pts(&[[0.0, 0.0, 1000.0], [3000.0, 0.0, 1000.0]]), slope: 0.0, min: 0.01, od: 40.0 };
        let ReslopeResult::Plan(plan) = reslope(&[run.clone()], &[], None, false, &[]) else { panic!("not ask") };
        assert!(plan.ok);
        assert_eq!(plan.count, 1);
        assert_eq!(plan.changed, vec!["A".to_string()]);
        assert_eq!(plan.moved, 1);
        close(plan.runs[0].slope, 0.01);
        // the points are base heights: the fall is what slope draws, so both corners rise by d = Hd + slope*H - zl
        close(plan.runs[0].points[0][2], 1030.0);
        close(plan.runs[0].points[1][2], 1030.0);
        let (hf, hl) = end_heights(&plan.runs[0].points, plan.runs[0].slope);
        close(hf, 1030.0);
        close(hl, 1000.0);
        assert!(plan.problems.is_empty());
        // a fixture the resloped run would pass above and a ceiling its highest corner would cross are problems
        let f = SlopeFixture { p: [1500.0, 0.0, 1010.0], size: 50.0 };
        let ReslopeResult::Plan(plan) = reslope(&[run.clone()], &[f], None, false, &[]) else { panic!("not ask") };
        assert!(!plan.ok);
        assert_eq!(plan.problems.len(), 1);
        assert_eq!((plan.problems[0].guid.as_str(), plan.problems[0].what.as_str()), ("A", "fixture"));
        close(plan.problems[0].need, 1015.0);
        close(plan.problems[0].have, 1010.0);
        let c = vec![("A".to_string(), Ceiling { z: 1025.0, what: String::new() })];
        let ReslopeResult::Plan(plan) = reslope(&[run.clone()], &[], None, false, &c) else { panic!("not ask") };
        assert!(!plan.ok);
        assert_eq!((plan.problems[0].what.as_str(), plan.problems[0].need, plan.problems[0].have), ("floor", 1030.0, 1025.0));
        // a fixture under the run is no problem; useMin takes the code minimum even when the run falls faster
        let f = SlopeFixture { p: [1500.0, 0.0, 1020.0], size: 50.0 };
        let steep = SlopeRun { slope: 0.02, ..run.clone() };
        let ReslopeResult::Plan(plan) = reslope(&[steep.clone()], &[f], None, true, &[]) else { panic!("not ask") };
        assert!(plan.ok);
        close(plan.runs[0].slope, 0.01);
        // two runs: A flows into B; the outlet is B; A hangs from B's height at its down end
        let a = SlopeRun { guid: "A".into(), points: pts(&[[0.0, 0.0, 1000.0], [1000.0, 0.0, 1000.0]]), slope: 0.0, min: 0.01, od: 40.0 };
        let b =
            SlopeRun { guid: "B".into(), points: pts(&[[1000.0, 0.0, 1000.0], [1000.0, 1000.0, 1000.0]]), slope: 0.0, min: 0.01, od: 50.0 };
        let ReslopeResult::Plan(plan) = reslope(&[a.clone(), b.clone()], &[], None, false, &[]) else { panic!("not ask") };
        assert!(plan.ok);
        assert_eq!(plan.count, 2);
        let by = |g: &str| plan.runs.iter().find(|q| q.guid == g).unwrap().clone();
        close(by("B").points[0][2], 1010.0);
        close(by("B").points[1][2], 1010.0);
        close(by("A").points[0][2], 1020.0);
        close(by("A").points[1][2], 1020.0);
        let (bf, bl) = end_heights(&by("B").points, by("B").slope);
        close((bf, bl).0, 1010.0);
        close((bf, bl).1, 1000.0);
        let (af, al) = end_heights(&by("A").points, by("A").slope);
        close(af, 1020.0);
        close(al, 1010.0);
        assert_eq!(plan.moved, 2);
        // two unrelated runs and no outlet chosen: the outlets are asked for
        let c2 = SlopeRun { guid: "C".into(), points: pts(&[[5000.0, 0.0, 0.0], [6000.0, 0.0, 0.0]]), slope: 0.0, min: 0.01, od: 40.0 };
        match reslope(&[a.clone(), c2.clone()], &[], None, false, &[]) {
            ReslopeResult::Ask(ask) => assert_eq!(ask.outlets.len(), 2),
            ReslopeResult::Plan(_) => panic!("expected ask"),
        }
        // choosing the outlet works even with several
        let ReslopeResult::Plan(plan) = reslope(&[a.clone(), c2], &[], Some("C"), false, &[]) else { panic!("not ask") };
        assert_eq!(plan.count, 1);
        assert_eq!(plan.changed, vec!["C".to_string()]);
    }
}
