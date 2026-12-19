//! junction.js — where a road meets another road, a pad or a path (0.10.1 / 0.12 SU.1937c): the nominal widths of an
//! assembly, the ends of a road that lie on another's body (a T junction) and the centrelines that cross (a crossing), the
//! tangent crossing the curb returns are laid from, the mouth stations, the angle problem, the pad ends, a built
//! corridor's body outline / lines, the body elevation, a pad's mean-value elevation, and the segment crossings.

#![allow(
    clippy::too_many_lines,
    clippy::indexing_slicing,
    clippy::similar_names,
    clippy::map_unwrap_or,
    clippy::collapsible_if,
    clippy::too_many_arguments,
    clippy::needless_range_loop,
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use crate::alignment::Alignment;
use crate::js::arr;
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct P {
    pub x: f64,
    pub y: f64,
}
fn hyp(a: P, b: P) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}
fn pt(v: Option<&Value>) -> P {
    let Some(v) = v else { return P { x: 0.0, y: 0.0 } };
    if let Some(a) = v.as_array() {
        return P { x: a.first().and_then(Value::as_f64).unwrap_or(0.0), y: a.get(1).and_then(Value::as_f64).unwrap_or(0.0) };
    }
    P { x: v.get("x").and_then(Value::as_f64).unwrap_or(0.0), y: v.get("y").and_then(Value::as_f64).unwrap_or(0.0) }
}
fn pts(v: Option<&Value>) -> Vec<P> {
    arr(v).iter().map(|p| pt(Some(p))).collect()
}
fn n(v: Option<&Value>, k: &str, d: f64) -> f64 {
    v.and_then(|v| v.get(k)).and_then(Value::as_f64).unwrap_or(d)
}
fn s(v: Option<&Value>, k: &str, d: &str) -> String {
    v.and_then(|v| v.get(k)).and_then(Value::as_str).unwrap_or(d).to_string()
}

const MIN_SIN: f64 = 0.34;
pub const MIN_ANGLE: f64 = std::f64::consts::FRAC_PI_4;
/// `junctionAngleProblem(angle)`: a crossing under 45° is left square.
pub fn junction_angle_problem(angle: f64) -> bool {
    angle < MIN_ANGLE - 1e-9
}

/// `nominalWidths(asm, units)`: the paved and body widths of each side from the assembly parts (before targets).
pub fn nominal_widths(asm: &Value, units: &str) -> Value {
    let simple = || {
        let lane = if n(Some(asm), "lane", 0.0) > 0.0 {
            n(Some(asm), "lane", 0.0)
        } else if units == "m" {
            3.6
        } else {
            12.0
        };
        let sh = n(Some(asm), "shoulder", 0.0);
        (lane, lane + sh)
    };
    let tpl_on = asm.get("regions").and_then(Value::as_array).is_some_and(|r| !r.is_empty());
    let side = |parts: Option<&Value>| -> (f64, f64) {
        let ps = arr(parts);
        if tpl_on || ps.is_empty() {
            return simple();
        }
        let (mut pave, mut body, mut in_pave, mut lanes) = (0.0, 0.0, true, 0.0);
        for q in ps {
            if q.get("type").and_then(Value::as_str) == Some("daylight") {
                break;
            }
            let w = n(Some(q), "w", 0.0);
            let w = if w > 0.0 { w } else { 0.0 };
            body += w;
            let ty = q.get("type").and_then(Value::as_str).unwrap_or("");
            if in_pave && (ty == "lane" || ((ty == "gutter" || ty == "curb") && lanes > 0.0)) {
                pave += w;
                if ty == "lane" {
                    lanes += 1.0;
                }
            } else {
                in_pave = false;
            }
        }
        if pave > 0.0 { (pave, body) } else { simple() }
    };
    let (lp, lb) = side(asm.get("parts").and_then(|p| p.get("L")));
    let (rp, rb) = side(asm.get("parts").and_then(|p| p.get("R")));
    json!({ "L": { "pave": lp, "body": lb }, "R": { "pave": rp, "body": rb } })
}

/// `segCrossings(a, b, poly)`: the fractions along a→b where it crosses the closed polygon.
pub fn seg_crossings(a: P, b: P, poly: &[P]) -> Vec<f64> {
    let mut out = Vec::new();
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    for i in 0..poly.len() {
        let c = poly[i];
        let d = poly[(i + 1) % poly.len()];
        let (ex, ey) = (d.x - c.x, d.y - c.y);
        let den = dx * ey - dy * ex;
        if den.abs() < 1e-15 {
            continue;
        }
        let u = ((c.x - a.x) * ey - (c.y - a.y) * ex) / den;
        let v = ((c.x - a.x) * dy - (c.y - a.y) * dx) / den;
        if (-1e-12..=1.0 + 1e-12).contains(&u) && (-1e-12..=1.0 + 1e-12).contains(&v) {
            out.push(u.clamp(0.0, 1.0));
        }
    }
    out.sort_by(|p, q| p.partial_cmp(q).unwrap_or(std::cmp::Ordering::Equal));
    out.dedup_by(|p, q| (*q - *p).abs() <= 1e-9);
    out
}

/// `tangentCross(A, staA, B, staB)`.
pub fn tangent_cross(a: &Alignment, sta_a: f64, b: &Alignment, sta_b: f64) -> Option<Value> {
    let pa = a.point_at(sta_a)?;
    let pb = b.point_at(sta_b)?;
    let (ax, ay) = (pa.dir.cos(), pa.dir.sin());
    let (bx, by) = (pb.dir.cos(), pb.dir.sin());
    let den = ax * by - ay * bx;
    if den.abs() < 1e-9 {
        return None;
    }
    let (dx, dy) = (pb.x - pa.x, pb.y - pa.y);
    let t = (dx * by - dy * bx) / den;
    let s_par = (dx * ay - dy * ax) / den;
    Some(json!({ "staA": sta_a + t, "staB": sta_b + s_par, "x": pa.x + ax * t, "y": pa.y + ay * t }))
}

/// A road the junction search works on: its key, the alignment's id, the alignment, the corridor's station range and the
/// `nominalWidths` object.
#[derive(Clone, Debug)]
pub struct Road {
    pub key: String,
    pub al_id: String,
    pub al: Alignment,
    pub from: f64,
    pub to: f64,
    pub w: Value,
}
fn max_pave(r: &Road) -> f64 {
    n(r.w.get("L"), "pave", 0.0).max(n(r.w.get("R"), "pave", 0.0))
}
fn max_body(r: &Road) -> f64 {
    n(r.w.get("L"), "body", 0.0).max(n(r.w.get("R"), "body", 0.0))
}
fn sin_between(d1: f64, d2: f64) -> f64 {
    (d1 - d2).sin().abs()
}

/// `bodyOf(info)` — the outline between the last points before the daylight on each side, and the centreline / EOP / body
/// edge 3D lines.
pub fn body_of(info: &Value) -> Option<Value> {
    let secs = arr(info.get("sections")).to_vec();
    if secs.len() < 2 {
        return None;
    }
    let side_pts = |s: &Value, side: &str| -> Vec<P> {
        let a = s.get("det").and_then(|d| d.get(side)).or_else(|| s.get(side));
        let mut v = pts(a);
        if !v.is_empty() {
            v.pop();
        }
        v
    };
    let edge = |side: &str| {
        secs.iter()
            .map(|s| {
                let a = side_pts(s, side);
                a.last().copied().unwrap_or(P { x: 0.0, y: 0.0 })
            })
            .collect::<Vec<P>>()
    };
    let eop = |side: &str| {
        secs.iter()
            .map(|s| {
                let a = pts(s.get("det").and_then(|d| d.get(side)).or_else(|| s.get(side)));
                a.get(1).copied().unwrap_or(P { x: 0.0, y: 0.0 })
            })
            .collect::<Vec<P>>()
    };
    let cl: Vec<P> = secs
        .iter()
        .map(|s| {
            let a = pts(s.get("L"));
            a.first().copied().unwrap_or(P { x: 0.0, y: 0.0 })
        })
        .collect();
    let l = edge("L");
    let r = edge("R");
    let mut poly: Vec<P> = l.clone();
    poly.extend(r.iter().rev().copied());
    let line = |p: &[P]| Value::Array(p.iter().map(|q| json!({ "x": q.x, "y": q.y })).collect());
    Some(json!({ "poly": line(&poly), "lines": [line(&cl), line(&eop("L")), line(&eop("R")), line(&l), line(&r)] }))
}

/// `roadZAt(info, al)` → a function giving the design elevation of the built corridor's body at a plan point.
pub fn road_z_at<'a>(info: &'a Value, al: &'a Alignment) -> impl Fn(f64, f64) -> Option<f64> + 'a {
    let secs = arr(info.get("sections")).to_vec();
    move |x: f64, y: f64| {
        let n_sec = secs.len();
        if n_sec < 2 || !al.ok() {
            return None;
        }
        let q = al.station_offset(x, y)?;
        if q.outside || q.sta < n(secs.first(), "sta", 0.0) - 1e-6 || q.sta > n(secs.last(), "sta", 0.0) + 1e-6 {
            return None;
        }
        let across = |s: &Value, off: f64| -> Option<f64> {
            let a = {
                let v = pts(s
                    .get("det")
                    .and_then(|d| d.get(if off >= 0.0 { "R" } else { "L" }))
                    .or_else(|| s.get(if off >= 0.0 { "R" } else { "L" })));
                let mut v = v;
                if !v.is_empty() {
                    v.pop();
                }
                v
            };
            let o = off.abs();
            let c = *a.first()?;
            let mut d0 = 0.0;
            for k in 1..a.len() {
                let d1 = hyp(a[k], c);
                if o <= d1 + 1e-9 {
                    if d1 - d0 > 1e-9 {
                        let za = s
                            .get("det")
                            .and_then(|d| d.get(if off >= 0.0 { "R" } else { "L" }))
                            .or_else(|| s.get(if off >= 0.0 { "R" } else { "L" }));
                        let vz = arr(za);
                        let z_at = |i: usize| vz.get(i).and_then(|p| p.get("z")).and_then(Value::as_f64).unwrap_or(0.0);
                        return Some(z_at(k - 1) + ((o.max(d0) - d0) / (d1 - d0)) * (z_at(k) - z_at(k - 1)));
                    }
                    return s
                        .get("det")
                        .and_then(|d| d.get(if off >= 0.0 { "R" } else { "L" }))
                        .or_else(|| s.get(if off >= 0.0 { "R" } else { "L" }))
                        .and_then(|v| v.get(k))
                        .and_then(|p| p.get("z"))
                        .and_then(Value::as_f64);
                }
                d0 = d1;
            }
            if a.len() == 1 && o < 1e-9 {
                return s
                    .get("det")
                    .and_then(|d| d.get(if off >= 0.0 { "R" } else { "L" }))
                    .or_else(|| s.get(if off >= 0.0 { "R" } else { "L" }))
                    .and_then(|v| v.get(0))
                    .and_then(|p| p.get("z"))
                    .and_then(Value::as_f64);
            }
            None
        };
        let mut lo = 0usize;
        let mut hi = n_sec - 1;
        while hi - lo > 1 {
            let m = (lo + hi) / 2;
            if n(secs.get(m), "sta", 0.0) <= q.sta {
                lo = m;
            } else {
                hi = m;
            }
        }
        let za = across(&secs[lo], q.off)?;
        let zb = across(&secs[hi], q.off)?;
        let l = n(secs.get(hi), "sta", 0.0) - n(secs.get(lo), "sta", 0.0);
        let f = if l > 1e-9 { ((q.sta - n(secs.get(lo), "sta", 0.0)) / l).clamp(0.0, 1.0) } else { 0.0 };
        Some(za + f * (zb - za))
    }
}

fn point_in_poly(x: f64, y: f64, poly: &[P]) -> bool {
    let mut c = false;
    let mut j = poly.len() as i64 - 1;
    let mut i = 0usize;
    while i < poly.len() {
        let a = poly[i];
        let b = poly[j as usize];
        if (a.y > y) != (b.y > y) && x < ((b.x - a.x) * (y - a.y)) / (b.y - a.y) + a.x {
            c = !c;
        }
        j = i as i64;
        i += 1;
    }
    c
}
fn edge_dist(q: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l = dx * dx + dy * dy;
    let u = if l != 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
    (q.x - a.x - dx * u).hypot(q.y - a.y - dy * u)
}

/// `padZAt(pad)` → a function of the pad's elevation at a plan point: flat `z`, or the mean-value interpolation of the
/// corner elevations inside, the side's linear elevation on an edge, null outside.
pub fn pad_z_at(pad: &Value) -> impl Fn(f64, f64) -> Option<f64> + use<> {
    let pp = pts(pad.get("pts"));
    let z0 = pad.get("z").and_then(Value::as_f64).filter(|z| z.is_finite());
    let have_z: Vec<Option<f64>> =
        arr(pad.get("pts")).iter().map(|p| p.get("z").and_then(Value::as_f64).filter(|z| z.is_finite())).collect();
    let flat = have_z.iter().all(Option::is_none);
    let zs: Vec<f64> = have_z.into_iter().map(|z| z.or(z0).unwrap_or(0.0)).collect();
    move |x: f64, y: f64| {
        if pp.len() < 3 {
            return None;
        }
        if !point_in_poly(x, y, &pp) {
            for i in 0..pp.len() {
                let a = pp[i];
                let b = pp[(i + 1) % pp.len()];
                let d = edge_dist(P { x, y }, a, b);
                if d <= 1e-6 {
                    let (dx, dy) = (b.x - a.x, b.y - a.y);
                    let l = dx * dx + dy * dy;
                    let u = if l != 0.0 { (((x - a.x) * dx + (y - a.y) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
                    return Some(zs[i] + u * (zs[(i + 1) % pp.len()] - zs[i]));
                }
            }
            return None;
        }
        if flat {
            return z0.filter(|z| z.is_finite());
        }
        let n_p = pp.len();
        let r: Vec<f64> = pp.iter().map(|p| (p.x - x).hypot(p.y - y)).collect();
        for i in 0..n_p {
            if r[i] < 1e-9 {
                return Some(zs[i]);
            }
        }
        let mut tan_half = Vec::new();
        for i in 0..n_p {
            let j = (i + 1) % n_p;
            let (ax, ay) = (pp[i].x - x, pp[i].y - y);
            let (bx, by) = (pp[j].x - x, pp[j].y - y);
            let cr = ax * by - ay * bx;
            let dt = ax * bx + ay * by;
            if cr.abs() < 1e-12 && dt < 0.0 {
                let u = r[i] / (r[i] + r[j]);
                return Some(zs[i] + u * (zs[j] - zs[i]));
            }
            tan_half.push(if cr.abs() < 1e-12 { 0.0 } else { (r[i] * r[j] - dt) / cr });
        }
        let (mut w_sum, mut z_sum) = (0.0, 0.0);
        for i in 0..n_p {
            let w = (tan_half[(i + n_p - 1) % n_p] + tan_half[i]) / r[i];
            w_sum += w;
            z_sum += w * zs[i];
        }
        if w_sum.abs() > 1e-12 { Some(z_sum / w_sum) } else { z0 }
    }
}

/// The ends of `minor` that lie on `major`'s body (a T junction).
fn ends_on(minor: &Road, major: &Road, min_tol: f64) -> Vec<Value> {
    let mut out = Vec::new();
    let tol = max_pave(minor).max(min_tol);
    let len = minor.to - minor.from;
    if !(len > 1e-6) {
        return out;
    }
    for end in ["start", "end"] {
        let sta = if end == "start" { minor.from } else { minor.to };
        let Some(p) = minor.al.point_at(sta) else { continue };
        let Some(q) = major.al.station_offset(p.x, p.y) else { continue };
        if q.outside || q.sta < major.from - tol || q.sta > major.to + tol {
            continue;
        }
        let Some(pm) = major.al.point_at(q.sta) else { continue };
        let sn = sin_between(p.dir, pm.dir);
        if sn < MIN_SIN {
            continue;
        }
        let inward = if end == "start" { p.dir } else { p.dir + std::f64::consts::PI };
        let side = if inward.cos() * pm.dir.sin() - inward.sin() * pm.dir.cos() > 0.0 { "R" } else { "L" };
        let body = n(major.w.get(side), "body", 0.0);
        if q.off.abs() > max_body(major) + tol {
            continue;
        }
        let sgn = if end == "start" { 1.0 } else { -1.0 };
        let off_at = |s: f64| -> Option<f64> {
            let pt = minor.al.point_at(s)?;
            let o = major.al.station_offset(pt.x, pt.y)?;
            Some(if side == "R" { o.off } else { -o.off })
        };
        let mut s_edge = sta;
        if let Some(o0) = off_at(sta) {
            if o0 < body {
                let mut a = sta;
                let mut b = sta;
                let reach = len.min((body + tol) / sn + tol);
                for k in 1..=16 {
                    b = sta + sgn * (reach * k as f64) / 16.0;
                    let o = off_at(b);
                    if o.is_none() || o.unwrap_or(f64::INFINITY) >= body {
                        break;
                    }
                    a = b;
                }
                if let Some(ob) = off_at(b) {
                    if ob >= body {
                        let mut it = 0;
                        while it < 40 && (b - a).abs() > 1e-5 {
                            let m = (a + b) / 2.0;
                            match off_at(m) {
                                Some(o) if o < body => a = m,
                                _ => b = m,
                            }
                            it += 1;
                        }
                        s_edge = b;
                    }
                }
            }
        }
        let Some(pe) = minor.al.point_at(s_edge) else { continue };
        let qe = major.al.station_offset(pe.x, pe.y);
        let h = max_pave(minor) / sn.max(MIN_SIN);
        let (sta_maj_edge, sta_min_edge) = (qe.map_or(q.sta, |x| x.sta), s_edge);
        let x = tangent_cross(&major.al, sta_maj_edge, &minor.al, sta_min_edge);
        let cl = match &x {
            Some(v) => (n(Some(v), "staA", 0.0), n(Some(v), "staB", 0.0)),
            None => (sta_maj_edge, sta_min_edge),
        };
        let hp = n(major.w.get(side), "pave", 0.0) / sn.max(MIN_SIN);
        let mouth = if end == "end" {
            json!({ "before": cl.0 - h, "after": cl.0 + h, "minor": { "before": cl.1 - hp, "after": null } })
        } else {
            json!({ "before": cl.0 - h, "after": cl.0 + h, "minor": { "before": null, "after": cl.1 + hp } })
        };
        out.push(json!({ "major": major.key, "minor": minor.key, "end": end, "at": { "x": pe.x, "y": pe.y }, "staMajor": sta_maj_edge, "staMinor": s_edge,
            "angle": sn.min(1.0).asin(), "openings": [{ "side": side, "from": cl.0 - h, "to": cl.0 + h }],
            "cl": { "staMajor": cl.0, "staMinor": cl.1 }, "mouth": { "major": { "before": cl.0 - h, "after": cl.0 + h }, "minor": mouth["minor"].clone() } }));
    }
    out
}

/// Where two centrelines cross away from their ends.
fn crossings(a: &Road, b: &Road) -> Vec<Value> {
    let mut out = Vec::new();
    let seg = 0.5_f64.max(max_body(a).min(max_body(b)) / 2.0);
    let pa: Vec<(f64, f64, f64)> = a.al.polyline(seg, 0.02).into_iter().filter(|p| p.0 >= a.from - 1e-9 && p.0 <= a.to + 1e-9).collect();
    let pb: Vec<(f64, f64, f64)> = b.al.polyline(seg, 0.02).into_iter().filter(|p| p.0 >= b.from - 1e-9 && p.0 <= b.to + 1e-9).collect();
    for i in 0..pa.len().saturating_sub(1) {
        for j in 0..pb.len().saturating_sub(1) {
            let (ax, ay, sa) = pa[i];
            let (bx, by, sb) = pa[i + 1];
            let (cx, cy, sc) = pb[j];
            let (dx, dy, sd) = pb[j + 1];
            let (ex, ey) = (dx - cx, dy - cy);
            let (rx, ry) = (bx - ax, by - ay);
            let den = rx * ey - ry * ex;
            if den.abs() < 1e-15 {
                continue;
            }
            let u = ((cx - ax) * ey - (cy - ay) * ex) / den;
            let v = ((cx - ax) * ry - (cy - ay) * rx) / den;
            if u < 0.0 || u >= 1.0 || v < 0.0 || v >= 1.0 {
                continue;
            }
            let sta_a = sa + u * (sb - sa);
            let sta_b = sc + v * (sd - sc);
            let sn = sin_between(ry.atan2(rx), ey.atan2(ex));
            if sn < MIN_SIN {
                continue;
            }
            let h = max_pave(b) / sn.max(MIN_SIN);
            let (dir_a, dir_b) = (ry.atan2(rx), ey.atan2(ex));
            let cr = if (dir_b.cos() * dir_a.sin() - dir_b.sin() * dir_a.cos()) > 0.0 { "L" } else { "R" };
            let cf = if cr == "R" { "L" } else { "R" };
            let mouth = json!({ "major": { "before": sta_a - h, "after": sta_a + h },
                "minor": { "before": sta_b - n(a.w.get(cr), "pave", 0.0) / sn.max(MIN_SIN), "after": sta_b + n(a.w.get(cf), "pave", 0.0) / sn.max(MIN_SIN) } });
            out.push(json!({ "major": a.key, "minor": b.key, "end": null, "at": { "x": ax + u * rx, "y": ay + u * ry }, "staMajor": sta_a, "staMinor": sta_b,
                "angle": sn.min(1.0).asin(), "openings": [{ "side": "L", "from": sta_a - h, "to": sta_a + h }, { "side": "R", "from": sta_a - h, "to": sta_a + h }],
                "cl": { "staMajor": sta_a, "staMinor": sta_b }, "mouth": mouth }));
        }
    }
    out
}

/// `findJunctions(roads, {units})`: the T junctions (a minor end on a major's body) and the crossings, in grading order,
/// with their stable ids, tangent crossing and mouths.
pub fn find_junctions(roads: &[Road], units: &str) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let min_tol = if units == "m" { 2.0 } else { 6.0 };
    let list: Vec<&Road> = roads.iter().filter(|r| r.al.ok() && r.to - r.from > 1e-6).collect();
    for i in 0..list.len() {
        for j in i + 1..list.len() {
            let a = list[i];
            let b = list[j];
            if a.al_id == b.al_id {
                continue;
            }
            let near = |p: &Value, q: &Value| hyp(pt(Some(p)), pt(Some(q))) < max_body(a) + max_body(b) + min_tol;
            let mut found = ends_on(b, a, min_tol);
            for k in ends_on(a, b, min_tol) {
                if !found.iter().any(|f| near(f.get("at").unwrap_or(&Value::Null), k.get("at").unwrap_or(&Value::Null))) {
                    found.push(k);
                }
            }
            for k in crossings(a, b) {
                if !found.iter().any(|f| near(f.get("at").unwrap_or(&Value::Null), k.get("at").unwrap_or(&Value::Null))) {
                    found.push(k);
                }
            }
            out.extend(found);
        }
    }
    let mut seen: Vec<(String, usize)> = Vec::new();
    for j in &mut out {
        let base =
            format!("{}|{}|{}", s(Some(j), "major", ""), s(Some(j), "minor", ""), j.get("end").and_then(Value::as_str).unwrap_or("x"));
        let n_seen = seen.iter().find(|(b, _)| *b == base).map_or(0, |(_, n)| *n) + 1;
        if let Some((_, n)) = seen.iter_mut().find(|(b, _)| *b == base) {
            *n = n_seen;
        } else {
            seen.push((base.clone(), n_seen));
        }
        if let Some(o) = j.as_object_mut() {
            o.insert("id".into(), json!(if n_seen > 1 { format!("{base}#{n_seen}") } else { base }));
        }
    }
    out
}

/// `padEnds(road, pads, {units})`: the ends of the road that lie in a pad or within the tolerance of its edge.
pub fn pad_ends(road: &Road, pads: &Value, units: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let tol = max_pave(road).max(if units == "m" { 2.0 } else { 6.0 });
    for end in ["start", "end"] {
        let Some(p) = road.al.point_at(if end == "start" { road.from } else { road.to }) else { continue };
        for pad in arr(Some(pads)) {
            let pp = pts(pad.get("pts"));
            if pp.len() < 3 {
                continue;
            }
            let q = P { x: p.x, y: p.y };
            let mut hit = point_in_poly(q.x, q.y, &pp);
            if !hit {
                for i in 0..pp.len() {
                    if edge_dist(q, pp[i], pp[(i + 1) % pp.len()]) <= tol {
                        hit = true;
                        break;
                    }
                }
            }
            if hit {
                out.push(json!({ "pad": pad.get("id"), "end": end }));
                break;
            }
        }
    }
    out
}
