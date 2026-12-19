//! myobjects/folders.js: the folder tree of "My objects" (0.14 MW.503), DOM-free and server-free.
//!
//! A folder is a path "Kitchen/Sinks" (up to 4 levels, each 1-40 characters: the same rule as the server's filing,
//! LibraryPrivate::cleanFolder). An object's folder is a path string ("" = top level). Every `plan_*` function returns
//! the list of { uuid, folder } changes to send; nothing is changed here.

use crate::js::locale_compare;
use serde_json::{Map, Value, json};

pub const DEPTH: usize = 4;
pub const PART: usize = 40;

fn clean_parts(s: &str) -> Vec<String> {
    s.split('/').map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).collect()
}

/// `cleanPath(s)`: "Kitchen / Sinks/" -> "Kitchen/Sinks"; None when not a folder (too deep, a part too long); "" for the top level.
pub fn clean_path(s: &str) -> Option<String> {
    let parts: Vec<String> = clean_parts(s);
    if parts.len() > DEPTH || parts.iter().any(|p| p.chars().count() > PART) {
        return None;
    }
    Some(parts.join("/"))
}
/// `baseName(p)`.
pub fn base_name(p: &str) -> String {
    p.rsplit('/').next().unwrap_or("").to_string()
}
/// `parentOf(p)`.
pub fn parent_of(p: &str) -> String {
    p.rsplit_once('/').map_or_else(String::new, |(a, _)| a.to_string())
}
/// `join(a, b)`.
pub fn join(a: &str, b: &str) -> String {
    if a.is_empty() { b.to_string() } else { format!("{a}/{b}") }
}
/// `depthOf(p)`.
pub fn depth_of(p: &str) -> usize {
    if p.is_empty() { 0 } else { p.split('/').count() }
}
/// `within(p, root)`: true when `p` is `root` or inside it.
pub fn within(p: &str, root: &str) -> bool {
    !root.is_empty() && (p == root || p.starts_with(&format!("{root}/")))
}
/// `cleanName(s)`: a part with no "/" and a valid name, else None.
pub fn clean_name(s: &str) -> Option<String> {
    let n = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if !n.is_empty() && !n.contains('/') && n.chars().count() <= PART { Some(n) } else { None }
}
fn card_folder(c: &Value) -> String {
    c.get("folder").and_then(Value::as_str).unwrap_or("").to_string()
}
fn card_uuid(c: &Value) -> String {
    c.get("uuid").and_then(Value::as_str).unwrap_or("").to_string()
}
/// All folder paths in use or empty, with the ones above them, sorted by name (base sensitivity).
pub fn folder_paths(cards: &[Value], empties: &[Value]) -> Vec<String> {
    let mut set: Vec<String> = Vec::new();
    let add = |p: &str, set: &mut Vec<String>| {
        let parts: Vec<&str> = p.split('/').filter(|x| !x.is_empty()).collect();
        for i in 1..=parts.len() {
            let q = parts.iter().take(i).copied().collect::<Vec<_>>().join("/");
            if !set.contains(&q) {
                set.push(q);
            }
        }
    };
    for c in cards {
        add(&card_folder(c), &mut set);
    }
    for e in empties {
        add(e.as_str().unwrap_or(""), &mut set);
    }
    set.sort_by(|a, b| locale_compare(a, b).total_cmp(&0.0));
    set
}
/// `buildTree(cards, empties)` -> `{ path, name, children, objects }` (children and objects sorted by name).
pub fn build_tree(cards: &[Value], empties: &[Value]) -> Value {
    #[derive(Clone)]
    struct Node {
        path: String,
        name: String,
        children: Vec<String>,
        objects: Vec<Value>,
    }
    let mut nodes: Vec<Node> = vec![Node { path: String::new(), name: String::new(), children: Vec::new(), objects: Vec::new() }];
    for p in folder_paths(cards, empties) {
        let n = Node { path: p.clone(), name: base_name(&p), children: Vec::new(), objects: Vec::new() };
        nodes.push(n);
        let parent = parent_of(&p);
        if let Some(pi) = nodes.iter().position(|x| x.path == parent)
            && let Some(par) = nodes.get_mut(pi)
        {
            par.children.push(p);
        }
    }
    for c in cards {
        let f = card_folder(c);
        if let Some(i) = nodes.iter().position(|x| x.path == f) {
            if let Some(n) = nodes.get_mut(i) {
                n.objects.push(c.clone());
            }
        } else if let Some(root) = nodes.first_mut() {
            root.objects.push(c.clone());
        }
    }
    let by_name = |a: &Value, b: &Value| {
        let na = a.get("name").and_then(Value::as_str).unwrap_or("");
        let nb = b.get("name").and_then(Value::as_str).unwrap_or("");
        locale_compare(na, nb).total_cmp(&0.0)
    };
    for n in nodes.iter_mut() {
        n.objects.sort_by(by_name);
        n.children.sort_by(|a, b| locale_compare(&base_name(a), &base_name(b)).total_cmp(&0.0));
    }
    fn to_json(path: &str, nodes: &[Node]) -> Value {
        let Some(n) = nodes.iter().find(|x| x.path == path) else {
            return json!({ "path": "", "name": "", "children": [], "objects": [] });
        };
        let mut m = Map::new();
        m.insert("path".into(), json!(n.path));
        m.insert("name".into(), json!(n.name));
        m.insert("children".into(), Value::Array(n.children.iter().map(|c| to_json(c, nodes)).collect()));
        m.insert("objects".into(), Value::Array(n.objects.clone()));
        Value::Object(m)
    }
    to_json("", &nodes)
}
/// `objectsIn(cards, path)`: objects in a folder and every folder inside it.
pub fn objects_in(cards: &[Value], path: &str) -> Vec<Value> {
    cards.iter().filter(|c| within(&card_folder(c), path)).cloned().collect()
}
/// `planMoveObject(cards, uuid, folder)`.
pub fn plan_move_object(cards: &[Value], uuid: &str, folder: &str) -> Value {
    let Some(f) = clean_path(folder) else {
        return json!({ "error": "folder" });
    };
    let Some(c) = cards.iter().find(|x| card_uuid(x) == uuid) else {
        return json!({ "error": "folder" });
    };
    if card_folder(c) == f {
        return json!({ "changes": [] });
    }
    json!({ "changes": [{ "uuid": uuid, "folder": f }] })
}
fn plan_changes(cards: &[Value], f: &str, re: &dyn Fn(&str) -> String) -> Vec<Value> {
    cards.iter().filter(|c| within(&card_folder(c), f)).map(|c| json!({ "uuid": card_uuid(c), "folder": re(&card_folder(c)) })).collect()
}
/// `planMoveFolder(cards, from, to, empties)`: re-root every path under `from` to `to` (rename and move are the same).
pub fn plan_move_folder(cards: &[Value], from: &str, to: &str, empties: &[Value]) -> Value {
    let (Some(f), Some(t)) = (clean_path(from), clean_path(to)) else {
        return json!({ "error": "folder" });
    };
    if f.is_empty() || t.is_empty() {
        return json!({ "error": "folder" });
    }
    if f == t {
        return json!({ "changes": [], "empties": empties, "map": "identity" });
    }
    if within(&t, &f) {
        return json!({ "error": "inside" });
    }
    let re = |p: &str| -> String {
        if within(p, &f) {
            match p.strip_prefix(&f) {
                Some(rest) => format!("{t}{rest}"),
                None => p.to_string(),
            }
        } else {
            p.to_string()
        }
    };
    let all = folder_paths(cards, empties);
    if all.contains(&t) {
        return json!({ "error": "exists" });
    }
    if all.iter().filter(|p| within(p, &f)).any(|p| depth_of(&re(p)) > DEPTH) {
        return json!({ "error": "deep" });
    }
    let changes = plan_changes(cards, &f, &re);
    let mapped_empties: Vec<Value> = empties.iter().map(|e| Value::from(re(e.as_str().unwrap_or("")))).collect();
    json!({ "changes": changes, "empties": mapped_empties })
}
/// `planDropFolder(cards, from, into, empties)`: drag a folder into another ("" = top level), keeping its own name.
pub fn plan_drop_folder(cards: &[Value], from: &str, into: &str, empties: &[Value]) -> Value {
    let base = base_name(from);
    let parent = clean_path(into).unwrap_or_default();
    plan_move_folder(cards, from, &join(&parent, &base), empties)
}
/// `planRemoveFolder(cards, path, empties)`: remove a folder, not its objects (they go up to its parent).
pub fn plan_remove_folder(cards: &[Value], path: &str, empties: &[Value]) -> Value {
    let Some(f) = clean_path(path).filter(|p| !p.is_empty()) else {
        return json!({ "error": "folder" });
    };
    let up = parent_of(&f);
    let re = |p: &str| -> String {
        if p == f {
            up.clone()
        } else if within(p, &f) {
            join(&up, &p[f.len() + 1..])
        } else {
            p.to_string()
        }
    };
    let changes = plan_changes(cards, &f, &re);
    let mapped: Vec<Value> =
        empties.iter().filter(|e| e.as_str() != Some(f.as_str())).map(|e| Value::from(re(e.as_str().unwrap_or("")))).collect();
    json!({ "changes": changes, "empties": mapped })
}
/// Apply a plan's `changes` to the cards and return the new cards (the test's `set`), also useful to a host.
pub fn apply_plan(cards: &[Value], plan: &Value) -> Vec<Value> {
    let changes = plan.get("changes").and_then(Value::as_array).cloned().unwrap_or_default();
    cards
        .iter()
        .map(|c| {
            let u = card_uuid(c);
            if let Some(ch) = changes.iter().find(|x| x.get("uuid").and_then(Value::as_str) == Some(u.as_str()))
                && let Some(folder) = ch.get("folder").and_then(Value::as_str)
            {
                let mut o = c.as_object().cloned().unwrap_or_default();
                o.insert("folder".into(), json!(folder));
                return Value::Object(o);
            }
            c.clone()
        })
        .collect()
}
/// `search(cards, q)`: name, maker, model, category or folder (every word must be in one of them).
pub fn search(cards: &[Value], q: &str) -> Vec<Value> {
    let words: Vec<String> = q.to_lowercase().split_whitespace().map(str::to_string).collect();
    if words.is_empty() {
        return Vec::new();
    }
    cards
        .iter()
        .filter(|c| {
            let field = |k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_lowercase();
            let hay =
                format!("{} \n {} \n {} \n {} \n {}", field("name"), field("maker"), field("model"), field("category"), field("folder"));
            words.iter().all(|w| hay.contains(w))
        })
        .cloned()
        .collect()
}
/// `sizeText(bytes)` from keep-store.js: bytes, KB or MB with the reference's decimals.
pub fn size_text(b: f64) -> String {
    if b < 1024.0 {
        format!("{} B", crate::js::num_to_string(b))
    } else if b < 1_048_576.0 {
        let v = if b < 10_240.0 { format!("{:.1}", b / 1024.0) } else { format!("{:.0}", b / 1024.0) };
        format!("{v} KB")
    } else {
        format!("{:.1} MB", b / 1_048_576.0)
    }
}

/// `stillEmpty(cards, empties)`: empty folders that are still empty.
pub fn still_empty(cards: &[Value], empties: &[Value]) -> Vec<Value> {
    empties
        .iter()
        .filter(|e| {
            let p = e.as_str().unwrap_or("");
            !cards.iter().any(|c| within(&card_folder(c), p))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cards() -> Vec<Value> {
        ["Basin", "Tap", "Oven", "Bin", "Chair"]
            .iter()
            .enumerate()
            .map(|(i, name)| {
                json!({ "uuid": format!("u{i}"), "name": name, "maker": if i == 1 { "Acme" } else { "" }, "model": "", "category": "x", "folder": "" })
            })
            .collect()
    }

    #[test]
    fn folders_move_nest_remove_and_search() {
        assert_eq!(clean_path(" Kitchen / Sinks/ ").as_deref(), Some("Kitchen/Sinks"));
        assert_eq!(clean_path("").as_deref(), Some(""));
        assert_eq!(clean_path("a/b/c/d/e"), None);
        assert_eq!(clean_path(&"x".repeat(41)), None);
        assert_eq!(clean_path(&"x".repeat(40)), Some("x".repeat(40)));
        assert_eq!(clean_name("a/b"), None);
        assert_eq!(clean_name("  "), None);
        assert_eq!(clean_name(" Kitchen ").as_deref(), Some("Kitchen"));
        let mut cs = cards();
        for (u, f) in [("u0", "Kitchen"), ("u1", "Kitchen"), ("u2", "Kitchen/Sinks")] {
            cs = apply_plan(&cs, &plan_move_object(&cs, u, f));
        }
        let tree = build_tree(&cs, &[]);
        assert_eq!(tree["children"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(tree["children"][0]["name"], json!("Kitchen"));
        let names: Vec<&str> = tree["children"][0]["objects"].as_array().into_iter().flatten().filter_map(|c| c["name"].as_str()).collect();
        assert_eq!(names.join(","), "Basin,Tap");
        assert_eq!(tree["children"][0]["children"][0]["path"], json!("Kitchen/Sinks"));
        assert_eq!(tree["children"][0]["children"][0]["objects"][0]["name"], json!("Oven"));
        assert_eq!(tree["objects"].as_array().map_or(0, Vec::len), 2);
        assert_eq!(objects_in(&cs, "Kitchen").len(), 3);
        assert_eq!(objects_in(&cs, "Kitchen/Sinks").len(), 1);
        assert_eq!(plan_move_object(&cs, "u0", "Kitchen")["changes"].as_array().map_or(0, Vec::len), 0);
        assert_eq!(plan_move_object(&cs, "u0", "a/b/c/d/e")["error"], json!("folder"));
        assert_eq!(plan_move_object(&cs, "nope", "x")["error"], json!("folder"));
        let hit = search(&cs, "oven");
        assert_eq!(hit.len(), 1);
        assert_eq!(hit[0]["folder"], json!("Kitchen/Sinks"));
        assert_eq!(search(&cs, "acme").len(), 1);
        assert_eq!(search(&cs, "kitchen").len(), 3);
        assert_eq!(search(&cs, "tap kitchen").len(), 1);
        assert!(search(&cs, "").is_empty());
        assert!(search(&cs, "zzz").is_empty());
        let rm = plan_remove_folder(&cs, "Kitchen/Sinks", &[json!("Kitchen/Sinks"), json!("Empty")]);
        assert_eq!(rm["changes"].as_array().map_or(0, Vec::len), 1);
        assert_eq!(rm["changes"][0]["uuid"], json!("u2"));
        assert_eq!(rm["changes"][0]["folder"], json!("Kitchen"));
        assert_eq!(rm["empties"][0], json!("Empty"));
        cs = apply_plan(&cs, &rm);
        assert_eq!(cs.len(), 5);
        assert_eq!(cs.iter().find(|c| c["uuid"] == json!("u2")).unwrap_or(&Value::Null)["folder"], json!("Kitchen"));
        let mut deep = cards();
        deep[0]["folder"] = json!("A/B/C");
        deep[1]["folder"] = json!("A");
        let rm2 = plan_remove_folder(&deep, "A", &[]);
        let find = |plan: &Value, u: &str| -> String {
            plan["changes"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|c| c["uuid"] == json!(u))
                .and_then(|c| c["folder"].as_str())
                .unwrap_or("?")
                .to_string()
        };
        assert_eq!(find(&rm2, "u0"), "B/C");
        assert_eq!(find(&rm2, "u1"), "");
        let mv = plan_move_folder(&cs, "Kitchen", "Cook", &[json!("Kitchen/Deep")]);
        assert_eq!(mv["changes"].as_array().map_or(0, Vec::len), 3);
        assert!(mv["changes"].as_array().is_some_and(|a| a.iter().all(|c| c["folder"] == json!("Cook"))));
        assert_eq!(mv["empties"][0], json!("Cook/Deep"));
        assert_eq!(plan_move_folder(&cs, "Kitchen", "Kitchen/Sinks", &[])["error"], json!("inside"));
        assert_eq!(plan_move_folder(&cs, "Kitchen", "Kitchen", &[])["changes"].as_array().map_or(0, Vec::len), 0);
        assert_eq!(
            plan_move_folder(&[json!({"uuid":"a","folder":"X"}), json!({"uuid":"b","folder":"Y"})], "X", "Y", &[])["error"],
            json!("exists")
        );
        assert_eq!(
            plan_move_folder(&[json!({"uuid":"a","folder":"X/p/q"}), json!({"uuid":"b","folder":"Z/y/y"})], "X", "Z/y/y/X", &[])["error"],
            json!("deep")
        );
        let dr = plan_drop_folder(&cs, "Kitchen", "Home", &[]);
        assert!(dr["changes"].as_array().is_some_and(|a| a.iter().all(|c| c["folder"] == json!("Home/Kitchen"))));
        assert_eq!(plan_drop_folder(&cs, "Kitchen", "", &[])["changes"].as_array().map_or(0, Vec::len), 0);
        assert_eq!(plan_drop_folder(&[json!({"uuid":"a","folder":"H/K"})], "H/K", "", &[])["changes"][0]["folder"], json!("K"));
        assert_eq!(still_empty(&cs, &[json!("Kitchen"), json!("Nothing")]), vec![json!("Nothing")]);
        assert_eq!(folder_paths(&[json!({"folder":"a/b"})], &[json!("c")]).join(","), "a,a/b,c");
        assert_eq!(size_text(512.0), "512 B");
        assert_eq!(size_text(2048.0), "2.0 KB");
        assert_eq!(size_text(12288.0), "12 KB");
        assert_eq!(size_text(1_572_864.0), "1.5 MB");
    }
}
