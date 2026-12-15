//! junction-corner.js — the corners and the turn lanes of a junction (0.12 SU.1937c): the curb returns as the circular
//! fillets of intersection.js between the two edges of pavement, the corner patch (the polygon and its elevations: the
//! through road's lane plane along its edge, the side road's along its edge, the arc eased 3u²−2u³, the inside the mean
//! value interpolation), the corner area, laneZ, the turn widenings and widthAt, and the return-radius / turn defaults and
//! the untrusted `returns` / `turns` of a corridor.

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
    clippy::cast_sign_loss,
    clippy::manual_range_contains
)]

use crate::alignment::Alignment;
use crate::intersection::corner_fillet;
use crate::js::arr;
use crate::junction::{MIN_ANGLE, P, Road, pad_z_at, tangent_cross};
use serde_json::{Map, Value, json};

pub const DEFAULT_RADIUS_M: f64 = 9.0;
pub const DEFAULT_RADIUS_FT: f64 = 30.0;
pub const MAX_RADIUS: f64 = 500.0;
fn ease(u: f64) -> f64 {
    if u <= 0.0 {
        0.0
    } else if u >= 1.0 {
        1.0
    } else {
        u * u * (3.0 - 2.0 * u)
    }
}
fn hyp(a: P, b: P) -> f64 {
    (b.x - a.x).hypot(b.y - a.y)
}
fn dot(a: P, b: P) -> f64 {
    a.x * b.x + a.y * b.y
}
fn crs(a: P, b: P) -> f64 {
    a.x * b.y - a.y * b.x
}
fn p_of(v: &Value) -> P {
    P { x: v.get("x").and_then(Value::as_f64).unwrap_or(0.0), y: v.get("y").and_then(Value::as_f64).unwrap_or(0.0) }
}
fn jp(p: P) -> Value {
    json!({ "x": p.x, "y": p.y })
}
fn n(v: Option<&Value>, k: &str, d: f64) -> f64 {
    v.and_then(|v| v.get(k)).and_then(Value::as_f64).unwrap_or(d)
}
fn s(v: Option<&Value>, k: &str, d: &str) -> String {
    v.and_then(|v| v.get(k)).and_then(Value::as_str).unwrap_or(d).to_string()
}

/// The return radius a junction starts from: the plan intersection (`geo.junctions`) within `tol` of the point, else the
/// default for the units.
pub fn default_radius(units: &str, plan: &Value, at: Option<P>, tol: f64) -> f64 {
    let lim = if tol > 0.0 {
        tol
    } else if units == "m" {
        15.0
    } else {
        50.0
    };
    let (Some(at), Some(list)) = (at, plan.as_array()) else { return if units == "m" { DEFAULT_RADIUS_M } else { DEFAULT_RADIUS_FT } };
    let mut best: Option<f64> = None;
    let mut bd = f64::INFINITY;
    for g in list {
        let c = g.get("centre").map(p_of);
        let Some(c) = c else { continue };
        let r = g.get("radius").and_then(Value::as_f64);
        let Some(r) = r.filter(|r| *r >= 0.0) else { continue };
        let d = hyp(c, at);
        if d <= lim && d < bd {
            bd = d;
            best = Some(r);
        }
    }
    best.unwrap_or(if units == "m" { DEFAULT_RADIUS_M } else { DEFAULT_RADIUS_FT })
}

/// `turnDefaults(units)`: the placeholder lane width, taper and storage.
pub fn turn_defaults(units: &str) -> Value {
    if units == "m" { json!({ "w": 3.3, "taper": 30.0, "storage": 30.0 }) } else { json!({ "w": 11.0, "taper": 100.0, "storage": 100.0 }) }
}

/// A junction id: `major|minor|end` with `end` ∈ start / end / x and an optional `#n`.
pub fn jid_ok(k: &str) -> bool {
    let parts: Vec<&str> = k.split('|').collect();
    if parts.len() != 3 {
        return false;
    }
    let ok_part =
        |p: &str| !p.is_empty() && p.chars().count() <= 60 && p.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | ':' | '-'));
    if !ok_part(parts[0]) || !ok_part(parts[1]) {
        return false;
    }
    let last = parts[2];
    let (head, tail) = match last.find('#') {
        Some(i) => (&last[..i], Some(&last[i + 1..])),
        None => (last, None),
    };
    if !matches!(head, "start" | "end" | "x") {
        return false;
    }
    match tail {
        None => true,
        Some(t) => !t.is_empty() && t.chars().count() <= 3 && t.chars().all(|c| c.is_ascii_digit()),
    }
}

/// `cleanReturns(o)`: the corridor's `returns` (untrusted).
pub fn clean_returns(o: Option<&Value>) -> Option<Value> {
    let o = o?.as_object()?;
    let mut out = Map::new();
    for (k, v) in o.iter().take(60) {
        if !jid_ok(k) || !v.is_object() {
            continue;
        }
        let mut e = Map::new();
        if let Some(r) = v.get("r").and_then(Value::as_f64).filter(|r| *r >= 0.0 && *r <= MAX_RADIUS) {
            e.insert("r".into(), json!(r));
        }
        if let Some(cs) = v.get("c").and_then(Value::as_object) {
            let mut c = Map::new();
            for (ck, cv) in cs {
                if matches!(ck.as_str(), "bb" | "bf" | "fb" | "ff") {
                    if let Some(r) = cv.as_f64().filter(|r| *r >= 0.0 && *r <= MAX_RADIUS) {
                        c.insert(ck.clone(), json!(r));
                    }
                }
            }
            if !c.is_empty() {
                e.insert("c".into(), Value::Object(c));
            }
        }
        if !e.is_empty() {
            out.insert(k.clone(), Value::Object(e));
        }
    }
    if out.is_empty() { None } else { Some(Value::Object(out)) }
}

/// `cleanTurns(list, units)`: the corridor's `turns` (untrusted), one per junction + approach.
pub fn clean_turns(list: Option<&Value>, units: &str) -> Vec<Value> {
    let Some(arr_v) = list.and_then(Value::as_array) else { return Vec::new() };
    let d = turn_defaults(units);
    let (dw, dt, ds) = (n(Some(&d), "w", 11.0), n(Some(&d), "taper", 100.0), n(Some(&d), "storage", 100.0));
    let num = |v: Option<&Value>, dv: f64, lo: f64, hi: f64| v.and_then(Value::as_f64).filter(|x| *x >= lo && *x <= hi).unwrap_or(dv);
    let mut out: Vec<Value> = Vec::new();
    for q in arr_v.iter().take(16) {
        let qj = q.get("j").map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).unwrap_or_default();
        if !q.is_object() || !jid_ok(&qj) {
            continue;
        }
        let approach = s(Some(q), "approach", "");
        let turn = s(Some(q), "turn", "");
        if !matches!(approach.as_str(), "before" | "after") || !matches!(turn.as_str(), "left" | "right") {
            continue;
        }
        if out.iter().any(|x| {
            x.get("j").and_then(Value::as_str) == Some(qj.as_str()) && x.get("approach").and_then(Value::as_str) == Some(approach.as_str())
        }) {
            continue;
        }
        out.push(json!({ "j": qj, "approach": approach, "turn": turn, "w": num(q.get("w"), dw, 0.5, 100.0),
            "taper": num(q.get("taper"), dt, 0.0, 2000.0), "storage": num(q.get("storage"), ds, 0.0, 2000.0) }));
        if out.len() >= 8 {
            break;
        }
    }
    out
}

/// `cornerArea(interior, r)`: the area between a corner and its arc.
pub fn corner_area(interior: f64, r: f64) -> f64 {
    r * r * (1.0 / (interior / 2.0).tan() - (std::f64::consts::PI - interior) / 2.0)
}

fn bearing_of(from: P, to: P) -> f64 {
    let mut a = (to.y - from.y).atan2(to.x - from.x) * 180.0 / std::f64::consts::PI;
    if a < 0.0 {
        a += 360.0;
    }
    a
}

fn zero_corner(base: Map<String, Value>, clamped: bool, bearing: f64) -> Value {
    let mut o = base;
    o.insert("radius".into(), json!(0.0));
    o.insert("clamped".into(), json!(clamped));
    o.insert("T1".into(), o.get("C").cloned().unwrap_or(Value::Null));
    o.insert("T2".into(), o.get("C").cloned().unwrap_or(Value::Null));
    o.insert("centre".into(), o.get("C").cloned().unwrap_or(Value::Null));
    o.insert("arc".into(), json!([]));
    o.insert("tangent".into(), json!(0.0));
    o.insert("area".into(), json!(0.0));
    o.insert("length".into(), json!(0.0));
    o.insert("bearing".into(), json!(bearing));
    Value::Object(o)
}

/// `junctionCorners(j, major, minor, {radius, radii, extra})`: the corners of one junction, the fillets and the problems.
pub fn junction_corners(
    j: &Value,
    major: &Road,
    minor: &Road,
    radius: f64,
    radii: Option<&Value>,
    extra: Option<&dyn Fn(&str, &str, &str) -> f64>,
) -> Value {
    let mut problems: Vec<Value> = Vec::new();
    if !major.al.ok() || !minor.al.ok() {
        return json!({ "corners": [], "problems": problems });
    }
    let angle = n(Some(j), "angle", 0.0);
    if angle < MIN_ANGLE - 1e-9 {
        problems.push(json!({ "code": "angle", "angle": angle }));
        return json!({ "corners": [], "problems": problems });
    }
    let sta_major = n(Some(j), "staMajor", 0.0);
    let sta_minor = n(Some(j), "staMinor", 0.0);
    let Some(xv) = tangent_cross(&major.al, sta_major, &minor.al, sta_minor) else { return json!({ "corners": [], "problems": problems }) };
    let (Some(pm), Some(pn)) = (major.al.point_at(n(Some(&xv), "staA", 0.0)), minor.al.point_at(n(Some(&xv), "staB", 0.0))) else {
        return json!({ "corners": [], "problems": problems });
    };
    let x0 = P { x: n(Some(&xv), "x", 0.0), y: n(Some(&xv), "y", 0.0) };
    let sta_a = n(Some(&xv), "staA", 0.0);
    let sta_b = n(Some(&xv), "staB", 0.0);
    let dm = P { x: pm.dir.cos(), y: pm.dir.sin() };
    let dn = P { x: pn.dir.cos(), y: pn.dir.sin() };
    let end = s(Some(j), "end", "x");
    let mut legs: Vec<(&'static str, P, f64)> = Vec::new();
    if end != "start" {
        legs.push(("b", P { x: -dn.x, y: -dn.y }, sta_b - minor.from));
    }
    if end != "end" {
        legs.push(("f", dn, minor.to - sta_b));
    }
    let majors: Vec<(&'static str, P, f64)> = vec![("f", dm, major.to - sta_a), ("b", P { x: -dm.x, y: -dm.y }, sta_a - major.from)];
    let nm = P { x: -dm.y, y: dm.x };
    let mut corners: Vec<Value> = Vec::new();
    for (lgk, m, avail_lg) in &legs {
        for (mjk, big_m, avail_mj) in &majors {
            let nmn = P { x: -m.y, y: m.x };
            let sn = crs(*m, *big_m);
            if sn.abs() < 1e-6 || *avail_lg <= 1e-6 || *avail_mj <= 1e-6 {
                continue;
            }
            let sgn_n = if dot(nmn, *big_m) >= 0.0 { 1.0 } else { -1.0 };
            let along_fwd = dot(*m, dn) > 0.0;
            let side_minor = if (sgn_n > 0.0) == along_fwd { "L" } else { "R" };
            let sgn_m = if dot(nm, *m) >= 0.0 { 1.0 } else { -1.0 };
            let side_major = if sgn_m > 0.0 { "L" } else { "R" };
            let ex = |key: &str, side: &str, leg: &str| extra.map_or(0.0, |f| f(key, side, leg));
            let off_n = n(minor.w.get(side_minor), "pave", 0.0) + ex(&minor.key, side_minor, lgk);
            let off_m = n(major.w.get(side_major), "pave", 0.0) + ex(&major.key, side_major, mjk);
            let a = P { x: nmn.x * sgn_n * off_n, y: nmn.y * sgn_n * off_n };
            let b = P { x: nm.x * sgn_m * off_m, y: nm.y * sgn_m * off_m };
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let den = -crs(*m, *big_m);
            let tau = (dx * -big_m.y - dy * -big_m.x) / den;
            let sigma = (m.x * dy - m.y * dx) / den;
            let c = P { x: x0.x + a.x + m.x * tau, y: x0.y + a.y + m.y * tau };
            let psi = dot(*m, *big_m).clamp(-1.0, 1.0).acos();
            let key = format!("{lgk}{mjk}");
            let requested = radii.and_then(|r| r.get(key.as_str())).and_then(Value::as_f64).unwrap_or(radius);
            let kind = if psi < std::f64::consts::FRAC_PI_2 - 1e-6 {
                "acute"
            } else if psi > std::f64::consts::FRAC_PI_2 + 1e-6 {
                "obtuse"
            } else {
                "right"
            };
            let mut base = Map::new();
            base.insert("key".into(), json!(key));
            base.insert("minorLeg".into(), json!(lgk));
            base.insert("majorLeg".into(), json!(mjk));
            base.insert("sideMinor".into(), json!(side_minor));
            base.insert("sideMajor".into(), json!(side_major));
            base.insert("C".into(), jp(c));
            base.insert("interior".into(), json!(psi));
            base.insert("turn".into(), json!(std::f64::consts::PI - psi));
            base.insert("kind".into(), json!(kind));
            base.insert("requested".into(), json!(requested));
            if !(requested > 0.0) {
                corners.push(zero_corner(base, false, bearing_of(x0, c)));
                continue;
            }
            let mut r = requested;
            let mut clamped = false;
            let t0 = r / (psi / 2.0).tan();
            let tmax = (0.95 * avail_lg - tau).min(0.95 * avail_mj - sigma);
            if t0 > tmax {
                if !(tmax > 1e-3) {
                    problems.push(json!({ "code": "radius.none", "corner": key }));
                    corners.push(zero_corner(base, true, bearing_of(x0, c)));
                    continue;
                }
                r = tmax * (psi / 2.0).tan();
                clamped = true;
                problems.push(json!({ "code": "radius.long", "corner": key, "requested": requested, "radius": r }));
            }
            let Some(f) = corner_fillet(
                crate::intersection::P { x: c.x, y: c.y },
                crate::intersection::P { x: m.x, y: m.y },
                crate::intersection::P { x: big_m.x, y: big_m.y },
                r,
                0.06,
            ) else {
                corners.push(zero_corner(base, clamped, bearing_of(x0, c)));
                continue;
            };
            let centre = f.get("centre").map(p_of).unwrap_or(c);
            let mut o = base;
            o.insert("radius".into(), json!(r));
            o.insert("clamped".into(), json!(clamped));
            o.insert("T1".into(), f.get("T1").cloned().unwrap_or(Value::Null));
            o.insert("T2".into(), f.get("T2").cloned().unwrap_or(Value::Null));
            o.insert("centre".into(), f.get("centre").cloned().unwrap_or(Value::Null));
            o.insert("arc".into(), f.get("arc").cloned().unwrap_or(json!([])));
            o.insert("tangent".into(), f.get("tangent").cloned().unwrap_or(Value::Null));
            o.insert("area".into(), json!(corner_area(psi, r)));
            o.insert("length".into(), f.get("length").cloned().unwrap_or(Value::Null));
            o.insert("bearing".into(), json!(bearing_of(c, centre)));
            corners.push(Value::Object(o));
        }
    }
    json!({ "corners": corners, "problems": problems })
}

/// `laneZ(info, al)` → a function giving a built corridor's lane plane elevation at a plan point (the centreline and the
/// edge of pavement, extended outward at the lane's cross slope).
pub fn lane_z<'a>(info: &'a Value, al: &'a Alignment) -> impl Fn(f64, f64) -> Option<f64> + 'a {
    let secs = arr(info.get("sections")).to_vec();
    move |x: f64, y: f64| {
        let n_sec = secs.len();
        if n_sec < 2 || !al.ok() {
            return None;
        }
        let q = al.station_offset(x, y)?;
        let outside = q.outside || q.sta < n(secs.first(), "sta", 0.0) - 1e-6 || q.sta > n(secs.last(), "sta", 0.0) + 1e-6;
        if outside {
            return None;
        }
        let side = if q.off >= 0.0 { "R" } else { "L" };
        let o = q.off.abs();
        let plane = |s: &Value| -> (f64, f64) {
            let a = s.get("det").and_then(|d| d.get(side)).or_else(|| s.get(side));
            let side_v = s.get(side);
            let cl_pt = arr(a).first().cloned().unwrap_or(Value::Null);
            let eop_pt = arr(side_v).get(1).cloned().unwrap_or(Value::Null);
            let cl = P { x: n(Some(&cl_pt), "x", 0.0), y: n(Some(&cl_pt), "y", 0.0) };
            let eop = P { x: n(Some(&eop_pt), "x", 0.0), y: n(Some(&eop_pt), "y", 0.0) };
            let cz = n(Some(&cl_pt), "z", 0.0);
            let ez = n(Some(&eop_pt), "z", 0.0);
            let d = hyp(cl, eop);
            (cz, if d > 1e-9 { (cz - ez) / d } else { 0.0 })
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
        let (az, ak) = plane(&secs[lo]);
        let (bz, bk) = plane(&secs[hi]);
        let l = n(secs.get(hi), "sta", 0.0) - n(secs.get(lo), "sta", 0.0);
        let f = if l > 1e-9 { ((q.sta - n(secs.get(lo), "sta", 0.0)) / l).clamp(0.0, 1.0) } else { 0.0 };
        let za = az - o * ak;
        let zb = bz - o * bk;
        Some(za + f * (zb - za))
    }
}

fn unit(a: P, b: P) -> P {
    let l = hyp(a, b);
    if l == 0.0 { P { x: 0.0, y: 0.0 } } else { P { x: (b.x - a.x) / l, y: (b.y - a.y) / l } }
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
fn nearest_edge_dist(q: P, poly: &[Value]) -> f64 {
    let mut best = f64::INFINITY;
    for i in 0..poly.len() {
        let a = p_of(&poly[i]);
        let b = p_of(&poly[(i + 1) % poly.len()]);
        let (ex, ey) = (b.x - a.x, b.y - a.y);
        let l = ex * ex + ey * ey;
        let u = if l != 0.0 { (((q.x - a.x) * ex + (q.y - a.y) * ey) / l).clamp(0.0, 1.0) } else { 0.0 };
        best = best.min((q.x - a.x - ex * u).hypot(q.y - a.y - ey * u));
    }
    best
}

/// `cornerPiece(corner, zMinor, zMajor, {spacing, inset})`: the polygon C → T1 → the arc → T2 → C, its elevations, the mean
/// value grid inside and the breaklines / fan of the corner's surface patch.
pub fn corner_piece(
    corner: &Value,
    z_minor: &dyn Fn(f64, f64) -> Option<f64>,
    z_major: &dyn Fn(f64, f64) -> Option<f64>,
    spacing: f64,
    inset: f64,
) -> Option<Value> {
    let radius = n(Some(corner), "radius", 0.0);
    let arcv = arr(corner.get("arc"));
    if !(radius > 0.0) || arcv.len() < 3 {
        return None;
    }
    let sp = if spacing > 0.0 { spacing } else { (radius / 6.0).max(0.25) };
    let c = corner.get("C").map(p_of)?;
    let t1 = corner.get("T1").map(p_of)?;
    let t2 = corner.get("T2").map(p_of)?;
    let centre = corner.get("centre").map(p_of)?;
    let zn = |p: P| -> Option<f64> { z_minor(p.x, p.y).filter(|z| z.is_finite()) };
    let zm = |p: P| -> Option<f64> { z_major(p.x, p.y).filter(|z| z.is_finite()) };
    let z_c = zm(c).or_else(|| zn(c))?;
    let z1 = zn(t1).or(Some(z_c))?;
    let z2 = zm(t2).or(Some(z_c))?;
    let z_cn = zn(c).unwrap_or(z_c);
    let dz = z_c - z_cn;
    let lerp = |p: P, q: P, u: f64| -> P { P { x: p.x + (q.x - p.x) * u, y: p.y + (q.y - p.y) * u } };
    let n1 = (hyp(c, t1) / sp).ceil().max(2.0) as usize;
    let mut e1: Vec<Value> = Vec::new();
    for i in 0..=n1 {
        let u = i as f64 / n1 as f64;
        let p = lerp(c, t1, u);
        let z = if i == 0 {
            z_c
        } else if i == n1 {
            z1
        } else {
            zn(p).unwrap_or(z1) + (1.0 - u) * dz
        };
        e1.push(json!({ "x": p.x, "y": p.y, "z": z }));
    }
    let n2 = (hyp(t2, c) / sp).ceil().max(2.0) as usize;
    let mut e2: Vec<Value> = Vec::new();
    for i in 0..=n2 {
        let u = i as f64 / n2 as f64;
        let p = lerp(t2, c, u);
        let z = if i == 0 {
            z2
        } else if i == n2 {
            z_c
        } else {
            zm(p).unwrap_or(z_c)
        };
        e2.push(json!({ "x": p.x, "y": p.y, "z": z }));
    }
    let arc: Vec<P> = arcv.iter().map(p_of).collect();
    let mut len = 0.0;
    let mut cum = vec![0.0];
    for i in 1..arc.len() {
        len += hyp(arc[i], arc[i - 1]);
        cum.push(len);
    }
    let mut arc_z: Vec<Value> = arc
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let u = if len > 0.0 { cum[i] / len } else { 0.0 };
            json!({ "x": p.x, "y": p.y, "z": z1 + (z2 - z1) * ease(u) })
        })
        .collect();
    if let Some(first) = arc_z.first_mut().and_then(Value::as_object_mut) {
        first.insert("x".into(), json!(t1.x));
        first.insert("y".into(), json!(t1.y));
        first.insert("z".into(), json!(z1));
    }
    if let Some(last) = arc_z.last_mut().and_then(Value::as_object_mut) {
        last.insert("x".into(), json!(t2.x));
        last.insert("y".into(), json!(t2.y));
        last.insert("z".into(), json!(z2));
    }
    let nu1 = unit(t1, centre);
    let nu2 = unit(t2, centre);
    let k_c = inset / (1.0 + dot(nu1, nu2));
    let mut e1p: Vec<Value> = Vec::new();
    for (i, p) in e1.iter().enumerate() {
        let mut q = p_of(p);
        let z = n(Some(p), "z", 0.0);
        if i == 0 {
            q.x += (nu1.x + nu2.x) * k_c;
            q.y += (nu1.y + nu2.y) * k_c;
        } else {
            q.x += nu1.x * inset;
            q.y += nu1.y * inset;
        }
        e1p.push(json!({ "x": q.x, "y": q.y, "z": z }));
    }
    let mut e2p: Vec<Value> = Vec::new();
    for (i, p) in e2.iter().enumerate() {
        let mut q = p_of(p);
        let z = n(Some(p), "z", 0.0);
        if i == e2.len() - 1 {
            q.x += (nu1.x + nu2.x) * k_c;
            q.y += (nu1.y + nu2.y) * k_c;
        } else {
            q.x += nu2.x * inset;
            q.y += nu2.y * inset;
        }
        e2p.push(json!({ "x": q.x, "y": q.y, "z": z }));
    }
    if let (Some(last), Some(first)) = (e1p.last().and_then(Value::as_object), e2p.first().and_then(Value::as_object)) {
        if let Some(a) = arc_z.first_mut().and_then(Value::as_object_mut) {
            a.insert("x".into(), last.get("x").cloned().unwrap_or(Value::Null));
            a.insert("y".into(), last.get("y").cloned().unwrap_or(Value::Null));
        }
        if let Some(a) = arc_z.last_mut().and_then(Value::as_object_mut) {
            a.insert("x".into(), first.get("x").cloned().unwrap_or(Value::Null));
            a.insert("y".into(), first.get("y").cloned().unwrap_or(Value::Null));
        }
    }
    let mut poly: Vec<Value> = Vec::new();
    poly.extend(e1p.iter().cloned());
    if arc_z.len() > 2 {
        poly.extend(arc_z[1..arc_z.len() - 1].iter().cloned());
    }
    if e2p.len() > 1 {
        poly.extend(e2p[..e2p.len() - 1].iter().cloned());
    }
    let region: Vec<Value> = poly.iter().map(|p| json!({ "x": p.get("x"), "y": p.get("y") })).collect();
    let region_pts: Vec<P> = poly.iter().map(p_of).collect();
    let mv = pad_z_at(&json!({ "pts": poly }));
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let (mut zlo, mut zhi) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in &poly {
        let q = p_of(p);
        let z = n(Some(p), "z", 0.0);
        x0 = x0.min(q.x);
        y0 = y0.min(q.y);
        x1 = x1.max(q.x);
        y1 = y1.max(q.y);
        zlo = zlo.min(z);
        zhi = zhi.max(z);
    }
    let clear = sp * 0.35;
    let mut pts: Vec<Value> = Vec::new();
    let mut x = (x0 / sp).ceil() * sp;
    while x <= x1 {
        let mut y = (y0 / sp).ceil() * sp;
        while y <= y1 {
            let q = P { x, y };
            if point_in_poly(x, y, &region_pts) && nearest_edge_dist(q, &poly) >= clear {
                if let Some(z) = mv(x, y).filter(|z| z.is_finite()) {
                    pts.push(json!({ "x": x, "y": y, "z": z.clamp(zlo, zhi) }));
                }
            }
            y += sp;
        }
        x += sp;
    }
    let rev = |v: &[Value]| -> Vec<Value> { v.iter().rev().cloned().collect() };
    let breaklines = json!([{ "name": "return", "pts": arc_z }, { "name": "return-edge", "pts": rev(&e1p) }, { "name": "return-edge", "pts": rev(&e2p) }]);
    let mut fan: Vec<Value> = Vec::new();
    let c0 = e1p.first().cloned().unwrap_or(Value::Null);
    for i in 0..arc_z.len().saturating_sub(1) {
        fan.push(json!([{ "x": c0.get("x"), "y": c0.get("y"), "z": z_c }, arc_z[i], arc_z[i + 1]]));
    }
    Some(json!({ "region": region, "points": pts, "breaklines": breaklines, "poly": poly, "fan": fan }))
}

/// `widthAt(knots, sta)`: the widening at a station (linear between knots, 0 outside).
pub fn width_at(knots: &Value, sta: f64) -> f64 {
    let Some(k) = knots.as_array() else { return 0.0 };
    if k.len() < 2 {
        return 0.0;
    }
    let first = k[0].as_array().and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0);
    let last = k[k.len() - 1].as_array().and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0);
    if sta < first || sta > last {
        return 0.0;
    }
    for i in 1..k.len() {
        let s0 = k[i - 1].as_array().and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0);
        let w0 = k[i - 1].as_array().and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0);
        let s1 = k[i].as_array().and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0);
        let w1 = k[i].as_array().and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0);
        if sta <= s1 {
            return if s1 - s0 < 1e-9 { w0.max(w1) } else { w0 + ((sta - s0) / (s1 - s0)) * (w1 - w0) };
        }
    }
    0.0
}

/// `turnWidenings(corridor, junctions, key, {units, from, to})`: the turn lanes as widening knots.
pub fn turn_widenings(corridor: &Value, junctions: &Value, key: &str, units: &str, from: f64, to: f64) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let _ = units;
    for q in arr(corridor.get("turns")) {
        let jid = s(Some(q), "j", "");
        let Some(jn) = arr(Some(junctions))
            .iter()
            .find(|x| s(Some(x), "id", "") == jid && (s(Some(x), "major", "") == key || s(Some(x), "minor", "") == key))
        else {
            continue;
        };
        let Some(mouth) = jn.get("mouth").filter(|m| m.is_object()) else { continue };
        let role = if s(Some(jn), "major", "") == key { "major" } else { "minor" };
        let mouth_r = mouth.get(role).cloned().unwrap_or(Value::Null);
        let approach = s(Some(q), "approach", "");
        let Some(s_e) = mouth_r.get(&approach).and_then(Value::as_f64).filter(|x| x.is_finite()) else { continue };
        let other = mouth_r.get(if approach == "before" { "after" } else { "before" }).and_then(Value::as_f64);
        let dirn = if approach == "before" { -1.0 } else { 1.0 };
        let w = n(Some(q), "w", 11.0);
        let taper = n(Some(q), "taper", 100.0);
        let storage = n(Some(q), "storage", 100.0);
        let turn = s(Some(q), "turn", "right");
        let side = if (approach == "before") == (turn == "left") { "L" } else { "R" };
        let s_full = s_e + dirn * storage;
        let s_s = s_full + dirn * taper;
        let far = other.filter(|o| o.is_finite()).unwrap_or(s_e - dirn * 3.0 * w);
        let mut knots: Vec<[f64; 2]> = if approach == "before" {
            let mut v = Vec::new();
            if taper > 0.0 {
                v.push([s_s, 0.0]);
            } else {
                v.push([s_s - 1e-4, 0.0]);
            }
            v.push([s_full, w]);
            v.push([s_e, w]);
            v.push([far, 0.0]);
            v
        } else {
            let mut v = vec![[far, 0.0], [s_e, w], [s_full, w]];
            if taper > 0.0 {
                v.push([s_s, 0.0]);
            } else {
                v.push([s_s + 1e-4, 0.0]);
            }
            v
        };
        knots.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap_or(std::cmp::Ordering::Equal));
        let mut problems: Vec<Value> = Vec::new();
        if s_s.min(s_e) < from - 1e-6 || s_s.max(s_e) > to + 1e-6 {
            problems.push(json!({ "code": "turn.short", "need": (s_s - s_e).abs() }));
        }
        out.push(json!({ "jid": jid, "side": side, "approach": approach, "turn": turn, "w": w, "taper": taper, "storage": storage,
            "knots": knots.iter().map(|k| json!([k[0], k[1]])).collect::<Vec<_>>(), "from": s_s.min(far), "to": s_s.max(far), "mouth": s_e, "problems": problems }));
    }
    out
}
