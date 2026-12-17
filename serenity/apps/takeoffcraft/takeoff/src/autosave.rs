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

pub const SPLIT_AT: f64 = 64.0 * 1048576.0;
pub const PART_BYTES: f64 = 48.0 * 1048576.0;

/// `splitData(data, size, splitAt, partBytes)`: None when the record stays whole; else `{ marker, parts }` (only the
/// journal shapes: an object with a `chunks` or `set` array).
pub fn split_data(data: &Value, size: f64, split_at: f64, part_bytes: f64) -> Option<Value> {
    if !(size > split_at) {
        return None;
    }
    let o = data.as_object()?;
    let field = if o.get("chunks").is_some_and(Value::is_array) {
        "chunks"
    } else if o.get("set").is_some_and(Value::is_array) {
        "set"
    } else {
        return None;
    };
    let list = o.get(field)?.as_array()?;
    let mut parts: Vec<Value> = Vec::new();
    let mut cur: Vec<Value> = Vec::new();
    let mut bytes = 0.0;
    for e in list {
        let b = if let Some(a) = e.as_array()
            && a.len() >= 2
            && let Some(st) = a[1].as_str()
        {
            st.encode_utf16().count() as f64 * 2.0
        } else {
            size_of(e)
        };
        if !cur.is_empty() && bytes + b > part_bytes {
            parts.push(Value::Array(std::mem::take(&mut cur)));
            bytes = 0.0;
        }
        cur.push(e.clone());
        bytes += b;
    }
    parts.push(Value::Array(cur));
    if parts.len() < 2 {
        return None;
    }
    let mut marker = o.clone();
    marker.remove(field);
    marker.insert("__parts".into(), json!(parts.len()));
    marker.insert("__field".into(), json!(field));
    Some(json!({"marker": marker, "parts": parts}))
}

/// `publicRec(r)`: the index record as the recovery list shows it (journal keys lose the `~j` suffix on the app).
pub fn public_rec(r: &Value) -> Value {
    let get = |k: &str| r.get(k).cloned().unwrap_or(Value::Null);
    let journal = r.get("journal").is_some_and(|v| crate::jv::truthy(Some(v)));
    let mut app = crate::jv::str(r.get("app")).unwrap_or("").to_string();
    if journal && let Some(stripped) = app.strip_suffix("~j") {
        app = stripped.to_string();
    }
    let meta = r.get("meta").cloned().unwrap_or(Value::Null);
    json!({
        "key": get("key"), "app": app, "session": get("session"), "doc": get("doc"), "name": get("name"),
        "savedAt": get("savedAt"), "size": get("size"), "meta": meta, "format": get("format"),
    })
}

/// `orphans()`'s pure part: records from dead sessions, newest first; keep those under `keepDays` and within
/// `keepPerApp` (a dropped copy is not offered), returning `(keep, drop)`.
pub fn orphans(records: &[Value], live: &[String], now: f64, keep_days: f64, keep_per_app: usize) -> (Vec<Value>, Vec<Value>) {
    let mut dead: Vec<&Value> = records
        .iter()
        .filter(|r| {
            let s = r.get("session").and_then(Value::as_str).unwrap_or("");
            !live.iter().any(|l| l == s)
        })
        .collect();
    dead.sort_by(|a, b| {
        let sa = a.get("savedAt").and_then(Value::as_f64).unwrap_or(0.0);
        let sb = b.get("savedAt").and_then(Value::as_f64).unwrap_or(0.0);
        sb.partial_cmp(&sa).unwrap_or(std::cmp::Ordering::Equal)
    });
    let max_age = keep_days * 86400000.0;
    let (mut keep, mut drop) = (Vec::new(), Vec::new());
    for r in dead {
        let saved = r.get("savedAt").and_then(Value::as_f64).unwrap_or(0.0);
        if now - saved > max_age || keep.len() >= keep_per_app {
            drop.push(r.clone());
        } else {
            keep.push(r.clone());
        }
    }
    (keep, drop)
}

/// `memoryStore()`: the in-memory adapter (tests, or a page without IndexedDB). The IndexedDB adapter is the host's.
#[derive(Default)]
pub struct MemoryStore {
    index: std::collections::BTreeMap<String, Value>,
    data: std::collections::BTreeMap<String, Value>,
    beats: std::collections::BTreeMap<String, Value>,
}

impl MemoryStore {
    pub fn put_index(&mut self, rec: Value) {
        if let Some(k) = rec.get("key").and_then(Value::as_str).map(str::to_string) {
            self.index.insert(k, rec);
        }
    }
    pub fn put_data(&mut self, key: &str, data: Value) {
        self.data.insert(key.to_string(), data);
    }
    pub fn get_data(&mut self, key: &str) -> Option<Value> {
        self.data.get(key).cloned()
    }
    pub fn del(&mut self, key: &str) {
        self.index.remove(key);
        self.data.remove(key);
    }
    /// The index records of one app, as the JS adapter's `index(app)` copies them.
    pub fn index(&self, app: &str) -> Vec<Value> {
        self.index.values().filter(|r| r.get("app").and_then(Value::as_str) == Some(app)).cloned().collect()
    }
    pub fn put_beat(&mut self, app: &str, session: &str, t: f64) {
        self.beats.insert(format!("{app}:{session}"), json!({"app": app, "session": session, "beat": t}));
    }
    pub fn beats(&self, app: &str) -> Vec<Value> {
        self.beats.values().filter(|b| b.get("app").and_then(Value::as_str) == Some(app)).cloned().collect()
    }
    pub fn del_beat(&mut self, app: &str, session: &str) {
        self.beats.remove(&format!("{app}:{session}"));
    }
}

/// `liveSessions`'s heartbeat branch: this session plus every beat fresher than `stale` (when Web Locks are absent).
pub fn live_sessions(beats: &[Value], now: f64, stale: f64, session: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![session.to_string()];
    for b in beats {
        let t = b.get("beat").and_then(Value::as_f64).unwrap_or(f64::NEG_INFINITY);
        if now - t < stale
            && let Some(s) = b.get("session").and_then(Value::as_str)
            && !out.iter().any(|x| x == s)
        {
            out.push(s.to_string());
        }
    }
    out
}

/// `changed()`/`retime()`'s wait before the next write: `max(0, min(delay, firstDirty + maxWait - now))`.
pub fn save_wait(now: f64, first_dirty: Option<f64>, delay: f64, max_wait: f64) -> f64 {
    let fd = first_dirty.unwrap_or(now);
    (delay.min(fd + max_wait - now)).max(0.0)
}

/// The pure timing state of one `AutosaveDoc`: whether it is dirty, the revision a write captured, when the first
/// unsaved change came and the last save; the host's timer/keyboard/store callbacks drive it.
#[derive(Clone, Debug, Default)]
pub struct DocState {
    pub dirty: bool,
    pub rev: u64,
    pub first_dirty: Option<f64>,
    pub saved_at: Option<f64>,
    pub generation: u64,
    pub closed: bool,
}

impl DocState {
    /// `changed()`: a new revision; the first unsaved change's time is kept. A closed doc stays closed.
    pub fn changed(&mut self, now: f64) -> bool {
        if self.closed {
            return false;
        }
        self.dirty = true;
        self.rev += 1;
        if self.first_dirty.is_none() {
            self.first_dirty = Some(now);
        }
        true
    }

    /// The wait the owner should schedule for this doc (`retime()`/`changed()`).
    pub fn wait(&self, now: f64, delay: f64, max_wait: f64) -> f64 {
        save_wait(now, self.first_dirty, delay, max_wait)
    }

    /// A write of revision `rev` finished at `now`: clean only when no newer change has come since.
    pub fn saved(&mut self, rev: u64, now: f64) {
        self.saved_at = Some(now);
        if rev == self.rev {
            self.dirty = false;
            self.first_dirty = None;
        }
    }

    /// `clean()`: the document matches a file again; a new generation invalidates writes in flight.
    pub fn clean(&mut self) -> u64 {
        self.dirty = false;
        self.first_dirty = None;
        self.saved_at = None;
        self.generation += 1;
        self.generation
    }
}

/// `applySetting()`'s pure part: the global settings' interval replaces the current delay/maxWait when valid; returns
/// `(delay, maxWait, changed)`.
pub fn apply_interval(delay: f64, max_wait: f64, setting: Option<&Value>) -> (f64, f64, bool) {
    if let Some(v) = setting {
        let d = v.get("delay").and_then(Value::as_f64).unwrap_or(DELAY);
        let m = v.get("maxWait").and_then(Value::as_f64).unwrap_or(MAX_WAIT);
        let changed = d != delay || m != max_wait;
        (d, m, changed)
    } else {
        (DELAY, MAX_WAIT, delay != DELAY || max_wait != MAX_WAIT)
    }
}
