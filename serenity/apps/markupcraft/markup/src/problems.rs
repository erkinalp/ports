//! `problems-markupcraft.js` (the pure part) — what MarkupCraft could not bring in from a PDF, as shared Problems (0.8 P.6;
//! spec docs/0.8-PROBLEMS-SPEC.md § 10): pages pdf.js could not draw (error), pictures on a page that could not be drawn
//! (warning), pages the text reader (OCR) could not read (warning) and pages it found no words on (note). Kind `import`:
//! one problem per page and kind of loss, never one per picture. Also the open tasks past their due day.
//!
//!   page_problems(render, ocr, title_of, t) → [problem]      the words are render.* and ocr.done.*
//!   task_problems(markups, title_of, day, t) → [problem]     one warning per overdue task, kind `check`
//! Open: page_anchor / page_markers (the on-page ⚠ adapter: needs the view's bounds).

use crate::js::{slice16, to_js_string, truthy};
use serde_json::{Map, Value, json};

fn val_text(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(x) => to_js_string(x),
    }
}

fn entries(v: &Value) -> Vec<(String, Value)> {
    v.as_object().map(|m| m.iter().map(|(k, x)| (k.clone(), x.clone())).collect()).unwrap_or_default()
}

fn base(id: &str, code: &str, severity: &str, text: String, msg: Value, title_of: &dyn Fn(&str) -> String) -> Value {
    let mut m = Map::new();
    m.insert("code".into(), Value::from(code));
    m.insert("severity".into(), Value::from(severity));
    m.insert("text".into(), Value::from(text));
    m.insert("about".into(), json!([{ "kind": "sheet", "id": id, "label": title_of(id) }]));
    m.insert("where".into(), json!({ "space": "sheet", "sheet": id }));
    m.insert("source".into(), json!({ "name": "markupcraft.pages" }));
    if !msg.is_null() {
        m.insert("msg".into(), msg);
    }
    Value::Object(m)
}

/// `pageProblems({ render, ocr, titleOf }, { t })`: pages that failed to draw, pictures lost, OCR failures and empty pages.
pub fn page_problems(render: &Value, ocr: &Value, title_of: &dyn Fn(&str) -> String, t: &dyn Fn(&str, &Value) -> String) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for (id, f) in entries(render) {
        if !f.is_object() {
            continue;
        }
        let sheet = title_of(&id);
        if f.get("kind").and_then(Value::as_str) == Some("image") {
            let n = match f.get("n") {
                Some(x) if truthy(Some(x)) => x.clone(),
                _ => Value::from(0),
            };
            let msg = json!({ "key": "render.image_failed", "vars": { "sheet": sheet, "n": n } });
            let vars = msg.get("vars").cloned().unwrap_or(Value::Null);
            let text = t("render.image_failed", &vars);
            out.push(base(&id, "page.image", "warning", text, msg, title_of));
        } else {
            let reason = slice16(&val_text(f.get("message")), 200);
            let msg = json!({ "key": "render.failed", "vars": { "sheet": sheet, "reason": reason } });
            let vars = msg.get("vars").cloned().unwrap_or(Value::Null);
            let text = t("render.failed", &vars);
            out.push(base(&id, "page.draw", "error", text, msg, title_of));
        }
    }
    for (id, what) in entries(ocr) {
        let sheet = title_of(&id);
        match what.as_str() {
            Some("failed") => {
                let text = format!("{sheet}: {}", t("ocr.done.failed", &json!({ "n": 1 })));
                out.push(base(&id, "page.ocr.failed", "warning", text, Value::Null, title_of));
            }
            Some("empty") => {
                let text = format!("{sheet}: {}", t("ocr.done.empty", &json!({ "n": 1 })));
                out.push(base(&id, "page.ocr.empty", "note", text, Value::Null, title_of));
            }
            _ => {}
        }
    }
    out
}

fn first_text(cands: &[Option<&Value>]) -> String {
    for c in cands {
        if let Some(v) = c {
            if truthy(Some(v)) {
                return val_text(Some(v));
            }
        }
    }
    String::new()
}

/// `taskProblems(markups, { titleOf, day }, { t })`: open tasks past their due day, as shared Problems (one warning per task,
/// kind `check`, about the markup).
pub fn task_problems(markups: &Value, title_of: &dyn Fn(&str) -> String, day: &str, t: &dyn Fn(&str, &Value) -> String) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    for m in markups.as_array().cloned().unwrap_or_default() {
        let Some(k) = m.get("task").filter(|v| truthy(Some(v))) else {
            continue;
        };
        if k.get("state").and_then(Value::as_str) == Some("Done") {
            continue;
        }
        let due = val_text(k.get("due"));
        if due.is_empty() || due.as_str() >= day {
            continue;
        }
        let title = slice16(&first_text(&[k.get("title"), m.get("text"), m.get("comment"), m.get("id")]), 120);
        let who = match k.get("assignee") {
            Some(a) if truthy(Some(a)) => {
                let name = val_text(a.get("name"));
                if truthy(Some(&Value::from(name.clone()))) {
                    name
                } else if a.get("kind").and_then(Value::as_str) == Some("assistant") {
                    "assistant".to_string()
                } else {
                    String::new()
                }
            }
            _ => String::new(),
        };
        let msg = json!({ "key": "tasks.problem.overdue", "vars": { "title": title, "due": due, "who": who } });
        let vars = msg.get("vars").cloned().unwrap_or(Value::Null);
        let text = t("tasks.problem.overdue", &vars);
        let id = val_text(m.get("id"));
        let sheet = val_text(m.get("sheet"));
        let mut o = Map::new();
        o.insert("code".into(), Value::from("task.overdue"));
        o.insert("severity".into(), Value::from("warning"));
        o.insert("text".into(), Value::from(text));
        o.insert("msg".into(), msg);
        o.insert("about".into(), json!([{ "kind": "markup", "id": id, "label": title_of(&sheet) }]));
        o.insert("where".into(), json!({ "space": "sheet", "sheet": sheet }));
        o.insert("source".into(), json!({ "name": "markupcraft.tasks" }));
        out.push(Value::Object(o));
    }
    out
}
