//! ids/record.js (0.7.1 71.25): the IDS a project remembers — cyrb53 `idsHash` ("cc53-" + 14 hex), bounded cleaning
//! of the record (text) and its reference (name/hash/title/version), and the text store kept once outside snapshots.

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::needless_range_loop)]

use serde_json::{Value, json};
use std::collections::HashMap;

/// `idsHash(text)`: cyrb53 over UTF-16 code units, `cc53-` + 14 lowercase hex digits.
pub fn ids_hash(text: &str) -> String {
    let mut h1: u32 = 0xdead_beef;
    let mut h2: u32 = 0x41c6_ce57;
    for c in text.encode_utf16() {
        let c = c as u32;
        h1 = (h1 ^ c).wrapping_mul(2_654_435_761);
        h2 = (h2 ^ c).wrapping_mul(1_597_334_677);
    }
    h1 = ((h1 ^ (h1 >> 16)).wrapping_mul(2_246_822_507)) ^ ((h2 ^ (h2 >> 13)).wrapping_mul(3_266_489_909));
    h2 = ((h2 ^ (h2 >> 16)).wrapping_mul(2_246_822_507)) ^ ((h1 ^ (h1 >> 13)).wrapping_mul(3_266_489_909));
    let v: u64 = (((h2 & 0x1f_ffff) as u64) << 32) | (h1 as u64);
    format!("cc53-{v:014x}")
}
fn is_hash(s: &str) -> bool {
    s.len() == 19 && s.starts_with("cc53-") && s[5..].chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}
fn line(v: Option<&Value>, n: usize) -> String {
    match v {
        Some(Value::String(s)) => s.chars().map(|c| if (c as u32) <= 0x1f || c == '\u{7f}' { ' ' } else { c }).take(n).collect(),
        _ => String::new(),
    }
}
/// `cleanIdsRecord(raw)` → `{ name, hash, text }` or null.
pub fn clean_ids_record(r: &Value) -> Value {
    let Some(obj) = r.as_object() else { return Value::Null };
    let Some(text) = obj.get("text").and_then(Value::as_str) else { return Value::Null };
    if text.trim().is_empty() || text.chars().count() > 8_000_000 {
        return Value::Null;
    }
    let hash = obj.get("hash").and_then(Value::as_str).filter(|h| is_hash(h)).unwrap_or("");
    json!({ "name": line(obj.get("name"), 200), "hash": hash, "text": text })
}
/// `cleanIdsRef(raw)` → `{ name, hash, title, version }` or null.
pub fn clean_ids_ref(r: &Value) -> Value {
    let Some(obj) = r.as_object() else { return Value::Null };
    let Some(hash) = obj.get("hash").and_then(Value::as_str).filter(|h| is_hash(h)) else { return Value::Null };
    json!({
        "name": line(obj.get("name"), 200), "hash": hash,
        "title": line(obj.get("title"), 200), "version": line(obj.get("version"), 60)
    })
}
/// `idsTextStore()`: the texts kept once, outside undo snapshots.
#[derive(Default, Debug)]
pub struct IdsTextStore {
    texts: HashMap<String, String>,
}
impl IdsTextStore {
    pub fn new() -> Self {
        IdsTextStore { texts: HashMap::new() }
    }
    pub fn put(&mut self, text: &str) -> String {
        let h = ids_hash(text);
        self.texts.insert(h.clone(), text.to_string());
        h
    }
    pub fn get(&self, h: &str) -> Option<&str> {
        self.texts.get(h).map(String::as_str)
    }
    pub fn has(&self, h: &str) -> bool {
        self.texts.contains_key(h)
    }
    pub fn prune(&mut self, keep: &dyn Fn(&str) -> bool) {
        self.texts.retain(|h, _| keep(h));
    }
    pub fn len(&self) -> usize {
        self.texts.len()
    }
    pub fn is_empty(&self) -> bool {
        self.texts.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_record_oracle() {
        assert_eq!(ids_hash("abc"), "cc53-11f9f91ac18c8d");
        assert_eq!(ids_hash(""), "cc53-0bdcb81aee8d83");
        assert_eq!(ids_hash("IDS text é"), "cc53-06960e9ea4dace");
        let r = clean_ids_record(&json!({ "name": "My IDS", "hash": "cc53-00000000000000", "text": "  <ids/>  " }));
        assert_eq!(r, json!({ "name": "My IDS", "hash": "cc53-00000000000000", "text": "  <ids/>  " }));
        assert_eq!(clean_ids_record(&json!({ "name": "x", "text": "   " })), Value::Null);
        assert_eq!(clean_ids_record(&json!({ "text": "a", "hash": "bad" })), json!({ "name": "", "hash": "", "text": "a" }));
        assert_eq!(
            clean_ids_ref(&json!({ "name": "N", "hash": "cc53-0123456789abcd", "title": "T", "version": "1.0" })),
            json!({ "name": "N", "hash": "cc53-0123456789abcd", "title": "T", "version": "1.0" })
        );
        assert_eq!(clean_ids_ref(&json!({ "hash": "cc53-zz" })), Value::Null);
        let mut st = IdsTextStore::new();
        let h1 = st.put("one");
        let h2 = st.put("two");
        assert_eq!(h1, "cc53-17fbb8a4c39c09");
        assert_eq!(h2, "cc53-0cadd509649be3");
        st.prune(&|h| h == h2);
        assert_eq!(st.len(), 1);
        assert_eq!(st.get(&h1), None);
        assert_eq!(st.get(&h2), Some("two"));
        assert!(st.has(&h2));
    }
}
