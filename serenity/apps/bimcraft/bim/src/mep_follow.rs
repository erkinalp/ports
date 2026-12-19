//! mep/follow.js — what a run does when equipment moves (FX.813): the run's own corners stretch, a branch standing on a
//! stretched leg goes with it, a main in pieces carries the move on, a far fixed end stays and gets a two-corner jog when
//! the stretch left it off its last leg, and a run nothing else joins just moves the end. Nothing is guessed when it cannot
//! be done (a reversed leg, a too-short jog): None, and the caller moves the ends only.

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments,
    clippy::collapsible_if,
    clippy::cast_possible_wrap,
    clippy::type_complexity
)]

use std::collections::{BTreeSet, HashMap, HashSet};

pub const JOG_MIN: f64 = 600.0;
const FRAC: [f64; 12] = [0.5, 0.6, 0.65, 0.7, 0.4, 0.3, 0.75, 0.8, 0.2, 0.55, 0.67, 0.62];

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: [f64; 3], k: f64) -> [f64; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn vlen(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = vlen(a);
    let l = if l == 0.0 { 1.0 } else { l };
    mul(a, 1.0 / l)
}
fn near0(a: [f64; 3], e: f64) -> bool {
    vlen(a) < e
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowRun {
    pub guid: String,
    pub kind: String,
    pub points: Vec<[f64; 3]>,
    /// ends[k] true = fixed to a port (the JS `ends[k]` truthy)
    pub ends: [bool; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowMove {
    pub run: String,
    pub end: usize,
    pub to: [f64; 3],
}

#[derive(Debug, Clone, Copy)]
struct Leg {
    u: [f64; 3],
    l: f64,
    start: [f64; 3],
    along: f64,
    side: [f64; 3],
}

fn end_idx(run: &FollowRun, k: usize) -> usize {
    if k == 0 { 0 } else { run.points.len().saturating_sub(1) }
}

struct Ctx {
    orig: HashMap<String, Vec<[f64; 3]>>,
    by_guid: HashMap<String, usize>,
    touched: BTreeSet<String>,
    done: HashSet<String>,
    tries: HashMap<String, usize>,
    parent: HashMap<String, String>,
    fail: bool,
    skew: bool,
    tol: f64,
    margin: f64,
}

impl Ctx {
    fn plan_of(&self, guid: &str, far_fixed: bool) -> Option<(usize, f64)> {
        let try_no = self.tries.get(guid).copied().unwrap_or(0);
        let i_opt = if far_fixed {
            Some(try_no % FRAC.len())
        } else if try_no > 0 {
            Some((try_no - 1) % FRAC.len())
        } else {
            None
        };
        i_opt.map(|i| (i / FRAC.len(), FRAC[i % FRAC.len()]))
    }

    fn stretch(&mut self, runs: &mut [FollowRun], idx: usize, e: usize, d: [f64; 3]) {
        if self.fail || near0(d, 0.05) {
            return;
        }
        let guid = runs[idx].guid.clone();
        if self.done.contains(&guid) {
            self.fail = true;
            return;
        }
        self.done.insert(guid.clone());
        self.touched.insert(guid.clone());
        let Some(orig_pts) = self.orig.get(&guid).cloned() else {
            self.fail = true;
            return;
        };
        let from_start = e == 0;
        let q_owned: Vec<[f64; 3]> = if from_start { orig_pts.clone() } else { orig_pts.iter().rev().copied().collect() };
        let q: &[[f64; 3]] = &q_owned;
        let n = q.len();
        if n < 2 {
            self.fail = true;
            return;
        }
        let far_fixed = runs[idx].ends[if from_start { 1 } else { 0 }];
        let plan = self.plan_of(&guid, far_fixed);
        let kind = runs[idx].kind.clone();
        let tol = self.tol;
        let margin = self.margin;
        let joined = |orig: &HashMap<String, Vec<[f64; 3]>>, runs: &[FollowRun], qi: [f64; 3]| -> bool {
            runs.iter().enumerate().any(|(oi, o)| {
                if oi == idx || o.kind != kind {
                    return false;
                }
                let op = orig.get(&o.guid).map(Vec::as_slice).unwrap_or(&[]);
                if op.is_empty() {
                    return false;
                }
                [0usize, 1].iter().any(|&k| !o.ends[k] && vlen(sub(op[end_idx(o, k)], qi)) <= tol + 1e-6)
            })
        };
        let on_run = |orig: &HashMap<String, Vec<[f64; 3]>>, runs: &[FollowRun]| -> bool {
            runs.iter().enumerate().any(|(oi, o)| {
                if oi == idx || o.kind != kind {
                    return false;
                }
                let op = orig.get(&o.guid).map(Vec::as_slice).unwrap_or(&[]);
                if op.is_empty() {
                    return false;
                }
                [0usize, 1].iter().any(|&k| {
                    if o.ends[k] {
                        return false;
                    }
                    let qq = op[end_idx(o, k)];
                    let mut hit = false;
                    for j in 0..n.saturating_sub(1) {
                        let a = q[j];
                        let edge = sub(q[j + 1], a);
                        let ll = vlen(edge);
                        if ll <= 0.0 {
                            continue;
                        }
                        let u = unit(edge);
                        let s = dot(sub(qq, a), u);
                        if s > 1.0 && s < ll - 1.0 && vlen(sub(qq, add(a, mul(u, s)))) <= tol + 1e-6 {
                            hit = true;
                        }
                    }
                    hit || vlen(sub(qq, q[n - 1])) <= tol + 1e-6
                })
            })
        };
        if !far_fixed && !on_run(&self.orig, runs) && !joined(&self.orig, runs, q[n - 1]) {
            let mut m: Vec<[f64; 3]> = q.to_vec();
            m[0] = add(q[0], d);
            if !from_start {
                m.reverse();
            }
            runs[idx].points = m;
            return;
        }
        let mut legs: Vec<Leg> = Vec::new();
        let mut cur = d;
        for j in 0..n.saturating_sub(1) {
            let v = sub(q[j + 1], q[j]);
            let ll = vlen(v);
            if ll < 1e-6 {
                self.fail = true;
                return;
            }
            let u = mul(v, 1.0 / ll);
            let along = dot(cur, u);
            let side = sub(cur, mul(u, along));
            legs.push(Leg { u, l: ll, start: cur, along, side });
            cur = side;
        }
        let mut jog: isize = -1;
        let mut best = 0.0;
        let mut frac_used = 0.0;
        if let Some((rank, frac)) = plan
            && !self.skew
        {
            let mut cands: Vec<(usize, f64)> = Vec::new();
            for (j, l) in legs.iter().enumerate() {
                if !near0(sub(l.start, mul(l.u, l.along)), 0.5) {
                    cands.push((j, l.l - l.along));
                }
            }
            cands.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| b.0.cmp(&a.0)));
            if !cands.is_empty() {
                let c = cands[rank.min(cands.len() - 1)];
                jog = c.0 as isize;
                best = c.1;
                frac_used = frac;
            }
            if jog >= 0 && best < JOG_MIN {
                if far_fixed {
                    self.fail = true;
                    return;
                }
                jog = -1;
            }
            if far_fixed && jog < 0 && legs[n - 2].l - dot(legs[n - 2].start, legs[n - 2].u) < 1.0 {
                self.fail = true;
                return;
            }
        }
        let mut nn: Vec<[f64; 3]> = vec![add(q[0], d)];
        let last = if jog >= 0 { jog } else { n as isize - 2 };
        let mut j: isize = 0;
        while j <= last && !self.fail {
            let l = legs[j as usize];
            let jog_here = j == jog;
            let lat = if jog_here { sub(l.start, mul(l.u, l.along)) } else { l.side };
            let mid = if jog_here { (l.l - l.along) * frac_used } else { 0.0 };
            if !near0(lat, 0.05) {
                let mut oi = 0usize;
                while oi < runs.len() && !self.fail {
                    if oi == idx || runs[oi].kind != kind {
                        oi += 1;
                        continue;
                    }
                    let og = runs[oi].guid.clone();
                    if self.done.contains(&og) {
                        oi += 1;
                        continue;
                    }
                    let Some(op) = self.orig.get(&og).cloned() else {
                        oi += 1;
                        continue;
                    };
                    let mut k = 0usize;
                    while k < 2 && !self.fail {
                        if runs[oi].ends[k] {
                            k += 1;
                            continue;
                        }
                        let qk = op[end_idx(&runs[oi], k)];
                        let s = dot(sub(qk, q[j as usize]), l.u);
                        let on_leg = s > 1.0 && s < l.l - 1.0 && vlen(sub(qk, add(q[j as usize], mul(l.u, s)))) <= tol + 1e-6;
                        if !on_leg {
                            k += 1;
                            continue;
                        }
                        if s < l.along + margin {
                            self.fail = true;
                            break;
                        }
                        if jog_here {
                            if (s - (l.along + mid)).abs() < margin {
                                self.fail = true;
                                break;
                            }
                            if s > l.along + mid {
                                k += 1;
                                continue;
                            }
                        }
                        self.parent.insert(og.clone(), guid.clone());
                        let ee = end_idx(&runs[oi], k);
                        self.stretch(runs, oi, ee, lat);
                        if self.fail {
                            break;
                        }
                        k += 1;
                    }
                    oi += 1;
                }
                if self.fail {
                    break;
                }
            }
            if jog_here {
                let v1 = add(nn[j as usize], mul(l.u, mid));
                nn.push(v1);
                nn.push(sub(v1, lat));
                for qq in q.iter().skip(j as usize + 1) {
                    nn.push(*qq);
                }
            } else {
                nn.push(add(q[j as usize + 1], l.side));
            }
            j += 1;
        }
        if self.fail {
            return;
        }
        if !far_fixed && jog < 0 {
            let side = legs[n - 2].side;
            let mut oi = 0usize;
            while oi < runs.len() && !self.fail {
                if oi == idx || runs[oi].kind != kind || self.done.contains(&runs[oi].guid) {
                    oi += 1;
                    continue;
                }
                let og = runs[oi].guid.clone();
                let Some(op) = self.orig.get(&og).cloned() else {
                    oi += 1;
                    continue;
                };
                let mut k = 0usize;
                while k < 2 && !self.fail {
                    if !runs[oi].ends[k] && vlen(sub(op[end_idx(&runs[oi], k)], q[n - 1])) <= tol {
                        self.parent.insert(og.clone(), guid.clone());
                        let ee = end_idx(&runs[oi], k);
                        self.stretch(runs, oi, ee, side);
                        if self.fail {
                            break;
                        }
                    }
                    k += 1;
                }
                oi += 1;
            }
        } else if far_fixed && jog < 0 {
            if let Some(lastp) = nn.last_mut() {
                *lastp = q[n - 1];
            }
        }
        if self.fail {
            return;
        }
        let m: Vec<[f64; 3]> =
            nn.iter().enumerate().filter(|(i, qq)| *i == 0 || vlen(sub(**qq, nn[*i - 1])) > 0.5).map(|(_, qq)| *qq).collect();
        if m.len() < 2 {
            self.fail = true;
            return;
        }
        runs[idx].points = if from_start { m } else { m.into_iter().rev().collect() };
    }
}

/// `follow(runs, moves, opts)`: edits the runs' points in place, returns the changed run guids, or None when the move cannot
/// keep the network square and joined (the caller moves the ends only).
pub fn follow(
    runs: &mut [FollowRun],
    moves: &[FollowMove],
    tol: f64,
    margin: f64,
    mut check: Option<&mut dyn FnMut(&[FollowRun]) -> Option<String>>,
) -> Option<BTreeSet<String>> {
    let orig: HashMap<String, Vec<[f64; 3]>> = runs.iter().map(|r| (r.guid.clone(), r.points.clone())).collect();
    let snapshot = orig.clone();
    let by_guid: HashMap<String, usize> = runs.iter().enumerate().map(|(i, r)| (r.guid.clone(), i)).collect();
    let mut ctx = Ctx {
        orig,
        by_guid,
        touched: BTreeSet::new(),
        done: HashSet::new(),
        tries: HashMap::new(),
        parent: HashMap::new(),
        fail: false,
        skew: false,
        tol,
        margin,
    };
    let restore = |runs: &mut [FollowRun], snap: &HashMap<String, Vec<[f64; 3]>>| {
        for r in runs.iter_mut() {
            if let Some(p) = snap.get(&r.guid) {
                r.points = p.clone();
            }
        }
    };
    for sk in [false, true] {
        ctx.skew = sk;
        ctx.tries.clear();
        for _ in 0..80 {
            restore(runs, &snapshot);
            ctx.touched.clear();
            ctx.done.clear();
            ctx.fail = false;
            let mut ok = true;
            for m in moves {
                let Some(&idx) = ctx.by_guid.get(&m.run) else {
                    ok = false;
                    break;
                };
                let Some(op) = ctx.orig.get(&m.run) else {
                    ok = false;
                    break;
                };
                let i = end_idx(&runs[idx], m.end);
                let to = m.to;
                let d = sub(to, op.get(i).copied().unwrap_or(to));
                ctx.stretch(runs, idx, i, d);
                if ctx.fail {
                    ok = false;
                    break;
                }
            }
            if !ok {
                break;
            }
            let bad = match check.as_deref_mut() {
                Some(f) => f(runs),
                None => None,
            };
            let Some(bad) = bad else {
                return Some(ctx.touched.clone());
            };
            if sk {
                break;
            }
            let k = ctx.tries.get(&bad).copied().unwrap_or(0) + 1;
            if !runs.iter().any(|r| r.guid == bad) {
                break;
            }
            if k > FRAC.len() {
                let Some(up) = ctx.parent.get(&bad).cloned() else { break };
                ctx.tries.remove(&bad);
                let upk = ctx.tries.get(&up).copied().unwrap_or(0) + 1;
                ctx.tries.insert(up, upk);
                if upk > FRAC.len() {
                    break;
                }
            } else {
                ctx.tries.insert(bad, k);
            }
        }
    }
    restore(runs, &snapshot);
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(guid: &str, pts: &[[f64; 3]], ends: [bool; 2]) -> FollowRun {
        FollowRun { guid: guid.into(), kind: "duct".into(), points: pts.to_vec(), ends }
    }
    fn mv(run: &str, end: usize, to: [f64; 3]) -> FollowMove {
        FollowMove { run: run.into(), end, to }
    }
    fn close(a: [f64; 3], b: [f64; 3]) {
        assert!((a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6 && (a[2] - b[2]).abs() < 1e-6, "{a:?} vs {b:?}");
    }
    fn eqp(a: &[[f64; 3]], b: &[[f64; 3]]) {
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b.iter()) {
            close(*x, *y);
        }
    }

    #[test]
    fn follow_jog_main_tee_and_free() {
        let mut r = vec![mk("a", &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]], [true, true])];
        let t = follow(&mut r, &[mv("a", 0, [0.0, 500.0, 0.0])], 2.0, 50.0, None).unwrap();
        assert_eq!(t.into_iter().collect::<Vec<_>>(), ["a"]);
        eqp(&r[0].points, &[[0.0, 500.0, 0.0], [500.0, 500.0, 0.0], [500.0, 0.0, 0.0], [1000.0, 0.0, 0.0]]);

        let mut r = vec![
            mk("a", &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]], [true, false]),
            mk("b", &[[1000.0, 0.0, 0.0], [2000.0, 0.0, 0.0]], [false, true]),
        ];
        let t = follow(&mut r, &[mv("a", 0, [0.0, 300.0, 0.0])], 2.0, 50.0, None).unwrap();
        assert_eq!(t.len(), 2);
        eqp(&r[0].points, &[[0.0, 300.0, 0.0], [1000.0, 300.0, 0.0]]);
        eqp(&r[1].points, &[[1000.0, 300.0, 0.0], [1500.0, 300.0, 0.0], [1500.0, 0.0, 0.0], [2000.0, 0.0, 0.0]]);

        let mut r = vec![
            mk("a", &[[0.0, 0.0, 0.0], [2000.0, 0.0, 0.0]], [true, true]),
            mk("b", &[[1000.0, 0.0, 0.0], [1000.0, 1000.0, 0.0]], [false, true]),
        ];
        let t = follow(&mut r, &[mv("a", 0, [0.0, 300.0, 0.0])], 2.0, 50.0, None).unwrap();
        assert_eq!(t.len(), 2);
        eqp(&r[0].points, &[[0.0, 300.0, 0.0], [2000.0, 0.0, 0.0]]);
        eqp(&r[1].points, &[[1000.0, 300.0, 0.0], [1000.0, 1000.0, 0.0]]);

        let mut r = vec![mk("a", &[[0.0, 0.0, 0.0], [1000.0, 0.0, 0.0]], [true, false])];
        let t = follow(&mut r, &[mv("a", 0, [0.0, 100.0, 0.0])], 2.0, 50.0, None).unwrap();
        assert_eq!(t.len(), 1);
        eqp(&r[0].points, &[[0.0, 100.0, 0.0], [1000.0, 0.0, 0.0]]);
    }
}
