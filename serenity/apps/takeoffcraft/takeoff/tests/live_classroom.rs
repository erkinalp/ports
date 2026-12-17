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

#[test]
fn the_teacher_store_keeps_copies_times_and_pictures() {
    let mut st = ClassStore::default();
    // a student's edit: counted, timed, kept, sized with pack(y).length
    assert!(st.on_ops("s7", Some(&json!({"i": 1, "ops": [1, 2, 3]})), 1000.0));
    let x = st.room("s7", 0.0, "");
    assert_eq!((x.edits, x.last_edit, x.seen_i, x.ops_bytes, x.gaps), (1.0, 1000.0, 1.0, 4.0, 0.0));
    assert!(!x.want_snap);
    assert!(!st.on_ops("s7", Some(&json!({"i": 1, "ops": []})), 1100.0), "a repeat is ignored");
    assert!(!st.on_ops("s7", Some(&json!({"i": 0, "ops": []})), 1100.0), "i must be positive");
    assert!(!st.on_ops("s7", Some(&json!({"i": 2})), 1100.0), "ops must be a list");
    // a gap in the numbers: counted, and a fresh snapshot is asked for
    assert!(st.on_ops("s7", Some(&json!({"i": 3, "ops": [4]})), 1200.0));
    let x = st.room("s7", 0.0, "");
    assert_eq!((x.seen_i, x.gaps, x.want_snap, x.edits), (3.0, 1.0, true, 2.0));
    // the teacher's own edit while helping: j counts them
    assert_eq!(st.on_teacher_ops("s7", &json!([9])), 1.0);
    assert_eq!(st.on_teacher_ops("s7", &json!([9])), 2.0);
    // a snapshot in two pieces: assembled when the last one comes in
    let a = json!({"id": "sn1", "i": 0, "of": 2, "enc": "gzip", "upto": 3, "tj": 1, "data": [97, 98]});
    let b = json!({"id": "sn1", "i": 1, "of": 2, "enc": "gzip", "upto": 3, "tj": 1, "data": [99, 100]});
    assert_eq!(st.on_snap_piece("s7", Some(&a)), None);
    let snap = st.on_snap_piece("s7", Some(&b)).unwrap_or(Value::Null);
    assert_eq!(snap, json!({"bytes": [97, 98, 99, 100], "enc": "gzip", "upto": 3.0, "tj": 1.0}));
    // a malformed piece is refused
    assert_eq!(st.on_snap_piece("s7", Some(&json!({"id": "x", "i": 2, "of": 2, "data": [1]}))), None);
    // the snapshot covers i <= 3 and the teacher's j <= 1: those edits go, later ones stay
    assert!(st.on_ops("s7", Some(&json!({"i": 4, "ops": [5]})), 1300.0));
    assert!(st.on_ops("s7", Some(&json!({"i": 5, "ops": [6]})), 1400.0));
    st.set_snapshot("s7", json!({"name": "Plan"}), 3.0, 1.0, 1500.0);
    let copy = st.copy("s7").unwrap_or(Value::Null);
    assert_eq!(copy.get("snap"), Some(&json!({"name": "Plan"})));
    let ops = copy.get("ops").and_then(Value::as_array).cloned().unwrap_or_default();
    assert_eq!(ops.len(), 3, "i=4, i=5 and teacher j=2 stay; i=1, i=3 and j=1 are in the snapshot");
    assert!(ops.contains(&json!([5])) && ops.contains(&json!([6])) && ops.contains(&json!([9])));
    let x = st.room("s7", 0.0, "");
    assert!(!x.want_snap && !x.big && x.snap_at == 1500.0);
    assert_eq!(x.ops_bytes, ops.iter().map(|o| cc_takeoff::msgpack_len::packed_len(o)).sum::<f64>());
    assert_eq!(st.copy("s8"), None, "no snapshot: nothing to copy");
    // pictures: JPEG/PNG/WebP only, 8..=32768 bytes, 2500 ms apart at least
    let png = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    assert!(st.on_thumb("s7", Some(&json!({"img": png, "w": 800, "h": 100})), 2000.0));
    let x = st.room("s7", 0.0, "");
    assert_eq!(x.thumbs, 1.0);
    assert_eq!(x.thumb.as_ref().and_then(|t| t.get("mime")).and_then(Value::as_str), Some("image/png"));
    assert_eq!(x.thumb.as_ref().and_then(|t| t.get("w")).and_then(Value::as_f64), Some(512.0), "w is capped at 512");
    assert!(!st.on_thumb("s7", Some(&json!({"img": png})), 3000.0), "too soon");
    assert_eq!(st.room("s7", 0.0, "").thumbs_dropped, 1.0);
    assert!(st.on_thumb("s7", Some(&json!({"img": png})), 4500.0), "after the gap");
    assert!(!st.on_thumb("s7", Some(&json!({"img": [1, 2, 3, 4, 5, 6, 7, 8]})), 9000.0), "unknown signature");
    assert!(!st.on_thumb("s7", Some(&json!({"img": [0xff, 0xd8, 1, 2, 3, 4, 5]})), 9000.0), "under 8 bytes");
    let big: Vec<u8> = std::iter::repeat_n(0xff, 32769).collect();
    let mut big2 = big.clone();
    big2[1] = 0xd8;
    assert!(!st.on_thumb("s7", Some(&json!({"img": big2})), 9000.0), "over 32 KiB");
    // forget / clear
    st.forget("s7");
    assert!(st.copy("s7").is_none());
    st.room("s9", 3.0, "Ann");
    assert_eq!(st.room("s9", 0.0, "").name, "Ann");
    st.clear();
    assert!(st.rooms.is_empty());
}
