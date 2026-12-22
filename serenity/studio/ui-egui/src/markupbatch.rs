//! MarkupCraft's Batch links (M.6, 0.9 SU.1085), ported from `markupcraft.js` `batchLinks` and `save-ui.js` over
//! `cc_markup::batchlink` and `cc_markup::titleblock`: step 1 lists each sheet's number and name read from its title
//! block (or the page label / typed by hand); step 2 reads every sheet's text for callouts ("3/A-501", a bubble "3"
//! over "A-501", "DETAIL 2 ON A-501", "A-501") and its view titles, resolves them and plans the links against the
//! links already on the sheets; step 3 lists what will link, what is already linked and what did not (with a sheet
//! fix per missing number and a view pick per missing view). The links are made in one undo step. Existing link
//! markups' `linkView` comes from hostile files: it is cleaned here (`cleanLinkView`, model.js) before it is read or
//! written.
//!
//! Commands (`markup.batchlinks`):
//!   "" | "start"            compute the sheet list from the title blocks and open step 1
//!   "refresh"               recompute the sheet list (leaving any open window open)
//!   "edit:I:NUMBER|TITLE"   set the number and title typed for sheet I in step 1
//!   "ok"                    step 1 → scan and open step 2; step 2 → make the ticked links and the fixes (one undo step);
//!                           a notice closes
//!   "ok:I,J…"               step 2 → make only those rows (the plan's row indexes)
//!   "fix:NO=SHEET"          step 2 → the sheet a missing number means ("" clears it)
//!   "view:I=VIEWID"         step 2 → the view picked by hand for row I ("" = the whole sheet)
//!   "cancel"                close the window
//!
//! The panel's entry point is the "Batch links" folding row in the sheet panel; the windows are `bdialog`s.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use cc_markup::batchlink::{find_callouts, link_view_for, plan_links, resolve_callout, sheet_views};
use cc_markup::i18n::{Fill, t, t0};
use cc_markup::js::{round as js_round, slice16, trim};
use cc_markup::link::LinkSheet;
use cc_markup::model::{Markup, SheetName, make_markup};
use cc_markup::slip::sheet_no_key;
use cc_markup::textsearch::{Index, Item, text_index};
use egui::RichText;
use serde_json::{Map, Value, json};

use crate::pdfview::PdfView;
use crate::theme::Tokens;

/// The most callout rows the review lists (runBatch's 400).
const LIST_MAX: usize = 400;

/// One sheet in step 1: what its title block, label or hand typing gave, and the fields being edited.
#[derive(Debug, Clone, Default)]
pub struct BatchSheet {
    pub key: String,
    pub number: String,
    pub name: String,
    /// the page's title (`page.title`), the fallback a link names when it has no number
    pub title: String,
    pub label: String,
    /// the number its own title block printed (`page.tb.number`)
    pub tb_no: String,
    pub from: String,
    orig_number: String,
    orig_name: String,
}

/// The window Batch links shows.
#[derive(Debug, Clone)]
pub enum BDialog {
    /// step 1: the sheet numbers and names
    Sheets,
    /// step 2: the plan
    Review,
    /// ask(title, text, [OK])
    Notice { title: String, text: String },
}

/// The batch-links state kept with the open plan set.
pub struct BatchState {
    pub sheets: Vec<BatchSheet>,
    /// the sheets as resolveCallout takes them ([{key, sheetNo, title}])
    pub sheets_json: Value,
    pub nos: Vec<String>,
    pub views: HashMap<String, Vec<Value>>,
    /// the callouts with their resolution and `planLinks` action
    pub rows: Vec<Value>,
    pub checked: Vec<bool>,
    /// the view picked by hand for each row ('' = as planned)
    pub picks: Vec<String>,
    /// sheet number key → the sheet a missing number means
    pub fixes: BTreeMap<String, String>,
    pub blank: usize,
    pub review_text: String,
    pub dlg: Option<BDialog>,
    /// each sheet's text index (the JS `sheetText` cache) and the documents read for it
    texts: HashMap<String, Arc<Index>>,
    docs: HashMap<String, cc_io_markup::jsdoc::JsDoc>,
}

impl Default for BatchState {
    fn default() -> Self {
        BatchState {
            sheets: Vec::new(),
            sheets_json: Value::Array(Vec::new()),
            nos: Vec::new(),
            views: HashMap::new(),
            rows: Vec::new(),
            checked: Vec::new(),
            picks: Vec::new(),
            fixes: BTreeMap::new(),
            blank: 0,
            review_text: String::new(),
            dlg: None,
            texts: HashMap::new(),
            docs: HashMap::new(),
        }
    }
}

/// `String(v ?? '')` for a JSON value.
fn text_of(v: Option<&Value>) -> String {
    cc_markup::js::str_or_empty(v)
}

/// `cleanLinkView(v)` (model.js): a sheet link's view { id, box, ref } cleaned as hostile input, or None.
pub fn clean_link_view(v: Option<&Value>) -> Option<Value> {
    let o = v?.as_object()?;
    let id_raw = text_of(o.get("id")).to_uppercase();
    let id_clean: String = id_raw.chars().filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '.' | '-')).collect();
    let id = slice16(&id_clean, 8);
    let box_ = match o.get("box").and_then(Value::as_array).filter(|a| a.len() == 4) {
        Some(a) => {
            let mut nums: Vec<Value> = Vec::with_capacity(4);
            let mut ok = true;
            for x in a {
                let n = cc_markup::js::to_number(x);
                if !n.is_finite() || n.abs() >= 1e6 {
                    ok = false;
                    break;
                }
                nums.push(json!(js_round(n * 100.0) / 100.0));
            }
            ok.then_some(nums)
        }
        None => None,
    };
    let ref_clean: String = text_of(o.get("ref")).chars().filter(|c| u32::from(*c) >= 0x20).collect();
    let collapsed = ref_clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let ref_s = slice16(trim(&collapsed), 40);
    if let Some(b) = &box_
        && let (Some(x0), Some(y0), Some(x1), Some(y1)) = (
            b.first().and_then(Value::as_f64),
            b.get(1).and_then(Value::as_f64),
            b.get(2).and_then(Value::as_f64),
            b.get(3).and_then(Value::as_f64),
        )
        && (x1 <= x0 || y1 <= y0)
    {
        return if !id.is_empty() || !ref_s.is_empty() { Some(json!({ "id": id, "box": Value::Null, "ref": ref_s })) } else { None };
    }
    if id.is_empty() && box_.is_none() && ref_s.is_empty() {
        None
    } else {
        Some(json!({ "id": id, "box": box_.map(Value::Array).unwrap_or(Value::Null), "ref": ref_s }))
    }
}

/// The `linkView` stored on a markup (its `extra`), cleaned.
fn link_view_of(m: &Markup) -> Option<Value> {
    m.extra.get("linkView").and_then(|v| clean_link_view(Some(v)))
}

fn from_label(from: &str) -> String {
    let k = match from {
        "manual" => "manual",
        "label" => "label",
        "title block" => "tb",
        _ => "file",
    };
    t(&format!("blink.from.{k}"), &[])
}

impl PdfView {
    /// `sheetText(s)`: the sheet's text index (read once; a sheet that cannot be read has no text).
    fn batch_sheet_text(&mut self, key: &str) -> Arc<Index> {
        if let Some(ix) = self.batch.texts.get(key) {
            return ix.clone();
        }
        let loc = self.locate(key).map(|(f, i)| (f.id.clone(), i, f.bytes.clone()));
        let mut idx = Index::default();
        if let Some((fid, i, bytes)) = loc {
            if !self.batch.docs.contains_key(&fid)
                && let Ok(d) = cc_io_markup::jsdoc::JsDoc::open(&bytes)
            {
                self.batch.docs.insert(fid.clone(), d);
            }
            if let Some(doc) = self.batch.docs.get(&fid) {
                let items: Vec<Item> = cc_io_markup::text::text_content(doc, i)
                    .into_iter()
                    .map(|x| Item { str: x.str, transform: Some(x.transform.to_vec()), width: x.width, has_eol: x.has_eol })
                    .collect();
                idx = text_index(items);
            }
        }
        let ix = Arc::new(idx);
        self.batch.texts.insert(key.to_string(), ix.clone());
        ix
    }

    /// Step 1's sheet list: each sheet's number, name and title from its title block (or label / hand typing).
    fn batch_read_sheets(&mut self) {
        let mut sheets: Vec<BatchSheet> = Vec::new();
        for s in self.sheet_list() {
            let tb_no = s.file.recs.get(s.index).and_then(|r| r.tb.as_ref()).map(|tb| tb.number.clone()).unwrap_or_default();
            let orig_number = s.info.sheet_no.clone();
            let orig_name = s.info.name.clone();
            sheets.push(BatchSheet {
                key: s.key,
                number: orig_number.clone(),
                name: orig_name.clone(),
                title: s.info.title,
                label: s.info.label,
                tb_no,
                from: s.info.from.to_string(),
                orig_number,
                orig_name,
            });
        }
        self.batch.sheets = sheets;
        self.note = format!("{}: {} sheets", t0("blink.h"), self.batch.sheets.len());
    }

    /// Compute/refresh the sheet list from the title blocks.
    pub fn batch_refresh(&mut self) {
        self.batch_read_sheets();
    }

    /// Start Batch links: refresh step 1 and open its window.
    pub fn batch_start(&mut self) {
        self.settle();
        self.batch_read_sheets();
        self.batch.rows.clear();
        self.batch.checked.clear();
        self.batch.picks.clear();
        self.batch.fixes.clear();
        self.batch.dlg = Some(BDialog::Sheets);
    }

    /// `edit:I:NUMBER|TITLE` in step 1.
    pub fn batch_edit(&mut self, idx: usize, spec: &str) -> Result<(), String> {
        let (number, name) = spec.split_once('|').unwrap_or((spec, ""));
        let sheet = self.batch.sheets.get_mut(idx).ok_or_else(|| format!("markup.batchlinks: no sheet row {idx}"))?;
        let number = slice16(trim(number), 40);
        let name = slice16(trim(name), 200);
        sheet.number = number;
        sheet.name = name;
        Ok(())
    }

    /// `fix:NO=SHEET` in step 2.
    pub fn batch_fix(&mut self, no_key: &str, sheet_key: &str) -> Result<(), String> {
        if no_key.is_empty() {
            return Err("markup.batchlinks: fix:NO=SHEET (the callout's sheet number key)".into());
        }
        if sheet_key.is_empty() {
            self.batch.fixes.remove(no_key);
        } else {
            let ok = self
                .batch
                .sheets_json
                .as_array()
                .is_some_and(|a| a.iter().any(|s| s.get("key").and_then(Value::as_str) == Some(sheet_key)));
            if !ok {
                return Err(format!("markup.batchlinks: no open sheet {sheet_key}"));
            }
            self.batch.fixes.insert(no_key.to_string(), sheet_key.to_string());
        }
        Ok(())
    }

    /// `view:I=VIEWID` in step 2: the view picked by hand for row I.
    pub fn batch_view(&mut self, i: usize, view_id: &str) -> Result<(), String> {
        if i >= self.batch.rows.len() {
            return Err(format!("markup.batchlinks: no row {i}"));
        }
        if self.batch.picks.len() != self.batch.rows.len() {
            self.batch.picks.resize(self.batch.rows.len(), String::new());
        }
        if let Some(p) = self.batch.picks.get_mut(i) {
            *p = view_id.to_string();
        }
        Ok(())
    }

    /// Step 1's "Find callouts": apply the sheet-name edits (one undo step), read every sheet's text, resolve the
    /// callouts and open the plan.
    pub fn batch_step1_ok(&mut self) -> Result<(), String> {
        self.tick();
        let sheets = std::mem::take(&mut self.batch.sheets);
        let mut edits: Vec<(String, SheetName)> = Vec::new();
        let mut clears: Vec<(String, Option<SheetName>)> = Vec::new();
        for s in &sheets {
            let no_changed = s.number != s.orig_number;
            let name_changed = s.name != s.orig_name;
            if !no_changed && !name_changed {
                continue;
            }
            let now = self.store.sheet_names.get(&s.key).cloned().unwrap_or(SheetName { number: String::new(), title: String::new() });
            let number = if no_changed { s.number.clone() } else { now.number };
            let title = if name_changed { s.name.clone() } else { now.title };
            if number.is_empty() && title.is_empty() {
                clears.push((s.key.clone(), None));
            } else {
                edits.push((s.key.clone(), SheetName { number, title }));
            }
        }
        // keep the displayed rows for the plan
        self.batch.sheets = sheets;
        let changed = edits.len() + clears.iter().filter(|(_, v)| v.is_none()).count();
        if changed > 0 {
            let label = t("blink.undo.names", &[("n", Fill::N(changed as f64))]);
            let edit_map: BTreeMap<String, SheetName> = edits.into_iter().collect();
            let clear_keys: Vec<String> =
                clears.into_iter().filter(|(k, v)| v.is_none() && !edit_map.contains_key(k)).map(|(k, _)| k).collect();
            self.store
                .change(&label, |tx| {
                    for (k, v) in &edit_map {
                        tx.set_sheet_name(k, Some(v.clone()));
                    }
                    for k in &clear_keys {
                        tx.set_sheet_name(k, None);
                    }
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
        }
        // own the sheet facts first: reading a sheet's text borrows the view mutably
        let facts: Vec<(String, String, String, String, Option<[f64; 4]>)> = self
            .sheet_list()
            .into_iter()
            .map(|s| {
                let tb_no = s.file.recs.get(s.index).and_then(|r| r.tb.as_ref()).map(|tb| tb.number.clone()).unwrap_or_default();
                let page_view = s.file.page_views.get(s.index).map(|(v, _)| *v);
                (s.key, s.info.sheet_no, s.info.label, tb_no, page_view)
            })
            .collect();
        let nos: Vec<String> = facts.iter().map(|f| f.1.clone()).filter(|n| !n.is_empty()).collect();
        if nos.is_empty() {
            let text = t0("autolink.no_numbers");
            self.note = text.clone();
            self.batch.dlg = Some(BDialog::Notice { title: t0("blink.h"), text });
            return Ok(());
        }
        let sheets_json: Value = Value::Array(
            facts
                .iter()
                .map(|f| {
                    let title = self.locate(&f.0).map(|(file, i)| file.title(&self.store, i)).unwrap_or_default();
                    json!({ "key": f.0, "sheetNo": f.1, "title": title })
                })
                .collect(),
        );
        let mut views: HashMap<String, Vec<Value>> = HashMap::new();
        let mut rows: Vec<Value> = Vec::new();
        let mut blank = 0usize;
        for (key, sheet_no, label, tb_no, page_view) in &facts {
            let idx = self.batch_sheet_text(key);
            if trim(&idx.text).is_empty() {
                blank = blank.saturating_add(1);
                views.insert(key.clone(), Vec::new());
                continue;
            }
            let own: Vec<Value> =
                [sheet_no.clone(), tb_no.clone(), label.clone()].into_iter().filter(|x| !x.is_empty()).map(Value::String).collect();
            let own_v = Value::Array(own);
            let pv = page_view.map(|v| json!(v));
            let vs = sheet_views(&idx, &own_v, pv.as_ref());
            views.insert(key.clone(), vs);
            for c in find_callouts(&idx, &nos, &own_v) {
                let mut r = c;
                if let Some(o) = r.as_object_mut() {
                    o.insert("sheet".into(), Value::from(key.clone()));
                }
                rows.push(r);
            }
        }
        // resolve every callout (no hand fixes yet)
        let views_c = views.clone();
        let views_of = move |k: &str| -> Value { Value::Array(views_c.get(k).cloned().unwrap_or_default()) };
        let fixes_v = json!({});
        for r in rows.iter_mut() {
            let res = resolve_callout(r, &sheets_json, &views_of, &fixes_v);
            if let (Some(ob), Some(rv)) = (r.as_object_mut(), res.as_object()) {
                for (k, v) in rv {
                    ob.insert(k.clone(), v.clone());
                }
            }
        }
        self.batch.blank = blank;
        self.batch.nos = nos;
        self.batch.sheets_json = sheets_json;
        self.batch.views = views;
        if rows.is_empty() {
            let mut text = t0("blink.none");
            if blank > 0 {
                text = format!("{text} {}", t("find.no_text", &[("n", Fill::N(blank as f64))]));
            }
            self.note = text.clone();
            self.batch.rows.clear();
            self.batch.dlg = Some(BDialog::Notice { title: t0("blink.h"), text });
            return Ok(());
        }
        // plan against the links already on each sheet (hand-made links are never changed)
        let links = self.link_sheets();
        let link_list: Vec<LinkSheet> = links.iter().map(|s| s.0.clone()).collect();
        let keys: Vec<String> = self.sheet_keys();
        let mut existing: HashMap<String, Value> = HashMap::new();
        for k in &keys {
            let list: Vec<Value> = self
                .store
                .on_sheet(k)
                .into_iter()
                .filter(|m| !m.link.is_empty())
                .map(|m| {
                    let bx = cc_markup::geom::bounds_of(m, &self.env_of(m));
                    let lv = link_view_of(m).unwrap_or(Value::Null);
                    let resolves = cc_markup::link::link_target(&m.link, &link_list).is_some();
                    json!({
                        "id": m.id,
                        "box": bx,
                        "link": m.link,
                        "linkView": lv,
                        "resolves": resolves,
                    })
                })
                .collect();
            existing.insert(k.clone(), Value::Array(list));
        }
        let mut planned: Vec<Value> = Vec::with_capacity(rows.len());
        for r in rows {
            let k = r.get("sheet").and_then(Value::as_str).unwrap_or("").to_string();
            let ex = existing.get(&k).cloned().unwrap_or(Value::Array(Vec::new()));
            let mut one = json!([r]);
            let mut out = plan_links(&mut one, &ex);
            if let Some(first) = out.as_array_mut().and_then(|a| a.first_mut()).map(|v| std::mem::take(v)) {
                planned.push(first);
            }
        }
        self.batch.checked = planned.iter().map(|r| matches!(r.get("action").and_then(Value::as_str), Some("new" | "update"))).collect();
        self.batch.picks = vec![String::new(); planned.len()];
        self.batch.fixes.clear();
        let n_rows = planned.len() as f64;
        let mut keys_seen: Vec<&str> = Vec::new();
        for r in &planned {
            if let Some(k) = r.get("sheet").and_then(Value::as_str)
                && !keys_seen.contains(&k)
            {
                keys_seen.push(k);
            }
        }
        let sheets_text = t("find.sheets", &[("n", Fill::N(keys_seen.len() as f64))]);
        let mut text = t("blink.text", &[("n", Fill::N(n_rows)), ("sheets", Fill::S(sheets_text))]);
        if blank > 0 {
            text = format!("{text} {}", t("find.no_text", &[("n", Fill::N(blank as f64))]));
        }
        self.batch.review_text = text;
        self.note = batch_note(&planned);
        self.batch.rows = planned;
        self.batch.dlg = Some(BDialog::Review);
        Ok(())
    }

    /// Step 2's "Create the links": the ticked rows and the sheet fixes become link markups in one undo step (or
    /// update the batch links already there). `pick`: the row indexes to tick; None = as ticked now.
    pub fn batch_apply(&mut self, pick: Option<&[usize]>) -> Result<(), String> {
        self.tick();
        if !matches!(self.batch.dlg, Some(BDialog::Review)) {
            return Err("markup.batchlinks: no plan is being reviewed (run markup.batchlinks first)".into());
        }
        let rows = self.batch.rows.clone();
        if rows.is_empty() {
            self.batch.dlg = None;
            return Ok(());
        }
        let mut checked = self.batch.checked.clone();
        if checked.len() != rows.len() {
            checked.resize(rows.len(), false);
        }
        let is_go = |r: &Value| matches!(r.get("action").and_then(Value::as_str), Some("new" | "update"));
        if let Some(p) = pick {
            for (i, r) in rows.iter().enumerate() {
                checked[i] = is_go(r) && p.contains(&i);
            }
        }
        self.batch.checked = checked.clone();
        let views = self.batch.views.clone();
        let sheets_json = self.batch.sheets_json.clone();
        let picks = self.batch.picks.clone();
        let fixes = self.batch.fixes.clone();
        let views_of = |k: &str| -> Vec<Value> { views.get(k).cloned().unwrap_or_default() };
        let views_closure = |k: &str| -> Value { Value::Array(views_of(k)) };
        let fix_obj: Map<String, Value> = fixes.iter().map(|(k, v)| (k.clone(), Value::from(v.clone()))).collect();
        let fixes_v = Value::Object(fix_obj);
        let find_view =
            |key: &str, id: &str| -> Option<Value> { views_of(key).into_iter().find(|v| v.get("id").and_then(Value::as_str) == Some(id)) };
        let mut todo: Vec<(Value, Value)> = Vec::new();
        for (i, r) in rows.iter().enumerate() {
            let action = r.get("action").and_then(Value::as_str).unwrap_or("");
            if action == "new" || action == "update" {
                if !checked.get(i).copied().unwrap_or(false) {
                    continue;
                }
                let target = r.get("target").cloned().unwrap_or(Value::Null);
                let tkey = target.get("key").and_then(Value::as_str).unwrap_or("");
                let picked = picks.get(i).map(String::as_str).unwrap_or("");
                let view = if !picked.is_empty() {
                    find_view(tkey, picked).unwrap_or(Value::Null)
                } else {
                    r.get("view").cloned().unwrap_or(Value::Null)
                };
                todo.push((r.clone(), view));
            }
        }
        let mut misses_left = 0usize;
        for r in &rows {
            let action = r.get("action").and_then(Value::as_str).unwrap_or("");
            if action != "miss" && action != "broken" {
                continue;
            }
            let no = text_of(r.get("no"));
            let k = sheet_no_key(&no);
            let Some(fixed) = fixes.get(&k) else {
                misses_left = misses_left.saturating_add(1);
                continue;
            };
            if fixed.is_empty() {
                misses_left = misses_left.saturating_add(1);
                continue;
            }
            let res = resolve_callout(r, &sheets_json, &views_closure, &fixes_v);
            let target = res.get("target").cloned().unwrap_or(Value::Null);
            if target.is_null() {
                misses_left = misses_left.saturating_add(1);
                continue;
            }
            let tkey = target.get("key").and_then(Value::as_str).unwrap_or("");
            let res_status = res.get("status").and_then(Value::as_str).unwrap_or("");
            let picked = r.get("pickedView").and_then(Value::as_str).unwrap_or("");
            let kept = if res_status == "no-view" && !picked.is_empty() { find_view(tkey, picked) } else { None };
            let view = kept.or_else(|| res.get("view").cloned().filter(|v| !v.is_null())).unwrap_or(Value::Null);
            let mut merged = r.clone();
            if let (Some(ob), Some(ro)) = (merged.as_object_mut(), res.as_object()) {
                for (kk, vv) in ro {
                    ob.insert(kk.clone(), vv.clone());
                }
            }
            todo.push((merged, view));
        }
        if todo.is_empty() {
            self.tools.message = t0("blink.nothing");
            self.note = self.tools.message.clone();
            self.batch.dlg = None;
            return Ok(());
        }
        let author = self.tools.author.clone();
        let subject = t0("autolink.subject");
        let label = t("blink.undo", &[("n", Fill::N(todo.len() as f64))]);
        let keys_rot: Vec<(String, f64)> =
            self.sheet_list().into_iter().map(|s| (s.key, s.file.page_views.get(s.index).map_or(0.0, |(_, r)| *r))).collect();
        // map sheet keys → the file/page the row's source sheet is on for rot
        let rot_of = |k: &str| -> f64 { keys_rot.iter().find(|(x, _)| x == k).map_or(0.0, |(_, r)| *r) };
        let mut made = 0usize;
        let mut updated = 0usize;
        let res = self
            .store
            .change(&label, |tx| {
                for (r, view) in &todo {
                    let target = r.get("target").cloned().unwrap_or(Value::Null);
                    let tno = text_of(target.get("sheetNo"));
                    let ttitle = text_of(target.get("title"));
                    let link = if !tno.is_empty() { tno } else { ttitle };
                    let lv_raw = link_view_for(r, view);
                    let lv = clean_link_view(Some(&lv_raw)).unwrap_or(lv_raw);
                    let existing = r.get("existing").and_then(Value::as_str).unwrap_or("");
                    if !existing.is_empty() {
                        let mut patch = Map::new();
                        patch.insert("link".into(), Value::String(link));
                        patch.insert("linkView".into(), lv);
                        if tx.update(existing, &patch, true).is_some() {
                            updated = updated.saturating_add(1);
                        }
                        continue;
                    }
                    let bx = r.get("box").and_then(Value::as_array).filter(|a| a.len() >= 4);
                    let [Some(x0), Some(y0), Some(x1), Some(y1)] = [
                        bx.and_then(|a| a.first()).and_then(Value::as_f64),
                        bx.and_then(|a| a.get(1)).and_then(Value::as_f64),
                        bx.and_then(|a| a.get(2)).and_then(Value::as_f64),
                        bx.and_then(|a| a.get(3)).and_then(Value::as_f64),
                    ] else {
                        continue;
                    };
                    let sheet_key = r.get("sheet").and_then(Value::as_str).unwrap_or("");
                    let mut g = Map::new();
                    g.insert("sheet".into(), Value::String(sheet_key.to_string()));
                    g.insert("type".into(), Value::from("rect"));
                    g.insert("rect".into(), json!([x0 - 2.0, y0 - 2.0, x1 + 2.0, y1 + 2.0]));
                    g.insert("rot".into(), json!(rot_of(sheet_key)));
                    g.insert("author".into(), Value::String(author.clone()));
                    g.insert("link".into(), Value::String(link));
                    g.insert("subject".into(), Value::String(subject.clone()));
                    g.insert(
                        "style".into(),
                        json!({ "color": "#1e48c8", "width": 0.75, "fill": null, "fillOpacity": 0.25, "opacity": 0.85, "fontSize": 12 }),
                    );
                    let mut m = make_markup(tx.env(), &g);
                    m.extra.insert("linkView".into(), lv);
                    tx.add(m)?;
                    made = made.saturating_add(1);
                }
                Ok(())
            })
            .map_err(|e| e.to_string())?;
        let _ = res;
        let msg = t("blink.done", &[("n", Fill::N(made as f64)), ("u", Fill::N(updated as f64)), ("m", Fill::N(misses_left as f64))]);
        self.tools.message = msg.clone();
        self.note = msg;
        self.batch.dlg = None;
        Ok(())
    }

    /// `markup.batchlinks` actions (see the module documentation).
    pub fn batch_command(&mut self, name: &str) -> Result<(), String> {
        let (k, arg) = name.split_once(':').unwrap_or((name, ""));
        match k {
            "" | "start" => {
                self.batch_start();
                Ok(())
            }
            "refresh" => {
                self.batch_refresh();
                Ok(())
            }
            "cancel" => {
                self.batch.dlg = None;
                Ok(())
            }
            "edit" => {
                let (i, spec) = arg.split_once(':').ok_or("markup.batchlinks: edit:I:NUMBER|TITLE")?;
                let i: usize = i.parse().map_err(|_| "markup.batchlinks: edit:I:NUMBER|TITLE".to_string())?;
                self.batch_edit(i, spec)
            }
            "ok" => match self.batch.dlg.clone() {
                Some(BDialog::Review) => self.batch_apply(None),
                Some(BDialog::Notice { .. }) => {
                    self.batch.dlg = None;
                    Ok(())
                }
                _ => self.batch_step1_ok(),
            },
            "fix" => {
                let (no, sheet) = arg.split_once('=').ok_or("markup.batchlinks: fix:NO=SHEET")?;
                self.batch_fix(no, sheet)
            }
            "view" => {
                let (i, id) = arg.split_once('=').ok_or("markup.batchlinks: view:I=VIEWID")?;
                let i: usize = i.parse().map_err(|_| "markup.batchlinks: view:I=VIEWID".to_string())?;
                self.batch_view(i, id)
            }
            other => Err(format!(
                "markup.batchlinks: unknown action {other} (start, refresh, edit:I:NUMBER|TITLE, fix:NO=SHEET, view:I=VIEWID, ok[:I,J…], cancel)"
            )),
        }
    }

    /// The Batch links folding row in the sheet panel (the entry point).
    pub fn batch_panel(&mut self, ui: &mut egui::Ui, tok: &Tokens) {
        let n = self.sheet_list().len() as f64;
        let tip = t("blink.sheets.text", &[("n", Fill::N(n))]);
        let tip2 = tip.clone();
        crate::shell::fold_row(ui, tok, "mc-batchlinks", "link-45deg", &t0("blink.h"), &tip, None, |ui| {
            ui.label(RichText::new(tip2).small().color(tok.text_dim));
            if ui.add(crate::shell::Btn::new(t0("blink.h"))).clicked() {
                self.batch_start();
            }
        });
    }

    /// The Batch links windows.
    pub fn batch_dialogs(&mut self, ctx: &egui::Context, tok: &Tokens) {
        let Some(d) = self.batch.dlg.clone() else { return };
        let mut close = false;
        match d {
            BDialog::Notice { title, text } => {
                let mut ok = false;
                crate::shell::Dialog::new(title).collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.label(&text);
                    ok = ui.add(crate::shell::Btn::primary(t0("dlg.ok"))).clicked();
                });
                if ok {
                    self.batch.dlg = None;
                }
            }
            BDialog::Sheets => {
                let mut sheets = self.batch.sheets.clone();
                let mut ok = false;
                crate::shell::Dialog::new(t0("blink.h")).collapsible(false).show(ctx, |ui| {
                    ui.label(t("blink.sheets.text", &[("n", Fill::N(sheets.len() as f64))]));
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                        egui::Grid::new("mc-bl-sheets").num_columns(3).striped(true).show(ui, |ui| {
                            ui.label(RichText::new(t0("props.sheet_number")).strong());
                            ui.label(RichText::new(t0("rename.title")).strong());
                            ui.label(RichText::new(t0("blink.sheets.from")).strong());
                            ui.end_row();
                            for s in sheets.iter_mut() {
                                let l1 = ui.label("");
                                let r1 = ui.add(crate::shell::field(&mut s.number).desired_width(100.0)).labelled_by(l1.id);
                                let no_changed = r1.changed();
                                r1.on_hover_text(t("blink.sheets.no_for", &[("sheet", Fill::S(s.title.clone()))]));
                                if no_changed {
                                    s.number = slice16(&s.number, 40);
                                }
                                let r2 = ui
                                    .add(crate::shell::field(&mut s.name).desired_width(190.0))
                                    .on_hover_text(t("blink.sheets.name_for", &[("sheet", Fill::S(s.title.clone()))]));
                                if r2.changed() {
                                    s.name = slice16(&s.name, 200);
                                }
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(from_label(&s.from)).small().color(tok.text_dim));
                                    if trim(&s.number).is_empty() {
                                        ui.label(RichText::new(t0("blink.sheets.no_number")).strong().color(tok.accent));
                                    }
                                });
                                ui.end_row();
                            }
                        });
                    });
                    crate::shell::foot(ui, |ui| {
                        close = ui.add(crate::shell::Btn::new(t0("dlg.cancel"))).clicked();
                        ok = ui.add(crate::shell::Btn::primary(t0("blink.sheets.ok"))).clicked();
                    });
                });
                self.batch.sheets = sheets;
                if ok {
                    if let Err(e) = self.batch_step1_ok() {
                        self.tools.message = e;
                    }
                    return;
                }
                if close {
                    self.batch.dlg = None;
                }
            }
            BDialog::Review => {
                let rows = self.batch.rows.clone();
                let views = self.batch.views.clone();
                let sheets_json = self.batch.sheets_json.clone();
                let mut checked = self.batch.checked.clone();
                let mut picks = self.batch.picks.clone();
                if checked.len() != rows.len() {
                    checked.resize(rows.len(), false);
                }
                if picks.len() != rows.len() {
                    picks.resize(rows.len(), String::new());
                }
                let mut fixes = self.batch.fixes.clone();
                let mut ok = false;
                // the source sheets' labels (for Where)
                let labels: Vec<(String, String)> = sheets_json
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(|s| {
                        let k = text_of(s.get("key"));
                        let no = text_of(s.get("sheetNo"));
                        let title = text_of(s.get("title"));
                        (k, if no.is_empty() { title } else { no })
                    })
                    .collect();
                let source_label = |key: &str| labels.iter().find(|(k, _)| k == key).map(|(_, l)| l.clone()).unwrap_or_default();
                let goes: Vec<usize> = rows
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| matches!(r.get("action").and_then(Value::as_str), Some("new" | "update")))
                    .map(|(i, _)| i)
                    .collect();
                let misses: Vec<usize> = rows
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| matches!(r.get("action").and_then(Value::as_str), Some("miss" | "broken")))
                    .map(|(i, _)| i)
                    .collect();
                let kept = rows.iter().filter(|r| matches!(r.get("action").and_then(Value::as_str), Some("keep" | "hand"))).count();
                // one fix per missing sheet number
                let mut miss_nos: Vec<(String, String)> = Vec::new();
                for &i in &misses {
                    let r = rows.get(i).cloned().unwrap_or(Value::Null);
                    let no = text_of(r.get("no"));
                    let key = sheet_no_key(&no);
                    if !miss_nos.iter().any(|(k, _)| *k == key) {
                        miss_nos.push((key, no));
                    }
                }
                crate::shell::Dialog::new(t0("blink.h")).collapsible(false).show(ctx, |ui| {
                    ui.label(&self.batch.review_text);
                    ui.separator();
                    egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        // Will link
                        ui.label(RichText::new(t("blink.sec.link", &[("n", Fill::N(goes.len() as f64))])).strong());
                        if goes.is_empty() {
                            ui.label(RichText::new(t0("blink.sec.empty")).small().color(tok.text_dim));
                        } else {
                            for &i in goes.iter().take(LIST_MAX) {
                                let r = rows.get(i).cloned().unwrap_or(Value::Null);
                                let action = r.get("action").and_then(Value::as_str).unwrap_or("");
                                let target = r.get("target").cloned().unwrap_or(Value::Null);
                                let tkey = text_of(target.get("key"));
                                let tlabel = {
                                    let no = text_of(target.get("sheetNo"));
                                    if no.is_empty() { text_of(target.get("title")) } else { no }
                                };
                                let mut line = format!(
                                    "{} {}",
                                    source_label(r.get("sheet").and_then(Value::as_str).unwrap_or("")),
                                    t("autolink.row", &[("ref", Fill::S(text_of(r.get("ref")))), ("sheet", Fill::S(tlabel))])
                                );
                                let row_view = r.get("view").cloned().unwrap_or(Value::Null);
                                let detail = text_of(r.get("detail"));
                                let status = r.get("status").and_then(Value::as_str).unwrap_or("");
                                if !row_view.is_null() {
                                    line.push(' ');
                                    line.push_str(&t(
                                        "blink.row.view",
                                        &[("id", Fill::S(text_of(row_view.get("id")))), ("title", Fill::S(text_of(row_view.get("title"))))],
                                    ));
                                } else if !detail.is_empty() {
                                    line.push(' ');
                                    line.push_str(&t("blink.row.no_view", &[("id", Fill::S(detail))]));
                                } else {
                                    line.push(' ');
                                    line.push_str(&t0("blink.row.sheet"));
                                }
                                if action == "update" {
                                    line.push(' ');
                                    line.push_str(&t0("blink.row.update"));
                                }
                                let mut c = checked.get(i).copied().unwrap_or(false);
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut c, RichText::new(line).color(tok.text));
                                });
                                if let Some(slot) = checked.get_mut(i) {
                                    *slot = c;
                                }
                                if status == "no-view" {
                                    let mut cur = picks.get(i).cloned().unwrap_or_default();
                                    let vs = views.get(&tkey).cloned().unwrap_or_default();
                                    let shown = if cur.is_empty() {
                                        t0("blink.view.whole")
                                    } else {
                                        let vtitle = vs
                                            .iter()
                                            .find(|v| text_of(v.get("id")) == cur)
                                            .map(|v| text_of(v.get("title")))
                                            .unwrap_or_default();
                                        t("blink.view.opt", &[("id", Fill::S(cur.clone())), ("title", Fill::S(vtitle))])
                                    };
                                    let l =
                                        ui.label(RichText::new(t("blink.view.pick", &[("ref", Fill::S(text_of(r.get("ref"))))])).small());
                                    egui::ComboBox::from_id_salt(("mc-bl-view", i))
                                        .selected_text(shown)
                                        .show_ui(ui, |ui| {
                                            if ui.selectable_label(cur.is_empty(), t0("blink.view.whole")).clicked() {
                                                cur = String::new();
                                            }
                                            for v in &vs {
                                                let id = text_of(v.get("id"));
                                                let title = text_of(v.get("title"));
                                                let lab = t("blink.view.opt", &[("id", Fill::S(id.clone())), ("title", Fill::S(title))]);
                                                if ui.selectable_label(cur == id, lab).clicked() {
                                                    cur = id.clone();
                                                }
                                            }
                                        })
                                        .response
                                        .labelled_by(l.id);
                                    if let Some(p) = picks.get_mut(i) {
                                        *p = cur;
                                    }
                                }
                            }
                            if goes.len() > LIST_MAX {
                                ui.label(RichText::new(t0("autolink.capped")).small().color(tok.text_dim));
                            }
                        }
                        // Not linked
                        ui.add_space(6.0);
                        ui.label(RichText::new(t("blink.sec.miss", &[("n", Fill::N(misses.len() as f64))])).strong());
                        if misses.is_empty() {
                            ui.label(RichText::new(t0("blink.sec.empty")).small().color(tok.text_dim));
                        } else {
                            ui.label(RichText::new(t0("blink.sec.miss.note")).small().color(tok.text_dim));
                            for (k, no) in &miss_nos {
                                let list: Vec<usize> = misses
                                    .iter()
                                    .copied()
                                    .filter(|&i| rows.get(i).is_some_and(|r| sheet_no_key(&text_of(r.get("no"))) == *k))
                                    .collect();
                                let where_s: Vec<String> = list
                                    .iter()
                                    .filter_map(|&i| rows.get(i).and_then(|r| r.get("sheet").and_then(Value::as_str)).map(source_label))
                                    .filter(|s| !s.is_empty())
                                    .collect();
                                let mut where_u: Vec<String> = Vec::new();
                                for w in where_s {
                                    if !where_u.contains(&w) {
                                        where_u.push(w);
                                    }
                                }
                                let broken = list
                                    .iter()
                                    .any(|&i| rows.get(i).is_some_and(|r| r.get("action").and_then(Value::as_str) == Some("broken")));
                                ui.horizontal_wrapped(|ui| {
                                    let n = list.len() as f64;
                                    ui.label(
                                        RichText::new(t(
                                            "blink.miss.row",
                                            &[("no", Fill::S(no.clone())), ("n", Fill::N(n)), ("where", Fill::S(where_u.join(", ")))],
                                        ))
                                        .color(tok.text),
                                    );
                                    if broken {
                                        ui.label(RichText::new(t0("blink.miss.broken")).small().color(tok.text_dim));
                                    }
                                    let cur = fixes.get(k).cloned().unwrap_or_default();
                                    let shown = if cur.is_empty() {
                                        t0("blink.fix.leave")
                                    } else {
                                        sheets_json
                                            .as_array()
                                            .and_then(|a| a.iter().find(|s| text_of(s.get("key")) == cur))
                                            .map(|s| text_of(s.get("title")))
                                            .unwrap_or_else(|| cur.clone())
                                    };
                                    let l = ui.label(RichText::new(t0("blink.sheets.no_number")).small());
                                    egui::ComboBox::from_id_salt(("mc-bl-fix", k))
                                        .selected_text(shown)
                                        .show_ui(ui, |ui| {
                                            if ui.selectable_label(cur.is_empty(), t0("blink.fix.leave")).clicked() {
                                                fixes.remove(k);
                                            }
                                            for s in sheets_json.as_array().cloned().unwrap_or_default() {
                                                let key = text_of(s.get("key"));
                                                let title = text_of(s.get("title"));
                                                if ui.selectable_label(cur == key, &title).clicked() {
                                                    fixes.insert(k.clone(), key.clone());
                                                }
                                            }
                                        })
                                        .response
                                        .labelled_by(l.id);
                                });
                            }
                        }
                        ui.add_space(6.0);
                        ui.label(RichText::new(t("blink.sec.kept", &[("n", Fill::N(kept as f64))])).small().color(tok.text_dim));
                    });
                    crate::shell::foot(ui, |ui| {
                        close = ui.add(crate::shell::Btn::new(t0("dlg.cancel"))).clicked();
                        ok = ui.add(crate::shell::Btn::primary(t0("blink.ok"))).clicked();
                    });
                });
                self.batch.checked = checked;
                self.batch.picks = picks;
                self.batch.fixes = fixes;
                if ok {
                    if let Err(e) = self.batch_apply(None) {
                        self.tools.message = e;
                    }
                    return;
                }
                if close {
                    self.batch.dlg = None;
                }
            }
        }
    }
}

/// A plan summary for the trace: each row's action and where it goes.
fn batch_note(rows: &[Value]) -> String {
    let mut parts: Vec<String> = Vec::new();
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for r in rows {
        let a = r.get("action").and_then(Value::as_str).unwrap_or("?");
        *counts.entry(a).or_insert(0) += 1;
    }
    for (a, n) in &counts {
        parts.push(format!("{a}:{n}"));
    }
    let mut out = parts.join(" ");
    for r in rows.iter().take(LIST_MAX) {
        let a = r.get("action").and_then(Value::as_str).unwrap_or("?");
        let no = text_of(r.get("no"));
        let detail = text_of(r.get("detail"));
        let ex = text_of(r.get("existing"));
        out.push_str(&format!(" | {a} {no} {detail} {ex}"));
    }
    out
}

/// Run `markup.batchlinks` (see the module documentation).
pub fn run(p: &mut PdfView, name: &str) -> Result<(), String> {
    p.batch_command(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_link_view_treats_input_as_hostile() {
        assert!(clean_link_view(None).is_none());
        assert!(clean_link_view(Some(&json!(null))).is_none());
        assert!(clean_link_view(Some(&json!("x"))).is_none());
        assert!(clean_link_view(Some(&json!([1, 2, 3]))).is_none());
        assert!(clean_link_view(Some(&json!({}))).is_none());
        let v =
            clean_link_view(Some(&json!({ "id": " a/3 ", "box": [1.234, 2.567, 10, 20.005], "ref": "  detail\n 3\t/A-501  " }))).unwrap();
        assert_eq!(v.get("id").and_then(Value::as_str), Some("A3"));
        assert_eq!(v.get("box"), Some(&json!([1.23, 2.57, 10.0, 20.01])));
        assert_eq!(v.get("ref").and_then(Value::as_str), Some("detail 3/A-501")); // the JS strips control characters (tab and newline too) before it collapses spaces
        // a degenerate box falls back to the whole sheet, keeping a non-empty id or ref
        let v = clean_link_view(Some(&json!({ "id": "x y 1", "box": [10, 0, 5, 4], "ref": "r" }))).unwrap();
        assert_eq!(v.get("id").and_then(Value::as_str), Some("XY1"));
        assert!(v.get("box").is_some_and(Value::is_null));
        assert_eq!(v.get("ref").and_then(Value::as_str), Some("r"));
        assert!(clean_link_view(Some(&json!({ "id": "!!", "box": [10, 0, 5, 4], "ref": "" }))).is_none());
        // a box with a non-finite or huge number is no box
        let v = clean_link_view(Some(&json!({ "id": "A", "box": [0, 0, 1e7, 10], "ref": "" }))).unwrap();
        assert!(v.get("box").is_some_and(Value::is_null));
        let v = clean_link_view(Some(&json!({ "id": "abcdefghijk", "ref": "1234567890123456789012345678901234567890123456" }))).unwrap();
        assert_eq!(v.get("id").and_then(Value::as_str), Some("ABCDEFGH"));
        assert_eq!(v.get("ref").and_then(Value::as_str).map(str::len), Some(40));
    }

    #[test]
    fn a_markup_without_a_plan_is_refused() {
        let blank = cc_io_markup::pages::blank_pdf(Some(&json!({ "paper": "letter", "grid": "square", "pages": 2 })), "", 0.0);
        let mut v = PdfView::open("a.pdf", &blank).unwrap();
        assert!(v.batch_apply(None).is_err());
        v.batch_start();
        assert!(matches!(v.batch.dlg, Some(BDialog::Sheets)));
        assert_eq!(v.batch.sheets.len(), 2);
        v.batch_edit(0, "A-101|Plan").unwrap();
        assert_eq!(v.batch.sheets[0].number, "A-101");
        v.batch_command("ok").unwrap();
        assert!(matches!(v.batch.dlg, Some(BDialog::Notice { .. })));
        v.batch_command("cancel").unwrap();
        assert!(v.batch.dlg.is_none());
        assert!(v.batch_command("bogus").is_err());
    }
}
