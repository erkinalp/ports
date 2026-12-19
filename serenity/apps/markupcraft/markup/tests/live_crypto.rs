//! `live-crypto.js`'s code / room tag / link secret / picture hash helpers against the JS module's answers.

use cc_markup::live_crypto::*;

#[test]
fn code_tag_and_link_helpers_follow_the_js() {
    assert_eq!(parse_code("k7 q4m2x"), Some(("K7".into(), "Q4M2X".into(), "lan:K7".into())));
    assert_eq!(parse_code("K7-Q4M2X"), Some(("K7".into(), "Q4M2X".into(), "lan:K7".into())));
    assert_eq!(parse_code("bad"), None);
    assert_eq!(new_code_from(&[0, 1, 2, 3, 4, 5, 6]), "01-23456");
    assert_eq!(room_tag("abc"), "8BBHVFZD");
    assert_eq!(room_tag("room-1"), "SKZNB71F");
    assert_eq!(parse_link_secret("#AAAAAAAAAAAAAAAAAAAAAA"), Some(vec![0u8; 16]));
    assert_eq!(parse_link_secret("short"), None);
    let mut b = [0u8; 16];
    for (i, x) in b.iter_mut().enumerate() {
        *x = i as u8;
    }
    assert_eq!(new_link_secret_from(&b), "AAECAwQFBgcICQoLDA0ODw");
    assert_eq!(parse_link_secret(&new_link_secret_from(&b)), Some(b.to_vec()));
    assert!(picture_matches(b"hi", "8f434346648f6b96df89dda901c5176b10a6d83961dd3c1ac88b59b2dc327aa4"));
    assert!(!picture_matches(b"hi", "0000000000000000000000000000000000000000000000000000000000000000"));
}

#[test]
fn assertion_verification_follows_the_contract() {
    use ed25519_dalek::{Signer, SigningKey};
    let sk = SigningKey::from_bytes(&[7u8; 32]);
    let vk = sk.verifying_key();
    let key = to_b64url(vk.as_bytes());
    let claims = serde_json::json!({"v":1,"name":"Alice","sub":"s1","verified":true,"aud":"aud1","iat":100.0,"exp":200.0,"kid":"k1"});
    let body = to_b64url(&serde_json::to_vec(&claims).unwrap_or_default());
    let sig = sk.sign(format!("cadcraft-live-assertion/1.{body}").as_bytes());
    let token = format!("v1.{body}.{}", to_b64url(&sig.to_bytes()));
    let keys = [("k1", key.as_str())];
    let ok = verify_assertion(&token, Some("aud1"), 120.0, &keys, 60.0);
    assert_eq!(ok.get("ok").and_then(serde_json::Value::as_bool), Some(true));
    assert_eq!(ok.get("name").and_then(serde_json::Value::as_str), Some("Alice"));
    assert_eq!(
        verify_assertion(&token, Some("other"), 120.0, &keys, 60.0).get("reason").and_then(serde_json::Value::as_str),
        Some("audience")
    );
    assert_eq!(
        verify_assertion(&token, Some("aud1"), 500.0, &keys, 60.0).get("reason").and_then(serde_json::Value::as_str),
        Some("expired")
    );
    assert_eq!(verify_assertion("bad", Some("aud1"), 120.0, &keys, 60.0).get("reason").and_then(serde_json::Value::as_str), Some("format"));
}

#[test]
fn assertion_audience_is_base64url_of_the_exporter() {
    assert_eq!(assertion_audience(&[0, 255, 1]), "AP8B");
}
