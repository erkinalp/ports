//! asm-sub-read.js — sub-assembly records as data (0.12 ORS4.4): who belongs to which group, the rigid ties, and reading
//! them from a file. `asm.subs = [{ id: 'g<n>', name, parent, root, ties: { <inst>: <16 matrix> }, source: { name, hash,
//! linked?, file? }, map: { insts: {}, joints: {}, subs: {} } }]`. The editing (`asm-sub.js`) is still open.

use crate::i18n::t;
use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const MAX_SUBS: usize = 2000;
pub const MAX_SUB_DEPTH: usize = 12;

/// `subById(asm, id)`.
pub fn sub_by_id<'a>(asm: &'a Value, id: &str) -> Option<&'a Value> {
    jv::arr(asm.get("subs")).iter().find(|g| jv::is_str(g.get("id"), id))
}

/// `subTree(asm, gid)`: the group and every group inside it.
pub fn sub_tree(asm: &Value, gid: &str) -> HashSet<String> {
    let mut out: HashSet<String> = HashSet::new();
    out.insert(gid.to_string());
    let mut grew = true;
    while grew {
        grew = false;
        for g in jv::arr(asm.get("subs")) {
            let parent = jv::s(g, "parent");
            if !parent.is_empty() && out.contains(parent) && !out.contains(jv::s(g, "id")) {
                out.insert(jv::s(g, "id").to_string());
                grew = true;
            }
        }
    }
    out
}

/// `subMembers(asm, gid)`: the instances of a sub-assembly (nested ones too), in the assembly's own order.
pub fn sub_members<'a>(asm: &'a Value, gid: &str) -> Vec<&'a Value> {
    let tree = sub_tree(asm, gid);
    jv::arr(asm.get("instances"))
        .iter()
        .filter(|i| {
            let sub = jv::s(i, "sub");
            !sub.is_empty() && tree.contains(sub)
        })
        .collect()
}

/// `topSub(asm, gid)`: the outermost group a group is in.
pub fn top_sub<'a>(asm: &'a Value, gid: &str) -> Option<&'a Value> {
    let mut g = sub_by_id(asm, gid);
    for _ in 0..=MAX_SUB_DEPTH {
        let parent = g.map(|g| jv::s(g, "parent").to_string()).unwrap_or_default();
        if parent.is_empty() {
            break;
        }
        g = sub_by_id(asm, &parent);
    }
    g
}

/// `subPath(asm, gid)`: the groups from the outermost to the group.
pub fn sub_path<'a>(asm: &'a Value, gid: &str) -> Vec<&'a Value> {
    let mut out: Vec<&Value> = Vec::new();
    let mut g = sub_by_id(asm, gid);
    for _ in 0..=MAX_SUB_DEPTH {
        let Some(gg) = g else { break };
        out.push(gg);
        let parent = jv::s(gg, "parent").to_string();
        if parent.is_empty() {
            break;
        }
        g = sub_by_id(asm, &parent);
    }
    out.reverse();
    out
}

/// `subTies(asm)`: the rigid ties of every sub-assembly.
pub fn sub_ties(asm: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    if jv::arr(asm.get("subs")).is_empty() {
        return out;
    }
    let have: HashSet<String> = jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "id").to_string()).collect();
    for g in jv::arr(asm.get("subs")) {
        let root = jv::s(g, "root").to_string();
        if let Some(ties) = g.get("ties").and_then(Value::as_object) {
            for (id, rel) in ties {
                if id != &root && have.contains(id) && have.contains(&root) {
                    out.push(jv::obj(vec![
                        ("id", format!("tie:{}:{}", jv::s(g, "id"), id).into()),
                        ("a", root.clone().into()),
                        ("b", id.as_str().into()),
                        ("rel", rel.clone()),
                        ("sub", jv::s(g, "id").into()),
                    ]));
                }
            }
        }
    }
    out
}

fn str_text(v: Option<&Value>, max: usize) -> String {
    match v.and_then(Value::as_str) {
        Some(s) => js::text(Some(&Value::String(s.to_string())), max),
        None => String::new(),
    }
}

fn id_ok(s: &str, prefix: char) -> bool {
    let Some(rest) = s.strip_prefix(prefix) else { return false };
    (1..=9).contains(&rest.len()) && rest.chars().all(|c| c.is_ascii_digit())
}

/// `readSubs(raw, asm, take)`: the sub-assembly records from a file; instances / joints naming a group not listed are
/// refused (`asm.sub.err.file`).
pub fn read_subs(
    raw: Option<&Value>,
    asm: &Value,
    take: &mut dyn FnMut(Option<&Value>, char) -> Result<String, String>,
) -> Result<Vec<Value>, String> {
    let bad = || t("asm.sub.err.file", &[]);
    let Some(raw) = raw.filter(|r| !r.is_null()) else {
        let namer = jv::arr(asm.get("instances")).iter().any(|i| jv::truthy(i.get("sub")))
            || jv::arr(asm.get("joints")).iter().any(|j| jv::truthy(j.get("sub")));
        return if namer { Err(bad()) } else { Ok(Vec::new()) };
    };
    let Some(arr) = raw.as_array().filter(|a| a.len() <= MAX_SUBS) else { return Err(bad()) };
    let insts: HashSet<String> = jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "id").to_string()).collect();
    let mut out: Vec<Value> = Vec::new();
    for g in arr {
        if !g.is_object() {
            return Err(bad());
        }
        let id = take(g.get("id"), 'g')?;
        let name = str_text(g.get("name"), 80);
        let name = if name.is_empty() { id.clone() } else { name };
        let parent = match g.get("parent") {
            None | Some(Value::Null) => Value::Null,
            Some(Value::String(s)) => Value::String(s.clone()),
            Some(_) => return Err(bad()),
        };
        let source = jv::obj(vec![
            ("name", str_text(g.get("source").and_then(|s| s.get("name")), 120).into()),
            ("hash", str_text(g.get("source").and_then(|s| s.get("hash")), 32).into()),
        ]);
        out.push(jv::obj(vec![
            ("id", id.into()),
            ("name", name.into()),
            ("parent", parent),
            ("root", g.get("root").cloned().unwrap_or(Value::Null)),
            ("ties", jv::obj(vec![])),
            ("source", source),
            ("map", jv::obj(vec![("insts", jv::obj(vec![])), ("joints", jv::obj(vec![])), ("subs", jv::obj(vec![]))])),
        ]));
    }
    let ids: HashSet<String> = out.iter().map(|g| jv::s(g, "id").to_string()).collect();
    for (i, g) in out.iter_mut().enumerate() {
        let r = arr.get(i).cloned().unwrap_or(Value::Null);
        let parent = g.get("parent").cloned().unwrap_or(Value::Null);
        if let Some(p) = parent.as_str()
            && (!ids.contains(p) || p == jv::s(g, "id"))
        {
            return Err(bad());
        }
        if matches!(r.get("source").and_then(|s| s.get("linked")), Some(Value::Bool(true))) {
            if let Some(s) = g.get_mut("source") {
                jv::set(s, "linked", true.into());
                jv::set(s, "file", str_text(r.get("source").and_then(|s| s.get("file")), 200).into());
            }
        }
        if let Some(ties) = r.get("ties").and_then(Value::as_object) {
            for (from, to) in ties {
                let ok = insts.contains(from)
                    && to.as_array().is_some_and(|a| {
                        a.len() == 16 && a.iter().all(|v| jv::as_num(Some(v)).is_some_and(|n| n.is_finite() && n.abs() < 1e9))
                    });
                if !ok {
                    return Err(bad());
                }
                if let Some(o) = g.get_mut("ties") {
                    jv::set(o, from, to.clone());
                }
            }
        }
        if let Some(maps) = r.get("map").and_then(Value::as_object) {
            for kind in ["insts", "joints", "subs"] {
                let Some(entries) = maps.get(kind).and_then(Value::as_object) else { continue };
                for (from, to) in entries {
                    let froms = from.chars().next().is_some_and(|c| matches!(c, 'i' | 'j' | 'g'));
                    let tod = to.as_str().is_some_and(|s| s.chars().next().is_some_and(|c| matches!(c, 'i' | 'j' | 'g')));
                    let ok_from = froms
                        && id_ok(from, from.chars().next().unwrap_or('x'))
                        && tod
                        && id_ok(to.as_str().unwrap_or(""), to.as_str().unwrap_or("").chars().next().unwrap_or('x'));
                    if ok_from && let Some(o) = g.get_mut("map").and_then(|m| m.get_mut(kind)) {
                        jv::set(o, from, to.clone());
                    }
                }
            }
        }
    }
    let by_id: HashMap<String, Value> = out.iter().map(|g| (jv::s(g, "id").to_string(), g.clone())).collect();
    for g in &out {
        let mut p = g.get("parent").and_then(Value::as_str).map(str::to_string);
        let mut n = 0usize;
        while let Some(pid) = p {
            n += 1;
            if n > MAX_SUB_DEPTH {
                return Err(bad());
            }
            p = by_id.get(&pid).and_then(|pg| pg.get("parent")).and_then(Value::as_str).map(str::to_string);
        }
    }
    for x in jv::arr(asm.get("instances")).iter().chain(jv::arr(asm.get("joints")).iter()) {
        if let Some(sub) = x.get("sub") {
            let ok = sub.as_str().is_some_and(|s| ids.contains(s));
            if !ok {
                return Err(bad());
            }
        }
    }
    let probe = jv::obj(vec![
        ("instances", asm.get("instances").cloned().unwrap_or(Value::Array(Vec::new()))),
        ("subs", Value::Array(out.clone())),
    ]);
    for g in &out {
        let members: HashSet<String> = sub_members(&probe, jv::s(g, "id")).iter().map(|i| jv::s(i, "id").to_string()).collect();
        if !members.contains(jv::s(g, "root"))
            || g.get("ties").and_then(Value::as_object).is_some_and(|ties| ties.keys().any(|k| !members.contains(k)))
        {
            return Err(bad());
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sub_assemblies_read_and_walk_like_the_js() {
        let asm = json!({
            "instances": [{"id":"i1","sub":"g1"},{"id":"i2","sub":"g2"},{"id":"i3","sub":"g1"}],
            "joints": [{"id":"j1","sub":"g1"}]
        });
        let mut n = 0usize;
        let mut take = |_id: Option<&Value>, prefix: char| -> Result<String, String> {
            n += 1;
            Ok(format!("{prefix}{n}"))
        };
        let raw = json!([
            {"id":"g1","name":"Top","root":"i1","ties":{"i3":[1,0,0,0,0,1,0,0,0,0,1,0,1,2,3,1]},
             "source":{"name":"sub.partcraft-asm.json","hash":"abc","linked":true,"file":"sub.partcraft-asm.json"},
             "map":{"insts":{"i2":"i3"},"joints":{"j9":"j1"},"subs":{"g2":"g1"}}},
            {"id":"g2","parent":"g1","root":"i2"}
        ]);
        let got = read_subs(Some(&raw), &asm, &mut take).unwrap_or_default();
        assert_eq!(got.len(), 2);
        assert_eq!(jv::s(&got[0], "id"), "g1");
        assert_eq!(jv::s(&got[0], "name"), "Top");
        assert!(got[1].get("parent").and_then(Value::as_str) == Some("g1"));
        assert!(got[0].get("source").and_then(|s| s.get("linked")) == Some(&Value::Bool(true)));
        assert_eq!(got[0].get("map").and_then(|m| m.get("insts")).and_then(|m| m.get("i2")).and_then(Value::as_str), Some("i3"));
        assert_eq!(got[0].get("map").and_then(|m| m.get("joints")).and_then(|m| m.get("j9")).and_then(Value::as_str), Some("j1"));
        let probe = jv::obj(vec![("instances", asm.get("instances").cloned().unwrap_or(Value::Null)), ("subs", Value::Array(got.clone()))]);
        assert_eq!(sub_tree(&probe, "g1").len(), 2);
        assert_eq!(sub_members(&probe, "g1").iter().map(|i| jv::s(i, "id")).collect::<Vec<_>>(), ["i1", "i2", "i3"]);
        assert_eq!(sub_path(&probe, "g2").len(), 2);
        assert_eq!(top_sub(&probe, "g2").map(|g| jv::s(g, "id")).unwrap_or(""), "g1");
        assert_eq!(sub_ties(&probe).len(), 1);
        // a parent not listed, a tie on a missing instance, a root outside the group, a dangling sub: all refused
        for bad in [
            json!([{"id":"g1","parent":"g9","root":"i1"}]),
            json!([{"id":"g1","root":"i1","ties":{"i9":[1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1]}}]),
            json!([{"id":"g1","root":"i9"}]),
            json!([{"id":"g1","parent":"g1","root":"i1"}]),
        ] {
            assert!(read_subs(Some(&bad), &asm, &mut take).is_err(), "{bad}");
        }
        assert!(read_subs(None, &asm, &mut take).is_err());
        assert!(crate::asm_sub::read_subs(None, &json!({"instances":[{"id":"i1"}]}), &mut take).is_ok());
        let dangling = json!({"instances":[{"id":"i1","sub":"g1"}]});
        assert!(read_subs(None, &dangling, &mut take).is_err());
    }
}
