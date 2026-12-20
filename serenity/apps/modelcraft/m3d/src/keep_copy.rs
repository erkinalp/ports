//! `render/keep-copy.js` (0.14 MW.362) — "Keep the copy up to date": WHEN, SECS_MIN/SECS_MAX/SECS_DEFAULT and
//! cleanKeep (the setting as the model file keeps it). The keeper scheduler (createKeeper with timers/writer) is the
//! page/workflow half and stays deferred.

use serde_json::{Map, Value, json};

pub const WHEN: [&str; 2] = ["save", "pause"];
pub const SECS_MIN: f64 = 5.0;
pub const SECS_MAX: f64 = 600.0;
pub const SECS_DEFAULT: f64 = 20.0;

fn num_coerce(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::String(s)) => crate::js::str_num(s),
        Some(Value::Null) | None => 0.0,
        Some(_) => f64::NAN,
    }
}

/// `cleanKeep(v)`: None, or {file (name, no path), format 'usd' | 'glb', when, secs}.
pub fn clean_keep(v: Option<&Value>) -> Option<Value> {
    let o = match v {
        Some(v) if v.is_object() => v,
        _ => return None,
    };
    let file: String = match o.get("file") {
        Some(Value::String(s)) => s.chars().filter(|c| *c != '\\' && *c != '/' && !(*c <= '\u{1f}')).take(200).collect(),
        _ => String::new(),
    };
    if file.is_empty() {
        return None;
    }
    let secs = num_coerce(o.get("secs"));
    let secs = if secs.is_finite() { crate::js::round(secs).clamp(SECS_MIN, SECS_MAX) } else { SECS_DEFAULT };
    let format = if o.get("format").and_then(|x| x.as_str()) == Some("usd") { "usd" } else { "glb" };
    let when = match o.get("when").and_then(|x| x.as_str()) {
        Some(w) if WHEN.contains(&w) => w,
        _ => "save",
    };
    let mut m = Map::new();
    m.insert("file".into(), Value::String(file));
    m.insert("format".into(), Value::String(format.into()));
    m.insert("when".into(), Value::String(when.into()));
    m.insert("secs".into(), json!(secs));
    Some(Value::Object(m))
}
