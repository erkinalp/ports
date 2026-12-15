//! `tables/signoff.js` — a person's sign-off of a table of figures, recorded in the file (MarkupCraft 0.10 BK.62).
//! Host-free: no imports, no DOM, no clock of its own.
//!
//! The record says who signed, when, and what total; it carries a print of every figure that was signed. It HOLDS only
//! while the figures are the ones that were signed: any change to a quantity, a rate or a line makes the print differ,
//! and the host then drops the record. A sign-off is made by a person in the app; nothing here signs for one.
//!
//!   lines = [{ key, name?, qty, unit?, waste?, mat?, lab?, total }]   what was signed, in order
//!   fingerprint(lines, total) → 16 hex characters (two FNV-1a 32-bit hashes of the lines as text; a check, not a seal)
//!   make_signoff({ by, role, at, total, currency, lines, missing }) → { ok, signoff } | { ok: false, error }
//!   clean_signoff(raw) → signoff | null
//!   holds(signoff, lines, total) → bool

use crate::js::{slice16, to_iso, to_number};
use serde_json::{Value, json};

pub const FORMAT: &str = "cc-signoff";
pub const VERSION: i64 = 1;

fn plain(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(x)) => crate::js::num_to_string(x.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(x) => crate::js::to_js_string(x),
    }
}

fn tidy(v: Option<&Value>, max: usize) -> String {
    let s = plain(v);
    let replaced: String = s.chars().map(|c| if (c as u32) <= 0x1f || c == '\u{7f}' { ' ' } else { c }).collect();
    let mut out = String::new();
    let mut space = false;
    for c in replaced.chars() {
        if c.is_whitespace() {
            if !space {
                out.push(' ');
                space = true;
            }
        } else {
            out.push(c);
            space = false;
        }
    }
    slice16(out.trim(), max)
}

/// `Number(v.toPrecision(12))` for a finite number, else 0.
fn num(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Number(x)) => {
            let f = x.as_f64().unwrap_or(f64::NAN);
            if f.is_finite() { if f == 0.0 { 0.0 } else { format!("{f:.11e}").parse::<f64>().unwrap_or(0.0) } } else { 0.0 }
        }
        _ => 0.0,
    }
}

fn fnv(text: &str, seed: u32) -> String {
    let mut h = seed;
    for u in text.encode_utf16() {
        h ^= u32::from(u);
        h = h.wrapping_mul(0x0100_0193);
    }
    format!("{h:08x}")
}

/// A print of the signed figures: two FNV-1a hashes of the lines as text.
pub fn fingerprint(lines: &[Value], total: f64) -> String {
    let rows: Vec<Value> = lines
        .iter()
        .map(|l| {
            json!([
                plain(l.get("key")),
                num(l.get("qty")),
                plain(l.get("unit")),
                num(l.get("waste")),
                num(l.get("mat")),
                num(l.get("lab")),
                num(l.get("total")),
            ])
        })
        .collect();
    let total_num = num(Some(&Value::from(total)));
    let text = crate::json::stringify(&json!([rows, total_num]));
    format!("{}{}", fnv(&text, 0x811c_9dc5), fnv(&text, 0x0123_4567))
}

/// `makeSignoff({ by, role, at, total, currency, lines, missing })` → { ok, signoff } | { ok: false, error }.
pub fn make_signoff(input: &Value) -> Value {
    let by = tidy(input.get("by"), 120);
    if by.is_empty() {
        return json!({ "ok": false, "error": "name" });
    }
    let Some(at) = input.get("at").and_then(Value::as_str) else {
        return json!({ "ok": false, "error": "when" });
    };
    let ms = crate::js::parse_date(at);
    if ms.is_nan() {
        return json!({ "ok": false, "error": "when" });
    }
    let Some(total) = input.get("total").and_then(Value::as_f64).filter(|t| t.is_finite()) else {
        return json!({ "ok": false, "error": "total" });
    };
    let lines: Vec<Value> = input.get("lines").and_then(Value::as_array).cloned().unwrap_or_default();
    let missing_num = input.get("missing").map_or(0.0, |v| {
        let x = to_number(v);
        if x.is_finite() && x != 0.0 { crate::js::round(x) } else { 0.0 }
    });
    let missing = if missing_num < 0.0 { 0.0 } else { missing_num };
    json!({ "ok": true, "signoff": {
        "format": FORMAT, "version": VERSION, "by": by, "role": tidy(input.get("role"), 80),
        "at": to_iso(ms).unwrap_or_default(), "total": num(Some(&Value::from(total))),
        "currency": tidy(input.get("currency"), 8), "lines": lines.len(),
        "missing": missing as i64, "print": fingerprint(&lines, total),
    } })
}

/// `cleanSignoff(raw)` → signoff | null (an untrusted file: wrong shape = no sign-off).
pub fn clean_signoff(raw: &Value) -> Value {
    let Some(o) = raw.as_object() else { return Value::Null };
    if o.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Value::Null;
    }
    if o.get("version").and_then(Value::as_f64) != Some(VERSION as f64) {
        return Value::Null;
    }
    let Some(print) = o
        .get("print")
        .and_then(Value::as_str)
        .filter(|p| p.len() == 16 && p.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)))
    else {
        return Value::Null;
    };
    let r = make_signoff(&json!({
        "by": o.get("by").cloned().unwrap_or(Value::Null),
        "role": o.get("role").cloned().unwrap_or(Value::Null),
        "at": o.get("at").cloned().unwrap_or(Value::Null),
        "total": o.get("total").cloned().unwrap_or(Value::Null),
        "currency": o.get("currency").cloned().unwrap_or(Value::Null),
        "missing": o.get("missing").cloned().unwrap_or(Value::Null),
    }));
    if r.get("ok") != Some(&Value::Bool(true)) {
        return Value::Null;
    }
    let n = o.get("lines").and_then(Value::as_f64).filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n < 1e7).unwrap_or(0.0);
    let mut out = r.get("signoff").cloned().unwrap_or(Value::Null);
    if let Some(mo) = out.as_object_mut() {
        mo.insert("lines".into(), Value::from(n));
        mo.insert("print".into(), Value::from(print));
    }
    out
}

/// `holds(signoff, lines, total)`: the sign-off still holds for these figures.
pub fn holds(signoff: Option<&Value>, lines: &[Value], total: f64) -> bool {
    signoff.and_then(|s| s.get("print")).and_then(Value::as_str).is_some_and(|p| p == fingerprint(lines, total))
}
