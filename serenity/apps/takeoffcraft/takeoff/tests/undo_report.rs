//! The project-level undo reporter (`undo-report.js`, 0.8 EG.77) against the JS module's behaviour: the step ids, the
//! edit.done posts, the probe, the run (ok / moved / failed) and the app's own undo/redo.

use cc_takeoff::undo_report::UndoReporter;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

type Posts = Rc<RefCell<Vec<(String, Value)>>>;

fn reporter(depth: Rc<RefCell<usize>>, posts: Posts, label: &str, undo_one: Box<dyn FnMut()>) -> UndoReporter {
    let d = Rc::clone(&depth);
    let p = Rc::clone(&posts);
    let lab = label.to_string();
    UndoReporter::new(
        Box::new(move || *d.borrow()),
        Box::new(move |ty, data| p.borrow_mut().push((ty.to_string(), data))),
        undo_one,
        Box::new(move || lab.clone()),
    )
}

#[test]
fn the_reported_steps() {
    let depth = Rc::new(RefCell::new(0usize));
    let posts: Posts = Rc::new(RefCell::new(Vec::new()));
    let d_undo = Rc::clone(&depth);
    let mut rep = reporter(
        Rc::clone(&depth),
        Rc::clone(&posts),
        "Place pump",
        Box::new(move || {
            let mut d = d_undo.borrow_mut();
            *d = d.saturating_sub(1);
        }),
    );
    assert_eq!(rep.on_message("undo.probe", None), Some(json!({ "depth": 0, "step": "", "label": "Place pump" })));
    *depth.borrow_mut() = 1;
    assert_eq!(rep.step_done("Place pump"), "s1");
    assert_eq!(
        posts.borrow().last().cloned(),
        Some(("edit.done".to_string(), json!({ "step": "s1", "label": "Place pump", "depth": 1, "kind": "do" })))
    );
    assert_eq!(rep.on_message("undo.probe", None), Some(json!({ "depth": 1, "step": "s1", "label": "Place pump" })));
    assert_eq!(rep.on_message("undo.run", None), Some(json!({ "ok": true })));
    assert_eq!(*depth.borrow(), 0);
    assert_eq!(
        posts.borrow().last().cloned(),
        Some(("edit.done".to_string(), json!({ "step": "", "label": "", "depth": 0, "kind": "undo" })))
    );
    assert_eq!(rep.on_message("undo.probe", None), Some(json!({ "depth": 0, "step": "", "label": "Place pump" })));
    assert_eq!(rep.on_message("other", None), None);
    // a second step gets the next id
    *depth.borrow_mut() = 1;
    assert_eq!(rep.step_done("Next"), "s2");
    assert_eq!(posts.borrow().last().cloned().map(|x| x.1), Some(json!({ "step": "s2", "label": "Next", "depth": 1, "kind": "do" })));
    // the app's own undo and redo
    *depth.borrow_mut() = 0;
    rep.undone();
    assert_eq!(posts.borrow().last().cloned().map(|x| x.1), Some(json!({ "step": "", "label": "", "depth": 0, "kind": "undo" })));
    *depth.borrow_mut() = 1;
    rep.redone();
    assert_eq!(posts.borrow().last().cloned().map(|x| x.1), Some(json!({ "step": "?3", "label": "", "depth": 1, "kind": "redo" })));
    // a stack that moved under the reporter: the probe says so and the run refuses
    *depth.borrow_mut() = 3;
    assert_eq!(rep.on_message("undo.probe", None), Some(json!({ "depth": 3, "step": "", "label": "Place pump" })));
    assert_eq!(rep.on_message("undo.run", None), Some(json!({ "ok": false, "why": "moved" })));
}

#[test]
fn a_mismatched_or_failed_run() {
    let depth = Rc::new(RefCell::new(1usize));
    let posts: Posts = Rc::new(RefCell::new(Vec::new()));
    let mut rep = reporter(Rc::clone(&depth), Rc::clone(&posts), "L", Box::new(|| {}));
    assert_eq!(rep.step_done("One"), "s1");
    assert_eq!(rep.on_message("undo.run", Some(&json!({ "step": "s9" }))), Some(json!({ "ok": false, "why": "moved" })));
    assert_eq!(rep.on_message("undo.run", None), Some(json!({ "ok": false, "why": "failed" })));
}
