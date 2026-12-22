//! solar-run.js (0.8 EG.15): one code path for ground PV arrays on terrain — `groundOf`, `siteOf` and `planArray`
//! (the pure `region_of` / `keep_outs_of` / `summary_of` live in [`crate::solar`]; `crsSite` needs the CRS frame and
//! lives in `cc-io-civil`).

use crate::js::{to_js_string, truthy};
use crate::project::{Project, js_stringify};
use crate::solar::{keep_outs_of, plan_ground, region_of};
use crate::tin::Surface;
use serde_json::{Value, json};
use std::sync::Arc;

/// `groundOf(project, a)` (solar-run.js): 'fg' the graded ground, 'eg' the existing, 'auto' = the graded one when there
/// is one (else the existing).
pub fn ground_of(project: &mut Project, a: Option<&Value>) -> Option<Arc<Surface>> {
    let ground = a.and_then(|x| x.get("ground")).and_then(Value::as_str).unwrap_or("");
    let fg = project.graded().surface.clone();
    let eg = project.eg().surface.clone().map(Arc::new);
    match ground {
        "fg" => fg,
        "eg" => eg,
        _ => fg.or(eg),
    }
}

/// `siteOf(project, a)`: the array's own place (`a.site`), else null.
pub fn site_of(a: Option<&Value>) -> Value {
    match a.and_then(|x| x.get("site")) {
        Some(v) if truthy(Some(v)) => v.clone(),
        _ => Value::Null,
    }
}

/// `planArray(project, a)` (solar-run.js): the array's plan from the project's ground through `planGround`, memoised on
/// the ground and the inputs under the key `solar:<id>` (the same `Arc` comes back until the ground or an input
/// changes). A region that resolves to nothing is refused with `solar.err.region`.
pub fn plan_array(project: &mut Project, a: &Value) -> Arc<Value> {
    let poly = region_of(&project.state, Some(a));
    let id_key = match a.get("id") {
        Some(Value::String(s)) => s.clone(),
        Some(v) => to_js_string(v),
        None => "undefined".to_string(),
    };
    let key = format!("solar:{id_key}");
    let region_key = json!([a.get("region"), a.get("keep"), a.get("ground"), a.get("site"), a.get("module"), a.get("options")]);
    let keep = keep_outs_of(&project.state, Some(a));
    let units_key = match project.state.get("units") {
        Some(Value::String(s)) => s.clone(),
        Some(v) => to_js_string(v),
        None => "undefined".to_string(),
    };
    let deps = format!(
        "{}|{}|{}|{}|{}{}",
        project.surface_deps(),
        project.grade_deps(),
        js_stringify(&region_key),
        js_stringify(&poly),
        js_stringify(&Value::Array(keep)),
        units_key
    );
    let a2 = a.clone();
    let poly2 = poly.clone();
    project.memo(&key, deps, |p| {
        let ground = ground_of(p, Some(&a2));
        if !truthy(Some(&poly2)) {
            return json!({ "ok": false, "error": "solar.err.region", "tables": [] });
        }
        let keep2 = keep_outs_of(&p.state, Some(&a2));
        let mut input = match a2.get("options") {
            Some(Value::Object(o)) => Value::Object(o.clone()),
            _ => json!({}),
        };
        if let Some(o) = input.as_object_mut() {
            o.insert("polygon".into(), poly2.clone());
            o.insert("units".into(), p.state.get("units").cloned().unwrap_or(Value::Null));
            o.insert("site".into(), site_of(Some(&a2)));
            o.insert("module".into(), a2.get("module").cloned().unwrap_or(Value::Null));
            o.insert("keepOut".into(), Value::Array(keep2));
        }
        match ground {
            Some(s) => {
                let f = |x: f64, y: f64| s.z_at(x, y).unwrap_or(f64::NAN);
                plan_ground(&input, Some(&f))
            }
            None => plan_ground(&input, None),
        }
    })
}
