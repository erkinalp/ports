//! `textselect.js` — selecting the page's own words to copy them (MarkupCraft 0.7.1 71.10: Select text). No DOM.
//!
//! Works on a `textsearch` index, so the same words Find searches: the PDF's own text, or the words OCR read on a scan.
//!   words_of(index)              → [{ start, end, box }] every run of non-space characters, its box in user space
//!   between(words, a, b)         → indexes of the words from the one at/nearest a to the one at/nearest b, in reading
//!                                 order
//!   in_box(words, box)           → indexes of the words a box touches
//!   word_at(words, p, tol)       → index of the word under p (or -1)
//!   selection_text(index, words, picked) → the text to copy: words in reading order, a newline where the page had one

use crate::textsearch::{Index, range_box};
use serde_json::{Value, json};

/// `wordsOf(index)`: every run of non-space characters, with its box.
pub fn words_of(index: &Index) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    if index.text.is_empty() {
        return out;
    }
    let mut off = 0usize;
    let mut run: Option<usize> = None;
    for c in index.text.chars() {
        let n = c.len_utf16();
        if c.is_whitespace() {
            if let Some(start) = run.take() {
                if let Some(b) = range_box(index, start as f64, off as f64) {
                    out.push(json!({ "start": start, "end": off, "box": b }));
                }
            }
        } else if run.is_none() {
            run = Some(off);
        }
        off += n;
    }
    if let Some(start) = run {
        if let Some(b) = range_box(index, start as f64, off as f64) {
            out.push(json!({ "start": start, "end": off, "box": b }));
        }
    }
    out
}

fn box_of(w: &Value) -> [f64; 4] {
    match w.get("box").and_then(Value::as_array) {
        Some(a) if a.len() == 4 => {
            [a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0), a[3].as_f64().unwrap_or(0.0)]
        }
        _ => [0.0, 0.0, 0.0, 0.0],
    }
}

fn inside(b: [f64; 4], p: [f64; 2], tol: f64) -> bool {
    p[0] >= b[0] - tol && p[0] <= b[2] + tol && p[1] >= b[1] - tol && p[1] <= b[3] + tol
}

fn dist_to(b: [f64; 4], p: [f64; 2]) -> f64 {
    (b[0] - p[0]).max(0.0).max(p[0] - b[2]).hypot((b[1] - p[1]).max(0.0).max(p[1] - b[3]))
}

/// `wordAt(words, p, tol)`: the index of the word under p, or -1.
pub fn word_at(words: &[Value], p: [f64; 2], tol: f64) -> i64 {
    let mut best: i64 = -1;
    let mut bd = f64::INFINITY;
    for (i, w) in words.iter().enumerate() {
        let b = box_of(w);
        if inside(b, p, tol) {
            let d = dist_to(b, p);
            if d < bd {
                bd = d;
                best = i as i64;
            }
        }
    }
    best
}

fn nearest(words: &[Value], p: [f64; 2]) -> i64 {
    let mut best: i64 = -1;
    let mut bd = f64::INFINITY;
    for (i, w) in words.iter().enumerate() {
        let d = dist_to(box_of(w), p);
        if d < bd {
            bd = d;
            best = i as i64;
        }
    }
    best
}

/// `between(words, a, b)`: the indexes from the word nearest a to the one nearest b, in reading order.
pub fn between(words: &[Value], a: [f64; 2], b: [f64; 2]) -> Vec<usize> {
    if words.is_empty() {
        return Vec::new();
    }
    let i = nearest(words, a).max(0) as usize;
    let j = nearest(words, b).max(0) as usize;
    let (lo, hi) = (i.min(j), i.max(j));
    (lo..=hi).collect()
}

/// `inBox(words, box)`: the indexes of the words a box touches.
pub fn in_box(words: &[Value], box_: [f64; 4]) -> Vec<usize> {
    let [x0, y0, x1, y1] = box_;
    let mut out: Vec<usize> = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let b = box_of(w);
        if b[2] >= x0 && b[0] <= x1 && b[3] >= y0 && b[1] <= y1 {
            out.push(i);
        }
    }
    out
}

/// `selectionText(index, words, picked)`: the words in reading order, a newline where the page had one.
pub fn selection_text(index: &Index, words: &[Value], picked: &[i64]) -> String {
    let mut list: Vec<usize> = Vec::new();
    for p in picked {
        if *p >= 0 && (*p as usize) < words.len() && !list.contains(&(*p as usize)) {
            list.push(*p as usize);
        }
    }
    list.sort_by(|a, b| {
        let sa = words[*a].get("start").and_then(Value::as_f64).unwrap_or(0.0);
        let sb = words[*b].get("start").and_then(Value::as_f64).unwrap_or(0.0);
        sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out = String::new();
    for (k, i) in list.iter().enumerate() {
        let w = &words[*i];
        let (start, end) =
            (w.get("start").and_then(Value::as_u64).unwrap_or(0) as usize, w.get("end").and_then(Value::as_u64).unwrap_or(0) as usize);
        if k > 0 {
            let prev = &words[list[k - 1]];
            let (ps, pe) = (
                prev.get("start").and_then(Value::as_u64).unwrap_or(0) as usize,
                prev.get("end").and_then(Value::as_u64).unwrap_or(0) as usize,
            );
            let gap = crate::textsearch::slice_utf16(&index.text, pe, start);
            let _ = ps;
            out.push_str(if gap.contains('\n') { "\n" } else { " " });
        }
        out.push_str(&crate::textsearch::slice_utf16(&index.text, start, end));
    }
    out
}
