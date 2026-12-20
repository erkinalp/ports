//! view-folders.js (MW.75) — folders of your own for views in the project browser: clean folders (names, unknown
//! keys, loops, extra depth dropped), the folder tree with unfiled views, subtree ids, and the operations that write
//! the project's `CadCraft_ViewFolders` pset (one IfcText per folder "folder-<n>": JSON { name, parent, order, views }):
//! add, rename, delete (views go back to no folder), move a view, move a folder, plus `dropViewsIn` and
//! `placeBesideIn` for the delete and duplicate ops. No DOM (the JavaScript 0.14.0 `app/view-folders.js`).

#![allow(
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::indexing_slicing,
    clippy::too_many_arguments
)]

use std::collections::{HashMap, HashSet};

use cc_io_ifc::model::Id;
use serde_json::{Map, Value as J};

use crate::api::R;
use crate::draw::writer::{W, row};
use crate::js::{self, num_str, str_num};
use crate::wapi::P;

pub const FOLDERS_PSET: &str = "CadCraft_ViewFolders";
pub const MAX_DEPTH: i32 = 3;
pub const MAX_FOLDERS: usize = 200;
pub const MAX_NAME: usize = 60;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub parent: Option<String>,
    pub order: f64,
    pub views: Vec<String>,
}
impl Folder {
    pub fn json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), jstr(&self.id));
        m.insert("name".into(), jstr(&self.name));
        m.insert(
            "parent".into(),
            match &self.parent {
                Some(p) => jstr(p),
                None => J::Null,
            },
        );
        m.insert("order".into(), jnum(self.order));
        m.insert("views".into(), J::Array(self.views.iter().map(|k| jstr(k)).collect()));
        J::Object(m)
    }
}

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn sval(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}
fn js_number(v: Option<&J>) -> f64 {
    match v {
        None => f64::NAN,
        Some(J::Null) => 0.0,
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => str_num(s),
        Some(J::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(_) => f64::NAN,
    }
}

fn digits_after<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(prefix)?;
    if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) { Some(rest) } else { None }
}

fn valid_guid22(s: &str) -> bool {
    let cs: Vec<char> = s.chars().collect();
    cs.len() == 22 && cs.iter().all(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$')
}

/// `isFolderViewKey(k)`: `plan:<guid>`, `rcp:<guid>`, `section:<guid>`, `callout:callout-<n>`,
/// `elevation:north|east|south|west`, `drafting:drafting-<n>`.
pub fn is_folder_view_key(k: &str) -> bool {
    if let Some(rest) = k.strip_prefix("plan:").or_else(|| k.strip_prefix("rcp:")).or_else(|| k.strip_prefix("section:")) {
        return valid_guid22(rest);
    }
    if digits_after(k, "callout:callout-").is_some() {
        return true;
    }
    if digits_after(k, "drafting:drafting-").is_some() {
        return true;
    }
    if let Some(rest) = k.strip_prefix("elevation:") {
        return matches!(rest, "north" | "east" | "south" | "west");
    }
    false
}

/// `cleanFolderName`: control characters to spaces, whitespace folded, trimmed, cut to 60.
pub fn clean_folder_name(v: Option<&J>) -> String {
    let s = sval(v);
    let mut out = String::new();
    for c in s.chars() {
        let u = c as u32;
        if u <= 0x1f || u == 0x7f {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect()
}

fn num_of(id: &str) -> f64 {
    let cs: Vec<char> = id.chars().collect();
    let mut i = cs.len();
    while i > 0 && cs[i - 1].is_ascii_digit() {
        i -= 1;
    }
    if i == cs.len() {
        return 0.0;
    }
    let s: String = cs[i..].iter().collect();
    str_num(&s)
}

fn is_folder_id(id: &str) -> bool {
    digits_after(id, "folder-").is_some()
}

/// `cleanFolders(raw)`: untrusted folders (an array of `{id, name, parent, order, views}` or an id → entry object).
pub fn clean_folders(raw: &J) -> Vec<Folder> {
    let list: Vec<J> = if let Some(a) = raw.as_array() {
        a.clone()
    } else if let Some(o) = raw.as_object() {
        o.iter()
            .map(|(id, v)| {
                let mut m = match v {
                    J::Object(x) => x.clone(),
                    _ => Map::new(),
                };
                m.insert("id".into(), jstr(id));
                J::Object(m)
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut by: Vec<Folder> = Vec::new();
    for f in &list {
        let id = sval(f.get("id"));
        if !is_folder_id(&id) || by.iter().any(|x| x.id == id) {
            continue;
        }
        let name = clean_folder_name(f.get("name"));
        if name.is_empty() {
            continue;
        }
        let parent = match f.get("parent") {
            Some(J::String(s)) => Some(s.clone()),
            _ => None,
        };
        let on = js_number(f.get("order"));
        let order = if on.is_finite() { on } else { 0.0 };
        let views = f.get("views").and_then(J::as_array).map(|a| a.iter().map(|x| sval(Some(x))).collect()).unwrap_or_default();
        by.push(Folder { id, name, parent, order, views });
        if by.len() >= MAX_FOLDERS {
            break;
        }
    }
    let depth_of = |folders: &[Folder], id: &str| -> i32 {
        let mut d = 1i32;
        let mut cur_id = id.to_string();
        let mut seen: HashSet<String> = HashSet::new();
        seen.insert(cur_id.clone());
        loop {
            let cur = match folders.iter().find(|f| f.id == cur_id) {
                Some(c) => c,
                None => return -1,
            };
            let Some(par) = cur.parent.clone() else { return d };
            let Some(p) = folders.iter().find(|f| f.id == par) else { return -1 };
            if seen.contains(&p.id) {
                return -1;
            }
            seen.insert(p.id.clone());
            d += 1;
            cur_id = p.id.clone();
        }
    };
    // a missing parent, a loop or more than three levels: the folder goes to the top
    let ids: Vec<String> = by.iter().map(|f| f.id.clone()).collect();
    for id in &ids {
        if depth_of(&by, id) == -1 {
            if let Some(f) = by.iter_mut().find(|f| f.id == *id) {
                f.parent = None;
            }
        }
    }
    let mut sorted_ids: Vec<String> = by.iter().map(|f| f.id.clone()).collect();
    sorted_ids.sort_by_key(|id| depth_of(&by, id));
    for id in sorted_ids {
        if depth_of(&by, &id) > MAX_DEPTH {
            if let Some(f) = by.iter_mut().find(|f| f.id == id) {
                f.parent = None;
            }
        }
    }
    let mut order_ids: Vec<String> = by.iter().map(|f| f.id.clone()).collect();
    order_ids.sort_by(|a, b| {
        let fa = by.iter().find(|f| f.id == *a);
        let fb = by.iter().find(|f| f.id == *b);
        let oa = fa.map(|f| f.order).unwrap_or(0.0);
        let ob = fb.map(|f| f.order).unwrap_or(0.0);
        js::num_cmp(oa, ob).then_with(|| js::num_cmp(num_of(a), num_of(b)))
    });
    let mut seen_key: HashSet<String> = HashSet::new();
    for id in &order_ids {
        if let Some(f) = by.iter_mut().find(|f| f.id == *id) {
            f.views.retain(|k| is_folder_view_key(k) && seen_key.insert(k.clone()));
        }
    }
    let mut out = by;
    out.sort_by(|a, b| js::num_cmp(a.order, b.order).then_with(|| js::num_cmp(num_of(&a.id), num_of(&b.id))));
    out
}

fn siblings<'a>(folders: &'a [Folder], parent: Option<&str>) -> Vec<&'a Folder> {
    let mut v: Vec<&Folder> = folders
        .iter()
        .filter(|f| match (f.parent.as_deref(), parent) {
            (None, None) => true,
            (Some(a), Some(b)) => a == b,
            _ => false,
        })
        .collect();
    v.sort_by(|a, b| js::num_cmp(a.order, b.order).then_with(|| js::num_cmp(num_of(&a.id), num_of(&b.id))));
    v
}

/// `folderOf(folders, key)`: the folder holding the view key.
pub fn folder_of<'a>(folders: &'a [Folder], key: &str) -> Option<&'a Folder> {
    folders.iter().find(|f| f.views.iter().any(|k| k == key))
}

/// `subtreeIds(folders, id)`: the folder and every sub-folder's id.
pub fn subtree_ids(folders: &[Folder], id: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![id.to_string()];
    let mut i = 0usize;
    while i < out.len() {
        let cur = out[i].clone();
        for f in folders {
            if f.parent.as_deref() == Some(cur.as_str()) && !out.contains(&f.id) {
                out.push(f.id.clone());
            }
        }
        i += 1;
    }
    out
}

fn depth_in(folders: &[Folder], id: &str) -> i32 {
    let mut d = 0i32;
    let mut cur = folders.iter().find(|f| f.id == id);
    while let Some(f) = cur {
        if d >= 10 {
            break;
        }
        d += 1;
        cur = match &f.parent {
            Some(p) => folders.iter().find(|x| x.id == *p),
            None => None,
        };
    }
    d
}

fn height_in(folders: &[Folder], id: &str) -> i32 {
    let mut m = 0i32;
    for f in folders {
        if f.parent.as_deref() == Some(id) {
            m = m.max(height_in(folders, &f.id));
        }
    }
    1 + m
}

fn renumber(folders: &mut [Folder], parent: Option<&str>) {
    let ids: Vec<String> = siblings(folders, parent).iter().map(|f| f.id.clone()).collect();
    for (i, id) in ids.iter().enumerate() {
        if let Some(f) = folders.iter_mut().find(|f| f.id == *id) {
            f.order = i as f64;
        }
    }
}

/// `folderTree(folders, existing)`: the tree to draw with the unfiled view keys.
pub fn folder_tree(folders: &[Folder], existing: &HashSet<String>, keys: &[String]) -> J {
    fn node(folders: &[Folder], f: &Folder, depth: i32, existing: &HashSet<String>) -> J {
        let children: Vec<J> = siblings(folders, Some(&f.id)).iter().map(|c| node(folders, c, depth + 1, existing)).collect();
        let mut m = Map::new();
        m.insert("id".into(), jstr(&f.id));
        m.insert("name".into(), jstr(&f.name));
        m.insert("depth".into(), jnum(depth as f64));
        m.insert("views".into(), J::Array(f.views.iter().filter(|k| existing.contains(*k)).map(|k| jstr(k)).collect()));
        m.insert("children".into(), J::Array(children));
        J::Object(m)
    }
    let roots: Vec<J> = siblings(folders, None).iter().map(|f| node(folders, f, 1, existing)).collect();
    let mut filed: HashSet<String> = HashSet::new();
    for f in folders {
        for k in &f.views {
            filed.insert(k.clone());
        }
    }
    let unfiled: Vec<J> = keys.iter().filter(|k| !filed.contains(*k)).map(|k| jstr(k)).collect();
    let mut m = Map::new();
    m.insert("roots".into(), J::Array(roots));
    m.insert("unfiled".into(), J::Array(unfiled));
    J::Object(m)
}

// ------------------------------------------------------------------------------------------------ writing
fn project_id(w: &W<'_>) -> Option<Id> {
    w.api.ids("IFCPROJECT", false).into_iter().next()
}

fn form_of(f: &Folder) -> String {
    let mut m = Map::new();
    m.insert("name".into(), jstr(&f.name));
    m.insert(
        "parent".into(),
        match &f.parent {
            Some(p) => jstr(p),
            None => J::Null,
        },
    );
    m.insert("order".into(), jnum(f.order));
    m.insert("views".into(), J::Array(f.views.iter().map(|k| jstr(k)).collect()));
    serde_json::to_string(&J::Object(m)).unwrap_or_default()
}

/// `readFolders(w)`: the project's `CadCraft_ViewFolders` psets, one JSON text per folder.
pub fn read_folders(w: &mut W<'_>) -> R<Vec<Folder>> {
    let Some(pj) = project_id(w) else { return Ok(Vec::new()) };
    let ps = w.read_pset(pj, FOLDERS_PSET)?;
    let mut raw: Vec<J> = Vec::new();
    if let Some(map) = ps {
        let mut entries: Vec<(String, P)> = map.into_iter().collect();
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        for (id, v) in entries {
            let text = v.string();
            if let Ok(J::Object(o)) = serde_json::from_str::<J>(&text) {
                let mut m = o;
                m.insert("id".into(), jstr(&id));
                raw.push(J::Object(m));
            }
        }
    }
    Ok(clean_folders(&J::Array(raw)))
}

fn commit(w: &mut W<'_>, before: &[Folder], after: &[Folder]) -> Result<(), String> {
    let mut rows = Vec::new();
    let bm: HashMap<&str, &Folder> = before.iter().map(|f| (f.id.as_str(), f)).collect();
    for f in after {
        let changed = match bm.get(f.id.as_str()) {
            None => true,
            Some(b) => form_of(b) != form_of(f),
        };
        if changed {
            rows.push(row(&f.id, "IFCTEXT", P::s(&form_of(f))));
        }
    }
    for f in before {
        if !after.iter().any(|x| x.id == f.id) {
            rows.push(row(&f.id, "IFCTEXT", P::s("")));
        }
    }
    if !rows.is_empty() {
        let Some(pj) = project_id(w) else { return Err("model.err.noproject".into()) };
        w.upsert_pset(pj, FOLDERS_PSET, &rows).map_err(|e| e.0)?;
    }
    Ok(())
}

fn next_folder_id(folders: &[Folder]) -> String {
    let used: HashSet<i64> = folders.iter().map(|f| num_of(&f.id) as i64).collect();
    let mut n = 1i64;
    while used.contains(&n) {
        n += 1;
    }
    format!("folder-{n}")
}

fn op_result(w: &W<'_>, extra: Vec<(&str, J)>) -> J {
    let mut m = Map::new();
    m.insert("id".into(), project_id(w).map(jnum).unwrap_or(J::Null));
    m.insert("ids".into(), J::Array(vec![]));
    for (k, v) in extra {
        m.insert(k.to_string(), v);
    }
    J::Object(m)
}

/// `addFolder({ name, parent })`: a folder at the end of its parent's children.
pub fn add_folder(w: &mut W<'_>, name: &str, parent: Option<&str>) -> Result<J, String> {
    let nm = clean_folder_name(Some(&jstr(name)));
    let parent = parent.filter(|p| !p.is_empty()).map(str::to_string);
    let before = read_folders(w).map_err(|e| e.0)?;
    let mut fs = before.clone();
    if nm.is_empty() {
        return Err("model.err.vf.name".into());
    }
    if let Some(p) = &parent {
        if !fs.iter().any(|f| f.id == *p) {
            return Err("model.err.vf.gone".into());
        }
        if depth_in(&fs, p) >= MAX_DEPTH {
            return Err("model.err.vf.depth".into());
        }
    }
    if fs.len() >= MAX_FOLDERS {
        return Err("model.err.vf.max".into());
    }
    let id = next_folder_id(&fs);
    let order = siblings(&fs, parent.as_deref()).len() as f64;
    fs.push(Folder { id: id.clone(), name: nm, parent, order, views: vec![] });
    commit(w, &before, &fs)?;
    Ok(op_result(w, vec![("folder", jstr(&id))]))
}

/// `renameFolder(id, name)`.
pub fn rename_folder(w: &mut W<'_>, id: &str, name: &str) -> Result<J, String> {
    let nm = clean_folder_name(Some(&jstr(name)));
    let before = read_folders(w).map_err(|e| e.0)?;
    let mut fs = before.clone();
    if !fs.iter().any(|f| f.id == id) {
        return Err("model.err.vf.gone".into());
    }
    if nm.is_empty() {
        return Err("model.err.vf.name".into());
    }
    if let Some(f) = fs.iter_mut().find(|f| f.id == id) {
        f.name = nm;
    }
    commit(w, &before, &fs)?;
    Ok(op_result(w, vec![("folder", jstr(id))]))
}

/// `deleteFolder(id)`: the folder and its sub-folders; every view in them goes back to no folder.
pub fn delete_folder(w: &mut W<'_>, id: &str) -> Result<J, String> {
    let before = read_folders(w).map_err(|e| e.0)?;
    if !before.iter().any(|f| f.id == id) {
        return Err("model.err.vf.gone".into());
    }
    let gone_ids: HashSet<String> = subtree_ids(&before, id).into_iter().collect();
    let parent = before.iter().find(|f| f.id == id).and_then(|f| f.parent.clone());
    let mut freed: Vec<J> = Vec::new();
    for f in &before {
        if gone_ids.contains(&f.id) {
            for k in &f.views {
                freed.push(jstr(k));
            }
        }
    }
    let mut fs: Vec<Folder> = before.iter().filter(|f| !gone_ids.contains(&f.id)).cloned().collect();
    renumber(&mut fs, parent.as_deref());
    commit(w, &before, &fs)?;
    Ok(op_result(w, vec![("folder", J::Null), ("freed", J::Array(freed))]))
}

fn clamp_index(index: Option<i64>, len: usize) -> usize {
    match index {
        Some(i) => i.clamp(0, len as i64) as usize,
        None => len,
    }
}

/// `moveView(key, folderId, index)`: into a folder at `index` (else last), or out of every folder (None).
pub fn move_view(w: &mut W<'_>, key: &str, folder_id: Option<&str>, index: Option<i64>) -> Result<J, String> {
    let before = read_folders(w).map_err(|e| e.0)?;
    let mut fs = before.clone();
    if !is_folder_view_key(key) {
        return Err("model.err.vf.view".into());
    }
    if let Some(fid) = folder_id {
        if !fs.iter().any(|f| f.id == fid) {
            return Err("model.err.vf.gone".into());
        }
    }
    for f in &mut fs {
        f.views.retain(|k| k != key);
    }
    if let Some(fid) = folder_id {
        if let Some(f) = fs.iter_mut().find(|f| f.id == fid) {
            let i = clamp_index(index, f.views.len());
            f.views.insert(i, key.to_string());
        }
    }
    commit(w, &before, &fs)?;
    Ok(op_result(w, vec![]))
}

/// `moveFolder(id, parent, index)`: under another folder (or the top) at `index`; refused when deeper than three.
pub fn move_folder(w: &mut W<'_>, id: &str, parent: Option<&str>, index: Option<i64>) -> Result<J, String> {
    let before = read_folders(w).map_err(|e| e.0)?;
    let mut fs = before.clone();
    let Some(fi) = fs.iter().position(|f| f.id == id) else {
        return Err("model.err.vf.gone".into());
    };
    if let Some(p) = parent {
        if !fs.iter().any(|x| x.id == p) {
            return Err("model.err.vf.gone".into());
        }
        if subtree_ids(&fs, id).contains(&p.to_string()) {
            return Err("model.err.vf.depth".into());
        }
        if depth_in(&fs, p) + height_in(&fs, id) > MAX_DEPTH {
            return Err("model.err.vf.depth".into());
        }
    } else if height_in(&fs, id) > MAX_DEPTH {
        return Err("model.err.vf.depth".into());
    }
    let old = fs[fi].parent.clone();
    let mut sib: Vec<String> = siblings(&fs, parent).iter().map(|f| f.id.clone()).filter(|x| x != id).collect();
    fs[fi].parent = parent.map(str::to_string);
    let i = clamp_index(index, sib.len());
    sib.insert(i, id.to_string());
    for (n, sid) in sib.iter().enumerate() {
        if let Some(f) = fs.iter_mut().find(|f| f.id == *sid) {
            f.order = n as f64;
        }
    }
    if old.as_deref() != parent {
        renumber(&mut fs, old.as_deref());
    }
    commit(w, &before, &fs)?;
    Ok(op_result(w, vec![]))
}

/// `dropViewsIn(w, keys)`: a view deleted leaves its folder.
pub fn drop_views_in(w: &mut W<'_>, keys: &[String]) -> R<()> {
    let drop: HashSet<&str> = keys.iter().map(String::as_str).collect();
    let before = read_folders(w)?;
    if !before.iter().any(|f| f.views.iter().any(|k| drop.contains(k.as_str()))) {
        return Ok(());
    }
    let mut fs = before.clone();
    for f in &mut fs {
        f.views.retain(|k| !drop.contains(k.as_str()));
    }
    commit(w, &before, &fs).map_err(key_from_string)?;
    Ok(())
}

/// `placeBesideIn(w, source, key)`: a copy lands in the folder of the view it was made from, right after it.
pub fn place_beside_in(w: &mut W<'_>, source: &str, key: &str) -> R<()> {
    let before = read_folders(w)?;
    let Some(f) = folder_of(&before, source) else { return Ok(()) };
    if folder_of(&before, key).is_some() {
        return Ok(());
    }
    let fid = f.id.clone();
    let mut fs = before.clone();
    if let Some(g) = fs.iter_mut().find(|x| x.id == fid) {
        let i = g.views.iter().position(|k| k == source).unwrap_or(0);
        let at = (i + 1).min(g.views.len());
        g.views.insert(at, key.to_string());
    }
    commit(w, &before, &fs).map_err(key_from_string)?;
    Ok(())
}

fn key_from_string(s: String) -> crate::api::JsErr {
    crate::draw::writer::key_err(&s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }
    const A: &str = "0aBcDeFgHiJkLmNoPqRsTu";
    const B: &str = "1aBcDeFgHiJkLmNoPqRsTu";

    #[test]
    fn view_folders_clean_tree_and_ids_match_the_js_oracle() {
        let o = j(include_str!("doc_view_folders_oracle.json"));
        assert_eq!(json!({"pset": FOLDERS_PSET, "maxDepth": MAX_DEPTH, "maxFolders": MAX_FOLDERS, "maxName": MAX_NAME}), o["consts"]);
        let keys = [
            format!("plan:{A}"),
            format!("rcp:{A}"),
            "elevation:north".into(),
            "elevation:up".into(),
            format!("section:{A}"),
            "callout:callout-12".into(),
            "drafting:drafting-3".into(),
            "plan:bad".into(),
            "bad:key".into(),
            String::new(),
        ];
        let is_key: Vec<J> =
            keys.iter().map(|k| J::Bool(is_folder_view_key(k))).chain(std::iter::once(J::Bool(is_folder_view_key("")))).collect();
        assert_eq!(J::Array(is_key), o["isKey"]);
        let cn: Vec<J> = ["  A  folder  ", "a\u{1}b\tc", "", &"x".repeat(80)]
            .iter()
            .map(|s| jstr(&clean_folder_name(Some(&jstr(s)))))
            .chain(std::iter::once(jstr(&clean_folder_name(None))))
            .collect();
        assert_eq!(J::Array(cn), o["cleanName"]);
        let raw = json!([
            {"id": "folder-1", "name": " Plans ", "parent": null, "order": 2, "views": ["plan:0aBcDeFgHiJkLmNoPqRsTu", "bad", "plan:0aBcDeFgHiJkLmNoPqRsTu"]},
            {"id": "folder-2", "name": "Level 1", "parent": "folder-1", "order": 1, "views": ["section:0aBcDeFgHiJkLmNoPqRsTu", "plan:0aBcDeFgHiJkLmNoPqRsTu"]},
            {"id": "folder-3", "name": "Level 2", "parent": "folder-2", "order": 0, "views": ["rcp:1aBcDeFgHiJkLmNoPqRsTu"]},
            {"id": "folder-4", "name": "Level 3", "parent": "folder-3", "order": 0, "views": ["elevation:east"]},
            {"id": "folder-5", "name": "Orphan", "parent": "folder-99", "order": 5, "views": ["callout:callout-1"]},
            {"id": "folder-6", "name": "Loop A", "parent": "folder-7", "order": 3},
            {"id": "folder-7", "name": "Loop B", "parent": "folder-6", "order": 4},
            {"id": "folder-1", "name": "Dup", "order": 9},
            {"id": "bad", "name": "Bad id"},
            {"id": "folder-8", "name": "   ", "views": []},
            {"id": "folder-9", "name": "Drafting", "parent": null, "order": 0, "views": ["drafting:drafting-2"]}
        ]);
        assert_eq!(J::Array(clean_folders(&raw).iter().map(Folder::json).collect()), o["clean"]);
        let obj = json!({"folder-1": {"name": "Obj", "parent": null, "order": 0, "views": ["elevation:south"]}, "folder-2": {"name": "Obj2", "order": 1, "views": []}});
        assert_eq!(J::Array(clean_folders(&obj).iter().map(Folder::json).collect()), o["cleanObj"]);
        assert!(clean_folders(&J::Null).is_empty());
        assert_eq!(o["cleanEmpty"], json!([]));

        let folders = clean_folders(&json!([
            {"id": "folder-1", "name": "Plans", "parent": null, "order": 0, "views": ["plan:0aBcDeFgHiJkLmNoPqRsTu", "plan:1aBcDeFgHiJkLmNoPqRsTu"]},
            {"id": "folder-2", "name": "Sub", "parent": "folder-1", "order": 1, "views": ["section:0aBcDeFgHiJkLmNoPqRsTu"]},
            {"id": "folder-3", "name": "Other", "parent": null, "order": 2, "views": ["elevation:north"]}
        ]));
        let existing: HashSet<String> =
            [format!("plan:{A}"), format!("section:{A}"), "callout:callout-1".to_string()].into_iter().collect();
        let tree =
            folder_tree(&folders, &existing, &[format!("plan:{A}"), format!("plan:{B}"), format!("rcp:{B}"), "callout:callout-1".into()]);
        let want = json!({"roots": o["tree"]["roots"], "unfiled": o["tree"]["unfiled"]});
        assert_eq!(tree, want);
        assert_eq!(
            json!([
                folder_of(&folders, &format!("plan:{A}")).map(|f| jstr(&f.id)).unwrap_or(J::Null),
                folder_of(&folders, "nope").map(|f| jstr(&f.id)).unwrap_or(J::Null)
            ]),
            o["folderOf"]
        );
        assert_eq!(
            json!([
                J::Array(subtree_ids(&folders, "folder-1").into_iter().map(J::String).collect()),
                J::Array(subtree_ids(&folders, "folder-9").into_iter().map(J::String).collect())
            ]),
            o["subtree"]
        );
    }

    #[test]
    fn view_folders_pset_operations() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/samples/bimcraft-house.ifc")).unwrap();
        let mut ed = crate::draw::editor::Editor::open(std::sync::Arc::from(text.into_bytes().into_boxed_slice()), 7).unwrap();
        let plan_a = format!("plan:{A}");
        let callout = format!("callout:callout-1");
        let drafting = "drafting:drafting-2".to_string();
        {
            let mut w = W::new(&mut ed.api).unwrap();
            assert!(read_folders(&mut w).unwrap().is_empty());
            w.begin();
            let r1 = add_folder(&mut w, "Plans", None).unwrap();
            assert_eq!(r1["folder"], json!("folder-1"));
            let r2 = add_folder(&mut w, "Level 1", Some("folder-1")).unwrap();
            assert_eq!(r2["folder"], json!("folder-2"));
            let r3 = add_folder(&mut w, "Level 2", Some("folder-2")).unwrap();
            assert_eq!(r3["folder"], json!("folder-3"));
            assert_eq!(add_folder(&mut w, "   ", None).unwrap_err(), "model.err.vf.name");
            assert_eq!(add_folder(&mut w, "Too deep", Some("folder-3")).unwrap_err(), "model.err.vf.depth");
            assert_eq!(add_folder(&mut w, "Orphan", Some("folder-99")).unwrap_err(), "model.err.vf.gone");
            assert_eq!(rename_folder(&mut w, "folder-9", "X").unwrap_err(), "model.err.vf.gone");
            assert_eq!(rename_folder(&mut w, "folder-1", "  ").unwrap_err(), "model.err.vf.name");
            let rr = rename_folder(&mut w, "folder-1", "  Site  plans ").unwrap();
            assert_eq!(rr["folder"], json!("folder-1"));
            assert_eq!(move_view(&mut w, "plan:bad", Some("folder-1"), None).unwrap_err(), "model.err.vf.view");
            assert_eq!(move_view(&mut w, &plan_a, Some("folder-99"), None).unwrap_err(), "model.err.vf.gone");
            move_view(&mut w, &plan_a, Some("folder-1"), Some(0)).unwrap();
            move_view(&mut w, &callout, Some("folder-1"), None).unwrap();
            move_view(&mut w, &drafting, Some("folder-2"), None).unwrap();
            let fs = read_folders(&mut w).unwrap();
            assert_eq!(fs.len(), 3);
            assert_eq!(fs[0].name, "Site plans");
            assert_eq!(fs[0].views, vec![plan_a.clone(), callout.clone()]);
            assert_eq!(folder_of(&fs, &drafting).map(|f| f.id.as_str()), Some("folder-2"));
            assert_eq!(move_folder(&mut w, "folder-1", Some("folder-2"), None).unwrap_err(), "model.err.vf.depth");
            assert_eq!(move_folder(&mut w, "folder-9", None, None).unwrap_err(), "model.err.vf.gone");
            // place beside: copy of plan_a right after it
            let plan_b = format!("plan:{B}");
            place_beside_in(&mut w, &plan_a, &plan_b).unwrap();
            let fs = read_folders(&mut w).unwrap();
            assert_eq!(folder_of(&fs, &plan_b).map(|f| f.id.as_str()), Some("folder-1"));
            assert_eq!(fs[0].views, vec![plan_a.clone(), plan_b.clone(), callout.clone()]);
            // drop views: deleted views leave their folder
            drop_views_in(&mut w, &[plan_b.clone()]).unwrap();
            let fs = read_folders(&mut w).unwrap();
            assert_eq!(fs[0].views, vec![plan_a.clone(), callout.clone()]);
            // move folder to the top after folder-3, then delete folder-1: its views are freed, not deleted
            move_folder(&mut w, "folder-2", None, Some(0)).unwrap();
            let fs = read_folders(&mut w).unwrap();
            assert_eq!(fs.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), vec!["folder-2", "folder-3", "folder-1"]);
            assert_eq!(fs[0].order, 0.0);
            assert_eq!(folder_of(&fs, &drafting).map(|f| f.id.as_str()), Some("folder-2"));
            let del = delete_folder(&mut w, "folder-1").unwrap();
            assert_eq!(del["folder"], J::Null);
            assert_eq!(del["freed"], json!([plan_a.clone(), callout.clone()]));
            let fs = read_folders(&mut w).unwrap();
            assert_eq!(fs.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), vec!["folder-2", "folder-3"]);
            // a folder omitted from the pset is cleared (empty text row), leaving the others
            let pid = read_folders_project(&mut w);
            let ps = w.read_pset(pid, FOLDERS_PSET).unwrap().unwrap();
            assert_eq!(ps.len(), 3);
            assert_eq!(ps.get("folder-1").map(|p| p.string()).unwrap_or_default(), "");
        }
    }

    fn read_folders_project(w: &mut W<'_>) -> Id {
        w.api.ids("IFCPROJECT", false).into_iter().next().unwrap_or(0.0)
    }
}
