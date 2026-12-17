//! `live-crypto.js` (the host-free code / link / picture helpers): short join codes, the LAN room tag, the invite-link
//! secret and the assertion picture hash. The SPAKE2 handshake and frame seal are cc-live's (the desktop shell's Rust
//! crypto), not duplicated here.

use sha2::{Digest, Sha256};

pub const CODE_ALPHABET: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const B64: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// A short code `TT-SSSSS` as typed (case, spaces, dash; O→0, I/L→1) → (tag, secret, context), or None.
pub fn parse_code(code: &str) -> Option<(String, String, String)> {
    let mut s = String::new();
    for ch in code.to_uppercase().chars() {
        if ch == ' ' || ch == '-' {
            continue;
        }
        let c = match ch {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        if !CODE_ALPHABET.contains(c) {
            return None;
        }
        s.push(c);
    }
    if s.chars().count() != 7 {
        return None;
    }
    let tag: String = s.chars().take(2).collect();
    let secret: String = s.chars().skip(2).collect();
    let context = format!("lan:{tag}");
    Some((tag, secret, context))
}

/// `newCode()` from 7 random bytes (each masked to 5 bits).
pub fn new_code_from(bytes: &[u8]) -> String {
    let mut c = String::new();
    for i in 0..7 {
        let b = usize::from(bytes.get(i).copied().unwrap_or(0)) & 31;
        c.push(CODE_ALPHABET.chars().nth(b).unwrap_or('0'));
    }
    format!("{}-{}", &c[..2], &c[2..])
}

/// `roomTag(room)`: 8 Crockford characters from SHA-256("cadcraft-live/1 room " + room).
pub fn room_tag(room: &str) -> String {
    let mut h = Sha256::new();
    h.update(format!("cadcraft-live/1 room {room}").as_bytes());
    let d = h.finalize();
    let bits = d.iter().take(5).fold(0u64, |n, x| (n << 8) | u64::from(*x));
    let mut t = String::new();
    for i in 0..8 {
        let idx = ((bits >> (35 - 5 * i)) & 31) as usize;
        t.push(CODE_ALPHABET.chars().nth(idx).unwrap_or('0'));
    }
    t
}

/// base64url (no padding) → bytes, or None when it isn't.
pub fn from_b64url(s: &str) -> Option<Vec<u8>> {
    let (mut bits, mut n, mut out) = (0u32, 0u32, Vec::new());
    for ch in s.chars() {
        let v = B64.find(ch)? as u32;
        bits = (bits << 6) | v;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push(((bits >> n) & 255) as u8);
            bits &= (1 << n) - 1;
        }
    }
    if bits != 0 || s.chars().count() % 4 == 1 {
        return None;
    }
    Some(out)
}

/// base64url (no padding).
pub fn to_b64url(b: &[u8]) -> String {
    let mut s = String::new();
    let mut i = 0usize;
    while i < b.len() {
        let chunk = &b[i..b.len().min(i + 3)];
        let v = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        for k in 0..=chunk.len() {
            let idx = ((v >> (18 - 6 * k)) & 63) as usize;
            s.push(B64.chars().nth(idx).unwrap_or('A'));
        }
        i += 3;
    }
    s
}

/// An invite link's fragment (leading `#` fine) → 16–32 secret bytes, or None.
pub fn parse_link_secret(fragment: &str) -> Option<Vec<u8>> {
    let f = fragment.strip_prefix('#').unwrap_or(fragment);
    let out = from_b64url(f)?;
    if out.len() < 16 || out.len() > 32 {
        return None;
    }
    Some(out)
}

/// A new 128-bit invite secret from 16 random bytes.
pub fn new_link_secret_from(bytes: &[u8; 16]) -> String {
    to_b64url(bytes)
}

/// `pictureMatches(bytes, pic)`: SHA-256 hex equals the assertion's picture hash (≤ 16 KiB).
pub fn picture_matches(bytes: &[u8], pic: &str) -> bool {
    if bytes.len() > 16384 {
        return false;
    }
    let d = Sha256::digest(bytes);
    d.iter().map(|x| format!("{x:02x}")).collect::<String>() == pic
}

pub const ASSERTION_KEYS: [(&str, &str); 1] = [("a1f5b9cc", "e2Bo1-R1Hnd9kDkp3I7LvT1kZWGMm1Ha2K_XRQVW6DY")];

fn assertion_claims(body: &[u8]) -> Option<serde_json::Value> {
    let text = std::str::from_utf8(body).ok()?;
    serde_json::from_str::<serde_json::Value>(text).ok()
}

/// `verifyAssertion(token, { aud, now, keys, skew })` → `{ ok: true, name, sub, verified, pic }` or
/// `{ ok: false, reason }` (format | key | signature | expired | audience).
pub fn verify_assertion(token: &str, aud: Option<&str>, now: f64, keys: &[(&str, &str)], skew: f64) -> serde_json::Value {
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    use serde_json::json;
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 || parts[0] != "v1" || parts[1].len() < 20 || parts[1].len() > 2000 || parts[2].len() != 86 {
        return json!({"ok": false, "reason": "format"});
    }
    let (Some(body), Some(sig)) = (from_b64url(parts[1]), from_b64url(parts[2])) else {
        return json!({"ok": false, "reason": "format"});
    };
    let Some(claims) = assertion_claims(&body) else { return json!({"ok": false, "reason": "format"}) };
    if claims.get("v").and_then(serde_json::Value::as_f64) != Some(1.0) || claims.get("name").and_then(serde_json::Value::as_str).is_none()
    {
        return json!({"ok": false, "reason": "format"});
    }
    let kid = claims.get("kid").and_then(serde_json::Value::as_str).unwrap_or("");
    let Some((_, key)) = keys.iter().find(|(k, _)| *k == kid) else { return json!({"ok": false, "reason": "key"}) };
    let Some(pub_bytes) = from_b64url(key).filter(|b| b.len() == 32) else { return json!({"ok": false, "reason": "key"}) };
    let mut pub_arr = [0u8; 32];
    pub_arr.copy_from_slice(&pub_bytes);
    let Ok(vk) = VerifyingKey::from_bytes(&pub_arr) else { return json!({"ok": false, "reason": "key"}) };
    let Ok(s) = Signature::from_slice(&sig) else { return json!({"ok": false, "reason": "signature"}) };
    let mut msg = b"cadcraft-live-assertion/1.".to_vec();
    msg.extend_from_slice(parts[1].as_bytes());
    if vk.verify(&msg, &s).is_err() {
        return json!({"ok": false, "reason": "signature"});
    }
    let exp = claims.get("exp").and_then(serde_json::Value::as_f64).unwrap_or(f64::NAN);
    let iat = claims.get("iat").and_then(serde_json::Value::as_f64).unwrap_or(f64::NAN);
    if !(exp + skew > now) || !(iat - skew <= now) {
        return json!({"ok": false, "reason": "expired"});
    }
    if aud.is_none() || claims.get("aud").and_then(serde_json::Value::as_str) != aud {
        return json!({"ok": false, "reason": "audience"});
    }
    let pic = claims.get("pic").cloned().unwrap_or(serde_json::Value::Null);
    json!({
        "ok": true,
        "name": claims.get("name").cloned().unwrap_or(serde_json::Value::Null),
        "sub": claims.get("sub").cloned().unwrap_or(serde_json::Value::Null),
        "verified": claims.get("verified").and_then(serde_json::Value::as_bool).unwrap_or(false),
        "pic": if pic.is_null() { serde_json::Value::Null } else { pic },
    })
}

/// `assertionAudience(session)`: base64url of `session.exporter('assertion')`; the caller passes those 32 bytes from
/// the live session (cc-live's `Session::exporter`) so this module stays free of the SPAKE2 layer.
pub fn assertion_audience(exporter: &[u8]) -> String {
    to_b64url(exporter)
}
