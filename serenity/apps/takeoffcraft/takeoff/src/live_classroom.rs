//! `live-classroom.js`'s pure helpers (0.9 ED.3): the limits, the wire envelope, what the host's window refuses before
//! it commits and the "ago" words. The crypto (`seal`/`open`, pair keys), the teacher's store and the class room UI are
//! elsewhere. `b` (the sealed bytes) is a JSON array of bytes here; anything else is malformed.

use crate::jv;
use serde_json::{Map, Value, json};

pub const CLASS_VERSION: f64 = 1.0;
/// ms: a student's window makes one picture at most this often
pub const THUMB_EVERY: f64 = 5000.0;
/// ms: the teacher's window ignores a picture that comes sooner after the last one
pub const THUMB_MIN_GAP: f64 = 2500.0;
pub const THUMB_W: f64 = 192.0;
pub const THUMB_H: f64 = 120.0;
/// bytes
pub const MAX_THUMB: f64 = 32.0 * 1024.0;
/// bytes of a student's snapshot that may be sent
pub const MAX_COPY: f64 = 3.0 * 1024.0 * 1024.0;
/// bytes per snapshot piece (an edit may carry 1 MB)
pub const CHUNK: f64 = 400.0 * 1024.0;
/// edits between a student's fresh snapshots
pub const SNAP_EVERY: f64 = 100.0;
/// bytes of edits kept after a snapshot before the teacher asks for a new one
pub const OPS_KEEP: f64 = 1024.0 * 1024.0;

/// `isClsOp(o)`: a class op is an object whose `op` is `cls`.
pub fn is_cls_op(o: Option<&Value>) -> bool {
    let Some(m) = o.and_then(Value::as_object) else { return false };
    jv::str(m.get("op")) == Some("cls")
}

/// `wireOp(room, dir, kind, sealed, x)`: one class op as the server and every other client see it — opaque; `x` ties it
/// to this window's own plain copy.
pub fn wire_op(room: &str, dir: &str, kind: &str, sealed: Value, x: Option<&str>) -> Value {
    let mut m = Map::new();
    m.insert("op".into(), Value::from("cls"));
    m.insert("r".into(), Value::from(room));
    m.insert("d".into(), Value::from(dir));
    m.insert("k".into(), Value::from(kind));
    m.insert("b".into(), sealed);
    if let Some(x) = x {
        m.insert("x".into(), Value::from(x));
    }
    Value::Object(m)
}

fn room_ok(s: &str) -> bool {
    let mut c = s.chars();
    if c.next() != Some('s') {
        return false;
    }
    let rest: Vec<char> = c.collect();
    (1..=9).contains(&rest.len()) && rest.iter().all(|ch| ch.is_ascii_digit())
}

/// `checkWireOps(ops)`: what the host's window refuses before it commits (adapter.validate): None when the list is
/// fine, else `"malformed"` or `"too big"`.
pub fn check_wire_ops(ops: Option<&Value>) -> Option<&'static str> {
    let Some(a) = ops.and_then(Value::as_array) else { return Some("malformed") };
    if a.is_empty() || a.len() > 8 {
        return Some("malformed");
    }
    for o in a {
        if !is_cls_op(Some(o)) {
            return Some("malformed");
        }
        let room = o.get("r").and_then(Value::as_str).unwrap_or("");
        if !room_ok(room) {
            return Some("malformed");
        }
        if !matches!(jv::str(o.get("d")), Some("s" | "t")) {
            return Some("malformed");
        }
        match o.get("k").and_then(Value::as_str) {
            Some(k) if k.chars().count() <= 2 => {}
            _ => return Some("malformed"),
        }
        let Some(n) = o.get("b").and_then(Value::as_array).map(Vec::len) else { return Some("malformed") };
        if n > 900 * 1024 {
            return Some("too big");
        }
    }
    None
}

/// `agoParts(ms)`: "3 min ago" words as `(key, n)`.
pub fn ago_parts(ms: f64) -> (&'static str, f64) {
    let s = (ms / 1000.0).round().max(0.0);
    if s < 90.0 {
        return ("live.cr.ago.s", s);
    }
    let m = (s / 60.0).round();
    if m < 90.0 {
        return ("live.cr.ago.m", m);
    }
    ("live.cr.ago.h", (m / 60.0).round())
}
