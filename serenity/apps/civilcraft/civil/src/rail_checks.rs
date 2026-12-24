//! rail-checks.js (0.8 CV.1): a railway alignment's track geometry checks beside the cant — the published form of
//! each rule with placeholder limits (`CHECK_LIMITS` / `rail.limits`), the signed curvature along the line, the
//! slope and the least horizontal radius, the shortest arc and straight at line speed, the rate of change of cant
//! deficiency over the transitions, the profile's grades and vertical curves, and the warnings in the Problems shape.

use crate::alignment::{Alignment, Element};
use crate::profile::Profile;
use crate::rail::{more_limits, n0s, n1s, n2s, rail_warn, ramp_peak, shape_of, to_m, to_proj};
use serde_json::{Map, Value, json};

/// `CHECK_LIMITS(units)`: the extra limits kept in `rail.limits` (the placeholders for the project's units).
pub fn check_limits(units: &str) -> Value {
    let m = more_limits();
    if units == "m" { m["m"].clone() } else { m["ft"].clone() }
}

/// `curvatureAt(al, sta)`: signed curvature (1 / project unit, + = turning left) at a station — 0 on a straight,
/// ±1/R on an arc. The 0.5 Rust alignment builds no spirals (the JS transition law has nothing to follow).
pub fn curvature_at(al: &Alignment, sta: f64) -> f64 {
    let Some(e) = al.element_at(sta) else {
        return 0.0;
    };
    match e {
        Element::Line { .. } => 0.0,
        Element::Arc(a) => {
            if a.ccw {
                1.0 / a.r
            } else {
                -1.0 / a.r
            }
        }
        Element::Spiral(sp) => {
            let sg = if sp.ccw { 1.0 } else { -1.0 };
            if sp.io == "cs" {
                return sp.k1 + ((sp.k2 - sp.k1) * sp.len.min((sta - sp.sta).max(0.0))) / sp.len;
            }
            let s = sp.len.min((sta - sp.sta).max(0.0));
            let u = if sp.len > 0.0 { if sp.io == "in" { s / sp.len } else { 1.0 - s / sp.len } } else { 1.0 };
            sg * crate::rail::ramp_shape(sp.tr, u) / sp.r
        }
    }
}

fn lim(l: &Value, k: &str, d: f64) -> f64 {
    l.get(k).and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(d)
}

/// `trackChecks(al, prof, rail, { speed, units, id, name, plan })` → `{ warnings, vertical, elements, grades }`.
/// `speed` is km/h on the line (None: the element-length and vertical-radius checks are not run); `plan` is
/// `rail::cant_plan`'s output for the deficiency-rate check.
pub fn track_checks(
    al: &Alignment,
    prof: Option<&Profile>,
    rail: &Value,
    speed: Option<f64>,
    units: &str,
    id: &str,
    name: &str,
    plan: Option<&Value>,
) -> Value {
    let empty = || json!({ "warnings": [], "vertical": [], "elements": [], "grades": [] });
    if !al.ok() || rail.get("on") != Some(&Value::Bool(true)) {
        return empty();
    }
    // { ...CHECK_LIMITS(units), ...(rail.limits || {}) }
    let mut merged = Map::new();
    if let Some(base) = check_limits(units).as_object() {
        for (k, v) in base {
            merged.insert(k.clone(), v.clone());
        }
    }
    if let Some(o) = rail.get("limits").and_then(Value::as_object) {
        for (k, v) in o {
            merged.insert(k.clone(), v.clone());
        }
    }
    let l = Value::Object(merged);
    let u = if units == "m" { "m" } else { "ft" };
    let v = speed.filter(|x| *x > 0.0).map(|x| x / 3.6);
    let mut warnings: Vec<Value> = Vec::new();
    let mut vertical: Vec<Value> = Vec::new();
    let mut elements: Vec<Value> = Vec::new();
    let mut grades: Vec<Value> = Vec::new();

    // ---- horizontal: least radius, shortest arc, shortest straight between curves, rate of change of cant deficiency
    let curves = al.curves();
    let need_len = v.filter(|_| lim(&l, "elementTime", 1.8) > 0.0).map(|vv| to_proj(vv * lim(&l, "elementTime", 1.8), units));
    for (k, c) in curves.iter().enumerate() {
        let pi = c.pi_index + 1;
        let radius_min = lim(&l, "radius", 0.0);
        if radius_min > 0.0 && c.r < radius_min - 1e-9 {
            rail_warn(
                &mut warnings,
                "rail.horiz.radius",
                "warning",
                &format!("pi{pi}-r"),
                id,
                name,
                vec![("pi", json!(pi)), ("r", json!(n1s(c.r))), ("min", json!(n1s(radius_min))), ("u", json!(u))],
                Some(json!({ "limit": radius_min, "value": c.r, "unit": u })),
            );
        }
        let arc_len = c.cs - c.sc;
        elements.push(json!({ "kind": "arc", "from": c.sc, "to": c.cs, "len": arc_len, "need": need_len.map_or(Value::Null, |x| json!(x)), "pi": pi }));
        if let Some(need) = need_len
            && arc_len > 1e-6
            && arc_len < need - 1e-9
        {
            rail_warn(
                &mut warnings,
                "rail.horiz.arc",
                "warning",
                &format!("pi{pi}-arc"),
                id,
                name,
                vec![("pi", json!(pi)), ("len", json!(n1s(arc_len))), ("min", json!(n1s(need))), ("u", json!(u))],
                Some(json!({ "limit": need, "value": arc_len, "unit": u })),
            );
        }
        if let Some(p) = if k > 0 { curves.get(k - 1) } else { None } {
            let st_len = c.ts - p.st;
            elements.push(json!({ "kind": "straight", "from": p.st, "to": c.ts, "len": st_len, "need": need_len.map_or(Value::Null, |x| json!(x)), "pi": pi }));
            if let Some(need) = need_len
                && st_len > 1e-6
                && st_len < need - 1e-9
            {
                let pa = p.pi_index + 1;
                rail_warn(
                    &mut warnings,
                    "rail.horiz.straight",
                    "warning",
                    &format!("pi{pa}-{pi}"),
                    id,
                    name,
                    vec![("a", json!(pa)), ("b", json!(pi)), ("len", json!(n1s(st_len))), ("min", json!(n1s(need))), ("u", json!(u))],
                    Some(json!({ "limit": need, "value": st_len, "unit": u })),
                );
            }
        }
    }
    if let (Some(vv), Some(pl)) = (v, plan)
        && let Some(pcs) = pl.get("curves").and_then(Value::as_array)
    {
        for pc in pcs {
            let Some(deficiency) = pc.get("deficiency").and_then(Value::as_f64).filter(|x| x.is_finite()) else { continue };
            let Some(pi_index) = pc.get("piIndex").and_then(Value::as_f64).map(|x| x as usize) else { continue };
            let Some(rec) = curves.iter().find(|c| c.pi_index == pi_index) else { continue };
            let tr = pc.get("tr").and_then(Value::as_str).unwrap_or("clothoid");
            let peak = ramp_peak(shape_of(tr).unwrap_or("linear")).unwrap_or(1.0);
            for (end, len) in [("TS", rec.ls1), ("ST", rec.ls2)] {
                if !(len > 0.0) {
                    continue;
                }
                let rate = (peak * deficiency.abs() * vv) / to_m(len, units);
                let max_rate = lim(&l, "defRate", 55.0);
                if rate > max_rate + 1e-9 {
                    rail_warn(
                        &mut warnings,
                        "rail.cant.defrate",
                        "warning",
                        &format!("pi{}-{end}-defrate", pi_index + 1),
                        id,
                        name,
                        vec![("pi", json!(pi_index + 1)), ("end", json!(end)), ("r", json!(n1s(rate))), ("max", json!(n1s(max_rate)))],
                        Some(json!({ "limit": max_rate, "value": rate, "unit": "mm/s" })),
                    );
                }
            }
        }
    }

    // ---- vertical: the profile's grades and vertical curves
    let Some(prof) = prof.filter(|p| p.ok() && p.pvis.len() >= 2) else {
        rail_warn(&mut warnings, "rail.vert.none", "note", "profile", id, name, Vec::new(), None);
        return json!({ "warnings": warnings, "vertical": vertical, "elements": elements, "grades": grades });
    };
    let inside = |a: f64, b: f64| b.min(al.end) - a.max(al.start) > 1e-9;
    for (i, g) in prof.grades.iter().enumerate() {
        if !inside(g.from, g.to) {
            continue;
        }
        let mm = g.g * 1000.0;
        grades.push(json!({ "from": g.from, "to": g.to, "g": mm }));
        let max_grade = lim(&l, "grade", 12.5);
        if mm.abs() > max_grade + 1e-9 {
            rail_warn(
                &mut warnings,
                "rail.vert.grade",
                "warning",
                &format!("grade{}", i + 1),
                id,
                name,
                vec![("g", json!(n2s(mm.abs()))), ("max", json!(n2s(max_grade))), ("from", json!(n0s(g.from))), ("to", json!(n0s(g.to)))],
                Some(json!({ "limit": max_grade, "value": mm.abs(), "unit": "mm/m" })),
            );
        }
    }
    let mut ramps: Vec<(f64, f64, f64)> = Vec::new();
    if let Some(pcs) = plan.and_then(|p| p.get("curves")).and_then(Value::as_array) {
        for c in pcs {
            let pi = c.get("piIndex").and_then(Value::as_f64).unwrap_or(0.0) + 1.0;
            for key in ["rampIn", "rampOut"] {
                if let Some(r) = c.get(key).filter(|r| r.is_object()) {
                    let from = r.get("from").and_then(Value::as_f64).unwrap_or(f64::NAN);
                    let to = r.get("to").and_then(Value::as_f64).unwrap_or(f64::NAN);
                    if from.is_finite() && to.is_finite() {
                        ramps.push((from, to, pi));
                    }
                }
            }
        }
    }
    // (the 0.5 Rust alignment has no spiral elements, so `trans` is empty)
    let trans: Vec<(f64, f64, f64)> = Vec::new();
    for c in &prof.curves {
        if !inside(c.bvc, c.evc) {
            continue;
        }
        let radius = c.l / (c.g2 - c.g1).abs();
        let v_radius = lim(&l, "vRadius", 0.35);
        let need = speed.filter(|s| *s > 0.0 && v_radius > 0.0).map(|s| to_proj(v_radius * s * s, units));
        vertical.push(json!({
            "pvi": c.i + 1, "bvc": c.bvc, "evc": c.evc, "L": c.l, "radius": radius,
            "need": need.map_or(Value::Null, |x| json!(x)), "kind": if c.crest { "crest" } else { "sag" }
        }));
        if let Some(need) = need
            && radius < need - 1e-9
        {
            rail_warn(
                &mut warnings,
                "rail.vert.radius",
                "warning",
                &format!("pvi{}-r", c.i + 1),
                id,
                name,
                vec![("pvi", json!(c.i + 1)), ("r", json!(n0s(radius))), ("min", json!(n0s(need))), ("u", json!(u))],
                Some(json!({ "limit": need, "value": radius, "unit": u })),
            );
        }
        let v_len = lim(&l, "vLength", 20.0);
        if v_len > 0.0 && c.l < v_len - 1e-9 {
            rail_warn(
                &mut warnings,
                "rail.vert.length",
                "warning",
                &format!("pvi{}-len", c.i + 1),
                id,
                name,
                vec![("pvi", json!(c.i + 1)), ("len", json!(n1s(c.l))), ("min", json!(n1s(v_len))), ("u", json!(u))],
                Some(json!({ "limit": v_len, "value": c.l, "unit": u })),
            );
        }
        let hit = ramps.iter().chain(trans.iter()).find(|(from, to, _)| to.min(c.evc) - from.max(c.bvc) > 1e-6);
        if let Some((_, _, pi)) = hit {
            let piv: Value =
                if *pi > 0.0 { if (*pi - pi.round()).abs() < 1e-9 { json!(pi.round() as i64) } else { json!(pi) } } else { json!("?") };
            rail_warn(
                &mut warnings,
                "rail.vert.ontransition",
                "note",
                &format!("pvi{}-tr", c.i + 1),
                id,
                name,
                vec![("pvi", json!(c.i + 1)), ("pi", piv)],
                None,
            );
        }
    }
    json!({ "warnings": warnings, "vertical": vertical, "elements": elements, "grades": grades })
}
