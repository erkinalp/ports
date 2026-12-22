//! MarkupCraft's Issues panel and the issues-markup glue (M.8, 0.10 BK.46/BK.48), ported from `issuelog/panel.js`,
//! `mountMarkupIssues` and the DOM-free parts of `issues-markup.js` over `cc_markup::issuelog` and
//! `cc_markup::issuelog_host`: the project issues (record an issue on chosen sheets, changes since an issue, remove),
//! the records against an issue (add, edit, remove, kinds and statuses), recording the selected markups, the drawing
//! changelog table, saving / reading an issue history and its CSV. A sheet's print is its markups' ids and last
//! changes (`markup_sheets`), so "changes since" says which sheets changed after an issue.
//!
//! The history is kept with the open plan set in memory here (the JS keeps it in the PDF's `/MarkupCraftShell`; the
//! Rust io-markup reader/writer does not carry the shell yet).
//!
//! Commands (`markup.issues`):
//!   "" | "open"                 show the panel
//!   "issue"                     open the issue form
//!   "issue-cancel"              close it
//!   "issue:{JSON}"              record an issue {code[, purpose, name, date, by, note, sheetIds]} (sheetIds default: all)
//!   "changes:ID" | "changes-close"
//!   "record" | "record:ID"      open the record form (new, or editing ID)
//!   "record-cancel"
//!   "record-save:{JSON}"        save a record {id?, kind, issue, ref, title, date, by, note, status, sheets, rev, link,
//!                               file?, elements?, target?}
//!   "record-remove:ID"
//!   "issue-remove:ID"
//!   "mark"                      record the selected markups against the latest issue
//!   "export" | "csv"            put the issue history JSON / changelog CSV in the host's outbox
//!   "import-json:TEXT"          read an issue history from JSON text (the panel reads a file through the host)

use cc_markup::i18n::{Fill, t, t0};
use cc_markup::issuelog::{
    PURPOSES, RECORD_KINDS, RECORD_STATES, add_issue, changelog, changelog_csv, changelog_table, changes_since, clean_history, drop_record,
    history_json, merge_history, next_code, next_ref, plan_issue, put_record, read_history_json, remove_issue, text_print,
};
use cc_markup::issuelog_host::{MarkOpts, mark_records, markup_sheets};
use cc_markup::model::type_name;
use egui::RichText;
use serde_json::{Map, Value, json};

use crate::pdfview::PdfView;
use crate::theme::Tokens;

/// The panel's state: the stored history, the open forms, the changes view and the message line.
#[derive(Debug, Clone)]
pub struct IssueState {
    /// the stored history (null / null object = empty)
    pub history: Value,
    pub msg: String,
    pub err: bool,
    pub force_open: bool,
    /// the issue form
    pub form: bool,
    pub f_code: String,
    pub f_purpose: String,
    pub f_name: String,
    pub f_date: String,
    pub f_by: String,
    pub f_note: String,
    pub f_sheets: Vec<String>,
    /// the record form
    pub rec_form: bool,
    pub rec_edit: String,
    pub rec_kind: String,
    pub rec_issue: String,
    pub rec_ref: String,
    pub rec_title: String,
    pub rec_date: String,
    pub rec_by: String,
    pub rec_status: String,
    pub rec_sheets: String,
    pub rec_rev: String,
    pub rec_link: String,
    pub rec_note: String,
    pub rec_file: Value,
    pub rec_target: String,
    pub rec_app: String,
    pub rec_at: String,
    pub rec_pick: Vec<String>,
    /// the changes since view: (issue id, changes_since result or null)
    pub changes: Option<Value>,
    pub changes_of: String,
}

impl Default for IssueState {
    fn default() -> Self {
        IssueState {
            history: Value::Null,
            msg: String::new(),
            err: false,
            force_open: false,
            form: false,
            f_code: String::new(),
            f_purpose: "information".into(),
            f_name: String::new(),
            f_date: String::new(),
            f_by: String::new(),
            f_note: String::new(),
            f_sheets: Vec::new(),
            rec_form: false,
            rec_edit: String::new(),
            rec_kind: "instruction".into(),
            rec_issue: String::new(),
            rec_ref: String::new(),
            rec_title: String::new(),
            rec_date: String::new(),
            rec_by: String::new(),
            rec_status: "open".into(),
            rec_sheets: String::new(),
            rec_rev: String::new(),
            rec_link: String::new(),
            rec_note: String::new(),
            rec_file: Value::Null,
            rec_target: String::new(),
            rec_app: String::new(),
            rec_at: String::new(),
            rec_pick: Vec::new(),
            changes: None,
            changes_of: String::new(),
        }
    }
}

fn val_str(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(x) => cc_markup::js::to_js_string(x),
    }
}

fn trim_s(s: &str) -> String {
    cc_markup::js::trim(s).to_string()
}

/// `fileBase()`: the first open file's name without ".pdf", else "markups".
fn file_base_of(p: &PdfView) -> String {
    let name = p.files().first().map(|f| f.name.clone()).unwrap_or_default();
    let lower = name.to_lowercase();
    if lower.ends_with(".pdf") && name.len() >= 4 {
        name.get(..name.len() - 4).unwrap_or(&name).to_string()
    } else if name.is_empty() {
        "markups".into()
    } else {
        name
    }
}

impl PdfView {
    /// The open sheets as `markupSheets` takes them: [{ id, number, title, hash }].
    fn issue_sheets(&mut self) -> Vec<Value> {
        let sheets_json = Value::Array(
            self.sheet_list().into_iter().map(|s| json!({ "key": s.key, "sheetNo": s.info.sheet_no, "title": s.info.title })).collect(),
        );
        let store = &self.store;
        let on_sheet = |key: &str| -> Vec<Value> {
            store.on_sheet(key).into_iter().map(|m| json!({ "id": m.id, "modified": m.modified, "created": m.created })).collect()
        };
        markup_sheets(&sheets_json, &on_sheet)
    }

    /// The clean history as shown.
    fn issue_hist(&self) -> Value {
        clean_history(&self.issues.history)
    }

    fn issue_today(&self) -> String {
        cc_markup::js::slice16(&self.store.env.now_iso(), 10)
    }

    /// `issue()` in the panel: open the issue form with its defaults.
    pub fn issue_open_form(&mut self) {
        self.tick();
        let h = self.issue_hist();
        let last = h.get("issues").and_then(Value::as_array).and_then(|a| a.last()).cloned().unwrap_or(Value::Null);
        let purpose = last.get("purpose").and_then(Value::as_str).unwrap_or("information").to_string();
        self.issues.f_code = next_code(&h);
        self.issues.f_purpose = if PURPOSES.contains(&purpose.as_str()) { purpose } else { "information".into() };
        self.issues.f_name = String::new();
        self.issues.f_date = self.issue_today();
        self.issues.f_by = self.tools.author.clone();
        self.issues.f_note = String::new();
        self.issues.f_sheets = self.issue_sheets().iter().filter_map(|s| s.get("id").and_then(Value::as_str).map(str::to_string)).collect();
        self.issues.form = true;
    }

    /// Record an issue from a spec { code, purpose, name, date, by, note, sheetIds } (`fileHost.issue` + the panel's check).
    pub fn issue_record(&mut self, spec: &Value) -> Result<(), String> {
        self.tick();
        let Some(o) = spec.as_object() else {
            return Err("markup.issues: issue spec must be a JSON object".into());
        };
        let h = self.issue_hist();
        let code = cc_markup::js::slice16(&trim_s(&val_str(o.get("code"))), 12);
        let code = if code.is_empty() { next_code(&h) } else { code };
        if h.get("issues")
            .and_then(Value::as_array)
            .is_some_and(|a| a.iter().any(|i| i.get("code").and_then(Value::as_str) == Some(code.as_str())))
        {
            self.issues.msg = t("issues.err.code", &[("code", Fill::S(code))]);
            self.issues.err = true;
            return Ok(());
        }
        let sheets = self.issue_sheets();
        let ids: Option<Vec<String>> = o.get("sheetIds").and_then(Value::as_array).map(|a| a.iter().map(|x| val_str(Some(x))).collect());
        let chosen: Vec<Value> = match &ids {
            Some(list) => sheets
                .clone()
                .into_iter()
                .filter(|s| s.get("id").and_then(Value::as_str).is_some_and(|id| list.iter().any(|x| x == id)))
                .collect(),
            None => sheets.clone(),
        };
        if chosen.is_empty() {
            self.issues.msg = t0("issues.err.nosheets");
            self.issues.err = true;
            return Ok(());
        }
        let issue = plan_issue(
            &h,
            &json!({
                "code": code,
                "purpose": o.get("purpose").cloned().unwrap_or(Value::from("information")),
                "name": o.get("name").cloned().unwrap_or(Value::from("")),
                "date": o.get("date").cloned().unwrap_or(Value::from(self.issue_today())),
                "by": o.get("by").cloned().unwrap_or(Value::from("")),
                "note": o.get("note").cloned().unwrap_or(Value::from("")),
                "app": "markupcraft",
                "stage": "",
                "sheets": chosen,
            }),
        );
        let h2 = add_issue(&h, &issue);
        self.issues.history = h2;
        self.issues.form = false;
        let issued_code = val_str(issue.get("code"));
        let n = issue.get("sheets").and_then(Value::as_array).map(Vec::len).unwrap_or(0) as f64;
        let revised = issue
            .get("sheets")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter(|s| s.get("state").and_then(Value::as_str) == Some("revised")).count())
            .unwrap_or(0) as f64;
        self.issues.msg = t("issues.issued", &[("code", Fill::S(issued_code)), ("n", Fill::N(n)), ("revised", Fill::N(revised))]);
        self.issues.err = false;
        Ok(())
    }

    /// The form's "Record this issue".
    pub fn issue_submit(&mut self) -> Result<(), String> {
        let spec = json!({
            "code": trim_s(&self.issues.f_code),
            "purpose": self.issues.f_purpose,
            "name": trim_s(&self.issues.f_name),
            "date": trim_s(&self.issues.f_date),
            "by": trim_s(&self.issues.f_by),
            "note": trim_s(&self.issues.f_note),
            "sheetIds": self.issues.f_sheets,
        });
        self.issue_record(&spec)
    }

    /// The panel's Changes since: compare the issue's sheets with the sheets now.
    pub fn issue_changes(&mut self, id: &str) {
        self.tick();
        let h = self.issue_hist();
        let issue = h
            .get("issues")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|i| i.get("id").and_then(Value::as_str) == Some(id)))
            .cloned();
        let Some(issue) = issue else {
            self.issues.changes = None;
            self.issues.changes_of = String::new();
            self.issues.msg = t0("issues.err.nochanges");
            self.issues.err = true;
            return;
        };
        let sheets = self.issue_sheets();
        let res = changes_since(&issue, &json!({ "sheets": sheets }));
        let c = res.get("counts").cloned().unwrap_or(Value::Null);
        let num = |k: &str| c.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        self.issues.msg = t(
            "issues.changes.sum",
            &[
                ("changed", Fill::N(num("changed"))),
                ("added", Fill::N(num("added"))),
                ("removed", Fill::N(num("removed"))),
                ("same", Fill::N(num("same"))),
            ],
        );
        self.issues.err = false;
        self.issues.changes = Some(res);
        self.issues.changes_of = id.to_string();
    }

    /// The record form's fields of an existing record.
    fn issue_record_form_fill(&mut self, old: &Value) {
        let s = |k: &str| val_str(old.get(k));
        self.issues.rec_edit = s("id");
        self.issues.rec_kind = if RECORD_KINDS.contains(&s("kind").as_str()) { s("kind") } else { "instruction".into() };
        self.issues.rec_issue = s("issue");
        self.issues.rec_ref = s("ref");
        self.issues.rec_title = s("title");
        self.issues.rec_date = s("date");
        self.issues.rec_by = s("by");
        self.issues.rec_status = if RECORD_STATES.contains(&s("status").as_str()) { s("status") } else { "open".into() };
        self.issues.rec_sheets = old
            .get("sheets")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(|x| val_str(Some(x))).collect::<Vec<_>>().join(" "))
            .unwrap_or_default();
        self.issues.rec_rev = s("rev");
        self.issues.rec_link = s("link");
        self.issues.rec_note = s("note");
        self.issues.rec_file = old.get("file").cloned().unwrap_or(Value::Null);
        self.issues.rec_target = s("target");
        self.issues.rec_app = s("app");
        self.issues.rec_at = s("at");
        self.issues.rec_pick =
            old.get("elements").and_then(Value::as_array).map(|a| a.iter().map(|x| val_str(Some(x))).collect()).unwrap_or_default();
    }

    /// Add a record (`record` in the panel): fill the form with the next reference and the latest issue.
    pub fn issue_open_record_form(&mut self) {
        self.tick();
        let h = self.issue_hist();
        let kinds: Vec<&str> = RECORD_KINDS.iter().copied().filter(|k| *k != "cloud").collect();
        let kind = kinds.first().copied().unwrap_or("instruction").to_string();
        let issue = h
            .get("issues")
            .and_then(Value::as_array)
            .and_then(|a| a.last())
            .and_then(|i| i.get("id"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        self.issues.rec_edit.clear();
        self.issues.rec_kind = kind.clone();
        self.issues.rec_issue = issue;
        self.issues.rec_ref = next_ref(&h, &kind, &json!([]));
        self.issues.rec_title.clear();
        self.issues.rec_date = self.issue_today();
        self.issues.rec_by.clear();
        self.issues.rec_status = "open".into();
        self.issues.rec_sheets.clear();
        self.issues.rec_rev.clear();
        self.issues.rec_link.clear();
        self.issues.rec_note.clear();
        self.issues.rec_file = Value::Null;
        self.issues.rec_target.clear();
        self.issues.rec_app.clear();
        self.issues.rec_at.clear();
        self.issues.rec_pick.clear();
        self.issues.rec_form = true;
    }

    /// Edit a record in the panel.
    pub fn issue_open_record_edit(&mut self, id: &str) -> Result<(), String> {
        let h = self.issue_hist();
        let Some(old) = h
            .get("records")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id)))
            .cloned()
        else {
            return Err(format!("markup.issues: no record {id}"));
        };
        self.issue_record_form_fill(&old);
        self.issues.rec_form = true;
        Ok(())
    }

    /// `saveRecord`: save the record form (history only: the file a record names stays where it is).
    #[allow(clippy::too_many_arguments)]
    pub fn issue_record_save(
        &mut self,
        kind: &str,
        issue: &str,
        ref_: &str,
        title: &str,
        date: &str,
        by: &str,
        status: &str,
        sheets: &str,
        rev: &str,
        link: &str,
        note: &str,
        file: &Value,
        elements: Option<&[String]>,
    ) -> Result<(), String> {
        self.tick();
        if !RECORD_KINDS.contains(&kind) {
            return Err(format!("markup.issues: unknown record kind {kind}"));
        }
        let h = self.issue_hist();
        let title = trim_s(title);
        if title.is_empty() {
            self.issues.msg = t0("issues.err.title");
            self.issues.err = true;
            return Ok(());
        }
        let old = if self.issues.rec_edit.is_empty() {
            None
        } else {
            h.get("records")
                .and_then(Value::as_array)
                .and_then(|a| a.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(self.issues.rec_edit.as_str())))
                .cloned()
        };
        let id = match old.as_ref().and_then(|o| o.get("id")).and_then(Value::as_str).filter(|s| !s.is_empty()) {
            Some(s) => s.to_string(),
            None => {
                let n = h.get("records").and_then(Value::as_array).map(Vec::len).unwrap_or(0) as f64;
                let now = self.store.env.now_ms;
                format!("r{}", text_print(&Value::from(format!("{kind}|{title}|{}|{}", cc_markup::js::ns(now), cc_markup::js::ns(n)))))
            }
        };
        let ref_s = {
            let r = trim_s(ref_);
            if r.is_empty() {
                let _ = &h;
                next_ref(&h, kind, &json!([]))
            } else {
                r
            }
        };
        let sheets_list: Vec<Value> = sheets
            .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
            .filter(|s| !s.is_empty())
            .map(|s| Value::from(s.to_string()))
            .collect();
        let old_elements: Vec<Value> = old.as_ref().and_then(|o| o.get("elements")).and_then(Value::as_array).cloned().unwrap_or_default();
        let elem_list: Vec<Value> = match elements {
            Some(list) if old.is_none() => list.iter().map(|s| Value::from(s.clone())).collect(),
            _ => old_elements,
        };
        let f = if file.is_object() { file.clone() } else { old.as_ref().and_then(|o| o.get("file")).cloned().unwrap_or(Value::Null) };
        let app = old.as_ref().and_then(|o| o.get("app")).and_then(Value::as_str).unwrap_or("markupcraft").to_string();
        let target = old.as_ref().and_then(|o| o.get("target")).and_then(Value::as_str).unwrap_or(&self.issues.rec_target).to_string();
        let rec = json!({
            "id": id,
            "kind": kind,
            "issue": issue,
            "ref": ref_s,
            "title": title,
            "date": date,
            "by": trim_s(by),
            "note": trim_s(note),
            "status": status,
            "sheets": sheets_list,
            "elements": elem_list,
            "rev": trim_s(rev),
            "link": trim_s(link),
            "file": f,
            "app": app,
            "target": target,
            "at": self.store.env.now_iso(),
        });
        let h2 = put_record(&h, &rec);
        self.issues.history = h2;
        self.issues.rec_form = false;
        self.issues.rec_edit.clear();
        self.issues.rec_pick.clear();
        let saved_ref = val_str(rec.get("ref"));
        self.issues.msg = t("issues.record.saved", &[("ref", Fill::S(saved_ref))]);
        self.issues.err = false;
        Ok(())
    }

    /// The form's "Save the record".
    pub fn issue_record_submit(&mut self) -> Result<(), String> {
        let sheets = self.issues.rec_sheets.clone();
        let kind = self.issues.rec_kind.clone();
        let issue = self.issues.rec_issue.clone();
        let ref_ = self.issues.rec_ref.clone();
        let title = self.issues.rec_title.clone();
        let date = self.issues.rec_date.clone();
        let by = self.issues.rec_by.clone();
        let status = self.issues.rec_status.clone();
        let rev = self.issues.rec_rev.clone();
        let link = self.issues.rec_link.clone();
        let note = self.issues.rec_note.clone();
        let file = self.issues.rec_file.clone();
        let pick = self.issues.rec_pick.clone();
        self.issue_record_save(
            &kind,
            &issue,
            &ref_,
            &title,
            &date,
            &by,
            &status,
            &sheets,
            &rev,
            &link,
            &note,
            &file,
            if pick.is_empty() { None } else { Some(&pick) },
        )
    }

    /// Save a record from JSON (the command `record-save:{JSON}`).
    pub fn issue_record_save_json(&mut self, spec: &Value) -> Result<(), String> {
        let Some(o) = spec.as_object() else {
            return Err("markup.issues: record spec must be a JSON object".into());
        };
        let s = |k: &str| val_str(o.get(k));
        if let Some(id) = o.get("id").and_then(Value::as_str)
            && !id.is_empty()
            && let Ok(()) = self.issue_open_record_edit(id)
        {
            self.issues.rec_form = false;
        } else {
            self.issues.rec_edit.clear();
        }
        let sheets_s = match o.get("sheets") {
            Some(Value::Array(a)) => a.iter().map(|x| val_str(Some(x))).collect::<Vec<_>>().join(" "),
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let elements: Option<Vec<String>> =
            o.get("elements").and_then(Value::as_array).map(|a| a.iter().map(|x| val_str(Some(x))).collect());
        if let Some(v) = o.get("target").and_then(Value::as_str) {
            self.issues.rec_target = v.to_string();
        }
        if let Some(f) = o.get("file") {
            self.issues.rec_file = f.clone();
        }
        self.issue_record_save(
            &s("kind"),
            &s("issue"),
            &s("ref"),
            &s("title"),
            &s("date"),
            &s("by"),
            &s("status"),
            &sheets_s,
            &s("rev"),
            &s("link"),
            &s("note"),
            &self.issues.rec_file.clone(),
            elements.as_deref(),
        )
    }

    /// Remove a record from the history.
    pub fn issue_record_remove(&mut self, id: &str) {
        let h = self.issue_hist();
        let ref_s = h
            .get("records")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(id)))
            .map(|r| val_str(r.get("ref")))
            .unwrap_or_default();
        self.issues.history = drop_record(&h, id);
        self.issues.msg = t("issues.undo.record.remove", &[("ref", Fill::S(ref_s))]);
        self.issues.err = false;
    }

    /// Remove an issue from the history (its records stay, without an issue).
    pub fn issue_remove(&mut self, id: &str) {
        let h = self.issue_hist();
        let code = h
            .get("issues")
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|i| i.get("id").and_then(Value::as_str) == Some(id)))
            .map(|i| val_str(i.get("code")))
            .unwrap_or_default();
        self.issues.history = remove_issue(&h, id);
        if self.issues.changes_of == id {
            self.issues.changes = None;
            self.issues.changes_of.clear();
        }
        self.issues.msg = t("issues.removed", &[("code", Fill::S(code))]);
        self.issues.err = false;
    }

    /// "Record the selected markups": each selected markup becomes a record against the latest issue.
    pub fn issues_mark_selected(&mut self) -> Result<(), String> {
        self.tick();
        let h = self.issue_hist();
        let last = h.get("issues").and_then(Value::as_array).and_then(|a| a.last()).cloned();
        let marks: Vec<Value> = self.tools.sel.iter().filter_map(|id| self.store.get(id)).map(cc_markup::json::markup_value).collect();
        let Some(issue) = last.filter(|_| !marks.is_empty()) else {
            self.issues.msg = t0("issues.act.marks.none");
            self.issues.err = true;
            return Ok(());
        };
        let today = self.issue_today();
        let now = self.store.env.now_iso();
        let labels: Vec<(String, String)> = self
            .sheet_list()
            .into_iter()
            .map(|s| {
                let label = if s.info.sheet_no.is_empty() { s.info.title } else { s.info.sheet_no };
                (s.key, label)
            })
            .collect();
        let type_fn = |ty: &str| type_name(ty);
        let sheet_fn = |key: &str| labels.iter().find(|(k, _)| k == key).map(|(_, l)| l.clone()).unwrap_or_default();
        let opts = MarkOpts { type_name: &type_fn, sheet_label: &sheet_fn, today: &today, now: &now };
        let h2 = mark_records(&h, &Value::Array(marks.clone()), &issue, &opts);
        let code = val_str(issue.get("code"));
        self.issues.history = h2;
        self.issues.msg = t("issues.act.marks.done", &[("n", Fill::N(marks.len() as f64)), ("code", Fill::S(code))]);
        self.issues.err = false;
        Ok(())
    }

    /// The words the changelog CSV takes (`words()` in panel.js).
    fn issue_words(&self) -> Value {
        let mut w = Map::new();
        let put = |m: &mut Map<String, Value>, k: &str, v: String| {
            m.insert(k.to_string(), Value::String(v));
        };
        put(&mut w, "sheet", t0("issues.h.sheet"));
        put(&mut w, "title", t0("issues.h.title"));
        put(&mut w, "current", t0("issues.h.current"));
        put(&mut w, "issue", t0("issues.h.issue"));
        put(&mut w, "date", t0("issues.h.date"));
        put(&mut w, "purpose", t0("issues.h.purpose"));
        put(&mut w, "name", t0("issues.h.name"));
        put(&mut w, "by", t0("issues.f.by"));
        put(&mut w, "sheets", t0("issues.h.sheets"));
        put(&mut w, "first", t0("issues.w.first"));
        put(&mut w, "revised", t0("issues.w.revised"));
        put(&mut w, "unchanged", t0("issues.w.unchanged"));
        put(&mut w, "records", t0("issues.h.records"));
        put(&mut w, "note", t0("issues.f.note"));
        put(&mut w, "ref", t0("issues.h.ref"));
        put(&mut w, "kind", t0("issues.h.kind"));
        put(&mut w, "status", t0("issues.h.status"));
        put(&mut w, "rev", t0("issues.h.rev"));
        put(&mut w, "link", t0("issues.r.link"));
        put(&mut w, "none", t0("issues.none"));
        for p in PURPOSES {
            w.insert(format!("purpose.{p}"), Value::String(t0(&format!("issues.purpose.{p}"))));
        }
        for k in RECORD_KINDS {
            w.insert(format!("kind.{k}"), Value::String(t0(&format!("issues.kind.{k}"))));
        }
        for s in RECORD_STATES {
            w.insert(format!("status.{s}"), Value::String(t0(&format!("issues.status.{s}"))));
        }
        Value::Object(w)
    }

    /// Put the issue history JSON in the host's outbox (`download(fileBase + ".issues.json", ...)`).
    pub fn issue_export(&mut self) {
        let h = self.issue_hist();
        let name = format!("{}.issues.json", file_base_of(self));
        let text = history_json(&h, &json!({ "prints": Value::Null }));
        self.outbox.push((name, text.into_bytes()));
    }

    /// Put the changelog CSV (with a BOM) in the host's outbox.
    pub fn issue_csv(&mut self) {
        let h = self.issue_hist();
        let words = self.issue_words();
        let csv = changelog_csv(&h, &words, &json!({}));
        let name = format!("{}-changelog.csv", file_base_of(self));
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(csv.as_bytes());
        self.outbox.push((name, bytes));
    }

    /// Read an issue history from JSON text (`readHistoryJson` + `mergeHistory`), with the panel's messages.
    pub fn issue_import_json(&mut self, text: &str) {
        let r = read_history_json(&Value::String(text.to_string()));
        if r.get("ok").and_then(Value::as_bool) != Some(true) {
            let why = r.get("why").and_then(Value::as_str).unwrap_or("format");
            self.issues.msg = t(&format!("issues.err.import.{why}"), &[]);
            self.issues.err = true;
            return;
        }
        let h = self.issue_hist();
        let imported = r.get("history").cloned().unwrap_or(Value::Null);
        let mut m = merge_history(&h, &imported);
        let added = m.get("added").cloned().unwrap_or(Value::Null);
        if let Some(o) = m.as_object_mut() {
            o.remove("added");
        }
        self.issues.history = m;
        let issues_n = added.get("issues").and_then(Value::as_f64).unwrap_or(0.0);
        let records_n = added.get("records").and_then(Value::as_f64).unwrap_or(0.0);
        self.issues.msg = t("issues.imported", &[("issues", Fill::N(issues_n)), ("records", Fill::N(records_n))]);
        self.issues.err = false;
    }

    /// Open the sheet a changes/issue row names (its id is `sheetId(key)`).
    pub fn issue_open_sheet(&mut self, id: &str) {
        let key = self.sheet_keys().into_iter().find(|k| cc_markup::issuelog_host::sheet_id(&Value::from(k.clone())) == id);
        let Some(key) = key else { return };
        if let Some((fid, i)) = self.locate(&key).map(|(f, i)| (f.id.clone(), i)) {
            self.tools.sel.clear();
            self.go_file(&fid, i);
        }
    }

    /// Show the markup a record points at.
    pub fn issue_open_record(&mut self, target: &str) {
        let Some(m) = self.store.get(target).cloned() else { return };
        let key = m.sheet().to_string();
        if let Some((fid, i)) = self.locate(&key).map(|(f, i)| (f.id.clone(), i)) {
            self.go_file(&fid, i);
            self.tools.sel = vec![m.id.clone()];
            self.tool_msg(t0("issues.r.show"));
        }
    }

    fn tool_msg(&mut self, s: String) {
        self.tools.message = s;
    }

    /// The Issues folding row in the sheet panel.
    pub fn issues_panel(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        self.tick();
        let force = if self.issues.force_open {
            self.issues.force_open = false;
            Some(true)
        } else {
            None
        };
        crate::shell::fold_row(ui, tok, "mc-issues", "journal-text", &t0("issues.title"), &t0("issues.intro"), force, |ui| {
            self.issues_panel_body(ui, tok);
        });
    }

    fn issues_panel_body(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        ui.label(RichText::new(t0("issues.intro")).small().color(tok.text_dim));
        if !self.issues.msg.is_empty() {
            let color = if self.issues.err { ui.visuals().error_fg_color } else { tok.text };
            ui.label(RichText::new(&self.issues.msg).small().color(color));
        }
        let h = self.issue_hist();
        let sheets = self.issue_sheets();
        let opts = json!({});
        let l = changelog(&h, &opts);
        let words = self.issue_words();
        let table = changelog_table(&h, &words, &opts);
        let issues = l.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
        let records = l.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
        let own_ids: Vec<String> =
            h.get("records").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|r| val_str(r.get("id"))).collect();
        let sel_ids: Vec<String> = self.tools.sel.clone();
        let has_issue = h.get("issues").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
        let mut act: Vec<IssueAct> = Vec::new();
        ui.horizontal_wrapped(|ui| {
            if ui.add(crate::shell::Btn::new(t0("issues.btn.issue"))).clicked() {
                act.push(IssueAct::OpenIssue);
            }
            if ui.add(crate::shell::Btn::new(t0("issues.btn.record"))).clicked() {
                act.push(IssueAct::OpenRecord);
            }
            let mark = ui.add_enabled(has_issue && !sel_ids.is_empty(), crate::shell::Btn::new(t0("issues.act.marks")));
            if mark.on_disabled_hover_text(t0("issues.act.marks.none")).clicked() {
                act.push(IssueAct::Mark);
            }
            let can_export = !issues.is_empty() || !records.is_empty();
            if ui.add_enabled(can_export, crate::shell::Btn::new(t0("issues.btn.export"))).clicked() {
                act.push(IssueAct::Export);
            }
            if ui.add(crate::shell::Btn::new(t0("issues.btn.import"))).clicked() {
                act.push(IssueAct::Import);
            }
        });
        if self.issues.form {
            ui.add_space(4.0);
            crate::shell::h_plain(ui, tok, &t0("issues.btn.issue"));
            egui::Grid::new("mc-issue-form").num_columns(2).show(ui, |ui| {
                ui.label(RichText::new(t0("issues.f.code")).small());
                ui.add(crate::shell::field(&mut self.issues.f_code).desired_width(120.0));
                ui.end_row();
                ui.label(RichText::new(t0("issues.f.purpose")).small());
                let cur = self.issues.f_purpose.clone();
                egui::ComboBox::from_id_salt("mc-issue-purpose").selected_text(t0(&format!("issues.purpose.{cur}"))).show_ui(ui, |ui| {
                    for p in PURPOSES {
                        if ui.selectable_label(self.issues.f_purpose == p, t0(&format!("issues.purpose.{p}"))).clicked() {
                            self.issues.f_purpose = p.to_string();
                        }
                    }
                });
                ui.end_row();
                ui.label(RichText::new(t0("issues.f.name")).small());
                ui.add(crate::shell::field(&mut self.issues.f_name).hint_text(t0("issues.f.name.ph")).desired_width(170.0));
                ui.end_row();
                ui.label(RichText::new(t0("issues.f.date")).small());
                ui.add(crate::shell::field(&mut self.issues.f_date).desired_width(120.0));
                ui.end_row();
                ui.label(RichText::new(t0("issues.f.by")).small());
                ui.add(crate::shell::field(&mut self.issues.f_by).desired_width(150.0));
                ui.end_row();
                ui.label(RichText::new(t0("issues.f.note")).small());
                ui.add(crate::shell::field(&mut self.issues.f_note).desired_width(170.0));
                ui.end_row();
            });
            ui.label(RichText::new(t0("issues.f.sheets")).small());
            if sheets.is_empty() {
                ui.label(RichText::new(t0("issues.nosheets")).small().color(tok.text_dim));
            } else {
                let mut selected = self.issues.f_sheets.clone();
                for s in &sheets {
                    let sid = val_str(s.get("id"));
                    let number = val_str(s.get("number"));
                    let title = val_str(s.get("title"));
                    let last_of = h.get("issues").and_then(Value::as_array).and_then(|a| {
                        a.iter().rev().find_map(|i| {
                            i.get("sheets")
                                .and_then(Value::as_array)
                                .and_then(|ss| ss.iter().find(|x| val_str(x.get("id")) == sid))
                                .cloned()
                        })
                    });
                    let (state, rev) = match &last_of {
                        None => ("first", String::new()),
                        Some(x) => {
                            if val_str(x.get("hash")) != val_str(s.get("hash")) {
                                ("revised", val_str(x.get("rev")))
                            } else {
                                ("unchanged", val_str(x.get("rev")))
                            }
                        }
                    };
                    let mut on = selected.contains(&sid);
                    let label = format!("{number} {title} {}", t(&format!("issues.sheet.{state}"), &[("rev", Fill::S(rev))]));
                    if ui.checkbox(&mut on, RichText::new(label).small().color(tok.text)).changed() {
                        if on && !selected.contains(&sid) {
                            selected.push(sid.clone());
                        } else if !on {
                            selected.retain(|x| *x != sid);
                        }
                    }
                }
                self.issues.f_sheets = selected;
            }
            ui.label(RichText::new(t0("issues.f.help")).small().color(tok.text_dim));
            ui.horizontal(|ui| {
                if ui.add(crate::shell::Btn::primary(t0("issues.btn.issue.go"))).clicked() {
                    act.push(IssueAct::SubmitIssue);
                }
                if ui.add(crate::shell::Btn::new(t0("issues.btn.cancel"))).clicked() {
                    self.issues.form = false;
                }
            });
        }
        if self.issues.rec_form {
            ui.add_space(4.0);
            crate::shell::h_plain(ui, tok, &t0("issues.btn.record"));
            egui::Grid::new("mc-record-form").num_columns(2).show(ui, |ui| {
                ui.label(RichText::new(t0("issues.r.kind")).small());
                let cur_kind = self.issues.rec_kind.clone();
                egui::ComboBox::from_id_salt("mc-rec-kind").selected_text(t0(&format!("issues.kind.{cur_kind}"))).show_ui(ui, |ui| {
                    for k in RECORD_KINDS.iter().copied().filter(|k| *k != "cloud") {
                        if ui.selectable_label(self.issues.rec_kind == k, t0(&format!("issues.kind.{k}"))).clicked() {
                            self.issues.rec_kind = k.to_string();
                            if self.issues.rec_edit.is_empty() {
                                self.issues.rec_ref = next_ref(&h, k, &json!([]));
                            }
                        }
                    }
                });
                ui.end_row();
                ui.label(RichText::new(t0("issues.r.issue")).small());
                let cur_issue = self.issues.rec_issue.clone();
                let issue_show = if cur_issue.is_empty() {
                    t0("issues.r.noissue")
                } else {
                    issues
                        .iter()
                        .find(|i| val_str(i.get("id")) == cur_issue)
                        .map(|i| format!("{} {}", val_str(i.get("code")), val_str(i.get("date"))))
                        .unwrap_or_else(|| cur_issue.clone())
                };
                egui::ComboBox::from_id_salt("mc-rec-issue").selected_text(issue_show).show_ui(ui, |ui| {
                    if ui.selectable_label(self.issues.rec_issue.is_empty(), t0("issues.r.noissue")).clicked() {
                        self.issues.rec_issue.clear();
                    }
                    for i in &issues {
                        let id = val_str(i.get("id"));
                        let label = format!(
                            "{}{}{}",
                            val_str(i.get("code")),
                            if val_str(i.get("date")).is_empty() { String::new() } else { format!(" {}", val_str(i.get("date"))) },
                            if val_str(i.get("name")).is_empty() { String::new() } else { format!(" {}", val_str(i.get("name"))) }
                        );
                        if ui.selectable_label(self.issues.rec_issue == id, label).clicked() {
                            self.issues.rec_issue = id;
                        }
                    }
                });
                ui.end_row();
                ui.label(RichText::new(t0("issues.r.ref")).small());
                ui.add(crate::shell::field(&mut self.issues.rec_ref).desired_width(120.0));
                ui.end_row();
                ui.label(RichText::new(t0("issues.r.title")).small());
                ui.add(crate::shell::field(&mut self.issues.rec_title).desired_width(180.0));
                ui.end_row();
                ui.label(RichText::new(t0("issues.r.date")).small());
                ui.add(crate::shell::field(&mut self.issues.rec_date).desired_width(120.0));
                ui.end_row();
                ui.label(RichText::new(t0("issues.r.by")).small());
                ui.add(crate::shell::field(&mut self.issues.rec_by).hint_text(t0("issues.r.by.ph")).desired_width(150.0));
                ui.end_row();
                ui.label(RichText::new(t0("issues.r.status")).small());
                let cur_st = self.issues.rec_status.clone();
                egui::ComboBox::from_id_salt("mc-rec-status").selected_text(t0(&format!("issues.status.{cur_st}"))).show_ui(ui, |ui| {
                    for s in RECORD_STATES {
                        if ui.selectable_label(self.issues.rec_status == s, t0(&format!("issues.status.{s}"))).clicked() {
                            self.issues.rec_status = s.to_string();
                        }
                    }
                });
                ui.end_row();
                ui.label(RichText::new(t0("issues.r.sheets")).small());
                ui.add(crate::shell::field(&mut self.issues.rec_sheets).hint_text(t0("issues.r.sheets.ph")).desired_width(170.0));
                ui.end_row();
                ui.label(RichText::new(t0("issues.r.rev")).small());
                ui.add(crate::shell::field(&mut self.issues.rec_rev).desired_width(80.0));
                ui.end_row();
                ui.label(RichText::new(t0("issues.r.link")).small());
                ui.add(crate::shell::field(&mut self.issues.rec_link).hint_text(t0("issues.r.link.ph")).desired_width(180.0));
                ui.end_row();
                ui.label(RichText::new(t0("issues.r.note")).small());
                ui.add(crate::shell::field(&mut self.issues.rec_note).desired_width(180.0));
                ui.end_row();
            });
            if !sel_ids.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    let n = if self.issues.rec_pick.is_empty() { 0 } else { self.issues.rec_pick.len() } as f64;
                    ui.label(RichText::new(t("issues.r.elements", &[("n", Fill::N(n))])).small().color(tok.text_dim));
                    if ui.add(crate::shell::Btn::new(t0("issues.r.elements.take"))).clicked() {
                        self.issues.rec_pick = sel_ids.clone();
                    }
                });
            }
            ui.label(RichText::new(t0("issues.r.help")).small().color(tok.text_dim));
            ui.horizontal(|ui| {
                if ui.add(crate::shell::Btn::primary(t0("issues.btn.record.save"))).clicked() {
                    act.push(IssueAct::SaveRecord);
                }
                if ui.add(crate::shell::Btn::new(t0("issues.btn.cancel"))).clicked() {
                    self.issues.rec_form = false;
                    self.issues.rec_edit.clear();
                    self.issues.rec_pick.clear();
                }
            });
        }
        // Issues table
        crate::shell::h3(ui, tok, &t0("issues.h.issues"));
        if issues.is_empty() {
            ui.label(RichText::new(t0("issues.none")).small().color(tok.text_dim));
        } else {
            egui::ScrollArea::horizontal().id_salt("mc-issue-issues").show(ui, |ui| {
                egui::Grid::new("mc-issues-table").num_columns(5).striped(true).show(ui, |ui| {
                    for hname in ["issues.h.issue", "issues.h.date", "issues.h.purpose", "issues.h.sheets", ""] {
                        ui.label(RichText::new(t0(hname)).small().strong());
                    }
                    ui.end_row();
                    for i in &issues {
                        let id = val_str(i.get("id"));
                        let code = val_str(i.get("code"));
                        ui.label(RichText::new(&code).small());
                        ui.label(RichText::new(val_str(i.get("date"))).small());
                        let purpose = val_str(i.get("purpose"));
                        ui.label(RichText::new(t0(&format!("issues.purpose.{purpose}"))).small());
                        let sheets_n = i.get("sheets").and_then(Value::as_f64).unwrap_or(0.0);
                        let first = i.get("first").and_then(Value::as_f64).unwrap_or(0.0);
                        let revised = i.get("revised").and_then(Value::as_f64).unwrap_or(0.0);
                        let unchanged = i.get("unchanged").and_then(Value::as_f64).unwrap_or(0.0);
                        let mut txt = t(
                            "issues.issue.sheets",
                            &[
                                ("n", Fill::N(sheets_n)),
                                ("first", Fill::N(first)),
                                ("revised", Fill::N(revised)),
                                ("unchanged", Fill::N(unchanged)),
                            ],
                        );
                        let name = val_str(i.get("name"));
                        let by = val_str(i.get("by"));
                        if !name.is_empty() || !by.is_empty() {
                            txt = format!("{} ({})", txt, [name, by].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "));
                        }
                        ui.label(RichText::new(txt).small());
                        ui.horizontal(|ui| {
                            if ui.add(crate::shell::Btn::new(t0("issues.btn.changes"))).clicked() {
                                act.push(IssueAct::Changes(id.clone()));
                            }
                            if ui.add(crate::shell::Btn::new(t0("issues.btn.remove"))).clicked() {
                                act.push(IssueAct::RemoveIssue(id.clone()));
                            }
                        });
                        ui.end_row();
                    }
                });
            });
        }
        if let Some(res) = self.issues.changes.clone() {
            let issue = issues.iter().find(|i| val_str(i.get("id")) == self.issues.changes_of).cloned();
            if let Some(issue) = issue {
                crate::shell::h3(
                    ui,
                    tok,
                    &t(
                        "issues.changes.title",
                        &[("code", Fill::S(val_str(issue.get("code")))), ("date", Fill::S(val_str(issue.get("date"))))],
                    ),
                );
                if let Some(e) = res.get("elements").filter(|e| e.is_object()) {
                    let n = |k: &str| e.get(k).and_then(Value::as_array).map(Vec::len).unwrap_or(0) as f64;
                    ui.label(
                        RichText::new(t(
                            "issues.changes.els",
                            &[
                                ("added", Fill::N(n("added"))),
                                ("removed", Fill::N(n("removed"))),
                                ("changed", Fill::N(n("changed"))),
                                ("same", Fill::N(0.0)),
                            ],
                        ))
                        .small(),
                    );
                } else {
                    ui.label(RichText::new(t0("issues.changes.noprints")).small().color(tok.text_dim));
                }
                for s in res.get("sheets").and_then(Value::as_array).cloned().unwrap_or_default() {
                    let sid = val_str(s.get("id"));
                    let state = val_str(s.get("state"));
                    let why = s
                        .get("why")
                        .and_then(Value::as_array)
                        .map(|a| a.iter().map(|w| t0(&format!("issues.why.{}", val_str(Some(w))))).collect::<Vec<_>>().join(", "))
                        .unwrap_or_default();
                    let label = format!(
                        "{} {} — {}{}",
                        val_str(s.get("number")),
                        val_str(s.get("title")),
                        t0(&format!("issues.state.{state}")),
                        if why.is_empty() { String::new() } else { format!(" ({why})") }
                    );
                    ui.horizontal_wrapped(|ui| {
                        if ui.add(crate::shell::Btn::new(label)).clicked() {
                            act.push(IssueAct::OpenSheet(sid.clone()));
                        }
                    });
                }
                if ui.add(crate::shell::Btn::new(t0("issues.btn.close"))).clicked() {
                    self.issues.changes = None;
                    self.issues.changes_of.clear();
                }
            }
        }
        // Records table
        crate::shell::h3(ui, tok, &t0("issues.h.records.title"));
        if records.is_empty() {
            ui.label(RichText::new(t0("issues.norecords")).small().color(tok.text_dim));
        } else {
            egui::ScrollArea::horizontal().id_salt("mc-issue-records").show(ui, |ui| {
                egui::Grid::new("mc-records-table").num_columns(4).striped(true).show(ui, |ui| {
                    for hname in ["issues.h.ref", "issues.h.kind", "issues.h.status", ""] {
                        ui.label(RichText::new(t0(hname)).small().strong());
                    }
                    ui.end_row();
                    for r in &records {
                        let id = val_str(r.get("id"));
                        let kind = val_str(r.get("kind"));
                        let status = val_str(r.get("status"));
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(val_str(r.get("ref"))).small());
                            ui.label(RichText::new(val_str(r.get("title"))).small());
                            if let Some(target) = r.get("target").and_then(Value::as_str).filter(|x| !x.is_empty()) {
                                if ui.add(crate::shell::Btn::new(t0("issues.r.show"))).clicked() {
                                    act.push(IssueAct::ShowRecord(target.to_string()));
                                }
                            }
                        });
                        ui.label(RichText::new(t0(&format!("issues.kind.{kind}"))).small());
                        ui.label(RichText::new(t0(&format!("issues.status.{status}"))).small());
                        ui.horizontal(|ui| {
                            if own_ids.contains(&id) {
                                if ui.add(crate::shell::Btn::new(t0("issues.btn.edit"))).clicked() {
                                    act.push(IssueAct::EditRecord(id.clone()));
                                }
                                if ui.add(crate::shell::Btn::new(t0("issues.btn.remove"))).clicked() {
                                    act.push(IssueAct::RemoveRecord(id.clone()));
                                }
                            } else {
                                ui.label(RichText::new(t0("issues.r.fromapp")).small().color(tok.text_dim));
                            }
                        });
                        ui.end_row();
                    }
                });
            });
        }
        // Changelog
        crate::shell::h3(ui, tok, &t0("issues.h.changelog"));
        if issues.is_empty() {
            ui.label(RichText::new(t0("issues.log.none")).small().color(tok.text_dim));
        } else {
            let head = table.get("head").and_then(Value::as_array).cloned().unwrap_or_default();
            let rows = table.get("rows").and_then(Value::as_array).cloned().unwrap_or_default();
            egui::ScrollArea::horizontal().id_salt("mc-issue-log").show(ui, |ui| {
                egui::Grid::new("mc-log-table").num_columns(head.len().max(1)).striped(true).show(ui, |ui| {
                    for c in &head {
                        ui.label(RichText::new(val_str(Some(c))).small().strong());
                    }
                    ui.end_row();
                    for row in &rows {
                        for c in row.as_array().cloned().unwrap_or_default() {
                            ui.label(RichText::new(val_str(Some(&c))).small());
                        }
                        ui.end_row();
                    }
                });
            });
            ui.label(RichText::new(t0("issues.log.help")).small().color(tok.text_dim));
            if ui.add(crate::shell::Btn::new(t0("issues.btn.csv"))).clicked() {
                act.push(IssueAct::Csv);
            }
        }
        for a in act {
            let _ = match a {
                IssueAct::OpenIssue => {
                    self.issue_open_form();
                    Ok(())
                }
                IssueAct::OpenRecord => {
                    self.issue_open_record_form();
                    Ok(())
                }
                IssueAct::Mark => self.issues_mark_selected(),
                IssueAct::Export => {
                    self.issue_export();
                    Ok(())
                }
                IssueAct::Csv => {
                    self.issue_csv();
                    Ok(())
                }
                IssueAct::Import => {
                    self.want_pick = Some("issues-import");
                    Ok(())
                }
                IssueAct::SubmitIssue => self.issue_submit(),
                IssueAct::SaveRecord => self.issue_record_submit(),
                IssueAct::Changes(id) => {
                    self.issue_changes(&id);
                    Ok(())
                }
                IssueAct::RemoveIssue(id) => {
                    self.issue_remove(&id);
                    Ok(())
                }
                IssueAct::EditRecord(id) => self.issue_open_record_edit(&id),
                IssueAct::RemoveRecord(id) => {
                    self.issue_record_remove(&id);
                    Ok(())
                }
                IssueAct::OpenSheet(id) => {
                    self.issue_open_sheet(&id);
                    Ok(())
                }
                IssueAct::ShowRecord(t) => {
                    self.issue_open_record(&t);
                    Ok(())
                }
            };
        }
    }

    /// `markup.issues` actions (see the module documentation).
    pub fn issues_command(&mut self, name: &str) -> Result<(), String> {
        let (k, arg) = name.split_once(':').unwrap_or((name, ""));
        match k {
            "" | "open" => {
                self.issues.force_open = true;
                Ok(())
            }
            // `issue:{JSON}` records the issue; the colon would otherwise match the plain `issue` arm (which opens the form)
            "issue" if !arg.is_empty() => {
                let spec: Value = serde_json::from_str(arg).map_err(|e| format!("markup.issues: issue: {e}"))?;
                self.issue_record(&spec)
            }
            "issue" => {
                self.issue_open_form();
                Ok(())
            }
            "issue-cancel" => {
                self.issues.form = false;
                Ok(())
            }
            "changes-close" => {
                self.issues.changes = None;
                self.issues.changes_of.clear();
                Ok(())
            }
            "record" => {
                self.issue_open_record_form();
                Ok(())
            }
            "record-cancel" => {
                self.issues.rec_form = false;
                self.issues.rec_edit.clear();
                self.issues.rec_pick.clear();
                Ok(())
            }
            "record-save" => {
                let v: Value = serde_json::from_str(arg).map_err(|e| format!("markup.issues: record-save: {e}"))?;
                self.issue_record_save_json(&v)
            }
            "record-remove" => {
                self.issue_record_remove(arg);
                Ok(())
            }
            "issue-remove" => {
                self.issue_remove(arg);
                Ok(())
            }
            "mark" => self.issues_mark_selected(),
            "export" => {
                self.issue_export();
                Ok(())
            }
            "csv" => {
                self.issue_csv();
                Ok(())
            }
            "import-json" => {
                self.issue_import_json(arg);
                Ok(())
            }
            "fix" => {
                // no-op placeholder for unknown action below
                Err(format!("markup.issues: unknown action {k}"))
            }
            _ => {
                if let Some(v) = name.strip_prefix("issue:") {
                    let spec: Value = serde_json::from_str(v).map_err(|e| format!("markup.issues: issue: {e}"))?;
                    self.issue_record(&spec)
                } else if let Some(id) = name.strip_prefix("changes:") {
                    self.issue_changes(id);
                    Ok(())
                } else if let Some(id) = name.strip_prefix("record:") {
                    self.issue_open_record_edit(id)
                } else {
                    Err(format!(
                        "markup.issues: unknown action {k} (open, issue, issue:{{json}}, issue-cancel, changes:ID, changes-close, record, record:ID, record-cancel, record-save:{{json}}, record-remove:ID, issue-remove:ID, mark, export, csv, import-json:TEXT)"
                    ))
                }
            }
        }
    }
}

enum IssueAct {
    OpenIssue,
    OpenRecord,
    Mark,
    Export,
    Import,
    Csv,
    SubmitIssue,
    SaveRecord,
    Changes(String),
    RemoveIssue(String),
    EditRecord(String),
    RemoveRecord(String),
    OpenSheet(String),
    ShowRecord(String),
}

/// Run `markup.issues` (see the module documentation).
pub fn run(p: &mut PdfView, name: &str) -> Result<(), String> {
    p.issues_command(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_blank() -> PdfView {
        let blank = cc_io_markup::pages::blank_pdf(Some(&json!({ "paper": "letter", "grid": "square", "pages": 2 })), "", 0.0);
        PdfView::open("a.pdf", &blank).unwrap()
    }

    #[test]
    fn an_issue_records_its_sheets_and_changes_since() {
        let mut v = open_blank();
        assert_eq!(v.issue_sheets().len(), 2);
        let ids: Vec<String> = v.issue_sheets().iter().filter_map(|s| s.get("id").and_then(Value::as_str).map(str::to_string)).collect();
        run(&mut v, &format!("issue:{}", json!({ "code": "A", "purpose": "information", "name": "First", "date": "2026-12-01", "by": "A", "note": "n", "sheetIds": ids }))).unwrap();
        let h = v.issue_hist();
        let issues = h.get("issues").and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].get("code").and_then(Value::as_str), Some("A"));
        assert_eq!(issues[0].get("sheets").and_then(Value::as_array).map(Vec::len), Some(2));
        // the same revision code is refused with the panel's words
        v.issue_record(&json!({ "code": "A", "sheetIds": ids })).unwrap();
        assert!(v.issues.err);
        assert_eq!(v.issues.msg, t("issues.err.code", &[("code", Fill::S("A".into()))]));
        // no change yet: two sheets the same
        v.issue_changes("i1");
        let _ = v.issues.changes.clone();
        let issue_id = issues[0].get("id").and_then(Value::as_str).unwrap_or("").to_string();
        v.issue_changes(&issue_id);
        let res = v.issues.changes.clone().unwrap();
        assert_eq!(res.get("counts").and_then(|c| c.get("same")).and_then(Value::as_f64), Some(2.0));
        // mark a markup: the sheet's print changes, so changes since says one changed
        v.tools.set_tool(&mut v.store, "f1:0", "rect");
        v.gesture_down([100.0, 100.0], [100.0, 100.0], false, false);
        v.tools.mv(&v.store, [200.0, 160.0], [200.0, 160.0], false);
        v.gesture_up([200.0, 160.0], [200.0, 160.0], false);
        v.issue_changes(&issue_id);
        let res = v.issues.changes.clone().unwrap();
        assert_eq!(res.get("counts").and_then(|c| c.get("changed")).and_then(Value::as_f64), Some(1.0));
        // record the selected markups against the latest issue
        v.issues_mark_selected().unwrap();
        let h = v.issue_hist();
        assert_eq!(h.get("records").and_then(Value::as_array).map(Vec::len), Some(1));
        assert_eq!(v.issues.err, false);
        assert!(v.issues.msg.starts_with("1 markups recorded against issue A") || v.issues.msg.contains("recorded against issue A"));
        // remove the issue: its record stays
        v.issue_remove(&issue_id);
        let h = v.issue_hist();
        assert!(h.get("issues").and_then(Value::as_array).is_some_and(Vec::is_empty));
        assert_eq!(h.get("records").and_then(Value::as_array).map(Vec::len), Some(1));
        // export puts the JSON in the outbox
        v.issue_export();
        assert!(v.outbox.iter().any(|(n, b)| n.ends_with(".issues.json") && String::from_utf8_lossy(b).contains("cadcraft-issues")));
    }

    #[test]
    fn records_add_edit_remove_and_the_changelog_export() {
        let mut v = open_blank();
        let ids: Vec<String> = v.issue_sheets().iter().filter_map(|s| s.get("id").and_then(Value::as_str).map(str::to_string)).collect();
        v.issue_record(&json!({ "code": "A", "purpose": "construction", "name": "First", "date": "2026-12-01", "sheetIds": ids })).unwrap();
        v.issue_open_record_form();
        assert_eq!(v.issues.rec_ref, "SI-001");
        assert_eq!(v.issues.rec_kind, "instruction");
        v.issues.rec_title = "Fix it".into();
        v.issues.rec_by = "B".into();
        v.issues.rec_sheets = "A-101".into();
        v.issues.rec_note = "n".into();
        v.issue_record_submit().unwrap();
        let h = v.issue_hist();
        let recs = h.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].get("title").and_then(Value::as_str), Some("Fix it"));
        let rid = recs[0].get("id").and_then(Value::as_str).unwrap_or("").to_string();
        // edit keeps the id and ref
        v.issue_open_record_edit(&rid).unwrap();
        v.issues.rec_status = "closed".into();
        v.issue_record_submit().unwrap();
        let h = v.issue_hist();
        let recs = h.get("records").and_then(Value::as_array).cloned().unwrap_or_default();
        assert_eq!(recs[0].get("status").and_then(Value::as_str), Some("closed"));
        assert_eq!(recs[0].get("id").and_then(Value::as_str), Some(rid.as_str()));
        // empty title is refused with the panel's message
        v.issue_open_record_form();
        v.issue_record_submit().unwrap();
        assert!(v.issues.err);
        assert_eq!(v.issues.msg, t0("issues.err.title"));
        // the changelog CSV has the three blocks and a BOM
        v.issue_csv();
        let csv = v.outbox.iter().find(|(n, _)| n.ends_with("-changelog.csv")).map(|(_, b)| b.clone()).unwrap_or_default();
        assert_eq!(csv.get(..3), Some(&[0xEF, 0xBB, 0xBF][..]));
        assert!(String::from_utf8_lossy(&csv).contains("Issues") || String::from_utf8_lossy(&csv).contains("Issue"));
        // import merges a history
        let other = json!({"format":"cadcraft-issues","version":1,"issues":[{"id":"i2","code":"B","purpose":"tender","name":"Second","date":"2026-12-10","sheets":[{"id":"s1","number":"A-101","title":"Plan","rev":"B","hash":"h","state":"first"}]}],"records":[]});
        v.issue_import_json(&other.to_string());
        assert!(!v.issues.err);
        assert!(v.issue_hist().get("issues").and_then(Value::as_array).map(Vec::len).unwrap_or(0) >= 2);
        // a bad file is refused with the format message
        v.issue_import_json("not json");
        assert!(v.issues.err);
        assert_eq!(v.issues.msg, t0("issues.err.import.json"));
        v.issue_record_remove(&rid);
        assert!(v.issue_hist().get("records").and_then(Value::as_array).is_some_and(Vec::is_empty));
    }
}
