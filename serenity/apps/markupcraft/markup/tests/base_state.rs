//! `Store.base` + `tx.set_base` (`base-ui.js`'s page-content edits as one undo step): set, undo, redo, the empty state
//! removing the sheet, `drop_sheets`, and `Op::Base`'s kind / sheet.

use cc_markup::model::{Store, StoreError};
use serde_json::{Value, json};

fn base_o(store: &Store) -> Option<&Value> {
    store.base.get("f1:0")
}

#[test]
fn base_state_undo_redo() {
    let mut s = Store::new();
    assert!(s.base.is_empty());
    let st = json!({ "o": { "5": { "T": [1.0, 0.0, 0.0, 1.0, 10.0, 0.0] } }, "add": [] });
    let r: Result<(), StoreError> = s.change("Move page object", |tx| {
        tx.set_base("f1:0", Some(&st));
        Ok(())
    });
    assert!(r.is_ok());
    assert_eq!(base_o(&s), Some(&st));
    assert!(s.dirty_sheets.contains("f1:0"));
    let step = s.undo_stack.last().expect("a step");
    assert_eq!(step.label, "Move page object");
    assert_eq!(step.ops.first().map(|o| o.kind()), Some("base"));
    assert_eq!(step.ops.first().map(|o| o.sheet()), Some("f1:0"));
    // undo / redo
    assert_eq!(s.undo(), Some("Move page object".to_string()));
    assert!(s.base.is_empty());
    assert_eq!(s.redo(), Some("Move page object".to_string()));
    assert_eq!(base_o(&s), Some(&st));
    // an empty state removes the sheet; null too
    let r: Result<(), StoreError> = s.change("Put back", |tx| {
        tx.set_base("f1:0", Some(&json!({ "o": {}, "add": [] })));
        Ok(())
    });
    assert!(r.is_ok());
    assert!(s.base.is_empty());
    s.undo();
    assert_eq!(base_o(&s), Some(&st));
    let r: Result<(), StoreError> = s.change("Put page back", |tx| {
        tx.set_base("f1:0", None);
        Ok(())
    });
    assert!(r.is_ok());
    assert!(s.base.is_empty());
    // a second sheet's edits leave the first, and drop_sheets forgets a file's
    let st2 = json!({ "o": { "33": { "text": "Hi" } }, "add": [] });
    s.undo();
    let r: Result<(), StoreError> = s.change("Words", |tx| {
        tx.set_base("f2:1", Some(&st2));
        Ok(())
    });
    assert!(r.is_ok());
    assert_eq!(s.base.get("f1:0"), Some(&st));
    assert_eq!(s.base.get("f2:1"), Some(&st2));
    s.drop_sheets("f1:");
    assert!(s.base.get("f1:0").is_none());
    assert_eq!(s.base.get("f2:1"), Some(&st2));
    assert!(s.undo_stack.is_empty() && s.redo_stack.is_empty());
}
