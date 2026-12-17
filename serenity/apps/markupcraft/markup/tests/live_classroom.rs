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

#[test]
fn class_store_tracks_rooms_snapshots_and_thumbs() {
    use cc_markup::live_classroom::ClassStore;
    let mut s = ClassStore::new(1000.0);
    assert!(s.on_ops("s1", &json!({"i":1,"ops":[{"a":1}]})));
    assert!(!s.on_ops("s1", &json!({"i":1,"ops":[{"a":1}]})));
    assert!(s.on_ops("s1", &json!({"i":3,"ops":[{"a":2}]})));
    let room = s.rooms.get("s1").unwrap();
    assert_eq!(room.gaps, 1);
    assert!(room.want_snap);
    assert!(room.last_edit == 1000.0);
    assert_eq!(s.on_teacher_ops("s1", &json!([{"t":1}])), 1);
    let p0 = json!({"id":"a","i":0,"of":2,"enc":"","upto":1,"tj":0,"data":[1,2]});
    assert!(s.on_snap_piece("s1", &p0).is_none());
    let p1 = json!({"id":"a","i":1,"of":2,"enc":"","upto":1,"tj":0,"data":[3,4]});
    let snap = s.on_snap_piece("s1", &p1).unwrap_or(serde_json::Value::Null);
    assert_eq!(snap.get("bytes"), Some(&json!([1, 2, 3, 4])));
    s.set_snapshot("s1", vec![9, 9], 1, 0);
    let copy = s.copy("s1");
    assert_eq!(copy.get("ops").and_then(serde_json::Value::as_array).map(|a| a.len()), Some(2));
    let img = json!([255, 216, 0, 0, 0, 0, 0, 0]);
    assert!(s.on_thumb("s1", &json!({"img": img, "w": 100, "h": 50})));
    assert!(!s.on_thumb("s1", &json!({"img": img, "w": 100, "h": 50})));
    assert_eq!(s.rooms.get("s1").unwrap().thumbs_dropped, 1);
    s.now += 3000.0;
    assert!(s.on_thumb("s1", &json!({"img": img, "w": 100, "h": 50})));
    s.forget("s1");
    assert!(s.copy("s1").is_null());
}

#[test]
fn marker_bytes_match_the_msgpack_map() {
    use cc_markup::live_classroom::{is_marker, marker_bytes};
    assert_eq!(marker_bytes(), vec![0x81, 0xa3, b'c', b'l', b's', 0x01]);
    assert!(is_marker(&marker_bytes()));
    assert!(!is_marker(&[0x81, 0xa3, b'c', b'l', b's', 0x02]));
    assert!(!is_marker(&[0x81, 0xa3, b'c', b'l', b's']));
    assert!(!is_marker(&[0x80]));
    assert!(!is_marker(&vec![0u8; 65]));
}
