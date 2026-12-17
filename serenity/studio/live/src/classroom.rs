//! The class room's sealing (`live-classroom.js`'s `newKeyPair`, `pairKey`, `seal`, `open`): an X25519 key pair, the
//! per-room and per-direction key from HKDF-SHA-256 over the shared secret (salt "cadcraft-class-room/1", info
//! "session|room|dir"), and XChaCha20-Poly1305 with a 24-byte nonce written in front of the ciphertext and tag.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use curve25519_dalek::constants::X25519_BASEPOINT;
use curve25519_dalek::montgomery::MontgomeryPoint;
use hkdf::Hkdf;
use sha2::Sha256;

/// The HKDF salt (`te.encode('cadcraft-class-room/1')`).
pub const CLASS_LABEL: &[u8] = b"cadcraft-class-room/1";

/// `newKeyPair()`: a random 32-byte secret key and its X25519 public key. None when the OS random source fails.
pub fn new_key_pair() -> Option<([u8; 32], [u8; 32])> {
    let b = crate::crypto::random(32)?;
    let mut sk = [0u8; 32];
    sk.copy_from_slice(&b);
    Some((sk, public_of(&sk)))
}

/// The X25519 public key of a secret key (the scalar is clamped, as in the JS).
pub fn public_of(sk: &[u8; 32]) -> [u8; 32] {
    X25519_BASEPOINT.mul_clamped(*sk).0
}

/// The X25519 shared secret between a secret key and the other side's public key.
pub fn shared(sk: &[u8; 32], pk: &[u8; 32]) -> [u8; 32] {
    MontgomeryPoint(*pk).mul_clamped(*sk).0
}

/// `pairKey(sk, otherPk, session, room, dir)`: 32 bytes of HKDF-SHA-256 over the X25519 shared secret with
/// [`CLASS_LABEL`] as the salt and "session|room|dir" as the info. None when a key is not 32 bytes.
pub fn pair_key(sk: &[u8], other_pk: &[u8], session: &str, room: &str, dir: &str) -> Option<[u8; 32]> {
    let sk: [u8; 32] = sk.try_into().ok()?;
    let pk: [u8; 32] = other_pk.try_into().ok()?;
    let sh = shared(&sk, &pk);
    let mut out = [0u8; 32];
    let info = format!("{session}|{room}|{dir}");
    Hkdf::<Sha256>::new(Some(CLASS_LABEL), &sh).expand(info.as_bytes(), &mut out).ok()?;
    Some(out)
}

/// `seal(key, bytes)`: 24 random nonce bytes, then XChaCha20-Poly1305's ciphertext and tag.
pub fn seal(key: &[u8; 32], bytes: &[u8]) -> Option<Vec<u8>> {
    let nonce = crate::crypto::random(24)?;
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key));
    let ct = cipher.encrypt(XNonce::from_slice(&nonce), bytes).ok()?;
    let mut out = nonce;
    out.extend_from_slice(&ct);
    Some(out)
}

/// `open(key, data)`: the plain bytes, or None for anything that does not open (wrong key, altered, too short).
pub fn open(key: &[u8; 32], data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 24 + 16 {
        return None;
    }
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key));
    cipher.decrypt(XNonce::from_slice(&data[..24]), &data[24..]).ok()
}

/// `roomOf(c)` of the class room controller: a client's room — "s" and its number.
pub fn room_of(c: f64) -> String {
    format!("s{}", c as u64)
}

/// `hex(b)`: the lower-case hex of bytes.
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `unhex(s)`: exactly 64 lower-case hex characters → 32 bytes; None for anything else.
pub fn unhex(s: &str) -> Option<[u8; 32]> {
    if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// `keyFor(studentC, dir)`'s key: the other side's public key is the 64-char hex `cls.pk` in their presence (the
/// student's when hosting, the host's when a student, which the caller picks); the room key is [`pair_key`] over this
/// window's secret key, that public key, `session`, the room `s<student>` and the direction (`s` or `t`). None when
/// the presence has no valid `cls.pk`.
pub fn room_key(sk: &[u8; 32], student_c: f64, dir: &str, session: &str, other_presence: Option<&serde_json::Value>) -> Option<[u8; 32]> {
    let pk = other_presence.and_then(|p| p.get("cls")).and_then(|c| c.get("pk")).and_then(|v| v.as_str())?;
    let other = unhex(pk)?;
    pair_key(sk, &other, session, &room_of(student_c), dir)
}
