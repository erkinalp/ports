//! builtup.js — the tapered welded I-beam (FX.852): a web whose depth goes from d0 to d1 and two flange plates, made as
//! three plate members in one assembly. No DOM. Millimeters.
//!
//! The beam's line is the underside of its bottom flange. The bottom flange lies straight along it; the web stands on
//! it, d0 deep (clear, between the flanges) at the start and d1 at the end; the top flange follows the web's sloping
//! edge, its ends cut square to itself, so its length is √(L² + (d1 − d0)²). Pure geometry and the stored-spec/read
//! helpers here; the model's `addBuiltup`/`updateBuiltup` edit path waits for member shape-field support.

use crate::geom::{V3, add, cross, dist, dot, mul, norm, sub};
use crate::i18n::{F, t};
use crate::js::{round, to_number};
use crate::plate_shape::rotation_for;
use crate::profiles::{get_profile_str, plate_name};
use serde_json::{Map, Value, json};

/// `BUILTUP_DEFAULTS`.
pub fn defaults() -> Value {
    json!({ "d0": 100, "d1": 200, "L": 1000, "bf": 120, "tf": 12, "tw": 12, "weld": 6 })
}
fn r3(v: f64) -> f64 {
    round(v * 1000.0) / 1000.0 + 0.0
}
fn range_of(k: &str) -> Option<(f64, f64)> {
    match k {
        "d0" | "d1" | "bf" => Some((10.0, 5000.0)),
        "tf" | "tw" => Some((1.0, 500.0)),
        _ => None,
    }
}
/// `cleanBuiltup(o)` → `{ ok: true, spec }` or `{ ok: false, field }`.
pub fn clean_builtup(o: &Value) -> Value {
    let mut spec = Map::new();
    for k in ["d0", "d1", "bf", "tf", "tw"] {
        let Some((lo, hi)) = range_of(k) else { continue };
        let v = match o.get(k) {
            None | Some(Value::Null) => f64::NAN,
            Some(v) => to_number(v),
        };
        if !v.is_finite() || v < lo || v > hi {
            return json!({ "ok": false, "field": k });
        }
        spec.insert(k.into(), json!(v));
    }
    json!({ "ok": true, "spec": Value::Object(spec) })
}
/// `checked(o)`: the clean sizes plus L and weld, or the reference's error text.
pub fn checked(o: &Value) -> Result<Value, String> {
    let c = clean_builtup(o);
    if c.get("ok").and_then(Value::as_bool) != Some(true) {
        let field = c.get("field").and_then(Value::as_str).unwrap_or("");
        let name = t(&format!("builtup.f.{field}"), &[]);
        return Err(t("builtup.err.field", &[("name", F::S(name))]));
    }
    let l = match o.get("L") {
        None | Some(Value::Null) => f64::NAN,
        Some(v) => to_number(v),
    };
    let weld = match o.get("weld") {
        None | Some(Value::Null) => 0.0,
        Some(v) => to_number(v),
    };
    if !(10.0..=100_000.0).contains(&l) {
        let name = t("builtup.f.L", &[]);
        return Err(t("builtup.err.field", &[("name", F::S(name))]));
    }
    if !(0.0..=100.0).contains(&weld) {
        let name = t("builtup.f.weld", &[]);
        return Err(t("builtup.err.field", &[("name", F::S(name))]));
    }
    let mut spec = c.get("spec").and_then(Value::as_object).cloned().unwrap_or_default();
    spec.insert("L".into(), json!(l));
    spec.insert("weld".into(), json!(weld));
    Ok(Value::Object(spec))
}
fn at(p: V3, x: V3, up: V3, along: f64, h: f64) -> V3 {
    add(add(p, mul(x, along)), mul(up, h))
}
fn plate(a: V3, b: V3, normal: V3, thickness: f64, width: f64) -> Value {
    let start = [r3(a[0]), r3(a[1]), r3(a[2])];
    let end = [r3(b[0]), r3(b[1]), r3(b[2])];
    let mut o = Map::new();
    o.insert("type".into(), json!("plate"));
    o.insert("profile".into(), json!(plate_name(thickness, width)));
    o.insert("start".into(), json!(start));
    o.insert("end".into(), json!(end));
    o.insert("rotation".into(), json!(rotation_for(start, end, normal)));
    o.insert("position".into(), json!("middle"));
    Value::Object(o)
}
/// `builtupPlates(P, x, up, s)`: the three plates for a beam whose bottom flange underside starts at P and runs along x.
pub fn builtup_plates(p: V3, x: V3, up: V3, s: &Value) -> Value {
    let d0 = s.get("d0").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let d1 = s.get("d1").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let l = s.get("L").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let bf = s.get("bf").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let tf = s.get("tf").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let tw = s.get("tw").and_then(Value::as_f64).unwrap_or(f64::NAN);
    let d = f64::max(d0, d1);
    let side = norm(cross(x, up));
    let mut web = plate(at(p, x, up, 0.0, tf + d / 2.0), at(p, x, up, l, tf + d / 2.0), side, tw, d);
    if (d0 - d1).abs() > 0.001
        && let Some(m) = web.as_object_mut()
    {
        m.insert("outline".into(), json!({ "pts": [[0.0, -d / 2.0], [l, -d / 2.0], [l, r3(-d / 2.0 + d1)], [0.0, r3(-d / 2.0 + d0)]] }));
    }
    let bottom = plate(at(p, x, up, 0.0, tf / 2.0), at(p, x, up, l, tf / 2.0), up, tf, bf);
    let n_top = norm(add(mul(x, -(d1 - d0)), mul(up, l)));
    let top =
        plate(add(at(p, x, up, 0.0, tf + d0), mul(n_top, tf / 2.0)), add(at(p, x, up, l, tf + d1), mul(n_top, tf / 2.0)), n_top, tf, bf);
    json!({ "web": web, "bottom": bottom, "top": top })
}
fn mem_by_id<'a>(state: &'a Value, id: &str) -> Option<&'a Value> {
    state.get("members")?.as_array()?.iter().find(|m| m.get("id").and_then(Value::as_str) == Some(id))
}
fn v3(v: Option<&Value>) -> V3 {
    let a = v.and_then(Value::as_array);
    [
        a.and_then(|a| a.first()).and_then(Value::as_f64).unwrap_or(0.0),
        a.and_then(|a| a.get(1)).and_then(Value::as_f64).unwrap_or(0.0),
        a.and_then(|a| a.get(2)).and_then(Value::as_f64).unwrap_or(0.0),
    ]
}
/// `builtupOf(state, memberId)` (state as JSON): `{ web, top, bottom, x, up, P, spec }` or null.
pub fn builtup_of(state: &Value, member_id: &str) -> Value {
    let Some(m) = mem_by_id(state, member_id) else {
        return Value::Null;
    };
    let web = if m.get("builtup").is_some_and(|v| crate::js::truthy(Some(v))) {
        Some(m)
    } else {
        m.get("attach").and_then(Value::as_str).and_then(|a| {
            state.get("members").and_then(Value::as_array).and_then(|ms| {
                ms.iter().find(|q| {
                    q.get("id").and_then(Value::as_str) == Some(a) && q.get("builtup").is_some_and(|v| crate::js::truthy(Some(v)))
                })
            })
        })
    };
    let Some(web) = web else { return Value::Null };
    let wid = web.get("id").and_then(Value::as_str).unwrap_or("");
    let ms = state.get("members").and_then(Value::as_array);
    let attached = |role: &str| -> Option<&Value> {
        ms?.iter().find(|q| q.get("attach").and_then(Value::as_str) == Some(wid) && q.get("role").and_then(Value::as_str) == Some(role))
    };
    let (Some(bottom), Some(top)) = (attached("bottom"), attached("top")) else {
        return Value::Null;
    };
    let x = norm(sub(v3(bottom.get("end")), v3(bottom.get("start"))));
    let mid = |q: &Value| -> V3 {
        let a = add(v3(q.get("start")), v3(q.get("end")));
        mul(a, 0.5)
    };
    let to_web = sub(mid(web), mid(bottom));
    let up = norm(sub(to_web, mul(x, dot(to_web, x))));
    let tf = bottom
        .get("profile")
        .and_then(Value::as_str)
        .and_then(|n| get_profile_str(n, &[]))
        .map_or_else(|| web.pointer("/builtup/tf").and_then(Value::as_f64).unwrap_or(f64::NAN), |p| p.t());
    let p = sub(v3(bottom.get("start")), mul(up, tf / 2.0));
    let spec = {
        let mut spec = web.get("builtup").and_then(Value::as_object).cloned().unwrap_or_default();
        let len = r3(dist(v3(bottom.get("start")), v3(bottom.get("end"))));
        spec.insert("L".into(), json!(len));
        let weld = bottom.get("weld").and_then(Value::as_f64).unwrap_or(0.0);
        spec.insert("weld".into(), json!(weld));
        Value::Object(spec)
    };
    json!({ "web": web, "top": top, "bottom": bottom, "x": x, "up": up, "P": p, "spec": spec })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clean_plates_and_builtup_of() {
        let c = clean_builtup(&json!({ "d0": 100, "d1": 200, "bf": 120, "tf": 12, "tw": 12 }));
        assert_eq!(c["ok"], json!(true));
        assert_eq!(c["spec"]["d0"].as_f64(), Some(100.0));
        assert_eq!(clean_builtup(&json!({ "d0": 0 }))["field"], json!("d0"));
        let s = json!({ "d0": 100, "d1": 200, "L": 1000, "bf": 120, "tf": 12, "tw": 12, "weld": 6 });
        let chk = checked(&s).expect("checked");
        assert_eq!(chk["weld"].as_f64(), Some(6.0));
        let pl = builtup_plates([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], &s);
        assert_eq!(pl["web"]["profile"], json!("PL12x200"));
        assert_eq!(pl["web"]["start"], json!([0.0, 0.0, 112.0]));
        assert_eq!(pl["web"]["rotation"].as_f64(), Some(90.0));
        assert_eq!(pl["web"]["outline"]["pts"], json!([[0.0, -100.0], [1000.0, -100.0], [1000.0, 100.0], [0.0, 0.0]]));
        assert_eq!(pl["bottom"]["rotation"].as_f64(), Some(0.0));
        assert_eq!(pl["top"]["start"], json!([-0.597, 0.0, 117.97]));
        assert_eq!(pl["top"]["end"], json!([999.403, 0.0, 217.97]));
        let st = json!({ "members": [
            { "id": "m1", "type": "plate", "profile": "PL12x200", "start": [0, 6, 150], "end": [1000, 6, 150], "rotation": 0, "position": "middle", "role": "web", "asmAs": "beam", "builtup": { "d0": 100, "d1": 200, "bf": 120, "tf": 12, "tw": 12 } },
            { "id": "m2", "type": "plate", "profile": "PL12x120", "start": [0, 0, 6], "end": [1000, 0, 6], "rotation": 0, "position": "middle", "role": "bottom", "attach": "m1", "weld": 6 },
            { "id": "m3", "type": "plate", "profile": "PL12x120", "start": [0, 0, 218.667], "end": [1000, 0, 318.667], "rotation": 0, "position": "middle", "role": "top", "attach": "m1", "weld": 6 }
        ] });
        let b = builtup_of(&st, "m2");
        assert_eq!(b["web"]["id"], json!("m1"));
        assert_eq!(b["top"]["id"], json!("m3"));
        assert_eq!(b["bottom"]["id"], json!("m2"));
        assert_eq!(b["x"], json!([1.0, 0.0, 0.0]));
        assert!((b["up"][1].as_f64().unwrap_or(0.0) - 0.04163054471218133).abs() < 1e-12);
        assert!((b["up"][2].as_f64().unwrap_or(0.0) - 0.999133073092352).abs() < 1e-12);
        assert_eq!(b["spec"]["L"].as_f64(), Some(1000.0));
        assert_eq!(b["spec"]["weld"].as_f64(), Some(6.0));
        assert_eq!(builtup_of(&json!({ "members": [] }), "x"), Value::Null);
        assert!(checked(&json!({ "d0": 100, "d1": 200, "bf": 120, "tf": 12, "tw": 12, "L": 5 })).is_err());
        assert!(checked(&json!({ "d0": 100, "d1": 200, "bf": 120, "tf": 12, "tw": 12, "L": 1000, "weld": 101 })).is_err());
    }
}
