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
}
