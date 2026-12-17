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
//! Open: `objectJournal` / `followJournal` (async get/identity closatures; the app's hooks).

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
