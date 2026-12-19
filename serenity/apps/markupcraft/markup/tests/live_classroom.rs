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

#[test]
fn classroom_crypto_matches_x25519_hkdf_and_xchacha_vectors() {
    use cc_markup::live_classroom::*;
    let sk: [u8; 32] = core::array::from_fn(|i| i as u8);
    let sk2: [u8; 32] = core::array::from_fn(|i| (i + 32) as u8);
    let (_, pk) = new_key_pair(&sk);
    let (_, pk2) = new_key_pair(&sk2);
    assert_eq!(hex(&pk), "8f40c5adb68f25624ae5b214ea767a6ec94d829d3d7b5e1ad1ba6f3e2138285f");
    assert_eq!(hex(&pk2), "358072d6365880d1aeea329adf9121383851ed21a28e3b75e965d0d2cd166254");
    let k = pair_key(&sk, &pk2, "s1", "s2", "s");
    assert_eq!(hex(&k), "45469368dadb65f3ad64cb023b1c60169e951506702b0c2dd24f5936cec029e6");
    let k2 = pair_key(&sk2, &pk, "s1", "s2", "s");
    assert_eq!(k, k2);
    assert_ne!(pair_key(&sk, &pk2, "s1", "s2", "t"), k);
    let nonce: [u8; 24] = core::array::from_fn(|i| i as u8);
    let sealed = seal_with_nonce(&k, b"hello class", &nonce);
    assert_eq!(hex(&sealed), "000102030405060708090a0b0c0d0e0f101112131415161700e0b21e2390c9f43d93e33934e1c24f4521ce5d1ab1823efbebdf");
    assert_eq!(open_with_key(&k, &sealed).as_deref(), Some(&b"hello class"[..]));
    let mut bad = sealed.clone();
    bad[30] ^= 1;
    assert_eq!(open_with_key(&k, &bad), None);
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn msgpack_lengths_follow_the_js_pack() {
    use cc_markup::live_classroom::msgpack_len;
    assert_eq!(msgpack_len(&serde_json::json!(null)), 1);
    assert_eq!(msgpack_len(&serde_json::json!(true)), 1);
    assert_eq!(msgpack_len(&serde_json::json!(0)), 1);
    assert_eq!(msgpack_len(&serde_json::json!(127)), 1);
    assert_eq!(msgpack_len(&serde_json::json!(128)), 2);
    assert_eq!(msgpack_len(&serde_json::json!(256)), 3);
    assert_eq!(msgpack_len(&serde_json::json!(65536)), 5);
    assert_eq!(msgpack_len(&serde_json::json!(-32)), 1);
    assert_eq!(msgpack_len(&serde_json::json!(-33)), 2);
    assert_eq!(msgpack_len(&serde_json::json!("abc")), 4);
    assert_eq!(msgpack_len(&serde_json::json!([1, 2, 3])), 4);
    assert_eq!(msgpack_len(&serde_json::json!({"a": 1})), 4);
    assert_eq!(msgpack_len(&serde_json::json!([{"a": "x"}])), 6);
}

#[test]
fn roster_lists_students_and_counts() {
    use std::collections::BTreeMap;
    let peers = vec![
        (1.0, json!({"c":1,"name":"Teach","role":"host","state":"in"})),
        (2.0, json!({"c":2,"name":"Ada","role":"editor","state":"in"})),
        (3.0, json!({"c":3,"name":"Bob","role":"assistant","of":true,"state":"in"})),
    ];
    let presence = vec![(2.0, json!({"cls":{"ok":1}}))];
    let rooms: BTreeMap<String, cc_markup::live_classroom::Room> = BTreeMap::new();
    let rows = roster(&peers, &presence, &rooms, 1.0, "", false);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Ada");
    assert_eq!(rows[0].state, "in");
    assert_eq!(counts(&rows), (1, 1));
    assert!(can_start("host", 0).is_ok());
    assert!(can_start("viewer", 0).is_err());
}

#[test]
fn class_room_panel_model_states_and_cards() {
    use cc_markup::live_classroom::{StudentRow, card_actions, card_bits, card_can_look, toggle_shown, toggle_text};
    assert!(toggle_shown("host", "host"));
    assert!(toggle_shown("off", "host"));
    assert!(!toggle_shown("off", "editor"));
    assert!(toggle_text("host", 2, 3).contains("2"));
    let row = StudentRow {
        r: "s2".into(),
        c: 2.0,
        name: "Ada".into(),
        state: "in".into(),
        last_edit: 0.0,
        edits: 0.0,
        thumb: None,
        big: false,
        has_copy: true,
        looking: false,
        helping: false,
    };
    assert!(!card_bits(&row, 1000.0).is_empty());
    assert_eq!(card_actions(&row), vec!["live.cr.lookin", "live.cr.follow"]);
    assert!(card_can_look(&row));
}

#[test]
fn class_controller_transitions_follow_the_modes() {
    let mut c = cc_markup::live_classroom::ClassCtl::default();
    assert!(c.start("host", 0).is_ok());
    assert_eq!(c.mode, "host");
    assert_eq!(c.look_in("s1"), Err("nocopy"));
    c.end();
    assert_eq!(c.mode, "off");
    c.enter_pending(Some("pk".into()), "Teacher");
    assert_eq!(c.mode, "pending");
    assert!(c.accept());
    assert_eq!(c.mode, "in");
    c.leave();
    assert_eq!(c.mode, "left");
}
