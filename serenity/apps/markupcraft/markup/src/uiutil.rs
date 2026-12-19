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

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn local_civil(iso: &str) -> Option<(i64, u32, u32, u32, u32)> {
    let ms = crate::js::parse_date(iso);
    if ms.is_nan() {
        return None;
    }
    let (y, mo, d, h, mi, _s, _ms) = crate::js::civil(cc_clock::local_ms(ms));
    Some((y, mo, d, h, mi))
}

/// `download`'s file name: characters a file system refuses (`\ / : * ? " < > |`) become `_`.
pub fn download_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut replacing = false;
    for c in name.chars() {
        if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            if !replacing {
                out.push('_');
                replacing = true;
            }
        } else {
            out.push(c);
            replacing = false;
        }
    }
    out
}

/// `shortDate(iso)`: a date for lists, "Oct 10, 2026" ('' when not a date), in the computer's zone.
pub fn short_date(iso: &str) -> String {
    let Some((y, mo, d, _h, _mi)) = local_civil(iso) else { return String::new() };
    let (Some(m), true) = (MONTHS.get(mo.saturating_sub(1) as usize), (1..=12).contains(&mo)) else { return String::new() };
    format!("{m} {d}, {y}")
}

/// `dateTime(iso)`: "Oct 10, 2026, 5:05 PM" ('' when not a date), in the computer's zone.
pub fn date_time(iso: &str) -> String {
    let Some((y, mo, d, h, mi)) = local_civil(iso) else { return String::new() };
    let Some(m) = MONTHS.get(mo.saturating_sub(1) as usize) else { return String::new() };
    let (hh, ampm) = if h % 24 == 0 {
        (12, "AM")
    } else if h < 12 {
        (h, "AM")
    } else if h == 12 {
        (12, "PM")
    } else {
        (h - 12, "PM")
    };
    format!("{m} {d}, {y}, {hh}:{mi:02} {ampm}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_words_follow_the_js_locale() {
        assert_eq!(short_date("2026-06-15T12:00:00Z").starts_with("Jun 15, 2026"), true);
        assert_eq!(short_date("bad"), "");
        assert_eq!(date_time("bad"), "");
        assert!(date_time("2026-06-15T12:00:00Z").contains(", 2026, "));
        assert!(date_time("2026-06-15T12:00:00Z").ends_with(" AM") || date_time("2026-06-15T12:00:00Z").ends_with(" PM"));
        assert_eq!(short_date(""), "");
        assert_eq!(download_name("a/b:c*?\"<>|d"), "a_b_c_d");
        assert_eq!(download_name("plain.pdf"), "plain.pdf");
    }
}

/// `fillDlWith`: the `[key, value]` rows that are shown — null/undefined and empty values are left out.
pub fn dl_rows(rows: &[(String, Option<String>)]) -> Vec<(String, String)> {
    rows.iter()
        .filter(|(_, v)| v.as_deref().is_some_and(|s| !s.is_empty()))
        .map(|(k, v)| (k.clone(), v.clone().unwrap_or_default()))
        .collect()
}
