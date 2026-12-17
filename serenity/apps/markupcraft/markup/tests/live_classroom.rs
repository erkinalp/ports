//! `live-classroom.js` host-free wire helpers against the JS module's answers.

use cc_markup::json::stringify;
use cc_markup::live_classroom::*;
use serde_json::json;

#[test]
fn classroom_wire_and_ago_follow_the_js() {
    let b = json!([1, 2, 3]);
    assert_eq!(
        stringify(&wire_op("s2", "s", "ed", &b, Some(&json!("x1")))),
        stringify(&json!({"op":"cls","r":"s2","d":"s","k":"ed","b":[1,2,3],"x":"x1"}))
    );
    assert_eq!(stringify(&wire_op("s2", "t", "", &b, None)), stringify(&json!({"op":"cls","r":"s2","d":"t","k":"","b":[1,2,3]})));
    assert!(is_cls_op(Some(&json!({"op":"cls","r":"s1"}))));
    assert!(!is_cls_op(Some(&json!({"op":"ed"}))));
    assert_eq!(room_of(12.0), "s12");
    let good = json!([{"op":"cls","r":"s1","d":"s","k":"ed","b":[1]}]);
    assert_eq!(check_wire_ops(&good), None);
    assert_eq!(check_wire_ops(&json!([])), Some("malformed"));
    assert_eq!(check_wire_ops(&json!([{"op":"cls","r":"x1","d":"s","k":"ed","b":[1]}])), Some("malformed"));
    assert_eq!(check_wire_ops(&json!([{"op":"cls","r":"s1","d":"q","k":"ed","b":[1]}])), Some("malformed"));
    assert_eq!(check_wire_ops(&json!([{"op":"cls","r":"s1","d":"s","k":"abc","b":[1]}])), Some("malformed"));
    assert_eq!(check_wire_ops(&json!([{"op":"cls","r":"s1","d":"s","k":"ed","b":{"length": 921601}}])), Some("too big"));
    assert_eq!(ago_parts(1000.0), ("live.cr.ago.s".into(), 1.0));
    assert_eq!(ago_parts(120000.0), ("live.cr.ago.m".into(), 2.0));
    assert_eq!(ago_parts(7200000.0), ("live.cr.ago.h".into(), 2.0));
}
