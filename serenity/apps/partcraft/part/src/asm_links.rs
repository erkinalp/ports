//! asm-links-read.js — the saved form of a part's link to its file (0.14 MW.359; untrusted input):
//! `asm.parts[pid].link = { file, hash, at, size, local }` — the name, the 16 hex digit file hash, when it was read,
//! the file's bytes then, and the local copy's hash (different = edited in the assembly).

use crate::js;
use crate::jv;
use serde_json::Value;

fn hex16(s: &str) -> bool {
    s.len() == 16 && s.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f'))
}

/// `readLink(raw)`: the cleaned link, or none.
pub fn read_link(raw: Option<&Value>) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    let file = raw.get("file").and_then(Value::as_str)?;
    if file.trim().is_empty() {
        return None;
    }
    let hash = raw.get("hash").and_then(Value::as_str)?;
    if !hex16(hash) {
        return None;
    }
    let mut out = jv::obj(vec![("file", js::slice16(file.trim(), 300).into()), ("hash", hash.into())]);
    if let Some(at) = raw.get("at").and_then(Value::as_str).filter(|a| js::len16(a) <= 40) {
        jv::set(&mut out, "at", at.into());
    }
    if let Some(size) = raw.get("size").and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0) {
        jv::set(&mut out, "size", jv::num(size.floor()));
    }
    if let Some(local) = raw.get("local").and_then(Value::as_str).filter(|l| hex16(l)) {
        jv::set(&mut out, "local", local.into());
    }
    Some(out)
}

/// `stateOf(entry, seen)`: seen is `{ hash }` | `{ missing: true }` | `{ denied: true }` | none (not asked yet).
pub fn state_of(entry: Option<&Value>, seen: Option<&Value>) -> &'static str {
    let Some(link) = entry.and_then(|e| e.get("link")) else { return "unchecked" };
    let Some(seen) = seen.filter(|s| s.is_object()) else { return "unchecked" };
    if jv::truthy(seen.get("denied")) {
        return "noaccess";
    }
    if jv::truthy(seen.get("missing")) {
        return "missing";
    }
    if seen.get("hash").and_then(Value::as_str) == link.get("hash").and_then(Value::as_str) { "current" } else { "changed" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn link_records_read_and_report_state_like_the_js() {
        assert_eq!(
            read_link(Some(
                &json!({"file":"  a.partcraft  ","hash":"0123456789abcdef","at":"2026-01-01","size":12.9,"local":"fedcba9876543210"})
            )),
            Some(json!({"file":"a.partcraft","hash":"0123456789abcdef","at":"2026-01-01","size":12.0,"local":"fedcba9876543210"}))
        );
        assert_eq!(read_link(Some(&json!({"file":"x","hash":"ABC"}))), None);
        assert_eq!(
            read_link(Some(&json!({"file":"x","hash":"0123456789abcdef","size":-1,"at":5}))),
            Some(json!({"file":"x","hash":"0123456789abcdef"}))
        );
        assert_eq!(read_link(Some(&json!({"file":" ","hash":"0123456789abcdef"}))), None);
        let e = json!({"link":{"hash":"0123456789abcdef"}});
        assert_eq!(state_of(Some(&e), None), "unchecked");
        assert_eq!(state_of(None, Some(&json!({"hash":"x"}))), "unchecked");
        assert_eq!(state_of(Some(&e), Some(&json!({"denied":true}))), "noaccess");
        assert_eq!(state_of(Some(&e), Some(&json!({"missing":true}))), "missing");
        assert_eq!(state_of(Some(&e), Some(&json!({"hash":"0123456789abcdef"}))), "current");
        assert_eq!(state_of(Some(&e), Some(&json!({"hash":"ffffffffffffffff"}))), "changed");
    }
}
