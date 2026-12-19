//! `review-link.js` (the pure part) — a client review link on a set of sheets (MarkupCraft 0.10 BK.177). The website
//! keeps the published pack and serves it at /review?t=<token>; this is the app's side of the pack, the sheet plan and the
//! comments as notes:
//!
//!   build_pack({ code, date, name, purpose, signedBy, note, sheets }) → the pack the site keeps (words and a sheet list,
//!                                               never a working file)
//!   plan_sheets(list)                           → { keep, skipped }: what can be attached (PDF / PNG / JPG, 3 MB each,
//!                                               20 a link) and what cannot, with why
//!   comment_notes(comments, { sheets, have, subject, stacked }) → [{ … }] note fields for the comments not seen before
//!
//! Open: `ReviewClient` with its transports, `sha256Hex`, `b64`.

use crate::js::{len16, lower, slice16, to_iso_s, to_js_string, to_number};
use serde_json::{Map, Value, json};

pub const ENDPOINT: &str = "/api/v1/team/review";
pub const FILE_MAX: f64 = 3.0 * 1024.0 * 1024.0;
pub const FILES_MAX: usize = 20;
pub const FILE_TYPES: [&str; 4] = ["pdf", "png", "jpg", "jpeg"];
/// The stages a link can be at (ProjectReview::STAGES); '' = none.
pub const STAGES: [&str; 7] = ["brief", "concept", "design-development", "submission", "working-drawings", "tender", "close-out"];
pub const CONNECT_AGAIN: [&str; 4] = ["invalid_token", "token_revoked", "token_expired", "account_inactive"];

fn plain(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(x)) => crate::js::num_to_string(x.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(x) => to_js_string(x),
    }
}

/// `clip(s, n)`: control characters to space, trimmed, cut to n.
fn clip(v: Option<&Value>, n: usize) -> String {
    let s = plain(v);
    let replaced: String = s
        .chars()
        .map(|c| {
            let u = c as u32;
            if u <= 0x08 || u == 0x0b || u == 0x0c || (0x0e..=0x1f).contains(&u) { ' ' } else { c }
        })
        .collect();
    slice16(replaced.trim(), n)
}

fn truthy(v: Option<&Value>) -> bool {
    crate::js::truthy(v)
}

fn to_int32(v: Option<&Value>) -> f64 {
    let x = v.map_or(f64::NAN, to_number);
    if !x.is_finite() {
        return 0.0;
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let w = (x.trunc() as i64) as u32 as i32;
    f64::from(w)
}

fn date_shape(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.get(4) == Some(&b'-')
        && b.get(7) == Some(&b'-')
        && b.iter().enumerate().all(|(i, c)| matches!(i, 4 | 7) || c.is_ascii_digit())
}

fn sha_ok(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

/// `buildPack({ code, date, name, purpose, signedBy, note, sheets })`: the pack the site keeps. A sheet needs a name and
/// a 64-character lowercase SHA-256.
pub fn build_pack(input: &Value) -> Value {
    let f = |k: &str| input.get(k);
    let mut issue = Map::new();
    issue.insert("code".into(), Value::from(clip(f("code"), 12)));
    let date = f("date").and_then(Value::as_str).unwrap_or("");
    issue.insert("date".into(), Value::from(if date_shape(date) { date.to_string() } else { String::new() }));
    issue.insert("name".into(), Value::from(clip(f("name"), 160)));
    issue.insert("purpose".into(), Value::from(clip(f("purpose"), 40)));
    issue.insert("signed_by".into(), Value::from(clip(f("signedBy"), 120)));
    let note: String = plain(f("note")).chars().take(2000).collect();
    let mut sheets: Vec<Value> = Vec::new();
    if let Some(Value::Array(list)) = f("sheets") {
        for s in list {
            let name = clip(s.get("name"), 160);
            let sha = s.get("sha256").cloned().unwrap_or(Value::Null);
            if name.is_empty() || !s.get("sha256").and_then(Value::as_str).is_some_and(sha_ok) {
                continue;
            }
            let mut m = Map::new();
            m.insert("name".into(), Value::from(name));
            m.insert("rev".into(), Value::from(clip(s.get("rev"), 12)));
            m.insert("size".into(), Value::from(to_int32(s.get("size"))));
            m.insert("sha256".into(), sha);
            sheets.push(Value::Object(m));
        }
    }
    json!({ "issue": Value::Object(issue), "note": note, "sheets": sheets })
}

fn bytes_len(v: Option<&Value>) -> usize {
    match v {
        Some(Value::Array(a)) => a.len(),
        Some(Value::String(s)) => len16(s),
        _ => 0,
    }
}

/// `planSheets(list)`: what can be attached (PDF / PNG / JPG, 3 MB each, 20 a link) and what cannot, with why.
pub fn plan_sheets(list: &[Value]) -> Value {
    let mut keep: Vec<Value> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    for f in list {
        let name = plain(f.get("name"));
        let ext = lower(name.rsplit('.').next().unwrap_or(""));
        let why = if !FILE_TYPES.contains(&ext.as_str()) {
            Some("type")
        } else if (bytes_len(f.get("bytes")) as f64) > FILE_MAX {
            Some("size")
        } else if keep.len() >= FILES_MAX {
            Some("count")
        } else {
            None
        };
        match why {
            Some(w) => skipped.push(json!({ "name": f.get("name").cloned().unwrap_or(Value::Null), "why": w })),
            None => keep.push(f.clone()),
        }
    }
    json!({ "keep": keep, "skipped": skipped })
}

fn bare(x: &str) -> String {
    // strip a trailing .pdf/.png/.jpg/.jpeg (any case)
    let l = x.to_lowercase();
    for e in [".pdf", ".png", ".jpg", ".jpeg"] {
        if l.ends_with(e) && x.len() >= e.len() {
            let cut = x.len() - e.len();
            if x.is_char_boundary(cut) {
                return x[..cut].to_string();
            }
        }
    }
    x.to_string()
}

/// `commentNotes(comments, { sheets, have, subject, stacked })`: the client's comments as note markups on the sheets.
/// A comment with no sheet (or a name that matches none) goes on the first sheet. Notes stack down the left edge of the
/// page, newest last. `stacked` = (sheet key, notes already there); `now_ms` is the clock the `created` falls back to.
pub fn comment_notes(
    comments: &[Value],
    sheets: &[Value],
    have: &[String],
    subject: &str,
    stacked: &[(String, f64)],
    now_ms: f64,
) -> Vec<Value> {
    if sheets.is_empty() {
        return Vec::new();
    }
    let mut used: Vec<(String, f64)> = stacked.to_vec();
    let mut out: Vec<Value> = Vec::new();
    for c in comments {
        let mut id = String::from("rv-");
        for ch in lower(&plain(c.get("id"))).chars() {
            if ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' {
                id.push(ch);
            }
        }
        let id = slice16(&id, 40);
        if id == "rv-" || have.iter().any(|h| *h == id) {
            continue;
        }
        let csheet = bare(&plain(c.get("sheet")));
        let sh = sheets.iter().find(|s| bare(&plain(s.get("name"))) == csheet).unwrap_or(&sheets[0]);
        let key = plain(sh.get("key"));
        let n = used.iter().find(|(k, _)| *k == key).map_or(0.0, |(_, v)| *v);
        if let Some(slot) = used.iter_mut().find(|(k, _)| *k == key) {
            slot.1 += 1.0;
        } else {
            used.push((key.clone(), n + 1.0));
        }
        let height = match to_number(sh.get("height").unwrap_or(&Value::Null)) {
            h if truthy(sh.get("height")) && h.is_finite() => h,
            _ => 800.0,
        };
        let y = 36.0f64.max(height - 36.0 - (n % 20.0) * 30.0);
        let at = c.get("at").map_or(f64::NAN, to_number);
        let ms = if at.is_finite() && at != 0.0 { at } else { now_ms };
        let created = to_iso_s(ms).unwrap_or_default();
        let author = clip(c.get("author"), 120);
        let mut m = Map::new();
        m.insert("id".into(), Value::from(id));
        m.insert("type".into(), Value::from("note"));
        m.insert("sheet".into(), Value::from(key));
        m.insert("pts".into(), json!([[36.0, y]]));
        m.insert("text".into(), Value::from(clip(c.get("body"), 4000)));
        m.insert("subject".into(), Value::from(subject));
        m.insert("author".into(), Value::from(if author.is_empty() { "Client".to_string() } else { author }));
        m.insert("created".into(), Value::from(created));
        m.insert("status".into(), Value::from("Open"));
        out.push(Value::Object(m));
    }
    out
}
