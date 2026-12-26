//! MarkupCraft's Field tab (field-ui.js, 0.7 LC.7): RFIs, submittals and daily logs on the sheets. Records are made,
//! listed, filtered, edited, answered and merged here; pins are drawn on the sheet and a click on a pin selects its
//! record. The file model is `cc_markup::records` (records.js); the PDF Info entry is read and written by pdfview.rs.
//! The panel and the `markup.record` commands call the same methods.

use cc_markup::i18n::{Fill, t, t0};
use cc_markup::records::{
    RECORD_TYPES, Record, SheetRef, clean_record, clean_record_reply, filter_records, is_done, is_overdue, make_record, merge_records,
    record_no, record_rows, record_status_name, record_type_name, statuses_of,
};
use egui::RichText;
use serde_json::{Map, Value, json};

use crate::pdfview::PdfView;
use crate::theme::Tokens;

/// What the next click on the sheet places: a new record of a type, or the pin of an existing record moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placing {
    New(String),
    Move(String),
}

/// The Field tab's state: the open record, the filters and the placing mode.
#[derive(Debug, Clone, Default)]
pub struct FieldState {
    /// the open record's id ('' = none)
    pub selected: String,
    pub placing: Option<Placing>,
    pub f_type: String,
    pub f_status: String,
    pub f_due: String,
    /// '' = all sheets, "current" = the open sheet
    pub f_sheet: String,
    pub f_q: String,
    pub f_mine: bool,
    /// the record type waiting for the author prompt (`askAuthor`)
    pub pending_author: Option<String>,
    /// the reply text waiting for the author prompt
    pub pending_reply: Option<String>,
    /// `root.classList.contains('is-touch')`: a finger is in use, so the pins are drawn and hit larger
    pub touch: bool,
}

enum Act {
    New(&'static str),
    Pick,
    Select(String),
    Goto(String),
    Edit(&'static str, Value),
    Crew(String),
    Status(String),
    Reply(String),
    Remove,
    Arm(Placing),
    CancelPlace,
    Attach(String),
    Unattach(String),
    ExportCsv,
    ExportBcf,
    PickAttach,
}

fn rec_edit_label() -> String {
    t0("rec.undo.edit")
}

impl PdfView {
    /// `nowIso().slice(0, 10)`.
    fn field_today(&self) -> String {
        cc_markup::js::slice16(&self.store.env.now_iso(), 10)
    }

    /// The filter object `filterRecords` takes.
    pub fn field_filters(&self) -> Value {
        let mut m = Map::new();
        m.insert("type".into(), Value::String(self.field.f_type.clone()));
        m.insert("status".into(), Value::String(self.field.f_status.clone()));
        m.insert("due".into(), Value::String(self.field.f_due.clone()));
        m.insert("q".into(), Value::String(self.field.f_q.clone()));
        m.insert("sheet".into(), Value::String(if self.field.f_sheet == "current" { self.sheet_key() } else { String::new() }));
        m.insert("mine".into(), Value::Bool(self.field.f_mine));
        Value::Object(m)
    }

    /// The records the list shows, in order (`shown()`).
    pub fn field_shown(&self) -> Vec<Record> {
        let all: Vec<Record> = self.store.records.values().cloned().collect();
        filter_records(&all, &self.field_filters(), &self.tools.author.clone(), &self.field_today())
    }

    /// The open record.
    fn field_current(&self) -> Option<Record> {
        self.store.records.get(&self.field.selected).cloned()
    }

    fn field_sheet_ref(&self, r: &Record) -> SheetRef {
        match self.locate(&r.sheet) {
            Some((f, i)) => {
                let page = i.saturating_add(1);
                SheetRef { title: f.title(&self.store, i), file: f.name.clone(), page: Some(page as f64) }
            }
            None => SheetRef::default(),
        }
    }

    /// `edit(label, patch)`: one undo step that sets `modified` to now and cleans the record as records.js does.
    pub fn record_edit(&mut self, label: &str, patch: Map<String, Value>) {
        let Some(cur) = self.field_current() else { return };
        if !cur.removed.is_empty() {
            return;
        }
        self.tick();
        let now = self.store.env.now_iso();
        let mut v = cur.to_value();
        if let Some(o) = v.as_object_mut() {
            for (k, val) in patch {
                o.insert(k, val);
            }
            o.insert("modified".into(), Value::String(now));
        }
        let mut env = self.store.env.clone();
        let Some(next) = clean_record(&v, &mut env) else { return };
        self.store.env = env;
        let _ = self.store.change(label, |tx| {
            tx.set_record(next);
            Ok(())
        });
    }

    /// `setStatus`: the status and its thread note, one undo step.
    pub fn field_status(&mut self, s: &str) {
        let Some(cur) = self.field_current() else { return };
        if cur.removed.len() > 0 || cur.status == s {
            return;
        }
        self.tick();
        let author = self.tools.author.clone();
        let name = record_status_name(&cur.typ, s);
        let text = if author.is_empty() {
            t("reply.status", &[("status", Fill::S(name))])
        } else {
            t("reply.status.by", &[("status", Fill::S(name)), ("author", Fill::S(author.clone()))])
        };
        let mut env = self.store.env.clone();
        let note = clean_record_reply(
            &json!({ "kind": "status", "status": s, "author": author, "date": env.now_iso(), "text": text }),
            &cur.typ,
            &mut env,
        );
        self.store.env = env;
        let Some(note) = note else { return };
        let mut replies: Vec<Value> = cur.replies.iter().map(|r| r.to_value()).collect();
        replies.push(note.to_value());
        let mut patch = Map::new();
        patch.insert("status".into(), Value::String(s.to_string()));
        patch.insert("replies".into(), Value::Array(replies));
        self.record_edit(&t0("rec.undo.status"), patch);
    }

    /// `reply(text)`: a comment on the open record's thread.
    pub fn field_reply(&mut self, text: &str) {
        let Some(cur) = self.field_current() else { return };
        let text = cc_markup::js::trim(text).to_string();
        if cur.removed.len() > 0 || text.is_empty() {
            return;
        }
        self.tick();
        let author = self.tools.author.clone();
        let mut env = self.store.env.clone();
        let c =
            clean_record_reply(&json!({ "kind": "comment", "text": text, "author": author, "date": env.now_iso() }), &cur.typ, &mut env);
        self.store.env = env;
        let Some(c) = c else { return };
        let mut replies: Vec<Value> = cur.replies.iter().map(|r| r.to_value()).collect();
        replies.push(c.to_value());
        let mut patch = Map::new();
        patch.insert("replies".into(), Value::Array(replies));
        self.record_edit(&t0("rec.undo.reply"), patch);
        self.reply_drafts.remove(&format!("rec:{}", cur.id));
    }

    fn field_make(&mut self, fields: &Value) -> Option<Record> {
        self.tick();
        let existing: Vec<Value> = self.store.records.values().map(Record::to_value).collect();
        let mut env = self.store.env.clone();
        let rec = make_record(fields, &existing, &mut env)?;
        self.store.env = env;
        let _ = self.store.change(&t0("rec.undo.add"), |tx| {
            tx.set_record(rec.clone());
            Ok(())
        });
        Some(rec)
    }

    /// `startNew(type)`: a daily log is made at once; an RFI or a submittal waits for the click that places its pin.
    /// `askAuthor()` before starting a new record when no author is set; then `field_new`.
    pub fn field_new_offering_author(&mut self, typ: &str) {
        if self.tools.author.trim().is_empty() {
            self.field.pending_author = Some(typ.to_string());
            self.ask_author_prompt();
            return;
        }
        self.field_new(typ);
    }

    /// `askAuthor()` before a reply when no author is set; then `field_reply`.
    pub fn field_reply_offering_author(&mut self, text: &str) {
        if self.tools.author.trim().is_empty() {
            self.field.pending_reply = Some(text.to_string());
            self.ask_author_prompt();
            return;
        }
        self.field_reply(text);
    }

    fn ask_author_prompt(&mut self) {
        self.fdlg = Some(crate::markupfind::FDialog::AuthorPrompt {
            title: t0("dlg.author.title"),
            text: t0("dlg.author.text"),
            label: t0("dlg.author.name"),
            value: String::new(),
            error: String::new(),
        });
    }

    pub fn field_new(&mut self, typ: &str) {
        let Some(key) = self.cur.page_keys.get(self.page).cloned() else { return };
        if typ == "log" {
            let fields = json!({ "type": "log", "sheet": key, "author": self.tools.author, "title": "", "status": "Draft" });
            if let Some(r) = self.field_make(&fields) {
                self.field.selected = r.id.clone();
                self.tools.message = t("rec.added", &[("no", Fill::S(record_no(&r)))]);
            }
        } else {
            self.field.placing = Some(Placing::New(typ.to_string()));
            self.tools.message = t("rec.place.new", &[("type", Fill::S(record_type_name(typ)))]);
        }
        self.tab = "field";
    }

    /// `place(p)`: the Place tool's click on the sheet (PDF user space).
    pub fn field_place(&mut self, p: [f64; 2]) {
        let was = self.field.placing.take();
        self.tools.tool = "select".to_string();
        let Some(was) = was else { return };
        let key = self.sheet_key();
        match was {
            Placing::Move(id) => {
                self.field.selected = id.clone();
                let mut patch = Map::new();
                patch.insert("at".into(), json!([p[0], p[1]]));
                patch.insert("sheet".into(), Value::String(key));
                self.record_edit(&t0("rec.undo.move"), patch);
                self.tools.message = t0("rec.moved");
            }
            Placing::New(typ) => {
                let fields = json!({ "type": typ, "sheet": key, "at": [p[0], p[1]], "author": self.tools.author,
                                     "status": statuses_of(&typ).first().copied().unwrap_or("Open") });
                if let Some(r) = self.field_make(&fields) {
                    self.field.selected = r.id.clone();
                    self.tools.message = t("rec.added", &[("no", Fill::S(record_no(&r)))]);
                }
            }
        }
        self.tab = "field";
    }

    /// `cancelPlace()`.
    pub fn field_cancel_place(&mut self) {
        if self.field.placing.take().is_some() {
            self.tools.tool = "select".to_string();
        }
    }

    /// `removeSelected()`: the record stays as a mark with `removed` set.
    pub fn field_remove(&mut self) {
        let Some(cur) = self.field_current() else { return };
        if cur.removed.len() > 0 {
            return;
        }
        self.tick();
        let mut patch = Map::new();
        patch.insert("removed".into(), Value::String(self.store.env.now_iso()));
        self.record_edit(&t0("rec.undo.remove"), patch);
        self.field.selected.clear();
    }

    /// `removeSelected()`'s confirmation before removing the open record.
    pub fn field_remove_ask(&mut self) {
        let Some(r) = self.field_current() else { return };
        self.fdlg = Some(crate::markupfind::FDialog::RecordRemove { title: t("rec.remove.title", &[("no", Fill::S(record_no(&r)))]) });
    }

    /// The attachment file picker (`rec.attach.pick`): append a chosen file's name to the open record.
    pub fn field_attach_file(&mut self, name: &str) {
        let name = cc_markup::js::trim(name).to_string();
        let Some(cur) = self.field_current() else { return };
        if name.is_empty() {
            return;
        }
        let mut names = cur.attachments.clone();
        names.push(name);
        let mut p = Map::new();
        p.insert("attachments".into(), json!(names));
        self.record_edit(&rec_edit_label(), p);
    }

    /// `choose(id, {jump, force})`.
    pub fn field_select(&mut self, id: &str, jump: bool, force: bool) {
        let Some(r) = self.store.records.get(id).cloned() else { return };
        if !r.removed.is_empty() {
            return;
        }
        if force || self.field.selected != id {
            self.field.selected = id.to_string();
        } else {
            self.field.selected.clear();
        }
        if !self.field.selected.is_empty()
            && jump
            && let Some((fid, i)) = self.locate(&r.sheet).map(|(f, i)| (f.id.clone(), i))
        {
            if fid != self.cur.id || i != self.page {
                self.go_file(&fid, i);
            }
            if let Some(a) = r.at {
                self.zoom_to([a[0] - 140.0, a[1] - 140.0, a[0] + 140.0, a[1] + 140.0], 0.4);
            }
        }
        self.tab = "field";
    }

    /// The record whose pin is under screen point `s` (from the page's top-left), nearest first.
    pub fn field_pin_hit(&self, s: [f64; 2]) -> Option<String> {
        let key = self.sheet_key();
        // field-ui.js: pinSize() is 30 with a finger, 22 otherwise; the reach is size * 0.75 + (6 or 2)
        let size = if self.field.touch { 30.0 } else { 22.0 };
        let reach = size * 0.75 + if self.field.touch { 6.0 } else { 2.0 };
        let mut best: Option<(String, f64)> = None;
        for r in self.store.on_sheet_records(&key) {
            let Some([x, y]) = r.at else { continue };
            let pin = self.screen_of([x, y]);
            let d = (s[0] - pin[0]).hypot(s[1] - (pin[1] - size * 0.95));
            if d <= reach && best.as_ref().is_none_or(|(_, bd)| d < *bd) {
                best = Some((r.id.clone(), d));
            }
        }
        best.map(|(id, _)| id)
    }

    /// The records' pins on the open sheet (field-ui.js `paint`): a teardrop with the type's letter.
    pub fn draw_field_pins(&self, painter: &egui::Painter, origin: egui::Pos2) {
        let (Some(key), Some(info)) = (self.cur.page_keys.get(self.page), self.cur.pages.get(self.page)) else { return };
        let tr = info.transform;
        let z = self.zoom;
        let today = self.field_today();
        let size = if self.field.touch { 30.0f32 } else { 22.0f32 };
        let _ = key;
        let key = self.sheet_key();
        for r in self.store.on_sheet_records(&key) {
            let Some([x, y]) = r.at else { continue };
            let (vx, vy) = cc_io_takeoff::pdfread::to_viewport(&tr, x, y);
            let p = origin + egui::vec2((vx * z) as f32, (vy * z) as f32);
            let late = is_overdue(r, &today);
            let done = is_done(r);
            let color = if late {
                egui::Color32::from_rgb(0xd9, 0x20, 0x20)
            } else if done && r.typ != "log" {
                egui::Color32::from_rgb(0x2e, 0x8b, 0x3f)
            } else {
                egui::Color32::from_rgb(0x1f, 0x6f, 0xeb)
            };
            let c = egui::pos2(p.x, p.y - size * 0.95);
            let rad = size * 0.5;
            // the stem from the place up to the badge
            let left = egui::pos2(p.x - size * 0.2, p.y - size * 0.62);
            let right = egui::pos2(p.x + size * 0.2, p.y - size * 0.62);
            painter.add(egui::Shape::convex_polygon(vec![p, left, right], color, egui::Stroke::new(1.0, egui::Color32::WHITE)));
            painter.circle_filled(c, rad, color);
            painter.circle_stroke(c, rad, egui::Stroke::new(1.5, egui::Color32::WHITE));
            let letter = match r.typ.as_str() {
                "rfi" => "R",
                "submittal" => "S",
                "log" => "L",
                _ => "",
            };
            painter.text(c, egui::Align2::CENTER_CENTER, letter, egui::FontId::proportional(size * 0.5), egui::Color32::WHITE);
            if r.id == self.field.selected {
                painter.circle_stroke(c, size * 0.72, egui::Stroke::new(1.5, egui::Color32::BLACK));
            }
        }
    }

    /// `exportCsv()`: the listed records as a CSV file in the outbox.
    pub fn field_export_csv(&mut self) {
        let list = self.field_shown();
        if list.is_empty() {
            self.tools.message = t0("rec.export.none");
            return;
        }
        let today = self.field_today();
        let sheet_of = |r: &Record| self.field_sheet_ref(r);
        let rows = record_rows(&list, &sheet_of, &today);
        let cells: Vec<Vec<cc_markup::csv::Cell>> =
            rows.into_iter().map(|row| row.into_iter().map(cc_markup::csv::Cell::S).collect()).collect();
        let bytes = cc_markup::csv::to_csv(&cells).into_bytes();
        let file = format!("{}.csv", t("rec.file", &[("set", Fill::S(self.set_name()))]));
        self.outbox.push((file, bytes));
        self.tools.message = t("rec.exported", &[("n", Fill::N(list.len() as f64))]);
    }

    /// `exportBcf()` (field-ui.js, bcf.js recordTopicFiles): the listed records as BCF topics in the outbox.
    pub fn field_export_bcf(&mut self) {
        let list = self.field_shown();
        if list.is_empty() {
            self.tools.message = t0("rec.export.none");
            return;
        }
        let now = self.now();
        let topics: Vec<cc_markup::bcf::RecordTopic<'_>> = list
            .iter()
            .map(|r| {
                let (sheet_title, file_name, bbox, png) = match self.locate(&r.sheet) {
                    Some((f, i)) => {
                        let view = f.page_views.get(i).map_or([0.0, 0.0, 612.0, 792.0], |v| v.0);
                        let box_ = match r.at {
                            Some(at) => [at[0] - 120.0, at[1] - 120.0, at[0] + 120.0, at[1] + 120.0],
                            None => view,
                        };
                        let png = self.snapshot_page(&r.sheet, box_);
                        (f.title(&self.store, i), f.name.clone(), Some(box_), png)
                    }
                    None => (String::new(), String::new(), None, None),
                };
                cc_markup::bcf::RecordTopic { record: r, sheet_title, file_name, bbox, png }
            })
            .collect();
        let (bytes, count) = cc_markup::bcf::build_record_bcf(&topics, &self.set_name(), now, now, self.zone);
        let file = format!("{}.bcfzip", t("rec.file", &[("set", Fill::S(self.set_name()))]));
        self.outbox.push((file, bytes));
        self.tools.message = t("rec.bcf.done", &[("n", Fill::N(count as f64))]);
    }

    /// `merge(file)`: join the records of another copy of the set into this one, one undo step for what changed.
    pub fn field_merge_bytes(&mut self, name: &str, bytes: &[u8]) {
        let opts = cc_io_markup::read::OpenOpts { file_id: "merge".to_string(), name: name.to_string(), read_text: false };
        let mut env = self.store.env.clone();
        let rec = cc_io_markup::read::open_pdf(&mut env, bytes, &opts);
        let Ok(rec) = rec else {
            self.tools.message = t("rec.merge.failed", &[("error", Fill::S("not a PDF".to_string()))]);
            return;
        };
        if rec.records.is_empty() {
            self.tools.message = t("rec.merge.none", &[("file", Fill::S(name.to_string()))]);
            return;
        }
        let keys = self.cur.page_keys.clone();
        let incoming: Vec<Value> = rec
            .records
            .iter()
            .filter_map(|(r, page)| {
                let idx = if *page >= 0.0 { *page as usize } else { return None };
                let key = keys.get(idx)?;
                let mut r = r.clone();
                r.sheet = key.clone();
                Some(r.to_value())
            })
            .collect();
        if incoming.is_empty() {
            self.tools.message = t("rec.merge.none", &[("file", Fill::S(name.to_string()))]);
            return;
        }
        let local: Vec<Record> = self.store.records.values().filter(|r| keys.contains(&r.sheet)).cloned().collect();
        let m = merge_records(&local, &incoming, &mut env);
        self.store.env = env;
        let touched: Vec<Record> = m
            .records
            .iter()
            .filter(|r| m.added.contains(&r.id) || m.changed.contains(&r.id) || m.renumbered.iter().any(|x| x.id == r.id))
            .cloned()
            .collect();
        if !touched.is_empty() {
            let _ = self.store.change(&t0("rec.undo.merge"), |tx| {
                for r in touched.clone() {
                    tx.set_record(r);
                }
                Ok(())
            });
        }
        let (added, changed, renamed) = (m.added.len() as f64, m.changed.len() as f64, m.renumbered.len() as f64);
        self.tools.message = t(
            "rec.merge.done",
            &[
                ("added", Fill::N(added)),
                ("changed", Fill::N(changed)),
                ("renumbered", Fill::N(renamed)),
                ("file", Fill::S(name.to_string())),
            ],
        );
        let _ = &m.kept;
    }

    /// The Field tab's panel.
    pub fn field_panel(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        let mut acts: Vec<Act> = Vec::new();
        let mut f_type = self.field.f_type.clone();
        let mut f_status = self.field.f_status.clone();
        let mut f_due = self.field.f_due.clone();
        let mut f_sheet = self.field.f_sheet.clone();
        let mut f_q = self.field.f_q.clone();
        let mut f_mine = self.field.f_mine;
        let shown_now = self.field_shown();
        let all_live: Vec<Record> = self.store.live_records().into_iter().cloned().collect();
        let today = self.field_today();
        let selected = self.field_current();
        let placing = self.field.placing.clone();
        let all_keys: Vec<String> = {
            let mut s: Vec<String> = self.store.records.values().map(|r| r.status.clone()).collect();
            s.sort();
            s.dedup();
            s
        };
        let sheet_label =
            selected.as_ref().map(|r| self.locate(&r.sheet).map(|(f, i)| f.title(&self.store, i)).unwrap_or_else(|| t0("rec.sheet.gone")));
        // the list rows' words are made before the UI closure (it holds `self.edits` mutably)
        struct Row {
            id: String,
            title: String,
            meta: String,
            status: String,
            late: bool,
            open: bool,
        }
        let rows: Vec<Row> = shown_now
            .iter()
            .map(|r| {
                let s = self.field_sheet_ref(r);
                let mut meta: Vec<String> = Vec::new();
                if !s.title.is_empty() {
                    meta.push(s.title.clone());
                }
                if !r.assignee.is_empty() {
                    meta.push(t("punch.assigned", &[("name", Fill::S(r.assignee.clone()))]));
                }
                if !r.due.is_empty() {
                    meta.push(t("punch.due_on", &[("date", Fill::S(r.due.clone()))]));
                }
                if !r.replies.is_empty() {
                    meta.push(t("rec.replies", &[("n", Fill::N(r.replies.len() as f64))]));
                }
                Row {
                    id: r.id.clone(),
                    title: if r.title.is_empty() { record_no(r) } else { format!("{} {}", record_no(r), r.title) },
                    meta: meta.join(", "),
                    status: record_status_name(&r.typ, &r.status),
                    late: is_overdue(r, &today),
                    open: r.id == self.field.selected,
                }
            })
            .collect();
        let edits = &mut self.edits;
        let drafts = &mut self.reply_drafts;
        ui.vertical(|ui| {
            ui.label(RichText::new(t0("rec.note")).small().color(tok.text_dim));
            ui.horizontal_wrapped(|ui| {
                for (typ, key) in [("rfi", "rec.new.rfi"), ("submittal", "rec.new.submittal"), ("log", "rec.new.log")] {
                    if ui.add(crate::shell::Btn::new(t0(key))).clicked() {
                        acts.push(Act::New(typ));
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.add(crate::shell::Btn::new(t0("rec.csv"))).clicked() {
                    acts.push(Act::ExportCsv);
                }
                if ui.add(crate::shell::Btn::new(t0("rec.bcf"))).on_hover_text(t0("rec.bcf.title")).clicked() {
                    acts.push(Act::ExportBcf);
                }
                if ui.add(crate::shell::Btn::new(t0("rec.merge"))).on_hover_text(t0("rec.merge.title")).clicked() {
                    acts.push(Act::Pick);
                }
                if placing.is_some() && ui.add(crate::shell::Btn::new(t0("dlg.cancel"))).clicked() {
                    acts.push(Act::CancelPlace);
                }
            });
            if let Some(p) = &placing {
                let note = match p {
                    Placing::New(typ) => t("rec.place.new", &[("type", Fill::S(record_type_name(typ)))]),
                    Placing::Move(_) => t0("rec.place.move"),
                };
                ui.label(RichText::new(note).small().color(tok.accent));
            }
            // filters
            ui.separator();
            let type_shown = if f_type.is_empty() { t0("rec.filter.type.any") } else { record_type_name(&f_type) };
            let l = ui.label(RichText::new(t0("rec.filter.type.any")).small());
            egui::ComboBox::from_id_salt("rec-f-type").selected_text(type_shown).show_ui(ui, |ui| {
                if ui.selectable_label(f_type.is_empty(), t0("rec.filter.type.any")).clicked() {
                    f_type.clear();
                }
                for k in RECORD_TYPES {
                    if ui.selectable_label(f_type == k, record_type_name(k)).clicked() {
                        f_type = k.to_string();
                    }
                }
            });
            let _ = l;
            let status_shown = if f_status.is_empty() { t0("rec.filter.status.any") } else { f_status.clone() };
            egui::ComboBox::from_id_salt("rec-f-status").selected_text(status_shown).show_ui(ui, |ui| {
                if ui.selectable_label(f_status.is_empty(), t0("rec.filter.status.any")).clicked() {
                    f_status.clear();
                }
                let mut statuses: Vec<String> =
                    if f_type.is_empty() { all_keys.clone() } else { statuses_of(&f_type).iter().map(|s| (*s).to_string()).collect() };
                statuses.sort();
                statuses.dedup();
                for s in &statuses {
                    let typ = if f_type.is_empty() {
                        RECORD_TYPES.iter().find(|k| statuses_of(k).contains(&s.as_str())).copied().unwrap_or("rfi")
                    } else {
                        f_type.as_str()
                    };
                    if ui.selectable_label(f_status == *s, record_status_name(typ, s)).clicked() {
                        f_status = s.clone();
                    }
                }
            });
            let due_shown = t0(&format!("rec.filter.due.{}", if f_due.is_empty() { "any" } else { f_due.as_str() }));
            egui::ComboBox::from_id_salt("rec-f-due").selected_text(due_shown).show_ui(ui, |ui| {
                for k in ["", "overdue", "week", "set", "none"] {
                    let label = t0(&format!("rec.filter.due.{}", if k.is_empty() { "any" } else { k }));
                    if ui.selectable_label(f_due == k, label).clicked() {
                        f_due = k.to_string();
                    }
                }
            });
            let sheet_shown = if f_sheet == "current" { t0("rec.filter.sheet.current") } else { t0("rec.filter.sheet.all") };
            egui::ComboBox::from_id_salt("rec-f-sheet").selected_text(sheet_shown).show_ui(ui, |ui| {
                if ui.selectable_label(f_sheet.is_empty(), t0("rec.filter.sheet.all")).clicked() {
                    f_sheet.clear();
                }
                if ui.selectable_label(f_sheet == "current", t0("rec.filter.sheet.current")).clicked() {
                    f_sheet = "current".to_string();
                }
            });
            let l = ui.label(RichText::new(t0("rec.filter.search")).small());
            ui.add(crate::shell::field(&mut f_q)).labelled_by(l.id);
            ui.checkbox(&mut f_mine, t0("rec.filter.mine"));
            // count
            let late = all_live.iter().filter(|r| is_overdue(r, &today)).count();
            let count = if all_live.is_empty() {
                String::new()
            } else {
                t(
                    "rec.count",
                    &[("shown", Fill::N(shown_now.len() as f64)), ("n", Fill::N(all_live.len() as f64)), ("late", Fill::N(late as f64))],
                )
            };
            if !count.is_empty() {
                ui.label(RichText::new(count).small().color(tok.text_dim));
            }
            ui.separator();
            // the list
            if all_live.is_empty() {
                ui.label(RichText::new(t0("rec.empty")).color(tok.text_dim));
            } else if shown_now.is_empty() {
                ui.label(RichText::new(t0("rec.none")).color(tok.text_dim));
            }
            let mut jump: Option<String> = None;
            for r in &rows {
                if ui.selectable_label(r.open, RichText::new(&r.title).strong().family(crate::theme::bold_family())).clicked() {
                    jump = Some(r.id.clone());
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&r.meta).small().color(tok.text_dim));
                    if r.late {
                        ui.label(RichText::new(t0("rec.overdue")).small().color(egui::Color32::from_rgb(0xd9, 0x20, 0x20)));
                    }
                    ui.label(RichText::new(&r.status).small().color(tok.accent));
                });
                ui.separator();
            }
            if let Some(id) = jump {
                acts.push(Act::Select(id));
            }
            // one record
            if let Some(r) = &selected {
                if !r.removed.is_empty() {
                    return;
                }
                let set = |edits: &mut std::collections::HashMap<String, (String, String)>,
                           key: String,
                           shown: &str,
                           ui: &mut egui::Ui,
                           label: String|
                 -> Option<String> {
                    let e = edits.entry(key).or_insert_with(|| (shown.to_string(), shown.to_string()));
                    if e.0 != shown {
                        *e = (shown.to_string(), shown.to_string());
                    }
                    let l = ui.label(RichText::new(&label).small());
                    let resp = ui.add(crate::shell::field(&mut e.1)).labelled_by(l.id);
                    if resp.lost_focus() && e.1 != e.0 { Some(e.1.clone()) } else { None }
                };
                if let Some(v) = set(edits, format!("rec:{}:title", r.id), &r.title, ui, t0("rec.title")) {
                    acts.push(Act::Edit("title", Value::String(v)));
                }
                ui.label(RichText::new(t0(&format!("rec.text.{}", r.typ))).small());
                {
                    let e = edits.entry(format!("rec:{}:text", r.id)).or_insert_with(|| (r.text.clone(), r.text.clone()));
                    if e.0 != r.text {
                        *e = (r.text.clone(), r.text.clone());
                    }
                    if ui.add(egui::TextEdit::multiline(&mut e.1).desired_rows(4).desired_width(f32::INFINITY)).lost_focus() && e.1 != e.0 {
                        acts.push(Act::Edit("text", Value::String(e.1.clone())));
                    }
                }
                ui.label(RichText::new(t0("rec.status")).small());
                let mut pick: Option<String> = None;
                egui::ComboBox::from_id_salt(format!("rec-status-{}", r.id)).selected_text(record_status_name(&r.typ, &r.status)).show_ui(
                    ui,
                    |ui| {
                        for s in statuses_of(&r.typ) {
                            if ui.selectable_label(r.status == *s, record_status_name(&r.typ, s)).clicked() {
                                pick = Some((*s).to_string());
                            }
                        }
                    },
                );
                if let Some(s) = pick {
                    acts.push(Act::Status(s));
                }
                if let Some(v) = set(edits, format!("rec:{}:assignee", r.id), &r.assignee, ui, t0("punch.assignee")) {
                    acts.push(Act::Edit("assignee", Value::String(v)));
                }
                let due_label = if r.typ == "log" { t0("rec.due.log") } else { t0("punch.due") };
                if let Some(v) = set(edits, format!("rec:{}:due", r.id), &r.due, ui, due_label) {
                    acts.push(Act::Edit("due", Value::String(v)));
                }
                if r.typ == "log" {
                    if let Some(v) = set(edits, format!("rec:{}:date", r.id), &r.date, ui, t0("rec.date")) {
                        acts.push(Act::Edit("date", Value::String(v)));
                    }
                    if let Some(v) = set(edits, format!("rec:{}:weather", r.id), &r.weather, ui, t0("rec.weather")) {
                        acts.push(Act::Edit("weather", Value::String(v)));
                    }
                    let crew_shown = r.crew.map(cc_markup::js::ns).unwrap_or_default();
                    if let Some(v) = set(edits, format!("rec:{}:crew", r.id), &crew_shown, ui, t0("rec.crew")) {
                        acts.push(Act::Crew(v));
                    }
                }
                let s = sheet_label.clone().unwrap_or_else(|| t0("rec.sheet.gone"));
                let pin = if r.at.is_some() { t0("rec.pinned") } else { t0("rec.unpinned") };
                ui.label(RichText::new(format!("{}: {s} · {pin}", t0("rec.sheet"))).small());
                ui.label(
                    RichText::new(format!(
                        "{}: {} {}",
                        t0("rec.by"),
                        r.author,
                        if r.created.is_empty() { String::new() } else { r.created.clone() }
                    ))
                    .small()
                    .color(tok.text_dim),
                );
                // attachments
                ui.label(RichText::new(t0("rec.attach")).small());
                for nm in &r.attachments {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(nm).small());
                        if ui.small_button(t0("rec.attach.drop")).clicked() {
                            acts.push(Act::Unattach(nm.clone()));
                        }
                    });
                }
                if let Some(v) = set(edits, format!("rec:{}:attach", r.id), "", ui, t0("rec.attach.name")) {
                    acts.push(Act::Attach(v));
                }
                if ui.add(crate::shell::Btn::new(t0("rec.attach.pick"))).clicked() {
                    acts.push(Act::PickAttach);
                }
                ui.label(RichText::new(t0("rec.attach.note")).small().color(tok.text_dim));
                // the thread
                ui.label(RichText::new(t0("rec.thread")).small());
                for x in &r.replies {
                    let who = if x.author.is_empty() { x.date.clone() } else { format!("{} {}", x.author, x.date) };
                    ui.label(RichText::new(who).small().color(tok.text_dim));
                    ui.label(RichText::new(&x.text).small());
                }
                if r.replies.is_empty() {
                    ui.label(RichText::new(t0("rec.thread.none")).small().color(tok.text_dim));
                }
                let key = format!("rec:{}", r.id);
                let draft = drafts.entry(key).or_default();
                ui.add(
                    egui::TextEdit::multiline(draft).desired_rows(2).desired_width(f32::INFINITY).hint_text(t0("rec.reply.placeholder")),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.add(crate::shell::Btn::new(t0("rec.reply.send"))).clicked() && !draft.trim().is_empty() {
                        acts.push(Act::Reply(draft.clone()));
                    }
                    if ui.add(crate::shell::Btn::new(t0("rec.goto"))).clicked() {
                        acts.push(Act::Goto(r.id.clone()));
                    }
                    let pinlabel = if r.at.is_some() { t0("rec.pin.move") } else { t0("rec.pin.set") };
                    if ui.add(crate::shell::Btn::new(pinlabel)).clicked() {
                        acts.push(Act::Arm(Placing::Move(r.id.clone())));
                    }
                    if ui.add(crate::shell::Btn::new(t0("rec.remove"))).clicked() {
                        acts.push(Act::Remove);
                    }
                });
            }
        });
        self.field.f_type = f_type;
        self.field.f_status = f_status;
        self.field.f_due = f_due;
        self.field.f_sheet = f_sheet;
        self.field.f_q = f_q;
        self.field.f_mine = f_mine;
        for a in acts {
            match a {
                Act::New(t) => self.field_new_offering_author(t),
                Act::Pick => self.want_pick = Some("record-merge"),
                Act::Select(id) => self.field_select(&id, true, false),
                Act::Goto(id) => self.field_select(&id, true, true),
                Act::Edit(k, v) => {
                    let mut p = Map::new();
                    p.insert(k.to_string(), v);
                    self.record_edit(&rec_edit_label(), p);
                }
                Act::Crew(s) => {
                    let v = if s.trim().is_empty() {
                        Value::Null
                    } else {
                        let n = cc_markup::js::str_to_number(&s);
                        if n.is_finite() { json!(n) } else { Value::String(s) }
                    };
                    let mut p = Map::new();
                    p.insert("crew".into(), v);
                    self.record_edit(&rec_edit_label(), p);
                }
                Act::Status(s) => self.field_status(&s),
                Act::Reply(t) => self.field_reply_offering_author(&t),
                Act::Remove => self.field_remove_ask(),
                Act::Arm(p) => {
                    self.field.placing = Some(p);
                    let note = match self.field.placing.as_ref() {
                        Some(Placing::Move(_)) => t0("rec.place.move"),
                        Some(Placing::New(typ)) => t("rec.place.new", &[("type", Fill::S(record_type_name(typ)))]),
                        None => String::new(),
                    };
                    self.tools.message = note;
                }
                Act::CancelPlace => self.field_cancel_place(),
                Act::Attach(name) => {
                    let name = cc_markup::js::trim(&name).to_string();
                    if let Some(cur) = self.field_current() {
                        let mut names = cur.attachments.clone();
                        names.push(name);
                        let mut p = Map::new();
                        p.insert("attachments".into(), json!(names));
                        self.record_edit(&rec_edit_label(), p);
                    }
                }
                Act::Unattach(name) => {
                    if let Some(cur) = self.field_current() {
                        let names: Vec<String> = cur.attachments.into_iter().filter(|x| *x != name).collect();
                        let mut p = Map::new();
                        p.insert("attachments".into(), json!(names));
                        self.record_edit(&rec_edit_label(), p);
                    }
                }
                Act::ExportCsv => self.field_export_csv(),
                Act::ExportBcf => self.field_export_bcf(),
                Act::PickAttach => self.want_pick = Some("record-attach"),
            }
        }
    }
}

/// `markup.record` name = `add:rfi|submittal|log` | `select:ID` | `title:…` | `text:…` | `assignee:…` | `due:…` |
/// `date:…` | `weather:…` | `crew:…` | `status:…` | `reply:…` | `pin:x,y` | `remove` | `export:csv` |
/// `merge:PATH` (read by pdfcmd through the host). The same methods the panel calls.
pub fn run(p: &mut PdfView, id: &str, name: &str) -> Result<(), String> {
    if let Some(t) = name.strip_prefix("add:") {
        if !RECORD_TYPES.contains(&t) {
            return Err(format!("{id}: unknown record type {t}"));
        }
        p.field_new(t);
        return Ok(());
    }
    if let Some(rid) = name.strip_prefix("select:") {
        p.field_select(rid, true, true);
        return Ok(());
    }
    if let Some(v) = name.strip_prefix("title:") {
        let mut patch = Map::new();
        patch.insert("title".into(), Value::String(v.to_string()));
        p.record_edit(&t0("rec.undo.edit"), patch);
        return Ok(());
    }
    if let Some(v) = name.strip_prefix("text:") {
        let mut patch = Map::new();
        patch.insert("text".into(), Value::String(v.to_string()));
        p.record_edit(&t0("rec.undo.edit"), patch);
        return Ok(());
    }
    if let Some(v) = name.strip_prefix("assignee:") {
        let mut patch = Map::new();
        patch.insert("assignee".into(), Value::String(v.to_string()));
        p.record_edit(&t0("rec.undo.edit"), patch);
        return Ok(());
    }
    if let Some(v) = name.strip_prefix("due:") {
        let mut patch = Map::new();
        patch.insert("due".into(), Value::String(v.to_string()));
        p.record_edit(&t0("rec.undo.edit"), patch);
        return Ok(());
    }
    if let Some(v) = name.strip_prefix("date:") {
        let mut patch = Map::new();
        patch.insert("date".into(), Value::String(v.to_string()));
        p.record_edit(&t0("rec.undo.edit"), patch);
        return Ok(());
    }
    if let Some(v) = name.strip_prefix("weather:") {
        let mut patch = Map::new();
        patch.insert("weather".into(), Value::String(v.to_string()));
        p.record_edit(&t0("rec.undo.edit"), patch);
        return Ok(());
    }
    if let Some(v) = name.strip_prefix("crew:") {
        let mut patch = Map::new();
        patch.insert("crew".into(), Value::String(v.to_string()));
        p.record_edit(&t0("rec.undo.edit"), patch);
        return Ok(());
    }
    if let Some(v) = name.strip_prefix("status:") {
        p.field_status(v);
        return Ok(());
    }
    if let Some(v) = name.strip_prefix("reply:") {
        p.field_reply(v);
        return Ok(());
    }
    if let Some(v) = name.strip_prefix("pin:") {
        let mut it = v.split(',');
        let x = it.next().and_then(|s| s.parse::<f64>().ok()).ok_or_else(|| format!("{id}: pin = x,y"))?;
        let y = it.next().and_then(|s| s.parse::<f64>().ok()).ok_or_else(|| format!("{id}: pin = x,y"))?;
        let key = p.sheet_key();
        let mut patch = Map::new();
        patch.insert("at".into(), json!([x, y]));
        patch.insert("sheet".into(), Value::String(key));
        p.record_edit(&t0("rec.undo.move"), patch);
        return Ok(());
    }
    match name {
        "remove" => {
            p.field_remove_ask();
            Ok(())
        }
        "export:csv" => {
            p.field_export_csv();
            Ok(())
        }
        "export:bcf" => {
            p.field_export_bcf();
            Ok(())
        }
        "close" => {
            p.field.selected.clear();
            Ok(())
        }
        _ => Err(format!(
            "{id}: unknown action {name} (add, select, title, text, assignee, due, date, weather, crew, status, reply, pin, remove, export:csv, export:bcf, merge:PATH, close)"
        )),
    }
}
