//! `private-notes.js` (the untrusted-blob and base64 parts): the sealed blob is `{ f: 'cc-private-notes', v: 1, it,
//! salt, iv, ct }` in base64. `clean_blob` accepts only a well-formed blob; the PBKDF2/AES-GCM sealing and the
//! keychain's IndexedDB store are the host's (WebCrypto / browser) — see the open list in docs/gaps.md.

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use hmac::{Hmac, Mac};
use serde_json::{Map, Value, json};
use sha2::Sha256;
use unicode_normalization::UnicodeNormalization;

pub const FORMAT: &str = "cc-private-notes";
pub const VERSION: i64 = 1;
pub const ITERATIONS: i64 = 600_000;
pub const MIN_PASS: usize = 10;

/// `toB64(bytes)` (the same standard alphabet/padding as `imagestamp`).
pub fn to_b64(bytes: &[u8]) -> String {
    crate::imagestamp::b64_encode(bytes)
}
/// `fromB64(b64)`.
pub fn from_b64(b64: &str) -> Vec<u8> {
    crate::imagestamp::b64_decode(b64)
}

fn base64_good(s: &str) -> bool {
    let b = s.as_bytes();
    if b.is_empty() {
        return false;
    }
    let pad = if s.ends_with("==") {
        2
    } else if s.ends_with('=') {
        1
    } else {
        0
    };
    b[..b.len().saturating_sub(pad)].iter().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/'))
}

/// `cleanBlob(b)`: an untrusted blob from a file → a clean one, or null.
pub fn clean_blob(b: &Value) -> Value {
    let Some(o) = b.as_object() else { return Value::Null };
    if o.get("f").and_then(Value::as_str) != Some(FORMAT) || o.get("v").and_then(Value::as_f64) != Some(VERSION as f64) {
        return Value::Null;
    }
    let it = o.get("it").and_then(Value::as_f64);
    let Some(it) = it.filter(|x| x.fract() == 0.0 && *x >= 100_000.0 && *x <= 10_000_000.0) else { return Value::Null };
    for k in ["salt", "iv", "ct"] {
        let Some(s) = o.get(k).and_then(Value::as_str) else { return Value::Null };
        if !base64_good(s) {
            return Value::Null;
        }
    }
    let salt = from_b64(o.get("salt").and_then(Value::as_str).unwrap_or(""));
    let iv = from_b64(o.get("iv").and_then(Value::as_str).unwrap_or(""));
    if salt.len() != 16 || iv.len() != 12 {
        return Value::Null;
    }
    let mut out = Map::new();
    out.insert("f".into(), json!(FORMAT));
    out.insert("v".into(), json!(VERSION));
    out.insert("it".into(), json!(it));
    for k in ["salt", "iv", "ct"] {
        out.insert(k.into(), o.get(k).cloned().unwrap_or(Value::Null));
    }
    Value::Object(out)
}

type HmacSha256 = Hmac<Sha256>;

/// PBKDF2-HMAC-SHA-256 (WebCrypto's deriveKey for this blob).
fn pbkdf2_sha256(pass: &[u8], salt: &[u8], iterations: u32, dk_len: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(dk_len);
    let mut block: u32 = 1;
    while out.len() < dk_len {
        let mut mac = <HmacSha256 as Mac>::new_from_slice(pass).unwrap_or_else(|_| unreachable_hmac());
        mac.update(salt);
        mac.update(&block.to_be_bytes());
        let mut u = mac.finalize().into_bytes().to_vec();
        let mut t = u.clone();
        for _ in 1..iterations.max(1) {
            let mut m = <HmacSha256 as Mac>::new_from_slice(pass).unwrap_or_else(|_| unreachable_hmac());
            m.update(&u);
            u = m.finalize().into_bytes().to_vec();
            for (a, b) in t.iter_mut().zip(&u) {
                *a ^= *b;
            }
        }
        out.extend_from_slice(&t);
        block = block.wrapping_add(1);
    }
    out.truncate(dk_len);
    out
}

fn unreachable_hmac() -> HmacSha256 {
    <HmacSha256 as Mac>::new_from_slice(&[0u8; 32]).unwrap_or_else(|_| unreachable!())
}

/// `deriveKey(pass, saltB64, it)`: the 32-byte AES-GCM key (the passphrase normalized NFKC, as WebCrypto's import).
pub fn derive_key(pass: &str, salt_b64: &str, iterations: u32) -> Option<[u8; 32]> {
    let salt = from_b64(salt_b64);
    let norm: String = pass.nfkc().collect();
    let key = pbkdf2_sha256(norm.as_bytes(), &salt, iterations, 32);
    let mut out = [0u8; 32];
    out.copy_from_slice(&key);
    Some(out)
}

/// `seal(key, saltB64, it, payload)` with a caller-supplied 12-byte IV (the browser gets a random one).
pub fn seal_with_iv(key: &[u8; 32], salt_b64: &str, iterations: u32, payload: &Value, iv: &[u8; 12]) -> Value {
    let Ok(cipher) = Aes256Gcm::new_from_slice(key) else { return Value::Null };
    let aad = format!("{FORMAT}/1");
    let text = crate::json::stringify(payload);
    let Ok(ct) = cipher.encrypt(Nonce::from_slice(iv), Payload { msg: text.as_bytes(), aad: aad.as_bytes() }) else {
        return Value::Null;
    };
    json!({
        "f": FORMAT, "v": VERSION, "it": iterations, "salt": salt_b64,
        "iv": to_b64(iv), "ct": to_b64(&ct),
    })
}

/// `openBlob(key, blob)`: the payload, or None for a wrong key, altered blob or malformed JSON.
pub fn open_blob(key: &[u8; 32], blob: &Value) -> Option<Value> {
    let o = blob.as_object()?;
    let salt = o.get("salt")?.as_str()?;
    let iv = from_b64(o.get("iv")?.as_str()?);
    let ct = from_b64(o.get("ct")?.as_str()?);
    if salt.is_empty() || iv.len() != 12 || ct.is_empty() {
        return None;
    }
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    let aad = format!("{FORMAT}/1");
    let pt = cipher.decrypt(Nonce::from_slice(&iv), Payload { msg: &ct, aad: aad.as_bytes() }).ok()?;
    let text = String::from_utf8(pt).ok()?;
    serde_json::from_str::<Value>(&text).ok()
}
