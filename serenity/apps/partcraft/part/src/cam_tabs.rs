//! cam-tabs.js — 0.14 MW.472: holding tabs placed by hand on a Contour's path (DOM-free). The whole module:
//!
//! A tab is `{ loop index, s }`: s = the share (0..1) of that path's length, measured along the path as the offset
//! makes it (before the climb / conventional turn and before the start point is chosen), so a saved job means the
//! same place whatever the cut order. No words here: a refusal is a code ('corner', 'overlap') the app words.
//!
//! [`point_at_share`], [`share_of_point`] and [`arc_of`] place a point on a loop; [`corner_spans`] finds the arc lengths
//! where the path turns a corner; [`check_share`] / [`check_tab`] refuse a tab on a corner or overlapping another;
//! [`zones_of`] and [`tab_pieces`] cut a loop into the pieces on and off the tabs, and [`clean_tab_at`] reads a saved
//! list.

use crate::cam_offset as o;
use crate::js;
use crate::jv;
use serde_json::Value;

/// `cleanTabAt(a)`: the list kept (only whole loop indexes 0..255 and shares 0..1), or None for none.
pub fn clean_tab_at(a: Option<&Value>) -> Option<Vec<Value>> {
    let a = a?.as_array()?;
    if a.len() > 256 {
        return None;
    }
    let mut out = Vec::with_capacity(a.len());
    for e in a {
        let Some(pair) = e.as_array().filter(|p| p.len() == 2) else { return None };
        let Some(lo) = pair[0].as_f64().filter(|x| js::is_integer(*x) && *x >= 0.0 && *x < 256.0) else { return None };
        let Some(hi) = pair[1].as_f64().filter(|x| x.is_finite() && *x >= 0.0 && *x <= 1.0) else { return None };
        out.push(Value::Array(vec![jv::num(js::round(lo)), jv::num(hi)]));
    }
    Some(out)
}

fn pt2_of(v: Option<&Value>) -> [f64; 2] {
    let a = jv::arr(v);
    let g = |i: usize| a.get(i).and_then(|x| jv::as_num(Some(x))).unwrap_or(f64::NAN);
    [g(0), g(1)]
}

fn wrap_share(s: f64) -> f64 {
    ((s % 1.0) + 1.0) % 1.0
}

/// `pointAtShare(loop, s)`: the point and the arc length of s along a closed loop.
pub fn point_at_share(loop_: &[Value], s: f64) -> [f64; 2] {
    let l = o::loop_length(loop_);
    let want = wrap_share(s) * l;
    let mut acc = 0.0;
    for p in loop_ {
        let pl = o::length_of(p);
        if want <= acc + pl + 1e-12 {
            return o::point_at(p, if pl > 0.0 { (want - acc) / pl } else { 0.0 });
        }
        acc += pl;
    }
    let last = loop_.last();
    pt2_of(last.and_then(|p| p.get("e")))
}

/// `shareOfPoint(loop, q)`: the share of a loop's length nearest a point (the point should be on or near the loop).
pub fn share_of_point(loop_: &[Value], q: [f64; 2]) -> f64 {
    let l = o::loop_length(loop_);
    let mut best: Option<(f64, f64)> = None;
    let mut acc = 0.0;
    for p in loop_ {
        let pl = o::length_of(p);
        let c = o::closest_on_prim(q, p);
        let d = jv::n(&c, "d");
        let t = jv::n(&c, "t");
        if best.is_none() || d < best.unwrap().0 - 1e-12 {
            best = Some((d, acc + t * pl));
        }
        acc += pl;
    }
    if l > 0.0 { best.map_or(0.0, |b| b.1 / l) } else { 0.0 }
}

/// `arcOf(loop, q)`: arc length along `loop` of the point nearest q.
pub fn arc_of(loop_: &[Value], q: [f64; 2]) -> f64 {
    let mut best: Option<(f64, f64)> = None;
    let mut acc = 0.0;
    for p in loop_ {
        let pl = o::length_of(p);
        let c = o::closest_on_prim(q, p);
        let d = jv::n(&c, "d");
        let t = jv::n(&c, "t");
        if best.is_none() || d < best.unwrap().0 - 1e-12 {
            best = Some((d, acc + t * pl));
        }
        acc += pl;
    }
    best.map_or(0.0, |b| b.1)
}

/// `cornerSpans(loop, deg)`: stretches [a, b] of arc length where the path turns a corner — a vertex that turns more
/// than `deg`, or an arc that sweeps more than that (not a whole circle).
pub fn corner_spans(loop_: &[Value], deg: f64) -> Vec<[f64; 2]> {
    let lim = (deg * std::f64::consts::PI) / 180.0;
    let mut out = Vec::new();
    let mut acc = 0.0;
    let n = loop_.len();
    for (i, p) in loop_.iter().enumerate() {
        let l = o::length_of(p);
        let sw = p.get("sw").and_then(|v| jv::as_num(Some(v))).unwrap_or(0.0);
        if p.get("k").and_then(Value::as_str) == Some("A") && sw.abs() > lim && sw.abs() < o::TAU - 1e-9 {
            out.push([acc, acc + l]);
        }
        if n == 0 {
            continue;
        }
        let nx = &loop_[(i + 1) % n];
        let t0 = o::tangent_at(p, 1.0);
        let t1 = o::tangent_at(nx, 0.0);
        let turn = js::atan2(t0[0] * t1[1] - t0[1] * t1[0], t0[0] * t1[0] + t0[1] * t1[1]).abs();
        if turn > lim {
            out.push([acc + l, acc + l]);
        }
        acc += l;
    }
    out
}

fn circ(a: f64, b: f64, l: f64) -> f64 {
    let d = (a - b).abs() % l;
    js::min(d, l - d)
}

/// `checkShare(L, spans, s, w, others)`: the same corner/overlap test on numbers alone (what the view keeps of a path)
/// → None | Some("corner") | Some("overlap").
pub fn check_share(l: f64, spans: &[[f64; 2]], s: f64, w: f64, others: &[f64]) -> Option<&'static str> {
    if !(l > 0.0) {
        return Some("corner");
    }
    let c = wrap_share(s) * l;
    let h = w / 2.0;
    for sp in spans {
        let (a, b) = (sp[0], sp[1]);
        if (c >= a && c <= b) || circ(c, a, l) < h - 1e-9 || circ(c, b, l) < h - 1e-9 {
            return Some("corner");
        }
    }
    for o in others {
        if circ(c, wrap_share(*o) * l, l) < w - 1e-9 {
            return Some("overlap");
        }
    }
    if w >= l { Some("overlap") } else { None }
}

/// `checkTab(loop, s, w, others)`: is a tab of path width w at share s allowed on this loop, given the other tabs'
/// shares? → None | Some("corner") | Some("overlap").
pub fn check_tab(loop_: &[Value], s: f64, w: f64, others: &[f64]) -> Option<&'static str> {
    check_share(o::loop_length(loop_), &corner_spans(loop_, 30.0), s, w, others)
}

/// `zonesOf(centres, w, L)`: tabs' zones on a loop of arc length L from centre arc lengths: `[{a, b}]` sorted, a < b,
/// clipped to [0, L] (a zone that wraps the start becomes two).
pub fn zones_of(centres: &[f64], w: f64, l: f64) -> Vec<Value> {
    let mut z: Vec<(f64, f64)> = Vec::new();
    for &c in centres {
        let a = c - w / 2.0;
        let b = c + w / 2.0;
        if a < 0.0 {
            z.push((0.0, b));
            z.push((l + a, l));
        } else if b > l {
            z.push((a, l));
            z.push((0.0, b - l));
        } else {
            z.push((a, b));
        }
    }
    z.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
    z.into_iter().map(|(a, b)| jv::obj(vec![("a", jv::num(a)), ("b", jv::num(b))])).collect()
}

/// `tabPieces(loop, zones)`: a loop cut at the zones' edges → `[{prims, onTab}]` in travel order.
pub fn tab_pieces(loop_: &[Value], zones: &[Value]) -> Vec<Value> {
    let l = o::loop_length(loop_);
    let mut cuts: Vec<f64> = Vec::new();
    for z in zones {
        for k in ["a", "b"] {
            let x = jv::n(z, k);
            if x > 1e-6 && x < l - 1e-6 {
                cuts.push(x);
            }
        }
    }
    cuts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    cuts.dedup();
    let pieces: Vec<Vec<Value>> = o::split_at_lengths(loop_, &cuts).into_iter().filter(|p| !p.is_empty()).collect();
    let mut acc = 0.0;
    pieces
        .into_iter()
        .map(|prims| {
            let pl = o::loop_length(&prims);
            let m = acc + pl / 2.0;
            acc += pl;
            let on_tab = zones.iter().any(|z| m > jv::n(z, "a") && m < jv::n(z, "b"));
            jv::obj(vec![("prims", Value::Array(prims)), ("onTab", Value::Bool(on_tab))])
        })
        .collect()
}
