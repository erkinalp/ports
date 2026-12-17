//! `history/history.js` — undo / redo by change records, and the dirty log autosave writes from (MarkupCraft 0.10 PERF.21/24).
//! Host-free.
//!
//!   h.reset(state)                          the baseline: every chunk serialized once
//!   h.commit(state, 'Move beam', keys)      → the step, or None when nothing changed
//!   h.undo(state); h.redo(state)             → label | None; only the changed chunks are put back, in place
//!   h.rollback(state)                        an edit threw: put the state back as the last commit left it
//!
//! A step holds the chunks it changed, before and after, as strings shared with the current chunk table: a step costs the
//! size of what changed. `bytes` is the total of the undo stack; the oldest steps go past `limit` steps or `max_bytes`.
//! The same commits feed autosave: `dirty` names the chunks changed since the journal last took them (`take_dirty` →
//! a delta { set, del }, with `commit_dirty` once it is written, so a failed write loses nothing).
//!
//! reset, epoch, bytes, can_undo/can_redo/chunk_count, diff, commit (with the keys hint and verify), amend, begin/sync
//! (open steps for drags), undo, redo, rollback, capture/restore, set_extra/extra_keys, trims,
//! take_all/commit_all, take_dirty/commit_dirty.

use crate::chunks::{Hooks, apply_with, chunk_bytes, each_chunk_with, serialize_keys_with, split_with};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Step {
    pub label: String,
    /// key → chunk string or None (absent)
    pub undo: Vec<(String, Option<String>)>,
    pub redo: Vec<(String, Option<String>)>,
    pub bytes: f64,
    pub open: bool,
    pub counted: Vec<String>,
}

pub struct Taken {
    pub chunks: Vec<(String, String)>,
    pub bytes: f64,
    pub rev: f64,
}

pub struct TakenDelta {
    pub set: Vec<(String, String)>,
    pub del: Vec<String>,
    pub bytes: f64,
    pub taken: Vec<(String, f64)>,
}

pub struct ChunkHistory {
    pub spec: Value,
    pub limit: usize,
    pub max_bytes: f64,
    pub min_steps: usize,
    pub cur: Vec<(String, String)>,
    pub undo_stack: Vec<Step>,
    pub redo_stack: Vec<Step>,
    pub rev: f64,
    pub dirty: Vec<(String, f64)>,
    pub all_dirty: bool,
    pub uid: f64,
    pub resets: f64,
    pub extras: f64,
    /// `spec.view`: what of a state is cut (None cuts the state as it is)
    pub view: Option<Box<dyn Fn(&Value) -> Value>>,
    /// `spec.revive`: a value after a chunk is parsed back into the state
    pub revive: Option<Box<dyn Fn(&str, Value, &Value) -> Value>>,
}

impl ChunkHistory {
    pub fn new(spec: Value, limit: usize, max_bytes: f64, min_steps: usize) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let uid = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst) as f64 + 1.0;
        Self {
            spec,
            limit,
            max_bytes,
            min_steps,
            cur: Vec::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            rev: 0.0,
            dirty: Vec::new(),
            all_dirty: true,
            uid,
            resets: 0.0,
            extras: 0.0,
            view: None,
            revive: None,
        }
    }

    /// The `view`/`revive` hooks as `chunks` wants them.
    fn hooks(&self) -> Hooks<'_> {
        Hooks { view: self.view.as_deref(), revive: self.revive.as_deref() }
    }

    pub fn epoch(&self) -> String {
        format!("{}:{}", crate::js::num_to_string(self.uid), crate::js::num_to_string(self.resets))
    }

    fn cur_get(&self, k: &str) -> Option<&String> {
        self.cur.iter().find(|(key, _)| key == k).map(|(_, v)| v)
    }

    /// Start from `state`: the baseline, no steps.
    pub fn reset(&mut self, state: &Value) {
        let cur = split_with(state, &self.spec, &self.hooks());
        self.cur = cur;
        self.extras = 0.0;
        self.resets += 1.0;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.rev += 1.0;
        self.dirty.clear();
        self.all_dirty = true;
    }

    /// Bytes the undo stack holds.
    pub fn bytes(&self) -> f64 {
        self.undo_stack.iter().map(|s| s.bytes).sum()
    }
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }
    pub fn chunk_count(&self) -> usize {
        self.cur.len()
    }

    /// What differs between `state` and the chunk table now: (set, del).
    pub fn diff(&self, state: &Value, keys: Option<&[String]>) -> (Vec<(String, String)>, Vec<String>) {
        let mut set: Vec<(String, String)> = Vec::new();
        let mut del: Vec<String> = Vec::new();
        if let Some(keys) = keys {
            let h = self.hooks();
            for (k, s) in serialize_keys_with(state, &self.spec, keys, &h) {
                let was = self.cur_get(&k);
                match s {
                    None => {
                        if was.is_some() {
                            del.push(k);
                        }
                    }
                    Some(s) => {
                        if was != Some(&s) {
                            set.push((k, s));
                        }
                    }
                }
            }
            return (set, del);
        }
        let mut known = 0usize;
        let h = self.hooks();
        each_chunk_with(state, &self.spec, &h, &mut |k, s| {
            let was = self.cur_get(k);
            if was.map(String::as_str) != Some(s) {
                set.push((k.to_string(), s.to_string()));
            }
            if was.is_some() {
                known += 1;
            }
        });
        let have = self.cur.len() as i64 - self.extras as i64;
        if (known as i64) < have {
            let mut now: Vec<String> = Vec::new();
            each_chunk_with(state, &self.spec, &h, &mut |k, _| now.push(k.to_string()));
            for (k, _) in &self.cur {
                if !now.iter().any(|x| x == k) && !k.starts_with("x:") {
                    del.push(k.clone());
                }
            }
        }
        (set, del)
    }

    fn put(&mut self, changes: &[(String, Option<String>)]) {
        self.rev += 1.0;
        for (k, s) in changes {
            match s {
                None => self.cur.retain(|(key, _)| key != k),
                Some(v) => match self.cur.iter_mut().find(|(key, _)| key == k) {
                    Some(slot) => slot.1 = v.clone(),
                    None => self.cur.push((k.clone(), v.clone())),
                },
            }
            match self.dirty.iter_mut().find(|(key, _)| key == k) {
                Some(slot) => slot.1 = self.rev,
                None => self.dirty.push((k.clone(), self.rev)),
            }
        }
    }

    fn swap(&mut self, state: &mut Value, changes: &[(String, Option<String>)]) {
        let mut set: Vec<(String, String)> = Vec::new();
        let mut del: Vec<String> = Vec::new();
        for (k, s) in changes {
            match s {
                None => del.push(k.clone()),
                Some(v) => set.push((k.clone(), v.clone())),
            }
        }
        self.put(changes);
        let all: Vec<(String, Option<String>)> = self.cur.iter().map(|(k, v)| (k.clone(), Some(v.clone()))).collect();
        let h = self.hooks();
        apply_with(state, &self.spec, &set, &del, &all, &h);
    }

    fn trim(&mut self) {
        let mut n = self.bytes();
        while self.undo_stack.len() > self.limit || (n > self.max_bytes && self.undo_stack.len() > self.min_steps) {
            if self.undo_stack.is_empty() {
                break;
            }
            let s = self.undo_stack.remove(0);
            n -= s.bytes;
        }
        while self.redo_stack.len() > self.limit {
            self.redo_stack.remove(0);
        }
    }

    /// The edit is done: record it as one step. `Ok(None)` when `state` still equals the table; `Err` on a missed hint with
    /// verify.
    pub fn commit(&mut self, state: &Value, label: &str, keys: Option<&[String]>, verify: bool) -> Result<Option<Step>, String> {
        let (set, del) = self.diff(state, keys);
        if verify && keys.is_some() {
            let (all_set, all_del) = self.diff(state, None);
            let mut miss: Vec<String> = Vec::new();
            for (k, _) in &all_set {
                if !set.iter().any(|(x, _)| x == k) && !del.iter().any(|x| x == k) {
                    miss.push(k.clone());
                }
            }
            for k in &all_del {
                if !set.iter().any(|(x, _)| x == k) && !del.iter().any(|x| x == k) {
                    miss.push(k.clone());
                }
            }
            if !miss.is_empty() {
                let head: Vec<String> = miss.iter().take(5).cloned().collect();
                return Err(format!("history hint missed {}{} ({})", head.join(", "), if miss.len() > 5 { " …" } else { "" }, label));
            }
        }
        if set.is_empty() && del.is_empty() {
            return Ok(None);
        }
        let mut step = Step { label: label.to_string(), ..Default::default() };
        for (k, s) in &set {
            let was = self.cur_get(k).cloned();
            step.undo.push((k.clone(), was.clone()));
            step.redo.push((k.clone(), Some(s.clone())));
            step.bytes += chunk_bytes(was.as_deref()) + chunk_bytes(Some(s));
        }
        for k in &del {
            let was = self.cur_get(k).cloned();
            step.undo.push((k.clone(), was.clone()));
            step.redo.push((k.clone(), None));
            step.bytes += chunk_bytes(was.as_deref());
        }
        self.put(&step.redo);
        self.undo_stack.push(step.clone());
        self.redo_stack.clear();
        self.trim();
        Ok(Some(step))
    }

    pub fn undo(&mut self, state: &mut Value) -> Option<String> {
        let step = self.undo_stack.pop()?;
        self.swap(state, &step.undo);
        self.redo_stack.push(step.clone());
        Some(step.label)
    }

    pub fn redo(&mut self, state: &mut Value) -> Option<String> {
        let step = self.redo_stack.pop()?;
        self.swap(state, &step.redo);
        self.undo_stack.push(step.clone());
        self.trim();
        Some(step.label)
    }

    /// An edit threw half-way: every chunk that no longer matches the table is put back, in place.
    pub fn rollback(&mut self, state: &mut Value) -> bool {
        let (set, del) = self.diff(state, None);
        if set.is_empty() && del.is_empty() {
            return false;
        }
        let mut back: Vec<(String, Option<String>)> = Vec::new();
        let mut gone: Vec<String> = Vec::new();
        for (k, _) in &set {
            match self.cur_get(k) {
                Some(was) => back.push((k.clone(), Some(was.clone()))),
                None => gone.push(k.clone()),
            }
        }
        for k in &del {
            back.push((k.clone(), self.cur_get(k).cloned()));
        }
        let mut set: Vec<(String, String)> = Vec::new();
        let mut del_all: Vec<String> = gone;
        for (k, v) in back {
            match v {
                Some(s) => set.push((k, s)),
                None => del_all.push(k),
            }
        }
        let all: Vec<(String, Option<String>)> = self.cur.iter().map(|(k, v)| (k.clone(), Some(v.clone()))).collect();
        let h = self.hooks();
        apply_with(state, &self.spec, &set, &del_all, &all, &h);
        true
    }

    /// Data that belongs to the document but lives outside the state (a picture's PNG, an IDS text), kept by key `x:<name>`:
    /// it goes into autosave copies with the rest, and never into undo steps. `None` drops it.
    pub fn set_extra(&mut self, key: &str, s: Option<&str>) -> Result<bool, String> {
        if !key.starts_with("x:") {
            return Err("An extra chunk key starts with \"x:\".".to_string());
        }
        let was = self.cur_get(key).cloned();
        let same = match s {
            None => was.is_none(),
            Some(v) => was.as_deref() == Some(v),
        };
        if same {
            return Ok(false);
        }
        let before = if was.is_some() { 1.0 } else { 0.0 };
        let after = if s.is_some() { 1.0 } else { 0.0 };
        self.extras += after - before;
        self.put(&[(key.to_string(), s.map(str::to_string))]);
        Ok(true)
    }
    pub fn extra_keys(&self) -> Vec<String> {
        self.cur.iter().filter(|(k, _)| k.starts_with("x:")).map(|(k, _)| k.clone()).collect()
    }

    // ---- the journal's side ----

    /// Every chunk, for a base copy. Call `commit_all(rev)` on the result once it is written.
    pub fn take_all(&self) -> Taken {
        let bytes = self.cur.iter().map(|(_, s)| chunk_bytes(Some(s))).sum();
        Taken { chunks: self.cur.clone(), bytes, rev: self.rev }
    }
    pub fn commit_all(&mut self, rev: f64) {
        if self.rev == rev {
            self.dirty.clear();
        } else {
            self.dirty.retain(|(_, r)| *r > rev);
        }
        self.all_dirty = false;
    }

    /// What changed since the last write, or None. Call `commit_dirty(taken)` once it is written.
    pub fn take_dirty(&self) -> Option<TakenDelta> {
        if self.dirty.is_empty() {
            return None;
        }
        let taken = self.dirty.clone();
        let mut set: Vec<(String, String)> = Vec::new();
        let mut del: Vec<String> = Vec::new();
        let mut bytes = 0.0;
        for (k, _) in &taken {
            match self.cur_get(k) {
                None => del.push(k.clone()),
                Some(s) => {
                    set.push((k.clone(), s.clone()));
                    bytes += chunk_bytes(Some(s));
                }
            }
        }
        Some(TakenDelta { set, del, bytes, taken })
    }
    pub fn commit_dirty(&mut self, taken: &[(String, f64)]) {
        self.dirty.retain(|(k, r)| !taken.iter().any(|(tk, tr)| tk == k && tr == r));
    }
}

/// The record of one change: `undo` / `redo` maps (key → chunk string or None) and the bytes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Capture {
    pub undo: Vec<(String, Option<String>)>,
    pub redo: Vec<(String, Option<String>)>,
    pub bytes: f64,
}

impl ChunkHistory {
    /// Amend the newest step with a new edit made on top of it (a typed value after a drag): one step still.
    pub fn amend(&mut self, state: &Value, keys: Option<&[String]>) -> Option<Step> {
        if self.undo_stack.is_empty() {
            return self.commit(state, "", keys, false).ok().flatten();
        }
        let (set, del) = self.diff(state, keys);
        if set.is_empty() && del.is_empty() {
            return self.undo_stack.last().cloned();
        }
        let cur = self.cur.clone();
        let last = self.undo_stack.last_mut()?;
        for (k, s) in &set {
            if !last.undo.iter().any(|(key, _)| key == k) {
                last.undo.push((k.clone(), cur.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone())));
            }
            let old = last.redo.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone()).unwrap_or(None);
            last.bytes -= chunk_bytes(old.as_deref());
            match last.redo.iter_mut().find(|(key, _)| key == k) {
                Some(slot) => slot.1 = Some(s.clone()),
                None => last.redo.push((k.clone(), Some(s.clone()))),
            }
            last.bytes += chunk_bytes(Some(s));
        }
        for k in &del {
            if !last.undo.iter().any(|(key, _)| key == k) {
                last.undo.push((k.clone(), cur.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone())));
            }
            match last.redo.iter_mut().find(|(key, _)| key == k) {
                Some(slot) => slot.1 = None,
                None => last.redo.push((k.clone(), None)),
            }
        }
        let mut redo: Vec<(String, Option<String>)> = set.iter().map(|(k, s)| (k.clone(), Some(s.clone()))).collect();
        for k in &del {
            redo.push((k.clone(), None));
        }
        self.put(&redo);
        self.redo_stack.clear();
        self.undo_stack.last().cloned()
    }

    /// For an app that takes its snapshot BEFORE it edits (`begin(label)`, then the edit): an open step that the next
    /// `sync` fills with what changed since.
    pub fn begin(&mut self, label: &str) -> Step {
        let step = Step { label: label.to_string(), open: true, ..Default::default() };
        self.undo_stack.push(step.clone());
        self.redo_stack.clear();
        self.trim();
        step
    }

    /// Bring the table up to `state`. The newest step, while it is open, takes what changed; `close` ends it. With no open
    /// step the change is only adopted. → whether anything changed.
    pub fn sync(&mut self, state: &Value, close: bool, keys: Option<&[String]>) -> bool {
        let (set, del) = self.diff(state, keys);
        let changed = !set.is_empty() || !del.is_empty();
        if changed {
            let last_open = self.undo_stack.last().is_some_and(|s| s.open);
            let mut redo_changes: Vec<(String, Option<String>)> = Vec::new();
            for (k, s) in &set {
                redo_changes.push((k.clone(), Some(s.clone())));
            }
            for k in &del {
                redo_changes.push((k.clone(), None));
            }
            if last_open {
                let cur = self.cur.clone();
                let last = self.undo_stack.last_mut().expect("checked");
                for (k, _) in &set {
                    if !last.undo.iter().any(|(key, _)| key == k) {
                        last.undo.push((k.clone(), cur.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone())));
                    }
                }
                for k in &del {
                    if !last.undo.iter().any(|(key, _)| key == k) {
                        last.undo.push((k.clone(), cur.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone())));
                    }
                }
                for (k, s) in &redo_changes {
                    let old = last.redo.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone()).unwrap_or(None);
                    last.bytes -= chunk_bytes(old.as_deref());
                    match last.redo.iter_mut().find(|(key, _)| key == k) {
                        Some(slot) => slot.1 = s.clone(),
                        None => last.redo.push((k.clone(), s.clone())),
                    }
                    last.bytes += chunk_bytes(s.as_deref());
                }
                let undo_now: Vec<(String, Option<String>)> = last.undo.clone();
                for (k, v) in undo_now {
                    if !last.counted.iter().any(|c| *c == k) {
                        last.bytes += chunk_bytes(v.as_deref());
                        last.counted.push(k);
                    }
                }
            }
            self.put(&redo_changes);
        }
        if close && self.undo_stack.last().is_some_and(|s| s.open) {
            if let Some(last) = self.undo_stack.last_mut() {
                last.open = false;
            }
        }
        changed
    }

    /// `commit` for an app that keeps its own stacks: the record of what changed since the table; the table moves on.
    pub fn capture(&mut self, state: &Value, keys: Option<&[String]>) -> Option<Capture> {
        let (set, del) = self.diff(state, keys);
        if set.is_empty() && del.is_empty() {
            return None;
        }
        let mut rec = Capture::default();
        for (k, s) in &set {
            let was = self.cur_get(k).cloned();
            rec.undo.push((k.clone(), was.clone()));
            rec.redo.push((k.clone(), Some(s.clone())));
            rec.bytes += chunk_bytes(was.as_deref()) + chunk_bytes(Some(s));
        }
        for k in &del {
            let was = self.cur_get(k).cloned();
            rec.undo.push((k.clone(), was.clone()));
            rec.redo.push((k.clone(), None));
            rec.bytes += chunk_bytes(was.as_deref());
        }
        let redo = rec.redo.clone();
        self.put(&redo);
        Some(rec)
    }

    /// Put one side of a `capture` record into the state and the table.
    pub fn restore(&mut self, state: &mut Value, changes: &[(String, Option<String>)]) {
        self.swap(state, changes);
    }
}
