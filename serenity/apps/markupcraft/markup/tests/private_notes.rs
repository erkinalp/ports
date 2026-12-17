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
