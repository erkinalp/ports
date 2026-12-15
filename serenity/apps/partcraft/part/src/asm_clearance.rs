//! asm-clearance-read.js — the Clearance check's settings as data (0.14 MW.174): the gap and the chosen pairs with their
//! own gaps. `asm.clearance = { gap, pairs: [{ a, b, gap }] }` is written only when the gap is not the default or there
//! is a pair. DOM-free; no imports.

use crate::jv;
use serde_json::Value;

pub const DEFAULT_GAP: f64 = 0.3;
pub const MAX_GAP: f64 = 1e4;
pub const MAX_CHOSEN: usize = 200;

/// `goodGap(v)`: a finite number in (0, MAX_GAP].
pub fn good_gap(v: f64) -> bool {
    v.is_finite() && v > 0.0 && v <= MAX_GAP
}

fn same(p: &Value, a: &str, b: &str) -> bool {
    let pa = jv::s(p, "a");
    let pb = jv::s(p, "b");
    (pa == a && pb == b) || (pa == b && pb == a)
}

/// The assembly's settings, whether or not the file holds any (`clearanceOf`).
pub fn clearance_of(asm: &Value) -> Value {
    let gap = asm.get("clearance").and_then(|c| jv::as_num(c.get("gap"))).unwrap_or(DEFAULT_GAP);
    let pairs: Vec<Value> = jv::arr(asm.get("clearance").and_then(|c| c.get("pairs"))).to_vec();
    jv::obj(vec![("gap", jv::num(gap)), ("pairs", Value::Array(pairs))])
}

fn keep(asm: &mut Value, c: Value) {
    let gap = jv::n(&c, "gap");
    let empty = jv::arr(c.get("pairs")).is_empty();
    if gap == DEFAULT_GAP && empty {
        jv::del(asm, "clearance");
    } else {
        jv::set(asm, "clearance", c);
    }
}

/// `setGap(asm, gap, apply)`: false when nothing would change.
pub fn set_gap(asm: &mut Value, gap: f64, apply: bool) -> bool {
    let c = clearance_of(asm);
    if !good_gap(gap) || gap == jv::n(&c, "gap") {
        return false;
    }
    if apply {
        let mut n = c;
        jv::set(&mut n, "gap", jv::num(gap));
        keep(asm, n);
    }
    true
}

/// `setPair(asm, a, b, gap, apply)`: adds a chosen pair, or changes the gap of the same two parts.
pub fn set_pair(asm: &mut Value, a: &str, b: &str, gap: f64, apply: bool) -> bool {
    let mut c = clearance_of(asm);
    let has = |id: &str| jv::arr(asm.get("instances")).iter().any(|i| jv::is_str(i.get("id"), id));
    if !good_gap(gap) || a == b || !has(a) || !has(b) {
        return false;
    }
    let mut pairs = jv::arr(c.get("pairs")).to_vec();
    let old = pairs.iter().position(|p| same(p, a, b));
    match old {
        Some(i) => {
            if jv::as_num(pairs[i].get("gap")) == Some(gap) {
                return false;
            }
            jv::set(&mut pairs[i], "gap", jv::num(gap));
        }
        None => {
            if pairs.len() >= MAX_CHOSEN {
                return false;
            }
            pairs.push(jv::obj(vec![("a", a.into()), ("b", b.into()), ("gap", jv::num(gap))]));
        }
    }
    jv::set(&mut c, "pairs", Value::Array(pairs));
    if apply {
        keep(asm, c);
    }
    true
}

/// `removePair(asm, a, b)`: false when no such pair.
pub fn remove_pair(asm: &mut Value, a: &str, b: &str) -> bool {
    let mut c = clearance_of(asm);
    let pairs = jv::arr(c.get("pairs")).to_vec();
    let n = pairs.len();
    let out: Vec<Value> = pairs.into_iter().filter(|p| !same(p, a, b)).collect();
    if out.len() == n {
        return false;
    }
    jv::set(&mut c, "pairs", Value::Array(out));
    keep(asm, c);
    true
}

/// `dropInstance(asm, id)`: a part was removed; its chosen pairs go with it.
pub fn drop_instance(asm: &mut Value, id: &str) {
    if asm.get("clearance").is_none() {
        return;
    }
    let mut c = clearance_of(asm);
    let pairs = jv::arr(c.get("pairs")).to_vec();
    let out: Vec<Value> = pairs.into_iter().filter(|p| jv::s(p, "a") != id && jv::s(p, "b") != id).collect();
    jv::set(&mut c, "pairs", Value::Array(out));
    keep(asm, c);
}

/// `readClearance(raw, instIds)`: a clean copy from an untrusted file, or none when there is nothing worth keeping.
pub fn read_clearance(raw: Option<&Value>, inst_ids: &[String]) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    let gap = jv::as_num(raw.get("gap")).filter(|g| good_gap(*g)).unwrap_or(DEFAULT_GAP);
    let mut pairs: Vec<Value> = Vec::new();
    for p in jv::arr(raw.get("pairs")).iter().take(MAX_CHOSEN) {
        let a = jv::s(p, "a").to_string();
        let b = jv::s(p, "b").to_string();
        if !inst_ids.contains(&a) || !inst_ids.contains(&b) || a == b {
            continue;
        }
        let Some(g) = jv::as_num(p.get("gap")).filter(|g| good_gap(*g)) else { continue };
        if pairs.iter().any(|q| same(q, &a, &b)) {
            continue;
        }
        pairs.push(jv::obj(vec![("a", a.into()), ("b", b.into()), ("gap", jv::num(g))]));
    }
    if gap == DEFAULT_GAP && pairs.is_empty() {
        return None;
    }
    Some(jv::obj(vec![("gap", jv::num(gap)), ("pairs", Value::Array(pairs))]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn clearance_settings_read_change_and_drop_like_the_js() {
        assert!(good_gap(0.1) && !good_gap(0.0) && good_gap(1e4) && !good_gap(1e4 + 1.0) && !good_gap(f64::NAN));
        let ids: Vec<String> = ["i1", "i2", "i3"].iter().map(|s| s.to_string()).collect();
        let raw = json!({"gap":0.5,"pairs":[
            {"a":"i1","b":"i2","gap":0.2},{"a":"i2","b":"i1","gap":0.3},{"a":"i1","b":"i1","gap":0.2},
            {"a":"i1","b":"nope","gap":0.2},{"a":"i2","b":"i3","gap":0.0},{"a":"i3","b":"i2","gap":1.5}]});
        assert_eq!(
            read_clearance(Some(&raw), &ids),
            Some(json!({"gap":0.5,"pairs":[{"a":"i1","b":"i2","gap":0.2},{"a":"i3","b":"i2","gap":1.5}]}))
        );
        assert_eq!(read_clearance(Some(&json!({})), &ids), None);
        assert_eq!(read_clearance(Some(&json!({"gap":0.3,"pairs":[]})), &ids), None);
        let mut asm = json!({"instances":[{"id":"i1"},{"id":"i2"},{"id":"i3"}]});
        assert!(set_gap(&mut asm, 0.5, true) && asm.get("clearance") == Some(&json!({"gap":0.5,"pairs":[]})));
        assert!(set_gap(&mut asm, 0.3, true) && asm.get("clearance").is_none());
        assert!(set_gap(&mut asm, 0.5, false) && asm.get("clearance").is_none());
        assert!(set_pair(&mut asm, "i1", "i2", 0.2, true));
        assert_eq!(clearance_of(&asm), json!({"gap":0.3,"pairs":[{"a":"i1","b":"i2","gap":0.2}]}));
        assert!(set_pair(&mut asm, "i2", "i1", 0.1, true));
        assert_eq!(clearance_of(&asm), json!({"gap":0.3,"pairs":[{"a":"i1","b":"i2","gap":0.1}]}));
        assert!(!set_pair(&mut asm, "i1", "i1", 0.1, true));
        assert!(!set_pair(&mut asm, "i1", "nope", 0.1, true));
        assert!(remove_pair(&mut asm, "i2", "i1") && asm.get("clearance").is_none());
        assert!(!remove_pair(&mut asm, "i1", "i2"));
    }
}
