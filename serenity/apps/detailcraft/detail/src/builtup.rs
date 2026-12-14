//! builtup.js — the tapered welded I-beam (FX.852): a web whose depth goes from d0 to d1 and two flange plates, made as
//! three plate members in one assembly. No DOM. Millimeters.
//!
//! The beam's line is the underside of its bottom flange. The bottom flange lies straight along it; the web stands on
//! it, d0 deep (clear, between the flanges) at the start and d1 at the end; the top flange follows the web's sloping
//! edge, its ends cut square to itself, so its length is √(L² + (d1 − d0)²). Pure geometry and the stored-spec/read
//! helpers here; the model's `addBuiltup`/`updateBuiltup` edit path waits for member shape-field support.

use crate::geom::{V3, add, cross, dist, dot, mul, norm, sub};
use crate::i18n::{F, t, t0};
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

    #[test]
    fn add_and_update_builtup_in_a_model() {
        use crate::build::build;
        use crate::model::{Model, read_model_json, starter_state};
        let mut m = Model::new(starter_state("S"));
        let defaults = self::defaults();
        let spec = json!({
            "P": [0, 0, 0], "x": [1, 0, 0], "material": "S355", "phase": 1,
            "d0": defaults["d0"], "d1": defaults["d1"], "bf": defaults["bf"], "tf": defaults["tf"],
            "tw": defaults["tw"], "L": defaults["L"], "weld": defaults["weld"]
        });
        let ids = m.change("builtup", |tx| add_builtup(tx, &spec)).expect("add builtup");
        let web = ids["web"].as_str().unwrap_or("").to_string();
        assert!(web.starts_with('m'));
        let b = build(&m.state).expect("build");
        assert_eq!(b.parts.iter().filter(|p| p.id.starts_with('m')).count(), 3);
        let wp = b.parts.iter().find(|p| p.id == web).cloned().expect("web part");
        assert!(wp.outline.is_some());
        assert!(
            (wp.weight - crate::plate_shape::outline_area(wp.outline.as_ref().unwrap_or(&Value::Null)) * 12.0 * 7850.0 * 1e-9).abs() < 1e-9
        );
        let attached: Vec<_> = b.parts.iter().filter(|p| p.attach_to.as_deref() == Some(web.as_str())).collect();
        assert_eq!(attached.len(), 2);
        let text = m.to_json();
        let parsed: Value = serde_json::from_str(&text).expect("json");
        assert_eq!(parsed["version"], json!(3));
        let (back, _) = read_model_json(&text).expect("read");
        assert_eq!(back.stringify(), m.state.stringify());
        // equal depths: web rectangle, no outline, version back to 2, still the same assembly mark
        m.change("flat", |tx| update_builtup(tx, &web, &json!({ "d0": 200 }))).expect("flat");
        let b2 = build(&m.state).expect("build");
        let wp2 = b2.parts.iter().find(|p| p.id == web).cloned().expect("web");
        assert!(wp2.outline.is_none());
        let parsed2: Value = serde_json::from_str(&m.to_json()).expect("json");
        assert_eq!(parsed2["version"], json!(2));
        let marks = crate::marks::mark_parts(&b2, 1.0, true);
        let asm = marks.asm_mark(&web).unwrap_or("");
        assert!(asm.starts_with('B'), "web assembly mark {asm}");
        // a bad size is refused by name and changes nothing
        let before = m.state.stringify();
        let e = m
            .change("bad", |tx| {
                let mut bad = defaults_vec(&defaults);
                bad.insert("d0".into(), json!(0));
                bad.insert("P".into(), json!([0, 0, 0]));
                bad.insert("x".into(), json!([1, 0, 0]));
                add_builtup(tx, &Value::Object(bad))
            })
            .err()
            .unwrap_or_default();
        assert!(e.contains("Web depth at start"), "{e}");
        assert_eq!(m.state.stringify(), before);
        // deleting the web leaves the flanges loose
        let ids2 = m.change("builtup2", |tx| add_builtup(tx, &json!({ "P": [0, 0, 5000], "x": [1, 0, 0], "material": "S355", "phase": 1, "d0": 100, "d1": 200, "bf": 120, "tf": 12, "tw": 12, "L": 1000, "weld": 6 }))).expect("again");
        let web2 = ids2["web"].as_str().unwrap_or("").to_string();
        let bot2 = ids2["bottom"].as_str().unwrap_or("").to_string();
        m.change("del", |tx| {
            tx.remove_members(Some(&json!([web2.clone()])));
            Ok(())
        })
        .expect("remove");
        let mv: Value = m.state.to_value();
        let fl = mv["members"].as_array().into_iter().flatten().find(|x| x["id"] == json!(bot2)).cloned().unwrap_or(Value::Null);
        assert!(fl.get("attach").is_none());
    }
    fn defaults_vec(d: &Value) -> Map<String, Value> {
        d.as_object().cloned().unwrap_or_default()
    }
}

/// `addBuiltup(tx, o)`: the three plate members of a tapered beam, returning `{ web, bottom, top }` ids.
pub fn add_builtup(tx: &mut crate::model::Tx, o: &Value) -> crate::js::Res<Value> {
    let s = checked(o)?;
    let p = o.get("P").and_then(Value::as_array).map(|a| {
        [
            a.first().and_then(Value::as_f64).unwrap_or(f64::NAN),
            a.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN),
            a.get(2).and_then(Value::as_f64).unwrap_or(f64::NAN),
        ]
    });
    let x = o.get("x").and_then(Value::as_array).map(|a| {
        [
            a.first().and_then(Value::as_f64).unwrap_or(f64::NAN),
            a.get(1).and_then(Value::as_f64).unwrap_or(f64::NAN),
            a.get(2).and_then(Value::as_f64).unwrap_or(f64::NAN),
        ]
    });
    let (Some(p), Some(x)) = (p, x) else {
        return Err(t("builtup.err.field", &[("name", F::S(t("builtup.f.d0", &[])))]));
    };
    let x = norm(x);
    let up_in = o.get("up").filter(|v| crate::js::truthy(Some(v))).and_then(Value::as_array).map(|a| {
        [
            a.first().and_then(Value::as_f64).unwrap_or(0.0),
            a.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            a.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ]
    });
    let up = match up_in {
        Some(u) => norm(u),
        None => norm(sub([0.0, 0.0, 1.0], mul(x, x[2]))),
    };
    let g = builtup_plates(p, x, up, &s);
    let common = |m: &mut Map<String, Value>| {
        if let Some(v) = o.get("material").filter(|v| crate::js::truthy(Some(v))) {
            m.insert("material".into(), v.clone());
        }
        if let Some(v) = o.get("phase").filter(|v| crate::js::truthy(Some(v))) {
            m.insert("phase".into(), v.clone());
        }
    };
    let mut web = g.get("web").and_then(Value::as_object).cloned().unwrap_or_default();
    common(&mut web);
    web.insert(
        "name".into(),
        json!(o.get("name").filter(|v| crate::js::truthy(Some(v))).cloned().unwrap_or_else(|| json!(t("builtup.web", &[])))),
    );
    web.insert("role".into(), json!("web"));
    web.insert("asmAs".into(), json!("beam"));
    let mut spec = Map::new();
    for k in ["d0", "d1", "bf", "tf", "tw"] {
        if let Some(v) = s.get(k) {
            spec.insert(k.into(), v.clone());
        }
    }
    web.insert("builtup".into(), Value::Object(spec));
    let web_id = tx.add_member(Some(&Value::Object(web)))?.as_str().unwrap_or("").to_string();
    let mut ids = Map::new();
    ids.insert("web".into(), json!(web_id));
    for (role, name_key) in [("bottom", "builtup.bottom"), ("top", "builtup.top")] {
        let mut m = g.get(role).and_then(Value::as_object).cloned().unwrap_or_default();
        common(&mut m);
        m.insert("name".into(), json!(t(name_key, &[])));
        m.insert("role".into(), json!(role));
        m.insert("attach".into(), json!(web_id));
        m.insert("weld".into(), json!(s.get("weld").and_then(Value::as_f64).unwrap_or(0.0)));
        let id = tx.add_member(Some(&Value::Object(m)))?.as_str().unwrap_or("").to_string();
        ids.insert(role.into(), json!(id));
    }
    Ok(Value::Object(ids))
}

/// `updateBuiltup(tx, state, memberId, o)`: makes the three plates again from new sizes, keeping their ids/names/holes/phase.
pub fn update_builtup(tx: &mut crate::model::Tx, member_id: &str, o: &Value) -> crate::js::Res<Value> {
    let state_v = tx.s.to_value();
    let b = builtup_of(&state_v, member_id);
    if b.is_null() {
        return Err(t0("builtup.err.gone"));
    }
    let mut merged = b.get("spec").and_then(Value::as_object).cloned().unwrap_or_default();
    if let Some(o_obj) = o.as_object() {
        for (k, v) in o_obj {
            merged.insert(k.clone(), v.clone());
        }
    }
    let s = checked(&Value::Object(merged))?;
    let v3 = |v: &Value| -> Result<V3, String> {
        let a = v.as_array().ok_or_else(|| t0("builtup.err.gone"))?;
        Ok([
            a.first().and_then(Value::as_f64).unwrap_or(0.0),
            a.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            a.get(2).and_then(Value::as_f64).unwrap_or(0.0),
        ])
    };
    let p = v3(b.get("P").unwrap_or(&Value::Null))?;
    let x = v3(b.get("x").unwrap_or(&Value::Null))?;
    let up = v3(b.get("up").unwrap_or(&Value::Null))?;
    let g = builtup_plates(p, x, up, &s);
    let material = o
        .get("material")
        .filter(|v| crate::js::truthy(Some(v)))
        .cloned()
        .unwrap_or_else(|| b.pointer("/web/material").cloned().unwrap_or(json!("A992")));
    let mut ids = Map::new();
    for role in ["web", "bottom", "top"] {
        let Some(m_id) = b.pointer(&format!("/{role}/id")).and_then(Value::as_str) else { continue };
        ids.insert(role.into(), json!(m_id));
        let q = g.get(role).and_then(Value::as_object).cloned().unwrap_or_default();
        let mut patch = Map::new();
        patch.insert("start".into(), q.get("start").cloned().unwrap_or(Value::Null));
        patch.insert("end".into(), q.get("end").cloned().unwrap_or(Value::Null));
        patch.insert("rotation".into(), q.get("rotation").cloned().unwrap_or(json!(0)));
        patch.insert("profile".into(), q.get("profile").cloned().unwrap_or(Value::Null));
        patch.insert("position".into(), json!("middle"));
        patch.insert("material".into(), material.clone());
        patch.insert("rigid".into(), json!(true));
        patch.insert("outline".into(), q.get("outline").cloned().unwrap_or(Value::Null));
        if role == "web" {
            let mut spec = Map::new();
            for k in ["d0", "d1", "bf", "tf", "tw"] {
                if let Some(v) = s.get(k) {
                    spec.insert(k.into(), v.clone());
                }
            }
            patch.insert("builtup".into(), Value::Object(spec));
        } else {
            patch.insert(
                "weld".into(),
                if s.get("weld").and_then(Value::as_f64).unwrap_or(0.0) != 0.0 {
                    s.get("weld").cloned().unwrap_or(json!(0))
                } else {
                    Value::Null
                },
            );
        }
        tx.update_member(Some(&Value::from(m_id)), Some(&Value::Object(patch)))?;
    }
    Ok(Value::Object(ids))
}
