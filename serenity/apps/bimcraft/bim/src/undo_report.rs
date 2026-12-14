//! undo-report.js — the app side of the project-level undo (EG.77; the JavaScript 0.14.0 `app/undo-report.js`). A
//! window tells Studio each step it finishes, and answers Studio's probe and run for ITS own next undo, only when its
//! undo stack is exactly as that step left it. Step ids are kept beside the stack depth. If the depth is not what the
//! reporter last saw (a step it was never told about, an undo it did not see), the top step is "unknown", the probe
//! says so and Studio does not run the undo. Nothing is forced. DOM-free, no imports.
//!
//! The Rust port keeps the same state machine; the page's event dispatch and the Studio channel stay in the UI.

/// A finished step as `edit.done` carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditDone {
    pub step: String,
    pub label: String,
    pub depth: usize,
    /// "do", "undo" or "redo"
    pub kind: &'static str,
}

/// The answer to `undo.probe`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    pub depth: usize,
    pub step: String,
    pub label: String,
}

/// The answer to `undo.run`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunReply {
    Ok { event: EditDone },
    /// `why` is "moved" or "failed", as the JS returns it
    Refused { why: &'static str },
}

/// The reporter: ids[k] is the step id of the stack's entry k (0-based), for the depths this reporter saw.
#[derive(Debug, Clone)]
pub struct UndoReporter {
    seq: u64,
    ids: Vec<String>,
    seen: usize,
}

impl UndoReporter {
    /// `makeUndoReporter` starts at the current stack depth.
    pub fn new(depth: usize) -> UndoReporter {
        UndoReporter { seq: 0, ids: Vec::new(), seen: depth }
    }

    /// The step id of the top entry, only when the depth is exactly what this reporter last saw.
    pub fn top(&self, depth: usize) -> Option<&str> {
        if depth == self.seen && self.ids.len() == self.seen {
            if self.seen == 0 {
                None
            } else {
                self.ids.get(self.seen.saturating_sub(1)).map(String::as_str)
            }
        } else {
            None
        }
    }

    fn next_id(&mut self) -> String {
        self.seq = self.seq.saturating_add(1);
        format!("s{}", self.seq)
    }

    fn unknown_id(&mut self) -> String {
        self.seq = self.seq.saturating_add(1);
        format!("?{}", self.seq)
    }

    fn sync(&mut self, depth: usize) {
        while self.ids.len() > depth {
            self.ids.pop();
        }
        while self.ids.len() < depth {
            let id = self.unknown_id();
            self.ids.push(id);
        }
    }

    /// Call after a step finishes (a push on the app's undo stack): posts `edit.done` with kind 'do'. `text` is the
    /// step's text; when it is empty `fallback_label` (the app's `label()`) is used, as the JS `text || label() || ''`.
    pub fn step_done(&mut self, depth: usize, text: &str, fallback_label: &str) -> (String, EditDone) {
        let step = self.next_id();
        let target = depth.saturating_sub(1);
        while self.ids.len() > target {
            self.ids.pop();
        }
        while self.ids.len() < target {
            let id = self.unknown_id();
            self.ids.push(id);
        }
        self.ids.push(step.clone());
        self.seen = depth;
        let label = if !text.is_empty() {
            text.to_string()
        } else if !fallback_label.is_empty() {
            fallback_label.to_string()
        } else {
            String::new()
        };
        let event = EditDone { step: step.clone(), label, depth, kind: "do" };
        (step, event)
    }

    /// Call after the app's own undo (by hand or by Studio).
    pub fn undone(&mut self, depth: usize) -> EditDone {
        self.sync(depth);
        self.seen = depth;
        let step = if depth == 0 { String::new() } else { self.ids.get(depth.saturating_sub(1)).cloned().unwrap_or_default() };
        EditDone { step, label: String::new(), depth, kind: "undo" }
    }

    /// Call after the app's own redo.
    pub fn redone(&mut self, depth: usize) -> EditDone {
        self.sync(depth);
        self.seen = depth;
        let step = if depth == 0 { String::new() } else { self.ids.get(depth.saturating_sub(1)).cloned().unwrap_or_default() };
        EditDone { step, label: String::new(), depth, kind: "redo" }
    }

    /// Answer `undo.probe`: `depth` is the live stack depth, `label` the app's label function.
    pub fn probe(&self, depth: usize, label: &str) -> Probe {
        Probe {
            depth,
            step: self.top(depth).unwrap_or("").to_string(),
            label: label.to_string(),
        }
    }

    /// Answer `undo.run`: `data_step` is the optional `data.step` the journal named (empty string counts as absent,
    /// as the JS `data && data.step && data.step !== t`). `undo_one` runs the app's undo and returns the stack depth
    /// afterwards. On success the top id is popped and an `edit.done` kind 'undo' is returned.
    pub fn run(&mut self, before: usize, data_step: Option<&str>, undo_one: impl FnOnce() -> usize) -> RunReply {
        let top = self.top(before).map(str::to_string);
        let Some(t) = top else { return RunReply::Refused { why: "moved" } };
        if let Some(s) = data_step.filter(|s| !s.is_empty())
            && s != t
        {
            return RunReply::Refused { why: "moved" };
        }
        let after = undo_one();
        if before.checked_sub(1) != Some(after) {
            return RunReply::Refused { why: "failed" };
        }
        self.ids.pop();
        self.seen = after;
        let step = if after == 0 { String::new() } else { self.ids.get(after.saturating_sub(1)).cloned().unwrap_or_default() };
        RunReply::Ok { event: EditDone { step, label: String::new(), depth: after, kind: "undo" } }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_probe_and_run() {
        let mut stack: Vec<&str> = Vec::new();
        let mut r = UndoReporter::new(0);
        stack.push("a");
        let (step, ev) = r.step_done(stack.len(), "Place pump", "");
        assert_eq!(step, "s1");
        assert_eq!(ev, EditDone { step: "s1".into(), label: "Place pump".into(), depth: 1, kind: "do" });
        stack.push("b");
        let (step2, ev2) = r.step_done(stack.len(), "", "Draw wall");
        assert_eq!(step2, "s2");
        assert_eq!(ev2.label, "Draw wall");
        let p = r.probe(stack.len(), "Draw wall");
        assert_eq!(p, Probe { depth: 2, step: "s2".into(), label: "Draw wall".into() });
        // the app's own undo (not announced): probe says moved
        stack.pop();
        let p = r.probe(stack.len(), "");
        assert_eq!(p.step, "");
        // a step the reporter did not see (depth two past seen)
        stack.push("x");
        stack.push("y");
        assert!(matches!(r.run(stack.len(), None, || stack.len()), RunReply::Refused { why: "moved" }));
        let mut r = UndoReporter::new(0);
        stack.clear();
        stack.push("a");
        let _ = r.step_done(1, "one", "");
        stack.push("b");
        let _ = r.step_done(2, "two", "");
        // naming another step is moved
        assert!(matches!(r.run(2, Some("s1"), || 1), RunReply::Refused { why: "moved" }));
        // an undo that leaves the wrong depth is failed
        assert!(matches!(r.run(2, None, || 2), RunReply::Refused { why: "failed" }));
        // a good run pops and emits edit.done undo
        let reply = r.run(
            2,
            Some("s2"),
            || {
                stack.pop();
                stack.len()
            },
        );
        match reply {
            RunReply::Ok { event } => {
                assert_eq!(event, EditDone { step: "s1".into(), label: String::new(), depth: 1, kind: "undo" });
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(r.probe(1, "").step, "s1");
    }

    #[test]
    fn own_undo_and_redo() {
        let mut r = UndoReporter::new(0);
        let _ = r.step_done(1, "one", "");
        let e = r.undone(0);
        assert_eq!(e, EditDone { step: String::new(), label: String::new(), depth: 0, kind: "undo" });
        let e = r.redone(1);
        assert_eq!(e.step, "?2");
        assert_eq!(e.kind, "redo");
    }
}
