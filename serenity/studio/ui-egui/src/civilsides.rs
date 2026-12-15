//! `sides.js` (pad side settings: per-side cut/fill slopes, vertical retaining walls) as the `civil.sides` command:
//!
//! `civil.sides` {name: JSON `{parse?: text}` | `{label?: H}` | `{clean?: sides, units?}` | `{set?: {sides, k, patch, n}, units?}`
//!   | `{walls?: {rays}}` | `{warnings?: {dl, pad}}` | `{setPad?: {id, k, patch, n?}}` | `{padWalls?: id}`} → parses a
//!   slope, labels one, cleans or sets the sides of a pad, writes the sides of a project pad (one undo step), or reports a
//!   wall run's quantities / warnings; `padWalls` reports the project pad's walls, quantities and warnings as graded.

use cc_civil::js::arr;
use cc_civil::sides as sd;
use serde_json::{Map, Value};

use crate::civilview::CivilView;

fn parse(spec: &str) -> Result<Value, String> {
    if spec.trim().is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    serde_json::from_str(spec).map_err(|e| format!("civil.sides: {e}"))
}

/// `civil.sides`.
pub fn sides_command(cv: &mut CivilView, name: &str) -> Result<(), String> {
    let v = parse(name)?;
    if let Some(p) = v.get("parse") {
        let text = p.as_str().unwrap_or("");
        cv.message = match sd::parse_slope(text) {
            Some(h) if h == 0.0 => format!("{text}: vertical (a retaining wall)"),
            Some(h) => format!("{text}: {h:.4} H per 1 V"),
            None => format!("{text}: not a slope"),
        };
        return Ok(());
    }
    if let Some(h) = v.get("label").and_then(Value::as_f64) {
        cv.message = sd::slope_label(h);
        return Ok(());
    }
    let units = v.get("units").and_then(Value::as_str).unwrap_or("ft");
    if let Some(c) = v.get("clean") {
        let n = v.get("n").and_then(Value::as_u64).and_then(|x| usize::try_from(x).ok()).unwrap_or(10000);
        cv.message = match sd::clean_sides(Some(c), units, n) {
            Some(s) => format!(
                "sides: {} edge(s) · wallT {} · wallLimit {} · maxSlope {}",
                arr(s.get("edges")).len(),
                s.get("wallT").and_then(Value::as_f64).unwrap_or(f64::NAN),
                s.get("wallLimit").and_then(Value::as_f64).unwrap_or(f64::NAN),
                s.get("maxSlope").and_then(Value::as_f64).map_or("none".to_string(), |x| x.to_string())
            ),
            None => "sides: plain pad (no walls, own slopes or checks)".to_string(),
        };
        return Ok(());
    }
    if let Some(s) = v.get("set") {
        let sides = s.get("sides");
        let k = s.get("k").cloned().unwrap_or(Value::Null);
        let patch = s.get("patch").cloned().unwrap_or(Value::Null);
        let n = s.get("n").and_then(Value::as_u64).and_then(|x| usize::try_from(x).ok()).unwrap_or(0);
        cv.message = match sd::set_side(sides, &k, &patch, n, units) {
            Some(out) => format!(
                "sides set: {} edge(s) · wallT {}",
                arr(out.get("edges")).len(),
                out.get("wallT").and_then(Value::as_f64).unwrap_or(f64::NAN)
            ),
            None => "sides set: plain pad again".to_string(),
        };
        return Ok(());
    }
    if let Some(w) = v.get("walls") {
        let rays = arr(w.get("rays")).to_vec();
        let runs = sd::wall_runs(&rays);
        let q = sd::wall_quantities(&runs);
        cv.message = format!(
            "walls: {} run(s) · length {} · face area {} · tallest {} · average {}",
            q.get("n").and_then(Value::as_u64).unwrap_or(0),
            q.get("length").and_then(Value::as_f64).unwrap_or(0.0),
            q.get("faceArea").and_then(Value::as_f64).unwrap_or(0.0),
            q.get("maxH").and_then(Value::as_f64).unwrap_or(0.0),
            q.get("avgH").and_then(Value::as_f64).unwrap_or(0.0)
        );
        return Ok(());
    }
    if let Some(w) = v.get("warnings") {
        let dl = w.get("dl").cloned().unwrap_or(Value::Null);
        let pad = w.get("pad").cloned().unwrap_or(Value::Null);
        let warn = sd::side_warnings(&dl, &pad);
        cv.message = if warn.is_empty() { "no side warnings".to_string() } else { format!("{} side warning(s)", warn.len()) };
        cv.report = warn.iter().filter_map(|x| x.get("text").and_then(Value::as_str).map(str::to_string)).collect();
        return Ok(());
    }
    if let Some(sp) = v.get("setPad") {
        let id = sp.get("id").and_then(Value::as_str).ok_or("civil.sides: setPad.id is required")?;
        let pads = arr(cv.project.state.get("pads")).to_vec();
        let Some(idx) = pads.iter().position(|p| p.get("id").and_then(Value::as_str) == Some(id)) else {
            return Err(format!("civil.sides: no pad {id}"));
        };
        let n_default = arr(pads.get(idx).and_then(|p| p.get("pts"))).len();
        let n = sp.get("n").and_then(Value::as_u64).and_then(|x| usize::try_from(x).ok()).unwrap_or(n_default);
        let k = sp.get("k").cloned().unwrap_or(Value::String("all".into()));
        let patch = sp.get("patch").cloned().unwrap_or(Value::Null);
        let base = pads.get(idx).and_then(|p| p.get("sides")).cloned().unwrap_or(Value::Null);
        let base = if base.is_object() { Some(base) } else { None };
        let units = cv.project.units().to_string();
        let new_sides = sd::set_side(base.as_ref(), &k, &patch, n, &units);
        let id2 = id.to_string();
        cv.project.change("Set pad sides", &mut |st: &mut Value| {
            if let Some(pad) = st
                .get_mut("pads")
                .and_then(Value::as_array_mut)
                .and_then(|a| a.iter_mut().find(|p| p.get("id").and_then(Value::as_str) == Some(id2.as_str())))
                && let Some(o) = pad.as_object_mut()
            {
                match &new_sides {
                    Some(side) => {
                        o.insert("sides".into(), side.clone());
                    }
                    None => {
                        o.shift_remove("sides");
                    }
                }
            }
        });
        cv.message = match new_sides {
            Some(side) => format!(
                "pad {id}: sides set · {} edge(s) · wallT {}",
                arr(side.get("edges")).len(),
                side.get("wallT").and_then(Value::as_f64).unwrap_or(f64::NAN)
            ),
            None => format!("pad {id}: plain pad (no sides)"),
        };
        return Ok(());
    }
    if let Some(pp) = v.get("padProp") {
        let id = pp.get("id").and_then(Value::as_str).ok_or("civil.sides: padProp.id is required")?;
        let key = pp.get("key").and_then(Value::as_str).ok_or("civil.sides: padProp.key is required")?;
        let value = pp.get("value").cloned().unwrap_or(Value::Null);
        let pads = arr(cv.project.state.get("pads")).to_vec();
        let Some(pad) = pads.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(id)) else {
            return Err(format!("civil.sides: no pad {id}"));
        };
        let n = arr(pad.get("pts")).len();
        let units = cv.project.units().to_string();
        let base = pad.get("sides").filter(|s| s.is_object());
        let Some(new_sides) = sd::set_prop(base, key, &value, n, &units) else {
            return Err(format!("civil.sides: pad {id} {key} = {value} is refused"));
        };
        let id2 = id.to_string();
        let label = cc_civil::i18n::t("sides.undo.set", &[]);
        cv.project.change(&label, &mut |st: &mut Value| {
            if let Some(pad) = st
                .get_mut("pads")
                .and_then(Value::as_array_mut)
                .and_then(|a| a.iter_mut().find(|p| p.get("id").and_then(Value::as_str) == Some(id2.as_str())))
                && let Some(o) = pad.as_object_mut()
            {
                o.insert("sides".into(), new_sides.clone());
            }
        });
        cv.message = format!("pad {id}: sides set · {} edge(s)", arr(new_sides.get("edges")).len());
        return Ok(());
    }
    if let Some(pw) = v.get("padWalls").and_then(Value::as_str) {
        let g = cv.project.graded();
        let Some(item) = g.items.iter().find(|it| it.kind == "pad" && it.id == Value::String(pw.to_string())) else {
            return Err(format!("civil.sides: no graded pad {pw}"));
        };
        let walls = item.info.get("walls").and_then(Value::as_array).cloned().unwrap_or_default();
        let warnings = item.info.get("warnings").and_then(Value::as_array).cloned().unwrap_or_default();
        if walls.is_empty() && warnings.is_empty() {
            cv.message = format!("pad {pw}: no walls or side warnings (no sides, or a plain sloped pad)");
            cv.report = Vec::new();
            return Ok(());
        }
        let q = sd::wall_quantities(&walls);
        let has = |key: &str, val: bool| -> String { if val { format!("{key}") } else { format!("no {key}") } };
        cv.message = format!(
            "pad {pw}: {} wall run(s) · length {} · face area {} · tallest {} · average {} · {} side warning(s) ({}, {})",
            q.get("n").and_then(Value::as_u64).unwrap_or(0),
            q.get("length").and_then(Value::as_f64).unwrap_or(0.0),
            q.get("faceArea").and_then(Value::as_f64).unwrap_or(0.0),
            q.get("maxH").and_then(Value::as_f64).unwrap_or(0.0),
            q.get("avgH").and_then(Value::as_f64).unwrap_or(0.0),
            warnings.len(),
            has("walls", !walls.is_empty()),
            has("warnings", !warnings.is_empty())
        );
        cv.report = warnings.iter().filter_map(|x| x.get("text").and_then(Value::as_str).map(str::to_string)).collect();
        return Ok(());
    }
    cv.message = "civil.sides: {parse, label, clean, set, walls, warnings, setPad, padProp, padWalls}".to_string();
    Ok(())
}
