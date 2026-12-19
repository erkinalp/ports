//! asm-contact-read.js — the assembly contact study as data (0.8 SU.891): read from a file (untrusted), made new, pairs
//! added and removed. `asm.contactStudy = { steps 1–100, Et MPa | null, tol, pairs: [{ id, type, a, b, factor }] }`;
//! a FaceRef is `{ name, at }`. DOM-free; no imports.

use crate::js;
use crate::jv;
use serde_json::Value;

/// `nlstudy.js` `PENALTY_DEFAULT`.
pub const PENALTY_DEFAULT: f64 = 20.0;
pub const MAX_PAIRS: usize = 40;
pub const MAX_FACES: usize = 200;

/// `newContact()`: `{ steps: 10, Et: null, tol: 1e-6, pairs: [] }`.
pub fn new_contact() -> Value {
    jv::obj(vec![("steps", 10.into()), ("Et", Value::Null), ("tol", jv::num(1e-6)), ("pairs", Value::Array(Vec::new()))])
}

fn nrm(v: Option<f64>, lo: f64, hi: f64, d: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite() && *x >= lo && *x <= hi).or(d)
}

fn face_name_ok(s: &str) -> bool {
    js::len16(s) <= 600
        && s.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-' | '+' | ' ' | '(' | ')' | '/' | '[' | ']' | '#' | ',' | '@')
        })
}

fn face_list(raw: Option<&Value>) -> Vec<Value> {
    let raw = raw.and_then(Value::as_array);
    let mut out = Vec::new();
    for f in raw.into_iter().flatten().take(MAX_FACES) {
        let Some(name) = f.get("name").and_then(Value::as_str) else { continue };
        if !face_name_ok(name) {
            continue;
        }
        let Some(at) = f.get("at").and_then(Value::as_array).filter(|a| a.len() == 3) else { continue };
        if !at.iter().all(|c| c.as_f64().is_some_and(|x| x.is_finite() && x.abs() <= 1e7)) {
            continue;
        }
        out.push(jv::obj(vec![("name", name.into()), ("at", Value::Array(at.clone()))]));
    }
    out
}

fn valid_id(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('p') else { return false };
    (1..=4).contains(&rest.len()) && rest.chars().all(|c| c.is_ascii_digit())
}

/// `readContact(raw, instIds)`: the study from a file, or none when absent or empty of pairs naming this assembly's parts.
pub fn read_contact(raw: Option<&Value>, inst_ids: &[String]) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    let mut seen: Vec<String> = Vec::new();
    let mut pairs: Vec<Value> = Vec::new();
    for p in jv::arr(raw.get("pairs")).iter().take(MAX_PAIRS) {
        let a_inst = jv::s(p.get("a").unwrap_or(&Value::Null), "inst").to_string();
        let b_inst = jv::s(p.get("b").unwrap_or(&Value::Null), "inst").to_string();
        if !inst_ids.contains(&a_inst) || !inst_ids.contains(&b_inst) {
            continue;
        }
        let id = match p.get("id").and_then(Value::as_str) {
            Some(id) if valid_id(id) && !seen.contains(&id.to_string()) => id.to_string(),
            _ => format!("p{}", pairs.len() + 1 + seen.len()),
        };
        if !seen.contains(&id) {
            seen.push(id.clone());
        }
        let ty = if p.get("type").and_then(Value::as_str) == Some("bonded") { "bonded" } else { "frictionless" };
        let fa = face_list(p.get("a").and_then(|a| a.get("faces")));
        let fb = face_list(p.get("b").and_then(|b| b.get("faces")));
        let factor = nrm(p.get("factor").and_then(Value::as_f64), 1.0, 1e4, Some(PENALTY_DEFAULT)).unwrap_or(PENALTY_DEFAULT);
        pairs.push(jv::obj(vec![
            ("id", id.into()),
            ("type", ty.into()),
            ("a", jv::obj(vec![("inst", a_inst.into()), ("faces", Value::Array(fa))])),
            ("b", jv::obj(vec![("inst", b_inst.into()), ("faces", Value::Array(fb))])),
            ("factor", jv::num(factor)),
        ]));
    }
    if pairs.is_empty() {
        return None;
    }
    let steps = js::round(nrm(raw.get("steps").and_then(Value::as_f64), 1.0, 100.0, Some(10.0)).unwrap_or(10.0));
    let et = match raw.get("Et") {
        None | Some(Value::Null) => Value::Null,
        Some(v) => match nrm(v.as_f64(), 0.0, 1e7, None) {
            Some(x) => jv::num(x),
            None => Value::Null,
        },
    };
    let tol = nrm(raw.get("tol").and_then(Value::as_f64), 1e-10, 1e-2, Some(1e-6)).unwrap_or(1e-6);
    Some(jv::obj(vec![("steps", jv::num(steps)), ("Et", et), ("tol", jv::num(tol)), ("pairs", Value::Array(pairs))]))
}

/// `addPair(c, type)`: a new pair with no instances or faces.
pub fn add_pair(c: &mut Value, ty: &str) -> Value {
    let pairs = jv::arr(c.get("pairs")).to_vec();
    let mut n = 0usize;
    for p in &pairs {
        let rest = jv::s(p, "id").strip_prefix('p').unwrap_or("");
        if let Ok(v) = rest.parse::<usize>() {
            n = n.max(v);
        }
    }
    let p = jv::obj(vec![
        ("id", format!("p{}", n + 1).into()),
        ("type", ty.into()),
        ("a", jv::obj(vec![("inst", Value::Null), ("faces", Value::Array(Vec::new()))])),
        ("b", jv::obj(vec![("inst", Value::Null), ("faces", Value::Array(Vec::new()))])),
        ("factor", jv::num(PENALTY_DEFAULT)),
    ]);
    let mut all = pairs;
    all.push(p.clone());
    jv::set(c, "pairs", Value::Array(all));
    p
}

/// `removePair(c, id)`.
pub fn remove_pair(c: &mut Value, id: &str) {
    let out: Vec<Value> = jv::arr(c.get("pairs")).iter().filter(|p| jv::s(p, "id") != id).cloned().collect();
    jv::set(c, "pairs", Value::Array(out));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn contact_studies_read_and_edit_like_the_js() {
        assert_eq!(new_contact(), json!({"steps":10,"Et":null,"tol":0.000001,"pairs":[]}));
        let mut c = new_contact();
        let p = add_pair(&mut c, "bonded");
        assert_eq!(p, json!({"id":"p1","type":"bonded","a":{"inst":null,"faces":[]},"b":{"inst":null,"faces":[]},"factor":20.0}));
        add_pair(&mut c, "frictionless");
        assert_eq!(jv::arr(c.get("pairs")).iter().map(|p| jv::s(p, "id")).collect::<Vec<_>>(), ["p1", "p2"]);
        remove_pair(&mut c, "p1");
        assert_eq!(jv::arr(c.get("pairs")).iter().map(|p| jv::s(p, "id")).collect::<Vec<_>>(), ["p2"]);
        let ids: Vec<String> = ["i1", "i2", "i3"].iter().map(|s| s.to_string()).collect();
        let raw = json!({"steps":12.6,"Et":null,"tol":0.1,"factor":5,"pairs":[
            {"id":"p1","type":"bonded","a":{"inst":"i1","faces":[{"name":"Face","at":[1,2,3]},{"name":"bad name!","at":[0,0,0]},{"name":"","at":[0,0,0,0]}]},"b":{"inst":"i2","faces":[{"name":"f2","at":null}]},"factor":5.0},
            {"id":"p2","a":{"inst":"i1","faces":[]},"b":{"inst":"i3","faces":[]}},
            {"id":"p1","a":{"inst":"i1","faces":[]},"b":{"inst":"i2","faces":[]}},
            {"id":"p99","a":{"inst":"i9","faces":[]},"b":{"inst":"i2","faces":[]}},
            {"id":"x","a":{"inst":"i1","faces":[]},"b":{"inst":"i2","faces":[]},"factor":100000}]});
        let got = read_contact(Some(&raw), &ids).unwrap_or(Value::Null);
        assert_eq!(
            got,
            json!({"steps":13.0,"Et":null,"tol":0.000001,"pairs":[
                {"id":"p1","type":"bonded","a":{"inst":"i1","faces":[{"name":"Face","at":[1,2,3]}]},"b":{"inst":"i2","faces":[]},"factor":5.0},
                {"id":"p2","type":"frictionless","a":{"inst":"i1","faces":[]},"b":{"inst":"i3","faces":[]},"factor":20.0},
                {"id":"p5","type":"frictionless","a":{"inst":"i1","faces":[]},"b":{"inst":"i2","faces":[]},"factor":20.0},
                {"id":"p7","type":"frictionless","a":{"inst":"i1","faces":[]},"b":{"inst":"i2","faces":[]},"factor":20.0}]})
        );
        assert_eq!(read_contact(Some(&json!({"pairs":[]})), &ids), None);
        let got = read_contact(Some(&json!({"pairs":[{"a":{"inst":"i1"},"b":{"inst":"i2"}}]})), &ids).unwrap_or(Value::Null);
        assert_eq!(got.get("pairs").and_then(|p| p.get(0)).and_then(|p| p.get("id")).and_then(Value::as_str), Some("p1"));
    }
}
