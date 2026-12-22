//! myobjects/folders.js (0.14 MW.503) — the folder tree of "My objects": DOM-free and server-free. A folder is a path
//! "Kitchen/Sinks" (up to 4 levels, each 1–40 characters); an object's folder is a path string ("" = top level). Every
//! plan* function returns the {uuid, folder} changes to send; nothing is changed here. Ported from
//! `modelcraft-v0.14.0/app/myobjects/folders.js`: DEPTH, PART, clean_path, base_name, parent_of, join, depth_of, within,
//! clean_name, folder_paths, build_tree, objects_in, plan_move_object, plan_move_folder, plan_drop_folder,
//! plan_remove_folder, search and still_empty.

use std::collections::HashMap;

use serde_json::{Value, json};

pub const DEPTH: usize = 4;
pub const PART: usize = 40;

/// Runs of whitespace → one space, trimmed (JS `replace(/\s+/g, ' ').trim()`).
fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            in_ws = false;
            out.push(c);
        }
    }
    out.trim().to_string()
}
/// `localeCompare` with sensitivity 'base' for the ASCII names here: lowercase order, stable on ties.
fn cmp_ci(a: &str, b: &str) -> std::cmp::Ordering {
    let (x, y): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().collect(), b.to_lowercase().chars().collect());
    for i in 0..x.len().min(y.len()) {
        match x[i].cmp(&y[i]) {
            std::cmp::Ordering::Equal => {}
            o => return o,
        }
    }
    x.len().cmp(&y.len())
}

/// "Kitchen / Sinks/" → "Kitchen/Sinks"; None when it is not a folder (too deep, a part too long); "" for the top level.
pub fn clean_path(s: &str) -> Option<String> {
    let parts: Vec<String> = s.split('/').map(collapse_ws).filter(|p| !p.is_empty()).collect();
    if parts.len() > DEPTH || parts.iter().any(|p| p.chars().count() > PART) {
        return None;
    }
    Some(parts.join("/"))
}
/// The last part of a path.
pub fn base_name(p: &str) -> String {
    p.split('/').last().unwrap_or("").to_string()
}
/// The path without its last part.
pub fn parent_of(p: &str) -> String {
    let parts: Vec<&str> = p.split('/').collect();
    if parts.len() <= 1 { String::new() } else { parts[..parts.len() - 1].join("/") }
}
/// A part joined under a folder path ("" joins without the slash).
pub fn join(a: &str, b: &str) -> String {
    if a.is_empty() { b.to_string() } else { format!("{a}/{b}") }
}
/// The number of parts of a path ("" → 0).
pub fn depth_of(p: &str) -> usize {
    if p.is_empty() { 0 } else { p.split('/').count() }
}
/// True when `p` is `root` or inside it.
pub fn within(p: &str, root: &str) -> bool {
    !root.is_empty() && (p == root || p.starts_with(&format!("{root}/")))
}

/// A part has no "/" and is a valid name: the clean name, or None.
pub fn clean_name(s: &str) -> Option<String> {
    let n = collapse_ws(s);
    if n.is_empty() || n.contains('/') || n.chars().count() > PART { None } else { Some(n) }
}

fn add_paths(set: &mut Vec<String>, p: &str) {
    let parts: Vec<&str> = p.split('/').filter(|s| !s.is_empty()).collect();
    for i in 1..=parts.len() {
        let s = parts[..i].join("/");
        if !set.contains(&s) {
            set.push(s);
        }
    }
}
fn card_folder(c: &Value) -> String {
    c.get("folder").and_then(|v| v.as_str()).unwrap_or("").to_string()
}

/// All folder paths in use or empty, with the ones above them, sorted by name (case-insensitive).
pub fn folder_paths(cards: &[Value], empties: &[String]) -> Vec<String> {
    let mut set: Vec<String> = Vec::new();
    for c in cards {
        add_paths(&mut set, &card_folder(c));
    }
    for e in empties {
        add_paths(&mut set, e);
    }
    set.sort_by(|a, b| cmp_ci(a, b));
    set
}

struct Node {
    path: String,
    name: String,
    children: Vec<usize>,
    objects: Vec<Value>,
}

fn node_json(arena: &[Node], i: usize) -> Value {
    let n = &arena[i];
    json!({
        "path": n.path,
        "name": n.name,
        "children": n.children.iter().map(|c| node_json(arena, *c)).collect::<Vec<_>>(),
        "objects": n.objects,
    })
}

/// The folder tree: {path:'', name:'', children:[node], objects:[card]} (children and objects sorted by name).
pub fn build_tree(cards: &[Value], empties: &[String]) -> Value {
    let paths = folder_paths(cards, empties);
    let mut arena: Vec<Node> = vec![Node { path: String::new(), name: String::new(), children: Vec::new(), objects: Vec::new() }];
    let mut map: HashMap<String, usize> = HashMap::new();
    map.insert(String::new(), 0);
    for p in &paths {
        let idx = arena.len();
        arena.push(Node { path: p.clone(), name: base_name(p), children: Vec::new(), objects: Vec::new() });
        map.insert(p.clone(), idx);
    }
    for p in &paths {
        let idx = map[p];
        let parent = parent_of(p);
        let pi = *map.get(&parent).unwrap_or(&0);
        arena[pi].children.push(idx);
    }
    for c in cards {
        let f = card_folder(c);
        let idx = *map.get(&f).unwrap_or(&0);
        arena[idx].objects.push(c.clone());
    }
    let names: Vec<String> = arena.iter().map(|n| n.name.clone()).collect();
    for n in arena.iter_mut() {
        n.objects.sort_by(|a, b| {
            let an = a.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let bn = b.get("name").and_then(|v| v.as_str()).unwrap_or("");
            cmp_ci(an, bn)
        });
        let mut ch = n.children.clone();
        ch.sort_by(|&a, &b| cmp_ci(&names[a], &names[b]));
        n.children = ch;
    }
    node_json(&arena, 0)
}

/// Objects in a folder and every folder inside it.
pub fn objects_in(cards: &[Value], path: &str) -> Vec<Value> {
    cards.iter().filter(|c| within(&card_folder(c), path)).cloned().collect()
}

/// The result of a folder plan: an error code, or the changes, the empties moved and the path map.
pub struct MovePlan {
    pub error: Option<&'static str>,
    pub changes: Vec<Value>,
    pub empties: Vec<String>,
    pub map: Option<Box<dyn Fn(&str) -> String>>,
}
impl MovePlan {
    fn err(e: &'static str) -> MovePlan {
        MovePlan { error: Some(e), changes: Vec::new(), empties: Vec::new(), map: None }
    }
    fn ok(changes: Vec<Value>, empties: Vec<String>, map: Box<dyn Fn(&str) -> String>) -> MovePlan {
        MovePlan { error: None, changes, empties, map: Some(map) }
    }
}

/// Move one object into a folder ("" = top level): {changes} or {error: 'folder'}.
pub fn plan_move_object(cards: &[Value], uuid: &str, folder: &str) -> Value {
    let Some(f) = clean_path(folder) else { return json!({"error": "folder"}) };
    let Some(c) = cards.iter().find(|c| c.get("uuid").and_then(|v| v.as_str()) == Some(uuid)) else {
        return json!({"error": "folder"});
    };
    if card_folder(c) == f { json!({"changes": []}) } else { json!({"changes": [{"uuid": uuid, "folder": f}]}) }
}

/// Re-root every path under `from` to `to` (rename and move are the same thing); empties follow.
pub fn plan_move_folder(cards: &[Value], from: &str, to: &str, empties: &[String]) -> MovePlan {
    let (f, t) = match (clean_path(from), clean_path(to)) {
        (Some(f), Some(t)) if !f.is_empty() && !t.is_empty() => (f, t),
        _ => return MovePlan::err("folder"),
    };
    if f == t {
        return MovePlan::ok(Vec::new(), empties.to_vec(), Box::new(|p: &str| p.to_string()));
    }
    if within(&t, &f) {
        return MovePlan::err("inside"); // a folder cannot go into itself
    }
    let re = {
        let (f, t) = (f.clone(), t.clone());
        move |p: &str| -> String { if within(p, &f) { format!("{}{}", t, &p[f.len()..]) } else { p.to_string() } }
    };
    let all = folder_paths(cards, empties);
    if all.iter().any(|p| *p == t) && t != f {
        return MovePlan::err("exists");
    }
    if all.iter().filter(|p| within(p, &f)).any(|p| depth_of(&re(p)) > DEPTH) {
        return MovePlan::err("deep");
    }
    let changes: Vec<Value> = cards
        .iter()
        .filter(|c| within(&card_folder(c), &f))
        .map(|c| json!({"uuid": c.get("uuid").cloned().unwrap_or(Value::Null), "folder": re(&card_folder(c))}))
        .collect();
    let mapped: Vec<String> = empties.iter().map(|e| re(e)).collect();
    MovePlan::ok(changes, mapped, Box::new(re))
}

/// Drag a folder into another ("" = top level): it keeps its own name.
pub fn plan_drop_folder(cards: &[Value], from: &str, into: &str, empties: &[String]) -> MovePlan {
    let i = clean_path(into).unwrap_or_default();
    let to = join(&i, &base_name(from));
    plan_move_folder(cards, from, &to, empties)
}

/// Remove a folder, not its objects: they go up to its parent; folders inside it go up a level with them.
pub fn plan_remove_folder(cards: &[Value], path: &str, empties: &[String]) -> MovePlan {
    let Some(f) = clean_path(path).filter(|f| !f.is_empty()) else { return MovePlan::err("folder") };
    let up = parent_of(&f);
    let re = {
        let (f, up) = (f.clone(), up.clone());
        move |p: &str| -> String {
            if p == f {
                up.clone()
            } else if within(p, &f) {
                join(&up, &p[f.len() + 1..])
            } else {
                p.to_string()
            }
        }
    };
    let changes: Vec<Value> = cards
        .iter()
        .filter(|c| within(&card_folder(c), &f))
        .map(|c| json!({"uuid": c.get("uuid").cloned().unwrap_or(Value::Null), "folder": re(&card_folder(c))}))
        .collect();
    let mapped: Vec<String> = empties.iter().filter(|e| **e != f).map(|e| re(e)).collect();
    MovePlan::ok(changes, mapped, Box::new(re))
}

/// Search all objects: name, maker, model, category or folder (every word must be in one of them).
pub fn search(cards: &[Value], q: &str) -> Vec<Value> {
    let lower = q.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let field = |c: &Value, k: &str| -> String {
        match c.get(k) {
            None | Some(Value::Null) => String::new(),
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
        }
    };
    cards
        .iter()
        .filter(|c| {
            let hay = format!(
                "{} \n {} \n {} \n {} \n {}",
                field(c, "name"),
                field(c, "maker"),
                field(c, "model"),
                field(c, "category"),
                field(c, "folder")
            )
            .to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .cloned()
        .collect()
}

/// Empty folders that are still empty (an object arrived in some: they are real folders now).
pub fn still_empty(cards: &[Value], empties: &[String]) -> Vec<String> {
    empties.iter().filter(|e| !cards.iter().any(|c| within(&card_folder(c), e))).cloned().collect()
}
