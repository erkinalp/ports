//! assembly.js rest position helpers and asm-rest.js — 0.14 MW.483: a joint may carry `rest: { <value>: number }`
//! beside its limits and `restReturn: true` (go back to rest when a drag ends). Nothing here moves a part: it names
//! what would change and writes values. Ported: `restOf`, `restProblem`, `readRest`, `readRestSafe`, `restProblems`,
//! `awayFromRest` (assembly.js) and `restTargets`, `dragReturns`, `applyTargets`, `awayCount` (asm-rest.js).

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::HashMap;

fn num_ok(v: Option<&Value>) -> bool {
    jv::finite(v).is_some_and(|x| x.abs() < 1e9)
}

fn value_unit_deg(key: &str) -> bool {
    matches!(key, "angle" | "tiltX" | "tiltY" | "slotDir")
}

/// `restOf(j, key = JOINT_DOF[j.type]?.[0])`: a joint's rest value for one of its values (a number) or null.
pub fn rest_of(j: &Value, key: Option<&str>) -> Option<f64> {
    let dof = crate::asm::joint_dof(jv::s(j, "type"))?;
    let key = match key {
        Some(k) => k,
        None => *dof.first()?,
    };
    if !dof.contains(&key) {
        return None;
    }
    match j.get("rest")?.get(key)? {
        Value::Number(n) => n.as_f64(),
        _ => None,
    }
}

fn rest_problem_with(j: &Value, key: &str, v: Option<f64>, l: Option<(f64, f64)>) -> String {
    let Some(v) = v.or_else(|| rest_of(j, Some(key))) else { return String::new() };
    let Some((lo, hi)) = l.or_else(|| crate::asm::limit_of(j, Some(key))) else { return String::new() };
    if v >= lo - 1e-9 && v <= hi + 1e-9 {
        return String::new();
    }
    t("asm.rest.err_outside", &[("value", F::N(js::round(v * 1e6) / 1e6)), ("min", F::N(lo)), ("max", F::N(hi))])
}

/// `restProblem(j, key)`: the problem with a rest value against the joint's limits, or ''.
pub fn rest_problem(j: &Value, key: &str) -> String {
    rest_problem_with(j, key, None, None)
}

/// `readRest(R, type, limits)`: rest values from a file or the panel, each inside the limits (when given), or an error.
/// `limits` is `None` for a file read (shape only: a limit moved past a rest is kept and shown).
pub fn read_rest(r: Option<&Value>, ty: &str, limits: Option<&Value>) -> Result<Option<Value>, String> {
    let dof = crate::asm::joint_dof(ty).unwrap_or(&[]);
    let Some(r) = r.and_then(Value::as_object) else { return Err(t("asm.rest.err_bad", &[])) };
    let temp = jv::obj(vec![("type", ty.into()), ("limits", limits.cloned().unwrap_or(Value::Null))]);
    let mut out = jv::obj(vec![]);
    for (k, v) in r {
        if !dof.contains(&k.as_str()) {
            return Err(t("asm.rest.err_name", &[]));
        }
        let cap = if value_unit_deg(k) { 3600.0 } else { 1e6 };
        let Some(x) = jv::finite(Some(v)).filter(|_| num_ok(Some(v))) else { return Err(t("asm.rest.err_bad", &[])) };
        if x.abs() > cap {
            return Err(t("asm.rest.err_bad", &[]));
        }
        let pr = rest_problem_with(&temp, k, Some(x), None);
        if !pr.is_empty() {
            return Err(pr);
        }
        jv::set(&mut out, k, v.clone());
    }
    Ok(if out.as_object().is_some_and(|o| o.is_empty()) { None } else { Some(out) })
}

/// `readRestSafe(R, type, limits)`: `read_rest` that answers null instead of throwing.
pub fn read_rest_safe(r: Option<&Value>, ty: &str, limits: Option<&Value>) -> Option<Value> {
    read_rest(r, ty, limits).ok().flatten()
}

/// `restProblems(asm)`: rests a limit has been moved past, shown under Joints.
pub fn rest_problems(asm: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    for j in jv::arr(asm.get("joints")) {
        let dof = crate::asm::joint_dof(jv::s(j, "type")).unwrap_or(&[]);
        for k in dof {
            let m = rest_problem(j, k);
            if m.is_empty() {
                continue;
            }
            let name = js::string_of(j.get("name"));
            let msg: Value = t("model.assembly.joint_problem", &[("name", F::S(name)), ("message", F::S(m))]).into();
            // the JS object is written joint, rest, message: build it in that order
            let joint = j.get("id").cloned().unwrap_or(Value::Null);
            out.push(jv::obj(vec![("joint", joint), ("rest", true.into()), ("message", msg)]));
        }
    }
    out
}

/// `awayFromRest(j)`: the values of a joint that are away from its rest → `[{ key, rest, value }]`.
pub fn away_from_rest(j: &Value) -> Vec<Value> {
    let dof = crate::asm::joint_dof(jv::s(j, "type")).unwrap_or(&[]);
    let mut out = Vec::new();
    for k in dof {
        let Some(r) = rest_of(j, Some(k)) else { continue };
        let v = crate::asm::joint_value(j, Some(k));
        if (v - r).abs() > 1e-6 {
            out.push(jv::obj(vec![("key", (*k).into()), ("rest", jv::num(r)), ("value", jv::num(v))]));
        }
    }
    out
}

/// `restTargets(asm, { ids?, skip? })` → `[{ joint, key, from, value }]` the values away from rest.
pub fn rest_targets(asm: &Value, ids: Option<&[String]>, skip: Option<&dyn Fn(&str, &str) -> bool>) -> Vec<Value> {
    let mut out = Vec::new();
    for j in jv::arr(asm.get("joints")) {
        let jid = jv::s(j, "id");
        if let Some(ids) = ids
            && !ids.iter().any(|x| x == jid)
        {
            continue;
        }
        for a in away_from_rest(j) {
            let key = jv::s(&a, "key");
            if !rest_problem(j, key).is_empty() || skip.is_some_and(|f| f(jid, key)) {
                continue;
            }
            out.push(jv::obj(vec![
                ("joint", jid.into()),
                ("key", key.into()),
                ("from", a.get("value").cloned().unwrap_or(Value::Null)),
                ("value", a.get("rest").cloned().unwrap_or(Value::Null)),
            ]));
        }
    }
    out
}

/// `(x || 0)` followed by a numeric coercion.
fn js_or0(v: Option<&Value>) -> f64 {
    if !jv::truthy(v) {
        return 0.0;
    }
    cc_cad::js::to_number_opt(v)
}

/// `dragReturns(asm, before, { skip? })`: the same, for joints with `restReturn` whose value differs from `before`
/// (a map joint id → `{ key: value }`).
pub fn drag_returns(asm: &Value, before: &HashMap<String, Value>, skip: Option<&dyn Fn(&str, &str) -> bool>) -> Vec<Value> {
    let mut ids: Vec<String> = Vec::new();
    for j in jv::arr(asm.get("joints")) {
        if !jv::truthy(j.get("restReturn")) {
            continue;
        }
        let jid = jv::s(j, "id");
        let Some(b) = before.get(jid) else { continue };
        let changed = away_from_rest(j).iter().any(|a| {
            let key = jv::s(a, "key");
            (js_or0(b.get(key)) - js_or0(j.get(key))).abs() > 1e-9
        });
        if changed {
            ids.push(jid.to_string());
        }
    }
    rest_targets(asm, Some(&ids), skip)
        .into_iter()
        .filter(|x| {
            let jid = jv::s(x, "joint");
            let key = jv::s(x, "key");
            let Some(j) = jv::arr(asm.get("joints")).iter().find(|y| y.get("id").and_then(Value::as_str) == Some(jid)) else {
                return false;
            };
            let bv = before.get(jid).and_then(|b| b.get(key));
            (js_or0(bv) - js_or0(j.get(key))).abs() > 1e-9
        })
        .collect()
}

/// `applyTargets(asm, targets)`: writes the values; returns how many targets were given (a missing joint is skipped).
pub fn apply_targets(asm: &mut Value, targets: &[Value]) -> usize {
    if let Some(arr) = asm.get_mut("joints").and_then(Value::as_array_mut) {
        for x in targets {
            let jid = jv::s(x, "joint");
            let key = jv::s(x, "key");
            if let Some(j) = arr.iter_mut().find(|y| y.get("id").and_then(Value::as_str) == Some(jid))
                && let Some(o) = j.as_object_mut()
            {
                o.insert(key.to_string(), x.get("value").cloned().unwrap_or(Value::Null));
            }
        }
    }
    targets.len()
}

/// `awayCount(asm)`: how many joints are away from rest.
pub fn away_count(asm: &Value) -> usize {
    jv::arr(asm.get("joints")).iter().filter(|j| !away_from_rest(j).is_empty()).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn fnv(s: &str) -> String {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in s.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        format!("{h:016x}")
    }

    #[test]
    fn rest_matches_the_js_under_node() {
        // the hashes of `node tests/asm_rest_oracle.mjs <js-apps>/partcraft/app/asm-rest.js`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let rev = |extra: Value| -> Value {
            let mut o = json!({"id": "j1", "name": "Hinge", "type": "revolute", "a": {"inst": "i1"}, "b": {"inst": "i2"}, "angle": 30, "limits": {"min": -90, "max": 90}});
            for (k, v) in extra.as_object().unwrap() {
                jv::set(&mut o, k, v.clone());
            }
            o
        };
        let opt = |x: Option<f64>| x.map(jv::num).unwrap_or(Value::Null);

        // restOf
        let rest_of = Value::Array(vec![
            opt(rest_of(&rev(json!({"rest": {"angle": 10}})), None)),
            opt(rest_of(&rev(json!({"rest": {"angle": 10}})), Some("offset"))),
            opt(rest_of(&json!({"type": "cylindrical", "rest": {"angle": 5, "offset": 2}}), None)),
            opt(rest_of(&json!({"type": "cylindrical", "rest": {"angle": 5, "offset": 2}}), Some("offset"))),
            opt(rest_of(&json!({"type": "planar", "rest": {"angle": 1, "dx": 2}}), None)),
            opt(rest_of(&json!({"type": "rigid", "rest": {"angle": 1}}), None)),
            opt(rest_of(&json!({"type": "unknown", "rest": {"angle": 1}}), None)),
            opt(rest_of(&json!({"type": "revolute", "rest": {"angle": "5"}}), None)),
            opt(rest_of(&json!({"type": "revolute"}), None)),
        ]);
        check("restOf", &rest_of, "d0c8c6b1ed6b1e82");

        // restProblem
        let rp = rest_problem;
        let rest_problem_cases = Value::Array(
            vec![
                rp(&rev(json!({"rest": {"angle": 10}})), "angle"),
                rp(&rev(json!({"rest": {"angle": 90.0000000005}})), "angle"),
                rp(&rev(json!({"rest": {"angle": 90.00001}})), "angle"),
                rp(&rev(json!({"rest": {"angle": -100}})), "angle"),
                rp(&json!({"type": "revolute", "rest": {"angle": 10}}), "angle"),
                rp(&json!({"type": "revolute"}), "angle"),
                rp(&rev(json!({"rest": {"offset": 3}})), "offset"),
                rp(
                    &json!({"type": "cylindrical", "limits": {"angle": {"min": 0, "max": 90}, "offset": {"min": -5, "max": 5}}, "rest": {"angle": 95, "offset": 2}}),
                    "angle",
                ),
                rp(&json!({"type": "cylindrical", "limits": {"min": 0, "max": 90}, "rest": {"angle": 95}}), "angle"),
                rp(
                    &json!({"type": "cylindrical", "limits": {"min": 0, "max": 90}, "rest": {"angle": 95, "offset": 95}}),
                    "offset",
                ),
                rp(&json!({"type": "revolute", "limits": {"min": -1, "max": 1}, "rest": {"angle": 1.5}}), "angle"),
                rp(&json!({"type": "planar", "limits": {"dx": {"min": -5, "max": 5}}, "rest": {"dx": 6}}), "dx"),
            ]
            .into_iter()
            .map(Value::String)
            .collect(),
        );
        check("restProblem", &rest_problem_cases, "1234751baab134e3");

        // readRest
        let mut rr_ok = |r: Value, ty: &str, limits: Option<Value>| -> Value {
            match read_rest(Some(&r), ty, limits.as_ref()) {
                Ok(v) => jv::obj(vec![("ok", v.unwrap_or(Value::Null))]),
                Err(e) => jv::obj(vec![("err", e.into())]),
            }
        };
        let read_rest_cases = Value::Array(vec![
            rr_ok(json!({"angle": 10}), "revolute", None),
            rr_ok(json!({"angle": 10, "offset": 2}), "cylindrical", None),
            rr_ok(json!({"angle": 10}), "cylindrical", None),
            rr_ok(json!({}), "revolute", None),
            rr_ok(Value::Null, "revolute", None),
            rr_ok(json!([1]), "revolute", None),
            rr_ok(json!("x"), "revolute", None),
            rr_ok(json!({"angle": "10"}), "revolute", None),
            rr_ok(json!({"angle": 1e9}), "revolute", None),
            rr_ok(json!({"angle": 3601}), "revolute", None),
            rr_ok(json!({"angle": 3600}), "revolute", None),
            rr_ok(json!({"offset": 1e6}), "slider", None),
            rr_ok(json!({"offset": 1000001}), "slider", None),
            rr_ok(json!({"offset": 5}), "revolute", None),
            rr_ok(json!({"angle": 10}), "unknown", None),
            rr_ok(json!({"angle": 10}), "revolute", Some(json!({"min": -90, "max": 90}))),
            rr_ok(json!({"angle": 100}), "revolute", Some(json!({"min": -90, "max": 90}))),
            rr_ok(
                json!({"angle": 10, "offset": 2}),
                "cylindrical",
                Some(json!({"angle": {"min": 0, "max": 20}, "offset": {"min": 0, "max": 5}})),
            ),
            rr_ok(
                json!({"angle": 25, "offset": 2}),
                "cylindrical",
                Some(json!({"angle": {"min": 0, "max": 20}, "offset": {"min": 0, "max": 5}})),
            ),
        ]);
        check("readRest", &read_rest_cases, "41e3b3a58a359630");
        let safe = Value::Array(vec![
            read_rest_safe(Some(&json!({"angle": 10})), "revolute", None).unwrap_or(Value::Null),
            read_rest_safe(Some(&json!({"angle": 100})), "revolute", Some(&json!({"min": -90, "max": 90}))).unwrap_or(Value::Null),
            read_rest_safe(Some(&Value::Null), "revolute", None).unwrap_or(Value::Null),
            read_rest_safe(Some(&json!({})), "revolute", None).unwrap_or(Value::Null),
        ]);
        check("readRestSafe", &safe, "95f93f99f2f83374");

        // the shared assembly
        let asm = json!({
            "joints": [
                {"id": "j1", "name": "Hinge", "type": "revolute", "angle": 30, "limits": {"min": -90, "max": 90}, "rest": {"angle": 10}},
                {"id": "j2", "name": "Slide", "type": "slider", "offset": 5, "limits": {"min": 0, "max": 100}, "rest": {"offset": 0}, "restReturn": true},
                {"id": "j3", "name": "Cyl", "type": "cylindrical", "angle": 20, "offset": 3, "limits": {"angle": {"min": -90, "max": 90}, "offset": {"min": -10, "max": 10}}, "rest": {"angle": 10, "offset": 2}, "restReturn": true},
                {"id": "j4", "name": "Bad", "type": "revolute", "angle": 50, "limits": {"min": -90, "max": 90}, "rest": {"angle": 100}},
                {"id": "j5", "name": "AtRest", "type": "revolute", "angle": 10, "limits": {"min": -90, "max": 90}, "rest": {"angle": 10}, "restReturn": true},
                {"id": "j6", "name": "Dot", "type": "planar", "dx": 2, "dy": 1, "angle": 15, "limits": {"dx": {"min": -5, "max": 5}, "dy": {"min": -5, "max": 5}}, "rest": {"dx": 1, "dy": 1, "angle": 15}, "restReturn": true},
                {"id": "j7", "name": "BadRet", "type": "revolute", "angle": 30, "limits": {"min": -90, "max": 90}, "rest": {"angle": 100}, "restReturn": true}
            ]
        });
        check("restProblems", &Value::Array(rest_problems(&asm)), "0a1a5d326750371f");
        let away = Value::Array(vec![
            Value::Array(away_from_rest(&rev(json!({"rest": {"angle": 10}, "angle": 30})))),
            Value::Array(away_from_rest(&rev(json!({"rest": {"angle": 10}, "angle": 10.0000005})))),
            Value::Array(away_from_rest(&rev(json!({"rest": {"angle": 10}, "angle": 10.000002})))),
            Value::Array(away_from_rest(&rev(json!({"rest": {"angle": 10}, "angle": 200})))),
            Value::Array(away_from_rest(&rev(json!({"angle": 30})))),
            Value::Array(away_from_rest(
                &json!({"type": "cylindrical", "angle": 30, "offset": 5, "rest": {"angle": 10, "offset": 5}, "limits": {"min": -90, "max": 90}}),
            )),
            Value::Array(away_from_rest(&json!({"type": "ball", "angle": 1, "tiltX": 2, "tiltY": 3, "rest": {"tiltY": 0, "tiltX": 2}}))),
            Value::Array(away_from_rest(&json!({"type": "rigid", "rest": {}}))),
        ]);
        check("awayFromRest", &away, "fb91b7e93db0ee62");
        let tgt = Value::Array(rest_targets(&asm, None, None));
        check("restTargets", &tgt, "3df6eeccefdd5360");
        let ids13 = vec!["j1".to_string(), "j3".to_string()];
        check("restTargetsIds", &Value::Array(rest_targets(&asm, Some(&ids13), None)), "31f2cc6a5dadc179");
        let ids_empty: Vec<String> = Vec::new();
        check("restTargetsEmptyIds", &Value::Array(rest_targets(&asm, Some(&ids_empty), None)), "09612b07b5ecb5a5");
        let skip_keys = |jid: &str, key: &str| (jid == "j1" && key == "angle") || (jid == "j3" && key == "offset");
        check("restTargetsSkip", &Value::Array(rest_targets(&asm, None, Some(&skip_keys))), "099394439a3f6c15");

        let before: HashMap<String, Value> = HashMap::from([
            ("j1".to_string(), json!({"angle": 15})),
            ("j2".to_string(), json!({"offset": 0})),
            ("j3".to_string(), json!({"angle": 15, "offset": 2})),
            ("j4".to_string(), json!({"angle": 50})),
            ("j5".to_string(), json!({"angle": 10})),
            ("j6".to_string(), json!({"dx": 1, "dy": 0, "angle": 15})),
            ("j7".to_string(), json!({"angle": 30})),
        ]);
        check("dragReturns", &Value::Array(drag_returns(&asm, &before, None)), "cc1ab06c07745c72");
        check("dragReturnsSkip", &Value::Array(drag_returns(&asm, &before, Some(&skip_keys))), "099394439a3f6c15");
        let none_before: HashMap<String, Value> = HashMap::from([("j2".to_string(), json!({"offset": 5}))]);
        check("dragReturnsNone", &Value::Array(drag_returns(&asm, &none_before, None)), "09612b07b5ecb5a5");

        let mut asm_copy = asm.clone();
        let mut all_targets = rest_targets(&asm_copy, None, None);
        all_targets.push(json!({"joint": "nope", "key": "angle", "value": 1}));
        let n = apply_targets(&mut asm_copy, &all_targets);
        let n_empty = apply_targets(&mut asm_copy, &[]);
        let apply = jv::obj(vec![
            ("n", jv::unum(n)),
            ("nEmpty", jv::unum(n_empty)),
            ("joints", asm_copy.get("joints").cloned().unwrap_or(Value::Null)),
        ]);
        check("apply", &apply, "2a6a60f29422193f");
        check("awayCount", &jv::unum(away_count(&asm)), "af63ab4c86019949");
        check("awayCountEmpty", &jv::unum(away_count(&json!({"joints": []}))), "af63ad4c86019caf");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
