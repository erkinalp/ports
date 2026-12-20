//! live-state.js (0.5 LV.22, session live-apps): what the Studio Live adapters share — the state-diff core (`stateCore`:
//! diff, apply, invert, touched, keyOf, get, idsOf, strip) over plain JSON documents with per-item lists, atomic
//! field groups, personal fields and nested plain-object depth, and `canonical` (stable text with sorted keys). The
//! session's message listeners (`messages(c, say)`) are UI wiring and wait for the live dialog.

#![allow(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::too_many_lines,
    clippy::needless_range_loop,
    clippy::collapsible_if
)]

use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};

/// The state-diff core configuration.
pub struct StateCore {
    pub lists: HashMap<String, String>,
    pub atomic: HashMap<String, Vec<(String, Vec<String>)>>,
    pub personal: HashSet<String>,
    pub depth: usize,
    pub refs: Option<Box<dyn Fn(&Value) -> Vec<String>>>,
}
impl StateCore {
    /// `stateCore(cfg)`: lists (path pattern → id field), atomic (item pattern → group → fields), personal patterns,
    /// depth (default 3).
    pub fn new(lists: &[(&str, &str)], atomic: &[(&str, &[(&str, &[&str])])], personal: &[&str], depth: usize) -> Self {
        StateCore {
            lists: lists.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            atomic: atomic
                .iter()
                .map(|(k, groups)| {
                    (k.to_string(), groups.iter().map(|(g, fs)| (g.to_string(), fs.iter().map(|s| s.to_string()).collect())).collect())
                })
                .collect(),
            personal: personal.iter().map(|s| s.to_string()).collect(),
            depth,
            refs: None,
        }
    }
    /// `cfg.refs`: the item keys a value names (for `touched`).
    pub fn with_refs(mut self, f: Box<dyn Fn(&Value) -> Vec<String>>) -> Self {
        self.refs = Some(f);
        self
    }

    fn pat(path: &[String]) -> String {
        path.iter().map(|s| if s.starts_with('#') { "*".to_string() } else { s.clone() }).collect::<Vec<_>>().join("/")
    }
    fn list_id(&self, path: &[String]) -> Option<String> {
        self.lists.get(&Self::pat(path)).cloned().filter(|s| !s.is_empty())
    }
    fn is_personal(&self, path: &[String]) -> bool {
        self.personal.contains(&Self::pat(path))
    }
    fn plain(v: &Value) -> bool {
        v.is_object()
    }
    fn same(a: Option<&Value>, b: Option<&Value>) -> bool {
        match (a, b) {
            (None, None) => true,
            (Some(x), Some(y)) => x == y || x.to_string() == y.to_string(),
            _ => false,
        }
    }
    fn id_of(x: &Value, f: &str) -> Option<Value> {
        x.as_object().and_then(|o| o.get(f)).cloned()
    }
    fn unique_ids(arr: &[Value], f: &str) -> bool {
        let mut seen: Vec<Value> = Vec::new();
        for x in arr {
            let Some(k) = Self::id_of(x, f) else { return false };
            if seen.contains(&k) {
                return false;
            }
            seen.push(k);
        }
        true
    }
    /// An item's value without its personal fields.
    pub fn strip(&self, path: &[String], v: &Value) -> Value {
        if !Self::plain(v) {
            return v.clone();
        }
        let mut o = Map::new();
        for (k, x) in v.as_object().into_iter().flatten() {
            let mut p = path.to_vec();
            p.push(k.clone());
            if !self.is_personal(&p) {
                let out = if Self::plain(x) || x.is_array() { self.strip(&p, x) } else { x.clone() };
                o.insert(k.clone(), out);
            }
        }
        Value::Object(o)
    }

    fn diff_rec(&self, a: &Value, b: &Value, path: &[String], out: &mut Out, lvl: usize) {
        if let Some(f) = self.list_id(path) {
            if let (Some(aa), Some(bb)) = (a.as_array(), b.as_array()) {
                if Self::unique_ids(aa, &f) && Self::unique_ids(bb, &f) {
                    let find = |arr: &[Value], id: &Value| -> Option<Value> {
                        arr.iter().find(|x| Self::id_of(x, &f).as_ref() == Some(id)).cloned()
                    };
                    for x in aa {
                        if let Some(id) = Self::id_of(x, &f) {
                            if bb.iter().all(|y| Self::id_of(y, &f).as_ref() != Some(&id)) {
                                out.mid.push(json!({ "o": "del", "path": path, "id": id }));
                            }
                        }
                    }
                    for (at, x) in bb.iter().enumerate() {
                        let Some(id) = Self::id_of(x, &f) else { continue };
                        if aa.iter().all(|y| Self::id_of(y, &f).as_ref() != Some(&id)) {
                            let mut p = path.to_vec();
                            p.push(format!("#{}", js_str(&id)));
                            out.mid.push(json!({ "o": "add", "path": path, "id": id, "v": self.strip(&p, x), "at": at }));
                        }
                    }
                    for x in bb {
                        let Some(id) = Self::id_of(x, &f) else { continue };
                        if let Some(ax) = find(aa, &id) {
                            let mut p = path.to_vec();
                            p.push(format!("#{}", js_str(&id)));
                            self.item_rec(&p, &ax, x, out);
                        }
                    }
                    let ids = |arr: &[Value]| -> Vec<Value> { arr.iter().filter_map(|x| Self::id_of(x, &f)).collect() };
                    let ids_a = ids(aa);
                    let ids_b = ids(bb);
                    let was: Vec<String> = ids_a.iter().filter(|id| ids_b.contains(id)).map(js_str).collect();
                    let now: Vec<String> = ids_b.iter().filter(|id| ids_a.contains(id)).map(js_str).collect();
                    if was.join("\u{0}") != now.join("\u{0}") {
                        out.post.push(json!({ "o": "ord", "path": path, "v": ids_b }));
                    }
                    return;
                }
            }
        }
        if Self::plain(a) && Self::plain(b) && lvl < self.depth {
            let ao = a.as_object().into_iter().flatten();
            let bo = b.as_object().into_iter().flatten();
            let mut keys: Vec<String> = ao.clone().map(|(k, _)| k.clone()).collect();
            for (k, _) in bo.clone() {
                if !keys.contains(k) {
                    keys.push(k.clone());
                }
            }
            for k in keys {
                let mut p = path.to_vec();
                p.push(k.clone());
                let av = a.get(&k);
                let bv = b.get(&k);
                if self.is_personal(&p) || Self::same(av, bv) {
                    continue;
                }
                match bv {
                    None => out.mid.push(json!({ "o": "put", "path": p, "x": 1 })),
                    Some(bk) => match av {
                        None => out.mid.push(json!({ "o": "put", "path": p, "v": self.strip(&p, bk) })),
                        Some(ak) => self.diff_rec(ak, bk, &p, out, lvl + 1),
                    },
                }
            }
            return;
        }
        if !Self::same(Some(a), Some(b)) {
            out.mid.push(json!({ "o": "put", "path": path, "v": self.strip(path, b) }));
        }
    }
    fn item_rec(&self, path: &[String], a: &Value, b: &Value, out: &mut Out) {
        let groups: Vec<(String, Vec<String>)> = self.atomic.get(&Self::pat(path)).cloned().unwrap_or_default();
        let mut in_group: HashSet<String> = HashSet::new();
        for (_, fs) in &groups {
            for f in fs {
                in_group.insert(f.clone());
            }
        }
        for (name, fields) in &groups {
            if fields.iter().any(|k| !Self::same(a.get(k), b.get(k))) {
                let mut v = Map::new();
                for k in fields {
                    if let Some(bk) = b.get(k) {
                        v.insert(k.clone(), bk.clone());
                    }
                }
                let mut p = path.to_vec();
                p.push(name.clone());
                out.mid.push(json!({ "o": "atom", "path": p, "v": Value::Object(v) }));
            }
        }
        let mut keys: Vec<String> = a.as_object().into_iter().flatten().map(|(k, _)| k.clone()).collect();
        for (k, _) in b.as_object().into_iter().flatten() {
            if !keys.contains(k) {
                keys.push(k.clone());
            }
        }
        for k in keys {
            let mut p = path.to_vec();
            p.push(k.clone());
            let av = a.get(&k);
            let bv = b.get(&k);
            if in_group.contains(&k) || self.is_personal(&p) || Self::same(av, bv) {
                continue;
            }
            if self.list_id(&p).is_some() {
                let empty = json!([]);
                let a_list = av.filter(|v| v.is_array()).unwrap_or(&empty);
                let b_list = bv.filter(|v| v.is_array()).unwrap_or(&empty);
                self.diff_rec(a_list, b_list, &p, out, 0);
            } else {
                match bv {
                    None => out.mid.push(json!({ "o": "put", "path": p, "x": 1 })),
                    Some(bk) => out.mid.push(json!({ "o": "put", "path": p, "v": self.strip(&p, bk) })),
                }
            }
        }
    }
    /// `diff(a, b)`: the ops turning `a` into `b` (mid ops, then order ops).
    pub fn diff(&self, a: &Value, b: &Value) -> Vec<Value> {
        let mut out = Out { mid: Vec::new(), post: Vec::new() };
        self.diff_rec(a, b, &[], &mut out, 0);
        out.mid.into_iter().chain(out.post).collect()
    }

    // ---- paths in a document ----
    fn at_container<'a>(&self, root: &'a Value, path: &[String]) -> Option<&'a Value> {
        let mut cur = root;
        for i in 0..path.len().saturating_sub(1) {
            let s = &path[i];
            if let Some(idpart) = s.strip_prefix('#') {
                let f = self.list_id(&path[..i])?;
                let arr = cur.as_array()?;
                cur = arr.iter().find(|x| Self::id_of(x, &f).map(|v| js_str(&v)) == Some(idpart.to_string()))?;
            } else {
                cur = cur.as_object()?.get(s)?;
            }
            if cur.is_null() {
                return None;
            }
        }
        Some(cur)
    }
    /// `get(root, path)`.
    pub fn get(&self, root: &Value, path: &[String]) -> Option<Value> {
        if path.is_empty() {
            return Some(root.clone());
        }
        let container = self.at_container(root, path)?;
        let last = path.last()?;
        if let Some(idpart) = last.strip_prefix('#') {
            let f = self.list_id(&path[..path.len() - 1])?;
            let arr = container.as_array()?;
            return arr.iter().find(|x| Self::id_of(x, &f).map(|v| js_str(&v)) == Some(idpart.to_string())).cloned();
        }
        container.as_object()?.get(last).cloned()
    }
    fn list(&self, root: &Value, path: &[String]) -> Option<Vec<Value>> {
        match self.get(root, path) {
            Some(Value::Array(a)) => Some(a),
            _ => None,
        }
    }
    fn ids_of_opt(&self, root: &Value, path: &[String]) -> Vec<Value> {
        let Some(list) = self.list(root, path) else { return Vec::new() };
        let Some(f) = self.list_id(path) else { return Vec::new() };
        list.iter().filter_map(|x| Self::id_of(x, &f)).collect()
    }
    /// `idsOf(root, path)`.
    pub fn ids_of(&self, root: &Value, path: &[String]) -> Vec<Value> {
        self.ids_of_opt(root, path)
    }
    fn get_mut<'a>(&self, root: &'a mut Value, path: &[String]) -> Option<&'a mut Value> {
        if path.is_empty() {
            return Some(root);
        }
        let last = path.last()?.clone();
        let mut cur = root;
        for i in 0..path.len() - 1 {
            let s = &path[i];
            if let Some(idpart) = s.strip_prefix('#') {
                let f = self.list_id(&path[..i])?;
                let arr = cur.as_array_mut()?;
                let pos = arr.iter().position(|x| Self::id_of(x, &f).map(|v| js_str(&v)) == Some(idpart.to_string()))?;
                cur = &mut arr[pos];
            } else {
                cur = cur.as_object_mut()?.get_mut(s)?;
            }
            if cur.is_null() {
                return None;
            }
        }
        if let Some(idpart) = last.strip_prefix('#') {
            let f = self.list_id(&path[..path.len() - 1])?;
            let arr = cur.as_array_mut()?;
            let pos = arr.iter().position(|x| Self::id_of(x, &f).map(|v| js_str(&v)) == Some(idpart.to_string()))?;
            return arr.get_mut(pos);
        }
        cur.as_object_mut()?.get_mut(&last)
    }
    fn list_mut<'a>(&self, root: &'a mut Value, path: &[String]) -> Option<&'a mut Vec<Value>> {
        self.get_mut(root, path)?.as_array_mut()
    }
    fn apply_one(&self, root: &mut Value, op: &Value) {
        let path: Vec<String> =
            op.get("path").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(ToString::to_string).collect();
        match op.get("o").and_then(Value::as_str).unwrap_or("") {
            "add" => {
                let exists_array = self.get(root, &path).is_some_and(|v| v.is_array());
                if !exists_array {
                    let last = path.last().cloned().unwrap_or_default();
                    if last.starts_with('#') || path.is_empty() {
                        return;
                    }
                    let Some(container) = self.get_mut(root, &path[..path.len() - 1]) else { return };
                    let Some(obj) = container.as_object_mut() else { return };
                    obj.insert(last, json!([]));
                }
                let Some(f) = self.list_id(&path) else { return };
                let id = op.get("id").cloned().unwrap_or(Value::Null);
                let v = op.get("v").cloned().unwrap_or(Value::Null);
                let Some(l) = self.list_mut(root, &path) else { return };
                if let Some(i) = l.iter().position(|x| Self::id_of(x, &f).as_ref() == Some(&id)) {
                    l[i] = v;
                } else {
                    let len = l.len() as i64;
                    let mut idx = match op.get("at").and_then(Value::as_i64) {
                        Some(a) => a.min(len),
                        None => len,
                    };
                    if idx < 0 {
                        idx = (len + idx).max(0);
                    }
                    l.insert(idx as usize, v);
                }
            }
            "del" => {
                let Some(f) = self.list_id(&path) else { return };
                let id = op.get("id").cloned().unwrap_or(Value::Null);
                if let Some(l) = self.list_mut(root, &path) {
                    if let Some(i) = l.iter().position(|x| Self::id_of(x, &f).as_ref() == Some(&id)) {
                        l.remove(i);
                    }
                }
            }
            "put" => {
                let last = path.last().cloned().unwrap_or_default();
                if last.starts_with('#') || path.is_empty() {
                    return;
                }
                let Some(parent) = (if path.len() <= 1 {
                    root.as_object_mut()
                } else {
                    self.get_mut(root, &path[..path.len() - 1]).and_then(|v| v.as_object_mut())
                }) else {
                    return;
                };
                if op.get("x").is_some_and(truthy) {
                    parent.remove(&last);
                } else {
                    parent.insert(last, op.get("v").cloned().unwrap_or(Value::Null));
                }
            }
            "atom" => {
                if path.is_empty() {
                    return;
                }
                let item_path = &path[..path.len() - 1];
                let group = path.last().cloned().unwrap_or_default();
                let fields: Vec<String> = self
                    .atomic
                    .get(&Self::pat(item_path))
                    .and_then(|gs| gs.iter().find(|(n, _)| *n == group))
                    .map(|(_, fs)| fs.clone())
                    .unwrap_or_default();
                let v = op.get("v").cloned().unwrap_or(Value::Null);
                let Some(item) = self.get_mut(root, item_path) else { return };
                if !item.is_object() {
                    return;
                }
                let Some(obj) = item.as_object_mut() else { return };
                for k in fields {
                    match v.get(&k) {
                        None => {
                            obj.remove(&k);
                        }
                        Some(x) => {
                            obj.insert(k, x.clone());
                        }
                    }
                }
            }
            "ord" => {
                let Some(f) = self.list_id(&path) else { return };
                let v: Vec<Value> = op.get("v").and_then(Value::as_array).cloned().unwrap_or_default();
                let Some(l) = self.list_mut(root, &path) else { return };
                let old = l.clone();
                let mut next: Vec<Value> =
                    v.iter().filter_map(|id| old.iter().find(|x| Self::id_of(x, &f).as_ref() == Some(id)).cloned()).collect();
                for x in &old {
                    if let Some(id) = Self::id_of(x, &f) {
                        if next.iter().all(|y| Self::id_of(y, &f).as_ref() != Some(&id)) {
                            next.push(x.clone());
                        }
                    }
                }
                *l = next;
            }
            _ => {}
        }
    }
    /// `apply(root, ops)`: apply in place.
    pub fn apply(&self, root: &mut Value, ops: &[Value]) {
        for op in ops {
            self.apply_one(root, op);
        }
    }
    /// `invert(root, ops)`: the inverse of `ops` on `root` (the document before the ops), in apply order.
    pub fn invert(&self, root: &Value, ops: &[Value]) -> Vec<Value> {
        let mut lists2: HashMap<String, Vec<Value>> = HashMap::new();
        let mut out: Vec<Option<Value>> = Vec::new();
        for op in ops {
            let o = op.get("o").and_then(Value::as_str).unwrap_or("");
            let path: Vec<String> =
                op.get("path").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(ToString::to_string).collect();
            let mut inv: Option<Value> = None;
            if o == "g" {
                inv = Some(op.clone());
            } else if o == "add" || o == "del" {
                let key = path.join("\u{0}");
                if !lists2.contains_key(&key) {
                    lists2.insert(key.clone(), self.ids_of_opt(root, &path));
                }
                let id = op.get("id").cloned().unwrap_or(Value::Null);
                let (i, x) = {
                    let l = lists2.get(&key).cloned().unwrap_or_default();
                    let i = l.iter().position(|x| *x == id);
                    let x = i.and_then(|idx| {
                        let mut p = path.clone();
                        p.push(format!("#{}", js_str(&id)));
                        let _ = idx;
                        self.get(root, &p)
                    });
                    (i, x)
                };
                inv = Some(match &x {
                    Some(x) => {
                        let mut p = path.clone();
                        p.push(format!("#{}", js_str(&id)));
                        json!({ "o": "add", "path": path, "id": id, "v": self.strip(&p, x), "at": i.unwrap_or(0) })
                    }
                    None => json!({ "o": "del", "path": path, "id": id }),
                });
                let l = lists2.entry(key).or_default();
                if o == "add" {
                    if i.is_none() {
                        let len = l.len() as i64;
                        let mut idx = match op.get("at").and_then(Value::as_i64) {
                            Some(a) => a.min(len),
                            None => len,
                        };
                        if idx < 0 {
                            idx = (len + idx).max(0);
                        }
                        l.insert(idx as usize, id);
                    }
                } else if let Some(i) = i {
                    l.remove(i);
                }
            } else if o == "put" {
                let v = self.get(root, &path);
                inv = Some(match v {
                    None => json!({ "o": "put", "path": path, "x": 1 }),
                    Some(v) => json!({ "o": "put", "path": path, "v": v }),
                });
            } else if o == "atom" {
                if path.is_empty() {
                    inv = None;
                } else {
                    let item_path = &path[..path.len() - 1];
                    let group = path.last().cloned().unwrap_or_default();
                    let fields: Vec<String> = self
                        .atomic
                        .get(&Self::pat(item_path))
                        .and_then(|gs| gs.iter().find(|(n, _)| *n == group))
                        .map(|(_, fs)| fs.clone())
                        .unwrap_or_default();
                    inv = match self.get(root, item_path) {
                        Some(it) if it.is_object() => {
                            let mut v = Map::new();
                            for k in fields {
                                if let Some(x) = it.get(&k) {
                                    v.insert(k, x.clone());
                                }
                            }
                            Some(json!({ "o": "atom", "path": path, "v": Value::Object(v) }))
                        }
                        _ => None,
                    };
                }
            } else if o == "ord" {
                let key = path.join("\u{0}");
                if !lists2.contains_key(&key) {
                    lists2.insert(key.clone(), self.ids_of_opt(root, &path));
                }
                let l = lists2.get(&key).cloned().unwrap_or_default();
                inv = Some(json!({ "o": "ord", "path": path, "v": l }));
                let v: Vec<Value> = op.get("v").and_then(Value::as_array).cloned().unwrap_or_default();
                let mut next: Vec<Value> = v.iter().filter(|id| l.contains(id)).cloned().collect();
                for id in &l {
                    if !next.contains(id) {
                        next.push(id.clone());
                    }
                }
                lists2.insert(key, next);
            }
            out.push(inv);
        }
        let mut r: Vec<Value> = out.into_iter().rev().flatten().collect();
        if let Some(gi) = r.iter().position(|o| o.get("o").and_then(Value::as_str) == Some("g")) {
            if gi > 0 {
                let g = r.remove(gi);
                r.insert(0, g);
            }
        }
        r
    }
    /// Where an op lands: the innermost list item on its path and the field below it, else a meta key.
    pub fn key_of(&self, path: &[String]) -> Value {
        let mut last: Option<usize> = None;
        for (i, s) in path.iter().enumerate() {
            if s.starts_with('#') {
                last = Some(i);
            }
        }
        match last {
            None => json!({ "k": format!("meta:{}", path.join("/")) }),
            Some(l) => json!({
                "k": format!("e:{}", path[..=l].join("/")),
                "f": path[l + 1..].join("/")
            }),
        }
    }
    fn reads(&self, op: &Value) -> Vec<String> {
        let path: Vec<String> =
            op.get("path").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(ToString::to_string).collect();
        let o = op.get("o").and_then(Value::as_str).unwrap_or("");
        let mut out: Vec<String> = Vec::new();
        let extra = if o == "add" || o == "del" { 0 } else { 1 };
        for i in 0..path.len() {
            if path[i].starts_with('#') && i < path.len().saturating_sub(extra) {
                out.push(format!("e:{}", path[..=i].join("/")));
            }
        }
        if let (Some(refs), Some(v)) = (&self.refs, op.get("v")) {
            if v.is_null() {
                // JS `op.v !== undefined`: null still counts
            }
            for k in refs(op) {
                out.push(k);
            }
        }
        out
    }
    /// `touched(ops)`: every item key and meta key the ops read or change.
    pub fn touched(&self, ops: &[Value]) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        let mut seen: HashSet<(String, String, String)> = HashSet::new();
        let add = |x: Value, out: &mut Vec<Value>, seen: &mut HashSet<(String, String, String)>| {
            let k = x.get("k").and_then(Value::as_str).unwrap_or("").to_string();
            let m = x.get("m").and_then(Value::as_str).unwrap_or("").to_string();
            let f = x.get("f").and_then(Value::as_str).unwrap_or("").to_string();
            let key = (k, m, f);
            if seen.insert(key) {
                out.push(x);
            }
        };
        for op in ops {
            let o = op.get("o").and_then(Value::as_str).unwrap_or("");
            if o == "g" {
                continue;
            }
            let path: Vec<String> =
                op.get("path").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).map(ToString::to_string).collect();
            if o == "add" || o == "del" {
                let mut p = path.clone();
                p.push(format!("#{}", js_str(op.get("id").unwrap_or(&Value::Null))));
                add(json!({ "k": format!("e:{}", p.join("/")), "m": if o == "add" { "c" } else { "d" } }), &mut out, &mut seen);
            } else if o == "ord" {
                add(json!({ "k": format!("meta:{}.order", path.join("/")), "m": "p", "f": "v" }), &mut out, &mut seen);
            } else if o == "atom" {
                let k = self.key_of(&path[..path.len().saturating_sub(1)]);
                add(json!({ "k": k.get("k"), "m": "s" }), &mut out, &mut seen);
            } else if o == "put" {
                let ko = self.key_of(&path);
                let k = ko.get("k").cloned().unwrap_or(json!(""));
                let f = ko.get("f").and_then(Value::as_str).unwrap_or("");
                if !f.is_empty() {
                    add(json!({ "k": k, "m": "p", "f": f }), &mut out, &mut seen);
                } else {
                    add(json!({ "k": k, "m": "p", "f": "v" }), &mut out, &mut seen);
                }
            }
            for k in self.reads(op) {
                let has = out
                    .iter()
                    .any(|x| x.get("k").and_then(Value::as_str) == Some(k.as_str()) && x.get("m").and_then(Value::as_str) != Some("r"));
                if !has {
                    add(json!({ "k": k, "m": "r" }), &mut out, &mut seen);
                }
            }
        }
        out
    }
}
struct Out {
    mid: Vec<Value>,
    post: Vec<Value>,
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else {
                format!("{}", n.as_f64().unwrap_or(0.0))
            }
        }
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        _ => String::new(),
    }
}

/// `canonical(v)`: stable text for a document (object keys sorted), what convergence compares.
pub fn canonical(v: &Value) -> String {
    fn walk(x: &Value) -> Value {
        match x {
            Value::Array(a) => Value::Array(a.iter().map(walk).collect()),
            Value::Object(o) => {
                let mut keys: Vec<&String> = o.keys().collect();
                keys.sort();
                let mut m = Map::new();
                for k in keys {
                    m.insert(k.clone(), walk(&o[k]));
                }
                Value::Object(m)
            }
            other => other.clone(),
        }
    }
    walk(v).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn live_state_oracle() {
        // oracle: node on app/live-state.js stateCore/canonical
        let c = StateCore::new(
            &[("defs", "id"), ("defs/*/insts", "id")],
            &[("defs/*", &[("geo", &["verts", "edges", "faces"])])],
            &["nextId", "defs/*/next"],
            3,
        );
        let a = json!({
            "nextId": 5,
            "meta": { "title": "A", "n": 1, "deep": { "a": 1, "b": 2, "c": { "d": 1, "e": 2, "h": 3, "i": 4 } } },
            "defs": [
                { "id": "d1", "next": 2, "name": "D1", "verts": [1, 2], "edges": [3], "faces": [4],
                  "insts": [ { "id": "i1", "at": [0, 0, 0] }, { "id": "i2", "at": [1, 0, 0], "tag": "t" } ] },
                { "id": "d2", "name": "D2", "insts": [] }
            ]
        });
        let b = json!({
            "nextId": 9,
            "meta": { "title": "B", "n": 1, "deep": { "a": 1, "b": 3, "c": { "d": 1, "e": 9, "h": 3, "i": 4 } } },
            "defs": [
                { "id": "d1", "next": 7, "name": "D1", "verts": [1, 2, 3], "edges": [3], "faces": [4, 5],
                  "insts": [ { "id": "i2", "at": [1, 0, 0], "tag": "t2" }, { "id": "i3", "at": [2, 0, 0] } ] },
                { "id": "d3", "name": "D3", "insts": [] }
            ]
        });
        let ops = c.diff(&a, &b);
        assert_eq!(
            json!(ops),
            json!([
                { "o": "put", "path": ["meta", "title"], "v": "B" },
                { "o": "put", "path": ["meta", "deep", "b"], "v": 3 },
                { "o": "put", "path": ["meta", "deep", "c"], "v": { "d": 1, "e": 9, "h": 3, "i": 4 } },
                { "o": "del", "path": ["defs"], "id": "d2" },
                { "o": "add", "path": ["defs"], "id": "d3", "v": { "id": "d3", "name": "D3", "insts": [] }, "at": 1 },
                { "o": "atom", "path": ["defs", "#d1", "geo"], "v": { "verts": [1, 2, 3], "edges": [3], "faces": [4, 5] } },
                { "o": "del", "path": ["defs", "#d1", "insts"], "id": "i1" },
                { "o": "add", "path": ["defs", "#d1", "insts"], "id": "i3", "v": { "id": "i3", "at": [2, 0, 0] }, "at": 1 },
                { "o": "put", "path": ["defs", "#d1", "insts", "#i2", "tag"], "v": "t2" }
            ])
        );
        let inv = c.invert(&a, &ops);
        assert_eq!(
            json!(inv),
            json!([
                { "o": "put", "path": ["defs", "#d1", "insts", "#i2", "tag"], "v": "t" },
                { "o": "del", "path": ["defs", "#d1", "insts"], "id": "i3" },
                { "o": "add", "path": ["defs", "#d1", "insts"], "id": "i1", "v": { "id": "i1", "at": [0, 0, 0] }, "at": 0 },
                { "o": "atom", "path": ["defs", "#d1", "geo"], "v": { "verts": [1, 2], "edges": [3], "faces": [4] } },
                { "o": "del", "path": ["defs"], "id": "d3" },
                { "o": "add", "path": ["defs"], "id": "d2", "v": { "id": "d2", "name": "D2", "insts": [] }, "at": 1 },
                { "o": "put", "path": ["meta", "deep", "c"], "v": { "d": 1, "e": 2, "h": 3, "i": 4 } },
                { "o": "put", "path": ["meta", "deep", "b"], "v": 2 },
                { "o": "put", "path": ["meta", "title"], "v": "A" }
            ])
        );
        // apply on a copy of a with its personal fields (they are not sent, so the receiver keeps its own)
        let mut root = a.clone();
        c.apply(&mut root, &ops);
        // the receiver keeps its own personal fields (they never travel)
        let mut b_exp = b.clone();
        b_exp["nextId"] = json!(5);
        b_exp["defs"][0]["next"] = json!(2);
        assert_eq!(canonical(&root), canonical(&b_exp));
        // inverse restores a from b carrying a's personal fields
        let mut back = b.clone();
        back["nextId"] = json!(5);
        back["defs"][0]["next"] = json!(2);
        c.apply(&mut back, &inv);
        assert_eq!(canonical(&back), canonical(&a));
        assert_eq!(
            json!(c.touched(&ops)),
            json!([
                { "k": "meta:meta/title", "m": "p", "f": "v" },
                { "k": "meta:meta/deep/b", "m": "p", "f": "v" },
                { "k": "meta:meta/deep/c", "m": "p", "f": "v" },
                { "k": "e:defs/#d2", "m": "d" },
                { "k": "e:defs/#d3", "m": "c" },
                { "k": "e:defs/#d1", "m": "s" },
                { "k": "e:defs/#d1/insts/#i1", "m": "d" },
                { "k": "e:defs/#d1/insts/#i3", "m": "c" },
                { "k": "e:defs/#d1/insts/#i2", "m": "p", "f": "tag" }
            ])
        );
        // keyOf / idsOf / strip / canonical
        assert_eq!(c.key_of(&s(&["meta", "title"])), json!({ "k": "meta:meta/title" }));
        assert_eq!(c.key_of(&s(&["defs", "#d1", "insts", "#i2", "tag"])), json!({ "k": "e:defs/#d1/insts/#i2", "f": "tag" }));
        assert_eq!(c.key_of(&s(&["defs", "#d1", "geo"])), json!({ "k": "e:defs/#d1", "f": "geo" }));
        assert_eq!(c.key_of(&[]), json!({ "k": "meta:" }));
        assert_eq!(c.ids_of(&a, &s(&["defs"])), vec![json!("d1"), json!("d2")]);
        assert_eq!(c.ids_of(&a, &s(&["defs", "#d1", "insts"])), vec![json!("i1"), json!("i2")]);
        assert_eq!(
            c.strip(&s(&["defs", "#d1"]), &json!({ "id": "d1", "next": 2, "name": "D1", "keep": { "next": 1, "x": 2 } })),
            json!({ "id": "d1", "name": "D1", "keep": { "next": 1, "x": 2 } })
        );
        assert_eq!(canonical(&json!({ "b": 1, "a": [{ "z": 1, "y": 2 }] })), "{\"a\":[{\"y\":2,\"z\":1}],\"b\":1}");
        // order + nested sub-list + put removal/insertion (cfg depth 2)
        let c2 = StateCore::new(&[("L", "id")], &[], &[], 2);
        let d1 = json!({ "L": [{ "id": "a", "v": 1 }, { "id": "b", "v": 2 }, { "id": "c", "v": 3 }], "o": { "x": { "y": 1 } } });
        let d2 = json!({ "L": [{ "id": "c", "v": 3 }, { "id": "a", "v": 9 }, { "id": "d", "v": 4 }], "o": { "x": { "y": 1 } } });
        let o2 = c2.diff(&d1, &d2);
        assert_eq!(
            json!(o2),
            json!([
                { "o": "del", "path": ["L"], "id": "b" },
                { "o": "add", "path": ["L"], "id": "d", "v": { "id": "d", "v": 4 }, "at": 2 },
                { "o": "put", "path": ["L", "#a", "v"], "v": 9 },
                { "o": "ord", "path": ["L"], "v": ["c", "a", "d"] }
            ])
        );
        let i2 = c2.invert(&d1, &o2);
        assert_eq!(
            json!(i2),
            json!([
                { "o": "ord", "path": ["L"], "v": ["a", "c", "d"] },
                { "o": "put", "path": ["L", "#a", "v"], "v": 1 },
                { "o": "del", "path": ["L"], "id": "d" },
                { "o": "add", "path": ["L"], "id": "b", "v": { "id": "b", "v": 2 }, "at": 1 }
            ])
        );
        let mut r2 = d2.clone();
        c2.apply(&mut r2, &i2);
        assert_eq!(r2, d1);
        // refs in touched, put x, and ops without list/id
        let c3 = StateCore::new(&[("M", "id")], &[], &["p"], 3).with_refs(Box::new(|op| {
            if op.get("o").and_then(Value::as_str) == Some("put") && op.get("v") == Some(&json!(2)) {
                vec!["meta:r".to_string()]
            } else {
                vec![]
            }
        }));
        let o3 = c3.diff(&json!({ "a": { "b": 1 }, "p": 1 }), &json!({ "a": {}, "p": 2 }));
        assert_eq!(json!(o3), json!([{ "o": "put", "path": ["a", "b"], "x": 1 }]));
        assert_eq!(json!(c3.invert(&json!({ "a": { "b": 1 }, "p": 1 }), &o3)), json!([{ "o": "put", "path": ["a", "b"], "v": 1 }]));
        // a put that removes a value carries no `v`: refs are not asked
        assert_eq!(json!(c3.touched(&o3)), json!([{ "k": "meta:a/b", "m": "p", "f": "v" }]));
        // a put with a value asks refs for the keys it names
        let o3b = c3.diff(&json!({ "a": 1, "p": 1 }), &json!({ "a": 2, "p": 2 }));
        assert_eq!(json!(o3b), json!([{ "o": "put", "path": ["a"], "v": 2 }]));
        assert_eq!(json!(c3.touched(&o3b)), json!([{ "k": "meta:a", "m": "p", "f": "v" }, { "k": "meta:r", "m": "r" }]));
        assert_eq!(json!(c3.diff(&json!({ "a": 1, "b": 2 }), &json!({ "b": 2 }))), json!([{ "o": "put", "path": ["a"], "x": 1 }]));
        assert_eq!(json!(c3.diff(&json!({ "b": 2 }), &json!({ "a": 1, "b": 2 }))), json!([{ "o": "put", "path": ["a"], "v": 1 }]));
        // atomic on item fields
        let c4 = StateCore::new(&[("D", "id")], &[("D/*", &[("g", &["u", "v"])])], &[], 3);
        let g1 = json!({ "D": [{ "id": "x", "u": 1, "v": 2, "w": 3 }] });
        let g2 = json!({ "D": [{ "id": "x", "u": 1, "v": 9, "w": 3 }] });
        let o4 = c4.diff(&g1, &g2);
        assert_eq!(json!(o4), json!([{ "o": "atom", "path": ["D", "#x", "g"], "v": { "u": 1, "v": 9 } }]));
        assert_eq!(json!(c4.invert(&g1, &o4)), json!([{ "o": "atom", "path": ["D", "#x", "g"], "v": { "u": 1, "v": 2 } }]));
        assert_eq!(json!(c4.touched(&o4)), json!([{ "k": "e:D/#x", "m": "s" }]));
        let mut r4 = g1.clone();
        c4.apply(&mut r4, &o4);
        assert_eq!(r4, g2);
        // add replacing an existing id, creating a missing list, put and ord with missing ids
        let c5 = StateCore::new(&[("L", "id")], &[], &[], 3);
        let mut h = json!({ "q": 1 });
        let ops5 = json!([
            { "o": "add", "path": ["L"], "id": "n1", "v": { "id": "n1", "k": 1 } },
            { "o": "put", "path": ["q"], "v": 2 },
            { "o": "put", "path": ["gone"], "x": 1 },
            { "o": "del", "path": ["L"], "id": "nope" },
            { "o": "add", "path": ["L"], "id": "n1", "v": { "id": "n1", "k": 9 }, "at": 0 }
        ]);
        let ops5v: Vec<Value> = ops5.as_array().cloned().unwrap_or_default();
        c5.apply(&mut h, &ops5v);
        assert_eq!(h, json!({ "q": 2, "L": [{ "id": "n1", "k": 9 }] }));
    }
}
