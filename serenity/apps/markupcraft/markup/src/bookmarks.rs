//! `bookmarks.js` (the pure model of it) — the PDF's bookmarks (document bookmarks, 0.x): titles plain text ≤ 200, ≤ 3 levels,
//! ≤ 2000 items. `readOutline(doc)` (pdf.js) and `writeOutline(lib, pdfDoc, items)` (pdf-lib, in report/outline.js) are the
//! host's; the cleaning and counting are here.
//!
//!   from_sheets(pages) → one bookmark per page, titled as the sheet is named
//!   clean_bookmarks(v)  → untrusted → bookmarks (the same limits: 2000 per level, titles cleaned, depth 3, bad page → -1)
//!   count(items)        → how many bookmarks, children included
//! Open: `read_outline` / `write_outline` (the pdf.js / pdf-lib halves) and the Bookmarks panel.

use crate::js::slice16;
use serde_json::{Map, Value, json};

const LIMIT: usize = 2000;

fn is_ws(c: char) -> bool {
    matches!(
        c,
        ' ' | '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

/// `String(v ?? '')` for a value.
fn val_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => crate::js::to_js_string(x),
    }
}

/// `plain(v)`: control characters to spaces, trimmed, ≤ 200 characters.
fn plain(v: Option<&Value>) -> String {
    let s = val_text(v);
    let r: String = s.chars().map(|c| if (c as u32) <= 0x1f { ' ' } else { c }).collect();
    slice16(r.trim_matches(is_ws), 200)
}

/// `fromSheets(pages)`: one bookmark per page ({ index, title }).
pub fn from_sheets(pages: &Value) -> Value {
    let list: Vec<Value> = pages.as_array().cloned().unwrap_or_default();
    Value::Array(
        list.iter()
            .map(|p| {
                json!({
                    "title": plain(p.get("title")),
                    "page": p.get("index").cloned().unwrap_or(Value::Null),
                    "children": [],
                })
            })
            .collect(),
    )
}

fn is_integer(v: &Value) -> bool {
    v.as_f64().is_some_and(|x| x.is_finite() && x.fract() == 0.0)
}

fn clean_at(v: &Value, depth: usize) -> Value {
    let Some(list) = v.as_array() else {
        return json!([]);
    };
    let mut out: Vec<Value> = Vec::new();
    for b in list.iter().take(LIMIT) {
        if !b.is_object() {
            continue;
        }
        let title = plain(b.get("title"));
        if title.is_empty() {
            continue;
        }
        let page = match b.get("page") {
            Some(p) if is_integer(p) && p.as_f64().unwrap_or(-2.0) >= -1.0 => p.clone(),
            _ => Value::from(-1),
        };
        let children = if depth < 2 { clean_at(b.get("children").unwrap_or(&Value::Null), depth.saturating_add(1)) } else { json!([]) };
        let mut m = Map::new();
        m.insert("title".into(), Value::from(title));
        m.insert("page".into(), page);
        m.insert("children".into(), children);
        out.push(Value::Object(m));
    }
    Value::Array(out)
}

/// `cleanBookmarks(v, depth = 0)`: untrusted → bookmarks (the same limits).
pub fn clean_bookmarks(v: &Value) -> Value {
    clean_at(v, 0)
}

/// `count(items)`: how many bookmarks, children included.
pub fn count(items: &Value) -> f64 {
    let list: Vec<Value> = items.as_array().cloned().unwrap_or_default();
    let mut n = 0.0;
    for b in &list {
        n += 1.0 + count(b.get("children").unwrap_or(&Value::Null));
    }
    n
}
