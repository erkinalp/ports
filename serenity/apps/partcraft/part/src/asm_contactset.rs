//! asm-contactset.js — contact sets: parts that stop a moving joint where they touch (0.14 MW.448): the model and the
//! untrusted-file reader. `asm.contactSets = [{ id: 'c<n>', name, parts: [instance ids] | null (null = all parts), on }]`
//! (no version change: an older reader ignores the key). The sweep (`firstTouch`) and the rigid joining are open.

use crate::i18n::t;
use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const MAX_SETS: usize = 200;

fn clean(s: &str) -> String {
    js::slice16(&js::trim(&js::strip_ctrl(s)), 60)
}

fn next_id(asm: &Value) -> String {
    let have: HashSet<String> = jv::arr(asm.get("contactSets")).iter().map(|s| jv::s(s, "id").to_string()).collect();
    let mut n = 1usize;
    while have.contains(&format!("c{n}")) {
        n += 1;
    }
    format!("c{n}")
}

/// `setById(asm, id)`.
pub fn set_by_id<'a>(asm: &'a Value, id: &str) -> Option<&'a Value> {
    jv::arr(asm.get("contactSets")).iter().find(|s| jv::is_str(s.get("id"), id))
}

/// `setMembers(asm, s)`: the set's instances that still exist; all instances for `parts: null`.
pub fn set_members(asm: &Value, s: &Value) -> Vec<String> {
    let all = || jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "id").to_string()).collect::<Vec<_>>();
    match s.get("parts").filter(|p| !p.is_null()) {
        None => all(),
        Some(Value::Null) => all(),
        Some(p) => {
            let have: HashSet<String> = all().into_iter().collect();
            jv::arr(Some(p)).iter().filter_map(|x| x.as_str()).map(str::to_string).filter(|id| have.contains(id)).collect()
        }
    }
}

/// `setsOf(asm, instId)`: the sets that hold the instance (a set with `parts: null` holds every instance).
pub fn sets_of(asm: &Value, inst_id: &str) -> Vec<Value> {
    jv::arr(asm.get("contactSets"))
        .iter()
        .filter(|s| match s.get("parts") {
            None | Some(Value::Null) => true,
            Some(p) => jv::arr(Some(p)).iter().any(|x| x.as_str() == Some(inst_id)),
        })
        .cloned()
        .collect()
}

/// `newSet(asm, name, parts)`: a new set; `parts: None` = all parts. Errors `contactset.too_many` / `contactset.need_two`.
pub fn new_set(asm: &mut Value, name: &str, parts: Option<&[String]>) -> Result<Value, String> {
    if jv::arr(asm.get("contactSets")).len() >= MAX_SETS {
        return Err("contactset.too_many".into());
    }
    let have: HashSet<String> = jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "id").to_string()).collect();
    let ids: Option<Vec<String>> = parts.map(|p| {
        let mut seen = HashSet::new();
        p.iter().filter(|id| have.contains(*id) && seen.insert((*id).clone())).cloned().collect::<Vec<_>>()
    });
    if let Some(ids) = &ids
        && ids.len() < 2
    {
        return Err("contactset.need_two".into());
    }
    let name = clean(name);
    let s = jv::obj(vec![
        ("id", next_id(asm).into()),
        ("name", (if name.is_empty() { "Contact set".to_string() } else { name }).into()),
        (
            "parts",
            match &ids {
                None => Value::Null,
                Some(ids) => jv::strs(ids),
            },
        ),
        ("on", true.into()),
    ]);
    if let Some(arr) = asm.get_mut("contactSets").and_then(Value::as_array_mut) {
        arr.push(s.clone());
    } else if let Some(o) = asm.as_object_mut() {
        o.insert("contactSets".into(), Value::Array(vec![s.clone()]));
    }
    Ok(s)
}

/// `renameSet(asm, id, name)`: a non-empty cleaned name only.
pub fn rename_set(asm: &mut Value, id: &str, name: &str) {
    let clean = clean(name);
    if clean.is_empty() {
        return;
    }
    if let Some(arr) = asm.get_mut("contactSets").and_then(Value::as_array_mut)
        && let Some(s) = arr.iter_mut().find(|s| jv::is_str(s.get("id"), id))
    {
        jv::set(s, "name", clean.into());
    }
}

/// `setSetOn(asm, id, on)`.
pub fn set_set_on(asm: &mut Value, id: &str, on: bool) {
    if let Some(arr) = asm.get_mut("contactSets").and_then(Value::as_array_mut)
        && let Some(s) = arr.iter_mut().find(|s| jv::is_str(s.get("id"), id))
    {
        jv::set(s, "on", on.into());
    }
}

/// `deleteSet(asm, id)`: removes it; the key goes when the list is empty.
pub fn delete_set(asm: &mut Value, id: &str) {
    let out: Vec<Value> = jv::arr(asm.get("contactSets")).iter().filter(|s| !jv::is_str(s.get("id"), id)).cloned().collect();
    if out.is_empty() {
        jv::del(asm, "contactSets");
    } else {
        jv::set(asm, "contactSets", Value::Array(out));
    }
}

/// `dropFromSets(asm)`: after instances go, a set with fewer than two parts left is dropped.
pub fn drop_from_sets(asm: &mut Value) {
    if asm.get("contactSets").is_none() {
        return;
    }
    let have: HashSet<String> = jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "id").to_string()).collect();
    let sets: Vec<Value> = jv::arr(asm.get("contactSets")).to_vec();
    let mut out: Vec<Value> = Vec::new();
    for mut s in sets {
        if let Some(parts) = s.get("parts").filter(|p| !p.is_null()) {
            let keep: Vec<Value> =
                jv::arr(Some(parts)).iter().filter(|x| x.as_str().is_some_and(|id| have.contains(id))).cloned().collect();
            if keep.len() < 2 {
                continue;
            }
            jv::set(&mut s, "parts", Value::Array(keep));
        }
        out.push(s);
    }
    if out.is_empty() {
        jv::del(asm, "contactSets");
    } else {
        jv::set(asm, "contactSets", Value::Array(out));
    }
}

/// `readContactSets(raw, insts)`: the untrusted contact sets, cleaned (no sets, or an empty list, is none).
pub fn read_contact_sets(raw: Option<&Value>, inst_ids: &HashSet<String>) -> Vec<Value> {
    let Some(arr) = raw.and_then(Value::as_array) else { return Vec::new() };
    let mut out: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for r in arr.iter().take(MAX_SETS) {
        let Some(id) = r.get("id").and_then(Value::as_str) else { continue };
        let ok_id = id.strip_prefix('c').is_some_and(|n| (1..=6).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()));
        if !ok_id || seen.contains(id) {
            continue;
        }
        let parts = match r.get("parts") {
            None | Some(Value::Null) => None,
            Some(p) => {
                let Some(list) = p.as_array() else { continue };
                let mut uniq: Vec<String> = Vec::new();
                for x in list {
                    if let Some(s) = x.as_str()
                        && inst_ids.contains(s)
                        && !uniq.iter().any(|u| u == s)
                    {
                        uniq.push(s.to_string());
                    }
                }
                if uniq.len() < 2 {
                    continue;
                }
                Some(jv::strs(&uniq))
            }
        };
        seen.insert(id.to_string());
        let name = clean(r.get("name").and_then(Value::as_str).unwrap_or(""));
        let mut o = jv::obj(vec![
            ("id", id.into()),
            ("name", (if name.is_empty() { "Contact set".to_string() } else { name }).into()),
            ("parts", parts.unwrap_or(Value::Null)),
        ]);
        jv::set(&mut o, "on", (!matches!(r.get("on"), Some(Value::Bool(false)))).into());
        out.push(o);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn contact_sets_are_read_and_edited_like_the_js() {
        let insts: HashSet<String> = ["i1", "i2", "i3"].iter().map(|s| s.to_string()).collect();
        let raw = json!([
            {"id":"c1","name":"  Fixture \u{1} ","parts":["i2","i1","i1","nope","i2"],"on":false},
            {"id":"c2","parts":null},
            {"id":"c3","parts":["i1"]},
            {"id":"c4","parts":["i1","i4"]},
            {"id":"bad","parts":["i1","i2"]},
            {"id":"c5","parts":"x"},
            {"id":"c1","parts":["i2","i3"]}
        ]);
        let got = read_contact_sets(Some(&raw), &insts);
        assert_eq!(
            got,
            vec![
                json!({"id":"c1","name":"Fixture","parts":["i2","i1"],"on":false}),
                json!({"id":"c2","name":"Contact set","parts":null,"on":true}),
            ]
        );
        let mut asm = json!({"instances":[{"id":"i1"},{"id":"i2"},{"id":"i3"}]});
        let s = new_set(&mut asm, "  A ", Some(&["i1".into(), "i1".into(), "i2".into()])).unwrap_or(Value::Null);
        assert_eq!(s, json!({"id":"c1","name":"A","parts":["i1","i2"],"on":true}));
        assert!(new_set(&mut asm, "B", Some(&["i1".into()])).is_err());
        let s2 = new_set(&mut asm, "", None).unwrap_or(Value::Null);
        assert_eq!((jv::s(&s2, "id"), jv::s(&s2, "name"), s2.get("parts")), ("c2", "Contact set", Some(&Value::Null)));
        rename_set(&mut asm, "c1", "  New ");
        set_set_on(&mut asm, "c1", false);
        assert_eq!(set_by_id(&asm, "c1").map(|s| (jv::s(s, "name").to_string(), jv::truthy(s.get("on")))), Some(("New".into(), false)));
        assert_eq!(sets_of(&asm, "i1").len(), 2);
        assert_eq!(set_members(&asm, &s), ["i1", "i2"]);
        delete_set(&mut asm, "c1");
        drop_from_sets(&mut asm);
        assert_eq!(jv::arr(asm.get("contactSets")).len(), 1);
        delete_set(&mut asm, "c2");
        assert!(asm.get("contactSets").is_none());
    }
}
