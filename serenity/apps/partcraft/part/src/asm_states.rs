//! asm-states.js — named assembly states (0.13 MW.8; 0.14 MW.538 colors): the untrusted-file reader of
//! `asm.states = [{ id: 'q<n>', name, parts: { <inst>: { place, hidden?, color? } }, joints: { <joint>: { angle, offset, dx, dy,
//! tiltX, tiltY, slide, slotDir } }, colors? }]`. The capture / apply / compare behaviours are still open.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::HashSet;

pub const MAX_STATES: usize = 200;
/// The joint values a state keeps (`VALUE_KEYS`).
pub const VALUE_KEYS: [&str; 8] = ["angle", "offset", "dx", "dy", "tiltX", "tiltY", "slide", "slotDir"];

fn num(v: Option<&Value>) -> Option<f64> {
    jv::as_num(v).filter(|x| x.is_finite() && x.abs() < 1e9)
}
fn clean(s: &str) -> String {
    js::slice16(&js::trim(&js::strip_ctrl(s)), 60)
}
fn hex(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit())
}

/// `readStates(raw, instIds, jointIds, take)`: the states from an untrusted file; errors `mw8.err_file`.
pub fn read_states(
    raw: Option<&Value>,
    inst_ids: &HashSet<String>,
    joint_ids: &HashSet<String>,
    take: &mut dyn FnMut(Option<&Value>, char) -> Result<String, String>,
) -> Result<Vec<Value>, String> {
    let Some(raw) = raw.filter(|r| !r.is_null()) else { return Ok(Vec::new()) };
    let Some(arr) = raw.as_array().filter(|a| a.len() <= MAX_STATES) else {
        return Err(t("mw8.err_file", &[]));
    };
    let mut names: Vec<String> = Vec::new();
    let mut out: Vec<Value> = Vec::new();
    for s in arr {
        let Some(obj) = s.as_object() else { return Err(t("mw8.err_file", &[])) };
        if obj.get("parts").is_none_or(|p| !p.is_object()) {
            return Err(t("mw8.err_file", &[]));
        }
        let id = take(s.get("id"), 'q')?;
        let name = clean(s.get("name").and_then(Value::as_str).unwrap_or(""));
        let name = if name.is_empty() { t("mw8.name_fallback", &[]) } else { name };
        let name =
            if names.iter().any(|n| n.to_lowercase() == name.to_lowercase()) { format!("{} ({id})", js::slice16(&name, 50)) } else { name };
        names.push(name.to_lowercase());
        let colors = matches!(s.get("colors"), Some(Value::Bool(true)));
        let mut parts = serde_json::Map::new();
        for (pid, p) in s.get("parts").and_then(Value::as_object).into_iter().flatten() {
            if !inst_ids.contains(pid) {
                continue;
            }
            let place = p.get("place").and_then(Value::as_array).filter(|a| a.len() == 16 && a.iter().all(|x| num(Some(x)).is_some()));
            let Some(place) = place else { return Err(t("mw8.err_file", &[])) };
            let mut po = jv::obj(vec![("place", Value::Array(place.clone()))]);
            if matches!(p.get("hidden"), Some(Value::Bool(true))) {
                jv::set(&mut po, "hidden", true.into());
            }
            if colors && let Some(c) = p.get("color").and_then(Value::as_str).filter(|c| hex(c)) {
                jv::set(&mut po, "color", c.into());
            }
            parts.insert(pid.clone(), po);
        }
        let mut joints = serde_json::Map::new();
        if let Some(js_) = s.get("joints").filter(|j| j.is_object()) {
            for (jid, v) in js_.as_object().into_iter().flatten() {
                if !joint_ids.contains(jid) {
                    continue;
                }
                if !v.is_object() {
                    return Err(t("mw8.err_file", &[]));
                }
                let mut jo = jv::Obj::new();
                for k in VALUE_KEYS {
                    if let Some(x) = v.get(k) {
                        let Some(n) = num(Some(x)) else { return Err(t("mw8.err_file", &[])) };
                        jo.insert(k.to_string(), jv::num(n));
                    }
                }
                joints.insert(jid.clone(), Value::Object(jo));
            }
        }
        let mut o =
            jv::obj(vec![("id", id.into()), ("name", name.into()), ("parts", Value::Object(parts)), ("joints", Value::Object(joints))]);
        if colors {
            jv::set(&mut o, "colors", true.into());
        }
        out.push(o);
    }
    Ok(out)
}

fn same_place(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&v, &w)| (v - w).abs() <= 1e-9 * js::max(1.0, v.abs()))
}
fn find_index(asm: &Value, id: &str) -> Option<usize> {
    jv::arr(asm.get("states")).iter().position(|s| jv::is_str(s.get("id"), id))
}
fn snapshot(asm: &Value, keep: bool) -> Value {
    let mut parts = serde_json::Map::new();
    for i in jv::arr(asm.get("instances")) {
        let mut po = jv::obj(vec![("place", Value::Array(jv::arr(i.get("place")).to_vec()))]);
        if jv::truthy(i.get("hidden")) {
            jv::set(&mut po, "hidden", true.into());
        }
        if keep && let Some(c) = i.get("color").and_then(Value::as_str).filter(|c| hex(c)) {
            jv::set(&mut po, "color", c.into());
        }
        parts.insert(jv::s(i, "id").to_string(), po);
    }
    let mut joints = serde_json::Map::new();
    for j in jv::arr(asm.get("joints")) {
        let mut jo = jv::Obj::new();
        for k in VALUE_KEYS {
            if let Some(x) = j.get(k).filter(|x| jv::as_num(Some(x)).is_some()) {
                jo.insert(k.to_string(), x.clone());
            }
        }
        joints.insert(jv::s(j, "id").to_string(), Value::Object(jo));
    }
    let mut o = jv::obj(vec![("parts", Value::Object(parts)), ("joints", Value::Object(joints))]);
    if keep {
        jv::set(&mut o, "colors", true.into());
    }
    o
}
fn free_name(asm: &Value, name: &str) -> Result<String, String> {
    let n = clean(name);
    let used = |cand: &str| jv::arr(asm.get("states")).iter().any(|s| jv::s(s, "name").to_lowercase() == cand.to_lowercase());
    if !n.is_empty() {
        if used(&n) {
            return Err(t("mw8.err_name_used", &[("name", F::from(n))]));
        }
        return Ok(n);
    }
    let mut k = jv::arr(asm.get("states")).len() + 1;
    loop {
        let g = t("mw8.default_name", &[("n", F::from(k))]);
        if !used(&g) {
            return Ok(g);
        }
        k += 1;
    }
}

/// `captureState(asm, name, keep)`: a new state (`q<seq>`), its parts / joints snapshotted (colours only when `keep`).
pub fn capture_state(asm: &mut Value, name: &str, keep: bool) -> Result<Value, String> {
    if jv::arr(asm.get("states")).len() >= MAX_STATES {
        return Err(t("mw8.err_too_many", &[("max", F::from(MAX_STATES))]));
    }
    if jv::arr(asm.get("instances")).is_empty() {
        return Err(t("mw8.err_empty", &[]));
    }
    let seq = jv::int(asm.get("seq")).unwrap_or(0.0).max(0.0) as i64;
    let id = format!("q{seq}");
    let nm = free_name(asm, name)?;
    let snap = snapshot(asm, keep);
    let mut s = jv::obj(vec![("id", id.into()), ("name", nm.into())]);
    if let Some(o) = snap.as_object() {
        for (k, v) in o {
            jv::set(&mut s, k, v.clone());
        }
    }
    jv::set(asm, "seq", jv::num(seq as f64 + 1.0));
    if let Some(arr) = asm.get_mut("states").and_then(Value::as_array_mut) {
        arr.push(s.clone());
    } else if let Some(o) = asm.as_object_mut() {
        o.insert("states".into(), Value::Array(vec![s.clone()]));
    }
    Ok(s)
}

/// `updateState(asm, id)`: the snapshot is taken again, keeping the state's Keep colors choice.
pub fn update_state(asm: &mut Value, id: &str) -> Result<Value, String> {
    let Some(i) = find_index(asm, id) else { return Err(t("mw8.err_missing", &[])) };
    let old = jv::arr(asm.get("states")).get(i).cloned().unwrap_or(Value::Null);
    let keep = matches!(old.get("colors"), Some(Value::Bool(true)));
    let snap = snapshot(asm, keep);
    let mut s = jv::obj(vec![("id", jv::s(&old, "id").into()), ("name", jv::s(&old, "name").into())]);
    if let Some(o) = snap.as_object() {
        for (k, v) in o {
            jv::set(&mut s, k, v.clone());
        }
    }
    if let Some(arr) = asm.get_mut("states").and_then(Value::as_array_mut) {
        arr[i] = s.clone();
    }
    Ok(s)
}

/// `renameState(asm, id, name)`.
pub fn rename_state(asm: &mut Value, id: &str, name: &str) -> Result<Value, String> {
    let Some(i) = find_index(asm, id) else { return Err(t("mw8.err_missing", &[])) };
    let n = clean(name);
    if n.is_empty() {
        return Err(t("mw8.err_name_empty", &[]));
    }
    let lower = n.to_lowercase();
    if jv::arr(asm.get("states")).iter().enumerate().any(|(j, s)| j != i && jv::s(s, "name").to_lowercase() == lower) {
        return Err(t("mw8.err_name_used", &[("name", F::from(n))]));
    }
    let Some(s) = asm.get_mut("states").and_then(Value::as_array_mut).and_then(|a| a.get_mut(i)) else {
        return Err(t("mw8.err_missing", &[]));
    };
    jv::set(s, "name", n.into());
    Ok(s.clone())
}

/// `deleteState(asm, id)`: the `states` key goes when the list is empty.
pub fn delete_state(asm: &mut Value, id: &str) -> Result<(), String> {
    if find_index(asm, id).is_none() {
        return Err(t("mw8.err_missing", &[]));
    }
    let out: Vec<Value> = jv::arr(asm.get("states")).iter().filter(|s| !jv::is_str(s.get("id"), id)).cloned().collect();
    if out.is_empty() {
        jv::del(asm, "states");
    } else {
        jv::set(asm, "states", Value::Array(out));
    }
    Ok(())
}

/// `keepsColors(asm, id)` (a state read before colours were kept has it off).
pub fn keeps_colors(asm: &Value, id: &str) -> bool {
    find_index(asm, id).is_some_and(|i| matches!(jv::arr(asm.get("states")).get(i).and_then(|s| s.get("colors")), Some(Value::Bool(true))))
}

/// `setKeepColors(asm, id, on)`: ticking on stores each copy's colour as it is now; off drops every colour in the state.
pub fn set_keep_colors(asm: &mut Value, id: &str, on: bool) -> Result<Value, String> {
    let Some(i) = find_index(asm, id) else { return Err(t("mw8.err_missing", &[])) };
    let instances: Vec<Value> = jv::arr(asm.get("instances")).to_vec();
    let Some(arr) = asm.get_mut("states").and_then(Value::as_array_mut) else { return Err(t("mw8.err_missing", &[])) };
    let Some(s) = arr.get_mut(i) else { return Err(t("mw8.err_missing", &[])) };
    if on {
        jv::set(s, "colors", true.into());
        if let Some(parts) = s.get_mut("parts").and_then(Value::as_object_mut) {
            for inst in &instances {
                let iid = jv::s(inst, "id");
                if let Some(p) = parts.get_mut(iid) {
                    jv::del(p, "color");
                    if let Some(c) = inst.get("color").and_then(Value::as_str).filter(|c| hex(c)) {
                        jv::set(p, "color", c.into());
                    }
                }
            }
        }
    } else {
        jv::del(s, "colors");
        if let Some(parts) = s.get_mut("parts").and_then(Value::as_object_mut) {
            for p in parts.values_mut() {
                jv::del(p, "color");
            }
        }
    }
    Ok(s.clone())
}

/// `applyState(asm, id)` → `{ parts, joints, shown, hidden, colored }`.
pub fn apply_state(asm: &mut Value, id: &str) -> Result<Value, String> {
    let Some(i) = find_index(asm, id) else { return Err(t("mw8.err_missing", &[])) };
    let s = jv::arr(asm.get("states")).get(i).cloned().unwrap_or(Value::Null);
    let colors = matches!(s.get("colors"), Some(Value::Bool(true)));
    let (mut np, mut nj, mut shown, mut hidden, mut colored) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let parts = s.get("parts").and_then(Value::as_object).cloned().unwrap_or_default();
    if let Some(insts) = asm.get_mut("instances").and_then(Value::as_array_mut) {
        for inst in insts.iter_mut() {
            let Some(p) = parts.get(jv::s(inst, "id")) else { continue };
            jv::set(inst, "place", Value::Array(jv::arr(p.get("place")).to_vec()));
            if jv::truthy(p.get("hidden")) {
                jv::set(inst, "hidden", true.into());
                hidden += 1;
            } else {
                jv::del(inst, "hidden");
                shown += 1;
            }
            if colors {
                if let Some(c) = p.get("color").filter(|c| !c.is_null()) {
                    if inst.get("color") != Some(c) {
                        colored += 1;
                    }
                    jv::set(inst, "color", c.clone());
                } else {
                    if inst.get("color").is_some() {
                        colored += 1;
                    }
                    jv::del(inst, "color");
                }
            }
            np += 1;
        }
    }
    let joints_state = s.get("joints").and_then(Value::as_object).cloned().unwrap_or_default();
    if let Some(joints) = asm.get_mut("joints").and_then(Value::as_array_mut) {
        for j in joints.iter_mut() {
            let Some(v) = joints_state.get(jv::s(j, "id")).and_then(Value::as_object) else { continue };
            for (k, x) in v {
                jv::set(j, k, x.clone());
            }
            nj += 1;
        }
    }
    Ok(jv::obj(vec![
        ("parts", jv::unum(np)),
        ("joints", jv::unum(nj)),
        ("shown", jv::unum(shown)),
        ("hidden", jv::unum(hidden)),
        ("colored", jv::unum(colored)),
    ]))
}

/// `stateMatches(asm, id)`: places / hidden / colours (when the state keeps them) / joint values match the assembly.
pub fn state_matches(asm: &Value, id: &str) -> bool {
    let Some(i) = find_index(asm, id) else { return false };
    let s = jv::arr(asm.get("states")).get(i).cloned().unwrap_or(Value::Null);
    let colors = matches!(s.get("colors"), Some(Value::Bool(true)));
    let parts = s.get("parts").and_then(Value::as_object).cloned().unwrap_or_default();
    for inst in jv::arr(asm.get("instances")) {
        let Some(p) = parts.get(jv::s(inst, "id")) else { continue };
        let a: Vec<f64> = jv::arr(p.get("place")).iter().filter_map(Value::as_f64).collect();
        let b: Vec<f64> = jv::arr(inst.get("place")).iter().filter_map(Value::as_f64).collect();
        if !same_place(&a, &b) || jv::truthy(p.get("hidden")) != jv::truthy(inst.get("hidden")) {
            return false;
        }
        if colors {
            let pc = p.get("color").and_then(Value::as_str).unwrap_or("").to_lowercase();
            let ic = inst.get("color").and_then(Value::as_str).unwrap_or("").to_lowercase();
            if pc != ic {
                return false;
            }
        }
    }
    let joints_state = s.get("joints").and_then(Value::as_object).cloned().unwrap_or_default();
    for j in jv::arr(asm.get("joints")) {
        let Some(v) = joints_state.get(jv::s(j, "id")).and_then(Value::as_object) else { continue };
        for (k, x) in v {
            let Some(xn) = jv::as_num(Some(x)) else { return false };
            match jv::as_num(j.get(k)) {
                Some(jn) if (jn - xn).abs() <= 1e-9 * js::max(1.0, xn.abs()) => {}
                _ => return false,
            }
        }
    }
    true
}

/// `dropInstanceFromStates(asm, id)`: after an instance goes, its entry in every state goes too.
pub fn drop_instance_from_states(asm: &mut Value, id: &str) {
    if let Some(arr) = asm.get_mut("states").and_then(Value::as_array_mut) {
        for s in arr {
            if let Some(parts) = s.get_mut("parts").and_then(Value::as_object_mut) {
                parts.remove(id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn states_read_with_the_js_rules() {
        let insts: HashSet<String> = ["i1", "i2"].iter().map(|s| s.to_string()).collect();
        let joints: HashSet<String> = ["j1"].iter().map(|s| s.to_string()).collect();
        let mut n = 0usize;
        let mut take = |_id: Option<&Value>, prefix: char| -> Result<String, String> {
            n += 1;
            Ok(format!("{prefix}{n}"))
        };
        let raw = json!([
            {"id":"q1","name":"Home","colors":true,
             "parts":{"i1":{"place":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],"hidden":true,"color":"#AABBCC"},"i2":{"place":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],"color":"#00ff00"},"gone":{"place":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]}},
             "joints":{"j1":{"angle":30,"dx":2,"nope":5},"j2":{"angle":3}}},
            {"id":"q2","name":"home","parts":{"i1":{"place":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],"color":"#00ff00"}}}
        ]);
        let got = read_states(Some(&raw), &insts, &joints, &mut take).unwrap_or_default();
        assert_eq!(got[0].get("id").and_then(Value::as_str), Some("q1"));
        assert_eq!(got[0].get("name").and_then(Value::as_str), Some("Home"));
        assert_eq!(got[0].get("colors"), Some(&Value::Bool(true)));
        assert_eq!(got[0].get("parts").and_then(|p| p.get("i1")).and_then(|p| p.get("hidden")), Some(&Value::Bool(true)));
        assert_eq!(got[0].get("parts").and_then(|p| p.get("i1")).and_then(|p| p.get("color")).and_then(Value::as_str), Some("#AABBCC"));
        assert!(got[0].get("parts").and_then(|p| p.get("gone")).is_none());
        assert_eq!(got[0].get("joints").and_then(|j| j.get("j1")), Some(&json!({"angle":30.0,"dx":2.0})));
        assert!(got[0].get("joints").and_then(|j| j.get("j2")).is_none());
        // a duplicate name gets the id after 50 characters; colors off drops a copy's colour
        assert_eq!(got[1].get("name").and_then(Value::as_str), Some("home (q2)"));
        assert!(got[1].get("parts").and_then(|p| p.get("i1")).and_then(|p| p.get("color")).is_none());
        assert!(got[1].get("colors").is_none());
        assert_eq!(read_states(None, &insts, &joints, &mut take).unwrap_or_default(), Vec::<Value>::new());
        assert!(read_states(Some(&json!([{"id":"q1","parts":[]}])), &insts, &joints, &mut take).is_err());
        assert!(read_states(Some(&json!([{"id":"q1","parts":{"i1":{"place":[1,2]}}}])), &insts, &joints, &mut take).is_err());
    }

    #[test]
    fn states_capture_apply_update_and_match_like_the_js() {
        let mut asm = serde_json::json!({
            "seq": 5,
            "states": [],
            "parts": {"p1":{"name":"a","part":{}}},
            "instances":[
                {"id":"i1","part":"p1","name":"a","place":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1],"color":"#00ff00"},
                {"id":"i2","part":"p1","name":"b","place":[1,0,0,0,0,1,0,0,0,0,1,0,2,0,0,1],"hidden":true}
            ],
            "joints":[{"id":"j1","type":"revolute","a":{"inst":"i1","plane":{}},"b":{"inst":"i2","plane":{}},"angle":30}]
        });
        let s = capture_state(&mut asm, "Home", true).unwrap_or(Value::Null);
        assert_eq!(jv::s(&s, "id"), "q5");
        assert_eq!(jv::s(&s, "name"), "Home");
        assert!(jv::truthy(s.get("colors")));
        assert_eq!(s.get("parts").and_then(|p| p.get("i1")).and_then(|p| p.get("color")).and_then(Value::as_str), Some("#00ff00"));
        assert!(capture_state(&mut asm, "home", true).is_err());
        let s2 = capture_state(&mut asm, "", true).unwrap_or(Value::Null);
        assert_eq!(jv::s(&s2, "id"), "q6");
        assert!(!jv::s(&s2, "name").is_empty());
        assert!(keeps_colors(&asm, "q5"));
        // change the assembly: apply returns the counts and matches stops
        jv::set(
            &mut asm.get_mut("instances").and_then(Value::as_array_mut).and_then(|a| a.get_mut(0)).unwrap_or(&mut Value::Null),
            "x",
            1.into(),
        );
        let _ = state_matches(&asm, "q5");
        // apply "q5" after moving i1: places restored, i2 hidden, colour restored
        if let Some(inst) = asm.get_mut("instances").and_then(Value::as_array_mut).and_then(|a| a.get_mut(0)) {
            jv::set(inst, "place", serde_json::json!([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 9, 9, 9, 1]));
            jv::del(inst, "color");
            jv::del(inst, "hidden");
        }
        if let Some(j) = asm.get_mut("joints").and_then(Value::as_array_mut).and_then(|a| a.get_mut(0)) {
            jv::set(j, "angle", 0.into());
        }
        assert!(!state_matches(&asm, "q5"));
        let out = apply_state(&mut asm, "q5").unwrap_or(Value::Null);
        assert_eq!(out, serde_json::json!({"parts":2,"joints":1,"shown":1,"hidden":1,"colored":1}));
        assert!(state_matches(&asm, "q5"));
        // update keeps the state's colour choice; rename / keep colors / delete / drop behave
        if let Some(inst) = asm.get_mut("instances").and_then(Value::as_array_mut).and_then(|a| a.get_mut(0)) {
            jv::set(inst, "color", serde_json::json!("#ff0000"));
        }
        let up = update_state(&mut asm, "q5").unwrap_or(Value::Null);
        assert_eq!(up.get("parts").and_then(|p| p.get("i1")).and_then(|p| p.get("color")).and_then(Value::as_str), Some("#ff0000"));
        assert!(rename_state(&mut asm, "q5", "Home2").is_ok());
        assert!(rename_state(&mut asm, "q5", "").is_err());
        let off = set_keep_colors(&mut asm, "q5", false).unwrap_or(Value::Null);
        assert!(off.get("colors").is_none() && off.get("parts").and_then(|p| p.get("i1")).and_then(|p| p.get("color")).is_none());
        drop_instance_from_states(&mut asm, "i1");
        assert!(jv::arr(asm.get("states")).get(0).and_then(|s| s.get("parts")).and_then(|p| p.get("i1")).is_none());
        assert!(delete_state(&mut asm, "q5").is_ok());
        assert!(delete_state(&mut asm, "q5").is_err());
    }
}
