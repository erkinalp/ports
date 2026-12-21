//! design-points.js (0.12 CV.7): design points — a survey-style point placed in the project, marked by its side record
//! `blk: { src: 'design' }`. `designBlk`, `isDesign` / `sourceOf`, `cleanRange`, `nextNumber`, `checkDesignPoint`,
//! `addDesignPoint`, `designPoints` and `setSource` (one undo step each where they edit).

use crate::i18n::{self, F};
use crate::js::{is_object, jnum, len16, string_or_empty, strip_controls, to_js_string, truthy};
use crate::points::Pt;
use crate::project::Project;
use serde_json::{Map, Value, json};

const LIMIT_XY: f64 = 1e9;
const LIMIT_Z: f64 = 1e6;

/// `designBlk()`: the side record of a design point.
pub fn design_blk() -> Value {
    json!({ "src": "design" })
}

/// `isDesign(p)`: a truthy object whose `blk` is truthy and has `src === 'design'`.
pub fn is_design(p: Option<&Value>) -> bool {
    let Some(p) = p.filter(|v| truthy(Some(v))) else { return false };
    let Some(blk) = p.get("blk").filter(|b| truthy(Some(b))) else { return false };
    blk.get("src").and_then(Value::as_str) == Some("design")
}

/// `sourceOf(p)`: `design` or `survey`.
pub fn source_of(p: Option<&Value>) -> &'static str {
    if is_design(p) { "design" } else { "survey" }
}

/// `numberOf(v)`: a finite number as typed; else the text (commas removed) when it is a JS decimal literal; else NaN.
pub fn number_of(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().filter(|x| x.is_finite()).unwrap_or(f64::NAN),
        Some(Value::Null) | None => f64::NAN,
        Some(x) => {
            let s = to_js_string(x).trim().replace(',', "");
            if crate::js::test(crate::re!("^[+-]?(\\d+\\.?\\d*|\\.\\d+)([eE][+-]?\\d+)?$"), &s) {
                crate::js::str_to_number(&s)
            } else {
                f64::NAN
            }
        }
    }
}

/// `cleanRange(o)`: `{ from, to }` whole numbers 1 ≤ from ≤ to < 1e12 (to may be empty = no end); else null.
pub fn clean_range(o: Option<&Value>) -> Value {
    let Some(o) = o.filter(|v| is_object(Some(v))) else { return Value::Null };
    let from = number_of(o.get("from")).floor();
    let to = match o.get("to") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.is_empty() => None,
        Some(v) => Some(number_of(Some(v)).floor()),
    };
    if !(from >= 1.0 && from < 1e12) {
        return Value::Null;
    }
    if let Some(t) = to
        && !(t >= from && t < 1e12)
    {
        return Value::Null;
    }
    json!({ "from": jnum(from), "to": to.map_or(Value::Null, jnum) })
}

fn point_name(p: &Value) -> String {
    match p.get("n") {
        Some(v) => to_js_string(v),
        None => "undefined".to_string(),
    }
}

fn whole_number(s: &str) -> bool {
    !s.is_empty() && s.len() <= 15 && s.bytes().all(|b| b.is_ascii_digit())
}

/// `nextNumber(table, { range })`: with a range, after the highest number used inside it (the range's start when none),
/// skipping numbers in use; past the end the lowest free number inside the range; with the range full (or none) the
/// survey rule: the highest whole-number name outside the range + 1, skipping numbers in use.
pub fn next_number(points: &[Value], range: Option<&Value>) -> Value {
    let names: Vec<String> = points.iter().map(point_name).collect();
    let vals: Vec<f64> = names.iter().filter(|n| whole_number(n)).filter_map(|n| n.parse::<f64>().ok()).collect();
    let max = vals.iter().fold(0.0f64, |m, &v| if v > m { v } else { m });
    let r = clean_range(range);
    let taken = |v: f64| -> bool {
        let s = crate::js::num_to_string(v);
        names.iter().any(|n| n == &s)
    };
    let (top, out) = if r.is_object() {
        let rf = r.get("from").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let rt = r.get("to").and_then(Value::as_f64);
        let (mut top, mut out) = (-1.0f64, 0.0f64);
        for &v in &vals {
            if v >= rf && rt.is_none_or(|t| v <= t) {
                if v > top {
                    top = v;
                }
            } else if v > out {
                out = v;
            }
        }
        (top, out)
    } else {
        (-1.0, max)
    };
    if r.is_object() {
        let rf = r.get("from").and_then(Value::as_f64).unwrap_or(f64::NAN);
        let rt = r.get("to").and_then(Value::as_f64);
        let mut v = if top >= 0.0 { top + 1.0 } else { rf };
        while taken(v) && rt.is_none_or(|t| v <= t) {
            v += 1.0;
        }
        if rt.is_none_or(|t| v <= t) {
            return json!({ "n": crate::js::num_to_string(v), "inRange": true });
        }
        if let Some(t) = rt {
            let mut w = rf;
            while w <= t {
                if !taken(w) {
                    return json!({ "n": crate::js::num_to_string(w), "inRange": true });
                }
                w += 1.0;
            }
        }
    }
    let mut v = out + 1.0;
    while taken(v) {
        v += 1.0;
    }
    json!({ "n": crate::js::num_to_string(v), "inRange": r.is_null() })
}

/// `checkDesignPoint(table, spec, range)`: the typed values validated (coordinates finite under 1e9, z under 1e6, the
/// 200-char description with controls blanked and trimmed, the number: empty takes `next_number`, over 40 chars or
/// taken is an error). Returns `{ ok, point | errors, message }`; a valid point carries `blk: { src: 'design' }`.
pub fn check_design_point(points: &[Value], spec: Option<&Value>, range: Option<&Value>) -> Value {
    let empty = Map::new();
    let spec = spec.filter(|v| v.is_object()).and_then(Value::as_object).unwrap_or(&empty);
    let mut errors = Map::new();
    let mut first: Option<String> = None;
    let err = |errors: &mut Map<String, Value>, first: &mut Option<String>, k: &str, msg: String| {
        if first.is_none() {
            *first = Some(msg.clone());
        }
        errors.insert(k.to_string(), Value::String(msg));
    };
    let x = number_of(spec.get("x"));
    let y = number_of(spec.get("y"));
    if !x.is_finite() || x.abs() >= LIMIT_XY || !y.is_finite() || y.abs() >= LIMIT_XY {
        err(&mut errors, &mut first, "xy", i18n::t("pt.edit.coord", &[]));
    }
    let z_spec = spec.get("z");
    let z_present = match z_spec {
        None | Some(Value::Null) => false,
        Some(v) => !to_js_string(v).trim().is_empty(),
    };
    let mut z_out: Value = Value::Null;
    if z_present {
        let zv = number_of(z_spec);
        if !zv.is_finite() || zv.abs() >= LIMIT_Z {
            err(&mut errors, &mut first, "z", i18n::t("pt.edit.z", &[]));
        } else {
            z_out = jnum(zv);
        }
    }
    let d = strip_controls(&string_or_empty(spec.get("d")), " ").trim().to_string();
    if len16(&d) > 200 {
        err(&mut errors, &mut first, "d", i18n::t("pt.edit.d.long", &[]));
    }
    let mut n = strip_controls(&string_or_empty(spec.get("n")), "").trim().to_string();
    if n.is_empty() {
        n = next_number(points, range).get("n").and_then(Value::as_str).unwrap_or("").to_string();
    } else if len16(&n) > 40 {
        err(&mut errors, &mut first, "n", i18n::t("pt.edit.n.long", &[]));
    } else if points.iter().any(|p| point_name(p) == n) {
        err(&mut errors, &mut first, "n", i18n::t("pt.edit.n.taken", &[("n", F::from(n.as_str()))]));
    }
    if !errors.is_empty() {
        return json!({ "ok": false, "errors": Value::Object(errors), "message": first.unwrap_or_default() });
    }
    json!({
        "ok": true,
        "point": { "n": n, "x": jnum(x), "y": jnum(y), "z": z_out, "d": d, "blk": design_blk() },
        "errors": {}, "message": ""
    })
}

/// `addDesignPoint(project, spec, { label })`: `check_design_point` over the project's points and design range; on ok
/// the point is appended in one undo step (the label `dp.undo.add` with the point's number unless given).
pub fn add_design_point(project: &mut Project, spec: Option<&Value>, label: Option<&str>) -> Value {
    use crate::js::J;
    let pts: Vec<Value> = project.points.iter().map(|p| p.j()).collect();
    let range = project.state.get("designRange").cloned();
    let r = check_design_point(&pts, spec, range.as_ref());
    if r.get("ok").and_then(Value::as_bool) != Some(true) {
        return r;
    }
    let n = r["point"]["n"].as_str().unwrap_or("").to_string();
    let label_s = match label {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => i18n::t("dp.undo.add", &[("n", F::from(n.as_str()))]),
    };
    let newp = crate::points::read_pt(&r["point"]);
    project.edit_points(&label_s, &mut |mut pts: Vec<Pt>, _s: &mut Value| {
        pts.push(newp.clone());
        Some(pts)
    });
    r
}

fn pt_is_design(p: &Pt) -> bool {
    p.blk.as_ref().and_then(|b| b.get("src")).and_then(Value::as_str) == Some("design")
}

/// `designPoints(project)`: every design point, in table order.
pub fn design_points(project: &Project) -> Vec<Value> {
    use crate::js::J;
    project.points.iter().filter(|p| pt_is_design(p)).map(|p| p.j()).collect()
}

/// `setSource(project, names, source, { label })`: marks the named points design or survey (a block point's `blk`
/// with a name or a second reading is kept when unmaking; any other `blk` is dropped), in one undo step; returns the
/// number of points written.
pub fn set_source(project: &mut Project, names: Option<&Value>, source: &str, label: Option<&str>) -> f64 {
    let want: Vec<String> = match names {
        Some(Value::String(s)) => s.chars().map(|c| c.to_string()).collect(),
        other => crate::js::arr(other).iter().map(|v| to_js_string(v)).collect(),
    };
    if want.is_empty() || (source != "design" && source != "survey") {
        return 0.0;
    }
    let label_s = match label {
        Some(s) if !s.is_empty() => s.to_string(),
        _ => i18n::t(if source == "design" { "dp.undo.make" } else { "dp.undo.unmake" }, &[]),
    };
    let mut n: usize = 0;
    project.edit_points(&label_s, &mut |mut pts: Vec<Pt>, _s: &mut Value| {
        for i in 0..pts.len() {
            let Some(p) = pts.get(i).cloned() else { continue };
            if !want.iter().any(|w| w == &p.n) {
                continue;
            }
            if (if pt_is_design(&p) { "design" } else { "survey" }) == source {
                continue;
            }
            let mut q = p.clone();
            if source == "design" {
                q.blk = Some(design_blk());
            } else {
                let keep = p.blk.as_ref().is_some_and(|b| b.get("name").is_some() || b.get("v").is_some());
                if !keep {
                    q.blk = None;
                }
            }
            if let Some(slot) = pts.get_mut(i) {
                *slot = q;
            }
            n += 1;
        }
        if n == 0 { None } else { Some(pts) }
    });
    n as f64
}
