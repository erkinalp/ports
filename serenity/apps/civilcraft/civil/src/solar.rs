//! solar.js (0.8 EG.15): the ground PV array layout — the options model (`DEFAULTS`, `cleanOptions`). The layout
//! planner, the horizon profile, the yield and the tables follow in later slices.

use crate::js::{hypot, jnum, max, min, round, string_or_empty, to_number, truthy};
use crate::pv_shade::{Frac, frac_json, obstructions, shade_grid, table_tris};
use crate::pv_yield::{default_losses, sky_year, sun_grid_of, yield_of};
use serde_json::{Map, Value, json};

const RAD: f64 = std::f64::consts::PI / 180.0;

/// `cleanOptions(o)`: one number within `lo..hi` else the default (JS Number(v), rejecting null / empty text).
fn num_of(o: &Map<String, Value>, key: &str, def: f64, lo: f64, hi: f64) -> f64 {
    match o.get(key) {
        None | Some(Value::Null) => def,
        Some(Value::String(s)) if s.is_empty() => def,
        Some(v) => {
            let n = to_number(v);
            if n.is_finite() && n >= lo && n <= hi { n } else { def }
        }
    }
}

/// `DEFAULTS`: the PV options' defaults.
pub fn defaults() -> Value {
    json!({ "tilt": jnum(25.0), "azimuth": null, "perRow": jnum(12.0), "stack": jnum(2.0), "orient": "portrait", "gap": jnum(0.02),
        "colGap": jnum(0.5), "clearance": jnum(0.6), "setback": jnum(3.0), "maxSlope": jnum(15.0), "maxPile": jnum(2.0),
        "step": jnum(0.1), "hours": jnum(0.0), "maxTables": jnum(4000.0), "keepOutMargin": jnum(1.0) })
}

/// `cleanOptions(o)`: the untrusted PV options, every number bounded and every unknown field dropped.
pub fn clean_options(o: Option<&Value>) -> Value {
    let empty = Map::new();
    let o = o.and_then(Value::as_object).unwrap_or(&empty);
    let azimuth = match o.get("azimuth") {
        None | Some(Value::Null) => Value::Null,
        Some(Value::String(s)) if s.is_empty() => Value::Null,
        Some(v) => {
            let n = to_number(v);
            if n.is_finite() && (0.0..=360.0).contains(&n) { jnum(n) } else { Value::Null }
        }
    };
    let orient = if o.get("orient").and_then(Value::as_str) == Some("landscape") { "landscape" } else { "portrait" };
    json!({
        "tilt": jnum(num_of(o, "tilt", 25.0, 0.0, 60.0)),
        "azimuth": azimuth,
        "perRow": jnum(num_of(o, "perRow", 12.0, 1.0, 60.0).round()),
        "stack": jnum(num_of(o, "stack", 2.0, 1.0, 6.0).round()),
        "orient": orient,
        "gap": jnum(num_of(o, "gap", 0.02, 0.0, 0.2)),
        "colGap": jnum(num_of(o, "colGap", 0.5, 0.0, 5.0)),
        "clearance": jnum(num_of(o, "clearance", 0.6, 0.1, 3.0)),
        "setback": jnum(num_of(o, "setback", 3.0, 0.0, 100.0)),
        "maxSlope": jnum(num_of(o, "maxSlope", 15.0, 1.0, 45.0)),
        "maxPile": jnum(num_of(o, "maxPile", 2.0, 0.3, 10.0)),
        "step": jnum(num_of(o, "step", 0.1, 0.02, 1.0)),
        "hours": jnum(num_of(o, "hours", 0.0, 0.0, 4.0)),
        "maxTables": jnum(num_of(o, "maxTables", 4000.0, 1.0, 20000.0).round()),
        "keepOutMargin": jnum(num_of(o, "keepOutMargin", 1.0, 0.0, 20.0))
    })
}

/// `fin(v)`: not null, not the empty string and a finite `Number(v)`.
fn fin_v(v: Option<&Value>) -> Option<f64> {
    match v {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.is_empty() => None,
        Some(x) => {
            let n = to_number(x);
            n.is_finite().then_some(n)
        }
    }
}

/// `N(v, d, lo, hi)`: a bounded number or the default.
fn n_of(v: Option<&Value>, d: f64, lo: f64, hi: f64) -> f64 {
    fin_v(v).map_or(d, |n| crate::js::min(hi, crate::js::max(lo, n)))
}

/// `S(v, n)`: the text with control characters blanked, trimmed and cut to `n`.
fn s_of(v: Option<&Value>, n: usize) -> String {
    crate::js::strip_controls(&string_or_empty(v), " ").trim().chars().take(n).collect()
}

/// `cleanSolarArray(a, id)` (solar-state.js): the untrusted PV array — its region, keep-outs, ground, site, module,
/// options and summary; `None` when it has no valid region (or a polygon with fewer than 3 points).
pub fn clean_solar_array(a: Option<&Value>, next_id: &dyn Fn(&str, &str) -> String) -> Option<Value> {
    let a = a.filter(|v| v.is_object())?;
    let r = a.get("region").filter(|v| v.is_object()).cloned().unwrap_or_else(|| json!({}));
    let kind = r.get("kind").and_then(Value::as_str).filter(|k| ["parcel", "pad", "poly"].contains(k))?;
    let mut region = Map::new();
    region.insert("kind".into(), Value::String(kind.to_string()));
    if kind == "poly" {
        let mut pts: Vec<Value> = Vec::new();
        for p in crate::js::arr(r.get("pts")).iter().take(2000) {
            if fin_v(p.get("x")).is_some() && fin_v(p.get("y")).is_some() {
                pts.push(json!({ "x": jnum(n_of(p.get("x"), 0.0, -1e9, 1e9)), "y": jnum(n_of(p.get("y"), 0.0, -1e9, 1e9)) }));
            }
        }
        if pts.len() < 3 {
            return None;
        }
        region.insert("pts".into(), Value::Array(pts));
    } else {
        region.insert("ref".into(), Value::String(s_of(r.get("ref"), 40)));
    }
    let m = if a.get("module").is_some_and(|v| truthy(Some(v))) {
        crate::pv::clean_module(a.get("module"))
    } else {
        crate::pv::clean_module(Some(&crate::pv::starter_module()))
    };
    let site = match a.get("site").filter(|s| s.is_object()) {
        Some(s) if fin_v(s.get("lat")).is_some_and(|x| x.abs() <= 90.0) && fin_v(s.get("lon")).is_some_and(|x| x.abs() <= 180.0) => {
            let mut o = Map::new();
            o.insert("lat".into(), jnum(n_of(s.get("lat"), 0.0, -90.0, 90.0)));
            o.insert("lon".into(), jnum(n_of(s.get("lon"), 0.0, -180.0, 180.0)));
            if fin_v(s.get("tz")).is_some() {
                o.insert("tz".into(), jnum(n_of(s.get("tz"), 0.0, -12.0, 14.0)));
            }
            if let Some(n) = s.get("north").and_then(Value::as_array)
                && n.first().is_some_and(|x| fin_v(Some(x)).is_some())
                && n.get(1).is_some_and(|x| fin_v(Some(x)).is_some())
            {
                o.insert("north".into(), json!([jnum(n_of(n.first(), 0.0, -1e9, 1e9)), jnum(n_of(n.get(1), 1.0, -1e9, 1e9))]));
            }
            Some(Value::Object(o))
        }
        _ => None,
    };
    let id_raw = crate::js::string_of(a.get("id"));
    let ok_id = id_raw.strip_prefix("sa").is_some_and(|r| !r.is_empty() && r.len() <= 16 && r.bytes().all(|b| b.is_ascii_digit()));
    let id = if ok_id { id_raw } else { next_id(&string_or_empty(a.get("id")), "sa") };
    let name = {
        let n = s_of(a.get("name"), 80);
        if n.is_empty() { "Solar array".to_string() } else { n }
    };
    let keep: Vec<Value> =
        crate::js::arr(a.get("keep")).iter().take(200).map(|k| s_of(Some(k), 40)).filter(|k| !k.is_empty()).map(Value::String).collect();
    let ground = match a.get("ground").and_then(Value::as_str) {
        Some(g) if ["eg", "fg"].contains(&g) => g,
        _ => "auto",
    };
    let mut o = Map::new();
    o.insert("id".into(), Value::String(id));
    o.insert("name".into(), Value::String(name));
    o.insert("region".into(), Value::Object(region));
    o.insert("keep".into(), Value::Array(keep));
    o.insert("ground".into(), Value::String(ground.to_string()));
    o.insert("site".into(), site.unwrap_or(Value::Null));
    o.insert("module".into(), m["module"].clone());
    o.insert("options".into(), clean_options(a.get("options")));
    if let Some(sm) = a.get("summary").filter(|v| v.is_object()) {
        let mut s = Map::new();
        s.insert("count".into(), jnum(n_of(sm.get("count"), 0.0, 0.0, 1e6)));
        s.insert("modules".into(), jnum(n_of(sm.get("modules"), 0.0, 0.0, 1e8)));
        s.insert("kwp".into(), jnum(n_of(sm.get("kwp"), 0.0, 0.0, 1e9)));
        if fin_v(sm.get("kwh")).is_some() {
            s.insert("kwh".into(), jnum(n_of(sm.get("kwh"), 0.0, 0.0, 1e12)));
        }
        o.insert("summary".into(), Value::Object(s));
    }
    Some(Value::Object(o))
}

/// `cleanSolar(obj, id)`: the project's PV arrays (`{ arrays }`) or `None` when none is valid.
pub fn clean_solar(obj: Option<&Value>, next_id: &dyn Fn(&str, &str) -> String) -> Option<Value> {
    let obj = obj.filter(|v| v.is_object())?;
    let arrays: Vec<Value> =
        crate::js::arr(obj.get("arrays")).iter().take(100).filter_map(|a| clean_solar_array(Some(a), next_id)).collect();
    if arrays.is_empty() { None } else { Some(json!({ "arrays": arrays })) }
}

/// `regionOf(project, a)` (solar-run.js): the array's polygon — a poly's own points, or the parcel's / pad's corners
/// (three at least) — or null.
pub fn region_of(state: &Value, a: Option<&Value>) -> Value {
    let r = a.and_then(|x| x.get("region")).cloned().unwrap_or_else(|| json!({}));
    let kind = r.get("kind").and_then(Value::as_str).unwrap_or("");
    if kind == "poly" {
        return match r.get("pts") {
            None | Some(Value::Null) => Value::Null,
            Some(v) => v.clone(),
        };
    }
    let list = if kind == "parcel" { state.get("parcels") } else { state.get("pads") };
    let Some(it) = crate::js::arr(list).iter().find(|x| x.get("id") == r.get("ref")) else { return Value::Null };
    let pts = crate::js::arr(it.get("pts"));
    if pts.len() < 3 {
        return Value::Null;
    }
    Value::Array(
        pts.iter()
            .map(|p| json!({ "x": p.get("x").cloned().unwrap_or(Value::Null), "y": p.get("y").cloned().unwrap_or(Value::Null) }))
            .collect(),
    )
}

/// `keepOutsOf(project, a)`: the polygons of the pads and parcels the array leaves empty (three points at least).
pub fn keep_outs_of(state: &Value, a: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for id in crate::js::arr(a.and_then(|x| x.get("keep"))) {
        let it = crate::js::arr(state.get("pads"))
            .iter()
            .find(|x| x.get("id") == Some(id))
            .or_else(|| crate::js::arr(state.get("parcels")).iter().find(|x| x.get("id") == Some(id)));
        if let Some(it) = it {
            let pts = crate::js::arr(it.get("pts"));
            if pts.len() >= 3 {
                out.push(Value::Array(
                    pts.iter()
                        .map(
                            |p| json!({ "x": p.get("x").cloned().unwrap_or(Value::Null), "y": p.get("y").cloned().unwrap_or(Value::Null) }),
                        )
                        .collect(),
                ));
            }
        }
    }
    out
}

/// `summaryOf(plan, y)`: the numbers the file keeps (`count`, `modules`, `kwp`, and `kwh` from a yield result), or
/// null when the plan is not ok.
pub fn summary_of(plan: Option<&Value>, y: Option<&Value>) -> Value {
    let Some(p) = plan.filter(|p| crate::js::truthy(p.get("ok"))) else { return Value::Null };
    let mut o = Map::new();
    for k in ["count", "modules", "kwp"] {
        o.insert(k.into(), p.get(k).cloned().unwrap_or(Value::Null));
    }
    if let Some(y) = y.filter(|y| crate::js::truthy(y.get("ok")))
        && let Some(kwh) = y.get("res").and_then(|r| r.get("total")).and_then(|t| t.get("acKwh")).and_then(Value::as_f64)
    {
        o.insert("kwh".into(), jnum(kwh.round()));
    }
    Value::Object(o)
}

/// `pointInPolygon(x, y, pts)` (geom2d.js): the even-odd ray cast over `{x, y}` points.
fn in_poly(poly: &[(f64, f64)], x: f64, y: f64) -> bool {
    let n = poly.len();
    if n == 0 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let p = poly[i];
        let q = poly[j];
        if (p.1 > y) != (q.1 > y) && x < ((q.0 - p.0) * (y - p.1)) / (q.1 - p.1) + p.0 {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// `distToEdges(poly, x, y)`: the distance to the nearest polygon edge (a zero-length edge is its point).
fn dist_to_edges(poly: &[(f64, f64)], x: f64, y: f64) -> f64 {
    let n = poly.len();
    if n == 0 {
        return f64::INFINITY;
    }
    let mut best = f64::INFINITY;
    let mut j = n - 1;
    for i in 0..n {
        let a = poly[j];
        let b = poly[i];
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx * dx + dy * dy;
        let t = if l != 0.0 { max(0.0, min(1.0, ((x - a.0) * dx + (y - a.1) * dy) / l)) } else { 0.0 };
        best = min(best, hypot(x - (a.0 + t * dx), y - (a.1 + t * dy)));
        j = i;
    }
    best
}

/// `gradient(pts)`: the least-squares plane z = a + b x + c y through `[x, y, z]` samples → its gradient `(gx, gy)`.
fn gradient(pts: &[(f64, f64, f64)]) -> (f64, f64) {
    let n = pts.len() as f64;
    let (mut sx, mut sy, mut sz) = (0.0, 0.0, 0.0);
    for p in pts {
        sx += p.0;
        sy += p.1;
        sz += p.2;
    }
    let (mx, my, mz) = (sx / n, sy / n, sz / n);
    let (mut xx, mut xy, mut yy, mut xz, mut yz) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for p in pts {
        let x = p.0 - mx;
        let y = p.1 - my;
        let z = p.2 - mz;
        xx += x * x;
        xy += x * y;
        yy += y * y;
        xz += x * z;
        yz += y * z;
    }
    let d = xx * yy - xy * xy;
    if d.abs() < 1e-12 { (0.0, 0.0) } else { ((xz * yy - yz * xy) / d, (yz * xx - xz * xy) / d) }
}

/// One table placed by `planGround` (metres, the site frame).
#[derive(Clone)]
struct PlanTable {
    q: f64,
    z0: f64,
    x: f64,
    y: f64,
    slope_deg: f64,
    pile_max: f64,
    corners: [[f64; 3]; 4],
}

/// `planGround(input)` (solar.js): tables of PV modules laid out on the terrain. `input` carries `units`, `site`,
/// `polygon`, `keepOut`, `module` and the options (`tilt`, `azimuth`, `perRow`, `stack`, `orient`, `gap`, `colGap`,
/// `clearance`, `setback`, `maxSlope`, `maxPile`, `step`, `hours`, `maxTables`, `keepOutMargin`); `ground(x, y)` is the
/// surface's `elevationAt` in project units (NaN off the surface). Returns `{ ok, tables, count, modules, kwp, perTable,
/// azimuth, options, module, site, units, pitch, flatPitch, sun, size, skipped, notes }` or `{ ok: false, error, tables }`.
pub fn plan_ground(input: &Value, ground: Option<&dyn Fn(f64, f64) -> f64>) -> Value {
    let empty = Map::new();
    let inp = input.as_object().unwrap_or(&empty);
    let units_v = inp.get("units").cloned().unwrap_or_else(|| json!("ft"));
    let m = units_v.as_str().and_then(crate::units::metres_per).unwrap_or(0.3048);
    let o = clean_options(Some(input));
    let mod_in = match inp.get("module") {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => crate::pv::starter_module(),
    };
    let mc = crate::pv::clean_module(Some(&mod_in));
    if mc.get("ok").and_then(Value::as_bool) != Some(true) {
        return json!({ "ok": false, "error": "solar.err.module", "tables": [] });
    }
    let module = mc.get("module").cloned().unwrap_or_else(|| json!({}));
    let mut poly: Vec<(f64, f64)> = Vec::new();
    for p in crate::js::arr(inp.get("polygon")) {
        if let (Some(x), Some(y)) = (p.get("x").and_then(Value::as_f64), p.get("y").and_then(Value::as_f64))
            && x.is_finite()
            && y.is_finite()
        {
            poly.push((x, y));
        }
    }
    let Some(g) = ground else { return json!({ "ok": false, "error": "solar.err.noground", "tables": [] }) };
    if poly.len() < 3 {
        return json!({ "ok": false, "error": "solar.err.region", "tables": [] });
    }
    let site = inp.get("site");
    let site_ok = site.is_some_and(|s| {
        s.get("lat").and_then(Value::as_f64).is_some_and(f64::is_finite) && s.get("lon").and_then(Value::as_f64).is_some_and(f64::is_finite)
    });
    if !site_ok {
        return json!({ "ok": false, "error": "solar.err.nosite", "tables": [] });
    }
    let lat = site.and_then(|s| s.get("lat")).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let az = o.get("azimuth").and_then(Value::as_f64).unwrap_or(if lat >= 0.0 { 180.0 } else { 0.0 });
    let keep: Vec<Vec<(f64, f64)>> = crate::js::arr(inp.get("keepOut"))
        .iter()
        .filter(|k| k.as_array().is_some_and(|a| a.len() >= 3))
        .map(|k| {
            k.as_array()
                .map(|a| {
                    a.iter()
                        .map(|p| {
                            (
                                p.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN) * m,
                                p.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN) * m,
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect();
    // geometry of one table, metres
    let opt = |k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let (tilt, per_row, stack, gap, col_gap, clearance, setback) =
        (opt("tilt"), opt("perRow"), opt("stack"), opt("gap"), opt("colGap"), opt("clearance"), opt("setback"));
    let (max_slope, max_pile, step, hours, max_tables, keep_margin) =
        (opt("maxSlope"), opt("maxPile"), opt("step"), opt("hours"), opt("maxTables"), opt("keepOutMargin"));
    let landscape = o.get("orient").and_then(Value::as_str) == Some("landscape");
    let lm = module.get("lengthMm").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let wm = module.get("widthMm").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let (across0, along0) = if landscape { (lm, wm) } else { (wm, lm) };
    let a_len = (per_row * across0 + (per_row - 1.0) * gap * 1000.0) / 1000.0;
    let ls = (stack * along0 + (stack - 1.0) * gap * 1000.0) / 1000.0;
    let d = ls * (tilt * RAD).cos();
    let h = ls * (tilt * RAD).sin();
    let tan_b = (tilt * RAD).tan();
    let win = crate::pv::winter_pitch(ls * 1000.0, tilt, az, site, hours);
    if let Some(e) = win.get("error") {
        return json!({ "ok": false, "error": e.clone(), "tables": [] });
    }
    let sun_az = win.get("sunAzimuth").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let elev = win.get("elevation").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let d_az = (sun_az - az) * RAD;
    let tan_e = (elev * RAD).tan() / max(0.2, d_az.cos());
    let flat_pitch = win.get("pitchMm").and_then(Value::as_f64).unwrap_or(f64::NAN) / 1000.0;
    // frame: q behind the tables (away from the way they face), s along the row
    let nh = crate::pv::bearing(az, site);
    let (bx, by, ux, uy) = (-nh[0], -nh[1], -nh[1], nh[0]);
    let local: Vec<(f64, f64)> = poly.iter().map(|p| (p.0 * m, p.1 * m)).collect();
    let at = |s: f64, q: f64| -> (f64, f64) { (s * ux + q * bx, s * uy + q * by) };
    let to_local = |x: f64, y: f64| -> (f64, f64) { (x * ux + y * uy, x * bx + y * by) };
    let (mut s0, mut s1, mut q0, mut q1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for p in &local {
        let l = to_local(p.0, p.1);
        s0 = min(s0, l.0);
        s1 = max(s1, l.0);
        q0 = min(q0, l.1);
        q1 = max(q1, l.1);
    }
    let zg = |x: f64, y: f64| -> Option<f64> {
        let z = g(x / m, y / m);
        z.is_finite().then_some(z * m)
    };
    let (mut skip_steep, mut skip_pile, mut skip_keep) = (0u64, 0u64, 0u64);
    let ok = |x: f64, y: f64| -> bool { in_poly(&local, x, y) && dist_to_edges(&local, x, y) >= setback - 1e-9 };
    let kept = |x: f64, y: f64| -> bool { keep.iter().any(|k| in_poly(k, x, y) || dist_to_edges(k, x, y) < keep_margin) };
    let try_table = |sc: f64, q: f64| -> Result<PlanTable, &'static str> {
        let mut samples: Vec<(f64, f64, f64)> = Vec::new();
        let mut plan: Vec<f64> = Vec::new();
        for ds in [-a_len / 2.0, 0.0, a_len / 2.0] {
            for dq in [0.0, d / 3.0, (2.0 * d) / 3.0, d] {
                let p = at(sc + ds, q + dq);
                if !ok(p.0, p.1) {
                    return Err("outside");
                }
                if !keep.is_empty() && kept(p.0, p.1) {
                    return Err("keep");
                }
                let Some(z) = zg(p.0, p.1) else { return Err("ground") };
                samples.push((p.0, p.1, z));
                plan.push(dq);
            }
        }
        let (gx, gy) = gradient(&samples);
        let slope_deg = hypot(gx, gy).atan() / RAD;
        if slope_deg > max_slope {
            return Err("steep");
        }
        let mut z0 = f64::NEG_INFINITY;
        for (i, p) in samples.iter().enumerate() {
            z0 = max(z0, p.2 - plan[i] * tan_b + clearance);
        }
        let mut pile_max = f64::NEG_INFINITY;
        for (i, p) in samples.iter().enumerate() {
            if plan[i] == 0.0 {
                pile_max = max(pile_max, z0 - p.2);
            }
        }
        if pile_max > max_pile {
            return Err("pile");
        }
        let c = |ds: f64, dq: f64, z: f64| -> [f64; 3] {
            let p = at(sc + ds, q + dq);
            [p.0, p.1, z]
        };
        let mid = at(sc, q);
        Ok(PlanTable {
            q,
            z0,
            x: mid.0,
            y: mid.1,
            slope_deg,
            pile_max,
            corners: [c(-a_len / 2.0, 0.0, z0), c(a_len / 2.0, 0.0, z0), c(a_len / 2.0, d, z0 + h), c(-a_len / 2.0, d, z0 + h)],
        })
    };
    let mut tables: Vec<(String, f64, PlanTable)> = Vec::new();
    let mut pitch_stats: Vec<f64> = Vec::new();
    let mut col = 0i64;
    let mut sc = s0 + a_len / 2.0;
    while sc <= s1 - a_len / 2.0 + 1e-9 && (tables.len() as f64) < max_tables {
        let mut q = q0;
        let mut prev: Option<PlanTable> = None;
        while q <= q1 - d + 1e-9 && (tables.len() as f64) < max_tables {
            match try_table(sc, q) {
                Err(skip) => {
                    if skip != "outside" && skip != "ground" {
                        match skip {
                            "steep" => skip_steep += 1,
                            "pile" => skip_pile += 1,
                            "keep" => skip_keep += 1,
                            _ => {}
                        }
                    }
                    q += max(step * 2.5, 0.25);
                    continue;
                }
                Ok(r) => {
                    if let Some(p) = &prev {
                        let top_z = p.z0 + h;
                        let q_top = p.q + d;
                        if q < q_top + 0.02 || r.z0 < top_z - (q - q_top) * tan_e - 1e-6 {
                            q += step;
                            continue;
                        }
                        pitch_stats.push(q - p.q);
                    }
                    tables.push((format!("t{}", tables.len() + 1), col as f64, r.clone()));
                    prev = Some(r);
                    q += d + 0.02;
                }
            }
        }
        sc += a_len + col_gap;
        col += 1;
    }
    let out: Vec<Value> = tables
        .iter()
        .map(|(id, col, tb)| {
            json!({
                "id": id, "col": jnum(*col), "x": jnum(tb.x / m), "y": jnum(tb.y / m), "z0": jnum(tb.z0 / m),
                "pileMax": jnum(tb.pile_max), "slopeDeg": jnum(tb.slope_deg),
                "corners": tb.corners.iter().map(|c| json!([jnum(c[0] / m), jnum(c[1] / m), jnum(c[2] / m)])).collect::<Vec<_>>()
            })
        })
        .collect();
    let n_out = out.len() as f64;
    let per_table = per_row * stack;
    let modules = n_out * per_table;
    let wp = module.get("wp").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let kwp = round(modules * wp / 10.0) / 100.0;
    let mut notes: Vec<Value> = Vec::new();
    if module.get("starter").is_some_and(|v| truthy(Some(v))) {
        notes.push(json!({ "key": "solar.note.starter" }));
    }
    if skip_steep > 0 {
        notes.push(json!({ "key": "solar.note.steep", "vars": { "n": jnum(skip_steep as f64), "deg": jnum(max_slope) } }));
    }
    if skip_pile > 0 {
        notes.push(json!({ "key": "solar.note.pile", "vars": { "n": jnum(skip_pile as f64), "h": jnum(max_pile) } }));
    }
    if n_out >= max_tables {
        notes.push(json!({ "key": "solar.note.cap", "vars": { "n": jnum(max_tables) } }));
    }
    let (pmin, pmax, pmean) = if pitch_stats.is_empty() {
        (flat_pitch, flat_pitch, flat_pitch)
    } else {
        let mut mn = f64::INFINITY;
        let mut mx = f64::NEG_INFINITY;
        let mut sum = 0.0;
        for &v in &pitch_stats {
            mn = min(mn, v);
            mx = max(mx, v);
            sum += v;
        }
        (mn, mx, sum / (pitch_stats.len() as f64))
    };
    json!({
        "ok": true, "tables": out, "count": jnum(n_out), "modules": jnum(modules), "kwp": jnum(kwp), "perTable": jnum(per_table),
        "azimuth": jnum(az), "options": o, "module": module, "site": site.cloned().unwrap_or(Value::Null), "units": units_v,
        "pitch": { "min": jnum(pmin), "max": jnum(pmax), "mean": jnum(pmean) }, "flatPitch": jnum(flat_pitch),
        "sun": { "elevation": jnum(elev), "azimuth": jnum(sun_az) },
        "size": { "across": jnum(a_len), "slant": jnum(ls), "depth": jnum(d), "height": jnum(h) },
        "skipped": { "steep": jnum(skip_steep as f64), "pile": jnum(skip_pile as f64), "outside": jnum(0.0), "ground": jnum(0.0), "keep": jnum(skip_keep as f64) },
        "notes": notes
    })
}

/// `moduleGeometry(table, plan)` (solar.js): the modules of one table in mm (the PV engine's axes), through pv.js's
/// `groundLayout` for a single table placed on its piles (empty when that fails).
pub fn module_geometry(table: &Value, plan: &Value) -> Vec<Value> {
    let m = plan.get("units").and_then(Value::as_str).and_then(crate::units::metres_per).unwrap_or(0.3048);
    let o = plan.get("options").cloned().unwrap_or_else(|| json!({}));
    let corners = crate::js::arr(table.get("corners"));
    let c0 = corners.first().and_then(Value::as_array);
    let c1 = corners.get(1).and_then(Value::as_array);
    let mut mid = [f64::NAN; 3];
    for (i, slot) in mid.iter_mut().enumerate() {
        let a = c0.and_then(|c| c.get(i)).and_then(Value::as_f64).unwrap_or(f64::NAN);
        let b = c1.and_then(|c| c.get(i)).and_then(Value::as_f64).unwrap_or(f64::NAN);
        *slot = (a + b) / 2.0;
    }
    let gap = o.get("gap").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let input = json!({
        "site": plan.get("site").cloned().unwrap_or(Value::Null),
        "module": plan.get("module").cloned().unwrap_or(Value::Null),
        "orient": o.get("orient").cloned().unwrap_or(Value::Null),
        "perRow": o.get("perRow").cloned().unwrap_or(Value::Null),
        "stack": o.get("stack").cloned().unwrap_or(Value::Null),
        "rows": 1,
        "tilt": o.get("tilt").cloned().unwrap_or(Value::Null),
        "azimuth": plan.get("azimuth").cloned().unwrap_or(Value::Null),
        "gap": jnum(gap * 1000.0),
        "origin": [jnum(mid[0] * m * 1000.0), jnum(mid[1] * m * 1000.0), jnum(mid[2] * m * 1000.0)],
        "clearance": 0,
        "pitchMm": 1e6
    });
    let g = crate::pv::ground_layout(&input, None);
    if g.get("error").is_some() { Vec::new() } else { crate::js::arr(g.get("modules")).to_vec() }
}

/// `horizonProfile(ground, at, opts)` (solar.js): the highest terrain angle seen from `at` in each 5° of bearing →
/// `{ az: [0, 5, … 355], el: [...] }` (empty when `at` has no ground under it). `units` defaults to 'ft', `radius` 1000,
/// `step` 10, `observer` 1.5 m above the ground there, `site` the compass frame.
pub fn horizon_profile(
    ground: &dyn Fn(f64, f64) -> f64,
    at_x: f64,
    at_y: f64,
    units: Option<&str>,
    radius: Option<f64>,
    step: Option<f64>,
    observer: Option<f64>,
    site: Option<&Value>,
) -> Value {
    let m = units.and_then(crate::units::metres_per).unwrap_or(0.3048);
    let radius = radius.unwrap_or(1000.0);
    let step = step.unwrap_or(10.0);
    let observer = observer.unwrap_or(1.5);
    let z0 = ground(at_x, at_y);
    let f = crate::pv::frame_of(site);
    let mut az: Vec<Value> = Vec::new();
    let mut el: Vec<Value> = Vec::new();
    if !z0.is_finite() {
        return json!({ "az": az, "el": el });
    }
    let mut a_i = 0i64;
    while a_i < 360 {
        let a = a_i as f64;
        let r = a * RAD;
        let dx = f.north[0] * r.cos() + f.east[0] * r.sin();
        let dy = f.north[1] * r.cos() + f.east[1] * r.sin();
        let mut best = 0.0;
        let mut d = step;
        while d <= radius {
            let z = ground(at_x + (dx * d) / m, at_y + (dy * d) / m);
            if !z.is_finite() {
                break;
            }
            best = max(best, (z * m - (z0 * m + observer)).atan2(d) / RAD);
            d += step;
        }
        az.push(json!(a_i));
        el.push(jnum(best));
        a_i += 5;
    }
    json!({ "az": az, "el": el })
}

/// `tableRows(plan)` (solar.js): the table list as rows for a CSV — `[id, col + 1, x, y, z0, pileMax, slopeDeg]`.
pub fn table_rows(plan: &Value) -> Vec<Value> {
    crate::js::arr(plan.get("tables"))
        .iter()
        .map(|t| {
            let col = t.get("col").and_then(Value::as_f64).unwrap_or(f64::NAN);
            let get = |k: &str| t.get(k).cloned().unwrap_or(Value::Null);
            json!([get("id"), jnum(col + 1.0), get("x"), get("y"), get("z0"), get("pileMax"), get("slopeDeg")])
        })
        .collect()
}

/// `yieldGround(plan, o, ground)` (solar.js): the year's energy of the planned tables, the tables shading one another
/// and the horizon (`ground`, the terrain surface's `elevationAt`) taking what it hides. `o` carries `sky`, `tAmb`,
/// `albedo`, `losses`, `inverter`, `maxModules`, `horizonRadius` and `shading` (false turns the shade off). Returns
/// `{ ok, res, shade: { frac, horizon, info }, notes }` or `{ ok: false, error: "solar.err.noarray" }` when there is no
/// table.
pub fn yield_ground(plan: &Value, o: &Value, ground: Option<&dyn Fn(f64, f64) -> f64>) -> Value {
    if !truthy(plan.get("ok")) || !truthy(plan.get("count")) {
        return json!({ "ok": false, "error": "solar.err.noarray" });
    }
    let empty = Map::new();
    let opts = o.as_object().unwrap_or(&empty);
    let site_v = plan.get("site");
    let site = crate::pv::pv_site(site_v);
    let sky = if truthy(opts.get("sky")) { crate::pv::sky_of(opts.get("sky")) } else { crate::pv::Sky::default() };
    let months = sky_year(&site, &sky, site.tz);
    let m = plan.get("units").and_then(Value::as_str).and_then(crate::units::metres_per).unwrap_or(0.3048);
    let tables = crate::js::arr(plan.get("tables"));
    let mut mods: Vec<Value> = Vec::new();
    let mut items: Vec<Value> = Vec::new();
    for tb in tables {
        mods.extend(module_geometry(tb, plan));
        let corners: Vec<[f64; 3]> = crate::js::arr(tb.get("corners"))
            .iter()
            .map(|c| {
                let cs = crate::js::arr(Some(c));
                [0, 1, 2].map(|k| cs.get(k).and_then(Value::as_f64).unwrap_or(f64::NAN) * m * 1000.0)
            })
            .collect();
        items.push(json!({ "owner": Value::Null, "tris": table_tris(&corners) }));
    }
    let tilt = plan.get("options").and_then(|x| x.get("tilt")).and_then(Value::as_f64).unwrap_or(f64::NAN);
    let azimuth = plan.get("azimuth").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let normal = crate::pv::plane_normal(tilt, azimuth, site_v);
    let mut frac: Option<Frac> = None;
    let mut shade_info: Value = Value::Null;
    let mut horizon: Option<Value> = None;
    if !matches!(opts.get("shading"), Some(Value::Bool(false))) {
        let sg = sun_grid_of(&months);
        let max_mods = match opts.get("maxModules") {
            Some(v) if truthy(Some(v)) => to_number(v),
            _ => 400.0,
        };
        let r = shade_grid(&mods, normal, &sg, &obstructions(&items), None, 2.0, max_mods, 20.0);
        shade_info = json!({ "samples": jnum(r.samples as f64), "rays": jnum(r.rays as f64) });
        let mut f = r.frac;
        if let Some(g) = ground {
            let n = tables.len() as f64;
            let (mut cx, mut cy) = (0.0, 0.0);
            for tb in tables {
                cx += tb.get("x").and_then(Value::as_f64).unwrap_or(f64::NAN) / n;
                cy += tb.get("y").and_then(Value::as_f64).unwrap_or(f64::NAN) / n;
            }
            let radius = match opts.get("horizonRadius") {
                Some(v) if truthy(Some(v)) => to_number(v),
                _ => 1500.0,
            };
            let hz = horizon_profile(g, cx, cy, plan.get("units").and_then(Value::as_str), Some(radius), None, None, site_v);
            if !crate::js::arr(hz.get("az")).is_empty() {
                let els = crate::js::arr(hz.get("el"));
                let h_at = |az: f64| -> f64 {
                    let a = ((az % 360.0) + 360.0) % 360.0 / 5.0;
                    let idx = (round(a) as i64).rem_euclid(72) as usize;
                    els.get(idx).and_then(Value::as_f64).unwrap_or(f64::NAN)
                };
                for mi in 0..12 {
                    for h in 0..24 {
                        if let Some(s) = sg.get(mi).and_then(|row| row.get(h)).copied().flatten()
                            && f.get(mi).and_then(|row| row.get(h)).is_some_and(Option::is_some)
                            && s.alt < h_at(s.az)
                            && let Some(slot) = f.get_mut(mi).and_then(|row| row.get_mut(h))
                        {
                            *slot = Some(1.0);
                        }
                    }
                }
            }
            horizon = Some(hz);
        }
        frac = Some(f);
    }
    let array = json!({
        "id": "ground", "name": "Ground array", "module": plan.get("module").cloned().unwrap_or(Value::Null),
        "modules": jnum(mods.len() as f64), "tilt": jnum(tilt), "azimuth": jnum(azimuth),
        "normal": [jnum(normal[0]), jnum(normal[1]), jnum(normal[2])]
    });
    let t_amb = match opts.get("tAmb") {
        Some(v) if !v.is_null() => v.clone(),
        _ => json!(20),
    };
    let albedo = match opts.get("albedo") {
        Some(v) if !v.is_null() => v.clone(),
        _ => jnum(0.2),
    };
    let losses = match opts.get("losses") {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => default_losses(),
    };
    let inverter = match opts.get("inverter") {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => Value::Null,
    };
    let sky_v = match opts.get("sky") {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => json!({ "mode": "clear" }),
    };
    let shade_v = match &frac {
        Some(f) => json!({ "ground": frac_json(f) }),
        None => json!({}),
    };
    let input = json!({
        "arrays": [array], "site": site_v.cloned().unwrap_or(Value::Null), "sky": sky_v, "tAmb": t_amb, "albedo": albedo,
        "losses": losses, "inverter": inverter, "shade": shade_v, "tz": site.tz.map_or(Value::Null, jnum)
    });
    let res = yield_of(&input, Some(&months));
    let frac_v = match &frac {
        Some(f) => frac_json(f),
        None => Value::Null,
    };
    let shade_out = json!({ "frac": frac_v, "horizon": horizon.unwrap_or(Value::Null), "info": shade_info });
    json!({ "ok": true, "res": res, "shade": shade_out, "notes": res.get("notes").cloned().unwrap_or_else(|| json!([])) })
}
