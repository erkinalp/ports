//! asm-sub-read.js — sub-assembly records as data (0.12 ORS4.4): who belongs to which group, the rigid ties, and reading
//! them from a file. `asm.subs = [{ id: 'g<n>', name, parent, root, ties: { <inst>: <16 matrix> }, source: { name, hash,
//! linked?, file? }, map: { insts: {}, joints: {}, subs: {} } }]`. The editing (`asm-sub.js`) is still open.

use crate::i18n::{F, t};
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

fn m4(v: &Value) -> Option<crate::vec::M4> {
    let a = v.as_array()?;
    if a.len() != 16 {
        return None;
    }
    let mut out = [0.0f64; 16];
    for (i, x) in a.iter().enumerate() {
        out[i] = jv::as_num(Some(x))?;
    }
    Some(out)
}

/// `dropFromSubs(asm)`: after instances left, a group with no members goes (its children take its parent), ties of
/// missing instances go, a root that left is replaced by the first tied member (or the first member) with the ties
/// measured from it again, and map entries whose `to` instance is gone are dropped.
pub fn drop_from_subs(asm: &mut Value) {
    if asm.get("subs").is_none() {
        return;
    }
    let have: HashSet<String> = jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "id").to_string()).collect();
    let mut changed = true;
    while changed {
        changed = false;
        let subs: Vec<Value> = jv::arr(asm.get("subs")).to_vec();
        for g in subs {
            let gid = jv::s(&g, "id").to_string();
            if sub_members(asm, &gid).is_empty() {
                let parent = g.get("parent").cloned().unwrap_or(Value::Null);
                let rest: Vec<Value> = jv::arr(asm.get("subs")).iter().filter(|x| jv::s(x, "id") != gid).cloned().collect();
                let mut fixed: Vec<Value> = Vec::new();
                for mut o in rest {
                    if jv::is_str(o.get("parent"), &gid) {
                        jv::set(&mut o, "parent", parent.clone());
                    }
                    fixed.push(o);
                }
                jv::set(asm, "subs", Value::Array(fixed));
                changed = true;
            }
        }
    }
    let Some(subs) = asm.get("subs") else { return };
    let mut new_subs: Vec<Value> = Vec::new();
    for g in jv::arr(Some(subs)) {
        let mut g = g.clone();
        if let Some(ties) = g.get("ties").and_then(Value::as_object) {
            let keep: Vec<(String, Value)> =
                ties.iter().filter(|(id, _)| have.contains(*id)).map(|(k, v)| (k.clone(), v.clone())).collect();
            let mut nt = jv::Obj::new();
            for (k, v) in keep {
                nt.insert(k, v);
            }
            jv::set(&mut g, "ties", Value::Object(nt));
        }
        if !have.contains(jv::s(&g, "root")) {
            let members: Vec<String> = sub_members(asm, jv::s(&g, "id")).iter().map(|i| jv::s(i, "id").to_string()).collect();
            let tied = members.iter().find(|id| g.get("ties").and_then(|t| t.get(*id)).is_some());
            let root = tied.cloned().or_else(|| members.first().cloned()).unwrap_or_default();
            let base = g.get("ties").and_then(|t| t.get(&root)).and_then(m4);
            let mut ties = jv::Obj::new();
            if let Some(base) = base {
                let inv = crate::asm::rigid_inverse(&base);
                if let Some(old) = g.get("ties").and_then(Value::as_object) {
                    for (id, rel) in old {
                        if id == &root {
                            continue;
                        }
                        if let Some(m) = m4(rel) {
                            let out = crate::vec::mat_mul(&inv, &m);
                            ties.insert(id.clone(), jv::nums(&out));
                        }
                    }
                }
            }
            jv::set(&mut g, "root", root.into());
            jv::set(&mut g, "ties", Value::Object(ties));
        }
        if let Some(map) = g.get_mut("map").and_then(|m| m.get_mut("insts")).and_then(Value::as_object_mut) {
            map.retain(|_, to| to.as_str().is_some_and(|id| have.contains(id)));
        }
        new_subs.push(g);
    }
    if new_subs.is_empty() {
        jv::del(asm, "subs");
    } else {
        jv::set(asm, "subs", Value::Array(new_subs));
    }
}

fn clip(s: &str, n: usize) -> String {
    if js::len16(s) > n {
        let mut tail = String::new();
        for c in s.chars().rev() {
            let mut cand = String::new();
            cand.push(c);
            cand.push_str(&tail);
            if js::len16(&cand) > n.saturating_sub(1) {
                break;
            }
            tail = cand;
        }
        format!("…{tail}")
    } else {
        s.to_string()
    }
}
fn member_name(group: &str, name: &str, max: usize) -> String {
    clip(&format!("{group} / {name}"), max)
}
fn clean(data: &str, max: usize) -> String {
    js::slice16(&js::trim(&js::strip_ctrl(data)), max)
}

/// `unlinkSub(asm, gid)`: the group stays, the link to its file goes.
pub fn unlink_sub(asm: &mut Value, gid: &str) {
    if let Some(s) = asm.get_mut("subs").and_then(Value::as_array_mut).and_then(|a| a.iter_mut().find(|g| jv::is_str(g.get("id"), gid)))
        && let Some(src) = s.get_mut("source")
    {
        jv::del(src, "linked");
        jv::del(src, "file");
    }
}

/// `renameSub(asm, gid, name)`: names the group and renames the member names `old / member` to `new / member`.
pub fn rename_sub(asm: &mut Value, gid: &str, name: &str) {
    let to = clean(name, 80);
    let Some(g) = sub_by_id(asm, gid).cloned() else { return };
    if to.is_empty() || to == jv::s(&g, "name") {
        return;
    }
    let from = jv::s(&g, "name").to_string();
    let tree = sub_tree(asm, gid);
    let re = |x: &mut Value, max: usize| {
        let nm = jv::s(x, "name").to_string();
        if let Some(rest) = nm.strip_prefix(&format!("{from} / ")) {
            jv::set(x, "name", member_name(&to, rest, max).into());
        }
    };
    if let Some(arr) = asm.get_mut("instances").and_then(Value::as_array_mut) {
        for x in arr.iter_mut() {
            let sub = jv::s(x, "sub").to_string();
            if !sub.is_empty() && tree.contains(&sub) {
                re(x, 80);
            }
        }
    }
    for key in ["joints", "couplings"] {
        if let Some(arr) = asm.get_mut(key).and_then(Value::as_array_mut) {
            for x in arr.iter_mut() {
                let sub = jv::s(x, "sub").to_string();
                if !sub.is_empty() && tree.contains(&sub) {
                    re(x, 60);
                }
            }
        }
    }
    if let Some(arr) = asm.get_mut("subs").and_then(Value::as_array_mut) {
        for x in arr.iter_mut() {
            let sid = jv::s(x, "id").to_string();
            if sid != gid && tree.contains(&sid) {
                re(x, 80);
            }
        }
    }
    if let Some(arr) = asm.get_mut("subs").and_then(Value::as_array_mut)
        && let Some(x) = arr.iter_mut().find(|x| jv::is_str(x.get("id"), gid))
    {
        jv::set(x, "name", to.into());
    }
}

/// `treeRows(asm)`: the assembly as an indented list (`sub` / `inst` rows with their depth).
pub fn tree_rows(asm: &Value) -> Vec<Value> {
    if jv::arr(asm.get("subs")).is_empty() {
        return jv::arr(asm.get("instances"))
            .iter()
            .map(|i| jv::obj(vec![("kind", "inst".into()), ("id", jv::s(i, "id").into()), ("depth", jv::unum(0))]))
            .collect();
    }
    let mut children: Vec<(String, Vec<Value>)> = vec![(String::new(), Vec::new())];
    let mut seen: HashSet<String> = HashSet::new();
    let mut ensure = |children: &mut Vec<(String, Vec<Value>)>, k: &str| -> usize {
        if let Some(i) = children.iter().position(|(x, _)| x == k) {
            i
        } else {
            children.push((k.to_string(), Vec::new()));
            children.len() - 1
        }
    };
    for inst in jv::arr(asm.get("instances")) {
        let path = sub_path(asm, jv::s(inst, "sub"));
        let mut at = String::new();
        for g in path {
            let gid = jv::s(g, "id").to_string();
            if seen.insert(gid.clone()) {
                let i = ensure(&mut children, &at);
                children[i].1.push(jv::obj(vec![("kind", "sub".into()), ("id", gid.clone().into())]));
            }
            at = gid;
        }
        let i = ensure(&mut children, &at);
        children[i].1.push(jv::obj(vec![("kind", "inst".into()), ("id", jv::s(inst, "id").into())]));
    }
    let mut out: Vec<Value> = Vec::new();
    fn walk(children: &[(String, Vec<Value>)], k: &str, depth: f64, out: &mut Vec<Value>) {
        let Some(rows) = children.iter().find(|(x, _)| x == k).map(|(_, v)| v) else { return };
        for r in rows {
            let mut r = r.clone();
            jv::set(&mut r, "depth", jv::num(depth));
            let id = jv::s(&r, "id").to_string();
            let kind = jv::s(&r, "kind").to_string();
            out.push(r);
            if kind == "sub" {
                walk(children, &id, depth + 1.0, out);
            }
        }
    }
    walk(&children, "", 0.0, &mut out);
    out
}

fn take_out(asm: &mut Value, ids: &HashSet<String>) {
    if let Some(arr) = asm.get_mut("instances").and_then(Value::as_array_mut) {
        arr.retain(|i| !ids.contains(jv::s(i, "id")));
    }
    if let Some(views) = asm.get_mut("views").and_then(Value::as_array_mut) {
        for v in views {
            let steps = jv::arr(v.get("steps"))
                .iter()
                .filter_map(|s| {
                    let mut s = s.clone();
                    let keep: Vec<Value> =
                        jv::arr(s.get("insts")).iter().filter(|i| !i.as_str().is_some_and(|id| ids.contains(id))).cloned().collect();
                    if keep.is_empty() {
                        return None;
                    }
                    jv::set(&mut s, "insts", Value::Array(keep));
                    Some(s)
                })
                .collect();
            jv::set(v, "steps", Value::Array(steps));
        }
    }
    if let Some(cf) = asm.get_mut("clashFilter") {
        if let Some(pairs) = cf.get_mut("pairs").and_then(Value::as_array_mut) {
            pairs.retain(|p| {
                let a = p.get(0).and_then(Value::as_str).unwrap_or("");
                let b = p.get(1).and_then(Value::as_str).unwrap_or("");
                !ids.contains(a) && !ids.contains(b)
            });
        }
        let empty_hide = jv::arr(cf.get("hide")).is_empty();
        let empty_pairs = jv::arr(cf.get("pairs")).is_empty();
        if empty_hide && empty_pairs {
            jv::del(asm, "clashFilter");
        }
    }
    if let Some(su) = asm.get_mut("stackups").and_then(Value::as_array_mut) {
        for s in su {
            if let Some(links) = s.get_mut("links").and_then(Value::as_array_mut) {
                for l in links {
                    if l.get("inst").and_then(Value::as_str).is_some_and(|id| ids.contains(id)) {
                        jv::set(l, "inst", Value::Null);
                    }
                }
            }
        }
    }
}
fn drop_unused_parts(asm: &mut Value) {
    let used: HashSet<String> = jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "part").to_string()).collect();
    if let Some(parts) = asm.get_mut("parts").and_then(Value::as_object_mut) {
        parts.retain(|k, _| used.contains(k));
    }
}
fn prune_couplings(asm: &mut Value) {
    const DOF: [(&str, &[&str]); 7] = [
        ("rigid", &[]),
        ("revolute", &["angle"]),
        ("slider", &["offset"]),
        ("cylindrical", &["angle", "offset"]),
        ("planar", &["dx", "dy", "angle"]),
        ("ball", &["angle", "tiltX", "tiltY"]),
        ("pinslot", &["slide", "angle"]),
    ];
    let Some(cps) = asm.get("couplings").and_then(Value::as_array).cloned() else { return };
    let joints: Vec<Value> = jv::arr(asm.get("joints")).to_vec();
    let exists = |sid: &str, key: &str| -> bool {
        joints.iter().any(|j| jv::is_str(j.get("id"), sid) && DOF.iter().any(|(ty, keys)| *ty == jv::s(j, "type") && keys.contains(&key)))
    };
    let keep: Vec<Value> = cps
        .into_iter()
        .filter(|c| {
            let side = |k: &str| c.get(k).is_some_and(|s| exists(jv::s(s, "joint"), jv::s(s, "key")));
            side("driver") && side("driven")
        })
        .collect();
    if keep.is_empty() {
        jv::del(asm, "couplings");
    } else {
        jv::set(asm, "couplings", Value::Array(keep));
    }
}

/// `removeSub(asm, gid)`: the group with its instances and every joint to them (refused when it is the whole assembly).
pub fn remove_sub(asm: &mut Value, gid: &str) -> Result<(), String> {
    let ids: HashSet<String> = sub_members(asm, gid).iter().map(|i| jv::s(i, "id").to_string()).collect();
    if ids.is_empty() {
        return Ok(());
    }
    if ids.len() == jv::arr(asm.get("instances")).len() {
        return Err(t("app.asm.keep_one", &[]));
    }
    take_out(asm, &ids);
    if let Some(j) = asm.get_mut("joints").and_then(Value::as_array_mut) {
        j.retain(|x| {
            let a = jv::s(x.get("a").unwrap_or(&Value::Null), "inst");
            let b = jv::s(x.get("b").unwrap_or(&Value::Null), "inst");
            !ids.contains(a) && !ids.contains(b)
        });
    }
    prune_couplings(asm);
    drop_from_subs(asm);
    drop_unused_parts(asm);
    Ok(())
}

/// `dissolveSub(asm, gid, world)`: the group's parts become ordinary parts of what holds it; its joints stay; ties to a
/// part held only by a tie are turned into ties of the parent (when there is one) from the parent's root.
pub fn dissolve_sub(asm: &mut Value, gid: &str, world: Option<&HashMap<String, crate::vec::M4>>) {
    let Some(g) = sub_by_id(asm, gid).cloned() else { return };
    let member_ids: Vec<String> = sub_members(asm, gid).iter().map(|i| jv::s(i, "id").to_string()).collect();
    for id in &member_ids {
        if let Some(w) = world.and_then(|w| w.get(id))
            && let Some(arr) = asm.get_mut("instances").and_then(Value::as_array_mut)
            && let Some(i) = arr.iter_mut().find(|i| jv::is_str(i.get("id"), id))
        {
            jv::set(i, "place", jv::nums(w));
        }
    }
    let parent = g.get("parent").and_then(Value::as_str).map(str::to_string);
    if let Some(pid) = &parent
        && let Some(up) = sub_by_id(asm, pid).cloned()
    {
        let ident = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let up_root = jv::s(&up, "root").to_string();
        let base = world
            .and_then(|w| w.get(&up_root).copied())
            .or_else(|| {
                jv::arr(asm.get("instances"))
                    .iter()
                    .find(|i| jv::is_str(i.get("id"), &up_root))
                    .and_then(|i| m4(i.get("place").unwrap_or(&Value::Null)))
            })
            .unwrap_or(ident);
        let inv = crate::asm::rigid_inverse(&base);
        let ties = g.get("ties").and_then(Value::as_object).cloned().unwrap_or_default();
        for id in ties.keys() {
            if id == &up_root {
                continue;
            }
            if let Some(w) = world.and_then(|w| w.get(id)) {
                let out = crate::vec::mat_mul(&inv, w);
                if let Some(u) =
                    asm.get_mut("subs").and_then(Value::as_array_mut).and_then(|a| a.iter_mut().find(|x| jv::is_str(x.get("id"), pid)))
                    && let Some(up_ties) = u.get_mut("ties")
                {
                    jv::set(up_ties, id, jv::nums(&out));
                }
            }
        }
    }
    let parent_val = match &parent {
        Some(p) => Value::String(p.clone()),
        None => Value::Null,
    };
    for key in ["instances", "joints", "couplings"] {
        if let Some(arr) = asm.get_mut(key).and_then(Value::as_array_mut) {
            for x in arr.iter_mut() {
                if jv::is_str(x.get("sub"), gid) {
                    if parent.is_some() {
                        jv::set(x, "sub", parent_val.clone());
                    } else {
                        jv::del(x, "sub");
                    }
                }
            }
        }
    }
    if let Some(arr) = asm.get_mut("subs").and_then(Value::as_array_mut) {
        for s in arr.iter_mut() {
            if jv::is_str(s.get("parent"), gid) {
                jv::set(s, "parent", parent_val.clone());
            }
        }
        arr.retain(|s| !jv::is_str(s.get("id"), gid));
        if arr.is_empty() {
            jv::del(asm, "subs");
        }
    }
}

const IDENT: [f64; 16] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
const MAX_PARTS: usize = 200;

fn seq(asm: &Value) -> f64 {
    jv::n(asm, "seq")
}
fn bump(asm: &mut Value, letter: char) -> String {
    let s = seq(asm);
    jv::set(asm, "seq", jv::num(s + 1.0));
    format!("{letter}{}", js::num_str(s))
}

struct MergeOut {
    insts: Vec<Value>,
    joints: Vec<Value>,
    couplings: Vec<Value>,
    inner: Vec<Value>,
    inst_map: HashMap<String, String>,
}

fn check_room(asm: &Value, src: &Value, replacing: Option<&str>) -> Result<(), String> {
    if jv::arr(src.get("instances")).is_empty() {
        return Err(t("asm.sub.err.empty", &[]));
    }
    let depth = jv::arr(src.get("subs")).iter().map(|g| sub_path(src, jv::s(g, "id")).len()).max().unwrap_or(0);
    if depth + 1 > MAX_SUB_DEPTH {
        return Err(t("asm.sub.err.deep", &[("max", F::from(MAX_SUB_DEPTH))]));
    }
    let going = replacing.map_or(0, |g| sub_members(asm, g).len());
    let n = jv::arr(asm.get("instances")).len().saturating_sub(going) + jv::arr(src.get("instances")).len();
    let max_i = crate::kernel_asm::MAX_INSTANCES;
    if n > max_i {
        return Err(t("model.assembly.file.too_many_instances", &[("n", F::S(format!("{n}"))), ("max", F::S(format!("{max_i}")))]));
    }
    if jv::arr(asm.get("subs")).len() + jv::arr(src.get("subs")).len() + 1 > MAX_SUBS {
        return Err(t("asm.sub.err.many", &[("max", F::from(MAX_SUBS))]));
    }
    Ok(())
}

fn composed(m: Option<&Value>, to: &std::collections::HashMap<String, String>) -> Value {
    let mut o = jv::Obj::new();
    if let Some(ms) = m.and_then(Value::as_object) {
        for (k, v) in ms {
            if let Some(t) = v.as_str().and_then(|x| to.get(x)) {
                o.insert(k.clone(), t.clone().into());
            }
        }
    }
    Value::Object(o)
}

fn merge(asm: &mut Value, src: &Value, g: &mut Value, at: &[f64; 16], keep: Option<&Value>) -> Result<MergeOut, String> {
    let mut have: HashMap<String, String> = HashMap::new();
    for (pid, p) in asm.get("parts").and_then(Value::as_object).into_iter().flatten() {
        have.entry(part_key(p)).or_insert_with(|| pid.clone());
    }
    let mut part_map: HashMap<String, String> = HashMap::new();
    let mut added = jv::Obj::new();
    for (pid, p) in src.get("parts").and_then(Value::as_object).into_iter().flatten() {
        let key = part_key(p);
        let to = match have.get(&key) {
            Some(t) => t.clone(),
            None => {
                let id = bump(asm, 'p');
                added.insert(id.clone(), p.clone());
                have.insert(key, id.clone());
                id
            }
        };
        part_map.insert(pid.clone(), to);
    }
    let total_parts = asm.get("parts").and_then(Value::as_object).map_or(0, |o| o.len()) + added.len();
    if total_parts > MAX_PARTS {
        return Err(t("asm.sub.err.parts", &[("max", F::from(MAX_PARTS))]));
    }
    if let Some(ps) = asm.get_mut("parts").and_then(Value::as_object_mut) {
        for (k, v) in added {
            ps.insert(k, v);
        }
    }
    let id_for = |asm: &mut Value, kind: &str, letter: char, from: &str| -> String {
        keep.and_then(|k| k.get(kind))
            .and_then(|m| m.get(from))
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| bump(asm, letter))
    };
    let src_subs: Vec<Value> = jv::arr(src.get("subs")).to_vec();
    let mut gm: HashMap<String, String> = HashMap::new();
    for ss in &src_subs {
        let id = id_for(asm, "subs", 'g', jv::s(ss, "id"));
        gm.insert(jv::s(ss, "id").to_string(), id);
    }
    let mut im: HashMap<String, String> = HashMap::new();
    for i in jv::arr(src.get("instances")) {
        let id = id_for(asm, "insts", 'i', jv::s(i, "id"));
        im.insert(jv::s(i, "id").to_string(), id);
    }
    let mut jm: HashMap<String, String> = HashMap::new();
    for j in jv::arr(src.get("joints")) {
        let id = id_for(asm, "joints", 'j', jv::s(j, "id"));
        jm.insert(jv::s(j, "id").to_string(), id);
    }
    let gname = jv::s(g, "name").to_string();
    let gid = jv::s(g, "id").to_string();
    let group_of = |x: &Value| -> String {
        let sub = jv::s(x, "sub");
        if sub.is_empty() { gid.clone() } else { gm.get(sub).cloned().unwrap_or_else(|| gid.clone()) }
    };
    let mut insts: Vec<Value> = Vec::new();
    for i in jv::arr(src.get("instances")) {
        let id = im.get(jv::s(i, "id")).cloned().unwrap_or_default();
        let pid = part_map.get(jv::s(i, "part")).cloned().unwrap_or_default();
        let place = m4(i.get("place").unwrap_or(&Value::Null)).unwrap_or(IDENT);
        let out = crate::vec::mat_mul(at, &place);
        insts.push(jv::obj(vec![
            ("id", id.into()),
            ("part", pid.into()),
            ("name", member_name(&gname, jv::s(i, "name"), 80).into()),
            ("place", jv::nums(&out)),
            ("sub", group_of(i).into()),
        ]));
    }
    let mut joints: Vec<Value> = Vec::new();
    for j in jv::arr(src.get("joints")) {
        let mut c = j.clone();
        jv::set(&mut c, "id", jm.get(jv::s(j, "id")).cloned().unwrap_or_default().into());
        jv::set(&mut c, "name", member_name(&gname, jv::s(j, "name"), 60).into());
        for end in ["a", "b"] {
            if let Some(e) = c.get_mut(end) {
                let inst = im.get(jv::s(j.get(end).unwrap_or(&Value::Null), "inst")).cloned().unwrap_or_default();
                jv::set(e, "inst", inst.into());
            }
        }
        jv::set(&mut c, "sub", group_of(j).into());
        joints.push(c);
    }
    let mut couplings: Vec<Value> = Vec::new();
    for c in jv::arr(src.get("couplings")) {
        let mut o = c.clone();
        let id = bump(asm, 'c');
        jv::set(&mut o, "id", id.into());
        jv::set(&mut o, "name", member_name(&gname, jv::s(c, "name"), 60).into());
        for side in ["driver", "driven"] {
            if let Some(d) = o.get_mut(side)
                && let Some(j) = jm.get(jv::s(c.get(side).unwrap_or(&Value::Null), "joint"))
            {
                jv::set(d, "joint", j.clone().into());
            }
        }
        jv::set(&mut o, "sub", group_of(c).into());
        couplings.push(o);
    }
    let to_set = |m: &HashMap<String, String>| -> HashSet<String> { m.values().cloned().collect() };
    let (si, sj, sg) = (to_set(&im), to_set(&jm), to_set(&gm));
    let mut inner: Vec<Value> = Vec::new();
    for s in &src_subs {
        let mut ties = jv::Obj::new();
        if let Some(t) = s.get("ties").and_then(Value::as_object) {
            for (id, rel) in t {
                if let Some(to) = im.get(id) {
                    ties.insert(to.clone(), rel.clone());
                }
            }
        }
        inner.push(jv::obj(vec![
            ("id", gm.get(jv::s(s, "id")).cloned().unwrap_or_default().into()),
            ("name", member_name(&gname, jv::s(s, "name"), 80).into()),
            ("parent", s.get("parent").and_then(Value::as_str).and_then(|p| gm.get(p)).cloned().unwrap_or_else(|| gid.clone()).into()),
            ("root", im.get(jv::s(s, "root")).cloned().unwrap_or_default().into()),
            ("ties", Value::Object(ties)),
            ("source", s.get("source").cloned().unwrap_or(Value::Null)),
            (
                "map",
                jv::obj(vec![
                    ("insts", composed(s.get("map").and_then(|m| m.get("insts")), &im)),
                    ("joints", composed(s.get("map").and_then(|m| m.get("joints")), &jm)),
                    ("subs", composed(s.get("map").and_then(|m| m.get("subs")), &gm)),
                ]),
            ),
        ]));
    }
    let _ = (si, sj, sg);
    // rigid ties: islands the source's joints and inner ties do not connect to its first instance
    let src_insts: Vec<Value> = jv::arr(src.get("instances")).to_vec();
    let mut up: HashMap<String, String> = src_insts.iter().map(|i| (jv::s(i, "id").to_string(), jv::s(i, "id").to_string())).collect();
    fn find(up: &mut HashMap<String, String>, x: &str) -> String {
        let mut cur = x.to_string();
        while let Some(p) = up.get(&cur).cloned() {
            if p == cur {
                break;
            }
            cur = p;
        }
        // path compression
        let mut walk = x.to_string();
        while let Some(p) = up.get(&walk).cloned() {
            if p == walk {
                break;
            }
            up.insert(walk.clone(), cur.clone());
            walk = p;
        }
        cur
    }
    for j in jv::arr(src.get("joints")) {
        let a = jv::s(j.get("a").unwrap_or(&Value::Null), "inst").to_string();
        let b = jv::s(j.get("b").unwrap_or(&Value::Null), "inst").to_string();
        if up.contains_key(&a) && up.contains_key(&b) {
            let (ra, rb) = (find(&mut up, &a), find(&mut up, &b));
            up.insert(ra, rb);
        }
    }
    for tie in sub_ties(src) {
        let a = jv::s(&tie, "a").to_string();
        let b = jv::s(&tie, "b").to_string();
        if up.contains_key(&a) && up.contains_key(&b) {
            let (ra, rb) = (find(&mut up, &a), find(&mut up, &b));
            up.insert(ra, rb);
        }
    }
    let ground = src_insts.first().cloned().unwrap_or(Value::Null);
    let ground_id = jv::s(&ground, "id").to_string();
    let mut tied: HashSet<String> = HashSet::new();
    if let Some(r) = up.get(&ground_id).cloned() {
        let rr = find(&mut up, &r);
        tied.insert(rr);
    }
    let back = crate::asm::rigid_inverse(&m4(ground.get("place").unwrap_or(&Value::Null)).unwrap_or(IDENT));
    let mut ties = jv::Obj::new();
    for i in &src_insts {
        let iid = jv::s(i, "id").to_string();
        let r = find(&mut up, &iid);
        if tied.contains(&r) {
            continue;
        }
        tied.insert(r);
        let pl = m4(i.get("place").unwrap_or(&Value::Null)).unwrap_or(IDENT);
        let rel = crate::vec::mat_mul(&back, &pl);
        if let Some(to) = im.get(&iid) {
            ties.insert(to.clone(), jv::nums(&rel));
        }
    }
    jv::set(g, "root", im.get(&ground_id).cloned().unwrap_or_default().into());
    jv::set(g, "ties", Value::Object(ties));
    let mut map_i = jv::Obj::new();
    for (k, v) in &im {
        map_i.insert(k.clone(), v.clone().into());
    }
    let mut map_j = jv::Obj::new();
    for (k, v) in &jm {
        map_j.insert(k.clone(), v.clone().into());
    }
    let mut map_g = jv::Obj::new();
    for (k, v) in &gm {
        map_g.insert(k.clone(), v.clone().into());
    }
    jv::set(g, "map", jv::obj(vec![("insts", Value::Object(map_i)), ("joints", Value::Object(map_j)), ("subs", Value::Object(map_g))]));
    Ok(MergeOut { insts, joints, couplings, inner, inst_map: im })
}

fn next_name(asm: &Value, base: &str) -> String {
    let used: HashSet<String> = jv::arr(asm.get("subs")).iter().map(|g| jv::s(g, "name").to_string()).collect();
    let mut n = 1;
    loop {
        let s = format!("{}<{n}>", clip(base, 60));
        if !used.contains(&s) {
            return s;
        }
        n += 1;
    }
}

/// `insertSub(asm, src, { at, linked, file })`: the source assembly's content becomes one sub-assembly.
pub fn insert_sub(asm: &mut Value, src: &Value, at: Option<&[f64; 16]>, linked: bool, file: &str) -> Result<Value, String> {
    check_room(asm, src, None)?;
    let at = at.copied().unwrap_or(IDENT);
    let gid = bump(asm, 'g');
    let base = if jv::s(src, "name").is_empty() { "Sub-assembly" } else { jv::s(src, "name") };
    let mut source = jv::obj(vec![("name", jv::s(src, "name").into()), ("hash", source_hash(src).into())]);
    if linked {
        jv::set(&mut source, "linked", true.into());
        jv::set(&mut source, "file", js::slice16(file, 200).into());
    }
    let mut g = jv::obj(vec![
        ("id", gid.clone().into()),
        ("name", next_name(asm, base).into()),
        ("parent", Value::Null),
        ("root", Value::Null),
        ("ties", jv::obj(vec![])),
        ("source", source),
        ("map", jv::obj(vec![])),
    ]);
    let m = merge(asm, src, &mut g, &at, None)?;
    let mut subs = jv::arr(asm.get("subs")).to_vec();
    subs.push(g.clone());
    subs.extend(m.inner);
    jv::set(asm, "subs", Value::Array(subs));
    if let Some(arr) = asm.get_mut("instances").and_then(Value::as_array_mut) {
        arr.extend(m.insts);
    }
    if let Some(arr) = asm.get_mut("joints").and_then(Value::as_array_mut) {
        arr.extend(m.joints);
    }
    if !m.couplings.is_empty() {
        if let Some(arr) = asm.get_mut("couplings").and_then(Value::as_array_mut) {
            arr.extend(m.couplings);
        } else if let Some(o) = asm.as_object_mut() {
            o.insert("couplings".into(), Value::Array(m.couplings));
        }
    }
    let ph = parts_hash(asm, &sub_members(asm, &gid));
    if let Some(g2) = asm.get_mut("subs").and_then(Value::as_array_mut).and_then(|a| a.iter_mut().find(|x| jv::is_str(x.get("id"), &gid)))
        && let Some(srcv) = g2.get_mut("source")
    {
        jv::set(srcv, "parts", ph.into());
    }
    let _ = crate::asm_groups::carry_groups(asm, src, &m.inst_map);
    Ok(sub_by_id(asm, &gid).cloned().unwrap_or(g))
}

fn plain_name(group: &str, name: &str) -> String {
    name.strip_prefix(&format!("{group} / ")).unwrap_or(name).to_string()
}
pub(crate) fn base_name(name: &str) -> String {
    // strip a trailing <n>
    if let Some(i) = name.rfind('<')
        && name.ends_with('>')
        && name[i + 1..name.len() - 1].chars().all(|c| c.is_ascii_digit())
    {
        return name[..i].to_string();
    }
    name.to_string()
}
fn plain_parent(asm: &Value, g: &Value) -> String {
    match g.get("parent").and_then(Value::as_str) {
        Some(p) => plain_name(&sub_by_id(asm, p).map(|x| jv::s(x, "name").to_string()).unwrap_or_default(), jv::s(g, "name")),
        None => jv::s(g, "name").to_string(),
    }
}

/// `extractSub(asm, gid)`: one sub-assembly as a new assembly of its own (ids as they are here).
pub fn extract_sub(asm: &Value, gid: &str) -> Result<Value, String> {
    let Some(g) = sub_by_id(asm, gid) else { return Err(t("asm.sub.err.gone", &[])) };
    let tree = sub_tree(asm, gid);
    let members: Vec<Value> = sub_members(asm, gid).into_iter().cloned().collect();
    let root =
        members.iter().find(|i| jv::is_str(i.get("id"), jv::s(g, "root"))).or_else(|| members.first()).cloned().unwrap_or(Value::Null);
    let mut out = crate::asm::new_assembly(&base_name(&plain_parent(asm, g)));
    jv::set(&mut out, "seq", jv::num(seq(asm)));
    let down = |x: &Value| -> Value {
        let mut c = x.clone();
        let nm = plain_name(jv::s(g, "name"), jv::s(x, "name"));
        jv::set(&mut c, "name", nm.into());
        if jv::is_str(c.get("sub"), gid) {
            jv::del(&mut c, "sub");
        }
        c
    };
    let root_id = jv::s(&root, "id").to_string();
    let mut order: Vec<&Value> = vec![&root];
    for i in &members {
        let id = jv::s(i, "id");
        if id != root_id && g.get("ties").and_then(|t| t.get(id)).is_some() {
            order.push(i);
        }
    }
    for i in &members {
        let id = jv::s(i, "id");
        if id != root_id && g.get("ties").and_then(|t| t.get(id)).is_none() {
            order.push(i);
        }
    }
    let root_place = m4(root.get("place").unwrap_or(&Value::Null)).unwrap_or(IDENT);
    let mut instances: Vec<Value> = Vec::new();
    for i in &order {
        let mut c = down(i);
        if let Some(tie) = g.get("ties").and_then(|t| t.get(jv::s(i, "id"))).and_then(m4) {
            let p = crate::vec::mat_mul(&root_place, &tie);
            jv::set(&mut c, "place", jv::nums(&p));
        }
        instances.push(c);
    }
    let mut parts = jv::Obj::new();
    for i in &instances {
        let pid = jv::s(i, "part");
        if let Some(p) = asm.get("parts").and_then(|ps| ps.get(pid)) {
            parts.insert(pid.to_string(), p.clone());
        }
    }
    jv::set(&mut out, "parts", Value::Object(parts));
    jv::set(&mut out, "instances", Value::Array(instances));
    let joints: Vec<Value> = jv::arr(asm.get("joints"))
        .iter()
        .filter(|j| {
            let sub = jv::s(j, "sub");
            !sub.is_empty() && tree.contains(sub)
        })
        .map(&down)
        .collect();
    jv::set(&mut out, "joints", Value::Array(joints));
    let cps: Vec<Value> = jv::arr(asm.get("couplings"))
        .iter()
        .filter(|c| {
            let sub = jv::s(c, "sub");
            !sub.is_empty() && tree.contains(sub)
        })
        .map(&down)
        .collect();
    if !cps.is_empty() {
        jv::set(&mut out, "couplings", Value::Array(cps));
    }
    let inner: Vec<Value> = jv::arr(asm.get("subs"))
        .iter()
        .filter(|s| jv::s(s, "id") != gid && tree.contains(jv::s(s, "id")))
        .map(|s| {
            let mut c = down(s);
            if jv::is_str(c.get("parent"), gid) {
                jv::set(&mut c, "parent", Value::Null);
            }
            c
        })
        .collect();
    if !inner.is_empty() {
        jv::set(&mut out, "subs", Value::Array(inner));
    }
    let member_ids: HashSet<String> = sub_members(asm, gid).iter().map(|i| jv::s(i, "id").to_string()).collect();
    let grps = crate::asm_groups::groups_of_sub(asm, &member_ids);
    if !grps.is_empty() {
        jv::set(&mut out, "groups", Value::Array(grps));
    }
    Ok(out)
}

/// `copySub(asm, gid, at)`: another occurrence of a sub-assembly; the maps go from the original file's ids.
pub fn copy_sub(asm: &mut Value, gid: &str, at: Option<&[f64; 16]>) -> Result<Value, String> {
    let Some(g) = sub_by_id(asm, gid).cloned() else { return Err(t("asm.sub.err.gone", &[])) };
    let src = extract_sub(asm, gid)?;
    let linked = matches!(g.get("source").and_then(|s| s.get("linked")), Some(Value::Bool(true)));
    let file = jv::s(g.get("source").unwrap_or(&Value::Null), "file").to_string();
    let mut copy = insert_sub(asm, &src, at, linked, &file)?;
    let copy_id = jv::s(&copy, "id").to_string();
    jv::set(&mut copy, "source", g.get("source").cloned().unwrap_or(Value::Null));
    for kind in ["insts", "joints", "subs"] {
        let orig = g.get("map").and_then(|m| m.get(kind)).and_then(Value::as_object).cloned().unwrap_or_default();
        let mut out = jv::Obj::new();
        if let Some(cm) = copy.get("map").and_then(|m| m.get(kind)).and_then(Value::as_object) {
            for (from, here) in &orig {
                if let Some(h) = here.as_str().and_then(|x| cm.get(x)) {
                    out.insert(from.clone(), h.clone());
                }
            }
        }
        if let Some(c) =
            asm.get_mut("subs").and_then(Value::as_array_mut).and_then(|a| a.iter_mut().find(|x| jv::is_str(x.get("id"), &copy_id)))
        {
            jv::set(c, "source", g.get("source").cloned().unwrap_or(Value::Null));
            if let Some(map) = c.get_mut("map") {
                jv::set(map, kind, Value::Object(out));
            }
        }
    }
    if let Some(c) =
        asm.get_mut("subs").and_then(Value::as_array_mut).and_then(|a| a.iter_mut().find(|x| jv::is_str(x.get("id"), &copy_id)))
    {
        jv::set(c, "source", g.get("source").cloned().unwrap_or(Value::Null));
    }
    Ok(copy)
}

/// `updateSub(asm, gid, src)`: the file's content replaces the group, ids kept through the map.
pub fn update_sub(asm: &mut Value, gid: &str, src: &Value) -> Result<Value, String> {
    let Some(g0) = sub_by_id(asm, gid).cloned() else { return Err(t("asm.sub.err.gone", &[])) };
    if jv::truthy(g0.get("parent")) {
        return Err(t("asm.sub.err.inner", &[]));
    }
    check_room(asm, src, Some(gid))?;
    let hash = source_hash(src);
    let tree = sub_tree(asm, gid);
    let old: Vec<Value> = sub_members(asm, gid).into_iter().cloned().collect();
    let root = old.iter().find(|i| jv::is_str(i.get("id"), jv::s(&g0, "root"))).or_else(|| old.first()).cloned().unwrap_or(Value::Null);
    let was: HashSet<String> = old.iter().map(|i| jv::s(i, "id").to_string()).collect();
    let root_was = m4(root.get("place").unwrap_or(&Value::Null)).unwrap_or(IDENT);
    let src_root = jv::arr(src.get("instances")).first().cloned().unwrap_or(Value::Null);
    let src_back = crate::asm::rigid_inverse(&m4(src_root.get("place").unwrap_or(&Value::Null)).unwrap_or(IDENT));
    let keep = g0.get("map").cloned().unwrap_or(Value::Null);
    let at = crate::vec::mat_mul(&root_was, &src_back);
    let first = jv::arr(asm.get("instances")).iter().position(|i| was.contains(jv::s(i, "id"))).unwrap_or(0);
    let grounded = jv::arr(asm.get("instances")).first().map(|i| jv::s(i, "id").to_string()).unwrap_or_default();
    let joints_before: Vec<String> = jv::arr(asm.get("joints")).iter().map(|j| jv::s(j, "id").to_string()).collect();
    let mut g = g0.clone();
    let m = merge(asm, src, &mut g, &at, Some(&keep))?;
    // replace the group record
    if let Some(arr) = asm.get_mut("subs").and_then(Value::as_array_mut) {
        if let Some(slot) = arr.iter_mut().find(|x| jv::is_str(x.get("id"), gid)) {
            *slot = g.clone();
        } else {
            arr.push(g.clone());
        }
    }
    // drop the old joints / couplings / inner groups of the group
    if let Some(arr) = asm.get_mut("joints").and_then(Value::as_array_mut) {
        arr.retain(|j| {
            let sub = jv::s(j, "sub");
            sub.is_empty() || !tree.contains(sub)
        });
    }
    if let Some(arr) = asm.get_mut("couplings").and_then(Value::as_array_mut) {
        arr.retain(|c| {
            let sub = jv::s(c, "sub");
            sub.is_empty() || !tree.contains(sub)
        });
    }
    if let Some(arr) = asm.get_mut("subs").and_then(Value::as_array_mut) {
        arr.retain(|s| jv::s(s, "id") == gid || !tree.contains(jv::s(s, "id")));
        arr.extend(m.inner);
    }
    let now: HashSet<String> = m.insts.iter().map(|i| jv::s(i, "id").to_string()).collect();
    let gone: HashSet<String> = was.difference(&now).cloned().collect();
    // instances: replace the old members at the first old position, keep the grounded instance first
    let mut rest: Vec<Value> = jv::arr(asm.get("instances")).iter().filter(|i| !was.contains(jv::s(i, "id"))).cloned().collect();
    let at_i = first.min(rest.len());
    for (k, i) in m.insts.iter().enumerate() {
        rest.insert(at_i + k, i.clone());
    }
    if !grounded.is_empty()
        && now.contains(&grounded)
        && let Some(k) = rest.iter().position(|i| jv::is_str(i.get("id"), &grounded))
    {
        let x = rest.remove(k);
        rest.insert(0, x);
    }
    jv::set(asm, "instances", Value::Array(rest));
    take_out(asm, &gone);
    let lost: Vec<Value> = jv::arr(asm.get("joints"))
        .iter()
        .filter(|j| {
            let a = jv::s(j.get("a").unwrap_or(&Value::Null), "inst");
            let b = jv::s(j.get("b").unwrap_or(&Value::Null), "inst");
            gone.contains(a) || gone.contains(b)
        })
        .cloned()
        .collect();
    let lost_names: Vec<Value> = lost.iter().map(|j| jv::s(j, "name").into()).collect();
    let lost_len = lost.len();
    if let Some(arr) = asm.get_mut("joints").and_then(Value::as_array_mut) {
        arr.retain(|j| {
            let a = jv::s(j.get("a").unwrap_or(&Value::Null), "inst");
            let b = jv::s(j.get("b").unwrap_or(&Value::Null), "inst");
            !(gone.contains(a) || gone.contains(b))
        });
        arr.extend(m.joints);
    }
    // joints keep their order (rank; new ones after)
    if let Some(arr) = asm.get_mut("joints").and_then(Value::as_array_mut) {
        let rank = |id: &str| joints_before.iter().position(|x| x == id).unwrap_or(usize::MAX);
        arr.sort_by_key(|j| rank(jv::s(j, "id")));
    }
    if !m.couplings.is_empty() {
        if let Some(arr) = asm.get_mut("couplings").and_then(Value::as_array_mut) {
            arr.extend(m.couplings);
        } else if let Some(o) = asm.as_object_mut() {
            o.insert("couplings".into(), Value::Array(m.couplings));
        }
    }
    crate::asm_groups::drop_from_groups(asm);
    let lost_couplings = crate::asm_couple::prune_couplings(asm);
    crate::asm_couple::apply_couplings(asm);
    drop_unused_parts(asm);
    let changed = hash != jv::s(&g0.get("source").cloned().unwrap_or(Value::Null), "hash");
    if let Some(arr) = asm.get_mut("subs").and_then(Value::as_array_mut)
        && let Some(s) = arr.iter_mut().find(|x| jv::is_str(x.get("id"), gid))
        && let Some(srcv) = s.get_mut("source")
    {
        jv::set(srcv, "hash", hash.into());
        if !jv::s(src, "name").is_empty() {
            jv::set(srcv, "name", jv::s(src, "name").into());
        }
    }
    let ph = parts_hash(asm, &sub_members(asm, gid));
    if let Some(arr) = asm.get_mut("subs").and_then(Value::as_array_mut)
        && let Some(s) = arr.iter_mut().find(|x| jv::is_str(x.get("id"), gid))
        && let Some(srcv) = s.get_mut("source")
    {
        jv::set(srcv, "parts", ph.into());
    }
    Ok(jv::obj(vec![
        ("changed", changed.into()),
        ("added", jv::unum(now.difference(&was).count())),
        ("removed", jv::unum(gone.len())),
        ("lostJoints", Value::Array(lost_names)),
        ("lostCouplings", jv::unum(lost_couplings)),
    ]))
}

fn fnv_hex(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for c in s.encode_utf16() {
        h ^= c as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}
pub(crate) fn stable(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(stable).collect::<Vec<_>>().join(",")),
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            keys.iter()
                .map(|k| format!("{}:{}", serde_json::to_string(k).unwrap_or_default(), stable(&o[*k])))
                .collect::<Vec<_>>()
                .join(",")
                .pipe(|body| format!("{{{body}}}"))
        }
        Value::Number(n) => js::num_str(n.as_f64().unwrap_or(f64::NAN)),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".into(),
        Value::String(s) => serde_json::to_string(s).unwrap_or_default(),
    }
}
trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}
impl<T> Pipe for T {}

/// `hashOf(v)`: FNV-1a 64 bits over the stable JSON (16 hex digits).
pub fn hash_of(v: &Value) -> String {
    fnv_hex(&stable(v))
}
fn part_key(p: &Value) -> String {
    let mut part = p.get("part").cloned().unwrap_or(Value::Null);
    if let Ok(rp) = crate::part::read_part(&part) {
        part = jv::parse(&crate::part::to_json(&rp)).unwrap_or(part);
    }
    let mut o = jv::obj(vec![
        ("name", p.get("name").cloned().unwrap_or(Value::Null)),
        ("part", part),
        ("number", p.get("number").cloned().unwrap_or(Value::Null)),
        ("description", p.get("description").cloned().unwrap_or(Value::Null)),
        ("supplier", p.get("supplier").cloned().unwrap_or(Value::Null)),
        ("material", p.get("material").cloned().unwrap_or(Value::Null)),
    ]);
    if let Some(cfg) = p.get("cfg").filter(|c| jv::truthy(Some(c))) {
        jv::set(&mut o, "cfg", cfg.clone());
    }
    stable(&o)
}
fn parts_hash(asm: &Value, members: &[&Value]) -> String {
    let mut keys: Vec<String> = Vec::new();
    for i in members {
        let pid = jv::s(i, "part");
        if let Some(p) = asm.get("parts").and_then(|ps| ps.get(pid)) {
            let k = part_key(p);
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
    }
    keys.sort();
    fnv_hex(&keys.join("\n"))
}

/// `sourceHash(src)`: the hash of what a file contributes as a sub-assembly.
pub fn source_hash(src: &Value) -> String {
    let mut parts = serde_json::Map::new();
    if let Some(ps) = src.get("parts").and_then(Value::as_object) {
        for (pid, p) in ps {
            parts.insert(pid.clone(), Value::String(part_key(p)));
        }
    }
    let subs: Vec<Value> = jv::arr(src.get("subs"))
        .iter()
        .map(|g| {
            jv::obj(vec![
                ("id", g.get("id").cloned().unwrap_or(Value::Null)),
                ("parent", g.get("parent").cloned().unwrap_or(Value::Null)),
                ("root", g.get("root").cloned().unwrap_or(Value::Null)),
                ("ties", g.get("ties").cloned().unwrap_or(Value::Null)),
            ])
        })
        .collect();
    hash_of(&jv::obj(vec![
        ("parts", Value::Object(parts)),
        ("instances", src.get("instances").cloned().unwrap_or(Value::Array(Vec::new()))),
        ("joints", src.get("joints").cloned().unwrap_or(Value::Array(Vec::new()))),
        ("couplings", src.get("couplings").cloned().unwrap_or(Value::Array(Vec::new()))),
        ("subs", Value::Array(subs)),
    ]))
}

/// `editedHere(asm, gid)`: a part of the group was edited here since it came from its file.
pub fn edited_here(asm: &Value, gid: &str) -> bool {
    let Some(g) = sub_by_id(asm, gid) else { return false };
    let Some(want) = g.get("source").and_then(|s| s.get("parts")).and_then(Value::as_str) else { return false };
    let members = sub_members(asm, gid);
    parts_hash(asm, &members) != want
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

    #[test]
    fn a_root_that_left_moves_the_ties_to_the_next_member_and_empty_groups_go() {
        let t2 = crate::vec::translation([1.0, 0.0, 0.0]);
        let t3 = crate::vec::translation([2.0, 0.0, 0.0]);
        let mut asm = serde_json::json!({
            "instances": [{"id":"i2","sub":"g1"},{"id":"i3","sub":"g1"},{"id":"i4","sub":"g2"}],
            "subs": [
                {"id":"g1","parent":null,"root":"i1","ties":{"i2": jv::nums(&t2), "i3": jv::nums(&t3)},"map":{"insts":{"i2":"i2","i9":"i9"}}},
                {"id":"g2","parent":"g1","root":"i4","ties":{}},
                {"id":"g3","parent":"g1","root":"i9","ties":{}}
            ]
        });
        drop_from_subs(&mut asm);
        let subs = jv::arr(asm.get("subs"));
        assert_eq!(subs.len(), 2);
        let g1 = subs.iter().find(|g| jv::is_str(g.get("id"), "g1")).cloned().unwrap_or(Value::Null);
        assert_eq!(jv::s(&g1, "root"), "i2");
        assert_eq!(
            jv::arr(asm.get("subs")).iter().find(|g| jv::is_str(g.get("id"), "g2")).and_then(|g| g.get("parent")).and_then(Value::as_str),
            Some("g1")
        );
        // g3 had no members: it went
        let g3 = subs.iter().find(|g| jv::is_str(g.get("id"), "g3"));
        assert!(g3.is_none());
        // i3's tie is re-measured from i2 (T2^-1 * T3 -> translation +1 x)
        let tie = g1.get("ties").and_then(|t| t.get("i3")).and_then(m4).unwrap_or([0.0; 16]);
        assert!((tie[12] - 1.0).abs() < 1e-9, "{tie:?}");
        // a map entry to a gone instance goes
        assert!(g1.get("map").and_then(|m| m.get("insts")).and_then(|m| m.get("i9")).is_none());
        assert_eq!(g1.get("map").and_then(|m| m.get("insts")).and_then(|m| m.get("i2")).and_then(Value::as_str), Some("i2"));
    }
    fn g2_parent(asm: &Value) -> Value {
        // the child whose parent was g1 without a surviving parent group keeps null (g1 survives, so g2 stays under g1)
        jv::arr(asm.get("subs"))
            .iter()
            .find(|g| jv::is_str(g.get("id"), "g2"))
            .and_then(|g| g.get("parent"))
            .cloned()
            .unwrap_or(Value::Null)
    }

    #[test]
    fn sub_editing_renames_unlinks_dissolves_removes_and_lists_like_the_js() {
        let mut asm = serde_json::json!({
            "parts": {"p1": {"name":"A","part":{}},"p2":{"name":"B","part":{}}},
            "instances": [
                {"id":"i1","part":"p1","name":"Top / A","sub":"g1"},
                {"id":"i2","part":"p2","name":"Top / B","sub":"g1"},
                {"id":"i3","part":"p1","name":"C"}
            ],
            "joints": [
                {"id":"j1","type":"revolute","name":"Top / J","a":{"inst":"i1","plane":{}},"b":{"inst":"i2","plane":{}},"sub":"g1"},
                {"id":"j2","type":"rigid","name":"K","a":{"inst":"i2","plane":{}},"b":{"inst":"i3","plane":{}}}
            ],
            "subs": [
                {"id":"g1","name":"Top","parent":null,"root":"i1","ties":{"i2":jv::nums(&crate::vec::translation([1.0,0.0,0.0]))},
                 "source":{"name":"sub.partcraft-asm.json","hash":"abc","linked":true,"file":"sub.partcraft-asm.json"},
                 "map":{"insts":{"i1":"i1","i2":"i2"}}}
            ]
        });
        let rows = tree_rows(&asm);
        assert_eq!(
            rows.iter().map(|r| (jv::s(r, "kind").to_string(), jv::s(r, "id").to_string(), jv::n(r, "depth"))).collect::<Vec<_>>(),
            [
                ("sub".into(), "g1".into(), 0.0),
                ("inst".into(), "i1".into(), 1.0),
                ("inst".into(), "i2".into(), 1.0),
                ("inst".into(), "i3".into(), 0.0)
            ]
        );
        rename_sub(&mut asm, "g1", "Gearbox");
        assert_eq!(jv::s(sub_by_id(&asm, "g1").unwrap_or(&Value::Null), "name"), "Gearbox");
        assert_eq!(jv::s(&asm["instances"][0], "name"), "Gearbox / A");
        assert_eq!(jv::s(&asm["joints"][0], "name"), "Gearbox / J");
        // a sub with all instances is not removed; a sub with some leaves the rest
        assert!(remove_sub(&mut asm, "g1").is_err() == false);
        unlink_sub(&mut asm, "g1");
        // dissolve puts the parent's sub on its members (none here: sub goes), group goes, ties removed
        dissolve_sub(&mut asm, "g1", None);
        assert!(asm.get("subs").is_none());
        assert!(asm["instances"][0].get("sub").is_none() && asm["joints"][0].get("sub").is_none());
        // removing a sub that is the whole assembly is refused; removing it with parts leaves the other instances
        let mut whole = serde_json::json!({"parts":{"p1":{"name":"A","part":{}}},"instances":[{"id":"i1","part":"p1","name":"A","sub":"g1"}],"joints":[],"subs":[{"id":"g1","name":"G","parent":null,"root":"i1","ties":{}}]});
        assert!(remove_sub(&mut whole, "g1").is_err());
        let mut part = serde_json::json!({"parts":{"p1":{"name":"A","part":{}},"p2":{"name":"B","part":{}}},"instances":[{"id":"i1","part":"p1","name":"A","sub":"g1"},{"id":"i2","part":"p2","name":"B"}],"joints":[],"subs":[{"id":"g1","name":"G","parent":null,"root":"i1","ties":{}}]});
        assert!(remove_sub(&mut part, "g1").is_ok());
        assert!(part.get("subs").is_none());
        assert_eq!(jv::arr(part.get("instances")).len(), 1);
        // hashes: a stable FNV over the sorted JSON
        assert_eq!(hash_of(&serde_json::json!({"b":1,"a":[2,3]})), hash_of(&serde_json::json!({"a":[2,3],"b":1})));
        assert_ne!(hash_of(&serde_json::json!({"a":1})), hash_of(&serde_json::json!({"a":2})));
    }

    #[test]
    fn sub_assemblies_insert_extract_copy_and_update_like_the_js() {
        let pt = crate::part::new_part("A");
        let ident = crate::vec::translation([0.0, 0.0, 0.0]);
        let mut src = crate::asm::new_assembly("Sub");
        jv::set(&mut src, "parts", serde_json::json!({"p1": {"name": "Sub", "part": pt}}));
        jv::set(&mut src, "instances", serde_json::json!([{"id":"i1","part":"p1","name":"A","place": jv::nums(&ident)}]));
        jv::set(&mut src, "joints", serde_json::json!([]));
        let mut asm = crate::asm::new_assembly("Top");
        let g = insert_sub(&mut asm, &src, None, false, "").unwrap_or(Value::Null);
        assert!(jv::s(&g, "id").starts_with('g'));
        assert_eq!(jv::s(&g, "name"), "Sub<1>");
        assert_eq!(jv::s(&g, "root"), jv::s(&asm["instances"][0], "id"));
        assert!(g.get("source").and_then(|s| s.get("parts")).and_then(Value::as_str).is_some());
        assert_eq!(jv::arr(asm.get("instances")).len(), 1);
        assert_eq!(jv::s(&asm["instances"][0], "name"), "Sub<1> / A");
        assert_eq!(jv::s(&asm["instances"][0], "sub"), jv::s(&g, "id"));
        // extract gives the group as its own assembly with the member order and plain names
        let ex = extract_sub(&asm, jv::s(&g, "id")).unwrap_or(Value::Null);
        assert_eq!(jv::arr(ex.get("instances")).len(), 1);
        assert_eq!(jv::s(&ex["instances"][0], "name"), "A");
        assert!(ex["instances"][0].get("sub").is_none());
        assert_eq!(jv::s(&ex, "name"), "Sub");
        // a copy is another group with the same content
        let c = copy_sub(&mut asm, jv::s(&g, "id"), Some(&crate::vec::translation([5.0, 0.0, 0.0]))).unwrap_or(Value::Null);
        assert!(jv::s(&c, "id") != jv::s(&g, "id"));
        assert_eq!(jv::arr(asm.get("instances")).len(), 2);
        assert_eq!(jv::s(&c, "name"), "Sub<2>");
        // updating with the same file changes nothing; a new instance is added
        let r = update_sub(&mut asm, jv::s(&g, "id"), &src).unwrap_or(Value::Null);
        assert_eq!((jv::truthy(r.get("changed")), jv::n(&r, "added"), jv::n(&r, "removed")), (false, 0.0, 0.0));
        let mut src2 = src.clone();
        jv::set(
            &mut src2,
            "instances",
            serde_json::json!([
                {"id":"i1","part":"p1","name":"A","place": jv::nums(&ident)},
                {"id":"i2","part":"p1","name":"B","place": jv::nums(&crate::vec::translation([2.0,0.0,0.0]))}
            ]),
        );
        let r = update_sub(&mut asm, jv::s(&g, "id"), &src2).unwrap_or(Value::Null);
        assert_eq!((jv::truthy(r.get("changed")), jv::n(&r, "added"), jv::n(&r, "removed")), (true, 1.0, 0.0));
        assert_eq!(sub_members(&asm, jv::s(&g, "id")).len(), 2);
        // an inner group cannot be updated; an empty source is refused
        let mut inner = asm.clone();
        jv::set(
            &mut inner,
            "subs",
            serde_json::json!([{"id":"g1","name":"G","parent":"g2","root":"i1","ties":{}},{"id":"g2","name":"P","parent":null,"root":"i1","ties":{}}]),
        );
        assert!(update_sub(&mut inner, "g1", &src).is_err());
        let empty = crate::asm::new_assembly("Empty");
        assert!(insert_sub(&mut asm, &empty, None, false, "").is_err());
    }
}
