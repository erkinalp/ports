//! `live-classroom.js` (the host-free parts used before the crypto/controller): the class protocol constants, the opaque
//! envelope builder/checker and the "ago" word key. Crypto (X25519/XChaCha20-Poly1305) and the page controller are the
//! UI/host side.

use serde_json::{Map, Value, json};

pub const CLASS_VERSION: i64 = 1;
pub const THUMB_EVERY: f64 = 5000.0;
pub const THUMB_MIN_GAP: f64 = 2500.0;
pub const THUMB_W: f64 = 192.0;
pub const THUMB_H: f64 = 120.0;
pub const MAX_THUMB: usize = 32 * 1024;
pub const MAX_COPY: usize = 3 * 1024 * 1024;
pub const CHUNK: usize = 400 * 1024;
pub const SNAP_EVERY: usize = 100;
pub const OPS_KEEP: usize = 1024 * 1024;

/// `roomOf(c)`: the room key `s<number>`.
pub fn room_of(c: f64) -> String {
    format!("s{}", crate::js::num_to_string(c))
}

/// `wireOp(room, dir, kind, sealed, x)`.
pub fn wire_op(room: &str, dir: &str, kind: &str, sealed: &Value, x: Option<&Value>) -> Value {
    let mut o = Map::new();
    o.insert("op".into(), json!("cls"));
    o.insert("r".into(), json!(room));
    o.insert("d".into(), json!(dir));
    o.insert("k".into(), json!(kind));
    o.insert("b".into(), sealed.clone());
    if let Some(x) = x.filter(|v| crate::js::truthy(Some(v))) {
        o.insert("x".into(), x.clone());
    }
    Value::Object(o)
}

/// `isClsOp(o)`.
pub fn is_cls_op(o: Option<&Value>) -> bool {
    o.and_then(Value::as_object).and_then(|m| m.get("op")).and_then(Value::as_str) == Some("cls")
}

fn byte_len(b: Option<&Value>) -> Option<usize> {
    match b? {
        Value::Array(a) => Some(a.len()),
        Value::Object(m) => m.get("length").and_then(Value::as_f64).filter(|x| *x >= 0.0).map(|x| x as usize),
        _ => None,
    }
}

/// `checkWireOps(ops)`: null when accepted, else the refusal code (`malformed` | `too big`).
pub fn check_wire_ops(ops: &Value) -> Option<&'static str> {
    let Some(list) = ops.as_array() else { return Some("malformed") };
    if list.is_empty() || list.len() > 8 {
        return Some("malformed");
    }
    for o in list {
        let ok = is_cls_op(Some(o))
            && o.get("r").and_then(Value::as_str).is_some_and(|r| {
                let b = r.as_bytes();
                b.len() >= 2 && b[0] == b's' && b[1..].iter().all(u8::is_ascii_digit) && b.len() <= 10
            })
            && matches!(o.get("d").and_then(Value::as_str), Some("s" | "t"))
            && o.get("k").and_then(Value::as_str).is_some_and(|k| k.len() <= 2);
        if !ok {
            return Some("malformed");
        }
        match byte_len(o.get("b")) {
            None => return Some("malformed"),
            Some(n) if n > 900 * 1024 => return Some("too big"),
            Some(_) => {}
        }
    }
    None
}

/// `agoParts(ms)` → (key, n).
pub fn ago_parts(ms: f64) -> (String, f64) {
    let s = crate::js::round((ms / 1000.0).max(0.0));
    if s < 90.0 {
        return ("live.cr.ago.s".into(), s);
    }
    let m = crate::js::round(s / 60.0);
    if m < 90.0 {
        return ("live.cr.ago.m".into(), m);
    }
    ("live.cr.ago.h".into(), crate::js::round(m / 60.0))
}

// ---- the teacher's store: copies, times, pictures (memory only) ----

use std::collections::BTreeMap;

/// The length of the JS `pack()` (msgpack) of a JSON-shaped value: the same headings, integers, floats, strings and
/// containers live-client.js writes. (No binary values in an ops array; strings are UTF-8.)
pub fn msgpack_len(v: &Value) -> usize {
    fn int(n: i64) -> usize {
        if n >= 0 {
            if n < 128 {
                1
            } else if n < 0x100 {
                2
            } else if n < 0x10000 {
                3
            } else if n < 0x1_0000_0000 {
                5
            } else {
                9
            }
        } else if n >= -32 {
            1
        } else if n >= -128 {
            2
        } else if n >= -32768 {
            3
        } else if n >= -0x8000_0000 {
            5
        } else {
            9
        }
    }
    fn head(n: usize) -> usize {
        if n < 16 {
            1
        } else if n < 0x10000 {
            3
        } else {
            5
        }
    }
    fn str_len(s: &str) -> usize {
        let n = s.len();
        if n < 32 {
            1 + n
        } else if n < 0x100 {
            2 + n
        } else if n < 0x10000 {
            3 + n
        } else {
            5 + n
        }
    }
    match v {
        Value::Null | Value::Bool(_) => 1,
        Value::Number(x) => {
            let f = x.as_f64().unwrap_or(f64::NAN);
            if f.is_finite() && f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_991.0 { int(f as i64) } else { 9 }
        }
        Value::String(s) => str_len(s),
        Value::Array(a) => head(a.len()) + a.iter().map(msgpack_len).sum::<usize>(),
        Value::Object(o) => head(o.len()) + o.iter().map(|(k, v)| str_len(k) + msgpack_len(v)).sum::<usize>(),
    }
}

fn size_of_ops(ops: &Value) -> usize {
    msgpack_len(ops)
}

fn bytes_of(v: &Value) -> Option<Vec<u8>> {
    let a = v.as_array()?;
    let mut out = Vec::with_capacity(a.len());
    for x in a {
        let n = x.as_f64()?;
        if !n.is_finite() || n < 0.0 || n > 255.0 || n.fract() != 0.0 {
            return None;
        }
        out.push(n as u8);
    }
    Some(out)
}

#[derive(Clone, Default)]
struct OpEntry {
    i: i64,
    j: i64,
    ops: Value,
    size: usize,
}

#[derive(Clone, Default)]
struct Parts {
    id: String,
    of: usize,
    got: BTreeMap<usize, Vec<u8>>,
    enc: String,
    upto: i64,
    tj: i64,
}

#[derive(Clone, Default)]
pub struct Room {
    pub r: String,
    pub c: i64,
    pub name: String,
    pub edits: usize,
    pub last_edit: f64,
    pub thumb: Option<Value>,
    pub thumb_at: f64,
    pub thumbs: usize,
    pub thumbs_dropped: usize,
    pub snap: Option<Vec<u8>>,
    pub snap_at: f64,
    ops: Vec<OpEntry>,
    pub ops_bytes: usize,
    parts: Option<Parts>,
    pub tsent: i64,
    pub big: bool,
    pub seen_i: i64,
    pub want_snap: bool,
    pub gaps: usize,
}

/// The teacher's class-room store (`ClassStore`), in memory only.
#[derive(Default)]
pub struct ClassStore {
    pub now: f64,
    pub rooms: BTreeMap<String, Room>,
}

impl ClassStore {
    pub fn new(now: f64) -> Self {
        ClassStore { now, rooms: BTreeMap::new() }
    }

    pub fn room(&mut self, r: &str, c: i64, name: &str) -> &mut Room {
        let x = self.rooms.entry(r.to_string()).or_insert_with(|| Room { r: r.to_string(), ..Default::default() });
        if c != 0 {
            x.c = c;
        }
        if !name.is_empty() {
            x.name = name.to_string();
        }
        x
    }

    /// A student's edit `{i, ops}`: counted, timed and kept after the snapshot it follows.
    pub fn on_ops(&mut self, r: &str, p: &Value) -> bool {
        let Some(o) = p.as_object() else { return false };
        let i = o.get("i").and_then(Value::as_f64).filter(|n| n.fract() == 0.0 && *n > 0.0).unwrap_or(0.0) as i64;
        let ops = o.get("ops").cloned().unwrap_or(Value::Null);
        if i <= 0 || !ops.is_array() {
            return false;
        }
        let now = self.now;
        let x = self.room(r, 0, "");
        if i <= x.seen_i {
            return false;
        }
        if x.seen_i != 0 && i != x.seen_i + 1 {
            x.gaps += 1;
            x.want_snap = true;
        }
        x.seen_i = i;
        let size = size_of_ops(&ops);
        x.ops.push(OpEntry { i, j: 0, ops, size });
        x.ops_bytes += size;
        x.edits += 1;
        x.last_edit = now;
        if x.ops_bytes > OPS_KEEP {
            x.want_snap = true;
        }
        true
    }

    /// The teacher's own edit while helping `{ops}`; returns `tsent`.
    pub fn on_teacher_ops(&mut self, r: &str, ops: &Value) -> i64 {
        let x = self.room(r, 0, "");
        x.tsent += 1;
        let size = size_of_ops(ops);
        x.ops.push(OpEntry { i: 0, j: x.tsent, ops: ops.clone(), size });
        x.ops_bytes += size;
        x.tsent
    }

    /// One piece of a snapshot `{id, i, of, enc, upto, tj, data}`; the assembled snapshot on the last piece.
    pub fn on_snap_piece(&mut self, r: &str, p: &Value) -> Option<Value> {
        let o = p.as_object()?;
        let of = o.get("of").and_then(Value::as_f64).filter(|x| x.fract() == 0.0 && *x >= 1.0 && *x <= 64.0)? as usize;
        let i = o.get("i").and_then(Value::as_f64).filter(|x| x.fract() == 0.0 && *x >= 0.0 && (*x as usize) < of)? as usize;
        let data = bytes_of(o.get("data")?)?;
        let id = o.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let enc = o.get("enc").and_then(Value::as_str).unwrap_or("").to_string();
        let upto = o.get("upto").and_then(Value::as_f64).unwrap_or(0.0) as i64;
        let tj = o.get("tj").and_then(Value::as_f64).unwrap_or(0.0) as i64;
        let x = self.room(r, 0, "");
        let fresh = !matches!(&x.parts, Some(parts) if parts.id == id);
        if fresh {
            x.parts = Some(Parts { id, of, got: BTreeMap::new(), enc, upto, tj });
        }
        let parts = x.parts.as_mut()?;
        parts.got.insert(i, data);
        if parts.got.len() < parts.of {
            return None;
        }
        let parts_ = x.parts.take()?;
        let mut bytes = Vec::new();
        for k in 0..parts_.of {
            let d = parts_.got.get(&k)?;
            bytes.extend_from_slice(d);
        }
        Some(serde_json::json!({"bytes": bytes, "enc": parts_.enc, "upto": parts_.upto, "tj": parts_.tj}))
    }

    /// A decoded snapshot replaces the copy; edits it already contains are dropped, later ones stay.
    pub fn set_snapshot(&mut self, r: &str, raw: Vec<u8>, upto: i64, tj: i64) {
        let now = self.now;
        let x = self.room(r, 0, "");
        x.snap = Some(raw);
        x.snap_at = now;
        x.want_snap = false;
        x.ops.retain(|o| if o.j != 0 { o.j > tj } else { o.i > upto });
        x.ops_bytes = x.ops.iter().map(|o| o.size).sum();
        x.big = false;
    }

    /// A picture: ignored if too soon after the last, too big, or not a known image.
    pub fn on_thumb(&mut self, r: &str, p: &Value) -> bool {
        let Some(o) = p.as_object() else { return false };
        let Some(img) = o.get("img").and_then(bytes_of) else { return false };
        if img.len() > MAX_THUMB || img.len() < 8 {
            return false;
        }
        let t = self.now;
        let x = self.room(r, 0, "");
        if x.thumb_at != 0.0 && t - x.thumb_at < THUMB_MIN_GAP {
            x.thumbs_dropped += 1;
            return false;
        }
        let sig = &img;
        let jpeg = sig.get(0) == Some(&0xff) && sig.get(1) == Some(&0xd8);
        let png = sig.get(0) == Some(&0x89) && sig.get(1) == Some(&0x50);
        let webp = sig.get(0) == Some(&0x52) && sig.get(1) == Some(&0x49) && sig.get(8) == Some(&0x57);
        if !(jpeg || png || webp) {
            return false;
        }
        let w = o.get("w").and_then(Value::as_f64).unwrap_or(0.0) as i64;
        let h = o.get("h").and_then(Value::as_f64).unwrap_or(0.0) as i64;
        let mime = if jpeg {
            "image/jpeg"
        } else if png {
            "image/png"
        } else {
            "image/webp"
        };
        x.thumb = Some(serde_json::json!({"img": img, "w": w.min(512), "h": h.min(512), "mime": mime}));
        x.thumb_at = t;
        x.thumbs += 1;
        true
    }

    /// The copy as the snapshot plus the edits after it, or null while no snapshot has come.
    pub fn copy(&self, r: &str) -> Value {
        let Some(x) = self.rooms.get(r) else { return Value::Null };
        let Some(snap) = &x.snap else { return Value::Null };
        let ops: Vec<Value> = x.ops.iter().map(|o| o.ops.clone()).collect();
        serde_json::json!({"snap": snap, "ops": ops})
    }

    pub fn forget(&mut self, r: &str) {
        self.rooms.remove(r);
    }

    pub fn clear(&mut self) {
        self.rooms.clear();
    }
}

/// `markerBytes()`: msgpack `{ cls: 1 }` — the host's snapshot marker for a class room.
pub fn marker_bytes() -> Vec<u8> {
    vec![0x81, 0xa3, b'c', b'l', b's', 0x01]
}

fn read_str(b: &[u8], i: &mut usize) -> Option<String> {
    let n = match *b.get(*i)? {
        x @ 0xa0..=0xbf => {
            *i += 1;
            (x & 0x1f) as usize
        }
        0xd9 => {
            let n = *b.get(*i + 1)? as usize;
            *i += 2;
            n
        }
        0xda => {
            let n = u16::from_be_bytes([*b.get(*i + 1)?, *b.get(*i + 2)?]) as usize;
            *i += 3;
            n
        }
        0xdb => {
            let n = u32::from_be_bytes([*b.get(*i + 1)?, *b.get(*i + 2)?, *b.get(*i + 3)?, *b.get(*i + 4)?]) as usize;
            *i += 5;
            n
        }
        _ => return None,
    };
    let s = std::str::from_utf8(b.get(*i..*i + n)?).ok()?.to_string();
    *i += n;
    Some(s)
}

fn read_int(b: &[u8], i: &mut usize) -> Option<i64> {
    let x = *b.get(*i)?;
    *i += 1;
    Some(match x {
        0x00..=0x7f => i64::from(x),
        0xcc => {
            let v = *b.get(*i)?;
            *i += 1;
            i64::from(v)
        }
        0xcd => {
            let n = u16::from_be_bytes([*b.get(*i)?, *b.get(*i + 1)?]);
            *i += 2;
            i64::from(n)
        }
        0xce => {
            let n = u32::from_be_bytes([*b.get(*i)?, *b.get(*i + 1)?, *b.get(*i + 2)?, *b.get(*i + 3)?]);
            *i += 4;
            i64::from(n)
        }
        0xff => -1,
        _ => return None,
    })
}

/// `isMarker(bytes)`: ≤ 64 bytes, msgpack map `{ cls: 1 }` only.
pub fn is_marker(b: &[u8]) -> bool {
    if b.len() < 3 || b.len() > 64 {
        return false;
    }
    let mut i = 0usize;
    if b.first() != Some(&0x81) {
        return false;
    }
    i += 1;
    let Some(k) = read_str(b, &mut i) else { return false };
    if k != "cls" {
        return false;
    }
    let Some(v) = read_int(b, &mut i) else { return false };
    v == 1 && i == b.len()
}

// ---- the class room's crypto (live-classroom.js X25519 key pairs, HKDF pair keys, XChaCha20-Poly1305) ----

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};

type HmacSha256 = Hmac<Sha256>;

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(key)
        .unwrap_or_else(|_| <HmacSha256 as Mac>::new_from_slice(&[0u8; 32]).unwrap_or_else(|_| unreachable!()));
    mac.update(msg);
    let out = mac.finalize().into_bytes();
    let mut b = [0u8; 32];
    b.copy_from_slice(&out);
    b
}

fn hkdf_sha256(salt: &[u8], ikm: &[u8], info: &[u8]) -> [u8; 32] {
    let prk = hmac_sha256(salt, ikm);
    let mut msg = Vec::with_capacity(info.len() + 1);
    msg.extend_from_slice(info);
    msg.push(1);
    hmac_sha256(&prk, &msg)
}

/// `newKeyPair()` from 32 random secret bytes: `(secret, public)`.
pub fn new_key_pair(sk: &[u8; 32]) -> ([u8; 32], [u8; 32]) {
    let secret = StaticSecret::from(*sk);
    let public = PublicKey::from(&secret);
    (*secret.as_bytes(), *public.as_bytes())
}

/// `pairKey(sk, otherPk, session, room, dir)`: HKDF-SHA-256 over the X25519 shared secret, salt
/// `cadcraft-class-room/1`, info `<session>|<room>|<dir>`.
pub fn pair_key(sk: &[u8; 32], other_pk: &[u8; 32], session: &str, room: &str, dir: &str) -> [u8; 32] {
    let secret = StaticSecret::from(*sk);
    let shared = secret.diffie_hellman(&PublicKey::from(*other_pk)).to_bytes();
    hkdf_sha256(b"cadcraft-class-room/1", &shared, format!("{session}|{room}|{dir}").as_bytes())
}

/// `seal(key, bytes)`: 24-byte nonce + XChaCha20-Poly1305 ciphertext.
pub fn seal_with_nonce(key: &[u8; 32], bytes: &[u8], nonce: &[u8; 24]) -> Vec<u8> {
    let Ok(cipher) = XChaCha20Poly1305::new_from_slice(key) else { return Vec::new() };
    let Ok(ct) = cipher.encrypt(XNonce::from_slice(nonce), bytes) else { return Vec::new() };
    let mut out = Vec::with_capacity(24 + ct.len());
    out.extend_from_slice(nonce);
    out.extend_from_slice(&ct);
    out
}

/// `open(key, data)`: the plain bytes, or None for a wrong key, altered or too short.
pub fn open_with_key(key: &[u8; 32], data: &[u8]) -> Option<Vec<u8>> {
    if data.len() < 24 + 16 {
        return None;
    }
    let (nonce, ct) = data.split_at(24);
    let cipher = XChaCha20Poly1305::new_from_slice(key).ok()?;
    cipher.decrypt(XNonce::from_slice(nonce), ct).ok()
}

/// A student row the teacher's class-room panel shows.
#[derive(Debug, Clone)]
pub struct StudentRow {
    pub r: String,
    pub c: f64,
    pub name: String,
    pub state: &'static str,
    pub last_edit: f64,
    pub edits: f64,
    pub thumb: Option<Value>,
    pub big: bool,
    pub has_copy: bool,
    pub looking: bool,
    pub helping: bool,
}

fn gone_peer(p: &Value) -> bool {
    p.is_null() || matches!(p.get("state").and_then(Value::as_str), Some("gone" | "removed" | "left"))
}

/// `others()` of the class-room controller: peers other than this window, the host and assistants (`of`).
pub fn others_of(peers: &[(f64, Value)], me: f64) -> Vec<(f64, Value)> {
    peers
        .iter()
        .filter(|(c, p)| {
            *c != me
                && !gone_peer(p)
                && !p.get("of").is_some_and(|v| crate::js::truthy(Some(v)))
                && p.get("role").and_then(Value::as_str) != Some("host")
        })
        .cloned()
        .collect()
}

/// The students in the class, sorted by name (case-insensitive) then client; their presence `cls` says whether
/// they are in the class (`ok === 1`) and whether their snapshot is too big.
pub fn roster(
    peers: &[(f64, Value)],
    presence: &[(f64, Value)],
    rooms: &std::collections::BTreeMap<String, Room>,
    me: f64,
    looking: &str,
    helping: bool,
) -> Vec<StudentRow> {
    let mut out = Vec::new();
    for (c, p) in others_of(peers, me) {
        let q = presence.iter().find(|(x, _)| *x == c).map(|(_, v)| v);
        let cls = q.and_then(|v| v.get("cls")).filter(|v| !v.is_null());
        let r = format!("s{}", c as u64);
        let room = rooms.get(&r);
        let in_class = cls.and_then(|cl| cl.get("ok")).and_then(Value::as_f64) == Some(1.0);
        let state = if p.get("state").and_then(Value::as_str) == Some("gone") {
            "away"
        } else if in_class {
            "in"
        } else {
            "joined"
        };
        let big = cls.is_some_and(|cl| cl.get("big").is_some_and(|v| crate::js::truthy(Some(v)))) || room.is_some_and(|x| x.big);
        let name = crate::live_presence::clean_name(p.get("name").and_then(Value::as_str).unwrap_or(""), 24);
        let here = looking == r.as_str();
        out.push(StudentRow {
            r,
            c,
            name: if name.is_empty() { "?".to_string() } else { name },
            state,
            last_edit: room.map(|x| x.last_edit).unwrap_or(0.0),
            edits: room.map(|x| x.edits as f64).unwrap_or(0.0),
            thumb: room.and_then(|x| x.thumb.clone()),
            big,
            has_copy: room.is_some_and(|x| x.snap.is_some()),
            looking: !looking.is_empty() && here,
            helping: helping && !looking.is_empty() && here,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then(a.c.total_cmp(&b.c)));
    out
}

/// How many students are in the class (`in`) and how many are listed.
pub fn counts(rows: &[StudentRow]) -> (usize, usize) {
    (rows.iter().filter(|x| x.state == "in").count(), rows.len())
}

/// `start()`'s preconditions: host role and no student in yet.
pub fn can_start(role: &str, students: usize) -> Result<(), &'static str> {
    if role != "host" {
        return Err("role");
    }
    if students > 0 {
        return Err("busy");
    }
    Ok(())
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

/// The room key for a student and a direction: the other side's public key is the 64-char hex `cls.pk` in their
/// presence; the key is `pair_key` over this window's secret key, that public key, the session, the room `s<student>`
/// and the direction (`s` or `t`).
pub fn room_key(sk: &[u8; 32], student_c: f64, dir: &str, session: &str, other_presence: Option<&Value>) -> Option<[u8; 32]> {
    let pk = other_presence.and_then(|p| p.get("cls")).and_then(|c| c.get("pk")).and_then(Value::as_str)?;
    let other = unhex(pk)?;
    Some(pair_key(sk, &other, session, &room_of(student_c), dir))
}

/// `isOwn(o)`: this edit's `x` is one of `keep` and its direction `d` is this window's shared direction.
pub fn is_own(o: Option<&Value>, keep: &[f64], shared_dir: &str) -> bool {
    let Some(o) = o else { return false };
    let x = o.get("x").and_then(Value::as_f64).filter(|x| *x != 0.0);
    let mine = x.is_some_and(|x| keep.iter().any(|k| *k == x));
    mine && o.get("d").and_then(Value::as_str) == Some(shared_dir)
}

/// The class-room wrapper's `validate(ops)`: a list with class ops is judged by `check_wire_ops` alone; in an
/// ordinary session a list without class ops goes to the app's own verdict (`inner`).
pub fn validate_ops(mode_off: bool, ops: &[Value], inner: Option<String>) -> Option<String> {
    let has_cls = ops.iter().any(|o| is_cls_op(Some(o)));
    if mode_off && !has_cls && inner.is_some() {
        return inner;
    }
    if has_cls {
        return check_wire_ops(&Value::Array(ops.to_vec())).map(str::to_string);
    }
    inner
}

/// The teacher's decision after a student payload opens.
#[derive(Debug, Clone, PartialEq)]
pub enum Ingest {
    Ops { applied: bool, ask_snap: bool },
    SnapPiece(Option<Value>),
    Thumb(bool),
    TooBig,
    Ignored,
}

/// Ingest one opened student payload: `'O'` keeps the edit (applying when looking at this room and `ops` is a list),
/// `'S'` adds a snapshot piece, `'T'` takes a picture, `'B'` marks the room big and drops its copy; others ignored.
pub fn ingest(store: &mut ClassStore, room: &str, c: f64, name: &str, plain: &Value, looking: &str, now: f64) -> Ingest {
    store.now = now;
    store.room(room, c as i64, name);
    match plain.get("k").and_then(Value::as_str).unwrap_or("") {
        "O" => {
            let kept = store.on_ops(room, plain);
            let has_ops = plain.get("ops").is_some_and(Value::is_array);
            let applied = kept && looking == room && has_ops;
            let ask_snap = store.room(room, 0, "").want_snap;
            Ingest::Ops { applied, ask_snap }
        }
        "S" => Ingest::SnapPiece(store.on_snap_piece(room, plain)),
        "T" => Ingest::Thumb(store.on_thumb(room, plain)),
        "B" => {
            let x = store.room(room, 0, "");
            x.big = true;
            x.snap = None;
            x.ops.clear();
            x.ops_bytes = 0;
            Ingest::TooBig
        }
        _ => Ingest::Ignored,
    }
}

/// The plain copies of this window's own sealed edits kept for a rollback or undo (`live-classroom.js`'s `MAX_KEEP`).
pub const MAX_KEEP: usize = 4000;

/// What a class op from someone else does here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Foreign {
    /// The teacher's window ingests the op as from this client.
    Ingest(f64),
    /// A student's window opens the teacher's payload for its room.
    Teacher,
    Ignore,
}

/// `foreign(o)`'s decision by mode: the teacher takes `'s'` ops whose room `s<c>` is a positive client other than
/// this window; a student takes `'t'` ops for its own room; anything else is ignored.
pub fn foreign_route(mode: &str, o: Option<&Value>, me: f64) -> Foreign {
    let Some(o) = o else { return Foreign::Ignore };
    if mode == "host" {
        if o.get("d").and_then(Value::as_str) != Some("s") {
            return Foreign::Ignore;
        }
        let rest = o.get("r").and_then(Value::as_str).unwrap_or("").trim_start_matches('s');
        let c = rest.parse::<f64>().unwrap_or(f64::NAN);
        if !c.is_finite() || c == 0.0 || c == me {
            return Foreign::Ignore;
        }
        Foreign::Ingest(c)
    } else if mode == "in"
        && o.get("d").and_then(Value::as_str) == Some("t")
        && o.get("r").and_then(Value::as_str) == Some(room_of(me).as_str())
    {
        Foreign::Teacher
    } else {
        Foreign::Ignore
    }
}

/// What `route(step)` decides for this window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RouteDecision {
    Local,
    LocalOnly,
    ReadonlyRollback,
    Share,
    Ignore,
}

/// `route(step)`'s decision for the class mode and whether a room is looked in / being helped in.
pub fn route_mode(mode: &str, looking: bool, helping: bool) -> RouteDecision {
    match mode {
        "off" => RouteDecision::Local,
        "host" if !looking => RouteDecision::LocalOnly,
        "host" if !helping => RouteDecision::ReadonlyRollback,
        "host" | "in" => RouteDecision::Share,
        _ => RouteDecision::Ignore,
    }
}

/// Whose room the shared edits belong to: this window when a student, else the looked-in room's client.
pub fn shared_c(mode: &str, me: f64, looking_room_c: Option<f64>) -> f64 {
    if mode == "in" { me } else { looking_room_c.unwrap_or(0.0) }
}

/// The direction this window sends: "s" from a student to the teacher, "t" from the teacher to a student.
pub fn shared_dir(mode: &str) -> &'static str {
    if mode == "in" { "s" } else { "t" }
}

/// Whether this window's own edits go into the shared model.
pub fn help_active(mode: &str, helper_on: bool, helping: bool) -> bool {
    if mode == "in" { helper_on } else { helping }
}

/// The plain copies of this window's own sealed edits, their inverses and payload counters.
#[derive(Debug, Default, Clone)]
pub struct SealedEdits {
    next_x: f64,
    keep: std::collections::BTreeMap<u64, Value>,
    inv: std::collections::BTreeMap<u64, u64>,
    pub ops_sent: f64,
    pub t_count: f64,
    pub since_snap: f64,
    pub thumb_dirty: bool,
}

impl SealedEdits {
    /// The next x, its plain ops kept; the oldest x goes once there are more than `MAX_KEEP`.
    pub fn add(&mut self, ops: Value) -> u64 {
        self.next_x += 1.0;
        let x = self.next_x as u64;
        self.keep.insert(x, ops);
        while self.keep.len() > MAX_KEEP {
            let Some(k) = self.keep.keys().next().copied() else { break };
            self.keep.remove(&k);
            self.inv.remove(&k);
        }
        x
    }

    /// `isOwn`'s `keep.has(o.x)`: the x is one of this window's kept edits (0 never is).
    pub fn has(&self, x: f64) -> bool {
        x > 0.0 && self.keep.contains_key(&(x as u64))
    }

    pub fn ops(&self, x: f64) -> Option<&Value> {
        self.keep.get(&(x as u64))
    }

    pub fn set_inv(&mut self, x: u64, inv_x: u64) {
        if self.keep.contains_key(&x) {
            self.inv.insert(x, inv_x);
        }
    }

    pub fn inv_of(&self, x: u64) -> Option<u64> {
        self.inv.get(&x).copied()
    }

    /// The sealed payload: `{k:"O", i, ops}` for a student's edit (counting `ops_sent` and marking a snapshot due) or
    /// `{k:"O", j, ops}` for the teacher's; None for an x not kept.
    pub fn payload(&mut self, x: f64, dir: &str) -> Option<Value> {
        let ops = self.keep.get(&(x as u64))?.clone();
        if dir == "s" {
            self.ops_sent += 1.0;
            self.since_snap += 1.0;
            self.thumb_dirty = true;
            Some(json!({ "k": "O", "i": self.ops_sent, "ops": ops }))
        } else {
            self.t_count += 1.0;
            Some(json!({ "k": "O", "j": self.t_count, "ops": ops }))
        }
    }
}

/// `finishSnapshot`: the assembled snapshot's bytes, inflated when `enc == "deflate"` (zlib, capped at 512 MB), then
/// taken as the copy (covered edits dropped). False when the bytes are missing or the inflate fails.
pub fn finish_snapshot(store: &mut ClassStore, r: &str, done: &Value, now: f64) -> bool {
    let Some(bytes) = done.get("bytes").and_then(bytes_of) else { return false };
    let raw = if done.get("enc").and_then(Value::as_str) == Some("deflate") {
        match miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&bytes, 512 << 20) {
            Ok(v) => v,
            Err(_) => return false,
        }
    } else {
        bytes
    };
    let upto = done.get("upto").and_then(Value::as_f64).unwrap_or(0.0) as i64;
    let tj = done.get("tj").and_then(Value::as_f64).unwrap_or(0.0) as i64;
    store.now = now;
    store.set_snapshot(r, raw, upto, tj);
    true
}

/// The class presence `cls` for this window's mode and public key; None when the class is not on.
pub fn presence_cls(mode: &str, pk: Option<&str>, big: bool) -> Option<Value> {
    let pk = pk?;
    if mode == "host" {
        return Some(json!({ "pk": pk, "on": 1 }));
    }
    if mode == "pending" || mode == "in" {
        let ok = if mode == "in" { 1 } else { 0 };
        let big = if big { 1 } else { 0 };
        return Some(json!({ "pk": pk, "ok": ok, "big": big }));
    }
    None
}

/// `publish(force)`: whether the presence must be sent now — always when forced, else only when the new `cls` differs
/// from the class last sent or from what the session's last presence carries.
pub fn publish_needed(force: bool, cls: Option<&Value>, last_cls: Option<&Value>, have_cls: Option<&Value>) -> bool {
    if force {
        return true;
    }
    let k = crate::json::stringify(cls.unwrap_or(&Value::Null));
    let last = crate::json::stringify(last_cls.unwrap_or(&Value::Null));
    let have = crate::json::stringify(have_cls.unwrap_or(&Value::Null));
    !(k == last && have == k)
}

/// `maybeSnapshot()`: whether a student's fresh snapshot is due (`sinceSnap >= SNAP_EVERY` edits), resetting the count.
pub fn maybe_snapshot(since_snap: &mut f64) -> bool {
    if *since_snap >= SNAP_EVERY as f64 {
        *since_snap = 0.0;
        true
    } else {
        false
    }
}

/// What `sendSnapshot()` makes of the raw snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotPlan {
    pub id: f64,
    pub of: usize,
    pub enc: &'static str,
    pub upto: f64,
    pub tj: f64,
    pub pieces: Vec<Vec<u8>>,
    pub too_big: bool,
}

/// `sendSnapshot()`'s plan; `snap_id` bumps only for a copy that is sent.
pub fn snapshot_plan(raw: &[u8], upto: f64, tj: f64, snap_id: &mut f64) -> SnapshotPlan {
    if raw.len() > MAX_COPY {
        return SnapshotPlan { id: *snap_id, of: 0, enc: "", upto, tj, pieces: Vec::new(), too_big: true };
    }
    let (data, enc): (Vec<u8>, &'static str) =
        if raw.len() > 4096 { (miniz_oxide::deflate::compress_to_vec_zlib(raw, 6), "deflate") } else { (raw.to_vec(), "") };
    *snap_id += 1.0;
    let chunk = CHUNK;
    let of = data.len().div_ceil(chunk).max(1);
    let mut pieces: Vec<Vec<u8>> = Vec::with_capacity(of);
    for i in 0..of {
        let a = (i.saturating_mul(chunk)).min(data.len());
        let b = (a + chunk).min(data.len());
        pieces.push(data.get(a..b).unwrap_or(&[]).to_vec());
    }
    SnapshotPlan { id: *snap_id, of, enc, upto, tj, pieces, too_big: false }
}

/// The upkeep tick's period (ms).
pub const TICK_EVERY: f64 = 1000.0;

/// What one upkeep tick does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TickPlan {
    pub enter_pending: bool,
    pub publish: bool,
    pub retry_stash: bool,
    pub send_thumb: bool,
    pub emit_tick: bool,
}

/// `tick()`'s decisions: an ordinary session only starts the join when the host's class marker is on for a welcomed
/// non-host; otherwise the presence is published, the stash retried, students send a picture and the host's panel ticks.
pub fn tick_plan(mode: &str, role: &str, welcomed: bool, host_on: bool, stash: usize) -> TickPlan {
    if mode == "off" {
        return TickPlan {
            enter_pending: host_on && role != "host" && welcomed,
            publish: false,
            retry_stash: false,
            send_thumb: false,
            emit_tick: false,
        };
    }
    TickPlan { enter_pending: false, publish: true, retry_stash: stash > 0, send_thumb: mode == "in", emit_tick: mode == "host" }
}

/// The session's `peer` event: a person arriving in the session makes the host publish its presence again.
pub fn peer_join_publish(mode: &str, state: &str) -> bool {
    mode == "host" && state == "in"
}

/// The session's `welcome` event: a student whose window was welcomed sends a fresh snapshot.
pub fn welcome_snapshot(mode: &str) -> bool {
    mode == "in"
}

/// A class-room word: the catalog's, falling back to the JS WORDS defaults for the three keys catalogs lack.
pub fn cr_word(key: &str) -> String {
    let s = crate::i18n::t(key, &[]);
    if s != key {
        return s;
    }
    match key {
        "live.cr.student.away" => "Away".to_string(),
        "live.cr.follow" => "Follow".to_string(),
        "live.cr.help" => "Help".to_string(),
        _ => s,
    }
}

/// Whether the class-room toggle shows: the teacher's window while hosting, or a host's ordinary session.
pub fn toggle_shown(mode: &str, role: &str) -> bool {
    mode == "host" || (role == "host" && mode == "off")
}

/// The toggle's text: "Class room · {n} of {m} working" while hosting, else "Class room".
pub fn toggle_text(mode: &str, working: usize, total: usize) -> String {
    let b = crate::i18n::t("live.cr.button", &[]);
    if mode == "host" {
        format!(
            "{b} · {}",
            crate::i18n::t("live.cr.count", &[("n", crate::i18n::Fill::N(working as f64)), ("m", crate::i18n::Fill::N(total as f64))])
        )
    } else {
        b
    }
}

/// The bar's text: a student's reminder, or the teacher's looking/helping line; None in other states.
pub fn banner_text(mode: &str, helper: bool, host_name: &str, looking: &str, helping: bool, looking_name: &str) -> Option<String> {
    use crate::i18n::{Fill, t};
    let who = |n: &str| if n.is_empty() { t("live.cr.someone", &[]) } else { n.to_string() };
    if mode == "in" {
        let name = who(host_name);
        return Some(if helper {
            t("live.cr.helper", &[("name", Fill::S(name))])
        } else {
            t("live.cr.banner", &[("name", Fill::S(name))])
        });
    }
    if mode == "host" && !looking.is_empty() {
        let key = if helping { "live.cr.helping" } else { "live.cr.looking" };
        return Some(t(key, &[("name", Fill::S(looking_name.to_string()))]));
    }
    None
}

/// One card's bits.
pub fn card_bits(row: &StudentRow, now: f64) -> Vec<String> {
    use crate::i18n::{Fill, t};
    let mut bits = Vec::new();
    if row.state == "joined" {
        bits.push(cr_word("live.cr.student.joined"));
    } else if row.state == "away" {
        bits.push(cr_word("live.cr.student.away"));
    } else {
        if row.last_edit != 0.0 {
            let (k, n) = ago_parts((now - row.last_edit).max(0.0));
            let ago = t(&k, &[("n", Fill::N(n))]);
            bits.push(t("live.cr.last", &[("ago", Fill::S(ago))]));
        } else {
            bits.push(t("live.cr.noedit", &[]));
        }
        if row.edits != 0.0 {
            bits.push(t("live.cr.edits", &[("n", Fill::N(row.edits))]));
        }
        if row.big {
            bits.push(cr_word("live.cr.student.big"));
        } else if !row.has_copy {
            bits.push(cr_word("live.cr.student.nocopy"));
        }
    }
    bits
}

/// The card's buttons: looked-at student has Help/Stop helping and Back; not looked at has Look in and Follow.
pub fn card_actions(row: &StudentRow) -> Vec<&'static str> {
    if row.state != "in" {
        return Vec::new();
    }
    if row.looking {
        vec![if row.helping { "live.cr.help.stop" } else { "live.cr.help" }, "live.cr.back"]
    } else {
        vec!["live.cr.lookin", "live.cr.follow"]
    }
}

/// Whether the card's Look in button is enabled.
pub fn card_can_look(row: &StudentRow) -> bool {
    row.state == "in" && !row.looking && row.has_copy && !row.big
}

fn bytes_json(b: &[u8]) -> Value {
    Value::Array(b.iter().map(|x| json!(*x)).collect())
}

/// The snapshot piece payloads, one per piece; None for a too-big plan.
pub fn snap_payloads(plan: &SnapshotPlan) -> Option<Vec<Value>> {
    if plan.too_big {
        return None;
    }
    Some(
        plan.pieces
            .iter()
            .enumerate()
            .map(|(i, data)| {
                json!({
                    "k": "S", "id": plan.id, "i": i, "of": plan.of, "enc": plan.enc,
                    "upto": plan.upto, "tj": plan.tj, "data": bytes_json(data),
                })
            })
            .collect(),
    )
}

/// The too-big payload.
pub fn big_payload() -> Value {
    json!({ "k": "B" })
}

/// A picture payload.
pub fn thumb_payload(img: &[u8], w: f64, h: f64) -> Value {
    json!({ "k": "T", "img": bytes_json(img), "w": w, "h": h })
}

/// The help payload: teacher starts (`on` 1) or stops (`on` 0) helping.
pub fn help_payload(on: bool) -> Value {
    json!({ "k": "H", "on": if on { 1 } else { 0 } })
}

/// The class room controller's state and mode transitions.
pub struct ClassCtl {
    pub mode: &'static str,
    pub pk: Option<String>,
    pub looking: String,
    pub helping: bool,
    pub helper_on: bool,
    pub big: bool,
    pub store: ClassStore,
    pub sealed: SealedEdits,
    pub t_applied: f64,
    pub snap_id: f64,
    pub last_cls: Option<Value>,
    pub host_name: String,
}

impl Default for ClassCtl {
    fn default() -> Self {
        ClassCtl {
            mode: "off",
            pk: None,
            looking: String::new(),
            helping: false,
            helper_on: false,
            big: false,
            store: ClassStore::default(),
            sealed: SealedEdits::default(),
            t_applied: 0.0,
            snap_id: 0.0,
            last_cls: None,
            host_name: String::new(),
        }
    }
}

impl ClassCtl {
    pub fn start(&mut self, role: &str, students: usize) -> Result<(), &'static str> {
        if self.mode == "host" {
            return Ok(());
        }
        can_start(role, students)?;
        self.mode = "host";
        self.store.clear();
        Ok(())
    }

    pub fn end(&mut self) {
        self.back_to_class();
        self.mode = "off";
    }

    pub fn enter_pending(&mut self, pk: Option<String>, host_name: &str) {
        if self.mode != "off" {
            return;
        }
        self.mode = "pending";
        self.pk = pk;
        self.host_name = host_name.to_string();
    }

    pub fn accept(&mut self) -> bool {
        if self.mode != "pending" {
            return false;
        }
        self.mode = "in";
        self.sealed.ops_sent = 0.0;
        self.sealed.t_count = 0.0;
        self.t_applied = 0.0;
        self.sealed.since_snap = 0.0;
        self.sealed.thumb_dirty = true;
        true
    }

    pub fn leave(&mut self) {
        self.mode = "left";
    }

    pub fn look_in(&mut self, r: &str) -> Result<(), &'static str> {
        if self.mode != "host" {
            return Err("mode");
        }
        let room = self.store.rooms.get(r).ok_or("nocopy")?;
        if room.big {
            return Err("big");
        }
        if self.store.copy(r).is_null() {
            return Err("nocopy");
        }
        if !self.looking.is_empty() && self.looking != r {
            self.back_to_class();
        }
        self.looking = r.to_string();
        self.helping = false;
        Ok(())
    }

    pub fn back_to_class(&mut self) {
        if self.looking.is_empty() {
            return;
        }
        self.helping = false;
        self.looking.clear();
    }

    pub fn help_on(&mut self, r: &str) -> Option<Value> {
        if self.mode != "host" || self.looking != r || !self.store.rooms.contains_key(r) {
            return None;
        }
        self.helping = true;
        Some(help_payload(true))
    }

    pub fn help_off(&mut self) -> Option<Value> {
        if !self.helping {
            return None;
        }
        self.helping = false;
        if self.store.rooms.contains_key(&self.looking) { Some(help_payload(false)) } else { None }
    }

    pub fn publish(&mut self, force: bool, have_cls: Option<&Value>) -> Option<Value> {
        let cls = presence_cls(self.mode, self.pk.as_deref(), self.big);
        if !publish_needed(force, cls.as_ref(), self.last_cls.as_ref(), have_cls) {
            return None;
        }
        self.last_cls = cls.clone();
        Some(cls.unwrap_or(Value::Null))
    }
}

/// A fresh class room key pair from the system random source.
pub fn random_key_pair() -> Option<([u8; 32], [u8; 32])> {
    let mut sk = [0u8; 32];
    getrandom::fill(&mut sk).ok()?;
    Some(new_key_pair(&sk))
}

/// Random bytes for a class room nonce or key (`crypto.getRandomValues`).
pub fn random_bytes(n: usize) -> Option<Vec<u8>> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).ok()?;
    Some(b)
}
