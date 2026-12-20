//! `render/engines.js` (0.8 RE.1) — the render engine interface's DOM-free helpers: BUILTIN, ENGINE_KINDS, WHERES,
//! FIELD_TYPES, ENGINE_KEY, GPL_PROGRAMS, isGplEngine, cleanEngineId, engineFor and modeFor. (The registry object,
//! cleanEngineOpts/validateEngine against engine definitions and defaultEngine(storage) are the page/registry half.)

use serde_json::Value;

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
