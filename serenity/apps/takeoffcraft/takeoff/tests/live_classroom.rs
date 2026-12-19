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

#[test]
fn the_class_room_roster_lists_the_students_and_counts_them() {
    // others(): the host, this window, assistants (of) and gone peers are not students
    let peers = vec![
        (1.0, json!({"c": 1, "name": "Host", "role": "host", "state": "in"})),
        (2.0, json!({"c": 2, "name": "Me", "role": "editor", "state": "in"})),
        (3.0, json!({"c": 3, "name": "Bea", "role": "editor", "state": "in"})),
        (4.0, json!({"c": 4, "name": "Ai", "role": "assistant", "state": "in", "of": true})),
        (5.0, json!({"c": 5, "name": "Gone", "role": "editor", "state": "gone"})),
        (7.0, json!({"c": 7, "name": "Abe", "role": "editor", "state": "in"})),
    ];
    assert_eq!(others_of(&peers, 2.0).iter().map(|(c, _)| *c).collect::<Vec<f64>>(), vec![3.0, 7.0]);
    // the store has Bea's room: one edit at t=500 and a snapshot; her presence says she is in the class
    let mut st = ClassStore::default();
    assert!(st.on_ops("s3", Some(&json!({"i": 1, "ops": [1, 2]})), 500.0));
    st.set_snapshot("s3", json!({"name": "Bea's plan"}), 1.0, 0.0, 600.0);
    let presence = vec![(3.0, json!({"sp": "s1", "cls": {"ok": 1}})), (7.0, json!({"sp": "s1", "cls": {"ok": 0, "big": 1}}))];
    let rows = roster(&peers, &presence, &st.rooms, 2.0, "s3", true);
    assert_eq!(rows.iter().map(|r| r.name.as_str()).collect::<Vec<&str>>(), vec!["Abe", "Bea"], "sorted by name");
    let bea = &rows[1];
    assert_eq!((bea.r.as_str(), bea.c, bea.state), ("s3", 3.0, "in"));
    assert_eq!((bea.last_edit, bea.edits), (500.0, 1.0));
    assert!(bea.has_copy && bea.looking && bea.helping && !bea.big);
    assert!(bea.thumb.is_none());
    let abe = &rows[0];
    assert_eq!(abe.state, "joined");
    assert!(abe.big && !abe.has_copy && !abe.looking && !abe.helping, "cls.big marks a too-big snapshot");
    assert_eq!(counts(&rows), (1, 2), "one in the class of two");
    // a peer whose state is gone (not reaching others) would read as away; presence ok must be exactly 1
    let p2 = vec![(9.0, json!({"c": 9, "name": "Cy", "role": "editor", "state": "gone"}))];
    let mut st2 = ClassStore::default();
    st2.room("s9", 9.0, "Cy");
    let rows2 = roster(&p2, &[(9.0, json!({"cls": {"ok": 2}}))], &st2.rooms, 2.0, "s9", true);
    assert!(rows2.is_empty(), "gone peers are left out of others()");
    // start(): only the host, and only with no students
    assert_eq!(can_start("host", 0), Ok(()));
    assert_eq!(can_start("host", 2), Err("busy"));
    assert_eq!(can_start("editor", 0), Err("role"));
}

#[test]
fn the_wrapper_validates_wire_ops_and_knows_its_own_edits() {
    // isOwn: the x must be in this window's kept x's and the direction must be the one this window sends
    let op = json!({"op": "cls", "r": "s3", "d": "s", "k": "O", "b": [1, 2], "x": 7});
    assert!(is_own(Some(&op), &[5.0, 7.0], "s"));
    assert!(!is_own(Some(&op), &[5.0], "s"), "an unknown x is not ours");
    assert!(!is_own(Some(&op), &[7.0], "t"), "the other direction is not ours");
    assert!(!is_own(Some(&json!({"d": "s", "x": 0})), &[0.0], "s"), "x is truthy in the JS");
    assert!(!is_own(None, &[7.0], "s"));
    // validate: an ordinary session keeps class ops out of the model — they are judged by checkWireOps alone
    let ok = json!({"op": "cls", "r": "s7", "d": "s", "k": "sn", "b": [1, 2, 3]});
    assert_eq!(validate_ops(true, std::slice::from_ref(&ok), Some("app-ok".into())), None, "a valid class op is fine");
    let bad = json!({"op": "cls", "r": "x7", "d": "s", "k": "sn", "b": [1]});
    assert_eq!(validate_ops(true, std::slice::from_ref(&bad), Some("app-ok".into())), Some("malformed".to_string()));
    let big = json!({"op": "cls", "r": "s7", "d": "s", "k": "sn", "b": vec![0; 900 * 1024 + 1]});
    assert_eq!(validate_ops(false, &[big], Some("app-ok".into())), Some("too big".to_string()));
    // an ordinary list goes to the app's verdict; without one it is fine
    let plain = json!({"mark": 1});
    assert_eq!(validate_ops(true, std::slice::from_ref(&plain), Some("app-bad".into())), Some("app-bad".to_string()));
    assert_eq!(validate_ops(false, std::slice::from_ref(&plain), Some("app-bad".into())), Some("app-bad".to_string()));
    assert_eq!(validate_ops(true, std::slice::from_ref(&plain), None), None);
    assert_eq!(validate_ops(true, &[], Some("app-bad".into())), Some("app-bad".to_string()));
}

#[test]
fn a_students_payload_is_ingested_by_kind() {
    let mut st = ClassStore::default();
    // 'O': an edit is kept; the teacher looking in applies its ops; a repeat is refused
    let o1 = json!({"k": "O", "i": 1, "ops": [1, 2, 3]});
    assert_eq!(ingest(&mut st, "s3", 3.0, "Bea", &o1, "s3", 100.0), Ingest::Ops { applied: true, ask_snap: false });
    assert_eq!(st.room("s3", 0.0, "").edits, 1.0);
    assert_eq!(
        ingest(&mut st, "s3", 3.0, "Bea", &o1, "s9", 200.0),
        Ingest::Ops { applied: false, ask_snap: false },
        "kept, but not the room being looked at, and a repeat"
    );
    // an edit that takes the room over OPS_KEEP asks for a fresh snapshot
    let mut huge = json!({"k": "O", "i": 2, "ops": []});
    if let Some(o) = huge.as_object_mut() {
        let mut arr = Vec::new();
        for _ in 0..9000 {
            arr.push(serde_json::Value::String("x".repeat(120)));
        }
        o.insert("ops".into(), Value::Array(arr));
    }
    assert!(matches!(ingest(&mut st, "s3", 3.0, "Bea", &huge, "", 300.0), Ingest::Ops { ask_snap: true, .. }));
    // 'S': a snapshot in two pieces is assembled on the last
    let a = json!({"k": "S", "id": "sn1", "i": 0, "of": 2, "enc": "deflate", "upto": 2, "tj": 0, "data": [1, 2]});
    let b = json!({"k": "S", "id": "sn1", "i": 1, "of": 2, "enc": "deflate", "upto": 2, "tj": 0, "data": [3]});
    assert_eq!(ingest(&mut st, "s3", 3.0, "Bea", &a, "", 400.0), Ingest::SnapPiece(None));
    assert_eq!(
        ingest(&mut st, "s3", 3.0, "Bea", &b, "", 400.0),
        Ingest::SnapPiece(Some(json!({"bytes": [1, 2, 3], "enc": "deflate", "upto": 2.0, "tj": 0.0})))
    );
    // 'T': a valid picture is taken, a bad one ignored
    let png = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    assert_eq!(ingest(&mut st, "s3", 3.0, "Bea", &json!({"k": "T", "img": png, "w": 4, "h": 3}), "", 500.0), Ingest::Thumb(true));
    assert_eq!(ingest(&mut st, "s3", 3.0, "Bea", &json!({"k": "T", "img": [1, 2]}), "", 500.0), Ingest::Thumb(false));
    // 'B': the file is too big: the room is marked big and its stale copy dropped
    st.set_snapshot("s3", json!({"name": "Bea's plan"}), 2.0, 0.0, 600.0);
    assert!(st.copy("s3").is_some());
    assert_eq!(ingest(&mut st, "s3", 3.0, "Bea", &json!({"k": "B"}), "", 700.0), Ingest::TooBig);
    let x = st.room("s3", 0.0, "");
    assert!(x.big && x.snap.is_none() && x.ops.is_empty() && x.ops_bytes == 0.0);
    // an unknown kind is ignored; a new room takes the client and name it is given
    assert_eq!(ingest(&mut st, "s4", 4.0, "Cy", &json!({"k": "Z"}), "", 800.0), Ingest::Ignored);
    let y = st.room("s4", 0.0, "");
    assert_eq!((y.c, y.name.as_str()), (4.0, "Cy"));
}

#[test]
fn foreign_class_ops_are_routed_by_mode_and_direction() {
    // the teacher takes a student's 's' op whose room names a positive client other than this window
    let s_op = json!({"op": "cls", "r": "s3", "d": "s", "k": "O", "b": [1], "x": 1});
    assert_eq!(foreign_route("host", Some(&s_op), 1.0), Foreign::Ingest(3.0));
    assert_eq!(foreign_route("host", Some(&json!({"d": "t", "r": "s3"})), 1.0), Foreign::Ignore, "a student's window's direction");
    assert_eq!(foreign_route("host", Some(&json!({"d": "s", "r": "s1"})), 1.0), Foreign::Ignore, "this window's own client");
    assert_eq!(foreign_route("host", Some(&json!({"d": "s", "r": "s0"})), 1.0), Foreign::Ignore);
    assert_eq!(foreign_route("host", Some(&json!({"d": "s", "r": "x3"})), 1.0), Foreign::Ignore);
    // a student takes the teacher's 't' op for its own room only
    assert_eq!(foreign_route("in", Some(&json!({"d": "t", "r": "s2"})), 2.0), Foreign::Teacher);
    assert_eq!(foreign_route("in", Some(&json!({"d": "t", "r": "s3"})), 2.0), Foreign::Ignore, "another room's payload");
    assert_eq!(foreign_route("in", Some(&json!({"d": "s", "r": "s2"})), 2.0), Foreign::Ignore);
    // an ordinary session (off, pending, left) ignores class ops; so does a missing op
    assert_eq!(foreign_route("off", Some(&s_op), 1.0), Foreign::Ignore);
    assert_eq!(foreign_route("pending", Some(&s_op), 1.0), Foreign::Ignore);
    assert_eq!(foreign_route("left", Some(&s_op), 1.0), Foreign::Ignore);
    assert_eq!(foreign_route("host", None, 1.0), Foreign::Ignore);
    assert_eq!(MAX_KEEP, 4000);
}

#[test]
fn route_decisions_and_shared_room_helpers_follow_the_controller() {
    // route(step): off local, teacher without a room local, teacher looking read-only, in/host-helping share, others out
    assert_eq!(route_mode("off", false, false), RouteDecision::Local);
    assert_eq!(route_mode("host", false, false), RouteDecision::LocalOnly);
    assert_eq!(route_mode("host", true, false), RouteDecision::ReadonlyRollback);
    assert_eq!(route_mode("host", true, true), RouteDecision::Share);
    assert_eq!(route_mode("in", false, false), RouteDecision::Share);
    assert_eq!(route_mode("pending", true, true), RouteDecision::Ignore);
    assert_eq!(route_mode("left", true, true), RouteDecision::Ignore);
    // sharedC: a student's own client, the teacher's looked-in room, 0 with none
    assert_eq!(shared_c("in", 5.0, Some(9.0)), 5.0);
    assert_eq!(shared_c("host", 5.0, Some(9.0)), 9.0);
    assert_eq!(shared_c("host", 5.0, None), 0.0);
    assert_eq!(shared_c("off", 5.0, Some(9.0)), 9.0);
    // sharedDir / helpActive
    assert_eq!(shared_dir("in"), "s");
    assert_eq!(shared_dir("host"), "t");
    assert_eq!(shared_dir("off"), "t");
    assert!(help_active("in", true, false));
    assert!(!help_active("in", false, true));
    assert!(help_active("host", false, true));
    assert!(!help_active("host", true, false));
}

#[test]
fn the_sealed_edits_keep_xs_and_number_the_payloads() {
    let mut se = SealedEdits::default();
    let x1 = se.add(json!([1, 2, 3]));
    let x2 = se.add(json!([4]));
    assert_eq!((x1, x2), (1, 2));
    assert!(se.has(1.0) && se.has(2.0) && !se.has(0.0) && !se.has(9.0));
    assert_eq!(se.ops(2.0), Some(&json!([4])));
    // the inverse's x sits beside the forward's
    se.set_inv(x1, x2);
    assert_eq!(se.inv_of(x1), Some(x2));
    assert_eq!(se.inv_of(99), None);
    // a student's payload counts opsSent and marks a snapshot due; the teacher's counts tcount
    assert_eq!(se.payload(1.0, "s"), Some(json!({"k": "O", "i": 1.0, "ops": [1, 2, 3]})));
    assert_eq!(se.payload(2.0, "s"), Some(json!({"k": "O", "i": 2.0, "ops": [4]})));
    assert_eq!((se.ops_sent, se.since_snap, se.thumb_dirty), (2.0, 2.0, true));
    assert_eq!(se.payload(2.0, "t"), Some(json!({"k": "O", "j": 1.0, "ops": [4]})));
    assert_eq!((se.t_count, se.since_snap), (1.0, 2.0));
    assert_eq!(se.payload(99.0, "s"), None, "an unknown x has no payload");
    // beyond MAX_KEEP x's the oldest go (with their inverses)
    let mut big = SealedEdits::default();
    let mut last = 0u64;
    for i in 0..=MAX_KEEP {
        last = big.add(json!([i]));
    }
    assert_eq!(last as usize, MAX_KEEP + 1);
    assert!(!big.has(1.0), "the oldest x was dropped");
    assert!(big.has(2.0) && big.has(last as f64));
    assert_eq!(big.ops(1.0), None);
}

#[test]
fn a_snapshot_is_inflated_when_deflated_and_taken_as_the_copy() {
    let mut st = ClassStore::default();
    st.room("s3", 3.0, "Bea");
    // a plain snapshot: the bytes become the copy; the edits it covers are dropped
    assert!(st.on_ops("s3", Some(&json!({"i": 1, "ops": [1]})), 100.0));
    assert!(finish_snapshot(&mut st, "s3", &json!({"bytes": [1, 2, 3], "enc": "", "upto": 1, "tj": 0}), 200.0));
    let copy = st.copy("s3").unwrap_or(Value::Null);
    assert_eq!(copy.get("snap"), Some(&json!([1, 2, 3])));
    assert!(copy.get("ops").and_then(Value::as_array).is_some_and(|a| a.is_empty()), "the covered edit went");
    assert_eq!(st.room("s3", 0.0, "").snap_at, 200.0);
    // a deflated (zlib) snapshot: node's deflateSync("hello snapshot") = these 22 bytes, inflated to the text
    let z = vec![120, 156, 203, 72, 205, 201, 201, 87, 40, 206, 75, 44, 40, 206, 200, 47, 1, 0, 41, 111, 5, 165];
    assert!(finish_snapshot(&mut st, "s3", &json!({"bytes": z, "enc": "deflate", "upto": 0, "tj": 0}), 300.0));
    let snap = st.copy("s3").and_then(|c| c.get("snap").cloned()).unwrap_or(Value::Null);
    let text: Vec<u8> = snap.as_array().map(|a| a.iter().filter_map(Value::as_u64).map(|x| x as u8).collect()).unwrap_or_default();
    assert_eq!(String::from_utf8_lossy(&text), "hello snapshot");
    // broken deflate bytes, or none: refused and the copy stays
    assert!(!finish_snapshot(&mut st, "s3", &json!({"bytes": [1, 2, 3], "enc": "deflate"}), 400.0));
    assert_eq!(st.room("s3", 0.0, "").snap_at, 300.0);
    assert!(!finish_snapshot(&mut st, "s3", &json!({"enc": ""}), 400.0));
    assert!(!finish_snapshot(&mut st, "s3", &json!(null), 400.0));
}

#[test]
fn the_presence_cls_publish_and_snapshot_plans_follow_the_cadence() {
    // publish(): the host's {pk, on:1}; a student's {pk, ok, big}; none without a key or in an ordinary session
    assert_eq!(presence_cls("host", Some("ab"), false), Some(json!({"pk": "ab", "on": 1})));
    assert_eq!(presence_cls("in", Some("ab"), false), Some(json!({"pk": "ab", "ok": 1, "big": 0})));
    assert_eq!(presence_cls("pending", Some("ab"), true), Some(json!({"pk": "ab", "ok": 0, "big": 1})));
    assert_eq!(presence_cls("host", None, false), None);
    assert_eq!(presence_cls("off", Some("ab"), false), None);
    assert_eq!(presence_cls("left", Some("ab"), false), None);
    // publish is sent when forced, or when cls differs from what was last sent / from the session's presence
    let cls = json!({"pk": "ab", "on": 1});
    assert!(publish_needed(true, Some(&cls), Some(&cls), Some(&cls)), "force");
    assert!(!publish_needed(false, Some(&cls), Some(&cls), Some(&cls)));
    assert!(publish_needed(false, Some(&cls), Some(&json!(null)), Some(&cls),), "nothing sent yet");
    assert!(publish_needed(false, Some(&cls), Some(&cls), None), "the session lost its presence");
    assert!(publish_needed(false, Some(&cls), Some(&json!({"pk": "cd"})), Some(&cls)));
    // maybeSnapshot: at SNAP_EVERY edits a fresh snapshot is due and the count restarts
    let mut since = 99.0;
    assert!(!maybe_snapshot(&mut since));
    assert_eq!(since, 99.0);
    since = 100.0;
    assert!(maybe_snapshot(&mut since));
    assert_eq!(since, 0.0);
    // sendSnapshot: a small raw snapshot goes whole, uncompressed, as snapshot 1
    let mut id = 0.0;
    let plan = snapshot_plan(&[1, 2, 3], 2.0, 0.0, &mut id);
    assert_eq!((plan.id, plan.of, plan.enc, plan.upto, plan.tj, plan.too_big), (1.0, 1, "", 2.0, 0.0, false));
    assert_eq!(plan.pieces, vec![vec![1, 2, 3]]);
    // over 4096 bytes it is deflated; a piece is at most CHUNK bytes
    let big_raw = vec![7u8; 4097];
    let plan = snapshot_plan(&big_raw, 5.0, 1.0, &mut id);
    assert_eq!((plan.id, plan.enc), (2.0, "deflate"));
    assert_eq!(plan.of, plan.pieces.len());
    assert!(plan.pieces.iter().all(|p| p.len() <= CHUNK as usize));
    // 900 KB of poorly compressible data spans more than one CHUNK piece
    let mut x: u64 = 0x9e37_79b9_7f4a_7c15;
    let raw: Vec<u8> = (0..900_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    let plan = snapshot_plan(&raw, 0.0, 0.0, &mut id);
    assert_eq!(plan.enc, "deflate");
    assert!(plan.of >= 2, "of = ceil(data / CHUNK)");
    assert_eq!(plan.of, plan.pieces.len());
    assert!(plan.pieces.iter().all(|p| p.len() <= CHUNK as usize));
    assert!(plan.pieces.iter().filter(|p| !p.is_empty()).count() >= 2);
    // over MAX_COPY: no pieces, the snapshot number is not spent, the room is marked big
    let before = id;
    let too = snapshot_plan(&vec![0u8; MAX_COPY as usize + 1], 0.0, 0.0, &mut id);
    assert!(too.too_big && too.pieces.is_empty() && too.of == 0);
    assert_eq!(id, before);
}

#[test]
fn the_upkeep_tick_plans_its_work_by_mode() {
    assert_eq!(TICK_EVERY, 1000.0);
    // an ordinary session: join only on the host's marker, welcomed, not the host's own window
    let p = tick_plan("off", "editor", true, true, 0);
    assert!(p.enter_pending && !p.publish && !p.retry_stash && !p.send_thumb && !p.emit_tick);
    assert!(!tick_plan("off", "host", true, true, 0).enter_pending);
    assert!(!tick_plan("off", "editor", false, true, 0).enter_pending, "not welcomed yet");
    assert!(!tick_plan("off", "editor", true, false, 0).enter_pending, "no marker");
    // a student in the class: publish, stash retried when non-empty, a picture; the teacher's panel ticks
    let p = tick_plan("in", "editor", true, true, 2);
    assert!(p.publish && p.retry_stash && p.send_thumb && !p.emit_tick && !p.enter_pending);
    assert!(!tick_plan("in", "editor", true, true, 0).retry_stash);
    let p = tick_plan("host", "host", true, true, 0);
    assert!(p.publish && p.emit_tick && !p.send_thumb && !p.retry_stash);
    let p = tick_plan("pending", "editor", true, true, 0);
    assert!(p.publish && !p.send_thumb && !p.emit_tick);
    // the peer event: a host publishes again when someone arrives; the welcome event: a student sends a snapshot
    assert!(peer_join_publish("host", "in"));
    assert!(!peer_join_publish("host", "gone"));
    assert!(!peer_join_publish("in", "in"));
    assert!(welcome_snapshot("in"));
    assert!(!welcome_snapshot("host"));
    assert!(!welcome_snapshot("off"));
}

#[test]
fn the_class_room_panel_view_model_follows_the_js() {
    use cc_takeoff::live_classroom::{StudentRow, banner_text, card_actions, card_bits, card_can_look, toggle_shown, toggle_text};
    // the toggle: the host while hosting, or a host's ordinary session; the host's text counts the working
    assert!(toggle_shown("host", "host"));
    assert!(toggle_shown("off", "host"));
    assert!(!toggle_shown("in", "host"));
    assert!(!toggle_shown("off", "editor"));
    assert_eq!(toggle_text("off", 1, 2), "Class room");
    assert_eq!(toggle_text("host", 1, 2), "Class room · 1 of 2 working");
    // the bar: a student's reminder, or the teacher's looking/helping line; empty otherwise
    assert_eq!(banner_text("in", false, "", "", false, ""), Some("Class room: Your teacher can look in at your work.".to_string()));
    assert_eq!(banner_text("in", true, "Ann", "", false, ""), Some("Ann is helping in your file.".to_string()));
    assert_eq!(
        banner_text("host", false, "", "s3", false, "Bea"),
        Some("Looking in on Bea's work. This is a read-only copy; your own file is set aside until you go back.".to_string())
    );
    assert!(banner_text("host", true, "", "s3", true, "Bea").unwrap_or_default().starts_with("Helping Bea:"));
    assert_eq!(banner_text("host", false, "", "", false, ""), None);
    assert_eq!(banner_text("in", false, "", "s3", false, "Bea"), Some("Class room: Your teacher can look in at your work.".to_string()));
    // card bits: joined/away, the last edit's age or no edits, edits, big or no copy
    let row = StudentRow {
        r: "s3".into(),
        c: 3.0,
        name: "Bea".into(),
        state: "in",
        last_edit: 0.0,
        edits: 0.0,
        thumb: None,
        big: false,
        has_copy: false,
        looking: false,
        helping: false,
    };
    assert_eq!(card_bits(&row, 1000.0), vec!["no edits yet".to_string(), "Waiting for the file".to_string()]);
    let mut r2 = row.clone();
    r2.last_edit = 970_000.0;
    r2.edits = 2.0;
    r2.has_copy = true;
    assert_eq!(card_bits(&r2, 1_000_000.0), vec!["last edit 30 s ago".to_string(), "2 edits".to_string()]);
    let mut r3 = row.clone();
    r3.big = true;
    assert_eq!(card_bits(&r3, 0.0), vec!["no edits yet".to_string(), "File too large to look in; picture and edit time only".to_string()]);
    let mut r4 = row.clone();
    r4.state = "joined";
    assert_eq!(card_bits(&r4, 0.0), vec!["Joined, has not accepted yet".to_string()]);
    let mut r5 = row.clone();
    r5.state = "away";
    assert_eq!(card_bits(&r5, 0.0), vec!["Away".to_string()]);
    // card actions: in class → Look in/Follow, or Help/Stop helping + Back; not in → none; Look in disabled without a copy
    assert_eq!(card_actions(&row), vec!["live.cr.lookin", "live.cr.follow"]);
    assert!(!card_can_look(&row), "no copy yet");
    assert!(card_can_look(&r2));
    let mut r6 = r2.clone();
    r6.looking = true;
    assert_eq!(card_actions(&r6), vec!["live.cr.help", "live.cr.back"]);
    r6.helping = true;
    assert_eq!(card_actions(&r6), vec!["live.cr.help.stop", "live.cr.back"]);
    assert!(!card_can_look(&r6));
    assert!(card_actions(&r4).is_empty());
    assert_eq!(cr_word("live.cr.help"), "Help");
    assert_eq!(cr_word("live.cr.follow"), "Follow");
    assert_eq!(cr_word("live.cr.student.away"), "Away");
    assert_eq!(cr_word("live.cr.title"), "Class room");
}

#[test]
fn the_sealed_payloads_have_the_js_shapes() {
    // the snapshot pieces: one {k:"S", id, i, of, enc, upto, tj, data} per piece; too big → none
    let mut id = 0.0;
    let plan = snapshot_plan(&[1, 2, 3], 4.0, 2.0, &mut id);
    let ps = snap_payloads(&plan).unwrap_or_default();
    assert_eq!(ps.len(), 1);
    assert_eq!(ps[0], json!({"k": "S", "id": 1.0, "i": 0, "of": 1, "enc": "", "upto": 4.0, "tj": 2.0, "data": [1, 2, 3]}));
    let big = snapshot_plan(&vec![0u8; MAX_COPY as usize + 1], 0.0, 0.0, &mut id);
    assert_eq!(snap_payloads(&big), None, "too big sends the B payload");
    // the other sealed payloads
    assert_eq!(big_payload(), json!({"k": "B"}));
    assert_eq!(thumb_payload(&[0x89, 0x50], 192.0, 120.0), json!({"k": "T", "img": [0x89, 0x50], "w": 192.0, "h": 120.0}));
    assert_eq!(help_payload(true), json!({"k": "H", "on": 1}));
    assert_eq!(help_payload(false), json!({"k": "H", "on": 0}));
}

#[test]
fn the_class_controller_mode_transitions_and_presence() {
    use cc_takeoff::live_classroom::ClassCtl;
    let mut c = ClassCtl::default();
    assert_eq!(c.mode, "off");
    // start: only the host, and only with no student yet
    assert_eq!(c.start("editor", 0), Err("role"));
    assert_eq!(c.start("host", 2), Err("busy"));
    assert_eq!(c.start("host", 0), Ok(()));
    assert_eq!(c.mode, "host");
    assert_eq!(c.start("host", 9), Ok(()), "already hosting");
    // a host's presence: {pk, on:1} sent once, again when forced
    c.pk = Some("ab".into());
    assert_eq!(c.publish(false, None), Some(json!({"pk": "ab", "on": 1})));
    let have = c.publish(false, Some(&json!({"pk": "ab", "on": 1})));
    assert_eq!(have, None);
    assert!(c.publish(true, Some(&json!({"pk": "ab", "on": 1}))).is_some(), "forced");
    // end clears looking/helping and the store
    assert_eq!(c.mode, "host");
    c.end();
    assert_eq!(c.mode, "off");
    // a pending student (from the host's marker), accepted → in with the counters restarted
    c.enter_pending(Some("cd".into()), "Ann");
    assert_eq!((c.mode, c.host_name.as_str()), ("pending", "Ann"));
    c.sealed.ops_sent = 5.0;
    c.sealed.since_snap = 7.0;
    assert!(c.accept());
    assert_eq!((c.mode, c.sealed.ops_sent, c.sealed.since_snap, c.sealed.thumb_dirty), ("in", 0.0, 0.0, true));
    assert!(!c.accept(), "not pending any more");
    assert_eq!(c.publish(false, None), Some(json!({"pk": "cd", "ok": 1, "big": 0})));
    c.big = true;
    assert_eq!(c.publish(false, Some(&json!({"pk": "cd", "ok": 1, "big": 0}))), Some(json!({"pk": "cd", "ok": 1, "big": 1})));
    c.leave();
    assert_eq!(c.mode, "left");
    // look in: host only, the room must exist with a copy and not be big; look in another → back to class first
    let mut h = ClassCtl::default();
    assert_eq!(h.look_in("s3"), Err("mode"));
    h.start("host", 0).unwrap_or(());
    assert_eq!(h.look_in("s3"), Err("nocopy"));
    h.store.room("s3", 3.0, "Bea");
    assert_eq!(h.look_in("s3"), Err("nocopy"), "no copy yet");
    assert!(h.store.on_ops("s3", Some(&json!({"i": 1, "ops": [1]})), 100.0));
    h.store.set_snapshot("s3", json!({"name": "Bea"}), 1.0, 0.0, 200.0);
    assert_eq!(h.look_in("s3"), Ok(()));
    assert_eq!((h.looking.as_str(), h.helping), ("s3", false));
    // helping: only in the looked-in room; its plain H payload
    assert_eq!(h.help_on("s4"), None);
    assert_eq!(h.help_on("s3"), Some(json!({"k": "H", "on": 1})));
    assert!(h.helping);
    assert_eq!(h.help_off(), Some(json!({"k": "H", "on": 0})));
    assert!(!h.helping);
    assert_eq!(h.help_off(), None, "not helping");
    // a big room cannot be looked in; looking in on another room goes back first
    h.store.room("s4", 4.0, "Cy");
    h.store.room("s4", 0.0, "").big = true;
    assert_eq!(h.look_in("s4"), Err("big"));
    h.store.room("s5", 5.0, "Di");
    h.store.set_snapshot("s5", json!({}), 0.0, 0.0, 300.0);
    h.looking = "s3".into();
    h.helping = true;
    assert_eq!(h.look_in("s5"), Ok(()));
    assert_eq!((h.looking.as_str(), h.helping), ("s5", false));
    h.back_to_class();
    assert!(h.looking.is_empty() && !h.helping);
}
