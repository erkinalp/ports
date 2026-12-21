//! sheet-notes.js — standard notes on a sheet taken from a regulation pack (booklet row BK.157, session bk-r3-regs):
//! untrusted saved notes checked, offered notes picked in the pack's order, the block's height and its wrapped sheet
//! text items with a source line at the foot. No DOM (the JavaScript 0.14.0 `app/sheet-notes.js`).

#![allow(clippy::arithmetic_side_effects, clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::too_many_arguments)]

use serde_json::{Map, Value as J};

use crate::js::{self, num_str};

pub const MAX_NOTES: usize = 40;
const MAX_TEXT_LEN: usize = 600;
const PT: f64 = 25.4 / 72.0;

fn jnum(x: f64) -> J {
    if x.is_finite() && x == x.trunc() && x.abs() < 9e15 { J::from(x as i64) } else { js::jn(x) }
}
fn jstr(s: &str) -> J {
    J::String(s.to_string())
}
fn sval(v: Option<&J>) -> String {
    match v {
        None | Some(J::Null) => String::new(),
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Some(J::Bool(b)) => b.to_string(),
        Some(other) => other.to_string(),
    }
}

fn is_ctrl(c: char) -> bool {
    let u = c as u32;
    u <= 0x1f || u == 0x7f || u == 0x2028 || u == 0x2029 || (0x202a..=0x202e).contains(&u) || (0x2066..=0x2069).contains(&u)
}

/// `clip(s, n)`: control and direction marks to spaces, whitespace folded, trimmed, cut to n characters.
pub fn clip(s: &str, n: usize) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if is_ctrl(c) {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct SheetNote {
    pub id: String,
    pub text: String,
    pub pack: String,
    pub pack_name: String,
    pub clause: String,
    pub review: String,
}

impl SheetNote {
    pub fn json(&self) -> J {
        let mut m = Map::new();
        m.insert("id".into(), jstr(&self.id));
        m.insert("text".into(), jstr(&self.text));
        m.insert("pack".into(), jstr(&self.pack));
        m.insert("packName".into(), jstr(&self.pack_name));
        m.insert("clause".into(), jstr(&self.clause));
        m.insert("review".into(), jstr(&self.review));
        J::Object(m)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SheetNotes {
    pub title: String,
    pub items: Vec<SheetNote>,
}

impl SheetNotes {
    pub fn json(&self) -> J {
        let mut m = Map::new();
        m.insert("title".into(), jstr(&self.title));
        m.insert("items".into(), J::Array(self.items.iter().map(SheetNote::json).collect()));
        J::Object(m)
    }
}

/// `cleanSheetNotes(raw)`: untrusted saved notes bounded, control characters out; None when nothing usable is left.
pub fn clean_sheet_notes(raw: &J) -> Option<SheetNotes> {
    let o = raw.as_object()?;
    let list = o.get("items").and_then(J::as_array).map(Vec::as_slice).unwrap_or(&[]);
    let mut items: Vec<SheetNote> = Vec::new();
    for x in list.iter().take(MAX_NOTES) {
        let get = |k: &str| x.get(k);
        let id = clip(&sval(get("id")), 60);
        let text = clip(&sval(get("text")), MAX_TEXT_LEN);
        let pack = clip(&sval(get("pack")), 60);
        let pack_name = clip(&sval(get("packName")), 120);
        let clause = clip(&sval(get("clause")), 120);
        let rv = sval(get("review"));
        let review = if matches!(rv.as_str(), "unchecked" | "draft" | "reviewed") { rv } else { "unchecked".to_string() };
        if id.is_empty() || text.is_empty() || pack.is_empty() {
            continue;
        }
        items.push(SheetNote { id, text, pack, pack_name, clause, review });
    }
    if items.is_empty() {
        return None;
    }
    let title = clip(&sval(o.get("title")), 60);
    Some(SheetNotes { title, items })
}

/// `pickNotes(offered, ids)`: the offered notes with these ids, in the pack's order.
pub fn pick_notes(offered: &[J], ids: &[String]) -> Vec<SheetNote> {
    let want: std::collections::HashSet<&str> = ids.iter().map(String::as_str).collect();
    let mut out: Vec<SheetNote> = Vec::new();
    for n in offered {
        let id = sval(n.get("id"));
        if !want.contains(id.as_str()) {
            continue;
        }
        let rv = sval(n.get("review"));
        out.push(SheetNote {
            id,
            text: sval(n.get("text")),
            pack: sval(n.get("pack")),
            pack_name: sval(n.get("packName")),
            clause: sval(n.get("clause")),
            review: if rv.is_empty() { "unchecked".to_string() } else { rv },
        });
    }
    out
}

fn per_line(width: f64, size: f64) -> f64 {
    ((width - 7.0) / (size * PT * 0.52)).floor().max(8.0)
}
fn step_of(size: f64) -> f64 {
    size * PT * 1.35
}
fn wrap(text: &str, n: f64) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for w in text.split(' ') {
        let joined = format!("{line} {w}");
        if !line.is_empty() && joined.chars().count() as f64 > n {
            out.push(std::mem::take(&mut line));
            line = w.to_string();
        } else if line.is_empty() {
            line = w.to_string();
        } else {
            line = joined;
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    if out.is_empty() { vec![String::new()] } else { out }
}
fn lines_of(n: &SheetNote, width: f64, size: f64) -> Vec<String> {
    let t = if n.clause.is_empty() { n.text.clone() } else { format!("{} [{}]", n.text, n.clause) };
    wrap(&t, per_line(width, size))
}

struct Source {
    pack: String,
    name: String,
    review: String,
}
fn sources(notes: &SheetNotes) -> Vec<Source> {
    let mut out: Vec<Source> = Vec::new();
    for n in &notes.items {
        if !out.iter().any(|s| s.pack == n.pack) {
            out.push(Source {
                pack: n.pack.clone(),
                name: if !n.pack_name.is_empty() { n.pack_name.clone() } else { n.pack.clone() },
                review: n.review.clone(),
            });
        }
    }
    out
}

/// `notesHeight(notes, { width, size })` (mm).
pub fn notes_height(notes: Option<&SheetNotes>, width: f64, size: f64) -> f64 {
    let Some(notes) = notes else { return 0.0 };
    if notes.items.is_empty() {
        return 0.0;
    }
    let step = step_of(size);
    let mut body = 0.0f64;
    for n in &notes.items {
        body = body + lines_of(n, width, size).len() as f64 * step + 1.5;
    }
    step_of(size + 1.5) + 2.0 + body + step
}

/// The source line words: the caller's language, or the pack names as they are.
pub enum FromWord<'a> {
    None,
    Fn(&'a dyn Fn(&str, bool) -> String),
}

#[derive(Debug, Clone, Default)]
pub struct NotesWords {
    pub title: Option<String>,
}

fn text_item(m: &mut Map<String, J>, s: &str, x: f64, y: f64, size: f64, bold: bool, dim: Option<f64>) {
    m.insert("t".into(), jstr("text"));
    m.insert("s".into(), jstr(s));
    m.insert("x".into(), jnum(x));
    m.insert("y".into(), jnum(y));
    m.insert("size".into(), jnum(size));
    m.insert("align".into(), jstr("left"));
    if bold {
        m.insert("bold".into(), J::Bool(true));
    }
    if let Some(g) = dim {
        m.insert("g".into(), jnum(g));
    }
}

/// `notesItems(notes, { x, y, width, size, words })`: numbered sheet text items with the source line at the foot.
pub fn notes_items(notes: Option<&SheetNotes>, x: f64, y: f64, width: f64, size: f64, words: &NotesWords, from_fn: FromWord) -> Vec<J> {
    let Some(notes) = notes else { return Vec::new() };
    if notes.items.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<J> = Vec::new();
    let step = step_of(size);
    let mut yy = y;
    let title = if !notes.title.is_empty() {
        notes.title.clone()
    } else if let Some(t) = &words.title {
        if !t.is_empty() { t.clone() } else { "General notes".to_string() }
    } else {
        "General notes".to_string()
    };
    {
        let mut m = Map::new();
        text_item(&mut m, &clip(&title, 60), x, yy, size + 1.5, true, None);
        out.push(J::Object(m));
    }
    yy -= step_of(size + 1.5) + 2.0;
    for (i, n) in notes.items.iter().enumerate() {
        let ls = lines_of(n, width, size);
        {
            let mut m = Map::new();
            text_item(&mut m, &(i + 1).to_string(), x, yy, size, true, None);
            out.push(J::Object(m));
        }
        for (k, l) in ls.iter().enumerate() {
            let mut m = Map::new();
            text_item(&mut m, l, x + 7.0, yy - k as f64 * step, size, false, None);
            out.push(J::Object(m));
        }
        yy -= ls.len() as f64 * step + 1.5;
    }
    let src = sources(notes);
    let names = src.iter().map(|s| s.name.clone()).collect::<Vec<_>>().join(", ");
    let from = match from_fn {
        FromWord::Fn(f) => {
            let unverified = src.iter().any(|s| s.review != "reviewed");
            f(&names, unverified)
        }
        FromWord::None => names,
    };
    let mut m = Map::new();
    text_item(&mut m, &clip(&from, 160), x, yy, size * 0.8, false, Some(0.25));
    out.push(J::Object(m));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn j(s: &str) -> J {
        serde_json::from_str(s).unwrap_or(J::Null)
    }

    #[test]
    fn sheet_notes_clean_pick_height_and_items_match_the_js_oracle() {
        let o = j(include_str!("doc_sheet_notes_oracle.json"));
        let raw = json!({"title": " General  notes ", "items": [
            {"id": "N1", "text": "All walls shall be fire rated to the line shown.", "pack": "p1", "packName": "Residential code pack", "clause": "R302", "review": "reviewed"},
            {"id": "N2", "text": "Provide \u{0}smoke\u{1} alarms in every bedroom and hallway per the code.", "pack": "p1", "packName": "Residential code pack", "clause": "R314", "review": "draft"},
            {"id": "N3", "text": "Check egress widths on the plan before issue.", "pack": "p2", "packName": "", "clause": "", "review": "evil"},
            {"id": "", "text": "dropped", "pack": "p1"},
            {"id": "N4", "text": "dropped pack", "pack": ""}
        ]});
        let cleaned = clean_sheet_notes(&raw).expect("notes");
        assert_eq!(cleaned.json(), o["clean"]);
        assert!(clean_sheet_notes(&J::Null).is_none());
        assert!(clean_sheet_notes(&json!({"items": [{"id": "x", "text": "y", "pack": ""}]})).is_none());
        assert!(clean_sheet_notes(&json!({"title": "t", "items": "no"})).is_none());
        assert_eq!(o["cleanBad"], json!([null, null, null]));
        let many = json!({"items": (0..50).map(|i| json!({"id": format!("n{i}"), "text": format!("text {i}"), "pack": "p", "review": "draft"})).collect::<Vec<_>>()});
        assert_eq!(clean_sheet_notes(&many).map(|n| n.items.len()), Some(MAX_NOTES));
        assert_eq!(jnum(MAX_NOTES as f64), o["limits"][0]);

        let mut offered: Vec<J> = raw["items"].as_array().cloned().unwrap_or_default();
        offered.push(json!({"id": "X", "text": "extra", "pack": "p"}));
        let picked = pick_notes(&offered, &["N2".into(), "N1".into(), "zz".into()]);
        assert_eq!(J::Array(picked.iter().map(SheetNote::json).collect()), o["pick"]);

        assert_eq!(jnum(notes_height(Some(&cleaned), 70.0, 7.0)), o["height"]["plain"]);
        assert_eq!(jnum(notes_height(Some(&cleaned), 40.0, 6.0)), o["height"]["narrow"]);
        assert_eq!(jnum(notes_height(None, 70.0, 7.0)), o["height"]["empty"]);

        let f = |packs: &str, unverified: bool| format!("From {packs}{}", if unverified { " (unverified)" } else { "" });
        let words = NotesWords { title: Some("Translated notes".into()) };
        let items = notes_items(Some(&cleaned), 16.0, 200.0, 70.0, 7.0, &words, FromWord::Fn(&f));
        assert_eq!(J::Array(items), o["items"]);
        let items_def = notes_items(Some(&cleaned), 16.0, 200.0, 70.0, 7.0, &NotesWords::default(), FromWord::None);
        assert_eq!(J::Array(items_def), o["itemsDefault"]);
        let words_t = NotesWords { title: Some("T".into()) };
        let items_nofn = notes_items(Some(&cleaned), 10.0, 150.0, 50.0, 6.0, &words_t, FromWord::None);
        assert_eq!(J::Array(items_nofn), o["itemsNoFn"]);
        assert!(notes_items(None, 16.0, 200.0, 70.0, 7.0, &NotesWords::default(), FromWord::None).is_empty());
        assert_eq!(o["itemsEmpty"], json!([]));
    }
}
