//! `shell-mount.js` first-review probes.

use cc_markup::json::markup_from_value;
use cc_markup::shell_mount::{FIRST_REVIEW_PROBES, probe};
use serde_json::json;

#[test]
fn first_review_probes_answer_from_the_markups() {
    let note = markup_from_value(&json!({"type":"note","text":"n"}));
    let cloud = markup_from_value(&json!({"type":"cloud","rect":[0,0,10,10]}));
    let reply = markup_from_value(&json!({"type":"text","text":"r","replies":[{"text":"ok"}]}));
    assert_eq!(probe("mc-note", &[note.clone()], true), Some(true));
    assert_eq!(probe("mc-cloud", &[note.clone()], false), Some(false));
    assert_eq!(probe("mc-reply", &[reply.clone()], false), Some(true));
    assert_eq!(probe("mc-saved", &[note], true), Some(false));
    assert_eq!(probe("mc-saved", &[cloud], false), Some(true));
    assert_eq!(probe("nope", &[], false), None);
    assert_eq!(FIRST_REVIEW_PROBES[0], "mc-note");
}
