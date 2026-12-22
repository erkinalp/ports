//! numtext.js (0.6 DF.3): what a person types into a number box of DetailCraft's panels — a number, a fraction
//! (1/2, 6-1/2, 6 1/2) or arithmetic over them (2*450, 4500/3, (1200-2*25)/2) through the shared lencalc evaluator.

#![allow(clippy::indexing_slicing, clippy::arithmetic_side_effects)]

use cc_cad::lencalc::{Atom, calc};
use serde_json::{Value, json};

/// One number as typed: 12, 12.5, 1/2, 6-1/2, 6 1/2 → its value, else None.
pub fn one(s: &str) -> Option<f64> {
    let t = s.trim();
    if let Some(v) = num_plain(t) {
        return Some(v);
    }
    let digits = |x: &str| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit());
    if let Some((a, b)) = t.split_once('/') {
        let (whole, num) = match a.rfind(['-', ' ']) {
            Some(p) => (Some(&a[..p]), &a[p + 1..]),
            None => (None, a),
        };
        if digits(num) && digits(b) {
            let den = b.parse::<f64>().ok()?;
            if den > 0.0 {
                let w = match whole {
                    Some(w) => w.parse::<f64>().ok()?,
                    None => 0.0,
                };
                if w >= 0.0 {
                    return Some(w + num.parse::<f64>().ok()? / den);
                }
            }
        }
    }
    None
}
/// `/^(?:\d+(?:\.\d*)?|\.\d+)(?:e[-+]?\d+)?$/i` then `+t`.
fn num_plain(t: &str) -> Option<f64> {
    if t.is_empty() {
        return None;
    }
    let b = t.as_bytes();
    let mut i = 0usize;
    let mut digits_before = 0usize;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
        digits_before += 1;
    }
    let mut digits_after = 0usize;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            digits_after += 1;
        }
    }
    if digits_before == 0 && digits_after == 0 {
        return None;
    }
    if digits_before == 0 && digits_after > 0 {
        // .5 form: an integer part is needed for Rust's parser
        // handled by normalizing below
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let e0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == e0 {
            return None;
        }
    }
    if i != b.len() {
        return None;
    }
    let (mant, exp) = match t.find(['e', 'E']) {
        Some(p) => (&t[..p], &t[p..]),
        None => (t, ""),
    };
    let mut m = mant.to_string();
    if m.starts_with('.') {
        m.insert(0, '0');
    }
    if m.ends_with('.') {
        m.push('0');
    }
    let full = format!("{m}{exp}");
    full.parse::<f64>().ok()
}

/// `readNum(raw)`: a number box's text → `{ ok: true, value }` or the lencalc error.
pub fn read_num(raw: &str) -> Value {
    let r = calc(raw.trim(), &|x| one(x).map(|v| Atom { value: v, unit: false }), None);
    if r.get("ok").and_then(Value::as_bool) == Some(true) {
        json!({ "ok": true, "value": r.get("value").cloned().unwrap_or(Value::Null) })
    } else {
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numtext_oracle() {
        // oracle: node on app/numtext.js readNum
        let ok = |src: &str, want: f64| {
            let r = read_num(src);
            assert_eq!(r["ok"], json!(true), "{src}: {r}");
            let v = r["value"].as_f64().unwrap_or(f64::NAN);
            assert!((v - want).abs() <= 1e-12 * (1.0 + want.abs()), "{src}: {v} vs {want}");
        };
        ok("12", 12.0);
        ok("12.5", 12.5);
        ok("1/2", 0.5);
        ok("6-1/2", 6.5);
        ok("6 1/2", 6.5);
        ok("2*450", 900.0);
        ok("4500/3", 1500.0);
        ok("(1200-2*25)/2", 575.0);
        ok(".5", 0.5);
        ok("12.", 12.0);
        assert_eq!(read_num("4+"), json!({ "ok": false, "code": "end", "pos": 2, "text": "" }));
        assert_eq!(read_num("4 2"), json!({ "ok": false, "code": "length", "pos": 0, "text": "4 2" }));
        assert_eq!(read_num("2/0"), json!({ "ok": false, "code": "divide", "pos": 1, "text": "" }));
        assert_eq!(one("12"), Some(12.0));
        assert_eq!(one("1/2"), Some(0.5));
        assert_eq!(one("6-1/2"), Some(6.5));
        assert_eq!(one("6 1/2"), Some(6.5));
        assert_eq!(one("1/0"), None);
        assert_eq!(one("x"), None);
    }
}
