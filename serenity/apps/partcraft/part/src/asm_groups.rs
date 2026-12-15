//! asm-groups.js — rigid groups: any number of parts locked together so they move as one (0.14 MW.366).
//! `asm.groups = [{ id: 'k<n>', name, parts: [instance ids] (the first is the reference part), rel: { <inst>: <16 matrix> } }]`.
//! A part is in at most one group; the solver treats a group as one body.

use crate::i18n::{F, t};
use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const MAX_GROUPS: usize = 2000;

fn num(v: Option<&Value>) -> bool {
    jv::as_num(v).is_some_and(|x| x.is_finite() && x.abs() < 1e9)
}
fn clean(s: &str, max: usize) -> String {
    js::slice16(&js::trim(&js::strip_ctrl(s)), max)
}
fn inv(m: &[f64; 16]) -> [f64; 16] {
    [
        m[0],
        m[4],
        m[8],
        0.0,
        m[1],
        m[5],
        m[9],
        0.0,
        m[2],
        m[6],
        m[10],
        0.0,
        -(m[0] * m[12] + m[1] * m[13] + m[2] * m[14]),
        -(m[4] * m[12] + m[5] * m[13] + m[6] * m[14]),
        -(m[8] * m[12] + m[9] * m[13] + m[10] * m[14]),
        1.0,
    ]
}
fn m4(v: &Value) -> Option<[f64; 16]> {
    let a = v.as_array()?;
    if a.len() != 16 {
        return None;
    }
    let mut out = [0.0; 16];
    for (i, x) in a.iter().enumerate() {
        out[i] = jv::as_num(Some(x))?;
    }
    Some(out)
}
fn inst_of<'a>(asm: &'a Value, id: &str) -> Option<&'a Value> {
    jv::arr(asm.get("instances")).iter().find(|i| jv::is_str(i.get("id"), id))
}
fn inst_mut<'a>(asm: &'a mut Value, id: &str) -> Option<&'a mut Value> {
    asm.get_mut("instances").and_then(Value::as_array_mut)?.iter_mut().find(|i| jv::is_str(i.get("id"), id))
}

/// `groupById(asm, id)`.
pub fn group_by_id<'a>(asm: &'a Value, id: &str) -> Option<&'a Value> {
    jv::arr(asm.get("groups")).iter().find(|g| jv::is_str(g.get("id"), id))
}
/// `groupOf(asm, instId)`.
pub fn group_of<'a>(asm: &'a Value, inst_id: &str) -> Option<&'a Value> {
    jv::arr(asm.get("groups")).iter().find(|g| jv::arr(g.get("parts")).iter().any(|p| p.as_str() == Some(inst_id)))
}
/// `groupMembers(asm, gid)`: the group's existing instances.
pub fn group_members<'a>(asm: &'a Value, gid: &str) -> Vec<&'a Value> {
    group_by_id(asm, gid)
        .map(|g| jv::arr(g.get("parts")).iter().filter_map(|p| inst_of(asm, p.as_str().unwrap_or(""))).collect())
        .unwrap_or_default()
}

/// `groupTies(asm)`: the rigid ties of every group.
pub fn group_ties(asm: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    if jv::arr(asm.get("groups")).is_empty() {
        return out;
    }
    let have: HashSet<String> = jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "id").to_string()).collect();
    for g in jv::arr(asm.get("groups")) {
        let parts = jv::arr(g.get("parts"));
        let Some(root) = parts.first().and_then(Value::as_str) else { continue };
        if !have.contains(root) {
            continue;
        }
        for id in parts.iter().skip(1).filter_map(|p| p.as_str()) {
            if have.contains(id)
                && let Some(rel) = g.get("rel").and_then(|r| r.get(id))
            {
                out.push(jv::obj(vec![
                    ("id", format!("grp:{}:{id}", jv::s(g, "id")).into()),
                    ("a", root.into()),
                    ("b", id.into()),
                    ("rel", rel.clone()),
                    ("group", jv::s(g, "id").into()),
                    ("name", jv::s(g, "name").into()),
                ]));
            }
        }
    }
    out
}

/// `heldTies(asm)`: sub-assembly ties, then group ties.
pub fn held_ties(asm: &Value) -> Vec<Value> {
    if jv::arr(asm.get("subs")).is_empty() && jv::arr(asm.get("groups")).is_empty() {
        return Vec::new();
    }
    let mut out = crate::asm_sub::sub_ties(asm);
    out.extend(group_ties(asm));
    out
}

/// `heldJointIds(asm)`: the joints between two parts of one group (kept, skipped by the solver).
pub fn held_joint_ids(asm: &Value) -> HashSet<String> {
    let mut out = HashSet::new();
    if jv::arr(asm.get("groups")).is_empty() {
        return out;
    }
    let mut of: HashMap<String, String> = HashMap::new();
    for g in jv::arr(asm.get("groups")) {
        for id in jv::arr(g.get("parts")).iter().filter_map(|p| p.as_str()) {
            of.insert(id.to_string(), jv::s(g, "id").to_string());
        }
    }
    for j in jv::arr(asm.get("joints")) {
        let a = of.get(jv::s(j.get("a").unwrap_or(&Value::Null), "inst"));
        if let Some(a) = a {
            let b = of.get(jv::s(j.get("b").unwrap_or(&Value::Null), "inst"));
            if b == Some(a) {
                out.insert(jv::s(j, "id").to_string());
            }
        }
    }
    out
}

fn next_id(asm: &mut Value) -> String {
    let s = jv::n(asm, "seq");
    jv::set(asm, "seq", jv::num(s + 1.0));
    format!("k{}", js::num_str(s))
}
fn free_name(asm: &Value, name: &str) -> Result<String, String> {
    let used: HashSet<String> = jv::arr(asm.get("groups")).iter().map(|g| jv::s(g, "name").to_lowercase()).collect();
    let n = clean(name, 60);
    if !n.is_empty() {
        if used.contains(&n.to_lowercase()) {
            return Err(t("mw366.err_name_used", &[("name", F::from(n))]));
        }
        return Ok(n);
    }
    let mut k = jv::arr(asm.get("groups")).len() + 1;
    loop {
        let s = t("mw366.default_name", &[("n", F::from(k))]);
        if !used.contains(&s.to_lowercase()) {
            return Ok(s);
        }
        k += 1;
    }
}
fn check(asm: &Value, ids: &[String]) -> Result<(), String> {
    for id in ids {
        let Some(i) = inst_of(asm, id) else { return Err(t("model.assembly.no_part", &[])) };
        if jv::truthy(i.get("pat")) || jv::truthy(i.get("mir")) || jv::truthy(i.get("hs")) {
            return Err(t("mw366.err_copy", &[("name", F::from(jv::s(i, "name")))]));
        }
        if let Some(g) = group_of(asm, id) {
            return Err(t("mw366.err_in_group", &[("name", F::from(jv::s(i, "name"))), ("group", F::from(jv::s(g, "name")))]));
        }
    }
    Ok(())
}
fn place_m(world: Option<&HashMap<String, [f64; 16]>>, i: &Value) -> [f64; 16] {
    if let Some(w) = world.and_then(|w| w.get(jv::s(i, "id"))) {
        return *w;
    }
    m4(i.get("place").unwrap_or(&Value::Null)).unwrap_or([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0])
}
/// `makeGroup(asm, ids, world, name)`: locks two or more parts as they sit now.
pub fn make_group(asm: &mut Value, ids: &[String], world: Option<&HashMap<String, [f64; 16]>>, name: &str) -> Result<Value, String> {
    let mut list: Vec<String> = Vec::new();
    for id in ids {
        if !list.contains(id) {
            list.push(id.clone());
        }
    }
    if list.len() < 2 {
        return Err(t("mw366.err_two", &[]));
    }
    if jv::arr(asm.get("groups")).len() >= MAX_GROUPS {
        return Err(t("mw366.err_many", &[("max", F::from(MAX_GROUPS))]));
    }
    check(asm, &list)?;
    let order: Vec<String> = jv::arr(asm.get("instances"))
        .iter()
        .filter(|i| list.iter().any(|x| x == jv::s(i, "id")))
        .map(|i| jv::s(i, "id").to_string())
        .collect();
    let nm = free_name(asm, name)?;
    let ref_i = inst_of(asm, &order[0]).cloned().unwrap_or(Value::Null);
    let ref_inv = inv(&place_m(world, &ref_i));
    let mut rel = jv::Obj::new();
    for id in order.iter().skip(1) {
        let i = inst_of(asm, id).cloned().unwrap_or(Value::Null);
        let m = crate::vec::mat_mul(&ref_inv, &place_m(world, &i));
        rel.insert(id.clone(), jv::nums(&m));
    }
    let id = next_id(asm);
    let g = jv::obj(vec![("id", id.into()), ("name", nm.into()), ("parts", jv::strs(&order)), ("rel", Value::Object(rel))]);
    if let Some(arr) = asm.get_mut("groups").and_then(Value::as_array_mut) {
        arr.push(g.clone());
    } else if let Some(o) = asm.as_object_mut() {
        o.insert("groups".into(), Value::Array(vec![g.clone()]));
    }
    Ok(g)
}

/// `addToGroup(asm, gid, ids, world)`.
pub fn add_to_group(asm: &mut Value, gid: &str, ids: &[String], world: Option<&HashMap<String, [f64; 16]>>) -> Result<Value, String> {
    let Some(g) = group_by_id(asm, gid).cloned() else { return Err(t("mw366.err_gone", &[])) };
    let parts = jv::arr(g.get("parts")).iter().filter_map(|p| p.as_str()).map(str::to_string).collect::<Vec<_>>();
    let mut add: Vec<String> = Vec::new();
    for id in ids {
        if !parts.contains(id) && !add.contains(id) {
            add.push(id.clone());
        }
    }
    if add.is_empty() {
        return Ok(g);
    }
    check(asm, &add)?;
    let root = inst_of(asm, &parts[0]).cloned().unwrap_or(Value::Null);
    let inv_root = inv(&place_m(world, &root));
    let mut new_parts = parts.clone();
    let mut rel = g.get("rel").and_then(Value::as_object).cloned().unwrap_or_default();
    for id in &add {
        let i = inst_of(asm, id).cloned().unwrap_or(Value::Null);
        rel.insert(id.clone(), jv::nums(&crate::vec::mat_mul(&inv_root, &place_m(world, &i))));
        new_parts.push(id.clone());
    }
    let mut out = g.clone();
    jv::set(&mut out, "parts", jv::strs(&new_parts));
    jv::set(&mut out, "rel", Value::Object(rel));
    if let Some(arr) = asm.get_mut("groups").and_then(Value::as_array_mut)
        && let Some(slot) = arr.iter_mut().find(|x| jv::is_str(x.get("id"), gid))
    {
        *slot = out.clone();
    }
    Ok(out)
}

/// `dissolveGroup(asm, gid, world)`: the parts stay where they are and become ordinary parts.
pub fn dissolve_group(asm: &mut Value, gid: &str, world: Option<&HashMap<String, [f64; 16]>>) {
    let Some(g) = group_by_id(asm, gid).cloned() else { return };
    let ids: Vec<String> = jv::arr(g.get("parts")).iter().filter_map(|p| p.as_str()).map(str::to_string).collect();
    for id in &ids {
        if let Some(w) = world.and_then(|w| w.get(id))
            && let Some(i) = inst_mut(asm, id)
        {
            jv::set(i, "place", jv::nums(w));
        }
    }
    if let Some(arr) = asm.get_mut("groups").and_then(Value::as_array_mut) {
        arr.retain(|x| !jv::is_str(x.get("id"), gid));
        if arr.is_empty() {
            jv::del(asm, "groups");
        }
    }
}

/// `removeFromGroup(asm, gid, ids, world)`: a group left with fewer than two parts is dissolved (none returned).
pub fn remove_from_group(
    asm: &mut Value,
    gid: &str,
    ids: &[String],
    world: Option<&HashMap<String, [f64; 16]>>,
) -> Result<Option<Value>, String> {
    let Some(g) = group_by_id(asm, gid).cloned() else { return Err(t("mw366.err_gone", &[])) };
    let out: HashSet<String> = ids.iter().cloned().collect();
    let was: Vec<String> = jv::arr(g.get("parts")).iter().filter_map(|p| p.as_str()).map(str::to_string).collect();
    if !was.iter().any(|id| out.contains(id)) {
        return Ok(Some(g));
    }
    let keep: Vec<String> = was.iter().filter(|id| !out.contains(*id)).cloned().collect();
    for id in &was {
        if out.contains(id)
            && let Some(w) = world.and_then(|w| w.get(id))
            && let Some(i) = inst_mut(asm, id)
        {
            jv::set(i, "place", jv::nums(w));
        }
    }
    if keep.len() < 2 {
        dissolve_group(asm, gid, world);
        return Ok(None);
    }
    let old_rel = g.get("rel").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut rel = jv::Obj::new();
    if keep[0] != was[0] {
        let base =
            old_rel.get(&keep[0]).and_then(m4).unwrap_or([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
        let binv = inv(&base);
        for id in keep.iter().skip(1) {
            let m =
                old_rel.get(id).and_then(m4).unwrap_or([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
            rel.insert(id.clone(), jv::nums(&crate::vec::mat_mul(&binv, &m)));
        }
    } else {
        for (k, v) in old_rel {
            if !out.contains(&k) {
                rel.insert(k, v);
            }
        }
    }
    let mut g2 = g.clone();
    jv::set(&mut g2, "parts", jv::strs(&keep));
    jv::set(&mut g2, "rel", Value::Object(rel));
    if let Some(arr) = asm.get_mut("groups").and_then(Value::as_array_mut)
        && let Some(slot) = arr.iter_mut().find(|x| jv::is_str(x.get("id"), gid))
    {
        *slot = g2.clone();
    }
    Ok(Some(g2))
}

/// `renameGroup(asm, gid, name)`.
pub fn rename_group(asm: &mut Value, gid: &str, name: &str) -> Result<(), String> {
    let Some(g) = group_by_id(asm, gid) else { return Ok(()) };
    let to = clean(name, 60);
    if to.is_empty() || to == jv::s(g, "name") {
        return Ok(());
    }
    if jv::arr(asm.get("groups")).iter().any(|x| !jv::is_str(x.get("id"), gid) && jv::s(x, "name").to_lowercase() == to.to_lowercase()) {
        return Err(t("mw366.err_name_used", &[("name", F::from(to))]));
    }
    if let Some(arr) = asm.get_mut("groups").and_then(Value::as_array_mut)
        && let Some(x) = arr.iter_mut().find(|x| jv::is_str(x.get("id"), gid))
    {
        jv::set(x, "name", to.into());
    }
    Ok(())
}

/// `dropFromGroups(asm)`: instances gone from the assembly leave their groups; a group under two parts goes; a new
/// reference part is measured from.
pub fn drop_from_groups(asm: &mut Value) {
    if asm.get("groups").is_none() {
        return;
    }
    let have: HashSet<String> = jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "id").to_string()).collect();
    let mut out: Vec<Value> = Vec::new();
    for g in jv::arr(asm.get("groups")).to_vec() {
        let old_parts: Vec<String> = jv::arr(g.get("parts")).iter().filter_map(|p| p.as_str()).map(str::to_string).collect();
        let keep: Vec<String> = old_parts.iter().filter(|id| have.contains(*id)).cloned().collect();
        if keep.len() < 2 {
            continue;
        }
        let mut g2 = g.clone();
        if keep.len() != old_parts.len() {
            let old_rel = g.get("rel").and_then(Value::as_object).cloned().unwrap_or_default();
            let mut rel = jv::Obj::new();
            if keep[0] != old_parts[0] {
                let base = old_rel
                    .get(&keep[0])
                    .and_then(m4)
                    .unwrap_or([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
                let binv = inv(&base);
                for id in keep.iter().skip(1) {
                    let m = old_rel
                        .get(id)
                        .and_then(m4)
                        .unwrap_or([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
                    rel.insert(id.clone(), jv::nums(&crate::vec::mat_mul(&binv, &m)));
                }
            } else {
                for (k, v) in old_rel {
                    if keep.contains(&k) {
                        rel.insert(k, v);
                    }
                }
            }
            jv::set(&mut g2, "rel", Value::Object(rel));
            jv::set(&mut g2, "parts", jv::strs(&keep));
        }
        out.push(g2);
    }
    if out.is_empty() {
        jv::del(asm, "groups");
    } else {
        jv::set(asm, "groups", Value::Array(out));
    }
}

/// `readGroups(raw, asm, take)`: the untrusted rigid groups (`mw366.err_file` on a part gone / already used).
pub fn read_groups(
    raw: Option<&Value>,
    asm: &Value,
    take: &mut dyn FnMut(Option<&Value>, char) -> Result<String, String>,
) -> Result<Vec<Value>, String> {
    let Some(raw) = raw.filter(|r| !r.is_null()) else { return Ok(Vec::new()) };
    let bad = || t("mw366.err_file", &[]);
    let Some(arr) = raw.as_array().filter(|a| a.len() <= MAX_GROUPS) else { return Err(bad()) };
    let have: HashSet<String> = jv::arr(asm.get("instances")).iter().map(|i| jv::s(i, "id").to_string()).collect();
    let mut used: HashSet<String> = HashSet::new();
    let mut out: Vec<Value> = Vec::new();
    for g in arr {
        let parts_raw = g.get("parts").and_then(Value::as_array).filter(|p| (2..=5000).contains(&p.len())).ok_or_else(bad)?;
        let id = take(g.get("id"), 'k')?;
        let mut parts: Vec<Value> = Vec::new();
        for p in parts_raw {
            let Some(pid) = p.as_str() else { return Err(bad()) };
            if !have.contains(pid) || used.contains(pid) {
                return Err(bad());
            }
            used.insert(pid.to_string());
            parts.push(pid.into());
        }
        let mut rel = jv::Obj::new();
        for p in parts.iter().skip(1) {
            let pid = p.as_str().unwrap_or("");
            let m = g.get("rel").and_then(|r| r.get(pid));
            let ok = m.and_then(Value::as_array).is_some_and(|a| a.len() == 16 && a.iter().all(|x| num(Some(x))));
            if !ok {
                return Err(bad());
            }
            rel.insert(pid.to_string(), m.cloned().unwrap_or(Value::Null));
        }
        let name = clean(g.get("name").and_then(Value::as_str).unwrap_or(""), 80);
        let name = if name.is_empty() { id.clone() } else { name };
        out.push(jv::obj(vec![("id", id.into()), ("name", name.into()), ("parts", Value::Array(parts)), ("rel", Value::Object(rel))]));
    }
    Ok(out)
}

/// `carryGroups(asm, src, instMap)`: a sub-assembly put in keeps its source's groups, with the instance ids here.
pub fn carry_groups(asm: &mut Value, src: &Value, inst_map: &HashMap<String, String>) -> Result<(), String> {
    for g in jv::arr(src.get("groups")) {
        let parts: Vec<String> =
            jv::arr(g.get("parts")).iter().map(|p| inst_map.get(jv::s(p, "id")).cloned().unwrap_or_default()).collect();
        if parts.iter().any(String::is_empty) {
            continue;
        }
        let mut rel = jv::Obj::new();
        if let Some(r) = g.get("rel").and_then(Value::as_object) {
            for (id, m) in r {
                if let Some(to) = inst_map.get(id) {
                    rel.insert(to.clone(), m.clone());
                }
            }
        }
        let used: HashSet<String> = jv::arr(asm.get("groups")).iter().map(|x| jv::s(x, "name").to_lowercase()).collect();
        let mut name = jv::s(g, "name").to_string();
        let mut n = 2;
        while used.contains(&name.to_lowercase()) {
            name = format!("{} ({n})", clean(&jv::s(g, "name"), 70));
            n += 1;
        }
        let id = next_id(asm);
        let g2 = jv::obj(vec![("id", id.into()), ("name", name.into()), ("parts", jv::strs(&parts)), ("rel", Value::Object(rel))]);
        if let Some(arr) = asm.get_mut("groups").and_then(Value::as_array_mut) {
            arr.push(g2);
        } else if let Some(o) = asm.as_object_mut() {
            o.insert("groups".into(), Value::Array(vec![g2]));
        }
    }
    Ok(())
}

/// `groupsOfSub(asm, ids)`: the groups whose every part is in `ids` (a sub-assembly extracted).
pub fn groups_of_sub(asm: &Value, ids: &HashSet<String>) -> Vec<Value> {
    jv::arr(asm.get("groups"))
        .iter()
        .filter(|g| jv::arr(g.get("parts")).iter().all(|p| p.as_str().is_some_and(|id| ids.contains(id))))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn rigid_groups_make_add_remove_read_and_drop_like_the_js() {
        let ident = crate::vec::translation([0.0, 0.0, 0.0]);
        let mut asm = json!({"seq": 3, "instances": [
            {"id":"i1","part":"p1","name":"A","place": jv::nums(&ident)},
            {"id":"i2","part":"p1","name":"B","place": jv::nums(&crate::vec::translation([2.0,0.0,0.0]))},
            {"id":"i3","part":"p1","name":"C","place": jv::nums(&crate::vec::translation([4.0,0.0,0.0]))}
        ], "joints":[{"id":"j1","type":"rigid","a":{"inst":"i1"},"b":{"inst":"i3"}}]});
        let g = make_group(&mut asm, &["i1".into(), "i2".into(), "i3".into()], None, "Body").unwrap_or(Value::Null);
        assert_eq!((jv::s(&g, "id"), jv::s(&g, "name")), ("k3", "Body"));
        assert_eq!(jv::arr(g.get("parts")).len(), 3);
        assert!((jv::arr(g.get("rel").and_then(|r| r.get("i2"))).get(12).and_then(Value::as_f64).unwrap_or(0.0) - 2.0).abs() < 1e-9);
        assert!(make_group(&mut asm, &["i1".into(), "i2".into()], None, "X").is_err(), "already in a group");
        assert!(make_group(&mut asm, &["i1".into()], None, "X").is_err());
        assert_eq!(held_joint_ids(&asm).len(), 1);
        assert_eq!(group_ties(&asm).len(), 2);
        assert_eq!(held_ties(&asm).len(), 2);
        // read: a group across missing / reused parts and a bad matrix are refused
        let mut n = 0usize;
        let mut take = |_id: Option<&Value>, p: char| {
            n += 1;
            Ok(format!("{p}{n}"))
        };
        let raw = json!([{"id":"k9","name":" ","parts":["i1","i2"],"rel":{"i2": jv::nums(&crate::vec::translation([1.0,0.0,0.0]))}}]);
        let got = read_groups(Some(&raw), &asm, &mut take).unwrap_or_default();
        assert_eq!((jv::s(&got[0], "id"), jv::s(&got[0], "name")), ("k1", "k1"));
        assert!(read_groups(Some(&json!([{"id":"k1","parts":["i1","i9"],"rel":{}}])), &asm, &mut take).is_err());
        // add a fourth; remove the reference -> measured from the new first; dropping a part refilters
        jv::set(
            &mut asm,
            "instances",
            json!([{"id":"i1","part":"p1","name":"A","place": jv::nums(&ident)},{"id":"i2","part":"p1","name":"B","place": jv::nums(&crate::vec::translation([2.0,0.0,0.0]))},{"id":"i3","part":"p1","name":"C","place": jv::nums(&crate::vec::translation([4.0,0.0,0.0]))}]),
        );
        remove_from_group(&mut asm, "k3", &["i1".into()], None).unwrap_or(None);
        let g2 = group_by_id(&asm, "k3").cloned().unwrap_or(Value::Null);
        assert_eq!(jv::arr(g2.get("parts")).first().and_then(Value::as_str), Some("i2"), "{g2}");
        // drop i2: the group is left with one part and goes
        let mut a3 = asm.clone();
        let insts: Vec<Value> = jv::arr(a3.get("instances")).iter().filter(|i| !jv::is_str(i.get("id"), "i2")).cloned().collect();
        jv::set(&mut a3, "instances", Value::Array(insts));
        drop_from_groups(&mut a3);
        assert!(a3.get("groups").is_none());
    }
}
