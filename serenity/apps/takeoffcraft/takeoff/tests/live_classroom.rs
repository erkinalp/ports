//! `live-classroom.js`'s pure helpers against the JS module run under node: the limits, the wire envelope, the host's
//! checks and the "ago" words.

use cc_takeoff::jv;
use cc_takeoff::live_classroom::*;
use serde_json::{Value, json};

fn ok_op() -> Value {
    json!({"op": "cls", "r": "s7", "d": "s", "k": "sn", "b": [1, 2, 3]})
}

#[test]
fn the_classroom_helpers_follow_the_js() {
    assert_eq!(CLASS_VERSION, 1.0);
    assert_eq!((THUMB_EVERY, THUMB_MIN_GAP, THUMB_W, THUMB_H), (5000.0, 2500.0, 192.0, 120.0));
    assert_eq!((MAX_THUMB, MAX_COPY, CHUNK, SNAP_EVERY, OPS_KEEP), (32768.0, 3145728.0, 409600.0, 100.0, 1048576.0));
    // agoParts: the values node printed
    assert_eq!(ago_parts(0.0), ("live.cr.ago.s", 0.0));
    assert_eq!(ago_parts(89999.0), ("live.cr.ago.m", 2.0));
    assert_eq!(ago_parts(90000.0), ("live.cr.ago.m", 2.0));
    assert_eq!(ago_parts(5340000.0), ("live.cr.ago.m", 89.0));
    assert_eq!(ago_parts(53400000.0), ("live.cr.ago.h", 15.0));
    assert_eq!(ago_parts(-5.0), ("live.cr.ago.s", 0.0));
    // wireOp and isClsOp
    let o = wire_op("s7", "s", "snap", json!("abc"), None);
    assert_eq!(o.get("op"), Some(&json!("cls")));
    assert_eq!(o.get("r"), Some(&json!("s7")));
    assert_eq!(o.get("d"), Some(&json!("s")));
    assert_eq!(o.get("k"), Some(&json!("snap")));
    assert_eq!(o.get("b"), Some(&json!("abc")));
    assert_eq!(o.get("x"), None);
    let o2 = wire_op("s7", "t", "op", json!("abc"), Some("x1"));
    assert_eq!(o2.get("x"), Some(&json!("x1")));
    assert!(is_cls_op(Some(&json!({"op": "cls"}))));
    assert!(!is_cls_op(Some(&json!({"op": "x"}))));
    assert!(!is_cls_op(None));
    // checkWireOps: node's verdicts
    assert_eq!(check_wire_ops(Some(&json!([ok_op()]))), None);
    assert_eq!(check_wire_ops(Some(&json!([]))), Some("malformed"));
    let nine: Vec<Value> = std::iter::repeat_n(ok_op(), 9).collect();
    assert_eq!(check_wire_ops(Some(&json!(nine))), Some("malformed"));
    assert_eq!(check_wire_ops(Some(&json!([{"op": "cls", "r": "x7", "d": "s", "k": "sn", "b": [1]}]))), Some("malformed"));
    assert_eq!(check_wire_ops(Some(&json!([{"op": "cls", "r": "s7", "d": "u", "k": "sn", "b": [1]}]))), Some("malformed"));
    assert_eq!(check_wire_ops(Some(&json!([{"op": "cls", "r": "s7", "d": "s", "k": "abc", "b": [1]}]))), Some("malformed"));
    assert_eq!(check_wire_ops(Some(&json!([{"op": "cls", "r": "s7", "d": "s", "k": "sn", "b": "abc"}]))), Some("malformed"));
    assert_eq!(check_wire_ops(Some(&json!([{"op": "cls", "r": "s7", "d": "s", "k": "sn"}]))), Some("malformed"));
    assert_eq!(check_wire_ops(Some(&json!("x"))), Some("malformed"));
    let big: Vec<u8> = vec![0; 900 * 1024 + 1];
    assert_eq!(check_wire_ops(Some(&json!([{"op": "cls", "r": "s7", "d": "s", "k": "sn", "b": big}]))), Some("too big"));
    // the room key: s + 1..9 digits
    for r in ["s1", "s12", "s123456789"] {
        assert_eq!(check_wire_ops(Some(&json!([{"op": "cls", "r": r, "d": "s", "k": "sn", "b": [1]}]))), None, "{r}");
    }
    for r in ["s", "s1234567890", "S7", "s7a", ""] {
        assert_eq!(check_wire_ops(Some(&json!([{"op": "cls", "r": r, "d": "s", "k": "sn", "b": [1]}]))), Some("malformed"), "{r}");
    }
    assert_eq!(jv::str(o.get("op")), Some("cls"));
}
