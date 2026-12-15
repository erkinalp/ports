//! My objects: `myobjects/folders.js` (0.14 MW.503, the folder tree of "My objects", DOM-free and server-free) and
//! PartCraft's `my-objects-pc.js` `bodyMesh` (the object's 3D body as `{ positions (mm), indices }` or none).
//!
//! A folder is a path "Kitchen/Sinks" (up to 4 levels, each 1-40 characters: the same rule as the server's filing).
//! An object's folder is a path string ("" = top level). Every `plan_*` function returns the list of `{ uuid, folder }`
//! changes to send; nothing is changed here. `body_mesh` is a box (24 points, 12 outward triangles) or a mesh (at most
//! 200 000 triangles; a triangle with an index out of range is dropped; a non-finite coordinate gives none).

use crate::js;
use crate::jv;
use serde_json::Value;

/// Folder levels.
pub const DEPTH: usize = 4;
/// Characters in one part of a path.
pub const PART: usize = 40;
/// Triangles in one object body.
pub const MAX_TRIS: usize = 200_000;

fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut ws = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !ws {
                out.push(' ');
                ws = true;
            }
        } else {
            out.push(c);
            ws = false;
        }
    }
    out
}

/// `cleanPath(s)`: "Kitchen / Sinks/" → "Kitchen/Sinks"; none when it is not a folder (too deep, a part too long);
/// "" for the top level.
pub fn clean_path(s: Option<&str>) -> Option<String> {
    let raw = s.unwrap_or("");
    let mut parts: Vec<String> = Vec::new();
    for p in raw.split('/') {
        let n = js::trim(&collapse_ws(p)).to_string();
        if !n.is_empty() {
            parts.push(n);
        }
    }
    if parts.len() > DEPTH || parts.iter().any(|p| p.chars().count() > PART) {
        return None;
    }
    Some(parts.join("/"))
}

/// `baseName(p)`: the last part of a path.
pub fn base_name(p: &str) -> String {
    p.split('/').next_back().unwrap_or("").to_string()
}

/// `parentOf(p)`: a path without its last part.
pub fn parent_of(p: &str) -> String {
    let parts: Vec<&str> = p.split('/').collect();
    let n = parts.len();
    if n <= 1 {
        return String::new();
    }
    parts.get(..n.saturating_sub(1)).unwrap_or(&[]).join("/")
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

/// `cleanName(s)`: a part has no "/" and is a valid name: the clean name or none.
pub fn clean_name(s: Option<&str>) -> Option<String> {
    let n = js::trim(&collapse_ws(s.unwrap_or(""))).to_string();
    if n.is_empty() || n.contains('/') || n.chars().count() > PART { None } else { Some(n) }
}

fn field<'a>(v: &'a Value, k: &str) -> Option<&'a Value> {
    match v {
        Value::Object(o) => o.get(k),
        _ => None,
    }
}
fn str_field<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    field(v, k).and_then(Value::as_str)
}
fn folder_of(c: &Value) -> &str {
    str_field(c, "folder").unwrap_or("")
}

/// `folderPaths(cards, empties)`: all folder paths in use or empty, with the ones above them, sorted by name
/// (`localeCompare` with base sensitivity: case-insensitive first, then as written).
pub fn folder_paths(cards: &[Value], empties: &[String]) -> Vec<String> {
    let mut set: Vec<String> = Vec::new();
    let mut add = |p: &str| {
        let parts: Vec<&str> = p.split('/').filter(|x| !x.is_empty()).collect();
        for i in 1..=parts.len() {
            let path = parts.get(..i).unwrap_or(&[]).join("/");
            if !set.contains(&path) {
                set.push(path);
            }
        }
    };
    for c in cards {
        add(folder_of(c));
    }
    for e in empties {
        add(e);
    }
    set.sort_by(|a, b| cmp_base(a, b));
    set
}

/// The JS `localeCompare(b, undefined, { sensitivity: 'base' })` for path names: base letters first, then the
/// written form as the tie-break.
fn cmp_base(a: &str, b: &str) -> std::cmp::Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| a.cmp(b))
}

/// One node of the folder tree (`{ path, name, children, objects }`).
#[derive(Clone, Debug, PartialEq)]
pub struct FolderNode {
    pub path: String,
    pub name: String,
    pub children: Vec<FolderNode>,
    pub objects: Vec<Value>,
}

impl FolderNode {
    /// The node as the JS object.
    pub fn to_json(&self) -> Value {
        jv::obj(vec![
            ("path", self.path.as_str().into()),
            ("name", self.name.as_str().into()),
            ("children", Value::Array(self.children.iter().map(FolderNode::to_json).collect())),
            ("objects", Value::Array(self.objects.clone())),
        ])
    }
}

/// `buildTree(cards, empties)` → the root node (path "", name "", children and objects sorted by name).
pub fn build_tree(cards: &[Value], empties: &[String]) -> FolderNode {
    let paths = folder_paths(cards, empties);
    let mut nodes: Vec<FolderNode> =
        paths.iter().map(|p| FolderNode { path: p.clone(), name: base_name(p), children: Vec::new(), objects: Vec::new() }).collect();
    // children are attached after every node exists: assemble bottom-up by path
    let mut children_of: Vec<Vec<String>> = vec![Vec::new(); nodes.len()];
    let mut root_children: Vec<String> = Vec::new();
    for p in &paths {
        let parent = parent_of(p);
        if parent.is_empty() {
            root_children.push(p.clone());
        } else if let Some(i) = paths.iter().position(|x| *x == parent)
            && let Some(v) = children_of.get_mut(i)
        {
            v.push(p.clone());
        }
    }
    // sort cards into their folders
    let mut root_objects: Vec<Value> = Vec::new();
    let mut objects_of: Vec<Vec<Value>> = vec![Vec::new(); nodes.len()];
    for c in cards {
        let folder = folder_of(c);
        match paths.iter().position(|x| x == folder) {
            Some(i) => {
                if let Some(v) = objects_of.get_mut(i) {
                    v.push(c.clone());
                }
            }
            None => root_objects.push(c.clone()),
        }
    }
    for (i, node) in nodes.iter_mut().enumerate() {
        node.objects = objects_of.get(i).cloned().unwrap_or_default();
        node.objects.sort_by(|a, b| cmp_base(&js::string_of(field(a, "name")), &js::string_of(field(b, "name"))));
    }
    // build the tree by a recursive walk over the path list (no cycles: paths are clean)
    fn sub(
        path: &str,
        paths: &[String],
        nodes: &[FolderNode],
        children_of: &[Vec<String>],
        visiting: &[String],
        depth: usize,
    ) -> Vec<FolderNode> {
        if depth > DEPTH + 2 {
            return Vec::new();
        }
        let Some(i) = paths.iter().position(|x| x == path) else { return Vec::new() };
        if visiting.iter().any(|v| v == path) {
            return Vec::new();
        }
        let mut visiting2 = visiting.to_vec();
        visiting2.push(path.to_string());
        let mut kids: Vec<FolderNode> = Vec::new();
        if let Some(list) = children_of.get(i) {
            for child in list {
                let mut node = nodes.get(i).cloned().unwrap_or(FolderNode {
                    path: path.to_string(),
                    name: base_name(path),
                    children: Vec::new(),
                    objects: Vec::new(),
                });
                node.path = child.clone();
                node.name = base_name(child);
                node.children = sub(child, paths, nodes, children_of, &visiting2, depth.saturating_add(1));
                // the child's own objects, not the parent's
                if let Some(ci) = paths.iter().position(|x| x == child)
                    && let Some(n) = nodes.get(ci)
                {
                    node.objects = n.objects.clone();
                }
                kids.push(node);
            }
        }
        kids.sort_by(|a, b| cmp_base(&a.name, &b.name));
        kids
    }
    let mut children: Vec<FolderNode> = Vec::new();
    for child in &root_children {
        let mut node = FolderNode { path: child.clone(), name: base_name(child), children: Vec::new(), objects: Vec::new() };
        if let Some(ci) = paths.iter().position(|x| x == child) {
            if let Some(n) = nodes.get(ci) {
                node.objects = n.objects.clone();
            }
            node.children = sub(child, &paths, &nodes, &children_of, &[], 1);
        }
        children.push(node);
    }
    children.sort_by(|a, b| cmp_base(&a.name, &b.name));
    root_objects.sort_by(|a, b| cmp_base(&js::string_of(field(a, "name")), &js::string_of(field(b, "name"))));
    FolderNode { path: String::new(), name: String::new(), children, objects: root_objects }
}

/// `objectsIn(cards, path)`: objects in a folder and every folder inside it.
pub fn objects_in(cards: &[Value], path: &str) -> Vec<Value> {
    cards.iter().filter(|c| within(folder_of(c), path)).cloned().collect()
}

/// One change of a plan: `{ uuid, folder }`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub uuid: String,
    pub folder: String,
}

/// The plan of a folder move or removal: its changes, its empty folders and the mapping of paths.
#[derive(Clone, Debug)]
pub struct FolderPlan {
    pub changes: Vec<Change>,
    pub empties: Vec<String>,
    map_op: MapOp,
}

#[derive(Clone, Debug)]
enum MapOp {
    Identity,
    Reroot { from: String, to: String },
    Remove { path: String },
}

impl FolderPlan {
    /// The JS `map(p)`: every path under the old folder mapped to where it lives now.
    pub fn map(&self, p: &str) -> String {
        match &self.map_op {
            MapOp::Identity => p.to_string(),
            MapOp::Reroot { from, to } => {
                if within(p, from) {
                    format!("{to}{}", p.strip_prefix(from.as_str()).unwrap_or(""))
                } else {
                    p.to_string()
                }
            }
            MapOp::Remove { path } => {
                let up = parent_of(path);
                if p == path {
                    up
                } else if within(p, path) {
                    let rest = p.strip_prefix(path.as_str()).unwrap_or("").strip_prefix('/').unwrap_or("");
                    join(&up, rest)
                } else {
                    p.to_string()
                }
            }
        }
    }
}

/// The result of a plan: an error code in words (`folder`, `inside`, `exists`, `deep`), or the plan.
#[derive(Clone, Debug)]
pub enum PlanResult {
    Error(&'static str),
    Plan(FolderPlan),
}

/// `planMoveObject(cards, uuid, folder)`: move one object into a folder ("" = top level).
pub fn plan_move_object(cards: &[Value], uuid: &str, folder: &str) -> PlanResult {
    let Some(f) = clean_path(Some(folder)) else { return PlanResult::Error("folder") };
    let Some(c) = cards.iter().find(|c| str_field(c, "uuid") == Some(uuid)) else { return PlanResult::Error("folder") };
    if folder_of(c) == f {
        PlanResult::Plan(FolderPlan { changes: Vec::new(), empties: Vec::new(), map_op: MapOp::Identity })
    } else {
        PlanResult::Plan(FolderPlan {
            changes: vec![Change { uuid: uuid.to_string(), folder: f }],
            empties: Vec::new(),
            map_op: MapOp::Identity,
        })
    }
}

/// `planMoveFolder(cards, from, to, empties)`: re-root every path under `from` to `to` (rename and move are the same
/// thing); empties follow.
pub fn plan_move_folder(cards: &[Value], from: &str, to: &str, empties: &[String]) -> PlanResult {
    let Some(f) = clean_path(Some(from)).filter(|x| !x.is_empty()) else { return PlanResult::Error("folder") };
    let Some(t) = clean_path(Some(to)).filter(|x| !x.is_empty()) else { return PlanResult::Error("folder") };
    let plan = |changes: Vec<Change>, empties: Vec<String>, map_op: MapOp| {
        PlanResult::Plan(FolderPlan { changes, empties, map_op: map_op.clone() })
    };
    if f == t {
        return plan(Vec::new(), empties.to_vec(), MapOp::Identity);
    }
    if within(&t, &f) {
        return PlanResult::Error("inside");
    }
    let re = |p: &str| -> String { if within(p, &f) { format!("{t}{}", p.strip_prefix(f.as_str()).unwrap_or("")) } else { p.to_string() } };
    let all = folder_paths(cards, empties);
    if all.contains(&t) && t != f {
        return PlanResult::Error("exists");
    }
    if all.iter().filter(|p| within(p, &f)).any(|p| depth_of(&re(p)) > DEPTH) {
        return PlanResult::Error("deep");
    }
    let changes: Vec<Change> = cards
        .iter()
        .filter(|c| within(folder_of(c), &f))
        .map(|c| Change { uuid: str_field(c, "uuid").unwrap_or("").to_string(), folder: re(folder_of(c)) })
        .collect();
    let empties2: Vec<String> = empties.iter().map(|e| re(e)).collect();
    plan(changes, empties2, MapOp::Reroot { from: f, to: t })
}

/// `planDropFolder(cards, from, into, empties)`: drag a folder into another ("" = top level): it keeps its name.
pub fn plan_drop_folder(cards: &[Value], from: &str, into: Option<&str>, empties: &[String]) -> PlanResult {
    let base_dir = clean_path(into).unwrap_or_default();
    let to = join(&base_dir, &base_name(from));
    plan_move_folder(cards, from, &to, empties)
}

/// `planRemoveFolder(cards, path, empties)`: remove a folder, not its objects: they go up to its parent; folders
/// inside it go up a level with them.
pub fn plan_remove_folder(cards: &[Value], path: &str, empties: &[String]) -> PlanResult {
    let Some(f) = clean_path(Some(path)).filter(|x| !x.is_empty()) else { return PlanResult::Error("folder") };
    let up = parent_of(&f);
    let re = |p: &str| -> String {
        if p == f {
            up.clone()
        } else if within(p, &f) {
            let rest = p.strip_prefix(f.as_str()).unwrap_or("").strip_prefix('/').unwrap_or("");
            join(&up, rest)
        } else {
            p.to_string()
        }
    };
    let changes: Vec<Change> = cards
        .iter()
        .filter(|c| within(folder_of(c), &f))
        .map(|c| Change { uuid: str_field(c, "uuid").unwrap_or("").to_string(), folder: re(folder_of(c)) })
        .collect();
    let empties2: Vec<String> = empties.iter().filter(|e| **e != f).map(|e| re(e)).collect();
    PlanResult::Plan(FolderPlan { changes, empties: empties2, map_op: MapOp::Remove { path: f } })
}

/// `search(cards, q)`: search all objects by name, maker, model, category or folder (every word must be in one of
/// them).
pub fn search(cards: &[Value], q: &str) -> Vec<Value> {
    let words: Vec<String> = q.to_lowercase().split_whitespace().map(str::to_string).collect();
    if words.is_empty() {
        return Vec::new();
    }
    cards
        .iter()
        .filter(|c| {
            let fields: Vec<String> = ["name", "maker", "model", "category", "folder"].iter().map(|k| js::string_of(field(c, k))).collect();
            let hay = fields.join(" \n ").to_lowercase();
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .cloned()
        .collect()
}

/// `stillEmpty(cards, empties)`: empty folders that are still empty (an object arrived in one: they are real folders
/// now).
pub fn still_empty(cards: &[Value], empties: &[String]) -> Vec<String> {
    empties.iter().filter(|e| !cards.iter().any(|c| within(folder_of(c), e))).cloned().collect()
}

// ---- PartCraft's bodyMesh ---------------------------------------------------------------------------------------

/// A body's 3D mesh: positions (millimetres, x y z per point) and triangle indices.
#[derive(Clone, Debug, PartialEq)]
pub struct BodyMesh {
    pub positions: Vec<f64>,
    pub indices: Vec<u32>,
}

/// `Number(v)`: a JSON value as a JS number.
fn js_number(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => js::str_num(s),
        Some(_) => f64::NAN,
    }
}

/// `bodyMesh(body)`: the object's 3D body (a box, or a triangle mesh, millimetres) → points and indices, or none.
pub fn body_mesh(body: &Value) -> Option<BodyMesh> {
    let ty = str_field(body, "type")?;
    if ty == "box" {
        let w = js_number(field(body, "w"));
        let d = js_number(field(body, "d"));
        let h = js_number(field(body, "h"));
        let nz = |v: f64| if v.is_nan() || v == 0.0 { 0.0 } else { v };
        let x = nz(js_number(field(body, "x")));
        let y = nz(js_number(field(body, "y")));
        let z = nz(js_number(field(body, "z")));
        if !(w > 0.0 && d > 0.0 && h > 0.0) {
            return None;
        }
        let positions =
            vec![x, y, z, x + w, y, z, x + w, y + d, z, x, y + d, z, x, y, z + h, x + w, y, z + h, x + w, y + d, z + h, x, y + d, z + h];
        // outward, counter-clockwise from outside: bottom, top, front (low y), right, back, left
        let q = |a: u32, b: u32, c: u32, e: u32, out: &mut Vec<u32>| {
            out.extend_from_slice(&[a, b, c, a, c, e]);
        };
        let mut indices = Vec::with_capacity(36);
        q(0, 3, 2, 1, &mut indices);
        q(4, 5, 6, 7, &mut indices);
        q(0, 1, 5, 4, &mut indices);
        q(1, 2, 6, 5, &mut indices);
        q(2, 3, 7, 6, &mut indices);
        q(3, 0, 4, 7, &mut indices);
        return Some(BodyMesh { positions, indices });
    }
    if ty == "mesh" {
        let pos = field(body, "positions")?.as_array()?;
        let idx = field(body, "indices")?.as_array()?;
        let n = pos.len().checked_div(3).unwrap_or(0);
        let tris = idx.len().checked_div(3).unwrap_or(0);
        if n == 0 || idx.len() < 3 || tris > MAX_TRIS {
            return None;
        }
        let nf = js::f(n);
        let mut indices: Vec<u32> = Vec::new();
        let mut i = 0usize;
        while i.saturating_add(2) < idx.len() {
            let mut tri: [u32; 3] = [0; 3];
            let mut ok = true;
            for (k, slot) in tri.iter_mut().enumerate() {
                let raw = idx.get(i.saturating_add(k)).and_then(Value::as_f64);
                match raw {
                    Some(v) if v.is_finite() && v.trunc() == v && v >= 0.0 && v < nf => {
                        *slot = js::idx(v).and_then(|x| u32::try_from(x).ok()).unwrap_or(0);
                    }
                    _ => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                indices.extend_from_slice(&tri);
            }
            i = i.saturating_add(3);
        }
        if indices.is_empty() {
            return None;
        }
        // Number.isFinite only accepts a number
        let mut positions: Vec<f64> = Vec::with_capacity(n.saturating_mul(3));
        for v in pos.iter().take(n.saturating_mul(3)) {
            let x = v.as_f64()?;
            if !x.is_finite() {
                return None;
            }
            positions.push(x);
        }
        return Some(BodyMesh { positions, indices });
    }
    None
}

/// `sizeText(b)` (keep-store.js): "512 B", "1.5 KB" (one decimal under 10 KB, none up to 1 MB), "2.0 MB".
pub fn size_text(b: f64) -> String {
    if b < 1024.0 {
        return format!("{} B", crate::js::num_str(b));
    }
    if b < 1048576.0 {
        return if b < 10240.0 { format!("{:.1} KB", b / 1024.0) } else { format!("{:.0} KB", b / 1024.0) };
    }
    format!("{:.1} MB", b / 1048576.0)
}

/// keep-store.js `fail(e)`: the IndexedDB error name to the store's own code — quota is "full", an absent or blocked
/// database is "unavailable", anything else "failed".
pub fn keep_fail_code(name: Option<&str>) -> &'static str {
    match name {
        Some("QuotaExceededError") => "full",
        Some("unavailable") => "unavailable",
        _ => "failed",
    }
}

/// The Library API prefix of `my-objects.js`.
pub const API: &str = "/api/v1/library";
/// The largest item file the panel reads.
pub const MAX_ITEM_BYTES: usize = 8 * 1024 * 1024;

/// `isUuid(s)`: an RFC 4122-shaped id (8-4-4-4-12 hex, any case).
pub fn is_uuid(s: Option<&str>) -> bool {
    let t = s.unwrap_or("");
    let b = t.as_bytes();
    b.len() == 36 && b.iter().enumerate().all(|(i, &c)| if matches!(i, 8 | 13 | 18 | 23) { c == b'-' } else { c.is_ascii_hexdigit() })
}

/// `TOKEN.test(s)`: a library token `ccu_` and 20 to 80 letters / digits.
pub fn token_ok(s: &str) -> bool {
    s.strip_prefix("ccu_").is_some_and(|rest| (20..=80).contains(&rest.len()) && rest.bytes().all(|c| c.is_ascii_alphanumeric()))
}

/// `MyObjectsClient.itemJson`'s text check: over 8 MB (UTF-16 units, as `String.length`) or not JSON.
pub fn item_from_text(text: &str) -> Result<Value, &'static str> {
    if js::len16(text) > MAX_ITEM_BYTES {
        return Err("the object file is larger than 8 MB");
    }
    serde_json::from_str(text).map_err(|_| "the object file is not valid")
}

/// keep-store.js's two IndexedDB stores as a plain model: kept records by `uuid` (one value each) and the kept
/// folder paths under the key `folders`. The desktop has no IndexedDB; this is the same data and the same single
/// all-or-nothing `replace_all` write, with the same error codes as [`keep_fail_code`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeepStore {
    records: std::collections::BTreeMap<String, Value>,
    folders: Option<Vec<Value>>,
}

fn record_key(r: &Value) -> Option<String> {
    match r.get("uuid") {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(js::string_of(Some(&Value::String(n.to_string())))),
        _ => None,
    }
}

impl KeepStore {
    pub fn new() -> KeepStore {
        KeepStore::default()
    }
    /// `all()`: every kept record (the store's key order: by `uuid`), or none.
    pub fn all(&self) -> Vec<Value> {
        self.records.values().cloned().collect()
    }
    /// `folders()`: the kept folder paths, or none.
    pub fn folders(&self) -> Vec<Value> {
        self.folders.clone().unwrap_or_default()
    }
    /// `get(uuid)`: one kept record, or None.
    pub fn get(&self, uuid: &str) -> Option<Value> {
        self.records.get(uuid).cloned()
    }
    /// `clear()`: both stores emptied.
    pub fn clear(&mut self) {
        self.records.clear();
        self.folders = None;
    }
    /// `replaceAll(folders, records)`: the new whole copy in one transaction. Each record gets `bytes` when it has
    /// none (its `text`'s UTF-16 length, else 0); a record without a `uuid` fails the write (`failed`) and the old
    /// copy stays, nothing half-stored.
    pub fn replace_all(&mut self, folders: Vec<Value>, records: &[Value]) -> Result<(), &'static str> {
        let mut next: std::collections::BTreeMap<String, Value> = std::collections::BTreeMap::new();
        for r in records {
            if !jv::is_obj_like(Some(r)) {
                return Err("failed");
            }
            let Some(key) = record_key(r) else { return Err("failed") };
            let mut rec = r.clone();
            let has_bytes = r.get("bytes").is_some_and(|v| jv::truthy(Some(v)));
            if !has_bytes {
                let bytes = match r.get("text") {
                    Some(Value::String(t)) if !t.is_empty() => js::len16(t) as f64,
                    _ => 0.0,
                };
                jv::set(&mut rec, "bytes", jv::num(bytes));
            }
            next.insert(key, rec);
        }
        self.records = next;
        self.folders = Some(folders);
        Ok(())
    }
}

/// `mountMyObjectsPc`'s `fileName(card)`: the object name with only word characters, spaces, dots and dashes,
/// trimmed, at most 60 UTF-16 units (the caller adds `.item.json`).
pub fn file_name(card: &Value) -> String {
    let raw = match card.get("name") {
        Some(Value::String(s)) if !s.is_empty() => s.as_str(),
        _ => "object",
    };
    let kept: String = raw.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ' ' | '.' | '-')).collect();
    js::slice16(js::trim(&kept), 60)
}

/// `JSON.stringify(item, null, 1)`: the item.json the "Save the file" action downloads.
pub fn item_save_text(item: &Value) -> String {
    jv::stringify_pretty(item, 1)
}

/// `/^[a-z0-9-]+$/` for the panel's app slug.
pub fn app_slug_ok(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// `<svg[\s>]`: does the preview text carry an SVG element?
pub fn preview_is_svg(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut from = 0usize;
    while let Some(i) = s.get(from..).and_then(|x| x.find("<svg")) {
        let at = from + i + 4;
        if let Some(c) = s.get(at..).and_then(|x| x.chars().next()) {
            if c == '>' || js::is_ws(c) {
                return true;
            }
        }
        from = at;
        if from >= bytes.len() {
            break;
        }
    }
    false
}

/// `MyObjectsClient.itemJson`'s argument check: a uuid and a positive whole version.
pub fn item_ref_ok(uuid: Option<&str>, version: Option<&Value>) -> bool {
    if !is_uuid(uuid) {
        return false;
    }
    let v = js_plus(version);
    v.is_finite() && v > 0.0 && v.trunc() == v
}

/// JS unary `+v` for JSON values (missing → NaN).
fn js_plus(v: Option<&Value>) -> f64 {
    match v {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(s)) => js::str_num(s),
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Array(a)) => match a.len() {
            0 => 0.0,
            1 => js_plus(a.first()),
            _ => f64::NAN,
        },
        Some(Value::Object(_)) => f64::NAN,
    }
}

/// `MyObjectsClient.list`'s answer from the API's `data`: the items with a uuid, and the page numbers with the JS
/// coercion (`+d.page || 1`, ...).
pub fn parse_list(data: &Value, per: f64) -> Value {
    let items: Vec<Value> = jv::arr(data.get("items"))
        .iter()
        .filter(|x| jv::truthy(Some(x)) && is_uuid(x.get("uuid").and_then(Value::as_str)))
        .cloned()
        .collect();
    let or = |v: f64, fallback: f64| if v.is_nan() || v == 0.0 { fallback } else { v };
    let page = or(js_plus(data.get("page")), 1.0);
    let per_v = or(js_plus(data.get("per")), per);
    let total = or(js_plus(data.get("total")), 0.0);
    let limit = or(js_plus(data.get("limit")), 0.0);
    jv::obj(vec![
        ("items", Value::Array(items)),
        ("page", jv::num(page)),
        ("per", jv::num(per_v)),
        ("total", jv::num(total)),
        ("limit", jv::num(limit)),
    ])
}

/// What `MyObjectsClient.call` refuses with: the message, the HTTP status, whether the API is closed and whether
/// the sign-in ended.
#[derive(Clone, Debug, PartialEq)]
pub struct ApiError {
    pub message: String,
    pub status: f64,
    pub closed: bool,
    pub ended: bool,
}

/// `MyObjectsClient.call`'s decision from the HTTP status and the parsed JSON answer: the `data` (or `{}`) on
/// success, or the refusal the panel shows.
pub fn api_result(path: &str, status: f64, ok: bool, json: Option<&Value>) -> Result<Value, ApiError> {
    if status == 401.0 {
        return Err(ApiError { message: crate::i18n::t("myobj.signin.ended", &[]), status: 401.0, closed: false, ended: true });
    }
    if status == 404.0 && path.contains("my-items") {
        return Err(ApiError { message: crate::i18n::t("myobj.closed", &[]), status: 404.0, closed: true, ended: false });
    }
    let json = json.filter(|j| !j.is_null());
    if !ok || json.is_none() || json.is_some_and(|j| jv::is_str(j.get("status"), "error")) {
        let message = match json {
            Some(j) => match j.get("message").and_then(Value::as_str) {
                Some(m) if !m.is_empty() => js::slice16(m, 300),
                _ => match j.get("error").and_then(Value::as_str) {
                    Some(e) => js::slice16(e, 300),
                    None => crate::i18n::t("myobj.answered", &[("status", crate::i18n::F::N(status))]),
                },
            },
            None => crate::i18n::t("myobj.answered", &[("status", crate::i18n::F::N(status))]),
        };
        return Err(ApiError { message, status, closed: false, ended: false });
    }
    let data = json.and_then(|j| j.get("data")).filter(|d| !d.is_null()).cloned().unwrap_or_else(|| jv::obj(vec![]));
    Ok(data)
}

/// The repair report as JS stores it in an import feature (`fixed.report`).
pub fn report_json(r: &crate::mesh_import::Report) -> Value {
    jv::obj(vec![
        ("vertices", jv::num(r.vertices as f64)),
        ("triangles", jv::num(r.triangles as f64)),
        ("welded", jv::num(r.welded as f64)),
        ("degenerate", jv::num(r.degenerate as f64)),
        ("duplicates", jv::num(r.duplicates as f64)),
        ("gapsClosed", jv::num(r.gaps_closed as f64)),
        ("holesFilled", jv::num(r.holes_filled as f64)),
        ("holesLeft", jv::num(r.holes_left as f64)),
        ("openEdges", jv::num(r.open_edges as f64)),
        ("nonManifold", jv::num(r.non_manifold as f64)),
        ("flipped", jv::num(r.flipped as f64)),
        ("shells", jv::num(r.shells as f64)),
        ("closed", Value::Bool(r.closed)),
    ])
}

/// Why "Use as a part" refused: a catalog key and the card name the message fills.
#[derive(Clone, Debug, PartialEq)]
pub struct UsePartRefusal {
    pub key: &'static str,
    pub name: Option<String>,
}

impl UsePartRefusal {
    pub fn message(&self) -> String {
        match &self.name {
            Some(n) => crate::i18n::t(self.key, &[("name", crate::i18n::F::S(n.clone()))]),
            None => crate::i18n::t(self.key, &[]),
        }
    }
}

/// The import feature "Use as a part" adds: its name and the properties `P.addFeature(part, 'import', props)` takes.
#[derive(Clone, Debug, PartialEq)]
pub struct UsePartPrepared {
    pub name: String,
    pub props: Value,
}

/// `mountMyObjectsPc`'s "Use as a part" up to the undo step: the object's body (a box or mesh) is welded and closed,
/// and its import feature's name, mesh, units, up axis, op and report are prepared. `mode_model` is `ST.mode === 'model'`.
pub fn prepare_use_part(item: &Value, card_name: &str, mode_model: bool) -> Result<UsePartPrepared, UsePartRefusal> {
    let none = || UsePartRefusal { key: "myobj.use.part.none", name: Some(card_name.to_string()) };
    let open = || UsePartRefusal { key: "myobj.use.part.open", name: Some(card_name.to_string()) };
    let mesh = body_mesh(item.get("body").unwrap_or(&Value::Null)).ok_or_else(none)?;
    if !mode_model {
        return Err(UsePartRefusal { key: "myobj.use.part.mode", name: None });
    }
    let fixed = crate::mesh_import::repair_mesh(&mesh.positions, &mesh.indices, None, None, None).map_err(|_| open())?;
    if !fixed.report.closed {
        return Err(open());
    }
    let raw = match item.get("name") {
        Some(v) if jv::truthy(Some(v)) => js::string_of(Some(v)),
        _ => {
            if card_name.is_empty() {
                "Object".to_string()
            } else {
                card_name.to_string()
            }
        }
    };
    let cleaned: String = raw.chars().filter(|c| (*c as u32) > 0x1f).collect();
    let name = js::slice16(&cleaned, 120);
    let props = jv::obj(vec![
        ("file", format!("{name}.item.json").into()),
        ("mesh", crate::mesh_import::encode_mesh(&fixed.positions, &fixed.indices, None)),
        ("units", "mm".into()),
        ("up", "z".into()),
        ("op", "add".into()),
        ("report", report_json(&fixed.report)),
    ]);
    Ok(UsePartPrepared { name, props })
}

/// One HTTP answer as the client sees it (`Response.ok` / `.status` / `.text()` / `.json()`).
#[derive(Clone, Debug, PartialEq)]
pub struct ClientResponse {
    pub status: f64,
    pub ok: bool,
    pub body: String,
}

/// The fetch a host supplies to [`MyObjectsClient`] (desktop or web transport; `Err` is a network failure).
pub trait MyObjectsFetch {
    fn fetch(&mut self, method: &str, url: &str, headers: &[(String, String)], body: Option<&str>) -> Result<ClientResponse, String>;
}

fn api_error(message: String, status: f64, closed: bool, ended: bool) -> ApiError {
    ApiError { message, status, closed, ended }
}

fn form_part(s: &str) -> String {
    let mut out = String::new();
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'*' | b'-' | b'.' | b'_') {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `new URLSearchParams()` for `list`: `q` only when non-empty, then `page` and `per` as JS numbers.
pub fn list_query(q: &str, page: f64, per: f64) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !q.is_empty() {
        parts.push(format!("q={}", form_part(q)));
    }
    parts.push(format!("page={}", form_part(&js::num_str(page))));
    parts.push(format!("per={}", form_part(&js::num_str(per))));
    parts.join("&")
}

fn url_origin(url: &str) -> Option<(String, String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = rest.get(..auth_end)?;
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let (host, port) = if authority.starts_with('[') {
        let end = authority.find(']')?;
        let host = authority.get(..=end)?;
        let port = authority.get(end + 1..).and_then(|p| p.strip_prefix(':')).unwrap_or("");
        (host.to_string(), port.to_string())
    } else if let Some((h, p)) = authority.split_once(':') {
        (h.to_string(), p.to_string())
    } else {
        (authority.to_string(), String::new())
    };
    let port = if port.is_empty() { if scheme == "https" { "443".to_string() } else { "80".to_string() } } else { port };
    Some((scheme, host.to_ascii_lowercase(), port))
}

/// `new URL(url, base)` restricted to http(s) (what `previewText` compares): the absolute URL or None.
fn resolve_url(url: &str, base: &str) -> Option<String> {
    if url.contains("://") {
        return url_origin(url).map(|_| url.to_string());
    }
    let (scheme, rest) = base.split_once("://")?;
    let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = rest.get(..auth_end)?;
    if let Some(rest2) = url.strip_prefix("//") {
        return Some(format!("{scheme}://{rest2}"));
    }
    if url.starts_with('/') {
        return Some(format!("{scheme}://{authority}{url}"));
    }
    let dir = match rest.get(auth_end..) {
        Some(p) if p.starts_with('/') => {
            let path = p.split(['?', '#']).next().unwrap_or(p);
            path.rsplit_once('/').map_or("/", |(d, _)| d)
        }
        _ => "/",
    };
    Some(format!("{scheme}://{authority}{dir}/{url}"))
}

/// `MyObjectsClient`: the panel's library API client over a host fetch (my-objects.js). It builds the same URLs,
/// headers and bodies, parses the answers the same way and clears its token on a 401 (`ended`).
pub struct MyObjectsClient<'a> {
    pub token: Option<String>,
    pub fetch: &'a mut dyn MyObjectsFetch,
    pub ended: bool,
}

impl<'a> MyObjectsClient<'a> {
    pub fn new(token: Option<String>, fetch: &'a mut dyn MyObjectsFetch) -> MyObjectsClient<'a> {
        MyObjectsClient { token, fetch, ended: false }
    }
    /// `call(path, { method, body })`: the API's `data` (or `{}`), or the refusal.
    pub fn call(&mut self, path: &str, method: &str, body: Option<&str>) -> Result<Value, ApiError> {
        let url = format!("{API}{path}");
        let mut headers: Vec<(String, String)> = vec![
            ("Accept".into(), "application/json".into()),
            ("Authorization".into(), format!("Bearer {}", self.token.clone().unwrap_or_default())),
        ];
        if body.is_some() {
            headers.push(("Content-Type".into(), "application/json".into()));
        }
        let res = match self.fetch.fetch(method, &url, &headers, body) {
            Ok(r) => r,
            Err(_) => return Err(api_error(crate::i18n::t("myobj.unreachable", &[]), f64::NAN, false, false)),
        };
        if res.status == 401.0 {
            self.token = None;
            self.ended = true;
            return Err(api_error(crate::i18n::t("myobj.signin.ended", &[]), 401.0, false, true));
        }
        let json: Option<Value> = serde_json::from_str(&res.body).ok();
        api_result(path, res.status, res.ok, json.as_ref())
    }
    /// `list({ q, page, per })` → `{ items, page, per, total, limit }`.
    pub fn list(&mut self, q: &str, page: f64, per: f64) -> Result<Value, ApiError> {
        let query = list_query(q, page, per);
        let data = self.call(&format!("/my-items?{query}"), "GET", None)?;
        Ok(parse_list(&data, per))
    }
    /// `listAll()`: pages of 100 until the total or an empty page or 30 pages.
    pub fn list_all(&mut self) -> Result<Value, ApiError> {
        let mut page = 1usize;
        let mut items: Vec<Value> = Vec::new();
        let (mut total, mut limit) = (0.0f64, 0.0f64);
        loop {
            let r = self.list("", page as f64, 100.0)?;
            let page_items: Vec<Value> = jv::arr(r.get("items")).to_vec();
            let n_page = page_items.len();
            items.extend(page_items);
            total = jv::n(&r, "total");
            limit = jv::n(&r, "limit");
            page = page.saturating_add(1);
            if !((items.len() as f64) < total && n_page > 0 && page <= 30) {
                break;
            }
        }
        Ok(jv::obj(vec![("items", Value::Array(items)), ("total", jv::num(total)), ("limit", jv::num(limit))]))
    }
    /// `file(uuid, folder, tags)`: file an object in a folder ("" = top level).
    pub fn file(&mut self, uuid: &str, folder: &str, tags: &[String]) -> Result<Value, ApiError> {
        if !is_uuid(Some(uuid)) {
            return Err(api_error("not an object id".into(), f64::NAN, false, false));
        }
        let body = jv::obj(vec![("action", "file".into()), ("uuid", uuid.into()), ("folder", folder.into()), ("tags", jv::strs(tags))]);
        let text = jv::stringify(&body);
        self.call("/my-items", "POST", Some(&text))
    }
    /// `keep(item, sourceName)`: add an object file to My objects (`source_name` cut at 160 UTF-16 units).
    pub fn keep(&mut self, item: &Value, source_name: &str) -> Result<Value, ApiError> {
        let body = jv::obj(vec![("item", item.clone()), ("source_name", js::slice16(source_name, 160).into())]);
        let text = jv::stringify(&body);
        self.call("/my-items", "POST", Some(&text))
    }
    /// `remove(uuid)`: DELETE `/my-items?uuid=…`.
    pub fn remove(&mut self, uuid: &str) -> Result<Value, ApiError> {
        if !is_uuid(Some(uuid)) {
            return Err(api_error("not an object id".into(), f64::NAN, false, false));
        }
        self.call(&format!("/my-items?uuid={uuid}"), "DELETE", None)
    }
    /// `itemJson(uuid, version)`: GET the object's item.json (untrusted: over 8 MB or not JSON refuses).
    pub fn item_json(&mut self, uuid: &str, version: Option<&Value>) -> Result<Value, ApiError> {
        if !item_ref_ok(Some(uuid), version) {
            return Err(api_error("not an object version".into(), f64::NAN, false, false));
        }
        let v = js_plus(version);
        let url = format!("{API}/items/{uuid}/{}/item.json?dynamic=1", js::num_str(if v.fract() == 0.0 { v } else { v.trunc() }));
        let headers = vec![("Authorization".into(), format!("Bearer {}", self.token.clone().unwrap_or_default()))];
        let res = match self.fetch.fetch("GET", &url, &headers, None) {
            Ok(r) => r,
            Err(_) => return Err(api_error(crate::i18n::t("myobj.unreachable", &[]), f64::NAN, false, false)),
        };
        if !res.ok {
            return Err(api_error(
                crate::i18n::t("myobj.answered", &[("status", crate::i18n::F::N(res.status))]),
                res.status,
                false,
                false,
            ));
        }
        if js::len16(&res.body) > MAX_ITEM_BYTES {
            return Err(api_error("the object file is larger than 8 MB".into(), res.status, false, false));
        }
        serde_json::from_str(&res.body).map_err(|_| api_error("the object file is not valid".into(), res.status, false, false))
    }
    /// `previewText(url)`: the object's SVG text when it is the same origin and carries an `<svg>` element.
    pub fn preview_text(&mut self, url: &str, base_href: &str) -> Option<String> {
        let abs = resolve_url(url, base_href)?;
        let same = url_origin(&abs).is_some() && url_origin(&abs) == url_origin(base_href);
        if !same {
            return None;
        }
        let headers = vec![("Authorization".into(), format!("Bearer {}", self.token.clone().unwrap_or_default()))];
        let res = self.fetch.fetch("GET", &abs, &headers, None).ok()?;
        if !res.ok {
            return None;
        }
        preview_is_svg(&res.body).then_some(res.body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn card(uuid: &str, name: &str, folder: &str) -> Value {
        json!({"uuid":uuid,"name":name,"maker":"","model":"","category":"x","folder":folder})
    }
    fn apply(cs: &[Value], plan: &FolderPlan) -> Vec<Value> {
        cs.iter()
            .map(|c| {
                let uuid = str_field(c, "uuid").unwrap_or("");
                let mut c = c.clone();
                if let Some(ch) = plan.changes.iter().find(|x| x.uuid == uuid) {
                    jv::set(&mut c, "folder", ch.folder.clone().into());
                }
                c
            })
            .collect()
    }
    fn change_folder(c: &Value) -> &str {
        str_field(c, "folder").unwrap_or("")
    }

    #[test]
    fn cleaning_and_paths() {
        assert_eq!(clean_path(Some(" Kitchen / Sinks/ ")).as_deref(), Some("Kitchen/Sinks"));
        assert_eq!(clean_path(Some("")).as_deref(), Some(""));
        assert_eq!(clean_path(None).as_deref(), Some(""));
        assert_eq!(clean_path(Some("a/b/c/d/e")), None);
        assert_eq!(clean_path(Some(&"x".repeat(41))), None);
        assert_eq!(clean_path(Some(&"x".repeat(40))).as_deref(), Some("x".repeat(40).as_str()));
        assert_eq!(clean_name(Some("a/b")), None);
        assert_eq!(clean_name(Some("  ")), None);
        assert_eq!(clean_name(Some(" Kitchen ")).as_deref(), Some("Kitchen"));
        assert_eq!(base_name("Kitchen/Sinks"), "Sinks");
        assert_eq!(base_name("Kitchen"), "Kitchen");
        assert_eq!(base_name(""), "");
        assert_eq!(parent_of("Kitchen/Sinks"), "Kitchen");
        assert_eq!(parent_of("Kitchen"), "");
        assert_eq!(parent_of(""), "");
        assert_eq!(join("", "b"), "b");
        assert_eq!(join("a", "b"), "a/b");
        assert_eq!(depth_of("a/b"), 2);
        assert_eq!(depth_of(""), 0);
        assert!(within("a/b", "a"));
        assert!(within("a", "a"));
        assert!(!within("ab", "a"));
        assert!(!within("a", ""));
        assert_eq!(folder_paths(&[json!({"folder":"a/b"})], &["c".to_string()]), ["a", "a/b", "c"]);
    }

    #[test]
    fn the_tree_plans_and_search() {
        let names = [("u0", "Basin"), ("u1", "Tap"), ("u2", "Oven"), ("u3", "Bin"), ("u4", "Chair")];
        let mut cards: Vec<Value> = names
            .iter()
            .map(|(u, n)| {
                let mut c = card(u, n, "");
                if *u == "u1" {
                    jv::set(&mut c, "maker", "Acme".into());
                }
                c
            })
            .collect();
        let plan = |r: PlanResult| -> FolderPlan {
            match r {
                PlanResult::Plan(p) => p,
                PlanResult::Error(e) => panic!("unexpected error {e}"),
            }
        };
        let err = |r: PlanResult| -> &'static str {
            match r {
                PlanResult::Error(e) => e,
                PlanResult::Plan(_) => "no error",
            }
        };
        cards = apply(&cards, &plan(plan_move_object(&cards, "u0", "Kitchen")));
        cards = apply(&cards, &plan(plan_move_object(&cards, "u1", "Kitchen")));
        cards = apply(&cards, &plan(plan_move_object(&cards, "u2", "Kitchen/Sinks")));
        let tree = build_tree(&cards, &[]);
        assert_eq!(tree.children.len(), 1);
        assert_eq!(tree.children[0].name, "Kitchen");
        let k = &tree.children[0];
        let k_objs: Vec<String> = k.objects.iter().map(|c| str_field(c, "name").unwrap_or("").to_string()).collect();
        assert_eq!(k_objs, ["Basin", "Tap"]);
        assert_eq!(k.children[0].path, "Kitchen/Sinks");
        assert_eq!(str_field(&k.children[0].objects[0], "name"), Some("Oven"));
        assert_eq!(tree.objects.len(), 2);
        assert_eq!(objects_in(&cards, "Kitchen").len(), 3);
        assert_eq!(objects_in(&cards, "Kitchen/Sinks").len(), 1);
        // move: same folder is no change; too deep or unknown object is an error
        match plan_move_object(&cards, "u0", "Kitchen") {
            PlanResult::Plan(p) => assert!(p.changes.is_empty()),
            PlanResult::Error(_) => panic!(),
        }
        assert_eq!(err(plan_move_object(&cards, "u0", "a/b/c/d/e")), "folder");
        assert_eq!(err(plan_move_object(&cards, "nope", "x")), "folder");
        // search finds it in its folder, by name, maker or folder
        let hit = search(&cards, "oven");
        assert_eq!(hit.len(), 1);
        assert_eq!(change_folder(&hit[0]), "Kitchen/Sinks");
        assert_eq!(search(&cards, "acme").len(), 1);
        assert_eq!(search(&cards, "kitchen").len(), 3);
        assert_eq!(search(&cards, "tap kitchen").len(), 1);
        assert_eq!(search(&cards, "").len(), 0);
        assert_eq!(search(&cards, "zzz").len(), 0);
        // remove Sinks: its object is in Kitchen again, nothing deleted
        let rm = plan(plan_remove_folder(&cards, "Kitchen/Sinks", &["Kitchen/Sinks".to_string(), "Empty".to_string()]));
        assert_eq!(rm.changes.len(), 1);
        assert_eq!(rm.changes[0].uuid, "u2");
        assert_eq!(rm.changes[0].folder, "Kitchen");
        assert_eq!(rm.empties, ["Empty"]);
        let cs = apply(&cards, &rm);
        assert_eq!(cs.len(), 5);
        assert_eq!(change_folder(cs.iter().find(|c| str_field(c, "uuid") == Some("u2")).unwrap_or(&Value::Null)), "Kitchen");
        // remove a top folder with a folder inside: subfolders go up with it
        let deep: Vec<Value> = names
            .iter()
            .enumerate()
            .map(|(i, (u, n))| {
                let f = if i == 0 {
                    "A/B/C"
                } else if i == 1 {
                    "A"
                } else {
                    ""
                };
                card(u, n, f)
            })
            .collect();
        let rm = plan(plan_remove_folder(&deep, "A", &[]));
        assert_eq!(rm.changes.iter().find(|c| c.uuid == "u0").map(|c| c.folder.as_str()), Some("B/C"));
        assert_eq!(rm.changes.iter().find(|c| c.uuid == "u1").map(|c| c.folder.as_str()), Some(""));
        // rename and move folders
        let mv = plan(plan_move_folder(&cs, "Kitchen", "Cook", &["Kitchen/Deep".to_string()]));
        assert_eq!(mv.changes.len(), 3);
        assert!(mv.changes.iter().all(|c| c.folder == "Cook"));
        assert_eq!(mv.empties[0], "Cook/Deep");
        assert_eq!(mv.map("Kitchen/x"), "Cook/x");
        assert_eq!(err(plan_move_folder(&cs, "Kitchen", "Kitchen/Sinks", &[])), "inside");
        match plan_move_folder(&cs, "Kitchen", "Kitchen", &[]) {
            PlanResult::Plan(p) => assert!(p.changes.is_empty()),
            PlanResult::Error(_) => panic!(),
        }
        let xy = vec![card("a", "A", "X"), card("b", "B", "Y")];
        assert_eq!(err(plan_move_folder(&xy, "X", "Y", &[])), "exists");
        let deep2 = vec![card("a", "A", "X/p/q"), card("b", "B", "Z/y/y")];
        assert_eq!(err(plan_move_folder(&deep2, "X", "Z/y/y/X", &[])), "deep");
        let dr = plan(plan_drop_folder(&cs, "Kitchen", Some("Home"), &[]));
        assert!(dr.changes.iter().all(|c| c.folder == "Home/Kitchen"));
        match plan_drop_folder(&cs, "Kitchen", Some(""), &[]) {
            PlanResult::Plan(p) => assert!(p.changes.is_empty()),
            PlanResult::Error(_) => panic!(),
        }
        let hk = vec![card("a", "A", "H/K")];
        let dr = plan(plan_drop_folder(&hk, "H/K", Some(""), &[]));
        assert_eq!(dr.changes[0].folder, "K");
        assert_eq!(still_empty(&cs, &["Kitchen".to_string(), "Nothing".to_string()]), ["Nothing"]);
        // the mapping of a removal
        let rm2 = plan(plan_remove_folder(&deep, "A", &[]));
        assert_eq!(rm2.map("A/B/C"), "B/C");
        assert_eq!(rm2.map("A"), "");
        assert_eq!(rm2.map("Z"), "Z");
        // the tree serialises to the JS node shape
        let j = tree.to_json();
        assert_eq!(j.get("path").and_then(Value::as_str), Some(""));
        assert_eq!(j.get("children").and_then(Value::as_array).map(|a| a.len()), Some(1));
    }

    #[test]
    fn body_mesh_makes_a_box_and_a_mesh() {
        let m = body_mesh(&json!({"type":"box","x":-215.9,"y":-381,"z":558.8,"w":431.8,"d":381,"h":304.8})).expect("box");
        assert_eq!(m.indices.len(), 36);
        assert_eq!(m.positions.len(), 24);
        let mut vol = 0.0;
        let pos = |j: usize| m.positions.get(j).copied().unwrap_or(0.0);
        let idx = |j: usize| m.indices.get(j).copied().unwrap_or(0).saturating_mul(3) as usize;
        let mut i = 0usize;
        while i.saturating_add(2) < m.indices.len() {
            let a = idx(i);
            let b = idx(i.saturating_add(1));
            let c = idx(i.saturating_add(2));
            let (ax, ay, az) = (pos(a), pos(a.saturating_add(1)), pos(a.saturating_add(2)));
            let (bx, by, bz) = (pos(b), pos(b.saturating_add(1)), pos(b.saturating_add(2)));
            let (cx, cy, cz) = (pos(c), pos(c.saturating_add(1)), pos(c.saturating_add(2)));
            vol += (ax * (by * cz - bz * cy) - ay * (bx * cz - bz * cx) + az * (bx * cy - by * cx)) / 6.0;
            i = i.saturating_add(3);
        }
        let want = 431.8 * 381.0 * 304.8;
        assert!((vol / want - 1.0).abs() < 1e-12, "{vol} vs {want}");
        let tet =
            body_mesh(&json!({"type":"mesh","positions":[0,0,0,10,0,0,0,10,0,0,0,10],"indices":[0,2,1,0,1,3,0,3,2,1,2,3]})).expect("tet");
        assert_eq!(tet.indices.len(), 12);
        let open = body_mesh(&json!({"type":"mesh","positions":[0,0,0,10,0,0,0,10,0,0,0,10],"indices":[0,2,1,0,1,3]})).expect("open");
        assert_eq!(open.indices.len(), 6);
        let bad = body_mesh(&json!({"type":"mesh","positions":[0,0,0,1,0,0,0,1,0],"indices":[0,1,9,0,1,2]})).expect("bad triangle dropped");
        assert_eq!(bad.indices.len(), 3);
        assert!(body_mesh(&Value::Null).is_none());
        assert!(body_mesh(&json!({"type":"box","w":0,"d":1,"h":1})).is_none());
        assert!(body_mesh(&json!({"type":"mesh","positions":[0,null,0],"indices":[0,0,0]})).is_none());
        assert!(body_mesh(&json!({"type":"mesh","positions":[0,"a",0],"indices":[0,0,0]})).is_none());
        assert!(body_mesh(&json!({"type":"box","w":"10","d":2,"h":1})).is_some());
        // indices that are not numbers (numbers only: Number.isInteger) leave no triangles
        assert!(body_mesh(&json!({"type":"mesh","positions":[0,0,0,1,0,0,0,1,0],"indices":["0",1,2]})).is_none());
    }

    #[test]
    fn the_size_text_reads_bytes_kilobytes_and_megabytes() {
        assert_eq!(size_text(512.0), "512 B");
        assert_eq!(size_text(1536.0), "1.5 KB");
        assert_eq!(size_text(20480.0), "20 KB");
        assert_eq!(size_text(2097152.0), "2.0 MB");
    }

    #[test]
    fn the_keep_store_error_codes_match() {
        assert_eq!(keep_fail_code(Some("QuotaExceededError")), "full");
        assert_eq!(keep_fail_code(Some("unavailable")), "unavailable");
        assert_eq!(keep_fail_code(Some("AbortError")), "failed");
        assert_eq!(keep_fail_code(None), "failed");
    }

    #[test]
    fn the_keep_store_models_both_stores_atomically() {
        let mut st = KeepStore::new();
        assert!(st.all().is_empty() && st.folders().is_empty() && st.get("a").is_none());
        let recs = vec![
            serde_json::json!({"uuid": "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb", "text": "héllo", "version": 2}),
            serde_json::json!({"uuid": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa", "bytes": 99, "version": 1}),
        ];
        assert_eq!(st.replace_all(vec!["Kitchen/Sinks".into()], &recs), Ok(()));
        let all = st.all();
        assert_eq!(all.len(), 2);
        // key order: by uuid
        assert_eq!(jv::s(&all[0], "uuid"), "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa");
        assert_eq!(jv::n(&all[0], "bytes"), 99.0);
        // no bytes given: the text's UTF-16 length
        assert_eq!(jv::n(&all[1], "bytes"), 5.0);
        assert_eq!(st.folders(), vec![Value::String("Kitchen/Sinks".into())]);
        assert_eq!(st.get("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").map(|r| jv::n(&r, "version")), Some(1.0));
        // a bad record fails the whole write: the old copy stays
        let bad = vec![serde_json::json!({"uuid": "cccccccc-cccc-cccc-cccc-cccccccccccc"}), serde_json::json!({"text": "x"})];
        assert_eq!(st.replace_all(vec![], &bad), Err("failed"));
        assert_eq!(st.all().len(), 2);
        assert_eq!(st.get("cccccccc-cccc-cccc-cccc-cccccccccccc"), None);
        assert_eq!(st.folders(), vec![Value::String("Kitchen/Sinks".into())]);
        // the same uuid twice: the later record wins
        let dup = vec![
            serde_json::json!({"uuid": "dddddddd-dddd-dddd-dddd-dddddddddddd", "version": 1, "text": "a"}),
            serde_json::json!({"uuid": "dddddddd-dddd-dddd-dddd-dddddddddddd", "version": 2, "text": "ab"}),
        ];
        assert_eq!(st.replace_all(vec![], &dup), Ok(()));
        assert_eq!(st.all().len(), 1);
        assert_eq!(jv::n(&st.all()[0], "version"), 2.0);
        assert_eq!(jv::n(&st.all()[0], "bytes"), 2.0);
        st.clear();
        assert!(st.all().is_empty() && st.folders().is_empty());
    }

    #[test]
    fn my_object_ids_tokens_and_item_text_check() {
        assert!(is_uuid(Some("123e4567-e89b-12d3-a456-426614174000")));
        assert!(is_uuid(Some("123E4567-E89B-12D3-A456-426614174000")));
        assert!(!is_uuid(Some("123e4567-e89b-12d3-a456")));
        assert!(!is_uuid(Some("g23e4567-e89b-12d3-a456-426614174000")));
        assert!(!is_uuid(None));
        assert!(token_ok("ccu_ABCDEFGHIJKLMNOPQRST"));
        assert!(!token_ok("ccu_short"));
        assert!(!token_ok("tok_ABCDEFGHIJKLMNOPQRST"));
        assert_eq!(item_from_text("{\"a\":1}").ok().and_then(|v| v.get("a").and_then(Value::as_i64)), Some(1));
        assert_eq!(item_from_text("not json"), Err("the object file is not valid"));
        let big = "x".repeat(MAX_ITEM_BYTES + 1);
        assert_eq!(item_from_text(&big), Err("the object file is larger than 8 MB"));
    }

    #[test]
    fn my_objects_panel_helpers_match_the_js() {
        // fileName(card): \w, space, dot and dash kept, trimmed, 60 UTF-16 units
        assert_eq!(file_name(&serde_json::json!({"name": "Sink Unit 2"})), "Sink Unit 2");
        assert_eq!(file_name(&serde_json::json!({"name": "  bad/name?*  "})), "badname");
        assert_eq!(file_name(&serde_json::json!({"name": "Café"})), "Caf");
        assert_eq!(file_name(&serde_json::json!({})), "object");
        assert_eq!(file_name(&serde_json::json!({"name": "x".repeat(80).as_str()})).len(), 60);
        assert!(app_slug_ok("partcraft") && app_slug_ok("detail-craft-2"));
        assert!(!app_slug_ok("PartCraft") && !app_slug_ok(""));
        // JSON.stringify(item, null, 1)
        let item = serde_json::json!({"a": 1, "b": [1, 2], "c": {"d": "x"}});
        assert_eq!(item_save_text(&item), "{\n \"a\": 1,\n \"b\": [\n  1,\n  2\n ],\n \"c\": {\n  \"d\": \"x\"\n }\n}");
        assert!(preview_is_svg("<svg xmlns=\"x\">") && preview_is_svg(" <svg\n"));
        assert!(!preview_is_svg("<svgfoo>") && !preview_is_svg(""));
        assert!(item_ref_ok(Some("123e4567-e89b-12d3-a456-426614174000"), Some(&serde_json::json!(2))));
        assert!(!item_ref_ok(Some("nope"), Some(&serde_json::json!(2))));
        assert!(!item_ref_ok(Some("123e4567-e89b-12d3-a456-426614174000"), Some(&serde_json::json!(1.5))));
        assert!(!item_ref_ok(Some("123e4567-e89b-12d3-a456-426614174000"), Some(&serde_json::json!(0))));
    }

    #[test]
    fn my_objects_api_answers_are_read_as_the_client_reads_them() {
        let data = serde_json::json!({
            "items": [{"uuid": "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"}, {"uuid": "no"}, {"x": 1}, null],
            "page": "2", "per": 0, "total": "5", "limit": null
        });
        assert_eq!(
            jv::stringify(&parse_list(&data, 48.0)),
            r#"{"items":[{"uuid":"aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"}],"page":2,"per":48,"total":5,"limit":0}"#
        );
        // 401 ends the sign-in; a 404 on my-items says the API is closed
        let e = api_result("/my-items", 401.0, false, None).err().unwrap_or(ApiError {
            message: String::new(),
            status: 0.0,
            closed: false,
            ended: false,
        });
        assert!(e.ended && e.status == 401.0 && !e.closed && !e.message.is_empty());
        let e = api_result("/my-items?uuid=x", 404.0, false, None).err().unwrap_or(ApiError {
            message: String::new(),
            status: 0.0,
            closed: false,
            ended: false,
        });
        assert!(e.closed && !e.ended && !e.message.is_empty());
        let e = api_result("/items/x", 404.0, false, Some(&serde_json::json!({"message": "gone"}))).err().unwrap_or(ApiError {
            message: String::new(),
            status: 0.0,
            closed: false,
            ended: false,
        });
        assert!(!e.closed && e.message == "gone");
        // the message, else the error text, else "answered {status}"; strings cut at 300
        let long = "m".repeat(400);
        let j = serde_json::json!({"status": "error", "message": long});
        let e = api_result("/x", 500.0, true, Some(&j)).err().unwrap_or(ApiError {
            message: String::new(),
            status: 0.0,
            closed: false,
            ended: false,
        });
        assert_eq!(e.message.len(), 300);
        let j = serde_json::json!({"error": ""});
        let e = api_result("/x", 400.0, false, Some(&j)).err().unwrap_or(ApiError {
            message: String::new(),
            status: 0.0,
            closed: false,
            ended: false,
        });
        assert_eq!(e.message, "");
        let e = api_result("/x", 502.0, false, None).err().unwrap_or(ApiError {
            message: String::new(),
            status: 0.0,
            closed: false,
            ended: false,
        });
        assert!(!e.message.is_empty() && e.status == 502.0);
        // a good answer gives data, or {} when it carries none
        assert_eq!(
            jv::stringify(&api_result("/x", 200.0, true, Some(&serde_json::json!({"data": {"ok": true}}))).unwrap_or(Value::Null)),
            r#"{"ok":true}"#
        );
        assert_eq!(jv::stringify(&api_result("/x", 200.0, true, Some(&serde_json::json!({"status": "ok"}))).unwrap_or(Value::Null)), "{}");
    }

    #[test]
    fn use_as_a_part_prepares_the_import_feature_like_the_panel() {
        let item = serde_json::json!({"name": "Boxy", "body": {"type": "box", "w": 10, "d": 20, "h": 5}});
        let p = prepare_use_part(&item, "Boxy", true).unwrap_or(UsePartPrepared { name: String::new(), props: Value::Null });
        assert_eq!(p.name, "Boxy");
        assert_eq!(
            jv::stringify(&p.props),
            r##"{"file":"Boxy.item.json","mesh":{"nv":8,"nt":12,"v":"AAAAAAAAAAAAAAAAAAAAAAAAoEEAAAAAAAAgQQAAoEEAAAAAAAAgQQAAAAAAAAAAAAAAAAAAAAAAAKBAAAAgQQAAAAAAAKBAAAAgQQAAoEEAAKBAAAAAAAAAoEEAAKBA","i":"AAAAAAEAAAACAAAAAAAAAAIAAAADAAAABAAAAAUAAAAGAAAABAAAAAYAAAAHAAAAAAAAAAMAAAAFAAAAAAAAAAUAAAAEAAAAAwAAAAIAAAAGAAAAAwAAAAYAAAAFAAAAAgAAAAEAAAAHAAAAAgAAAAcAAAAGAAAAAQAAAAAAAAAEAAAAAQAAAAQAAAAHAAAA"},"units":"mm","up":"z","op":"add","report":{"vertices":8,"triangles":12,"welded":0,"degenerate":0,"duplicates":0,"gapsClosed":0,"holesFilled":0,"holesLeft":0,"openEdges":0,"nonManifold":0,"flipped":0,"shells":1,"closed":true}}"##
        );
        // a flat symbol has no body; a sketch or other mode is refused before the undo step
        let flat = serde_json::json!({"name": "Flat", "body": null});
        let e = prepare_use_part(&flat, "Flat", true).err().unwrap_or(UsePartRefusal { key: "", name: None });
        assert_eq!((e.key, e.name.as_deref()), ("myobj.use.part.none", Some("Flat")));
        assert!(!e.message().is_empty() && e.message().contains("Flat"));
        let e = prepare_use_part(&item, "Boxy", false).err().unwrap_or(UsePartRefusal { key: "", name: None });
        assert_eq!((e.key, e.name), ("myobj.use.part.mode", None));
        // the feature name loses control characters and falls back from the item to the card to "Object"
        let mut ctl = item.clone();
        jv::set(&mut ctl, "name", " A\u{1}B ".into());
        let p = prepare_use_part(&ctl, "Card", true).unwrap_or(UsePartPrepared { name: String::new(), props: Value::Null });
        assert_eq!(p.name, " AB ");
        let mut unnamed = item.clone();
        jv::set(&mut unnamed, "name", "".into());
        let p = prepare_use_part(&unnamed, "Card", true).unwrap_or(UsePartPrepared { name: String::new(), props: Value::Null });
        assert_eq!(p.name, "Card");
        let p = prepare_use_part(&unnamed, "", true).unwrap_or(UsePartPrepared { name: String::new(), props: Value::Null });
        assert_eq!(p.name, "Object");
    }

    type Seen = std::rc::Rc<std::cell::RefCell<Vec<(String, String, Vec<(String, String)>, Option<String>)>>>;
    struct Fake {
        answers: std::collections::VecDeque<Result<ClientResponse, String>>,
        seen: Seen,
    }
    impl MyObjectsFetch for Fake {
        fn fetch(&mut self, method: &str, url: &str, headers: &[(String, String)], body: Option<&str>) -> Result<ClientResponse, String> {
            self.seen.borrow_mut().push((method.to_string(), url.to_string(), headers.to_vec(), body.map(str::to_string)));
            self.answers.pop_front().unwrap_or(Err("no answer".into()))
        }
    }
    fn answer(status: f64, body: &str) -> Result<ClientResponse, String> {
        Ok(ClientResponse { status, ok: (200.0..300.0).contains(&status), body: body.to_string() })
    }

    #[test]
    fn the_client_builds_the_js_requests_and_reads_the_answers() {
        let uuid = "123e4567-e89b-12d3-a456-426614174000";
        let log: Seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut fake = Fake {
            answers: vec![
                answer(
                    200.0,
                    r#"{"status":"ok","data":{"items":[{"uuid":"123e4567-e89b-12d3-a456-426614174000"}],"page":1,"per":100,"total":1,"limit":50}}"#,
                ),
                answer(401.0, ""),
                answer(404.0, "{}"),
                answer(502.0, r#"{"message":"bad gateway"}"#),
                answer(200.0, r#"{"status":"ok","data":{"ok":true}}"#),
                answer(200.0, r#"{"status":"ok","data":{}}"#),
                answer(200.0, r#"{"a":1}"#),
                answer(200.0, "not json"),
                answer(200.0, "<svg xmlns=\"x\"></svg>"),
            ]
            .into_iter()
            .collect(),
            seen: std::rc::Rc::clone(&log),
        };
        let mut c = MyObjectsClient::new(Some("ccu_ABCDEFGHIJKLMNOPQRST".into()), &mut fake);
        let list = c.list("sink unit", 2.0, 48.0).unwrap_or(Value::Null);
        assert_eq!(jv::n(&list, "total"), 1.0);
        assert_eq!(list.get("items").and_then(Value::as_array).map(Vec::len), Some(1));
        let (method, url, headers, _) = log.borrow()[0].clone();
        assert_eq!((method.as_str(), url.as_str()), ("GET", "/api/v1/library/my-items?q=sink+unit&page=2&per=48"));
        assert_eq!(headers[0], ("Accept".to_string(), "application/json".to_string()));
        assert_eq!(headers[1], ("Authorization".to_string(), "Bearer ccu_ABCDEFGHIJKLMNOPQRST".to_string()));
        // 401 clears the token and says the sign-in ended
        let e = c.list("", 1.0, 48.0).err().unwrap_or(ApiError { message: String::new(), status: 0.0, closed: false, ended: false });
        assert!(e.ended && c.token.is_none() && c.ended);
        // 404 on my-items is the closed API
        let e = c.list("", 1.0, 48.0).err().unwrap_or(ApiError { message: String::new(), status: 0.0, closed: false, ended: false });
        assert!(e.closed);
        // message from the JSON
        let e = c.list("", 1.0, 48.0).err().unwrap_or(ApiError { message: String::new(), status: 0.0, closed: false, ended: false });
        assert_eq!(e.message, "bad gateway");
        // file: body JSON in JS key order
        c.file(uuid, "Kitchen", &["sink".into()]).unwrap_or(Value::Null);
        let (m, u, h, b) = log.borrow()[4].clone();
        assert_eq!((m.as_str(), u.as_str()), ("POST", "/api/v1/library/my-items"));
        assert_eq!(h[2], ("Content-Type".to_string(), "application/json".to_string()));
        assert_eq!(b.as_deref(), Some(format!(r#"{{"action":"file","uuid":"{uuid}","folder":"Kitchen","tags":["sink"]}}"#).as_str()));
        // keep cuts source_name at 160; item.json validates version and parses the text
        let long = "n".repeat(200);
        c.keep(&serde_json::json!({"x": 1}), &long).unwrap_or(Value::Null);
        let b = log.borrow()[5].clone().3.unwrap_or_default();
        assert!(b.contains(&format!("\"source_name\":\"{}\"", "n".repeat(160))));
        let item = c.item_json(uuid, Some(&serde_json::json!(2))).unwrap_or(Value::Null);
        assert_eq!(item.get("a").and_then(Value::as_i64), Some(1));
        assert_eq!(log.borrow()[6].1, format!("/api/v1/library/items/{uuid}/2/item.json?dynamic=1"));
        assert_eq!(log.borrow()[6].2, vec![("Authorization".to_string(), "Bearer ".to_string())]);
        assert_eq!(c.item_json(uuid, Some(&serde_json::json!(2))).err().map(|e| e.message), Some("the object file is not valid".into()));
        assert_eq!(c.item_json("nope", Some(&serde_json::json!(1))).err().map(|e| e.message), Some("not an object version".into()));
        // preview: same origin only, and must carry <svg
        assert_eq!(c.preview_text("/p.svg", "https://example.com/app/").as_deref(), Some("<svg xmlns=\"x\"></svg>"));
        assert!(c.preview_text("https://other.test/p.svg", "https://example.com/app/").is_none());
    }

    #[test]
    fn the_client_pages_all_the_objects() {
        let log: Seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let mut fake = Fake {
            answers: vec![
                answer(
                    200.0,
                    r#"{"status":"ok","data":{"items":[{"uuid":"aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa"}],"per":100,"total":2,"limit":0}}"#,
                ),
                answer(
                    200.0,
                    r#"{"status":"ok","data":{"items":[{"uuid":"bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb"}],"per":100,"total":2,"limit":0}}"#,
                ),
            ]
            .into_iter()
            .collect(),
            seen: std::rc::Rc::clone(&log),
        };
        let mut c = MyObjectsClient::new(Some("t".into()), &mut fake);
        let all = c.list_all().unwrap_or(Value::Null);
        assert_eq!(jv::arr(all.get("items")).len(), 2);
        assert_eq!(jv::n(&all, "total"), 2.0);
        assert_eq!(log.borrow().len(), 2);
        assert!(log.borrow()[1].1.ends_with("page=2&per=100"));
    }
}
