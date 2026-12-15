//! `issuelog/host.js` + the DOM-free half of `issues-markup.js`: the panel's host for an app that keeps the issue history
//! as one JSON object in its own file (0.10 BK.48). The host is a set of callbacks (`t`, `read`, `write`, `sheets`,
//! `own`, `records`, `stage`, and the rest of the panel's options), so it is DOM-free and testable; the panel mount
//! (issuelog/panel.js) and `mountMarkupIssues` stay with the UI.
//!
//!   sheetId(text) → an id made of the characters the history allows
//!   FileHost { t, app, read, write, sheets, canIssue, own, records, stage } → get() · set(history, label) ·
//!       sheets() · changes(id) · issue(spec)
//!   markupSheets(sheets, onSheet) → [{ id, number, title, hash }]
//!   markRecords(history, markups, issue, { typeName, sheetLabel, today, now }) → history'

use crate::issuelog::{add_issue, changes_since, clean_history, merge_history, next_ref, plan_issue, put_record, sheet_print};
use crate::js::slice16;
use crate::json::stringify;
use serde_json::{Map, Value, json};

fn to_str(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => {
            if *b {
                "true".into()
            } else {
                "false".into()
            }
        }
        Some(x) => stringify(x),
    }
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(x) => !x.as_array().map(|a| a.is_empty()).unwrap_or(false) && !x.as_object().map(|m| m.is_empty()).unwrap_or(false),
    }
}

/// `sheetId(text)`: an id made of the characters the history allows (others become '_'), at most 80.
pub fn sheet_id(text: &Value) -> String {
    let s = match text {
        Value::Null => String::new(),
        x => to_str(Some(x)),
    };
    let cleaned: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == ':' || c == '$' || c == '-' { c } else { '_' })
        .collect();
    slice16(&cleaned, 80)
}

/// The panel's host for an app that keeps the issue history in its own file.
pub struct FileHost<'a> {
    pub t: &'a dyn Fn(&str, &Value) -> String,
    pub app: &'a str,
    pub read: &'a dyn Fn() -> Value,
    pub write: &'a dyn Fn(&Value, &str),
    pub sheets: Option<&'a dyn Fn() -> Vec<Value>>,
    pub can_issue: bool,
    pub own: Option<&'a dyn Fn() -> Value>,
    pub stage: Option<&'a dyn Fn() -> String>,
}

impl<'a> FileHost<'a> {
    /// The history as shown: the stored one, and when the app keeps its own issues too, the merged union (no `added`).
    pub fn get(&self) -> Value {
        let kept = clean_history(&(self.read)());
        match self.own {
            None => kept,
            Some(own) => {
                let mine = clean_history(&own());
                let mut m = merge_history(&mine, &kept);
                if let Some(o) = m.as_object_mut() {
                    o.remove("added");
                }
                m
            }
        }
    }

    /// Store the history (never the app's own issues), with the undo label.
    pub fn set(&self, history: &Value, label: &str) {
        let mine: Vec<String> = match self.own {
            Some(own) => clean_history(&own())
                .get("issues")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|i| i.get("id").and_then(Value::as_str).map(|s| s.to_string())).collect())
                .unwrap_or_default(),
            None => Vec::new(),
        };
        let ch = clean_history(history);
        let issues: Vec<Value> = ch
            .get("issues")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|i| !mine.iter().any(|m| i.get("id").and_then(Value::as_str) == Some(m.as_str())))
            .collect();
        let mut out = ch.as_object().cloned().unwrap_or_default();
        out.insert("issues".into(), Value::Array(issues));
        (self.write)(&Value::Object(out), label);
    }

    /// What changed since an issue on the app's sheets (null when the issue is not known).
    pub fn changes(&self, id: &str) -> Value {
        let h = self.get();
        let issue = h
            .get("issues")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|i| i.get("id").and_then(Value::as_str) == Some(id)))
            .cloned();
        match issue {
            None => Value::Null,
            Some(i) => {
                let sheets = self.sheets.map(|f| f()).unwrap_or_default();
                changes_since(&i, &json!({ "sheets": sheets }))
            }
        }
    }

    /// Plan an issue on the chosen sheets, add it, store the history; returns the issue.
    pub fn issue(&self, spec: &Value) -> Value {
        let h = self.get();
        let sheets = self.sheets.map(|f| f()).unwrap_or_default();
        let ids = spec.get("sheetIds").and_then(Value::as_array).cloned().unwrap_or_default();
        let chosen: Vec<Value> = sheets.iter().filter(|s| s.get("id").is_some_and(|id| ids.iter().any(|x| x == id))).cloned().collect();
        let stage = self.stage.map(|f| f()).unwrap_or_default();
        let issue = plan_issue(
            &h,
            &json!({
                "code": spec.get("code").cloned().unwrap_or(Value::Null),
                "purpose": spec.get("purpose").cloned().unwrap_or(Value::Null),
                "name": spec.get("name").cloned().unwrap_or(Value::Null),
                "date": spec.get("date").cloned().unwrap_or(Value::Null),
                "by": spec.get("by").cloned().unwrap_or(Value::Null),
                "note": spec.get("note").cloned().unwrap_or(Value::Null),
                "app": self.app,
                "stage": stage,
                "sheets": chosen,
            }),
        );
        let h2 = add_issue(&h, &issue);
        let label = (self.t)("issues.undo.issue", &json!({ "code": issue.get("code").cloned().unwrap_or(Value::Null) }));
        self.set(&h2, &label);
        issue
    }
}

/// `markupSheets(sheets, store)`: what a MarkupCraft sheet is to the history (id from the key, the print of its markups).
pub fn markup_sheets(sheets: &Value, on_sheet: &dyn Fn(&str) -> Vec<Value>) -> Vec<Value> {
    sheets
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|s| {
            let key = s.get("key").map(|k| to_str(Some(k))).unwrap_or_default();
            let sheet_no = s.get("sheetNo").and_then(Value::as_str).unwrap_or("").to_string();
            let title = s.get("title").and_then(Value::as_str).unwrap_or("").to_string();
            let label = if sheet_no.is_empty() { title.clone() } else { sheet_no.clone() };
            let parts: Vec<Value> = on_sheet(&key)
                .iter()
                .map(|m| {
                    let stamp = m
                        .get("modified")
                        .filter(|v| truthy(Some(v)))
                        .or_else(|| m.get("created").filter(|v| truthy(Some(v))))
                        .map(|v| to_str(Some(v)))
                        .unwrap_or_default();
                    Value::from(format!("{}:{}", to_str(m.get("id")), stamp))
                })
                .collect();
            json!({
                "id": sheet_id(&Value::from(key)),
                "number": sheet_no,
                "title": title,
                "hash": sheet_print(&json!({ "sheet": label }), &Value::Array(parts)),
            })
        })
        .collect()
}

/// The options of `markRecords`.
pub struct MarkOpts<'a> {
    pub type_name: &'a dyn Fn(&str) -> String,
    pub sheet_label: &'a dyn Fn(&str) -> String,
    pub today: &'a str,
    pub now: &'a str,
}

/// `markRecords(history, markups, issue, { typeName, sheetLabel, today })`: each markup becomes a record against the issue
/// (a cloud as a revision cloud at the issue's revision, anything else as a markup); an existing record of that target
/// keeps its id, ref and status.
pub fn mark_records(history: &Value, markups: &Value, issue: &Value, opts: &MarkOpts) -> Value {
    let mut h = history.clone();
    for m in markups.as_array().cloned().unwrap_or_default() {
        let ty = m.get("type").and_then(Value::as_str).unwrap_or("");
        let kind = if ty == "cloud" || ty == "cloudrect" { "cloud" } else { "markup" };
        let target = m.get("id").cloned().unwrap_or(Value::Null);
        let old = h.get("records").and_then(Value::as_array).and_then(|a| a.iter().find(|r| r.get("target") == Some(&target))).cloned();
        let id = match old.as_ref().and_then(|o| o.get("id")).filter(|v| truthy(Some(v))) {
            Some(v) => v.clone(),
            None => Value::from(format!("m{}", sheet_id(&target))),
        };
        let ref_ = match old.as_ref().and_then(|o| o.get("ref")).filter(|v| truthy(Some(v))) {
            Some(v) => v.clone(),
            None => Value::from(next_ref(&h, kind, &Value::Array(Vec::new()))),
        };
        let title_s = {
            let chosen = m.get("text").filter(|v| truthy(Some(v))).or_else(|| m.get("label").filter(|v| truthy(Some(v))));
            match chosen {
                Some(v) => to_str(Some(v)),
                None => (opts.type_name)(ty),
            }
        };
        let status = match old.as_ref().and_then(|o| o.get("status")).filter(|v| truthy(Some(v))) {
            Some(v) => v.clone(),
            None => Value::from("open"),
        };
        let sheet_key = m.get("sheet").map(|v| to_str(Some(v))).unwrap_or_default();
        let sheet_l = (opts.sheet_label)(&sheet_key);
        let sheets: Vec<Value> = if sheet_l.is_empty() { Vec::new() } else { vec![Value::from(sheet_l)] };
        let by = m.get("author").and_then(Value::as_str).unwrap_or("").to_string();
        let rec = json!({
            "id": id,
            "kind": kind,
            "issue": issue.get("id").cloned().unwrap_or(Value::Null),
            "ref": ref_,
            "title": slice16(&title_s, 200),
            "date": opts.today,
            "by": by,
            "status": status,
            "sheets": sheets,
            "rev": issue.get("code").cloned().unwrap_or(Value::Null),
            "app": "markupcraft",
            "target": target,
            "at": opts.now,
        });
        h = put_record(&h, &rec);
    }
    h
}

#[allow(dead_code)]
fn _unused_json(m: &Map<String, Value>) -> usize {
    m.len()
}
