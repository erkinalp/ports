//! solar.js (0.8 EG.15): the ground PV array layout — the options model (`DEFAULTS`, `cleanOptions`). The layout
//! planner, the horizon profile, the yield and the tables follow in later slices.

use crate::js::{jnum, string_or_empty, to_number, truthy};
use serde_json::{Map, Value, json};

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
