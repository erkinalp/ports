//! undo-report.js (EG.77) — the app side of the project-level undo: a window tells Studio each step it finishes, and
//! answers Studio's probe and run for its own next undo, only when its undo stack is exactly as that step left it.
//! DOM-free. Ported from `modelcraft-v0.14.0/app/undo-report.js`: makeUndoReporter (stepDone, undone, redone, onMessage
//! for 'undo.probe' and 'undo.run'); step ids are kept beside the stack depth, and a depth the reporter was not told about
//! makes the top step unknown so the probe says so and Studio does not run the undo.

use serde_json::{Value, json};

fn js_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// One reporter: `depth` the app's undo stack length, `post` the channel, `undoOne` the app's undo, `label` the next
/// step's name when none is given.
pub struct UndoReporter {
    depth: Box<dyn FnMut() -> usize>,
    post: Box<dyn FnMut(&str, Value)>,
    undo_one: Box<dyn FnMut()>,
    label: Box<dyn Fn() -> String>,
    seq: u64,
    ids: Vec<String>,
    seen: usize,
}

impl UndoReporter {
    pub fn new(
        mut depth: Box<dyn FnMut() -> usize>,
        post: Box<dyn FnMut(&str, Value)>,
        undo_one: Box<dyn FnMut()>,
        label: Box<dyn Fn() -> String>,
    ) -> UndoReporter {
        let seen = depth();
        UndoReporter { depth, post, undo_one, label, seq: 0, ids: Vec::new(), seen }
    }
    fn top(&mut self) -> Option<String> {
        let d = (self.depth)();
        if d == self.seen && self.ids.len() == self.seen { self.seen.checked_sub(1).and_then(|i| self.ids.get(i).cloned()) } else { None }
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

    /// Call after a step finishes (a push on the app's undo stack): posts `edit.done` kind 'do'.
    pub fn step_done(&mut self, text: &str) -> String {
        self.seq += 1;
        let step = format!("s{}", self.seq);
        let d = (self.depth)();
        while self.ids.len() > d.saturating_sub(1) {
            self.ids.pop();
        }
        while self.ids.len() < d.saturating_sub(1) {
            self.seq += 1;
            self.ids.push(format!("?{}", self.seq));
        }
        self.ids.push(step.clone());
        self.seen = d;
        let label = if !text.is_empty() { text.to_string() } else { (self.label)() };
        let dd = (self.depth)();
        (self.post)("edit.done", json!({"step": step, "label": label, "depth": dd, "kind": "do"}));
        step
    }
    /// Call after the app's own undo: posts `edit.done` kind 'undo'.
    pub fn undone(&mut self) {
        self.sync();
        let d = (self.depth)();
        self.seen = d;
        let step = self.seen.checked_sub(1).and_then(|i| self.ids.get(i).cloned()).unwrap_or_default();
        (self.post)("edit.done", json!({"step": step, "label": "", "depth": d, "kind": "undo"}));
    }
    /// Call after the app's own redo: posts `edit.done` kind 'redo'.
    pub fn redone(&mut self) {
        self.sync();
        let d = (self.depth)();
        self.seen = d;
        let step = self.seen.checked_sub(1).and_then(|i| self.ids.get(i).cloned()).unwrap_or_default();
        (self.post)("edit.done", json!({"step": step, "label": "", "depth": d, "kind": "redo"}));
    }
    /// Answers 'undo.probe' → {depth, step, label} and 'undo.run' → {ok}; anything else None.
    pub fn on_message(&mut self, typ: &str, data: Option<&Value>) -> Option<Value> {
        if typ == "undo.probe" {
            let d = (self.depth)();
            let t = self.top().unwrap_or_default();
            let l = (self.label)();
            return Some(json!({"depth": d, "step": t, "label": l}));
        }
        if typ == "undo.run" {
            let t = self.top();
            let wanted = data.and_then(|d| d.get("step")).filter(|v| js_truthy(v));
            let moved = match &t {
                None => true,
                Some(tt) => match wanted {
                    Some(w) => w.as_str() != Some(tt.as_str()),
                    None => false,
                },
            };
            if moved {
                return Some(json!({"ok": false, "why": "moved"}));
            }
            let before = (self.depth)() as i64;
            (self.undo_one)();
            if (self.depth)() as i64 != before - 1 {
                return Some(json!({"ok": false, "why": "failed"}));
            }
            self.ids.pop();
            let d = (self.depth)();
            self.seen = d;
            let step = self.seen.checked_sub(1).and_then(|i| self.ids.get(i).cloned()).unwrap_or_default();
            (self.post)("edit.done", json!({"step": step, "label": "", "depth": d, "kind": "undo"}));
            return Some(json!({"ok": true}));
        }
        None
    }
}
