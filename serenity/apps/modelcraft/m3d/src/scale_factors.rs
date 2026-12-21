//! scale-factors.js (0.8 SU.934) — typed scale factors and the shrinkage allowance. Pure text and numbers, no imports.
//! Ported from `modelcraft-v0.14.0/app/scale-factors.js`: SHRINK_MODES, parse_factor ("1.015", "101.5%", "+1.5%",
//! "-2%" → a factor above 0, or None), parse_factors (one factor for all three axes, or "x; y; z" / three comma-separated
//! with a leading digit after each comma) and shrink_factor (mode 'add': 1 + s/100; 'exact': 1 / (1 − s/100)).

pub const SHRINK_MODES: [&str; 2] = ["add", "exact"];

/// A factor from text: a plain number, "101.5%" (of the size), or "+1.5%" / "-2%" (change).
pub fn parse_factor(text: &str) -> Option<f64> {
    let mut s: String = text.trim().to_string();
    if let Some(i) = s.find(',') {
        s.replace_range(i..i + 1, ".");
    }
    s.retain(|c| !c.is_whitespace());
    if s.is_empty() {
        return None;
    }
    let b = s.as_bytes();
    let mut i = 0usize;
    let sign: Option<char> = if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        let c = b[i] as char;
        i += 1;
        Some(c)
    } else {
        None
    };
    let d0 = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let int_digits = i - d0;
    let mut dot = false;
    let mut frac_digits = 0usize;
    if i < b.len() && b[i] == b'.' {
        dot = true;
        i += 1;
        let f0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        frac_digits = i - f0;
    }
    if (dot && frac_digits == 0) || (!dot && int_digits == 0) {
        return None;
    }
    let mant_end = i;
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        let save = i;
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let e0 = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == e0 {
            i = save;
        }
    }
    let num_end = i;
    let pct = if i < b.len() && b[i] == b'%' {
        i += 1;
        true
    } else {
        false
    };
    if i != b.len() || num_end == 0 {
        return None;
    }
    let _ = mant_end;
    // the number without its sign (the sign is applied below, as the JS regex captures it apart)
    let mant_start = if sign.is_some() { 1 } else { 0 };
    let num_str = &s[mant_start..num_end];
    // Rust's parser needs a digit before the point: ".5" becomes "0.5"
    let norm = if num_str.starts_with('.') { format!("0{num_str}") } else { num_str.to_string() };
    let n: f64 = norm.parse().ok()?;
    if !n.is_finite() {
        return None;
    }
    let f = if pct {
        if sign.is_some() { 1.0 + (if sign == Some('-') { -n } else { n }) / 100.0 } else { n / 100.0 }
    } else if sign == Some('-') {
        -n
    } else {
        n
    };
    if f > 1e-6 && f < 1e6 { Some(f) } else { None }
}

/// One factor for all three axes, or three separated by ";" (a decimal comma is allowed with ";") or by "," when there are
/// three.
pub fn parse_factors(text: &str) -> Option<[f64; 3]> {
    let t = text.trim().to_string();
    let parts: Vec<String> = if t.contains(';') {
        t.split(';').map(|s| s.to_string()).collect()
    } else {
        let cb: Vec<char> = t.chars().collect();
        let mut count = 0usize;
        for (i, c) in cb.iter().enumerate() {
            if *c == ',' {
                let mut j = i + 1;
                while j < cb.len() && cb[j].is_whitespace() {
                    j += 1;
                }
                if j < cb.len() && (cb[j] == '+' || cb[j] == '-') {
                    j += 1;
                }
                if j < cb.len() && cb[j].is_ascii_digit() {
                    count += 1;
                }
            }
        }
        if count == 2 { t.split(',').map(|s| s.to_string()).collect() } else { vec![t.clone()] }
    };
    let mut fs: Vec<f64> = Vec::new();
    for p in &parts {
        match parse_factor(p) {
            Some(v) => fs.push(v),
            None => return None,
        }
    }
    match fs.len() {
        1 => Some([fs[0], fs[0], fs[0]]),
        3 => Some([fs[0], fs[1], fs[2]]),
        _ => None,
    }
}

/// The pattern factor for a shrinkage of pct percent (0 ≤ pct < 50).
pub fn shrink_factor(pct: f64, mode: &str) -> Option<f64> {
    if !(pct >= 0.0 && pct < 50.0) {
        return None;
    }
    Some(if mode == "exact" { 1.0 / (1.0 - pct / 100.0) } else { 1.0 + pct / 100.0 })
}
