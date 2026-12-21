//! `render/engines.js` (0.8 RE.1) — the render engine interface's DOM-free helpers: BUILTIN, ENGINE_KINDS, WHERES,
//! FIELD_TYPES, ENGINE_KEY, GPL_PROGRAMS, isGplEngine, cleanEngineId, engineFor, modeFor, cleanEngineOpts,
//! validateEngine, createRegistry/defaultEngine/saveDefaultEngine and the registry object (register/unregister/get/ids/
//! resolve/describe). The page's sharedRegistry singleton and the async render/available functions stay with the page.

use std::collections::HashSet;

use serde_json::{Map, Value, json};

pub const BUILTIN: [&str; 2] = ["fast", "pt"];
pub const ENGINE_KINDS: [&str; 4] = ["internal", "render", "link", "open"];
pub const WHERES: [&str; 2] = ["web", "studio"];
pub const FIELD_TYPES: [&str; 4] = ["select", "number", "check", "text"];
/// The person's default engine (the Settings default; localStorage).
pub const ENGINE_KEY: &str = "cc-render:engine";
/// Programs never offered as an engine or an "Open in" target (rule 43: GPL).
pub const GPL_PROGRAMS: [&str; 1] = ["blender"];

/// Does this engine id name a GPL program ('blender', 'open.blender', 'my-addon.blender')?
pub fn is_gpl_engine(id: &str) -> bool {
    let last = id.to_ascii_lowercase();
    let last = last.split('.').next_back().unwrap_or("");
    GPL_PROGRAMS.contains(&last)
}

fn is_engine_id(s: &str) -> bool {
    // /^[a-z0-9][a-z0-9._-]{0,63}$/
    let b = s.as_bytes();
    if b.is_empty() || b.len() > 64 {
        return false;
    }
    if !(b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) {
        return false;
    }
    b[1..].iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'.' || *c == b'_' || *c == b'-')
}

/// `cleanEngineId(v)`: an engine id from anything, or '' when it is not one.
pub fn clean_engine_id(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) if is_engine_id(s) => s.clone(),
        _ => String::new(),
    }
}

/// `engineFor(settings)`: the engine id a settings object asks for, else the built-in its mode names.
pub fn engine_for(settings: Option<&Value>) -> String {
    let id = clean_engine_id(settings.and_then(|s| s.get("engine")));
    if !id.is_empty() {
        return id;
    }
    if settings.and_then(|s| s.get("mode")).and_then(|v| v.as_str()) == Some("hq") { "pt".to_string() } else { "fast".to_string() }
}

/// `modeFor(id)`: 'fast' for the raster engine, 'hq' for the path tracer and every outside engine.
pub fn mode_for(id: &str) -> &'static str {
    if id == "fast" { "fast" } else { "hq" }
}

/// `String(x)` for a JSON value (a missing property reads as `undefined`).
fn js_string(v: Option<&Value>) -> String {
    match v {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => crate::js::num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => {
            a.iter().map(|x| if x.is_null() { String::new() } else { js_string(Some(x)) }).collect::<Vec<_>>().join(",")
        }
        Some(Value::Object(_)) => "[object Object]".to_string(),
    }
}

/// JS truthiness of a JSON value (`!!x`).
fn js_truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(crate::js::truthy),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(_)) | Some(Value::Object(_)) => true,
    }
}

/// `cleanEngineOpts(v, fields)`: an outside engine's own settings, cleaned against its typed `settings` field list.
/// Unknown keys are dropped; a select keeps only an option's value, a number is clamped to min/max, a check is a
/// boolean, text loses control characters and is cut to 200 UTF-16 units. Properties whose JS value is `undefined`
/// are left out (as `JSON.stringify` drops them).
pub fn clean_engine_opts(v: Option<&Value>, fields: Option<&Value>) -> Value {
    let o = match v {
        Some(Value::Object(m)) => Some(m),
        _ => None,
    };
    let mut out = Map::new();
    let Some(Value::Array(list)) = fields else { return Value::Object(out) };
    for fv in list {
        let Some(f) = fv.as_object() else { continue };
        let key = js_string(f.get("key"));
        let x = o.and_then(|m| m.get(&key));
        let ftype = f.get("type").and_then(|t| t.as_str()).unwrap_or("");
        if ftype == "select" {
            let options: &[Value] = match f.get("options") {
                Some(Value::Array(a)) => a.as_slice(),
                _ => &[],
            };
            let sx = js_string(x);
            let matched = options.iter().any(|p| match p {
                Value::Object(pm) => js_string(pm.get("value")) == sx,
                _ => false,
            });
            if matched {
                if let Some(xv) = x {
                    out.insert(key, xv.clone());
                }
            } else if let Some(d) = f.get("default") {
                out.insert(key, d.clone());
            }
        } else if ftype == "number" {
            let n = crate::file::to_number(x);
            if n.is_finite() {
                let max = match f.get("max") {
                    Some(mv) if !mv.is_null() => crate::file::to_number(Some(mv)),
                    _ => n,
                };
                let min = match f.get("min") {
                    Some(mv) if !mv.is_null() => crate::file::to_number(Some(mv)),
                    _ => n,
                };
                let clamped = crate::js::min(max, crate::js::max(min, n));
                out.insert(key, if clamped.is_finite() { json!(clamped) } else { Value::Null });
            } else if let Some(d) = f.get("default") {
                out.insert(key, d.clone());
            }
        } else if ftype == "check" {
            let b = match x {
                Some(Value::Bool(b)) => *b,
                _ => js_truthy(f.get("default")),
            };
            out.insert(key, Value::Bool(b));
        } else if let Some(Value::String(s)) = x {
            let cleaned: String = s.chars().filter(|c| (*c as u32) >= 0x20).collect();
            out.insert(key, Value::String(crate::js::slice16(&cleaned, 200)));
        } else {
            let d = match f.get("default") {
                Some(v) if !v.is_null() => v.clone(),
                _ => Value::String(String::new()),
            };
            out.insert(key, d);
        }
    }
    Value::Object(out)
}

/// Which functions an engine definition carries: `available`, `render` (internal/render kinds) and `send`
/// (link/open kinds). In JS these are properties of the engine object; the Rust side keeps the data as JSON and the
/// function presence beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EngineFns {
    pub available: bool,
    pub render: bool,
    pub send: bool,
}

/// `validateEngine(def)`: `{ok, problems}` where every problem is a code, never prose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineValidation {
    pub ok: bool,
    pub problems: Vec<String>,
}

fn field_key_ok(k: &str) -> bool {
    // /^[a-zA-Z][a-zA-Z0-9_]{0,31}$/
    let b = k.as_bytes();
    if b.is_empty() || b.len() > 32 {
        return false;
    }
    if !b[0].is_ascii_alphabetic() {
        return false;
    }
    b[1..].iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

/// `validateEngine(def)`: is `def` an engine the registry will take? The function properties are passed in `fns`.
pub fn validate_engine(def: &Value, fns: EngineFns) -> EngineValidation {
    let mut p: Vec<String> = Vec::new();
    if !(def.is_object() || def.is_array()) {
        return EngineValidation { ok: false, problems: vec!["not_object".to_string()] };
    }
    let obj = def.as_object();
    let get = |k: &str| obj.and_then(|m| m.get(k));
    let id = clean_engine_id(get("id"));
    if id.is_empty() {
        p.push("bad_id".to_string());
    } else if is_gpl_engine(&id) || matches!(get("programId"), Some(Value::String(s)) if is_gpl_engine(s)) {
        p.push("gpl_program".to_string());
    }
    let name_str = matches!(get("name"), Some(Value::String(_)));
    let name_key_str = matches!(get("nameKey"), Some(Value::String(_)));
    if !name_str && !name_key_str {
        p.push("no_name".to_string());
    }
    let kind = get("kind").and_then(|v| v.as_str()).unwrap_or("");
    if !ENGINE_KINDS.contains(&kind) {
        p.push("bad_kind".to_string());
    }
    let where_ok = match get("where") {
        Some(Value::Array(a)) => !a.is_empty() && a.iter().all(|w| matches!(w, Value::String(s) if WHERES.contains(&s.as_str()))),
        _ => false,
    };
    if !where_ok {
        p.push("bad_where".to_string());
    }
    if !fns.available {
        p.push("no_available".to_string());
    }
    if (kind == "internal" || kind == "render") && !fns.render {
        p.push("no_render".to_string());
    }
    if (kind == "link" || kind == "open") && !fns.send {
        p.push("no_send".to_string());
    }
    let mut keys: HashSet<String> = HashSet::new();
    let mut bad_field = false;
    match get("settings") {
        None => {}
        Some(Value::Array(list)) => {
            for fv in list {
                let Some(f) = fv.as_object() else {
                    bad_field = true;
                    break;
                };
                let Some(Value::String(key)) = f.get("key") else {
                    bad_field = true;
                    break;
                };
                if !field_key_ok(key) || keys.contains(key) {
                    bad_field = true;
                    break;
                }
                let ftype = f.get("type").and_then(|t| t.as_str()).unwrap_or("");
                if !FIELD_TYPES.contains(&ftype) {
                    bad_field = true;
                    break;
                }
                keys.insert(key.clone());
                if ftype == "select" {
                    let options_ok = match f.get("options") {
                        Some(Value::Array(opts)) => {
                            !opts.is_empty()
                                && opts.iter().all(|x| match x {
                                    Value::Object(m) => m.contains_key("value"),
                                    _ => false,
                                })
                        }
                        _ => false,
                    };
                    if !options_ok {
                        bad_field = true;
                        break;
                    }
                }
            }
        }
        Some(_) => bad_field = true,
    }
    if bad_field {
        p.push("bad_field".to_string());
    }
    EngineValidation { ok: p.is_empty(), problems: p }
}

/// What an engine's `available()` answers (version and why normalised to strings).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Availability {
    pub ok: bool,
    pub version: String,
    pub why: String,
}
impl Availability {
    pub fn ok() -> Availability {
        Availability { ok: true, version: String::new(), why: String::new() }
    }
    pub fn no(why: &str) -> Availability {
        Availability { ok: false, version: String::new(), why: why.to_string() }
    }
}

/// One registered engine: the stored definition (with `settings` and `queueable` defaults applied) and its
/// availability answer.
#[derive(Clone, Debug)]
pub struct EngineEntry {
    pub def: Value,
    pub available: Availability,
}

/// What `registry.register(def)` answers.
#[derive(Clone, Debug, PartialEq)]
pub struct RegisterOutcome {
    pub ok: bool,
    pub id: Value,
    pub problems: Vec<String>,
}
impl RegisterOutcome {
    pub fn to_json(&self) -> Value {
        json!({"ok": self.ok, "id": self.id, "problems": self.problems})
    }
}

/// One row `registry.describe(t)` returns for the Engine select.
#[derive(Clone, Debug, PartialEq)]
pub struct DescribeRow {
    pub id: String,
    pub kind: String,
    /// `name` may be absent (JS `undefined` when both name and nameKey are empty/missing).
    pub name: Option<Value>,
    pub ok: bool,
    pub why: String,
    pub version: String,
    pub save_only: bool,
    pub settings: Value,
}
impl DescribeRow {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("id".into(), json!(self.id));
        m.insert("kind".into(), json!(self.kind));
        if let Some(n) = &self.name {
            m.insert("name".into(), n.clone());
        }
        m.insert("ok".into(), json!(self.ok));
        m.insert("why".into(), json!(self.why));
        m.insert("version".into(), json!(self.version));
        m.insert("saveOnly".into(), json!(self.save_only));
        m.insert("settings".into(), self.settings.clone());
        Value::Object(m)
    }
}

/// The render engine registry: an insertion-ordered map of engines per place (`web` or `studio`) with the two
/// built-ins wrapped first (`fast`, `pt`). `on_change` runs after every successful register/unregister.
pub struct Registry {
    pub where_: String,
    entries: Vec<(String, EngineEntry)>,
    on_change: Option<Box<dyn FnMut()>>,
}

impl Registry {
    pub fn set_on_change(&mut self, cb: Option<Box<dyn FnMut()>>) {
        self.on_change = cb;
    }
    fn changed(&mut self) {
        if let Some(cb) = self.on_change.as_mut() {
            cb();
        }
    }
    /// `register(def)`: validate, keep `builtin` reserved once a built-in holds the id, store
    /// `{settings: [], queueable: kind === 'render', ...def}`, then tell the listener.
    pub fn register(&mut self, def: &Value, fns: EngineFns, available: Availability) -> RegisterOutcome {
        let v = validate_engine(def, fns);
        let id = match def {
            Value::Object(m) => m.get("id").cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        };
        if !v.ok {
            return RegisterOutcome { ok: false, id, problems: v.problems };
        }
        let id_s = id.as_str().unwrap_or("").to_string();
        if BUILTIN.contains(&id_s.as_str()) && self.entries.iter().any(|(k, _)| k == &id_s) {
            return RegisterOutcome { ok: false, id, problems: vec!["builtin".to_string()] };
        }
        let mut stored = Map::new();
        stored.insert("settings".into(), json!([]));
        let kind = def.get("kind").and_then(|x| x.as_str()).unwrap_or("");
        stored.insert("queueable".into(), Value::Bool(kind == "render"));
        if let Some(m) = def.as_object() {
            for (k, val) in m {
                stored.insert(k.clone(), val.clone());
            }
        }
        let entry = EngineEntry { def: Value::Object(stored), available };
        if let Some(slot) = self.entries.iter_mut().find(|(k, _)| k == &id_s) {
            slot.1 = entry;
        } else {
            self.entries.push((id_s, entry));
        }
        self.changed();
        RegisterOutcome { ok: true, id, problems: Vec::new() }
    }
    /// `unregister(id)`: a built-in is never removed; a missing id answers false.
    pub fn unregister(&mut self, id: &str) -> bool {
        if BUILTIN.contains(&id) {
            return false;
        }
        let Some(pos) = self.entries.iter().position(|(k, _)| k == id) else { return false };
        self.entries.remove(pos);
        self.changed();
        true
    }
    pub fn get(&self, id: &str) -> Option<&EngineEntry> {
        self.entries.iter().find(|(k, _)| k == id).map(|(_, e)| e)
    }
    pub fn ids(&self) -> Vec<String> {
        self.entries.iter().map(|(k, _)| k.clone()).collect()
    }
    /// `resolve(settings)`: the engine the settings ask for, else the built-in its mode names.
    pub fn resolve(&self, settings: Option<&Value>) -> Option<&EngineEntry> {
        let id = engine_for(settings);
        if let Some(e) = self.get(&id) {
            return Some(e);
        }
        let fallback = if settings.and_then(|s| s.get("mode")).and_then(|v| v.as_str()) == Some("hq") { "pt" } else { "fast" };
        self.get(fallback)
    }
    fn rows(&self, t: Option<&dyn Fn(&str) -> String>, avail: &mut dyn FnMut(&EngineEntry) -> Availability) -> Vec<DescribeRow> {
        let mut rows: Vec<DescribeRow> = Vec::new();
        for (id, e) in &self.entries {
            let a = avail(e);
            let where_list: Vec<&str> =
                e.def.get("where").and_then(|w| w.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
            let here = where_list.contains(&self.where_.as_str());
            let kind = e.def.get("kind").and_then(|x| x.as_str()).unwrap_or("").to_string();
            let save_only = !here && (kind == "render" || kind == "link" || kind == "open") && where_list.contains(&"studio");
            let ok = if here { a.ok } else { save_only };
            let why = if here {
                if a.ok {
                    String::new()
                } else if a.why.is_empty() {
                    "unknown".to_string()
                } else {
                    a.why.clone()
                }
            } else if save_only {
                "save_only".to_string()
            } else {
                "studio_only".to_string()
            };
            let name = if let Some(tf) = t
                && let Some(Value::String(nk)) = e.def.get("nameKey")
                && !nk.is_empty()
            {
                Some(Value::String(tf(nk)))
            } else if js_truthy(e.def.get("name")) {
                e.def.get("name").cloned()
            } else {
                e.def.get("nameKey").cloned()
            };
            rows.push(DescribeRow {
                id: id.clone(),
                kind,
                name,
                ok,
                why,
                version: a.version,
                save_only,
                settings: e.def.get("settings").cloned().unwrap_or_else(|| json!([])),
            });
        }
        // built-ins first, then the rest in registration order (stable)
        rows.sort_by_key(|r| if BUILTIN.contains(&r.id.as_str()) { 0u8 } else { 1u8 });
        rows
    }
    /// `describe(t)`: the Engine select rows using each engine's stored availability answer.
    pub fn describe(&self, t: Option<&dyn Fn(&str) -> String>) -> Vec<DescribeRow> {
        let mut avail = |e: &EngineEntry| e.available.clone();
        self.rows(t, &mut avail)
    }
    /// `describe(t)` with the availability answers asked for at call time (the async callbacks' Rust side).
    pub fn describe_with(
        &self,
        t: Option<&dyn Fn(&str) -> String>,
        avail: &mut dyn FnMut(&EngineEntry) -> Availability,
    ) -> Vec<DescribeRow> {
        self.rows(t, avail)
    }
}

/// `createRegistry({where})`: a fresh registry at `where` with the two built-ins wrapped first.
pub fn create_registry(where_: &str) -> Registry {
    let mut reg = Registry { where_: where_.to_string(), entries: Vec::new(), on_change: None };
    let builtins = [("fast", "render.engine.fast", false), ("pt", "render.engine.pt", true)];
    for (id, name_key, queueable) in builtins {
        let def = json!({
            "id": id,
            "nameKey": name_key,
            "kind": "internal",
            "where": ["web", "studio"],
            "settings": [],
            "queueable": queueable,
        });
        reg.entries.push((id.to_string(), EngineEntry { def, available: Availability::ok() }));
    }
    reg
}

/// Web Storage as `defaultEngine` / `saveDefaultEngine` read it (`localStorage` or a stand-in). Storage failures
/// are the caller's concern; an unavailable storage is `None`.
pub trait EngineStorage {
    fn get_item(&self, key: &str) -> Option<String>;
    fn set_item(&mut self, key: &str, value: &str);
}

/// `defaultEngine(storage)`: the person's default engine id, or "" when none or storage is unavailable.
pub fn default_engine(storage: Option<&dyn EngineStorage>) -> String {
    let Some(s) = storage else { return String::new() };
    match s.get_item(ENGINE_KEY) {
        Some(v) => clean_engine_id(Some(&Value::String(v))),
        None => String::new(),
    }
}

/// `saveDefaultEngine(storage, id)`: store a valid engine id; an invalid id or missing storage changes nothing.
pub fn save_default_engine(storage: Option<&mut dyn EngineStorage>, id: &str) {
    let Some(s) = storage else { return };
    if clean_engine_id(Some(&Value::String(id.to_string()))).is_empty() {
        return;
    }
    s.set_item(ENGINE_KEY, id);
}
