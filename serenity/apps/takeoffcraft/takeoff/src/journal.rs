//! `history/journal.js` — autosave that writes what changed (MarkupCraft 0.10 PERF.24). The glue between a ChunkHistory
//! and the shell's Autosave (`autosave.doc({ journal })`).
//!
//!   base(h, meta)  = every chunk (a base copy)     · delta(h, meta) = the chunks changed since the last write (or None)
//!   commit_base / commit_delta                     call once the write reached storage: a failed write leaves the chunks
//!                                                  dirty for the next try
//!   fold_chunks(base, deltas)                      a base and its deltas (oldest first) folded into one chunk table
//!   recover_extras(rec)                            the extra chunks (x: keys) of a copy
//!   recover_state(rec, spec)                       what Autosave.load() returned as the state it was cut from
//!
//! `chunk_journal_base`/`chunk_journal_delta` add `chunkJournal`'s `prepare` hook to `base`/`delta`, `ChunkJournal`
//! holds a history, its meta and prepare hook together, and `ObjectJournal` is `objectJournal` (an object built on
//! demand, synced against its identity and extras before each write). `FollowJournal` is `followJournal` (the app's
//! get-that-journal hook). Open: the async storage drivers.

use crate::chunks::join;
use crate::history::ChunkHistory;
use serde_json::{Value, json};

pub const BASE: &str = "chunks";
pub const DELTA: &str = "chunks-delta";

pub struct BaseOut {
    pub data: Value,
    pub size: f64,
    pub rev: f64,
    /// `meta()` is stored beside the copy (the index record's `meta`), not inside `data` (as `journal.js`'s base())
    pub meta: Option<Value>,
}

/// Every chunk, for a base copy. Call `commit_base(rev)` on the result once it is written.
pub fn base(h: &ChunkHistory, meta: Option<&Value>) -> BaseOut {
    let t = h.take_all();
    let chunks: Vec<Value> = t.chunks.iter().map(|(k, s)| json!([k, s])).collect();
    let mut m = serde_json::Map::new();
    m.insert("kind".into(), Value::from(BASE));
    m.insert("v".into(), Value::from(1));
    m.insert("chunks".into(), Value::Array(chunks));
    BaseOut { data: Value::Object(m), size: t.bytes, rev: t.rev, meta: meta.cloned() }
}

/// What changed since the last write (None when nothing did). Call `commit_delta(taken)` once it is written.
pub struct DeltaOut {
    pub data: Value,
    pub size: f64,
    pub taken: Vec<(String, f64)>,
    /// `meta()` beside the copy, not inside `data` (as `journal.js`'s delta())
    pub meta: Option<Value>,
}

pub fn delta(h: &ChunkHistory, meta: Option<&Value>) -> Option<DeltaOut> {
    let d = h.take_dirty()?;
    let set: Vec<Value> = d.set.iter().map(|(k, s)| json!([k, s])).collect();
    let del: Vec<Value> = d.del.iter().map(|k| Value::from(k.clone())).collect();
    let mut m = serde_json::Map::new();
    m.insert("kind".into(), Value::from(DELTA));
    m.insert("v".into(), Value::from(1));
    m.insert("set".into(), Value::Array(set));
    m.insert("del".into(), Value::Array(del));
    Some(DeltaOut { data: Value::Object(m), size: d.bytes, taken: d.taken, meta: meta.cloned() })
}

pub fn commit_base(h: &mut ChunkHistory, rev: f64) {
    h.commit_all(rev);
}

pub fn commit_delta(h: &mut ChunkHistory, taken: &[(String, f64)]) {
    h.commit_dirty(taken);
}

/// `chunkJournal(history, { meta, prepare })`'s base: run `prepare` (the app brings its extra chunks up to date),
/// then every chunk. Commit the result with [`commit_base`].
pub fn chunk_journal_base(h: &mut ChunkHistory, meta: Option<&Value>, prepare: Option<&mut dyn FnMut(&mut ChunkHistory)>) -> BaseOut {
    if let Some(p) = prepare {
        p(h);
    }
    base(h, meta)
}

/// `chunkJournal`'s delta: `prepare`, then the chunks changed since the last write (None when none). Commit with
/// [`commit_delta`].
pub fn chunk_journal_delta(
    h: &mut ChunkHistory,
    meta: Option<&Value>,
    prepare: Option<&mut dyn FnMut(&mut ChunkHistory)>,
) -> Option<DeltaOut> {
    if let Some(p) = prepare {
        p(h);
    }
    delta(h, meta)
}

/// `chunkJournal(history, { meta, prepare })`: the journal an app hands its Autosave — `kind`, `epoch`, `base`
/// (prepare, then every chunk), `delta` (prepare, then what changed), and the commits to call once the write reached
/// storage (a failed write leaves the chunks dirty for the next try).
pub struct ChunkJournal {
    pub h: ChunkHistory,
    pub meta: Option<Value>,
    pub prepare: Option<Box<dyn FnMut(&mut ChunkHistory)>>,
}

impl ChunkJournal {
    pub fn new(h: ChunkHistory, meta: Option<Value>) -> Self {
        ChunkJournal { h, meta, prepare: None }
    }
    pub fn kind(&self) -> &'static str {
        BASE
    }
    pub fn epoch(&self) -> String {
        self.h.epoch()
    }
    /// `base()`: `prepare`, then every chunk.
    pub fn base(&mut self) -> BaseOut {
        if let Some(p) = self.prepare.as_deref_mut() {
            p(&mut self.h);
        }
        base(&self.h, self.meta.as_ref())
    }
    /// `delta()`: `prepare`, then the chunks changed since the last write (None when none).
    pub fn delta(&mut self) -> Option<DeltaOut> {
        if let Some(p) = self.prepare.as_deref_mut() {
            p(&mut self.h);
        }
        delta(&self.h, self.meta.as_ref())
    }
    /// `commit()` of a base: the write reached storage.
    pub fn commit_base(&mut self, r: &BaseOut) {
        commit_base(&mut self.h, r.rev);
    }
    /// `commit()` of a delta: the write reached storage.
    pub fn commit_delta(&mut self, d: &DeltaOut) {
        commit_delta(&mut self.h, &d.taken);
    }
    /// The document's `view` hook (`spec.view`): what of the state is cut (a state that keeps display settings or
    /// caches), None to cut the state as it is.
    pub fn set_view(&mut self, view: Option<Box<dyn Fn(&Value) -> Value>>) {
        self.h.view = view;
    }
    /// The document's `revive` hook (`spec.revive`): a value after a chunk is parsed back into the state.
    pub fn set_revive(&mut self, revive: Option<Box<dyn Fn(&str, Value, &Value) -> Value>>) {
        self.h.revive = revive;
    }
}

/// `objectJournal({ spec, get, identity, extras, meta })`: a journal for an object built on demand, with no undo history
/// of its own to read the changes from. The app gives `sync` the object now, the identity it belongs to (a new one
/// resets the baseline, so a new base is written) and its extras hook; `base`/`delta` sync first.
pub struct ObjectJournal {
    pub h: ChunkHistory,
    pub meta: Option<Value>,
    started: bool,
    ident: Value,
}

/// `followJournal(get)`: a journal for the document an app has open now. The JS `get()` returns the current journal,
/// which the app replaces when another file opens; in Rust the app holds the current journal and hands it in, and
/// [`FollowJournal`] carries the three calls (epoch/base/delta) on to it.
pub struct FollowJournal<'a>(pub &'a mut ChunkJournal);

impl FollowJournal<'_> {
    pub fn epoch(&self) -> String {
        self.0.epoch()
    }
    pub fn base(&mut self) -> BaseOut {
        self.0.base()
    }
    pub fn delta(&mut self) -> Option<DeltaOut> {
        self.0.delta()
    }
}

impl ObjectJournal {
    pub fn new(spec: Value, meta: Option<Value>) -> Self {
        ObjectJournal { h: ChunkHistory::new(spec, 200, 96e6, 20), meta, started: false, ident: Value::Null }
    }
    /// `epoch()`: the baseline's identity (changes when the object's identity resets it).
    pub fn epoch(&self) -> String {
        self.h.epoch()
    }
    /// `sync()`: the object now, the identity it belongs to and the extras hook.
    pub fn sync(&mut self, obj: &Value, identity: &Value, extras: Option<&mut dyn FnMut(&mut ChunkHistory)>) {
        if !self.started || self.ident != *identity {
            self.h.reset(obj);
            self.ident = identity.clone();
            self.started = true;
        } else {
            self.h.sync(obj, false, None);
        }
        if let Some(e) = extras {
            e(&mut self.h);
        }
    }
    /// `base()`: sync, then every chunk. Commit the result with [`commit_base`].
    pub fn base(&mut self, obj: &Value, identity: &Value, extras: Option<&mut dyn FnMut(&mut ChunkHistory)>) -> BaseOut {
        self.sync(obj, identity, extras);
        base(&self.h, self.meta.as_ref())
    }
    /// `delta()`: sync, then the chunks changed since the last write (None when none).
    pub fn delta(&mut self, obj: &Value, identity: &Value, extras: Option<&mut dyn FnMut(&mut ChunkHistory)>) -> Option<DeltaOut> {
        self.sync(obj, identity, extras);
        delta(&self.h, self.meta.as_ref())
    }
    /// The object's `view` hook (`spec.view`): what of the object is cut, None to cut it as it is.
    pub fn set_view(&mut self, view: Option<Box<dyn Fn(&Value) -> Value>>) {
        self.h.view = view;
    }
    /// The object's `revive` hook (`spec.revive`): a value after a chunk is parsed back into the state.
    pub fn set_revive(&mut self, revive: Option<Box<dyn Fn(&str, Value, &Value) -> Value>>) {
        self.h.revive = revive;
    }
}

/// A base and its deltas (oldest first) folded into one chunk table (key → string).
pub fn fold_chunks(base: &Value, deltas: &[Value]) -> Result<Vec<(String, Option<String>)>, String> {
    if base.get("kind").and_then(Value::as_str) != Some(BASE) {
        return Err("Not a chunk copy.".to_string());
    }
    let mut m: Vec<(String, Option<String>)> = Vec::new();
    let chunks = base.get("chunks").and_then(Value::as_array).cloned().unwrap_or_default();
    for pair in &chunks {
        if let Some(a) = pair.as_array()
            && let (Some(k), Some(s)) = (a.first().and_then(Value::as_str), a.get(1).and_then(Value::as_str))
        {
            match m.iter_mut().find(|(key, _)| key == k) {
                Some(slot) => slot.1 = Some(s.to_string()),
                None => m.push((k.to_string(), Some(s.to_string()))),
            }
        }
    }
    for d in deltas {
        if d.get("kind").and_then(Value::as_str) != Some(DELTA) {
            return Err("Not a chunk change.".to_string());
        }
        let set = d.get("set").and_then(Value::as_array).cloned().unwrap_or_default();
        for pair in &set {
            if let Some(a) = pair.as_array()
                && let (Some(k), Some(s)) = (a.first().and_then(Value::as_str), a.get(1).and_then(Value::as_str))
            {
                match m.iter_mut().find(|(key, _)| key == k) {
                    Some(slot) => slot.1 = Some(s.to_string()),
                    None => m.push((k.to_string(), Some(s.to_string()))),
                }
            }
        }
        let del = d.get("del").and_then(Value::as_array).cloned().unwrap_or_default();
        for k in del.iter().filter_map(Value::as_str) {
            m.retain(|(key, _)| key != k);
        }
    }
    Ok(m)
}

/// The extra chunks (`x:` keys) of a copy: key → string.
pub fn recover_extras(rec: &Value) -> Vec<(String, String)> {
    let empty: Vec<Value> = Vec::new();
    let segs = rec.get("segments").and_then(Value::as_array).unwrap_or(&empty);
    let m = fold_chunks(rec.get("data").unwrap_or(&Value::Null), segs).unwrap_or_default();
    m.into_iter().filter(|(k, _)| k.starts_with("x:")).filter_map(|(k, s)| s.map(|s| (k, s))).collect()
}

/// What Autosave.load() returned (data = base, segments = deltas) as the state it was cut from.
pub fn recover_state(rec: &Value, spec: &Value) -> Result<Value, String> {
    let empty: Vec<Value> = Vec::new();
    let segs = rec.get("segments").and_then(Value::as_array).unwrap_or(&empty);
    let m = fold_chunks(rec.get("data").unwrap_or(&Value::Null), segs)?;
    Ok(join(&m, spec))
}
