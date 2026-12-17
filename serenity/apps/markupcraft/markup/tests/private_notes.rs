//! `private-notes.js`'s base64 and `cleanBlob` parts against the JS module's answers.

use cc_markup::json::stringify;
use cc_markup::private_notes::*;
use serde_json::{Value, json};

#[test]
fn blob_and_base64_follow_the_js() {
    assert_eq!(to_b64(&[1, 2, 3]), "AQID");
    assert_eq!(from_b64("AQID"), vec![1, 2, 3]);
    let salt = to_b64(&[0u8; 16]);
    let iv = to_b64(&[0u8; 12]);
    let b = json!({"f":"cc-private-notes","v":1,"it":600000,"salt":salt,"iv":iv,"ct":"AQID"});
    assert_eq!(stringify(&clean_blob(&b)), stringify(&b));
    assert_eq!(clean_blob(&json!({"f":"x","v":1,"it":600000,"salt":salt,"iv":iv,"ct":"AQID"})), Value::Null);
    assert_eq!(clean_blob(&json!({"f":"cc-private-notes","v":1,"it":100,"salt":salt,"iv":iv,"ct":"AQID"})), Value::Null);
    assert_eq!(clean_blob(&json!({"f":"cc-private-notes","v":1,"it":600000,"salt":"AAAA","iv":iv,"ct":"AQID"})), Value::Null);
    assert_eq!(clean_blob(&json!({"f":"cc-private-notes","v":1,"it":600000,"salt":salt,"iv":iv,"ct":"!bad"})), Value::Null);
}

#[test]
fn sealing_matches_the_browser_vector() {
    let salt = to_b64(&[0u8; 16]);
    let iv: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
    let key = derive_key("correct horse battery staple", &salt, 1000).unwrap_or([0u8; 32]);
    assert_eq!(to_b64(&key), "+N0aiBu3bz340EgsaBWuuRqnWioshMulha7O4RA6k78=");
    let blob = seal_with_iv(&key, &salt, 1000, &json!({"text":"hi"}), &iv);
    assert_eq!(blob.get("ct").and_then(Value::as_str), Some("qpR+pGPvp14CnmdBgQFtNfuoY9tVt2XdPyUPjbk="));
    assert_eq!(blob.get("iv").and_then(Value::as_str), Some("AAECAwQFBgcICQoL"));
    assert_eq!(stringify(&open_blob(&key, &blob).unwrap_or(Value::Null)), stringify(&json!({"text":"hi"})));
    let mut bad = blob.clone();
    bad["ct"] = json!("qpR+pGPvp14CnmdBgQFtNfuoY9tVt2XdPyUPjbA=");
    assert_eq!(open_blob(&key, &bad), None);
}
