//! `app-autosave.js` (0.14 shared): the interval settings, the record key and the rough payload size. The IndexedDB
//! stores, Web Locks and the page's timer are the host's.

use serde_json::{Value, json};

use crate::jv;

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

/// An autosave storage adapter (`app-autosave.js`, "storage adapters"): the index records, the data payloads by key
/// and the session heartbeats. The JS adapter's methods return promises; this port's are synchronous (the desktop's
/// folder driver and the web's IndexedDB driver run off the UI's schedule). `MemoryStore` is the in-memory one.
pub trait Store {
    fn put_index(&mut self, rec: Value);
    fn put_data(&mut self, key: &str, data: Value);
    fn get_data(&mut self, key: &str) -> Option<Value>;
    fn del(&mut self, key: &str);
    fn index(&self, app: &str) -> Vec<Value>;
    fn put_beat(&mut self, app: &str, session: &str, t: f64);
    fn beats(&self, app: &str) -> Vec<Value>;
    fn del_beat(&mut self, app: &str, session: &str);
}

/// `memoryStore()`: the in-memory adapter (tests, or a page without IndexedDB). The IndexedDB adapter is the host's.
#[derive(Default)]
pub struct MemoryStore {
    index: std::collections::BTreeMap<String, Value>,
    data: std::collections::BTreeMap<String, Value>,
    beats: std::collections::BTreeMap<String, Value>,
}

/// One request to a key-value driver (the desktop's folder, the browser's storage).
pub enum KvOp {
    Put(String, Vec<u8>),
    Get(String),
    Delete(String),
    /// every key, one per line
    List,
}

/// The driver: answers one [`KvOp`] (an error is a message; "quota" in it = the storage is full), as `cc-recovery`'s
/// service does for CadCraft's copies.
pub type Kv = Box<dyn FnMut(KvOp) -> Result<Option<Vec<u8>>, String>>;

/// An autosave [`Store`] over a key-value driver: index records under `index/<key>`, data under `data/<key>`, the
/// session heartbeats under `beat/<app>:<session>` (each a JSON string). The host adapts its existing key-value store
/// (a locked folder on the desktop, browser storage on the web) to [`KvOp`].
pub struct KvStore {
    pub kv: std::cell::RefCell<Kv>,
}

impl KvStore {
    pub fn new(kv: Kv) -> Self {
        KvStore { kv: std::cell::RefCell::new(kv) }
    }
    fn call(&self, op: KvOp) -> Result<Option<Vec<u8>>, String> {
        (self.kv.borrow_mut())(op)
    }
    fn get(&self, key: &str) -> Option<Vec<u8>> {
        self.call(KvOp::Get(key.to_string())).ok().flatten()
    }
    fn list(&self, prefix: &str) -> Vec<String> {
        let mut keys: Vec<String> = self
            .call(KvOp::List)
            .ok()
            .flatten()
            .map(|b| String::from_utf8_lossy(&b).split('\n').filter(|k| k.starts_with(prefix)).map(str::to_string).collect::<Vec<String>>())
            .unwrap_or_default();
        keys.sort();
        keys
    }
}

impl Store for KvStore {
    fn put_index(&mut self, rec: Value) {
        let Some(key) = rec.get("key").and_then(Value::as_str).map(str::to_string) else { return };
        let _ = self.call(KvOp::Put(format!("index/{key}"), rec.to_string().into_bytes()));
    }
    fn put_data(&mut self, key: &str, data: Value) {
        let _ = self.call(KvOp::Put(format!("data/{key}"), data.to_string().into_bytes()));
    }
    fn get_data(&mut self, key: &str) -> Option<Value> {
        let bytes = self.get(&format!("data/{key}"))?;
        serde_json::from_slice(&bytes).ok()
    }
    fn del(&mut self, key: &str) {
        let _ = self.call(KvOp::Delete(format!("index/{key}")));
        let _ = self.call(KvOp::Delete(format!("data/{key}")));
    }
    fn index(&self, app: &str) -> Vec<Value> {
        self.list("index/")
            .into_iter()
            .filter_map(|k| self.get(&k))
            .filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(|r| r.get("app").and_then(Value::as_str) == Some(app))
            .collect()
    }
    fn put_beat(&mut self, app: &str, session: &str, t: f64) {
        let v = json!({"app": app, "session": session, "beat": t});
        let _ = self.call(KvOp::Put(format!("beat/{app}:{session}"), v.to_string().into_bytes()));
    }
    fn beats(&self, app: &str) -> Vec<Value> {
        self.list("beat/")
            .into_iter()
            .filter_map(|k| self.get(&k))
            .filter_map(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(|b| b.get("app").and_then(Value::as_str) == Some(app))
            .collect()
    }
    fn del_beat(&mut self, app: &str, session: &str) {
        let _ = self.call(KvOp::Delete(format!("beat/{app}:{session}")));
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod folder {
    use super::{Kv, KvOp};
    use std::path::{Path, PathBuf};

    /// The file name of a key: its bytes as hex, so any key is a safe name.
    fn hex_of(key: &str) -> String {
        key.bytes().map(|b| format!("{b:02x}")).collect()
    }

    /// The key of a file name (None when the name is not a key's hex).
    fn key_of(file: &str) -> Option<String> {
        if file.len() % 2 != 0 {
            return None;
        }
        let b = file.as_bytes();
        let mut bytes: Vec<u8> = Vec::new();
        let mut i = 0;
        while i < b.len() {
            let hi = (b[i] as char).to_digit(16)?;
            let lo = (b[i + 1] as char).to_digit(16)?;
            bytes.push(u8::try_from(hi * 16 + lo).ok()?);
            i += 2;
        }
        String::from_utf8(bytes).ok()
    }

    /// A folder-backed key-value driver for [`super::KvStore`] (the desktop): one file per key under `root`, its name
    /// the key's hex. The keys `KvStore` uses are `index/<key>`, `data/<key>` and `beat/<app>:<session>`.
    pub fn folder_kv(root: &Path) -> Kv {
        let root: PathBuf = root.to_path_buf();
        Box::new(move |op| match op {
            KvOp::Put(k, v) => {
                std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
                std::fs::write(root.join(hex_of(&k)), v).map_err(|e| e.to_string())?;
                Ok(None)
            }
            KvOp::Get(k) => match std::fs::read(root.join(hex_of(&k))) {
                Ok(b) => Ok(Some(b)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.to_string()),
            },
            KvOp::Delete(k) => {
                match std::fs::remove_file(root.join(hex_of(&k))) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e.to_string()),
                }
                Ok(None)
            }
            KvOp::List => {
                let mut keys: Vec<String> = Vec::new();
                match std::fs::read_dir(&root) {
                    Ok(rd) => {
                        for e in rd.flatten() {
                            let name = e.file_name().to_string_lossy().to_string();
                            if let Some(k) = key_of(&name) {
                                keys.push(k);
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e.to_string()),
                }
                Ok(Some(keys.join("\n").into_bytes()))
            }
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use folder::folder_kv;

/// `putBig(store, key, data, size)`: the whole payload, or its parts then the marker (a record with a marker always
/// has its parts). Returns the number of parts (0 = whole).
pub fn put_big(store: &mut dyn Store, key: &str, data: &Value, size: f64) -> usize {
    put_big_with(store, key, data, size, SPLIT_AT, PART_BYTES)
}

/// `putBig` with its split thresholds given (tests).
pub fn put_big_with(store: &mut dyn Store, key: &str, data: &Value, size: f64, split_at: f64, part_bytes: f64) -> usize {
    let Some(sp) = split_data(data, size, split_at, part_bytes) else {
        store.put_data(key, data.clone());
        return 0;
    };
    let parts = sp.get("parts").and_then(Value::as_array).cloned().unwrap_or_default();
    for (i, part) in parts.iter().enumerate() {
        store.put_data(&part_key(key, i), part.clone());
    }
    if let Some(marker) = sp.get("marker") {
        store.put_data(key, marker.clone());
    }
    parts.len()
}

/// `getBig(store, key)`: a payload written whole or in parts (None = gone or a missing part), markers stripped.
pub fn get_big(store: &mut dyn Store, key: &str) -> Option<Value> {
    let d = store.get_data(key)?;
    let Some(o) = d.as_object() else { return Some(d) };
    let Some(n) = o.get("__parts").and_then(Value::as_f64).filter(|n| *n != 0.0) else { return Some(d) };
    let field = o.get("__field").map_or_else(|| "undefined".to_string(), |f| jv::to_string(Some(f)));
    if !(n.is_finite() && n >= 0.0 && n.fract() == 0.0 && n <= 9_007_199_254_740_991.0) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let count = n as usize;
    let mut all: Vec<Value> = Vec::new();
    for i in 0..count {
        let part = store.get_data(&part_key(key, i))?;
        let Some(arr) = part.as_array() else { return None };
        all.extend(arr.iter().cloned());
    }
    let mut out = o.clone();
    out.insert(field, Value::Array(all));
    out.remove("__parts");
    out.remove("__field");
    Some(Value::Object(out))
}

/// `delBig(store, key, n)`: its parts (n of them) then the key itself.
pub fn del_big(store: &mut dyn Store, key: &str, n: usize) {
    for i in 0..n {
        store.del(&part_key(key, i));
    }
    store.del(key);
}

/// `delRecordData(store, r)`: a journal record's data — every segment (with the two extra for a change written just
/// before a crash, split when bigSegs says so) and the base (split when parts says so).
pub fn del_record_data(store: &mut dyn Store, r: &Value) {
    let big = r.get("bigSegs").and_then(Value::as_object);
    let segs = count_of(r.get("segs")).saturating_add(2);
    for i in 0..segs {
        let n = big.and_then(|b| b.get(&i.to_string())).map_or(0, |v| count_of(Some(v)));
        del_big(store, &seg_key(r, i), n);
    }
    del_big(store, &data_key(r), count_of(r.get("parts")));
}

/// `delRecord(store, r)`: the index entry first (a copy is gone the moment it is not listed), then a journal's data.
pub fn del_record(store: &mut dyn Store, r: &Value) {
    if let Some(k) = jv::str(r.get("key")) {
        store.del(k);
    }
    if r.get("journal").is_some_and(|v| jv::truthy(Some(v))) {
        del_record_data(store, r);
    }
}

/// `writeJournal`: one journal write through the store — a new base when there is none, the epoch differs, the deltas
/// reached JOURNAL_MAX_SEGS or passed max(JOURNAL_MIN, half the base); else the delta since the last write. The old
/// base's data goes once a new base is indexed, and the chunks are committed only after the index moved. `generation`
/// names a new base (the caller's newId, 8 chars). Returns `{ size, savedAt }`, or None when there was nothing to
/// write.
pub fn write_journal(
    store: &mut dyn Store,
    journal: &mut crate::journal::ChunkJournal,
    app: &str,
    session: &str,
    id: &str,
    name: &str,
    meta: &Value,
    base: &mut Option<Value>,
    rec: &mut Option<Value>,
    now: f64,
    generation: &str,
) -> Option<Value> {
    enum Snap {
        None,
        Base(crate::journal::BaseOut),
        Delta(crate::journal::DeltaOut),
    }
    let epoch_of = |j: &crate::journal::ChunkJournal| j.epoch();
    let mut full = journal_full(base.as_ref(), Some(&epoch_of(journal)));
    let mut snap = if full {
        Snap::Base(journal.base())
    } else {
        match journal.delta() {
            Some(d) => Snap::Delta(d),
            None => Snap::None,
        }
    };
    // the journal's epoch after taking the changes: another document (or baseline) means a base instead of that delta
    if !full && journal_epoch_changed(base.as_ref(), Some(&epoch_of(journal))) {
        full = true;
        snap = Snap::Base(journal.base());
    }
    let epoch = epoch_of(journal);
    match snap {
        Snap::None => None,
        Snap::Base(b) => {
            let size = b.size;
            let mut next = journal_base_record(app, session, id, name, now, size, meta.clone(), generation);
            let np = put_big(store, &data_key(&next), &b.data, size);
            if np > 0
                && let Some(o) = next.as_object_mut()
            {
                o.insert("parts".into(), json!(np as f64));
            }
            store.put_index(next.clone());
            let old = rec.replace(next);
            *base = Some(journal_base_written(&epoch, size));
            if let Some(old) = old {
                del_record_data(store, &old);
            }
            journal.commit_base(&b);
            Some(json!({ "size": size, "savedAt": now }))
        }
        Snap::Delta(d) => {
            let size = d.size;
            let old = rec.clone()?;
            let segs = count_of(old.get("segs"));
            let segk = seg_key(&old, segs);
            let np = put_big(store, &segk, &d.data, size);
            let next = journal_delta_record(&old, name, now, size, meta.clone(), (np > 0).then(|| json!(np as f64)).as_ref());
            store.put_index(next.clone());
            *rec = Some(next);
            let b = base.as_ref()?;
            *base = Some(journal_delta_written(b, size));
            journal.commit_delta(&d);
            Some(json!({ "size": size, "savedAt": now }))
        }
    }
}

/// The takeoff's autosave document (`takeoffcraft.js`: `autosave.doc({ id: 'takeoff', name, journal })` with its model
/// change hook): the timing state, the journal, the meta beside the copy, the recovery record and the base state, and
/// the writes through a [`Store`]. The timers, the recovery dialog and the model change hook are the host's: `changed`
/// says how long to wait, `save` writes now, `clean`/`close` drop the copy.
pub struct TakeoffDoc {
    pub app: String,
    pub session: String,
    pub id: String,
    pub state: DocState,
    pub journal: crate::journal::ChunkJournal,
    pub meta: Option<Value>,
    pub base: Option<Value>,
    pub rec: Option<Value>,
}

impl TakeoffDoc {
    pub fn new(app: &str, session: &str, id: &str, name: &str, journal: crate::journal::ChunkJournal, meta: Option<Value>) -> Self {
        let mut state = DocState::default();
        state.rename(name);
        TakeoffDoc { app: app.to_string(), session: session.to_string(), id: id.to_string(), state, journal, meta, base: None, rec: None }
    }

    /// The model changed: a new revision and the wait to schedule (None for a closed doc).
    pub fn changed(&mut self, now: f64, delay: f64, max_wait: f64) -> Option<f64> {
        self.state.changed(now).then(|| self.state.wait(now, delay, max_wait))
    }

    /// `save()`: write the copy now (if changed) — the journal write, then the timing state marked saved for the
    /// revision that was current. None when nothing was written.
    pub fn save(&mut self, store: &mut dyn Store, now: f64, generation: &str) -> Option<Value> {
        if self.state.closed || !self.state.dirty {
            return None;
        }
        let rev = self.state.rev;
        let meta = self.meta.clone().unwrap_or(Value::Null);
        let name = self.state.name.clone();
        let w = write_journal(
            store,
            &mut self.journal,
            &self.app,
            &self.session,
            &self.id,
            &name,
            &meta,
            &mut self.base,
            &mut self.rec,
            now,
            generation,
        )?;
        self.state.saved(rev, now);
        Some(w)
    }

    /// `rename(name)`: the copy's name follows the document.
    pub fn rename(&mut self, name: &str) {
        self.state.rename(name);
    }

    /// `clean()`: the document matches a file again — the copy goes (its record and data), the timing state is clean
    /// and a new generation invalidates writes in flight.
    pub fn clean(&mut self, store: &mut dyn Store) -> u64 {
        let g = self.state.clean();
        if let Some(r) = self.rec.take() {
            del_record(store, &r);
        }
        self.base = None;
        g
    }

    /// `close()`: closed or discarded on purpose — clean, then closed (no more changes).
    pub fn close(&mut self, store: &mut dyn Store) -> u64 {
        let g = self.clean(store);
        self.state.closed = true;
        g
    }
}

impl Store for MemoryStore {
    fn put_index(&mut self, rec: Value) {
        MemoryStore::put_index(self, rec);
    }
    fn put_data(&mut self, key: &str, data: Value) {
        MemoryStore::put_data(self, key, data);
    }
    fn get_data(&mut self, key: &str) -> Option<Value> {
        MemoryStore::get_data(self, key)
    }
    fn del(&mut self, key: &str) {
        MemoryStore::del(self, key);
    }
    fn index(&self, app: &str) -> Vec<Value> {
        MemoryStore::index(self, app)
    }
    fn put_beat(&mut self, app: &str, session: &str, t: f64) {
        MemoryStore::put_beat(self, app, session, t);
    }
    fn beats(&self, app: &str) -> Vec<Value> {
        MemoryStore::beats(self, app)
    }
    fn del_beat(&mut self, app: &str, session: &str) {
        MemoryStore::del_beat(self, app, session);
    }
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

    /// `records()`: the copies of an app, plain ones and journals (the journal's records carry the app `<app>~j`).
    pub fn records(&self, app: &str) -> Vec<Value> {
        let mut out = self.index(app);
        out.extend(self.index(&format!("{app}~j")));
        out
    }

    /// `load(rec)`: one copy with its data (None when it is gone — another tab recovered or discarded it): the index
    /// record as `publicRec` shows it plus `data`, and a journal's `segments` (oldest first, ending at the last whole
    /// state before a missing change).
    pub fn load_record(&self, app: &str, key: &str) -> Option<Value> {
        let idx = self.records(app).into_iter().find(|r| jv::str(r.get("key")) == Some(key))?;
        let journal = idx.get("journal").is_some_and(|v| jv::truthy(Some(v)));
        let dk = data_key(&idx);
        let data = if journal { self.get_big(&dk)? } else { self.data.get(&dk)?.clone() };
        let mut out = public_rec(&idx);
        let Some(o) = out.as_object_mut() else { return None };
        o.insert("data".into(), data);
        if journal {
            let mut segs: Vec<Value> = Vec::new();
            let n = count_of(idx.get("segs"));
            for i in 0..n {
                let Some(seg) = self.get_big(&seg_key(&idx, i)) else { break };
                segs.push(seg);
            }
            o.insert("segments".into(), Value::Array(segs));
        }
        Some(out)
    }

    /// `discard(rec)`: remove a copy (recovered, or discarded by the person).
    pub fn discard(&mut self, app: &str, key: &str) {
        match self.records(app).into_iter().find(|r| jv::str(r.get("key")) == Some(key)) {
            Some(idx) => self.del_record(&idx),
            None => self.del(key),
        }
    }

    /// `putBig(store, key, data, size)`: write a payload, split into parts when it is big. → the number of parts
    /// (0 = written whole).
    pub fn put_big(&mut self, key: &str, data: &Value, size: f64) -> usize {
        self.put_big_with(key, data, size, SPLIT_AT, PART_BYTES)
    }
    /// `putBig` with its split thresholds given (tests).
    pub fn put_big_with(&mut self, key: &str, data: &Value, size: f64, split_at: f64, part_bytes: f64) -> usize {
        let Some(sp) = split_data(data, size, split_at, part_bytes) else {
            self.put_data(key, data.clone());
            return 0;
        };
        let parts = sp.get("parts").and_then(Value::as_array).cloned().unwrap_or_default();
        for (i, part) in parts.iter().enumerate() {
            self.put_data(&part_key(key, i), part.clone());
        }
        if let Some(marker) = sp.get("marker") {
            self.put_data(key, marker.clone()); // the marker last: a record with a marker always has its parts
        }
        parts.len()
    }
    /// `getBig(store, key)`: a payload written whole or in parts (None = gone or a missing part), markers stripped.
    pub fn get_big(&self, key: &str) -> Option<Value> {
        let d = self.data.get(key)?.clone();
        let Some(o) = d.as_object() else { return Some(d) };
        let Some(n) = o.get("__parts").and_then(Value::as_f64).filter(|n| *n != 0.0) else { return Some(d) };
        let field = o.get("__field").map_or_else(|| "undefined".to_string(), |f| jv::to_string(Some(f)));
        let n = if n.is_finite() && n >= 0.0 && n.fract() == 0.0 && n <= 9_007_199_254_740_991.0 {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let u = n as usize;
            u
        } else {
            return None;
        };
        let mut all: Vec<Value> = Vec::new();
        for i in 0..n {
            let part = self.data.get(&part_key(key, i))?;
            let Some(arr) = part.as_array() else { return None };
            all.extend(arr.iter().cloned());
        }
        let mut out = o.clone();
        out.insert(field, Value::Array(all));
        out.remove("__parts");
        out.remove("__field");
        Some(Value::Object(out))
    }
    /// `delBig(store, key, n)`: its parts (n of them) then the key itself.
    pub fn del_big(&mut self, key: &str, n: usize) {
        for i in 0..n {
            self.data.remove(&part_key(key, i));
        }
        self.del(key);
    }
    /// `delRecord(store, r)`: the index entry first (a copy is gone the moment it is not listed), then a journal's
    /// changes (its segments, with the two extra for a change written just before a crash) and its base.
    pub fn del_record(&mut self, r: &Value) {
        if let Some(k) = jv::str(r.get("key")) {
            self.del(k);
        }
        if !r.get("journal").is_some_and(|v| jv::truthy(Some(v))) {
            return;
        }
        let big = r.get("bigSegs").and_then(Value::as_object);
        let segs = count_of(r.get("segs")).saturating_add(2);
        for i in 0..segs {
            let n = big.and_then(|b| b.get(&i.to_string())).map_or(0, |v| count_of(Some(v)));
            self.del_big(&seg_key(r, i), n);
        }
        self.del_big(&data_key(r), count_of(r.get("parts")));
    }
}

/// A whole count in a record (`segs`, `parts`, `bigSegs`): 0 for anything else.
fn count_of(v: Option<&Value>) -> usize {
    let x = jv::num(v).unwrap_or(0.0);
    if x.is_finite() && x > 0.0 && x.fract() == 0.0 && x <= 9_007_199_254_740_991.0 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let u = x as usize;
        u
    } else {
        0
    }
}

/// `dataKey(r)`: where a record's data lives (a journal's base carries its generation).
pub fn data_key(r: &Value) -> String {
    let key = jv::str(r.get("key")).unwrap_or("").to_string();
    if r.get("journal").is_some_and(|v| jv::truthy(Some(v))) { format!("{key}@{}", jv::to_string(r.get("gen"))) } else { key }
}

/// `segKey(r, i)`: a journal change's key.
pub fn seg_key(r: &Value, i: usize) -> String {
    format!("{}#{i}", data_key(r))
}

/// `partKey(k, i)`: one part of a big payload.
pub fn part_key(key: &str, i: usize) -> String {
    format!("{key}~p{i}")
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
    /// the record's name (`rename`: the document's own name)
    pub name: String,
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

    /// `rename(name)`: the record's name follows the document.
    pub fn rename(&mut self, name: &str) {
        self.name = name.to_string();
    }

    /// `close()`: the document is closed or discarded on purpose — clean, then closed (a write started before the
    /// close must not bring the copy back, and a closed doc takes no more changes).
    pub fn close(&mut self) -> u64 {
        let g = self.clean();
        self.closed = true;
        g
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

/// The recovery dialog's state (`offer`/`recoverDialog` in `app-autosave.js`): the orphan copies offered, the Recover
/// and Discard actions and the outcome `{ recovered, discarded, kept }`. The dialog's widgets, the locale words and
/// loading a copy's data are the UI's.
#[derive(Clone, Debug, Default)]
pub struct Recovery {
    pub rows: Vec<Value>,
    pub recovered: usize,
    pub discarded: usize,
    pub closed: bool,
}

impl Recovery {
    /// The dialog for these copies (newest first, as `orphans` gives them). No copies → closed at once.
    pub fn new(list: &[Value]) -> Self {
        Recovery { rows: list.to_vec(), recovered: 0, discarded: 0, closed: list.is_empty() }
    }
    pub fn rows_left(&self) -> usize {
        self.rows.len()
    }
    fn close_if_empty(&mut self) {
        if self.rows.is_empty() {
            self.closed = true;
        }
    }
    /// "Recover": the row leaves the list and counts as recovered (the copy itself is removed by the caller once its
    /// data loaded and opened).
    pub fn recover(&mut self, key: &str) -> Option<Value> {
        let i = self.rows.iter().position(|r| jv::str(r.get("key")) == Some(key))?;
        let r = self.rows.remove(i);
        self.recovered = self.recovered.saturating_add(1);
        self.close_if_empty();
        Some(r)
    }
    /// "Discard": one row leaves (False when it was not offered).
    pub fn discard(&mut self, key: &str) -> bool {
        let Some(i) = self.rows.iter().position(|r| jv::str(r.get("key")) == Some(key)) else { return false };
        self.rows.remove(i);
        self.discarded = self.discarded.saturating_add(1);
        self.close_if_empty();
        true
    }
    /// "Discard all": every row left, returning their keys; the dialog closes.
    pub fn discard_all(&mut self) -> Vec<String> {
        let keys: Vec<String> = self.rows.iter().map(|r| jv::to_string(r.get("key"))).collect();
        self.discarded = self.discarded.saturating_add(keys.len());
        self.rows.clear();
        self.closed = true;
        keys
    }
    /// "Not now" (or the close button): the copies stay (`kept`), the dialog closes.
    pub fn later(&mut self) {
        self.closed = true;
    }
    /// The outcome once it closes: `{ recovered, discarded, kept }` (`kept` = rows still there).
    pub fn result(&self) -> Value {
        json!({
            "recovered": self.recovered as f64,
            "discarded": self.discarded as f64,
            "kept": self.rows_left() as f64,
        })
    }
}

/// `takeoffcraft.js`'s autosave cap on the PDFs a copy carries: while their total size is within it they travel in
/// the copy (as `x:pdf:<i>` extras); bigger sets are opened again by hand (listed by name in the meta).
pub const AUTOSAVE_PDF_MAX: f64 = 64.0 * 1024.0 * 1024.0;

/// `takeoffcraft.js`'s autosave meta: the document's name, every PDF's file name and how many PDFs the copy keeps
/// (all of them while their total size is within [`AUTOSAVE_PDF_MAX`], else none).
pub fn takeoff_meta(name: &str, files: &[(String, f64)]) -> Value {
    let total: f64 = files.iter().map(|(_, s)| *s).sum();
    let kept = if total <= AUTOSAVE_PDF_MAX { files.len() } else { 0 };
    json!({
        "name": name,
        "pdfs": files.iter().map(|(n, _)| Value::from(n.clone())).collect::<Vec<Value>>(),
        "kept": kept as f64,
    })
}

/// `takeoffcraft.js`'s autosave `extras` for the PDFs: one `x:pdf:<i>` (the PDF's bytes as the chunk string, or None
/// while over the cap) and one `x:name:<i>` per file, and the existing extra keys whose index is past the file count
/// cleared. Returns the `set_extra` changes (key, Some value | None).
pub fn takeoff_extras(files: &[(String, f64, String)], extra_keys: &[String]) -> Vec<(String, Option<String>)> {
    let keep = files.iter().map(|(_, s, _)| *s).sum::<f64>() <= AUTOSAVE_PDF_MAX;
    let mut out: Vec<(String, Option<String>)> = Vec::new();
    for (i, (name, _, bytes)) in files.iter().enumerate() {
        out.push((format!("x:pdf:{i}"), if keep { Some(bytes.clone()) } else { None }));
        out.push((format!("x:name:{i}"), Some(name.clone())));
    }
    for k in extra_keys {
        if let Some(i) = k.split(':').nth(2).and_then(|s| s.parse::<usize>().ok())
            && i >= files.len()
        {
            out.push((k.clone(), None));
        }
    }
    out
}

/// The journal base is rewritten when the changes written since it pass half of it (at least 256 KB) or reach 400
/// changes (`app-autosave.js`).
pub const JOURNAL_RATIO: f64 = 0.5;
pub const JOURNAL_MIN: f64 = 262144.0;
pub const JOURNAL_MAX_SEGS: f64 = 400.0;

/// `writeJournal`'s choice: whether this write is a new base. Yes when there is no base, its epoch is not the
/// journal's now (another document, or a new baseline), the deltas written since reached `JOURNAL_MAX_SEGS`, or their
/// bytes passed `max(JOURNAL_MIN, baseBytes * JOURNAL_RATIO)`. `base` = `{ epoch, segs, baseBytes, segBytes }` once a
/// base was written (`epoch` is the journal's `epoch()`, None when it has none).
pub fn journal_full(base: Option<&Value>, epoch: Option<&str>) -> bool {
    let Some(b) = base else { return true };
    if journal_epoch_changed(base, epoch) {
        return true;
    }
    let segs = jv::num(b.get("segs")).unwrap_or(0.0);
    let seg_bytes = jv::num(b.get("segBytes")).unwrap_or(0.0);
    let base_bytes = jv::num(b.get("baseBytes")).unwrap_or(0.0);
    segs >= JOURNAL_MAX_SEGS || seg_bytes > JOURNAL_MIN.max(base_bytes * JOURNAL_RATIO)
}

/// `writeJournal`'s second look: after a delta was taken, the epoch is read again — another document (or a new
/// baseline) since the last write means a base is taken instead of that delta.
pub fn journal_epoch_changed(base: Option<&Value>, epoch: Option<&str>) -> bool {
    let Some(b) = base else { return true };
    jv::str(b.get("epoch")) != epoch
}

/// Journal copies are listed under the record app `<app>~j` (so a build without journal mode never offers a base
/// without its changes); a journal index record is format 2.
pub const JOURNAL_SUFFIX: &str = "~j";
pub const JOURNAL_FORMAT: f64 = 2.0;

/// `writeJournal`'s base index record (`format` 2, `app` `<app>~j`, `journal` true, `gen` the short id of this base
/// generation, `segs` 0).
pub fn journal_base_record(
    app: &str,
    session: &str,
    id: &str,
    name: &str,
    saved_at: f64,
    size: f64,
    meta: Value,
    generation: &str,
) -> Value {
    json!({
        "key": rec_key(app, session, id),
        "format": JOURNAL_FORMAT,
        "app": format!("{app}{JOURNAL_SUFFIX}"),
        "session": session,
        "doc": id,
        "name": name,
        "savedAt": saved_at,
        "size": size,
        "meta": meta,
        "journal": true,
        "gen": generation,
        "segs": 0.0,
    })
}

/// `writeJournal`'s next index record after a delta segment: savedAt now, the total size (the last total plus this
/// segment), the meta and the name now, and one more segment; `big_segs` is this segment's split parts, kept in the
/// record's `bigSegs` map at the old segment count.
pub fn journal_delta_record(prev: &Value, name: &str, saved_at: f64, size: f64, meta: Value, big_segs: Option<&Value>) -> Value {
    let mut next = prev.clone();
    if let Some(o) = next.as_object_mut() {
        let total = jv::num(prev.get("size")).unwrap_or(0.0) + size;
        let segs = jv::num(prev.get("segs")).unwrap_or(0.0);
        o.insert("savedAt".into(), json!(saved_at));
        o.insert("size".into(), json!(total));
        o.insert("meta".into(), meta);
        o.insert("name".into(), json!(name));
        o.insert("segs".into(), json!(segs + 1.0));
        if let Some(b) = big_segs {
            let mut map = prev.get("bigSegs").and_then(Value::as_object).cloned().unwrap_or_default();
            map.insert(crate::jv::num_str(segs), b.clone());
            o.insert("bigSegs".into(), Value::Object(map));
        }
    }
    next
}

/// The journal base state after a base write: `{ epoch, segs: 0, baseBytes: size, segBytes: 0 }` (`journal_full`'s
/// input). The epoch is the journal's `epoch()` when the base was taken.
pub fn journal_base_written(epoch: &str, size: f64) -> Value {
    json!({ "epoch": epoch, "segs": 0.0, "baseBytes": size, "segBytes": 0.0 })
}

/// The journal base state after a delta of `size` bytes: one more segment, its bytes added.
pub fn journal_delta_written(base: &Value, size: f64) -> Value {
    let mut b = base.clone();
    if let Some(o) = b.as_object_mut() {
        o.insert("segs".into(), json!(jv::num(base.get("segs")).unwrap_or(0.0) + 1.0));
        o.insert("segBytes".into(), json!(jv::num(base.get("segBytes")).unwrap_or(0.0) + size));
    }
    b
}
