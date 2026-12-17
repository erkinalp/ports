//! `undo-report.js` — the app side of the project-level undo (MarkupCraft 0.8 round 4, EG.77). A window tells Studio each
//! step it finishes, and answers Studio's probe and run for ITS OWN next undo, only when its undo stack is exactly as
//! that step left it. DOM-free, no imports.
//!
//!   let rep = UndoReporter::new(depth, post, undo_one, label);
//!   rep.step_done("Place pump")   after a step finishes (a push on the app's undo stack) → posts edit.done
//!                                 { step, label, depth, kind: "do" }
//!   rep.undone() / rep.redone()   after the app's own undo / redo (by hand or by us) → posts edit.done kind undo/redo
//!   rep.on_message("undo.probe", None) → { depth, step, label }
//!   rep.on_message("undo.run", data) → { ok: true } | { ok: false, why: "moved" | "failed" }   (None for other types)
//!
//! Step ids are kept beside the stack depth. If the depth is not what the reporter last saw (a step it was never told
//! about, an undo it did not see), the top step is "unknown", the probe says so and Studio does not run the undo. Nothing
//! is forced.

use serde_json::{Value, json};

pub struct UndoReporter {
    depth: Box<dyn FnMut() -> usize>,
    post: Box<dyn FnMut(&str, Value)>,
    undo_one: Box<dyn FnMut()>,
    label: Box<dyn FnMut() -> String>,
    seq: u64,
    ids: Vec<String>,
    seen: usize,
}

impl UndoReporter {
    pub fn new(
        mut depth: Box<dyn FnMut() -> usize>,
        post: Box<dyn FnMut(&str, Value)>,
        undo_one: Box<dyn FnMut()>,
        label: Box<dyn FnMut() -> String>,
    ) -> Self {
        let seen = depth();
        Self { depth, post, undo_one, label, seq: 0, ids: Vec::new(), seen }
    }

    fn top(&mut self) -> Option<String> {
        let d = (self.depth)();
        if d == self.seen && self.ids.len() == self.seen && self.seen > 0 { self.ids.get(self.seen - 1).cloned() } else { None }
    }

    fn sync(&mut self) {
        let d = (self.depth)();
        while self.ids.len() > d {
            self.ids.pop();
        }
        while self.ids.len() < d {
            self.seq += 1;
            self.ids.push(format!("?{}", self.seq));
        }
    }

    fn last_step(&self, d: usize) -> String {
        if d == 0 { String::new() } else { self.ids.get(d - 1).cloned().unwrap_or_default() }
    }

    /// After a step finishes (a push on the app's undo stack) → posts edit.done and returns the step id.
    pub fn step_done(&mut self, text: &str) -> String {
        let d = (self.depth)();
        self.seq += 1;
        let step = format!("s{}", self.seq);
        let target = d.saturating_sub(1);
        while self.ids.len() > target {
            self.ids.pop();
        }
        while self.ids.len() < target {
            self.seq += 1;
            self.ids.push(format!("?{}", self.seq));
        }
        self.ids.push(step.clone());
        self.seen = d;
        let lab = if text.is_empty() { (self.label)() } else { text.to_string() };
        (self.post)("edit.done", json!({ "step": step, "label": lab, "depth": d, "kind": "do" }));
        step
    }

    /// After the app's own undo.
    pub fn undone(&mut self) {
        self.sync();
        let d = (self.depth)();
        self.seen = d;
        let step = self.last_step(d);
        (self.post)("edit.done", json!({ "step": step, "label": "", "depth": d, "kind": "undo" }));
    }

    /// After the app's own redo.
    pub fn redone(&mut self) {
        self.sync();
        let d = (self.depth)();
        self.seen = d;
        let step = self.last_step(d);
        (self.post)("edit.done", json!({ "step": step, "label": "", "depth": d, "kind": "redo" }));
    }

    /// `undo.probe` → { depth, step, label }; `undo.run` → { ok } or { ok: false, why }; anything else → None.
    pub fn on_message(&mut self, ty: &str, data: Option<&Value>) -> Option<Value> {
        if ty == "undo.probe" {
            let d = (self.depth)();
            let step = self.top().unwrap_or_default();
            return Some(json!({ "depth": d, "step": step, "label": (self.label)() }));
        }
        if ty == "undo.run" {
            let t = self.top();
            let want = data.and_then(|d| d.get("step")).and_then(Value::as_str).unwrap_or("");
            if t.is_none() || (!want.is_empty() && Some(want) != t.as_deref()) {
                return Some(json!({ "ok": false, "why": "moved" }));
            }
            let before = (self.depth)();
            (self.undo_one)();
            if (self.depth)() != before.saturating_sub(1) {
                return Some(json!({ "ok": false, "why": "failed" }));
            }
            self.ids.pop();
            let d = (self.depth)();
            self.seen = d;
            let step = self.last_step(d);
            (self.post)("edit.done", json!({ "step": step, "label": "", "depth": d, "kind": "undo" }));
            return Some(json!({ "ok": true }));
        }
        None
    }
}
