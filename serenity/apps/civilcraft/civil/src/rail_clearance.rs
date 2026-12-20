//! rail-clearance.js (CV.1, 2026-11-12): a railway's clearance envelope — the placeholder outlines, `cleanClearance`,
//! `outlineOf`, the tilted / widened envelope at one station (`envelopeOn`) and the envelope's two plan edges
//! (`envelopeEdges`). The sweep and the check against obstacles need the alignment and follow with it.

use crate::i18n::{self, F};
use crate::js::{hypot, jnum, max, min, num_to_string, round, to_js_string, truthy};
use crate::turnout::{min_spacing, overlap, pip, points_of};
use serde_json::{Map, Value, json};

fn fin(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite())
}

fn n_or(v: Option<&Value>, d: f64, lo: f64, hi: f64) -> f64 {
    match fin(v.and_then(Value::as_f64)) {
        Some(x) if x >= lo && x <= hi => x,
        _ => d,
    }
}

/// `OUTLINES`: the placeholder section outlines in metres (`o` right of the track centre, `z` above the top of rail) —
/// a plain box and a box with a stepped foot and chamfered roof (not any railway's gauge).
pub fn outlines() -> Value {
    json!({
        "box": [{ "o": -1.7, "z": 0.2 }, { "o": 1.7, "z": 0.2 }, { "o": 1.7, "z": 4.3 }, { "o": -1.7, "z": 4.3 }],
        "shaped": [
            { "o": -1.25, "z": 0.13 }, { "o": 1.25, "z": 0.13 }, { "o": 1.25, "z": 0.4 }, { "o": 1.65, "z": 0.4 },
            { "o": 1.65, "z": 3.5 }, { "o": 1.1, "z": 4.35 }, { "o": -1.1, "z": 4.35 }, { "o": -1.65, "z": 3.5 },
            { "o": -1.65, "z": 0.4 }, { "o": -1.25, "z": 0.4 }
        ]
    })
}

fn outline_points(key: &str) -> Option<Value> {
    match key {
        "box" => Some(json!([{ "o": -1.7, "z": 0.2 }, { "o": 1.7, "z": 0.2 }, { "o": 1.7, "z": 4.3 }, { "o": -1.7, "z": 4.3 }])),
        "shaped" => Some(json!([
            { "o": -1.25, "z": 0.13 }, { "o": 1.25, "z": 0.13 }, { "o": 1.25, "z": 0.4 }, { "o": 1.65, "z": 0.4 },
            { "o": 1.65, "z": 3.5 }, { "o": 1.1, "z": 4.35 }, { "o": -1.1, "z": 4.35 }, { "o": -1.65, "z": 3.5 },
            { "o": -1.65, "z": 0.4 }, { "o": -1.25, "z": 0.4 }
        ])),
        _ => None,
    }
}

/// `cleanClearance(o)`: the clearance settings of an untrusted object — `{ on, outline ('box' | 'shaped' | 'custom'),
/// points [{o, z}] (custom, at most 60, |o| ≤ 10, -2 ≤ z ≤ 15), length (20), bogie (14), step (0), platform { side,
/// offset (1.75), height (0.76) } }`; null for a non-object.
pub fn clean_clearance(o: Option<&Value>) -> Value {
    let Some(o) = o.filter(|v| v.is_object()) else { return Value::Null };
    let pts: Vec<Value> = o
        .get("points")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .take(60)
                .filter_map(|p| {
                    let po = fin(p.get("o").and_then(Value::as_f64))?;
                    let pz = fin(p.get("z").and_then(Value::as_f64))?;
                    if po.abs() <= 10.0 && (-2.0..=15.0).contains(&pz) {
                        Some(json!({ "o": jnum(po), "z": jnum(pz) }))
                    } else {
                        None
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let pf = o.get("platform").filter(|v| v.is_object());
    let outline = match o.get("outline") {
        Some(Value::String(s)) if s == "custom" && pts.len() >= 3 => "custom",
        Some(Value::String(s)) if s == "box" || s == "shaped" => s.as_str(),
        _ => "box",
    };
    let side = match pf.and_then(|p| p.get("side")) {
        Some(Value::String(s)) if s == "L" || s == "R" => s.as_str(),
        _ => "",
    };
    json!({
        "on": o.get("on") == Some(&Value::Bool(true)),
        "outline": outline,
        "points": pts,
        "length": jnum(n_or(o.get("length"), 20.0, 0.0, 60.0)),
        "bogie": jnum(n_or(o.get("bogie"), 14.0, 0.0, 50.0)),
        "step": jnum(n_or(o.get("step"), 0.0, 0.0, 1000.0)),
        "platform": {
            "side": side,
            "offset": jnum(n_or(pf.and_then(|p| p.get("offset")), 1.75, 0.5, 6.0)),
            "height": jnum(n_or(pf.and_then(|p| p.get("height")), 0.76, 0.0, 2.0))
        }
    })
}

/// `outlineOf(cl)`: the custom points when there are three or more, else the named outline, else the box.
pub fn outline_of(cl: Option<&Value>) -> Value {
    let Some(cl) = cl.filter(|v| v.is_object()) else {
        return outline_points("box").unwrap_or(Value::Array(Vec::new()));
    };
    if cl.get("outline").and_then(Value::as_str) == Some("custom")
        && let Some(pts) = cl.get("points").and_then(Value::as_array)
        && pts.len() >= 3
    {
        return Value::Array(pts.clone());
    }
    let key = cl.get("outline").and_then(Value::as_str).unwrap_or("box");
    outline_points(key).or_else(|| outline_points("box")).unwrap_or(Value::Array(Vec::new()))
}

/// `envelopeOn({ outline, hL, hR, base, kappa, length, bogie })`: the section at one station — tilted with the cant
/// about the low rail (the cant `(hR - hL)` over the rail-centre distance `base`, both mm), on a curve of radius R
/// widened by the published throw (the middle inward by b² / 8R, the ends outward by (L² − b²) / 8R, b the bogie
/// centres capped at the length); returns `{ poly, left, right, top, inside, outside, tilt }`.
pub fn envelope_on(opts: &Value) -> Value {
    let outline: Vec<(f64, f64)> = opts
        .get("outline")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|p| (p.get("o").and_then(Value::as_f64).unwrap_or(f64::NAN), p.get("z").and_then(Value::as_f64).unwrap_or(f64::NAN)))
                .collect()
        })
        .unwrap_or_default();
    let num = |k: &str, d: f64| opts.get(k).and_then(Value::as_f64).unwrap_or(d);
    let h_l = num("hL", 0.0);
    let h_r = num("hR", 0.0);
    let base = num("base", 1500.0);
    let kappa = num("kappa", 0.0);
    let length = num("length", 0.0);
    let bogie = num("bogie", 0.0);
    let b = base / 1000.0;
    let d = (h_r - h_l) / 1000.0;
    let a = max(-1.0, min(1.0, d / b)).asin();
    let pivot = if d >= 0.0 { -b / 2.0 } else { b / 2.0 };
    let (cos, sin) = (a.cos(), a.sin());
    let r = if kappa.abs() > 1e-12 { 1.0 / kappa.abs() } else { f64::INFINITY };
    let bb = min(bogie, length);
    let inside = if r.is_finite() && length > 0.0 { (bb * bb) / (8.0 * r) } else { 0.0 };
    let outside = if r.is_finite() && length > 0.0 { (length * length - bb * bb) / (8.0 * r) } else { 0.0 };
    let in_sign = if kappa > 0.0 { -1.0 } else { 1.0 };
    let mut poly: Vec<Value> = Vec::with_capacity(outline.len());
    let (mut left, mut right, mut top) = (0.0f64, 0.0f64, 0.0f64);
    for (po, pz) in outline {
        let dx = po - pivot;
        let o = pivot + dx * cos - pz * sin;
        let z = dx * sin + pz * cos;
        let shift = if !r.is_finite() || po == 0.0 {
            0.0
        } else if po.signum() == in_sign {
            in_sign * inside
        } else {
            -in_sign * outside
        };
        let (o, z) = (o + shift, z);
        if -o > left {
            left = -o;
        }
        if o > right {
            right = o;
        }
        if z > top {
            top = z;
        }
        poly.push(json!({ "o": jnum(o), "z": jnum(z) }));
    }
    json!({ "poly": poly, "left": jnum(left), "right": jnum(right), "top": jnum(top), "inside": jnum(inside), "outside": jnum(outside), "tilt": jnum(a) })
}

/// `envelopeEdges(rows)`: the envelope's two plan edges — each row `{ x, y, dir, left, right }`, offsets right of the
/// alignment's direction (left edge at −left, right edge at +right).
pub fn envelope_edges(rows: &Value) -> Value {
    let rows: &[Value] = rows.as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    let at = |r: &Value, o: f64| -> Value {
        let x = r.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let y = r.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let dir = r.get("dir").and_then(Value::as_f64).unwrap_or(f64::NAN);
        json!({ "x": jnum(x + dir.sin() * o), "y": jnum(y - dir.cos() * o) })
    };
    let mut left: Vec<Value> = Vec::new();
    let mut right: Vec<Value> = Vec::new();
    let mut map: Map<String, Value> = Map::new();
    for r in rows {
        let l = r.get("left").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let rt = r.get("right").and_then(Value::as_f64).unwrap_or(f64::NAN);
        left.push(at(r, -l));
        right.push(at(r, rt));
    }
    map.insert("left".into(), Value::Array(left));
    map.insert("right".into(), Value::Array(right));
    Value::Object(map)
}


// --------------------------------------------------------------------- the sweep, the check and the plan items
/// The alignment as the clearance sweep and check see it (the JS's `al`): whether it built (`ok`), its stations and
/// length in project units, `point_at(sta)` → (x, y, dir), `station_offset(x, y)` → Some((sta, off, outside)) (None
/// when the point cannot be placed) and the key stations the sweep must include.
pub struct RailAlign<'a> {
    pub ok: bool,
    pub start: f64,
    pub end: f64,
    pub length: f64,
    pub point_at: &'a dyn Fn(f64) -> (f64, f64, f64),
    pub key_stations: &'a [f64],
    pub station_offset: &'a dyn Fn(f64, f64) -> Option<(f64, f64, bool)>,
}

/// The sweep's options: the units ('m' | 'ft'), the rail-centre distance (mm), the cant at a station (L, R mm), the
/// curvature there (1 / project unit), the track centres and the station step (0 = the clearance's step, else the
/// automatic one: the alignment's length / 400, at least 5 ft).
pub struct SweepOpts<'a> {
    pub units: &'a str,
    pub base: f64,
    pub cant_at: &'a dyn Fn(f64) -> (f64, f64),
    pub curvature_at: &'a dyn Fn(f64) -> f64,
    pub tracks: &'a [f64],
    pub step: f64,
}

/// The check's options: the units, the obstacles (each `{ id, kind, name, reach, pts: [{x, y, z}] }`), the elevation
/// of the profile at a station (`zAt`), the centres between this alignment's tracks, the platform edge (`{ side,
/// offset, height }`) and the alignment's id / name for the words.
pub struct CheckOpts<'a> {
    pub units: &'a str,
    pub obstacles: &'a Value,
    pub z_at: &'a dyn Fn(f64) -> Option<f64>,
    pub centres: f64,
    pub platform: Option<&'a Value>,
    pub id: &'a str,
    pub name: &'a str,
}

fn k_of(units: &str) -> f64 {
    if units == "m" { 1.0 } else { 1200.0 / 3937.0 }
}

fn n0s(x: f64) -> String {
    num_to_string(round(x))
}

fn n2s(x: f64) -> String {
    num_to_string(round(x * 100.0) / 100.0)
}

fn to_fixed5(v: f64) -> String {
    format!("{v:.5}")
}

/// The nearest sweep row to a station.
fn row_at(rows: &[Value], sta: f64) -> Option<Value> {
    let mut best: Option<&Value> = None;
    let mut bd = f64::INFINITY;
    for r in rows {
        let d = (r["sta"].as_f64().unwrap_or(f64::NAN) - sta).abs();
        if best.is_none() || d < bd {
            bd = d;
            best = Some(r);
        }
    }
    best.cloned()
}

/// `sweep(al, cl, { units, base, cantAt, curvatureAt, tracks, step })`: the clearance envelope along the alignment —
/// at each station in `start`, the key stations, the step stations and `end`: the section's polygons per track centre
/// (the outline tilted by the cant and widened by the curvature), the total left / right reach, the top, one track's
/// reach and the centres.
pub fn sweep(al: &RailAlign, cl: Option<&Value>, o: &SweepOpts) -> Value {
    let Some(cl) = cl.filter(|c| c.is_object()) else { return json!([]) };
    if !al.ok {
        return json!([]);
    }
    let k = k_of(o.units);
    let cl_step = cl.get("step").and_then(Value::as_f64).unwrap_or(0.0);
    let st = if o.step > 0.0 {
        o.step
    } else if cl_step > 0.0 {
        cl_step
    } else {
        max(al.length / 400.0, 5.0 / k)
    };
    let cl_len = cl.get("length").and_then(Value::as_f64).unwrap_or(20.0);
    let cl_bogie = cl.get("bogie").and_then(Value::as_f64).unwrap_or(14.0);
    let outline = outline_of(Some(cl));
    let tracks: Vec<f64> = if o.tracks.is_empty() { vec![0.0] } else { o.tracks.to_vec() };
    let mut stas: Vec<f64> = Vec::new();
    stas.push(al.start);
    stas.push(al.end);
    stas.extend(al.key_stations.iter().copied());
    let mut s = (al.start / st).ceil() * st;
    while s < al.end {
        stas.push((s * 1e6).round() / 1e6);
        s += st;
    }
    stas.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    stas.dedup();
    let mut rows: Vec<Value> = Vec::new();
    for sta in stas {
        let (x, y, dir) = (al.point_at)(sta);
        let (hl, hr) = (o.cant_at)(sta);
        let e = envelope_on(&json!({
            "outline": outline, "hL": jnum(hl), "hR": jnum(hr), "base": jnum(o.base),
            "kappa": jnum((o.curvature_at)(sta) / k), "length": jnum(cl_len), "bogie": jnum(cl_bogie)
        }));
        let one_left = e["left"].as_f64().unwrap_or(f64::NAN) / k;
        let one_right = e["right"].as_f64().unwrap_or(f64::NAN) / k;
        let poly: &[Value] = e["poly"].as_array().map(|a| a.as_slice()).unwrap_or(&[]);
        let polys: Vec<Value> = tracks
            .iter()
            .map(|&c| {
                Value::Array(
                    poly.iter()
                        .map(|q| json!({ "o": jnum(c + q["o"].as_f64().unwrap_or(f64::NAN) / k), "z": q["z"].clone() }))
                        .collect(),
                )
            })
            .collect();
        let tmin = tracks.iter().cloned().fold(f64::INFINITY, min);
        let tmax = tracks.iter().cloned().fold(f64::NEG_INFINITY, max);
        rows.push(json!({
            "sta": jnum(sta), "x": jnum(x), "y": jnum(y), "dir": jnum(dir), "polys": polys,
            "left": jnum(one_left - tmin), "right": jnum(one_right + tmax),
            "top": jnum(e["top"].as_f64().unwrap_or(f64::NAN) / k),
            "one": { "left": jnum(one_left), "right": jnum(one_right) },
            "centres": tracks.iter().map(|c| jnum(*c)).collect::<Vec<_>>()
        }));
    }
    Value::Array(rows)
}

/// `check(al, rows, { obstacles, zAt, centres, platform, units, id, name })`: the clearance check — every obstacle's
/// points (straight segments densified) placed by station and offset: inside a track's polygon when a height is known,
/// else inside the envelope's reach; the worst point of each is a hit (`rail.clear.hit`, or `rail.clear.track` for a
/// track obstacle) with the `what` / `sta` / `off` / `u` words; this alignment's own tracks' least spacing
/// (`rail.clear.spacing` when they overlap or the centres are less than needed); the platform edge's gap to the
/// nearest envelope (`rail.clear.platform` when negative). Returns `{ warnings, hits, spacing, platform }`.
pub fn check(al: &RailAlign, rows: &Value, o: &CheckOpts) -> Value {
    let mut warnings: Vec<Value> = Vec::new();
    let mut hits: Vec<Value> = Vec::new();
    let u = if o.units == "m" { "m" } else { "ft" };
    let k = k_of(o.units);
    let rows: Vec<Value> = rows.as_array().cloned().unwrap_or_default();
    if !al.ok || rows.is_empty() {
        return json!({ "warnings": [], "hits": [], "spacing": null, "platform": null });
    }
    let warn = |warnings: &mut Vec<Value>, code: &str, part: &str, vars: &[(&str, String)], limit: Option<f64>, value: Option<f64>| {
        let mut vm = Map::new();
        let mut fills: Vec<(&str, F)> = Vec::new();
        fills.push(("name", F::from(o.name)));
        vm.insert("name".into(), json!(o.name));
        for (k2, v) in vars {
            vm.insert((*k2).to_string(), json!(v));
            fills.push((k2, F::from(v.as_str())));
        }
        let text = i18n::t(code, &fills);
        let mut m = Map::new();
        m.insert("code".into(), json!(code));
        m.insert("severity".into(), json!("warning"));
        m.insert("text".into(), json!(text));
        m.insert("hard".into(), json!(false));
        m.insert("msg".into(), json!({ "key": code, "vars": Value::Object(vm) }));
        m.insert("ref".into(), json!(o.id));
        m.insert("about".into(), json!({ "kind": "alignment", "id": o.id }));
        m.insert("part".into(), json!(part));
        if let Some(l) = limit {
            m.insert("limit".into(), jnum(l));
        }
        if let Some(v) = value {
            m.insert("value".into(), jnum(v));
        }
        m.insert("unit".into(), json!(u));
        warnings.push(Value::Object(m));
    };
    // ---- things beside the track
    let obstacles: &[Value] = o.obstacles.as_array().map(|a| a.as_slice()).unwrap_or(&[]);
    for ob in obstacles {
        let mut worst: Option<(Value, f64, f64, Option<f64>, f64, bool)> = None;
        let pts: Vec<&Value> = ob.get("pts").and_then(Value::as_array).map(|a| a.iter().collect()).unwrap_or_default();
        let fz = |v: Option<&Value>| -> Option<f64> { v.and_then(Value::as_f64).filter(|x| x.is_finite()) };
        let fxy = |p: &Value| -> (f64, f64) {
            (p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN), p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN))
        };
        let mut dense: Vec<(f64, f64, Option<f64>)> = Vec::new();
        for i in 0..pts.len() {
            let a = pts[i];
            let (ax, ay) = fxy(a);
            dense.push((ax, ay, fz(a.get("z"))));
            if let Some(b) = pts.get(i + 1) {
                let (bx, by) = fxy(b);
                let az = fz(a.get("z"));
                let bz = fz(b.get("z"));
                let n = min(200.0, (hypot(bx - ax, by - ay) / max(al.length / 400.0, 1e-6)).ceil());
                let n = if n.is_finite() && n > 0.0 { n as usize } else { 0 };
                for j in 1..n {
                    let jf = j as f64;
                    let nf = n as f64;
                    let z = match (az, bz) {
                        (Some(az), Some(bz)) => Some(az + ((bz - az) * jf) / nf),
                        _ => None,
                    };
                    dense.push((ax + ((bx - ax) * jf) / nf, ay + ((by - ay) * jf) / nf, z));
                }
            }
        }
        for (px, py, pz) in dense {
            let Some((sta, off, outside)) = (al.station_offset)(px, py) else { continue };
            if outside {
                continue;
            }
            let Some(r) = row_at(&rows, sta) else { continue };
            let reach = match ob.get("reach").and_then(Value::as_f64) {
                Some(x) if x.is_finite() && x != 0.0 => x,
                _ => 0.0,
            };
            let tor = (o.z_at)(sta).filter(|x| x.is_finite());
            let rl = r["left"].as_f64().unwrap_or(f64::NAN);
            let rr = r["right"].as_f64().unwrap_or(f64::NAN);
            let z_known = pz.is_some() && tor.is_some() && reach == 0.0;
            let inside = if z_known {
                r["polys"].as_array().is_some_and(|ps| {
                    ps.iter().any(|poly| pip((off, pz.unwrap_or(f64::NAN) - tor.unwrap_or(f64::NAN)), &points_of(poly)))
                })
            } else {
                off > -(rl + reach) && off < rr + reach
            };
            if !inside {
                continue;
            }
            let depth = min(off + rl + reach, rr + reach - off);
            let plan = !z_known;
            let better = match &worst {
                None => true,
                Some(w) => depth > w.4,
            };
            if better {
                worst = Some((ob.clone(), sta, off, pz, depth, plan));
            }
        }
        if let Some((ob, sta, off, z, depth, plan)) = worst {
            let kind_v = ob.get("kind").cloned().unwrap_or(Value::Null);
            let kind_s = if kind_v.is_null() { "undefined".to_string() } else { to_js_string(&kind_v) };
            let id_v = ob.get("id").cloned().unwrap_or(Value::Null);
            let id_s = if id_v.is_null() { "undefined".to_string() } else { to_js_string(&id_v) };
            let name_v = ob.get("name").cloned().filter(|v| truthy(Some(v)));
            let name_s = name_v.as_ref().map(to_js_string);
            let what = name_s.clone().unwrap_or_else(|| id_s.clone());
            let mut hit = Map::new();
            hit.insert("id".into(), id_v);
            if !kind_v.is_null() {
                hit.insert("kind".into(), kind_v.clone());
            }
            if let Some(nm) = &name_s {
                hit.insert("name".into(), Value::String(nm.clone()));
            }
            hit.insert("sta".into(), jnum(sta));
            hit.insert("off".into(), jnum(off));
            hit.insert("z".into(), z.map_or(Value::Null, jnum));
            hit.insert("depth".into(), jnum(depth));
            hit.insert("plan".into(), json!(plan));
            hits.push(Value::Object(hit));
            let code = if kind_v.as_str() == Some("track") { "rail.clear.track" } else { "rail.clear.hit" };
            warn(
                &mut warnings,
                code,
                &format!("cl-{}-{}", kind_s, id_s),
                &[("what", what), ("sta", n0s(sta)), ("off", n2s(off.abs())), ("u", u.to_string())],
                None,
                Some(off.abs()),
            );
        }
    }
    // ---- this alignment's own tracks: neighbouring envelopes must not overlap anywhere
    let mut spacing = Value::Null;
    let n_t = rows[0]["polys"].as_array().map(|a| a.len()).unwrap_or(0);
    if n_t > 1 && o.centres > 0.0 {
        let mut need = 0.0f64;
        let mut at = rows[0]["sta"].as_f64().unwrap_or(0.0);
        let mut seen: Vec<(String, f64)> = Vec::new();
        for r in &rows {
            let c0 = r["centres"].as_array().and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0);
            let p0: Vec<(f64, f64)> = r["polys"][0]
                .as_array()
                .map(|a| a.iter().map(|q| (q["o"].as_f64().unwrap_or(f64::NAN) - c0, q["z"].as_f64().unwrap_or(f64::NAN))).collect())
                .unwrap_or_default();
            let key: String = p0.iter().map(|q| format!("{},{}", to_fixed5(q.0), to_fixed5(q.1))).collect::<Vec<_>>().join(";");
            let w = match seen.iter().find(|(k2, _)| k2 == &key) {
                Some((_, w)) => *w,
                None => {
                    let hi = 3.0 * (r["one"]["left"].as_f64().unwrap_or(f64::NAN) + r["one"]["right"].as_f64().unwrap_or(f64::NAN)) + 1.0;
                    let w = min_spacing(&p0, &p0, hi);
                    seen.push((key.clone(), w));
                    w
                }
            };
            if w > need {
                need = w;
                at = r["sta"].as_f64().unwrap_or(0.0);
            }
        }
        spacing = json!({ "need": jnum(need), "have": jnum(o.centres), "sta": jnum(at) });
        let clash = rows.iter().find(|r| {
            r["polys"]
                .as_array()
                .is_some_and(|ps| ps.iter().enumerate().skip(1).any(|(i, p)| overlap(&points_of(&ps[i - 1]), &points_of(p))))
        });
        if let Some(r) = clash {
            let sta = r["sta"].as_f64().unwrap_or(0.0);
            warn(
                &mut warnings,
                "rail.clear.spacing",
                "cl-spacing",
                &[("have", n2s(o.centres)), ("need", n2s(need)), ("sta", n0s(sta)), ("u", u.to_string())],
                Some(need),
                Some(o.centres),
            );
        }
    }
    // ---- a platform edge: the corner at (offset, height) from the nearest track's centre must stay outside the envelope
    let mut pf = Value::Null;
    if let Some(platform) = o.platform.filter(|p| p.is_object()) {
        let side = platform.get("side").and_then(Value::as_str).unwrap_or("");
        if !side.is_empty() {
            let sg = if side == "R" { 1.0 } else { -1.0 };
            let mut gap = f64::INFINITY;
            let mut at = rows[0]["sta"].as_f64().unwrap_or(0.0);
            let ph = platform.get("height").and_then(Value::as_f64).unwrap_or(0.0) / k;
            let poff = platform.get("offset").and_then(Value::as_f64).unwrap_or(0.0) / k;
            for r in &rows {
                let polys = r["polys"].as_array().cloned().unwrap_or_default();
                let poly = if sg > 0.0 { polys.last().cloned() } else { polys.first().cloned() };
                let Some(poly) = poly else { continue };
                let pts = points_of(&poly);
                let mut reach = f64::NEG_INFINITY;
                let n = pts.len();
                for i in 0..n {
                    let a = pts[i];
                    let b = pts[(i + 1) % n];
                    for q in [a, b] {
                        if q.1 <= ph + 1e-9 {
                            reach = max(reach, sg * q.0);
                        }
                    }
                    if (a.1 - ph) * (b.1 - ph) < 0.0 {
                        reach = max(reach, sg * (a.0 + ((b.0 - a.0) * (ph - a.1)) / (b.1 - a.1)));
                    }
                }
                let centres_r: Vec<f64> = r["centres"].as_array().map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect()).unwrap_or_default();
                let centre = if centres_r.is_empty() {
                    0.0
                } else if sg > 0.0 {
                    centres_r.iter().cloned().fold(f64::NEG_INFINITY, max)
                } else {
                    centres_r.iter().cloned().fold(f64::INFINITY, min)
                };
                let edge = sg * centre + poff;
                let g = edge - reach;
                if g < gap {
                    gap = g;
                    at = r["sta"].as_f64().unwrap_or(0.0);
                }
            }
            pf = json!({ "gap": jnum(gap), "sta": jnum(at) });
            if gap < -1e-9 {
                warn(
                    &mut warnings,
                    "rail.clear.platform",
                    "cl-platform",
                    &[("by", n2s(-gap)), ("sta", n0s(at)), ("u", u.to_string())],
                    None,
                    Some(gap),
                );
            }
        }
    }
    json!({ "warnings": warnings, "hits": hits, "spacing": spacing, "platform": pf })
}

/// `clearanceSceneItems(res, { unitPerMm })`: the plan items of a sweep and its hits — the envelope's two edges
/// (`C-RAIL-CLRN`, dashed) and a cross at each hit's point, `1.5 · unitPerMm` each way.
pub fn clearance_scene_items(res: &Value, unit_per_mm: f64) -> Value {
    let rows: Vec<Value> = res.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
    if rows.is_empty() {
        return json!([]);
    }
    let mut out: Vec<Value> = Vec::new();
    let e = envelope_edges(&Value::Array(rows.clone()));
    out.push(json!({ "layer": "C-RAIL-CLRN", "kind": "poly", "dashed": true, "pts": e["left"].clone() }));
    out.push(json!({ "layer": "C-RAIL-CLRN", "kind": "poly", "dashed": true, "pts": e["right"].clone() }));
    let d = 1.5 * unit_per_mm;
    let hits: &[Value] = res.get("hits").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    for h in hits {
        let sta = h.get("sta").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let off = h.get("off").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let Some(r) = row_at(&rows, sta) else { continue };
        let (rx, ry, rd) = (
            r["x"].as_f64().unwrap_or(f64::NAN),
            r["y"].as_f64().unwrap_or(f64::NAN),
            r["dir"].as_f64().unwrap_or(f64::NAN),
        );
        let x = rx + rd.sin() * off;
        let y = ry - rd.cos() * off;
        out.push(json!({ "layer": "C-RAIL-CLRN", "kind": "poly", "pts": [{ "x": jnum(x - d), "y": jnum(y - d) }, { "x": jnum(x + d), "y": jnum(y + d) }] }));
        out.push(json!({ "layer": "C-RAIL-CLRN", "kind": "poly", "pts": [{ "x": jnum(x - d), "y": jnum(y + d) }, { "x": jnum(x + d), "y": jnum(y - d) }] }));
    }
    Value::Array(out)
}

/// `otherTrackObstacles(list)`: other railway alignments as obstacles — their centreline, widened by their own half
/// envelope (`reach`, project units): `[{ id, name, kind: 'track', reach, pts: [{ x, y, z: null }] }]`.
pub fn other_track_obstacles(list: Option<&Value>) -> Value {
    let list: &[Value] = list.and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or(&[]);
    Value::Array(
        list.iter()
            .map(|x| {
                let mut m = Map::new();
                if let Some(id) = x.get("id") {
                    m.insert("id".into(), id.clone());
                }
                if let Some(nm) = x.get("name").filter(|v| !v.is_null()) {
                    m.insert("name".into(), nm.clone());
                }
                m.insert("kind".into(), json!("track"));
                let reach = match x.get("reach").and_then(Value::as_f64) {
                    Some(v) if v.is_finite() && v != 0.0 => v,
                    _ => 0.0,
                };
                m.insert("reach".into(), jnum(reach));
                let pts: Vec<Value> = x
                    .get("pts")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .map(|p| {
                                json!({
                                    "x": p.get("x").cloned().unwrap_or(Value::Null),
                                    "y": p.get("y").cloned().unwrap_or(Value::Null),
                                    "z": null
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                m.insert("pts".into(), Value::Array(pts));
                Value::Object(m)
            })
            .collect(),
    )
}
