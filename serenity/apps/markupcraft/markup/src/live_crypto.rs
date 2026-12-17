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
