//! swept.js — vehicle swept paths (0.6 WL.28): the placeholder design vehicles, the untrusted vehicle cleaner, the
//! steady-state radii of a tractor on a circle, the project's swept-path record, an alignment's lines and arcs as a
//! path, the drive forward and in reverse (the tractor and up to three trailers), a body's outline in a frame, the
//! swept area's outline loops — the sparse envelope (swept-envelope.js) and the dense grid — and the plan items of a
//! swept path (`sweptItems`).

use crate::alignment::{Alignment, Element};
use crate::i18n::t0;
use crate::js::{arr, hypot, is_object, jnum, max, min, slice16_range, string_of, string_or_empty, strip_controls, trim, truthy};
use serde_json::{Value, json};

/// `MAX_TRAILERS`: at most three trailers behind the tractor.
pub const MAX_TRAILERS: usize = 3;

/// `r(v) = Math.round(v * 0.3048 * 100) / 100` for the metric placeholders.
fn r2(v: f64) -> f64 {
    (v * 0.3048 * 100.0 + 0.5).floor() / 100.0
}

/// `VEHICLES(units)`: the named placeholder design vehicles (feet; metres scaled by 0.3048 and rounded).
pub fn vehicles(units: &str) -> Value {
    let mut ft = vec![
        json!({ "key": "car", "name": t0("sw.v.car"), "width": 7.0, "front": 3.0, "wheelbase": 11.0, "rear": 5.0, "track": 6.0, "maxSteer": 35.0, "trailers": [] }),
        json!({ "key": "su", "name": t0("sw.v.su"), "width": 8.0, "front": 4.0, "wheelbase": 20.0, "rear": 6.0, "track": 6.8, "maxSteer": 35.0, "trailers": [] }),
        json!({ "key": "bus", "name": t0("sw.v.bus"), "width": 8.5, "front": 7.0, "wheelbase": 25.0, "rear": 8.0, "track": 7.0, "maxSteer": 40.0, "trailers": [] }),
        json!({ "key": "semi", "name": t0("sw.v.semi"), "width": 8.5, "front": 4.0, "wheelbase": 19.0, "rear": 2.0, "track": 7.0, "maxSteer": 30.0,
            "trailers": [{ "hitch": 0.0, "wheelbase": 41.0, "front": 3.0, "rear": 8.0, "width": 8.5, "track": 7.0, "maxArticulation": 70.0 }] }),
        json!({ "key": "cartrailer", "name": t0("sw.v.cartrailer"), "width": 7.0, "front": 3.0, "wheelbase": 11.0, "rear": 5.0, "track": 6.0, "maxSteer": 35.0,
            "trailers": [{ "hitch": 5.0, "wheelbase": 12.0, "front": 4.0, "rear": 3.0, "width": 7.0, "track": 6.0, "maxArticulation": 80.0 }] }),
    ];
    if units == "m" {
        for v in &mut ft {
            if let Some(m) = v.as_object_mut() {
                for k in ["width", "front", "wheelbase", "rear", "track"] {
                    let x = m.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                    m.insert(k.into(), json!(r2(x)));
                }
                if let Some(trs) = m.get_mut("trailers").and_then(Value::as_array_mut) {
                    for tr in trs {
                        if let Some(tm) = tr.as_object_mut() {
                            for k in ["hitch", "wheelbase", "front", "rear", "width", "track"] {
                                let x = tm.get(k).and_then(Value::as_f64).unwrap_or(0.0);
                                tm.insert(k.into(), json!(r2(x)));
                            }
                        }
                    }
                }
            }
        }
    }
    Value::Array(ft)
}

fn len_ok(v: Option<&Value>, min: f64, big: f64) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= min && *x < big)
}

fn clean_name(v: Option<&Value>) -> String {
    let raw = strip_controls(&string_or_empty(v), " ");
    slice16_range(trim(&raw), 0, Some(80))
}

/// `cleanVehicle(o, units)`: the untrusted vehicle, or null (a missing or out-of-range field refuses the whole).
pub fn clean_vehicle(o: Option<&Value>, units: &str) -> Value {
    let Some(o) = o.filter(|v| is_object(Some(v))) else { return Value::Null };
    let big = if units == "m" { 60.0 } else { 200.0 };
    let width = len_ok(o.get("width"), 1e-6, big);
    let front = len_ok(o.get("front"), 0.0, big);
    let wheelbase = len_ok(o.get("wheelbase"), 1e-6, big);
    let rear = len_ok(o.get("rear"), 0.0, big);
    let track = len_ok(o.get("track"), 0.0, big);
    let max_steer = o.get("maxSteer").and_then(Value::as_f64).filter(|x| x.is_finite() && *x > 0.0 && *x < 89.0);
    let (Some(width), Some(front), Some(wheelbase), Some(rear), Some(track), Some(max_steer)) =
        (width, front, wheelbase, rear, track, max_steer)
    else {
        return Value::Null;
    };
    let name = clean_name(o.get("name"));
    let mut trailers: Vec<Value> = Vec::new();
    for t0 in arr(o.get("trailers")).iter().take(MAX_TRAILERS) {
        let hitch = t0.get("hitch").and_then(Value::as_f64).filter(|x| x.is_finite() && x.abs() < big);
        let wheelbase = len_ok(t0.get("wheelbase"), 1e-6, big);
        let front = len_ok(t0.get("front"), 0.0, big);
        let rear = len_ok(t0.get("rear"), 0.0, big);
        let width = len_ok(t0.get("width"), 1e-6, big);
        let track = len_ok(t0.get("track"), 0.0, big);
        let max_art = t0.get("maxArticulation").and_then(Value::as_f64).filter(|x| x.is_finite() && *x > 0.0 && *x <= 180.0);
        let (Some(hitch), Some(wheelbase), Some(front), Some(rear), Some(width), Some(track), Some(max_art)) =
            (hitch, wheelbase, front, rear, width, track, max_art)
        else {
            return Value::Null;
        };
        trailers.push(json!({
            "hitch": hitch, "wheelbase": wheelbase, "front": front, "rear": rear,
            "width": width, "track": track.min(width), "maxArticulation": max_art
        }));
    }
    // cleanVehicle checks `wheelbase` before `trailers` (the main vehicle's track is clamped to its width)
    json!({
        "name": name, "width": width, "front": front, "wheelbase": wheelbase, "rear": rear,
        "track": track.min(width), "maxSteer": max_steer, "trailers": trailers
    })
}

/// `steadyRadii(vehicle, R)`: the front axle on a circle of radius R for ever → each rear axle's radius about the
/// same centre and each hitch's (√(R² − L²) per unit, the hitch at √(r² + c²)).
pub fn steady_radii(vehicle: &Value, r: f64) -> Value {
    let mut rear = Vec::new();
    let mut hitch = Vec::new();
    let trs = arr(vehicle.get("trailers"));
    let n = 1 + trs.len();
    let mut lead = r;
    for i in 0..n {
        let l = if i == 0 {
            vehicle.get("wheelbase").and_then(Value::as_f64).unwrap_or(f64::NAN)
        } else {
            trs.get(i - 1).and_then(|t| t.get("wheelbase")).and_then(Value::as_f64).unwrap_or(f64::NAN)
        };
        let rr = (lead * lead - l * l).max(0.0).sqrt();
        rear.push(rr);
        if i + 1 < n {
            let c = trs.get(i).and_then(|t| t.get("hitch")).and_then(Value::as_f64).unwrap_or(f64::NAN);
            let h = (rr * rr + c * c).sqrt();
            hitch.push(h);
            lead = h;
        }
    }
    json!({ "rear": rear, "hitch": hitch })
}

fn id_ok(s: &str, prefix: char) -> bool {
    match s.strip_prefix(prefix) {
        Some(rest) => !rest.is_empty() && rest.len() <= 16 && rest.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    }
}

/// `cleanSwept(o, units)`: the project's swept-path record (`state.swept`), or null.
pub fn clean_swept(o: Option<&Value>, units: &str) -> Value {
    let Some(o) = o.filter(|v| is_object(Some(v))) else { return Value::Null };
    let vehicle = clean_vehicle(o.get("vehicle"), units);
    if vehicle.is_null() {
        return Value::Null;
    }
    let f = o.get("from");
    let id = string_or_empty(f.and_then(|f| f.get("id")));
    let from = match f.and_then(|f| f.get("kind")).and_then(Value::as_str) {
        Some("feature") if id_ok(&id, 'f') => json!({ "kind": "feature", "id": id }),
        Some("alignment") if id_ok(&id, 'a') => json!({ "kind": "alignment", "id": id }),
        _ => return Value::Null,
    };
    let id_v = string_of(o.get("id"));
    let id = if id_ok(&id_v, 'w') { Value::String(id_v) } else { Value::Null };
    let own = clean_name(o.get("name"));
    let name = if own.is_empty() { vehicle["name"].as_str().unwrap_or("").to_string() } else { own };
    let mode = if o.get("mode").and_then(Value::as_str) == Some("reverse") { "reverse" } else { "forward" };
    json!({ "id": id, "name": name, "vehicle": vehicle, "mode": mode, "from": from })
}

/// `alignmentPath(al)`: an alignment's lines and arcs as a path with bulges (+ = left).
pub fn alignment_path(al: &Alignment) -> Value {
    if al.elements.is_empty() {
        return json!([]);
    }
    let mut out: Vec<Value> = Vec::new();
    for e in &al.elements {
        match e {
            Element::Line { p0, .. } => out.push(json!({ "x": p0.x, "y": p0.y })),
            Element::Arc(a) => out.push(json!({ "x": a.p0.x, "y": a.p0.y, "b": if a.ccw { 1.0 } else { -1.0 } * (a.delta / 4.0).tan() })),
            Element::Spiral(sp) => out.push(json!({ "x": sp.p0.x, "y": sp.p0.y })),
        }
    }
    if let Some(last) = al.elements.last() {
        let p = last.p1();
        out.push(json!({ "x": p.x, "y": p.y }));
    }
    Value::Array(out)
}

// ------------------------------------------------------------------ the simulation
use crate::featureline::{arc_of, point_on_seg};
use crate::geo::P3;
use std::f64::consts::PI;

const D2R: f64 = PI / 180.0;

#[derive(Clone, Copy, Debug, Default)]
struct Unit {
    l: f64,
    front: f64,
    rear: f64,
    width: f64,
    track: f64,
    hitch: f64,
    max_art: f64,
}

fn unit_dims(v: &Value) -> Vec<Unit> {
    let mut out = vec![Unit {
        l: v["wheelbase"].as_f64().unwrap_or(f64::NAN),
        front: v["front"].as_f64().unwrap_or(f64::NAN),
        rear: v["rear"].as_f64().unwrap_or(f64::NAN),
        width: v["width"].as_f64().unwrap_or(f64::NAN),
        track: v["track"].as_f64().unwrap_or(f64::NAN),
        hitch: 0.0,
        max_art: 0.0,
    }];
    for tr in arr(v.get("trailers")) {
        out.push(Unit {
            l: tr["wheelbase"].as_f64().unwrap_or(f64::NAN),
            front: tr["front"].as_f64().unwrap_or(f64::NAN),
            rear: tr["rear"].as_f64().unwrap_or(f64::NAN),
            width: tr["width"].as_f64().unwrap_or(f64::NAN),
            track: tr["track"].as_f64().unwrap_or(f64::NAN),
            hitch: tr["hitch"].as_f64().unwrap_or(f64::NAN),
            max_art: tr["maxArticulation"].as_f64().unwrap_or(f64::NAN),
        });
    }
    out
}

/// Move a follower at distance L behind a leader that goes in a straight line from A to B: the exact tractrix.
fn tractrix(f: (f64, f64), a: (f64, f64), b: (f64, f64), l: f64) -> (f64, f64) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let d = dx.hypot(dy);
    if d < 1e-15 {
        return f;
    }
    let (wx, wy) = (dx / d, dy / d);
    let (bx, by) = (f.0 - a.0, f.1 - a.1);
    let bl = bx.hypot(by);
    let bl = if bl == 0.0 { 1.0 } else { bl };
    let cos_a = -(bx * wx + by * wy) / bl;
    let sin_a = (bx * wy - by * wx) / bl;
    let mut a_ang = sin_a.atan2(cos_a);
    let k = (-d / l).exp();
    if (a_ang.abs() - PI).abs() < 1e-12 {
        let sg = if a_ang == 0.0 { 1.0 } else { a_ang.signum() };
        a_ang = sg * (PI - 1e-9);
    }
    let a1 = 2.0 * ((a_ang / 2.0).tan() * k).atan();
    let (c, s) = (a1.cos(), a1.sin());
    (b.0 + l * (-wx * c + wy * s), b.1 + l * (-wy * c - wx * s))
}

fn ang_diff(a: f64, b: f64) -> f64 {
    let mut d = a - b;
    while d > PI {
        d -= 2.0 * PI;
    }
    while d < -PI {
        d += 2.0 * PI;
    }
    d
}

/// `bodyOutline(vehicle, frame, i)`: the four corners of unit i's body at a frame (anticlockwise from rear right).
pub fn body_outline(vehicle: &Value, frame: &Value, i: usize) -> Value {
    let u = unit_dims(vehicle).get(i).copied().unwrap_or_default();
    let q = &frame["units"][i];
    let (x, y, th) = (q["x"].as_f64().unwrap_or(f64::NAN), q["y"].as_f64().unwrap_or(f64::NAN), q["th"].as_f64().unwrap_or(f64::NAN));
    let (c, s) = (th.cos(), th.sin());
    let back = -u.rear;
    let fwd = u.l + u.front;
    let pts = [[back, -u.width / 2.0], [fwd, -u.width / 2.0], [fwd, u.width / 2.0], [back, u.width / 2.0]];
    Value::Array(pts.iter().map(|[a, b]| json!({ "x": x + a * c - b * s, "y": y + a * s + b * c })).collect())
}

#[derive(Clone, Copy, Debug, Default)]
struct FrameUnit {
    x: f64,
    y: f64,
    th: f64,
}

#[derive(Clone, Copy, Debug)]
struct WalkPt {
    x: f64,
    y: f64,
    dir: f64,
    s: f64,
    b: f64,
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
}

fn on_seg(ax: f64, ay: f64, bx: f64, by: f64, bulge: f64, u: f64) -> (f64, f64, f64) {
    let p = point_on_seg(P3 { x: ax, y: ay, z: 0.0 }, P3 { x: bx, y: by, z: 0.0 }, bulge, u);
    (p.x, p.y, p.dir)
}

/// `simulate(vehicle, path, { mode, step })`: drive the vehicle (a tractor and up to three trailers) along the path —
/// the frames, the wheel paths, the body corner traces, the steering and articulation extremes and the problems.
pub fn simulate(vehicle: &Value, path: Option<&Value>, mode: &str, step: Option<f64>) -> Value {
    let v = vehicle;
    let u = unit_dims(v);
    let n = u.len();
    let mut pts: Vec<(f64, f64, f64)> = Vec::new(); // (x, y, bulge)
    for p in arr(path) {
        let (Some(x), Some(y)) = (p.get("x").and_then(Value::as_f64), p.get("y").and_then(Value::as_f64)) else { continue };
        if !x.is_finite() || !y.is_finite() {
            continue;
        }
        pts.push((x, y, p.get("b").and_then(Value::as_f64).unwrap_or(0.0)));
    }
    let mut segs: Vec<((f64, f64, f64), (f64, f64, f64), f64)> = Vec::new();
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1], pts[i]);
        let a3 = P3 { x: a.0, y: a.1, z: 0.0 };
        let b3 = P3 { x: b.0, y: b.1, z: 0.0 };
        let l = arc_of(a3, b3, a.2).map_or((b.0 - a.0).hypot(b.1 - a.1), |arc| arc.l);
        if l > 1e-12 {
            segs.push((a, b, l));
        }
    }
    let total = segs.iter().map(|q| q.2).sum::<f64>();
    let mut problems: Vec<Value> = Vec::new();
    let short = |mode: &str| {
        json!({
            "frames": [], "wheels": [], "corners": [], "maxSteer": 0.0, "maxArt": [], "problems": [{ "kind": "short", "s": 0.0, "value": 0.0, "limit": 0.0 }],
            "length": 0.0, "mode": mode
        })
    };
    if segs.is_empty() {
        return short(mode);
    }
    let wb = v["wheelbase"].as_f64().unwrap_or(f64::NAN);
    let min_wb = arr(v.get("trailers")).iter().fold(wb, |m, tr| m.min(tr["wheelbase"].as_f64().unwrap_or(f64::NAN)));
    let ds = step.filter(|s| *s > 0.0).unwrap_or((min_wb / 40.0).max(1e-3));
    let (s0, p0x, p0y, d0) = {
        let q = segs[0];
        let (x, y, dir) = on_seg(q.0.0, q.0.1, q.1.0, q.1.1, q.0.2, 0.0);
        (q, x, y, dir)
    };
    let _ = s0;
    let mut walk: Vec<WalkPt> = vec![WalkPt {
        x: p0x,
        y: p0y,
        dir: d0,
        s: 0.0,
        b: segs[0].0.2,
        ax: segs[0].0.0,
        ay: segs[0].0.1,
        bx: segs[0].1.0,
        by: segs[0].1.1,
    }];
    let mut s = 0.0;
    for q in &segs {
        let k = (q.2 / ds).ceil().max(1.0);
        let k = if k.is_finite() { k.max(1.0) } else { 1.0 };
        let ki = k as usize;
        for j in 1..=ki {
            let frac = j as f64 / k;
            let (x, y, dir) = on_seg(q.0.0, q.0.1, q.1.0, q.1.1, q.0.2, frac);
            walk.push(WalkPt { x, y, dir, s: s + q.2 * frac, b: q.0.2, ax: q.0.0, ay: q.0.1, bx: q.1.0, by: q.1.1 });
        }
        s += q.2;
    }
    let t0 = walk[0].dir;
    let mut units: Vec<FrameUnit> = vec![FrameUnit::default(); n];
    if mode == "forward" {
        let mut lead = (walk[0].x, walk[0].y);
        let th = t0;
        for i in 0..n {
            let r = (lead.0 - u[i].l * th.cos(), lead.1 - u[i].l * th.sin());
            units[i] = FrameUnit { x: r.0, y: r.1, th };
            if i + 1 < n {
                lead = (r.0 - u[i + 1].hitch * th.cos(), r.1 - u[i + 1].hitch * th.sin());
            }
        }
    } else {
        let th = t0 + PI;
        let mut r = (walk[0].x, walk[0].y);
        for i in (0..n).rev() {
            units[i] = FrameUnit { x: r.0, y: r.1, th };
            if i > 0 {
                let h = (r.0 + u[i].l * th.cos(), r.1 + u[i].l * th.sin());
                r = (h.0 + u[i].hitch * th.cos(), h.1 + u[i].hitch * th.sin());
            }
        }
    }
    let mut frames: Vec<Value> = Vec::new();
    let rec = |frames: &mut Vec<Value>, s_now: f64, steer: f64, units: &[FrameUnit]| {
        let art: Vec<f64> = units.windows(2).map(|w| ang_diff(w[0].th, w[1].th) / D2R).collect();
        frames.push(json!({
            "s": s_now,
            "units": units.iter().map(|q| json!({ "x": q.x, "y": q.y, "th": q.th })).collect::<Vec<_>>(),
            "steer": steer / D2R,
            "art": art
        }));
    };
    rec(&mut frames, 0.0, 0.0, &units);
    let mut max_steer = 0.0;
    let mut max_art = vec![0.0; n.saturating_sub(1)];
    let mut said_steer = false;
    let mut said_art = vec![false; n.saturating_sub(1)];
    let mut said_hitch = false;
    let max_steer_v = v["maxSteer"].as_f64().unwrap_or(f64::NAN);
    for k in 1..walk.len() {
        let a = walk[k - 1];
        let b = walk[k];
        let mut steer = 0.0;
        let prev0 = units[0];
        if mode == "forward" {
            // the front axle moves A → B; the tractor's rear axle follows it; each hitch drags the next trailer
            let r0 = tractrix((units[0].x, units[0].y), (a.x, a.y), (b.x, b.y), u[0].l);
            let th0 = (b.y - r0.1).atan2(b.x - r0.0);
            let before = units.clone();
            units[0] = FrameUnit { x: r0.0, y: r0.1, th: th0 };
            for i in 1..n {
                let c = u[i].hitch;
                let p = before[i - 1];
                let q = units[i - 1];
                let h_old = (p.x - c * p.th.cos(), p.y - c * p.th.sin());
                let h_new = (q.x - c * q.th.cos(), q.y - c * q.th.sin());
                let r = tractrix((before[i].x, before[i].y), h_old, h_new, u[i].l);
                units[i] = FrameUnit { x: r.0, y: r.1, th: (h_new.1 - r.1).atan2(h_new.0 - r.0) };
            }
        } else {
            // reversing: the last axle moves A → B (the unit faces backwards); each unit ahead hangs from the hitch it pushes
            let before = units.clone();
            units[n - 1] = FrameUnit { x: b.x, y: b.y, th: b.dir + PI };
            for i in (1..n).rev() {
                let l = u[i].l;
                let c = u[i].hitch;
                let p = before[i];
                let q = units[i];
                let h_old = (p.x + l * p.th.cos(), p.y + l * p.th.sin());
                let h_new = (q.x + l * q.th.cos(), q.y + l * q.th.sin());
                let (r, th);
                if c < -1e-6 && !said_hitch {
                    problems.push(json!({ "kind": "hitch", "unit": i, "s": b.s, "value": c, "limit": 0.0 }));
                    said_hitch = true;
                }
                if c < 1e-6 {
                    r = h_new;
                    th = if (h_new.0 - h_old.0).hypot(h_new.1 - h_old.1) > 1e-12 {
                        (h_old.1 - h_new.1).atan2(h_old.0 - h_new.0)
                    } else {
                        before[i - 1].th
                    };
                } else {
                    r = tractrix((before[i - 1].x, before[i - 1].y), h_old, h_new, c);
                    th = (r.1 - h_new.1).atan2(r.0 - h_new.0);
                }
                units[i - 1] = FrameUnit { x: r.0, y: r.1, th };
            }
        }
        // the steering angle: tan δ = wheelbase × the curvature of the tractor's rear axle path
        {
            let q = units[0];
            let dl = (q.x - prev0.x).hypot(q.y - prev0.y);
            let along = (q.x - prev0.x) * q.th.cos() + (q.y - prev0.y) * q.th.sin();
            if dl > 1e-12 {
                steer = ((u[0].l * ang_diff(q.th, prev0.th)) / if along < 0.0 { -dl } else { dl }).atan();
            }
        }
        let sd = steer.abs() / D2R;
        if sd > max_steer {
            max_steer = sd;
        }
        if sd > max_steer_v + 1e-9 && !said_steer {
            problems.push(json!({ "kind": "steer", "s": b.s, "value": sd, "limit": max_steer_v }));
            said_steer = true;
        }
        rec(&mut frames, b.s, steer, &units);
        if let Some(fr) = frames.last()
            && let Some(art) = fr["art"].as_array()
        {
            for (i, x) in art.iter().enumerate() {
                let x = x.as_f64().unwrap_or(0.0).abs();
                if let Some(m) = max_art.get_mut(i)
                    && x > *m
                {
                    *m = x;
                }
                if let Some(limit) = u.get(i + 1).map(|u| u.max_art)
                    && x > limit + 1e-9
                    && !said_art.get(i).copied().unwrap_or(true)
                {
                    problems.push(json!({ "kind": "articulation", "unit": i + 1, "s": b.s, "value": x, "limit": limit }));
                    if let Some(sa) = said_art.get_mut(i) {
                        *sa = true;
                    }
                }
            }
        }
    }
    // wheel paths and body corner traces
    let mut wheels: Vec<Value> = Vec::new();
    let mut corners: Vec<Value> = Vec::new();
    for i in 0..n {
        let ui = u[i];
        let axles: Vec<f64> = if i == 0 { vec![0.0, ui.l] } else { vec![0.0] };
        for ax in &axles {
            for side in [-1.0f64, 1.0f64] {
                let path: Vec<Value> = frames
                    .iter()
                    .map(|f| {
                        let q = &f["units"][i];
                        let (x, y, th) = (
                            q["x"].as_f64().unwrap_or(f64::NAN),
                            q["y"].as_f64().unwrap_or(f64::NAN),
                            q["th"].as_f64().unwrap_or(f64::NAN),
                        );
                        let (c, sn) = (th.cos(), th.sin());
                        json!({ "x": x + ax * c - side * (ui.track / 2.0) * sn, "y": y + ax * sn + side * (ui.track / 2.0) * c })
                    })
                    .collect();
                wheels.push(Value::Array(path));
            }
        }
        for k in 0..4 {
            let path: Vec<Value> = frames
                .iter()
                .map(|f| {
                    let o = body_outline(v, f, i);
                    o[k].clone()
                })
                .collect();
            corners.push(Value::Array(path));
        }
    }
    json!({
        "frames": frames, "wheels": wheels, "corners": corners, "maxSteer": max_steer, "maxArt": max_art,
        "problems": problems, "length": total, "mode": mode
    })
}

/// `sweptItems(name, sim, env, unitPerMm)`: plan items (scene.js shape) for one swept path — the envelope's outline
/// loops of three points or more (`C-ROAD-SWPT`, closed), the wheel paths furthest out on each side (the first tractor
/// wheel pair's outer ones and the last unit's, thinned to at most 600 points, dashed) and the name at the tractor's
/// first frame (`C-ROAD-SWPT`, text).
pub fn swept_items(name: Option<&str>, sim: Option<&Value>, env: Option<&Value>, _unit_per_mm: f64) -> Value {
    let mut items: Vec<Value> = Vec::new();
    if let Some(loops) = env.and_then(|e| e.get("loops")).and_then(Value::as_array) {
        for l in loops {
            if l.as_array().is_some_and(|a| a.len() >= 3) {
                items.push(json!({ "layer": "C-ROAD-SWPT", "kind": "poly", "pts": l, "closed": true }));
            }
        }
    }
    let thin = |p: &[Value]| -> Vec<Value> {
        let k = crate::js::max(1.0, (p.len() as f64 / 600.0).ceil());
        let k = if k.is_finite() && k >= 1.0 { k as usize } else { 1 };
        p.iter().enumerate().filter(|(i, _)| i % k == 0 || *i == p.len() - 1).map(|(_, v)| v.clone()).collect()
    };
    let wheels: Vec<Value> = sim.and_then(|s| s.get("wheels")).and_then(Value::as_array).cloned().unwrap_or_default();
    let n = wheels.len();
    let idxs = [Some(0usize), Some(1), if n >= 2 { Some(n - 2) } else { None }, if n >= 1 { Some(n - 1) } else { None }];
    for i in idxs.into_iter().flatten() {
        if let Some(PA) = wheels.get(i).and_then(Value::as_array)
            && PA.len() >= 2
        {
            items.push(json!({ "layer": "C-ROAD-SWPT", "kind": "poly", "pts": thin(PA), "dashed": true }));
        }
    }
    let f0 = sim.and_then(|s| s.get("frames")).and_then(|f| f.get(0)).and_then(|f| f.get("units")).and_then(|u| u.get(0));
    if let Some(f0) = f0.filter(|f| f.is_object())
        && let Some(nm) = name.filter(|n| !n.is_empty())
    {
        items.push(json!({
            "layer": "C-ROAD-SWPT", "kind": "text", "x": f0["x"].clone(), "y": f0["y"].clone(), "rot": 0, "mm": 1.8,
            "align": "left", "text": nm
        }));
    }
    Value::Array(items)
}

// --------------------------------------------------------------------- the swept envelope (swept-envelope.js) and the dense grid
use std::collections::{BTreeMap, HashMap};

fn uncovered(a: i64, b: i64, other: Option<&Vec<(i64, i64)>>) -> Vec<(i64, i64)> {
    let mut res = Vec::new();
    let mut c = a;
    if let Some(o) = other {
        for (s, e) in o {
            if *e <= c {
                continue;
            }
            if *s >= b {
                break;
            }
            if *s > c {
                res.push((c, *s));
            }
            c = c.max(*e);
            if c >= b {
                break;
            }
        }
    }
    if c < b {
        res.push((c, b));
    }
    res
}

fn drop_collinear(l: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let n = l.len();
    let mut o = Vec::new();
    for i in 0..n {
        let a = l[(i + n - 1) % n];
        let b = l[i];
        let c = l[(i + 1) % n];
        if (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0) != 0 {
            o.push(b);
        }
    }
    if o.len() >= 3 { o } else { l.to_vec() }
}

/// Douglas–Peucker on a closed loop, split at the point furthest from the first (both envelopes' `simplify`).
fn simplify(p: &[(f64, f64)], tol: f64) -> Vec<(f64, f64)> {
    if p.len() < 8 {
        return p.to_vec();
    }
    let n = p.len();
    let mut keep = vec![false; n];
    let (mut b, mut best) = (0usize, -1.0f64);
    for (i, q) in p.iter().enumerate() {
        let d = (q.0 - p[0].0).powi(2) + (q.1 - p[0].1).powi(2);
        if d > best {
            best = d;
            b = i;
        }
    }
    keep[0] = true;
    keep[b] = true;
    let mut stack: Vec<(usize, usize)> = vec![(0, b), (b, n)];
    while let Some((i, j)) = stack.pop() {
        let pp = p[i];
        let qq = p[j % n];
        let (dx, dy) = (qq.0 - pp.0, qq.1 - pp.1);
        let l0 = hypot(dx, dy);
        let l = if l0 != 0.0 && l0.is_finite() { l0 } else { 1.0 };
        let mut far: Option<usize> = None;
        let mut fd = tol;
        for k in (i + 1)..j {
            let d = ((p[k].0 - pp.0) * dy - (p[k].1 - pp.1) * dx).abs() / l;
            if d > fd {
                fd = d;
                far = Some(k);
            }
        }
        if let Some(f) = far {
            keep[f] = true;
            stack.push((i, f));
            stack.push((f, j));
        }
    }
    p.iter().enumerate().filter(|(i, _)| keep[*i]).map(|(_, q)| *q).collect()
}

/// `sweptEnvelope(polys, { cell, tol, maxRuns })` (swept-envelope.js, FX.351): the ground a run sweeps as outline
/// loops. Only the cells the bodies touch are stored, as runs per row of a fine cell (default: the tol — 0.04 of the
/// narrowest body, at most 0.1 — over 2.2), coarsened only when the rows touched would not fit `maxRuns` (6 million).
/// The boundary edges are joined into loops with the swept side on the left (a pinch takes the left turn), collinear
/// points dropped and thinned by Douglas–Peucker at 1.5 cells; `{ loops, area, cell, cells, error }`.
pub fn swept_envelope(polys: &Value, opts: &Value) -> Value {
    let empty = || json!({ "loops": [], "area": 0, "cell": 0, "cells": 0, "error": 0 });
    let ps: Vec<Vec<(f64, f64)>> = polys
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    p.as_array()
                        .filter(|x| x.len() >= 3)
                        .map(|x| x.iter().map(|q| (q["x"].as_f64().unwrap_or(f64::NAN), q["y"].as_f64().unwrap_or(f64::NAN))).collect())
                })
                .collect()
        })
        .unwrap_or_default();
    if ps.is_empty() {
        return empty();
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y, mut narrow) =
        (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY);
    for p in &ps {
        let (mut a, mut b, mut c, mut d) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for q in p {
            if q.0 < a {
                a = q.0;
            }
            if q.0 > b {
                b = q.0;
            }
            if q.1 < c {
                c = q.1;
            }
            if q.1 > d {
                d = q.1;
            }
        }
        min_x = min(min_x, a);
        max_x = max(max_x, b);
        min_y = min(min_y, c);
        max_y = max(max_y, d);
        narrow = min(narrow, min(hypot(p[1].0 - p[0].0, p[1].1 - p[0].1), hypot(p[2].0 - p[1].0, p[2].1 - p[1].1)));
    }
    let opt = |k: &str| opts.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let max_runs = if opt("maxRuns") > 0.0 { opt("maxRuns") } else { 6e6 };
    let mut h = if opt("cell") > 0.0 {
        opt("cell")
    } else {
        (if opt("tol") > 0.0 { opt("tol") } else { min(0.1, max(narrow, 1e-6) * 0.04) }) / 2.2
    };
    let rows_of = |hh: f64| -> f64 {
        let mut n = 0.0;
        for p in &ps {
            let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
            for q in p {
                if q.1 < a {
                    a = q.1;
                }
                if q.1 > b {
                    b = q.1;
                }
            }
            n += ((b - a) / hh).ceil() + 1.0;
        }
        n
    };
    while rows_of(h) > max_runs {
        h *= 1.5;
    }
    let x0 = min_x - h;
    let y0 = min_y - h;
    let mut row_order: Vec<i64> = Vec::new();
    let mut rows: BTreeMap<i64, Vec<(i64, i64)>> = BTreeMap::new();
    for p in &ps {
        let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
        for q in p {
            if q.1 < a {
                a = q.1;
            }
            if q.1 > b {
                b = q.1;
            }
        }
        let j0 = ((a - y0) / h - 0.5).ceil();
        let j1 = ((b - y0) / h - 0.5).floor();
        if !(j0.is_finite() && j1.is_finite()) {
            continue;
        }
        let (j0, j1) = (j0 as i64, j1 as i64);
        for j in j0..=j1 {
            let yc = y0 + (j as f64 + 0.5) * h;
            let mut xs: Vec<f64> = Vec::new();
            let np = p.len();
            for k in 0..np {
                let (u, w) = (p[k], p[(k + 1) % np]);
                if (u.1 <= yc) != (w.1 <= yc) {
                    xs.push(u.0 + ((yc - u.1) * (w.0 - u.0)) / (w.1 - u.1));
                }
            }
            if xs.len() < 2 {
                continue;
            }
            xs.sort_by(|m, o| m.partial_cmp(o).unwrap_or(std::cmp::Ordering::Equal));
            let mut k = 0usize;
            while k + 1 < xs.len() {
                let i0 = ((xs[k] - x0) / h - 0.5).ceil();
                let i1 = ((xs[k + 1] - x0) / h - 0.5).floor();
                if i0.is_finite() && i1.is_finite() && i1 >= i0 {
                    if !rows.contains_key(&j) {
                        row_order.push(j);
                        rows.insert(j, Vec::new());
                    }
                    if let Some(r) = rows.get_mut(&j) {
                        r.push((i0 as i64, i1 as i64 + 1));
                    }
                }
                k += 2;
            }
        }
    }
    // merge each row into disjoint runs that do not touch
    let mut cells = 0.0f64;
    for j in &row_order {
        if let Some(r) = rows.get_mut(j) {
            r.sort_by(|p, q| p.0.cmp(&q.0));
            if r.is_empty() {
                continue;
            }
            let mut m: Vec<(i64, i64)> = vec![r[0]];
            for x in r.iter().skip(1) {
                if let Some(l) = m.last_mut() {
                    if x.0 <= l.1 {
                        if x.1 > l.1 {
                            l.1 = x.1;
                        }
                    } else {
                        m.push(*x);
                    }
                }
            }
            *r = m;
            for x in r.iter() {
                cells += (x.1 - x.0) as f64;
            }
        }
    }
    // the boundary: vertical edges at run ends, horizontal edges where the neighbouring row has no cell
    let key = |i: i64, j: i64| -> i64 { i * 4294967296 + (j + 2147483648) };
    let mut out_order: Vec<i64> = Vec::new();
    let mut out: BTreeMap<i64, Vec<(i64, i64)>> = BTreeMap::new();
    let mut add = |order: &mut Vec<i64>, out: &mut BTreeMap<i64, Vec<(i64, i64)>>, ai: i64, aj: i64, bi: i64, bj: i64| {
        let k = key(ai, aj);
        if !out.contains_key(&k) {
            order.push(k);
            out.insert(k, Vec::new());
        }
        if let Some(l) = out.get_mut(&k) {
            l.push((bi, bj));
        }
    };
    for j in &row_order {
        let r = match rows.get(j) {
            Some(r) => r.clone(),
            None => continue,
        };
        for (a, b) in &r {
            let (a, b) = (*a, *b);
            add(&mut out_order, &mut out, a, j + 1, a, *j); // left edge, downward
            add(&mut out_order, &mut out, b, *j, b, j + 1); // right edge, upward
            for (s, e) in uncovered(a, b, rows.get(&(j - 1))) {
                add(&mut out_order, &mut out, s, *j, e, *j); // bottom edge, left to right
            }
            for (s, e) in uncovered(a, b, rows.get(&(j + 1))) {
                add(&mut out_order, &mut out, e, j + 1, s, j + 1); // top edge, right to left
            }
        }
    }
    let mut loops: Vec<Vec<(i64, i64)>> = Vec::new();
    for k0 in out_order {
        loop {
            if out.get(&k0).map(|l| l.len()).unwrap_or(0) == 0 {
                break;
            }
            let si = k0.div_euclid(4294967296);
            let sj = (k0 - si * 4294967296) - 2147483648;
            let mut lp: Vec<(i64, i64)> = vec![(si, sj)];
            let mut cur = out.get_mut(&k0).and_then(|l| l.pop()).unwrap_or((si, sj));
            let mut prev = (si, sj);
            while cur != (si, sj) {
                lp.push(cur);
                let kc = key(cur.0, cur.1);
                let l2 = match out.get_mut(&kc) {
                    Some(l2) => l2,
                    None => break,
                };
                if l2.is_empty() {
                    break;
                }
                let mut pick = 0usize;
                if l2.len() > 1 {
                    let dx = cur.0 - prev.0;
                    let dy = cur.1 - prev.1;
                    if let Some(ix) = l2.iter().position(|q| (q.0 - cur.0) * -dy + (q.1 - cur.1) * dx > 0) {
                        pick = ix;
                    }
                }
                prev = cur;
                cur = l2.remove(pick);
            }
            if lp.len() >= 4 {
                loops.push(lp);
            }
        }
    }
    let tol_s = h * 1.5;
    let result: Vec<Value> = loops
        .iter()
        .map(|l| {
            let dc = drop_collinear(l);
            let pts: Vec<(f64, f64)> = dc.iter().map(|(i, j)| (x0 + (*i as f64) * h, y0 + (*j as f64) * h)).collect();
            let sp = simplify(&pts, tol_s);
            Value::Array(sp.iter().map(|q| json!({ "x": jnum(q.0), "y": jnum(q.1) })).collect())
        })
        .collect();
    json!({
        "loops": result, "area": jnum(cells * h * h), "cell": jnum(h), "cells": jnum(cells),
        "error": jnum(h * std::f64::consts::FRAC_1_SQRT_2 + tol_s)
    })
}

/// The boundary loops of the filled cells (cell (i, j) spans [i, i+1] × [j, j+1]); each loop keeps the filled side on
/// its left, a pinch taking the left turn so loops never cross (`traceLoops` in swept.js).
fn trace_loops(g: &[u8], w: i64, hh: i64) -> Vec<Vec<(i64, i64)>> {
    let at = |i: i64, j: i64| -> u8 { if i >= 0 && j >= 0 && i < w && j < hh { g[(j * w + i) as usize] } else { 0 } };
    let mut order: Vec<i64> = Vec::new();
    let mut out: HashMap<i64, Vec<(i64, i64)>> = HashMap::new();
    let mut add = |order: &mut Vec<i64>, out: &mut HashMap<i64, Vec<(i64, i64)>>, a: (i64, i64), b: (i64, i64)| {
        let k = a.0 * (hh + 1) + a.1;
        if !out.contains_key(&k) {
            order.push(k);
            out.insert(k, Vec::new());
        }
        if let Some(l) = out.get_mut(&k) {
            l.push(b);
        }
    };
    for j in 0..hh {
        for i in 0..w {
            if at(i, j) == 0 {
                continue;
            }
            if at(i, j - 1) == 0 {
                add(&mut order, &mut out, (i, j), (i + 1, j));
            }
            if at(i + 1, j) == 0 {
                add(&mut order, &mut out, (i + 1, j), (i + 1, j + 1));
            }
            if at(i, j + 1) == 0 {
                add(&mut order, &mut out, (i + 1, j + 1), (i, j + 1));
            }
            if at(i - 1, j) == 0 {
                add(&mut order, &mut out, (i, j + 1), (i, j));
            }
        }
    }
    let mut loops: Vec<Vec<(i64, i64)>> = Vec::new();
    for k0 in order {
        loop {
            if out.get(&k0).map(|l| l.len()).unwrap_or(0) == 0 {
                break;
            }
            let si = k0.div_euclid(hh + 1);
            let sj = k0.rem_euclid(hh + 1);
            let mut lp: Vec<(i64, i64)> = vec![(si, sj)];
            let mut cur = out.get_mut(&k0).and_then(|l| l.pop()).unwrap_or((si, sj));
            let mut prev = (si, sj);
            while cur != (si, sj) {
                lp.push(cur);
                let kc = cur.0 * (hh + 1) + cur.1;
                let l2 = match out.get_mut(&kc) {
                    Some(l2) => l2,
                    None => break,
                };
                if l2.is_empty() {
                    break;
                }
                let mut pick = 0usize;
                if l2.len() > 1 {
                    let dx = cur.0 - prev.0;
                    let dy = cur.1 - prev.1;
                    if let Some(ix) = l2.iter().position(|q| (q.0 - cur.0) * -dy + (q.1 - cur.1) * dx > 0) {
                        pick = ix;
                    }
                }
                prev = cur;
                cur = l2.remove(pick);
            }
            if lp.len() >= 4 {
                loops.push(lp);
            }
        }
    }
    loops
}

/// `envelopeGrid(sim, v, { cell, maxCells })`: the dense-grid envelope (the 0.6 method, kept for a comparison and short
/// runs) — every frame's body rectangles filled into one grid over the whole bounding box of the path, the cell the
/// vehicle's narrowest width / 40 unless given, coarsened by 1.5 until the grid fits `maxCells` (4 million); the
/// filled cells' outline loops thinned at half a cell, the area, the cell and the cells.
pub fn envelope_grid(sim: &Value, v: &Value, opts: &Value) -> Value {
    let empty = || json!({ "loops": [], "area": 0, "cell": 0, "cells": 0 });
    let frames: &[Value] = sim.get("frames").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    if frames.is_empty() {
        return empty();
    }
    let n = 1 + v.get("trailers").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
    let mut hulls: Vec<Vec<(f64, f64)>> = Vec::new();
    for f in frames {
        for i in 0..n {
            let bo = body_outline(v, f, i);
            let p: Vec<(f64, f64)> = bo
                .as_array()
                .map(|a| a.iter().map(|q| (q["x"].as_f64().unwrap_or(f64::NAN), q["y"].as_f64().unwrap_or(f64::NAN))).collect())
                .unwrap_or_default();
            hulls.push(p);
        }
    }
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in &hulls {
        for q in p {
            min_x = min(min_x, q.0);
            min_y = min(min_y, q.1);
            max_x = max(max_x, q.0);
            max_y = max(max_y, q.1);
        }
    }
    let cell = opts.get("cell").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let max_cells = opts.get("maxCells").and_then(Value::as_f64).unwrap_or(4e6);
    let mut w_min = v.get("width").and_then(Value::as_f64).unwrap_or(f64::NAN);
    if let Some(trs) = v.get("trailers").and_then(Value::as_array) {
        for t in trs {
            w_min = min(w_min, t.get("width").and_then(Value::as_f64).unwrap_or(f64::NAN));
        }
    }
    let mut h = if cell > 0.0 { cell } else { w_min / 40.0 };
    while ((max_x - min_x) / h + 3.0) * ((max_y - min_y) / h + 3.0) > max_cells {
        h *= 1.5;
    }
    let wf = ((max_x - min_x) / h).ceil() + 3.0;
    let hf = ((max_y - min_y) / h).ceil() + 3.0;
    if !(wf.is_finite() && hf.is_finite()) || wf <= 0.0 || hf <= 0.0 {
        return empty();
    }
    let (w, hh) = (wf as i64, hf as i64);
    let x0 = min_x - h;
    let y0 = min_y - h;
    let mut g = vec![0u8; (w as usize).saturating_mul(hh as usize)];
    for p in &hulls {
        let (mut a, mut b) = (f64::INFINITY, f64::NEG_INFINITY);
        for q in p {
            if q.1 < a {
                a = q.1;
            }
            if q.1 > b {
                b = q.1;
            }
        }
        let j0 = max(0.0, ((a - y0) / h - 0.5).ceil());
        let j1 = min((hh - 1) as f64, ((b - y0) / h - 0.5).floor());
        if !(j0.is_finite() && j1.is_finite()) {
            continue;
        }
        let (j0, j1) = (j0 as i64, j1 as i64);
        for j in j0..=j1 {
            let yc = y0 + (j as f64 + 0.5) * h;
            let mut xs: Vec<f64> = Vec::new();
            for k in 0..4usize {
                if p.len() < 4 {
                    break;
                }
                let (pp, qq) = (p[k], p[(k + 1) % 4]);
                if (pp.1 <= yc) != (qq.1 <= yc) {
                    xs.push(pp.0 + ((yc - pp.1) * (qq.0 - pp.0)) / (qq.1 - pp.1));
                }
            }
            if xs.len() < 2 {
                continue;
            }
            xs.sort_by(|m, o| m.partial_cmp(o).unwrap_or(std::cmp::Ordering::Equal));
            let i0 = max(0.0, ((xs[0] - x0) / h - 0.5).ceil());
            let i1 = min((w - 1) as f64, ((xs[xs.len() - 1] - x0) / h - 0.5).floor());
            if !(i0.is_finite() && i1.is_finite()) {
                continue;
            }
            let (i0, i1) = (i0 as i64, i1 as i64);
            for i in i0..=i1 {
                g[(j * w + i) as usize] = 1;
            }
        }
    }
    let cells = g.iter().filter(|&&b| b == 1).count() as f64;
    let lps = trace_loops(&g, w, hh);
    let tol = h * 0.5;
    let loops: Vec<Value> = lps
        .iter()
        .map(|lp| {
            let pts: Vec<(f64, f64)> = lp.iter().map(|(i, j)| (x0 + (*i as f64) * h, y0 + (*j as f64) * h)).collect();
            let sp = simplify(&pts, tol);
            Value::Array(sp.iter().map(|q| json!({ "x": jnum(q.0), "y": jnum(q.1) })).collect())
        })
        .collect();
    json!({ "loops": loops, "area": jnum(cells * h * h), "cell": jnum(h), "cells": jnum(cells) })
}

/// `envelope(sim, v, { grid, cell, tol, maxCells })`: the area the bodies sweep — the sparse envelope (swept-envelope.js)
/// unless `grid` is set, then the dense one (`envelope_grid`). The frames' body rectangles, `1 + trailers` a frame.
pub fn envelope(sim: &Value, v: &Value, opts: &Value) -> Value {
    if !truthy(opts.get("grid")) {
        let frames: &[Value] = sim.get("frames").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
        if frames.is_empty() {
            return json!({ "loops": [], "area": 0, "cell": 0, "cells": 0 });
        }
        let n = 1 + v.get("trailers").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
        let mut polys: Vec<Value> = Vec::new();
        for f in frames {
            for i in 0..n {
                polys.push(body_outline(v, f, i));
            }
        }
        let nn = |k: &str| opts.get(k).and_then(Value::as_f64).filter(|x| x.is_finite() && *x != 0.0).map_or(Value::Null, jnum);
        return swept_envelope(&Value::Array(polys), &json!({ "cell": nn("cell"), "tol": nn("tol") }));
    }
    envelope_grid(sim, v, opts)
}
