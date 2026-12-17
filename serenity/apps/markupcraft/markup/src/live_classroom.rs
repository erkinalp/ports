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
