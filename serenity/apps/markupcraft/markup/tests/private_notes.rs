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

struct MemStore(Option<Value>);
impl KeyStore for MemStore {
    fn get(&mut self) -> Option<Value> {
        self.0.clone()
    }
    fn set(&mut self, v: &Value) {
        self.0 = Some(v.clone());
    }
    fn clear(&mut self) {
        self.0 = None;
    }
}
struct FixedRng;
impl Random for FixedRng {
    fn bytes(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|i| i as u8).collect()
    }
}

#[test]
fn keychain_unlocks_seals_locks_and_forgets() {
    let mut store = MemStore(None);
    let mut rng = FixedRng;
    let pass = "correct horse battery staple";
    {
        let mut kc = Keychain::new(&mut store, &mut rng);
        assert_eq!(kc.unlock("short", true, &[]), json!({"ok": false, "code": "short"}));
        let r = kc.unlock(pass, true, &[]);
        assert_eq!(r.get("ok").and_then(Value::as_bool), Some(true));
        assert_eq!(r.get("created").and_then(Value::as_bool), Some(true));
        assert_eq!(kc.state(), "open");
        let blob = kc.seal_payload(&json!({"text":"hi"})).unwrap_or(Value::Null);
        assert_eq!(stringify(&kc.open_payload(&blob).unwrap_or(Value::Null)), stringify(&json!({"text":"hi"})));
        kc.lock();
        assert_eq!(kc.state(), "locked");
        assert_eq!(kc.open_payload(&blob), None);
    }
    {
        let mut kc = Keychain::new(&mut store, &mut rng);
        assert_eq!(kc.load(), "locked");
        assert_eq!(kc.unlock("wrong wrong wrong", true, &[]).get("code").and_then(Value::as_str), Some("wrong"));
        let r = kc.unlock(pass, true, &[]);
        assert_eq!(r.get("ok").and_then(Value::as_bool), Some(true));
        assert_eq!(r.get("created").and_then(Value::as_bool), Some(false));
        assert_eq!(kc.state(), "open");
        kc.forget();
        assert_eq!(kc.state(), "off");
    }
    assert_eq!(store.get(), None);
}
