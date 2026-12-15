//! `ui-util-core.js` — the pure text helpers of the shared ui-util (MarkupCraft 0.11 PERF.74): byte sizes, numbers with
//! thousands separators, and the display form of a coordinate or length. (The element builder `makeEl` and `fillDlWith`
//! are DOM; the same file's.)
//!
//!   bytes(n)   "0 B", "1023 B", "1 KB" (n / 1024 to 0 decimals), "1.0 MB" (n / 1048576 to 1 decimal)
//!   num(n)     Number(n).toLocaleString('en-US'): thousands separators, at most 3 decimals
//!   fmt(n)     a coordinate or length: at most 4 decimals, no trailing zeros; '' when not finite

use crate::js::{num_to_string, to_fixed};

/// A byte count as short text: B under 1 KB, KB to 0 decimals under 1 MB, else MB to 1 decimal.
pub fn bytes(n: f64) -> String {
    if n < 1024.0 {
        format!("{} B", num_to_string(n))
    } else if n < 1_048_576.0 {
        format!("{} KB", to_fixed(n / 1024.0, 0))
    } else {
        format!("{} MB", to_fixed(n / 1_048_576.0, 1))
    }
}

fn group(digits: &str) -> String {
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `Number(n).toLocaleString('en-US')`: thousands separators, at most 3 decimals, trailing zeros dropped.
pub fn locale_number(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "∞".to_string() } else { "-∞".to_string() };
    }
    let mut s = to_fixed(x, 3);
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", s.as_str()),
    };
    match rest.split_once('.') {
        Some((int, frac)) => format!("{sign}{}.{frac}", group(int)),
        None => format!("{sign}{}", group(rest)),
    }
}

/// A coordinate or length for display: up to 4 decimals, no trailing zeros; '' when not finite.
pub fn fmt(n: f64) -> String {
    if !n.is_finite() {
        return String::new();
    }
    let a = if n.abs() < 1e-10 { 0.0 } else { n };
    let s = to_fixed(a, 4);
    num_to_string(s.parse::<f64>().unwrap_or(0.0))
}
