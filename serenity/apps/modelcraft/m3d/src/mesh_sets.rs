//! mesh/sets.js (0.14): named selection sets kept with a mesh as attribute layer `set.<v|e|f>.<name>`. Ported from
//! `modelcraft-v0.14.0/app/mesh/sets.js`: cleanName, listSets, members, createSet, assignSet, addToSet, takeFromSet,
//! deleteSet, renameSet, dropEmpty.

use crate::mesh_ws::{AttrType, Domain, Mesh};

pub const MAX_NAME: usize = 48;

#[derive(Clone, Debug, PartialEq)]
pub struct SetInfo {
    pub name: String,
    pub kind: &'static str,
    pub attr: String,
    pub count: usize,
}

/// `cleanName(text)`: lowercase, spaces to '-', letters/digits/-_.: only, first char a letter/digit, at most 48.
pub fn clean_name(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut s = String::new();
    let mut last_space = false;
    for c in lower.trim().chars() {
        if c.is_whitespace() {
            if !last_space {
                s.push('-');
            }
            last_space = true;
        } else {
            last_space = false;
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-') {
                s.push(c);
            }
        }
    }
    let s = s.trim_start_matches(|c: char| !c.is_ascii_alphanumeric()).to_string();
    s.chars().take(MAX_NAME).collect()
}

fn kind_letter(kind: &str) -> Option<char> {
    match kind {
        "vert" | "vertex" => Some('v'),
        "edge" => Some('e'),
        "face" => Some('f'),
        _ => None,
    }
}
fn letter_kind(c: char) -> Option<&'static str> {
    match c {
        'v' => Some("vert"),
        'e' => Some("edge"),
        'f' => Some("face"),
        _ => None,
    }
}
fn domain_of(kind: &str) -> Domain {
    match kind {
        "vert" => Domain::Vertex,
        "edge" => Domain::Edge,
        _ => Domain::Face,
    }
}
fn alive(m: &Mesh, kind: &str, i: usize) -> bool {
    match kind {
        "vert" => i < m.nv && !m.vert_dead(i as i32),
        "edge" => i < m.nh && !m.he_dead(i as i32) && m.edge_of(i as i32) == i as i32,
        _ => i < m.nf && !m.face_dead(i as i32),
    }
}
fn size_of(m: &Mesh, kind: &str) -> usize {
    match kind {
        "vert" => m.nv,
        "edge" => m.nh,
        _ => m.nf,
    }
}
fn parse_attr(attr: &str) -> Option<(char, String)> {
    let rest = attr.strip_prefix("set.")?;
    let mut it = rest.chars();
    let c = it.next()?;
    if it.next()? != '.' {
        return None;
    }
    let name: String = it.collect();
    if name.is_empty() || letter_kind(c).is_none() {
        return None;
    }
    Some((c, name))
}
fn attr_val(m: &Mesh, attr: &str, i: usize) -> f64 {
    m.get_attr(attr, i).and_then(|v| v.first().copied()).unwrap_or(0.0)
}

/// `listSets(m)` sorted by name.
pub fn list_sets(m: &Mesh) -> Vec<SetInfo> {
    let mut out = Vec::new();
    for attr in m.attr_names() {
        let Some((c, name)) = parse_attr(&attr) else { continue };
        let kind = letter_kind(c).unwrap_or("vert");
        let mut count = 0usize;
        for i in 0..size_of(m, kind) {
            if attr_val(m, &attr, i) != 0.0 && alive(m, kind, i) {
                count += 1;
            }
        }
        out.push(SetInfo { name, kind, attr, count });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}
fn find(m: &Mesh, name: &str) -> Option<SetInfo> {
    list_sets(m).into_iter().find(|s| s.name == name)
}
/// `members(m, name)`: the live ids of the set; "set_missing" when there is no such set.
pub fn members(m: &Mesh, name: &str) -> Result<Vec<usize>, &'static str> {
    let s = find(m, name).ok_or("set_missing")?;
    let mut out = Vec::new();
    for i in 0..size_of(m, s.kind) {
        if attr_val(m, &s.attr, i) != 0.0 && alive(m, s.kind, i) {
            out.push(i);
        }
    }
    Ok(out)
}
fn put(m: &mut Mesh, attr: &str, kind: &str, ids: &[usize], val: bool) -> Result<(), &'static str> {
    let v = if val { 1.0 } else { 0.0 };
    for &i in ids {
        if !alive(m, kind, i) {
            continue;
        }
        if (attr_val(m, attr, i) != 0.0) != val {
            m.set_attr(attr, i as i32, &[v])?;
        }
    }
    Ok(())
}
/// `createSet(m, name, kind, ids)` → the cleaned name.
pub fn create_set(m: &mut Mesh, name: &str, kind: &str, ids: &[usize]) -> Result<String, &'static str> {
    let n = clean_name(name);
    if n.is_empty() {
        return Err("set_name");
    }
    let Some(letter) = kind_letter(kind) else { return Err("bad") };
    if find(m, &n).is_some() {
        return Err("set_exists");
    }
    let kindn = letter_kind(letter).unwrap_or("vert");
    let attr = format!("set.{}.{}", letter, n);
    m.add_attr(&attr, domain_of(kindn), 1, AttrType::I32, 0.0)?;
    put(m, &attr, kindn, ids, true)?;
    Ok(n)
}
/// `assignSet(m, name, ids)`: clear the set first, then put ids.
pub fn assign_set(m: &mut Mesh, name: &str, ids: &[usize]) -> Result<(), &'static str> {
    let s = find(m, name).ok_or("set_missing")?;
    for i in 0..size_of(m, s.kind) {
        if attr_val(m, &s.attr, i) != 0.0 {
            m.set_attr(&s.attr, i as i32, &[0.0])?;
        }
    }
    put(m, &s.attr, s.kind, ids, true)
}
pub fn add_to_set(m: &mut Mesh, name: &str, ids: &[usize]) -> Result<(), &'static str> {
    let s = find(m, name).ok_or("set_missing")?;
    put(m, &s.attr, s.kind, ids, true)
}
pub fn take_from_set(m: &mut Mesh, name: &str, ids: &[usize]) -> Result<(), &'static str> {
    let s = find(m, name).ok_or("set_missing")?;
    put(m, &s.attr, s.kind, ids, false)
}
pub fn delete_set(m: &mut Mesh, name: &str) -> Result<(), &'static str> {
    let s = find(m, name).ok_or("set_missing")?;
    m.remove_attr(&s.attr);
    Ok(())
}
/// `renameSet(m, from, to)` → the cleaned name; same name is a no-op; an existing target is set_exists.
pub fn rename_set(m: &mut Mesh, from: &str, to: &str) -> Result<String, &'static str> {
    let s = find(m, from).ok_or("set_missing")?;
    let n = clean_name(to);
    if n.is_empty() {
        return Err("set_name");
    }
    if n == from {
        return Ok(n);
    }
    if find(m, &n).is_some() {
        return Err("set_exists");
    }
    let ids = members(m, from)?;
    m.remove_attr(&s.attr);
    create_set(m, &n, s.kind, &[])?;
    let t = find(m, &n).ok_or("set_missing")?;
    put(m, &t.attr, t.kind, &ids, true)?;
    Ok(n)
}
/// `dropEmpty(m)`: remove sets with no live members → their names.
pub fn drop_empty(m: &mut Mesh) -> Vec<String> {
    let mut gone = Vec::new();
    for s in list_sets(m) {
        if s.count == 0 {
            m.remove_attr(&s.attr);
            gone.push(s.name);
        }
    }
    gone
}
