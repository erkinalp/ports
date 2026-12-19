//! `sidecar.js` — the JSON file that rides with the drawing: `<name>.markups.json` (0.8 EG.64, H5 of FILE-FORMATS.md).
//! It carries no second task model: each entry holds exactly what `clean_task` stores on a markup, plus the markup's id
//! (the join key), its thread (the history of status changes and comments), and the rule the task closes by.
//!
//!   { format: 'markupcraft-markups', version: 1, pdf: 'name.pdf', autoClose: boolean,
//!     tasks: [ { id, sheet, kind, text, task, rule: 'close-on-change' | 'manual', history: [...] } ],
//!     saved: ISO }
//!
//! `build_sidecar`, `sidecar_text`, `read_sidecar`, `apply_sidecar`, `last_activity`.

use crate::js::len16;
use crate::json::stringify;
use crate::model::{Env, Markup, Reply, Store, StoreError, clean_reply};
use crate::tasks::{clean_task, line, reply_value, task_of};
use cc_m3d::json::Out;
use serde_json::{Map, Value, json};

pub const FORMAT: &str = "markupcraft-markups";
pub const VERSION: i64 = 1;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_TASKS: usize = 20_000;
const MAX_HISTORY: usize = 200;

fn truthy(v: Option<&Value>) -> bool {
    crate::js::truthy(v)
}
fn rule_of(task: Option<&Value>) -> &'static str {
    if task.and_then(|t| t.get("link")).is_some_and(|l| truthy(Some(l))) { "close-on-change" } else { "manual" }
}

/// The moment a task last changed: its newest history entry, its closing, its link baseline or its start. For "which
/// side is newer" when a file and a sidecar both hold it.
pub fn last_activity(task: Option<&Value>, history: &[Value]) -> String {
    let mut stamps: Vec<String> = Vec::new();
    if let Some(t) = task {
        for v in [t.get("created"), t.get("closed").and_then(|c| c.get("at")), t.get("link").and_then(|l| l.get("at"))] {
            if let Some(s) = v.and_then(Value::as_str).filter(|s| !s.is_empty()) {
                stamps.push(s.to_string());
            }
        }
    }
    for h in history {
        if let Some(s) = h.get("date").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            stamps.push(s.to_string());
        }
    }
    stamps.sort();
    stamps.pop().unwrap_or_default()
}

fn strip_ms(iso: &str) -> String {
    if let Some(z) = iso.rfind('Z') {
        let head = &iso[..z];
        if let Some(dot) = head.rfind('.') {
            return format!("{}Z", &head[..dot]);
        }
    }
    iso.to_string()
}

fn history_value(r: &Reply) -> Value {
    let mut m = Map::new();
    m.insert("id".into(), Value::from(r.id.clone()));
    m.insert("author".into(), Value::from(r.author.clone()));
    m.insert("date".into(), Value::from(r.date.clone()));
    m.insert("kind".into(), Value::from(r.kind.clone()));
    m.insert("status".into(), Value::from(r.status.clone()));
    m.insert("text".into(), Value::from(r.text.clone()));
    Value::Object(m)
}

/// `buildSidecar(markups, { pdf, autoClose, now })` → the object (tasks sorted by id: one entry per line group).
pub fn build_sidecar(markups: &[&Markup], pdf: &str, auto_close: bool, now: &str) -> Value {
    let mut tasks: Vec<Value> = Vec::new();
    for m in markups {
        let Some(task) = task_of(m) else { continue };
        let mut history: Vec<Value> = m.replies.iter().map(history_value).collect();
        if history.len() > MAX_HISTORY {
            history = history.split_off(history.len() - MAX_HISTORY);
        }
        let text = if !m.text.is_empty() {
            line(Some(&Value::String(m.text.clone())), 200)
        } else if !m.comment.is_empty() {
            line(Some(&Value::String(m.comment.clone())), 200)
        } else {
            line(Some(&Value::String(m.label.clone())), 200)
        };
        tasks.push(json!({
            "id": m.id,
            "sheet": m.sheet().to_string(),
            "kind": m.kind,
            "text": text,
            "task": task.clone(),
            "rule": rule_of(Some(task)),
            "history": history,
        }));
    }
    tasks.sort_by(|a, b| {
        let (x, y) = (a.get("id").and_then(Value::as_str).unwrap_or(""), b.get("id").and_then(Value::as_str).unwrap_or(""));
        x.cmp(y)
    });
    json!({
        "format": FORMAT,
        "version": VERSION,
        "pdf": line(Some(&Value::String(pdf.to_string())), 255),
        "autoClose": auto_close,
        "tasks": tasks,
        "saved": strip_ms(now),
    })
}

fn pretty1(o: &mut Out, v: &Value, depth: usize) {
    match v {
        Value::Object(m) if !m.is_empty() => {
            o.ch('{');
            let mut first = true;
            for (k, x) in m {
                if !first {
                    o.ch(',');
                }
                first = false;
                o.ch('\n');
                for _ in 0..=depth {
                    o.ch(' ');
                }
                o.key(k);
                o.ch(' ');
                pretty1(o, x, depth + 1);
            }
            o.ch('\n');
            for _ in 0..depth {
                o.ch(' ');
            }
            o.ch('}');
        }
        Value::Array(a) if !a.is_empty() => {
            o.ch('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    o.ch(',');
                }
                o.ch('\n');
                for _ in 0..=depth {
                    o.ch(' ');
                }
                pretty1(o, x, depth + 1);
            }
            o.ch('\n');
            for _ in 0..depth {
                o.ch(' ');
            }
            o.ch(']');
        }
        _ => o.value(v),
    }
}

fn looks_like_number_list(content: &str) -> bool {
    let mut any = false;
    for part in content.split(',') {
        let p = part.trim();
        if p.is_empty() {
            return false;
        }
        let mut chars = p.chars();
        let Some(first) = chars.next() else { return false };
        if first == '-' {
            if !chars.next().is_some_and(|c| c.is_ascii_digit()) {
                return false;
            }
        } else if !first.is_ascii_digit() {
            return false;
        }
        if p.chars().any(|c| matches!(c, '[' | ']' | '{' | '}' | '"' | '\n')) {
            return false;
        }
        any = true;
    }
    any
}

/// The regex in the JS: a list of plain numbers on one line (a region's rectangle, a line segment).
fn collapse_numeric_arrays(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '[' {
            let mut j = i + 1;
            let mut ok = false;
            while j < chars.len() {
                match chars[j] {
                    ']' => {
                        ok = true;
                        break;
                    }
                    '[' | '{' | '}' | '"' => break,
                    _ => j += 1,
                }
            }
            if ok && j > i + 1 {
                let content: String = chars[i + 1..j].iter().collect();
                if content.contains('\n') && looks_like_number_list(&content) {
                    let parts: Vec<String> = content.split(',').filter(|p| !p.trim().is_empty()).map(|p| p.trim().to_string()).collect();
                    out.push('[');
                    out.push_str(&parts.join(", "));
                    out.push(']');
                    i = j + 1;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// One property per line, a list of plain numbers on one line (a region's rectangle, a line segment), `saved` last.
pub fn sidecar_text(obj: &Value) -> String {
    let Some(o) = obj.as_object() else { return String::new() };
    let mut ordered = Map::new();
    for (k, v) in o {
        if k != "saved" {
            ordered.insert(k.clone(), v.clone());
        }
    }
    if let Some(sv) = o.get("saved") {
        ordered.insert("saved".into(), sv.clone());
    }
    let mut out = Out::new(false);
    pretty1(&mut out, &Value::Object(ordered), 0);
    collapse_numeric_arrays(&out.s) + "\n"
}

fn err(why: &str) -> Value {
    json!({ "ok": false, "why": why })
}

/// `readSidecar(text)`: the file checked, never trusted. → { ok: true, sidecar } | { ok: false, why }.
pub fn read_sidecar(input: &str, env: &mut Env) -> Value {
    if len16(input) > MAX_BYTES {
        return err("size");
    }
    let o: Value = match serde_json::from_str(input) {
        Ok(v) => v,
        Err(_) => return err("json"),
    };
    let Some(o) = o.as_object() else { return err("format") };
    if o.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return err("other");
    }
    let version = match o.get("version") {
        Some(Value::Number(x)) => x.as_f64().filter(|v| v.is_finite() && (v.fract() == 0.0 || *v == 0.0)),
        _ => None,
    };
    let Some(version) = version else { return err("version") };
    if version < 1.0 {
        return err("version");
    }
    if version > VERSION as f64 {
        return err("newer");
    }
    let now = env.now_iso();
    let mut tasks: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    if let Some(Value::Array(list)) = o.get("tasks") {
        for e in list.iter().take(MAX_TASKS) {
            let Some(eo) = e.as_object() else { continue };
            let Some(id) = eo.get("id").and_then(Value::as_str).filter(|id| id_ok(id)) else { continue };
            if seen.iter().any(|x| x == id) {
                continue;
            }
            let Some(task) = clean_task(eo.get("task"), &now) else { continue };
            seen.push(id.to_string());
            let mut history: Vec<Value> = Vec::new();
            let mut raw: Vec<Value> = jv_arr(eo.get("history"));
            if raw.len() > MAX_HISTORY {
                raw = raw.split_off(raw.len() - MAX_HISTORY);
            }
            for h in &raw {
                if let Some(r) = clean_reply(env, h) {
                    history.push(history_value(&r));
                }
            }
            tasks.push(json!({
                "id": id,
                "sheet": line(eo.get("sheet"), 255),
                "kind": line(eo.get("kind"), 30),
                "text": line(eo.get("text"), 200),
                "task": task,
                "rule": rule_of(eo.get("task")),
                "history": history,
            }));
        }
    }
    json!({ "ok": true, "sidecar": {
        "format": FORMAT,
        "version": version,
        "pdf": line(o.get("pdf"), 255),
        "autoClose": o.get("autoClose") == Some(&Value::Bool(true)),
        "tasks": tasks,
        "saved": if let Some(sv) = o.get("saved").and_then(Value::as_str) { line(Some(&Value::String(sv.to_string())), 40) } else { String::new() },
    } })
}

fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn jv_arr(v: Option<&Value>) -> Vec<Value> {
    match v {
        Some(Value::Array(a)) => a.clone(),
        _ => Vec::new(),
    }
}

/// `applySidecar(store, sidecar, { who })`: put the file's tasks on the markups the open set already has (matched by
/// markup id). A markup with no task gets the file's; one that has a task keeps whichever side was changed later (a tie
/// keeps the open set's); the thread gains the entries it lacks (by reply id). A task whose markup is not in the open
/// set is listed in `orphans` and left alone. One undo step. → { added, updated, kept, orphans }.
pub fn apply_sidecar(store: &mut Store, sidecar: &Value, who: &str) -> Value {
    let _ = who;
    let mut added: Vec<Value> = Vec::new();
    let mut updated: Vec<Value> = Vec::new();
    let mut kept: Vec<Value> = Vec::new();
    let mut orphans: Vec<Value> = Vec::new();
    let mut todo: Vec<(String, Map<String, Value>)> = Vec::new();
    let tasks = jv_arr(sidecar.get("tasks"));
    for e in &tasks {
        let Some(id) = e.get("id").and_then(Value::as_str) else { continue };
        let Some(m) = store.get(id).cloned() else {
            orphans.push(Value::from(id));
            continue;
        };
        let mine = task_of(&m).cloned();
        let have: Vec<String> = m.replies.iter().map(|r| r.id.clone()).collect();
        let history = jv_arr(e.get("history"));
        let extra: Vec<Value> = history
            .iter()
            .filter(|h| match h.get("id").and_then(Value::as_str) {
                Some(hid) => !have.iter().any(|x| x == hid),
                None => true,
            })
            .cloned()
            .collect();
        let replies: Option<Value> = if extra.is_empty() {
            None
        } else {
            let mut all: Vec<(String, Value)> = m.replies.iter().map(|r| (r.date.clone(), reply_value(r))).collect();
            for h in &extra {
                if let Some(r) = clean_reply(&mut store.env, h) {
                    all.push((r.date.clone(), reply_value(&r)));
                }
            }
            all.sort_by(|a, b| a.0.cmp(&b.0));
            Some(Value::Array(all.into_iter().map(|(_, v)| v).collect()))
        };
        let their_task = e.get("task").cloned().unwrap_or(Value::Null);
        let mine_dates: Vec<Value> = m.replies.iter().map(|r| json!({ "date": r.date })).collect();
        let theirs_newer = mine.is_none() || last_activity(Some(&their_task), &history) > last_activity(mine.as_ref(), &mine_dates);
        let task = if theirs_newer { their_task.clone() } else { mine.clone().unwrap_or(Value::Null) };
        if mine.is_none() {
            added.push(Value::from(m.id.clone()));
        } else if theirs_newer && stringify(mine.as_ref().unwrap_or(&Value::Null)) != stringify(&their_task) {
            updated.push(Value::from(m.id.clone()));
        } else if replies.is_none() {
            kept.push(Value::from(m.id.clone()));
            continue;
        } else {
            updated.push(Value::from(m.id.clone()));
        }
        let mut patch = Map::new();
        patch.insert("task".into(), task.clone());
        if let Some(r) = replies {
            patch.insert("replies".into(), r);
        }
        if task.get("state").and_then(Value::as_str) == Some("Done") && m.status != "Completed" {
            patch.insert("status".into(), Value::from("Completed"));
        }
        todo.push((m.id.clone(), patch));
    }
    if !todo.is_empty() {
        let label = format!("Tasks file: {} {}", todo.len(), if todo.len() == 1 { "task" } else { "tasks" });
        let _ = store.change(&label, |tx| -> Result<(), StoreError> {
            for (id, patch) in &todo {
                let _ = tx.update(id, patch, true);
            }
            Ok(())
        });
    }
    json!({
        "added": Value::Array(added),
        "updated": Value::Array(updated),
        "kept": Value::Array(kept),
        "orphans": Value::Array(orphans),
    })
}
