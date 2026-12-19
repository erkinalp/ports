//! part-numbering.js — the part numbers of an assembly, given from one scheme (0.14 MW.170):
//! `asm.numbering = { prefix, digits, next, suffix, auto }`; absent = no scheme (no file version change).

use crate::js;
use crate::jv;
use serde_json::Value;
use std::collections::HashSet;

pub const MAX_AFFIX: usize = 20;
pub const MAX_DIGITS: usize = 8;
pub const MAX_NUMBER: usize = 40;
pub const MAX_NEXT: f64 = 1e15;

fn affix(s: Option<&str>) -> String {
    js::slice16(&js::strip_ctrl(s.unwrap_or("")), MAX_AFFIX)
}

/// `NUMBERING_DEFAULTS()`.
pub fn numbering_defaults() -> Value {
    jv::obj(vec![("prefix", "".into()), ("digits", 4.into()), ("next", 1.into()), ("suffix", "".into()), ("auto", false.into())])
}

/// `readNumbering(raw)`: a clean scheme from an untrusted file, or none (no field given / not an object).
pub fn read_numbering(raw: Option<&Value>) -> Option<Value> {
    let raw = raw.filter(|r| r.is_object())?;
    if !["prefix", "digits", "next", "suffix", "auto"].iter().any(|k| raw.get(k).is_some()) {
        return None;
    }
    let d = numbering_defaults();
    let digits = match jv::as_num(raw.get("digits")).filter(|x| x.fract() == 0.0) {
        Some(x) if x >= 1.0 && x <= MAX_DIGITS as f64 => x,
        _ => jv::n(&d, "digits"),
    };
    let next = match jv::as_num(raw.get("next")).filter(|x| x.fract() == 0.0) {
        Some(x) if x >= 0.0 && x <= MAX_NEXT => x,
        _ => jv::n(&d, "next"),
    };
    Some(jv::obj(vec![
        ("prefix", affix(raw.get("prefix").and_then(Value::as_str)).into()),
        ("digits", jv::num(digits)),
        ("next", jv::num(next)),
        ("suffix", affix(raw.get("suffix").and_then(Value::as_str)).into()),
        ("auto", matches!(raw.get("auto"), Some(Value::Bool(true))).into()),
    ]))
}

/// `formatNumber(s, n)`: prefix, n padded to `digits`, suffix, the ends trimmed (more digits than asked are written in full).
pub fn format_number(s: &Value, n: f64) -> String {
    let digits = jv::n(s, "digits").max(0.0) as usize;
    let ns = js::num_str(n);
    let mut body = ns.clone();
    while body.len() < digits {
        body.insert(0, '0');
    }
    format!("{}{}{}", jv::s(s, "prefix"), body, jv::s(s, "suffix")).trim().to_string()
}

fn standard_number(p: &Value) -> String {
    js::slice16(jv::s(p.get("part").unwrap_or(&Value::Null), "number"), MAX_NUMBER)
}

/// `usedNumbers(asm)`: every number a part has (typed here or its own field), lower case.
pub fn used_numbers(asm: &Value) -> HashSet<String> {
    let mut used = HashSet::new();
    for p in asm.get("parts").and_then(Value::as_object).into_iter().flatten().map(|(_, v)| v) {
        for v in [jv::s(p, "number").to_string(), standard_number(p)] {
            if !v.is_empty() {
                used.insert(v.to_lowercase());
            }
        }
    }
    used
}

fn free(scheme: &Value, used: &HashSet<String>, from: f64) -> Option<(String, f64)> {
    let mut n = from;
    let tries = 0usize;
    while tries <= used.len() && n < 4_503_599_627_370_496.0 {
        let number = format_number(scheme, n);
        if js::len16(&number) > MAX_NUMBER || n > MAX_NEXT {
            return None;
        }
        if !used.contains(&number.to_lowercase()) {
            return Some((number, n));
        }
        n += 1.0;
        // tries bounds the loop; recompute with a counter
        if (n - from) > used.len() as f64 + 1.0 {
            break;
        }
    }
    None
}

/// `peekNumber(asm, scheme)`: what the next number would be, changing nothing.
pub fn peek_number(asm: &Value, scheme: Option<&Value>) -> Option<String> {
    let s = scheme.or_else(|| asm.get("numbering")).filter(|s| !s.is_null())?;
    free(s, &used_numbers(asm), jv::n(s, "next")).map(|x| x.0)
}

/// `nextNumber(asm)`: the next free number, moving `next` past it.
pub fn next_number(asm: &mut Value) -> Option<String> {
    let s = asm.get("numbering").filter(|s| !s.is_null())?.clone();
    let mut used = used_numbers(asm);
    let (number, n) = free(&s, &used, jv::n(&s, "next"))?;
    if let Some(nb) = asm.get_mut("numbering") {
        jv::set(nb, "next", jv::num(n + 1.0));
    }
    used.insert(number.to_lowercase());
    Some(number)
}

/// `giveNumbers(asm, pids)`: number the parts without one, in order → `[{ pid, number }]`.
pub fn give_numbers(asm: &mut Value, pids: &[String]) -> Vec<Value> {
    let mut used = used_numbers(asm);
    let mut given: Vec<Value> = Vec::new();
    for pid in pids {
        let has =
            asm.get("parts").and_then(|p| p.get(pid)).is_some_and(|p| !jv::s(p, "number").is_empty() || (!standard_number(p).is_empty()));
        if has {
            continue;
        }
        let Some(s) = asm.get("numbering").filter(|s| !s.is_null()).cloned() else { continue };
        let Some((number, n)) = free(&s, &used, jv::n(&s, "next")) else { continue };
        if let Some(nb) = asm.get_mut("numbering") {
            jv::set(nb, "next", jv::num(n + 1.0));
        }
        if let Some(p) = asm.get_mut("parts").and_then(|ps| ps.get_mut(pid)) {
            jv::set(p, "number", number.clone().into());
        }
        used.insert(number.to_lowercase());
        given.push(jv::obj(vec![("pid", pid.as_str().into()), ("number", number.into())]));
    }
    given
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbering_reads_formats_and_gives_numbers_like_the_js() {
        assert_eq!(read_numbering(None), None);
        assert_eq!(read_numbering(Some(&json!({"x": 1}))), None);
        assert_eq!(
            read_numbering(Some(&json!({"prefix": " A\u{1}", "digits": 100, "next": -1, "suffix": "Z", "auto": true}))),
            Some(json!({"prefix": " A", "digits": 4.0, "next": 1.0, "suffix": "Z", "auto": true}))
        );
        let s = read_numbering(Some(&json!({"prefix": "P-", "digits": 3, "next": 7, "suffix": "", "auto": false}))).unwrap_or(Value::Null);
        assert_eq!(format_number(&s, 7.0), "P-007");
        assert_eq!(format_number(&s, 1234.0), "P-1234");
        let mut asm = json!({
            "parts": {"p1": {"name": "A", "part": {"number": "P-007"}}, "p2": {"name": "B", "part": {}}, "p3": {"name": "C", "part": {"number": "X"}}},
            "numbering": s
        });
        assert_eq!(peek_number(&asm, None), Some("P-008".into()));
        let given = give_numbers(&mut asm, &["p1".into(), "p2".into(), "p3".into()]);
        assert_eq!(given, vec![json!({"pid": "p2", "number": "P-008"})]);
        assert_eq!(jv::s(&asm["parts"]["p2"], "number"), "P-008");
        assert_eq!(jv::n(&asm["numbering"], "next"), 9.0);
        assert_eq!(next_number(&mut asm), Some("P-009".into()));
        assert_eq!(jv::n(&asm["numbering"], "next"), 10.0);
        // a number longer than 40 is not given
        let mut long = json!({"parts": {}, "numbering": {"prefix": "x".repeat(40), "digits": 1, "next": 1, "suffix": "y", "auto": false}});
        assert_eq!(peek_number(&long, None), None);
        assert!(give_numbers(&mut long, &[]).is_empty());
    }
}
