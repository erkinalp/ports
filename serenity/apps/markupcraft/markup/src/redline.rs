//! `redline.js` — redline to revision, MarkupCraft's side (MarkupCraft 0.8 EG.19). No DOM. Format spec:
//! docs/REDLINE-FORMAT.md.
//!
//! The reviewer marks up a plot of the drawing; the drafter must apply it. MarkupCraft writes a *redline package*
//! (`*.redline.json`): one item per markup that asks for something, with the sheet, where it is, what it says and who
//! said it. CadCraft reads the package, lets the drafter accept or reject each item, and writes back an *answers file*
//! (`*.redline-answers.json`). MarkupCraft reads that and sets each markup Accepted or Rejected with a reply.
//!
//!   build_redline(markups, sheets, opts)  → the package object (plain JSON)
//!   redline_file_name(pkg)                → "<project>-<revision>.redline.json"
//!   apply_answers(store, answers, who, now) → { applied, unknown, skipped } — one undo step
//!   clean_answers(raw)                    → the answers file as stored, or null
//!
//! Geometry is given twice: `frac` (0–1 across the sheet's visible area from its lower-left corner, stable when a sheet
//! is re-plotted at another size) and `pt` (PDF points as drawn).

use crate::js::{num_to_string, round as js_round, slice16, to_js_string, truthy};
use crate::model::{Store, StoreError, clean_reply, status_reply};
use crate::tasks::reply_value;
use serde_json::{Map, Value, json};

pub const FORMAT: &str = "cc-redline";
pub const ANSWERS: &str = "cc-redline-answers";
pub const VERSION: i64 = 1;

fn kind_of(t: &str) -> Option<&'static str> {
    Some(match t {
        "cloud" | "cloudrect" => "revise",
        "rect" | "ellipse" | "polygon" => "area",
        "polyline" | "pen" => "trace",
        "highlight" => "look",
        "text" | "note" | "callout" => "note",
        "arrow" | "line" => "point",
        "stamp" => "stamp",
        "measure" | "angle" | "area" => "dimension",
        "count" => "count",
        _ => return None,
    })
}
const SKIP: [&str; 4] = ["foreign", "legend", "image", "space"];

fn r3(v: f64) -> f64 {
    js_round(v * 1000.0) / 1000.0
}

fn plain(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(x)) => num_to_string(x.as_f64().unwrap_or(f64::NAN)),
        Some(Value::Bool(b)) => b.to_string(),
        Some(x) => to_js_string(x),
    }
}

fn pts_of(v: Option<&Value>) -> Vec<[f64; 2]> {
    match v {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|p| p.as_array().filter(|p| p.len() >= 2).map(|p| [p[0].as_f64().unwrap_or(0.0), p[1].as_f64().unwrap_or(0.0)]))
            .collect(),
        _ => Vec::new(),
    }
}

fn rect_of(v: Option<&Value>) -> Option<[f64; 4]> {
    let a = v?.as_array()?;
    if a.len() != 4 {
        return None;
    }
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?, a[3].as_f64()?])
}

fn bounds(m: &Value) -> Option<[f64; 4]> {
    if let Some(r) = rect_of(m.get("rect")) {
        return Some(r);
    }
    let pts = pts_of(m.get("pts"));
    if pts.is_empty() {
        return None;
    }
    let xs: Vec<f64> = pts.iter().map(|p| p[0]).collect();
    let ys: Vec<f64> = pts.iter().map(|p| p[1]).collect();
    Some([
        xs.iter().copied().fold(f64::INFINITY, f64::min),
        ys.iter().copied().fold(f64::INFINITY, f64::min),
        xs.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        ys.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    ])
}

/// `buildRedline(markups, sheets, { project, revision, by, only, ids, exported })`: the package object.
#[allow(clippy::too_many_arguments)]
pub fn build_redline(
    markups: &[Value],
    sheets: &[Value],
    project: &str,
    revision: &str,
    by: &str,
    only: &str,
    ids: Option<&[String]>,
    exported: &str,
) -> Value {
    let mut items: Vec<Value> = Vec::new();
    let mut used: Vec<String> = Vec::new();
    for m in markups {
        let ty = m.get("type").and_then(Value::as_str).unwrap_or("");
        if SKIP.contains(&ty) || truthy(m.get("locked")) || truthy(m.get("flat")) {
            continue;
        }
        let id = m.get("id").and_then(Value::as_str).unwrap_or("");
        if let Some(list) = ids {
            if !list.iter().any(|x| x == id) {
                continue;
            }
        } else if only == "open" && m.get("status").and_then(Value::as_str) != Some("Open") {
            continue;
        }
        let sheet_key = m.get("sheet").cloned().unwrap_or(Value::Null);
        let Some(s) = sheets.iter().find(|s| s.get("key") == Some(&sheet_key)) else { continue };
        let Some(b) = bounds(m) else { continue };
        let key = s.get("key").and_then(Value::as_str).unwrap_or("").to_string();
        if !used.iter().any(|x| *x == key) {
            used.push(key);
        }
        let view = match s.get("view").and_then(Value::as_array) {
            Some(a) if a.len() == 4 => {
                [a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0), a[3].as_f64().unwrap_or(0.0)]
            }
            _ => continue,
        };
        let (w, h) = (view[2] - view[0], view[3] - view[1]);
        let f = |x: f64, y: f64| -> [f64; 2] { [r3((x - view[0]) / w), r3((y - view[1]) / h)] };
        let lo = f(b[0], b[1]);
        let hi = f(b[2], b[3]);
        let pts = pts_of(m.get("pts"));
        let has_rect = rect_of(m.get("rect")).is_some();
        let mut frac = Map::new();
        frac.insert("box".into(), json!([lo[0], lo[1], hi[0], hi[1]]));
        if !pts.is_empty() && !has_rect {
            frac.insert("pts".into(), Value::Array(pts.iter().map(|p| json!(f(p[0], p[1]))).collect()));
        }
        let mut pt = Map::new();
        pt.insert("box".into(), json!([r3(b[0]), r3(b[1]), r3(b[2]), r3(b[3])]));
        if !pts.is_empty() {
            pt.insert("pts".into(), Value::Array(pts.iter().map(|p| json!([r3(p[0]), r3(p[1])])).collect()));
        }
        let replies: Vec<Value> = m
            .get("replies")
            .and_then(Value::as_array)
            .map(|l| {
                l.iter()
                    .filter(|r| r.get("kind").and_then(Value::as_str) != Some("status"))
                    .map(|r| {
                        json!({ "author": r.get("author").filter(|x| truthy(Some(x))).cloned().unwrap_or(Value::from("")),
                            "date": r.get("date").filter(|x| truthy(Some(x))).cloned().unwrap_or(Value::from("")),
                            "text": r.get("text").filter(|x| truthy(Some(x))).cloned().unwrap_or(Value::from("")) })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let date = if m.get("modified").is_some_and(|x| truthy(Some(x))) {
            m.get("modified").cloned().unwrap_or(Value::Null)
        } else if m.get("created").is_some_and(|x| truthy(Some(x))) {
            m.get("created").cloned().unwrap_or(Value::Null)
        } else {
            Value::from("")
        };
        let mut it = Map::new();
        it.insert("id".into(), Value::from(id));
        it.insert(
            "sheet".into(),
            Value::from(if s.get("sheetNo").is_some_and(|x| truthy(Some(x))) {
                s.get("sheetNo").cloned().unwrap_or(Value::Null)
            } else {
                s.get("title").filter(|x| truthy(Some(x))).cloned().unwrap_or(Value::from(""))
            }),
        );
        it.insert("kind".into(), Value::from(kind_of(ty).unwrap_or("note")));
        it.insert("type".into(), Value::from(ty));
        it.insert("frac".into(), Value::Object(frac));
        it.insert("pt".into(), Value::Object(pt));
        it.insert(
            "text".into(),
            Value::from(if m.get("text").is_some_and(|x| truthy(Some(x))) { plain(m.get("text")) } else { String::new() }),
        );
        it.insert(
            "comment".into(),
            Value::from(if m.get("comment").is_some_and(|x| truthy(Some(x))) { plain(m.get("comment")) } else { String::new() }),
        );
        it.insert(
            "label".into(),
            Value::from(if m.get("label").is_some_and(|x| truthy(Some(x))) { plain(m.get("label")) } else { String::new() }),
        );
        it.insert(
            "author".into(),
            Value::from(if m.get("author").is_some_and(|x| truthy(Some(x))) { plain(m.get("author")) } else { String::new() }),
        );
        it.insert("date".into(), date);
        it.insert("status".into(), m.get("status").cloned().unwrap_or(Value::Null));
        it.insert("replies".into(), Value::Array(replies));
        if let Some(t) = m.get("task").filter(|x| truthy(Some(x))).and_then(Value::as_object) {
            let link = match t.get("link").filter(|x| truthy(Some(x))).and_then(Value::as_object) {
                Some(l) => json!({ "kind": l.get("kind").cloned().unwrap_or(Value::Null),
                    "app": l.get("app").filter(|x| truthy(Some(x))).cloned().unwrap_or(Value::Null),
                    "element": l.get("element").filter(|x| truthy(Some(x))).cloned().unwrap_or(Value::Null) }),
                None => Value::Null,
            };
            it.insert(
                "task".into(),
                json!({ "title": t.get("title").cloned().unwrap_or(Value::Null), "assignee": t.get("assignee").cloned().unwrap_or(Value::Null),
                    "due": t.get("due").filter(|x| truthy(Some(x))).cloned().unwrap_or(Value::Null),
                    "state": t.get("state").cloned().unwrap_or(Value::Null), "link": link }),
            );
        }
        items.push(Value::Object(it));
    }
    let pkg_sheets: Vec<Value> = sheets
        .iter()
        .filter(|s| s.get("key").and_then(Value::as_str).is_some_and(|k| used.iter().any(|u| u == k)))
        .map(|s| {
            let view = match s.get("view").and_then(Value::as_array) {
                Some(a) if a.len() == 4 => {
                    [a[0].as_f64().unwrap_or(0.0), a[1].as_f64().unwrap_or(0.0), a[2].as_f64().unwrap_or(0.0), a[3].as_f64().unwrap_or(0.0)]
                }
                _ => [0.0, 0.0, 0.0, 0.0],
            };
            let mut m = Map::new();
            m.insert(
                "number".into(),
                Value::from(if s.get("sheetNo").is_some_and(|x| truthy(Some(x))) { plain(s.get("sheetNo")) } else { String::new() }),
            );
            m.insert(
                "title".into(),
                Value::from(if s.get("title").is_some_and(|x| truthy(Some(x))) { plain(s.get("title")) } else { String::new() }),
            );
            m.insert(
                "file".into(),
                Value::from(if s.get("file").is_some_and(|x| truthy(Some(x))) { plain(s.get("file")) } else { String::new() }),
            );
            m.insert("size".into(), json!([r3(view[2] - view[0]), r3(view[3] - view[1])]));
            if s.get("mmPerPt").is_some_and(|x| truthy(Some(x))) {
                m.insert("mmPerPt".into(), s.get("mmPerPt").cloned().unwrap_or(Value::Null));
            }
            Value::Object(m)
        })
        .collect();
    json!({
        "format": FORMAT, "v": VERSION,
        "project": slice16(project, 200), "revision": slice16(revision, 60), "by": slice16(by, 120), "exported": exported,
        "sheets": pkg_sheets, "items": items,
    })
}

/// `redlineFileName(pkg)` → "<project>-<revision>.redline.json".
pub fn redline_file_name(pkg: &Value) -> String {
    let part = |v: Option<&Value>| -> String {
        let s = plain(v);
        let mut out = String::new();
        let mut dash = false;
        for c in s.chars() {
            if c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-' {
                out.push(c);
                dash = false;
            } else if !dash {
                out.push('-');
                dash = true;
            }
        }
        let trimmed = out.trim_matches('-').to_string();
        slice16(&trimmed, 60)
    };
    let p = part(pkg.get("project"));
    let r = part(pkg.get("revision"));
    format!(
        "{}{}.redline.json",
        if p.is_empty() { "markup".to_string() } else { p },
        if r.is_empty() { String::new() } else { format!("-{r}") }
    )
}

fn strip_str(v: Option<&Value>, n: usize) -> String {
    slice16(&plain(v), n)
}

/// The answers file, from anything: `items` of { id, decision: 'accepted' | 'rejected' | 'done', note, by, date }.
pub fn clean_answers(raw: &Value) -> Value {
    let Some(o) = raw.as_object() else { return Value::Null };
    if o.get("format").and_then(Value::as_str) != Some(ANSWERS) {
        return Value::Null;
    }
    let Some(items_in) = o.get("items").and_then(Value::as_array) else { return Value::Null };
    let mut items: Vec<Value> = Vec::new();
    for it in items_in.iter().take(20_000) {
        let Some(io) = it.as_object() else { continue };
        let Some(id) = io
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')))
        else {
            continue;
        };
        let decision = io.get("decision").and_then(Value::as_str).unwrap_or("");
        if !["accepted", "rejected", "done"].contains(&decision) {
            continue;
        }
        let mut m = Map::new();
        m.insert("id".into(), Value::from(id));
        m.insert("decision".into(), Value::from(decision));
        m.insert("note".into(), Value::from(strip_str(io.get("note"), 2000)));
        m.insert("by".into(), Value::from(strip_str(io.get("by"), 120)));
        m.insert("date".into(), Value::from(strip_str(io.get("date"), 40)));
        items.push(Value::Object(m));
    }
    json!({ "format": ANSWERS, "v": VERSION, "project": strip_str(o.get("project"), 200), "revision": strip_str(o.get("revision"), 60),
        "by": strip_str(o.get("by"), 120), "items": items })
}

fn status_of(decision: &str) -> &'static str {
    match decision {
        "accepted" => "Accepted",
        "rejected" => "Rejected",
        _ => "Completed",
    }
}

/// Set each answered markup's status and add the drafter's note to its thread: one undo step. `now` = the ISO time the
/// closing falls back to (the store's clock).
pub fn apply_answers(store: &mut Store, answers: &Value, fallback_who: &str, now: &str) -> Result<Value, String> {
    let a = clean_answers(answers);
    if a.is_null() {
        return Err(format!("That is not a redline answers file (format {ANSWERS})."));
    }
    let mut applied: Vec<Value> = Vec::new();
    let mut unknown: Vec<Value> = Vec::new();
    let mut skipped: Vec<Value> = Vec::new();
    let items = a.get("items").and_then(Value::as_array).cloned().unwrap_or_default();
    let a_by = a.get("by").and_then(Value::as_str).unwrap_or("").to_string();
    let _ = store.change("Redline answers", |tx| -> Result<(), StoreError> {
        for it in &items {
            let id = it.get("id").and_then(Value::as_str).unwrap_or("");
            let note = it.get("note").and_then(Value::as_str).unwrap_or("");
            let it_by = it.get("by").and_then(Value::as_str).unwrap_or("");
            let decision = it.get("decision").and_then(Value::as_str).unwrap_or("done");
            let Some(m) = tx.get(id).cloned() else {
                unknown.push(Value::from(id));
                continue;
            };
            let status = status_of(decision);
            let who = if !it_by.is_empty() { it_by.to_string() } else if !a_by.is_empty() { a_by.clone() } else { fallback_who.to_string() };
            if m.status == status && note.is_empty() {
                skipped.push(Value::from(id));
                continue;
            }
            let mut entries: Vec<Value> = Vec::new();
            if m.status != status
                && let Some(r) = status_reply(tx.env(), status, &who)
            {
                entries.push(reply_value(&r));
            }
            if !note.is_empty()
                && let Some(r) = clean_reply(tx.env(), &json!({ "author": who, "text": note, "kind": "comment" }))
            {
                entries.push(reply_value(&r));
            }
            let mut replies: Vec<Value> = m.replies.iter().map(reply_value).collect();
            replies.extend(entries);
            let mut patch = Map::new();
            patch.insert("status".into(), Value::from(status));
            patch.insert("replies".into(), Value::Array(replies));
            if let Some(t) = m.extra.get("task").filter(|x| truthy(Some(x))).and_then(Value::as_object)
                && decision != "rejected"
                && t.get("state").and_then(Value::as_str) != Some("Done")
            {
                let mut task = t.clone();
                task.insert("state".into(), Value::from("Done"));
                task.insert(
                    "closed".into(),
                    json!({ "at": now, "how": "person", "who": who, "summary": if note.is_empty() { "Applied in the drawing." } else { note } }),
                );
                patch.insert("task".into(), Value::Object(task));
            }
            let _ = tx.update(id, &patch, true);
            applied.push(Value::from(id));
        }
        Ok(())
    })
    .map_err(|e| e.to_string())?;
    Ok(json!({ "applied": applied, "unknown": unknown, "skipped": skipped }))
}
