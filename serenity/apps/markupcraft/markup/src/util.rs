//! `util.js` — text, ids and downloads the apps each typed again (MarkupCraft 0.11 PERF.74). Canonical copy; the pure text
//! helpers are here:
//!   esc(v)          HTML text and attributes: & < > " ' (' as &#39;); null and undefined are ''
//!   esc_xml(v)      XML / SVG / older HTML writers: & < > " (no apostrophe); String(v), so null is "null"
//!   esc_xml_clean(v) esc_xml after dropping the C0 control characters XML 1.0 refuses (tab, LF and CR kept)
//!   csv_cell(v)     one RFC 4180 cell; a cell starting with = + - @ tab or CR gets a leading ' so a spreadsheet never
//!                   runs it
//! Open (DOM/clock): `uid`, `download`.

use crate::js::{num_to_string, to_js_string};
use serde_json::Value;

/// `String(v ?? '')` for the JSON the app holds.
fn text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(x)) => num_to_string(x.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(x) => to_js_string(x),
    }
}

/// `String(v)`: a missing argument is "undefined", null "null".
fn text_js(v: Option<&Value>) -> String {
    match v {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(x) => text(Some(x)),
    }
}

/// HTML text and attributes: `& < > " '` (apostrophe as `&#39;`); null and undefined are ''.
pub fn esc(v: Option<&Value>) -> String {
    let s = text(v);
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// XML / SVG: `& < > "` (no apostrophe); String(v), so null is "null".
pub fn esc_xml(v: Option<&Value>) -> String {
    let s = text_js(v);
    xml_escape(&s)
}

fn xml_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// `escXml` after dropping the C0 control characters XML 1.0 refuses (tab, LF and CR kept).
pub fn esc_xml_clean(v: Option<&Value>) -> String {
    let s = text_js(v);
    let cleaned: String = s
        .chars()
        .filter(|c| {
            let u = *c as u32;
            !(u <= 0x08 || u == 0x0b || u == 0x0c || (0x0e..=0x1f).contains(&u))
        })
        .collect();
    xml_escape(&cleaned)
}

/// One RFC 4180 cell; a cell starting with = + - @ tab or CR gets a leading ' so a spreadsheet never runs it.
pub fn csv_cell(v: Option<&Value>) -> String {
    let mut s = text(v);
    if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        s = format!("'{s}");
    }
    if s.contains(['"', ',', '\r', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
}

/// `uid(prefix)`: a random UUID when the host has one, else `prefix + 'id' + Date.now().toString(36) + random36`.
/// The host supplies the UUID or the base-36 fraction; this only joins it (and converts the clock the same way).
pub fn uid_from(prefix: &str, uuid: Option<&str>, now_ms: f64, random36: &str) -> String {
    if let Some(u) = uuid {
        return format!("{prefix}{u}");
    }
    format!("{prefix}id{}{random36}", base36(now_ms.max(0.0) as u64))
}

fn base36(mut n: u64) -> String {
    const D: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut s = Vec::new();
    while n > 0 {
        s.push(D[(n % 36) as usize] as char);
        n /= 36;
    }
    s.iter().rev().collect()
}
