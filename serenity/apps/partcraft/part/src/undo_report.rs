//! undo-report.js — the app side of the project-level undo (EG.77): a window tells Studio each step it finishes, and
//! answers Studio's probe and run for ITS OWN next undo, only when its undo stack is exactly as that step left it.
//! DOM-free, no imports.
//!
//!   rep.step_done(text, depth, label)   after a step finishes (a push on the app's undo stack) → posts edit.done
//!                                       `{ step, label, depth, kind: 'do' }`
//!   rep.undone(depth) / rep.redone(depth)   after the app's own undo / redo → posts edit.done kind 'undo' / 'redo'
//!   rep.on_message(type, data, …)       answers 'undo.probe' → `{ depth, step, label }` and 'undo.run' → `{ ok }`;
//!                                       anything else none
//!
//! Step ids are kept beside the stack depth. If the depth is not what the reporter last saw (a step it was never told
//! about, an undo it did not see), the top step is "unknown", the probe says so and Studio does not run the undo.
//! Nothing is forced. `undo-hook.js` is the app's end: [`UndoHook`] wraps the reporter with the `running` flag that
//! keeps an undo the reporter itself asked for from being reported twice.

use crate::js;
use crate::jv;
use serde_json::Value;

/// The data of an `edit.done` event (`{ step, label, depth, kind }`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoDone {
    pub step: String,
    pub label: String,
    pub depth: usize,
    /// "do", "undo" or "redo".
    pub kind: &'static str,
}

impl UndoDone {
    pub fn to_json(&self) -> Value {
        jv::obj(vec![
            ("step", self.step.as_str().into()),
            ("label", self.label.as_str().into()),
            ("depth", jv::unum(self.depth)),
            ("kind", self.kind.into()),
        ])
    }
}

/// The answer to an `undo.probe` / `undo.run` message, with the event it posts on a successful run.
#[derive(Clone, Debug, PartialEq)]
pub struct UndoMessage {
    pub reply: Value,
    pub posted: Option<UndoDone>,
}

/// `makeUndoReporter`: the reporter's state.
#[derive(Clone, Debug)]
pub struct UndoReporter {
    seq: u32,
    ids: Vec<String>,
    seen: usize,
}

impl UndoReporter {
    /// A reporter over an undo stack of `depth` entries.
    pub fn new(depth: usize) -> UndoReporter {
        UndoReporter { seq: 0, ids: Vec::new(), seen: depth }
    }
    /// `top()`: the id of the top step when the stack is exactly as the reporter last saw it.
    pub fn top(&self, depth: usize) -> Option<String> {
        if depth == self.seen && self.ids.len() == self.seen {
            self.seen.checked_sub(1).and_then(|i| self.ids.get(i)).cloned()
        } else {
            None
        }
    }
    fn next_seq(&mut self) -> String {
        self.seq = self.seq.saturating_add(1);
        format!("?{}", self.seq)
    }
    fn sync(&mut self, depth: usize) {
        while self.ids.len() > depth {
            self.ids.pop();
        }
        while self.ids.len() < depth {
            let n = self.next_seq();
            self.ids.push(n);
        }
    }
    /// `stepDone(text)`: a step finished; `depth` is the stack's depth now, `label` the app's fallback words.
    pub fn step_done(&mut self, text: &str, depth: usize, label: &str) -> UndoDone {
        self.seq = self.seq.saturating_add(1);
        let step = format!("s{}", self.seq);
        let target = depth.saturating_sub(1);
        while self.ids.len() > target {
            self.ids.pop();
        }
        while self.ids.len() < target {
            let n = self.next_seq();
            self.ids.push(n);
        }
        self.ids.push(step.clone());
        self.seen = depth;
        let words = if !text.is_empty() {
            text.to_string()
        } else if !label.is_empty() {
            label.to_string()
        } else {
            String::new()
        };
        UndoDone { step, label: words, depth, kind: "do" }
    }
    /// `undone()`: the app undid one step; `depth` is the stack's depth now.
    pub fn undone(&mut self, depth: usize) -> UndoDone {
        self.sync(depth);
        self.seen = depth;
        let step = self.seen.checked_sub(1).and_then(|i| self.ids.get(i)).cloned().unwrap_or_default();
        UndoDone { step, label: String::new(), depth, kind: "undo" }
    }
    /// `redone()`: the app redid one step; `depth` is the stack's depth now.
    pub fn redone(&mut self, depth: usize) -> UndoDone {
        self.sync(depth);
        self.seen = depth;
        let step = self.seen.checked_sub(1).and_then(|i| self.ids.get(i)).cloned().unwrap_or_default();
        UndoDone { step, label: String::new(), depth, kind: "redo" }
    }
    /// `onMessage(type, data)` → the reply, or none for a type that is not ours. `undo_one` runs the app's own undo;
    /// `depth` and `label` read the stack and the top step's words.
    pub fn on_message(
        &mut self,
        kind: &str,
        data: Option<&Value>,
        depth: &dyn Fn() -> usize,
        label: &dyn Fn() -> String,
        undo_one: &mut dyn FnMut(),
    ) -> Option<UndoMessage> {
        if kind == "undo.probe" {
            let d = depth();
            let reply = jv::obj(vec![("depth", jv::unum(d)), ("step", self.top(d).unwrap_or_default().into()), ("label", label().into())]);
            return Some(UndoMessage { reply, posted: None });
        }
        if kind == "undo.run" {
            let t = self.top(depth());
            let asked = data.and_then(|d| d.get("step")).and_then(Value::as_str).filter(|s| !s.is_empty());
            let Some(t) = t else {
                return Some(UndoMessage { reply: jv::obj(vec![("ok", false.into()), ("why", "moved".into())]), posted: None });
            };
            if let Some(a) = asked
                && a != t
            {
                return Some(UndoMessage { reply: jv::obj(vec![("ok", false.into()), ("why", "moved".into())]), posted: None });
            }
            let before = depth();
            undo_one();
            if before.checked_sub(1) != Some(depth()) {
                return Some(UndoMessage { reply: jv::obj(vec![("ok", false.into()), ("why", "failed".into())]), posted: None });
            }
            self.ids.pop();
            self.seen = depth();
            let step = self.seen.checked_sub(1).and_then(|i| self.ids.get(i)).cloned().unwrap_or_default();
            let posted = UndoDone { step, label: String::new(), depth: self.seen, kind: "undo" };
            return Some(UndoMessage { reply: jv::obj(vec![("ok", true.into())]), posted: Some(posted) });
        }
        None
    }
}

/// `mountUndoHook`: the reporter plus the `running` flag of an undo it runs itself.
#[derive(Clone, Debug)]
pub struct UndoHook {
    pub reporter: UndoReporter,
    running: bool,
}

impl UndoHook {
    pub fn new(depth: usize) -> UndoHook {
        UndoHook { reporter: UndoReporter::new(depth), running: false }
    }
    /// `hist.push(part, label)`: a step finished → the event to post (none while an undo the hook runs is in flight).
    pub fn on_push(&mut self, depth: usize, text: &str, label: &str) -> Option<UndoDone> {
        if self.running {
            return None;
        }
        Some(self.reporter.step_done(text, depth, label))
    }
    /// `hist.undo(part)`: the app's own undo → the event to post.
    pub fn on_undo(&mut self, ok: bool, depth: usize) -> Option<UndoDone> {
        if ok && !self.running { Some(self.reporter.undone(depth)) } else { None }
    }
    /// `hist.redo(part)`: the app's own redo → the event to post.
    pub fn on_redo(&mut self, ok: bool, depth: usize) -> Option<UndoDone> {
        if ok { Some(self.reporter.redone(depth)) } else { None }
    }
    /// `rep.onMessage`: with the hook's own undo (the same path as Ctrl+Z) run with `running` set around it. The
    /// callback receives the hook, so the app's undo path can call [`UndoHook::on_undo`] and see it is skipped.
    pub fn on_message(
        &mut self,
        kind: &str,
        data: Option<&Value>,
        depth: &dyn Fn() -> usize,
        label: &dyn Fn() -> String,
        undo_one: &mut dyn FnMut(&mut UndoHook),
    ) -> Option<UndoMessage> {
        if kind == "undo.probe" {
            let d = depth();
            let reply =
                jv::obj(vec![("depth", jv::unum(d)), ("step", self.reporter.top(d).unwrap_or_default().into()), ("label", label().into())]);
            return Some(UndoMessage { reply, posted: None });
        }
        if kind == "undo.run" {
            let Some(t) = self.reporter.top(depth()) else {
                return Some(UndoMessage { reply: jv::obj(vec![("ok", false.into()), ("why", "moved".into())]), posted: None });
            };
            let asked = data.and_then(|d| d.get("step")).and_then(Value::as_str).filter(|s| !s.is_empty());
            if let Some(a) = asked
                && a != t
            {
                return Some(UndoMessage { reply: jv::obj(vec![("ok", false.into()), ("why", "moved".into())]), posted: None });
            }
            let before = depth();
            self.running = true;
            undo_one(self);
            self.running = false;
            if before.checked_sub(1) != Some(depth()) {
                return Some(UndoMessage { reply: jv::obj(vec![("ok", false.into()), ("why", "failed".into())]), posted: None });
            }
            self.reporter.ids.pop();
            self.reporter.seen = depth();
            let step = self.reporter.seen.checked_sub(1).and_then(|i| self.reporter.ids.get(i)).cloned().unwrap_or_default();
            let posted = UndoDone { step, label: String::new(), depth: self.reporter.seen, kind: "undo" };
            return Some(UndoMessage { reply: jv::obj(vec![("ok", true.into())]), posted: Some(posted) });
        }
        None
    }
    /// Is an undo the hook asked for in flight?
    pub fn running(&self) -> bool {
        self.running
    }
    /// The JS helper `String(x ?? '')` for a `step` field: kept here so callers do not reach into `js`.
    pub fn string_field(v: Option<&Value>) -> String {
        js::str_of(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_probe_and_run() {
        let mut r = UndoReporter::new(0);
        let done = r.step_done("Place pump", 1, "fallback");
        assert_eq!((done.step.as_str(), done.label.as_str(), done.depth, done.kind), ("s1", "Place pump", 1, "do"));
        // a second step
        let done = r.step_done("", 2, "fallback");
        assert_eq!((done.step.as_str(), done.label.as_str()), ("s2", "fallback"));
        let depth = std::cell::Cell::new(2usize);
        let label = || "Place pump".to_string();
        let depth_f = || depth.get();
        let mut undo = || {
            depth.set(depth.get().saturating_sub(1));
        };
        let probe = r.on_message("undo.probe", None, &depth_f, &label, &mut undo).expect("probe");
        assert_eq!(probe.reply, serde_json::json!({"depth":2,"step":"s2","label":"Place pump"}));
        assert!(probe.posted.is_none());
        // a different step asked for: moved
        let run = r.on_message("undo.run", Some(&serde_json::json!({"step":"s1"})), &depth_f, &label, &mut undo).expect("run");
        assert_eq!(run.reply, serde_json::json!({"ok":false,"why":"moved"}));
        // the top step: run it; the depth falls by one and the event posts the step now on top
        let run = r.on_message("undo.run", Some(&serde_json::json!({"step":"s2"})), &depth_f, &label, &mut undo).expect("run");
        assert_eq!(run.reply, serde_json::json!({"ok":true}));
        assert_eq!(run.posted, Some(UndoDone { step: "s1".into(), label: String::new(), depth: 1, kind: "undo" }));
        // an undo that did not move the depth is failed
        let depth2 = std::cell::Cell::new(1usize);
        let d2 = || depth2.get();
        let mut undo2 = || {};
        let run = r.on_message("undo.run", None, &d2, &label, &mut undo2).expect("run");
        assert_eq!(run.reply, serde_json::json!({"ok":false,"why":"failed"}));
        // the app's own undo / redo
        let done = r.undone(0);
        assert_eq!((done.depth, done.kind, done.step.as_str()), (0, "undo", ""));
        let done = r.redone(1);
        assert_eq!((done.depth, done.kind), (1, "redo"));
        assert!(done.step.starts_with('?') || done.step == "s1");
        // a type that is not ours
        assert!(r.on_message("other", None, &d2, &label, &mut undo2).is_none());
    }

    #[test]
    fn a_depth_the_reporter_did_not_see_is_moved() {
        let mut r = UndoReporter::new(0);
        let _ = r.step_done("a", 1, "");
        // someone pushed without telling the reporter: top is unknown
        let depth = std::cell::Cell::new(2usize);
        let d = || depth.get();
        let label = || String::new();
        let mut undo = || {};
        let probe = r.on_message("undo.probe", None, &d, &label, &mut undo).expect("probe");
        assert_eq!(probe.reply.get("step").and_then(Value::as_str), Some(""));
        let run = r.on_message("undo.run", None, &d, &label, &mut undo).expect("run");
        assert_eq!(run.reply, serde_json::json!({"ok":false,"why":"moved"}));
        // after an undo the reporter did not see, sync fills the gap with unknown ids
        let done = r.undone(0);
        assert_eq!(done.step, "");
        let done = r.redone(2);
        assert_eq!(done.depth, 2);
        assert!(done.step.starts_with('?'));
    }

    #[test]
    fn the_hook_keeps_its_own_undo_from_being_reported_twice() {
        let mut h = UndoHook::new(0);
        let done = h.on_push(1, "Place", "").expect("pushed");
        assert_eq!(done.kind, "do");
        // its own undo runs the app's undo under `running`: the app's undo path sees on_undo skipped
        let depth = std::cell::Cell::new(1usize);
        let d = || depth.get();
        let label = || String::new();
        let mut skipped = false;
        let mut undo = |hook: &mut UndoHook| {
            depth.set(depth.get().saturating_sub(1));
            assert!(hook.running());
            skipped = hook.on_undo(true, 0).is_none();
            assert!(hook.on_push(0, "", "").is_none());
        };
        let run = h.on_message("undo.run", None, &d, &label, &mut undo).expect("run");
        assert_eq!(run.reply, serde_json::json!({"ok":true}));
        assert!(skipped);
        assert!(!h.running());
        // the app's own undo and redo outside a run are reported
        assert!(h.on_undo(true, 0).is_some());
        assert!(h.on_undo(false, 0).is_none());
        assert!(h.on_redo(true, 1).is_some());
        assert!(h.on_push(2, "Next", "").is_some());
    }
}
