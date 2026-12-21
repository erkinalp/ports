//! workspaces.js (0.7) — ModelCraft's workspaces (Model · Mesh · UV · Shading · Animate · Render): the registry part. DOM-free.
//! Ported from `modelcraft-v0.14.0/app/workspaces.js`: MODEL (built in), ORDER, MODEL_GROUPS, registerWorkspace (with its
//! programmer-facing error messages), getWorkspace, listWorkspaces (ORDER rank, then registration order) and
//! workspaceOfCmd. toolbarGroups/switcher (markup) are not ported here.

use serde_json::{Value, json};

/// The switcher's order; workspaces not listed follow in the order they registered.
pub const ORDER: [&str; 8] = ["model", "mesh", "curve", "uv", "sculpt", "shading", "animate", "render"];
/// Model's own toolbar groups: hidden in the other workspaces.
pub const MODEL_GROUPS: [&str; 3] = ["Draw", "Modify", "Organize"];
const HOOKS: [&str; 7] = ["enter", "exit", "command", "renderPanel", "keydown", "toolState", "changed"];

fn model_def() -> Value {
    json!({"id": "model", "labelKey": "app.ws.model", "icon": "box", "builtin": true, "groups": []})
}

fn id_ok(s: &str) -> bool {
    let b = s.as_bytes();
    (2..=24).contains(&b.len()) && b[0].is_ascii_lowercase() && b[1..].iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}
fn key_ok(s: &str) -> bool {
    let b = s.as_bytes();
    (2..=81).contains(&b.len())
        && b[0].is_ascii_lowercase()
        && b[1..].iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'.' || *c == b'-')
}
fn icon_ok(s: &str) -> bool {
    let b = s.as_bytes();
    (1..=40).contains(&b.len()) && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}
fn cmd_ok(id: &str, cmd: &str) -> bool {
    let Some(rest) = cmd.strip_prefix(&format!("{id}-")) else { return false };
    let b = rest.as_bytes();
    (1..=40).contains(&b.len()) && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}
/// A string property as the JS regex test sees it: falsy values become ''.
fn prop_str(o: &serde_json::Map<String, Value>, k: &str) -> String {
    match o.get(k) {
        None | Some(Value::Null) => String::new(),
        Some(Value::Bool(b)) => {
            if *b {
                "true".to_string()
            } else {
                String::new()
            }
        }
        Some(Value::Number(n)) => {
            let v = n.as_f64().unwrap_or(0.0);
            if v == 0.0 {
                String::new()
            } else if v.fract() == 0.0 {
                format!("{}", v as i64)
            } else {
                format!("{v}")
            }
        }
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => a.iter().map(|e| if e.is_null() { String::new() } else { format!("{e}") }).collect::<Vec<_>>().join(","),
        Some(Value::Object(_)) => "[object Object]".to_string(),
    }
}
fn js_str(v: Option<&Value>) -> String {
    match v {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::Bool(b)) => if *b { "true" } else { "false" }.to_string(),
        Some(Value::Number(n)) => {
            let x = n.as_f64().unwrap_or(0.0);
            if x.fract() == 0.0 && x.is_finite() { format!("{}", x as i64) } else { format!("{x}") }
        }
        Some(Value::String(s)) => s.clone(),
        Some(x) => format!("{x}"),
    }
}

/// The workspace registry (Model built in).
pub struct Workspaces {
    reg: Vec<Value>,
    cmds: Vec<(String, String)>,
}
impl Default for Workspaces {
    fn default() -> Self {
        Self::new()
    }
}
impl Workspaces {
    pub fn new() -> Workspaces {
        Workspaces { reg: vec![model_def()], cmds: Vec::new() }
    }
    /// Add a workspace; Err carries the JS error's message ("registerWorkspace: …").
    pub fn register(&mut self, def: &Value) -> Result<Value, String> {
        let bad = |msg: String| Err(format!("registerWorkspace: {msg}"));
        let Some(o) = def.as_object() else {
            return Err("registerWorkspace: no definition".to_string());
        };
        let idv = o.get("id");
        let id_s = match idv {
            Some(Value::String(s)) => Some(s.clone()),
            _ => None,
        };
        let Some(id) = id_s.filter(|s| id_ok(s)) else {
            return bad(format!("id \"{}\" must be 2–24 lower-case letters or digits", js_str(idv)));
        };
        if self.reg.iter().any(|w| w.get("id").and_then(|v| v.as_str()) == Some(id.as_str())) {
            return bad(format!("\"{id}\" is already registered"));
        }
        if !key_ok(&prop_str(o, "labelKey")) {
            return bad(format!("{id}: labelKey"));
        }
        if o.contains_key("icon") && !icon_ok(&prop_str(o, "icon")) {
            return bad(format!("{id}: icon"));
        }
        for h in HOOKS {
            if o.contains_key(h) {
                return bad(format!("{id}: {h} must be a function"));
            }
        }
        let groups_v = match o.get("groups") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) => a.clone(),
            Some(_) => return bad(format!("{id}: at most 6 groups")),
        };
        if groups_v.len() > 6 {
            return bad(format!("{id}: at most 6 groups"));
        }
        let mut cmds_new: Vec<String> = Vec::new();
        let mut clean_groups: Vec<Value> = Vec::new();
        for g in &groups_v {
            let Some(go) = g.as_object() else {
                return bad(format!("{id}: a group needs a labelKey and at most 32 items"));
            };
            let items_v = match go.get("items") {
                Some(Value::Array(items)) if items.len() <= 32 => items.clone(),
                _ => return bad(format!("{id}: a group needs a labelKey and at most 32 items")),
            };
            if !key_ok(&prop_str(go, "labelKey")) {
                return bad(format!("{id}: a group needs a labelKey and at most 32 items"));
            }
            let mut clean_items: Vec<Value> = Vec::new();
            for it in &items_v {
                let ito = it.as_object();
                let cmd_v = ito.and_then(|x| x.get("cmd"));
                let cmd_s = match cmd_v {
                    Some(Value::String(s)) => s.clone(),
                    _ => String::new(),
                };
                if ito.is_none() || !matches!(cmd_v, Some(Value::String(_))) || !cmd_ok(&id, &cmd_s) {
                    return bad(format!("{id}: command \"{}\" must be named {id}-<name>", js_str(cmd_v)));
                }
                let used = self.cmds.iter().any(|(c, _)| *c == cmd_s) || cmds_new.contains(&cmd_s);
                if used {
                    return bad(format!("{id}: command \"{cmd_s}\" is already used"));
                }
                let icon = prop_str(ito.unwrap(), "icon");
                let label = prop_str(ito.unwrap(), "labelKey");
                let title = prop_str(ito.unwrap(), "titleKey");
                if !icon_ok(&icon) || !key_ok(&label) || !key_ok(&title) {
                    return bad(format!("{id}: {cmd_s} needs an icon, a labelKey and a titleKey"));
                }
                cmds_new.push(cmd_s.clone());
                clean_items.push(json!({"cmd": cmd_s, "icon": icon, "labelKey": label, "titleKey": title}));
            }
            clean_groups.push(json!({"labelKey": prop_str(go, "labelKey"), "items": clean_items}));
        }
        let mut stored = o.clone();
        let icon = match o.get("icon") {
            None | Some(Value::Null) => "grid".to_string(),
            Some(Value::String(s)) if s.is_empty() => "grid".to_string(),
            Some(v) => js_str(Some(v)),
        };
        stored.insert("icon".to_string(), json!(icon));
        stored.insert("groups".to_string(), Value::Array(clean_groups));
        stored.insert("builtin".to_string(), json!(false));
        let stored_v = Value::Object(stored);
        self.reg.push(stored_v.clone());
        for c in cmds_new {
            self.cmds.push((c, id.clone()));
        }
        Ok(stored_v)
    }
    /// `getWorkspace(id)`: the stored definition, or None.
    pub fn get(&self, id: &str) -> Option<&Value> {
        self.reg.iter().find(|w| w.get("id").and_then(|v| v.as_str()) == Some(id))
    }
    /// `listWorkspaces()`: ORDER rank first, then registration order.
    pub fn list(&self) -> Vec<Value> {
        let rank = |w: &Value| -> usize {
            let id = w.get("id").and_then(|v| v.as_str()).unwrap_or("");
            ORDER.iter().position(|o| *o == id).unwrap_or(ORDER.len())
        };
        let mut idx: Vec<(usize, usize, Value)> = self.reg.iter().enumerate().map(|(i, w)| (rank(w), i, w.clone())).collect();
        idx.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        idx.into_iter().map(|(_, _, w)| w).collect()
    }
    /// `workspaceOfCmd(cmd)`: the id of the workspace that owns a command, or None.
    pub fn workspace_of_cmd(&self, cmd: &str) -> Option<String> {
        self.cmds.iter().find(|(c, _)| c == cmd).map(|(_, id)| id.clone())
    }
}
