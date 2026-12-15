//! `changes.js` — what changed between two revisions, as a plain list (MarkupCraft 0.8 EG.65). No DOM.
//!
//! Input is what the compare already makes: for each pair of sheets the lines taken out and put in (vecdiff), and, when
//! the page has them, the words on each revision. Output is a list a person can read and an assistant can narrate, in
//! order of how much changed: where on the sheet, how big, whether lines were added, removed or both, which markups sit
//! there, and which words changed. Nothing is guessed about meaning.
//!
//!   describe_changes(pairs, markups, min_change, gap, tasks) → { sheets, totals, lines }
//!   pair = { sheetNo, title, oldKey, newKey, d: { removed, added } | null, view, mmPerPt?, oldText?, newText?, state? }
//!   where_on(view, x, y), size_words(wPt, hPt, mmPerPt), diff_text(old, new), changes_lines(res), changes_text(res),
//!   changes_csv_rows(res)

use crate::js::{num_to_string, round as js_round};
use crate::vecdiff::{self, Seg};
use cc_m3d::js::hypot2;
use serde_json::{Value, json};

pub const LIMITS_AREAS: usize = 40;
pub const LIMITS_TEXT: usize = 30;
const SIZE_WORDS: [&str; 9] = ["upper left", "top", "upper right", "left", "center", "right", "lower left", "bottom", "lower right"];

fn r1(v: f64) -> f64 {
    js_round(v * 10.0) / 10.0
}

fn segs_of(v: Option<&Value>) -> Vec<Seg> {
    match v {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|s| {
                let arr = s.as_array()?;
                if arr.len() != 4 {
                    return None;
                }
                Some([arr[0].as_f64()?, arr[1].as_f64()?, arr[2].as_f64()?, arr[3].as_f64()?])
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn total_len(segs: &[Seg]) -> f64 {
    segs.iter().fold(0.0, |s, q| s + hypot2(q[2] - q[0], q[3] - q[1]))
}

fn view_of(p: &Value) -> [f64; 4] {
    match p.get("view").and_then(Value::as_array) {
        Some(a) if a.len() == 4 => {
            [a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0), a[3].as_f64().unwrap_or(0.0)]
        }
        _ => [0.0, 0.0, 0.0, 0.0],
    }
}

/// Where a point is on a sheet, in words (a 3 × 3 grid; y is up in PDF space).
pub fn where_on(view: [f64; 4], x: f64, y: f64) -> String {
    let (w, h) = (view[2] - view[0], view[3] - view[1]);
    if !(w > 0.0 && h > 0.0) {
        return "center".to_string();
    }
    let col = (((x - view[0]) / w) * 3.0).floor().clamp(0.0, 2.0) as usize;
    let row = (((view[3] - y) / h) * 3.0).floor().clamp(0.0, 2.0) as usize;
    SIZE_WORDS[row * 3 + col].to_string()
}

/// A size in the sheet's own units: inches on paper, and the real length when the sheet is calibrated (mm per point).
pub fn size_words(w_pt: f64, h_pt: f64, mm_per_pt: f64) -> String {
    let paper = format!("{} × {} in on the sheet", num_to_string(r1(w_pt / 72.0)), num_to_string(r1(h_pt / 72.0)));
    if !(mm_per_pt > 0.0) {
        return paper;
    }
    let m = |v: f64| -> String {
        if v * mm_per_pt >= 1000.0 {
            format!("{} m", num_to_string(r1(v * mm_per_pt / 1000.0)))
        } else {
            format!("{} mm", num_to_string(js_round(v * mm_per_pt)))
        }
    };
    format!("about {} × {} ({})", m(w_pt), m(h_pt), paper)
}

fn norm(s: &str) -> String {
    // String(s).replace(/\s+/g, ' ').trim()
    let mut out = String::new();
    let mut space = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !space {
                out.push(' ');
                space = true;
            }
        } else {
            out.push(c);
            space = false;
        }
    }
    out.trim().to_string()
}

fn bag(items: &[Value]) -> Vec<(String, Vec<(f64, f64)>)> {
    let mut out: Vec<(String, Vec<(f64, f64)>)> = Vec::new();
    for it in items {
        let k = norm(it.get("str").and_then(Value::as_str).unwrap_or(""));
        if k.is_empty() {
            continue;
        }
        let pos = (it.get("x").and_then(Value::as_f64).unwrap_or(0.0), it.get("y").and_then(Value::as_f64).unwrap_or(0.0));
        if let Some(slot) = out.iter_mut().find(|(key, _)| *key == k) {
            slot.1.push(pos);
        } else {
            out.push((k, vec![pos]));
        }
    }
    out
}

/// Words that appear on one revision and not the other (multiset by text, so a repeated label counts once per copy).
pub fn diff_text(old_items: &[Value], new_items: &[Value]) -> Value {
    let a = bag(old_items);
    let b = bag(new_items);
    let count = |v: &[(String, Vec<(f64, f64)>)], k: &str| -> usize { v.iter().find(|(key, _)| key == k).map_or(0, |(_, l)| l.len()) };
    let mut removed: Vec<Value> = Vec::new();
    let mut added: Vec<Value> = Vec::new();
    for (k, list) in &a {
        let n = count(&b, k);
        for it in list.iter().skip(n) {
            removed.push(json!({ "str": k, "x": it.0, "y": it.1 }));
        }
    }
    for (k, list) in &b {
        let n = count(&a, k);
        for it in list.iter().skip(n) {
            added.push(json!({ "str": k, "x": it.0, "y": it.1 }));
        }
    }
    json!({ "removed": removed, "added": added })
}

fn in_box(b: [f64; 4], x: f64, y: f64, pad: f64) -> bool {
    x >= b[0] - pad && x <= b[2] + pad && y >= b[1] - pad && y <= b[3] + pad
}

fn kind_word(kind: &str) -> &'static str {
    match kind {
        "modified" => "Lines changed",
        "added" => "Lines added",
        _ => "Lines removed",
    }
}

fn status_rank(s: &str) -> i32 {
    match s {
        "added" => 0,
        "removed" => 1,
        "changed" => 2,
        _ => 3,
    }
}

fn n_of(v: &Value, k: &str) -> f64 {
    v.get(k).and_then(Value::as_f64).unwrap_or(0.0)
}

/// `describeChanges(pairs, { markups, minChange, gap, tasks })`: what changed on each sheet, an area at a time.
pub fn describe_changes(pairs: &[Value], markups: &[Value], min_change: f64, gap: f64, tasks: bool) -> Value {
    let mut sheets: Vec<Value> = Vec::new();
    let (mut t_sheets, mut t_changed, mut t_added, mut t_removed_sheets) = (0usize, 0usize, 0usize, 0usize);
    let (mut t_areas, mut t_text_added, mut t_text_removed) = (0usize, 0usize, 0usize);
    for p in pairs {
        t_sheets = t_sheets.saturating_add(1);
        let s_p = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
        let name = {
            let no = s_p("sheetNo");
            if no.is_empty() { s_p("title") } else { no }
        };
        let title = s_p("title");
        match p.get("state").and_then(Value::as_str) {
            Some("added") => {
                t_added = t_added.saturating_add(1);
                sheets.push(json!({ "sheet": name, "title": title, "status": "added", "areas": [], "text": { "added": [], "removed": [] }, "summary": "New sheet in this revision." }));
                continue;
            }
            Some("removed") => {
                t_removed_sheets = t_removed_sheets.saturating_add(1);
                sheets.push(json!({ "sheet": name, "title": title, "status": "removed", "areas": [], "text": { "added": [], "removed": [] }, "summary": "This sheet is not in the new revision." }));
                continue;
            }
            _ => {}
        }
        let d = p.get("d");
        let removed_segs = segs_of(d.and_then(|x| x.get("removed")));
        let added_segs = segs_of(d.and_then(|x| x.get("added")));
        let mut all: Vec<Seg> = removed_segs.clone();
        all.extend(added_segs.iter().copied());
        let boxes = vecdiff::clusters(&all, gap, min_change);
        let view = view_of(p);
        let mm_per_pt = p.get("mmPerPt").and_then(Value::as_f64).unwrap_or(0.0);
        let mut areas: Vec<Value> = Vec::new();
        for b in &boxes {
            let b = *b;
            let rem: Vec<Seg> = removed_segs.iter().copied().filter(|s| in_box(b, (s[0] + s[2]) / 2.0, (s[1] + s[3]) / 2.0, 1.0)).collect();
            let add: Vec<Seg> = added_segs.iter().copied().filter(|s| in_box(b, (s[0] + s[2]) / 2.0, (s[1] + s[3]) / 2.0, 1.0)).collect();
            let lr = total_len(&rem);
            let la = total_len(&add);
            let kind = if lr >= min_change && la >= min_change {
                "modified"
            } else if la >= lr {
                "added"
            } else {
                "removed"
            };
            let new_key = p.get("newKey").cloned().unwrap_or(Value::Null);
            let old_key = p.get("oldKey").cloned().unwrap_or(Value::Null);
            let near: Vec<&Value> = markups
                .iter()
                .filter(|m| m.get("sheet") == Some(&new_key) || m.get("sheet") == Some(&old_key))
                .filter(|m| {
                    let r: Option<[f64; 4]> = if let Some(a) = m.get("rect").and_then(Value::as_array).filter(|a| a.len() == 4) {
                        Some([
                            a[0].as_f64().unwrap_or(0.0),
                            a[1].as_f64().unwrap_or(0.0),
                            a[2].as_f64().unwrap_or(0.0),
                            a[3].as_f64().unwrap_or(0.0),
                        ])
                    } else if let Some(a) = m.get("pts").and_then(Value::as_array).filter(|a| !a.is_empty()) {
                        let xs: Vec<f64> = a.iter().filter_map(|q| q.as_array().and_then(|q| q.first()).and_then(Value::as_f64)).collect();
                        let ys: Vec<f64> = a.iter().filter_map(|q| q.as_array().and_then(|q| q.get(1)).and_then(Value::as_f64)).collect();
                        if xs.is_empty() || ys.is_empty() {
                            None
                        } else {
                            Some([
                                xs.iter().copied().fold(f64::INFINITY, f64::min),
                                ys.iter().copied().fold(f64::INFINITY, f64::min),
                                xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                                ys.iter().copied().fold(f64::NEG_INFINITY, f64::max),
                            ])
                        }
                    } else {
                        None
                    };
                    r.is_some_and(|r| !(r[2] < b[0] - 12.0 || r[0] > b[2] + 12.0 || r[3] < b[1] - 12.0 || r[1] > b[3] + 12.0))
                })
                .collect();
            let cx = (b[0] + b[2]) / 2.0;
            let cy = (b[1] + b[3]) / 2.0;
            let where_ = where_on(view, cx, cy);
            let size = size_words(b[2] - b[0], b[3] - b[1], mm_per_pt);
            let ids: Vec<Value> = near.iter().filter_map(|m| m.get("id").cloned()).collect();
            let task_ids: Vec<Value> = if tasks {
                near.iter()
                    .filter(|m| m.get("task").is_some_and(|t| crate::js::truthy(Some(t))))
                    .filter_map(|m| m.get("id").cloned())
                    .collect()
            } else {
                Vec::new()
            };
            let text = format!(
                "{} in the {}, {}{}.",
                kind_word(kind),
                where_,
                size,
                if near.is_empty() {
                    String::new()
                } else {
                    format!("; {} markup{} here", near.len(), if near.len() == 1 { "" } else { "s" })
                }
            );
            areas.push(json!({
                "n": 0, "kind": kind, "where": where_, "box": [r1(b[0]), r1(b[1]), r1(b[2]), r1(b[3])], "size": size,
                "removed": js_round(lr), "added": js_round(la), "markups": ids, "tasks": task_ids, "text": text,
            }));
        }
        areas.sort_by(|x, y| {
            let sx = n_of(x, "removed") + n_of(x, "added");
            let sy = n_of(y, "removed") + n_of(y, "added");
            sy.partial_cmp(&sx).unwrap_or(std::cmp::Ordering::Equal)
        });
        for (i, a) in areas.iter_mut().enumerate() {
            if let Some(o) = a.as_object_mut() {
                o.insert("n".into(), Value::from(i + 1));
            }
        }
        let more = areas.len().saturating_sub(LIMITS_AREAS);
        let old_text: Vec<Value> = p.get("oldText").and_then(Value::as_array).cloned().unwrap_or_default();
        let new_text: Vec<Value> = p.get("newText").and_then(Value::as_array).cloned().unwrap_or_default();
        let t = diff_text(&old_text, &new_text);
        let tr = t.get("removed").and_then(Value::as_array).cloned().unwrap_or_default();
        let ta = t.get("added").and_then(Value::as_array).cloned().unwrap_or_default();
        let words = |list: &[Value]| -> Vec<Value> {
            list.iter()
                .take(LIMITS_TEXT)
                .map(|w| json!({ "str": w.get("str").cloned().unwrap_or(Value::Null), "where": where_on(view, w.get("x").and_then(Value::as_f64).unwrap_or(0.0), w.get("y").and_then(Value::as_f64).unwrap_or(0.0)) }))
                .collect()
        };
        let text_more = tr.len().saturating_sub(LIMITS_TEXT) + ta.len().saturating_sub(LIMITS_TEXT);
        let changed = !areas.is_empty() || !tr.is_empty() || !ta.is_empty();
        if changed {
            t_changed = t_changed.saturating_add(1);
        }
        t_areas = t_areas.saturating_add(areas.len());
        t_text_added = t_text_added.saturating_add(ta.len());
        t_text_removed = t_text_removed.saturating_add(tr.len());
        let word_count = ta.len() + tr.len();
        let summary = if changed {
            format!(
                "{} area{} of drawing changed{}.",
                areas.len(),
                if areas.len() == 1 { "" } else { "s" },
                if word_count > 0 {
                    format!(", {} word{} changed", word_count, if word_count == 1 { "" } else { "s" })
                } else {
                    String::new()
                }
            )
        } else {
            "No change found.".to_string()
        };
        let sliced: Vec<Value> = areas.iter().take(LIMITS_AREAS).cloned().collect();
        sheets.push(json!({
            "sheet": name, "title": title, "status": if changed { "changed" } else { "unchanged" },
            "areas": sliced, "moreAreas": more,
            "text": { "removed": words(&tr), "added": words(&ta), "more": text_more },
            "summary": summary,
        }));
    }
    sheets.sort_by(|a, b| {
        let sa = status_rank(a.get("status").and_then(Value::as_str).unwrap_or(""));
        let sb = status_rank(b.get("status").and_then(Value::as_str).unwrap_or(""));
        let la = a.get("areas").and_then(Value::as_array).map_or(0, Vec::len);
        let lb = b.get("areas").and_then(Value::as_array).map_or(0, Vec::len);
        sa.cmp(&sb).then(lb.cmp(&la))
    });
    let totals = json!({ "sheets": t_sheets, "changed": t_changed, "added": t_added, "removedSheets": t_removed_sheets,
        "areas": t_areas, "textAdded": t_text_added, "textRemoved": t_text_removed });
    let base = json!({ "sheets": sheets, "totals": totals });
    let lines = changes_lines(&base);
    json!({ "sheets": base["sheets"], "totals": base["totals"], "lines": lines })
}

fn s_of(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

/// The plain list, one line per fact, in the order a reader wants it.
pub fn changes_lines(res: &Value) -> Vec<String> {
    let t = res.get("totals").cloned().unwrap_or(Value::Null);
    let nu = |k: &str| n_of(&t, k);
    let mut out: Vec<String> = Vec::new();
    let (changed, sheets, added, removed) = (nu("changed"), nu("sheets"), nu("added"), nu("removedSheets"));
    let num = |x: f64| num_to_string(x);
    out.push(format!(
        "{} of {} matched sheets changed{}{}.",
        num(changed),
        num(sheets - added - removed),
        if added > 0.0 { format!("; {} new", num(added)) } else { String::new() },
        if removed > 0.0 { format!("; {} dropped", num(removed)) } else { String::new() }
    ));
    for s in res.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default() {
        if s_of(&s, "status") == "unchanged" {
            continue;
        }
        let sheet = s_of(&s, "sheet");
        let title = s_of(&s, "title");
        out.push(format!(
            "{}{}: {}",
            sheet,
            if !title.is_empty() && title != sheet { format!(" {title}") } else { String::new() },
            s_of(&s, "summary")
        ));
        if let Some(areas) = s.get("areas").and_then(Value::as_array) {
            for a in areas {
                out.push(format!("  {}. {}", num(n_of(a, "n")), s_of(a, "text")));
            }
        }
        let more = n_of(&s, "moreAreas");
        if more > 0.0 {
            out.push(format!("  and {} smaller area{}.", num(more), if more == 1.0 { "" } else { "s" }));
        }
        if let Some(tx) = s.get("text") {
            for w in tx.get("removed").and_then(Value::as_array).cloned().unwrap_or_default() {
                out.push(format!("  Words removed ({}): {}", s_of(&w, "where"), s_of(&w, "str")));
            }
            for w in tx.get("added").and_then(Value::as_array).cloned().unwrap_or_default() {
                out.push(format!("  Words added ({}): {}", s_of(&w, "where"), s_of(&w, "str")));
            }
            let more_t = n_of(tx, "more");
            if more_t > 0.0 {
                out.push(format!("  and {} more word changes.", num(more_t)));
            }
        }
    }
    out
}

/// `changesText(res)`.
pub fn changes_text(res: &Value) -> String {
    changes_lines(res).join("\n")
}

fn row(sheet: &str, what: &str, where_: &str, size: &str, detail: &str) -> Value {
    json!({ "sheet": sheet, "what": what, "where": where_, "size": size, "detail": detail })
}

/// `changesCsvRows(res)`.
pub fn changes_csv_rows(res: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for s in res.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default() {
        let sheet = s_of(&s, "sheet");
        if s_of(&s, "status") == "changed" {
            if let Some(areas) = s.get("areas").and_then(Value::as_array) {
                for a in areas {
                    let markups = a.get("markups").and_then(Value::as_array).map_or(0, Vec::len);
                    let detail = if markups > 0 { format!("{markups} markups here") } else { String::new() };
                    out.push(row(&sheet, &format!("drawing {}", s_of(a, "kind")), &s_of(a, "where"), &s_of(a, "size"), &detail));
                }
            }
            if let Some(tx) = s.get("text") {
                for w in tx.get("removed").and_then(Value::as_array).cloned().unwrap_or_default() {
                    out.push(row(&sheet, "words removed", &s_of(&w, "where"), "", &s_of(&w, "str")));
                }
                for w in tx.get("added").and_then(Value::as_array).cloned().unwrap_or_default() {
                    out.push(row(&sheet, "words added", &s_of(&w, "where"), "", &s_of(&w, "str")));
                }
            }
        } else {
            out.push(row(&sheet, &format!("sheet {}", s_of(&s, "status")), "", "", &s_of(&s, "summary")));
        }
    }
    out.into_iter().filter(|r| s_of(r, "what") != "sheet unchanged").collect()
}
