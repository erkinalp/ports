//! `myobjects/folders.js`: the folder tree of "My objects" (0.14 MW.503), DOM-free and server-free. A folder is a path
//! "Kitchen/Sinks" (up to 4 levels, each 1–40 characters: the same rule as the server's filing, LibraryPrivate::cleanFolder).
//! An object's folder is a path string ("" = top level). Every plan_* function returns the list of {uuid, folder}
//! changes to send; nothing is changed here. (The JS `map` function field of the plans is not JSON and is not carried.)
//!
//!   clean_path(s) → "Kitchen/Sinks" | null (too deep, a part too long) | "" for the top level
//!   base_name / parent_of / join / depth_of / within
//!   clean_name(s) → the clean name or null
//!   folder_paths(cards, empties) → all folder paths in use or empty, with their ancestors, sorted by name (base)
//!   build_tree(cards, empties) → { path:'', name:'', children:[node], objects:[card] } (sorted by name)
//!   objects_in(cards, path) · plan_move_object · plan_move_folder · plan_drop_folder · plan_remove_folder
//!   search(cards, q) → the cards whose name/maker/model/category/folder hold every word
//!   still_empty(cards, empties) → the empty folders that are still empty
//!
//! Name comparison uses a case-folded comparison in place of the JS localeCompare(…, {sensitivity:'base'}) (the same
//! order for ASCII names; ICU collation for other scripts is not reproduced).

use crate::js::{to_js_string, truthy};
use serde_json::{Map, Value, json};

pub const DEPTH: usize = 4;
pub const PART: usize = 40;

fn s_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    }
}

fn collapse(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn chars_len(s: &str) -> usize {
    s.chars().count()
}

/// Drop the first `n` UTF-16 code units.
fn from16(s: &str, n: usize) -> String {
    let mut out = String::new();
    let mut pos = 0usize;
    for c in s.chars() {
        let l = c.len_utf16();
        if pos >= n {
            out.push(c);
        }
        pos += l;
    }
    out
}

fn base_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase())
}

/// `cleanPath(s)`: "Kitchen / Sinks/" → "Kitchen/Sinks"; null when it is not a folder; "" for the top level.
pub fn clean_path(s: &Value) -> Value {
    let raw = s_of(Some(s));
    let parts: Vec<String> = raw.split('/').map(collapse).filter(|p| !p.is_empty()).collect();
    if parts.len() > DEPTH || parts.iter().any(|p| chars_len(p) > PART) {
        return Value::Null;
    }
    Value::from(parts.join("/"))
}

pub fn base_name(p: &Value) -> String {
    s_of(Some(p)).rsplit('/').next().unwrap_or("").to_string()
}

pub fn parent_of(p: &Value) -> String {
    let s = s_of(Some(p));
    let parts: Vec<&str> = s.split('/').collect();
    parts[..parts.len().saturating_sub(1)].join("/")
}

pub fn join(a: &Value, b: &Value) -> String {
    let aa = s_of(Some(a));
    let bb = s_of(Some(b));
    if aa.is_empty() { bb } else { format!("{aa}/{bb}") }
}

pub fn depth_of(p: &Value) -> usize {
    let s = s_of(Some(p));
    if s.is_empty() { 0 } else { s.split('/').count() }
}

/// true when `p` is `root` or inside it.
pub fn within(p: &Value, root: &Value) -> bool {
    let r = s_of(Some(root));
    if r.is_empty() {
        return false;
    }
    let pp = s_of(Some(p));
    pp == r || pp.starts_with(&format!("{r}/"))
}

/// `cleanName(s)`: a part has no "/" and is a valid name → the clean name or null.
pub fn clean_name(s: &Value) -> Value {
    let n = collapse(&s_of(Some(s)));
    if !n.is_empty() && !n.contains('/') && chars_len(&n) <= PART { Value::from(n) } else { Value::Null }
}

/// `folderPaths(cards, empties)`: all folder paths in use or empty, with the ones above them, sorted by name.
pub fn folder_paths(cards: &Value, empties: &Value) -> Vec<Value> {
    let mut set: Vec<String> = Vec::new();
    let add = |p: &str, set: &mut Vec<String>| {
        let parts: Vec<&str> = p.split('/').filter(|x| !x.is_empty()).collect();
        for i in 1..=parts.len() {
            let path = parts[..i].join("/");
            if !set.iter().any(|x| *x == path) {
                set.push(path);
            }
        }
    };
    for c in cards.as_array().cloned().unwrap_or_default() {
        add(&s_of(c.get("folder")), &mut set);
    }
    for e in empties.as_array().cloned().unwrap_or_default() {
        add(&s_of(Some(&e)), &mut set);
    }
    set.sort_by(|a, b| base_cmp(a, b));
    set.into_iter().map(Value::from).collect()
}

struct Node {
    name: String,
    children: Vec<String>,
    objects: Vec<Value>,
}

/// `buildTree(cards, empties)` → { path:'', name:'', children:[node], objects:[card] }.
pub fn build_tree(cards: &Value, empties: &Value) -> Value {
    let mut nodes: std::collections::BTreeMap<String, Node> = std::collections::BTreeMap::new();
    nodes.insert(String::new(), Node { name: String::new(), children: Vec::new(), objects: Vec::new() });
    for p in folder_paths(cards, empties) {
        let ps = s_of(Some(&p));
        let parent = parent_of(&p);
        nodes.entry(ps.clone()).or_insert_with(|| Node { name: base_name(&p), children: Vec::new(), objects: Vec::new() });
        let parent_key = if nodes.contains_key(&parent) { parent } else { String::new() };
        if let Some(pn) = nodes.get_mut(&parent_key) {
            if !pn.children.iter().any(|c| *c == ps) {
                pn.children.push(ps);
            }
        }
    }
    for c in cards.as_array().cloned().unwrap_or_default() {
        let key = s_of(c.get("folder"));
        let target = if nodes.contains_key(&key) { key } else { String::new() };
        if let Some(n) = nodes.get_mut(&target) {
            n.objects.push(c);
        }
    }
    fn build(path: &str, nodes: &std::collections::BTreeMap<String, Node>) -> Value {
        let Some(n) = nodes.get(path) else { return Value::Null };
        let mut objs = n.objects.clone();
        objs.sort_by(|a, b| base_cmp(&s_of(a.get("name")), &s_of(b.get("name"))));
        let mut child_paths = n.children.clone();
        child_paths.sort_by(|a, b| {
            base_cmp(
                nodes.get(a).map(|x| x.name.clone()).unwrap_or_default().as_str(),
                nodes.get(b).map(|x| x.name.clone()).unwrap_or_default().as_str(),
            )
        });
        let children: Vec<Value> = child_paths.iter().map(|c| build(c, nodes)).collect();
        json!({ "path": path, "name": n.name, "children": children, "objects": objs })
    }
    build("", &nodes)
}

/// Objects in a folder and every folder inside it.
pub fn objects_in(cards: &Value, path: &Value) -> Vec<Value> {
    cards.as_array().cloned().unwrap_or_default().into_iter().filter(|c| within(&Value::from(s_of(c.get("folder"))), path)).collect()
}

fn card_uuid(c: &Value) -> String {
    s_of(c.get("uuid"))
}

/// Move one object into a folder ("" = top level).
pub fn plan_move_object(cards: &Value, uuid: &Value, folder: &Value) -> Value {
    let f = clean_path(folder);
    let c = cards.as_array().cloned().unwrap_or_default().into_iter().find(|x| card_uuid(x) == s_of(Some(uuid)));
    if f.is_null() || c.is_none() {
        return json!({ "error": "folder" });
    }
    let c = c.unwrap_or(Value::Null);
    let cur = s_of(c.get("folder"));
    if cur == s_of(Some(&f)) {
        return json!({ "changes": [] });
    }
    json!({ "changes": [{ "uuid": uuid.clone(), "folder": f }] })
}

/// Re-root every path under `from` to `to` (rename and move are the same thing); empties follow.
pub fn plan_move_folder(cards: &Value, from: &Value, to: &Value, empties: &Value) -> Value {
    let f = clean_path(from);
    let t = clean_path(to);
    let fs = s_of(Some(&f));
    let ts = s_of(Some(&t));
    if fs.is_empty() || t.is_null() || ts.is_empty() {
        return json!({ "error": "folder" });
    }
    let empty_list: Vec<Value> = empties.as_array().cloned().unwrap_or_default();
    if fs == ts {
        return json!({ "changes": [], "empties": empty_list });
    }
    if within(&Value::from(ts.clone()), &Value::from(fs.clone())) {
        return json!({ "error": "inside" });
    }
    let re = |p: &str| -> String {
        if within(&Value::from(p), &Value::from(fs.clone())) {
            format!("{}{}", ts, from16(p, fs.encode_utf16().count()))
        } else {
            p.to_string()
        }
    };
    let all: Vec<String> = folder_paths(cards, empties).iter().map(|v| s_of(Some(v))).collect();
    if all.iter().any(|x| *x == ts) && ts != fs {
        return json!({ "error": "exists" });
    }
    if all.iter().filter(|p| within(&Value::from((*p).clone()), &Value::from(fs.clone()))).any(|p| depth_of(&Value::from(re(p))) > DEPTH) {
        return json!({ "error": "deep" });
    }
    let changes: Vec<Value> = cards
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|c| within(&Value::from(s_of(c.get("folder"))), &Value::from(fs.clone())))
        .map(|c| json!({ "uuid": c.get("uuid").cloned().unwrap_or(Value::Null), "folder": re(&s_of(c.get("folder"))) }))
        .collect();
    let empties_out: Vec<Value> = empty_list.iter().map(|e| Value::from(re(&s_of(Some(e))))).collect();
    json!({ "changes": changes, "empties": empties_out })
}

/// Drag a folder into another ("" = top level): it keeps its own name.
pub fn plan_drop_folder(cards: &Value, from: &Value, into: &Value, empties: &Value) -> Value {
    let into_clean = clean_path(into);
    let base = if into_clean.is_null() { String::new() } else { s_of(Some(&into_clean)) };
    let target = join(&Value::from(base), &Value::from(base_name(from)));
    plan_move_folder(cards, from, &Value::from(target), empties)
}

/// Remove a folder, not its objects: they go up to its parent; folders inside it go up a level with them.
pub fn plan_remove_folder(cards: &Value, path: &Value, empties: &Value) -> Value {
    let f = clean_path(path);
    if f.is_null() || s_of(Some(&f)).is_empty() {
        return json!({ "error": "folder" });
    }
    let fs = s_of(Some(&f));
    let up = parent_of(&Value::from(fs.clone()));
    let re = |p: &str| -> String {
        if p == fs {
            up.clone()
        } else if within(&Value::from(p), &Value::from(fs.clone())) {
            join(&Value::from(up.clone()), &Value::from(from16(p, fs.encode_utf16().count() + 1)))
        } else {
            p.to_string()
        }
    };
    let empty_list: Vec<Value> = empties.as_array().cloned().unwrap_or_default();
    let changes: Vec<Value> = cards
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|c| within(&Value::from(s_of(c.get("folder"))), &Value::from(fs.clone())))
        .map(|c| json!({ "uuid": c.get("uuid").cloned().unwrap_or(Value::Null), "folder": re(&s_of(c.get("folder"))) }))
        .collect();
    let empties_out: Vec<Value> = empty_list.iter().filter(|e| s_of(Some(e)) != fs).map(|e| Value::from(re(&s_of(Some(e))))).collect();
    json!({ "changes": changes, "empties": empties_out })
}

/// Search all objects: every word must be in the name, maker, model, category or folder.
pub fn search(cards: &Value, q: &Value) -> Vec<Value> {
    let qs = s_of(Some(q)).to_lowercase();
    let words: Vec<&str> = qs.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    cards
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|c| {
            let hay = [c.get("name"), c.get("maker"), c.get("model"), c.get("category"), c.get("folder")]
                .iter()
                .map(|v| s_of(*v).to_lowercase())
                .collect::<Vec<_>>()
                .join(" \n ");
            words.iter().all(|w| hay.contains(w))
        })
        .collect()
}

/// Empty folders that are still empty (an object arrived in some: they are real folders now).
pub fn still_empty(cards: &Value, empties: &Value) -> Vec<Value> {
    let list = cards.as_array().cloned().unwrap_or_default();
    empties
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|e| !list.iter().any(|c| within(&Value::from(s_of(c.get("folder"))), e)))
        .collect()
}

#[allow(dead_code)]
fn _unused(v: Option<&Value>) -> bool {
    truthy(v)
}
