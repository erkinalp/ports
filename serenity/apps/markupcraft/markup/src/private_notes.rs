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

/// Where the keychain's one record lives (the browser's IndexedDB `kv` store, `me` key; hosts can use a file).
pub trait KeyStore {
    fn get(&mut self) -> Option<Value>;
    fn set(&mut self, v: &Value);
    fn clear(&mut self);
}

/// Random bytes for a new salt / IV (the page's `crypto.getRandomValues`; tests pass a fixed source).
pub trait Random {
    fn bytes(&mut self, n: usize) -> Vec<u8>;
}

#[derive(Clone, Default)]
struct Me {
    primary: String,
    it: u32,
    check: Value,
    remember: bool,
}

/// One writer's keys on this device (`createKeychain`, without the page's async store).
pub struct Keychain<'a> {
    store: &'a mut dyn KeyStore,
    rng: &'a mut dyn Random,
    me: Option<Me>,
    keys: Vec<(String, [u8; 32])>,
}

fn b64_key(k: &[u8; 32]) -> String {
    to_b64(k)
}
fn unb64_key(s: &str) -> Option<[u8; 32]> {
    let b = from_b64(s);
    if b.len() != 32 {
        return None;
    }
    let mut k = [0u8; 32];
    k.copy_from_slice(&b);
    Some(k)
}

impl<'a> Keychain<'a> {
    pub fn new(store: &'a mut dyn KeyStore, rng: &'a mut dyn Random) -> Self {
        Keychain { store, rng, me: None, keys: Vec::new() }
    }

    /// `state`: `off` (never set up here) | `locked` | `open`.
    pub fn state(&self) -> &'static str {
        match &self.me {
            None => "off",
            Some(m) if self.keys.iter().any(|(s, _)| *s == m.primary) => "open",
            Some(_) => "locked",
        }
    }

    fn persist(&mut self) {
        let Some(m) = &self.me else { return };
        let keys: Vec<Value> =
            if m.remember { self.keys.iter().map(|(s, k)| json!({"salt": s, "key": b64_key(k)})).collect() } else { Vec::new() };
        let rec = json!({"primary": m.primary, "it": m.it, "check": m.check, "remember": m.remember, "keys": keys});
        self.store.set(&rec);
    }

    /// `load()`.
    pub fn load(&mut self) -> &'static str {
        let rec = self.store.get();
        let Some(o) = rec.as_ref().and_then(Value::as_object) else {
            self.me = None;
            self.keys.clear();
            return "off";
        };
        let check = o.get("check").cloned().unwrap_or(Value::Null);
        let primary = o.get("primary").and_then(Value::as_str).map(str::to_string);
        if primary.is_none() || clean_blob(&check).is_null() {
            self.me = None;
            self.keys.clear();
            return "off";
        }
        let Some(primary) = primary else { return "off" };
        let it = o
            .get("it")
            .and_then(Value::as_f64)
            .filter(|x| x.fract() == 0.0 && *x >= 100_000.0 && *x <= 10_000_000.0)
            .unwrap_or(ITERATIONS as f64) as u32;
        self.me = Some(Me { primary, it, check, remember: o.get("remember").and_then(Value::as_bool) == Some(true) });
        self.keys.clear();
        for k in o.get("keys").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            if let (Some(salt), Some(key)) =
                (k.get("salt").and_then(Value::as_str), k.get("key").and_then(Value::as_str).and_then(unb64_key))
            {
                self.keys.push((salt.to_string(), key));
            }
        }
        self.state()
    }

    fn add_others(&mut self, pass: &str, blobs: &[Value]) -> usize {
        let mut salts: Vec<(String, u32)> = Vec::new();
        for b in blobs {
            let clean = clean_blob(b);
            let Some(o) = clean.as_object() else { continue };
            let Some(salt) = o.get("salt").and_then(Value::as_str) else { continue };
            if self.keys.iter().any(|(s, _)| s == salt) || salts.iter().any(|(s, _)| s == salt) {
                continue;
            }
            let it = o.get("it").and_then(Value::as_f64).unwrap_or(ITERATIONS as f64) as u32;
            salts.push((salt.to_string(), it));
            if salts.len() >= 8 {
                break;
            }
        }
        let mut added = 0usize;
        for (salt, it) in salts {
            let Some(key) = derive_key(pass, &salt, it) else { continue };
            let clean = get_blob_for_salt(blobs, &salt);
            if let Some(b) = clean
                && open_blob(&key, &b).is_some()
            {
                self.keys.push((salt, key));
                added += 1;
            }
        }
        added
    }

    /// `unlock(pass, { remember, blobs })` → `{ ok, code?, created, added }`.
    pub fn unlock(&mut self, pass: &str, remember: bool, blobs: &[Value]) -> Value {
        if pass.encode_utf16().count() < MIN_PASS {
            return json!({"ok": false, "code": "short"});
        }
        let mut created = false;
        if self.me.is_none() {
            let salt_b = self.rng.bytes(16);
            let salt = to_b64(&salt_b);
            let Some(key) = derive_key(pass, &salt, ITERATIONS as u32) else {
                return json!({"ok": false, "code": "short"});
            };
            let iv_b = self.rng.bytes(12);
            let mut iv = [0u8; 12];
            iv.copy_from_slice(&iv_b[..12]);
            let check = seal_with_iv(&key, &salt, ITERATIONS as u32, &json!("cc-private-notes-check-1"), &iv);
            self.keys = vec![(salt.clone(), key)];
            self.me = Some(Me { primary: salt, it: ITERATIONS as u32, check, remember });
            created = true;
        } else {
            let m = self.me.clone().unwrap_or_default();
            let key = match self.keys.iter().find(|(s, _)| *s == m.primary) {
                Some((_, k)) => *k,
                None => match derive_key(pass, &m.primary, m.it) {
                    Some(k) => k,
                    None => return json!({"ok": false, "code": "wrong"}),
                },
            };
            let opened = open_blob(&key, &m.check);
            if opened != Some(json!("cc-private-notes-check-1")) {
                return json!({"ok": false, "code": "wrong"});
            }
            if let Some(slot) = self.keys.iter_mut().find(|(s, _)| *s == m.primary) {
                slot.1 = key;
            } else {
                self.keys.push((m.primary.clone(), key));
            }
            if let Some(me) = self.me.as_mut() {
                me.remember = remember;
            }
        }
        let added = self.add_others(pass, blobs);
        self.persist();
        json!({"ok": true, "created": created, "added": added})
    }

    /// Another passphrase or device of this writer's: keys added for `blobs`.
    pub fn add_passphrase(&mut self, pass: &str, blobs: &[Value]) -> usize {
        let Some(m) = &self.me else { return 0 };
        if !self.keys.iter().any(|(s, _)| *s == m.primary) {
            return 0;
        }
        let added = self.add_others(pass, blobs);
        if added > 0 {
            self.persist();
        }
        added
    }

    pub fn lock(&mut self) {
        self.keys.clear();
        if self.me.is_some() {
            self.persist();
        }
    }

    pub fn forget(&mut self) {
        self.me = None;
        self.keys.clear();
        self.store.clear();
    }

    pub fn seal_payload(&mut self, payload: &Value) -> Option<Value> {
        let m = self.me.clone()?;
        let key = self.keys.iter().find(|(s, _)| *s == m.primary).map(|(_, k)| *k)?;
        let iv_b = self.rng.bytes(12);
        let mut iv = [0u8; 12];
        iv.copy_from_slice(&iv_b[..12]);
        Some(seal_with_iv(&key, &m.primary, m.it, payload, &iv))
    }

    pub fn open_payload(&self, blob: &Value) -> Option<Value> {
        let clean = clean_blob(blob);
        let salt = clean.get("salt").and_then(Value::as_str)?;
        let key = self.keys.iter().find(|(s, _)| s == salt).map(|(_, k)| *k)?;
        open_blob(&key, &clean)
    }
}

fn get_blob_for_salt(blobs: &[Value], salt: &str) -> Option<Value> {
    blobs.iter().map(clean_blob).find(|b| b.get("salt").and_then(Value::as_str) == Some(salt))
}
