//! cam-fmt.js — how a number and a comment are written into G-code (DOM-free), shared by cam-post.js (the three
//! built-in posts as code) and cam-postdef.js (posts as text you can edit).
//!
//! [`q`] rounds to 1 µm (and never −0); [`num`] gives 3 decimals with trailing zeros dropped, `point` keeping a decimal
//! point ("10."); [`safe_comment`] is ASCII only, no parentheses, one space between words, at most 120 characters.

use crate::js;

/// Digits after the point a number is rounded to.
pub const DP: usize = 3;

/// `q(v)`: round to 1 µm and never −0.
pub fn q(v: f64) -> f64 {
    let r = js::round(v * 1000.0) / 1000.0;
    if r == 0.0 { 0.0 } else { r }
}

/// `num(v, fanuc)`: `q(v).toFixed(3)` with trailing zeros dropped; `fanuc` keeps the point ("10.").
pub fn num(v: f64, fanuc: bool) -> String {
    let mut s = js::to_fixed(q(v), DP);
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') && !fanuc {
        s.pop();
    }
    if s == "-0" || s == "-0." {
        s = if fanuc { "0.".to_string() } else { "0".to_string() };
    }
    s
}

/// `safeComment(s)`: ASCII only, no parentheses, one space between words, at most 120 characters.
pub fn safe_comment(s: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for c in s.chars() {
        let c = match c {
            '⌀' => 'D',
            '°' => {
                out.push_str(" deg");
                continue;
            }
            '\u{2010}'..='\u{2015}' => '-',
            c => c,
        };
        if !(' '..='~').contains(&c) {
            continue;
        }
        if c == '(' || c == ')' || js::is_ws(c) {
            space = true;
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        out.push(c);
    }
    js::slice16(&out, 120)
}
