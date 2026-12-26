//! MarkupCraft's Tasks tab (tasks-ui.js, 0.8 EG.64) and the task commands: a markup that is a task has a title, an
//! assignee (a person, or an assistant reached through the assistant tools), a due day and a link to the drawing area
//! or model element it is about. It closes by itself when the thing it links to really changes.
//!
//! The model and the store operations are `cc_markup::tasks` (tasks.js); the `.markups.json` file that rides with the
//! drawing is `cc_markup::sidecar` (sidecar.js). This file is the panel and the commands (`tasks_set`, `tasks_check`,
//! `tasks_list`, `markup.sidecar`), the same actions the JS `agents.js` tools and `tasks-ui.js` run.

use cc_markup::i18n::{Fill, t, t0};
use cc_markup::model::{Markup, StoreError};
use cc_markup::tasks::{
    CheckOpts, FilterOpts, TASK_STATES, adopt_baselines, check_tasks, clean_link, clear_task, close_changed, filter_tasks, is_overdue,
    region_snapshot, set_task, task_csv_row, task_of, task_row, today,
};
use egui::RichText;
use serde_json::{Map, Value, json};

use crate::pdfview::PdfView;
use crate::theme::Tokens;

/// `skey(v)`: the catalog's state key ("In progress" → "in_progress").
fn skey(v: &str) -> String {
    v.to_lowercase().replace(' ', "_")
}

fn truthy(v: Option<&Value>) -> bool {
    cc_markup::js::truthy(v)
}

/// The store's error text as the JS throws it (`Error.message`, without the `TypeError: ` prefix).
fn store_err(e: StoreError) -> String {
    match e {
        StoreError::Type(s) => s,
        StoreError::Duplicate => "duplicate markup id".to_string(),
    }
}

fn day_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| matches!(i, 4 | 7) || c.is_ascii_digit())
        && b.get(4) == Some(&b'-')
        && b.get(7) == Some(&b'-')
}

/// The creation dialog's fields while open (tasks-ui.js `taskDialog`).
#[derive(Debug, Clone)]
pub struct TaskDialog {
    /// the markups the dialog makes tasks (the editable selection when it opened)
    pub ids: Vec<String>,
    pub title: String,
    /// "person" | "assistant"
    pub kind: String,
    pub name: String,
    pub due: String,
    /// "region" | "element" | "none"
    pub link: String,
    pub app: String,
    pub element: String,
    pub error: String,
}

/// The Tasks tab's state: the filters, the open dialog, and the project's auto-close setting (localStorage in the JS).
#[derive(Debug, Clone, Default)]
pub struct TasksState {
    /// the state filter: "" | "open" | "Open" | "In progress" | "Done"
    pub f_state: String,
    /// the who filter: "" | "person" | "assistant" | "overdue"
    pub f_who: String,
    pub dlg: Option<TaskDialog>,
    /// the auto-close toggle (`markupcraft.autoclose:<set>`, off by default)
    pub auto_close: bool,
    auto_loaded: bool,
    /// the window's shared store (localStorage in the JS); None = this window keeps it in memory
    pub store: Option<crate::SharedStore>,
}

/// One row of the tasks list, its words already made.
struct TaskRowView {
    id: String,
    title: String,
    meta: String,
    closed: Option<String>,
    state: String,
    state_label: String,
}

enum Act {
    Make,
    Check,
    Auto(bool),
    SaveSidecar,
    OpenSidecar,
    ExportCsv,
    Jump(String),
    SetState(String, String),
    Remove(String),
}

impl PdfView {
    /// `autoCloseOn()`: the project's setting (key `markupcraft.autoclose:<setName>`), read once.
    pub fn tasks_load_auto(&mut self) {
        if self.tasks.auto_loaded {
            return;
        }
        self.tasks.auto_loaded = true;
        let store = self.tasks.store.clone();
        if let Some(store) = store {
            let key = format!("markupcraft.autoclose:{}", self.set_name());
            self.tasks.auto_close = store.get(&key).is_some_and(|v| v == "true");
        }
    }

    fn tasks_write_auto(&mut self, on: bool) {
        self.tasks.auto_close = on;
        let store = self.tasks.store.clone();
        if let Some(store) = store {
            let key = format!("markupcraft.autoclose:{}", self.set_name());
            let _ = store.set(&key, if on { "true" } else { "false" });
        }
    }

    /// The auto-close checkbox: stores the project setting and says so on the status line.
    pub fn tasks_set_auto(&mut self, on: bool) {
        self.tasks_write_auto(on);
        let project = self.set_name();
        self.tools.message = t(if on { "tasks.auto.on" } else { "tasks.auto.off" }, &[("project", Fill::S(project))]);
    }

    /// The filter object `filterTasks` takes (tasks-ui.js renderTasks).
    fn task_filters(&self, state: &str, who: &str) -> FilterOpts {
        FilterOpts {
            state: if TASK_STATES.contains(&state) { state.to_string() } else { String::new() },
            assignee: if who == "person" || who == "assistant" { who.to_string() } else { String::new() },
            overdue: who == "overdue",
            open: state == "open",
            sheet: String::new(),
            linked: None,
        }
    }

    /// `shortDate(due + 'T12:00:00')`: "Dec 20, 2026" in the language now, or "" when it does not read.
    fn task_date(&self, due: &str) -> String {
        let t = cc_markup::js::parse_date_in(&format!("{due}T12:00:00"), self.zone);
        if t.is_nan() { String::new() } else { cc_markup::js::short_date(self.zone.local_ms(t)) }
    }

    fn task_row_view(&self, m: &Markup, day: &str) -> TaskRowView {
        let task = task_of(m).cloned().unwrap_or(Value::Null);
        let over = is_overdue(&task, day);
        let who = match task.get("assignee").filter(|a| truthy(Some(a))) {
            Some(a) => {
                let name = a.get("name").and_then(Value::as_str).unwrap_or("");
                if a.get("kind").and_then(Value::as_str) == Some("assistant") {
                    if name.is_empty() { t0("tasks.kind.assistant") } else { format!("{} · {name}", t0("tasks.kind.assistant")) }
                } else {
                    name.to_string()
                }
            }
            None => t0("tasks.unassigned"),
        };
        let mut meta: Vec<String> = Vec::new();
        let sheet = self.sheet_title(m.sheet());
        if !sheet.is_empty() {
            meta.push(sheet);
        }
        if !who.is_empty() {
            meta.push(who);
        }
        let due = task.get("due").and_then(Value::as_str).unwrap_or("");
        if !due.is_empty() {
            let date = self.task_date(due);
            meta.push(t(if over { "tasks.overdue_on" } else { "tasks.due_on" }, &[("date", Fill::S(date))]));
        }
        if let Some(l) = task.get("link").filter(|l| truthy(Some(l))) {
            if l.get("kind").and_then(Value::as_str) == Some("element") {
                let app = l.get("app").and_then(Value::as_str).unwrap_or("");
                let element = l.get("element").and_then(Value::as_str).unwrap_or("");
                let what = format!("{}{}", if app.is_empty() { String::new() } else { format!("{app} ") }, element);
                meta.push(t("tasks.link.element", &[("what", Fill::S(what))]));
            } else {
                let sh = l.get("sheet").and_then(Value::as_str).unwrap_or("");
                meta.push(t("tasks.link.region", &[("sheet", Fill::S(sh.to_string()))]));
            }
        }
        let title = {
            let x = task.get("title").and_then(Value::as_str).unwrap_or("");
            if !x.is_empty() {
                x.to_string()
            } else if !m.text.is_empty() {
                m.text.clone()
            } else {
                m.comment.clone()
            }
        };
        let closed = task.get("closed").filter(|c| truthy(Some(c))).map(|c| {
            let how = c.get("how").and_then(Value::as_str).unwrap_or("person");
            let summary = c.get("summary").and_then(Value::as_str).unwrap_or("");
            let mut line = t0(&format!("tasks.closed.{how}"));
            if !summary.is_empty() {
                line.push_str(": ");
                line.push_str(summary);
            }
            line
        });
        let state = task.get("state").and_then(Value::as_str).unwrap_or("Open").to_string();
        let state_label = t0(&format!("tasks.state.{}", skey(&state)));
        TaskRowView { id: m.id.clone(), title, meta: meta.join(", "), closed, state, state_label }
    }

    /// The filtered task rows in list order: by sheet, then by the markup's created time (`renderTasks`).
    fn task_rows(&self, f: &FilterOpts) -> Vec<TaskRowView> {
        let day = today(&self.store.env.now_iso());
        let title = |k: &str| self.sheet_title(k);
        let keys = self.sheet_keys();
        let all = self.store.all();
        let mut list = filter_tasks(&all, f, Some(&title), &day);
        cc_m3d::js::sort_by(&mut list, |a, b| {
            let oa = keys.iter().position(|k| k == a.sheet()).map_or(-1.0, |i| i as f64);
            let ob = keys.iter().position(|k| k == b.sheet()).map_or(-1.0, |i| i as f64);
            if oa != ob { oa - ob } else { cc_markup::collate::locale_compare(&a.created, &b.created) }
        });
        list.iter().map(|m| self.task_row_view(m, &day)).collect()
    }

    /// `regionLink(m)`: the sheet's lines inside the markup's box (grown 6 pt), the snapshot a task keeps to compare
    /// with a newer revision. None when the markup has no area on an open sheet.
    pub fn region_link(&mut self, m: &Markup) -> Option<Value> {
        let (file, sheet) = match self.locate(m.sheet()) {
            Some((f, i)) => {
                let info = f.info(&self.store, i);
                let label = if !info.sheet_no.is_empty() { info.sheet_no.clone() } else { info.title.clone() };
                (f.name.clone(), label)
            }
            None => return None,
        };
        let b = cc_markup::geom::bounds_of(m, &self.env_of(m))?;
        let segs = self.segs_of(m.sheet()).ok()?;
        let snap = region_snapshot(&segs, b, 6.0);
        let raw = if !m.text.is_empty() {
            m.text.clone()
        } else if !m.comment.is_empty() {
            m.comment.clone()
        } else {
            cc_markup::model::type_name(&m.kind)
        };
        Some(json!({
            "kind": "region",
            "file": file,
            "sheet": sheet,
            "label": cc_markup::js::slice16(&raw, 120),
            "rect": snap.get("rect").cloned().unwrap_or(Value::Null),
            "segs": snap.get("segs").cloned().unwrap_or(Value::Null),
            "at": self.store.env.now_iso(),
        }))
    }

    /// The sheet a task's link compares with: another open file's sheet with the same sheet label, the last one
    /// opened; else the last sheet of another file at the same page position (`regionNow`).
    fn region_now_key(&self, task: &Value, m: &Markup) -> Option<String> {
        let link = task.get("link")?;
        let (own_id, own_idx) = match self.locate(m.sheet()) {
            Some((f, i)) => (f.id.clone(), i),
            None => (String::new(), usize::MAX),
        };
        let link_sheet = link.get("sheet").and_then(Value::as_str).unwrap_or("");
        let link_file = link.get("file").and_then(Value::as_str).unwrap_or("");
        let sheets = self.sheet_list();
        let label_of = |s: &crate::markupedit::Sheet<'_>| {
            if !s.info.sheet_no.is_empty() { s.info.sheet_no.clone() } else { s.info.title.clone() }
        };
        let cand = sheets
            .iter()
            .filter(|s| s.file.id != own_id && label_of(s) == link_sheet && s.file.name != link_file)
            .map(|s| s.key.clone())
            .last();
        if cand.is_some() {
            return cand;
        }
        sheets.iter().rev().find(|s| s.file.id != own_id && s.file.name != link_file && s.index == own_idx).map(|s| s.key.clone())
    }

    fn segs_json(segs: &[[f64; 4]]) -> Value {
        Value::Array(segs.iter().map(|s| json!([s[0], s[1], s[2], s[3]])).collect())
    }

    /// `checkAllTasks` against the newer sheets: every open region task whose drawing changed closes. Element links
    /// are checked by the assistant's report (`tasks_check`); Check now leaves them open and lists them missing.
    fn check_tasks_region(&mut self) -> (Vec<String>, Vec<String>, Vec<Value>) {
        self.tick();
        for k in self.sheet_keys() {
            let _ = self.segs_of(&k);
        }
        let (results, missing) = {
            let p: &PdfView = self;
            let mut current = |t: &Value, m: &Markup| -> Option<Value> {
                let link = t.get("link")?;
                if link.get("kind").and_then(Value::as_str) == Some("region") {
                    let segs = p.region_now_key(t, m).and_then(|key| p.cmp.segs.get(&key).cloned());
                    Some(match segs {
                        Some(segs) => json!({ "segs": Self::segs_json(&segs) }),
                        None => Value::Null,
                    })
                } else {
                    None
                }
            };
            check_tasks(&self.store, &mut current, None, &CheckOpts::default())
        };
        let keep: Vec<Value> = results.iter().filter(|r| !r.get("baseline").is_some_and(|x| truthy(Some(x)))).cloned().collect();
        let closed = close_changed(&mut self.store, &keep, "MarkupCraft");
        (closed, missing, results)
    }

    /// Check now: compare open tasks with the newer revision open, close those whose drawing changed.
    pub fn check_now(&mut self) {
        let (closed, missing, _) = self.check_tasks_region();
        self.tools.message = if !closed.is_empty() {
            t("tasks.checked.closed", &[("n", Fill::N(closed.len() as f64))])
        } else if !missing.is_empty() {
            t("tasks.checked.missing", &[("n", Fill::N(missing.len() as f64))])
        } else {
            t0("tasks.checked.none")
        };
    }

    /// `files-ui.js` openHostFiles: with auto-close on, opening a newer revision checks every linked task.
    pub fn maybe_auto_close(&mut self) {
        if !self.tasks.auto_close || self.files().len() <= 1 {
            return;
        }
        let (closed, _, _) = self.check_tasks_region();
        if !closed.is_empty() {
            self.tools.message = t("tasks.auto.closed", &[("n", Fill::N(closed.len() as f64))]);
        }
    }

    /// `task-make`: open the creation dialog for the selection's editable markups.
    pub fn task_dialog_open(&mut self) {
        let ids: Vec<String> =
            self.tools.sel.iter().filter_map(|id| self.store.get(id)).filter(|m| !m.locked).map(|m| m.id.clone()).collect();
        if ids.is_empty() {
            self.tools.message = t0("tasks.pick");
            return;
        }
        let title = self.store.get(&ids[0]).map_or_else(String::new, |m| {
            let raw = if !m.text.is_empty() { m.text.clone() } else { m.comment.clone() };
            cc_markup::js::slice16(&raw, 200)
        });
        self.tasks.dlg = Some(TaskDialog {
            ids,
            title,
            kind: "person".to_string(),
            name: String::new(),
            due: String::new(),
            link: "region".to_string(),
            app: String::new(),
            element: String::new(),
            error: String::new(),
        });
    }

    /// The dialog's save: one task per picked markup, one undo step each (`taskDialog`'s ok).
    pub fn task_dialog_save(&mut self, d: &TaskDialog) -> Result<(), String> {
        if cc_markup::js::trim(&d.title).is_empty() && d.kind == "person" && cc_markup::js::trim(&d.name).is_empty() {
            return Err(t0("tasks.need"));
        }
        self.tick();
        let author = self.tools.author.clone();
        let mut n = 0usize;
        for id in &d.ids {
            let Some(m) = self.store.get(id).cloned() else { continue };
            let mut patch = Map::new();
            patch.insert("title".into(), Value::String(d.title.clone()));
            patch.insert("assignee".into(), json!({ "kind": d.kind, "name": d.name }));
            patch.insert("due".into(), Value::String(d.due.clone()));
            match d.link.as_str() {
                "region" => {
                    let link = self.region_link(&m).ok_or_else(|| t0("tasks.nolink"))?;
                    patch.insert("link".into(), link);
                }
                "element" => {
                    if cc_markup::js::trim(&d.element).is_empty() {
                        return Err(t0("tasks.link.need_id"));
                    }
                    patch.insert(
                        "link".into(),
                        json!({ "kind": "element", "app": d.app, "element": d.element, "label": d.element, "state": {} }),
                    );
                }
                _ => {}
            }
            set_task(&mut self.store, id, &Value::Object(patch), &author, None).map_err(store_err)?;
            n += 1;
        }
        self.tools.message = t("tasks.made", &[("n", Fill::N(n as f64))]);
        Ok(())
    }

    /// `tasks-csv`: every task as the CSV (header row + `taskCsvRow`).
    pub fn tasks_export_csv(&mut self) {
        self.tick();
        let day = today(&self.store.env.now_iso());
        let title = |k: &str| self.sheet_title(k);
        let all = self.store.all();
        let list = filter_tasks(&all, &FilterOpts::default(), Some(&title), &day);
        if list.is_empty() {
            self.tools.message = t0("tasks.empty");
            return;
        }
        let cols = ["id", "sheet", "title", "assignee", "assigneeKind", "due", "state", "overdue", "link", "closedBy", "closedAt"];
        let mut rows: Vec<Vec<cc_markup::csv::Cell>> = vec![cols.iter().map(|c| cc_markup::csv::Cell::S((*c).to_string())).collect()];
        for m in list {
            let r = task_csv_row(m, Some(&title), &day);
            rows.push(
                cols.iter()
                    .map(|c| {
                        let s = match r.get(*c) {
                            Some(Value::String(x)) => x.clone(),
                            Some(Value::Null) | None => String::new(),
                            Some(x) => cc_markup::js::to_js_string(x),
                        };
                        cc_markup::csv::Cell::S(s)
                    })
                    .collect(),
            );
        }
        let file = format!("{}.csv", t0("tasks.file"));
        self.outbox.push((file, cc_markup::csv::to_csv(&rows).into_bytes()));
    }

    /// `exportSidecar`: `<name>.markups.json` to the host's save, or the status words when there are no tasks.
    pub fn sidecar_save(&mut self) {
        self.tick();
        let all = self.store.all();
        let pdf = self.files().first().map(|f| f.name.clone()).unwrap_or_default();
        let obj = cc_markup::sidecar::build_sidecar(&all, &pdf, self.tasks.auto_close, &self.store.env.now_iso());
        let n = obj.get("tasks").and_then(Value::as_array).map_or(0, Vec::len);
        if n == 0 {
            self.tools.message = t0("tasks.file.none");
            return;
        }
        let text = cc_markup::sidecar::sidecar_text(&obj);
        let file = format!("{}.markups.json", self.set_name());
        self.outbox.push((file, text.into_bytes()));
        self.tools.message = t("tasks.file.saved", &[("n", Fill::N(n as f64))]);
    }

    /// `openSidecar`: read a `.markups.json` (never trusted), apply it to the markups it names, remember its
    /// auto-close setting. A file that is refused says why in the status line.
    pub fn sidecar_open(&mut self, _name: &str, bytes: &[u8]) -> Result<(), String> {
        self.tick();
        let text = String::from_utf8_lossy(bytes).into_owned();
        let mut env = self.store.env.clone();
        let r = cc_markup::sidecar::read_sidecar(&text, &mut env);
        self.store.env = env;
        if !r.get("ok").is_some_and(|x| *x == Value::Bool(true)) {
            let why = r.get("why").and_then(Value::as_str).unwrap_or("json");
            self.tools.message = t0(&format!("tasks.file.bad.{why}"));
            return Ok(());
        }
        let sc = r.get("sidecar").cloned().unwrap_or(Value::Null);
        let res = cc_markup::sidecar::apply_sidecar(&mut self.store, &sc, &self.tools.author);
        if sc.get("autoClose") == Some(&Value::Bool(true)) {
            self.tasks_write_auto(true);
        }
        let count = |k: &str| res.get(k).and_then(Value::as_array).map_or(0usize, Vec::len);
        let n = count("added").saturating_add(count("updated"));
        let kept = count("kept");
        let orphans = count("orphans");
        self.tools.message =
            t("tasks.file.opened", &[("n", Fill::N(n as f64)), ("kept", Fill::N(kept as f64)), ("orphans", Fill::N(orphans as f64))]);
        Ok(())
    }

    /// The assistant's who line (`agents.js` `who(ctx)`) with the assistant's default client name.
    fn assistant_who(&self) -> String {
        let author = self.tools.author.clone();
        if author.is_empty() { "Assistant (assistant)".to_string() } else { format!("Assistant (assistant for {author})") }
    }

    /// `tasks_set` (agents.js `task_set`): make a markup a task or change its task from a JSON patch.
    pub fn tasks_set_command(&mut self, name: &str) -> Result<(), String> {
        let v: Value = serde_json::from_str(name).map_err(|e| format!("tasks_set: name = a JSON task patch: {e}"))?;
        let o = v.as_object().ok_or("tasks_set: name = a JSON object with id")?;
        let id = o.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("tasks_set: id is required")?;
        let Some(m) = self.store.get(id).cloned() else {
            return Err(format!("There is no markup {id} (markups_list shows them)."));
        };
        self.tick();
        let mut patch = Map::new();
        if let Some(t) = o.get("title") {
            patch.insert("title".into(), t.clone());
        }
        let kind_given = o.get("assignee").is_some() || o.get("assigneeKind").is_some_and(|x| truthy(Some(x)));
        if kind_given {
            let cur = task_of(&m).and_then(|t| t.get("assignee")).and_then(Value::as_object);
            let kind = o
                .get("assigneeKind")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .or_else(|| cur.and_then(|a| a.get("kind")).and_then(Value::as_str).filter(|s| !s.is_empty()))
                .unwrap_or("person");
            let name = match o.get("assignee") {
                Some(Value::Null) | None => cur.and_then(|a| a.get("name")).and_then(Value::as_str).unwrap_or("").to_string(),
                Some(Value::String(s)) => s.clone(),
                Some(x) => cc_markup::js::to_js_string(x),
            };
            patch.insert("assignee".into(), json!({ "kind": kind, "name": name }));
        }
        if let Some(due) = o.get("due") {
            let s = due.as_str().unwrap_or("");
            if !s.is_empty() && !day_ok(s) {
                return Err("due is a day like 2026-11-30.".to_string());
            }
            patch.insert("due".into(), due.clone());
        }
        if let Some(state) = o.get("state").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            if !TASK_STATES.contains(&state) {
                return Err(format!("tasks_set: state = {} ({state})", TASK_STATES.join(", ")));
            }
            patch.insert("state".into(), Value::String(state.to_string()));
        }
        match o.get("link").and_then(Value::as_str).unwrap_or("") {
            "none" => {
                patch.insert("link".into(), Value::Null);
            }
            "region" => {
                let link = self
                    .region_link(&m)
                    .ok_or("This markup has no area to watch (give it a rectangle or points, on a sheet that is open).")?;
                patch.insert("link".into(), link);
            }
            "element" => {
                let element =
                    o.get("element").and_then(Value::as_str).filter(|s| !s.is_empty()).ok_or("link element needs element (its id).")?;
                let l = json!({
                    "kind": "element",
                    "app": o.get("elementApp").cloned().unwrap_or(Value::Null),
                    "file": o.get("elementFile").cloned().unwrap_or(Value::Null),
                    "element": element,
                    "state": o.get("elementState").cloned().unwrap_or_else(|| json!({})),
                    "tol": o.get("tolerance").cloned().unwrap_or(Value::Null),
                    "label": element,
                });
                patch.insert("link".into(), clean_link(Some(&l), &self.store.env.now_iso()));
            }
            _ => {}
        }
        let has_task = task_of(&m).is_some();
        let has = |k: &str| patch.get(k).is_some_and(|x| truthy(Some(x)));
        if !has_task && !has("title") && !has("assignee") && !has("link") {
            return Err("A task needs a title, an assignee or a link.".to_string());
        }
        if !has_task && !has("title") {
            let raw = if !m.text.is_empty() { m.text.clone() } else { m.comment.clone() };
            patch.insert("title".into(), Value::String(cc_markup::js::slice16(&raw, 200)));
        }
        let who = self.assistant_who();
        set_task(&mut self.store, id, &Value::Object(patch), &who, Some("Assistant: task")).map_err(store_err)?;
        let row = {
            let mm = self.store.get(id).cloned().unwrap_or_else(|| m.clone());
            let title = |k: &str| self.sheet_title(k);
            let day = today(&self.store.env.now_iso());
            task_row(&mm, Some(&title), &day)
        };
        self.note = cc_markup::json::stringify(&json!({ "id": id, "task": row, "undo": "Assistant: task" }));
        Ok(())
    }

    /// `tasks_list` (agents.js `tasks_list`): the matching task rows as `{total, offset, tasks}`, in the trace note.
    pub fn tasks_list_command(&mut self, name: &str) -> Result<(), String> {
        let v: Value = if cc_markup::js::trim(name).is_empty() {
            json!({})
        } else {
            serde_json::from_str(name).map_err(|e| format!("tasks_list: name = JSON filter options: {e}"))?
        };
        let o = v.as_object().ok_or("tasks_list: name = a JSON object of filters")?;
        let offset = usize::try_from(o.get("offset").and_then(Value::as_u64).unwrap_or(0)).unwrap_or(0);
        let limit = usize::try_from(o.get("limit").and_then(Value::as_u64).unwrap_or(100)).unwrap_or(100).clamp(1, 500);
        let f = FilterOpts {
            state: o.get("state").and_then(Value::as_str).unwrap_or("").to_string(),
            assignee: o.get("assignee").and_then(Value::as_str).unwrap_or("").to_string(),
            overdue: o.get("overdue").is_some_and(|x| truthy(Some(x))),
            sheet: o.get("sheet").and_then(Value::as_str).unwrap_or("").to_string(),
            open: o.get("open").is_some_and(|x| truthy(Some(x))),
            linked: None,
        };
        let day = today(&self.store.env.now_iso());
        let title = |k: &str| self.sheet_title(k);
        let all = self.store.all();
        let hits = filter_tasks(&all, &f, Some(&title), &day);
        let total = hits.len();
        let rows: Vec<Value> = hits.iter().skip(offset).take(limit).map(|m| task_row(m, Some(&title), &day)).collect();
        self.note = cc_markup::json::stringify(&json!({ "total": total, "offset": offset, "tasks": rows }));
        Ok(())
    }

    /// `tasks_check` (agents.js `tasks_check`): check open tasks against the reported element states and the newer
    /// sheets; the first element state becomes the baseline, what changed closes. The result object is the trace note.
    pub fn tasks_check_command(&mut self, name: &str) -> Result<(), String> {
        let v: Value = if cc_markup::js::trim(name).is_empty() {
            json!({})
        } else {
            serde_json::from_str(name).map_err(|e| format!("tasks_check: name = JSON options: {e}"))?
        };
        let o = v.as_object().ok_or("tasks_check: name = a JSON object")?;
        let mut reported: Vec<(String, Value)> = Vec::new();
        if let Some(elements) = o.get("elements") {
            let arr = elements.as_array().ok_or("tasks_check: elements = a list of element reports")?;
            for e in arr.iter().take(200) {
                let eo = e.as_object().ok_or("tasks_check: each element report is an object")?;
                let Some(el) = eo.get("element") else { continue };
                let key = match el {
                    Value::String(s) => s.clone(),
                    x => cc_markup::js::to_js_string(x),
                };
                reported.push((key, e.clone()));
            }
        }
        let ids: Option<Vec<String>> = match o.get("ids") {
            None | Some(Value::Null) => None,
            Some(Value::Array(a)) => Some(a.iter().take(200).filter_map(Value::as_str).map(str::to_string).collect()),
            Some(_) => return Err("tasks_check: ids = a list of markup ids".to_string()),
        };
        let tol = match o.get("tolerance") {
            None | Some(Value::Null) => None,
            Some(x) => {
                let f = x
                    .as_f64()
                    .filter(|f| f.is_finite() && (0.0..=100.0).contains(f))
                    .ok_or("tasks_check: tolerance = a number from 0 to 100")?;
                if f > 0.0 { Some(f) } else { None }
            }
        };
        self.tick();
        for k in self.sheet_keys() {
            let _ = self.segs_of(&k);
        }
        let (results, missing) = {
            let p: &PdfView = self;
            let mut current = |t: &Value, m: &Markup| -> Option<Value> {
                let link = t.get("link")?;
                if link.get("kind").and_then(Value::as_str) == Some("element") {
                    let element = link.get("element").and_then(Value::as_str).unwrap_or("");
                    let e = reported.iter().rev().find(|(k, _)| k == element).map(|(_, e)| e)?;
                    if e.get("gone").is_some_and(|x| truthy(Some(x))) {
                        return Some(Value::Null);
                    }
                    return Some(e.get("state").filter(|x| truthy(Some(x))).cloned().unwrap_or_else(|| json!({})));
                }
                let segs = p.region_now_key(t, m).and_then(|key| p.cmp.segs.get(&key).cloned());
                Some(match segs {
                    Some(segs) => json!({ "segs": Self::segs_json(&segs) }),
                    None => Value::Null,
                })
            };
            check_tasks(&self.store, &mut current, ids.as_deref(), &CheckOpts { tol, ..CheckOpts::default() })
        };
        let baselines = adopt_baselines(&mut self.store, &results);
        let who = self.assistant_who();
        let closed = close_changed(&mut self.store, &results, &who);
        let closed_rows: Vec<Value> = results
            .iter()
            .filter(|r| r.get("id").and_then(Value::as_str).is_some_and(|id| closed.iter().any(|c| c == id)))
            .map(|r| json!({ "id": r.get("id").cloned().unwrap_or(Value::Null), "summary": r.get("summary").cloned().unwrap_or(Value::Null) }))
            .collect();
        let unchanged: Vec<Value> = results
            .iter()
            .filter(|r| !truthy(r.get("changed")) && !truthy(r.get("baseline")))
            .filter_map(|r| r.get("id").cloned())
            .collect();
        let mut out = Map::new();
        out.insert("checked".into(), json!(results.len()));
        if !baselines.is_empty() {
            out.insert("baselines".into(), json!(baselines));
        }
        out.insert("closed".into(), Value::Array(closed_rows));
        out.insert("unchanged".into(), Value::Array(unchanged));
        out.insert("missing".into(), json!(missing));
        if !missing.is_empty() {
            out.insert(
                "notes".into(),
                json!(["Tasks in \"missing\" could not be checked: for an element link pass its state in elements; for a region link open the newer revision of the sheet."]),
            );
        }
        self.note = cc_markup::json::stringify(&Value::Object(out));
        Ok(())
    }

    /// The Tasks tab's panel: the files, Make selected a task, Check now, auto-close, filters, count and list.
    pub fn tasks_panel(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        let mut acts: Vec<Act> = Vec::new();
        let mut f_state = self.tasks.f_state.clone();
        let mut f_who = self.tasks.f_who.clone();
        let mut auto = self.tasks.auto_close;
        let f = self.task_filters(&f_state, &f_who);
        let rows = self.task_rows(&f);
        ui.vertical(|ui| {
            ui.label(RichText::new(t0("tasks.note")).small().color(tok.text_dim));
            ui.horizontal_wrapped(|ui| {
                if ui.add(crate::shell::Btn::new(t0("tasks.csv"))).on_hover_text(t0("tasks.csv")).clicked() {
                    acts.push(Act::ExportCsv);
                }
                if ui.add(crate::shell::Btn::new(t0("tasks.file.save"))).on_hover_text(t0("tasks.file.save.title")).clicked() {
                    acts.push(Act::SaveSidecar);
                }
                if ui.add(crate::shell::Btn::new(t0("tasks.file.open"))).on_hover_text(t0("tasks.file.open.title")).clicked() {
                    acts.push(Act::OpenSidecar);
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.add(crate::shell::Btn::new(t0("tasks.make"))).clicked() {
                    acts.push(Act::Make);
                }
                if ui.add(crate::shell::Btn::new(t0("tasks.check"))).on_hover_text(t0("tasks.check.title")).clicked() {
                    acts.push(Act::Check);
                }
            });
            let before = auto;
            ui.checkbox(&mut auto, t0("tasks.auto")).on_hover_text(t0("tasks.auto.title"));
            if auto != before {
                acts.push(Act::Auto(auto));
            }
            ui.separator();
            let state_label = |s: &str| -> String {
                match s {
                    "" => t0("tasks.f.any"),
                    "open" => t0("tasks.f.open"),
                    other => t0(&format!("tasks.state.{}", skey(other))),
                }
            };
            let l = ui.label(RichText::new(t0("tasks.f.state")).small());
            egui::ComboBox::from_id_salt("task-f-state")
                .selected_text(state_label(&f_state))
                .show_ui(ui, |ui| {
                    for v in ["", "open", "Open", "In progress", "Done"] {
                        if ui.selectable_label(f_state == v, state_label(v)).clicked() {
                            f_state = v.to_string();
                        }
                    }
                })
                .response
                .labelled_by(l.id);
            let who_label = |w: &str| -> String {
                match w {
                    "person" => t0("tasks.kind.person"),
                    "assistant" => t0("tasks.kind.assistant"),
                    "overdue" => t0("tasks.f.overdue"),
                    _ => t0("tasks.f.any"),
                }
            };
            let l = ui.label(RichText::new(t0("tasks.f.who")).small());
            egui::ComboBox::from_id_salt("task-f-who")
                .selected_text(who_label(&f_who))
                .show_ui(ui, |ui| {
                    for v in ["", "person", "assistant", "overdue"] {
                        if ui.selectable_label(f_who == v, who_label(v)).clicked() {
                            f_who = v.to_string();
                        }
                    }
                })
                .response
                .labelled_by(l.id);
            ui.label(RichText::new(t("tasks.count", &[("n", Fill::N(rows.len() as f64))])).small().color(tok.text_dim));
            ui.separator();
            if rows.is_empty() {
                ui.label(RichText::new(t0("tasks.empty")).color(tok.text_dim));
            }
            for row in &rows {
                if ui.selectable_label(false, RichText::new(&row.title).strong().family(crate::theme::bold_family())).clicked() {
                    acts.push(Act::Jump(row.id.clone()));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&row.meta).small().color(tok.text_dim));
                    ui.label(RichText::new(&row.state_label).small().color(tok.accent));
                });
                if let Some(c) = &row.closed {
                    ui.label(RichText::new(c).small().color(tok.text_dim));
                }
                ui.horizontal_wrapped(|ui| {
                    let mut pick: Option<String> = None;
                    egui::ComboBox::from_id_salt(format!("task-state-{}", row.id)).selected_text(&row.state_label).show_ui(ui, |ui| {
                        for s in TASK_STATES {
                            if ui.selectable_label(row.state == s, t0(&format!("tasks.state.{}", skey(s)))).clicked() {
                                pick = Some(s.to_string());
                            }
                        }
                    });
                    if let Some(s) = pick {
                        acts.push(Act::SetState(row.id.clone(), s));
                    }
                    if ui.add(crate::shell::Btn::new(t0("tasks.remove"))).clicked() {
                        acts.push(Act::Remove(row.id.clone()));
                    }
                });
                ui.separator();
            }
            ui.separator();
            self.notes_tools_sections(ui, tok);
        });
        self.tasks.f_state = f_state;
        self.tasks.f_who = f_who;
        for a in acts {
            match a {
                Act::Make => self.task_dialog_open(),
                Act::Check => self.check_now(),
                Act::Auto(on) => self.tasks_set_auto(on),
                Act::SaveSidecar => self.sidecar_save(),
                Act::OpenSidecar => self.want_pick = Some("sidecar-open"),
                Act::ExportCsv => self.tasks_export_csv(),
                Act::Jump(id) => {
                    let _ = self.jump_to(&id);
                }
                Act::SetState(id, s) => {
                    let who = self.tools.author.clone();
                    let patch = json!({ "state": s });
                    if let Err(e) = set_task(&mut self.store, &id, &patch, &who, None) {
                        self.tools.message = store_err(e);
                    }
                }
                Act::Remove(id) => {
                    clear_task(&mut self.store, &id);
                }
            }
        }
    }

    /// The task creation dialog (tasks-ui.js `taskDialog`), drawn over the sheet while open.
    pub fn tasks_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tasks.dlg.clone() else { return };
        let mut close = false;
        let mut save = false;
        crate::shell::Dialog::new(t0("tasks.make")).collapsible(false).resizable(false).show(ctx, |ui| {
            let l = ui.label(RichText::new(t0("tasks.title")).small());
            ui.add(crate::shell::field(&mut d.title)).labelled_by(l.id);
            let l = ui.label(RichText::new(t0("tasks.assignee.kind")).small());
            egui::ComboBox::from_id_salt("task-dlg-kind")
                .selected_text(if d.kind == "assistant" { t0("tasks.kind.assistant") } else { t0("tasks.kind.person") })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut d.kind, "person".to_string(), t0("tasks.kind.person"));
                    ui.selectable_value(&mut d.kind, "assistant".to_string(), t0("tasks.kind.assistant"));
                })
                .response
                .labelled_by(l.id);
            let l = ui.label(RichText::new(t0("tasks.assignee.name")).small());
            ui.add(crate::shell::field(&mut d.name)).labelled_by(l.id);
            let l = ui.label(RichText::new(t0("tasks.due")).small());
            ui.add(crate::shell::field(&mut d.due)).labelled_by(l.id);
            let l = ui.label(RichText::new(t0("tasks.link")).small());
            egui::ComboBox::from_id_salt("task-dlg-link")
                .selected_text(match d.link.as_str() {
                    "element" => t0("tasks.link.opt.element"),
                    "none" => t0("tasks.link.opt.none"),
                    _ => t0("tasks.link.opt.region"),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut d.link, "region".to_string(), t0("tasks.link.opt.region"));
                    ui.selectable_value(&mut d.link, "element".to_string(), t0("tasks.link.opt.element"));
                    ui.selectable_value(&mut d.link, "none".to_string(), t0("tasks.link.opt.none"));
                })
                .response
                .labelled_by(l.id);
            if d.link == "element" {
                let l = ui.label(RichText::new(t0("tasks.link.app")).small());
                ui.add(crate::shell::field(&mut d.app)).labelled_by(l.id);
                let l = ui.label(RichText::new(t0("tasks.link.id")).small());
                ui.add(crate::shell::field(&mut d.element)).labelled_by(l.id);
                ui.label(RichText::new(t0("tasks.link.element.note")).small().color(ui.visuals().weak_text_color()));
            }
            if !d.error.is_empty() {
                ui.colored_label(ui.visuals().error_fg_color, &d.error);
            }
            crate::shell::foot(ui, |ui| {
                close = ui.add(crate::shell::Btn::new(t0("dlg.cancel"))).clicked();
                save = ui.add(crate::shell::Btn::primary(t0("tasks.save"))).clicked();
            });
        });
        if save {
            match self.task_dialog_save(&d) {
                Ok(()) => close = true,
                Err(e) => d.error = e,
            }
        }
        if close {
            self.tasks.dlg = None;
        } else {
            self.tasks.dlg = Some(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdfview::PdfView;

    fn blank(pages: u32, grid: &str) -> Vec<u8> {
        cc_io_markup::pages::blank_pdf(Some(&json!({ "paper": "letter", "grid": grid, "pages": pages })), "", 0.0)
    }

    fn rect(v: &mut PdfView, a: [f64; 2], b: [f64; 2]) {
        let key = v.sheet_key();
        v.tools.set_tool(&mut v.store, &key, "rect");
        v.gesture_down(a, v.screen_of(a), false, false);
        v.tools.mv(&v.store, b, v.screen_of(b), false);
        v.gesture_up(b, v.screen_of(b), false);
    }

    fn fresh() -> (PdfView, String) {
        let mut v = PdfView::open("a.pdf", &blank(1, "none")).unwrap();
        v.set_zoom(1.0);
        v.clock = Some(1_791_806_400_000.0);
        rect(&mut v, [100.0, 100.0], [200.0, 160.0]);
        let id = v.tools.sel[0].clone();
        (v, id)
    }

    #[test]
    fn task_commands_set_list_filter_and_close() {
        let (mut v, id) = fresh();
        v.tasks_set_command(
            &json!({ "id": id, "title": "Fix wall", "assignee": "Sam", "assigneeKind": "person", "due": "2026-12-20" }).to_string(),
        )
        .unwrap();
        let m = v.store.get(&id).unwrap();
        let task = task_of(m).unwrap();
        assert_eq!(task["title"], json!("Fix wall"));
        assert_eq!(task["assignee"], json!({ "kind": "person", "name": "Sam" }));
        assert_eq!(task["due"], json!("2026-12-20"));
        assert_eq!(task["state"], json!("Open"));
        // the row and the filter
        let note: Value = serde_json::from_str(&{
            v.tasks_list_command(r#"{"assignee":"sam"}"#).unwrap();
            v.note.clone()
        })
        .unwrap();
        assert_eq!(note["total"], json!(1));
        assert_eq!(note["tasks"][0]["id"], json!(id));
        assert_eq!(note["tasks"][0]["sheet"], json!(v.sheet_title("f1:0")));
        v.tasks_list_command(r#"{"assignee":"assistant"}"#).unwrap();
        let note: Value = serde_json::from_str(&v.note).unwrap();
        assert_eq!(note["total"], json!(0));
        // a bad due day
        assert!(v.tasks_set_command(&json!({ "id": id, "due": "12/20/2026" }).to_string()).is_err());
        // Done completes the markup with the status reply; Open again reopens it
        v.tasks_set_command(&json!({ "id": id, "state": "Done" }).to_string()).unwrap();
        let m = v.store.get(&id).unwrap();
        assert_eq!(task_of(m).unwrap()["state"], json!("Done"));
        assert_eq!(m.status, "Completed");
        assert!(m.replies.iter().any(|r| r.status == "Completed"));
        v.tasks_set_command(&json!({ "id": id, "state": "Open" }).to_string()).unwrap();
        let m = v.store.get(&id).unwrap();
        assert_eq!(task_of(m).unwrap()["state"], json!("Open"));
        assert_eq!(m.status, "Open");
        // a task needs a title, an assignee or a link
        let (mut v2, id2) = fresh();
        assert!(v2.tasks_set_command(&json!({ "id": id2, "title": "" }).to_string()).is_err());
        assert!(v2.tasks_set_command(&json!({ "id": "nope", "title": "x" }).to_string()).is_err());
    }

    #[test]
    fn tasks_check_reports_elements_and_closes_what_changed() {
        let (mut v, id) = fresh();
        v.tasks_set_command(
            &json!({ "id": id, "title": "Wall", "link": "element", "element": "e1", "elementApp": "cad",
                "elementState": { "Width": 5 } })
            .to_string(),
        )
        .unwrap();
        // the same state: checked, unchanged, still open
        v.tasks_check_command(r#"{"elements":[{"element":"e1","state":{"Width":5}}]}"#).unwrap();
        let note: Value = serde_json::from_str(&v.note).unwrap();
        assert_eq!(note["checked"], json!(1));
        assert_eq!(note["unchanged"], json!([id]));
        assert_eq!(note["closed"], json!([]));
        assert_eq!(task_of(v.store.get(&id).unwrap()).unwrap()["state"], json!("Open"));
        // changed: closed, Completed, a note in the thread, one undo step
        v.tasks_check_command(r#"{"elements":[{"element":"e1","state":{"Width":7}}]}"#).unwrap();
        let note: Value = serde_json::from_str(&v.note).unwrap();
        assert_eq!(note["closed"][0]["id"], json!(id));
        let m = v.store.get(&id).unwrap();
        assert_eq!(task_of(m).unwrap()["state"], json!("Done"));
        assert_eq!(m.status, "Completed");
        assert!(m.replies.iter().any(|r| r.text.starts_with("Closed because the linked element changed.")));
        // no report: missing, left open
        let (mut v2, id2) = fresh();
        v2.tasks_set_command(
            &json!({ "id": id2, "title": "Wall", "link": "element", "element": "e1", "elementState": { "Width": 5 } }).to_string(),
        )
        .unwrap();
        v2.tasks_check_command("{}").unwrap();
        let note: Value = serde_json::from_str(&v2.note).unwrap();
        assert_eq!(note["missing"], json!([id2]));
        assert_eq!(task_of(v2.store.get(&id2).unwrap()).unwrap()["state"], json!("Open"));
    }

    #[test]
    fn the_first_element_report_is_the_baseline() {
        let (mut v, id) = fresh();
        v.tasks_set_command(&json!({ "id": id, "title": "Wall", "link": "element", "element": "e1" }).to_string()).unwrap();
        v.tasks_check_command(r#"{"elements":[{"element":"e1","state":{"Width":5}}]}"#).unwrap();
        let note: Value = serde_json::from_str(&v.note).unwrap();
        assert_eq!(note["baselines"], json!([id]));
        assert_eq!(note["closed"], json!([]));
        assert_eq!(task_of(v.store.get(&id).unwrap()).unwrap()["link"]["state"], json!({ "Width": 5 }));
        // the same state is unchanged; a changed one closes
        v.tasks_check_command(r#"{"elements":[{"element":"e1","state":{"Width":5}}]}"#).unwrap();
        assert_eq!(task_of(v.store.get(&id).unwrap()).unwrap()["state"], json!("Open"));
        v.tasks_check_command(r#"{"elements":[{"element":"e1","state":{"Width":6}}]}"#).unwrap();
        assert_eq!(task_of(v.store.get(&id).unwrap()).unwrap()["state"], json!("Done"));
    }

    #[test]
    fn check_now_compares_the_newer_sheet_and_auto_close_closes() {
        let (mut v, id) = fresh();
        v.tasks_set_command(&json!({ "id": id, "title": "Fix wall", "link": "region" }).to_string()).unwrap();
        // no newer revision open: nothing closed, the task is missing
        v.check_now();
        assert_eq!(v.tools.message, t("tasks.checked.missing", &[("n", Fill::N(1.0))]));
        assert_eq!(task_of(v.store.get(&id).unwrap()).unwrap()["state"], json!("Open"));
        // a second file with the same sheet, a square grid: the marked area changed
        v.add_file("b.pdf", &blank(1, "square")).unwrap();
        v.tasks.auto_close = true;
        v.maybe_auto_close();
        assert_eq!(task_of(v.store.get(&id).unwrap()).unwrap()["state"], json!("Done"));
        assert_eq!(v.tools.message, t("tasks.auto.closed", &[("n", Fill::N(1.0))]));
    }

    #[test]
    fn the_sidecar_file_and_the_task_csv() {
        let (mut v, id) = fresh();
        v.tasks_set_command(&json!({ "id": id, "title": "Fix wall", "assignee": "Sam", "due": "2026-12-20" }).to_string()).unwrap();
        v.sidecar_save();
        assert_eq!(v.outbox.len(), 1);
        assert_eq!(v.outbox[0].0, "a.markups.json");
        let text = String::from_utf8(v.outbox[0].1.clone()).unwrap();
        assert!(text.contains("\"format\": \"markupcraft-markups\""));
        assert!(text.contains("\"autoClose\": false"));
        // the task comes off, the file puts it back on the same markup id
        assert!(clear_task(&mut v.store, &id));
        assert!(task_of(v.store.get(&id).unwrap()).is_none());
        v.sidecar_open("a.markups.json", text.as_bytes()).unwrap();
        assert_eq!(task_of(v.store.get(&id).unwrap()).unwrap()["title"], json!("Fix wall"));
        assert_eq!(v.tools.message, t("tasks.file.opened", &[("n", Fill::N(1.0)), ("kept", Fill::N(0.0)), ("orphans", Fill::N(0.0))]));
        // a refused file says why
        v.sidecar_open("x.json", b"{").unwrap();
        assert_eq!(v.tools.message, t0("tasks.file.bad.json"));
        // CSV: the header row and the task's row
        v.outbox.clear();
        v.tasks_export_csv();
        assert_eq!(v.outbox[0].0, "Tasks.csv");
        let csv = String::from_utf8(v.outbox[0].1.clone()).unwrap();
        assert!(csv.starts_with('\u{feff}'));
        let lines: Vec<&str> = csv.trim_start_matches('\u{feff}').lines().collect();
        assert_eq!(lines[0], "id,sheet,title,assignee,assigneeKind,due,state,overdue,link,closedBy,closedAt");
        assert!(lines[1].contains(",Fix wall,Sam,person,2026-12-20,Open,"), "{}", lines[1]);
    }

    #[test]
    fn the_dialog_makes_tasks_for_the_selection() {
        let (mut v, id) = fresh();
        v.tools.sel = vec![id.clone()];
        v.task_dialog_open();
        let mut d = v.tasks.dlg.clone().unwrap();
        assert_eq!(d.title, "");
        assert_eq!(d.link, "region");
        // a person needs a name or a title
        assert_eq!(v.task_dialog_save(&d).unwrap_err(), t0("tasks.need"));
        d.title = "Fix wall".into();
        d.kind = "person".into();
        d.name = "Sam".into();
        d.due = "2026-12-20".into();
        d.link = "none".into();
        v.task_dialog_save(&d).unwrap();
        let m = v.store.get(&id).unwrap();
        assert_eq!(task_of(m).unwrap()["title"], json!("Fix wall"));
        assert_eq!(task_of(m).unwrap()["link"], Value::Null);
        assert_eq!(v.tools.message, t("tasks.made", &[("n", Fill::N(1.0))]));
        // an element link needs its id
        v.tools.sel = vec![id.clone()];
        v.task_dialog_open();
        let mut d = v.tasks.dlg.clone().unwrap();
        d.title = "Watch".into();
        d.link = "element".into();
        assert_eq!(v.task_dialog_save(&d).unwrap_err(), t0("tasks.link.need_id"));
        d.element = "e1".into();
        d.app = "cad".into();
        v.task_dialog_save(&d).unwrap();
        assert_eq!(task_of(v.store.get(&id).unwrap()).unwrap()["link"]["element"], json!("e1"));
    }
}
