//! point-create.js (MW.485): design points from survey arithmetic — `polar`, `turned`, `bearingBearing` (parallel when
//! the cross product is under 1e-9), `distanceDistance`, `bearingDistance` (tangent when the miss is under
//! 1e-9 × the larger length), `slopeZ`, `stationOffsetPoint` (station-offset.js `pointAt`), `atInterval`, `between`,
//! `numberFor` and `addPoints` (one undo step).

use crate::alignment::Alignment;
use crate::design_points::{check_design_point, clean_range, next_number};
use crate::i18n::{self, F};
use crate::js::{hypot, is_integer, jnum, max, to_js_string, truthy};
use crate::points::Pt;
use crate::project::Project;
use serde_json::{Value, json};

pub const PARALLEL: f64 = 1e-9;
pub const TANGENT: f64 = 1e-9;
pub const MAX_ROWS: usize = 5000;

fn fnum(v: Option<&Value>) -> f64 {
    v.and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn pt_of(v: Option<&Value>) -> Option<(f64, f64)> {
    let v = v?;
    let x = v.get("x").and_then(Value::as_f64).filter(|x| x.is_finite())?;
    let y = v.get("y").and_then(Value::as_f64).filter(|x| x.is_finite())?;
    Some((x, y))
}

fn scale_of(vals: &[f64]) -> f64 {
    vals.iter().fold(1.0f64, |m, &v| max(m, v.abs()))
}

/// `polar(from, theta, dist)`: the point `dist` along the plan direction `theta` (radians, east = 0, counter-clockwise).
pub fn polar(from: Option<&Value>, theta: f64, dist: f64) -> Value {
    let fx = fnum(from.and_then(|p| p.get("x")));
    let fy = fnum(from.and_then(|p| p.get("y")));
    json!({ "x": jnum(fx + theta.cos() * dist), "y": jnum(fy + theta.sin() * dist) })
}

/// `turned(backTheta, angleDeg, side)`: the direction of a line of sight after an angle turned from the backsight —
/// right (clockwise) unless `side == "left"`.
pub fn turned(back_theta: f64, angle_deg: f64, side: Option<&str>) -> f64 {
    let a = angle_deg * std::f64::consts::PI / 180.0;
    back_theta + if side == Some("left") { a } else { -a }
}

/// `bearingBearing(p1, t1, p2, t2)`: the crossing of two lines (directions in radians), with their signed distances a / b
/// from each line's point; `parallel` when the directions' cross product is under 1e-9.
pub fn bearing_bearing(p1: Option<&Value>, t1: f64, p2: Option<&Value>, t2: f64) -> Value {
    let (Some((x1, y1)), Some((x2, y2))) = (pt_of(p1), pt_of(p2)) else { return json!({ "ok": false, "why": "input" }) };
    if !t1.is_finite() || !t2.is_finite() {
        return json!({ "ok": false, "why": "input" });
    }
    let (d1x, d1y) = (t1.cos(), t1.sin());
    let (d2x, d2y) = (t2.cos(), t2.sin());
    let cross = d1x * d2y - d1y * d2x;
    if cross.abs() < PARALLEL {
        return json!({ "ok": false, "why": "parallel" });
    }
    let (wx, wy) = (x2 - x1, y2 - y1);
    let a = (wx * d2y - wy * d2x) / cross;
    let b = (wx * d1y - wy * d1x) / cross;
    json!({ "ok": true, "points": [{ "x": jnum(x1 + d1x * a), "y": jnum(y1 + d1y * a), "a": jnum(a), "b": jnum(b) }] })
}

/// `distanceDistance(p1, r1, p2, r2)`: where two circles meet — the first answer left of p1 → p2, the second right; one
/// with `tangent: true` when they touch.
pub fn distance_distance(p1: Option<&Value>, r1: f64, p2: Option<&Value>, r2: f64) -> Value {
    let (Some((x1, y1)), Some((x2, y2))) = (pt_of(p1), pt_of(p2)) else { return json!({ "ok": false, "why": "input" }) };
    if !r1.is_finite() || !r2.is_finite() || r1 < 0.0 || r2 < 0.0 {
        return json!({ "ok": false, "why": "input" });
    }
    let (dx, dy) = (x2 - x1, y2 - y1);
    let d = hypot(dx, dy);
    let tol = TANGENT * scale_of(&[r1, r2, d]);
    if d < tol {
        return json!({ "ok": false, "why": "same" });
    }
    if d > r1 + r2 + tol {
        return json!({ "ok": false, "why": "apart" });
    }
    if d < (r1 - r2).abs() - tol {
        return json!({ "ok": false, "why": "inside" });
    }
    let a = (r1 * r1 - r2 * r2 + d * d) / (2.0 * d);
    let h = max(0.0, r1 * r1 - a * a).sqrt();
    let (mx, my) = (x1 + (dx * a) / d, y1 + (dy * a) / d);
    let l = (mx - (dy * h) / d, my + (dx * h) / d);
    let r = (mx + (dy * h) / d, my - (dx * h) / d);
    if h < tol {
        return json!({ "ok": true, "points": [{ "x": jnum(l.0), "y": jnum(l.1) }], "tangent": true });
    }
    json!({ "ok": true, "points": [{ "x": jnum(l.0), "y": jnum(l.1) }, { "x": jnum(r.0), "y": jnum(r.1) }] })
}

/// `bearingDistance(p1, t1, p2, r2)`: where the line from p1 on direction t1 is r2 from p2 — one answer with
/// `tangent: true` when they touch, else two (nearer first along the line); `miss` when the line passes too far.
pub fn bearing_distance(p1: Option<&Value>, t1: f64, p2: Option<&Value>, r2: f64) -> Value {
    let (Some((x1, y1)), Some((x2, y2))) = (pt_of(p1), pt_of(p2)) else { return json!({ "ok": false, "why": "input" }) };
    if !t1.is_finite() || !r2.is_finite() || r2 < 0.0 {
        return json!({ "ok": false, "why": "input" });
    }
    let (dx, dy) = (t1.cos(), t1.sin());
    let (ux, uy) = (x1 - x2, y1 - y2);
    let b = ux * dx + uy * dy;
    let c = ux * ux + uy * uy - r2 * r2;
    let disc = b * b - c;
    let len = hypot(ux, uy);
    let s1 = scale_of(&[r2, len]);
    let tol = TANGENT * s1 * s1;
    if disc < -tol {
        return json!({ "ok": false, "why": "miss" });
    }
    let s = max(0.0, disc).sqrt();
    let at = |a: f64| json!({ "x": jnum(x1 + dx * a), "y": jnum(y1 + dy * a), "a": jnum(a) });
    if s * s <= tol {
        return json!({ "ok": true, "points": [at(-b)], "tangent": true });
    }
    json!({ "ok": true, "points": [at(-b - s), at(-b + s)] })
}

/// `slopeZ(z0, run, pct)`: z0 + run × pct / 100, or null when a number is missing / not finite.
pub fn slope_z(z0: f64, run: f64, pct: f64) -> Value {
    if z0.is_finite() && run.is_finite() && pct.is_finite() { jnum(z0 + (run * pct) / 100.0) } else { Value::Null }
}

fn al_ok(al: Option<&Alignment>) -> Option<&Alignment> {
    al.filter(|a| !a.elements.is_empty() && a.errors.is_empty())
}

/// `stationOffsetPoint(al, sta, off)` (station-offset.js `pointAt`): the point at station `sta` and offset `off`
/// (left negative / right positive, measured perpendicular to the tangent).
pub fn station_offset_point(al: Option<&Alignment>, sta: f64, off: f64) -> Value {
    let Some(al) = al_ok(al) else { return json!({ "ok": false, "why": "line" }) };
    if !sta.is_finite() || !off.is_finite() {
        return json!({ "ok": false, "why": "number" });
    }
    if !(sta >= al.start - 1e-9 && sta <= al.end + 1e-9) {
        return json!({ "ok": false, "why": "range" });
    }
    let Some(p) = al.point_at(sta) else { return json!({ "ok": false, "why": "range" }) };
    if !p.x.is_finite() || !p.y.is_finite() || !p.dir.is_finite() {
        return json!({ "ok": false, "why": "range" });
    }
    let d = p.dir - std::f64::consts::FRAC_PI_2;
    json!({ "ok": true, "x": jnum(p.x + d.cos() * off), "y": jnum(p.y + d.sin() * off), "dir": jnum(p.dir) })
}

/// `atInterval(al, from, to, step, off, zAt)`: every `step` from `from` (each station from + k × step, no running
/// sum), the last row at `to` exactly; `zAt(sta)` for the elevation (null when it gives no finite number).
pub fn at_interval(
    al: Option<&Alignment>,
    from: f64,
    to: f64,
    step: f64,
    off: f64,
    z_at: Option<&dyn Fn(f64) -> f64>,
) -> Value {
    let Some(al) = al_ok(al) else { return json!({ "ok": false, "why": "line" }) };
    if ![from, to, step, off].iter().all(|v| v.is_finite()) {
        return json!({ "ok": false, "why": "number" });
    }
    if !(step > 0.0) {
        return json!({ "ok": false, "why": "step" });
    }
    if !(to > from) {
        return json!({ "ok": false, "why": "order" });
    }
    if from < al.start - 1e-9 || to > al.end + 1e-9 {
        return json!({ "ok": false, "why": "range" });
    }
    let nf = ((to - from) / step + 1e-9).floor();
    if nf + 2.0 > MAX_ROWS as f64 {
        return json!({ "ok": false, "why": "many" });
    }
    let n = if nf.is_finite() && nf >= 0.0 { (nf as usize).min(MAX_ROWS) } else { 0 };
    let mut stas: Vec<f64> = (0..=n).map(|k| from + (k as f64) * step).collect();
    let last_i = stas.len().saturating_sub(1);
    if let Some(last) = stas.get(last_i).copied() {
        if to - last > 1e-9 * max(1.0, to - from) {
            stas.push(to);
        } else if let Some(slot) = stas.get_mut(last_i) {
            *slot = to;
        }
    }
    let mut rows: Vec<Value> = Vec::new();
    for sta in stas {
        let r = station_offset_point(Some(al), sta, off);
        if r.get("ok").and_then(Value::as_bool) != Some(true) {
            return json!({ "ok": false, "why": r.get("why").cloned().unwrap_or(Value::Null) });
        }
        let z = match z_at {
            Some(f) => {
                let zv = f(sta);
                if zv.is_finite() { jnum(zv) } else { Value::Null }
            }
            None => Value::Null,
        };
        rows.push(json!({ "x": r["x"].clone(), "y": r["y"].clone(), "sta": jnum(sta), "z": z }));
    }
    json!({ "ok": true, "rows": rows })
}

/// `between(a, b, { count | spacing })`: the points strictly between a and b — `count` equal parts, or every
/// `spacing` from a with the short gap left at b; z interpolated when both have one. Each row carries its fraction t.
pub fn between(a: Option<&Value>, b: Option<&Value>, opts: Option<&Value>) -> Value {
    let (Some((ax, ay)), Some((bx, by))) = (pt_of(a), pt_of(b)) else { return json!({ "ok": false, "why": "input" }) };
    let len = hypot(bx - ax, by - ay);
    if len < TANGENT {
        return json!({ "ok": false, "why": "same" });
    }
    let count_v = opts.and_then(|o| o.get("count")).filter(|v| !v.is_null());
    let spacing_v = opts.and_then(|o| o.get("spacing"));
    let count_mode = count_v.is_some();
    let (n, spacing) = if let Some(cv) = count_v {
        let Some(c) = cv.as_f64().filter(|c| c.is_finite() && is_integer(*c)) else { return json!({ "ok": false, "why": "count" }) };
        if c < 1.0 {
            return json!({ "ok": false, "why": "count" });
        }
        (c + 1.0, 0.0)
    } else {
        let Some(sp) = spacing_v.and_then(Value::as_f64).filter(|s| s.is_finite() && *s > 0.0) else {
            return json!({ "ok": false, "why": "step" });
        };
        let n = (len / sp - 1e-9).ceil();
        if n < 2.0 {
            return json!({ "ok": false, "why": "short" });
        }
        (n, sp)
    };
    if n > MAX_ROWS as f64 {
        return json!({ "ok": false, "why": "many" });
    }
    let az = a.and_then(|p| p.get("z")).and_then(Value::as_f64).filter(|z| z.is_finite());
    let bz = b.and_then(|p| p.get("z")).and_then(Value::as_f64).filter(|z| z.is_finite());
    let zz = az.is_some() && bz.is_some();
    let za = az.unwrap_or(f64::NAN);
    let zb = bz.unwrap_or(f64::NAN);
    let mut rows: Vec<Value> = Vec::new();
    let ni = n as usize;
    for k in 1..ni {
        let u = if count_mode { (k as f64) / n } else { ((k as f64) * spacing) / len };
        let z = if zz { jnum(za + (zb - za) * u) } else { Value::Null };
        rows.push(json!({ "x": jnum(ax + (bx - ax) * u), "y": jnum(ay + (by - ay) * u), "z": z, "t": jnum(u) }));
    }
    json!({ "ok": true, "rows": rows })
}

/// `numberFor(table, range, count)`: `count` consecutive design numbers — the first as `next_number` gives it, then
/// each next free one (never a name in use).
pub fn number_for(points: &[Value], range: Option<&Value>, count: usize) -> Vec<Value> {
    let r = clean_range(range);
    let first = next_number(points, Some(&r)).get("n").and_then(Value::as_str).unwrap_or("").to_string();
    let names: Vec<String> = points
        .iter()
        .map(|p| match p.get("n") {
            Some(v) => to_js_string(v),
            None => "undefined".to_string(),
        })
        .collect();
    let mut out: Vec<Value> = Vec::new();
    let mut v: f64 = first.parse().unwrap_or(f64::NAN);
    let whole = !first.is_empty() && first.len() <= 15 && first.bytes().all(|b| b.is_ascii_digit());
    if !whole {
        out.push(Value::String(first.clone()));
        v = f64::NAN;
    }
    while out.len() < count {
        if !v.is_finite() {
            let s = if out.is_empty() { "1".to_string() } else { out.len().to_string() };
            out.push(Value::String(s));
            continue;
        }
        let vs = crate::js::num_to_string(v);
        if names.iter().any(|n| n == &vs) {
            v += 1.0;
            continue;
        }
        out.push(Value::String(vs));
        v += 1.0;
    }
    out
}

/// `addPoints(project, rows, { d, label, range })`: the rows as design points, numbered by `number_for` (the explicit
/// range, else the project's design range, else the survey rule) and checked by `check_design_point`; all appended in
/// ONE undo step (the label `cp.undo.one` / `cp.undo.many` with the first number and the count unless given).
pub fn add_points(project: &mut Project, rows: Option<&Value>, d: &str, label: Option<&str>, range: Option<&Value>) -> Value {
    use crate::js::J;
    let rows_arr: Vec<Value> = rows.and_then(Value::as_array).cloned().unwrap_or_default();
    if rows_arr.is_empty() {
        return json!({ "ok": false, "why": "none", "message": i18n::t("cp.err.none", &[]) });
    }
    let design_range = match range {
        Some(v) => v.clone(),
        None => project.state.get("designRange").filter(|v| truthy(Some(v))).cloned().unwrap_or(Value::Null),
    };
    let pts: Vec<Value> = project.points.iter().map(|p| p.j()).collect();
    let nums = number_for(&pts, Some(&design_range), rows_arr.len());
    let mut points: Vec<Value> = Vec::new();
    for (i, r) in rows_arr.iter().enumerate() {
        let z = match r.get("z").and_then(Value::as_f64).filter(|z| z.is_finite()) {
            Some(zv) => jnum(zv),
            None => json!(""),
        };
        let spec = json!({
            "x": r.get("x").cloned().unwrap_or(Value::Null),
            "y": r.get("y").cloned().unwrap_or(Value::Null),
            "z": z, "d": d,
            "n": nums.get(i).cloned().unwrap_or(Value::Null)
        });
        let c = check_design_point(&pts, Some(&spec), Some(&design_range));
        if c.get("ok").and_then(Value::as_bool) != Some(true) {
            return json!({
                "ok": false, "why": "check",
                "message": c.get("message").cloned().unwrap_or(Value::Null),
                "errors": c.get("errors").cloned().unwrap_or(Value::Null)
            });
        }
        if let Some(p) = c.get("point") {
            points.push(p.clone());
        }
    }
    let first_n = points.first().and_then(|p| p.get("n")).and_then(Value::as_str).unwrap_or("").to_string();
    let label_s = match label {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => {
            let key = if points.len() == 1 { "cp.undo.one" } else { "cp.undo.many" };
            i18n::t(key, &[("n", F::from(first_n.as_str())), ("count", F::from(points.len()))])
        }
    };
    let new_pts: Vec<Pt> = points.iter().map(|p| crate::points::read_pt(p)).collect();
    project.edit_points(&label_s, &mut |mut pts: Vec<Pt>, _s: &mut Value| {
        for p in &new_pts {
            pts.push(p.clone());
        }
        Some(pts)
    });
    json!({ "ok": true, "points": points })
}

