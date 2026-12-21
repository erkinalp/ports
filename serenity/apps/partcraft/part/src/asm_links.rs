//! asm-links-read.js — the saved form of a part's link to its file (0.14 MW.359; untrusted input):
//! `asm.parts[pid].link = { file, hash, at, size, local }` — the name, the 16 hex digit file hash, when it was read,
//! the file's bytes then, and the local copy's hash (different = edited in the assembly).
//! `asm-links.js` core: `fileHash`, `linkOf`, `isEdited`, `stateOf`, `listLinks`, `touchLink`, `breakLink`, `seenOf`
//! (and the stamp). The replace / relink / link-instance plans wait on `asm-replace.js`.

use crate::js;
use crate::jv;
use serde_json::Value;

fn hex16(s: &str) -> bool {
    s.len() == 16 && s.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

/// `readLink(raw)`: the cleaned link, or none.
pub fn read_link(raw: Option<&Value>) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    let file = raw.get("file").and_then(Value::as_str)?;
    if file.trim().is_empty() {
        return None;
    }
    let hash = raw.get("hash").and_then(Value::as_str)?;
    if !hex16(hash) {
        return None;
    }
    let mut out = jv::obj(vec![("file", js::slice16(file.trim(), 300).into()), ("hash", hash.into())]);
    if let Some(at) = raw.get("at").and_then(Value::as_str).filter(|a| js::len16(a) <= 40) {
        jv::set(&mut out, "at", at.into());
    }
    if let Some(size) = raw.get("size").and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0) {
        jv::set(&mut out, "size", jv::num(size.floor()));
    }
    if let Some(local) = raw.get("local").and_then(Value::as_str).filter(|l| hex16(l)) {
        jv::set(&mut out, "local", local.into());
    }
    Some(out)
}

/// `stateOf(entry, seen)`: seen is `{ hash }` | `{ missing: true }` | `{ denied: true }` | none (not asked yet).
pub fn state_of(entry: Option<&Value>, seen: Option<&Value>) -> &'static str {
    let Some(link) = entry.and_then(|e| e.get("link")) else { return "unchecked" };
    let Some(seen) = seen.filter(|s| s.is_object()) else { return "unchecked" };
    if jv::truthy(seen.get("denied")) {
        return "noaccess";
    }
    if jv::truthy(seen.get("missing")) {
        return "missing";
    }
    if seen.get("hash").and_then(Value::as_str) == link.get("hash").and_then(Value::as_str) { "current" } else { "changed" }
}

// ---------------------------------------------------------------- asm-links.js core

fn clean_part(part: &Value) -> Value {
    let text = jv::stringify(part);
    let parsed = jv::parse(&text).unwrap_or(Value::Null);
    let read = crate::part::read_part(&parsed).unwrap_or(Value::Null);
    let mut j = jv::parse(&crate::part::to_json(&read)).unwrap_or(Value::Null);
    jv::del(&mut j, "seq");
    jv::del(&mut j, "formatVersion");
    j
}

/// `fileHash(part)`: the part as a file would hold it (without its id counter), 16 hex digits.
pub fn file_hash(part: &Value) -> String {
    crate::asm_sub::hash_of(&clean_part(part))
}

/// `linkOf(asm, pid)`: the link record of a part entry, or null.
pub fn link_of(asm: &Value, pid: &str) -> Value {
    asm.get("parts").and_then(|p| p.get(pid)).and_then(|e| e.get("link")).filter(|l| jv::truthy(Some(l))).cloned().unwrap_or(Value::Null)
}

/// `isEdited(asm, pid)`: edited here since it was read.
pub fn is_edited(asm: &Value, pid: &str) -> bool {
    let Some(e) = asm.get("parts").and_then(|p| p.get(pid)) else { return false };
    let Some(link) = e.get("link") else { return false };
    let local = link.get("local");
    if !local.is_some_and(|v| jv::truthy(Some(v))) {
        return false;
    }
    let hash = file_hash(e.get("part").unwrap_or(&Value::Null));
    match local {
        Some(Value::String(s)) => hash != *s,
        _ => true,
    }
}

fn rank_state(s: &str) -> usize {
    match s {
        "current" => 0,
        "unchecked" => 1,
        "noaccess" => 2,
        "missing" => 3,
        _ => 4,
    }
}

/// `listLinks(asm, seen)`: one row for each linked file.
pub fn list_links(asm: &Value, seen: Option<&Value>) -> Vec<Value> {
    struct Row {
        file: Value,
        name: Value,
        pids: Vec<Value>,
        copies: f64,
        state: &'static str,
        edited: bool,
    }
    let mut rows: Vec<(String, Row)> = Vec::new();
    if let Some(parts) = asm.get("parts").and_then(Value::as_object) {
        for (pid, e) in parts {
            let link = match e.get("link").filter(|l| jv::truthy(Some(l))) {
                Some(l) => l,
                None => continue,
            };
            let file = link.get("file").cloned().unwrap_or(Value::Null);
            let key = js::str_of(Some(&file));
            let idx = match rows.iter().position(|(k, _)| *k == key) {
                Some(i) => i,
                None => {
                    rows.push((
                        key.clone(),
                        Row {
                            file: file.clone(),
                            name: e.get("name").cloned().unwrap_or(Value::Null),
                            pids: Vec::new(),
                            copies: 0.0,
                            state: "current",
                            edited: false,
                        },
                    ));
                    rows.len() - 1
                }
            };
            let copies =
                jv::arr(asm.get("instances")).iter().filter(|i| i.get("part").and_then(Value::as_str) == Some(pid.as_str())).count() as f64;
            let edited_now = is_edited(asm, pid);
            let seen_entry = seen.and_then(|m| m.get(&key));
            let s = state_of(Some(e), seen_entry.filter(|v| jv::truthy(Some(v))));
            let row = &mut rows[idx].1;
            row.pids.push(pid.clone().into());
            row.copies += copies;
            row.edited = row.edited || edited_now;
            if row.pids.len() == 1 || rank_state(s) > rank_state(row.state) {
                row.state = s;
            }
        }
    }
    rows.into_iter()
        .map(|(_, r)| {
            jv::obj(vec![
                ("file", r.file),
                ("name", r.name),
                ("pids", Value::Array(r.pids)),
                ("copies", jv::num(r.copies)),
                ("state", r.state.into()),
                ("edited", r.edited.into()),
            ])
        })
        .collect()
}

fn js_string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(x) => js::str_of(Some(x)),
    }
}

fn stamp(part: &Value, file: Option<&Value>, size: Option<&Value>, at: Option<&Value>) -> Value {
    let h = file_hash(part);
    let mut o = jv::obj(vec![("file", js::slice16(&js_string(file), 300).into()), ("hash", h.clone().into()), ("local", h.into())]);
    if at.is_some_and(|v| jv::truthy(Some(v))) {
        jv::set(&mut o, "at", js::slice16(&js_string(at), 40).into());
    }
    if let Some(sz) = size.and_then(Value::as_f64).filter(|x| x.is_finite()) {
        jv::set(&mut o, "size", jv::num(sz));
    }
    o
}

fn non_null(v: Option<&Value>) -> Option<&Value> {
    v.filter(|x| !x.is_null())
}

/// `touchLink(asm, pid, part, { file, size, at })`: the part is the file's already; the record is taken again.
pub fn touch_link(asm: &mut Value, pid: &str, part: &Value, file: Option<&Value>, size: Option<&Value>, at: Option<&Value>) {
    let Some(e) = asm.get("parts").and_then(|p| p.get(pid)) else { return };
    let old = e.get("link").cloned().unwrap_or(Value::Null);
    let f = non_null(file).or_else(|| non_null(old.get("file"))).cloned();
    let sv = non_null(size).or_else(|| non_null(old.get("size"))).cloned();
    let av = non_null(at).or_else(|| non_null(old.get("at"))).cloned();
    let link = stamp(part, f.as_ref(), sv.as_ref(), av.as_ref());
    if let Some(en) = asm.get_mut("parts").and_then(|p| p.get_mut(pid)) {
        jv::set(en, "link", link);
    }
}

/// `breakLink(asm, pid)`: keep the copy, drop the link record; false when there was none.
pub fn break_link(asm: &mut Value, pid: &str) -> bool {
    let has = asm.get("parts").and_then(|p| p.get(pid)).and_then(|e| e.get("link")).is_some_and(|l| jv::truthy(Some(l)));
    if !has {
        return false;
    }
    if let Some(en) = asm.get_mut("parts").and_then(|p| p.get_mut(pid)) {
        jv::del(en, "link");
    }
    true
}

/// `seenOf(text)`: what a file's text says about its part — `{ hash, part }` or `{ missing: true, bad: true }`.
pub fn seen_of(text: Option<&Value>) -> Value {
    let s = match text {
        Some(Value::String(x)) => x.clone(),
        Some(Value::Null) => "null".into(),
        None => "undefined".into(),
        other => js::str_of(other),
    };
    let parsed = match jv::parse(&s) {
        Some(v) => v,
        None => return jv::obj(vec![("missing", true.into()), ("bad", true.into())]),
    };
    match crate::part::read_part(&parsed) {
        Ok(part) => {
            let h = file_hash(&part);
            jv::obj(vec![("hash", h.into()), ("part", part)])
        }
        Err(_) => jv::obj(vec![("missing", true.into()), ("bad", true.into())]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn link_records_read_and_report_state_like_the_js() {
        assert_eq!(
            read_link(Some(
                &json!({"file":"  a.partcraft  ","hash":"0123456789abcdef","at":"2026-01-01","size":12.9,"local":"fedcba9876543210"})
            )),
            Some(json!({"file":"a.partcraft","hash":"0123456789abcdef","at":"2026-01-01","size":12.0,"local":"fedcba9876543210"}))
        );
        assert_eq!(read_link(Some(&json!({"file":"x","hash":"ABC"}))), None);
        assert_eq!(
            read_link(Some(&json!({"file":"x","hash":"0123456789abcdef","size":-1,"at":5}))),
            Some(json!({"file":"x","hash":"0123456789abcdef"}))
        );
        assert_eq!(read_link(Some(&json!({"file":" ","hash":"0123456789abcdef"}))), None);
        let e = json!({"link":{"hash":"0123456789abcdef"}});
        assert_eq!(state_of(Some(&e), None), "unchecked");
        assert_eq!(state_of(None, Some(&json!({"hash":"x"}))), "unchecked");
        assert_eq!(state_of(Some(&e), Some(&json!({"denied":true}))), "noaccess");
        assert_eq!(state_of(Some(&e), Some(&json!({"missing":true}))), "missing");
        assert_eq!(state_of(Some(&e), Some(&json!({"hash":"0123456789abcdef"}))), "current");
        assert_eq!(state_of(Some(&e), Some(&json!({"hash":"ffffffffffffffff"}))), "changed");
    }
    #[test]
    fn link_core_matches_the_js_under_node() {
        // the hashes of `node tests/asm_links_oracle.mjs <js-apps>/partcraft/app`
        let mut bad: Vec<String> = Vec::new();
        let fnv = |s: &str| -> String {
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in s.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x100_0000_01b3);
            }
            format!("{h:016x}")
        };
        let mut check = |name: &str, v: &Value, want: &str| {
            let got = fnv(&jv::stringify(v));
            if got != want {
                bad.push(format!("{name}: {got} != {want}"));
            }
        };
        let part1 = crate::part::new_part("P1");
        let part2 = crate::part::new_part("P2");
        let part3 = crate::part::new_part("P1");
        let h1 = file_hash(&part1);
        let h2 = file_hash(&part2);
        let h3 = file_hash(&part3);
        check(
            "hashes",
            &Value::Array(vec![
                h1.clone().into(),
                h2.clone().into(),
                h3.clone().into(),
                (h1.len() == 16 && h1.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())).into(),
            ]),
            "7a7668ac7066ffa1",
        );
        let asm_links = json!({"parts": {
            "p1": {"name": "A", "part": part1, "link": {"file": "a.part", "hash": "1111111111111111"}},
            "p2": {"name": "B", "part": part2},
            "p3": {"name": "C", "part": part1, "link": null}
        }});
        check(
            "links",
            &Value::Array(vec![link_of(&asm_links, "p1"), link_of(&asm_links, "p2"), link_of(&asm_links, "p3"), link_of(&asm_links, "p9")]),
            "ffbc679ffa2755ea",
        );
        let mk = |local: Option<&str>| -> Value {
            let mut link = json!({"file": "a", "hash": "1111111111111111"});
            if let Some(l) = local {
                jv::set(&mut link, "local", l.into());
            }
            json!({"parts": {"p1": {"name": "A", "part": part1, "link": link}}})
        };
        check(
            "edited",
            &Value::Array(vec![
                is_edited(&mk(Some(&h1)), "p1").into(),
                is_edited(&mk(Some("ffffffffffffffff")), "p1").into(),
                is_edited(&mk(None), "p1").into(),
                is_edited(&mk(Some(&h2)), "p2").into(),
                is_edited(&json!({"parts": {"p1": {"name": "A", "part": part1}}}), "p1").into(),
                is_edited(&json!({"parts": {}}), "p9").into(),
            ]),
            "690585eeb2c065ba",
        );
        let list_asm = json!({"parts": {
            "p1": {"name": "A", "part": part1, "link": {"file": "a.part", "hash": "1111111111111111", "local": h1}},
            "p2": {"name": "A2", "part": part2, "link": {"file": "a.part", "hash": "2222222222222222", "local": "ffffffffffffffff"}},
            "p3": {"name": "B", "part": part3, "link": {"file": "b.part", "hash": "3333333333333333"}},
            "p4": {"name": "C", "part": part1},
            "p5": {"name": "D", "part": part1, "link": {"file": "c.part", "hash": "4444444444444444"}},
            "p6": {"name": "E", "part": part1, "link": {"file": "d.part", "hash": "5555555555555555"}}
        }, "instances": [
            {"id": "i1", "part": "p1"}, {"id": "i2", "part": "p1"}, {"id": "i3", "part": "p2"}, {"id": "i4", "part": "p3"},
            {"id": "i5", "part": "p1"}, {"id": "i6", "part": "p4"}, {"id": "i7", "part": "p3"}, {"id": "i8", "part": "p5"}
        ]});
        check("listNoSeen", &Value::Array(list_links(&list_asm, None)), "b5048d0051d916c0");
        let seen = json!({"a.part": {"hash": "1111111111111111"}, "b.part": {"denied": true}, "c.part": {"missing": true}, "d.part": {"denied": true, "missing": true}});
        check("listSeen", &Value::Array(list_links(&list_asm, Some(&seen))), "273b7b832ae6e1c2");
        check("listEmpty", &Value::Array(list_links(&json!({"parts": {}, "instances": []}), Some(&json!({})))), "09612b07b5ecb5a5");
        let other = json!({"parts": {
            "p1": {"name": "A", "part": part1, "link": {"file": "a.part", "hash": "1111111111111111"}},
            "p2": {"name": "A2", "part": part2, "link": {"file": "a.part", "hash": "2222222222222222"}}
        }, "instances": [{"id": "i1", "part": "p1"}]});
        check("listOther", &Value::Array(list_links(&other, Some(&json!({"a.part": {"hash": "2222222222222222"}})))), "9da090348e8619dd");

        let mut asm_t = json!({"parts": {"p1": {"name": "A", "part": part1, "link": {"file": "old.part", "hash": "1111111111111111", "local": "1111111111111111", "at": "t0", "size": 10}}}});
        let l0 = asm_t.pointer("/parts/p1/link").cloned().unwrap_or(Value::Null);
        touch_link(&mut asm_t, "p1", &part1, Some(&json!("new.part")), None, None);
        let l1 = asm_t.pointer("/parts/p1/link").cloned().unwrap_or(Value::Null);
        touch_link(&mut asm_t, "p1", &part1, None, Some(&json!(20)), None);
        let l2 = asm_t.pointer("/parts/p1/link").cloned().unwrap_or(Value::Null);
        touch_link(&mut asm_t, "p1", &part1, None, None, Some(&json!("x")));
        let l3 = asm_t.pointer("/parts/p1/link").cloned().unwrap_or(Value::Null);
        touch_link(&mut asm_t, "p1", &part1, Some(&Value::Null), Some(&Value::Null), Some(&Value::Null));
        let l4 = asm_t.pointer("/parts/p1/link").cloned().unwrap_or(Value::Null);
        touch_link(&mut asm_t, "p1", &part1, Some(&json!("n".repeat(400))), Some(&json!("5")), Some(&json!("a".repeat(60))));
        let l5 = asm_t.pointer("/parts/p1/link").cloned().unwrap_or(Value::Null);
        let mut empty = json!({"parts": {"p1": {"name": "A", "part": part1, "link": {"file": "f", "hash": "1111111111111111"}}}});
        touch_link(&mut empty, "p1", &part1, None, None, None);
        let le = empty.pointer("/parts/p1/link").cloned().unwrap_or(Value::Null);
        check("touch", &Value::Array(vec![l0, l1, l2, l3, l4, l5, le]), "a7259f572fe32acb");

        let mut asm_b = json!({"parts": {
            "p1": {"name": "A", "part": part1, "link": {"file": "a.part", "hash": "1111111111111111"}},
            "p2": {"name": "B", "part": part2},
            "p3": {"name": "C", "part": part1, "link": null}
        }});
        let b1 = break_link(&mut asm_b, "p1");
        let a1 = asm_b.clone();
        let b2 = break_link(&mut asm_b, "p2");
        let b3 = break_link(&mut asm_b, "p3");
        let b4 = break_link(&mut asm_b, "p9");
        check(
            "break",
            &jv::obj(vec![("b1", b1.into()), ("a1", a1), ("b2", b2.into()), ("b3", b3.into()), ("b4", b4.into()), ("asm", asm_b.clone())]),
            "175fe487e3ea4625",
        );
        let text = Value::String(crate::part::to_json(&part1));
        let seen_out = Value::Array(vec![
            seen_of(Some(&text)),
            seen_of(Some(&json!("not json"))),
            seen_of(Some(&json!("{\"format\":\"x\"}"))),
            seen_of(Some(&json!("null"))),
            seen_of(Some(&Value::Null)),
            seen_of(Some(&json!("[]"))),
        ]);
        check("seen", &seen_out, "e61e4ed3193be254");
        assert!(bad.is_empty(), "{bad:?}");
    }
}
