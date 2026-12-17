//! `private-notes.js` (the untrusted-blob and base64 parts): the sealed blob is `{ f: 'cc-private-notes', v: 1, it,
//! salt, iv, ct }` in base64. `clean_blob` accepts only a well-formed blob; the PBKDF2/AES-GCM sealing and the
//! keychain's IndexedDB store are the host's (WebCrypto / browser) — see the open list in docs/gaps.md.

use serde_json::{Map, Value, json};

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
