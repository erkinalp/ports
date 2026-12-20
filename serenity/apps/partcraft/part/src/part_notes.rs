//! part-notes.js — numbered notes pinned to a part or placed parts of an assembly (0.13 MW.65; DOM-free).
//! Ported so far: the limits, `cleanOn(on)`, `cleanNotes(raw)` and `cleanAsmNotes(raw)` (a note's `on` carrying `inst`),
//! with `topo_refs::clean_ref` for the face / edge / point references. The editing helpers (`addNote`, `editNote`,
//! `addReply`, `removeNote`, `renumber`, `counts`, `filtered`) are still open.

use crate::js;
use crate::jv;
use crate::topo_refs;
use serde_json::Value;
use std::collections::HashSet;

pub const MAX_TEXT: usize = 2000;
pub const MAX_NOTES: usize = 2000;
pub const MAX_REPLIES: usize = 20;
pub const KINDS: [&str; 4] = ["face", "edge", "point", "sketch"];

fn pt3(p: Option<&Value>) -> bool {
    p.and_then(Value::as_array)
        .is_some_and(|a| a.len() == 3 && a.iter().all(|x| x.as_f64().is_some_and(|n| n.is_finite() && n.abs() <= 1e7)))
}

fn r6(v: f64) -> f64 {
    let x = js::round(v * 1e6) / 1e6;
    if x == 0.0 { 0.0 } else { x }
}

fn clean1(v: Option<&Value>, n: usize) -> String {
    let s = js::str_of(v);
    let clean: String = s.chars().map(|c| if c <= '\u{8}' || ('\u{b}'..='\u{1f}').contains(&c) { ' ' } else { c }).collect();
    js::slice16(&clean, n)
}

fn iso_day(v: Option<&Value>) -> String {
    let s = js::str_of(v);
    let b = s.as_bytes();
    let ok = b.len() == 10 && b[4] == b'-' && b[7] == b'-' && b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if ok { s } else { String::new() }
}

fn iso_time(v: Option<&Value>) -> String {
    let s = js::str_of(v);
    let b = s.as_bytes();
    let d_ok =
        b.len() >= 10 && b[4] == b'-' && b[7] == b'-' && b[..10].iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    if !d_ok {
        return String::new();
    }
    if b.len() == 10 {
        return s;
    }
    let mut i = 10usize;
    let digits = |i: usize, n: usize| -> bool { b.len() >= i + n && b[i..i + n].iter().all(u8::is_ascii_digit) };
    if b.get(i) != Some(&b'T') {
        return String::new();
    }
    i += 1;
    if !digits(i, 2) {
        return String::new();
    }
    i += 2;
    if b.get(i) != Some(&b':') {
        return String::new();
    }
    i += 1;
    if !digits(i, 2) {
        return String::new();
    }
    i += 2;
    if b.get(i) == Some(&b':') {
        i += 1;
        if !digits(i, 2) {
            return String::new();
        }
        i += 2;
        if b.get(i) == Some(&b'.') {
            i += 1;
            let mut k = 0usize;
            while i + k < b.len() && b[i + k].is_ascii_digit() && k < 3 {
                k += 1;
            }
            if k == 0 || (i + k < b.len() && b[i + k].is_ascii_digit()) {
                return String::new();
            }
            i += k;
        }
    }
    if b.get(i) == Some(&b'Z') && i + 1 == b.len() { s } else { String::new() }
}

fn clean_replies(raw: Option<&Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let Some(arr) = raw.and_then(Value::as_array) else { return out };
    for r in arr {
        if out.len() >= MAX_REPLIES {
            break;
        }
        if !r.is_object() {
            continue;
        }
        let Some(text) = r.get("text").and_then(Value::as_str) else { continue };
        let cleaned = clean1(Some(&Value::String(text.to_string())), MAX_TEXT);
        let text = js::trim(&cleaned).to_string();
        if text.is_empty() {
            continue;
        }
        out.push(jv::obj(vec![("text", text.into()), ("by", clean1(r.get("by"), 60).into()), ("date", iso_time(r.get("date")).into())]));
    }
    out
}

fn sketch_feature_ok(s: &str) -> bool {
    s.len() >= 2 && s.starts_with('f') && s[1..].bytes().all(|c| c.is_ascii_digit())
}

fn item_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 40 && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

/// `cleanOn(on)`: the `on` of an untrusted note → clean, or null.
pub fn clean_on(on: Option<&Value>) -> Value {
    let Some(on) = on.filter(|o| o.is_object()) else { return Value::Null };
    let Some(kind) = on.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k)) else { return Value::Null };
    let Some(rf) = on.get("ref").filter(|r| r.is_object() || r.is_array()) else { return Value::Null };
    if kind == "sketch" {
        let Some(feature) = rf.get("feature").and_then(Value::as_str).filter(|f| sketch_feature_ok(f)) else { return Value::Null };
        let mut refo = jv::obj(vec![("feature", feature.into())]);
        if let Some(item) = rf.get("item").and_then(Value::as_str).filter(|s| item_ok(s)) {
            jv::set(&mut refo, "item", item.into());
        }
        let mut out = jv::obj(vec![("kind", "sketch".into()), ("ref", refo)]);
        if let Some(inst) = on.get("inst").and_then(Value::as_str) {
            jv::set(&mut out, "inst", js::slice16(inst, 40).into());
        }
        return out;
    }
    let ref_kind = match kind {
        "face" => "face",
        "edge" => "edge",
        _ => "vertex",
    };
    let cleaned = topo_refs::clean_ref(ref_kind, Some(rf));
    if cleaned.is_null() {
        return Value::Null;
    }
    let mut out = jv::obj(vec![("kind", kind.into()), ("ref", cleaned)]);
    if let Some(inst) = on.get("inst").and_then(Value::as_str) {
        jv::set(&mut out, "inst", js::slice16(inst, 40).into());
    }
    out
}

fn id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b.len() <= 24 && b.iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
}

fn num_key(n: f64) -> String {
    js::string_of(Some(&jv::num(n)))
}

/// `cleanNotes(raw)`: a file's `notes` → the clean list (a broken note is dropped; renumbered only when numbers clash).
pub fn clean_notes(raw: Option<&Value>) -> Vec<Value> {
    let Some(arr) = raw.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    let mut ids: HashSet<String> = HashSet::new();
    let mut ns: HashSet<String> = HashSet::new();
    for r in arr {
        if out.len() >= MAX_NOTES {
            break;
        }
        if !r.is_object() || r.get("text").and_then(Value::as_str).is_none() {
            continue;
        }
        let on = clean_on(r.get("on"));
        if on.is_null() || !pt3(r.get("at")) {
            continue;
        }
        let id = r.get("id").and_then(Value::as_str).filter(|s| id_ok(s) && !ids.contains(*s)).map(str::to_string);
        let n_val =
            r.get("n").and_then(Value::as_f64).filter(|x| x.is_finite() && x.fract() == 0.0 && *x > 0.0 && !ns.contains(&num_key(*x)));
        let n = n_val.map_or(Value::Null, |_| r.get("n").cloned().unwrap_or(Value::Null));
        let replies = clean_replies(r.get("replies"));
        let at: Vec<Value> = jv::arr(r.get("at")).iter().map(|x| jv::num(r6(jv::as_num(Some(x)).unwrap_or(f64::NAN)))).collect();
        let mut o = jv::obj(vec![
            ("id", id.clone().map_or(Value::Null, Into::into)),
            ("n", n),
            ("text", clean1(r.get("text"), MAX_TEXT).into()),
            ("on", on),
            ("at", Value::Array(at)),
            ("by", clean1(r.get("by"), 60).into()),
            ("date", iso_day(r.get("date")).into()),
            ("done", jv::truthy(r.get("done")).into()),
            ("lost", jv::truthy(r.get("lost")).into()),
        ]);
        if matches!(r.get("ai"), Some(Value::Bool(true))) {
            jv::set(&mut o, "ai", true.into());
        }
        if !replies.is_empty() {
            jv::set(&mut o, "replies", Value::Array(replies));
        }
        out.push(o);
        if let Some(id) = &id {
            ids.insert(id.clone());
        }
        if let Some(n) = n_val {
            ns.insert(num_key(n));
        }
    }
    let mut seq = 1usize;
    for o in out.iter_mut() {
        if o.get("id").is_some_and(Value::is_null) {
            while ids.contains(&format!("n{seq}")) {
                seq += 1;
            }
            let id = format!("n{seq}");
            jv::set(o, "id", id.clone().into());
            ids.insert(id);
        }
    }
    let mut m = 1usize;
    for o in out.iter_mut() {
        if o.get("n").is_some_and(Value::is_null) {
            while ns.contains(&num_key(m as f64)) {
                m += 1;
            }
            jv::set(o, "n", jv::unum(m));
            ns.insert(num_key(m as f64));
        }
    }
    out
}

/// `cleanAsmNotes(raw)`: notes whose `on` names a placed instance.
pub fn clean_asm_notes(raw: Option<&Value>) -> Vec<Value> {
    clean_notes(raw).into_iter().filter(|n| n.get("on").and_then(|o| o.get("inst")).is_some_and(|v| jv::truthy(Some(v)))).collect()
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
    fn merge(base: Value, extra: Value) -> Value {
        let mut m = base.as_object().unwrap().clone();
        if let Some(e) = extra.as_object() {
            for (k, v) in e {
                m.insert(k.clone(), v.clone());
            }
        }
        Value::Object(m)
    }
    fn note(extra: Value) -> Value {
        merge(
            json!({"id": "n1", "n": 1, "text": "hello", "on": {"kind": "face", "ref": {"name": "f1.side", "at": [0, 0, 0]}},
                "at": [1, 2, 3], "by": "me", "date": "2026-12-07"}),
            extra,
        )
    }

    #[test]
    fn notes_match_the_js_under_node() {
        // the hashes of `node tests/asm_notes_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let consts = jv::obj(vec![
            ("MAX_TEXT", jv::unum(MAX_TEXT)),
            ("MAX_NOTES", jv::unum(MAX_NOTES)),
            ("MAX_REPLIES", jv::unum(MAX_REPLIES)),
            ("KINDS", Value::Array(KINDS.iter().map(|s| (*s).into()).collect())),
        ]);
        check("consts", &consts, "de687b310537151f");
        let cr = |kind: &str, raw: Value| topo_refs::clean_ref(kind, Some(&raw));
        let clean_ref = Value::Array(vec![
            cr("face", json!({"name": "f1.side", "at": [1, 2, 3]})),
            cr("face", json!({"kind": "face", "name": "f1.side", "at": [1.12345678, 2, 3]})),
            cr("face", json!({"kind": "edge", "name": "f1.side", "at": [1, 2, 3]})),
            cr("face", json!({"name": "f1.side"})),
            cr("face", json!({"name": "bad name", "at": [1, 2, 3]})),
            cr("face", json!({"name": "f1.side", "at": [1, 2, 1e8]})),
            cr("edge", json!({"name": "a|b", "faces": ["b", "a"], "at": [0, 1, 2]})),
            cr("edge", json!({"kind": "edge", "name": "a|b", "faces": ["a", "b"], "at": [0, 1, 2]})),
            cr("edge", json!({"name": "a|c", "faces": ["a", "b"], "at": [0, 1, 2]})),
            cr("edge", json!({"name": "a", "faces": ["a"], "at": [0, 1, 2]})),
            cr("vertex", json!({"kind": "vertex", "name": "a|b|c", "at": [1, 2, 3]})),
            cr("vertex", json!({"name": "a|b", "at": [1, 2, 3]})),
            topo_refs::clean_ref("vertex", Some(&json!([]))),
            topo_refs::clean_ref("vertex", Some(&Value::Null)),
            topo_refs::clean_ref("bad", Some(&json!({"name": "a", "at": [1, 2, 3]}))),
            cr("face", json!({"name": "x".repeat(401), "at": [1, 2, 3]})),
            cr("face", json!({"name": "f1.end@~f2#3:l4", "at": [-0.0000001, 0, 0]})),
        ]);
        check("cleanRef", &clean_ref, "37b8b6e48a2c2972");

        let co = |v: Value| clean_on(Some(&v));
        let on = Value::Array(vec![
            clean_on(None),
            co(json!([])),
            co(json!("x")),
            co(json!({"kind": "bad", "ref": {"name": "a", "at": [1, 2, 3]}})),
            co(json!({"kind": "face"})),
            co(json!({"kind": "face", "ref": "x"})),
            co(json!({"kind": "face", "ref": []})),
            co(json!({"kind": "face", "ref": {"name": "f1.side", "at": [1, 2, 3]}, "inst": "i2"})),
            co(json!({"kind": "face", "ref": {"name": "f1.side", "at": [1, 2, 3]}, "inst": 5})),
            co(json!({"kind": "face", "ref": {"name": "f1.side", "at": [1, 2, 3]}, "inst": ""})),
            co(json!({"kind": "face", "ref": {"name": "f1.side", "at": [1, 2, 3]}, "inst": "x".repeat(50)})),
            co(json!({"kind": "edge", "ref": {"name": "a|b", "faces": ["b", "a"], "at": [1, 2, 3]}})),
            co(json!({"kind": "edge", "ref": {"name": "a|b", "faces": ["a", "b"], "at": [1, 2, 3]}, "inst": "i1"})),
            co(json!({"kind": "edge", "ref": {"name": "bad", "faces": ["a", "b"], "at": [1, 2, 3]}})),
            co(json!({"kind": "point", "ref": {"kind": "vertex", "name": "a|b", "at": [1, 2, 3]}})),
            co(json!({"kind": "point", "ref": {"name": "a|b", "at": [1, 2, 3]}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f12"}})),
            co(json!({"kind": "sketch", "ref": {"feature": "x1"}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f", "item": "e1"}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f12", "item": "e-1.a_b"}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f12", "item": "bad item"}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f12", "item": "x".repeat(41)}})),
            co(json!({"kind": "sketch", "ref": {"feature": "f12"}, "inst": "i9"})),
        ]);
        check("on", &on, "dbabb43c6901ae1c");

        let cn = |raw: Option<&Value>| Value::Array(clean_notes(raw));
        let notes = Value::Array(vec![
            cn(None),
            cn(Some(&json!({}))),
            cn(Some(&json!([]))),
            cn(Some(&json!([
                note(json!({})),
                note(
                    json!({"id": "n2", "n": 2, "text": "a\u{1}b\u{b}c\td\ne", "done": 1, "lost": "x", "ai": true, "at": [1.23456789, -0.0000001, 3], "by": "m\u{0}e", "date": "bad"})
                )
            ]))),
            cn(Some(&json!([
                note(json!({"id": "bad id!", "n": 0})),
                note(json!({"id": "n1", "n": 1})),
                note(json!({"id": "x".repeat(25), "n": 1.5})),
                note(json!({"id": "n1", "n": 2}))
            ]))),
            cn(Some(&json!([
                note(json!({"id": null, "n": null})),
                note(json!({"id": "n2", "n": 2})),
                note(json!({"id": null, "n": null})),
                note(json!({"id": "n4", "n": 2})),
                note(json!({"id": "n4", "n": null}))
            ]))),
            cn(Some(&json!([
                note(json!({"on": null})),
                note(json!({"text": 5})),
                note(json!({"at": [1, 2]})),
                null,
                "x",
                note(json!({"on": {"kind": "sketch", "ref": {"feature": "f5", "item": "e2"}}, "inst": "i3"}))
            ]))),
            cn(Some(&json!([note(
                json!({"replies": [{"text": "r1", "by": "a", "date": "2026-12-07T14:03:00Z"}, {"text": "", "by": "b"}, {"text": 5}, null, {"text": "r\u{2}2", "date": "bad"}]})
            )]))),
            cn(Some(&json!([note(json!({"replies": (0..25).map(|i| json!({"text": format!("r{i}")})).collect::<Vec<_>>()}))]))),
            cn(Some(&json!([
                note(json!({"ai": 1, "id": "_a-b", "n": 7, "done": 0, "lost": 0})),
                note(json!({"id": "-", "n": 3, "text": ""}))
            ]))),
        ]);
        check("notes", &notes, "6876beb239332f24");
        let asm_notes = Value::Array(clean_asm_notes(Some(&json!([
            note(json!({})),
            note(json!({"id": "n2", "n": 2, "on": {"kind": "face", "ref": {"name": "f1.side", "at": [0, 0, 0]}, "inst": "i1"}})),
            note(json!({"id": "n3", "n": 3, "on": {"kind": "sketch", "ref": {"feature": "f2"}, "inst": ""}})),
            note(json!({"id": "n4", "n": 4, "on": {"kind": "sketch", "ref": {"feature": "f2"}, "inst": "i2"}}))
        ]))));
        check("asmNotes", &asm_notes, "2ccf42a360df1d6f");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
