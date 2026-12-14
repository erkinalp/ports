//! undo-report.js — the app side of the project-level undo (EG.77, protocol only, DOM-free): a window tells Studio each
//! step it finishes and answers Studio's probe and run for ITS OWN next undo, only when its undo stack is exactly as
//! that step left it. The host supplies the stack depth and the undo action; this module keeps the step ids and the
//! event/reply payloads (the JS uses closures for `depth`, `post`, `undoOne` and `label`).

use serde_json::{Value, json};

/// `makeUndoReporter({ depth, post, undoOne, label })`'s state.
#[derive(Clone, Debug)]
pub struct UndoReporter {
    seq: u64,
    ids: Vec<String>,
    seen: usize,
}
impl UndoReporter {
    /// A reporter that saw `depth` steps at the start.
    pub fn new(depth: usize) -> UndoReporter {
        UndoReporter { seq: 0, ids: Vec::new(), seen: depth }
    }
    fn top(&self, depth: usize) -> Option<String> {
        if depth == self.seen && self.ids.len() == self.seen { self.ids.get(self.seen.wrapping_sub(1)).cloned() } else { None }
    }
    fn sync(&mut self, depth: usize) {
        while self.ids.len() > depth {
            self.ids.pop();
        }
        while self.ids.len() < depth {
            self.seq += 1;
            self.ids.push(format!("?{}", self.seq));
        }
    }
    fn next_seq(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }
    /// `stepDone(text)` → `(step id, edit.done data)` where data is `{ step, label, depth, kind: 'do' }`.
    pub fn step_done(&mut self, depth: usize, text: &str, fallback_label: &str) -> (String, Value) {
        let step = format!("s{}", self.next_seq());
        while self.ids.len() > depth.saturating_sub(1) {
            self.ids.pop();
        }
        while self.ids.len() < depth.saturating_sub(1) {
            self.seq += 1;
            self.ids.push(format!("?{}", self.seq));
        }
        self.ids.push(step.clone());
        self.seen = depth;
        let label = if text.is_empty() { fallback_label.to_string() } else { text.to_string() };
        (step.clone(), json!({ "step": step, "label": label, "depth": depth, "kind": "do" }))
    }
    /// `undone()` → edit.done data with kind `undo`.
    pub fn undone(&mut self, depth: usize) -> Value {
        self.sync(depth);
        self.seen = depth;
        let step = self.ids.get(depth.wrapping_sub(1)).cloned().unwrap_or_default();
        json!({ "step": step, "label": "", "depth": depth, "kind": "undo" })
    }
    /// `redone()` → edit.done data with kind `redo`.
    pub fn redone(&mut self, depth: usize) -> Value {
        self.sync(depth);
        self.seen = depth;
        let step = self.ids.get(depth.wrapping_sub(1)).cloned().unwrap_or_default();
        json!({ "step": step, "label": "", "depth": depth, "kind": "redo" })
    }
    /// `onMessage('undo.probe', …)` → `{ depth, step, label }` (empty step when the top is unknown/moved).
    pub fn probe(&self, depth: usize, label: &str) -> Value {
        let step = self.top(depth).unwrap_or_default();
        json!({ "depth": depth, "step": step, "label": label })
    }
    /// `onMessage('undo.run', data)` → `{ ok }` or `{ ok: false, why }`; calls `undo_one` when allowed.
    pub fn run(&mut self, depth: &mut usize, data_step: Option<&str>, undo_one: &mut dyn FnMut(&mut usize)) -> Value {
        let Some(t) = self.top(*depth) else {
            return json!({ "ok": false, "why": "moved" });
        };
        if let Some(ds) = data_step
            && !ds.is_empty()
            && ds != t
        {
            return json!({ "ok": false, "why": "moved" });
        }
        let before = *depth;
        undo_one(depth);
        if *depth + 1 != before {
            return json!({ "ok": false, "why": "failed" });
        }
        self.ids.pop();
        self.seen = *depth;
        let step = self.ids.get(self.seen.wrapping_sub(1)).cloned().unwrap_or_default();
        json!({ "ok": true, "posted": { "step": step, "label": "", "depth": self.seen, "kind": "undo" } })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steps_probe_and_run() {
        let mut r = UndoReporter::new(0);
        let (step, ev) = r.step_done(1, "Place pump", "");
        assert_eq!(step, "s1");
        assert_eq!(ev["label"], json!("Place pump"));
        assert_eq!(ev["depth"], json!(1));
        let p = r.probe(1, "Place pump");
        assert_eq!(p["step"], json!("s1"));
        let mut depth = 1usize;
        let res = r.run(&mut depth, Some("s1"), &mut |d| {
            *d = 0;
        });
        assert_eq!(res["ok"], json!(true));
        assert_eq!(depth, 0);
        // an unknown depth is moved and never forces an undo
        let p2 = r.probe(2, "");
        assert_eq!(p2["step"], json!(""));
        let mut d2 = 2usize;
        let r2 = r.run(&mut d2, None, &mut |_| {});
        assert_eq!(r2["ok"], json!(false));
        assert_eq!(r2["why"], json!("moved"));
        let mut r = UndoReporter::new(0);
        r.step_done(1, "A", "");
        let ev = r.undone(0);
        assert_eq!(ev["kind"], json!("undo"));
        assert_eq!(ev["step"], json!(""));
        let ev = r.step_done(1, "A", "");
        let _ = ev;
        let mut d = 1usize;
        let _ = r.run(&mut d, None, &mut |dd: &mut usize| {
            *dd = 0;
        });
        let ev = r.redone(1);
        assert_eq!(ev["kind"], json!("redo"));
    }
}
