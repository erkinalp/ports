//! `app-autosave.js` (0.14 shared): the interval settings, the record key and the rough payload size. The IndexedDB
//! stores, Web Locks and the page's timer are the host's.

use serde_json::{Value, json};

pub const FORMAT: i64 = 1;
pub const DB_NAME: &str = "cadcraft-autosave";
pub const DB_VERSION: i64 = 1;
pub const DELAY: f64 = 2000.0;
pub const MAX_WAIT: f64 = 30000.0;
pub const KEEP_DAYS: f64 = 30.0;
pub const KEEP_PER_APP: f64 = 20.0;
pub const BEAT: f64 = 15000.0;
pub const STALE: f64 = 45000.0;
pub const INTERVAL_KEY: &str = "cc-settings-global";
pub const INTERVAL_MIN: f64 = 1.0;
pub const INTERVAL_MAX: f64 = 600.0;

fn round_js(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `clampSeconds(n, fallback)`: whole seconds 1..600, or the fallback for a non-number.
pub fn clamp_seconds(n: f64, fallback: f64) -> f64 {
    let v = round_js(n);
    if !v.is_finite() {
        return fallback;
    }
    v.min(INTERVAL_MAX).max(INTERVAL_MIN)
}

/// `readInterval(storage)`: the global settings object's `asDelay`/`asMax` (whole seconds) → `{delay,maxWait}` ms, or null.
pub fn read_interval(global: Option<&Value>) -> Option<Value> {
    let g = global?.as_object()?;
    let num = |k: &str| g.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
    if num("asDelay").is_none() && num("asMax").is_none() {
        return None;
    }
    let delay = num("asDelay").map_or(DELAY / 1000.0, |n| clamp_seconds(n, DELAY / 1000.0));
    let max_wait = delay.max(num("asMax").map_or(MAX_WAIT / 1000.0, |n| clamp_seconds(n, MAX_WAIT / 1000.0)));
    Some(json!({"delay": delay * 1000.0, "maxWait": max_wait * 1000.0}))
}

/// `recKey(app, session, doc)`.
pub fn rec_key(app: &str, session: &str, doc: &str) -> String {
    format!("{app}:{session}:{doc}")
}

/// `newId()`: the browser's random UUID when present, else 32 hex digits from 16 random bytes.
pub fn new_id_from(uuid: Option<&str>, bytes: &[u8; 16]) -> String {
    if let Some(u) = uuid {
        return u.to_string();
    }
    bytes.iter().map(|x| format!("{x:02x}")).collect()
}

/// `sizeOf(data)`: bytes a payload roughly takes (strings as UTF-16, other JSON as twice its text, null 0).
pub fn size_of(data: &Value) -> f64 {
    match data {
        Value::Null => 0.0,
        Value::String(s) => s.encode_utf16().count() as f64 * 2.0,
        Value::Array(a) if a.len() <= 4 && a.iter().all(|x| x.as_f64().is_some()) => a.len() as f64,
        other => serde_json::to_string(other).map_or(0.0, |s| s.len() as f64 * 2.0),
    }
}
