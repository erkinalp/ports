//! intersection.js — road intersections, pavement striping and signs (0.8 EG.10). No DOM, no strings, no imports. Plan
//! units are the caller's; speeds in km/h, ISD in metres. The published maths: the curb return as a radius between two
//! edge lines, the 3-centre compound return, the B1 intersection sight distance 0.278·V·tg, the sight triangle, and the
//! placeholder marking widths / signs the authority's manual sets.

#![allow(
    clippy::too_many_lines,
    clippy::indexing_slicing,
    clippy::similar_names,
    clippy::manual_range_contains,
    clippy::needless_range_loop,
    clippy::cast_precision_loss,
    clippy::map_unwrap_or,
    clippy::collapsible_if,
    clippy::redundant_closure_for_method_calls,
    clippy::cast_possible_wrap,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use crate::js::arr;
use serde_json::{Map, Value, json};
use std::f64::consts::{PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct P {
    pub x: f64,
    pub y: f64,
}
fn sub(a: P, b: P) -> P {
    P { x: a.x - b.x, y: a.y - b.y }
}
fn len(a: P) -> f64 {
    a.x.hypot(a.y)
}
fn unit(a: P) -> P {
    let l = len(a);
    if l == 0.0 { P { x: 0.0, y: 0.0 } } else { P { x: a.x / l, y: a.y / l } }
}
fn dot(a: P, b: P) -> f64 {
    a.x * b.x + a.y * b.y
}
fn crs(a: P, b: P) -> f64 {
    a.x * b.y - a.y * b.x
}
fn norm(a: f64) -> f64 {
    let a = a % TAU;
    if a < 0.0 { a + TAU } else { a }
}
fn jp(p: P) -> Value {
    json!({ "x": p.x, "y": p.y })
}
fn pt(v: Option<&Value>) -> P {
    P {
        x: v.and_then(|v| v.get("x")).and_then(Value::as_f64).unwrap_or(0.0),
        y: v.and_then(|v| v.get("y")).and_then(Value::as_f64).unwrap_or(0.0),
    }
}
fn jpts(ps: &[P]) -> Value {
    Value::Array(ps.iter().map(|p| jp(*p)).collect())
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

/// `polyArea(p)`.
pub fn poly_area(p: &[P]) -> f64 {
    let mut s = 0.0;
    for i in 0..p.len() {
        let a = p[i];
        let b = p[(i + 1) % p.len()];
        s += a.x * b.y - b.x * a.y;
    }
    s / 2.0
}
fn poly_len(p: &[P]) -> f64 {
    let mut s = 0.0;
    for i in 1..p.len() {
        s += len(sub(p[i], p[i - 1]));
    }
    s
}

/// `cornerFillet({corner, dirA, dirB, radius, step})` → the fillet object or null.
pub fn corner_fillet(corner: P, dir_a: P, dir_b: P, radius: f64, step: f64) -> Option<Value> {
    let a = unit(dir_a);
    let b = unit(dir_b);
    let psi = dot(a, b).clamp(-1.0, 1.0).acos();
    if !(radius > 0.0) || psi < 1e-3 || psi > PI - 1e-3 {
        return None;
    }
    let t = radius / (psi / 2.0).tan();
    let bis = unit(P { x: a.x + b.x, y: a.y + b.y });
    let cd = radius / (psi / 2.0).sin();
    let t1 = P { x: corner.x + a.x * t, y: corner.y + a.y * t };
    let t2 = P { x: corner.x + b.x * t, y: corner.y + b.y * t };
    let centre = P { x: corner.x + bis.x * cd, y: corner.y + bis.y * cd };
    let a1 = (t1.y - centre.y).atan2(t1.x - centre.x);
    let a2 = (t2.y - centre.y).atan2(t2.x - centre.x);
    let mut d = a2 - a1;
    while d > PI {
        d -= TAU;
    }
    while d < -PI {
        d += TAU;
    }
    let n = (d.abs() / step).ceil().max(2.0);
    let mut arc = Vec::new();
    let mut i = 0.0;
    while i <= n {
        let t = a1 + (d * i) / n;
        arc.push(P { x: centre.x + radius * t.cos(), y: centre.y + radius * t.sin() });
        i += 1.0;
    }
    Some(
        json!({ "T1": jp(t1), "T2": jp(t2), "centre": jp(centre), "arc": jpts(&arc), "tangent": t, "angle": d.abs(), "length": radius * d.abs(), "radius": radius }),
    )
}

/// `cornerCompound3({corner, dirA, dirB, radii, share, step})` → the three-centre curve object or null.
pub fn corner_compound3(corner: P, dir_a: P, dir_b: P, radii: [f64; 3], share: f64, step: f64) -> Option<Value> {
    let a = unit(dir_a);
    let b = unit(dir_b);
    let psi = dot(a, b).clamp(-1.0, 1.0).acos();
    let [r1, r2, _] = radii;
    if !(r1 > 0.0) || !(r2 > 0.0) || psi < 1e-3 || psi > PI - 1e-3 || !(share > 0.0) || share >= 0.5 {
        return None;
    }
    let turn = PI - psi;
    let sg = if crs(P { x: -a.x, y: -a.y }, b) >= 0.0 { 1.0 } else { -1.0 };
    let ang = [share * turn, (1.0 - 2.0 * share) * turn, share * turn];
    let rad = [r1, r2, r1];
    let (mut px, mut py, mut h): (f64, f64, f64) = (0.0, 0.0, 0.0);
    let mut local = vec![P { x: 0.0, y: 0.0 }];
    for i in 0..3 {
        let cx = px - h.sin() * rad[i];
        let cy = py + h.cos() * rad[i];
        let n = (ang[i] / step).ceil().max(2.0);
        let mut j = 1.0;
        while j <= n {
            let th = h + (ang[i] * j) / n;
            local.push(P { x: cx + th.sin() * rad[i], y: cy - th.cos() * rad[i] });
            j += 1.0;
        }
        px = cx + (h + ang[i]).sin() * rad[i];
        py = cy - (h + ang[i]).cos() * rad[i];
        h += ang[i];
    }
    let t_len = px - (py * h.cos()) / h.sin();
    let d0 = P { x: -a.x, y: -a.y };
    let t1 = P { x: corner.x + a.x * t_len, y: corner.y + a.y * t_len };
    let arc: Vec<P> = local.iter().map(|q| P { x: t1.x + d0.x * q.x - sg * d0.y * q.y, y: t1.y + d0.y * q.x + sg * d0.x * q.y }).collect();
    let mut length = 0.0;
    for i in 1..arc.len() {
        length += len(sub(arc[i], arc[i - 1]));
    }
    let t2 = *arc.last().unwrap_or(&t1);
    Some(
        json!({ "T1": jp(t1), "T2": jp(t2), "arc": jpts(&arc), "tangent": t_len, "angle": turn, "length": length, "radius": r2, "radii": rad, "kind": "3c" }),
    )
}

/// `intersection({centre, legs, radius, radii, curb})`.
pub fn intersection(centre: P, legs: &Value, radius: f64, radii: Option<&Value>, curb_kind: &str) -> Value {
    let mut problems: Vec<Value> = Vec::new();
    let mut legs_in: Vec<Value> = arr(Some(legs)).to_vec();
    if arr(Some(legs)).len() < 2 {
        return json!({ "legs": [], "corners": [], "pavement": [], "area": 0.0, "curbLength": 0.0, "problems": [{ "code": "int.legs" }] });
    }
    for (i, l) in legs_in.iter_mut().enumerate() {
        let b = norm(n(Some(l), "bearing", 0.0));
        if let Some(o) = l.as_object_mut() {
            o.insert("i".into(), json!(i));
            o.insert("bearing".into(), json!(b));
            o.insert("dir".into(), json!({ "x": b.cos(), "y": b.sin() }));
        }
    }
    legs_in.sort_by(|a, b| n(Some(a), "bearing", 0.0).partial_cmp(&n(Some(b), "bearing", 0.0)).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<P> = Vec::new();
    let mut corners: Vec<Value> = Vec::new();
    let mut curb = 0.0;
    let ln = legs_in.len();
    for k in 0..ln {
        let a = &legs_in[k];
        let b = &legs_in[(k + 1) % ln];
        let adir = P {
            x: a.get("dir").and_then(|d| d.get("x")).and_then(Value::as_f64).unwrap_or(0.0),
            y: a.get("dir").and_then(|d| d.get("y")).and_then(Value::as_f64).unwrap_or(0.0),
        };
        let bdir = P {
            x: b.get("dir").and_then(|d| d.get("x")).and_then(Value::as_f64).unwrap_or(0.0),
            y: b.get("dir").and_then(|d| d.get("y")).and_then(Value::as_f64).unwrap_or(0.0),
        };
        let ahw = n(Some(a), "halfWidth", 0.0);
        let bhw = n(Some(b), "halfWidth", 0.0);
        let alen = n(Some(a), "length", 0.0);
        let blen = n(Some(b), "length", 0.0);
        let na = P { x: -adir.y, y: adir.x };
        let nb = P { x: bdir.y, y: -bdir.x };
        let pa = P { x: centre.x + na.x * ahw, y: centre.y + na.y * ahw };
        let pb = P { x: centre.x + nb.x * bhw, y: centre.y + nb.y * bhw };
        let den = crs(adir, bdir);
        let nra = P { x: adir.y, y: -adir.x };
        out.push(P { x: centre.x + nra.x * ahw + adir.x * alen, y: centre.y + nra.y * ahw + adir.y * alen });
        let ai = a.get("i").and_then(Value::as_u64).unwrap_or(0);
        let bi = b.get("i").and_then(Value::as_u64).unwrap_or(0);
        if den.abs() < 1e-9 {
            problems.push(json!({ "code": "int.parallel", "leg": [ai, bi] }));
            corners.push(json!({ "between": [ai, bi], "corner": null, "fillet": null }));
            out.push(P { x: centre.x + na.x * ahw + adir.x * alen, y: centre.y + na.y * ahw + adir.y * alen });
            continue;
        }
        let s_par = crs(sub(pb, pa), bdir) / den;
        let corner = P { x: pa.x + adir.x * s_par, y: pa.y + adir.y * s_par };
        out.push(P { x: centre.x + na.x * ahw + adir.x * alen, y: centre.y + na.y * ahw + adir.y * alen });
        let own_r = a.get("radius").and_then(Value::as_f64).filter(|r| *r >= 0.0);
        let r = own_r.or_else(|| radii.and_then(|rs| rs.get(k)).and_then(Value::as_f64)).unwrap_or(radius);
        let to_a = unit(sub(P { x: pa.x + adir.x * alen, y: pa.y + adir.y * alen }, corner));
        let to_b = unit(sub(P { x: pb.x + bdir.x * blen, y: pb.y + bdir.y * blen }, corner));
        let f = if r > 0.0 {
            if curb_kind == "3c" {
                match corner_compound3(corner, to_a, to_b, [2.0 * r, r, 2.0 * r], 2.0 / 9.0, 0.05) {
                    Some(f) => Some(f),
                    None => corner_fillet(corner, to_a, to_b, r, 0.05),
                }
            } else {
                corner_fillet(corner, to_a, to_b, r, 0.05)
            }
        } else {
            None
        };
        if let Some(f) = &f {
            let tangent = n(Some(f), "tangent", 0.0);
            if tangent > alen || tangent > blen {
                problems.push(json!({ "code": "int.radius.long", "leg": [ai, bi], "tangent": tangent }));
            }
            out.extend(pts(f.get("arc")));
            curb += n(Some(f), "length", 0.0);
        } else {
            out.push(corner);
        }
        corners.push(json!({ "between": [ai, bi], "corner": jp(corner), "fillet": f }));
    }
    let area = poly_area(&out).abs();
    json!({ "centre": jp(centre), "legs": legs_in, "corners": corners, "pavement": jpts(&out), "area": area, "curbLength": curb, "problems": problems })
}

/// `isd({speed, gap, lanes})`: metres.
pub fn isd(speed: f64, gap: f64, lanes: f64) -> f64 {
    0.278 * speed * (gap + 0.5 * lanes.max(0.0))
}

/// `sightTriangle({driver, minorDir, majorDir, minorLeg, majorLeg})`.
pub fn sight_triangle(driver: P, minor_dir: P, major_dir: P, minor_leg: f64, major_leg: f64) -> Vec<P> {
    let m = unit(minor_dir);
    let mm = unit(major_dir);
    vec![
        driver,
        P { x: driver.x + m.x * minor_leg, y: driver.y + m.y * minor_leg },
        P { x: driver.x + mm.x * major_leg, y: driver.y + mm.y * major_leg },
    ]
}
fn pip(p: P, poly: &[P]) -> bool {
    let mut c = false;
    let mut j = poly.len() as i64 - 1;
    let mut i = 0usize;
    while i < poly.len() {
        let a = poly[i];
        let b = poly[j as usize];
        if (a.y > p.y) != (b.y > p.y) && p.x < ((b.x - a.x) * (p.y - a.y)) / (b.y - a.y) + a.x {
            c = !c;
        }
        j = i as i64;
        i += 1;
    }
    c
}
fn seg_x(a: P, b: P, c: P, d: P) -> bool {
    let r = sub(b, a);
    let s = sub(d, c);
    let den = crs(r, s);
    if den.abs() < 1e-12 {
        return false;
    }
    let ca = sub(c, a);
    let t = crs(ca, s) / den;
    let u = crs(ca, r) / den;
    (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)
}
/// `triangleBlocked(tri, obstacles)` → the obstacle indices that intrude.
pub fn triangle_blocked(tri: &[P], obstacles: &Value) -> Vec<usize> {
    let mut hit = Vec::new();
    for (k, o) in arr(Some(obstacles)).iter().enumerate() {
        let poly = pts(o.get("pts").or(Some(o)));
        if poly.len() < 3 {
            continue;
        }
        let mut blocked = poly.iter().any(|p| pip(*p, tri)) || tri.iter().any(|p| pip(*p, &poly));
        let mut i = 0usize;
        while !blocked && i < poly.len() {
            for j in 0..3 {
                if blocked {
                    break;
                }
                if seg_x(poly[i], poly[(i + 1) % poly.len()], tri[j], tri[(j + 1) % 3]) {
                    blocked = true;
                }
            }
            i += 1;
        }
        if blocked {
            hit.push(k);
        }
    }
    hit
}

/// `offsetLine(line, d)`: left of the direction +, corners mitred (limited to 4×d).
pub fn offset_line(line: &[P], d: f64) -> Vec<P> {
    let n = line.len();
    if n < 2 {
        return line.to_vec();
    }
    let mut dirs = Vec::new();
    for i in 0..n - 1 {
        dirs.push(unit(sub(line[i + 1], line[i])));
    }
    let mut out = Vec::new();
    for i in 0..n {
        let a = dirs[i.saturating_sub(1).min(n - 2)];
        let b = dirs[i.min(n - 2)];
        let na = P { x: -a.y, y: a.x };
        let nb = P { x: -b.y, y: b.x };
        let m = P { x: na.x + nb.x, y: na.y + nb.y };
        if len(m) < 1e-9 {
            out.push(P { x: line[i].x + na.x * d, y: line[i].y + na.y * d });
            continue;
        }
        let cos_half = dot(unit(m), na);
        let sc = (1.0 / cos_half.max(0.25)).min(4.0);
        let mm = unit(m);
        out.push(P { x: line[i].x + mm.x * d * sc, y: line[i].y + mm.y * d * sc });
    }
    out
}

/// `sliceLine(line, from, to)`: the part of the polyline between two distances along it.
pub fn slice_line(line: &[P], from: f64, to: f64) -> Vec<P> {
    let mut out = Vec::new();
    let mut run = 0.0;
    for i in 0..line.len().saturating_sub(1) {
        let a = line[i];
        let b = line[i + 1];
        let l = len(sub(b, a));
        let s = (from - run).max(0.0);
        let e = (to - run).min(l);
        if e > s + 1e-12 && l > 0.0 {
            let p = P { x: a.x + ((b.x - a.x) * s) / l, y: a.y + ((b.y - a.y) * s) / l };
            let q = P { x: a.x + ((b.x - a.x) * e) / l, y: a.y + ((b.y - a.y) * e) / l };
            if out.last().is_none_or(|last: &P| len(sub(*last, p)) > 1e-9) {
                out.push(p);
            }
            out.push(q);
        }
        run += l;
    }
    out
}

/// `dashSegments(line, {dash, gap, from, to, phase})`.
pub fn dash_segments(line: &[P], dash: f64, gap: f64, from: f64, to: f64, phase: f64) -> Vec<Vec<P>> {
    let total = poly_len(line);
    let end = to.min(total);
    let mut segs = Vec::new();
    let mut s = from - phase;
    while s < end - 1e-9 {
        let a = s.max(from);
        let b = (s + dash).min(end);
        if b > a + 1e-9 {
            segs.push(slice_line(line, a, b));
        }
        s += dash + gap;
    }
    segs
}

fn marking(kind: &str) -> Value {
    match kind {
        "centre-double" => json!({ "colour": "yellow", "width": 0.1, "gapBetween": 0.1, "dashed": false, "lines": 2 }),
        "centre-dashed" => json!({ "colour": "yellow", "width": 0.1, "dashed": true, "dash": 3.0, "gap": 9.0 }),
        "lane-dashed" => json!({ "colour": "white", "width": 0.1, "dashed": true, "dash": 3.0, "gap": 9.0 }),
        "lane-solid" => json!({ "colour": "white", "width": 0.1, "dashed": false }),
        "edge" => json!({ "colour": "white", "width": 0.1, "dashed": false }),
        "stop-bar" => json!({ "colour": "white", "width": 0.6, "dashed": false }),
        "crosswalk" => json!({ "colour": "white", "width": 0.4, "dashed": false }),
        _ => json!({ "colour": "white", "width": 0.1, "dashed": false }),
    }
}

/// `stripe(line, plan)`.
pub fn stripe(line: &[P], plan: &Value) -> Value {
    let total = poly_len(line);
    let mut brk: Vec<(f64, f64)> = arr(plan.get("breaks")).iter().map(|b| (n(Some(b), "from", 0.0), n(Some(b), "to", 0.0))).collect();
    brk.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut items: Vec<Value> = Vec::new();
    let mk = |kind: &str| -> Value {
        let mut m = marking(kind);
        if let (Some(o), Some(ov)) = (m.as_object_mut(), plan.get("marking").and_then(|x| x.get(kind)).and_then(Value::as_object)) {
            for (k, v) in ov {
                o.insert(k.clone(), v.clone());
            }
        }
        m
    };
    let mut spans: Vec<(f64, f64)> = Vec::new();
    let mut at = 0.0;
    for (from, to) in &brk {
        if *from > at {
            spans.push((at, from.min(total)));
        }
        at = at.max(*to);
    }
    if at < total {
        spans.push((at, total));
    }
    let emit = |kind: &str, off: f64, tag: &str, items: &mut Vec<Value>| {
        let m = mk(kind);
        let base = if off == 0.0 { line.to_vec() } else { offset_line(line, off) };
        let dashed = m.get("dashed").and_then(Value::as_bool).unwrap_or(false);
        for (s0, e0) in &spans {
            if dashed {
                for seg in dash_segments(&base, n(Some(&m), "dash", 3.0), n(Some(&m), "gap", 9.0), *s0, *e0, 0.0) {
                    items.push(json!({ "kind": kind, "tag": tag, "pts": jpts(&seg), "width": n(Some(&m), "width", 0.1), "colour": s(Some(&m), "colour", "white"), "dashed": true }));
                }
            } else {
                let seg = slice_line(&base, *s0, *e0);
                if seg.len() > 1 {
                    items.push(json!({ "kind": kind, "tag": tag, "pts": jpts(&seg), "width": n(Some(&m), "width", 0.1), "colour": s(Some(&m), "colour", "white"), "dashed": false }));
                }
            }
        }
    };
    let w = n(Some(plan), "laneWidth", 0.0);
    let cw = n(Some(plan), "centreWidth", 0.0);
    let centre = s(Some(plan), "centre", "none");
    if centre == "double" {
        let g = (n(Some(&mk("centre-double")), "gapBetween", 0.1) + n(Some(&mk("centre-double")), "width", 0.1)) / 2.0;
        emit("centre-double", g, "L", &mut items);
        emit("centre-double", -g, "R", &mut items);
    } else if centre == "dashed" {
        emit("centre-dashed", 0.0, "", &mut items);
    }
    let half = cw / 2.0;
    let ll = plan.get("lanesLeft").and_then(Value::as_f64).unwrap_or(0.0) as i64;
    let lr = plan.get("lanesRight").and_then(Value::as_f64).unwrap_or(0.0) as i64;
    for i in 1..ll {
        emit("lane-dashed", half + i as f64 * w, &format!("L{i}"), &mut items);
    }
    for i in 1..lr {
        emit("lane-dashed", -(half + i as f64 * w), &format!("R{i}"), &mut items);
    }
    if plan.get("edge").and_then(Value::as_bool) != Some(false) {
        let edge_in = n(Some(plan), "edgeIn", 0.0);
        if ll > 0 {
            emit("edge", half + ll as f64 * w - edge_in, "L", &mut items);
        }
        if lr > 0 {
            emit("edge", -(half + lr as f64 * w - edge_in), "R", &mut items);
        }
    }
    let mut q = Map::new();
    let mut painted = 0.0;
    for it in &items {
        let l = poly_len(&pts(it.get("pts")));
        let kind = s(Some(it), "kind", "");
        *q.entry(kind.clone()).or_insert(json!(0.0)) = json!(q.get(&kind).and_then(Value::as_f64).unwrap_or(0.0) + l);
        painted += l * n(Some(it), "width", 0.0);
    }
    let total_len: f64 = q.values().filter_map(Value::as_f64).sum();
    json!({ "items": items, "quantities": { "length": Value::Object(q), "paintedArea": painted, "total": total_len } })
}

/// `crosswalk(centre, dir, width, {style, bar, gap, length})`.
pub fn crosswalk(centre: P, dir: P, width: f64, opts: &Value) -> Vec<Vec<P>> {
    let d = unit(dir);
    let nn = P { x: -d.y, y: d.x };
    let bar = n(Some(opts), "bar", 0.4);
    let gap = n(Some(opts), "gap", 0.6);
    let length = n(Some(opts), "length", 3.0);
    let style = s(Some(opts), "style", "continental");
    let mut bars: Vec<Vec<P>> = Vec::new();
    if style == "ladder" {
        for sgn in [-1.0, 1.0] {
            let o = sgn * (length - bar) / 2.0;
            let c = |dx: f64, dy: f64| P { x: centre.x + dx + nn.x * dy, y: centre.y + dy + nn.y * dy };
            let _ = c;
            let p = |along: f64, side: f64| P { x: centre.x + d.x * along + nn.x * side, y: centre.y + d.y * along + nn.y * side };
            bars.push(vec![
                p(-width / 2.0, o - bar / 2.0),
                p(width / 2.0, o - bar / 2.0),
                p(width / 2.0, o + bar / 2.0),
                p(-width / 2.0, o + bar / 2.0),
            ]);
        }
        return bars;
    }
    let count = ((width + gap) / (bar + gap)).floor().max(1.0);
    let used = count * bar + (count - 1.0) * gap;
    let start = -used / 2.0;
    let mut i = 0.0;
    while i < count {
        let side0 = start + i * (bar + gap);
        let a = P { x: centre.x + d.x * side0, y: centre.y + d.y * side0 };
        bars.push(vec![
            P { x: a.x - nn.x * length / 2.0, y: a.y - nn.y * length / 2.0 },
            P { x: a.x + d.x * bar - nn.x * length / 2.0, y: a.y + d.y * bar - nn.y * length / 2.0 },
            P { x: a.x + d.x * bar + nn.x * length / 2.0, y: a.y + d.y * bar + nn.y * length / 2.0 },
            P { x: a.x + nn.x * length / 2.0, y: a.y + nn.y * length / 2.0 },
        ]);
        i += 1.0;
    }
    bars
}

/// `crossingsFor(inter, opts)`: crosswalk bars and stop bars on each leg.
pub fn crossings_for(inter: &Value, opts: &Value) -> Value {
    let mut out: Vec<Value> = Vec::new();
    let centre = pt(inter.get("centre"));
    let gap = n(Some(opts), "gap", 1.5);
    let stop_gap = n(Some(opts), "stopGap", 1.2);
    let length = n(Some(opts), "length", 3.0);
    let stop_width = n(Some(opts), "stopWidth", 0.6);
    for (i, l) in arr(inter.get("legs")).iter().enumerate() {
        let dir = pt(l.get("dir"));
        let hw = n(Some(l), "halfWidth", 0.0);
        let leglen = n(Some(l), "length", 0.0);
        let mut reach: f64 = 0.0;
        for c in arr(inter.get("corners")) {
            let Some(f) = c.get("fillet").filter(|f| f.is_object()) else { continue };
            for q in [pt(f.get("T1")), pt(f.get("T2"))] {
                let rel = sub(q, centre);
                let along = dot(rel, dir);
                let side = crs(dir, rel).abs();
                if side > hw - 1e-6 && side < hw + 1e-6 {
                    reach = reach.max(along);
                }
            }
        }
        if reach + gap + length + stop_gap > leglen {
            continue;
        }
        let at = reach + gap + length / 2.0;
        let ctr = P { x: centre.x + dir.x * at, y: centre.y + dir.y * at };
        let width = 2.0 * hw;
        let sb = reach + gap + length + stop_gap;
        let nn = P { x: dir.y, y: -dir.x };
        let mid = P { x: centre.x + dir.x * sb + nn.x * hw / 2.0, y: centre.y + dir.y * sb + nn.y * hw / 2.0 };
        let bars = crosswalk(ctr, P { x: -dir.y, y: dir.x }, width, opts);
        let sbp = |along: f64, side: f64| P { x: mid.x + dir.x * along + nn.x * side, y: mid.y + dir.y * along + nn.y * side };
        let stop = vec![
            sbp(-stop_width / 2.0, -hw / 2.0),
            sbp(stop_width / 2.0, -hw / 2.0),
            sbp(stop_width / 2.0, hw / 2.0),
            sbp(-stop_width / 2.0, hw / 2.0),
        ];
        out.push(json!({ "leg": l.get("name").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| i.to_string()), "centre": jp(ctr), "dir": jp(dir), "width": width, "bars": bars.iter().map(|b| jpts(b)).collect::<Vec<_>>(), "stopBar": jpts(&stop) }));
    }
    Value::Array(out)
}

fn sign_info(kind: &str) -> Option<(&'static str, f64)> {
    match kind {
        "stop" => Some(("R1-1", 0.75)),
        "yield" => Some(("R1-2", 0.9)),
        "speed" => Some(("R2-1", 0.6)),
        "street" => Some(("D3-1", 0.9)),
        "no-parking" => Some(("R7-1", 0.3)),
        "crossing" => Some(("W11-2", 0.9)),
        _ => None,
    }
}
/// `signsFor(line, plan)`: the schedule with the position of each sign and the counts by kind.
pub fn signs_for(line: &[P], plan: &Value) -> Value {
    let total = poly_len(line);
    let mut out: Vec<Value> = Vec::new();
    let at = |sta: f64| -> (P, P) {
        let sta = sta.clamp(0.0, total);
        let p = slice_line(line, 0.0, sta);
        let q = p.last().copied().unwrap_or_else(|| line.first().copied().unwrap_or(P { x: 0.0, y: 0.0 }));
        let r = slice_line(line, sta, (sta + 0.01).min(total));
        let d = if r.len() > 1 {
            unit(sub(*r.last().unwrap_or(&q), r[0]))
        } else {
            unit(sub(*line.last().unwrap_or(&q), line[line.len().saturating_sub(2)]))
        };
        (q, d)
    };
    let mut add = |v: &Value, station: f64| {
        let kind = s(Some(v), "kind", "");
        let Some((code, size_default)) = sign_info(&kind) else { return };
        let (p, d) = at(station);
        let nn = P { x: -d.y, y: d.x };
        let sg = if s(Some(v), "side", "R") == "L" { 1.0 } else { -1.0 };
        let off = v.get("offset").and_then(Value::as_f64).unwrap_or(2.0);
        let size = v.get("size").and_then(Value::as_f64).unwrap_or(size_default);
        out.push(json!({ "kind": kind, "code": code, "text": s(Some(v), "text", ""), "station": station, "side": s(Some(v), "side", "R"), "offset": off, "size": size,
            "x": p.x + nn.x * sg * off, "y": p.y + nn.y * sg * off, "facing": (-d.y * sg).atan2(-d.x * sg) }));
    };
    for sl in arr(plan.get("signs")) {
        add(sl, n(Some(sl), "station", 0.0));
    }
    for r in arr(plan.get("repeat")) {
        let every = n(Some(r), "every", 1.0);
        if every <= 0.0 {
            continue;
        }
        let from = n(Some(r), "from", 0.0);
        let to = n(Some(r), "to", total).min(total);
        let mut sta = from;
        while sta <= to + 1e-9 {
            add(r, sta);
            sta += every;
        }
    }
    out.sort_by(|a, b| n(Some(a), "station", 0.0).partial_cmp(&n(Some(b), "station", 0.0)).unwrap_or(std::cmp::Ordering::Equal));
    let mut counts2 = Map::new();
    for sl in &out {
        let k = s(Some(sl), "kind", "");
        let c = counts2.get(&k).and_then(Value::as_u64).unwrap_or(0) + 1;
        counts2.insert(k, json!(c));
    }
    json!({ "signs": out, "counts": Value::Object(counts2) })
}

/// `roadQuantities({intersections, stripes, signs})`.
pub fn road_quantities(input: &Value) -> Value {
    let mut pi = 0.0;
    let mut cr = 0.0;
    for i in arr(input.get("intersections")) {
        pi += n(Some(i), "area", 0.0);
        cr += n(Some(i), "curbLength", 0.0);
    }
    let (mut striping, mut painted) = (0.0, 0.0);
    for q in arr(input.get("stripes")) {
        let qt = q.get("quantities").unwrap_or(&Value::Null);
        striping += n(Some(qt), "total", 0.0);
        painted += n(Some(qt), "paintedArea", 0.0);
    }
    let signs: usize = arr(input.get("signs")).iter().map(|g| arr(g.get("signs")).len()).sum();
    json!({ "pavementIntersections": pi, "curbReturn": cr, "striping": striping, "paintedArea": painted, "signs": signs })
}
