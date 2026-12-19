//! The class room's sealing against the X25519 test vector (RFC 7748 § 6.1), an HKDF-SHA-256 value from Python and a
//! round trip.

use cc_live::classroom::*;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap_or(0)).collect()
}

#[test]
fn the_keys_and_sealing_follow_the_class_room() {
    // RFC 7748: the two key pairs and the shared secret
    let a_sk = unhex("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a");
    let b_sk = unhex("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb");
    let a_pk = unhex("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a");
    let b_pk = unhex("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f");
    let sh = unhex("4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742");
    let ask: [u8; 32] = a_sk.as_slice().try_into().unwrap_or([0; 32]);
    let bsk: [u8; 32] = b_sk.as_slice().try_into().unwrap_or([0; 32]);
    let apk: [u8; 32] = a_pk.as_slice().try_into().unwrap_or([0; 32]);
    let bpk: [u8; 32] = b_pk.as_slice().try_into().unwrap_or([0; 32]);
    assert_eq!(hex(&public_of(&ask)), hex(&apk));
    assert_eq!(hex(&public_of(&bsk)), hex(&bpk));
    assert_eq!(hex(&shared(&ask, &bpk)), hex(&sh));
    assert_eq!(hex(&shared(&bsk, &apk)), hex(&sh));
    // pairKey: HKDF-SHA-256(shared, salt "cadcraft-class-room/1", info "s1|s7|s"), printed by Python
    let k_a = pair_key(&ask, &bpk, "s1", "s7", "s").unwrap_or([0; 32]);
    let k_b = pair_key(&bsk, &apk, "s1", "s7", "s").unwrap_or([0; 32]);
    assert_eq!(k_a, k_b, "both sides derive the same key");
    assert_eq!(hex(&k_a), "7923da79aae30c12f6cfc60d85cb10eaa8e6fd88d04dea76a6c3c9491aa9bb97");
    // a direction or room change makes another key; short keys are refused
    assert_ne!(pair_key(&ask, &bpk, "s1", "s7", "t"), Some(k_a));
    assert_eq!(pair_key(&a_sk[..31], &bpk, "s1", "s7", "s"), None);
    assert_eq!(pair_key(&ask, &b_pk[..31], "s1", "s7", "s"), None);
    // seal / open: a random 24-byte nonce, the ciphertext and its tag; a different nonce each time
    let msg = b"the student's edit";
    let c1 = seal(&k_a, msg).unwrap_or_default();
    let c2 = seal(&k_a, msg).unwrap_or_default();
    assert_eq!(c1.len(), 24 + msg.len() + 16);
    assert_ne!(c1, c2, "a fresh nonce each time");
    assert_eq!(open(&k_a, &c1), Some(msg.to_vec()));
    assert_eq!(open(&k_b, &c1), Some(msg.to_vec()), "the other side opens it");
    let mut bad = c1.clone();
    bad[30] ^= 1;
    assert_eq!(open(&k_a, &bad), None, "an altered ciphertext does not open");
    assert_eq!(open(&k_a, &c1[..24 + 15]), None, "too short");
    // a key pair from the OS random source round-trips
    let (sk, pk) = new_key_pair().unwrap_or(([0; 32], [0; 32]));
    assert_eq!(public_of(&sk), pk);
}

#[test]
fn the_room_keys_name_the_student_and_direction() {
    // hex / unhex: lower-case 64 characters only
    let a = [0xabu8; 32];
    assert_eq!(cc_live::classroom::unhex(&cc_live::classroom::hex(&a)), Some(a));
    assert_eq!(cc_live::classroom::hex(&[0, 0xab, 0xff]), "00abff");
    assert_eq!(cc_live::classroom::unhex(&cc_live::classroom::hex(&a).to_uppercase()), None, "no upper case");
    assert_eq!(cc_live::classroom::unhex("1234"), None, "too short");
    assert_eq!(cc_live::classroom::unhex(&format!("{}zz", &cc_live::classroom::hex(&a)[..62])), None, "not hex");
    assert_eq!(room_of(3.0), "s3");
    assert_eq!(room_of(17.0), "s17");
    // the room key: other side's cls.pk hex, session and room in the HKDF info (values from Python)
    let a_sk: [u8; 32] = cc_live::classroom::unhex("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a").unwrap_or([0; 32]);
    let b_sk: [u8; 32] = cc_live::classroom::unhex("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb").unwrap_or([0; 32]);
    let a_pk = "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a";
    let b_pk = "de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f";
    let k_s = room_key(&a_sk, 3.0, "s", "sess", Some(&serde_json::json!({"cls": {"pk": b_pk}}))).unwrap_or([0; 32]);
    assert_eq!(hex(&k_s), "11964ba402196f319a1d973f92c8565f681489f2e6da1513ebb44518437e6d24");
    let k_t = room_key(&b_sk, 3.0, "t", "sess", Some(&serde_json::json!({"cls": {"pk": a_pk}}))).unwrap_or([0; 32]);
    assert_eq!(hex(&k_t), "f320aa933033f04fd6f13abc442cbb04d469e600997df291f62578554d61317b");
    assert_eq!(k_s, pair_key(&a_sk, &cc_live::classroom::unhex(b_pk).unwrap_or([0; 32]), "sess", "s3", "s").unwrap_or([0; 32]));
    // no cls.pk, or a bad one: no key
    assert_eq!(room_key(&a_sk, 3.0, "s", "sess", None), None);
    assert_eq!(room_key(&a_sk, 3.0, "s", "sess", Some(&serde_json::json!({"sp": "x"}))), None);
    assert_eq!(room_key(&a_sk, 3.0, "s", "sess", Some(&serde_json::json!({"cls": {"pk": "nope"}}))), None);
}

#[test]
fn payloads_are_packed_sealed_and_reopened() {
    use serde_json::json;
    let key = [7u8; 32];
    // a class room payload round-trips: JSON → MessagePack → sealed with the room key → open → unpack → JSON
    let p = json!({"k": "S", "id": 1, "i": 0, "of": 1, "enc": "", "upto": 2, "tj": 0, "data": [1, 2, 3]});
    let sealed = seal_json(&key, &p).unwrap_or_default();
    assert!(sealed.len() > 24 + 16);
    assert_eq!(open_json(&key, &sealed), Some(p));
    // another key does not open it; garbage does not
    assert_eq!(open_json(&[8u8; 32], &sealed), None);
    assert_eq!(open_json(&key, &[1, 2, 3]), None);
    // numbers stay as they were (integers as integers, floats as floats), bytes arrays as arrays
    let p2 = json!({"a": 1, "b": -2.5, "c": "é", "d": [true, null]});
    let sealed2 = seal_json(&key, &p2).unwrap_or_default();
    assert_eq!(open_json(&key, &sealed2), Some(p2));
}
